//! W2019 (ADR-0199, #818): `& | ^` işleminin dar yana kesilen geniş
//! işleneni; v0.2.0 kuralının geçiş uyarısı.
//!
//! Beklenen yerler ADR-0199 Karar 5'ten elle yazılmıştır. Verilator testi
//! ADR'nin tablosunu ve yardımın iki yolunu elle hesaplanmış değerlerle
//! karşılaştırır. İşlem, işlenen, bağlam ve genişlik bileşimlerinin
//! taraması `bitwise_cut_scan_tests`'tedir.

mod shadow_corpus;
mod tools;

use std::path::{Path, PathBuf};
use std::process::Command;

use volt_diagnostics::{Diagnostic, ErrorCode};
use volt_hir::analyze;
use volt_syntax::{parse, FileId};

const PORTS: &str = "    in  a : u8
    in  b : u8
    in  c : u8
    in  w : u16
    in  n : u4
    in  s : i8
    in  r : i8
    in  t : Trit
    in  e : bool
    in  k : u2
";

/// Tanılar; ayrıştırma temizdir ve hata yoktur (uyarı reddetmez).
fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "{src}\n{:?}",
        parsed.diagnostics
    );
    let found = analyze(&parsed.ast).diagnostics;
    assert!(
        found.iter().all(|d| d.code.is_warning()),
        "{src}\n{found:#?}"
    );
    found
}

/// Kaynağın W2019'ları: uyarının gösterdiği metin, konum sırasıyla.
fn cut(src: &str) -> Vec<String> {
    let mut spans: Vec<(usize, usize)> = diagnostics(src)
        .iter()
        .filter(|d| d.code == ErrorCode::W2019)
        .map(|d| {
            let span = d.primary_span().expect("konum").span;
            (span.start as usize, span.end as usize)
        })
        .collect();
    spans.sort_unstable();
    spans
        .into_iter()
        .map(|(start, end)| src[start..end].to_string())
        .collect()
}

fn module(out: &str, body: &str) -> String {
    format!(
        "const K : u8 = 3\nconst KS : i8 = 3\n\nmodule M {{\n{PORTS}    out y : {out}\n    {body}\n}}\n",
        body = body.replace("OR", "((a * b) | c)")
    )
}

/// `body`'yi (`y`'yi `out` tipinde süren) bir modülde dener.
fn operands(out: &str, body: &str) -> Vec<String> {
    cut(&module(out, body))
}

fn only(src: &str) -> Diagnostic {
    let mut found = diagnostics(src);
    found.retain(|d| d.code == ErrorCode::W2019);
    assert_eq!(found.len(), 1, "{src}\n{found:#?}");
    found.remove(0)
}

fn help(d: &Diagnostic) -> &str {
    d.help.as_deref().expect("yardım")
}

// ═══ İleti ═════════════════════════════════════════════════════════════

/// ADR-0199 Karar 6'nın metni, harfi harfine; makine önerisi yok.
#[test]
fn issue_818_the_message_names_both_widths_and_both_ways() {
    let d = only(&module("u16", "y = (a * b) | c"));
    assert_eq!(
        d.message,
        "this operand of '|' is cut to 8 bits before the operation (its natural width is 16); \
         from v0.2.0 it keeps its natural width (#818)"
    );
    assert_eq!(
        help(&d),
        "put this operand in a 'let' with an explicit width: 'let v : u16 = …' with 'as u16' on \
         the other operand gives the v0.2.0 value now, 'let v : u8 = …' keeps today's value"
    );
    assert_eq!(
        d.primary_span().map(|s| s.label.clone()),
        Some("a 16-bit value, cut to 8 bits".to_string())
    );
    assert!(d.suggestions.is_empty(), "{d:#?}");
    let d = only(&module("i16", "y = r ^ (s + r)"));
    assert!(d.message.starts_with("this operand of '^' "), "{d:#?}");
    assert!(
        help(&d).contains("'let v : i9 = …' with 'as i9'")
            && help(&d).contains("'let v : i8 = …' keeps"),
        "{d:#?}"
    );
    // Ortak genişlik 9'dur: bugünkü değeri 9 bitlik `let` korur.
    let d = only(&module("u16", "y = (a * b) | (a + b)"));
    assert!(help(&d).contains("'let v : u9 = …' keeps"), "{d:#?}");
}

