# Volt Tip Çıkarım Algoritması

> STATÜ: BAĞLAYICI
> İlgili: `grammar-full.ebnf`, `ast-nodes.md`, `domain-inference.md`
> Aşama: F2
> Karar kayıtları: ADR-0003 (Trit §3.3/§3.6), ADR-0007 (zamanlama seviyeleri, §12), ADR-0018 (sürücü analizi §11, lineer tipler §11.4)

---

## 0. Tasarım Kararı: Neden Hindley-Milner Değil

```
Hindley-Milner (Rust, Haskell, ML):
  Tip değişkenleri + unification + genelleştirme
  Amaç: "let id = |x| x" gibi polimorfik fonksiyonlar

Volt'un ihtiyacı FARKLI:
  Bit genişliği hesabı (u8 + u8 → u9)
  Taşma genişlemesi kuralları
  Donanım kaynak tüketimi belirlenmeli
  Polimorfizm sınırlı (sadece const generics)

KARAR: Çift yönlü (bidirectional) tip kontrolü
  ↓ checking mode:   "bu ifadenin tipi T olmalı"
  ↑ synthesis mode:  "bu ifadenin tipi nedir?"

Gerekçe:
  Basit (unification tablosu yok)
  Hata mesajları iyi (beklenen/bulunan net)
  Bit genişliği hesabı doğal oturuyor
  Donanımda tip değişkeni anlamsız (genişlik somut olmalı)
```

---

## 1. Tip Gösterimi

```rust
// crates/volt-hir/src/ty.rs

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct TypeId(u32);

#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Ty {
    /// Tek bit mantıksal
    Bool,
    /// İşaretsiz tam sayı — width bit
    UInt { width: u16 },
    /// İşaretli tam sayı — width bit (işaret dahil)
    SInt { width: u16 },
    /// Ham bit vektörü — aritmetik YOK
    Bits { width: u16 },
    /// Dengeli üçlü {-1, 0, +1} — depolama 2 bit
    Trit,
    /// Saat sinyali
    Clock,
    /// Sıfırlama sinyali
    Reset { spec: ResetSpec },
    /// Sabit uzunluklu dizi
    Array { elem: TypeId, len: u32 },
    /// Demet
    Tuple(Vec<TypeId>),
    /// Kullanıcı tanımlı struct
    Struct(StructId),
    /// Kullanıcı tanımlı enum
    Enum(EnumId),
    /// Modül örneği (port erişimi için)
    Instance(ModuleId),
    /// Boyutlandırılmamış tamsayı literali — bağlamdan belirlenir
    IntLit,
    /// Hata kurtarma — her tiple uyumlu
    Error,
}
```

**Kritik: `Ty::Error`** — kaskad hata bastırma için. Herhangi bir
kontrolde `Error` görülürse sessizce yayılır, yeni hata üretilmez.

**Kritik: `Ty::IntLit`** — `let x = 5;` yazıldığında 5'in tipi
henüz belli değil. Bağlamdan çözülür (§4).

---

## 2. Çift Yönlü Algoritma

```rust
/// ↑ Sentez: "bu ifadenin tipi ne?"
fn synth(&mut self, expr: Idx<Expr>) -> TypeId;

/// ↓ Kontrol: "bu ifade T tipinde mi?"
fn check(&mut self, expr: Idx<Expr>, expected: TypeId) -> Result<()>;
```

Hangisinin kullanılacağı bağlama bağlı:

```
BAĞLAM                              MOD
──────────────────────────────────────────────────
let x: u8 = expr                    check(expr, u8)
let x = expr                        synth(expr)
port_out = expr                     check(expr, port_type)
reg r : u8 = expr                   check(expr, u8)
r <= expr                           check(expr, reg_type)
if cond { }                         check(cond, Bool)
a + b                               synth(a), synth(b)
f(arg)                              check(arg, param_type)
```

**Kural:** Beklenen tip biliniyorsa `check`, bilinmiyorsa `synth`.

---

## 3. Sentez Kuralları

### 3.1 Literaller

```rust
fn synth(&mut self, expr: Idx<Expr>) -> TypeId {
    match &self.ast.exprs[expr].kind {
        ExprKind::IntLit { value, suffix, .. } => {
            match suffix {
                // Açık sonek: 42u8
                Some(s) => {
                    let ty = self.suffix_to_ty(*s);
                    self.check_literal_fits(*value, ty, expr);
                    ty
                }
                // Soneksiz: 42 → IntLit, bağlamdan çözülecek
                None => self.mk_ty(Ty::IntLit),
            }
        }
        ExprKind::BoolLit(_) => self.mk_ty(Ty::Bool),
        // ...
    }
}
```

### 3.2 Değişken Referansı

```rust
ExprKind::Path(path) => {
    match self.resolve(path) {
        Some(def) => self.def_type(def),
        None => {
            self.error(E1001, path.span,
                format!("tanımsız isim: '{}'", path),
                self.suggest_similar_name(path));
            self.mk_ty(Ty::Error)
        }
    }
}
```

**Generic const parametresi (ADR-0041, ADR-0148).** Monomorfizasyon bir
const generic parametreyi örnekte argümanının değerine çevirir (negatif
değerde `-literal`); literal parametrenin bildirilen tipini taşır.
Bildirilen tipi `Trit` olan parametre (`const S : Trit`) Trit tiplidir: S'nin
geçtiği her ifade, aynı yerde bir `Trit` sinyali olsaydı alacağı tipi ve
değeri alır. `S * x` (x : iN) iN'dir (§3.3), `-S` ve `S * S` Trit, `S + 1`
i3; `x[S]` E2003 (§3.5); `w = S` (w : i8) E2003 (§5). S bağlamın tipini
almaz ve literal ifadesi sayılmaz (§4). Değeri {-1, 0, +1} olmalıdır:
kümenin dışındaki argüman (`M<2>`) Trit bağlamındaki literal gibi E2011
alır. Trit dışındaki tiplerin parametresi (`const W : u32`, `const K : i8`)
soneksiz literal gibi tiplenir (§3.1, §4).

```
module M<const S : Trit> { in x : i8  out y : i12  y = (S * x) as i12 }
// M<-1>, x = -128: S * x = -x = +128 i8'e sığmaz, sarar: y = -128
// M<1>:  let p = S * x   // p : i8 (literal kuralıyla i16 olurdu)
```

**Sabit adlarıyla kurulan ifade (ADR-0167).** Tipli sabit adlarından
kurulan bir ifade tasarımın içinde (`y = K - 4`, `x >> (K - 4)`, `(K - 4)
> 100`) aynı yerdeki sinyal ifadesinin tip kurallarıyla tiplenir ve
hesaplanır: esnek genişlik (§3.3), bağlamın genişliği (§4). `const K : u8
= 3` iken `e : u16 = K - 4` 65535'tir, `e9 : uint<9> = K - 4` 511'dir,
`(K - 4) > 100` 9 bitte karşılaştırılır ve doğrudur (511 > 100); a = 3, b
= 4 sinyalleriyle `a - b` aynı değerleri verir. Bir `const` öğesinin
değeri ise kesin hesaplanır (const-eval.md §4): `const G : bool = (K - 4)
> 100` yanlıştır (-1 > 100). Aynı ifade `const` öğesinde ve tasarımın
içinde bu yüzden farklı sonuç verebilir; fark bilinçlidir (ADR-0167
Karar 1), hangi kuralın her yerde geçeceği sonraki bir kararın işidir.
Öz-belirlenimli konumda (kaydırma miktarı, indeks, parça seçimi
başlangıcı) değeri derleme zamanında bilinen ve negatif olan ifade
hatadır: kaydırma miktarında E2024 (§3.3, ADR-0167 Karar 5), indekste ve
parça seçimi başlangıcında E2006 (§3.5). `x >> (K - 4)`, `x[K - 4]` ve
`x[(K - 4) +: 2]` -1 okunur ve reddedilir. Miktara ya da indekse
genişliğini vermek değeri tip kuralıyla yazar: `x >> ((K - 4) as u9)` 511
kaydırır (§3.6).

