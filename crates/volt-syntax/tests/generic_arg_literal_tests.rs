//! Negatif literal argümanın değeri işaret ve büyüklüktür (#485, ADR-0176).
//!
//! Generic argüman bir derleme zamanı sabitidir ve parametrenin tipine
//! sığmalıdır (sv-mapping.md §9: sığmayan E2010, sabit olmayan E2008).
//! Çıplak literal 2^128 - 1'e kadar okunur (#207). Negatif literal ise
//! ayrıştırıcının `i128` değerlendirmesinden geçiyordu: büyüklüğü 2^127 ve
//! üstü olan `-K` (`i128`'in en küçük değeri -2^127 dahil) "sabit değil"
//! sayılıp E2008 alıyordu. Beklenenler elle: `-K` bir sabittir; i8'e
//! sığmaz (E2010, alt sınır -128), `sint<128>`'e -2^127 sığar, -(2^127 + 1)
//! sığmaz. Ayrıca monomorfun parametre tablosu (`GenerateInfo::mono_params`):
//! bildirilen tip, değer ve her örneklemedeki argüman konumu.

use volt_ast::{ItemKind, SourceFile, TypeRefKind};
use volt_span::FileId;
use volt_syntax::parser::{parse, ParseResult};

fn p(src: &str) -> ParseResult {
    parse(FileId(0), src)
}

fn module_names(ast: &SourceFile) -> Vec<String> {
    ast.items
        .iter()
        .filter_map(|&i| match &ast.items_arena[i].kind {
            ItemKind::Module(m) => Some(m.name.text.clone()),
            _ => None,
        })
        .collect()
}

fn design(ty: &str, args: &[&str]) -> String {
    let mut src = format!(
        "module P<const K : {ty}> {{
    in  x : u8
    out y : u8
    y = x
}}

module Top {{
    in  x : u8
    out y : u8
"
    );
    for (i, arg) in args.iter().enumerate() {
        src.push_str(&format!("    let p{i} = P<{arg}> {{ x: x }}\n"));
    }
    src.push_str("    y = p0.y\n}\n");
    src
}

// 2^127 - 1, 2^127, 2^127 + 1 ve 2^128 - 1.
const I128_MAX: &str = "170141183460469231731687303715884105727";
const TWO_127: &str = "170141183460469231731687303715884105728";
const TWO_127_P1: &str = "170141183460469231731687303715884105729";
const U128_MAX: &str = "340282366920938463463374607431768211455";

/// Büyüklüğü `i128`'e sığmayan negatif literal bir sabittir: E2008 değil,
/// parametrenin tipine sığmıyorsa E2010. Önce -2^127 ve altı E2008 alıyordu.
#[test]
fn a_negative_literal_beyond_i128_is_a_constant_that_does_not_fit() {
    for mag in [I128_MAX, TWO_127, TWO_127_P1, U128_MAX] {
        for (arg, ty, min) in [
            (format!("-{mag}"), "i8", "-128"),
            (format!("(-{mag})"), "i8", "-128"),
            (format!("-{mag}"), "u8", "0"),
            (format!("-{mag}"), "sint<16>", "-32768"),
        ] {
            let r = p(&design(ty, &[&arg]));
            assert_eq!(r.error_codes(), ["E2010"], "P<{arg}> : {ty}");
            let shown = match ty {
                "sint<16>" => "i16",
                other => other,
            };
            assert_eq!(
                r.diagnostics[0].message,
                format!(
                    "generic argument -{mag} does not fit in the parameter K : {shown} of P (minimum {min})"
                ),
            );
        }
    }
}

/// `sint<128>`'in en küçük değeri -2^127'dir (const-eval.md §1: `-K`, K =
/// 2^127, taşma değildir): sığar ve monomorfu adlandırır. Bir altı sığmaz.
#[test]
fn the_minimum_of_a_128_bit_parameter_fits() {
    let r = p(&design("sint<128>", &[&format!("-{TWO_127}")]));
    assert_eq!(r.error_codes(), Vec::<&str>::new());
    assert_eq!(
        module_names(&r.ast),
        [format!("P_n{TWO_127}"), "Top".to_string()]
    );

    let r = p(&design("sint<128>", &[&format!("-{TWO_127_P1}")]));
    assert_eq!(r.error_codes(), ["E2010"]);
    assert_eq!(
        r.diagnostics[0].message,
        format!(
            "generic argument -{TWO_127_P1} does not fit in the parameter K : i128 of P (minimum -{TWO_127})"
        ),
    );
    assert_eq!(
        r.diagnostics[0].help.as_deref(),
        Some(
            format!("use a value from -{TWO_127} to {I128_MAX}, or declare K with a wider type")
                .as_str()
        )
    );
}

