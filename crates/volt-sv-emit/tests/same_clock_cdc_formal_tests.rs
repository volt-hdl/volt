//! `volt verify`'ın formal düzeneği, iki saat portu aynı saate bağlı bir CDC
//! primitifinde (#612, ADR-0169): modülün tek saat portu vardır, görev
//! `multiclock off` ile koşar ve her BMC adımı bir kenardır. 0.1.14 primitifin
//! "iz ortasında reset yok" varsayımını kapısız yazıyordu
//! (`always @(posedge clk) assume (!(rst));`); 0. adımda `initial assume
//! (rst);` ile çelişti, sby `PREUNSAT` ile durdu ve hiçbir kontrat
//! denetlenmedi. Varsayım şimdi o saatin tutma bayrağıyla kapılıdır: bayrak
//! yalnız 0. adımda birdir.
//!
//! Metin karşılaştırması ADR-0169'un tanımladığı biçim içindir ("Karar").
//! Davranış, yani kontratların denetlenmesi ve yanlış bir özelliğin karşı
//! örnek vermesi, `volt-driver/tests/verify_same_clock_cdc_tests.rs`'te
//! gerçek sby ile sınanır.

mod typed;

use crate::typed::emit_full;
use volt_span::FileId;
use volt_sv_emit::SvaMode;

fn emitted(src: &str, mode: SvaMode) -> String {
    let parsed = volt_syntax::parser::parse(FileId(0), src);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.error_codes());
    let out = emit_full(&parsed.ast, "t.volt", src, mode);
    let codes: Vec<&str> = out.diagnostics.iter().map(|d| d.code.as_str()).collect();
    assert!(codes.is_empty(), "{codes:?}");
    out.sv
}

fn formal(src: &str) -> String {
    emitted(src, SvaMode::Immediate)
}

/// ADR-0169'un bloğu: `clk`'nin bayrağı ve onunla kapılı varsayım.
fn gated(edge: &str, cond: &str) -> String {
    format!(
        "    // formal: no reset after the first edge of 'clk'\n\
         \x20   logic volt_reset_hold_clk;\n\
         \x20   initial volt_reset_hold_clk = 1'b1;\n\
         \x20   always @({edge} clk) volt_reset_hold_clk <= 1'b0;\n\
         \x20   always @({edge} clk) if (!(volt_reset_hold_clk)) assume (!({cond})); \
         // formal: no mid-trace reset\n"
    )
}

/// `prim`: iki saat portu `clk`'ye bağlı örnek (`p` adlı). `head`: modülün
/// saat ve reset portları; `tail`: kullanıcı kontratı.
fn one_clock(head: &str, prim: &str, tail: &str) -> String {
    format!(
        "domain D {{ clock = posedge, reset = sync active_high }}\n\
         domain N {{ clock = negedge, reset = async active_low }}\n\
         module Top {{ {head} in s : bool in d : u8 out q : u8 out o : bool \
         {prim} {tail} }}"
    )
}

const HS: &str = "let p = HandshakeSync<u8> { src_clk: clk, data_in: d, send: s, dst_clk: clk } \
                  q = p.data_out o = p.busy";
const PS: &str = "let p = PulseSync { src_clk: clk, pulse_in: s, dst_clk: clk } \
                  q = d o = p.pulse_out";
const FIFO: &str = "let p = AsyncFifo<u8, 4> { wr_clk: clk, wr_data: d, wr_en: s, \
                    rd_clk: clk, rd_en: s } q = p.rd_data o = p.rd_empty";

const AUTO: &str = "in clk : clock";
const RAW: &str = "in clk : clock @D in rst : reset(sync, active_high)";

fn assert_gated(sv: &str, edge: &str, cond: &str) {
    assert!(sv.contains(&gated(edge, cond)), "{sv}");
    // Kapısız biçim (0.1.14) yok; varsayım ve bayrak bir kez.
    assert!(
        !sv.contains(&format!(
            "always @({edge} clk) assume (!({cond})); // formal: no mid-trace reset"
        )),
        "{sv}"
    );
    assert_eq!(
        sv.matches("// formal: no mid-trace reset").count(),
        1,
        "{sv}"
    );
    assert_eq!(sv.matches("logic volt_reset_hold_clk;").count(), 1, "{sv}");
    // 0. adımın varsayımı yerinde kalır.
    assert!(
        sv.contains(&format!("    initial assume ({cond});\n")),
        "{sv}"
    );
}

#[test]
fn handshake_sync_on_one_clock_gates_its_assumption() {
    assert_gated(&formal(&one_clock(AUTO, HS, "")), "posedge", "rst");
}

#[test]
fn pulse_sync_on_one_clock_gates_its_assumption() {
    assert_gated(&formal(&one_clock(AUTO, PS, "")), "posedge", "rst");
}

#[test]
fn async_fifo_on_one_clock_gates_its_assumption() {
    assert_gated(&formal(&one_clock(AUTO, FIFO, "")), "posedge", "rst");
}