```
const K : u8 = 3
const G : bool = (K - 4) > 100   // false: const öğesi kesin (-1)
f = (K - 4) > 100                // true: 9 bitte 511 > 100
e = K - 4                        // e : u16 = 65535
y = x >> (K - 4)                 // E2024: miktar -1
y = x >> ((K - 4) as u9)         // 511 kaydırma
```

### 3.3 İkili Operatörler — Kritik Bölüm

```rust
ExprKind::Binary { op, lhs, rhs } => {
    let lt = self.synth(*lhs);
    let rt = self.synth(*rhs);
    self.binary_result_ty(*op, lt, rt, expr)
}
```

#### Aritmetik: Taşma Genişlemesi

```rust
fn arith_result(&mut self, op: BinOp, lt: TypeId, rt: TypeId,
                span: Span) -> TypeId {
    use Ty::*;
    match (self.ty(lt), self.ty(rt)) {
        // Hata yayılımı
        (Error, _) | (_, Error) => self.mk_ty(Error),

        // Literal + Literal → hâlâ literal
        (IntLit, IntLit) => self.mk_ty(IntLit),

        // Literal + somut → somut tipe uyarla
        (IntLit, _) => self.arith_result(op, rt, rt, span),
        (_, IntLit) => self.arith_result(op, lt, lt, span),

        // ── İŞARETSİZ ──
        (UInt { width: a }, UInt { width: b }) => {
            if a != b {
                self.error_width_mismatch(a, b, span);
                return self.mk_ty(Error);
            }
            let w = match op {
                // Toplama/çıkarma: 1 bit taşma
                BinOp::Add | BinOp::Sub => a + 1,
                // Çarpma: genişlikler toplanır
                BinOp::Mul => a * 2,
                // Bölme/mod: genişlemez
                BinOp::Div | BinOp::Rem => a,
                _ => unreachable!(),
            };
            self.mk_ty(UInt { width: w.min(MAX_WIDTH) })
        }

        // ── İŞARETLİ ──
        (SInt { width: a }, SInt { width: b }) => {
            if a != b {
                self.error_width_mismatch(a, b, span);
                return self.mk_ty(Error);
            }
            let w = match op {
                BinOp::Add | BinOp::Sub => a + 1,
                BinOp::Mul => a * 2,
                BinOp::Div | BinOp::Rem => a,
                _ => unreachable!(),
            };
            self.mk_ty(SInt { width: w.min(MAX_WIDTH) })
        }

        // ── İŞARET UYUMSUZLUĞU ──
        (UInt { .. }, SInt { .. }) | (SInt { .. }, UInt { .. }) => {
            self.error(E2002, span,
                "işaretli ve işaretsiz karıştırılamaz",
                "as ile açık dönüşüm yapın");
            self.mk_ty(Error)
        }

        // ── TRIT ──
        (Trit, Trit) => match op {
            // {-1,0,1} × {-1,0,1} ⊆ {-1,0,1} → kapalı
            BinOp::Mul => self.mk_ty(Trit),
            // +1 + +1 = +2 → taşma, i3'e genişle
            BinOp::Add | BinOp::Sub => self.mk_ty(SInt { width: 3 }),
            _ => { self.error_bad_op(op, span); self.mk_ty(Error) }
        },
        // Trit × sayı → sayının tipi (ternary MAC deseni)
        (Trit, SInt { width }) | (SInt { width }, Trit)
            if op == BinOp::Mul => self.mk_ty(SInt { width }),

        // ── BITS: aritmetik yasak ──
        (Bits { .. }, _) | (_, Bits { .. }) => {
            self.error(E2004, span,
                "bits<N> tipinde aritmetik yapılamaz",
                "u8/i8 gibi sayısal tipe dönüştürün");
            self.mk_ty(Error)
        }

        _ => { self.error_incompatible(lt, rt, span); self.mk_ty(Error) }
    }
}
```

**Trit × iN'nin değeri (ADR-0145 Karar 8).** `t * x` (`t : Trit`,
`x : iN`; `x * t` ve etkin Trit'i `-t` olan çarpım dahil) iN'dir: t = +1
→ x, t = -1 → -x, t = 0 → 0. t = -1, x = iN::MIN'de -x = +2^(N-1) iN'e
sığmaz. Çarpım bir işlemin işleneniyken (`as`, `+` ve `-` işleneni, bit
işlemi, karşılaştırma, seçim) iN içinde ikiye tümleyenle sarar: sonuç
iN::MIN'dir. En üstte geniş bir hedefe yazılan çarpım öteki aritmetik
gibi hedefe itilir (§5, ADR-0041) ve hedef genişliğinde hesaplanır
(ADR-0062 Karar 2): sarmaz.

Seçim, `if` ya da `match` ifadesinin koludur (ADR-0177): geniş bir hedefe
yazılan `if` ya da `match` ifadesinin kolu olan çarpım iN'de sarar. Kolun
sıradan aritmetiği ise check kipinde hedefe itilir ve hedef genişliğinde
hesaplanır (§4, §5); `match` ifadesinin kolu `if` ifadesinin koluyla aynı
kuralı izler (§3.9).

```
// x : i8 = -128, t = -1, sel = true; a : u8 = 0, b : u8 = 1
let p : i12 = if sel { t * x } else { 0 }               // -128: kol, i8'de sarar
let q : i12 = match sel { true => t * x, _ => 0 }       // -128: kol, i8'de sarar
let r : u12 = if sel { a - b } else { 0 }               // 4095: kola itilir
let u : u12 = match sel { true => a - b, _ => 0 }       // 4095: kola itilir
```

```
// x : i8 = -128, t = -1
let y : i12 = t * x            // +128: en üstte, hedefe itilir
let z : i12 = (t * x) as i12   // -128: as'ın işleneni, i8'de sarar

// v : i13 = -4096 (i13::MIN), t = -1
let s : i14 = t * v + v        // -8192: + itilir, işleneni t * v i13'te sarar
```

Matematiksel sonucu isteyen tasarım iN yanını önce genişletir:
`t * (x as i(N+1))`. `(t * x) as i(N+1)` sarmış değeri verir.

Kural generic `const S : Trit` parametresine de uygulanır (§3.2, ADR-0148):
`S * x`, `x * S` ve `-S * x` Trit × iN'dir. `M<1>` ve `M<-1>` içinde x : i2 =
-2 için `(-S * x) as i12` ve `(S * x) as i12` -2'dir (+2 i2'ye sığmaz).

```
// x : i8 = -128, t = -1
let m : i9 = t * (x as i9)     // +128: çarpım i9'dadır
let w : i9 = (t * x) as i9     // -128: çarpım i8'de sarar
```

#### Bit Düzeyi: Genişlemez

