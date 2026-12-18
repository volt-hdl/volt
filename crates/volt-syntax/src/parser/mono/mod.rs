//! Generic argümanlı kullanıcı modülü örneklemesinin monomorfizasyonu
//! (ADR-0041 — `let f = FirFilter<8, 16> { ... }`).
//!
//! Pipeline desugar'ı (ADR-0038) gibi parser katmanında çalışır: isim
//! çözümleme, tip denetimi, alan çıkarımı ve SV üretimi AST düğümlerine
//! anahtarlıdır; her (argüman kombinasyonu) için AYRI bir somut modül
//! üretmek bu geçitlerin hiçbirinde değişiklik gerektirmez.
//!
//! Kurallar:
//! * `FirFilter<8, 16>` → `FirFilter_8_16`; aynı şablonun aynı
//!   argümanlarla ikinci örneklemesi aynı modülü kullanır. Tablo
//!   (şablon, argüman değerleri) ile anahtarlıdır: iki FARKLI şablon aynı
//!   adı kurarsa (`M<1, 8>` ve `M_1<8>` → `M_1_8`, #205) E1003 — Volt
//!   üretilen adı kendiliğinden değiştirmez (ADR-0090).
//! * Yalnız const generic parametre; argüman bir derleme zamanı sabiti
//!   olmalı (E2008): literal, negatif literal, sabit aritmetik ya da kök
//!   const'un adı (`M<-1>`, `M<(-1)>`, `M<0 - 1>`, `M<NEG>`; #471).
//!   Değer ayrıştırıcı katmanının sabit değerlendirmesiyle bulunur
//!   ([`unroll::eval_const_scoped`]); örneğin bulunduğu modülde aynı adlı
//!   bir bildirim kök const'u gölgeler. Negatif değer adda `n` ile yazılır
//!   (`M<-1>` → `M_n1`). Tip parametresine argüman E0003 (henüz yok).
//! * ≥1 kez örneklenen şablon `items` listesinden çıkar (arena'da
//!   kalır); hiç örneklenmemiş generic modül dokunulmadan kalır.
//! * İç içe generic örneklemeler (`A<8>` gövdesinde `B<TAPS>`) ikame
//!   sonrası sonraki turda yakalanır; tur sınırı [`MAX_ROUNDS`].

mod budget;
mod clone;
mod pattern;
pub(crate) mod scope;
pub(crate) mod unroll;

use std::collections::{HashMap, HashSet};

use scope::{ArgValue, Roots, Scopes};
use unroll::{collect_consts, decl_name, eval_const, eval_const_scoped, visible_const_in, Consts};
use volt_ast::builtin::BuiltinPrim;
use volt_ast::{
    Expr, ExprKind, GenericArg, GenericParamKind, Idx, InstanceDecl, Item, ItemKind, MonoParam,
    Name, SourceFile, Stmt, StmtKind, TypeRef, TypeRefKind,
};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};
use volt_span::Span;

use budget::ExpansionBudget;
pub(crate) use budget::MAX_EXPANSION_NODES;
use clone::Cloner;
pub use scope::{duplicate_definition, shadowing_warning};

/// İç içe generic örnekleme derinliği sınırı.
const MAX_ROUNDS: usize = 64;

/// Dosyadaki generic örneklemeleri açar; tanıları döndürür.
pub fn monomorphize(ast: &mut SourceFile) -> Vec<Diagnostic> {
    let mut mono = Mono {
        modules: collect_modules(ast),
        duplicated: collect_duplicated(ast),
        consts: collect_consts(ast),
        produced: HashMap::new(),
        names: HashMap::new(),
        expansions: HashMap::new(),
        diagnostics: Vec::new(),
        next_ctx: 1,
        budget: ExpansionBudget::default(),
        copied_declassify: Vec::new(),
        roots: Roots::default(),
        ast,
    };
    mono.run();
    mono.drop_copied_declassify();
    mono.rebuild_items();
    mono.check_case_collisions();
    mono.diagnostics
}

/// Şablon modülün generic parametreleri: (ad, const mu?) ve const
/// parametrenin tip aralığı (#262).
struct ModuleInfo {
    item: Idx<Item>,
    params: Vec<(String, bool)>,
    ranges: Vec<Option<RangeSpec>>,
}

/// Const generic parametrenin tipinden okunan aralık: `uN`, `iN` ve
/// `uint<N>`/`sint<N>` (#262); N literal ya da önceki bir const
/// parametrenin adıdır (`<const W: u32, const K: uint<W>>`, W'nin değeri
/// o örneklemenin argümanı). Başka tip (`bool`, başka genişlik ifadesi)
/// denetlenmez.
#[derive(Clone)]
struct RangeSpec {
    signed: bool,
    width: WidthSpec,
}

#[derive(Clone)]
enum WidthSpec {
    Lit(u32),
    Param(String),
}

impl RangeSpec {
    fn of(ast: &SourceFile, ty: Idx<TypeRef>) -> Option<Self> {
        let width_of = |e: Idx<volt_ast::Expr>| match &ast.exprs[e].kind {
            ExprKind::IntLit { value, .. } => u32::try_from(*value).ok().map(WidthSpec::Lit),
            ExprKind::Path(p) => match p.segments.as_slice() {
                [only] => Some(WidthSpec::Param(only.text.clone())),
                _ => None,
            },
            _ => None,
        };
        let kind = &ast.types[ty].kind;
        let (signed, width) = if let TypeRefKind::UInt(w) = *kind {
            (false, WidthSpec::Lit(u32::from(w)))
        } else if let TypeRefKind::SInt(w) = *kind {
            (true, WidthSpec::Lit(u32::from(w)))
        } else if let TypeRefKind::UIntN(e) = *kind {
            (false, width_of(e)?)
        } else if let TypeRefKind::SIntN(e) = *kind {
            (true, width_of(e)?)
        } else {
            return None;
        };
        Some(Self { signed, width })
    }

