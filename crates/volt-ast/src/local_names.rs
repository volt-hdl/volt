//! Blok yerellerinin iç adı (#154, #714).
//!
//! Derleyici kaynakta yazılmayan adlar üretir: struct sinyalinin yaprağı
//! (`p_x`, ADR-0077 Karar 5), bundle portunun düz portu (`aw_addr`,
//! ADR-0039), `@mmio` register'ı (`mmio_control`, ADR-0044), çift yönlü
//! portun sürücü register'ı (`dq_oe`, ADR-0051), pipeline sınır register'ı
//! (`a_x_r`, ADR-0038). Bu adları anan yolu derleyici yazar ve yol üretilen
//! bildirime aittir; aynı adlı bir blok `let`'i ya da döngü değişkeni onu
//! yakalamamalıdır (name-resolution.md §2: ad kendi bildirimine bağlanır).
//!
//! Kural: üretilen bir adla karışabilecek blok yereli, yolları yazılmadan
//! önce iç adına çevrilir. İç ad yazılan ada [`LOCAL_MARK`] ile başlayan bir
//! ek koyar; işaret kaynakta bir adın parçası olamaz, bu yüzden iç ad ne
//! yazılan ne de üretilen bir adla çakışır. Kullanıcı iç adı görmez: tanılar
//! ve SV adı yazılan addan gelir ([`written_name`]); SV'de çakışan yerel
//! sv-mapping.md §19 ile `<ad>_2`, `<ad>_3` olur.

use std::collections::{HashMap, HashSet};

use volt_span::Span;

use crate::struct_layout::leaf_signal;
use crate::visit::expr_children;
use crate::{
    Block, BlockStmt, ElseBranch, Expr, ExprKind, ForStmt, GenericArg, Idx, IfStmt, LValue,
    LValueSuffix, MatchArmBody, Name, Path, Pattern, PatternArgs, PatternKind, SourceFile, Stmt,
    StmtKind, TypeRef, TypeRefKind,
};

/// İç adın ekini yazılan addan ayıran işaret.
const LOCAL_MARK: char = '#';

/// Adın kaynakta yazılan biçimi (iç adın eki atılmış).
pub fn written_name(name: &str) -> &str {
    name.split_once(LOCAL_MARK).map_or(name, |(w, _)| w)
}

/// Struct sinyali `base`'in `path` yolundaki yaprağının adı. Blok
/// yerelinin yaprağı yerelin ekini taşır: iki ayrı `let`'in yaprakları,
/// yazılan adları aynı olsa da ayrı adlardır.
pub fn leaf_name(base: &str, path: &[String]) -> String {
    match base.split_once(LOCAL_MARK) {
        Some((written, tag)) => format!("{}{LOCAL_MARK}{tag}", leaf_signal(written, path)),
        None => leaf_signal(base, path),
    }
}

/// Hangi yerellerin iç ad aldığı.
enum Which<'a> {
    /// Adı üretilen adlardan biri olanlar; aynı adlı yereller aynı iç adı
    /// alır, aralarındaki gölgeleme değişmez.
    Clashing(&'a HashSet<String>),
    /// Hepsi, her bildirim ayrı bir adla: ada göre tutulan bir tablo
    /// bildirime göre tutulmuş olur. `root_paths` kök kapsamda çözülür,
    /// yereller onları gölgelemez (ADR-0081 Karar 12.1).
    Each {
        count: usize,
        root_paths: &'a HashSet<Idx<Expr>>,
    },
}

/// Blok yerellerini iç adlarına çeviren geçit.
pub struct LocalRenamer<'a> {
    ast: &'a mut SourceFile,
    which: Which<'a>,
    /// Görünen yereller, dıştan içe: yazılan ad → iç ad.
    scopes: Vec<HashMap<String, String>>,
}

impl<'a> LocalRenamer<'a> {
    /// Adı `generated`'da olan yerelleri çevirir.
    pub fn clashing(ast: &'a mut SourceFile, generated: &'a HashSet<String>) -> Self {
        LocalRenamer {
            ast,
            which: Which::Clashing(generated),
            scopes: Vec::new(),
        }
    }

    /// Her yereli kendi adına çevirir; `root_paths`'teki yollar kalır.
    pub fn each(ast: &'a mut SourceFile, root_paths: &'a HashSet<Idx<Expr>>) -> Self {
        LocalRenamer {
            ast,
            which: Which::Each {
                count: 0,
                root_paths,
            },
            scopes: Vec::new(),
        }
    }

    /// Modül düzeyi deyimlerin blokları.
    pub fn stmts(&mut self, body: &[Idx<Stmt>]) {
        for &s in body {
            let mut kind = std::mem::replace(&mut self.ast.stmts[s].kind, StmtKind::Error);
            self.stmt(&mut kind);
            self.ast.stmts[s].kind = kind;
        }
    }

