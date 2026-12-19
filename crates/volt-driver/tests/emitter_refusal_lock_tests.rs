//! #422'nin bugün reddedilen 11 biçiminin tanı kilidi (ADR-0183), `volt`
//! ikilisi üzerinden.
//!
//! Tip denetimi bu biçimlerin değerini hesaplar (`clog2`, `~`, `as`);
//! SystemVerilog üreticisinin ortak değerlendiricisi katlayamaz ve girdi
//! E2005 ya da E0003 alır. Üreticinin bu biçimlere ulaşan okuma yerleri
//! (dizi uzunluğu, lvalue aralığı, sabit dizi elemanı ve elemanları, struct
//! alanı, desen, kaydırma miktarı, karşılaştırma bağlamı) değeri tip
//! denetiminin tablosundan #422'nin düzeltmesiyle aynı değişiklikte okuyacak
//! (v0.2.0, E4). O güne kadar her biçim reddedilir: bir okuma yerinin
//! geçişi bu biçimlerden birini sessizce kabul ederse bu test düşer.
//!
//! Her dosyada her `//~^ ERROR <metin>` (ya da `//~^^`, `WARN`) satırı,
//! işaretin gösterdiği satırda iletisi o metni içeren bir tanı bekler;
//! başka tanı yoktur. Kodların kümesi dosyanın baştaki `//~ <kod>`
//! satırlarıdır. #422 düzeltildiğinde bu dosyaların beklenen çıktısı
//! bilerek değişir; ADR-0183 onları listeler.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// #422'nin 11 biçimi ve kilit dosyaları (`tests/ui/fail`). Biçimlerin
/// adları `const_shadow_tests.rs`'teki `REFUSED` listesinindir.
const FORMS: [(&str, &str); 11] = [
    ("width_clog2", "4221_width_clog2_emitter_cannot_fold.volt"),
    ("width_not", "4222_width_bit_not_emitter_cannot_fold.volt"),
    ("width_cast", "4223_width_cast_emitter_cannot_fold.volt"),
    (
        "array_len",
        "4224_array_length_clog2_emitter_cannot_fold.volt",
    ),
    ("const_clog2", "4225_const_clog2_emitter_cannot_fold.volt"),
    ("const_cast", "4226_const_cast_emitter_cannot_fold.volt"),
    ("const_not", "4227_const_bit_not_emitter_cannot_fold.volt"),
    ("enum_cast", "498_enum_value_emitter_cannot_fold.volt"),
    ("leaf_clog2", "600_aggregate_const_leaf_cannot_fold.volt"),
    ("index_clog2", "4228_index_clog2_emitter_cannot_fold.volt"),
    ("shift_clog2", "4229_shift_clog2_emitter_cannot_fold.volt"),
];

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-refusal-lock-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    dir
}

/// Bir tanı ya da bir işaret: satır, önem, ileti.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Mark {
    line: u64,
    severity: String,
    text: String,
}

/// Dosyanın işaretleri: `//~^ ERROR <metin>` işaretin `^` sayısı kadar
/// üstündeki satırı gösterir (satırlar 1'den).
fn marks(src: &str) -> Vec<Mark> {
    src.lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let rest = l.trim_start().strip_prefix("//~")?;
            let up = rest.chars().take_while(|&c| c == '^').count();
            if up == 0 {
                return None;
            }
            let (kind, text) = rest[up..].trim_start().split_once(' ')?;
            let severity = match kind {
                "ERROR" => "error",
                "WARN" => "warning",
                _ => return None,
            };
            Some(Mark {
                line: (i + 1 - up) as u64,
                severity: severity.to_string(),
                text: text.trim().to_string(),
            })
        })
        .collect()
}

/// `src`'yi geçici bir dizinde `volt check --format json` ile denetler:
/// çıkış kodu, kodlar ve tanılar.
fn check(tag: &str, src: &str) -> (Option<i32>, BTreeSet<String>, Vec<Mark>) {
    let dir = temp_dir(tag);
    std::fs::write(dir.join("m.volt"), src).expect("yazılmalı");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .current_dir(&dir)
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env_remove("VOLT_MANIFEST_DIR")
        .args(["check", "--format", "json", "m.volt"])
        .output()
        .expect("volt çalışmalı");
    let _ = std::fs::remove_dir_all(&dir);
    let env: Value = serde_json::from_slice(&out.stdout).expect("json");
    let diags = env["diagnostics"].as_array().expect("tanılar");
    let codes = diags
        .iter()
        .map(|d| d["code"].as_str().unwrap_or_default().to_string())
        .collect();
    let found = diags
        .iter()
        .map(|d| Mark {
            line: d["spans"][0]["start"]["line"].as_u64().unwrap_or_default(),
            severity: d["severity"].as_str().unwrap_or_default().to_string(),
            text: d["message"].as_str().unwrap_or_default().to_string(),
        })
        .collect();
    (out.status.code(), codes, found)
}

#[test]
fn each_refused_422_form_keeps_its_diagnostic_on_its_line() {
    for (form, file) in FORMS {
        let src = std::fs::read_to_string(repo(&format!("tests/ui/fail/{file}")))
            .unwrap_or_else(|e| panic!("{file}: {e}"));
        let header: BTreeSet<String> = src
            .lines()
            .map_while(|l| l.strip_prefix("//~ "))
            .map(|c| c.trim().to_string())
            .collect();
        let mut want = marks(&src);
        assert!(!want.is_empty(), "{form}: işaret yok");
        let (exit, codes, mut found) = check(form, &src);
        assert_eq!(exit, Some(1), "{form}: hata ile bitmeli: {found:#?}");
        assert_eq!(codes, header, "{form}: kodlar");
        want.sort();
        found.sort();
        assert_eq!(found.len(), want.len(), "{form}: tanı sayısı\n{found:#?}");
        for (f, w) in found.iter().zip(&want) {
            assert!(
                f.line == w.line && f.severity == w.severity && f.text.contains(&w.text),
                "{form}: bulunan {f:?}, beklenen {w:?}\n{found:#?}"
            );
        }
    }
}

#[test]
fn the_422_lock_files_are_exactly_the_listed_ones() {
    // `tests/ui/fail`'deki #422 kilitleri (4221..4229) listededir: yeni bir
    // kilit dosyası ADR-0183'ün listesine ve bu teste birlikte girer.
    let listed: BTreeSet<&str> = FORMS
        .iter()
        .map(|&(_, f)| f)
        .filter(|f| f.starts_with("422"))
        .collect();
    let on_disk: BTreeSet<String> = std::fs::read_dir(repo("tests/ui/fail"))
        .expect("dizin")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.len() > 5 && n.starts_with("422") && n.as_bytes()[4] == b'_')
        .collect();
    let on_disk: BTreeSet<&str> = on_disk.iter().map(String::as_str).collect();
    assert_eq!(on_disk, listed);
}
