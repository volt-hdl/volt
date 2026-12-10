//! `bits<N>` ve `bool` sınananda değer deseninin aralığı (#630, ADR-0173).
//!
//! 0.1.15'te (main 0d649582) `bits<N>` ya da `bool` sınananın aralığına
//! sığmayan tamsayı deseni tanısız kabul ediliyor, üretici onu sınananın
//! genişliğine kesiyordu: `bits<3>` üzerinde `9` `3'h1:` yazılıyor, kol
//! bt = 1'de seçiliyordu. Değer deseni `x == P` gibi tiplenir ve
//! sınananın aralığına sığmalı (name-resolution.md §5.1, ADR-0085):
//! `bits<N>` 0..2^N − 1, `bool` 0..=1; sığmayan desen E2010.
//!
//! `tests/ui/fail/630_*` ve `630?_*` her biçimi işaretli satırında,
//! iletisiyle bekler (ileti `uN` sınanandakiyle aynı biçimde). Sığan
//! desenler `tests/ui/pass/630_bits_pattern_fits.volt`'tadır; test
//! bloklarındaki değerler desenlerden elle hesaplandı, Verilator'da koşar.

mod tools;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-bitspat-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    dir
}

/// `tests/ui/fail`'deki #630 dosyaları: `630_` ve `630<n>_` önekli.
fn fail_fixtures() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(root().join("tests/ui/fail"))
        .expect("ui/fail okunmalı")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned());
            p.extension().is_some_and(|e| e == "volt")
                && name.is_some_and(|n| {
                    n.starts_with("630_")
                        || (n.starts_with("630")
                            && n.as_bytes().get(3).is_some_and(u8::is_ascii_digit)
                            && n.as_bytes().get(4) == Some(&b'_'))
                })
        })
        .collect();
    files.sort();
    files
}

/// Bir tanı: kod, birincil satır (1'den), ileti.
fn check(file: &Path) -> (Option<i32>, Vec<(String, u64, String)>) {
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .args(["--lang", "en", "check", "--format", "json"])
        .arg(file)
        .output()
        .expect("volt çalışmalı");
    let env: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "{}: JSON değil ({e}): {}",
            file.display(),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    let diags = env["diagnostics"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|d| {
            let line = d["spans"]
                .as_array()
                .and_then(|s| s.iter().find(|s| s["primary"] == true))
                .and_then(|s| s["start"]["line"].as_u64())
                .unwrap_or(0);
            (
                d["code"].as_str().unwrap_or_default().to_string(),
                line,
                d["message"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    (out.status.code(), diags)
}

#[test]
fn every_fail_fixture_reports_e2010_on_each_marked_line() {
    // Her `//~^ ERROR <ileti>` satırının üstündeki satırda o iletiyle bir
    // tanı; başka tanı yok (uyarı da). Kodların kümesi dosyanın `//~ <kod>`
    // satırlarıdır.
    let files = fail_fixtures();
    assert_eq!(files.len(), 7, "#630 ui/fail fixture sayısı: {files:?}");
    let mut marks = 0;
    for file in &files {
        let src = std::fs::read_to_string(file).expect("okunmalı");
        let mut want: Vec<(u64, String)> = src
            .lines()
            .enumerate()
            .filter_map(|(i, l)| {
                let text = l.trim_start().strip_prefix("//~^ ERROR ")?;
                Some((i as u64, text.trim().to_string()))
            })
            .collect();
        assert!(!want.is_empty(), "{}: işaret yok", file.display());
        marks += want.len();
        let header: BTreeSet<&str> = src
            .lines()
            .map_while(|l| l.strip_prefix("//~ "))
            .map(str::trim)
            .collect();
        let (exit, diags) = check(file);
        let mut found: Vec<(u64, String)> = diags.iter().map(|(_, l, m)| (*l, m.clone())).collect();
        want.sort();
        found.sort();
        assert_eq!(found, want, "{}: {diags:#?}", file.display());
        let codes: BTreeSet<&str> = diags.iter().map(|(c, _, _)| c.as_str()).collect();
        assert_eq!(codes, header, "{}", file.display());
        assert_eq!(exit, Some(1), "{}", file.display());
    }
    assert_eq!(marks, 21, "işaretli biçim sayısı");
}

#[test]
fn ui_pass_630_is_clean() {
    let (exit, diags) = check(&root().join("tests/ui/pass/630_bits_pattern_fits.volt"));
    assert!(diags.is_empty(), "{diags:#?}");
    assert_eq!(exit, Some(0));
}

#[test]
fn ui_pass_630_takes_the_written_arm_in_verilator() {
    // Beklenen değerler dosyanın test bloklarında, desenlerden elle.
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("pass");
    let name = "630_bits_pattern_fits.volt";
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
    eprintln!("--- volt test (bits_pattern_fits_tests, ui/pass/630)\n{text}");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.status.success(), "{text}");
    assert!(text.contains("3 passed; 0 failed"), "{text}");
}
