//! Bütün derleyiciyi bellekte koşan ortak yol ve süreç içi kâhinler
//! (ADR-0194 K2). `compile_never_panics` fuzz hedefi ve
//! `compile_oracle_tests` bu dosyayı kullanır.
//!
//! [`check`] metni sürücünün yolundan geçirir: `load_unit_in_memory`
//! (`volt build`'in birim yükleyicisi, dosya sistemi kapalı) ve
//! `stages::run` (`compile_all`'ın aşamaları, aynı kaynak dosya). Kip
//! `--emit=sva`'nınkidir (`SvaMode::Separate`): SV ve kontratların `.sva`
//! dosyaları üretilir.
//!
//! Dosya sistemi, dış araç ve ağ yoktur:
//! - `use` ile istenen `std` dışı paket diskte yokmuş gibi E1011 alır;
//! - `@source` yolu projenin içini gösteriyorsa dosya varmış gibi kabul
//!   edilir (derleyici onun içini okumaz), dışını gösteriyorsa E1012 alır;
//! - test bloğunun `load(...)` ettiği dosya yoktur.
//!
//! Kâhinler ([`Oracle`]) ayrı fonksiyonlardır: her birinin bozuk bir girdi
//! ya da sonuçta kırmızı verdiğini `compile_oracle_tests` gösterir. Panik
//! ve taşma için ayrı kod yoktur: panik çağırana çıkar.

#![allow(dead_code)]

pub mod table_gap;
pub mod unrolled;

use std::collections::HashSet;
use std::fmt;
use std::path::{Path, PathBuf};

use volt_ast::checked::CheckedConst;
use volt_ast::visit::walk_expr;
use volt_ast::{
    BinOp, Expr, ExprKind, Idx, ItemKind, MatchArmBody, Pattern, PatternKind, SourceFile, UnOp,
};
use volt_diagnostics::Diagnostic;
use volt_hir::resolve::DefKind;
use volt_hir::unit_load::{load_unit_in_memory, LoadedUnit, TestTarget};
use volt_hir::{AnalysisResult, SemanticStages, SourceLocator, TestFileError, TestFileLoader};
use volt_span::{FileId, SourceMap, Span};
use volt_sv_emit::{CheckedTypes, EmitOutput, SvaMode};

use crate::{const_shadow, ir_shadow, stages};

/// Fuzz girdisinin birimdeki adı.
const NAME: &str = "fuzz.volt";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Oracle {
    /// Her tanı `Diagnostic::validate`'ten geçer (konum, ileti, çözüm).
    Diagnostic,
    /// Hata tanısı olmayan tasarımda tipi `<hata>` olan ifade yoktur.
    ErrorType,
    /// Aynı birimin iki üretimi bayt bayt aynıdır.
    TwoEmissions,
    /// IR doğrulayıcısının kuralları (`volt_ir::verify`).
    IrVerifier,
    /// IR gölgesi: her sinyalin kodlaması üreticinin bildirdiğiyle aynı.
    IrShadow,
    /// Sabit gölgesi: üreticinin sabitleri tip denetiminin değerleriyle aynı.
    ConstShadow,
}

/// Bir kâhinin yakaladığı tutarsızlık.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub oracle: Oracle,
    pub detail: String,
    /// Sabit tablosunda değeri olmayan okuma ([`table_gap`], #790).
    pub unrecorded: bool,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{:?}] {}", self.oracle, self.detail)
    }
}

/// Girdinin hatasız geçtiği son aşama.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reached {
    /// Ayrıştırma hatası var.
    Nothing,
    Parse,
    Resolve,
    Type,
    /// Alan, güven, zaman ve öteki anlamsal denetimler.
    Semantic,
    /// SV üretildi, hata yok.
    Emit,
}

pub struct Report {
    pub reached: Reached,
    /// Ayrıştırmadan sonra atlandı mı (#782, [`unrolled`])?
    pub skipped: bool,
    /// İkinci geçiş koştu mu ([`SECOND_PASS_MAX_SV`])?
    pub second_pass: bool,
    /// Sayılan, bulgu olmayan eksik tablo değerleri (#790, [`table_gap`]).
    pub unrecorded: usize,
    pub findings: Vec<Finding>,
}

