//! Saat alanı (domain) çıkarımı ve CDC kontrolü
//! (docs/spec/domain-inference.md K1-K9).
//!
//! Domain her sinyalde VAR ama çoğu zaman YAZILMIYOR (UX Anayasası):
//! tek saatli modülde anotasyonsuz her sinyal o saatin alanına atanır,
//! kullanıcı 'domain' kelimesini hiç görmez (K2). Kullanıcı domain
//! kavramıyla yalnız gerçek bir sorun olduğunda karşılaşır: çoklu saatte
//! belirsizlik (E3010) veya CDC ihlali (E3001).
//!
//! Geçiş tip kontrolünden SONRA koşar; saat portları `Ty::Clock`
//! üzerinden bulunur, sync() genişliği `expr_types`'tan okunur.
//!
//! Modüller K kurallarını ve ADR'leri izler:
//!
//! | modül              | sorumluluk                                         | kural / ADR        |
//! |--------------------|----------------------------------------------------|--------------------|
//! | `mod`              | public API, `Inferencer`, dosya seviyesi akış      | §1, §3             |
//! | `tables`           | domain tablosu, örtük saat alanı, ortak sorgular   | K2, §1             |
//! | `join`             | `join_domains`, kısıt değişkenleri, E3001 (komb.)  | K5                 |
//! | `annotation`       | `@Ad` / `reg(clk)` anotasyonu, E3002               | K1                 |
//! | `trust_alias`      | trust_level'lı anotasyon saat alanı açmaz          | K11, ADR-0052      |
//! | `module`           | modül akışı: saat taraması, port ataması, E3010    | K1, K2, K3, §3     |
//! | `bundle`           | bundle portu tek alanda, E3013                     | K10, ADR-0039      |
//! | `bidir`            | çift yönlü port okuması, W3007                     | ADR-0051           |
//! | `extern_decl`      | extern sınırının domain sözleşmesi                 | ADR-0047           |
//! | `reg`              | register alanı, yazıcı taraması, E3011, W3001      | K4                 |
//! | `edgeless`         | kenarsız (`clock = none`) alanda flop, E3016       | ADR-0098 eki (2)   |
//! | `walk`             | deyim ve blok yürüyüşü                             | K5-K9, §3          |
//! | `assign`           | atama uyumu, 'on' bloğu, E3001 (atama), E3012      | K6, K7             |
//! | `expr`             | ifade alanı, kombinasyonel yayılım                 | K5                 |
//! | `sync`             | `sync()` köprüsü, W3002, W3003                     | K9                 |
//! | `instance`         | örnekleme haritası, E3014                          | K8, ADR-0047       |
//! | `builtin_instance` | yerleşik CDC primitifleri, W3005, W3006            | ADR-0027/0029/0049 |
//! | `rdc`              | reset alanı denetimi (ayrı geçit), E3003, W3009/10 | ADR-0065           |

mod annotation;
mod assign;
mod bidir;
mod builtin_instance;
mod bundle;
mod edgeless;
mod expr;
mod extern_decl;
mod instance;
mod join;
mod module;
mod rdc;
mod reg;
mod sync;
mod tables;
mod trust_alias;
mod walk;

use std::collections::{HashMap, HashSet};

use volt_ast::{ClockEdge, Expr, Idx, ItemKind, ResetSpec, SourceFile, TrustLevel};
use volt_diagnostics::Diagnostic;
use volt_span::Span;

pub use rdc::{check_rdc, without_raw_reset_unused};

use crate::resolve::{DefId, ResolveResult};
use crate::summary::Summaries;
use crate::typeck::TypeckResult;

/// Çözülmemiş domain değişkeni — çıkarım sırasında kısıt biriktirir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InferVar(pub u32);

/// domain-inference.md §1 — sinyalin ait olduğu saat alanı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DomainId {
    /// Belirli bir saat alanı (`DomainResult::domains` indeksi).
    Explicit(u32),
    /// Saatten bağımsız — sabitler, saf kombinasyonel.
    Timeless,
    /// Henüz çözülmemiş (çıkarım sırasında).
    Unresolved(InferVar),
    /// Hata kurtarma — her domainle uyumlu.
    Error,
}

