//! Tek otomatik reset portunun birden çok saatte paylaşımı (ADR-0065):
//! R5 (async, E3003), R5' (sync, W3010) ve birim kökünde senkron
//! bırakma varsayımı (R1, W3009). Saat kimliği alandır; örnek çıkışı
//! saatleri sayılır, yalnız atanan saat çıkış portu sayılmaz (ADR-0150,
//! `facts::reset_samplers`).

use volt_ast::{ModuleDecl, ResetSpec, ResetSync};
use volt_diagnostics::{
    lstr, Applicability, Diagnostic, ErrorCode, LabeledSpan, NoteKind, Suggestion,
};

use super::facts::{auto_port_name, spec_text, ClockFact, ModuleFacts, Sampler};
use super::Rdc;

impl Rdc<'_> {
    /// Otomatik port adına göre gruplanan, reset örnekleyen saatler
    /// (`reset_samplers`: alan başına bir üye); iki ya da daha çok saatli
    /// grup paylaşımdır. Grubun bütün saatleri özeti kullanılan tek bir
    /// çocuğun örnekleyicileriyse paylaşım o çocukta bildirilmiştir
    /// (ADR-0158). E3003 üretildiyse `true` (kök uyarısı gereksizleşir).
    pub(super) fn check_shared_ports(&mut self, m: usize) -> bool {
        let facts = self.facts;
        let module = &facts.modules[m];
        let samplers = &facts.samplers[m];
        let mut groups: Vec<(&'static str, Vec<Sampler>)> = Vec::new();
        for clock in &samplers.members {
            let name = auto_port_name(clock.reset);
            match groups.iter_mut().find(|(n, _)| *n == name) {
                Some((_, members)) => members.push(clock.clone()),
                None => groups.push((name, vec![clock.clone()])),
            }
        }
        let in_one_child = |port: &str, members: &[Sampler]| {
            samplers.covered.iter().any(|child| {
                members
                    .iter()
                    .all(|s| child.iter().any(|(p, k)| *p == port && *k == s.key))
            })
        };
        let mut error = false;
        for (port, members) in groups
            .iter()
            .filter(|(p, g)| g.len() > 1 && !in_one_child(p, g))
        {
            let async_member = members.iter().find(|c| c.reset.sync == ResetSync::Async);
            match async_member {
                Some(first) => {
                    error = true;
                    self.err_shared_async(module.decl, port, first.reset, members);
                }
                None => self.warn_shared_sync(module.decl, port, members),
            }
        }
        error
    }

    /// W3009 — birim kökünde async alanın otomatik portu: bırakmanın
    /// senkron geldiği dış dünyaya bırakılmış bir varsayım. Modül başına bir kez.
    pub(super) fn check_root_contract(&mut self, m: usize, feeds: &[Option<usize>]) {
        let facts = self.facts;
        let module = &facts.modules[m];
        if !module.is_root {
            return;
        }
        let clock = module.clocks.iter().zip(feeds).find(|(c, f)| {
            f.is_none() && c.used && c.reset.is_some_and(|s| s.sync == ResetSync::Async)
        });
        if let Some((clock, _)) = clock {
            self.warn_root_contract(module, clock);
        }
    }

    /// E3003 (ana biçim, R5).
    fn err_shared_async(
        &mut self,
        decl: &ModuleDecl,
        port: &str,
        spec: ResetSpec,
        members: &[Sampler],
    ) {
        let names = quoted(members);
        let n = members.len();
        let first = &members[0];
        let (help, fix) = shared_fix(decl, port, spec, members);
        let mut diag = Diagnostic::error(
            ErrorCode::E3003,
            lstr!(en: "asynchronous reset '{port}' is shared by {n} clock domains without synchronization";
                  tr: "'{port}' asenkron reset'i {n} saat alanınca senkronizasyonsuz paylaşılıyor"),
            LabeledSpan::primary(
                first.span,
                lstr!(en: "'{port}' can be released synchronously to at most one of {names}";
                      tr: "'{port}' en fazla birine senkron bırakılabilir: {names}"),
            ),
            help,
        );
        if let Some(fix) = fix {
            diag = diag.with_suggestion(fix);
        }
        diag = with_reset_labels(diag, port, members);
        diag = diag.with_note(
            NoteKind::Reason,
            lstr!(en: "a reset release that is synchronous to one clock is asynchronous to the \
                           other; registers of the second domain can leave reset in different \
                           cycles or go metastable (recovery/removal violation)";
                      tr: "bir saate senkron reset bırakması diğerine asenkrondur; ikinci alanın \
                           register'ları reset'ten farklı çevrimlerde çıkabilir ya da metastabil \
                           olabilir (recovery/removal ihlali)"),
        );
        self.diagnostics.push(diag);
    }

    /// W3010 (R5') — senkron reset paylaşımı; modül başına port başına bir kez.
    fn warn_shared_sync(&mut self, decl: &ModuleDecl, port: &str, members: &[Sampler]) {
        let names = quoted(members);
        let first = &members[0];
        let spec = first.reset;
        let (help, fix) = shared_fix(decl, port, spec, members);
        let mut diag = Diagnostic::warning(
            ErrorCode::W3010,
            lstr!(en: "reset '{port}' is shared by {} clocks ({names}), so it cannot be released in step with all of them", members.len();
                  tr: "'{port}' reset'i {} saat tarafından paylaşılıyor ({names}); bırakması hepsiyle aynı adımda olamaz", members.len()),
            LabeledSpan::primary(
                first.span,
                lstr!(en: "'{port}' is released synchronously to at most one of {names}";
                      tr: "'{port}' en fazla birine senkron bırakılır: {names}"),
            ),
            help,
        );
        if let Some(fix) = fix {
            diag = diag.with_suggestion(fix);
        }
        diag = with_reset_labels(diag, port, members);
        diag = diag.with_note(
            NoteKind::Reason,
            lstr!(en: "every flip-flop samples a synchronous reset like data; the release edge of \
                       one clock is asynchronous to the other";
                  tr: "her flip-flop senkron reset'i veri gibi örnekler; bir saatin bırakma kenarı \
                       diğerine asenkrondur"),
        );
        self.diagnostics.push(diag);
    }

    /// W3009 (R1, birim kökü).
    fn warn_root_contract(&mut self, module: &ModuleFacts, clock: &ClockFact) {
        let spec = clock.reset.unwrap_or(super::facts::DEFAULT_RESET);
        let port = auto_port_name(spec);
        let (clk, top) = (&clock.port.name.text, &module.decl.name.text);
        let mut diag = Diagnostic::warning(
            ErrorCode::W3009,
            lstr!(en: "asynchronous reset '{port}' is assumed to be released synchronously to '{clk}'";
                  tr: "'{port}' asenkron reset'inin '{clk}' saatine senkron bırakıldığı varsayılıyor"),
            LabeledSpan::primary(
                clock.port.name.span,
                lstr!(en: "'{port}' must be released synchronously to this clock";
                      tr: "'{port}' bu saate senkron bırakılmalı"),
            ),
            lstr!(en: "if '{port}' comes from a pad or a power-on reset, declare it as raw and the \
                       compiler adds the synchronizer:\n    in {port} : {}", spec_text(spec);
                  tr: "'{port}' bir pad'den ya da güç açılış reset'inden geliyorsa ham port olarak \
                       bildirin, derleyici senkronizörü ekler:\n    in {port} : {}", spec_text(spec)),
        )
        .with_secondary(
            clock.reset_span,
            lstr!(en: "asynchronous reset → port '{port}'"; tr: "asenkron reset → '{port}' portu"),
        )
        .with_note(
            NoteKind::Reason,
            lstr!(en: "'{top}' is not instantiated in this unit, so nothing in Volt synchronizes its \
                       reset release";
                  tr: "'{top}' bu birimde örneklenmiyor; reset bırakmasını Volt'ta hiçbir şey \
                       senkronlamıyor"),
        );
        // suggestion: w3009_root_async_reset
        diag = diag.with_suggestion(raw_port_fix(module.decl, port, spec));
        self.diagnostics.push(diag);
    }
}