/// Bir girdinin derlemesinden kâhinlerin okuduğu her şey.
pub struct Compiled {
    /// Kutuda: sabit gölgesinin kaydı AST'nin adresini taşır.
    pub unit: Box<LoadedUnit>,
    pub diagnostics: Vec<Diagnostic>,
    pub reached: Reached,
    /// Hatasız üretilmiş birimde dolu.
    pub products: Option<Products>,
}

pub struct Products {
    pub analysis: AnalysisResult,
    pub checked: CheckedTypes,
    /// Sürücünün yolundaki üretim.
    pub emitted: EmitOutput,
    /// Birinci üretim [`SECOND_PASS_MAX_SV`]'den uzunsa `None`.
    pub second: Option<SecondPass>,
}

/// Birinci üretimin yanında koşan her şey: ikinci üretim, gölgelerin kaydı
/// ve IR.
pub struct SecondPass {
    /// Gölgelerin kaydı açıkken ikinci üretim: birinciyle eşitliği hem
    /// üretimin belirlenimciliğini hem kaydın çıktıyı değiştirmediğini söyler.
    pub again: EmitOutput,
    pub ir_notes: Vec<volt_sv_emit::ir_shadow::ModuleNote>,
    pub const_notes: volt_sv_emit::const_shadow::Notes,
    pub built: volt_ir::Built,
}

/// Birleşik SV'si bundan uzun olan tasarımda ikinci üretim, gölgeler ve IR
/// koşmaz: panik, tanı ve tip kâhinleri kalır. Blok içi iç içe `for`, 144
/// baytlık bir girdiden 16 MB SV yazabilir (255 x 256 bileşim, ADR-0174'ün
/// bütçesi içinde); ikinci geçiş orada sürenin yarısından çoğudur ve
/// libFuzzer'ın girdi başına 10 saniyesini tüketir. Girdi uzunluğunu
/// kısmak bunu çözmez. Tohumların hepsi sınırın altındadır:
/// en büyüğü, bütçenin sınırındaki `ui/pass/6432`, 1,7 MB
/// (`every_seed_passes_every_oracle`).
pub const SECOND_PASS_MAX_SV: usize = 1 << 21;

/// Diski olmayan bir dünya: `@source` ve test verisi.
struct NoDisk;

impl SourceLocator for NoDisk {
    fn locate(&self, _file: FileId, rel_path: &str) -> Result<PathBuf, TestFileError> {
        volt_hir::normalize_data_path(rel_path, 0)
            .map(|parts| parts.iter().collect())
            .ok_or(TestFileError::OutsideProject)
    }
}

impl TestFileLoader for NoDisk {
    fn load(&self, _rel_path: &str) -> Result<String, TestFileError> {
        Err(TestFileError::NotFound("no file system".into()))
    }
}

/// Metni bütün derleyiciden geçirir ve bütün kâhinleri koşar. Çağıranın
/// yığınında koşar; derleyicinin sınırı için [`check_on_compiler_stack`].
///
/// Blok içi döngüleri [`unrolled::MAX_UNROLLED`]'dan çok deyime açılan
/// girdi yalnız ayrıştırılır (#782): panik ve ayrıştırıcının tanıları orada
/// da bulgudur, sonraki aşamalar koşmaz.
pub fn check(text: &str) -> Report {
    let unit = load(text);
    if unrolled::unrolled_statements(&unit.parsed.ast) > unrolled::MAX_UNROLLED {
        let clean = unit.parsed.diagnostics.iter().all(|d| d.code.is_warning());
        return Report {
            reached: if clean {
                Reached::Parse
            } else {
                Reached::Nothing
            },
            skipped: true,
            second_pass: false,
            unrecorded: 0,
            findings: well_formed(&unit.parsed.diagnostics),
        };
    }
    let compiled = compile_unit(unit);
    let (findings, unrecorded) = table_gap::split(judge(&compiled), table_gap::TABLE_GAP_ISSUE);
    Report {
        reached: compiled.reached,
        skipped: false,
        second_pass: compiled
            .products
            .as_ref()
            .is_some_and(|p| p.second.is_some()),
        unrecorded,
        findings,
    }
}

/// [`check`], sürücünün `main`'i gibi derleyici yığınında (64 MB, ADR-0080):
/// kullanıcıda olmayan bir yığın taşması bulgu olmaz, olan da saklanmaz.
pub fn check_on_compiler_stack(text: &str) -> Report {
    volt_syntax::with_compiler_stack(|| check(text))
}

