//! Üreticide varsayım yok (ADR-0098 eki 2): SV üretimi her flop'un saat
//! kenarını ve reset dalını kaynaktan türetir; türetemediği girdiyi
//! üretimden önce reddeder (flop denetimi). Bu testlerin çoğu savunma
//! testidir (`typed::defense`): ön uç girdiyi reddeder (E3016, E3002,
//! çıkış portu E0020), sürücü onu üreticiye vermez; yardımcı reddi
//! doğrulayıp üreticiyi yine de çağırır. Denetim olmasaydı bu girdiler
//! `posedge` ya da boş reset dallı flop olurdu.

mod typed;

use crate::typed::{defense, emit_full};
use volt_span::FileId;
use volt_sv_emit::SvaMode;

/// Ayrıştırır (parser hatasız olmalı) ve üretir; üretilen SV ve tanı
/// kodları. `rejected_by` verilirse savunma testidir: ön uç girdiyi o
/// kodla reddeder (`typed::defense`).
fn emit_audited(src: &str, mode: SvaMode, rejected_by: Option<&str>) -> (String, Vec<String>) {
    let parsed = volt_syntax::parser::parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "parse hatasız olmalı: {:?}",
        parsed.error_codes()
    );
    let out = match rejected_by {
        Some(code) => defense::emit_full_rejected(&parsed.ast, "test.volt", src, mode, code),
        None => emit_full(&parsed.ast, "test.volt", src, mode),
    };
    let codes = out
        .diagnostics
        .iter()
        .map(|d| d.code.as_str().to_string())
        .collect();
    (out.sv, codes)
}

/// Savunma testinin tanıları (ön uç girdiyi `rejected_by` ile reddeder).
fn messages(src: &str, mode: SvaMode, rejected_by: &str) -> Vec<String> {
    let parsed = volt_syntax::parser::parse(FileId(0), src);
    defense::emit_full_rejected(&parsed.ast, "test.volt", src, mode, rejected_by)
        .diagnostics
        .iter()
        .map(|d| {
            let notes: Vec<&str> = d.notes.iter().map(|n| n.text.as_str()).collect();
            format!(
                "{} {} | {} | {}",
                d.code.as_str(),
                d.message,
                d.help.as_deref().unwrap_or(""),
                notes.join(" / ")
            )
        })
        .collect()
}

const ASYNC: &str = "domain Async { clock = none }\n";

#[test]
fn edgeless_on_block_is_refused_before_generation() {
    let src = format!(
        "{ASYNC}module M {{\n    in clk : clock @Async\n    in d : u8\n    out q : u8\n    \
         reg r : u8 = 0\n    on clk {{ r <= d }}\n    q = r\n}}\n"
    );
    let (sv, codes) = emit_audited(&src, SvaMode::None, Some("E3016"));
    assert_eq!(codes, ["E3016"], "{sv}");
    assert!(!sv.contains("posedge"), "{sv}");
    let msgs = messages(&src, SvaMode::None, "E3016");
    assert!(msgs[0].contains("compiler bug"), "{msgs:?}");
}

#[test]
fn edgeless_sync_destination_and_capture_are_refused() {
    let dst = format!(
        "{ASYNC}domain Fast {{ clock = posedge }}\nmodule M {{\n    in aclk : clock @Async\n    \
         in fclk : clock @Fast\n    in d : bool @Fast\n    out q : bool @Async\n    q = sync(d, aclk)\n}}\n"
    );
    let (sv, codes) = emit_audited(&dst, SvaMode::None, Some("E3016"));
    assert_eq!(codes, ["E3016"], "{sv}");
    let src = format!(
        "{ASYNC}domain Fast {{ clock = posedge }}\nmodule M {{\n    in aclk : clock @Async\n    \
         in fclk : clock @Fast\n    in d : bool @Async\n    out q : bool @Fast\n    q = sync(d, fclk)\n}}\n"
    );
    let (sv, codes) = emit_audited(&src, SvaMode::None, Some("E3016"));
    assert_eq!(codes, ["E3016"], "{sv}");
}

