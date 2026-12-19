//! Çocuğun otomatik reset portuna bağlanan zincirin son güvencesi
//! (ADR-0152 C2, ADR-0072'nin `chain_referenced`'i gibi üretimden sonra).
//!
//! Ebeveyn, ham reset'inin bir saate ürettiği bırakma zincirini
//! (`rst_sync_<saat>_stage1`) çocuğun otomatik `rst`/`rst_n` portuna
//! bağladığında, zincirin saati çocuğun o portu okuyan flop'larının
//! saatlerinden biri olmalı (ADR-0065 §5.1: başka saatin zinciriyle
//! bırakılan flop RDC hatasıdır). Seçimi `instance::parent_synced_reset`
//! yapar; burası seçimi yeniden hesaplamaz, üretilen SV'ye bakar:
//!
//! - çocuğun flop saatleri, çocuğun üretilen gövdesinde portu okuyan
//!   `always_ff` bloklarının saatleri ve portu kendi çocuklarına geçirdiği
//!   örneklerin (kayıtlardan, özyinelemeli) flop saatleri;
//! - her flop saatine bağlanan ebeveyn saatinin kimliği (ADR-0150: alan).
//!
//! Zincirin saati bunların hiçbiriyle aynı alanda değilse E3003. Flop
//! saatleri iki alandaysa paylaşım zaten volt-hir'de bildirilir (W3010,
//! E3003); burası yalnız zincirin hiçbir flop'un saatine ait olmadığı
//! durumu reddeder.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use volt_ast::{ResetPolarity, ResetSync};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};
use volt_span::Span;

use crate::reset_sync::ClockId;

/// Bir kullanıcı modülü örneğinin reset ve saat bağlantıları (üretilen
/// bağlantı metniyle).
#[derive(Debug, Clone)]
pub(crate) struct ChildReset {
    /// Örneği içeren (ebeveyn) modülün adı.
    pub(crate) parent: String,
    /// Örnek deyiminin konumu ve tanıdaki adı.
    pub(crate) span: Span,
    pub(crate) shown: String,
    /// Hedef (somut) modül adı.
    pub(crate) child: String,
    pub(crate) resets: Vec<ResetConn>,
    pub(crate) clocks: Vec<ClockConn>,
}

/// Çocuğun bir otomatik reset portunun bağlantısı.
#[derive(Debug, Clone)]
pub(crate) struct ResetConn {
    /// Çocuğun portu (`rst` / `rst_n`) ve bağlanan SV değeri.
    pub(crate) port: String,
    pub(crate) value: String,
    /// Değer bir ebeveyn zinciriyse: zincirin saati.
    pub(crate) chain: Option<Chain>,
}

/// Ebeveynin bir saatinin bırakma zinciri.
#[derive(Debug, Clone)]
pub(crate) struct Chain {
    /// Ebeveyn saat portu ve kimliği.
    pub(crate) clock: String,
    pub(crate) id: ClockId,
    /// Zinciri besleyen ham reset portu (help metni).
    pub(crate) raw: String,
    /// Çocuğun alanının reset türü (help metnindeki ham port türü).
    pub(crate) sync: ResetSync,
    pub(crate) polarity: ResetPolarity,
}

/// Çocuğun bir saat portunun bağlantısı.
#[derive(Debug, Clone)]
pub(crate) struct ClockConn {
    pub(crate) port: String,
    /// Bağlanan SV değeri (ebeveyn ad uzayında).
    pub(crate) value: String,
    /// Kaynakta yazıldığı biçim (`b_clk`, `p.c0`) — tanı metni.
    pub(crate) source: String,
    /// Ebeveyndeki saat kimliği; çözülemezse `None`.
    pub(crate) id: Option<ClockId>,
}