    fn stmt(&mut self, kind: &mut StmtKind) {
        match kind {
            StmtKind::Reg(r) => self.expr(r.init),
            StmtKind::Let(l) => self.expr(l.value),
            StmtKind::Assign(a) => {
                self.lvalue(&mut a.lhs);
                self.expr(a.rhs);
            }
            StmtKind::Instance(i) => {
                for b in &i.bindings {
                    self.expr(b.value);
                }
            }
            StmtKind::On(on) => self.block(on.body),
            StmtKind::Comb(b) => self.block(*b),
            StmtKind::For(f) => self.for_stmt(f),
            StmtKind::Expr(e) => self.expr(*e),
            StmtKind::Wire(_) | StmtKind::Error => {}
        }
    }

    /// Pipeline aşamasının gövdesi: üst düzey `let`'leri yerel değil aşama
    /// değeridir (ADR-0038), adları kalır.
    pub fn stage_body(&mut self, body: Idx<Block>) {
        let mut stmts = std::mem::take(&mut self.ast.blocks[body].stmts);
        for s in &mut stmts {
            match s {
                BlockStmt::Let(l) => {
                    if let Some(t) = l.ty {
                        self.type_ref(t);
                    }
                    self.expr(l.value);
                }
                other => self.block_stmt(other),
            }
        }
        self.ast.blocks[body].stmts = stmts;
    }

    fn block(&mut self, b: Idx<Block>) {
        let mut stmts = std::mem::take(&mut self.ast.blocks[b].stmts);
        self.scopes.push(HashMap::new());
        for s in &mut stmts {
            self.block_stmt(s);
        }
        self.ast.blocks[b].stmts = stmts;
        if let Some(tail) = self.ast.blocks[b].tail {
            self.expr(tail);
        }
        self.scopes.pop();
    }

    fn block_stmt(&mut self, s: &mut BlockStmt) {
        match s {
            BlockStmt::NonBlockAssign { lhs, rhs, .. }
            | BlockStmt::BlockAssign { lhs, rhs, .. } => {
                self.lvalue(lhs);
                self.expr(*rhs);
            }
            BlockStmt::If(i) => self.if_stmt(i),
            BlockStmt::Match(m) => {
                self.expr(m.scrutinee);
                for arm in &m.arms {
                    self.pattern(arm.pattern);
                    if let Some(g) = arm.guard {
                        self.expr(g);
                    }
                    match arm.body {
                        MatchArmBody::Block(b) => self.block(b),
                        MatchArmBody::Expr(e) => self.expr(e),
                    }
                }
            }
            // Değer, ad kapsama girmeden önce çözülür (`let a = a + 1`).
            BlockStmt::Let(l) => {
                if let Some(t) = l.ty {
                    self.type_ref(t);
                }
                self.expr(l.value);
                self.declare(&mut l.name);
            }
            BlockStmt::For(f) => self.for_stmt(f),
            BlockStmt::Error => {}
        }
    }

    fn if_stmt(&mut self, i: &IfStmt) {
        self.expr(i.cond);
        self.block(i.then_block);
        match &i.else_branch {
            Some(ElseBranch::Block(b)) => self.block(*b),
            Some(ElseBranch::If(n)) => self.if_stmt(n),
            None => {}
        }
    }

    fn for_stmt(&mut self, f: &mut ForStmt) {
        self.expr(f.start);
        self.expr(f.end);
        self.scopes.push(HashMap::new());
        self.declare(&mut f.var);
        self.block(f.body);
        self.scopes.pop();
    }

    fn declare(&mut self, name: &mut Name) {
        let Some(scope) = self.scopes.last_mut() else {
            return;
        };
        let inner = match &mut self.which {
            Which::Clashing(generated) => {
                if !generated.contains(&name.text) {
                    return;
                }
                format!("{}{LOCAL_MARK}", name.text)
            }
            Which::Each { count, .. } => {
                *count += 1;
                format!("{}{LOCAL_MARK}{count}", name.text)
            }
        };
        scope.insert(std::mem::replace(&mut name.text, inner.clone()), inner);
    }

    fn inner_name(&self, name: &str) -> Option<String> {
        self.scopes.iter().rev().find_map(|s| s.get(name)).cloned()
    }

    fn lvalue(&mut self, lv: &mut LValue) {
        for s in &lv.suffixes {
            match s {
                LValueSuffix::Index(e) => self.expr(*e),
                LValueSuffix::Range { hi, lo } => {
                    self.expr(*hi);
                    self.expr(*lo);
                }
                LValueSuffix::PartSelect { start, width, .. } => {
                    self.expr(*start);
                    self.expr(*width);
                }
                LValueSuffix::Field(_) => {}
            }
        }
        // `dq.drive(v)`'nin hedefi `dq_oe` üretilen addır, yazılan değil.
        if self.ast.generate.is_synthetic_target(lv.base.span) {
            return;
        }
        if let Some(inner) = self.inner_name(&lv.base.text) {
            lv.base.text = inner;
        }
    }

    /// Yolun kökü yerelse iç adı alır. Takma adla bağlanmış yol kök
    /// öğenindir; öğenin gerçek adını taşıyan yerel onu yakalamaz
    /// ([`SourceFile::is_alias_use`], ADR-0181).
    fn path(&self, p: &mut Path) {
        let local = p.segments.first().filter(|s| !self.ast.is_alias_use(s));
        if let Some(inner) = local.and_then(|s| self.inner_name(&s.text)) {
            p.segments[0].text = inner;
        }
    }

