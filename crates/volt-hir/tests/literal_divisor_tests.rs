//! `/` ve `%`'nin literal işleneni, bölmenin yapıldığı genişliğe sığmalı
//! (#786): `y = (a + b) / 256` (a, b, y : u8) bölmeyi 8 bitte yapar ve 256
//! orada `8'h0`'dır. Sığmayan literal, yerinde ve bir kez E2010 alır.
//!
//! Reddedilen her biçimin 0.1.25'teki değeri Verilator 5.054'te ölçüldü;
//! kesin değerden farklıdır (`tests/real_bugs/786_*.volt`). Doğru sonuç
//! veren biçimler reddedilmez.

use volt_syntax::{parse, FileId};

const PORTS: &str =
    "    in  a : u8\n    in  b : u8\n    in  c : u8\n    in  x : i8\n    in  z : i8\n\
    \x20   in  n : u3\n    in  s : bool\n    in  sel : u2\n    in  p : bits<8>\n    in  t : Trit\n";

const FNS: &str = "const K : u8 = 200\nfn half(v : u8) -> u8 {\n    v\n}\n";

fn design(body: &str) -> String {
    format!("{FNS}module M {{\n{PORTS}{body}\n}}\n")
}

/// Hataların kodu, birincil konumundaki metin, iletisi ve yardımı.
fn errors(src: &str) -> Vec<(String, String, String, String)> {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "{src}\n{:?}",
        parsed.error_codes()
    );
    volt_hir::analyze(&parsed.ast)
        .diagnostics
        .iter()
        .filter(|d| !d.code.is_warning())
        .map(|d| {
            let span = d.primary_span().expect("birincil konum").span;
            (
                d.code.as_str().to_string(),
                src[span.start as usize..span.end as usize].to_string(),
                d.message.to_string(),
                d.help.clone().expect("yardım"),
            )
        })
        .collect()
}

