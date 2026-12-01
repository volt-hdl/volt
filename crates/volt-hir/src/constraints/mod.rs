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
//!   üretilmedi. Yalnız kısıt dosyası İSTENDİĞİNDE (`--emit=sdc,xdc`)
//!   raporlanır: SDC istemeyen bir tasarımcıya frekans dayatılmaz.
//!
//! Portlar, register'lar, wire/let'ler ve örnekler modül gövdesinden ada
//! göre toplanır; alt modül örnekleri `örnek/` öneki ile düzleştirilir
//! (Vivado / DC hiyerarşik hücre adı biçimi). Saat portunun alanı ve
//! `sync()` kaynağının saati alan çıkarımından okunur (`DomainResult`,
//! ADR-0153): kaynağın alanı → modülün o alandaki ilk saat portu. Kural
//! tek yerdedir (ADR-0137); kısıt modeli onu yeniden hesaplamaz.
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
    /// Alt modül örneğinin portu (`get_pins {örnek/port}`).
    Pin(String),
    /// Adlı saat (`get_clocks`).
    Clock(String),
}

impl Target {
    /// Uç noktanın SV adı; struct register'da alan adları boşlukla
    /// (`p_a p_b`).
    pub fn name(&self) -> String {
        match self {
            Target::Port(n) | Target::Pin(n) | Target::Clock(n) => n.clone(),
            Target::Cells(names) => names.join(" "),
        }
    }
}

/// Modülün bir saat portu ve alanının bilinen zamanlama bilgisi.
#[derive(Debug, Clone)]
pub struct ClockConstraint {
    /// Saat portunun adı — `create_clock -name` ve `get_ports`.
    pub port: String,
    /// Alan adı: `@Ad` anotasyonu ya da anotasyonsuz portta portun adı (K2).
    pub domain: String,
    pub edge: ClockEdge,
    /// Hz; domain `frequency` ya da `@timing(port = F)` / `>= F`'ten.
    pub freq_hz: Option<u64>,
    /// Frekansın kaynağı (yorum satırı için).
    pub freq_source: Option<FreqSource>,
    /// Port bildirimi.
    pub span: Span,
    /// Açık domain bildiriminin adı konumu (W0022 buraya bağlanır).
    pub domain_span: Option<Span>,
}

impl ClockConstraint {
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
    /// Frekansı bilinen saat portları (yalnız bunlar `create_clock` alır).
    pub fn defined_clocks(&self) -> impl Iterator<Item = &ClockConstraint> {
        self.clocks.iter().filter(|c| c.freq_hz.is_some())
    }

    /// `set_clock_groups`'a giren gruplar: en az bir saati tanımlı
    /// olanlar; iki gruptan az kaldıysa boş.
    pub fn async_groups(&self) -> Vec<Vec<String>> {
        let groups: Vec<Vec<String>> = self
            .groups
            .iter()
            .map(|g| {
                g.iter()
                    .filter(|p| {
                        self.clocks
                            .iter()
                            .any(|c| &c.port == *p && c.freq_hz.is_some())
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
    /// bildirimi ya da anotasyonsuz saat portu başına BİR kez). Yalnız
    /// kısıt dosyası istendiğinde çağrılır.
    pub fn missing_frequency_warnings(&self) -> Vec<Diagnostic> {
        let mut seen: HashSet<(u32, u32, u32)> = HashSet::new();
        let mut out = Vec::new();
        for m in &self.modules {
            for c in m.clocks.iter().filter(|c| c.freq_hz.is_none()) {
                let anchor = c.domain_span.unwrap_or(c.span);
                if !seen.insert((anchor.file.0, anchor.start, anchor.end)) {
                    continue;
                }
                out.push(missing_frequency(c, &m.module));
            }
        }
        out
    }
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
