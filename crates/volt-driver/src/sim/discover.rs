//! Test dosyası keşfi (ADR-0089): `volt test` ve argümansız `volt check`
//! aynı dosyaları, aynı yollarla görür (`discover_test_files`).
//!
//! * Proje (Volt.toml, ADR-0061 araması) varsa **proje kökünden
//!   özyinelemeli**: `*_test.volt` her alt dizinde bulunur; `[test] paths`
//!   verilmişse yalnız o dizinler (kökten göreli) taranır.
//! * Proje yoksa eski davranış: yalnız çalışma dizini (özyinelemesiz).
//!
//! Atlanan dizinler: `.` ile başlayanlar (`.git`), `build` ve `target`
//! (her düzeyde — derleme çıktısı), kendi `Volt.toml`'u olan alt dizinler
//! (iç içe başka proje), kökteki `.gitignore`'un düz dizin girdileri
//! (`build/`, `/out`, `vendor`; joker ve `!` içeren satırlar yok sayılır).
//! Sembolik bağlantılar izlenmez (döngü yok).

use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use volt_diagnostics::{lstr, LabeledSpan, PlainError};
use volt_hir::unit_load::{LookupError, Manifest, TestPath};

/// Keşfin dosya süzgeci.
type Keep<'a> = &'a dyn Fn(&Path) -> bool;

/// Özyineleme sınırı: bundan derin dizin taranmaz (patolojik ağaçlar).
const MAX_DEPTH: usize = 32;

/// Keşfin taradığı yer: "hiç test koşmadı" iletisi onu adlandırır.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Scope {
    /// Projesiz: çalışma dizini.
    Folder,
    /// Bütün proje (`[test] paths` yok).
    Project,
    /// `[test] paths`'in yolları, yazıldığı gibi.
    Paths(Vec<String>),
}

/// Keşfin sonucu.
#[derive(Debug)]
pub(crate) struct Discovery {
    /// Test dosyaları, çalışma dizinine göre yollarla (`a_test.volt`,
    /// `sim/b_test.volt`, `../c_test.volt`; `./` öneki yok), sıralı.
    pub files: Vec<PathBuf>,
    pub scope: Scope,
}

/// `volt test` ve argümansız `volt check` için tek keşif. Okunamayan
/// Volt.toml ya da var olmayan / test dosyası olmayan `[test] paths`
/// girdisi çıkış kodu 4'tür (ADR-0160 §2, ADR-0161): eksik bir yol hiçbir
/// testi sessizce düşürmez.
pub(crate) fn discover_test_files() -> Result<Discovery, ExitCode> {
    let cwd = crate::manifest_gate::cwd();
    match Manifest::lookup(&cwd) {
        Ok(m) => project_test_files(&m, &cwd),
        Err(LookupError::NotFound(_)) => Ok(Discovery {
            files: flat_test_files(Path::new(".")),
            scope: Scope::Folder,
        }),
        Err(LookupError::Invalid(e)) => Err(crate::manifest_gate::report(
            &e,
            "test",
            crate::OutputFormat::Human,
        )),
    }
}

/// Tek dizindeki `*_test.volt` dosyaları (özyinelemesiz, eski kural);
/// yollar dizine göreli (`a_test.volt`).
fn flat_test_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_file() && is_test_file(&e.path()))
        .map(|e| PathBuf::from(e.file_name()))
        .collect();
    files.sort();
    files
}

/// `*_test.volt` mı? Kural volt-hir'de: `check`, `test` ve editör aynı ad
/// kuralını kullanır.
pub(crate) fn is_test_file(p: &Path) -> bool {
    volt_hir::unit_load::is_test_file_name(p)
}

/// Projenin test dosyaları: kök (ya da `[test] paths`) altında
/// özyinelemeli; yollar `cwd`'ye göreli.
fn project_test_files(m: &Manifest, cwd: &Path) -> Result<Discovery, ExitCode> {
    let Some(paths) = &m.test_paths else {
        return Ok(Discovery {
            files: project_files(&m.root, cwd, &[PathBuf::new()], &is_test_file),
            scope: Scope::Project,
        });
    };
    let errors: Vec<PlainError> = paths.iter().filter_map(|p| path_error(m, p)).collect();
    if !errors.is_empty() {
        return Err(crate::manifest_gate::report_at(m, &errors));
    }
    let starts: Vec<PathBuf> = paths.iter().map(|p| p.path.clone()).collect();
    Ok(Discovery {
        files: project_files(&m.root, cwd, &starts, &is_test_file),
        scope: Scope::Paths(
            paths
                .iter()
                .map(|p| p.path.to_string_lossy().into_owned())
                .collect(),
        ),
    })
}

