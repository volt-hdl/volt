//! Sentez modu (type-inference.md §3): literal (§3.1), değişken
//! referansı (§3.2), tekli operatör (§3.4) ve koşullu ifade (§3.7).
//! İkili operatörler `binop`, seçimler `select`, tip dönüşümü `cast`
//! modülündedir.

use volt_ast::{
    ArrayLitKind, BinOp, Expr, ExprKind, FieldInit, Idx, IntSuffix, ItemKind, MatchArm, UnOp,
};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};
use volt_span::Span;

use super::reset_binding::ResetRead;
use super::width::IntMeet;
use super::{TypeChecker, WidthTarget};
use crate::consteval::MAX_ARRAY_LEN;
use crate::resolve::{BuiltinKind, DefKind};
use crate::ty::{StructId, Ty, TypeId};

impl TypeChecker<'_, '_> {
    pub(super) fn synth(&mut self, expr: Idx<Expr>) -> TypeId {
        // W2016 (ADR-0116): değerinin alt k biti yalnız işlenenlerinin alt k
        // bitine bağlı olan işlem (`+ - *`, bit işlemleri, `-x`, `~x`)
        // bağlamın okuduğu genişliği işlenenlerine geçirir; başka her
        // biçim (karşılaştırma, bölme, kaydırma, seçim, çağrı...) işlenenin
        // tam değerini okur.
        let outer = (self.arith_demand, self.arith_chain);
        if self.passes_arith_demand(expr) {
            // Zincir bu düğümle başlar ya da sürer.
            self.arith_chain = Some(outer.1.unwrap_or(expr));
        } else {
            // İşlenenler kendi zincirlerini başlatır.
            self.arith_demand = None;
            self.arith_chain = None;
        }
        // #170: işlenenlerin değerinin girdiği bağlam (`width_target_inside`).
        let outer_target = self.width_target;
        self.width_target = self.width_target_inside(expr);
        let divisions = self.literal_divisions.len();
        // Uyarlanan literalin içindeki koşul ve argüman kendi değeridir.
        let adapting = std::mem::replace(&mut self.adapting_operand, false);
        let ty = self.synth_uncached(expr);
        self.adapting_operand = adapting;
        self.settle_literal_divisions(divisions, expr, ty);
        (self.arith_demand, self.arith_chain) = outer;
        self.width_target = outer_target;
        self.expr_types.insert(expr, ty);
        self.note_growing_sum(expr);
        self.check_inner_regions(expr);
        self.note_constant_operation(expr);
        ty
    }

