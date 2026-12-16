//! Modül derin klonu + generic parametre ikamesi (ADR-0041) ve modül
//! düzeyi `for` yinelemesinin klonu (ADR-0056).
//!
//! Şablon modülün her düğümü YENİ arena düğümlerine kopyalanır; span'ler
//! korunur ki tanılar kullanıcının yazdığı satırı göstersin. Tek
//! segmentli bir ad kapsam zincirinde ([`Scopes`]) çözülür: bir const
//! generic parametreye ya da açılan döngü değişkenine bağlanıyorsa
//! değerin `IntLit`'i olur, açılan gövdenin `let`'ine bağlanıyorsa
//! yineleme sonekli adı alır; iç kapsamda yeniden bildirilmiş ad (blok
//! `let`'i, iç döngü değişkeni) dokunulmadan kalır (name-resolution.md
//! §2, §6; #130). Tip konumunda çıplak bir parametre adı (`Foo<TAPS>` →
//! parser `GenericArg::Type`) da aynı çözümle sabit argümana dönüşür; iç
//! içe generic örneklemeler böylece sonraki turda literal argümanla
//! yakalanır.

use std::collections::HashMap;
use std::sync::Arc;

use volt_diagnostics::Diagnostic;
use volt_span::Span;

use super::budget::{AstWriter, ExpansionBudget};
use super::scope::{loop_var_pattern_error, shadowing_warning, ArgValue, Binding, Entry, Scopes};
use volt_ast::local_names::written_name;
use volt_ast::{
    ArrayLitKind, AttrArg, Attribute, Block, BlockStmt, BundleOrigin, Contract, DeclassifySite,
    ElseBranch, Expr, ExprKind, FieldInit, ForStmt, GenericArg, Idx, IfStmt, InstanceDecl, LValue,
    LValueSuffix, LetDecl, LoopLiteral, MatchStmt, ModuleDecl, Name, NumBase, OnBlock, OnTrigger,
    Path, Port, PortBinding, RegDecl, SourceFile, Stmt, StmtKind, TypeRef, TypeRefKind, WireDecl,
};

/// Klonlanan bloğun rolü: içindeki bildirimlerin bağını belirler.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum BlockRole {
    /// `on`/`comb` gövdesi, `if`/`else` dalı, kol gövdesi: çözücü (HIR)
    /// bildirimleri olduğu gibi görür.
    Plain,
    /// Henüz açılmamış bir modül düzeyi `for`'un gövdesi: bildirimleri
    /// kendi açılımında yeniden adlanır, çözücü onları bu adla görmez.
    ModuleFor,
    /// Şu an açılan yinelemenin gövdesi: `let`'ler yineleme adını alır.
    Iteration,
}

impl BlockRole {
    /// Bu bloğun içindeki `for` modül düzeyi mi (açılımda açılır)?
    fn module_level(self) -> bool {
        !matches!(self, BlockRole::Plain)
    }
}

/// Bir yolun ikamesi.
enum Use {
    /// Literal: (negatif mi, büyüklük). Generic argüman 2^128 - 1'e kadar
    /// çıkar, `i128`'e sığmayabilir (#207).
    Literal(bool, u128),
    /// Const generic parametre: değeri ve bildirilen tipi (#468: literal
    /// tipini yan tabloda taşır, `GenerateInfo::generic_literals`).
    Generic(ArgValue, Idx<TypeRef>),
    Rename(String),
    Keep,
}

pub(super) struct Cloner<'a> {
    /// Yazma kapısı (ADR-0068 §6): her yazım açılım bütçesinden düşer.
    pub(super) ast: AstWriter<'a>,
    /// Monomorf bağlamı: klonlanan her span bu etiketi taşır (ADR-0041),
    /// resolve'un Span anahtarlı tabloları klonlar arasında çakışmaz.
    ctx: u16,
    /// Klonlanan yerin kapsam zinciri: generic parametreler, açılan döngü
    /// değişkeni, gövdenin `let`'leri ve klonlanırken bildirilen her ad.
    scopes: Scopes,
    /// Const generic parametrelerin bildirilen tipleri (ad → şablondaki tip
    /// referansı). Generic bağ yalnız en dış kapsamdadır
    /// ([`Cloner::with_generics`]), ad ile aranır.
    generic_types: HashMap<String, Idx<TypeRef>>,
    /// Döngü açılımı (ADR-0056): gövdede bildirilen isim → yineleme
    /// sonekli adı (`pe` → `pe_0`). Yalnız yineleme gövdesinin
    /// ([`BlockRole::Iteration`]) bildirimlerine ve onlara bağlanan
    /// yollara uygulanır; alan ve port adlarına dokunmaz.
    rename: HashMap<String, String>,
    /// Her iki operandı literale inen aritmetik katlanır (`0*4+1` → `1`);
    /// yalnız döngü açılımında açık — SV çıktısı okunur kalsın.
    fold: bool,
    /// Az önce kurulan tür pozitif değerli bir generic parametrenin
    /// literaliyse onun bildirilen tipi: `clone_expr` düğümü ayırınca yan
    /// tabloya yazar ([`Cloner::subst_generic`]).
    pending_generic: Option<Idx<TypeRef>>,
    /// Az önce kurulan tür döngü değişkeninin literali ya da onunla kurulan
    /// katlanmış aritmetikse: `clone_expr` düğümü ayırınca yan tabloya
    /// yazar (`GenerateInfo::loop_literals`, #635).
    pending_loop: Option<LoopLiteral>,
    /// Hata kurtarma düğümü (`Error` türü) klonlandı: şablon zaten
    /// tanılanmış, açıcı onu yeniden çoğaltmaz (ADR-0068 §6).
    saw_recovery: bool,
    /// Açılımın kendisinin vermesi gereken tanılar (çözücü görmez): W1002
    /// ve döngü değişkeni deseni E1015. `Some(ctx)`: açık; tanının span'i
    /// `for` deyiminin bağlamını taşır (yineleme notu almaz). Bir `for`
    /// için yalnız ilk yinelemenin klonu açar.
    lint: Option<u16>,
    diagnostics: Vec<Diagnostic>,
    /// `declassify` kaydı klona geçen şablon düğümleri (#212). Açıcı
    /// onları şablonun ölümünde tablodan düşürür: şablonun düğümü
    /// tasarımda yok, W3008'i kopyaları verir.
    copied_declassify: Vec<Idx<Expr>>,
}

