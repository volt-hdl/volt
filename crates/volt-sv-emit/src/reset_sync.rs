//! Ham reset portu ve bırakma senkronizörü (ADR-0065 §1-§2).
//!
//! `in ext_rst_n : reset(async, active_low)` beslediği her saat portu
//! için iki aşamalı bir zincir üretir (`rst_sync_<saat>_stage<i>`): ham
//! portla asenkron etkinleşir, saat kenarıyla senkron bırakılır. Alanın
//! register'ları zincirin son aşamasıyla sıfırlanır
//! (`ResetCfg::synced`); o alan otomatik `rst`/`rst_n` portu almaz.
//! Bağlama kuralı volt-hir `domain/rdc/facts.rs::feeds_of` ile aynıdır.

use std::collections::HashMap;

use volt_ast::builtin::BuiltinPrim;
use volt_ast::{
    ClockEdge, ExprKind, InstanceDecl, ItemKind, ModuleDecl, OnBlock, OnTrigger, Port, PortDir,
    RegDecl, ResetPolarity, SourceFile, StmtKind, TypeRefKind,
};

use volt_span::Span;

use crate::{ClockPort, DomainInfo};

/// Zincir uzunluğu (ADR-0065 §2; `@reset_stages(N)` gelecek iş).
pub(crate) const RESET_SYNC_STAGES: usize = 2;

/// Bir saat alanını besleyen ham reset portu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RawReset {
    pub(crate) name: String,
    /// Etkinleşme polaritesi: port türünden, yazılmamışsa alandan.
    pub(crate) polarity: ResetPolarity,
}

/// Zincir aşamasının adı; son aşama alanın reset sinyalidir.
pub(crate) fn stage_name(clk: &str, stage: usize) -> String {
    format!("rst_sync_{clk}_stage{stage}")
}

/// Ham reset portu: giriş yönlü `reset` tipli port.
pub(crate) fn is_raw_reset(ast: &SourceFile, port: &Port) -> bool {
    port.direction == PortDir::In
        && matches!(
            ast.types[crate::alias::resolve(ast, port.ty)].kind,
            TypeRefKind::Reset(_)
        )
}

/// ADR-0065 §1: tek anotasyonsuz ham port reset'li bütün alanları
/// besler; aksi hâlde `@D` anotasyonu saat portunun alanıyla eşleşen.
pub(crate) fn feeding_raw(
    ast: &SourceFile,
    module: &ModuleDecl,
    clock_domain: Option<&str>,
    info: &DomainInfo,
) -> Option<RawReset> {
    if info.reset.is_none() {
        return None;
    }
    let raws: Vec<&Port> = module
        .ports
        .iter()
        .filter(|p| is_raw_reset(ast, p))
        .collect();
    let port = match raws.as_slice() {
        [only] if only.domain.is_none() => *only,
        raws => *raws.iter().find(|r| {
            r.domain
                .as_ref()
                .is_some_and(|d| Some(d.text.as_str()) == clock_domain)
        })?,
    };
    let polarity = if let TypeRefKind::Reset(Some(spec)) =
        ast.types[crate::alias::resolve(ast, port.ty)].kind
    {
        spec.polarity
    } else {
        info.reset.polarity
    };
    Some(RawReset {
        name: port.name.text.clone(),
        polarity,
    })
}

/// Saat modülde reset'li bir flop sürebilecek bir yerde kullanılıyor mu
/// (ADR-0065 §5.2, ADR-0152 C1): `on clk` / `on clk.reset`, `reg(clk)`,
/// flop'larını reset'leyen yerleşik saat portu
/// (`BuiltinPrim::clock_resets_flops`), bir Volt modülü örneğinin
/// bağlaması ya da modül gövdesinde `sync(_, clk)`. Extern örneğinin
/// bağlaması reset taşımaz (extern'e reset gitmez; ayrım hedefin
/// `extern module` bildirimi, volt-hir `rdc::facts::is_extern_instance`
/// ile aynı kural). Hiç kullanılmayan saat örneklemez. Hedefi bulunmayan
/// örnek tutucu biçimde örnekler sayılır (deyim sırasında E0003).
///
/// Kural volt-hir'de `rdc::facts::reset_free_bindings` ve
/// `ClockFact::drives` olarak ikinci kez yaşar; ikisinin ayrışmasını
/// üretimden sonra `child_reset::check` yakalar (ADR-0152 C2).
pub(crate) fn samples_reset(ast: &SourceFile, module: &ModuleDecl, clk: &str) -> bool {
    let used = module.body.iter().any(|&s| match &ast.stmts[s].kind {
        StmtKind::On(OnBlock {
            trigger: OnTrigger::Clock(n) | OnTrigger::Reset(n),
            ..
        }) => n.text == clk,
        StmtKind::Reg(RegDecl {
            domain: Some(n), ..
        }) => n.text == clk,
        StmtKind::Instance(inst) => inst.bindings.iter().any(|b| {
            crate::path_single(ast, b.value) == Some(clk)
                && binding_carries_reset(ast, inst, &b.port_name.text)
        }),
        // Saati doğrudan kullanmayan deyimler; `sync(_, clk)` synced_to'da aranır.
        StmtKind::Reg(_)
        | StmtKind::Let(_)
        | StmtKind::Wire(_)
        | StmtKind::On(_)
        | StmtKind::Comb(_)
        | StmtKind::Assign(_)
        | StmtKind::For(_)
        | StmtKind::Expr(_)
        | StmtKind::Error => false,
    });
    used || synced_to(ast, module, clk)
}

