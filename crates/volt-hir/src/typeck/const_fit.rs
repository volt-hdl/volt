//! Bir `const` öğesinin değeri bildirilen tipe sığmalı (#214; ADR-0167
//! Karar 1; const-eval.md §4).
//!
//! Sabit aritmetiği kesindir: ara değerler kesilmez, yalnız sonuç
//! denetlenir (`A = 255` iken `(A + 1) / 2` 128'dir, kabul). Sonuç tipin
//! aralığında değilse E2010: `uN`, `uint<N>` ve `bits<N>` için 0..2^N − 1,
//! `iN` ve `sint<N>` için −2^(N−1)..2^(N−1) − 1; dizi literalinin elemanı ve
//! struct literalinin alanı kendi tipine. Değer tip denetiminin
//! değerlendiricisinden okunur (`try_const_eval`; `~`'nin bileşik
//! işleneninin tipi orada bildirilir, ADR-0167 Karar 3). SV üreticisine
//! ikinci bir denetim eklenmez (ADR-0137).
//!
//! Aynı konumda tip denetiminin başka bir hatası (literal aritmetiğinin
//! E2010'u, #144; çıplak literalin E2010'u; E2001, E2002) varsa ikinci tanı
//! verilmez. Generic argümanın (#262) ve enum değerinin (ADR-0074) sığması
//! kendi yerlerinde denetlenir.
//!
//! E2010 alan bir sabitin değeri sonraki denetimlere verilmez (tek hataya
//! tek tanı, bakımcı kuralı): değeri bilinmeyen sabit gibi davranır, onu
//! okuyan denetim (`x[D]`'nin E2006'sı, `w << W`'nin W2013'ü, `bits<D>`'nin
//! E2025'i) atlanır; kullanıcı hatayı bildirimde görür. Sabitler, andıkları
//! sabitlerden sonra denetlenir; değer `ConstEvaluator::withhold` ile
//! tutulur.

use std::collections::HashSet;

use volt_ast::{ArrayLitKind, Expr, ExprKind, Idx, Item, ItemKind, Name};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};
use volt_span::Span;

use super::TypeChecker;
use crate::resolve::DefId;
use crate::ty::{StructId, Ty, TypeId};

/// Sığmayan değerin sahibi (iletideki ad: `B`, `T[1]`, `Q.a`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    Const,
    Element,
    Field,
}

/// Help'in genişletilmesini söylediği bildirim: `const`'un kendisi ya da
/// değeri içeren en içteki struct alanı (`P.a`).
struct Decl {
    name: String,
    field: bool,
}

/// Bir tamsayı tipinin aralığı: en az, en çok ve en çoğun yazımı.
struct Range {
    min: i128,
    max: u128,
    max_text: String,
    signed: bool,
}

impl Range {
    /// `uN`, `uint<N>`, `bits<N>` ve `iN`, `sint<N>`; başka tip `None`.
    /// 128 bit ve üstü işaretli tipe her `i128` sığar: `None`. İşaretsiz
    /// 128 bit ve üstünde negatif olmayan her `i128` sığar; üst sınır
    /// 128 bitin üstünde `2^N - 1` diye yazılır.
    fn of(ty: &Ty) -> Option<Self> {
        match *ty {
            Ty::UInt { width } | Ty::Bits { width } => {
                let (max, max_text) = if width > 128 {
                    (u128::MAX, format!("2^{width} - 1"))
                } else {
                    let max = if width == 128 {
                        u128::MAX
                    } else {
                        (1u128 << width) - 1
                    };
                    (max, max.to_string())
                };
                Some(Self {
                    min: 0,
                    max,
                    max_text,
                    signed: false,
                })
            }
            Ty::SInt { width } if (1..128).contains(&width) => {
                let half = 1i128 << (width - 1);
                Some(Self {
                    min: -half,
                    max: (half - 1).unsigned_abs(),
                    max_text: (half - 1).to_string(),
                    signed: true,
                })
            }
            // Tamsayı olmayan tip (bool, Trit, dizi, struct, enum: dizi ve
            // struct elemanları `fits_in`'de) ya da her i128'in sığdığı
            // işaretli genişlik.
            Ty::SInt { .. }
            | Ty::Bool
            | Ty::Trit
            | Ty::Clock
            | Ty::Reset { .. }
            | Ty::Array { .. }
            | Ty::Tuple(_)
            | Ty::Struct(_)
            | Ty::Enum(_)
            | Ty::Instance(_)
            | Ty::Builtin { .. }
            | Ty::Delayed { .. }
            | Ty::IntLit
            | Ty::UIntFlex { .. }
            | Ty::SIntFlex { .. }
            | Ty::Error => None,
        }
    }

