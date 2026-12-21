# Volt İsim Çözümleme Spesifikasyonu

> STATÜ: BAĞLAYICI
> İlgili: `ast-nodes.md`, `type-inference.md`, `domain-inference.md`
> Aşama: F1 sonu — F2 için ÖNKOŞUL
> Karar kayıtları: ADR-0017 (`package`/`use`/`pub` semantiği §3.2-§3.3), ADR-0006 (AST tipsiz, DefId HIR'da — §0)

---

## 0. Konum ve Sorumluluk

```
Parser  → AST üretir (isimler sadece metin)
   ↓
İSİM ÇÖZÜMLEME  ← bu belge
   ↓
Tip çıkarımı → DefId'lerin tiplerini hesaplar
   ↓
Domain çıkarımı → DefId'lerin domain'lerini hesaplar
```

**Sorumluluk sınırı:** Bu aşama "bu isim neyi gösteriyor?"
sorusunu yanıtlar. "Tipi ne?" sorusuna DEĞİL.

---

## 1. Tanım Kimliği (DefId)

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct DefId(u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DefKind {
    // ── Öğe seviyesi ──
    Module,
    Domain,
    Function,
    Struct,
    Enum,
    EnumVariant { parent: DefId },
    Const,
    TypeAlias,
    ExternModule,

    // ── Modül içi ──
    Port { dir: PortDir },
    Register,
    Wire,          // let veya wire bildirimi
    Instance,      // let u = Uart { ... }

    // ── Yerel ──
    LocalBinding,  // blok içi let
    LoopVar,       // for i in 0..N
    PatternBinding,// struct deseni kısayolu Foo { x } (çıplak ad bağlamaz,
                   // ADR-0085)
    GenericParam,
    DomainParam,   // extern module içinde tanımsız @Ad — sembolik saat
                   // alanı, örneklemede saat bağlantısıyla bağlanır
                   // (ADR-0047, domain-inference.md K8a)

    // ── Yerleşik ──
    Builtin(BuiltinKind),

    /// Hata kurtarma — her kullanımla uyumlu
    Error,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BuiltinKind {
    Sync,      // sync(data, clk)
    Sync3,     // sync3(data, clk)
    Zext,      // zext(x)
    Sext,      // sext(x)
    Trunc,     // trunc(x)
    Concat,    // concat(a, b)
    Replicate, // replicate(x, n)
    PopCount,  // popcount(x)
    Clog2,     // clog2(n) — derleme zamanı
}

pub struct DefData {
    pub kind: DefKind,
    pub name: Name,
    /// Bildirim konumu — hata mesajlarında "burada tanımlı"
    pub span: Span,
    /// Hangi kapsamda tanımlı
    pub scope: ScopeId,
    /// AST düğümüne geri referans
    pub ast_node: AstNodeId,
}
```

---

## 2. Kapsam Hiyerarşisi

```
Root (paket seviyesi)
 ├── Prelude (yerleşikler — daima görünür)
 ├── Imports (use ile getirilenler)
 └── Item scope (modüller, fonksiyonlar, sabitler)
      │
      └── Module scope
           ├── Generic parametreler
           ├── Portlar
           ├── Register/wire/instance bildirimleri
           └── Block scope (on / comb)
                ├── Yerel let bağlamaları
                ├── For döngü değişkeni
                └── Nested block scope (if/else/match içi)
```

**Fonksiyon kapsamı (ADR-0081):** `Function` kapsamının ebeveyni kök
kapsamdır, modül değil — gövde yalnız parametreleri, gövdedeki `let`'leri
(sırayla; sonraki aynı ad öncekini gölgeler) ve birimin öğelerini (const,
enum varyantı, fn, tip) görür. Modül sinyaline başvuru E1001. SV
üretiminin açılımı bu çözümü kullanır (ad değil): gövdedeki bir const,
çağıran modüldeki aynı adlı bir `let`'e bağlanmaz. Çağrı çizgesi de
çözüm tabanlıdır — fn adı bir `let` tarafından gölgelenebilir (W1002).

**Blok `let`'i (ADR-0083 Karar 8):** `on`/`comb` gövdesindeki `let`
bildirim noktasından içinde bulunduğu `{ }` bloğunun sonuna kadar
görünür: `if`/`else` dalı, match kolu ya da `for` gövdesi içinde
bildirilen ad dışarıda **E1001**, bildirimden önce kullanım **E1002**.
İç kapsamda modül adını ya da dış blok `let`'ini gölgeleyebilir
(**W1002**, §6); aynı kapsamda ikinci bildirim **E1003** (yeniden bağlama
yok). `let` bir değerin adıdır: ona atama **E4001** (tip denetimi,
type-inference.md §11). SV'de süreç yerelidir ve gölgeleme adı
yeniden adlandırılır (sv-mapping.md §19).

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScopeId(u32);

pub struct Scope {
    pub kind: ScopeKind,
    pub parent: Option<ScopeId>,
    /// İsim → tanım eşlemesi
    pub bindings: FxHashMap<Name, DefId>,
    /// Sıralı bildirimler (gölgeleme ve "sonra tanımlı" için)
    pub order: Vec<(Name, DefId, Span)>,
}

pub enum ScopeKind {
    Root,
    Prelude,
    Module(DefId),
    Function(DefId),
    Block,
    Loop,
    MatchArm,
}
```

---

## 3. Çözümleme Algoritması

### 3.1 Ana Rutin

```rust
fn resolve(&mut self, path: &Path, scope: ScopeId) -> DefId {
    match path.segments.len() {
        // Tek segment: local → module → item → prelude
        1 => self.resolve_simple(path.segments[0], scope, path.span),
        // Çok segment: Foo::Bar veya soc::uart::Uart
        _ => self.resolve_qualified(path, scope),
    }
}

fn resolve_simple(&mut self, name: Name, scope: ScopeId,
                  span: Span) -> DefId {
    // Kapsam zincirini yukarı doğru tara
    let mut current = Some(scope);
    while let Some(s) = current {
        if let Some(def) = self.scopes[s].bindings.get(&name) {
            self.record_use(*def, span);
            return *def;
        }
        current = self.scopes[s].parent;
    }

    // Bulunamadı — yardımcı hata üret
    self.error_unresolved(name, span, scope);
    self.error_def()
}
```

### 3.2 Nitelikli Yol

```rust
fn resolve_qualified(&mut self, path: &Path, scope: ScopeId) -> DefId {
    let first = self.resolve_simple(path.segments[0], scope, path.span);
    let mut current = first;

    for (i, seg) in path.segments[1..].iter().enumerate() {
        current = match self.def_kind(current) {
            // State::Idle
            DefKind::Enum => self.lookup_variant(current, *seg, path.span),
            // uart.busy  (nokta ile de yazılabilir)
            DefKind::Instance => self.lookup_port(current, *seg, path.span),
            // pkt.header
            DefKind::Struct => self.lookup_field(current, *seg, path.span),
            DefKind::Error => return self.error_def(),
            other => {
                self.error(E1005, path.span,
                    format!("'{}' bir ad alanı değil", self.name_of(current)),
                    format!("{:?} içinde '::' kullanılamaz", other));
                return self.error_def();
            }
        };
    }
    current
}
```

---

### 3.3 Dosya Sınırını Aşan Yollar (ADR-0042)

`use` yolunun son bölümü dışındaki kısım **paket yolu**, son bölüm
**öğe**dir: `use soc::gpio::Gpio;` → paket `soc::gpio`, öğe `Gpio`.
Paket, sürücünün bulduğu bir dosyadır (`./soc/gpio.volt`, sonra
`<kök>/<src>/soc/gpio.volt`, `std::` yerleşik); öğe o dosyanın üst
düzey öğelerinde aranır ve `pub` olmalıdır.

```
resolve_use(path, file):
    (pkg, item) = split_last(path)
    target = unit.files[pkg]            // yoksa E1011 (aranan yollar not)
    def    = items_of(target)[item]     // yoksa E1011 (pub öğeler listelenir)
    if !def.is_public: E1004
    if file.visible[local(item)] başka bir öğeyse: E1010
    file.visible.insert(local(item) → def)
```

Kök kapsam derleme birimi genelinde tektir; bir dosya başka dosyanın
öğesini yalnız `visible` kümesindeyse yalın adla kullanabilir (aksi
E1001). Glob (`use pkg::*`) hedefin tüm `pub` öğelerini ekler; takma ad
(`as`) yerel adı değiştirir. Döngüsel import E1006.

## 4. Kritik Kural: İleri Referans

Bu Volt'un en önemli çözümleme kararı.

```
ÖĞE SEVİYESİ (module, fn, struct, const, domain):
  İLERİ REFERANS SERBEST
  → İki geçişli toplama gerekiyor

MODÜL İÇİ (port, reg, wire, let):
  BİLDİRİM ÖNCE OLMALI
  → Tek geçişli, sıralı çözümleme
```

### Neden Bu Ayrım

```volt
// ✓ GEÇERLİ — modüller birbirini önden görebilir
module Top {
    let u = Uart { clk: clk }   // Uart aşağıda tanımlı
}

module Uart { ... }

// ✗ GEÇERSİZ — sinyal kullanılmadan önce tanımlanmalı
module Bad {
    out y : u8
    y = temp            // E1002: 'temp' henüz tanımlı değil
    let temp = 42
}
```

**Gerekçeler:**

```
Öğe seviyesinde ileri referans:
  Dosya sırası mimari kararı olmamalı
  Karşılıklı bağımlılık doğal (A→B, B→A modülleri)
  Rust, C++, SystemVerilog hepsi böyle

Modül içi sıralı:
  Donanımda "önce tanımla" veri akışını netleştiriyor
  Döngüsel kombinasyonel bağımlılık zaten yasak
  Okunabilirlik: yukarıdan aşağı akış
```

### Uygulama: İki Geçiş

```rust
pub fn resolve_file(&mut self, ast: &SourceFile) -> ResolveResult {
    // ── GEÇİŞ 1: Öğe toplama ──
    // Tüm modül/fn/struct/const/domain isimlerini kaydet
    let root = self.new_scope(ScopeKind::Root, None);
    for item in &ast.items {
        self.collect_item(*item, root);
    }

    // ── GEÇİŞ 2: Gövde çözümleme ──
    // Her öğenin içini sıralı olarak çöz
    for item in &ast.items {
        self.resolve_item_body(*item, root);
    }

    self.finish()
}
```

---

## 5. Modül İçi Sıralı Çözümleme

```rust
fn resolve_module_body(&mut self, m: &ModuleDecl, parent: ScopeId) {
    let scope = self.new_scope(ScopeKind::Module(m.def_id), Some(parent));

    // 1. Generic parametreler (en önce). Portlar gibi denetimli: kök
    //    öğeyi gölgeleyen parametre W1002 (§6; ADR-0081 eki, #122).
    for g in &m.generics {
        self.declare_checked(g.name, DefKind::GenericParam, scope, g.span);
    }

    // 2. Tüm portlar — birbirini görebilir
    //    (port sırası bağlantıyı etkilemez)
    for p in &m.ports {
        self.declare_checked(p.name, DefKind::Port { dir: p.direction },
                             scope, p.span);
    }

    // 3. Gövde — SIRALI
    for stmt in &m.body {
        self.resolve_stmt(*stmt, scope);
        // resolve_stmt içinde declare() çağrılıyor
        // → sonraki deyimler bu ismi görebiliyor
    }
}
```

**Portlar neden sıralı değil:** Port listesi bir arayüz
tanımıdır, sıralama anlamsal bilgi taşımaz.

### 5.1 Desenlerdeki Adlar (ADR-0085)

`match` kolundaki çıplak ad bir DEĞERDİR, bağlama değil — sınanan onunla
karşılaştırılır (`LIMIT => ...` ≡ `x == LIMIT`). Ad kapsam zincirinde
aranır:

| Çözülen tanım | Sonuç |
|---|---|
| `const`, generic parametre | değer deseni |
| port, register, wire, `let`, döngü değişkeni, örnek, fn, tip, saat alanı | **E1015** (desen sabit ister) |
| yok | **E1001**; ad bir enum'un varyantıysa fix-it `Enum::Varyant`; ad kol kapsamında hata tanımına bağlanır — gövdedeki aynı ad ikinci E1001 üretmez |

Varyantlar kök kapsama bağlanmadığı için (ADR-0074) çıplak `Idle`
tanımsız addır. Değer deseni `x == P` gibi tiplenir: literal ve sabitin
değeri sınananın aralığına sığmalı (E2010), enum tipli sabit sayısal
sınananda E2003.

`bits<N>` ve `bool` sınananda (ADR-0173) tamsayı deseni — literal,
`-K`, sayı tipli sabit, generic parametre, `P | Q`'nun her parçası —
sınananın bit kalıbıdır: değeri 0..2^N − 1 (`bool`'da 0..=1) aralığına
sığmalı (E2010; negatif değer sığmaz, N ≥ 128'de negatif olmayan her
literal sığar). Sığan desen kabul edilir: bu iki tipte `x == P`
okumasının değer kuralı geçerlidir, iki yanın aynı tipte olması kuralı
uygulanmaz. `bt : bits<3>` için `bt == 5` E2003'tür, `5 =>` deseni
kabul, `9 =>` E2010; `b : bool` için `0 =>` ve `1 =>` kabul, `2 =>`
E2010. `true` ve `false` desenleri değişmez.

### 5.2 Kontrat Türünün Okuyabildiği Adlar (ADR-0011)

Kontrat ifadesindeki her ad, çözüldüğü tanımın türüne göre kontrat
türünün kapsamında olmalıdır; değilse **E1001** ("'x' cannot be
referenced in a 'ensures' contract"):

| Kontrat | Okuyabildiği adlar |
|---|---|
| `requires`, `ensures` | port; sinyal olmayan her ad (const, enum varyantı, generic parametre, fn, yerleşik, döngü değişkeni, desen adı) |
| `invariant` | `requires`/`ensures`'inkiler ve register |
| `cover`, `assert`, `assume` | her ad (`wire`, `let`, örnek dahil) |

`wire`, modül `let`'i ve örnek yalnız `cover`/`assert`/`assume`'da
okunur. `prev(x)` (ADR-0040) bu kuralı değiştirmez: `x`'in adları
kontratın türüne göre denetlenir (`invariant: prev(r) == r`, r register,
geçerli; `ensures: prev(r) == r` E1001).

Gerekçe: `requires`/`ensures` modülün arayüzü üzerine bir sözdür (üst
modül onları portlardan görür, ADR-0097); `invariant` modülün iç
durumunu da söyler.

---

## 6. Gölgeleme (Shadowing)

```
KURAL: Aynı kapsamda YASAK, iç kapsamda İZİNLİ + uyarı
```

```volt
module Example {
    in  data : u8
    let data = 5        // ✗ E1003: aynı kapsamda çift tanım

    on clk {
        let temp = 1
        if cond {
            let temp = 2   // ⚠ W1002: dış 'temp' gölgeleniyor
        }
    }
}

const N : u32 = 7

module Fir<const N: u32> {  // ⚠ W1002: kök 'N' gölgeleniyor (ADR-0081 eki, #122)
    out y : u8
    y = N                   // generic parametre: Fir<3> içinde 3
}
```

```rust
fn declare_checked(&mut self, name: Name, kind: DefKind,
                   scope: ScopeId, span: Span) -> DefId {
    // Aynı kapsamda var mı?
    if let Some(prev) = self.scopes[scope].bindings.get(&name) {
        let prev_span = self.defs[*prev].span;
        self.error(E1003, span,
            format!("'{}' bu kapsamda zaten tanımlı", name),
            "farklı bir isim kullanın")
            .with_secondary(prev_span, "önceki tanım burada");
        return self.error_def();
    }

    // Dış kapsamda var mı? → gölgeleme uyarısı
    if let Some(outer) = self.lookup_in_parents(name, scope) {
        // Yerleşikleri gölgelemek daha ciddi
        let severity = if self.is_builtin(outer) {
            Severity::Warning  // W1003
        } else {
            Severity::Warning  // W1002
        };
        self.warn_shadowing(name, span, self.defs[outer].span, severity);
    }

    self.declare(name, kind, scope, span)
}
```

**Neden aynı kapsamda yasak:** Donanımda iki farklı sinyal
aynı isme sahip olamaz — SV çıktısında çakışır.

**Desen gölgeleyemez (ADR-0085):** desendeki ad yeni tanım değildir
(§5.1); dış sinyali "gölgeleyen" desen adı W1002 değil E1015'tir.
Test dilinde `let`/`for` adı tasarım sabitini gölgelerse W1002
(tasarım diliyle aynı kural).

---

## 7. Yerleşikler (Prelude)

```rust
fn init_prelude(&mut self) -> ScopeId {
    let s = self.new_scope(ScopeKind::Prelude, None);

    // CDC köprüleri
    self.declare_builtin("sync",      BuiltinKind::Sync,      s);
    self.declare_builtin("sync3",     BuiltinKind::Sync3,     s);

    // Genişletme/daraltma
    self.declare_builtin("zext",      BuiltinKind::Zext,      s);
    self.declare_builtin("sext",      BuiltinKind::Sext,      s);
    self.declare_builtin("trunc",     BuiltinKind::Trunc,     s);

    // Bit işlemleri
    self.declare_builtin("concat",    BuiltinKind::Concat,    s);
    self.declare_builtin("replicate", BuiltinKind::Replicate, s);
    self.declare_builtin("popcount",  BuiltinKind::PopCount,  s);

    // Derleme zamanı
    self.declare_builtin("clog2",     BuiltinKind::Clog2,     s);

    s
}
```

**Trit prelude'de DEĞİL** — UX Anayasası gereği `import
volt::ternary::Trit` ile açık getirilir.

---

## 8. Yardımcı Hata Mesajları

### E1001 — Tanımsız İsim + Benzer Öneri

```rust
fn error_unresolved(&mut self, name: Name, span: Span, scope: ScopeId) {
    let candidates = self.visible_names(scope);
    let suggestion = self.closest_match(name, &candidates);

    let mut err = Diagnostic::new(E1001)
        .with_span(span)
        .with_message(format!("tanımsız isim: '{}'", name));

    match suggestion {
        Some(s) => {
            err = err.with_help(format!("'{}' mi demek istediniz?", s))
                     .with_suggestion(Suggestion::replace(span, s));
        }
        None => {
            err = err.with_help("bu isim hiçbir kapsamda tanımlı değil");
        }
    }
    self.push(err);
}

/// Levenshtein mesafesi — eşik: isim uzunluğunun üçte biri
fn closest_match(&self, name: Name, cands: &[Name]) -> Option<Name> {
    let target = name.as_str();
    let threshold = (target.len() / 3).max(1);
    cands.iter()
        .map(|c| (c, levenshtein(target, c.as_str())))
        .filter(|(_, d)| *d <= threshold)
        .min_by_key(|(_, d)| *d)
        .map(|(c, _)| *c)
}
```

Örnek çıktı:

```
error[E1001]: tanımsız isim: 'enabel'
  ┌─ design.volt:9:12
  │
9 │         if enabel {
  │            ^^^^^^
  │
  = çözüm: 'enable' mi demek istediniz?
  = daha fazla: volt explain E1001
```

### E1002 — Bildirimden Önce Kullanım

```
error[E1002]: 'temp' bu noktada henüz tanımlı değil
  ┌─ design.volt:6:9
  │
6 │     y = temp
  │         ^^^^ burada kullanılıyor
7 │     let temp = 42
  │         ---- ama burada tanımlanıyor
  │
  = neden: modül içi bildirimler kullanımdan önce gelmeli
  = çözüm: 'let temp = 42' satırını yukarı taşıyın
  = daha fazla: volt explain E1002
```

---

## 9. Kullanım Takibi

Kullanılmayan tanımları raporlamak için:

```rust
pub struct UseTracker {
    uses: FxHashMap<DefId, Vec<Span>>,
}

fn report_unused(&mut self) {
    for (def_id, data) in self.defs.iter() {
        // '_' önekli isimler muaf (UX Anayasası)
        if data.name.as_str().starts_with('_') { continue; }
        // Public öğeler muaf (dışarıdan kullanılabilir)
        if self.is_public(def_id) { continue; }

        if !self.uses.contains_key(&def_id) {
            let (code, msg) = match data.kind {
                DefKind::Port { dir: PortDir::In } =>
                    (W1001, "kullanılmayan giriş portu"),
                DefKind::Register =>
                    (W1004, "kullanılmayan register"),
                DefKind::Wire | DefKind::LocalBinding =>
                    (W1001, "kullanılmayan bağlama"),
                DefKind::Domain =>
                    (W3004, "kullanılmayan domain tanımı"),
                _ => continue,
            };
            self.warn(code, data.span, msg,
                format!("'_' öneki ekleyerek susturabilirsiniz: _{}",
                        data.name));
        }
    }
}
```

---

## 10. Hata ve Uyarı Kodları

```
E1001  Tanımsız isim
E1002  Bildirimden önce kullanım
E1003  Aynı kapsamda çift tanım
E1004  Özel (pub olmayan) öğeye erişim
E1005  Ad alanı olmayan öğede '::' kullanımı
E1006  Döngüsel modül bağımlılığı
E1007  Enum varyantı bulunamadı
E1008  Struct alanı bulunamadı
E1009  Modül portu bulunamadı
E1010  Ambiguous import (iki 'use' aynı ismi getiriyor)
E1011  Module not found (import edilen paketi sağlayan dosya yok — ADR-0042)
E1015  Desendeki ad sabit değil (sinyal, örnek, döngü değişkeni — ADR-0085)

W1001  Kullanılmayan sinyal / bağlama
W1002  Gölgeleme (iç kapsamda aynı isim)
W1003  Yerleşik ismin gölgelenmesi
W1004  Yazılıp okunmayan register
W1005  Kullanılmayan import
```

---

## 11. Uygulama Sırası

```
F1 sonu (1 hafta):
  ScopeId, DefId, Scope yapıları
  İki geçişli toplama
  resolve_simple (tek segment)
  E1001, E1003

F2 başı (1 hafta):
  Nitelikli yol (Enum::Variant, instance.port)
  Prelude yerleşikleri
  E1002 sıralı kontrol
  Benzer isim önerisi

F2 sonu (3 gün):
  Kullanım takibi
  W1001-W1005 uyarıları
```

---

## 12. Test Vektörleri

```
DURUM                                   BEKLENEN
──────────────────────────────────────────────────────────
Port referansı                          ✓ çözülür
Aşağıda tanımlı modüle referans         ✓ çözülür (ileri ref)
İç blokta gölgeleme                     ✓ + W1002
'_' önekli kullanılmayan sinyal         ✓ uyarı yok
Enum varyantı: State::Idle              ✓ çözülür
Instance port: uart.busy                ✓ çözülür
Yerleşik: sync(a, clk)                  ✓ çözülür
──────────────────────────────────────────────────────────
Yazım hatası: 'enabel'                  ✗ E1001 + öneri
Bildirimden önce kullanım               ✗ E1002
Aynı kapsamda çift tanım                ✗ E1003
Domain bildiriminde aynı alan iki kez   ✗ E1003 (ADR-0140)
Örnekte aynı porta iki bağlama          ✗ E1003 (ADR-0190)
@mmio/@reg argümanı/niteliği iki kez    ✗ E1003 (ADR-0191)
AXI bundle adında bundle olmayan öğe    ✗ E1003 (ADR-0191)
Hizasız @mmio tabanı                    ✗ E0015 (ADR-0191)
Tanımsız enum varyantı                  ✗ E1007
Tanımsız port: uart.nonexistent         ✗ E1009
Kullanılmayan register                  ⚠ W1004
```
