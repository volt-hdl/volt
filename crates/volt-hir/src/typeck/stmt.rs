//! Deyim seviyesi kontrol (type-inference.md §6): modül gövdesi,
//! reg/let/wire bildirimleri, bloklar ve atamalar. Atamalar sürücü
//! tablosuna (§11.1) buradan kaydedilir; analiz `crate::drivers`'tadır.

use volt_ast::{
    Block, BlockStmt, ElseBranch, Expr, ExprKind, ForStmt, Idx, IfStmt, LValue, LValueSuffix,
    LetDecl, MatchArm, MatchArmBody, ModuleDecl, Port, PortDir, RegDecl, Stmt, StmtKind,
};
use volt_diagnostics::{lstr, Applicability, ErrorCode, Suggestion};
use volt_span::Span;

use super::block_for::per_value;
use super::TypeChecker;
use crate::drivers::{Coverage, DriverKind};
use crate::resolve::{DefId, DefKind};
use crate::ty::{Ty, TypeId};

impl TypeChecker<'_, '_> {
    pub(super) fn check_module(&mut self, m: &ModuleDecl) {
        // Port tipleri `run`'ın ön geçişinde kaydedildi (`type_ports`).
        for p in &m.ports {
            // Giriş portunu üst modül sürer (ADR-0073): içeride atanırsa E4001.
            if p.direction == PortDir::In {
                if let Some(&def) = self.res.decl_spans.get(&p.name.span) {
                    let group = self.new_group();
                    self.drivers
                        .record_kind(def, p.span, group, DriverKind::ParentInput);
                }
            }
        }
        self.collect_out_ports(m);
        self.trit_params_used.clear();
        for &stmt in &m.body {
            self.check_stmt(stmt);
        }
        // Kontratlar gövdeden SONRA: register/let tipleri artık kayıtlı.
        for c in &m.contracts {
            self.check_contract(c);
        }
        self.check_trit_args(m);
        let mut diags = Vec::new();
        self.drivers
            .check_undriven_outputs(m, self.res, &self.ast.generate, &mut diags);
        self.diagnostics.extend(diags);
    }

    /// Modül ve extern portlarını tipler; gövde denetiminden önce bütün
    /// birim için koşar (`run`). Domain çıkarımı saat portlarını (extern
    /// dahil, ADR-0047) `Ty::Clock` üzerinden tanır.
    pub(super) fn type_ports(&mut self, ports: &[Port]) {
        for p in ports {
            let ty = self.resolve_type_ref(p.ty);
            self.record_def_type(&p.name, ty);
        }
    }

    fn check_stmt(&mut self, stmt_idx: Idx<Stmt>) {
        let ast = self.ast;
        match &ast.stmts[stmt_idx].kind {
            StmtKind::Reg(r) => self.handle_reg(r),
            StmtKind::Let(l) => self.handle_let(l),
            StmtKind::Wire(w) => {
                let ty = self.resolve_type_ref(w.ty);
                self.record_def_type(&w.name, ty);
            }
            StmtKind::Instance(inst) => self.handle_instance(inst),
            StmtKind::On(on) => self.check_driver_block(on.body),
            StmtKind::Comb(block) => self.check_driver_block(*block),
            StmtKind::Assign(a) => self.check_assign(&a.lhs, a.rhs),
            StmtKind::For(f) => self.check_for(f),
            StmtKind::Expr(e) => {
                self.synth(*e);
            }
            StmtKind::Error => {}
        }
    }

    /// on/comb bloğu kendi sürücü grubunda denetlenir (§11.1).
    fn check_driver_block(&mut self, block: Idx<Block>) {
        let group = self.new_group();
        let prev = self.current_group.replace(group);
        self.check_block(block);
        self.current_group = prev;
    }

