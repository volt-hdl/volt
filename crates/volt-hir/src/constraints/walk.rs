//! Modül yürüyüşü (ADR-0054): saat portları ve alan frekansları,
//! asenkron gruplar, üretilen CDC köprüleri (sv-emit'in adlandırmasıyla
//! bire bir) ve kullanıcı nitelikleri. Alt modül örnekleri `örnek/`
//! önekiyle düzleştirilir; alt modülün saat portları üst modülün saat
//! adlarına bağlama üzerinden eşlenir (`bound_clock`: saat portu ya da
//! bir örneğin saat çıkışı, ADR-0157).

use std::collections::{HashMap, HashSet};

use volt_ast::builtin::BuiltinPrim;
use volt_ast::struct_signals::{ModuleSignals, StructTypes};
use volt_ast::sync_names::SyncNames;
use volt_ast::{
    Attribute, ClockEdge, DomainValue, ExprKind, Idx, InstanceDecl, ItemKind, ModuleDecl, Port,
    PortDir, ResetSync, SourceFile, Stmt, StmtKind,
};
use volt_diagnostics::{lstr, Diagnostic, LabeledSpan, NoteKind};
use volt_span::{FileId, Span};

use crate::domain::{DomainId, DomainResult, DomainSource};
use crate::port_class::DefTypes;
use crate::resolve::{DefId, DefKind, ResolveResult};
use crate::typeck::TypeckResult;

use super::cells::generated_flop;
use super::cells::{
    signal_cells, CellTable, Generated, Owner, OwnerKind, SignalCell, UseKind, RESET_PREFIX,
    SYNC_PREFIX,
};
use super::parse::{
    parse_false_path, parse_multicycle, parse_timing, unsupported, PathKind, TimingForm,
};
use super::{
    Bridge, ClockConstraint, ConstraintResult, Crossing, CrossingClass, FreqSource, InstanceClock,
    ModuleConstraints, PathRule, ResetChain, Target, RESET_SYNC_STAGES,
};

/// Yerleşik CDC bileşeninin bir geçişi: kaynak ve hedef register,
/// sınıf (ADR-0065 §4.2) ve yön (`true`: hedef saatten kaynak saate —
/// AsyncFifo okuma işaretçisi, HandshakeSync ack).
type PrimCrossing = (&'static str, &'static str, CrossingClass, bool);

/// Yerleşik CDC bileşeninin geçiş tablosu: (tür adı, geçişler,
/// senkronizatör register'ları, kaynak saat portu, hedef saat portu).
type PrimSpec = (
    &'static str,
    &'static [PrimCrossing],
    &'static [&'static str],
    &'static str,
    &'static str,
);

/// Hiyerarşi derinliği sınırı — özyineleme koruması (örnek döngüsü
/// E-kodu başka geçitte; burada yalnız sonlanma garantisi).
const MAX_DEPTH: usize = 32;

const ATTR_TIMING: &str = "timing";
const ATTR_FALSE_PATH: &str = "false_path";
const ATTR_MULTICYCLE: &str = "multicycle";

/// Domain bildiriminden okunan frekans (`None`: anahtar yok) ve reset
/// varlığı (`reset = none` → `false`).
struct DomainDecl {
    freq_hz: Option<u64>,
    has_reset: bool,
    span: Span,
}

/// Bir modülün ad tabloları — gövdeden toplanır; portun saat olup
/// olmadığı tip denetiminden (`DefTypes`, takma ad dahil, #234), saat
/// portlarının alanı alan çıkarımından (ADR-0153). "Saat portu" burada
/// giriş saatidir: saat çıkışı veri portu gibi durur (ADR-0159).
struct Scope<'a> {
    module: &'a ModuleDecl,
    /// port adı → (yön, saat mi)
    ports: HashMap<&'a str, (PortDir, bool)>,
    regs: HashSet<&'a str>,
    nets: HashSet<&'a str>,
    /// Örnek adları (kullanıcı modülü ve yerleşik primitif).
    insts: HashSet<&'a str>,
    /// Saat portları kaynak sırasıyla ve çıkarılan alanları.
    clock_domains: Vec<(&'a str, Option<DomainId>)>,
    /// Saat çıkış portları ve çıkarılan alanları (ADR-0159).
    out_clocks: Vec<(&'a str, Option<DomainId>)>,
    /// Struct tipli sinyaller (`StructTypes::module_signals`): hücre adı
    /// tablosunun girdisi (ADR-0154).
    signals: ModuleSignals,
    /// `sync()` köprülerinin adları (sv-emit ile ortak).
    sync_names: SyncNames,
}

impl<'a> Scope<'a> {
    fn new(c: &Collector<'a>, module: &'a ModuleDecl) -> Self {
        let signals = c.types.module_signals(c.ast, module, HashSet::new());
        let sync_names = SyncNames::of_module(c.ast, module, |name| {
            let cells = signal_cells(&c.types, &signals, name);
            cells.into_iter().map(|cell| cell.name).collect()
        });
        let mut scope = Scope {
            module,
            ports: HashMap::new(),
            regs: HashSet::new(),
            nets: HashSet::new(),
            insts: HashSet::new(),
            clock_domains: Vec::new(),
            out_clocks: Vec::new(),
            signals,
            sync_names,
        };
        for p in &module.ports {
            // ADR-0159: modülün sürdüğü saat çıkışı (`co = ci`, `c0 = p.c0`)
            // kendi dosyasında saat kaynağı değildir: `create_clock` almaz,
            // modülün içinde alanının saatidir (`clock_named`). Ebeveyn onu
            // örneğin saat çıkışı olarak okur (`bound_clock`, ADR-0157).
            let dir = c.classes.clock_port_dir(c.res, p);
            let is_clock = dir.is_some_and(|d| d != PortDir::Out);
            scope
                .ports
                .insert(p.name.text.as_str(), (p.direction, is_clock));
            let entry = (p.name.text.as_str(), c.port_domain(p));
            match dir {
                Some(PortDir::Out) => scope.out_clocks.push(entry),
                Some(_) => scope.clock_domains.push(entry),
                None => {}
            }
        }
        for &stmt in &module.body {
            match &c.ast.stmts[stmt].kind {
                StmtKind::Reg(r) => {
                    scope.regs.insert(r.name.text.as_str());
                }
                StmtKind::Wire(w) => {
                    scope.nets.insert(w.name.text.as_str());
                }
                StmtKind::Let(l) => {
                    scope.nets.insert(l.name.text.as_str());
                }
                StmtKind::Instance(i) => {
                    scope.insts.insert(i.name.text.as_str());
                }
                // Ad bildirmeyen ya da zamanlama ucu olmayan deyimler.
                StmtKind::On(_)
                | StmtKind::Comb(_)
                | StmtKind::Assign(_)
                | StmtKind::For(_)
                | StmtKind::Expr(_)
                | StmtKind::Error => {}
            }
        }
        scope
    }

    /// Saat portları kaynak sırasıyla.
    fn clock_ports(&self) -> impl Iterator<Item = &'a volt_ast::Port> + '_ {
        self.module
            .ports
            .iter()
            .filter(move |p| self.ports.get(p.name.text.as_str()).is_some_and(|e| e.1))
    }

    fn is_clock_port(&self, name: &str) -> bool {
        self.ports.get(name).is_some_and(|e| e.1)
    }

    /// Bir saat adının modüldeki saati: giriş saat portu kendisidir; saat
    /// çıkışı (ADR-0159) alanının saatidir (`co = ci` → `ci`), ebeveynin
    /// `w.co` okumasıyla aynı kural (`clock_of`, `bound_clock`). Alanı bir
    /// giriş saatinin değilse ya da ad saat değilse `None`.
    fn clock_named(&self, name: &str) -> Option<&'a str> {
        if let Some((&port, _)) = self.ports.get_key_value(name).filter(|(_, e)| e.1) {
            return Some(port);
        }
        let &(_, dom) = self.out_clocks.iter().find(|(n, _)| *n == name)?;
        self.clock_of(dom)
    }

    /// Ad modülde bir port, register, tel, `let` ya da örnek mi.
    fn declares(&self, name: &str) -> bool {
        self.ports.contains_key(name)
            || self.regs.contains(name)
            || self.nets.contains(name)
            || self.insts.contains(name)
    }

    /// Bir alanın saati: modülün o alandaki ilk saat portu (kaynak
    /// sırası). Alan bir saat portunun değilse (sabit, saatsiz değer,
    /// örnek saat çıkışının alanı) `None`.
    fn clock_of(&self, dom: Option<DomainId>) -> Option<&'a str> {
        let id @ DomainId::Explicit(_) = dom? else {
            return None;
        };
        self.clock_domains
            .iter()
            .find(|(_, d)| *d == Some(id))
            .map(|(name, _)| *name)
    }
}