/// Bağlam işlemi ortak genişlikten geniş hesaplatıyorsa işlenen kesilmez;
/// v0.2.0'da değişen, işlemin genişliğidir. İleti onu söyler.
#[test]
fn an_operation_wider_than_its_type_gets_the_other_message() {
    let d = only(&module(
        "u16",
        "let v = ((K * 3) & (b + c)) - 5\n    y = v as u16",
    ));
    assert_eq!(
        d.message,
        "this '&' is 9 bits wide, the width that its operands share, and this operand is 16 bits \
         wide; from v0.2.0 the '&' is as wide as its widest operand (#818)"
    );
    assert_eq!(d.spans[0].label, "a 16-bit value");
    // Bu işlem 10 bitte hesaplanır; `let v : u10` öteki işlenenle (en çok
    // 9 bit) buluşmaz, `u9` ise başka bir ifadede bit yitirirdi: söylenmez.
    assert!(
        help(&d).contains("'let v : u16 = …' with 'as u16'") && !help(&d).contains("today"),
        "{d:#?}"
    );
}

/// Trit çarpımı bölgesini kendi genişliğinde hesaplatır: işlenen kesilmez,
/// değişen işlemin tipidir ve bugünkü değeri koruyan dar yol söylenmez.
#[test]
fn a_trit_product_operand_leaves_the_v0_2_0_way_alone_in_the_help() {
    let d = only(&module(
        "i16",
        "let v = (t * (s * r)) | r\n    y = v as i16",
    ));
    assert!(help(&d).contains("'let v : i16 = …'"), "{d:#?}");
    assert!(!help(&d).contains("today"), "{d:#?}");
}

/// 64 bitten geniş tam sayı tipi yok: kaçınma yolu da yok (W2016 gibi).
#[test]
fn above_64_bits_the_help_offers_no_way_around() {
    let src = |w: u32| {
        format!(
            "module M {{\n    in  a : u{w}\n    in  b : u{w}\n    out y : bool\n    \
             y = ((a + b) | a) == 5\n}}\n"
        )
    };
    let d = only(&src(63));
    assert!(help(&d).contains("'let v : u64 = …'"), "{d:#?}");
    let d = only(&src(64));
    assert_eq!(
        help(&d),
        "no integer type is 65 bits wide yet (the widest is 64), so the cut cannot be avoided \
         until the rule changes in v0.2.0; see issue #818"
    );
}

// ═══ Uyarının çıktığı yerler ═══════════════════════════════════════════

#[test]
fn a_reader_that_sees_the_cut_or_the_width_warns() {
    for (out, body) in [
        ("u16", "y = (a * b) | c"),
        ("u16", "y = (a * b) ^ c"),
        ("u16", "y = c | (a * b)"),
        ("u16", "y = OR + c"),
        ("u16", "y = OR / c"),
        ("u8", "y = OR / c"),
        ("u8", "y = OR % c"),
        ("u16", "y = OR as u16"),
        ("u16", "y = ~OR"),
        ("bool", "y = OR == c"),
        ("bool", "y = OR == 5"),
        ("bool", "y = OR < K"),
        ("u16", "let v = OR\n    y = v as u16"),
        ("u16", "y = if e { (a * b) | c } else { c }"),
        ("u16", "y = match k { 0 => c, _ => (a * b) | c }"),
        ("u16", "y = OR << 1"),
        ("u8", "y = c >> OR"),
        ("u8", "y = match OR { 0 => a, _ => c }"),
        ("bool", "y = OR[n]"),
        ("bits<8>", "y = OR as bits<8>"),
        // İşaretsiz `&`: değer aynı, yalnız tipin genişliği değişir.
        ("u16", "let v = (a * b) & c\n    y = v as u16"),
        ("bool", "y = ((a * b) & c) == b"),
        ("bits<8>", "y = ((a * b) & c) as bits<8>"),
        ("u16", "y = ~((a * b) & c)"),
    ] {
        assert_eq!(operands(out, body), ["a * b"], "{body}");
    }
    for (out, body) in [
        ("u9", "y = (a + b) | c"),
        ("u16", "y = ((a + b) | c) >> 1"),
        ("u8", "y = ((a + b) | c) >> 1"),
    ] {
        assert_eq!(operands(out, body), ["a + b"], "{body}");
    }
    for (out, body) in [
        ("i16", "y = (s * r) & r"),
        ("i16", "y = (s * r) | r"),
        ("i17", "y = -((s * r) | r)"),
        ("i16", "y = (s * r) | (t * r)"),
        // `-s` i9'dur ve i8 ile hedefte buluşur; v0.2.0'da `&` 16 bittir,
        // hedefe sığmaz: E2001.
        ("i9", "y = r - ((-s) & (s * r))"),
        ("i9", "y = r / ((-s) & (s * r))"),
    ] {
        assert_eq!(operands(out, body), ["s * r"], "{body}");
    }
    for (out, body, operand) in [
        // Yukarıdaki E2001; burada değer (9 & -s) hedefe sığar, tip sığmaz.
        ("i9", "y = r / ((-s) & (KS * 3))", "KS * 3"),
        ("i9", "y = ((-s) & (KS * 3)) / r", "KS * 3"),
        // İşlenenin içindeki toplam da kesiliyor: a = 255, b = 200 için
        // v0.2.0'da 710 ^ 3, bugün 710'un alt 9 biti (198) ile.
        ("u16", "y = ((a + b) + a) ^ K", "(a + b) + a"),
    ] {
        assert_eq!(operands(out, body), [operand], "{body}");
    }
}

