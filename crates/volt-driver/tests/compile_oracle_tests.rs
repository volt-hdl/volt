//! `compile_never_panics`'in ortak yolu ve kâhinleri (ADR-0194 K2).
//!
//! - Tohumlar (hedefin iki iş akışındaki dizinler) bulgusuz geçer.
//! - Her kâhin bozuk bir girdi ya da sonuçta kırmızı verir: kâhinin
//!   kendisi susarsa fuzz da susardı.

mod compile_oracles;
mod const_shadow;
mod ir_shadow;
mod shadow_corpus;
#[path = "../src/stages.rs"]
#[allow(dead_code)]
mod stages;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use compile_oracles::unrolled::unrolled_statements;
use compile_oracles::{
    check, check_on_compiler_stack, compile, judge, Compiled, Oracle, Products, Reached,
    SecondPass, SECOND_PASS_MAX_SV,
};

/// Hedefin tohum dizinleri: `.github/workflows/fuzz-compile-nightly.yml` ve
/// `ci.yml`'nin `fuzz-compile` işi (`seed_directories_are_the_workflows`).
const SEEDS: [&str; 4] = [
    "tests/ui",
    "tests/real_bugs",
    "tests/fuzz_regressions",
    "examples",
];

/// libFuzzer'ın gördüğü önek (`-max_len=4096`, ADR-0080 §6).
const MAX_LEN: usize = 4096;

