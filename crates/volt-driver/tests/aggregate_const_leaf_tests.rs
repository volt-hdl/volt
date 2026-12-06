//! Toplu sabitin (struct ve dizi `const`) skaler parçası kullanım yerinde
//! değeriyle yazılır (#600; const-eval.md §4, ADR-0167 Karar 1), `volt`
//! ikilisi üzerinden.
//!
//! Önce struct sabitinin alanı ve dizi sabitinin elemanı kullanım yerine
//! ifadesiyle kopyalanıyor ve bağlamın genişliğinde hesaplanıyordu:
//! `const Q : P = P { a: (A + 1) / 2 }` (A = 255) u8 çıkışta, reset
//! değerinde ve struct portunda 0, u16 çıkışta 128. Şimdi her parça skaler
//! `const` gibi kesin değeriyle, bildirilen tipinin genişliğinde yazılır;
//! üreticinin katlayamadığı değer (`as`, `~`, `clog2`) E0003 alır.
//!
//! - `tests/ui/pass/600_aggregate_const_leaf_values.volt`: aynı kökten
//!   biçimlerin değeri Verilator'da (araç yoksa atlanır,
//!   `VOLT_REQUIRE_TOOLS` ile zorunluysa düşer, ADR-0079).
//! - `tests/ui/fail/600_aggregate_const_leaf_cannot_fold.volt`: her işaretli
//!   satırda bir E0003, başka tanı yok.
//! - E0003'ün metni (ADR-0125): ne oldu, neden, ne yapılabilir; alanın Volt
//!   yazımıyla (`Q.a`, `T[0]`).
//! - Alanın değeri bir sabitin adıysa ad sabitin bildiriminin kapsamında
//!   çözülür: modülün aynı adlı portu okunmaz.
//! - Tipine sığmayan alan ya da eleman yalnız E2010 alır (#214); üretici
//!   ona varmaz, E0003 çıkmaz.

mod tools;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tools::Tool;

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

fn volt() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_volt"));
    cmd.env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env_remove("VOLT_MANIFEST_DIR");
    cmd
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-const-leaf-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    dir
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// Bir tanı: kod, satır, ileti, reason notu, help.
#[derive(Debug, PartialEq, Eq)]
struct Diag {
    code: String,
    line: u64,
    message: String,
    reason: String,
    help: String,
}

