//! Kısmen örtüşen `match` kolları (#633), davranış olarak, gerçek
//! Verilator'da.
//!
//! Kural: ilk eşleşen kol kazanır (ADR-0075 §5, sv-mapping.md §19.1). Bir
//! kolun değerlerinin bir kısmı önceki kollarda geçtiyse kol canlıdır ve
//! uyarı almaz; bütün değerleri geçtiyse kol tasarıma yazılmaz (W2014).
//! Enum match'inde `_`'sız kapsayıcı match'in son adlı kolu geçersiz
//! kodları da alır (ADR-0074 Karar 4). Beklenen değerler bu kurallardan
//! elle yazıldı (her testin yorumunda); derleyici ya da simülatör
//! çıktısından alınmadı. Üretilen SV'nin metni karşılaştırılmaz.
//!
//! Düzeltmeden önce üretici sonraki kolun bütün değerlerini `case`
//! etiketine yazıyordu (`2'd0: y = 1; 2'd0, 2'd1: y = 2;`); Verilator
//! 5.054 `-Wall` CASEOVERLAP veriyordu ve uyarı varsayılan olarak ölümcül
//! olduğundan `volt test` 3 ile duruyordu. Değer doğruydu (`case` de ilk
//! eşleşen etiketi seçer).
//!
//! Verilator yoksa simülasyon ve lint testleri atlanır;
//! `VOLT_REQUIRE_TOOLS=verilator` ile (CI'ın araçlı işi) yokluk testi
//! düşürür (ADR-0079 §3).

mod tools;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// Biçimler, her biri bir çıkışta:
/// - `num`, `en`: issue'nun iki biçimi (sayı ve enum), kök konum;
/// - `ch`: üç kolda zincir (`0 | 1`, `1 | 2`, `0 | 2`); üçüncü kolun iki
///   değeri de önceki kollarda geçti: W2014, tasarıma yazılmaz;
/// - `bw`: `_`'dan önceki örtüşme; `ow`: `0 | _` (joker kol `default`);
/// - `gk`: generic sabit desen (`K = 1`); `cn`, `cw`: sabit adı deseni,
///   aynı değerin başka yazımı (`Z` = 0, `ONE` = 1 = `0x1`);
/// - `fv`: fn gövdesi; `sq`, `sqe`: `on` bloğu, `3 => { }` register'ı
///   tutar; `cs`, `ce`: `comb` deyim biçimi, `ce`'nin son kolu
///   (`E::A | E::C`) kapsayıcı match'in `default`'u;
/// - `ne`: iç içe match; `inn`, `ine`: iç konum (üçlü zincir);
/// - `bo`: bool sınanan; `sa`: aynı değer bir kolda iki kez (`0 | 0`);
/// - `sg`: işaretli sınanan (`-1 | 3`); `ed`: enum, kök konum, `default`
///   kolu önceki kolun varyantını tekrarlar.
const DESIGN: &str = r#"enum E { A, B, C }
const Z : u2 = 0
const ONE : u2 = 1

fn f(s: u2) -> u8 {
    match s { 0 => 1, 0 | 1 => 2, _ => 3 }
}

module G<const K: u8> {
    in  s : u2
    out y : u8
    y = match s { K => 1, K | 2 => 2, _ => 3 }
}

module W {
    in  clk : clock
    in  s   : u2
    in  t   : u2
    in  e   : E
    in  b   : bool
    in  n   : i3
    out num : u8
    out en  : u8
    out ch  : u8
    out bw  : u8
    out ow  : u8
    out gk  : u8
    out cn  : u8
    out cw  : u8
    out fv  : u8
    out sq  : u8
    out sqe : u8
    out cs  : u8
    out ce  : u8
    out ne  : u8
    out inn : u8
    out ine : u8
    out bo  : u8
    out sa  : u8
    out sg  : u8
    out ed  : u8

    reg r : u8 = 0
    reg q : u8 = 0