    /// Değer aralığın dışındaysa hangi yanında: `Some(true)` en azdan
    /// küçük, `Some(false)` en çoktan büyük; sığıyorsa `None`.
    fn outside(&self, value: i128) -> Option<bool> {
        match u128::try_from(value) {
            Ok(v) => (v > self.max).then_some(false),
            Err(_) => (value < self.min).then_some(true),
        }
    }
}

/// `inner` `outer`'ın içinde mi (aynı dosya).
fn within(inner: Span, outer: Span) -> bool {
    inner.file == outer.file && inner.start >= outer.start && inner.end <= outer.end
}

impl TypeChecker<'_, '_> {
    /// Bir `const` öğesi: tipi, değeri ve değerin tipe sığması. Değerin
    /// andığı sabitler önce denetlenir (dosyada sonra bildirilmiş olsalar
    /// da): E2010 alan bir sabitin değeri onu okuyan sabite verilmez.
    /// `checked` denetlenen (ya da denetimi süren) öğeler; döngüyü E2020
    /// söyler, burada yalnız ikinci ziyaret atlanır.
    pub(super) fn check_const_item(
        &mut self,
        item_idx: Idx<Item>,
        checked: &mut HashSet<Idx<Item>>,
    ) {
        let ast = self.ast;
        let ItemKind::Const(c) = &ast.items_arena[item_idx].kind else {
            return;
        };
        if !checked.insert(item_idx) {
            return;
        }
        let mut read = Vec::new();
        volt_ast::visit::walk_expr(ast, c.value, |e| {
            if matches!(ast.exprs[e].kind, ExprKind::Path(_)) {
                read.extend(
                    self.res
                        .resolutions
                        .get(&e)
                        .and_then(|def| self.res.item_of_def.get(def)),
                );
            }
        });
        for item in read {
            self.check_const_item(item, checked);
        }
        let ty = self.resolve_type_ref(c.ty);
        self.record_def_type(&c.name, ty);
        self.in_const_item = true;
        let before = self.diagnostics.len();
        self.check(c.value, ty);
        self.in_const_item = false;
        self.check_const_fits(&c.name, c.value, ty, before);
        let unfit = self.diagnostics[before..]
            .iter()
            .any(|d| d.code == ErrorCode::E2010);
        if let (true, Some(&def)) = (unfit, self.res.decl_spans.get(&c.name.span)) {
            self.ev.withhold(def);
        }
    }

    /// `const <name> : <ty> = <value>`'nun değeri tipine sığıyor mu.
    /// `before`: bu const'un `check`'inden önceki tanı sayısı; ondan sonraki
    /// hatalar aynı konumda ikinci tanıyı önler.
    pub(super) fn check_const_fits(
        &mut self,
        name: &Name,
        value: Idx<Expr>,
        ty: TypeId,
        before: usize,
    ) {
        let decl = Decl {
            name: name.text.clone(),
            field: false,
        };
        self.fits_in(value, ty, &name.text, Owner::Const, &decl, before);
    }

