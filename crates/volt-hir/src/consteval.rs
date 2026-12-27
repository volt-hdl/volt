//! Derleme zamanı değerlendirme (docs/spec/const-eval.md §1-§6).
//!
//! Taşma HATA, sarma değil (checked_* → E2022). Sıfıra bölme E2023,
//! geçersiz kaydırma E2024, döngüsel sabit E2020, çalışma zamanı değeri
//! E2021. Sonuçlar önbelleklenir; aynı ifade iki kez hesaplanmaz ve
//! aynı hata iki kez raporlanmaz. for açma (§8) F2'ye ertelendi.

use std::collections::{HashMap, HashSet};

use volt_ast::checked::{CheckedConst, LoopChain, LoopConsts};
use volt_ast::{
    ArrayLitKind, BinOp, Expr, ExprKind, Idx, IntSuffix, ItemKind, SourceFile, TypeRef,
    TypeRefKind, UnOp,
};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};
use volt_span::Span;

use crate::resolve::{widened_int_width, BuiltinKind, DefId, DefKind, ResolveResult};

/// Tip genişliğinin üst sınırı: tek yeri volt-ast'tir (#418).
pub use volt_ast::const_eval::MAX_WIDTH;
pub const MAX_ARRAY_LEN: usize = 1_048_576; // 1M eleman

/// Derleme zamanı değeri. `i128` ara hesap taşmasını yakalamak için.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ConstValue {
    Int(i128),
    Bool(bool),
    Array(Vec<ConstValue>),
    Tuple(Vec<ConstValue>),
    EnumVariant {
        def: DefId,
        discriminant: i128,
    },
    /// Struct değeri (ADR-0077): alanlar literaldeki sırayla (ad, değer).
    Struct {
        def: DefId,
        fields: Vec<(String, ConstValue)>,
    },
    /// Hesaplanamadı — hata zaten raporlandı.
    Error,
}

pub struct ConstEvaluator<'a> {
    ast: &'a SourceFile,
    res: &'a ResolveResult,
    /// İfade önbelleği — aynı ifade tekrar hesaplanmasın.
    expr_cache: HashMap<Idx<Expr>, ConstValue>,
    /// Const tanımı önbelleği.
    def_cache: HashMap<DefId, ConstValue>,
    /// Şu an değerlendirilmekte olan sabitler ve enum varyantları (E2020
    /// döngü tespiti).
    in_progress: Vec<DefId>,
    /// E2020'si yazılmış bir döngünün tanımları ([`Self::reads_cycle`]).
    cyclic: HashSet<DefId>,
    /// E2025 raporlanmış genişlik ifadeleri: aynı ifade hem tip konumu
    /// denetiminden hem tip denetiminden geçer, tanı bir kez yazılır.
    invalid_widths: HashSet<Idx<Expr>>,
    /// E2025 raporlanmış `uN`/`iN` adları ([`Self::check_int_name`]).
    invalid_names: HashSet<Idx<TypeRef>>,
    /// Tip denetiminin bildirdiği `~` işlenen tipleri (ADR-0167 Karar 3):
    /// kaynaktan okunamayan bileşik işlenenin (`~(K + 1)`) genişliği.
    operand_types: HashMap<Idx<Expr>, NotIn>,
    /// Bir indeksin ya da parça seçimi başlangıcının değerlendirmesi
    /// sürerken ([`Self::eval_index`]) değerlendirilecek sabitten seçimler
    /// (ADR-0167 Karar 6); başka her değerlendirmede `None`.
    selects: Option<HashSet<Idx<Expr>>>,
    /// Değeri verilmeyen sabitler ([`Self::withhold`]): E2010 alanlar ve
    /// başlangıç değeri onları ananlar.
    withheld: HashSet<DefId>,
    /// [`Self::eval_index`] sürerken değerlendirilen her ifadenin değeri
    /// (önbelleğe girmezler): sabit değer tablosu onları da taşır
    /// ([`Self::values`]).
    index_values: HashMap<Idx<Expr>, ConstValue>,
    /// Gövdesi yineleme başına denetlenen blok içi `for`'ların değişkenleri
    /// ve o yinelemedeki değerleri (ADR-0172; const-eval.md §8: değişken her
    /// yinelemede soneksiz bir literaldir). Bağlı değişkeni okuyan ifadenin
    /// değeri yinelemeye bağlıdır: önbelleğe ve düz sabit değer tablosuna
    /// yazılmaz, yineleme zinciriyle [`Self::take_loop_values`]'a yazılır
    /// ([`Self::const_eval`], #644). Dıştan içe: (değişken, bildirildiği
    /// konum, değer).
    loop_stack: Vec<(DefId, Span, i128)>,
    /// Döngü değişkeni okuyan ifadelerin yineleme başına değerleri (#644):
    /// zinciri [`LoopChain::of`] kurar.
    loop_table: LoopConsts,
    /// İfadenin alt ağacının okuduğu döngü değişkenleri
    /// ([`LoopChain::reads`]): alt ağaçla sabittir, ifade başına bir kez
    /// aranır (#736).
    loop_reads: HashMap<Idx<Expr>, Vec<Span>>,
    /// Sürmekte olan değerlendirme bağlı bir döngü değişkenini okudu mu.
    reads_loop_value: bool,
    pub diagnostics: Vec<Diagnostic>,
}

impl<'a> ConstEvaluator<'a> {
    pub fn new(ast: &'a SourceFile, res: &'a ResolveResult) -> Self {
        ConstEvaluator {
            ast,
            res,
            expr_cache: HashMap::new(),
            def_cache: HashMap::new(),
            in_progress: Vec::new(),
            cyclic: HashSet::new(),
            invalid_widths: HashSet::new(),
            invalid_names: HashSet::new(),
            operand_types: HashMap::new(),
            selects: None,
            withheld: HashSet::new(),
            index_values: HashMap::new(),
            loop_stack: Vec::new(),
            loop_table: LoopConsts::default(),
            loop_reads: HashMap::new(),
            reads_loop_value: false,
            diagnostics: Vec::new(),
        }
    }

    /// Blok içi `for` değişkenine bu yinelemenin değerini verir (ADR-0172);
    /// `declared` değişkenin bildirildiği konumdur (`ForStmt::var`).
    /// Döngüler dıştan içe bağlanır.
    pub(crate) fn bind_loop_var(&mut self, def: DefId, declared: Span, value: i128) {
        self.loop_stack.push((def, declared, value));
    }

    /// Yineleme bitti: değişkenin değeri kalkar.
    pub(crate) fn unbind_loop_var(&mut self, def: DefId) {
        self.loop_stack.retain(|&(d, ..)| d != def);
    }

    /// `expr`'in bu yinelemedeki zinciri (#644, ADR-0182): açık döngüler ve
    /// `expr`'in okuduğu değişkenler. Okunan değişken çözüm tablosundan:
    /// döngü değişkeninin tanımı bildirildiği konumdadır (`ForStmt::var`).
    pub(crate) fn loop_chain(&mut self, expr: Idx<Expr>) -> LoopChain {
        let (ast, res) = (self.ast, self.res);
        let read = self.loop_reads.entry(expr).or_insert_with(|| {
            LoopChain::reads(ast, expr, |e| {
                let def = &res.defs[res.resolutions.get(&e)?.0 as usize];
                matches!(def.kind, DefKind::LoopVar).then_some(def.span)
            })
        });
        LoopChain::of(read, self.loop_stack.iter().map(|&(_, s, v)| (s, v)))
    }

    /// `expr`'in `chain` yinelemesindeki değeri, yineleme başına tabloya
    /// (#644). `replace`: [`LoopConsts::insert`].
    pub(crate) fn note_loop_value(
        &mut self,
        expr: Idx<Expr>,
        chain: &LoopChain,
        value: Option<CheckedConst>,
        replace: bool,
    ) {
        let span = self.ast.exprs[expr].span;
        self.loop_table.insert(expr, span, chain, value, replace);
    }

    /// Döngü değişkeni okuyan ifadelerin yineleme başına değerleri
    /// (RTL IR Aşama 1, #644). Tablo devredilir, değerlendiricide kopyası
    /// kalmaz: bileşim bütçesindeki (ADR-0174) bir küme ifade başına 65 535
    /// kayıt yazabilir.
    pub(crate) fn take_loop_values(&mut self) -> LoopConsts {
        std::mem::take(&mut self.loop_table)
    }

    /// Değerlendirilen `const` tanımının değeri (önbellekten). Önbellekte
    /// yalnız `const` tanımları vardır ([`Self::eval_const_def`]).
    pub(crate) fn def_value(&self, def: DefId) -> Option<&ConstValue> {
        self.def_cache.get(&def)
    }

    /// Değerlendirilen her ifadenin değeri (RTL IR Aşama 1, ADR-0171):
    /// önbellekteki değerler ve indekslerin değerlendirmesinde görülenler.
    /// Bir indeksin değerlendirmesinde görülen değer ([`Self::eval_index`]:
    /// sabitten seçim değerlendirilir) aynı ifadenin olağan
    /// değerlendirmesinin yerine geçer: sınır denetimi onu gördü.
    pub(crate) fn values(&self) -> HashMap<Idx<Expr>, ConstValue> {
        let mut out = self.expr_cache.clone();
        out.extend(self.index_values.iter().map(|(&e, v)| (e, v.clone())));
        out
    }

