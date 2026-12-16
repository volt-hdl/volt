//! Takma adla içe aktarılan öğenin adı, birim sonu adımlarından önce
//! gerçek öğeye bağlanır (#161, ADR-0181).
//!
//! `use a::X as J` yerel adı değiştirir, öğe aynıdır (name-resolution.md
//! §3.3). Burada yalnız kök öğe adlandırabilen konumlar bağlanır: tip
//! yolu, örnek hedefi, struct literalinin ve nitelikli yolun başı, test
//! bloğunun adları. Tek parçalı değer yolu (const, fn çağrısı) ve `@Alan`
//! bir yereli ya da saat portunu da adlandırabilir; onları çözücünün
//! sonucu bağlar (`volt_hir::import_alias`). İki adım da birimin tek
//! takma ad tablosunu okur (`SourceFile::import_aliases`).
//!
//! Aynı adı taşıyan bir yerel bildirim bu konumlarda da gölgeler (§6):
//! çözücü adı yazıldığı hâliyle arar, tanısı değişmez.

use std::collections::HashSet;

use volt_ast::visibility::AliasTable;
use volt_ast::{
    ExprKind, GenericArg, GenericParam, GenericParamKind, Idx, ItemKind, Name, Path, PatternKind,
    SourceFile, StmtKind, TestExpr, TestExprKind, TestStmt, TypeRef, TypeRefKind,
};
use volt_span::Span;

struct Binder {
    table: AliasTable,
    /// Generic öğeler: aralık ve parametre adları.
    generics: Vec<(Span, Vec<String>)>,
}

impl Binder {
    /// Öğenin kendi generic parametresi takma adı gölgeler.
    fn bind(&mut self, name: &mut Name) {
        let shadowed = self.generics.iter().any(|(item, params)| {
            item.file == name.span.file
                && item.start <= name.span.start
                && name.span.end <= item.end
                && params.contains(&name.text)
        });
        if !shadowed {
            self.table.bind(name);
        }
    }

    fn head(&mut self, path: &mut Path) {
        if let Some(first) = path.segments.first_mut() {
            self.bind(first);
        }
    }

    fn test_stmts(&mut self, stmts: &mut [TestStmt], locals: &HashSet<String>) {
        for s in stmts {
            match s {
                TestStmt::LetDut { module, .. } => self.bind(module),
                TestStmt::SetPort { value, .. } | TestStmt::LetVar { value, .. } => {
                    self.test_expr(value, locals);
                }
                TestStmt::Call { args, .. } => self.test_exprs(args, locals),
                TestStmt::For {
                    start, end, body, ..
                } => {
                    self.test_expr(start, locals);
                    self.test_expr(end, locals);
                    self.test_stmts(body, locals);
                }
            }
        }
    }

    fn test_exprs(&mut self, exprs: &mut [TestExpr], locals: &HashSet<String>) {
        for e in exprs {
            self.test_expr(e, locals);
        }
    }

    fn test_expr(&mut self, e: &mut TestExpr, locals: &HashSet<String>) {
        match &mut e.kind {
            TestExprKind::Variant { enum_name, .. } => self.bind(enum_name),
            TestExprKind::StructLit { name, fields } => {
                self.bind(name);
                for (_, v) in fields {
                    self.test_expr(v, locals);
                }
            }
            // Test dili değişkeni metniyle arar: takma adı taşıyan test
            // yereli onu gölgeler; gerçek adı taşıyan yerel bağlanan adı
            // yakalardı, o durumda ad bağlanmaz (E8506).
            TestExprKind::Var(name) => {
                let real = self.table.real(name.span.file, &name.text);
                if !locals.contains(&name.text) && !real.is_some_and(|r| locals.contains(r)) {
                    self.bind(name);
                }
            }
            TestExprKind::Unary { operand, .. } => self.test_expr(operand, locals),
            TestExprKind::Binary { lhs, rhs, .. } => {
                self.test_expr(lhs, locals);
                self.test_expr(rhs, locals);
            }
            TestExprKind::Index { index, .. } => self.test_expr(index, locals),
            TestExprKind::Array(items) | TestExprKind::Call { args: items, .. } => {
                self.test_exprs(items, locals);
            }
            TestExprKind::Int(_)
            | TestExprKind::Bool(_)
            | TestExprKind::PortRead { .. }
            | TestExprKind::Str(_)
            | TestExprKind::MemberPath { .. } => {}
        }
    }
}