    /// §6: `reg` tipi ya bildirilir ya init'ten çıkarılır; salt literal
    /// init belirsizdir (E2012).
    fn handle_reg(&mut self, r: &RegDecl) {
        let ty = match r.ty {
            Some(t) => {
                let ty = self.resolve_type_ref(t);
                self.check(r.init, ty);
                ty
            }
            None => {
                let inferred = self.synth(r.init);
                self.report_literal_divisions(0);
                if self.types.is_int_lit(inferred) {
                    self.error(
                        ErrorCode::E2012,
                        r.name.span,
                        lstr!(en: "cannot determine register type"; tr: "register tipi belirlenemiyor"),
                        lstr!(en: "type of literal initializer is ambiguous"; tr: "literal başlangıç tipi belirsiz"),
                        lstr!(en: "write the type as reg {} : u8 = ...", r.name.text; tr: "reg {} : u8 = ... şeklinde tip yazın", r.name.text),
                    );
                    self.types.error()
                } else {
                    // Register depolaması somut genişlik ister — esnek
                    // aritmetik sonucu doğal genişliğe sabitlenir.
                    self.check_natural_region(r.init);
                    self.types.concrete(inferred)
                }
            }
        };
        self.check_reset_value(r, ty);
        self.record_def_type(&r.name, ty);
    }

    /// §6: `let` tipi bildirilmişse check, değilse synth; soneksiz
    /// literal i32 varsayılır (W2012).
    pub(super) fn handle_let(&mut self, l: &LetDecl) {
        let ty = match l.ty {
            Some(t) => {
                let ty = self.resolve_type_ref(t);
                self.check(l.value, ty);
                ty
            }
            None => {
                let ty = self.synth(l.value);
                self.report_literal_divisions(0);
                if self.types.is_int_lit(ty) {
                    let i32_ty = self.types.intern(Ty::SInt { width: 32 });
                    // Varsayılan i32'ye sığmayan literal, açık tipli `let`
                    // gibi E2010'dur; i32 varsayımı söylenmez (#80).
                    let before = self.diagnostics.len();
                    self.check(l.value, i32_ty);
                    let fits = self.diagnostics.len() == before;
                    if fits {
                        self.warn_untyped_literal_let(l);
                    }
                    i32_ty
                } else {
                    self.check_natural_region(l.value);
                    ty
                }
            }
        };
        self.record_def_type(&l.name, ty);
        self.record_let_driver(l);
    }

    /// W2012 ve önerisi: tipsiz literal `let` i32 sayılır (§6).
    fn warn_untyped_literal_let(&mut self, l: &LetDecl) {
        self.warning(
            ErrorCode::W2012,
            l.name.span,
            lstr!(en: "type not specified, i32 assumed"; tr: "tip belirtilmedi, i32 varsayıldı"),
            lstr!(en: "literal type could not be resolved from context"; tr: "literal tipi bağlamdan çözülemedi"),
            // Ad çözüme yazılmaz: `for` açılımında bağlama
            // yeniden adlandırılır (`t_0`) ve kullanıcının
            // yazmadığı ad sızardı (ADR-0070 §3.3).
            lstr!(en: "write the type explicitly after the name, e.g. let x : i32 = ..."; tr: "tipi adın ardına açıkça yazın, ör. let x : i32 = ..."),
        );
        // ADR-0091: varsayılan tipi yazmak anlamı korur.
        // suggestion: w2012_untyped_let
        self.suggest_last(Suggestion::replace(
            Span {
                start: l.name.span.end,
                ..l.name.span
            },
            " : i32".to_string(),
            Applicability::MachineApplicable,
        ));
    }

    fn record_let_driver(&mut self, l: &LetDecl) {
        // Başlangıç değeri `let`in sürücüsüdür (ADR-0073): sonradan
        // yapılan atama ikinci sürücüdür.
        if let Some(&def) = self.res.decl_spans.get(&l.name.span) {
            // fn gövdesinin `let`'i sinyal değildir (ADR-0081).
            // Yineleme başına denetimde (ADR-0172) ilk yineleme kaydeder:
            // tanım her yinelemede aynıdır.
            if self.res.def_kind(def) == DefKind::LocalBinding
                && !self.in_fn
                && !self.repeat_iteration
            {
                // Kendi grubunda: blok `let`'i de bir değerin adıdır, aynı
                // bloktaki atama ikinci sürücüdür (E4001, ADR-0083 Karar 6).
                let group = self.new_group();
                self.drivers
                    .record_kind(def, l.name.span, group, DriverKind::LetInit);
            }
        }
    }

