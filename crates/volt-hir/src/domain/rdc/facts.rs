//! Modül olguları (ADR-0065 §1): saat portları ve etkin reset'leri,
//! ham reset portları, birim kökü. Denetimler bu tabloyu okur; AST'ye ve
//! çözümleme sonucuna yalnız burada bakılır.

use std::collections::{HashMap, HashSet};

use volt_ast::{
    builtin::BuiltinPrim, ClockEdge, ExprKind, InstanceDecl, ItemKind, ModuleDecl, OnBlock,
    OnTrigger, Port, PortBinding, PortDir, RegDecl, ResetPolarity, ResetSpec, ResetSync,
    SourceFile, StmtKind,
};
use volt_span::Span;

use super::super::{DomainId, DomainResult, DomainSource};
use crate::port_class::{DefTypes, SignalClass};
use crate::resolve::{DefId, DefKind, ResolveResult};

/// Alanında `reset` yazılmamış saatin reset'i — sv-emit'in ürettiği
/// (sv-mapping.md §7): `sync active_high`, port `rst`.
pub(super) const DEFAULT_RESET: ResetSpec = ResetSpec {
    sync: ResetSync::Sync,
    polarity: ResetPolarity::ActiveHigh,
};

pub(super) struct UnitFacts<'a> {
    pub(super) ast: &'a SourceFile,
    pub(super) modules: Vec<ModuleFacts<'a>>,
    /// Modül tanımı → `modules` indeksi (örnekleme hedefi araması).
    pub(super) by_def: HashMap<DefId, usize>,
    /// Modül başına [`reset_samplers`]'ın sonucu: bir kez, çocuklardan
    /// yukarı hesaplanır. Bir modülün sonucu, onu örnekleyen ebeveyn için
    /// çocuğun özetidir (ADR-0158).
    pub(super) samplers: Vec<ModuleSamplers>,
}

pub(super) struct ModuleFacts<'a> {
    pub(super) decl: &'a ModuleDecl,
    pub(super) clocks: Vec<ClockFact<'a>>,
    /// Örnek çıkışı saatlerinin Volt modülü örneklerine bağlanması.
    pub(super) inst_clocks: Vec<InstClockFact<'a>>,
    /// Modülün Volt modülü örnekleri (çocuk özetinin çevrildiği yer).
    pub(super) children: Vec<ChildFact<'a>>,
    pub(super) raws: Vec<RawFact<'a>>,
    /// Birimde hiçbir modül bu modülü örneklemiyor (W3009 kapsamı).
    pub(super) is_root: bool,
}

/// Bir Volt modülü örneği ve saat portlarının bağlamaları (ADR-0158).
pub(super) struct ChildFact<'a> {
    /// Örneğin adı (`w`) ve konumu.
    pub(super) name: &'a str,
    pub(super) span: Span,
    /// Örneğin tanımı: çocuğun saat çıkışının alanı
    /// `DomainResult::instance_clocks[(örnek, port)]`'tan okunur (ADR-0159).
    pub(super) inst: Option<DefId>,
    /// Çocuk modülün tanımı (`UnitFacts::by_def` anahtarı) ve adı.
    pub(super) child: DefId,
    pub(super) module: String,
    /// Saat bağlamaları: (çocuğun portu, bağlamanın konumu, bağlanan saat).
    /// Saat olmayan ya da çözülemeyen değer listede yoktur.
    pub(super) bindings: Vec<(&'a str, Span, Bound)>,
}

/// Bir saat bağlamasının değeri, ebeveynde (ADR-0150 Karar 1-2).
pub(super) enum Bound {
    /// Ebeveynin saat portu (`ModuleFacts::clocks` indeksi).
    Port(usize),
    /// Bir örneğin saat çıkışı (`p.c0`): ad ve `instance_clocks`'tan alan.
    InstClock(String, u32),
}

