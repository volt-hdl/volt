//! Zamanlama kısıtı modeli (ADR-0054): domain bildirimleri, saat
//! portları, üretilen CDC köprüleri ve `@timing` / `@false_path` /
//! `@multicycle` niteliklerinden araçtan bağımsız bir kısıt modeli
//! kurar. Metin üretimi (`.sdc` / `.xdc`) `volt-sdc-emit`'tedir; bu
//! modül yalnız ANLAM taşır ve iki tanı üretir:
//!
//! * **E0017** — desteklenmeyen ya da tutarsız kısıt biçimi (bilinmeyen
//!   sinyal, birimsiz gecikme, domain frekansıyla çelişen `@timing`, başka
//!   bir flop'u da seçen hücre deseni — ADR-0154).
//!   Her zaman koşar (`volt check`, LSP, `analyze`): yanlış yazılmış bir
//!   kısıt sessizce yok sayılamaz (UX Anayasası).
//! * **W0022** — saat portunun alanında `frequency` yok, `create_clock`
//!   üretilmedi; ya da bir örneğin saat çıkışı (`p.c0`) frekanslı bir
//!   alanda ama bu modülün dosyasında `create_clock` alamıyor (#514,
//!   ADR-0157). Yalnız kısıt dosyası İSTENDİĞİNDE (`--emit=sdc,xdc`)
//!   raporlanır: SDC istemeyen bir tasarımcıya frekans dayatılmaz.
//!
//! Portlar, register'lar, wire/let'ler ve örnekler modül gövdesinden ada
//! göre toplanır; alt modül örnekleri `örnek/` öneki ile düzleştirilir
//! (Vivado / DC hiyerarşik hücre adı biçimi). Saat portunun alanı ve
//! `sync()` kaynağının saati alan çıkarımından okunur (`DomainResult`,
//! ADR-0153): kaynağın alanı → modülün o alandaki ilk saat portu. Bir
//! örneğin saat çıkışının alanı da oradan (`DomainResult::instance_clocks`,
//! ADR-0150, ADR-0157): çocuğun saat portuna bağlanan `p.c0` modülün bir
//! saat portunun alanındaysa o porttur (saat tamponu), değilse modelde
//! `create_clock` almayan, periyodu köprülere sınır olan bir saattir.
//! Kural tek yerdedir (ADR-0137); kısıt modeli onu yeniden hesaplamaz.
//!
//! Bir register'ın hücre adları (struct register'da alan başına bir ad)
//! ve modülün flop tablosu `cells`'tedir (ADR-0154): nitelik uçları ve
//! `sync()` köprüleri adları oradan alır, çakışan desen E0017'dir.

mod cells;
mod parse;
mod walk;

use std::collections::HashSet;

use volt_ast::{ClockEdge, SourceFile};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};
use volt_span::Span;

use crate::domain::DomainResult;
use crate::resolve::ResolveResult;
use crate::typeck::TypeckResult;

pub use parse::{format_ps, PathKind};

/// Pikosaniye cinsinden bir saniye — periyot hesabı için.
pub const PS_PER_SECOND: u64 = 1_000_000_000_000;

/// Bir kısıtın uç noktası: üretilen SV'deki ad (hiyerarşik önek dâhil,
/// `fb/mem`). Üretici lehçesi bunu `get_ports` / `get_cells` /
/// `get_clocks` çağrısına çevirir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Modül portu (`get_ports`).
    Port(String),
    /// Register'ın SV sinyalleri (`get_cells {ad_reg*}` — Vivado/DC `_reg`
    /// adlandırması): düz register'da bir ad, struct register'da alan başına
    /// bir ad (`p_a`, `p_b`; ADR-0154). Adlar hücre adı tablosundan gelir
    /// (`cells::signal_cells`).
    Cells(Vec<String>),
    /// Struct tipli modül portunun alan portları (`get_ports {cfg_a cfg_b}`):
    /// struct port SV'de alan başına bir porttur (ADR-0077 Karar 5,
    /// ADR-0190).
    Ports(Vec<String>),
    /// Alt modül örneğinin portu (`get_pins {örnek/port}`).
    Pin(String),
    /// Alt modül örneğinin struct tipli portunun alan pinleri
    /// (`get_pins {u/cfg_a u/cfg_b}`, ADR-0190).
    Pins(Vec<String>),
    /// Adlı saat (`get_clocks`).
    Clock(String),
}