    fn check_for(&mut self, f: &ForStmt) {
        let (var, range) = self.for_bounds(f);
        // Blok içi döngü açılır: `arr[i]` hedefi [start, end) elemanlarını
        // sürer (ADR-0073 §3). Sınırı sabit olmayan döngü kaydedilmez.
        let bounds = range.and_then(|(s, e)| u32::try_from(s).ok().zip(u32::try_from(e).ok()));
        if let (Some(var), Some(bounds)) = (var, bounds) {
            self.loop_bounds.insert(var, bounds);
        }
        // Kümenin başı (ADR-0174): yineleme sayısı bilinen ilk döngü, gövde
        // denetlenmeden önce kümenin bileşim sayısını sayar. Bütçeyi aşan
        // küme E2027 alır, gövdesi değerlerle denetlenmez; bütçenin içindeki
        // kümenin iç döngüleri yeniden saymaz.
        let counted = range.filter(|&(s, e)| s < e);
        match counted {
            Some((s, e)) if !self.in_nest && !self.rejected_nest => {
                if let Some(over) = self.nest_over_budget(f, var, s, e) {
                    self.reject_nest(f, &over);
                } else {
                    self.in_nest = true;
                    self.check_for_body(f, var, range);
                    self.in_nest = false;
                }
            }
            _ => self.check_for_body(f, var, range),
        }
        if let Some(var) = var {
            self.loop_bounds.remove(&var);
        }
    }

    /// Gövde her yineleme değeri için denetlenir (ADR-0172): değişken o
    /// yinelemede soneksiz bir literaldir (const-eval.md §8, sv-mapping
    /// §16), değerini okuyan kurallar (E2024, E2006, W2013, E2008) modül
    /// düzeyi `for`'daki gibi çalışır. Boş döngü, sınırı sabit olmayan ya
    /// da açma sınırını aşan döngü (E2021, E2027: üretici bildirir) bir kez,
    /// değersiz denetlenir; reddedilen kümedeki döngü de (ADR-0174).
    fn check_for_body(&mut self, f: &ForStmt, var: Option<DefId>, range: Option<(i128, i128)>) {
        match (var, range) {
            (Some(var), Some((s, e))) if per_value(s, e) && !self.rejected_nest => {
                self.check_for_each_value(f, var, s, e);
            }
            _ => self.check_block(f.body),
        }
    }

    /// Blok içi `for`'un değişkeni ve sabit `[start, end)` sınırı
    /// (`start <= end`). Sınırlar sentezlenir, değişken derleme zamanı
    /// tamsayısıdır (const-eval.md §8). Kümenin ön sayımı da sınırları
    /// buradan alır (ADR-0174): iki yol aynı döngüleri yineleme başına
    /// denetlenecek sayar.
    pub(super) fn for_bounds(&mut self, f: &ForStmt) -> (Option<DefId>, Option<(i128, i128)>) {
        self.synth(f.start);
        self.synth(f.end);
        let ty = self.types.int_lit();
        self.record_def_type(&f.var, ty);
        let var = self.res.decl_spans.get(&f.var.span).copied();
        let range = match (self.try_const_eval(f.start), self.try_const_eval(f.end)) {
            (Some(s), Some(e)) if s <= e => Some((s, e)),
            _ => None,
        };
        (var, range)
    }

    pub(super) fn check_block(&mut self, block_idx: Idx<Block>) {
        let ast = self.ast;
        let block = &ast.blocks[block_idx];
        for stmt in &block.stmts {
            self.check_block_stmt(stmt);
        }
        if let Some(tail) = block.tail {
            self.synth(tail);
        }
    }

