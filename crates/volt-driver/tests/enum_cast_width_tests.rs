//! Enum değerli `if`/`match` ifadesinin genişleten `as` dönüşümü (#634),
//! davranış olarak, gerçek Verilator'da.
//!
//! Kural: enum kodu `as` ile sıfır genişletilerek çıkar (ADR-0074 Karar 3,
//! kural 5); kodlama bildirim sırasıyla 0'dan, `W = max(1, clog2(n))`,
//! açık değerli enum'da yazılan değer (ADR-0074 Karar 2). `_`'sız kapsayıcı
//! enum match'inde geçersiz kod son adlı kolu alır (sv-mapping.md §19.1,
//! ADR-0074 Karar 4). Beklenen değerler bu kurallardan elle yazıldı (her
//! testin yorumunda); derleyici ya da simülatör çıktısından alınmadı.
//! Üretilen SV'nin metni karşılaştırılmaz.
//!
//! Düzeltmeden önce üretici iç içe `?:`'yi (3+ kollu `match`, `else if`,
//! kolu `if`/`match` olan koşul) sınırsız basıyordu:
//! `8'(((s == 2'd0) ? E_A : (s == 2'd1) ? E_B : E_C))`. Verilator 5.054 dış
//! `?:`'yi dönüşümün genişliğine çeker ve içteki kolun 2 bitlik enum
//! sabitine WIDTHEXPAND verir; uyarı varsayılan olarak ölümcül olduğundan
//! `volt test` dururdu (çıkış 3). Değer doğruydu.
//!
//! Verilator yoksa testler atlanır; `VOLT_REQUIRE_TOOLS=verilator` ile
//! (CI'ın araçlı işi) yokluk testi düşürür (ADR-0079 §3).

mod tools;

use std::path::{Path, PathBuf};
use std::process::Command;

/// Issue'daki beş biçim ve tarama biçimleri, her biri bir çıkışta:
/// - `m3`, `if3`: issue'nun iki bozuk biçimi (3 kollu match, `else if`);
/// - `m2`, `if2`, `sg`, `sc`: issue'nun üç temiz biçimi (iki kol, sinyal);
/// - `nif`, `nm`: kolu `if` / `match` olan koşul;
/// - `bt`, `b2`, `u2o`: `as bits<8>` (genişleten), `as bits<2>` ve
///   `as u2` (aynı genişlik);
/// - `e3w`: 3 bitlik enum (5 varyant), 5 kol;
/// - `fw`: açık değerli enum (`u4`);
/// - `ex`: dönüşüm bir işlemin işleneni;
/// - `fe`: enum üzerinde `_`'sız kapsayıcı match (geçersiz kod son kolu
///   alır);
/// - `me`: kolu enum sinyali olan 3 kollu match (geçersiz kod olduğu gibi
///   geçer);
/// - `fnv`: dönüşüm bir fn gövdesinde.
const DESIGN: &str = r#"enum E { A, B, C }
enum E3 { P, Q, R, S, T }
enum F : u4 { X = 3, Y = 9, Z = 12 }

fn code(s: u2) -> u8 {
    (match s { 0 => E::A, 1 => E::B, _ => E::C }) as u8
}

module W {
    in  s   : u2
    in  t   : u2
    in  s3  : u3
    in  c   : bool
    in  d   : bool
    in  e   : E
    out m3  : u8
    out if3 : u8
    out m2  : u8
    out if2 : u8
    out sg  : u8
    out sc  : u8
    out nif : u8
    out nm  : u8
    out bt  : bits<8>
    out b2  : bits<2>
    out u2o : u2
    out e3w : u8
    out fw  : u8
    out ex  : u8
    out fe  : u8
    out me  : u8
    out fnv : u8

    m3  = (match s { 0 => E::A, 1 => E::B, _ => E::C }) as u8
    if3 = (if c { E::A } else if d { E::B } else { E::C }) as u8
    m2  = (match s { 0 => E::A, _ => E::B }) as u8
    if2 = (if c { E::A } else { E::B }) as u8
    sg  = e as u8
    sc  = (if c { e } else { E::B }) as u8
    nif = (if c { if d { E::A } else { E::B } } else { E::C }) as u8
    nm  = (match s { 0 => E::A, _ => match t { 0 => E::B, _ => E::C } }) as u8
    bt  = (match s { 0 => E::A, 1 => E::B, _ => E::C }) as bits<8>
    b2  = (match s { 0 => E::A, 1 => E::B, _ => E::C }) as bits<2>
    u2o = (match s { 0 => E::A, 1 => E::B, _ => E::C }) as u2
    e3w = (match s3 { 0 => E3::P, 1 => E3::Q, 2 => E3::R, 3 => E3::S, _ => E3::T }) as u8
    fw  = (match s { 0 => F::X, 1 => F::Y, _ => F::Z }) as u8
    ex  = (match s { 0 => E::A, 1 => E::B, _ => E::C }) as u8 + 1
    fe  = (match e { E::A => E3::P, E::B => E3::Q, E::C => E3::R }) as u8
    me  = (match s { 0 => e, 1 => E::A, _ => E::C }) as u8
    fnv = code(s)
}
"#;

