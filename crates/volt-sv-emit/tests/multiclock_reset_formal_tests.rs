//! `volt verify`'ın formal düzeneği çok saatli modülde (#581, ADR-0166):
//! iki ya da daha çok saat portlu modülün görevi `multiclock on` ile koşar,
//! saatler serbest girdidir. Düzenek her saatin alan reset'ini, reset'li
//! bütün saatler ilk kenarını görene dek basılı varsayar (saat başına bir
//! tutma bayrağı); bütün saatlerin reset'i varsayılır. 0.1.12
//! yalnız port listesinde üstteki saatin reset'ini, yalnız 0. adımda
//! varsayıyordu (`initial assume`): senkron reset bir kenarda etkili
//! olduğundan çözücü reset'i bir kenar görmeden bırakabiliyordu.
//!
//! Metin karşılaştırması ADR-0166'nın tanımladığı biçim içindir (ADR-0166
//! "Karar", düzenek bloğu). Davranış, yani çözücünün her register'ı
//! resetten başlatması, `volt-driver/tests/verify_multiclock_reset_tests.rs`'te
//! gerçek sby ile sınanır.

mod typed;

use crate::typed::emit_full;
use volt_span::FileId;
use volt_sv_emit::{CoverReach, SvaMode, COVER_HARNESS_STEPS};

fn parse(src: &str) -> volt_ast::SourceFile {
    let parsed = volt_syntax::parser::parse(FileId(0), src);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.error_codes());
    parsed.ast
}

fn emitted(src: &str, mode: SvaMode) -> String {
    let ast = parse(src);
    let out = emit_full(&ast, "t.volt", src, mode);
    let codes: Vec<&str> = out.diagnostics.iter().map(|d| d.code.as_str()).collect();
    assert!(codes.is_empty(), "{codes:?}");
    out.sv
}

fn formal(src: &str) -> String {
    emitted(src, SvaMode::Immediate)
}

/// İki saatli modül: `ra` `clk_a`'da `d`'yi örnekler, `c` `counter` saatinde
/// 0, 1, 2 sayar ve durur (#581'in en küçük biçimi `a`, `b` = senkron aktif
/// yüksek, sayaç `clk_b`'de). `raw`: tek anotasyonsuz ham reset portu, reset'li
/// bütün alanları besler (ADR-0065 §1).
fn two_clocks(a: &str, b: &str, raw: Option<&str>, counter: &str, contract: &str) -> String {
    let raw = raw
        .map(|r| format!("    in  rst   : {r}\n"))
        .unwrap_or_default();
    let (qd, other) = if counter == "clk_a" {
        ("A", "clk_b")
    } else {
        ("B", "clk_a")
    };
    let od = if other == "clk_a" { "A" } else { "B" };
    format!(
        "domain A {{ clock = posedge, reset = {a} }}\n\
         domain B {{ clock = posedge, reset = {b} }}\n\n\
         module Top {{\n    in  clk_a : clock @A\n    in  clk_b : clock @B\n{raw}    \
         in  d     : u2 @{od}\n    out qo    : u2 @{od}\n    out q     : u2 @{qd}\n\n    \
         reg({other}) r : u2 = 0\n    reg({counter}) c : u2 = 0\n    \
         on {other} {{\n        r <= d\n    }}\n    \
         on {counter} {{\n        if c != 2 {{\n            c <= c + 1\n        }}\n    }}\n    \
         qo = r\n    q = c\n\n    {contract}\n}}\n"
    )
}

const SYNC_HIGH: &str = "sync active_high";

fn flag(clk: &str) -> String {
    format!(
        "    logic volt_reset_hold_{clk};\n\
         \x20   initial volt_reset_hold_{clk} = 1'b1;\n\
         \x20   always @(posedge {clk}) volt_reset_hold_{clk} <= 1'b0;\n"
    )
}

