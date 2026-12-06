//! Sabitteki kaydırmanın tanıları (#542) ve enum varyantı değerinde tipi
//! bilinmeyen `~`'nin E2021'i (ADR-0167 Karar 3).
//!
//! 0.1.13'te (main 068f7ded):
//! - `const C : u8 = 5 >> 200` E2024 alıyor, nedeni "the result exceeds the
//!   i128 range" diyordu; sonuç 0'dır. Sabit değerlendirme 128 bitlik
//!   tamsayıyla hesaplar ve 0..127 miktarını alır: kod E2024 kalır, metin
//!   bu nedeni ve sonucu söyler, help sonucu kaydırmanın yerine yazdırır
//!   (ADR-0125). Sıfır olmayan değerin `<<`'si 128 bite sığmaz: help 0..127
//!   miktarını gösterir.
//! - Bir `const`'ta işaretli tipli miktar (`1 << K`, `const K : i8 = -2`)
//!   E2003'ün yanında E2024 de alıyordu. ADR-0149 Karar 6'nın sırası:
//!   işaretli tipli miktar E2003 alır, ikinci tanı çıkmaz.
//! - Tipli bir değerin 128 ve üstü kaydırması (`A >> 200`, `A : u8`) E2024'ün
//!   yanında W2013 de alıyordu. Reddedilen bir miktara W2013 ayrıca çıkmaz
//!   (ADR-0149 Karar 2).
//! - `enum E : u16 { A = ~(K + 1), B = 9 }` E2021 "is not a compile-time
//!   constant" alıyordu; değer bir sabittir, ama `~`'nin genişliği işlenenin
//!   tipine bağlıdır ve enum düzeni değeri tip denetiminden önce hesaplar.
//!   Kod E2021 kalır; ileti nedeni söyler.
//!
//! Beklenen metinler issue'dan ve bakımcının kararından (karar belgesi
//! 6.1, #594'ün PR yorumu) elle yazıldı, derleyicinin çıktısından
//! kopyalanmadı. Dil süreç başına `--lang` ile seçilir.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

fn temp_dir() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("volt-cshift-{}-{n}", std::process::id()));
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

/// Tanıların kodları ve satırları, sırayla.
fn codes(src: &str) -> Vec<(String, u64)> {
    let (_, diags) = check("en", src);
    diags.into_iter().map(|d| (d.code, d.line)).collect()
}

const MODULE: &str = "\nmodule M {\n    in  x : u8\n    out y : u8\n    y = x\n}\n";

/// İlk satırı `const C : <ty> = <value>` olan tasarım.
fn const_c(ty: &str, value: &str) -> String {
    format!("const C : {ty} = {value}\n{MODULE}")
}

// ═══ 128 ve üstü miktar: E2024'ün nedeni ve help'i ═══════════════════

/// (sol değer, işleç, miktar, C'nin tipi, sonuç): sonuç `>>`'de 0, negatif
/// değerde -1 (ADR-0120: her bit işaret biti), `0 << n`'de 0; sıfır
/// olmayan değerin `<<`'si 128 bite sığmaz (`None`).
const OUT_OF_RANGE: [(&str, &str, &str, &str, Option<&str>); 7] = [
    ("5", ">>", "200", "u8", Some("0")),
    ("0", ">>", "200", "u8", Some("0")),
    ("5", ">>", "128", "u8", Some("0")),
    ("-5", ">>", "200", "i8", Some("-1")),
    ("0", "<<", "200", "u8", Some("0")),
    ("1", "<<", "128", "u8", None),
    ("1", "<<", "200", "u8", None),
];