pub(super) struct ClockFact<'a> {
    pub(super) port: &'a Port,
    pub(super) def: DefId,
    /// Saatin alanı (`DomainResult::domains` indeksi): R5/R5' saati alan
    /// olarak sayar (ADR-0150).
    pub(super) domain: u32,
    /// Alan bir `domain` bildirimi ise onun tanımı (ham port `@D` eşlemesi).
    pub(super) decl: Option<DefId>,
    /// Etkin reset; `None` = `reset = none` (reset'ten etkilenmez).
    pub(super) reset: Option<ResetSpec>,
    /// `reset = ...` alanı; yazılmamışsa alan adı (örtük alanda port adı).
    pub(super) reset_span: Span,
    /// Saat modülde reset'li flop sürebilecek bir yerde kullanılıyor
    /// (flop'u olmayan saat reset örneklemez — R5 yalnız kullanılan
    /// saatleri sayar). Reset'siz yerleşik saat bağlaması
    /// (`AsyncDualPortRam.wr_clk`) ve extern örneği bağlaması kullanım
    /// sayılmaz.
    pub(super) used: bool,
    /// Saat flop sürebiliyor (domain-inference.md K8c, ADR-0156):
    /// [`flop_clock_sites`] ve `sync()`'in hedef ve yakalama saatleri.
    /// Yalnız açıklamada (`@saat`) geçen, yalnız bir saat çıkış portuna
    /// atanan (`co = b_clk`, `cout = p.c0`; ADR-0150 kural 2, #79, #512)
    /// ve kenarsız alanın saati flop sürmez. Volt modülü örneklerinin
    /// bağlamaları burada değil, `children`'dadır.
    pub(super) drives: bool,
    /// Saatin reset taşıyan bağlamayla bağlandığı Volt modülü örnekleri
    /// (sv-mapping.md §7.1: çocuk saati kullanmasa da sayılır, tutucu).
    /// Özeti kullanılan çocukta (ADR-0158) sayım çocuğun özetinden gelir.
    pub(super) children: Vec<&'a str>,
    /// Alanı kenarsız (`clock = none`, ADR-0098): flop süremez.
    pub(super) edgeless: bool,
    /// Saat çıkış portu (`out c0 : clock`, ADR-0159): modül onu sürer,
    /// ebeveyn bağlamaz. Ebeveynde örneğin saat çıkışıdır (`w.c0`).
    pub(super) output: bool,
}

/// Bir örneğin saat çıkışının (`p.c0`) bir Volt modülü örneğinin saat
/// portuna bağlanması (ADR-0150 kural 2, #208): o çocuğun flop'ları bu
/// saatle ve ebeveynin aynı adlı otomatik reset'iyle çalışır.
pub(super) struct InstClockFact<'a> {
    /// Tanıda görünen ad: `p.c0`.
    pub(super) name: String,
    pub(super) binding: &'a PortBinding,
    /// Saati alan çocuk örneğin adı (`b0`).
    pub(super) inst: &'a str,
    /// `DomainResult::instance_clocks`'tan (K8): örnek saatinin alanı.
    pub(super) domain: u32,
    /// Çocuk modülün tanımı (`UnitFacts::by_def` anahtarı).
    pub(super) child: DefId,
}

/// Bir otomatik reset portunu örnekleyen saat (R5/R5', ADR-0150).
#[derive(Clone)]
pub(super) struct Sampler {
    /// Tanıda görünen ad: saat portu (`osc`), örnek çıkışı (`p.c0`) ya da
    /// bir çocuğun iç saati, yoluyla (`w.p.c0`, ADR-0158).
    pub(super) name: String,
    pub(super) span: Span,
    pub(super) key: ClockKey,
    pub(super) reset: ResetSpec,
    /// `reset = ...` alanının etiketi; örtük alanda ve örnek çıkışında yok.
    pub(super) reset_label: Option<Span>,
    /// Bu modülün saat portuysa onun indeksi (`ModuleFacts::clocks`);
    /// `None`: modülün içindeki bir saat (örnek çıkışı, çocuğun iç saati).
    pub(super) port: Option<usize>,
    /// İç saatte, o saatle çalışan her çocuk (#515): aynı kimlikli iç
    /// saatler tek üyedir (ADR-0150), çocukları birleşir. Saat portunda
    /// boş.
    pub(super) reach: Vec<Reach>,
}

/// Bir iç saatle çalışan çocuk örneği (#515).
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Reach {
    /// Saatin, yolun sondan bir önceki modülündeki adı (`p.c0`); yol tek
    /// seviyeyse bu modüldeki adı.
    pub(super) net: String,
    /// Bu modülden o saate bağlı çocuğa kadar örnekler: (örnek adı, modül
    /// adı). `p.c0`'a bağlı `b0`: `[(b0, B)]`; `w`'nin içindeki `p.c0`'a
    /// bağlı `c`: `[(w, PllCnt), (c, CoreCnt)]`.
    pub(super) route: Vec<(String, String)>,
}

/// Saat kimliği (ADR-0150 Karar 1): alan. Bir çocuğun içinde açılan alan
/// (bildirilmemiş, örnek başına; `p.c0`) ebeveynde örnek yoluyla ayrılır:
/// bir modülün iki örneğinin iç saatleri iki saattir (ADR-0158).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ClockKey {
    pub(super) domain: u32,
    pub(super) path: Option<String>,
}

