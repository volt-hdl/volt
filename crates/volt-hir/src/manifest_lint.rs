//! W0025 (ADR-0099 §4; ADR-0161): Volt.toml'da Volt'un okumadığı anahtar
//! ve bölüm. Tanıları tek okuyucu (`manifest.rs`) üretir; okunan anahtarlar
//! onun şemasıdır (`SCHEMA`). Yanlış yazılmış bir anahtar (`scr` yerine
//! `src`) ayarını varsayılanda bırakır ve proje kastedilmeyen bir dizinden
//! derlenirdi; W0025 bu yüzden hatadır (hata şiddeti, çıkış kodu 4,
//! ADR-0160 §2) ve bilinen bir ada yakın yazımı düzelten bir öneri taşır.

use volt_diagnostics::{
    lstr, Applicability, Diagnostic, ErrorCode, LabeledSpan, NoteKind, Suggestion,
};
use volt_span::Span;

use crate::manifest::SCHEMA;

/// Paket yönetimi bölümleri: anahtar adı değil, özelliğin yokluğu.
const DEPENDENCY_SECTIONS: &[&str] = &["dependencies", "dev-dependencies", "build-dependencies"];

/// "[package], [test], [lint] and [ui]".
fn sections_text() -> String {
    let names: Vec<String> = SCHEMA.iter().map(|(s, _)| format!("[{s}]")).collect();
    let (last, rest) = names.split_last().expect("şema boş değil");
    lstr!(
        en: "{} and {last}", rest.join(", ");
        tr: "{} ve {last}", rest.join(", ")
    )
}

pub(crate) fn unknown_section(name: &str, span: Span) -> Diagnostic {
    let sections = sections_text();
    if DEPENDENCY_SECTIONS.contains(&name) {
        return Diagnostic::error(
            ErrorCode::W0025,
            lstr!(
                en: "[{name}] in Volt.toml: package management is not available yet";
                tr: "Volt.toml'da [{name}]: paket yönetimi henüz yok"
            ),
            LabeledSpan::primary(
                span,
                lstr!(en: "nothing in this section would be fetched or used"; tr: "bu bölümdeki hiçbir şey indirilmez ya da kullanılmazdı"),
            ),
            lstr!(
                en: "remove the section; share code between the files of one project with 'use' (see volt explain E1011)";
                tr: "bölümü kaldırın; bir projenin dosyaları arasında kodu 'use' ile paylaşın (bkz. volt explain E1011)"
            ),
        )
        .with_note(
            NoteKind::Reason,
            lstr!(
                en: "Volt reads {sections}; a dependency it does not fetch would be missing without a word";
                tr: "Volt {sections} bölümlerini okur; indirmediği bir bağımlılık söylemeden eksik kalırdı"
            ),
        );
    }
    let known: Vec<String> = SCHEMA.iter().map(|(s, _)| (*s).to_string()).collect();
    let guess = closest_match(name, &known);
    let help = match &guess {
        Some(s) => lstr!(en: "did you mean [{s}]?"; tr: "[{s}] mi demek istediniz?"),
        None => lstr!(en: "remove the section"; tr: "bölümü kaldırın"),
    };
    let diag = Diagnostic::error(
        ErrorCode::W0025,
        lstr!(en: "unknown section [{name}] in Volt.toml"; tr: "Volt.toml'da bilinmeyen bölüm [{name}]"),
        LabeledSpan::primary(
            span,
            lstr!(en: "Volt does not read this section"; tr: "Volt bu bölümü okumaz"),
        ),
        help,
    )
    .with_note(
        NoteKind::Reason,
        lstr!(
            en: "Volt reads {sections}; a section it does not read would be dropped without a word";
            tr: "Volt {sections} bölümlerini okur; okumadığı bir bölüm söylemeden atlanırdı"
        ),
    );
    with_rename(diag, span, guess)
}

pub(crate) fn unknown_key(section: &str, keys: &[&str], key: &str, span: Span) -> Diagnostic {
    let known: Vec<String> = keys.iter().map(|k| (*k).to_string()).collect();
    let guess = closest_match(key, &known);
    let help = match &guess {
        Some(k) => lstr!(en: "did you mean '{k}'?"; tr: "'{k}' mi demek istediniz?"),
        None => lstr!(
            en: "remove the key, or write one that Volt reads";
            tr: "anahtarı silin ya da Volt'un okuduğu birini yazın"
        ),
    };
    let diag = Diagnostic::error(
        ErrorCode::W0025,
        lstr!(
            en: "unknown key '{key}' in [{section}] of Volt.toml";
            tr: "Volt.toml'un [{section}] bölümünde bilinmeyen anahtar '{key}'"
        ),
        LabeledSpan::primary(
            span,
            lstr!(en: "Volt does not read this key"; tr: "Volt bu anahtarı okumaz"),
        ),
        help,
    )
    .with_note(
        NoteKind::Reason,
        lstr!(
            en: "Volt reads {} in [{section}]; a key it does not read would leave its setting at the default without a word", quoted(keys);
            tr: "Volt [{section}] içinde {} okur; okumadığı bir anahtar ayarını söylemeden varsayılanında bırakırdı", quoted(keys)
        ),
    );
    with_rename(diag, span, guess)
}

