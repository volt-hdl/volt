//! Test bloğunda sabit yayılımı (ADR-0060).
//!
//! `let n = 8; dut.addr = n` yazıldığında `n`nin değeri derleme zamanında
//! bellidir; ADR-0059 port genişliği denetimi (E8512) koşuyu beklemeden
//! çalışmalıdır. Test dili bunu kolaylaştırır: `if` yoktur, yeniden atama
//! yoktur, aynı adla ikinci `let` hatadır (E8506) — her bağlama tek
//! atamalıdır. Bu yüzden veri akışı analizi gerekmez; kapsam çerçeveleri
//! boyunca ad → değer ortamı yeterlidir.
//!
//! Sabit OLMAYANLAR ortamda "bilinmiyor" olarak durur (dış kapsamdaki ya
//! da üst düzeydeki aynı adlı sabiti gölgelerler): port okuması, döngü
//! sayacı, dizi elemanı, `len()`, sıfıra bölme ve bunlara bağlı her ifade.
//! Bunlar sessiz kalmaz — sürücü çalışma zamanı denetimi üretir.

use std::collections::{HashMap, HashSet};

use volt_ast::{
    enum_layout, Expr, ExprKind, Idx, ItemKind, Name, SourceFile, TestExpr, TestExprKind, TestUnOp,
    UnOp,
};
use volt_span::Span;

use crate::sim_port::fold_binary;

/// Test gövdesinden görülen sabitler: üst düzey `const`lar + kapsam
/// çerçevelerindeki `let` bağlamaları.
#[derive(Debug, Clone, Default)]
pub struct TestConsts {
    /// Üst düzey `const`: `Some` = düz literal; `None` = var ama değeri
    /// burada çözülmüyor (hesaplanmış ifade ya da 64 bite sığmayan).
    globals: HashMap<String, Option<u64>>,
    /// Yerel adlar: `Some` = sabit, `None` = çalışma zamanı değeri.
    frames: Vec<HashMap<String, Option<u64>>>,
    /// Geçerli kodlamalı enum'lar: ad → (varyant, kod) bildirim sırasıyla
    /// (ADR-0074 — `State::Idle` test değeri ve rapordaki varyant adı).
    enums: HashMap<String, Vec<(String, u64)>>,
    /// Takma adla yazılıp kök öğeye bağlanmış adların konumları (#726):
    /// metinleri gerçek addır ve o adı taşıyan test yereli onları
    /// yakalamaz (ADR-0181).
    bound: HashSet<Span>,
}

impl TestConsts {
    /// `sources`taki üst düzey `const`ları toplar (ilk tanım kazanır —
    /// `collect_modules` ile aynı kural).
    pub fn new(sources: &[&SourceFile]) -> Self {
        let mut globals = HashMap::new();
        let mut enums = HashMap::new();
        let mut bound = HashSet::new();
        for src in sources {
            bound.extend(src.import_aliases.bound_spans());
            for idx in &src.items {
                match &src.items_arena[*idx].kind {
                    ItemKind::Const(decl) => {
                        let value = plain_literal(src, decl.value);
                        globals.entry(decl.name.text.clone()).or_insert(value);
                    }
                    ItemKind::Enum(decl) => {
                        let eval = &mut |e| crate::sim_port::const_value(src, e);
                        let Some(layout) = enum_layout::valid_layout(src, decl, eval) else {
                            continue;
                        };
                        let variants = decl
                            .variants
                            .iter()
                            .zip(&layout.values)
                            .filter_map(|(v, &c)| {
                                Some((v.name.text.clone(), u64::try_from(c).ok()?))
                            })
                            .collect();
                        enums.entry(decl.name.text.clone()).or_insert(variants);
                    }
                    // Test değeri olarak adlandırılabilen yalnız const ve enum.
                    ItemKind::Module(_)
                    | ItemKind::Domain(_)
                    | ItemKind::Fn(_)
                    | ItemKind::Struct(_)
                    | ItemKind::TypeAlias(_)
                    | ItemKind::Extern(_)
                    | ItemKind::Test(_)
                    | ItemKind::Error => {}
                }
            }
        }
        Self {
            globals,
            frames: Vec::new(),
            enums,
            bound,
        }
    }

    /// Ad takma adla yazılıp kök öğeye bağlandı mı? Öyleyse yereller onu
    /// gölgelemez: öğe kök kapsamdadır (#726).
    ///
    /// Anahtar `AliasTable`ınki gibi konumun bağlamsız hâlidir: test
    /// dilindeki ad kullanıcının yazdığı addır, konumu boş değildir.
    pub fn names_item(&self, name: &Name) -> bool {
        self.bound.contains(&name.span.with_ctx(0))
    }

    /// Değişken adının değeri: takma adla bağlanmış ad kök `const`tur,
    /// öteki ad önce yerellerde aranır.
    pub fn var(&self, name: &Name) -> Option<u64> {
        if self.names_item(name) {
            return self.globals.get(&name.text).copied().flatten();
        }
        self.lookup(&name.text)
    }

