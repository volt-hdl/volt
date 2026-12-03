//! Volt.toml geçidi (ADR-0160 §2, ADR-0161): projeyi okuyan her komut
//! (`check`, `build`, `run`, `verify`, `test`, dosya kipi dahil) Volt.toml'u
//! tek okuyucuyla okur; okunamayan dosya çıkış kodu 4 ile durdurur
//! (cli-contract §2). Yalnız `[ui] lang` için okuyan komutlar (`explain`,
//! `doctor`, `new`, `init`, `lsp`) buraya gelmez: onlar İngilizceye düşer
//! (`resolve_lang`).

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use volt_diagnostics::{render_human, render_plain, render_short, to_json_value, Severity};
use volt_hir::unit_load::{LookupError, Manifest, ManifestError, Problem};

use crate::OutputFormat;

/// Volt.toml hatasının çıkış kodu (cli-contract §2: "Yapılandırma hatası").
pub(crate) const EXIT_CONFIG: u8 = 4;

/// `dir`'den yukarı aranan Volt.toml: yoksa `None`, okunamazsa hatası
/// basılmış çıkış kodu 4.
pub(crate) fn lookup(
    dir: &Path,
    command: &str,
    format: OutputFormat,
) -> Result<Option<Manifest>, ExitCode> {
    match Manifest::lookup(dir) {
        Ok(m) => Ok(Some(m)),
        Err(LookupError::NotFound(_)) => Ok(None),
        Err(LookupError::Invalid(e)) => Err(report(&e, command, format)),
    }
}

pub(crate) fn cwd() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// Dosya kipinde aramanın başladığı yer: dosyanın dizini (birim
/// yükleyicisiyle aynı); çıplak ad (`x.volt`) çalışma dizini.
pub(crate) fn dir_of(file: &Path) -> PathBuf {
    file.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// Hatayı basar, çıkış kodu 4'ü döndürür. Kodlu tanılar (W0025) seçilen
/// biçimde basılır (JSON: stdout'a zarf); kodsuz hatalar her biçimde
/// insan düzeninde stderr'e gider (proje kipinin öteki kullanım
/// hataları gibi).
pub(crate) fn report(err: &ManifestError, command: &str, format: OutputFormat) -> ExitCode {
    let map = err.source_map();
    for problem in &err.problems {
        match (problem, format) {
            (Problem::Diag(d), OutputFormat::Human) => eprintln!("{}", render_human(d, &map)),
            (Problem::Diag(d), OutputFormat::Short) => eprintln!("{}", render_short(d, &map)),
            (Problem::Diag(_), OutputFormat::Json) => {}
            (Problem::Plain(e), _) => eprintln!("{}", render_plain(e, &map)),
        }
    }
    if format == OutputFormat::Json {
        let diags: Vec<_> = err.diagnostics().collect();
        if !diags.is_empty() {
            let errors = diags
                .iter()
                .filter(|d| d.severity == Severity::Error)
                .count();
            let envelope = serde_json::json!({
                "version": "1",
                "command": command,
                "success": false,
                "diagnostics": diags.iter().map(|d| to_json_value(d, &map)).collect::<Vec<_>>(),
                "summary": { "errors": errors, "warnings": diags.len() - errors },
                "artifacts": Vec::<String>::new(),
                "duration_ms": STARTED.elapsed().as_millis() as u64,
            });
            println!(
                "{}",
                serde_json::to_string_pretty(&envelope).expect("JSON zarfı")
            );
        }
    }
    ExitCode::from(EXIT_CONFIG)
}

/// Komutun başlangıcı (JSON zarfının `duration_ms`'i).
static STARTED: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);

/// Sürecin başında çağrılır: süre ölçümü komutun başından başlar.
pub(crate) fn start_clock() {
    std::sync::LazyLock::force(&STARTED);
}

/// Volt.toml'daki bir yere işaret eden kodsuz hatayı (ör. var olmayan
/// `[test] paths` girdisi) basar; çıkış kodu 4.
pub(crate) fn report_at(m: &Manifest, errors: &[volt_diagnostics::PlainError]) -> ExitCode {
    for e in errors {
        eprintln!("{}", m.render_error(e));
    }
    ExitCode::from(EXIT_CONFIG)
}

/// Kodsuz hatayı konumsuz basar (`no test ran`).
pub(crate) fn print_plain(e: &volt_diagnostics::PlainError) {
    eprintln!("{}", render_plain(e, &volt_span::SourceMap::new()));
}