pub(crate) fn top_level_key(key: &str, span: Span) -> Diagnostic {
    let sections = sections_text();
    Diagnostic::error(
        ErrorCode::W0025,
        lstr!(
            en: "key '{key}' outside a section in Volt.toml";
            tr: "Volt.toml'da bölüm dışında '{key}' anahtarı"
        ),
        LabeledSpan::primary(
            span,
            lstr!(en: "Volt does not read this key"; tr: "Volt bu anahtarı okumaz"),
        ),
        lstr!(
            en: "put it in its section, for example 'name' and 'src' under [package]";
            tr: "anahtarı bölümüne yazın, örneğin 'name' ve 'src' [package] altına"
        ),
    )
    .with_note(
        NoteKind::Reason,
        lstr!(
            en: "Volt reads keys only inside {sections}";
            tr: "Volt anahtarları yalnız {sections} bölümlerinin içinde okur"
        ),
    )
}

/// Yakın yazımın düzeltmesi (yalnız ad değişir).
fn with_rename(diag: Diagnostic, span: Span, guess: Option<String>) -> Diagnostic {
    match guess {
        // suggestion: w0025_manifest_key_typo, w0025_manifest_section_typo
        Some(name) => diag.with_suggestion(Suggestion::replace(
            span,
            name,
            Applicability::MaybeIncorrect,
        )),
        None => diag,
    }
}

/// En yakın bilinen ad: yer değiştirme (`scr` → `src`) tek düzenleme
/// sayılır (Damerau, en uygun dizilim); eşik kısa adlarda 1, uzunlarda 2.
fn closest_match(name: &str, candidates: &[String]) -> Option<String> {
    let limit = if name.chars().count() <= 4 { 1 } else { 2 };
    candidates
        .iter()
        .map(|c| (osa_distance(name, c), c))
        .filter(|(d, _)| *d > 0 && *d <= limit)
        .min_by_key(|(d, _)| *d)
        .map(|(_, c)| c.clone())
}

fn osa_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = best;
        }
    }
    d[a.len()][b.len()]
}

fn quoted(keys: &[&str]) -> String {
    keys.iter()
        .map(|k| format!("'{k}'"))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use volt_diagnostics::{Diagnostic, Severity};

    use crate::manifest::Manifest;

    /// W0025 tanıları artık tek okuyucudan gelir (ADR-0161): testler
    /// okuyucuyu çalıştırır.
    fn diagnostics(text: &str) -> Vec<Diagnostic> {
        match Manifest::parse(PathBuf::from("/p"), text) {
            Ok(_) => Vec::new(),
            Err(e) => e.diagnostics().cloned().collect(),
        }
    }

    fn codes_and_messages(text: &str) -> Vec<String> {
        diagnostics(text).into_iter().map(|d| d.message).collect()
    }

    #[test]
    fn the_keys_volt_reads_are_silent() {
        let text = "# Volt\n[package]\nname = \"p\"  # yorum\nsrc = \".\"\ntop = [\"A\", \"B\"]\n\n\
                    [test]\npaths = [\"tests\"]\n[lint]\nunenforced_attributes = \"allow\"\n[ui]\nlang = \"tr\"\n";
        assert!(Manifest::parse(PathBuf::from("/p"), text).is_ok());
    }

    #[test]
    fn a_misspelt_key_is_named_with_the_closest_known_key() {
        let d = diagnostics("[package]\nscr = \"rtl\"\n");
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].message, "unknown key 'scr' in [package] of Volt.toml");
        assert_eq!(d[0].help.as_deref(), Some("did you mean 'src'?"));
        // ADR-0161: W0025 is an error; the command stops with exit code 4.
        assert_eq!(d[0].severity, Severity::Error);
        let s = &d[0].suggestions[0].edits[0];
        assert_eq!((s.span.start, s.span.end), (10, 13));
        assert_eq!(s.text, "src");
    }

    #[test]
    fn the_reason_lists_the_keys_volt_reads() {
        let d = diagnostics("[test]\nfoo = 1\n");
        assert_eq!(d.len(), 1);
        assert_eq!(
            d[0].help.as_deref(),
            Some("remove the key, or write one that Volt reads")
        );
        assert!(
            d[0].notes
                .iter()
                .any(|n| n.text.starts_with("Volt reads 'paths' in [test]")),
            "{:?}",
            d[0].notes
        );
        assert!(d[0].suggestions.is_empty());
    }

    #[test]
    fn transposed_letters_count_as_one_edit() {
        assert_eq!(super::osa_distance("scr", "src"), 1);
        assert_eq!(super::osa_distance("pakage", "package"), 1);
        assert_eq!(super::osa_distance("build", "ui"), 3);
    }

    #[test]
    fn dependencies_say_package_management_is_not_available() {
        let m = codes_and_messages("[package]\nname = \"p\"\n[dependencies]\nuart = \"1.0\"\n");
        assert_eq!(
            m,
            ["[dependencies] in Volt.toml: package management is not available yet"]
        );
    }

    #[test]
    fn unknown_sections_and_top_level_keys_are_reported_once() {
        let m = codes_and_messages("edition = \"2026\"\n[pakage]\nname = \"p\"\n[build]\nx = 1\n");
        assert_eq!(
            m,
            [
                "key 'edition' outside a section in Volt.toml",
                "unknown section [pakage] in Volt.toml",
                "unknown section [build] in Volt.toml",
            ]
        );
    }
}