fn seeds() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        for path in entries.map(|e| e.expect("girdi").path()) {
            if path.is_dir() {
                walk(&path, out);
            } else {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    for dir in SEEDS {
        walk(&shadow_corpus::repo_root().join(dir), &mut out);
    }
    out.sort();
    out
}

/// Bütün tohumlar, bütün olarak ve libFuzzer'ın kestiği önekle, bulgusuz.
#[test]
fn every_seed_passes_every_oracle() {
    let mut reached: BTreeMap<Reached, usize> = BTreeMap::new();
    let mut bad = Vec::new();
    let mut run = |name: String, text: &str| {
        let r = check_on_compiler_stack(text);
        *reached.entry(r.reached).or_default() += 1;
        assert!(!r.skipped, "{name}: tohum atlanmaz (#782)");
        assert_eq!(r.second_pass, r.reached == Reached::Emit, "{name}");
        bad.extend(r.findings.iter().map(|f| format!("{name}: {f}")));
    };
    for path in seeds() {
        let bytes = std::fs::read(&path).expect("tohum okunmalı");
        let name = shadow_corpus::display_name(&path);
        if let Ok(text) = std::str::from_utf8(&bytes) {
            run(name.clone(), text);
        }
        if let Some(Ok(prefix)) = bytes.get(..MAX_LEN).map(std::str::from_utf8) {
            run(format!("{name} (4096 baytlık önek)"), prefix);
        }
    }
    println!("tohumların ulaştığı son aşama: {reached:?}");
    assert!(bad.is_empty(), "{} bulgu:\n{}", bad.len(), bad.join("\n"));
    assert!(reached[&Reached::Emit] >= 250, "{reached:?}");
}

/// Bütün kâhinlerin okuyacak bir şeyi olan küçük tasarım: sabit, enum,
/// register, kontrat (`.sva`).
const DESIGN: &str = "const K : u8 = 3\n\
enum E : u8 { A = 1, B = 2 }\n\
module M {\n\
    in  clk : clock\n\
    in  a : u8\n\
    out y : u8\n\
    out e : E\n\
    reg r : u8 = 0\n\
    on clk { r <= a >> K }\n\
    y = r\n\
    e = E::A\n\
}\n";

/// Derler, sonucu bozar, kâhinleri koşar; önce bozulmamışı temizdir.
fn broken(text: &str, tamper: impl FnOnce(&mut Compiled)) -> Vec<(Oracle, String)> {
    let mut c = compile(text);
    assert_eq!(judge(&c), [], "bozulmadan temiz olmalı");
    tamper(&mut c);
    judge(&c)
        .into_iter()
        .map(|f| (f.oracle, f.detail))
        .collect()
}

fn products(c: &mut Compiled) -> &mut Products {
    c.products.as_mut().expect("tasarım SV'ye ulaşmalı")
}

fn second(c: &mut Compiled) -> &mut SecondPass {
    products(c).second.as_mut().expect("ikinci geçiş koşmalı")
}

/// Tam bir bulgu, o kâhinden; ayrıntı `parts`'ın hepsini taşır.
fn assert_single(found: &[(Oracle, String)], oracle: Oracle, parts: &[&str]) {
    let [(o, detail)] = found else {
        panic!("tek bulgu beklenir: {found:?}");
    };
    assert_eq!(*o, oracle, "{detail}");
    for part in parts {
        assert!(detail.contains(part), "`{part}` yok: {detail}");
    }
}

/// Panik ve taşma çağırana çıkar: libFuzzer hedefinde süreci düşürür.
/// Taşma denetimi bu derlemede açık olmalıdır; hedef kendi derlemesinde
/// onu `compile_error!` ile ister.
#[test]
fn a_panic_and_an_overflow_reach_the_caller() {
    let panicked = std::panic::catch_unwind(|| {
        volt_syntax::with_compiler_stack(|| std::hint::black_box(u8::MAX) + std::hint::black_box(1))
    });
    let payload = panicked.expect_err("taşma panik vermeli");
    let text = payload.downcast_ref::<&str>().copied().unwrap_or("?");
    assert!(text.contains("overflow"), "{text}");
}

/// Çözümü olmayan bir tanı, üreticiye ulaşmayan girdide de bulgudur.
#[test]
fn a_diagnostic_without_help_is_a_finding() {
    let found = broken("module M { y = nope }", |c| {
        assert!(c.reached < Reached::Emit && c.products.is_none());
        c.diagnostics[0].help = None;
    });
    assert_single(&found, Oracle::Diagnostic, &["help"]);
}

/// #765'in biçimi: hatasız tasarımda tipi `<hata>` olan ifade.
#[test]
fn an_error_type_without_a_diagnostic_is_a_finding() {
    let found = broken(DESIGN, |c| {
        let shift = c
            .unit
            .parsed
            .ast
            .exprs
            .iter_idx()
            .map(|(e, x)| (e, x.span))
            .find(|(_, s)| &DESIGN[s.start as usize..s.end as usize] == "a >> K")
            .expect("ifade")
            .0;
        let typeck = &mut products(c).analysis.typeck;
        let error = typeck.types.error();
        typeck.expr_types.insert(shift, error);
    });
    assert_single(&found, Oracle::ErrorType, &["fuzz.volt:9:15", "`a >> K`"]);
}

/// Örneklenmemiş şablon dışarıdadır (ADR-0111), yanındaki modül değil.
#[test]
fn an_error_type_is_ignored_in_an_uninstantiated_template_and_nowhere_else() {
    let text = "module Fir<const N: u32> {\n    out y : u8\n    y = N\n}\n\
                module M {\n    in a : u8\n    out b : u8\n    b = a\n}\n";
    let found = broken(text, |c| {
        let a = c.unit.parsed.ast.exprs.iter_idx().last().expect("ifade").0;
        let typeck = &mut products(c).analysis.typeck;
        let error = typeck.types.error();
        typeck.expr_types.insert(a, error);
    });
    assert_single(&found, Oracle::ErrorType, &["fuzz.volt:8:"]);
}

/// Tip denetimi `clog2`, `zext` gibi yerleşiklerin çağrısını tiplemez; bir
/// `const`'ın değerinde onları sabit değerlendirici hesaplar ve sığmayan
/// değer E2010 alır. Değeri olan böyle bir ifade bulgu değildir, tablo o
/// değeri taşımıyorsa bulgudur.
#[test]
fn a_built_in_call_with_a_constant_value_is_not_an_error_type() {
    let text = "const W : u32 = clog2(8)\nconst N : i8 = -clog2(8) + 1\n\
                module M {\n    in a : u8\n    out b : u8\n    b = a\n}\n";
    let found = broken(text, |c| {
        let ast = &c.unit.parsed.ast;
        let (at, span) = ast
            .exprs
            .iter_idx()
            .find(|(_, e)| matches!(e.kind, volt_ast::ExprKind::Call { .. }))
            .map(|(at, e)| (at, e.span))
            .expect("çağrı");
        without_value(c, at, span);
    });
    assert_single(&found, Oracle::ErrorType, &["fuzz.volt:1:17", "`clog2(8)`"]);
}

#[test]
fn an_emission_that_differs_is_a_finding() {
    let found = broken(DESIGN, |c| {
        second(c).again.modules[0].sv.push_str("// ek\n");
    });
    assert_single(&found, Oracle::TwoEmissions, &["M.sv"]);
    let found = broken(DESIGN, |c| second(c).again.sv.insert(0, ' '));
    assert_single(&found, Oracle::TwoEmissions, &["birleşik SV", "Some(1)"]);
    let found = broken(DESIGN, |c| second(c).again.modules.clear());
    assert_single(&found, Oracle::TwoEmissions, &["dosya sayısı"]);
}

/// Kontratın `.sva` dosyası da karşılaştırılır.
#[test]
fn a_property_file_that_differs_is_a_finding() {
    let text = std::fs::read_to_string(
        shadow_corpus::repo_root().join("tests/ui/pass/22_contracts_basic.volt"),
    )
    .expect("kontratlı tohum");
    let found = broken(&text, |c| {
        second(c).again.sva_files[0].content.push(' ');
    });
    assert_single(&found, Oracle::TwoEmissions, &[".sva"]);
}

/// V16: aynı adda iki sinyal. Gölge karşılaştırması ada göredir, susar.
#[test]
fn an_ir_rule_violation_is_a_finding() {
    let found = broken(DESIGN, |c| {
        let signals = &mut second(c).built.design.modules[0].signals;
        let twin = signals.last().expect("sinyal").clone();
        signals.push(twin);
    });
    assert!(!found.is_empty());
    assert!(
        found.iter().all(|(o, _)| *o == Oracle::IrVerifier),
        "{found:?}"
    );
}

#[test]
fn an_emitter_width_the_ir_does_not_share_is_a_finding() {
    let found = broken(DESIGN, |c| {
        let symbols = &mut second(c).ir_notes[0].symbols;
        let r = symbols.iter_mut().find(|(n, _)| n == "r").expect("r");
        r.1.width = 9;
    });
    assert_single(&found, Oracle::IrShadow, &["M.r", "IR 8 bit", "9 bit"]);
}

/// Üreticinin bildirip IR'nin bilmediği ad ve üreticinin yazmadığı modül.
#[test]
fn a_name_and_a_module_on_one_side_alone_are_findings() {
    let found = broken(DESIGN, |c| {
        let symbols = &mut second(c).ir_notes[0].symbols;
        let sig = symbols[0].1;
        symbols.push(("ghost".into(), sig));
    });
    assert_single(
        &found,
        Oracle::IrShadow,
        &["bilinmeyen üretici adı", "M.ghost"],
    );
    let found = broken(DESIGN, |c| second(c).ir_notes.clear());
    assert_single(&found, Oracle::IrShadow, &["modül eşleşmeyen", "M"]);
}

/// Üreticinin okuduğu sabit (`K`'nin 3'ü) 4 olsaydı.
#[test]
fn an_emitter_constant_the_type_checker_does_not_share_is_a_finding() {
    let found = broken(DESIGN, |c| {
        let notes = &mut second(c).const_notes.consts;
        let shift = notes.iter_mut().find(|n| n.value == Some(3)).expect("K");
        shift.value = Some(4);
    });
    assert_single(
        &found,
        Oracle::ConstShadow,
        &["fuzz.volt:1:16 `3`", "üretici 4, tablo 3"],
    );
}

/// Sabit değerlendirmenin almadığı kolun gövdesinde tablo değer taşımaz
/// (const-eval.md: koşul sabitse yalnız seçilen kol değerlendirilir);
/// üretici kolu yine de katlayabilir, çıktı alınan koldandır.
#[test]
fn an_arm_the_constant_does_not_take_is_not_a_finding() {
    for value in [
        "match A == 127 { true => P { a: (A + 1) / 4 }, _ => P { a: 0 } }",
        "match A { 3 | 127 => P { a: (A + 1) / 4 }, _ => P { a: 0 } }",
        "match A { 127 => P { a: (A + 1) / 4 }, _ => match A { 3 => P { a: (A + 1) / 2 }, _ => P { a: 7 } } }",
        "match A { 255 => P { a: 1 }, _ => P { a: (A + 1) / 4 } }",
        "match E::Y { E::X => P { a: (A + 1) / 4 }, E::Y => P { a: 1 } }",
        "if A == 127 { P { a: (A + 1) / 4 } } else { P { a: 0 } }",
        "if A == 255 { P { a: 0 } } else { P { a: (A + 1) / 4 } }",
    ] {
        assert_eq!(judge(&compile(&struct_const(value))), [], "{value}");
    }
}

/// Alınan kolda değersiz bir okuma bulgudur: istisna yalnız alınmayanındır.
#[test]
fn a_constant_the_table_misses_in_the_taken_arm_is_a_finding() {
    for value in [
        "match A == 127 { true => P { a: 0 }, _ => P { a: (A + 1) / 4 } }",
        "match A { 3 | 255 => P { a: (A + 1) / 4 }, _ => P { a: 0 } }",
        "match E::Y { E::X => P { a: 1 }, E::Y => P { a: (A + 1) / 4 } }",
        "if A == 255 { P { a: (A + 1) / 4 } } else { P { a: 0 } }",
        "if A == 127 { P { a: 0 } } else { P { a: (A + 1) / 4 } }",
    ] {
        let found = broken(&struct_const(value), |c| {
            let (at, span) = c
                .unit
                .parsed
                .ast
                .exprs
                .iter_idx()
                .find(|(_, e)| {
                    matches!(
                        e.kind,
                        volt_ast::ExprKind::Binary {
                            op: volt_ast::BinOp::Div,
                            ..
                        }
                    )
                })
                .map(|(at, e)| (at, e.span))
                .expect("bölme");
            without_value(c, at, span);
        });
        assert_single(&found, Oracle::ConstShadow, &["B1", "`(A + 1) / 4`"]);
    }
}

/// Generic `const S : Trit` (#468) her örnekte tipi Trit olan bir
/// literaldir; tablo ona değer yazmaz, değeri literalin kendisidir.
fn trit_generic(arg: &str, body: &str) -> String {
    format!(
        "module T<const S : Trit> {{\n    in p : i3\n    out m : i6\n    m = {body}\n}}\n\
         module Top {{\n    in p : i3\n    out m : i6\n    let c = T<{arg}> {{ p: p }}\n    m = c.m\n}}\n"
    )
}

#[test]
fn a_generic_trit_literal_is_not_a_finding() {
    let mut bad = Vec::new();
    for arg in ["-1", "0 - 1", "0", "1"] {
        for body in [
            "(p * (S + 1)) * p",
            "(p * (1 + S)) * p",
            "(p * (S - 1)) * p",
            "(p * (S + S)) * p",
            "(p * (S * 1 + 1)) * p",
            "(p * (-S + 1)) * p",
            "(p * S) * p",
            "(S + 1) * p + p",
        ] {
            let c = compile(&trit_generic(arg, body));
            assert_eq!(
                c.reached,
                Reached::Emit,
                "{arg}, {body}: {:?}",
                c.diagnostics
            );
            bad.extend(judge(&c).iter().map(|f| format!("S = {arg}, {body}: {f}")));
        }
    }
    assert!(bad.is_empty(), "{} bulgu:\n{}", bad.len(), bad.join("\n"));
}

/// Üreticinin o literal için okuduğu değer literalinki değilse bulgudur.
/// `-1` bir sabit işlemdir ve değeri tablodadır (#790): fark orada görülür.
#[test]
fn a_generic_trit_literal_read_as_another_value_is_a_finding() {
    let mut c = compile(&trit_generic("-1", "(p * (S + 1)) * p"));
    let notes = &mut second(&mut c).const_notes.consts;
    for n in notes.iter_mut().filter(|n| n.value == Some(-1)) {
        n.value = Some(1);
    }
    let found: Vec<_> = judge(&c)
        .into_iter()
        .map(|f| (f.oracle, f.detail))
        .collect();
    assert_single(
        &found,
        Oracle::ConstShadow,
        &["A ", "`S`", "üretici 1, tablo -1"],
    );
}

/// Tablonun `at`'taki sabit değerini siler: başka konumla yazılan kaydı
/// tablo okumaz.
fn without_value(c: &mut Compiled, at: volt_ast::Idx<volt_ast::Expr>, span: volt_span::Span) {
    let elsewhere = volt_span::Span {
        start: span.start + 1,
        ..span
    };
    products(c)
        .checked
        .insert_const(at, elsewhere, volt_ast::checked::CheckedConst::Int(0));
}

fn struct_const(value: &str) -> String {
    format!(
        "struct P {{ a : u8 }}\nenum E {{ X, Y }}\nconst A : u8 = 255\nconst Q : P = {value}\n\
         module M {{\n    out y : u8\n    y = Q.a\n}}\n"
    )
}

#[test]
fn an_enum_code_the_type_checker_does_not_share_is_a_finding() {
    let found = broken(DESIGN, |c| {
        for e in &mut second(c).const_notes.enums {
            e.codes = Some(vec![2, 1]);
        }
    });
    assert_single(&found, Oracle::ConstShadow, &["[2, 1]", "[1, 2]"]);
}

/// Kısa bir girdi büyük bir SV yazabilir (iç içe blok `for`): ikinci
/// üretim, gölgeler ve IR orada koşmaz, öteki kâhinler koşar.
#[test]
fn a_large_output_skips_the_second_pass_and_keeps_the_other_oracles() {
    let nested = |inner: u32| {
        format!(
            "module N {{\n    in r : [u8; 256]\n    out a : u8\n    out b : u8\n    comb {{\n        \
             for i in 0..200 {{\n            for j in 0..{inner} {{\n                a = r[j]\n                b = r[j]\n            \
             }}\n        }}\n    }}\n}}\n"
        )
    };
    let mut large = compile(&nested(256));
    let p = products(&mut large);
    assert!(p.emitted.sv.len() > SECOND_PASS_MAX_SV);
    assert!(p.second.is_none());
    assert_eq!(judge(&large), []);
    // Bozuk bir tanı orada da bulgudur.
    let mut bad = compile("module M { y = nope }").diagnostics.remove(0);
    bad.help = None;
    large.diagnostics.push(bad);
    let found = judge(&large);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].oracle, Oracle::Diagnostic);

    let mut small = compile(&nested(2));
    assert!(products(&mut small).second.is_some());
}

