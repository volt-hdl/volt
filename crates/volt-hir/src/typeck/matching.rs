//! `match` deyimi desen tiplemesi ve enum kapsayıcılığı (ADR-0074 Karar 4).
//!
//! Sınanan enum ise desenler aynı enum'un varyantları olmalıdır (E2003);
//! muhafızsız kollar bütün varyantları adlandırıyorsa `_` isteğe bağlıdır,
//! eksik varyant `_`'sız E0014'tür (mesaj eksikleri listeler), aynı
//! varyantı ikinci kez adlandıran kol erişilemezdir (W2014).
//!
//! İki sınananda da ilk muhafızsız joker koldan sonraki her kol
//! erişilemezdir (W2014, sv-mapping.md §19.1, #216): ilk eşleşen kol
//! kazanır. Kural `volt_ast::match_cover::dead_arms`'ta (tek yer); sv-emit
//! aynı kolları yazmaz. Bulunan ölü kollar `TypeckResult::dead_arms`'a
//! yazılır: sürücü analizi ve donanımı inceleyen öteki analizler onların
//! içine girmez (#328, #331, #332).
//!
//! Sayısal sınananda kural değişmez (ADR-0032): E0014 parser'da tipsiz
//! verilir; önceki kolların literal değerlerini yineleyen kol enum'daki
//! gibi erişilemezdir (W2014, ADR-0075). Parser, muhafızsız kollarından
//! biri yol deseni olan `_`'sız `match`'lerde E0014'ü buraya erteler; sınanan enum değilse (yol deseni
//! + sayısal sınanan) desen E2003 alır ve parser'ın E0014'ü aynen verilir.

use volt_ast::bit_width::Scalar;
use volt_ast::match_cover::{ArmCover, Leaf, Unreachable};
use volt_ast::{Expr, ExprKind, Idx, MatchArm, MatchStmt, Pattern, PatternKind};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};
use volt_span::Span;

use super::reset_binding::ResetRead;
use super::width::{uint_fits, uint_max};
use super::TypeChecker;
use crate::resolve::{DefId, DefKind};
use crate::ty::{EnumId, Ty, TypeId};

impl TypeChecker<'_, '_> {
    pub(super) fn check_match_stmt(&mut self, m: &MatchStmt) {
        let scrut_ty = self.synth(m.scrutinee);
        self.report_literal_divisions(0);
        self.check_natural_region(m.scrutinee);
        let dead = self.check_match_patterns(m.span, m.scrutinee, scrut_ty, &m.arms, false);
        // Tasarıma yazılmayan kol (sv-mapping.md §19.1): kol tip denetimi
        // görür, atamaları sürücü sayılmaz (#328, #331). Ölü kolun içindeki
        // her şey de ölüdür (iç içe `match`).
        let outer = self.in_dead_arm;
        for (arm, dead) in m.arms.iter().zip(dead) {
            self.in_dead_arm = outer || dead;
            self.check_arm(arm);
        }
        self.in_dead_arm = outer;
    }

    /// Desen tipleri, kapsayıcılık ve erişilemez kollar — deyim ve ifade
    /// `match`'inde aynı kural (ADR-0083 Karar 1, 3). `is_expr` yalnız
    /// tanı metnini seçer. Kol başına "tasarıma yazılmıyor" döner; ölü
    /// kollar `dead_arms`'a da yazılır. Reset tipli sınanan E2003'tür
    /// (ADR-0065 R3, #356); desen denetimi yine de sürer.
    pub(super) fn check_match_patterns(
        &mut self,
        span: Span,
        scrutinee: Idx<Expr>,
        scrut_ty: TypeId,
        arms: &[MatchArm],
        is_expr: bool,
    ) -> Vec<bool> {
        self.reject_reset_as_data(scrutinee, scrut_ty, ResetRead::MatchScrutinee);
        let dead = match *self.types.ty(scrut_ty) {
            Ty::Enum(e) => self.check_enum_match(span, arms, e, is_expr),
            Ty::Bool
            | Ty::UInt { .. }
            | Ty::SInt { .. }
            | Ty::Bits { .. }
            | Ty::Trit
            | Ty::Clock
            | Ty::Reset { .. }
            | Ty::Array { .. }
            | Ty::Tuple(_)
            | Ty::Struct(_)
            | Ty::Instance(_)
            | Ty::Builtin { .. }
            | Ty::Delayed { .. }
            | Ty::IntLit
            | Ty::UIntFlex { .. }
            | Ty::SIntFlex { .. }
            | Ty::Error => self.check_value_match(span, arms, scrut_ty, is_expr),
        };
        for (arm, &dead) in arms.iter().zip(&dead) {
            if dead {
                self.dead_arms.insert(arm.pattern);
            }
        }
        dead
    }

    /// W2014: tasarıma yazılmayan her kol, nedeniyle; `enum_name` kapsanan
    /// kolun metnini seçer (sayı ya da enum varyantı).
    fn warn_dead_arms(
        &mut self,
        arms: &[MatchArm],
        dead: &[Option<Unreachable>],
        enum_name: Option<&str>,
    ) {
        for (arm, why) in arms.iter().zip(dead) {
            match why {
                Some(Unreachable::AfterCatchAll) => self.warn_after_catch_all(arm),
                Some(Unreachable::Covered) => {
                    let span = self.ast.patterns[arm.pattern].span;
                    match enum_name {
                        None => self.warning(
                            ErrorCode::W2014,
                            span,
                            lstr!(en: "unreachable arm: an earlier arm already covers this value"; tr: "erişilemez kol: bu değeri önceki bir kol zaten kapsıyor"),
                            lstr!(en: "never taken"; tr: "hiç seçilmez"),
                            lstr!(en: "merge the arm into the earlier one or write the value it was meant for"; tr: "kolu öncekiyle birleştirin ya da kastettiği değeri yazın"),
                        ),
                        Some(enum_name) => self.warning(
                            ErrorCode::W2014,
                            span,
                            lstr!(en: "unreachable arm: an earlier arm already covers this variant of '{enum_name}'"; tr: "erişilemez kol: '{enum_name}' enum'unun bu varyantını önceki bir kol zaten kapsıyor"),
                            lstr!(en: "never taken"; tr: "hiç seçilmez"),
                            lstr!(en: "merge the arm into the earlier one or name the variant it was meant for"; tr: "kolu öncekiyle birleştirin ya da kastettiği varyantı yazın"),
                        ),
                    }
                }
                None => {}
            }
        }
    }

