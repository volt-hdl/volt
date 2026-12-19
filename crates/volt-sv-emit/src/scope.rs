//! Üreticinin ad çözümü (name-resolution.md §2, §3.1; ADR-0081 Karar
//! 12.1 ve sonundaki "Ek: Üreticinin ad çözümü", #128).
//!
//! Emitter volt-hir'in çözüm tablosunu görmez (`emit_unit` yalnız AST
//! alır); tek parçalı bir değer yolunun hangi tanıma bağlandığını burada,
//! şartnamenin kapsam zinciriyle bulur: içten dışa blok kapsamları (süreç
//! yerelleri ve döngü değişkenleri, iç içe geçme sırasıyla), modül
//! kapsamı (port, reg, tel, modül `let`'i, örnek), kök kapsam (const).
//! Adı çözen her yer [`Emitter::resolve`]'den geçer; kendi sırasıyla
//! tabloya bakan yer kalmaz.
//!
//! **Kök kapsamlı yollar.** Bazı yollar kullanıldıkları yerin kapsamında
//! değil kök kapsamda çözülür; [`Emitter::resolve`] onlarda yereli, döngü
//! değişkenini ve modül adını atlar:
//! - açılmış fn gövdesinin const'a bağlı yolları (açılım notu,
//!   ADR-0081 Karar 12.1: fn kapsamının ebeveyni kök kapsamdır);
//! - fn bildiriminin tip ifadeleri (`uint<W>`) ve desenleri (`K =>`):
//!   açılım onları kopyalamaz, kaynak düğümleri doğrudan kullanılır;
//! - const öğelerinin değer ve tip ifadeleri (`const J = I + 1`): const
//!   kök kapsamda tanımlıdır, değeri kullanıldığı döngüde değişmez;
//! - takma adla yazılıp gerçek öğeye bağlanmış yollar (`use a::X as J`,
//!   ADR-0181): metin gerçek addır, aynı adlı yerel onu yakalamaz.

use std::collections::HashSet;

use volt_ast::visit::expr_children;
use volt_ast::{
    Block, BlockStmt, ElseBranch, Expr, ExprKind, GenericArg, Idx, IfStmt, ItemKind, MatchArmBody,
    ModuleDecl, Pattern, PatternArgs, PatternKind, SourceFile, StmtKind, TypeRef, TypeRefKind,
};

use crate::Emitter;

/// Tek parçalı bir değer yolunun bu noktadaki çözümü.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Res {
    /// Süreç yereli (blok `let`'i): `proc.locals` indeksi.
    Local(usize),
    /// Açılmakta olan döngünün değişkeni: bu yinelemedeki değeri.
    Loop(i128),
    /// Modül adı: port, reg, tel, modül `let`'i, örnek.
    Module,
    /// Üst düzey const: bildirilen tipi ve değer ifadesi.
    Const { ty: Idx<TypeRef>, value: Idx<Expr> },
    /// Tek parçalı yol değil ya da hiçbir tanıma bağlanmıyor (enum
    /// varyantı, yerleşik adı, HIR'ın zaten tanıladığı tanımsız ad).
    Unbound,
}

impl<'a> Emitter<'a> {
    /// `idx` yolunun bu noktadaki çözümü (name-resolution.md §3.1: kapsam
    /// zinciri içten dışa). Kök kapsamlı yolda ([`root_scoped_paths`])
    /// blok ve modül kapsamları atlanır.
    pub(crate) fn resolve(&self, idx: Idx<Expr>) -> Res {
        let Some(name) = self.ast.path_name(idx) else {
            return Res::Unbound;
        };
        if let Some(name) = self.ast.local_name_in(&self.root_paths, idx) {
            if let Some(res) = self.resolve_block(name) {
                return res;
            }
            if self.symbols.contains_key(name)
                || self.builtin_insts.contains_key(name)
                || self.user_insts.contains_key(name)
            {
                return Res::Module;
            }
        }
        match self.consts.get(name) {
            Some(&(ty, value)) => Res::Const { ty, value },
            None => Res::Unbound,
        }
    }

    /// Blok kapsamları: en içteki süreç yereli ya da döngü değişkeni.
    /// Döngü değişkeni, döngü başladığında açık olan blokların yerellerini
    /// gölgeler; döngü gövdesinde (ve daha içte) bildirilen yerel onu
    /// gölgeler.
    fn resolve_block(&self, name: &str) -> Option<Res> {
        let local = self.local_frame(name);
        let lv = self.innermost_loop_var(name);
        match (local, lv) {
            (Some((frame, _)), Some(l)) if frame < l.frame => Some(Res::Loop(l.value)),
            (Some((_, i)), _) => Some(Res::Local(i)),
            (None, Some(l)) => Some(Res::Loop(l.value)),
            (None, None) => None,
        }
    }

    /// `name` adlı en içteki açık döngü değişkeni.
    fn innermost_loop_var(&self, name: &str) -> Option<&LoopVar> {
        self.loop_vars.iter().rev().find(|l| l.name == name)
    }