impl Target {
    /// Uç noktanın SV adı; struct register'da alan adları boşlukla
    /// (`p_a p_b`).
    pub fn name(&self) -> String {
        match self {
            Target::Port(n) | Target::Pin(n) | Target::Clock(n) => n.clone(),
            Target::Cells(names) | Target::Ports(names) | Target::Pins(names) => names.join(" "),
        }
    }
}

/// Modülün bir saati — saat portu ya da bir örneğin saat çıkışı — ve
/// alanının bilinen zamanlama bilgisi.
#[derive(Debug, Clone)]
pub struct ClockConstraint {
    /// Saat portunun adı — `create_clock -name` ve `get_ports`. Örnek saat
    /// çıkışında Volt'taki adı (`p.c0`, alt örnekte `fab/p.c0`): yorum
    /// satırları ve köprülerin periyot araması.
    pub port: String,
    /// Alan adı: `@Ad` anotasyonu ya da anotasyonsuz portta portun adı (K2).
    pub domain: String,
    pub edge: ClockEdge,
    /// Hz; domain `frequency` ya da `@timing(port = F)` / `>= F`'ten.
    pub freq_hz: Option<u64>,
    /// Frekansın kaynağı (yorum satırı için).
    pub freq_source: Option<FreqSource>,
    /// Port bildirimi; örnek saat çıkışında ilk bağlaması (`p.c0`).
    pub span: Span,
    /// Açık domain bildiriminin adı konumu (W0022 buraya bağlanır).
    pub domain_span: Option<Span>,
    /// Örnek saat çıkışıysa (`p.c0`, ADR-0150) pini ve modülleri; saat
    /// portunda `None`. Bu dosyada `create_clock` almaz (ADR-0157).
    pub instance: Option<InstanceClock>,
}

/// Bir örneğin saat çıkışı (#514, ADR-0157): ebeveynin kısıt dosyasında
/// `create_clock` almaz (pin üstünde saat yazılmaz), periyodu köprülerin
/// sınırıdır; W0022 onu adıyla söyler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceClock {
    /// Hiyerarşik pin (`pll/core_clk`, alt örnekte `fab/p/c0`).
    pub pin: String,
    /// Örneği bildiren modüldeki adı (`p.c0`, önek yok): W0022 onu bu adla
    /// söyler; uyarı hangi modülün dosyasından gelirse gelsin aynıdır.
    pub local: String,
    /// Örneği bildiren modül.
    pub module: String,
    /// Saat portu bu saate bağlanan ilk çocuk modül: kendi kısıt dosyası
    /// saati portunda tanımlar.
    pub child: String,
}

impl ClockConstraint {
    /// Bu dosyada `create_clock` alır mı: periyodu bilinen saat portu.
    pub fn creates_clock(&self) -> bool {
        self.instance.is_none() && self.freq_hz.is_some()
    }

