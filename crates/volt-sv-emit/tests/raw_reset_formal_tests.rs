//! `volt verify`'ın formal düzeneğinde ham reset (#563, ADR-0163): bir ham
//! reset portu bir örneğe (extern ya da Volt modülü) olduğu gibi gidiyorsa
//! düzenek onu, beslediği her saatin ilk kenarına dek basılı varsayar.
//! Senkronizörün çıkışı için yazılan `initial assume` (F4b, ADR-0086)
//! extern'in ham reset'ini sınırlamaz; senkronizörün flop'ları serbest
//! başlar ve çözücü extern'i sıfırlanmamış bir durumdan başlatabilirdi.
//!
//! Metin karşılaştırması ADR-0163'ün tanımladığı biçim içindir (ADR-0163
//! "Karar", düzenek bloğu). Davranış, yani çözücünün extern'i resetten
//! başlatması, `volt-driver/tests/verify_extern_reset_tests.rs`'te gerçek
//! sby ile sınanır.

mod typed;

use crate::typed::emit_full;
use volt_span::FileId;
use volt_sv_emit::{CoverReach, SvaMode, COVER_HARNESS_STEPS};

fn parse(src: &str) -> volt_ast::SourceFile {
    let parsed = volt_syntax::parser::parse(FileId(0), src);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.error_codes());
    parsed.ast
}

fn formal(src: &str) -> String {
    emitted(src, SvaMode::Immediate)
}

fn emitted(src: &str, mode: SvaMode) -> String {
    let ast = parse(src);
    let out = emit_full(&ast, "t.volt", src, mode);
    let codes: Vec<&str> = out.diagnostics.iter().map(|d| d.code.as_str()).collect();
    assert!(codes.is_empty(), "{codes:?}");
    out.sv
}

/// Savunma testi (`typed::defense`): ön uç girdiyi `rejected_by` ile
/// reddeder, sürücü onu üreticiye vermez; üretici yine de çağrılır.
fn formal_rejected(src: &str, rejected_by: &str) -> String {
    let ast = parse(src);
    let out =
        typed::defense::emit_full_rejected(&ast, "t.volt", src, SvaMode::Immediate, rejected_by);
    let codes: Vec<&str> = out.diagnostics.iter().map(|d| d.code.as_str()).collect();
    assert!(codes.is_empty(), "{codes:?}");
    out.sv
}

const CNT: &str =
    "extern module Cnt {\n    in  clk : clock\n    in  rst : reset(sync, active_high)\n    \
                   out q   : u2\n}\n";

/// #563'ün en küçük biçimi (tests/real_bugs/563): senkron, aktif yüksek
/// ham reset doğrudan extern'e gider; modülün register'ı yok.
fn min_cover() -> String {
    format!(
        "{CNT}module Top {{\n    in  clk : clock\n    in  rst : reset(sync, active_high)\n    \
         out q   : u2\n    let c = Cnt {{ clk: clk, rst: rst }}\n    q = c.q\n    cover: q == 3\n}}\n"
    )
}

#[test]
fn sync_raw_reset_to_an_extern_is_held_until_the_first_edge() {
    let sv = formal(&min_cover());
    // Senkronizörün varsayımı kalır (F4b), ham port onun yanına gelir.
    assert!(
        sv.contains("    initial assume (rst_sync_clk_stage1);\n"),
        "{sv}"
    );
    let block = "    logic volt_reset_hold_clk;\n\
                 \x20   initial volt_reset_hold_clk = 1'b1;\n\
                 \x20   always @(posedge clk) volt_reset_hold_clk <= 1'b0;\n\
                 \x20   always @* if (volt_reset_hold_clk) assume (rst);\n";
    assert!(sv.contains(block), "{sv}");
    assert!(
        sv.contains("// formal: 'rst' reaches an instance without the reset synchronizer"),
        "{sv}"
    );
    // Blok kontrat bloklarından önce, senkronizör varsayımından sonra gelir.
    let harness = sv
        .find("initial assume (rst_sync_clk_stage1)")
        .expect("F4b");
    let hold = sv.find("logic volt_reset_hold_clk;").expect("hold");
    let cover = sv.find("cover (q == 2'd3)").expect("cover");
    assert!(harness < hold && hold < cover, "{sv}");
}