/// Diske bakılmaz: `use` E1011 alır, `@source` proje içindeyse vardır,
/// dışındaysa E1012; test verisi yoktur.
#[test]
fn the_file_system_is_never_read() {
    let codes = |text: &str| -> Vec<&str> {
        let c = compile(text);
        c.diagnostics.iter().map(|d| d.code.as_str()).collect()
    };
    // Dosya bu testin çalışma dizininde var; yine de yüklenmez.
    let here = "use src::main::X;\nmodule M { out y : u8  y = 0 }\n";
    assert!(Path::new("src/main.rs").is_file());
    // İki kez: #96 (aynı `use` satırında yinelenen E1011).
    assert_eq!(codes(here), ["E1011", "E1011"]);
    let ext = |path: &str| {
        format!(
            "@source(\"{path}\")\nextern module X {{ in a : u8  out b : u8 }}\n\
             module M {{ in a : u8  out y : u8  let x = X {{ a: a }}  y = x.b }}\n"
        )
    };
    assert!(!codes(&ext("rtl/none.sv")).contains(&"E1012"));
    assert!(codes(&ext("../outside.sv")).contains(&"E1012"));
}

/// Derinlik sınırının hemen altındaki tasarım bütün kâhinlerden derleyici
/// yığınında geçer. Hedef [`check_on_compiler_stack`]'i çağırır.
#[test]
fn a_design_just_below_the_depth_limit_fits_the_compiler_stack() {
    let chain = vec!["a"; volt_syntax::MAX_DEPTH as usize - 8].join(" ^ ");
    let text = format!("module M {{\n    in a : u8\n    out y : u8\n    y = {chain}\n}}\n");
    let r = check_on_compiler_stack(&text);
    assert_eq!((r.reached, r.findings), (Reached::Emit, vec![]));
}