/// E3003/W3010 ortak help'i: ham portu açıkça al.
fn raw_port_help(port: &str, spec: ResetSpec) -> String {
    let decl = spec_text(spec);
    lstr!(en: "declare the reset as a raw input port; the compiler then adds a reset \
               synchronizer for each clock:\n    in {port} : {decl}";
          tr: "reset'i ham giriş portu olarak bildirin; derleyici her saat için bir reset \
               senkronizörü ekler:\n    in {port} : {decl}")
}

/// E3003/W3010 help'i ve önerisi. Paylaşan saatlerden biri bir örneğin
/// saat çıkışıysa (`p.c0`, ADR-0150) ya da bir çocuğun içindeki saatse
/// (`w.p.c0`, ADR-0158) bu modül o saate reset senkronizörü koyamaz: ham
/// port önerisi uygulanınca o saatle çalışan çocuğun otomatik reset'i
/// bağlanamaz (E4011). O zaman öneri yoktur; help her böyle saat için bir
/// çocuğa ham reset'i verir, senkronizörü o çocuk kendi saatinde ekler
/// (#515). Bir saatte birden çok çocuk varsa onları ham reset'i alan tek
/// bir modülün çocukları yapar: iki çocuk aynı saatte senkronlarsa R6.
fn shared_fix(
    decl: &ModuleDecl,
    port: &str,
    spec: ResetSpec,
    members: &[Sampler],
) -> (String, Option<Suggestion>) {
    let clocks = inner_clocks(members);
    if clocks.is_empty() {
        // suggestion: e3003_shared_async_reset, w3010_shared_sync_reset
        let fix = raw_port_fix(decl, port, spec);
        return (raw_port_help(port, spec), Some(fix));
    }
    let kind = spec_text(spec);
    let help = match clocks.as_slice() {
        [one] => one_clock_help(port, &kind, one),
        many => many_clocks_help(port, &kind, many),
    };
    (help, None)
}