struct Collector<'a> {
    ast: &'a SourceFile,
    res: &'a ResolveResult,
    /// Alan çıkarımının sonucu: saat portlarının ve `sync()` kaynaklarının
    /// alanı (ADR-0153).
    dom: &'a DomainResult,
    /// Portların saat/reset sınıfı (tip denetiminden).
    classes: DefTypes<'a>,
    /// Sinyallerin struct tipi: sv-emit'in yaprak sinyalleriyle aynı
    /// kaynak (#373).
    types: StructTypes,
    domains: HashMap<&'a str, DomainDecl>,
    diags: Vec<Diagnostic>,
    /// Aynı konum için tek E0017 (alt modül birden çok üstten yürünür).
    reported: HashSet<(FileId, u32, u32)>,
    /// Yürünen modülün hücre adı tablosu (ADR-0154): yalnız modülün kendi
    /// yürüyüşünde (önek boş) doldurulur.
    table: CellTable,
    /// Yürünen modülün (alt örnekleri dahil) bir çocuk saat portuna bağlanan
    /// örnek saat çıkışları, bulunma sırasıyla (`bound_clock`, ADR-0157).
    inst_clocks: Vec<ClockConstraint>,
}

pub(super) fn collect(
    ast: &SourceFile,
    res: &ResolveResult,
    tyck: &TypeckResult,
    dom: &DomainResult,
) -> ConstraintResult {
    let mut c = Collector {
        ast,
        res,
        dom,
        classes: DefTypes::of(tyck),
        types: StructTypes::new(ast),
        domains: HashMap::new(),
        diags: Vec::new(),
        reported: HashSet::new(),
        table: CellTable::default(),
        inst_clocks: Vec::new(),
    };
    c.collect_domains();
    let mut modules = Vec::new();
    let mut seen_names: HashSet<&str> = HashSet::new();
    for &item_idx in &ast.items {
        let item = &ast.items_arena[item_idx];
        let ItemKind::Module(m) = &item.kind else {
            continue;
        };
        if !seen_names.insert(m.name.text.as_str()) {
            continue;
        }
        if let Some(mc) = c.collect_module(m, &item.attrs) {
            modules.push(mc);
        }
    }
    ConstraintResult {
        modules,
        diagnostics: c.diags,
    }
}

impl<'a> Collector<'a> {
    /// Tanımın çıkarılan alanı (kısıt değişkenleri izlenerek).
    fn def_domain(&self, def: Option<DefId>) -> Option<DomainId> {
        self.dom.resolved_signal(def?)
    }

    /// Portun çıkarılan alanı (bildirim adının tanımından).
    fn port_domain(&self, p: &Port) -> Option<DomainId> {
        self.def_domain(self.res.decl_spans.get(&p.name.span).copied())
    }

    /// Saat portunun alanının adı ve bildirimi, alan çıkarımından (K1, K2,
    /// ADR-0150): `@c0` başka bir saat portuysa onun alanı (ek bulgu E1);
    /// açıklamasız saat kendi örtük alanında, alanın adı portun adı.
    /// Alanı çıkarılamayan saat (E3002) de kendi adıyla, bildirimsiz.
    fn clock_domain(&self, p: &Port) -> (String, Option<&DomainDecl>) {
        let Some(DomainId::Explicit(id)) = self.port_domain(p) else {
            return (p.name.text.clone(), None);
        };
        self.domain_decl(id)
    }

    /// Çıkarılan alanın adı ve (açık bildirimse) bildirimi: frekans ve
    /// reset buradan okunur.
    fn domain_decl(&self, id: u32) -> (String, Option<&DomainDecl>) {
        let info = &self.dom.domains[id as usize];
        let decl = match info.source {
            DomainSource::Decl(_) => self.domains.get(info.name.as_str()),
            DomainSource::ClockPort(_) | DomainSource::InstanceClock(_) => None,
        };
        (info.name.clone(), decl)
    }

    fn push(&mut self, d: Diagnostic) {
        let key = d
            .primary_span()
            .map(|s| (s.span.file, s.span.start, s.span.end))
            .unwrap_or((FileId(u32::MAX), 0, 0));
        if self.reported.insert(key) {
            self.diags.push(d);
        }
    }

    fn collect_domains(&mut self) {
        for &item_idx in &self.ast.items {
            let ItemKind::Domain(d) = &self.ast.items_arena[item_idx].kind else {
                continue;
            };
            // Alanlar ortak okuyucudan (#420, ADR-0140): SV ve RDC ile aynı
            // alan. Yazılmamış reset spec varsayılanıdır (sync active_high).
            let mut freq_hz = None;
            let has_reset = d
                .reset()
                .is_none_or(|(spec, _)| spec.sync != ResetSync::None);
            if let Some(field) = d.frequency() {
                match &field.value {
                    DomainValue::Literal(e) => match super::parse::parse_frequency(self.ast, *e) {
                        Ok(hz) => freq_hz = Some(hz),
                        Err(diag) => self.push(*diag),
                    },
                    DomainValue::Error => {}
                    DomainValue::ClockEdge(_)
                    | DomainValue::Reset(_)
                    | DomainValue::Trust(_)
                    | DomainValue::Bool(_) => self.push(unsupported(
                        field.span,
                        lstr!(en: "'frequency' expects a frequency literal"; tr: "'frequency' bir frekans literal'i bekler"),
                        lstr!(en: "write frequency = 100.mhz (or 25_175.khz, 25175000)"; tr: "frequency = 100.mhz (ya da 25_175.khz, 25175000) yazın"),
                    )),
                }
            }
            self.domains.insert(
                d.name.text.as_str(),
                DomainDecl {
                    freq_hz,
                    has_reset,
                    span: d.name.span,
                },
            );
        }
    }

