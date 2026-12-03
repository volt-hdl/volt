//! Hataya kapalı davranış matrisi (ADR-0160, ADR-0161; #538, #222).
//!
//! Her satır bir proje fikstürü, bir komut ve beklenen sonuçtur: çıkış
//! kodu ve çıktıda geçmesi (geçmemesi) gereken satırlar. Satırlar
//! "hiçbir şey" ve "okunamayan girdi" durumlarıdır: bir Volt komutu
//! Volt.toml'u okuyamadığında, gösterilen yolu bulamadığında ya da hiç test
//! koşmadığında başarı (çıkış 0, `test result: ok`) bildirmez.
//!
//! - Volt.toml'un her alanı × (doğru, tek tırnak, çok satırlı dizi, yanlış
//!   tip, bilinmeyen anahtar, bozuk dosya): alanı okuyan komutun çıktısı.
//! - Dosyanın bütünü: UTF-16, UTF-8 BOM, boşluklu başlık, noktalı anahtar,
//!   satır içi tablo, bilinmeyen bölüm, yinelenen anahtar.
//! - `volt test`: hiç test (süzgeçsiz ve süzgeçli), var olmayan yol, ad
//!   kuralı dışı dosya, test bloğu olmayan dosya.
//! - Argümansız `volt check`: test dosyalarını `volt test` ile aynı
//!   keşifle bulur (bozuk `paths`'te denetimsiz geçmez).
//! - Projeyi okuyan öteki komutlar (`run`, `verify`, `check-regmap`):
//!   Volt.toml geçidinde, işe başlamadan durur; JSON zarfı komutun adını
//!   ve süresini taşır.
//!
//! Araç gerekmez ve kurulu araç sonucu değiştirmez: komut boş `PATH` ile,
//! `VOLT_VERILATOR` silinmiş koşar (`cli_tests.rs`'in "araç yok" testleri
//! gibi). `VOLT_VERILATOR`'ı var olmayan bir yola yöneltmek yetmez: arama
//! o zaman `PATH`'e düşer (`volt-tools`), Verilator'ın kurulu olduğu CI
//! işinde testler koşup 0 ile biterdi. Testi bulan koşu `running N tests`
//! basar ve `error: Verilator not found` ile 3 verir; bu matriste 3 yalnız
//! bunu anlatır, başka bir 3 (örneğin koşturulamayan bir benzetim ikilisi)
//! satırı geçirmez. Hiç test koşmayan yol Verilator'dan önce karar verir.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Sub'ı örnekleyen Top; Sub'da uygulanmayan `@budget` (W0021).
const SUB: &str =
    "@budget(lut = 5000)\npub module Sub {\n    in  a : u8\n    out y : u8\n    y = a + 1\n}\n";
const TOP: &str = "use sub::Sub;\npub module Top {\n    in  a : u8\n    out y : u8\n    let s = Sub { a: a }\n    y = s.y\n}\n";
/// Çıkış 3 bekleyen satırın çıktısında bulunması gereken satır: koşu
/// testleri buldu, Verilator'a vardı ve onu bulamadı.
const NO_VERILATOR: &str = "error: Verilator not found";
/// Geçerli bir test: bulunursa `running 1 tests`.
const GOOD_TEST: &str = "use sub::Sub;\ntest \"sub adds one\" {\n    let d = Sub { };\n    d.a = 1;\n    step(1);\n    assert_eq(d.y, 2);\n}\n";
/// Tanımsız port (E8502): denetlenirse çıkış 1.
const BAD_TEST: &str = "use sub::Sub;\ntest \"sub adds one\" {\n    let d = Sub { };\n    d.a = 1;\n    step(1);\n    assert_eq(d.nope, 2);\n}\n";
/// Test bloğu olmayan `*_test.volt`.
const NO_BLOCK: &str = "use sub::Sub;\n";
/// İki geçerli test.
const TWO_TESTS: &str = "use sub::Sub;\ntest \"sub adds one\" {\n    let d = Sub { };\n    d.a = 1;\n    step(1);\n    assert_eq(d.y, 2);\n}\ntest \"sub adds one to two\" {\n    let d = Sub { };\n    d.a = 2;\n    step(1);\n    assert_eq(d.y, 3);\n}\n";

