//! Derlemenin yükleme sonrası aşamaları (ADR-0070, ADR-0194 K2): yüklenmiş
//! birimden tanılara ve SV'ye. `volt build` ve `volt check` (`compile_all`)
//! ile `compile_never_panics` fuzz hedefi bu dosyayı kullanır; ikinci bir
//! boru hattı yoktur.
//!
//! Dosya sistemi görülmez: `@source` dosyalarının yeri ve test veri
//! dosyaları [`Env`]'den gelir (sürücüde diskten, fuzz'da bellekten).

use volt_diagnostics::{Diagnostic, Severity};
use volt_hir::unit_load::{LoadedUnit, TestTarget};
use volt_hir::{ExternSourceFile, SemanticStages, SourceLocator, TestFileLoader};
use volt_sv_emit::{CheckedTypes, ConstArrayStyle, EmitOutput, SvaMode};

/// Aşamaların birim dışından aldıkları.
pub struct Env<'a> {
    /// Ana dosyanın adı (birleşik SV başlığı).
    pub source_name: &'a str,
    /// `@source` yolları (ADR-0076).
    pub locator: &'a dyn SourceLocator,
    /// Test blokları için veri dosyaları (ADR-0058).
    pub test_files: &'a dyn TestFileLoader,
    /// Test bloklarının denetlendiği hedef (ADR-0101).
    pub test_target: &'a TestTarget,
    pub sva_mode: SvaMode,
}

/// Aşamaların sonucu.
pub struct Outcome {
    /// Koşan bütün aşamaların tanıları, toplayıcıdan geçmiş
    /// (`annotate_generate`).
    pub diagnostics: Vec<Diagnostic>,
    /// Üretici koştuysa ürünler: önceki aşamaların hepsi hatasızdır.
    pub products: Option<Products>,
}

/// Üreticiye ulaşan birimin ürünleri. Üretici hata verdiyse de doludur.
pub struct Products {
    /// `@source`'lu extern modüllerin çözülmüş dosyaları (ADR-0076).
    pub extern_sources: Vec<ExternSourceFile>,
    /// Anlamsal aşamalar; hatasız oldukları için hepsi doludur.
    pub semantic: SemanticStages,
    /// Üreticinin çıktısı; tanıları [`Outcome::diagnostics`]'e taşınmıştır.
    pub emitted: EmitOutput,
}

pub fn count_errors(diags: &[Diagnostic]) -> usize {
    diags
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count()
}

/// Aşamalar sırayla; hatalı aşamadan sonrakiler atlanır.
pub fn run(unit: &LoadedUnit, env: &Env<'_>) -> Outcome {
    let mut diagnostics = Vec::new();
    let products = gated(unit, env, &mut diagnostics);
    Outcome {
        // Açılmış `for` yinelemelerine düşen tanılara bağlam notu (ADR-0056).
        diagnostics: volt_hir::annotate_generate(&unit.parsed.ast, diagnostics),
        products,
    }
}

fn gated(unit: &LoadedUnit, env: &Env<'_>, out: &mut Vec<Diagnostic>) -> Option<Products> {
    let ast = &unit.parsed.ast;
    out.extend(unit.parsed.diagnostics.iter().cloned());
    if count_errors(out) > 0 {
        return None;
    }

    // ── Aşama 1b: uygulanmayan nitelikler (ADR-0048, W0021) — Volt.toml
    // `[lint] unenforced_attributes = "allow"` ile susturulabilir.
    let lint_unenforced = unit
        .manifest
        .as_ref()
        .map_or_else(Default::default, |m| m.lint_unenforced);
    out.extend(volt_hir::pre_resolve_checks(ast, lint_unenforced));

    // ── Aşama 2a: import çözümlemesi — bulunamayan dosya (E1011),
    // döngü (E1006), özel öğe (E1004), belirsizlik (E1010) ──
    out.extend(unit.diagnostics.iter().cloned());
    let imports = volt_hir::check_imports(ast, &unit.info);
    out.extend(imports.diagnostics);
    // ── Aşama 2b: extern SV kaynakları (ADR-0076) — `@source` yolu proje
    // dışında ya da dosya yok: E1012 ──
    let (extern_sources, extern_diags) = volt_hir::resolve_extern_sources(ast, env.locator);
    out.extend(extern_diags);
    if count_errors(out) > 0 {
        return None;
    }

    // ── Aşama 2-4: birim modu çözümleme (ADR-0042) + paylaşılan kapılı
    // boru hattı (ADR-0070, LSP ile aynı fonksiyon) ──
    let resolve = volt_hir::resolve_unit(ast, &imports.scopes);
    let semantic =
        volt_hir::run_semantic_stages(ast, resolve, Some(env.test_files), env.test_target, out);
    // Tip denetiminin üreticiye cevabı (ADR-0141: `prev()`'in genişliği ve
    // işareti, #413).
    let checked = semantic.typeck.as_ref()?.checked_types(ast);
    if count_errors(out) > 0 {
        return None;
    }

    // ── Aşama 5: emit (E2005 literal boyutlandırma; F4a SVA). `check`
    // için de koşar, çıktısı atılır (ADR-0070) ──
    let mut emitted = emit(unit, env, &checked);
    out.append(&mut emitted.diagnostics);
    Some(Products {
        extern_sources,
        semantic,
        emitted,
    })
}

/// Üretici: hatasız analiz edilmiş birimden SV.
pub fn emit(unit: &LoadedUnit, env: &Env<'_>, checked: &CheckedTypes) -> EmitOutput {
    let names = unit.source_names();
    let sources = volt_sv_emit::unit_source_texts(&names, &unit.map);
    volt_sv_emit::emit_unit(
        &unit.parsed.ast,
        env.source_name,
        &sources,
        env.sva_mode,
        ConstArrayStyle::default(),
        checked,
    )
}