    /// Bu ifadenin işlenenlerinin değerinin girdiği bağlam (`width_target`).
    /// Sonucun genişliği işlenenlerinin genişliğinden geliyorsa (aritmetik
    /// ve bit işlemleri, kaydırmanın sol işleneni, `-x`, `~x`, `if`'in
    /// kolları) dıştaki bağlam içeri geçer; `as` ve karşılaştırma kendi
    /// bağlamını başlatır; başka her biçim (seçim, çağrı...) işlenenlerini
    /// bağlamdan bağımsız tipler. Kaydırma miktarı `synth_shift`'te, koşul
    /// `check` ile ayrıca sıfırlanır.
    fn width_target_inside(&self, expr: Idx<Expr>) -> Option<WidthTarget> {
        let kind = &self.ast.exprs[expr].kind;
        if let ExprKind::Binary { op, .. } = kind {
            return match op {
                BinOp::Add
                | BinOp::Sub
                | BinOp::Mul
                | BinOp::Div
                | BinOp::Rem
                | BinOp::BitAnd
                | BinOp::BitOr
                | BinOp::BitXor
                | BinOp::Shl
                | BinOp::Shr => self.width_target,
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                    Some(WidthTarget::Comparison)
                }
                BinOp::And | BinOp::Or | BinOp::Imp => None,
            };
        }
        if let ExprKind::Cast { ty, .. } = kind {
            return Some(WidthTarget::Cast(*ty));
        }
        let passes = matches!(
            kind,
            ExprKind::Unary {
                op: UnOp::Neg | UnOp::BitNot,
                ..
            } | ExprKind::If { .. }
        );
        if passes {
            self.width_target
        } else {
            None
        }
    }

    /// Bağlamın okuduğu genişlik (`arith_demand`) bu ifadenin işlenenlerine
    /// geçer mi: sonucun alt k biti işlenenlerin alt k bitinden hesaplanıyor.
    pub(super) fn passes_arith_demand(&self, expr: Idx<Expr>) -> bool {
        let kind = &self.ast.exprs[expr].kind;
        if let ExprKind::Binary { op, .. } = kind {
            return matches!(
                op,
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor
            );
        }
        if let ExprKind::Unary { op, .. } = kind {
            return matches!(op, UnOp::Neg | UnOp::BitNot);
        }
        false
    }

    pub(super) fn synth_uncached(&mut self, expr: Idx<Expr>) -> TypeId {
        let ast = self.ast;
        let span = ast.exprs[expr].span;
        match &ast.exprs[expr].kind {
            ExprKind::IntLit { value, .. } if self.is_generic_trit(expr) => {
                let trit = self.types.intern(Ty::Trit);
                self.check_int_lit(*value, trit, span);
                self.note_trit_param_use(expr);
                trit
            }
            ExprKind::IntLit { value, suffix, .. } => self.synth_int_lit(*value, *suffix, span),
            ExprKind::BoolLit(_) => self.types.bool_ty(),
            ExprKind::Path(_) => match self.res.resolutions.get(&expr) {
                Some(&def) => {
                    self.check_names_a_value(expr, def);
                    self.def_type(def)
                }
                // Çözülemeyen isim E1001'i zaten aldı.
                None => self.types.error(),
            },
            ExprKind::Binary { op, lhs, rhs } => self.synth_binary(expr, *op, *lhs, *rhs, span),
            ExprKind::Unary { op, operand } => self.synth_unary(*op, *operand, span),
            ExprKind::Index { .. } | ExprKind::Range { .. } | ExprKind::PartSelect { .. } => {
                self.synth_select(expr)
            }
            ExprKind::Field { base, field } => {
                let base_ty = self.synth(*base);
                self.field_result(base_ty, field, span)
            }
            ExprKind::Call { callee, args } => self.synth_call(*callee, args, span),
            ExprKind::Cast { expr: inner, ty } => self.synth_cast(*inner, *ty, span),
            ExprKind::If {
                cond,
                then_expr,
                else_expr,
            } => self.synth_if(expr, *cond, *then_expr, *else_expr, span),
            ExprKind::Match { scrutinee, arms } => self.synth_match(expr, *scrutinee, arms, span),
            ExprKind::StructLit { fields, .. } => self.synth_struct_lit(expr, fields, span),
            ExprKind::ArrayLit(kind) => self.synth_array_lit(kind, span),
            ExprKind::TupleLit(items) => {
                let tys: Vec<TypeId> = items.iter().map(|&i| self.synth(i)).collect();
                self.types.intern(Ty::Tuple(tys))
            }
            // todo! her tiple uyumludur; string F2a'da tiplenmez.
            ExprKind::Todo { .. }
            | ExprKind::StringLit(_)
            | ExprKind::Concat(_)
            | ExprKind::Error => self.types.error(),
        }
    }

    /// §3.1 — sonekli literal kendi tipindedir (sınır denetimiyle),
    /// soneksiz literal bağlam bekler (`IntLit`).
    fn synth_int_lit(&mut self, value: u128, suffix: Option<IntSuffix>, span: Span) -> TypeId {
        match suffix {
            Some(s) => {
                let ty = self.suffix_ty(s);
                self.check_literal_fits(value, ty, span);
                ty
            }
            None => self.types.int_lit(),
        }
    }

    /// Generic `const S : Trit` parametresinin yerine geçen literal mi
    /// (#468). Ayrıştırıcı parametreyi örnekte literale çevirir (ADR-0041)
    /// ve literalin bildirilen tipini yan tabloya yazar
    /// (`GenerateInfo::generic_literals`); tipi Trit ise literal Trit'tir:
    /// S'nin geçtiği her ifade aynı yerdeki bir Trit sinyalinin tipini alır
    /// (`-S` Trit, `S * x` iN, `x[S]` E2003). Trit dışındaki tiplerin
    /// literali literal kalır. Bildirilen tip bir takma adla da verilebilir
    /// (`type W = Trit`, `const S : W`; #484, ADR-0176): ad çözücü monomorfun
    /// parametre tiplerini çözer, takma ad hedefine kadar izlenir
    /// ([`TypeChecker::declared_trit`]).
    pub(super) fn is_generic_trit(&self, expr: Idx<Expr>) -> bool {
        self.ast
            .generate
            .generic_literals
            .get(&expr)
            .is_some_and(|&ty| self.declared_trit(ty))
    }

    /// §3.5 — indeks/aralık/parça seçimi: taban ve alt ifadeler
    /// sentezlenir, sonuç kuralı `select` modülündedir.
    fn synth_select(&mut self, expr: Idx<Expr>) -> TypeId {
        let ast = self.ast;
        let span = ast.exprs[expr].span;
        match &ast.exprs[expr].kind {
            ExprKind::Index { base, index } => {
                let base_ty = self.synth(*base);
                self.synth(*index);
                self.index_result(base_ty, *index, span)
            }
            ExprKind::Range { base, hi, lo } => {
                let base_ty = self.synth(*base);
                self.synth(*hi);
                self.synth(*lo);
                self.range_result(base_ty, *hi, *lo, span)
            }
            ExprKind::PartSelect {
                base,
                start,
                width,
                ascending,
            } => {
                let base_ty = self.synth(*base);
                self.synth(*start);
                self.synth(*width);
                self.part_select_result(base_ty, *start, *width, *ascending, span)
            }
            ExprKind::IntLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Path(_)
            | ExprKind::Binary { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Field { .. }
            | ExprKind::Call { .. }
            | ExprKind::Cast { .. }
            | ExprKind::If { .. }
            | ExprKind::Match { .. }
            | ExprKind::StructLit { .. }
            | ExprKind::ArrayLit(_)
            | ExprKind::TupleLit(_)
            | ExprKind::Concat(_)
            | ExprKind::Todo { .. }
            | ExprKind::Error => {
                unreachable!("synth_select yalnız seçim ifadeleriyle çağrılır")
            }
        }
    }

    /// Kullanıcı fn'i imzasıyla (ADR-0081); prev(x[, N]) argümanının
    /// tipini taşır (ADR-0040); diğer yerleşik çağrı tipleri F2b
    /// (sync/zext/concat...).
    fn synth_call(&mut self, callee: Idx<Expr>, args: &[Idx<Expr>], span: Span) -> TypeId {
        let def = self.res.resolutions.get(&callee).copied();
        let kind = def.map(|d| self.res.def_kind(d));
        if let (Some(def), Some(DefKind::Function)) = (def, kind) {
            if let Some(sig) = self.fn_sig(def) {
                let name = self.res.defs[def.0 as usize].name.clone();
                return self.synth_fn_call(&sig, &name, args, span);
            }
        }
        // `prev(x)` ve `sync(x, clk)` / `sync3(x, clk)` x'in tipini taşır
        // (ADR-0090 §3: `let s = sync(..)` genişliği denetlenir).
        let mut passes_type = kind == Some(DefKind::Builtin(BuiltinKind::Prev));
        // `prev(x, N)`'in N'i pozitif bir literaldir (ad çözümleme başka
        // biçimi E5017 ile reddeder); değeri sabit tablosuna girer
        // (ADR-0171): üretici aynı literali okur (`prev_depth`).
        if let (true, Some(&n)) = (passes_type, args.get(1)) {
            if let ExprKind::IntLit { value, .. } = self.ast.exprs[n].kind {
                if let Ok(v) = i128::try_from(value) {
                    self.literal_values.insert(n, v);
                }
            }
        }
        if let Some(DefKind::Builtin(b @ (BuiltinKind::Sync | BuiltinKind::Sync3))) = kind {
            self.check_sync_arity(b, args.len(), span);
            passes_type = args.len() == 2;
        }
        let mut first = None;
        for &a in args {
            let t = self.synth(a);
            if first.is_none() {
                first = Some(t);
            }
        }
        // ADR-0124: sync()/sync3() bir reset taşıyamaz.
        if let (
            Some(DefKind::Builtin(b @ (BuiltinKind::Sync | BuiltinKind::Sync3))),
            true,
            Some(t),
        ) = (kind, passes_type, first)
        {
            let name = if b == BuiltinKind::Sync3 {
                "sync3"
            } else {
                "sync"
            };
            self.check_sync_source(name, args[0], t);
        }
        match (passes_type, first) {
            (true, Some(t)) => t,
            _ => self.types.error(),
        }
    }

    /// `sync(src, dst_clk)` / `sync3(src, dst_clk)`: iki argüman. Yanlış
    /// sayı çağrının imzasına uymayan bir tip hatasıdır (E2003), "henüz
    /// desteklenmiyor" (E0003) değil.
    fn check_sync_arity(&mut self, kind: BuiltinKind, got: usize, span: Span) {
        if got == 2 {
            return;
        }
        let name = if kind == BuiltinKind::Sync3 {
            "sync3"
        } else {
            "sync"
        };
        self.error(
            ErrorCode::E2003,
            span,
            lstr!(en: "'{name}()' takes 2 arguments (source, destination clock), {got} given";
                  tr: "'{name}()' 2 argüman alır (kaynak, hedef saat), {got} verildi"),
            lstr!(en: "wrong number of arguments"; tr: "yanlış argüman sayısı"),
            lstr!(en: "write it as: dest = {name}(src, dst_clk)";
                  tr: "şöyle yazın: hedef = {name}(kaynak, hedef_saat)"),
        );
    }

    /// E2005 (#765): `[]`'in eleman tipini verecek elemanı yok ve beklenen
    /// tip dizi değil (dizi hedefinde `check_array_lit` çalışır).
    fn empty_array_literal(&mut self, span: Span) {
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E2005,
                lstr!(en: "cannot determine the element type of an empty array literal";
                      tr: "boş dizi literalinin eleman tipi belirlenemiyor"),
                LabeledSpan::primary(
                    span,
                    lstr!(en: "no element to take a type from"; tr: "tipi verecek eleman yok"),
                ),
                lstr!(en: "write the value itself instead of '[]' (and of a selection from it, such as '[][0]'), for example 0 for a number or false for a bool";
                      tr: "'[]' (ve ondan yapılan seçim, ör. '[][0]') yerine değerin kendisini yazın, ör. sayı için 0, bool için false"),
            )
            .with_note(
                NoteKind::Reason,
                lstr!(en: "an array literal takes its element type from its elements; without one it has no width in hardware";
                      tr: "dizi literali eleman tipini elemanlarından alır; eleman yoksa donanımda genişliği yoktur"),
            ),
        );
    }

    fn synth_array_lit(&mut self, kind: &ArrayLitKind, span: Span) -> TypeId {
        match kind {
            ArrayLitKind::List(items) => {
                let Some((&first, rest)) = items.split_first() else {
                    self.empty_array_literal(span);
                    return self.types.error();
                };
                let elem = self.synth(first);
                for &i in rest {
                    self.check(i, elem);
                }
                self.types.intern(Ty::Array {
                    elem,
                    len: items.len() as u32,
                })
            }
            ArrayLitKind::Repeat { value, count } => {
                let elem = self.synth(*value);
                // Uzunluğu blok içi döngü değişkenini okuyan dizi: E2021
                // (ADR-0172; beklenen tipli konumda uzunluk hedefinkidir).
                if let Some((def, at)) = self.bound_loop_var_in(*count) {
                    self.loop_dependent_size(def, at);
                    return self.types.error();
                }
                match self.try_const_eval(*count) {
                    Some(n) if (0..=MAX_ARRAY_LEN as i128).contains(&n) => {
                        self.types.intern(Ty::Array {
                            elem,
                            len: n as u32,
                        })
                    }
                    _ => self.types.error(),
                }
            }
        }
    }

    /// §3.4 — tekli operatörler.
    fn synth_unary(&mut self, op: UnOp, operand: Idx<Expr>, span: Span) -> TypeId {
        let ot = self.synth(operand);
        if let (Ty::Struct(_), UnOp::BitNot | UnOp::Neg) = (self.types.ty(ot), op) {
            let shown = self.show(ot);
            let sym = op.symbol();
            self.err_type_mismatch_msg(
                span,
                &lstr!(en: "operator '{sym}' is not defined for struct '{shown}'"; tr: "'{sym}' operatörü '{shown}' struct'ında tanımlı değil"),
                &lstr!(en: "operate on a field (p.a), or convert explicitly with 'as uN'"; tr: "bir alan üzerinde işlem yapın (p.a) ya da 'as uN' ile açıkça dönüştürün"),
            );
            return self.types.error();
        }
        if let (Ty::Enum(_), UnOp::BitNot | UnOp::Neg) = (self.types.ty(ot), op) {
            let shown = self.show(ot);
            let sym = op.symbol();
            self.err_type_mismatch_msg(
                span,
                &lstr!(en: "operator '{sym}' is not defined for enum '{shown}'"; tr: "'{sym}' operatörü '{shown}' enum'unda tanımlı değil"),
                &lstr!(en: "an enum value is a name, not a number; convert explicitly with 'as uN' if the code is needed"; tr: "enum değeri sayı değil addır; kod gerekiyorsa 'as uN' ile açıkça dönüştürün"),
            );
            return self.types.error();
        }
        match op {
            UnOp::Not => {
                // ADR-0065 R3 (#356): `!rst` reset'i veri olarak okur; tanı
                // reset kuralının tek yerinden.
                let bool_ty = self.types.bool_ty();
                if !self.reject_reset_as_data(operand, ot, ResetRead::Value(bool_ty)) {
                    self.check_is_bool(ot, span);
                }
                bool_ty
            }
            UnOp::BitNot => self.bit_not_result(ot, span),
            UnOp::Neg => match *self.types.ty(ot) {
                Ty::SInt { width } | Ty::SIntFlex { hi: width, .. } => {
                    self.types.intern(Ty::SInt {
                        width: width.saturating_add(1),
                    })
                }
                Ty::Trit => self.types.intern(Ty::Trit),
                Ty::IntLit => self.types.int_lit(),
                Ty::UInt { .. } | Ty::UIntFlex { .. } => {
                    self.error(
                        ErrorCode::E2002,
                        span,
                        lstr!(en: "cannot negate an unsigned value"; tr: "işaretsiz değer negatiflenemez"),
                        lstr!(en: "signed type required"; tr: "işaretli tip gerekli"),
                        lstr!(en: "convert to a signed type such as i8/i16 first"; tr: "önce i8/i16 gibi işaretli tipe dönüştürün"),
                    );
                    self.types.error()
                }
                // ADR-0098: önceden tanısız Error dönüyordu ve `-a`
                // SV'ye olduğu gibi gidiyordu.
                Ty::Bits { width } => {
                    self.error(
                        ErrorCode::E2004,
                        span,
                        lstr!(en: "cannot negate a bits<{width}> value"; tr: "bits<{width}> değeri negatiflenemez"),
                        lstr!(en: "bits is a raw bit vector, not a number"; tr: "bits ham bit vektörüdür, sayısal değil"),
                        lstr!(en: "convert it to a signed number first: -(x as i{width})"; tr: "önce işaretli sayıya dönüştürün: -(x as i{width})"),
                    );
                    // suggestion: e2004_negate_bits
                    let fix = self.cast_fix(self.ast.exprs[operand].span, &format!("i{width}"));
                    self.suggest_last(fix);
                    self.types.error()
                }
                Ty::Bool | Ty::Clock | Ty::Reset { .. } | Ty::Array { .. } | Ty::Tuple(_) => {
                    let shown = self.show(ot);
                    self.err_type_mismatch_msg(
                        span,
                        &lstr!(en: "operator '-' is not defined for '{shown}'"; tr: "'-' operatörü '{shown}' için tanımlı değil"),
                        &lstr!(en: "negate a signed number (iN); for a bool use '!'"; tr: "işaretli bir sayıyı (iN) negatifleyin; bool için '!' kullanın"),
                    );
                    self.types.error()
                }
                // Struct/enum yukarıda raporlandı; örnek ve yerleşik tipler
                // operand olarak başka yerde reddedilir; Delayed değerinin
                // tipi gecikme denetiminde çözülür (ADR-0037); Error zaten
                // raporlandı.
                Ty::Struct(_)
                | Ty::Enum(_)
                | Ty::Instance(_)
                | Ty::Builtin { .. }
                | Ty::Delayed { .. }
                | Ty::Error => self.types.error(),
            },
        }
    }

    /// §3.4 — `~x`'in tanımlı olduğu tipler ve sonucu; kuralın tek yeri
    /// (#434, ADR-0142). `~` bitleri tersler ve tipi korur: bool, uN, iN,
    /// bits<N> ve bunların dizileri. Trit'te tanımlı değildir: değer kümesi
    /// {-1, 0, +1} (ADR-0003), `~` ise iki bitlik kodu tersler (ADR-0062)
    /// ve +1'in `01` kodundan küme dışındaki `10`'u (-2) yapar. Trit tutan
    /// dizi de öyledir: paketlenmiş vektörün `~`'si her elemanınkidir
    /// (ADR-0056). Struct ve enum `-` ile birlikte `synth_unary`'de
    /// reddedilir. Çağıranlar: sentez (işlenenin tipi) ve check kipindeki
    /// literal (`check_literal_bit_not`: literalin uyarlandığı tip).
    pub(super) fn bit_not_result(&mut self, ot: TypeId, span: Span) -> TypeId {
        if !self.holds_trit(ot) {
            return ot;
        }
        let shown = self.show(ot);
        let help = if matches!(self.types.ty(ot), Ty::Array { .. }) {
            let code = self.negate_each_trit(ot);
            lstr!(en: "negate each element with '-': {code}; '-' maps +1 to -1, 0 to 0 and -1 to +1";
                  tr: "her elemanı '-' ile çevirin: {code}; '-', +1'i -1'e, 0'ı 0'a, -1'i +1'e çevirir")
        } else {
            lstr!(en: "use '-' for ternary negation: write -t instead of ~t; '-' maps +1 to -1, 0 to 0 and -1 to +1";
                  tr: "üçlü olumsuzlama için '-' kullanın: ~t yerine -t yazın; '-', +1'i -1'e, 0'ı 0'a, -1'i +1'e çevirir")
        };
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E2003,
                lstr!(en: "operator '~' is not defined for '{shown}'"; tr: "'~' operatörü '{shown}' için tanımlı değil"),
                LabeledSpan::primary(
                    span,
                    lstr!(en: "'~' inverts the bits that encode a Trit, not its value"; tr: "'~' Trit'in değerini değil onu kodlayan bitleri tersler"),
                ),
                help,
            )
            .with_note(
                NoteKind::Reason,
                lstr!(en: "a Trit is -1, 0 or +1; inverting the bits that encode +1 gives a pattern that is none of the three values";
                      tr: "Trit -1, 0 ya da +1'dir; +1'i kodlayan bitleri terslemek bu üç değerden hiçbiri olmayan bir desen verir"),
            ),
        );
        self.types.error()
    }

    /// Trit dizisinin her Trit'ini `-` ile çeviren kod, dizinin gerçek
    /// uzunluklarıyla (`-` dizinin kendisinde tanımlı değil): `[Trit; 2]`
    /// için `for i in 0..2 { y[i] = -a[i] }`; iç içe dizide her boyut bir
    /// döngü (`i`, `j`, ...). `a` işlenen, `y` hedef yerine geçer.
    fn negate_each_trit(&self, ty: TypeId) -> String {
        let mut lens = Vec::new();
        let mut t = ty;
        while let Ty::Array { elem, len } = *self.types.ty(t) {
            lens.push(len);
            t = elem;
        }
        let vars: Vec<char> = (0..lens.len()).map(|d| (b'i' + d as u8) as char).collect();
        let index: String = vars.iter().map(|v| format!("[{v}]")).collect();
        let mut code = format!("y{index} = -a{index}");
        for (v, len) in vars.iter().zip(&lens).rev() {
            code = format!("for {v} in 0..{len} {{ {code} }}");
        }
        code
    }

    /// Tip bir Trit ya da (iç içe) Trit dizisi mi. `~` (ADR-0142) ve
    /// indeks (`reject_index_type`, ADR-0146) aynı kümeyi kullanır.
    pub(super) fn holds_trit(&self, ty: TypeId) -> bool {
        if let Ty::Array { elem, .. } = *self.types.ty(ty) {
            return self.holds_trit(elem);
        }
        matches!(self.types.ty(ty), Ty::Trit)
    }

    /// Check kipi (§4): tipini bağlamdan alan literal ağacındaki `~` (`~1`,
    /// `-(~1)`, `~1 | 0`; generic `~S` örnekte `~1`'dir) beklenen tipte
    /// çalışır: üretici onu o genişlikte yazar (Trit'te `~2'sd1` = `10`).
    /// Kural `bit_not_result`'tan, işlenen tipi literalin uyarlandığı tip.
    /// Literal uyarlanamıyorsa uyumsuzluğu atanabilirlik denetimi bildirir.
    pub(super) fn check_literal_bit_not(&mut self, expr: Idx<Expr>, expected: TypeId) {
        if !self.is_literal_adaptable(expected) {
            return;
        }
        if let Some(span) = self.literal_bit_not(expr) {
            self.bit_not_result(expected, span);
        }
    }

    /// Literal tipli (`IntLit`) alt ağaçtaki ilk `~`'nin konumu. Tekli ve
    /// ikili işlemlerin işlenenlerine iner; literal tipli olmayan bir
    /// işlenen (`t * ~1`'in `t`'si gibi) ağacın dışındadır.
    pub(super) fn literal_bit_not(&self, expr: Idx<Expr>) -> Option<Span> {
        let literal_typed = self
            .expr_types
            .get(&expr)
            .is_some_and(|&t| self.types.is_int_lit(t));
        if !literal_typed {
            return None;
        }
        let e = &self.ast.exprs[expr];
        match &e.kind {
            ExprKind::Unary {
                op: UnOp::BitNot, ..
            } => Some(e.span),
            ExprKind::Unary { operand, .. } => self.literal_bit_not(*operand),
            ExprKind::Binary { lhs, rhs, .. } => self
                .literal_bit_not(*lhs)
                .or_else(|| self.literal_bit_not(*rhs)),
            ExprKind::IntLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Path(_)
            | ExprKind::Index { .. }
            | ExprKind::Range { .. }
            | ExprKind::PartSelect { .. }
            | ExprKind::Field { .. }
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

    fn check_is_bool(&mut self, ty: TypeId, span: Span) {
        if self.types.is_error(ty) || matches!(self.types.ty(ty), Ty::Bool) {
            return;
        }
        let bool_ty = self.types.bool_ty();
        self.err_type_mismatch(bool_ty, ty, span);
    }

    /// §3.7 — koşullu ifade; literal dallar somut dala uyarlanır, kalan
    /// dallar aynı tipte olmalı (E2003, iki tip de mesajda gösterilir).
    fn synth_if(
        &mut self,
        select: Idx<Expr>,
        cond: Idx<Expr>,
        then_expr: Idx<Expr>,
        else_expr: Idx<Expr>,
        span: Span,
    ) -> TypeId {
        let bool_ty = self.types.bool_ty();
        self.check(cond, bool_ty);
        let then_ty = self.synth(then_expr);
        let else_ty = self.synth(else_expr);
        if self.types.is_error(then_ty) || self.types.is_error(else_ty) {
            return self.types.error();
        }
        match (
            self.types.is_int_lit(then_ty),
            self.types.is_int_lit(else_ty),
        ) {
            (true, true) => return then_ty,
            (true, false) => {
                self.check_operand(then_expr, else_ty);
                return else_ty;
            }
            (false, true) => {
                self.check_operand(else_expr, then_ty);
                return then_ty;
            }
            (false, false) => {}
        }
        if then_ty == else_ty {
            return then_ty;
        }
        // Esnek aralıklar kesişiyorsa ortak aralık dalların birleşimidir.
        if let IntMeet::Common { signed, lo, hi } = self.meet_int_ranges(then_ty, else_ty) {
            let ty = self.flex(signed, lo, hi);
            self.note_cut_arms(select, &[then_expr, else_expr], ty);
            return ty;
        }
        let t = self.show(then_ty);
        let e = self.show(else_ty);
        self.err_type_mismatch_msg(
            span,
            &lstr!(en: "if/else branches have different types: '{t}' and '{e}'"; tr: "if/else dalları farklı tipte: '{t}' ile '{e}'"),
            &lstr!(en: "make the branches the same type; convert with as if needed"; tr: "dalları aynı tipe getirin; gerekirse as ile dönüştürün"),
        );
        self.types.error()
    }

    /// ADR-0083 Karar 2 — sentez kipinde `match` ifadesi `if`'in kuralını
    /// izler: literal kollar somut kola uyarlanır, somut kollar aynı tipte
    /// olmalı (esnek aralıklar kesişiyorsa ortak aralık), yoksa E2003.
    fn synth_match(
        &mut self,
        select: Idx<Expr>,
        scrutinee: Idx<Expr>,
        arms: &[MatchArm],
        span: Span,
    ) -> TypeId {
        let bodies = self.match_expr_head(scrutinee, arms, span);
        let tys: Vec<TypeId> = bodies.iter().map(|&b| self.synth(b)).collect();
        if tys.is_empty() || tys.iter().any(|&t| self.types.is_error(t)) {
            return self.types.error();
        }
        let concrete: Vec<TypeId> = tys
            .iter()
            .copied()
            .filter(|&t| !self.types.is_int_lit(t))
            .collect();
        let Some(&first) = concrete.first() else {
            return tys[0]; // hepsi tipsiz literal: `if` gibi (W2012 atamada)
        };
        let mut result = first;
        for &t in &concrete[1..] {
            if t == result {
                continue;
            }
            if let IntMeet::Common { signed, lo, hi } = self.meet_int_ranges(result, t) {
                result = self.flex(signed, lo, hi);
                continue;
            }
            let (a, b) = (self.show(result), self.show(t));
            self.err_type_mismatch_msg(
                span,
                &lstr!(en: "match arms have different types: '{a}' and '{b}'"; tr: "match kolları farklı tipte: '{a}' ile '{b}'"),
                &lstr!(en: "make the arms the same type; convert with as if needed"; tr: "kolları aynı tipe getirin; gerekirse as ile dönüştürün"),
            );
            return self.types.error();
        }
        for (&b, &t) in bodies.iter().zip(&tys) {
            if self.types.is_int_lit(t) {
                self.check_operand(b, result);
            }
        }
        self.note_cut_arms(select, &bodies, result);
        result
    }

    /// Match ifadesinin ortak başı (sentez ve check kipi): sınanan,
    /// desenler ve kapsayıcılık (deyimle aynı, ADR-0083 Karar 3),
    /// muhafızlar `bool`. Kol gövdelerini döndürür.
    pub(super) fn match_expr_head(
        &mut self,
        scrutinee: Idx<Expr>,
        arms: &[MatchArm],
        span: Span,
    ) -> Vec<Idx<Expr>> {
        let divisions = self.literal_divisions.len();
        let scrut_ty = self.synth(scrutinee);
        self.report_literal_divisions(divisions);
        self.check_natural_region(scrutinee);
        self.check_match_patterns(span, scrutinee, scrut_ty, arms, true);
        let bool_ty = self.types.bool_ty();
        let mut bodies = Vec::with_capacity(arms.len());
        for arm in arms {
            if let Some(guard) = arm.guard {
                self.check(guard, bool_ty);
            }
            match arm.body {
                volt_ast::MatchArmBody::Expr(e) => bodies.push(e),
                // Gramer ifade kolunda blok gövdesine izin vermez (E0001).
                volt_ast::MatchArmBody::Block(b) => self.check_block(b),
            }
        }
        bodies
    }

    fn synth_struct_lit(&mut self, expr: Idx<Expr>, fields: &[FieldInit], span: Span) -> TypeId {
        let ast = self.ast;
        let Some(&def) = self.res.resolutions.get(&expr) else {
            return self.types.error();
        };
        if self.res.def_kind(def) != DefKind::Struct {
            return self.types.error();
        }
        if let Some(&item_idx) = self.res.item_of_def.get(&def) {
            if let ItemKind::Struct(s) = &ast.items_arena[item_idx].kind {
                if !s.is_port {
                    self.check_struct_lit_fields(s, fields, span);
                }
                for init in fields {
                    let value = init.value;
                    if let Some(f) = s.fields.iter().find(|f| f.name.text == init.name.text) {
                        let ty = self.resolve_type_ref(f.ty);
                        self.check(value, ty);
                    } else {
                        self.synth(value);
                    }
                }
            }
        }
        self.types.intern(Ty::Struct(StructId(def.0)))
    }

    fn suffix_ty(&mut self, suffix: IntSuffix) -> TypeId {
        let ty = match suffix {
            IntSuffix::U8 => Ty::UInt { width: 8 },
            IntSuffix::U16 => Ty::UInt { width: 16 },
            IntSuffix::U32 => Ty::UInt { width: 32 },
            IntSuffix::U64 => Ty::UInt { width: 64 },
            IntSuffix::I8 => Ty::SInt { width: 8 },
            IntSuffix::I16 => Ty::SInt { width: 16 },
            IntSuffix::I32 => Ty::SInt { width: 32 },
            IntSuffix::I64 => Ty::SInt { width: 64 },
        };
        self.types.intern(ty)
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::{codes, def_ty};

    fn module(body: &str) -> String {
        format!(
            "module M {{\n    in  a : u8\n    in  s : i8\n    in  f : bool\n    out y : u8\n\n{body}\n    y = a\n}}\n"
        )
    }

    #[test]
    fn suffixed_literal_has_its_own_type() {
        assert_eq!(def_ty(&module("    let _x = 42u16"), "_x"), "u16");
    }

    #[test]
    fn path_takes_the_declared_type() {
        assert_eq!(def_ty(&module("    let _x = a"), "_x"), "u8");
    }

    #[test]
    fn negation_widens_signed_and_rejects_unsigned() {
        assert_eq!(def_ty(&module("    let _n = -s"), "_n"), "i9");
        assert!(codes(&module("    let _n = -a")).contains(&"E2002"));
    }

    #[test]
    fn if_expression_adapts_literal_branch_and_rejects_mixed_branches() {
        assert_eq!(
            def_ty(&module("    let _i = if f { a } else { 0 }"), "_i"),
            "u8"
        );
        assert!(codes(&module("    let _i = if f { a } else { f }")).contains(&"E2003"));
    }
}