impl<'a> Cloner<'a> {
    pub(super) fn new(ast: &'a mut SourceFile, budget: &'a mut ExpansionBudget, ctx: u16) -> Self {
        Self {
            ast: AstWriter::new(ast, budget),
            ctx,
            scopes: Scopes::default(),
            generic_types: HashMap::new(),
            pending_generic: None,
            pending_loop: None,
            rename: HashMap::new(),
            fold: false,
            saw_recovery: false,
            lint: None,
            diagnostics: Vec::new(),
            copied_declassify: Vec::new(),
        }
    }

    /// Monomorfizasyon (ADR-0041): modül kapsamının ilk bildirimleri const
    /// generic parametrelerdir (name-resolution.md §5).
    pub(super) fn with_generics(mut self, params: &[(Name, ArgValue, Idx<TypeRef>)]) -> Self {
        self.scopes.push();
        for (name, value, ty) in params {
            let span = self.tag(name.span);
            self.scopes.declare(
                &name.text,
                Entry {
                    binding: Binding::Generic(*value),
                    span,
                    resolver_sees: true,
                },
            );
            self.generic_types.insert(name.text.clone(), *ty);
        }
        self
    }

    /// Döngü açılımı kipi (ADR-0056): `chain` `for` deyiminin bulunduğu
    /// yerin kapsam zinciri; döngü değişkeni bu yinelemenin değerine
    /// bağlanır, gövdenin `let`'leri `rename` ile adlanır, sabit katlama
    /// açılır.
    pub(super) fn for_iteration(
        mut self,
        chain: Scopes,
        var: &Name,
        value: i128,
        rename: HashMap<String, String>,
    ) -> Self {
        self.scopes = chain;
        self.scopes.push();
        self.scopes.declare(
            &var.text,
            Entry {
                binding: Binding::LoopVar(value),
                span: var.span,
                resolver_sees: false,
            },
        );
        self.rename = rename;
        self.fold = true;
        self
    }

    /// Gölgeleme ve desen tanılarını açar; `ctx` `for` deyiminin bağlamı.
    pub(super) fn with_lint(mut self, ctx: u16) -> Self {
        self.lint = Some(ctx);
        self
    }

    /// Klonlamanın ürettiği tanılar.
    pub(super) fn take_diagnostics(&mut self) -> Vec<Diagnostic> {
        std::mem::take(&mut self.diagnostics)
    }

    /// `declassify` kaydı klona geçen şablon düğümleri.
    pub(super) fn take_copied_declassify(&mut self) -> Vec<Idx<Expr>> {
        std::mem::take(&mut self.copied_declassify)
    }

    /// Klonlanan ağaçta hata kurtarma düğümü vardı.
    pub(super) fn saw_recovery(&self) -> bool {
        self.saw_recovery
    }

    /// Kurtarma düğümü görüldü; türü aynen döner.
    pub(super) fn recovery<T>(&mut self, kind: T) -> T {
        self.saw_recovery = true;
        kind
    }

    // ═══ Kapsam zinciri ═══════════════════════════════════════════

    /// Bildirimi en içteki kapsama bağlar; çözücünün göremeyeceği bir
    /// gölgelemede W1002 verir (name-resolution.md §6).
    fn declare(&mut self, name: &Name, entry: Entry) {
        let resolver_sees = entry.resolver_sees;
        let span = entry.span;
        let Some(outer) = self.scopes.declare(&name.text, entry) else {
            return;
        };
        let Some(ctx) = self.lint else {
            return;
        };
        if resolver_sees && outer.resolver_sees {
            return; // iki ucu da görünür: W1002'yi çözücü verir
        }
        self.diagnostics.push(shadowing_warning(
            &name.text,
            span.with_ctx(ctx),
            outer.span,
        ));
    }

    /// Klonlanan bloktaki `let` adını bağlar; yineleme gövdesinde ad
    /// yineleme sonekini alır.
    fn declare_local(&mut self, n: &Name, role: BlockRole) -> Name {
        let mut name = self.tag_name(n);
        let renamed = match role {
            BlockRole::Iteration => self.rename.get(&n.text).cloned(),
            BlockRole::Plain | BlockRole::ModuleFor => None,
        };
        let binding = match &renamed {
            Some(new) => Binding::Renamed(new.clone()),
            None => Binding::Inner { loop_var: false },
        };
        self.declare(
            n,
            Entry {
                binding,
                span: name.span,
                resolver_sees: role == BlockRole::Plain,
            },
        );
        if let Some(new) = renamed {
            self.rename_name(&mut name, &n.text, new);
        }
        name
    }

    /// `name`'i yineleme adına çevirir; kaynak adı tanılar için saklanır
    /// (ADR-0072). İç içe açılımda da `source` şablondaki addır: iç gövde
    /// dış yinelemede yeniden adlandırılmadan klonlanır.
    fn rename_name(&mut self, name: &mut Name, source: &str, new: String) {
        self.ast.charge_text(new.len() + source.len());
        name.text = new;
        let source = source.to_string();
        let span = name.span;
        self.ast
            .write(|ast| ast.generate.source_names.insert(span, source));
    }

    /// Tek parçalı bir kullanımın ikamesi (kapsam zincirinde çözülür).
    fn use_of(&self, name: &str) -> Use {
        match self.scopes.resolve(name).map(|e| &e.binding) {
            // Generic bağı yalnız `with_generics` kurar; tipi orada yazılır.
            Some(Binding::Generic(v)) => Use::Generic(*v, self.generic_types[name]),
            Some(Binding::LoopVar(v)) => Use::Literal(*v < 0, v.unsigned_abs()),
            Some(Binding::Renamed(new)) => Use::Rename(new.clone()),
            Some(Binding::Inner { .. } | Binding::Outer) | None => Use::Keep,
        }
    }

    /// Desendeki çıplak ad (§5.1) çözücünün göremeyeceği bir döngü
    /// değişkenine bağlanıyorsa E1015.
    pub(super) fn check_pattern_name(&mut self, e: Idx<Expr>) {
        let Some(ctx) = self.lint else {
            return;
        };
        let ExprKind::Path(p) = &self.ast.exprs[e].kind else {
            return;
        };
        if p.segments.len() != 1 {
            return;
        }
        let name = &p.segments[0];
        let Some(entry) = self.scopes.resolve(&name.text) else {
            return;
        };
        let hidden_loop_var = match entry.binding {
            Binding::LoopVar(_) => true,
            Binding::Inner { loop_var } => loop_var && !entry.resolver_sees,
            _ => false,
        };
        if hidden_loop_var {
            let d = loop_var_pattern_error(&name.text, name.span.with_ctx(ctx), entry.span);
            self.diagnostics.push(d);
        }
    }

