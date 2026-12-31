//! Çift yönlü tip kontrolü (docs/spec/type-inference.md §2-§6) — F2a+F2b.
//!
//! `synth` (↑ "bu ifadenin tipi ne?") ve `check` (↓ "bu ifade T tipinde
//! mi?") bağlama göre seçilir: beklenen tip biliniyorsa check, değilse
//! synth. `Ty::Error` sessizce yayılır — kaskad hata üretilmez.
//!
//! Modüller spec bölümlerini izler:
//!
//! | modül      | sorumluluk                                     | spec         |
//! |------------|------------------------------------------------|--------------|
//! | `mod`      | public API, ana akış, tanım tipleri            | §2, §3.2     |
//! | `type_ref` | AST tip referansı → arena tipi                 | §1           |
//! | `synth`    | literal, yol, tekli, if, dizi/struct literali  | §3.1-2,4,7   |
//! | `binop`    | aritmetik, bit, kaydırma, karşılaştırma        | §3.3         |
//! | `cast`     | `as` dönüşümü                                  | §3.6         |
//! | `structs`  | struct bildirimi, literal, `as` (ADR-0077)     | §3.2, §3.6   |
//! | `select`   | indeks, aralık, parça ve alan seçimi           | §3.5         |
//! | `check`    | kontrol modu, literal çözümleme, atanabilirlik | §4, §5       |
//! | `const_fit` | const öğesinin değeri tipine sığar (E2010)    | const-eval §4 |
//! | `stmt`     | modül gövdesi, reg/let, bloklar, atama         | §6           |
//! | `assign_target` | sinyal olmayan atama hedefi (E2003)  | §11          |
//! | `instance` | modül ve yerleşik primitif örneklemesi         | §6           |
//! | `output_register` | çıkış portuna `on` içinde `<=`, E0020   | ADR-0098 eki 2 |
//! | `contract` | kontrat ifadesi ve kapsamı                     | F4a          |
//! | `func`     | fn imzası, gövdesi ve çağrısı (ADR-0081)       | §3.8         |
//! | `width`    | tam sayı aralığı buluşması, genişlik sınırları | §1, §3.3     |
//! | `diag`     | ortak tanı yardımcıları                        | §7, §8       |
//!
//! Sürücü analizi (§11) `crate::drivers`'tadır; `stmt` atamaları oraya
//! kaydeder, `run`/`check_module` denetimleri tetikler.

mod arith_cut;
mod arm_cut;
mod assign_target;
mod binop;
mod bitwise_cut;
mod block_for;
mod cast;
mod check;
mod checked;
pub(crate) use checked::checked_const;
mod compare_width;
mod const_fit;
mod contract;
mod diag;
mod division_cut;
mod division_literal;
mod enums;
mod func;
mod gated;
mod generic_arg;
mod growing_sum;
mod instance;
mod literal_fold;
mod literal_tree;
mod matching;
mod not_a_value;
mod output_register;
mod region;
mod reset_binding;
mod reset_value;
mod select;
mod stmt;
mod structs;
mod synth;
mod trit_arm;
mod type_ref;
mod width;

pub use gated::gated_enum_exhaustiveness;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use volt_ast::checked::LoopConsts;
use volt_ast::{Expr, ExprKind, Idx, ItemKind, Name, SourceFile, TypeRef, UnOp};
use volt_diagnostics::{Diagnostic, ErrorCode};

use crate::consteval::{ConstEvaluator, ConstValue};
use crate::drivers::{Coverage, DriverTable};
use crate::resolve::{DefId, DefKind, ResolveResult};
use crate::ty::{EnumId, ModuleId, Ty, TypeArena, TypeId};