/// Aralığını ayrıştırıcının okumadığı tipte (`Trit`) negatif literal
/// monomorfu adlandırır; değer kümesini tip denetimi denetler (E2011).
#[test]
fn a_negative_literal_beyond_i128_names_a_monomorph_of_an_unranged_parameter() {
    let r = p(&design("Trit", &[&format!("-{TWO_127_P1}")]));
    assert_eq!(r.error_codes(), Vec::<&str>::new());
    assert_eq!(
        module_names(&r.ast),
        [format!("P_n{TWO_127_P1}"), "Top".to_string()]
    );
}

/// Sıfırın işareti yoktur: `-0`, `(-0)` ve `0` aynı monomorfu adlandırır
/// (`P_0`); işaretsiz parametreye de sığar.
#[test]
fn minus_zero_is_zero() {
    for ty in ["i8", "u8"] {
        let r = p(&design(ty, &["-0", "0", "(-0)"]));
        assert_eq!(r.error_codes(), Vec::<&str>::new(), "{ty}");
        assert_eq!(module_names(&r.ast), ["P_0", "Top"], "{ty}");
    }
}

/// Kapsam: literal ve `-literal` dışındaki sabit ifade yine `i128`
/// değerlendirmesindedir; `i128`'e sığmayan bir literal taşıyan aritmetik
/// E2008 kalır (ADR-0176 Sınırlar).
#[test]
fn arithmetic_on_a_literal_beyond_i128_is_still_e2008() {
    for arg in [format!("0 - {TWO_127_P1}"), format!("- -{TWO_127_P1}")] {
        let r = p(&design("i8", &[&arg]));
        assert_eq!(r.error_codes(), ["E2008"], "P<{arg}>");
    }
}

/// Monomorfun parametre tablosu: her const parametre için bildirilen tipin
/// şablondaki referansı, argümanın işareti ve büyüklüğü ve monomorfu
/// adlandıran her örneklemedeki argümanın konumu (ADR-0176).
#[test]
fn the_monomorph_records_its_declared_types_values_and_argument_sites() {
    let src = "type W = Trit
const NEG : i8 = -1

module M<const K : u8, const S : W> {
    in  x : u8
    out y : u8
    y = x
}

module Top {
    in  x : u8
    out y : u8
    out z : u8
    out w : u8
    let a = M<7, -1> { x: x }
    let b = M<3 + 4, NEG> { x: x }
    let c = M<9, 2> { x: x }
    y = a.y
    z = b.y
    w = c.y
}
";
    let r = p(src);
    assert_eq!(r.error_codes(), Vec::<&str>::new());
    assert_eq!(module_names(&r.ast), ["M_7_n1", "M_9_2", "Top"]);
    let text = |span: volt_span::Span| &src[span.start as usize..span.end as usize];
    let params_of = |name: &str| {
        let span = r
            .ast
            .items
            .iter()
            .find_map(|&i| match &r.ast.items_arena[i].kind {
                ItemKind::Module(m) if m.name.text == name => Some(m.name.span),
                _ => None,
            })
            .expect("monomorf");
        &r.ast.generate.mono_params[&span]
    };

    let first = params_of("M_7_n1");
    assert_eq!(first.len(), 2);
    assert_eq!((first[0].negative, first[0].magnitude), (false, 7));
    assert_eq!((first[1].negative, first[1].magnitude), (true, 1));
    assert!(matches!(
        r.ast.types[first[0].ty].kind,
        TypeRefKind::UInt(8)
    ));
    assert_eq!(text(r.ast.types[first[1].ty].span), "W");
    // İki örnekleme aynı monomorfu adlandırır: her parametrede iki konum.
    let sites = |i: usize| -> Vec<&str> { first[i].args.iter().map(|&s| text(s)).collect() };
    assert_eq!(sites(0), ["7", "3 + 4"]);
    assert_eq!(sites(1), ["-1", "NEG"]);

    let second = params_of("M_9_2");
    assert_eq!((second[0].negative, second[0].magnitude), (false, 9));
    assert_eq!((second[1].negative, second[1].magnitude), (false, 2));
    let sites: Vec<&str> = second[1].args.iter().map(|&s| text(s)).collect();
    assert_eq!(sites, ["2"]);
    // Şablonun tip referansı iki monomorfta aynıdır.
    assert_eq!(first[1].ty, second[1].ty);

    // Generic olmayan modülün girişi yoktur.
    assert_eq!(r.ast.generate.mono_params.len(), 2);
}
