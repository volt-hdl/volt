//! E2001'in operand uyumsuzluğu önerisi (#170). Öneri dar operandı
//! genişletir (ADR-0099 §2); ama değer geniş operanddan dar, yazılı bir
//! `uN`/`iN` hedefe giriyorsa (`out o : u9` ile `o = p + d`, p : u16,
//! d : u8) genişletilen ifade hedefte ikinci bir E2001 alıyordu: "a 16-bit
//! value does not fit in a 9-bit target". Bu, ADR-0099'un gidiş-dönüş
//! kuralını bozar: uygulanan öneri özgün tanıyı kaldırır ve yeni tanı
//! üretmez.
//!
//! Bakımcının kararı (2026-12-02): hedef geniş operanddan darsa makine
//! önerisi verilmez; help iki yolu yazar: değerin alt bitlerini açıkça
//! seçmek (ADR-0099 §2'nin daraltma biçimi) ya da hedefi genişletmek.
//! Hedef yeterince genişse öneri bugünkü gibi kalır. "Hedef", değerin
//! girdiği yazılı tiptir: atamanın, `let`'in, register'ın tipi; genişliği
//! sonuca taşıyan işlemlerin (`+ - * / % & | ^`, kaydırmanın
//! sol işleneni, `-`, `~`, `if`'in kolları) içinden geçer. Karşılaştırma,
//! seçim (`[i]`, `[h:l]`) ve kaydırma miktarı işlenenini hedeften bağımsız
//! tipler. `as uN` bu kararın dışındadır: dönüşümün işleneni sentez
//! modunda doğal genişliğine büyür, genişletilen ifade `as`'ta W2010 alır
//! (`(p + d) as u9`); o bağlam bu dosyada yalnız önerinin işe yaradığı
//! genişlikte sınanır.
//!
//! Beklenen sonuçlar elle yazıldı: genişletilen ifadenin genişliği geniş
//! operandınkidir (§3.3: aynı genişlikte işlenenler), aynı işaretli
//! genişleme yazılı hedefe örtüktür, daraltma değildir (§5, ADR-0041).

use volt_diagnostics::{apply_edits, Diagnostic};
use volt_hir::analyze;
use volt_syntax::{parse, FileId};

fn diags(src: &str) -> Vec<Diagnostic> {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "parse hataları: {:?}\n{src}",
        parsed.error_codes()
    );
    analyze(&parsed.ast).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| format!("{}: {}", d.code.as_str(), d.message))
        .collect()
}

fn module(ports: &str, body: &str) -> String {
    format!("module M {{\n{ports}\n\n{body}\n}}\n")
}

/// p : u16, d : u8; yazılı hedef `o`.
fn pd(out: &str, body: &str) -> String {
    module(
        &format!("    in  p : u16\n    in  d : u8\n    out o : {out}"),
        &format!("    {body}"),
    )
}

/// Tasarımın tek tanısı operand uyumsuzluğunun E2001'idir.
fn the_e2001(src: &str) -> Diagnostic {
    let d = diags(src);
    let got: Vec<&str> = d.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(got, ["E2001"], "tek E2001 beklenir:\n{src}\n{d:#?}");
    let d = d.into_iter().next().expect("bir tanı");
    assert!(d.message.starts_with("bit width mismatch"), "{}", d.message);
    d
}

/// Değeri geniş operanddan dar bir hedefe giren uyumsuzluklar.
fn narrow_target_forms() -> Vec<String> {
    vec![
        pd("u9", "o = p + d"),
        pd("u9", "o = p * d"),
        pd("u9", "o = (p + d) + 1"),
        pd("u9", "o = (p & d) + 1"),
        pd("u9", "o = (p + d) / 2"),
        pd("u9", "o = (p + d) << 1"),
        pd("u9", "o = ~(p + d)"),
        pd("u8", "o = p & d"),
        pd("u9", "o = (if p > 3 { p + d } else { p }) + 1"),
        module(
            "    in  p : u16\n    in  d : u8\n    in  c : bool\n    out o : u9",
            "    o = if c { p + d } else { 0 }",
        ),
        module(
            "    in  p : u12\n    in  d : u16\n    out o : u10",
            "    o = p - d",
        ),
        module(
            "    in  p : u8\n    in  d : u4\n    out o : u5",
            "    o = p + d",
        ),
        module(
            "    in  p : i16\n    in  d : i8\n    out o : i9",
            "    o = p + d",
        ),
        module(
            "    in  p : i16\n    in  d : i8\n    out o : i9",
            "    o = -(p + d)",
        ),
        module(
            "    in  p : u16\n    in  d : u8\n    out o : u9",
            "    let s : u9 = p + d\n    o = s",
        ),
        module(
            "    in  clk : clock\n    in  p : u16\n    in  d : u8\n    out o : u9\n    reg r : u9 = 0",
            "    on clk { r <= p + d }\n    o = r",
        ),
    ]
}

