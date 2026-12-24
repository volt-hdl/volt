//! `extern module` SV kaynaklarının araca verilmesi (ADR-0076, ADR-0164).
//!
//! `run`/`test`/`verify` örneklenen her extern'ün gövdesini ister
//! (kaynaksızsa E1012) ve `@source` dosyalarını aracın çalışma dizinine
//! kopyalar. Dosyanın türü uzantısından gelir (`volt_hir::source_kind`):
//! derlenen kaynaklar iki araca, `.vlt` yalnız Verilator'a üretilen SV'den
//! önce girdi olur; başlıklar ve veri dosyaları kendi adlarıyla yerleşir,
//! derlenmez, dizinleri include dizinidir.

use std::path::Path;
use std::process::ExitCode;

use volt_ast::generated_text::one_line;
use volt_hir::SourceKind;
use volt_sv_emit::SvaMode;

use crate::output::{Action, OutputRoot};
use crate::{compile, Compiled};

/// `run`/`test`/`verify` derlemesi (ADR-0076): örneklenen her extern'ün
/// SV kaynağı bilinmeli ve iki `@source` dosyası çalışma dizininde aynı
/// yere düşmemeli (ADR-0164) — yoksa E1012 tanısı eklenir ve SV üretilmemiş
/// sayılır (çağıranların hata yolu değişmez). `build`/`check` bunu
/// istemez: yalnız örneklemeyi üretirler.
pub(crate) fn compile_for_tool(
    file: &Path,
    sva_mode: SvaMode,
    command: &str,
) -> Result<Compiled, ExitCode> {
    let mut compiled = compile(file, true, sva_mode)?;
    if compiled.sv.is_some() {
        let mut missing = volt_hir::missing_sources(&compiled.ast, command);
        // ADR-0164: iki dosya aracın çalışma dizininde aynı yere düşmez.
        missing.extend(volt_hir::placement_conflicts(&compiled.extern_sources));
        if !missing.is_empty() {
            compiled.diagnostics.extend(missing);
            compiled.sv = None;
            compiled.modules.clear();
        }
    }
    Ok(compiled)
}

/// Extern kaynaklarının aracın çalışma dizinindeki kopyaları (ADR-0076,
/// ADR-0164): her `@source` dosyası için türü ve çalışma dizinine göreli
/// yolu (`/` ayırıcılı), `compiled.extern_sources` sırasıyla. `volt run`,
/// `test` ve `verify` araç girdilerini yalnız buradan alır.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct StagedExterns {
    files: Vec<(SourceKind, String)>,
}

impl StagedExterns {
    /// Her kaynağın kopyasının adı (`externs` sırasıyla).
    pub(crate) fn names(&self) -> Vec<String> {
        self.files.iter().map(|(_, n)| n.clone()).collect()
    }

    fn of(&self, kinds: &[SourceKind]) -> Vec<String> {
        self.files
            .iter()
            .filter(|(k, _)| kinds.contains(k))
            .map(|(_, n)| n.clone())
            .collect()
    }

    /// Verilator girdileri, üretilen SV'den önce: `.vlt` yapılandırmaları
    /// (kaynaklardan önce okunmalı), sonra derlenen kaynaklar.
    pub(crate) fn verilator_inputs(&self) -> Vec<String> {
        let mut inputs = self.of(&[SourceKind::VerilatorConfig]);
        inputs.extend(self.of(&[SourceKind::Compiled]));
        inputs
    }

    /// Yosys'in `read_verilog` ile okuduğu kaynaklar (`.vlt` yok).
    pub(crate) fn formal_sources(&self) -> Vec<String> {
        self.of(&[SourceKind::Compiled])
    }

    /// sby'nin `[files]` listesine kaynaklardan başka girenler: başlıklar
    /// ve veri dosyaları, yerleriyle.
    pub(crate) fn formal_extras(&self) -> Vec<String> {
        self.of(&[SourceKind::Header, SourceKind::Data])
    }