/// Tip kontrolü çıktısı.
#[derive(Debug)]
pub struct TypeckResult {
    pub types: TypeArena,
    /// Tanım → çıkarılan/bildirilen tip.
    pub def_types: HashMap<DefId, TypeId>,
    /// İfade → tip (sonraki aşamalar ve araçlar için).
    pub expr_types: HashMap<Idx<Expr>, TypeId>,
    /// Tasarıma yazılmayan `match` kolları (deyim ve ifade), kol deseniyle
    /// (`MatchArm::pattern`): ilk muhafızsız joker koldan sonrakiler ve
    /// önceki kolların kapsadıkları (sv-mapping.md §19.1, W2014; kural
    /// `volt_ast::match_cover::dead_arms`). Donanımı inceleyen analizler
    /// (saat alanı, güven, sıfırlama alanı, el sıkışma, zamanlama) bu
    /// kolların içine girmez (#328, #331, #332).
    pub dead_arms: DeadArms,
    /// Sabit değerlendiricinin değer verdiği her ifadenin değeri (RTL IR
    /// Aşama 1, ADR-0171): arka uçlar `checked_types` tablosundan okur.
    pub consts: HashMap<Idx<Expr>, ConstValue>,
    /// `comb` ya da `on` içindeki `for`'un gövdesinde döngü değişkeni okuyan
    /// ifadelerin yineleme başına değerleri (#644, ADR-0182): ifade ve
    /// yineleme zinciri (`LoopChain::of`). `checked_types` paylaşır,
    /// kopyalamaz (#736).
    pub loop_consts: Arc<LoopConsts>,
    /// Kodlaması geçerli enum'ların varyant kodları (enum adının konumu;
    /// ADR-0074 Karar 2, ADR-0171).
    pub enum_codes: HashMap<volt_span::Span, Vec<i128>>,
    /// Aynı enum'ların kodlama genişliği: arka uç yazacağı genişliği
    /// bununla karşılaştırır (#772).
    pub enum_decl_widths: HashMap<volt_span::Span, u32>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Tasarıma yazılmayan `match` kollarının desenleri ([`TypeckResult::dead_arms`]).
#[derive(Debug, Default, Clone)]
pub struct DeadArms(std::collections::HashSet<Idx<volt_ast::Pattern>>);

impl DeadArms {
    pub(crate) fn insert(&mut self, pattern: Idx<volt_ast::Pattern>) {
        self.0.insert(pattern);
    }

    /// Kol tasarıma yazılmıyor mu.
    pub fn contains(&self, arm: &volt_ast::MatchArm) -> bool {
        self.0.contains(&arm.pattern)
    }

    /// Tasarıma yazılan kollar, sırasıyla.
    pub fn live<'m>(
        &'m self,
        arms: &'m [volt_ast::MatchArm],
    ) -> impl Iterator<Item = &'m volt_ast::MatchArm> + 'm {
        arms.iter().filter(move |a| !self.contains(a))
    }
}

/// Dosyadaki modülleri ve const öğelerini tip denetiminden geçirir.
pub fn typecheck<'a>(
    ast: &'a SourceFile,
    res: &'a ResolveResult,
    ev: &mut ConstEvaluator<'a>,
) -> TypeckResult {
    let mut checker = TypeChecker {
        ast,
        res,
        ev,
        types: TypeArena::new(),
        def_types: HashMap::new(),
        expr_types: HashMap::new(),
        type_ref_cache: HashMap::new(),
        alias_stack: Vec::new(),
        diagnostics: Vec::new(),
        drivers: DriverTable::default(),
        current_group: None,
        in_dead_arm: false,
        dead_arms: DeadArms::default(),
        next_group: 0,
        loop_bounds: HashMap::new(),
        loop_values: HashMap::new(),
        iteration_diags: Vec::new(),
        block_for_depth: 0,
        in_nest: false,
        rejected_nest: false,
        repeat_iteration: false,
        select_widths: HashMap::new(),
        coverage: HashMap::new(),
        fn_sigs: HashMap::new(),
        in_fn: false,
        out_ports: Default::default(),
        in_const_item: false,
        arith_demand: None,
        arith_chain: None,
        arith_cuts: Vec::new(),
        literal_divisions: Vec::new(),
        width_target: None,
        adapting_operand: false,
        checking_arm: false,
        natural_types: HashMap::new(),
        literal_contexts: HashMap::new(),
        waiting_trees: HashMap::new(),
        cut_selects: HashMap::new(),
        cut_operands: HashMap::new(),
        uncut_widths: HashMap::new(),
        growing_sums: HashMap::new(),
        cut_places: HashSet::new(),
        walk: literal_tree::Walk::Trees,
        constant_operations: HashSet::new(),
        enum_codes: HashMap::new(),
        enum_decl_widths: HashMap::new(),
        unknown_enum_widths: HashMap::new(),
        unknown_width_diagnostics: HashMap::new(),
        literal_values: HashMap::new(),
        trit_params_used: HashSet::new(),
    };
    checker.run();
    let mut consts = checker.ev.values();
    consts.retain(|_, v| !matches!(v, ConstValue::Error));
    checker.note_arm_literal_values(&consts);
    for (&e, &v) in &checker.literal_values {
        consts.entry(e).or_insert(ConstValue::Int(v));
    }
    // Sabit adının değeri tanımının değeridir (const-eval.md §3, `Path`
    // kolu): her kullanım, tanımın önbellekteki değeriyle yazılır (önbellekte
    // yalnız `const` tanımları vardır).
    for (&e, &def) in &res.resolutions {
        match checker.ev.def_value(def) {
            Some(ConstValue::Error) | None => {}
            Some(v) => {
                consts.entry(e).or_insert_with(|| v.clone());
            }
        }
    }
    // Yineleme başına değerler (#644): değerlendiricinin değeri literal
    // aritmetiğininkinin yerine geçer (düz tablodaki sıra; `literal_fold`
    // var olan kaydı değiştirmez).
    let loop_consts = Arc::new(checker.ev.take_loop_values());
    TypeckResult {
        types: checker.types,
        def_types: checker.def_types,
        expr_types: checker.expr_types,
        dead_arms: checker.dead_arms,
        consts,
        loop_consts,
        enum_codes: checker.enum_codes,
        enum_decl_widths: checker.enum_decl_widths,
        diagnostics: checker.diagnostics,
    }
}

