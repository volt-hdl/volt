//! Volt AST → SystemVerilog üretimi (F0, string template).
//!
//! Bağlayıcı referans: docs/spec/sv-mapping.md. CIRCT yok — F3'te
//! volt-lower devralacak. Tip bilgisi kaba çıkarımla gelir (F2'de HIR
//! düzeltecek); belirsizlikte E2005 üretilir, tahmin edilmez.

// ADR-0098: enum'a yeni varyant eklenince ele alınmayan her yer derleyici uyarısıyla görünsün.
#![warn(clippy::wildcard_enum_match_arm)]

mod alias;
mod builtin_data;
mod builtin_prim;
mod child_reset;
mod const_array;
mod const_leaf;
mod enums;
mod expr;
mod flop_audit;
mod generate;
mod inline;
mod instance;
mod let_width;
mod loop_width;
mod match_expr;
mod past;
mod reach;
mod reset_sync;
mod sby;
mod scope;
pub mod sim;
mod sim_contract;
mod sim_script;
mod sim_trace;
mod sim_width;
mod structs;
mod sv_collisions;
mod sv_names;
mod sv_region;
mod sva;
mod sync_capture;
mod template;
mod trit;
mod trit_shape;
mod unfoldable;
mod waves;
// Yalnız testlerin açtığı gölgeler: sabit değer (ADR-0171), genişlik
// (#407 Aşama 1, ADR-0136) ve IR'nin bildirimleri (ADR-0186).
#[cfg(feature = "const-shadow")]
pub mod const_shadow;
#[cfg(feature = "ir-shadow")]
pub mod ir_shadow;
#[cfg(feature = "width-shadow")]
pub mod width_shadow;

use std::collections::{HashMap, HashSet};

use volt_ast::builtin::BuiltinPrim;
pub use volt_ast::checked::CheckedTypes;
use volt_ast::generated_text::source_comment;
use volt_ast::sync_names::SyncNames;
use volt_ast::{
    ArrayLitKind, Block, BlockStmt, ClockEdge, ElseBranch, Expr, ExprKind, Idx, IfStmt, ItemKind,
    LValue, LValueSuffix, MatchArmBody, MatchStmt, ModuleDecl, OnBlock, OnTrigger, Pattern,
    PatternKind, PortDir, ResetPolarity, ResetSync, SourceFile, StmtKind, TypeRef, TypeRefKind,
};
use volt_diagnostics::{lstr, Applicability, Diagnostic, ErrorCode, LabeledSpan, Suggestion};
use volt_span::{FileId, Span};

pub use const_array::ConstArrayStyle;
pub use expr::Sig;
pub use reach::{instance_children, instance_subtree, reachable_modules};
pub use sby::{sby_config, sby_config_tasks, SbyEngine, SbyExterns, SbyMode, SbyOptions, SbyTask};
pub use sim::{
    collect_sim_ports, find_module, load_config_vlt, run_testbench_cpp, run_testbench_cpp_with,
    test_testbench_cpp, test_testbench_cpp_traced, test_testbench_cpp_with, SimPort, SimReset,
    TbAssertKind, TbPortCheck, TbStep, TbTest, TbValue,
};
pub use sim_contract::uses_sim_contracts;
pub use sva::{
    is_obligation, sub_instance_macro, AutoProp, CoverReach, SvaFile, SvaMode, SvaProp,
    UnclockedContracts, COVER_HARNESS_STEPS,
};
pub use waves::{
    filter_text, gtkw_text, WaveInfo, WaveModule, WaveSession, WaveSignal, WaveTable, WaveTrace,
    GTKW_MARKER,
};

pub const VOLT_VERSION: &str = "0.1.27";

/// Sürüm ve ikilinin derlendiği commit'in kısaltması, `0.1.0 (a1b2c3d)`;
/// commit bilinmiyorsa yalnız sürüm (ADR-0104, `build.rs`). `volt
/// --version` ve üretilen SV/SDC başlıkları bunu yazar.
pub const VOLT_VERSION_TEXT: &str = env!("VOLT_VERSION_TEXT");

mod version_text;
pub use version_text::{short_commit, version_text};

/// Reset üretim varyantı (sv-mapping.md §7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResetCfg {
    pub(crate) sync: ResetSync, // None → reset yok
    pub(crate) polarity: ResetPolarity,
    /// Ham reset portundan üretilen bırakma senkronizörünün çıkışı
    /// (ADR-0065 §2, `rst_sync_<saat>_stage1`); `None` → otomatik port.
    pub(crate) synced: Option<String>,
}

impl ResetCfg {
    const DEFAULT: ResetCfg = ResetCfg {
        sync: ResetSync::Sync,
        polarity: ResetPolarity::ActiveHigh,
        synced: None,
    };

    pub(crate) fn is_none(&self) -> bool {
        self.sync == ResetSync::None
    }

    /// Otomatik reset portunun adı (polariteye göre).
    pub(crate) fn port_name(&self) -> &'static str {
        match self.polarity {
            ResetPolarity::ActiveHigh => "rst",
            ResetPolarity::ActiveLow => "rst_n",
        }
    }

    /// Alanın register'larını sıfırlayan sinyal: zincir çıkışı ya da port.
    pub(crate) fn signal(&self) -> &str {
        self.synced.as_deref().unwrap_or(self.port_name())
    }

    pub(crate) fn condition(&self) -> String {
        match self.polarity {
            ResetPolarity::ActiveHigh => self.signal().to_string(),
            ResetPolarity::ActiveLow => format!("!{}", self.signal()),
        }
    }

    fn async_sensitivity(&self) -> String {
        match (self.sync, self.polarity) {
            (ResetSync::Async, ResetPolarity::ActiveHigh) => {
                format!(" or posedge {}", self.signal())
            }
            (ResetSync::Async, ResetPolarity::ActiveLow) => {
                format!(" or negedge {}", self.signal())
            }
            _ => String::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct DomainInfo {
    pub(crate) edge: ClockEdge,
    pub(crate) reset: ResetCfg,
}

impl DomainInfo {
    /// Spec varsayılanı: `domain` bildiriminde yazılmayan anahtarlar ve
    /// açıklamasız saat portunun örtük alanı (domain-inference.md K2):
    /// `posedge`, senkron aktif-yüksek reset (sv-mapping.md:154 "Varsayılan:
    /// senkron reset, aktif-yüksek"; §7 tablosu :273).
    pub(crate) const SPEC_DEFAULT: DomainInfo = DomainInfo {
        edge: ClockEdge::Posedge,
        reset: ResetCfg::DEFAULT,
    };

    /// Flop'un örneklediği kenar (ADR-0098 eki 2). Kenarsız alan
    /// (`clock = none`) flop zamanlayamaz: ön uç E3016 verir, flop
    /// denetimi (`flop_audit`) üretimden önce reddeder.
    pub(crate) fn flop_edge(&self) -> &'static str {
        match self.edge {
            ClockEdge::Posedge => "posedge",
            ClockEdge::Negedge => "negedge",
            ClockEdge::None => unreachable!(
                "kenarsız alanda flop üretilemez; flop_audit bunu üretimden önce reddeder"
            ),
        }
    }
}

/// `sync()`/`sync3()` köprüsünün hedefi: `dest = sync(..)` ataması ya da
/// `let dest = sync(..)` bağlaması (ADR-0090 §3).
#[derive(Clone, Copy)]
struct SyncTarget<'s> {
    dest: &'s str,
    /// Hedef indeksli/dilimli mi (`y[0] = sync(..)`, E0003)?
    sliced: bool,
    rhs: Idx<Expr>,
}

/// Modülün bir saat portu: adı, `@Domain` anotasyonu ve alan bilgisi.
#[derive(Debug, Clone)]
pub(crate) struct ClockPort {
    pub(crate) name: String,
    pub(crate) domain: Option<String>,
    pub(crate) info: DomainInfo,
    /// Alanını besleyen ham reset portu (ADR-0065 §1); varsa
    /// `info.reset.synced` bu saatin zincir çıkışıdır.
    pub(crate) raw_reset: Option<reset_sync::RawReset>,
}

/// Benzersiz reset portları, saat portu sırası korunarak (ada göre teklenir).
fn reset_port_set(clocks: &[ClockPort]) -> Vec<ResetCfg> {
    let mut out: Vec<ResetCfg> = Vec::new();
    for clock in clocks {
        let cfg = &clock.info.reset;
        // Ham portla beslenen alan otomatik port almaz (ADR-0065 §1).
        if cfg.is_none() || cfg.synced.is_some() {
            continue;
        }
        if !out.iter().any(|c| c.port_name() == cfg.port_name()) {
            out.push(cfg.clone());
        }
    }
    out
}

/// `on <clk>` bloğunun alanı: tetikleyen saat portundan. Tetikleyici
/// saat portu değilse alan kaynaktan türetilemez (ADR-0098 eki 2): flop
/// denetimi (`flop_audit`) bunu üretimden önce reddeder.
fn domain_of_trigger(clocks: &[ClockPort], on: &OnBlock) -> DomainInfo {
    let name = match &on.trigger {
        OnTrigger::Clock(n) | OnTrigger::Reset(n) => n.text.as_str(),
        OnTrigger::Error => unreachable!("tetikleyicisiz 'on' bloğunu flop_audit reddeder"),
    };
    match clocks.iter().find(|c| c.name == name) {
        Some(c) => c.info.clone(),
        None => unreachable!("'on {name}': saat portu değil; flop_audit reddeder"),
    }
}

/// `sync(..)` / `sync3(..)` çağrısı mı (köprü üreten ifade)?
fn is_sync_call(ast: &SourceFile, e: Idx<Expr>) -> bool {
    matches!(&ast.exprs[e].kind,
        ExprKind::Call { callee, .. } if matches!(path_single(ast, *callee), Some("sync" | "sync3")))
}

/// Modülün bir adını (port, sinyal, örnek, saat) ya da bir yerleşiği
/// adlandırabilen tek parçalı yolun adı; takma adla bağlanmış yol kök
/// öğedir ve yerel ad sayılmaz (`SourceFile::local_name`, ADR-0181).
fn path_single(ast: &SourceFile, idx: Idx<Expr>) -> Option<&str> {
    ast.local_name(idx)
}

/// `text` içinde `name` tanımlayıcısının tam sözcük geçiş sayısı.
fn count_ident(text: &str, name: &str) -> usize {
    let is_ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.match_indices(name)
        .filter(|&(i, _)| {
            let before = text[..i].chars().next_back();
            let after = text[i + name.len()..].chars().next();
            !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
        })
        .count()
}

/// Kullanılmayan otomatik reset portlarının satırı Verilator
/// `UNUSEDSIGNAL` susturmasıyla sarılır (ADR-0076); port kalır.
fn silence_unused_resets(ports_block: String, unused: &[&str]) -> String {
    if unused.is_empty() {
        return ports_block;
    }
    let mut out: Vec<String> = Vec::new();
    for line in ports_block.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let is_unused = matches!(tokens.as_slice(), ["input", "logic", name]
            if unused.contains(&name.trim_end_matches(',')));
        if is_unused {
            out.push(
                "    // domain reset kept in the interface; no register here uses it".to_string(),
            );
            out.push("    // verilator lint_off UNUSEDSIGNAL".to_string());
            out.push(line.to_string());
            out.push("    // verilator lint_on UNUSEDSIGNAL".to_string());
        } else {
            out.push(line.to_string());
        }
    }
    out.join("\n")
}

/// Reset değeri olarak sıfır literali (§10 boyutlandırması).
fn zero_of(sig: Sig) -> String {
    match (sig.width, sig.signed) {
        (1, _) => "1'b0".to_string(),
        (w, false) => format!("{w}'d0"),
        (w, true) => format!("{w}'sd0"),
    }
}

/// Senkronizatör aşamaları için always_ff bloğu (§4 reset varyantları).
fn sync_always_ff(clk: &str, info: &DomainInfo, chain: &[(String, String)], zero: &str) -> String {
    let edge = info.flop_edge();
    let cfg = &info.reset;
    let mut out = String::new();
    if cfg.is_none() {
        out.push_str(&format!("    always_ff @({edge} {clk}) begin\n"));
        for (lhs, rhs) in chain {
            out.push_str(&format!("        {lhs} <= {rhs};\n"));
        }
        out.push_str("    end");
    } else {
        out.push_str(&format!(
            "    always_ff @({edge} {clk}{}) begin\n",
            cfg.async_sensitivity()
        ));
        out.push_str(&format!("        if ({}) begin\n", cfg.condition()));
        for (lhs, _) in chain {
            out.push_str(&format!("            {lhs} <= {zero};\n"));
        }
        out.push_str("        end else begin\n");
        for (lhs, rhs) in chain {
            out.push_str(&format!("            {lhs} <= {rhs};\n"));
        }
        out.push_str("        end\n    end");
    }
    out
}

/// Verilator'ın C++ sözcüğü saydığı port adı (ADR-0078): SV geçerlidir ama
/// üst modülde Verilator portu `__SYM__<ad>` diye adlandırır ve varsayılan
/// açık SYMRSVDWORD uyarısıyla durur. Bildirim susturmayla sarılır.
fn verilator_cpp_word_port(name: &str, decl: String) -> String {
    if !volt_ast::reserved::is_verilator_cpp_word(name) {
        return decl;
    }
    format!(
        "    // C++ word: as a Verilator top-level port this is __SYM__{name}\n    \
         // verilator lint_off SYMRSVDWORD\n\
         {decl}\n    \
         // verilator lint_on SYMRSVDWORD"
    )
}

/// SV + SVA çıktısı (F4a). `source` kaynak metni — SVA yorumlarındaki
/// satır numaraları buradan hesaplanır.
#[derive(Debug)]
pub struct EmitOutput {
    /// Tüm modüller tek metinde (kaynak sırası) — `--single-file`,
    /// simülasyon ve formal akışı bunu kullanır.
    pub sv: String,
    /// Modül başına bağımsız SV dosyası içeriği (ADR-0024): dosya adı =
    /// modül adı, DECLFILENAME susar.
    pub modules: Vec<SvModule>,
    /// Ayrı modda kontratlı her modül için bir .sva içeriği.
    pub sva_files: Vec<SvaFile>,
    /// Üretilen her property'nin kimliği (F4b — sby FAIL eşlemesi).
    pub sva_props: Vec<SvaProp>,
    /// Kontratı olup saat portu olmayan modüller (yalnız `SvaMode::
    /// Immediate`, ADR-0097): formal akış bunları örnekleyemez. Tanıyı
    /// (E5005) sürücü, çıktı kümesi süzüldükten SONRA üretir — örneklenmeyen
    /// kütüphane modülü sahte hata vermesin.
    pub unclocked_contracts: Vec<UnclockedContracts>,
    /// İki ve daha çok saat portlu modüller — `.sby` dosyasına
    /// `multiclock on` eklenmesi için (ADR-0027, clk2fflogic akışı).
    pub multiclock_modules: Vec<String>,
    /// Enum/Trit sinyalleri ve örnek hiyerarşisi — dalga formu oturumu
    /// (ADR-0092). Üretilen SV'yi etkilemez.
    pub waves: WaveInfo,
    pub diagnostics: Vec<Diagnostic>,
}