/// Metinden SV'ye: sürücünün yolu, ardından kâhinlerin istediği ikinci
/// üretim ve IR.
pub fn compile(text: &str) -> Compiled {
    compile_unit(load(text))
}

fn load(text: &str) -> Box<LoadedUnit> {
    Box::new(
        load_unit_in_memory(Path::new(NAME), text.to_string()).expect("bellekten yükleme G/Ç'siz"),
    )
}

fn compile_unit(unit: Box<LoadedUnit>) -> Compiled {
    let env = stages::Env {
        source_name: NAME,
        locator: &NoDisk,
        test_files: &NoDisk,
        test_target: &TestTarget::Partial(None),
        sva_mode: SvaMode::Separate,
    };
    let outcome = stages::run(&unit, &env);
    let reached = reached(&outcome);
    let products = outcome
        .products
        .filter(|_| reached == Reached::Emit)
        .map(|p| products(&unit, &env, p.semantic, p.emitted));
    Compiled {
        unit,
        diagnostics: outcome.diagnostics,
        reached,
        products,
    }
}

fn products(
    unit: &LoadedUnit,
    env: &stages::Env<'_>,
    semantic: SemanticStages,
    emitted: EmitOutput,
) -> Products {
    let (Some(typeck), Some(domain)) = (semantic.typeck, semantic.domain) else {
        unreachable!("üretici yalnız dolu aşamalarla koşar");
    };
    let analysis = AnalysisResult {
        resolve: semantic.resolve,
        typeck,
        domain,
        diagnostics: Vec::new(),
    };
    let checked = analysis.typeck.checked_types(&unit.parsed.ast);
    let second = (emitted.sv.len() <= SECOND_PASS_MAX_SV).then(|| {
        let ((again, ir_notes), const_notes) = volt_sv_emit::const_shadow::record(|| {
            volt_sv_emit::ir_shadow::record(|| stages::emit(unit, env, &checked))
        });
        SecondPass {
            again,
            ir_notes,
            const_notes,
            built: volt_ir::build(&unit.parsed.ast, &analysis),
        }
    });
    Products {
        analysis,
        checked,
        emitted,
        second,
    }
}

/// Bütün kâhinler. Eksik tablo değeri burada bulgudur; [`check`] onu
/// sayılanlara ayırır ([`table_gap`]).
pub fn judge(c: &Compiled) -> Vec<Finding> {
    let mut out = well_formed(&c.diagnostics);
    let Some(p) = &c.products else {
        return out;
    };
    let ast = &c.unit.parsed.ast;
    let map = &c.unit.map;
    out.extend(no_error_type(ast, map, &p.analysis, &p.checked));
    let Some(second) = &p.second else {
        return out;
    };
    out.extend(same_output(&p.emitted, &second.again));
    out.extend(ir_is_valid(&second.built.design));
    out.extend(ir_agrees(ast, &second.built, &second.ir_notes));
    out.extend(constants_agree(
        ast,
        &p.analysis.resolve,
        &p.checked,
        map,
        &second.const_notes,
    ));
    out
}

fn reached(outcome: &stages::Outcome) -> Reached {
    let errors: Vec<&str> = outcome
        .diagnostics
        .iter()
        .filter(|d| !d.code.is_warning())
        .map(|d| d.code.as_str())
        .collect();
    if errors.is_empty() {
        return Reached::Emit;
    }
    if outcome.products.is_some() {
        return Reached::Semantic;
    }
    // Aşama tanı kodunun yüzlüğündedir (error-codes: E0 söz dizimi, E1 ad,
    // E2 ve E4 tip, ötekiler sonraki denetimler); yalnız sayaç için.
    let any = |p: &[&str]| errors.iter().any(|c| p.iter().any(|p| c.starts_with(p)));
    if any(&["E0"]) {
        Reached::Nothing
    } else if any(&["E1"]) {
        Reached::Parse
    } else if any(&["E2", "E4"]) {
        Reached::Resolve
    } else {
        Reached::Type
    }
}

fn finding(oracle: Oracle, detail: String) -> Finding {
    Finding {
        oracle,
        detail,
        unrecorded: false,
    }
}

fn place(map: &SourceMap, span: Span) -> String {
    let (line, col) = map.line_col(span);
    let file = map.path(span.file).display();
    let text = map
        .source(span.file)
        .get(span.start as usize..span.end as usize)
        .unwrap_or("?");
    format!("{file}:{line}:{col} `{text}`")
}