/// Saat kenarı bilgisi (domain-inference.md §1 ClockSpec).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockSpec {
    pub edge: ClockEdge,
}

/// Bir saat alanının tanım bilgisi.
#[derive(Debug, Clone)]
pub struct DomainInfo {
    pub name: String,
    pub clock: ClockSpec,
    pub reset: ResetSpec,
    /// Tanım satırı — E3001/E3010 ikincil etiketleri buraya bağlanır.
    pub span: Span,
    pub source: DomainSource,
    /// `trust_level = ...` (ADR-0052); yazılmamışsa `None` = sınıflandırılmamış.
    pub trust: Option<TrustLevel>,
    /// `trust_level` alanının span'i — E3009 "trust level here" etiketi.
    pub trust_span: Option<Span>,
}

/// Domain nereden geliyor: açık `domain` bildirimi, anotasyonsuz
/// clock portunun ürettiği örtük alan (K2) ya da bir örneğin açıklamasız
/// (ya da bağlanmamış sembolik alanlı) saat çıkışı (ADR-0150, #208).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainSource {
    Decl(DefId),
    ClockPort(DefId),
    /// Örneğin tanımı; alanın adı `örnek.port` (`p.c0`).
    InstanceClock(DefId),
}

/// Domain çıkarımı çıktısı.
#[derive(Debug, Default)]
pub struct DomainResult {
    pub domains: Vec<DomainInfo>,
    /// Sinyal tanımı → çıkarılan saat alanı.
    pub signal_domains: HashMap<DefId, DomainId>,
    /// `domain Ad { ... }` bildirimi → `domains` indeksi (güven geçidi
    /// anotasyonun bildirimine buradan ulaşır, ADR-0052).
    pub decl_domains: HashMap<DefId, u32>,
    /// (örnek tanımı, hedefin saat çıkış portu) → o saatin alanı (K8,
    /// ADR-0150): reset paylaşımı (R5/R5') örnek çıkışı saatinin alanını
    /// buradan okur, ikinci bir hesap yapmaz (ADR-0137).
    pub instance_clocks: HashMap<(DefId, String), DomainId>,
    /// `sync()`/`sync3()` kaynağının yakalama saati (K9, ADR-0153): kaynak
    /// açıklamalı bir portsa, alanının modüldeki ilk saat portu (hedef saat
    /// değilse). O saat yakalama register'ını (`sync_<x>_src`) sürer; reset
    /// paylaşımı (R5/R5') onu buradan okur, yeniden hesaplamaz (ADR-0137,
    /// ADR-0156).
    pub sync_capture_clocks: HashSet<DefId>,
    /// `sync(_, clk)`/`sync3(_, clk)`'nin hedef saat portları: aşamaları
    /// sürer (K9, ADR-0156).
    pub sync_dest_clocks: HashSet<DefId>,
    pub diagnostics: Vec<Diagnostic>,
    /// Kısıt değişkenlerinin bağları (`DomainId::Unresolved` → alan):
    /// çoklu saatli modülde açıklamasız `wire`'ın alanı sürücüsünden
    /// bağlanır (K6). [`DomainResult::resolved_signal`] bunları izler.
    var_bindings: Vec<Option<DomainId>>,
}

impl DomainResult {
    /// Sinyalin çıkarılan alanı, kısıt değişkenleri izlenerek
    /// (`Unresolved` yalnız bağlanmamış değişkende kalır). Kısıt modeli
    /// `sync()` kaynağının saatini buradan okur (ADR-0153, ADR-0137).
    pub fn resolved_signal(&self, def: DefId) -> Option<DomainId> {
        let mut cur = *self.signal_domains.get(&def)?;
        // Bağ zinciri döngüsüzdür: `bind_if_var` yalnız bağsız bir
        // değişkeni, çözülmüş ve kendisi olmayan bir değere bağlar.
        while let DomainId::Unresolved(v) = cur {
            match self.var_bindings.get(v.0 as usize) {
                Some(Some(next)) => cur = *next,
                _ => break,
            }
        }
        Some(cur)
    }
}

