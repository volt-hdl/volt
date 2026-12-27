//! Literal ağacı (#793, ADR-0197): değeri bağlama sığmayan ve kesilen
//! bitleri sonuçta görülen ağaç, yazıldığı yerde E2010 alır. Beklenen
//! konumlar ADR-0197'nin kararlarından elle yazıldı, derleyicinin
//! çıktısından değil.

use volt_syntax::{parse, FileId};

/// Hataların `(kod, kaynak metni)` listesi.
fn errors(src: &str) -> Vec<(String, String)> {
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
            )
        })
        .collect()
}

fn module(ty: &str, body: &str) -> String {
    format!(
        "const K : u8 = 5\nfn same(p : u8) -> u8 {{\n    p\n}}\n\
         module Pass {{\n    in  x : u8\n    out z : u8\n    z = x\n}}\n\
         module M {{\n    in  clk : clock\n    in  rst : reset\n    in  a : u8\n    in  b : u8\n    \
         in  w : u16\n    in  s : i8\n    in  r : i8\n    in  t : Trit\n    in  c : bool\n    \
         in  k : u2\n    out y : {ty}\n{body}\n}}\n"
    )
}

/// `y : ty = expr`'in E2010 konumları; başka hata olmamalı.
fn e2010(ty: &str, expr: &str) -> Vec<String> {
    let found = errors(&module(ty, &format!("    y = {expr}")));
    assert!(
        found.iter().all(|(code, _)| code == "E2010"),
        "{ty} = {expr}: {found:?}"
    );
    found.into_iter().map(|(_, text)| text).collect()
}

/// `(hedef, ifade, E2010'un konumu)`.
const REFUSED: &[(&str, &str, &str)] = &[
    // Karar 5, birinci madde: ağaç değerin kendisi.
    ("u8", "300 | 1", "300 | 1"),
    ("u8", "256 ^ 1", "256 ^ 1"),
    ("u8", "300 & 511", "300 & 511"),
    ("u8", "(1 & 3) + 300", "(1 & 3) + 300"),
    ("u8", "-(1 | 2)", "-(1 | 2)"),
    ("i8", "200 | 1", "200 | 1"),
    ("i8", "-(200 | 1)", "-(200 | 1)"),
    ("u8", "if c { 300 | 1 } else { a }", "300 | 1"),
    ("u8", "match k { 0 => a, 1 => 300 | 1, _ => 2 }", "300 | 1"),
    ("u8", "same(300 | 1)", "300 | 1"),
    // Karar 4: `~` bağlamın genişliğinde.
    ("u8", "~300", "~300"),
    ("i8", "~200", "~200"),
    ("i8", "~128", "~128"),
    ("u8", "~(300 | 1)", "~(300 | 1)"),
    ("u8", "~256", "~256"),
    // `~`'li ağaç değeriyle okunur (Sonuçlar).
    ("u8", "~0 + 1", "~0 + 1"),
    ("u8", "-(~1)", "-(~1)"),
    ("u8", "~(1 - 2)", "~(1 - 2)"),
    ("u9", "~0 + 1", "~0 + 1"),
    // İkinci madde: karşılaştırmanın yanı.
    ("bool", "a == (300 | 1)", "300 | 1"),
    ("bool", "(300 | 1) > a", "300 | 1"),
    ("bool", "a + b == (600 | 1)", "600 | 1"),
    ("bool", "s < ~200", "~200"),
    ("bool", "a * b == (1 | 2) - 5", "(1 | 2) - 5"),
    ("bool", "a == if c { 300 | 1 } else { 1 }", "300 | 1"),
    // Üçüncü madde: ağacı taşıyan işlemin kesilen biti okunuyor.
    ("bool", "(a | (300 | 1)) == b", "300 | 1"),
    ("bool", "(a ^ (300 | 1)) == b", "300 | 1"),
    ("bool", "(a + (300 | 1)) < b + b", "300 | 1"),
    ("bool", "(600 | 1) - a < b + b", "600 | 1"),
    // Miktar kesilince de 8'den büyük olsa bile (Sonuçlar): kesme denk
    // gelmeyle doğrulanmaz, `b >> (a | 301)` gibi.
    ("u8", "b >> (a | (300 | 1))", "300 | 1"),
    ("u8", "b >> (a | 301)", "301"),
    ("bool", "(a | (300 | 1)) + b < b + b", "300 | 1"),
    ("u16", "~(a + (300 | 1))", "300 | 1"),
    ("u16", "~(a | (300 | 1))", "300 | 1"),
    ("bool", "(s & (200 | 1)) == r", "200 | 1"),
    ("u8", "(a + (300 | 1)) / 3", "300 | 1"),
    ("u8", "(a | (300 | 1)) % 3", "300 | 1"),
    ("u8", "200 / (a | (300 | 1))", "300 | 1"),
    ("u8", "(a | (300 | 1)) >> 1", "300 | 1"),
    ("u8", "~(a | (300 | 1)) >> 1", "300 | 1"),
    ("u8", "((a + (300 | 1)) + b) / 3", "300 | 1"),
    ("u8", "(a + (300 | 1)) >> k", "300 | 1"),
    // 9 bitlik toplam bir bit kayınca 8 biti kalır: u8 hedefe sığar, u9'a
    // sığmaz (`(a + b) >> 1` gibi değil: 301 u8 değildir).
    ("u9", "(a + (300 | 1)) >> 1", "300 | 1"),
    ("u16", "(a + (300 | 1)) >> 1", "300 | 1"),
    // `~` ağacı `as`'ın ve geniş hedefin okuduğu yerde kesilir: `a | ~1`
    // gibi 8 bitte yazılır, -45 orada yoktur (Karar 7).
    ("u16", "(a | ~300) as u16", "~300"),
    ("u16", "(a + ~300) as u16", "~300"),
    ("u16", "(a + ~(~300)) as u16", "~(~300)"),
    ("u9", "a + if c { ~300 } else { b }", "~300"),
    ("u16", "a | if c { ~300 } else { b }", "~300"),
];

