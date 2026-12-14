//! Tip gösterimi ve interning arena'sı (docs/spec/type-inference.md §1).
//!
//! Aynı tip her zaman aynı `TypeId`'yi alır (interning); eşitlik ucuz bir
//! sayı karşılaştırmasıdır. `Ty::Error` kaskad hata bastırma içindir —
//! her tiple uyumlu sayılır ve yeni hata üretmez. `Ty::IntLit` soneksiz
//! tam sayı literalinin geçici tipidir; bağlamdan çözülür (§4).

use std::collections::HashMap;

use volt_ast::bit_width::Scalar;
use volt_ast::trit_code;

/// Arena'daki bir tipin opak kimliği.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TypeId(u32);

/// Kullanıcı tanımlı struct — `DefId.0` taşır.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StructId(pub u32);

/// Kullanıcı tanımlı enum — `DefId.0` taşır.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EnumId(pub u32);

/// Örneklenen modül — `DefId.0` taşır.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ModuleId(pub u32);

/// Sıfırlama senkronluğu (volt-ast eşleniğinin HIR yansıması;
/// `Ty` Hash gerektirdiği için burada yinelenir).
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ResetSpec {
    pub sync: ResetSync,
    pub polarity: ResetPolarity,
}

impl From<volt_ast::ResetSpec> for ResetSpec {
    fn from(spec: volt_ast::ResetSpec) -> Self {
        ResetSpec {
            sync: match spec.sync {
                volt_ast::ResetSync::Sync => ResetSync::Sync,
                volt_ast::ResetSync::Async => ResetSync::Async,
                volt_ast::ResetSync::None => ResetSync::None,
            },
            polarity: match spec.polarity {
                volt_ast::ResetPolarity::ActiveHigh => ResetPolarity::ActiveHigh,
                volt_ast::ResetPolarity::ActiveLow => ResetPolarity::ActiveLow,
            },
        }
    }
}

/// Tip denetiminin çözdüğü reset türü, sözdizimi katmanının diliyle
/// (`port_class`, #234): reset alanı denetimi alan bildirimiyle onu
/// karşılaştırır.
impl From<ResetSpec> for volt_ast::ResetSpec {
    fn from(spec: ResetSpec) -> Self {
        volt_ast::ResetSpec {
            sync: match spec.sync {
                ResetSync::Sync => volt_ast::ResetSync::Sync,
                ResetSync::Async => volt_ast::ResetSync::Async,
                ResetSync::None => volt_ast::ResetSync::None,
            },
            polarity: match spec.polarity {
                ResetPolarity::ActiveHigh => volt_ast::ResetPolarity::ActiveHigh,
                ResetPolarity::ActiveLow => volt_ast::ResetPolarity::ActiveLow,
            },
        }
    }
}

/// Volt tip evreni (type-inference.md §1).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Ty {
    /// Tek bit mantıksal.
    Bool,
    /// İşaretsiz tam sayı — width bit.
    UInt { width: u16 },
    /// İşaretli tam sayı — width bit (işaret dahil).
    SInt { width: u16 },
    /// Ham bit vektörü — aritmetik YOK.
    Bits { width: u16 },
    /// Dengeli üçlü {-1, 0, +1} — depolama 2 bit.
    Trit,
    /// Saat sinyali.
    Clock,
    /// Sıfırlama sinyali; `None` anotasyonsuz `reset` demektir.
    Reset { spec: Option<ResetSpec> },
    /// Sabit uzunluklu dizi.
    Array { elem: TypeId, len: u32 },
    /// Demet.
    Tuple(Vec<TypeId>),
    /// Kullanıcı tanımlı struct.
    Struct(StructId),
    /// Kullanıcı tanımlı enum.
    Enum(EnumId),
    /// Modül örneği (port erişimi için).
    Instance(ModuleId),
    /// Yerleşik stdlib primitifi örneği (ADR-0027/0029): AsyncFifo vb.
    /// `data`, `T` generic argümanının çözülmüş tipidir; `dim`, sabit
    /// generic argümandır (DEPTH/WIDTH/LEN/N — yoksa 0). Alan erişimi
    /// port tablosundan tiplenir.
    Builtin {
        prim: volt_ast::builtin::BuiltinPrim,
        data: TypeId,
        dim: u32,
    },
    /// L1 zamanlama sarmalayıcısı (ADR-0037): `Delayed<T, N>` — değer,
    /// boru hattına girişten `cycles` çevrim sonra geçerlidir. Yüzey
    /// yazımı parser'da iç tipe indirgenir (SV üretimi görmez); bu
    /// varyant timing geçidinin gecikmeli tip gösterimidir.
    Delayed { inner: TypeId, cycles: u16 },
    /// Boyutlandırılmamış tamsayı literali — bağlamdan belirlenir.
    IntLit,
    /// Aritmetik genişleme sonucu (ADR-0025): `[lo, hi]` aralığındaki her
    /// genişliğe uyarlanabilir işaretsiz değer. `hi` doğal (genişlemiş)
    /// genişliktir, `lo` işlem genişliğidir; taşma bitleri hedefe göre
    /// atılabilir (sayaç deseni: `count <= count + 1`).
    UIntFlex { lo: u16, hi: u16 },
    /// `UIntFlex`'in işaretli eşleniği.
    SIntFlex { lo: u16, hi: u16 },
    /// Hata kurtarma — her tiple uyumlu, kaskad bastırır.
    Error,
}