/// Bir girdinin sonucu öncekine bağlı değildir (kayıt iş parçacığına
/// yereldir; her koşu temiz başlar).
#[test]
fn a_run_leaves_nothing_behind() {
    for text in [DESIGN, "module M { y = nope }", DESIGN] {
        assert_eq!(check(text).findings, []);
    }
}

/// İş akışlarının fuzz komutu tam olarak [`SEEDS`]'i verir.
#[test]
fn seed_directories_are_the_workflows() {
    for file in ["fuzz-compile-nightly.yml", "ci.yml"] {
        let path = shadow_corpus::repo_root()
            .join(".github/workflows")
            .join(file);
        let text = std::fs::read_to_string(&path).expect("iş akışı okunmalı");
        let run = text
            .split("--features compile compile_never_panics")
            .skip(1)
            .find(|part| part.contains("-- -max_total_time="))
            .and_then(|part| part.split("-- -max_total_time=").next())
            .unwrap_or_else(|| panic!("{file}: fuzz komutu yok"));
        let mut dirs: Vec<&str> = run
            .split('"')
            .filter_map(|w| w.strip_prefix("$GITHUB_WORKSPACE/"))
            .filter(|w| *w != "$CORPUS")
            .collect();
        dirs.sort_unstable();
        let mut want = SEEDS.to_vec();
        want.sort_unstable();
        assert_eq!(dirs, want, "{file}");
    }
}

