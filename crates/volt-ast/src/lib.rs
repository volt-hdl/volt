//! Soyut sözdizimi ağacı: docs/spec/ast-nodes.md'deki düğüm tanımları.
//!
//! F1 kapsamı: tüm öğe türleri (module, domain, fn, struct, enum, const,
//! type alias, extern module), package/use, generics, kontratlar,
//! nitelikler, match + desenler, for, comb, wire, modül örnekleme ve tam
//! ifade kümesi. Her enum hata kurtarma için `Error` varyantı taşır
//! (ast-nodes.md İ3).

pub mod alias;
pub mod arena;
pub mod bit_width;
pub mod builtin;
pub mod checked;
pub mod const_eval;
pub mod domain_fields;
pub mod enum_layout;
pub mod generated_text;
pub mod graph;
pub mod local_names;
pub mod match_cover;
pub mod mmio;
pub mod mmio_names;
pub mod op_width;
pub mod reserved;
pub mod reset_chain;
pub mod struct_layout;
pub mod struct_signals;
pub mod sync_names;
pub mod trit_code;
pub mod visibility;
pub mod visit;

pub use arena::{Arena, Idx};

/// Ağaç yüksekliği sınırı (ADR-0080). Gerçek tasarımların en derini
/// bunun çok altındadır; derleyici yığın bütçesi bu değere göre seçildi.
/// Parser ağaç kurarken, SV üretimi fn açılımında (ADR-0081) uygular.
pub const MAX_DEPTH: u32 = 256;

/// Derleme birimi başına açılım bütçesi (ADR-0068): parser'ın `for` ve
/// generic açılımı ile fonksiyon çağrılarının açılımı (ADR-0081) aynı
/// sınırı kullanır. 4096 yineleme × 64 düğümlük gövde sığar.
pub const MAX_EXPANSION_NODES: usize = 1 << 18;
use std::collections::{HashMap, HashSet};
use volt_span::Span;

/// Kaynak isim. Spec interning öngörür (Name(SymbolId)); F0/F1'de
/// basitlik için metin taşınır — HIR aşamasında intern edilecek.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Path {
    pub span: Span,
    pub segments: Vec<Name>,
}

/// Bir dosyanın tam AST'si (ast-nodes.md §2).
#[derive(Debug, Clone, Default)]
pub struct SourceFile {
    /// `package` bildirimleri — derleme biriminde dosya başına en çok
    /// bir tane (span.file ile ayrışır; ADR-0042).
    pub packages: Vec<PackageDecl>,
    pub uses: Vec<UseDecl>,
    pub items: Vec<Idx<Item>>,
    pub items_arena: Arena<Item>,
    pub exprs: Arena<Expr>,
    pub stmts: Arena<Stmt>,
    pub types: Arena<TypeRef>,
    pub patterns: Arena<Pattern>,
    pub blocks: Arena<Block>,
    pub timing: TimingInfo,
    /// Güven düşürme yan tablosu (ADR-0052) — bkz. [`TrustInfo`].
    pub trust: TrustInfo,
    /// Modül seviyesi `for` açılımı yan tablosu (ADR-0056) — bkz.
    /// [`GenerateInfo`].
    pub generate: GenerateInfo,
    /// Derleme biriminde dosya başına import görünürlüğü (ADR-0042 §3):
    /// `parse_unit` öğeler okununca kurar, ayrıştırıcının birim sonu
    /// adımları kök öğe aramalarını bununla süzer
    /// ([`visibility::RootFilter`], #139). `None`: tek dosya, süzgeç yok.
    pub file_scopes: Option<visibility::FileScopes>,
    /// Birimin takma adları ve gerçek öğeye bağlanmış kullanımları (#161,
    /// ADR-0181). `parse_unit` bir kez kurar; tek dosyada boştur.
    pub import_aliases: visibility::AliasTable,
    /// Kısaltılmış alan ve port yazımının adları (`S { x }`, `Inst { x }`;
    /// #204). Ayrıştırıcı kısayolu `x: x`'e açar; değerin aralığı adın
    /// aralığıdır. Öneri düzenlemeleri bu aralığa düşerse tanı kapısı
    /// (`volt_hir::annotate_generate`) onları uzun biçime genişletir:
    /// `S { a }` üzerindeki `[7:0] as u8` eki `S { a: a[7:0] as u8 }` olur.
    pub shorthands: Vec<Name>,
}

/// Monomorf modülün bir const generic parametresi
/// ([`GenerateInfo::mono_params`]).
#[derive(Debug, Clone)]
pub struct MonoParam {
    /// Parametrenin bildirilen tipi: şablondaki tip referansı.
    pub ty: Idx<TypeRef>,
    /// Argümanın değeri: işaret ve büyüklük (2^128 - 1'e kadar, #207).
    pub negative: bool,
    pub magnitude: u128,
    /// Bu monomorfu adlandıran her örneklemede argümanın konumu.
    pub args: Vec<Span>,
}

