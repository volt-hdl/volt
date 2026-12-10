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
//! ADR-0167 Karar 5 (#490) literal tipli olma koşulunu kaldırdı: değeri
//! derleme zamanında bilinen negatif miktar, tipi ne olursa olsun E2024'tür
//! (`const K : u8 = 3` ile `x >> (K - 4)`); dosyanın sonundaki testler.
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
fn a_negative_amount_of_a_block_loop_variable_is_e2024_for_each_value() {
    // #631 (ADR-0172): `comb` ve `on` içindeki `for`'un gövdesi her değer
    // için denetlenir; `i - 2` i = 0 ve 1'de -2 ve -1'dir, modül düzeyi
    // `for`'daki gibi (yukarıdaki test). 0.1.15 bu biçimlere tanı vermiyor,
    // `x >> (-2)` yazıyordu.
    let comb = module(
        "    in  x : u8\n    out y : [u8; 4]",
        "    comb {\n        for i in 0..4 {\n            y[i] = x >> (i - 2)\n        }\n    }",
    );
    let on = module(
        "    in  clk : clock\n    in  x : u8\n    out y : u8",
        "    reg r : u8 = 0\n    on clk {\n        for i in 0..4 {\n            r <= x << (i - 2)\n        }\n    }\n    y = r",
    );
    for src in [comb, on] {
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
        let span = d[0].primary_span().expect("birincil konum").span;
        assert_eq!(&src[span.start as usize..span.end as usize], "i - 2");
    }
    let ok = module(
        "    in  x : u8\n    out y : [u8; 4]",
        "    comb {\n        for i in 0..4 {\n            y[i] = x >> i\n        }\n    }",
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

// ── #490, ADR-0167 Karar 5: miktarın tipi ne olursa olsun ─────────────
//
// `const K : u8 = 3` ile `K - 4`'ün tipi esnek `u9`'dur (literal değil);
// sabit değerlendirme onu kesin -1 okur. Üretici öz-belirlenimli konumda bu
// değeri çıplak yazıyordu: `w >> (-1)`, SV'de 2^32 - 1 bit (#490; aynı
// ifade sinyallerle 511). Kural artık tipe bakmaz: sıra yine sayısal,
// işaretli tip E2003, sonra negatif değer E2024; tek hataya tek tanı.

const W600: &str = "    in  w : uint<600>\n    out y : uint<600>";

/// `const K : u8 = 3` ve 600 bitlik `w` ile tek modül.
fn with_k(body: &str) -> String {
    format!("const K : u8 = 3\n\n{}", module(W600, body))
}

#[test]
fn a_negative_unsigned_constant_expression_amount_is_e2024() {
    assert_negative_amount(&with_k("    y = w >> (K - 4)"), "K - 4", -1);
    assert_negative_amount(&with_k("    y = w << (K - 4)"), "K - 4", -1);
    // u16 tipli sabit: tip ne olursa olsun (2 - 3 = -1).
    let src = format!(
        "const H : u16 = 2\n\n{}",
        module(W600, "    y = w >> (H - 3)")
    );
    assert_negative_amount(&src, "H - 3", -1);
}

#[test]
fn a_negative_amount_through_a_chain_of_constants_is_e2024() {
    // J = K + 1 = 4; J - 6 = -2. L = J (aynı değer); L - 5 = -1.
    let src = format!(
        "const K : u8 = 3\nconst J : u8 = K + 1\nconst L : u8 = J\n\n{}",
        module(W600, "    y = (w >> (J - 6)) | (w << (L - 5))")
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
}

#[test]
fn a_generic_argument_with_a_typed_constant_is_checked_for_each_argument() {
    // `M` literal kalır (ADR-0148 Karar 3), `N : u8` tiplidir: `M - N`
    // tiplidir. G<3> ile -1 (E2024, bir kez); G<5> ile 1 (tanısız).
    let src = "const N : u8 = 4

module G<const M : u8> {
    in  x : uint<600>
    out y : uint<600>
    y = x >> (M - N)
}

module Top {
    in  x : uint<600>
    out a : uint<600>
    out b : uint<600>
    let g = G<3> { x: x }
    let h = G<5> { x: x }
    a = g.y
    b = h.y
}
";
    assert_negative_amount(src, "M - N", -1);
}

#[test]
fn the_signed_type_rule_comes_first_and_each_error_has_one_diagnostic() {
    // İşaretli tipli miktar E2003 alır, değeri negatif olsa da E2024
    // ayrıca çıkmaz (ADR-0149 Karar 6'nın sırası); işaretsiz olanın
    // negatif değeri E2024. Kaynak sırasıyla, hata başına bir tanı.
    let src = "const K : u8 = 3
const S : i8 = 3

module M {
    in  w : uint<600>
    out a : uint<600>
    out b : uint<600>
    a = w >> (S - 4)
    b = w >> (K - 4)
}
";
    let d = diags(src);
    let got: Vec<(&str, &str)> = d
        .iter()
        .map(|d| (d.code.as_str(), d.message.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("E2003", "a shift amount must be unsigned, found 'i9'"),
            ("E2024", "invalid shift amount: -1"),
        ],
        "{src}\n{d:#?}"
    );
}

#[test]
fn a_negative_typed_amount_in_a_const_item_gets_one_diagnostic() {
    // Üst düzey `const`'ta sabit değerlendirme bildirir; tip denetimi ikinci
    // tanı eklemez.
    let src = "const K : u8 = 3
const C : u8 = 1 >> (K - 4)

module M {
    out y : u8
    y = C
}
";
    let d = diags(src);
    let got: Vec<&str> = d.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(got, ["E2024"], "{src}\n{d:#?}");
    assert_eq!(d[0].message, "invalid shift amount: -1");
}

#[test]
fn cut_and_inverted_constant_amounts_are_not_negative() {
    // ADR-0167 Karar 2 ve 3: `as` ve `~` değeri tipin genişliğinde verir.
    // (K - 4) as u9 = -1 mod 512 = 511; S as u8 (S = -1) = 255; ~B (B : u8
    // = 5) = 255 - 5 = 250. Üçü de 600 ve 300 bitten küçük: W2013 yok.
    let src = "const K : u8 = 3
const S : i8 = -1
const B : u8 = 5

module M {
    in  w : uint<600>
    in  x : bits<300>
    out a : uint<600>
    out b : bits<300>
    out c : bits<300>
    a = w >> ((K - 4) as u9)
    b = x >> (S as u8)
    c = x >> ~B
}
";
    assert!(codes(src).is_empty(), "{src}\n{:#?}", diags(src));
}

#[test]
fn assignment_comparison_and_index_keep_their_rules() {
    // Atama ve karşılaştırma sinyalin tip kuralıyla (ADR-0167 Karar 5
    // yalnız kaydırma miktarına bakar): tanı yok. İndeks bugünkü E2006'sını
    // korur (-1).
    let src = "const K : u8 = 3

module M {
    out e : u16
    out f : bool
    e = K - 4
    f = (K - 4) > 100
}
";
    assert!(codes(src).is_empty(), "{src}\n{:#?}", diags(src));
    let src = "const K : u8 = 3

module M {
    in  x : bits<600>
    out y : bool
    y = x[K - 4]
}
";
    assert_eq!(codes(src), ["E2006"], "{src}");
}

#[test]
fn a_typed_amount_that_overflows_constant_evaluation_is_not_e2022() {
    // Literal tipli miktarın i128 taşması E2022'dir (ADR-0167 Karar 4);
    // tipli miktar kendi genişliğinde hesaplanır: A << 127 (A : u8) 0'dır,
    // iç kaydırma W2013 alır. Değer kuralı onu negatif ya da taşma saymaz.
    let src = "const A : u8 = 1

module M {
    in  x : bits<300>
    out y : bits<300>
    y = x >> (A << 127)
}
";
    assert_eq!(codes(src), ["W2013"], "{src}\n{:#?}", diags(src));
    // Literal tipli aynı miktar E2022 (bugünkü gibi).
    let src = module(
        "    in  x : bits<300>\n    out y : bits<300>",
        "    y = x >> (1 << 127)",
    );
    assert_eq!(codes(&src), ["E2022"], "{src}\n{:#?}", diags(&src));
}

/// `volt explain E2024`'ün örneği ve çözümü (iki dil): örneğin `✗` satırı
/// E2024 alır, çözümün her `✓` satırı tanısız derlenir. 0.1.13'teki örnek
/// (`const Y : u8 = X << 9`) aslında W2013 alıyordu. Satırlar `const`
/// satırından sonra 600 bitlik `x`, `y` portlu bir modüle konur.
#[test]
fn the_explain_example_is_e2024_and_its_solution_compiles() {
    use volt_diagnostics::explain::explanation;
    use volt_diagnostics::{ErrorCode, Lang};
    let ports = "    in  x : bits<600>\n    out y : bits<600>";
    for lang in [Lang::En, Lang::Tr] {
        let ex = explanation(lang, ErrorCode::E2024);
        let code = |line: &str| line.split("//").next().unwrap_or("").trim().to_string();
        let consts: Vec<String> = ex
            .example
            .lines()
            .filter(|l| l.starts_with("const "))
            .map(code)
            .collect();
        assert_eq!(consts, ["const K : u8 = 3"], "{lang:?}: {}", ex.example);
        let wrong: Vec<String> = ex
            .example
            .lines()
            .filter(|l| l.contains("// ✗ E2024"))
            .map(code)
            .collect();
        assert_eq!(wrong.len(), 1, "{lang:?}: {}", ex.example);
        let src = format!(
            "{}\n\n{}",
            consts[0],
            module(ports, &format!("    {}", wrong[0]))
        );
        assert_eq!(codes(&src), ["E2024"], "{lang:?}\n{src}");
        let fixes: Vec<String> = ex
            .fix
            .lines()
            .filter(|l| l.contains("// ✓"))
            .map(code)
            .collect();
        assert_eq!(fixes.len(), 2, "{lang:?}: {}", ex.fix);
        for fix in fixes {
            let src = format!("{}\n\n{}", consts[0], module(ports, &format!("    {fix}")));
            assert!(codes(&src).is_empty(), "{lang:?}\n{src}\n{:?}", codes(&src));
        }
    }
}

// ── #214 ile birlikte: tipine sığmayan const (ADR-0167 Karar 1) ───────
//
// `const D : u8 = K - 4` -1'dir ve u8'e sığmaz: bildirimde E2010 alır ve
// değeri sonraki denetimlere verilmez (tek hataya tek tanı, #214). Bu
// sabitle yazılan kaydırma miktarı bu yüzden E2024 almaz: hata bir tane,
// yeri bildirim. Beklenen tanılar elle yazıldı.

/// Tasarımın tanıları (kod, ileti, birincil konumdaki kaynak metni).
fn located(src: &str) -> Vec<(String, String, String)> {
    diags(src)
        .iter()
        .map(|d| {
            let span = d.primary_span().expect("birincil konum").span;
            (
                d.code.as_str().to_string(),
                d.message.clone(),
                src[span.start as usize..span.end as usize].to_string(),
            )
        })
        .collect()
}

/// `D`'nin bildirimdeki E2010'u, tek tanı.
fn assert_only_the_declaration_e2010(src: &str) {
    assert_eq!(
        located(src),
        [(
            "E2010".to_string(),
            "the value -1 of 'D' does not fit in u8 (minimum 0)".to_string(),
            "K - 4".to_string(),
        )],
        "{src}"
    );
}

const K_AND_D: &str = "const K : u8 = 3\nconst D : u8 = K - 4\n";

#[test]
fn a_constant_that_does_not_fit_its_type_is_e2010_alone_as_a_shift_amount() {
    for body in [
        "    y = w >> D",
        "    y = w << D",
        "    y = (w >> D) | (w << D)",
        "    y = w >> (D + 0)",
    ] {
        assert_only_the_declaration_e2010(&format!("{K_AND_D}\n{}", module(W600, body)));
    }
    // Değeri D'den gelen sabit de tutulur (E = D): yine tek tanı.
    let src = format!(
        "{K_AND_D}const E : u8 = D\n\n{}",
        module(W600, "    y = w >> E")
    );
    assert_only_the_declaration_e2010(&src);
    // Modülden sonra bildirilen sabit.
    let src = format!("{}\n{K_AND_D}", module(W600, "    y = w << D"));
    assert_only_the_declaration_e2010(&src);
}

#[test]
fn a_constant_that_does_not_fit_its_type_is_e2010_alone_in_a_generic_module() {
    // Generic modülün gövdesindeki `M - D` ve `x << D`: G<3> ile örneklenir;
    // tek tanı D'nin bildirimindeki E2010.
    let src = format!(
        "{K_AND_D}
module G<const M : u8> {{
    in  x : uint<600>
    out y : uint<600>
    y = x >> (M - D)
}}

module H<const M : u8> {{
    in  x : uint<600>
    out y : uint<600>
    y = x << D
}}

module Top {{
    in  x : uint<600>
    out a : uint<600>
    out b : uint<600>
    let g = G<3> {{ x: x }}
    let h = H<3> {{ x: x }}
    a = g.y
    b = h.y
}}
"
    );
    assert_only_the_declaration_e2010(&src);
}

#[test]
fn a_constant_that_does_not_fit_its_type_as_a_generic_argument_gets_no_e2024() {
    // `G<D>`: argümanın denetimi (ayrıştırmada) -1'i parametrenin tipiyle
    // karşılaştırır (E2010); gövdedeki `x >> M` E2024 almaz. Bu düzeyde
    // D'nin bildirimi de E2010 alır (#214); `volt check` ayrıştırma
    // hatasından sonra durur ve yalnız argümanınkini gösterir. Bu dosyanın
    // iddiası kaydırma kuralınındır: E2024 yok, tanılar yalnız E2010.
    let src = format!(
        "{K_AND_D}
module G<const M : u8> {{
    in  x : uint<600>
    out y : uint<600>
    y = x >> M
}}

module Top {{
    in  x : uint<600>
    out a : uint<600>
    let g = G<D> {{ x: x }}
    a = g.y
}}
"
    );
    let parsed = parse(FileId(0), &src);
    let all: Vec<String> = parsed
        .diagnostics
        .iter()
        .chain(analyze(&parsed.ast).diagnostics.iter())
        .map(|d| d.code.as_str().to_string())
        .collect();
    assert!(!all.is_empty(), "{src}");
    assert!(all.iter().all(|c| c == "E2010"), "{all:?}\n{src}");
}
