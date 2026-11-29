//! Bir kaydırma miktarı işaretsiz olmalı (#480, ADR-0149). SystemVerilog
//! kaydırma miktarını işaretsiz bir sayı olarak okur (IEEE 1800 §11.4.10);
//! önceden tipi işaretli tamsayı olan bir miktar tanısız derleniyordu ve
//! i : i3 = -1 için `x >> i` `x >> 7`, `x << i` `x << 7` oluyordu; i : i4 =
//! -1 için miktar 15'ti ve u8 sonuç 0 (sessiz yanlış). Bakımcının kararı
//! (2026-11-28): reddet, ADR-0147 gibi. Tipi işaretli tamsayı olan miktar
//! (`iN` ve esnek `iN`) E2003; kural değere değil tipe bakar, değeri hep
//! pozitif olan bir `iN` miktar da reddedilir.
//!
//! Kural her kaydırmada aynıdır: `<<` ve `>>`, sol işlenen işaretsiz,
//! işaretli ya da `bits<N>`; miktar port, `let`, register, `const`, sonekli
//! literal, işaretli ifade ya da dönüşüm; kaydırma ifadede, atamanın sağ
//! tarafında (`comb`, `on`), sol tarafın indeksinde, fn gövdesinde ve
//! kontratta. Yardım miktarı aynı genişlikte işaretsize çevirir:
//! `x >> (i as u3)` (i : i3); 64 bitten geniş miktarda `u64` (yazılı tip
//! en çok 64 bittir). Beklenen kodlar ve metinler ADR-0149'dan ve
//! ADR-0125'ten (ne oldu, neden, ne yapılabilir) elle yazıldı; genişlik
//! kadar ya da daha fazla kaydırmanın sonucu ADR-0120'den.

use volt_diagnostics::{Diagnostic, NoteKind};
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
    let mut c: Vec<String> = diags(src)
        .iter()
        .map(|d| d.code.as_str().to_string())
        .collect();
    c.sort();
    c
}

/// `ports` ve `body` ile tek modül.
fn module(ports: &str, body: &str) -> String {
    format!("module M {{\n{ports}\n{body}\n}}\n")
}

/// Tasarımın tek tanısı miktarın E2003'üdür; o tanı döner.
fn the_amount_error(src: &str) -> Diagnostic {
    let d = diags(src);
    let got: Vec<&str> = d.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(got, ["E2003"], "tek E2003 beklenir:\n{src}\n{d:#?}");
    d.into_iter().next().expect("bir tanı")
}

fn help(d: &Diagnostic) -> &str {
    d.help.as_deref().unwrap_or("")
}

fn message(ty: &str) -> String {
    format!("a shift amount must be unsigned, found '{ty}'")
}

/// Tek E2003, ileti miktarın tipini adlandırır ve konum miktarın kendisidir.
fn assert_rejected_amount(src: &str, amount_text: &str, ty: &str) {
    let d = the_amount_error(src);
    assert_eq!(d.message, message(ty), "{src}");
    let span = d.primary_span().expect("birincil konum").span;
    assert_eq!(
        &src[span.start as usize..span.end as usize],
        amount_text,
        "{src}"
    );
}

/// Yardımın beklenen metni: `op` işleç, `ty` miktarın tipi, `width`
/// dönüşümün genişliği, `sign_fill` işaretli `>>` (ADR-0120: genişlik ve
/// üstü işaret bitlerini verir, öteki kaydırmalar 0).
fn expected_help(op: &str, ty: &str, width: u32, sign_fill: bool) -> String {
    let max = u64::MAX >> (64 - width);
    let result = if sign_fill {
        "fills every bit with the sign bit"
    } else {
        "gives 0"
    };
    format!(
        "convert the amount explicitly to an unsigned number of the same width: \
         x {op} (i as u{width}) for i : {ty}; -1 as u{width} is {max}, and a shift \
         by the width of x or more {result}"
    )
}

const IX: &str = "    in  i : i3\n    in  x : u8";

#[test]
fn a_signed_amount_of_both_shifts_is_e2003() {
    for op in [">>", "<<"] {
        assert_rejected_amount(
            &module(
                &format!("{IX}\n    out y : u8"),
                &format!("    y = x {op} i"),
            ),
            "i",
            "i3",
        );
    }
    // Sol işlenenin tipi ve miktarın genişliği önemsiz.
    for (lhs, amount) in [("i8", "i3"), ("bits<8>", "i3"), ("u8", "i8"), ("u8", "i1")] {
        for op in [">>", "<<"] {
            assert_rejected_amount(
                &module(
                    &format!("    in  i : {amount}\n    in  x : {lhs}\n    out y : {lhs}"),
                    &format!("    y = x {op} i"),
                ),
                "i",
                amount,
            );
        }
    }
}