    num = match s { 0 => 1, 0 | 1 => 2, _ => 3 }
    en  = match e { E::A => 1, E::A | E::B => 2, E::C => 3 }
    ch  = match s { 0 | 1 => 1, 1 | 2 => 2, 0 | 2 => 3, _ => 4 }
    bw  = match s { 1 => 1, 1 | 2 => 2, _ => 3 }
    ow  = match s { 0 => 1, 0 | _ => 2 }
    let g = G<1> { s }
    gk  = g.y
    cn  = match s { 0 => 1, Z | 1 => 2, _ => 3 }
    cw  = match s { ONE => 1, 0x1 | 2 => 2, _ => 3 }
    fv  = f(s)

    on clk {
        match s {
            0 => { r <= 1 }
            0 | 1 => { r <= 2 }
            3 => { }
            _ => { r <= 3 }
        }
        match e {
            E::A => { q <= 1 }
            E::A | E::B => { q <= 2 }
            E::C => { q <= 3 }
        }
    }
    sq  = r
    sqe = q

    comb {
        match s {
            0 => { cs = 1 }
            0 | 1 => { cs = 2 }
            _ => { cs = 3 }
        }
        match e {
            E::A => { ce = 1 }
            E::B => { ce = 2 }
            E::A | E::C => { ce = 3 }
        }
    }

    ne  = match s { 0 => match t { 0 => 1, 0 | 1 => 2, _ => 3 }, 0 | 1 => 4, _ => 5 }
    inn = ~(match s { 0 => 1, 0 | 1 => 2, _ => 3 })
    ine = 1 + match e { E::A => 1, E::A | E::B => 2, E::C => 3 }
    bo  = match b { true => 1, true | false => 2, _ => 3 }
    sa  = match s { 0 | 0 => 1, _ => 3 }
    sg  = match n { -1 => 1, -1 | 3 => 2, _ => 3 }
    ed  = match e { E::A => 1, E::B => 2, E::A | E::C => 3 }
}
"#;