    /// Bir indeksin ya da parça seçimi başlangıcının değeri, sınır denetimi
    /// için (ADR-0167 Karar 6, #500). [`Self::const_eval`] gibidir, ama
    /// `selects`'teki sabitten seçimler (`K[2:0]`, `K[7:4] +: 2`, `K[3]`)
    /// değerlendirilir ([`Self::eval_const_select`]). `selects`, tip
    /// denetiminin kabul ettiği (sınırı geçerli) seçimlerdir; çağıranı
    /// yalnız `typeck::select`'in indeks ve başlangıç denetimidir. Başka
    /// sabit konumunda (const öğesi, genişlik, enum değeri) seçim
    /// değerlendirilmez (E2021): bu değerlendirme önbelleği ne okur ne
    /// yazar, const tanımları her zamanki yoldan değerlendirilir.
    pub(crate) fn eval_index(
        &mut self,
        expr: Idx<Expr>,
        selects: HashSet<Idx<Expr>>,
    ) -> ConstValue {
        let outer = self.selects.replace(selects);
        let value = self.const_eval(expr);
        self.selects = outer;
        value
    }

    /// Sabitten seçimin değeri (ADR-0167 Karar 6): tabanın `alt`
    /// bitinden başlayan `w` biti, `(K >> alt) & (2^w - 1)`; tek bit
    /// seçimi `bool`'dur (tipi gibi). Taban bir sabittir
    /// ([`Self::is_constant_base`]); değilse, seçim [`Self::eval_index`]'in
    /// kümesinde değilse ya da tabanın değeri tamsayı değilse (sabit
    /// dizinin kendisi) `None`: ifade olağan yoldan değerlendirilir.
    fn eval_const_select(&mut self, expr: Idx<Expr>) -> Option<ConstValue> {
        if !self.selects.as_ref()?.contains(&expr) {
            return None;
        }
        /// Seçimin biçimi; `at` indeks, aralığın alt sınırı ya da parça
        /// seçiminin başlangıcıdır.
        enum Shape {
            Bit,
            Range { hi: Idx<Expr> },
            Part { width: Idx<Expr>, ascending: bool },
        }
        let kind = &self.ast.exprs[expr].kind;
        let (base, at, shape) = if let ExprKind::Index { base, index } = *kind {
            (base, index, Shape::Bit)
        } else if let ExprKind::Range { base, hi, lo } = *kind {
            (base, lo, Shape::Range { hi })
        } else if let ExprKind::PartSelect {
            base,
            start,
            width,
            ascending,
        } = *kind
        {
            (base, start, Shape::Part { width, ascending })
        } else {
            return None;
        };
        if !self.is_constant_base(base) {
            return None;
        }
        let ConstValue::Int(value) = self.const_eval(base) else {
            return None;
        };
        let ConstValue::Int(at) = self.const_eval(at) else {
            return Some(ConstValue::Error);
        };
        let (low, width) = match shape {
            Shape::Bit => (at, 1),
            Shape::Range { hi } => {
                let ConstValue::Int(h) = self.const_eval(hi) else {
                    return Some(ConstValue::Error);
                };
                (at, h - at + 1)
            }
            Shape::Part { width, ascending } => {
                let ConstValue::Int(w) = self.const_eval(width) else {
                    return Some(ConstValue::Error);
                };
                if ascending {
                    (at, w)
                } else {
                    (at - w + 1, w)
                }
            }
        };
        let Some(bits) = select_bits(value, low, width) else {
            return Some(ConstValue::Error);
        };
        Some(match shape {
            Shape::Bit => ConstValue::Bool(bits == 1),
            Shape::Range { .. } | Shape::Part { .. } => ConstValue::Int(bits),
        })
    }

    /// Sabitten seçimin tabanı: `const` adı (`J = K` ise `J[2:0]`), yine
    /// değerlendirilen bir seçim (`K[7:4][1:0]`, sabit dizinin elemanı
    /// `ARR[0][2:0]`) ya da bunların `as`'ı (`(K as u8)[2:0]`; kesme
    /// kesin, ADR-0167 Karar 2). Bunların değeri üreticinin yazdığı bitleri
    /// verir. Sabit aritmetiği taban olmaz (`((K - 0xA6) >> 1)[8:7]`):
    /// sıfırın altına inen ara değerde tip denetiminin kesin değeri ile
    /// SystemVerilog'un 9 bitlik değeri başka bitler verir (#490, Karar 5);
    /// orada denetim bugünkü gibi atlanır.
    fn is_constant_base(&self, base: Idx<Expr>) -> bool {
        let kind = &self.ast.exprs[base].kind;
        if let ExprKind::Path(_) = kind {
            self.res
                .resolutions
                .get(&base)
                .is_some_and(|&def| matches!(self.res.def_kind(def), DefKind::Const))
        } else if let ExprKind::Cast { expr, .. } = *kind {
            self.is_constant_base(expr)
        } else {
            self.selects.as_ref().is_some_and(|s| s.contains(&base))
        }
    }

    /// Tip denetimi bir `~` işleneninin tamsayı tipini bildirir (genişlik,
    /// işaretli mi). Kaynaktan okunamayan bileşik işlenende (`~(K + 1)`:
    /// esnek tip, genişliği bağlama göre) `~` bu tipte değerlendirilir.
    /// Bilgi yeniyse `true`: önceki değerlendirmeler tipsiz yapılmıştır,
    /// çağıran ilgili ifadeleri önbellekten siler ([`Self::forget`]).
    pub(crate) fn note_bit_not_operand(
        &mut self,
        operand: Idx<Expr>,
        width: u32,
        signed: bool,
    ) -> bool {
        let ty = if signed {
            NotIn::Signed
        } else {
            NotIn::Unsigned(width)
        };
        self.operand_types.insert(operand, ty) != Some(ty)
    }

    /// `expr`'in önbellekteki değeri hataysa siler: sessiz bir
    /// değerlendirme, sonraki denetimin tanısını yutmasın (#790).
    pub(crate) fn forget_error(&mut self, expr: Idx<Expr>) {
        if matches!(self.expr_cache.get(&expr), Some(ConstValue::Error)) {
            self.forget(expr);
        }
    }

    /// `expr`'in önbellekteki değerini siler.
    pub(crate) fn forget(&mut self, expr: Idx<Expr>) {
        self.expr_cache.remove(&expr);
    }

    /// Dosyadaki tüm const bildirimlerini değerlendirir (E2020 vb.).
    pub fn eval_all_consts(&mut self) {
        // Bildirim sırası: HashMap sırası rastgele olduğundan E2020 gibi
        // döngü tanılarının konumu koşudan koşuya değişirdi.
        let mut const_defs: Vec<DefId> = self.res.const_inits.keys().copied().collect();
        const_defs.sort_by_key(|d| d.0);
        for def in const_defs {
            let _ = self.eval_const_def(def);
        }
    }

    /// Tip pozisyonlarını denetler: bits<N>, [T; N] (E2021/E2025/E2026).
    pub fn check_type_positions(&mut self) {
        for &item_idx in &self.ast.items {
            match &self.ast.items_arena[item_idx].kind {
                ItemKind::Module(m) => {
                    for p in &m.ports {
                        self.check_type(p.ty);
                    }
                    for &stmt in &m.body {
                        match &self.ast.stmts[stmt].kind {
                            volt_ast::StmtKind::Reg(r) => {
                                if let Some(ty) = r.ty {
                                    self.check_type(ty);
                                }
                            }
                            volt_ast::StmtKind::Wire(w) => self.check_type(w.ty),
                            volt_ast::StmtKind::Let(l) => {
                                if let Some(ty) = l.ty {
                                    self.check_type(ty);
                                }
                            }
                            // Yalnız modül düzeyi bildirim tipleri; blok
                            // gövdeleri ve örnek generic argümanları burada
                            // gezilmez.
                            volt_ast::StmtKind::Instance(_)
                            | volt_ast::StmtKind::On(_)
                            | volt_ast::StmtKind::Comb(_)
                            | volt_ast::StmtKind::Assign(_)
                            | volt_ast::StmtKind::For(_)
                            | volt_ast::StmtKind::Expr(_)
                            | volt_ast::StmtKind::Error => {}
                        }
                    }
                }
                ItemKind::Const(c) => self.check_type(c.ty),
                ItemKind::Struct(s) => {
                    for f in &s.fields {
                        self.check_type(f.ty);
                    }
                }
                ItemKind::Extern(x) => {
                    for p in &x.ports {
                        self.check_type(p.ty);
                    }
                }
                // Bu öğelerin tip konumları burada denetlenmez.
                ItemKind::Domain(_)
                | ItemKind::Fn(_)
                | ItemKind::Enum(_)
                | ItemKind::TypeAlias(_)
                | ItemKind::Test(_)
                | ItemKind::Error => {}
            }
        }
    }

    fn check_type(&mut self, ty_idx: Idx<TypeRef>) {
        let ty = &self.ast.types[ty_idx];
        match &ty.kind {
            TypeRefKind::Bits(e) | TypeRefKind::UIntN(e) | TypeRefKind::SIntN(e) => {
                let _ = self.eval_type_arg(*e);
            }
            TypeRefKind::Array { elem, len } => {
                self.check_type(*elem);
                if let ConstValue::Int(n) = self.const_eval(*len) {
                    if n < 0 || n as u128 > MAX_ARRAY_LEN as u128 {
                        let span = self.span_of(*len);
                        self.diagnostics.push(Diagnostic::error(
                            ErrorCode::E2026,
                            lstr!(
                                en: "array size out of bounds: {n}";
                                tr: "dizi boyutu sınır dışı: {n}"
                            ),
                            LabeledSpan::primary(
                                span,
                                lstr!(en: "invalid size"; tr: "geçersiz boyut"),
                            ),
                            lstr!(
                                en: "size must be in the range 0..{MAX_ARRAY_LEN}";
                                tr: "boyut 0..{MAX_ARRAY_LEN} aralığında olmalı"
                            ),
                        ));
                    }
                }
            }
            TypeRefKind::Tuple(items) => {
                for &t in items.clone().iter() {
                    self.check_type(t);
                }
            }
            // Yol tipinin generic argümanları burada gezilmez.
            TypeRefKind::Path { .. } => self.check_int_name(ty_idx),
            // Genişliği sabit ya da derleme zamanı ifadesi taşımayan tipler.
            TypeRefKind::Bool
            | TypeRefKind::Clock
            | TypeRefKind::Reset(_)
            | TypeRefKind::UInt(_)
            | TypeRefKind::SInt(_)
            | TypeRefKind::Trit
            | TypeRefKind::Error => {}
        }
    }