    /// Önceki argümanlarla (ad, değer) çözülmüş aralık; genişlik bilinmiyorsa
    /// (negatif ya da `u32`'ye sığmayan değer dahil) `None`.
    fn resolve(&self, earlier: &[(&str, ArgValue)]) -> Option<ParamRange> {
        let width = match &self.width {
            WidthSpec::Lit(w) => *w,
            WidthSpec::Param(name) => {
                let &(_, v) = earlier.iter().find(|(n, _)| n == name)?;
                if v.neg {
                    return None;
                }
                u32::try_from(v.mag).ok()?
            }
        };
        Some(ParamRange {
            signed: self.signed,
            width,
        })
    }
}

/// Çözülmüş aralık: işaret ve genişlik.
#[derive(Clone, Copy)]
struct ParamRange {
    signed: bool,
    width: u32,
}

impl ParamRange {
    /// En büyük değer.
    fn max(self) -> u128 {
        let bits = if self.signed {
            self.width.saturating_sub(1)
        } else {
            self.width
        };
        if bits >= 128 {
            u128::MAX
        } else {
            (1u128 << bits) - 1
        }
    }

    /// En küçük değerin büyüklüğü: işaretsizde 0, iN'de 2^(N-1).
    fn min_mag(self) -> u128 {
        if !self.signed {
            return 0;
        }
        let bits = self.width.saturating_sub(1);
        if bits >= 128 {
            u128::MAX
        } else {
            1u128 << bits
        }
    }

    /// Argüman aralıkta mı.
    fn contains(self, v: ArgValue) -> bool {
        if v.neg {
            v.mag <= self.min_mag()
        } else {
            v.mag <= self.max()
        }
    }
}

fn collect_modules(ast: &SourceFile) -> HashMap<String, ModuleInfo> {
    let mut map = HashMap::new();
    for &item in &ast.items {
        if let ItemKind::Module(m) = &ast.items_arena[item].kind {
            let params = m
                .generics
                .iter()
                .map(|g| match &g.kind {
                    GenericParamKind::Type { name, .. } => (name.text.clone(), false),
                    GenericParamKind::Const { name, .. } => (name.text.clone(), true),
                })
                .collect();
            let ranges = m
                .generics
                .iter()
                .map(|g| match &g.kind {
                    GenericParamKind::Type { .. } => None,
                    GenericParamKind::Const { ty, .. } => RangeSpec::of(ast, *ty),
                })
                .collect();
            map.insert(
                m.name.text.clone(),
                ModuleInfo {
                    item,
                    params,
                    ranges,
                },
            );
        }
    }
    map
}

/// Generic bir modülün (ya da `extern`'in) adını taşıyan birden çok kök
/// öğe tanımı (#251, #720). Kök kapsamda modül, fonksiyon, sabit, tip ve
/// alan tek ad alanındadır (name-resolution.md §2, §6). Hangi tanımın
/// açılacağı belli değildir ve açılan şablon öğe listesinden düşer:
/// açılsaydı ikinci tanım çözümleyiciye hiç ulaşmazdı. Bu adlar açılmaz,
/// tanımların hepsi listede kalır ve çözümleyici ikincisine E1003 verir
/// (generic olmayan çiftteki gibi).
fn collect_duplicated(ast: &SourceFile) -> HashSet<String> {
    let mut defined: HashMap<&str, (usize, bool)> = HashMap::new();
    for &item in &ast.items {
        let kind = &ast.items_arena[item].kind;
        let Some(name) = volt_ast::visibility::item_name(kind) else {
            continue;
        };
        let generic = match kind {
            ItemKind::Module(m) => !m.generics.is_empty(),
            ItemKind::Extern(x) => !x.generics.is_empty(),
            _ => false,
        };
        let entry = defined.entry(name.text.as_str()).or_default();
        entry.0 += 1;
        entry.1 |= generic;
    }
    defined
        .into_iter()
        .filter(|&(_, (count, generic))| count > 1 && generic)
        .map(|(name, _)| name.to_string())
        .collect()
}

/// Bir örnekleme deyiminden okunan istek (arena ödünç alması bitmiş).
struct Request {
    stmt: Idx<Stmt>,
    target: String,
    target_span: Span,
    args: Vec<ArgInfo>,
    /// Her argümanın kaynaktaki konumu (ADR-0176).
    arg_spans: Vec<Span>,
}

/// Bir monomorf adını ilk kuran örnekleme: çakışma tanısı iki şablonu ve
/// iki örnek sitesini gösterir.
#[derive(Clone)]
struct NameOwner {
    template: Idx<Item>,
    /// Kurulan monomorf öğesi.
    item: Idx<Item>,
    /// Kaynaktaki yazılışı: `M<1, 8>`.
    written: String,
    /// Örneklemedeki modül adının konumu.
    site: Span,
}

enum ArgInfo {
    /// Derleme zamanı sabiti: değeri.
    Lit(ArgValue),
    Other(Span),
}

/// Birimde kalan bir modül adı (#250, harf büyüklüğü denetimi).
#[derive(Clone)]
struct ModuleEntry {
    item: Idx<Item>,
    name: String,
    /// Bildirimin adı ya da (monomorfta) adı kuran örnekleme.
    site: Span,
    /// Monomorfta: örneklemenin yazılışı (`M<8>`) ve şablonu.
    generated: Option<(String, Idx<Item>)>,
}

struct Mono<'a> {
    ast: &'a mut SourceFile,
    modules: HashMap<String, ModuleInfo>,
    /// Yinelenen adlar: örneklemeleri açılmaz (#251).
    duplicated: HashSet<String>,
    /// Birimin kök const'ları: adıyla verilen argümanın değeri (#471).
    consts: Consts,
    /// (şablon, argüman değerleri) → monomorf öğesi.
    produced: HashMap<(Idx<Item>, Vec<ArgValue>), Idx<Item>>,
    /// Üretilmiş monomorf adı → onu ilk kuran örnekleme (#205).
    names: HashMap<String, NameOwner>,
    /// Şablon öğesi → monomorfları (üretim sırasıyla).
    expansions: HashMap<Idx<Item>, Vec<Idx<Item>>>,
    diagnostics: Vec<Diagnostic>,
    /// Sonraki monomorfun span bağlamı (1'den başlar; 0 = orijinal).
    next_ctx: u16,
    /// Açılım düğüm bütçesi (ADR-0068 §6): monomorf klonları ve `for`
    /// açılımı AYNI sayaçtan düşer — derleme birimi başına bir tane.
    budget: ExpansionBudget,
    /// `declassify` kaydı monomorflara kopyalanan şablon düğümleri (#212).
    copied_declassify: Vec<Idx<Expr>>,
    /// Geçişin kök kapsamları (#691): öğe listesi [`Mono::rebuild_items`]'a
    /// kadar değişmez, monomorflar köke o zaman girer.
    roots: Roots,
}