/// Bir iç saat ağı ve onunla çalışan çocuklar: ağa giden yoldaki
/// modüller (`prefix`, bu modülün çocuğundan başlar), ağın o modüldeki
/// adı ve ağa bağlı örnekler.
struct InnerClock<'a> {
    prefix: &'a [(String, String)],
    net: &'a str,
    children: Vec<&'a (String, String)>,
}

impl InnerClock<'_> {
    /// Tanıdaki ad: yol ve ağ (`w.p.c0`).
    fn name(&self) -> String {
        let mut name = path_of(self.prefix);
        if !name.is_empty() {
            name.push('.');
        }
        name.push_str(self.net);
        name
    }
}

/// İç saat üyelerinin çocukları, ağa göre gruplanmış (üye sırasıyla).
/// Bir saat portunun üyesine katılan (aynı alandaki) iç saat sayılmaz:
/// help ve öneri o portun alanı içindir.
fn inner_clocks(members: &[Sampler]) -> Vec<InnerClock<'_>> {
    let mut clocks: Vec<InnerClock> = Vec::new();
    let inner = members.iter().filter(|m| m.port.is_none());
    for reach in inner.flat_map(|m| &m.reach) {
        let Some((child, prefix)) = reach.route.split_last() else {
            continue;
        };
        let net = reach.net.as_str();
        match clocks
            .iter_mut()
            .find(|c| c.prefix == prefix && c.net == net)
        {
            Some(c) => {
                if !c.children.contains(&child) {
                    c.children.push(child);
                }
            }
            None => clocks.push(InnerClock {
                prefix,
                net,
                children: vec![child],
            }),
        }
    }
    clocks
}

/// Tek iç saat: tek çocuk ve tek seviye (örnek çıkışı) ya da yol
/// (ADR-0158) önceki metinle; birden çok çocuk tek modülde toplanır.
fn one_clock_help(port: &str, kind: &str, clock: &InnerClock) -> String {
    let clk = clock.name();
    if let [child] = clock.children.as_slice() {
        if clock.prefix.is_empty() {
            let inst = &child.0;
            return lstr!(
                en: "'{clk}' is the clock of an instance output, so this module cannot add a reset \
                     synchronizer for it: declare the reset as a raw input port here (in {port} : {kind}), \
                     give the child clocked by '{clk}' (instance '{inst}') a raw reset port of the same \
                     kind and bind it ({port}: {port}); that child adds the synchronizer on its own clock \
                     (one such child per clock)";
                tr: "'{clk}' bir örnek çıkışının saatidir, bu modül ona reset senkronizörü ekleyemez: \
                     reset'i burada ham giriş portu olarak bildirin (in {port} : {kind}), '{clk}' saatiyle \
                     çalışan çocuğa ('{inst}' örneği) aynı türde bir ham reset portu verip bağlayın \
                     ({port}: {port}); senkronizörü o çocuk kendi saatinde ekler (her saat için bir \
                     böyle çocuk)"
            );
        }
        let mut route = clock.prefix.to_vec();
        route.push((*child).clone());
        return route_help(port, kind, &clk, &route);
    }
    let todo = clock_todo(port, clock);
    match clock.prefix.first() {
        None => lstr!(
            en: "'{clk}' is the clock of an instance output, so this module cannot add a reset \
                 synchronizer for it: declare the reset as a raw input port here (in {port} : {kind}); \
                 {todo}";
            tr: "'{clk}' bir örnek çıkışının saatidir, bu modül ona reset senkronizörü ekleyemez: \
                 reset'i burada ham giriş portu olarak bildirin (in {port} : {kind}); {todo}"
        ),
        Some((inst, _)) => lstr!(
            en: "'{clk}' is a clock inside instance '{inst}', so this module cannot add a reset \
                 synchronizer for it: declare the reset as a raw input port here (in {port} : {kind}); \
                 {todo}";
            tr: "'{clk}' '{inst}' örneğinin içindeki bir saattir, bu modül ona reset senkronizörü \
                 ekleyemez: reset'i burada ham giriş portu olarak bildirin (in {port} : {kind}); {todo}"
        ),
    }
}