    /// Modülün (üst modül kabul edilerek) kısıtları; saat portu yoksa
    /// `None` (nitelik denetimi yine koşar).
    fn collect_module(
        &mut self,
        m: &'a ModuleDecl,
        attrs: &'a [Attribute],
    ) -> Option<ModuleConstraints> {
        let scope = Scope::new(self, m);
        let mut clocks: Vec<ClockConstraint> = scope
            .clock_ports()
            .map(|p| {
                let (domain, decl) = self.clock_domain(p);
                ClockConstraint {
                    port: p.name.text.clone(),
                    domain,
                    edge: ClockEdge::Posedge,
                    freq_hz: decl.and_then(|d| d.freq_hz),
                    freq_source: decl.and_then(|d| d.freq_hz.map(|_| FreqSource::Domain)),
                    span: p.name.span,
                    domain_span: decl.map(|d| d.span),
                    instance: None,
                }
            })
            .collect();
        self.apply_edges(&mut clocks);
        self.inst_clocks.clear();

        let mut paths = Vec::new();
        let mut bridges = Vec::new();
        let mut reset_chains = Vec::new();
        let ctx = Ctx {
            prefix: String::new(),
            clock_map: None,
            depth: 0,
        };
        self.table = CellTable::default();
        self.table_flops(m, &scope);
        self.module_attrs(m, attrs, &scope, &ctx, &mut clocks, &mut paths);
        self.body(
            m,
            &scope,
            &ctx,
            &clocks,
            &mut bridges,
            &mut paths,
            &mut reset_chains,
            &mut Vec::new(),
        );
        // ADR-0157: bağlanan örnek saat çıkışları `create_clock` almayan
        // saatler olarak listeye katılır; köprülerin periyot araması ve
        // W0022 onları buradan okur.
        let mut inst_clocks = std::mem::take(&mut self.inst_clocks);
        self.apply_edges(&mut inst_clocks);
        clocks.extend(inst_clocks);
        // ADR-0154: başka bir flop'u da seçen desen. Her çakışma ayrı bir
        // tanıdır (bir niteliğin iki ucu aynı konumu paylaşır).
        let table = std::mem::take(&mut self.table);
        self.diags
            .extend(table.diagnostics(&|name: &str| scope.declares(name)));

        if clocks.is_empty() {
            return None;
        }
        let mut groups: Vec<Vec<String>> = Vec::new();
        let mut group_of: HashMap<&str, usize> = HashMap::new();
        for c in &clocks {
            let idx = *group_of.entry(c.domain.as_str()).or_insert_with(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
            groups[idx].push(c.port.clone());
        }
        let raw_resets = m
            .ports
            .iter()
            .filter(|p| self.classes.is_raw_reset(self.res, p))
            .map(|p| p.name.text.clone())
            .collect();
        Some(ModuleConstraints {
            module: m.name.text.clone(),
            clocks,
            groups,
            bridges,
            paths,
            raw_resets,
            reset_chains,
        })
    }

    /// Modülün register'ları (struct alanlarıyla), flop üreten yerleşik
    /// primitif örnekleri (ADR-0154) ve kullanıcı modülü ile `extern`
    /// örnekleri (ADR-0189) hücre adı tablosuna. Üretilen senkronizör ve
    /// reset zinciri register'ları gövde yürüyüşünde eklenir.
    fn table_flops(&mut self, m: &'a ModuleDecl, scope: &Scope<'a>) {
        for &stmt in &m.body {
            match &self.ast.stmts[stmt].kind {
                StmtKind::Reg(r) => {
                    let cells = self.signal_cells(scope, &r.name.text);
                    self.table.reg(&r.name.text, r.name.span, &cells);
                }
                StmtKind::Instance(inst) => {
                    let target = inst.module_path.segments.last().map(|s| s.text.as_str());
                    match (target, target.and_then(BuiltinPrim::from_name)) {
                        (_, Some(prim)) => self.table.prim(prim, &inst.name.text, inst.name.span),
                        (Some(module), None) => {
                            self.table.inst(&inst.name.text, inst.name.span, module);
                        }
                        (None, None) => {}
                    }
                }
                StmtKind::Wire(_)
                | StmtKind::Let(_)
                | StmtKind::On(_)
                | StmtKind::Comb(_)
                | StmtKind::Assign(_)
                | StmtKind::For(_)
                | StmtKind::Expr(_)
                | StmtKind::Error => {}
            }
        }
    }

    /// Bir modül sinyalinin SV sinyalleri (`cells::signal_cells`, ADR-0154).
    fn signal_cells(&self, scope: &Scope<'a>, name: &str) -> Vec<SignalCell> {
        signal_cells(&self.types, &scope.signals, name)
    }

    /// Alan bildirimindeki `clock = negedge` kenarı.
    fn apply_edges(&self, clocks: &mut [ClockConstraint]) {
        for &item_idx in &self.ast.items {
            let ItemKind::Domain(d) = &self.ast.items_arena[item_idx].kind else {
                continue;
            };
            if let Some(edge) = d.clock_edge() {
                for c in clocks.iter_mut().filter(|c| c.domain == d.name.text) {
                    c.edge = edge;
                }
            }
        }
    }

    // ═══ Nitelikler ══════════════════════════════════════════════

    /// Modül, port ve deyim üstündeki kısıt nitelikleri. Alt modülde
    /// (`ctx.prefix` dolu) yalnız yol kuralları toplanır ve saat
    /// gereksinimleri üst saate karşı denetlenir; biçim hataları alt
    /// modülün kendi geçişinde raporlanır.
    fn module_attrs(
        &mut self,
        m: &'a ModuleDecl,
        attrs: &'a [Attribute],
        scope: &Scope<'a>,
        ctx: &Ctx,
        clocks: &mut [ClockConstraint],
        paths: &mut Vec<PathRule>,
    ) {
        let top = ctx.prefix.is_empty();
        for attr in attrs {
            match attr.name.text.as_str() {
                ATTR_TIMING => {
                    let (forms, diags) = parse_timing(self.ast, attr);
                    if top {
                        diags.into_iter().for_each(|d| self.push(d));
                    }
                    for (form, span) in forms {
                        self.timing_form(form, span, scope, ctx, clocks, paths);
                    }
                }
                ATTR_FALSE_PATH => match parse_false_path(self.ast, attr, false) {
                    Ok(f) => self.path_rule(
                        PathKind::FalsePath,
                        f.from.as_deref(),
                        f.to.as_deref(),
                        attr.span,
                        scope,
                        ctx,
                        paths,
                        "@false_path",
                    ),
                    Err(d) if top => self.push(*d),
                    Err(_) => {}
                },
                ATTR_MULTICYCLE => match parse_multicycle(self.ast, attr, false) {
                    Ok(f) => self.path_rule(
                        PathKind::Multicycle(f.cycles),
                        f.from.as_deref(),
                        f.to.as_deref(),
                        attr.span,
                        scope,
                        ctx,
                        paths,
                        "@multicycle",
                    ),
                    Err(d) if top => self.push(*d),
                    Err(_) => {}
                },
                _ => {}
            }
        }
        for p in &m.ports {
            for attr in &p.attrs {
                self.port_attr(attr, p, scope, ctx, paths);
            }
        }
        for &stmt_idx in &m.body {
            let stmt = &self.ast.stmts[stmt_idx];
            for attr in &stmt.attrs {
                self.stmt_attr(attr, stmt, scope, ctx, paths);
            }
        }
    }

    fn timing_form(
        &mut self,
        form: TimingForm,
        span: Span,
        scope: &Scope<'a>,
        ctx: &Ctx,
        clocks: &mut [ClockConstraint],
        paths: &mut Vec<PathRule>,
    ) {
        match form {
            TimingForm::ClockExact { clock, hz } => {
                self.clock_requirement(&clock, hz, true, span, scope, ctx, clocks)
            }
            TimingForm::ClockAtLeast { clock, hz } => {
                self.clock_requirement(&clock, hz, false, span, scope, ctx, clocks)
            }
            TimingForm::MaxDelay { from, to, ps } => self.path_rule(
                PathKind::MaxDelay(ps),
                Some(&from),
                Some(&to),
                span,
                scope,
                ctx,
                paths,
                "@timing(max_delay)",
            ),
            TimingForm::MinDelay { from, to, ps } => self.path_rule(
                PathKind::MinDelay(ps),
                Some(&from),
                Some(&to),
                span,
                scope,
                ctx,
                paths,
                "@timing(min_delay)",
            ),
        }
    }

    /// `clk = F` / `clk >= F`: portun alanının frekansıyla karşılaştırır;
    /// alan frekansı yoksa bu değer `create_clock`'a kaynak olur.
    #[allow(clippy::too_many_arguments)]
    fn clock_requirement(
        &mut self,
        clock: &str,
        hz: u64,
        exact: bool,
        span: Span,
        scope: &Scope<'a>,
        ctx: &Ctx,
        clocks: &mut [ClockConstraint],
    ) {
        if !scope.is_clock_port(clock) {
            if ctx.prefix.is_empty() {
                self.push(unsupported(
                    span,
                    lstr!(en: "'{clock}' is not a clock port of module '{}'", scope.module.name.text;
                          tr: "'{clock}' '{}' modülünün saat portu değil", scope.module.name.text),
                    lstr!(en: "name a port declared as 'in {clock} : clock'"; tr: "'in {clock} : clock' olarak bildirilmiş bir portu adlandırın"),
                ));
            }
            return;
        }
        let top_name = ctx.map_clock(clock);
        let Some(entry) = top_name.and_then(|n| clocks.iter_mut().find(|c| c.port == n)) else {
            return;
        };
        match entry.freq_hz {
            None => {
                entry.freq_hz = Some(hz);
                entry.freq_source = Some(FreqSource::Timing);
            }
            Some(have) if exact && have != hz => {
                let d = Diagnostic::error(
                    volt_diagnostics::ErrorCode::E0017,
                    lstr!(en: "@timing requires '{clock}' = {hz} Hz, but its domain '{}' declares {have} Hz", entry.domain;
                          tr: "@timing '{clock}' = {hz} Hz istiyor, ama '{}' alanı {have} Hz bildiriyor", entry.domain),
                    LabeledSpan::primary(
                        span,
                        lstr!(en: "conflicts with the domain frequency"; tr: "alan frekansıyla çelişiyor"),
                    ),
                    lstr!(en: "keep one source of truth: declare the frequency in the domain and write '@timing({clock} >= ...)' only for a requirement";
                          tr: "tek doğruluk kaynağı bırakın: frekansı alanda bildirin, '@timing({clock} >= ...)' yalnız gereksinim için yazın"),
                )
                .with_note(
                    NoteKind::Reason,
                    lstr!(en: "a create_clock can carry one period; two different values would silently pick one";
                          tr: "create_clock tek periyot taşır; iki farklı değerden biri sessizce seçilirdi"),
                );
                self.push(match entry.domain_span {
                    Some(ds) => d.with_secondary(
                        ds,
                        lstr!(en: "domain declared here"; tr: "alan burada bildirildi"),
                    ),
                    None => d,
                });
            }
            Some(have) if !exact && have < hz => {
                let d = Diagnostic::error(
                    volt_diagnostics::ErrorCode::E0017,
                    lstr!(en: "@timing requires '{clock}' >= {hz} Hz, but its domain '{}' runs at {have} Hz", entry.domain;
                          tr: "@timing '{clock}' >= {hz} Hz istiyor, ama '{}' alanı {have} Hz'de çalışıyor", entry.domain),
                    LabeledSpan::primary(
                        span,
                        lstr!(en: "requirement not met by the domain frequency"; tr: "alan frekansı gereksinimi karşılamıyor"),
                    ),
                    lstr!(en: "raise the domain frequency or lower the requirement; the module cannot meet its own timing contract at this clock";
                          tr: "alan frekansını yükseltin ya da gereksinimi düşürün; modül bu saatte kendi zamanlama sözünü tutamaz"),
                )
                .with_note(
                    NoteKind::Reason,
                    lstr!(en: "the module was written for at least {hz} Hz (e.g. a pixel or baud clock); a slower clock breaks its function, not only its timing";
                          tr: "modül en az {hz} Hz için yazılmış (ör. piksel ya da baud saati); daha yavaş bir saat yalnız zamanlamayı değil işlevi bozar"),
                );
                self.push(match entry.domain_span {
                    Some(ds) => d.with_secondary(
                        ds,
                        lstr!(en: "domain declared here"; tr: "alan burada bildirildi"),
                    ),
                    None => d,
                });
            }
            Some(_) => {}
        }
    }

    fn port_attr(
        &mut self,
        attr: &'a Attribute,
        port: &'a volt_ast::Port,
        scope: &Scope<'a>,
        ctx: &Ctx,
        paths: &mut Vec<PathRule>,
    ) {
        let name = port.name.text.as_str();
        let kind = attr.name.text.as_str();
        if let (Some(b), ATTR_FALSE_PATH | ATTR_MULTICYCLE) = (&port.bundle, kind) {
            // ADR-0190: bundle portu tek bir port değildir; alanları kendi
            // yönleriyle ayrı portlardır. Nitelik her alan portuna taşınır
            // (parser); tanı nitelik konumunda bir kez (`push` konuma göre
            // tekilleştirir: alan portları ve alt modül yürüyüşü aynı
            // konumu verir).
            let bundle = &b.bundle;
            let shown = if bundle == "Handshake" {
                format!("'{bundle}'")
            } else {
                format!("'struct port {bundle}'")
            };
            let whole = &b.port.text;
            self.push(unsupported(
                attr.span,
                lstr!(en: "'{whole}' is a bundle port ({shown}): its fields are separate ports with their own directions";
                      tr: "'{whole}' bir bundle portu ({shown}): alanları kendi yönleri olan ayrı portlardır"),
                lstr!(en: "declare the inputs to constrain as plain ports with @{kind} on them, or put @{kind} on the register a field feeds";
                      tr: "kısıtlanacak girişleri üstlerinde @{kind} olan düz portlar olarak bildirin ya da @{kind} niteliğini bir alanın beslediği register'a yazın"),
            ));
            return;
        }
        let (from, to) = match port.direction {
            PortDir::In => (Some(name), None),
            PortDir::Out | PortDir::InOut | PortDir::OpenDrain => (None, Some(name)),
        };
        match attr.name.text.as_str() {
            ATTR_FALSE_PATH => match parse_false_path(self.ast, attr, true) {
                Ok(f) => {
                    let from = f.from.as_deref().or(from);
                    let to = f.to.as_deref().or(to);
                    self.path_rule(PathKind::FalsePath, from, to, attr.span, scope, ctx, paths, "@false_path");
                }
                Err(d) if ctx.prefix.is_empty() => self.push(*d),
                Err(_) => {}
            },
            ATTR_MULTICYCLE => match parse_multicycle(self.ast, attr, true) {
                Ok(f) => {
                    let from = f.from.as_deref().or(from);
                    let to = f.to.as_deref().or(to);
                    self.path_rule(PathKind::Multicycle(f.cycles), from, to, attr.span, scope, ctx, paths, "@multicycle");
                }
                Err(d) if ctx.prefix.is_empty() => self.push(*d),
                Err(_) => {}
            },
            ATTR_TIMING if ctx.prefix.is_empty() => self.push(unsupported(
                attr.span,
                lstr!(en: "@timing belongs on the module, not on a port"; tr: "@timing porta değil modüle yazılır"),
                lstr!(en: "move it above 'module {}' and name the port there: @timing({name} = 100.mhz)", scope.module.name.text;
                      tr: "'module {}' üstüne taşıyın ve portu orada adlandırın: @timing({name} = 100.mhz)", scope.module.name.text),
            )),
            _ => {}
        }
    }

    fn stmt_attr(
        &mut self,
        attr: &'a Attribute,
        stmt: &'a Stmt,
        scope: &Scope<'a>,
        ctx: &Ctx,
        paths: &mut Vec<PathRule>,
    ) {
        let kind = attr.name.text.as_str();
        if kind != ATTR_FALSE_PATH && kind != ATTR_MULTICYCLE && kind != ATTR_TIMING {
            return;
        }
        let top = ctx.prefix.is_empty();
        let StmtKind::Reg(r) = &stmt.kind else {
            if top {
                self.push(unsupported(
                    attr.span,
                    lstr!(en: "@{kind} on a statement is only allowed above a 'reg' declaration"; tr: "deyim üstünde @{kind} yalnız 'reg' bildiriminin üstünde olabilir"),
                    lstr!(en: "put it on the register the path ends at, or on the module with from = ... / to = ..."; tr: "yolun bittiği register'ın üstüne ya da modüle from = ... / to = ... ile yazın"),
                ));
            }
            return;
        };
        let reg = r.name.text.as_str();
        match kind {
            ATTR_FALSE_PATH => match parse_false_path(self.ast, attr, true) {
                Ok(f) => {
                    let to = f.to.as_deref().or(Some(reg));
                    self.path_rule(PathKind::FalsePath, f.from.as_deref(), to, attr.span, scope, ctx, paths, "@false_path");
                }
                Err(d) if top => self.push(*d),
                Err(_) => {}
            },
            ATTR_MULTICYCLE => match parse_multicycle(self.ast, attr, true) {
                Ok(f) => {
                    let to = f.to.as_deref().or(Some(reg));
                    self.path_rule(PathKind::Multicycle(f.cycles), f.from.as_deref(), to, attr.span, scope, ctx, paths, "@multicycle");
                }
                Err(d) if top => self.push(*d),
                Err(_) => {}
            },
            _ if top => self.push(unsupported(
                attr.span,
                lstr!(en: "@timing belongs on the module, not on a register"; tr: "@timing register'a değil modüle yazılır"),
                lstr!(en: "move it above 'module {}'; use @false_path / @multicycle on a register", scope.module.name.text;
                      tr: "'module {}' üstüne taşıyın; register üstünde @false_path / @multicycle kullanın", scope.module.name.text),
            )),
            _ => {}
        }
    }

    /// Uç noktaları çözer ve kuralı ekler; çözülmeyen ad E0017.
    #[allow(clippy::too_many_arguments)]
    fn path_rule(
        &mut self,
        kind: PathKind,
        from: Option<&str>,
        to: Option<&str>,
        span: Span,
        scope: &Scope<'a>,
        ctx: &Ctx,
        paths: &mut Vec<PathRule>,
        label: &str,
    ) {
        let resolve = |name: Option<&str>| -> Result<Option<Target>, Box<Diagnostic>> {
            name.map(|n| self.endpoint(n, span, scope, ctx)).transpose()
        };
        let (from_t, to_t) = match (resolve(from), resolve(to)) {
            (Ok(f), Ok(t)) => (f, t),
            (Err(d), _) | (_, Err(d)) => {
                if ctx.prefix.is_empty() {
                    self.push(*d);
                }
                return;
            }
        };
        if ctx.prefix.is_empty() {
            for (name, target) in [(from, &from_t), (to, &to_t)] {
                if let (Some(name), Some(Target::Cells(cells))) = (name, target) {
                    self.table.add_use(UseKind::Attr, span, "", name, cells);
                }
            }
        }
        let where_ = if ctx.prefix.is_empty() {
            String::new()
        } else {
            format!(" in {}", ctx.prefix.trim_end_matches('/'))
        };
        paths.push(PathRule {
            kind,
            from: from_t,
            to: to_t,
            comment: format!(
                "{label} on {}{where_}: {} -> {}",
                scope.module.name.text,
                from.unwrap_or("*"),
                to.unwrap_or("*")
            ),
            crossing: None,
        });
    }

    /// Port → `get_ports` (üst) / `get_pins` (alt modül), register →
    /// `get_cells` (struct register alan başına bir ad, ADR-0154); wire/let
    /// uç nokta olamaz.
    fn endpoint(
        &self,
        name: &str,
        span: Span,
        scope: &Scope<'a>,
        ctx: &Ctx,
    ) -> Result<Target, Box<Diagnostic>> {
        let hier = format!("{}{name}", ctx.prefix);
        if scope.ports.contains_key(name) {
            // Struct tipli port SV'de alan başına bir porttur (ADR-0077
            // Karar 5): kısıt her alan portunu adlandırır (ADR-0190).
            let cells = self.signal_cells(scope, name);
            if cells.iter().any(|c| c.field.is_some()) {
                let names = cells
                    .into_iter()
                    .map(|c| format!("{}{}", ctx.prefix, c.name))
                    .collect();
                return Ok(if ctx.prefix.is_empty() {
                    Target::Ports(names)
                } else {
                    Target::Pins(names)
                });
            }
            return Ok(if ctx.prefix.is_empty() {
                Target::Port(hier)
            } else {
                Target::Pin(hier)
            });
        }
        if scope.regs.contains(name) {
            let cells = self.signal_cells(scope, name);
            return Ok(Target::Cells(
                cells
                    .into_iter()
                    .map(|c| format!("{}{}", ctx.prefix, c.name))
                    .collect(),
            ));
        }
        if scope.nets.contains(name) {
            return Err(Box::new(unsupported(
                span,
                lstr!(en: "'{name}' is a wire/let, not a timing endpoint"; tr: "'{name}' bir wire/let, zamanlama uç noktası değil"),
                lstr!(en: "paths start and end at ports or registers; name the register '{name}' feeds or is fed by"; tr: "yollar portta ya da register'da başlar ve biter; '{name}'in beslediği ya da beslendiği register'ı adlandırın"),
            )));
        }
        Err(Box::new(unsupported(
            span,
            lstr!(en: "'{name}' is not a port or register of module '{}'", scope.module.name.text;
                  tr: "'{name}' '{}' modülünün portu ya da register'ı değil", scope.module.name.text),
            lstr!(en: "check the spelling; instance outputs (inst.port) cannot be named here"; tr: "yazımı denetleyin; örnek çıkışları (inst.port) burada adlandırılamaz"),
        )))
    }

    // ═══ Gövde: köprüler ve alt modüller ════════════════════════

    #[allow(clippy::too_many_arguments)]
    fn body(
        &mut self,
        m: &'a ModuleDecl,
        scope: &Scope<'a>,
        ctx: &Ctx,
        clocks: &[ClockConstraint],
        bridges: &mut Vec<Bridge>,
        paths: &mut Vec<PathRule>,
        chains: &mut Vec<ResetChain>,
        visiting: &mut Vec<&'a str>,
    ) {
        let top = ctx.prefix.is_empty();
        let own_chains = self.reset_chains(m, scope, ctx);
        if top {
            for chain in &own_chains {
                let Some(clk) = m
                    .ports
                    .iter()
                    .find(|p| Some(&p.name.text) == chain.clock.as_ref())
                else {
                    continue;
                };
                for stage in &chain.stages {
                    let owner = Owner {
                        name: clk.name.text.clone(),
                        span: clk.name.span,
                        kind: OwnerKind::Reset,
                    };
                    self.table.generated(RESET_PREFIX, stage, owner);
                }
                // ADR-0189: zincirin aşamaları XDC'de ASYNC_REG desenidir.
                self.table.add_use(
                    UseKind::Reset,
                    clk.name.span,
                    RESET_PREFIX,
                    &clk.name.text,
                    &chain.stages,
                );
            }
        }
        chains.extend(own_chains);
        for &stmt_idx in &m.body {
            match &self.ast.stmts[stmt_idx].kind {
                StmtKind::Assign(a) => {
                    let sliced = !a.lhs.suffixes.is_empty();
                    self.sync_stmt(a.rhs, sliced, scope, ctx, clocks, bridges);
                }
                // ADR-0090 §3: `let s = sync(..)` aynı köprüdür.
                StmtKind::Let(l) => {
                    self.sync_stmt(l.value, false, scope, ctx, clocks, bridges);
                }
                StmtKind::Instance(inst) => {
                    let target = inst
                        .module_path
                        .segments
                        .last()
                        .map(|s| s.text.as_str())
                        .unwrap_or("");
                    if let Some(prim) = BuiltinPrim::from_name(target) {
                        if let Some(b) = self.builtin_bridge(prim, inst, scope, ctx) {
                            bridges.push(b);
                        }
                    } else {
                        self.user_instance(
                            inst, target, scope, ctx, clocks, bridges, paths, chains, visiting,
                        );
                    }
                }
                // Köprü kaynağı yalnız modül düzeyi atama, let ve örnekte
                // okunur; blok içi sync() E0003 aldığından gövdelere inilmez.
                StmtKind::Reg(_)
                | StmtKind::Wire(_)
                | StmtKind::On(_)
                | StmtKind::Comb(_)
                | StmtKind::For(_)
                | StmtKind::Expr(_)
                | StmtKind::Error => {}
            }
        }
    }

    /// `dest = <rhs>` / `let dest = <rhs>`: `sync()` köprüleri. Modülün
    /// kendi yürüyüşünde köprünün register'ları (aşamalar, yakalama) ve
    /// aşama desenleri hücre adı tablosuna girer (ADR-0154).
    #[allow(clippy::too_many_arguments)]
    fn sync_stmt(
        &mut self,
        rhs: Idx<volt_ast::Expr>,
        sliced: bool,
        scope: &Scope<'a>,
        ctx: &Ctx,
        clocks: &[ClockConstraint],
        bridges: &mut Vec<Bridge>,
    ) {
        let made = self.sync_bridges(rhs, sliced, scope, ctx, clocks);
        if let (true, Some((_, src))) = (ctx.prefix.is_empty(), self.call_source(scope, rhs)) {
            let span = self.ast.exprs[rhs].span;
            let owner = Owner {
                name: src.to_string(),
                span,
                kind: OwnerKind::Sync,
            };
            for (bridge, flops) in &made {
                for flop in flops {
                    self.table.generated(SYNC_PREFIX, flop, owner.clone());
                }
                self.table
                    .add_use(UseKind::Sync, span, SYNC_PREFIX, src, &bridge.async_regs);
            }
        }
        bridges.extend(made.into_iter().map(|(bridge, _)| bridge));
    }

    /// Çağrının ilk argümanı tek segmentli bir adsa (`sync(src, clk)`) ifade
    /// ve ad: köprünün `sync_<ad>` adı buradan gelir (`SyncNames`).
    fn call_source<'s>(
        &self,
        scope: &'s Scope<'a>,
        rhs: Idx<volt_ast::Expr>,
    ) -> Option<(Idx<volt_ast::Expr>, &'s str)> {
        let ast: &'a SourceFile = self.ast;
        let ExprKind::Call { args, .. } = &ast.exprs[rhs].kind else {
            return None;
        };
        let src = *args.first()?;
        Some((src, scope.sync_names.source(ast, src)?))
    }