/// Tek modülün SV dosyası (ADR-0024).
#[derive(Debug, Clone)]
pub struct SvModule {
    pub name: String,
    pub sv: String,
    /// Başlıksız modül gövdesi — birleşik metin ([`unit_sv`]) bundan
    /// kurulur; çıktı kümesi süzülünce yeniden kurmak için saklanır.
    pub body: String,
    /// Başlığın altındaki dosya notu (`--emit=sva` yükümlülük makroları,
    /// ADR-0097); yoksa boş. Birleşik metinde birim başlığına toplanır.
    pub notes: String,
}

/// Birleşik (tek dosya) SV metni: birim başlığı + modül gövdeleri
/// (kaynak sırası). `--single-file`, simülasyon ve formal bunu kullanır.
pub fn unit_sv(source_name: &str, modules: &[SvModule]) -> String {
    let bodies: Vec<&str> = modules.iter().map(|m| m.body.as_str()).collect();
    let mut sv = header(source_name);
    for m in modules.iter().filter(|m| !m.notes.is_empty()) {
        sv.push('\n');
        sv.push_str(&m.notes);
    }
    sv.push('\n');
    sv.push_str(&bodies.join("\n"));
    sv.push('\n');
    sv.push_str("`default_nettype wire\n");
    sv
}

/// Derleme birimindeki bir kaynak dosya — SVA yorumlarındaki
/// `dosya:satır` bilgisi span'in dosyasına göre buradan bulunur.
#[derive(Debug, Clone, Copy)]
pub struct SourceText<'a> {
    pub file: FileId,
    pub name: &'a str,
    pub text: &'a str,
}

/// Birim dosyalarından emit girdisi: `names` bağımlılık sırasıyla (ana
/// dosya SONDA, `LoadedUnit::source_names`); dönen listede ana dosya
/// İLK sıradadır (yedek kaynak). Sürücü ve LSP aynı listeyi kurar.
pub fn unit_source_texts<'a>(
    names: &'a [(FileId, String)],
    map: &'a volt_span::SourceMap,
) -> Vec<SourceText<'a>> {
    let mut sources: Vec<SourceText<'a>> = names
        .iter()
        .map(|(fid, name)| SourceText {
            file: *fid,
            name,
            text: map.source(*fid),
        })
        .collect();
    sources.rotate_right(1);
    sources
}

/// Çıktı üretmeden emit doğrulaması (ADR-0070): `volt check` ve LSP,
/// `volt build`'in varsayılan emit'inin tanılarını aynen görür (SV
/// eşlemesi henüz olmayan yapılar dahil). Üretilen SV atılır. `checked`
/// sürücünün `emit_unit`'e verdiği tablodur (ADR-0141): Trit aritmetiğinin
/// genişliği ondan okunur (#463, ADR-0145), editör de aynı cevabı görür.
pub fn validate_unit(
    ast: &SourceFile,
    source_name: &str,
    sources: &[SourceText<'_>],
    checked: &CheckedTypes,
) -> Vec<Diagnostic> {
    emit_unit(
        ast,
        source_name,
        sources,
        SvaMode::None,
        ConstArrayStyle::default(),
        checked,
    )
    .diagnostics
}

/// Çoklu dosya derleme birimi (ADR-0042): `sources` birimdeki tüm
/// dosyalar, `source_name` ana dosyanın adı (birleşik çıktı başlığı).
/// `checked` tip denetiminin `ast`'e verdiği genişlik ve işaret
/// (`TypeckResult::checked_types`, ADR-0141): `prev()`'in yardımcı
/// register'ı ve değeri onu okur (#413).
pub fn emit_unit(
    ast: &SourceFile,
    source_name: &str,
    sources: &[SourceText<'_>],
    mode: SvaMode,
    const_array_style: ConstArrayStyle,
    checked: &CheckedTypes,
) -> EmitOutput {
    // ADR-0081 Karar 12.4: fn gövdeleri tanımda, çağrı sayısından
    // bağımsız bir kez doğrulanır; doğrulanamayanın çağrıları açılmaz.
    let (invalid_fns, fn_diags) =
        validate_functions(ast, source_name, sources, const_array_style, checked);
    // ADR-0081: fn çağrıları çağrı yerinde açılır (struct indirgemesinden
    // ÖNCE); çağrı yoksa özgün AST (çıktı byte-aynı).
    let (inlined, inline_diags) = inline::lower(ast, &invalid_fns);
    let no_inline = inline::InlineNotes::default();
    let (ast, inline_notes) = match &inlined {
        Some(l) => (&l.ast, &l.notes),
        None => (ast, &no_inline),
    };
    // ADR-0077: struct tipli sinyaller yaprak sinyallere indirgenir; struct
    // kullanmayan birimde özgün AST (çıktı byte-aynı).
    let (lowered, struct_diags) = structs::lower(ast, &inline_notes.global_paths);
    let no_notes = structs::StructNotes::default();
    let (ast, struct_notes) = match &lowered {
        Some(l) => (&l.ast, &l.notes),
        None => (ast, &no_notes),
    };
    let mut emitter = new_emitter(
        ast,
        source_name,
        sources,
        mode,
        const_array_style,
        struct_notes,
        inline_notes,
        checked,
    );
    let mut diagnostics = fn_diags;
    diagnostics.extend(inline_diags);
    diagnostics.extend(struct_diags);
    emitter.diagnostics = diagnostics;
    // ADR-0098 eki 2: her flop'un kenarı ve reset dalı kaynaktan
    // türetilebiliyor mu — üretimden ÖNCE; türetilemiyorsa hiçbir modül
    // üretilmez (üretici varsayım yapmaz).
    if !emitter.audit_flops() {
        return EmitOutput {
            sv: String::new(),
            modules: Vec::new(),
            sva_files: Vec::new(),
            sva_props: Vec::new(),
            unclocked_contracts: Vec::new(),
            multiclock_modules: Vec::new(),
            waves: Default::default(),
            diagnostics: emitter.diagnostics,
        };
    }
    // ADR-0078: SV anahtar sözcüğü olan adlar (E1013) — bütün modüllerin
    // kesin denetimi emit'ten ÖNCE: alt modülün portu üst modülün örnek
    // bağlantısında (`.table(a)`) daha önce görünür, güvenlik ağı onu
    // modül sırasına bağlı olarak ikinci kez bildirmesin.
    emitter.audit_unit_names();

    let mut file_notes = emitter.obligation_notes();
    let mut per_module = Vec::new();
    let mut multiclock_modules = Vec::new();
    // Ana dosya (ADR-0042): kaynak listesinin ilki.
    let main_file = sources.first().map(|s| s.file);
    for &item_idx in &ast.items {
        let item = &ast.items_arena[item_idx];
        if let ItemKind::Module(module) = &item.kind {
            // ADR-0111 (#143): hiç örneklenmemiş generic şablonun SV'si
            // yazılmaz; ana dosyadaysa W1006.
            if let Some(warning) = template::skip(module, item.span.file, main_file) {
                emitter.diagnostics.extend(warning);
                continue;
            }
            if sva::is_multiclock(&emitter.collect_clock_ports(module)) {
                multiclock_modules.push(module.name.text.clone());
            }
            let body = emitter.emit_module(module, item.doc.as_deref());
            #[cfg(feature = "ir-shadow")]
            emitter.note_ir_shadow(module);
            emitter.record_waves(module, &body);
            emitter.audit_emitted_text(module, &body);
            emitter.audit_duplicate_decls(module, &body);
            // ADR-0024: her modül kendi dosyasında; başlık o modülün
            // kaynak dosyasını gösterir.
            let origin = emitter.source_name_of(item.span.file);
            let notes = file_notes.remove(&module.name.text).unwrap_or_default();
            let mut sv = header_for(origin, Some(&module.name.text));
            if !notes.is_empty() {
                sv.push('\n');
                sv.push_str(&notes);
            }
            sv.push('\n');
            sv.push_str(&body);
            sv.push('\n');
            sv.push_str("`default_nettype wire\n");
            per_module.push(SvModule {
                name: module.name.text.clone(),
                sv,
                body,
                notes,
            });
        }
    }

    // ADR-0152 C2: çocuğun otomatik reset portuna bağlanan zincir, çocuğun
    // o portu okuyan flop'larından birinin saatine ait mi — üretilen SV'den.
    let bodies: HashMap<&str, &str> = per_module
        .iter()
        .map(|m| (m.name.as_str(), m.body.as_str()))
        .collect();
    let chain_errors = child_reset::check(&emitter.child_resets, &bodies);
    emitter.diagnostics.extend(chain_errors);

    let waves = emitter.wave_info();
    EmitOutput {
        sv: unit_sv(source_name, &per_module),
        modules: per_module,
        sva_files: emitter.sva_files,
        sva_props: emitter.sva_props,
        unclocked_contracts: emitter.unclocked_contracts,
        multiclock_modules,
        waves,
        diagnostics: emitter.diagnostics,
    }
}

/// Emitter'ı kurar (asıl emit ve fn doğrulaması aynı kurulumu kullanır).
/// Tip denetiminin tablosu zorunlu argümandır: üretici tablosuz kurulmaz
/// (ADR-0141 Karar 5).
#[allow(clippy::too_many_arguments)]
fn new_emitter<'a>(
    ast: &'a SourceFile,
    source_name: &'a str,
    sources: &'a [SourceText<'a>],
    mode: SvaMode,
    const_array_style: ConstArrayStyle,
    struct_notes: &'a structs::StructNotes,
    inline_notes: &'a inline::InlineNotes,
    checked: &'a CheckedTypes,
) -> Emitter<'a> {
    Emitter {
        ast,
        diagnostics: Vec::new(),
        domains: collect_domains(ast),
        symbols: HashMap::new(),
        flex_lets: HashMap::new(),
        flex_demand: HashMap::new(),
        flex_decls: Vec::new(),
        trits: HashSet::new(),
        array_dims: HashMap::new(),
        packed_arrays: HashMap::new(),
        packed_lits: HashMap::new(),
        builtin_insts: HashMap::new(),
        user_insts: HashMap::new(),
        consts: collect_consts(ast),
        const_array_style,
        array_consts_used: Vec::new(),
        loop_vars: Vec::new(),
        loop_width: Vec::new(),
        root_paths: scope::root_scoped_paths(ast)
            .into_iter()
            .chain(inline_notes.global_paths.iter().copied())
            .chain(struct_notes.root_paths.iter().copied())
            .collect(),
        pre_decls: Vec::new(),
        bus_wires: HashMap::new(),
        sources,
        source_name,
        sva_mode: mode,
        sva_files: Vec::new(),
        sva_props: Vec::new(),
        unclocked_contracts: Vec::new(),
        past_regs: HashMap::new(),
        sim_dpi: sim_contract::SimDpiUse::default(),
        enum_used: Vec::new(),
        enum_sigs: HashMap::new(),
        wave_modules: Vec::new(),
        struct_notes,
        inline_notes,
        checked,
        inline_headers_done: HashSet::new(),
        self_sizing: HashSet::new(),
        pushed: None,
        inferred_target: false,
        inverted_at: HashMap::new(),
        narrowed: 0,
        region: None,
        whole_shl: None,
        enclosed: false,
        written: 0,
        measuring: false,
        cuts: HashMap::new(),
        module_name: String::new(),
        sv_name_reported: HashSet::new(),
        sync_bridges: Vec::new(),
        sync_names: SyncNames::default(),
        child_resets: Vec::new(),
        helper_taken: HashSet::new(),
        mid_trace: Vec::new(),
        const_leaves: const_leaf::collect(ast)
            .into_iter()
            .chain(
                struct_notes
                    .const_leaves
                    .iter()
                    .map(|(&e, leaf)| (e, leaf.clone())),
            )
            .collect(),
        proc: match_expr::ProcScope::default(),
        ternary_depth: 0,
        push_arms_of: None,
    }
}