/// Modül seviyesi `for` açılımının izi (ADR-0056). Parser her
/// yinelemeyi gövdenin klonu olarak modül gövdesine yazar; klonun
/// span'leri kaynak konumu korur ama benzersiz bir `Span.ctx` taşır
/// (ADR-0041 mekanizması). Bu tablo ctx → (döngü değişkeni, değer,
/// döngü span'i, dış yineleme ctx'i) eşlemesini tutar; tanılar
/// "for i = 2 yinelemesinde" notunu buradan üretir.
#[derive(Debug, Clone, Default)]
pub struct GenerateInfo {
    pub iterations: HashMap<u16, GenerateIter>,
    /// Blok içi `let w = W<8> { ... }` (modül seviyesi `for` gövdesi):
    /// blok deyimi örnekleme taşımaz, parser yapı literali + bu yan
    /// tabloya generic argümanları yazar; açılım deyimi modül
    /// seviyesine kaldırırken `InstanceDecl::generic_args`a taşır.
    /// Anahtar: yapı literali ifadesi.
    pub block_generic_args: HashMap<Idx<Expr>, Vec<GenericArg>>,
    /// Açılımın yeniden adlandırdığı bildirimler: üretilmiş adın span'i
    /// (yineleme ctx'li) → kullanıcının yazdığı ad (`pe_0` → `pe`).
    /// Tanılar kaynak adı gösterir; aksi hâlde her kopyada farklı mesaj
    /// katlanmaz ve `_pe_0` gibi yazılamayacak bir düzeltme önerilir.
    pub source_names: HashMap<Span, String>,
    /// Monomorf modülün (ADR-0041) const generic parametreleri: klonun
    /// ad span'i (monomorf ctx'li) → şablonun parametre adları (aynı
    /// ctx'le). Klonun gövdesinde parametreye bağlanan her yol literale
    /// ikame edildi ve `generics` listesi boş; ad çözücü parametreleri bu
    /// tablodan modül kapsamının ilk bildirimleri olarak bildirir
    /// (name-resolution.md §5): iç kapsamdaki aynı ad onu gölgeler
    /// (W1002), aynı kapsamdaki port ya da sinyal E1003 verir, parametre
    /// bir kök öğeyi gölgelerse W1002 (#122, #130).
    pub mono_generics: HashMap<Span, Vec<Name>>,
    /// Monomorf klonun gövdesinde bir const generic parametrenin yerine
    /// geçen literal (negatif değerde `-`'nin işleneni) → parametrenin
    /// bildirilen tipi (şablondaki tip referansı). Ayrıştırıcı tipi
    /// yorumlamaz; tip denetimi okur: bildirilen tipi `Trit` olan
    /// parametrenin literali Trit tiplidir (#468), öteki tiplerin literali
    /// literal kalır.
    pub generic_literals: HashMap<Idx<Expr>, Idx<TypeRef>>,
    /// Monomorf modülün const generic parametrelerinin bildirilen tipi ve
    /// argümanı (ADR-0176): klonun ad span'i (`mono_generics`'in anahtarı) →
    /// parametreler, şablondaki sırayla. Ad çözücü tipleri monomorfun modül
    /// kapsamında çözer (takma ad: `type W = Trit`, `const S : W`; #484);
    /// tip denetimi bildirilen tipi `Trit` olan parametrenin argümanını
    /// değer kümesine karşı denetler (#485).
    pub mono_params: HashMap<Span, Vec<MonoParam>>,
    /// Modül düzeyi `for` açılımında (ADR-0056) döngü değişkeninin yerine
    /// geçen literal (negatif değerde `-` düğümü) ve iki işleneni literale
    /// inince katlanan aritmetik (`i + 1` → `1`) → onu kuran döngü
    /// değişkenleri. Değeri yinelemeden yinelemeye değişir; tanı değeri
    /// değil değişkeni adlandırır ki kopyalar katlansın (#635: bağlamı
    /// genişlik vermeyen literalin E2005'i).
    pub loop_literals: HashMap<Idx<Expr>, LoopLiteral>,
    /// Adını derleyicinin yazdığı atama hedeflerinin span'leri (ctx 0):
    /// `dq.drive(v)`'nin `dq_oe <= true`'su (ADR-0051). Hedef üretilen
    /// register'dır; aynı adlı blok yereli onu yakalamaz
    /// ([`local_names::LocalRenamer`], #154).
    pub synthetic_targets: HashSet<Span>,
}

/// Döngü değişkeninin açılımda yerine geçtiği literal ([`GenerateInfo::loop_literals`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopLiteral {
    /// Değeri kuran döngü değişkenleri (kaynak adları, ilk görülme sırası);
    /// ad kopyalanmaz, açılımın bütçesi değişmez.
    pub vars: Vec<std::sync::Arc<str>>,
    /// Değişkenin kendisi (`i`, `true`) ya da onunla kurulan katlanmış
    /// ifade (`i + 1`, `false`).
    pub bare: bool,
}

/// Açılmış bir `for` yinelemesi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerateIter {
    /// Döngü değişkeninin adı (`i`).
    pub var: String,
    /// Bu yinelemedeki değeri.
    pub value: i128,
    /// `for` deyiminin span'i (kaynak satırı).
    pub for_span: Span,
    /// İç içe döngüde dış yinelemenin ctx'i; monomorf klon gövdesinde
    /// klonun ctx'i (tabloda yok — zincir orada biter, ADR-0068 notu
    /// "N generic örneklemede" diyebilir); elle yazılmış modülde 0.
    pub parent: u16,
}

impl GenerateInfo {
    /// Bildirim adının kullanıcıya gösterilecek biçimi: açılımda
    /// üretilmişse kaynaktaki ad, değilse kendisi (blok yerelinin iç adı
    /// hiçbir zaman gösterilmez, [`local_names`]).
    pub fn source_name<'a>(&'a self, span: Span, name: &'a str) -> &'a str {
        local_names::written_name(self.source_names.get(&span).map_or(name, String::as_str))
    }

    /// `ctx` bir açılım yinelemesiyse dıştan içe (değişken, değer)
    /// zinciri: `for y { for x { } }` → `[("y", 1), ("x", 2)]`. Elle
    /// yazılmış kaynakta (ctx 0) ya da mono bağlamında boş.
    pub fn chain(&self, ctx: u16) -> Vec<(String, i128)> {
        let mut out = Vec::new();
        let mut cur = ctx;
        // parent zinciri sonlu: her adım daha erken atanmış bir ctx'e gider.
        while let Some(it) = self.iterations.get(&cur) {
            out.push((it.var.clone(), it.value));
            if it.parent == 0 || it.parent == cur {
                break;
            }
            cur = it.parent;
        }
        out.reverse();
        out
    }

    /// En dıştaki `for` deyiminin span'i (tanı ikincil etiketi için).
    pub fn outermost_span(&self, ctx: u16) -> Option<Span> {
        let mut cur = ctx;
        let mut span = None;
        while let Some(it) = self.iterations.get(&cur) {
            span = Some(it.for_span);
            if it.parent == 0 || it.parent == cur {
                break;
            }
            cur = it.parent;
        }
        span
    }
}

/// `declassify(expr, "gerekçe")` yan tablosu (ADR-0052). Çağrı parser'da
/// soyulur: AST'de yalnız `expr` yaşar (SV üretimi çağrıyı hiç görmez —
/// "tip seviyesi" ilkesi, ADR-0037 `delay<K>` gibi); volt-hir'in güven
/// geçidi buradan okur ve her kayıt için W3008 üretir.
#[derive(Debug, Clone, Default)]
pub struct TrustInfo {
    /// Anahtar: düşürülen iç ifadenin düğümü.
    pub declassify: HashMap<Idx<Expr>, DeclassifySite>,
}