/// Interning arena'sı: aynı `Ty` → aynı `TypeId`.
#[derive(Debug, Default)]
pub struct TypeArena {
    tys: Vec<Ty>,
    interned: HashMap<Ty, TypeId>,
    /// Geçerli kodlamalı enum'ların sinyal genişliği (ADR-0074); kodlama
    /// tablosu tip denetçisinde kurulur, arena yalnız genişliği taşır.
    enum_widths: HashMap<EnumId, u16>,
    /// Geçerli düzenli struct'ların toplam genişliği `W` (ADR-0077 Karar
    /// 3); düzen tip denetçisinde kurulur.
    struct_widths: HashMap<StructId, u32>,
    /// Geçerli düzenli struct'ların alanları ve tipleri, bildirim sırasıyla
    /// (#413): arka uçlar bütün-struct değerin yapraklarının tipini buradan
    /// okur (`TypeckResult::checked_types`).
    struct_fields: HashMap<StructId, Vec<(String, TypeId)>>,
}

impl TypeArena {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn intern(&mut self, ty: Ty) -> TypeId {
        if let Some(&id) = self.interned.get(&ty) {
            return id;
        }
        let id = TypeId(self.tys.len() as u32);
        self.tys.push(ty.clone());
        self.interned.insert(ty, id);
        id
    }

    pub fn ty(&self, id: TypeId) -> &Ty {
        &self.tys[id.0 as usize]
    }

    pub fn error(&mut self) -> TypeId {
        self.intern(Ty::Error)
    }

    pub fn int_lit(&mut self) -> TypeId {
        self.intern(Ty::IntLit)
    }

    pub fn bool_ty(&mut self) -> TypeId {
        self.intern(Ty::Bool)
    }

    pub fn is_error(&self, id: TypeId) -> bool {
        matches!(self.ty(id), Ty::Error)
    }

    pub fn is_int_lit(&self, id: TypeId) -> bool {
        matches!(self.ty(id), Ty::IntLit)
    }

    /// Dejenere aralık (`lo == hi`) somut tipe düşürülür.
    pub fn uint_flex(&mut self, lo: u16, hi: u16) -> TypeId {
        if lo == hi {
            self.intern(Ty::UInt { width: lo })
        } else {
            self.intern(Ty::UIntFlex { lo, hi })
        }
    }

    pub fn sint_flex(&mut self, lo: u16, hi: u16) -> TypeId {
        if lo == hi {
            self.intern(Ty::SInt { width: lo })
        } else {
            self.intern(Ty::SIntFlex { lo, hi })
        }
    }

    /// Tam sayı ailesi görünümü: (işaretli mi, lo, hi). Somut tiplerde
    /// `lo == hi`; genişlik uyumu bu aralıkların kesişimiyle kurulur.
    pub fn int_range(&self, id: TypeId) -> Option<(bool, u16, u16)> {
        match *self.ty(id) {
            Ty::UInt { width } => Some((false, width, width)),
            Ty::SInt { width } => Some((true, width, width)),
            Ty::UIntFlex { lo, hi } => Some((false, lo, hi)),
            Ty::SIntFlex { lo, hi } => Some((true, lo, hi)),
            Ty::Bool
            | Ty::Bits { .. }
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
            | Ty::Error => None,
        }
    }

    /// Esnek aralığı doğal genişlikteki somut tipe indirger.
    pub fn concrete(&mut self, id: TypeId) -> TypeId {
        match *self.ty(id) {
            Ty::UIntFlex { hi, .. } => self.intern(Ty::UInt { width: hi }),
            Ty::SIntFlex { hi, .. } => self.intern(Ty::SInt { width: hi }),
            Ty::Bool
            | Ty::UInt { .. }
            | Ty::SInt { .. }
            | Ty::Bits { .. }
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
            | Ty::Error => id,
        }
    }