#[test]
fn a_shared_reset_is_held_until_both_clocks_have_had_an_edge() {
    // #581'in en küçük biçimi: iki alan aynı otomatik `rst` portunu paylaşır.
    let sv = formal(&two_clocks(
        SYNC_HIGH,
        SYNC_HIGH,
        None,
        "clk_b",
        "cover: q == 3",
    ));
    let block = format!(
        "    // formal: hold every reset asserted until each clock has had an edge\n\
         {}{}\
         \x20   always @* if (volt_reset_hold_clk_a || volt_reset_hold_clk_b) assume (rst);\n\
         \n\
         \x20   // cover from",
        flag("clk_a"),
        flag("clk_b")
    );
    // Blok, kontrat bloğundan bir boş satırla ayrılır.
    assert!(sv.contains(&block), "{sv}");
    // 0.1.12'nin 0. adım varsayımı tutmanın içindedir (bayrak 0. adımda bir).
    assert!(!sv.contains("initial assume"), "{sv}");
    // Blok kontrat bloğundan önce gelir.
    let hold = sv.find("logic volt_reset_hold_clk_a;").expect("hold");
    let cover = sv.find("cover (q == 2'd3)").expect("cover");
    assert!(hold < cover, "{sv}");
}

#[test]
fn each_reset_keeps_its_polarity_and_waits_for_every_clock() {
    // A senkron aktif yüksek (`rst`), B aktif düşük (`rst_n`): iki otomatik
    // port. Kontrat `clk_a`'da örneklenir; `rst` yalnız `clk_a`'nın ilk
    // kenarına dek tutulsaydı, A bırakılınca `clk_b`'nin henüz kenar
    // görmemiş sayacı serbest değeriyle okunurdu (ADR-0166 ölçümü). Her
    // reset, iki bayraktan biri birken basılıdır.
    for b in ["sync active_low", "async active_low"] {
        let sv = formal(&two_clocks(
            SYNC_HIGH,
            b,
            None,
            "clk_b",
            "invariant: q != 3",
        ));
        for cond in ["rst", "!rst_n"] {
            assert!(
                sv.contains(&format!(
                    "    always @* if (volt_reset_hold_clk_a || volt_reset_hold_clk_b) \
                     assume ({cond});\n"
                )),
                "{b}:\n{sv}"
            );
        }
        assert!(!sv.contains("initial assume"), "{sv}");
    }
}

#[test]
fn a_raw_reset_holds_the_synchronizer_of_each_clock() {
    // Ham port yalnız register'ları besler: her alanın reset'i kendi
    // zincirinin çıkışıdır (ADR-0065 §2); iki zincir de iki saat ilk
    // kenarını görene dek basılıdır.
    let sv = formal(&two_clocks(
        SYNC_HIGH,
        SYNC_HIGH,
        Some("reset(sync, active_high)"),
        "clk_b",
        "cover: q == 3",
    ));
    for clk in ["clk_a", "clk_b"] {
        assert!(
            sv.contains(&format!(
                "    always @* if (volt_reset_hold_clk_a || volt_reset_hold_clk_b) \
                 assume (rst_sync_{clk}_stage1);\n"
            )),
            "{sv}"
        );
    }
    // Ham port bir örneğe gitmez: ADR-0163'ün ham port varsayımı yok.
    assert!(!sv.contains("assume (rst);"), "{sv}");
}

#[test]
fn three_clocks_hold_three_resets() {
    let src = "domain A { clock = posedge, reset = sync active_high }\n\
               domain B { clock = posedge, reset = async active_low }\n\
               domain C { clock = negedge, reset = sync active_high }\n\
               module Top { in clk_a : clock @A in clk_b : clock @B in clk_c : clock @C \
               in d : u2 @A in e : u2 @B out qa : u2 @A out qb : u2 @B out q : u2 @C \
               reg(clk_a) ra : u2 = 0 reg(clk_b) rb : u2 = 0 reg(clk_c) c : u2 = 0 \
               on clk_a { ra <= d } on clk_b { rb <= e } \
               on clk_c { if c != 2 { c <= c + 1 } } qa = ra qb = rb q = c cover: q == 3 }";
    let sv = formal(src);
    let all = "volt_reset_hold_clk_a || volt_reset_hold_clk_b || volt_reset_hold_clk_c";
    assert!(
        sv.contains(&format!("    always @* if ({all}) assume (!rst_n);\n")),
        "{sv}"
    );
    // `negedge` alanın bayrağı düşen kenarda iner; A ile C aynı otomatik
    // `rst` portunu paylaşır, varsayımı bir kez yazılır.
    assert!(
        sv.contains("    always @(negedge clk_c) volt_reset_hold_clk_c <= 1'b0;\n"),
        "{sv}"
    );
    assert_eq!(
        sv.matches(&format!("    always @* if ({all}) assume (rst);\n"))
            .count(),
        1,
        "{sv}"
    );
}

