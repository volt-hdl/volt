//! `if` ifadesinin kolu hedefe itilir (#667, ADR-0177 Karar 1).
//!
//! Geniş bir hedefe yazılan `if` ya da `match` ifadesinin kolundaki sıradan
//! aritmetik hedefin genişliğinde hesaplanır (type-inference.md §4 check
//! kipi beklenen tipi dallara iter, §5 ve ADR-0041 itilen aritmetiği hedef
//! genişlikte hesaplar); Trit çarpımı kolu kendi iN'inde sarar (Karar 2,
//! ADR-0145 Karar 8). 0.1.17 `if` ifadesini bütünüyle doğal genişliğinde
//! yalıtıyordu: `if sel { a - b } else { 0 }` (a, b : u8) u12'de a = 0,
//! b = 1 için 511 veriyordu, doğrusu 4095.
//!
//! Değerler `tests/ui/pass/667_*` dosyasında elle hesaplandı (gerekçe
//! dosyadaki yorumda) ve Verilator'da okunur; en küçük biçim
//! `tests/real_bugs/667_if_arm_push.volt`'tedir (real-bug testi koşar).

mod tools;

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

const UI_PASS: &str = "667_if_arm_push_forms.volt";

fn temp_dir() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("volt-ifarm-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    dir
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `volt --lang en check --format json`: çıkış kodu ve tanı kodları.
fn check_codes(src: &str) -> (Option<i32>, Vec<String>) {
    let dir = temp_dir();
    std::fs::write(dir.join("m.volt"), src).expect("yazılmalı");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .current_dir(&dir)
        .args(["--lang", "en", "check", "--format", "json", "m.volt"])
        .output()
        .expect("volt çalışmalı");
    let _ = std::fs::remove_dir_all(&dir);
    let env: Value = serde_json::from_slice(&out.stdout).expect("json");
    let codes = env["diagnostics"]
        .as_array()
        .expect("tanılar")
        .iter()
        .map(|d| d["code"].as_str().unwrap_or_default().to_string())
        .collect();
    (out.status.code(), codes)
}

/// `volt test <name>` Verilator'da (`VOLT_TOOL_BACKEND=local`).
fn volt_test(src_dir: &str, name: &str) -> (bool, String) {
    let dir = temp_dir();
    std::fs::copy(root().join(src_dir).join(name), dir.join(name)).expect("kopya");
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
    let _ = std::fs::remove_dir_all(&dir);
    // CI günlüğünde testin Verilator'da koştuğu görünsün.
    eprintln!("--- volt test (if_arm_push_tests, {src_dir}/{name})\n{text}");
    (out.status.success(), text)
}

/// Hata yok; tek tanı, Trit çarpımı kolunun (`fm`, satır 53) W2017'si:
/// ADR-0187'nin ölçtüğü yerlerden biri, değeri v0.2.0'da değişir
/// (ADR-0192, #746).
#[test]
fn ui_pass_667_checks_clean() {
    let src =
        std::fs::read_to_string(root().join("tests/ui/pass").join(UI_PASS)).expect("okunmalı");
    assert_eq!(check_codes(&src), (Some(0), vec!["W2017".to_string()]));
}

/// Kolun her konumu tanısız derlenir: modül düzeyi, tipli `let`, `comb`,
/// `comb` içi `let`, register, port bağlama, iç içe `if`, `else if`
/// zinciri, kolu `if` olan `match`, kolu `match` olan `if`; kolu hedeften
/// dar (u4), eşit (u9) ve geniş (u12) hedef.
#[test]
fn an_if_arm_compiles_in_every_position() {
    for (ty, value) in [
        ("u12", "if sel { a - b } else { 0 }"),
        ("u12", "if sel { a - 1 } else { 0 }"),
        ("u12", "if sel { if s2 { a - b } else { 0 } } else { 0 }"),
        ("u12", "if !sel { 0 } else if s2 { a - b } else { 1 }"),
        (
            "u12",
            "match s2 { true => if sel { a - b } else { 0 }, _ => 0 }",
        ),
        (
            "u12",
            "if sel { match s2 { true => a - b, _ => 0 } } else { 0 }",
        ),
        ("u12", "if sel { a - b } else { e }"),
        ("u9", "if sel { a - b } else { 0 }"),
        ("u8", "if sel { a - b } else { 0 }"),
    ] {
        let src = format!(
            "module C {{\n    in  p : {ty}\n    out o : {ty}\n    o = p\n}}\n\
             module M {{\n    in  clk : clock\n    in  a : u8\n    in  b : u8\n    in  e : u4\n    \
             in  sel : bool\n    in  s2 : bool\n    \
             out y : {ty}\n    out yl : {ty}\n    out yc : {ty}\n    out ycl : {ty}\n    \
             out yr : {ty}\n    out yp : {ty}\n    out ze : u4\n    out zs : bool\n    out zb : u8\n    \
             ze = e\n    zs = s2\n    zb = b\n    \
             y = {value}\n    let q : {ty} = {value}\n    yl = q\n    \
             comb {{\n        yc = {value}\n    }}\n    \
             comb {{\n        let w : {ty} = {value}\n        ycl = w\n    }}\n    \
             reg r : {ty} = 0\n    on clk {{\n        r <= {value}\n    }}\n    yr = r\n    \
             let c = C {{ p: {value} }}\n    yp = c.o\n}}\n"
        );
        assert_eq!(check_codes(&src), (Some(0), Vec::new()), "{src}");
    }
}

/// Elle hesaplanan değerler (`tests/ui/pass/667_*`'deki yorum): itilen kol
/// 4095, u8'e itilen kol 255, Trit çarpımı kolu 3968, kaydırma kolu 240,
/// işlenen, `as` kaynağı ve tipsiz `let` olan `if` 511.
#[test]
fn ui_pass_667_reads_the_values_computed_by_hand_in_verilator() {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let (ok, text) = volt_test("tests/ui/pass", UI_PASS);
    assert!(ok, "{text}");
    assert!(text.contains("1 passed; 0 failed"), "{text}");
}
