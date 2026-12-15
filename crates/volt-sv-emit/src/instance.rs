//! Kullanıcı modülü örnekleme — sv-mapping.md §9, ADR-0041.
//!
//! `let f = Mod { clk, sample: x }` → adlandırılmış port bağlantılı SV
//! örneklemesi. Çıkış portları modül gövdesinin başında `logic`
//! telleri olarak ön bildirilir (`f_result`), böylece `f.result`
//! okumaları deyim sırasından bağımsız çalışır. Generic argümanlar bu
//! aşamaya gelmez: monomorfizasyon (volt-syntax) somut modül adını
//! (`FirFilter_8_16`) yazmıştır.

use std::collections::HashMap;

use volt_ast::builtin::BuiltinPrim;
use volt_ast::{
    Expr, ExprKind, ExternDecl, Idx, InstanceDecl, ItemKind, ModuleDecl, Port, PortDir, StmtKind,
};
use volt_diagnostics::{lstr, ErrorCode};
use volt_span::Span;

use crate::alias;
use crate::child_reset::{Chain, ChildReset, ClockConn, ResetConn};
use crate::reset_sync::{self, ClockId};
use crate::{clock_port_dir, reset_port_set, ClockPort, Emitter, Sig};

/// Doğrulanmış kullanıcı modülü örneği.
#[derive(Debug, Clone)]
pub(crate) struct UserInst {
    /// Hedef (somut) modül adı.
    pub(crate) module: String,
    /// Çıkış portları: (port adı, imza) — `f_<port>` telleri.
    pub(crate) outputs: Vec<(String, Sig)>,
    /// Dizi tipli çıkış portları: port adı → (eleman imzası, eleman
    /// sayısı). `f_<port>` teli paketlenmiş vektördür (ADR-0056), `f.p[i]`
    /// elemanı seçer (#618).
    pub(crate) arrays: HashMap<String, (Sig, u32)>,
}

/// Örneklenebilir kullanıcı hedefi: Volt modülü ya da `extern module`.
#[derive(Clone, Copy)]
pub(crate) enum InstTarget<'a> {
    Module(&'a ModuleDecl),
    Extern(&'a ExternDecl),
}

impl<'a> InstTarget<'a> {
    pub(crate) fn ports(self) -> &'a [Port] {
        match self {
            InstTarget::Module(m) => &m.ports,
            InstTarget::Extern(e) => &e.ports,
        }
    }
}