/// `src`'yi geçici bir dosyada `volt check --format json` ile (`lang`
/// dilinde) denetler: çıkış kodu ve tanılar.
fn check(tag: &str, lang: &str, src: &str) -> (Option<i32>, Vec<Diag>) {
    let dir = temp_dir(tag);
    std::fs::write(dir.join("m.volt"), src).expect("yazılmalı");
    let out = volt()
        .current_dir(&dir)
        .env("VOLT_LANG", lang)
        .args(["check", "--format", "json", "m.volt"])
        .output()
        .expect("volt çalışmalı");
    let _ = std::fs::remove_dir_all(&dir);
    let env: Value = serde_json::from_slice(&out.stdout).expect("json");
    let diags = env["diagnostics"]
        .as_array()
        .expect("tanılar")
        .iter()
        .map(|d| Diag {
            code: d["code"].as_str().unwrap_or_default().to_string(),
            line: d["spans"][0]["start"]["line"].as_u64().unwrap_or_default(),
            message: d["message"].as_str().unwrap_or_default().to_string(),
            reason: d["notes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|n| n["kind"] == "reason")
                .map(|n| n["text"].as_str().unwrap_or_default().to_string())
                .collect::<Vec<_>>()
                .join("|"),
            help: d["help"].as_str().unwrap_or_default().to_string(),
        })
        .collect();
    (out.status.code(), diags)
}

/// `dir`'deki `top_test.volt`'u `volt test` ile koşar; testlerin hepsi
/// geçmeli.
fn volt_test_passes(dir: &Path, tests: usize) {
    let out = volt()
        .current_dir(dir)
        .args(["test", "top_test.volt"])
        .output()
        .expect("volt test çalışmalı");
    let log = text(&out);
    assert_eq!(out.status.code(), Some(0), "{log}");
    assert!(log.contains(&format!("{tests} passed; 0 failed")), "{log}");
}

// ═══ tests/ui/pass/600 ═════════════════════════════════════════════════

/// Değerler elle, spec'ten (const-eval.md §4: ara değerler kesin; sonuç
/// bildirilen tipe sığar). A = 255, B = 127:
/// - (A + 1) / 2 = 256 / 2 = 128: `N.p.a`, `T[0]`, `ra[0]` (T), `sv.v[0]`
///   ve `rs.v[0]` (S), `rt[1]` (TR, her eleman 128), `QK.a` (QA).
/// - `R.b` = Q.a + 1 = 129; `Gen<1>`'in `Q.a + K` = 129.
/// - `QI.s` = (127 + 1) / 2 = 64 (i8'de ara değer 128 sığmaz ama kesindir).
/// - `QB.ok` = 256 > 255 doğru; `QE.e` = E::Y; `Q == P { a: 128 }` doğru.
/// - `QS.a` = 256 / 4 = 64 (koşul doğru).
/// - `QM.a`, reset değeri `gm`, `TM[0]` = 128 (match'in koşulu doğru);
///   `QMS.a` = 64. Match değerli alan kök konumda `case`'e açılıyor ve
///   kolunu u8'de hesaplıyordu (0).
///
/// 0.1.13 bu satırların çoğunda alanın ifadesini u8'de hesaplıyordu
/// (255 + 1 = 0): 0, 1, -64 (192), yanlış.
#[test]
fn ui_pass_600_every_use_reads_the_compile_time_value_in_simulation() {
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("pass-sim");
    std::fs::copy(
        repo("tests/ui/pass/600_aggregate_const_leaf_values.volt"),
        dir.join("top.volt"),
    )
    .expect("kopyalanmalı");
    std::fs::write(
        dir.join("top_test.volt"),
        "test \"every part of an aggregate const reads its value\" {
    let dut = AggregateConstLeaves { };
    reset();
    step(1);
    assert_eq(dut.nested, 128);
    assert_eq(dut.field_of_field, 129);
    assert_eq(dut.signed_field, 64);
    assert_eq(dut.bool_field, true);
    assert_eq(dut.enum_field, true);
    assert_eq(dut.whole, true);
    assert_eq(dut.generic, 129);
    assert_eq(dut.arr_elem, 128);
    assert_eq(dut.arr_reset, 128);
    assert_eq(dut.arr_field, 128);
    assert_eq(dut.arr_field_stored, 128);
    assert_eq(dut.if_struct, 64);
    assert_eq(dut.repeat_reset, 128);
    assert_eq(dut.workaround, 128);
    assert_eq(dut.match_field, 128);
    assert_eq(dut.match_reset, 128);
    assert_eq(dut.match_struct, 64);
    assert_eq(dut.match_arr, 128);
}
",
    )
    .expect("yazılmalı");
    volt_test_passes(&dir, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

// ═══ Değeri if ya da match olan sabit dizi ═════════════════════════════

/// Sabit dizinin değeri `if` ya da `match` ise reset değeri koşulu seçer,
/// elemanları değeriyle yazılır. Bu tasarım `tests/ui/pass`'te değil:
/// genişlik gölgesi (ADR-0136) kolların dizi literallerine üreticiden
/// genişlik alamıyor (b, kapsam boşluğu); bu, #600'den önce de böyleydi
/// ve donanımı etkilemez (aşağıdaki değerler).
const IF_ARRAY: &str = "const A : u8 = 255
const TI : [u8; 2] = if A + 1 > 255 { [(A + 1) / 2, 1] } else { [0, 0] }
const TM : [u8; 2] = match A == 255 { true => [(A + 1) / 4, 2], _ => [0, 0] }
module IfArray {
    in  clk : clock
    out ti_0  : u8
    out ti_1  : u8
    out tm_0  : u8
    out tm_1  : u8
    reg ri : [u8; 2] = TI
    reg rm : [u8; 2] = TM
    on clk {
        ri[0] <= ri[0]
        rm[0] <= rm[0]
    }
    ti_0 = ri[0]
    ti_1 = ri[1]
    tm_0 = rm[0]
    tm_1 = rm[1]
}
";

/// Elle, spec'ten: 256 > 255 doğru, `ri` = [256 / 2, 1] = [128, 1]; A == 255
/// doğru, `rm` = [256 / 4, 2] = [64, 2]. 0.1.13 elemanı u8'de hesaplıyordu
/// (`ri[0]` ve `rm[0]` 0).
#[test]
fn an_array_const_whose_value_is_an_if_or_a_match_resets_to_its_value() {
    let (exit, diags) = check("if-array", "en", IF_ARRAY);
    assert!(diags.is_empty(), "{diags:#?}");
    assert_eq!(exit, Some(0));
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("if-array-sim");
    std::fs::write(dir.join("top.volt"), IF_ARRAY).expect("yazılmalı");
    std::fs::write(
        dir.join("top_test.volt"),
        "test \"an if or match valued const array resets to its value\" {
    let dut = IfArray { };
    reset();
    step(1);
    assert_eq(dut.ti_0, 128);
    assert_eq(dut.ti_1, 1);
    assert_eq(dut.tm_0, 64);
    assert_eq(dut.tm_1, 2);
}
",
    )
    .expect("yazılmalı");
    volt_test_passes(&dir, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

// ═══ Ad kapsamı ════════════════════════════════════════════════════════

const SHADOW: &str = "struct P {
    a : u8
}
const QA : u8 = 7
const QK : P = P { a: QA }
module Shadow {
    in  QA : u8
    out y  : u8
    out z  : u8
    y = QK.a
    z = QA
}
";

/// `QK.a` sabit `QA`'dır (7); modülün `QA` girişi onu gölgelemez. 0.1.13
/// alanın ifadesini (`QA`) modüle kopyalıyor ve girişi okuyordu
/// (`assign y = QA;`, y = 1).
#[test]
fn a_field_that_names_a_const_reads_the_const_not_a_port_of_that_name() {
    // Giriş const'u gölgeler (W1002); başka tanı yok.
    let (exit, diags) = check("shadow", "en", SHADOW);
    let codes: Vec<&str> = diags.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, ["W1002"], "{diags:#?}");
    assert_eq!(exit, Some(0));
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("shadow-sim");
    std::fs::write(dir.join("top.volt"), SHADOW).expect("yazılmalı");
    std::fs::write(
        dir.join("top_test.volt"),
        "test \"a field reads the const it names\" {
    let dut = Shadow { };
    dut.QA = 1;
    step(1);
    assert_eq(dut.y, 7);
    assert_eq(dut.z, 1);
}
",
    )
    .expect("yazılmalı");
    volt_test_passes(&dir, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

// ═══ tests/ui/fail/600 ═════════════════════════════════════════════════

#[test]
fn ui_fail_600_reports_e0003_on_each_marked_line() {
    // Her `//~^ ERROR <ileti>` satırının üstündeki satırda o iletiyi içeren
    // tam bir tanı; başka tanı yok. Kodların kümesi dosyanın `//~ <kod>`
    // satırları.
    let src = std::fs::read_to_string(repo(
        "tests/ui/fail/600_aggregate_const_leaf_cannot_fold.volt",
    ))
    .expect("okunmalı");
    let mut want: Vec<(u64, String)> = src
        .lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let text = l.trim_start().strip_prefix("//~^ ERROR ")?;
            Some((i as u64, format!("not supported yet: {}", text.trim())))
        })
        .collect();
    assert_eq!(want.len(), 10, "on biçim");
    let header: std::collections::BTreeSet<&str> = src
        .lines()
        .map_while(|l| l.strip_prefix("//~ "))
        .map(str::trim)
        .collect();
    let (exit, diags) = check("fail", "en", &src);
    let mut found: Vec<(u64, String)> = diags.iter().map(|d| (d.line, d.message.clone())).collect();
    want.sort();
    found.sort();
    assert_eq!(found, want, "{diags:#?}");
    let codes: std::collections::BTreeSet<&str> = diags.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, header);
    assert_eq!(exit, Some(1));
}