    /// E2025 — `uN`/`iN` ailesinden bir ad, genişliği geçersiz (`u0`,
    /// `u65536`; #780): `uint<0>` ile aynı tanı, adın yerinde ve bir kez.
    /// Başka bir ad ve başka bir tip biçimi buraya girmez.
    pub(crate) fn check_int_name(&mut self, ty: Idx<TypeRef>) {
        let ast = self.ast;
        let TypeRefKind::Path { path, .. } = &ast.types[ty].kind else {
            return;
        };
        let [name] = path.segments.as_slice() else {
            return;
        };
        if widened_int_width(&name.text) != Some(None) || !self.invalid_names.insert(ty) {
            return;
        }
        let digits = name.text[1..].trim_start_matches('0');
        let zero = digits.is_empty();
        self.invalid_width(if zero { "0" } else { digits }, zero, name.span);
    }

    /// E2025 — `span`'daki genişlik `1..=MAX_WIDTH` dışında.
    fn invalid_width(&mut self, n: &str, too_small: bool, span: Span) {
        let reason = if too_small {
            lstr!(en: "width must be positive"; tr: "genişlik pozitif olmalı")
        } else {
            lstr!(en: "width is too large"; tr: "genişlik çok büyük")
        };
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E2025,
                lstr!(en: "invalid width: {n}"; tr: "geçersiz genişlik: {n}"),
                LabeledSpan::primary(span, reason),
                lstr!(
                    en: "width must be in the range 1..={MAX_WIDTH}";
                    tr: "genişlik 1..={MAX_WIDTH} aralığında olmalı"
                ),
            )
            .with_note(
                NoteKind::Reason,
                lstr!(
                    en: "bits<0> or a huge width cannot be synthesized";
                    tr: "bits<0> veya devasa genişlik sentezlenemez"
                ),
            ),
        );
    }

    /// bits<N> / [T; N] genişlik hesabı (const-eval.md §7).
    pub fn eval_type_arg(&mut self, expr: Idx<Expr>) -> Option<u32> {
        let span = self.span_of(expr);
        match self.const_eval(expr) {
            ConstValue::Int(n) if n > 0 && n <= MAX_WIDTH as i128 => Some(n as u32),
            ConstValue::Int(_) if !self.invalid_widths.insert(expr) => None,
            ConstValue::Int(n) => {
                self.invalid_width(&n.to_string(), n <= 0, span);
                None
            }
            ConstValue::Error => Some(1), // hata kurtarma — zaten raporlandı
            ConstValue::Bool(_)
            | ConstValue::Array(_)
            | ConstValue::Tuple(_)
            | ConstValue::EnumVariant { .. }
            | ConstValue::Struct { .. } => {
                self.diagnostics.push(Diagnostic::error(
                    ErrorCode::E2021,
                    lstr!(en: "expected a constant expression"; tr: "sabit ifade bekleniyor"),
                    LabeledSpan::primary(
                        span,
                        lstr!(en: "not a numeric constant"; tr: "sayısal sabit değil"),
                    ),
                    lstr!(
                        en: "width must be an integer constant";
                        tr: "genişlik tam sayı bir sabit olmalı"
                    ),
                ));
                None
            }
        }
    }

    // ═══ Const tanımı (§5: döngü tespiti) ═════════════════════════

    pub fn eval_const_def(&mut self, def: DefId) -> ConstValue {
        if let Some(cached) = self.def_cache.get(&def) {
            return cached.clone();
        }

        if self.closes_cycle(def) {
            return ConstValue::Error;
        }

        let Some(&init) = self.res.const_inits.get(&def) else {
            return ConstValue::Error;
        };

        let result = self.eval_def(def, init);
        self.def_cache.insert(def, result.clone());
        result
    }

    /// Bir tanımın (sabit ya da enum varyantı) değer ifadesi. Tanım bir
    /// indeksin değerlendirmesinin içinde de olağan yoldan değerlendirilir:
    /// seçimi değerlendirilmez (ADR-0167 Karar 6), sonucu önbelleğe girer.
    fn eval_def(&mut self, def: DefId, value: Idx<Expr>) -> ConstValue {
        let selects = self.selects.take();
        self.in_progress.push(def);
        let result = self.const_eval(value);
        self.in_progress.pop();
        self.selects = selects;
        result
    }

    /// `def` şu an değerlendiriliyorsa değeri kendisine bağlıdır: E2020
    /// (§5). Döngü sabitlerden, enum varyantlarından (#766) ya da ikisinden
    /// geçebilir.
    fn closes_cycle(&mut self, def: DefId) -> bool {
        if let Some(pos) = self.in_progress.iter().position(|d| *d == def) {
            self.cyclic.extend(&self.in_progress[pos..]);
            let cycle: Vec<String> = self.in_progress[pos..]
                .iter()
                .map(|&d| self.def_path(d))
                .collect();
            let span = self.res.defs[def.0 as usize].span;
            let first = cycle.first().cloned().unwrap_or_default();
            self.diagnostics.push(
                Diagnostic::error(
                    ErrorCode::E2020,
                    lstr!(en: "cyclic constant dependency"; tr: "döngüsel sabit bağımlılığı"),
                    LabeledSpan::primary(
                        span,
                        lstr!(
                            en: "while evaluating '{first}'";
                            tr: "'{first}' hesaplanırken"
                        ),
                    ),
                    lstr!(
                        en: "remove one of the dependencies";
                        tr: "bağımlılıklardan birini kaldırın"
                    ),
                )
                .with_note(
                    NoteKind::Note,
                    lstr!(
                        en: "cycle: {} → {}", cycle.join(" → "), first;
                        tr: "döngü: {} → {}", cycle.join(" → "), first
                    ),
                ),
            );
            return true;
        }
        false
    }

    /// Tanımın döngü notundaki adı: varyant enum'uyla (`E::A`).
    fn def_path(&self, def: DefId) -> String {
        let name = &self.res.defs[def.0 as usize].name;
        if let DefKind::EnumVariant { parent } = self.res.def_kind(def) {
            format!("{}::{name}", self.res.defs[parent.0 as usize].name)
        } else {
            name.clone()
        }
    }

    /// `root`'un değeri, E2020'si yazılmış bir döngüyü (doğrudan ya da
    /// andığı sabitler ve varyantlar üzerinden) okuyor mu: değerin neden
    /// olmadığını o tanı söyler.
    pub(crate) fn reads_cycle(&self, root: Idx<Expr>) -> bool {
        if self.cyclic.is_empty() {
            return false;
        }
        let mut seen = HashSet::new();
        let mut work = vec![root];
        while let Some(expr) = work.pop() {
            volt_ast::visit::walk_expr(self.ast, expr, |e| {
                let Some(&def) = self.res.resolutions.get(&e) else {
                    return;
                };
                if seen.insert(def) {
                    work.extend(self.res.const_inits.get(&def));
                    work.extend(self.res.variant_info.get(&def).and_then(|&(_, v)| v));
                }
            });
        }
        !seen.is_disjoint(&self.cyclic)
    }

    // ═══ İfade değerlendirme (§3) ═════════════════════════════════

    pub fn const_eval(&mut self, expr: Idx<Expr>) -> ConstValue {
        // Yineleme başına değer (ADR-0172): değeri bağlı bir döngü
        // değişkenini okuyan ifade önbelleğe de düz sabit değer tablosuna da
        // girmez; değeri o yinelemenin zinciriyle yazılır (#644, ADR-0182).
        let outer = std::mem::replace(&mut self.reads_loop_value, false);
        let value = self.const_eval_tracked(expr);
        // Hata değeri de yazılır, değersiz kayıt olarak (`checked_const`):
        // literal aritmetiğinin aynı yinelemedeki değeri onun yerine geçmez.
        if self.reads_loop_value {
            let chain = self.loop_chain(expr);
            let checked = crate::typeck::checked_const(&value);
            self.note_loop_value(expr, &chain, checked, true);
        }
        self.reads_loop_value |= outer;
        value
    }

    fn const_eval_tracked(&mut self, expr: Idx<Expr>) -> ConstValue {
        // Bir indeksin değerlendirmesi (ADR-0167 Karar 6) önbelleğe girmez:
        // seçimin değeri başka bir denetimin değerlendirmesine sızmasın.
        if self.selects.is_some() {
            let value = self
                .eval_const_select(expr)
                .unwrap_or_else(|| self.const_eval_uncached(expr));
            if !self.reads_loop_value {
                self.index_values.insert(expr, value.clone());
            }
            return value;
        }
        if let Some(cached) = self.expr_cache.get(&expr) {
            return cached.clone();
        }
        let result = self.const_eval_uncached(expr);
        if !self.reads_loop_value {
            self.expr_cache.insert(expr, result.clone());
        }
        result
    }

    fn const_eval_uncached(&mut self, expr: Idx<Expr>) -> ConstValue {
        let e = &self.ast.exprs[expr];
        let span = e.span;
        match &e.kind {
            // Literal 128 bitlik işaretsiz sayıdır; aralık i128'dir (§1):
            // 2^127 ve üstü taşmadır (§4), sarılmaz (#207).
            ExprKind::IntLit { value, .. } => match i128::try_from(*value) {
                Ok(v) => ConstValue::Int(v),
                Err(_) => {
                    let value = *value;
                    self.literal_overflow(value, span)
                }
            },
            ExprKind::BoolLit(b) => ConstValue::Bool(*b),

            ExprKind::Path(_) => {
                let Some(&def) = self.res.resolutions.get(&expr) else {
                    return ConstValue::Error;
                };
                if let Some(&(.., value)) = self.loop_stack.iter().find(|(d, ..)| *d == def) {
                    self.reads_loop_value = true;
                    return ConstValue::Int(value);
                }
                match self.res.def_kind(def) {
                    DefKind::Const => self.eval_const_def(def),
                    DefKind::EnumVariant { .. } => self.variant_value(def),
                    DefKind::Error => ConstValue::Error,
                    other @ (DefKind::Module
                    | DefKind::Domain
                    | DefKind::Function
                    | DefKind::Struct
                    | DefKind::Enum
                    | DefKind::TypeAlias
                    | DefKind::ExternModule
                    | DefKind::Port { .. }
                    | DefKind::Register
                    | DefKind::Wire
                    | DefKind::Instance
                    | DefKind::LocalBinding
                    | DefKind::LoopVar
                    | DefKind::PatternBinding
                    | DefKind::GenericParam
                    | DefKind::DomainParam
                    | DefKind::Builtin(_)
                    | DefKind::Import) => {
                        self.error_not_constant(span, &describe_def_kind(other));
                        ConstValue::Error
                    }
                }
            }

            ExprKind::Binary { op, lhs, rhs } => {
                let (op, lhs, rhs) = (*op, *lhs, *rhs);
                let l = self.const_eval(lhs);
                let r = self.const_eval(rhs);
                let amount_span = self.ast.exprs[rhs].span;
                self.eval_binop(op, l, r, span, amount_span)
            }

            ExprKind::Unary { op, operand } => {
                let (op, operand) = (*op, *operand);
                // -2^127 = i128::MIN aralıktadır, işleneni 2^127 değildir
                // (#207).
                if matches!(op, UnOp::Neg)
                    && matches!(self.ast.exprs[operand].kind,
                        ExprKind::IntLit { value, .. } if value == 1u128 << 127)
                {
                    return ConstValue::Int(i128::MIN);
                }
                let v = self.const_eval(operand);
                self.eval_unop(op, v, operand, span)
            }

            ExprKind::If {
                cond,
                then_expr,
                else_expr,
            } => {
                let (cond, then_expr, else_expr) = (*cond, *then_expr, *else_expr);
                match self.const_eval(cond) {
                    ConstValue::Bool(true) => self.const_eval(then_expr),
                    ConstValue::Bool(false) => self.const_eval(else_expr),
                    ConstValue::Error => ConstValue::Error,
                    ConstValue::Int(_)
                    | ConstValue::Array(_)
                    | ConstValue::Tuple(_)
                    | ConstValue::EnumVariant { .. }
                    | ConstValue::Struct { .. } => {
                        self.type_mismatch(span, "bool");
                        ConstValue::Error
                    }
                }
            }

            // ADR-0083 Karar 5: desen eşleşmesi derleme zamanında; ilk
            // eşleşen (muhafızı doğru) kolun değeri.
            ExprKind::Match { scrutinee, arms } => {
                let (scrutinee, arms) = (*scrutinee, arms.clone());
                self.eval_match(scrutinee, &arms)
            }

            // `as` sabitte de dönüşümdür (ADR-0167 Karar 2, type-inference
            // §3.6, ADR-0115): her denetim kesilmiş değeri görür.
            ExprKind::Cast { expr: inner, ty } => {
                let (inner, ty) = (*inner, *ty);
                let v = self.const_eval(inner);
                self.eval_cast(v, ty, span)
            }

            ExprKind::Call { callee, args } => {
                let (callee, args) = (*callee, args.clone());
                self.eval_builtin_call(callee, &args, span)
            }

            ExprKind::ArrayLit(ArrayLitKind::List(items)) => {
                let items = items.clone();
                let mut vals = Vec::with_capacity(items.len());
                for i in items {
                    let v = self.const_eval(i);
                    if matches!(v, ConstValue::Error) {
                        return ConstValue::Error;
                    }
                    vals.push(v);
                }
                ConstValue::Array(vals)
            }

            ExprKind::ArrayLit(ArrayLitKind::Repeat { value, count }) => {
                let (value, count) = (*value, *count);
                let v = self.const_eval(value);
                let ConstValue::Int(n) = self.const_eval(count) else {
                    return ConstValue::Error;
                };
                if n < 0 || n as u128 > MAX_ARRAY_LEN as u128 {
                    self.diagnostics.push(Diagnostic::error(
                        ErrorCode::E2026,
                        lstr!(
                            en: "array size out of bounds: {n}";
                            tr: "dizi boyutu sınır dışı: {n}"
                        ),
                        LabeledSpan::primary(
                            span,
                            lstr!(en: "invalid repeat count"; tr: "geçersiz tekrar sayısı"),
                        ),
                        lstr!(
                            en: "size must be in the range 0..{MAX_ARRAY_LEN}";
                            tr: "boyut 0..{MAX_ARRAY_LEN} aralığında olmalı"
                        ),
                    ));
                    return ConstValue::Error;
                }
                ConstValue::Array(vec![v; n as usize])
            }

            ExprKind::TupleLit(items) => {
                let items = items.clone();
                let mut vals = Vec::with_capacity(items.len());
                for i in items {
                    let v = self.const_eval(i);
                    if matches!(v, ConstValue::Error) {
                        return ConstValue::Error;
                    }
                    vals.push(v);
                }
                ConstValue::Tuple(vals)
            }

            ExprKind::Index { base, index } => {
                let (base, index) = (*base, *index);
                let arr = self.const_eval(base);
                let idx = self.const_eval(index);
                match (arr, idx) {
                    (ConstValue::Error, _) | (_, ConstValue::Error) => ConstValue::Error,
                    (ConstValue::Array(items), ConstValue::Int(i)) => {
                        if i >= 0 && (i as usize) < items.len() {
                            items[i as usize].clone()
                        } else {
                            self.diagnostics.push(Diagnostic::error(
                                ErrorCode::E2029,
                                lstr!(
                                    en: "constant array index out of bounds: {i} (length {})",
                                        items.len();
                                    tr: "sabit dizi indeksi sınır dışı: {i} (uzunluk {})",
                                        items.len()
                                ),
                                LabeledSpan::primary(
                                    span,
                                    lstr!(en: "invalid index"; tr: "geçersiz indeks"),
                                ),
                                lstr!(
                                    en: "index must be in the range 0..{}", items.len();
                                    tr: "indeks 0..{} aralığında olmalı", items.len()
                                ),
                            ));
                            ConstValue::Error
                        }
                    }
                    _ => {
                        self.error_not_constant(
                            span,
                            &lstr!(en: "this expression"; tr: "bu ifade"),
                        );
                        ConstValue::Error
                    }
                }
            }

            // `const K : P = P { a: 3, b: true }` ve `K.b` (ADR-0077 Karar 4).
            ExprKind::StructLit { fields, .. } => {
                let Some(&def) = self.res.resolutions.get(&expr) else {
                    return ConstValue::Error;
                };
                let fields: Vec<_> = fields
                    .iter()
                    .map(|f| (f.name.text.clone(), f.value))
                    .collect();
                let mut vals = Vec::with_capacity(fields.len());
                for (name, value) in fields {
                    let v = self.const_eval(value);
                    if matches!(v, ConstValue::Error) {
                        return ConstValue::Error;
                    }
                    vals.push((name, v));
                }
                ConstValue::Struct { def, fields: vals }
            }

            ExprKind::Field { base, field } => {
                let (base, field) = (*base, field.text.clone());
                match self.const_eval(base) {
                    ConstValue::Error => ConstValue::Error,
                    ConstValue::Struct { fields, .. } => fields
                        .into_iter()
                        .find(|(n, _)| *n == field)
                        .map_or(ConstValue::Error, |(_, v)| v),
                    ConstValue::Int(_)
                    | ConstValue::Bool(_)
                    | ConstValue::Array(_)
                    | ConstValue::Tuple(_)
                    | ConstValue::EnumVariant { .. } => {
                        self.error_not_constant(
                            span,
                            &lstr!(en: "this expression"; tr: "bu ifade"),
                        );
                        ConstValue::Error
                    }
                }
            }

            ExprKind::Error => ConstValue::Error,

            // Concat yalnız SV üretiminde kurulur; burada da sabit değildir.
            ExprKind::StringLit(_)
            | ExprKind::Range { .. }
            | ExprKind::PartSelect { .. }
            | ExprKind::Concat(_)
            | ExprKind::Todo { .. } => {
                self.error_not_constant(span, &lstr!(en: "this expression"; tr: "bu ifade"));
                ConstValue::Error
            }
        }
    }

    fn eval_match(&mut self, scrutinee: Idx<Expr>, arms: &[volt_ast::MatchArm]) -> ConstValue {
        let value = self.const_eval(scrutinee);
        if value == ConstValue::Error {
            return ConstValue::Error;
        }
        for arm in arms {
            match self.pattern_matches(arm.pattern, &value) {
                Some(true) => {}
                Some(false) => continue,
                None => return ConstValue::Error,
            }
            if let Some(guard) = arm.guard {
                match self.const_eval(guard) {
                    ConstValue::Bool(true) => {}
                    ConstValue::Bool(false) => continue,
                    // bool olmayan bekçi: tip hatası typeck'te raporlanır.
                    ConstValue::Int(_)
                    | ConstValue::Array(_)
                    | ConstValue::Tuple(_)
                    | ConstValue::EnumVariant { .. }
                    | ConstValue::Struct { .. }
                    | ConstValue::Error => return ConstValue::Error,
                }
            }
            return match arm.body {
                volt_ast::MatchArmBody::Expr(e) => self.const_eval(e),
                volt_ast::MatchArmBody::Block(_) => ConstValue::Error,
            };
        }
        // Kapsayıcılık E0014 ile denetlenir; buraya düşmek hatalı kaynaktır.
        ConstValue::Error
    }

    /// Desen sabit değerle eşleşiyor mu? `None`: desen sabit
    /// değerlendirilemez (tanısı başka katmanda — tuple, hata). Sabit adı
    /// (`LIMIT`) literal gibi değerlendirilir (ADR-0085).
    fn pattern_matches(&mut self, pat: Idx<volt_ast::Pattern>, value: &ConstValue) -> Option<bool> {
        use volt_ast::PatternKind;
        let kind = self.ast.patterns[pat].kind.clone();
        match kind {
            PatternKind::Wildcard => Some(true),
            PatternKind::Or(alts) => {
                for a in alts {
                    if self.pattern_matches(a, value)? {
                        return Some(true);
                    }
                }
                Some(false)
            }
            PatternKind::Literal(e) => {
                let v = self.const_eval(e);
                if matches!(v, ConstValue::Error) {
                    None
                } else {
                    Some(v == *value)
                }
            }
            PatternKind::Path { .. } => {
                let def = *self.res.pattern_resolutions.get(&pat)?;
                let ConstValue::EnumVariant { def: d, .. } = value else {
                    return None;
                };
                Some(*d == def)
            }
            PatternKind::Tuple(_) | PatternKind::Error => None,
        }
    }

    /// Enum varyantının ayrıştırıcı değeri: açık ifade ya da sıra.
    fn variant_value(&mut self, def: DefId) -> ConstValue {
        let Some(&(index, disc)) = self.res.variant_info.get(&def) else {
            return ConstValue::Error;
        };
        let discriminant = match disc {
            Some(expr) => {
                if self.closes_cycle(def) {
                    return ConstValue::Error;
                }
                let ConstValue::Int(n) = self.eval_def(def, expr) else {
                    return ConstValue::Error;
                };
                n
            }
            None => index as i128,
        };
        ConstValue::EnumVariant { def, discriminant }
    }

    // ═══ İkili işlemler (§4: taşma kuralları) ═════════════════════

    /// `amount_span` sağ işlenenin (kaydırmada miktarın) konumudur.
    fn eval_binop(
        &mut self,
        op: BinOp,
        l: ConstValue,
        r: ConstValue,
        span: Span,
        amount_span: Span,
    ) -> ConstValue {
        use ConstValue::{Bool, Error, Int};
        match (l, r) {
            (Error, _) | (_, Error) => Error,

            (Int(a), Int(b)) => {
                let v = match op {
                    BinOp::Add => a.checked_add(b),
                    BinOp::Sub => a.checked_sub(b),
                    BinOp::Mul => a.checked_mul(b),

                    BinOp::Div => {
                        if b == 0 {
                            self.division_by_zero(span);
                            return Error;
                        }
                        a.checked_div(b)
                    }
                    BinOp::Rem => {
                        if b == 0 {
                            self.division_by_zero(span);
                            return Error;
                        }
                        a.checked_rem(b)
                    }

                    BinOp::Shl | BinOp::Shr if b < 0 => {
                        self.diagnostics
                            .push(negative_shift_amount(op, b, amount_span));
                        return Error;
                    }
                    BinOp::Shl => {
                        if b >= 128 {
                            self.shift_overflow(op, a, b, span);
                            return Error;
                        }
                        // Değer biti kaybeden kaydırma taşmadır (ADR-0167
                        // Karar 4): sonuç geri kaydırılınca `a` çıkmalı.
                        // `checked_shl` yalnız miktarı denetler; `1 << 127`
                        // biti i128'in işaretine taşırdı (-2^127).
                        a.checked_shl(b as u32).filter(|r| r >> b == a)
                    }
                    BinOp::Shr => {
                        if b >= 128 {
                            self.shift_overflow(op, a, b, span);
                            return Error;
                        }
                        a.checked_shr(b as u32)
                    }

                    BinOp::BitAnd => Some(a & b),
                    BinOp::BitOr => Some(a | b),
                    BinOp::BitXor => Some(a ^ b),

                    BinOp::Eq => return Bool(a == b),
                    BinOp::Ne => return Bool(a != b),
                    BinOp::Lt => return Bool(a < b),
                    BinOp::Gt => return Bool(a > b),
                    BinOp::Le => return Bool(a <= b),
                    BinOp::Ge => return Bool(a >= b),

                    BinOp::And | BinOp::Or | BinOp::Imp => {
                        self.type_mismatch(span, "bool");
                        return Error;
                    }
                };

                match v {
                    Some(n) => Int(n),
                    None => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                ErrorCode::E2022,
                                lstr!(en: "compile-time overflow"; tr: "derleme zamanı taşması"),
                                LabeledSpan::primary(
                                    span,
                                    lstr!(
                                        en: "the result of '{}' does not fit in i128",
                                            op.symbol();
                                        tr: "'{}' işleminin sonucu i128'e sığmıyor",
                                            op.symbol()
                                    ),
                                ),
                                lstr!(en: "use smaller values"; tr: "daha küçük değerler kullanın"),
                            )
                            .with_note(
                                NoteKind::Reason,
                                lstr!(
                                    en: "compile-time overflow is an error, it does not wrap";
                                    tr: "derleme zamanı taşma hatadır, sarmaz"
                                ),
                            ),
                        );
                        Error
                    }
                }
            }

            (Bool(a), Bool(b)) => match op {
                BinOp::And => Bool(a && b),
                BinOp::Or => Bool(a || b),
                BinOp::Imp => Bool(!a || b),
                BinOp::Eq => Bool(a == b),
                BinOp::Ne => Bool(a != b),
                // Aritmetik, bit ve sıralama işleçleri bool'da tanımsız.
                BinOp::Add
                | BinOp::Sub
                | BinOp::Mul
                | BinOp::Div
                | BinOp::Rem
                | BinOp::BitAnd
                | BinOp::BitOr
                | BinOp::BitXor
                | BinOp::Shl
                | BinOp::Shr
                | BinOp::Lt
                | BinOp::Gt
                | BinOp::Le
                | BinOp::Ge => {
                    self.type_mismatch(span, &lstr!(en: "numeric"; tr: "sayısal"));
                    Error
                }
            },

            _ => {
                self.type_mismatch(span, &lstr!(en: "the same type"; tr: "aynı tip"));
                Error
            }
        }
    }

    /// E2022: literal derleme zamanı aralığının (i128) dışında (#207).
    fn literal_overflow(&mut self, value: u128, span: Span) -> ConstValue {
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E2022,
                lstr!(en: "compile-time overflow"; tr: "derleme zamanı taşması"),
                LabeledSpan::primary(
                    span,
                    lstr!(
                        en: "the literal {value} does not fit in i128, the compile-time integer";
                        tr: "{value} literali derleme zamanı tam sayısı i128'e sığmıyor"
                    ),
                ),
                lstr!(
                    en: "use a literal below 2^127 in a constant expression";
                    tr: "sabit ifadesinde 2^127'den küçük bir literal kullanın"
                ),
            )
            .with_note(
                NoteKind::Reason,
                lstr!(
                    en: "compile-time overflow is an error, it does not wrap";
                    tr: "derleme zamanı taşma hatadır, sarmaz"
                ),
            ),
        );
        ConstValue::Error
    }

    /// `operand` işlenenin ifadesidir: `~`'nin genişliği onun tipinden.
    fn eval_unop(&mut self, op: UnOp, v: ConstValue, operand: Idx<Expr>, span: Span) -> ConstValue {
        use ConstValue::{Bool, Error, Int};
        match (op, v) {
            (_, Error) => Error,
            (UnOp::Neg, Int(a)) => match a.checked_neg() {
                Some(n) => Int(n),
                None => {
                    self.diagnostics.push(Diagnostic::error(
                        ErrorCode::E2022,
                        lstr!(en: "compile-time overflow"; tr: "derleme zamanı taşması"),
                        LabeledSpan::primary(
                            span,
                            lstr!(
                                en: "negation does not fit in i128";
                                tr: "negatifleme i128'e sığmıyor"
                            ),
                        ),
                        lstr!(en: "use a smaller value"; tr: "daha küçük bir değer kullanın"),
                    ));
                    Error
                }
            },
            (UnOp::BitNot, Int(a)) => self.eval_bit_not(a, operand, span),
            (UnOp::Not, Bool(b)) => Bool(!b),
            (UnOp::Not, Int(_)) => {
                self.type_mismatch(span, "bool");
                Error
            }
            _ => {
                self.type_mismatch(span, &lstr!(en: "numeric"; tr: "sayısal"));
                Error
            }
        }
    }

    // ═══ Genişliğe bağlı işlemler: `as` ve `~` (ADR-0167) ═════════════

    /// `v as ty`. Tamsayı hedefte `as uN`/`as bits<N>` 2^N modunda keser,
    /// `as iN` ikiye tümleyende sarar; genişletme değeri korur, işaretli
    /// değerin işaretsiz hedefi bit örüntüsünü (işaretle genişletilmiş)
    /// işaretsiz okur (type-inference §3.6, ADR-0115; SV'nin boyut
    /// dönüşümü). Tamsayı olmayan hedefte (bool, enum, struct) ve
    /// tamsayı olmayan değerde değer olduğu gibi kalır: dönüşümün
    /// geçerliliği tip denetiminin işidir (E2009).
    fn eval_cast(&mut self, v: ConstValue, ty: Idx<TypeRef>, span: Span) -> ConstValue {
        let ConstValue::Int(n) = v else {
            return v;
        };
        match self.int_type(ty) {
            IntType::Known { width, signed } => match wrap_to_width(n, width, signed) {
                Some(cut) => ConstValue::Int(cut),
                None => self.cast_overflow(n, width, span),
            },
            // Genişliği geçersiz hedef: tanısı tipin çözüldüğü yerde
            // (E2021/E2025); değer verilmez.
            IntType::Unknown => ConstValue::Error,
            IntType::NotInt => ConstValue::Int(n),
        }
    }

    /// `~a`, işlenenin tipinin genişliğinde (ADR-0167 Karar 3): `uN`,
    /// `bits<N>`, `uint<N>` için 2^N - 1 - a (SV'nin `~`'si); işaretli
    /// tipte ve soneksiz literalde -a - 1. Bileşik işlenenin (`~(K + 1)`:
    /// esnek tip, genişliği bağlama göre) tipini tip denetimi bildirir
    /// ([`Self::note_bit_not_operand`]); bildirilmemişse (üst düzey
    /// `const`'ın ilk değerlendirmesi) değer verilmez ve tanı yazılmaz.
    fn eval_bit_not(&mut self, a: i128, operand: Idx<Expr>, span: Span) -> ConstValue {
        match self.bit_not_in(operand) {
            Some(NotIn::Unsigned(width)) => match wrap_to_width(!a, width, false) {
                Some(v) => ConstValue::Int(v),
                None => self.wide_bit_not_overflow(width, span),
            },
            Some(NotIn::Signed) => ConstValue::Int(!a),
            None => ConstValue::Error,
        }
    }

    /// `~`'nin işleneninin tipi, kaynaktan okunabildiği kadar: soneksiz
    /// literal (literal tipi; -a - 1), sonekli literal, `const` adı
    /// (bildirilen tipi), dönüşüm (hedefi), `~` (işleneninin tipi). Başka
    /// işlenende tip denetiminin bildirdiği tip; o da yoksa `None`.
    fn bit_not_in(&mut self, operand: Idx<Expr>) -> Option<NotIn> {
        self.bit_not_in_source(operand)
            .or_else(|| self.operand_types.get(&operand).copied())
    }

    fn bit_not_in_source(&mut self, operand: Idx<Expr>) -> Option<NotIn> {
        match &self.ast.exprs[operand].kind {
            ExprKind::IntLit { suffix: None, .. } => Some(NotIn::Signed),
            ExprKind::IntLit {
                suffix: Some(s), ..
            } => Some(suffix_not_in(*s)),
            // `-x` işaretlidir (type-inference §3, tekli eksi: `iN` → `iN+1`,
            // literal → literal; `uN` reddedilir, `~` Trit'te E2003).
            ExprKind::Unary { op: UnOp::Neg, .. } => Some(NotIn::Signed),
            ExprKind::Unary {
                op: UnOp::BitNot,
                operand: inner,
            } => {
                let inner = *inner;
                self.bit_not_in(inner)
            }
            ExprKind::Cast { ty, .. } => {
                let ty = *ty;
                self.int_type(ty).not_in()
            }
            ExprKind::Path(_) => {
                let def = *self.res.resolutions.get(&operand)?;
                let item = *self.res.item_of_def.get(&def)?;
                let ItemKind::Const(c) = &self.ast.items_arena[item].kind else {
                    return None;
                };
                let ty = c.ty;
                self.int_type(ty).not_in()
            }
            // Tipi bağlama göre olan bileşik işlenen (`K + 1`, `if`) ve
            // tamsayı vermeyen ifade: genişlik buradan okunmaz.
            ExprKind::Unary { .. }
            | ExprKind::Binary { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Index { .. }
            | ExprKind::Range { .. }
            | ExprKind::PartSelect { .. }
            | ExprKind::Field { .. }
            | ExprKind::Call { .. }
            | ExprKind::If { .. }
            | ExprKind::Match { .. }
            | ExprKind::StructLit { .. }
            | ExprKind::ArrayLit(_)
            | ExprKind::TupleLit(_)
            | ExprKind::Concat(_)
            | ExprKind::Todo { .. }
            | ExprKind::Error => None,
        }
    }

    /// Tipin tamsayı genişliği ve işareti; takma ad zinciri açılır,
    /// `u65` gibi genişletilmiş ad tip denetimindeki gibi okunur.
    fn int_type(&mut self, ty: Idx<TypeRef>) -> IntType {
        let ty = volt_ast::alias::alias_chain_end(self.ast, ty).unwrap_or_else(|last| last);
        match &self.ast.types[ty].kind {
            // `u65` ve üstü ayrıştırıcıdan tek parçalı, argümansız Path
            // gelir (`parse_int_type`); başka Path bir tamsayı adı değildir.
            TypeRefKind::Path { path, .. } => match path.segments.as_slice() {
                [seg] => match widened_int_width(&seg.text) {
                    Some(Some((width, signed))) => IntType::Known { width, signed },
                    Some(None) => IntType::Unknown,
                    None => IntType::NotInt,
                },
                _ => IntType::NotInt,
            },
            TypeRefKind::UInt(n) => IntType::Known {
                width: u32::from(*n),
                signed: false,
            },
            TypeRefKind::SInt(n) => IntType::Known {
                width: u32::from(*n),
                signed: true,
            },
            TypeRefKind::Bits(e) | TypeRefKind::UIntN(e) | TypeRefKind::SIntN(e) => {
                let signed = matches!(self.ast.types[ty].kind, TypeRefKind::SIntN(_));
                let e = *e;
                if let ConstValue::Int(w) = self.const_eval(e) {
                    if (1..=i128::from(MAX_WIDTH)).contains(&w) {
                        return IntType::Known {
                            width: w as u32,
                            signed,
                        };
                    }
                }
                IntType::Unknown
            }
            TypeRefKind::Bool
            | TypeRefKind::Clock
            | TypeRefKind::Reset(_)
            | TypeRefKind::Trit
            | TypeRefKind::Array { .. }
            | TypeRefKind::Tuple(_)
            | TypeRefKind::Error => IntType::NotInt,
        }
    }

    /// E2022: negatif değerin 128 bit ya da daha geniş işaretsiz hedefe
    /// dönüşümü i128'e sığmaz (2^N + değer).
    fn cast_overflow(&mut self, value: i128, width: u32, span: Span) -> ConstValue {
        self.wide_overflow(
            span,
            lstr!(
                en: "{value} cast to an unsigned type of {width} bits does not fit in i128, the compile-time integer";
                tr: "{value}, {width} bitlik işaretsiz bir tipe dönüştürülünce derleme zamanı tam sayısı i128'e sığmıyor"
            ),
            lstr!(
                en: "cast to an unsigned type narrower than 128 bits, or cast a value that is not negative";
                tr: "128 bitten dar işaretsiz bir tipe dönüştürün ya da negatif olmayan bir değeri dönüştürün"
            ),
        )
    }

    /// E2022: 128 bit ya da daha geniş işaretsiz tipte `~` (2^N - 1 - a)
    /// i128'e sığmaz.
    fn wide_bit_not_overflow(&mut self, width: u32, span: Span) -> ConstValue {
        self.wide_overflow(
            span,
            lstr!(
                en: "~ in {width} bits gives a value that does not fit in i128, the compile-time integer";
                tr: "{width} bitte ~ derleme zamanı tam sayısı i128'e sığmayan bir değer verir"
            ),
            lstr!(
                en: "apply ~ to a constant of an unsigned type narrower than 128 bits";
                tr: "~'yi 128 bitten dar işaretsiz tipte bir sabite uygulayın"
            ),
        )
    }

    fn wide_overflow(&mut self, span: Span, label: String, help: String) -> ConstValue {
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E2022,
                lstr!(en: "compile-time overflow"; tr: "derleme zamanı taşması"),
                LabeledSpan::primary(span, label),
                help,
            )
            .with_note(
                NoteKind::Reason,
                lstr!(
                    en: "compile-time overflow is an error, it does not wrap";
                    tr: "derleme zamanı taşma hatadır, sarmaz"
                ),
            ),
        );
        ConstValue::Error
    }

    // ═══ Yerleşikler (§6) ═════════════════════════════════════════

    fn eval_builtin_call(
        &mut self,
        callee: Idx<Expr>,
        args: &[Idx<Expr>],
        span: Span,
    ) -> ConstValue {
        let Some(&def) = self.res.resolutions.get(&callee) else {
            self.error_not_constant(span, &lstr!(en: "this call"; tr: "bu çağrı"));
            return ConstValue::Error;
        };
        let DefKind::Builtin(builtin) = self.res.def_kind(def) else {
            self.error_not_constant(span, &lstr!(en: "function call"; tr: "fonksiyon çağrısı"));
            return ConstValue::Error;
        };

        match builtin {
            // clog2(n) — n'i temsil etmek için gereken bit sayısı.
            BuiltinKind::Clog2 => {
                if args.len() != 1 {
                    self.diagnostics.push(Diagnostic::error(
                        ErrorCode::E2021,
                        lstr!(
                            en: "clog2 expects one argument, {} given", args.len();
                            tr: "clog2 tek argüman bekler, {} verildi", args.len()
                        ),
                        LabeledSpan::primary(
                            span,
                            lstr!(en: "wrong number of arguments"; tr: "yanlış argüman sayısı"),
                        ),
                        lstr!(en: "call it as clog2(N)"; tr: "clog2(N) biçiminde çağırın"),
                    ));
                    return ConstValue::Error;
                }
                let ConstValue::Int(n) = self.const_eval(args[0]) else {
                    return ConstValue::Error;
                };
                if n <= 0 {
                    self.diagnostics.push(Diagnostic::error(
                        ErrorCode::E2021,
                        lstr!(
                            en: "clog2 expects a positive value, {n} given";
                            tr: "clog2 pozitif değer bekler, {n} verildi"
                        ),
                        LabeledSpan::primary(
                            span,
                            lstr!(en: "invalid argument"; tr: "geçersiz argüman"),
                        ),
                        lstr!(
                            en: "give clog2 a constant of 1 or greater";
                            tr: "clog2'ye 1 veya daha büyük bir sabit verin"
                        ),
                    ));
                    return ConstValue::Error;
                }
                // clog2(1)=0, clog2(2)=1, clog2(3)=2, clog2(8)=3.
                let bits = 128 - ((n as u128) - 1).leading_zeros();
                ConstValue::Int(if n == 1 { 0 } else { bits as i128 })
            }

            // Cast benzeri yerleşikler: değer değişmiyor, sadece tip.
            BuiltinKind::Zext | BuiltinKind::Sext | BuiltinKind::Trunc => {
                if args.len() != 1 {
                    self.error_not_constant(span, &lstr!(en: "this call"; tr: "bu çağrı"));
                    return ConstValue::Error;
                }
                self.const_eval(args[0])
            }

            // Donanım fonksiyonları derleme zamanı değerlendirilemez.
            BuiltinKind::Sync
            | BuiltinKind::Sync3
            | BuiltinKind::PopCount
            | BuiltinKind::Concat
            | BuiltinKind::Replicate
            | BuiltinKind::Prev => {
                self.error_not_constant(
                    span,
                    &lstr!(en: "hardware function"; tr: "donanım fonksiyonu"),
                );
                ConstValue::Error
            }
        }
    }

    // ═══ Hata yardımcıları ════════════════════════════════════════

    fn span_of(&self, expr: Idx<Expr>) -> Span {
        self.ast.exprs[expr].span
    }

    fn error_not_constant(&mut self, span: Span, what: &str) {
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E2021,
                lstr!(en: "expected a constant expression"; tr: "sabit ifade bekleniyor"),
                LabeledSpan::primary(
                    span,
                    lstr!(
                        en: "{what} (runtime value)";
                        tr: "{what} (çalışma zamanı değeri)"
                    ),
                ),
                lstr!(
                    en: "use const NAME : u32 = ...; or add a generic parameter: \
                         module Foo<const W: u32>";
                    tr: "const AD : u32 = ...; kullanın veya generic parametre ekleyin: \
                         module Foo<const W: u32>"
                ),
            )
            .with_note(
                NoteKind::Reason,
                lstr!(
                    en: "type widths must be known at compile time";
                    tr: "tip genişlikleri derleme zamanında bilinmeli"
                ),
            ),
        );
    }

    fn type_mismatch(&mut self, span: Span, expected: &str) {
        self.diagnostics.push(Diagnostic::error(
            ErrorCode::E2003,
            lstr!(
                en: "type mismatch: expected {expected}";
                tr: "tip uyumsuzluğu: {expected} bekleniyor"
            ),
            LabeledSpan::primary(span, lstr!(en: "mismatched operand"; tr: "uyumsuz işlenen")),
            lstr!(en: "check the operand types"; tr: "işlenen tiplerini kontrol edin"),
        ));
    }

    fn division_by_zero(&mut self, span: Span) {
        self.diagnostics.push(Diagnostic::error(
            ErrorCode::E2023,
            lstr!(en: "division by zero"; tr: "sıfıra bölme"),
            LabeledSpan::primary(
                span,
                lstr!(en: "divisor is 0 at compile time"; tr: "bölen derleme zamanında 0"),
            ),
            lstr!(
                en: "make the divisor a nonzero constant";
                tr: "böleni sıfırdan farklı bir sabit yapın"
            ),
        ));
    }

    /// Sabit değerlendirmenin kaydıramayacağı miktar (128 ve üstü): 128
    /// bitlik tamsayıyla hesaplar, miktarı 0..127'dir. Kod E2024 kalır;
    /// metin nedeni söyler (#542, ADR-0125). Sonuç bilindiğinde (`>>`: 0,
    /// negatif değerde -1, ADR-0120; `0 << n`: 0) help onu kaydırmanın
    /// yerine yazdırır: `const C : u8 = 5 >> 200` için `const C : u8 = 0`.
    /// Sıfır olmayan değerin `<<`'si 128 bite sığmaz. Negatif miktar buraya
    /// gelmez: `negative_shift_amount` (#491).
    fn shift_overflow(&mut self, op: BinOp, value: i128, amount: i128, span: Span) {
        let result = if op == BinOp::Shr {
            Some(if value < 0 { -1 } else { 0 })
        } else {
            (value == 0).then_some(0)
        };
        let (reason, help) = match result {
            Some(r) => (
                lstr!(en: "constant evaluation computes with 128-bit integers; the result of this shift would be {r}";
                      tr: "sabit değerlendirme 128 bitlik tamsayılarla hesaplar; bu kaydırmanın sonucu {r} olurdu"),
                lstr!(en: "write the result in place of the shift: {r}";
                      tr: "kaydırmanın yerine sonucunu yazın: {r}"),
            ),
            None => (
                lstr!(en: "constant evaluation computes with 128-bit integers; the result of this shift does not fit in 128 bits";
                      tr: "sabit değerlendirme 128 bitlik tamsayılarla hesaplar; bu kaydırmanın sonucu 128 bite sığmaz"),
                lstr!(en: "use a shift amount from 0 to 127";
                      tr: "0 ile 127 arasında bir kaydırma miktarı kullanın"),
            ),
        };
        self.diagnostics.push(
            Diagnostic::error(
                ErrorCode::E2024,
                lstr!(
                    en: "invalid shift amount: {amount}";
                    tr: "geçersiz kaydırma miktarı: {amount}"
                ),
                LabeledSpan::primary(
                    span,
                    lstr!(
                        en: "constant evaluation takes a shift amount from 0 to 127";
                        tr: "sabit değerlendirme 0 ile 127 arasında bir kaydırma miktarı alır"
                    ),
                ),
                help,
            )
            .with_note(NoteKind::Reason, reason),
        );
    }

    /// Tip denetimi bir kaydırmanın miktarını reddettiyse (işaretli tip,
    /// E2003; ADR-0149 Karar 1) sabit değerlendirmenin aynı kaydırmaya
    /// verdiği E2024 geri alınır: tek hataya tek tanı (#542; ADR-0149 Karar
    /// 6'nın sırası). Üst düzey `const` bildirimi tip denetiminden önce
    /// değerlendirilir; negatif miktarın E2024'ü miktarın (`amount`), 128
    /// ve üstünün E2024'ü kaydırmanın (`shift`) üstündedir.
    pub(crate) fn withdraw_shift_amount_error(&mut self, shift: Span, amount: Span) {
        self.diagnostics
            .retain(|d| !(d.code == ErrorCode::E2024 && (at(d, shift) || at(d, amount))));
    }

    /// Sabit değerlendirmenin bu kaydırmaya E2024 verip vermediği (128 ve
    /// üstü miktar, [`Self::shift_overflow`]): verdiyse miktar reddedilmiştir
    /// ve tip denetimi W2013'ü ayrıca vermez (#542; ADR-0149 Karar 2).
    /// `def` E2010 aldı (değeri tipine sığmıyor; ADR-0167 Karar 1, #214):
    /// değeri sonraki denetimlere verilmez, değeri bilinmeyen sabit gibi
    /// davranır (tek hataya tek tanı, bakımcı kuralı). Başlangıç değeri
    /// tutulan bir sabiti anan sabitin değeri de verilmez. Önbellekteki
    /// değerleri silinir; tip denetiminden önce bu değerlerin üstüne
    /// verilmiş tanılar ([`WITHHELD_VALUE_CODES`]: başka bir sabitteki
    /// E2024, tip konumundaki E2025/E2026) geri alınır.
    pub(crate) fn withhold(&mut self, def: DefId) {
        if !self.withheld.insert(def) {
            return;
        }
        let mut inits: Vec<(DefId, Idx<Expr>)> =
            self.res.const_inits.iter().map(|(&d, &e)| (d, e)).collect();
        inits.sort_by_key(|&(d, _)| d.0);
        loop {
            let reached: Vec<DefId> = inits
                .iter()
                .filter(|&&(d, init)| !self.withheld.contains(&d) && self.reads_withheld(init))
                .map(|&(d, _)| d)
                .collect();
            if reached.is_empty() {
                break;
            }
            self.withheld.extend(reached);
        }
        for &d in &self.withheld {
            self.def_cache.insert(d, ConstValue::Error);
        }
        let stale: Vec<Idx<Expr>> = self
            .expr_cache
            .keys()
            .copied()
            .filter(|&e| self.reads_withheld(e))
            .collect();
        for e in stale {
            self.expr_cache.remove(&e);
        }
        let diagnostics = std::mem::take(&mut self.diagnostics);
        self.diagnostics = diagnostics
            .into_iter()
            .filter(|d| !self.on_withheld_value(d))
            .collect();
    }

    /// `root` değeri tutulan bir sabitin adını anıyor mu
    /// ([`Self::withhold`]). Değeri bu yüzden bilinmeyen ifadeye "sabit
    /// değil" tanısı verilmez.
    pub(crate) fn reads_withheld(&self, root: Idx<Expr>) -> bool {
        let mut reads = false;
        volt_ast::visit::walk_expr(self.ast, root, |e| {
            if matches!(self.ast.exprs[e].kind, ExprKind::Path(_)) {
                reads |= self
                    .res
                    .resolutions
                    .get(&e)
                    .is_some_and(|d| self.withheld.contains(d));
            }
        });
        reads
    }

    /// Tanı değere dayanıyor ve birincil konumu değeri tutulan bir sabiti
    /// anan bir ifade.
    fn on_withheld_value(&self, d: &Diagnostic) -> bool {
        if !WITHHELD_VALUE_CODES.contains(&d.code) {
            return false;
        }
        let Some(span) = d.primary_span().map(|s| s.span) else {
            return false;
        };
        self.ast
            .exprs
            .iter_idx()
            .any(|(e, expr)| expr.span == span && self.reads_withheld(e))
    }

    pub(crate) fn rejected_shift(&self, shift: Span) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.code == ErrorCode::E2024 && at(d, shift))
    }

    /// `root`'ta, işleneni sabit bir tamsayı olan ama tipi bilinmeyen bir
    /// `~` (ADR-0167 Karar 3): değeri işlenenin tipinin genişliğine bağlıdır
    /// ve verilmez. Enum varyantının değeri tip denetiminden önce
    /// hesaplanır; E2021 bu durumda "sabit değil" yerine nedeni söyler
    /// (#542). Dönen değer o `~`'nin işlenenidir.
    pub(crate) fn bit_not_without_operand_type(&mut self, root: Idx<Expr>) -> Option<Idx<Expr>> {
        let ast = self.ast;
        let mut operands = Vec::new();
        volt_ast::visit::walk_expr(ast, root, |e| {
            if let ExprKind::Unary {
                op: UnOp::BitNot,
                operand,
            } = ast.exprs[e].kind
            {
                operands.push(operand);
            }
        });
        operands.into_iter().find(|&operand| {
            if self.bit_not_in(operand).is_some() {
                return false;
            }
            let before = self.diagnostics.len();
            let value = self.const_eval(operand);
            self.diagnostics.truncate(before);
            matches!(value, ConstValue::Int(_))
        })
    }
}