/// `(hedef tipi, ifade, literal, bölmenin genişliği)`.
const CUT: &[(&str, &str, &str, u32)] = &[
    // Bölen; bölünen esnek (u8..u9, u8..u16).
    ("u8", "(a + b) / 256", "256", 8),
    ("u8", "(a + b) % 256", "256", 8),
    ("u8", "(a + b) / 300", "300", 8),
    ("u8", "a * b / 1000", "1000", 8),
    ("u8", "a * b % 1000", "1000", 8),
    ("u9", "a * b / 512", "512", 9),
    // Bölünen.
    ("u8", "300 / (a + b)", "300", 8),
    ("u8", "300 % (a + b)", "300", 8),
    // İşaretli.
    ("i8", "(x + z) / 200", "200", 8),
    ("i8", "(x + z) / -200", "-200", 8),
    ("i8", "-200 / (x + z)", "-200", 8),
    ("i8", "x * z % 128", "128", 8),
    // Literal ifadeleri.
    ("u8", "(a + b) / (100 + 156)", "100 + 156", 8),
    ("u8", "(a + b) / (256 | 1)", "256 | 1", 8),
    ("u8", "(a + b) / (0x1FF & 0x100)", "0x1FF & 0x100", 8),
    ("u8", "(a + b) / (256 ^ 1)", "256 ^ 1", 8),
    ("u8", "(a + b) / (if s { 256 } else { 2 })", "256", 8),
    ("u8", "(a + b) / (if s { 2 } else { 257 })", "257", 8),
    ("u8", "(a + b) / (match sel { 0 => 256, _ => 2 })", "256", 8),
    // Bölme başka bir işlemin işleneni.
    ("u8", "(a + b) / 256 / 2", "256", 8),
    ("u8", "(a + b) / 256 + c", "256", 8),
    ("u8", "c - (a + b) / 256", "256", 8),
    ("u8", "((a + b) / 256) & c", "256", 8),
    ("u8", "~((a + b) / 256)", "256", 8),
    ("u8", "(if s { (a + b) / 256 } else { c }) + c", "256", 8),
    ("u8", "if s { (a + b) / 256 } else { c }", "256", 8),
    ("u8", "match sel { 0 => (a + b) / 256, _ => 1 }", "256", 8),
    // Dar işlemin içindeki bölme, geniş hedefte de dar genişlikte yapılır.
    ("u16", "((a + b) / 256) & c", "256", 8),
    ("u16", "(((a + b) / 256) & c) + a", "256", 8),
    ("u8", "(((a + b) / 256) & c) >> 1", "256", 8),
    ("u8", "(((a + b) / 256) & c) as u8", "256", 8),
    ("bool", "(((a + b) / 256) & c) == 1", "256", 8),
    ("bool", "1 < (((a + b) / 256) & c)", "256", 8),
    // Her seçim, kaydırma ve yerleşik fonksiyon işleneni kendi genişliğinde.
    ("bool", "p[(((a + b) / 256) & c) & 7]", "256", 8),
    ("bool", "(((a + b) / 256) & c)[0]", "256", 8),
    ("u8", "a >> (((a + b) / 256) & c)", "256", 8),
    ("u8", "a << (((a + b) / 256) & c)", "256", 8),
    ("u4", "popcount(((a + b) / 256) & c)", "256", 8),
    ("bool", "(((a + b) / 256) & c) == (a & b)", "256", 8),
    ("bool", "200 > (((a + b) / 256) & c)", "256", 8),
    (
        "u8",
        "match ((a + b) / 256) & c { 0 => 1, _ => 2 }",
        "256",
        8,
    ),
    // `-` sarar: doğal genişliğinde kalır, geniş hedefte de.
    ("u16", "((a & b) - (a + b) / 256) & c", "256", 8),
    ("i16", "-(((x + z) / 200) & z)", "200", 8),
    ("i8", "(x + z) / (~200 & 511)", "~200 & 511", 8),
    // Değeri bilinen `const` işlenen: 201 / 456 = 0, 201 / 200 = 1.
    ("u8", "(K + 1) / 456", "456", 8),
    ("u8", "456 % (K + 1)", "456", 8),
    ("u8", "(a + b) / (257 | 256)", "257 | 256", 8),
    // Değeri genişliğe bağlı işlem (işaretsiz `-`, `~`, doğal genişlikleri
    // farklı iki değişken, Trit çarpımı) doğal genişliğinde kalır.
    ("u16", "~(a + ~1 / 600)", "600", 9),
    ("u16", "(a - ~1 / 600) + b", "600", 9),
    ("u16", "b - (a - (1 + ~1 / 600))", "600", 9),
    ("u16", "b + (a - (if s { 1 } else { 200 }) / 600)", "600", 9),
    ("u16", "b + (600 / (~1 & 3) - a)", "600", 9),
    ("u16", "(K - ~1 / 600) + a", "600", 9),
    ("u16", "a + (K - (K + ~1 / 600))", "600", 9),
    ("i16", "(t * (x + 300 / (~1 & 7))) + z", "300", 9),
    ("i16", "-((x + 300 / (~1 & 7)) * t)", "300", 9),
    ("i16", "(t * (x + 300 / (~1 & 7))) & z", "300", 9),
    // Literal ağacıyla çarpım Trit çarpımı değildir: hedefin genişliğinde.
    ("u8", "(456 % ~0) * b", "456", 8),
    ("u8", "b * (1 + 300 / ~0)", "300", 8),
    // Kolunda Trit çarpımı olan `if` de doğal genişliğinde kalır.
    (
        "i16",
        "(if s { t * x } else { x - 300 / (~1 & 7) }) + z",
        "300",
        8,
    ),
    (
        "i16",
        "if s { t * (x + 300 / (~1 & 7)) } else { 0 }",
        "300",
        9,
    ),
    // Karşılaştırma: geniş yan sabitse dar yanın genişliği.
    ("bool", "(c & ((a + b) / 256)) == K + 1", "256", 8),
    ("bool", "K + 1 == (c & ((a + b) / 256))", "256", 8),
    ("bool", "K + 1 == (a & 300 / (~1 & 3))", "300", 8),
    ("bool", "(a & 300 / (~1 & 3)) == K + 1", "300", 8),
    ("u8", "half((a + b) / 256)", "256", 8),
    // Yalnız literaller.
    ("u3", "~1 / 10", "10", 3),
    ("u3", "~1 % 10", "10", 3),
    ("u8", "~1 / 300", "300", 8),
    ("u3", "(5 & 7) / 10", "10", 3),
    ("u3", "10 / (1 | 2)", "10", 3),
    ("u8", "a + ~1 / 300", "300", 8),
];

