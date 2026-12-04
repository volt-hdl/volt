//! `extern module` SV kaynaklarının araca verilmesi (ADR-0076).
//!
//! `run`/`test`/`verify` örneklenen her extern'ün gövdesini ister
//! (kaynaksızsa E1012) ve `@source` dosyalarını aracın çalışma dizinine
//! kopyalayıp üretilen SV'den önce girdi yapar.

use std::path::Path;
use std::process::ExitCode;

use volt_sv_emit::SvaMode;

use crate::output::{Action, OutputRoot};
use crate::{compile, Compiled};

/// `run`/`test`/`verify` derlemesi (ADR-0076): örneklenen her extern'ün
/// SV kaynağı bilinmeli — yoksa E1012 tanısı eklenir ve SV üretilmemiş
/// sayılır (çağıranların hata yolu değişmez). `build`/`check` bunu
/// istemez: yalnız örneklemeyi üretirler.
pub(crate) fn compile_for_tool(
    file: &Path,
    sva_mode: SvaMode,
    command: &str,
) -> Result<Compiled, ExitCode> {
    let mut compiled = compile(file, true, sva_mode)?;
    if compiled.sv.is_some() {
        let missing = volt_hir::missing_sources(&compiled.ast, command);
        if !missing.is_empty() {
            compiled.diagnostics.extend(missing);
            compiled.sv = None;
            compiled.modules.clear();
        }
    }
    Ok(compiled)
}

/// Extern SV kaynaklarını aracın çalışma dizinine kopyalar (ADR-0076);
/// dönen adlar `dir`'e görelidir ve üretilen SV'den ÖNCE okunmalıdır.
/// Ad `extern_<dosya adı>`; alınmış bir adla (önceki kopyalar ya da
/// `reserved` — aynı dizindeki üretilen dosyalar) büyük/küçük harf
/// duyarsız çakışırsa `extern_<k>_<dosya adı>`, k boş ad bulunana dek
/// artar: hiçbir kopya başka bir dosyanın üzerine yazılmaz.
pub(crate) fn stage_extern_sources(
    out: &OutputRoot,
    sources: &[volt_hir::ExternSourceFile],
    dir: &Path,
    reserved: &[&str],
) -> Result<Vec<String>, ExitCode> {
    let mut names: Vec<String> = Vec::new();
    for src in sources {
        let base = src
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("{}.sv", src.module));
        let taken = |cand: &str| {
            names
                .iter()
                .map(String::as_str)
                .chain(reserved.iter().copied())
                .any(|n| n.eq_ignore_ascii_case(cand))
        };
        let mut name = format!("extern_{base}");
        let mut k = 1;
        while taken(&name) {
            name = format!("extern_{k}_{base}");
            k += 1;
        }
        let dest = dir.join(&name);
        if let Err(err) = out.copy(&src.path, &dest) {
            return Err(err.report(Action::Copy { from: &src.path }, &dest));
        }
        names.push(name);
    }
    Ok(names)
}

/// Bir aracın yazdığı kopya adını (`extern_chk.sv`) kopyanın kaynağına
/// çevirir: (extern'in adı, kullanıcının dosyası). `copies`,
/// [`stage_extern_sources`]'ın döndürdüğü adlardır ve `sources`'la aynı
/// sıradadır; yol `cwd` altındaysa ona göre gösterilir (ADR-0162).
/// Kopyalardan biri olmayan ad `None` döner: yer uydurulmaz.
pub(crate) fn copy_source(
    copy: &str,
    copies: &[String],
    sources: &[volt_hir::ExternSourceFile],
    cwd: Option<&Path>,
) -> Option<(String, String)> {
    let src = copies
        .iter()
        .position(|c| c == copy)
        .and_then(|i| sources.get(i))?;
    let shown = cwd
        .and_then(|dir| src.path.strip_prefix(dir).ok())
        .unwrap_or(&src.path);
    Some((src.module.clone(), shown.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::Origin;
    use std::path::PathBuf;

    fn src(module: &str, path: PathBuf) -> volt_hir::ExternSourceFile {
        volt_hir::ExternSourceFile {
            module: module.to_string(),
            path,
        }
    }

    /// Adlar `extern_<dosya adı>`; farklı dizinlerde aynı adlı iki dosya
    /// birbirini ezmez (ikincisine sıra eklenir).
    #[test]
    fn staged_names_are_unique_even_for_equal_basenames() {
        let dir = std::env::temp_dir().join(format!("volt-stage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for sub in ["a", "b", "out"] {
            std::fs::create_dir_all(dir.join(sub)).expect("dizin");
        }
        std::fs::write(dir.join("a").join("fifo.sv"), "module A; endmodule\n").expect("a");
        std::fs::write(dir.join("b").join("fifo.sv"), "module B; endmodule\n").expect("b");
        let sources = [
            src("A", dir.join("a").join("fifo.sv")),
            src("B", dir.join("b").join("fifo.sv")),
        ];
        let root = OutputRoot::new(&dir.join("out"), Origin::TargetDir);
        let names =
            stage_extern_sources(&root, &sources, &dir.join("out"), &[]).expect("kopyalanmalı");
        assert_eq!(names, ["extern_fifo.sv", "extern_1_fifo.sv"]);
        let second = std::fs::read_to_string(dir.join("out").join("extern_1_fifo.sv")).expect("b");
        assert!(second.contains("module B"), "{second}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// İnceleme bulguları: üretilen dosya adı (`extern_fifo.volt` →
    /// `extern_fifo.sv`) ve yedek adla çakışan dosya adı (`1_fifo.sv`)
    /// ezilmez; karşılaştırma büyük/küçük harf duyarsız.
    #[test]
    fn staged_names_never_overwrite_reserved_or_fallback_names() {
        let dir = std::env::temp_dir().join(format!("volt-stage-res-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for sub in ["a", "b", "c", "out"] {
            std::fs::create_dir_all(dir.join(sub)).expect("dizin");
        }
        std::fs::write(dir.join("a").join("fifo.sv"), "A").expect("a");
        std::fs::write(dir.join("b").join("1_fifo.sv"), "B").expect("b");
        std::fs::write(dir.join("c").join("FIFO.sv"), "C").expect("c");
        let sources = [
            src("A", dir.join("a").join("fifo.sv")),
            src("B", dir.join("b").join("1_fifo.sv")),
            src("C", dir.join("c").join("FIFO.sv")),
        ];
        let out = dir.join("out");
        let root = OutputRoot::new(&out, Origin::TargetDir);
        let names =
            stage_extern_sources(&root, &sources, &out, &["EXTERN_fifo.sv"]).expect("kopya");
        assert_eq!(
            names,
            ["extern_1_fifo.sv", "extern_1_1_fifo.sv", "extern_2_FIFO.sv"]
        );
        for (name, body) in names.iter().zip(["A", "B", "C"]) {
            assert_eq!(
                std::fs::read_to_string(out.join(name)).expect("dosya"),
                body
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_source_file_is_io_error_exit_3() {
        let dir = std::env::temp_dir().join(format!("volt-stage-miss-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dizin");
        let sources = [src("A", dir.join("gone.sv"))];
        let root = OutputRoot::new(&dir, Origin::TargetDir);
        assert!(stage_extern_sources(&root, &sources, &dir, &[]).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