/// #782'nin örneği: `n` atamalı gövde, `outer` x 256 bileşim.
fn nest(outer: u32, n: usize) -> String {
    format!(
        "module N{{in r:[u8;256] out a:u8 comb{{for i in 0..{outer}{{for j in 0..256{{{}}}}}}}}}",
        "a=r[j]\n".repeat(n)
    )
}

fn unrolled(text: &str) -> u64 {
    unrolled_statements(&compile(text).unit.parsed.ast)
}

/// Açılınca sınırı aşan girdi ayrıştırmadan sonra atlanır ve sayılır;
/// sınırın altındaki bütün aşamalardan geçer (#782).
#[test]
fn an_input_that_unrolls_past_the_limit_is_skipped_after_parsing() {
    let r = check(&nest(255, 40));
    assert!(r.skipped);
    assert_eq!((r.reached, r.second_pass), (Reached::Parse, false));
    assert_eq!(r.findings, []);
    let r = check(&nest(2, 40));
    assert!(!r.skipped);
    assert_eq!(r.reached, Reached::Emit);
    // Söz dizimi hatası olan da atlanır, ayrıştırılmış sayılmaz.
    let r = check(&format!("{} module", nest(255, 40)));
    assert!(r.skipped);
    assert_eq!(r.reached, Reached::Nothing);
}