/// Bir modülün reset örnekleyicileri ve özeti kullanılan çocuklarının
/// çevrilmiş üyeleri.
#[derive(Default)]
pub(super) struct ModuleSamplers {
    pub(super) members: Vec<Sampler>,
    /// Özeti kullanılan her çocuk örneği için, çevrilmiş üyelerinin
    /// (otomatik port adı, kimlik) listesi: kimliklerin hepsi bir çocuğun
    /// üyeleri arasındaysa paylaşım o çocukta zaten bildirilmiştir.
    pub(super) covered: Vec<Vec<(&'static str, ClockKey)>>,
}

pub(super) struct RawFact<'a> {
    pub(super) port: &'a Port,
    pub(super) def: DefId,
    /// `@D` anotasyonunun çözüldüğü alan bildirimi.
    pub(super) ann: Option<DefId>,
    /// `reset(sync|async, polarite)`; yazılmamışsa beslediği alandan.
    pub(super) spec: Option<ResetSpec>,
}

impl<'a> UnitFacts<'a> {
    pub(super) fn collect(
        ast: &'a SourceFile,
        res: &ResolveResult,
        classes: DefTypes<'_>,
        dom: &DomainResult,
    ) -> Self {
        let instantiated: HashSet<DefId> = res.instance_module.values().copied().collect();
        let mut modules = Vec::new();
        let mut by_def = HashMap::new();
        for &item in &ast.items {
            let ItemKind::Module(m) = &ast.items_arena[item].kind else {
                continue;
            };
            let Some(&def) = res.decl_spans.get(&m.name.span) else {
                continue;
            };
            by_def.insert(def, modules.len());
            let clocks = clock_facts(ast, res, classes, dom, m);
            let children = child_facts(ast, res, dom, m, &clocks);
            modules.push(ModuleFacts {
                decl: m,
                clocks,
                inst_clocks: inst_clock_facts(ast, res, dom, m),
                children,
                raws: raw_facts(res, classes, m),
                is_root: !instantiated.contains(&def),
            });
        }
        let mut facts = UnitFacts {
            ast,
            modules,
            by_def,
            samplers: Vec::new(),
        };
        facts.samplers = unit_samplers(&facts, dom);
        facts
    }
}

/// Bir örnek deyiminin hedefi Volt modülüyse onun tanımı (extern ve
/// yerleşik primitif değil).
fn module_target(ast: &SourceFile, res: &ResolveResult, inst: &InstanceDecl) -> Option<DefId> {
    res.decl_spans
        .get(&inst.name.span)
        .and_then(|d| res.instance_module.get(d))
        .copied()
        .filter(|t| {
            res.item_of_def
                .get(t)
                .is_some_and(|&i| matches!(ast.items_arena[i].kind, ItemKind::Module(_)))
        })
}

fn clock_facts<'a>(
    ast: &'a SourceFile,
    res: &ResolveResult,
    classes: DefTypes<'_>,
    dom: &DomainResult,
    m: &'a ModuleDecl,
) -> Vec<ClockFact<'a>> {
    let reset_free = reset_free_bindings(ast, res, m);
    let flop_sites = flop_clock_sites(ast, m);
    // Volt modülü örneklerinin bağlamaları: (bağlama konumu, örnek adı).
    let child_sites: Vec<(Span, &str)> = m
        .body
        .iter()
        .filter_map(|&s| {
            let StmtKind::Instance(inst) = &ast.stmts[s].kind else {
                return None;
            };
            module_target(ast, res, inst).map(|_| inst)
        })
        .flat_map(|inst| {
            inst.bindings
                .iter()
                .map(|b| (b.span, inst.name.text.as_str()))
        })
        .collect();
    let mut out = Vec::new();
    for port in &m.ports {
        let Some(dir) = classes.clock_port_dir(res, port) else {
            continue;
        };
        let Some(&def) = res.decl_spans.get(&port.name.span) else {
            continue;
        };
        let Some(DomainId::Explicit(id)) = dom.signal_domains.get(&def).copied() else {
            continue; // hata kurtarma: alan çözülemedi (E3002 zaten var)
        };
        let info = &dom.domains[id as usize];
        let (decl, reset, reset_span) = match info.source {
            DomainSource::Decl(d) => {
                let (reset, span) =
                    declared_reset(ast, res, d).unwrap_or((Some(DEFAULT_RESET), info.span));
                (Some(d), reset, span)
            }
            DomainSource::ClockPort(_) | DomainSource::InstanceClock(_) => {
                (None, Some(DEFAULT_RESET), port.name.span)
            }
        };
        let uses: Vec<&Span> = res
            .use_spans
            .iter()
            .filter(|(s, d)| **d == def && !reset_free.iter().any(|b| contains(b, s)))
            .map(|(s, _)| s)
            .collect();
        let edgeless = matches!(info.clock.edge, ClockEdge::None);
        let in_child = |s: &Span| child_sites.iter().find(|(b, _)| contains(b, s));
        let drives = !edgeless
            && (uses
                .iter()
                .any(|s| in_child(s).is_none() && flop_sites.iter().any(|site| contains(site, s)))
                || dom.sync_capture_clocks.contains(&def)
                || dom.sync_dest_clocks.contains(&def));
        let mut children: Vec<&str> = Vec::new();
        for (_, inst) in uses.iter().filter_map(|s| in_child(s)) {
            if !edgeless && !children.contains(inst) {
                children.push(inst);
            }
        }
        out.push(ClockFact {
            port,
            def,
            domain: id,
            decl,
            reset,
            reset_span,
            used: !uses.is_empty(),
            drives,
            children,
            edgeless,
            output: dir == PortDir::Out,
        });
    }
    out
}