    /// Periyot, pikosaniye (en yakına yuvarlanır); frekans yoksa `None`.
    pub fn period_ps(&self) -> Option<u64> {
        self.freq_hz
            .filter(|&f| f > 0)
            .map(|f| (PS_PER_SECOND * 2 / f).div_ceil(2))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreqSource {
    /// `domain D { frequency = ... }`
    Domain,
    /// `@timing(clk = F)` ya da `@timing(clk >= F)` (alan frekansı yok).
    Timing,
}

/// Tek bir yol kısıtı (`set_false_path`, `set_max_delay`, ...).
#[derive(Debug, Clone)]
pub struct PathRule {
    pub kind: PathKind,
    pub from: Option<Target>,
    pub to: Option<Target>,
    /// Kaynak açıklaması — üretilen dosyada yorum satırı.
    pub comment: String,
    /// Köprü geçişi ise sınıfı ve kaynak saati (ADR-0065 §4.2); kullanıcı
    /// niteliklerinde `None`. `kind` ADR-0054 anlamını (false path)
    /// taşır; hedefli stil komutu bu sınıftan seçer.
    pub crossing: Option<Crossing>,
}

/// Bir köprü geçişinin sınıfı (ADR-0065 §4.2) — hedefli SDC'de komutu
/// belirler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossingClass {
    /// Tek bitlik senkronizör girişi: `sync()`/`sync3()`, req/ack, toggle.
    Control,
    /// Gray kodlu çok bitlik işaretçi (AsyncFifo) — bitler arası çarpıklık önemli.
    Gray,
    /// İşaretçi ya da el sıkışmayla nitelenmiş veri (bellek, handshake verisi).
    Data,
}

/// Köprü geçişi: sınıf ve geçişin KAYNAK saati (üst modül adı). AsyncFifo
/// okuma işaretçisi gibi ters yönlü geçişlerde köprünün `from_clock`'undan
/// farklıdır.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crossing {
    pub class: CrossingClass,
    pub src_clock: Option<String>,
}

/// Ham reset portu bırakma senkronizörünün aşama sayısı — sv-emit
/// `reset_sync::RESET_SYNC_STAGES` ile aynı (ADR-0065 §2); tutarlılığı
/// volt-driver `sdc_emit_tests` hücre adı testi denetler.
pub const RESET_SYNC_STAGES: usize = 2;

/// Ham reset portu bırakma senkronizörü (ADR-0065 §2): sv-emit
/// `rst_sync_<saat>_stage<i>` zinciri.
#[derive(Debug, Clone)]
pub struct ResetChain {
    /// Zinciri besleyen ham reset portu (zincirin modülündeki ad).
    pub raw_port: String,
    /// Zincirin saati (üst modül adı); eşlenemezse `None`.
    pub clock: Option<String>,
    /// Aşama register'ları (hiyerarşik ad, `_reg` eksiz), sırayla.
    pub stages: Vec<String>,
}

/// Üretilen bir CDC köprüsü (sync(), AsyncFifo, ...): kuralları ve
/// XDC `ASYNC_REG` özniteliği alacak senkronizatör register'ları.
#[derive(Debug, Clone)]
pub struct Bridge {
    /// Kısa tür adı: `sync`, `sync3`, `AsyncFifo`, ...
    pub kind: &'static str,
    /// Üretilen SV'deki temel ad (hiyerarşik önek dâhil).
    pub name: String,
    /// Kaynak / hedef saat portu (üst modülün adı); bilinmiyorsa `None`.
    pub from_clock: Option<String>,
    pub to_clock: Option<String>,
    pub rules: Vec<PathRule>,
    /// Senkronizatör zinciri register'ları (hiyerarşik ad, `_reg` eksiz).
    pub async_regs: Vec<String>,
}

/// Bir modülün (üst modül kabul edilerek) tüm kısıtları.
#[derive(Debug, Clone)]
pub struct ModuleConstraints {
    pub module: String,
    pub clocks: Vec<ClockConstraint>,
    /// Asenkron saat grupları: alan başına bir grup, gruptaki saat
    /// portu adları. Tek grup varsa `set_clock_groups` üretilmez.
    pub groups: Vec<Vec<String>>,
    pub bridges: Vec<Bridge>,
    /// Kullanıcı nitelikleri (`@timing(max_delay)`, `@false_path`,
    /// `@multicycle`) — kaynak sırasında.
    pub paths: Vec<PathRule>,
    /// Modülün ham reset portları (`in r : reset(...)`), kaynak sırasında.
    pub raw_resets: Vec<String>,
    /// Ham reset senkronizörleri — modülün kendi ve alt örneklerinin.
    pub reset_chains: Vec<ResetChain>,
}

