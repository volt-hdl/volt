//! Üreticinin test girişleri: sürücünün yolu (ADR-0141). AST tip
//! denetiminden geçer, üretici tip denetiminin tablosunu okur
//! (`TypeckResult::checked_types`); `prev()`'in ve Trit aritmetiğinin
//! genişliği, sabit değerler ve enum kodları oradan gelir.
//!
//! Sürücü ön ucun reddettiği birimi üreticiye vermez; buradaki yardımcılar
//! da vermez (girdi reddedilirse test düşer). Ön ucun reddettiği girdiyle
//! üreticinin kendi savunmasını sınayan testler [`defense`]'i kullanır.
//!
//! Her test ikilisi bu dosyanın bir kısmını kullanır.
#![allow(dead_code)]

use volt_ast::SourceFile;
use volt_diagnostics::{Diagnostic, Severity};
use volt_hir::AnalysisResult;
use volt_span::FileId;
use volt_sv_emit::{emit_unit, CheckedTypes, ConstArrayStyle, EmitOutput, SourceText, SvaMode};

/// SV metni ve tanılar (`emit`'in sonucu).
#[derive(Debug)]
pub struct EmitResult {
    pub sv: String,
    pub diagnostics: Vec<Diagnostic>,
}

impl EmitResult {
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    }
}

/// Ön ucun hata kodları (uyarılar hariç).
fn front_end_errors(analysis: &AnalysisResult) -> Vec<&'static str> {
    analysis
        .diagnostics
        .iter()
        .filter(|d| !d.code.is_warning())
        .map(|d| d.code.as_str())
        .collect()
}

/// Tip denetiminin tablosuyla üretir (`analysis` aynı `ast`'in sonucu).
fn emit_checked(
    ast: &SourceFile,
    analysis: &AnalysisResult,
    source_name: &str,
    source: &str,
    mode: SvaMode,
    style: ConstArrayStyle,
) -> EmitOutput {
    let checked = analysis.typeck.checked_types(ast);
    let sources = [SourceText {
        file: FileId(0),
        name: source_name,
        text: source,
    }];
    emit_unit(ast, source_name, &sources, mode, style, &checked)
}

/// Tip denetiminden geçen girdiyi üretir; `style` değişken indeksli const
/// dizilerin biçimi (ADR-0041).
pub fn emit_full_opts(
    ast: &SourceFile,
    source_name: &str,
    source: &str,
    mode: SvaMode,
    style: ConstArrayStyle,
) -> EmitOutput {
    let analysis = volt_hir::analyze(ast);
    let errors = front_end_errors(&analysis);
    assert!(
        errors.is_empty(),
        "ön uç girdiyi reddetti ({errors:?}): sürücü bu birimi üreticiye vermez; \
         üreticinin savunmasını sınayan test `typed::defense`'i kullanır"
    );
    emit_checked(ast, &analysis, source_name, source, mode, style)
}

