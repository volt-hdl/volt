//! `extern module`'ün SystemVerilog kaynağı (ADR-0076).
//!
//! `@source("rtl/foo.sv")` niteliği bir `extern module`'ün gövdesinin
//! hangi SV dosyalarında olduğunu söyler; `volt run`/`test`/`verify`
//! bu dosyaları Verilator'a ve sby'ye üretilen SV ile birlikte verir.
//! Yol, niteliği taşıyan `.volt` dosyasına göre göreli çözülür ve proje
//! kökünün (en yakın Volt.toml — ADR-0061 tavanıyla — yoksa o dosyanın
//! dizini) dışına çıkamaz: `read_hex`'in yol kuralının aynısı (ADR-0058,
//! [`normalize_data_path`]).
//!
//! Üç denetim katmanı:
//! - biçim (her ortam, LSP dahil): nitelik yalnız `extern module`'de,
//!   argümanları bir ya da daha çok string literal → E0009;
//! - dosya (yalnız dosya sistemine erişen sürücü): yol projeden
//!   çıkıyor ya da dosya yok → E1012;
//! - kullanım (yalnız `run`/`test`/`verify`): örneklenen extern'ün
//!   `@source`'u yoksa → E1012. `build`/`check` extern'ü örnekleme
//!   olarak üretir, gövdesini istemez.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use volt_ast::{AttrArg, Attribute, ExprKind, ItemKind, SourceFile, StmtKind};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};
use volt_span::{FileId, Span};

use crate::testdata::{normalize_data_path, TestFileError};

/// Nitelik adı: `@source("...")`.
pub const SOURCE_ATTRIBUTE: &str = "source";

/// Bir `extern module`'ün bildirdiği SV kaynakları (yazıldığı gibi).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternSourceDecl {
    pub module: String,
    /// Extern adının span'i (kaynaksız kullanım tanısı buraya işaret eder).
    pub name_span: Span,
    /// (göreli yol, string literal span'i), yazım sırasıyla.
    pub paths: Vec<(String, Span)>,
}

/// Çözülmüş kaynak: gerçek (kanonik) dosya yolu ve araçlara veriliş
/// biçimi (ADR-0164).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternSourceFile {
    pub module: String,
    pub path: PathBuf,
    /// `@source`'ta yazıldığı gibi yol (tanılar için).
    pub written: String,
    /// O string literal'in span'i.
    pub span: Span,
    pub kind: SourceKind,
    /// Başlık ve veri dosyası: aracın çalışma dizinindeki yeri (`/`
    /// ayırıcılı, göreli), extern'in bütün `@source` dosyalarını tutan en
    /// derin dizine göre. Derlenen kaynak ve `.vlt` için `None`: onların
    /// adı yalnız araç komut satırındadır (sürücü `extern_<ad>` verir).
    pub place: Option<String>,
}

/// Bir `@source` dosyasının araçlara veriliş biçimi, uzantısından
/// (ADR-0164). Uzantı büyük/küçük harf duyarsız okunur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    /// `.sv`, `.v` ve tanınmayan her uzantı: iki araca derlenmek üzere
    /// (Verilator girdisi, Yosys `read_verilog`). Tanınmayan uzantı
    /// derlenir, çünkü yanlış sınıflandırma böylece yüksek sesle düşer:
    /// derlenen bir veri dosyası derleyiciyi durdurur, derlenmeyen bir
    /// kaynak (ör. `bind`'lı bir denetçi) ise sessizce eksik kalırdı.
    Compiled,
    /// `.svh`, `.vh`: `include` ile okunur, kendi adıyla kopyalanır,
    /// derlenmez.
    Header,
    /// `.hex`, `.mem`, `.dat`, `.bin`, `.txt`: gövde onları adıyla okur
    /// (`$readmemh`, `$readmemb`); kendi adıyla kopyalanır, derlenmez.
    Data,
    /// `.vlt`: Verilator yapılandırması; yalnız Verilator'a, kaynaklardan
    /// önce. Yosys onu okumaz.
    VerilatorConfig,
}

