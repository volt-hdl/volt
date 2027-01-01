//! W2016'nın büyüyen toplam kapsamının kısa taraması (ADR-0200
//! "Doğrulama", #824): zincir, bağlam, okuyan ve işaret bileşimleri. Model
//! `cut_scan`'dedir.
//!
//! Özellik: geçiş uyarısı (W2015, W2016, W2018, W2019) almayan her biçim
//! v0.2.0'da da kabul edilir ve bugün v0.2.0'ın değerini verir.

mod cut_scan;
mod tools;

use cut_scan::{bin, contexts, readers, scan, sel, A, B, E, Q, R, S, Z};

/// Sonucu bugün 9 ya da 16 bitte kalan, v0.2.0'da büyüyen işlemler.
fn chains(signed: bool) -> Vec<E> {
    let (x, y, z, k) = if signed {
        (S, R, Q, E::Const("KS", true))
    } else {
        (A, B, Z, E::Const("K", false))
    };
    let sum = bin("+", x.clone(), y.clone());
    let chain = bin("+", sum.clone(), z.clone());
    let mut out = vec![
        chain.clone(),
        bin("-", z.clone(), bin("-", x.clone(), y.clone())),
        bin("*", bin("*", x.clone(), y.clone()), z.clone()),
        // Değeri (9) 9 bite sığar.
        bin("+", bin("+", k.clone(), k.clone()), k),
        bin("+", sel(x.clone(), sum.clone()), y.clone()),
        // İki yanı da 9 bit: bölmeyi 8 bitlik hedef keser.
        bin("%", sum.clone(), bin("+", z.clone(), z)),
    ];
    if signed {
        out.extend([
            E::Trit(Box::new(chain)),
            bin("+", bin("+", x, E::Trit(Box::new(sum))), y),
        ]);
    }
    out
}

#[test]
fn a_form_without_a_warning_keeps_its_value_and_its_acceptance() {
    let forms = [false, true].into_iter().flat_map(|signed| {
        // Bugün iki yanı da 9 bit; v0.2.0'da E2031 ve E2009.
        let (x, y) = if signed { (S, R) } else { (A, B) };
        let nine = bin("+", x, y);
        chains(signed)
            .into_iter()
            .flat_map(move |chain| {
                let mut all = contexts(&chain, signed);
                all.push(bin("==", chain.clone(), nine.clone()));
                all.push(E::Bits(Box::new(chain), 9));
                all
            })
            .flat_map(move |context| readers(&context, signed))
    });
    let [quiet, warned, changing] = scan("growing_sum_scan_tests", forms);
    // Tarama iki yanı da görüyor: bütün biçimleri uyaran ya da hiçbirini
    // uyarmayan bir kural burada düşer.
    assert!(quiet > 900, "{quiet}");
    assert!(warned > 900, "{warned}");
    assert!(changing > 10, "{changing}");
}