    fn check_block_stmt(&mut self, stmt: &BlockStmt) {
        match stmt {
            BlockStmt::NonBlockAssign { lhs, rhs, .. } => {
                self.check_assign(lhs, *rhs);
                self.check_output_nonblocking(lhs, *rhs);
            }
            BlockStmt::BlockAssign { lhs, rhs, .. } => self.check_assign(lhs, *rhs),
            BlockStmt::If(if_stmt) => self.check_if(if_stmt),
            BlockStmt::Match(m) => self.check_match_stmt(m),
            BlockStmt::Let(l) => self.handle_let(l),
            BlockStmt::For(f) => self.check_for(f),
            BlockStmt::Error => {}
        }
    }

    fn check_if(&mut self, if_stmt: &IfStmt) {
        let bool_ty = self.types.bool_ty();
        self.check(if_stmt.cond, bool_ty);
        self.check_block(if_stmt.then_block);
        match &if_stmt.else_branch {
            Some(ElseBranch::Block(b)) => self.check_block(*b),
            Some(ElseBranch::If(nested)) => self.check_if(nested),
            None => {}
        }
    }

    pub(super) fn check_arm(&mut self, arm: &MatchArm) {
        if let Some(guard) = arm.guard {
            let bool_ty = self.types.bool_ty();
            self.check(guard, bool_ty);
        }
        match &arm.body {
            MatchArmBody::Block(b) => self.check_block(*b),
            MatchArmBody::Expr(e) => {
                self.synth(*e);
            }
        }
    }

    // ═══ Atama ve sürücü kaydı (§6, §11) ══════════════════════════

    fn check_assign(&mut self, lhs: &LValue, rhs: Idx<Expr>) {
        if self.reject_target_without_signal(lhs, rhs) {
            return;
        }
        let (target, lhs_ty, bits) = self.lvalue_type(lhs);
        self.check(rhs, lhs_ty);
        let Some(def) = target else { return };
        // Örneğin portunu örneğin kendisi sürer, girişi literalde bağlanır:
        // atama E4011 (#378). Kullanıcı modülü ve yerleşik primitif için tek
        // yer; önce yalnız SV üreticisi kullanıcı örneğini reddediyordu.
        if matches!(self.res.def_kind(def), DefKind::Instance) {
            self.instance_port_assigned(def, lhs);
            return;
        }
        // Donanımda olmayan atama sürücü değildir (§11.1, #328).
        if self.in_dead_arm {
            return;
        }
        if !matches!(
            self.res.def_kind(def),
            DefKind::Port { .. } | DefKind::Register | DefKind::Wire | DefKind::LocalBinding
        ) {
            return;
        }
        let group = match self.current_group {
            Some(g) => g,
            None => self.new_group(),
        };
        let partial = !lhs.suffixes.is_empty();
        let bits = bits.filter(|_| partial);
        if partial {
            self.note_coverage(def);
        }
        match self.field_path(def, lhs) {
            Some(field) => self.drivers.record_field(def, lhs.span, group, bits, field),
            None => self.drivers.record(def, lhs.span, group, partial, bits),
        }
    }

    /// Struct hedefinin baştaki alan zinciri (`p.i.x[1]` → `i.x`).
    fn field_path(&mut self, def: DefId, lhs: &LValue) -> Option<String> {
        let ty = self.def_type(def);
        if !matches!(self.types.ty(ty), Ty::Struct(_)) {
            return None;
        }
        let fields: Vec<&str> = lhs
            .suffixes
            .iter()
            .map_while(|s| {
                if let LValueSuffix::Field(n) = s {
                    Some(n.text.as_str())
                } else {
                    None
                }
            })
            .collect();
        (!fields.is_empty()).then(|| fields.join("."))
    }

    /// E4012 için kısmen sürülen sinyalin genişliği ve (struct ise)
    /// yaprakları — bir kez.
    fn note_coverage(&mut self, def: DefId) {
        if self.coverage.contains_key(&def) {
            return;
        }
        let ty = self.def_type(def);
        // Struct ve bundle (`struct port`) yapraklarıyla: genişlik düzenin
        // `W`'si (ADR-0077). Bundle tek sinyal değildir, `bit_width`'i
        // yoktur; alanları yine kısmi sürülür. Diğer tipler tek kaynaktan
        // (#419).
        let (width, leaves) = if let Ty::Struct(sid) = self.types.ty(ty).clone() {
            let Some(l) = self.struct_layout(sid) else {
                return;
            };
            let leaves = l
                .leaves
                .iter()
                .map(|leaf| (leaf.dotted(), leaf.lsb, leaf.width))
                .collect();
            (l.width, Some(leaves))
        } else {
            let Some(width) = self.types.bit_width(ty) else {
                return;
            };
            (width, None)
        };
        self.coverage.insert(def, Coverage { width, leaves });
    }