/// Bütün modüller üretildikten sonra her zincir bağlantısını denetler.
/// `bodies`: modül adı → üretilen gövde (`module … endmodule`).
pub(crate) fn check(records: &[ChildReset], bodies: &HashMap<&str, &str>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for r in records {
        for conn in &r.resets {
            let Some(chain) = &conn.chain else {
                continue;
            };
            let flops = reset_flop_clocks(records, bodies, &r.child, &conn.port, 0);
            // Çocuğun içindeki saat (örnek saat çıkışı, ADR-0158): ebeveyn
            // ona reset senkronlayamaz; zincir hangi saatin olursa olsun
            // o flop'lar ona asenkron bırakılır. Düz biçimde aynı bağlantı
            // E4011'dir (sv-mapping.md §7.1 adım 3).
            let inner: Vec<&Flop> = flops
                .iter()
                .filter(|(k, _)| !r.clocks.iter().any(|c| c.port == **k))
                .map(|(_, f)| f)
                .collect();
            if let Some(first) = inner.first() {
                out.push(inner_diagnostic(r, conn, chain, first));
            }
            let bound: Vec<&ClockConn> = r
                .clocks
                .iter()
                .filter(|c| flops.contains_key(&c.port))
                .collect();
            if bound.is_empty() || bound.iter().any(|c| c.id.as_ref() == Some(&chain.id)) {
                continue;
            }
            out.push(diagnostic(r, conn, chain, &bound));
        }
    }
    out
}

/// İç içe örnek derinliği sınırı (özyinelemeli örnekleme dilde yok;
/// bozuk girdiye karşı).
const MAX_DEPTH: usize = 64;

/// Bir modülün reset'i okuyan flop'larının bir saati.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Flop {
    /// Kaynaktaki biçimi, modülden yoluyla (`p.c0`, `w.p.c0`).
    shown: String,
    /// Saat bir alt örneğin içindeyse ya da bir alt örneğin saat portuna
    /// bağlıysa: o örneğe kadar örnekler (adı, modülü), modülden aşağı.
    route: Vec<(String, String)>,
}

/// `module`'ün `rst` portunu okuyan flop'larının saatleri, modülün ad
/// uzayında: kendi `always_ff` bloklarınınkiler ve portu bir çocuğun
/// otomatik reset portuna geçirdiği örneklerin flop saatleri. Çocuğun saat
/// portundaki flop, o porta bağlanan değerle (`p_c0`) sayılır; çocuğun
/// içindeki saat (portlarından birine eşlenemeyen) örnek adıyla öneklenir
/// (`w.p_c0`): bir port adıyla eşleşemez (ADR-0158).
fn reset_flop_clocks(
    records: &[ChildReset],
    bodies: &HashMap<&str, &str>,
    module: &str,
    rst: &str,
    depth: usize,
) -> BTreeMap<String, Flop> {
    let mut out: BTreeMap<String, Flop> = bodies
        .get(module)
        .map(|b| flop_clocks_reading(b, rst))
        .unwrap_or_default()
        .into_iter()
        .map(|c| {
            let flop = Flop {
                shown: c.clone(),
                route: Vec::new(),
            };
            (c, flop)
        })
        .collect();
    if depth == MAX_DEPTH {
        return out;
    }
    for r in records.iter().filter(|r| r.parent == module) {
        let step = (r.shown.clone(), r.child.clone());
        for conn in r.resets.iter().filter(|c| c.value == rst) {
            let inner = reset_flop_clocks(records, bodies, &r.child, &conn.port, depth + 1);
            for (k, f) in inner {
                let (key, flop) = match r.clocks.iter().find(|c| c.port == k) {
                    Some(c) => (
                        c.value.clone(),
                        Flop {
                            shown: if c.source.is_empty() {
                                c.value.clone()
                            } else {
                                c.source.clone()
                            },
                            route: vec![step.clone()],
                        },
                    ),
                    None => {
                        let mut route = vec![step.clone()];
                        route.extend(f.route);
                        (
                            format!("{}.{k}", r.shown),
                            Flop {
                                shown: format!("{}.{}", r.shown, f.shown),
                                route,
                            },
                        )
                    }
                };
                out.entry(key).or_insert(flop);
            }
        }
    }
    out
}

/// Üretilen gövdede `rst` adını okuyan her `always_ff` bloğunun saati.
fn flop_clocks_reading(body: &str, rst: &str) -> BTreeSet<String> {
    let tokens = tokens(body);
    let mut out = BTreeSet::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] != "always_ff" {
            i += 1;
            continue;
        }
        let (end, clock, reads) = always_ff_block(&tokens, i + 1, rst);
        if let (Some(clock), true) = (clock, reads) {
            out.insert(clock.to_string());
        }
        i = end;
    }
    out
}

