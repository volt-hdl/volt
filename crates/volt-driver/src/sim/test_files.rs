//! `volt test` dosya seçimi: süzgeç çözümü ve kardeş (`X_test.volt` →
//! aynı dizindeki `X.volt`) dosya kuralı; tarama `discover`'da.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use volt_diagnostics::lstr;

use super::discover::Scope;

/// Test dosyaları nereden geldi: "hiç test koşmadı" iletisi onu söyler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Origin {
    /// `volt test x_test.volt`: verilen dosya.
    Given(PathBuf),
    /// Keşif (ADR-0089) ve taradığı yer.
    Found(Scope),
}

/// Filtre bir .volt dosyası mı, ad süzgeci mi? (dosyalar, ad süzgeci,
/// dosyaların kaynağı)
pub(super) fn resolve_files(
    filter: Option<&str>,
) -> Result<(Vec<PathBuf>, Option<&str>, Origin), ExitCode> {
    match filter {
        Some(f) if f.ends_with(".volt") => {
            let p = PathBuf::from(f);
            if !p.is_file() {
                eprintln!(
                    "{}",
                    lstr!(
                        en: "error: cannot read '{f}': file not found";
                        tr: "hata: '{f}' okunamadı: dosya yok"
                    )
                );
                return Err(ExitCode::from(3));
            }
            Ok((vec![p.clone()], None, Origin::Given(p)))
        }
        other => {
            let found = super::discover::discover_test_files()?;
            Ok((found.files, other, Origin::Found(found.scope)))
        }
    }
}

/// `X_test.volt` için kardeş `X.volt` yolu (varsa) — kural volt-hir'de
/// (`check`, `build` ve editör aynı kardeşi yükler).
pub(super) fn sibling_path(file: &Path) -> Option<PathBuf> {
    volt_hir::unit_load::test_sibling_path(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sibling_path_only_for_test_suffix() {
        // Kardeşi olmayan adlar: _test soneki yoksa None.
        assert!(sibling_path(Path::new("counter.volt")).is_none());
        // _test soneki var ama kardeş dosya diskte yok → None.
        assert!(sibling_path(Path::new("nonexistent_test.volt")).is_none());
    }

    #[test]
    fn sibling_path_finds_existing_sibling() {
        let dir = std::env::temp_dir().join(format!("volt-sim-build-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dizini");
        std::fs::write(dir.join("counter.volt"), "").expect("yaz");

        let found = sibling_path(&dir.join("counter_test.volt"));

        assert_eq!(found, Some(dir.join("counter.volt")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_files_missing_volt_file_is_an_error() {
        assert!(resolve_files(Some("volt-no-such-file_test.volt")).is_err());
    }

    #[test]
    fn resolve_files_treats_other_text_as_name_filter() {
        let (_, name_filter, _) = resolve_files(Some("uart")).expect("süzgeç");
        assert_eq!(name_filter, Some("uart"));
    }
}