    /// Struct kaynaklı `sync()` SV'de yaprak başına bir senkronizördür
    /// (ADR-0077 Karar 5 kural 12): kısıt satırları yaprak adlarıyla
    /// (`sync_p_a_stage0`, …); adlar hücre adı tablosundan
    /// (`cells::signal_cells`, ADR-0154). Struct olmayan kaynakta tek köprü.
    /// Her köprü üretilen register'larıyla (aşamalar, yakalama) döner.
    fn sync_bridges(
        &self,
        rhs: Idx<volt_ast::Expr>,
        sliced: bool,
        scope: &Scope<'a>,
        ctx: &Ctx,
        clocks: &[ClockConstraint],
    ) -> Vec<(Bridge, Vec<String>)> {
        let Some((src, name)) = self.call_source(scope, rhs) else {
            return Vec::new();
        };
        let bridge = |sv: &str| self.sync_bridge(rhs, sliced, scope, ctx, clocks, sv);
        // Takma adlı sabit, gerçek adını taşıyan struct sinyali değildir.
        match self.ast.local_name(src) {
            Some(signal) => self
                .signal_cells(scope, signal)
                .iter()
                .filter_map(|cell| bridge(&cell.name))
                .collect(),
            None => bridge(name).into_iter().collect(),
        }
    }

