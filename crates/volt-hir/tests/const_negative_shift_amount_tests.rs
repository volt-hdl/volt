//! Üst düzey bir `const` bildirimindeki negatif kaydırma miktarının tanısı
//! (#491). Sabit değerlendirme `const C : u8 = 1 << -1`'i E2024 ile
//! reddediyordu, ama iletisi pozitif aşırı miktarınındı: etiket `shift must
//! be in the range 0..128`, neden `the result exceeds the i128 range`,
//! yardım `use a smaller shift amount`. Miktar negatif olduğu için neden de
//! yardım da yanlıştı. Tip denetimi aynı durumu bir ifadede (`y = x << -1`)
//! ADR-0149 Karar 6'nın tanısıyla söyler: etiket miktarın üstünde, neden SV'nin
//! işaretsiz okuması, yardım öteki işleç ve mutlak değer. Üst düzey
//! `const`'ta tip denetimi ikinci tanı vermez (`in_const_item`), negatif
//! miktarı sabit değerlendirme bildirir: iki yolun metni aynı olmalı.
//!
//! Beklenen İngilizce metinler ADR-0149 Karar 6'dan elle yazıldı; Türkçe
//! metinler aynı tanının Türkçe karşılığıdır. Dil süreç genelinde bir
//! ayardır (`set_lang`): iki dil tek test fonksiyonunda, sırayla denetlenir,
//! paralel bir test başka dilde okumasın diye bu dosyada başka test yoktur.

use volt_diagnostics::{set_lang, Diagnostic, Lang, NoteKind};
use volt_hir::analyze;
use volt_syntax::{parse, FileId};

/// Tasarımın tek tanısı; E2024 olmalı.
fn the_e2024(src: &str) -> Diagnostic {
    let parsed = parse(FileId(0), src);
    assert!(parsed.diagnostics.is_empty(), "parse hataları:\n{src}");
    let diags = analyze(&parsed.ast).diagnostics;
    let codes: Vec<&str> = diags.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, ["E2024"], "tek E2024 beklenir:\n{src}\n{diags:#?}");
    diags.into_iter().next().expect("bir tanı")
}

/// Tanının okura görünen parçaları: ileti, birincil etiket, etiketin
/// altındaki kaynak metni, neden notları ve yardım.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    message: String,
    label: String,
    under_label: String,
    reasons: Vec<String>,
    help: String,
}

fn shown(src: &str) -> Shown {
    let d = the_e2024(src);
    let primary = d.spans.iter().find(|s| s.primary).expect("birincil etiket");
    Shown {
        message: d.message.clone(),
        label: primary.label.clone(),
        under_label: src[primary.span.start as usize..primary.span.end as usize].to_string(),
        reasons: d
            .notes
            .iter()
            .filter(|n| n.kind == NoteKind::Reason)
            .map(|n| n.text.clone())
            .collect(),
        help: d.help.clone().unwrap_or_default(),
    }
}

fn in_const(value: &str, op: &str, amount: &str) -> String {
    format!("const C : u8 = {value} {op} {amount}\n\nmodule M {{\n    out y : u8\n    y = C\n}}\n")
}

fn in_expression(op: &str, amount: &str) -> String {
    format!("module M {{\n    in  x : u8\n    out y : u8\n    y = x {op} {amount}\n}}\n")
}

/// Bir dildeki beklenen metinler: (ileti, etiket, neden, yardım) için
/// değer, işleç, öteki işleç ve mutlak değerden kurulan biçim.
struct Texts {
    message: fn(i128) -> String,
    label: fn(i128) -> String,
    reason: &'static str,
    help: fn(&str, i128, &str, u128) -> String,
}

const EN: Texts = Texts {
    message: |v| format!("invalid shift amount: {v}"),
    label: |v| format!("this amount is {v} at compile time"),
    reason: "SystemVerilog reads a shift amount as an unsigned number, so a negative amount \
             shifts by a large amount",
    help: |op, v, other, abs| {
        format!(
            "write a non-negative amount, or the other shift operator for the other direction \
             (x {other} {abs} for x {op} {v})"
        )
    },
};

const TR: Texts = Texts {
    message: |v| format!("geçersiz kaydırma miktarı: {v}"),
    label: |v| format!("bu miktar derleme zamanında {v}"),
    reason: "SystemVerilog kaydırma miktarını işaretsiz bir sayı olarak okur; bu yüzden \
             negatif bir miktar büyük bir miktar kadar kaydırır",
    help: |op, v, other, abs| {
        format!(
            "negatif olmayan bir miktar yazın ya da öteki yön için öteki kaydırma işlecini \
             kullanın (x {op} {v} için x {other} {abs})"
        )
    },
};

#[test]
fn a_negative_amount_in_a_const_declaration_reads_like_the_one_in_an_expression() {
    // (sol değer, işleç, yazılan miktar, etiketin altındaki metin, değer,
    // öteki işleç)
    let cases = [
        ("1", "<<", "-1", "-1", -1, ">>"),
        ("1", ">>", "-3", "-3", -3, "<<"),
        ("4", "<<", "(0 - 7)", "0 - 7", -7, ">>"),
    ];
    for (lang, texts) in [(Lang::En, EN), (Lang::Tr, TR)] {
        set_lang(lang);
        for (value, op, amount, under, v, other) in cases {
            let expected = Shown {
                message: (texts.message)(v),
                label: (texts.label)(v),
                under_label: under.to_string(),
                reasons: vec![texts.reason.to_string()],
                help: (texts.help)(op, v, other, v.unsigned_abs()),
            };
            let src = in_const(value, op, amount);
            assert_eq!(shown(&src), expected, "{lang:?}:\n{src}");
            // Aynı tanı, tip denetiminin ifadedeki tanısıyla aynı metin.
            let expr = in_expression(op, amount);
            assert_eq!(shown(&expr), expected, "{lang:?}:\n{expr}");
        }
    }
    set_lang(Lang::En);
}
