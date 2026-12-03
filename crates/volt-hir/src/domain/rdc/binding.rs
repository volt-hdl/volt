//! Ham reset portu → alan bağlaması (ADR-0065 §1 bağlama tablosu):
//! birden çok ham portta anotasyon zorunluluğu (E3010, reset biçimi),
//! port/alan reset türü uyumu (E3003) ve otomatik port adı çakışması
//! (E3003).

use volt_ast::{ItemKind, ResetSpec, SourceFile};
use volt_diagnostics::{
    lstr, Applicability, Diagnostic, ErrorCode, LabeledSpan, NoteKind, Suggestion,
};
use volt_span::Span;

use super::facts::{
    auto_port_name, feeds_of, spec_text, spec_words, ClockFact, ModuleFacts, RawFact,
};
use super::Rdc;

impl<'a> Rdc<'a> {
    /// Bağlama kurallarını denetler; saat başına besleyen ham portu döner.
    pub(super) fn check_raw_bindings(&mut self, m: usize) -> Vec<Option<usize>> {
        let facts = self.facts;
        let module = &facts.modules[m];
        let feeds = feeds_of(module);
        if module.raws.len() > 1 {
            for raw in module.raws.iter().filter(|r| r.ann.is_none()) {
                self.err_ambiguous_raw(module, raw);
            }
        }
        for (ri, raw) in module.raws.iter().enumerate() {
            self.check_raw_kind(module, &feeds, ri, raw);
        }
        self.check_name_clash(module, &feeds);
        feeds
    }

    /// Ham portun türü beslediği her alanın etkin reset'iyle aynı olmalı.
    /// Tür yazılmamışsa ilk beslenen alanınki geçerlidir; ikinci alan
    /// farklıysa yine E3003 (zincirin etkinleşme polaritesi tek olmalı).
    fn check_raw_kind(
        &mut self,
        module: &ModuleFacts<'a>,
        feeds: &[Option<usize>],
        ri: usize,
        raw: &RawFact,
    ) {
        let fed: Vec<&ClockFact> = module
            .clocks
            .iter()
            .zip(feeds)
            .filter(|(_, f)| **f == Some(ri))
            .map(|(c, _)| c)
            .collect();
        let Some(expected) = raw.spec.or_else(|| fed.first().and_then(|c| c.reset)) else {
            return;
        };
        let mut reported = Vec::new();
        for clock in fed {
            let Some(actual) = clock.reset else { continue };
            if actual != expected && !reported.contains(&clock.reset_span) {
                reported.push(clock.reset_span);
                self.err_kind_mismatch(module, raw, expected, clock, actual);
            }
        }
    }

    /// Beslenmeyen alanlar otomatik port alır; ham port o adı taşıyamaz.
    fn check_name_clash(&mut self, module: &ModuleFacts, feeds: &[Option<usize>]) {
        for raw in &module.raws {
            let clash = module
                .clocks
                .iter()
                .zip(feeds)
                .find(|(c, f)| {
                    f.is_none()
                        && c.reset
                            .is_some_and(|s| auto_port_name(s) == raw.port.name.text)
                })
                .map(|(c, _)| c);
            if let Some(clock) = clash {
                self.err_name_clash(raw, clock);
            }
        }
    }

    /// E3010 (reset biçimi) — birden çok ham portta anotasyonsuz olan.
    fn err_ambiguous_raw(&mut self, module: &ModuleFacts, raw: &RawFact) {
        let name = &raw.port.name.text;
        let mut diag = Diagnostic::error(
            ErrorCode::E3010,
            lstr!(en: "cannot determine which clock domains the raw reset '{name}' feeds";
                  tr: "'{name}' ham reset'inin hangi saat alanlarını beslediği belirlenemiyor"),
            LabeledSpan::primary(
                raw.port.name.span,
                lstr!(en: "one of several raw reset ports, without a domain annotation";
                      tr: "birden çok ham reset portundan biri, alan anotasyonu yok"),
            ),
            lstr!(en: "annotate every raw reset port with the domain it resets: \
                       in {name} : reset @Domain";
                  tr: "her ham reset portuna sıfırladığı alanı yazın: \
                       in {name} : reset @Alan"),
        )
        .with_note(
            NoteKind::Reason,
            lstr!(en: "a single raw reset port feeds every domain of the module; with more \
                       than one, each must name its domain";
                  tr: "tek ham reset portu modülün bütün alanlarını besler; birden çok \
                       olduğunda her biri alanını belirtmelidir"),
        );
        for other in module.raws.iter().filter(|r| r.def != raw.def) {
            diag = diag.with_secondary(
                other.port.name.span,
                lstr!(en: "another raw reset port"; tr: "diğer ham reset portu"),
            );
        }
        self.diagnostics.push(diag);
    }