/// Değeri derleme zamanında bilinen negatif kaydırma miktarının E2024'ü
/// (ADR-0149 Karar 6). Tanının tek kaynağı: tip denetimi ifadedeki
/// miktarı (`reject_shift_amount`), sabit değerlendirme üst düzey bir
/// `const` bildirimindeki miktarı bununla bildirir; iki yol aynı metni
/// verir (#491). Etiket miktarın (`amount`) üstündedir; yardım negatif
/// olmayan bir miktarı ya da öteki yönün işlecini gösterir (`x >> -1` için
/// `x << 1`).
pub(crate) fn negative_shift_amount(op: BinOp, value: i128, amount: Span) -> Diagnostic {
    let sym = op.symbol();
    let other = if op == BinOp::Shl { ">>" } else { "<<" };
    let abs = value.unsigned_abs();
    Diagnostic::error(
        ErrorCode::E2024,
        lstr!(en: "invalid shift amount: {value}"; tr: "geçersiz kaydırma miktarı: {value}"),
        LabeledSpan::primary(
            amount,
            lstr!(en: "this amount is {value} at compile time"; tr: "bu miktar derleme zamanında {value}"),
        ),
        lstr!(en: "write a non-negative amount, or the other shift operator for the other direction (x {other} {abs} for x {sym} {value})";
              tr: "negatif olmayan bir miktar yazın ya da öteki yön için öteki kaydırma işlecini kullanın (x {sym} {value} için x {other} {abs})"),
    )
    .with_note(
        NoteKind::Reason,
        lstr!(en: "SystemVerilog reads a shift amount as an unsigned number, so a negative amount shifts by a large amount";
              tr: "SystemVerilog kaydırma miktarını işaretsiz bir sayı olarak okur; bu yüzden negatif bir miktar büyük bir miktar kadar kaydırır"),
    )
}