/// `always_ff`'ten sonraki `@( … )` duyarlılık listesi ve gövde: bloğun
/// bittiği belirteç indeksi, saati (listenin ilk adı, kenar sözcüğü
/// atlanır) ve blokta `rst` okunuyor mu.
fn always_ff_block<'t>(
    tokens: &[&'t str],
    start: usize,
    rst: &str,
) -> (usize, Option<&'t str>, bool) {
    let mut i = start;
    let mut clock = None;
    let mut reads = false;
    // Duyarlılık listesi: `@` `(` … `)`. Liste ilk `)`'de biter: iç içe
    // bir grubun (`iff (en)`) kalan adları gövde döngüsünde aynı biçimde
    // okunur; listede `begin`, `end` ya da `;` geçmez.
    while i < tokens.len() {
        let t = tokens[i];
        i += 1;
        match t {
            ")" => break,
            "@" | "(" | "posedge" | "negedge" | "or" | "," => {}
            _ => {
                reads |= t == rst;
                if clock.is_none() {
                    clock = Some(t);
                }
            }
        }
    }
    // Gövde: `begin … end` (iç içe) ya da tek deyim (`;`'e kadar).
    let mut depth = 0usize;
    while i < tokens.len() {
        let t = tokens[i];
        i += 1;
        match t {
            "begin" => depth += 1,
            "end" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    break;
                }
            }
            ";" if depth == 0 => break,
            _ => reads |= t == rst,
        }
    }
    (i, clock, reads)
}

/// SV metninin adları ve noktalama işaretleri; yorumlar ve dizgeler atlanır.
fn tokens(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let find = |from: usize, pat: &[u8]| {
        bytes[from..]
            .windows(pat.len())
            .position(|w| w == pat)
            .map_or(bytes.len(), |n| from + n + pat.len())
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if bytes[i..].starts_with(b"//") {
            i = find(i, b"\n");
        } else if bytes[i..].starts_with(b"/*") {
            i = find(i + 2, b"*/");
        } else if b == b'"' {
            i += 1;
            while i < bytes.len() && bytes[i] != b'"' {
                i += if bytes[i] == b'\\' { 2 } else { 1 };
            }
            i += 1;
        } else if b.is_ascii_alphanumeric() || b == b'_' || b == b'$' {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'$')
            {
                i += 1;
            }
            out.push(&text[start..i]);
        } else if b.is_ascii_whitespace() || !b.is_ascii() {
            i += 1;
        } else {
            out.push(&text[i..i + 1]);
            i += 1;
        }
    }
    out
}

/// E4011 (ADR-0158): çocuğun reset'i, çocuğun içindeki bir saatte (örnek
/// saat çıkışı) çalışan flop'ları da bırakıyor; ebeveyn o saate zincir
/// kuramaz. Düz biçimdeki bağlantının kodu (sv-mapping.md §7.1 adım 3).
/// Help, ham reset'in o saatle çalışan modüle kadar her seviyede ham port
/// olarak geçirildiği biçimi tarif eder.
fn inner_diagnostic(r: &ChildReset, conn: &ResetConn, chain: &Chain, flop: &Flop) -> Diagnostic {
    let (shown, rst, clk, raw) = (&r.shown, &conn.port, &chain.clock, &chain.raw);
    let inner = format!("{shown}.{}", flop.shown);
    let parent = &r.parent;
    let kind = kind_text(chain);
    let mut route = vec![(r.shown.clone(), r.child.clone())];
    route.extend(flop.route.iter().cloned());
    let mut path = String::new();
    let mut lines = Vec::new();
    for (i, (name, module)) in route.iter().enumerate() {
        if !path.is_empty() {
            path.push('.');
        }
        path.push_str(name);
        let value = if i == 0 { raw } else { rst };
        lines.push(lstr!(
            en: "    in {rst} : {kind}    (in module '{module}')\n    {rst}: {value}    (in the binding of '{path}')";
            tr: "    in {rst} : {kind}    ('{module}' modülünde)\n    {rst}: {value}    ('{path}' bağlamasında)"
        ));
    }
    let lines = lines.join("\n");
    Diagnostic::error(
        ErrorCode::E4011,
        lstr!(
            en: "instance '{shown}' needs the reset port '{rst}' on '{inner}', a clock inside it, but module '{parent}' cannot release a reset synchronously to that clock";
            tr: "'{shown}' örneği '{rst}' reset portunu içindeki '{inner}' saatinde ister ama '{parent}' modülü o saate senkron reset bırakamaz"
        ),
        LabeledSpan::primary(
            r.span,
            lstr!(
                en: "'{rst}' is connected to the reset synchronizer of '{clk}'";
                tr: "'{rst}' '{clk}' saatinin reset senkronizörüne bağlı"
            ),
        ),
        lstr!(
            en: "give every module on the way down to the one clocked by '{inner}' a raw reset port and bind the raw reset at each level; the last of them adds a reset synchronizer on its own clock:\n{lines}";
            tr: "'{inner}' saatiyle çalışan modüle kadar yoldaki her modüle ham bir reset portu verip ham reset'i her seviyede bağlayın; senkronizörü sonuncusu kendi saatinde ekler:\n{lines}"
        ),
    )
    .with_note(
        NoteKind::Reason,
        lstr!(
            en: "'{inner}' is the clock of an instance output inside '{shown}'; no reset synchronizer of '{parent}' runs on it, so the registers on it would leave reset asynchronously to their clock (recovery/removal violation). The SystemVerilog generator does not generate this connection";
            tr: "'{inner}' '{shown}' içindeki bir örnek çıkışının saatidir; '{parent}' modülünün hiçbir reset senkronizörü onda çalışmaz, o saatteki register'lar reset'ten saatlerine asenkron çıkar (recovery/removal ihlali). SystemVerilog üreticisi bu bağlantıyı üretmez"
        ),
    )
}

