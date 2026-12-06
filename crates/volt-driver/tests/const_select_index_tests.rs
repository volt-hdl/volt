//! Sabitten seçimle yazılmış indeks ve parça seçimi başlangıcının sınır
//! denetimi (#500, ADR-0167 Karar 6).
//!
//! 0.1.13'te (main 9df4e29b) tip denetiminin sabit değerlendiricisi
//! sabitten bit, aralık ve parça seçimini (`K[2:0]`, `K[7:4] +: 2`) "sabit
//! değil" sayıyordu; indeksin değeri olmayınca sınır denetimi atlanıyordu.
//! `const K : u8 = 0xA5` ile `b[K[2:0]]` (`b : u4`, indeks 5) ve
//! `c[K[7:4] +: 2]` (`c : u8`, başlangıç 10) tanısız derleniyor, `volt
//! test`'te 0 okuyordu; aynı indeks literal olunca (`b[5]`) E2006'ydı.
//!
//! Karar 6: sabitten seçim indeks ve parça seçimi başlangıcının sınır
//! denetiminde değerlendirilir, değeri `(K >> alt) & (2^w - 1)`; sınır
//! dışı indeks literal biçimiyle aynı E2006'yı, aynı metinle alır. Başka
//! sabit konumunda (const öğesi, genişlik, enum değeri, aralık sınırı,
//! parça genişliği) değerlendirilmez: oradaki tanılar değişmez.
//!
//! Beklenen indeks değerleri K'nin bitlerinden elle hesaplandı (her
//! testin yanında); derleyicinin çıktısından kopyalanmadı. Sınır içi
//! biçimlerin donanımdaki değeri `tests/ui/pass/500_...` ile Verilator'da
//! sınanır (`ui_pass_500_reads_the_selected_bits_in_verilator`).

mod tools;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

fn temp_dir() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("volt-cselidx-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    dir
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Bir tanının okura görünen parçaları.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    code: String,
    line: u64,
    message: String,
    label: String,
    /// Birincil etiketin altındaki kaynak metni.
    under: String,
    help: String,
}

/// `volt --lang <lang> check --format json`: çıkış kodu ve tanılar.
fn check(lang: &str, src: &str) -> (Option<i32>, Vec<Shown>) {
    let dir = temp_dir();
    std::fs::write(dir.join("m.volt"), src).expect("yazılmalı");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .current_dir(&dir)
        .args(["--lang", lang, "check", "--format", "json", "m.volt"])
        .output()
        .expect("volt çalışmalı");
    let _ = std::fs::remove_dir_all(&dir);
    let env: Value = serde_json::from_slice(&out.stdout).expect("json");
    let diags = env["diagnostics"]
        .as_array()
        .expect("tanılar")
        .iter()
        .map(|d| {
            let span = d["spans"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|s| s["primary"] == true)
                .expect("birincil etiket");
            let byte = |k: &str| span[k]["byte"].as_u64().expect("bayt") as usize;
            Shown {
                code: d["code"].as_str().unwrap_or_default().to_string(),
                line: span["start"]["line"].as_u64().unwrap_or_default(),
                message: d["message"].as_str().unwrap_or_default().to_string(),
                label: span["label"].as_str().unwrap_or_default().to_string(),
                under: src[byte("start")..byte("end")].to_string(),
                help: d["help"].as_str().unwrap_or_default().to_string(),
            }
        })
        .collect();
    (out.status.code(), diags)
}

/// Tanıların kodları, sırayla.
fn codes(src: &str) -> Vec<String> {
    let (_, diags) = check("en", src);
    diags.into_iter().map(|d| d.code).collect()
}

const CONSTS: &str =
    "const K : u8 = 0xA5\nconst J : u8 = K\nconst S : i8 = -91\nconst ARR : [u8; 2] = [0xA5, 0x5A]\n";

/// K = 0xA5 = 1010_0101 (J = K, S : i8 aynı sekiz bit, ARR = [0xA5,
/// 0x5A]) ve `b : u4`, `c : u8`, `a : [u8; 4]` girişli, `y` çıkışı `ty`
/// olan modül; gövde `body`.
fn design(ty: &str, body: &str) -> String {
    format!(
        "{CONSTS}\nmodule M {{\n    in  b : u4\n    in  c : u8\n    in  a : [u8; 4]\n    out y : {ty}\n    {body}\n}}\n"
    )
}

