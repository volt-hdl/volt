//! Türüne sığmayan `const` öğesi E2010 alır (#214, ADR-0167 Karar 1).
//!
//! 0.1.13'te (main 9df4e29b) `const A : u8 = 255`, `const B : u8 = A + 1`
//! kabul ediliyordu: tip denetimi değeri kesin hesaplıyor (256) ama
//! bildirilen tiple karşılaştırmıyordu; üretici değeri kullanıldığı yerin
//! genişliğinde yazıyordu (8 bitlik çıkışta ve reset değerinde 0, 16
//! bitlik çıkışta 256; `x[B]` sınır denetimini 256 ile geçip bit 0'ı
//! okuyordu). const-eval.md §4: sabit aritmetiği kesindir, sonuç bildirilen
//! tipe sığmalıdır, sığmazsa E2010; ara değerler kesin kalır (`(A + 1) /
//! 2` 128'dir, kabul).
//!
//! Beklenen değerler ve aralıklar elle hesaplandı (`uN`: 0..2^N − 1; `iN`:
//! −2^(N−1)..2^(N−1) − 1; `bits<N>`: 0..2^N − 1); metinler bakımcının
//! kararından (ADR-0167 Karar 1: ileti ve help) ve aynı konumdaki kardeş
//! tanıların kalıbından (literal aritmetiğinin E2010'u: etiket; generic
//! argümanın E2010'u: negatif değer ve işaretli tip) elle yazıldı,
//! derleyicinin çıktısından kopyalanmadı. Dil süreç başına `--lang` ile
//! seçilir.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

fn temp_dir() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("volt-cfit-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    dir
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
    reason: String,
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
                reason: d["notes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|n| n["kind"] == "reason")
                    .map(|n| n["text"].as_str().unwrap_or_default().to_string())
                    .collect::<Vec<_>>()
                    .join("|"),
                help: d["help"].as_str().unwrap_or_default().to_string(),
            }
        })
        .collect();
    (out.status.code(), diags)
}

const MODULE: &str = "\nmodule Top {\n    in  x : u8\n    out y : u8\n    y = x\n}\n";

/// Sığmayan değerin sahibi: `const`'un kendisi, bir dizi elemanı ya da
/// bir struct alanı (iletideki ad: `B`, `T[1]`, `Q.a`).
#[derive(Clone, Copy)]
enum Owner {
    Const,
    Element,
    Field,
}

/// Help'in genişletilmesini söylediği bildirim: `const`'un kendisi ya da
/// struct'ın alanı (`declare B ...`, `declare P.a ...`).
#[derive(Clone, Copy)]
enum Decl {
    Const,
    Field,
}

/// Bir sığmama biçimi: kaynak, beklenen satır ve parçalar.
struct Case {
    src: &'static str,
    line: u64,
    /// Etiketin altındaki ifade.
    under: &'static str,
    /// İletideki ad.
    what: &'static str,
    owner: Owner,
    /// Help'teki bildirim.
    decl: &'static str,
    decl_kind: Decl,
    ty: &'static str,
    value: &'static str,
    /// Tipin aralığı, elle: (en az, en çok, işaretli mi).
    min: &'static str,
    max: &'static str,
    signed: bool,
    /// Değer alt sınırın altında mı (değilse üst sınırın üstünde).
    below: bool,
}