    /// Bit seçimi/aralık için taban genişlik (UInt/SInt/Bits; esnek
    /// aralıkta doğal genişlik).
    pub fn width_of(&self, id: TypeId) -> Option<u16> {
        match self.ty(id) {
            Ty::UInt { width } | Ty::SInt { width } | Ty::Bits { width } => Some(*width),
            Ty::UIntFlex { hi, .. } | Ty::SIntFlex { hi, .. } => Some(*hi),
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
            | Ty::Error => None,
        }
    }

    /// Enum'un kodlama genişliğini kaydeder (tip denetçisi, ADR-0074).
    pub fn set_enum_width(&mut self, e: EnumId, width: u16) {
        self.enum_widths.insert(e, width);
    }

    /// Enum'un kodlama genişliği; kodlaması geçersizse `None`.
    pub fn enum_width(&self, e: EnumId) -> Option<u16> {
        self.enum_widths.get(&e).copied()
    }

    /// Struct düzeninin toplam genişliğini kaydeder (ADR-0077).
    pub fn set_struct_width(&mut self, s: StructId, width: u32) {
        self.struct_widths.insert(s, width);
    }

    /// Struct'ın toplam genişliği `W`; düzeni geçersizse `None`.
    pub fn struct_width(&self, s: StructId) -> Option<u32> {
        self.struct_widths.get(&s).copied()
    }

    /// Struct düzeninin alanlarını kaydeder (#413).
    pub fn set_struct_fields(&mut self, s: StructId, fields: Vec<(String, TypeId)>) {
        self.struct_fields.insert(s, fields);
    }

    /// Struct'ın alanları ve tipleri, bildirim sırasıyla; düzeni
    /// geçersizse `None`.
    pub fn struct_fields(&self, s: StructId) -> Option<&[(String, TypeId)]> {
        self.struct_fields.get(&s).map(Vec::as_slice)
    }

    /// Değer işaretli mi; derleyicinin tek kaynağı (#413, ADR-0137 §1).
    /// `iN`, işaretli esnek aralık (ADR-0025) ve `Trit` (ADR-0003, ADR-0062:
    /// 2 bit işaretli depolama, +1 = 01, -1 = 11) işaretli; `Delayed<T, N>`
    /// `T`'ninki (ADR-0037). Öteki her tip işaretsizdir: `uN`, `bits`,
    /// `bool`, enum (kodlama, ADR-0074), struct ve dizi (paketlenmiş vektör,
    /// ADR-0056, ADR-0077).
    pub fn is_signed(&self, id: TypeId) -> bool {
        match self.ty(id) {
            Ty::SInt { .. } | Ty::SIntFlex { .. } => true,
            Ty::Trit => trit_code::SIGNED,
            Ty::Delayed { inner, .. } => self.is_signed(*inner),
            Ty::Bool
            | Ty::UInt { .. }
            | Ty::Bits { .. }
            | Ty::UIntFlex { .. }
            | Ty::Clock
            | Ty::Reset { .. }
            | Ty::Array { .. }
            | Ty::Tuple(_)
            | Ty::Struct(_)
            | Ty::Enum(_)
            | Ty::Instance(_)
            | Ty::Builtin { .. }
            | Ty::IntLit
            | Ty::Error => false,
        }
    }

    /// Sinyalin donanımdaki bit genişliği; derleyicinin tek kaynağı (#419,
    /// ADR-0137 §1): `ShiftRegister`'ın `taps`'ı (ADR-0029), `sync()`'in
    /// W3003'ü, kısmi sürücü kapsamı (E4012) ve tek bitlik `sync()` önerisi
    /// bunu okur. Skaler tipler `volt_ast::bit_width::Scalar::bits`
    /// (`bool`, `clock`, `reset` 1; `Trit` 2), sayısal tipler `width_of`,
    /// enum kodlama genişliği (ADR-0074 Karar 6), struct düzen genişliği `W`
    /// (ADR-0077 Karar 6), dizi eleman × uzunluk (ADR-0056), `Delayed<T, N>`
    /// `T`'ninki (ADR-0037: tip düzeyinde silinir). Genişliği olmayan tip
    /// (demet, örnek, boyutsuz literal, hata) ya da düzeni geçersiz
    /// enum/struct ve bundle (`struct port`, tek sinyal değil) `None`;
    /// çağıran onu 1 bit saymaz. Bit seçimi
    /// `width_of`'u kullanır — enum ve bütün struct bit seçilemez (E2003).
    pub fn bit_width(&self, id: TypeId) -> Option<u32> {
        match self.ty(id) {
            Ty::Bool => Some(Scalar::Bool.bits()),
            Ty::Clock => Some(Scalar::Clock.bits()),
            Ty::Reset { .. } => Some(Scalar::Reset.bits()),
            Ty::Trit => Some(Scalar::Trit.bits()),
            Ty::UInt { .. }
            | Ty::SInt { .. }
            | Ty::Bits { .. }
            | Ty::UIntFlex { .. }
            | Ty::SIntFlex { .. } => self.width_of(id).map(u32::from),
            Ty::Enum(e) => self.enum_width(*e).map(u32::from),
            Ty::Struct(s) => self.struct_width(*s),
            Ty::Array { elem, len } => self.bit_width(*elem)?.checked_mul(*len),
            Ty::Delayed { inner, .. } => self.bit_width(*inner),
            Ty::Tuple(_) | Ty::Instance(_) | Ty::Builtin { .. } | Ty::IntLit | Ty::Error => None,
        }
    }