```rust
fn bitwise_result(&mut self, lt: TypeId, rt: TypeId,
                  span: Span) -> TypeId {
    match (self.ty(lt), self.ty(rt)) {
        (Error, _) | (_, Error) => self.mk_ty(Ty::Error),
        (Bool, Bool) => self.mk_ty(Ty::Bool),
        (UInt { width: a }, UInt { width: b }) if a == b
            => self.mk_ty(Ty::UInt { width: a }),
        (SInt { width: a }, SInt { width: b }) if a == b
            => self.mk_ty(Ty::SInt { width: a }),
        (Bits { width: a }, Bits { width: b }) if a == b
            => self.mk_ty(Ty::Bits { width: a }),
        _ => { self.error_width_mismatch_generic(lt, rt, span);
               self.mk_ty(Ty::Error) }
    }
}
```

#### Kaydırma: Sol Operandın Tipi

```rust
BinOp::Shl | BinOp::Shr => {
    // Sağ operand sayısal ve işaretsiz olmalı; değeri derleme zamanında
    // biliniyorsa negatif olamaz (ADR-0149; paragrafların sonu)
    if !self.is_numeric(rt) {
        self.error(E2003, rhs_span, "kaydırma miktarı sayısal olmalı", "");
    } else if self.is_signed(rt) {
        self.error(E2003, rhs_span, "kaydırma miktarı işaretsiz olmalı", "");
    } else if self.is_int_lit(rt) && self.const_value(rhs).is_some_and(|v| v < 0) {
        self.error(E2024, rhs_span, "geçersiz kaydırma miktarı", "");
    }
    lt   // sonuç: sol operandın tipi (genişlemez)
}
```

**Genişlik kadar ya da daha fazla kaydırma (ADR-0120).** Kaydırma miktarı
sol operandın genişliğine (N) eşit ya da büyükse: işaretli `>>` her biti
işaret biti yapar (sonuç 0 ya da -1); işaretsiz `>>` ve `<<` 0 verir.
Miktar sabitse W2013 uyarısı bu sonucu söyler.