fn expected(lang: &str, c: &Case) -> Shown {
    let Case {
        line,
        under,
        what,
        owner,
        decl,
        decl_kind,
        ty,
        value,
        min,
        max,
        signed,
        below,
        ..
    } = *c;
    if lang == "en" {
        let bound = if below {
            format!("minimum {min}")
        } else {
            format!("maximum {max}")
        };
        let help = match (below, signed) {
            (true, false) => {
                format!("use a value from 0 to {max}, or declare {decl} with a signed type")
            }
            _ => format!("use a value from {min} to {max}, or declare {decl} with a wider type"),
        };
        Shown {
            code: "E2010".to_string(),
            line,
            message: format!("the value {value} of '{what}' does not fit in {ty} ({bound})"),
            label: format!("evaluates to {value} at compile time"),
            under: under.to_string(),
            reason: "a constant is computed exactly at compile time, not wrapped to its type; the \
                     hardware would cut a value that does not fit to the width of each place \
                     that uses it"
                .to_string(),
            help,
        }
    } else {
        let bound = if below {
            format!("en az {min}")
        } else {
            format!("en çok {max}")
        };
        let of = match owner {
            Owner::Const => "sabitinin",
            Owner::Element => "elemanının",
            Owner::Field => "alanının",
        };
        let decl_word = match decl_kind {
            Decl::Const => "sabitini",
            Decl::Field => "alanını",
        };
        let help = match (below, signed) {
            (true, false) => format!(
                "0 ile {max} arasında bir değer kullanın ya da {decl} {decl_word} işaretli bir \
                 tiple bildirin"
            ),
            _ => format!(
                "{min} ile {max} arasında bir değer kullanın ya da {decl} {decl_word} daha geniş \
                 bir tiple bildirin"
            ),
        };
        Shown {
            code: "E2010".to_string(),
            line,
            message: format!("'{what}' {of} {value} değeri {ty} tipine sığmıyor ({bound})"),
            label: format!("derleme zamanında {value}"),
            under: under.to_string(),
            reason: "sabit derleme zamanında tam değerle hesaplanır, tipine sarılmaz; sığmayan \
                     değeri donanım, sabitin kullanıldığı her yerin genişliğine keserdi"
                .to_string(),
            help,
        }
    }
}

/// Bir `uN`/`iN` sabiti biçimi (sahibi ve bildirimi sabitin kendisi).
#[allow(clippy::too_many_arguments)]
const fn scalar(
    src: &'static str,
    line: u64,
    under: &'static str,
    what: &'static str,
    ty: &'static str,
    value: &'static str,
    (min, max, signed): (&'static str, &'static str, bool),
    below: bool,
) -> Case {
    Case {
        src,
        line,
        under,
        what,
        owner: Owner::Const,
        decl: what,
        decl_kind: Decl::Const,
        ty,
        value,
        min,
        max,
        signed,
        below,
    }
}

const U8: (&str, &str, bool) = ("0", "255", false);
const I8: (&str, &str, bool) = ("-128", "127", true);

/// Görevdeki biçimler: u8, i8 üst ve alt taşma, işaretsizde negatif, u64
/// 2^64, u4 16, çarpma, `<<`'den sonra sığmayan, `/ -1`, `uint<W>`,
/// `sint<W>`, tip takma adı, `bits<N>`; dizi elemanı ve struct alanı
/// aşağıda.
const SCALARS: [Case; 13] = [
    // 255 + 1 = 256 > 255.
    scalar(
        "const A : u8 = 255\nconst B : u8 = A + 1\n",
        2,
        "A + 1",
        "B",
        "u8",
        "256",
        U8,
        false,
    ),
    // 127 + 1 = 128 > 127.
    scalar(
        "const P : i8 = 127\nconst S : i8 = P + 1\n",
        2,
        "P + 1",
        "S",
        "i8",
        "128",
        I8,
        false,
    ),
    // -128 - 1 = -129 < -128.
    scalar(
        "const M : i8 = -128\nconst N : i8 = M - 1\n",
        2,
        "M - 1",
        "N",
        "i8",
        "-129",
        I8,
        true,
    ),
    // 0 - 1 = -1 < 0: işaretsiz tipte negatif değer, help işaretli tip der.
    scalar(
        "const Z : u8 = 0\nconst C : u8 = Z - 1\n",
        2,
        "Z - 1",
        "C",
        "u8",
        "-1",
        U8,
        true,
    ),
    // 2^64 - 1 + 1 = 2^64 = 18446744073709551616 > 2^64 - 1.
    scalar(
        "const H : u64 = 0xFFFF_FFFF_FFFF_FFFF\nconst H1 : u64 = H + 1\n",
        2,
        "H + 1",
        "H1",
        "u64",
        "18446744073709551616",
        ("0", "18446744073709551615", false),
        false,
    ),
    // 15 + 1 = 16 > 15.
    scalar(
        "const X15 : u4 = 15\nconst N4 : u4 = X15 + 1\n",
        2,
        "X15 + 1",
        "N4",
        "u4",
        "16",
        ("0", "15", false),
        false,
    ),
    // 16 * 16 = 256 > 255.
    scalar(
        "const X : u8 = 16\nconst MUL : u8 = X * X\n",
        2,
        "X * X",
        "MUL",
        "u8",
        "256",
        U8,
        false,
    ),
    // 0x81 << 1 = 258 > 255 (const-eval.md §4: kesin; değer biti 128
    // bitte kaybolmaz, E2022 değil).
    scalar(
        "const X : u8 = 0x81\nconst Y : u8 = X << 1\n",
        2,
        "X << 1",
        "Y",
        "u8",
        "258",
        U8,
        false,
    ),
    // -128 / -1 = 128 > 127.
    scalar(
        "const M8 : i8 = -128\nconst D : i8 = M8 / -1\n",
        2,
        "M8 / -1",
        "D",
        "i8",
        "128",
        I8,
        false,
    ),
    // uint<12>: 4095 + 1 = 4096 > 2^12 - 1; tip u12 diye gösterilir.
    scalar(
        "const W : uint<12> = 4095\nconst U : uint<12> = W + 1\n",
        2,
        "W + 1",
        "U",
        "u12",
        "4096",
        ("0", "4095", false),
        false,
    ),
    // sint<12>: -2048 - 1 = -2049 < -2^11.
    scalar(
        "const W : sint<12> = -2048\nconst V : sint<12> = W - 1\n",
        2,
        "W - 1",
        "V",
        "i12",
        "-2049",
        ("-2048", "2047", true),
        true,
    ),
    // Takma ad açılır: W = u8.
    scalar(
        "type W = u8\nconst A : W = 255\nconst B : W = A + 1\n",
        3,
        "A + 1",
        "B",
        "u8",
        "256",
        U8,
        false,
    ),
    // bits<4>: 15 << 1 = 30 > 2^4 - 1 (Y'nin değeri `as bits<4>` ile 15).
    scalar(
        "const X : u4 = 15\nconst Y : bits<4> = X as bits<4>\nconst KB : bits<4> = Y << 1\n",
        3,
        "Y << 1",
        "KB",
        "bits<4>",
        "30",
        ("0", "15", false),
        false,
    ),
];

