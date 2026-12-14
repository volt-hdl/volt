//! Takma adla bildirilen generic Trit parametresi (#484) ve generic Trit
//! argümanının değer kümesi (#485); ADR-0176.
//!
//! #484: `type W = Trit` ile `module M<const S : W>`. Ayrıştırıcı
//! parametrenin literaline bildirilen tipini yazar (ADR-0148); tip yolu `W`
//! çözülmediği için tip denetimi literali Trit saymıyordu: `S * x` (x : i8)
//! literal çarpımı kuralıyla i16'ydı, `x[S]` tanısız kabul ediliyordu.
//! Beklenenler spec'ten elle: takma ad hedef tipini adlandırır, S bir
//! Trit'tir ve ADR-0148'in kuralları uygulanır (type-inference.md §3.2:
//! bildirilen tipi `Trit` olan parametre Trit tiplidir; §3.3 `Trit * iN` iN,
//! `Trit ± Trit` i3; §3.4 `-Trit` Trit; §3.5 ve ADR-0146: Trit indeks
//! E2003).
//!
//! #485: Trit'in değer kümesi {-1, 0, +1} (ADR-0003); kümenin dışındaki
//! argüman E2011 alır (type-inference.md §3.2). Önce değer yalnız S'nin
//! tiplendiği yerde denetleniyordu: gövdesi S'yi kullanmayan modül `M<2>`'yi
//! tanısız kabul ediyordu.

use volt_ast::{ItemKind, StmtKind};
use volt_diagnostics::Diagnostic;
use volt_hir::{analyze, AnalysisResult};
use volt_syntax::{parse, FileId};

fn analyzed(src: &str) -> (volt_ast::SourceFile, AnalysisResult) {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "parse hataları: {:?}\n{src}",
        parsed.error_codes()
    );
    let result = analyze(&parsed.ast);
    (parsed.ast, result)
}

/// Tanılar; iskeletin okunmayan giriş portlarının W1001'i sayılmaz.
fn diags(src: &str) -> Vec<Diagnostic> {
    let mut d = analyzed(src).1.diagnostics;
    d.retain(|d| d.code.as_str() != "W1001");
    d
}

/// Hata ve uyarı kodları, sıralı.
fn codes(src: &str) -> Vec<String> {
    let mut c: Vec<String> = diags(src)
        .iter()
        .map(|d| d.code.as_str().to_string())
        .collect();
    c.sort();
    c
}

/// Tanının birincil konumunun kaynaktaki metni.
fn primary_text<'a>(src: &'a str, d: &Diagnostic) -> &'a str {
    let span = d.primary_span().expect("birincil konum").span;
    &src[span.start as usize..span.end as usize]
}

/// `module_name` modülündeki `let`'lerin (ad, değerinin tipi), sırayla.
fn let_types(src: &str, module_name: &str) -> Vec<(String, String)> {
    let (ast, result) = analyzed(src);
    let mut out = Vec::new();
    for &item in &ast.items {
        let ItemKind::Module(m) = &ast.items_arena[item].kind else {
            continue;
        };
        if m.name.text != module_name {
            continue;
        }
        for &s in &m.body {
            if let StmtKind::Let(l) = &ast.stmts[s].kind {
                let ty = result
                    .typeck
                    .expr_types
                    .get(&l.value)
                    .map(|&t| result.typeck.types.display(t))
                    .unwrap_or_else(|| "?".to_string());
                out.push((l.name.text.clone(), ty));
            }
        }
    }
    assert!(!out.is_empty(), "{module_name} modülünde let yok:\n{src}");
    out
}

const ALIASES: &str = "type V = W\ntype W = Trit\ntype Byte = i8\n";

/// `G<{params}>` şablonu ve `G<{args}>` örneği; G'nin portları x : i8,
/// t : Trit, c : bool.
fn design(params: &str, args: &str, body: &str) -> String {
    format!(
        "{ALIASES}
module G<{params}> {{
    in  x : i8
    in  u : u8
    in  t : Trit
    in  c : bool
    out o : bool
{body}
    o = c
}}

module Top {{
    in  x : i8
    in  u : u8
    in  t : Trit
    in  c : bool
    out o : bool
    let g = G<{args}> {{ x: x, u: u, t: t, c: c }}
    o = g.o
}}
"
    )
}