    /// Sayısal (enum olmayan) sınanan: yol desenleri E2003; parser'ın
    /// ertelediği E0014 aynen.
    fn check_value_match(
        &mut self,
        span: Span,
        arms: &[MatchArm],
        scrut_ty: TypeId,
        is_expr: bool,
    ) -> Vec<bool> {
        let mut deferred = false;
        let mut has_wildcard = false;
        let dead = self.value_dead_arms(arms);
        self.warn_dead_arms(arms, &dead, None);
        for arm in arms {
            let mut paths = Vec::new();
            let wild = self.collect_paths(arm.pattern, &mut paths);
            if arm.guard.is_none() {
                has_wildcard |= wild;
                deferred |= !paths.is_empty();
            }
            if self.types.is_error(scrut_ty) {
                continue;
            }
            self.check_value_pattern(arm.pattern, scrut_ty);
            for (span, def) in paths {
                let Some(def) = def else { continue };
                if let DefKind::EnumVariant { parent } = self.res.def_kind(def) {
                    let found = self.enum_name(EnumId(parent.0));
                    let expected = self.show(scrut_ty);
                    self.err_type_mismatch_msg(
                        span,
                        &lstr!(en: "pattern of enum '{found}' cannot match a value of type '{expected}'"; tr: "'{found}' enum'unun deseni '{expected}' tipinde bir değerle eşleşemez"),
                        &lstr!(en: "match on a value of type '{found}', or use integer literal patterns"; tr: "'{found}' tipinde bir değer üzerinde match yazın ya da tamsayı literal desenleri kullanın"),
                    );
                }
            }
        }
        if deferred && !has_wildcard {
            self.diagnostics
                .push(numeric_missing_wildcard(span, is_expr));
        }
        dead.iter().map(Option::is_some).collect()
    }

    /// Sayısal sınananda değer deseni `x == P` gibi tiplenir (ADR-0085):
    /// literal sınananın tipine sığmalı (E2010 — `u8` üzerinde `300`
    /// SV'de `8'd300` = 44 olurdu), `const` adı sınanana atanabilir olmalı
    /// (E2001/E2002), enum tipli `const` adı yol deseniyle aynı E2003'ü
    /// alır. `bits<N>` ve `bool` sınananda (ADR-0173) literal ve sayı
    /// tipli `const` adının değeri 0..2^N − 1 (bool 0..=1) aralığına
    /// sığmalı (E2010 — `bits<3>` üzerinde `9` SV'de `3'h1` olurdu, #630);
    /// desen tipi bu sınananlarda öteki bakımlardan eski kuralda kalır.
    fn check_value_pattern(&mut self, pat: volt_ast::Idx<Pattern>, scrut_ty: TypeId) {
        let ast = self.ast;
        match &ast.patterns[pat].kind {
            PatternKind::Or(alts) => {
                for &a in alts {
                    self.check_value_pattern(a, scrut_ty);
                }
            }
            PatternKind::Literal(lit) => {
                let lit = *lit;
                let numeric = self.types.int_range(scrut_ty).is_some();
                if !matches!(ast.exprs[lit].kind, volt_ast::ExprKind::Path(_)) {
                    if numeric {
                        self.check(lit, scrut_ty);
                    } else if let Some(width) = self.bit_pattern_width(scrut_ty) {
                        self.check_bit_pattern_literal(lit, scrut_ty, width);
                    }
                    return;
                }
                let t = self.synth(lit);
                if let Ty::Enum(found) = *self.types.ty(t) {
                    let found = self.enum_name(found);
                    let expected = self.show(scrut_ty);
                    self.err_type_mismatch_msg(
                        ast.patterns[pat].span,
                        &lstr!(en: "pattern of enum '{found}' cannot match a value of type '{expected}'"; tr: "'{found}' enum'unun deseni '{expected}' tipinde bir değerle eşleşemez"),
                        &lstr!(en: "match on a value of type '{found}', or use integer literal patterns"; tr: "'{found}' tipinde bir değer üzerinde match yazın ya da tamsayı literal desenleri kullanın"),
                    );
                } else if numeric {
                    self.check_const_pattern_fits(lit, t, scrut_ty, ast.patterns[pat].span);
                } else if let Some(width) = self.bit_pattern_width(scrut_ty) {
                    self.check_bit_const_pattern_fits(
                        lit,
                        t,
                        scrut_ty,
                        width,
                        ast.patterns[pat].span,
                    );
                }
            }
            // Yol desenleri `check_value_match`ta (collect_paths) denetlenir.
            PatternKind::Wildcard
            | PatternKind::Path { .. }
            | PatternKind::Tuple(_)
            | PatternKind::Error => {}
        }
    }

    /// `const` adı deseninin değeri sınananın aralığında mı (E2010)?
    /// Sayı olmayan const (bool, bits) tip uyuşmazlığıdır (E2003).
    fn check_const_pattern_fits(
        &mut self,
        lit: volt_ast::Idx<volt_ast::Expr>,
        t: TypeId,
        scrut_ty: TypeId,
        span: Span,
    ) {
        if self.types.is_error(t) {
            return;
        }
        if self.types.int_range(t).is_none() {
            self.err_type_mismatch(scrut_ty, t, span);
            return;
        }
        let Some((signed, _, width)) = self.types.int_range(scrut_ty) else {
            return;
        };
        let Some(value) = self.try_const_eval(lit) else {
            return; // sabit değil: E1015 ad çözümlemede
        };
        if !int_fits(value, signed, width) {
            self.const_pattern_overflow(lit, value, scrut_ty, span);
        }
    }