#[test]
fn edgeless_builtin_clock_is_refused() {
    let src = format!(
        "{ASYNC}module M {{\n    in clk : clock @Async\n    in d : u8\n    in we : bool\n    \
         out q : u8\n    let f = SyncFifo<u8, 4> {{ clk: clk, wr_data: d, wr_en: we, rd_en: true }}\n    \
         q = f.rd_data\n}}\n"
    );
    let (sv, codes) = emit_audited(&src, SvaMode::None, Some("E3016"));
    assert_eq!(codes, ["E3016"], "{sv}");
}

#[test]
fn edgeless_contract_clock_is_refused_only_when_contracts_are_emitted() {
    let src = format!(
        "{ASYNC}module M {{\n    in clk : clock @Async\n    in a : u8\n    out y : u8\n    \
         y = a\n    invariant: y == a\n}}\n"
    );
    // Yalnız RTL: kontrat üretilmez, flop yok.
    let (_, codes) = emit_audited(&src, SvaMode::None, Some("E3016"));
    assert!(codes.is_empty(), "{codes:?}");
    for mode in [SvaMode::Separate, SvaMode::Inline, SvaMode::Immediate] {
        let (sv, codes) = emit_audited(&src, mode, Some("E3016"));
        assert_eq!(codes, ["E3016"], "{mode:?}: {sv}");
    }
}

#[test]
fn output_port_flop_in_a_reset_domain_is_refused() {
    let src = "module M {\n    in clk : clock\n    in d : u8\n    out q : u8\n    \
               on clk { q <= d }\n}\n";
    let (sv, codes) = emit_audited(src, SvaMode::None, Some("E0020"));
    assert_eq!(codes, ["E0020"], "{sv}");
    assert!(!sv.contains("if (rst) begin\n        end"), "{sv}");
}

#[test]
fn wire_flop_in_a_reset_domain_is_refused() {
    // Parser E0020'yi verir; tanısı atılan AST yine üretilmez.
    let src = "module M {\n    in clk : clock\n    in d : u8\n    out q : u8\n    \
               wire w : u8\n    on clk { w <= d }\n    q = w\n}\n";
    let parsed = volt_syntax::parser::parse(FileId(0), src);
    let out = emit_full(&parsed.ast, "test.volt", src, SvaMode::None);
    let codes: Vec<&str> = out.diagnostics.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, ["E0020"], "{}", out.sv);
}

#[test]
fn reset_free_domain_and_registers_are_generated_unchanged() {
    // `reset = none` alanında reset dalı yoktur (kaynakta açıkça
    // reset'siz); register'lar reset değerini bildirimden alır.
    let src = "domain Free { clock = negedge, reset = none }\nmodule M {\n    \
               in clk : clock @Free\n    in d : u8 @Free\n    out q : u8 @Free\n    \
               reg r : u8 @Free = 3\n    on clk { r <= d }\n    q = r\n}\n";
    let (sv, codes) = emit_audited(src, SvaMode::None, None);
    assert!(codes.is_empty(), "{codes:?}");
    assert!(
        sv.contains("always_ff @(negedge clk) begin\n        r <= d;"),
        "{sv}"
    );
}

#[test]
fn clock_annotated_with_another_clock_takes_that_clock_domain() {
    // `@c1` başka bir saat portunun adı: alanı o saatinkidir. Eskiden
    // alan tablosunda bulunamayınca varsayılan (posedge) yazılıyordu.
    let src = "domain Neg { clock = negedge }\nmodule M {\n    in c1 : clock @Neg\n    \
               in c2 : clock @c1\n    in d : u8 @Neg\n    out q : u8 @Neg\n    \
               reg r : u8 @Neg = 0\n    on c2 { r <= d }\n    q = r\n}\n";
    let (sv, codes) = emit_audited(src, SvaMode::None, None);
    assert!(codes.is_empty(), "{codes:?}");
    assert!(sv.contains("always_ff @(negedge c2)"), "{sv}");
}