/// Sayım: bileşim x deyim, dosyanın toplamı.
#[test]
fn the_skip_rule_counts_the_statements_of_every_combination() {
    assert_eq!(unrolled(&nest(255, 10)), 652_800);
    assert!(check(&nest(255, 10)).skipped);
    assert_eq!(unrolled(&nest(2, 3)), 2 * 256 * 3);
    let m = |body: &str| {
        format!(
            "const N : u32 = 8\nmodule M {{\n    in r : [u8; 16]\n    in s : bool\n    in t : u1\n    out a : u8\n    comb {{\n        a = 0\n        {body}\n    }}\n}}\n"
        )
    };
    for (body, want) in [
        // Döngü dışındaki deyim sayılmaz.
        ("a = r[0]", 0),
        ("for i in 0..4 { a = r[i] }", 4),
        // Üst düzey sabit ve aritmetiği.
        ("for i in 0..N { a = r[i] }", 8),
        ("for i in 2..N * 2 - 1 { a = r[i] }", 13),
        // Dış değişkene bağlı sınırın en uzun hâli.
        ("for i in 0..4 { for j in 0..i { a = r[j] } }", 4 * 3),
        ("for i in 0..4 { for j in i..4 { a = r[j] } }", 4 * 4),
        // Bütçeyi aşan küme açılmaz (E2027), yanındaki döngü açılır.
        (
            "for i in 0..256 { for j in 0..256 { a = 1 } }  for i in 0..4 { a = 1 }",
            4,
        ),
        ("for i in 0..255 { for j in 0..257 { a = 1 } }", 65_535),
        // Boş döngünün içi açılmaz.
        ("for i in 4..4 { for j in 0..9 { a = r[j] } }", 0),
        // Büyük ifade birden çok deyimdir (yedi düğüm: üç).
        ("for i in 0..4 { a = r[i] + r[0] }", 4 * 3),
        // Koşul, sınanan ve bütün kollar.
        ("for i in 0..4 { if s { a = r[i] } else { a = 1 } }", 4 * 3),
        (
            "for i in 0..4 { match t { 0 => { a = r[i] } _ => { a = 1 } } }",
            4 * 3,
        ),
    ] {
        assert_eq!(unrolled(&m(body)), want, "{body}");
    }
    let two = format!(
        "{}\n{}",
        nest(2, 1),
        nest(3, 1).replace("module N", "module O")
    );
    assert_eq!(unrolled(&two), 5 * 256);
}