fn expected_out_of_range(lang: &str, shift: &str, amount: &str, result: Option<&str>) -> Shown {
    let (message, label, reason, help) = match (lang, result) {
        ("en", Some(r)) => (
            format!("invalid shift amount: {amount}"),
            "constant evaluation takes a shift amount from 0 to 127".to_string(),
            format!(
                "constant evaluation computes with 128-bit integers; the result of this shift \
                 would be {r}"
            ),
            format!("write the result in place of the shift: {r}"),
        ),
        ("en", None) => (
            format!("invalid shift amount: {amount}"),
            "constant evaluation takes a shift amount from 0 to 127".to_string(),
            "constant evaluation computes with 128-bit integers; the result of this shift does \
             not fit in 128 bits"
                .to_string(),
            "use a shift amount from 0 to 127".to_string(),
        ),
        (_, Some(r)) => (
            format!("geçersiz kaydırma miktarı: {amount}"),
            "sabit değerlendirme 0 ile 127 arasında bir kaydırma miktarı alır".to_string(),
            format!(
                "sabit değerlendirme 128 bitlik tamsayılarla hesaplar; bu kaydırmanın sonucu \
                 {r} olurdu"
            ),
            format!("kaydırmanın yerine sonucunu yazın: {r}"),
        ),
        (_, None) => (
            format!("geçersiz kaydırma miktarı: {amount}"),
            "sabit değerlendirme 0 ile 127 arasında bir kaydırma miktarı alır".to_string(),
            "sabit değerlendirme 128 bitlik tamsayılarla hesaplar; bu kaydırmanın sonucu 128 \
             bite sığmaz"
                .to_string(),
            "0 ile 127 arasında bir kaydırma miktarı kullanın".to_string(),
        ),
    };
    Shown {
        code: "E2024".to_string(),
        line: 1,
        message,
        label,
        under: shift.to_string(),
        reason,
        help,
    }
}

#[test]
fn a_shift_by_128_or_more_in_a_const_says_why_and_what_to_write() {
    for lang in ["en", "tr"] {
        for (value, op, amount, ty, result) in OUT_OF_RANGE {
            let shift = format!("{value} {op} {amount}");
            let src = const_c(ty, &shift);
            let (exit, diags) = check(lang, &src);
            assert_eq!(
                diags,
                [expected_out_of_range(lang, &shift, amount, result)],
                "{lang}:\n{src}"
            );
            assert_eq!(exit, Some(1), "{src}");
        }
    }
}

#[test]
fn the_amount_through_a_constant_name_gets_the_same_text() {
    // Miktar bir sabitin adı: etiket yine bütün kaydırmanın üstünde.
    let src = format!("const K : u8 = 200\nconst C : u8 = 5 >> K\n{MODULE}");
    let (_, diags) = check("en", &src);
    let mut want = expected_out_of_range("en", "5 >> K", "200", Some("0"));
    want.line = 2;
    assert_eq!(diags, [want], "{src}");
}

#[test]
fn the_written_result_in_place_of_the_shift_compiles_clean() {
    // ADR-0125 §4: help'in kodu tetikleyiciye uygulanınca tanı gider, yeni
    // bir tanı çıkmaz. `const C : u8 = 5 >> 200` için `const C : u8 = 0`.
    let mut cases: Vec<(String, String)> = OUT_OF_RANGE
        .iter()
        .filter_map(|&(value, op, amount, ty, result)| {
            let r = result?;
            let shift = format!("{value} {op} {amount}");
            Some((const_c(ty, &shift), const_c(ty, r)))
        })
        .collect();
    // İç içe kaydırma: help yalnız kaydırmanın yerini söyler.
    cases.push((const_c("u8", "(5 >> 200) + 1"), const_c("u8", "(0) + 1")));
    for (src, fixed) in cases {
        let (_, diags) = check("en", &src);
        assert_eq!(diags.len(), 1, "{src}");
        let written = diags[0]
            .help
            .strip_prefix("write the result in place of the shift: ")
            .expect("help sonucu yazdırır");
        assert_eq!(src.replacen(&diags[0].under, written, 1), fixed);
        let (exit, after) = check("en", &fixed);
        assert_eq!((exit, after), (Some(0), Vec::new()), "{fixed}");
    }
}

#[test]
fn a_shift_amount_from_0_to_127_in_a_const_is_unchanged() {
    for value in ["5 >> 127", "0 << 127", "5 >> 0"] {
        let src = const_c("u8", value);
        assert_eq!(codes(&src), Vec::new(), "{src}");
    }
}