// ═══ E0003'ün metni ════════════════════════════════════════════════════

const AS_FIELD: &str = "struct P {
    a : u8
}
const Q : P = P { a: 200 as u8 }
module M {
    out y : u8
    y = Q.a
}
";

/// İleti ne olduğunu (alanın Volt yazımı), reason nedenini (tip denetimi
/// değeri bilir, üretici `as`'ı katlayamaz), help ne yapılacağını söyler;
/// ADR numarası ve spec yolu yok (ADR-0099).
#[test]
fn e0003_for_a_field_names_the_field_and_says_why_in_english() {
    let (exit, diags) = check("text-en", "en", AS_FIELD);
    assert_eq!(exit, Some(1));
    assert_eq!(
        diags,
        [Diag {
            code: "E0003".into(),
            line: 7,
            message: "not supported yet: constant 'Q.a' whose value the SystemVerilog emitter \
                      cannot fold"
                .into(),
            reason: "the type checker computes this value, but the SystemVerilog emitter folds \
                     constants on its own and cannot fold 'as' yet; without the value it cannot \
                     write 'Q.a' into the SystemVerilog"
                .into(),
            help: "write the value of 'Q.a' as an integer literal in its declaration (see volt \
                   explain E0003)"
                .into(),
        }]
    );
    for d in &diags {
        let all = format!("{}{}{}", d.message, d.reason, d.help);
        assert!(!all.contains("ADR") && !all.contains("docs/"), "{all}");
    }
}