impl Emitter<'_> {
    /// fn açılımının çağrı başlığı (ADR-0081 Karar 12.2): çağrının ilk
    /// telinin üstüne `// <fn>(<argümanlar>) — <dosya>:<satır>`.
    fn inline_header(&mut self, name: &str) -> String {
        let Some(key) = self.inline_notes.header_key(&self.module_name, name) else {
            return String::new();
        };
        if !self.inline_headers_done.insert(key.clone()) {
            return String::new();
        }
        let h = &self.inline_notes.headers[&key];
        let args: Vec<String> = h.args.iter().map(|&a| self.source_snippet(a)).collect();
        let (file, line) = self.location_of(h.call);
        format!(
            "    // {}({}) — {file}:{line}\n",
            h.fn_name,
            args.join(", ")
        )
    }

    /// Span'in kaynak metni, boşlukları tek boşluğa indirgenmiş.
    fn source_snippet(&self, span: Span) -> String {
        let src = self
            .sources
            .iter()
            .find(|s| s.file == span.file)
            .or_else(|| self.sources.first());
        let text = src
            .and_then(|s| s.text.get(span.start as usize..span.end as usize))
            .unwrap_or("…");
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

/// ADR-0081 Karar 12.4: her fn gövdesini, onu ikame kipinde süren
/// sentetik bir modülle bir kez emit eder (metin atılır). Tanımın
/// içine düşen tanılar fn'e aittir; hatalı fn'in çağrıları açılmaz.
fn validate_functions(
    ast: &SourceFile,
    source_name: &str,
    sources: &[SourceText<'_>],
    const_array_style: ConstArrayStyle,
    checked: &CheckedTypes,
) -> (HashSet<String>, Vec<Diagnostic>) {
    let mut invalid = HashSet::new();
    let mut diags = Vec::new();
    let Some((unit, fns)) = inline::validation_unit(ast) else {
        return (invalid, diags);
    };
    // Birimde çağrı kalmadı (iç çağrılar port): açılım notu yok.
    let inline_notes = inline::InlineNotes::default();
    // Struct bildirimi tanıları asıl geçişte raporlanır.
    let (lowered, _) = structs::lower(&unit, &inline_notes.global_paths);
    let no_notes = structs::StructNotes::default();
    let (unit, struct_notes) = match &lowered {
        Some(l) => (&l.ast, &l.notes),
        None => (&unit, &no_notes),
    };
    // Sentetik birim kök AST'nin kopyasıdır: gövdenin ifadeleri aynı
    // indekste ve konumda, tablo onların tip denetimindeki değerini verir
    // (Trit aritmetiği, #463). Eklenen düğümler (portlar, `__c` yolları)
    // tabloda yoktur ya da çağrının değerini taşır. `SvaMode::None`
    // kontrat üretmez, `prev()` sorulmaz.
    let mut emitter = new_emitter(
        unit,
        source_name,
        sources,
        SvaMode::None,
        const_array_style,
        struct_notes,
        &inline_notes,
        checked,
    );
    for &item in &unit.items {
        let ItemKind::Module(m) = &unit.items_arena[item].kind else {
            continue;
        };
        let Some(name) = m.name.text.strip_prefix(inline::VALIDATION_PREFIX) else {
            continue;
        };
        let Some(&(_, fn_span)) = fns.iter().find(|(n, _)| n == name) else {
            continue;
        };
        let before = emitter.diagnostics.len();
        let _ = emitter.emit_module(m, None);
        for d in emitter.diagnostics.drain(before..) {
            let inside = d.primary_span().is_some_and(|l| {
                l.span.file == fn_span.file
                    && l.span.start >= fn_span.start
                    && l.span.end <= fn_span.end
            });
            if !inside {
                continue;
            }
            if !d.code.is_warning() {
                invalid.insert(name.to_string());
            }
            diags.push(d);
        }
    }
    (invalid, diags)
}

/// Kök konum match'inin modül düzeyi süreci (ADR-0083 Karar 10.1).
fn always_comb(case: &[String]) -> String {
    let mut out = String::from("    always_comb begin\n");
    for line in case {
        out.push_str(line);
        out.push('\n');
    }
    out.push_str("    end");
    out
}

/// sv-mapping.md §12 — deterministik başlık (tarih yok).
pub(crate) fn header(source_name: &str) -> String {
    header_for(source_name, None)
}

/// Başlık; modül başına dosyada (ADR-0024) `Module:` satırı da bulunur.
pub(crate) fn header_for(source_name: &str, module: Option<&str>) -> String {
    let source_name = source_comment(source_name);
    let module_line = module.map_or(String::new(), |m| format!("// Module:  {m}\n"));
    format!(
        "// This file was generated by Volt.\n\
         // Source:  {source_name}\n\
         {module_line}\
         // Version: {VOLT_VERSION_TEXT}\n\
         //\n\
         // DO NOT EDIT — make changes in the source file instead.\n\
         \n\
         `default_nettype none\n"
    )
}

/// Üst düzey `const` öğeleri: isim → (bildirilen tip, değer ifadesi).
/// SV üretiminde const referansları boyutlandırılmış literale katlanır
/// (localparam üretilmez; ADR-0031 uygulama notu).
fn collect_consts(ast: &SourceFile) -> HashMap<String, (Idx<TypeRef>, Idx<Expr>)> {
    let mut map = HashMap::new();
    for &item_idx in &ast.items {
        if let ItemKind::Const(c) = &ast.items_arena[item_idx].kind {
            map.insert(c.name.text.clone(), (c.ty, c.value));
        }
    }
    map
}

/// Saat portunun yönü; saat olmayan portta `None`. sv-emit saat portunun
/// yönünü yalnız buradan okur: modül başlığı (`emit_ports`), örnek
/// bağlaması (`emit_user_instance`) ve testbench (`sim`). Volt modülünün
/// `out` saat portu (`co = ci`, bir PLL'in saatini dışarı veren
/// sarmalayıcı) modülün sürdüğü bir saattir: SV'de `output`, örnekte veri
/// çıkışı gibi ön bildirilen `<örnek>_<port>` teline bağlanır (#495). Alanı
/// extern'in saat çıkışıyla aynı kuraldan gelir (ADR-0150 Karar 2).
pub(crate) fn clock_port_dir(ast: &SourceFile, p: &volt_ast::Port) -> Option<PortDir> {
    matches!(
        ast.types[crate::alias::resolve(ast, p.ty)].kind,
        TypeRefKind::Clock
    )
    .then_some(p.direction)
}

/// Modülün saat portları, alan bilgisi ve besleyen ham reset portuyla
/// (ADR-0065 §1): beslenen alanın reset'i zincir çıkışıdır.
pub(crate) fn clock_ports_of(
    ast: &SourceFile,
    domains: &HashMap<String, DomainInfo>,
    module: &ModuleDecl,
) -> Vec<ClockPort> {
    module
        .ports
        .iter()
        .filter(|p| {
            matches!(
                ast.types[crate::alias::resolve(ast, p.ty)].kind,
                TypeRefKind::Clock
            )
        })
        .map(|p| {
            let domain = p.domain.as_ref().map(|d| d.text.clone());
            // Alan kaynaktan (ADR-0098 eki 2); türetilemeyeni flop_audit
            // üretimden önce reddeder.
            let mut info = flop_audit::port_domain(ast, domains, module, p).unwrap_or_else(|| {
                unreachable!(
                    "'{}' saatinin alanı türetilemiyor; flop_audit reddeder",
                    p.name.text
                )
            });
            let raw_reset = reset_sync::feeding_raw(ast, module, domain.as_deref(), &info);
            if raw_reset.is_some() {
                let last = reset_sync::RESET_SYNC_STAGES - 1;
                info.reset.synced = Some(reset_sync::stage_name(&p.name.text, last));
            }
            ClockPort {
                name: p.name.text.clone(),
                domain,
                info,
                raw_reset,
            }
        })
        .collect()
}

pub(crate) fn collect_domains(ast: &SourceFile) -> HashMap<String, DomainInfo> {
    let mut map = HashMap::new();
    for &item_idx in &ast.items {
        if let ItemKind::Domain(domain) = &ast.items_arena[item_idx].kind {
            // Alanlar ortak okuyucudan (#420, ADR-0140); yazılmamış alan
            // spec varsayılanını alır.
            let mut info = DomainInfo::SPEC_DEFAULT;
            if let Some(edge) = domain.clock_edge() {
                info.edge = edge;
            }
            if let Some((spec, _)) = domain.reset() {
                info.reset = ResetCfg {
                    sync: spec.sync,
                    polarity: spec.polarity,
                    synced: None,
                };
            }
            map.insert(domain.name.text.clone(), info);
        }
    }
    map
}

pub(crate) struct Emitter<'a> {
    pub(crate) ast: &'a SourceFile,
    pub(crate) diagnostics: Vec<Diagnostic>,
    domains: HashMap<String, DomainInfo>,
    /// Modül içi sinyal tablosu: isim → genişlik/işaret. Dizi tipli
    /// reg'lerde ELEMAN imzası tutulur; boyut `array_dims`'tedir.
    pub(crate) symbols: HashMap<String, Sig>,
    /// Tipsiz modül `let`lerinin esnek aralık alt ucu (ADR-0025): isim →
    /// işlem genişliği; tel `symbols`'taki doğal genişliktedir.
    pub(crate) flex_lets: HashMap<String, u32>,
    /// Esnek modül `let`lerinin okunan en geniş bit sayısı ve bildirim
    /// satırları: taşma biti hiç okunmuyorsa bildirim susturulur.
    pub(crate) flex_demand: HashMap<String, u32>,
    pub(crate) flex_decls: Vec<(String, String)>,
    /// Trit tipli sinyaller (ADR-0003) — `Trit * x` seçicisi için.
    pub(crate) trits: HashSet<String>,
    /// Dizi tipli reg'ler (ADR-0035): isim → eleman sayısı N.
    /// SV bildirimi `logic [W-1:0] ad [0:N-1]` biçimindedir.
    pub(crate) array_dims: HashMap<String, u32>,
    /// Dizi tipli port ve wire'lar (ADR-0056): isim → (eleman imzası,
    /// eleman sayısı). PAKETLENMİŞ vektör olarak üretilir (`logic
    /// [N*W-1:0] ad`; Yosys unpacked dizi PORTU kabul etmez), eleman
    /// erişimi `ad[W*i +: W]` part-select'tir; `symbols` toplam
    /// genişliği taşır.
    pub(crate) packed_arrays: HashMap<String, (Sig, u32)>,
    /// Paketlenmiş bir diziye yazılan dizi literalleri (#135): literal →
    /// hedefin eleman imzası ve uzunluğu. Yazma yeri doldurur
    /// (`note_packed`); işaretsiz literal dizi register'ınındır (ADR-0035).
    pub(crate) packed_lits: HashMap<Idx<Expr>, (Sig, u32)>,
    /// Modül içi yerleşik CDC primitif örnekleri (ADR-0027): örnek adı →
    /// doğrulanmış bilgi. Ön geçişte doldurulur ki `f.rd_data` alan
    /// erişimleri deyim sırasından bağımsız `f_rd_data`'ya çevrilsin.
    pub(crate) builtin_insts: HashMap<String, builtin_prim::BuiltinInst>,
    /// Modül içi kullanıcı modülü örnekleri (ADR-0041): örnek adı →
    /// hedef modül + çıkış telleri; `f.result` → `f_result`.
    pub(crate) user_insts: HashMap<String, instance::UserInst>,
    /// Üst düzey const tablosu — Path referansları literale katlanır.
    /// Modül sinyalleri (symbols) aynı adı gölgeler.
    pub(crate) consts: HashMap<String, (Idx<TypeRef>, Idx<Expr>)>,
    /// Değişken indeksli const dizinin SV biçimi (ADR-0041).
    pub(crate) const_array_style: ConstArrayStyle,
    /// Bu modülde değişken indeksle kullanılan dizi sabitleri (ilk
    /// kullanım sırasıyla) — gövde başına tablo bildirimi üretilir.
    pub(crate) array_consts_used: Vec<String>,
    /// Açılmakta olan `for` döngülerinin değişkenleri (içten dışa
    /// gölgeleme; en son eklenen kazanır). Ad çözümü `scope::resolve`.
    pub(crate) loop_vars: Vec<scope::LoopVar>,
    /// Blok içi döngüde döngü değişkeninin E2005'leri, yinelemenin
    /// zinciri ve `diagnostics`'teki yeriyle; en dıştaki döngünün sonunda
    /// katlanır (#635, `loop_width.rs`).
    pub(crate) loop_width: Vec<(Diagnostic, volt_diagnostics::IterationChain, usize)>,
    /// Kullanıldığı yerin değil kök kapsamın adlarına bağlanan yollar
    /// (`scope::root_scoped_paths` ve açılımın const'a bağladığı gövde
    /// yolları).
    pub(crate) root_paths: HashSet<Idx<Expr>>,
    /// Gövde başına konan ön bildirimler: örnek çıkış telleri.
    /// Örnek çıkış telleri: (tel adı, bildirim satırı).
    pub(crate) pre_decls: Vec<(String, String)>,
    /// Bir örneğin `inout`/`opendrain` portuna bağlanan üst modül
    /// telleri (ADR-0051): `wire` (inout) ya da `tri1` (opendrain —
    /// pull-up'lı kablolu-VE) olarak bildirilir, `logic` değil.
    pub(crate) bus_wires: HashMap<String, PortDir>,
    /// Kaynak metin — SVA yorumlarındaki satır numaraları için.
    /// Birimdeki kaynak dosyalar (ADR-0042) — ilk giriş ana dosya.
    pub(crate) sources: &'a [SourceText<'a>],
    pub(crate) source_name: &'a str,
    pub(crate) sva_mode: SvaMode,
    pub(crate) sva_files: Vec<SvaFile>,
    pub(crate) sva_props: Vec<SvaProp>,
    /// Saatsiz kontratlı modüller (ADR-0097; `EmitOutput` alanı).
    pub(crate) unclocked_contracts: Vec<UnclockedContracts>,
    /// Immediate modda prev() çağrısı → yardımcı reg adı (ADR-0040).
    pub(crate) past_regs: HashMap<Idx<Expr>, String>,
    /// Simulation modunda bu modülün kullandığı DPI geri çağrıları
    /// (ADR-0064) — gövde başına yalnız gerekenlerin `import`'u konur.
    pub(crate) sim_dpi: sim_contract::SimDpiUse,
    /// Modülde adı geçen enum varyantları (enum, varyant), ilk kullanım
    /// sırasıyla — `localparam` yalnız bunlar için (ADR-0074).
    pub(crate) enum_used: Vec<(String, String)>,
    /// Enum tipli modül sinyalleri: ad → enum adı (ADR-0074).
    pub(crate) enum_sigs: HashMap<String, String>,
    /// Üretilen modüllerin dalga formu kayıtları (ADR-0092).
    pub(crate) wave_modules: Vec<waves::WaveModule>,
    /// Struct indirgemesinin notları (ADR-0077): düzen yorumu, okunmayan
    /// yaprak, paketlenmiş dizi register'ı.
    pub(crate) struct_notes: &'a structs::StructNotes,
    /// Tip denetiminin kök AST'ye verdiği genişlik ve işaret (ADR-0141);
    /// `prev()`'in ve Trit aritmetiğinin (ADR-0145) genişliği. Her giriş
    /// noktası tabloyu alır; üretici tablosuz koşmaz.
    pub(crate) checked: &'a CheckedTypes,
    /// fn açılımının notları (ADR-0081): çağrı başlığı yorumu, boyut
    /// dönüşümleri, const'a bağlı gövde yolları.
    pub(crate) inline_notes: &'a inline::InlineNotes,
    /// Başlığı yazılmış çağrılar (modül başına bir kez).
    pub(crate) inline_headers_done: HashSet<(String, String)>,
    /// Yazılmakta olan `self_sized` düğümleri (özyinelemede bir kez sar).
    pub(crate) self_sizing: HashSet<Idx<Expr>>,
    /// Hedefin genişliği itilen işlem (ADR-0041): literal işleneni hedefin
    /// tipindedir. `emit_binary` okur ve siler.
    pub(crate) pushed: Option<Idx<Expr>>,
    /// Hedefin genişliği yazılmadı, ifadenin kendisinden geldi (tipsiz
    /// `let`): literal işlenen hedefin değil öteki işlenenin tipindedir.
    pub(crate) inferred_target: bool,
    /// `~` içeren literal ağacı ve `~`'leri → bağlamının genişliği; yalnız
    /// ağacı taşıyan işlem daha genişken ve yazılırken (#798).
    pub(crate) inverted_at: HashMap<Idx<Expr>, u32>,
    /// Son yazılan ifadenin Yosys bölgesindeki boyut dönüşümlerinin
    /// Yosys'te bağlama kattığı en büyük işlenen genişliği; 0: yok (#604;
    /// `expr.rs`, `size_cast`).
    pub(crate) narrowed: u32,
    /// Yazılmakta olan SV bölgesinin gerçek genişliği (`sv_region.rs`, #803);
    /// 0: Trit çarpımı yok ya da ölçülüyor, `None`: bölge başlamadı.
    pub(crate) region: Option<u32>,
    /// En dıştaki işlemin, bağlamına kesilmeyen `<<` işleneni (#816).
    pub(crate) whole_shl: Option<Idx<Expr>>,
    /// Yazılan ifade `as` dışında bir ifadenin içinde mi?
    pub(crate) enclosed: bool,
    /// Çarpımlı bölgede son yazılan ifadenin metninin SV genişliği; 0:
    /// bilinmiyor ya da bölgede çarpım yok.
    pub(crate) written: u32,
    /// Bölge genişliği ölçülmek için yazılıyor, metin kullanılmayacak.
    pub(crate) measuring: bool,
    /// Ölçülen bölgede yazıldıktan sonra kesilen ifadeler (#604).
    pub(crate) cuts: HashMap<Idx<Expr>, sv_region::Cut>,
    /// Üretilmekte olan modülün adı (struct notlarının anahtarı).
    pub(crate) module_name: String,
    /// E1013 verilmiş SV adları (ADR-0078) — güvenlik ağı aynı adı
    /// ikinci kez bildirmez.
    pub(crate) sv_name_reported: HashSet<String>,
    /// Modülün `sync()` köprülerinin ürettiği adlar (ADR-0090 çakışma
    /// iletisinde köken).
    pub(crate) sync_bridges: Vec<sv_collisions::SyncBridgeNames>,
    /// `sync()` köprülerinin adları (kısıt modeliyle ortak).
    sync_names: SyncNames,
    /// Birimdeki her kullanıcı modülü örneğinin reset ve saat bağlantıları;
    /// bütün modüller üretildikten sonra `child_reset::check` okur
    /// (ADR-0152 C2).
    pub(crate) child_resets: Vec<child_reset::ChildReset>,
    /// Yardımcı adların (`past_*`, `volt_hits_*`) kaçındığı modül adları
    /// (ADR-0090 §2).
    pub(crate) helper_taken: HashSet<String>,
    /// Formal düzenekte çift saatli primitiflerin "no mid-trace reset"
    /// varsayımları (saat, reset koşulu); düzenek onları tutma bayraklarıyla
    /// kapılayıp yazar (`Emitter::reset_hold`): çok saatli modülde bütün
    /// saatlerin ilk kenarına dek (ADR-0166), tek saatli modülde o saatin
    /// ilk kenarına dek (#612).
    pub(crate) mid_trace: Vec<(ClockPort, String)>,
    /// Toplu sabitlerin skaler yaprakları ve struct indirgemesinin
    /// kullanım yerine kopyaladıkları (#600): değerleriyle yazılır.
    pub(crate) const_leaves: const_leaf::ConstLeaves,
    /// Üretilmekte olan sürecin blok `let` yerelleri (ADR-0083 Karar 11).
    pub(crate) proc: match_expr::ProcScope,
    /// İç içe üçlü match üretimi derinliği (sınırlar en dışta denetlenir).
    pub(crate) ternary_depth: usize,
    /// Kolları hedefe yazılan `if`/`match` ifadesi (ADR-0177, #667):
    /// `emit_assigned` kurar ve ifade yazıldıktan sonra siler; düğümün
    /// kendisi yazılırken kolları işlenen gibi yalıtılmaz, `emit_arm` ile
    /// yazılır.
    pub(crate) push_arms_of: Option<Idx<Expr>>,
}