#[test]
fn a_typed_value_shifted_by_128_or_more_in_a_const_gets_e2024_alone() {
    // ADR-0149 Karar 2: reddedilen bir miktara W2013 ayrıca çıkmaz.
    for src in [
        format!("const A : u8 = 5\nconst C : u8 = A >> 200\n{MODULE}"),
        format!("const A : u8 = 5\nconst C : u8 = A << 128\n{MODULE}"),
        format!("const C : u8 = 5u8 >> 200\n{MODULE}"),
    ] {
        let found = codes(&src);
        let line = if src.starts_with("const A") { 2 } else { 1 };
        assert_eq!(found, [("E2024".to_string(), line)], "{src}");
    }
}

// ═══ İşaretli tipli miktar: E2003, tek tanı ═══════════════════════════

#[test]
fn a_signed_constant_amount_in_a_const_gets_e2003_alone() {
    // ADR-0149 Karar 6'nın sırası: sayısal olma, işaretli tip (E2003),
    // sonra negatif sabit değer (E2024). İşaretli tipli miktar E2003 alır,
    // ikinci tanı çıkmaz; değeri negatif ya da 128 ve üstü olsa da.
    for (k, shift) in [
        ("const K : i8 = -2\n", "1 << K"),
        ("const K : i8 = -2\n", "8 >> K"),
        ("const K : i16 = 200\n", "5 >> K"),
        ("const K : i8 = 2\n", "1 << K"),
        ("", "1 << -2i8"),
    ] {
        let src = format!("{k}const C : u8 = {shift}\n{MODULE}");
        let line = if k.is_empty() { 1 } else { 2 };
        let (exit, diags) = check("en", &src);
        let found: Vec<(&str, u64, &str)> = diags
            .iter()
            .map(|d| (d.code.as_str(), d.line, d.message.as_str()))
            .collect();
        assert_eq!(found.len(), 1, "{src}\n{diags:#?}");
        assert_eq!((found[0].0, found[0].1), ("E2003", line), "{src}");
        assert!(
            found[0]
                .2
                .starts_with("a shift amount must be unsigned, found 'i"),
            "{src}\n{diags:#?}"
        );
        assert_eq!(exit, Some(1), "{src}");
    }
}

#[test]
fn every_shift_keeps_its_own_diagnostic() {
    // Geri alınan E2024 yalnız işaretli miktarın kaydırmasınındır: aynı
    // dosyadaki başka bir sabitin E2024'ü ve tasarımın içindeki W2013 kalır.
    let src = "const C : u8 = 5 >> 200\n\
               const K : i8 = -2\n\
               const D : u8 = 1 << K\n\
               const E : u8 = 1 << -3\n\
               module M {\n    in  x : u8\n    out y : u8\n    out z : u8\n    \
               y = x >> 200\n    z = x << K\n}\n";
    let want = [
        ("E2024", 1),
        ("E2024", 4),
        ("E2003", 3),
        ("W2013", 9),
        ("E2003", 10),
    ];
    let mut found = codes(src);
    let mut want: Vec<(String, u64)> = want.iter().map(|&(c, l)| (c.to_string(), l)).collect();
    found.sort_by_key(|(c, l)| (*l, c.clone()));
    want.sort_by_key(|(c, l)| (*l, c.clone()));
    assert_eq!(found, want, "{src}");
}

#[test]
fn a_shift_by_128_or_more_in_the_design_is_unchanged() {
    // Tasarımın içinde miktar sinyal ifadesinin kuralıyla okunur (W2013,
    // ADR-0120); işaretli miktar E2003 (ADR-0149).
    let inline = "module M {\n    in  x : u8\n    out y : u8\n    y = x >> 200\n}\n";
    assert_eq!(codes(inline), [("W2013".to_string(), 4)]);
    let signed =
        "const K : i8 = -2\nmodule M {\n    in  x : u8\n    out y : u8\n    y = x << K\n}\n";
    assert_eq!(codes(signed), [("E2003".to_string(), 5)]);
}

// ═══ Enum varyantının değerinde tipi bilinmeyen `~` (E2021) ════════════

fn enum_src(value: &str) -> String {
    format!("const K : u8 = 5\nenum E : u16 {{ A = {value}, B = 9 }}\n{MODULE}")
}