    fn fits_in(
        &mut self,
        expr: Idx<Expr>,
        ty: TypeId,
        what: &str,
        owner: Owner,
        decl: &Decl,
        before: usize,
    ) {
        let ast = self.ast;
        let shape = self.types.ty(ty).clone();
        if let Some(range) = Range::of(&shape) {
            self.leaf_fits(expr, ty, &range, what, owner, decl, before);
            return;
        }
        match (shape, &ast.exprs[expr].kind) {
            (Ty::Array { elem, .. }, ExprKind::ArrayLit(ArrayLitKind::List(items))) => {
                for (i, &item) in items.iter().enumerate() {
                    self.fits_in(
                        item,
                        elem,
                        &format!("{what}[{i}]"),
                        Owner::Element,
                        decl,
                        before,
                    );
                }
            }
            // `[v; N]`: her eleman `v`; ilki söylenir.
            (Ty::Array { elem, .. }, ExprKind::ArrayLit(ArrayLitKind::Repeat { value, .. })) => {
                self.fits_in(
                    *value,
                    elem,
                    &format!("{what}[0]"),
                    Owner::Element,
                    decl,
                    before,
                );
            }
            (Ty::Struct(s), ExprKind::StructLit { fields, .. }) => {
                let struct_name = self.show(ty);
                for init in fields {
                    let Some(field_ty) = self.declared_field_type(s, &init.name) else {
                        continue;
                    };
                    let field = &init.name.text;
                    let field_decl = Decl {
                        name: format!("{struct_name}.{field}"),
                        field: true,
                    };
                    self.fits_in(
                        init.value,
                        field_ty,
                        &format!("{what}.{field}"),
                        Owner::Field,
                        &field_decl,
                        before,
                    );
                }
            }
            // Başka biçim (bir dizi ya da struct sabitinin adı, `if`):
            // değerin elemanları kendi bildirimlerinde denetlenir ya da
            // tip uyumunu `check` söyler.
            _ => {}
        }
    }

    /// Struct'ın bildirilen alan tipi; bilinmeyen alan `None` (E1008'i
    /// struct literalinin denetimi verir).
    fn declared_field_type(&mut self, s: StructId, field: &Name) -> Option<TypeId> {
        let ast = self.ast;
        let item_idx = *self.res.item_of_def.get(&DefId(s.0))?;
        let ItemKind::Struct(decl) = &ast.items_arena[item_idx].kind else {
            return None;
        };
        let ty = decl.fields.iter().find(|f| f.name.text == field.text)?.ty;
        Some(self.resolve_type_ref(ty))
    }

    #[allow(clippy::too_many_arguments)]
    fn leaf_fits(
        &mut self,
        expr: Idx<Expr>,
        ty: TypeId,
        range: &Range,
        what: &str,
        owner: Owner,
        decl: &Decl,
        before: usize,
    ) {
        let span = self.ast.exprs[expr].span;
        let has_error = self.diagnostics[before..].iter().any(|d| {
            !d.code.is_warning() && d.spans.iter().any(|s| s.primary && within(s.span, span))
        });
        if has_error {
            return;
        }
        let Some(value) = self.try_const_eval(expr) else {
            return;
        };
        let Some(below) = range.outside(value) else {
            return;
        };
        let shown = self.show(ty);
        let (min, max) = (range.min, &range.max_text);
        let bound = if below {
            lstr!(en: "minimum {min}"; tr: "en az {min}")
        } else {
            lstr!(en: "maximum {max}"; tr: "en çok {max}")
        };
        let of = match owner {
            Owner::Const => "sabitinin",
            Owner::Element => "elemanının",
            Owner::Field => "alanının",
        };
        let name = &decl.name;
        let decl_word = if decl.field { "alanını" } else { "sabitini" };
        let help = if below && !range.signed {
            lstr!(en: "use a value from 0 to {max}, or declare {name} with a signed type";
                  tr: "0 ile {max} arasında bir değer kullanın ya da {name} {decl_word} işaretli bir tiple bildirin")
        } else {
            lstr!(en: "use a value from {min} to {max}, or declare {name} with a wider type";
                  tr: "{min} ile {max} arasında bir değer kullanın ya da {name} {decl_word} daha geniş bir tiple bildirin")
        };
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E2010,
                lstr!(en: "the value {value} of '{what}' does not fit in {shown} ({bound})";
                      tr: "'{what}' {of} {value} değeri {shown} tipine sığmıyor ({bound})"),
                LabeledSpan::primary(
                    span,
                    lstr!(en: "evaluates to {value} at compile time"; tr: "derleme zamanında {value}"),
                ),
                help,
            )
            .with_note(
                NoteKind::Reason,
                lstr!(en: "a constant is computed exactly at compile time, not wrapped to its type; the hardware would cut a value that does not fit to the width of each place that uses it";
                      tr: "sabit derleme zamanında tam değerle hesaplanır, tipine sarılmaz; sığmayan değeri donanım, sabitin kullanıldığı her yerin genişliğine keserdi"),
            ),
        );
    }
}
