//! Açılımın tip karşılaştırması: bir argüman parametrenin tipindeyse
//! yerine doğrudan yazılabilir; değilse örtük genişleme ya tel ya boyut
//! dönüşümüyle korunur (ADR-0081 Karar 12, ADR-0041).
//!
//! Emitter tip denetleyicisini görmez; karşılaştırma bildirimlerin
//! `TypeRef`'leri üzerinden yapılır. Bilinmeyen (tipsiz `let`, blok
//! yereli, döngü değişkeni) her zaman "farklı" sayılır — güvenli yön.

use std::collections::{HashMap, HashSet};

use volt_ast::{
    Expr, ExprKind, Idx, ItemKind, ModuleDecl, SourceFile, StmtKind, TypeRef, TypeRefKind,
};

/// Kanonik tip: yazım biçiminden bağımsız (`u9` = `uint<9>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Canon {
    Bool,
    UInt(i128),
    SInt(i128),
    Bits(i128),
    Trit,
    Named(String),
    Array(Box<Canon>, i128),
}

impl Canon {
    /// Genişliği bağlama duyarlı tam sayı ailesi (boyut dönüşümü anlamlı).
    pub(super) fn is_int_like(&self) -> bool {
        matches!(self, Canon::UInt(_) | Canon::SInt(_) | Canon::Bits(_))
    }
}

pub(super) fn canon(ast: &SourceFile, ty: Idx<TypeRef>) -> Option<Canon> {
    canon_depth(ast, ty, 0)
}

fn canon_depth(ast: &SourceFile, ty: Idx<TypeRef>, depth: u32) -> Option<Canon> {
    if depth > volt_ast::MAX_DEPTH {
        return None;
    }
    let ty = crate::alias::resolve(ast, ty);
    let width = |e: Idx<Expr>| crate::structs::const_int(ast, e);
    Some(match &ast.types[ty].kind {
        TypeRefKind::Bool => Canon::Bool,
        TypeRefKind::UInt(w) => Canon::UInt(i128::from(*w)),
        TypeRefKind::SInt(w) => Canon::SInt(i128::from(*w)),
        TypeRefKind::UIntN(e) => Canon::UInt(width(*e)?),
        TypeRefKind::SIntN(e) => Canon::SInt(width(*e)?),
        TypeRefKind::Bits(e) => Canon::Bits(width(*e)?),
        TypeRefKind::Trit => Canon::Trit,
        TypeRefKind::Array { elem, len } => {
            Canon::Array(Box::new(canon_depth(ast, *elem, depth + 1)?), width(*len)?)
        }
        TypeRefKind::Path { path, .. } if path.segments.len() == 1 => {
            let name = &path.segments[0].text;
            match widened(name) {
                Some(c) => c,
                None => Canon::Named(name.clone()),
            }
        }
        TypeRefKind::Clock
        | TypeRefKind::Reset(_)
        | TypeRefKind::Tuple(_)
        | TypeRefKind::Path { .. }
        | TypeRefKind::Error => return None,
    })
}

/// `u9` / `i33` biçimli genişletilmiş tam sayı adları.
fn widened(name: &str) -> Option<Canon> {
    let (head, digits) = name.split_at(1);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let w: i128 = digits.parse().ok()?;
    match head {
        "u" => Some(Canon::UInt(w)),
        "i" => Some(Canon::SInt(w)),
        _ => None,
    }
}

/// Çağıran modülün adı → bildirilen tip tablosu (port, reg, wire, tipli
/// `let`, örnek adı → modül adı) ve birimin const'ları. Modülün her adı
/// aynı adlı const'u gölgeler (name-resolution.md §6): tipi yazılmamış
/// `let`/`reg` ve örnek const'un girdisini siler, tipleri bilinmez (#722).
#[derive(Default)]
pub(super) struct DeclTypes {
    pub(super) types: HashMap<String, Idx<TypeRef>>,
    /// Örnek adı → örneklenen modül adı (`u.q` alan yolu için).
    pub(super) instances: HashMap<String, String>,
}

impl DeclTypes {
    pub(super) fn of_module(ast: &SourceFile, m: &ModuleDecl) -> Self {
        let mut d = DeclTypes::default();
        for &item in &ast.items {
            if let ItemKind::Const(c) = &ast.items_arena[item].kind {
                d.types.insert(c.name.text.clone(), c.ty);
            }
        }
        for p in &m.ports {
            d.types.insert(p.name.text.clone(), p.ty);
        }
        for &s in &m.body {
            match &ast.stmts[s].kind {
                StmtKind::Reg(r) => d.declare(&r.name.text, r.ty),
                StmtKind::Wire(w) => d.declare(&w.name.text, Some(w.ty)),
                StmtKind::Let(l) => d.declare(&l.name.text, l.ty),
                StmtKind::Instance(i) => {
                    d.declare(&i.name.text, None);
                    if let [module] = i.module_path.segments.as_slice() {
                        d.instances.insert(i.name.text.clone(), module.text.clone());
                    }
                }
                StmtKind::On(_)
                | StmtKind::Comb(_)
                | StmtKind::Assign(_)
                | StmtKind::For(_)
                | StmtKind::Expr(_)
                | StmtKind::Error => {}
            }
        }
        d
    }