/// Başlık uzantıları (ADR-0164).
pub const HEADER_EXTENSIONS: &[&str] = &["svh", "vh"];
/// Veri dosyası uzantıları (ADR-0164).
pub const DATA_EXTENSIONS: &[&str] = &["hex", "mem", "dat", "bin", "txt"];

/// Dosyanın araçlara veriliş biçimi (ADR-0164): `volt run`, `test` ve
/// `verify` aynı sınıflandırmayı kullanır.
pub fn source_kind(path: &Path) -> SourceKind {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "vlt" {
        SourceKind::VerilatorConfig
    } else if HEADER_EXTENSIONS.contains(&ext.as_str()) {
        SourceKind::Header
    } else if DATA_EXTENSIONS.contains(&ext.as_str()) {
        SourceKind::Data
    } else {
        SourceKind::Compiled
    }
}

/// Yolu, niteliği taşıyan dosyaya göre dosya sisteminde çözer.
pub trait SourceLocator {
    fn locate(&self, file: FileId, rel_path: &str) -> Result<PathBuf, TestFileError>;
}

// ═══ Biçim denetimi (E0009) ════════════════════════════════════════

/// `@source` biçim denetimi: yalnız `extern module` öğesinde, en az bir
/// string literal argüman. LSP ve sürücü aynı tanıyı verir.
pub fn check_source_attributes(ast: &SourceFile) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for &item_idx in &ast.items {
        let item = &ast.items_arena[item_idx];
        let is_extern = matches!(item.kind, ItemKind::Extern(_));
        for attr in item
            .attrs
            .iter()
            .filter(|a| a.name.text == SOURCE_ATTRIBUTE)
        {
            if is_extern {
                if string_args(ast, attr).is_none() {
                    out.push(bad_arguments(attr));
                }
            } else {
                out.push(misplaced(attr));
            }
        }
        let nested: Vec<&[Attribute]> = match &item.kind {
            ItemKind::Module(m) => m
                .ports
                .iter()
                .map(|p| p.attrs.as_slice())
                .chain(m.body.iter().map(|&s| ast.stmts[s].attrs.as_slice()))
                .collect(),
            ItemKind::Extern(x) => x.ports.iter().map(|p| p.attrs.as_slice()).collect(),
            ItemKind::Struct(s) => s.fields.iter().map(|f| f.attrs.as_slice()).collect(),
            // Alt düğümleri nitelik taşımaz (enum varyant alanındaki nitelik
            // parser'da W0024 alır).
            ItemKind::Domain(_)
            | ItemKind::Fn(_)
            | ItemKind::Enum(_)
            | ItemKind::Const(_)
            | ItemKind::TypeAlias(_)
            | ItemKind::Test(_)
            | ItemKind::Error => Vec::new(),
        };
        for attrs in nested {
            for attr in attrs.iter().filter(|a| a.name.text == SOURCE_ATTRIBUTE) {
                out.push(misplaced(attr));
            }
        }
    }
    out
}

/// Argümanlar yalnız string literal ise (en az bir) (değer, span) listesi.
fn string_args(ast: &SourceFile, attr: &Attribute) -> Option<Vec<(String, Span)>> {
    if attr.args.is_empty() {
        return None;
    }
    attr.args
        .iter()
        .map(|arg| match arg {
            AttrArg::Positional(e) => {
                if let ExprKind::StringLit(s) = &ast.exprs[*e].kind {
                    Some((s.clone(), ast.exprs[*e].span))
                } else {
                    None
                }
            }
            AttrArg::Named { .. } => None,
        })
        .collect()
}

fn bad_arguments(attr: &Attribute) -> Diagnostic {
    Diagnostic::error(
        ErrorCode::E0009,
        lstr!(en: "'@source' takes one or more string literal paths"; tr: "'@source' bir ya da daha çok string literal yol alır"),
        LabeledSpan::primary(attr.span, lstr!(en: "expected '@source(\"rtl/foo.sv\")'"; tr: "'@source(\"rtl/foo.sv\")' bekleniyor")),
        lstr!(en: "write the SystemVerilog file path relative to this .volt file: @source(\"rtl/foo.sv\")"; tr: "SystemVerilog dosya yolunu bu .volt dosyasına göre yazın: @source(\"rtl/foo.sv\")"),
    )
    .with_note(
        NoteKind::Note,
        lstr!(en: "several files are allowed: @source(\"rtl/fifo.sv\", \"rtl/fifo_mem.sv\")"; tr: "birden çok dosya olabilir: @source(\"rtl/fifo.sv\", \"rtl/fifo_mem.sv\")"),
    )
}