#[test]
fn a_raw_reset_gates_the_assumption_on_the_synchronizer() {
    // Ham port: varsayım bırakma zincirinin çıkışı içindir (ADR-0065 §1).
    for prim in [HS, PS, FIFO] {
        assert_gated(
            &formal(&one_clock(RAW, prim, "")),
            "posedge",
            "rst_sync_clk_stage1",
        );
    }
}

#[test]
fn a_negedge_async_active_low_domain_keeps_its_edge_and_polarity() {
    let sv = formal(&one_clock(
        "in clk : clock @N",
        "let p = HandshakeSync<u8> { src_clk: clk, data_in: d, send: s, dst_clk: clk } \
         q = p.data_out o = p.busy",
        "",
    ));
    assert_gated(&sv, "negedge", "!rst_n");
}

#[test]
fn a_module_contract_and_the_primitive_share_one_flag() {
    // Modülün kendi kontratı (`sva_immediate` yolu): F4b'nin `initial
    // assume`'u ve primitifin bloğu yan yana; bayrak bir kez.
    let sv = formal(&one_clock(AUTO, HS, "invariant: q == q"));
    assert_gated(&sv, "posedge", "rst");
    assert!(
        sv.contains(
            "    // formal: assume reset in the first cycle (BMC init)\n    initial assume (rst);\n"
        ),
        "{sv}"
    );
}

#[test]
fn two_primitives_on_the_same_clock_assume_once() {
    let sv = formal(&one_clock(
        AUTO,
        "let p = HandshakeSync<u8> { src_clk: clk, data_in: d, send: s, dst_clk: clk } \
         let r = PulseSync { src_clk: clk, pulse_in: s, dst_clk: clk } \
         q = p.data_out o = r.pulse_out",
        "",
    ));
    assert_gated(&sv, "posedge", "rst");
}

#[test]
fn a_raw_reset_to_an_instance_shares_the_flag_of_the_clock() {
    // ADR-0163'ün ham port tutması (modülün kendi kontratı varken) aynı
    // bayrağı okur: bildirim bir kez.
    let src = "domain D { clock = posedge, reset = sync active_high }\n\
               extern module Cnt { in clk : clock @D in rst : reset(sync, active_high) out q : u2 }\n\
               module Top { in clk : clock @D in rst : reset(sync, active_high) \
               in s : bool @D in d : u8 @D out q : u8 @D out c : u2 @D \
               let k = Cnt { clk: clk, rst: rst } c = k.q \
               let p = HandshakeSync<u8> { src_clk: clk, data_in: d, send: s, dst_clk: clk } \
               q = p.data_out cover: c == 3 }";
    let sv = formal(src);
    assert_eq!(sv.matches("logic volt_reset_hold_clk;").count(), 1, "{sv}");
    assert!(
        sv.contains(
            "    always @(posedge clk) if (!(volt_reset_hold_clk)) \
             assume (!(rst_sync_clk_stage1)); // formal: no mid-trace reset\n"
        ),
        "{sv}"
    );
    assert!(
        sv.contains("    always @* if (volt_reset_hold_clk) assume (rst);"),
        "{sv}"
    );
}

#[test]
fn the_flag_takes_a_free_name() {
    let sv = formal(&one_clock(
        "in clk : clock in volt_reset_hold_clk : bool",
        HS,
        "",
    ));
    assert!(sv.contains("logic volt_reset_hold_clk_2;"), "{sv}");
    assert!(
        sv.contains(
            "    always @(posedge clk) if (!(volt_reset_hold_clk_2)) assume (!(rst)); \
             // formal: no mid-trace reset\n"
        ),
        "{sv}"
    );
}

#[test]
fn a_single_clock_primitive_gets_no_flag() {
    // Tek saatli yapı taşlarının (ADR-0029) "iz ortası" varsayımı yoktu ve
    // yoktur: formal SV değişmez.
    let sv = formal(
        "module Top { in clk : clock in s : bool in d : u8 out q : u8 \
         let f = SyncFifo<u8, 4> { clk: clk, wr_data: d, wr_en: s, rd_en: s } \
         q = f.rd_data }",
    );
    assert!(sv.contains("    initial assume (rst);\n"), "{sv}");
    assert!(!sv.contains("volt_reset_hold"), "{sv}");
    assert!(!sv.contains("no mid-trace reset"), "{sv}");
}

#[test]
fn volt_build_and_the_other_outputs_get_no_flag() {
    // `volt build` (SVA yok), simülasyon izleyicileri (ADR-0064), `--sva`
    // çıktıları: formal düzenek yok.
    let src = one_clock(AUTO, HS, "invariant: q == q");
    for mode in [
        SvaMode::None,
        SvaMode::Simulation,
        SvaMode::Inline,
        SvaMode::Separate,
    ] {
        let sv = emitted(&src, mode);
        assert!(!sv.contains("volt_reset_hold"), "{mode:?}:\n{sv}");
        assert!(!sv.contains("no mid-trace reset"), "{mode:?}:\n{sv}");
    }
}