/// Bir `declassify` çağrısının kaydı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclassifySite {
    /// Tüm `declassify(...)` yazımının span'i.
    pub span: Span,
    /// Zorunlu gerekçe metni (tırnaksız).
    pub reason: String,
    /// Gerekçe literalinin span'i.
    pub reason_span: Span,
}

/// L1 zamanlama yan tabloları (ADR-0037). `Delayed<T, N>` tip yazımı ve
/// `delay<K>(x)` ifadesi parser'da iç formlarına indirgenir — SV üretimi
/// bunları hiç görmez ("tip seviyesi" ilkesi); volt-hir'in timing geçidi
/// bu tablolardan okur.
#[derive(Debug, Clone, Default)]
pub struct TimingInfo {
    /// `Delayed<T, N>`: anahtar iç tipin (`T`) düğümü; değer `N` sabit
    /// ifadesi ve tüm `Delayed<...>` yazımının span'i.
    pub delayed_types: HashMap<Idx<TypeRef>, (Idx<Expr>, Span)>,
    /// `delay<K>(x)`: anahtar iç ifadenin (`x`) düğümü. İç içe
    /// `delay<1>(delay<2>(x))` aynı anahtara birikir (toplam +3).
    pub delay_exprs: HashMap<Idx<Expr>, Vec<(Idx<Expr>, Span)>>,
    /// Pipeline desugar'ının sabitlediği gecikmeler (ADR-0038 §3):
    /// bildirim adı span'i → (çevrim, kaynak span). timing.rs bunları
    /// açık `Delayed<T, N>` anotasyonu gibi okur — `stage(...)` içeren
    /// aşama-yerel `let`'ler otomatik yeniden zamanlama iddiasıdır.
    pub pinned: HashMap<Span, (u32, Span)>,
}

impl SourceFile {
    /// Test yardımcıları: i'inci öğe modülse döndür.
    pub fn module(&self, i: usize) -> Option<&ModuleDecl> {
        match &self.items_arena[*self.items.get(i)?].kind {
            ItemKind::Module(m) => Some(m),
            _ => None,
        }
    }

    pub fn domain(&self, i: usize) -> Option<&DomainDecl> {
        match &self.items_arena[*self.items.get(i)?].kind {
            ItemKind::Domain(d) => Some(d),
            _ => None,
        }
    }
}

// ═══ Program başı bildirimleri ════════════════════════════════════

#[derive(Debug, Clone)]
pub struct PackageDecl {
    pub span: Span,
    pub path: Path,
}

#[derive(Debug, Clone)]
pub struct UseDecl {
    pub span: Span,
    pub path: Path,
    pub tree: Option<UseTree>,
}

#[derive(Debug, Clone)]
pub enum UseTree {
    /// `use foo::*`
    Glob,
    /// `use foo::{a, b::c}`
    List(Vec<Path>),
    /// `use foo::bar as baz` — tam yol `path` alanında, takma ad burada.
    Alias(Name),
}

// ═══ Öğeler ═══════════════════════════════════════════════════════

#[derive(Debug, Clone)]
pub struct Item {
    pub span: Span,
    pub attrs: Vec<Attribute>,
    pub doc: Option<String>,
    pub visibility: Visibility,
    pub kind: ItemKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Private,
    Public,
}

#[derive(Debug, Clone)]
pub enum ItemKind {
    Module(ModuleDecl),
    Domain(DomainDecl),
    Fn(FnDecl),
    Struct(StructDecl),
    Enum(EnumDecl),
    Const(ConstDecl),
    TypeAlias(TypeAlias),
    Extern(ExternDecl),
    /// `test "ad" { ... }` — simülasyon testi (ADR-0033).
    Test(TestDecl),
    /// Hata kurtarma: ayrıştırılamayan öğe.
    Error,
}

#[derive(Debug, Clone)]
pub struct ModuleDecl {
    pub name: Name,
    pub generics: Vec<GenericParam>,
    pub ports: Vec<Port>,
    pub contracts: Vec<Contract>,
    pub body: Vec<Idx<Stmt>>,
    /// `} module Counter` sonlandırıcısı varsa.
    pub closing_name: Option<Name>,
    /// `@reg(...) ad : { alanlar }` register bildirimleri (ADR-0044).
    /// Yalnız ayrıştırma ara biçimidir: `@mmio` desugar'ı bunları tüketip
    /// bus adaptörü + adres çözümleme deyimlerine çevirir; alt geçitler
    /// bu listeyi her zaman BOŞ görür.
    pub mmio_regs: Vec<MmioRegDecl>,
}

/// `@reg(offset = 0x00, access = ReadWrite[, volatile]) ad : { ... }`
/// (ADR-0044). `attrs` içinde `@reg` niteliği (ve varsa diğerleri) taşınır.
#[derive(Debug, Clone)]
pub struct MmioRegDecl {
    pub span: Span,
    pub attrs: Vec<Attribute>,
    pub doc: Option<String>,
    pub name: Name,
    pub fields: Vec<MmioFieldDecl>,
}

/// Register alanı: `pins : bits<8>`, `reset : bool @self_clearing`,
/// `@reserved : bits<24>` (adı yok). Öndeki ve tip sonrası nitelikler
/// tek listede birleşir.
#[derive(Debug, Clone)]
pub struct MmioFieldDecl {
    pub span: Span,
    pub attrs: Vec<Attribute>,
    /// `@reserved` alanında None.
    pub name: Option<Name>,
    pub ty: Idx<TypeRef>,
    /// Alanın `///` doc yorumu (ADR-0053: sürücü/belge üretimine aktarılır).
    pub doc: Option<String>,
}