/// Birden çok kaynak dosyalı birim (ADR-0042): sürücünün yoluyla (import
/// görünürlüğü `info`'dan, `check_imports`; sonra `analyze_unit`) tip
/// denetiminden geçen girdiyi `sources`'un adlarıyla üretir; `source_name`
/// ana dosyanın adı.
pub fn emit_sources(
    ast: &SourceFile,
    info: &volt_syntax::unit::UnitInfo,
    source_name: &str,
    sources: &[SourceText<'_>],
    mode: SvaMode,
) -> EmitOutput {
    let imports = volt_hir::check_imports(ast, info);
    let analysis = volt_hir::analyze_unit(ast, &imports.scopes);
    let errors: Vec<&str> = imports
        .diagnostics
        .iter()
        .filter(|d| !d.code.is_warning())
        .map(|d| d.code.as_str())
        .chain(front_end_errors(&analysis))
        .collect();
    assert!(
        errors.is_empty(),
        "ön uç girdiyi reddetti ({errors:?}): sürücü bu birimi üreticiye vermez"
    );
    let checked = analysis.typeck.checked_types(ast);
    emit_unit(
        ast,
        source_name,
        sources,
        mode,
        ConstArrayStyle::default(),
        &checked,
    )
}

/// SV ve `mode`'a göre SVA.
pub fn emit_full(ast: &SourceFile, source_name: &str, source: &str, mode: SvaMode) -> EmitOutput {
    emit_full_opts(ast, source_name, source, mode, ConstArrayStyle::default())
}

/// Yalnız SV (SVA'sız).
pub fn emit(ast: &SourceFile, source_name: &str) -> EmitResult {
    let out = emit_full(ast, source_name, "", SvaMode::None);
    EmitResult {
        sv: out.sv,
        diagnostics: out.diagnostics,
    }
}

/// Savunma testleri: ön ucun reddettiği girdi üreticiye yine de verilir.
///
/// Üretici ön uca güvenmez. Ön ucun kuralını kaçırdığı bir girdide ne
/// yazacağını tahmin etmez, kendi tanısını verir (ADR-0098 eki 2: flop
/// denetimi); sınırsız işe girmez (ADR-0081 Karar 11: açılım bütçesi,
/// döngü ve derinlik sınırları); tip denetiminin tablosunun tanımadığı
/// biçimde tahmin etmez, iç hataya düşer (ADR-0185). Sürücü böyle bir
/// birimi üreticiye hiç vermez; bu yollar yalnız bu testlerle sınanır.
///
/// Yardımcı önce ön ucun girdiyi `rejected_by` koduyla reddettiğini
/// doğrular: reddetmiyorsa test savunmayı değil sıradan yolu sınıyordur
/// ve düşer. Sonra tip denetiminin (hatalı birimdeki) tablosuyla üretir.
pub mod defense {
    use super::*;

    /// Ön ucun `rejected_by` ile reddettiği girdiyi üretir.
    pub fn emit_full_opts_rejected(
        ast: &SourceFile,
        source_name: &str,
        source: &str,
        mode: SvaMode,
        style: ConstArrayStyle,
        rejected_by: &str,
    ) -> EmitOutput {
        let analysis = volt_hir::analyze(ast);
        let errors = front_end_errors(&analysis);
        assert!(
            errors.contains(&rejected_by),
            "savunma testi: ön uç girdiyi {rejected_by} ile reddetmeli; verdiği hatalar: {errors:?}"
        );
        emit_checked(ast, &analysis, source_name, source, mode, style)
    }

    /// [`emit_full_opts_rejected`], varsayılan const dizi biçimiyle.
    pub fn emit_full_rejected(
        ast: &SourceFile,
        source_name: &str,
        source: &str,
        mode: SvaMode,
        rejected_by: &str,
    ) -> EmitOutput {
        emit_full_opts_rejected(
            ast,
            source_name,
            source,
            mode,
            ConstArrayStyle::default(),
            rejected_by,
        )
    }

    /// Tablonun eksik kaldığı durum (ADR-0185): girdi ön uçtan geçer ama
    /// üretici tip denetiminin tablosu yerine boş tablo alır, tablo hiçbir
    /// düğümü tanımaz. Ön ucun reddettiği girdi bu duruma varmaz (tip
    /// denetimi hatalı ifadeye de değer yazar); tablonun bir düğümü
    /// tanımaması ancak tablonun eksik olmasıyla olur. Üretici tanımadığı
    /// düğümde tahmin etmez.
    pub fn emit_with_empty_table(ast: &SourceFile, source_name: &str) -> EmitOutput {
        let analysis = volt_hir::analyze(ast);
        let errors = front_end_errors(&analysis);
        assert!(
            errors.is_empty(),
            "eksik tablo testi: girdi ön uçtan geçmeli, eksik olan tablodur; hatalar: {errors:?}"
        );
        let sources = [SourceText {
            file: FileId(0),
            name: source_name,
            text: "",
        }];
        emit_unit(
            ast,
            source_name,
            &sources,
            SvaMode::None,
            ConstArrayStyle::default(),
            &CheckedTypes::default(),
        )
    }

    /// Yalnız SV (SVA'sız).
    pub fn emit_rejected(ast: &SourceFile, source_name: &str, rejected_by: &str) -> EmitResult {
        let out = emit_full_rejected(ast, source_name, "", SvaMode::None, rejected_by);
        EmitResult {
            sv: out.sv,
            diagnostics: out.diagnostics,
        }
    }
}