/// `[test] paths` girdisi kullanılamıyorsa hatası: var olmayan yol ya da
/// adı `_test.volt` ile bitmeyen dosya (ikisi de hiçbir test vermezdi).
fn path_error(m: &Manifest, p: &TestPath) -> Option<PlainError> {
    let full = m.root.join(&p.path);
    let shown = p.path.to_string_lossy();
    let at = |label: String| Some(LabeledSpan::primary(Manifest::span(&p.span), label));
    if full.is_dir() || (full.is_file() && is_test_file(&full)) {
        return None;
    }
    if full.is_file() {
        return Some(PlainError {
            message: lstr!(
                en: "'{shown}' in [test] paths of Volt.toml is a file whose name does not end in _test.volt";
                tr: "Volt.toml'un [test] paths listesindeki '{shown}', adı _test.volt ile bitmeyen bir dosya"
            ),
            at: at(lstr!(en: "not a test file"; tr: "test dosyası değil")),
            reason: Some(lstr!(
                en: "volt test runs the test blocks of *_test.volt files only, so this path would give no test";
                tr: "volt test yalnız *_test.volt dosyalarının test bloklarını koşar; bu yol hiçbir test vermezdi"
            )),
            help: lstr!(
                en: "name the folder that holds the tests, or a *_test.volt file";
                tr: "testleri tutan klasörü ya da bir *_test.volt dosyasını yazın"
            ),
        });
    }
    Some(PlainError {
        message: lstr!(
            en: "'{shown}' in [test] paths of Volt.toml does not exist";
            tr: "Volt.toml'un [test] paths listesindeki '{shown}' yok"
        ),
        at: at(lstr!(
            en: "no file or folder by this name next to Volt.toml";
            tr: "Volt.toml'un yanında bu adla dosya ya da klasör yok"
        )),
        reason: Some(lstr!(
            en: "a test under a path that does not exist would not run, and its failure would go unreported";
            tr: "var olmayan bir yolun altındaki test koşmaz ve düşmesi bildirilmezdi"
        )),
        help: lstr!(
            en: "correct the path (it is relative to the folder of Volt.toml), or remove it from the list";
            tr: "yolu düzeltin (Volt.toml'un klasörüne göredir) ya da listeden silin"
        ),
    })
}

/// Proje kökünden göreli `starts` altında `keep`'i sağlayan dosyalar —
/// test keşfiyle aynı atlama kuralları (ADR-0089); proje kipi kaynakları
/// ve `volt test --watch` de bunu kullanır (ADR-0095). Yollar `cwd`'ye
/// göreli (`./` öneki yok), sıralı, tekil.
pub(crate) fn project_files(
    root: &Path,
    cwd: &Path,
    starts: &[PathBuf],
    keep: &dyn Fn(&Path) -> bool,
) -> Vec<PathBuf> {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let ignored = gitignored_dirs(&root);
    let mut found = Vec::new();
    // `src = "."` gibi `.` parçaları yola sızmasın (`./counter.volt`).
    let starts = starts.iter().map(|p| {
        root.join(p)
            .components()
            .filter(|c| !matches!(c, Component::CurDir))
            .collect::<PathBuf>()
    });
    for start in starts {
        if start.is_file() {
            if keep(&start) {
                found.push(start);
            }
            continue;
        }
        walk(&root, &start, (&ignored, keep), 0, &mut found);
    }
    found.sort();
    found.dedup();
    let cwd = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
    found.iter().map(|f| relative_to(f, &cwd)).collect()
}

fn walk(
    root: &Path,
    dir: &Path,
    (ignored, keep): (&[Ignore], Keep<'_>),
    depth: usize,
    out: &mut Vec<PathBuf>,
) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_file() {
            if keep(&path) {
                out.push(path);
            }
        } else if kind.is_dir() && !skip_dir(root, &path, ignored) {
            walk(root, &path, (ignored, keep), depth + 1, out);
        }
    }
}

/// Taranmayan dizin mi? (gizli, derleme çıktısı, iç içe proje, .gitignore)
fn skip_dir(root: &Path, dir: &Path, ignored: &[Ignore]) -> bool {
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if name.starts_with('.') || name == "build" || name == "target" {
        return true;
    }
    if dir.join(volt_hir::MANIFEST_FILE).is_file() {
        return true;
    }
    let rel = dir.strip_prefix(root).unwrap_or(dir);
    ignored.iter().any(|ig| ig.matches(rel))
}

