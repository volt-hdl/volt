//! #251: bir birimde aynı adlı iki modül, biri ya da ikisi generic iken de
//! E1003'tür; tanı ikinci tanımdadır ve o ad açılmaz (ADR-0041).
//!
//! Monomorfizasyon şablonları ada göre tutuyordu: ikinci `M` birinciyi
//! eziyordu. 0.1.20 iki paketteki iki `M` için örnekte "undefined name:
//! 'M_8'" (E1001) veriyor, aynı dosyadaki iki `M`'yi hatasız derliyordu.

use volt_diagnostics::Diagnostic;
use volt_hir::analyze;
use volt_syntax::{parse, FileId};

const PLAIN: &str = "module M { in x : u8 out y : u8 y = x ^ 1 }\n";
const GENERIC: &str = "module M<const A : u32> { in x : u8 out y : u8 y = x ^ A }\n";

/// Ayrıştırıcının (monomorfizasyon dahil) ve çözümlemenin hataları.
fn errors(src: &str) -> Vec<Diagnostic> {
    let parsed = parse(FileId(0), src);
    let mut all = parsed.diagnostics.clone();
    all.extend(analyze(&parsed.ast).diagnostics);
    all.retain(|d| d.code.as_str().starts_with('E'));
    all
}

/// `M`'yi `inst` yazılışıyla örnekleyen modül.
fn top(inst: &str) -> String {
    format!("module Top {{ in x : u8 out a : u8 let p = {inst} {{ x: x }} a = p.y }}\n")
}

/// `src`'deki n'inci `module M` bildiriminin ad konumu.
fn name_of(src: &str, n: usize) -> usize {
    src.match_indices("module M")
        .nth(n)
        .map(|(at, _)| at + "module ".len())
        .expect("tanım")
}

#[track_caller]
fn assert_duplicates(src: &str, at: &[usize]) {
    let found = errors(src);
    let codes: Vec<&str> = found.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, vec!["E1003"; at.len()], "{src}");
    for (d, &n) in found.iter().zip(at) {
        let span = d.primary_span().expect("konum").span;
        assert_eq!(span.start as usize, name_of(src, n), "{src}");
        assert_eq!(d.message, "'M' is already defined in this scope");
    }
}

#[test]
fn the_second_definition_is_e1003_whichever_is_generic() {
    for (first, second) in [(GENERIC, GENERIC), (GENERIC, PLAIN), (PLAIN, GENERIC)] {
        for inst in ["M<8>", "M"] {
            assert_duplicates(&format!("{first}{second}{}", top(inst)), &[1]);
            // Örnek tanımlardan önce de yazılabilir.
            assert_duplicates(&format!("{}{first}{second}", top(inst)), &[1]);
        }
    }
}

/// `extern module` da bir modül tanımıdır.
#[test]
fn an_extern_module_and_a_generic_module_are_duplicates() {
    let ext = "@source(\"m.sv\")\nextern module M { in x : u8 out y : u8 }\n";
    for (first, second) in [(ext, GENERIC), (GENERIC, ext)] {
        assert_duplicates(&format!("{first}{second}{}", top("M<8>")), &[1]);
    }
}

/// `extern`'in kendi parametreleri de sayılır: generic `extern` ile generic
/// olmayan modül, sırası ne olursa olsun, yalnız E1003 alır ("M generic
/// değil" diyen bir E2003 olmadan).
#[test]
fn a_generic_extern_and_a_plain_module_are_duplicates() {
    let ext = "@source(\"m.sv\")\nextern module M<const A : u32> { in x : u8 out y : u8 }\n";
    for (first, second) in [(ext, PLAIN), (PLAIN, ext)] {
        assert_duplicates(&format!("{first}{second}{}", top("M<8>")), &[1]);
    }
}