    /// `match` kolunun kapsamı (çözücünün `MatchArm` kapsamı).
    pub(super) fn enter_scope(&mut self) {
        self.scopes.push();
    }

    pub(super) fn leave_scope(&mut self) {
        self.scopes.pop();
    }

    /// Desendeki `Foo { x }` kısaltması `x`'i kol kapsamına bağlar.
    pub(super) fn declare_pattern_binding(&mut self, n: &Name) {
        let span = self.tag(n.span);
        self.declare(
            n,
            Entry {
                binding: Binding::Inner { loop_var: false },
                span,
                resolver_sees: true,
            },
        );
    }

    // ═══ İkame ════════════════════════════════════════════════════

    /// İkame değerini literal (negatifse `-lit`) olarak yazar.
    fn subst_expr_kind(&mut self, neg: bool, mag: u128, span: Span) -> ExprKind {
        if !neg {
            return ExprKind::IntLit {
                value: mag,
                suffix: None,
                base: NumBase::Dec,
            };
        }
        let operand = self.int_lit(mag, span);
        ExprKind::Unary {
            op: volt_ast::UnOp::Neg,
            operand,
        }
    }

    /// Const generic parametrenin ikamesi: `subst_expr_kind` gibi literal
    /// (negatifse `-literal`); literal düğümü parametrenin bildirilen tipini
    /// yan tabloya yazar (#468). Negatif değerde `-`'nin işleneni yazılır:
    /// `-` tip denetiminde işleneninin tipini korur (§3.4). Pozitif değerde
    /// literal, döndürülen türle kurulacak düğümdür; çağıran
    /// (`clone_expr`) onu ayırınca yazar ([`Cloner::pending_generic`]).
    fn subst_generic(&mut self, v: ArgValue, ty: Idx<TypeRef>, span: Span) -> ExprKind {
        if !v.neg {
            self.pending_generic = Some(ty);
            return ExprKind::IntLit {
                value: v.mag,
                suffix: None,
                base: NumBase::Dec,
            };
        }
        let operand = self.int_lit(v.mag, span);
        self.ast
            .write(|ast| ast.generate.generic_literals.insert(operand, ty));
        ExprKind::Unary {
            op: volt_ast::UnOp::Neg,
            operand,
        }
    }

    /// `fold` açıkken iki literalli aritmetiği katlar; sonuç negatif ya
    /// da taşarsa dokunmaz (SV aynı ifadeyi kendisi hesaplar).
    fn fold_binary(&self, op: volt_ast::BinOp, lhs: Idx<Expr>, rhs: Idx<Expr>) -> Option<ExprKind> {
        use volt_ast::BinOp;
        if !self.fold {
            return None;
        }
        let lit = |e: Idx<Expr>| match &self.ast.exprs[e].kind {
            ExprKind::IntLit {
                value,
                suffix: None,
                ..
            } if !self.keeps_declared_type(e) => i128::try_from(*value).ok(),
            _ => None,
        };
        let (l, r) = (lit(lhs)?, lit(rhs)?);
        let v = match op {
            BinOp::Add => l.checked_add(r),
            BinOp::Sub => l.checked_sub(r),
            BinOp::Mul => l.checked_mul(r),
            BinOp::Div if r != 0 => l.checked_div(r),
            BinOp::Rem if r != 0 => l.checked_rem(r),
            _ => None,
        }?;
        (v >= 0).then_some(ExprKind::IntLit {
            value: v as u128,
            suffix: None,
            base: NumBase::Dec,
        })
    }

    /// Generic parametrenin literali, bildirilen tipi bir tamsayı tipi
    /// olarak yazılmamışsa (`Trit`, ya da bir takma ad olabilecek bir ad)
    /// katlanmaz (#697): tip denetimi onu bildirilen tipiyle tipler
    /// (`S + 1`, S : Trit, i3'tür; katlanırsa bir tamsayı literali olurdu).
    /// Tamsayı tipli parametrenin (`const W : u32`, `uint<N>`, `i128`)
    /// literali soneksiz literal gibi tiplenir (ADR-0148 §3) ve katlanır.
    fn keeps_declared_type(&self, e: Idx<Expr>) -> bool {
        let Some(&ty) = self.ast.generate.generic_literals.get(&e) else {
            return false;
        };
        match &self.ast.types[ty].kind {
            TypeRefKind::UInt(_)
            | TypeRefKind::SInt(_)
            | TypeRefKind::UIntN(_)
            | TypeRefKind::SIntN(_) => false,
            TypeRefKind::Path { path, .. } => !is_sized_int_name(path),
            TypeRefKind::Trit
            | TypeRefKind::Bool
            | TypeRefKind::Clock
            | TypeRefKind::Reset(_)
            | TypeRefKind::Bits(_)
            | TypeRefKind::Array { .. }
            | TypeRefKind::Tuple(_)
            | TypeRefKind::Error => true,
        }
    }

    /// Katlanan aritmetiğin işlenenlerini kuran döngü değişkenleri (önce
    /// sol, ilk görülme sırası); hiçbiri yoksa `None`.
    fn folded_loop_literal(&self, lhs: Idx<Expr>, rhs: Idx<Expr>) -> Option<LoopLiteral> {
        let mut vars: Vec<Arc<str>> = Vec::new();
        for e in [lhs, rhs] {
            for v in self
                .ast
                .generate
                .loop_literals
                .get(&e)
                .into_iter()
                .flat_map(|l| &l.vars)
            {
                if !vars.contains(v) {
                    vars.push(Arc::clone(v));
                }
            }
        }
        (!vars.is_empty()).then_some(LoopLiteral { vars, bare: false })
    }

    /// Span'i bu monomorfun bağlamıyla etiketler; satır/sütun değişmez.
    pub(super) fn tag(&self, span: Span) -> Span {
        span.with_ctx(self.ctx)
    }

    /// Ad span'ini etiketler; pipeline `pinned` girişi varsa etiketli
    /// anahtarla da eklenir (ADR-0038 yan tablosu Span anahtarlıdır).
    pub(super) fn tag_name(&mut self, n: &Name) -> Name {
        let span = self.tag(n.span);
        if let Some(&pin) = self.ast.timing.pinned.get(&n.span) {
            self.ast.write(|ast| ast.timing.pinned.insert(span, pin));
        }
        self.ast.charge_text(n.text.len());
        Name {
            text: n.text.clone(),
            span,
        }
    }