impl<'a> Emitter<'a> {
    /// Örnekleme hedefi: aynı adlı `module` ya da generic'siz `extern
    /// module`.
    pub(crate) fn inst_target_named(&self, name: &str) -> Option<InstTarget<'a>> {
        self.ast
            .items
            .iter()
            .find_map(|&i| match &self.ast.items_arena[i].kind {
                ItemKind::Module(m) if m.name.text == name => Some(InstTarget::Module(m)),
                // Extern generic'leri monomorfize edilmez (ADR-0047):
                // hedefsiz kalır, deyim sırasında E0003.
                ItemKind::Extern(e) if e.name.text == name && e.generics.is_empty() => {
                    Some(InstTarget::Extern(e))
                }
                ItemKind::Module(_)
                | ItemKind::Domain(_)
                | ItemKind::Fn(_)
                | ItemKind::Struct(_)
                | ItemKind::Enum(_)
                | ItemKind::Const(_)
                | ItemKind::TypeAlias(_)
                | ItemKind::Extern(_)
                | ItemKind::Test(_)
                | ItemKind::Error => None,
            })
    }

    /// Ön geçiş: kullanıcı modülü örnekleri + çıkış tellerinin ön
    /// bildirimi. Hedefi bulunmayan örnek burada atlanır; deyim
    /// sırasında mevcut E0003 tanısı verilir.
    pub(crate) fn collect_user_insts(&mut self, module: &'a ModuleDecl) {
        self.user_insts.clear();
        let ast = self.ast;
        for &stmt_idx in &module.body {
            let StmtKind::Instance(inst) = &ast.stmts[stmt_idx].kind else {
                continue;
            };
            let Some(target_name) = user_instance_target(inst) else {
                continue;
            };
            let Some(target) = self.inst_target_named(target_name) else {
                continue;
            };
            // Çift yönlü portlar (ADR-0051): üst modülün teli bağlanır,
            // `<örnek>_<port>` teli üretilmez; bağlanan tel net olur.
            for p in target
                .ports()
                .iter()
                .filter(|p| p.direction.is_bidirectional())
            {
                let bound = inst
                    .bindings
                    .iter()
                    .find(|b| b.port_name.text == p.name.text)
                    .and_then(|b| crate::path_single(ast, b.value).map(str::to_owned));
                if let Some(wire) = bound {
                    let entry = self.bus_wires.entry(wire).or_insert(p.direction);
                    if p.direction == PortDir::OpenDrain {
                        *entry = PortDir::OpenDrain;
                    }
                }
            }
            let mut outputs = Vec::new();
            let mut arrays = HashMap::new();
            for p in target
                .ports()
                .iter()
                .filter(|p| p.direction == PortDir::Out)
            {
                if let Some(sig) = self.port_sig(p) {
                    let wire = format!("{}_{}", inst.name.text, p.name.text);
                    self.check_sv_name(
                        &wire,
                        inst.name.span,
                        crate::sv_names::NameKind::InstanceOutput,
                    );
                    let line = format!("    {} {wire};", sig.decl_type());
                    self.pre_decls.push((wire, line));
                    outputs.push((p.name.text.clone(), sig));
                    if let Some(elem) = self.port_array(p) {
                        arrays.insert(p.name.text.clone(), elem);
                    }
                }
            }
            let info = UserInst {
                module: target_name.to_string(),
                outputs,
                arrays,
            };
            self.user_insts.insert(inst.name.text.clone(), info);
        }
    }

    /// `f.result` okumasının genişliği (kullanıcı modülü çıkışı).
    pub(crate) fn user_field_sig(&self, base: Idx<Expr>, field: &str) -> Option<Sig> {
        let inst = crate::path_single(self.ast, base)?;
        let info = self.user_insts.get(inst)?;
        info.outputs
            .iter()
            .find(|(n, _)| n == field)
            .map(|&(_, sig)| sig)
    }

    /// Örnekleme metni. Port sırası hedef modülün SV port sırasıdır:
    /// saatler → resetler → giriş/inout → çıkış.
    pub(crate) fn emit_user_instance(
        &mut self,
        parent: &'a ModuleDecl,
        parent_clocks: &[ClockPort],
        inst: &'a InstanceDecl,
        span: Span,
    ) -> Option<String> {
        let name = inst.name.text.clone();
        // Tanılarda açılmış `for` gövdesinin ürettiği ad (`pe_0`) değil
        // kaynaktaki ad: kopyaların mesajı özdeş olur ve katlanır.
        let shown = self.shown_name(&inst.name);
        let Some(info) = self.user_insts.get(&name).cloned() else {
            let target = user_instance_target(inst).unwrap_or_default();
            let what = alias::describe_missing_instance_target(self.ast, &shown, target);
            self.future(span, &what);
            return None;
        };
        let bindings: HashMap<&str, Idx<Expr>> = inst
            .bindings
            .iter()
            .map(|b| (b.port_name.text.as_str(), b.value))
            .collect();
        let target = match self.inst_target_named(&info.module)? {
            InstTarget::Module(m) => m,
            InstTarget::Extern(e) => {
                let conns = self.extern_conns((&name, &shown), e, &bindings, span);
                return Some(format_instance(&info.module, &name, &conns));
            }
        };
        let ast = self.ast;
        let is_clock = |p: &Port| clock_port_dir(ast, p).is_some();

        let mut conns: Vec<(String, String)> = Vec::new();
        let mut record = ChildReset {
            parent: parent.name.text.clone(),
            span,
            shown: shown.clone(),
            child: info.module.clone(),
            resets: Vec::new(),
            clocks: Vec::new(),
        };
        for p in &target.ports {
            let conn = match clock_port_dir(ast, p) {
                // #495: çocuğun sürdüğü saat, veri çıkışı gibi ön bildirilen
                // tele bağlanır; kimliği ebeveynin `cp.co` okumasıyla aynı
                // kuraldan (ADR-0150 Karar 2).
                Some(PortDir::Out) => ClockConn {
                    port: p.name.text.clone(),
                    value: self.output_binding(&name, &shown, p, &bindings, span),
                    source: format!("{shown}.{}", p.name.text),
                    id: self.instance_clock_id(parent, parent_clocks, inst, &p.name.text, 0),
                },
                Some(_) => {
                    let bound = bindings.get(p.name.text.as_str()).copied();
                    ClockConn {
                        port: p.name.text.clone(),
                        value: self.input_binding(&shown, p, &bindings, Sig::BIT, span),
                        source: bound.map_or_else(String::new, |e| self.clock_source_text(e)),
                        id: bound.and_then(|e| self.parent_clock_id(parent, parent_clocks, e, 0)),
                    }
                }
                None => continue,
            };
            conns.push((conn.port.clone(), conn.value.clone()));
            record.clocks.push(conn);
        }
        let parent_resets = reset_port_set(parent_clocks);
        let target_clocks = self.collect_clock_ports(target);
        for cfg in reset_port_set(&target_clocks) {
            let rst = cfg.port_name();
            // ADR-0065 §1: çocuğun saatine bağlanan ebeveyn saatinin alanı
            // ham portla besleniyorsa zincir çıkışı bağlanır.
            if let Some(clock) = parent_synced_reset(
                target,
                &target_clocks,
                &cfg,
                &bindings,
                parent_clocks,
                ast,
                &self.domains,
            ) {
                let synced = clock.info.reset.synced.clone().unwrap_or_default();
                record.resets.push(ResetConn {
                    port: rst.to_string(),
                    value: synced.clone(),
                    chain: Some(Chain {
                        clock: clock.name.clone(),
                        id: reset_sync::clock_identity(&self.domains, parent_clocks, &clock.name),
                        raw: clock
                            .raw_reset
                            .as_ref()
                            .map_or_else(String::new, |r| r.name.clone()),
                        sync: cfg.sync,
                        polarity: cfg.polarity,
                    }),
                });
                conns.push((rst.to_string(), synced));
                continue;
            }
            record.resets.push(ResetConn {
                port: rst.to_string(),
                value: rst.to_string(),
                chain: None,
            });
            if !parent_resets.iter().any(|c| c.port_name() == rst) {
                self.error(
                    ErrorCode::E4011,
                    lstr!(
                        en: "instance '{shown}' needs the reset port '{rst}' but module '{}' has no clock domain with that reset", parent.name.text;
                        tr: "'{shown}' örneği '{rst}' reset portunu ister ama '{}' modülünün o reset'e sahip bir saat alanı yok", parent.name.text
                    ),
                    span,
                    &lstr!(
                        en: "give the parent module a clock port in the same domain";
                        tr: "üst modüle aynı alanda bir saat portu verin"
                    ),
                );
            }
            conns.push((rst.to_string(), rst.to_string()));
        }
        // Çocuğun ham reset portları, SV port sırasıyla (otomatiklerden sonra).
        let is_raw = |p: &Port| crate::reset_sync::is_raw_reset(ast, p);
        for p in target.ports.iter().filter(|p| is_raw(p)) {
            let value = self.input_binding(&shown, p, &bindings, Sig::BIT, span);
            conns.push((p.name.text.clone(), value));
        }
        for p in target.ports.iter().filter(|p| !is_clock(p) && !is_raw(p)) {
            let Some(sig) = self.port_sig(p) else {
                continue;
            };
            let value = match p.direction {
                PortDir::In => self.input_binding(&shown, p, &bindings, sig, span),
                PortDir::Out => self.output_binding(&name, &shown, p, &bindings, span),
                PortDir::InOut | PortDir::OpenDrain => {
                    self.bidir_binding(&shown, p, &bindings, span)
                }
            };
            conns.push((p.name.text.clone(), value));
        }
        self.child_resets.push(record);
        Some(format_instance(&info.module, &name, &conns))
    }

    /// Saat bağlamasının kaynak biçimi (`b_clk`, `p.c0`) — tanı metni.
    fn clock_source_text(&self, e: Idx<Expr>) -> String {
        if let ExprKind::Field { base, field } = &self.ast.exprs[e].kind {
            return match crate::path_single(self.ast, *base) {
                Some(inst) => format!("{inst}.{}", field.text),
                None => field.text.clone(),
            };
        }
        crate::path_single(self.ast, e).unwrap_or("?").to_string()
    }

    /// Çocuğun saatine bağlanan ebeveyn ifadesinin saat kimliği (ADR-0150
    /// Karar 1-2): ebeveynin saat portu ya da bir örneğin saat çıkışı
    /// (`p.c0`). Çıkışın anotasyonu bildirilmiş bir alansa o alan, örneğin
    /// bir giriş saatini anıyorsa (`@refclk`, saat tamponu) o girişe
    /// bağlanan saatin kimliği. Anotasyonsuz ya da bağlanmamış sembolik
    /// alanlı çıkış örnek başına kendi alanıdır, hiçbir ebeveyn saat
    /// portunun alanı değildir: `None` (çözülemeyen ifade gibi).
    fn parent_clock_id(
        &self,
        parent: &ModuleDecl,
        parent_clocks: &[ClockPort],
        e: Idx<Expr>,
        depth: usize,
    ) -> Option<ClockId> {
        let ast = self.ast;
        if let Some(name) = crate::path_single(ast, e) {
            return parent_clocks
                .iter()
                .any(|c| c.name == name)
                .then(|| reset_sync::clock_identity(&self.domains, parent_clocks, name));
        }
        let ExprKind::Field { base, field } = &ast.exprs[e].kind else {
            return None;
        };
        let inst_name = crate::path_single(ast, *base)?;
        let inst = parent.body.iter().find_map(|&s| {
            if let StmtKind::Instance(i) = &ast.stmts[s].kind {
                (i.name.text == inst_name).then_some(i)
            } else {
                None
            }
        })?;
        self.instance_clock_id(parent, parent_clocks, inst, &field.text, depth)
    }

    /// `inst`'in `port` saat çıkışının ebeveyndeki kimliği: `parent_clock_id`
    /// kuralı (`extern` ya da Volt modülü, ADR-0150 Karar 2). Saat çıkışı
    /// olmayan port `None`.
    fn instance_clock_id(
        &self,
        parent: &ModuleDecl,
        parent_clocks: &[ClockPort],
        inst: &InstanceDecl,
        port: &str,
        depth: usize,
    ) -> Option<ClockId> {
        let target = self.inst_target_named(user_instance_target(inst)?)?;
        let port = target
            .ports()
            .iter()
            .find(|p| p.name.text == port && clock_port_dir(self.ast, p) == Some(PortDir::Out))?;
        let ann = port.domain.as_ref()?;
        if self.domains.contains_key(&ann.text) {
            return Some(ClockId::Domain(ann.text.clone()));
        }
        if depth == 8 {
            return None;
        }
        // `@refclk`: hedefin giriş saatine bağlanan ebeveyn ifadesi.
        let bound = inst
            .bindings
            .iter()
            .find(|b| b.port_name.text == ann.text)?;
        self.parent_clock_id(parent, parent_clocks, bound.value, depth + 1)
    }

    /// `extern module` bağlantıları (ADR-0071): bildirim sırasıyla, her
    /// port adıyla; dış SV modülünün arayüzü bildirilen portlardır, Volt
    /// modüllerindeki gibi alan reset'i için örtük port eklenmez.
    fn extern_conns(
        &mut self,
        (name, shown): (&str, &str),
        target: &'a ExternDecl,
        bindings: &HashMap<&str, Idx<Expr>>,
        span: Span,
    ) -> Vec<(String, String)> {
        let mut conns = Vec::new();
        for p in &target.ports {
            let Some(sig) = self.port_sig(p) else {
                continue;
            };
            let value = match p.direction {
                PortDir::In => self.input_binding(shown, p, bindings, sig, span),
                PortDir::Out => self.output_binding(name, shown, p, bindings, span),
                PortDir::InOut | PortDir::OpenDrain => self.bidir_binding(shown, p, bindings, span),
            };
            conns.push((p.name.text.clone(), value));
        }
        conns
    }

    /// Tanıdaki port adı: örnekleme literalinde yazılan (düzleştirilmiş)
    /// ad; bundle alanıysa kaynak yolu da (`'hs_ready' (bundle field
    /// 'hs.ready')`, ADR-0075) — anahtar yine düzleştirilmiş addır.
    fn port_label(&self, port: &Port) -> String {
        let shown = self.shown_name(&port.name);
        if shown == port.name.text {
            format!("'{shown}'")
        } else {
            lstr!(
                en: "'{}' (bundle field '{shown}')", port.name.text;
                tr: "'{}' (bundle alanı '{shown}')", port.name.text
            )
        }
    }

    /// Giriş bağlaması: `port: expr` → hedef imzasıyla; `port` kısayolu
    /// → aynı adlı yerel sinyal; bağlanmamış → E4011.
    fn input_binding(
        &mut self,
        inst: &str,
        port: &Port,
        bindings: &HashMap<&str, Idx<Expr>>,
        sig: Sig,
        span: Span,
    ) -> String {
        match bindings.get(port.name.text.as_str()) {
            Some(e) => {
                let array = self.port_array(port);
                self.note_packed(*e, array);
                self.emit_assigned(*e, Some(sig))
            }
            None => {
                let label = self.port_label(port);
                self.error(
                    ErrorCode::E4011,
                    lstr!(
                        en: "input port {label} of instance '{inst}' is not bound";
                        tr: "'{inst}' örneğinin {label} giriş portu bağlanmamış"
                    ),
                    span,
                    &lstr!(
                        en: "bind every input: {inst} = Module {{ {}: value, ... }}", port.name.text;
                        tr: "her girişi bağlayın: {inst} = Modul {{ {}: değer, ... }}", port.name.text
                    ),
                );
                "1'b0".to_string()
            }
        }
    }

    /// Çift yönlü port (ADR-0051) üst modülün bir `wire`ına ya da kendi
    /// çift yönlü portuna ADIYLA bağlanır (net paylaşımı); ifade ya da
    /// bağlanmamış port E4011.
    fn bidir_binding(
        &mut self,
        inst: &str,
        port: &Port,
        bindings: &HashMap<&str, Idx<Expr>>,
        span: Span,
    ) -> String {
        let simple = match bindings.get(port.name.text.as_str()) {
            Some(e) => crate::path_single(self.ast, *e).map(str::to_owned),
            None => None,
        };
        match simple {
            Some(wire) => wire,
            None => {
                let label = self.port_label(port);
                self.error(
                    ErrorCode::E4011,
                    lstr!(
                        en: "{} port {label} of instance '{inst}' must be bound to a wire or a bidirectional port of this module", port.direction.keyword();
                        tr: "'{inst}' örneğinin {} portu {label} bu modülün bir wire'ına ya da çift yönlü portuna bağlanmalı", port.direction.keyword()
                    ),
                    span,
                    &lstr!(
                        en: "declare wire {}_bus : <type> and bind {}: {}_bus — the line is shared, not computed", port.name.text, port.name.text, port.name.text;
                        tr: "wire {}_bus : <tip> bildirip {}: {}_bus bağlayın — hat paylaşılır, hesaplanmaz", port.name.text, port.name.text, port.name.text
                    ),
                );
                "1'bz".to_string()
            }
        }
    }

    /// Çıkış portu ön bildirilen tele bağlanır; literalde çıkışa değer
    /// yazmak E4011 (çıkış `f.port` ile okunur). `shown` tanıdaki ad.
    fn output_binding(
        &mut self,
        inst: &str,
        shown: &str,
        port: &Port,
        bindings: &HashMap<&str, Idx<Expr>>,
        span: Span,
    ) -> String {
        if bindings.contains_key(port.name.text.as_str()) {
            let label = self.port_label(port);
            self.error(
                ErrorCode::E4011,
                lstr!(
                    en: "output port {label} of instance '{shown}' cannot be bound in the instance literal";
                    tr: "'{shown}' örneğinin {label} çıkış portu örnekleme literalinde bağlanamaz"
                ),
                span,
                &lstr!(
                    en: "read it as {shown}.{} instead", port.name.text;
                    tr: "bunun yerine {shown}.{} olarak okuyun", port.name.text
                ),
            );
        }
        format!("{inst}_{}", port.name.text)
    }
}

