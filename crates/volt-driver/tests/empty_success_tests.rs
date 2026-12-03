//! "Boş küme başarı" kalıbının tuzağı (ADR-0160 §8).
//!
//! Hiç test koşmayan `volt test` "test result: ok" diyor ve 0 ile
//! çıkıyordu (#538): bulunan iş sayısı 0 iken başarı. Asıl kapı davranış
//! matrisidir (`fail_closed_tests.rs`): "hiçbir şey" girdilerinde her
//! komutun sonucunu sınar. Bu tarama yalnız yardımcı bir tuzaktır: aynı
//! biçimde yazılmış yeni bir dalı yakalar, başka biçimde yazılmışı görmez.
//!
//! Kural: `crates/volt-driver/src/**/*.rs`'de koşulu bir boşluk denetimi
//! (`== 0`, `.is_empty()`) olan bir `if` ile, onu izleyen altı satır içinde
//! bir başarı ifadesi (`ExitCode::SUCCESS`, `"test result: ok`) birlikte
//! geçiyorsa (dosya, fonksiyon) [`ALLOWED_EMPTY_SUCCESS`]'te, nedeniyle
//! durur. Listede olmayan yeni bir yer ya da artık eşleşmeyen bir girdi
//! testi düşürür. Satır numarası değil, dosya ve fonksiyon eşlenir
//! (ADR-0133'teki gerekçe; `signal_class_callers_tests.rs` ile aynı
//! yöntem).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// İzinli bir eşleşme: dosya (depo köküne göre), fonksiyon ve neden.
struct Allowed {
    file: &'static str,
    function: &'static str,
    /// Neden boş kümede başarı doğru.
    reason: &'static str,
}

/// Bugünkü eşleşmeler. #538'in kendisi (`sim/test_cmd.rs`
/// `test_inner`) bu düzeltmeyle kalktı.
const ALLOWED_EMPTY_SUCCESS: &[Allowed] = &[Allowed {
    file: "crates/volt-driver/src/sim/report.rs",
    function: "summary",
    reason: "boş olan başarısızlık kümesi (düşen, koşmayan, duran test yok): başarı doğru; \
             özete en az bir test koşmuş olarak gelinir (test_cmd.rs 0 testte önce durur)",
}];

/// Kaç satır sonrasına bakılır.
const WINDOW: usize = 6;

const EMPTY_CHECKS: [&str; 2] = ["== 0", ".is_empty()"];
const SUCCESS: [&str; 2] = ["ExitCode::SUCCESS", "\"test result: ok"];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let mut entries: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Satırın yorum dışı kısmı (`//` sonrası atılır).
fn code_of(line: &str) -> &str {
    line.find("//").map_or(line, |i| &line[..i])
}

/// `fn ad` satırıysa fonksiyonun adı.
fn fn_name(line: &str) -> Option<&str> {
    let mut rest = line.trim_start();
    for prefix in ["pub(crate) ", "pub(super) ", "pub ", "const ", "async "] {
        rest = rest.strip_prefix(prefix).unwrap_or(rest);
    }
    let rest = rest.strip_prefix("fn ")?;
    let end = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    (end > 0).then(|| &rest[..end])
}

/// Bir kaynak metinde kalıbın geçtiği fonksiyonlar. `#[cfg(test)]`
/// modülü taranmaz (birim testleri başarıyı bilerek kurar).
fn matches(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    let mut current: Option<&str> = None;
    for (i, line) in lines.iter().enumerate() {
        if line.trim_start().starts_with("#[cfg(test)]") {
            break;
        }
        if let Some(name) = fn_name(line) {
            current = Some(name);
        }
        let code = code_of(line);
        let Some(cond) = code.trim_start().strip_prefix("if ") else {
            continue;
        };
        if !EMPTY_CHECKS.iter().any(|c| cond.contains(c)) {
            continue;
        }
        let window = lines.iter().skip(i).take(WINDOW + 1);
        if window
            .map(|l| code_of(l))
            .any(|l| SUCCESS.iter().any(|s| l.contains(s)))
        {
            found.push(current.unwrap_or("<fonksiyon dışı>").to_string());
        }
    }
    found
}

/// Sürücünün `src/` dosyalarındaki (dosya, fonksiyon) eşleşmeleri.
fn scan() -> BTreeSet<(String, String)> {
    let root = repo_root();
    let mut files = Vec::new();
    rust_files(&root.join("crates/volt-driver/src"), &mut files);
    assert!(
        !files.is_empty(),
        "crates/volt-driver/src altında .rs dosyası yok"
    );
    let mut found = BTreeSet::new();
    for path in files {
        let rel = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string()
            .replace('\\', "/");
        let text = std::fs::read_to_string(&path).expect("kaynak okunmalı");
        for f in matches(&text) {
            found.insert((rel.clone(), f));
        }
    }
    found
}

