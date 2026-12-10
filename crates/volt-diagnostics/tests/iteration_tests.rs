//! Açılmış `for` yinelemelerinin not ve etiket metinleri (`iteration.rs`).
//!
//! Metinler volt-hir'den taşındı (#635): modül düzeyi açılımın toplayıcısı,
//! tip denetiminin yineleme başına denetimi (ADR-0172 §4) ve SV üreticisinin
//! döngü değişkeni E2005'i aynı metni yazar. Beklenen metinler ADR-0172
//! §4'ün yazdığı biçimdir; aralıklar zincirlerden elle hesaplandı.
//!
//! Dil seçimi süreç genelidir: bütün denetimler tek testte, sırayla.

use volt_diagnostics::iteration::{iteration_ranges, many_iterations_note, one_iteration_note};
use volt_diagnostics::{iteration_note, set_lang, unrolled_here_label, IterationChain, Lang};

fn chain(pairs: &[(&str, i128)]) -> IterationChain {
    pairs.iter().map(|&(v, n)| (v.to_string(), n)).collect()
}

#[test]
fn iteration_notes_and_label_in_both_languages() {
    set_lang(Lang::En);

    // Tek yineleme: zincir dıştan içe, virgülle.
    let one = [chain(&[("i", 2), ("j", 0)])];
    assert_eq!(
        iteration_note(&one),
        "in the unrolled 'for' iteration i = 2, j = 0"
    );
    assert_eq!(one_iteration_note(&one[0]), iteration_note(&one));

    // Birden çok yineleme: sayı zincir sayısıdır; aralık değişken başına
    // en küçük..en büyük (sıradan bağımsız), tek değerde yalnız değer.
    let many = [
        chain(&[("i", 3), ("j", 1)]),
        chain(&[("i", -2), ("j", 1)]),
        chain(&[("i", 0), ("j", 1)]),
    ];
    assert_eq!(iteration_ranges(&many), "i = -2..3, j = 1");
    assert_eq!(
        iteration_note(&many),
        "reported once; occurs in 3 unrolled 'for' iterations (i = -2..3, j = 1)"
    );
    assert_eq!(
        many_iterations_note(3, "i = -2..3, j = 1"),
        iteration_note(&many)
    );

    // Kısa zincir (iç döngü bütçeyi aştı, ADR-0172 §6): aralık konuma göre;
    // eksik konum yalnız uzun zincirlerden gelir.
    let mixed = [chain(&[("i", 0)]), chain(&[("i", 1), ("k", 7)])];
    assert_eq!(iteration_ranges(&mixed), "i = 0..1, k = 7");

    assert_eq!(
        unrolled_here_label(),
        "'for' loop unrolled at compile time here"
    );

    set_lang(Lang::Tr);
    assert_eq!(
        iteration_note(&one),
        "'for' döngüsünün i = 2, j = 0 yinelemesinde"
    );
    assert_eq!(
        iteration_note(&many),
        "bir kez raporlandı; 3 açılmış 'for' yinelemesinde geçiyor (i = -2..3, j = 1)"
    );
    assert_eq!(
        unrolled_here_label(),
        "'for' döngüsü burada derleme zamanında açıldı"
    );
    set_lang(Lang::En);
}