#[test]
fn e0003_for_a_field_names_the_field_and_says_why_in_turkish() {
    let (_, diags) = check("text-tr", "tr", AS_FIELD);
    let [d] = diags.as_slice() else {
        panic!("tek tanı: {diags:#?}");
    };
    assert_eq!(d.code, "E0003");
    assert_eq!(
        d.message,
        "henüz desteklenmiyor: değeri SystemVerilog üreticisinin katlayamadığı 'Q.a' sabiti"
    );
    assert!(
        d.reason.contains("'as' içeren bir sabiti henüz katlayamaz"),
        "{}",
        d.reason
    );
    assert!(d.reason.contains("'Q.a' sabitini"), "{}", d.reason);
    assert_eq!(
        d.help,
        "'Q.a' sabitinin değerini bildiriminde tamsayı literali olarak yazın (bkz. volt explain \
         E0003)"
    );
}

/// Değeri başka bir sabitin `as`'ından gelen alanda help o sabiti gösterir
/// (düzeltilecek yer orası); ileti alanı adlandırır.
#[test]
fn e0003_points_the_help_at_the_const_that_holds_the_cast() {
    let src = "struct P {
    a : u8
}
const K : u8 = 3 as u8
const Q : P = P { a: K + 1 }
module M {
    out y : u8
    y = Q.a
}
";
    let (exit, diags) = check("text-inner", "en", src);
    assert_eq!(exit, Some(1));
    let [d] = diags.as_slice() else {
        panic!("tek tanı: {diags:#?}");
    };
    assert_eq!(d.line, 8);
    assert!(d.message.contains("constant 'Q.a'"), "{}", d.message);
    assert_eq!(
        d.help,
        "write the value of 'K' as an integer literal in its declaration (see volt explain E0003)"
    );
}

