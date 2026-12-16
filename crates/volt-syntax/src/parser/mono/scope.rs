//! Ayrıştırıcı katmanının kapsam zinciri (name-resolution.md §2, §4, §6;
//! ADR-0081 eki "Ayrıştırıcının ikamesi kapsam zincirinden geçer", #130).
//!
//! Generic monomorfizasyonu (ADR-0041) ve modül düzeyi `for` açılımı
//! (ADR-0056) ad çözümünden (HIR) önce koşar ve gövdedeki adları
//! değiştirir: generic parametre ile döngü değişkeni literale, döngü
//! gövdesinin `let`'i yineleme sonekli ada. Hangi yolun değişeceğine bu
//! zincir karar verir; tek parçalı her ad [`Scopes::resolve`]'dan geçer.
//! Sıra şartnamenin ve HIR çözücüsünün (`volt-hir/src/resolve`) sırasıdır,
//! üreticinin `Emitter::resolve`'u da aynı sırayı izler:
//!
//! 1. içten dışa kapsamlar: blok (`on`/`comb`/`if`/`else`/kol gövdesi),
//!    döngü değişkeni, `match` kolu, modül, kök;
//! 2. kapsam içinde bildirim noktasından sonrası görünür (§4, ADR-0083
//!    Karar 8); aynı kapsamda ikinci bildirim bağlanmaz (E1003 çözücünün);
//! 3. görünür bağ yoksa ad, içinde bulunulan sıralı gövdede DAHA AŞAĞIDA
//!    bildirilmiş olabilir (`pending`): çözücü orada E1002 verir, bu
//!    yüzden açılım adı yine yineleme adına çevirir ki E1002 o ada düşsün.
//!
//! Zincir aynı zamanda gölgelemeyi bilir: bir bildirim dış kapsamdaki bir
//! adı örttüğünde [`Scopes::declare`] örtülen bağı döndürür. Çözücü
//! (HIR) gölgelemenin iki ucunu da gördüğünde W1002'yi kendisi verir;
//! uçlardan biri açılımda kaybolursa (döngü değişkeni, yeniden adlanan
//! gövde `let`'i) W1002'yi açılım verir ([`shadowing_warning`]).
//!
//! Aynı zincir ayrıştırıcının ad eşleyen öteki adımlarında da kullanılır
//! (#136, #137, #138; ADR-0081 eki "Ayrıştırıcının öteki adımları da
//! kapsam zincirinden geçer"): bundle düzleştirmesi, çift yönlü port
//! açılımı, `@mmio` tutamacı, pipeline aşama değerleri ve otomatik
//! kontrat çıkarımı gövdeyi gezerken blok `let`'ini ve döngü değişkenini
//! [`Scopes::declare_local`] ile bildirir, bir tabanı yeniden yazmadan
//! önce [`Scopes::is_local`] ile sorar; ayrıştırıcının sabit
//! değerlendirmesi kök const'u yalnız [`Scopes::bound_above_root`] yanlışsa
//! kabul eder.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use volt_ast::local_names::written_name;
use volt_ast::visibility::{item_name, RootFilter};
use volt_ast::{Idx, Item, ItemKind, Name, SourceFile};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};
use volt_span::{FileId, Span};

/// Const generic argümanın değeri: işaret ve büyüklük. Büyüklük 2^128 -
/// 1'e kadar çıkar (#207), değer negatif olabilir (#471: `M<-1>`). Sıfırın
/// işareti yoktur: `-0` ile `0` aynı değerdir, aynı monomorfu adlandırır
/// ([`ArgValue::of_i128`] sıfırı pozitif yazar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ArgValue {
    pub neg: bool,
    pub mag: u128,
}

impl ArgValue {
    pub(crate) fn new(neg: bool, mag: u128) -> ArgValue {
        ArgValue { neg, mag }
    }

    pub(crate) fn of_i128(v: i128) -> ArgValue {
        ArgValue::new(v < 0, v.unsigned_abs())
    }

    /// Monomorf adındaki parçası (sv-mapping.md): ondalık büyüklük,
    /// negatifse önünde `n` (`-1` → `n1`); `-` bir SV adında olamaz.
    pub(crate) fn mangled(self) -> String {
        if self.neg {
            format!("n{}", self.mag)
        } else {
            self.mag.to_string()
        }
    }
}

impl std::fmt::Display for ArgValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.neg {
            write!(f, "-{}", self.mag)
        } else {
            write!(f, "{}", self.mag)
        }
    }
}