impl Mono<'_> {
    fn run(&mut self) {
        let mut pending: Vec<Idx<Item>> = self
            .ast
            .items
            .iter()
            .copied()
            .filter(|&i| matches!(self.ast.items_arena[i].kind, ItemKind::Module(_)))
            .collect();
        for round in 0..=MAX_ROUNDS {
            let mut next = Vec::new();
            for item in pending {
                next.extend(self.process_module(item));
            }
            if next.is_empty() {
                return;
            }
            if round == MAX_ROUNDS {
                self.err_depth_exceeded(&next);
                return;
            }
            pending = next;
        }
    }

    /// Modül gövdesindeki generic örneklemeleri açar; yeni monomorfları döndürür.
    fn process_module(&mut self, item: Idx<Item>) -> Vec<Idx<Item>> {
        // Şablonun kendisi işlenmez: gövdesindeki `Inner<W>` ancak ikame
        // sonrası (klonda) literal argüman taşır.
        if self.is_generic_template(item) {
            return Vec::new();
        }
        // Modül seviyesi `for` açılımı (ADR-0056) önce: açılan gövdedeki
        // örneklemeler bu turun istekleri olur; klonlanmış generic
        // gövdede sınırlar ikame sonrası literaldir.
        unroll::unroll_module(
            self.ast,
            item,
            &mut self.next_ctx,
            &mut self.budget,
            &mut self.diagnostics,
            &self.roots,
        );
        let requests = self.collect_requests(item);
        let mut created = Vec::new();
        for req in requests {
            if let Some(new_item) = self.instantiate(&req) {
                created.push(new_item);
            }
        }
        created
    }

    fn is_generic_template(&self, item: Idx<Item>) -> bool {
        matches!(&self.ast.items_arena[item].kind, ItemKind::Module(m) if !m.generics.is_empty())
    }

    /// Birimde bu adlı bir generic modül (şablon) var mı?
    fn is_generic_name(&self, name: &str) -> bool {
        self.modules.get(name).is_some_and(|m| !m.params.is_empty())
    }

    fn collect_requests(&self, item: Idx<Item>) -> Vec<Request> {
        let ItemKind::Module(m) = &self.ast.items_arena[item].kind else {
            return Vec::new();
        };
        // Adıyla verilen argüman ancak modül kapsamında gölgelenmeyen bir
        // kök const'a bağlanır (name-resolution.md §4): port, generic
        // parametre ve gövdenin modül düzeyi bildirimleri onu örter.
        let mut chain = Scopes::module(self.ast, item, &self.roots);
        for &stmt in &m.body {
            if let Some(name) = decl_name(&self.ast.stmts[stmt].kind) {
                chain.declare_outer(name);
            }
        }
        m.body
            .iter()
            .filter_map(|&stmt| match &self.ast.stmts[stmt].kind {
                StmtKind::Instance(inst) => self.request_of(stmt, inst, &chain),
                _ => None,
            })
            .collect()
    }

    fn request_of(&self, stmt: Idx<Stmt>, inst: &InstanceDecl, chain: &Scopes) -> Option<Request> {
        if inst.module_path.segments.len() != 1 {
            return None;
        }
        let head = &inst.module_path.segments[0];
        if BuiltinPrim::from_name(&head.text).is_some() {
            return None; // stdlib primitifi — typeck denetler
        }
        // Argümansız örnek ancak generic modülü hedefliyorsa istektir:
        // generic parametrelerin varsayılan değeri yok (gramerde
        // `GenericParam` `= değer` almaz), sayı kuralı E2003 verir (#249).
        // Yoksa örnek, monomorfun adını taşıyan modüle sessizce bağlanırdı.
        if inst.generic_args.is_empty() && !self.is_generic_name(&head.text) {
            return None;
        }
        let args = inst
            .generic_args
            .iter()
            .map(|a| self.arg_info(a, chain))
            .collect();
        let arg_spans = inst
            .generic_args
            .iter()
            .map(|a| match a {
                GenericArg::Const(e) => self.ast.exprs[*e].span,
                GenericArg::Type(t) => self.ast.types[*t].span,
            })
            .collect();
        Some(Request {
            stmt,
            target: head.text.clone(),
            target_span: head.span,
            args,
            arg_spans,
        })
    }

    /// Argümanın değeri (#471): çıplak literal 2^128 - 1'e kadar (#207),
    /// negatif literal de (`M<-K>`, `M<(-K)>`; #485): değer işaret ve
    /// büyüklüktür, büyüklüğü `i128`'e sığmayan negatif literal de bir
    /// sabittir ve parametrenin tipine sığıp sığmadığı denetlenir (E2010).
    /// Sabit aritmetik ve kök const'un adı ayrıştırıcının sabit
    /// değerlendirmesiyle (`i128`). Ayrıştırıcı çıplak bir adı tip sayar
    /// (`M<NEG>` → `GenericArg::Type`); ad bir kök const'unsa değeri
    /// onunkidir.
    fn arg_info(&self, arg: &GenericArg, chain: &Scopes) -> ArgInfo {
        let root_const = |name: &str| !chain.bound_above_root(name);
        match arg {
            GenericArg::Const(e) => match self.signed_literal(*e) {
                Some(v) => ArgInfo::Lit(v),
                None => match eval_const_scoped(self.ast, &self.consts, *e, 0, &root_const) {
                    Some(v) => ArgInfo::Lit(ArgValue::of_i128(v)),
                    None => ArgInfo::Other(self.ast.exprs[*e].span),
                },
            },
            GenericArg::Type(t) => match self.named_const(*t, &root_const) {
                Some(v) => ArgInfo::Lit(ArgValue::of_i128(v)),
                None => ArgInfo::Other(self.ast.types[*t].span),
            },
        }
    }

    /// Literal ya da `-literal` argümanın değeri. Sıfırın işareti yoktur
    /// (`-0` ile `0` aynı monomorfu adlandırır).
    fn signed_literal(&self, e: Idx<Expr>) -> Option<ArgValue> {
        let magnitude = |e: Idx<Expr>| match self.ast.exprs[e].kind {
            ExprKind::IntLit { value, .. } => Some(value),
            _ => None,
        };
        match &self.ast.exprs[e].kind {
            ExprKind::Unary {
                op: volt_ast::UnOp::Neg,
                operand,
            } => magnitude(*operand).map(|mag| ArgValue::new(mag != 0, mag)),
            _ => magnitude(e).map(|mag| ArgValue::new(false, mag)),
        }
    }

    /// Tip konumundaki çıplak ad (`M<NEG>`) görünen bir kök const'sa değeri.
    fn named_const(&self, t: Idx<TypeRef>, root_const: &dyn Fn(&str) -> bool) -> Option<i128> {
        let ty = &self.ast.types[t];
        let TypeRefKind::Path { path, args } = &ty.kind else {
            return None;
        };
        let [seg] = path.segments.as_slice() else {
            return None;
        };
        if !args.is_empty() || !root_const(&seg.text) {
            return None;
        }
        let value = visible_const_in(self.ast, &self.consts, ty.span.file, &seg.text)?;
        eval_const(self.ast, &self.consts, value, 1)
    }

    /// İsteği doğrular, gerekirse klonlar, deyimi yeniden yazar.
    fn instantiate(&mut self, req: &Request) -> Option<Idx<Item>> {
        if self.duplicated.contains(&req.target) {
            self.clear_generic_args(req.stmt); // E1003 çözümleyicide (#251)
            return None;
        }
        let Some(info) = self.modules.get(&req.target) else {
            return None; // bilinmeyen modül — E1001 çözümleyicide
        };
        let (template, params, ranges) = (info.item, info.params.clone(), info.ranges.clone());
        let Some(values) = self.check_args(req, &params, &ranges) else {
            self.clear_generic_args(req.stmt); // kaskad bastırma
            return None;
        };
        let mangled = mangle(&req.target, &values);
        let key = (template, values);
        let (item, is_new) = match self.produced.get(&key) {
            Some(&existing) => (existing, false),
            None => {
                // Ad başka bir (şablon, argümanlar) demetine ait: iki farklı
                // şablon aynı adı kuruyor (#205). Yeniden adlandırma yok.
                if let Some(owner) = self.names.get(&mangled).cloned() {
                    let written = written(&req.target, &key.1);
                    self.err_name_collision(&owner, template, req, &written, &mangled);
                    self.clear_generic_args(req.stmt); // kaskad bastırma
                    return None;
                }
                // Bütçe (ADR-0068 §6): klon sayısı × şablon boyu da
                // sınırlı — aşımda tek E2027, sonraki örneklemeler açılmaz.
                if self.budget.exhausted() {
                    if self.budget.take_report() {
                        self.err_node_budget(req);
                    }
                    self.clear_generic_args(req.stmt);
                    return None;
                }
                // Argüman literaldir, değeriyle ikame edilir (2^128 - 1'e
                // kadar; doyurma yok, #207).
                let item = self.clone_template(template, key.1.clone(), mangled.clone());
                let owner = NameOwner {
                    template,
                    item,
                    written: written(&req.target, &key.1),
                    site: req.target_span,
                };
                self.names.insert(mangled.clone(), owner);
                self.produced.insert(key, item);
                self.expansions.entry(template).or_default().push(item);
                (item, true)
            }
        };
        self.record_arg_sites(item, &req.arg_spans);
        self.rewrite_instance(req.stmt, mangled);
        is_new.then_some(item)
    }

    /// Sayı/kind denetimi; başarıda argüman değerleri.
    fn check_args(
        &mut self,
        req: &Request,
        params: &[(String, bool)],
        ranges: &[Option<RangeSpec>],
    ) -> Option<Vec<ArgValue>> {
        if params.is_empty() {
            self.err_not_generic(req);
            return None;
        }
        if req.args.len() != params.len() {
            self.err_arity(req, params);
            return None;
        }
        let mut values = Vec::with_capacity(params.len());
        for ((arg, (pname, is_const)), range) in req.args.iter().zip(params).zip(ranges) {
            match (arg, is_const) {
                (ArgInfo::Lit(v), true) => {
                    // #262: argüman parametrenin tipine sığmalı; genişlik
                    // önceki bir parametreyse onun argümanı.
                    let earlier: Vec<(&str, ArgValue)> = params
                        .iter()
                        .map(|(n, _)| n.as_str())
                        .zip(values.iter().copied())
                        .collect();
                    let resolved = range.as_ref().and_then(|r| r.resolve(&earlier));
                    if let Some(range) = resolved.filter(|r| !r.contains(*v)) {
                        self.err_arg_out_of_range(req, pname, *v, range);
                        return None;
                    }
                    values.push(*v);
                }
                (ArgInfo::Other(span), true) => {
                    self.err_not_literal(req, pname, *span);
                    return None;
                }
                (ArgInfo::Lit(_), false) | (ArgInfo::Other(_), false) => {
                    self.err_type_param(req, pname);
                    return None;
                }
            }
        }
        Some(values)
    }

    /// Monomorfu adlandıran örneklemenin argüman konumları, parametre
    /// sırasıyla (`GenerateInfo::mono_params`, ADR-0176): tip denetimi
    /// kümenin dışındaki Trit argümanını bu konumda bildirir (#485).
    fn record_arg_sites(&mut self, item: Idx<Item>, arg_spans: &[Span]) {
        let ItemKind::Module(m) = &self.ast.items_arena[item].kind else {
            return;
        };
        let key = m.name.span;
        if let Some(params) = self.ast.generate.mono_params.get_mut(&key) {
            for (param, &span) in params.iter_mut().zip(arg_spans) {
                param.args.push(span);
            }
        }
    }

    /// Şablonu klonlar; `values` generic parametrelerin sırasıyla değeri.
    fn clone_template(
        &mut self,
        template: Idx<Item>,
        values: Vec<ArgValue>,
        mangled: String,
    ) -> Idx<Item> {
        let (span, doc, visibility) = {
            let it = &self.ast.items_arena[template];
            (it.span, it.doc.clone(), it.visibility)
        };
        // Şablon arena'da kalır; klon yeni düğümlerle kurulur. Cloner
        // `&mut SourceFile` isterken şablona `&ModuleDecl` tutulamaz —
        // bildirim geçici olarak öğeden alınır, klon bitince geri konur.
        let template_decl = take_module_shallow(self.ast, template);
        let (attrs, kind) = {
            let attrs_src = template_attrs(self.ast, template);
            let ctx = self.next_ctx;
            self.next_ctx = self.next_ctx.saturating_add(1);
            // Kapsam zinciri: modül kapsamının ilk bildirimleri const generic
            // parametreler (name-resolution.md §5); gövdede onlara bağlanan
            // yol literal olur, iç kapsamda yeniden bildirilen ad olmaz (#130).
            // Literal parametrenin bildirilen tipini taşır (#468).
            let params: Vec<(Name, ArgValue, Idx<TypeRef>)> = template_decl
                .generics
                .iter()
                .filter_map(|g| match &g.kind {
                    GenericParamKind::Const { name, ty } => Some((name.clone(), *ty)),
                    GenericParamKind::Type { .. } => None,
                })
                .zip(values)
                .map(|((name, ty), value)| (name, value, ty))
                .collect();
            let mut cloner = Cloner::new(self.ast, &mut self.budget, ctx).with_generics(&params);
            let module = cloner.clone_module(&template_decl, mangled);
            let attrs = cloner.clone_attrs(&attrs_src);
            let copied = cloner.take_copied_declassify();
            self.copied_declassify.extend(copied);
            // Çözücü parametreleri bu tablodan bildirir (gölgeleme, E1003)
            // ve bildirilen tiplerini çözer (ADR-0176); ikisi tek yazımdır.
            let names = params.iter().map(|(n, _, _)| cloner.tag_name(n)).collect();
            let declared = params
                .iter()
                .map(|&(_, value, ty)| MonoParam {
                    ty,
                    negative: value.neg,
                    magnitude: value.mag,
                    args: Vec::new(),
                })
                .collect();
            cloner.ast.write(|ast| {
                ast.generate.mono_generics.insert(module.name.span, names);
                ast.generate.mono_params.insert(module.name.span, declared);
            });
            (attrs, ItemKind::Module(module))
        };
        restore_module_shallow(self.ast, template, template_decl);
        self.budget.charge(1);
        self.ast.items_arena.alloc(Item {
            span,
            attrs,
            doc,
            visibility,
            kind,
        })
    }

    fn rewrite_instance(&mut self, stmt: Idx<Stmt>, mangled: String) {
        if let StmtKind::Instance(inst) = &mut self.ast.stmts[stmt].kind {
            let span = inst.module_path.segments[0].span;
            inst.module_path.span = span;
            inst.module_path.segments = vec![Name {
                text: mangled,
                span,
            }];
            inst.generic_args.clear();
        }
    }

    fn clear_generic_args(&mut self, stmt: Idx<Stmt>) {
        if let StmtKind::Instance(inst) = &mut self.ast.stmts[stmt].kind {
            inst.generic_args.clear();
        }
    }

    /// #250: birimde kalan modül adları (kullanıcı modülleri, hiç
    /// örneklenmeyen generic modüller ve monomorflar) yalnız harf
    /// büyüklüğüyle ayrılamaz. Her modül adını taşıyan dosyalara yazılır
    /// (`rtl/<Modül>.sv`, `constraints/<Modül>.sdc`): büyük/küçük harf
    /// duyarsız dosya sisteminde (Windows, macOS) `Foo.sv` ile `foo.sv` tek
    /// dosyadır; SVA dosyası ve denetleyicisi adın küçük harflisini kullanır
    /// (`formal/foo.sva`, `foo_sva`), orada her sistemde tek dosyadır. Volt
    /// adı değiştirmez (ADR-0090): E1003. Birebir aynı ad çözümleyicinin
    /// E1003'üdür (aynı kapsamda çift tanım); burada atlanır. Sıra kaynak
    /// sırasıdır: tanı her sonraki adda, kümenin ilk adına karşı.
    fn check_case_collisions(&mut self) {
        let mut entries: Vec<ModuleEntry> = self
            .ast
            .items
            .iter()
            .filter_map(|&item| match &self.ast.items_arena[item].kind {
                ItemKind::Module(m) => Some(self.module_entry(item, &m.name)),
                _ => None,
            })
            .collect();
        entries.sort_by_key(|e| span_order(e.site));
        let mut first: HashMap<String, usize> = HashMap::new();
        for i in 0..entries.len() {
            let folded = entries[i].name.to_lowercase();
            match first.get(&folded) {
                Some(&j) if entries[j].name != entries[i].name => {
                    let (a, b) = (entries[j].clone(), entries[i].clone());
                    if !self.reported_as_driver_collision(&a, &b) {
                        self.err_case_collision(&a, &b);
                    }
                }
                Some(_) => {}
                None => {
                    first.insert(folded, i);
                }
            }
        }
    }

    /// Öğe listesindeki modülün adı ve kökeni: monomorf ise onu kuran
    /// örnekleme, değilse bildirimin adı.
    fn module_entry(&self, item: Idx<Item>, name: &Name) -> ModuleEntry {
        match self.names.get(&name.text) {
            Some(owner) if owner.item == item => ModuleEntry {
                item,
                name: name.text.clone(),
                site: owner.site,
                generated: Some((owner.written.clone(), owner.template)),
            },
            _ => ModuleEntry {
                item,
                name: name.text.clone(),
                site: name.span,
                generated: None,
            },
        }
    }

    /// İki bildirilen `@mmio` modülünün sürücü dosya kökü aynıysa
    /// (`GpioRegs`/`GPIORegs` → `gpio_regs`) `@mmio` açılımı çifti E1014
    /// ile zaten raporladı (ADR-0079 §2): aynı kök nedene ikinci tanı yok.
    /// Kökleri ayrılan çift (`AbC` → `ab_c`, `abc`) E1014 almaz, E1003 alır.
    fn reported_as_driver_collision(&self, a: &ModuleEntry, b: &ModuleEntry) -> bool {
        let is_mmio = |e: &ModuleEntry| {
            e.generated.is_none()
                && self.ast.items_arena[e.item]
                    .attrs
                    .iter()
                    .any(|attr| attr.name.text == "mmio")
        };
        is_mmio(a)
            && is_mmio(b)
            && volt_ast::mmio_names::file_stem(&a.name) == volt_ast::mmio_names::file_stem(&b.name)
    }

    /// Klonlanan şablonun `declassify` kaydı düşer (#212): örneklenen
    /// şablon `items`tan çıkar, düğümü tasarımda yok; W3008'i (iz kaydı)
    /// kopyaları verir, çözümlenmemiş şablon düğümü değil.
    fn drop_copied_declassify(&mut self) {
        for e in std::mem::take(&mut self.copied_declassify) {
            self.ast.trust.declassify.remove(&e);
        }
    }

    /// Kullanılan şablonlar yerine monomorfları (şablon konumunda).
    fn rebuild_items(&mut self) {
        let old = std::mem::take(&mut self.ast.items);
        let mut items = Vec::with_capacity(old.len());
        for item in old {
            match self.expansions.get(&item) {
                Some(monos) => items.extend(monos.iter().copied()),
                None => items.push(item),
            }
        }
        self.ast.items = items;
    }

    // ═══ Tanılar (5 parça: kod, konum, açıklama, öneri, spec notu) ═══

    /// #205: iki farklı şablon aynı monomorf adını kuruyor — E1003
    /// (ADR-0090: üretilen ad değiştirilmez). İleti iki örneklemeyi kaynak
    /// sırasıyla adlandırır; birincil etiket sonrakinde, böylece ileti
    /// örneklerin açılış sırasından bağımsızdır. İki şablon adı da
    /// etiketlenir; help hangi modüllerin adının değişebileceğini söyler.
    fn err_name_collision(
        &mut self,
        owner: &NameOwner,
        template: Idx<Item>,
        req: &Request,
        written: &str,
        name: &str,
    ) {
        let this = (req.target_span, written, template);
        let other = (owner.site, owner.written.as_str(), owner.template);
        let (first, second) = if span_order(other.0) <= span_order(this.0) {
            (other, this)
        } else {
            (this, other)
        };
        let (a, b) = (first.1, second.1);
        let (ta, ta_span) = self.module_name(first.2);
        let (tb, tb_span) = self.module_name(second.2);
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E1003,
                lstr!(en: "'{name}' is the generated module name of both {a} and {b}";
                      tr: "'{name}' hem {a} hem {b} için üretilen modül adı"),
                LabeledSpan::primary(
                    second.0,
                    lstr!(en: "becomes '{name}'"; tr: "'{name}' adını alıyor"),
                ),
                lstr!(en: "rename generic module '{ta}' or '{tb}' — Volt does not rename generated SystemVerilog module names";
                      tr: "'{ta}' ya da '{tb}' generic modülünü yeniden adlandırın — Volt üretilen SystemVerilog modül adlarını değiştirmez"),
            )
            .with_secondary(first.0, lstr!(en: "also '{name}'"; tr: "bu da '{name}'"))
            .with_secondary(ta_span, lstr!(en: "generic module '{ta}'"; tr: "generic modül '{ta}'"))
            .with_secondary(tb_span, lstr!(en: "generic module '{tb}'"; tr: "generic modül '{tb}'"))
            .with_note(
                NoteKind::Reason,
                lstr!(en: "a generic instance's module name is the module name followed by its argument values: {a} becomes '{name}'";
                      tr: "generic örneğin modül adı, modül adının ardına argüman değerleri eklenerek kurulur: {a} '{name}' olur"),
            ),
        );
    }

    /// #250: `a` (kaynakta önce) ve `b` yalnız harf büyüklüğüyle ayrılıyor —
    /// E1003, birincil etiket `b`'de. Monomorfun etiketi örnek sitesinde,
    /// şablonun adı da etiketlenir; help yeniden adlandırılabilecek iki
    /// modülü (monomorfta generic modülü) söyler.
    fn err_case_collision(&mut self, a: &ModuleEntry, b: &ModuleEntry) {
        let (an, bn) = (a.name.as_str(), b.name.as_str());
        let lower = bn.to_lowercase();
        let (ra, rb) = (self.rename_target(a), self.rename_target(b));
        let mut d = Diagnostic::error(
            ErrorCode::E1003,
            lstr!(en: "module names '{an}' and '{bn}' differ only in letter case";
                  tr: "'{an}' ve '{bn}' modül adları yalnız harf büyüklüğünde ayrılıyor"),
            LabeledSpan::primary(b.site, self.entry_label(b)),
            lstr!(en: "rename {ra} or {rb} — Volt does not rename SystemVerilog module names";
                  tr: "{ra} ya da {rb} yeniden adlandırın — Volt SystemVerilog modül adlarını değiştirmez"),
        )
        .with_secondary(a.site, self.entry_label(a));
        for e in [a, b] {
            if let Some((_, template)) = &e.generated {
                let (t, t_span) = self.module_name(*template);
                d = d.with_secondary(
                    t_span,
                    lstr!(en: "generic module '{t}'"; tr: "generic modül '{t}'"),
                );
            }
        }
        self.diagnostics.push(d.with_note(
            NoteKind::Reason,
            lstr!(en: "each module is written to files named after it: 'rtl/{an}.sv' and 'rtl/{bn}.sv' are one file where file names ignore letter case (Windows, macOS), and the contracts of both would go to 'formal/{lower}.sva' on every system";
                  tr: "her modül adını taşıyan dosyalara yazılır: 'rtl/{an}.sv' ile 'rtl/{bn}.sv' dosya adlarında harf büyüklüğünü ayırmayan sistemlerde (Windows, macOS) tek dosyadır; ikisinin kontratları da her sistemde 'formal/{lower}.sva' dosyasına giderdi"),
        ));
    }

    /// Ad etiketi: bildirilen modül ya da adı kuran örnekleme.
    fn entry_label(&self, e: &ModuleEntry) -> String {
        let name = &e.name;
        match &e.generated {
            Some((written, _)) => {
                lstr!(en: "{written} becomes '{name}'"; tr: "{written} '{name}' adını alıyor")
            }
            None => lstr!(en: "module '{name}'"; tr: "modül '{name}'"),
        }
    }

    /// Yeniden adlandırılabilecek modül: monomorfta generic modül.
    fn rename_target(&self, e: &ModuleEntry) -> String {
        match &e.generated {
            Some((_, template)) => {
                let t = self.module_name(*template).0;
                lstr!(en: "generic module '{t}'"; tr: "'{t}' generic modülünü")
            }
            None => {
                let name = &e.name;
                lstr!(en: "module '{name}'"; tr: "'{name}' modülünü")
            }
        }
    }

    /// Şablon öğesinin adı ve ad konumu.
    fn module_name(&self, item: Idx<Item>) -> (String, Span) {
        match &self.ast.items_arena[item].kind {
            ItemKind::Module(m) => (m.name.text.clone(), m.name.span),
            _ => unreachable!("yalnız modüller monomorflanır"),
        }
    }

    fn err_not_generic(&mut self, req: &Request) {
        let name = &req.target;
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E2003,
                lstr!(en: "'{name}' takes no generic arguments"; tr: "'{name}' generic argüman almaz"),
                LabeledSpan::primary(
                    req.target_span,
                    lstr!(en: "module is not generic"; tr: "modül generic değil"),
                ),
                lstr!(en: "write it as {name} {{ ... }}, or add <const N: u32> to the module";
                      tr: "{name} {{ ... }} biçiminde yazın ya da modüle <const N: u32> ekleyin"),
            )
            .with_note(NoteKind::Note, adr_note()),
        );
    }

    fn err_arity(&mut self, req: &Request, params: &[(String, bool)]) {
        let (name, got, want) = (&req.target, req.args.len(), params.len());
        let message = lstr!(en: "'{name}' expects {want} generic argument(s), got {got}";
                            tr: "'{name}' {want} generic argüman bekler, {got} verildi");
        if got > 0 {
            self.diagnostics.push(
                Diagnostic::error(
                    ErrorCode::E2003,
                    message,
                    LabeledSpan::primary(
                        req.target_span,
                        lstr!(en: "wrong generic argument count"; tr: "yanlış generic argüman sayısı"),
                    ),
                    lstr!(en: "give exactly {want} argument(s), one per <const ...> parameter";
                          tr: "her <const ...> parametresi için bir tane, tam {want} argüman verin"),
                )
                .with_note(NoteKind::Note, adr_note()),
            );
            return;
        }
        // #249: argümansız örnek — parametreleri adlarıyla ve bir yazılışla.
        let names: Vec<String> = params.iter().map(|(p, _)| format!("'{p}'")).collect();
        let names = names.join(", ");
        let example = vec!["8"; want].join(", ");
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E2003,
                message,
                LabeledSpan::primary(
                    req.target_span,
                    lstr!(en: "generic module instantiated without generic arguments";
                          tr: "generic modül generic argümansız örneklenmiş"),
                ),
                lstr!(en: "give a value for each generic parameter ({names}), e.g. {name}<{example}> {{ ... }}";
                      tr: "her generic parametre ({names}) için bir değer verin, ör. {name}<{example}> {{ ... }}"),
            )
            .with_note(
                NoteKind::Reason,
                lstr!(en: "generic parameters have no default values; each argument tuple builds its own module";
                      tr: "generic parametrelerin varsayılan değeri yoktur; her argüman demeti kendi modülünü kurar"),
            )
            .with_note(NoteKind::Note, adr_note()),
        );
    }

    fn err_not_literal(&mut self, req: &Request, param: &str, span: Span) {
        let name = &req.target;
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E2008,
                lstr!(en: "{name} {param} must be a compile-time constant";
                      tr: "{name} {param} derleme zamanı sabiti olmalı"),
                LabeledSpan::primary(
                    span,
                    lstr!(en: "not a compile-time constant"; tr: "derleme zamanı sabiti değil"),
                ),
                lstr!(en: "write a literal or the name of a const item, e.g. {name}<8> {{ ... }}";
                      tr: "bir literal ya da bir const öğesinin adını yazın, ör. {name}<8> {{ ... }}"),
            )
            .with_note(
                NoteKind::Reason,
                lstr!(en: "the monomorphised module name is built from the argument values";
                      tr: "monomorf modül adı argüman değerlerinden kurulur"),
            ),
        );
    }

    /// E2010 (#262): generic argüman parametrenin tipine sığmıyor.
    fn err_arg_out_of_range(
        &mut self,
        req: &Request,
        param: &str,
        value: ArgValue,
        range: ParamRange,
    ) {
        let name = &req.target;
        let ty = if range.signed {
            format!("i{}", range.width)
        } else {
            format!("u{}", range.width)
        };
        let max = range.max();
        let min = ArgValue::new(true, range.min_mag());
        // Negatif argüman alt sınırın altındadır (#471); iletisi o sınırı,
        // yardımı aralığı söyler. İşaretsiz parametreye negatif değer ancak
        // işaretli bir tiple sığar.
        let (message, help) = match (value.neg, range.signed) {
            (false, _) => (
                lstr!(en: "generic argument {value} does not fit in the parameter {param} : {ty} of {name} (maximum {max})";
                      tr: "{value} generic argümanı {name} modülünün {param} : {ty} parametresine sığmıyor (en çok {max})"),
                lstr!(en: "use a value up to {max}, or declare {param} with a wider type";
                      tr: "en çok {max} olan bir değer kullanın ya da {param}'yi daha geniş bir tiple bildirin"),
            ),
            (true, true) => (
                lstr!(en: "generic argument {value} does not fit in the parameter {param} : {ty} of {name} (minimum {min})";
                      tr: "{value} generic argümanı {name} modülünün {param} : {ty} parametresine sığmıyor (en az {min})"),
                lstr!(en: "use a value from {min} to {max}, or declare {param} with a wider type";
                      tr: "{min} ile {max} arasında bir değer kullanın ya da {param}'yi daha geniş bir tiple bildirin"),
            ),
            (true, false) => (
                lstr!(en: "generic argument {value} does not fit in the parameter {param} : {ty} of {name} (minimum 0)";
                      tr: "{value} generic argümanı {name} modülünün {param} : {ty} parametresine sığmıyor (en az 0)"),
                lstr!(en: "use a value from 0 to {max}, or declare {param} with a signed type";
                      tr: "0 ile {max} arasında bir değer kullanın ya da {param}'yi işaretli bir tiple bildirin"),
            ),
        };
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E2010,
                message,
                LabeledSpan::primary(
                    req.target_span,
                    lstr!(en: "{param} = {value} is outside the parameter's type";
                          tr: "{param} = {value} parametrenin tipinin dışında"),
                ),
                help,
            )
            .with_note(
                NoteKind::Reason,
                lstr!(en: "the argument becomes a literal of the parameter's type inside the module; a value that does not fit would be cut";
                      tr: "argüman modülün içinde parametrenin tipinde bir literal olur; sığmayan değer kesilirdi"),
            ),
        );
    }

    fn err_type_param(&mut self, req: &Request, param: &str) {
        let name = &req.target;
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E0003,
                lstr!(en: "type generic arguments on user modules are not supported yet ('{name}<{param}>')";
                      tr: "kullanıcı modüllerinde tip generic argümanı henüz desteklenmiyor ('{name}<{param}>')"),
                LabeledSpan::primary(
                    req.target_span,
                    lstr!(en: "only <const N: u32> parameters can be instantiated";
                          tr: "yalnız <const N: u32> parametreleri örneklenebilir"),
                ),
                lstr!(en: "use a const width parameter and sint<W>/uint<W> port types";
                      tr: "const genişlik parametresi ve sint<W>/uint<W> port tipleri kullanın"),
            )
            .with_note(NoteKind::Note, adr_note()),
        );
    }

    /// Açılım düğüm bütçesi aşıldı (ADR-0068 §6) — birimde tek E2027.
    fn err_node_budget(&mut self, req: &Request) {
        let target = &req.target;
        self.diagnostics.push(Diagnostic::error(
            ErrorCode::E2027,
            lstr!(
                en: "instantiating generic module '{target}' exceeded the AST node budget ({MAX_EXPANSION_NODES} nodes per compilation unit)";
                tr: "'{target}' generic modülünü örneklemek AST düğüm bütçesini aştı (derleme birimi başına {MAX_EXPANSION_NODES} düğüm)"
            ),
            LabeledSpan::primary(
                req.target_span,
                lstr!(en: "this instantiation is not expanded"; tr: "bu örnekleme açılmadı"),
            ),
            lstr!(
                en: "use fewer distinct generic arguments, or shrink the generic module body";
                tr: "daha az farklı generic argüman kullanın ya da generic modül gövdesini küçültün"
            ),
        ));
    }

    fn err_depth_exceeded(&mut self, items: &[Idx<Item>]) {
        let Some(&first) = items.first() else {
            return;
        };
        let span = self.ast.items_arena[first].span;
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E2003,
                lstr!(en: "generic instantiation depth exceeded ({MAX_ROUNDS} rounds)";
                      tr: "generic örnekleme derinliği aşıldı ({MAX_ROUNDS} tur)"),
                LabeledSpan::primary(
                    span,
                    lstr!(en: "instantiations keep producing new modules"; tr: "örneklemeler sürekli yeni modül üretiyor"),
                ),
                lstr!(en: "break the recursive generic instantiation chain";
                      tr: "özyinelemeli generic örnekleme zincirini kırın"),
            )
            .with_note(NoteKind::Note, adr_note()),
        );
    }
}