/// `pipeline(N) Ad { ... }` (ADR-0038). Yalnız ayrıştırma ara
/// biçimidir: parser desugar ile ModuleDecl'e indirger, AST arenasına
/// Pipeline öğesi hiç girmez — isim çözümleme, tip denetimi ve SV
/// üretimi pipeline'ı görmez (ADR-0037'nin silme ilkesinin L2 eşi).
#[derive(Debug, Clone)]
pub struct PipelineDecl {
    pub name: Name,
    /// `pipeline(N)` — bildirilen aşama sayısı.
    pub depth: u32,
    pub depth_span: Span,
    pub ports: Vec<Port>,
    pub contracts: Vec<Contract>,
    /// Modül seviyesi deyimler (mimari reg'ler, çıkış atamaları).
    pub body: Vec<Idx<Stmt>>,
    pub stages: Vec<StageDecl>,
    pub stalls: Vec<StallDecl>,
    pub flushes: Vec<FlushDecl>,
}

/// `stage Ad { ... }` — gövde ardışık bağlamdır (let + `<=` + if/match).
#[derive(Debug, Clone)]
pub struct StageDecl {
    pub name: Name,
    pub body: Idx<Block>,
}

/// `stall [S1, S2] when koşul` (ADR-0038 §4).
#[derive(Debug, Clone)]
pub struct StallDecl {
    pub span: Span,
    /// Boş liste = aşama gövdesindeki listesiz biçim.
    pub stages: Vec<Name>,
    pub cond: Idx<Expr>,
    /// Yazıldığı aşamanın indeksi; modül seviyesinde None.
    pub in_stage: Option<usize>,
}

/// `flush S1, S2 when koşul` (ADR-0038 §5).
#[derive(Debug, Clone)]
pub struct FlushDecl {
    pub span: Span,
    pub stages: Vec<Name>,
    pub cond: Idx<Expr>,
    pub in_stage: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct Port {
    pub span: Span,
    pub attrs: Vec<Attribute>,
    pub doc: Option<String>,
    pub direction: PortDir,
    pub name: Name,
    pub ty: Idx<TypeRef>,
    /// `@DomainName` anotasyonu.
    pub domain: Option<Name>,
    /// Bundle (port grubu, ADR-0039) düzleştirmesinden gelen port ise
    /// kaynağı. `in aw : AxiWriteAddr` → `aw_addr`, `aw_valid`, ...
    /// portları bu alanı taşır; elle yazılmış portlarda `None`.
    pub bundle: Option<BundleOrigin>,
}

/// Düzleştirilmiş bir bundle alanının kaynağı (ADR-0039).
#[derive(Debug, Clone)]
pub struct BundleOrigin {
    /// Kullanıcının yazdığı bundle portu (`aw`) — gerçek span.
    pub port: Name,
    /// Bundle tipinin adı (`AxiWriteAddr`).
    pub bundle: String,
    /// Noktalı alan yolu (`addr`, iç içe: `sub.addr`).
    pub path: String,
    /// Alanın `struct port` içinde bildirilen yönü.
    pub declared: PortDir,
    /// Port `in` yazıldığı için yön tersine çevrildi mi?
    pub flipped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortDir {
    In,
    Out,
    InOut,
    /// `opendrain p : bool` (ADR-0051) — yalnız aşağı çekilebilen,
    /// harici pull-up'lı çift yönlü pad; birden çok sürücü kablolu-VE.
    OpenDrain,
}

impl PortDir {
    /// `inout` ya da `opendrain`: dış dünyayla paylaşılan pad (ADR-0051).
    pub fn is_bidirectional(self) -> bool {
        matches!(self, PortDir::InOut | PortDir::OpenDrain)
    }

    /// Kaynak koddaki anahtar kelime.
    pub fn keyword(self) -> &'static str {
        match self {
            PortDir::In => "in",
            PortDir::Out => "out",
            PortDir::InOut => "inout",
            PortDir::OpenDrain => "opendrain",
        }
    }

    /// Çift yönlü portun parser tarafından sentezlenen sürücü
    /// register'ları (ADR-0051); tek yönlü portta `None`.
    pub fn bidir_regs(self, port: &str) -> Option<BidirRegs> {
        match self {
            PortDir::InOut => Some(BidirRegs {
                enable: format!("{port}_oe"),
                data: Some(format!("{port}_out")),
            }),
            PortDir::OpenDrain => Some(BidirRegs {
                enable: format!("{port}_drive_low"),
                data: None,
            }),
            PortDir::In | PortDir::Out => None,
        }
    }
}

/// Çift yönlü bir portun sürücü durumu (ADR-0051): `enable` sürücü
/// etkin mi (`<p>_oe` / `<p>_drive_low`), `data` sürülen değer
/// (`<p>_out`, yalnız `inout`). `p.released` = `!enable`,
/// `p.driving` = `enable`; SV'de `assign p = enable ? data : 'z`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BidirRegs {
    pub enable: String,
    pub data: Option<String>,
}

/// Çift yönlü port yöntemleri (ADR-0051): `p.drive(v)` (inout),
/// `p.drive_low()` (opendrain), `p.release()`, `p.read()`.
pub const BIDIR_DRIVE: &str = "drive";
pub const BIDIR_DRIVE_LOW: &str = "drive_low";
pub const BIDIR_RELEASE: &str = "release";
pub const BIDIR_READ: &str = "read";
/// Kontrat / ifade sanal alanları: `p.released`, `p.driving`.
pub const BIDIR_RELEASED: &str = "released";
pub const BIDIR_DRIVING: &str = "driving";

#[derive(Debug, Clone)]
pub struct FnDecl {
    pub name: Name,
    pub generics: Vec<GenericParam>,
    pub params: Vec<Param>,
    pub return_ty: Option<Idx<TypeRef>>,
    pub contracts: Vec<Contract>,
    pub body: Idx<Block>,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub span: Span,
    pub name: Name,
    pub ty: Idx<TypeRef>,
}

#[derive(Debug, Clone)]
pub struct StructDecl {
    pub name: Name,
    /// `struct port` — bundle / port grubu (ADR-0039): modül portu olarak
    /// kullanıldığında parser düz portlara açar.
    pub is_port: bool,
    pub generics: Vec<GenericParam>,
    pub fields: Vec<StructField>,
}

#[derive(Debug, Clone)]
pub struct StructField {
    pub span: Span,
    pub attrs: Vec<Attribute>,
    pub doc: Option<String>,
    /// `struct port` alanının yönü (`in`/`out`, ADR-0039); sıradan
    /// struct alanlarında `None`.
    pub direction: Option<PortDir>,
    pub name: Name,
    pub ty: Idx<TypeRef>,
    /// `struct port` alanındaki `@DomainName` anotasyonu (ADR-0039).
    pub domain: Option<Name>,
}