/// Değerler, ilk eşleşen kol kuralından (E: A = 0, B = 1, C = 2):
/// - "earliest values": s = 0, t = 0, e = A, b = true, n = 7 (test portuna
///   eksi işaretli literal yazılmaz; `i3`'te 111 = -1).
///   num = 1 (`0`); en = 1 (`E::A`); ch = 1 (`0 | 1`); bw = 3 (`_`);
///   ow = 1; gk: s ≠ K = 1, s ≠ 2 → 3; cn = 1 (`0` önce, `Z` = 0 sonra);
///   cw: s ≠ 1, s ≠ 2 → 3; fv = 1; sq = 1, sqe = 1 (kenardan sonra);
///   cs = 1; ce = 1; ne: s = 0 → iç match, t = 0 → 1; inn = ~1 = 254;
///   ine = 1 + 1 = 2; bo = 1 (`true`); sa = 1; sg = 1 (`-1`); ed = 1.
/// - "second values": s = 1, t = 1, e = B, b = false, n = 3.
///   num = 2 (1 yalnız `0 | 1`'de); en = 2; ch = 1 (`0 | 1` önce);
///   bw = 1; ow = 2; gk = 1 (`K`); cn = 2; cw = 1 (`ONE`); fv = 2;
///   sq = 2; sqe = 2; cs = 2; ce = 2; ne = 4 (s = 1, dış `0 | 1`);
///   inn = ~2 = 253; ine = 3; bo = 2 (`false` yalnız ikinci kolda);
///   sa = 3; sg = 2 (`3` yalnız ikinci kolda); ed = 2.
/// - "third values": s = 2, t = 1, e = C, n = 0.
///   num = 3; en = 3; ch = 2 (`1 | 2`; `0 | 2` ölü); bw = 2; ow = 2;
///   gk = 2 (`K | 2`); cn = 3; cw = 2 (`0x1 | 2`); fv = 3; sq = 3;
///   sqe = 3; cs = 3; ce = 3 (`E::A | E::C`); ne = 5; inn = ~3 = 252;
///   ine = 4; sa = 3; sg = 3 (`_`); ed = 3.
/// - "register holds": s = 1 bir kenar (r = 2), sonra s = 3: `3 => { }`
///   register'ı tutar, sq = 2. s = 3'te num = 3, ch = 4 (`_`), bw = 3,
///   gk = 3, cw = 3, ne = 5.
/// - "invalid enum code": e = 3 (E'nin 2 bitinde geçersiz kod; test
///   portuna tamsayı yazılabilir, ADR-0074). `_`'sız kapsayıcı enum
///   match'inde son adlı kol geçersiz kodu alır: en = 3, ine = 4,
///   sqe = 3, ce = 3, ed = 3.
const TESTS: &str = r#"
test "earliest values" {
    let dut = W { };
    dut.s = 0;
    dut.t = 0;
    dut.e = E::A;
    dut.b = true;
    dut.n = 7;
    step(1);
    assert_eq(dut.num, 1);
    assert_eq(dut.en, 1);
    assert_eq(dut.ch, 1);
    assert_eq(dut.bw, 3);
    assert_eq(dut.ow, 1);
    assert_eq(dut.gk, 3);
    assert_eq(dut.cn, 1);
    assert_eq(dut.cw, 3);
    assert_eq(dut.fv, 1);
    assert_eq(dut.sq, 1);
    assert_eq(dut.sqe, 1);
    assert_eq(dut.cs, 1);
    assert_eq(dut.ce, 1);
    assert_eq(dut.ne, 1);
    assert_eq(dut.inn, 254);
    assert_eq(dut.ine, 2);
    assert_eq(dut.bo, 1);
    assert_eq(dut.sa, 1);
    assert_eq(dut.sg, 1);
    assert_eq(dut.ed, 1);
}
test "second values" {
    let dut = W { };
    dut.s = 1;
    dut.t = 1;
    dut.e = E::B;
    dut.b = false;
    dut.n = 3;
    step(1);
    assert_eq(dut.num, 2);
    assert_eq(dut.en, 2);
    assert_eq(dut.ch, 1);
    assert_eq(dut.bw, 1);
    assert_eq(dut.ow, 2);
    assert_eq(dut.gk, 1);
    assert_eq(dut.cn, 2);
    assert_eq(dut.cw, 1);
    assert_eq(dut.fv, 2);
    assert_eq(dut.sq, 2);
    assert_eq(dut.sqe, 2);
    assert_eq(dut.cs, 2);
    assert_eq(dut.ce, 2);
    assert_eq(dut.ne, 4);
    assert_eq(dut.inn, 253);
    assert_eq(dut.ine, 3);
    assert_eq(dut.bo, 2);
    assert_eq(dut.sa, 3);
    assert_eq(dut.sg, 2);
    assert_eq(dut.ed, 2);
}
test "third values" {
    let dut = W { };
    dut.s = 2;
    dut.t = 1;
    dut.e = E::C;
    dut.n = 0;
    step(1);
    assert_eq(dut.num, 3);
    assert_eq(dut.en, 3);
    assert_eq(dut.ch, 2);
    assert_eq(dut.bw, 2);
    assert_eq(dut.ow, 2);
    assert_eq(dut.gk, 2);
    assert_eq(dut.cn, 3);
    assert_eq(dut.cw, 2);
    assert_eq(dut.fv, 3);
    assert_eq(dut.sq, 3);
    assert_eq(dut.sqe, 3);
    assert_eq(dut.cs, 3);
    assert_eq(dut.ce, 3);
    assert_eq(dut.ne, 5);
    assert_eq(dut.inn, 252);
    assert_eq(dut.ine, 4);
    assert_eq(dut.sa, 3);
    assert_eq(dut.sg, 3);
    assert_eq(dut.ed, 3);
}
test "register holds" {
    let dut = W { };
    dut.s = 1;
    step(1);
    assert_eq(dut.sq, 2);
    dut.s = 3;
    step(1);
    assert_eq(dut.sq, 2);
    assert_eq(dut.num, 3);
    assert_eq(dut.ch, 4);
    assert_eq(dut.bw, 3);
    assert_eq(dut.gk, 3);
    assert_eq(dut.cw, 3);
    assert_eq(dut.ne, 5);
}
test "invalid enum code" {
    let dut = W { };
    dut.e = 3;
    step(1);
    assert_eq(dut.en, 3);
    assert_eq(dut.ine, 4);
    assert_eq(dut.sqe, 3);
    assert_eq(dut.ce, 3);
    assert_eq(dut.ed, 3);
}
"#;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-match-overlap-{tag}-{}", std::process::id()));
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