/// Trit çarpımının yanında daraltan bir dönüşüm varsa SV çarpımı işlemin
/// tipine keser: t = 1, s = 100, r = -20 iken -2000 | 80 bugün 112,
/// v0.2.0'da -1936.
#[test]
fn a_trit_product_beside_a_narrowing_cast_warns() {
    for body in [
        "y = (t * (s * r)) | ((s + r) as i8)",
        "y = (t * (s * r)) ^ (((s * r) as i8) + s)",
        // İşlemin aralığı i8..i9: çarpım alt uca, 8 bite kesilir.
        "y = (t * (s * r)) ^ (((s + r) as i8) + s)",
    ] {
        assert_eq!(operands("i16", body), ["t * (s * r)"], "{body}");
    }
    // Kesen, işlenenin kendi `~`'si ya da kaydırmasıdır.
    for operand in ["~(t * (s * r))", "(t * (s * r)) >> 1"] {
        let body = format!("y = ({operand}) ^ r");
        assert_eq!(operands("i16", &body), [operand], "{body}");
    }
}

/// `t * x`'in tipi `x`'in tipidir (ADR-0199 Karar 2): `x`'in içindeki kesme de
/// kalkınca çarpım genişler. s = r = 100, t = 1 iken `(s + r) + r` v0.2.0'da
/// 300, bugün 9 bitte -212'dir.
#[test]
fn a_trit_product_is_as_wide_as_its_integer_side() {
    for (body, natural) in [
        ("y = (t * ((s + r) + r)) & r", 10),
        ("y = (t * ((s * r) + r)) & r", 17),
        ("y = r | (((s * r) + r) * t)", 17),
        ("y = ((t * ((s * r) + r)) - r) ^ r", 18),
    ] {
        let d = only(&module("i20", body));
        let width = format!("(its natural width is {natural})");
        assert!(d.message.contains(&width), "{body}: {}", d.message);
        assert!(
            help(&d).contains(&format!("'let v : i{natural} = …'")),
            "{body}: {}",
            help(&d)
        );
    }
}

/// Generic `S : Trit` ile kurulan ağaç (`S + 1`, i3) bağlamın genişliğine
/// uymaz (#626): Trit sinyalli eşiyle aynı uyarıyı alır.
#[test]
fn a_tree_of_a_generic_trit_warns_like_the_trit_signal() {
    for form in [
        "(T + 1) | (p * p)",
        "(T + T) | (p * p)",
        "(p * p) ^ (1 - T)",
        "p + 1 | T + (-1)",
        "((T + 1) + 1) | (p * p)",
        "~(T + 1) | (p * p)",
    ] {
        let [generic, signal] = ["S", "t"].map(|name| {
            let body = form.replace('T', name);
            let src = format!(
                "module F<const S : Trit> {{\n    in  t : Trit\n    in  p : i3\n    out y : i16\n    y = {body}\n}}\n\nmodule Top {{\n    in  t : Trit\n    in  p : i3\n    out y : i16\n    let f = F<1> {{ t: t, p: p }}\n    y = f.y\n}}\n"
            );
            only(&src).message
        });
        assert_eq!(generic, signal, "{form}");
    }
}