/// S'li biçim ve elle beklenen tipi (ADR-0148'in tablosu, §3.3 ve §3.4).
const FORMS: &[(&str, &str)] = &[
    ("S * x", "i8"),
    ("-S * x", "i8"),
    ("-(S * x)", "i9"),
    ("S * S", "Trit"),
    ("S + t", "i3"),
    ("S + 1", "i3"),
    ("-S", "Trit"),
    ("S", "Trit"),
    ("if c { S } else { -S }", "Trit"),
    ("S == 1", "bool"),
];

fn lets() -> String {
    FORMS
        .iter()
        .enumerate()
        .map(|(k, (form, _))| format!("    let l{k} = {form}\n"))
        .collect()
}

/// Takma adla (`W`), takma ad zinciriyle (`V`) ve iki parametreli şablonun
/// ikinci parametresi olarak bildirilen S, `const S : Trit` ile aynı
/// tiplenir; S = +1, 0, -1 için. Önce (main) `S * x` i16, `-(S * x)` i17,
/// `S` ve `-S` literal, `S == 1` E2005 idi.
#[test]
fn an_alias_typed_parameter_is_typed_like_a_trit_parameter() {
    for (params, prefix) in [
        ("const S : Trit", ""),
        ("const S : W", ""),
        ("const S : V", ""),
        ("const K : u8, const S : W", "7, "),
        ("const S : W, const K : u8", ""),
    ] {
        for arg in ["1", "0", "-1"] {
            let args = if params.ends_with("const K : u8") {
                format!("{arg}, 7")
            } else {
                format!("{prefix}{arg}")
            };
            let src = design(params, &args, &lets());
            assert_eq!(codes(&src), Vec::<String>::new(), "G<{params}>, G<{args}>");
            let name = match (params.contains("const K"), arg) {
                (false, "-1") => "G_n1".to_string(),
                (false, _) => format!("G_{arg}"),
                (true, _) if prefix.is_empty() => {
                    format!("G_{}_7", arg.replace('-', "n"))
                }
                (true, _) => format!("G_7_{}", arg.replace('-', "n")),
            };
            let types = let_types(&src, &name);
            for (k, (form, expected)) in FORMS.iter().enumerate() {
                assert_eq!(types[k].1, *expected, "G<{params}>, G<{args}>: `{form}`");
            }
        }
    }
}

/// Aynı şablonda her parametrenin tipi kendisinindir: `const K : Byte`
/// (`type Byte = i8`) literal kalır (`K * x` literal × i8, i16; ADR-0148 §3),
/// yanındaki `const S : W` Trit'tir (`S * x` i8).
#[test]
fn an_alias_of_another_type_keeps_the_literal_typing() {
    let src = design(
        "const K : Byte, const S : W",
        "3, 1",
        "    let a = K * x\n    let b = S * x\n    let d = -K",
    );
    assert_eq!(codes(&src), ["W2012"], "`let d = -K` tipsiz literal: W2012");
    let types = let_types(&src, "G_3_1");
    assert_eq!(types[0].1, "i16");
    assert_eq!(types[1].1, "i8");
}

/// Trit olmayan yerde S yine Trit'tir: indeks (ADR-0146), i8'e atama ve
/// işaretsiz çarpan E2003; `~S` E2003 (ADR-0142). Takma adlı biçim önce
/// dördünü de tanısız kabul ediyordu.
#[test]
fn what_a_trit_cannot_do_is_rejected_for_an_alias_typed_parameter() {
    for ty in ["W", "V"] {
        for body in [
            "    out y : bool\n    y = u[S]",
            "    out y : u2\n    y = u[S +: 2]",
            "    out y : i8\n    y = S",
            "    out y : u8\n    y = S * u",
            "    out y : Trit\n    y = ~S",
        ] {
            let src = design(&format!("const S : {ty}"), "1", body);
            let errors: Vec<String> = codes(&src)
                .into_iter()
                .filter(|c| c.starts_with('E'))
                .collect();
            assert_eq!(errors, ["E2003"], "const S : {ty}:\n{body}");
        }
    }
}