/// Taramanın sonucunu izin listesiyle karşılaştırır; ADR-0125 biçiminde
/// hata metni (ne oldu, neden, ne yapabilirsin).
fn verdict(found: &BTreeSet<(String, String)>, allowed: &[Allowed]) -> Result<(), String> {
    let listed: BTreeSet<(String, String)> = allowed
        .iter()
        .map(|a| (a.file.to_string(), a.function.to_string()))
        .collect();
    let mut report = String::new();
    for (file, function) in found.difference(&listed) {
        let _ = writeln!(
            report,
            "error: {file} `{function}`: a test for emptiness (`== 0`, `.is_empty()`) \
             is followed by success (`ExitCode::SUCCESS`, `test result: ok`)\n  \
             = reason: a command that found nothing to do does not report success \
             (ADR-0160); #538 was this shape\n  \
             = help: make the empty case an error with a non-zero exit code; if the empty \
             set here is a set of failures and success is right, add the place to \
             ALLOWED_EMPTY_SUCCESS with the reason"
        );
    }
    for (file, function) in listed.difference(found) {
        let _ = writeln!(
            report,
            "error: ALLOWED_EMPTY_SUCCESS lists {file} `{function}`, which no longer matches\n  \
             = reason: a stale entry would let a new match in the same function pass unseen\n  \
             = help: remove the entry"
        );
    }
    if report.is_empty() {
        Ok(())
    } else {
        Err(report)
    }
}

#[test]
fn every_empty_set_success_in_the_driver_is_on_the_allowlist() {
    if let Err(report) = verdict(&scan(), ALLOWED_EMPTY_SUCCESS) {
        panic!("{report}");
    }
}

#[test]
fn the_scanner_finds_the_538_shape_and_ignores_comments_and_tests() {
    // #538'in main'deki biçimi (sim/test_cmd.rs, 0.1.11).
    let before = r#"
fn test_inner(filter: Option<&str>) -> Result<ExitCode, ExitCode> {
    println!("running {total} tests");
    if total == 0 {
        println!("\ntest result: ok. 0 passed; 0 failed");
        return Ok(ExitCode::SUCCESS);
    }
}
"#;
    assert_eq!(matches(before), ["test_inner"]);
    // Düzeltilmiş biçim: boş küme hatadır.
    let after = r#"
fn test_inner(filter: Option<&str>) -> Result<ExitCode, ExitCode> {
    if total == 0 {
        print_plain(&no_test_ran());
        return Err(ExitCode::from(2));
    }
}
"#;
    assert!(matches(after).is_empty());
    // Yorumdaki kalıp ve test modülü sayılmaz.
    let ignored = r#"
fn f() {
    // if n == 0 { return ExitCode::SUCCESS; }
}
#[cfg(test)]
mod tests {
    fn g() {
        if v.is_empty() {
            return ExitCode::SUCCESS;
        }
    }
}
"#;
    assert!(matches(ignored).is_empty());
    // Pencerenin dışındaki başarı sayılmaz.
    let far = "fn h() {\n    if v.is_empty() {\n\n\n\n\n\n\n        return ExitCode::SUCCESS;\n    }\n}\n";
    assert!(matches(far).is_empty());
}

#[test]
fn a_new_match_or_a_stale_entry_fails_with_what_why_and_how() {
    let found: BTreeSet<(String, String)> =
        [("crates/volt-driver/src/x.rs".to_string(), "run".to_string())].into();
    let stale = [Allowed {
        file: "crates/volt-driver/src/y.rs",
        function: "gone",
        reason: "test",
    }];
    let report = verdict(&found, &stale).expect_err("iki hata");
    assert!(
        report.contains("error: crates/volt-driver/src/x.rs `run`"),
        "{report}"
    );
    assert!(
        report.contains("ALLOWED_EMPTY_SUCCESS lists crates/volt-driver/src/y.rs `gone`"),
        "{report}"
    );
    assert_eq!(report.matches("= reason:").count(), 2, "{report}");
    assert_eq!(report.matches("= help:").count(), 2, "{report}");
    let ok = [Allowed {
        file: "crates/volt-driver/src/x.rs",
        function: "run",
        reason: "test",
    }];
    assert!(verdict(&found, &ok).is_ok());
    assert!(!ok[0].reason.is_empty());
}