/// Test gövdesinin bildirdiği bütün adlar.
fn test_locals(stmts: &[TestStmt], out: &mut HashSet<String>) {
    for s in stmts {
        match s {
            TestStmt::LetDut { name, .. } | TestStmt::LetVar { name, .. } => {
                out.insert(name.text.clone());
            }
            TestStmt::For { var, body, .. } => {
                out.insert(var.text.clone());
                test_locals(body, out);
            }
            TestStmt::SetPort { .. } | TestStmt::Call { .. } => {}
        }
    }
}

fn generics_of(kind: &ItemKind) -> &[GenericParam] {
    match kind {
        ItemKind::Module(m) => &m.generics,
        ItemKind::Fn(f) => &f.generics,
        ItemKind::Struct(s) => &s.generics,
        ItemKind::Enum(e) => &e.generics,
        ItemKind::TypeAlias(t) => &t.generics,
        ItemKind::Extern(x) => &x.generics,
        ItemKind::Const(_) | ItemKind::Domain(_) | ItemKind::Test(_) | ItemKind::Error => &[],
    }
}

fn generic_items(ast: &SourceFile) -> Vec<(Span, Vec<String>)> {
    ast.items
        .iter()
        .map(|&i| &ast.items_arena[i])
        .filter(|item| !generics_of(&item.kind).is_empty())
        .map(|item| {
            let params = generics_of(&item.kind).iter().map(|g| match &g.kind {
                GenericParamKind::Type { name, .. } | GenericParamKind::Const { name, .. } => {
                    name.text.clone()
                }
            });
            (item.span, params.collect())
        })
        .collect()
}

/// Generic argüman konumundaki çıplak adlar: tip olarak ayrışır ama bir
/// const'u da adlandırabilir (`M<NEG>`); burada bağlanmazlar.
fn bare_args(ast: &SourceFile) -> HashSet<Idx<TypeRef>> {
    let in_types = ast.types.iter().filter_map(|t| match &t.kind {
        TypeRefKind::Path { args, .. } => Some(args),
        _ => None,
    });
    let in_stmts = ast.stmts.iter().filter_map(|s| match &s.kind {
        StmtKind::Instance(i) => Some(&i.generic_args),
        _ => None,
    });
    in_types
        .chain(in_stmts)
        .chain(ast.generate.block_generic_args.values())
        .flatten()
        .filter_map(|a| match a {
            GenericArg::Type(t) => Some(*t),
            GenericArg::Const(_) => None,
        })
        .collect()
}

/// Yalnız kök öğe adlandırabilen konumlardaki takma adları bağlar.
pub(super) fn bind_item_names(ast: &mut SourceFile) {
    if ast.import_aliases.is_empty() {
        return;
    }
    let mut b = Binder {
        generics: generic_items(ast),
        table: std::mem::take(&mut ast.import_aliases),
    };
    let skip = bare_args(ast);
    let types: Vec<_> = ast.types.iter_idx().map(|(i, _)| i).collect();
    for i in types {
        if let (false, TypeRefKind::Path { path, .. }) = (skip.contains(&i), &mut ast.types[i].kind)
        {
            b.head(path);
        }
    }
    let stmts: Vec<_> = ast.stmts.iter_idx().map(|(i, _)| i).collect();
    for i in stmts {
        if let StmtKind::Instance(inst) = &mut ast.stmts[i].kind {
            b.head(&mut inst.module_path);
        }
    }
    let exprs: Vec<_> = ast.exprs.iter_idx().map(|(i, _)| i).collect();
    for i in exprs {
        match &mut ast.exprs[i].kind {
            ExprKind::Path(path) if path.segments.len() > 1 => b.head(path),
            ExprKind::StructLit { path, .. } => b.head(path),
            _ => {}
        }
    }
    let patterns: Vec<_> = ast.patterns.iter_idx().map(|(i, _)| i).collect();
    for i in patterns {
        if let PatternKind::Path { path, .. } = &mut ast.patterns[i].kind {
            b.head(path);
        }
    }
    for &i in &ast.items {
        if let ItemKind::Test(t) = &mut ast.items_arena[i].kind {
            let mut locals = HashSet::new();
            test_locals(&t.stmts, &mut locals);
            b.test_stmts(&mut t.stmts, &locals);
        }
    }
    ast.import_aliases = b.table;
}