    pub(super) fn tag_path(&mut self, p: &Path) -> Path {
        Path {
            span: self.tag(p.span),
            segments: p.segments.iter().map(|s| self.tag_name(s)).collect(),
        }
    }

    /// Şablonu `mangled` adıyla klonlar; generics boşalır.
    pub(super) fn clone_module(&mut self, m: &ModuleDecl, mangled: String) -> ModuleDecl {
        let ports = m.ports.iter().map(|p| self.clone_port(p)).collect();
        let contracts = m
            .contracts
            .iter()
            .map(|c| Contract {
                span: self.tag(c.span),
                kind: c.kind,
                expr: self.clone_expr(c.expr),
                auto: c.auto.as_ref().map(|a| volt_ast::AutoOrigin {
                    from: self.tag(a.from),
                    ..a.clone()
                }),
            })
            .collect();
        let body = m.body.iter().map(|&s| self.clone_stmt(s)).collect();
        ModuleDecl {
            name: Name {
                text: mangled,
                span: self.tag(m.name.span),
            },
            generics: Vec::new(),
            ports,
            contracts,
            body,
            closing_name: None,
            // @mmio desugar'ı monomorfizasyondan önce koştu; liste boş.
            mmio_regs: Vec::new(),
        }
    }

    fn clone_port(&mut self, p: &Port) -> Port {
        Port {
            span: self.tag(p.span),
            attrs: self.clone_attrs(&p.attrs),
            doc: {
                self.ast.charge_text(p.doc.as_ref().map_or(0, String::len));
                p.doc.clone()
            },
            direction: p.direction,
            name: self.tag_name(&p.name),
            ty: self.clone_type(p.ty),
            domain: p.domain.as_ref().map(|d| self.tag_name(d)),
            bundle: p.bundle.as_ref().map(|b| BundleOrigin {
                port: self.tag_name(&b.port),
                bundle: b.bundle.clone(),
                path: b.path.clone(),
                declared: b.declared,
                flipped: b.flipped,
            }),
        }
    }

    pub(super) fn clone_attrs(&mut self, attrs: &[Attribute]) -> Vec<Attribute> {
        attrs
            .iter()
            .map(|a| Attribute {
                span: self.tag(a.span),
                name: self.tag_name(&a.name),
                args: a
                    .args
                    .iter()
                    .map(|arg| match arg {
                        AttrArg::Named { name, value } => AttrArg::Named {
                            name: self.tag_name(name),
                            value: self.clone_expr(*value),
                        },
                        AttrArg::Positional(e) => AttrArg::Positional(self.clone_expr(*e)),
                    })
                    .collect(),
            })
            .collect()
    }

    // ═══ Tipler ═══════════════════════════════════════════════════

    fn clone_type(&mut self, ty: Idx<TypeRef>) -> Idx<TypeRef> {
        let span = self.tag(self.ast.types[ty].span);
        let kind = match &self.ast.types[ty].kind {
            TypeRefKind::Bool => TypeRefKind::Bool,
            TypeRefKind::Clock => TypeRefKind::Clock,
            TypeRefKind::Reset(spec) => TypeRefKind::Reset(*spec),
            TypeRefKind::UInt(w) => TypeRefKind::UInt(*w),
            TypeRefKind::SInt(w) => TypeRefKind::SInt(*w),
            TypeRefKind::Trit => TypeRefKind::Trit,
            TypeRefKind::Error => self.recovery(TypeRefKind::Error),
            TypeRefKind::Bits(e) => {
                let e = *e;
                TypeRefKind::Bits(self.clone_expr(e))
            }
            TypeRefKind::UIntN(e) => {
                let e = *e;
                TypeRefKind::UIntN(self.clone_expr(e))
            }
            TypeRefKind::SIntN(e) => {
                let e = *e;
                TypeRefKind::SIntN(self.clone_expr(e))
            }
            TypeRefKind::Array { elem, len } => {
                let (elem, len) = (*elem, *len);
                TypeRefKind::Array {
                    elem: self.clone_type(elem),
                    len: self.clone_expr(len),
                }
            }
            TypeRefKind::Tuple(items) => {
                let items = items.clone();
                TypeRefKind::Tuple(items.iter().map(|&t| self.clone_type(t)).collect())
            }
            TypeRefKind::Path { path, args } => {
                let path = path.clone();
                let args = self.copy_generic_args(args);
                let args = args.iter().map(|a| self.clone_generic_arg(a)).collect();
                TypeRefKind::Path { path, args }
            }
        };
        let new = self
            .ast
            .write(|ast| ast.types.alloc(TypeRef { span, kind }));
        // `Delayed<T, N>` yan tablosu (ADR-0037): klon tip için yeni giriş.
        if let Some((n, dspan)) = self.ast.timing.delayed_types.get(&ty).copied() {
            let n = self.clone_expr(n);
            let dspan = self.tag(dspan);
            self.ast
                .write(|ast| ast.timing.delayed_types.insert(new, (n, dspan)));
        }
        new
    }

    /// Generic argümanların indeks kopyası (ödünç almayı kırmak için).
    fn copy_generic_args(&self, args: &[GenericArg]) -> Vec<GenericArg> {
        args.iter()
            .map(|a| match a {
                GenericArg::Type(t) => GenericArg::Type(*t),
                GenericArg::Const(e) => GenericArg::Const(*e),
            })
            .collect()
    }

    /// Çıplak parametre adı tip sanılmışsa sabit argümana dönüşür.
    fn clone_generic_arg(&mut self, arg: &GenericArg) -> GenericArg {
        match arg {
            GenericArg::Const(e) => GenericArg::Const(self.clone_expr(*e)),
            GenericArg::Type(t) => {
                if let Some(lit) = self.bare_param_type(*t) {
                    GenericArg::Const(lit)
                } else {
                    GenericArg::Type(self.clone_type(*t))
                }
            }
        }
    }

    fn bare_param_type(&mut self, t: Idx<TypeRef>) -> Option<Idx<Expr>> {
        let span = self.tag(self.ast.types[t].span);
        let TypeRefKind::Path { path, args } = &self.ast.types[t].kind else {
            return None;
        };
        if !args.is_empty() || path.segments.len() != 1 {
            return None;
        }
        let (neg, mag) = match self.use_of(&path.segments[0].text) {
            Use::Literal(neg, mag) => (neg, mag),
            Use::Generic(v, _) => (v.neg, v.mag),
            Use::Rename(_) | Use::Keep => return None,
        };
        let kind = self.subst_expr_kind(neg, mag, span);
        Some(self.ast.write(|ast| ast.exprs.alloc(Expr { span, kind })))
    }