impl ModuleConstraints {
    /// Frekansı bilinen saat portları (yalnız bunlar `create_clock` alır;
    /// örnek saat çıkışı almaz).
    pub fn defined_clocks(&self) -> impl Iterator<Item = &ClockConstraint> {
        self.clocks.iter().filter(|c| c.creates_clock())
    }

    /// `set_clock_groups`'a giren gruplar: en az bir saati tanımlı
    /// (`create_clock` almış) olanlar; iki gruptan az kaldıysa boş.
    pub fn async_groups(&self) -> Vec<Vec<String>> {
        let groups: Vec<Vec<String>> = self
            .groups
            .iter()
            .map(|g| {
                g.iter()
                    .filter(|p| {
                        self.clocks
                            .iter()
                            .any(|c| &c.port == *p && c.creates_clock())
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .filter(|g| !g.is_empty())
            .collect();
        if groups.len() < 2 {
            Vec::new()
        } else {
            groups
        }
    }
}

/// `collect_constraints` çıktısı.
#[derive(Debug, Default)]
pub struct ConstraintResult {
    /// En az bir saat portu olan her modül için bir giriş (kaynak sırası).
    pub modules: Vec<ModuleConstraints>,
    /// E0017 tanıları — her zaman raporlanır.
    pub diagnostics: Vec<Diagnostic>,
}

impl ConstraintResult {
    /// W0022: frekansı bilinmeyen her alan için bir uyarı (alan
    /// bildirimi ya da anotasyonsuz saat portu başına BİR kez) ve
    /// `create_clock` alamayan frekanslı her örnek saat çıkışı için bir
    /// uyarı (ilk bağlaması başına BİR kez, ADR-0157). Frekanssız örnek
    /// saati yeni uyarı almaz: bağlandığı çocuk saat portunun alanı
    /// frekanssızdır ve onun W0022'si söyler. Yalnız kısıt dosyası
    /// istendiğinde çağrılır.
    pub fn missing_frequency_warnings(&self) -> Vec<Diagnostic> {
        let mut seen: HashSet<(u32, u32, u32)> = HashSet::new();
        let mut out = Vec::new();
        for m in &self.modules {
            for c in &m.clocks {
                let (anchor, diag) = match (&c.instance, c.freq_hz) {
                    (None, None) => (
                        c.domain_span.unwrap_or(c.span),
                        missing_frequency(c, &m.module),
                    ),
                    (Some(inst), Some(hz)) => (c.span, instance_clock(c, inst, hz)),
                    (None, Some(_)) | (Some(_), None) => continue,
                };
                if seen.insert((anchor.file.0, anchor.start, anchor.end)) {
                    out.push(diag);
                }
            }
        }
        out
    }
}

/// W0022, örnek saat çıkışı (ADR-0157): saatin frekansı var, ama örneği
/// bildiren modülün dosyası onu bir pin üstünde tanımlayamaz.
fn instance_clock(c: &ClockConstraint, inst: &InstanceClock, hz: u64) -> Diagnostic {
    let (name, module, child) = (&inst.local, &inst.module, &inst.child);
    // Örnek ve port adı tanımlayıcıdır: `p.c0`'da tek nokta vardır.
    let pin = name.replace('.', "/");
    let mut diag = Diagnostic::warning(
        ErrorCode::W0022,
        lstr!(en: "instance clock '{name}' gets no create_clock in the constraint files of '{module}'";
              tr: "'{name}' örnek saati '{module}' modülünün kısıt dosyalarında create_clock almıyor"),
        LabeledSpan::primary(
            c.span,
            lstr!(en: "clock of domain '{}' ({hz} Hz); bridges clocked by it get its period", c.domain;
                  tr: "'{}' alanının saati ({hz} Hz); onunla çalışan köprüler periyodunu alır", c.domain),
        ),
        lstr!(en: "Volt has no way to do this today: it writes create_clock on ports, not on the pin of an instance. Time the registers on '{name}' with the constraint files of '{child}', where it is a clock port, or add a create_clock on pin '{pin}' to a constraint file of your own";
              tr: "Volt'ta bunun bugün bir yolu yok: create_clock'u portlara yazar, bir örneğin pinine yazmaz. '{name}' saatindeki register'ları '{child}' modülünün kısıt dosyalarıyla zamanlayın (orada bir saat portudur) ya da kendi kısıt dosyanıza '{pin}' pini için bir create_clock ekleyin"),
    )
    .with_note(
        NoteKind::Reason,
        lstr!(en: "a register without a defined clock is not timed; in the files of '{module}' the timing tool leaves the paths between registers on '{name}' unconstrained";
              tr: "tanımlı saati olmayan register zamanlanmaz; '{module}' dosyalarında zamanlama aracı '{name}' saatindeki register'lar arasındaki yolları kısıtsız bırakır"),
    );
    if let Some(ds) = c.domain_span {
        diag = diag.with_secondary(
            ds,
            lstr!(en: "frequency declared here"; tr: "frekans burada bildirildi"),
        );
    }
    diag
}

fn missing_frequency(c: &ClockConstraint, module: &str) -> Diagnostic {
    let (message, label) = if c.domain_span.is_some() {
        (
            lstr!(en: "domain '{}' has no frequency; no create_clock emitted for '{}'", c.domain, c.port;
                  tr: "'{}' alanının frekansı yok; '{}' için create_clock üretilmedi", c.domain, c.port),
            lstr!(en: "add 'frequency = ...' to this domain"; tr: "bu alana 'frequency = ...' ekleyin"),
        )
    } else {
        (
            lstr!(en: "clock port '{}' has no frequency; no create_clock emitted", c.port;
                  tr: "'{}' saat portunun frekansı yok; create_clock üretilmedi", c.port),
            lstr!(en: "no domain declares a frequency for this clock"; tr: "bu saat için frekans bildiren bir alan yok"),
        )
    };
    let mut diag = Diagnostic::warning(
        ErrorCode::W0022,
        message,
        LabeledSpan::primary(c.domain_span.unwrap_or(c.span), label),
        lstr!(en: "declare it in the domain ('domain {} {{ clock = posedge, frequency = 100.mhz }}') or on the module ('@timing({} = 100.mhz)')", c.domain, c.port;
              tr: "alanda bildirin ('domain {} {{ clock = posedge, frequency = 100.mhz }}') ya da modülde ('@timing({} = 100.mhz)')", c.domain, c.port),
    )
    .with_note(
        NoteKind::Reason,
        lstr!(en: "a create_clock needs a period; the timing tool will treat '{}' as unconstrained", c.port;
              tr: "create_clock bir periyot ister; zamanlama aracı '{}' portunu kısıtsız sayacak", c.port),
    );
    if c.domain_span.is_some() {
        diag = diag.with_note(
            NoteKind::Note,
            lstr!(en: "module '{module}' uses this domain on port '{}'", c.port;
                  tr: "'{module}' modülü bu alanı '{}' portunda kullanıyor", c.port),
        );
    }
    diag
}

/// Birimdeki her saatli modül için kısıt modeli kurar; E0017 tanıları
/// `diagnostics`'te döner.
/// `tyck`: portların saat/reset sınıfı (`port_class`, takma ad dahil,
/// #234). `dom`: saat portlarının ve `sync()` kaynaklarının alanı
/// (ADR-0153; tasarıma yazılmayan `match` kolu bir register'ın alanını
/// orada da belirlemez).
pub fn collect_constraints(
    ast: &SourceFile,
    res: &ResolveResult,
    tyck: &TypeckResult,
    dom: &DomainResult,
) -> ConstraintResult {
    walk::collect(ast, res, tyck, dom)
}

/// Yalnız tanılar (sürücü `check`, LSP ve `analyze` için kısayol).
pub fn check_constraints(
    ast: &SourceFile,
    res: &ResolveResult,
    tyck: &TypeckResult,
    dom: &DomainResult,
) -> Vec<Diagnostic> {
    collect_constraints(ast, res, tyck, dom).diagnostics
}