fn adr_note() -> String {
    lstr!(en: "generic instantiation is monomorphised per argument tuple";
          tr: "generic örnekleme argüman demeti başına monomorflanır")
}

/// `FirFilter<8, 16>` → `FirFilter_8_16`.
fn mangle(name: &str, values: &[ArgValue]) -> String {
    let mut out = name.to_string();
    for v in values {
        out.push('_');
        out.push_str(&v.mangled());
    }
    out
}

/// `M<1, 8>`: örneklemenin kaynaktaki yazılışı (değerler ondalık).
fn written(name: &str, values: &[ArgValue]) -> String {
    let args: Vec<String> = values.iter().map(ArgValue::to_string).collect();
    format!("{name}<{}>", args.join(", "))
}

/// Konumların kaynak sırası (dosya, bayt, açılım bağlamı): tanının
/// iletisi örneklerin açılış sırasından bağımsız olsun.
fn span_order(span: Span) -> (u32, u32, u16) {
    (span.file.0, span.start, span.ctx)
}

/// Şablon modülü öğeden geçici olarak çıkarır (yerine boş `Error`).
/// Klon, arena'ya yeni düğümler eklerken `&mut SourceFile` gerekir;
/// şablona eş zamanlı `&ModuleDecl` tutmak ödünç kuralını bozar.
fn take_module_shallow(ast: &mut SourceFile, item: Idx<Item>) -> volt_ast::ModuleDecl {
    match std::mem::replace(&mut ast.items_arena[item].kind, ItemKind::Error) {
        ItemKind::Module(m) => m,
        _ => unreachable!("yalnız modüller monomorflanır"),
    }
}

fn restore_module_shallow(ast: &mut SourceFile, item: Idx<Item>, m: volt_ast::ModuleDecl) {
    ast.items_arena[item].kind = ItemKind::Module(m);
}

/// Öğe niteliklerinin sığ kopyası (Cloner derinini alır).
fn template_attrs(ast: &SourceFile, item: Idx<Item>) -> Vec<volt_ast::Attribute> {
    ast.items_arena[item]
        .attrs
        .iter()
        .map(|a| volt_ast::Attribute {
            span: a.span,
            name: a.name.clone(),
            args: a
                .args
                .iter()
                .map(|arg| match arg {
                    volt_ast::AttrArg::Named { name, value } => volt_ast::AttrArg::Named {
                        name: name.clone(),
                        value: *value,
                    },
                    volt_ast::AttrArg::Positional(e) => volt_ast::AttrArg::Positional(*e),
                })
                .collect(),
        })
        .collect()
}
