//! Toplu sabitlerin (struct ve dizi `const`) skaler yaprakları (#600).
//!
//! Skaler bir `const` kullanım yerinde değeriyle yazılır (`fold_const_path`:
//! ortak değerlendiricinin kesin değeri, bildirilen tipin genişliğinde;
//! const-eval.md §4, ADR-0167 Karar 1). Struct sabitinin alanı ve dizi
//! sabitinin elemanı ise kullanım yerine ifadesiyle kopyalanıyordu (struct
//! indirgemesi, dizi reset'i) ve bağlamın genişliğinde hesaplanıyordu:
//! `const Q : P = P { a: (A + 1) / 2 }` (A = 255) u8 çıkışta 0, u16 çıkışta
//! 128 oluyordu. Bu modül her sabitin değer ağacında skaler konumdaki
//! ifadeyi bildirilen tipiyle işaretler; üretici işaretli düğümü skaler
//! sabitin yoluyla (`write_const_value`) katlar, katlayamazsa ifadeyi
//! yazmaz (E0003, #422'nin `unfoldable` kalıbı). İkinci bir değerlendirici
//! yoktur (ADR-0137). Enum tipli yaprak işaretlenmez: skaler enum sabiti
//! gibi varyant adıyla yazılır (ADR-0074).

use std::collections::HashMap;

use volt_ast::{ArrayLitKind, Expr, ExprKind, Idx, ItemKind, SourceFile, TypeRef, TypeRefKind};

use crate::expr::value_arms;

/// Toplu sabitin skaler yaprağı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConstLeaf {
    /// Yaprağın bildirilen tipi (struct alanının ya da dizi elemanının).
    pub(crate) ty: Idx<TypeRef>,
    /// Okura dönük ad, Volt yazımıyla: `Q.a`, `T[0]`, `N.p.a`.
    pub(crate) name: String,
    /// Sabitin bildirimindeki ifade: değer kök kapsamda, buradan
    /// hesaplanır. Struct indirgemesi ifadeyi kullanım yerine kopyalar;
    /// kopyanın kendisi bir adsa modülün aynı adlı sinyaline bağlanırdı.
    pub(crate) origin: Idx<Expr>,
}

/// Düğüm → yaprak.
pub(crate) type ConstLeaves = HashMap<Idx<Expr>, ConstLeaf>;

/// Birimdeki her sabitin skaler yaprakları. Skaler bir sabitin değeri
/// kendisi bir yapraktır; `fold_const_path` onu zaten aynı yoldan yazar.
pub(crate) fn collect(ast: &SourceFile) -> ConstLeaves {
    let mut out = ConstLeaves::new();
    for &item in &ast.items {
        if let ItemKind::Const(c) = &ast.items_arena[item].kind {
            walk(ast, c.value, c.ty, c.name.text.clone(), &mut out);
        }
    }
    out
}

/// Düz struct tipinin alanları.
fn struct_fields(ast: &SourceFile, t: Idx<TypeRef>) -> Option<&[volt_ast::StructField]> {
    let TypeRefKind::Path { path, .. } = &ast.types[t].kind else {
        return None;
    };
    let ItemKind::Struct(s) = crate::alias::item_named(ast, &path.segments.last()?.text)? else {
        return None;
    };
    Some(&s.fields)
}

fn walk(ast: &SourceFile, e: Idx<Expr>, ty: Idx<TypeRef>, name: String, out: &mut ConstLeaves) {
    let kind = &ast.exprs[e].kind;
    let t = crate::alias::resolve(ast, ty);
    let aggregate =
        matches!(ast.types[t].kind, TypeRefKind::Array { .. }) || struct_fields(ast, t).is_some();
    // Toplu değerli `if` ve match: kollar aynı tiptedir (struct
    // indirgemesi onları yaprak başına izdüşürür). Skaler değerli olanı
    // bütünüyle bir yapraktır.
    if aggregate {
        if let Some(arms) = value_arms(kind) {
            for arm in arms {
                walk(ast, arm, ty, name.clone(), out);
            }
            return;
        }
    }
    match &ast.types[t].kind {
        // Başka bir sabitin adı ise o sabitin yaprakları kendi bildiriminde.
        TypeRefKind::Array { elem, .. } => {
            if let ExprKind::ArrayLit(ArrayLitKind::List(items)) = kind {
                for (i, &item) in items.iter().enumerate() {
                    walk(ast, item, *elem, format!("{name}[{i}]"), out);
                }
            }
            // Her eleman aynı ifade: ad ilk elemanınki.
            if let ExprKind::ArrayLit(ArrayLitKind::Repeat { value, .. }) = kind {
                walk(ast, *value, *elem, format!("{name}[0]"), out);
            }
        }
        TypeRefKind::Path { .. } => {
            // Enum tipli yaprak varyant adıyla yazılır (ADR-0074), skaler
            // enum sabiti gibi.
            let (Some(fields), ExprKind::StructLit { fields: inits, .. }) =
                (struct_fields(ast, t), kind)
            else {
                return;
            };
            for init in inits {
                if let Some(f) = fields.iter().find(|f| f.name.text == init.name.text) {
                    let leaf = format!("{name}.{}", f.name.text);
                    walk(ast, init.value, f.ty, leaf, out);
                }
            }
        }
        TypeRefKind::Bool
        | TypeRefKind::UInt(_)
        | TypeRefKind::SInt(_)
        | TypeRefKind::Bits(_)
        | TypeRefKind::UIntN(_)
        | TypeRefKind::SIntN(_)
        | TypeRefKind::Trit => {
            out.insert(
                e,
                ConstLeaf {
                    ty,
                    name,
                    origin: e,
                },
            );
        }
        TypeRefKind::Clock | TypeRefKind::Reset(_) | TypeRefKind::Tuple(_) | TypeRefKind::Error => {
        }
    }
}