/// Tek parçalı bir adın ayrıştırıcı katmanındaki bağı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Binding {
    /// Const generic parametre (ADR-0041): yolu literal olur (negatif
    /// değerde `-literal`). Desende değer desenidir (§5.1).
    Generic(ArgValue),
    /// Açılan modül düzeyi `for`'un değişkeni (ADR-0056): yolu literal
    /// olur. Desende E1015 (§5.1, döngü değişkeni sabit değildir).
    LoopVar(i128),
    /// Açılan `for` gövdesinin `let`'i: yolu yineleme sonekli ad olur.
    Renamed(String),
    /// Klonlanan ağacın içinde bildirilmiş ad (blok `let`'i, `comb` içi
    /// döngü değişkeni, desen bağı, iç içe modül düzeyi `for`'un
    /// değişkeni): dokunulmaz. `loop_var`: desende E1015 gerektiren bir
    /// döngü değişkeni mi.
    Inner { loop_var: bool },
    /// Klonun dışında bildirilmiş ad (kök öğe, port, modül sinyali,
    /// klonlanmış modülün generic parametresi): dokunulmaz, çözücü bağlar.
    Outer,
}

/// Bir bildirim: bağı, kaynaktaki adın span'i ve çözücünün (HIR) bu
/// bildirimi görüp görmediği. Görmediği bildirimler açılımda kaybolur:
/// modül düzeyi `for`'un değişkeni ve yeniden adlanan gövde `let`'i.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub binding: Binding,
    pub span: Span,
    pub resolver_sees: bool,
}

#[derive(Debug, Default)]
struct Frame {
    names: HashMap<String, Entry>,
    /// Bu kapsamın sıralı gövdesinde daha aşağıda bildirilecek adlar.
    pending: HashMap<String, Entry>,
}