/// Dosyadaki tüm modüllerin saat alanlarını çıkarır ve CDC denetler.
pub fn infer_domains(
    ast: &SourceFile,
    res: &ResolveResult,
    tyck: &TypeckResult,
    summaries: &Summaries,
) -> DomainResult {
    let mut inf = Inferencer::new(ast, res, tyck, summaries);
    inf.collect_domain_decls();
    for &item_idx in &ast.items {
        match &ast.items_arena[item_idx].kind {
            ItemKind::Module(m) => inf.infer_module(m),
            ItemKind::Extern(x) => inf.check_extern_decl(x),
            // Saat alanı taşıyan sinyal bildirmeyen öğeler.
            ItemKind::Domain(_)
            | ItemKind::Fn(_)
            | ItemKind::Struct(_)
            | ItemKind::Enum(_)
            | ItemKind::Const(_)
            | ItemKind::TypeAlias(_)
            | ItemKind::Test(_)
            | ItemKind::Error => {}
        }
    }
    DomainResult {
        domains: inf.domains,
        signal_domains: inf.signal_domains,
        decl_domains: inf.by_decl,
        instance_clocks: inf.instance_clocks,
        sync_capture_clocks: inf.sync_capture_clocks,
        sync_dest_clocks: inf.sync_dest_clocks,
        diagnostics: inf.diagnostics,
        var_bindings: inf.vars,
    }
}

struct Inferencer<'a> {
    ast: &'a SourceFile,
    res: &'a ResolveResult,
    tyck: &'a TypeckResult,
    domains: Vec<DomainInfo>,
    /// `domain Ad { ... }` bildirimi → domain indeksi.
    by_decl: HashMap<DefId, u32>,
    /// Anotasyonsuz clock portu → örtük domain indeksi.
    by_clock_port: HashMap<DefId, u32>,
    signal_domains: HashMap<DefId, DomainId>,
    expr_domains: HashMap<Idx<Expr>, DomainId>,
    /// Unresolved değişken bağlamaları (kısıt çözümü).
    vars: Vec<Option<DomainId>>,
    /// Instance tanımı → hedef port adı → beklenen domain (K8).
    instance_ports: HashMap<DefId, HashMap<String, DomainId>>,
    /// (örnek, saat çıkış portu) → alan; `DomainResult::instance_clocks`.
    instance_clocks: HashMap<(DefId, String), DomainId>,
    /// `DomainResult::sync_capture_clocks`.
    sync_capture_clocks: HashSet<DefId>,
    /// `DomainResult::sync_dest_clocks`.
    sync_dest_clocks: HashSet<DefId>,
    /// Modül özetleri (ADR-0114, birim başına bir kez hesaplanır).
    summaries: &'a Summaries,
    /// Saatsiz hedefli örnek → (hedef adı, çıkış → bağlı girişler):
    /// E3001 notu çıkışın alanının nereden geldiğini söyler (K8b).
    clockless_deps: HashMap<DefId, (String, HashMap<String, Vec<String>>)>,
    /// Yürünen modül düzeyi deyimin span'i (`sync()` önerisi bir `let`'i
    /// bunun üstüne ekler).
    cur_stmt: Option<Span>,
    diagnostics: Vec<Diagnostic>,

    // ── Modül bağlamı ──
    default_domain: DomainId,
    multi_clock: bool,
    /// E3010 aday listesi: (port span, domain görünen adı).
    clock_candidates: Vec<(Span, String)>,
    /// Çift yönlü portlar (ADR-0051): okuması harici sayılır (W3007).
    bidir_ports: HashSet<DefId>,
    /// `sync()` kaynağı çözümleniyor (W3007 bastırılır).
    in_sync_source: bool,
    /// Kontrat ifadesi çözümleniyor (W3007 bastırılır).
    in_contract: bool,
    /// Bu modülün bir clock portunun taşıdığı domain bildirimleri (K11,
    /// ADR-0052): taşınmayan, trust_level yazılmış anotasyon yeni saat
    /// alanı açmaz.
    anchored: HashSet<DefId>,
    /// Modülün saat portları, port sırasıyla (E3016: kontratlar ilk saatte,
    /// `sync()` kaynağı alanının saatinde yakalanır — sv-emit ile aynı kural).
    module_clocks: Vec<ModuleClock>,
    /// Açıklamalı portlar (`sync()` yakalama kuralı: yalnız açıklamalı
    /// port kaynağı yakalanır, sv-emit `sync_capture_clock` ile aynı).
    annotated_ports: HashSet<DefId>,
    /// Yürünen bloğu taşıyan modül deyimi (`on`/`comb`/`for`); modül
    /// düzeyinde `None`. `sync()` yalnız modül düzeyinde yazılır: blok
    /// içi E3001/E3012 önerisi bu deyimin üstüne bir `let` ekler.
    stmt_anchor: Option<Span>,
    /// Denetlenen modülün adı (E3002 `on` tetikleyicisi iletisi).
    module_name: String,
    /// Denetlenen atamanın ya da koşulun kaynak ifadesi (E3001/E3012
    /// `sync()` önerisi için; yalnız denetim süresince dolu).
    fix_src: Option<Idx<Expr>>,
}