/// Kendine dönen takma ad bir tip değildir (E4009, bildirimlerinde); ona
/// bağlı parametre Trit sayılmaz ve denetim sonlanır.
#[test]
fn a_cyclic_alias_is_not_a_trit() {
    let src = "type A = B
type B = A

module G<const S : A> {
    in  x : i8
    out y : i16

    let p = S * x
    y = p
}

module Top {
    in  x : i8
    out y : i16

    let g = G<1> { x: x }
    y = g.y
}
";
    // Döngüyü ayrıştırıcı bildirir (E4009, iki takma adda).
    let parsed = parse(FileId(0), src);
    assert_eq!(parsed.error_codes(), ["E4009", "E4009"]);
    let result = analyze(&parsed.ast);
    let p = parsed
        .ast
        .items
        .iter()
        .find_map(|&i| match &parsed.ast.items_arena[i].kind {
            ItemKind::Module(m) if m.name.text == "G_1" => Some(m.body[0]),
            _ => None,
        })
        .expect("G_1");
    let StmtKind::Let(l) = &parsed.ast.stmts[p].kind else {
        panic!("let p");
    };
    // Trit olsaydı çarpım i8 olurdu; literal × i8, i16.
    let ty = result.typeck.expr_types[&l.value];
    assert_eq!(result.typeck.types.display(ty), "i16");
}

/// ADR-0176: monomorfun parametre tipleri şablondaki gibi çözülür. Tanımsız
/// tip adı, örneklenmeyen şablonda aldığı E1001'i örneklenen şablonda da
/// alır (önce tanısızdı), tip adının konumunda ve örnek sayısından bağımsız
/// bir kez; önceki parametreyi ya da kök const'u okuyan genişlik
/// (`uint<W>`) tanısız kalır.
#[test]
fn the_declared_types_of_an_instantiated_module_are_resolved() {
    let unknown = |instances: &str| {
        format!(
            "module G<const S : Missing> {{
    in  x : u8
    out y : u8
    y = x
}}

module Top {{
    in  x : u8
    out y : u8
    out z : u8
{instances}
}}
"
        )
    };
    let none = unknown("    y = x\n    z = x");
    let one = unknown("    let g = G<1> { x: x }\n    y = g.y\n    z = x");
    let two =
        unknown("    let g = G<1> { x: x }\n    let h = G<2> { x: x }\n    y = g.y\n    z = h.y");
    for src in [&none, &one, &two] {
        let d = diags(src);
        let found: Vec<&str> = d.iter().map(|d| d.code.as_str()).collect();
        // Her monomorf aynı konumda aynı tanıyı verir; sürücü katlar.
        assert!(
            !found.is_empty() && found.iter().all(|c| *c == "E1001"),
            "{found:?}\n{src}"
        );
        for diag in &d {
            assert_eq!(primary_text(src, diag), "Missing");
            assert_eq!(diag.message, "undefined name: 'Missing'");
        }
    }
    assert_eq!(diags(&none).len(), 1);
    assert_eq!(diags(&one).len(), 1);

    let widths = "const WIDTH : u32 = 4

module G<const W : u32, const K : uint<W>, const J : uint<WIDTH>> {
    in  x : u8
    out y : u8
    y = x + K + J
}

module Top {
    in  x : u8
    out y : u8
    let g = G<4, 3, 2> { x: x }
    y = g.y
}
";
    assert_eq!(codes(widths), Vec::<String>::new());
}

/// #485: gövdesi S'yi kullanmayan modülde kümenin dışındaki argüman E2011
/// alır, argümanın konumunda, Trit bağlamındaki literalin iletisiyle; değer
/// işaretiyle yazılır. Kümedeki argüman (-1, 0, +1) tanısızdır. Takma adlı
/// parametrede de aynıdır (#484).
#[test]
fn an_out_of_set_argument_of_an_unused_trit_parameter_is_e2011() {
    for ty in ["Trit", "W", "V"] {
        for (arg, shown) in [
            ("2", "2"),
            ("-2", "-2"),
            ("3", "3"),
            (
                "170141183460469231731687303715884105728",
                "170141183460469231731687303715884105728",
            ),
            (
                "-170141183460469231731687303715884105729",
                "-170141183460469231731687303715884105729",
            ),
        ] {
            let src = design(&format!("const S : {ty}"), arg, "");
            let d = diags(&src);
            assert_eq!(d.len(), 1, "G<{arg}>, const S : {ty}: {d:?}");
            assert_eq!(d[0].code.as_str(), "E2011");
            assert_eq!(d[0].message, "Trit literal must be {-1, 0, +1}");
            assert_eq!(primary_text(&src, &d[0]), arg);
            assert_eq!(
                d[0].primary_span().expect("birincil konum").label,
                format!("{shown} is not in this set")
            );
            assert_eq!(d[0].help.as_deref(), Some("make the value -1, 0 or 1"));
        }
        for arg in ["1", "0", "-1", "(-1)", "0 - 1"] {
            let src = design(&format!("const S : {ty}"), arg, "");
            assert_eq!(
                codes(&src),
                Vec::<String>::new(),
                "G<{arg}>, const S : {ty}"
            );
        }
    }
}