    /// Yol bir döngü değişkenine bağlanıyorsa o değişkenin bildirildiği
    /// konum: sabit gölgesinin yineleme zinciri için (#644).
    #[cfg(feature = "const-shadow")]
    pub(crate) fn loop_var_declared(&self, idx: Idx<Expr>) -> Option<volt_span::Span> {
        let Res::Loop(_) = self.resolve(idx) else {
            return None;
        };
        let name = self.ast.local_name_in(&self.root_paths, idx)?;
        self.innermost_loop_var(name).map(|l| l.declared)
    }

    /// Yol bir modül adına bağlanıyorsa adı (dizi, örnek ve sinyal
    /// tablolarının anahtarı).
    pub(crate) fn module_path(&self, idx: Idx<Expr>) -> Option<&'a str> {
        (self.resolve(idx) == Res::Module)
            .then(|| crate::path_single(self.ast, idx))
            .flatten()
    }

    /// Yol bir const'a bağlanıyorsa (ad, tip, değer).
    pub(crate) fn const_path(&self, idx: Idx<Expr>) -> Option<(&'a str, Idx<TypeRef>, Idx<Expr>)> {
        match self.resolve(idx) {
            Res::Const { ty, value } => Some((self.ast.path_name(idx)?, ty, value)),
            Res::Local(_) | Res::Loop(_) | Res::Module | Res::Unbound => None,
        }
    }
}

/// Ortak sabit değerlendiricide (`volt_ast::const_eval`) adlar bu
/// noktanın kapsam zinciriyle çözülür: döngü değişkeni değerini, üst düzey
/// const değer ifadesini verir; yerel ve modül adı sabit değildir.
impl volt_ast::const_eval::Scope for Emitter<'_> {
    fn bind(&self, path: Idx<Expr>) -> volt_ast::const_eval::Binding {
        use volt_ast::const_eval::Binding;
        match self.resolve(path) {
            Res::Loop(v) => Binding::Value(v),
            Res::Const { ty, value } => Binding::Const { ty, value },
            Res::Local(_) | Res::Module | Res::Unbound => Binding::Other,
        }
    }
}

/// Açılmakta olan döngünün değişkeni.
#[derive(Debug, Clone)]
pub(crate) struct LoopVar {
    pub(crate) name: String,
    pub(crate) value: i128,
    /// Döngü başladığında açık blok kapsamı sayısı: gövdenin kapsamı bu
    /// indekstedir.
    pub(crate) frame: usize,
    /// Değişkenin bildirildiği konum (`ForStmt::var`): sabit gölgesinin
    /// yineleme zincirinde değişkenin kimliği (#644, ADR-0182).
    #[cfg(feature = "const-shadow")]
    pub(crate) declared: volt_span::Span,
}

/// Birimin kök kapsamlı yolları: const öğelerinin değer ve tip
/// ifadelerindeki bütün tek parçalı yollar; fn bildirimlerinin tip ve
/// desen ifadelerindeki yollar (gövde ifadelerininkini açılım işaretler).
pub(crate) fn root_scoped_paths(ast: &SourceFile) -> HashSet<Idx<Expr>> {
    let mut w = RootWalker {
        ast,
        out: HashSet::new(),
    };
    for &item in &ast.items {
        match &ast.items_arena[item].kind {
            ItemKind::Const(c) => {
                w.ty(c.ty);
                w.expr(c.value, true);
            }
            ItemKind::Fn(f) => {
                for p in &f.params {
                    w.ty(p.ty);
                }
                if let Some(t) = f.return_ty {
                    w.ty(t);
                }
                let block = &ast.blocks[f.body];
                for s in &block.stmts {
                    if let volt_ast::BlockStmt::Let(l) = s {
                        if let Some(t) = l.ty {
                            w.ty(t);
                        }
                        w.expr(l.value, false);
                    }
                }
                if let Some(tail) = block.tail {
                    w.expr(tail, false);
                }
            }
            ItemKind::Module(_)
            | ItemKind::Domain(_)
            | ItemKind::Struct(_)
            | ItemKind::Enum(_)
            | ItemKind::TypeAlias(_)
            | ItemKind::Extern(_)
            | ItemKind::Test(_)
            | ItemKind::Error => {}
        }
    }
    w.out
}

/// Modülün tip ve desen ifadelerindeki tek parçalı yollar. Genişlik ve
/// desen derleme zamanı sabitidir; sinyal ya da döngü değişkeni orada
/// E2021'dir, yani bu yollar yalnız kök kapsamın const'larıdır.
pub(crate) fn type_paths(ast: &SourceFile, m: &ModuleDecl) -> Vec<Idx<Expr>> {
    let mut w = RootWalker {
        ast,
        out: HashSet::new(),
    };
    for p in &m.ports {
        w.ty(p.ty);
    }
    for &stmt in &m.body {
        match &ast.stmts[stmt].kind {
            StmtKind::Reg(r) => {
                if let Some(t) = r.ty {
                    w.ty(t);
                }
            }
            StmtKind::Wire(x) => w.ty(x.ty),
            StmtKind::Let(l) => {
                if let Some(t) = l.ty {
                    w.ty(t);
                }
            }
            StmtKind::Instance(i) => w.args(&i.generic_args),
            StmtKind::On(on) => w.block(on.body),
            StmtKind::Comb(b) => w.block(*b),
            StmtKind::For(f) => w.block(f.body),
            StmtKind::Assign(_) | StmtKind::Expr(_) | StmtKind::Error => {}
        }
    }
    for root in crate::structs::prim::module_roots(ast, m) {
        w.expr(root, false);
    }
    w.out.into_iter().collect()
}