const PACKAGE: &str = "[package]\nname = \"p\"\nsrc = \"rtl\"\ntop = \"Top\"\n";

/// Testlerin yeri.
#[derive(Clone, Copy)]
enum Tests {
    /// `tests/m_test.volt` (içerik verilir).
    At(&'static str),
    /// `tests/test_m.volt`: ad kuralı dışında, geçerli bir test.
    Misnamed,
    /// Hiç test dosyası yok.
    None,
}

struct Row {
    name: String,
    manifest: Option<Vec<u8>>,
    tests: Tests,
    args: Vec<String>,
    /// `--lang en` verilmez, `VOLT_LANG` silinir: dil Volt.toml'dan.
    lang_from_manifest: bool,
    exit: u8,
    has: Vec<String>,
    lacks: Vec<String>,
}

fn row(name: &str, manifest: &str, args: &[&str], exit: u8) -> Row {
    Row {
        name: name.to_string(),
        manifest: Some(manifest.as_bytes().to_vec()),
        tests: Tests::At(GOOD_TEST),
        args: args.iter().map(|a| a.to_string()).collect(),
        lang_from_manifest: false,
        exit,
        has: Vec::new(),
        lacks: Vec::new(),
    }
}

impl Row {
    fn has(mut self, s: &str) -> Row {
        self.has.push(s.to_string());
        self
    }
    fn lacks(mut self, s: &str) -> Row {
        self.lacks.push(s.to_string());
        self
    }
    fn tests(mut self, t: Tests) -> Row {
        self.tests = t;
        self
    }
    fn bytes(mut self, b: Vec<u8>) -> Row {
        self.manifest = Some(b);
        self
    }
    fn no_manifest(mut self) -> Row {
        self.manifest = None;
        self
    }
    fn lang_from_manifest(mut self) -> Row {
        self.lang_from_manifest = true;
        self
    }
}

/// Satırın proje kopyası; düşse de silinir.
struct Project(PathBuf);

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().expect("üst dizin")).expect("dizin");
    std::fs::write(path, bytes).expect("yaz");
}