/// Düzenin öteki üyeleri: generic olmayan çift bugünkü tanısını korur.
#[test]
fn two_modules_without_parameters_are_unchanged() {
    assert_duplicates(&format!("{PLAIN}{PLAIN}{}", top("M")), &[1]);
}

#[test]
fn every_later_definition_gets_its_own_e1003() {
    assert_duplicates(
        &format!("{GENERIC}{GENERIC}{GENERIC}{}", top("M<8>")),
        &[1, 2],
    );
    assert_duplicates(&format!("{PLAIN}{PLAIN}{GENERIC}{}", top("M<8>")), &[1, 2]);
    assert_duplicates(&format!("{GENERIC}{PLAIN}{PLAIN}{}", top("M<8>")), &[1, 2]);
}

/// Yinelenen ad açılmaz: `M_8` kurulmaz, iki tanım da öğe listesinde kalır.
/// Öteki generic modüller açılmaya devam eder.
#[test]
fn the_duplicated_name_is_not_expanded() {
    let src = format!(
        "{GENERIC}{GENERIC}module N<const A : u32> {{ in x : u8 out y : u8 y = x ^ A }}\n\
         module Top {{ in x : u8 out a : u8 out b : u8\n\
         let p = M<8> {{ x: x }} let q = N<3> {{ x: x }} a = p.y b = q.y }}\n"
    );
    let parsed = parse(FileId(0), &src);
    let names: Vec<&str> = parsed
        .ast
        .items
        .iter()
        .filter_map(|&i| match &parsed.ast.items_arena[i].kind {
            volt_ast::ItemKind::Module(m) => Some(m.name.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(names, ["M", "M", "N_3", "Top"]);
}

/// Tek tanımlı generic modül, iki farklı argümanla bile, tanısızdır.
#[test]
fn a_single_generic_module_is_expanded_as_before() {
    let src = format!(
        "{GENERIC}module Top {{ in x : u8 out a : u8 out b : u8\n\
         let p = M<8> {{ x: x }} let q = M<9> {{ x: x }} a = p.y b = q.y }}\n"
    );
    assert!(errors(&src).is_empty(), "{:?}", errors(&src));
}

/// #720: kök kapsamda modüller, fonksiyonlar, sabitler, tipler ve alanlar
/// tek ad alanındadır (name-resolution.md §2-§3, §6: aynı kapsamda ikinci
/// tanım E1003). Generic modülle aynı adı taşıyan başka bir kök öğe de
/// çifttir: generic olmayan modüldeki gibi ikinci tanım E1003 alır. Önce
/// şablon açılıp öğe listesinden düşüyor, `M<8>` örneklenince ikinci tanım
/// çözümleyiciye hiç ulaşmıyordu.
#[test]
fn a_generic_module_and_another_root_item_with_its_name_are_duplicates() {
    let others = [
        ("fn", "fn M(x : u8) -> u8 { x ^ 1 }\n"),
        ("const", "const M : u8 = 3\n"),
        ("struct", "struct M { a : u8 }\n"),
        ("enum", "enum M { A, B }\n"),
        ("type", "type M = u8\n"),
        (
            "domain",
            "domain M { clock = posedge, reset = sync active_high }\n",
        ),
    ];
    for (what, other) in others {
        for (first, second) in [(other, GENERIC), (GENERIC, other)] {
            let src = format!("{first}{second}{}", top("M<8>"));
            let found = errors(&src);
            let e1003: Vec<&Diagnostic> = found
                .iter()
                .filter(|d| d.code.as_str() == "E1003")
                .collect();
            assert_eq!(e1003.len(), 1, "{what}: {src}\n{found:?}");
            // Tanı ikinci tanımdadır: onun adının konumu.
            let second_name = first.len() + second.find(" M").expect("ad") + 1;
            let span = e1003[0].primary_span().expect("konum").span;
            assert_eq!(span.start as usize, second_name, "{what}: {src}");
            assert_eq!(e1003[0].message, "'M' is already defined in this scope");
        }
    }
}