/// Örneğin `port` bağlaması çocuğa reset taşır mı: yerleşik primitifte
/// tablodan, extern'de hayır, Volt modülünde ve bilinmeyen hedefte evet.
fn binding_carries_reset(ast: &SourceFile, inst: &InstanceDecl, port: &str) -> bool {
    let [seg] = inst.module_path.segments.as_slice() else {
        return true;
    };
    match BuiltinPrim::from_name(&seg.text) {
        Some(prim) => prim.clock_resets_flops(port),
        None => !is_extern_target(ast, &seg.text),
    }
}

/// `name` bir `extern module` bildirimi mi (aynı adlı Volt modülü önce
/// gelir: `Emitter::inst_target_named` ile aynı sıra).
fn is_extern_target(ast: &SourceFile, name: &str) -> bool {
    ast.items
        .iter()
        .find_map(|&i| match &ast.items_arena[i].kind {
            ItemKind::Module(m) => (m.name.text == name).then_some(false),
            ItemKind::Extern(e) => (e.name.text == name).then_some(true),
            ItemKind::Domain(_)
            | ItemKind::Fn(_)
            | ItemKind::Struct(_)
            | ItemKind::Enum(_)
            | ItemKind::Const(_)
            | ItemKind::TypeAlias(_)
            | ItemKind::Test(_)
            | ItemKind::Error => None,
        })
        .unwrap_or(false)
}

/// Saatin reset paylaşımındaki kimliği (ADR-0150 Karar 1: saat alandır).
/// Anotasyon bildirilmiş bir alansa alan; modülün başka bir saat portunu
/// anıyorsa o portun kimliği; anotasyonsuz port kendi örtük alanıdır
/// (domain-inference.md K2). `flop_audit::port_domain` ile aynı sıra.
pub(crate) fn clock_identity<'a>(
    domains: &HashMap<String, DomainInfo>,
    clocks: &'a [ClockPort],
    name: &'a str,
) -> ClockId {
    let mut cur = name;
    for _ in 0..=clocks.len() {
        let Some(port) = clocks.iter().find(|c| c.name == cur) else {
            break;
        };
        match &port.domain {
            None => return ClockId::Port(port.name.clone()),
            Some(d) if domains.contains_key(d) => return ClockId::Domain(d.clone()),
            Some(d) => cur = d,
        }
    }
    ClockId::Named(cur.to_string())
}

/// Reset paylaşımında bir saatin kimliği: bildirilmiş alan, örtük alanlı
/// port ya da çözülemeyen ad (sembolik alan, örnek çıkışı).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ClockId {
    Domain(String),
    Port(String),
    Named(String),
}

/// Modülün gövde aralığında `sync(_, clk)` çağrısı var mı. Aralık
/// deyim konumlarından: aynı dosyada, açılım bağlamı (`ctx`) gözetmeden
/// — monomorf kardeş kopyaları da sayılır (tutucu yön).
fn synced_to(ast: &SourceFile, module: &ModuleDecl, clk: &str) -> bool {
    let spans: Vec<Span> = module.body.iter().map(|&s| ast.stmts[s].span).collect();
    let Some(first) = spans.first() else {
        return false;
    };
    let file = first.file;
    let start = spans.iter().map(|s| s.start).min().unwrap_or(0);
    let end = spans.iter().map(|s| s.end).max().unwrap_or(0);
    ast.exprs.iter().any(|e| {
        let ExprKind::Call { callee, args } = &e.kind else {
            return false;
        };
        e.span.file == file
            && start <= e.span.start
            && e.span.end <= end
            && crate::path_single(ast, *callee) == Some("sync")
            && args.get(1).and_then(|&a| crate::path_single(ast, a)) == Some(clk)
    })
}