/// Tanının birincil konumu `span` mı.
/// Sabit değerlendirmenin bir değere dayanan tanıları: taşma, sıfıra
/// bölme, kaydırma miktarı, genişlik, dizi boyutu, sabit dizi indeksi.
/// Değeri tutulan sabitten gelen bir değere verilmişlerse geri alınırlar
/// ([`ConstEvaluator::withhold`]). Tip ve döngü tanıları (E2003, E2020,
/// E2021) değere dayanmaz, kalır.
const WITHHELD_VALUE_CODES: [ErrorCode; 6] = [
    ErrorCode::E2022,
    ErrorCode::E2023,
    ErrorCode::E2024,
    ErrorCode::E2025,
    ErrorCode::E2026,
    ErrorCode::E2029,
];

fn at(d: &Diagnostic, span: Span) -> bool {
    d.primary_span().is_some_and(|s| s.span == span)
}

fn describe_def_kind(kind: DefKind) -> String {
    match kind {
        DefKind::Port { .. } => lstr!(en: "this is a port"; tr: "bu bir port"),
        DefKind::Register => lstr!(en: "this is a register"; tr: "bu bir register"),
        DefKind::Wire => lstr!(en: "this is a wire"; tr: "bu bir wire"),
        DefKind::LocalBinding => lstr!(en: "this is a let binding"; tr: "bu bir let bağlaması"),
        DefKind::Instance => lstr!(en: "this is a module instance"; tr: "bu bir modül örneği"),
        DefKind::Module => lstr!(en: "this is a module"; tr: "bu bir modül"),
        DefKind::Function => lstr!(en: "this is a function"; tr: "bu bir fonksiyon"),
        DefKind::Builtin(_) => {
            lstr!(en: "this is a builtin function"; tr: "bu bir yerleşik fonksiyon")
        }
        DefKind::GenericParam => {
            lstr!(en: "this is a generic parameter"; tr: "bu bir generic parametre")
        }
        // Özel anlatımı olmayan tanımlar genel metne düşer.
        DefKind::Domain
        | DefKind::Struct
        | DefKind::Enum
        | DefKind::EnumVariant { .. }
        | DefKind::Const
        | DefKind::TypeAlias
        | DefKind::ExternModule
        | DefKind::LoopVar
        | DefKind::PatternBinding
        | DefKind::DomainParam
        | DefKind::Import
        | DefKind::Error => lstr!(en: "this expression"; tr: "bu ifade"),
    }
}