#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub name: Name,
    pub generics: Vec<GenericParam>,
    /// `enum State : bits<2>` — temel tip.
    pub repr: Option<Idx<TypeRef>>,
    pub variants: Vec<EnumVariant>,
}

#[derive(Debug, Clone)]
pub struct EnumVariant {
    pub span: Span,
    pub doc: Option<String>,
    pub name: Name,
    pub data: VariantData,
    /// `Idle = 0` açık değer.
    pub discriminant: Option<Idx<Expr>>,
}

#[derive(Debug, Clone)]
pub enum VariantData {
    Unit,
    Tuple(Vec<Idx<TypeRef>>),
    Struct(Vec<StructField>),
}

#[derive(Debug, Clone)]
pub struct ConstDecl {
    pub name: Name,
    pub ty: Idx<TypeRef>,
    pub value: Idx<Expr>,
}

#[derive(Debug, Clone)]
pub struct TypeAlias {
    pub name: Name,
    pub generics: Vec<GenericParam>,
    pub target: Idx<TypeRef>,
}

#[derive(Debug, Clone)]
pub struct ExternDecl {
    pub name: Name,
    pub generics: Vec<GenericParam>,
    pub ports: Vec<Port>,
}

/// `test "ad" { ... }` bloğu (ADR-0033). Gövde donanım değil doğrusal
/// betik olduğundan modül deyim arenalarını kullanmaz; kendi küçük
/// deyim/ifade türlerini taşır.
#[derive(Debug, Clone)]
pub struct TestDecl {
    /// String literal içeriği (tırnaklar hariç), ör. `counter increments`.
    pub name: String,
    pub name_span: Span,
    pub stmts: Vec<TestStmt>,
}

impl TestDecl {
    /// Cargo biçimli raporda görünen ad: boşluklar `_` olur.
    pub fn display_name(&self) -> String {
        self.name.replace(' ', "_")
    }
}

/// Test gövdesi deyimi (grammar-full.ebnf TestStmt).
#[derive(Debug, Clone)]
pub enum TestStmt {
    /// `let dut = Counter { };`
    LetDut {
        span: Span,
        name: Name,
        module: Name,
    },
    /// `dut.port = <ifade>;` — struct portunda alan yolu da olabilir:
    /// `dut.p.a = 3;` (`fields = [a]`, ADR-0077).
    SetPort {
        span: Span,
        dut: Name,
        port: Name,
        fields: Vec<Name>,
        value: TestExpr,
    },
    /// `step(1);`, `reset();`, `assert_eq(a, b);` ...
    Call {
        span: Span,
        func: Name,
        args: Vec<TestExpr>,
    },
    /// `let expected = [0x63, 0x7c];`, `let rom = read_hex("a.hex");`,
    /// `let n = 4;` — test yerel değişkeni (ADR-0058).
    LetVar {
        span: Span,
        name: Name,
        value: TestExpr,
    },
    /// `for i in 0..16 { ... }` — çalışma zamanı döngüsü (ADR-0058);
    /// `end` dışlayıcıdır.
    For {
        span: Span,
        var: Name,
        start: TestExpr,
        end: TestExpr,
        body: Vec<TestStmt>,
    },
}

/// Test gövdesi ifadesi (grammar-full.ebnf TestExpr).
#[derive(Debug, Clone)]
pub struct TestExpr {
    pub span: Span,
    pub kind: TestExprKind,
}

#[derive(Debug, Clone)]
pub enum TestExprKind {
    Int(u64),
    Bool(bool),
    /// `dut.port` okuması.
    PortRead {
        dut: Name,
        port: Name,
    },
    /// Yerel değişken ya da döngü sayacı (ADR-0058).
    Var(Name),
    /// `State::Idle` — enum varyantının kodu (ADR-0074).
    Variant {
        enum_name: Name,
        variant: Name,
    },
    /// `"hello.hex"` — yalnız `read_hex` argümanı olarak anlamlıdır.
    Str(String),
    /// `[0x63, 0x7c, 0x77]`
    Array(Vec<TestExpr>),
    /// `expected[i]`
    Index {
        base: Name,
        index: Box<TestExpr>,
    },
    /// `dut.cpu.imem` — alt örnek üzerinden bellek yolu; yalnız
    /// `load` hedefi olarak anlamlıdır.
    MemberPath {
        dut: Name,
        path: Vec<Name>,
    },
    Unary {
        op: TestUnOp,
        operand: Box<TestExpr>,
    },
    Binary {
        op: TestBinOp,
        lhs: Box<TestExpr>,
        rhs: Box<TestExpr>,
    },
    /// Değer döndüren yerleşik: `read_hex("a.hex")`, `len(rom)`.
    Call {
        func: Name,
        args: Vec<TestExpr>,
    },
    /// `P { a: 1, b: true }` — struct portuna bütün yazma ve bütün
    /// karşılaştırma değeri (ADR-0077).
    StructLit {
        name: Name,
        fields: Vec<(Name, TestExpr)>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestUnOp {
    /// `!x` — mantıksal değil (0 → 1, diğer → 0).
    Not,
}

/// Test ifadesi ikili operatörleri; hepsi 64 bit işaretsiz üzerinde
/// çalışır, karşılaştırma ve mantıksal olanlar 0/1 üretir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestBinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    LogAnd,
    LogOr,
}

#[derive(Debug, Clone)]
pub struct DomainDecl {
    pub name: Name,
    pub fields: Vec<DomainField>,
}

#[derive(Debug, Clone)]
pub struct DomainField {
    pub span: Span,
    pub key: DomainKey,
    pub value: DomainValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainKey {
    Clock,
    Frequency,
    Reset,
    ResetCycles,
    ResetSequence,
    /// `trust_level = secret | confidential | public` (ADR-0052).
    TrustLevel,
    /// Bilinmeyen anahtar — W0020 uyarısı.
    Unknown(Name),
}

#[derive(Debug, Clone)]
pub enum DomainValue {
    ClockEdge(ClockEdge),
    Reset(ResetSpec),
    Trust(TrustLevel),
    Literal(Idx<Expr>),
    Bool(bool),
    Error,
}

/// Güven seviyesi (ADR-0052): sıralama `Public < Confidential < Secret`.
/// Bilgi yalnız eşit ya da daha yüksek seviyeye akabilir; yüksekten
/// düşüğe akış E3009'dur, tek meşru yol `declassify`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrustLevel {
    Public,
    Confidential,
    Secret,
}

impl TrustLevel {
    /// Kaynak yazımı: `secret` / `confidential` / `public`.
    pub fn as_str(self) -> &'static str {
        match self {
            TrustLevel::Public => "public",
            TrustLevel::Confidential => "confidential",
            TrustLevel::Secret => "secret",
        }
    }