#[test]
fn a_variant_value_with_an_untyped_bit_not_says_why() {
    for (lang, message, label, reason, help) in [
        (
            "en",
            "the value of variant 'E::A' depends on the type of the operand of '~', which the \
             enum layout does not know yet",
            "the type of this operand decides the width of '~'",
            "'~' inverts every bit in the width of its operand's type, and the enum layout \
             computes variant values before the types of expressions are checked",
            "write the value as an integer literal",
        ),
        (
            "tr",
            "'E::A' varyantının değeri '~' işleneninin tipine bağlı ve enum düzeni bu tipi \
             henüz bilmiyor",
            "bu işlenenin tipi '~'nin genişliğini belirler",
            "'~' işleneninin tipinin genişliğindeki her biti çevirir ve enum düzeni varyant \
             değerlerini ifadelerin tipleri denetlenmeden önce hesaplar",
            "değeri tamsayı literali olarak yazın",
        ),
    ] {
        for (value, under) in [("~(K + 1)", "K + 1"), ("~(~(K * 2))", "K * 2")] {
            let src = enum_src(value);
            let (exit, diags) = check(lang, &src);
            let want = Shown {
                code: "E2021".to_string(),
                line: 2,
                message: message.to_string(),
                label: label.to_string(),
                under: under.to_string(),
                reason: reason.to_string(),
                help: help.to_string(),
            };
            assert_eq!(diags, [want], "{lang}:\n{src}");
            assert_eq!(exit, Some(1), "{src}");
        }
    }
}

#[test]
fn a_variant_value_that_is_not_a_constant_keeps_its_text() {
    // Değer `~`'nin tipi yüzünden değil, sabitten seçim yüzünden yok
    // (ADR-0167 Karar 6: başka sabit konumunda değerlendirilmez): E2021
    // "sabit değil" metnini korur. `~K`'nin işleneni tiplidir (`u8`).
    for value in ["~(K[0] + 1)", "~K + K[0]"] {
        let src = enum_src(value);
        let (_, diags) = check("en", &src);
        let found: Vec<(&str, &str)> = diags
            .iter()
            .map(|d| (d.code.as_str(), d.message.as_str()))
            .collect();
        assert_eq!(
            found,
            [(
                "E2021",
                "the value of variant 'E::A' is not a compile-time constant"
            )],
            "{src}"
        );
    }
}

#[test]
fn a_variant_value_with_a_typed_bit_not_is_accepted() {
    // `~K`, K : u8 = 5: 255 - 5 = 250 (ADR-0167 Karar 3); işlenenin tipi
    // kaynaktan okunur.
    let src = enum_src("~K");
    assert_eq!(codes(&src), Vec::new(), "{src}");
}

// ═══ tests/ui/fail/542 ve 490 ══════════════════════════════════════════

#[test]
fn ui_fail_542_reports_one_diagnostic_on_each_marked_line() {
    assert_marked_lines("542_const_shift_amount_diagnostics.volt", 4);
}

#[test]
fn ui_fail_490_reports_one_diagnostic_on_each_marked_line() {
    // #490 (ADR-0167 Karar 5): tipli negatif sabit miktar E2024; `>>` ve
    // `<<`, sabit zinciri ve tipli sabitli generic argüman.
    assert_marked_lines("490_negative_const_shift_amount.volt", 5);
}

/// Her `//~^ ERROR <ileti>` satırının üstündeki satırda o iletiyle tam bir
/// tanı; başka tanı yok. Kodların kümesi dosyanın `//~ <kod>` satırları;
/// `forms` işaretli satırların sayısı.
fn assert_marked_lines(name: &str, forms: usize) {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/ui/fail")
        .join(name);
    let src = std::fs::read_to_string(&file).expect("okunmalı");
    let mut want: Vec<(u64, String)> = src
        .lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let text = l.trim_start().strip_prefix("//~^ ERROR ")?;
            Some((i as u64, text.trim().to_string()))
        })
        .collect();
    assert_eq!(want.len(), forms, "{name}: işaretli biçim sayısı");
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