/// Help satırlarındaki ham port türü: `reset(async, active_high)`.
fn kind_text(chain: &Chain) -> String {
    let sync = match chain.sync {
        ResetSync::Async => "async",
        ResetSync::Sync | ResetSync::None => "sync",
    };
    let polarity = match chain.polarity {
        ResetPolarity::ActiveHigh => "active_high",
        ResetPolarity::ActiveLow => "active_low",
    };
    format!("reset({sync}, {polarity})")
}

/// E3003 (zincir biçimi): çocuğun reset'i flop'larından hiçbirinin
/// saatine ait olmayan bir zincirle bırakılıyor.
fn diagnostic(r: &ChildReset, conn: &ResetConn, chain: &Chain, bound: &[&ClockConn]) -> Diagnostic {
    let clocks = bound
        .iter()
        .map(|c| format!("'{}'", c.source))
        .collect::<Vec<_>>()
        .join(", ");
    let (shown, child, rst, clk, raw) = (&r.shown, &r.child, &conn.port, &chain.clock, &chain.raw);
    let kind = kind_text(chain);
    Diagnostic::error(
        ErrorCode::E3003,
        lstr!(
            en: "reset '{rst}' of instance '{shown}' is released on clock '{clk}', but the registers it resets run on {clocks}";
            tr: "'{shown}' örneğinin '{rst}' reset'i '{clk}' saatinde bırakılıyor ama sıfırladığı register'lar {clocks} saatinde çalışıyor"
        ),
        LabeledSpan::primary(
            r.span,
            lstr!(
                en: "'{rst}' is connected to the reset synchronizer of '{clk}'";
                tr: "'{rst}' '{clk}' saatinin reset senkronizörüne bağlı"
            ),
        ),
        lstr!(
            en: "give module '{child}' a raw reset port and bind the raw reset to it; '{child}' then adds a reset synchronizer on each of its own clocks:\n    in {rst} : {kind}    (in module '{child}')\n    {rst}: {raw}    (in the binding of '{shown}')";
            tr: "'{child}' modülüne ham bir reset portu verip ham reset'i ona bağlayın; '{child}' kendi saatlerinin her birine bir reset senkronizörü ekler:\n    in {rst} : {kind}    ('{child}' modülünde)\n    {rst}: {raw}    ('{shown}' bağlamasında)"
        ),
    )
    .with_note(
        NoteKind::Reason,
        lstr!(
            en: "a reset release that is synchronous to one clock is asynchronous to another; \
                 the registers can leave reset in different cycles or go metastable \
                 (recovery/removal violation). The SystemVerilog generator checks the \
                 synchronizer it connected against the clocks of the registers and does not \
                 generate this connection";
            tr: "bir saate senkron reset bırakması başka bir saate asenkrondur; register'lar \
                 reset'ten farklı çevrimlerde çıkabilir ya da metastabil olabilir \
                 (recovery/removal ihlali). SystemVerilog üreticisi bağladığı senkronizörü \
                 register'ların saatleriyle denetler ve bu bağlantıyı üretmez"
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use volt_span::FileId;

    /// #507 d02: çocuğun ilk saati `ca` yalnız extern'e gider, reset'li
    /// flop'u `cb`'dedir. Ebeveynin ham reset'i her saate zincir üretir.
    const D02: &str = "\
domain A { clock = posedge, reset = async active_high, frequency = 100.mhz }
domain B { clock = posedge, reset = async active_high, frequency = 50.mhz }
extern module Ext { in clk : clock @A in x : bool @A out y : bool @A }
module Child {
    in ca : clock @A
    in cb : clock @B
    in xa : bool @A
    in d : bool @B
    out ya : bool @A
    out q : bool @B
    let e = Ext { clk: ca, x: xa }
    ya = e.y
    reg r : bool = false
    on cb { r <= d }
    q = r
}
module Top {
    in ext_rst : reset(async, active_high)
    in a_clk : clock @A
    in b_clk : clock @B
    in xa : bool @A
    in d : bool @B
    out ya : bool @A
    out q : bool @B
    let c = Child { ca: a_clk, cb: b_clk, xa: xa, d: d }
    ya = c.ya
    q = c.q
}
";

    /// Sürücünün yolu (ADR-0141): girdi tip denetiminden geçer, üretici
    /// tip denetiminin tablosunu okur.
    fn bodies(src: &str) -> Vec<(String, String)> {
        let parsed = volt_syntax::parser::parse(FileId(0), src);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.error_codes());
        let analysis = volt_hir::analyze(&parsed.ast);
        assert!(!analysis.has_errors(), "{:?}", analysis.error_codes());
        let checked = analysis.typeck.checked_types(&parsed.ast);
        let sources = [crate::SourceText {
            file: FileId(0),
            name: "t.volt",
            text: src,
        }];
        let out = crate::emit_unit(
            &parsed.ast,
            "t.volt",
            &sources,
            crate::SvaMode::None,
            crate::ConstArrayStyle::default(),
            &checked,
        );
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        out.modules.into_iter().map(|m| (m.name, m.body)).collect()
    }

    fn clock(port: &str, value: &str, domain: &str) -> ClockConn {
        ClockConn {
            port: port.into(),
            value: value.into(),
            source: value.into(),
            id: Some(ClockId::Domain(domain.into())),
        }
    }

    /// `Top`'ta `c` örneği: `rst` `clk`'nin (alanı `domain`) zincirine bağlı.
    fn d02_record(clk: &str, domain: &str) -> ChildReset {
        ChildReset {
            parent: "Top".into(),
            span: Span::new(FileId(0), 0, 1),
            shown: "c".into(),
            child: "Child".into(),
            resets: vec![ResetConn {
                port: "rst".into(),
                value: format!("rst_sync_{clk}_stage1"),
                chain: Some(Chain {
                    clock: clk.into(),
                    id: ClockId::Domain(domain.into()),
                    raw: "ext_rst".into(),
                    sync: ResetSync::Async,
                    polarity: ResetPolarity::ActiveHigh,
                }),
            }],
            clocks: vec![clock("ca", "a_clk", "A"), clock("cb", "b_clk", "B")],
        }
    }

    fn run(records: &[ChildReset], bodies: &[(String, String)]) -> Vec<Diagnostic> {
        let map: HashMap<&str, &str> = bodies
            .iter()
            .map(|(n, b)| (n.as_str(), b.as_str()))
            .collect();
        check(records, &map)
    }

    #[test]
    fn chain_of_a_clock_without_reset_flops_is_refused() {
        // C1 geri alınmış gibi: 0.1.8 `ca`'nın (A) zincirini bağlıyordu,
        // `Child`'ın `rst`'yi okuyan tek flop'u `cb`'de (B).
        let b = bodies(D02);
        let diags = run(&[d02_record("a_clk", "A")], &b);
        assert_eq!(diags.len(), 1, "{diags:?}");
        let d = &diags[0];
        assert_eq!(d.code, ErrorCode::E3003);
        assert!(
            d.message.contains("'a_clk'") && d.message.contains("'b_clk'"),
            "{}",
            d.message
        );
        assert!(!d.message.contains("'a_clk', 'b_clk'"), "{}", d.message);
        let help = d.help.as_deref().unwrap_or_default();
        assert!(
            help.contains("in rst : reset(async, active_high)"),
            "{help}"
        );
        assert!(help.contains("rst: ext_rst"), "{help}");
        // Doğru zincir (C1'in seçtiği): tanı yok.
        assert!(run(&[d02_record("b_clk", "B")], &b).is_empty());
    }

    #[test]
    fn plain_reset_port_and_unknown_clock_identity() {
        let b = bodies(D02);
        // Ebeveynin otomatik portuna bağlı reset: zincir yok, denetim yok.
        let mut plain = d02_record("a_clk", "A");
        plain.resets[0].chain = None;
        assert!(run(&[plain], &b).is_empty());
        // Flop saatinin ebeveyn kimliği çözülemiyor (örnek çıkışı): zincirin
        // alanı olamaz, E3003.
        let mut unknown = d02_record("b_clk", "B");
        unknown.clocks[1].id = None;
        assert_eq!(run(&[unknown], &b).len(), 1);
    }

    #[test]
    fn flop_clocks_are_followed_through_a_grandchild() {
        // `Mid`'in kendi flop'u yok; `rst`'yi `Leaf`'e geçirir, `Leaf`'in
        // flop'u `Mid.cb`'de. `Top` `Mid`'in `rst`'sine A'nın zincirini
        // bağlarsa E3003; B'ninkini bağlarsa tanı yok.
        let src = "\
domain A { clock = posedge, reset = async active_high }
domain B { clock = posedge, reset = async active_high }
module Leaf { in clk : clock @B in d : bool @B out q : bool @B reg r : bool = false on clk { r <= d } q = r }
module Mid { in ca : clock @A in cb : clock @B in d : bool @B out q : bool @B let l = Leaf { clk: cb, d: d } q = l.q }
";
        let b = bodies(src);
        let leaf = ChildReset {
            parent: "Mid".into(),
            span: Span::new(FileId(0), 0, 1),
            shown: "l".into(),
            child: "Leaf".into(),
            resets: vec![ResetConn {
                port: "rst".into(),
                value: "rst".into(),
                chain: None,
            }],
            clocks: vec![ClockConn {
                port: "clk".into(),
                value: "cb".into(),
                source: "cb".into(),
                id: None,
            }],
        };
        let mid = |clk: &str, domain: &str| {
            let mut r = d02_record(clk, domain);
            r.child = "Mid".into();
            r
        };
        assert_eq!(run(&[mid("a_clk", "A"), leaf.clone()], &b).len(), 1);
        assert!(run(&[mid("b_clk", "B"), leaf.clone()], &b).is_empty());
        // `Leaf`'e reset geçmiyorsa (`rst` başka bir değere bağlı) `Mid`'in
        // `rst`'yi okuyan flop'u yok: denetlenecek bir şey yok.
        let mut other = leaf;
        other.resets[0].value = "rst_other".into();
        assert!(run(&[mid("a_clk", "A"), other], &b).is_empty());
    }

    #[test]
    fn an_instance_cycle_ends_at_the_depth_limit() {
        // Örnekleme döngüsünü sürücü E1006 ile üretimden önce reddeder;
        // bu test kayıtları denetime doğrudan verir. Döngüde reset A → B → A
        // geçirilir: tarama derinlik sınırında durur, tanı yok.
        let pass = |parent: &str, child: &str| ChildReset {
            parent: parent.into(),
            span: Span::new(FileId(0), 0, 1),
            shown: "u".into(),
            child: child.into(),
            resets: vec![ResetConn {
                port: "rst".into(),
                value: "rst".into(),
                chain: None,
            }],
            clocks: vec![clock("clk", "clk", "A")],
        };
        let mut top = d02_record("a_clk", "A");
        top.child = "A".into();
        let records = [top, pass("A", "B"), pass("B", "A")];
        assert!(run(&records, &[]).is_empty());
    }

    #[test]
    fn tokens_skip_comments_and_strings() {
        let t = tokens("a // rst end çğ\nb /* rst */ c \"rst \\\" end\" d; e /*/ f */ g //");
        assert_eq!(t, ["a", "b", "c", "d", ";", "e", "g"]);
    }

    #[test]
    fn block_clock_and_reset_read() {
        let body = "    always_ff @(posedge cb or posedge rst) begin\n\
                    \x20       if (rst) begin r <= 1'b0; end else begin r <= d; end\n    end\n\
                    \x20   always_ff @(negedge ca) begin\n        s <= d;\n    end\n\
                    \x20   always_ff @(posedge cc) begin : lbl\n        if (rst) t <= 0;\n    end\n\
                    \x20   always_ff @(posedge cd) u <= rst;\n\
                    \x20   always_ff @(posedge ce) v <= d;\n    assign w = rst;\n";
        let got: Vec<String> = flop_clocks_reading(body, "rst").into_iter().collect();
        assert_eq!(got, ["cb", "cc", "cd"]);
    }

    #[test]
    fn nested_begin_end_stays_in_one_block() {
        // `rst` ikinci bloğun içinde: ilk bloğun iç içe `end`'i onu
        // ilk bloğa katmamalı, ikinci blok kendi saatini almalı.
        let body = "always_ff @(posedge a) begin if (x) begin y <= 1; end end\n\
                    always_ff @(posedge b) begin if (rst_n) begin z <= 1; end end";
        let got: Vec<String> = flop_clocks_reading(body, "rst_n").into_iter().collect();
        assert_eq!(got, ["b"]);
        assert!(flop_clocks_reading(body, "rst").is_empty());
    }

    #[test]
    fn tokens_keep_underscore_and_dollar_names_whole() {
        // SV adı `_` ya da `$` ile başlayabilir, içinde ikisi de geçebilir.
        assert_eq!(tokens("_q a$1 $b x_y"), ["_q", "a$1", "$b", "x_y"]);
    }

    #[test]
    fn tokens_end_on_strings_and_at_a_cut_text() {
        // Dizgede ilerlemeyen bir tarama dönüp durur: tarama ayrı bir
        // iş parçacığında, asılmaya karşı korkulukla (#180: süre iddia
        // değildir, iddia taramanın bitmesidir).
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            tx.send(tokens("x \"a\\\"b\" y")).ok();
        });
        let got = rx.recv_timeout(std::time::Duration::from_secs(60));
        assert_eq!(got, Ok(vec!["x", "y"]));
        // Kapanmayan dizge ve yorum metnin sonunda biter.
        assert_eq!(tokens("a \"open"), ["a"]);
        assert_eq!(tokens("a /* open"), ["a"]);
    }

    #[test]
    fn a_cut_block_ends_at_the_end_of_the_text() {
        // Kapanmayan duyarlılık listesi ve sonlandırıcısız gövde.
        let t = tokens("always_ff @(posedge clk or posedge rst");
        assert_eq!(always_ff_block(&t, 1, "rst"), (t.len(), Some("clk"), true));
        let t = tokens("always_ff @(posedge clk) q <= rst");
        assert_eq!(always_ff_block(&t, 1, "rst"), (t.len(), Some("clk"), true));
    }

    #[test]
    fn reset_in_the_sensitivity_list_alone_is_read() {
        // Asenkron reset yalnız duyarlılık listesinde, gövde onu anmıyor:
        // blok yine onu okur. Blok `;`'den sonra biter (indeks 14, `x`).
        let t = tokens("always_ff @(posedge clk or posedge rst) q <= d; x");
        assert_eq!(always_ff_block(&t, 1, "rst"), (14, Some("clk"), true));
        assert_eq!(always_ff_block(&t, 1, "rst_n"), (14, Some("clk"), false));
        // İç içe grup (`iff (en)`): saat, okuma ve bloğun sonu değişmez.
        let t = tokens("always_ff @(posedge clk iff (en) or posedge rst) q <= d; x");
        assert_eq!(always_ff_block(&t, 1, "rst"), (18, Some("clk"), true));
    }

    #[test]
    fn a_statement_ends_at_its_semicolon_and_a_begin_block_at_its_end() {
        let read =
            |body: &str| -> Vec<String> { flop_clocks_reading(body, "rst").into_iter().collect() };
        // Tek deyimli blok `;`'de biter: sonraki bloğun `rst`'si ona katılmaz.
        assert_eq!(
            read("always_ff @(posedge a) q <= d;\nalways_ff @(posedge b) r <= rst;"),
            ["b"]
        );
        // `begin … end` bloğu içindeki ilk `;`'de bitmez: ikinci deyimin
        // `rst`'si okunur.
        assert_eq!(
            read("always_ff @(posedge a) begin q <= d; if (rst) q <= 0; end"),
            ["a"]
        );
    }
}