    /// [`Self::global`] adla: takma adla bağlanmış ad yerel olamaz.
    pub fn global_var(&self, name: &Name) -> Option<Option<u64>> {
        if self.names_item(name) {
            return self.globals.get(&name.text).copied();
        }
        self.global(&name.text)
    }

    /// `Enum::Varyant`'ın kodu; enum ya da varyant yoksa `None`.
    pub fn variant(&self, enum_name: &str, variant: &str) -> Option<u64> {
        self.enums
            .get(enum_name)?
            .iter()
            .find(|(n, _)| n == variant)
            .map(|&(_, c)| c)
    }

    /// Enum'un varyantları (ad, kod); bilinmeyen enum'da `None`.
    pub fn enum_variants(&self, enum_name: &str) -> Option<&[(String, u64)]> {
        self.enums.get(enum_name).map(Vec::as_slice)
    }

    pub fn push(&mut self) {
        self.frames.push(HashMap::new());
    }

    pub fn pop(&mut self) {
        self.frames.pop();
    }

    /// Yerel adı bağlar; `None` çalışma zamanı değeridir (döngü sayacı,
    /// dizi, port okumasına bağlı `let`).
    pub fn bind(&mut self, name: &str, value: Option<u64>) {
        if let Some(frame) = self.frames.last_mut() {
            frame.insert(name.to_string(), value);
        }
    }

    /// `let ad = <ifade>;` — ifade sabitse değeriyle, değilse bilinmiyor
    /// olarak bağlar. Değer `ad` bağlanmadan ÖNCE hesaplanır.
    pub fn bind_let(&mut self, name: &str, value: &TestExpr) {
        let constant = self.eval(value);
        self.bind(name, constant);
    }

    fn local(&self, name: &str) -> Option<Option<u64>> {
        self.frames.iter().rev().find_map(|f| f.get(name).copied())
    }

    /// Yerel olmayan `ad` üst düzey bir `const` mı? `Some(None)`: var ama
    /// düz literal değil.
    pub fn global(&self, name: &str) -> Option<Option<u64>> {
        if self.local(name).is_some() {
            return None;
        }
        self.globals.get(name).copied()
    }

    fn lookup(&self, name: &str) -> Option<u64> {
        match self.local(name) {
            Some(value) => value,
            None => self.globals.get(name).copied().flatten(),
        }
    }

    /// İfadenin derleme zamanı değeri. Anlam üretilen C++ ile aynıdır:
    /// 64 bitte sarar, 64 ve üstü kaydırma 0 verir; sıfıra bölme sabit
    /// değildir (çalışma zamanında testi düşürür).
    pub fn eval(&self, expr: &TestExpr) -> Option<u64> {
        match &expr.kind {
            TestExprKind::Int(n) => Some(*n),
            TestExprKind::Bool(b) => Some(u64::from(*b)),
            TestExprKind::Var(name) => self.var(name),
            TestExprKind::Variant { enum_name, variant } => {
                self.variant(&enum_name.text, &variant.text)
            }
            TestExprKind::Unary {
                op: TestUnOp::Not,
                operand,
            } => Some(u64::from(self.eval(operand)? == 0)),
            TestExprKind::Binary { op, lhs, rhs } => {
                fold_binary(*op, self.eval(lhs)?, self.eval(rhs)?)
            }
            // Çalışma zamanı okumaları ve toplu/çağrı değerleri sabit değildir.
            TestExprKind::PortRead { .. }
            | TestExprKind::Str(_)
            | TestExprKind::Array(_)
            | TestExprKind::Index { .. }
            | TestExprKind::MemberPath { .. }
            | TestExprKind::Call { .. }
            | TestExprKind::StructLit { .. } => None,
        }
    }

    /// İfadede geçen sabit adları ve değerleri (ilk görülme sırası,
    /// tekil) — tanıda değerin nereden geldiğini göstermek için.
    pub fn bindings_in(&self, expr: &TestExpr) -> Vec<(String, u64)> {
        let mut found = Vec::new();
        self.collect_bindings(expr, &mut found);
        found
    }

    fn collect_bindings(&self, expr: &TestExpr, found: &mut Vec<(String, u64)>) {
        match &expr.kind {
            TestExprKind::Var(name) => {
                if let Some(value) = self.var(name) {
                    if !found.iter().any(|(n, _)| *n == name.text) {
                        found.push((name.text.clone(), value));
                    }
                }
            }
            TestExprKind::Unary { operand, .. } => self.collect_bindings(operand, found),
            TestExprKind::Binary { lhs, rhs, .. } => {
                self.collect_bindings(lhs, found);
                self.collect_bindings(rhs, found);
            }
            // `eval`in katlamadığı biçimler sabit bağlaması göstermez.
            TestExprKind::Int(_)
            | TestExprKind::Bool(_)
            | TestExprKind::PortRead { .. }
            | TestExprKind::Variant { .. }
            | TestExprKind::Str(_)
            | TestExprKind::Array(_)
            | TestExprKind::Index { .. }
            | TestExprKind::MemberPath { .. }
            | TestExprKind::Call { .. }
            | TestExprKind::StructLit { .. } => {}
        }
    }
}

