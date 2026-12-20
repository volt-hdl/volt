//! RTL ara temsili (IR) — Aşama 2'nin ilk adımı: bildirimler (ADR-0171,
//! ADR-0186; tasarım notu `docs/design/rtl-ir-taslagi.md` §6, §7, §8).
//!
//! Bu adımda IR'de tasarımın modülleri ve her modülün kaynakta bildirilen
//! sinyalleri (port, `wire`, `reg`, modül düzeyi `let`) vardır. Her sinyal
//! üç bilgiyi ayrı alanlarda taşır (G2): değer kümesi ([`ValueSet`], tipin
//! anlamı), kodlama ([`Encoding`], o değer kümesinin donanımdaki temsili,
//! ADR-0139 §2) ve köken ([`Origin`]). Süreçler, ifadeler, sabitler, saat
//! alanları, köprüler ve reset senkronizörleri sonraki adımlarındır.
//!
//! IR'yi bu aşamada kimse okumaz (ADR-0171 §1.1). [`build`] (kurucu) ve
//! [`verify`] (doğrulayıcı) yalnız testte koşar: crate yalnız volt-driver'ın
//! `[dev-dependencies]`'indedir, kullanıcı ikilisine girmez (ADR-0136 §4).
//! Üreticinin bildirdiği genişliklerle karşılaştırma IR gölgesidir
//! (`crates/volt-driver/tests/ir_shadow_tests.rs`, üreticinin `ir-shadow`
//! özelliği). Bir tasarım dosyasında elle denetim, kaynaktan:
//!
//! ```text
//! cargo run -p volt-driver --example ir_check -- path/to/top.volt
//! ```
//!
//! IR'nin genel tipleri volt-ast ve volt-hir tiplerini dışa açmaz (ADR-0136
//! §3); yalnız kurucunun girdisi onlardır.

mod build;
mod verify;

pub use build::{build, Built, Unbuilt, UnbuiltReason};
pub use verify::{verify, Rule, Violation};

use volt_span::Span;

/// Değer kümesinin kimliği: [`Design::value_sets`]'te indeks. Aynı değer
/// kümesi tek kimlik alır (kurucu içselleştirir).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ValueSetId(pub u32);

/// Kodlamanın kimliği: [`Design::encodings`]'te indeks. Aynı kodlama tek
/// kimlik alır.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EncodingId(pub u32);

/// Enum tanımının kimliği: [`Design::enums`]'ta indeks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EnumId(pub u32);

/// Struct tanımının kimliği: [`Design::structs`]'ta indeks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StructId(pub u32);

/// Bir derleme biriminin tasarımı.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Design {
    /// Modüller, kaynaktaki sırayla. Örneklenmemiş generic şablon modül
    /// değildir (parametrelerinin değeri yok; ADR-0111).
    pub modules: Vec<Module>,
    pub value_sets: Vec<ValueSet>,
    pub encodings: Vec<Encoding>,
    pub enums: Vec<EnumDef>,
    pub structs: Vec<StructDef>,
}

impl Design {
    pub fn value_set(&self, id: ValueSetId) -> Option<&ValueSet> {
        self.value_sets.get(id.0 as usize)
    }

    pub fn encoding(&self, id: EncodingId) -> Option<&Encoding> {
        self.encodings.get(id.0 as usize)
    }

    pub fn enum_def(&self, id: EnumId) -> Option<&EnumDef> {
        self.enums.get(id.0 as usize)
    }

    pub fn struct_def(&self, id: StructId) -> Option<&StructDef> {
        self.structs.get(id.0 as usize)
    }

    pub fn module(&self, name: &str) -> Option<&Module> {
        self.modules.iter().find(|m| m.name == name)
    }
}