fn well_formed(diagnostics: &[Diagnostic]) -> Vec<Finding> {
    diagnostics
        .iter()
        .filter_map(|d| d.validate().err())
        .map(|e| finding(Oracle::Diagnostic, e))
        .collect()
}

/// Hiç örneklenmemiş generic modülün gövdesi dışarıdadır: parametresinin
/// değeri yoktur, SV'si yazılmaz (ADR-0111, W1006). Sabitlerdeki yerleşik
/// çağrılar için: [`evaluated_calls`].
fn no_error_type(
    ast: &SourceFile,
    map: &SourceMap,
    analysis: &AnalysisResult,
    checked: &CheckedTypes,
) -> Vec<Finding> {
    let typeck = &analysis.typeck;
    let evaluated = evaluated_calls(ast, &analysis.resolve, checked);
    let templates: Vec<Span> = ast
        .items
        .iter()
        .map(|&i| &ast.items_arena[i])
        .filter(|i| matches!(&i.kind, ItemKind::Module(m) if !m.generics.is_empty()))
        .map(|i| i.span)
        .collect();
    let in_template = |s: Span| {
        templates
            .iter()
            .any(|t| t.file == s.file && t.start <= s.start && s.end <= t.end)
    };
    ast.exprs
        .iter_idx()
        .filter(|(e, expr)| {
            typeck
                .expr_types
                .get(e)
                .is_some_and(|&t| typeck.types.is_error(t))
                && !in_template(expr.span)
                && !evaluated.contains(e)
        })
        .map(|(_, expr)| finding(Oracle::ErrorType, place(map, expr.span)))
        .collect()
}

/// Üst düzey bir `const`'ın değerinde yerleşik fonksiyon çağrısı içeren
/// ifadeler. Tip denetimi `sync`, `sync3` ve `prev` dışındaki yerleşikleri
/// tiplemez; sabitte onları sabit değerlendirici hesaplar ve değer
/// bildirilen tipe sığmıyorsa E2010 verir. Yalnız tabloda değeri olan
/// ifade buradadır, bir de değerlendirilmeyen kolunki ([`untaken_arms`]).
fn evaluated_calls(
    ast: &SourceFile,
    resolve: &volt_hir::ResolveResult,
    checked: &CheckedTypes,
) -> HashSet<Idx<Expr>> {
    let calls_builtin = |e: Idx<Expr>| {
        let mut found = false;
        walk_expr(ast, e, |x| {
            if let ExprKind::Call { callee, .. } = ast.exprs[x].kind {
                found |= resolve
                    .resolutions
                    .get(&callee)
                    .is_some_and(|&d| matches!(resolve.def_kind(d), DefKind::Builtin(_)));
            }
        });
        found
    };
    let untaken = untaken_arms(ast, checked);
    let mut out = HashSet::new();
    for &item in &ast.items {
        if let ItemKind::Const(c) = &ast.items_arena[item].kind {
            walk_expr(ast, c.value, |e| {
                let known =
                    checked.const_value(e, ast.exprs[e].span).is_some() || untaken.contains(&e);
                if known && calls_builtin(e) {
                    out.insert(e);
                }
            });
        }
    }
    out
}

fn same_output(one: &EmitOutput, two: &EmitOutput) -> Vec<Finding> {
    let mut files = vec![("birleşik SV".to_string(), &one.sv, &two.sv)];
    for (a, b) in one.modules.iter().zip(&two.modules) {
        files.push((format!("{}.sv", a.name), &a.sv, &b.sv));
    }
    for (a, b) in one.sva_files.iter().zip(&two.sva_files) {
        files.push((format!("{}.sva", a.checker_name), &a.content, &b.content));
    }
    let mut out: Vec<Finding> = files
        .into_iter()
        .filter(|(_, a, b)| a != b)
        .map(|(name, a, b)| {
            let line = a.lines().zip(b.lines()).position(|(x, y)| x != y);
            finding(
                Oracle::TwoEmissions,
                format!("{name}: iki üretim farklı, satır {:?}", line.map(|l| l + 1)),
            )
        })
        .collect();
    if one.modules.len() != two.modules.len() || one.sva_files.len() != two.sva_files.len() {
        out.push(finding(
            Oracle::TwoEmissions,
            "iki üretimin dosya sayısı farklı".into(),
        ));
    }
    out
}