    /// Hata mesajlarındaki kullanıcı yüzü gösterim.
    ///
    /// Struct/enum/instance isimleri arena'da tutulmaz; isimli gösterim
    /// için tip denetçisi `ResolveResult` üzerinden sarmalar.
    pub fn display(&self, id: TypeId) -> String {
        self.display_with(id, &|_| None)
    }

    /// `display`; struct/enum adları çözümleme tablosundan (`StructId`
    /// ve `EnumId` tanım kimliğidir). Hover `a : P` gösterir, `a : struct`
    /// değil (ADR-0070 §3.2).
    pub fn display_named(&self, id: TypeId, defs: &[crate::DefData]) -> String {
        let name_of = |def: u32| defs.get(def as usize).map(|d| d.name.clone());
        self.display_with(id, &|ty| match ty {
            Ty::Struct(s) => name_of(s.0),
            Ty::Enum(e) => name_of(e.0),
            // Yalnız struct/enum adları tabloda; diğerleri yapısal gösterilir.
            Ty::Bool
            | Ty::UInt { .. }
            | Ty::SInt { .. }
            | Ty::Bits { .. }
            | Ty::Trit
            | Ty::Clock
            | Ty::Reset { .. }
            | Ty::Array { .. }
            | Ty::Tuple(_)
            | Ty::Instance(_)
            | Ty::Builtin { .. }
            | Ty::Delayed { .. }
            | Ty::IntLit
            | Ty::UIntFlex { .. }
            | Ty::SIntFlex { .. }
            | Ty::Error => None,
        })
    }