struct TypeChecker<'a, 'ev> {
    ast: &'a SourceFile,
    res: &'a ResolveResult,
    /// Sınır/genişlik sabitleri için sessiz değerlendirme (bkz.
    /// `try_const_eval` — tanılar geri alınır).
    ev: &'ev mut ConstEvaluator<'a>,
    types: TypeArena,
    def_types: HashMap<DefId, TypeId>,
    expr_types: HashMap<Idx<Expr>, TypeId>,
    type_ref_cache: HashMap<Idx<TypeRef>, TypeId>,
    /// Tip takma adı döngüsü koruması.
    alias_stack: Vec<DefId>,
    diagnostics: Vec<Diagnostic>,
    drivers: DriverTable,
    /// İçinde bulunulan on/comb bloğunun sürücü grubu.
    current_group: Option<u32>,
    /// Tasarıma yazılmayan bir `match` kolunun içinde mi (sv-mapping.md
    /// §19.1): atama sürücü kaydı bırakmaz (#328, #331).
    in_dead_arm: bool,
    /// Bulunan tasarıma yazılmayan kollar ([`TypeckResult::dead_arms`]).
    dead_arms: DeadArms,
    next_group: u32,
    /// Sınırları sabit blok içi döngü değişkenleri → `[start, end)`
    /// (sürücü analizinin eleman aralığı, ADR-0073).
    loop_bounds: HashMap<DefId, (u32, u32)>,
    /// Gövdesi yineleme başına denetlenen blok içi döngülerin değişkenleri
    /// → bu yinelemedeki değer (ADR-0172).
    loop_values: HashMap<DefId, i128>,
    /// İç içe blok içi döngünün katlanmış tanıları, dış döngüye: her tanı
    /// ve geçtiği yinelemelerin (değişken, değer) zincirleri (iç döngüden
    /// dışa doğru eklenir).
    iteration_diags: Vec<(Diagnostic, Vec<block_for::IterationChain>)>,
    /// Yineleme başına denetlenen kaç blok içi döngünün içindeyiz.
    block_for_depth: u32,
    /// Bileşim sayısı bütçenin içinde kalan bir kümenin gövdesi
    /// denetleniyor (ADR-0174): iç döngüler kümeyi yeniden saymaz.
    in_nest: bool,
    /// Bileşim sayısı bütçeyi aşan bir kümenin (E2027, ADR-0174) gövdesi
    /// denetleniyor: bir kez, değişkenler değersiz, yalnız sürücü kayıtları
    /// için; tanıları atılır, içindeki döngüler yineleme başına
    /// denetlenmez, literal aritmetiği bileşim gezmez.
    rejected_nest: bool,
    /// Gövde bir döngünün ilk yinelemesinden sonraki bir yinelemede
    /// denetleniyor: `let`'in başlangıç sürücüsü ilk yinelemede kaydedildi
    /// (aynı tanımın ikinci kaydı E4001 olurdu).
    repeat_iteration: bool,
    /// Yineleme başına denetlenen döngüde aralık ve parça seçimlerinin ilk
    /// görülen genişliği (anahtar: ilk sınır ya da genişlik ifadesi):
    /// genişliği yinelemeden yinelemeye değişen seçim E2008 alır.
    select_widths: HashMap<Idx<Expr>, i128>,
    /// Parça parça sürülen sinyallerin kapsam bilgisi (E4012, ADR-0077).
    coverage: HashMap<DefId, Coverage>,
    /// fn imzaları (ADR-0081) — çağrı tanımdan önce gelebilir.
    fn_sigs: HashMap<DefId, func::FnSig>,
    /// fn gövdesi denetleniyor: `let` sürücü kaydı yapılmaz.
    in_fn: bool,
    /// Denetlenen modülün çıkış portları (E0020, ADR-0098 eki 2).
    out_ports: output_register::OutPorts,
    /// Üst düzey `const` değeri denetleniyor: değerlendirme hatalarını
    /// (E2022, E2023, negatif kaydırma miktarının E2024'ü, #488) const-eval
    /// bildirir; literal aritmetiği yalnız
    /// sığmayı (E2010) denetler (#144, `literal_fold`).
    in_const_item: bool,
    /// W2016 (ADR-0116, #266): sentezlenen ifadenin değeri yalnız alt `k`
    /// bitiyle okunuyor (`Some(k)`: modüler bağlam, ör. `k` bitlik hedefe
    /// atanan aritmetik zincir) ya da tam değeriyle (`None`). Kesilen
    /// işlenen ancak işlem genişliği `k`'dan darsa değeri değiştirir.
    arith_demand: Option<u16>,
    /// W2016: sentezlenen ifadenin içinde bulunduğu `arith_demand`
    /// zincirinin kökü (değeri bit bit işlenenlerine bağlı düğümlerin en
    /// dıştakisi).
    arith_chain: Option<Idx<Expr>>,
    /// Verilen W2016'lar: zincirin kökünün yalnız alt bitlerini okuyan bir
    /// ebeveyn (W2015'li bölme, daraltan `as`) onları geri alabilir.
    arith_cuts: Vec<arith_cut::ArithCut>,
    /// W2015: literal işlenenli bölmeler; genişliklerini saran ifade
    /// belirler (#787).
    literal_divisions: Vec<division_cut::DivisionOperand>,
    /// E2001 operand uyumsuzluğunun önerisi (#170): sentezlenen ifadenin
    /// değerinin, aradaki her işlem işlenenin genişliğini sonuca taşıyarak
    /// girdiği bağlam (`WidthTarget`); `None`: değer bağlamdan bağımsız
    /// tiplenir. Önerinin verilip verilmeyeceğine `operand_width_mismatch`
    /// bu bağlamla karar verir.
    width_target: Option<WidthTarget>,
    /// Bir işlemin literal işleneni uyarlanıyor (`check_operand`, #786).
    adapting_operand: bool,
    /// Sıradaki `check` bir `if`/`match` kolunu denetliyor (`check_value_arm`).
    checking_arm: bool,
    /// İtilen (ADR-0041) işlenenlerin itmeden önceki tipi: işlenenin içindeki
    /// işlemin genişliği doğal aralığından gelir (#786, `division_literal`).
    natural_types: HashMap<Idx<Expr>, TypeId>,
    /// Bir işlemin literal işleneni → uyarlandığı bağlam (ADR-0197 Karar 2).
    literal_contexts: HashMap<Idx<Expr>, volt_ast::op_width::WidthRange>,
    /// Bölgesinin gezisini bekleyen literal ağaçları (`literal_tree`).
    waiting_trees: HashMap<Idx<Expr>, literal_tree::WaitingTree>,
    /// W2018: kolları kesilen, bölgesinin gezisini bekleyen seçimler
    /// (`arm_cut`).
    cut_selects: HashMap<Idx<Expr>, arm_cut::CutSelect>,
    /// W2019: bit işlemi → kesilen, bölgesinin gezisini bekleyen işleneni
    /// (`bitwise_cut`).
    cut_operands: HashMap<Idx<Expr>, bitwise_cut::CutOperand>,
    /// `+ - *` ve `& | ^` işlemlerinin v0.2.0'daki genişliği: zincir bir kez
    /// gezilir.
    uncut_widths: HashMap<Idx<Expr>, u32>,
    /// W2016: sonucu v0.2.0'da büyüyecek, bölgesinin gezisini bekleyen
    /// `+ - *` işlemleri (`growing_sum`).
    growing_sums: HashMap<Idx<Expr>, growing_sum::GrowingSum>,
    /// Geçiş uyarısı alan işlenenler, kollar ve toplamlar.
    cut_places: HashSet<Idx<Expr>>,
    /// Yapılan gezi (`literal_tree::walk_region`).
    walk: literal_tree::Walk,
    /// Bütün yaprakları sabit olan işlemler ([`Self::note_constant_operation`]).
    constant_operations: HashSet<Idx<Expr>>,
    /// Geçerli enum kodlamaları ([`TypeckResult::enum_codes`]).
    enum_codes: HashMap<volt_span::Span, Vec<i128>>,
    /// Geçerli enum'ların genişliği ([`TypeckResult::enum_decl_widths`]).
    enum_decl_widths: HashMap<volt_span::Span, u32>,
    /// Taban genişliği hesaplanamayan, henüz kullanılmamış enum'lar ve
    /// genişlik ifadeleri; tanı kullanımda verilir (`enum_used`, #772).
    unknown_enum_widths: HashMap<EnumId, Idx<Expr>>,
    /// O genişlik ifadelerinin saklanan tanıları. Anahtar ifadedir: takma ad
    /// üzerinden iki enum aynı ifadeyi paylaşabilir ve tanı bir kez çıkar.
    unknown_width_diagnostics: HashMap<Idx<Expr>, Vec<Diagnostic>>,
    /// Sabit değerlendiricinin dışında hesaplanan değerler: döngü
    /// değişkensiz literal aritmetiği (`literal_fold`) ve yerleşik
    /// primitifin sabit argümanı ([`TypeckResult::consts`]).
    literal_values: HashMap<Idx<Expr>, i128>,
    /// Denetlenen monomorfta gövdenin tiplediği generic Trit parametreleri
    /// (bildirilen tipin referansıyla): değerleri kullanıldıkları yerde
    /// denetlendi, argümanın kendisi ikinci bir E2011 almaz
    /// (`generic_arg::check_trit_args`, #485).
    trit_params_used: HashSet<Idx<TypeRef>>,
}