/// Düz literal: `8`, `true` ya da eksi işaretli literal `-1`. Negatif
/// sayı test değerleriyle aynı biçimde 64 bitte sarar (`0 - 1`).
fn plain_literal(src: &SourceFile, expr: Idx<Expr>) -> Option<u64> {
    match &src.exprs[expr].kind {
        ExprKind::IntLit { value, .. } => u64::try_from(*value).ok(),
        ExprKind::BoolLit(b) => Some(u64::from(*b)),
        ExprKind::Unary {
            op: UnOp::Neg,
            operand,
        } => {
            let ExprKind::IntLit { value, .. } = &src.exprs[*operand].kind else {
                return None;
            };
            u64::try_from(*value).ok().map(|v| 0u64.wrapping_sub(v))
        }
        // Düz literal değil: test dili bu const'u sabit saymaz.
        ExprKind::StringLit(_)
        | ExprKind::Path(_)
        | ExprKind::Binary { .. }
        | ExprKind::Unary { .. }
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

#[cfg(test)]
mod tests {
    use super::*;
    use volt_ast::TestStmt;
    use volt_span::SourceMap;

    /// `let` deyimlerini sırayla bağlar, son `dut.d = <ifade>` değerini
    /// hesaplar.
    fn eval_last_set_port(header: &str, body: &str) -> Option<u64> {
        let src = format!(
            "{header}module M {{\n    in d : u8\n    out q : u8\n    q = d\n}}\n\ntest \"t\" {{\n    let dut = M {{ }};\n{body}\n}}\n"
        );
        let mut map = SourceMap::new();
        let fid = map.add_file("m_test.volt", src.clone());
        let parsed = volt_syntax::parser::parse(fid, &src);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let test = parsed
            .ast
            .items
            .iter()
            .find_map(|i| {
                if let ItemKind::Test(t) = &parsed.ast.items_arena[*i].kind {
                    Some(t)
                } else {
                    None
                }
            })
            .expect("test bloğu");
        let mut consts = TestConsts::new(&[&parsed.ast]);
        consts.push();
        let mut last = None;
        for stmt in &test.stmts {
            match stmt {
                TestStmt::LetVar { name, value, .. } => consts.bind_let(&name.text, value),
                TestStmt::SetPort { value, .. } => last = Some(consts.eval(value)),
                TestStmt::LetDut { .. } | TestStmt::Call { .. } | TestStmt::For { .. } => {}
            }
        }
        last.expect("SetPort deyimi")
    }

    #[test]
    fn literal_let_is_constant() {
        assert_eq!(
            eval_last_set_port("", "    let n = 8;\n    dut.d = n;"),
            Some(8)
        );
    }

    #[test]
    fn let_chain_folds_through_earlier_constants() {
        let body = "    let n = 8;\n    let m = n + 1;\n    let k = m * 2;\n    dut.d = k - n;";
        assert_eq!(eval_last_set_port("", body), Some(10));
    }

    #[test]
    fn top_level_literal_const_is_visible() {
        let header = "const LIMIT : u8 = 9\n\n";
        assert_eq!(
            eval_last_set_port(header, "    let k = LIMIT;\n    dut.d = k + 1;"),
            Some(10)
        );
    }

    #[test]
    fn computed_top_level_const_is_known_but_not_constant() {
        let header = "const A : u8 = 4\nconst B : u8 = A + 1\n\n";
        let src_value = eval_last_set_port(header, "    dut.d = B;");
        assert_eq!(src_value, None);
    }

    #[test]
    fn port_read_poisons_every_dependent_binding() {
        let body = "    let x = dut.q;\n    let y = x + 1;\n    dut.d = y;";
        assert_eq!(eval_last_set_port("", body), None);
    }

    #[test]
    fn division_by_zero_is_left_to_the_run() {
        let body = "    let z = 0;\n    let bad = 4 / z;\n    dut.d = bad;";
        assert_eq!(eval_last_set_port("", body), None);
    }

    #[test]
    fn runtime_local_shadows_a_global_constant() {
        // Arrange
        let mut consts = TestConsts::default();
        consts.globals.insert("N".to_string(), Some(3));
        consts.push();

        // Act + Assert: döngü sayacı `N` üst düzey sabiti gizler.
        assert_eq!(consts.global("N"), Some(Some(3)));
        consts.push();
        consts.bind("N", None);
        assert_eq!(consts.global("N"), None);
        assert_eq!(consts.lookup("N"), None);
        consts.pop();
        assert_eq!(consts.lookup("N"), Some(3));
    }

    #[test]
    fn inner_frame_bindings_end_with_the_block() {
        let mut consts = TestConsts::default();
        consts.push();
        consts.bind("outer", Some(1));
        consts.push();
        consts.bind("inner", Some(2));
        assert_eq!(consts.lookup("outer"), Some(1));
        assert_eq!(consts.lookup("inner"), Some(2));
        consts.pop();
        assert_eq!(consts.lookup("inner"), None);
    }

    #[test]
    fn bind_without_a_frame_is_ignored() {
        let mut consts = TestConsts::default();
        consts.bind("n", Some(1));
        assert_eq!(consts.lookup("n"), None);
    }
}