#[test]
fn the_diagnostic_says_what_why_and_how() {
    let src = module(&format!("{IX}\n    out y : u8"), "    y = x >> i");
    let d = the_amount_error(&src);
    assert_eq!(d.message, "a shift amount must be unsigned, found 'i3'");
    let label = &d
        .spans
        .iter()
        .find(|s| s.primary)
        .expect("birincil etiket")
        .label;
    assert_eq!(
        label,
        "a negative value of this amount would shift by a large amount"
    );
    let reason: Vec<&str> = d
        .notes
        .iter()
        .filter(|n| n.kind == NoteKind::Reason)
        .map(|n| n.text.as_str())
        .collect();
    assert_eq!(
        reason,
        [
            "SystemVerilog reads a shift amount as an unsigned number, so a negative value \
          shifts by a large amount without a diagnostic"
        ]
    );
    assert_eq!(help(&d), expected_help(">>", "i3", 3, false));
}

#[test]
fn the_help_says_what_a_shift_by_the_width_gives() {
    // ADR-0120: işaretli `>>` işaret bitleriyle dolar, öteki kaydırmalar 0.
    for (lhs, op, sign_fill) in [
        ("u8", ">>", false),
        ("u8", "<<", false),
        ("i8", ">>", true),
        ("i8", "<<", false),
        ("bits<8>", ">>", false),
    ] {
        let src = module(
            &format!("    in  i : i4\n    in  x : {lhs}\n    out y : {lhs}"),
            &format!("    y = x {op} i"),
        );
        let d = the_amount_error(&src);
        assert_eq!(help(&d), expected_help(op, "i4", 4, sign_fill), "{src}");
    }
}

#[test]
fn a_signed_let_amount_is_e2003() {
    assert_rejected_amount(
        &module(
            "    in  j : i4\n    in  x : u8\n    out y : u8",
            "    let k : i4 = j\n    y = x >> k",
        ),
        "k",
        "i4",
    );
    // Tipsiz let işaretli tipi taşır.
    assert_rejected_amount(
        &module(
            "    in  j : i4\n    in  x : u8\n    out y : u8",
            "    let k = j\n    y = x << k",
        ),
        "k",
        "i4",
    );
}

#[test]
fn a_signed_register_amount_is_e2003() {
    assert_rejected_amount(
        &module(
            "    in  clk : clock\n    in  j : i3\n    in  x : u8\n    out y : u8",
            "    reg r : i3 = 0\n    on clk {\n        r <= j\n    }\n    y = x >> r",
        ),
        "r",
        "i3",
    );
}

#[test]
fn a_signed_const_amount_is_e2003_also_when_positive() {
    // Değeri doğru okunurdu (SV `x >> 8'sd3`); kural tipe bakar.
    let src = "const K : i8 = 3

module M {
    in  x : u8
    out y : u8
    y = x >> K
}
";
    assert_rejected_amount(src, "K", "i8");
    // Negatif değerli sabit de aynı tanı (SV `x >> (-8'sd1)`, miktar 255).
    let src = "const K : i8 = -1

module M {
    in  x : u8
    out y : u8
    y = x << K
}
";
    assert_rejected_amount(src, "K", "i8");
}

#[test]
fn a_shift_by_a_signed_constant_in_a_const_declaration_is_e2003() {
    let src = "const K : i8 = 3
const C : u8 = 1 << K

module M {
    out y : u8
    y = C
}
";
    assert_rejected_amount(src, "K", "i8");
}

#[test]
fn a_signed_constant_amount_of_the_width_or_more_gets_one_diagnostic() {
    // E2003 tek tanıdır: W2013 (ADR-0120) reddedilen miktara ayrıca çıkmaz.
    let src = "const K : i8 = 9

module M {
    in  x : u8
    out y : u8
    y = x >> K
}
";
    assert_rejected_amount(src, "K", "i8");
}

#[test]
fn a_suffixed_signed_literal_amount_is_e2003() {
    assert_rejected_amount(
        &module("    in  x : u8\n    out y : u8", "    y = x >> 3i8"),
        "3i8",
        "i8",
    );
}