#[test]
fn clock_annotation_cycle_is_refused() {
    let src = "module M {\n    in c1 : clock @c2\n    in c2 : clock @c1\n    in d : u8 @c1\n    \
               out q : u8 @c1\n    reg r : u8 @c1 = 0\n    on c2 { r <= d }\n    q = r\n}\n";
    let (sv, codes) = emit_audited(src, SvaMode::None, Some("E3002"));
    assert_eq!(codes, ["E3002"], "{sv}");
}

#[test]
fn on_block_triggered_by_a_non_clock_signal_is_refused() {
    // Tetikleyici saat portu değil: alanı kaynaktan türetilemez. Eskiden
    // ilk saatin kenarı ve reset'i alınıyordu.
    let src = "module M {\n    in clk : clock\n    in d : bool\n    out q : u8\n    \
               reg r : u8 = 0\n    on d { r <= 1 }\n    q = r\n}\n";
    let (sv, codes) = emit_audited(src, SvaMode::None, Some("E3002"));
    assert_eq!(codes, ["E3002"], "{sv}");
}

/// `match` kolu tasarıma yazılmazsa (sv-mapping.md §19.1, W2014) içindeki
/// yazma reset dalına girmez, denetim de onu görmez. Denetim modülün
/// bağlamı kurulmadan koşar: kolun ölü olduğu sınananın tipinden değil,
/// desenlerden çıkar (HIR'la aynı kural, `match_cover::dead_arms`). Enum
/// sınananda: önceki kolun adlandırdığı varyantı ikinci kez adlandıran
/// kol ve enum tipli `const` adının (ADR-0085) kapsadığı kol ölüdür.
fn enum_flop(arms: &str) -> String {
    format!(
        "enum E {{ A, B, C }}\nconst FIRST : E = E::A\nmodule M {{\n    in clk : clock\n    in e : E\n    in d : u8\n    out q : u8\n    reg r : u8 = 0\n    on clk {{\n        match e {{\n{arms}\n        }}\n    }}\n    q = r\n}}\n"
    )
}

#[test]
fn port_written_in_a_live_enum_arm_is_refused() {
    let src = enum_flop(
        "            E::A => { r <= d }\n            E::B => { q <= d }\n            E::C => { r <= 0 }",
    );
    let (sv, codes) = emit_audited(&src, SvaMode::None, Some("E0020"));
    assert_eq!(codes, ["E0020"], "{sv}");
}

#[test]
fn port_written_in_a_covered_enum_arm_is_not_audited() {
    for (form, arms) in [
        (
            "variant",
            "            E::A => { r <= d }\n            E::B => { r <= 1 }\n            E::A => { q <= d }\n            E::C => { r <= 0 }",
        ),
        (
            "const",
            "            FIRST => { r <= d }\n            E::A => { q <= d }\n            E::B => { r <= 1 }\n            E::C => { r <= 0 }",
        ),
    ] {
        let (sv, codes) = emit_audited(&enum_flop(arms), SvaMode::None, Some("E0020"));
        assert!(codes.is_empty(), "{form}: {codes:?}\n{sv}");
        assert!(!sv.contains("q <="), "{form}: {sv}");
    }
}

/// `if` dalındaki yazma da denetlenir (`written_targets_if`).
#[test]
fn port_written_in_an_if_branch_is_refused() {
    let src =
        "module M {\n    in clk : clock\n    in c : bool\n    in d : u8\n    out q : u8\n    \
               reg r : u8 = 0\n    on clk {\n        if c { q <= d } else { r <= d }\n    }\n}\n";
    let (sv, codes) = emit_audited(src, SvaMode::None, Some("E0020"));
    assert_eq!(codes, ["E0020"], "{sv}");
}
