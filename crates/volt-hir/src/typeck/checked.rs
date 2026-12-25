//! Tip denetiminin cevabı, AST'yi okuyan arka uçlar için (#413, ADR-0137
//! §2, ADR-0141): `volt_ast::checked::CheckedTypes`'ı dolduran tek yer.
//!
//! Genişlik `TypeArena::bit_width`'ten, işaret `TypeArena::is_signed`'dan
//! gelir; burada başka bir kural yoktur. Tipi `Ty::Trit` olan ifade ayrıca
//! işaretlenir (genişlik ve işaret onu i2'den ayırmaz; #468). Struct tipli ifade alanlarıyla
//! birlikte yazılır, böylece üretici struct indirgemesinin (ADR-0077)
//! yeni yaprak düğümlerinin tipini kök ifadenin tipinden okuyabilir.

use std::collections::HashMap;
use std::sync::Arc;

use volt_ast::checked::{CheckedConst, CheckedTypes, CheckedValue, StructKey};
use volt_ast::SourceFile;

use super::TypeckResult;
use crate::consteval::ConstValue;
use crate::ty::{StructId, Ty, TypeArena, TypeId};

impl TypeckResult {
    /// Kök AST'nin tip denetiminden geçen her ifadesinin değeri.
    pub fn checked_types(&self, ast: &SourceFile) -> CheckedTypes {
        let mut out = CheckedTypes::default();
        let mut memo: HashMap<TypeId, CheckedValue> = HashMap::new();
        for (&expr, &ty) in &self.expr_types {
            let span = ast.exprs[expr].span;
            let value = checked_value(&self.types, ty, &mut out, &mut memo);
            out.insert_expr(expr, span, value);
            if matches!(self.types.ty(ty), Ty::Trit) {
                out.insert_trit(expr, span);
            }
        }
        // Sabit değerler (RTL IR Aşama 1, ADR-0171): sabit
        // değerlendiricinin sonucu olduğu gibi; tablo hesap yapmaz.
        for (&expr, value) in &self.consts {
            if let Some(value) = checked_const(value) {
                out.insert_const(expr, ast.exprs[expr].span, value);
            }
        }
        // Blok içi `for`'un yineleme başına değerleri (#644, ADR-0182):
        // tablo paylaşılır, kopyalanmaz (#736).
        out.set_loop_consts(Arc::clone(&self.loop_consts));
        for (&name, codes) in &self.enum_codes {
            out.insert_enum_codes(name, codes.clone());
        }
        for (&name, &width) in &self.enum_decl_widths {
            out.insert_enum_width(name, width);
        }
        out
    }
}

/// Sabit değerin tablodaki biçimi: skaler değerler; dizi, demet ve struct
/// değeri taşınmaz (parçaları kendi ifadelerinin kaydıdır, ADR-0171).
pub(crate) fn checked_const(value: &ConstValue) -> Option<CheckedConst> {
    match *value {
        ConstValue::Int(n) => Some(CheckedConst::Int(n)),
        ConstValue::Bool(b) => Some(CheckedConst::Bool(b)),
        ConstValue::EnumVariant { discriminant, .. } => Some(CheckedConst::Variant(discriminant)),
        ConstValue::Array(_)
        | ConstValue::Tuple(_)
        | ConstValue::Struct { .. }
        | ConstValue::Error => None,
    }
}

/// Bir tipin tablodaki değeri; struct tipinin alanlarını da tabloya yazar.
/// `Delayed<T, N>` `T`'ninki (`bit_width` ve `is_signed` içe iner).
fn checked_value(
    types: &TypeArena,
    ty: TypeId,
    out: &mut CheckedTypes,
    memo: &mut HashMap<TypeId, CheckedValue>,
) -> CheckedValue {
    if let Some(&v) = memo.get(&ty) {
        return v;
    }
    let value = match types.ty(ty) {
        Ty::Struct(s) => struct_value(types, *s, out, memo),
        Ty::Bool
        | Ty::UInt { .. }
        | Ty::SInt { .. }
        | Ty::Bits { .. }
        | Ty::Trit
        | Ty::Clock
        | Ty::Reset { .. }
        | Ty::Array { .. }
        | Ty::Tuple(_)
        | Ty::Enum(_)
        | Ty::Instance(_)
        | Ty::Builtin { .. }
        | Ty::Delayed { .. }
        | Ty::IntLit
        | Ty::UIntFlex { .. }
        | Ty::SIntFlex { .. }
        | Ty::Error => match types.bit_width(ty) {
            Some(width) => CheckedValue::Bits {
                width,
                signed: types.is_signed(ty),
            },
            None => CheckedValue::NoWidth,
        },
    };
    memo.insert(ty, value);
    value
}