/// Tipin tamsayı olarak okunuşu (`as` ve `~` için).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IntType {
    Known {
        width: u32,
        signed: bool,
    },
    /// Genişlik ifadesi geçerli bir genişliğe değerlendirilemiyor.
    Unknown,
    /// Tamsayı olmayan tip (bool, enum, struct, Trit, ...).
    NotInt,
}

impl IntType {
    fn not_in(self) -> Option<NotIn> {
        match self {
            IntType::Known {
                width,
                signed: false,
            } => Some(NotIn::Unsigned(width)),
            IntType::Known { signed: true, .. } => Some(NotIn::Signed),
            IntType::Unknown | IntType::NotInt => None,
        }
    }
}

/// `~`'nin uygulandığı tip: işaretsiz N bit ya da işaretli (ve literal).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NotIn {
    Unsigned(u32),
    Signed,
}

fn suffix_not_in(s: IntSuffix) -> NotIn {
    match s {
        IntSuffix::U8 => NotIn::Unsigned(8),
        IntSuffix::U16 => NotIn::Unsigned(16),
        IntSuffix::U32 => NotIn::Unsigned(32),
        IntSuffix::U64 => NotIn::Unsigned(64),
        IntSuffix::I8 | IntSuffix::I16 | IntSuffix::I32 | IntSuffix::I64 => NotIn::Signed,
    }
}