/// E2001 operand uyumsuzluğunun bağlamı (#170, `TypeChecker::width_target`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WidthTarget {
    /// Değer yazılı bir `uN`/`iN` hedefe giriyor (bir `check`'in beklenen
    /// tipi: atama, `let`, register, port bağlama): hedefin genişliği. Hedef
    /// geniş işlenenden darsa dar işleneni genişletmek hedefte ikinci bir
    /// E2001 verir; o zaman makine önerisi verilmez, help iki yolu yazar
    /// (bakımcı kararı C, 2026-12-02).
    Written(u16),
    /// Değer bir `as`'ın işleneni: dönüşümün hedef tipi. Dönüşüm işlenenin
    /// doğal genişliğini okur (§3.6), genişletilen ifade hedeften genişse
    /// W2010 alır; doğal genişlik burada bilinmez, makine önerisi verilmez
    /// (bakımcı kararı A1, 2026-12-02).
    Cast(Idx<TypeRef>),
    /// Değer bir karşılaştırmanın işleneni: genişletilen ifadenin doğal
    /// genişliği karşı yanınkinden farklıysa E2003 ya da E2031 alır; makine
    /// önerisi verilmez (bakımcı kararı B1, 2026-12-02).
    Comparison,
}

impl TypeChecker<'_, '_> {
    fn run(&mut self) {
        let ast = self.ast;
        self.check_enum_decls();
        self.check_struct_decls();
        // #214 (ADR-0167 Karar 1): değer bildirilen tipe sığmalı; andığı
        // sabitler önce denetlenir (`check_const_item`).
        let mut checked = HashSet::new();
        for &item_idx in &ast.items {
            self.check_const_item(item_idx, &mut checked);
        }
        // Port tipleri gövdelerden ÖNCE: reset bağlama kuralı (E2003)
        // dosyada sonra bildirilen çocuğun portunu da sınıflar (#234).
        for &item_idx in &ast.items {
            let kind = &ast.items_arena[item_idx].kind;
            if let ItemKind::Module(m) = kind {
                self.type_ports(&m.ports);
            } else if let ItemKind::Extern(x) = kind {
                self.type_ports(&x.ports);
            }
        }
        for &item_idx in &ast.items {
            match &ast.items_arena[item_idx].kind {
                ItemKind::Module(m) => self.check_module(m),
                ItemKind::Fn(f) => self.check_fn(f),
                // Bildirimler yukarıda (enum/struct/const/port tipleri) ya
                // da başka geçitte denetlenir.
                ItemKind::Extern(_)
                | ItemKind::Domain(_)
                | ItemKind::Struct(_)
                | ItemKind::Enum(_)
                | ItemKind::Const(_)
                | ItemKind::TypeAlias(_)
                | ItemKind::Test(_)
                | ItemKind::Error => {}
            }
        }
        self.report_unread_trees();
        self.report_unread_arms();
        let mut diags = Vec::new();
        self.drivers
            .check_multiple_drivers(self.res, &self.ast.generate, &mut diags);
        self.drivers.check_partial_coverage(
            self.res,
            &self.ast.generate,
            &self.coverage,
            &mut diags,
        );
        self.diagnostics.extend(diags);
        self.drop_harmless_arith_cuts();
    }

