//! Volt.toml'un tek okuyucusu (ADR-0161; ADR-0160 §2).
//!
//! Dosya bir kez, gerçek bir TOML ayrıştırıcısıyla (`toml` crate'i)
//! okunur; bütün geçitler (proje kipi, test keşfi, `[lint]`, `[ui] lang`,
//! LSP) bu okuyucunun sonucunu okur, dosyayı yeniden ayrıştırmaz
//! (ADR-0137). Okunan bölümler ve anahtarlar [`SCHEMA`]'dadır; W0025 da
//! oradan beslenir.
//!
//! Hataya kapalı (ADR-0160): okuyucu, okuyamadığı ya da tanımadığı hiçbir
//! şeyi varsayılana düşürmez. Geçersiz TOML, UTF-8 olmayan dosya, bilinen
//! anahtarın yanlış tipi ya da tanınmayan değeri ve bilinmeyen anahtar ya
//! da bölüm (W0025, hata şiddetiyle) bir [`ManifestError`]'dır; sürücü onu
//! basar ve çıkış kodu 4 ile durur (cli-contract §2).

use std::ops::Range;
use std::path::{Path, PathBuf};

use toml::de::{DeTable, DeValue};
use toml::Spanned;
use volt_diagnostics::{lstr, Diagnostic, LabeledSpan, Lang, PlainError};
use volt_span::{FileId, SourceMap, Span};

use crate::{SearchStop, UnenforcedLint};

/// Okunan bölümler ve anahtarları — okuyucunun şeması. W0025 bilinmeyen
/// anahtar ve bölümü bu listeye göre söyler (tek kaynak, ADR-0137).
pub const SCHEMA: &[(&str, &[&str])] = &[
    ("package", &["name", "src", "top"]),
    ("test", &["paths"]),
    ("lint", &["unenforced_attributes"]),
    ("ui", &["lang"]),
];

/// Hata konumlarının dosyası: Volt.toml, hatanın kendi kaynak
/// haritasındaki ilk (tek) dosya.
const FILE: FileId = FileId(0);

/// `[test] paths`'in bir girdisi ve Volt.toml'daki yeri (var olmayan yol
/// hatası oraya işaret eder).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestPath {
    pub path: PathBuf,
    pub span: Range<u32>,
}

/// Okunmuş, denetlenmiş Volt.toml.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub root: PathBuf,
    pub name: Option<String>,
    /// Kaynak kök dizini, `root`'a göre (varsayılan `src`).
    pub src: PathBuf,
    /// `[lint] unenforced_attributes` (ADR-0048); varsayılan `warn`.
    pub lint_unenforced: UnenforcedLint,
    /// `[test] paths = ["tests", ...]` (ADR-0089): `volt test`'in tarayacağı
    /// yollar, `root`'a göre. `None`: bütün proje (varsayılan). Liste boş
    /// olamaz.
    pub test_paths: Option<Vec<TestPath>>,
    /// `[package] top = "Soc"` ya da `top = ["A", "B"]` (ADR-0095):
    /// argümansız `volt build/run/verify`'ın üst modül(ler)i. `None`:
    /// hiç örneklenmemiş modülden çıkarılır. Liste boş olamaz.
    pub top: Option<Vec<String>>,
    /// `[ui] lang` (ADR-0004).
    pub lang: Option<Lang>,
    /// Dosyanın metni (BOM'suz): sonradan bulunan hata (var olmayan test
    /// yolu) dosyadaki yere işaret eder.
    pub text: String,
}

/// Okuyucunun bulduğu sorun.
#[derive(Debug, Clone)]
pub enum Problem {
    /// Kodlu tanı: W0025 (bilinmeyen anahtar ya da bölüm), hata şiddetiyle.
    Diag(Diagnostic),
    /// Kodsuz hata: geçersiz TOML, kodlama, tip, değer.
    Plain(PlainError),
}

impl Problem {
    fn start(&self) -> u32 {
        match self {
            Problem::Diag(d) => d.primary_span().map_or(0, |s| s.span.start),
            Problem::Plain(p) => p.at.as_ref().map_or(0, |s| s.span.start),
        }
    }
}