/// Bir saat kullanımının flop sürebildiği konumlar (domain-inference.md
/// K8c, ADR-0156): `on clk` / `on clk.reset` tetikleyicisi, `reg(clk)` ve
/// örnek bağlamaları. Reset taşımayan bağlamalar (extern örneği,
/// `AsyncDualPortRam.wr_clk`) kullanımlardan önce ayıklanır
/// (`reset_free_bindings`); Volt modülüne bağlama, çocuk saati kullanmasa
/// da sayılır (sv-mapping.md §7.1, tutucu). `sync()`'in hedef ve yakalama
/// saatleri alan çıkarımından gelir (`DomainResult::sync_dest_clocks`,
/// `sync_capture_clocks`). Açıklama (`@clk`) ve atama (`co = clk`) bu
/// listede yoktur: flop sürmezler (#512). Kontratlar da yoktur: SVA flop
/// değildir, `disable iff` reset'i asenkron okur (ADR-0156).
fn flop_clock_sites(ast: &SourceFile, m: &ModuleDecl) -> Vec<Span> {
    let mut out = Vec::new();
    for &s in &m.body {
        match &ast.stmts[s].kind {
            StmtKind::On(OnBlock {
                trigger: OnTrigger::Clock(n) | OnTrigger::Reset(n),
                ..
            }) => out.push(n.span),
            StmtKind::Reg(RegDecl {
                domain: Some(n), ..
            }) => out.push(n.span),
            StmtKind::Instance(inst) => out.extend(inst.bindings.iter().map(|b| b.span)),
            // Saati flop'a bağlamayan deyimler; `sync()` alan çıkarımından.
            StmtKind::Reg(_)
            | StmtKind::Let(_)
            | StmtKind::Wire(_)
            | StmtKind::On(_)
            | StmtKind::Comb(_)
            | StmtKind::Assign(_)
            | StmtKind::For(_)
            | StmtKind::Expr(_)
            | StmtKind::Error => {}
        }
    }
    out
}

/// Örnek çıkışı saatlerinin (`p.c0`) Volt modülü örneklerinin saat
/// portlarına bağlanmaları; alan K8'in sonucundan okunur (ADR-0137).
/// Extern örneği reset taşımaz; yerleşik primitif örnek saati almaz
/// (E0003).
fn inst_clock_facts<'a>(
    ast: &'a SourceFile,
    res: &ResolveResult,
    dom: &DomainResult,
    m: &'a ModuleDecl,
) -> Vec<InstClockFact<'a>> {
    let mut out = Vec::new();
    for &s in &m.body {
        let StmtKind::Instance(inst) = &ast.stmts[s].kind else {
            continue;
        };
        let Some(child) = module_target(ast, res, inst) else {
            continue;
        };
        for b in &inst.bindings {
            let Some((name, domain)) = instance_clock(ast, res, dom, b) else {
                continue;
            };
            out.push(InstClockFact {
                name,
                binding: b,
                inst: &inst.name.text,
                domain,
                child,
            });
        }
    }
    out
}

/// Bağlamanın değeri bir örneğin saat çıkışıysa (`p.c0`): adı ve alanı
/// (`DomainResult::instance_clocks`, K8; ADR-0137).
fn instance_clock(
    ast: &SourceFile,
    res: &ResolveResult,
    dom: &DomainResult,
    b: &PortBinding,
) -> Option<(String, u32)> {
    let ExprKind::Field { base, field } = &ast.exprs[b.value].kind else {
        return None;
    };
    let &src = res.resolutions.get(base)?;
    if res.def_kind(src) != DefKind::Instance {
        return None;
    }
    let Some(DomainId::Explicit(domain)) =
        dom.instance_clocks.get(&(src, field.text.clone())).copied()
    else {
        return None;
    };
    Some((
        format!("{}.{}", res.defs[src.0 as usize].name, field.text),
        domain,
    ))
}

