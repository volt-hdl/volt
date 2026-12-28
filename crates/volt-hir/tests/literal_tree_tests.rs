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
    // 128 i8'e sığmaz; bölmenin işlenenleri sığar.
    (
        "bool",
        "s == (-128 | 0) / (-1 | 0)",
        "(-128 | 0) / (-1 | 0)",
    ),
    // Üçüncü madde: ağacı taşıyan işlemin kesilen biti okunuyor.
    ("bool", "(a | (300 | 1)) == b", "300 | 1"),
    ("bool", "(a ^ (300 | 1)) == b", "300 | 1"),
    // `&`'nin düşürdüğü ağaç yanındaki kesilenle birlikte suçlanmaz.
    ("bool", "((a & (300 | 1)) | (400 | 1)) == b", "400 | 1"),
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
    // İşaretli çıkarma sarmaz: s + 301 en az 173, en çok 428'dir, i9'a
    // sığmaz. İşaretsizi kendi genişliğinde sarar (#117), ACCEPTED'da.
    ("i16", "(s - ~300) as i16", "~300"),
    // Çarpım `+ b`'den önce 9 bite kesilir (W2016): 601 orada yoktur.
    ("u16", "((a + b) * (600 | 1)) + b", "600 | 1"),
    // `~` işleneninin 10 bitinde kalır, 16 biti okunur: a - 301 orada
    // sarmamış olmalı, a = 0'da sarar.
    ("u16", "(~((a - (300 | 1)) + 500)) as u16", "300 | 1"),
    // İşlem 16 bitte yapılsa da `~` a'nın 8 bitinde tanımlıdır; 256 oraya
    // sığmaz ve üstündeki bitler okunur (Karar 5'in son cümlesi).
    ("u16", "a | ~256", "~256"),
    ("u9", "a | ~256", "~256"),
    ("u32", "a | ~256", "~256"),
    ("u16", "~256 | a", "~256"),
    ("u16", "a ^ ~256", "~256"),
    ("u16", "(a + b) | ~600", "~600"),
    ("u16", "(a | ~300) + w", "~300"),
    ("u16", "a | (~300 | 1)", "~300 | 1"),
    (
        "u16",
        "a | ~(if c { 300 } else { 1 })",
        "~(if c { 300 } else { 1 })",
    ),
    ("u16", "(a - ~300) as u16", "~300"),
    // İşaretli `~x` her genişlikte -1 - x'tir; 8 bitte yazılıp üstü okunan ya
    // da i8 ile karşılaştırılan yine kesilir.
    ("i16", "(s | ~200) as i16", "~200"),
    ("bool", "s == ~200", "~200"),
    ("i8", "(s | ~200) >> 1", "~200"),
    ("bool", "(s | ~200) == s", "~200"),
    // Ağacın kendisi sığsa da (45, 5) `~300`'ün kesilen bitleri sonucundadır;
    // suçlanan `~`'dir.
    ("u16", "a | -(~300)", "~300"),
    ("u16", "a | (~300 + 50)", "~300"),
    ("u16", "a | (~300 + 50 + (~400 & 1))", "~300"),
    ("u16", "a | if c { -(~300) } else { 1 }", "~300"),
    ("u9", "(a + -(~300)) as u9", "~300"),
    // Sığmayan başka bir düğüm (300) değil, `~`; iki ucundan biri sığmasa da.
    ("u16", "a | ((1 | 2) * 100 + ~300)", "~300"),
    (
        "u16",
        "a | (~(if c { 300 } else { 100 }) + 50)",
        "~(if c { 300 } else { 100 })",
    ),
    (
        "u16",
        "a | (~(if c { 0 - 1 } else { 1 }) - 50)",
        "~(if c { 0 - 1 } else { 1 })",
    ),
    // `~255` a'nın 8 bitinde 0'dır; bölen 0 olsa da 300 kesilmiş yazılmaz.
    ("u8", "a & (300 / ~255)", "300"),
    // 255 - 300 = -45; -15'in alt 8 biti 241, 16 bitte sararsa 70.
    ("u16", "a & (~300 / 3)", "~300"),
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
    ("u16", "(a - (600 | 1)) as u16"),
    ("u16", "a + ~1"),
    ("u16", "(a + ~1) as u16"),
    ("u16", "a + ~300"),
    ("u16", "(a - ~200) as u16"),
    // İşaretli bağlam: -201 hedefin 16 bitinde (Karar 5'in son cümlesi).
    ("i16", "s | ~200"),
    ("i16", "s & ~200"),
    ("i16", "s ^ ~200"),
    ("i16", "s | ~128"),
    ("i16", "(s | ~200) + r"),
    ("i16", "s | -(~200)"),
    ("i16", "s | ~(if c { 200 } else { 1 })"),
    // Yandaki kolun yalın literali hedefin genişliğini `~200`'e taşımaz.
    ("i16", "s | (if c { ~200 } else { 1 })"),
    ("i16", "s & (match k { 0 => ~200, _ => 1 })"),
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
    // `~`'nin 8 bitinin üstü okunmaz ya da ağacın içinde düşer.
    ("u16", "a & ~300"),
    ("u16", "a | (~300 & 255)"),
    ("u16", "a | ~300 * 0"),
    ("u8", "a | -(~300)"),
    // İşlem de 8 bitte: `-(~300)` 45'tir, üstünde bit yok.
    ("bool", "a == -(~300)"),
    ("u8", "a / -(~300)"),
    ("u16", "(a | -(~300)) as u16"),
    // Sıfıra bölmenin `~`'sizi bu kuralın konusu değildir.
    ("u8", "a & (300 / (1 & 2))"),
    ("u16", "a + -(~300)"),
    ("u16", "a | ((~300 & 255) + 100)"),
    ("u8", "a | ~300"),
    ("u16", "a | ~1"),
    ("u16", "a | ~255"),
    ("u9", "(a + b) | ~300"),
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
    // Ağacın içindeki bölme kesindir (Karar 3): 601 / 2 = 300, 9 bite sığar.
    ("u16", "(if c { a } else { 1 }) - ((600 | 1) / 2)"),
    // `~`'nin yalnız kendi 10 biti okunur.
    ("u10", "(~((a - (300 | 1)) + 500)) as u10"),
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
    // Bölen 401 - s, 274..529'dur: alt ucu i10'a (-512..511) sığar, üst ucu
    // sığmaz. Kesilen bölen i10'un her değeri olabilir, bölüm -200..200'dür
    // ve 402 ile toplamı 511'i aşar.
    let body = "    let v = (402 | 0) + 200 / ((400 | 1) - s)\n    y = 0";
    let at = |text: &str| ("E2010".to_string(), text.to_string());
    let found = errors(&module("u8", body));
    assert_eq!(found, [at("402 | 0"), at("400 | 1")]);
}