#[test]
fn a_domain_without_reset_gets_no_flag() {
    // Reset'siz alanın register'ı serbest başlar (başlangıç tasarımın
    // sorunudur, F4b); varsayım ve bayrak yalnız reset'li saate.
    let sv = formal(&two_clocks(
        SYNC_HIGH,
        "none",
        None,
        "clk_b",
        "cover: q == 3",
    ));
    assert!(
        sv.contains("    always @* if (volt_reset_hold_clk_a) assume (rst);\n"),
        "{sv}"
    );
    assert!(!sv.contains("volt_reset_hold_clk_b"), "{sv}");
}

#[test]
fn an_edgeless_clock_gets_no_flag() {
    // Kenarsız alanın (`clock = none`) saati bir kenar görmez ve flop
    // zamanlamaz (E3016): bayrağı inemezdi, reset'i hiçbir register'ı
    // sıfırlamaz. Görev yine çok saatlidir (iki saat portu); varsayım
    // yalnız kenarlı saatin bayrağıyla.
    let src = "domain A { clock = posedge, reset = sync active_high }\n\
               domain E { clock = none, reset = async active_low }\n\
               module Top { in clk_a : clock @A in clk_e : clock @E out q : u2 @A \
               reg(clk_a) c : u2 = 0 on clk_a { if c != 2 { c <= c + 1 } } \
               q = c cover: q == 3 }";
    let sv = formal(src);
    assert!(
        sv.contains("    always @* if (volt_reset_hold_clk_a) assume (rst);\n"),
        "{sv}"
    );
    assert!(!sv.contains("volt_reset_hold_clk_e"), "{sv}");
    assert!(!sv.contains("initial assume"), "{sv}");
}

#[test]
fn a_module_with_one_clock_keeps_the_step_zero_assumption() {
    // Tek saatli koşumda her adım bir kenardır (`multiclock off`): 0.1.12'nin
    // `initial assume`'u yeter ve formal SV değişmez.
    let src = "module Ctr { in clk : clock out q : u2 reg c : u2 = 0 \
               on clk { if c != 2 { c <= c + 1 } } q = c cover: q == 3 }";
    let sv = formal(src);
    assert!(
        sv.contains(
            "    // formal: assume reset in the first cycle (BMC init)\n    initial assume (rst);\n"
        ),
        "{sv}"
    );
    assert!(!sv.contains("volt_reset_hold"), "{sv}");
}

const CNT: &str =
    "extern module Cnt { in clk : clock @A in rst : reset(sync, active_high) out q : u2 }\n";

#[test]
fn a_raw_reset_to_an_instance_shares_the_flags_of_its_clocks() {
    // ADR-0163'ün ham port tutması ADR-0166'nın bayraklarını okur: bayrak
    // saat başına bir kez bildirilir.
    let src = format!(
        "domain A {{ clock = posedge, reset = sync active_high }}\n\
         domain B {{ clock = posedge, reset = sync active_high }}\n{CNT}\
         module Top {{ in clk_a : clock @A in clk_b : clock @B in rst : reset(sync, active_high) \
         in d : bool @B out q : u2 @A out e : bool @B \
         let c = Cnt {{ clk: clk_a, rst: rst }} q = c.q \
         reg r : bool @B = false on clk_b {{ r <= d }} e = r cover: q == 3 }}"
    );
    let sv = formal(&src);
    for clk in ["clk_a", "clk_b"] {
        assert_eq!(
            sv.matches(&format!("logic volt_reset_hold_{clk};")).count(),
            1,
            "{sv}"
        );
        assert!(
            sv.contains(&format!(
                "    always @* if (volt_reset_hold_clk_a || volt_reset_hold_clk_b) \
                 assume (rst_sync_{clk}_stage1);\n"
            )),
            "{sv}"
        );
    }
    // Ham port beslediği iki saatin bayraklarıyla (ADR-0163).
    assert!(
        sv.contains(
            "    always @* if (volt_reset_hold_clk_a || volt_reset_hold_clk_b) assume (rst);\n"
        ),
        "{sv}"
    );
}