fn ir_is_valid(design: &volt_ir::Design) -> Vec<Finding> {
    volt_ir::verify(design)
        .into_iter()
        .map(|v| {
            finding(
                Oracle::IrVerifier,
                format!("{:?} {}: {}", v.rule, v.at, v.detail),
            )
        })
        .collect()
}

/// `ir_shadow_tests`'in derlemde sıfır tuttuğu her şey; bilinen #443
/// bulgu değildir.
fn ir_agrees(
    ast: &SourceFile,
    built: &volt_ir::Built,
    notes: &[volt_sv_emit::ir_shadow::ModuleNote],
) -> Vec<Finding> {
    let r = ir_shadow::compare(ast, built, notes);
    let mut lines: Vec<String> = r
        .findings
        .iter()
        .filter(|f| {
            !matches!(
                f.class,
                ir_shadow::Class::Agree | ir_shadow::Class::KnownArrayReg443
            )
        })
        .map(|f| format!("{:?}: {}", f.class, f.line()))
        .collect();
    lines.extend(
        r.unbuilt_in_emitter
            .iter()
            .map(|(at, why)| format!("IR kuramadı: {at} ({why:?})")),
    );
    for (what, list) in [
        ("kurucunun kaçırdığı", &r.missed),
        ("bilinmeyen üretici adı", &r.unknown_emitter),
        ("modül eşleşmeyen", &r.module_mismatch),
    ] {
        lines.extend(list.iter().map(|at| format!("{what}: {at}")));
    }
    lines
        .into_iter()
        .map(|l| finding(Oracle::IrShadow, l))
        .collect()
}

/// `const_shadow_tests`'in tek bir okumada düştüğü sınıflar
/// (`const_shadow::is_strict`); sayısı sınırlanan sınıflar bulgu değildir.
fn constants_agree(
    ast: &SourceFile,
    resolve: &volt_hir::ResolveResult,
    checked: &CheckedTypes,
    map: &SourceMap,
    notes: &volt_sv_emit::const_shadow::Notes,
) -> Vec<Finding> {
    let mut totals = const_shadow::Totals::default();
    let untaken = untaken_arms(ast, checked);
    let roots = ast.exprs.iter_idx().collect();
    let address = ast as *const SourceFile as usize;
    let kept = volt_sv_emit::const_shadow::Notes {
        consts: notes
            .consts
            .iter()
            .filter(|n| {
                // Tabloda değeri olan okuma hep karşılaştırılır. Değersizi
                // dışarıdadır: alınmayan kolda, bir de değeri generic Trit
                // literalinin kendisiyse.
                const_shadow::root_expr(&roots, address, n).is_none_or(|(e, _)| {
                    checked.const_value(e, ast.exprs[e].span).is_some()
                        || !(untaken.contains(&e)
                            || n.value.is_some() && n.value == trit_literal(ast, checked, e))
                })
            })
            .cloned()
            .collect(),
        enums: notes.enums.clone(),
    };
    const_shadow::compare_notes(
        &const_shadow::Unit {
            ast,
            checked,
            map,
            shapes: &const_shadow::shapes(ast, resolve),
            refused: &[],
        },
        &kept,
        // Kaynağı okumadan: okuma yerinin adı ya da çağıran satır.
        &mut |n| n.site.map_or_else(|| n.caller.to_string(), str::to_string),
        &|p| p.display().to_string(),
        &mut totals,
    );
    totals
        .findings
        .iter()
        .filter(|f| const_shadow::is_strict(f))
        .map(|f| Finding {
            unrecorded: table_gap::is_unrecorded(f),
            ..finding(
                Oracle::ConstShadow,
                format!(
                    "{:?} {} | {} | {} `{}`: üretici {}, tablo {}",
                    f.class, f.reason, f.site, f.location, f.snippet, f.emitted, f.checked
                ),
            )
        })
        .collect()
}

/// Generic `const S : Trit` parametresinin değeri: `S`, `-S`, `S * 1`. Örnek
/// başına yazılan literalin tipi Trit'tir (#468, #626) ve sabit tablosunda
/// değeri yoktur; üretici onu katlar. Değer burada literalden hesaplanır,
/// üreticiden okunmaz. Trit'in kapalı işlemleri `*` ve `-`'dir
/// (type-inference.md §3.3); toplam Trit değildir, dışarıda kalmaz.
fn trit_literal(ast: &SourceFile, checked: &CheckedTypes, e: Idx<Expr>) -> Option<i128> {
    fn value(ast: &SourceFile, e: Idx<Expr>) -> Option<i128> {
        match &ast.exprs[e].kind {
            ExprKind::IntLit { value, .. } => i128::try_from(*value).ok(),
            ExprKind::Unary {
                op: UnOp::Neg,
                operand,
            } => value(ast, *operand)?.checked_neg(),
            ExprKind::Binary {
                op: BinOp::Mul,
                lhs,
                rhs,
            } => value(ast, *lhs)?.checked_mul(value(ast, *rhs)?),
            _ => None,
        }
    }
    checked
        .is_trit(e, ast.exprs[e].span)
        .then(|| value(ast, e))?
}