    fn int_lit(&mut self, value: u128, span: volt_span::Span) -> Idx<Expr> {
        self.ast.write(|ast| {
            ast.exprs.alloc(Expr {
                span,
                kind: ExprKind::IntLit {
                    value,
                    suffix: None,
                    base: NumBase::Dec,
                },
            })
        })
    }

    // ═══ İfadeler ═════════════════════════════════════════════════

    pub(super) fn clone_expr(&mut self, e: Idx<Expr>) -> Idx<Expr> {
        let span = self.tag(self.ast.exprs[e].span);
        let kind = self.clone_expr_kind(e);
        // Dış döngünün literali iç döngünün açılımında yeniden klonlanır:
        // girişi klona geçer.
        let loop_lit = self
            .pending_loop
            .take()
            .or_else(|| self.ast.generate.loop_literals.get(&e).cloned());
        // Döngü literalinin yan tablo girişi düğümün kendi yazımıdır: bütçe
        // (düğüm sayısı ve değişkenin adı, `tag_path`) #635 öncesiyle aynı
        // kalır; ad paylaşılır (`Arc`), kopyalanmaz.
        // Generic parametrenin literali de (#697): modül düzeyi `for`
        // açılımı monomorfun gövdesini yineleme başına yeniden klonlar,
        // literalin bildirilen tipi klona geçer. Geçmezse tip denetimi
        // döngü gövdesindeki `const S : Trit`'i literal sayar.
        let carried = self.ast.generate.generic_literals.get(&e).copied();
        let new = self.ast.write(|ast| {
            let new = ast.exprs.alloc(Expr { span, kind });
            if let Some(lit) = loop_lit {
                ast.generate.loop_literals.insert(new, lit);
            }
            if let Some(ty) = carried {
                ast.generate.generic_literals.insert(new, ty);
            }
            new
        });
        if let Some(ty) = self.pending_generic.take() {
            self.ast
                .write(|ast| ast.generate.generic_literals.insert(new, ty));
        }
        // Blok içi generic örnekleme argümanları (ADR-0056).
        if let Some(args) = self.ast.generate.block_generic_args.get(&e) {
            let args = self.copy_generic_args(args);
            let args = args.iter().map(|a| self.clone_generic_arg(a)).collect();
            self.ast
                .write(|ast| ast.generate.block_generic_args.insert(new, args));
        }
        // `declassify(x, "gerekçe")` yan tablosu (ADR-0052, #212): kayıt
        // klonun bağlamıyla klona geçer; gerekçe kopyalanan dizgedir.
        if let Some(site) = self.ast.trust.declassify.get(&e).cloned() {
            self.ast.charge_text(site.reason.len());
            let site = DeclassifySite {
                span: self.tag(site.span),
                reason_span: self.tag(site.reason_span),
                reason: site.reason,
            };
            self.ast.write(|ast| ast.trust.declassify.insert(new, site));
            self.copied_declassify.push(e);
        }
        // `delay<K>(x)` yan tablosu (ADR-0037).
        if let Some(entries) = self.ast.timing.delay_exprs.get(&e).cloned() {
            let cloned = entries
                .iter()
                .map(|&(k, kspan)| (self.clone_expr(k), self.tag(kspan)))
                .collect();
            self.ast
                .write(|ast| ast.timing.delay_exprs.insert(new, cloned));
        }
        new
    }