/// Modülün bir saat portu (E3016 kullanım denetimleri için).
#[derive(Debug, Clone)]
struct ModuleClock {
    name: String,
    def: DefId,
    dom: DomainId,
}

impl<'a> Inferencer<'a> {
    fn new(
        ast: &'a SourceFile,
        res: &'a ResolveResult,
        tyck: &'a TypeckResult,
        summaries: &'a Summaries,
    ) -> Self {
        Inferencer {
            ast,
            res,
            tyck,
            domains: Vec::new(),
            by_decl: HashMap::new(),
            by_clock_port: HashMap::new(),
            signal_domains: HashMap::new(),
            expr_domains: HashMap::new(),
            vars: Vec::new(),
            instance_ports: HashMap::new(),
            instance_clocks: HashMap::new(),
            sync_capture_clocks: HashSet::new(),
            sync_dest_clocks: HashSet::new(),
            summaries,
            clockless_deps: HashMap::new(),
            cur_stmt: None,
            diagnostics: Vec::new(),
            default_domain: DomainId::Timeless,
            multi_clock: false,
            clock_candidates: Vec::new(),
            bidir_ports: HashSet::new(),
            in_sync_source: false,
            in_contract: false,
            anchored: HashSet::new(),
            module_clocks: Vec::new(),
            annotated_ports: HashSet::new(),
            stmt_anchor: None,
            module_name: String::new(),
            fix_src: None,
        }
    }
}

#[cfg(test)]
mod testutil;

#[cfg(test)]
mod tests {
    use super::testutil::inferred;
    use super::{DomainId, DomainSource};

    #[test]
    fn every_module_in_the_file_is_inferred() {
        let r = inferred(
            "module A {\n    in clk : clock\n    in a : u8\n}\n\
             module B {\n    in clk2 : clock\n    in b : u8\n}\n",
        );
        assert_eq!(r.domain_name_of("a"), Some("clk"));
        assert_eq!(r.domain_name_of("b"), Some("clk2"));
        assert!(r.codes().is_empty(), "{:?}", r.codes());
    }

    #[test]
    fn decl_domains_maps_declarations_to_indices() {
        let r = inferred(
            "domain D { clock = posedge, reset = sync active_high }\n\
             module M {\n    in clk : clock @D\n}\n",
        );
        let (def, _) = r.res.def_by_name("D").expect("D");
        let id = r.dom.decl_domains[&def];
        assert_eq!(r.dom.domains[id as usize].source, DomainSource::Decl(def));
        assert_eq!(r.domain_of("clk"), DomainId::Explicit(id));
    }

    #[test]
    fn extern_declarations_are_checked_too() {
        let r = inferred("extern module X {\n    in a : u8 @Sym\n}\n");
        assert_eq!(r.codes(), ["E3002"]);
    }
}
