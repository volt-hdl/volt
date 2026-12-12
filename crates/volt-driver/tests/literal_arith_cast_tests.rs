//! Literal aritmetiğinin `as`'ı (#658).
//!
//! `as`'ın kaynağı literal aritmetiği olabilir (type-inference.md §3.6):
//! değeri tam hesaplanır, tek bir soneksiz literal gibidir ve `as` o değeri
//! hedef genişlikte alır, `7 as u8` gibi; sığmayan değer alt bitlerini
//! W2010 ile tutar (ADR-0115). 0.1.17 `(3 + 4) as u8` için iki E2005
//! veriyordu ("cannot determine the width of the cast source" ve
//! "... of the literal '7'"); #652'nin döngü literali yolu yalnız döngü
//! değişkenli ağacı kapsıyordu (bakımcı kararı 2026-12-12).
//!
//! Beklenen tanılar elle yazıldı; değerler `tests/ui/pass/658_*` dosyasında
//! elle hesaplandı ve Verilator'da okunur. Genişliği gerçekten bilinmeyen
//! kaynak (veri taşıyan enum'un varyantı) E2005'ini korur
//! (`tests/fixtures/parity/p04_cast_width_unknown.volt`).

mod tools;

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

fn temp_dir() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("volt-litcast-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    dir
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `volt --lang en check --format json`: çıkış kodu ve (kod, satır,
/// ileti) üçlüleri.
fn check(src: &str) -> (Option<i32>, Vec<(String, u64, String)>) {
    let dir = temp_dir();
    std::fs::write(dir.join("m.volt"), src).expect("yazılmalı");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .current_dir(&dir)
        .args(["--lang", "en", "check", "--format", "json", "m.volt"])
        .output()
        .expect("volt çalışmalı");
    let _ = std::fs::remove_dir_all(&dir);
    let env: Value = serde_json::from_slice(&out.stdout).expect("json");
    let diags = env["diagnostics"]
        .as_array()
        .expect("tanılar")
        .iter()
        .map(|d| {
            let line = d["spans"]
                .as_array()
                .and_then(|s| s.iter().find(|s| s["primary"] == true))
                .and_then(|p| p["start"]["line"].as_u64())
                .expect("birincil etiketin satırı");
            (
                d["code"].as_str().unwrap_or_default().to_string(),
                line,
                d["message"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    (out.status.code(), diags)
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).expect("okunmalı")
}

/// Dosyanın işaretli satırları: `//~^ WARNING <ileti>` bir üstteki kod
/// satırını gösterir.
fn marked(src: &str) -> Vec<(String, u64, String)> {
    let mut out = Vec::new();
    let mut target = 0u64;
    for (i, l) in src.lines().enumerate() {
        match l.trim_start().strip_prefix("//~^ WARNING ") {
            Some(msg) => out.push(("W2010".to_string(), target, msg.trim().to_string())),
            None => target = i as u64 + 1,
        }
    }
    out
}

#[test]
fn ui_pass_658_checks_clean() {
    let (exit, diags) = check(&read("tests/ui/pass/658_literal_arith_cast.volt"));
    assert_eq!((exit, diags), (Some(0), Vec::new()));
}

#[test]
fn ui_fail_658_reports_each_marked_line_and_nothing_else() {
    let src = read("tests/ui/fail/658_literal_arith_cast_cut.volt");
    assert_eq!(src.lines().next(), Some("//~ W2010"));
    let mut want = marked(&src);
    want.sort();
    assert_eq!(want.len(), 2);
    let (exit, mut found) = check(&src);
    found.sort();
    assert_eq!(exit, Some(0), "{found:#?}");
    assert_eq!(found, want);
}

/// Literal aritmetiği `comb`, `on`, typed `let` ve işlemin işleneni olan
/// `as`'ta da tanısız derlenir.
#[test]
fn a_cast_of_literal_arithmetic_compiles_in_every_position() {
    for (tag, body) in [
        ("assign", "y = (3 + 4) as u8"),
        ("operand", "y = (3 + 4) as u8 + x"),
        ("neg-paren", "y = (-(3 + 4)) as i8 as u8"),
        ("let", "let k : u8 = (1 + 2) as u8\n    y = k"),
        ("comb", "comb {\n        y = (2 * 3 - 1) as u8\n    }"),
        (
            "comb-let",
            "comb {\n        let k : u8 = (9 % 4) as u8\n        y = k\n    }",
        ),
    ] {
        // `z = x`: giriş her biçimde okunur (W1001 yok).
        let src = format!(
            "module M {{\n    in  x : u8\n    out y : u8\n    out z : u8\n    z = x\n    {body}\n}}\n"
        );
        let (exit, diags) = check(&src);
        assert_eq!((exit, diags), (Some(0), Vec::new()), "{tag}\n{src}");
    }
    let src = "module M {\n    in  clk : clock\n    out y : u8\n    reg r : u8 = 0\n    on clk {\n        r <= (2 + 3) as u8\n    }\n    y = r\n}\n";
    assert_eq!(check(src), (Some(0), Vec::new()));
}

/// Genişliği bilinmeyen gerçek kaynak (veri taşıyan enum'un varyantı)
/// E2005'ini korur: p04 bu sondadır.
#[test]
fn p04_keeps_the_e2005_of_a_source_without_a_width() {
    let src = read("tests/fixtures/parity/p04_cast_width_unknown.volt");
    assert_eq!(src.lines().next(), Some("// parity: E2005"));
    let (exit, diags) = check(&src);
    assert_eq!(exit, Some(1), "{diags:#?}");
    let found: Vec<(&str, &str)> = diags
        .iter()
        .map(|(c, _, m)| (c.as_str(), m.as_str()))
        .collect();
    assert_eq!(
        found,
        vec![("E2005", "cannot determine the width of the cast source")]
    );
}

/// `tests/ui/pass/658`'in elle hesaplanmış değerleri Verilator'da.
#[test]
fn ui_pass_658_reads_the_values_computed_by_hand_in_verilator() {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let name = "658_literal_arith_cast.volt";
    let dir = temp_dir();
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
    let _ = std::fs::remove_dir_all(&dir);
    // CI günlüğünde testin Verilator'da koştuğu görünsün.
    eprintln!("--- volt test (literal_arith_cast_tests, ui/pass/{name})\n{text}");
    assert!(out.status.success(), "{text}");
    assert!(text.contains("1 passed; 0 failed"), "{text}");
}