#[test]
fn async_active_low_raw_reset_is_assumed_low() {
    let src = "domain D { clock = posedge, reset = async active_low }\n\
               extern module Cnt { in clk : clock @D in rst_n : reset(async, active_low) out q : u2 }\n\
               module Top { in clk : clock @D in rst_n : reset(async, active_low) out q : u2 \
               let c = Cnt { clk: clk, rst_n: rst_n } q = c.q invariant: q != 3 }";
    let sv = formal(src);
    assert!(
        sv.contains("    initial assume (!rst_sync_clk_stage1);\n"),
        "{sv}"
    );
    assert!(
        sv.contains("    always @* if (volt_reset_hold_clk) assume (!rst_n);\n"),
        "{sv}"
    );
}

#[test]
fn active_low_port_in_an_active_high_domain_keeps_the_port_polarity() {
    // Zincir ham portun polaritesiyle etkinleşir (reset_sync::synchronizer_block);
    // varsayım da portun polaritesidir, alanınki değil.
    let src = "domain D { clock = posedge, reset = async active_high }\n\
               extern module E { in clk : clock @D in rst_n : reset(async, active_low) out q : u2 }\n\
               module Top { in clk : clock @D in rst_n : reset(async, active_low) out q : u2 \
               let e = E { clk: clk, rst_n: rst_n } q = e.q invariant: q != 3 }";
    let sv = formal_rejected(src, "E3003");
    assert!(
        sv.contains("    initial assume (rst_sync_clk_stage1);\n"),
        "{sv}"
    );
    assert!(
        sv.contains("    always @* if (volt_reset_hold_clk) assume (!rst_n);\n"),
        "{sv}"
    );
}

#[test]
fn a_negedge_clock_holds_until_its_falling_edge() {
    let src = "domain N { clock = negedge, reset = sync active_high }\n\
               extern module Cnt { in clk : clock @N in rst : reset(sync, active_high) out q : u2 }\n\
               module Top { in clk : clock @N in rst : reset(sync, active_high) out q : u2 \
               let c = Cnt { clk: clk, rst: rst } q = c.q invariant: q != 3 }";
    let sv = formal(src);
    assert!(
        sv.contains("    always @(negedge clk) volt_reset_hold_clk <= 1'b0;\n"),
        "{sv}"
    );
}

#[test]
fn a_raw_reset_feeding_two_clocks_waits_for_both_edges() {
    let src = "domain A { clock = posedge, reset = sync active_high }\n\
               domain B { clock = posedge, reset = sync active_high }\n\
               extern module Cnt { in clk : clock @A in rst : reset(sync, active_high) out q : u2 }\n\
               module Top { in clk_a : clock @A in clk_b : clock @B in rst : reset(sync, active_high) \
               in d : bool @B out q : u2 @A out e : bool @B \
               let c = Cnt { clk: clk_a, rst: rst } q = c.q \
               reg r : bool @B = false on clk_b { r <= d } e = r cover: q == 3 }";
    let sv = formal(src);
    for clk in ["clk_a", "clk_b"] {
        assert!(
            sv.contains(&format!(
                "    always @(posedge {clk}) volt_reset_hold_{clk} <= 1'b0;\n"
            )),
            "{sv}"
        );
    }
    assert!(
        sv.contains(
            "    always @* if (volt_reset_hold_clk_a || volt_reset_hold_clk_b) assume (rst);\n"
        ),
        "{sv}"
    );
    assert!(
        sv.contains("until the first edge of 'clk_a' and 'clk_b'"),
        "{sv}"
    );
}