fn project(group: &str, r: &Row) -> Project {
    let dir = std::env::temp_dir().join(format!(
        "volt-failclosed-{group}-{}-{}",
        r.name,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    // `.git` tavanı: Volt.toml araması bu dizinin üstüne çıkmaz (ADR-0061).
    std::fs::create_dir_all(dir.join(".git")).expect(".git");
    write(&dir.join("rtl/sub.volt"), SUB.as_bytes());
    write(&dir.join("rtl/top.volt"), TOP.as_bytes());
    match r.tests {
        Tests::At(text) => write(&dir.join("tests/m_test.volt"), text.as_bytes()),
        Tests::Misnamed => write(&dir.join("tests/test_m.volt"), GOOD_TEST.as_bytes()),
        Tests::None => std::fs::create_dir_all(dir.join("tests")).expect("tests"),
    }
    if let Some(m) = &r.manifest {
        write(&dir.join("Volt.toml"), m);
    }
    Project(dir)
}

/// Satırı koşturur; uymuyorsa nedenini döndürür.
fn run(group: &str, r: &Row) -> Option<String> {
    let p = project(group, r);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_volt"));
    cmd.current_dir(&p.0)
        .env("VOLT_TOOL_BACKEND", "local")
        .env("PATH", "")
        .env_remove("VOLT_VERILATOR")
        .env("NO_COLOR", "1")
        .env_remove("VOLT_MANIFEST_DIR")
        .env_remove("VOLT_LANG");
    if !r.lang_from_manifest {
        cmd.args(["--lang", "en"]);
    }
    let out = cmd.args(&r.args).output().expect("volt çalışmalı");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
    .replace('\\', "/");
    let mut why = Vec::new();
    if out.status.code() != Some(i32::from(r.exit)) {
        why.push(format!("exit {:?}, expected {}", out.status.code(), r.exit));
    }
    let tool_step = (r.exit == 3).then_some(NO_VERILATOR);
    for s in r.has.iter().map(String::as_str).chain(tool_step) {
        if !text.contains(s) {
            why.push(format!("missing `{s}`"));
        }
    }
    for s in &r.lacks {
        if text.contains(s.as_str()) {
            why.push(format!("unexpected `{s}`"));
        }
    }
    (!why.is_empty()).then(|| {
        format!(
            "[{group}] {} (volt {}): {}\n{}",
            r.name,
            r.args.join(" "),
            why.join("; "),
            text.lines()
                .map(|l| format!("    | {l}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    })
}

fn check_rows(group: &str, rows: Vec<Row>) {
    let failures: Vec<String> = rows.iter().filter_map(|r| run(group, r)).collect();
    assert!(
        failures.is_empty(),
        "{} of {} rows failed:\n{}",
        failures.len(),
        rows.len(),
        failures.join("\n")
    );
}

/// `[package]` metni, `key` satırı `line` ile değiştirilmiş.
fn package_with(key: &str, line: &str) -> String {
    PACKAGE
        .lines()
        .map(|l| {
            if l.starts_with(&format!("{key} =")) {
                line.to_string()
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

const NOT_TOML: &str = "is not valid TOML";

// ═══ Volt.toml alanları × biçimler ═════════════════════════════════════

#[test]
fn package_name_forms() {
    let build = &["build"];
    check_rows(
        "name",
        vec![
            row("ok", &package_with("name", "name = \"p\""), build, 0)
                .has("Compiling rtl/top.volt"),
            row(
                "single_quote",
                &package_with("name", "name = 'p'"),
                build,
                0,
            )
            .has("Compiling rtl/top.volt"),
            row(
                "multiline_array",
                &package_with("name", "name = [\n    \"p\",\n]"),
                build,
                4,
            )
            .has("error: 'name' in [package] of Volt.toml must be a string")
            .lacks("Compiling"),
            row("wrong_type", &package_with("name", "name = 5"), build, 4)
                .has("error: 'name' in [package] of Volt.toml must be a string, not an integer")
                .has("┌─ Volt.toml:2:8"),
            row(
                "unknown_key",
                &package_with("name", "nmae = \"p\""),
                build,
                4,
            )
            .has("error[W0025]: unknown key 'nmae' in [package] of Volt.toml")
            .has("did you mean 'name'?")
            .lacks("Compiling"),
            row("broken", &package_with("name", "name = \"p"), build, 4)
                .has(NOT_TOML)
                .has("┌─ Volt.toml:2:")
                .lacks("Compiling"),
        ],
    );
}

#[test]
fn package_src_forms() {
    let build = &["build"];
    check_rows(
        "src",
        vec![
            row("ok", &package_with("src", "src = \"rtl\""), build, 0)
                .has("Compiling rtl/top.volt"),
            row(
                "single_quote",
                &package_with("src", "src = 'rtl'"),
                build,
                0,
            )
            .has("Compiling rtl/top.volt"),
            row(
                "multiline_array",
                &package_with("src", "src = [\n    \"rtl\",\n]"),
                build,
                4,
            )
            .has("error: 'src' in [package] of Volt.toml must be a string, not a list"),
            row("wrong_type", &package_with("src", "src = 5"), build, 4)
                .has("error: 'src' in [package] of Volt.toml must be a string, not an integer"),
            row(
                "unknown_key",
                &package_with("src", "scr = \"rtl\""),
                build,
                4,
            )
            .has("error[W0025]: unknown key 'scr' in [package] of Volt.toml")
            .has("did you mean 'src'?")
            .lacks("no .volt source files"),
            row("broken", &package_with("src", "src = \"rtl"), build, 4)
                .has(NOT_TOML)
                .lacks("Compiling"),
        ],
    );
}

#[test]
fn package_top_forms() {
    let build = &["build"];
    check_rows(
        "top",
        vec![
            row("ok", &package_with("top", "top = \"Sub\""), build, 0)
                .has("build/rtl/Sub.sv")
                .lacks("Top.sv"),
            row("single_quote", &package_with("top", "top = 'Sub'"), build, 0)
                .has("build/rtl/Sub.sv")
                .lacks("Top.sv"),
            row("single_quote_list", &package_with("top", "top = ['Sub']"), build, 0)
                .has("build/rtl/Sub.sv")
                .lacks("Top.sv"),
            // #222'nin sınırda bulgusu: çok satırlı dizi boş okunuyor, Volt
            // tek adayı (Top) sessizce seçiyordu (cli-contract §4a).
            row(
                "multiline_array",
                &package_with("top", "top = [\n    \"Sub\",\n]"),
                build,
                0,
            )
            .has("build/rtl/Sub.sv")
            .lacks("Top.sv"),
            row("wrong_type", &package_with("top", "top = 5"), build, 4)
                .has("error: 'top' in [package] of Volt.toml must be a string or a list of strings, not an integer"),
            row("empty_list", &package_with("top", "top = []"), build, 4)
                .has("error: 'top' in [package] of Volt.toml is an empty list")
                .lacks("Top.sv"),
            row("unknown_key", &package_with("top", "tpo = \"Sub\""), build, 4)
                .has("error[W0025]: unknown key 'tpo' in [package] of Volt.toml")
                .has("did you mean 'top'?")
                .lacks("Top.sv"),
            row("broken", &package_with("top", "top = \"Sub"), build, 4)
                .has(NOT_TOML)
                .lacks(".sv"),
        ],
    );
}

#[test]
fn test_paths_forms() {
    let test = &["test"];
    let with = |line: &str| format!("{PACKAGE}\n[test]\n{line}\n");
    check_rows(
        "paths",
        vec![
            row("ok", &with("paths = [\"tests\"]"), test, 3).has("running 1 tests"),
            row("single_quote", &with("paths = ['tests']"), test, 3).has("running 1 tests"),
            row(
                "multiline_array",
                &with("paths = [\n    \"tests\",\n]"),
                test,
                3,
            )
            .has("running 1 tests"),
            row("file_entry", &with("paths = [\"tests/m_test.volt\"]"), test, 3)
                .has("running 1 tests"),
            row("dot_relative", &with("paths = [\"./tests\"]"), test, 3).has("running 1 tests"),
            row("wrong_type_int", &with("paths = 5"), test, 4)
                .has("error: 'paths' in [test] of Volt.toml must be a list of strings, not an integer")
                .lacks("test result: ok"),
            row("wrong_type_bool", &with("paths = true"), test, 4)
                .has("must be a list of strings, not a boolean"),
            row("wrong_type_string", &with("paths = \"tests\""), test, 4)
                .has("must be a list of strings, not a string"),
            row("wrong_item_type", &with("paths = [\"tests\", 5]"), test, 4)
                .has("must be a list of strings"),
            row("empty_list", &with("paths = []"), test, 4)
                .has("error: 'paths' in [test] of Volt.toml is an empty list")
                .lacks("test result: ok"),
            row("missing_dir", &with("paths = [\"tset\"]"), test, 4)
                .has("error: 'tset' in [test] paths of Volt.toml does not exist")
                .has("┌─ Volt.toml:")
                .lacks("test result: ok"),
            // Biri yanlış yazılmış: öteki koşsa da sessizce atlanmaz.
            row("one_missing", &with("paths = [\"tests\", \"tset\"]"), test, 4)
                .has("'tset' in [test] paths of Volt.toml does not exist")
                .lacks("running"),
            row("not_a_test_file", &with("paths = [\"rtl/sub.volt\"]"), test, 4)
                .has("'rtl/sub.volt' in [test] paths of Volt.toml is a file whose name does not end in _test.volt"),
            row("unknown_key", &with("pahts = [\"tests\"]"), test, 4)
                .has("error[W0025]: unknown key 'pahts' in [test] of Volt.toml")
                .has("did you mean 'paths'?")
                .lacks("running"),
            row("unknown_section", &format!("{PACKAGE}\n[tset]\npaths = [\"tests\"]\n"), test, 4)
                .has("error[W0025]: unknown section [tset] in Volt.toml")
                .has("did you mean [test]?"),
            row("spaced_header", &format!("{PACKAGE}\n[ test ]\npaths = [\"other\"]\n"), test, 4)
                .has("'other' in [test] paths of Volt.toml does not exist"),
            row("quoted_key", &format!("{PACKAGE}\n[test]\n\"paths\" = [\"other\"]\n"), test, 4)
                .has("'other' in [test] paths of Volt.toml does not exist"),
            row("broken", &with("paths = [\"tests\""), test, 4)
                .has(NOT_TOML)
                .lacks("running"),
        ],
    );
}

#[test]
fn lint_unenforced_attributes_forms() {
    let build = &["build", "rtl/sub.volt"];
    let with = |line: &str| format!("{PACKAGE}\n[lint]\n{line}\n");
    check_rows(
        "lint",
        vec![
            row("ok", &with("unenforced_attributes = \"allow\""), build, 0).lacks("W0021"),
            row("warn", &with("unenforced_attributes = \"warn\""), build, 0).has("warning[W0021]"),
            row("single_quote", &with("unenforced_attributes = 'allow'"), build, 0)
                .lacks("W0021"),
            row(
                "multiline_array",
                &with("unenforced_attributes = [\n    \"allow\",\n]"),
                build,
                4,
            )
            .has("error: 'unenforced_attributes' in [lint] of Volt.toml must be a string, not a list"),
            row("wrong_type", &with("unenforced_attributes = true"), build, 4)
                .has("must be a string, not a boolean"),
            row("unknown_value", &with("unenforced_attributes = \"alow\""), build, 4)
                .has("error: 'unenforced_attributes' in [lint] of Volt.toml is \"alow\"; Volt reads \"allow\" or \"warn\"")
                .lacks("Compiling"),
            row("unknown_key", &with("unenforced_attribute = \"allow\""), build, 4)
                .has("error[W0025]: unknown key 'unenforced_attribute' in [lint] of Volt.toml"),
            row("broken", &with("unenforced_attributes = \"allow"), build, 4).has(NOT_TOML),
        ],
    );
}

#[test]
fn ui_lang_forms() {
    let build = &["build"];
    let with = |line: &str| format!("{PACKAGE}\n[ui]\n{line}\n");
    check_rows(
        "lang",
        vec![
            row("ok", &with("lang = \"tr\""), build, 0)
                .lang_from_manifest()
                .has("Derleniyor rtl/top.volt"),
            row("upper_case", &with("lang = \"TR\""), build, 0)
                .lang_from_manifest()
                .has("Derleniyor"),
            row("single_quote", &with("lang = 'tr'"), build, 0)
                .lang_from_manifest()
                .has("Derleniyor"),
            row(
                "multiline_array",
                &with("lang = [\n    \"tr\",\n]"),
                build,
                4,
            )
            .lang_from_manifest()
            .has("error: 'lang' in [ui] of Volt.toml must be a string, not a list"),
            row("wrong_type", &with("lang = 1"), build, 4)
                .lang_from_manifest()
                .has("must be a string, not an integer"),
            row("unknown_value", &with("lang = \"de\""), build, 4)
                .lang_from_manifest()
                .has("error: 'lang' in [ui] of Volt.toml is \"de\"; Volt reads \"en\" or \"tr\""),
            row("unknown_key", &with("lnag = \"tr\""), build, 4)
                .lang_from_manifest()
                .has("[W0025]"),
            row("broken", &with("lang = \"tr"), build, 4)
                .lang_from_manifest()
                .has(NOT_TOML),
            // Projeyi okumayan komut yalnız dili okur; okuyamazsa İngilizce
            // sürer (bakımcı kararı, ADR-0161).
            row(
                "explain_falls_back",
                &with("lang = \"de\""),
                &["explain", "W0025"],
                0,
            )
            .lang_from_manifest()
            .has("Unknown key or section in Volt.toml"),
        ],
    );
}

// ═══ Dosyanın bütünü ═══════════════════════════════════════════════════

fn utf16(text: &str) -> Vec<u8> {
    let mut out = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

#[test]
fn whole_file_forms() {
    let build = &["build"];
    let file_mode = &["build", "rtl/sub.volt"];
    let mut bom = vec![0xEF, 0xBB, 0xBF];
    bom.extend_from_slice(PACKAGE.as_bytes());
    check_rows(
        "file",
        vec![
            // #222: bozuk Volt.toml dosya kipinde de yok sayılmaz.
            row("not_toml_project", "this is { not toml\n", build, 4).has(NOT_TOML),
            row("not_toml_file_mode", "this is { not toml\n", file_mode, 4)
                .has(NOT_TOML)
                .lacks("Compiling"),
            row("not_toml_check", "this is { not toml\n", &["check", "rtl/sub.volt"], 4)
                .has(NOT_TOML)
                .lacks("Result"),
            row("not_toml_test", "this is { not toml\n", &["test"], 4)
                .has(NOT_TOML)
                .lacks("running"),
            row("broken_header", &format!("{PACKAGE}[test\npaths = [\"x\"]\n"), build, 4)
                .has(NOT_TOML),
            row("duplicate_key", "[package]\nname = \"p\"\nsrc = \"rtl\"\ntop = \"Sub\"\ntop = \"Top\"\n", build, 4)
                .has(NOT_TOML)
                .lacks(".sv"),
            row("utf16", "", build, 4)
                .bytes(utf16(PACKAGE))
                .has("Volt.toml is not UTF-8 text (it is saved as UTF-16)")
                .lacks("no Volt.toml was found"),
            row("utf16_file_mode", "", file_mode, 4)
                .bytes(utf16(PACKAGE))
                .has("is not UTF-8 text"),
            row("utf16_test", "", &["test"], 4)
                .bytes(utf16(PACKAGE))
                .has("is not UTF-8 text")
                .lacks("test result: ok"),
            row("utf8_bom", "", build, 0)
                .bytes(bom)
                .has("Compiling rtl/top.volt")
                .lacks("W0025"),
            row("spaced_header", "[ package ]\nname = \"p\"\nsrc = \"rtl\"\ntop = \"Top\"\n", build, 0)
                .has("Compiling rtl/top.volt"),
            row("dotted_keys", "package.name = \"p\"\npackage.src = \"rtl\"\npackage.top = \"Top\"\n", build, 0)
                .has("Compiling rtl/top.volt"),
            row("inline_table", "package = { name = \"p\", src = \"rtl\", top = \"Top\" }\n", build, 0)
                .has("Compiling rtl/top.volt"),
            row("hash_in_string", "[package]\nname = \"p#1\"\nsrc = \"rtl\"  # comment\ntop = \"Top\"\n", build, 0)
                .has("Compiling rtl/top.volt"),
            row("top_level_key", &format!("edition = \"2026\"\n{PACKAGE}"), build, 4)
                .has("error[W0025]: key 'edition' outside a section in Volt.toml"),
            row("dependencies", &format!("{PACKAGE}\n[dependencies]\nuart = \"1.0\"\n"), build, 4)
                .has("error[W0025]: [dependencies] in Volt.toml: package management is not available yet"),
            row("unknown_section", &format!("{PACKAGE}\n[pakage]\nname = \"q\"\n"), build, 4)
                .has("error[W0025]: unknown section [pakage] in Volt.toml"),
            row("subtable", "[package]\nname = \"p\"\nsrc = \"rtl\"\ntop = \"Top\"\n[package.extra]\nx = 1\n", build, 4)
                .has("error[W0025]: unknown key 'extra' in [package] of Volt.toml"),
            // Dosya kipinde JSON: W0025 zarfta, hata şiddetiyle.
            row("json_unknown_key", &package_with("src", "scr = \"rtl\""), &["check", "--format", "json", "rtl/sub.volt"], 4)
                .has("\"code\": \"W0025\"")
                .has("\"severity\": \"error\""),
            row("no_manifest_file_mode", "", file_mode, 0)
                .no_manifest()
                .has("Compiling rtl/sub.volt"),
        ],
    );
}

// ═══ volt test: hiç test koşmayan koşu ═════════════════════════════════

#[test]
fn volt_test_that_runs_no_test_fails() {
    let test = &["test"];
    let paths = format!("{PACKAGE}\n[test]\npaths = [\"tests\"]\n");
    check_rows(
        "notest",
        vec![
            row("no_test_file", PACKAGE, test, 2)
                .tests(Tests::None)
                .has("running 0 tests")
                .has("error: no test ran: no *_test.volt file was found in this project")
                .lacks("test result: ok"),
            row("no_test_file_paths", &paths, test, 2)
                .tests(Tests::None)
                .has("error: no test ran: no *_test.volt file was found in tests (the [test] paths of Volt.toml)")
                .has("= help: write the tests in a file whose name ends in _test.volt under these paths, or correct [test] paths in Volt.toml"),
            row("misnamed", PACKAGE, test, 2)
                .tests(Tests::Misnamed)
                .has("error: no test ran")
                .lacks("test result: ok"),
            row("misnamed_paths", &paths, test, 2)
                .tests(Tests::Misnamed)
                .has("error: no test ran"),
            row("no_block", PACKAGE, test, 2)
                .tests(Tests::At(NO_BLOCK))
                .has("error: no test ran: 1 *_test.volt file in this project, none with a test block")
                .lacks("test result: ok"),
            row("no_block_given", PACKAGE, &["test", "tests/m_test.volt"], 2)
                .tests(Tests::At(NO_BLOCK))
                .has("error: no test ran: tests/m_test.volt has no test block"),
            row("no_project", "", test, 2)
                .no_manifest()
                .tests(Tests::None)
                .has("error: no test ran: no *_test.volt file was found in this folder"),
            row("filter_matches_nothing", PACKAGE, &["test", "nomatch_filter"], 2)
                .has("error: no test matches 'nomatch_filter' (1 test in this project)")
                .lacks("test result: ok"),
            row("filter_matches_nothing_of_two", PACKAGE, &["test", "nomatch_filter"], 2)
                .tests(Tests::At(TWO_TESTS))
                .has("error: no test matches 'nomatch_filter' (2 tests in this project)"),
            // Süzgeç verildi ama süzülecek test yok: neden "süzgeç eşleşmedi"
            // değil, testin yokluğudur.
            row("filter_but_no_test_file", PACKAGE, &["test", "adds"], 2)
                .tests(Tests::None)
                .has("error: no test ran: no *_test.volt file was found in this project")
                .lacks("no test matches"),
            row("filter_but_no_block", PACKAGE, &["test", "adds"], 2)
                .tests(Tests::At(NO_BLOCK))
                .has("error: no test ran: 1 *_test.volt file in this project, none with a test block")
                .lacks("no test matches"),
            row("filter_matches", PACKAGE, &["test", "adds"], 3).has("running 1 tests"),
            row("explicit_file", PACKAGE, &["test", "tests/m_test.volt"], 3)
                .has("running 1 tests"),
        ],
    );
}

// ═══ Argümansız volt check: aynı keşif ═════════════════════════════════

#[test]
fn project_check_sees_the_test_files_volt_test_sees() {
    let check = &["check"];
    let with = |line: &str| format!("{PACKAGE}\n[test]\n{line}\n");
    check_rows(
        "check",
        vec![
            row("ok", &with("paths = [\"tests\"]"), check, 1)
                .tests(Tests::At(BAD_TEST))
                .has("Checking tests/m_test.volt")
                .has("error[E8502]"),
            // #538: tek tırnakla test dosyası denetlenmeden geçiyordu.
            row("single_quote", &with("paths = ['tests']"), check, 1)
                .tests(Tests::At(BAD_TEST))
                .has("Checking tests/m_test.volt")
                .has("error[E8502]"),
            row(
                "multiline_array",
                &with("paths = [\n    \"tests\",\n]"),
                check,
                1,
            )
            .tests(Tests::At(BAD_TEST))
            .has("error[E8502]"),
            row("missing_dir", &with("paths = [\"tset\"]"), check, 4)
                .tests(Tests::At(BAD_TEST))
                .has("'tset' in [test] paths of Volt.toml does not exist")
                .lacks("Result 0 error(s)"),
            row("wrong_type", &with("paths = 5"), check, 4)
                .tests(Tests::At(BAD_TEST))
                .has("must be a list of strings"),
        ],
    );
}

// ═══ Projeyi okuyan öteki komutlar ═════════════════════════════════════

/// `run`, `verify` ve `check-regmap` de Volt.toml'u işe başlamadan okur
/// (ADR-0160 §2, ADR-0161): okunamayan dosya çıkış kodu 4, komutun ilk
/// satırı (`Compiling`, `Verifying`, `Checking`) basılmadan. JSON
/// biçiminde W0025 zarfı komutun adını ve hata sayısını taşır.
#[test]
fn every_project_reading_command_stops_at_the_volt_toml_gate() {
    let broken = "this is { not toml\n";
    let unknown_key = package_with("src", "scr = \"rtl\"");
    let regmap = |args: &[&'static str]| -> Vec<&'static str> {
        args.iter()
            .copied()
            .chain(["--against", "build/sw/Sub.json"])
            .collect()
    };
    check_rows(
        "gate",
        vec![
            row("run", broken, &["run", "rtl/sub.volt"], 4)
                .has(NOT_TOML)
                .lacks("Compiling"),
            row("verify", broken, &["verify", "rtl/sub.volt"], 4)
                .has(NOT_TOML)
                .lacks("Verifying"),
            row(
                "check_regmap",
                broken,
                &regmap(&["check-regmap", "rtl/sub.volt"]),
                4,
            )
            .has(NOT_TOML)
            .lacks("Checking"),
            row(
                "verify_json",
                &unknown_key,
                &["verify", "--format", "json", "rtl/sub.volt"],
                4,
            )
            .has("\"command\": \"verify\"")
            .has("\"code\": \"W0025\"")
            .has("\"errors\": 1")
            .has("\"warnings\": 0"),
            row(
                "check_regmap_json",
                &unknown_key,
                &regmap(&["check-regmap", "--format", "json", "rtl/sub.volt"]),
                4,
            )
            .has("\"command\": \"check-regmap\"")
            .has("\"code\": \"W0025\"")
            .has("\"errors\": 1")
            .has("\"warnings\": 0"),
        ],
    );
}

/// JSON zarfının `duration_ms`'i komutun başından sayılır, Volt.toml'u
/// okumak dahil. 8 MB'lık bir Volt.toml'u okumak milisaniyeler sürer
/// (debug derlemede yaklaşık 170 ms); süre zarf yazılırken başlasaydı 0
/// çıkardı. Alt sınır yalnız gerçek işin süresidir: yavaş makine onu
/// büyütür, testi düşürmez.
#[test]
fn json_duration_counts_from_the_start_of_the_command() {
    let mut manifest = package_with("src", "scr = \"rtl\"");
    let comment = format!("# {}\n", "x".repeat(78));
    manifest.push_str(&comment.repeat(100_000));
    let r = row(
        "duration",
        &manifest,
        &["check", "--format", "json", "rtl/sub.volt"],
        4,
    );
    let p = project("gate", &r);
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .current_dir(&p.0)
        .env("VOLT_TOOL_BACKEND", "local")
        .env("PATH", "")
        .env_remove("VOLT_VERILATOR")
        .env("NO_COLOR", "1")
        .env_remove("VOLT_MANIFEST_DIR")
        .env_remove("VOLT_LANG")
        .args(["--lang", "en"])
        .args(&r.args)
        .output()
        .expect("volt çalışmalı");
    assert_eq!(out.status.code(), Some(4));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON zarfı");
    assert_eq!(json["diagnostics"][0]["code"], "W0025", "{json}");
    let ms = json["duration_ms"].as_u64().expect("duration_ms");
    assert!(
        ms > 0,
        "duration_ms 0: süre komutun başından sayılmıyor\n{json}"
    );
}