/// Dizi elemanı ve struct alanı: değer kendi tipine sığmalı.
const AGGREGATES: [Case; 4] = [
    // [1, 256, 3]: T[1] u8'e sığmaz; T'nin tipi genişletilir.
    Case {
        src: "const A : u8 = 255\nconst T : [u8; 3] = [1, A + 1, 3]\n",
        line: 2,
        under: "A + 1",
        what: "T[1]",
        owner: Owner::Element,
        decl: "T",
        decl_kind: Decl::Const,
        ty: "u8",
        value: "256",
        min: "0",
        max: "255",
        signed: false,
        below: false,
    },
    // [256; 2]: her eleman 256; ilki söylenir.
    Case {
        src: "const A : u8 = 255\nconst T : [u8; 2] = [A + 1; 2]\n",
        line: 2,
        under: "A + 1",
        what: "T[0]",
        owner: Owner::Element,
        decl: "T",
        decl_kind: Decl::Const,
        ty: "u8",
        value: "256",
        min: "0",
        max: "255",
        signed: false,
        below: false,
    },
    // Q.a = 256: alanın tipi struct'ın bildiriminde (P.a).
    Case {
        src: "struct P {\n    a : u8,\n    b : u8,\n}\nconst A : u8 = 255\nconst Q : P = P { a: A + 1, b: 0 }\n",
        line: 6,
        under: "A + 1",
        what: "Q.a",
        owner: Owner::Field,
        decl: "P.a",
        decl_kind: Decl::Field,
        ty: "u8",
        value: "256",
        min: "0",
        max: "255",
        signed: false,
        below: false,
    },
    // Struct alanı olan dizinin elemanı: R.v'nin tipi genişletilir.
    Case {
        src: "struct R {\n    v : [i8; 2],\n}\nconst M : i8 = -128\nconst RR : R = R { v: [0, M - 1] }\n",
        line: 5,
        under: "M - 1",
        what: "RR.v[1]",
        owner: Owner::Element,
        decl: "R.v",
        decl_kind: Decl::Field,
        ty: "i8",
        value: "-129",
        min: "-128",
        max: "127",
        signed: true,
        below: true,
    },
];