#[test]
fn two_raw_ports_each_hold_their_own_clock() {
    let src = "domain A { clock = posedge, reset = sync active_high }\n\
               domain B { clock = posedge, reset = async active_low }\n\
               extern module Ea { in clk : clock @A in rst : reset(sync, active_high) out q : u2 }\n\
               extern module Eb { in clk : clock @B in rst_n : reset(async, active_low) out q : u2 }\n\
               module Top { in clk_a : clock @A in clk_b : clock @B \
               in rst_a : reset(sync, active_high) @A in rst_b : reset(async, active_low) @B \
               out qa : u2 @A out qb : u2 @B \
               let a = Ea { clk: clk_a, rst: rst_a } let b = Eb { clk: clk_b, rst_n: rst_b } \
               qa = a.q qb = b.q invariant: qa != 3 }";
    let sv = formal(src);
    assert!(
        sv.contains("    always @* if (volt_reset_hold_clk_a) assume (rst_a);\n"),
        "{sv}"
    );
    assert!(
        sv.contains("    always @* if (volt_reset_hold_clk_b) assume (!rst_b);\n"),
        "{sv}"
    );
}

#[test]
fn a_raw_reset_to_a_volt_child_is_held_too() {
    // Kontratsız çocuğun kendi senkronizörü serbest başlar; ebeveynin
    // varsayımı onun zincirini ham port üzerinden basar (ADR-0163).
    let src = "module Child { in clk : clock in rst : reset(sync, active_high) out q : u2 \
               reg c : u2 = 0 on clk { if c == 0 { c <= 1 } else if c == 1 { c <= 2 } } q = c }\n\
               module Top { in clk : clock in rst : reset(sync, active_high) out q : u2 \
               let k = Child { clk: clk, rst: rst } q = k.q cover: q == 3 }";
    let sv = formal(src);
    assert!(
        sv.contains("    always @* if (volt_reset_hold_clk) assume (rst);\n"),
        "{sv}"
    );
}

#[test]
fn a_raw_reset_that_feeds_only_the_registers_adds_nothing() {
    // ADR-0163: Volt'un kendi register'ları senkronizörden sıfırlanır; ham
    // port bir örneğe gitmiyorsa düzenek değişmez (çıktı 0.1.12 ile aynı).
    let src = "module Ctr { in clk : clock in rst : reset(sync, active_high) out q : u3 \
               cover: q == 5 reg c : u3 = 0 on clk { if c != 5 { c <= c + 1 } } q = c }";
    let sv = formal(src);
    assert!(
        sv.contains("    initial assume (rst_sync_clk_stage1);\n"),
        "{sv}"
    );
    assert!(!sv.contains("volt_reset_hold"), "{sv}");
    assert!(!sv.contains("assume (rst)"), "{sv}");
}

#[test]
fn a_module_on_the_automatic_reset_adds_nothing() {
    // Ham port yok: otomatik `rst` portu düzeneğin kendi varsayımıdır
    // (`initial assume (rst)`), extern ona bağlanamaz.
    let src = "extern module E { in clk : clock in a : u2 out q : u2 }\n\
               module Auto { in clk : clock in a : u2 out q : u2 out s : u2 \
               let e = E { clk: clk, a: a } s = e.q \
               reg x : u2 = 0 on clk { x <= x + 1 } q = x invariant: q <= 3 }";
    let sv = formal(src);
    assert!(sv.contains("    initial assume (rst);\n"), "{sv}");
    assert!(!sv.contains("volt_reset_hold"), "{sv}");
}

#[test]
fn a_domain_without_reset_gets_no_assumption() {
    let src = "domain D { clock = posedge, reset = none }\n\
               extern module E { in clk : clock @D in a : u2 out q : u2 }\n\
               module Top { in clk : clock @D in a : u2 out q : u2 \
               let e = E { clk: clk, a: a } q = e.q invariant: q != 3 }";
    let sv = formal(src);
    assert!(!sv.contains("assume"), "{sv}");
    assert!(!sv.contains("volt_reset_hold"), "{sv}");
}

#[test]
fn a_module_without_contracts_gets_no_harness() {
    let src = format!(
        "{CNT}module Top {{ in clk : clock in rst : reset(sync, active_high) out q : u2 \
         let c = Cnt {{ clk: clk, rst: rst }} q = c.q }}"
    );
    let sv = formal(&src);
    assert!(!sv.contains("assume"), "{sv}");
    assert!(!sv.contains("volt_reset_hold"), "{sv}");
}