/// Tanı argümanındır: aynı monomorfu adlandıran her örnekleme kendi
/// argümanında bir E2011 alır; adıyla verilen sabit (`G<TWO>`) adında.
#[test]
fn every_instantiation_with_the_argument_is_reported() {
    let src = "const TWO : u8 = 2

module G<const S : Trit> {
    in  x : u8
    out y : u8
    y = x
}

module Top {
    in  x : u8
    out y : u8
    out z : u8
    out w : u8
    let a = G<2> { x: x }
    let b = G<TWO> { x: x }
    let c = G<1> { x: x }
    y = a.y
    z = b.y
    w = c.y
}
";
    let d = diags(src);
    let mut at: Vec<&str> = d.iter().map(|d| primary_text(src, d)).collect();
    at.sort_unstable();
    assert_eq!(at, ["2", "TWO"], "{d:?}");
    assert!(d.iter().all(|d| d.code.as_str() == "E2011"));
}

/// Gövdenin tiplediği parametre değerini orada denetletir (ADR-0148):
/// argüman ikinci bir tanı almaz. Bir parametre kullanılıp öteki
/// kullanılmıyorsa her biri kendi yerinde bir E2011 alır.
#[test]
fn a_parameter_the_body_uses_is_reported_once_where_it_is_used() {
    let used = design("const S : Trit", "2", "    out y : i8\n    y = S * x");
    let d = diags(&used);
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].code.as_str(), "E2011");
    assert_eq!(primary_text(&used, &d[0]), "S");

    let mixed = design(
        "const S : Trit, const R : W",
        "2, 3",
        "    out y : i8\n    y = S * x",
    );
    let d = diags(&mixed);
    let mut at: Vec<&str> = d.iter().map(|d| primary_text(&mixed, d)).collect();
    at.sort_unstable();
    assert_eq!(at, ["3", "S"], "{d:?}");

    // İki monomorf: biri S'yi kullanan `G<2>`, öteki aynı şablonun
    // kümedeki `G<1>`'i. Kullanım kaydı monomorf başınadır.
    let unused_after_used = "module U<const S : Trit> {
    in  x : i8
    out y : i8
    y = S * x
}

module N<const S : Trit> {
    in  x : i8
    out y : i8
    y = x
}

module Top {
    in  x : i8
    out y : i8
    out z : i8
    let u = U<1> { x: x }
    let n = N<2> { x: x }
    y = u.y
    z = n.y
}
";
    let d = diags(unused_after_used);
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(primary_text(unused_after_used, &d[0]), "2");
}

/// Kullanım kaydı monomorf başınadır: gövdesi modül düzeyi `for` ile
/// kurulan şablonun `G<1, 2>` örneği S'yi tipler (E2011 kullanım yerinde),
/// `G<0, 2>` örneğinin gövdesi boştur ve S'yi tiplemez (E2011 argümanda).
/// İlk monomorfun kaydı ikincisine taşınsaydı `G<0, 2>` tanısız kalırdı.
#[test]
fn use_is_recorded_per_monomorph() {
    let src = "module G<const N : u32, const S : Trit> {
    in  x  : i8
    out ys : [i8; 1]
    for i in 0..N {
        ys[i] = S * x
    }
    for j in N..1 {
        ys[j] = x
    }
}

module Top {
    in  x : i8
    out a : [i8; 1]
    out b : [i8; 1]
    let u = G<1, 2> { x: x }
    let n = G<0, 2> { x: x }
    a = u.ys
    b = n.ys
}
";
    let d = diags(src);
    let mut at: Vec<&str> = d.iter().map(|d| primary_text(src, d)).collect();
    at.sort_unstable();
    assert_eq!(at, ["2", "S"], "{d:?}");
    let argument = d
        .iter()
        .find(|d| primary_text(src, d) == "2")
        .and_then(|d| d.primary_span())
        .expect("argüman tanısı");
    // `G<0, 2>`'nin argümanı: ikinci örnekleme.
    let second = src.find("G<0, 2>").expect("örnek") + "G<0, ".len();
    assert_eq!(argument.span.start as usize, second);
}