/// Bugün hesaplandığı genişlik bilinmiyorsa bugünkü değeri koruyan yol
/// söylenmez: SV `(s + r) + s`'yi 9 bitte bırakabilir, iç `|`'yı yanındaki
/// çarpımın 16 bitinde yapar; `let v : i8` başka değer verirdi.
#[test]
fn an_unknown_width_today_leaves_the_v0_2_0_way_alone_in_the_help() {
    for (body, wide) in [
        ("y = s - (((s + r) + s) ^ r)", "i10"),
        ("y = (t * (s * r)) ^ ((r * r) | r)", "i16"),
        ("y = ((t * (s * r)) ^ (t * (r * r))) ^ ((s * r) | s)", "i16"),
    ] {
        let d = only(&module("i16", body));
        let wide = format!("'let v : {wide} = …'");
        assert!(
            help(&d).contains(&wide) && !help(&d).contains("today"),
            "{body}: {d:#?}"
        );
    }
}

/// `as i8` Trit çarpımının geniş bölgesini de keser (#825): hedef yalnız
/// iki kuralda aynı olan alt 8 biti alır.
#[test]
fn a_cast_that_cuts_the_region_of_a_trit_product_does_not_warn() {
    for body in [
        "y = (r ^ (t * (s * r))) as i8",
        "y = (r ^ (if e { s } else { t * (s * r) })) as i8",
        "y = (~(r ^ (if e { s } else { t * (s * r) }))) as i8",
        "y = ((r ^ (if e { s } else { t * (s * r) })) + r) as i8",
        "y = (-(r ^ (t * (s * r)))) as i8",
        "y = (-(r ^ (s * r))) as i8",
        "y = ((r ^ (t * (s * r))) << 1) as i8",
    ] {
        assert_eq!(operands("i16", body), [""; 0], "{body}");
    }
    // Dönüşüm 8 bitten çoğunu okuyor ya da işlem her biti okuyor.
    for body in [
        "y = (r ^ (t * (s * r))) as i9",
        "y = (-(r ^ (t * (s * r)))) as i16",
        "y = ((r ^ (t * (s * r))) << 1) as i9",
        "y = ((r ^ (t * (s * r))) >> 1) as i8",
        "y = ((r ^ (t * (s * r))) / 3) as i8",
    ] {
        assert_eq!(operands("i16", body), ["t * (s * r)"], "{body}");
    }
    // Tipi i16'dır, ama çarpma bugün 9 bitte yapılır: 16 bit okunurken
    // işlemin kendi tipine güvenilmez.
    let body = "y = ((((t * r) << 1) & (t * (s + r))) * 5) as i16";
    assert_eq!(operands("i16", body), ["t * (s + r)"], "{body}");
}

/// Trit çarpımı işlenenin kendisiyse bugün doğal genişliğinde hesaplanır;
/// bir çarpmanın çarpanıysa çarpma çarpanların genişliğinde yapılır ve
/// işlenen kesilir: s = r = 127, t = 1 için `s * (t * (s + r))` bugün 2,
/// v0.2.0'da 32258'dir.
#[test]
fn a_multiplication_by_a_trit_product_is_cut_and_warns() {
    for (body, operand) in [
        ("y = (s * (t * (s + r))) ^ r", "s * (t * (s + r))"),
        ("y = r | ((t * (s + r)) * s)", "(t * (s + r)) * s"),
        (
            "y = (s * (r + t * (s + r))) & (s + r)",
            "s * (r + t * (s + r))",
        ),
        ("y = (~(s * (t * (s + r)))) ^ r", "~(s * (t * (s + r)))"),
        (
            "y = ((s * (t * (s + r))) + (r * (t * (s + r)))) ^ r",
            "(s * (t * (s + r))) + (r * (t * (s + r)))",
        ),
    ] {
        assert_eq!(operands("i20", body), [operand], "{body}");
        assert_eq!(operands("i8", body), [""; 0], "{body}");
    }
    assert_eq!(operands("i20", "y = (t * (s * r)) ^ r"), [""; 0]);
}

