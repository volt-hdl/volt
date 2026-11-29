//! Domain tablosu (§1): `domain` bildirimleri, anotasyonsuz clock
//! portunun örtük alanı (K2) ve bütün kuralların paylaştığı sorgular.

use volt_ast::{ClockEdge, Expr, Idx, ItemKind, Name, Port, ResetPolarity, ResetSpec, ResetSync};
use volt_diagnostics::lstr;
use volt_span::Span;

use super::{ClockSpec, DomainId, DomainInfo, DomainSource, Inferencer};
use crate::port_class::DefTypes;
use crate::resolve::{BuiltinKind, DefId, DefKind};

impl Inferencer<'_> {
    pub(super) fn collect_domain_decls(&mut self) {
        for &item_idx in &self.ast.items {
            let ItemKind::Domain(d) = &self.ast.items_arena[item_idx].kind else {
                continue;
            };
            let Some(&def) = self.res.decl_spans.get(&d.name.span) else {
                continue;
            };
            // Alanlar ortak okuyucudan (#420, ADR-0140). Yazılmamış reset
            // `none` sayılır (#422'nin bulgusu; bu tablonun kendi kuralı).
            let clock = ClockSpec {
                edge: d.clock_edge().unwrap_or(ClockEdge::Posedge),
            };
            let reset = d.reset().map_or(
                ResetSpec {
                    sync: ResetSync::None,
                    polarity: ResetPolarity::ActiveHigh,
                },
                |(spec, _)| spec,
            );
            let (trust, trust_span) = d.trust_level().unzip();
            let id = self.domains.len() as u32;
            self.domains.push(DomainInfo {
                name: d.name.text.clone(),
                clock,
                reset,
                span: d.name.span,
                source: DomainSource::Decl(def),
                trust,
                trust_span,
            });
            self.by_decl.insert(def, id);
        }
    }

    /// Anotasyonsuz clock portuna örtük domain açar (K2).
    pub(super) fn implicit_clock_domain(&mut self, port_def: DefId, name: &str, span: Span) -> u32 {
        if let Some(&id) = self.by_clock_port.get(&port_def) {
            return id;
        }
        let id = self.domains.len() as u32;
        self.domains.push(DomainInfo {
            name: name.to_string(),
            clock: ClockSpec {
                edge: ClockEdge::Posedge,
            },
            reset: ResetSpec {
                sync: ResetSync::None,
                polarity: ResetPolarity::ActiveHigh,
            },
            span,
            source: DomainSource::ClockPort(port_def),
            trust: None,
            trust_span: None,
        });
        self.by_clock_port.insert(port_def, id);
        id
    }

    /// Örneğin saat çıkışına yeni alan açar (ADR-0150 kural 1, #208): adı
    /// `örnek.port` (`p.c0`), tanım satırı örneğin adı. Kenar K2'deki gibi
    /// posedge; reset'i ve güven seviyesi yok (örtük saat alanı gibi).
    pub(super) fn instance_clock_domain(
        &mut self,
        inst: &Name,
        inst_def: DefId,
        port: &str,
    ) -> u32 {
        let id = self.domains.len() as u32;
        self.domains.push(DomainInfo {
            name: format!("{}.{port}", inst.text),
            clock: ClockSpec {
                edge: ClockEdge::Posedge,
            },
            reset: ResetSpec {
                sync: ResetSync::None,
                polarity: ResetPolarity::ActiveHigh,
            },
            span: inst.span,
            source: DomainSource::InstanceClock(inst_def),
            trust: None,
            trust_span: None,
        });
        id
    }

    /// Örnek saati alanının hedef modülü ve portu: `p.c0` → (`Pll2`, `c0`).
    fn instance_clock_origin(&self, d: DomainId) -> Option<(String, String)> {
        let DomainId::Explicit(id) = self.resolve_dom(d) else {
            return None;
        };
        let info = &self.domains[id as usize];
        let DomainSource::InstanceClock(inst) = info.source else {
            return None;
        };
        let target = self.res.instance_module.get(&inst)?;
        let module = self.res.defs[target.0 as usize].name.clone();
        let (_, port) = info.name.rsplit_once('.')?;
        Some((module, port.to_string()))
    }

    /// E3001 help'i, hedef alan bir örneğin saat çıkışıyken (ADR-0150):
    /// bu modülde o saate `sync()` yazılamaz (`sync(x, p.c0)` E0003).
    /// Ya kesişme saat portu o çıkışa bağlı bir alt modülde senkronize
    /// edilir ya da çıkışa bildirilmiş bir alan verilir. `d` bir örneğin
    /// saat çıkışı değilse `None` (olağan `sync()` help'i geçerli).
    pub(super) fn instance_clock_help(&self, d: DomainId) -> Option<String> {
        let (module, port) = self.instance_clock_origin(d)?;
        let shown = self.display(d);
        Some(lstr!(
            en: "sync() cannot name {shown} in this module: if the two clocks are unrelated, \
                 write the crossing in a child module whose clock port is bound to {shown} \
                 (in dst_clk : clock, then sync(<signal>, dst_clk) inside it); if the output is \
                 a known clock, declare its domain in '{module}' (out {port} : clock @<Domain>) \
                 and use that domain";
            tr: "sync() bu modülde {shown} saatini adlandıramaz: iki saat ilişkisizse kesişmeyi \
                 saat portu {shown} saatine bağlı bir alt modülde yazın (in dst_clk : clock, \
                 sonra onun içinde sync(<sinyal>, dst_clk)); çıkış bilinen bir saatse alanını \
                 '{module}' içinde bildirin (out {port} : clock @<Alan>) ve o alanı kullanın"
        ))
    }

    /// `sync()` help'inin hedef alanı: `prefer`, o bir örneğin saat
    /// çıkışıysa öteki alan (bu modülde örnek saatine senkronize edilemez,
    /// ADR-0150); ikisi de örnek saatiyse `Err(help)` (alt modül ya da alan
    /// bildirimi).
    pub(super) fn sync_target(&self, prefer: u32, other: u32) -> Result<u32, String> {
        match self.instance_clock_help(DomainId::Explicit(prefer)) {
            None => Ok(prefer),
            Some(_)
                if self
                    .instance_clock_origin(DomainId::Explicit(other))
                    .is_none() =>
            {
                Ok(other)
            }
            Some(help) => Err(help),
        }
    }

    /// E3001 help'i, bir saat başka bir saate atanırken ve biri bir örneğin
    /// saat çıkışıyken (ADR-0150, PLL saatini üstten dışarı vermek): saat
    /// veri değildir, `sync()` değil alan bildirimi önerilir. `dst` atanan
    /// portun adı.
    pub(super) fn clock_output_help(&self, d: DomainId, s: DomainId, dst: &str) -> Option<String> {
        let (module, port) = [s, d]
            .into_iter()
            .find_map(|x| self.instance_clock_origin(x))?;
        Some(lstr!(
            en: "a clock output carries the domain of its clock: declare the clock output of \
                 '{module}' with a domain (out {port} : clock @<Domain>, and a 'domain <Domain>' \
                 item) and give '{dst}' the same domain (out {dst} : clock @<Domain>)";
            tr: "saat çıkışı taşıdığı saatin alanındadır: '{module}' modülünün saat çıkışını bir \
                 alanla bildirin (out {port} : clock @<Alan> ve bir 'domain <Alan>' bildirimi) \
                 ve '{dst}' portuna aynı alanı verin (out {dst} : clock @<Alan>)"
        ))
    }

    pub(super) fn domain_name(&self, id: u32) -> &str {
        &self.domains[id as usize].name
    }

    pub(super) fn domain_span(&self, id: u32) -> Span {
        self.domains[id as usize].span
    }

    /// Domain tanım satırına bağlanan ikincil etiket (E3001/E3011/E3012).
    pub(super) fn defined_here(&self, id: u32) -> String {
        lstr!(
            en: "@{} defined here", self.domain_name(id);
            tr: "@{} burada tanımlı", self.domain_name(id)
        )
    }

    pub(super) fn display(&self, d: DomainId) -> String {
        match self.resolve_dom(d) {
            DomainId::Explicit(id) => format!("@{}", self.domain_name(id)),
            DomainId::Timeless => lstr!(en: "clockless (constant)"; tr: "saatsiz (sabit)"),
            DomainId::Unresolved(_) => lstr!(en: "<unresolved>"; tr: "<belirsiz>"),
            DomainId::Error => lstr!(en: "<error>"; tr: "<hata>"),
        }
    }

    pub(super) fn is_clock_def(&self, def: DefId) -> bool {
        DefTypes::of(self.tyck).is_clock(def)
    }

    /// Port clock tipinde mi (modül, extern ve örnekleme hedefi ortak).
    pub(super) fn is_clock_port(&self, port: &Port) -> bool {
        DefTypes::of(self.tyck).is_clock_port(self.res, port)
    }

    pub(super) fn decl_def(&self, name: &Name) -> Option<DefId> {
        self.res.decl_spans.get(&name.span).copied()
    }

    pub(super) fn use_def(&self, span: Span) -> Option<DefId> {
        self.res.use_spans.get(&span).copied()
    }

    pub(super) fn def_domain(&mut self, def: DefId) -> DomainId {
        if let Some(&d) = self.signal_domains.get(&def) {
            return d;
        }
        // Sabitler, enum varyantları, generic'ler, döngü değişkenleri:
        // saatten bağımsız.
        DomainId::Timeless
    }

    pub(super) fn builtin_of(&self, callee: Idx<Expr>) -> Option<BuiltinKind> {
        let def = self.res.resolutions.get(&callee)?;
        if let DefKind::Builtin(kind) = self.res.def_kind(*def) {
            Some(kind)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use volt_ast::{ClockEdge, ResetPolarity, ResetSync, TrustLevel};

    use super::super::testutil::{inferred, with_inferencer, TWO_DOMAINS};
    use super::super::{DomainId, DomainSource};

    #[test]
    fn domain_declaration_fields_are_collected() {
        let r = inferred(
            "domain D { clock = negedge, reset = async active_low, trust_level = secret }\n\
             module M {\n    in clk : clock @D\n}\n",
        );
        let d = &r.dom.domains[0];
        assert_eq!(d.name, "D");
        assert_eq!(d.clock.edge, ClockEdge::Negedge);
        assert_eq!(d.reset.sync, ResetSync::Async);
        assert_eq!(d.reset.polarity, ResetPolarity::ActiveLow);
        assert_eq!(d.trust, Some(TrustLevel::Secret));
        assert!(d.trust_span.is_some());
    }

    #[test]
    fn unannotated_clock_port_opens_one_implicit_domain() {
        let r = inferred("module M {\n    in clk : clock\n    in a : u8\n    in b : u8\n}\n");
        assert_eq!(r.dom.domains.len(), 1);
        let d = &r.dom.domains[0];
        assert_eq!(d.name, "clk");
        assert!(matches!(d.source, DomainSource::ClockPort(_)));
        assert_eq!(d.trust, None);
        assert_eq!(r.domain_of("a"), r.domain_of("b"));
    }

    #[test]
    fn display_names_every_kind_of_domain() {
        with_inferencer(TWO_DOMAINS, |inf| {
            assert_eq!(inf.display(DomainId::Explicit(1)), "@Slow");
            assert!(inf.defined_here(0).contains("@Fast"));
            let timeless = inf.display(DomainId::Timeless);
            let error = inf.display(DomainId::Error);
            let var = inf.fresh_var();
            let unresolved = inf.display(var);
            assert!(!timeless.starts_with('@') && !timeless.is_empty());
            assert_ne!(timeless, error);
            assert_ne!(error, unresolved);
        });
    }

    #[test]
    fn display_follows_variable_bindings() {
        with_inferencer(TWO_DOMAINS, |inf| {
            let v = inf.fresh_var();
            inf.bind_if_var(v, DomainId::Explicit(0));
            assert_eq!(inf.display(v), "@Fast");
        });
    }
}
