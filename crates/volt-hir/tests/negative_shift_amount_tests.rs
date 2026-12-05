//! Değeri derleme zamanında bilinen negatif kaydırma miktarı E2024'tür
//! (#488, ADR-0149 Karar 6). ADR-0149'un işaretli tip kuralı (E2003) tipe
//! bakar; soneksiz literalin tipi literaldir ve Trit dışı generic const da
//! literal kalır (ADR-0148 Karar 3). Bu yüzden `x >> -1`, `x << -1`,
//! `x >> (0 - 1)` ve `G<-1>` ile `x >> K` tanısız derleniyordu; üretilen SV
//! `x >> -1`'dir ve SystemVerilog 32 bitlik -1'i işaretsiz okur (2^32 - 1):
//! x : u8 = 151 için `x >> -1` = 0, `x << -1` = 0, işaretli `s >> -1` = -1
//! (#487'nin oturumunda Verilator 5.054 ile ölçüldü). Sabit değerlendirmede
//! aynı negatif miktar zaten E2024'tür (`const C : u8 = 1 << -1`).
//!
//! Bakımcının kararı (2026-11-29): değeri derleme zamanında bilinen ve
//! negatif olan miktar E2024 alır, indekste `x[-1]`'in E2006 alması gibi.
//! Kural ADR-0149'un fonksiyonunda, üçüncü sırada: sayısal olma kuralı,
//! işaretli tip kuralı (E2003), sonra negatif sabit değer kuralı. Değer tip
//! denetiminin zaten kullandığı sabit değerlendirmeden okunur ve yalnız tipi
//! literal olan miktara bakılır: `iN` miktar zaten E2003 alır, `uN` bir
//! miktarın değeri tipi gereği negatif olamaz (sabit değerlendirme `as`'ı
//! uygular, ADR-0167 Karar 2: K = -1 için `K as u8` 255'tir, #422).
//!
//! Beklenen kodlar ve metinler ADR-0149 Karar 6'dan ve ADR-0125'ten (ne
//! oldu, neden, ne yapılabilir) elle yazıldı; iletinin biçimi sabit
//! değerlendirmedeki negatif miktar tanısınındır (`invalid shift amount:
//! -1`).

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

/// `const K : i8` parametreli `G`'nin gövdesi `x >> AMOUNT`; `Top` onu
/// `G<ARG>` ile örnekler.
fn generic(amount: &str, arg: &str) -> String {
    format!(
        "module G<const K : i8> {{
    in  x : u8
    out y : u8
    y = x >> {amount}
}}

module Top {{
    in  x : u8
    out a : u8
    let g = G<{arg}> {{ x: x }}
    a = g.y
}}
"
    )
}

/// Tasarımın tek tanısı miktarın E2024'üdür; o tanı döner.
fn the_amount_error(src: &str) -> Diagnostic {
    let d = diags(src);
    let got: Vec<&str> = d.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(got, ["E2024"], "tek E2024 beklenir:\n{src}\n{d:#?}");
    d.into_iter().next().expect("bir tanı")
}

fn help(d: &Diagnostic) -> &str {
    d.help.as_deref().unwrap_or("")
}

/// Tek E2024; ileti değeri söyler (sabit değerlendirmedeki tanının
/// biçimi) ve konum miktarın kendisidir.
fn assert_negative_amount(src: &str, amount_text: &str, value: i128) {
    let d = the_amount_error(src);
    assert_eq!(d.message, format!("invalid shift amount: {value}"), "{src}");
    let span = d.primary_span().expect("birincil konum").span;
    assert_eq!(
        &src[span.start as usize..span.end as usize],
        amount_text,
        "{src}"
    );
}

const XY: &str = "    in  x : u8\n    out y : u8";

#[test]
fn a_negative_literal_amount_of_both_shifts_is_e2024() {
    assert_negative_amount(&module(XY, "    y = x >> -1"), "-1", -1);
    assert_negative_amount(&module(XY, "    y = x << -1"), "-1", -1);
    assert_negative_amount(&module(XY, "    y = x >> -3"), "-3", -3);
    assert_negative_amount(&module(XY, "    y = x >> -0x1"), "-0x1", -1);
    assert_negative_amount(&module(XY, "    y = x >> (-1)"), "-1", -1);
}

#[test]
fn a_negative_amount_of_a_signed_value_is_e2024() {
    // Sol işlenenin işaretliliği bu kurala girmez; SV `s >>> -1` = -1.
    assert_negative_amount(
        &module("    in  s : i8\n    out y : i8", "    y = s >> -1"),
        "-1",
        -1,
    );
    assert_negative_amount(
        &module(
            "    in  s : bits<8>\n    out y : bits<8>",
            "    y = s << -2",
        ),
        "-2",
        -2,
    );
}