#[test]
fn only_volt_verify_gets_the_hold() {
    // ADR-0163: `volt build` (SVA yok), simülasyon izleyicileri (ADR-0064,
    // reset'i testbench sürer) ve `--sva` çıktıları değişmez.
    for mode in [
        SvaMode::None,
        SvaMode::Simulation,
        SvaMode::Inline,
        SvaMode::Separate,
    ] {
        let sv = emitted(&min_cover(), mode);
        assert!(!sv.contains("volt_reset_hold"), "{mode:?}:\n{sv}");
    }
}

#[test]
fn the_hold_register_takes_a_free_name() {
    let src = format!(
        "{CNT}module Top {{ in clk : clock in rst : reset(sync, active_high) \
         in volt_reset_hold_clk : bool out q : u2 out b : bool \
         let c = Cnt {{ clk: clk, rst: rst }} q = c.q b = volt_reset_hold_clk cover: q == 3 }}"
    );
    let sv = formal(&src);
    assert!(
        sv.contains("    always @* if (volt_reset_hold_clk_2) assume (rst);\n"),
        "{sv}"
    );
    assert!(sv.contains("    logic volt_reset_hold_clk_2;\n"), "{sv}");
}

/// Otomatik sayaç cover'ı (`c == 5`, 0'dan 5 artış): ADR-0086 alt sınırı
/// 5 kenar + düzenek ofseti. Ham port bir örneğe giderse düzenek onu ilk
/// kenara dek basar ve register'lar senkronizörün iki aşaması kadar geç
/// bırakılır (ADR-0163 ölçümü: ilk ulaşılan adım 7 → 9).
fn auto_cover_reach(src: &str) -> CoverReach {
    let ast = parse(src);
    let out = emit_full(&ast, "t.volt", src, SvaMode::Immediate);
    out.sva_props
        .iter()
        .find_map(|p| {
            p.auto
                .as_ref()
                .filter(|a| a.text == "c == 5")
                .map(|a| a.reach)
        })
        .unwrap_or_else(|| panic!("otomatik cover yok: {:?}", out.sva_props))
}

const COUNTER: &str = "reg c : u3 = 0 on clk { if c != 5 { c <= c + 1 } } q = c";

#[test]
fn the_cover_depth_bound_counts_the_held_reset() {
    let plain = format!(
        "module Ctr {{ in clk : clock in rst : reset(sync, active_high) out q : u3 {COUNTER} }}"
    );
    assert_eq!(
        auto_cover_reach(&plain),
        CoverReach::MinDepth(5 + COVER_HARNESS_STEPS)
    );
    let held = format!(
        "{CNT}module Ctr {{ in clk : clock in rst : reset(sync, active_high) out q : u3 \
         out p : u2 let x = Cnt {{ clk: clk, rst: rst }} p = x.q {COUNTER} }}"
    );
    assert_eq!(
        auto_cover_reach(&held),
        CoverReach::MinDepth(5 + COVER_HARNESS_STEPS + 2)
    );
}

#[test]
fn an_instance_that_does_not_read_the_raw_reset_adds_nothing() {
    // ADR-0163: varsayım ham portu okuyan bir bağlama içindir. Extern
    // yalnız saati ve veriyi alır; ham port yalnız register'lara gider,
    // onlar zincirle sıfırlanır (F4b'nin varsayımı yeter). Mutasyon
    // geçidinin kaçırdığı `reaches_instance`'taki `==` → `!=` için.
    let src = "extern module E { in clk : clock in a : u2 out q : u2 }\n\
               module Ctr { in clk : clock in rst : reset(sync, active_high) in a : u2 \
               out q : u3 out s : u2 let e = E { clk: clk, a: a } s = e.q \
               cover: q == 5 reg c : u3 = 0 on clk { if c != 5 { c <= c + 1 } } q = c }";
    let sv = formal(src);
    assert!(
        sv.contains("    initial assume (rst_sync_clk_stage1);\n"),
        "{sv}"
    );
    assert!(!sv.contains("volt_reset_hold"), "{sv}");
    assert!(!sv.contains("assume (rst)"), "{sv}");
}