**Kaydırma miktarı işaretsiz olmalı (ADR-0149, #480, #488).** `<<` ve
`>>`'in miktarına, kaydırma nerede yazılırsa yazılsın, iki kural bakar;
ikisi de SystemVerilog'un miktarı işaretsiz bir sayı olarak okumasından
gelir: işaretli bir miktarın ya da negatif bir sabitin değeri büyük bir
miktar kadar kaydırırdı. Kurallar sayısal olma kuralından sonra, bu
sırayla uygulanır ve bir miktar en çok bir tanı alır.

1. *Tip kuralı, E2003.* Tipi işaretli tamsayı (`iN` ya da esnek `iN`) olan
   miktar E2003'tür (`a shift amount must be unsigned, found 'i3'`):
   `i : i3` = -1 için `x >> i` `x >> 7` olurdu; `j : i4` = -1 için `x >>
   j` (x : u8) 0. Kural değere değil tipe bakar, çünkü bir sinyalin değeri
   derleme zamanında bilinmez: işaretli ifadeler (`a + b`, `-a`, `t as
   i3`; §3.3, §3.4, §3.6), sonekli literal (`3i8`, `-1i8`) ve işaretli bir
   `const` miktar (`const K : i8 = 3`, `const K : i8 = -1`) da
   reddedilir. Yardımın yolu miktarı aynı genişlikte işaretsize açıkça
   çevirmektir: `x >> (i as u3)`; negatif bir değer o zaman büyük bir
   miktar olur (`-1 as u3` = 7, §3.6) ve genişlik kadar ya da daha fazla
   kaydırmanın sonucu yukarıdaki kuraldır. 64 bitten geniş bir miktar
   `u64`'e çevrilir (yazılı tamsayı tipi en çok 64 bittir).
2. *Değer kuralı, E2024.* Değeri derleme zamanında bilinen miktar
   (const-eval.md), tipi ne olursa olsun, negatif olamaz: E2024'tür
   (`invalid shift amount: -1`; ADR-0167 Karar 5), sabit değerlendirmenin
   negatif miktar tanısıyla aynı kod ve biçim. Küme soneksiz literal (`x
   >> -1`, `x << -1`), literal aritmetiği olan sabit ifade (`x >> (0 -
   1)`, `x >> (2 - 3)`), Trit dışı generic const ve onunla kurulan ifade
   (`G<-1>` ile `x >> K`, `G<3>` ile `x >> (K - 4)`; §3.2, ADR-0148),
   açılan bir `for` döngüsünün değişkeniyle kurulan ifade (i = 0 için `x
   >> (i - 1)`) ve tipli sabit adlarıyla kurulan ifadedir (`const K : u8 =
   3` ile `x >> (K - 4)`, `K - 4` esnek `u9` tiplidir; §3.2).
   SV `x >> -1`'in 32 bitlik -1'ini 2^32 − 1 okur: sonuç 0 ya da işaretli
   `>>`'de işaret bitleri olurdu. Yardımın yolu negatif olmayan bir
   miktar ya da öteki yönün işlecidir: `x >> -1` için `x << 1`. Üst düzey
   bir `const` bildiriminde negatif miktarı sabit değerlendirme bildirir
   (E2024, const-eval.md); tanı bir kez çıkar.

Değeri negatif olmayan ya da derleme zamanında bilinmeyen `uN`, esnek
`uN` ve soneksiz literal miktar kabul edilir. `as` ve `~` değeri tipin
genişliğinde verir (§3.6, const-eval.md §2, ADR-0167 Karar 2 ve 3); bu
biçimler negatif değildir: `x >> (S as u8)` (`const S : i8 = -1`) 255,
`x >> ~B` (`const B : u8 = 5`) 250, `x >> ((K - 4) as u9)` (`const K : u8
= 3`) 511 kaydırır. Trit, `bits<N>` ve `bool` miktar
sayısal değildir ve yukarıdaki tanıyı alır. Sol işlenenin işaretliliği bu
kurallara girmez.

#### Karşılaştırma: Her Zaman Bool

```rust
BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt
| BinOp::Le | BinOp::Ge => {
    self.unify_for_comparison(lt, rt, span);   // aynı tip olmalı
    self.mk_ty(Ty::Bool)
}
```

#### Mantıksal: Sadece Bool

```rust
BinOp::And | BinOp::Or => {
    self.check_is_bool(lt, lhs_span);
    self.check_is_bool(rt, rhs_span);
    self.mk_ty(Ty::Bool)
}
```

### 3.4 Tekli Operatörler

```rust
ExprKind::Unary { op, operand } => {
    let ot = self.synth(*operand);
    match op {
        // !x — sadece bool
        UnOp::Not => { self.check_is_bool(ot, span); self.mk_ty(Ty::Bool) }
        // ~x — bit tersleme, genişlik korunur; Trit'te ve Trit dizisinde
        // tanımlı değil, E2003 (ADR-0142)
        UnOp::BitNot => if self.holds_trit(ot) {
            self.error(E2003, span);
            self.mk_ty(Ty::Error)
        } else {
            ot
        },
        // -x — işaretli olmalı, 1 bit genişler
        UnOp::Neg => match self.ty(ot) {
            Ty::SInt { width } => self.mk_ty(Ty::SInt { width: width + 1 }),
            Ty::Trit => self.mk_ty(Ty::Trit),   // -Trit → Trit
            Ty::IntLit => self.mk_ty(Ty::IntLit),
            Ty::UInt { .. } => {
                self.error(E2002, span,
                    "işaretsiz değer negatiflenemez",
                    "önce i8/i16 gibi işaretli tipe dönüştürün");
                self.mk_ty(Ty::Error)
            }
            _ => self.mk_ty(Ty::Error),
        },
    }
}
```

**`~` değer kümesi üzerinde tanımlıdır (ADR-0142).** `~` bitleri tersler
ve işlenenin tipini korur: `bool`, `uN`, `iN`, `bits<N>` ve bunların
dizileri. `Trit`'in değer kümesi {-1, 0, +1}'dir (ADR-0003); bitlerini
terslemek bu kümede bir işlem değildir (+1'i kodlayan bitler terslenince
kümenin dışında bir desen olur), bu yüzden `~` `Trit`'te ve `Trit` tutan
dizide (`holds_trit`: `Trit` ya da elemanı `holds_trit` olan dizi)
E2003'tür. Kural değere değil tipe bakar: `~0` da reddedilir. Bağlamdan
`Trit` tipini alan literal ifadesindeki `~` (`y : Trit` için `y = ~1`,
`y = -(~1)`, `y = t * ~1`) `Trit` üzerindedir ve aynı hatayı alır; generic
`const S : Trit` parametresi Trit tipli olduğundan (§3.2) `~S` de. `Trit`'in tersi `-t`'dir: -(+1) =
-1, -0 = 0, -(-1) = +1.

### 3.5 Bit ve Aralık Seçimi

```rust
// x[3] → bool
ExprKind::Index { base, index } => {
    // ADR-0146, ADR-0147: indeksin tipi Trit tutmamalı ve işaretli
    // tamsayı olmamalı (E2003; bölümün sonu).
    let bt = self.synth(*base);
    let width = self.width_of(bt)?;
    // Sabit indeks ise sınır kontrolü
    if let Some(i) = self.const_eval(*index) {
        if i >= width as u128 {
            self.error(E2006, span,
                format!("indeks {} sınır dışı (genişlik {})", i, width),
                format!("geçerli aralık: 0..{}", width - 1));
            return self.mk_ty(Ty::Error);
        }
    }
    self.mk_ty(Ty::Bool)
}

// x[7:4] → bits<4>
ExprKind::Range { base, hi, lo } => {
    let bt = self.synth(*base);
    let width = self.width_of(bt)?;
    match (self.const_eval(*hi), self.const_eval(*lo)) {
        (Some(h), Some(l)) => {
            if h < l {
                self.error(E2007, span, "aralık ters (hi < lo)",
                           format!("[{}:{}] yazın", l, h));
                return self.mk_ty(Ty::Error);
            }
            if h >= width as u128 {
                self.error(E2006, span, "aralık sınır dışı", "");
                return self.mk_ty(Ty::Error);
            }
            self.mk_ty(Ty::Bits { width: (h - l + 1) as u16 })
        }
        // Değişken aralık → sabit genişlik gerekli
        _ => {
            self.error(E2008, span,
                "aralık sınırları derleme zamanı sabiti olmalı",
                "değişken indeks için x[i +: WIDTH] kullanın");
            self.mk_ty(Ty::Error)
        }
    }
}

// ADR-0035: dizi tabanında indeks ELEMANI seçer; idx değişken olabilir.
// arr : [T; N], idx sayısal → arr[idx] : T
// Sabit idx'te derleme zamanı sınır denetimi (E2006); değişken idx'te
// denetim YOK — idx < N garantisi kontratla sağlanır (invariant: idx < N).

// ADR-0035: indexed part-select — x[i +: W] / x[i -: W] → bits<W>
// W derleme zamanı sabiti olmalı (değilse E2008) ve 1..=genişlik
// aralığında olmalı (değilse E2006). i değişken olabilir; i sabitse
// tüm seçim aralığı derleme zamanında denetlenir (E2006).
ExprKind::PartSelect { base, start, width, ascending } => {
    let bt = self.synth(*base);
    let base_width = self.width_of(bt)?;
    let Some(w) = self.const_eval(*width) else {
        self.error(E2008, span,
            "parça seçimi genişliği derleme zamanı sabiti olmalı",
            "WIDTH'i literal veya const yapın");
        return self.mk_ty(Ty::Error);
    };
    self.mk_ty(Ty::Bits { width: w as u16 })
}
```

**İndeksin tipi (ADR-0146, #465).** Bit ya da dizi indeksi (`x[i]`,
`arr[i]`), aralık seçiminin sınırları (`x[h:l]`) ve parça seçiminin
başlangıcı (`x[i +: W]`, `x[i -: W]`), ifadede de atamanın sol tarafında
da, Trit tutan bir tipte olamaz: tipi `Trit` ya da elemanı Trit tutan bir
dizi (`[Trit; N]`, iç içe dahil) olan indeks E2003'tür (`an index must not
be a Trit, found 'Trit'`). Trit'in değer kümesi {-1, 0, +1}'dir (ADR-0003)
ve -1 bir bit ya da eleman konumu değildir; kaydırma miktarı da aynı
nedenle Trit olamaz (§3.3). Kural değere değil tipe bakar: `-t` (§3.4),
Trit çarpımı (§3.3) ve dalları Trit olan `if` (§3.7) Trit'tir. Yardımın
yolu Trit'i açıkça işaretsiz bir indekse çevirmektir:
`x[(t as i3 + 1) as u3]`, t = -1, 0 ve +1 için x[0], x[1] ve x[2]'yi okur.

**İndeks işaretsiz olmalı (ADR-0147, #475).** Aynı indeks yerlerinde,
ifadede de atamanın sol tarafında da, indeksin tipi işaretli tamsayı
olamaz: tipi `iN` ya da esnek `iN` olan indeks E2003'tür (`an index must
be unsigned, found 'i3'`). SystemVerilog indeksi işaretsiz bir sayı
olarak okur; işaretli bir indeksin negatif değeri yüksek bir biti ya da
elemanı seçerdi (`i : i3` = -1 için `x[i]` x[7]'yi). Kural değere değil
tipe bakar: işaretli ifadeler (`a + b`, `-a`, `t as i3`, `t * a`; §3.3,
§3.4, §3.6), sonekli literal (`3i8`) ve işaretli bir `const` sınır ya da
indeks (`const K : i8 = 1`, `x[K : 0]`) da reddedilir; negatif değerli
işaretli sabit E2006 yerine E2003 alır. Yardımın yolu indeksi tabanın
adres genişliğinde işaretsize açıkça çevirmektir: `x : u8` için
`x[i as u3]`, `arr : [u8; 4]` için `arr[i as u2]`; negatif bir değer o
zaman büyük bir indeks olur (`-1 as u3` = 7, §3.6). Adres genişliği
tabanın konum sayısını (vektörde bit, dizide eleman) işaretsiz tutan en
dar genişliktir, en az 1 (`u5` → 3, `[u8; 5]` → 3, `u1` → 1). Adresi
olmayan bir tabanda (seçilemeyen tip) tabanın kendi tanısı çıkar.

Öteki indeks tipleri bugünkü gibi kabul edilir: uN, esnek uN, soneksiz
literal, `bits<N>`, `bool`, enum ve Trit tutmayan dizi (`[u1; N]`). Bu
tiplerin indeks kuralı ayrı bir karar konusudur (open decision); bu
bölüm onu belirlemez.

### 3.6 Tip Dönüşümü (`as`)

```rust
ExprKind::Cast { expr, ty } => {
    let src = self.synth(*expr);
    let dst = self.resolve_type(*ty);
    self.check_cast_legal(src, dst, span);
    // Soneksiz literal kaynak (tip IntLit): değeri ifadeden okunur.
    if self.is_int_lit(src) {
        self.check_literal_cast(*expr, dst, span);
    }
    dst
}

fn check_cast_legal(&mut self, src: TypeId, dst: TypeId, span: Span) {
    use Ty::*;
    let legal = match (self.ty(src), self.ty(dst)) {
        (Error, _) | (_, Error) => true,
        // Genişletme — her zaman güvenli
        (UInt { width: a }, UInt { width: b }) if b >= a => true,
        (SInt { width: a }, SInt { width: b }) if b >= a => true,
        // Daraltma — izinli ama uyarı
        (UInt { width: a }, UInt { width: b }) if b < a => {
            self.warn(W2010, span,
                format!("{} bit → {} bit daraltma, üst bitler kesilir", a, b));
            true
        }
        // İşaret değişimi — açık cast ile OK
        (UInt { .. }, SInt { .. }) | (SInt { .. }, UInt { .. }) => true,
        // Soneksiz literal her sayısal tipe ve bits<N>'e dönüşür; değerin
        // sığması ifade düzeyinde, check_literal_cast'te.
        (IntLit, UInt { .. } | SInt { .. } | Bits { .. }) => true,
        // bits<N> ↔ sayısal, aynı genişlikte
        (Bits { width: a }, UInt { width: b }) if a == b => true,
        (UInt { width: a }, Bits { width: b }) if a == b => true,
        (Bits { width: a }, SInt { width: b }) if a == b => true,
        // Trit → sayısal (genişleme)
        (Trit, SInt { width }) if width >= 2 => true,
        // Sayısal → Trit YASAK (bilgi kaybı, sessiz kırpma)
        (_, Trit) => false,
        // Bool ↔ 1-bit
        (Bool, UInt { width: 1 }) | (UInt { width: 1 }, Bool) => true,
        _ => false,
    };
    if !legal {
        self.error(E2009, span,
            format!("'{}' → '{}' dönüşümü geçersiz",
                    self.fmt(src), self.fmt(dst)),
            "ara dönüşüm gerekebilir");
    }
}
```

### 3.7 Koşullu İfade

```rust
ExprKind::If { cond, then_expr, else_expr } => {
    self.check(*cond, self.bool_ty());
    let tt = self.synth(*then_expr);
    // else dalı then'in tipinde olmalı
    self.check(*else_expr, tt);
    tt
}
```

### 3.8 Fonksiyon Gövdesi ve Çağrısı (ADR-0081)

fn gövdesi imzaya karşı **bir kez, tanımda** denetlenir; çağrı imzayla
tiplenir. Açılım (SV) gövde hatası üretemez — tanılar çağrı sayısıyla
çoğalmaz.

- **İmza:** parametre ve dönüş tipleri çözülür. `clock`/`reset`
  parametre ya da dönüş tipi **E2016** (fn'i bir saat alanına bağlar);
  `Delayed<T, N>`, `struct port` ve dizi dönüş tipi bu turda **E0003**.
- **Gövde:** `let`'ler modül `let`'iyle aynı kurallar (tipli: check,
  tipsiz: synth, soneksiz literal W2012) — sürücü kaydı yapılmaz (fn'de
  sinyal yoktur). Son ifade dönüş tipine **check** edilir (yazılı hedef
  kuralı, §5: aynı işaretli genişleme örtük, daralma `as` ister). Dönüş
  tipi ya da son ifade yoksa **E2015**.
- **Çağrı:** argüman sayısı imzayla eşit değilse **E2003**; her argüman
  parametre tipine **check** edilir (port bağlantısıyla aynı kural;
  uyuşmazlık E2001/E2002/E2003); çağrının tipi dönüş tipidir. Dizi
  parametrenin argümanı yalın ad olmalı, değilse E0003.

```rust
ExprKind::Call { callee, args } if is_user_fn(callee) => {
    let sig = self.fn_sig(def);           // tanım sırasından bağımsız
    if args.len() != sig.params.len() { E2003; synth(args) }
    else { for (a, t) in args.zip(sig.params) { self.check(a, t) } }
    sig.ret                                 // yoksa Error (E2015 tanımda)
}
```

### 3.9 Match İfadesi (ADR-0083)

Match ifadesi çok kollu `if` ifadesidir (§3.7) — genişlik davranışı
ayrışmaz:

- **Sınanan** sentezlenir; desenler ve kapsayıcılık deyim `match`'iyle
  **aynı** denetimden geçer (ADR-0032, ADR-0074): sayısal sınananda
  muhafızsız `_` yoksa **E0014** (parser), enum'da eksik varyant ve `_`
  yoksa **E0014** (tip denetimi), yabancı enum / yol deseni **E2003**,
  önceki kolların kapsadığı kol **W2014**, sınananın aralığına sığmayan
  değer deseni **E2010** (`bits<N>` 0..2^N − 1, `bool` 0..=1;
  name-resolution.md §5.1, ADR-0173). Muhafız `bool`'a check edilir.
- **Check kipi** (tipli `let`, atama hedefi, port bağlaması, fn dönüşü,
  argüman): beklenen tip **her kola** itilir, sonuç o tiptir —
  `let r : u9 = match op { 0 => a + b, _ => b }` toplamayı 9 bitte yapar
  (ADR-0041).
- **Sentez kipi:** literal olmayan kollar aynı tipte olmalı (esnek
  aralıklar kesişiyorsa ortak aralık); değilse **E2003** "match arms have
  different types: 'u8' and 'bool'". Tipsiz literal kollar somut kola
  uyarlanır; hepsi tipsiz literalse `if` gibi (W2012 + i32 atamada).
- Struct tipli sonuç alan başına indirgenir (`if` gibi).

```rust
ExprKind::Match { scrutinee, arms } => {
    let s = self.synth(scrutinee);
    self.check_match_patterns(span, s, arms, /*is_expr*/ true);
    // check kipi: for body in bodies { self.check(body, expected) }
    // sentez kipi: somut kolların birleşimi, literal kollar ona check
}
```

---

Soneksiz literal kaynaklı dönüşümün değeri (ADR-0115). Kaynak çıplak
literal K, parantezli negatifi `(-K)` ya da literal aritmetiğidir
(değeri i128'de). Döngü değişkeni her yinelemede soneksiz bir literaldir
(const-eval.md §8): `comb` ve `on` içindeki `for`'da da değişken ve
onunla kurulan literal aritmetiği, o yinelemenin değeriyle bu kuralı
alır (`(i as u8) < 3`; sığmayan değer W2010, #652). Parantezsiz `-K as T`,
`-(K as T)`'dir: dönüşüm K'ya uygulanır, `-` sonra gelir (`-1 as u8`
işaretsiz değerin olumsuzlanmasıdır, E2002).

```rust
fn check_literal_cast(&mut self, lit: Idx<Expr>, dst: TypeId, span: Span) {
    // İşaret ve büyüklük: K → (false, K), (-K) → (true, K), K ≤ 2¹²⁸ − 1;
    // literal aritmetiği i128 değerinden (v < 0, |v|).
    let Some((neg, mag)) = self.literal_sign_mag(lit) else { return };
    let fits = match self.ty(dst) {
        UInt { width: n } | Bits { width: n } => literal_fits(neg, mag, false, n),
        SInt { width: n } => literal_fits(neg, mag, true, n),
        _ => true,
    };
    if !fits {
        // Değer hedefin alt n bitidir (ikiye tümleyen); kesme görünür.
        self.warn(W2010, span, "literal hedefe sığmıyor, alt bitleri kalır");
    }
}
```

Sığan literal değerini taşır, uyarı yoktur. Örnekler: `0x1FF as bits<8>`
= 0xFF ve W2010; `(-1) as u8` = 0xFF ve W2010; `(-128) as i8` = −128,
uyarısız; `(-129) as i8` = 0x7F ve W2010. Sığma `literal_fits` ile (§4)
128 bit ve üstü hedefte de taşmadan denetlenir: `(-1) as bits<128>` =
2¹²⁸ − 1 ve W2010, `0x8000_0000_0000_0000_0000_0000_0000_0000 as
sint<128>` (2¹²⁷) W2010, 128 bitten geniş işaretli hedefe her literal
sığar.

### 3.10 `prev()` (ADR-0040, ADR-0141)

`prev(x)` ve `prev(x, N)` (yalnız kontratlarda, E5017) `x`'in tipini
taşır: `prev(x: T) -> T`. Değer, `x`'in bir (ya da `N`) döngü önceki
değeridir; genişliği ve işareti `x`'in tipininkidir. Esnek tipli `x`'in
(ADR-0025) değeri doğal genişliğindedir: `u8` `a`, `b` için
`prev(a + b)` 9 bittir ve taşmayı taşır; `i8` `sa`, `sb` için
`prev(sa + sb)` 9 bit işaretlidir. `Trit`, `iN` ve işaretli aralık
işaretlidir; `bits`, `bool`, enum, struct ve dizi işaretsizdir.

```
Γ ⊢ x ⇒ T
──────────────────
Γ ⊢ prev(x) ⇒ T      Γ ⊢ prev(x, N) ⇒ T   (N ≥ 1 tamsayı literali)
```

Tip denetimi genişliği olmayan `T`'yi (boyutsuz literal, demet)
reddetmez: `prev(5) == a` ve `prev((a, b)) == (a, b)` `volt check`'ten
hatasız geçer. `prev()`'in değerinin bir genişliği olması SV eşlemesinin
kuralıdır (sv-mapping.md §15): yardımcı register'ı bildiren `volt test`
ve `volt verify` E2005 verir (`prev(5)` yerine `prev(5 as u8)`).

## 4. Kontrol Modu ve Literal Çözümleme

`check` modunun asıl işi: soneksiz literalleri bağlamdan çözmek.

Literalin beklenen tipe sığması işaret ve büyüklükle, taşmadan
denetlenir. Literal en çok 2¹²⁸ − 1'dir; tip 128 bit ve üstü olabilir
(`a * b`, a, b : u64, u128'dir; `-(c * d)`, c, d : i64, i129'dur). Sınır
`1 << n` ile n ≥ 128'de hesaplanmaz, aralık bu genişliklerde de
denetlenir:

```rust
/// (neg, mag) = ±mag, mag ≤ 2¹²⁸ − 1. n bitlik işaretli/işaretsiz tipe
/// sığar mı? Kaydırma miktarı en çok 127'dir.
fn literal_fits(neg: bool, mag: u128, signed: bool, n: u32) -> bool {
    match (signed, neg) {
        (false, true) => mag == 0,                     // negatif uN/bits<N>'e sığmaz
        (false, false) => n >= 128 || mag >> n == 0,   // u128 ve üstüne her literal sığar
        (true, _) if n > 128 => true,                  // 2¹²⁸ − 1 < 2ⁿ⁻¹
        (true, false) => mag < (1u128 << (n - 1)),     // n ≤ 128
        (true, true) => mag <= (1u128 << (n - 1)),
    }
}
```

Böylece u128 bağlamında negatif literal E2010'dur: `a * b == -1` (a, b :
u64) hata verir; literal `-128'd1`, yani 2¹²⁸ − 1 olarak yazılıp
sessizce karşılaştırılmaz. i128 bağlamında −2¹²⁷ sığar, 2¹²⁷ sığmaz;
i129 ve daha genişine her literal sığar. Literal aritmetiğinin (i128'de
katlanan) değeri aynı yardımcıyla, (v < 0, |v|) olarak denetlenir.

```rust
fn check(&mut self, expr: Idx<Expr>, expected: TypeId) -> Result<()> {
    // Error her tiple uyumlu — sessiz yayılım
    if self.is_error(expected) { return Ok(()); }

    match &self.ast.exprs[expr].kind {
        // Literal: beklenen tipe uyarla
        ExprKind::IntLit { value, suffix: None, .. } => {
            match self.ty(expected) {
                Ty::UInt { width } => {
                    // Taşmasız: `1u128 << width` 128'de taşardı.
                    if !literal_fits(false, *value, false, width) {
                        return self.err_literal_overflow(*value, width, expr);
                    }
                    self.record_ty(expr, expected);
                    Ok(())
                }
                Ty::SInt { width } => {
                    // Taşmasız ve sarmasız: `*value as i128` 2¹²⁷'yi sarardı.
                    if !literal_fits(false, *value, true, width) {
                        return self.err_literal_overflow(*value, width, expr);
                    }
                    self.record_ty(expr, expected);
                    Ok(())
                }
                Ty::Trit => {
                    if !matches!(*value, 0 | 1) {
                        return self.err(E2011, expr,
                            "Trit literali {-1, 0, +1} olmalı", "");
                    }
                    self.record_ty(expr, expected);
                    Ok(())
                }
                Ty::Bool => self.err(E2003, expr,
                    "sayısal literal bool bağlamında",
                    "true veya false yazın"),
                _ => self.err_type_mismatch(expected, expr),
            }
        }

        // `-K` (K soneksiz literal) de literaldir: değeri −K beklenen
        // tipin aralığına sığmalı, sığmazsa E2010 (`-129 : i8`,
        // `a : u8 = -1`). Desen literali (`-5 =>`) aynı kuraldan geçer.
        // −2¹²⁷ (K = 2¹²⁷) i128'in en küçük değeridir, taşma değildir.
        ExprKind::Unary { op: UnOp::Neg, operand }
            if matches!(self.kind(*operand), ExprKind::IntLit { suffix: None, .. }) =>
        {
            let (neg, mag) = self.literal_sign_mag(expr)?;   // −K → (true, K)
            let (signed, n) = self.int_kind(expected)?;      // uN → (false, N), iN → (true, N)
            // 128 bit ve üstünde de taşmadan: u128 bağlamında −K E2010.
            if !literal_fits(neg, mag, signed, n) {
                return self.err_literal_overflow(expr, expected);
            }
            self.record_ty(expr, expected);
            Ok(())
        }

        // İkili operatör: her iki tarafa da beklenen tipi it
        ExprKind::Binary { op, lhs, rhs } if op.is_arithmetic() => {
            // Genişleme kuralı nedeniyle doğrudan check edilemez
            // Sentez yapıp sonucu karşılaştır
            let actual = self.synth(expr);
            self.expect_assignable(actual, expected, expr)
        }

        // Koşullu: her iki dala da it
        ExprKind::If { cond, then_expr, else_expr } => {
            self.check(*cond, self.bool_ty())?;
            self.check(*then_expr, expected)?;
            self.check(*else_expr, expected)
        }

        // Match ifadesi: if ile aynı kural, beklenen tip her kola itilir
        // (§3.9, ADR-0177)
        ExprKind::Match { scrutinee, arms } => {
            let s = self.synth(*scrutinee);
            self.check_match_patterns(span, s, arms, /*is_expr*/ true);
            for arm in arms {
                self.check(arm.body, expected)?;
            }
            Ok(())
        }

        // Diğerleri: sentezle ve karşılaştır
        _ => {
            let actual = self.synth(expr);
            self.expect_assignable(actual, expected, expr)
        }
    }
}
```

---

## 5. Atanabilirlik Kuralı

```rust
/// actual tipindeki değer expected tipine atanabilir mi?
fn expect_assignable(&mut self, actual: TypeId, expected: TypeId,
                     expr: Idx<Expr>) -> Result<()> {
    if actual == expected { return Ok(()); }
    if self.is_error(actual) || self.is_error(expected) { return Ok(()); }

    use Ty::*;
    match (self.ty(actual), self.ty(expected)) {
        // Literal her sayısal tipe uyar (sınır kontrolü yapıldı)
        (IntLit, UInt { .. } | SInt { .. } | Trit) => Ok(()),

        // DARALTMA — örtük YASAK
        (UInt { width: a }, UInt { width: b }) if a > b => {
            self.error(E2001, self.span(expr),
                format!("{} bit değer {} bit hedefe sığmaz", a, b),
                format!("açık kesme için: (ifade) as u{}", b))
        }

        // GENİŞLEME — hedef tip AÇIKÇA yazılmışsa (check modu) ve
        // işaret aynıysa örtük İZİNLİ (ADR-0041). check moduna yalnız
        // let/reg/wire/port/const bildirimleri ve atama hedefleri
        // girdiğinden bu koşul burada her zaman sağlanır.
        (UInt { width: a }, UInt { width: b }) if a < b => Ok(()),

        // İŞARET UYUMSUZLUĞU
        (UInt { .. }, SInt { .. }) | (SInt { .. }, UInt { .. }) => {
            self.error(E2002, self.span(expr),
                "işaret uyumsuzluğu",
                "as ile açık dönüşüm yapın")
        }

        _ => self.err_type_mismatch(expected, expr),
    }
}
```

**Tasarım kararı: örtük genişleme yalnız hedef tip açıkça yazılmışsa (ADR-0041).**

```
Gerekçe: donanımda genişleme BEDAVA DEĞİL
  u8 → u16 zero-extend: 8 tel daha
  i8 → i16 sign-extend: 8 tel + fanout

Hedef tipi yazan kullanıcı maliyeti görmüştür:
  let x : i32 = y        // y: i16 → OK (ADR-0041)
  let c : i19 = a + b    // a,b: i18 → operandlar ÖNCE i19'a genişletilir
  let c = a18 + b19      // anotasyon yok → E2001 (synth modu, değişmedi)
  let v : i8 = u         // u: i16 → E2001 daraltma (değişmedi)
  let z : u16 = w        // w: i16 → E2002 (değişmedi)

Beklenen tip aritmetik operandlara İTİLİR: check modunda `+ - * / %`
işleminin literal olmayan operandları int tipli, beklenenle aynı işaretli
ve doğal genişliği beklenene sığıyorsa işlem beklenen tipte yapılır;
aksi halde synth yolu ve eski tanılar geçerlidir. SV üretimi genişlemeyi
boyut dönüşümüyle (`32'(t)`) açık basar (sv-mapping.md §16).

Trit × iN de itilir: Trit işlenen int tipli sayılmaz, ama en üstteki
`t * x` (x : iN, iN beklenene sığıyor) beklenen genişlikte hesaplanır
(ADR-0062 Karar 2, ADR-0145 Karar 8); tipi yine iN'dir. İtme iç içe
aritmetiğe inmez: itilen işlemin işleneni olan `t * x` kendi tipinde
(iN) hesaplanır ve sarar (§3.3).
```

---

## 6. Deyim Seviyesi Kontrol

```rust
fn check_stmt(&mut self, stmt: Idx<Stmt>) {
    match &self.ast.stmts[stmt].kind {
        StmtKind::Reg(r) => {
            let ty = match &r.ty {
                // Açık tip: reg count : u8 = 0
                Some(t) => self.resolve_type(*t),
                // Çıkarım: reg count = 0  → hata (belirsiz)
                None => {
                    let inferred = self.synth(r.init);
                    if self.is_int_lit(inferred) {
                        self.error(E2012, r.span,
                            "register tipi belirlenemiyor",
                            "reg count : u8 = 0 şeklinde tip yazın");
                        self.mk_ty(Ty::Error)
                    } else { inferred }
                }
            };
            self.check(r.init, ty);
            self.declare(r.name, ty, DefKind::Register);
        }

        StmtKind::Let(l) => {
            let ty = match &l.ty {
                Some(t) => { let ty = self.resolve_type(*t);
                             self.check(l.value, ty); ty }
                None => {
                    let ty = self.synth(l.value);
                    // Boyutsuz literal varsayılan: i32
                    if self.is_int_lit(ty) {
                        self.warn(W2012, l.span,
                            "tip belirtilmedi, i32 varsayıldı");
                        self.mk_ty(Ty::SInt { width: 32 })
                    } else { ty }
                }
            };
            self.declare(l.name, ty, DefKind::Wire);
        }

        StmtKind::Assign(a) => {
            let lhs_ty = self.lvalue_type(&a.lhs);
            self.check(a.rhs, lhs_ty);
            self.record_driver(&a.lhs, a.span);   // E4001 için
        }

        // ...
    }
}
```

---

## 7. Hata Kodları

```
E2001  Bit genişliği uyumsuzluğu
E2002  İşaret uyumsuzluğu
E2003  Tip uyumsuzluğu (genel)
E2004  bits<N> tipinde aritmetik
E2005  Genişlik ya da uzunluk belirlenemiyor (ADR-0072)
E2006  İndeks/aralık sınır dışı
E2007  Ters aralık (hi < lo)
E2008  Değişken aralık sınırı
E2009  Geçersiz tip dönüşümü
E2010  Literal hedef tipe sığmıyor
E2011  Geçersiz Trit literali
E2012  Register tipi belirlenemiyor
E2015  Fonksiyonun sonucu yok: dönüş tipi ya da son ifade eksik (ADR-0081)
E2016  Fonksiyon kombinasyonel değil: gövdede reg/on/comb/atama/örnek/sync(),
       imzada clock/reset (ADR-0081)

W2010  Daraltıcı dönüşüm (bilgi kaybı)
W2011  Kullanılmayan tip parametresi
W2012  Tip belirtilmedi, varsayılan kullanıldı
```

---

## 8. Hata Mesajı Şablonu

UX Anayasası'nın 5 parçalı formatı:

```
error[E2001]: bit genişliği uyumsuzluğu
  ┌─ design.volt:12:15
  │
12│     sum = small + large
  │           ^^^^^   ^^^^^ 'large' → u16
  │           │
  │           'small' → u8
  │
  = neden: farklı genişlikte değerler örtük olarak
           birleştirilemez; donanımda genişletme
           ek tel ve mantık gerektirir
  = çözüm: (small as u16) + large
  = daha fazla: volt explain E2001
```

---

## 9. Uygulama Sırası

```
F2a (2 hafta):
  Ty enum, TypeId arena
  Literal + değişken sentezi
  Bool ve UInt temel

F2b (2 hafta):
  Aritmetik genişleme kuralları
  Bit düzeyi operatörler
  check/synth çift yönlü akış

F2c (1 hafta):
  Cast kuralları
  Bit/aralık seçimi
  Sınır kontrolü

F2d (1 hafta):
  Trit tipi
  bits<N> kısıtları
  Hata mesajı cilası
```

---

## 10. Test Vektörleri

```
İFADE                       BEKLENEN TİP     NOT
────────────────────────────────────────────────────────
42                          IntLit           bağlam bekliyor
42u8                        u8               sonek
a + b   (a,b: u8)           u9               taşma genişlemesi
a * b   (a,b: u8)           u16              çarpım genişlemesi
a & b   (a,b: u8)           u8               genişlemez
a == b  (a,b: u8)           bool             karşılaştırma
!flag   (flag: bool)        bool
~a      (a: u8)             u8               genişlemez
-x      (x: i8)             i9               negasyon genişler
a[3]    (a: u8)             bool             bit seçimi
a[7:4]  (a: u8)             bits<4>          aralık
a as u16 (a: u8)            u16              açık genişletme
t * t   (t: Trit)           Trit             kapalı
t + t   (t: Trit)           i3               taşma
t * x   (t:Trit, x:i8)      i8               ternary MAC
(t * x) as i12              i12              t=-1, x=-128 → -128 (sarar)
t * (x as i9)  (t:Trit, x:i8)  i9
────────────────────────────────────────────────────────
a + b   (a:u8, b:u16)       HATA E2001
a + b   (a:u8, b:i8)        HATA E2002
a + b   (a,b: bits<8>)      HATA E2004
a[9]    (a: u8)             HATA E2006
x as Trit                   HATA E2009
~t      (t: Trit)           HATA E2003
~a      (a: [Trit; 2])      HATA E2003
```

---

## 11. Sürücü Analizi (E4xxx)

Tip kontrolüyle aynı geçişte yapılır — her sinyalin kaç kez
sürüldüğü takip edilir.

### 11.1 Sürücü Tablosu

```rust
pub struct DriverTable {
    /// sinyal → onu süren atamaların konumları
    drivers: HashMap<DefId, Vec<Span>>,
}

impl DriverTable {
    fn record(&mut self, target: DefId, span: Span) {
        self.drivers.entry(target).or_default().push(span);
    }
}
```

**Tasarıma yazılmayan kol sürücü değildir.** Sürücü, tasarımda yer alan
atamadır. Bir match'te ilk muhafızsız joker koldan sonraki kol ve önceki
kolların kapsadığı kol tasarıma yazılmaz (sv-mapping.md §19.1, W2014);
böyle bir kolun içindeki atama (iç içe `match` ve `if` dahil) sürücü
değildir: sinyali §11.3 (E4002) ve E4012 için sürmez, §11.2'de başka bir
sürücüyle çakışmaz (E4001). Kolun içi tip denetiminden geçmeye devam
eder.

### 11.2 E4001 — Çift Sürücü

```rust
fn check_multiple_drivers(&mut self) {
    for (def, spans) in &self.drivers.drivers {
        if spans.len() > 1 {
            let name = self.name_of(*def);
            self.error(E4001, spans[1],
                format!("'{}' zaten sürülüyor", name),
                "tek bir atama kullanın veya koşullu ifade yazın")
                .with_secondary(spans[0], "ilk atama burada");
        }
    }
}
```

**İstisna:** Aynı `on` bloğu içindeki koşullu atamalar tek
sürücü sayılır:

```volt
on clk {
    if a      { r <= 1 }   // ✓ aynı blok
    else if b { r <= 2 }   // ✓ tek sürücü
    else      { r <= 3 }
}
```

### 11.3 E4002 — Sürücüsüz Çıkış

```rust
fn check_undriven_outputs(&mut self, module: &ModuleDecl) {
    for port in module.ports.iter().filter(|p| p.direction == PortDir::Out) {
        let def = self.def_of_port(port);
        if !self.drivers.drivers.contains_key(&def) {
            self.error(E4002, port.span,
                format!("'{}' çıkış portu sürülmüyor", port.name),
                format!("{} = ... şeklinde bir atama ekleyin", port.name));
        }
    }
}
```

**Neden hata, uyarı değil:** Sürücüsüz çıkış SystemVerilog'da
yüksek empedans (Z) üretir. Sentezde tanımsız davranış.

### 11.4 E4003/E4004 — Lineer Tipler [V1]

```rust
// &inv T tipindeki portlar tam bir kez tüketilmeli
E4003  Lineer port çift tüketim
E4004  Lineer port tüketilmedi
```

### 11.5 Hata Kodları

```
E4001  Çift sürücü
E4002  Sürücüsüz çıkış portu
E4003  Lineer port çift tüketim [V1]
E4004  Lineer port tüketilmedi [V1]
E4013  Özyineli fonksiyon: çağrı çizgesinde döngü (ADR-0081)

W4001  Kullanılmayan sinyal (_ öneki ile susturulur)
W4002  Yazılıp hiç okunmayan register
```

### 11.6 Analiz Sırası

```
1. Tip kontrolü geçişi
   → Aynı anda sürücü kaydı tutulur

2. Modül sonu
   → check_multiple_drivers()  (E4001)
   → check_undriven_outputs()  (E4002)

3. Kullanım analizi
   → W4001, W4002
```

### 11.7 E4008 — Çift Yönlü Port Yanlış Kullanımı (ADR-0051)

`inout` / `opendrain` portuna doğrudan atama (`p = e`, `p <= e`) E4008:
çift yönlü pad başka aygıtlarla paylaşılır; sürücü durumu parser'ın
sentezlediği `<p>_oe`/`<p>_out` (`<p>_drive_low`) register'larıdır ve
yalnız `on` bloğunda `p.drive(v)` / `p.drive_low()` / `p.release()` ile
değişir. Aynı kod `on` dışında sürme çağrısı, bilinmeyen üye, argüman
sayısı ve tip kuralı (`opendrain` yalnız `bool`; `inout` bool/uN/iN/
bits<N>) için de kullanılır — mesaj bağlama göre.

## 12. L1 Timing — `Delayed<T, N>` (ADR-0037)

Every value in a `@strict_timing` module carries a *delay*: how many
cycles after pipeline entry it becomes valid. Input ports are 0, a
register is its source's delay + 1, a combinational `let` is the join
of its operands. Constants and literals carry no timing and unify with
any delay.

Rules (E5010 on violation, only inside `@strict_timing` modules):

```
Delayed<T,N> op Delayed<T,N>  →  Delayed<T,N>
Delayed<T,N> op Delayed<T,M>  →  E5010          (N ≠ M)
T            op Delayed<T,N>  →  E5010          (T undelayed, e.g. an input port)
IntLit       op Delayed<T,N>  →  Delayed<T,N>   (literals/constants exempt)
delay<K>(x)  : Delayed<T,N>   →  Delayed<T,N+K>
on clk { r <= e }  where e : Delayed<T,N>  →  r : Delayed<T,N+1>
x : Delayed<T,N>   with value e : Delayed<T,M>  →  E5010   (N ≠ M; let, wire, output port)
r : Delayed<T,N>   on clk { r <= e }, e : Delayed<T,M>  →  E5010   (N ≠ M+1)
```

A declared `Delayed<T, N>` is a promise about the value's delay and is
checked against it whenever that delay is exactly known: the source of
each register write, the initializer of a `let`, the drivers of a `wire`
or an output port (ADR-0126). An output port's declaration is the
module's promise at its boundary; inference does not replace it. An
input port's declaration is the assumption about its driver outside the
module. A value with no fixed delay (a literal, a constant, a feedback
loop) has nothing to compare.

Exemptions: `if`/`match` conditions (control), `r <= r` hold writes
(stall pattern), feedback loops (counters, pc, register files — no
fixed delay exists, so they are unconstrained), and the value of an
explicitly annotated `let` or `wire` that combines different delays (a
*retiming assertion* — the forwarding escape hatch: its `N` is not
compared and the mix inside it is not checked; under ADR-0118 an escape
that needs an explicit mark in v0.2.0). `Delayed` and `delay<K>` erase
at the type level: name
resolution, type checking and SV emission see only the inner type and
expression; generated RTL is unchanged. Without `@strict_timing` the
pass does not run at all — existing code compiles bit-for-bit
identically, with no new warnings.

Binding details and the V0 limits (integer-literal cycle counts, no
type-alias transparency) live in ADR-0037.