/// Yerleşik primitif olmayan, tek segmentli hedef modül adı.
pub(crate) fn user_instance_target(inst: &InstanceDecl) -> Option<&str> {
    let [seg] = inst.module_path.segments.as_slice() else {
        return None;
    };
    (BuiltinPrim::from_name(&seg.text).is_none()).then_some(seg.text.as_str())
}

/// `Mod f (\n        .clk   (clk),\n        ...\n    );` — port adları hizalı.
fn format_instance(module: &str, name: &str, conns: &[(String, String)]) -> String {
    let w = conns.iter().map(|(p, _)| p.len()).max().unwrap_or(0);
    let lines: Vec<String> = conns
        .iter()
        .map(|(p, v)| format!("        .{p:<w$}({v})"))
        .collect();
    format!("    {module} {name} (\n{}\n    );", lines.join(",\n"))
}

/// Çocuğun otomatik reset portuna bağlanacak ebeveyn zinciri (ADR-0065
/// §1, §5.2; ADR-0152 C1): o porta bağlı çocuk saatlerinden biri, reset'i
/// ham portla beslenen ve aynı polariteli bir ebeveyn saatine bağlıysa,
/// o ebeveyn saati (zincir çıkışı `info.reset.synced`'dedir). Aday,
/// reset'li flop'larının saatidir: alanında reset örnekleyen bir saat
/// (`reset_sync::samples_reset`) olan saatler kalır, saat kimliği alandır
/// (ADR-0150 Karar 1). Extern'e ya da reset'siz yerleşik porta giden ya da
/// hiç kullanılmayan saatin alanı elenir. Hiçbiri kalmazsa (flop'suz
/// çocuk) bütün adaylara bakılır.
fn parent_synced_reset<'p>(
    target: &ModuleDecl,
    target_clocks: &[ClockPort],
    cfg: &crate::ResetCfg,
    bindings: &HashMap<&str, Idx<Expr>>,
    parent_clocks: &'p [ClockPort],
    ast: &volt_ast::SourceFile,
    domains: &HashMap<String, crate::DomainInfo>,
) -> Option<&'p ClockPort> {
    let candidates: Vec<&ClockPort> = target_clocks
        .iter()
        .filter(|c| !c.info.reset.is_none() && c.info.reset.synced.is_none())
        .filter(|c| c.info.reset.port_name() == cfg.port_name())
        .collect();
    let identity = |c: &ClockPort| reset_sync::clock_identity(domains, target_clocks, &c.name);
    let sampling: Vec<ClockId> = candidates
        .iter()
        .filter(|c| reset_sync::samples_reset(ast, target, &c.name))
        .map(|c| identity(c))
        .collect();
    candidates
        .into_iter()
        .filter(|c| sampling.is_empty() || sampling.contains(&identity(c)))
        .find_map(|c| {
            let parent_name = crate::path_single(ast, *bindings.get(c.name.as_str())?)?;
            let parent = parent_clocks.iter().find(|p| p.name == parent_name)?;
            let reset = &parent.info.reset;
            (reset.polarity == cfg.polarity && reset.synced.is_some()).then_some(parent)
        })
}
