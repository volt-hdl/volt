//! Benzer ad önerisi (name-resolution.md §8): Levenshtein araması ve
//! "bilinmeyen ad" tanılarının ortak öneri metni ile fix-it'i.

use volt_ast::Name;
use volt_diagnostics::{lstr, Applicability, Diagnostic, Suggestion};
use volt_span::Span;

use super::{Resolver, ScopeId};

impl Resolver<'_> {
    /// Tanımsız `name`'e en yakın görünür ad ([`closest_match`]). Aynı
    /// kaynak konumundaki aynı ad (`Span.ctx` hariç) bir kez aranır, öteki
    /// geçişler ilkinin sonucunu alır (#448): modül düzeyi `for`'un açtığı
    /// n kopya her biri n görünür adı tarıyordu.
    ///
    /// Bu kopyaların tanısı tek kimliktir (kod, ad, `ctx`'siz konum;
    /// ADR-0068) ve katlanınca ilk görüleni kalır: çözücünün ilk ürettiği,
    /// yani öneriyi hesaplayan kopya. Kalan tanının metni ve önerisi bu
    /// yüzden değişmez; düşen kopyalar ilkinin önerisini taşır. Anahtar
    /// kapsam değil konumdur: aynı ad iki yerde kullanıldığında araya giren
    /// bildirim ikinci yerin önerisini değiştirebilir, iki tanı da kalır.
    pub(super) fn suggest_visible(&mut self, name: &Name, scope: ScopeId) -> Option<String> {
        let at = name.span;
        let key = (name.text.clone(), at.file, at.start, at.end);
        if let Some(known) = self.suggestions.get(&key) {
            return known.clone();
        }
        let found = closest_match(&name.text, &self.visible_names(scope));
        self.suggestions.insert(key, found.clone());
        found
    }
}

/// Eşik: isim uzunluğunun üçte biri (en az 1).
pub fn closest_match(name: &str, candidates: &[String]) -> Option<String> {
    #[cfg(test)]
    CLOSEST_MATCH_RUNS.with(|c| c.set(c.get() + 1));
    let threshold = (name.chars().count() / 3).max(1);
    candidates
        .iter()
        .filter(|c| !c.starts_with('<'))
        .map(|c| (c, levenshtein(name, c)))
        .filter(|(_, d)| *d <= threshold && *d > 0)
        .min_by_key(|(_, d)| *d)
        .map(|(c, _)| c.clone())
}

#[cfg(test)]
thread_local! {
    /// Bu iş parçacığında [`closest_match`]'in çalıştığı kez (#448, yalnız
    /// test derlemesinde): öneri aramasının işini süre ölçmeden sayar.
    static CLOSEST_MATCH_RUNS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Bu iş parçacığında şimdiye kadar [`closest_match`] çalışma sayısı
/// (#448). Çözümlemeden önceki ve sonraki değerin farkı o çözümlemenin
/// aramalarıdır.
#[cfg(test)]
pub(super) fn closest_match_runs() -> usize {
    CLOSEST_MATCH_RUNS.with(std::cell::Cell::get)
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur[j + 1] = (prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Yardım metni: öneri varsa "... mi demek istediniz?", yoksa `fallback`
/// (mevcut adların listesi ya da genel açıklama).
pub(super) fn did_you_mean(suggestion: Option<&String>, fallback: String) -> String {
    match suggestion {
        Some(s) => lstr!(en: "did you mean '{}'?", s;
                         tr: "'{}' mi demek istediniz?", s),
        None => fallback,
    }
}

/// Öneri varsa `span`'daki adı onunla değiştiren fix-it'i ekler.
pub(super) fn with_rename_fix(
    diag: Diagnostic,
    span: Span,
    suggestion: Option<String>,
) -> Diagnostic {
    match suggestion {
        // suggestion-helper: with_rename_fix
        Some(replacement) => diag.with_suggestion(Suggestion::replace(
            span,
            replacement,
            Applicability::MaybeIncorrect,
        )),
        None => diag,
    }
}

#[cfg(test)]
mod tests {
    use volt_diagnostics::{Diagnostic, ErrorCode, LabeledSpan};
    use volt_span::{FileId, Span};

    use super::{closest_match, did_you_mean, levenshtein, with_rename_fix};

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn levenshtein_counts_single_character_edits() {
        assert_eq!(levenshtein("count", "count"), 0);
        assert_eq!(levenshtein("count", "coutn"), 2);
        assert_eq!(levenshtein("clk", "clock"), 2);
        assert_eq!(levenshtein("", "abc"), 3);
    }

    #[test]
    fn closest_match_prefers_the_first_of_equally_distant_candidates() {
        let candidates = names(&["data_b", "data_a", "data_c"]);
        assert_eq!(
            closest_match("data_x", &candidates).as_deref(),
            Some("data_b")
        );
    }

    #[test]
    fn closest_match_skips_exact_synthetic_and_distant_names() {
        assert_eq!(closest_match("clk", &names(&["clk"])), None);
        assert_eq!(closest_match("hata", &names(&["<hata>"])), None);
        assert_eq!(closest_match("clk", &names(&["reset_n"])), None);
    }

    #[test]
    fn did_you_mean_falls_back_when_there_is_no_suggestion() {
        let s = "clk".to_string();
        assert!(did_you_mean(Some(&s), "yok".into()).contains("'clk'"));
        assert_eq!(did_you_mean(None, "yok".into()), "yok");
    }

    #[test]
    fn with_rename_adds_a_fix_it_only_for_a_suggestion() {
        let span = Span::new(FileId(0), 0, 3);
        let diag =
            || Diagnostic::error(ErrorCode::E1001, "m", LabeledSpan::primary(span, "l"), "h");
        assert!(with_rename_fix(diag(), span, None).suggestions.is_empty());
        let fixed = with_rename_fix(diag(), span, Some("clk".into()));
        assert_eq!(fixed.suggestions[0].primary().text, "clk");
    }
}