    fn expr(&mut self, e: Idx<Expr>) {
        if matches!(&self.which, Which::Each { root_paths, .. } if root_paths.contains(&e)) {
            return;
        }
        let mut kind = std::mem::replace(&mut self.ast.exprs[e].kind, ExprKind::Error);
        match &mut kind {
            ExprKind::Path(p) => self.path(p),
            ExprKind::StructLit { path, .. } => self.path(path),
            ExprKind::Cast { ty, .. } => self.type_ref(*ty),
            ExprKind::Match { arms, .. } => {
                for a in arms {
                    self.pattern(a.pattern);
                    // `match` ifadesinin blok kolu `expr_children`'da yoktur.
                    if let MatchArmBody::Block(b) = a.body {
                        self.block(b);
                    }
                }
            }
            _ => {}
        }
        for c in expr_children(&kind) {
            self.expr(c);
        }
        self.ast.exprs[e].kind = kind;
    }

    /// Tip ve desendeki ad derleme zamanı sabitidir. Üretici (`Each`)
    /// denetimden geçmiş ağaçta koşar: oradaki yollar kök const'lardır,
    /// yerel onları gölgelemez. Ayrıştırıcıda (`Clashing`) ad yerelse tanı
    /// alacaktır; iç adı almazsa üretilen ada bağlanır ve tanı onu anlatır.
    fn type_ref(&mut self, t: Idx<TypeRef>) {
        if matches!(self.which, Which::Each { .. }) {
            return;
        }
        let mut kind = std::mem::replace(&mut self.ast.types[t].kind, TypeRefKind::Error);
        match &mut kind {
            TypeRefKind::Bits(e) | TypeRefKind::UIntN(e) | TypeRefKind::SIntN(e) => self.expr(*e),
            TypeRefKind::Array { elem, len } => {
                self.type_ref(*elem);
                self.expr(*len);
            }
            TypeRefKind::Tuple(items) => {
                for &i in items.iter() {
                    self.type_ref(i);
                }
            }
            TypeRefKind::Path { path, args } => {
                self.path(path);
                for a in args {
                    match a {
                        GenericArg::Type(t) => self.type_ref(*t),
                        GenericArg::Const(e) => self.expr(*e),
                    }
                }
            }
            TypeRefKind::Bool
            | TypeRefKind::Clock
            | TypeRefKind::Reset(_)
            | TypeRefKind::UInt(_)
            | TypeRefKind::SInt(_)
            | TypeRefKind::Trit
            | TypeRefKind::Error => {}
        }
        self.ast.types[t].kind = kind;
    }

    fn pattern(&mut self, p: Idx<Pattern>) {
        if matches!(self.which, Which::Each { .. }) {
            return;
        }
        let mut kind = std::mem::replace(&mut self.ast.patterns[p].kind, PatternKind::Error);
        match &mut kind {
            PatternKind::Literal(e) => self.expr(*e),
            PatternKind::Path { path, args } => {
                self.path(path);
                match args {
                    Some(PatternArgs::Tuple(items)) => {
                        for &i in items.iter() {
                            self.pattern(i);
                        }
                    }
                    Some(PatternArgs::Struct(fields)) => {
                        for i in fields.iter().filter_map(|f| f.pattern) {
                            self.pattern(i);
                        }
                    }
                    None => {}
                }
            }
            PatternKind::Tuple(items) | PatternKind::Or(items) => {
                for &i in items.iter() {
                    self.pattern(i);
                }
            }
            PatternKind::Wildcard | PatternKind::Error => {}
        }
        self.ast.patterns[p].kind = kind;
    }
}

impl crate::GenerateInfo {
    /// `span`'deki atama hedefinin adını derleyici yazdı
    /// ([`crate::GenerateInfo::synthetic_targets`]).
    pub fn add_synthetic_target(&mut self, span: Span) {
        self.synthetic_targets.insert(span.with_ctx(0));
    }

    /// Açılımın kopyaları yalnız `Span.ctx`'leriyle ayrışır.
    fn is_synthetic_target(&self, span: Span) -> bool {
        self.synthetic_targets.contains(&span.with_ctx(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_written_name_drops_the_tag() {
        assert_eq!(written_name("p_x"), "p_x");
        assert_eq!(written_name("p_x#1"), "p_x");
        assert_eq!(written_name("aw_addr##3"), "aw_addr");
    }

    #[test]
    fn a_leaf_keeps_the_tag_of_its_local() {
        let path = |p: &[&str]| p.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
        assert_eq!(leaf_name("p", &path(&["i", "x"])), "p_i_x");
        // `p` + `x_y` ile `p_x` + `y` aynı yazılan ada iner, iç adları ayrıdır.
        assert_eq!(leaf_name("p#1", &path(&["x_y"])), "p_x_y#1");
        assert_eq!(leaf_name("p_x#2", &path(&["y"])), "p_x_y#2");
        assert_eq!(leaf_name("p##3", &path(&["x"])), "p_x##3");
    }
}