/// Help uygulanınca (değer literal olarak yazılınca) tanı gider, yenisi
/// çıkmaz.
#[test]
fn writing_the_value_as_a_literal_removes_the_e0003() {
    let fixed = AS_FIELD.replace("200 as u8", "200");
    let (exit, diags) = check("text-fixed", "en", &fixed);
    assert!(diags.is_empty(), "{diags:#?}");
    assert_eq!(exit, Some(0));
}

/// Değeri skaler olan bir `if` alanı bütünüyle bir değerdir: koşulu
/// katlanamıyorsa (`~`) alan E0003 alır; kollar ayrı ayrı katlanmaz.
#[test]
fn a_field_whose_value_is_an_if_is_folded_as_a_whole() {
    let src = "struct P {
    a : u8
}
const K : u8 = 5
const Q : P = P { a: if ~K == 250 { 1 } else { 2 } }
module M {
    out y : u8
    y = Q.a
}
";
    let (exit, diags) = check("if-field", "en", src);
    assert_eq!(exit, Some(1));
    let [d] = diags.as_slice() else {
        panic!("tek tanı: {diags:#?}");
    };
    assert_eq!(d.code, "E0003");
    assert!(d.reason.contains("cannot fold '~' yet"), "{}", d.reason);
}

/// Tipine sığmayan alan ya da eleman (const-eval.md §4, ADR-0167 Karar 1:
/// `A + 1` = 256, u8'e sığmaz) yalnız E2010 alır: tip denetimi değeri
/// sonraki denetimlere vermez (#214) ve üretici yaprağı yazmaya varmaz;
/// E0003 ya da ikinci bir tanı çıkmaz. Alan her biçimde kullanılır: okuma,
/// bütün struct, reset değeri, dizi elemanı.
#[test]
fn a_field_that_does_not_fit_its_type_gets_e2010_alone() {
    let src = "struct P {
    a : u8
}
const A : u8 = 255
const Q : P = P { a: A + 1 }
const T : [u8; 2] = [A + 1, 1]
module M {
    in  clk : clock
    out y : u8
    out p : P
    out z : u8
    reg r : [u8; 2] = T
    reg g : u8 = Q.a
    on clk {
        r[0] <= r[0]
        g <= g
    }
    y = Q.a
    p = Q
    z = T[0] + r[0] + g
}
";
    let (exit, diags) = check("does-not-fit", "en", src);
    assert_eq!(exit, Some(1));
    let got: Vec<(&str, u64, &str)> = diags
        .iter()
        .map(|d| (d.code.as_str(), d.line, d.message.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (
                "E2010",
                5,
                "the value 256 of 'Q.a' does not fit in u8 (maximum 255)"
            ),
            (
                "E2010",
                6,
                "the value 256 of 'T[0]' does not fit in u8 (maximum 255)"
            ),
        ],
        "{diags:#?}"
    );
}

/// `volt explain E0003` alanın ve dizi elemanının da katlandığını ve
/// katlanamayanın E0003 aldığını söyler (iki dilde).
#[test]
fn explain_e0003_covers_a_field_and_an_element_of_a_const() {
    for (lang, needle) in [
        (
            "en",
            "A field of a struct `const` and an element of a const array",
        ),
        ("tr", "Struct `const`'unun alanı ve sabit dizinin elemanı"),
    ] {
        let out = volt()
            .env("VOLT_LANG", lang)
            .args(["explain", "E0003"])
            .output()
            .expect("volt çalışmalı");
        let log = text(&out);
        assert_eq!(out.status.code(), Some(0), "{log}");
        // Metin terminal genişliğinde satırlara sarılır.
        let flat = log.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat.contains(needle), "{lang}: {log}");
        assert!(flat.contains("'Q.a'"), "{lang}: {log}");
    }
}