    /// `bits<N>` sınananda desenin genişliği N, `bool`'da 1 (ADR-0173);
    /// başka sınananda `None`.
    fn bit_pattern_width(&self, scrut_ty: TypeId) -> Option<u16> {
        match *self.types.ty(scrut_ty) {
            Ty::Bits { width } => Some(width),
            Ty::Bool => u16::try_from(Scalar::Bool.bits()).ok(),
            Ty::UInt { .. }
            | Ty::SInt { .. }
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

    /// `bits<N>`/`bool` sınananda literal deseni 0..2^N − 1 aralığına
    /// sığmalı (E2010, ADR-0173). İleti `uN` sınanandakiyle aynıdır:
    /// çıplak literal `literal_overflow`, `-K` literal ifadesinin iletisi
    /// (−2^127'nin altı E2022). `true`/`false` desenleri değişmez.
    fn check_bit_pattern_literal(&mut self, lit: Idx<Expr>, scrut_ty: TypeId, width: u16) {
        let span = self.ast.exprs[lit].span;
        match self.ast.exprs[lit].kind {
            ExprKind::IntLit { value, .. } => {
                if !uint_fits(value, width) {
                    self.literal_overflow(value, scrut_ty, span);
                }
            }
            ExprKind::Unary { .. } => {
                self.check_literal_in_range(lit, scrut_ty, 0, uint_max(width));
            }
            // Parser desende yalnız literal, `-literal`, `true`/`false`
            // ve ad kurar; ad `check_value_pattern`'de ayrılır.
            ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Path(_)
            | ExprKind::Binary { .. }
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
            | ExprKind::Error => {}
        }
    }

    /// `bits<N>`/`bool` sınananda sayı tipli `const` adı deseninin değeri
    /// 0..2^N − 1 aralığında olmalı (E2010, ADR-0173). Sayı olmayan const
    /// (bool, bits) eski kuralda kalır.
    fn check_bit_const_pattern_fits(
        &mut self,
        lit: Idx<Expr>,
        t: TypeId,
        scrut_ty: TypeId,
        width: u16,
        span: Span,
    ) {
        if self.types.int_range(t).is_none() {
            return;
        }
        let Some(value) = self.try_const_eval(lit) else {
            return; // sabit değil: E1015 ad çözümlemede
        };
        if !int_fits(value, false, width) {
            self.const_pattern_overflow(lit, value, scrut_ty, span);
        }
    }

    /// E2010: `const` adı deseninin değeri sınananın aralığına sığmıyor.
    fn const_pattern_overflow(
        &mut self,
        lit: Idx<Expr>,
        value: i128,
        scrut_ty: TypeId,
        span: Span,
    ) {
        let name = if let volt_ast::ExprKind::Path(p) = &self.ast.exprs[lit].kind {
            self.ast.written_name(&p.segments[0]).into_owned()
        } else {
            String::new()
        };
        let shown = self.show(scrut_ty);
        self.error(
            ErrorCode::E2010,
            span,
            lstr!(en: "constant '{name}' = {value} does not fit in type {shown} of the matched value"; tr: "'{name}' sabiti = {value}, eşlenen değerin {shown} tipine sığmıyor"),
            lstr!(en: "this arm could never be taken"; tr: "bu kol hiç seçilemez"),
            lstr!(en: "match on a wider value, or remove the arm"; tr: "daha geniş bir değer üzerinde eşleyin ya da kolu kaldırın"),
        );
    }

    /// Sayısal sınananda tasarıma yazılmayan kollar (kural
    /// `volt_ast::match_cover`, sv-emit aynı kolu yazmaz). Sabit adı
    /// sessizce değerlendirilir: tanısı ad çözümlemede verildi.
    fn value_dead_arms(&mut self, arms: &[MatchArm]) -> Vec<Option<Unreachable>> {
        let ast = self.ast;
        let ev = &mut *self.ev;
        let mut const_value = |e| {
            let before = ev.diagnostics.len();
            let value = ev.const_eval(e);
            ev.diagnostics.truncate(before);
            if let crate::ConstValue::Int(n) = value {
                Some(n)
            } else {
                None
            }
        };
        volt_ast::match_cover::dead_arms(ast, arms, &mut |p| {
            volt_ast::match_cover::value_leaf(ast, p, &mut const_value)
        })
        .dead
    }

    /// W2014: önceki bir `_` kolu her değeri yakaladı; ilk eşleşen kol
    /// kazandığından bu kol hiç seçilmez ve yazılmaz (sv-mapping.md §19.1).
    fn warn_after_catch_all(&mut self, arm: &MatchArm) {
        let span = self.ast.patterns[arm.pattern].span;
        self.warning(
            ErrorCode::W2014,
            span,
            lstr!(en: "unreachable arm: an earlier '_' arm already matches every value"; tr: "erişilemez kol: önceki bir '_' kolu her değeri zaten yakalıyor"),
            lstr!(en: "never taken"; tr: "hiç seçilmez"),
            lstr!(en: "move the arm before the '_' arm, or remove it"; tr: "kolu '_' kolunun önüne taşıyın ya da kaldırın"),
        );
    }

    /// Enum sınanan: desen tipi, kapsayıcılık, erişilemez kol.
    fn check_enum_match(
        &mut self,
        span: Span,
        arms: &[MatchArm],
        e: EnumId,
        is_expr: bool,
    ) -> Vec<bool> {
        let variants = self.enum_variants(e);
        let enum_name = self.enum_name(e);
        let ast = self.ast;
        let cover: ArmCover<DefId> =
            volt_ast::match_cover::dead_arms(ast, arms, &mut |p| self.enum_leaf(p, e, &enum_name));
        self.warn_dead_arms(arms, &cover.dead, Some(&enum_name));
        let dead = cover.dead.iter().map(Option::is_some).collect();
        if cover.catch_all {
            return dead;
        }
        let missing: Vec<String> = variants
            .iter()
            .filter(|(_, d)| !cover.covered.contains(d))
            .map(|(n, _)| n.clone())
            .collect();
        if !missing.is_empty() {
            let shown = self.ast.visible_name(span.file, &enum_name);
            self.diagnostics.push(enum_not_exhaustive(
                span, &enum_name, shown, &missing, is_expr,
            ));
        }
        dead
    }

    /// Enum sınananda bir desen yaprağının adlandırdığı varyant; yanlış
    /// desenler E2003 alır ve kapsamada her değeri yakalar (kaskad yok).
    /// Aynı enum tipinde `const` adı (ADR-0085) değerinin varyantını
    /// adlandırır; çıplak varyant adı (`Idle`) ad çözümlemede E1001 +
    /// `State::Idle` önerisi alır.
    fn enum_leaf(
        &mut self,
        pat: volt_ast::Idx<Pattern>,
        e: EnumId,
        enum_name: &str,
    ) -> Leaf<DefId> {
        let ast = self.ast;
        let span = ast.patterns[pat].span;
        match &ast.patterns[pat].kind {
            // Joker ve alternatif `match_cover`'da; parse tanısı zaten var.
            PatternKind::Wildcard | PatternKind::Or(_) | PatternKind::Error => Leaf::Opaque,
            PatternKind::Path { .. } => match self.res.pattern_resolutions.get(&pat) {
                Some(&def) => match self.res.def_kind(def) {
                    DefKind::EnumVariant { parent } if parent.0 == e.0 => Leaf::Key(def),
                    DefKind::EnumVariant { parent } => {
                        let found = self.enum_name(EnumId(parent.0));
                        self.err_pattern_type(span, &found, enum_name);
                        Leaf::Opaque
                    }
                    // Çözülemeyen yol E1001/E1007'yi aldı; kaskad yok.
                    DefKind::Module
                    | DefKind::Domain
                    | DefKind::Function
                    | DefKind::Struct
                    | DefKind::Enum
                    | DefKind::Const
                    | DefKind::TypeAlias
                    | DefKind::ExternModule
                    | DefKind::Port { .. }
                    | DefKind::Register
                    | DefKind::Wire
                    | DefKind::Instance
                    | DefKind::LocalBinding
                    | DefKind::LoopVar
                    | DefKind::PatternBinding
                    | DefKind::GenericParam
                    | DefKind::DomainParam
                    | DefKind::Builtin(_)
                    | DefKind::Import
                    | DefKind::Error => Leaf::Opaque,
                },
                None => Leaf::Opaque,
            },
            PatternKind::Literal(lit) => {
                let t = self.synth(*lit);
                let same_enum = matches!(*self.types.ty(t), Ty::Enum(pe) if pe == e);
                if let Some(variant) = self.const_variant_of(*lit, t, e) {
                    Leaf::Key(variant)
                } else if self.types.is_error(t) || same_enum {
                    // E1001/E1015 zaten var ya da değer sabit değil
                    // (E1015); kaskad yok.
                    Leaf::Opaque
                } else {
                    let found = self.show(t);
                    self.err_pattern_type(span, &found, enum_name);
                    Leaf::Opaque
                }
            }
            PatternKind::Tuple(_) => {
                let found = lstr!(en: "tuple"; tr: "tuple");
                self.err_pattern_type(span, &found, enum_name);
                Leaf::Opaque
            }
        }
    }

    fn err_pattern_type(&mut self, span: Span, found: &str, enum_name: &str) {
        // Yardım yazılacak deseni verir: dosyanın gördüğü ad (#725).
        let shown = self.ast.visible_name(span.file, enum_name);
        self.err_type_mismatch_msg(
            span,
            &lstr!(en: "pattern of type '{found}' cannot match a value of enum '{enum_name}'"; tr: "'{found}' tipindeki desen '{enum_name}' enum'unun değeriyle eşleşemez"),
            &lstr!(en: "use the variants of '{shown}' as patterns ({shown}::...)"; tr: "desen olarak '{shown}' varyantlarını kullanın ({shown}::...)"),
        );
    }

    /// `const` adı deseni sınananla aynı enum tipindeyse değerinin
    /// varyantı (ADR-0085). Değerlendirme sessizdir: sabit değilse E1015
    /// ad çözümlemede verildi.
    fn const_variant_of(
        &mut self,
        lit: volt_ast::Idx<volt_ast::Expr>,
        t: TypeId,
        e: EnumId,
    ) -> Option<DefId> {
        if !matches!(*self.types.ty(t), Ty::Enum(pe) if pe == e) {
            return None;
        }
        let before = self.ev.diagnostics.len();
        let value = self.ev.const_eval(lit);
        self.ev.diagnostics.truncate(before);
        if let crate::ConstValue::EnumVariant { def, .. } = value {
            Some(def)
        } else {
            None
        }
    }

    /// Desendeki yol desenleri (span, tanım) ve joker içerip içermediği.
    fn collect_paths(
        &self,
        pat: volt_ast::Idx<Pattern>,
        out: &mut Vec<(Span, Option<DefId>)>,
    ) -> bool {
        let p = &self.ast.patterns[pat];
        match &p.kind {
            PatternKind::Wildcard => true,
            PatternKind::Or(alts) => {
                let mut wild = false;
                for &a in alts {
                    wild |= self.collect_paths(a, out);
                }
                wild
            }
            PatternKind::Path { .. } => {
                let def = self.res.pattern_resolutions.get(&pat).copied();
                out.push((p.span, def));
                false
            }
            PatternKind::Literal(_) | PatternKind::Tuple(_) | PatternKind::Error => false,
        }
    }
}

/// Enum `match`'i her varyantı kapsamıyor (E0014, ADR-0074 Karar 4).
/// `missing` eksik varyantların adlarıdır, boş olmamalı. İleti enum'u
/// gerçek adıyla anlatır; yardımın yazdırdığı kol dosyanın gördüğü adı
/// (`shown`) kullanır (ADR-0181 Karar 7, #725). Çözümleme hatalı
/// birimdeki yedek denetim de aynı tanıyı verir (ADR-0075).
pub(crate) fn enum_not_exhaustive(
    span: Span,
    enum_name: &str,
    shown: &str,
    missing: &[String],
    is_expr: bool,
) -> Diagnostic {
    let list = missing
        .iter()
        .map(|v| format!("{enum_name}::{v}"))
        .collect::<Vec<_>>()
        .join(", ");
    let first = format!("{shown}::{}", missing[0]);
    // İfadede her kol bir değer verir: öneri `=> <değer>` (ADR-0083 Karar 3).
    let help = if is_expr {
        lstr!(en: "add an arm for each missing variant ({first} => <value>) or a final '_ => <value>' arm"; tr: "her eksik varyant için kol ({first} => <değer>) ya da sona '_ => <değer>' kolu ekleyin")
    } else {
        lstr!(en: "add an arm for each missing variant ({first} => {{ }}) or a final '_ => {{ }}' arm"; tr: "her eksik varyant için kol ({first} => {{ }}) ya da sona '_ => {{ }}' kolu ekleyin")
    };
    Diagnostic::error(
        ErrorCode::E0014,
        lstr!(en: "'match' on enum '{enum_name}' does not cover every variant: missing {list}"; tr: "'{enum_name}' enum'u üzerindeki 'match' her varyantı kapsamıyor: eksik {list}"),
        LabeledSpan::primary(
            span,
            lstr!(en: "not every variant is covered"; tr: "her varyant kapsanmıyor"),
        ),
        help,
    )
    .with_note(
        NoteKind::Note,
        lstr!(en: "an enum match that names every variant needs no '_' arm; its last arm also takes the codes no variant uses"; tr: "her varyantı adlandıran enum match'i '_' kolu gerektirmez; son kolu hiçbir varyantın kullanmadığı kodları da alır"),
    )
}

/// Parser'ın sayısal `match` E0014'ü (ADR-0032) — ertelenen yol için
/// birebir aynı tanı (golden: sayısal match'in tanısı değişmez).
fn numeric_missing_wildcard(span: Span, is_expr: bool) -> Diagnostic {
    if is_expr {
        return Diagnostic::error(
            ErrorCode::E0014,
            lstr!(en: "'match' expression has no '_' arm"; tr: "'match' ifadesinde '_' kolu yok"),
            LabeledSpan::primary(
                span,
                lstr!(en: "every value must be covered"; tr: "her değer kapsanmalı"),
            ),
            lstr!(en: "add a final '_ => <value>' arm"; tr: "sona '_ => <değer>' kolu ekleyin"),
        )
        .with_note(
            NoteKind::Note,
            lstr!(en: "a match on a number covers every value only with a '_' arm, even if every value is written out; an enum match is checked variant by variant instead"; tr: "sayı üzerindeki match her değeri yalnız '_' koluyla kapsar, bütün değerler yazılmış olsa da; enum match'i bunun yerine varyant varyant denetlenir"),
        );
    }
    Diagnostic::error(
        ErrorCode::E0014,
        lstr!(en: "'match' statement has no '_' arm"; tr: "'match' deyiminde '_' kolu yok"),
        LabeledSpan::primary(
            span,
            lstr!(en: "every value must be covered"; tr: "her değer kapsanmalı"),
        ),
        lstr!(en: "add a final '_ => {{ }}' arm"; tr: "sona '_ => {{ }}' kolu ekleyin"),
    )
    .with_note(
        NoteKind::Note,
        lstr!(en: "a match on a number covers every value only with a '_' arm; an enum match is checked variant by variant instead; in a sequential block an empty '_' arm keeps the registers' values"; tr: "sayı üzerindeki match her değeri yalnız '_' koluyla kapsar; enum match'i bunun yerine varyant varyant denetlenir; sıralı blokta boş '_' kolu register değerlerini korur"),
    )
}

/// `value`, `signed`/`width` tamsayı tipinin aralığında mı?
fn int_fits(value: i128, signed: bool, width: u16) -> bool {
    let w = u32::from(width);
    if signed {
        if w >= 128 {
            return true;
        }
        let half = 1i128 << (w - 1);
        (-half..half).contains(&value)
    } else if value < 0 {
        false
    } else if w >= 127 {
        true
    } else {
        value < (1i128 << w)
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::{codes, diagnostics};

    fn fsm(arms: &str) -> String {
        format!(
            "enum State {{ Idle, Run, Done }}\nenum Mode {{ A, B }}\nmodule M {{\n    in  clk : clock\n    in  n   : u2\n    out y   : bool\n    reg s : State = State::Idle\n    reg r : u2 = 0\n    on clk {{\n        match s {{\n{arms}\n        }}\n        r <= n\n    }}\n    y = s == State::Done && r == 0\n}}\n"
        )
    }

    const ALL: &str = "            State::Idle => { s <= State::Run }\n            State::Run => { s <= State::Done }\n            State::Done => { s <= State::Idle }";

    #[test]
    fn every_variant_named_needs_no_wildcard() {
        assert!(codes(&fsm(ALL)).is_empty(), "{:?}", codes(&fsm(ALL)));
    }

    #[test]
    fn missing_variant_without_wildcard_is_e0014_listing_it() {
        let src = fsm("            State::Idle => { s <= State::Run }\n            State::Run => { s <= State::Done }");
        let d = diagnostics(&src);
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!(d[0].code.as_str(), "E0014");
        assert!(
            d[0].message.contains("missing State::Done"),
            "{}",
            d[0].message
        );
    }

    #[test]
    fn wildcard_covers_missing_variants() {
        let src = fsm(
            "            State::Idle => { s <= State::Run }\n            _ => { s <= State::Idle }",
        );
        assert!(codes(&src).is_empty());
    }

    #[test]
    fn or_pattern_covers_each_alternative() {
        let src = fsm("            State::Idle | State::Run => { s <= State::Done }\n            State::Done => { s <= State::Idle }");
        assert!(codes(&src).is_empty());
    }

    #[test]
    fn guarded_arm_does_not_cover() {
        let src = fsm("            State::Idle => { s <= State::Run }\n            State::Run => { s <= State::Done }\n            State::Done if r == 0 => { s <= State::Idle }");
        assert!(codes(&src).contains(&"E0014"), "{:?}", codes(&src));
    }

    #[test]
    fn second_arm_for_a_variant_is_w2014() {
        let src = fsm(&format!(
            "{ALL}\n            State::Run => {{ s <= State::Idle }}"
        ));
        assert_eq!(codes(&src), ["W2014"]);
    }

    #[test]
    fn foreign_enum_and_integer_patterns_are_e2003() {
        let other = fsm(
            "            Mode::A => { s <= State::Run }\n            _ => { s <= State::Idle }",
        );
        assert_eq!(codes(&other), ["E2003"]);
        let int =
            fsm("            0 => { s <= State::Run }\n            _ => { s <= State::Idle }");
        assert_eq!(codes(&int), ["E2003"]);
    }

    fn num(ty: &str, arms: &str) -> String {
        format!(
            "module M {{
    in  clk : clock
    in  x : {ty}
    out y : u8
    reg r : u8 = 0
    on clk {{
        match x {{
{arms}
        }}
    }}
    y = r
}}
"
        )
    }

    /// ADR-0075: sayısal yinelenen kol enum'daki gibi W2014 alır.
    #[test]
    fn repeated_numeric_value_is_w2014_whatever_its_spelling() {
        for dup in ["1", "0x1", "0b01"] {
            let src = num(
                "u2",
                &format!(
                    "            1 => {{ r <= 1 }}
            {dup} => {{ r <= 2 }}
            _ => {{ r <= 0 }}"
                ),
            );
            assert_eq!(codes(&src), ["W2014"], "{dup}");
        }
        let d = diagnostics(&num(
            "u2",
            "            1 => { r <= 1 }
            1 => { r <= 2 }
            _ => { r <= 0 }",
        ));
        assert!(
            d[0].message.contains("already covers this value"),
            "{}",
            d[0].message
        );
    }

    #[test]
    fn repeated_or_pattern_values_are_unreachable_but_partial_overlap_is_not() {
        let all = num(
            "u2",
            "            1 | 2 => { r <= 1 }
            2 | 1 => { r <= 2 }
            _ => { r <= 0 }",
        );
        assert_eq!(codes(&all), ["W2014"]);
        let partial = num(
            "u2",
            "            1 => { r <= 1 }
            0 | 1 => { r <= 2 }
            _ => { r <= 0 }",
        );
        assert!(codes(&partial).is_empty(), "{:?}", codes(&partial));
    }

    #[test]
    fn negative_zero_bool_and_signed_values_compare_by_value() {
        let neg = num(
            "i4",
            "            -1 => { r <= 1 }
            -1 => { r <= 2 }
            1 => { r <= 3 }
            _ => { r <= 0 }",
        );
        assert_eq!(codes(&neg), ["W2014"], "yalnız ikinci -1");
        let zero = num(
            "i4",
            "            0 => { r <= 1 }
            -0 => { r <= 2 }
            _ => { r <= 0 }",
        );
        assert_eq!(codes(&zero), ["W2014"]);
        let b = num(
            "bool",
            "            true => { r <= 1 }
            true => { r <= 2 }
            _ => { r <= 0 }",
        );
        assert_eq!(codes(&b), ["W2014"]);
    }

    #[test]
    fn guarded_arms_are_not_judged_and_arms_after_the_wildcard_are_w2014() {
        // Muhafızlı kol kapsamaya sayılmaz (enum kuralıyla aynı).
        let guard = num(
            "u2",
            "            1 if x == 1 => { r <= 1 }
            1 => { r <= 2 }
            _ => { r <= 0 }",
        );
        assert!(!codes(&guard).contains(&"W2014"), "{:?}", codes(&guard));
        // sv-mapping.md §19.1 (ADR-0083): ilk joker koldan sonraki kollar
        // yazılmaz (W2014) — `_` her değeri yakaladı, `1` hiç seçilmez
        // (#216).
        let after = num(
            "u2",
            "            _ => { r <= 0 }
            1 => { r <= 1 }",
        );
        assert_eq!(codes(&after), ["W2014"]);
    }

    /// #216: ilk muhafızsız joker koldan sonraki her kol erişilemezdir —
    /// deyim ve ifade biçiminde, sayısal ve enum sınananda, `const`'ta
    /// (sv-mapping.md §19.1, grammar-full.ebnf `MatchExpr`: ifade match'i
    /// deyimle aynı kuralları izler). Tanı o kolun deseninde.
    #[test]
    fn every_arm_after_the_first_wildcard_is_w2014_in_every_form() {
        let numeric_stmt = num(
            "u2",
            "            0 => { r <= 1 }
            _ => { r <= 7 }
            1 => { r <= 9 }",
        );
        let enum_stmt = fsm(
            "            State::Idle => { s <= State::Run }\n            _ => { s <= State::Idle }\n            State::Run => { s <= State::Done }",
        );
        let numeric_expr = value_match("", "0 => 1, _ => 7, 1 => 9");
        let enum_expr = "enum S { A, B, C }\nmodule M {\n    in  s : S\n    out z : u8\n    z = match s { S::A => 1, _ => 7, S::B => 9 }\n}\n".to_string();
        let constant = "const K : u8 = match 1 { 0 => 1, _ => 7, 1 => 9 }\nmodule M {\n    out k : u8\n    k = K\n}\n".to_string();
        for (form, src, arm) in [
            ("numeric statement", &numeric_stmt, "1 => { r <= 9 }"),
            (
                "enum statement",
                &enum_stmt,
                "State::Run => { s <= State::Done }",
            ),
            ("numeric expression", &numeric_expr, "1 => 9"),
            ("enum expression", &enum_expr, "S::B => 9"),
            ("const", &constant, "1 => 9"),
        ] {
            let d = diagnostics(src);
            assert_eq!(d.len(), 1, "{form}: {d:?}");
            assert_eq!(d[0].code.as_str(), "W2014", "{form}: {d:?}");
            assert!(d[0].message.contains("'_'"), "{form}: {}", d[0].message);
            let at = src.find(arm).unwrap_or_else(|| panic!("{form}: {arm}"));
            let span = d[0].primary_span().expect("birincil konum").span;
            assert_eq!(span.start, at as u32, "{form}: {d:?}");
        }
    }

    /// Bütün kollar: muhafızlı kol da, `_` içeren alternatiften (`2 | _`)
    /// sonra da; muhafızlı joker her değeri yakalamaz (#216).
    #[test]
    fn which_arms_follow_a_catch_all() {
        let guarded_after = num(
            "u2",
            "            _ => { r <= 0 }
            1 if x == 1 => { r <= 1 }
            2 => { r <= 2 }",
        );
        assert_eq!(codes(&guarded_after), ["W2014", "W2014"]);
        let or_wildcard = num(
            "u2",
            "            2 | _ => { r <= 0 }
            1 => { r <= 1 }",
        );
        assert_eq!(codes(&or_wildcard), ["W2014"]);
        let guarded_wildcard = num(
            "u2",
            "            _ if x == 1 => { r <= 0 }
            1 => { r <= 1 }
            _ => { r <= 2 }",
        );
        assert!(
            codes(&guarded_wildcard).is_empty(),
            "{:?}",
            codes(&guarded_wildcard)
        );
    }

    #[test]
    fn enum_pattern_on_a_number_is_e2003_and_keeps_numeric_e0014() {
        let src = "enum S { A, B }\nmodule M {\n    in  clk : clock\n    in  x : u2\n    out y : u8\n    reg r : u8 = 0\n    on clk {\n        match x {\n            S::A => { r <= 1 }\n        }\n    }\n    y = r\n}\n";
        let mut c = codes(src);
        c.sort_unstable();
        assert_eq!(c, ["E0014", "E2003"]);
        let d = diagnostics(src);
        let e = d.iter().find(|d| d.code.as_str() == "E0014").unwrap();
        assert!(e.message.contains("no '_' arm"), "{}", e.message);
    }

    // ═══ ADR-0085: çıplak ad desen DEĞERİdir ═══

    fn value_match(head: &str, arms: &str) -> String {
        format!("{head}module M {{\n    in  x : u8\n    in  s : S\n    out y : u8\n    out z : u8\n    y = match x {{ {arms} }}\n    z = match s {{ S::A => 1, _ => 2 }}\n}}\n")
    }

    const CONSTS: &str = "enum S { A, B }\nconst LIMIT : u8 = 10\nconst BIG : u16 = 300\nconst SMALL : u16 = 7\nconst NEG : i8 = -1\nconst START : S = S::B\n";

    #[test]
    fn const_pattern_is_clean_and_wider_declared_const_fits_by_value() {
        let c = codes(&value_match(CONSTS, "LIMIT => 1, SMALL => 3, _ => 2"));
        assert!(c.is_empty(), "{c:?}");
    }

    #[test]
    fn const_pattern_value_must_fit_the_scrutinee() {
        assert_eq!(codes(&value_match(CONSTS, "BIG => 1, _ => 2")), ["E2010"]);
        assert_eq!(codes(&value_match(CONSTS, "NEG => 1, _ => 2")), ["E2010"]);
        assert_eq!(codes(&value_match(CONSTS, "300 => 1, _ => 2")), ["E2010"]);
    }

    #[test]
    fn enum_const_on_number_is_e2003() {
        assert_eq!(codes(&value_match(CONSTS, "START => 1, _ => 2")), ["E2003"]);
    }

    #[test]
    fn const_repeating_a_literal_is_unreachable_w2014() {
        let d = diagnostics(&value_match(CONSTS, "10 => 1, LIMIT => 2, _ => 3"));
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!(d[0].code.as_str(), "W2014");
    }

    #[test]
    fn enum_const_covers_its_variant() {
        let src = "enum S { A, B }\nconst START : S = S::B\nmodule M {\n    in  s : S\n    out y : u8\n    y = match s { START => 1, S::A => 2 }\n}\n";
        assert!(codes(src).is_empty(), "{:?}", codes(src));
        let missing = "enum S { A, B, C }\nconst START : S = S::B\nmodule M {\n    in  s : S\n    out y : u8\n    y = match s { START => 1, S::A => 2 }\n}\n";
        let d = diagnostics(missing);
        assert!(
            d.iter().any(|d| d.code.as_str() == "E0014"
                && d.message.contains("S::C")
                && !d.message.contains("S::B")),
            "{d:?}"
        );
    }

    /// `comb` içinde `match s` (u2) ve ardından `tail`: #328'in modülü.
    fn dead_arm(arms: &str, tail: &str) -> String {
        format!(
            "enum E {{ A, B, C }}\nmodule M {{\n    in  s : u2\n    in  e : E\n    out a : u8\n    out c : u8\n    out d : u8\n    comb {{\n        match s {{\n{arms}\n        }}\n        d = 0\n    }}\n{tail}}}\n"
        )
    }

    fn sorted(src: &str) -> Vec<&'static str> {
        let mut c = codes(src);
        c.sort_unstable();
        c
    }