/// Üretilen metin `clock`'un zincir aşamalarından birini anıyor mu —
/// kuralın kaçırdığı bir tüketiciye karşı son güvence (ADR-0072).
pub(crate) fn chain_referenced(clock: &ClockPort, chunks: &[String], sva: Option<&str>) -> bool {
    clock.raw_reset.is_some()
        && (0..RESET_SYNC_STAGES).any(|i| {
            let name = stage_name(&clock.name, i);
            chunks.iter().any(|c| c.contains(&name)) || sva.is_some_and(|s| s.contains(&name))
        })
}

/// Saatin zincirini süren ham port: zincir yalnız ham portla beslenen,
/// kenarlı saatte vardır. Kenarsız saatte (`clock = none`) zincir yoktur:
/// tüketildiği her biçim ön uçta E3016'dır (ADR-0098, ADR-0156).
pub(crate) fn chain_raw(clock: &ClockPort) -> Option<&RawReset> {
    let raw = clock.raw_reset.as_ref()?;
    (!matches!(clock.info.edge, ClockEdge::None)).then_some(raw)
}

/// Ham portun basılı olduğu koşul, portun kendi polaritesiyle: zincir
/// bununla etkinleşir (ADR-0065 §2), formal düzenek bunu varsayar
/// (ADR-0163).
pub(crate) fn raw_asserted(raw: &RawReset) -> String {
    match raw.polarity {
        ResetPolarity::ActiveHigh => raw.name.clone(),
        ResetPolarity::ActiveLow => format!("!{}", raw.name),
    }
}

/// Ham port bir örneğin (extern ya da Volt modülü) bağlamasında olduğu
/// gibi okunuyor mu (ADR-0163). Bağlanan değer portun kendisidir:
/// `samples_reset`'in saat bağlaması gibi; reset'i `sync()`'ten ya da
/// `let`'ten geçirmek E2003'tür (ADR-0124). Modül düzeyi `for` ayrıştırıcıda
/// açılır (ADR-0056), örnekleri gövdededir.
pub(crate) fn reaches_instance(ast: &SourceFile, module: &ModuleDecl, raw: &str) -> bool {
    module.body.iter().any(|&s| {
        let StmtKind::Instance(inst) = &ast.stmts[s].kind else {
            return false;
        };
        inst.bindings
            .iter()
            .any(|b| crate::path_single(ast, b.value) == Some(raw))
    })
}

/// Saat portunun bırakma senkronizörü (ADR-0065 §2). Zincir ham portun
/// polaritesiyle etkinleşir; aşamaların değeri alanın polaritesidir
/// (farklıysa ilk aşamada evrilir). Kenarsız saatte (`clock = none`) zincir
/// yoktur: tüketildiği her biçim ön uçta E3016'dır (ADR-0098, ADR-0156;
/// #521'de burası çöküyordu).
pub(crate) fn synchronizer_block(clock: &ClockPort) -> Option<String> {
    let raw = chain_raw(clock)?;
    let clk = &clock.name;
    let edge = clock.info.flop_edge();
    let sens = match raw.polarity {
        ResetPolarity::ActiveHigh => format!("posedge {}", raw.name),
        ResetPolarity::ActiveLow => format!("negedge {}", raw.name),
    };
    let cond = raw_asserted(raw);
    let (asserted, released) = match clock.info.reset.polarity {
        ResetPolarity::ActiveHigh => ("1'b1", "1'b0"),
        ResetPolarity::ActiveLow => ("1'b0", "1'b1"),
    };
    let mut out = format!(
        "    // reset synchronizer: {} -> {clk} (async assert, sync release)\n",
        raw.name
    );
    for i in 0..RESET_SYNC_STAGES {
        out.push_str(&format!("    logic {};\n", stage_name(clk, i)));
    }
    out.push_str(&format!("    always_ff @({edge} {clk} or {sens}) begin\n"));
    out.push_str(&format!("        if ({cond}) begin\n"));
    for i in 0..RESET_SYNC_STAGES {
        out.push_str(&format!(
            "            {} <= {asserted};\n",
            stage_name(clk, i)
        ));
    }
    out.push_str("        end else begin\n");
    for i in 0..RESET_SYNC_STAGES {
        let prev = match i {
            0 => released.to_string(),
            _ => stage_name(clk, i - 1),
        };
        out.push_str(&format!("            {} <= {prev};\n", stage_name(clk, i)));
    }
    out.push_str("        end\n    end");
    Some(out)
}