/// `y = <expr>`: tek bir E2006, okura görünen her parçasıyla.
fn only_e2006(ty: &str, expr: &str) -> Shown {
    let src = design(ty, &format!("y = {expr}"));
    let (exit, mut diags) = check("en", &src);
    diags.retain(|d| d.code != "W1001");
    assert_eq!(exit, Some(1), "{src}\n{diags:#?}");
    assert_eq!(diags.len(), 1, "tek tanı beklenir: {src}\n{diags:#?}");
    let d = diags.remove(0);
    assert_eq!(d.code, "E2006", "{src}\n{d:#?}");
    d
}

// ═══ Known bugs'taki biçimler: literal indeksle aynı tanı ══════════════

#[test]
fn a_bit_index_from_a_range_select_of_a_constant_is_e2006_like_the_literal() {
    // K[2:0] = 101 = 5; b : u4 için geçerli aralık 0..3.
    let select = only_e2006("bool", "b[K[2:0]]");
    let literal = only_e2006("bool", "b[5]");
    assert_eq!(select.message, "index 5 out of bounds (width 4)");
    assert_eq!(select.help, "valid range: 0..3");
    assert_eq!(select.under, "b[K[2:0]]");
    assert_eq!(
        (&select.message, &select.label, &select.help, select.line),
        (
            &literal.message,
            &literal.label,
            &literal.help,
            literal.line
        )
    );
}

#[test]
fn a_part_select_start_from_a_constant_select_is_e2006_like_the_literal() {
    // K[7:4] = 1010 = 10: c[10 +: 2] bitler 10..11; sınır dışı uç 11,
    // c : u8 için geçerli aralık 0..7.
    let select = only_e2006("u2", "c[K[7:4] +: 2] as u2");
    let literal = only_e2006("u2", "c[10 +: 2] as u2");
    assert_eq!(select.message, "index 11 out of bounds (width 8)");
    assert_eq!(select.help, "valid range: 0..7");
    assert_eq!(select.under, "c[K[7:4] +: 2]");
    assert_eq!(
        (&select.message, &select.label, &select.help),
        (&literal.message, &literal.label, &literal.help)
    );
}

#[test]
fn the_turkish_text_gives_the_same_index_and_width() {
    let src = design("bool", "y = b[K[2:0]]");
    let (exit, diags) = check("tr", &src);
    let e: Vec<&Shown> = diags.iter().filter(|d| d.code == "E2006").collect();
    assert_eq!(exit, Some(1));
    assert_eq!(e.len(), 1, "{diags:#?}");
    assert_eq!(e[0].message, "indeks 5 sınır dışı (genişlik 4)");
    assert_eq!(e[0].help, "geçerli aralık: 0..3");
}

// ═══ Kapsam biçimleri ══════════════════════════════════════════════════