    /// E3003 (tür biçimi) — ham port türü beslediği alanınkinden farklı.
    fn err_kind_mismatch(
        &mut self,
        module: &ModuleFacts<'a>,
        raw: &RawFact,
        expected: ResetSpec,
        clock: &ClockFact,
        actual: ResetSpec,
    ) {
        let name = &raw.port.name.text;
        let (port_kind, dom_kind) = (spec_text(expected), spec_text(actual));
        let clk = &clock.port.name.text;
        let (help, fix) = match self.extern_domain_fix(module, raw, clock) {
            Some((help, fix)) => (help, Some(fix)),
            None => (
                lstr!(en: "make the port match the domain: in {name} : {dom_kind}, \
                           or annotate it with the domain it is meant for";
                      tr: "portu alanla eşleştirin: in {name} : {dom_kind} ya da \
                           port için amaçlanan alanı anotasyonla yazın"),
                None,
            ),
        };
        let mut diag = Diagnostic::error(
            ErrorCode::E3003,
            lstr!(en: "raw reset '{name}' is {port_kind} but the domain of '{clk}' expects {dom_kind}";
                  tr: "'{name}' ham reset'i {port_kind} ama '{clk}' alanı {dom_kind} bekliyor"),
            LabeledSpan::primary(
                raw.port.span,
                lstr!(en: "port reset kind: {port_kind}"; tr: "port reset türü: {port_kind}"),
            ),
            help,
        );
        if let Some(fix) = fix {
            diag = diag.with_suggestion(fix);
        }
        self.diagnostics.push(
            diag.with_secondary(
                clock.reset_span,
                lstr!(en: "domain reset: {dom_kind}"; tr: "alan reset'i: {dom_kind}"),
            )
            .with_note(
                NoteKind::Reason,
                lstr!(en: "the synchronizer asserts with the port's polarity and releases the \
                           domain's registers; the two must agree";
                      tr: "senkronizör portun polaritesiyle etkinleşir ve alanın register'larını \
                           bırakır; ikisi uyuşmalıdır"),
            ),
        );
    }

    /// #570 (ADR-0163): ham port bir extern örneğine olduğu gibi gidiyorsa
    /// türü, SystemVerilog modülünün beklediği reset'tir. Portun türünü
    /// alanınkine çevirmek extern'e başka bir reset bildirir; anlamı
    /// koruyan yol saati portun reset'iyle bir alana koymaktır. Yalnız
    /// türü yazılmış port ve alan anotasyonu olmayan saat (örtük alan,
    /// domain-inference.md K2, `posedge`) için: bildirilmiş bir alanın
    /// reset'ini değiştirmek o alanı kullanan her yeri değiştirir.
    fn extern_domain_fix(
        &self,
        module: &ModuleFacts<'a>,
        raw: &RawFact,
        clock: &ClockFact,
    ) -> Option<(String, Suggestion)> {
        let spec = raw.spec?;
        if clock.decl.is_some() || clock.port.domain.is_some() {
            return None;
        }
        let (inst, _) = *self.extern_bindings_reading(module, raw).first()?;
        let ast = self.facts.ast;
        let item =
            ast.items.iter().map(|&i| &ast.items_arena[i]).find(
                |it| matches!(&it.kind, ItemKind::Module(m) if std::ptr::eq(m, module.decl)),
            )?;
        let domain = free_domain_name(ast, &clock.port.name.text);
        let (sync, polarity) = spec_words(spec);
        let decl = format!("domain {domain} {{ clock = posedge, reset = {sync} {polarity} }}");
        let (port, clk, inst) = (&raw.port.name.text, &clock.port.name.text, &inst.name.text);
        let help = lstr!(en: "'{port}' goes to extern instance '{inst}' as it is, so keep its kind \
                              and put '{clk}' in a domain with that reset:\n    {decl}\n    \
                              in {clk} : clock @{domain}";
                         tr: "'{port}', '{inst}' extern örneğine olduğu gibi gider; türünü koruyun \
                              ve '{clk}' saatini bu reset'li bir alana koyun:\n    {decl}\n    \
                              in {clk} : clock @{domain}");
        let ty = ast.types[clock.port.ty].span;
        let after_ty = Span {
            start: ty.end,
            ..ty
        };
        // suggestion: e3003_extern_raw_reset
        let fix = Suggestion::line_above(item.span, decl, Applicability::MaybeIncorrect)
            .and_replace(after_ty, format!(" @{domain}"));
        Some((help, fix))
    }