#[cfg(test)]
thread_local! {
    /// Bu iş parçacığında kopyalanan kapsam girdileri (#446, yalnız test
    /// derlemesinde): her [`Frame`] kopyası `names` ve `pending`
    /// girdilerinin sayısı kadar artırır. Kapsam zincirinin maliyetini süre
    /// ölçmeden sayar.
    static ENTRIES_COPIED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Bu iş parçacığında şimdiye kadar kopyalanan kapsam girdisi sayısı
/// (#446). Ayrıştırmadan önceki ve sonraki değerin farkı o ayrıştırmanın
/// kopyaladığı girdilerdir.
#[cfg(test)]
pub(crate) fn entries_copied() -> usize {
    ENTRIES_COPIED.with(std::cell::Cell::get)
}

#[cfg(test)]
thread_local! {
    /// Bu iş parçacığında kök kapsam kurulurken bakılan öğeler (#691, yalnız
    /// test derlemesinde): [`root_frame`] birimin her öğesi için bir artırır.
    static ROOT_ITEMS_SCANNED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Bu iş parçacığında şimdiye kadar kök kapsam kurulurken bakılan öğe
/// sayısı (#691). Ayrıştırmadan önceki ve sonraki değerin farkı o
/// ayrıştırmanın kök kapsamlara harcadığı iştir.
#[cfg(test)]
pub(crate) fn root_items_scanned() -> usize {
    ROOT_ITEMS_SCANNED.with(std::cell::Cell::get)
}

impl Clone for Frame {
    fn clone(&self) -> Self {
        #[cfg(test)]
        ENTRIES_COPIED.with(|c| c.set(c.get() + self.names.len() + self.pending.len()));
        Frame {
            names: self.names.clone(),
            pending: self.pending.clone(),
        }
    }
}

/// İçten dışa kapsam yığını.
///
/// Kapsamlar paylaşılır (#446): zincirin kopyası kapsamları değil, onlara
/// sayaçlı işaretçileri kopyalar; bir kapsam yalnız paylaşılırken yazılınca
/// kopyalanır (`Rc::make_mut`). Modül düzeyi `for` her yinelemede zinciri
/// kopyalar ve modül kapsamı önceki döngülerin açtığı her adı taşır; kapsam
/// kopyası n `let` açan döngüden sonraki n yinelemeli döngüyü n² yapıyordu.
/// Kopyanın yazılan kapsamı aslınkinden ayrılır: değer kopyasıyla aynı.
#[derive(Debug, Clone, Default)]
pub(crate) struct Scopes {
    frames: Vec<Rc<Frame>>,
}

/// Bir desugar geçişinin kök kapsamları (#691): dosya → o dosyadan görünen
/// kök öğelerin kapsamı. Kök kapsam dosyaya bağlıdır, modüle değil; bir
/// geçiş her modül için zincir kurar ([`Scopes::module`]) ve kökü her
/// seferinde yeniden kurmak M modüllü birimde M² öğeye bakıyordu (625
/// modüllü benchmark girdisinde ayrıştırmanın 100 ms'si). Geçiş kökü dosya
/// başına bir kez kurar; zincirler onu paylaşır (`Rc`), yazmazlar: her
/// bildirim kökün üstündeki kapsamlara gider.
///
/// Bir geçiş boyunca geçerlidir: kök, `SourceFile::items` listesinden ve
/// dosya kapsamlarından kurulur ve geçişler (`@mmio`, monomorfizasyon ile
/// `for` açılımı, bundle, çift yönlü port, otomatik kontrat) çalışırken
/// listeyi ve öğe adlarını değiştirmez. Monomorfizasyon listeyi geçişin
/// sonunda yeniler; bu yüzden her geçiş kendi `Roots`'unu açar.
#[derive(Debug, Default)]
pub(crate) struct Roots {
    frames: RefCell<HashMap<FileId, Rc<Frame>>>,
}

impl Roots {
    /// `file` dosyasının kök kapsamı; geçişte ilk istendiğinde kurulur.
    fn frame(&self, ast: &SourceFile, file: FileId) -> Rc<Frame> {
        Rc::clone(
            self.frames
                .borrow_mut()
                .entry(file)
                .or_insert_with(|| Rc::new(root_frame(ast, file))),
        )
    }
}

/// `file` dosyasından görünen kök öğeler (§3.3, #139): kendi dosyasının
/// öğeleri ve `use` ile getirilenler (takma adlılar yerel adlarıyla). Başka
/// dosyanın getirilmemiş öğesi kökte yoktur: onu ne gölgeleme (W1002) ne de
/// sabit değerlendirmesi görür.
fn root_frame(ast: &SourceFile, file: FileId) -> Frame {
    let mut root = Frame::default();
    // Aynı adın ilk bildirimi bağlı kalır ([`Scopes::declare`] gibi).
    let mut declare = |name: &Name| {
        root.names.entry(name.text.clone()).or_insert(Entry {
            binding: Binding::Outer,
            span: name.span,
            resolver_sees: true,
        });
    };
    let filter = RootFilter::new(ast.file_scopes.as_ref());
    for &i in &ast.items {
        #[cfg(test)]
        ROOT_ITEMS_SCANNED.with(|c| c.set(c.get() + 1));
        let it = &ast.items_arena[i];
        let Some(name) = item_name(&it.kind) else {
            continue;
        };
        if filter.sees(file, &name.text, it.span.file) {
            declare(name);
        }
    }
    let imported = ast.file_scopes.as_ref().and_then(|s| s.get(&file));
    for (local, (_, item, name)) in imported.map(|s| &s.origin).into_iter().flatten() {
        if local != item {
            declare(name);
        }
    }
    root
}

impl Scopes {
    /// Bir modül gövdesinin kapsam zinciri: kök kapsam ve modül kapsamı
    /// (monomorfun generic parametreleri, portlar). Modül gövdesinin
    /// bildirimlerini gezen geçit sırayla ekler (§4, §5).
    ///
    /// Kök kapsam modülün dosyasından görünen öğelerdir ([`root_frame`]);
    /// geçişin `roots`'undan alınır, zincirler arasında paylaşılır (#691).
    pub(crate) fn module(ast: &SourceFile, item: Idx<Item>, roots: &Roots) -> Scopes {
        let file = ast.items_arena[item].span.file;
        let mut chain = Scopes {
            frames: vec![roots.frame(ast, file)],
        };
        chain.push();
        if let ItemKind::Module(m) = &ast.items_arena[item].kind {
            if let Some(params) = ast.generate.mono_generics.get(&m.name.span) {
                for p in params {
                    chain.declare_outer(p);
                }
            }
            for p in &m.ports {
                chain.declare_outer(&p.name);
            }
        }
        chain
    }

    /// Çözücünün de gördüğü bir bildirim (öğe, port, modül sinyali).
    pub(crate) fn declare_outer(&mut self, name: &Name) {
        self.declare(
            &name.text,
            Entry {
                binding: Binding::Outer,
                span: name.span,
                resolver_sees: true,
            },
        );
    }

    /// Açılımda kaybolan modül kapsamı adı: bundle portu (düz portlara
    /// açılır) ya da `@mmio` tutamacı `regs`. Çözücü onu görmez; onu
    /// gölgeleyen yerelin W1002'sini gezen geçit verir.
    pub(crate) fn declare_vanishing(&mut self, name: &Name) {
        self.declare(
            &name.text,
            Entry {
                binding: Binding::Outer,
                span: name.span,
                resolver_sees: false,
            },
        );
    }

    /// Gezilen gövdenin yereli: blok `let`'i ya da döngü değişkeni. Dönüş:
    /// örttüğü dış bağ (gölgeleme, §6).
    pub(crate) fn declare_local(&mut self, name: &Name, loop_var: bool) -> Option<Entry> {
        self.declare(
            &name.text,
            Entry {
                binding: Binding::Inner { loop_var },
                span: name.span,
                resolver_sees: true,
            },
        )
    }

    /// Ad, gezilen gövdenin bir yereline (blok `let`'i, döngü değişkeni)
    /// mı bağlı? Öyleyse dıştaki port, tutamaç ya da aşama değeri
    /// gölgelenmiştir ve kullanım yeniden yazılmaz (§2, §6).
    pub(crate) fn is_local(&self, name: &str) -> bool {
        matches!(
            self.resolve(name).map(|e| &e.binding),
            Some(Binding::Inner { .. })
        )
    }

    pub(crate) fn push(&mut self) {
        self.frames.push(Rc::default());
    }

    pub(crate) fn pop(&mut self) {
        self.frames.pop();
    }

    /// En içteki kapsamın sıralı gövdesinde ileride bildirilecek ad.
    pub(crate) fn expect(&mut self, name: &str, entry: Entry) {
        if let Some(top) = self.frames.last_mut() {
            Rc::make_mut(top)
                .pending
                .entry(name.to_string())
                .or_insert(entry);
        }
    }

    /// Adı en içteki kapsama bağlar. Aynı kapsamda zaten varsa bağlamaz
    /// (çözücünün E1003'ü; ilk bildirim bağlı kalır, çözücüde de öyle).
    /// Dönüş: bildirimin örttüğü dış bağ (gölgeleme, §6).
    pub(crate) fn declare(&mut self, name: &str, entry: Entry) -> Option<Entry> {
        let shadowed = self.lookup_outer(name).cloned();
        let top = Rc::make_mut(self.frames.last_mut()?);
        top.pending.remove(name);
        if top.names.contains_key(name) {
            return None;
        }
        top.names.insert(name.to_string(), entry);
        shadowed
    }

    /// Adın bağı: önce görünür bildirimler içten dışa, yoksa sıralı
    /// gövdede ileride bildirilecek olan (çözücüde E1002).
    pub(crate) fn resolve(&self, name: &str) -> Option<&Entry> {
        self.frames
            .iter()
            .rev()
            .find_map(|f| f.names.get(name))
            .or_else(|| self.frames.iter().rev().find_map(|f| f.pending.get(name)))
    }

    /// Ad kök kapsamın (en dıştaki kapsam) içinde bir bildirime bağlı mı?
    /// Öyleyse kök const'u gölgeler: parser katmanının sabit
    /// değerlendirmesi onu const saymaz.
    pub(crate) fn bound_above_root(&self, name: &str) -> bool {
        self.frames
            .iter()
            .skip(1)
            .any(|f| f.names.contains_key(name))
    }

    /// En içteki kapsamın dışında görünür bildirim.
    ///
    /// Adı iç ada çevrilmiş yerel (`volt_ast::local_names`) yazılan adın
    /// dış bildirimini gölgeler.
    fn lookup_outer(&self, name: &str) -> Option<&Entry> {
        let n = self.frames.len();
        let outer = &self.frames[..n.saturating_sub(1)];
        let find = |name: &str| outer.iter().rev().find_map(|f| f.names.get(name));
        find(name).or_else(|| match written_name(name) {
            written if written == name => None,
            written => find(written),
        })
    }
}

/// W1002 — iç kapsamdaki bildirim dış kapsamdaki aynı adı gölgeliyor
/// (name-resolution.md §6). Çözücü (HIR) ile açılım aynı metni kullanır.
pub fn shadowing_warning(name: &str, span: Span, outer: Span) -> Diagnostic {
    let shown = written_name(name);
    let mut d = Diagnostic::warning(
        ErrorCode::W1002,
        lstr!(en: "'{}' shadows a definition in an outer scope", shown;
              tr: "'{}' dış kapsamdaki tanımı gölgeliyor", shown),
        LabeledSpan::primary(
            span,
            lstr!(en: "inner definition here"; tr: "iç tanım burada"),
        ),
        lstr!(en: "use a different name to avoid confusion";
              tr: "karışıklığı önlemek için farklı bir isim kullanın"),
    );
    if outer.file.0 != u32::MAX {
        d = d.with_secondary(
            outer,
            lstr!(en: "shadowed definition here"; tr: "gölgelenen tanım burada"),
        );
    }
    d
}

/// E1003 — aynı kapsamda ikinci bildirim (name-resolution.md §6). Çözücü
/// (HIR) ile açılım aynı metni kullanır: bundle portu ve `@mmio` tutamacı
/// açılımda kaybolur, çözücü ikinci bildirimi onlarla karşılaştıramaz
/// (#155).
pub fn duplicate_definition(shown: &str, second: Span, previous: Span) -> Diagnostic {
    Diagnostic::error(
        ErrorCode::E1003,
        lstr!(en: "'{}' is already defined in this scope", shown;
              tr: "'{}' bu kapsamda zaten tanımlı", shown),
        LabeledSpan::primary(
            second,
            lstr!(en: "second definition here"; tr: "ikinci tanım burada"),
        ),
        lstr!(en: "use a different name — two signals cannot share the same name in hardware";
              tr: "farklı bir isim kullanın — donanımda iki sinyal aynı adı taşıyamaz"),
    )
    .with_secondary(
        previous,
        lstr!(en: "previous definition here"; tr: "önceki tanım burada"),
    )
}

/// E1015 — desendeki ad modül düzeyi `for`'un döngü değişkeni (§5.1).
/// Çözücü döngü değişkenini görmez (açılım onu literale çevirir), bu
/// yüzden tanıyı açılım verir; metin çözücünün E1015'iyle aynıdır.
pub(crate) fn loop_var_pattern_error(name: &str, span: Span, decl: Span) -> Diagnostic {
    let text = written_name(name);
    Diagnostic::error(
        ErrorCode::E1015,
        lstr!(en: "'{text}' in a pattern must be a constant, but it is a loop variable";
              tr: "desendeki '{text}' bir sabit olmalı, ama döngü değişkeni"),
        LabeledSpan::primary(
            span,
            lstr!(en: "a pattern compares with a constant value";
                  tr: "desen sabit bir değerle karşılaştırır"),
        ),
        lstr!(en: "compare explicitly: 'if <value> == {text} {{ ... }}'; or match a 'const' / a literal";
              tr: "açıkça karşılaştırın: 'if <değer> == {text} {{ ... }}'; ya da bir 'const' / literal ile eşleyin"),
    )
    .with_note(
        NoteKind::Note,
        lstr!(en: "Volt has no binding patterns: a name in a pattern is a value, never a new variable";
              tr: "Volt'ta bağlama deseni yok: desendeki ad bir değerdir, asla yeni bir değişken değil"),
    )
    .with_secondary(
        decl,
        lstr!(en: "'{text}' is declared here"; tr: "'{text}' burada bildiriliyor"),
    )
}

/// Sabit konumundaki ifadede (modül düzeyi `for` sınırı, bundle dizisi
/// uzunluğu ya da indeksi) birimin başka bir dosyasında bildirilmiş ama
/// buradan görünmeyen ilk yalın ad: zincirde (yerel, port, modül
/// bildirimi, ileride bildirilecek ad, modülün dosyasından görünen kök
/// öğe) bağı yok. Ayrıştırıcı bu konumları açarken adı yok eder; çözücü
/// onu göremeyeceğinden E1001'i (name-resolution.md §3.3) açılım verir
/// ([`invisible_name_error`], #139). Hiç tanımlanmamış ad burada değil:
/// onun tanısı ADR-0072'nin E2021/E2008'i kalır (#122).
pub(crate) fn invisible_name<'a>(
    ast: &'a SourceFile,
    chain: &Scopes,
    e: Idx<volt_ast::Expr>,
) -> Option<&'a Name> {
    use volt_ast::{ExprKind, UnOp};
    match &ast.exprs[e].kind {
        ExprKind::Path(p) if p.segments.len() == 1 => {
            let name = &p.segments[0];
            (chain.resolve(&name.text).is_none() && declared_elsewhere(ast, name).is_some())
                .then_some(name)
        }
        ExprKind::Binary { lhs, rhs, .. } => {
            invisible_name(ast, chain, *lhs).or_else(|| invisible_name(ast, chain, *rhs))
        }
        ExprKind::Unary {
            op: UnOp::Neg,
            operand,
        } => invisible_name(ast, chain, *operand),
        _ => None,
    }
}

