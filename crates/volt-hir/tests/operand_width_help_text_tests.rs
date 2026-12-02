//! E2001 operand uyumsuzluğunun help metni, değer geniş operanddan dar
//! yazılı bir hedefe girdiğinde (#170, bakımcı kararı 2026-12-02): makine
//! önerisi yok, help iki yolu yazar: dar operandı genişletip ya değerin
//! alt bitlerini açıkça seçmek (ADR-0099 §2'nin daraltma biçimi) ya da
//! hedefi en az geniş operand kadar yapmak. Hedef yeterince genişken help
//! bugünkü gibidir. İki yolun derlendiği `operand_width_suggestion_tests`
//! dosyasında sınanır.
//!
//! Dil süreç genelinde bir ayardır (`set_lang`): iki dil tek test
//! fonksiyonunda, sırayla denetlenir; paralel bir test başka dilde okumasın
//! diye bu dosyada başka test yoktur.

use volt_diagnostics::{set_lang, Diagnostic, Lang};
use volt_hir::analyze;
use volt_syntax::{parse, FileId};

fn the_e2001(src: &str) -> Diagnostic {
    let parsed = parse(FileId(0), src);
    assert!(parsed.diagnostics.is_empty(), "parse hataları:\n{src}");
    let diags = analyze(&parsed.ast).diagnostics;
    let codes: Vec<&str> = diags.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, ["E2001"], "tek E2001 beklenir:\n{src}\n{diags:#?}");
    diags.into_iter().next().expect("bir tanı")
}

fn module(ports: &str, body: &str) -> String {
    format!("module M {{\n{ports}\n\n    {body}\n}}\n")
}

#[test]
fn the_help_names_both_ways_when_the_target_is_narrower_than_the_wider_operand() {
    let sum_u9 = module(
        "    in  p : u16\n    in  d : u8\n    out o : u9",
        "o = p + d",
    );
    let sum_i9 = module(
        "    in  p : i16\n    in  d : i8\n    out o : i9",
        "o = p + d",
    );
    let chain_u5 = module(
        "    in  p : u8\n    in  d : u4\n    out o : u5",
        "o = (p + d) << 1",
    );
    let wide_u16 = module(
        "    in  p : u16\n    in  d : u8\n    out o : u16",
        "o = p & d",
    );
    // (dil, kaynak, beklenen help)
    let cases = [
        (
            Lang::En,
            &sum_u9,
            "widen the narrow operand, (expr as u16), and either keep the low 9 bits of the \
             value explicitly, (value)[8:0] as u9, or make the 9-bit target at least 16 bits wide",
        ),
        (
            Lang::En,
            &sum_i9,
            "widen the narrow operand, (expr as i16), and either keep the low 9 bits of the \
             value explicitly, (value)[8:0] as i9, or make the 9-bit target at least 16 bits wide",
        ),
        (
            Lang::En,
            &chain_u5,
            "widen the narrow operand, (expr as u8), and either keep the low 5 bits of the \
             value explicitly, (value)[4:0] as u5, or make the 5-bit target at least 8 bits wide",
        ),
        (
            Lang::En,
            &wide_u16,
            "widen the narrow operand: (expr as u16)",
        ),
        (
            Lang::Tr,
            &sum_u9,
            "dar operandı genişletin, (ifade as u16); sonra ya değerin alt 9 bitini açıkça \
             seçin, (değer)[8:0] as u9, ya da 9 bitlik hedefi en az 16 bit yapın",
        ),
        (
            Lang::Tr,
            &chain_u5,
            "dar operandı genişletin, (ifade as u8); sonra ya değerin alt 5 bitini açıkça \
             seçin, (değer)[4:0] as u5, ya da 5 bitlik hedefi en az 8 bit yapın",
        ),
        (
            Lang::Tr,
            &wide_u16,
            "dar operandı genişletin: (ifade as u16)",
        ),
    ];
    for (lang, src, help) in cases {
        set_lang(lang);
        let d = the_e2001(src);
        assert_eq!(d.help.as_deref(), Some(help), "{lang:?}:\n{src}");
    }
    set_lang(Lang::En);
}