/// Değerler (E: A = 0, B = 1, C = 2; E3: P = 0 … T = 4; F: X = 3, Y = 9,
/// Z = 12; `as` sıfır genişletir):
/// - "first arms": s = 0, t = 0, s3 = 4, c = true, d = false, e = C.
///   m3 = A = 0; if3: c → A = 0; m2 = A = 0; if2 = A = 0; sg = C = 2;
///   sc: c → e = 2; nif: c, !d → B = 1; nm: s = 0 → A = 0; bt = b2 =
///   u2o = 0; e3w: s3 = 4 → T = 4; fw = X = 3; ex = 0 + 1 = 1;
///   fe: C → R = 2; me: s = 0 → e = 2; fnv = A = 0.
/// - "middle arms": s = 1, t = 1, s3 = 3, c = false, d = true, e = B.
///   m3 = B = 1; if3: !c, d → B = 1; m2: s ≠ 0 → B = 1; if2 = B = 1;
///   sg = 1; sc: !c → B = 1; nif: !c → C = 2; nm: s ≠ 0, t ≠ 0 → C = 2;
///   bt = b2 = u2o = 1; e3w = S = 3; fw = Y = 9; ex = 2; fe: B → Q = 1;
///   me: s = 1 → A = 0; fnv = 1.
/// - "last arms": s = 2, t = 0, s3 = 0, c = false, d = false, e = A.
///   m3 = C = 2; if3: !c, !d → C = 2; m2 = B = 1; if2 = B = 1; sg = 0;
///   sc = B = 1; nif = C = 2; nm: s ≠ 0, t = 0 → B = 1; bt = b2 =
///   u2o = 2; e3w = P = 0; fw = Z = 12; ex = 3; fe: A → P = 0;
///   me: s = 2 → C = 2; fnv = 2.
/// - "wildcard arms": s = 3, t = 3, s3 = 7: m3 = C = 2; nm = C = 2;
///   e3w = T = 4; fw = Z = 12; ex = 3; fnv = 2; me = C = 2.
/// - "invalid code": e = 3 (E'nin 2 bitinde geçersiz kod; test portuna
///   tamsayı yazılabilir, ADR-0074), s = 0, c = true. sg = 3 ve sc = 3
///   (kod olduğu gibi sıfır genişletilir); fe: `_`'sız kapsayıcı
///   match'te geçersiz kod son adlı kolu alır → R = 2; me: s = 0 → e = 3.
const TESTS: &str = r#"
test "first arms" {
    let dut = W { };
    dut.s = 0;
    dut.t = 0;
    dut.s3 = 4;
    dut.c = true;
    dut.d = false;
    dut.e = E::C;
    step(1);
    assert_eq(dut.m3, 0);
    assert_eq(dut.if3, 0);
    assert_eq(dut.m2, 0);
    assert_eq(dut.if2, 0);
    assert_eq(dut.sg, 2);
    assert_eq(dut.sc, 2);
    assert_eq(dut.nif, 1);
    assert_eq(dut.nm, 0);
    assert_eq(dut.bt, 0);
    assert_eq(dut.b2, 0);
    assert_eq(dut.u2o, 0);
    assert_eq(dut.e3w, 4);
    assert_eq(dut.fw, 3);
    assert_eq(dut.ex, 1);
    assert_eq(dut.fe, 2);
    assert_eq(dut.me, 2);
    assert_eq(dut.fnv, 0);
}
test "middle arms" {
    let dut = W { };
    dut.s = 1;
    dut.t = 1;
    dut.s3 = 3;
    dut.c = false;
    dut.d = true;
    dut.e = E::B;
    step(1);
    assert_eq(dut.m3, 1);
    assert_eq(dut.if3, 1);
    assert_eq(dut.m2, 1);
    assert_eq(dut.if2, 1);
    assert_eq(dut.sg, 1);
    assert_eq(dut.sc, 1);
    assert_eq(dut.nif, 2);
    assert_eq(dut.nm, 2);
    assert_eq(dut.bt, 1);
    assert_eq(dut.b2, 1);
    assert_eq(dut.u2o, 1);
    assert_eq(dut.e3w, 3);
    assert_eq(dut.fw, 9);
    assert_eq(dut.ex, 2);
    assert_eq(dut.fe, 1);
    assert_eq(dut.me, 0);
    assert_eq(dut.fnv, 1);
}
test "last arms" {
    let dut = W { };
    dut.s = 2;
    dut.t = 0;
    dut.s3 = 0;
    dut.c = false;
    dut.d = false;
    dut.e = E::A;
    step(1);
    assert_eq(dut.m3, 2);
    assert_eq(dut.if3, 2);
    assert_eq(dut.m2, 1);
    assert_eq(dut.if2, 1);
    assert_eq(dut.sg, 0);
    assert_eq(dut.sc, 1);
    assert_eq(dut.nif, 2);
    assert_eq(dut.nm, 1);
    assert_eq(dut.bt, 2);
    assert_eq(dut.b2, 2);
    assert_eq(dut.u2o, 2);
    assert_eq(dut.e3w, 0);
    assert_eq(dut.fw, 12);
    assert_eq(dut.ex, 3);
    assert_eq(dut.fe, 0);
    assert_eq(dut.me, 2);
    assert_eq(dut.fnv, 2);
}
test "wildcard arms" {
    let dut = W { };
    dut.s = 3;
    dut.t = 3;
    dut.s3 = 7;
    step(1);
    assert_eq(dut.m3, 2);
    assert_eq(dut.nm, 2);
    assert_eq(dut.e3w, 4);
    assert_eq(dut.fw, 12);
    assert_eq(dut.ex, 3);
    assert_eq(dut.me, 2);
    assert_eq(dut.fnv, 2);
}
test "invalid code" {
    let dut = W { };
    dut.e = 3;
    dut.s = 0;
    dut.c = true;
    step(1);
    assert_eq(dut.sg, 3);
    assert_eq(dut.sc, 3);
    assert_eq(dut.fe, 2);
    assert_eq(dut.me, 3);
}
"#;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-enum-cast-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    dir
}