    /// `dest = sync(src, dst_clk)` / `sync3(...)` (ya da `let dest = …`,
    /// ADR-0090 §3; `sliced`: indeksli hedef, köprü yok) — sv-emit
    /// `try_emit_sync_bridge` adlandırması (`cells::generated_flop`):
    /// `sync_<src>_stage<i>` ve başka alandan gelen portta `sync_<src>_src`
    /// yakalama register'ı. `sv`: kaynağın SV adı (struct yaprağında `p_a`).
    /// Köprü ve üretilen register'ları (aşamalar, varsa yakalama).
    fn sync_bridge(
        &self,
        rhs: Idx<volt_ast::Expr>,
        sliced: bool,
        scope: &Scope<'a>,
        ctx: &Ctx,
        clocks: &[ClockConstraint],
        sv: &str,
    ) -> Option<(Bridge, Vec<String>)> {
        let ExprKind::Call { callee, args } = &self.ast.exprs[rhs].kind else {
            return None;
        };
        let (kind, stages) = match single(self.ast, *callee)? {
            "sync" => ("sync", 2),
            "sync3" => ("sync3", 3),
            _ => return None,
        };
        if sliced || args.len() != 2 {
            return None;
        }
        // Kaynak modülün bir adıysa o ad; takma adlı sabitte yoktur ve
        // gerçek adını taşıyan port ya da register `-from` olmaz.
        let signal = single(self.ast, args[0]);
        let is_port = signal.is_some_and(|n| scope.ports.contains_key(n));
        let dst_clk = scope.clock_named(single(self.ast, args[1])?)?;
        // Kaynağın saati alan çıkarımından (ADR-0153): kaynağın alanının
        // modüldeki ilk saat portu. sv-emit'in yakalama kuralı aynı saati
        // seçer (`sync_capture_clock`).
        let src_def = self.res.resolutions.get(&args[0]).copied();
        let src_clk = scope
            .clock_of(self.def_domain(src_def))
            .filter(|c| *c != dst_clk);
        // Köprünün adı ve register'ları; üyelik denetimi özgün adla
        // (`signal`).
        let base = format!("{}{SYNC_PREFIX}{sv}", ctx.prefix);
        let stage = |i: usize| {
            format!(
                "{}{}",
                ctx.prefix,
                generated_flop(Generated::SyncStage(sv, i))
            )
        };
        let capture = (src_clk.is_some() && is_port).then(|| {
            format!(
                "{}{}",
                ctx.prefix,
                generated_flop(Generated::SyncCapture(sv))
            )
        });
        let from = if let Some(cell) = &capture {
            Some(Target::Cells(vec![cell.clone()]))
        } else if is_port {
            Some(if ctx.prefix.is_empty() {
                Target::Port(sv.to_string())
            } else {
                Target::Pin(format!("{}{sv}", ctx.prefix))
            })
        } else if signal.is_some_and(|n| scope.regs.contains(n)) {
            Some(Target::Cells(vec![format!("{}{sv}", ctx.prefix)]))
        } else {
            src_clk
                .and_then(|c| ctx.map_clock(c))
                .filter(|c| clocks.iter().any(|k| k.port == *c && k.freq_hz.is_some()))
                .map(Target::Clock)
        };
        let to_clock = ctx.map_clock(dst_clk);
        let from_clock = src_clk.and_then(|c| ctx.map_clock(c));
        let async_regs: Vec<String> = (0..stages).map(stage).collect();
        let flops = async_regs.iter().cloned().chain(capture).collect();
        let bridge = Bridge {
            kind,
            name: base,
            from_clock: from_clock.clone(),
            to_clock: to_clock.clone(),
            rules: vec![PathRule {
                kind: PathKind::FalsePath,
                from,
                to: Some(Target::Cells(vec![stage(0)])),
                comment: format!(
                    "{kind}(): {sv} -> {} ({stages} stages)",
                    to_clock.as_deref().unwrap_or(dst_clk)
                ),
                crossing: Some(Crossing {
                    class: CrossingClass::Control,
                    src_clock: from_clock.clone(),
                }),
            }],
            async_regs,
        };
        Some((bridge, flops))
    }