#[test]
fn a_negative_constant_expression_amount_is_e2024() {
    // Literal aritmetiği literal kalır; değeri sabit değerlendirmeden.
    assert_negative_amount(&module(XY, "    y = x >> (0 - 1)"), "0 - 1", -1);
    assert_negative_amount(&module(XY, "    y = x >> (2 - 3)"), "2 - 3", -1);
    assert_negative_amount(&module(XY, "    y = x << (1 - 2 * 3)"), "1 - 2 * 3", -5);
}

#[test]
fn a_negative_generic_constant_amount_is_e2024() {
    // ADR-0148 Karar 3: `const K : i8` literal kalır; `G<-1>` ile `x >> K`
    // örnekte `x >> -1`'dir.
    assert_negative_amount(&generic("K", "-1"), "K", -1);
    assert_negative_amount(&generic("K", "(0 - 2)"), "K", -2);
    // Generic const'lu ifade: G<3> ile K - 4 = -1.
    assert_negative_amount(&generic("(K - 4)", "3"), "K - 4", -1);
}

#[test]
fn a_generic_amount_is_checked_for_each_argument() {
    // Aynı gövde G<3> ile kabul edilir, G<-1> ile E2024; tanı bir kez.
    let src = "module G<const K : i8> {
    in  x : u8
    out y : u8
    y = x >> K
}

module Top {
    in  x : u8
    out a : u8
    out b : u8
    let g = G<3> { x: x }
    let h = G<-1> { x: x }
    a = g.y
    b = h.y
}
";
    assert_negative_amount(src, "K", -1);
}

#[test]
fn a_negative_amount_in_a_function_body_is_e2024() {
    let src = "fn shr(x: u8) -> u8 {
    x >> -1
}

module M {
    in  x : u8
    out y : u8
    y = shr(x)
}
";
    assert_negative_amount(src, "-1", -1);
}

#[test]
fn a_negative_amount_in_an_assignment_is_e2024() {
    let ports = "    in  clk : clock\n    in  x : u8\n    out y : u8";
    let body = "    reg r : u8 = 0
    on clk {
        r <= x << -1
    }
    y = r";
    assert_negative_amount(&module(ports, body), "-1", -1);
}

#[test]
fn a_negative_amount_of_a_loop_variable_is_e2024_for_each_value() {
    // `for` açılır; `i - 2` her yinelemede derleme zamanında bilinir: i = 0
    // ve 1 için -2 ve -1 (indeksin `x[i - 2]`'si gibi, E2006).
    let src = module(
        "    in  x : u8\n    out y : [u8; 4]",
        "    for i in 0..4 {\n        y[i] = x >> (i - 2)\n    }",
    );
    let d = diags(&src);
    let got: Vec<(&str, &str)> = d
        .iter()
        .map(|d| (d.code.as_str(), d.message.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("E2024", "invalid shift amount: -2"),
            ("E2024", "invalid shift amount: -1"),
        ],
        "{src}"
    );
    let ok = module(
        "    in  x : u8\n    out y : [u8; 4]",
        "    for i in 0..4 {\n        y[i] = x >> i\n    }",
    );
    assert!(codes(&ok).is_empty(), "{ok}");
}

#[test]
fn a_negative_amount_in_a_const_declaration_gets_one_diagnostic() {
    // Sabit değerlendirme bunu zaten E2024 sayıyordu; tip denetiminin
    // kuralı ikinci bir tanı eklemez.
    let src = "const C : u8 = 1 << -1

module M {
    out y : u8
    y = C
}
";
    assert_eq!(codes(src), ["E2024"], "{src}\n{:#?}", diags(src));
}

#[test]
fn the_diagnostic_says_what_why_and_how() {
    let d = the_amount_error(&module(XY, "    y = x >> -1"));
    let reason: Vec<&str> = d
        .notes
        .iter()
        .filter(|n| n.kind == NoteKind::Reason)
        .map(|n| n.text.as_str())
        .collect();
    assert_eq!(
        reason,
        [
            "SystemVerilog reads a shift amount as an unsigned number, so a negative amount \
          shifts by a large amount"
        ]
    );
    assert_eq!(
        help(&d),
        "write a non-negative amount, or the other shift operator for the other direction \
         (x << 1 for x >> -1)"
    );
    let label = &d
        .spans
        .iter()
        .find(|s| s.primary)
        .expect("birincil etiket")
        .label;
    assert_eq!(label, "this amount is -1 at compile time");
}

#[test]
fn the_help_names_the_other_operator_and_the_absolute_value() {
    let d = the_amount_error(&module(XY, "    y = x << -3"));
    assert_eq!(
        help(&d),
        "write a non-negative amount, or the other shift operator for the other direction \
         (x >> 3 for x << -3)"
    );
}