fn volt(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("volt çalışmalı")
}

fn text_of(out: &std::process::Output) -> String {
    format!(
        "{}\n--- stderr\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// Her biçimin SV'si Verilator `--lint-only -Wall`'dan bulgusuz geçer.
/// Düzeltmeden önce m3, if3, nif, nm, bt, e3w, fw, ex, fe ve fnv
/// WIDTHEXPAND alıyordu (iç `?:`'nin enum sabitleri).
#[test]
fn widened_enum_conditionals_lint_clean() {
    let Some(verilator) = tools::require(tools::Tool::Verilator) else {
        return;
    };
    let dir = temp_dir("lint");
    std::fs::write(dir.join("case.volt"), DESIGN).expect("yaz");
    let out = volt(&dir, &["build", "--target-dir", "out", "case.volt"]);
    assert!(out.status.success(), "{}", text_of(&out));

    let lint = Command::new(&verilator)
        .args(["--lint-only", "-Wall", "--top-module", "W", "W.sv"])
        .current_dir(dir.join("out/rtl"))
        .output()
        .expect("verilator çalışmalı");
    let lint_text = text_of(&lint);
    eprintln!("--- verilator --lint-only -Wall (enum_cast_width_tests::lint)\n{lint_text}");
    // 5.05x `--lint-only`'de de "Verilation Report" özeti basar; ölçüt
    // uyarı/hata satırı olmaması.
    let findings = lint_text.lines().filter(|l| l.starts_with('%')).count();
    assert!(lint.status.success() && findings == 0, "{lint_text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Biçimlerin değeri, geçersiz kod dahil, kuraldan elle hesaplananla
/// aynıdır (`volt test`, Verilator).
#[test]
fn widened_enum_conditionals_keep_their_codes() {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("sim");
    std::fs::write(dir.join("case.volt"), format!("{DESIGN}{TESTS}")).expect("yaz");
    let out = volt(&dir, &["test", "case.volt", "--target-dir", "build"]);
    let text = text_of(&out);
    // CI günlüğünde testin Verilator'da koştuğu görünsün (atlanan test de
    // "ok" yazar).
    eprintln!("--- volt test (enum_cast_width_tests::sim)\n{text}");
    assert!(out.status.success(), "{text}");
    assert!(text.contains("5 passed; 0 failed"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}