/// Okunamayan Volt.toml: dosya, metni (UTF-8 ise) ve sorunlar.
#[derive(Debug, Clone)]
pub struct ManifestError {
    /// Volt.toml'un yolu.
    pub path: PathBuf,
    /// UTF-8 metni (BOM'suz); okunamadıysa ya da UTF-8 değilse `None`.
    pub text: Option<String>,
    /// En az bir sorun, dosyadaki sırayla.
    pub problems: Vec<Problem>,
    /// Okunabildiyse `[ui] lang`: hata o dilde basılır.
    pub lang: Option<Lang>,
}

impl ManifestError {
    /// Sorunların kaynak haritası: Volt.toml, çalışma dizinine göreli
    /// yoluyla (öteki kaynaklar gibi).
    pub fn source_map(&self) -> SourceMap {
        source_map(&self.path, self.text.as_deref().unwrap_or(""))
    }

    /// Kodlu tanılar (W0025).
    pub fn diagnostics(&self) -> impl Iterator<Item = &Diagnostic> {
        self.problems.iter().filter_map(|p| match p {
            Problem::Diag(d) => Some(d),
            Problem::Plain(_) => None,
        })
    }

    /// Kodsuz hatalar.
    pub fn plain_errors(&self) -> impl Iterator<Item = &PlainError> {
        self.problems.iter().filter_map(|p| match p {
            Problem::Plain(e) => Some(e),
            Problem::Diag(_) => None,
        })
    }