#[test]
fn every_form_of_a_constant_select_reports_its_value() {
    // (ifade, çıkış tipi, beklenen ileti). Değerler K = 1010_0101'den:
    let cases: &[(&str, &str, &str)] = &[
        // aşağı parça seçimi: c[10 -: 2] bitler 9..10, sınır dışı uç 10.
        (
            "c[K[7:4] -: 2] as u2",
            "u2",
            "index 10 out of bounds (width 8)",
        ),
        // iç içe: K[7:4] = 1010, [3:1] = 101 = 5.
        ("b[K[7:4][3:1]]", "bool", "index 5 out of bounds (width 4)"),
        // const adının zinciri: J = K, J[2:0] = 5.
        ("b[J[2:0]]", "bool", "index 5 out of bounds (width 4)"),
        // seçimin içinde sabit aritmetik: 5 + 1 = 6.
        (
            "b[(K[2:0] as u3) + 1]",
            "bool",
            "index 6 out of bounds (width 4)",
        ),
        // as'ın kesmesiyle (ADR-0167 Karar 2): K[7:3] = 10100 = 20, as u3
        // = 100 = 4; kesilmemiş 20 değil.
        (
            "b[K[7:3] as u5 as u3]",
            "bool",
            "index 4 out of bounds (width 4)",
        ),
        // dizi indeksi: a : [u8; 4], eleman 5.
        ("a[K[2:0]]", "u8", "index 5 out of bounds (width 4)"),
        // başlangıç sınır içi, uç dışı: c[5 +: 4] bitler 5..8.
        (
            "c[K[2:0] +: 4] as u4",
            "u4",
            "index 8 out of bounds (width 8)",
        ),
        // ~ işlenenin genişliğinde (Karar 3): K[6:4] = 010, ~ = 101 = 5.
        ("b[~K[6:4]]", "bool", "index 5 out of bounds (width 4)"),
        // parça seçimiyle seçim: K[0 +: 3] = K[2 -: 3] = K[2:0] = 5.
        ("b[K[0 +: 3]]", "bool", "index 5 out of bounds (width 4)"),
        ("b[K[2 -: 3]]", "bool", "index 5 out of bounds (width 4)"),
        // tek bit: K[1] = 0, if'in else kolu 5.
        (
            "b[if K[1] { 1 as u3 } else { 5 as u3 }]",
            "bool",
            "index 5 out of bounds (width 4)",
        ),
        // işaretli sabit: S = -91, bitleri 0xA5; S[2:0] = 5.
        ("b[S[2:0]]", "bool", "index 5 out of bounds (width 4)"),
        // tabanı sabitin as'ı (K as u8 = K, seçim 5) ve sabit dizinin
        // elemanı (ARR[0] = 0xA5).
        (
            "b[(K as u8)[2:0]]",
            "bool",
            "index 5 out of bounds (width 4)",
        ),
        ("b[ARR[0][2:0]]", "bool", "index 5 out of bounds (width 4)"),
        // seçimin seçimi başlangıçta: K[K[1:0] +: 3] = K[3:1] = 010 = 2;
        // c[2 +: 7] bitler 2..8.
        (
            "c[K[K[1:0] +: 3] +: 7] as u7",
            "u7",
            "index 8 out of bounds (width 8)",
        ),
    ];
    for (expr, ty, want) in cases {
        let src = design(ty, &format!("y = {expr}"));
        let (_, diags) = check("en", &src);
        let errors: Vec<&Shown> = diags.iter().filter(|d| d.code.starts_with('E')).collect();
        assert_eq!(errors.len(), 1, "{expr}: {diags:#?}");
        assert_eq!(
            (errors[0].code.as_str(), errors[0].message.as_str()),
            ("E2006", *want),
            "{expr}"
        );
    }
}

#[test]
fn an_assignment_target_gets_the_check_too() {
    // comb'da hedef indeksi ve parça seçimi başlangıcı: K[2:0] = 5 (w :
    // u4), K[7:4] = 10 (v : u8, bitler 10..11).
    let src = format!(
        "{CONSTS}\nmodule M {{\n    out w : u4\n    out v : u8\n    comb {{\n        w = 0\n        w[K[2:0]] = true\n        v = 0\n        v[K[7:4] +: 2] = 3 as bits<2>\n    }}\n}}\n"
    );
    let (exit, diags) = check("en", &src);
    let got: Vec<(&str, &str, &str)> = diags
        .iter()
        .map(|d| (d.code.as_str(), d.message.as_str(), d.under.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("E2006", "index 5 out of bounds (width 4)", "w[K[2:0]]"),
            (
                "E2006",
                "index 11 out of bounds (width 8)",
                "v[K[7:4] +: 2]"
            ),
        ]
    );
    assert_eq!(exit, Some(1));
}

#[test]
fn constant_selects_in_bounds_are_accepted() {
    // K[7:6] = 2, K[1:0] = 1 (c[1 +: 4] bitler 1..4), K[2:0] = 5 (c[5 -:
    // 2] bitler 4..5), K[7:4][1:0] = 2, (K[1:0] as u2) + 2 = 3, K[7:4] as
    // u2 = 2 (W2010), ~K[7:6] = 01 = 1, a[1]; K[6:5] = 01 = 1 (alt ucu sıfır
    // değil, üst ucu tabanın üstü değil); (K as u8)[7:6] = 2, ARR[1]
    // = 0101_1010 için [2:1] = 01 = 1.
    for (expr, ty) in [
        ("b[K[7:6]]", "bool"),
        ("b[K[6:5]]", "bool"),
        ("c[K[1:0] +: 4] as u4", "u4"),
        ("c[K[2:0] -: 2] as u2", "u2"),
        ("b[K[7:4][1:0]]", "bool"),
        ("b[J[1:0]]", "bool"),
        ("b[(K[1:0] as u2) + 2]", "bool"),
        ("b[~K[7:6]]", "bool"),
        ("b[S[1:0]]", "bool"),
        ("b[(K as u8)[7:6]]", "bool"),
        ("b[ARR[1][2:1]]", "bool"),
        ("b[K[0 +: 2]]", "bool"),
        ("a[K[1:0]]", "u8"),
        ("b[K[3:0] as u4 as u2]", "bool"),
    ] {
        let src = design(ty, &format!("y = {expr}"));
        let errors: Vec<String> = codes(&src)
            .into_iter()
            .filter(|c| c.starts_with('E'))
            .collect();
        assert!(errors.is_empty(), "{expr}: {errors:?}");
    }
}