/// İki saatli modülde AsyncFifo ve kendi kontratı (`examples/hybrid_accel`
/// biçimi).
fn fifo_top(contract: &str) -> String {
    format!(
        "domain W {{ clock = posedge, reset = sync active_high }}\n\
         domain R {{ clock = posedge, reset = sync active_high }}\n\
         module Top {{ in wclk : clock @W in rclk : clock @R \
         in din : u8 @W in push : bool @W in pop : bool @R \
         out dout : u8 @R out full : bool @W out empty : bool @R \
         let fifo = AsyncFifo<u8, 4> {{ wr_clk: wclk, wr_data: din, wr_en: push, \
         rd_clk: rclk, rd_en: pop }} \
         full = fifo.wr_full dout = fifo.rd_data empty = fifo.rd_empty {contract} }}"
    )
}

#[test]
fn the_no_mid_trace_reset_assumption_waits_for_the_hold() {
    // Çift saatli primitif her kenarda reset'i bırakılmış varsayar
    // ("no mid-trace reset"); reset ilk kenara dek basılıyken bu varsayım
    // ilk kenarda tutmayla çelişirdi ve saat hiç kenar göremezdi. ADR-0166:
    // varsayım bütün tutma bayrakları inince başlar.
    let sv = formal(&fifo_top(
        "reg(rclk) c : u2 = 0 on rclk { if c != 2 { c <= c + 1 } } cover: c == 3",
    ));
    for clk in ["wclk", "rclk"] {
        assert!(
            sv.contains(&format!(
                "    always @(posedge {clk}) if (!(volt_reset_hold_wclk || volt_reset_hold_rclk)) \
                 assume (!(rst)); // formal: no mid-trace reset\n"
            )),
            "{sv}"
        );
        assert!(
            !sv.contains(&format!(
                "always @(posedge {clk}) assume (!(rst)); // formal: no mid-trace reset"
            )),
            "{sv}"
        );
    }
    assert!(
        sv.contains(
            "    always @* if (volt_reset_hold_wclk || volt_reset_hold_rclk) assume (rst);\n"
        ),
        "{sv}"
    );
}

#[test]
fn two_primitives_on_the_same_clocks_assume_no_mid_trace_reset_once() {
    // İki AsyncFifo aynı iki saatte: her saatin varsayımı bir kez yazılır.
    let src = "domain W { clock = posedge, reset = sync active_high }\n\
               domain R { clock = posedge, reset = sync active_high }\n\
               module Top { in wclk : clock @W in rclk : clock @R \
               in din : u8 @W in push : bool @W in pop : bool @R \
               out d0 : u8 @R out d1 : u8 @R \
               let f0 = AsyncFifo<u8, 4> { wr_clk: wclk, wr_data: din, wr_en: push, \
               rd_clk: rclk, rd_en: pop } \
               let f1 = AsyncFifo<u8, 4> { wr_clk: wclk, wr_data: din, wr_en: push, \
               rd_clk: rclk, rd_en: pop } \
               d0 = f0.rd_data d1 = f1.rd_data }";
    let sv = formal(src);
    for clk in ["wclk", "rclk"] {
        assert_eq!(
            sv.matches(&format!(
                "    always @(posedge {clk}) if (!(volt_reset_hold_wclk || volt_reset_hold_rclk)) \
                 assume (!(rst)); // formal: no mid-trace reset\n"
            ))
            .count(),
            1,
            "{sv}"
        );
    }
}

#[test]
fn a_module_whose_contracts_are_all_built_in_gets_the_hold_too() {
    // Kontratları yalnız primitiften gelen iki saatli modülün görevi de
    // resetten başlar (`tests/ui/pass/27_async_fifo.volt` biçimi).
    let sv = formal(&fifo_top(""));
    assert!(
        sv.contains(
            "    always @* if (volt_reset_hold_wclk || volt_reset_hold_rclk) assume (rst);\n"
        ),
        "{sv}"
    );
    assert!(
        sv.contains(
            "    always @(posedge rclk) if (!(volt_reset_hold_wclk || volt_reset_hold_rclk)) \
             assume (!(rst)); // formal: no mid-trace reset\n"
        ),
        "{sv}"
    );
}