/// Değeri yazılı bir hedefe girmeyen ya da hedefi geniş operand kadar
/// geniş olan uyumsuzluklar: öneri kalır.
fn wide_enough_forms() -> Vec<String> {
    vec![
        pd("u16", "o = p & d"),
        pd("u16", "o = (p + d) + 1"),
        pd("u17", "o = (p + d) + 1"),
        pd("u17", "o = (p + d) as u17"),
        pd("bool", "o = p + d > 3"),
        pd("bool", "o = (p + d)[3]"),
        pd("u9", "o = (p + d)[8:0] as u9"),
        module(
            "    in  p : u16\n    in  d : u8\n    in  x : u8\n    out o : u8",
            "    o = x >> (p + d)",
        ),
    ]
}

/// Önerinin düzenlemelerini uygular.
fn applied(src: &str, d: &Diagnostic, i: usize) -> String {
    let edits: Vec<_> = d.suggestions[i]
        .edits
        .iter()
        .map(|e| (e.span, e.text.clone()))
        .collect();
    apply_edits(src, &edits)
}

/// #170'in istediği test: her E2001 önerisi uygulanınca dosya tanısız
/// derlenir (fikstürler tasarımın başka tanısı olmayacak biçimde yazıldı).
#[test]
fn every_e2001_operand_suggestion_compiles_after_it_is_applied() {
    let mut failures = Vec::new();
    for src in narrow_target_forms().iter().chain(&wide_enough_forms()) {
        let d = the_e2001(src);
        for i in 0..d.suggestions.len() {
            let fixed = applied(src, &d, i);
            let after = codes(&fixed);
            if !after.is_empty() {
                failures.push(format!(
                    "{src}--- öneri {i} ---\n{fixed}--- tanılar: {after:?}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn a_target_narrower_than_the_wider_operand_gets_no_suggestion() {
    for src in narrow_target_forms() {
        let d = the_e2001(&src);
        assert!(d.suggestions.is_empty(), "öneri beklenmez:\n{src}\n{d:#?}");
    }
}

#[test]
fn a_target_as_wide_as_the_wider_operand_keeps_the_suggestion() {
    for src in wide_enough_forms() {
        let d = the_e2001(&src);
        assert_eq!(d.suggestions.len(), 1, "bir öneri beklenir:\n{src}\n{d:#?}");
        let fixed = applied(&src, &d, 0);
        assert!(codes(&fixed).is_empty(), "{fixed}\n{:?}", codes(&fixed));
    }
}

/// Help'in iki yolu (ADR-0125 §4: help'teki kod tetikleyiciye uygulanınca
/// tanı kalkar ve yeni tanı çıkmaz): dar operandı genişletip değerin alt
/// bitlerini açıkça seçmek, ya da dar operandı genişletip hedefi en az
/// geniş operand kadar yapmak. Dönüşümler help metninden elle yazıldı.
#[test]
fn both_ways_of_the_help_compile() {
    // (tetikleyici, alt bitleri seçen yol, hedefi genişleten yol)
    let cases = [
        (
            pd("u9", "o = p + d"),
            pd("u9", "o = (p + (d as u16))[8:0] as u9"),
            pd("u16", "o = p + (d as u16)"),
        ),
        (
            pd("u9", "o = (p + d) + 1"),
            pd("u9", "o = ((p + (d as u16)) + 1)[8:0] as u9"),
            pd("u16", "o = (p + (d as u16)) + 1"),
        ),
        (
            pd("u9", "o = (p + d) << 1"),
            pd("u9", "o = ((p + (d as u16)) << 1)[8:0] as u9"),
            pd("u16", "o = (p + (d as u16)) << 1"),
        ),
        (
            pd("u8", "o = p & d"),
            pd("u8", "o = (p & (d as u16))[7:0] as u8"),
            pd("u16", "o = p & (d as u16)"),
        ),
        (
            module(
                "    in  p : u12\n    in  d : u16\n    out o : u10",
                "    o = p - d",
            ),
            module(
                "    in  p : u12\n    in  d : u16\n    out o : u10",
                "    o = ((p as u16) - d)[9:0] as u10",
            ),
            module(
                "    in  p : u12\n    in  d : u16\n    out o : u16",
                "    o = (p as u16) - d",
            ),
        ),
        (
            module(
                "    in  p : i16\n    in  d : i8\n    out o : i9",
                "    o = p + d",
            ),
            module(
                "    in  p : i16\n    in  d : i8\n    out o : i9",
                "    o = (p + (d as i16))[8:0] as i9",
            ),
            module(
                "    in  p : i16\n    in  d : i8\n    out o : i16",
                "    o = p + (d as i16)",
            ),
        ),
    ];
    for (trigger, low_bits, wider_target) in cases {
        the_e2001(&trigger);
        for fixed in [low_bits, wider_target] {
            assert!(codes(&fixed).is_empty(), "{fixed}\n{:?}", codes(&fixed));
        }
    }
}