/// Tasarımın SV'si Verilator `--lint-only -Wall`'dan bulgusuz geçer.
/// Düzeltmeden önce num, en, ch, bw, gk, cn, cw, fv, sq, sqe, cs, ne, bo
/// ve sg CASEOVERLAP alıyordu.
#[test]
fn partly_overlapping_arms_lint_clean() {
    let Some(verilator) = tools::require(tools::Tool::Verilator) else {
        return;
    };
    let dir = temp_dir("lint");
    std::fs::write(dir.join("case.volt"), DESIGN).expect("yaz");
    let out = volt(&dir, &["build", "--target-dir", "out", "case.volt"]);
    assert!(out.status.success(), "{}", text_of(&out));

    let lint = Command::new(&verilator)
        .args([
            "--lint-only",
            "-Wall",
            "--top-module",
            "W",
            "W.sv",
            "G_1.sv",
        ])
        .current_dir(dir.join("out/rtl"))
        .output()
        .expect("verilator çalışmalı");
    let lint_text = text_of(&lint);
    eprintln!("--- verilator --lint-only -Wall (match_overlap_labels_tests::lint)\n{lint_text}");
    // 5.05x `--lint-only`'de de "Verilation Report" özeti basar; ölçüt
    // uyarı/hata satırı olmaması.
    let findings = lint_text.lines().filter(|l| l.starts_with('%')).count();
    assert!(lint.status.success() && findings == 0, "{lint_text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Biçimlerin değeri, register'ın tutulması ve geçersiz enum kodu dahil,
/// ilk eşleşen kol kuralından elle hesaplananla aynıdır (`volt test`,
/// Verilator).
#[test]
fn partly_overlapping_arms_take_the_first_match() {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("sim");
    std::fs::write(dir.join("case.volt"), format!("{DESIGN}{TESTS}")).expect("yaz");
    let out = volt(&dir, &["test", "case.volt", "--target-dir", "build"]);
    let text = text_of(&out);
    // CI günlüğünde testin Verilator'da koştuğu görünsün (atlanan test de
    // "ok" yazar).
    eprintln!("--- volt test (match_overlap_labels_tests::sim)\n{text}");
    assert!(out.status.success(), "{text}");
    assert!(text.contains("5 passed; 0 failed"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `volt check --format json`: tek tanı, üç kollu zincirin bütünüyle
/// kapsanan `0 | 2` kolunun W2014'ü, desen konumunda. Kısmen örtüşen
/// kollar uyarı almaz (ADR-0075 §5); düzeltme bunu değiştirmez.
#[test]
fn only_the_wholly_covered_arm_is_w2014() {
    let dir = temp_dir("check");
    std::fs::write(dir.join("case.volt"), DESIGN).expect("yaz");
    let out = volt(&dir, &["check", "--format", "json", "case.volt"]);
    let _ = std::fs::remove_dir_all(&dir);
    let json: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("JSON değil ({e}): {}", text_of(&out)));
    let found: Vec<(String, u64)> = json["diagnostics"]
        .as_array()
        .expect("diagnostics dizisi")
        .iter()
        .map(|d| {
            let start = d["spans"]
                .as_array()
                .and_then(|s| s.iter().find(|s| s["primary"] == true))
                .and_then(|s| s["start"]["byte"].as_u64())
                .expect("birincil konum");
            (d["code"].as_str().unwrap_or_default().to_string(), start)
        })
        .collect();
    let at = DESIGN.find("0 | 2 => 3").expect("kol") as u64;
    assert_eq!(found, [("W2014".to_string(), at)]);
}