/// Modülün Volt modülü örnekleri ve saat bağlamaları (ADR-0158): değer
/// ebeveynin bir saat portu ya da bir örneğin saat çıkışıdır.
fn child_facts<'a>(
    ast: &'a SourceFile,
    res: &ResolveResult,
    dom: &DomainResult,
    m: &'a ModuleDecl,
    clocks: &[ClockFact],
) -> Vec<ChildFact<'a>> {
    let mut out = Vec::new();
    for &s in &m.body {
        let StmtKind::Instance(inst) = &ast.stmts[s].kind else {
            continue;
        };
        let Some(child) = module_target(ast, res, inst) else {
            continue;
        };
        let bindings = inst
            .bindings
            .iter()
            .filter_map(|b| {
                let port = res
                    .resolutions
                    .get(&b.value)
                    .and_then(|d| clocks.iter().position(|c| c.def == *d));
                let bound = match port {
                    Some(i) => Bound::Port(i),
                    None => {
                        let (name, domain) = instance_clock(ast, res, dom, b)?;
                        Bound::InstClock(name, domain)
                    }
                };
                Some((b.port_name.text.as_str(), b.span, bound))
            })
            .collect();
        out.push(ChildFact {
            name: &inst.name.text,
            span: inst.name.span,
            inst: res.decl_spans.get(&inst.name.span).copied(),
            child,
            module: res.defs[child.0 as usize].name.clone(),
            bindings,
        });
    }
    out
}

/// "Bu modülün otomatik reset portlarını hangi saatler örnekliyor?"
/// sorusunun tek cevabı (ADR-0065 R5/R5', ADR-0150 kural 2):
///
/// - ham portla beslenmeyen, reset'li ve flop sürebilen (`drives`:
///   `on`, `reg(saat)`, reset taşıyan bağlama, `sync()`'in hedefi ya da
///   yakalama saati; kenarsız saat değil) saat portu;
///   reset'i alanının reset'i (domain-inference.md K8c, ADR-0156);
/// - otomatik reset'li ve ham portla beslenmeyen bir çocuk saat portuna
///   bağlanan örnek çıkışı saati (`p.c0`); reset'i çocuğun o saatinin
///   reset'i (sv-emit çocuğun otomatik portunu ebeveynin aynı adlı portuna
///   bağlar).
///
/// - özeti kullanılan bir Volt çocuğunun (ADR-0158) örnekleyicileri: o
///   çocuğun bu fonksiyondaki sonucu, ebeveyne çevrilmiş. Çocuğun saat
///   portu ebeveynin ona bağladığı saattir; iç saati (`p.c0`) yoluyla
///   adlanır (`w.p.c0`), kimliği bildirilmiş alansa alan, değilse örnek
///   yolu ve alan. Çocuğun flop süren saat çıkışı (`out c0 : clock`) da
///   iç saattir, ebeveynde `w.c0` (ADR-0159). Özet yalnız iç saatinde
///   örnekleyicisi olan çocuklarda kullanılır; o çocuklara bağlanan saatler
///   de yalnız özetten sayılır.
///
/// Saat kimliği alandır: aynı otomatik porta aynı alandan ikinci bir saat
/// eklenmez. R6 (yakınsama) saati ağ olarak sayar ve bunu kullanmaz.
fn reset_samplers(
    facts: &UnitFacts,
    dom: &DomainResult,
    m: usize,
    done: &[Option<ModuleSamplers>],
) -> ModuleSamplers {
    let module = &facts.modules[m];
    let feeds = feeds_of(module);
    // Özeti kullanılan çocuklar: (örnek, çocuğun olguları, çocuğun sonucu).
    let summarized: Vec<(&ChildFact, &ModuleFacts, &ModuleSamplers)> = module
        .children
        .iter()
        .filter_map(|c| {
            let ci = *facts.by_def.get(&c.child)?;
            let child = &facts.modules[ci];
            let result = done[ci].as_ref()?;
            // İç saat: bir saat portuna eşlenmeyen üye ya da çocuğun sürdüğü
            // saat çıkışı (ADR-0159): ebeveyn ikisini de bağlamaz.
            let inner = result.members.iter().any(|s| {
                s.port.is_none_or(|i| child.clocks[i].output) && has_auto_port(child, s.reset)
            });
            inner.then_some((c, child, result))
        })
        .collect();
    let in_summary = |inst: &str| summarized.iter().any(|(c, _, _)| c.name == inst);
    let ports = module
        .clocks
        .iter()
        .zip(&feeds)
        .enumerate()
        .filter_map(|(i, (c, fed))| {
            let reset = c.reset?;
            let drives = c.drives || c.children.iter().any(|inst| !in_summary(inst));
            (fed.is_none() && drives).then(|| port_sampler(c, i, reset))
        });
    let outputs = module
        .inst_clocks
        .iter()
        .filter(|ic| !in_summary(ic.inst))
        .filter_map(|ic| {
            let child = &facts.modules[*facts.by_def.get(&ic.child)?];
            let (clock, fed) = child
                .clocks
                .iter()
                .zip(feeds_of(child))
                .find(|(c, _)| c.port.name.text == ic.binding.port_name.text)?;
            let reset = clock.reset?;
            fed.is_none().then(|| Sampler {
                name: ic.name.clone(),
                span: ic.binding.span,
                key: ClockKey {
                    domain: ic.domain,
                    path: None,
                },
                reset,
                reset_label: None,
                port: None,
                reach: vec![Reach {
                    net: ic.name.clone(),
                    route: vec![(ic.inst.to_string(), child.decl.name.text.clone())],
                }],
            })
        });
    let mut out = ModuleSamplers::default();
    let mut members: Vec<Sampler> = ports.chain(outputs).collect();
    for (c, child, result) in &summarized {
        let translated: Vec<Sampler> = result
            .members
            .iter()
            .filter(|s| has_auto_port(child, s.reset))
            .filter_map(|s| translate(module, &feeds, dom, c, child, s))
            .collect();
        out.covered.push(
            translated
                .iter()
                .map(|s| (auto_port_name(s.reset), s.key.clone()))
                .collect(),
        );
        members.extend(translated);
    }
    for s in members {
        let port = auto_port_name(s.reset);
        match out
            .members
            .iter_mut()
            .find(|o| o.key == s.key && auto_port_name(o.reset) == port)
        {
            // Aynı saat bir kez sayılır; iç saatlerin çocukları birleşir:
            // help her birini söyler (#515).
            Some(o) => {
                for r in s.reach {
                    if !o.reach.contains(&r) {
                        o.reach.push(r);
                    }
                }
            }
            None => out.members.push(s),
        }
    }
    out
}