fn misplaced(attr: &Attribute) -> Diagnostic {
    Diagnostic::error(
        ErrorCode::E0009,
        lstr!(en: "'@source' applies only to an 'extern module'"; tr: "'@source' yalnız 'extern module' için geçerlidir"),
        LabeledSpan::primary(attr.span, lstr!(en: "not an extern module"; tr: "extern module değil"),),
        lstr!(en: "remove it — a Volt module's SystemVerilog is generated by the compiler"; tr: "kaldırın — Volt modülünün SystemVerilog'u derleyici tarafından üretilir"),
    )
    .with_note(
        NoteKind::Note,
        lstr!(en: "'@source' tells 'volt run', 'test' and 'verify' where an extern module's SystemVerilog lives"; tr: "'@source', 'volt run', 'test' ve 'verify'a bir extern modülün SystemVerilog'unun nerede olduğunu söyler"),
    )
}

// ═══ Bildirimler ve kullanım ═══════════════════════════════════════

/// Birimdeki `@source`'lu ve `@source`'suz bütün extern'ler (biçimi
/// bozuk nitelik yok sayılır — E0009 zaten verildi).
pub fn extern_source_decls(ast: &SourceFile) -> Vec<ExternSourceDecl> {
    ast.items
        .iter()
        .filter_map(|&i| {
            let item = &ast.items_arena[i];
            let ItemKind::Extern(x) = &item.kind else {
                return None;
            };
            let paths = item
                .attrs
                .iter()
                .filter(|a| a.name.text == SOURCE_ATTRIBUTE)
                .filter_map(|a| string_args(ast, a))
                .flatten()
                .collect();
            Some(ExternSourceDecl {
                module: x.name.text.clone(),
                name_span: x.name.span,
                paths,
            })
        })
        .collect()
}

/// Modül gövdelerinde örneklenen extern adları (bildirim sırasında).
pub fn instantiated_externs(ast: &SourceFile) -> Vec<String> {
    let externs: Vec<String> = extern_source_decls(ast)
        .into_iter()
        .map(|d| d.module)
        .collect();
    let mut used: Vec<String> = Vec::new();
    for &i in &ast.items {
        let ItemKind::Module(m) = &ast.items_arena[i].kind else {
            continue;
        };
        for &s in &m.body {
            let StmtKind::Instance(inst) = &ast.stmts[s].kind else {
                continue;
            };
            let Some(last) = inst.module_path.segments.last() else {
                continue;
            };
            if externs.contains(&last.text) && !used.contains(&last.text) {
                used.push(last.text.clone());
            }
        }
    }
    externs.into_iter().filter(|e| used.contains(e)).collect()
}

// ═══ Dosya denetimi (E1012) ════════════════════════════════════════

/// Her `@source` yolunu çözer; projeden çıkan ya da bulunamayan yol E1012.
/// Aynı dosyayı gösteren yollar tek kez döner (ilk geçiş sırası); başlık
/// ve veri dosyası aynı yere düştüğü sürece (bir başka extern'de başka
/// bir yere düşen aynı dosya ikinci kez döner: iki yerde de bulunur).
///
/// Başlığın ve veri dosyasının yeri (ADR-0164), extern'in bütün `@source`
/// dosyalarını tutan en derin dizine göre göreli yoludur: gövde yanındaki
/// `rom.hex`'i `"rom.hex"`, alt dizindekini `"data/rom.hex"` diye okur.
pub fn resolve_extern_sources(
    ast: &SourceFile,
    locator: &dyn SourceLocator,
) -> (Vec<ExternSourceFile>, Vec<Diagnostic>) {
    let mut files: Vec<ExternSourceFile> = Vec::new();
    let mut diags = Vec::new();
    for decl in extern_source_decls(ast) {
        let mut found: Vec<(&str, Span, PathBuf)> = Vec::new();
        for (rel, span) in &decl.paths {
            match locator.locate(span.file, rel) {
                Ok(path) => found.push((rel.as_str(), *span, path)),
                Err(err) => diags.push(source_error(&decl.module, rel, *span, &err)),
            }
        }
        let anchor = common_dir(found.iter().map(|(_, _, p)| p.as_path()));
        for (rel, span, path) in found {
            let kind = source_kind(&path);
            let place = match kind {
                SourceKind::Header | SourceKind::Data => Some(place_below(&path, &anchor)),
                SourceKind::Compiled | SourceKind::VerilatorConfig => None,
            };
            if !files.iter().any(|f| f.path == path && f.place == place) {
                files.push(ExternSourceFile {
                    module: decl.module.clone(),
                    path,
                    written: rel.to_string(),
                    span,
                    kind,
                    place,
                });
            }
        }
    }
    (files, diags)
}