/// Birden çok iç saat (#541'in karışık grubu, aynı alanda iki PLL saati):
/// her saat için bir satır.
fn many_clocks_help(port: &str, kind: &str, clocks: &[InnerClock]) -> String {
    let names: Vec<String> = clocks.iter().map(InnerClock::name).collect();
    let lines: String = clocks
        .iter()
        .zip(&names)
        .map(|(c, name)| format!("\n    '{name}': {}", clock_todo(port, c)))
        .collect();
    let names = list_text(&names.iter().map(String::as_str).collect::<Vec<_>>());
    lstr!(
        en: "{names} are clocks of instance outputs or inside instances, so this module cannot add \
             a reset synchronizer for them: declare the reset as a raw input port here \
             (in {port} : {kind}) and give each of these clocks its own child that takes the raw \
             reset and adds the synchronizer on it:{lines}";
        tr: "{names} örnek çıkışlarının ya da örneklerin içindeki saatlerdir, bu modül onlara reset \
             senkronizörü ekleyemez: reset'i burada ham giriş portu olarak bildirin \
             (in {port} : {kind}) ve bu saatlerin her birine ham reset'i alıp senkronizörü o saatte \
             ekleyen kendi çocuğunu verin:{lines}"
    )
}

/// Bir iç saat için yapılacak: yoldaki modüllere ham port; sonda tek
/// çocuğa ham port ya da çocukları tek modülde toplamak.
fn clock_todo(port: &str, clock: &InnerClock) -> String {
    let at_end = match clock.children.as_slice() {
        [child] => {
            let (inst, module) = (&child.0, &child.1);
            if clock.prefix.is_empty() {
                return lstr!(
                    en: "give module '{module}' (instance '{inst}') a raw reset port of the same kind \
                         and bind it ({port}: {port})";
                    tr: "'{module}' modülüne ('{inst}' örneği) aynı türde bir ham reset portu verip \
                         bağlayın ({port}: {port})"
                );
            }
            let mut route = clock.prefix.to_vec();
            route.push((*child).clone());
            let list = route_list(&route);
            return lstr!(
                en: "give every module on the way down a raw reset port of the same kind, bound at \
                     each level ({port}: {port}): {list}";
                tr: "yoldaki her modüle aynı türde bir ham reset portu verip her seviyede bağlayın \
                     ({port}: {port}): {list}"
            );
        }
        children => {
            let insts: Vec<&str> = children.iter().map(|c| c.0.as_str()).collect();
            group_help(port, clock.net, &insts)
        }
    };
    let Some((last, _)) = clock.prefix.split_last() else {
        return at_end;
    };
    let (path, list, module) = (path_of(clock.prefix), route_list(clock.prefix), &last.1);
    lstr!(
        en: "give every module on the way down to instance '{path}' a raw reset port of the same \
             kind, bound at each level ({port}: {port}): {list}; in module '{module}', {at_end}";
        tr: "'{path}' örneğine kadar yoldaki her modüle aynı türde bir ham reset portu verip her \
             seviyede bağlayın ({port}: {port}): {list}; '{module}' modülünde {at_end}"
    )
}

/// Bir örnek saatinde birden çok çocuk (#515): ham reset'i o saatte tek
/// bir modül alır, çocuklar onun çocukları olur ve senkronlanmış reset'i
/// otomatik reset portlarından alır. Yakınsama (R6, `converge.rs`) da bu
/// metni kullanır.
pub(super) fn group_help(port: &str, net: &str, insts: &[&str]) -> String {
    let insts = list_text(insts);
    lstr!(
        en: "instances {insts} run on '{net}': put them in one new module that has a clock port \
             bound to '{net}' and a raw reset port of the same kind as '{port}', bound to it \
             ({port}: {port}), and make them its children without a raw reset port; that module adds \
             one synchronizer on '{net}' and they take its reset through their automatic reset ports";
        tr: "{insts} örnekleri '{net}' saatiyle çalışıyor: onları saat portu '{net}' saatine bağlı ve \
             '{port}' ile aynı türde bir ham reset portu olan yeni bir modüle koyun, bu portu bağlayın \
             ({port}: {port}) ve onları ham reset portu olmadan o modülün çocukları yapın; o modül \
             '{net}' üzerinde tek bir senkronizör ekler, onlar da reset'i otomatik reset portlarından \
             alır"
    )
}