#[test]
fn a_literal_operand_wider_than_the_division_is_e2010_at_the_literal() {
    let mut wrong = Vec::new();
    for (ty, expr, literal, width) in CUT {
        let src = design(&format!("    out y : {ty}\n    y = {expr}"));
        let found = errors(&src);
        let ok = matches!(found.as_slice(), [(code, at, message, _)]
            if code == "E2010" && at == literal && message.contains(&format!("{width}")));
        if !ok {
            wrong.push(format!("{ty} = {expr}: {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// 0.1.25'te doğru sonuç veren biçimler: literal bölmenin genişliğine
/// sığıyor, ya da üst bitleri sonucun alt bitlerini değiştirmiyor.
const KEPT: &[(&str, &str)] = &[
    ("u8", "(a + b) / 255"),
    ("u8", "(a + b) % 10"),
    ("u8", "255 / (a + b)"),
    ("i8", "(x + z) / 127"),
    ("i8", "(x + z) / -128"),
    ("u9", "(a + b) / 256"),
    ("u16", "(a + b) / 256"),
    ("u16", "a * b / 1000"),
    ("u16", "300 / (a + b)"),
    ("u16", "(a + b) / 256 - 1"),
    ("u8", "((a + b) / 256) as u8"),
    ("u16", "((a + b) / 256) as u16"),
    ("u8", "((a as u16 + b as u16) / 256) as u8"),
    ("u8", "(a + b) / (257 & 255)"),
    ("u8", "(a + b) / ~1"),
    ("u8", "(a + b) / (if s { 3 } else { 2 })"),
    ("bool", "(a + b) / 256 == 1"),
    ("bool", "p[(a + b) / 256]"),
    ("u8", "a >> ((a + b) / 256)"),
    ("u8", "a << (300 / (a + b))"),
    ("u8", "((a + b) / 256 + c) >> 1"),
    // Alt bitler üst bitlere bağlı değil.
    ("u8", "(a + b) + 256"),
    ("u8", "(a + b) - 256"),
    ("u8", "(a + b) * 300"),
    ("u8", "(a + b) & 300"),
    ("u8", "(a + b) | 256"),
    ("u8", "300 ^ (a + b)"),
    ("u8", "((a + b) & 256) >> 8"),
    // Literal bölmesi kesin değerle katlanır (const-eval.md §4).
    ("u3", "1 / 10"),
    ("u3", "20 / 10"),
    ("u3", "7 / 10"),
    ("u8", "(a + b) / (257 ^ 256)"),
    // Sonekli literalin ve `const`'ın kendi genişliği var.
    ("u16", "a - (1u8 & 3) / 200"),
    ("u16", "a - (K * 2) / 600"),
    ("u16", "a - (a + b + ~1 / 600)"),
    ("u16", "a - (b + ~1 / 600)"),
    // Değeri bilinen `-` sarmaz, hedefin genişliğindedir.
    ("u16", "K - (64 | 63) / 600"),
    ("u16", "(K - (64 | 63) / 600) + a"),
    // Kesme sonucu değiştirmiyor: 1 / 600 = 1 / 88 = 0.
    ("u16", "a - (1 & 3) / 600"),
    ("u16", "(1 & 3) / 600 - (a + b)"),
    ("u16", "a - (K & 3) / 200"),
    // Genişliğe bağlı olmayan işlem hedefin genişliğindedir.
    ("u16", "a + ~1 / 600"),
    ("u16", "(a + b + ~1 / 600) + (K & a)"),
    ("i16", "t * -(x + ~1 / 600)"),
    ("u16", "(a + ~1 / 600) + K"),
    ("u16", "(a + ~1 / 600) + (a + b)"),
    ("i16", "x - ~1 / 300"),
    // Bir yanı adlı sabit olan işlem hedefin genişliğindedir.
    ("u16", "K & ((a + b) + 600 / (1 | 2))"),
    ("u16", "((a + b) + 600 / (1 | 2)) ^ K"),
    // Yazılı hedefin kökündeki Trit çarpımı hedefin genişliğindedir
    // (ADR-0145 Karar 8).
    ("i16", "t * (x + 300 / (~1 & 7))"),
    ("i16", "(x + 300 / (~1 & 7)) * t"),
    // Dar hedefte de doğal genişliğinden (9 bit) dar değildir.
    ("i8", "t * (x + 200 / (4 ^ 1))"),
    ("i8", "z - (t * (x - 200 / (4 ^ 1)))"),
    // Kesilen bölenle de değer aynı: 1 / 2 = 1 / 10 = 0.
    ("u3", "(1 & 3) / 10"),
    ("u8", "(K + 1) / 511"),
    // Bölümün kendisi doğal genişliğinde (u9).
    ("bool", "(a + b) / 256 != 0"),
    ("bool", "1 == (a + b) / 256"),
    ("u8", "trunc((a + b) / 256)"),
    ("u4", "popcount((a + b) / 256)"),
    ("u8", "match (a + b) / 256 { 0 => 1, _ => 2 }"),
];

#[test]
fn a_form_whose_value_is_right_is_accepted() {
    let mut wrong = Vec::new();
    for (ty, expr) in KEPT {
        let found = errors(&design(&format!("    out y : {ty}\n    y = {expr}")));
        if !found.is_empty() {
            wrong.push(format!("{ty} = {expr}: {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Geniş yan sabit değilse karşılaştırma onun genişliğindedir (u9): 256
/// sığar, tek hata iki yanın genişlik farkıdır.
#[test]
fn a_division_on_the_wide_side_of_a_comparison_holds_the_literal() {
    for expr in ["(a + b) / 256 == c", "c == (a + b) / 256"] {
        let found = errors(&design(&format!("    out y : bool\n    y = {expr}")));
        let codes: Vec<_> = found.iter().map(|f| f.0.as_str()).collect();
        assert_eq!(codes, ["E2031"], "{expr}: {found:?}");
    }
}

/// Tipsiz `let` doğal genişliğindedir (u9); `let` adının işleneni
/// daraltılınca bölme dar hedefin genişliğinde yapılır.
#[test]
fn an_untyped_let_divides_at_its_natural_width() {
    let kept = design("    out y : u8\n    let v = (a + b) / 256\n    y = v");
    assert_eq!(errors(&kept), []);
    for body in [
        "    out y : u8\n    let v = a + b\n    y = v / 256",
        "    out y : u8\n    let v = ((a + b) / 256) & c\n    y = v",
        "    out y : u8\n    comb {\n        let v = a + b\n        y = v / 256\n    }",
        "    out y : u8\n    comb {\n        y = c\n        if (((a + b) / 256) & c) == 1 {\n            y = a\n        }\n    }",
    ] {
        let found = errors(&design(body));
        assert_eq!(found.len(), 1, "{body}: {found:?}");
        assert_eq!((found[0].0.as_str(), found[0].1.as_str()), ("E2010", "256"));
    }
}

/// Fonksiyonun dönüş değeri dönüş tipinin genişliğinde hesaplanır.
#[test]
fn a_function_body_divides_at_the_return_width() {
    let src = "fn f(p : u8, q : u8) -> u8 {\n    (p + q) / 256\n}\n\
        module M {\n    in  a : u8\n    in  b : u8\n    out y : u8\n    y = f(a, b)\n}\n";
    let found = errors(src);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].0.as_str(), found[0].1.as_str()), ("E2010", "256"));
}

/// Döngü değişkeni yinelemenin değeridir: i = 255 sığar, 256 sığmaz.
#[test]
fn a_loop_variable_divisor_is_checked_in_each_iteration() {
    let body = |end: u32| {
        design(&format!(
            "    out ys : [u8; {end}]\n    comb {{\n        for i in 1..{end} {{\n            ys[i] = (a + b) / i\n        }}\n        ys[0] = 0\n    }}"
        ))
    };
    assert_eq!(errors(&body(256)), []);
    let found = errors(&body(257));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].0.as_str(), found[0].1.as_str()), ("E2010", "i"));
}

/// Doğal genişliğe de sığmayan literal tek tanı alır (önceki gibi).
#[test]
fn a_literal_wider_than_the_natural_width_is_reported_once() {
    let found = errors(&design("    out y : u8\n    y = (a + b) / 600"));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].0.as_str(), found[0].1.as_str()), ("E2010", "600"));
}

/// Yardımdaki yazım, yazıldığı gibi, hatasız derlenir ve literali tutar.
#[test]
fn the_help_text_shows_a_form_that_compiles() {
    for (ty, expr, form) in [
        ("u8", "(a + b) / 256", "((a as u16 + b as u16) / 256) as u8"),
        ("u8", "a * b % 1000", "((a as u16 + b as u16) % 1000) as u8"),
        ("u8", "300 / (a + b)", "(300 / (a as u16 + b as u16)) as u8"),
        (
            "u8",
            "(a + b) / (256 | 1)",
            "((a as u16 + b as u16) / 257) as u8",
        ),
    ] {
        let found = errors(&design(&format!("    out y : {ty}\n    y = {expr}")));
        assert_eq!(found.len(), 1, "{expr}: {found:?}");
        assert!(found[0].3.contains(&format!("'{form}'")), "{}", found[0].3);
        let fixed = errors(&design(&format!("    out y : {ty}\n    y = {form}")));
        assert_eq!(fixed, [], "{form}");
    }
    let found = errors(&design("    out y : i8\n    y = (x + z) / -200"));
    let form = "((a as i16 + b as i16) / -200) as i8";
    assert!(found[0].3.contains(&format!("'{form}'")), "{}", found[0].3);
    let found = errors(&design("    out y : u3\n    y = ~1 / 10"));
    assert!(found[0].3.contains("'let v : u8 = …'"), "{}", found[0].3);
    let typed = design("    out y : u3\n    let v : u8 = ~1 / 10\n    y = v as u3");
    assert_eq!(errors(&typed), []);
}

/// Etiket, literalin kesilince aldığı değeri söyler.
#[test]
fn the_label_names_the_value_after_the_cut() {
    for (ty, expr, cut) in [
        ("u8", "(a + b) / 256", "0"),
        ("u8", "(a + b) / 300", "44"),
        ("u8", "(a + b) / 511", "255"),
        ("i8", "(x + z) / 200", "-56"),
        ("i8", "(x + z) / -200", "56"),
        ("i8", "(x + z) / 128", "-128"),
        // ~200 = -201; -201 & 511 = 311 = 256 + 55.
        ("i8", "(x + z) / (~200 & 511)", "55"),
    ] {
        let src = design(&format!("    out y : {ty}\n    y = {expr}"));
        let result = volt_hir::analyze(&parse(FileId(0), &src).ast);
        let d = result
            .diagnostics
            .iter()
            .find(|d| d.code.as_str() == "E2010")
            .unwrap_or_else(|| panic!("{expr}: E2010 yok"));
        let label = &d.primary_span().expect("birincil konum").label;
        assert_eq!(
            label.to_string(),
            format!("cut to 8 bits, this would be {cut}"),
            "{expr}"
        );
    }
}

/// 64 bitten geniş bölme de denetlenir; 127 bitten genişinde i128'in
/// tuttuğu her literal sığar.
#[test]
fn a_wide_division_holds_the_literals_that_fit_it() {
    let wide = |n: u32, literal: &str| {
        errors(&format!(
            "module M {{\n    in  a : u{n}\n    in  b : u{n}\n    out y : u{n}\n    y = (a + b) / {literal}\n}}\n"
        ))
    };
    let at_126 = "85070591730234615865843651857942052864";
    let found = wide(126, at_126);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        (found[0].0.as_str(), found[0].1.as_str()),
        ("E2010", at_126)
    );
    assert!(
        found[0].3.contains("the widest is 64 bits"),
        "{}",
        found[0].3
    );
    assert_eq!(wide(126, "85070591730234615865843651857942052863"), []);
    assert_eq!(wide(127, at_126), []);
    assert_eq!(wide(130, at_126), []);
}