// ═══ Değişmeyenler ═════════════════════════════════════════════════════

#[test]
fn a_select_that_is_itself_out_of_bounds_keeps_its_own_e2006_alone() {
    // K : u8; K[9] ve K[9:7] K'nin kendi sınırı dışında. Tanı seçimin
    // kendisinde, 0.1.13'teki gibi; dıştaki indeks ikinci bir E2006 almaz.
    for (expr, ty, want, under) in [
        ("b[K[9]]", "bool", "index 9 out of bounds (width 8)", "K[9]"),
        (
            "b[K[9:7]]",
            "bool",
            "range out of bounds (width 8)",
            "K[9:7]",
        ),
        (
            "c[K[9:8] +: 2] as u2",
            "u2",
            "range out of bounds (width 8)",
            "K[9:8]",
        ),
    ] {
        let src = design(ty, &format!("y = {expr}"));
        let (_, diags) = check("en", &src);
        let got: Vec<(&str, &str, &str)> = diags
            .iter()
            .filter(|d| d.code.starts_with('E'))
            .map(|d| (d.code.as_str(), d.message.as_str(), d.under.as_str()))
            .collect();
        assert_eq!(got, [("E2006", want, under)], "{expr}");
    }
}

#[test]
fn a_select_out_of_its_own_bounds_has_the_error_type() {
    // Seçimin değeri yalnız tipi hata olmayan seçimler için hesaplanır
    // (const_index). Bu test, bunun dayandığı varsayımı sınar: alt ucu
    // negatif, genişliği 1'den küçük ya da üst ucu tabanın dışında kalan
    // seçim E2006 alır ve tipi hatadır, yani select_bits'e negatif alt uç
    // ya da sıfır genişlik hiç gelmez (.cargo/mutants.toml, select_bits'in
    // A2 girdisi). Hata tipi gözlenebilir: `y : u8`'e atanınca ikinci bir
    // tanı (E2003) çıkmaz. Sınır içindeki seçim kendi tipini taşır ve E2003
    // alır: aradaki farkı gösteren karşı örnek.
    for (expr, want) in [
        ("K[0 -: 2]", "index -1 out of bounds (width 8)"),
        ("K[0 - 1]", "index -1 out of bounds (width 8)"),
        (
            "K[0 +: 0]",
            "part-select width 0 out of bounds (base width 8)",
        ),
        ("K[9]", "index 9 out of bounds (width 8)"),
    ] {
        let src = format!("{CONSTS}\nmodule M {{\n    out y : u8\n    y = {expr}\n}}\n");
        let (_, diags) = check("en", &src);
        let got: Vec<(&str, &str)> = diags
            .iter()
            .map(|d| (d.code.as_str(), d.message.as_str()))
            .collect();
        assert_eq!(got, [("E2006", want)], "{expr}");
    }
    for (expr, found) in [
        ("K[1:0]", "bits<2>"),
        ("K[0 +: 2]", "bits<2>"),
        ("K[0]", "bool"),
    ] {
        let src = format!("{CONSTS}\nmodule M {{\n    out y : u8\n    y = {expr}\n}}\n");
        let (_, diags) = check("en", &src);
        let got: Vec<(&str, String)> = diags
            .iter()
            .map(|d| (d.code.as_str(), d.message.clone()))
            .collect();
        assert_eq!(
            got,
            [(
                "E2003",
                format!("type mismatch: expected 'u8', found '{found}'")
            )],
            "{expr}"
        );
    }
}

