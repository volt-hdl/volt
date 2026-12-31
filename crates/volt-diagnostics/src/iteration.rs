//! Açılmış `for` yinelemelerinin not ve etiket metinleri (ADR-0056,
//! ADR-0068, ADR-0172 §4).
//!
//! Modül düzeyi `for`'u ayrıştırıcı açar, notu volt-hir'in toplayıcısı
//! (`annotate_generate`) yazar; blok içi `for`'un tanılarını tip denetimi
//! (ADR-0172) ve SV üreticisi (#635: döngü değişkeninin E2005'i) yineleme
//! başına toplar. Üretici volt-hir'e bağlanmaz (ADR-0136): metin üç yolun
//! ortak katmanında, burada durur.

use crate::lstr;

/// Bir tanının geçtiği yineleme: dıştan içe (değişken, değer) çiftleri.
pub type IterationChain = Vec<(String, i128)>;

/// Bir yinelemenin notu: "in the unrolled 'for' iteration i = 2, j = 0"
/// (dıştan içe zincir).
pub fn one_iteration_note(chain: &[(String, i128)]) -> String {
    let vars: Vec<String> = chain.iter().map(|(v, n)| format!("{v} = {n}")).collect();
    let vars = vars.join(", ");
    lstr!(
        en: "in the unrolled 'for' iteration {vars}";
        tr: "'for' döngüsünün {vars} yinelemesinde"
    )
}

/// Katlanmış `n` kopyanın notu; `ranges_txt` değişken başına aralıktır.
pub fn many_iterations_note(n: usize, ranges_txt: &str) -> String {
    lstr!(
        en: "reported once; occurs in {n} unrolled 'for' iterations ({ranges_txt})";
        tr: "bir kez raporlandı; {n} açılmış 'for' yinelemesinde geçiyor ({ranges_txt})"
    )
}

/// Katlanmış notun eki: kopyaların iletileri başkadır, gösterilen `chain`
/// yinelemesininkidir (#806). Zincirsiz kopyada (generic örnekleme) ilkinin.
pub fn shown_copy_note(chain: &[(String, i128)]) -> String {
    if chain.is_empty() {
        return lstr!(
            en: "; the values differ, the message shows those of the earliest copy";
            tr: "; değerler farklı, ileti en baştaki kopyanınkini gösteriyor"
        );
    }
    let ranges = iteration_ranges(&[chain.to_vec()]);
    lstr!(
        en: "; the values differ, the message shows those of {ranges}";
        tr: "; değerler farklı, ileti {ranges} yinelemesininkini gösteriyor"
    )
}

/// Zincirlerin değişken başına (konuma göre) en küçük..en büyük değeri:
/// "i = 0..3, j = 1".
pub fn iteration_ranges(chains: &[IterationChain]) -> String {
    let mut ranges: Vec<(String, i128, i128)> = Vec::new();
    for chain in chains {
        for (k, (var, val)) in chain.iter().enumerate() {
            match ranges.get_mut(k) {
                Some(r) => {
                    r.1 = r.1.min(*val);
                    r.2 = r.2.max(*val);
                }
                None => ranges.push((var.clone(), *val, *val)),
            }
        }
    }
    ranges
        .iter()
        .map(|(v, lo, hi)| {
            if lo == hi {
                format!("{v} = {lo}")
            } else {
                format!("{v} = {lo}..{hi}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Yineleme başına toplanan bir tanının notu, modül düzeyi açılımınkiyle
/// aynı biçimde: tek yinelemede "in the unrolled 'for' iteration i = 0",
/// birden çokta "reported once; occurs in N unrolled 'for' iterations
/// (i = 0..3)".
pub fn iteration_note(chains: &[IterationChain]) -> String {
    match chains {
        [one] => one_iteration_note(one),
        _ => many_iterations_note(chains.len(), &iteration_ranges(chains)),
    }
}

/// Döngünün başlığındaki (ya da modül düzeyi açılımda deyimdeki) ikincil
/// etiket.
pub fn unrolled_here_label() -> String {
    lstr!(
        en: "'for' loop unrolled at compile time here";
        tr: "'for' döngüsü burada derleme zamanında açıldı"
    )
}
