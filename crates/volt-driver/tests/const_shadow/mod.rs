//! Sabit gölgesinin karşılaştırması (RTL IR Aşama 1, ADR-0171): üreticinin
//! okuduğu her sabit, tip denetiminin tablosundaki değerle. Sınıflar
//! `const_shadow_tests`'in başlığındadır. `const_shadow_tests` derlemde,
//! `compile_oracles` (fuzz, ADR-0194 K2) tek bir birimde kullanır.

#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use volt_ast::checked::CheckedTypes;
use volt_ast::{Expr, Idx, SourceFile};
use volt_sv_emit::const_shadow::{ConstNote, Notes};

/// Bir karşılaştırmanın sınıfı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Class {
    /// İki taraf aynı değeri veriyor.
    Agree,
    /// İki taraf da değer vermiyor.
    BothNone,
    /// (a) iki taraf değer veriyor ve farklı.
    A,
    /// (b1) üretici değer veriyor, tablo vermiyor.
    B1,
    /// (b2) tablo değer veriyor, üretici vermiyor.
    B2,
    /// (c) dilin tanımladığı fark.
    C,
    /// Bilinen boşluk: tablonun, issue'su açık bir eksiği.
    KnownGap,
    /// Kopya AST'nin kökle eşleşmeyen, kökeni yazılmamış düğümü.
    Unmatched,
}

/// Bir ayrışma örneği (yazdırmak için).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub class: Class,
    pub reason: &'static str,
    pub site: String,
    pub location: String,
    pub snippet: String,
    pub emitted: String,
    pub checked: String,
}