#[test]
fn other_constant_positions_still_do_not_evaluate_a_select() {
    // Karar 6: seçim yalnız indeks ve parça seçimi başlangıcı denetiminde
    // değerlendirilir. Const öğesi, genişlik, enum değeri, aralık sınırı,
    // parça genişliği ve kaydırma miktarı 0.1.13'teki tanıyı alır.
    let cases: &[(&str, &[&str])] = &[
        (
            "const K : u8 = 0xA5\nconst L : u4 = K[3:0]\nmodule M { out y : u4\n  y = L }\n",
            &["E2021", "E2003"],
        ),
        (
            "const K : u8 = 0xA5\nconst I : u3 = K[2:0]\nmodule M { in b : u4\n  out x : bool\n  x = b[I] }\n",
            &["E2021", "E2003"],
        ),
        (
            "const K : u8 = 0xA5\nmodule M { in x : bits<K[3:0]>\n  out y : bool\n  y = x[0] }\n",
            &["E2021"],
        ),
        (
            "const K : u8 = 0xA5\nenum E : u8 { A = K[3:0], B = 9 }\nmodule M { in s : bool\n  out y : E\n  y = if s { E::A } else { E::B } }\n",
            &["E2021"],
        ),
        (
            "const K : u8 = 0xA5\nmodule M { in c : u8\n  out z : u3\n  z = c[K[2:0] : 0] as u3 }\n",
            &["E2008"],
        ),
        (
            "const K : u8 = 0xA5\nmodule M { in c : u8\n  out z : u2\n  z = c[0 +: K[1:0]] as u2 }\n",
            &["E2008"],
        ),
        (
            "const K : u8 = 0xA5\nmodule M { in c : u8\n  out z : u8\n  z = c >> K[3:0] }\n",
            &["E2003"],
        ),
    ];
    for (src, want) in cases {
        assert_eq!(codes(src), *want, "{src}");
    }
}

#[test]
fn the_ends_of_the_select_value_stop_without_overflow() {
    // Seçimin değerinin uçları: W : u128 = 5 ile W[127:0] 128 bitin hepsi
    // (değer 5), b[W] gibi E2006. W[200] (alt uç 127'nin üstünde) ve K[0 -:
    // 2] (alt uç -1) kendi sınırları dışında: yalnız kendi E2006'ları,
    // değerlendirme kaydırma taşmasına varmadan durur. (u128'in E0003'ü
    // sonraki aşamadandır; tip denetimi hata verince o aşama koşmaz, b[W]
    // 0.1.13'te de yalnız E2006 verir.)
    for (expr, want) in [
        ("b[W[127:0]]", "index 5 out of bounds (width 4)"),
        ("b[W]", "index 5 out of bounds (width 4)"),
        ("b[W[200]]", "index 200 out of bounds (width 128)"),
        ("b[K[0 -: 2]]", "index -1 out of bounds (width 8)"),
    ] {
        let src = format!(
            "const K : u8 = 0xA5\nconst W : u128 = 5\nmodule M {{\n    in  b : u4\n    out y : bool\n    y = {expr}\n}}\n"
        );
        let (_, diags) = check("en", &src);
        let got: Vec<(&str, &str)> = diags
            .iter()
            .map(|d| (d.code.as_str(), d.message.as_str()))
            .collect();
        assert_eq!(got, [("E2006", want)], "{expr}");
    }
}

#[test]
fn a_select_of_constant_arithmetic_is_not_evaluated() {
    // Sabit aritmetiği seçimin tabanı olmaz: sıfırın altına inen ara
    // değerde tip denetiminin kesin değeri (-1 >> 1 = -1, [8:7] = 3) ile
    // donanımın değeri ayrışır. Üretilen SV ifadeyi dokuz bitte hesaplar:
    // K - 0xA6 = 511, >> 1 = 255 = 0_1111_1111, [8:7] = 01 = 1; b : u2
    // için geçerli. Yanlış bir E2006 çıkmamalı (#490'ın açık sorusu,
    // ADR-0167 Karar 5); denetim 0.1.13'teki gibi atlanır.
    let src = format!(
        "{CONSTS}\nmodule M {{\n    in  b : u2\n    out y : bool\n    y = b[((K - 0xA6) >> 1)[8:7]]\n}}\n"
    );
    let errors: Vec<String> = codes(&src)
        .into_iter()
        .filter(|c| c.starts_with('E'))
        .collect();
    assert!(errors.is_empty(), "{errors:?}\n{src}");
}

/// `A = 255` ile `K : <ty> = A + 7` (262 = 1_0000_0110, K[2:0] = 6, K[7:4]
/// = 0) ve `J : <ty> = K`; seçimleri indeks ve parça seçimi başlangıcı
/// olan modül.
fn computed_k(ty: &str) -> String {
    format!(
        "const A : u8 = 255\nconst K : {ty} = A + 7\nconst J : {ty} = K\n\nmodule M {{\n    in  b : u4\n    in  c : u8\n    in  a : [u8; 4]\n    out y1 : bool\n    out y2 : u4\n    out y3 : u8\n    out y4 : bool\n    out y5 : u2\n    y1 = b[K[2:0]]\n    y2 = c[K[2:0] +: 4] as u4\n    y3 = a[K[2:0]]\n    y4 = b[J[2:0]]\n    y5 = c[K[7:4] -: 2] as u2\n}}\n"
    )
}