    // ═══ Tanım tipleri (§3.2) ═════════════════════════════════════

    fn record_def_type(&mut self, name: &Name, ty: TypeId) {
        if let Some(&def) = self.res.decl_spans.get(&name.span) {
            self.def_types.insert(def, ty);
        }
    }

    fn def_type(&mut self, def: DefId) -> TypeId {
        if let Some(&ty) = self.def_types.get(&def) {
            return ty;
        }
        let ty = self.compute_def_type(def);
        self.def_types.insert(def, ty);
        ty
    }

    fn compute_def_type(&mut self, def: DefId) -> TypeId {
        let ast = self.ast;
        match self.res.def_kind(def) {
            DefKind::Const => match self.res.item_of_def.get(&def) {
                Some(&item_idx) => {
                    if let ItemKind::Const(c) = &ast.items_arena[item_idx].kind {
                        self.resolve_type_ref(c.ty)
                    } else {
                        self.types.error()
                    }
                }
                None => self.types.error(),
            },
            DefKind::EnumVariant { parent } => self.enum_used(EnumId(parent.0)),
            DefKind::Instance => match self.res.instance_module.get(&def) {
                Some(target) => self.types.intern(Ty::Instance(ModuleId(target.0))),
                None => self.types.error(),
            },
            DefKind::LoopVar => self.types.int_lit(),
            // Portlar/register'lar modül gezilirken kaydedilir; buraya
            // düşen her şey F2a'da tiplenmez (fn, builtin, generic...).
            // Değeri olmayan ad bir ifadede E2003 alır (`not_a_value`).
            DefKind::Module
            | DefKind::Domain
            | DefKind::Function
            | DefKind::Struct
            | DefKind::Enum
            | DefKind::TypeAlias
            | DefKind::ExternModule
            | DefKind::Port { .. }
            | DefKind::Register
            | DefKind::Wire
            | DefKind::LocalBinding
            | DefKind::PatternBinding
            | DefKind::GenericParam
            | DefKind::DomainParam
            | DefKind::Builtin(_)
            | DefKind::Import
            | DefKind::Error => self.types.error(),
        }
    }

