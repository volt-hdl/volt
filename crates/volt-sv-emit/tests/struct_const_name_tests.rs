//! `StructTypes::struct_of_expr`: bir yolun struct tipi, yolun bağlandığı
//! bildirimden gelir (#724).
//!
//! Kural: yerel bir ad dış kapsamdaki aynı adlı tanımı gölgeler
//! (name-resolution.md §6). Modülün portu, `reg`'i, `wire`'ı, `let`'i ya da
//! örneği aynı adlı üst düzey `const`'u gölgeler; yolun tipi yerelinkidir.
//! Yerel struct değilse yol da struct değildir; sabitin struct'ı yalnız
//! hiçbir yerelin adlandırmadığı yolda okunur (ADR-0181 Karar 6 ve 8:
//! yazılan ad kendi bildirimine bağlanır). Beklenen değerler bu kuraldan
//! elle yazıldı.

use std::collections::HashSet;

use volt_ast::struct_signals::StructTypes;
use volt_ast::{ExprKind, Idx, ItemKind, ModuleDecl, SourceFile};
use volt_span::FileId;

const HEAD: &str = "struct P { a : u8, b : u8 }\n\
                    struct Q { a : u4, b : u4 }\n\
                    const X : P = P { a: 1, b: 2 }\n";

fn parse(body: &str) -> SourceFile {
    let src = format!("{HEAD}{body}");
    let parsed = volt_syntax::parser::parse(FileId(0), &src);
    assert!(
        parsed.diagnostics.is_empty(),
        "kaynak hatasız ayrışmalı: {:?}\n{src}",
        parsed.error_codes()
    );
    parsed.ast
}

fn module<'a>(ast: &'a SourceFile, name: &str) -> &'a ModuleDecl {
    ast.items
        .iter()
        .find_map(|&i| match &ast.items_arena[i].kind {
            ItemKind::Module(m) if m.name.text == name => Some(m),
            _ => None,
        })
        .expect("modül bulunmalı")
}

/// Modül `M`'de yazılmış her tek parçalı `X` yolunun struct tipi.
fn struct_of_x(body: &str) -> Vec<Option<String>> {
    let ast = parse(body);
    let types = StructTypes::new(&ast);
    let m = module(&ast, "M");
    let mut env = types.module_signals(&ast, m, HashSet::new());
    types.add_block_signals(&ast, m, &mut env);
    let paths: Vec<Idx<volt_ast::Expr>> = ast
        .exprs
        .iter_idx()
        .filter(|(_, e)| matches!(&e.kind, ExprKind::Path(p) if p.segments.len() == 1 && p.segments[0].text == "X"))
        .map(|(i, _)| i)
        .collect();
    assert!(!paths.is_empty(), "kaynakta bir `X` yolu olmalı:\n{body}");
    paths
        .into_iter()
        .map(|e| types.struct_of_expr(&ast, &env, e))
        .collect()
}

/// Struct olmayan her modül yereli, aynı adlı struct sabitini gölgeler:
/// `X` struct değildir (#724: `X as u16` sabitin değerini, 258'i,
/// veriyordu).
#[test]
fn a_local_that_is_not_a_struct_hides_the_struct_constant() {
    let cases = [
        (
            "port",
            "module M {\n in X : u16\n out y : u16\n y = X as u16\n}\n",
        ),
        (
            "wire",
            "module M {\n in b : u16\n out y : u16\n wire X : u16\n X = b\n y = X as u16\n}\n",
        ),
        (
            "reg",
            "module M {\n in clk : clock\n in b : u16\n out y : u16\n reg X : u16 = 0\n on clk { X <= b }\n y = X as u16\n}\n",
        ),
        (
            "typed let",
            "module M {\n in b : u16\n out y : u16\n let X : u16 = b\n y = X as u16\n}\n",
        ),
        (
            "untyped let",
            "module M {\n in b : u16\n out y : u16\n let X = b\n y = X as u16\n}\n",
        ),
        (
            "untyped reg",
            "module M {\n in clk : clock\n in b : u16\n out y : u16\n reg X = b\n on clk { X <= b }\n y = X as u16\n}\n",
        ),
    ];
    for (what, body) in cases {
        let got = struct_of_x(body);
        assert!(got.iter().all(Option::is_none), "{what}: {got:?}");
    }
}

/// Bir yerelin değerinde okunan `X` de yereldir: `let q = X`'in `q`'su
/// struct sinyali değildir.
#[test]
fn a_let_that_reads_the_local_is_not_a_struct_signal() {
    let ast = parse("module M {\n in X : u16\n out y : u16\n let q = X\n y = q\n}\n");
    let types = StructTypes::new(&ast);
    let env = types.module_signals(&ast, module(&ast, "M"), HashSet::new());
    assert!(!env.sigs.contains_key("q"), "{:?}", env.sigs);
}