    /// Bütün sorunlar insan biçiminde, sırayla.
    pub fn render(&self) -> String {
        let map = self.source_map();
        self.problems
            .iter()
            .map(|p| match p {
                Problem::Diag(d) => volt_diagnostics::render_human(d, &map),
                Problem::Plain(e) => volt_diagnostics::render_plain(e, &map),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Volt.toml aranırken: bulunamadı ya da bulundu ama okunamadı.
#[derive(Debug, Clone)]
pub enum LookupError {
    /// Aramanın durduğu yer (ADR-0061).
    NotFound(SearchStop),
    Invalid(ManifestError),
}

impl Manifest {
    /// `dir`'den yukarı doğru ilk Volt.toml (tavan ve `VOLT_MANIFEST_DIR`:
    /// ADR-0061), okunmuş. Bulunamazsa aramanın durduğu yer; bulunur ama
    /// okunamazsa hatası. Okunamayan dosya "yok" sayılmaz.
    pub fn lookup(dir: &Path) -> Result<Manifest, LookupError> {
        let root = crate::find_manifest_dir(dir).map_err(LookupError::NotFound)?;
        Manifest::load(root).map_err(LookupError::Invalid)
    }

    /// `root/Volt.toml`'u okur (arama yok).
    pub fn load(root: PathBuf) -> Result<Manifest, ManifestError> {
        let path = root.join(crate::MANIFEST_FILE);
        let text = read_text(&path)?;
        Manifest::parse(root, &text)
    }

    /// Metinden okur; `root` dosyanın dizini.
    pub fn parse(root: PathBuf, text: &str) -> Result<Manifest, ManifestError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let path = root.join(crate::MANIFEST_FILE);
        let fail = |problems: Vec<Problem>, lang| ManifestError {
            path: path.clone(),
            text: Some(text.to_string()),
            problems,
            lang,
        };
        let table = match DeTable::parse(text) {
            Ok(t) => t,
            Err(e) => return Err(fail(vec![Problem::Plain(not_toml(&e, text))], None)),
        };
        let mut reader = Reader {
            manifest: Manifest {
                root: root.clone(),
                name: None,
                src: PathBuf::from("src"),
                lint_unenforced: UnenforcedLint::default(),
                test_paths: None,
                top: None,
                lang: None,
                text: text.to_string(),
            },
            problems: Vec::new(),
        };
        reader.read(table.get_ref());
        if reader.problems.is_empty() {
            return Ok(reader.manifest);
        }
        reader.problems.sort_by_key(Problem::start);
        Err(fail(reader.problems, reader.manifest.lang))
    }

    pub fn src_dir(&self) -> PathBuf {
        self.root.join(&self.src)
    }

    /// Volt.toml'un yolu.
    pub fn path(&self) -> PathBuf {
        self.root.join(crate::MANIFEST_FILE)
    }

    /// Volt.toml'daki bir yere işaret eden kodsuz hata (ör. var olmayan
    /// `[test] paths` girdisi), insan biçiminde.
    pub fn render_error(&self, err: &PlainError) -> String {
        volt_diagnostics::render_plain(err, &source_map(&self.path(), &self.text))
    }

    /// Volt.toml'daki `span` (kaynak haritası [`Manifest::render_error`]'ın).
    pub fn span(range: &Range<u32>) -> Span {
        Span::new(FILE, range.start, range.end)
    }
}

/// Volt.toml'un kaynak haritası; yol çalışma dizinine göreli.
fn source_map(path: &Path, text: &str) -> SourceMap {
    let shown = std::env::current_dir()
        .ok()
        .and_then(|cwd| path.strip_prefix(cwd).ok().map(Path::to_path_buf))
        .unwrap_or_else(|| path.to_path_buf());
    let mut map = SourceMap::new();
    let id = map.add_file(shown, text.to_string());
    debug_assert_eq!(id, FILE);
    map
}

/// Dosyayı UTF-8 metin olarak okur (BOM atılır).
fn read_text(path: &Path) -> Result<String, ManifestError> {
    let shown = source_map(path, "").path(FILE).display().to_string();
    let fail = |e: PlainError| ManifestError {
        path: path.to_path_buf(),
        text: None,
        problems: vec![Problem::Plain(e)],
        lang: None,
    };
    let bytes = std::fs::read(path).map_err(|err| {
        fail(PlainError {
            message: lstr!(en: "cannot read {shown}: {err}"; tr: "{shown} okunamadı: {err}"),
            at: None,
            reason: Some(cannot_read_reason()),
            help: lstr!(
                en: "check that the file can be opened (its permissions), then run the command again";
                tr: "dosyanın açılabildiğini (izinlerini) denetleyin, sonra komutu yeniden çalıştırın"
            ),
        })
    })?;
    match String::from_utf8(bytes) {
        Ok(text) => Ok(text
            .strip_prefix('\u{feff}')
            .map(str::to_string)
            .unwrap_or(text)),
        Err(e) => Err(fail(not_utf8(&shown, looks_like_utf16(e.as_bytes())))),
    }
}

/// UTF-16 mı? BOM'u (FF FE / FE FF) ya da ASCII metnin her ikinci baytı 0.
fn looks_like_utf16(bytes: &[u8]) -> bool {
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return true;
    }
    let pairs = bytes.len() / 2;
    let (pair_slices, _) = bytes.as_chunks::<2>();
    pairs > 0 && pair_slices.iter().filter(|p| p.contains(&0)).count() * 2 > pairs
}

fn not_utf8(shown: &str, utf16: bool) -> PlainError {
    let (message, reason) = if utf16 {
        (
            lstr!(en: "{shown} is not UTF-8 text (it is saved as UTF-16)";
                  tr: "{shown} UTF-8 metin değil (UTF-16 olarak kaydedilmiş)"),
            lstr!(en: "Volt reads Volt.toml as UTF-8; Windows PowerShell 5.1 saves UTF-16 with '>' and Out-File";
                  tr: "Volt, Volt.toml'u UTF-8 olarak okur; Windows PowerShell 5.1 '>' ve Out-File ile UTF-16 kaydeder"),
        )
    } else {
        (
            lstr!(en: "{shown} is not UTF-8 text (it has bytes that are not UTF-8)";
                  tr: "{shown} UTF-8 metin değil (UTF-8 olmayan baytlar içeriyor)"),
            lstr!(en: "Volt reads Volt.toml as UTF-8";
                  tr: "Volt, Volt.toml'u UTF-8 olarak okur"),
        )
    };
    PlainError {
        message,
        at: None,
        reason: Some(reason),
        help: lstr!(
            en: "save the file as UTF-8 (in Notepad: File > Save as, Encoding: UTF-8), then run the command again";
            tr: "dosyayı UTF-8 olarak kaydedin (Not Defteri'nde: Dosya > Farklı kaydet, Kodlama: UTF-8), sonra komutu yeniden çalıştırın"
        ),
    }
}

fn cannot_read_reason() -> String {
    lstr!(en: "Volt does not guess settings from a file it cannot read";
          tr: "Volt okuyamadığı bir dosyadan ayar tahmin etmez")
}

/// TOML ayrıştırıcısının hatası: ilk satırı, yeri.
fn not_toml(e: &toml::de::Error, text: &str) -> PlainError {
    let what = e.message().lines().next().unwrap_or("").trim().to_string();
    let at = e.span().unwrap_or(text.len()..text.len());
    PlainError {
        message: lstr!(en: "Volt.toml is not valid TOML: {what}";
                       tr: "Volt.toml geçerli TOML değil: {what}"),
        at: Some(LabeledSpan::primary(
            Span::new(FILE, at.start as u32, at.end as u32),
            lstr!(en: "Volt cannot read the file from here"; tr: "Volt dosyayı buradan sonra okuyamıyor"),
        )),
        reason: Some(cannot_read_reason()),
        help: lstr!(
            en: "correct Volt.toml at this line (the format is TOML), then run the command again";
            tr: "Volt.toml'u bu satırda düzeltin (biçim TOML'dur), sonra komutu yeniden çalıştırın"
        ),
    }
}

type Val<'i> = Spanned<DeValue<'i>>;

fn span_of(range: Range<usize>) -> Span {
    Span::new(FILE, range.start as u32, range.end as u32)
}

/// Değerin tipi, iletide ("an integer").
fn kind(v: &DeValue<'_>) -> String {
    match v {
        DeValue::String(_) => lstr!(en: "a string"; tr: "dize"),
        DeValue::Integer(_) => lstr!(en: "an integer"; tr: "tamsayı"),
        DeValue::Float(_) => lstr!(en: "a float"; tr: "ondalık sayı"),
        DeValue::Boolean(_) => lstr!(en: "a boolean"; tr: "mantıksal değer"),
        DeValue::Datetime(_) => lstr!(en: "a date"; tr: "tarih"),
        DeValue::Array(_) => lstr!(en: "a list"; tr: "liste"),
        DeValue::Table(_) => lstr!(en: "a table"; tr: "tablo"),
    }
}

/// Bir anahtarın beklenen tipi.
#[derive(Clone, Copy)]
enum Want {
    Str,
    List,
    StrOrList,
}

impl Want {
    fn text(self) -> String {
        match self {
            Want::Str => lstr!(en: "a string"; tr: "bir dize"),
            Want::List => lstr!(en: "a list of strings"; tr: "dize listesi"),
            Want::StrOrList => {
                lstr!(en: "a string or a list of strings"; tr: "bir dize ya da dize listesi")
            }
        }
    }
}

struct Reader {
    manifest: Manifest,
    problems: Vec<Problem>,
}

impl Reader {
    fn read(&mut self, table: &DeTable<'_>) {
        for (key, value) in table.iter() {
            let name: &str = key.get_ref();
            let key_span = span_of(key.span());
            match SCHEMA.iter().find(|(s, _)| *s == name) {
                Some((section, keys)) => match value.get_ref() {
                    DeValue::Table(t) => {
                        for (k, v) in t.iter() {
                            let k_name: &str = k.get_ref();
                            if keys.contains(&k_name) {
                                self.set(section, k_name, v);
                            } else {
                                self.problems.push(Problem::Diag(
                                    crate::manifest_lint::unknown_key(
                                        section,
                                        keys,
                                        k_name,
                                        span_of(k.span()),
                                    ),
                                ));
                            }
                        }
                    }
                    other @ (DeValue::String(_)
                    | DeValue::Array(_)
                    | DeValue::Integer(_)
                    | DeValue::Float(_)
                    | DeValue::Boolean(_)
                    | DeValue::Datetime(_)) => {
                        self.problems.push(Problem::Plain(not_a_section(
                            section,
                            other,
                            span_of(value.span()),
                        )));
                    }
                },
                None => {
                    let diag = match value.get_ref() {
                        DeValue::Table(_) => crate::manifest_lint::unknown_section(name, key_span),
                        DeValue::String(_)
                        | DeValue::Array(_)
                        | DeValue::Integer(_)
                        | DeValue::Float(_)
                        | DeValue::Boolean(_)
                        | DeValue::Datetime(_) => {
                            crate::manifest_lint::top_level_key(name, key_span)
                        }
                    };
                    self.problems.push(Problem::Diag(diag));
                }
            }
        }
    }

    fn set(&mut self, section: &str, key: &str, v: &Val<'_>) {
        match (section, key) {
            ("package", "name") => {
                if let Some(s) = self.string(section, key, v, "name = \"blinky\"") {
                    self.manifest.name = Some(s);
                }
            }
            ("package", "src") => {
                if let Some(s) = self.string(section, key, v, "src = \"rtl\"") {
                    self.manifest.src = PathBuf::from(s);
                }
            }
            ("package", "top") => self.top(v),
            ("test", "paths") => self.paths(v),
            ("lint", "unenforced_attributes") => {
                if let Some(s) = self.string(section, key, v, "unenforced_attributes = \"allow\"") {
                    match UnenforcedLint::parse(&s) {
                        Some(l) => self.manifest.lint_unenforced = l,
                        None => self.unknown_value(section, key, &s, v, &["allow", "warn"]),
                    }
                }
            }
            ("ui", "lang") => {
                if let Some(s) = self.string(section, key, v, "lang = \"en\"") {
                    match Lang::parse(&s) {
                        Some(l) => self.manifest.lang = Some(l),
                        None => self.unknown_value(section, key, &s, v, &["en", "tr"]),
                    }
                }
            }
            _ => unreachable!("SCHEMA'daki her anahtar okunur: [{section}] {key}"),
        }
    }

    /// Dize değer; değilse tip hatası.
    fn string(&mut self, section: &str, key: &str, v: &Val<'_>, example: &str) -> Option<String> {
        match v.get_ref() {
            DeValue::String(s) => Some(s.to_string()),
            other @ (DeValue::Array(_)
            | DeValue::Table(_)
            | DeValue::Integer(_)
            | DeValue::Float(_)
            | DeValue::Boolean(_)
            | DeValue::Datetime(_)) => {
                self.wrong_type(section, key, other, span_of(v.span()), Want::Str, example);
                None
            }
        }
    }

    fn top(&mut self, v: &Val<'_>) {
        const EXAMPLE: &str = "top = \"Top\"";
        match v.get_ref() {
            DeValue::String(s) => {
                if s.is_empty() {
                    self.empty_string("package", "top", span_of(v.span()));
                } else {
                    self.manifest.top = Some(vec![s.to_string()]);
                }
            }
            DeValue::Array(items) => {
                if let Some(names) = self.strings("package", "top", items, span_of(v.span())) {
                    self.manifest.top = Some(names.into_iter().map(|(s, _)| s).collect());
                }
            }
            other @ (DeValue::Table(_)
            | DeValue::Integer(_)
            | DeValue::Float(_)
            | DeValue::Boolean(_)
            | DeValue::Datetime(_)) => self.wrong_type(
                "package",
                "top",
                other,
                span_of(v.span()),
                Want::StrOrList,
                EXAMPLE,
            ),
        }
    }

    fn paths(&mut self, v: &Val<'_>) {
        match v.get_ref() {
            DeValue::Array(items) => {
                if let Some(paths) = self.strings("test", "paths", items, span_of(v.span())) {
                    self.manifest.test_paths = Some(
                        paths
                            .into_iter()
                            .map(|(p, span)| TestPath {
                                path: PathBuf::from(p),
                                span: span.start..span.end,
                            })
                            .collect(),
                    );
                }
            }
            other @ (DeValue::String(_)
            | DeValue::Table(_)
            | DeValue::Integer(_)
            | DeValue::Float(_)
            | DeValue::Boolean(_)
            | DeValue::Datetime(_)) => self.wrong_type(
                "test",
                "paths",
                other,
                span_of(v.span()),
                Want::List,
                "paths = [\"tests\"]",
            ),
        }
    }

    /// Boş olmayan, boş dize içermeyen dize listesi.
    fn strings(
        &mut self,
        section: &str,
        key: &str,
        items: &[Val<'_>],
        list_span: Span,
    ) -> Option<Vec<(String, Span)>> {
        if items.is_empty() {
            self.problems
                .push(Problem::Plain(empty_list(section, key, list_span)));
            return None;
        }
        let before = self.problems.len();
        let mut out = Vec::new();
        for item in items {
            match item.get_ref() {
                DeValue::String(s) if s.is_empty() => {
                    self.empty_string(section, key, span_of(item.span()));
                }
                DeValue::String(s) => out.push((s.to_string(), span_of(item.span()))),
                other @ (DeValue::Array(_)
                | DeValue::Table(_)
                | DeValue::Integer(_)
                | DeValue::Float(_)
                | DeValue::Boolean(_)
                | DeValue::Datetime(_)) => self.problems.push(Problem::Plain(wrong_item(
                    section,
                    key,
                    other,
                    span_of(item.span()),
                ))),
            }
        }
        (self.problems.len() == before).then_some(out)
    }

    fn wrong_type(
        &mut self,
        section: &str,
        key: &str,
        found: &DeValue<'_>,
        span: Span,
        want: Want,
        example: &str,
    ) {
        let (want, found) = (want.text(), kind(found));
        self.problems.push(Problem::Plain(PlainError {
            message: lstr!(
                en: "'{key}' in [{section}] of Volt.toml must be {want}, not {found}";
                tr: "Volt.toml'un [{section}] bölümündeki '{key}' {want} olmalı, {found} değil"
            ),
            at: Some(LabeledSpan::primary(
                span,
                lstr!(en: "this is {found}"; tr: "bu bir {found}"),
            )),
            reason: Some(lstr!(
                en: "Volt does not guess what a value of another type means";
                tr: "Volt başka tipte bir değerin ne anlama geldiğini tahmin etmez"
            )),
            help: lstr!(en: "write it as {example}"; tr: "şöyle yazın: {example}"),
        }));
    }

    fn empty_string(&mut self, section: &str, key: &str, span: Span) {
        let (reason, help) = if key == "paths" {
            (
                lstr!(en: "an empty path names no file or folder";
                      tr: "boş yol hiçbir dosyayı ya da klasörü adlandırmaz"),
                lstr!(en: "write \".\" for the folder of Volt.toml, or the folder that holds the tests";
                      tr: "Volt.toml'un klasörü için \".\" ya da testleri tutan klasörü yazın"),
            )
        } else {
            (
                lstr!(en: "an empty name names no module";
                      tr: "boş ad hiçbir modülü adlandırmaz"),
                lstr!(en: "write the name of the top module, or remove the line to let Volt find it";
                      tr: "üst modülün adını yazın ya da Volt'un bulması için satırı silin"),
            )
        };
        self.problems.push(Problem::Plain(PlainError {
            message: lstr!(
                en: "'{key}' in [{section}] of Volt.toml has an empty string";
                tr: "Volt.toml'un [{section}] bölümündeki '{key}' boş bir dize içeriyor"
            ),
            at: Some(LabeledSpan::primary(span, lstr!(en: "empty"; tr: "boş"))),
            reason: Some(reason),
            help,
        }));
    }

    fn unknown_value(
        &mut self,
        section: &str,
        key: &str,
        value: &str,
        v: &Val<'_>,
        known: &[&str],
    ) {
        let quoted: Vec<String> = known.iter().map(|k| format!("\"{k}\"")).collect();
        let choices = lstr!(en: "{}", quoted.join(" or "); tr: "{}", quoted.join(" ya da "));
        let writes: Vec<String> = known.iter().map(|k| format!("{key} = \"{k}\"")).collect();
        let write = lstr!(en: "{}", writes.join(" or "); tr: "{}", writes.join(" ya da "));
        self.problems.push(Problem::Plain(PlainError {
            message: lstr!(
                en: "'{key}' in [{section}] of Volt.toml is \"{value}\"; Volt reads {choices}";
                tr: "Volt.toml'un [{section}] bölümündeki '{key}' \"{value}\"; Volt {choices} okur"
            ),
            at: Some(LabeledSpan::primary(
                span_of(v.span()),
                lstr!(en: "Volt does not read this value"; tr: "Volt bu değeri okumaz"),
            )),
            reason: Some(lstr!(
                en: "a value Volt does not read would leave the setting at its default without a word";
                tr: "Volt'un okumadığı bir değer ayarı söylemeden varsayılanında bırakırdı"
            )),
            help: lstr!(en: "write {write}"; tr: "{write} yazın"),
        }));
    }
}

fn wrong_item(section: &str, key: &str, found: &DeValue<'_>, span: Span) -> PlainError {
    let found = kind(found);
    let example = if key == "paths" {
        "paths = [\"tests\"]"
    } else {
        "top = [\"A\", \"B\"]"
    };
    PlainError {
        message: lstr!(
            en: "'{key}' in [{section}] of Volt.toml must be a list of strings; this item is {found}";
            tr: "Volt.toml'un [{section}] bölümündeki '{key}' dize listesi olmalı; bu öğe {found}"
        ),
        at: Some(LabeledSpan::primary(
            span,
            lstr!(en: "this is {found}"; tr: "bu bir {found}"),
        )),
        reason: Some(lstr!(
            en: "Volt does not guess what a value of another type means";
            tr: "Volt başka tipte bir değerin ne anlama geldiğini tahmin etmez"
        )),
        help: lstr!(en: "write it as {example}"; tr: "şöyle yazın: {example}"),
    }
}

fn empty_list(section: &str, key: &str, span: Span) -> PlainError {
    let (reason, help) = if key == "paths" {
        (
            lstr!(en: "volt test would run no test";
                  tr: "volt test hiçbir test koşmazdı"),
            lstr!(en: "list the folders that hold the tests, paths = [\"tests\"], or remove the line to search the whole project";
                  tr: "testleri tutan klasörleri yazın, paths = [\"tests\"], ya da bütün projenin taranması için satırı silin"),
        )
    } else {
        (
            lstr!(en: "an empty list names no top module, and Volt does not choose one without a word";
                  tr: "boş liste hiçbir üst modülü adlandırmaz ve Volt söylemeden üst modül seçmez"),
            lstr!(en: "name the top module, top = \"Top\", or remove the line to let Volt find the module that no other module instantiates";
                  tr: "üst modülü adlandırın, top = \"Top\", ya da Volt'un başka hiçbir modülün örneklemediği modülü bulması için satırı silin"),
        )
    };
    PlainError {
        message: lstr!(
            en: "'{key}' in [{section}] of Volt.toml is an empty list";
            tr: "Volt.toml'un [{section}] bölümündeki '{key}' boş bir liste"
        ),
        at: Some(LabeledSpan::primary(span, lstr!(en: "empty"; tr: "boş"))),
        reason: Some(reason),
        help,
    }
}

fn not_a_section(section: &str, found: &DeValue<'_>, span: Span) -> PlainError {
    let found = kind(found);
    PlainError {
        message: lstr!(
            en: "'{section}' in Volt.toml must be a section ([{section}]), not {found}";
            tr: "Volt.toml'daki '{section}' bir bölüm ([{section}]) olmalı, {found} değil"
        ),
        at: Some(LabeledSpan::primary(
            span,
            lstr!(en: "this is {found}"; tr: "bu bir {found}"),
        )),
        reason: Some(lstr!(
            en: "Volt reads its settings from the keys of the section";
            tr: "Volt ayarlarını bölümün anahtarlarından okur"
        )),
        help: lstr!(
            en: "write the section header [{section}] and its keys under it";
            tr: "[{section}] bölüm başlığını ve altına anahtarlarını yazın"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Manifest, ManifestError> {
        Manifest::parse(PathBuf::from("/p"), text)
    }

    fn messages(text: &str) -> Vec<String> {
        parse(text)
            .expect_err("hata beklenir")
            .problems
            .iter()
            .map(|p| match p {
                Problem::Diag(d) => d.message.clone(),
                Problem::Plain(e) => e.message.clone(),
            })
            .collect()
    }

    #[test]
    fn utf16_is_recognised_by_its_bom_or_its_zero_bytes() {
        assert!(looks_like_utf16(&[0xFF, 0xFE, b'[', 0]));
        assert!(looks_like_utf16(&[0xFE, 0xFF, 0, b'[']));
        assert!(looks_like_utf16(&[b'[', 0, b'p', 0, b']', 0]));
        assert!(!looks_like_utf16(b"[package]\n"));
        // Tek sıfırsız bayt dizisi UTF-16 değildir.
        assert!(!looks_like_utf16(&[0xC3, 0x28, b'a', b'b']));
        assert!(!looks_like_utf16(&[]));
    }

    #[test]
    fn problems_come_in_file_order() {
        let m = messages("[package]\nname = 5\nscr = \"rtl\"\n[ui]\nlang = \"de\"\n");
        assert_eq!(
            m,
            [
                "'name' in [package] of Volt.toml must be a string, not an integer",
                "unknown key 'scr' in [package] of Volt.toml",
                "'lang' in [ui] of Volt.toml is \"de\"; Volt reads \"en\" or \"tr\"",
            ]
        );
    }

    #[test]
    fn a_readable_lang_survives_other_problems() {
        let e = parse("[ui]\nlang = \"tr\"\n[package]\nnmae = \"p\"\n").expect_err("W0025");
        assert_eq!(e.lang, Some(Lang::Tr));
    }

    #[test]
    fn the_bom_is_dropped_before_parsing() {
        let m = parse("\u{feff}[package]\nsrc = \"rtl\"\n").expect("BOM'lu dosya");
        assert_eq!(m.src, PathBuf::from("rtl"));
        assert!(!m.text.starts_with('\u{feff}'));
    }

    #[test]
    fn test_paths_keep_where_they_are_written() {
        let text = "[test]\npaths = [\"tests\", 'rtl']\n";
        let m = parse(text).expect("geçerli");
        let paths = m.test_paths.expect("paths");
        assert_eq!(paths.len(), 2);
        assert_eq!(
            &text[paths[0].span.start as usize..paths[0].span.end as usize],
            "\"tests\""
        );
        assert_eq!(paths[1].path, PathBuf::from("rtl"));
        assert_eq!(
            &text[paths[1].span.start as usize..paths[1].span.end as usize],
            "'rtl'"
        );
    }

    #[test]
    fn an_empty_string_in_a_list_is_an_error() {
        assert_eq!(
            messages("[test]\npaths = [\"tests\", \"\"]\n"),
            ["'paths' in [test] of Volt.toml has an empty string"]
        );
        assert_eq!(
            messages("[package]\ntop = \"\"\n"),
            ["'top' in [package] of Volt.toml has an empty string"]
        );
    }

    #[test]
    fn a_section_that_is_not_a_table_is_an_error() {
        assert_eq!(
            messages("test = 5\n"),
            ["'test' in Volt.toml must be a section ([test]), not an integer"]
        );
        assert_eq!(
            messages("[[test]]\npaths = [\"t\"]\n"),
            ["'test' in Volt.toml must be a section ([test]), not a list"]
        );
    }

    #[test]
    fn every_schema_key_is_read() {
        let m = parse(
            "[package]\nname = \"p\"\nsrc = \"rtl\"\ntop = [\"A\", \"B\"]\n[test]\npaths = [\"t\"]\n\
             [lint]\nunenforced_attributes = \"allow\"\n[ui]\nlang = \"tr\"\n",
        )
        .expect("geçerli");
        assert_eq!(m.name.as_deref(), Some("p"));
        assert_eq!(m.src, PathBuf::from("rtl"));
        assert_eq!(m.top, Some(vec!["A".to_string(), "B".to_string()]));
        assert_eq!(m.test_paths.map(|p| p.len()), Some(1));
        assert_eq!(m.lint_unenforced, UnenforcedLint::Allow);
        assert_eq!(m.lang, Some(Lang::Tr));
    }
}