/// Karar 6 ve kesilmeyen biçimler: `(hedef, ifade)`.
const ACCEPTED: &[(&str, &str)] = &[
    ("u8", "a & (300 | 1)"),
    ("u8", "a & ~300"),
    ("u8", "a + (300 | 1)"),
    ("u8", "a - (300 | 1)"),
    ("u8", "a * (300 | 1)"),
    ("u8", "a | (300 | 1)"),
    ("u8", "(300 | 1) * 0"),
    ("u8", "(300 | 1) - 300"),
    ("u8", "300 & 255"),
    ("u8", "300 ^ 256"),
    ("u8", "~300 & 255"),
    ("u8", "~1 & 511"),
    ("u8", "~0"),
    ("u8", "~255"),
    ("u8", "301 / 2"),
    ("i8", "~1"),
    ("i8", "~127"),
    ("i8", "~(-128)"),
    ("i8", "-(128 | 0)"),
    // İşlem hedefin genişliğinde yapılır, hiçbir bit kesilmez.
    ("u16", "a | (300 | 1)"),
    ("u16", "a | ((600 | 1) % 256)"),
    ("u16", "a + ~1"),
    ("u16", "(a + ~1) as u16"),
    ("u16", "a + ~300"),
    // a + 45, 9 bite sığar.
    ("u16", "(a - ~300) as u16"),
    ("u16", "a + (300 | 1)"),
    ("u16", "(a + (300 | 1)) / 3"),
    ("u16", "(a | (300 | 1)) as u16"),
    ("u4", "(a | (300 | 1)) as u4"),
    ("u8", "((a + (300 | 1)) as u16)[7:0] as u8"),
    // Seçim ve `trunc` tabanın genişliğinin üstünü okuyamaz.
    ("u4", "(a | (300 | 1))[3:0] as u4"),
    ("bool", "(a + (300 | 1))[k]"),
    ("u8", "trunc(a + (300 | 1))"),
    ("bool", "a + b == (300 | 1)"),
    // 46..301: 9 bitlik farkın kesilen biti yoktur (Karar 5).
    ("bool", "(300 | 1) - a < b + b"),
    ("u16", "((300 | 1) - a) >> 1"),
    // `&` ağacın üst bitlerini düşürür: öteki yan u8'dir.
    ("bool", "(a & (300 | 1)) == b"),
    ("u8", "(a & (300 | 1)) / 3"),
    ("u8", "(a & (300 | 1)) >> 1"),
    ("u16", "(a & ~300) + b"),
    // `as u8` alt 8 biti okur: kesilen bit kaydırmaya ulaşmaz.
    ("u8", "(s & (200 | 1)) as u8 >> 1"),
    // 9 bitlik toplamın 1..8. bitleri.
    ("u8", "(a + (300 | 1)) >> 1"),
    ("u8", "(a + (300 | 1)) << 1"),
    // Kaydırma miktarı bir tipe uyarlanmaz: değeriyle yazılır (W2013).
    ("u8", "a >> (300 | 1)"),
    // Tanım: `const` adı ve sonekli literal ağacın dışındadır (Karar 1).
    ("u8", "a + (K | 1)"),
    ("u8", "a + (3u8 | 1)"),
];