/// Yerel struct ise yolun struct'ı yerelinkidir, sabitinki değil.
#[test]
fn a_struct_local_keeps_its_own_struct() {
    let port = "module M {\n in X : Q\n out y : u8\n y = X as u8\n}\n";
    assert_eq!(struct_of_x(port), vec![Some("Q".to_string())]);
    let let_ = "module M {\n in b : u4\n out y : u8\n let X = Q { a: b, b: b }\n y = X as u8\n}\n";
    assert_eq!(struct_of_x(let_), vec![Some("Q".to_string())]);
}

/// Hiçbir yerelin adlandırmadığı yol sabittir: struct'ı sabitinkidir.
#[test]
fn a_path_that_no_local_names_is_the_struct_constant() {
    let body = "module M {\n in b : u16\n out y : u16\n y = (X as u16) ^ b\n}\n";
    assert_eq!(struct_of_x(body), vec![Some("P".to_string())]);
}

/// Başka bir modülün yereli bu modülde bir şey gölgelemez.
#[test]
fn a_local_of_another_module_does_not_hide_the_constant() {
    let body = "module N {\n in X : u16\n out z : u16\n z = X\n}\n\
                module M {\n in b : u16\n out y : u16\n y = (X as u16) ^ b\n}\n";
    let ast = parse(body);
    let types = StructTypes::new(&ast);
    let m = module(&ast, "M");
    let env = types.module_signals(&ast, m, HashSet::new());
    // M'nin gövdesindeki `X` (son yazılan `X`) sabittir.
    let last = ast
        .exprs
        .iter_idx()
        .filter(|(_, e)| matches!(&e.kind, ExprKind::Path(p) if p.segments.len() == 1 && p.segments[0].text == "X"))
        .map(|(i, _)| i)
        .last()
        .expect("`X` yolu");
    assert_eq!(
        types.struct_of_expr(&ast, &env, last),
        Some("P".to_string())
    );
}

/// Dosyaları tek birim olarak ayrıştırıp çözer; hata kodları (uyarılar
/// hariç). Paket adı dosya köküdür; son dosya giriştir.
fn unit_errors(files: &[(&str, &str)]) -> Vec<&'static str> {
    let sources: Vec<(FileId, &str)> = files
        .iter()
        .enumerate()
        .map(|(i, (_, text))| (FileId(i as u32), *text))
        .collect();
    let mut info = volt_hir::UnitInfo::default();
    for (i, (name, _)) in files.iter().enumerate() {
        info.add(FileId(i as u32), vec![name.to_string()]);
    }
    let parsed = volt_syntax::parse_unit(&sources, &info);
    let mut codes: Vec<&'static str> = parsed.error_codes();
    if !codes.is_empty() {
        return codes;
    }
    let imports = volt_hir::check_imports(&parsed.ast, &info);
    codes.extend(imports.diagnostics.iter().map(|d| d.code.as_str()));
    let result = volt_hir::analyze_unit(&parsed.ast, &imports.scopes);
    codes.extend(
        result
            .diagnostics
            .iter()
            .filter(|d| !d.code.is_warning())
            .map(|d| d.code.as_str()),
    );
    codes
}

/// `.cargo/mutants.toml`'daki A2 kaydının varsayımı (`struct_of_expr`'in
/// tek parçalı yol koruması): tip denetiminden geçen bir tasarımda çok
/// parçalı değer yolu bir enum varyantıdır (`E::V`) ve ilk parçası hiçbir
/// sabitin adı değildir. Enum ile sabit kök kapsamda tek ad alanındadır,
/// başka dosyanın private sabiti de (name-resolution.md §2, §6: E1003);
/// paket nitelikli değer yolu yoktur, ad yalnız `use` ile gelir (E1001).
/// Bu yüzden koruma kalktığında (`true`) sabit tablosu çok parçalı yolun ilk
/// parçasını hiç bulmaz. Bu test düşerse A2 kaydı yeniden incelenir.
#[test]
fn a_path_of_several_segments_never_starts_with_a_constant() {
    let same_file = "struct P { a : u8, b : u8 }\n\
                     const X : P = P { a: 1, b: 2 }\n\
                     enum X : bits<1> { A, B }\n\
                     module Top { out y : X y = X::A }\n";
    assert!(
        unit_errors(&[("main", same_file)]).contains(&"E1003"),
        "aynı dosya"
    );
    let lib = "struct P { a : u8, b : u8 }\n\
               const X : P = P { a: 1, b: 2 }\n\
               pub module Pass { in a : u8 out b : u8 b = a }\n";
    let main = "use lib::Pass;\n\
                enum X : bits<1> { A, B }\n\
                module Top { out y : X y = X::A }\n";
    assert!(
        unit_errors(&[("lib", lib), ("main", main)]).contains(&"E1003"),
        "başka dosyanın private sabiti"
    );
    let lib = "pub const K : u16 = 300\n";
    let main = "use lib::K;\nmodule Top { out y : u16 y = lib::K }\n";
    assert!(
        unit_errors(&[("lib", lib), ("main", main)]).contains(&"E1001"),
        "paket nitelikli değer yolu"
    );
}