/// Düzeni geçerli struct: alanlarıyla; değilse genişliksiz. Her struct
/// tipi bir kez yazılır (`checked_value`'nun `TypeId` önbelleği); düzeni
/// geçerli struct kendini, doğrudan ya da dolaylı, içeremez.
fn struct_value(
    types: &TypeArena,
    s: StructId,
    out: &mut CheckedTypes,
    memo: &mut HashMap<TypeId, CheckedValue>,
) -> CheckedValue {
    let Some(fields) = types.struct_fields(s) else {
        return CheckedValue::NoWidth;
    };
    let key = StructKey(s.0);
    let fields: Vec<(String, CheckedValue)> = fields
        .iter()
        .map(|(name, t)| (name.clone(), checked_value(types, *t, out, memo)))
        .collect();
    out.insert_struct(key, fields);
    CheckedValue::Struct(key)
}

#[cfg(test)]
mod tests {
    use volt_ast::checked::{CheckedConst, CheckedValue};
    use volt_ast::{ExprKind, ItemKind};

    use crate::typeck::testutil::check;

    /// Kontrattaki `prev(..)` çağrılarının argümanlarının değerleri,
    /// kaynak sırasıyla.
    fn prev_args(src: &str) -> Vec<CheckedValue> {
        let (ast, result) = check(src);
        let table = result.checked_types(&ast);
        let mut out = Vec::new();
        for &item in &ast.items {
            let ItemKind::Module(m) = &ast.items_arena[item].kind else {
                continue;
            };
            for c in &m.contracts {
                let mut stack = vec![c.expr];
                while let Some(e) = stack.pop() {
                    let kind = &ast.exprs[e].kind;
                    if let ExprKind::Call { args, .. } = kind {
                        let x = args[0];
                        out.push(table.expr(x, ast.exprs[x].span).expect("argüman tabloda"));
                    }
                    stack.extend(volt_ast::visit::expr_children(kind));
                }
            }
        }
        out
    }

    fn bits(width: u32, signed: bool) -> CheckedValue {
        CheckedValue::Bits { width, signed }
    }

    #[test]
    fn widths_and_signs_come_from_the_type_checker() {
        let src = "
type Word = u12
struct P {
    x : u7
    y : i5
}
module M {
    in  clk : clock
    in  w   : Word
    in  p   : P
    in  t   : Trit
    in  sa  : i8
    in  a   : u8
    in  b   : u8
    out y   : u8
    y = a
    invariant: prev(w) != 0
    invariant: prev(p.y) < 0
    invariant: prev(t) == t
    invariant: prev(sa) < 0
    invariant: prev(a + b) > 255
}
";
        // Elle: Word u12; p.y i5; Trit 2 bit işaretli (ADR-0062); i8;
        // u8 + u8 esnek [8, 9], doğal genişlik 9 (ADR-0025).
        assert_eq!(
            prev_args(src),
            vec![
                bits(12, false),
                bits(5, true),
                bits(2, true),
                bits(8, true),
                bits(9, false),
            ]
        );
    }

    #[test]
    fn a_struct_value_carries_its_fields() {
        let src = "
struct In {
    x : i3
}
struct P {
    ok : bool
    i  : In
}
module M {
    in  clk : clock
    in  p   : P
    out y   : bool
    y = p.ok
    invariant: prev(p) == p
}
";
        let (ast, result) = check(src);
        let table = result.checked_types(&ast);
        let [v] = prev_args(src)[..] else {
            panic!("bir prev bekleniyor");
        };
        assert!(matches!(v, CheckedValue::Struct(_)), "{v:?}");
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(table.field(v, &path(&["ok"])), Some(bits(1, false)));
        assert_eq!(table.field(v, &path(&["i", "x"])), Some(bits(3, true)));
        assert_eq!(table.field(v, &path(&["i", "y"])), None);
        let _ = ast;
    }

    /// Kaynakta `text` metinli ilk ifadenin tablodaki sabit değeri.
    fn const_of(src: &str, text: &str) -> Option<CheckedConst> {
        let (ast, result) = check(src);
        let table = result.checked_types(&ast);
        let (idx, e) = ast
            .exprs
            .iter_idx()
            .find(|(_, e)| &src[e.span.start as usize..e.span.end as usize] == text)
            .unwrap_or_else(|| panic!("`{text}` kaynakta yok"));
        table.const_value(idx, e.span)
    }