/// İç içelik kestirimi üstel büyütmez (her sınır dış değişkeni okur).
#[test]
fn the_skip_rule_reads_the_text_once() {
    let mut body = "a = 1".to_string();
    for d in (1..60).rev() {
        body = format!("for v{d} in v{}..2 {{ {body} }}", d - 1);
    }
    let text = format!("module M {{ out a : u8 comb {{ for v0 in 0..2 {{ {body} }} }} }}");
    assert!(check_on_compiler_stack(&text).skipped);
}

/// #790: üreticinin katladığı sabit işlemler. Tip denetimi hepsinin
/// değerini tabloya yazar; önce bu biçimlerin değeri tabloda yoktu.
const FOLDED: [(&str, &str); 7] = [
    ("u16", "a | (1 & 3)"),
    ("u16", "(K - 1) + a"),
    ("u8", "(200 % 3 & 7) + a"),
    ("u16", "a | (300 | 1)"),
    ("u8", "(A[1] & 3) + a"),
    ("u8", "a & (if K > 3 { 1 | 2 } else { 3 })"),
    ("u8", "a & (match K { 200 => 1 | 2, _ => 4 })"),
];

fn folded(ty: &str, value: &str) -> String {
    format!(
        "const K : u8 = 200\nconst A : [u8; 3] = [1, 2, 3]\nmodule Folded {{\n    in  a : u8\n    out y : {ty}\n    y = {value}\n}}\n"
    )
}

#[test]
fn a_constant_the_emitter_folds_has_its_value_in_the_table() {
    for (ty, value) in FOLDED {
        let r = check(&folded(ty, value));
        assert_eq!(r.findings, [], "{value}");
        assert_eq!((r.reached, r.second_pass), (Reached::Emit, true), "{value}");
    }
}

/// Sabit işlemi olan girdide değer farkı, tabloda olmayan değer ve öteki
/// kâhinlerin bulguları görülür.
#[test]
fn an_input_with_folded_constants_runs_every_oracle() {
    let (ty, value) = FOLDED[1];
    let left = |tamper: &dyn Fn(&mut Compiled)| {
        let mut c = compile(&folded(ty, value));
        tamper(&mut c);
        judge(&c)
            .into_iter()
            .map(|f| (f.oracle, f.detail))
            .collect::<Vec<_>>()
    };
    assert_eq!(left(&|_| ()), []);
    // İki yanda da değer var ve farklı: `K`'nın 200'ü.
    let found = left(&|c| {
        let notes = &mut second(c).const_notes.consts;
        let k = notes.iter_mut().find(|n| n.value == Some(200)).expect("K");
        k.value = Some(201);
    });
    assert_single(&found, Oracle::ConstShadow, &["üretici 201, tablo 200"]);
    // Tabloda değeri olmayan okuma bulgudur: `a` bir porttur.
    let found = left(&|c| {
        let notes = &mut second(c).const_notes.consts;
        let a = notes.iter_mut().find(|n| n.value.is_none()).expect("a");
        a.value = Some(5);
    });
    assert_single(&found, Oracle::ConstShadow, &["tablo değer vermiyor"]);
    let found = left(&|c| second(c).again.sv.push('x'));
    assert!(
        found.iter().any(|(o, _)| *o == Oracle::TwoEmissions),
        "{found:?}"
    );
    let found = left(&|c| second(c).ir_notes.clear());
    assert!(
        found.iter().any(|(o, _)| *o == Oracle::IrShadow),
        "{found:?}"
    );
    let found = left(&|c| {
        let mut d = c
            .diagnostics
            .first()
            .cloned()
            .unwrap_or_else(|| compile("module M {").diagnostics.remove(0));
        d.help = None;
        c.diagnostics.push(d);
    });
    assert_single(&found, Oracle::Diagnostic, &[]);
}