/// Dosyaların dizinlerinin ortak en derin atası (dosya yoksa boş yol).
fn common_dir<'a>(paths: impl Iterator<Item = &'a Path>) -> PathBuf {
    let mut common: Option<PathBuf> = None;
    for dir in paths.filter_map(Path::parent) {
        common = Some(match common {
            None => dir.to_path_buf(),
            Some(acc) => acc
                .components()
                .zip(dir.components())
                .take_while(|(a, b)| a == b)
                .map(|(a, _)| a)
                .collect(),
        });
    }
    common.unwrap_or_default()
}

/// `path`'in `anchor` altındaki yeri, `/` ayırıcılı (anchor `path`'in
/// atasıdır: `common_dir`).
fn place_below(path: &Path, anchor: &Path) -> String {
    let rel = path.strip_prefix(anchor).unwrap_or(path);
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// `run`/`test`/`verify` (ADR-0164): iki ayrı dosya aracın tek çalışma
/// dizininde aynı yere (ya da biri ötekinin dizini olan yere) düşerse
/// E1012 — hiçbir kopya ötekini ezmez. Karşılaştırma büyük/küçük harf
/// duyarsızdır (Windows ve macOS dosya sistemleri). `check`/`build` dosya
/// kopyalamaz, bunu sormaz.
pub fn placement_conflicts(files: &[ExternSourceFile]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (i, f) in files.iter().enumerate() {
        let Some(place) = &f.place else {
            continue;
        };
        let other = files[..i].iter().find(|g| {
            g.path != f.path && g.place.as_deref().is_some_and(|p| places_clash(p, place))
        });
        if let Some(g) = other {
            out.push(placement_conflict(f, place, g));
        }
    }
    out
}

fn places_clash(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_ascii_lowercase(), b.to_ascii_lowercase());
    a == b || b.starts_with(&format!("{a}/")) || a.starts_with(&format!("{b}/"))
}

fn placement_conflict(f: &ExternSourceFile, place: &str, g: &ExternSourceFile) -> Diagnostic {
    let (written, module) = (&f.written, &f.module);
    let (other, other_module) = (&g.written, &g.module);
    Diagnostic::error(
        ErrorCode::E1012,
        lstr!(en: "'{written}' of extern module '{module}' would be placed at '{place}' in the folder where the simulator and the solver run, the place of '{other}' of extern module '{other_module}'";
              tr: "'{module}' extern modülünün '{written}' dosyası simülatörün ve çözücünün çalıştığı dizinde '{place}' yerine düşerdi; orası '{other_module}' extern modülünün '{other}' dosyasının yeri"),
        LabeledSpan::primary(f.span, lstr!(en: "same place as '{other}'"; tr: "'{other}' ile aynı yer")),
        lstr!(en: "give one of the two files another name and use that name in the SystemVerilog file that reads it";
              tr: "iki dosyadan birine başka bir ad verin ve onu okuyan SystemVerilog dosyasında o adı kullanın"),
    )
    .with_note(
        NoteKind::Reason,
        lstr!(en: "every extern shares one folder; a header or data file of @source is placed at its path below the folder that holds all the files of that @source";
              tr: "bütün extern'ler tek bir dizini paylaşır; @source'taki başlık ya da veri dosyası, o @source'un bütün dosyalarını tutan dizine göre yoluna yerleşir"),
    )
}