    /// Kaynak yazımından seviye; tanınmayan metin `None`.
    pub fn parse(text: &str) -> Option<TrustLevel> {
        match text {
            "public" => Some(TrustLevel::Public),
            "confidential" => Some(TrustLevel::Confidential),
            "secret" => Some(TrustLevel::Secret),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockEdge {
    Posedge,
    Negedge,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResetSpec {
    pub sync: ResetSync,
    pub polarity: ResetPolarity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetSync {
    Sync,
    Async,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetPolarity {
    ActiveHigh,
    ActiveLow,
}

// ═══ Kontrat ve nitelik ═══════════════════════════════════════════

#[derive(Debug, Clone)]
pub struct Contract {
    pub span: Span,
    pub kind: ContractKind,
    pub expr: Idx<Expr>,
    /// Derleyicinin ürettiği kontratın kökeni (ADR-0050 Handshake,
    /// ADR-0044 @mmio, ADR-0066 FSM/sayaç); kullanıcı kontratında None.
    pub auto: Option<AutoOrigin>,
}

/// Otomatik kontratın kökeni: kullanıcı yazmadığı kontratın nereden
/// geldiğini görmelidir ("generated from", ADR-0066).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoOrigin {
    pub rule: AutoRule,
    /// Kontratın Volt sözdizimiyle metni — kaynakta yazılı değildir.
    pub text: String,
    /// Kökenin kısa anlatımı (`match on state_r`, `Handshake port tx`).
    pub subject: String,
    /// Kontratı doğuran yapının konumu (match, sınır karşılaştırması,
    /// port bildirimi, `@mmio` niteliği).
    pub from: Span,
    /// Cover'ın yapısal erişilebilirliği (ADR-0086): sayaç sarması ve FSM
    /// geçiş/durum cover'ı için tanıyıcı hesaplar; `volt verify --mode
    /// cover` ulaşılamayan otomatik cover'ı yalnız `Never` ise E5001 sayar.
    pub reach: AutoReach,
}

/// Otomatik cover'ın reset'ten itibaren yapısal erişilebilirliği
/// (ADR-0086). Girişler her kenarda en elverişli seçilir; register'ın
/// kendi yazmaları dışındaki koşullar yok sayılır — `AtLeast` bir ALT
/// sınırdır, `Never` bir kanıttır.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AutoReach {
    /// Bilinmiyor (cover değil ya da çözümleme yok).
    #[default]
    Unknown,
    /// Reset bırakıldıktan sonra en az bu kadar saat kenarı gerekir.
    AtLeast(u32),
    /// Resetten ulaşılamaz: kaynak durum hiçbir yoldan girilmez.
    Never,
}

/// Otomatik kontrat kuralı.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoRule {
    /// ADR-0050: valid/ready tutma ve veri kararlılığı.
    Handshake,
    /// ADR-0044: register haritası kontratları.
    Mmio,
    /// ADR-0066 F2: FSM durumu erişilebilir.
    FsmState,
    /// ADR-0066 F3: FSM geçişi kullanılabilir.
    FsmTransition,
    /// ADR-0074 (ADR-0066 F1): enum FSM durumu geçerli bir varyant.
    FsmValid,
    /// ADR-0066 C2: açık sınırlı sayaç sınırı aşmaz.
    CounterBound,
    /// ADR-0066 C3: sayacın sarma noktasına ulaşılır.
    CounterWrap,
}

impl AutoRule {
    /// Raporlardaki İngilizce etiket (makine-okur test çıktısı).
    pub fn label(self) -> &'static str {
        match self {
            AutoRule::Handshake => "Handshake protocol",
            AutoRule::Mmio => "@mmio register map",
            AutoRule::FsmState => "FSM state",
            AutoRule::FsmTransition => "FSM transition",
            AutoRule::FsmValid => "FSM state valid",
            AutoRule::CounterBound => "counter bound",
            AutoRule::CounterWrap => "counter wrap",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContractKind {
    Requires,
    Ensures,
    Invariant,
    Cover,
    Assert,
    Assume,
}

#[derive(Debug, Clone)]
pub struct Attribute {
    pub span: Span,
    pub name: Name,
    pub args: Vec<AttrArg>,
}

#[derive(Debug, Clone)]
pub enum AttrArg {
    /// `@budget(lut = 5000)`
    Named { name: Name, value: Idx<Expr> },
    /// `@synthesis_target(asic)`
    Positional(Idx<Expr>),
}

// ═══ Generics ═════════════════════════════════════════════════════

#[derive(Debug, Clone)]
pub struct GenericParam {
    pub span: Span,
    pub kind: GenericParamKind,
}

#[derive(Debug, Clone)]
pub enum GenericParamKind {
    /// `<T: Bound + Other>`
    Type { name: Name, bounds: Vec<Path> },
    /// `<const N: u32>`
    Const { name: Name, ty: Idx<TypeRef> },
}

#[derive(Debug, Clone)]
pub enum GenericArg {
    Type(Idx<TypeRef>),
    Const(Idx<Expr>),
}

// ═══ Tip referansları ═════════════════════════════════════════════

#[derive(Debug, Clone)]
pub struct TypeRef {
    pub span: Span,
    pub kind: TypeRefKind,
}

#[derive(Debug, Clone)]
pub enum TypeRefKind {
    Bool,
    Clock,
    /// `reset` veya `reset(sync, active_high)`.
    Reset(Option<ResetSpec>),
    UInt(u8),
    SInt(u8),
    /// `bits<N>` — N derleme zamanı ifadesi.
    Bits(Idx<Expr>),
    /// `uint<N>` / `sint<N>` — genişliği derleme zamanı ifadesi olan
    /// tam sayı (ADR-0041). Çözümleme yolu `bits<N>` ile aynıdır;
    /// `u8`/`i16` sabit ailesinin generic parametreli eşi.
    UIntN(Idx<Expr>),
    SIntN(Idx<Expr>),
    Trit,
    /// `[T; N]`
    Array {
        elem: Idx<TypeRef>,
        len: Idx<Expr>,
    },
    /// `(T, U)`
    Tuple(Vec<Idx<TypeRef>>),
    /// Kullanıcı tanımlı: Path + generic argümanlar.
    Path {
        path: Path,
        args: Vec<GenericArg>,
    },
    /// Hata kurtarma.
    Error,
}

// ═══ Deyimler ═════════════════════════════════════════════════════

#[derive(Debug, Clone)]
pub struct Stmt {
    pub span: Span,
    pub attrs: Vec<Attribute>,
    pub kind: StmtKind,
}

#[derive(Debug, Clone)]
pub enum StmtKind {
    Reg(RegDecl),
    Let(LetDecl),
    Wire(WireDecl),
    Instance(InstanceDecl),
    On(OnBlock),
    Comb(Idx<Block>),
    Assign(AssignStmt),
    For(ForStmt),
    Expr(Idx<Expr>),
    Error,
}

#[derive(Debug, Clone)]
pub struct RegDecl {
    pub name: Name,
    /// `reg(clk)` — açık domain; None ise çıkarım yapılır.
    pub domain: Option<Name>,
    pub ty: Option<Idx<TypeRef>>,
    pub init: Idx<Expr>,
}

#[derive(Debug, Clone)]
pub struct LetDecl {
    pub name: Name,
    pub ty: Option<Idx<TypeRef>>,
    /// `let x : T @Alan = e` — denetlenen saat alanı açıklaması (ADR-0088);
    /// değerin alanıyla çelişirse E3001.
    pub domain: Option<Name>,
    pub value: Idx<Expr>,
}

#[derive(Debug, Clone)]
pub struct WireDecl {
    pub name: Name,
    pub ty: Idx<TypeRef>,
    /// `wire x : T @Alan` — denetlenen saat alanı açıklaması (ADR-0088).
    pub domain: Option<Name>,
}

/// `let u = Uart { clk: clk }` — grammar-full.ebnf §19 [N3]:
/// geri izleme değil, '=' sonrası yapı literali görülünce
/// yeniden sınıflandırma.
#[derive(Debug, Clone)]
pub struct InstanceDecl {
    pub name: Name,
    pub module_path: Path,
    pub generic_args: Vec<GenericArg>,
    pub bindings: Vec<PortBinding>,
}

#[derive(Debug, Clone)]
pub struct PortBinding {
    pub span: Span,
    pub port_name: Name,
    /// Bağlanan değer. `clk` kısayolunu ayrıştırıcı `clk: clk`'ye açar
    /// (değer, port adının aralığında `Path(clk)`): sonraki geçişler
    /// değersiz bağlama görmez (#204).
    pub value: Idx<Expr>,
}

#[derive(Debug, Clone)]
pub struct OnBlock {
    pub trigger: OnTrigger,
    pub body: Idx<Block>,
}

#[derive(Debug, Clone)]
pub enum OnTrigger {
    /// `on clk`
    Clock(Name),
    /// `on clk.reset`
    Reset(Name),
    Error,
}

#[derive(Debug, Clone)]
pub struct AssignStmt {
    pub lhs: LValue,
    pub rhs: Idx<Expr>,
}

/// `for i in 0..N { ... }` — yalnız derleme zamanı (generate) döngüsü;
/// açma F2'de yapılır, burada yalnız ayrıştırılır.
#[derive(Debug, Clone)]
pub struct ForStmt {
    pub var: Name,
    pub start: Idx<Expr>,
    pub end: Idx<Expr>,
    pub body: Idx<Block>,
}

#[derive(Debug, Clone)]
pub struct LValue {
    pub span: Span,
    pub base: Name,
    pub suffixes: Vec<LValueSuffix>,
}

#[derive(Debug, Clone)]
pub enum LValueSuffix {
    /// `x[3]`
    Index(Idx<Expr>),
    /// `x[7:4]`
    Range { hi: Idx<Expr>, lo: Idx<Expr> },
    /// `x[i +: W]` / `x[i -: W]` (ADR-0035)
    PartSelect {
        start: Idx<Expr>,
        width: Idx<Expr>,
        ascending: bool,
    },
    /// `x.field`
    Field(Name),
}

// ═══ Bloklar ══════════════════════════════════════════════════════

#[derive(Debug, Clone)]
pub struct Block {
    pub span: Span,
    pub stmts: Vec<BlockStmt>,
    /// Fonksiyon gövdesinde son ifade → dönüş değeri.
    pub tail: Option<Idx<Expr>>,
    /// Sıralı mı kombinasyonel mi — parser bağlamdan doldurur.
    pub context: BlockContext,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockContext {
    /// `on ... { }` içinde — '<=' zorunlu.
    Sequential,
    /// `comb { }` / `for { }` içinde — '=' zorunlu.
    Combinational,
    /// `fn` gövdesi — donanım ataması yok.
    Function,
}

#[derive(Debug, Clone)]
pub enum BlockStmt {
    /// `x <= expr`
    NonBlockAssign {
        lhs: LValue,
        rhs: Idx<Expr>,
        span: Span,
    },
    /// `x = expr`
    BlockAssign {
        lhs: LValue,
        rhs: Idx<Expr>,
        span: Span,
    },
    If(IfStmt),
    Match(MatchStmt),
    Let(LetDecl),
    For(ForStmt),
    Error,
}

#[derive(Debug, Clone)]
pub struct IfStmt {
    pub span: Span,
    pub cond: Idx<Expr>,
    pub then_block: Idx<Block>,
    pub else_branch: Option<ElseBranch>,
}

#[derive(Debug, Clone)]
pub enum ElseBranch {
    Block(Idx<Block>),
    If(Box<IfStmt>),
}

#[derive(Debug, Clone)]
pub struct MatchStmt {
    pub span: Span,
    pub scrutinee: Idx<Expr>,
    pub arms: Vec<MatchArm>,
}

#[derive(Debug, Clone)]
pub struct MatchArm {
    pub span: Span,
    pub pattern: Idx<Pattern>,
    /// `Some(x) if x > 0 =>`
    pub guard: Option<Idx<Expr>>,
    pub body: MatchArmBody,
}

#[derive(Debug, Clone)]
pub enum MatchArmBody {
    Block(Idx<Block>),
    Expr(Idx<Expr>),
}

// ═══ Desenler ═════════════════════════════════════════════════════

#[derive(Debug, Clone)]
pub struct Pattern {
    pub span: Span,
    pub kind: PatternKind,
}

#[derive(Debug, Clone)]
pub enum PatternKind {
    /// `_`
    Wildcard,
    /// `42`, `true`, sabit adı `LIMIT` — değerle karşılaştırılan ifade.
    /// Volt'ta bağlama deseni yok: çıplak ad bir değerdir (ADR-0085).
    Literal(Idx<Expr>),
    /// `State::Idle` veya `Some(x)`
    Path {
        path: Path,
        args: Option<PatternArgs>,
    },
    /// `(a, b)`
    Tuple(Vec<Idx<Pattern>>),
    /// `A | B`
    Or(Vec<Idx<Pattern>>),
    Error,
}

#[derive(Debug, Clone)]
pub enum PatternArgs {
    Tuple(Vec<Idx<Pattern>>),
    Struct(Vec<FieldPattern>),
}

#[derive(Debug, Clone)]
pub struct FieldPattern {
    pub span: Span,
    pub name: Name,
    /// `Foo { x }` kısayolunda None.
    pub pattern: Option<Idx<Pattern>>,
}

// ═══ İfadeler ═════════════════════════════════════════════════════

#[derive(Debug, Clone)]
pub struct Expr {
    pub span: Span,
    pub kind: ExprKind,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    IntLit {
        value: u128,
        suffix: Option<IntSuffix>,
        base: NumBase,
    },
    BoolLit(bool),
    StringLit(String),
    Path(Path),
    Binary {
        op: BinOp,
        lhs: Idx<Expr>,
        rhs: Idx<Expr>,
    },
    Unary {
        op: UnOp,
        operand: Idx<Expr>,
    },
    Index {
        base: Idx<Expr>,
        index: Idx<Expr>,
    },
    Range {
        base: Idx<Expr>,
        hi: Idx<Expr>,
        lo: Idx<Expr>,
    },
    /// `x[i +: W]` / `x[i -: W]` — SV indexed part-select (ADR-0035).
    /// `ascending: true` → `+:` (i'den yukarı), `false` → `-:` (i'den aşağı).
    PartSelect {
        base: Idx<Expr>,
        start: Idx<Expr>,
        width: Idx<Expr>,
        ascending: bool,
    },
    Field {
        base: Idx<Expr>,
        field: Name,
    },
    Call {
        callee: Idx<Expr>,
        args: Vec<Idx<Expr>>,
    },
    Cast {
        expr: Idx<Expr>,
        ty: Idx<TypeRef>,
    },
    If {
        cond: Idx<Expr>,
        then_expr: Idx<Expr>,
        else_expr: Idx<Expr>,
    },
    Match {
        scrutinee: Idx<Expr>,
        arms: Vec<MatchArm>,
    },
    StructLit {
        path: Path,
        fields: Vec<FieldInit>,
    },
    ArrayLit(ArrayLitKind),
    TupleLit(Vec<Idx<Expr>>),
    /// `{a, b, ...}` bit birleştirmesi, MSB'den LSB'ye. Kaynakta
    /// yazılamaz: yalnız SV üretiminin struct indirgemesi (ADR-0077 Karar
    /// 5) kurar — bütün-struct `==`/`!=` ve `p as uN`. Her öğe yaprağın
    /// bildirilen tipini taşır (boyutsuz literal yaprağı o genişlikte
    /// yazılır). Ayrıştırıcı ve anlamsal aşamalar bu düğümü hiç görmez.
    Concat(Vec<(Idx<Expr>, Idx<TypeRef>)>),
    /// `todo!("mesaj")` — tip kontrolünden geçer, sim'de durur.
    Todo {
        message: Option<String>,
    },
    /// Hata kurtarma.
    Error,
}

#[derive(Debug, Clone)]
pub enum ArrayLitKind {
    /// `[a, b, c]`
    List(Vec<Idx<Expr>>),
    /// `[değer; adet]`
    Repeat { value: Idx<Expr>, count: Idx<Expr> },
}

#[derive(Debug, Clone)]
pub struct FieldInit {
    pub span: Span,
    pub name: Name,
    /// Alanın değeri. `Foo { x }` kısayolunu ayrıştırıcı `Foo { x: x }`'e
    /// açar (değer, alan adının aralığında `Path(x)`): sonraki geçişler
    /// değersiz alan görmez (#204).
    pub value: Idx<Expr>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumBase {
    Dec,
    Hex,
    Bin,
    Oct,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntSuffix {
    U8,
    U16,
    U32,
    U64,
    I8,
    I16,
    I32,
    I64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    Or,
    /// `a -> b` — mantıksal implikasyon, `!a || b` (ADR-0034).
    Imp,
}

impl BinOp {
    /// E0010 kontrolü için.
    pub fn is_comparison(self) -> bool {
        matches!(
            self,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge
        )
    }

    /// S-ifade dökümü ve hata mesajları için.
    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::BitAnd => "&",
            BinOp::BitOr => "|",
            BinOp::BitXor => "^",
            BinOp::Shl => "<<",
            BinOp::Shr => ">>",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Gt => ">",
            BinOp::Le => "<=",
            BinOp::Ge => ">=",
            BinOp::And => "&&",
            BinOp::Or => "||",
            BinOp::Imp => "->",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    /// `!x` — mantıksal değilleme
    Not,
    /// `~x` — bit değilleme
    BitNot,
    /// `-x` — negatifleme
    Neg,
}

impl UnOp {
    pub fn symbol(self) -> &'static str {
        match self {
            UnOp::Not => "!",
            UnOp::BitNot => "~",
            UnOp::Neg => "-",
        }
    }
}