/// `n`'in `width` bitlik tamsayı tipindeki değeri: ikiye tümleyen
/// örüntüsünün alt `width` biti, işaretsizde 0..2^N - 1, işaretlide
/// -2^(N-1)..2^(N-1) - 1. 128 bit ve üstünde işaretli tip her i128'i,
/// işaretsiz tip negatif olmayanı olduğu gibi tutar; negatif değerin
/// işaretsiz karşılığı (2^N + n) i128'e sığmaz: `None`.
fn wrap_to_width(n: i128, width: u32, signed: bool) -> Option<i128> {
    if width >= 128 {
        return (signed || n >= 0).then_some(n);
    }
    let low = (n as u128) & ((1u128 << width) - 1);
    if signed {
        let unused = 128 - width;
        Some(((low << unused) as i128) >> unused)
    } else {
        Some(low as i128)
    }
}

/// `value`'nun (ikiye tümleyen örüntüsü, işaretle genişlemiş) `low`
/// bitinden başlayan `width` biti, işaretsiz: `(value >> low) & (2^width -
/// 1)` (ADR-0167 Karar 6). Negatif alt bit ya da 1'den küçük genişlik
/// geçersizdir; 128 bitlik ve üst biti 1 olan sonuç i128'e sığmaz: `None`.
fn select_bits(value: i128, low: i128, width: i128) -> Option<i128> {
    if low < 0 || width < 1 {
        return None;
    }
    // 127'den yukarıdaki bitler işaret bitinin kopyasıdır.
    let shifted = value >> low.min(127);
    let mask = if width >= 128 {
        u128::MAX
    } else {
        (1u128 << width) - 1
    };
    i128::try_from(shifted as u128 & mask).ok()
}