/// Kolunda Trit çarpımı olan seçim işlemin tipine kesilir, okuyan daha geniş
/// olsa da: e = false, t = 1, s = r = -128 için üç biçim bugün 0, 0 ve 128
/// verir (Verilator), v0.2.0'da 16384 * 5 = 81920, 81920 ve 16512.
#[test]
fn a_select_with_a_trit_product_arm_is_cut_and_warns() {
    let select = "if e { s } else { t * (s * r) }";
    for body in [
        format!("y = ((s + r) & ({select})) * 5"),
        format!("y = ((t * (s + r)) & ({select})) * 5"),
        format!("y = (((s + r) >> 1) & ({select})) - r"),
    ] {
        assert_eq!(operands("i20", &body), [select], "{body}");
        assert_eq!(operands("i8", &body), [""; 0], "{body}");
    }
}

/// İç içe işlemde kesen her işlem kendi işlenenini gösterir.
#[test]
fn every_cut_operand_warns_once_at_its_own_place() {
    assert_eq!(
        operands("u16", "y = ((a * b) | c) | (b * c)"),
        ["a * b", "b * c"]
    );
    assert_eq!(operands("u16", "y = ((a * b) ^ (a + b)) + c"), ["a * b"]);
    // İkisi de aynı genişlikteyse soldaki.
    assert_eq!(
        operands("u16", "y = ((a + b) + a) | ((b + a) + b)"),
        ["(a + b) + a"]
    );
}

/// Fonksiyon gövdesi, `on` ve `comb` içi, struct alanı, örnek portu ve
/// yineleme.
#[test]
fn the_warning_does_not_depend_on_where_the_expression_stands() {
    let src = "\
struct P { f : u16 }

fn mix(a : u8, b : u8) -> u16 {
    (a * b) | a
}

module Sub {
    in  p : u16
    out q : u16
    q = p
}

module M {
    in  clk : clock
    in  a : u8
    in  b : u8
    in  c : u8
    out y1 : u16
    out y2 : u16
    out y3 : u16
    out y4 : P
    out y5 : u16
    out y6 : [u16; 2]
    reg r : u16 = 0
    on clk {
        r <= (a - b) | c
    }
    y1 = r
    comb {
        let v = (a + b) | c
        y2 = v as u16
        y6 = [0, 0]
        for i in 0..2 {
            y6[i] = (a + 1) | c
        }
    }
    y3 = mix(a, b)
    y4 = P { f: (b * c) ^ a }
    let sub = Sub { p: (b + c) ^ a }
    y5 = sub.q
}
";
    let mut found = cut(src);
    found.sort();
    assert_eq!(
        found,
        ["a * b", "a + 1", "a + b", "a - b", "b * c", "b + c"]
    );
}

// ═══ Uyarının çıkmadığı yerler ═════════════════════════════════════════