/// Yardımın kodu (ADR-0125 §4): öteki işleç ve mutlak değer; tanı kalkar
/// ve yeni tanı çıkmaz (|değer| < genişlik).
#[test]
fn the_help_code_compiles_without_a_diagnostic() {
    let ports = "    in  x : u8\n    in  s : i8\n    out a : u8\n    out b : u8\n    out c : i8";
    let rejected = module(ports, "    a = x >> -1\n    b = x << -3\n    c = s >> -1");
    assert_eq!(codes(&rejected), ["E2024", "E2024", "E2024"]);
    let fixed = module(ports, "    a = x << 1\n    b = x >> 3\n    c = s << 1");
    assert!(codes(&fixed).is_empty(), "{fixed}\n{:?}", codes(&fixed));
    // Generic argüman negatif değilse tanı kalkar.
    assert!(codes(&generic("K", "1")).is_empty());
}

#[test]
fn a_negative_signed_constant_keeps_its_e2003_alone() {
    // İşaretli tip kuralı (ADR-0149 Karar 1) önce bakar: E2003 tek tanıdır,
    // E2024 ayrıca çıkmaz.
    let src = "const K : i8 = -1

module M {
    in  x : u8
    out y : u8
    y = x >> K
}
";
    let d = diags(src);
    let got: Vec<&str> = d.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(got, ["E2003"], "{d:#?}");
    assert_eq!(d[0].message, "a shift amount must be unsigned, found 'i8'");
    // Sonekli negatif literal de.
    let src = module(XY, "    y = x >> -1i8");
    assert_eq!(codes(&src), ["E2003"], "{src}");
}

#[test]
fn a_negative_argument_of_an_unsigned_generic_keeps_its_e2010_alone() {
    // `const K : u8` -1 almaz (E2010, argümanın denetimi ayrıştırmada);
    // gövdeye ikinci tanı yok.
    let src = "module G<const K : u8> {
    in  x : u8
    out y : u8
    y = x >> K
}

module Top {
    in  x : u8
    out a : u8
    let g = G<-1> { x: x }
    a = g.y
}
";
    let parsed = parse(FileId(0), src);
    let mut all: Vec<String> = parsed
        .diagnostics
        .iter()
        .chain(analyze(&parsed.ast).diagnostics.iter())
        .map(|d| d.code.as_str().to_string())
        .collect();
    all.sort();
    assert_eq!(all, ["E2010"], "{src}");
}

#[test]
fn non_negative_constant_amounts_are_unchanged() {
    // Pozitif ve sıfır sabit miktar bugünkü gibi; genişlik ve üstü W2013
    // (ADR-0120).
    for amount in ["0", "3", "(4 - 1)", "0x7"] {
        let src = module(XY, &format!("    y = x >> {amount}"));
        assert!(codes(&src).is_empty(), "{src}\n{:?}", codes(&src));
    }
    assert_eq!(codes(&module(XY, "    y = x << 9")), ["W2013"]);
    assert!(codes(&generic("K", "3")).is_empty());
    assert!(codes(&generic("K", "0")).is_empty());
    assert_eq!(codes(&generic("K", "9")), ["W2013"]);
}

#[test]
fn amounts_that_are_not_constant_are_unchanged() {
    let ports = "    in  u : u3\n    in  c : bool\n    in  x : u8\n    out y : u8\n    out z : u8";
    let body = "    y = x >> u\n    z = x << (if c { 1 } else { 2 })";
    let src = module(ports, body);
    assert!(codes(&src).is_empty(), "{src}\n{:?}", codes(&src));
}

#[test]
fn an_unsigned_amount_is_not_read_as_negative() {
    // `uN` bir miktarın değeri tipi gereği negatif olamaz. E2003'ün
    // yardımının kodu (`x >> (K as u8)`, K : i8 = -1) E2024 almaz: sabit
    // değerlendirme dönüşümü uygular (ADR-0167 Karar 2), -1 as u8 = 255
    // (donanımda da 255). 8 bitlik `x`'i 255 bit kaydırmak her biti dışarı
    // atar: W2013 (ADR-0120). #422'den önce değer -1 okunuyordu ve W2013
    // yoktu; kural literal tipli miktara baktığı için E2024 de yoktu.
    let src = "const K : i8 = -1

module M {
    in  x : u8
    out y : u8
    y = x >> (K as u8)
}
";
    assert_eq!(codes(src), ["W2013"], "{src}");
    // Literalin dönüşümü: W2010 (alt 8 bit, 255) ve aynı W2013; E2024 yok.
    assert_eq!(
        codes(&module(XY, "    y = x >> ((-1) as u8)")),
        ["W2010", "W2013"]
    );
}