    /// E3003 (ad biçimi) — ham port, beslenmeyen bir alanın otomatik
    /// portuyla aynı adda (SV'de iki `input` aynı adla).
    fn err_name_clash(&mut self, raw: &RawFact, clock: &ClockFact) {
        let name = &raw.port.name.text;
        let clk = &clock.port.name.text;
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E3003,
                lstr!(en: "raw reset '{name}' has the name of the automatic reset port of '{clk}'";
                      tr: "'{name}' ham reset'i '{clk}' saatinin otomatik reset portuyla aynı adda"),
                LabeledSpan::primary(
                    raw.port.name.span,
                    lstr!(en: "raw reset port"; tr: "ham reset portu"),
                ),
                lstr!(en: "remove the annotation so '{name}' feeds every domain, or rename it";
                      tr: "'{name}' bütün alanları beslesin diye anotasyonu kaldırın ya da yeniden adlandırın"),
            )
            .with_secondary(
                clock.port.name.span,
                lstr!(en: "this clock's domain is not fed by '{name}', so it gets an automatic '{name}' port";
                      tr: "bu saatin alanı '{name}' ile beslenmiyor, otomatik bir '{name}' portu alır"),
            )
            .with_note(
                NoteKind::Reason,
                lstr!(en: "the generated module would have two inputs called '{name}' — one raw, \
                           one released synchronously";
                      tr: "üretilen modülde '{name}' adlı iki giriş olurdu — biri ham, biri \
                           senkron bırakılan"),
            ),
        );
    }
}

/// Saatin adından bir alan adı (`clk` → `Clk`, `sys_clk` → `SysClk`);
/// birimde bir öğe o adı taşıyorsa sonuna 2, 3, ... eklenir.
fn free_domain_name(ast: &SourceFile, clk: &str) -> String {
    let base: String = clk
        .split('_')
        .filter_map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
        })
        .collect();
    let base = if base.is_empty() {
        "Clk".to_string()
    } else {
        base
    };
    let taken = |name: &str| {
        ast.items
            .iter()
            .any(|&i| item_name(&ast.items_arena[i].kind) == Some(name))
    };
    if !taken(&base) {
        return base;
    }
    (2..)
        .map(|k| format!("{base}{k}"))
        .find(|n| !taken(n))
        .expect("sonsuz aday dizisi")
}

fn item_name(kind: &ItemKind) -> Option<&str> {
    match kind {
        ItemKind::Module(m) => Some(&m.name.text),
        ItemKind::Extern(e) => Some(&e.name.text),
        ItemKind::Domain(d) => Some(&d.name.text),
        ItemKind::Fn(f) => Some(&f.name.text),
        ItemKind::Struct(s) => Some(&s.name.text),
        ItemKind::Enum(e) => Some(&e.name.text),
        ItemKind::Const(c) => Some(&c.name.text),
        ItemKind::TypeAlias(t) => Some(&t.name.text),
        ItemKind::Test(_) | ItemKind::Error => None,
    }
}