    /// Hedef tanım, hedef tipi ve sürülen bit aralığı `[lo, hi)`
    /// (ADR-0073; derleme zamanında bilinmiyorsa `None` = bütün sinyal).
    fn lvalue_type(&mut self, lv: &LValue) -> (Option<DefId>, TypeId, Option<(u32, u32)>) {
        let def = self.res.use_spans.get(&lv.base.span).copied();
        let mut ty = match def {
            Some(d) => self.def_type(d),
            None => self.types.error(),
        };
        // Taban sinyal bit 0'dan başlar; sonekler aralığı daraltır.
        let mut bits = Some((0, u32::MAX));
        for suffix in &lv.suffixes {
            bits = bits.and_then(|(lo, _)| self.suffix_bits(ty, suffix, lo));
            ty = match suffix {
                LValueSuffix::Index(e) => {
                    self.synth(*e);
                    self.index_result(ty, *e, lv.span)
                }
                LValueSuffix::Range { hi, lo } => {
                    self.synth(*hi);
                    self.synth(*lo);
                    self.range_result(ty, *hi, *lo, lv.span)
                }
                LValueSuffix::PartSelect {
                    start,
                    width,
                    ascending,
                } => {
                    self.synth(*start);
                    self.synth(*width);
                    self.part_select_result(ty, *start, *width, *ascending, lv.span)
                }
                LValueSuffix::Field(name) => self.field_result(ty, name, lv.span),
            };
        }
        (def, ty, bits)
    }

    /// Bir lvalue sonekinin `ty` içinde seçtiği bit aralığı; `lo` tabanın
    /// başlangıç bitidir. Sabit olmayan indeks/aralık `None` verir.
    fn suffix_bits(&mut self, ty: TypeId, suffix: &LValueSuffix, lo: u32) -> Option<(u32, u32)> {
        let konst = |this: &mut Self, e: Idx<Expr>| {
            this.try_const_eval(e).and_then(|v| u32::try_from(v).ok())
        };
        let (start, width) = match suffix {
            LValueSuffix::Index(e) => {
                // Sabit indeks tek eleman; çıplak döngü değişkeni döngü
                // aralığındaki elemanların birleşimi.
                let (first, count) = match konst(self, *e) {
                    Some(i) => (i, 1),
                    None => {
                        let (start, end) = self.loop_var_bounds(*e)?;
                        (start, end - start)
                    }
                };
                let w = match *self.types.ty(ty) {
                    Ty::Array { elem, .. } => self.types.bit_width(elem)?,
                    // Dizi olmayan tabanda indeks tek bit seçer.
                    Ty::Bool
                    | Ty::UInt { .. }
                    | Ty::SInt { .. }
                    | Ty::Bits { .. }
                    | Ty::Trit
                    | Ty::Clock
                    | Ty::Reset { .. }
                    | Ty::Tuple(_)
                    | Ty::Struct(_)
                    | Ty::Enum(_)
                    | Ty::Instance(_)
                    | Ty::Builtin { .. }
                    | Ty::Delayed { .. }
                    | Ty::IntLit
                    | Ty::UIntFlex { .. }
                    | Ty::SIntFlex { .. }
                    | Ty::Error => 1,
                };
                (first.checked_mul(w)?, count.checked_mul(w)?)
            }
            LValueSuffix::Range { hi, lo } => {
                let (h, l) = (konst(self, *hi)?, konst(self, *lo)?);
                (l, h.checked_sub(l)?.checked_add(1)?)
            }
            LValueSuffix::PartSelect {
                start,
                width,
                ascending,
            } => {
                let (s, w) = (konst(self, *start)?, konst(self, *width)?);
                let s = if *ascending {
                    s
                } else {
                    s.checked_add(1)?.checked_sub(w)?
                };
                (s, w)
            }
            // Struct alanı ortak düzenle (ADR-0077 Karar 3: ilk alan MSB).
            LValueSuffix::Field(name) => {
                let Ty::Struct(sid) = self.types.ty(ty).clone() else {
                    return None;
                };
                self.struct_layout(sid)?
                    .field_bits(std::slice::from_ref(&name.text))?
            }
        };
        let begin = lo.checked_add(start)?;
        Some((begin, begin.checked_add(width)?))
    }