fn source_error(module: &str, rel: &str, span: Span, err: &TestFileError) -> Diagnostic {
    match err {
        TestFileError::OutsideProject => Diagnostic::error(
            ErrorCode::E1012,
            lstr!(en: "SystemVerilog source '{rel}' of extern module '{module}' leaves the project"; tr: "'{module}' extern modülünün SystemVerilog kaynağı '{rel}' projenin dışına çıkıyor"),
            LabeledSpan::primary(span, lstr!(en: "outside the project directory"; tr: "proje dizininin dışında")),
            lstr!(en: "use a path relative to this .volt file that stays inside the project (no absolute paths, no '..' past the root); copy vendor files into the project"; tr: "bu .volt dosyasına göre göreli ve proje içinde kalan bir yol kullanın (mutlak yol yok, kökü aşan '..' yok); üretici dosyalarını projeye kopyalayın"),
        )
        .with_note(
            NoteKind::Reason,
            lstr!(en: "the project root is the directory of the nearest Volt.toml, or this file's directory when there is none"; tr: "proje kökü en yakın Volt.toml'un dizinidir, yoksa bu dosyanın dizini"),
        ),
        TestFileError::NotFound(os) => Diagnostic::error(
            ErrorCode::E1012,
            lstr!(en: "cannot read SystemVerilog source '{rel}' of extern module '{module}': {os}"; tr: "'{module}' extern modülünün SystemVerilog kaynağı '{rel}' okunamadı: {os}"),
            LabeledSpan::primary(span, lstr!(en: "no such file"; tr: "böyle bir dosya yok")),
            lstr!(en: "the path is resolved relative to the directory of this .volt file"; tr: "yol, bu .volt dosyasının dizinine göre çözülür"),
        ),
    }
}

/// `run`/`test`/`verify`: örneklenen ama `@source`'u olmayan extern'ler
/// için E1012 — simülatör ve çözücü modülün gövdesini bilmeden koşamaz.
pub fn missing_sources(ast: &SourceFile, command: &str) -> Vec<Diagnostic> {
    let used = instantiated_externs(ast);
    extern_source_decls(ast)
        .into_iter()
        .filter(|d| d.paths.is_empty() && used.contains(&d.module))
        .map(|d| {
            let module = &d.module;
            Diagnostic::error(
                ErrorCode::E1012,
                lstr!(en: "extern module '{module}' has no SystemVerilog source; 'volt {command}' needs its body"; tr: "'{module}' extern modülünün SystemVerilog kaynağı yok; 'volt {command}' gövdesine ihtiyaç duyar"),
                LabeledSpan::primary(d.name_span, lstr!(en: "instantiated, but its SystemVerilog is unknown"; tr: "örnekleniyor ama SystemVerilog'u bilinmiyor")),
                lstr!(en: "name the file that defines it: @source(\"rtl/{module}.sv\") extern module {module} {{ ... }}"; tr: "onu tanımlayan dosyayı yazın: @source(\"rtl/{module}.sv\") extern module {module} {{ ... }}"),
            )
            .with_note(
                NoteKind::Note,
                lstr!(en: "'volt build' and 'volt check' do not need it: they emit the instantiation only"; tr: "'volt build' ve 'volt check' buna ihtiyaç duymaz: yalnız örneklemeyi üretirler"),
            )
        })
        .collect()
}

// ═══ Dosya sistemi yer bulucusu ════════════════════════════════════

/// Proje içi yol çözümü: `base_dir`'e göre göreli yol, kök `root`.
/// `read_hex` (sürücü `FsTestFiles`) ve `@source` ortak kuralı.
pub fn resolve_in_project(
    base_dir: &Path,
    root: &Path,
    rel_path: &str,
) -> Result<PathBuf, TestFileError> {
    let depth = base_dir
        .strip_prefix(root)
        .map_or(0, |rel| rel.components().count());
    let parts = normalize_data_path(rel_path, depth).ok_or(TestFileError::OutsideProject)?;
    let path = parts
        .iter()
        .fold(base_dir.to_path_buf(), |acc, part| acc.join(part));
    // Sembolik bağ sözcüksel kuralı dolanmasın: gerçek yol da kökün
    // altında kalmalı.
    let real = path
        .canonicalize()
        .map_err(|err| TestFileError::NotFound(err.to_string()))?;
    if !real.starts_with(root) {
        return Err(TestFileError::OutsideProject);
    }
    if !real.is_file() {
        return Err(TestFileError::NotFound(
            lstr!(en: "not a file"; tr: "dosya değil"),
        ));
    }
    Ok(real)
}

