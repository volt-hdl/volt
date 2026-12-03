//! Volt.toml okuyucusunun hata metinleri (ADR-0161; #538, #222).
//!
//! Okunamayan bir Volt.toml'un iletisi, nedeni ve yardım satırı
//! kullanıcıya görünür (ADR-0109 §4: tanı metni gözlenebilir çıktıdır).
//! Buradaki testler, PR #553'ün mutasyon kapısında hiçbir testin
//! yakalamadığı metinleri sınar: `ManifestError::render`, okunamayan
//! dosyanın nedeni, UTF-16 sezgisinin sınırı, `paths` ile `top`'un ayrı
//! yardım satırları ve W0025'in okunan bölümler listesi.

use std::path::{Path, PathBuf};

use volt_hir::unit_load::{Manifest, ManifestError};

fn parse_err(text: &str) -> ManifestError {
    Manifest::parse(PathBuf::from("/p"), text).expect_err("Volt.toml hatası beklenir")
}

/// Tek kodsuz hatanın (ileti, neden, yardım) üçlüsü.
fn plain(e: &ManifestError) -> (String, String, String) {
    let errors: Vec<_> = e.plain_errors().collect();
    assert_eq!(errors.len(), 1, "tek kodsuz hata beklenir: {}", e.render());
    let p = errors[0];
    (
        p.message.clone(),
        p.reason.clone().unwrap_or_default(),
        p.help.clone(),
    )
}