struct RootWalker<'s> {
    ast: &'s SourceFile,
    out: HashSet<Idx<Expr>>,
}

impl RootWalker<'_> {
    /// `all`: ağaçtaki her yol kök kapsamlı (const değeri, tip ve desen
    /// ifadesi); değilse yalnız tiplere ve desenlere inilir (fn gövdesi —
    /// parametre ve `let` bağlamalarını açılım çözer).
    fn expr(&mut self, root: Idx<Expr>, all: bool) {
        let mut stack = vec![root];
        while let Some(e) = stack.pop() {
            let kind = &self.ast.exprs[e].kind;
            match kind {
                ExprKind::Path(p) if all && p.segments.len() == 1 => {
                    self.out.insert(e);
                }
                ExprKind::Cast { ty, .. } => self.ty(*ty),
                ExprKind::Match { arms, .. } => {
                    for arm in arms {
                        self.pattern(arm.pattern);
                    }
                }
                ExprKind::IntLit { .. }
                | ExprKind::BoolLit(_)
                | ExprKind::StringLit(_)
                | ExprKind::Path(_)
                | ExprKind::Binary { .. }
                | ExprKind::Unary { .. }
                | ExprKind::Index { .. }
                | ExprKind::Range { .. }
                | ExprKind::PartSelect { .. }
                | ExprKind::Field { .. }
                | ExprKind::Call { .. }
                | ExprKind::If { .. }
                | ExprKind::StructLit { .. }
                | ExprKind::ArrayLit(_)
                | ExprKind::TupleLit(_)
                | ExprKind::Concat(_)
                | ExprKind::Todo { .. }
                | ExprKind::Error => {}
            }
            stack.extend(expr_children(kind));
        }
    }

    fn ty(&mut self, t: Idx<TypeRef>) {
        match &self.ast.types[t].kind {
            TypeRefKind::Bits(e) | TypeRefKind::UIntN(e) | TypeRefKind::SIntN(e) => {
                self.expr(*e, true);
            }
            TypeRefKind::Array { elem, len } => {
                self.ty(*elem);
                self.expr(*len, true);
            }
            TypeRefKind::Tuple(items) => {
                for &i in items {
                    self.ty(i);
                }
            }
            TypeRefKind::Path { args, .. } => self.args(args),
            TypeRefKind::Bool
            | TypeRefKind::Clock
            | TypeRefKind::Reset(_)
            | TypeRefKind::UInt(_)
            | TypeRefKind::SInt(_)
            | TypeRefKind::Trit
            | TypeRefKind::Error => {}
        }
    }

    fn args(&mut self, args: &[GenericArg]) {
        for a in args {
            match a {
                GenericArg::Type(t) => self.ty(*t),
                GenericArg::Const(e) => self.expr(*e, true),
            }
        }
    }

    /// Bloğun `let` tipleri ve deyim `match`'lerinin desenleri.
    fn block(&mut self, b: Idx<Block>) {
        for s in &self.ast.blocks[b].stmts {
            match s {
                BlockStmt::Let(l) => {
                    if let Some(t) = l.ty {
                        self.ty(t);
                    }
                }
                BlockStmt::If(i) => self.if_stmt(i),
                BlockStmt::Match(m) => {
                    for arm in &m.arms {
                        self.pattern(arm.pattern);
                        if let MatchArmBody::Block(b) = arm.body {
                            self.block(b);
                        }
                    }
                }
                BlockStmt::For(f) => self.block(f.body),
                BlockStmt::NonBlockAssign { .. }
                | BlockStmt::BlockAssign { .. }
                | BlockStmt::Error => {}
            }
        }
    }

    fn if_stmt(&mut self, i: &IfStmt) {
        self.block(i.then_block);
        match &i.else_branch {
            Some(ElseBranch::Block(b)) => self.block(*b),
            Some(ElseBranch::If(n)) => self.if_stmt(n),
            None => {}
        }
    }

    fn pattern(&mut self, p: Idx<Pattern>) {
        match &self.ast.patterns[p].kind {
            PatternKind::Literal(e) => self.expr(*e, true),
            PatternKind::Tuple(items) | PatternKind::Or(items) => {
                for &i in items {
                    self.pattern(i);
                }
            }
            PatternKind::Path {
                args: Some(PatternArgs::Tuple(items)),
                ..
            } => {
                for &i in items {
                    self.pattern(i);
                }
            }
            PatternKind::Path {
                args: Some(PatternArgs::Struct(fields)),
                ..
            } => {
                for f in fields {
                    if let Some(i) = f.pattern {
                        self.pattern(i);
                    }
                }
            }
            PatternKind::Wildcard | PatternKind::Path { args: None, .. } | PatternKind::Error => {}
        }
    }
}