#[test]
fn a_computed_const_that_does_not_fit_its_type_gets_e2010() {
    for lang in ["en", "tr"] {
        for c in SCALARS.iter().chain(AGGREGATES.iter()) {
            let src = format!("{}{MODULE}", c.src);
            let (exit, diags) = check(lang, &src);
            assert_eq!(diags, [expected(lang, c)], "{lang}:\n{src}");
            assert_eq!(exit, Some(1), "{src}");
        }
    }
}

/// Ara değerler kesindir, yalnız sonuç denetlenir (const-eval.md §4;
/// ADR-0167 Karar 1): her biçimin sonucu tipine sığar.
const FITS: [&str; 12] = [
    // (255 + 1) / 2 = 128: ara değer 256, sonuç u8'e sığar.
    "const A : u8 = 255\nconst C : u8 = (A + 1) / 2\n",
    // Üst sınırın kendisi: 255.
    "const A : u8 = 254\nconst B : u8 = A + 1\n",
    // (127 + 1) - 1 = 127, i8'in üst sınırı.
    "const P : i8 = 127\nconst S : i8 = (P + 1) - 1\n",
    // (-128 - 1) + 1 = -128, i8'in alt sınırı.
    "const M : i8 = -128\nconst N : i8 = (M - 1) + 1\n",
    // (2^64 - 1 + 1) / 2 = 2^63.
    "const H : u64 = 0xFFFF_FFFF_FFFF_FFFF\nconst H2 : u64 = (H + 1) / 2\n",
    // (15 + 1) / 2 = 8.
    "const X15 : u4 = 15\nconst N4 : u4 = (X15 + 1) / 2\n",
    // 16 * 16 / 2 = 128.
    "const X : u8 = 16\nconst MUL : u8 = X * X / 2\n",
    // -128 / -1 = 128, i16'ya sığar.
    "const M8 : i16 = -128\nconst D : i16 = M8 / -1\n",
    // Dizi elemanları: 128 ve 255.
    "const A : u8 = 255\nconst T : [u8; 2] = [(A + 1) / 2, A]\n",
    // Struct alanı: 128.
    "struct P {\n    a : u8,\n    b : u8,\n}\nconst A : u8 = 255\nconst Q : P = P { a: (A + 1) / 2, b: A }\n",
    // bits<4>: 15 >> 1 = 7.
    "const X : u4 = 15\nconst Y : bits<4> = X as bits<4>\nconst KB : bits<4> = Y >> 1\n",
    // i128 ve u128: her i128 i128'e, her negatif olmayan i128 u128'e sığar
    // (5 - 6 = -1; 5 * 5 - 25 = 0).
    "const H : i128 = 5\nconst S : i128 = H - 6\nconst G : u128 = 5\nconst U : u128 = G * G - 25\n",
];

#[test]
fn a_computed_const_whose_result_fits_is_accepted() {
    for src in FITS {
        let src = format!("{src}{MODULE}");
        let (exit, diags) = check("en", &src);
        assert_eq!(diags, [], "{src}");
        assert_eq!(exit, Some(0), "{src}");
    }
}

/// Literal aritmetiği E2010'u zaten verir (#144): aynı konuma ikinci tanı
/// çıkmaz. Kaynak: tanının iletisi literal ifadesinin iletisidir.
#[test]
fn literal_arithmetic_keeps_its_own_e2010_alone() {
    let src = format!("const B : u8 = 255 + 1\n{MODULE}");
    let (_, diags) = check("en", &src);
    let got: Vec<(&str, u64, &str)> = diags
        .iter()
        .map(|d| (d.code.as_str(), d.line, d.message.as_str()))
        .collect();
    assert_eq!(
        got,
        [(
            "E2010",
            1,
            "literal expression evaluates to 256, which does not fit in type u8 (0..=255)"
        )],
        "{src}"
    );
}