#[test]
fn a_dual_clock_primitive_on_one_clock_gates_its_assumption_by_its_clock() {
    // Tek saat portlu modülde (iki taraf aynı saat) koşum `multiclock off`;
    // bu dosyanın çok saatli tutması yoktur. Kapısız varsayım (bu testin
    // 0.1.14'te beklediği biçim) 0. adımda `initial assume` ile çelişiyordu
    // (#612, PREUNSAT): ADR-0169 onu o saatin bayrağıyla kapılar.
    let src = "module Top { in clk : clock in din : u8 in push : bool in pop : bool \
               out dout : u8 out full : bool \
               let fifo = AsyncFifo<u8, 4> { wr_clk: clk, wr_data: din, wr_en: push, \
               rd_clk: clk, rd_en: pop } full = fifo.wr_full dout = fifo.rd_data }";
    let sv = formal(src);
    assert!(
        sv.contains(
            "    always @(posedge clk) if (!(volt_reset_hold_clk)) assume (!(rst)); \
             // formal: no mid-trace reset\n"
        ),
        "{sv}"
    );
    assert!(
        !sv.contains("always @(posedge clk) assume (!(rst)); // formal: no mid-trace reset"),
        "{sv}"
    );
    assert!(
        !sv.contains("hold every reset asserted until each clock has had an edge"),
        "{sv}"
    );
}

#[test]
fn volt_build_and_the_sva_outputs_get_no_hold() {
    // `volt build` (SVA yok), simülasyon izleyicileri (ADR-0064, reset'i
    // testbench sürer) ve `--sva` çıktıları değişmez.
    let src = two_clocks(SYNC_HIGH, SYNC_HIGH, None, "clk_b", "cover: q == 3");
    for mode in [
        SvaMode::None,
        SvaMode::Simulation,
        SvaMode::Inline,
        SvaMode::Separate,
    ] {
        let sv = emitted(&src, mode);
        assert!(!sv.contains("volt_reset_hold"), "{mode:?}:\n{sv}");
    }
    let sv = emitted(&fifo_top(""), SvaMode::Simulation);
    assert!(!sv.contains("volt_reset_hold"), "{sv}");
}

#[test]
fn a_module_without_contracts_gets_no_harness() {
    let src = two_clocks(SYNC_HIGH, SYNC_HIGH, None, "clk_b", "");
    let sv = formal(&src);
    assert!(!sv.contains("assume"), "{sv}");
    assert!(!sv.contains("volt_reset_hold"), "{sv}");
}

#[test]
fn the_hold_flags_take_free_names() {
    let src = "domain A { clock = posedge, reset = sync active_high }\n\
               domain B { clock = posedge, reset = sync active_high }\n\
               module Top { in clk_a : clock @A in clk_b : clock @B \
               in volt_reset_hold_clk_b : u2 @B out q : u2 @B \
               reg(clk_b) c : u2 = 0 on clk_b { c <= volt_reset_hold_clk_b } q = c cover: q == 3 }";
    let sv = formal(src);
    assert!(sv.contains("    logic volt_reset_hold_clk_b_2;\n"), "{sv}");
    assert!(
        sv.contains(
            "    always @* if (volt_reset_hold_clk_a || volt_reset_hold_clk_b_2) assume (rst);\n"
        ),
        "{sv}"
    );
}

/// Otomatik sayaç cover'ı (`c == 5`, 0'dan 5 artış) port listesinde üstteki
/// saatte: ADR-0086 alt sınırı 5 kenar + düzenek ofseti. Tutma alt sınırı
/// değiştirmez: reset'ten 5 kenar yine gerekir ve çok saatli koşum kenar
/// başına daha çok adım harcar (ölçüm ADR-0166'da).
#[test]
fn the_cover_depth_bound_is_unchanged_by_the_domain_hold() {
    let src = "domain A { clock = posedge, reset = sync active_high }\n\
               domain B { clock = posedge, reset = sync active_high }\n\
               module Ctr { in clk_a : clock @A in clk_b : clock @B in d : bool @B \
               out q : u3 @A out e : bool @B reg(clk_a) c : u3 = 0 \
               on clk_a { if c != 5 { c <= c + 1 } } q = c \
               reg(clk_b) r : bool = false on clk_b { r <= d } e = r }";
    let ast = parse(src);
    let out = emit_full(&ast, "t.volt", src, SvaMode::Immediate);
    let reach = out
        .sva_props
        .iter()
        .find_map(|p| {
            p.auto
                .as_ref()
                .filter(|a| a.text == "c == 5")
                .map(|a| a.reach)
        })
        .unwrap_or_else(|| panic!("otomatik cover yok: {:?}", out.sva_props));
    assert_eq!(reach, CoverReach::MinDepth(5 + COVER_HARNESS_STEPS));
}