    /// #328: ilk joker koldan sonraki kol tasarıma yazılmaz (sv-mapping.md
    /// §19.1), yani oradaki atama donanımda yoktur ve sürücü değildir.
    /// Yalnız orada atanan çıkış sürülmez: E4002 (type-inference.md
    /// §11.3). Kol W2014'ü almaya devam eder.
    #[test]
    fn output_assigned_only_after_the_wildcard_is_undriven_e4002() {
        let src = dead_arm(
            "            0 => { a = 1 }
            _ => { a = 7 }
            1 => { a = 9; c = 3 }",
            "",
        );
        assert_eq!(sorted(&src), ["E4002", "W2014"]);
        let d = diagnostics(&src);
        let undriven = d
            .iter()
            .find(|d| d.code.as_str() == "E4002")
            .expect("E4002");
        assert!(undriven.message.contains("'c'"), "{}", undriven.message);
    }

    /// #328: ölü koldaki atama başka bir sürücüyle E4001 çakışması
    /// yaratmaz (§11.1: sürücü, donanımda olan atamadır).
    #[test]
    fn assignment_after_the_wildcard_is_not_a_second_driver() {
        let src = dead_arm(
            "            0 => { a = 1 }
            _ => { a = 7 }
            1 => { a = 9; c = 3 }",
            "    c = 5\n",
        );
        assert_eq!(sorted(&src), ["W2014"]);
    }