#[test]
fn a_literal_tree_whose_cut_bits_are_read_is_refused_where_it_is_written() {
    let mut wrong = Vec::new();
    for &(ty, expr, at) in REFUSED {
        let found = e2010(ty, expr);
        let expected = if at.is_empty() {
            !found.is_empty()
        } else {
            found == [at]
        };
        if !expected {
            wrong.push(format!("{ty} = {expr}: {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_literal_tree_whose_cut_bits_reach_nothing_is_accepted() {
    let mut wrong = Vec::new();
    for &(ty, expr) in ACCEPTED {
        let found = e2010(ty, expr);
        if !found.is_empty() {
            wrong.push(format!("{ty} = {expr}: {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Değerin kendisi olan ağaç, hedefin yazıldığı her yerde (Karar 5).
#[test]
fn every_written_target_checks_the_tree() {
    for body in [
        "    let v : u8 = 300 | 1\n    y = v",
        "    reg q : u8 = 300 | 1\n    on clk { q <= q }\n    y = q",
        "    reg q : u8 = 0\n    on clk { q <= 300 | 1 }\n    y = q",
        "    comb { y = 300 | 1 }",
        "    comb {\n        let v : u8 = 300 | 1\n        y = v\n    }",
        "    let p = Pass { x: 300 | 1 }\n    y = p.z",
        "    let v : [u8; 2] = [300 | 1, 0]\n    y = v[0]",
        "    let v : [u8; 2] = [300 | 1; 2]\n    y = v[0]",
    ] {
        let expected = vec![("E2010".to_string(), "300 | 1".to_string())];
        assert_eq!(errors(&module("u8", body)), expected, "{body}");
    }
}

/// Bağlamı `check`'ten gelmeyen yerler (Karar 7): ağacı taşıyan işlemin
/// kesilen biti okunuyor sayılır.
#[test]
fn a_value_read_at_its_own_width_counts_as_read() {
    for body in [
        "    let v = a | (300 | 1)\n    y = v",
        "    let v = a + (300 | 1)\n    y = v[7:0] as u8",
        "    reg q = a | (300 | 1)\n    on clk { q <= a }\n    y = q",
        "    y = match a | (300 | 1) { 0 => 1, _ => 2 }",
        "    comb {\n        match a | (300 | 1) { 0 => { y = 1 } _ => { y = 2 } }\n    }",
        "    y = w[a | (300 | 1)] as u8",
        "    y = b >> (a | (300 | 1))",
        "    y = max(a | (300 | 1), b)",
    ] {
        let found = errors(&module("u8", body));
        assert!(
            found.contains(&("E2010".to_string(), "300 | 1".to_string())),
            "{body}: {found:?}"
        );
    }
}

/// Aralığı işlemin genişliğinin tam ucunda olan ifade kabul edilir, bir
/// fazlası reddedilir (Karar 5): `(bölge, sığan ağaç, sığmayan ağaç)`,
/// `T` ağacın yeri. `let v` kendi doğal genişliğinde, karşılaştırma
/// işlenenlerinin genişliğinde (8 bit) hesaplanır.
#[test]
fn the_range_of_each_operator_is_exact_at_its_edge() {
    let edges = [
        // a + 256 <= 511; a + 257 = 512.
        ("let v = a + (T)", "256 | 0", "257 | 0"),
        ("let v = (T) + a", "256 | 0", "257 | 0"),
        // 511 - 0 = 511.
        ("let v = (T) - a", "511 | 0", "512 | 0"),
        // İşaretsiz fark 0'ın altına iner: her ağaçta kesilir, en küçüğü
        // 256 - 255 = 1 olan ters yön kesilmez.
        ("let v = (T) - a", "256 | 0", "512 | 1"),
        // 255 * 257 = 65535.
        ("let v = a * (T)", "257 | 0", "258 | 0"),
        // 8 bitte `|` ve `^`'nin ucu 255.
        ("let v = (a | (T)) == b", "255 | 0", "256 | 0"),
        ("let v = (a ^ (T)) == b", "255 | 0", "256 | 0"),
        // Bölmenin işleneni 8 bitte.
        ("let v = (a | (T)) / 3 == b", "255 | 0", "256 | 0"),
        ("let v = (a | (T)) % 3 == b", "255 | 0", "256 | 0"),
        // `~` işlenenin 9 bitinde.
        ("let v = ~(a + (T))", "256 | 0", "257 | 0"),
        ("let v = (a + (T)) >> 1", "256 | 0", "257 | 0"),
        ("let v = (a + (T)) << 1", "256 | 0", "257 | 0"),
        ("let v = (if c { T } else { a }) == b", "255 | 0", "256 | 0"),
        // İşaretli: 127 + 128 = 255, 127 + 129 = 256.
        ("let v = s + (T)", "128 | 0", "129 | 0"),
        // Alt uç: -128 - 128 = -256.
        ("let v = s - (T)", "128 | 0", "129 | 0"),
        ("let v = (T) - s", "-(129 | 0)", "-(130 | 1)"),
        // -128 - 128 = -256 (`+`'nın alt ucu).
        ("let v = s + (T)", "-(128 | 0) - 0", "-(129 | 0)"),
        // -128 * 256 = -32768.
        ("let v = s * (T)", "256 | 0", "257 | 0"),
        // i8'in üst ucu 127.
        ("let v = (s | (T)) == r", "127 | 0", "128 | 0"),
        ("let v = (s ^ (T)) == r", "127 | 0", "128 | 0"),
        ("let v = (s & (T)) == r", "127 | 0", "-(129 | 0)"),
        ("let v = (s | (T)) / 3 == r", "127 | 0", "128 | 0"),
        ("let v = (s | (T)) % 3 == r", "127 | 0", "128 | 0"),
        ("let v = ~(s + (T))", "128 | 0", "129 | 0"),
        // -(s + 385) en az -512, i10'un alt ucu.
        ("let v = -(s + (T))", "385 | 0", "386 | 0"),
        // Trit çarpımı iki işareti de alır: -127..127.
        ("let v = t * (s & (T)) == r", "127 | 0", "200 | 1"),
    ];
    let mut wrong = Vec::new();
    for (form, held, cut) in edges {
        for (tree, refused) in [(held, false), (cut, true)] {
            let body = format!("    {}\n    y = 0", form.replace('T', tree));
            let found = errors(&module("u8", &body));
            let ok = if refused {
                !found.is_empty() && found.iter().all(|(code, _)| code == "E2010")
            } else {
                found.is_empty()
            };
            if !ok {
                wrong.push(format!("{body}: {found:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// `i128`'in ucundaki genişlikler: i127'nin üstü 2^126 - 1, u127'nin
/// 2^127 - 1. İkisinde de bir fazlası sessizce kabul edilmez.
#[test]
fn the_edge_is_exact_at_127_bits() {
    let at = |ty: &str, tree: String| {
        errors(&format!(
            "module M {{\n    in  a : {ty}\n    out e : bool\n    e = a == ({tree})\n}}\n"
        ))
        .len()
    };
    let p126 = 1u128 << 126;
    assert_eq!(at("i127", format!("{} | 1", p126 - 2)), 0);
    assert_eq!(at("i127", format!("{p126} | 0")), 1);
    assert_eq!(at("u126", format!("{} | 1", p126 - 2)), 0);
    assert_eq!(at("u126", format!("{p126} | 0")), 1);
    assert_eq!(at("u127", format!("{} | 1", 2 * p126 - 2)), 0);
    assert_eq!(at("u127", format!("{} + (1 | 0)", 2 * p126 - 1)), 1);
}

/// 256'dan çok değerli literal bölenin aralığına bakılır: en büyüğü
/// sığıyorsa kabul, sığmıyorsa E2010.
#[test]
fn a_divisor_with_many_values_is_checked_by_its_range() {
    let divide = |top: u32| {
        let arms: String = (0..300)
            .map(|i| format!("{i} => {}, ", i % 200 + 1))
            .collect();
        let more: String = (0..2).map(|i| format!("{i} => {}, ", i * 20)).collect();
        module(
            "u8",
            &format!(
                "    y = (a + b) / ((match w {{ {arms}_ => 200 }}) + (match k {{ {more}_ => {top} }}))"
            ),
        )
    };
    // 200 + 55 = 255 sığar, 200 + 56 = 256 sığmaz.
    assert_eq!(errors(&divide(55)), []);
    let found = errors(&divide(56));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E2010");
}

/// Trit bağlamında sığmayan ağaç E2011'dir; Trit'in `~`'si E2003 kalır.
#[test]
fn a_tree_outside_the_trit_set_is_e2011() {
    let at = |text: &str| vec![("E2011".to_string(), text.to_string())];
    assert_eq!(errors(&module("Trit", "    y = 1 | 2")), at("1 | 2"));
    assert_eq!(errors(&module("Trit", "    y = t * (1 | 2)")), at("1 | 2"));
    assert_eq!(errors(&module("Trit", "    y = -(1 | 1)")), []);
    assert_eq!(errors(&module("Trit", "    y = t * (1 | 0)")), []);
}

/// Blok içi döngü değişkeni ağacın yaprağıdır, her yinelemenin değeri ayrı
/// (Karar 1, 3): `i | 254` 0'da ve 1'de sığar, `i + 255 | 0` 1'de sığmaz.
#[test]
fn the_loop_variable_is_a_leaf_with_the_value_of_each_iteration() {
    let body = |value: &str| {
        module(
            "u8",
            &format!("    comb {{\n        y = 0\n        for i in 0..2 {{ y = {value} }}\n    }}"),
        )
    };
    assert_eq!(errors(&body("i | 254")), []);
    assert_eq!(errors(&body("a | (i | 300)")), []);
    for (value, at) in [
        ("i | 300", "i | 300"),
        ("(i | 0) + 255", "(i | 0) + 255"),
        ("if a == (i | 300) { 1 } else { 0 }", "i | 300"),
        ("(a | (i | 300)) >> 1", "i | 300"),
    ] {
        let found = errors(&body(value));
        // Sığmayan her yineleme kendi değeriyle bildirilir.
        assert!(!found.is_empty(), "{value}");
        for one in found {
            assert_eq!(one, ("E2010".to_string(), at.to_string()), "{value}");
        }
    }
}

/// Karar 3: `const` öğesinin değerlendirmesi değişmez (const-eval.md).
#[test]
fn a_const_item_keeps_its_own_evaluation() {
    let src = |value: &str| {
        format!("const Q : u8 = {value}\nmodule M {{\n    out y : u8\n    y = Q\n}}\n")
    };
    assert_eq!(errors(&src("~1 & 15")), []);
    for value in ["300 | 1", "~1", "~0"] {
        let found = errors(&src(value));
        assert_eq!(found.len(), 1, "{value}: {found:?}");
        assert_eq!(found[0].0, "E2010", "{value}");
    }
}

/// #794: Trit çarpımının yanındaki bölme, üreticinin yazdığı genişliktedir:
/// `t * (s + r)` 9 bitliktir (ADR-0145), 200 orada kesilmez. 300 kesilir.
#[test]
fn a_division_beside_a_trit_product_has_the_width_of_the_product() {
    for expr in [
        "(t * (s + r)) + 200 / (4 ^ 1)",
        "200 / (4 ^ 1) - t * (s + r)",
        "(t * (s + r)) & 200 % (4 ^ 1)",
        "(if c { t * (s + r) } else { s + r }) + 200 / (4 ^ 1)",
    ] {
        assert_eq!(e2010("i8", expr), [""; 0], "{expr}");
    }
    assert_eq!(e2010("i8", "(t * (s + r)) + 300 / (4 ^ 1)"), ["300"]);
    assert_eq!(e2010("i8", "(t * s) + 200 / (4 ^ 1)"), ["200"]);
    assert_eq!(e2010("i8", "(s + r) + 200 / (4 ^ 1)"), ["200"]);
}

/// Kesilen bölme işleneninin yardımı kullanıcının kendi işlecini ve
/// işlenenlerini gösterir (#793).
#[test]
fn the_help_of_a_cut_division_literal_shows_the_operation_that_was_written() {
    for (expr, form) in [
        ("a * b / 1000", "((a as u16 * b as u16) / 1000) as u8"),
        ("(a + b) / 256", "((a as u16 + b as u16) / 256) as u8"),
        ("(a - b) % 300", "((a as u16 - b as u16) % 300) as u8"),
        ("a / (300 ^ 1)", "(a as u16 / 301) as u8"),
        ("600 / (a * b)", "(600 / (a as u16 * b as u16)) as u8"),
    ] {
        let src = module("u8", &format!("    y = {expr}"));
        let parsed = parse(FileId(0), &src);
        let help: Vec<String> = volt_hir::analyze(&parsed.ast)
            .diagnostics
            .iter()
            .filter(|d| d.code.as_str() == "E2010")
            .map(|d| d.help.clone().unwrap_or_default())
            .collect();
        assert_eq!(help.len(), 1, "{expr}: {help:?}");
        assert!(help[0].contains(&format!("'{form}'")), "{expr}: {help:?}");
    }
}