/// Bir saat portunun örnekleyici kaydı.
fn port_sampler(c: &ClockFact, i: usize, reset: ResetSpec) -> Sampler {
    Sampler {
        name: c.port.name.text.clone(),
        span: c.port.name.span,
        key: ClockKey {
            domain: c.domain,
            path: None,
        },
        reset,
        reset_label: (c.reset_span != c.port.name.span).then_some(c.reset_span),
        port: Some(i),
        reach: Vec::new(),
    }
}

/// Modülün bu reset türünün adıyla bir otomatik portu var mı: ham portla
/// beslenmeyen, reset'i aynı adlı bir saat portu (sv-mapping.md §7). Yoksa
/// ebeveyn o adı çocuğa bağlamaz; çocuğun o adlı örnekleyicileri ebeveyne
/// taşınmaz.
fn has_auto_port(m: &ModuleFacts, reset: ResetSpec) -> bool {
    let name = auto_port_name(reset);
    m.clocks
        .iter()
        .zip(feeds_of(m))
        .any(|(c, fed)| fed.is_none() && c.reset.is_some_and(|r| auto_port_name(r) == name))
}

/// Çocuğun bir örnekleyicisini ebeveyne çevirir (ADR-0158). Çocuğun saat
/// portu (ya da kimliği bir saat portunun örtük alanı olan iç saat)
/// ebeveynin ona bağladığı saattir: ham portla beslenen ebeveyn saati
/// örnekleyici değildir (zincir, ADR-0152), bağlanmamış port düşer.
/// Çocuğun saat çıkış portu ebeveynde örneğin saat çıkışıdır
/// ([`output_sampler`], ADR-0159). Öteki iç saatler örnek adıyla
/// öneklenir; bildirilmemiş alan yolla ayrılır.
fn translate(
    parent: &ModuleFacts,
    feeds: &[Option<usize>],
    dom: &DomainResult,
    c: &ChildFact,
    child: &ModuleFacts,
    s: &Sampler,
) -> Option<Sampler> {
    let source = dom.domains.get(s.key.domain as usize).map(|d| d.source);
    let port = s.port.or_else(|| match (source, &s.key.path) {
        (Some(DomainSource::ClockPort(def)), None) => {
            child.clocks.iter().position(|cl| cl.def == def)
        }
        _ => None,
    });
    if let Some(i) = port {
        let name = child.clocks[i].port.name.text.as_str();
        if child.clocks[i].output {
            return output_sampler(dom, c, name, s.reset);
        }
        let (_, span, bound) = c.bindings.iter().find(|(p, _, _)| *p == name)?;
        return match bound {
            Bound::Port(k) => {
                let clock = &parent.clocks[*k];
                if feeds[*k].is_some() {
                    return None;
                }
                let mut out = port_sampler(clock, *k, s.reset);
                out.reset_label = out.reset_label.filter(|_| clock.reset == Some(s.reset));
                Some(out)
            }
            Bound::InstClock(name, domain) => Some(Sampler {
                name: name.clone(),
                span: *span,
                key: ClockKey {
                    domain: *domain,
                    path: None,
                },
                reset: s.reset,
                reset_label: None,
                port: None,
                reach: vec![Reach {
                    net: name.clone(),
                    route: vec![(c.name.to_string(), c.module.clone())],
                }],
            }),
        };
    }
    let path = match (source, &s.key.path) {
        (Some(DomainSource::Decl(_)), None) => None,
        (_, None) => Some(c.name.to_string()),
        (_, Some(p)) => Some(format!("{}.{p}", c.name)),
    };
    let reach = s
        .reach
        .iter()
        .map(|r| {
            let mut route = vec![(c.name.to_string(), c.module.clone())];
            route.extend(r.route.iter().cloned());
            Reach {
                net: r.net.clone(),
                route,
            }
        })
        .collect();
    Some(Sampler {
        name: format!("{}.{}", c.name, s.name),
        span: c.span,
        key: ClockKey {
            domain: s.key.domain,
            path,
        },
        reset: s.reset,
        reset_label: None,
        port: None,
        reach,
    })
}

