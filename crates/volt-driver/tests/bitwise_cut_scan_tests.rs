//! W2019'un kısa taraması (ADR-0199 "Doğrulama", #818): `& | ^`'nin geniş
//! ve dar işleneni, bağlam, okuyan ve işaret bileşimleri. Model
//! `cut_scan`'dedir.
//!
//! Özellik: geçiş uyarısı (W2015, W2016, W2018, W2019) almayan her biçim
//! v0.2.0'da da kabul edilir ve bugün v0.2.0'ın değerini verir.

mod cut_scan;
mod tools;

use cut_scan::{bin, contexts, readers, scan, sel, A, B, E, Q, R, S, Z};

/// Dar yanın genişliğine kesilen işlenenler.
fn wide(signed: bool) -> Vec<E> {
    let (x, y, k) = if signed {
        (S, R, E::Const("KS", true))
    } else {
        (A, B, E::Const("K", false))
    };
    let sum = bin("+", x.clone(), y.clone());
    let product = bin("*", x.clone(), y.clone());
    let mut out = vec![
        sum.clone(),
        product.clone(),
        bin("-", x.clone(), y.clone()),
        // İç kesme de kalkar: 9 değil 10 bit.
        bin("+", sum.clone(), x.clone()),
        // Değeri (4) dar yana sığar.
        bin("+", k, E::Lit(1)),
        bin(">>", sum.clone(), E::Lit(1)),
        bin("|", product.clone(), x.clone()),
        sel(x.clone(), sum.clone()),
    ];
    if signed {
        let t = |x: E| E::Trit(Box::new(x));
        out.extend([
            t(product.clone()),
            t(sum.clone()),
            // Çarpımın tamsayı yanındaki kesme de kalkar.
            t(bin("+", sum, x.clone())),
            bin("+", t(product.clone()), x.clone()),
            sel(x, t(product)),
        ]);
    }
    out
}

/// Öteki yan: yalın girdi, daha az geniş bir toplam, daraltan `as`,
/// tek genişlikli `-x` ve Trit çarpımı.
fn narrow(signed: bool) -> Vec<E> {
    let (x, y) = if signed { (Q, R) } else { (Z, B) };
    let sum = bin("+", x.clone(), y);
    let mut out = vec![
        x.clone(),
        sum.clone(),
        E::As(Box::new(sum), signed, 8),
        bin("&", x.clone(), E::Lit(15)),
    ];
    if signed {
        out.extend([E::Neg(Box::new(x.clone())), E::Trit(Box::new(x))]);
    }
    out
}

#[test]
fn a_form_without_a_warning_keeps_its_value_and_its_acceptance() {
    let mut forms = Vec::new();
    for signed in [false, true] {
        let narrow = narrow(signed);
        for (i, w) in wide(signed).iter().enumerate() {
            let count = contexts(w, signed).len();
            // Her bağlamda başka bir işlem, dar yan ve sıra.
            for j in 0..count {
                let op = ["&", "|", "^"][(i + j) % 3];
                let n = narrow[(i + j / 3) % narrow.len()].clone();
                let cut = if j % 2 == 0 {
                    bin(op, w.clone(), n)
                } else {
                    bin(op, n, w.clone())
                };
                let context = contexts(&cut, signed).swap_remove(j);
                forms.extend(readers(&context, signed));
            }
        }
    }
    let [quiet, warned, changing] = scan("bitwise_cut_scan_tests", forms.into_iter());
    // Tarama iki yanı da görüyor: bütün biçimleri uyaran ya da hiçbirini
    // uyarmayan bir kural burada düşer.
    assert!(quiet > 900, "{quiet}");
    assert!(warned > 900, "{warned}");
    assert!(changing > 30, "{changing}");
}