    fn clone_expr_kind(&mut self, e: Idx<Expr>) -> ExprKind {
        match &self.ast.exprs[e].kind {
            ExprKind::IntLit {
                value,
                suffix,
                base,
            } => ExprKind::IntLit {
                value: *value,
                suffix: *suffix,
                base: *base,
            },
            ExprKind::BoolLit(b) => ExprKind::BoolLit(*b),
            ExprKind::StringLit(s) => {
                let s = s.clone();
                self.ast.charge_text(s.len());
                ExprKind::StringLit(s)
            }
            ExprKind::Todo { message } => {
                let message = message.clone();
                self.ast
                    .charge_text(message.as_ref().map_or(0, |m| m.len()));
                ExprKind::Todo { message }
            }
            ExprKind::Error => self.recovery(ExprKind::Error),
            ExprKind::Path(p) => {
                let p = p.clone();
                let mut p = self.tag_path(&p);
                if p.segments.len() == 1 {
                    // Ad kapsam zincirinde çözülür (#130): generic
                    // parametre / döngü değişkeni → literal, yineleme
                    // gövdesinin `let`'i → sonekli ad (`pe.out` → `pe_0.out`).
                    match self.use_of(&p.segments[0].text) {
                        Use::Literal(neg, mag) => {
                            self.pending_loop = Some(LoopLiteral {
                                vars: vec![written_name(&p.segments[0].text).into()],
                                bare: true,
                            });
                            return self.subst_expr_kind(neg, mag, p.span);
                        }
                        Use::Generic(v, ty) => return self.subst_generic(v, ty, p.span),
                        Use::Rename(new) => {
                            self.ast.charge_text(new.len());
                            p.segments[0].text = new;
                        }
                        Use::Keep => {}
                    }
                }
                ExprKind::Path(p)
            }
            ExprKind::Binary { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Index { .. }
            | ExprKind::Range { .. }
            | ExprKind::PartSelect { .. } => self.clone_operator_expr(e),
            ExprKind::Field { .. }
            | ExprKind::Call { .. }
            | ExprKind::Cast { .. }
            | ExprKind::If { .. } => self.clone_access_expr(e),
            ExprKind::Match { .. }
            | ExprKind::StructLit { .. }
            | ExprKind::ArrayLit(_)
            | ExprKind::TupleLit(_)
            | ExprKind::Concat(_) => self.clone_aggregate_expr(e),
        }
    }

    /// İkili/tekli/indeks/aralık/parça-seçim ifadeleri.
    fn clone_operator_expr(&mut self, e: Idx<Expr>) -> ExprKind {
        match &self.ast.exprs[e].kind {
            ExprKind::Binary { op, lhs, rhs } => {
                let (op, lhs, rhs) = (*op, *lhs, *rhs);
                let (lhs, rhs) = (self.clone_expr(lhs), self.clone_expr(rhs));
                match self.fold_binary(op, lhs, rhs) {
                    Some(folded) => {
                        self.pending_loop = self.folded_loop_literal(lhs, rhs);
                        folded
                    }
                    None => ExprKind::Binary { op, lhs, rhs },
                }
            }
            ExprKind::Unary { op, operand } => {
                let (op, operand) = (*op, *operand);
                ExprKind::Unary {
                    op,
                    operand: self.clone_expr(operand),
                }
            }
            ExprKind::Index { base, index } => {
                let (base, index) = (*base, *index);
                ExprKind::Index {
                    base: self.clone_expr(base),
                    index: self.clone_expr(index),
                }
            }
            ExprKind::Range { base, hi, lo } => {
                let (base, hi, lo) = (*base, *hi, *lo);
                ExprKind::Range {
                    base: self.clone_expr(base),
                    hi: self.clone_expr(hi),
                    lo: self.clone_expr(lo),
                }
            }
            ExprKind::PartSelect {
                base,
                start,
                width,
                ascending,
            } => {
                let (base, start, width, ascending) = (*base, *start, *width, *ascending);
                ExprKind::PartSelect {
                    base: self.clone_expr(base),
                    start: self.clone_expr(start),
                    width: self.clone_expr(width),
                    ascending,
                }
            }
            _ => unreachable!("clone_expr_kind yalnız operatör ifadelerini yönlendirir"),
        }
    }

    /// Alan erişimi, çağrı, dönüşüm ve koşullu ifade.
    fn clone_access_expr(&mut self, e: Idx<Expr>) -> ExprKind {
        match &self.ast.exprs[e].kind {
            ExprKind::Field { base, field } => {
                let (base, field) = (*base, field.clone());
                let field = self.tag_name(&field);
                ExprKind::Field {
                    base: self.clone_expr(base),
                    field,
                }
            }
            ExprKind::Call { callee, args } => {
                let (callee, args) = (*callee, args.clone());
                ExprKind::Call {
                    callee: self.clone_expr(callee),
                    args: args.iter().map(|&a| self.clone_expr(a)).collect(),
                }
            }
            ExprKind::Cast { expr, ty } => {
                let (expr, ty) = (*expr, *ty);
                ExprKind::Cast {
                    expr: self.clone_expr(expr),
                    ty: self.clone_type(ty),
                }
            }
            ExprKind::If {
                cond,
                then_expr,
                else_expr,
            } => {
                let (cond, then_expr, else_expr) = (*cond, *then_expr, *else_expr);
                ExprKind::If {
                    cond: self.clone_expr(cond),
                    then_expr: self.clone_expr(then_expr),
                    else_expr: self.clone_expr(else_expr),
                }
            }
            _ => unreachable!("clone_expr_kind yalnız erişim ifadelerini yönlendirir"),
        }
    }

    /// match, yapı/dizi/demet literalleri.
    fn clone_aggregate_expr(&mut self, e: Idx<Expr>) -> ExprKind {
        match &self.ast.exprs[e].kind {
            ExprKind::Match { scrutinee, arms } => {
                let scrutinee = *scrutinee;
                let arms = self.copy_arms(arms);
                ExprKind::Match {
                    scrutinee: self.clone_expr(scrutinee),
                    arms: arms.iter().map(|a| self.clone_arm(a)).collect(),
                }
            }
            ExprKind::StructLit { path, fields } => {
                let path = path.clone();
                let fields: Vec<(volt_span::Span, Name, Idx<Expr>)> = fields
                    .iter()
                    .map(|f| (f.span, f.name.clone(), f.value))
                    .collect();
                let path = self.tag_path(&path);
                ExprKind::StructLit {
                    path,
                    fields: fields
                        .into_iter()
                        .map(|(span, name, value)| FieldInit {
                            span: self.tag(span),
                            value: self.clone_expr(value),
                            name: self.tag_name(&name),
                        })
                        .collect(),
                }
            }
            ExprKind::ArrayLit(ArrayLitKind::List(items)) => {
                let items = items.clone();
                ExprKind::ArrayLit(ArrayLitKind::List(
                    items.iter().map(|&i| self.clone_expr(i)).collect(),
                ))
            }
            ExprKind::ArrayLit(ArrayLitKind::Repeat { value, count }) => {
                let (value, count) = (*value, *count);
                ExprKind::ArrayLit(ArrayLitKind::Repeat {
                    value: self.clone_expr(value),
                    count: self.clone_expr(count),
                })
            }
            ExprKind::TupleLit(items) => {
                let items = items.clone();
                ExprKind::TupleLit(items.iter().map(|&i| self.clone_expr(i)).collect())
            }
            ExprKind::Concat(parts) => {
                let parts = parts.clone();
                ExprKind::Concat(
                    parts
                        .iter()
                        .map(|&(i, t)| (self.clone_expr(i), t))
                        .collect(),
                )
            }
            _ => unreachable!("clone_expr_kind yalnız bileşik literalleri yönlendirir"),
        }
    }

    // ═══ Deyimler ve bloklar ══════════════════════════════════════

    fn clone_stmt(&mut self, s: Idx<Stmt>) -> Idx<Stmt> {
        let span = self.tag(self.ast.stmts[s].span);
        let attrs = self.copy_attrs_shallow(s);
        let attrs = self.clone_attrs(&attrs);
        let kind = self.clone_stmt_kind(s);
        self.ast
            .write(|ast| ast.stmts.alloc(Stmt { span, attrs, kind }))
    }

    /// Nitelik listesinin sahipli kopyası — arena ödünç almasını kırar.
    fn copy_attrs_shallow(&self, s: Idx<Stmt>) -> Vec<Attribute> {
        self.ast.stmts[s]
            .attrs
            .iter()
            .map(|a| Attribute {
                span: a.span,
                name: a.name.clone(),
                args: a
                    .args
                    .iter()
                    .map(|arg| match arg {
                        AttrArg::Named { name, value } => AttrArg::Named {
                            name: name.clone(),
                            value: *value,
                        },
                        AttrArg::Positional(e) => AttrArg::Positional(*e),
                    })
                    .collect(),
            })
            .collect()
    }

    /// Modül gövdesinin deyimi (monomorf klon): bildirimler modül
    /// kapsamına, sırayla bağlanır (§4, §5).
    fn clone_stmt_kind(&mut self, s: Idx<Stmt>) -> StmtKind {
        match &self.ast.stmts[s].kind {
            StmtKind::Error => self.recovery(StmtKind::Error),
            StmtKind::Expr(e) => {
                let e = *e;
                StmtKind::Expr(self.clone_expr(e))
            }
            StmtKind::Reg(_) | StmtKind::Let(_) | StmtKind::Wire(_) => self.clone_decl_stmt(s),
            StmtKind::Instance(inst) => {
                let inst = self.copy_instance(inst);
                StmtKind::Instance(self.clone_instance(inst))
            }
            StmtKind::On(on) => {
                let trigger = match &on.trigger {
                    OnTrigger::Clock(n) => OnTrigger::Clock(n.clone()),
                    OnTrigger::Reset(n) => OnTrigger::Reset(n.clone()),
                    OnTrigger::Error => OnTrigger::Error,
                };
                let body = on.body;
                let trigger = match trigger {
                    OnTrigger::Clock(n) => OnTrigger::Clock(self.tag_name(&n)),
                    OnTrigger::Reset(n) => OnTrigger::Reset(self.tag_name(&n)),
                    OnTrigger::Error => self.recovery(OnTrigger::Error),
                };
                StmtKind::On(OnBlock {
                    trigger,
                    body: self.clone_block(body, BlockRole::Plain),
                })
            }
            StmtKind::Comb(b) => {
                let b = *b;
                StmtKind::Comb(self.clone_block(b, BlockRole::Plain))
            }
            StmtKind::Assign(a) => {
                let lhs = self.copy_lvalue(&a.lhs);
                let rhs = a.rhs;
                StmtKind::Assign(volt_ast::AssignStmt {
                    lhs: self.clone_lvalue(lhs),
                    rhs: self.clone_expr(rhs),
                })
            }
            StmtKind::For(f) => {
                let (var, start, end, body) = (f.var.clone(), f.start, f.end, f.body);
                StmtKind::For(self.clone_for(var, start, end, body, true))
            }
        }
    }

    /// reg / let / wire bildirimleri (modül kapsamı).
    fn clone_decl_stmt(&mut self, s: Idx<Stmt>) -> StmtKind {
        match &self.ast.stmts[s].kind {
            StmtKind::Reg(r) => {
                let (name, domain, ty, init) = (r.name.clone(), r.domain.clone(), r.ty, r.init);
                let domain = domain.as_ref().map(|d| self.tag_name(d));
                let ty = ty.map(|t| self.clone_type(t));
                let init = self.clone_expr(init);
                StmtKind::Reg(RegDecl {
                    name: self.declare_local(&name, BlockRole::Plain),
                    domain,
                    ty,
                    init,
                })
            }
            StmtKind::Let(l) => {
                let (name, ty, value) = (l.name.clone(), l.ty, l.value);
                let domain = l.domain.clone();
                let domain = domain.map(|d| self.tag_name(&d));
                StmtKind::Let(LetDecl {
                    domain,
                    ..self.clone_let(name, ty, value, BlockRole::Plain)
                })
            }
            StmtKind::Wire(w) => {
                let (name, ty) = (w.name.clone(), w.ty);
                let domain = w.domain.clone();
                let domain = domain.map(|d| self.tag_name(&d));
                let ty = self.clone_type(ty);
                StmtKind::Wire(WireDecl {
                    name: self.declare_local(&name, BlockRole::Plain),
                    ty,
                    domain,
                })
            }
            _ => unreachable!("clone_stmt_kind yalnız bildirimleri yönlendirir"),
        }
    }

    /// `let`: tip ve değer bildirimden önceki kapsamda çözülür, ad sonra
    /// bağlanır (`let i = i + 1` dıştaki `i`'yi okur; §4, ADR-0083 K8).
    fn clone_let(
        &mut self,
        name: Name,
        ty: Option<Idx<TypeRef>>,
        value: Idx<Expr>,
        role: BlockRole,
    ) -> LetDecl {
        let ty = ty.map(|t| self.clone_type(t));
        let value = self.clone_expr(value);
        LetDecl {
            name: self.declare_local(&name, role),
            ty,
            domain: None,
            value,
        }
    }

    /// `for`: sınırlar dış kapsamda, değişken döngü kapsamında, gövde
    /// onun içinde bir blok kapsamında (çözücünün `resolve_for`'u).
    /// `module_level`: modül düzeyi `for` (açılımda açılır, çözücü
    /// değişkenini ve gövdesinin bildirimlerini görmez).
    fn clone_for(
        &mut self,
        var: Name,
        start: Idx<Expr>,
        end: Idx<Expr>,
        body: Idx<Block>,
        module_level: bool,
    ) -> ForStmt {
        let start = self.clone_expr(start);
        let end = self.clone_expr(end);
        let var_name = self.tag_name(&var);
        self.scopes.push();
        self.declare(
            &var,
            Entry {
                binding: Binding::Inner { loop_var: true },
                span: var_name.span,
                resolver_sees: !module_level,
            },
        );
        let role = if module_level {
            BlockRole::ModuleFor
        } else {
            BlockRole::Plain
        };
        let body = self.clone_block(body, role);
        self.scopes.pop();
        ForStmt {
            var: var_name,
            start,
            end,
            body,
        }
    }

    /// Örneklemenin sığ kopyası (indeksler Copy) — ödünç almayı kırar.
    fn copy_instance(&self, inst: &InstanceDecl) -> InstanceDecl {
        InstanceDecl {
            name: inst.name.clone(),
            module_path: inst.module_path.clone(),
            generic_args: self.copy_generic_args(&inst.generic_args),
            bindings: inst
                .bindings
                .iter()
                .map(|b| PortBinding {
                    span: b.span,
                    port_name: b.port_name.clone(),
                    value: b.value,
                })
                .collect(),
        }
    }

    /// Modül düzeyi örnekleme (monomorf klon): bağlamalar ve generic
    /// argümanlar modül kapsamında, ad sonra bağlanır.
    fn clone_instance(&mut self, inst: InstanceDecl) -> InstanceDecl {
        let module_path = self.tag_path(&inst.module_path);
        let generic_args = inst
            .generic_args
            .iter()
            .map(|a| self.clone_generic_arg(a))
            .collect();
        let bindings = inst
            .bindings
            .into_iter()
            .map(|b| PortBinding {
                span: self.tag(b.span),
                value: self.clone_expr(b.value),
                port_name: self.tag_name(&b.port_name),
            })
            .collect();
        InstanceDecl {
            name: self.declare_local(&inst.name, BlockRole::Plain),
            module_path,
            generic_args,
            bindings,
        }
    }

    /// LValue'nun sahipli kopyası (ekler Idx taşır — Copy).
    fn copy_lvalue(&self, l: &LValue) -> LValue {
        LValue {
            span: l.span,
            base: l.base.clone(),
            suffixes: l
                .suffixes
                .iter()
                .map(|s| match s {
                    LValueSuffix::Index(e) => LValueSuffix::Index(*e),
                    LValueSuffix::Range { hi, lo } => LValueSuffix::Range { hi: *hi, lo: *lo },
                    LValueSuffix::PartSelect {
                        start,
                        width,
                        ascending,
                    } => LValueSuffix::PartSelect {
                        start: *start,
                        width: *width,
                        ascending: *ascending,
                    },
                    LValueSuffix::Field(n) => LValueSuffix::Field(n.clone()),
                })
                .collect(),
        }
    }

    fn clone_lvalue(&mut self, l: LValue) -> LValue {
        let suffixes = l
            .suffixes
            .into_iter()
            .map(|s| match s {
                LValueSuffix::Index(e) => LValueSuffix::Index(self.clone_expr(e)),
                LValueSuffix::Range { hi, lo } => LValueSuffix::Range {
                    hi: self.clone_expr(hi),
                    lo: self.clone_expr(lo),
                },
                LValueSuffix::PartSelect {
                    start,
                    width,
                    ascending,
                } => LValueSuffix::PartSelect {
                    start: self.clone_expr(start),
                    width: self.clone_expr(width),
                    ascending,
                },
                LValueSuffix::Field(n) => LValueSuffix::Field(self.tag_name(&n)),
            })
            .collect();
        // Taban bir addır, kapsam zincirinde çözülür (atama hedefi).
        let mut base = self.tag_name(&l.base);
        if let Use::Rename(new) = self.use_of(&l.base.text) {
            self.rename_name(&mut base, &l.base.text, new);
        }
        LValue {
            span: self.tag(l.span),
            base,
            suffixes,
        }
    }

    /// Bloğu kendi kapsamında klonlar (çözücünün `resolve_block`'u).
    pub(super) fn clone_block(&mut self, b: Idx<Block>, role: BlockRole) -> Idx<Block> {
        let (span, tail, context) = {
            let blk = &self.ast.blocks[b];
            (self.tag(blk.span), blk.tail, blk.context)
        };
        self.scopes.push();
        if role == BlockRole::Iteration {
            // Gövdenin `let`'leri: bildirimden önceki kullanım çözücüde
            // E1002 olur; ad o hatanın yineleme adına düşmesi için şimdiden
            // beklenir.
            let later: Vec<(Name, String)> = self.ast.blocks[b]
                .stmts
                .iter()
                .filter_map(|s| match s {
                    BlockStmt::Let(l) => self
                        .rename
                        .get(&l.name.text)
                        .map(|new| (l.name.clone(), new.clone())),
                    _ => None,
                })
                .collect();
            for (name, new) in later {
                let span = self.tag(name.span);
                self.scopes.expect(
                    &name.text,
                    Entry {
                        binding: Binding::Renamed(new),
                        span,
                        resolver_sees: false,
                    },
                );
            }
        }
        let count = self.ast.blocks[b].stmts.len();
        let mut stmts = Vec::with_capacity(count);
        for i in 0..count {
            let cloned = self.clone_block_stmt(b, i, role);
            stmts.push(cloned);
        }
        let tail = tail.map(|t| self.clone_expr(t));
        self.scopes.pop();
        self.ast.write(|ast| {
            ast.blocks.alloc(Block {
                span,
                stmts,
                tail,
                context,
            })
        })
    }

    fn clone_block_stmt(&mut self, b: Idx<Block>, i: usize, role: BlockRole) -> BlockStmt {
        match &self.ast.blocks[b].stmts[i] {
            BlockStmt::Error => self.recovery(BlockStmt::Error),
            BlockStmt::NonBlockAssign { lhs, rhs, span } => {
                let (lhs, rhs, span) = (self.copy_lvalue(lhs), *rhs, self.tag(*span));
                BlockStmt::NonBlockAssign {
                    lhs: self.clone_lvalue(lhs),
                    rhs: self.clone_expr(rhs),
                    span,
                }
            }
            BlockStmt::BlockAssign { lhs, rhs, span } => {
                let (lhs, rhs, span) = (self.copy_lvalue(lhs), *rhs, self.tag(*span));
                BlockStmt::BlockAssign {
                    lhs: self.clone_lvalue(lhs),
                    rhs: self.clone_expr(rhs),
                    span,
                }
            }
            BlockStmt::If(i) => {
                let i = self.copy_if(i);
                BlockStmt::If(self.clone_if(i))
            }
            BlockStmt::Match(m) => {
                let (span, scrutinee) = (self.tag(m.span), m.scrutinee);
                let arms = self.copy_arms(&m.arms);
                BlockStmt::Match(MatchStmt {
                    span,
                    scrutinee: self.clone_expr(scrutinee),
                    arms: arms.iter().map(|a| self.clone_arm(a)).collect(),
                })
            }
            BlockStmt::Let(l) => {
                let (name, ty, value) = (l.name.clone(), l.ty, l.value);
                BlockStmt::Let(self.clone_let(name, ty, value, role))
            }
            BlockStmt::For(f) => {
                let (var, start, end, body) = (f.var.clone(), f.start, f.end, f.body);
                BlockStmt::For(self.clone_for(var, start, end, body, role.module_level()))
            }
        }
    }

    /// IfStmt'in sahipli sığ kopyası (blok/ifade indeksleri Copy).
    fn copy_if(&self, i: &IfStmt) -> IfStmt {
        IfStmt {
            span: i.span,
            cond: i.cond,
            then_block: i.then_block,
            else_branch: i.else_branch.as_ref().map(|e| match e {
                ElseBranch::Block(b) => ElseBranch::Block(*b),
                ElseBranch::If(nested) => ElseBranch::If(Box::new(self.copy_if(nested))),
            }),
        }
    }

    fn clone_if(&mut self, i: IfStmt) -> IfStmt {
        IfStmt {
            span: self.tag(i.span),
            cond: self.clone_expr(i.cond),
            then_block: self.clone_block(i.then_block, BlockRole::Plain),
            else_branch: i.else_branch.map(|e| match e {
                ElseBranch::Block(b) => ElseBranch::Block(self.clone_block(b, BlockRole::Plain)),
                ElseBranch::If(nested) => ElseBranch::If(Box::new(self.clone_if(*nested))),
            }),
        }
    }
}

/// `u128`, `i200` gibi genişliği adında yazılı tamsayı tipi (ayrıştırıcı
/// 64 bitten geniş olanı yol olarak taşır): `u` ya da `i`, ardından yalnız
/// rakam.
fn is_sized_int_name(path: &Path) -> bool {
    let [only] = path.segments.as_slice() else {
        return false;
    };
    only.text
        .strip_prefix(['u', 'i'])
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}