    /// Ölü kol her biçimde ölü: enum sınanan, muhafızlı kol, `2 | _`
    /// jokerinden sonrası, ölü kolun içindeki iç içe `if`/`match`.
    #[test]
    fn every_arm_after_a_catch_all_drives_nothing() {
        for (form, arms) in [
            (
                "enum",
                "            _ => {
                match e {
                    E::A => { a = 1 }
                    _ => { a = 7 }
                    E::B => { a = 9; c = 3 }
                }
            }",
            ),
            (
                "guarded",
                "            _ => { a = 7 }
            1 if s == 1 => { c = 3 }",
            ),
            (
                "or-wildcard",
                "            2 | _ => { a = 7 }
            1 => { c = 3 }",
            ),
            (
                "nested",
                "            _ => { a = 7 }
            1 => {
                if s == 1 { c = 3 } else { c = 4 }
                match e {
                    E::A => { c = 1 }
                    _ => { c = 2 }
                }
            }",
            ),
        ] {
            let src = dead_arm(arms, "");
            let c = sorted(&src);
            assert!(
                c.contains(&"W2014") && c.contains(&"E4002"),
                "{form}: {c:?}"
            );
            let d = diagnostics(&src);
            let undriven: Vec<_> = d.iter().filter(|d| d.code.as_str() == "E4002").collect();
            assert_eq!(undriven.len(), 1, "{form}: {d:?}");
            assert!(undriven[0].message.contains("'c'"), "{form}: {d:?}");
        }
    }

    /// Ölü kol dışındaki atamalar etkilenmez: joker kolun kendisi, jokerden
    /// önceki kollar, jokersiz enum `match`'inin bütün kolları, `match`'ten
    /// sonraki atama sürücüdür; canlı koldaki atama başka sürücüyle E4001
    /// verir.
    #[test]
    fn assignments_in_live_arms_still_drive() {
        let wildcard_arm = dead_arm(
            "            0 => { a = 1 }
            _ => { a = 7; c = 3 }
            1 => { a = 9 }",
            "",
        );
        assert_eq!(sorted(&wildcard_arm), ["W2014"]);
        let before_wildcard = dead_arm(
            "            0 => { a = 1; c = 3 }
            _ => { a = 7 }
            1 => { a = 9 }",
            "",
        );
        assert_eq!(sorted(&before_wildcard), ["W2014"]);
        let no_wildcard = dead_arm(
            "            _ => {
                match e {
                    E::A => { a = 1 }
                    E::B => { a = 2 }
                    E::C => { a = 3; c = 3 }
                }
            }",
            "",
        );
        assert!(sorted(&no_wildcard).is_empty(), "{:?}", codes(&no_wildcard));
        let after_match = dead_arm(
            "            0 => { a = 1 }
            _ => { a = 7 }
            1 => { a = 9 }",
            "    c = 5\n",
        );
        assert_eq!(sorted(&after_match), ["W2014"]);
        let live_conflict = dead_arm(
            "            0 => { a = 1; c = 3 }
            _ => { a = 7 }",
            "    c = 5\n",
        );
        assert_eq!(sorted(&live_conflict), ["E4001"]);
    }

    /// Kısmi atama da aynı kural: ölü koldaki bitler sürülmez, yalnız
    /// canlı yarısı sürülen çıkışın kalan bitleri E4012 alır (ADR-0077
    /// Karar 6).
    #[test]
    fn partial_assignment_after_the_wildcard_leaves_its_bits_undriven() {
        let src = dead_arm(
            "            0 => { a = 1 }
            _ => { a = 7; c[3:0] = 1 as bits<4> }
            1 => { a = 9; c[7:4] = 3 as bits<4> }",
            "",
        );
        assert_eq!(sorted(&src), ["E4012", "W2014"]);
        let d = diagnostics(&src);
        let gap = d
            .iter()
            .find(|d| d.code.as_str() == "E4012")
            .expect("E4012");
        assert!(gap.message.contains("4..=7"), "{}", gap.message);
    }

    /// Ölü kolun içindeki iç içe `match`'in canlı kolu da ölüdür; canlı
    /// kolun içindeki `match`'in canlı kolu sürücüdür.
    #[test]
    fn nested_match_inherits_the_outer_arm() {
        let dead_outer = dead_arm(
            "            _ => { a = 7 }
            1 => {
                match e {
                    E::A => { c = 1 }
                    _ => { c = 2 }
                }
            }",
            "",
        );
        assert_eq!(sorted(&dead_outer), ["E4002", "W2014"]);
        let live_outer = dead_arm(
            "            1 => {
                match e {
                    E::A => { c = 1 }
                    _ => { c = 2 }
                    E::B => { a = 3 }
                }
            }
            _ => { a = 7; c = 0 }",
            "",
        );
        assert_eq!(sorted(&live_outer), ["W2014"]);
    }

    // ═══ #630, ADR-0173: bits<N> ve bool sınananda değer deseni sığmalı ═══

    fn subject_match(head: &str, ty: &str, arms: &str) -> String {
        format!("{head}module M {{\n    in  x : {ty}\n    out y : u8\n    y = match x {{ {arms} }}\n}}\n")
    }

    fn single_message(src: &str) -> String {
        let d = diagnostics(src);
        assert_eq!(d.len(), 1, "{d:?}");
        d[0].message.clone()
    }

    /// #630: `bits<3>` üzerinde `9` üretici tarafından `3'h1` yazılıyordu
    /// (bt = 1 kolu seçiyordu). Değer 0..=7 aralığına sığmalı; ileti `u3`
    /// sınanandakiyle aynı biçimde.
    #[test]
    fn issue_630_literal_pattern_must_fit_a_bits_subject() {
        for arms in [
            "9 => 1, _ => 2",
            "0x9 => 1, _ => 2",
            "0b1001 => 1, _ => 2",
            "0b1_001 => 1, _ => 2",
            "-1 => 1, _ => 2",
            "9 | 1 => 1, _ => 2",
            "1 | 9 => 1, _ => 2",
        ] {
            assert_eq!(
                codes(&subject_match("", "bits<3>", arms)),
                ["E2010"],
                "{arms}"
            );
        }
        assert_eq!(
            single_message(&subject_match("", "bits<3>", "9 => 1, _ => 2")),
            "literal 9 does not fit in type bits<3> (maximum 7)"
        );
        assert_eq!(
            single_message(&subject_match("", "bits<3>", "-1 => 1, _ => 2")),
            "literal expression evaluates to -1, which does not fit in type bits<3> (0..=7)"
        );
        assert_eq!(
            single_message(&subject_match("", "bits<1>", "2 => 1, _ => 2")),
            "literal 2 does not fit in type bits<1> (maximum 1)"
        );
    }

    /// #630: 2^70 `bits<70>` üzerinde `70'h0` yazılıyordu. 128 bit ve
    /// üstünde her negatif olmayan literal sığar, negatif literal sığmaz.
    #[test]
    fn issue_630_wide_bits_subject_range() {
        assert_eq!(
            single_message(&subject_match("", "bits<70>", "0x40_0000_0000_0000_0000 => 1, _ => 2")),
            "literal 1180591620717411303424 does not fit in type bits<70> (maximum 1180591620717411303423)"
        );
        let max70 = subject_match("", "bits<70>", "0x3F_FFFF_FFFF_FFFF_FFFF => 1, _ => 2");
        assert!(codes(&max70).is_empty(), "{:?}", codes(&max70));
        let max128 = subject_match(
            "",
            "bits<128>",
            "0xFFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF => 1, _ => 2",
        );
        assert!(codes(&max128).is_empty(), "{:?}", codes(&max128));
        assert_eq!(
            single_message(&subject_match("", "bits<128>", "-1 => 1, _ => 2")),
            "literal expression evaluates to -1, which does not fit in type bits<128> (0..=340282366920938463463374607431768211455)"
        );
        // −2^127'nin altı derleme zamanı aralığının dışındadır: `u3`
        // sınanandaki gibi E2022.
        assert_eq!(
            codes(&subject_match(
                "",
                "bits<3>",
                "-0x8000_0000_0000_0000_0000_0000_0000_0001 => 1, _ => 2"
            )),
            ["E2022"]
        );
    }

    /// #630: `bool` üzerinde `2` `1'h0` yazılıyordu (b = false `2` kolunu
    /// seçiyordu). Aralık 0..=1; `true`/`false` desenleri değişmez.
    #[test]
    fn issue_630_literal_pattern_must_fit_a_bool_subject() {
        for arms in ["2 => 1, _ => 2", "-1 => 1, _ => 2", "2 | 0 => 1, _ => 2"] {
            assert_eq!(codes(&subject_match("", "bool", arms)), ["E2010"], "{arms}");
        }
        assert_eq!(
            single_message(&subject_match("", "bool", "2 => 1, _ => 2")),
            "literal 2 does not fit in type bool (maximum 1)"
        );
        assert_eq!(
            single_message(&subject_match("", "bool", "-1 => 1, _ => 2")),
            "literal expression evaluates to -1, which does not fit in type bool (0..=1)"
        );
        for arms in [
            "0 => 1, 1 => 2, _ => 3",
            "true => 1, false => 2, _ => 3",
            "-0 => 1, _ => 2",
        ] {
            let src = subject_match("", "bool", arms);
            assert!(codes(&src).is_empty(), "{arms}: {:?}", codes(&src));
        }
    }

    /// #630: sığan desenler bugünkü gibi kabul edilir (komut çözücüler).
    #[test]
    fn issue_630_fitting_patterns_on_bits_stay_accepted() {
        for arms in [
            "0 => 1, 5 => 2, 0x7 => 3, 0b110 => 4, _ => 5",
            "-0 => 1, _ => 2",
            "7 | 1 => 1, _ => 2",
        ] {
            let src = subject_match("", "bits<3>", arms);
            assert!(codes(&src).is_empty(), "{arms}: {:?}", codes(&src));
        }
    }

    /// #630: `const` adı deseni değeriyle sınanır: bits<N>'de 0..2^N − 1,
    /// bool'da 0..=1; ileti sayısal sınanandakiyle aynı.
    #[test]
    fn issue_630_const_pattern_must_fit_a_bits_or_bool_subject() {
        let consts = "const NINE : u8 = 9\nconst NEG : i8 = -1\nconst TWO : u8 = 2\nconst SEVEN : u16 = 7\nconst ONE : u8 = 1\nconst ZERO : u1 = 0\nconst T : bool = true\n";
        assert_eq!(
            single_message(&subject_match(consts, "bits<3>", "NINE => 1, _ => 2")),
            "constant 'NINE' = 9 does not fit in type bits<3> of the matched value"
        );
        assert_eq!(
            codes(&subject_match(consts, "bits<3>", "NEG => 1, _ => 2")),
            ["E2010"]
        );
        assert_eq!(
            codes(&subject_match(consts, "bits<3>", "1 | NINE => 1, _ => 2")),
            ["E2010"]
        );
        assert_eq!(
            single_message(&subject_match(consts, "bool", "TWO => 1, _ => 2")),
            "constant 'TWO' = 2 does not fit in type bool of the matched value"
        );
        assert_eq!(
            codes(&subject_match(consts, "bool", "NEG => 1, _ => 2")),
            ["E2010"]
        );
        for (ty, arms) in [
            ("bits<3>", "SEVEN => 1, ONE => 2, _ => 3"),
            ("bool", "ONE => 1, ZERO => 2, _ => 3"),
            ("bool", "T => 1, _ => 2"),
        ] {
            let src = subject_match(consts, ty, arms);
            assert!(codes(&src).is_empty(), "{ty} {arms}: {:?}", codes(&src));
        }
    }

    /// #630: generic parametre deseni örneğin değeriyle sınanır.
    #[test]
    fn issue_630_generic_pattern_is_checked_with_the_instance_value() {
        let src = |n: u32| {
            format!("module G<const N: u8> {{\n    in  x : bits<3>\n    out hit : bool\n    hit = match x {{ N => true, _ => false }}\n}}\nmodule M {{\n    in  bt : bits<3>\n    out y : bool\n    let g = G<{n}> {{ x: bt }}\n    y = g.hit\n}}\n")
        };
        assert_eq!(codes(&src(9)), ["E2010"]);
        assert!(codes(&src(5)).is_empty(), "{:?}", codes(&src(5)));
    }

    #[test]
    fn int_fits_bounds() {
        use super::int_fits;
        assert!(int_fits(255, false, 8) && !int_fits(256, false, 8) && !int_fits(-1, false, 8));
        assert!(int_fits(-128, true, 8) && !int_fits(-129, true, 8) && !int_fits(128, true, 8));
        assert!(int_fits(i128::MAX, false, 128) && int_fits(i128::MIN, true, 128));
    }
}