/// Çok kollu literallerin bileşimi sınırlıdır: 17 x 17 farklı toplam
/// değerlendirilmez, 2 x 2 değerlendirilir.
#[test]
fn a_literal_with_too_many_values_is_not_evaluated() {
    let arms = |n: u32, step: u32| {
        let body: String = (0..n)
            .map(|i| format!("{i} => {}, ", 3 + i * step))
            .collect();
        format!("(match a {{ {body}_ => 256 }})")
    };
    let design = |n: u32| {
        design(&format!(
            "    out y : u8\n    y = (a + b) / ({} + {})",
            arms(n, 1),
            arms(n, 1000)
        ))
    };
    assert_eq!(errors(&design(1)).len(), 1);
    assert_eq!(errors(&design(16)), []);
    // Tek `match`: 256 değer değerlendirilir, 257 değerlendirilmez.
    let single = |n: u32| {
        let body: String = (0..n - 1).map(|i| format!("{i} => {i}, ")).collect();
        let src = format!(
            "module M {{\n    in  a : u8\n    in  k : u16\n    out y : u8\n    y = (a + a) / (match k {{ {body}_ => 256 }})\n}}\n"
        );
        volt_hir::analyze(&parse(FileId(0), &src).ast)
            .diagnostics
            .iter()
            .filter(|d| d.code.as_str() == "E2010")
            .count()
    };
    assert_eq!((single(256), single(257)), (1, 0));
}

/// 2^127 dolayındaki literal, işaretli bölmede de taşmadan tanı alır.
#[test]
fn a_literal_at_the_edge_of_i128_is_reported() {
    for literal in [
        "170141183460469231731687303715884105727",
        "170141183460469231731687303715884105728",
        "-170141183460469231731687303715884105727",
    ] {
        for expr in [
            format!("(x + z) / {literal}"),
            format!("{literal} / (x + z)"),
            format!("x + ~1 / {literal}"),
            format!("(a + b) / {literal}"),
        ] {
            let ty = if expr.contains('a') { "u8" } else { "i8" };
            let found = errors(&design(&format!("    out y : {ty}\n    y = {expr}")));
            assert!(found.iter().any(|f| f.0 == "E2010"), "{expr}: {found:?}");
        }
    }
}