    /// Modülün bir adı: `ty` yazılmış tipidir.
    fn declare(&mut self, name: &str, ty: Option<Idx<TypeRef>>) {
        match ty {
            Some(t) => self.types.insert(name.to_string(), t),
            None => self.types.remove(name),
        };
    }

    /// Yalın ad, struct alan yolu, dizi elemanı ya da kullanıcı modülü
    /// çıkışı olan ifadenin bildirilen tipi. Blok yerelleri (`locals`) bilinmez;
    /// açılmış bir gövdeden gelen kök yol (`root_paths`) aynı adlı sinyalin
    /// tipini almaz.
    pub(super) fn type_of(
        &self,
        ast: &SourceFile,
        e: Idx<Expr>,
        locals: &[String],
        root_paths: &HashSet<Idx<Expr>>,
    ) -> Option<Idx<TypeRef>> {
        match &ast.exprs[e].kind {
            ExprKind::Path(p) if p.segments.len() == 1 => {
                let Some(name) = ast.local_name_in(root_paths, e) else {
                    return const_type(ast, &p.segments[0].text);
                };
                if locals.iter().any(|l| l == name) {
                    return None;
                }
                self.types.get(name).copied()
            }
            ExprKind::Field { base, field } => {
                // Örnekle aynı adlı blok yereli struct'tır (W1002); tipi
                // bilinmez.
                let outer = ast
                    .local_name_in(root_paths, *base)
                    .filter(|n| !locals.iter().any(|l| l == n));
                if let Some(module) = outer.and_then(|n| self.instances.get(n)) {
                    return module_port(ast, module, &field.text);
                }
                let base_ty = self.type_of(ast, *base, locals, root_paths)?;
                struct_field(ast, base_ty, &field.text)
            }
            // Dizi elemanı (`arr[i]`): eleman tipi.
            ExprKind::Index { base, .. } => {
                let base_ty =
                    crate::alias::resolve(ast, self.type_of(ast, *base, locals, root_paths)?);
                if let TypeRefKind::Array { elem, .. } = &ast.types[base_ty].kind {
                    Some(*elem)
                } else {
                    None
                }
            }
            ExprKind::IntLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Path(_)
            | ExprKind::Binary { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Range { .. }
            | ExprKind::PartSelect { .. }
            | ExprKind::Call { .. }
            | ExprKind::Cast { .. }
            | ExprKind::If { .. }
            | ExprKind::Match { .. }
            | ExprKind::StructLit { .. }
            | ExprKind::ArrayLit(_)
            | ExprKind::TupleLit(_)
            | ExprKind::Concat(_)
            | ExprKind::Todo { .. }
            | ExprKind::Error => None,
        }
    }
}

/// Üst düzey const'un bildirilen tipi.
fn const_type(ast: &SourceFile, name: &str) -> Option<Idx<TypeRef>> {
    ast.items.iter().find_map(|&item| {
        let ItemKind::Const(c) = &ast.items_arena[item].kind else {
            return None;
        };
        (c.name.text == name).then_some(c.ty)
    })
}

fn module_port(ast: &SourceFile, module: &str, port: &str) -> Option<Idx<TypeRef>> {
    ast.items.iter().find_map(|&item| {
        let ItemKind::Module(m) = &ast.items_arena[item].kind else {
            return None;
        };
        if m.name.text != module {
            return None;
        }
        m.ports.iter().find(|p| p.name.text == port).map(|p| p.ty)
    })
}

fn struct_field(ast: &SourceFile, ty: Idx<TypeRef>, field: &str) -> Option<Idx<TypeRef>> {
    let ty = crate::alias::resolve(ast, ty);
    let TypeRefKind::Path { path, .. } = &ast.types[ty].kind else {
        return None;
    };
    let name = &path.segments.last()?.text;
    ast.items.iter().find_map(|&item| {
        let ItemKind::Struct(s) = &ast.items_arena[item].kind else {
            return None;
        };
        if s.is_port || &s.name.text != name {
            return None;
        }
        s.fields.iter().find(|f| f.name.text == field).map(|f| f.ty)
    })
}

/// Struct tipinin yaprak ad sonekleri (`a`, `i_x`) — struct indirgemesinin
/// `<ad>_<yol>` sinyal adları (ADR-0077). Struct değilse boş.
pub(super) fn struct_leaves(ast: &SourceFile, ty: Idx<TypeRef>) -> Vec<String> {
    let ty = crate::alias::resolve(ast, ty);
    let TypeRefKind::Path { path, .. } = &ast.types[ty].kind else {
        return Vec::new();
    };
    let Some(name) = path.segments.last().map(|s| s.text.as_str()) else {
        return Vec::new();
    };
    let decl = ast.items.iter().find_map(|&i| {
        let ItemKind::Struct(s) = &ast.items_arena[i].kind else {
            return None;
        };
        (!s.is_port && s.name.text == name).then_some(s)
    });
    let Some(decl) = decl else {
        return Vec::new();
    };
    match volt_ast::struct_layout::layout(ast, decl, &mut |e| crate::structs::const_int(ast, e)) {
        Ok(layout) => layout.leaves.iter().map(|l| l.path.join("_")).collect(),
        Err(_) => Vec::new(),
    }
}