/// Trit olmayan parametrenin argümanı bu kuralla denetlenmez: `const K :
/// u8` ve `const K : Byte` (`type Byte = i8`) 2'yi kabul eder.
#[test]
fn a_parameter_of_another_type_is_not_checked_against_the_trit_set() {
    for ty in ["u8", "Byte"] {
        let src = design(&format!("const K : {ty}"), "2", "");
        assert_eq!(codes(&src), Vec::<String>::new(), "const K : {ty}");
    }
}

/// #697: modül düzeyi `for` gövdesindeki S, döngünün dışındaki S ile aynı
/// tiplenir; iç içe döngüde ve takma adlı parametrede de. Açılım gövdenin
/// `let`'ini yineleme adıyla modül gövdesine yazar. Beklenen tipler
/// ADR-0148'in tablosundan (§3.3, §3.4): önce (main) döngü içinde `S * x`
/// i16, `-(S * x)` i17, `S + 1` ve `-S` literal idi.
#[test]
fn a_parameter_in_a_module_level_for_is_typed_as_outside_it() {
    const IN_FOR: &[(&str, &str)] = &[
        ("S * x", "i8"),
        ("-S * x", "i8"),
        ("-(S * x)", "i9"),
        ("S + 1", "i3"),
        ("1 + S", "i3"),
        ("-S", "Trit"),
        ("S", "Trit"),
        ("S * S", "Trit"),
    ];
    for ty in ["Trit", "W", "V"] {
        for arg in ["1", "0", "-1"] {
            for nested in [false, true] {
                let mut body = String::new();
                for (k, (form, _)) in IN_FOR.iter().enumerate() {
                    body.push_str(&if nested {
                        format!(
                            "    for a{k} in 0..1 {{\n        for b{k} in 0..N {{\n            let l{k} = {form}\n        }}\n    }}\n"
                        )
                    } else {
                        format!("    for it{k} in 0..N {{\n        let l{k} = {form}\n    }}\n")
                    });
                }
                let src = design(
                    &format!("const N : u32, const S : {ty}"),
                    &format!("1, {arg}"),
                    &body,
                );
                let errors: Vec<String> = codes(&src)
                    .into_iter()
                    .filter(|c| c.starts_with('E'))
                    .collect();
                assert_eq!(
                    errors,
                    Vec::<String>::new(),
                    "const S : {ty}, {arg}, iç içe: {nested}"
                );
                let name = format!("G_1_{}", arg.replace('-', "n"));
                let types = let_types(&src, &name);
                assert_eq!(types.len(), IN_FOR.len(), "{types:?}");
                for (k, (form, expected)) in IN_FOR.iter().enumerate() {
                    assert_eq!(
                        types[k].1, *expected,
                        "const S : {ty}, G<1, {arg}>, iç içe: {nested}: `{form}`"
                    );
                }
            }
        }
    }
}

/// #697: döngü gövdesinde Trit'in yapamadığı reddedilir (indeks, i8'e atama:
/// E2003), kümenin dışındaki argüman kullanıldığı yerde E2011 alır.
#[test]
fn what_a_trit_cannot_do_is_rejected_in_a_module_level_for() {
    for ty in ["Trit", "W"] {
        for (arg, body, expected) in [
            (
                "1",
                "    out y : [bool; 1]\n    for i in 0..N {\n        y[i] = u[S]\n    }",
                "E2003",
            ),
            (
                "1",
                "    out y : [bool; 1]\n    for i in 0..N {\n        y[i] = u[S + 1]\n    }",
                "E2003",
            ),
            (
                "1",
                "    out y : [i8; 1]\n    for i in 0..N {\n        y[i] = S\n    }",
                "E2003",
            ),
            (
                "2",
                "    out y : [i8; 1]\n    for i in 0..N {\n        y[i] = S * x\n    }",
                "E2011",
            ),
        ] {
            let src = design(
                &format!("const N : u32, const S : {ty}"),
                &format!("1, {arg}"),
                body,
            );
            let errors: Vec<String> = codes(&src)
                .into_iter()
                .filter(|c| c.starts_with('E'))
                .collect();
            assert_eq!(errors, [expected], "const S : {ty}:\n{body}");
        }
    }
}