    /// Include dizinleri: her `@source` dosyasının kopyasının dizini, ilk
    /// geçiş sırasıyla. Çalışma dizininin kendisi yazılmaz: Verilator ve
    /// Yosys `include`'u önce orada arar.
    pub(crate) fn include_dirs(&self) -> Vec<String> {
        let mut dirs: Vec<String> = Vec::new();
        for (_, name) in &self.files {
            if let Some((dir, _)) = name.rsplit_once('/') {
                if !dirs.iter().any(|d| d == dir) {
                    dirs.push(dir.to_string());
                }
            }
        }
        dirs
    }
}

/// Bir önceki koşunun kendi adlarıyla yerleştirdiği dosyaların listesi
/// (çalışma dizinine göreli, satır başına bir). Sonraki koşu onları
/// kopyalamadan önce siler: `@source`'tan çıkarılan bir veri dosyası ya
/// da başlık eski kopyasıyla okunmaz.
const PLACED_LIST: &str = ".volt-extern-files";

/// Extern kaynaklarını aracın çalışma dizinine kopyalar (ADR-0076,
/// ADR-0164). Derlenen kaynak ve `.vlt` `extern_<dosya adı>` adını alır
/// (yalnız araç komut satırında geçer); alınmış bir adla (önceki kopyalar
/// ya da `reserved`: aynı dizindeki üretilen dosyalar) büyük/küçük harf
/// duyarsız çakışırsa `extern_<k>_<dosya adı>`, k boş ad bulunana dek
/// artar: hiçbir kopya başka bir dosyanın üzerine yazılmaz. Başlık ve
/// veri dosyası kendi adıyla, `place` yerine yerleşir: gövde onu orada
/// arar. İki ayrı dosyanın aynı yere düşmesi derlemede E1012'dir
/// (`compile_for_tool`).
pub(crate) fn stage_extern_sources(
    out: &OutputRoot,
    sources: &[volt_hir::ExternSourceFile],
    dir: &Path,
    reserved: &[&str],
) -> Result<StagedExterns, ExitCode> {
    remove_earlier_placed(out, dir)?;
    let mut staged = StagedExterns::default();
    let mut prefixed: Vec<String> = Vec::new();
    let mut placed: Vec<String> = Vec::new();
    for src in sources {
        let name = match &src.place {
            Some(place) => {
                let dest = dir.join(place);
                if let Some(parent) = dest.parent() {
                    if let Err(err) = out.create_dir_all(parent) {
                        return Err(err.report(Action::Create, parent));
                    }
                }
                placed.push(place.clone());
                place.clone()
            }
            None => {
                let name = prefixed_name(src, &prefixed, reserved);
                prefixed.push(name.clone());
                name
            }
        };
        let dest = dir.join(&name);
        if let Err(err) = out.copy(&src.path, &dest) {
            return Err(err.report(Action::Copy { from: &src.path }, &dest));
        }
        staged.files.push((src.kind, name));
    }
    if !placed.is_empty() {
        let list = dir.join(PLACED_LIST);
        let text: String = placed
            .iter()
            .map(|p| format!("{}\n", one_line(p)))
            .collect();
        if let Err(err) = out.write(&list, text) {
            return Err(err.report(Action::Write, &list));
        }
    }
    Ok(staged)
}

/// `extern_<dosya adı>`, alınmışsa `extern_<k>_<dosya adı>`.
fn prefixed_name(src: &volt_hir::ExternSourceFile, taken: &[String], reserved: &[&str]) -> String {
    let base = src
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| format!("{}.sv", src.module));
    let is_taken = |cand: &str| {
        taken
            .iter()
            .map(String::as_str)
            .chain(reserved.iter().copied())
            .any(|n| n.eq_ignore_ascii_case(cand))
    };
    let mut name = format!("extern_{base}");
    let mut k = 1;
    while is_taken(&name) {
        name = format!("extern_{k}_{base}");
        k += 1;
    }
    name
}