impl<'a> Emitter<'a> {
    /// Aynı düğüm birden çok geçişte sorgulanabilir (ör. port tipi hem
    /// sembol tablosunda hem bildirimde `sig_of_typeref`'ten geçer);
    /// birebir aynı tanı ikinci kez eklenmez.
    pub(crate) fn error(&mut self, code: ErrorCode, message: String, span: Span, help: &str) {
        let diag = Diagnostic::error(code, message, LabeledSpan::primary(span, ""), help);
        if !self.diagnostics.contains(&diag) {
            self.diagnostics.push(diag);
        }
    }

    /// `u65`..`u…`/`i65`..: uN ve iN 1..=64 bittir (ADR-0031); daha geniş
    /// ad kullanıcı tipi değil, sınırı aşan tamsayıdır. E0003 sınırı söyler
    /// ve geniş ham değer için `bits<N>` önerir. Tanı üretildiyse `true`.
    fn wide_int_type(&mut self, ty: Idx<TypeRef>) -> bool {
        let TypeRefKind::Path { path, .. } = &self.ast.types[ty].kind else {
            return false;
        };
        let [seg] = path.segments.as_slice() else {
            return false;
        };
        let name = seg.text.as_str();
        let Some(width) = name
            .strip_prefix('u')
            .or_else(|| name.strip_prefix('i'))
            .filter(|d| {
                !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()) && !d.starts_with('0')
            })
            .and_then(|d| d.parse::<u32>().ok())
            .filter(|w| *w > 64)
        else {
            return false;
        };
        if alias::item_named(self.ast, name).is_some() {
            return false;
        }
        let span = self.ast.types[ty].span;
        let diag = Diagnostic::error(
            ErrorCode::E0003,
            lstr!(
                en: "not supported yet: '{name}' is wider than 64 bits (uN and iN go up to u64 and i64)";
                tr: "henüz desteklenmiyor: '{name}' 64 bitten geniş (uN ve iN en çok u64 ve i64)"
            ),
            LabeledSpan::primary(span, lstr!(en: "{width}-bit integer"; tr: "{width} bitlik tamsayı")),
            lstr!(
                en: "for a wider value use raw bits: bits<{width}> (compare, select and concatenate; no arithmetic)";
                tr: "daha geniş değer için ham bit kullanın: bits<{width}> (karşılaştırma, seçme ve birleştirme; aritmetik yok)"
            ),
        )
        // suggestion: e0003_wide_int
        .with_suggestion(Suggestion::replace(
            span,
            format!("bits<{width}>"),
            Applicability::MaybeIncorrect,
        ));
        if !self.diagnostics.contains(&diag) {
            self.diagnostics.push(diag);
        }
        true
    }

    /// E0003 — geçerli Volt ama SystemVerilog eşlemesi henüz yok. Mesaj
    /// NEYİN desteklenmediğini söyler (ADR-0070); `check` ve editör de
    /// aynı tanıyı görür (çıktısız emit doğrulaması).
    pub(crate) fn future(&mut self, span: Span, what: &str) {
        self.error(
            ErrorCode::E0003,
            lstr!(
                en: "not supported yet: {what}";
                tr: "henüz desteklenmiyor: {what}"
            ),
            span,
            &lstr!(
                en: "this is valid Volt but has no SystemVerilog mapping yet; express it with supported constructs (see volt explain E0003)";
                tr: "bu geçerli Volt ama henüz SystemVerilog eşlemesi yok; desteklenen yapılarla yazın (bkz. volt explain E0003)"
            ),
        );
    }

    /// `clk`'nin ham reset zinciri bu modülde tüketiliyor mu (ADR-0072;
    /// kural volt-ast `reset_chain`, SDC tarafıyla ortak).
    fn chain_consumed(&self, module: &ModuleDecl, clk: &str) -> bool {
        volt_ast::reset_chain::chain_consumed(self.ast, module, clk, |child, port| {
            clock_ports_of(self.ast, &self.domains, child)
                .iter()
                .any(|c| c.name == port && !c.info.reset.is_none() && c.info.reset.synced.is_none())
        })
    }

    /// Saat portları, port sırasıyla; `@Domain` yoksa varsayılan alan.
    fn collect_clock_ports(&self, module: &ModuleDecl) -> Vec<ClockPort> {
        clock_ports_of(self.ast, &self.domains, module)
    }

    // ═══ Modül ════════════════════════════════════════════════════

    fn emit_module(&mut self, module: &'a ModuleDecl, doc: Option<&str>) -> String {
        let ast = self.ast;
        self.symbols.clear();
        self.flex_lets.clear();
        self.flex_demand.clear();
        self.flex_decls.clear();
        self.trits.clear();
        self.array_dims.clear();
        self.packed_arrays.clear();
        self.array_consts_used.clear();
        self.loop_vars.clear();
        self.pre_decls.clear();
        self.bus_wires.clear();
        self.sync_bridges.clear();
        // Struct kaynaklar indirgenmiştir: her ad tek hücredir.
        self.sync_names = SyncNames::of_module(ast, module, |name| vec![name.to_string()]);
        self.sim_dpi = sim_contract::SimDpiUse::default();
        self.enum_used.clear();
        self.enum_sigs.clear();
        self.module_name = module.name.text.clone();
        self.seed_helper_taken(module);

        // Sembol tablosu: portlar + reg'ler + wire'lar (let'ler sırayla eklenir)
        for port in &module.ports {
            // Ham reset portu (ADR-0065): 1 bit, `reset` tip eşlemesi yok.
            if reset_sync::is_raw_reset(ast, port) {
                self.symbols.insert(port.name.text.clone(), Sig::BIT);
                continue;
            }
            self.note_trit(&port.name.text, port.ty);
            self.note_enum_signal(&port.name.text, port.ty);
            if let Some(sig) = self.signal_sig(&port.name.text, port.ty, port.span) {
                self.symbols.insert(port.name.text.clone(), sig);
            }
        }
        for &stmt_idx in &module.body {
            let span = ast.stmts[stmt_idx].span;
            // ADR-0074: enum tipli `let` (tipli ya da enum ifadesinden
            // çıkan) gövdedeki konumundan bağımsız bilinmeli — match
            // sınananı olarak kendisinden önce kullanılabilir.
            if let StmtKind::Let(l) = &ast.stmts[stmt_idx].kind {
                match l.ty {
                    Some(t) => self.note_enum_signal(&l.name.text, t),
                    None => {
                        if let Some(e) = self.enum_of_expr(l.value) {
                            self.enum_sigs
                                .insert(l.name.text.clone(), e.name.text.clone());
                        }
                    }
                }
            }
            if let StmtKind::Wire(w) = &ast.stmts[stmt_idx].kind {
                self.note_trit(&w.name.text, w.ty);
                self.note_enum_signal(&w.name.text, w.ty);
                if let Some(sig) = self.signal_sig(&w.name.text, w.ty, span) {
                    self.symbols.insert(w.name.text.clone(), sig);
                }
            }
            if let StmtKind::Reg(reg) = &ast.stmts[stmt_idx].kind {
                if let Some(ty) = reg.ty {
                    self.note_trit(&reg.name.text, ty);
                    self.note_enum_signal(&reg.name.text, ty);
                }
                match reg.ty {
                    // Struct yaprağı olan dizi register'ı paketlenmiş vektördür
                    // (ADR-0077 Karar 3: `p as uN` birleştirmesi) — wire gibi.
                    Some(ty)
                        if self
                            .struct_notes
                            .is_packed(&self.module_name, &reg.name.text) =>
                    {
                        if let Some(sig) = self.signal_sig(&reg.name.text, ty, span) {
                            self.symbols.insert(reg.name.text.clone(), sig);
                        }
                    }
                    // Dizi tipli reg (ADR-0035): eleman imzası + boyut.
                    Some(ty)
                        if matches!(
                            &ast.types[crate::alias::resolve(ast, ty)].kind,
                            TypeRefKind::Array { .. }
                        ) =>
                    {
                        if let Some((sig, len)) = self.array_reg_sig(ty, span) {
                            self.symbols.insert(reg.name.text.clone(), sig);
                            self.array_dims.insert(reg.name.text.clone(), len);
                        }
                    }
                    Some(ty) => {
                        if let Some(sig) = self.sig_of_typeref(ty, span) {
                            self.symbols.insert(reg.name.text.clone(), sig);
                        }
                    }
                    None => self.error(
                        ErrorCode::E2012,
                        lstr!(
                            en: "cannot determine the type of register '{}'", reg.name.text;
                            tr: "'{}' register tipi belirlenemiyor", reg.name.text
                        ),
                        span,
                        &lstr!(
                            en: "write the reg type explicitly: reg name : u8 = 0";
                            tr: "reg tipini açık yazın: reg isim : u8 = 0"
                        ),
                    ),
                }
            }
        }

        // Saat portları ve alan başına reset yapılandırması (§7)
        let clocks = self.collect_clock_ports(module);
        let resets = reset_port_set(&clocks);
        self.mid_trace.clear();
        // Yerleşik primitif örnekleri (ADR-0027) — sembol ön geçişi gibi
        // deyimlerden ÖNCE toplanır; alan erişimi çevirisi buna bakar.
        self.collect_builtin_insts(module, &clocks);
        self.collect_user_insts(module);
        for cfg in &resets {
            self.symbols.insert(cfg.port_name().to_string(), Sig::BIT);
        }
        for clock in clocks.iter().filter(|c| c.raw_reset.is_some()) {
            for i in 0..reset_sync::RESET_SYNC_STAGES {
                self.symbols
                    .insert(reset_sync::stage_name(&clock.name, i), Sig::BIT);
            }
        }

        let ports_block = self.emit_ports(module, &resets);
        let mut body_chunks = self.emit_body(module, &clocks);
        // ADR-0090 §2: yardımcı adlar (`past_*`, `volt_hits_*`) gövdede ve
        // başlıkta bildirilen her addan (ve reset zincirinden) kaçınır.
        let seen: Vec<&str> = body_chunks
            .iter()
            .map(String::as_str)
            .chain([ports_block.as_str()])
            .collect();
        self.extend_helper_taken(&seen);
        for c in clocks.iter().filter(|c| c.raw_reset.is_some()) {
            for i in 0..reset_sync::RESET_SYNC_STAGES {
                self.helper_taken.insert(reset_sync::stage_name(&c.name, i));
            }
        }
        let const_lines = self.const_array_lines();
        // ADR-0051: çift yönlü portların üç durumlu tamponları.
        if let Some(chunk) = self.emit_bidir_drivers(module) {
            body_chunks.push(chunk);
        }

        // F4a — kontratlardan SVA üretimi (moda göre gömülü ya da ayrı).
        let sva_before = self.sva_files.len();
        match self.sva_mode {
            SvaMode::None => {}
            SvaMode::Inline => {
                if let Some(block) = self.sva_properties(module, &clocks, 4) {
                    body_chunks.push(block);
                }
            }
            SvaMode::Immediate => {
                if let Some(block) = self.sva_immediate(module, &clocks, 4) {
                    body_chunks.push(block);
                } else if module.contracts.is_empty() && !self.builtin_insts.is_empty() {
                    // ADR-0166: kontratları yalnız yerleşik primitiflerden
                    // gelen modülün görevi de her saatin reset'inden başlar.
                    body_chunks.extend(self.reset_hold(&clocks, "    ", None).blocks);
                }
            }
            SvaMode::Separate => {
                if let Some(file) = self.sva_file(module, &clocks) {
                    self.sva_files.push(file);
                }
            }
            SvaMode::Simulation => {
                if let Some(block) = self.sva_simulation(module, &clocks, 4) {
                    body_chunks.push(block);
                }
            }
        }
        // ADR-0065 §2: bırakma senkronizörleri gövdenin başında — yalnız
        // zincir tüketiliyorsa (ADR-0072); ham portu çocuğa geçiren ara
        // seviyenin zinciri ölü mantıktı. Üretilen metinde (gövde, SVA,
        // izleyiciler) zincir adı geçiyorsa her hâlükârda üretilir.
        let sva_owned = self.sva_files.get(sva_before).map(|f| f.content.clone());
        let sva_text = sva_owned.as_deref();
        self.silence_unread_builtin_outputs(&mut body_chunks, sva_text);
        let synchronizers: Vec<String> = clocks
            .iter()
            .filter(|c| {
                self.chain_consumed(module, &c.name)
                    || reset_sync::chain_referenced(c, &body_chunks, sva_text)
            })
            .filter_map(reset_sync::synchronizer_block)
            .collect();
        // Bir örnek çıkış teli örnek bağlantısı dışında da geçiyorsa okunur.
        let read = |wire: &str| {
            let uses: usize = body_chunks.iter().map(|c| count_ident(c, wire)).sum();
            uses > 1 || sva_text.is_some_and(|s| count_ident(s, wire) > 0)
        };
        let pre = self.pre_decl_chunk(const_lines, read);
        body_chunks.splice(0..0, synchronizers);
        if let Some(pre) = pre {
            body_chunks.insert(0, pre);
        }
        // ADR-0074: gövdede ve gömülü SVA'da adı geçen enum varyantları.
        let used = std::mem::take(&mut self.enum_used);
        if let Some(params) = self.enum_localparams(&used, module.name.span) {
            body_chunks.insert(0, params);
        }
        // İzleyiciler (modül ve primitif kontratları) üretildikten SONRA:
        // gövde başına yalnız kullanılan DPI bildirimleri.
        if self.sva_mode == SvaMode::Simulation {
            if let Some(imports) = self.sim_dpi_imports() {
                body_chunks.insert(0, imports);
            }
        }

        // ADR-0076: alanının reset'ini hiçbir register kullanmayan modül
        // (flop'suz) otomatik reset portunu arayüzde TUTAR — arayüz
        // gövdeye değil bildirilen saat alanlarına bağlıdır (ADR-0012);
        // yalnız Verilator -Wall UNUSEDSIGNAL susturulur.
        let unused_resets: Vec<&str> = resets
            .iter()
            .map(ResetCfg::port_name)
            .filter(|rst| {
                body_chunks.iter().all(|c| count_ident(c, rst) == 0)
                    && sva_text.is_none_or(|s| count_ident(s, rst) == 0)
            })
            .collect();
        let ports_block = silence_unused_resets(ports_block, &unused_resets);

        let mut out = String::new();
        if let Some(doc) = doc {
            for line in doc.lines() {
                out.push_str(&format!("// {line}\n"));
            }
        }
        out.push_str(&format!(
            "module {} (\n{}\n);\n",
            module.name.text, ports_block
        ));
        if body_chunks.is_empty() {
            out.push_str("endmodule\n");
        } else {
            out.push('\n');
            out.push_str(&body_chunks.join("\n\n"));
            out.push_str("\n\nendmodule\n");
        }
        out
    }

    /// Gövde başı ön bildirimleri (ADR-0041): değişken indeksli dizi
    /// sabitlerinin tabloları + kullanıcı örneklerinin çıkış telleri.
    /// Modülün okumadığı çıkış telleri (`read` yalnız örnek bağlantısında
    /// geçiyorsa) Verilator `UNUSEDSIGNAL` susturmasıyla sarılır: Volt'ta
    /// bir örnek çıkışını okumamak meşrudur, boş bağlantı (`.p()`) ise
    /// `-Wall`'da PINCONNECTEMPTY verir (ADR-0072).
    fn pre_decl_chunk(
        &mut self,
        const_lines: Vec<String>,
        read: impl Fn(&str) -> bool,
    ) -> Option<String> {
        let mut lines = const_lines;
        let mut unread = Vec::new();
        for (wire, line) in std::mem::take(&mut self.pre_decls) {
            if read(&wire) {
                lines.push(line);
            } else {
                unread.push(line);
            }
        }
        if !unread.is_empty() {
            lines.push("    // instance outputs this module does not read".to_string());
            lines.push("    // verilator lint_off UNUSEDSIGNAL".to_string());
            lines.extend(unread);
            lines.push("    // verilator lint_on UNUSEDSIGNAL".to_string());
        }
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// Değişken indeksli dizi sabitlerinin tabloları (ADR-0041).
    fn const_array_lines(&mut self) -> Vec<String> {
        let used = std::mem::take(&mut self.array_consts_used);
        used.iter()
            .filter_map(|name| self.emit_const_array_decl(name))
            .collect()
    }

    /// Port sırası (§1): clock'lar → reset'ler → in → inout → out. Çıkış
    /// saat portu (#495) saatlerin yerinde kalır, yönü `output`tur.
    fn emit_ports(&mut self, module: &'a ModuleDecl, resets: &[ResetCfg]) -> String {
        let ast = self.ast;
        let is_clock = |p: &volt_ast::Port| clock_port_dir(ast, p).is_some();

        let mut lines: Vec<(&'static str, String, String)> = Vec::new();
        for port in &module.ports {
            let dir = match clock_port_dir(ast, port) {
                Some(PortDir::Out) => "output",
                Some(_) => "input",
                None => continue,
            };
            lines.push((dir, "logic".into(), port.name.text.clone()));
        }
        for cfg in resets {
            lines.push(("input", "logic".into(), cfg.port_name().into()));
        }
        // Ham reset portları otomatik portlardan sonra (ADR-0065 §1).
        for port in module
            .ports
            .iter()
            .filter(|p| reset_sync::is_raw_reset(ast, p))
        {
            lines.push(("input", "logic".into(), port.name.text.clone()));
        }
        for pass in [
            PortDir::In,
            PortDir::InOut,
            PortDir::OpenDrain,
            PortDir::Out,
        ] {
            for port in &module.ports {
                if port.direction != pass || is_clock(port) || reset_sync::is_raw_reset(ast, port) {
                    continue;
                }
                let mut ty = match self.packed_arrays.get(&port.name.text) {
                    Some(_) => self.symbols[&port.name.text].decl_type(),
                    None => self.sv_type_string(port.ty, port.span),
                };
                let dir = match pass {
                    PortDir::In => "input",
                    // IEEE 1800 23.2.2.3: inout portu net olmalı (ADR-0051).
                    PortDir::InOut | PortDir::OpenDrain => {
                        ty = ty.replacen("logic", "wire", 1);
                        "inout"
                    }
                    PortDir::Out => "output",
                };
                lines.push((dir, ty, port.name.text.clone()));
            }
        }

        let ty_width = lines.iter().map(|(_, ty, _)| ty.len()).max().unwrap_or(5);
        let count = lines.len();
        lines
            .iter()
            .enumerate()
            .map(|(i, (dir, ty, name))| {
                let comma = if i + 1 < count { "," } else { "" };
                let note = self.enum_comment(name);
                let decl = self.struct_decl_lines(
                    name,
                    format!("    {dir:<6} {ty:<ty_width$} {name}{comma}{note}"),
                );
                verilator_cpp_word_port(name, decl)
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Struct yaprağının bildirim satırı (ADR-0077 Karar 5): grubun ilk
    /// yaprağının üstünde düzen yorumu; modülün okumadığı yaprak
    /// Verilator UNUSEDSIGNAL susturmasıyla sarılır (kural 2, 13).
    pub(crate) fn struct_decl_lines(&self, name: &str, line: String) -> String {
        let module = &self.module_name;
        let mut out = String::new();
        if let Some(note) = self.struct_notes.layout_of(module, name) {
            out.push_str(&format!("    {note}\n"));
        }
        if self.struct_notes.is_unused(module, name) {
            out.push_str("    // struct field unused in this module\n");
            out.push_str("    // verilator lint_off UNUSEDSIGNAL\n");
            out.push_str(&line);
            out.push_str("\n    // verilator lint_on UNUSEDSIGNAL");
        } else {
            out.push_str(&line);
        }
        out
    }

    /// Gövde: ardışık aynı-tür tek satırlık bildirimler tek chunk'ta
    /// gruplanır; chunk'lar boş satırla ayrılır.
    fn emit_body(&mut self, module: &'a ModuleDecl, clocks: &[ClockPort]) -> Vec<String> {
        #[derive(PartialEq, Clone, Copy)]
        enum Kind {
            Decl,
            Always,
            Assign,
        }
        let ast = self.ast;
        let mut chunks: Vec<(Kind, String)> = Vec::new();
        // Adlı süreç etiketleri `on_<k>` / `comb_<k>` (ADR-0083 Karar 11).
        let (mut on_count, mut comb_count) = (0usize, 0usize);

        for &stmt_idx in &module.body {
            let stmt = &ast.stmts[stmt_idx];
            // Kök konumdaki match ifadesinin `always_comb` süreci (Karar 10.1).
            let mut extra: Option<(Kind, String)> = None;
            let entry = match &stmt.kind {
                // Sembolde yoksa E2012 zaten üretildi
                StmtKind::Reg(reg) => self.symbols.get(&reg.name.text).copied().map(|sig| {
                    // Unpacked dizi boyutu isimden SONRA yazılır (§2):
                    // `logic [31:0] regs [0:31];` — sentez araçları bunu
                    // BRAM/dağıtık RAM'e eşleyebilir.
                    let dims = match self.array_dims.get(&reg.name.text) {
                        Some(n) => format!(" [0:{}]", n - 1),
                        None => String::new(),
                    };
                    (
                        Kind::Decl,
                        self.struct_decl_lines(
                            &reg.name.text,
                            format!(
                                "    {} {}{dims};{}",
                                sig.decl_type(),
                                reg.name.text,
                                self.enum_comment(&reg.name.text)
                            ),
                        ),
                    )
                }),
                // ADR-0090 §3: `let s = sync(x, clk)` — `wire s` + atama ile
                // aynı donanım (bildirim + köprü).
                StmtKind::Let(decl) if is_sync_call(ast, decl.value) => {
                    match self.emit_let_sync(module, clocks, decl, stmt.span) {
                        Some((line, bridge)) => {
                            extra = Some((Kind::Always, bridge));
                            line.map(|l| (Kind::Decl, l))
                        }
                        None => None,
                    }
                }
                StmtKind::Let(decl) => {
                    // Bildirilen tip wire genişliğini SÜRER (ADR-0041):
                    // `let p : i32 = a * b` → 32 bitlik wire; tip yoksa
                    // işlemin doğal genişliği (`a + b` → taşma biti dahil,
                    // type-inference.md §3.3, ADR-0025).
                    if let Some(t) = decl.ty {
                        self.note_enum_signal(&decl.name.text, t);
                    }
                    let sig = match decl.ty {
                        Some(t) => self.sig_of_typeref(t, stmt.span),
                        None => self.untyped_let_sig(decl.value).map(|(sig, lo)| {
                            if lo < sig.width {
                                self.flex_lets.insert(decl.name.text.clone(), lo);
                            }
                            sig
                        }),
                    };
                    let is_trit = match decl.ty {
                        Some(t) => self.is_trit_typeref(t),
                        None => self.is_trit(decl.value),
                    };
                    if is_trit {
                        self.trits.insert(decl.name.text.clone());
                    }
                    match sig {
                        Some(sig) if self.as_match(decl.value).is_some() => {
                            self.symbols.insert(decl.name.text.clone(), sig);
                            let header = self.inline_header(&decl.name.text);
                            let case = self.with_inferred_target(decl.ty.is_none(), |e| {
                                e.emit_match_case(&decl.name.text, "=", Some(sig), decl.value, 8)
                            });
                            extra = Some((Kind::Always, always_comb(&case)));
                            Some((
                                Kind::Decl,
                                header
                                    + &format!(
                                        "    {} {};{}",
                                        sig.decl_type(),
                                        decl.name.text,
                                        self.enum_comment(&decl.name.text)
                                    ),
                            ))
                        }
                        Some(sig) => {
                            self.symbols.insert(decl.name.text.clone(), sig);
                            let value = self.emit_let_value(decl, sig);
                            let header = self.inline_header(&decl.name.text);
                            let line = format!(
                                "    wire {}{} = {};{}",
                                sig.wire_prefix(),
                                decl.name.text,
                                value,
                                self.enum_comment(&decl.name.text)
                            );
                            if self.flex_lets.contains_key(&decl.name.text) {
                                self.flex_decls.push((decl.name.text.clone(), line.clone()));
                            }
                            Some((
                                Kind::Decl,
                                header + &self.struct_decl_lines(&decl.name.text, line),
                            ))
                        }
                        // Açık tip zaten tanılandı (sig_of_typeref); tipsizse
                        // değer üretilir ki desteklenmeyen ifade (sync, match,
                        // struct literali ...) kendi E0003'ünü versin — kaskad
                        // E2005 yalnız başka tanı yoksa (ADR-0070).
                        None if decl.ty.is_some() => None,
                        None if {
                            let before = self.diagnostics.len();
                            let _ = self.emit_assigned(decl.value, None);
                            self.diagnostics.len() > before
                        } =>
                        {
                            None
                        }
                        None => {
                            self.error(
                                ErrorCode::E2005,
                                lstr!(
                                    en: "cannot determine the width of '{}'", decl.name.text;
                                    tr: "'{}' genişliği belirlenemiyor", decl.name.text
                                ),
                                stmt.span,
                                &lstr!(
                                    en: "write an explicit type on the let binding: let x : u8 = ...";
                                    tr: "let bağlamasına açık tip yazın: let x : u8 = ..."
                                ),
                            );
                            None
                        }
                    }
                }
                StmtKind::On(on) => {
                    let on_index = on_count;
                    on_count += 1;
                    let info = domain_of_trigger(clocks, on);
                    // `reset = none` alanı kaynakta açıkça reset'sizdir.
                    let reset = (!info.reset.is_none()).then(|| info.reset.clone());
                    Some((
                        Kind::Always,
                        self.emit_on_block(module, on, info, reset, stmt.span, on_index),
                    ))
                }
                StmtKind::Assign(assign) => {
                    self.note_packed_target(&assign.lhs, assign.rhs);
                    let target = SyncTarget {
                        dest: &assign.lhs.base.text,
                        sliced: !assign.lhs.suffixes.is_empty(),
                        rhs: assign.rhs,
                    };
                    match self.try_emit_sync_bridge(module, clocks, target, stmt.span) {
                        Some(chunk) => Some((Kind::Always, chunk)),
                        // Bütün sinyale kök match → `always_comb` + `case`;
                        // kısmi hedef (`y[3:0] = …`) üçlü kalır: aynı sinyalin
                        // `assign`'lı öteki parçalarıyla süreç karışmaz.
                        None if assign.lhs.suffixes.is_empty()
                            && self.as_match(assign.rhs).is_some() =>
                        {
                            let lhs_sig = self.lvalue_sig(&assign.lhs);
                            let lhs = self.emit_lvalue(&assign.lhs);
                            let case = self.emit_match_case(&lhs, "=", lhs_sig, assign.rhs, 8);
                            Some((Kind::Always, always_comb(&case)))
                        }
                        None => {
                            let lhs_sig = self.lvalue_sig(&assign.lhs);
                            let lhs = self.emit_lvalue(&assign.lhs);
                            let rhs = self.emit_assigned(assign.rhs, lhs_sig);
                            Some((Kind::Assign, format!("    assign {lhs} = {rhs};")))
                        }
                    }
                }
                StmtKind::Expr(_) | StmtKind::Error => None, // parse tanısı zaten var
                // `wire x : T` → `logic` bildirimi (ADR-0041); sembol ön
                // geçişte eklendi, dizi tipli wire hâlâ future.
                StmtKind::Wire(w) => match self.symbols.get(&w.name.text).copied() {
                    // Bir örneğin çift yönlü portuna bağlanan tel net'tir
                    // (ADR-0051): `wire`; açık drenaj hattı `tri1` (pull-up).
                    Some(sig) => Some((
                        Kind::Decl,
                        // Yosys'in Verilog ön ucu `tri1` tanımaz: formal
                        // (Immediate) çıktısında pull-up'sız `wire` (ADR-0051 sınırı).
                        match self.bus_wires.get(&w.name.text) {
                            Some(PortDir::OpenDrain) if self.sva_mode != SvaMode::Immediate => {
                                format!("    tri1 {}{};", sig.wire_prefix(), w.name.text)
                            }
                            Some(_) => format!("    wire {}{};", sig.wire_prefix(), w.name.text),
                            None => self.struct_decl_lines(
                                &w.name.text,
                                format!(
                                    "    {} {};{}",
                                    sig.decl_type(),
                                    w.name.text,
                                    self.enum_comment(&w.name.text)
                                ),
                            ),
                        },
                    )),
                    // Tip ön geçişte (`signal_sig`) zaten tanılandı (ADR-0070:
                    // aynı sorun için ikinci E0003 yok).
                    None => None,
                },
                StmtKind::Instance(inst) => {
                    let is_builtin = inst.module_path.segments.len() == 1
                        && BuiltinPrim::from_name(&inst.module_path.segments[0].text).is_some();
                    if is_builtin {
                        // Ön geçiş doğrulayamadıysa tanı üretildi — boş chunk.
                        self.emit_builtin_instance(&module.name.text, &inst.name.text, stmt.span)
                            .map(|chunk| (Kind::Always, chunk))
                    } else {
                        // Kullanıcı modülü (ADR-0041) — hedef yoksa E0003.
                        self.emit_user_instance(module, clocks, inst, stmt.span)
                            .map(|chunk| (Kind::Always, chunk))
                    }
                }
                StmtKind::Comb(block) => {
                    let comb_index = comb_count;
                    comb_count += 1;
                    Some((Kind::Always, self.emit_comb(*block, comb_index)))
                }
                // Modül seviyesi `for` parser'da açıldı (ADR-0056);
                // sınırı sabit olmayan döngü tanıyla birlikte düşürüldü.
                StmtKind::For(_) => None,
            };

            for (kind, text) in entry.into_iter().chain(extra) {
                match chunks.last_mut() {
                    Some((last_kind, chunk)) if *last_kind == kind && kind != Kind::Always => {
                        chunk.push('\n');
                        chunk.push_str(&text);
                    }
                    _ => chunks.push((kind, text)),
                }
            }
        }
        let mut chunks: Vec<String> = chunks
            .into_iter()
            .map(|(_, text)| text)
            .filter(|text| !text.is_empty())
            .collect();
        self.silence_unread_carries(&mut chunks);
        chunks
    }

    /// sv-mapping.md §17 (ADR-0051) — çift yönlü portların üç durumlu
    /// tamponları. Sürücü register'ları parser sentezledi (`<p>_oe` +
    /// `<p>_out`, `<p>_drive_low`); yalnız sürülen (ya da `released`/
    /// `driving` ile gözlenen) portun register'ı vardır — yalnız okunan
    /// pad için `assign` üretilmez (modül hattı sürmez).
    fn emit_bidir_drivers(&mut self, module: &'a ModuleDecl) -> Option<String> {
        let mut lines = Vec::new();
        for port in &module.ports {
            let Some(regs) = port.direction.bidir_regs(&port.name.text) else {
                continue;
            };
            if !self.symbols.contains_key(&regs.enable) {
                continue;
            }
            let Some(sig) = self.symbols.get(&port.name.text).copied() else {
                continue;
            };
            let name = &port.name.text;
            // Formal (Immediate) model: Yosys reads a released `'z` net as
            // constant 0, which would freeze any pad that waits for its
            // pull-up. The external device is modelled as an unconstrained
            // `(* anyseq *)` driver that owns the line while it is released:
            // released → free value, driven → the module's value.
            let formal = self.sva_mode == SvaMode::Immediate;
            let released = if formal {
                lines.push(format!(
                    "    // formal model of the external device on {name} (ADR-0051): free while released"
                ));
                lines.push(format!("    (* anyseq *) {} {name}_ext;", sig.decl_type()));
                format!("{name}_ext")
            } else if sig.width == 1 {
                "1'bz".to_string()
            } else {
                format!("{{{}{{1'bz}}}}", sig.width)
            };
            let line = match (port.direction, regs.data) {
                (PortDir::OpenDrain, _) => {
                    format!("    assign {name} = {} ? 1'b0 : {released};", regs.enable)
                }
                (_, Some(data)) if self.symbols.contains_key(&data) => {
                    format!("    assign {name} = {} ? {data} : {released};", regs.enable)
                }
                _ => format!("    assign {name} = {released};"),
            };
            if !formal {
                lines.push(format!(
                    "    // {} pad (ADR-0051): driven only while {} is high",
                    port.direction.keyword(),
                    regs.enable
                ));
            }
            lines.push(line);
        }
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// `let dest = sync(src, clk)` (ADR-0090 §3): `wire dest` + `dest =
    /// sync(..)` ile aynı çıktı — `logic dest;` bildirimi ve köprü.
    /// Genişlik açık tipten, yoksa kaynaktan. Köprü üretilemezse (tanı
    /// verildi) None; genişlik bulunamazsa köprünün E2005'i.
    fn emit_let_sync(
        &mut self,
        module: &'a ModuleDecl,
        clocks: &[ClockPort],
        decl: &'a volt_ast::LetDecl,
        span: Span,
    ) -> Option<(Option<String>, String)> {
        let name = &decl.name.text;
        if let Some(t) = decl.ty {
            self.note_enum_signal(name, t);
        }
        let sig = match decl.ty {
            Some(t) => self.sig_of_typeref(t, span),
            None => volt_ast::visit::expr_children(&self.ast.exprs[decl.value].kind)
                .get(1)
                .and_then(|&src| self.sync_source_sig(src)),
        };
        if let Some(sig) = sig {
            self.symbols.insert(name.clone(), sig);
        }
        let target = SyncTarget {
            dest: name,
            sliced: false,
            rhs: decl.value,
        };
        let bridge = self.try_emit_sync_bridge(module, clocks, target, span)?;
        if bridge.is_empty() {
            return None;
        }
        let line =
            sig.map(|sig| format!("    {} {name};{}", sig.decl_type(), self.enum_comment(name)));
        Some((line, bridge))
    }

    /// `sync(src, ..)` kaynağının imzası (yalın ad ise): sinyalin ya da
    /// sabitin bildirilen tipi.
    fn sync_source_sig(&mut self, src: Idx<Expr>) -> Option<Sig> {
        if let Some((_, ty, _)) = self.const_path(src) {
            return self.sig_of_typeref(ty, self.ast.exprs[src].span);
        }
        self.symbols.get(path_single(self.ast, src)?).copied()
    }

    /// sv-mapping.md §8 — `dest = sync(src, dst_clk)` / `sync3(...)` köprüsü.
    ///
    /// Kaynak alanda bir yakalama register'ı, hedef alanda N aşama üretir;
    /// yakalama, senkronizatöre kombinasyonel yol girmesini engeller ve
    /// kaynak saat portunu üretilen SV'de kullanılır kılar. Sabit kaynak
    /// SV'de bildirilmez: ilk aşamaya değeri yazılır (sv-mapping.md §10,
    /// #718) ve saati olmadığından yakalanmaz. RHS sync çağrısı değilse
    /// None döner (normal assign yolu); çağrı desteklenen biçimde değilse
    /// tanı üretilir ve boş chunk döner.
    fn try_emit_sync_bridge(
        &mut self,
        module: &'a ModuleDecl,
        clocks: &[ClockPort],
        target: SyncTarget<'_>,
        span: Span,
    ) -> Option<String> {
        let ast = self.ast;
        let ExprKind::Call { callee, args } = &ast.exprs[target.rhs].kind else {
            return None;
        };
        let stages: usize = match path_single(ast, *callee) {
            Some("sync") => 2,
            Some("sync3") => 3,
            _ => return None,
        };

        if target.sliced {
            self.future(
                span,
                &lstr!(
                    en: "sync() into an indexed or sliced target";
                    tr: "indeksli/dilimli hedefe sync()"
                ),
            );
            return Some(String::new());
        }
        let dest = target.dest.to_string();

        // Analiz (typeck) aynı tanıyı verir ve emit'i kapatır; burası
        // yalnız HIR'siz `emit()` çağrıları için (aynı kod ve metin).
        if args.len() != 2 {
            let name = if stages == 3 { "sync3" } else { "sync" };
            let got = args.len();
            self.error(
                ErrorCode::E2003,
                lstr!(en: "'{name}()' takes 2 arguments (source, destination clock), {got} given";
                      tr: "'{name}()' 2 argüman alır (kaynak, hedef saat), {got} verildi"),
                span,
                &lstr!(en: "write it as: dest = {name}(src, dst_clk)";
                       tr: "şöyle yazın: hedef = {name}(kaynak, hedef_saat)"),
            );
            return Some(String::new());
        }
        let (src_arg, clk_arg) = (args[0], args[1]);
        let Some(src) = self.sync_names.source(ast, src_arg).map(str::to_owned) else {
            self.future(
                span,
                &lstr!(
                    en: "sync() with a compound source expression (bind it with let first)";
                    tr: "bileşik kaynak ifadeli sync() — önce let ile bağlayın"
                ),
            );
            return Some(String::new());
        };
        let Some(dst_clk) = path_single(ast, clk_arg).map(str::to_owned) else {
            self.future(
                span,
                &lstr!(
                    en: "sync() whose clock argument is not a simple clock port name";
                    tr: "saat argümanı basit bir saat portu adı olmayan sync()"
                ),
            );
            return Some(String::new());
        };
        let Some(dst) = clocks.iter().find(|c| c.name == dst_clk).cloned() else {
            self.future(
                span,
                &lstr!(
                    en: "sync() whose clock argument '{dst_clk}' is not a clock port of this module";
                    tr: "saat argümanı '{dst_clk}' bu modülün saat portu olmayan sync()"
                ),
            );
            return Some(String::new());
        };

        let sig = self
            .sync_source_sig(src_arg)
            .or_else(|| self.symbols.get(&dest).copied());
        let Some(sig) = sig else {
            self.error(
                ErrorCode::E2005,
                lstr!(
                    en: "cannot determine the width of the sync() source '{src}'";
                    tr: "sync() kaynağı '{src}' genişliği belirlenemiyor"
                ),
                span,
                &lstr!(
                    en: "declare '{src}' as a port or register with an explicit type";
                    tr: "'{src}' portunu/register'ını açık tiple bildirin"
                ),
            );
            return Some(String::new());
        };

        // Kaynağın alanı → o alanın saat portu (yakalama aşaması için;
        // `@saat_portu` zinciri dahil, ADR-0153)
        let src_clock = path_single(ast, src_arg)
            .and_then(|s| {
                sync_capture::sync_capture_clock(ast, &self.domains, module, clocks, s, &dst.name)
            })
            .cloned();
        let input = match self.const_path(src_arg) {
            Some(_) => self.emit_in_own_type(src_arg, Some(sig)),
            None => src.clone(),
        };

        let base = format!("sync_{src}");
        self.sync_bridges.push(sv_collisions::SyncBridgeNames {
            base: base.clone(),
            span,
            capture: src_clock.is_some(),
            stages,
        });
        let ty = sig.decl_type();
        let zero = zero_of(sig);
        let src_label = src_clock.as_ref().map_or(src.as_str(), |c| c.name.as_str());

        let mut out = format!("    // CDC synchronizer: {src_label} -> {}\n", dst.name);
        if src_clock.is_some() {
            out.push_str(&format!("    {ty} {base}_src;\n"));
        }
        for i in 0..stages {
            out.push_str(&format!("    {ty} {base}_stage{i};\n"));
        }
        out.push('\n');

        if let Some(cap) = &src_clock {
            out.push_str(&sync_always_ff(
                &cap.name,
                &cap.info,
                &[(format!("{base}_src"), input.clone())],
                &zero,
            ));
            out.push_str("\n\n");
        }

        let mut prev = match src_clock {
            Some(_) => format!("{base}_src"),
            None => input,
        };
        let mut chain = Vec::with_capacity(stages);
        for i in 0..stages {
            let cur = format!("{base}_stage{i}");
            chain.push((cur.clone(), prev));
            prev = cur;
        }
        out.push_str(&sync_always_ff(&dst.name, &dst.info, &chain, &zero));
        out.push_str("\n\n");
        out.push_str(&format!("    assign {dest} = {prev};"));
        Some(out)
    }

    /// sv-mapping.md §4: always_ff + otomatik reset bloğu.
    fn emit_on_block(
        &mut self,
        module: &'a ModuleDecl,
        on: &'a OnBlock,
        domain: DomainInfo,
        reset: Option<ResetCfg>,
        span: Span,
        index: usize,
    ) -> String {
        let clk = match &on.trigger {
            OnTrigger::Clock(name) => name.text.clone(),
            OnTrigger::Reset(name) => {
                self.future(
                    span,
                    &lstr!(
                        en: "'on <clock>.reset' blocks";
                        tr: "'on <saat>.reset' blokları"
                    ),
                );
                name.text.clone()
            }
            OnTrigger::Error => unreachable!("tetikleyicisiz 'on' bloğunu flop_audit reddeder"),
        };
        let edge = domain.flop_edge();

        let mut out = String::new();
        let outer = self.begin_process();
        let (sensitivity, body) = match reset {
            Some(cfg) => {
                let mut body = format!("        if ({}) begin\n", cfg.condition());
                for line in self.reset_assignments(module, on) {
                    body.push_str(&format!("            {line}\n"));
                }
                body.push_str("        end else begin\n");
                for line in self.emit_block(on.body, 12) {
                    body.push_str(&line);
                    body.push('\n');
                }
                body.push_str("        end\n");
                (format!("{edge} {clk}{}", cfg.async_sensitivity()), body)
            }
            None => {
                let mut body = String::new();
                for line in self.emit_block(on.body, 8) {
                    body.push_str(&line);
                    body.push('\n');
                }
                (format!("{edge} {clk}"), body)
            }
        };
        // Yerel içeren süreç adlı bloktur (ADR-0083 Karar 11).
        match self.end_process(outer, "on", index, 8) {
            Some((label, decls)) => {
                out.push_str(&format!("    always_ff @({sensitivity}) begin : {label}\n"));
                for d in decls {
                    out.push_str(&d);
                    out.push('\n');
                }
            }
            None => out.push_str(&format!("    always_ff @({sensitivity}) begin\n")),
        }
        out.push_str(&body);
        out.push_str("    end");
        out
    }

    /// Bu on-bloğunda yazılan reg'ler, bildirim sırasıyla `reg <= init;`.
    fn reset_assignments(&mut self, module: &'a ModuleDecl, on: &'a OnBlock) -> Vec<String> {
        let ast = self.ast;
        let mut written = Vec::new();
        // Tasarıma yazılmayan koldaki yazma reset almaz: o kol yazılmaz.
        collect_written(
            ast,
            &|m| self.dead_arms(&m.arms),
            &ast.blocks[on.body],
            &mut written,
        );
        // ADR-0077: yazılan struct yaprağının kardeşleri de reset alır.
        for w in written.clone() {
            if let Some(sibs) = self.struct_notes.siblings_of(&self.module_name, &w) {
                for s in sibs {
                    if !written.contains(s) {
                        written.push(s.clone());
                    }
                }
            }
        }

        // Reset dalı her hedefi kapsar (ADR-0098 eki 2): register olmayan
        // hedefin reset değeri yoktur; flop_audit üretimden önce reddeder.
        let regs: Vec<&str> = module
            .body
            .iter()
            .filter_map(|&s| {
                if let StmtKind::Reg(r) = &ast.stmts[s].kind {
                    Some(r.name.text.as_str())
                } else {
                    None
                }
            })
            .collect();
        if let Some(w) = written.iter().find(|w| !regs.contains(&w.as_str())) {
            unreachable!("'{w}' register değil, reset değeri yok; flop_audit reddeder");
        }
        let mut lines = Vec::new();
        for &stmt_idx in &module.body {
            if let StmtKind::Reg(reg) = &ast.stmts[stmt_idx].kind {
                if written.iter().any(|w| w == &reg.name.text) {
                    let sig = self.symbols.get(&reg.name.text).copied();
                    if let Some(n) = self.array_dims.get(&reg.name.text).copied() {
                        lines.extend(self.array_reset_lines(&reg.name.text, reg.init, sig, n));
                        continue;
                    }
                    // Struct register'ının dizi alanı paketlenmiştir (ADR-0077).
                    let array = self.packed_arrays.get(&reg.name.text).copied();
                    self.note_packed(reg.init, array);
                    let init = self.emit_assigned(reg.init, sig);
                    lines.push(format!("{} <= {};", reg.name.text, init));
                }
            }
        }
        lines
    }

    /// Dizi reg reset satırları (ADR-0035). `'{default: v}` deseni Yosys
    /// tarafından desteklenmediğinden tekrar literali for döngüsüne,
    /// liste literali eleman atamalarına açılır — iki araç da kabul eder.
    fn array_reset_lines(
        &mut self,
        name: &str,
        init: Idx<Expr>,
        sig: Option<Sig>,
        n: u32,
    ) -> Vec<String> {
        match &self.ast.exprs[init].kind {
            // `reg r : [T; N] = COEFFS` — dizi sabiti literaline açılır.
            ExprKind::Path(_) if self.const_array_at(init).is_some() => {
                match self.const_path(init) {
                    Some((_, _, value)) => self.array_reset_lines(name, value, sig, n),
                    None => Vec::new(),
                }
            }
            ExprKind::ArrayLit(ArrayLitKind::Repeat { value, .. }) => {
                let value = *value;
                let v = self.emit_assigned(value, sig);
                vec![format!(
                    "for (int volt_i = 0; volt_i < {n}; volt_i = volt_i + 1) {name}[volt_i] <= {v};"
                )]
            }
            ExprKind::ArrayLit(ArrayLitKind::List(items)) => {
                let items = items.clone();
                items
                    .iter()
                    .enumerate()
                    .map(|(k, &e)| {
                        let v = self.emit_assigned(e, sig);
                        format!("{name}[{k}] <= {v};")
                    })
                    .collect()
            }
            ExprKind::IntLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Path(_)
            | ExprKind::Binary { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Index { .. }
            | ExprKind::Range { .. }
            | ExprKind::PartSelect { .. }
            | ExprKind::Field { .. }
            | ExprKind::Call { .. }
            | ExprKind::Cast { .. }
            | ExprKind::If { .. }
            | ExprKind::Match { .. }
            | ExprKind::StructLit { .. }
            | ExprKind::TupleLit(_)
            | ExprKind::Concat(_)
            | ExprKind::Todo { .. }
            | ExprKind::Error => {
                let v = self.emit_assigned(init, sig);
                vec![format!("{name} <= {v};")]
            }
        }
    }

    fn emit_block(&mut self, block: Idx<Block>, indent: usize) -> Vec<String> {
        let ast = self.ast;
        let ind = " ".repeat(indent);
        let mut lines = Vec::new();
        // Blok `let`'inin kapsamı içinde bulunduğu `{ }` (ADR-0083 Karar 8).
        self.push_local_scope();
        for stmt in &ast.blocks[block].stmts {
            match stmt {
                BlockStmt::NonBlockAssign { lhs, rhs, .. } => {
                    self.note_packed_target(lhs, *rhs);
                    let sig = self.lvalue_sig(lhs);
                    let lhs_s = self.emit_lvalue(lhs);
                    if self.as_match(*rhs).is_some() {
                        lines.extend(self.emit_match_case(&lhs_s, "<=", sig, *rhs, indent));
                        continue;
                    }
                    let rhs_s = self.emit_assigned(*rhs, sig);
                    lines.push(format!("{ind}{lhs_s} <= {rhs_s};"));
                }
                BlockStmt::BlockAssign { lhs, rhs, .. } => {
                    self.note_packed_target(lhs, *rhs);
                    let sig = self.lvalue_sig(lhs);
                    let lhs_s = self.emit_lvalue(lhs);
                    if self.as_match(*rhs).is_some() {
                        lines.extend(self.emit_match_case(&lhs_s, "=", sig, *rhs, indent));
                        continue;
                    }
                    let rhs_s = self.emit_assigned(*rhs, sig);
                    lines.push(format!("{ind}{lhs_s} = {rhs_s};"));
                }
                BlockStmt::If(if_stmt) => self.emit_if(if_stmt, indent, &mut lines),
                BlockStmt::Let(decl) => lines.extend(self.emit_block_let(decl, indent)),
                BlockStmt::Error => {}
                BlockStmt::Match(m) => self.emit_match(m, indent, &mut lines),
                // Derleme zamanı döngüsü: gövde iterasyon başına açılır.
                BlockStmt::For(f) => self.emit_for_in_block(f, indent, &mut lines),
            }
        }
        self.pop_local_scope();
        lines
    }

    /// `match` deyimi `case` yapısına iner (ADR-0032). Desen kapsamı:
    /// literal, literal `A | B` alternatifi ve joker `_` (→ default).
    /// Muhafız (guard) ile bağlama/yol/tuple desenleri sonraki aşamalarda.
    fn emit_match(&mut self, m: &'a MatchStmt, indent: usize, lines: &mut Vec<String>) {
        let ind = " ".repeat(indent);
        let scrut_sig = self.scrutinee_sig(m.scrutinee);
        let scrut_enum = self.enum_of_expr(m.scrutinee);
        let scrut = self.emit_in_own_type(m.scrutinee, scrut_sig);
        // ADR-0074 Karar 4: erişilemez kol atlanır; kapsayıcı `_`'sız enum
        // match'inde son adlı kol `default` olur (geçersiz kodlar dahil).
        let plan = scrut_enum.map(|d| self.enum_match_plan(&m.arms, d));
        // Tasarıma yazılmayan kol (HIR W2014, sv-mapping.md §19.1): ilk
        // joker koldan sonraki kol (#216; SV `default`'u yalnız başka etiket
        // eşleşmezse seçer, sonraki kol yazılsa jokerin önüne geçerdi) ve
        // değerleri önceki kollarda geçen kol (ADR-0075). Kural
        // `match_cover`'da, iki sınananda da `arm_cover`'dan.
        let skip = match &plan {
            Some(p) => p.skip.clone(),
            None => self.dead_arms(&m.arms),
        };
        // Canlı kolun önceki kollarda geçen değerleri etiket olmaz: ilk
        // eşleşen kol onları alır (ADR-0075 §5), ikinci etiket Verilator
        // CASEOVERLAP'tır (#633).
        let repeated = self.arm_cover(&m.arms).repeated;
        lines.push(format!("{ind}case ({scrut})"));
        for (i, arm) in m.arms.iter().enumerate() {
            if skip[i] {
                continue;
            }
            if let Some(p) = plan.as_ref().filter(|p| p.default_arm == Some(i)) {
                let names = &p.default_names;
                let invalid = if p.has_invalid_codes {
                    " (and invalid codes)"
                } else {
                    ""
                };
                lines.push(format!("{ind}    default: begin // {names}{invalid}"));
                self.emit_arm_body(arm, indent, lines);
                lines.push(format!("{ind}    end"));
                continue;
            }
            if arm.guard.is_some() {
                self.future(
                    arm.span,
                    &lstr!(
                        en: "'match' arm guards ('if' after a pattern)";
                        tr: "'match' kolu muhafızları (desenden sonra 'if')"
                    ),
                );
                continue;
            }
            let Some(label) = self.match_arm_label(arm.pattern, scrut_sig, scrut_enum, &repeated)
            else {
                continue;
            };
            lines.push(format!("{ind}    {label}: begin"));
            self.emit_arm_body(arm, indent, lines);
            lines.push(format!("{ind}    end"));
        }
        lines.push(format!("{ind}endcase"));
    }

    fn emit_arm_body(
        &mut self,
        arm: &'a volt_ast::MatchArm,
        indent: usize,
        lines: &mut Vec<String>,
    ) {
        match &arm.body {
            MatchArmBody::Block(b) => lines.extend(self.emit_block(*b, indent + 8)),
            MatchArmBody::Expr(e) => {
                let span = self.ast.exprs[*e].span;
                self.future(
                    span,
                    &lstr!(
                        en: "expression-bodied 'match' arms in statement position";
                        tr: "deyim konumunda ifade gövdeli 'match' kolları"
                    ),
                );
            }
        }
    }

    /// Kol etiketi: literal(ler) ve sabit adları (ADR-0085, değeri basılır)
    /// virgülle ayrılır, joker `default` olur; enum sınananda varyant yolu
    /// `<Enum>_<Varyant>` (ADR-0074). `repeated` içindeki alternatifler
    /// (değeri önceki bir kolda geçen yapraklar, `ArmCover::repeated`)
    /// yazılmaz.
    /// None → tanı üretildi ya da desen zaten hatalı, kol atlanır.
    fn match_arm_label(
        &mut self,
        pattern: Idx<Pattern>,
        scrut_sig: Option<Sig>,
        scrut_enum: Option<&'a volt_ast::EnumDecl>,
        repeated: &[Idx<Pattern>],
    ) -> Option<String> {
        let ast = self.ast;
        match &ast.patterns[pattern].kind {
            PatternKind::Path { path, args: None }
                if scrut_enum.is_some() && self.enum_variant_of_path(path).is_some() =>
            {
                self.emit_enum_variant(path)
            }
            PatternKind::Wildcard => Some("default".to_string()),
            // Sabit adı (ADR-0085) katlanmış değeriyle, sınananın
            // genişliğinde basılır: `16'd7` değil `8'd7` (Verilator WIDTH).
            // Enum tipli sabit adı deseni: varyantı ad zincirinden çıkmazsa
            // kolun kapsadığı kollar bilinemez, HIR'la aynı kollar yazılmaz.
            PatternKind::Literal(e) if self.refuse_unresolved_enum_const(*e) => None,
            PatternKind::Literal(e) => match (&ast.exprs[*e].kind, scrut_sig) {
                (volt_ast::ExprKind::Path(_), Some(sig)) => match self.eval_const(*e) {
                    Some(v) => {
                        Some(self.fmt_int(v, volt_ast::NumBase::Dec, Some(sig), ast.exprs[*e].span))
                    }
                    None => Some(self.emit_in_own_type(*e, scrut_sig)),
                },
                _ => Some(self.emit_in_own_type(*e, scrut_sig)),
            },
            PatternKind::Or(alts) => {
                if alts
                    .iter()
                    .any(|&a| matches!(ast.patterns[a].kind, PatternKind::Wildcard))
                {
                    return Some("default".to_string());
                }
                let mut labels = Vec::with_capacity(alts.len());
                for &a in alts.iter().filter(|a| !repeated.contains(a)) {
                    labels.push(self.match_arm_label(a, scrut_sig, scrut_enum, repeated)?);
                }
                Some(labels.join(", "))
            }
            PatternKind::Error => None, // parse tanısı zaten var
            PatternKind::Path { .. } | PatternKind::Tuple(_) => {
                self.future(
                    ast.patterns[pattern].span,
                    &lstr!(
                        en: "path and tuple patterns in 'match' (only constants and '_' map to SV)";
                        tr: "'match' içinde yol ve tuple desenleri (SV'ye yalnız sabitler ve '_' iner)"
                    ),
                );
                None
            }
        }
    }

    fn emit_if(&mut self, if_stmt: &'a IfStmt, indent: usize, lines: &mut Vec<String>) {
        let ind = " ".repeat(indent);
        let cond = self.emit_cond(if_stmt.cond);
        lines.push(format!("{ind}if ({cond}) begin"));
        lines.extend(self.emit_block(if_stmt.then_block, indent + 4));
        let mut current = if_stmt.else_branch.as_ref();
        loop {
            match current {
                None => {
                    lines.push(format!("{ind}end"));
                    break;
                }
                Some(ElseBranch::Block(block)) => {
                    lines.push(format!("{ind}end else begin"));
                    lines.extend(self.emit_block(*block, indent + 4));
                    lines.push(format!("{ind}end"));
                    break;
                }
                Some(ElseBranch::If(elif)) => {
                    let cond = self.emit_cond(elif.cond);
                    lines.push(format!("{ind}end else if ({cond}) begin"));
                    lines.extend(self.emit_block(elif.then_block, indent + 4));
                    current = elif.else_branch.as_ref();
                }
            }
        }
    }

    // ═══ LValue ═══════════════════════════════════════════════════

    fn emit_lvalue(&mut self, lv: &'a LValue) -> String {
        // Örnek portu hedef olamaz: tip denetimi E4011 verir (#378), sürücü
        // böyle bir tasarımı buraya getirmez.
        let mut out = lv.base.text.clone();
        let packed = self.packed_arrays.get(&lv.base.text).copied();
        for (n, suffix) in lv.suffixes.iter().enumerate() {
            match suffix {
                // Paketlenmiş dizi (ADR-0056): ilk indeks eleman part-select'i.
                LValueSuffix::Index(i) if n == 0 && packed.is_some() => {
                    let w = packed.map_or(1, |(s, _)| s.width);
                    let i = self.emit_plain(*i);
                    out.push_str(&packed_select(&i, w));
                }
                LValueSuffix::Index(i) => {
                    let i = self.emit_plain(*i);
                    out.push_str(&format!("[{i}]"));
                }
                LValueSuffix::Range { hi, lo } => {
                    let hi = self.emit_plain(*hi);
                    let lo = self.emit_plain(*lo);
                    out.push_str(&format!("[{hi}:{lo}]"));
                }
                LValueSuffix::PartSelect {
                    start,
                    width,
                    ascending,
                } => {
                    let s = self.emit_plain(*start);
                    let w = self.emit_plain(*width);
                    let op = if *ascending { "+:" } else { "-:" };
                    out.push_str(&format!("[{s} {op} {w}]"));
                }
                LValueSuffix::Field(name) => out.push_str(&format!(".{}", name.text)),
            }
        }
        out
    }

    /// `lv = value`: hedef paketlenmiş bir diziyse değerindeki dizi
    /// literallerini işaretler (ADR-0056, #135). Dizi register'ı
    /// `packed_arrays`'te yoktur (ADR-0035).
    fn note_packed_target(&mut self, lv: &LValue, value: Idx<Expr>) {
        let array = self.packed_arrays.get(&lv.base.text).copied();
        self.note_packed(value, array);
    }

    fn lvalue_sig(&mut self, lv: &LValue) -> Option<Sig> {
        let mut sig = self.symbols.get(&lv.base.text).copied();
        // Dizi tabanında ilk indeks ELEMANI seçer, biti değil (ADR-0035);
        // paketlenmiş port/wire dizisinde eleman imzası (ADR-0056).
        let packed = self.packed_arrays.get(&lv.base.text).copied();
        let mut is_array = self.array_dims.contains_key(&lv.base.text) || packed.is_some();
        for suffix in &lv.suffixes {
            sig = match suffix {
                LValueSuffix::Index(_) if is_array => {
                    is_array = false;
                    packed.map(|(s, _)| s).or(sig)
                }
                LValueSuffix::Index(_) => Some(Sig {
                    width: 1,
                    signed: false,
                }),
                LValueSuffix::Range { hi, lo } => {
                    let (hi, lo) = (self.eval_const(*hi)?, self.eval_const(*lo)?);
                    Some(Sig {
                        width: (hi.saturating_sub(lo) + 1) as u32,
                        signed: false,
                    })
                }
                LValueSuffix::PartSelect { width, .. } => {
                    let w = self.eval_const(*width)?;
                    Some(Sig {
                        width: w as u32,
                        signed: false,
                    })
                }
                LValueSuffix::Field(_) => None,
            };
        }
        sig
    }

    // ═══ Tipler (§2) ══════════════════════════════════════════════

    /// Port / wire imzası: skaler tipler `sig_of_typeref`; `[T; N]`
    /// paketlenmiş vektör olarak kaydedilir (ADR-0056) — toplam genişlik
    /// döner, eleman bilgisi `packed_arrays`'e yazılır.
    pub(crate) fn signal_sig(&mut self, name: &str, ty: Idx<TypeRef>, span: Span) -> Option<Sig> {
        if !matches!(
            self.ast.types[crate::alias::resolve(self.ast, ty)].kind,
            TypeRefKind::Array { .. }
        ) {
            return self.sig_of_typeref(ty, span);
        }
        let (elem, len) = self.array_reg_sig(ty, span)?;
        self.packed_arrays.insert(name.to_string(), (elem, len));
        Some(Sig {
            width: elem.width * len,
            signed: false,
        })
    }

    /// Tanılarda gösterilecek bildirim adı: açılmış `for` gövdesinde
    /// kaynaktaki ad (`pe_0` → `pe`), aksi hâlde kendisi.
    pub(crate) fn shown_name(&self, name: &volt_ast::Name) -> String {
        self.ast
            .generate
            .source_name(name.span, &name.text)
            .to_string()
    }

    /// Bir hedef modül portunun bağlama imzası (örnekleme): dizi port
    /// paketlenmiş toplam genişlik (ADR-0056).
    pub(crate) fn port_sig(&mut self, port: &volt_ast::Port) -> Option<Sig> {
        if reset_sync::is_raw_reset(self.ast, port) {
            return Some(Sig::BIT);
        }
        if !matches!(
            self.ast.types[crate::alias::resolve(self.ast, port.ty)].kind,
            TypeRefKind::Array { .. }
        ) {
            return self.sig_of_typeref(port.ty, port.span);
        }
        let (elem, len) = self.array_reg_sig(port.ty, port.span)?;
        Some(Sig {
            width: elem.width * len,
            signed: false,
        })
    }

    /// Dizi tipli portun eleman imzası ve eleman sayısı (ADR-0056); dizi
    /// olmayan port `None`.
    pub(crate) fn port_array(&mut self, port: &volt_ast::Port) -> Option<(Sig, u32)> {
        self.array_reg_sig(port.ty, port.span)
    }

    /// `[T; N]` reg tipi (ADR-0035): eleman imzası + eleman sayısı.
    /// Reg bildirimlerinde ve paketlenmiş port/wire dizilerinde
    /// çağrılır; iç içe dizi desteklenmez.
    pub(crate) fn array_reg_sig(&mut self, ty: Idx<TypeRef>, span: Span) -> Option<(Sig, u32)> {
        let TypeRefKind::Array { elem, len } =
            &self.ast.types[crate::alias::resolve(self.ast, ty)].kind
        else {
            return None;
        };
        let (elem, len) = (*elem, *len);
        // Struct dizisi ertelendi (ADR-0077 Karar 2: AoS eleman düzeni ayrı ADR).
        if let Some(decl) = volt_ast::struct_layout::struct_of_type(self.ast, elem) {
            let name = decl.name.text.clone();
            self.future(
                span,
                &lstr!(
                    en: "arrays of structs ('[{name}; N]'; use one signal per element or split the fields into arrays)";
                    tr: "struct dizileri ('[{name}; N]'; eleman başına bir sinyal kullanın ya da alanları dizilere ayırın)"
                ),
            );
            return None;
        }
        if let Some(decl) = self.enum_of_type(elem) {
            let name = decl.name.text.clone();
            self.future(
                span,
                &lstr!(
                    en: "arrays of enum '{name}'";
                    tr: "enum '{name}' dizileri"
                ),
            );
            return None;
        }
        let sig = self.sig_of_typeref(elem, span)?;
        match self.eval_const(len) {
            Some(n) if n >= 1 => Some((sig, n as u32)),
            _ => {
                // `as`, `~`, `clog2` (#422): tip denetimi değeri bilir,
                // üretici katlayamaz; tanı nedenini söyler.
                if let Some(found) = unfoldable::find(self.ast, &*self, len, None) {
                    self.refuse_unfoldable(
                        ErrorCode::E2005,
                        lstr!(
                            en: "the SystemVerilog emitter cannot fold the length of [T; N] yet";
                            tr: "SystemVerilog üreticisi [T; N] uzunluğunu henüz katlayamıyor"
                        ),
                        span,
                        &found,
                        unfoldable::Target::Length,
                    );
                    return None;
                }
                self.error(
                    ErrorCode::E2005,
                    lstr!(
                        en: "the length of [T; N] cannot be determined at compile time";
                        tr: "[T; N] uzunluğu derleme zamanında belirlenemiyor"
                    ),
                    span,
                    &lstr!(
                        en: "N must be a constant expression (e.g. [u32; 32])";
                        tr: "N sabit bir ifade olmalı (ör. [u32; 32])"
                    ),
                );
                None
            }
        }
    }

    pub(crate) fn sig_of_typeref(&mut self, ty: Idx<TypeRef>, span: Span) -> Option<Sig> {
        let kind = &self.ast.types[crate::alias::resolve(self.ast, ty)].kind;
        // Skaler genişlik tip denetimiyle aynı tablodan (#419).
        let scalar = volt_ast::bit_width::Scalar::of(kind).map(|s| s.bits());
        match kind {
            TypeRefKind::Bool | TypeRefKind::Clock => Some(Sig {
                width: scalar?,
                signed: false,
            }),
            TypeRefKind::UInt(n) => Some(Sig {
                width: *n as u32,
                signed: false,
            }),
            TypeRefKind::SInt(n) => Some(Sig {
                width: *n as u32,
                signed: true,
            }),
            TypeRefKind::Bits(e) | TypeRefKind::UIntN(e) | TypeRefKind::SIntN(e) => {
                let e = *e;
                let signed = matches!(
                    &self.ast.types[crate::alias::resolve(self.ast, ty)].kind,
                    TypeRefKind::SIntN(_)
                );
                // Test dili port genişliğini aynı fonksiyonla hesaplar
                // (#376, ADR-0132).
                let width = volt_ast::const_eval::width(self.ast, &*self, e);
                #[cfg(feature = "const-shadow")]
                self.note_const(
                    e,
                    Some("sig_of_typeref (width)"),
                    std::panic::Location::caller(),
                    width.as_ref().ok().map(|&w| i128::from(w)),
                );
                match width {
                    Ok(width) => Some(Sig { width, signed }),
                    Err(why) => {
                        // `as`, `~`, `clog2` (#422): tip denetimi değeri
                        // bilir, üretici katlayamaz; tanı nedenini söyler.
                        let found = match why {
                            volt_ast::const_eval::Unknown::NotConstant => {
                                unfoldable::find(self.ast, &*self, e, None)
                            }
                            volt_ast::const_eval::Unknown::TooDeep => None,
                        };
                        if let Some(found) = found {
                            self.refuse_unfoldable(
                                ErrorCode::E2005,
                                lstr!(
                                    en: "the SystemVerilog emitter cannot fold the width of bits<N> yet";
                                    tr: "SystemVerilog üreticisi bits<N> genişliğini henüz katlayamıyor"
                                ),
                                span,
                                &found,
                                unfoldable::Target::Width,
                            );
                            return None;
                        }
                        let help = match why {
                            volt_ast::const_eval::Unknown::NotConstant => lstr!(
                                en: "N must be a constant expression (e.g. bits<8>)";
                                tr: "N sabit bir ifade olmalı (ör. bits<8>)"
                            ),
                            volt_ast::const_eval::Unknown::TooDeep => {
                                let max = volt_ast::const_eval::MAX_CONST_DEPTH;
                                lstr!(
                                    en: "N is nested more than {max} levels deep (each operation and each constant name in a chain of constants is a level); write it with fewer levels, e.g. give a constant in the chain its value directly";
                                    tr: "N {max} düzeyden derin iç içe (her işlem ve bir sabit zincirindeki her sabit adı bir düzeydir); daha az düzeyle yazın, ör. zincirdeki bir sabite değerini doğrudan verin"
                                )
                            }
                        };
                        self.error(
                            ErrorCode::E2005,
                            lstr!(
                                en: "the width of bits<N> cannot be determined at compile time";
                                tr: "bits<N> genişliği derleme zamanında belirlenemiyor"
                            ),
                            span,
                            &help,
                        );
                        None
                    }
                }
            }
            // ADR-0003: 2 bit işaretli depolama (+1 = 01, 0 = 00, -1 = 11).
            TypeRefKind::Trit => Some(Sig {
                width: scalar?,
                signed: volt_ast::trit_code::SIGNED,
            }),
            // Ham reset GİRİŞ portu (ADR-0065) buraya gelmez; kalan konumlar.
            TypeRefKind::Reset(_) => {
                self.future(
                    span,
                    &lstr!(
                        en: "values of type 'reset' outside an input port";
                        tr: "giriş portu dışında 'reset' tipli değerler"
                    ),
                );
                None
            }
            TypeRefKind::Error => None, // parse tanısı zaten var
            TypeRefKind::Array { .. } => {
                self.future(
                    span,
                    &lstr!(
                        en: "array types here (arrays map to SV only as one-dimensional reg, port and wire types)";
                        tr: "bu konumda dizi tipleri (SV'ye yalnız tek boyutlu reg, port ve wire dizisi iner)"
                    ),
                );
                None
            }
            TypeRefKind::Tuple(_) => {
                self.future(span, &lstr!(en: "tuple types"; tr: "tuple tipleri"));
                None
            }
            TypeRefKind::Path { .. } => {
                if let Some(decl) = self.enum_of_type(ty) {
                    return self.enum_sig(decl, span);
                }
                let resolved = alias::resolve(self.ast, ty);
                if self.wide_int_type(resolved) {
                    return None;
                }
                let what = alias::describe_user_type(self.ast, resolved);
                self.future(span, &what);
                None
            }
        }
    }

    /// Struct yaprağının imzası (ADR-0077): dizi alanı paketlenmiş
    /// vektördür (ADR-0056), diğerleri `sig_of_typeref`.
    pub(crate) fn leaf_sig(&mut self, ty: Idx<TypeRef>, span: Span) -> Option<Sig> {
        match self.array_reg_sig(ty, span) {
            Some((elem, len)) => Some(Sig {
                width: elem.width * len,
                signed: false,
            }),
            None => self.sig_of_typeref(ty, span),
        }
    }

    fn sv_type_string(&mut self, ty: Idx<TypeRef>, span: Span) -> String {
        match self.sig_of_typeref(ty, span) {
            Some(sig) => sig.decl_type(),
            None => "logic".to_string(),
        }
    }
}

fn collect_written(
    ast: &SourceFile,
    dead: &dyn Fn(&MatchStmt) -> Vec<bool>,
    block: &Block,
    out: &mut Vec<String>,
) {
    for stmt in &block.stmts {
        match stmt {
            BlockStmt::NonBlockAssign { lhs, .. } | BlockStmt::BlockAssign { lhs, .. } => {
                if !out.contains(&lhs.base.text) {
                    out.push(lhs.base.text.clone());
                }
            }
            BlockStmt::If(if_stmt) => collect_written_if(ast, dead, if_stmt, out),
            BlockStmt::Match(m) => {
                let dead_arms = dead(m);
                for (arm, _) in m.arms.iter().zip(dead_arms).filter(|(_, d)| !d) {
                    match &arm.body {
                        MatchArmBody::Block(b) => collect_written(ast, dead, &ast.blocks[*b], out),
                        // Deyim konumunda ifade gövdeli kol atama yapamaz
                        // (emit E0003 verir).
                        MatchArmBody::Expr(_) => {}
                    }
                }
            }
            // Blok içi `for` açılır; gövdesinde yazılan reg de reset alır.
            BlockStmt::For(f) => collect_written(ast, dead, &ast.blocks[f.body], out),
            BlockStmt::Let(_) | BlockStmt::Error => {}
        }
    }
}

fn collect_written_if(
    ast: &SourceFile,
    dead: &dyn Fn(&MatchStmt) -> Vec<bool>,
    if_stmt: &IfStmt,
    out: &mut Vec<String>,
) {
    collect_written(ast, dead, &ast.blocks[if_stmt.then_block], out);
    match &if_stmt.else_branch {
        Some(ElseBranch::Block(b)) => collect_written(ast, dead, &ast.blocks[*b], out),
        Some(ElseBranch::If(elif)) => collect_written_if(ast, dead, elif, out),
        None => {}
    }
}

/// Paketlenmiş dizi elemanı seçimi (ADR-0056): `[W*i +: W]`; indeks
/// literalse çarpım katlanır (`[16 +: 8]`).
pub(crate) fn packed_select(index: &str, width: u32) -> String {
    format!("[{} +: {width}]", packed_start(index, width, 0))
}

/// Paketlenmiş dizinin `index` elemanının ilk biti, dizi vektörün
/// `offset` bitinden başlıyorsa (struct'ın dizi alanı, #618): `offset +
/// W*i`; literal indekste katlanır.
pub(crate) fn packed_start(index: &str, width: u32, offset: u32) -> String {
    match index.parse::<u64>() {
        Ok(i) => (u64::from(offset) + i * u64::from(width)).to_string(),
        Err(_) if offset == 0 => format!("{width} * ({index})"),
        Err(_) => format!("{offset} + {width} * ({index})"),
    }
}