/// Üst düzey bir `const`'ın değerinde, koşulu tabloda bilinen `if` ve
/// `match`'lerin alınmayan kollarının ifadeleri. Sabit değerlendirme yalnız
/// alınan kolu değerlendirir (const-eval.md: `if true { 1 } else { 2 }`),
/// ötekinin ifadeleri tabloda yoktur; üretici struct sabitinde onları da
/// katlayabilir, SV'ye alınan kolun değeri girer. Hangi kolun alındığı
/// tablodan ve kaynaktan okunur, üreticinin kaydından değil. Desen buradan
/// okunamıyorsa hiçbir kol dışarıda bırakılmaz.
fn untaken_arms(ast: &SourceFile, checked: &CheckedTypes) -> HashSet<Idx<Expr>> {
    let mut out = HashSet::new();
    let value = |e: Idx<Expr>| {
        checked
            .const_value(e, ast.exprs[e].span)
            .map(CheckedConst::as_int)
    };
    for &item in &ast.items {
        let ItemKind::Const(c) = &ast.items_arena[item].kind else {
            continue;
        };
        walk_expr(ast, c.value, |e| {
            let untaken: Vec<Idx<Expr>> = match &ast.exprs[e].kind {
                ExprKind::If {
                    cond,
                    then_expr,
                    else_expr,
                } => match value(*cond) {
                    Some(0) => vec![*then_expr],
                    Some(_) => vec![*else_expr],
                    None => return,
                },
                ExprKind::Match { scrutinee, arms } => {
                    let Some(v) = value(*scrutinee) else { return };
                    let taken = arms.iter().try_fold(None, |taken, arm| match taken {
                        Some(_) => Some(taken),
                        None if arm.guard.is_some() => None,
                        None => pattern_is(ast, checked, arm.pattern, v)
                            .map(|hit| hit.then_some(arm.pattern)),
                    });
                    let Some(Some(taken)) = taken else { return };
                    arms.iter()
                        .filter(|arm| arm.pattern != taken)
                        .filter_map(|arm| match arm.body {
                            MatchArmBody::Expr(b) => Some(b),
                            MatchArmBody::Block(_) => None,
                        })
                        .collect()
                }
                _ => return,
            };
            for arm in untaken {
                walk_expr(ast, arm, |e| {
                    out.insert(e);
                });
            }
        });
    }
    out
}

/// `v` desene uyar mı; `None`: desenin değeri buradan okunamıyor.
fn pattern_is(
    ast: &SourceFile,
    checked: &CheckedTypes,
    pattern: Idx<Pattern>,
    v: i128,
) -> Option<bool> {
    match &ast.patterns[pattern].kind {
        PatternKind::Wildcard => Some(true),
        PatternKind::Literal(e) => match ast.exprs[*e].kind {
            ExprKind::BoolLit(b) => Some(v == i128::from(b)),
            ExprKind::IntLit { value, .. } => Some(i128::try_from(value) == Ok(v)),
            _ => checked
                .const_value(*e, ast.exprs[*e].span)
                .map(|c| c.as_int() == v),
        },
        PatternKind::Path { path, args: None } => {
            let [name, variant] = path.segments.as_slice() else {
                return None;
            };
            let e = ast
                .items
                .iter()
                .find_map(|&i| match &ast.items_arena[i].kind {
                    ItemKind::Enum(e) if e.name.text == name.text => Some(e),
                    _ => None,
                })?;
            let at = e
                .variants
                .iter()
                .position(|x| x.name.text == variant.text)?;
            Some(*checked.enum_codes(e.name.span)?.get(at)? == v)
        }
        PatternKind::Or(any) => any.iter().try_fold(false, |hit, &p| {
            Some(hit || pattern_is(ast, checked, p, v)?)
        }),
        _ => None,
    }
}