/// Değer kümesi: tipin anlamı (ADR-0139 §1). Genişlik burada değer
/// aralığıdır, tel sayısı değil. Esnek aralık (ADR-0025) yoktur: kurucu
/// tip denetiminin seçtiği somut tipi yazar.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ValueSet {
    Bool,
    /// {-1, 0, +1} (ADR-0003).
    Trit,
    UInt {
        width: u32,
    },
    SInt {
        width: u32,
    },
    Bits {
        width: u32,
    },
    Enum(EnumId),
    Struct(StructId),
    Array {
        elem: ValueSetId,
        len: u32,
    },
    Clock,
    /// `None`: türü yazılmamış `reset` (ADR-0065).
    Reset(Option<ResetSpec>),
}

/// Reset türü (ADR-0065).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ResetSpec {
    pub sync: ResetSync,
    pub polarity: ResetPolarity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResetSync {
    Sync,
    Async,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResetPolarity {
    ActiveHigh,
    ActiveLow,
}

/// Birim varyantlı enum (ADR-0074): ad ve varyantların kodları, bildirim
/// sırasıyla (tip denetiminin `enum_layout` sonucu).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumDef {
    pub name: String,
    pub codes: Vec<i128>,
}

/// Düz struct (ADR-0077): ad ve alanlar, bildirim sırasıyla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructDef {
    pub name: String,
    pub fields: Vec<(String, ValueSetId)>,
}

/// Kodlama: değer kümesinin bu hedefteki temsili (ADR-0139 §2). Kurucu onu
/// volt-ast'in kodlama katmanından doldurur (`Scalar`, `trit_code`,
/// `enum_layout`, `struct_layout`; tasarım notu §10.13, karar A).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Encoding {
    /// Tel sayısı, 1..=`MAX_WIDTH` (V18).
    pub width: u32,
    pub interp: Interp,
    pub layout: Layout,
}

/// Bit deseninin sayı olarak yorumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Interp {
    Unsigned,
    TwosComplement,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Layout {
    /// `bits`, `uN`, `iN`, `bool`, `clock`, `reset`.
    Plain,
    /// Trit'in kodları (ADR-0062; `volt_ast::trit_code`).
    TritCodes { pos: u32, zero: u32, neg: u32 },
    /// Enum'un kodları [`EnumDef::codes`]'ta (ADR-0074).
    EnumCodes(EnumId),
    /// Alanlar bitişik yuvalarda (ADR-0077 Karar 3).
    PackedStruct(Vec<FieldSlot>),
    /// Paketli dizi: port, tel ve struct alanı (ADR-0056), eleman 0 LSB'de.
    PackedArray { elem: EncodingId, len: u32 },
    /// Paketsiz dizi: dizi tipli register (ADR-0035; #443).
    UnpackedArray { elem: EncodingId, len: u32 },
}

/// Struct alanının yuvası: `[lsb + genişlik - 1 : lsb]`, genişlik alanın
/// kodlamasından.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FieldSlot {
    pub name: String,
    pub lsb: u32,
    pub encoding: EncodingId,
}

/// Bir modül ve kaynakta bildirilen sinyalleri.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    pub name: String,
    /// Önce portlar (port sırasıyla), sonra gövdenin `wire`, `reg` ve
    /// `let` bildirimleri (gövde sırasıyla).
    pub signals: Vec<Signal>,
    pub origin: Origin,
}

/// Kaynakta bildirilen bir sinyal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signal {
    /// Kaynaktaki ad (ayrıştırıcının açılımlarından sonra: modül düzeyi
    /// `for`'un ve bundle'ın adları, ADR-0056, ADR-0039).
    pub src_name: String,
    pub value_set: ValueSetId,
    pub encoding: EncodingId,
    pub kind: SignalKind,
    pub origin: Origin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalKind {
    /// `position`: modülün port listesindeki sıra, 0'dan (D4).
    Port {
        dir: Dir,
        position: u32,
    },
    Wire,
    Let,
    Reg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    In,
    Out,
    InOut,
    OpenDrain,
}

/// Köken (G5): bildirimin adının konumu. Açılım zinciri (`expansion`)
/// açılım arenasıyla gelir (Aşama 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Origin {
    pub span: Span,
}
