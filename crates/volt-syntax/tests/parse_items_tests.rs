//! `parse_items` (#691): birim yükleyicisinin keşif geçişi bir dosyanın
//! `package` ve `use` bildirimlerini desugar zinciri olmadan okur. Okunan
//! bildirimler `parse`'ınkilerle aynıdır; açılım yalnız birim ayrıştırmasında
//! yapılır.

use volt_ast::{ItemKind, SourceFile, StmtKind};
use volt_span::FileId;
use volt_syntax::{parse, parse_items};

/// `use` bildirimi öğelerden önce de sonra da gelebilir; modül bir modül
/// düzeyi `for` taşır (birim sonu desugar zinciri onu açar).
const SRC: &str = "package soc::top;
use a::b::X;
use a::{c::P, Q};
module M {
    out y : [bool; 2]
    for k in 0..2 {
        y[k] = true
    }
}
use d::Y as Z;
use e::*;
";

fn module_level_fors(ast: &SourceFile) -> usize {
    ast.items
        .iter()
        .filter_map(|&i| match &ast.items_arena[i].kind {
            ItemKind::Module(m) => Some(m),
            _ => None,
        })
        .flat_map(|m| m.body.iter())
        .filter(|&&s| matches!(ast.stmts[s].kind, StmtKind::For(_)))
        .count()
}

#[test]
fn parse_items_reads_the_same_packages_and_uses_as_parse() {
    let full = parse(FileId(0), SRC);
    let items = parse_items(FileId(0), SRC);
    assert_eq!(items.ast.uses.len(), 4);
    assert_eq!(items.ast.packages.len(), 1);
    assert_eq!(
        format!("{:?}", items.ast.uses),
        format!("{:?}", full.ast.uses)
    );
    assert_eq!(
        format!("{:?}", items.ast.packages),
        format!("{:?}", full.ast.packages)
    );
}

#[test]
fn parse_items_does_not_run_the_unit_end_desugar_chain() {
    let full = parse(FileId(0), SRC);
    let items = parse_items(FileId(0), SRC);
    assert_eq!(module_level_fors(&full.ast), 0, "parse `for`u açar");
    assert_eq!(module_level_fors(&items.ast), 1, "parse_items açmaz");
}
