//! W2018'in kısa taraması (ADR-0198 "Doğrulama", #802): kol, bağlam, okuyan
//! ve işaret bileşimleri. Model `cut_scan`'dedir.
//!
//! Özellik: geçiş uyarısı (W2015, W2016, W2018, W2019) almayan her biçim
//! v0.2.0'da da kabul edilir ve bugün v0.2.0'ın değerini verir.

// `Trit` yalnız öteki taramada kurulur.
#[allow(dead_code)]
mod cut_scan;
mod tools;

use cut_scan::{bin, contexts, readers, scan, sel, A, B, D, E, R, S};

/// Kolları ayrı genişlikte seçimler.
fn selects(signed: bool) -> Vec<E> {
    let (x, y, k) = if signed {
        (S, R, E::Const("KS", true))
    } else {
        (B, A, E::Const("K", false))
    };
    let sum = bin("+", y.clone(), x.clone());
    vec![
        sel(x.clone(), sum.clone()),
        sel(x.clone(), bin("*", y.clone(), x.clone())),
        sel(sum.clone(), bin("*", y.clone(), x.clone())),
        sel(x.clone(), bin("-", y.clone(), x.clone())),
        // Kolun değeri (4) ortak genişliğe sığar.
        sel(x.clone(), bin("+", k, E::Lit(1))),
        sel(x.clone(), bin(">>", sum.clone(), E::Lit(1))),
        sel(x.clone(), E::If(D, Box::new(y), Box::new(sum))),
    ]
}

#[test]
fn a_form_without_a_warning_keeps_its_value_and_its_acceptance() {
    let forms = [false, true].into_iter().flat_map(|signed| {
        selects(signed)
            .into_iter()
            .flat_map(move |select| contexts(&select, signed))
            .flat_map(move |context| readers(&context, signed))
    });
    let [quiet, warned, changing] = scan("arm_cut_scan_tests", forms);
    // Tarama iki yanı da görüyor: bütün biçimleri uyaran ya da hiçbirini
    // uyarmayan bir kural burada düşer.
    assert!(quiet > 900, "{quiet}");
    assert!(warned > 900, "{warned}");
    assert!(changing > 30, "{changing}");
}