/// `base_dir` için proje kökü: en yakın Volt.toml (base_dir onun altında
/// ise), yoksa `base_dir`'in kendisi. İkisi de kanonik.
pub fn project_root(base_dir: &Path) -> (PathBuf, PathBuf) {
    let base = base_dir
        .canonicalize()
        .unwrap_or_else(|_| base_dir.to_path_buf());
    // Yalnız kökün yeri gerekir (dosya okunmaz): Volt.toml'u okuyan
    // sürücü onu birimden önce tek okuyucuyla denetler (ADR-0161).
    let root = crate::find_manifest_dir(&base)
        .ok()
        .map(|r| r.canonicalize().unwrap_or(r))
        .filter(|root| base.starts_with(root))
        .unwrap_or_else(|| base.clone());
    (base, root)
}

/// Birim dosyalarına göre çözen yer bulucu (sürücü ve LSP).
pub struct FsSourceLocator {
    dirs: HashMap<FileId, PathBuf>,
}

impl FsSourceLocator {
    /// `files`: birim dosyaları (`LoadedUnit::files`).
    pub fn new(files: &[(FileId, PathBuf)]) -> Self {
        let dirs = files
            .iter()
            .map(|(fid, path)| {
                let dir = path
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
                (*fid, dir)
            })
            .collect();
        Self { dirs }
    }
}

impl SourceLocator for FsSourceLocator {
    fn locate(&self, file: FileId, rel_path: &str) -> Result<PathBuf, TestFileError> {
        let dir = self
            .dirs
            .get(&file)
            .cloned()
            .unwrap_or_else(|| PathBuf::from("."));
        let (base, root) = project_root(&dir);
        resolve_in_project(&base, &root, rel_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(src: &str) -> SourceFile {
        volt_syntax::parse(FileId(0), src).ast
    }

    const EXT: &str =
        "extern module Foo {\n    in  clk : clock\n    in  d   : u8\n    out q   : u8\n}\n";

    #[test]
    fn source_on_extern_with_string_args_is_clean() {
        let ast = parse(&format!(
            "@source(\"rtl/foo.sv\", \"rtl/foo_pkg.sv\")\n{EXT}"
        ));
        assert!(check_source_attributes(&ast).is_empty());
        let decls = extern_source_decls(&ast);
        assert_eq!(decls.len(), 1);
        let paths: Vec<&str> = decls[0].paths.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(paths, ["rtl/foo.sv", "rtl/foo_pkg.sv"]);
    }

    #[test]
    fn source_without_string_args_is_e0009() {
        for attr in [
            "@source",
            "@source()",
            "@source(foo)",
            "@source(path = \"x.sv\")",
        ] {
            let ast = parse(&format!("{attr}\n{EXT}"));
            let d = check_source_attributes(&ast);
            assert_eq!(d.len(), 1, "{attr}: {d:?}");
            assert_eq!(d[0].code.as_str(), "E0009", "{attr}");
        }
    }

    #[test]
    fn source_on_a_volt_module_is_e0009() {
        let ast = parse(
            "@source(\"m.sv\")\nmodule M {\n    in a : bool\n    out y : bool\n    y = a\n}\n",
        );
        let d = check_source_attributes(&ast);
        assert_eq!(d.len(), 1);
        assert!(
            d[0].message.contains("only to an 'extern module'"),
            "{}",
            d[0].message
        );
    }

    #[test]
    fn source_on_a_port_or_statement_is_e0009() {
        let port = parse(
            "module M {\n    @source(\"p.sv\")\n    in a : bool\n    out y : bool\n    y = a\n}\n",
        );
        let d = check_source_attributes(&port);
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!(d[0].code.as_str(), "E0009");
        let ext_port = parse("extern module X {\n    @source(\"p.sv\")\n    in a : bool\n}\n");
        assert_eq!(check_source_attributes(&ext_port).len(), 1);
    }

    #[test]
    fn missing_source_only_for_instantiated_externs() {
        let used = format!("{EXT}module Top {{\n    in  clk : clock\n    out y : u8\n    let f = Foo {{ clk: clk, d: 1 }}\n    y = f.q\n}}\n");
        let ast = parse(&used);
        let d = missing_sources(&ast, "test");
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].code.as_str(), "E1012");
        assert!(d[0].message.contains("'volt test'"), "{}", d[0].message);
        // Örneklenmeyen extern kaynaksız da sorun değil.
        assert!(missing_sources(&parse(EXT), "test").is_empty());
        // Kaynağı olan örneklenmiş extern sorun değil.
        let with = parse(&format!("@source(\"foo.sv\")\n{used}"));
        assert!(missing_sources(&with, "verify").is_empty());
    }