/// Değerin başka bir hatası olan konum ikinci tanı almaz: çıplak literal
/// (E2010), dar tipe atanan geniş sabit (E2001), işaret farkı (E2002).
#[test]
fn a_value_that_already_has_an_error_gets_no_second_diagnostic() {
    for (consts, code) in [
        ("const B : u8 = 300\n", "E2010"),
        ("const W : u16 = 300\nconst B : u8 = W\n", "E2001"),
        ("const N : i8 = -1\nconst B : u8 = N\n", "E2002"),
    ] {
        let src = format!("{consts}{MODULE}");
        let (_, diags) = check("en", &src);
        let codes: Vec<&str> = diags.iter().map(|d| d.code.as_str()).collect();
        assert_eq!(codes, [code], "{src}");
        assert!(
            !diags.iter().any(|d| d.message.starts_with("the value ")),
            "{src}: {diags:#?}"
        );
    }
}

/// Dizinin bir elemanı literal olarak sığmaz (E2010, literalin tanısı),
/// öteki hesaplanmış olarak: her biri kendi tanısını alır, biri iki kez
/// değil.
#[test]
fn each_element_gets_its_own_diagnostic_once() {
    let src = format!("const A : u8 = 255\nconst T : [u8; 2] = [300, A + 1]\n{MODULE}");
    let (_, diags) = check("en", &src);
    let got: Vec<(&str, &str)> = diags
        .iter()
        .map(|d| (d.code.as_str(), d.under.as_str()))
        .collect();
    assert_eq!(got, [("E2010", "300"), ("E2010", "A + 1")], "{diags:#?}");
    assert_eq!(
        diags[1].message,
        "the value 256 of 'T[1]' does not fit in u8 (maximum 255)"
    );
}

/// Sığmayan sabiti kullanan tasarım da reddedilir: Known bugs'taki biçim
/// (8 bitlik çıkış, `if`, `const bool`). E2010 sabitin bildiriminde,
/// kullanımlarda ikinci tanı yok.
#[test]
fn the_known_bugs_form_is_rejected_at_the_declaration() {
    let src = "const A : u8 = 255\nconst B : u8 = A + 1\nconst BIG : bool = B > 255\n\
               module M {\n    in  a : u8\n    out y : bool\n    out q : u8\n    out r : u8\n    \
               out k : bool\n    y = a == B\n    q = if B > 255 { 1 } else { 2 }\n    r = B\n    \
               k = BIG\n}\n";
    let (exit, diags) = check("en", src);
    let got: Vec<(&str, u64)> = diags.iter().map(|d| (d.code.as_str(), d.line)).collect();
    assert_eq!(got, [("E2010", 2)], "{diags:#?}");
    assert_eq!(exit, Some(1));
}

// ═══ tests/ui/fail ═════════════════════════════════════════════════════

#[test]
fn ui_fail_reports_one_diagnostic_on_each_marked_line() {
    // Her `//~^ ERROR <ileti>` satırının üstündeki satırda o iletiyle tam bir
    // tanı; başka tanı yok. Kodların kümesi dosyanın `//~ <kod>` satırları.
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/ui/fail/399_const_does_not_fit_its_type.volt");
    let src = std::fs::read_to_string(&file).expect("okunmalı");
    let mut want: Vec<(u64, String)> = src
        .lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let text = l.trim_start().strip_prefix("//~^ ERROR ")?;
            Some((i as u64, text.trim().to_string()))
        })
        .collect();
    assert_eq!(want.len(), 13, "on üç biçim");
    let header: std::collections::BTreeSet<&str> = src
        .lines()
        .map_while(|l| l.strip_prefix("//~ "))
        .map(str::trim)
        .collect();
    let (exit, diags) = check("en", &src);
    let mut found: Vec<(u64, String)> = diags.iter().map(|d| (d.line, d.message.clone())).collect();
    want.sort();
    found.sort();
    assert_eq!(found, want, "{diags:#?}");
    let codes: std::collections::BTreeSet<&str> = diags.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, header);
    assert_eq!(exit, Some(1));
}

// ═══ E2010 alan const'un değeri sonraki denetimlere verilmez ═══════════
//
// Bakımcı kuralı (tek hataya tek tanı): E2010 alan bir const değeri
// bilinmeyen bir sabit gibi davranır; onun değerini okuyan denetim atlanır,
// kullanıcı hatayı bildirimde görür. `const D : u8 = K - 4` (K : u8 = 3)
// -1'dir; 0.1.13'ün dalında `x[D]` ayrıca E2006 "index -1" alıyordu.