/// `name`in yazıldığı dosyadan başka bir dosyada aynı adla bildirilmiş
/// kök öğe.
fn declared_elsewhere<'a>(ast: &'a SourceFile, name: &Name) -> Option<&'a Item> {
    ast.items.iter().map(|&i| &ast.items_arena[i]).find(|it| {
        it.span.file != name.span.file && item_name(&it.kind).is_some_and(|n| n.text == name.text)
    })
}

/// E1001 — başka dosyanın görünmeyen öğesi (name-resolution.md §3.3);
/// başlık ve etiket çözücünün E1001'iyle aynı. Yardım öğeyi görünür
/// kılmayı söyler: başka dosyanın öğesi yalnız `use` ile getirilirse
/// görünür, getirilebilmesi için `pub` olmalıdır.
pub(crate) fn invisible_name_error(ast: &SourceFile, name: &Name) -> Diagnostic {
    let text = &name.text;
    let help = match declared_elsewhere(ast, name).map(|it| it.visibility) {
        Some(volt_ast::Visibility::Public) => lstr!(
            en: "'{text}' is declared in another file of this design: import it with 'use <package>::{text};'";
            tr: "'{text}' bu tasarımın başka bir dosyasında bildirilmiş: 'use <paket>::{text};' ile içe aktarın"
        ),
        _ => lstr!(
            en: "'{text}' is private to another file of this design: mark it 'pub' there and import it with 'use <package>::{text};'";
            tr: "'{text}' bu tasarımın başka bir dosyasına özel: orada 'pub' yapın ve 'use <paket>::{text};' ile içe aktarın"
        ),
    };
    Diagnostic::error(
        ErrorCode::E1001,
        lstr!(en: "undefined name: '{text}'"; tr: "tanımsız isim: '{text}'"),
        LabeledSpan::primary(
            name.span,
            lstr!(en: "this name could not be resolved"; tr: "bu isim çözülemedi"),
        ),
        help,
    )
}