    /// ADR-0164: uzantıya göre sınıflandırma; tanınmayan uzantı derlenir.
    #[test]
    fn source_kind_follows_the_extension() {
        for (name, kind) in [
            ("rtl/fifo.sv", SourceKind::Compiled),
            ("rtl/old.v", SourceKind::Compiled),
            ("rtl/FIFO.SV", SourceKind::Compiled),
            ("rtl/net.vg", SourceKind::Compiled),
            ("rtl/checks.sva", SourceKind::Compiled),
            ("rtl/noext", SourceKind::Compiled),
            ("rtl/defs.svh", SourceKind::Header),
            ("rtl/defs.VH", SourceKind::Header),
            ("rom.hex", SourceKind::Data),
            ("rom.mem", SourceKind::Data),
            ("table.dat", SourceKind::Data),
            ("bits.bin", SourceKind::Data),
            ("init.TXT", SourceKind::Data),
            ("rom.init", SourceKind::Compiled),
            ("waivers.vlt", SourceKind::VerilatorConfig),
        ] {
            assert_eq!(source_kind(Path::new(name)), kind, "{name}");
        }
    }

    /// Yol bulucu: dosya sistemine bakmadan `/proj/<göreli yol>`.
    struct Fake;
    impl SourceLocator for Fake {
        fn locate(&self, _file: FileId, rel_path: &str) -> Result<PathBuf, TestFileError> {
            Ok(Path::new("/proj").join(rel_path))
        }
    }

    fn resolved(src: &str) -> Vec<ExternSourceFile> {
        let (files, diags) = resolve_extern_sources(&parse(src), &Fake);
        assert!(diags.is_empty(), "{diags:?}");
        files
    }

    fn places(files: &[ExternSourceFile]) -> Vec<(String, Option<String>)> {
        files
            .iter()
            .map(|f| (f.written.clone(), f.place.clone()))
            .collect()
    }

    /// Başlık ve veri dosyası, extern'in bütün dosyalarını tutan en derin
    /// dizine göre yerleşir; derlenen kaynak ve `.vlt` yer taşımaz.
    #[test]
    fn headers_and_data_are_placed_below_the_folder_of_the_externs_files() {
        let files = resolved(&format!(
            "@source(\"rtl/rom.sv\", \"rtl/rom.hex\", \"rtl/data/b.mem\", \"rtl/inc/d.svh\", \"rtl/w.vlt\")
{EXT}"
        ));
        assert_eq!(
            places(&files),
            [
                ("rtl/rom.sv".to_string(), None),
                ("rtl/rom.hex".to_string(), Some("rom.hex".to_string())),
                ("rtl/data/b.mem".to_string(), Some("data/b.mem".to_string())),
                ("rtl/inc/d.svh".to_string(), Some("inc/d.svh".to_string())),
                ("rtl/w.vlt".to_string(), None),
            ]
        );
        let kinds: Vec<SourceKind> = files.iter().map(|f| f.kind).collect();
        assert_eq!(
            kinds,
            [
                SourceKind::Compiled,
                SourceKind::Data,
                SourceKind::Data,
                SourceKind::Header,
                SourceKind::VerilatorConfig
            ]
        );
        // Dosyalar ayrı dizinlerdeyse ortak ata onları tutan dizindir.
        let spread = resolved(&format!(
            "@source(\"rtl/rom.sv\", \"mem/rom.hex\")
{EXT}"
        ));
        assert_eq!(spread[1].place.as_deref(), Some("mem/rom.hex"));
    }