/// `'a' and 'b'`, `'a', 'b' and 'c'`.
fn list_text(items: &[&str]) -> String {
    let mut quoted: Vec<String> = items.iter().map(|i| format!("'{i}'")).collect();
    let last = quoted.pop().unwrap_or_default();
    if quoted.is_empty() {
        return last;
    }
    let rest = quoted.join(", ");
    lstr!(en: "{rest} and {last}"; tr: "{rest} ve {last}")
}

/// Örnek yolu: `w.c`.
fn path_of(route: &[(String, String)]) -> String {
    route
        .iter()
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>()
        .join(".")
}

/// Yoldaki modüller: `module 'PllCnt' (instance 'w'), module 'CoreCnt'
/// (instance 'w.c')`.
fn route_list(route: &[(String, String)]) -> String {
    (1..=route.len())
        .map(|n| {
            let (path, module) = (path_of(&route[..n]), &route[n - 1].1);
            lstr!(en: "module '{module}' (instance '{path}')";
                  tr: "'{module}' modülü ('{path}' örneği)")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Bir çocuğun içindeki saat (`w.p.c0`, ADR-0158): ham reset bu modülde
/// bildirilir ve o saate bağlı çocuğa kadar yoldaki her modüle aynı türde
/// ham port olarak geçirilir; senkronizörü sonuncusu kendi saatinde ekler.
fn route_help(port: &str, kind: &str, clk: &str, route: &[(String, String)]) -> String {
    let inst = &route[0].0;
    let list = route_list(route);
    lstr!(
        en: "'{clk}' is a clock inside instance '{inst}', so this module cannot add a reset \
             synchronizer for it: declare the reset as a raw input port here (in {port} : {kind}) \
             and give every module on the way down to the one clocked by '{clk}' a raw reset port \
             of the same kind, bound at each level ({port}: {port}): {list}; the last of them adds \
             the synchronizer on its own clock";
        tr: "'{clk}' '{inst}' örneğinin içindeki bir saattir, bu modül ona reset senkronizörü \
             ekleyemez: reset'i burada ham giriş portu olarak bildirin (in {port} : {kind}) ve \
             '{clk}' saatiyle çalışan modüle kadar yoldaki her modüle aynı türde bir ham reset \
             portu verip her seviyede bağlayın ({port}: {port}): {list}; senkronizörü sonuncusu \
             kendi saatinde ekler"
    )
}

/// Ham reset portunu modülün ilk portunun üstüne ekleyen öneri
/// (E3003/W3010/W3009). Port adı otomatik portun adıdır: modülün
/// örnekleri bağlantıyı aynı adla yapar.
fn raw_port_fix(module: &ModuleDecl, port: &str, spec: ResetSpec) -> Suggestion {
    let at = module.ports.first().map_or(module.name.span, |p| p.span);
    // suggestion-helper: raw_port_fix
    Suggestion::line_above(
        at,
        format!("in {port} : {}", spec_text(spec)),
        Applicability::MaybeIncorrect,
    )
}

/// Reset alanı etiketleri (aynı alan iki saatte ise tek etiket) ve
/// ikinci saatlerin etiketleri (saat portu ya da örnek çıkışı bağlaması).
fn with_reset_labels(mut diag: Diagnostic, port: &str, members: &[Sampler]) -> Diagnostic {
    let mut seen = Vec::new();
    for (i, clock) in members.iter().enumerate() {
        // Örtük alanın (K2) reset'i yazılmamıştır: etiket saate düşer.
        if let Some(span) = clock.reset_label.filter(|s| !seen.contains(s)) {
            seen.push(span);
            let label = match (i, clock.reset.sync) {
                (0, ResetSync::Async) => {
                    lstr!(en: "asynchronous reset → port '{port}'"; tr: "asenkron reset → '{port}' portu")
                }
                (0, _) => lstr!(en: "reset → port '{port}'"; tr: "reset → '{port}' portu"),
                _ => lstr!(en: "same port '{port}'"; tr: "aynı '{port}' portu"),
            };
            diag = diag.with_secondary(span, label);
        }
        if i > 0 {
            diag = diag.with_secondary(
                clock.span,
                lstr!(en: "also reset by '{port}'"; tr: "bu saat de '{port}' ile sıfırlanıyor"),
            );
        }
    }
    diag
}

fn quoted(members: &[Sampler]) -> String {
    members
        .iter()
        .map(|c| format!("'{}'", c.name))
        .collect::<Vec<_>>()
        .join(", ")
}