#[test]
fn a_form_that_v0_2_0_does_not_change_is_quiet() {
    for (out, body) in [
        ("u8", "y = (a * b) | c"),
        ("u16", "y = ((a * b) | c) as u8 as u16"),
        ("u8", "y = ~OR"),
        ("u8", "y = OR + c"),
        ("u8", "y = OR << 1"),
        ("bool", "y = OR[3]"),
        // Literal öteki yana uyar; iki yan aynı doğal genişliktedir.
        ("u16", "y = (a * b) & 0xFF"),
        ("u16", "y = (a * b) | 3"),
        ("u16", "y = (a * b) ^ (b * c)"),
        ("u16", "let v = (a + b) ^ (b + c)\n    y = v as u16"),
        // Kesilen bitler sonuca ulaşmaz.
        ("u8", "y = (OR & 15) / 3"),
        ("u16", "y = OR & n as u8"),
        ("u16", "y = ((a * b) & 7) | c"),
        ("u16", "y = ((a + b) >> 1) | c"),
        // İşaretsiz `&`'nin değeri dar yanı aşmaz.
        ("u16", "y = (a * b) & c"),
        ("u16", "y = ((a * b) & c) + c"),
        ("u8", "y = ((a * b) & c) / 3"),
        ("bool", "y = ((a * b) & c) == 5"),
        // Bugünkü SV doğal genişlikteki değeri verir (Trit çarpımı).
        ("i16", "y = (t * (s * r)) & r"),
        ("i16", "y = (t * (s * r)) | r"),
        ("i16", "y = (t * (s * r)) | (r + s)"),
        ("i16", "y = (t * (s * r)) ^ (r << 2)"),
        ("i16", "y = (t * (s * r)) ^ (~r)"),
        // v0.2.0'da işlenen hedef kadar geniş: E2001 olmaz, `&` değeri korur.
        ("u16", "y = ((a * b) & c) + 5"),
        ("i16", "y = (-(t * s)) ^ (t * (s * r))"),
        // Yardımın iki yolu.
        ("u16", "let v : u16 = a * b\n    y = v | (c as u16)"),
        ("u16", "let v : u8 = a * b\n    y = v | c"),
    ] {
        assert!(operands(out, body).is_empty(), "{body}");
    }
    // `const` tam değerle hesaplanır.
    assert!(cut("const A : u8 = 200\nconst B : u16 = (A * A) | A\n").is_empty());
}

// ═══ Öteki geçiş uyarıları ═════════════════════════════════════════════

/// Bir ifadenin tek ebeveyni vardır: W2019 bit işleminin, W2015 ve W2016
/// aritmetiğin işleneninde, W2018 koldadır. İkisi de doğruysa ikisi de
/// kalır, aynı konumda iki uyarı çıkmaz.
#[test]
fn two_transition_warnings_never_share_a_place() {
    let transition = [
        ErrorCode::W2015,
        ErrorCode::W2016,
        ErrorCode::W2017,
        ErrorCode::W2018,
        ErrorCode::W2019,
    ];
    for (out, body, expected) in [
        (
            "u8",
            "y = ((a + b) | (a * b)) / c",
            &["W2015 (a + b) | (a * b)", "W2019 a * b"][..],
        ),
        (
            "u16",
            "y = (a * b - a) | c",
            &["W2016 a * b", "W2019 a * b - a"],
        ),
        (
            "u16",
            "let v = if e { c } else { (a + b) | (a * b) }\n    y = v as u16",
            &["W2018 (a + b) | (a * b)", "W2019 a * b"],
        ),
        (
            "u16",
            "y = (if e { a + b } else { a * b }) | c",
            &["W2018 a * b", "W2019 if e { a + b } else { a * b }"],
        ),
        ("u16", "y = (a * b) | c", &["W2019 a * b"]),
    ] {
        let src = module(out, body);
        let mut found: Vec<((u32, u32), String)> = diagnostics(&src)
            .iter()
            .filter(|d| transition.contains(&d.code))
            .map(|d| {
                let s = d.primary_span().expect("konum").span;
                let text = &src[s.start as usize..s.end as usize];
                ((s.start, s.end), format!("{} {text}", d.code.as_str()))
            })
            .collect();
        let mut texts: Vec<&str> = found.iter().map(|(_, t)| t.as_str()).collect();
        texts.sort_unstable();
        assert_eq!(texts, expected, "{body}");
        found.sort();
        found.dedup_by_key(|(span, _)| *span);
        assert_eq!(found.len(), expected.len(), "{body}: aynı konum");
    }
}

// ═══ tests/ui ve derlem ════════════════════════════════════════════════

fn fixture(name: &str) -> String {
    let path = shadow_corpus::repo_root().join("tests/ui").join(name);
    std::fs::read_to_string(&path)
        .expect("fikstür")
        .replace("\r\n", "\n")
}

#[test]
fn ui_818_the_warned_form_and_the_two_ways() {
    let src = fixture("fail/818_bitwise_operand_cut_warning.volt");
    assert!(src.starts_with("//~ W2019"), "{src}");
    assert_eq!(cut(&src), ["a * b"]);
    assert!(cut(&fixture("pass/818_bitwise_operand_explicit_width.volt")).is_empty());
}