    /// Yerleşik CDC bileşenlerinin geçiş register'ları (sv-emit
    /// `builtin_prim.rs` adlandırması: `<örnek>_<reg>`, `cells::generated_flop`).
    fn builtin_bridge(
        &mut self,
        prim: BuiltinPrim,
        inst: &'a InstanceDecl,
        scope: &Scope<'a>,
        ctx: &Ctx,
    ) -> Option<Bridge> {
        let (kind, crossings, async_regs, src_port, dst_port): PrimSpec = match prim {
            BuiltinPrim::AsyncFifo => (
                "AsyncFifo",
                &[
                    ("rgray", "rgray_s0", CrossingClass::Gray, true),
                    ("wgray", "wgray_s0", CrossingClass::Gray, false),
                    ("mem", "rd_data", CrossingClass::Data, false),
                ],
                &["rgray_s0", "rgray_s1", "wgray_s0", "wgray_s1"],
                "wr_clk",
                "rd_clk",
            ),
            BuiltinPrim::HandshakeSync => (
                "HandshakeSync",
                &[
                    ("req", "req_s0", CrossingClass::Control, false),
                    ("ack", "ack_s0", CrossingClass::Control, true),
                    ("data_q", "data_out", CrossingClass::Data, false),
                ],
                &["req_s0", "req_s1", "ack_s0", "ack_s1"],
                "src_clk",
                "dst_clk",
            ),
            BuiltinPrim::PulseSync => (
                "PulseSync",
                &[("toggle", "sync0", CrossingClass::Control, false)],
                &["sync0", "sync1", "sync2"],
                "src_clk",
                "dst_clk",
            ),
            BuiltinPrim::AsyncDualPortRam => (
                "AsyncDualPortRam",
                &[("mem", "rd_data", CrossingClass::Data, false)],
                &[],
                "wr_clk",
                "rd_clk",
            ),
            // Saat alanı geçişi olmayan yerleşikler köprü değildir.
            BuiltinPrim::SyncFifo
            | BuiltinPrim::Ram
            | BuiltinPrim::DualPortRam
            | BuiltinPrim::Counter
            | BuiltinPrim::ShiftRegister
            | BuiltinPrim::RoundRobinArbiter
            | BuiltinPrim::PriorityArbiter
            | BuiltinPrim::EdgeDetect => return None,
        };
        let name = format!("{}{}", ctx.prefix, inst.name.text);
        let mut bound = |port: &str| -> Option<String> {
            let b = inst.bindings.iter().find(|b| b.port_name.text == port)?;
            self.bound_clock(b.value, scope, ctx, kind)
        };
        let from_clock = bound(src_port);
        let to_clock = bound(dst_port);
        let arrow = format!(
            "{} -> {}",
            from_clock.as_deref().unwrap_or("?"),
            to_clock.as_deref().unwrap_or("?")
        );
        // ADR-0189: geçişlerin `-to` hücreleri ve ASYNC_REG listesi başka
        // bir hücreyi seçmemeli; `-from` hücresi denetlenmez (yalnız kendi
        // `-to` hücresini besler). Alt modül yürüyüşünde adlar önekli
        // (`u/fifo_…`): üst modülün hiçbir hücresi `/` taşımaz, çakışma
        // alt modülün kendi yürüyüşünde bulunur.
        let cells: Vec<String> = crossings
            .iter()
            .map(|&(_, to, _, _)| to)
            .chain(async_regs.iter().copied())
            .map(|r| generated_flop(Generated::Prim(&name, r)))
            .collect();
        self.table
            .add_use(UseKind::Prim(kind), inst.name.span, "", &name, &cells);
        let rules = crossings
            .iter()
            .map(|&(from, to, class, reverse)| PathRule {
                kind: PathKind::FalsePath,
                from: Some(Target::Cells(vec![generated_flop(Generated::Prim(
                    &name, from,
                ))])),
                to: Some(Target::Cells(vec![generated_flop(Generated::Prim(
                    &name, to,
                ))])),
                comment: format!("{kind} '{}': {from} -> {to} ({arrow})", inst.name.text),
                crossing: Some(Crossing {
                    class,
                    src_clock: if reverse {
                        to_clock.clone()
                    } else {
                        from_clock.clone()
                    },
                }),
            })
            .collect();
        Some(Bridge {
            kind,
            name: name.clone(),
            from_clock,
            to_clock,
            rules,
            async_regs: async_regs
                .iter()
                .map(|r| generated_flop(Generated::Prim(&name, r)))
                .collect(),
        })
    }