#[test]
fn a_signed_expression_amount_is_e2003() {
    // a, b : i8. Toplam ve fark esnek i9, -a i9, çarpım esnek i16 (§3.3,
    // §3.4); Trit'ten ve uN'den işaretli dönüşüm iN (§3.6).
    let ports = "    in  a : i8\n    in  b : i8\n    in  t : Trit\n    in  u : u4\n    in  x : u8\n    out y : u8\n    out ka : i8\n    out kb : i8\n    out kt : Trit\n    out ku : u4";
    let uses = "    ka = a\n    kb = b\n    kt = t\n    ku = u";
    for (amount, ty) in [
        ("(a + b)", "i9"),
        ("(a - b)", "i9"),
        ("-a", "i9"),
        ("(a * b)", "i16"),
        ("(t as i3)", "i3"),
        ("(u as i4)", "i4"),
        ("(a >> 1)", "i8"),
        ("(a & b)", "i8"),
        ("(if a > b { a } else { b })", "i8"),
    ] {
        // Konum ifadenin kendisidir, dış parantez hariç.
        assert_rejected_amount(
            &module(ports, &format!("    y = x >> {amount}\n{uses}")),
            unparen(amount),
            ty,
        );
    }
}

fn unparen(e: &str) -> &str {
    e.strip_prefix('(')
        .and_then(|e| e.strip_suffix(')'))
        .unwrap_or(e)
}

#[test]
fn a_signed_amount_in_an_assignment_is_e2003() {
    // comb bloğunda ve on bloğunda atamanın sağ tarafı.
    assert_rejected_amount(
        &module(
            &format!("{IX}\n    out y : u8"),
            "    comb {\n        y = x << i\n    }",
        ),
        "i",
        "i3",
    );
    assert_rejected_amount(
        &module(
            &format!("    in  clk : clock\n{IX}\n    out y : u8"),
            "    reg r : u8 = 0\n    on clk {\n        r <= x >> i\n    }\n    y = r",
        ),
        "i",
        "i3",
    );
}

#[test]
fn a_signed_amount_in_the_index_of_an_assignment_target_is_e2003() {
    // Kaydırmanın sonucu sol işlenenin tipidir (u3); miktar reddedilir.
    assert_rejected_amount(
        &module(
            "    in  i : i2\n    in  u : u3\n    out y : u8",
            "    comb {\n        y = 0\n        y[u >> i] = true\n    }",
        ),
        "i",
        "i2",
    );
}

#[test]
fn a_signed_amount_in_a_function_body_is_e2003() {
    let src = "fn shr(x: u8, i: i3) -> u8 {
    x >> i
}

module M {
    in  i : i3
    in  x : u8
    out y : u8
    y = shr(x, i)
}
";
    assert_rejected_amount(src, "i", "i3");
}

#[test]
fn a_signed_amount_in_a_contract_is_e2003() {
    assert_rejected_amount(
        &module(
            &format!("{IX}\n    in  z : u8\n    out y : u8"),
            "    assert: (x << i) == z\n    y = z",
        ),
        "i",
        "i3",
    );
}

#[test]
fn a_signed_amount_wider_than_64_bits_gets_a_u64_conversion() {
    // c, d : i64. c + d esnek i65; yazılı tip en çok 64 bittir (`as u65`
    // E0003), yardım u64'e çevirir.
    let ports = "    in  c : i64\n    in  d : i64\n    in  x : u8\n    out y : u8";
    for (amount, ty) in [("(c + d)", "i65"), ("(c * d)", "i128")] {
        let src = module(ports, &format!("    y = x >> {amount}"));
        assert_rejected_amount(&src, unparen(amount), ty);
        let d = the_amount_error(&src);
        assert_eq!(help(&d), expected_help(">>", ty, 64, false), "{src}");
    }
}

#[test]
fn other_amount_types_are_unchanged() {
    // uN, esnek uN ve soneksiz literal kabul edilir (ADR-0149 Karar 2).
    let ports = "    in  u : u3\n    in  v : u3\n    in  x : u8\n    in  s : i8\n    out y : u8\n    out z : i8\n    out w : u3";
    for amount in [
        "u",
        "(u + v)",
        "(u - v)",
        "(u * v)",
        "3",
        "0x2",
        "(u as u8)",
    ] {
        let src = module(
            ports,
            &format!("    y = x >> {amount}\n    z = s << {amount}\n    w = u ^ v"),
        );
        assert!(codes(&src).is_empty(), "{src}\n{:?}", codes(&src));
    }
    // İşaretsiz sabit.
    let src = "const K : u8 = 3

module M {
    in  x : u8
    out y : u8
    y = x >> K
}
";
    assert!(codes(src).is_empty(), "{src}");
}

#[test]
fn a_negative_unsuffixed_literal_amount_is_e2024_not_e2003() {
    // Soneksiz literalin tipi literaldir, işaretli tamsayı değil: işaretli
    // tip kuralı (E2003) ona bakmaz. Değeri derleme zamanında bilinen
    // negatif miktar E2024'tür (#488, ADR-0149 Karar 6); önceden kabul
    // ediliyordu ve SV `x >> -1` 32 bitlik -1'i işaretsiz okuyup 0 veriyordu.
    let src = module("    in  x : u8\n    out y : u8", "    y = x >> -1");
    assert_eq!(codes(&src), ["E2024"], "{src}");
}