/// Kökteki `.gitignore`'un düz dizin girdisi.
#[derive(Debug, PartialEq, Eq)]
enum Ignore {
    /// `/out`, `docs/gen` — kökten göreli tam yol.
    Anchored(PathBuf),
    /// `vendor` — her düzeydeki aynı adlı dizin.
    Name(String),
}

impl Ignore {
    fn matches(&self, rel: &Path) -> bool {
        match self {
            Ignore::Anchored(p) => rel == p,
            Ignore::Name(n) => rel.file_name().is_some_and(|f| f.to_string_lossy() == *n),
        }
    }
}

fn gitignored_dirs(root: &Path) -> Vec<Ignore> {
    std::fs::read_to_string(root.join(".gitignore"))
        .map(|t| parse_gitignore(&t))
        .unwrap_or_default()
}

/// Düz girdiler: yorum, olumsuzlama (`!`) ve joker (`*?[`) içeren
/// satırlar yok sayılır (git'in tam desen dili desteklenmez).
fn parse_gitignore(text: &str) -> Vec<Ignore> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('!'))
        .filter(|l| !l.contains(['*', '?', '[', '\\']))
        .filter_map(|l| {
            let anchored = l.starts_with('/') || l.trim_end_matches('/').contains('/');
            let clean = l.trim_start_matches('/').trim_end_matches('/');
            if clean.is_empty() {
                return None;
            }
            Some(if anchored {
                Ignore::Anchored(PathBuf::from(clean))
            } else {
                Ignore::Name(clean.to_string())
            })
        })
        .collect()
}

/// `path`'in `base`'e göre yolu (ikisi de mutlak): altındaysa `a/b`,
/// değilse `../a/b`. İletilerde `volt check` ile `volt test` aynı yolu
/// basar.
fn relative_to(path: &Path, base: &Path) -> PathBuf {
    let p: Vec<Component> = path.components().collect();
    let b: Vec<Component> = base.components().collect();
    let common = p.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if common == 0 {
        return path.to_path_buf();
    }
    let mut out = PathBuf::new();
    for _ in common..b.len() {
        out.push("..");
    }
    for c in &p[common..] {
        out.push(c.as_os_str());
    }
    out
}

/// Simülasyon çıktı dizini anahtarı: test dosyasının yolu, `.volt`'suz;
/// `.` atılır, `..` → `up` (aynı adlı iki alt dizin testi çakışmaz).
/// Mutlak yol yalnız dosya adını verir (önceki biçim).
pub(super) fn sim_key(file: &Path) -> PathBuf {
    let stem = file
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if file.is_absolute() {
        return PathBuf::from(stem);
    }
    let mut key = PathBuf::new();
    if let Some(parent) = file.parent() {
        for c in parent.components() {
            match c {
                Component::Normal(s) => key.push(s),
                Component::ParentDir => key.push("up"),
                _ => {}
            }
        }
    }
    key.push(stem);
    key
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gitignore_keeps_only_plain_directory_entries() {
        let ig = parse_gitignore(
            "# build output\nbuild/\n/out\ndocs/gen/\nvendor\n*.log\n!keep\nsrc/**\n",
        );
        assert_eq!(
            ig,
            [
                Ignore::Name("build".into()),
                Ignore::Anchored("out".into()),
                Ignore::Anchored("docs/gen".into()),
                Ignore::Name("vendor".into()),
            ]
        );
        assert!(Ignore::Name("vendor".into()).matches(Path::new("a/vendor")));
        assert!(!Ignore::Anchored("out".into()).matches(Path::new("a/out")));
    }

    #[test]
    fn relative_paths_walk_up_with_dotdot() {
        let root = Path::new(if cfg!(windows) { "C:\\p" } else { "/p" });
        let file = root.join("tests").join("a_test.volt");
        assert_eq!(
            relative_to(&file, root),
            Path::new("tests").join("a_test.volt")
        );
        let sub = root.join("rtl");
        assert_eq!(
            relative_to(&file, &sub),
            Path::new("..").join("tests").join("a_test.volt")
        );
    }

    #[test]
    fn sim_key_separates_same_named_tests_in_two_directories() {
        assert_eq!(
            sim_key(Path::new("./counter_test.volt")),
            Path::new("counter_test")
        );
        assert_eq!(
            sim_key(Path::new("./a/fifo_test.volt")),
            Path::new("a").join("fifo_test")
        );
        assert_ne!(
            sim_key(Path::new("./a/fifo_test.volt")),
            sim_key(Path::new("./b/fifo_test.volt"))
        );
        assert_eq!(
            sim_key(Path::new("../x/t_test.volt")),
            Path::new("up").join("x").join("t_test")
        );
    }
}