    /// Kullanıcı modülü örneği: alt modülün köprüleri ve yol kuralları
    /// `örnek/` önekiyle, saatleri bağlama üzerinden üst adlara eşlenerek.
    #[allow(clippy::too_many_arguments)]
    fn user_instance(
        &mut self,
        inst: &'a InstanceDecl,
        target: &str,
        scope: &Scope<'a>,
        ctx: &Ctx,
        clocks: &[ClockConstraint],
        bridges: &mut Vec<Bridge>,
        paths: &mut Vec<PathRule>,
        chains: &mut Vec<ResetChain>,
        visiting: &mut Vec<&'a str>,
    ) {
        if ctx.depth >= MAX_DEPTH || visiting.contains(&target) {
            return;
        }
        let Some((sub, sub_attrs)) = self.module_named(target) else {
            return;
        };
        let sub_scope = Scope::new(self, sub);
        let mut clock_map: HashMap<String, String> = HashMap::new();
        for p in sub_scope.clock_ports() {
            let Some(b) = inst
                .bindings
                .iter()
                .find(|b| b.port_name.text == p.name.text)
            else {
                continue;
            };
            if let Some(mapped) = self.bound_clock(b.value, scope, ctx, target) {
                clock_map.insert(p.name.text.clone(), mapped);
            }
        }
        let sub_ctx = Ctx {
            prefix: format!("{}{}/", ctx.prefix, inst.name.text),
            clock_map: Some(clock_map),
            depth: ctx.depth + 1,
        };
        let mut sub_clocks: Vec<ClockConstraint> = clocks.to_vec();
        visiting.push(target_static(sub));
        self.module_attrs(sub, sub_attrs, &sub_scope, &sub_ctx, &mut sub_clocks, paths);
        self.body(
            sub, &sub_scope, &sub_ctx, clocks, bridges, paths, chains, visiting,
        );
        visiting.pop();
    }