/// Çocuğun sürdüğü saat çıkışının (`out c0 : clock`) ebeveyndeki
/// örnekleyicisi (ADR-0159): ad `w.c0`, kimlik ebeveynin `w.c0` okumasıyla
/// aynı kuraldan (`DomainResult::instance_clocks`, ADR-0150 Karar 2), extern
/// saat çıkışı gibi. `co @ci` çıkışı ebeveynin `ci`'ye bağladığı saatin
/// alanını alır: o saatle aynı kimliktir, ikinci kez sayılmaz.
fn output_sampler(
    dom: &DomainResult,
    c: &ChildFact,
    port: &str,
    reset: ResetSpec,
) -> Option<Sampler> {
    let Some(DomainId::Explicit(domain)) = dom
        .instance_clocks
        .get(&(c.inst?, port.to_string()))
        .copied()
    else {
        return None;
    };
    Some(Sampler {
        name: format!("{}.{port}", c.name),
        span: c.span,
        key: ClockKey { domain, path: None },
        reset,
        reset_label: None,
        port: None,
        reach: vec![Reach {
            net: format!("{}.{port}", c.name),
            route: vec![(c.name.to_string(), c.module.clone())],
        }],
    })
}

/// Bütün modüllerin [`reset_samplers`] sonucu, her modül bir kez ve
/// çocuklarından sonra (ADR-0158). Örnekleme döngüsünde (sürücü E1006
/// verir) döngüyü kapatan çocuğun özeti yoktur.
fn unit_samplers(facts: &UnitFacts, dom: &DomainResult) -> Vec<ModuleSamplers> {
    let n = facts.modules.len();
    let mut done: Vec<Option<ModuleSamplers>> = (0..n).map(|_| None).collect();
    let mut entered = vec![false; n];
    for root in 0..n {
        // Özyinelemesiz derinlik öncelikli sıra: (modül, çocukları açıldı mı).
        let mut stack = vec![(root, false)];
        while let Some((m, opened)) = stack.pop() {
            if opened {
                done[m] = Some(reset_samplers(facts, dom, m, &done));
                continue;
            }
            if entered[m] {
                continue;
            }
            entered[m] = true;
            stack.push((m, true));
            for c in &facts.modules[m].children {
                if let Some(&ci) = facts.by_def.get(&c.child) {
                    if !entered[ci] {
                        stack.push((ci, false));
                    }
                }
            }
        }
    }
    done.into_iter().map(Option::unwrap_or_default).collect()
}

/// `domain D { reset = ... }` alanı: `(etkin reset, alan span'i)`;
/// alan yazılmamışsa `None` (varsayılan reset geçerli).
pub(super) fn declared_reset(
    ast: &SourceFile,
    res: &ResolveResult,
    decl: DefId,
) -> Option<(Option<ResetSpec>, Span)> {
    let &item = res.item_of_def.get(&decl)?;
    let ItemKind::Domain(d) = &ast.items_arena[item].kind else {
        return None;
    };
    // Ortak okuyucudan (#420, ADR-0140); `reset = none` reset'siz.
    let (spec, span) = d.reset()?;
    Some(((spec.sync != ResetSync::None).then_some(spec), span))
}