#[derive(Default)]
pub struct Totals {
    pub units: usize,
    pub skipped: BTreeMap<&'static str, Vec<String>>,
    /// Okuma (kayıt) sayısı.
    pub reads: usize,
    /// Karşılaştırma: (kök ifade, okuma yeri, üreticinin değeri) üçlüsü.
    pub comparisons: usize,
    pub by_class: BTreeMap<(Class, &'static str), usize>,
    /// Okuma yeri başına sınıf sayıları.
    pub by_site: BTreeMap<String, BTreeMap<Class, usize>>,
    pub copy_matched: usize,
    pub copy_origin: usize,
    pub enums: usize,
    /// Üreticinin hata verdiği (yine karşılaştırılan) birimler.
    pub emitter_errors: Vec<String>,
    pub findings: BTreeSet<Finding>,
}

/// Bir okumanın karşılaştırma anahtarı: (kök ifade, aralığın dosyası,
/// başı ve sonu, okuma yeri, üreticinin değeri, tablonun değeri). Kopya
/// AST'nin adresi anahtarda yoktur: sayılar koşudan koşuya aynı kalır
/// (eşleşmeyen kopyalar aralıklarıyla sayılır). Yineleme zinciri anahtarda
/// yoktur, okuduğu değer vardır: blok içi `for`'un turları aynı iki değeri
/// veriyorsa bir kez sayılır, tablonun bir turdaki farklı değeri ayrı bir
/// karşılaştırmadır (#644).
type ReadKey = (
    Option<Idx<Expr>>,
    u32,
    u32,
    u32,
    String,
    Option<i128>,
    Option<i128>,
);

fn value_text(v: Option<i128>) -> String {
    v.map_or("-".to_string(), |v| v.to_string())
}

/// Kayıttaki ifadenin kök AST'deki karşılığı: kökte; kopyada kökle aynı
/// indeksli, konumlu ve türden ifade; ya da fn açılımının kökeni.
pub fn root_expr(
    root: &HashMap<Idx<Expr>, &Expr>,
    root_addr: usize,
    n: &ConstNote,
) -> Option<(Idx<Expr>, bool)> {
    if n.ast == root_addr {
        return Some((n.expr, false));
    }
    let same = root
        .get(&n.expr)
        .is_some_and(|e| e.span == n.span && std::mem::discriminant(&e.kind) == n.kind);
    if same {
        return Some((n.expr, true));
    }
    let (o, span) = n.origin?;
    root.get(&o).filter(|e| e.span == span).map(|_| (o, true))
}

/// Bilinen boşluk, dilin kuralı değil: blok içi `for` değişkeni.
/// `on`/`comb` içindeki `for`'u üretici açar ve döngü değişkenini her
/// yinelemede değeriyle yazar (ADR-0041); tip denetimi gövdeyi her
/// yineleme değeriyle denetler (ADR-0172) ve değişkeni okuyan ifadenin
/// değerini o yinelemenin zinciriyle tabloya yazar (#644, ADR-0182).
/// Sınırı yoktur, sayısı 0 olmalıdır: üreticinin değer verdiği bir
/// yinelemede tablonun değeri yoksa tip denetimi o değeri zinciriyle
/// yazmıyor demektir (#644 öncesi 297 okuma).
pub const GAP_LOOP: &str =
    "blok içi for değişkeni: tablo bu yinelemenin değerini taşımıyor (ADR-0182, #644)";

/// (c) kuralı: fn parametresi (ADR-0081). Üretici fn çağrısını açar,
/// parametreyi çağrının argümanıyla ikame eder: argüman sabitse gövdedeki
/// ifadenin değeri çağrıya bağlıdır. Tip denetimi gövdeyi bir kez, parametre
/// tipiyle denetler; ifadeye tek değer veremez.
pub const RULE_FN_PARAM: &str = "fn parametresi (ADR-0081): değer çağrının argümanına bağlı";

/// (c) sınıfının izinli gerekçeleri. Yeni bir (c) kuralı dilin bir
/// kuralına dayanır ve bir ADR ile buraya girer (ADR-0171).
pub const C_RULES: [&str; 1] = [RULE_FN_PARAM];

/// Tek bir örneği bile hata olan bulgu: (a), (b1), bilinen boşluk ve
/// gerekçesi [`C_RULES`]'ta olmayan (c). Öteki sınıfların derlemdeki sayısı
/// sınırlanır, tek bir örneği bir şey söylemez. Bilinen (a) listesi
/// derlemin konumlarıyladır, burada sayılmaz.
pub fn is_strict(f: &Finding) -> bool {
    match f.class {
        Class::A | Class::B1 | Class::KnownGap => true,
        Class::C => !C_RULES.contains(&f.reason),
        Class::Agree | Class::BothNone | Class::B2 | Class::Unmatched => false,
    }
}

/// (b1)'in gerekçesi. Sınırı yoktur, sayısı 0 olmalıdır: #632 tablonun
/// eksiklerini kapattı (`~` işleneninin sınırları, alınmayan kolun
/// literali, `as`'ın işlenenindeki literal aritmetiği; 19 okuma).
pub const B1_REASON: &str = "tablo değer vermiyor";

/// İfadenin özellikleri, sınıflamayı dilin kuralıyla ya da bilinen boşlukla
/// açıklayanlar.
#[derive(Debug, Clone, Copy, Default)]
pub struct Shape {
    /// Alt ağaçta blok içi `for` değişkeni var.
    loop_var: bool,
    /// Alt ağaçta fn parametresi var.
    fn_param: bool,
}

fn classify(emitted: Option<i128>, checked: Option<i128>, shape: Shape) -> (Class, &'static str) {
    match (emitted, checked) {
        (Some(e), Some(c)) if e == c => (Class::Agree, "aynı değer"),
        (Some(_), Some(_)) => (Class::A, "farklı değer"),
        (None, None) => (Class::BothNone, "iki taraf da değersiz"),
        (Some(_), None) if shape.loop_var => (Class::KnownGap, GAP_LOOP),
        (Some(_), None) if shape.fn_param => (Class::C, RULE_FN_PARAM),
        (Some(_), None) => (Class::B1, B1_REASON),
        (None, Some(_)) => (Class::B2, "üretici katlamıyor"),
    }
}

/// Kök AST'nin her ifadesinin [`Shape`]'i: alt ağacında blok içi `for`
/// değişkeni ya da fn parametresi var mı.
pub fn shapes(
    ast: &SourceFile,
    resolve: &volt_hir::resolve::ResolveResult,
) -> HashMap<Idx<Expr>, Shape> {
    let params: std::collections::HashSet<volt_hir::resolve::DefId> = ast
        .items
        .iter()
        .filter_map(|&i| match &ast.items_arena[i].kind {
            volt_ast::ItemKind::Fn(f) => Some(f),
            _ => None,
        })
        .flat_map(|f| f.params.iter())
        .filter_map(|p| resolve.decl_spans.get(&p.name.span).copied())
        .collect();
    let mut out = HashMap::new();
    for (idx, _) in ast.exprs.iter_idx() {
        let mut shape = Shape::default();
        volt_ast::visit::walk_expr(ast, idx, |e| {
            let Some(&d) = resolve.resolutions.get(&e) else {
                return;
            };
            if matches!(resolve.def_kind(d), volt_hir::resolve::DefKind::LoopVar) {
                shape.loop_var = true;
            }
            if params.contains(&d) {
                shape.fn_param = true;
            }
        });
        out.insert(idx, shape);
    }
    out
}

fn snippet_of(
    map: &volt_span::SourceMap,
    file_name: &dyn Fn(&Path) -> String,
    span: volt_span::Span,
) -> (String, String) {
    let (line, col) = map.line_col(span);
    let file = file_name(map.path(span.file));
    // Kitap blokları geçici dizinde: konum işlem kimliğinden bağımsız olsun.
    let file = match file.split_once("volt-const-shadow-") {
        Some((_, rest)) => format!("book:{}", rest.split_once('/').map_or(rest, |(_, r)| r)),
        None => file,
    };
    let text = map
        .source(span.file)
        .get(span.start as usize..span.end as usize)
        .unwrap_or("<üretilen kaynak>");
    let snippet: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let snippet = if snippet.chars().count() > 60 {
        format!("{}…", snippet.chars().take(60).collect::<String>())
    } else {
        snippet
    };
    (format!("{file}:{line}:{col}"), snippet)
}

/// Karşılaştırılan birim: kök AST'si, tip denetiminin tablosu, kaynakları.
pub struct Unit<'a> {
    pub ast: &'a SourceFile,
    pub checked: &'a CheckedTypes,
    pub map: &'a volt_span::SourceMap,
    /// [`shapes`]'in sonucu.
    pub shapes: &'a HashMap<Idx<Expr>, Shape>,
    /// Üreticinin E0003/E2005 ile reddettiği yerler; (b2)'nin gerekçesi.
    pub refused: &'a [volt_span::Span],
}