#[test]
fn a_select_of_a_const_that_does_not_fit_gets_only_its_e2010() {
    // E2010 alan bir sabitin değeri sonraki denetimlere verilmez (#214,
    // tek hataya tek tanı): ondan seçimle yazılmış indeks ve başlangıç
    // ikinci bir E2006 almaz. Karşı örnek: aynı sabit u16 olunca 262
    // tipine sığar ve aynı satırlar seçimin değeriyle E2006 alır (elle:
    // b[6] genişlik 4; c[6 +: 4] ucu 9, genişlik 8; a[6] uzunluk 4; J = K;
    // c[0 -: 2] alt ucu -1). Yani testin ilk yarısı denetimin değeri
    // almadığını gösterir, denetimin hiç çalışmadığını değil.
    let (_, diags) = check("en", &computed_k("u8"));
    let got: Vec<(&str, u64, &str)> = diags
        .iter()
        .filter(|d| d.code != "W1001")
        .map(|d| (d.code.as_str(), d.line, d.message.as_str()))
        .collect();
    assert_eq!(
        got,
        [(
            "E2010",
            2,
            "the value 262 of 'K' does not fit in u8 (maximum 255)"
        )],
        "{diags:#?}"
    );

    let (_, diags) = check("en", &computed_k("u16"));
    let got: Vec<(&str, u64, &str)> = diags
        .iter()
        .filter(|d| d.code != "W1001")
        .map(|d| (d.code.as_str(), d.line, d.message.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("E2006", 14, "index 6 out of bounds (width 4)"),
            ("E2006", 15, "index 9 out of bounds (width 8)"),
            ("E2006", 16, "index 6 out of bounds (width 4)"),
            ("E2006", 17, "index 6 out of bounds (width 4)"),
            ("E2006", 18, "index -1 out of bounds (width 8)"),
        ],
        "{diags:#?}"
    );
}

// ═══ tests/ui/fail/500 ve tests/ui/pass/500 ════════════════════════════

#[test]
fn ui_fail_500_reports_one_e2006_on_each_marked_line() {
    // Her `//~^ ERROR <ileti>` satırının üstündeki satırda o iletiyle bir
    // E2006; başka hata yok. Kodların kümesi dosyanın `//~ <kod>`
    // satırları (W2010: `as u3`'ün kesmesi).
    let file = root().join("tests/ui/fail/500_const_select_index_out_of_bounds.volt");
    let src = std::fs::read_to_string(&file).expect("okunmalı");
    let mut want: Vec<(u64, String)> = src
        .lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let text = l.trim_start().strip_prefix("//~^ ERROR ")?;
            Some((i as u64, text.trim().to_string()))
        })
        .collect();
    assert_eq!(want.len(), 18, "on sekiz biçim");
    let header: BTreeSet<&str> = src
        .lines()
        .map_while(|l| l.strip_prefix("//~ "))
        .map(str::trim)
        .collect();
    let (exit, diags) = check("en", &src);
    let mut found: Vec<(u64, String)> = diags
        .iter()
        .filter(|d| d.code.starts_with('E'))
        .map(|d| (d.line, d.message.clone()))
        .collect();
    want.sort();
    found.sort();
    assert_eq!(found, want, "{diags:#?}");
    let codes: BTreeSet<&str> = diags.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, header);
    assert_eq!(exit, Some(1));
}

#[test]
fn ui_pass_500_reads_the_selected_bits_in_verilator() {
    // Beklenen değerler dosyanın test bloklarında, K'nin bitlerinden elle.
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir();
    let name = "500_const_select_index_in_bounds.volt";
    std::fs::copy(root().join("tests/ui/pass").join(name), dir.join(name)).expect("kopya");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1")
        .current_dir(&dir)
        .args(["test", name, "--target-dir", "build"])
        .output()
        .expect("volt test");
    let text = format!(
        "{}\n--- stderr\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    // CI günlüğünde testin Verilator'da koştuğu görünsün.
    eprintln!("--- volt test (const_select_index_tests, ui/pass/500)\n{text}");
    assert!(out.status.success(), "{text}");
    assert!(text.contains("2 passed; 0 failed"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}