fn raw_facts<'a>(
    res: &ResolveResult,
    classes: DefTypes<'_>,
    m: &'a ModuleDecl,
) -> Vec<RawFact<'a>> {
    m.ports
        .iter()
        .filter(|p| classes.is_raw_reset(res, p))
        .filter_map(|port| {
            let def = *res.decl_spans.get(&port.name.span)?;
            let SignalClass::Reset(spec) = classes.class(def) else {
                return None;
            };
            let ann = port
                .domain
                .as_ref()
                .and_then(|a| res.use_spans.get(&a.span).copied());
            Some(RawFact {
                port,
                def,
                ann,
                spec,
            })
        })
        .collect()
}

/// Modülün reset'ini hiçbir flop'a taşımayan örnek bağlamalarının
/// konumları (`wr_clk: sys_clk` bütünü; ADR-0065 R5'): reset'siz yerleşik
/// saat portu (`BuiltinPrim::clock_resets_flops`) ve extern örneğinin her
/// bağlaması (extern'in reset portu yok, ADR-0065 durum tespiti). Bu
/// bağlamalardaki saat kullanımı saati reset örnekleyen yapmaz.
pub(super) fn reset_free_bindings(
    ast: &SourceFile,
    res: &ResolveResult,
    m: &ModuleDecl,
) -> Vec<Span> {
    let mut out = Vec::new();
    for &s in &m.body {
        let StmtKind::Instance(inst) = &ast.stmts[s].kind else {
            continue;
        };
        let prim = match inst.module_path.segments.as_slice() {
            [seg] => BuiltinPrim::from_name(&seg.text),
            _ => None,
        };
        match prim {
            Some(prim) => out.extend(
                inst.bindings
                    .iter()
                    .filter(|b| !prim.clock_resets_flops(&b.port_name.text))
                    .map(|b| b.span),
            ),
            None if is_extern_instance(ast, res, inst) => {
                out.extend(inst.bindings.iter().map(|b| b.span));
            }
            None => {}
        }
    }
    out
}

/// Örneğin hedefi bir `extern module` mü (ADR-0047).
pub(super) fn is_extern_instance(
    ast: &SourceFile,
    res: &ResolveResult,
    inst: &InstanceDecl,
) -> bool {
    res.decl_spans
        .get(&inst.name.span)
        .and_then(|d| res.instance_module.get(d))
        .and_then(|t| res.item_of_def.get(t))
        .is_some_and(|&i| matches!(ast.items_arena[i].kind, ItemKind::Extern(_)))
}

/// `inner` konumu `outer`'ın içinde mi (aynı dosya ve açılım bağlamı).
pub(super) fn contains(outer: &Span, inner: &Span) -> bool {
    outer.file == inner.file
        && outer.ctx == inner.ctx
        && outer.start <= inner.start
        && inner.end <= outer.end
}

/// Otomatik reset portunun adı (sv-mapping.md §7): polariteye göre.
pub(super) fn auto_port_name(spec: ResetSpec) -> &'static str {
    match spec.polarity {
        ResetPolarity::ActiveHigh => "rst",
        ResetPolarity::ActiveLow => "rst_n",
    }
}

/// Kaynak yazımı: `reset(async, active_low)` — help satırları için.
pub(super) fn spec_text(spec: ResetSpec) -> String {
    let (sync, polarity) = spec_words(spec);
    format!("reset({sync}, {polarity})")
}

/// Reset türünün iki sözcüğü: portta `reset(async, active_low)`, alan
/// bildiriminde `reset = async active_low`.
pub(super) fn spec_words(spec: ResetSpec) -> (&'static str, &'static str) {
    let sync = match spec.sync {
        ResetSync::Async => "async",
        ResetSync::Sync | ResetSync::None => "sync",
    };
    let polarity = match spec.polarity {
        ResetPolarity::ActiveHigh => "active_high",
        ResetPolarity::ActiveLow => "active_low",
    };
    (sync, polarity)
}

/// Saat başına besleyen ham port indeksi; `None` = otomatik port
/// (ADR-0065 §1 bağlama tablosu). Tek anotasyonsuz ham port reset'li
/// bütün alanları besler; aksi hâlde yalnız `@D` anotasyonu eşleşen
/// alanı. sv-emit aynı kuralı AST üzerinde yineler (`reset_sync.rs`).
pub(super) fn feeds_of(m: &ModuleFacts) -> Vec<Option<usize>> {
    m.clocks
        .iter()
        .map(|c| {
            c.reset?;
            match m.raws.as_slice() {
                [only] if only.ann.is_none() => Some(0),
                raws => raws.iter().position(|r| r.ann.is_some() && r.ann == c.decl),
            }
        })
        .collect()
}