/// `dir` altındaki `.volt` dosyaları (`target`, `build` ve noktalı dizinler
/// hariç), sıralı.
fn volt_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir).expect("dizin");
    let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() {
            if name != "target" && name != "build" && !name.starts_with('.') {
                volt_files(&path, out);
            }
        } else if name.ends_with(".volt") {
            out.push(path);
        }
    }
}

/// Bir birimin W2019 sayısı, `volt check`'in anlamsal aşamalarıyla.
fn unit_count(main: &Path) -> usize {
    let Ok(unit) = volt_hir::unit_load::load_unit(main) else {
        return 0;
    };
    if shadow_corpus::has_error(&unit.parsed.diagnostics)
        || shadow_corpus::has_error(&unit.diagnostics)
    {
        return 0;
    }
    let imports = volt_hir::check_imports(&unit.parsed.ast, &unit.info);
    volt_hir::analyze_unit(&unit.parsed.ast, &imports.scopes)
        .diagnostics
        .iter()
        .filter(|d| d.code == ErrorCode::W2019)
        .count()
}

/// Derlemde W2019 alan dosyalar ve uyarı sayısı (ADR-0199 "Doğrulama").
/// Örnekler, şablonlar ve kitap uyarısızdır.
#[test]
fn the_corpus_warns_in_these_files_and_nowhere_else() {
    let mut files = Vec::new();
    for dir in ["examples", "tests", "templates", "demo", "crates"] {
        volt_files(&shadow_corpus::repo_root().join(dir), &mut files);
    }
    let mut hits = Vec::new();
    for file in &files {
        let count = unit_count(file);
        if count > 0 {
            hits.push(format!("{} {count}", shadow_corpus::display_name(file)));
        }
    }
    let work = std::env::temp_dir().join(format!("volt-bitcut-book-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    let mut in_book = 0;
    let blocks = shadow_corpus::book_blocks(&work, &mut |main| in_book += unit_count(main));
    let _ = std::fs::remove_dir_all(&work);
    assert!(
        files.len() > 1000 && blocks > 20,
        "{} {blocks}",
        files.len()
    );
    assert_eq!(in_book, 0);
    assert_eq!(
        hits,
        [
            "tests/real_bugs/132_inlined_fn_let_flex_width.volt 1",
            "tests/real_bugs/626_generic_trit_const_width.volt 2",
            "tests/ui/fail/818_bitwise_operand_cut_warning.volt 1",
            "tests/ui/pass/124_block_let_on_comb.volt 1",
            "tests/ui/pass/626_generic_trit_literal_arith.volt 2",
            "tests/ui/pass/6271_bit_not_over_growing_sum.volt 1",
        ]
    );
}

// ═══ Değerler ══════════════════════════════════════════════════════════

/// ADR-0199'un tablosu ve yardımın iki yolu. İlk sütun a = 255, b = 200:
/// a * b = 51000 = 0xC738, alt 8 biti 56; a + b = 455 = 0x1C7, alt 8 biti
/// 199. İkinci sütun a = b = 16: 256, alt 8 biti 0; toplam 32. İkisinde
/// c = 3, s = 100, r = -20, t = 1: s * r = -2000 = 0xF830, alt 8 biti 48;
/// -20 = 0xFFEC (kapıya 236 yazılır), (s + r) as i8 = 80 = 0x50.
#[test]
fn todays_values_and_the_values_of_the_two_ways_in_simulation() {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let forms: [(&str, &str, &str, u32, u32); 24] = [
        // 56 | 3 = 56 ^ 3 = 59; 0 | 3 = 3.
        ("u16", "", "(a * b) | c", 59, 3),
        ("u16", "", "(a * b) ^ c", 59, 3),
        ("u16", "", "(a * b) & c", 0, 0),
        ("u16", "", "(a + b) | c", 199, 35),
        ("u16", "", "OR + c", 62, 6),
        ("u16", "", "OR / c", 19, 1),
        ("u16", "", "((a + b) | c) >> 1", 99, 17),
        ("u16", "", "OR as u16", 59, 3),
        // 255 - 59, 255 - 3.
        ("u16", "", "~OR", 196, 252),
        ("u16", "let v = OR", "v as u16", 59, 3),
        // 0x30 & 0xEC = 0x20; 0x30 | 0x50 = 0x70.
        ("i16", "", "(s * r) & r", 32, 32),
        ("i16", "", "(t * (s * r)) | ((s + r) as i8)", 112, 112),
        // Uyarısız: bugün de doğal genişlikteki değer.
        ("u8", "", "(a * b) | c", 59, 3),
        ("u16", "", "(a * b) & 0xFF", 56, 0),
        ("i16", "", "(t * (s * r)) & r", 0xF820, 0xF820),
        // Yardımın iki yolu.
        ("u16", "let v : u16 = a * b", "v | (c as u16)", 51003, 259),
        ("u16", "let v : u8 = a * b", "v | c", 59, 3),
        ("u16", "let v : u9 = a + b", "(v | (c as u9)) >> 1", 227, 17),
        ("u16", "let v : u8 = a + b", "(v | c) >> 1", 99, 17),
        // 65535 - 51003, 65535 - 259.
        (
            "u16",
            "let v : u16 = a * b",
            "~(v | (c as u16))",
            14532,
            65276,
        ),
        ("u16", "let v : u8 = a * b", "~(v | c)", 196, 252),
        (
            "i16",
            "let v : i16 = s * r",
            "v & (r as i16)",
            0xF820,
            0xF820,
        ),
        ("i16", "let v : i8 = s * r", "v & r", 32, 32),
        // Sonucu geniş bir `let`e almak yetmez.
        ("u16", "let v : u16 = (a * b) | c", "v", 59, 3),
    ];
    let mut src = format!("const K : u8 = 3\n\nmodule Table {{\n{PORTS}");
    for (i, (out, ..)) in forms.iter().enumerate() {
        src += &format!("    out y{i} : {out}\n");
    }
    for (i, (_, named, read, ..)) in forms.iter().enumerate() {
        // Ad `let`'in kendisinde ve onu okuyan ifadede.
        let own = |text: &str| {
            text.replace("OR", "((a * b) | c)")
                .split_inclusive(|c: char| !c.is_alphanumeric())
                .map(|word| match word.strip_prefix('v') {
                    Some(rest) if !rest.starts_with(char::is_alphanumeric) => format!("v{i}{rest}"),
                    _ => word.to_string(),
                })
                .collect::<String>()
        };
        src += &format!("    {}\n    y{i} = {}\n", own(named), own(read));
    }
    src +=
        "}\n\ntest \"table\" {\n    let dut = Table { };\n    dut.c = 3;\n    dut.s = 100;\n    \
            dut.r = 236;\n    dut.t = 1;\n";
    for (a, b, second) in [(255, 200, false), (16, 16, true)] {
        src += &format!("    dut.a = {a};\n    dut.b = {b};\n    step(1);\n");
        for (i, (.., one, two)) in forms.iter().enumerate() {
            let value = if second { two } else { one };
            src += &format!("    assert_eq(dut.y{i}, {value});\n");
        }
    }
    src += "}\n";
    let dir = std::env::temp_dir().join(format!("volt-bitcut-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    std::fs::write(dir.join("table_test.volt"), &src).expect("yaz");
    let output = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1")
        .current_dir(&dir)
        .args(["test", "table_test.volt", "--target-dir", "build"])
        .output()
        .expect("volt test");
    let _ = std::fs::remove_dir_all(&dir);
    let out = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(0), "{out}\n{src}");
    assert!(out.contains("test result: ok. 1 passed; 0 failed"), "{out}");
}

/// Türkçe ileti ve yardım aynı sayıları taşır.
#[test]
fn the_turkish_message_carries_the_same_widths() {
    let dir = std::env::temp_dir().join(format!("volt-bitcut-tr-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    let file = dir.join("m.volt");
    std::fs::write(&file, module("u16", "y = (a * b) | c")).expect("yaz");
    let output = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_LANG", "tr")
        .env("NO_COLOR", "1")
        .arg("check")
        .arg(&file)
        .output()
        .expect("volt check");
    let _ = std::fs::remove_dir_all(&dir);
    let out = String::from_utf8_lossy(&output.stderr).into_owned()
        + &String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(
        out.contains("W2019") && out.contains("8 bite kesiliyor (doğal genişliği 16)"),
        "{out}"
    );
    assert!(
        out.contains("'let v : u16 = …'") && out.contains("'let v : u8 = …'"),
        "{out}"
    );
}