/// Testin kendi dizini; düşse de silinir.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir =
            std::env::temp_dir().join(format!("volt-manifest-text-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dizin");
        Dir(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `bytes`'ı Volt.toml olarak yazıp okur; okunamamalı.
fn load_bytes(name: &str, bytes: &[u8]) -> ManifestError {
    let dir = Dir::new(name);
    std::fs::write(dir.path().join("Volt.toml"), bytes).expect("Volt.toml");
    Manifest::load(dir.path().to_path_buf()).expect_err("okunamamalı")
}

const CANNOT_READ: &str = "Volt does not guess settings from a file it cannot read";

#[test]
fn render_shows_every_problem_with_its_location() {
    let e = parse_err("[package]\nname = 5\nscr = \"rtl\"\n");
    let text = e.render();
    for want in [
        "error: 'name' in [package] of Volt.toml must be a string, not an integer",
        "Volt.toml:2:8",
        "error[W0025]: unknown key 'scr' in [package] of Volt.toml",
        "did you mean 'src'?",
    ] {
        assert!(text.contains(want), "`{want}` yok:\n{text}");
    }
}

#[test]
fn a_file_that_is_not_toml_says_volt_does_not_guess() {
    let (message, reason, _) = plain(&parse_err("this is { not toml\n"));
    assert!(
        message.starts_with("Volt.toml is not valid TOML: "),
        "{message}"
    );
    assert_eq!(reason, CANNOT_READ);
}

#[test]
fn a_volt_toml_that_cannot_be_opened_says_volt_does_not_guess() {
    // Volt.toml adında bir dizin: dosya olarak açılamaz (her platformda).
    let dir = Dir::new("unreadable");
    std::fs::create_dir_all(dir.path().join("Volt.toml")).expect("dizin");
    let e = Manifest::load(dir.path().to_path_buf()).expect_err("okunamamalı");
    let (message, reason, help) = plain(&e);
    // İleti dosyanın yolunu çalışma dizinine göre gösterir.
    assert!(
        message.starts_with("cannot read ") && message.contains("Volt.toml: "),
        "{message}"
    );
    assert_eq!(reason, CANNOT_READ);
    assert_eq!(
        help,
        "check that the file can be opened (its permissions), then run the command again"
    );
}

const UTF16: &str = "Volt.toml is not UTF-8 text (it is saved as UTF-16)";
const NOT_UTF8: &str = "Volt.toml is not UTF-8 text (it has bytes that are not UTF-8)";

/// UTF-8 olmayan dosyada UTF-16 sezgisi: bayt çiftlerinin yarısından
/// çoğunda sıfır varsa UTF-16 (manifest.rs `looks_like_utf16`). Her
/// dosyada 0xFF var: UTF-8 değildir, sezgiye gelir.
#[test]
fn utf16_is_told_apart_from_other_bytes_at_half_of_the_pairs() {
    let cases: [(&str, &[u8], &str); 5] = [
        // Hiç sıfır yok, tek çift: 0 > 1 değil.
        ("no_zero", &[0xFF, b'a'], NOT_UTF8),
        // Eşikte: 2 çiftin 1'inde sıfır, 1 * 2 > 2 değil.
        ("half", &[b'a', 0, 0xFF, b'b'], NOT_UTF8),
        // Eşiğin bir altı: 3 çiftin 1'inde sıfır, 2 > 3 değil.
        ("below_half", &[b'a', 0, 0xFF, b'b', b'c', b'd'], NOT_UTF8),
        // Eşiğin bir üstü: 3 çiftin 2'sinde sıfır, 4 > 3.
        ("above_half", &[b'a', 0, b'b', 0, 0xFF, b'c'], UTF16),
        // Bütün çiftlerde sıfır (BOM'suz UTF-16LE ve bozuk bir bayt).
        ("all_pairs", &[b'[', 0, b'p', 0, 0xFF, 0], UTF16),
    ];
    let mut wrong = Vec::new();
    for (name, bytes, want) in cases {
        let (message, _, _) = plain(&load_bytes(name, bytes));
        // İleti dosyanın yolunu çalışma dizinine göre gösterir.
        if !message.ends_with(want) {
            wrong.push(format!("{name}: {message}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn an_empty_string_in_paths_and_in_top_gets_its_own_help() {
    let (message, reason, help) = plain(&parse_err("[test]\npaths = [\"\"]\n"));
    assert_eq!(
        message,
        "'paths' in [test] of Volt.toml has an empty string"
    );
    assert_eq!(reason, "an empty path names no file or folder");
    assert_eq!(
        help,
        "write \".\" for the folder of Volt.toml, or the folder that holds the tests"
    );

    let (message, reason, help) = plain(&parse_err("[package]\ntop = \"\"\n"));
    assert_eq!(
        message,
        "'top' in [package] of Volt.toml has an empty string"
    );
    assert_eq!(reason, "an empty name names no module");
    assert_eq!(
        help,
        "write the name of the top module, or remove the line to let Volt find it"
    );
}

#[test]
fn a_wrong_item_in_paths_and_in_top_gets_its_own_example() {
    let (message, _, help) = plain(&parse_err("[test]\npaths = [\"tests\", 5]\n"));
    assert_eq!(
        message,
        "'paths' in [test] of Volt.toml must be a list of strings; this item is an integer"
    );
    assert_eq!(help, "write it as paths = [\"tests\"]");

    let (message, _, help) = plain(&parse_err("[package]\ntop = [\"A\", 5]\n"));
    assert_eq!(
        message,
        "'top' in [package] of Volt.toml must be a list of strings; this item is an integer"
    );
    assert_eq!(help, "write it as top = [\"A\", \"B\"]");
}

#[test]
fn an_empty_list_in_paths_and_in_top_gets_its_own_reason() {
    let (message, reason, help) = plain(&parse_err("[test]\npaths = []\n"));
    assert_eq!(message, "'paths' in [test] of Volt.toml is an empty list");
    assert_eq!(reason, "volt test would run no test");
    assert_eq!(
        help,
        "list the folders that hold the tests, paths = [\"tests\"], or remove the line to search the whole project"
    );

    let (message, reason, help) = plain(&parse_err("[package]\ntop = []\n"));
    assert_eq!(message, "'top' in [package] of Volt.toml is an empty list");
    assert_eq!(
        reason,
        "an empty list names no top module, and Volt does not choose one without a word"
    );
    assert_eq!(
        help,
        "name the top module, top = \"Top\", or remove the line to let Volt find the module that no other module instantiates"
    );
}

/// W0025'in notu Volt'un okuduğu bölümleri sayar: bilinmeyen bölüm,
/// paket yönetimi bölümü ve bölüm dışındaki anahtar (manifest_lint.rs
/// `sections_text`).
#[test]
fn w0025_names_the_sections_volt_reads() {
    const SECTIONS: &str = "[package], [test], [lint] and [ui]";
    for (text, note) in [
        (
            "[tset]\npaths = [\"tests\"]\n",
            format!("Volt reads {SECTIONS}; "),
        ),
        (
            "[dependencies]\nuart = \"1.0\"\n",
            format!("Volt reads {SECTIONS}; "),
        ),
        (
            "edition = \"2026\"\n",
            format!("Volt reads keys only inside {SECTIONS}"),
        ),
    ] {
        let e = parse_err(text);
        let notes: Vec<String> = e
            .diagnostics()
            .flat_map(|d| d.notes.iter().map(|n| n.text.clone()))
            .collect();
        assert!(
            notes.iter().any(|n| n.starts_with(&note)),
            "`{note}` notu yok ({text:?}): {notes:#?}"
        );
    }
}