/// 1024 değerli ağaç u16'ya sığar (en çok 1023 + 65535 - 70000 + 4465 =
/// 1023), içindeki `~70000` sığmaz; `~`'si olmayanı kabul edilir.
#[test]
fn a_cut_inversion_in_a_tree_of_many_values_is_refused() {
    let digits: Vec<String> = [1, 4, 16, 64, 256]
        .iter()
        .map(|d| {
            format!(
                "(match k {{ 0 => 0, 1 => {d}, 2 => {}, _ => {} }})",
                2 * d,
                3 * d
            )
        })
        .collect();
    let many = digits.join(" + ");
    let refused = format!("w | ({many} + (~70000 + 4465))");
    assert_eq!(e2010("u32", &refused), ["~70000"]);
    let accepted = format!("w | (({many}) | 0)");
    assert_eq!(e2010("u32", &accepted), [""; 0]);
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
        // Bölüm en çok 255: 255 + 256 = 511.
        ("let v = (a / b) + (T)", "256 | 0", "257 | 0"),
        // İşaretsiz fark 9 bitte sarar (#117), en çok 511: 511 + 512 = 1023.
        ("let v = (a - b) + (T)", "512 | 0", "513 | 0"),
        // Bölüm en çok 200: 200 + 311 = 511.
        ("let v = (200 / a) + (T)", "311 | 0", "312 | 0"),
        // a & 100 en çok 100, bölümü de: 100 + 411 = 511.
        ("let v = ((a & 100) / b) + (T)", "411 | 0", "412 | 0"),
        // Kalan en çok 9: 9 + 502 = 511.
        ("let v = (a % 10) + (T)", "502 | 0", "503 | 0"),
        // İki işaretli çarpım en az -64: -64 - 192 = -256.
        ("let v = t * (s / 2) - (T)", "192 | 0", "193 | 0"),
        // Farkın 9 biti var (#117); maskenin 10. biti onun üstünü okur.
        (
            "let v = ((a - (600 | 1)) & (T)) + (b + b)",
            "511 | 0",
            "512 | 0",
        ),
        // Literal kol genişlik vermez, çarpım 18 bittedir:
        // -256 * -511 = 130816, -256 * -512 = 131072 = 2^17.
        (
            "let v = (s + r) * if c { T } else { 2 }",
            "-(510 | 1)",
            "-(512 | 0)",
        ),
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
    // 128 bitlik `~`'nin aralığı i128'e sığmaz: bilinmiyor sayılır (Karar 7).
    let wide = |body: &str| {
        let src = format!(
            "module M {{\n    in  h : u64\n    in  x : u128\n    out y : u128\n{body}\n}}\n"
        );
        let parsed = parse(FileId(0), &src);
        assert!(parsed.diagnostics.is_empty(), "{src}");
        volt_hir::analyze(&parsed.ast)
            .diagnostics
            .into_iter()
            .filter(|d| d.code.as_str() == "E2010")
            .collect::<Vec<_>>()
    };
    let inverted = wide("    let v = ~(h * (h / 4)) + ((1 | 2) - 5)\n    y = x");
    assert_eq!(inverted.len(), 1, "{inverted:?}");
    // (1 | 2) - 5 = -2, 128 bitte 2^128 - 2.
    let divided = wide("    y = x / ((1 | 2) - 5)");
    let label = &divided[0].primary_span().expect("birincil konum").label;
    assert!(label.contains("2^128 - 2"), "{label}");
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

/// 256 değer tek tek sınanır ve sığmayanı gösterilir; 257 ve üstünde
/// aralığın ucu (Karar 7).
#[test]
fn a_tree_with_many_values_shows_the_end_of_its_range() {
    let messages = |ty: &str, expr: &str| -> Vec<String> {
        let parsed = parse(FileId(0), &module(ty, &format!("    y = {expr}")));
        volt_hir::analyze(&parsed.ast)
            .diagnostics
            .iter()
            .filter(|d| d.code.as_str() == "E2010")
            .map(|d| d.message.clone())
            .collect()
    };
    let shows = |ty: &str, expr: &str, text: &str| {
        let found = messages(ty, expr);
        assert!(found.len() == 1 && found[0].contains(text), "{found:?}");
    };
    // 0..255: hepsi u8'e sığar; bir fazlasının 256'sı sığmaz.
    let bytes = byte_tree();
    assert_eq!(messages("u8", &bytes), [""; 0]);
    shows("u8", &format!("{bytes} + 1"), "evaluates to 256,");
    // 0..511: 65024 + 511 = 65535.
    let many = wide_tree();
    assert_eq!(messages("u16", &format!("{many} + 65024")), [""; 0]);
    shows("u16", &format!("{many} + 65025"), "range up to 65536,");
    shows("u8", &format!("a / ({many})"), "literal 511 does not fit");
    // Alt uç: 0 - 1 = -1.
    shows("u16", &format!("{many} - 1"), "range up to -1,");
}

/// Gezilen bir bölgede olmayan ağaç (demetin elemanı) da bildirilir (Karar
/// 7); başka bir hata varken bildirilmez, uyarı onu susturmaz.
#[test]
fn a_tree_outside_every_region_is_still_reported() {
    let tuple = "    let v = (a | (300 | 1), b)\n";
    let at = |code: &str, text: &str| (code.to_string(), text.to_string());
    let alone = errors(&module("u8", &format!("{tuple}    y = a")));
    assert_eq!(alone, [at("E2010", "300 | 1")]);
    let warned = errors(&module("u8", &format!("{tuple}    y = (a + b) as u8")));
    assert_eq!(warned, [at("E2010", "300 | 1")]);
    let failed = errors(&module("u8", &format!("{tuple}    y = w")));
    assert_eq!(failed, [at("E2001", "w")]);
}

/// 0..255'in her değerini alan literal ağacı.
fn byte_tree() -> String {
    let digit = |n: u32| {
        let (one, two, three) = (4u32.pow(n), 2 * 4u32.pow(n), 3 * 4u32.pow(n));
        format!("(match k {{ 0 => 0, 1 => {one}, 2 => {two}, _ => {three} }})")
    };
    let digits: Vec<String> = (0..4).map(digit).collect();
    digits.join(" + ")
}

/// 0..511'in her değerini alan literal ağacı.
fn wide_tree() -> String {
    format!("({} + (if c {{ 256 }} else {{ 0 }}))", byte_tree())
}

/// Bir yanı literal olmayan işlem, öteki yanı 256'dan çok değerli bir ağaç
/// da olsa literal ağacı değildir (Karar 1): bölmenin kestiği işleneni
/// E2010 değil W2015 alır (#150). Yanların sırası sonucu değiştirmez.
#[test]
fn a_tree_with_many_values_beside_a_name_is_not_a_literal() {
    let codes = |expr: &str| -> Vec<String> {
        let src = module("u16", &format!("    y = {expr}"));
        let parsed = parse(FileId(0), &src);
        assert!(parsed.diagnostics.is_empty(), "{src}");
        volt_hir::analyze(&parsed.ast)
            .diagnostics
            .iter()
            .map(|d| d.code.as_str().to_string())
            .filter(|c| !c.starts_with("W1"))
            .collect()
    };
    let arms = |first: &str, second: &str| format!("(if c {{ {first} }} else {{ {second} }})");
    let mut wrong = Vec::new();
    for (left, right) in [
        ("w / (T + w)", "w / (w + T)"),
        ("w % (T + w)", "w % (w + T)"),
        ("w / (T * w)", "w / (w * T)"),
        ("w / ((T & 7) + w)", "w / (w + (T & 7))"),
        ("w / (-(T) + 2000 + w)", "w / (w + (-(T) + 2000))"),
        ("(T + w) / 3", "(w + T) / 3"),
        ("(T + w) % 3", "(w + T) % 3"),
        ("(T * w) / 3", "(w * T) / 3"),
        ("(T + w) % w", "(w + T) % w"),
        ("w / ((T + w) + w)", "w / (w + (w + T))"),
        ("w / (T + ~w)", "w / (~w + T)"),
        // Kaydırma da literal ağacı değildir, değeri sorulmaz.
        ("w / (T + (w >> 1))", "w / ((w >> 1) + T)"),
    ] {
        let (l, r) = (
            left.replace('T', &wide_tree()),
            right.replace('T', &wide_tree()),
        );
        let (l, r) = (codes(&l), codes(&r));
        if l != ["W2015"] || r != ["W2015"] {
            wrong.push(format!("{left}: {l:?}; {right}: {r:?}"));
        }
    }
    // Kollar: ağaç ilk ya da ikinci kolda.
    let many = wide_tree();
    for (first, second) in [(many.as_str(), "w + w"), ("w + w", many.as_str())] {
        let found = codes(&format!("w / {}", arms(first, second)));
        if found != ["W2015"] {
            wrong.push(format!("kol {}: {found:?}", first.len() < second.len()));
        }
    }
    // i128'de taşan ağacın kendi hatası (E2022) sıraya bağlı değildir.
    let over = format!("(({} | 1) * (4 | 0))", i128::MAX - 1);
    for expr in [format!("w / ({over} + w)"), format!("w / (w + {over})")] {
        let found = codes(&expr);
        if found != ["W2015", "E2022"] {
            wrong.push(format!("{expr}: {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Trit bağlamında sığmayan ağaç E2011'dir; Trit'in `~`'si E2003 kalır.
#[test]
fn a_tree_outside_the_trit_set_is_e2011() {
    let at = |text: &str| vec![("E2011".to_string(), text.to_string())];
    assert_eq!(errors(&module("Trit", "    y = 1 | 2")), at("1 | 2"));
    assert_eq!(errors(&module("Trit", "    y = t * (1 | 2)")), at("1 | 2"));
    // -2, i2'ye sığar ama Trit değildir.
    assert_eq!(
        errors(&module("Trit", "    y = (1 | 2) - 5")),
        at("(1 | 2) - 5")
    );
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
    // Const öğesinde `~` genişliksiz, kesin hesaplanır: kesilen biti yoktur.
    let compared = "const L : u8 = 5\nconst Q : bool = L == -(~300)\n\
                    module M {\n    out y : bool\n    y = Q\n}\n";
    assert_eq!(errors(compared), []);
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
    // `t + t` i3, toplam 4 bittedir: 9 orada -7'dir, -7 / 5 = -1; 9 / 5 = 1.
    let body = "    let v = (t + t) + 9 / (4 ^ 1)\n    y = 0";
    let found = errors(&module("u8", body));
    assert_eq!(found, [("E2010".to_string(), "9".to_string())]);
    // `-t` i2, toplam 3 bittedir: 5 de sığmaz (en çok 3).
    let body = "    let v = (-t) + 9 / (4 ^ 1)\n    y = 0";
    let at = |text: &str| ("E2010".to_string(), text.to_string());
    assert_eq!(errors(&module("u8", body)), [at("9"), at("4 ^ 1")]);
}

/// Genişlikleri ayrı iki işlenen, hedefe itilen işlemin kökünde kabul edilir
/// (ADR-0041); içeride E2001'dir. Üreticinin kaba genişliği bu yüzden
/// ortak aralığı olmayan işlemde hedefin genişliğini değiştirmez
/// (`.cargo/mutants.toml`, `rough_width`).
#[test]
fn operands_of_two_widths_meet_at_the_root_of_a_wider_target() {
    assert_eq!(errors(&module("u32", "    y = a + w")), []);
    for expr in [
        "w - (a + w)",
        "(a + w) - w",
        "(a + w) / b",
        "(a + w) as u32",
    ] {
        let found = errors(&module("u32", &format!("    y = {expr}")));
        assert!(
            found.len() == 1 && found[0].0 == "E2001",
            "{expr}: {found:?}"
        );
    }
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
    // İletideki aralık, işlemin yapıldığı genişliğin değerleridir.
    for (ty, expr, range) in [
        ("u8", "a / (300 ^ 1)", "(0..=255)"),
        ("i8", "s / (300 ^ 1)", "(-128..=127)"),
    ] {
        let parsed = parse(FileId(0), &module(ty, &format!("    y = {expr}")));
        let found = volt_hir::analyze(&parsed.ast).diagnostics;
        let shown = |d: &volt_diagnostics::Diagnostic| {
            d.code.as_str() == "E2010" && d.message.contains(range)
        };
        assert!(found.iter().any(shown), "{expr}: {found:?}");
    }
}