impl crate::parser::Parser<'_> {
    /// Gezilen gövdenin yerelini (blok `let`'i, döngü değişkeni) birim sonu
    /// geçidinin zincirine ([`Parser::scopes`]) bildirir. Yerel, çözücünün
    /// görmediği bir adı (bundle portu, `@mmio` tutamacı) gölgeliyorsa
    /// W1002'yi geçit verir (§6). Generic modülün monomorflarındaki
    /// kopyalar yalnız `Span.ctx`'leriyle ayrışır; sürücü onları
    /// `volt_hir::annotate_generate`'te katlar (ADR-0068), kaynak satırı
    /// başına bir uyarı kalır.
    pub(crate) fn declare_block_local(&mut self, name: &Name, loop_var: bool) {
        let Some(outer) = self.scopes.declare_local(name, loop_var) else {
            return;
        };
        if !outer.resolver_sees {
            self.diagnostics
                .push(shadowing_warning(&name.text, name.span, outer.span));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(binding: Binding) -> Entry {
        Entry {
            binding,
            span: Span::new(volt_span::FileId(0), 0, 1),
            resolver_sees: true,
        }
    }

    #[test]
    fn the_innermost_visible_declaration_wins() {
        let mut s = Scopes::default();
        s.push();
        s.declare("n", entry(Binding::Generic(ArgValue::new(false, 3))));
        s.push();
        assert_eq!(
            s.resolve("n").map(|e| &e.binding),
            Some(&Binding::Generic(ArgValue::new(false, 3)))
        );
        let shadowed = s.declare("n", entry(Binding::Inner { loop_var: false }));
        assert_eq!(
            shadowed.map(|e| e.binding),
            Some(Binding::Generic(ArgValue::new(false, 3)))
        );
        assert_eq!(
            s.resolve("n").map(|e| &e.binding),
            Some(&Binding::Inner { loop_var: false })
        );
        s.pop();
        assert_eq!(
            s.resolve("n").map(|e| &e.binding),
            Some(&Binding::Generic(ArgValue::new(false, 3)))
        );
    }

    #[test]
    fn a_second_declaration_in_the_same_scope_keeps_the_first() {
        let mut s = Scopes::default();
        s.push();
        assert!(s
            .declare("n", entry(Binding::Generic(ArgValue::new(false, 3))))
            .is_none());
        assert!(s.declare("n", entry(Binding::Outer)).is_none());
        assert_eq!(
            s.resolve("n").map(|e| &e.binding),
            Some(&Binding::Generic(ArgValue::new(false, 3)))
        );
    }

    #[test]
    fn a_later_declaration_is_found_only_when_nothing_is_visible() {
        let mut s = Scopes::default();
        s.push();
        s.declare("i", entry(Binding::LoopVar(0)));
        s.push();
        s.expect("i", entry(Binding::Renamed("i_0".into())));
        s.expect("a", entry(Binding::Renamed("a_0".into())));
        // Görünür döngü değişkeni, ileride bildirilecek `let i`'den önce gelir.
        assert_eq!(
            s.resolve("i").map(|e| &e.binding),
            Some(&Binding::LoopVar(0))
        );
        assert_eq!(
            s.resolve("a").map(|e| &e.binding),
            Some(&Binding::Renamed("a_0".into()))
        );
        s.declare("i", entry(Binding::Renamed("i_0".into())));
        assert_eq!(
            s.resolve("i").map(|e| &e.binding),
            Some(&Binding::Renamed("i_0".into()))
        );
        assert!(s.resolve("b").is_none());
    }

    fn name(text: &str, start: u32) -> Name {
        Name {
            text: text.into(),
            span: Span::new(volt_span::FileId(0), start, start + 1),
        }
    }

    /// Yeniden yazan adımların sorusu (#137): ad bir yerele mi bağlı? Port
    /// ya da tutamaç yerel değildir; blok `let`'i ve döngü değişkeni
    /// yereldir ve yalnız kendi kapsamında.
    #[test]
    fn only_a_block_let_or_a_loop_variable_is_local() {
        let mut s = Scopes::default();
        s.push();
        s.declare_outer(&name("aw", 0));
        s.declare_vanishing(&name("regs", 1));
        assert!(!s.is_local("aw"));
        assert!(!s.is_local("regs"));
        assert!(!s.is_local("unknown"));
        s.push();
        assert!(s.declare_local(&name("x", 2), false).is_none());
        let shadowed = s.declare_local(&name("aw", 3), false);
        assert_eq!(shadowed.map(|e| e.binding), Some(Binding::Outer));
        assert!(s.is_local("aw"));
        assert!(s.is_local("x"));
        s.push();
        s.declare_local(&name("regs", 4), true);
        assert!(s.is_local("regs"));
        s.pop();
        assert!(!s.is_local("regs"));
        s.pop();
        assert!(!s.is_local("aw"));
        assert!(!s.is_local("x"));
    }

    /// Kaybolan adı gölgeleyen yerel, çözücünün görmediği bağı döndürür
    /// (W1002'yi adım verir); görünen adı gölgeleyen yerel görüleni.
    #[test]
    fn a_local_reports_whether_the_resolver_sees_what_it_shadows() {
        let mut s = Scopes::default();
        s.push();
        s.declare_outer(&name("p", 0));
        s.declare_vanishing(&name("regs", 1));
        s.push();
        let seen = s.declare_local(&name("p", 2), false).expect("gölgeler");
        assert!(seen.resolver_sees);
        let vanished = s.declare_local(&name("regs", 3), false).expect("gölgeler");
        assert!(!vanished.resolver_sees);
        assert_eq!(vanished.span, name("regs", 1).span);
    }

    /// Modül zinciri: kök kapsamda birimin öğeleri, modül kapsamında
    /// portlar; port kök const'u gölgeler (`bound_above_root`), öğe
    /// gölgelemez (#136).
    #[test]
    fn the_module_chain_puts_items_at_the_root_and_ports_above_it() {
        let src = "const K : u32 = 1
const J : u32 = 2
module M {
    in  K : u8
    out y : u8
    y = K
}
";
        let parsed = crate::parse(volt_span::FileId(0), src);
        let ast = &parsed.ast;
        let item = ast
            .items
            .iter()
            .copied()
            .find(|&i| matches!(ast.items_arena[i].kind, ItemKind::Module(_)))
            .expect("modül");
        let s = Scopes::module(ast, item, &Roots::default());
        assert!(s.bound_above_root("K"));
        assert!(!s.bound_above_root("J"));
        assert!(!s.bound_above_root("M"));
        assert!(s.resolve("J").is_some());
        assert!(s.resolve("y").is_some());
        assert!(!s.is_local("K"));
    }

    /// #691: kök kapsam bir geçişte dosya başına bir kez kurulur ve
    /// zincirler onu paylaşır. Sayaç kurulurken bakılan her öğeyi sayar
    /// (üç öğe: iki const, bir modül); aynı `Roots` ile ikinci zincir hiç
    /// öğeye bakmaz, yeni bir `Roots` yeniden kurar.
    #[test]
    fn a_pass_builds_the_root_scope_of_a_file_once_and_its_chains_share_it() {
        let src = "const K : u32 = 1
const J : u32 = 2
module M {
    in  a : u8
    out y : u8
    y = a
}
";
        let parsed = crate::parse(volt_span::FileId(0), src);
        let ast = &parsed.ast;
        let item = *ast.items.last().expect("modül");
        let roots = Roots::default();
        let before = root_items_scanned();
        let mut first = Scopes::module(ast, item, &roots);
        assert_eq!(root_items_scanned() - before, 3, "ilk zincir kökü kurar");
        let second = Scopes::module(ast, item, &roots);
        assert_eq!(root_items_scanned() - before, 3, "ikinci zincir paylaşır");
        assert!(Rc::ptr_eq(&first.frames[0], &second.frames[0]));
        // Zincire yazılan ad kökün üstüne gider: paylaşılan kök ve öteki
        // zincir onu görmez.
        first.declare_outer(&name("extra", 90));
        assert!(first.resolve("extra").is_some());
        assert!(second.resolve("extra").is_none());
        assert!(second.resolve("K").is_some() && second.resolve("M").is_some());
        let third = Scopes::module(ast, item, &Roots::default());
        assert_eq!(root_items_scanned() - before, 6, "yeni geçiş yeniden kurar");
        assert!(third.resolve("J").is_some());
    }

    /// `n` modül ve bir `struct port`: her modül birim sonu geçişlerinin
    /// zincir kurduğu yapıları taşır (modül düzeyi `for`, bundle portu,
    /// çift yönlü port, saatli register).
    fn modules_that_every_pass_walks(n: usize) -> String {
        let mut src = String::from(
            "struct port Link {
    out valid : bool
    in  ready : bool
}
",
        );
        for i in 0..n {
            src.push_str(&format!(
                "module M{i} {{
    in  clk : clock
    in  w : bits<8>
    inout dq : bits<8>
    out link : Link
    out y : [bool; 2]
    reg acc : u8 = 0
    on clk {{
        acc <= acc + 1
        dq.drive(w)
    }}
    for k in 0..2 {{
        y[k] = link.ready
    }}
    link.valid = true
}}
"
            ));
        }
        src
    }

    /// #691: `Scopes::module` kökü her çağrıda yeniden kuruyordu ve modül
    /// başına sekiz yerden çağrılıyordu: M modüllü birimde M² öğeye bakış
    /// (625 modüllü benchmark girdisi 1,80 ms'den 87,5 ms'ye çıkmıştı). Kök
    /// geçiş başına bir kez kurulur: iş, zincir kuran geçiş sayısı (dört:
    /// monomorfizasyon ile `for` açılımı, bundle, çift yönlü port, otomatik
    /// kontrat; `@mmio` modülü yok) çarpı öğe sayısıdır. Eski kod 100 modülde
    /// 70 801 öğeye bakıyordu (bugün 404).
    #[test]
    fn the_root_scope_work_of_a_unit_grows_with_its_items_not_their_square() {
        for n in [100, 1000] {
            let src = modules_that_every_pass_walks(n);
            let before = root_items_scanned();
            let parsed = crate::parse_on_current_stack(volt_span::FileId(0), &src);
            let scanned = root_items_scanned() - before;
            assert!(
                parsed.error_codes().is_empty(),
                "{:?}",
                parsed.error_codes()
            );
            let items = n + 1;
            assert_eq!(parsed.ast.items.len(), items);
            assert_eq!(
                scanned,
                4 * items,
                "{n} modül: kök kapsamlar için {scanned} öğeye bakıldı"
            );
        }
    }

    /// Sayaç (#446): bir kapsamın kopyası `names` ve `pending` girdilerinin
    /// toplamı kadar sayılır.
    #[test]
    fn copying_a_frame_counts_its_names_and_its_pending_names() {
        let mut s = Scopes::default();
        s.push();
        s.declare_outer(&name("a", 0));
        s.declare_outer(&name("b", 1));
        s.expect("c", entry(Binding::Outer));
        let before = entries_copied();
        let _copy = Frame::clone(&s.frames[0]);
        assert_eq!(entries_copied() - before, 3);
    }

    /// Zincirin kopyası bağımsızdır: kopyaya sonradan bildirilen ad aslında,
    /// aslına sonradan bildirilen ad kopyada görünmez.
    #[test]
    fn a_copied_chain_and_its_original_do_not_see_each_others_later_names() {
        let mut a = Scopes::default();
        a.push();
        a.declare_outer(&name("x", 0));
        let mut b = a.clone();
        b.declare_outer(&name("y", 1));
        a.declare_outer(&name("z", 2));
        assert!(a.resolve("x").is_some() && b.resolve("x").is_some());
        assert!(a.resolve("y").is_none());
        assert!(b.resolve("y").is_some());
        assert!(b.resolve("z").is_none());
        b.pop();
        assert!(b.resolve("x").is_none());
        assert!(a.resolve("x").is_some());
    }

    /// Zincir kopyası kapsamları kopyalamaz (#446): kopyanın en içteki
    /// kapsamına yazmak yalnız o kapsamı kopyalar, alttaki büyük kapsamları
    /// değil.
    #[test]
    fn writing_into_a_copied_chain_copies_the_written_frame_only() {
        let mut a = Scopes::default();
        a.push();
        for i in 0..100u32 {
            a.declare_outer(&name(&format!("n{i}"), i));
        }
        a.push();
        a.declare_outer(&name("top", 100));
        let before = entries_copied();
        let mut b = a.clone();
        assert_eq!(entries_copied() - before, 0, "kopya tek başına");
        b.declare_outer(&name("more", 101));
        assert_eq!(entries_copied() - before, 1, "yalnız yazılan kapsam");
    }

    fn copied_while_parsing(src: &str) -> usize {
        let before = entries_copied();
        let _ = crate::parse_on_current_stack(volt_span::FileId(0), src);
        entries_copied() - before
    }

    /// #446: modül düzeyi `for`un her yinelemesi kapsam zincirini kopyalıyordu;
    /// zincir önceki döngülerin açtığı her adı taşır. n `let` açan döngüden
    /// sonraki n yinelemeli döngü n² girdi kopyalıyordu (n = 4000: release
    /// derlemede 0,8 s). Sınır n: yineleme başına kopya kalmaz.
    #[test]
    fn a_loop_after_n_unrolled_lets_does_not_copy_them_per_iteration() {
        let n = 1000;
        let src = format!(
            "const N : u32 = {n}
module M {{
    out b : [u1; {n}]
    for i in 0..N {{
        let d = 1
    }}
    for j in 0..N {{
        b[j] = 1
    }}
}}
"
        );
        let copied = copied_while_parsing(&src);
        assert!(
            copied <= n,
            "{copied} kapsam girdisi kopyalandı (sınır {n})"
        );
    }

    /// #446'nın fuzz girdileri (gece koşusu 45739110046, 25-35 s; derlem
    /// taramasında 1 s'yi aşan 23 girdi): hata kurtarmanın kurduğu kardeş
    /// döngüler. Kopya kaynağın baytını aşmaz.
    #[test]
    fn the_slow_fuzz_inputs_copy_no_more_entries_than_their_bytes() {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fuzz_regressions");
        let mut files: Vec<String> = std::fs::read_dir(&dir)
            .expect("tests/fuzz_regressions okunmalı")
            .map(|e| {
                e.expect("dizin girdisi")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .filter(|n| n.starts_with("slow_for_scope_clone_"))
            .collect();
        files.sort();
        assert!(files.len() >= 24, "{} girdi", files.len());
        for file in files {
            let bytes = std::fs::read(dir.join(&file)).expect("girdi okunmalı");
            let src = String::from_utf8(bytes).expect("geçerli UTF-8");
            let copied = copied_while_parsing(&src);
            assert!(
                copied <= src.len(),
                "{file}: {copied} kapsam girdisi kopyalandı (sınır {})",
                src.len()
            );
        }
    }
}