#[test]
fn a_generic_signed_const_amount_is_a_literal_and_is_unchanged() {
    // ADR-0148 Karar 3: Trit dışındaki generic const literal kalır;
    // `x >> K` örnekte `x >> 3`'tür (ADR-0149 Sınırlar).
    let src = "module G<const K : i8> {
    in  x : u8
    out y : u8
    y = x >> K
}

module Top {
    in  x : u8
    out a : u8
    let g = G<3> { x: x }
    a = g.y
}
";
    assert!(codes(src).is_empty(), "{src}\n{:?}", codes(src));
}

#[test]
fn a_generic_trit_const_amount_stays_e2003_not_numeric() {
    // ADR-0148: generic `const S : Trit` Trit kalır; Trit sayısal değildir
    // ve bugünkü tanısını alır (§3.3), işaretli kuralın tanısını değil.
    let src = "module T<const S : Trit> {
    in  x : u8
    out y : u8
    y = x >> S
}

module Top {
    in  x : u8
    out a : u8
    let t = T<1> { x: x }
    a = t.y
}
";
    let d = diags(src);
    let got: Vec<&str> = d.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(got, ["E2003"], "{d:#?}");
    assert_eq!(d[0].message, "shift amount must be numeric, found 'Trit'");
}

#[test]
fn trit_bits_and_bool_amounts_keep_their_diagnostic() {
    // Bugünkü "sayısal olmalı" tanısı değişmez; işaretli kuralın tanısı
    // ona eklenmez (Trit işaretlidir ama sayısal değildir).
    for amount in ["Trit", "bits<3>", "bool"] {
        let src = module(
            &format!("    in  i : {amount}\n    in  x : u8\n    out y : u8"),
            "    y = x >> i",
        );
        let d = diags(&src);
        let got: Vec<&str> = d.iter().map(|d| d.code.as_str()).collect();
        assert_eq!(got, ["E2003"], "{src}\n{d:#?}");
        assert_eq!(
            d[0].message,
            format!("shift amount must be numeric, found '{amount}'"),
            "{src}"
        );
    }
}

#[test]
fn an_amount_whose_type_is_an_error_gets_no_second_diagnostic() {
    // Tanımsız ad kendi tanısını alır (E1001); tipi hatadır ve kaydırma
    // miktarının kuralı ona ikinci bir tanı eklemez.
    let src = module("    in  x : u8\n    out y : u8", "    y = x >> nope");
    assert_eq!(codes(&src), ["E1001"], "{src}");
}

#[test]
fn a_value_that_cannot_be_shifted_is_reported_once() {
    // Sol işlenen kaydırılamıyorsa onun tanısı tek tanıdır.
    let src = module(
        "    in  i : i3\n    in  b : bool\n    out y : bool",
        "    y = b >> i",
    );
    let d = diags(&src);
    let got: Vec<&str> = d.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(got, ["E2003"], "{d:#?}");
    assert_eq!(d[0].message, "type 'bool' cannot be shifted");
}

/// Yardımın kodu (ADR-0125 §4): miktar `(e as uW)` ile değiştirilince tanı
/// kalkar ve yeni tanı çıkmaz.
#[test]
fn the_help_conversion_compiles_without_a_diagnostic() {
    let ports = "    in  clk : clock\n    in  i : i3\n    in  j : i4\n    in  a : i8\n    in  b : i8\n    in  c : i64\n    in  d : i64\n    in  x : u8\n    in  s : i8\n    out y1 : u8\n    out y2 : u8\n    out y3 : i8\n    out y4 : u8\n    out y5 : u8\n    out y6 : u8\n    out y7 : u8\n    out y8 : u8\n    out y9 : u8";
    let body = "    reg r : i3 = 0
    on clk {
        r <= i
    }
    y1 = x >> (i as u3)
    y2 = x << (j as u4)
    y3 = s >> (i as u3)
    y4 = x >> ((a + b) as u9)
    y5 = x << ((-a) as u9)
    y6 = x >> ((c + d) as u64)
    y7 = x >> ((c * d) as u64)
    y8 = x >> (r as u3)
    y9 = x >> (3i8 as u8)";
    let src = module(ports, body);
    assert!(codes(&src).is_empty(), "{src}\n{:?}", codes(&src));
    // Sabit: işaretsize çevrilmiş pozitif sabit.
    let src = "const K : i8 = 3

module M {
    in  x : u8
    out y : u8
    y = x >> (K as u8)
}
";
    assert!(codes(src).is_empty(), "{src}\n{:?}", codes(src));
}