    /// Bir saat portuna bağlanan değerin üst modüldeki saati: çocuk modülün
    /// (`user_instance`) ve yerleşik köprünün (`builtin_bridge`) saat
    /// eşlemesinin tek kuralı (ADR-0157). Modülün saat portu adıyla, saat
    /// çıkışı alanının saatiyle eşlenir (`clock_named`, ADR-0159).
    /// Bir örneğin saat çıkışının (`p.c0`) alanı alan çıkarımından okunur
    /// (`DomainResult::instance_clocks`, ADR-0150, ADR-0137): alan modülün
    /// bir saat portunun alanıysa saat o porttur (saat tamponu, `@refclk`);
    /// değilse örnek saatinin kendisidir ve `create_clock` almayan bir saat
    /// olarak modele girer (`inst_clocks`). `child`: bağlanan modülün adı
    /// (W0022'nin yardımı). Saat olmayan değer `None`.
    fn bound_clock(
        &mut self,
        value: Idx<volt_ast::Expr>,
        scope: &Scope<'a>,
        ctx: &Ctx,
        child: &str,
    ) -> Option<String> {
        if let Some(local) = single(self.ast, value) {
            return scope.clock_named(local).and_then(|c| ctx.map_clock(c));
        }
        let ExprKind::Field { base, field } = &self.ast.exprs[value].kind else {
            return None;
        };
        let inst = self
            .res
            .resolutions
            .get(base)
            .copied()
            .filter(|&d| self.res.def_kind(d) == DefKind::Instance)?;
        let dom = self
            .dom
            .instance_clocks
            .get(&(inst, field.text.clone()))
            .copied()?;
        if let Some(port) = scope.clock_of(Some(dom)) {
            return ctx.map_clock(port);
        }
        let DomainId::Explicit(id) = dom else {
            return None;
        };
        let inst_name = &self.res.defs[inst.0 as usize].name;
        let name = format!("{}{inst_name}.{}", ctx.prefix, field.text);
        if !self.inst_clocks.iter().any(|c| c.port == name) {
            let (domain, decl) = self.domain_decl(id);
            let freq_hz = decl.and_then(|d| d.freq_hz);
            let clock = ClockConstraint {
                port: name.clone(),
                domain,
                edge: ClockEdge::Posedge,
                freq_hz,
                freq_source: freq_hz.map(|_| FreqSource::Domain),
                span: self.ast.exprs[value].span,
                domain_span: decl.map(|d| d.span),
                instance: Some(InstanceClock {
                    pin: format!("{}{inst_name}/{}", ctx.prefix, field.text),
                    local: format!("{inst_name}.{}", field.text),
                    module: scope.module.name.text.clone(),
                    child: child.to_string(),
                }),
            };
            self.inst_clocks.push(clock);
        }
        Some(name)
    }

    /// Modülün ham reset senkronizörleri (ADR-0065 §1-§2) — sv-emit
    /// `reset_sync::feeding_raw` ile aynı bağlama kuralı: tek anotasyonsuz
    /// ham port reset'li bütün alanları besler; aksi hâlde `@D` anotasyonu
    /// saat portunun alanıyla eşleşen. `reset = none` alanı zincir almaz.
    fn reset_chains(&self, m: &'a ModuleDecl, scope: &Scope<'a>, ctx: &Ctx) -> Vec<ResetChain> {
        let mut chains = Vec::new();
        for clk in scope.clock_ports() {
            let Some(raw) = self.feeding_raw(m, clk) else {
                continue;
            };
            let local = clk.name.text.as_str();
            // Zinciri tüketilmeyen saat (yalnız ham portu çocuğa geçiren
            // ara seviye) için sv-emit zincir üretmez (ADR-0072) — var
            // olmayan hücreye kısıt yazılmaz. Kural volt-ast'te ortak.
            let consumed =
                volt_ast::reset_chain::chain_consumed(self.ast, m, local, |child, port| {
                    child
                        .ports
                        .iter()
                        .find(|p| p.name.text == port)
                        .is_some_and(|p| self.has_reset(p) && self.feeding_raw(child, p).is_none())
                });
            if !consumed {
                continue;
            }
            chains.push(ResetChain {
                raw_port: raw.name.text.clone(),
                clock: ctx.map_clock(local),
                stages: (0..RESET_SYNC_STAGES)
                    .map(|i| {
                        format!(
                            "{}{}",
                            ctx.prefix,
                            generated_flop(Generated::ResetStage(local, i))
                        )
                    })
                    .collect(),
            });
        }
        chains
    }

    /// Saat portunun alanı reset'li mi (alansız saat varsayılan alanda,
    /// reset'li).
    fn has_reset(&self, clk: &Port) -> bool {
        clk.domain
            .as_ref()
            .and_then(|d| self.domains.get(d.text.as_str()))
            .is_none_or(|d| d.has_reset)
    }

    /// Saat portunu besleyen ham reset portu — sv-emit
    /// `reset_sync::feeding_raw` ile aynı kural: tek anotasyonsuz ham port
    /// reset'li bütün alanları besler; aksi hâlde `@D` anotasyonu saat
    /// portunun alanıyla eşleşen. `reset = none` alanı zincir almaz.
    fn feeding_raw(&self, m: &'a ModuleDecl, clk: &Port) -> Option<&'a Port> {
        if !self.has_reset(clk) {
            return None;
        }
        let domain = clk.domain.as_ref().map(|d| d.text.as_str());
        let raws: Vec<&'a Port> = m
            .ports
            .iter()
            .filter(|p| self.classes.is_raw_reset(self.res, p))
            .collect();
        match raws.as_slice() {
            [only] if only.domain.is_none() => Some(*only),
            raws => raws
                .iter()
                .find(|r| {
                    r.domain
                        .as_ref()
                        .is_some_and(|d| Some(d.text.as_str()) == domain)
                })
                .copied(),
        }
    }

    fn module_named(&self, name: &str) -> Option<(&'a ModuleDecl, &'a [Attribute])> {
        self.ast.items.iter().find_map(|&i| {
            let item = &self.ast.items_arena[i];
            let ItemKind::Module(m) = &item.kind else {
                return None;
            };
            (m.name.text == name).then_some((m, item.attrs.as_slice()))
        })
    }
}

/// Modül adının `'a` ömürlü dilimi (ziyaret yığını için).
fn target_static(m: &ModuleDecl) -> &str {
    m.name.text.as_str()
}

/// Hiyerarşi bağlamı: önek ve alt saat portu → üst saat adı eşlemesi.
struct Ctx {
    prefix: String,
    /// Üst modülde `None` (adlar doğrudan geçer).
    clock_map: Option<HashMap<String, String>>,
    depth: usize,
}

impl Ctx {
    fn map_clock(&self, local: &str) -> Option<String> {
        match &self.clock_map {
            None => Some(local.to_string()),
            Some(map) => map.get(local).cloned(),
        }
    }
}

/// Modülün bir adını ya da bir yerleşiği adlandırabilen yolun adı.
fn single(ast: &SourceFile, e: Idx<volt_ast::Expr>) -> Option<&str> {
    ast.local_name(e)
}