    /// İfade, sınırları sabit bir blok içi döngünün değişkeniyse `[start, end)`.
    pub(super) fn loop_var_bounds(&self, e: Idx<Expr>) -> Option<(u32, u32)> {
        let (start, end) = self.loop_var_range(e)?;
        u32::try_from(start).ok().zip(u32::try_from(end).ok())
    }

    /// İfade blok içi bir döngünün değişkeniyse değer aralığı `[start, end)`:
    /// gövde yineleme başına denetleniyorsa o yinelemenin değeri (`[v, v + 1)`,
    /// ADR-0172), değilse sınırları.
    pub(super) fn loop_var_range(&self, e: Idx<Expr>) -> Option<(i128, i128)> {
        let def = self.path_def(e)?;
        if let Some(&v) = self.loop_values.get(&def) {
            return Some((v, v + 1));
        }
        let &(start, end) = self.loop_bounds.get(&def)?;
        Some((i128::from(start), i128::from(end)))
    }

    /// İfade tek parçalı bir yolsa adlandırdığı tanım.
    fn path_def(&self, e: Idx<Expr>) -> Option<DefId> {
        let ExprKind::Path(path) = &self.ast.exprs[e].kind else {
            return None;
        };
        let [seg] = path.segments.as_slice() else {
            return None;
        };
        self.res.use_spans.get(&seg.span).copied()
    }

    pub(super) fn new_group(&mut self) -> u32 {
        self.next_group += 1;
        self.next_group
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::{codes, def_ty};

    #[test]
    fn register_type_comes_from_annotation_or_initializer() {
        let src = "module M {\n    in  clk : clock\n    in  a : u8\n    out y : u8\n\n    reg r : u8 = 0\n    reg q = a\n\n    on clk {\n        r <= a\n        q <= a\n    }\n    y = r\n}\n";
        assert_eq!(def_ty(src, "r"), "u8");
        assert_eq!(def_ty(src, "q"), "u8");
    }

    #[test]
    fn bare_literal_register_is_ambiguous_e2012() {
        let src = "module M {\n    in  clk : clock\n    out y : u8\n\n    reg r = 0\n\n    on clk { r <= r }\n    y = 0\n}\n";
        assert!(codes(src).contains(&"E2012"));
    }

    #[test]
    fn bare_literal_let_defaults_to_i32_with_w2012() {
        let src = "module M {\n    in  a : u8\n    out y : u8\n\n    let _x = 42\n\n    y = a\n}\n";
        assert!(codes(src).contains(&"W2012"));
        assert_eq!(def_ty(src, "_x"), "i32");
    }

    #[test]
    fn assignment_checks_rhs_against_target_and_if_condition_is_bool() {
        let narrow = "module M {\n    in  a : u16\n    out y : u8\n\n    y = a\n}\n";
        assert!(codes(narrow).contains(&"E2001"));
        let cond = "module M {\n    in  a : u8\n    out y : u8\n\n    comb {\n        if a { y = a } else { y = 0 }\n    }\n}\n";
        assert!(codes(cond).contains(&"E2003"));
    }

    #[test]
    fn assignments_in_two_blocks_are_recorded_as_separate_drivers() {
        let src = "module M {\n    in  a : u8\n    out y : u8\n\n    comb { y = a }\n    comb { y = a }\n}\n";
        assert!(codes(src).contains(&"E4001"));
    }
}