    /// Sınır/genişlik denetimi için SESSİZ sabit değerlendirme:
    /// çalışma zamanı değeri sabit değilse tanı üretmeden vazgeçilir
    /// (örn. `x[i]` döngü değişkeniyle — E2021 kaskadı istenmez). Enum
    /// değerleri burada ilk kez hesaplanır: döngülerinin E2020'si kalır
    /// (#766).
    fn try_const_eval(&mut self, expr: Idx<Expr>) -> Option<i128> {
        self.const_eval_keeping(expr, &[ErrorCode::E2020])
    }

    /// `expr`'in tamsayı değeri; değerlendirmenin tanılarından yalnız
    /// kodu `kept`'te olanlar kalır.
    fn const_eval_keeping(&mut self, expr: Idx<Expr>, kept: &[ErrorCode]) -> Option<i128> {
        self.publish_bit_not_operand_types(expr);
        let before = self.ev.diagnostics.len();
        let value = self.ev.const_eval(expr);
        let produced: Vec<Diagnostic> = self.ev.diagnostics.drain(before..).collect();
        self.ev
            .diagnostics
            .extend(produced.into_iter().filter(|d| kept.contains(&d.code)));
        if let ConstValue::Int(n) = value {
            Some(n)
        } else {
            None
        }
    }