    /// Ortak gösterim: `name` bir tipe ad verirse o kullanılır (iç içe
    /// dizi/tuple elemanları dahil).
    fn display_with(&self, id: TypeId, name: &dyn Fn(&Ty) -> Option<String>) -> String {
        if let Some(n) = name(self.ty(id)) {
            return n;
        }
        match self.ty(id) {
            Ty::Bool => "bool".to_string(),
            Ty::UInt { width } => format!("u{width}"),
            Ty::SInt { width } => format!("i{width}"),
            Ty::Bits { width } => format!("bits<{width}>"),
            Ty::Trit => "Trit".to_string(),
            Ty::Clock => "clock".to_string(),
            Ty::Reset { .. } => "reset".to_string(),
            Ty::Array { elem, len } => format!("[{}; {len}]", self.display_with(*elem, name)),
            Ty::Tuple(items) => {
                let parts: Vec<String> =
                    items.iter().map(|&t| self.display_with(t, name)).collect();
                format!("({})", parts.join(", "))
            }
            Ty::Struct(_) => "struct".to_string(),
            Ty::Enum(_) => "enum".to_string(),
            Ty::Instance(_) => "modül örneği".to_string(),
            Ty::Builtin { prim, .. } => format!("{} örneği", prim.name()),
            Ty::Delayed { inner, cycles } => {
                format!("Delayed<{}, {cycles}>", self.display_with(*inner, name))
            }
            Ty::IntLit => volt_diagnostics::lstr!(en: "integer literal"; tr: "tamsayı literali"),
            // Kullanıcı yüzünde doğal genişlik gösterilir (§10 vektörleri).
            Ty::UIntFlex { hi, .. } => format!("u{hi}"),
            Ty::SIntFlex { hi, .. } => format!("i{hi}"),
            Ty::Error => "<hata>".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interning_same_type_same_id() {
        let mut arena = TypeArena::new();
        let a = arena.intern(Ty::UInt { width: 8 });
        let b = arena.intern(Ty::UInt { width: 8 });
        assert_eq!(a, b);
    }

    #[test]
    fn distinct_types_distinct_ids() {
        let mut arena = TypeArena::new();
        let a = arena.intern(Ty::UInt { width: 8 });
        let b = arena.intern(Ty::UInt { width: 9 });
        let c = arena.intern(Ty::SInt { width: 8 });
        assert_ne!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn display_builtin_types() {
        let mut arena = TypeArena::new();
        let u8_ty = arena.intern(Ty::UInt { width: 8 });
        let i9 = arena.intern(Ty::SInt { width: 9 });
        let bits4 = arena.intern(Ty::Bits { width: 4 });
        let trit = arena.intern(Ty::Trit);
        assert_eq!(arena.display(u8_ty), "u8");
        assert_eq!(arena.display(i9), "i9");
        assert_eq!(arena.display(bits4), "bits<4>");
        assert_eq!(arena.display(trit), "Trit");
    }

    #[test]
    fn display_array_and_tuple() {
        let mut arena = TypeArena::new();
        let elem = arena.intern(Ty::Bool);
        let arr = arena.intern(Ty::Array { elem, len: 4 });
        let u8_ty = arena.intern(Ty::UInt { width: 8 });
        let tup = arena.intern(Ty::Tuple(vec![u8_ty, elem]));
        assert_eq!(arena.display(arr), "[bool; 4]");
        assert_eq!(arena.display(tup), "(u8, bool)");
    }

    #[test]
    fn width_of_numeric_types() {
        let mut arena = TypeArena::new();
        let u8_ty = arena.intern(Ty::UInt { width: 8 });
        let bits4 = arena.intern(Ty::Bits { width: 4 });
        let b = arena.intern(Ty::Bool);
        assert_eq!(arena.width_of(u8_ty), Some(8));
        assert_eq!(arena.width_of(bits4), Some(4));
        assert_eq!(arena.width_of(b), None);
    }

    #[test]
    fn error_and_int_lit_helpers() {
        let mut arena = TypeArena::new();
        let e = arena.error();
        let l = arena.int_lit();
        assert!(arena.is_error(e));
        assert!(arena.is_int_lit(l));
        assert!(!arena.is_error(l));
    }

    #[test]
    fn flex_display_shows_natural_width() {
        let mut arena = TypeArena::new();
        let u = arena.uint_flex(8, 9);
        let s = arena.sint_flex(16, 17);
        assert_eq!(arena.display(u), "u9");
        assert_eq!(arena.display(s), "i17");
    }

    #[test]
    fn flex_degenerate_range_becomes_concrete() {
        let mut arena = TypeArena::new();
        let u = arena.uint_flex(8, 8);
        let s = arena.sint_flex(4, 4);
        assert_eq!(*arena.ty(u), Ty::UInt { width: 8 });
        assert_eq!(*arena.ty(s), Ty::SInt { width: 4 });
    }

    #[test]
    fn int_range_covers_concrete_and_flex() {
        let mut arena = TypeArena::new();
        let u8_ty = arena.intern(Ty::UInt { width: 8 });
        let flex = arena.sint_flex(8, 16);
        let b = arena.bool_ty();
        assert_eq!(arena.int_range(u8_ty), Some((false, 8, 8)));
        assert_eq!(arena.int_range(flex), Some((true, 8, 16)));
        assert_eq!(arena.int_range(b), None);
    }

    #[test]
    fn concrete_lowers_flex_to_natural_width() {
        let mut arena = TypeArena::new();
        let flex = arena.uint_flex(8, 9);
        let c = arena.concrete(flex);
        assert_eq!(*arena.ty(c), Ty::UInt { width: 9 });
        let bits = arena.intern(Ty::Bits { width: 4 });
        assert_eq!(arena.concrete(bits), bits);
    }

    #[test]
    fn width_of_flex_is_natural_width() {
        let mut arena = TypeArena::new();
        let flex = arena.uint_flex(8, 9);
        assert_eq!(arena.width_of(flex), Some(9));
    }

    #[test]
    fn reset_spec_converts_from_ast() {
        let ast_spec = volt_ast::ResetSpec {
            sync: volt_ast::ResetSync::Async,
            polarity: volt_ast::ResetPolarity::ActiveLow,
        };
        let hir: ResetSpec = ast_spec.into();
        assert_eq!(hir.sync, ResetSync::Async);
        assert_eq!(hir.polarity, ResetPolarity::ActiveLow);
    }
}