    /// Aynı dosya iki extern'de aynı yere düşerse bir kez, başka yere
    /// düşerse iki kez döner; derlenen kaynak yolundan bir kez.
    #[test]
    fn the_same_file_is_returned_once_per_place() {
        let two = "extern module Bar {
    in  clk : clock
}
";
        let files = resolved(&format!(
            "@source(\"rtl/a.sv\", \"rtl/defs.svh\")
{EXT}@source(\"rtl/a.sv\", \"rtl/defs.svh\")
{two}"
        ));
        assert_eq!(files.len(), 2, "{files:?}");
        let files = resolved(&format!(
            "@source(\"rtl/a.sv\", \"rtl/defs.svh\")
{EXT}@source(\"lib/b.sv\", \"rtl/defs.svh\")
{two}"
        ));
        assert_eq!(
            places(&files),
            [
                ("rtl/a.sv".to_string(), None),
                ("rtl/defs.svh".to_string(), Some("defs.svh".to_string())),
                ("lib/b.sv".to_string(), None),
                ("rtl/defs.svh".to_string(), Some("rtl/defs.svh".to_string())),
            ]
        );
        assert!(placement_conflicts(&files).is_empty());
    }

    /// İki ayrı dosya aynı yere (ya da biri ötekinin dizinine) düşerse
    /// E1012; aynı dosya ya da farklı yerler sorun değil.
    #[test]
    fn two_files_at_one_place_are_e1012() {
        let two = "extern module Bar {
    in  clk : clock
}
";
        let files = resolved(&format!(
            "@source(\"a/a.sv\", \"a/rom.hex\")
{EXT}@source(\"b/b.sv\", \"b/ROM.hex\")
{two}"
        ));
        let d = placement_conflicts(&files);
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!(d[0].code.as_str(), "E1012");
        assert!(
            d[0].message.contains(
                "'b/ROM.hex' of extern module 'Bar' would be placed at 'ROM.hex' in the folder where the simulator and the solver run, the place of 'a/rom.hex' of extern module 'Foo'"
            ),
            "{}",
            d[0].message
        );
        let nested = resolved(&format!(
            "@source(\"a/a.sv\", \"a/data.txt\")
{EXT}@source(\"b/b.sv\", \"b/data.txt/x.hex\")
{two}"
        ));
        assert_eq!(placement_conflicts(&nested).len(), 1);
        // Dizin olacak yer sonra gelirse de.
        let nested_after = resolved(&format!(
            "@source(\"a/a.sv\", \"a/data.txt/x.hex\")
{EXT}@source(\"b/b.sv\", \"b/data.txt\")
{two}"
        ));
        assert_eq!(placement_conflicts(&nested_after).len(), 1);
        let apart = resolved(&format!(
            "@source(\"rom.sv\", \"a/rom.hex\", \"b/rom.hex\")
{EXT}"
        ));
        assert!(placement_conflicts(&apart).is_empty());
    }

    #[test]
    fn resolve_in_project_rejects_escapes_and_missing_files() {
        let dir = std::env::temp_dir().join(format!("volt-extern-src-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let inner = dir.join("proj").join("hw");
        std::fs::create_dir_all(inner.join("rtl")).unwrap();
        std::fs::write(inner.join("rtl").join("foo.sv"), "module Foo; endmodule\n").unwrap();
        std::fs::write(dir.join("outside.sv"), "").unwrap();
        let root = dir.join("proj").canonicalize().unwrap();
        let base = inner.canonicalize().unwrap();
        assert!(resolve_in_project(&base, &root, "rtl/foo.sv").is_ok());
        assert!(resolve_in_project(&base, &root, "../hw/rtl/foo.sv").is_ok());
        assert_eq!(
            resolve_in_project(&base, &root, "../../outside.sv"),
            Err(TestFileError::OutsideProject)
        );
        assert!(matches!(
            resolve_in_project(&base, &root, "rtl/nope.sv"),
            Err(TestFileError::NotFound(_))
        ));
        assert!(matches!(
            resolve_in_project(&base, &root, "rtl"),
            Err(TestFileError::NotFound(_))
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