    /// `try_const_eval` gibi, ama değerlendirmenin derleme zamanı taşması
    /// (E2022) bildirilir: değeri derleme zamanında bilinen ve i128'e
    /// sığmayan ifade, sabit olmayan bir ifade gibi sessizce geçmez
    /// (ADR-0167 Karar 4). Öteki tanılar (`E2021` kaskadı) geri alınır.
    fn const_eval_keeping_overflow(&mut self, expr: Idx<Expr>) -> Option<i128> {
        self.const_eval_keeping(expr, &[ErrorCode::E2020, ErrorCode::E2022])
    }

    /// Yaprakları literal, `const` adı ve blok içi `for` değişkeni olan
    /// işlemin (`1 & 3`, `K - 1`, `i | 2`, `A[1]`, sabit `if`/`match`)
    /// değeri sabit değer tablosuna (#790, ADR-0171): üretici onu katlar,
    /// okuduğu değer burada da bilinmelidir. Değer yazmak tanı vermez. Hata
    /// değeri önbellekte kalmaz: aynı ifadeyi tanısıyla değerlendiren denetim
    /// (E2022, E2023) onu yeniden hesaplar.
    fn note_constant_operation(&mut self, expr: Idx<Expr>) {
        let ast = self.ast;
        let is_operation = |e: Idx<Expr>| {
            matches!(
                ast.exprs[e].kind,
                ExprKind::Binary { .. }
                    | ExprKind::Unary { .. }
                    | ExprKind::If { .. }
                    | ExprKind::Match { .. }
                    | ExprKind::Index { .. }
            )
        };
        if !is_operation(expr) {
            return;
        }
        let constant = volt_ast::visit::expr_children(&ast.exprs[expr].kind)
            .into_iter()
            .all(|e| {
                if is_operation(e) {
                    return self.constant_operations.contains(&e);
                }
                if let ExprKind::IntLit { .. } | ExprKind::BoolLit(_) = ast.exprs[e].kind {
                    return true;
                }
                self.res.resolutions.get(&e).is_some_and(|def| {
                    matches!(
                        self.res.def_kind(*def),
                        DefKind::Const | DefKind::EnumVariant { .. }
                    ) || self.loop_values.contains_key(def)
                })
            });
        if constant {
            self.constant_operations.insert(expr);
            self.try_const_eval(expr);
            self.ev.forget_error(expr);
        }
    }

    /// `root`'taki her `~`'nin işleneninin tamsayı tipini sabit
    /// değerlendirmeye bildirir (ADR-0167 Karar 3): `~(K + 1)`'in
    /// işleneni esnektir, genişliğini (`u9`) yalnız tip denetimi bilir.
    /// Bildirilmezse değer verilmez ve sınır denetimi atlanırdı: `x[~(K +
    /// 1)]` (K : u8 = 5) donanımda 505. biti okur, `bits<8>` için tanısız
    /// geçerdi. Yeni bir tip bildirildiyse o `~`'nin ve kökle arasındaki
    /// atalarının önbellekteki değerleri silinir: tipsiz yapılmış bir
    /// değerlendirme kalmasın. Değeri `~`'ye bağlı olmayan düğümler
    /// (işlenenin içi, kardeşler: `~K[7:6]`'nın sınırları) silinmez; tablo
    /// onları önbellekten okur (#632, ADR-0171).
    fn publish_bit_not_operand_types(&mut self, root: Idx<Expr>) {
        let ast = self.ast;
        let mut parent: HashMap<Idx<Expr>, Idx<Expr>> = HashMap::new();
        let mut operands = Vec::new();
        volt_ast::visit::walk_expr(ast, root, |e| {
            let kind = &ast.exprs[e].kind;
            for child in volt_ast::visit::expr_children(kind) {
                parent.insert(child, e);
            }
            if let ExprKind::Unary {
                op: UnOp::BitNot,
                operand,
            } = *kind
            {
                operands.push((e, operand));
            }
        });
        for (not, operand) in operands {
            let Some(&ty) = self.expr_types.get(&operand) else {
                continue;
            };
            // Esnek tipte doğal (genişlemiş) genişlik `hi`: üretici işleneni
            // o genişlikte yazar (`~(9'd5 + 9'd1)`).
            let (width, signed) = match *self.types.ty(ty) {
                Ty::UInt { width } | Ty::Bits { width } | Ty::UIntFlex { hi: width, .. } => {
                    (width, false)
                }
                Ty::SInt { width } | Ty::SIntFlex { hi: width, .. } => (width, true),
                Ty::Bool
                | Ty::Trit
                | Ty::Clock
                | Ty::Reset { .. }
                | Ty::Array { .. }
                | Ty::Tuple(_)
                | Ty::Struct(_)
                | Ty::Enum(_)
                | Ty::Instance(_)
                | Ty::Builtin { .. }
                | Ty::Delayed { .. }
                | Ty::IntLit
                | Ty::Error => continue,
            };
            if self
                .ev
                .note_bit_not_operand(operand, u32::from(width), signed)
            {
                let mut at = Some(not);
                while let Some(e) = at {
                    self.ev.forget(e);
                    at = parent.get(&e).copied();
                }
            }
        }
    }
}