/// İki bitlik bir modül gövdesiyle tasarım: `x : bits<8>`, `w : u8`.
fn design(consts: &str, outs: &str, body: &str) -> String {
    format!("{consts}module Top {{\n    in  x : bits<8>\n    in  w : u8\n{outs}{body}}}\n",)
}

/// Tanıların kodu ve birincil etiketin altındaki metin, sırasıyla.
fn codes_under(src: &str) -> Vec<(String, String)> {
    let (_, diags) = check("en", src);
    diags
        .into_iter()
        .filter(|d| d.code != "W1001")
        .map(|d| (d.code, d.under))
        .collect()
}

const K_D: &str = "const K : u8 = 3\nconst D : u8 = K - 4\n";
const K_W: &str = "const K4 : u4 = 3\nconst W : u4 = K4 + 14\n";

#[test]
fn a_const_with_e2010_gives_its_value_to_no_later_check() {
    let bool_out = "    out y : bool\n";
    let u8_out = "    out y : u8\n";
    let cases: Vec<(&str, String)> = vec![
        // İndeks (0.1.13'ün dalında E2006 "index -1").
        ("x[D]", design(K_D, bool_out, "    y = x[D]\n")),
        // Kaydırma miktarı (#601'in E2024'ü bu yoldan).
        ("w >> D", design(K_D, u8_out, "    y = w >> D\n")),
        // u4'e sığmayan 17 (dalda W2013 "shift amount 17").
        ("w << W", design(K_W, u8_out, "    y = w << W\n")),
        // Dilim (dalda E2006 "range out of bounds").
        (
            "x[W + 3:W]",
            design(K_W, "    out y : bits<4>\n", "    y = x[W + 3:W]\n"),
        ),
        // Değeri D'ye bağlı sabit, D'yi iki kez anar (dalda E2006 "index
        // 8").
        (
            "E = D + D + 10",
            design(
                &format!("{K_D}const E : u8 = D + D + 10\n"),
                bool_out,
                "    y = x[E]\n",
            ),
        ),
        // Dizi elemanı (dalda E2006 "index -1").
        (
            "T[0]",
            design(
                "const K : u8 = 3\nconst T : [u8; 2] = [K - 4, 1]\n",
                bool_out,
                "    y = x[T[0]]\n",
            ),
        ),
        // Struct alanı (dalda E2006 "index -1").
        (
            "Q.a",
            design(
                "struct P {\n    a : u8,\n}\nconst K : u8 = 3\nconst Q : P = P { a: K - 4 }\n",
                bool_out,
                "    y = x[Q.a]\n",
            ),
        ),
        // Tip konumu (dalda E2025 "invalid width: -1", E2010'dan önce).
        (
            "bits<D>",
            design(K_D, "    out y : bits<D>\n", "    y = 0\n"),
        ),
        // Dizi boyutu (dalda E2026 "array size out of bounds: -1").
        (
            "[u8; D]",
            design(K_D, "    out y : [u8; D]\n", "    y = [0; 1]\n"),
        ),
        // Başka bir sabitteki kaydırma (dalda E2024 "invalid shift amount").
        (
            "S = 1 << D",
            design(
                &format!("{K_D}const S : u8 = 1 << D\n"),
                u8_out,
                "    y = S\n",
            ),
        ),
        // D'yi ondan önce bildirilen sabit okur (dalda ikinci E2010, E'de).
        (
            "E = D önce",
            design(
                "const K : u8 = 3\nconst E : u8 = D\nconst D : u8 = K - 4\n",
                u8_out,
                "    y = E\n",
            ),
        ),
        // Sınırlarından biri W'yi okuyan dilim (dalda E2006 "range out of
        // bounds").
        (
            "x[W:0]",
            design(K_W, "    out y : bits<4>\n", "    y = x[W:0]\n"),
        ),
        // Parça seçiminin genişliği ve başı (dalda E2006 "part-select width
        // 17", "index 20").
        (
            "x[0 +: W]",
            design(K_W, "    out y : bits<4>\n", "    y = x[0 +: W]\n"),
        ),
        (
            "x[W +: 4]",
            design(K_W, "    out y : bits<4>\n", "    y = x[W +: 4]\n"),
        ),
        // `match` deseni (dalda E2010 "constant 'D' = -1 does not fit").
        (
            "match D",
            design(
                K_D,
                bool_out,
                "    y = match w {\n        D => true,\n        _ => false,\n    }\n",
            ),
        ),
        // Başka bir sabitte sıfıra bölme (dalda E2023).
        (
            "Z = 10 / (D + 1)",
            design(
                &format!("{K_D}const Z : u8 = 10 / (D + 1)\n"),
                u8_out,
                "    y = Z\n",
            ),
        ),
    ];
    let mut wrong = Vec::new();
    for (name, src) in &cases {
        let got = codes_under(src);
        let under = if src.contains("const W") {
            "K4 + 14"
        } else {
            "K - 4"
        };
        if got != [("E2010".to_string(), under.to_string())] {
            wrong.push(format!("{name}: {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Literal aritmetiğinin E2010'unu alan sabit de değerini vermez (dalda
/// `x[L]` ayrıca E2006 "index 256" alıyordu).
#[test]
fn a_literal_e2010_const_gives_its_value_to_no_later_check() {
    let src = design(
        "const L : u8 = 255 + 1\n",
        "    out y : bool\n",
        "    y = x[L]\n",
    );
    assert_eq!(
        codes_under(&src),
        [("E2010".to_string(), "255 + 1".to_string())]
    );
}

/// Kural yalnız E2010 alan sabitin değerini tutar: sığan sabit
/// denetimlere değerini verir (E2006 kalır), değerden bağımsız bir tip
/// hatası (E2001) da kalır.
#[test]
fn a_const_that_fits_and_a_type_error_keep_their_diagnostics() {
    let src = design(
        &format!("{K_D}const G : u8 = K + 5\n"),
        "    out y : bool\n",
        "    y = x[G]\n",
    );
    assert_eq!(
        codes_under(&src),
        [
            ("E2010".to_string(), "K - 4".to_string()),
            ("E2006".to_string(), "x[G]".to_string()),
        ]
    );
    let src = design(
        &format!("{K_D}const E4 : u4 = D\n"),
        "    out y : u8\n",
        "    y = w\n",
    );
    let codes: Vec<String> = codes_under(&src).into_iter().map(|(c, _)| c).collect();
    assert_eq!(codes, ["E2010", "E2001"], "{src}");
    // Değere dayanmayan tanı kalır: dizi sabiti genişlik olamaz (E2021),
    // değeri tutulsa da.
    let src = design(
        "const K : u8 = 3\nconst T : [u8; 2] = [K - 4, 1]\n",
        "    out y : bits<T>\n",
        "    y = 0\n",
    );
    assert_eq!(
        codes_under(&src),
        [
            ("E2021".to_string(), "T".to_string()),
            ("E2010".to_string(), "K - 4".to_string()),
        ]
    );
    // D'den bağımsız bir sabitin sıfıra bölmesi (K - 3 = 0) kalır.
    let src = design(
        &format!("{K_D}const Z : u8 = 10 / (K - 3)\n"),
        "    out y : u8\n",
        "    y = Z\n",
    );
    assert_eq!(
        codes_under(&src),
        [
            ("E2023".to_string(), "10 / (K - 3)".to_string()),
            ("E2010".to_string(), "K - 4".to_string()),
        ]
    );
}

/// 128 bit ve daha geniş işaretsiz tipte help'in üst sınırı: 128 bitte
/// kesin sayı, 128'den genişte `2^N - 1`.
#[test]
fn the_help_writes_the_upper_bound_of_a_wide_unsigned_type() {
    for (ty, max) in [
        ("u128", "340282366920938463463374607431768211455"),
        ("u200", "2^200 - 1"),
    ] {
        let src = format!("const K : u8 = 1\nconst C : {ty} = K - 2\n{MODULE}");
        let (exit, diags) = check("en", &src);
        let got: Vec<(&str, &str, &str)> = diags
            .iter()
            .map(|d| (d.code.as_str(), d.message.as_str(), d.help.as_str()))
            .collect();
        let message = format!("the value -1 of 'C' does not fit in {ty} (minimum 0)");
        let help = format!("use a value from 0 to {max}, or declare C with a signed type");
        assert_eq!(got, [("E2010", message.as_str(), help.as_str())], "{src}");
        assert_eq!(exit, Some(1));
    }
}
