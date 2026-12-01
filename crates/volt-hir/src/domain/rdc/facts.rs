//! Modül olguları (ADR-0065 §1): saat portları ve etkin reset'leri,
//! ham reset portları, birim kökü. Denetimler bu tabloyu okur; AST'ye ve
//! çözümleme sonucuna yalnız burada bakılır.

use std::collections::{HashMap, HashSet};

use volt_ast::{
    builtin::BuiltinPrim, ClockEdge, ExprKind, InstanceDecl, ItemKind, ModuleDecl, OnBlock,
    OnTrigger, Port, PortBinding, RegDecl, ResetPolarity, ResetSpec, ResetSync, SourceFile,
    StmtKind,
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
}

pub(super) struct ModuleFacts<'a> {
    pub(super) decl: &'a ModuleDecl,
    pub(super) clocks: Vec<ClockFact<'a>>,
    /// Örnek çıkışı saatlerinin Volt modülü örneklerine bağlanması.
    pub(super) inst_clocks: Vec<InstClockFact<'a>>,
    pub(super) raws: Vec<RawFact<'a>>,
    /// Birimde hiçbir modül bu modülü örneklemiyor (W3009 kapsamı).
    pub(super) is_root: bool,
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
    /// ve kenarsız alanın saati flop sürmez.
    pub(super) drives: bool,
    /// Alanı kenarsız (`clock = none`, ADR-0098): flop süremez.
    pub(super) edgeless: bool,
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
pub(super) struct Sampler<'a> {
    /// Tanıda görünen ad: saat portu (`osc`) ya da örnek çıkışı (`p.c0`).
    pub(super) name: &'a str,
    pub(super) span: Span,
    pub(super) domain: u32,
    pub(super) reset: ResetSpec,
    /// `reset = ...` alanının etiketi; örtük alanda ve örnek çıkışında yok.
    pub(super) reset_label: Option<Span>,
    /// Örnek çıkışı saatinde, ona bağlı çocuk örneğin adı (`b0`).
    pub(super) child: Option<&'a str>,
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
            modules.push(ModuleFacts {
                decl: m,
                clocks: clock_facts(ast, res, classes, dom, m),
                inst_clocks: inst_clock_facts(ast, res, dom, m),
                raws: raw_facts(res, classes, m),
                is_root: !instantiated.contains(&def),
            });
        }
        UnitFacts {
            ast,
            modules,
            by_def,
        }
    }
}

fn clock_facts<'a>(
    ast: &SourceFile,
    res: &ResolveResult,
    classes: DefTypes<'_>,
    dom: &DomainResult,
    m: &'a ModuleDecl,
) -> Vec<ClockFact<'a>> {
    let reset_free = reset_free_bindings(ast, res, m);
    let flop_sites = flop_clock_sites(ast, m);
    let mut out = Vec::new();
    for port in &m.ports {
        if !classes.is_clock_port(res, port) {
            continue;
        }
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
        let drives = !edgeless
            && (uses
                .iter()
                .any(|s| flop_sites.iter().any(|site| contains(site, s)))
                || dom.sync_capture_clocks.contains(&def)
                || dom.sync_dest_clocks.contains(&def));
        out.push(ClockFact {
            port,
            def,
            domain: id,
            decl,
            reset,
            reset_span,
            used: !uses.is_empty(),
            drives,
            edgeless,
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
        let Some(child) = res
            .decl_spans
            .get(&inst.name.span)
            .and_then(|d| res.instance_module.get(d))
            .copied()
            .filter(|t| {
                res.item_of_def
                    .get(t)
                    .is_some_and(|&i| matches!(ast.items_arena[i].kind, ItemKind::Module(_)))
            })
        else {
            continue;
        };
        for b in &inst.bindings {
            let ExprKind::Field { base, field } = &ast.exprs[b.value].kind else {
                continue;
            };
            let Some(&src) = res.resolutions.get(base) else {
                continue;
            };
            if res.def_kind(src) != DefKind::Instance {
                continue;
            }
            let Some(DomainId::Explicit(domain)) =
                dom.instance_clocks.get(&(src, field.text.clone())).copied()
            else {
                continue;
            };
            out.push(InstClockFact {
                name: format!("{}.{}", res.defs[src.0 as usize].name, field.text),
                binding: b,
                inst: &inst.name.text,
                domain,
                child,
            });
        }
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
/// Saat kimliği alandır: aynı otomatik porta aynı alandan ikinci bir saat
/// eklenmez. R6 (yakınsama) saati ağ olarak sayar ve bunu kullanmaz.
pub(super) fn reset_samplers<'a>(
    facts: &'a UnitFacts<'a>,
    m: usize,
    feeds: &[Option<usize>],
) -> Vec<Sampler<'a>> {
    let module = &facts.modules[m];
    let ports = module.clocks.iter().zip(feeds).filter_map(|(c, fed)| {
        let reset = c.reset?;
        (fed.is_none() && c.drives).then(|| Sampler {
            name: &c.port.name.text,
            span: c.port.name.span,
            domain: c.domain,
            reset,
            reset_label: (c.reset_span != c.port.name.span).then_some(c.reset_span),
            child: None,
        })
    });
    let outputs = module.inst_clocks.iter().filter_map(|ic| {
        let child = &facts.modules[*facts.by_def.get(&ic.child)?];
        let (clock, fed) = child
            .clocks
            .iter()
            .zip(feeds_of(child))
            .find(|(c, _)| c.port.name.text == ic.binding.port_name.text)?;
        let reset = clock.reset?;
        fed.is_none().then(|| Sampler {
            name: &ic.name,
            span: ic.binding.span,
            domain: ic.domain,
            reset,
            reset_label: None,
            child: Some(ic.inst),
        })
    });
    let mut out: Vec<Sampler<'a>> = Vec::new();
    for s in ports.chain(outputs) {
        let port = auto_port_name(s.reset);
        if !out
            .iter()
            .any(|o| o.domain == s.domain && auto_port_name(o.reset) == port)
        {
            out.push(s);
        }
    }
    out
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
    let sync = match spec.sync {
        ResetSync::Async => "async",
        ResetSync::Sync | ResetSync::None => "sync",
    };
    let polarity = match spec.polarity {
        ResetPolarity::ActiveHigh => "active_high",
        ResetPolarity::ActiveLow => "active_low",
    };
    format!("reset({sync}, {polarity})")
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