/// Modül içi birim testleri için ortak yardımcılar: kaynak → tam analiz.
#[cfg(test)]
mod testutil {
    use volt_diagnostics::Diagnostic;
    use volt_syntax::{parse, FileId};

    use crate::{analyze, AnalysisResult};

    fn analyzed(src: &str) -> AnalysisResult {
        let parsed = parse(FileId(0), src);
        assert!(
            parsed.diagnostics.is_empty(),
            "kaynak ayrışmalı: {:?}",
            parsed.error_codes()
        );
        analyze(&parsed.ast)
    }

    /// Hatasız analiz edilen kaynağın AST'si ve tip denetimi sonucu.
    pub(super) fn check(src: &str) -> (volt_ast::SourceFile, crate::TypeckResult) {
        let parsed = parse(FileId(0), src);
        let result = analyzed(src);
        assert!(
            !result.has_errors(),
            "kaynak hatasız olmalı: {:?}",
            result
                .diagnostics
                .iter()
                .map(|d| d.code.as_str())
                .collect::<Vec<_>>()
        );
        (parsed.ast, result.typeck)
    }

    /// Yalnız tip denetleyicinin ürettiği tanılar.
    pub(super) fn diagnostics(src: &str) -> Vec<Diagnostic> {
        analyzed(src).typeck.diagnostics
    }

    /// Tip denetleyici tanı kodları, üretim sırasıyla.
    pub(super) fn codes(src: &str) -> Vec<&'static str> {
        diagnostics(src).iter().map(|d| d.code.as_str()).collect()
    }

    /// İsme göre tanımın çıkarılan tipinin metin gösterimi.
    pub(super) fn def_ty(src: &str, name: &str) -> String {
        let result = analyzed(src);
        let (def, _) = result
            .resolve
            .def_by_name(name)
            .unwrap_or_else(|| panic!("'{name}' tanımı bulunmalı"));
        let id = *result
            .typeck
            .def_types
            .get(&def)
            .unwrap_or_else(|| panic!("'{name}' için tip kaydı bulunmalı"));
        result.typeck.types.display(id)
    }

    /// Kayıtlı tüm ifade tiplerinin metin gösterimleri (sırasız).
    pub(super) fn expr_type_names(src: &str) -> Vec<String> {
        let result = analyzed(src);
        result
            .typeck
            .expr_types
            .values()
            .map(|&t| result.typeck.types.display(t))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::testutil::{codes, def_ty};

    #[test]
    fn top_level_const_is_checked_against_its_declared_type() {
        assert!(codes("const BIG : u8 = 300\n").contains(&"E2010"));
        assert!(codes("const OK : u8 = 200\n").is_empty());
    }

    #[test]
    fn const_reference_takes_the_declared_const_type() {
        let src = "const K : u16 = 7\n\nmodule M {\n    in  a : u8\n    out y : u8\n\n    let _k = K\n    y = a\n}\n";
        assert_eq!(def_ty(src, "_k"), "u16");
    }

    #[test]
    fn driver_analysis_runs_after_all_modules() {
        let src = "module M {\n    in  a : u8\n    out y : u8\n    out z : u8\n\n    y = a\n}\n";
        assert!(codes(src).contains(&"E4002"));
    }
}