    /// Tablonun her kaynağı (ADR-0171), değerler spec'ten elle: K = 165 =
    /// 0b1010_0101.
    const CONSTS: &str = "
const K : u8 = 165
const B : bool = true
enum E : u8 { A = 5, C = 9 }
const S : E = E::C
module M {
    in  clk : clock
    in  x   : u8
    in  b   : bits<4>
    in  p   : bits<clog2(16)>
    out y   : u8
    out z   : bool
    out q   : bool
    out e   : bool
    out n   : bits<4>
    y = x + K
    z = b[K[1:0]]
    q = B
    e = S == E::A
    n = p
    let t : u8 = 7 / 3
    let c = Counter<8> { clk: clk, enable: z, clear: q }
}
";

    #[test]
    fn the_evaluators_values_are_in_the_table() {
        use CheckedConst::{Bool, Int, Variant};
        // Tip konumu (önbellek): clog2(16) = 4 (const-eval.md §6).
        assert_eq!(const_of(CONSTS, "clog2(16)"), Some(Int(4)));
        // Sabitten seçim indekste (ADR-0167 Karar 6): K[1:0] = 0b01.
        assert_eq!(const_of(CONSTS, "K[1:0]"), Some(Int(1)));
        // Literal aritmetiği (`literal_fold`, #144): 7 / 3 = 2, işlenenleri.
        assert_eq!(const_of(CONSTS, "7 / 3"), Some(Int(2)));
        assert_eq!(const_of(CONSTS, "3"), Some(Int(3)));
        // Yerleşik primitifin sabit argümanı.
        assert_eq!(const_of(CONSTS, "8"), Some(Int(8)));
        // Sabit adı tanımının değeridir (const-eval.md §3).
        assert_eq!(const_of(CONSTS, "165"), Some(Int(165)));
        let (ast, result) = check(CONSTS);
        let table = result.checked_types(&ast);
        let uses = |name: &str| -> Vec<Option<CheckedConst>> {
            ast.exprs
                .iter_idx()
                .filter(|(_, e)| &CONSTS[e.span.start as usize..e.span.end as usize] == name)
                .map(|(i, e)| table.const_value(i, e.span))
                .collect()
        };
        assert_eq!(uses("K"), vec![Some(Int(165)); 2], "iki kullanım");
        assert_eq!(uses("B"), vec![Some(Bool(true))], "bool sabiti");
        assert_eq!(uses("S"), vec![Some(Variant(9))], "enum sabiti: kodu");
        // Çalışma anı değeri tabloda yok.
        assert_eq!(const_of(CONSTS, "x + K"), None);
        assert_eq!(const_of(CONSTS, "x"), None);
    }

    /// Kaynaktaki ilk enum'un adının aralığı.
    fn enum_name(ast: &volt_ast::SourceFile) -> volt_span::Span {
        ast.items
            .iter()
            .find_map(|&i| {
                if let volt_ast::ItemKind::Enum(d) = &ast.items_arena[i].kind {
                    Some(d.name.span)
                } else {
                    None
                }
            })
            .expect("enum")
    }

    /// `prev(x, N)`'in N'i (ADR-0040) tabloda; `prev(x)`'in tek argümanı
    /// sinyaldir, değeri yoktur.
    #[test]
    fn the_depth_of_prev_is_in_the_table() {
        let src = "module M {
    in  clk : clock
    in  s   : bool
    out y   : bool
    invariant: y == prev(s, 3)
    reg r : bool = false
    on clk { r <= s }
    y = r
}
";
        assert_eq!(const_of(src, "3"), Some(CheckedConst::Int(3)));
        assert_eq!(const_of(src, "prev(s, 3)"), None);
    }

    #[test]
    fn a_valid_enum_layout_is_in_the_table() {
        let (ast, result) = check(CONSTS);
        let table = result.checked_types(&ast);
        let name = enum_name(&ast);
        assert_eq!(table.enum_codes(name), Some(&[5, 9][..]));
        assert_eq!(table.enum_width(name), Some(8), "taban tipi u8");
        let (ast, result) = check(
            "enum F { P, Q, R }
module M {
    in  f : F
    out y : bool
    y = f == F::R
}
",
        );
        let table = result.checked_types(&ast);
        let name = enum_name(&ast);
        assert_eq!(table.enum_codes(name), Some(&[0, 1, 2][..]), "sıra kodları");
    }

    #[test]
    fn an_unsized_literal_has_no_width() {
        let src = "
module M {
    in  clk : clock
    in  a   : u8
    out y   : u8
    y = a
    invariant: prev(5) == a
}
";
        assert_eq!(prev_args(src), vec![CheckedValue::NoWidth]);
    }
}