/// Üreticinin okumalarını (`notes`) tablonun değerleriyle karşılaştırır,
/// sonucu `totals`'a ekler. `site_name` okuma yerini, `file_name` kaynak
/// dosyayı adlandırır: karşılaştırma dosya sistemini okumaz.
pub fn compare_notes(
    unit: &Unit<'_>,
    notes: &Notes,
    site_name: &mut dyn FnMut(&ConstNote) -> String,
    file_name: &dyn Fn(&Path) -> String,
    totals: &mut Totals,
) {
    let &Unit {
        ast,
        checked,
        map,
        shapes,
        refused,
    } = unit;
    let root_addr = ast as *const SourceFile as usize;
    let root_exprs: HashMap<Idx<Expr>, &Expr> = ast.exprs.iter_idx().collect();
    // (kök ifade ya da eşleşmeyen kopya, yer) → üreticinin farklı değerleri.
    let mut seen: std::collections::HashSet<ReadKey> = std::collections::HashSet::new();
    for n in &notes.consts {
        totals.reads += 1;
        let site = site_name(n);
        let root = root_expr(&root_exprs, root_addr, n);
        // Tablonun bu yinelemedeki değeri (#644: zincir `LoopChain::of`'tan).
        let table = root.and_then(|(e, _)| {
            checked
                .const_value_in(e, ast.exprs[e].span, &n.chain)
                .map(|v| v.as_int())
        });
        let key = (
            root.map(|(e, _)| e),
            n.span.file.0,
            n.span.start,
            n.span.end,
            site.clone(),
            n.value,
            table,
        );
        if !seen.insert(key) {
            continue;
        }
        totals.comparisons += 1;
        let (class, reason, checked_value, span) = match root {
            None => (Class::Unmatched, "kopya düğüm, kökü yok", None, n.span),
            Some((e, copy)) => {
                if copy {
                    if n.origin.is_some_and(|(o, _)| o == e) {
                        totals.copy_origin += 1;
                    } else {
                        totals.copy_matched += 1;
                    }
                }
                let span = ast.exprs[e].span;
                let c = table;
                let shape = shapes.get(&e).copied().unwrap_or_default();
                let (class, mut reason) = classify(n.value, c, shape);
                if class == Class::B2 {
                    let hit = |r: &volt_span::Span| {
                        r.file == span.file
                            && r.start < span.end.max(span.start + 1)
                            && span.start < r.end.max(r.start + 1)
                    };
                    reason = if refused.iter().any(hit) {
                        "üretici reddediyor (E0003/E2005)"
                    } else {
                        "üretici değeri SV ifadesi olarak yazıyor"
                    };
                }
                (class, reason, c, span)
            }
        };
        *totals.by_class.entry((class, reason)).or_default() += 1;
        *totals
            .by_site
            .entry(site.clone())
            .or_default()
            .entry(class)
            .or_default() += 1;
        if !matches!(class, Class::Agree | Class::BothNone) {
            let (location, snippet) = snippet_of(map, file_name, span);
            totals.findings.insert(Finding {
                class,
                reason,
                site,
                location,
                snippet,
                emitted: value_text(n.value),
                checked: value_text(checked_value),
            });
        }
    }
    let mut enums_seen = BTreeSet::new();
    for n in &notes.enums {
        if !enums_seen.insert((n.name.file.0, n.name.start, n.codes.clone())) {
            continue;
        }
        totals.enums += 1;
        let c = checked.enum_codes(n.name);
        let (class, reason) = match (&n.codes, c) {
            (Some(e), Some(c)) if e.as_slice() == c => (Class::Agree, "aynı kodlar"),
            (Some(_), Some(_)) => (Class::A, "farklı kodlar"),
            (None, None) => (Class::BothNone, "iki taraf da kodsuz"),
            (Some(_), None) => (Class::B1, "tablo kod vermiyor"),
            (None, Some(_)) => (Class::B2, "üretici kodlamıyor"),
        };
        *totals.by_class.entry((class, reason)).or_default() += 1;
        *totals
            .by_site
            .entry("enum_layout (kodlar)".to_string())
            .or_default()
            .entry(class)
            .or_default() += 1;
        if !matches!(class, Class::Agree | Class::BothNone) {
            let (location, snippet) = snippet_of(map, file_name, n.name);
            totals.findings.insert(Finding {
                class,
                reason,
                site: "enum_layout (kodlar)".to_string(),
                location,
                snippet,
                emitted: format!("{:?}", n.codes),
                checked: format!("{c:?}"),
            });
        }
    }
}