/// Bir önceki koşunun `PLACED_LIST`'teki dosyalarını ve listenin kendisini
/// siler. Silinemeyen eski kopya araç tarafından okunabilirdi: hata, çıkış 3.
fn remove_earlier_placed(out: &OutputRoot, dir: &Path) -> Result<(), ExitCode> {
    let list = dir.join(PLACED_LIST);
    let Ok(text) = std::fs::read_to_string(&list) else {
        return Ok(());
    };
    for rel in text.lines().filter(|l| !l.trim().is_empty()) {
        // Yalnız Volt'un yazdığı göreli yollar: kökü aşan ya da mutlak
        // satır yok sayılır (liste elle değiştirilmiş olabilir).
        // (`..`, kök ve sürücü öneki `Normal` değildir.)
        let path = Path::new(rel);
        if path
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
        {
            continue;
        }
        let file = dir.join(path);
        if file.is_file() {
            if let Err(err) = out.remove_file(&file) {
                return Err(err.report(Action::Write, &file));
            }
        }
    }
    if let Err(err) = out.remove_file(&list) {
        return Err(err.report(Action::Write, &list));
    }
    Ok(())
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
            written: path.display().to_string(),
            span: volt_span::Span::new(volt_span::FileId(0), 0, 0),
            kind: volt_hir::source_kind(&path),
            path,
            place: None,
        }
    }

    fn placed(module: &str, path: PathBuf, place: &str) -> volt_hir::ExternSourceFile {
        volt_hir::ExternSourceFile {
            place: Some(place.to_string()),
            ..src(module, path)
        }
    }

    /// ADR-0164: derlenen kaynak `extern_` adıyla, başlık ve veri dosyası
    /// kendi adıyla ve yeriyle; araç girdileri türe göre: `.vlt` önce ve
    /// yalnız Verilator'a, başlık ve veri dosyası derlenmez, dizinleri
    /// include dizini (çalışma dizininin kendisi hariç).
    #[test]
    fn staged_files_follow_their_kind() {
        let dir = std::env::temp_dir().join(format!("volt-stage-kind-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let rtl = dir.join("rtl");
        std::fs::create_dir_all(rtl.join("data")).expect("dizin");
        std::fs::create_dir_all(rtl.join("inc")).expect("dizin");
        for (name, body) in [
            ("rom.sv", "module Rom; endmodule\n"),
            ("rom.hex", "11\n"),
            ("data/b.mem", "1\n"),
            ("inc/d.svh", "`define D 1\n"),
            ("w.vlt", "`verilator_config\n"),
        ] {
            std::fs::write(rtl.join(name), body).expect("dosya");
        }
        let sources = [
            src("Rom", rtl.join("rom.sv")),
            placed("Rom", rtl.join("rom.hex"), "rom.hex"),
            placed("Rom", rtl.join("data/b.mem"), "data/b.mem"),
            placed("Rom", rtl.join("inc/d.svh"), "inc/d.svh"),
            src("Rom", rtl.join("w.vlt")),
        ];
        let out = dir.join("out");
        std::fs::create_dir_all(&out).expect("dizin");
        let root = OutputRoot::new(&out, Origin::TargetDir);
        let staged = stage_extern_sources(&root, &sources, &out, &["Top.sv"]).expect("kopya");
        assert_eq!(
            staged.names(),
            [
                "extern_rom.sv",
                "rom.hex",
                "data/b.mem",
                "inc/d.svh",
                "extern_w.vlt"
            ]
        );
        assert_eq!(staged.verilator_inputs(), ["extern_w.vlt", "extern_rom.sv"]);
        assert_eq!(staged.formal_sources(), ["extern_rom.sv"]);
        assert_eq!(
            staged.formal_extras(),
            ["rom.hex", "data/b.mem", "inc/d.svh"]
        );
        assert_eq!(staged.include_dirs(), ["data", "inc"]);
        for (name, body) in [
            ("rom.hex", "11\n"),
            ("data/b.mem", "1\n"),
            ("inc/d.svh", "`define D 1\n"),
        ] {
            assert_eq!(std::fs::read_to_string(out.join(name)).expect(name), body);
        }
        assert_eq!(
            std::fs::read_to_string(out.join(PLACED_LIST)).expect("liste"),
            "rom.hex\ndata/b.mem\ninc/d.svh\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Bir önceki koşunun yerleştirdiği ve artık `@source`'ta olmayan dosya
    /// silinir: araç onu eski kopyasından okumaz. Yerleşen dosya kalmazsa
    /// liste de silinir.
    #[test]
    fn files_placed_by_an_earlier_run_are_removed() {
        let dir = std::env::temp_dir().join(format!("volt-stage-stale-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).expect("dizin");
        std::fs::write(dir.join("src/rom.sv"), "module Rom; endmodule\n").expect("sv");
        std::fs::write(dir.join("src/rom.hex"), "11\n").expect("hex");
        let out = dir.join("out");
        std::fs::create_dir_all(&out).expect("dizin");
        let root = OutputRoot::new(&out, Origin::TargetDir);
        let with_hex = [
            src("Rom", dir.join("src/rom.sv")),
            placed("Rom", dir.join("src/rom.hex"), "rom.hex"),
        ];
        stage_extern_sources(&root, &with_hex, &out, &[]).expect("ilk koşu");
        assert!(out.join("rom.hex").is_file());
        // Elle eklenmiş, kökü aşan satır yok sayılır.
        let list = out.join(PLACED_LIST);
        let text = std::fs::read_to_string(&list).expect("liste");
        // Mutlak satır ve artık olmayan dosya (kullanıcı silmiş) da koşuyu
        // durdurmaz.
        let absolute = dir.join("keep.txt");
        std::fs::write(
            &list,
            format!("{text}../keep.txt\n{}\ngone.hex\n", absolute.display()),
        )
        .expect("liste");
        std::fs::write(dir.join("keep.txt"), "x").expect("keep");
        let without = [src("Rom", dir.join("src/rom.sv"))];
        stage_extern_sources(&root, &without, &out, &[]).expect("ikinci koşu");
        assert!(!out.join("rom.hex").exists(), "eski kopya kaldı");
        assert!(!list.exists(), "liste kaldı");
        assert!(dir.join("keep.txt").is_file(), "liste dışı dosya silindi");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #755: yerleşen dosyanın adındaki satır sonu listeye ikinci bir ad
    /// yazmaz; sonraki koşu aynı dizindeki başka bir dosyayı silmez.
    #[cfg(unix)]
    #[test]
    fn a_line_break_in_a_placed_name_does_not_list_another_file() {
        let dir = std::env::temp_dir().join(format!("volt-stage-lf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("out")).expect("dizin");
        let name = "a\nM.sv";
        std::fs::write(dir.join(name), "11\n").expect("hex");
        std::fs::write(dir.join("out/M.sv"), "module M; endmodule\n").expect("sv");
        let out = dir.join("out");
        let root = OutputRoot::new(&out, Origin::TargetDir);
        let files = [placed("Rom", dir.join(name), name)];
        stage_extern_sources(&root, &files, &out, &[]).expect("ilk koşu");
        stage_extern_sources(&root, &[], &out, &[]).expect("ikinci koşu");
        assert!(out.join("M.sv").is_file(), "başka dosya silindi");
        let _ = std::fs::remove_dir_all(&dir);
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
        let names = stage_extern_sources(&root, &sources, &dir.join("out"), &[])
            .expect("kopyalanmalı")
            .names();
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
        let names = stage_extern_sources(&root, &sources, &out, &["EXTERN_fifo.sv"])
            .expect("kopya")
            .names();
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