/// #815'in biçimleri: struct literalinin adı struct değil. `Q` sabit, `E`
/// enum, `T` tip takma adı, `C` modül, `f` fonksiyon, `s` port, `l` `let`.
fn named_after(value: &str) -> String {
    format!(
        "struct P {{\n    a : u8\n}}\n\
         enum E {{ X, Y }}\n\
         type T = P\n\
         const Q : P = P {{ a: 7 }}\n\
         fn f(x : u8) -> u8 {{\n    x\n}}\n\
         module C {{\n    in  i : u8\n    out o : u8\n    o = i\n}}\n\
         module M {{\n    in  c : bool\n    in  s : u8\n    out y : u8\n    \
         let l = s + 1\n    let k : P = {value}\n    y = k.a\n}}\n"
    )
}

/// Derleyici bu literali tanısız kabul eder ve tipini `<hata>` bırakır
/// (#815, yanlış değer yok). Issue kapanana dek gece her seferinde onu
/// bulurdu; bulgu sayılmaz.
#[test]
fn a_struct_literal_whose_name_is_no_struct_is_not_a_finding() {
    let mut bad = Vec::new();
    for value in [
        "Q { a: 5 }",
        "Q { a: s }",
        "E { a: s }",
        "E::X { a: s }",
        "T { a: s }",
        "C { a: s }",
        "f { a: s }",
        "clog2 { a: s }",
        "s { a: s }",
        "l { a: s }",
        "if c { P { a: 2 } } else { Q { a: s } }",
        "if c { E { a: s } } else { P { a: 2 } }",
        "if c { Q { a: 1 } } else { Q { a: s } }",
        "match s { 0 => Q { a: 1 }, _ => P { a: s } }",
        "match s { 0 => Q { a: 1 }, _ => E { a: s } }",
    ] {
        let c = compile(&named_after(value));
        assert_eq!(c.reached, Reached::Emit, "{value}: {:?}", c.diagnostics);
        bad.extend(judge(&c).iter().map(|f| format!("{value}: {f}")));
    }
    assert!(bad.is_empty(), "{} bulgu:\n{}", bad.len(), bad.join("\n"));
}

/// Kural yalnız o literali bağışlar: aynı tasarımda alanının değeri,
/// gerçek struct'ın literali ve başka bir ifade `<hata>` tipindeyse
/// bulgudur.
#[test]
fn an_error_type_beside_such_a_literal_is_a_finding() {
    let text = named_after("if c { P { a: 2 } } else { Q { a: s } }");
    for (at, place) in [
        ("P { a: 2 }", "fuzz.volt:20:"),
        ("k.a", "fuzz.volt:21:"),
        ("s", "fuzz.volt:20:"),
    ] {
        let found = broken(&text, |c| {
            let e = c
                .unit
                .parsed
                .ast
                .exprs
                .iter_idx()
                .filter(|(_, x)| &text[x.span.start as usize..x.span.end as usize] == at)
                .last()
                .expect("ifade")
                .0;
            let typeck = &mut products(c).analysis.typeck;
            let error = typeck.types.error();
            typeck.expr_types.insert(e, error);
        });
        assert_single(&found, Oracle::ErrorType, &[place, &format!("`{at}`")]);
    }
}
