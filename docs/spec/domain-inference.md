# Volt Domain Çıkarım Kuralları

> STATÜ: BAĞLAYICI — Volt'un temel değer önerisi
> İlgili: `type-inference.md`, UX Anayasası
> Aşama: F2c
> Karar kayıtları: ADR-0002 (`@Domain` anotasyonu ve birleşik domain §1), ADR-0020 (`trust_level` dördüncü boyut, K11), ADR-0114 (modül özeti, K8b), ADR-0150 (saat kimliği, K8c)

---

## 0. Temel Gerilim

```
İKİ ÇELİŞEN İHTİYAÇ:

UX Anayasası:        "Tek saatli tasarımda domain görünmemeli"
Volt'un vaadi:       "CDC hatası derlenmemeli"

Çözüm: ÇIKARIM
  Domain her sinyalde VAR ama çoğu zaman YAZILMIYOR.
  Derleyici çıkarıyor. Belirsizlik olursa soruyor.
```

Bu belge o çıkarımın kurallarını tanımlar.

---

## 1. Domain Gösterimi

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum DomainId {
    /// Belirli bir saat alanı
    Explicit(u32),
    /// Saatten bağımsız — sabitler, saf kombinasyonel
    Timeless,
    /// Henüz çözülmemiş (çıkarım sırasında)
    Unresolved(InferVar),
    /// Hata kurtarma — her domainle uyumlu
    Error,
}

pub struct DomainInfo {
    pub name: Name,
    pub clock: ClockSpec,
    pub reset: ResetSpec,
    // [V1] güç
    pub power: Option<PowerSpec>,
    // Güven seviyesi (ADR-0052): `trust_level` yazılmamışsa None =
    // sınıflandırılmamış; `trust_span` E3009 "trust level here" etiketi.
    pub trust: Option<TrustLevel>,
    pub trust_span: Option<Span>,
}
```

**`Timeless` kritik:** Sabitler ve yalnız sabitlerden kurulan ifadeler
hiçbir saat alanına ait değil. Her domainle birleşebilir. Bir sinyal
okuyan kombinasyonel ifade kendiliğinden Timeless sayılmaz: alanı
işlenenlerinin birleşimidir (K5); yalnız bütün işlenenleri Timeless ise
Timeless'tır. Saatsiz modülün anotasyonsuz portları yalnız modülün
İÇİNDE `Timeless`'tır; örnek sitesinde çıkış, bağlı olduğu girişlerin
alanını taşır (K8b).

---

## 2. Çıkarım Kuralları

### K1 — Açık Anotasyon Kazanır

```volt
in data : u8 @Fast
```

Anotasyon varsa çıkarım yapılmaz. Kullanıcı ne dediyse o.

Anotasyon portta ve (ADR-0088) `wire`, `let` (modül ve blok) ve `reg`
bildiriminde yazılabilir: `wire s : bool @Slow`, `let x : u8 @Fast = e`,
`reg r : u4 @Slow = 0` (≡ `reg(<Slow saati>)`). Bildirimdeki anotasyon
sinyalin alanını SABİTLER ve DENETLENİR: sürücü ya da değer başka bir
alandaysa E3001 (sabit değer her alana uyar), tanımsız ad E3002. Struct
alanı (E2013) ve fn parametresi anotasyon almaz; bundle (port struct)
alanı alır.

### K2 — Tek Saat Kuralı (En Önemli)

```volt
module Counter {
    in  clk    : clock      // ← tek clock portu
    in  enable : bool       // domain yazılmadı
    out count  : u8         // domain yazılmadı

    reg count_r : u8 = 0    // domain yazılmadı
    on clk { ... }
}
```

```
Modülde TEK clock portu varsa:
  → Anotasyonsuz her sinyal o domain'e atanır
  → CDC kontrolü trivially geçer
  → Kullanıcı 'domain' kelimesini hiç görmez
```

```rust
fn infer_module_domains(&mut self, m: &ModuleDecl) {
    let clocks: Vec<_> = m.ports.iter()
        .filter(|p| self.is_clock_type(p.ty))
        .collect();

    match clocks.len() {
        0 => {
            // Saat yok → tamamen kombinasyonel modül. İçeride Timeless;
            // örnek sitesinde çıkışlar girişlerin alanını taşır (K8b).
            self.default_domain = DomainId::Timeless;
            // reg veya on bloğu varsa hata (K7)
        }
        1 => {
            // TEK SAAT — sessiz varsayılan
            self.default_domain = self.domain_of_clock(clocks[0]);
        }
        _ => {
            // ÇOK SAAT — anotasyon zorunlu (K3)
            self.default_domain = DomainId::Unresolved(fresh_var());
            self.multi_clock_mode = true;
        }
    }
}
```

### K2a — Çift Yönlü Port Okuması Haricidir (ADR-0051)

`inout` / `opendrain` portu K2 ile modülün alanına ATANIR (atama ve
örnekleme denetimleri için) ama OKUMASI harici sayılır: pad'in öbür
ucu kendi zamanlamasıyla başka bir aygıttır. `p.read()` (ya da çıplak
`p`) bir `sync()` çağrısının kaynağı değilse ve kontrat içinde değilse
**W3007** üretir; okuma yine modülün alanında değerlendirilir (E3012
kaskadı olmaz). `sync(p.read(), clk)` içinde kaynak alan `Timeless`
döner — hedefle aynı alan sayılmaz, W3002 çıkmaz.

### K11 — Güven Seviyesi: Domain'in Dördüncü Boyutu (ADR-0052)

```volt
domain SecureCore { clock = posedge, reset = sync active_high, trust_level = secret }
domain Debug      { clock = posedge, reset = sync active_high, trust_level = public }
```

Kafes `public < confidential < secret`; bilgi yalnız eşit ya da daha
yüksek seviyeye akar. Güven geçidi (`trust.rs`) saat çıkarımından SONRA
koşar ve aynı mekanizmayı kullanır:

- **Sinyalin seviyesi = alanının seviyesi** (K1/K2/K4 aynen): `@Ad`
  bildirimi trust_level taşıyorsa o, anotasyonsuz sinyal modülün tek
  alanının seviyesi, register yazıcı bloğunun alanı.
- **İfade en yüksek seviyeyi taşır** (K5 eşleniği, `join` = max).
- **Atama** (K6): hedef seviye < kaynak seviye → **E3009**. Kaynak =
  sağ taraf ⊔ içinde bulunulan `if`/`match` koşulu (örtük akış) ⊔ hedef
  indeksleri.
- **Örnekleme** (K8): giriş portuna bağlanan değer ≤ port seviyesi;
  `inst.out` port seviyesini taşır; sınıflandırılmamış çıkış, örneğin
  sınıflandırılmış girişlerinin en yükseğini (tutucu özet).
- **`sync()`** (K9) saati değiştirir, etiketi KORUR.
- **Sabitler** (Timeless) her seviyeyle uyumlu.
- **Sınıflandırılmamış sinyal** (alanında trust_level yok) kendisine
  yazılan en yüksek seviyeyi alır (sabit nokta) — anotasyonsuz register
  bir sırrı aklayamaz. Dosyada trust_level yoksa geçit hiç koşmaz.

**Saat boyutu takma adı.** trust_level taşıyan bir `@Ad` anotasyonu, bu
modülün hiçbir clock portu `Ad`'ı taşımıyorsa yeni saat alanı AÇMAZ:
tek saatli modülde sinyal modülün alanında kalır (yalnız güven boyutu
belirlenir); çoklu saatte E3010; bir clock portu taşıyorsa gerçek saat
alanıdır (E3001 korunur). Örneklemede de hedefin tek saatinden bağlanır.
trust_level'sız bildirimler için davranış değişmez.

**`declassify(expr, "gerekçe")`** tek meşru düşürme: sonuç public,
gerekçe zorunlu (**E0016**), her çağrı **W3008** iz kaydı. Parser'da
soyulur (`delay<K>` gibi); SV üretimi hiç görmez. Kontratlar gözlemdir,
denetlenmez; "sızıntı yok" iki-izli özellik olduğundan otomatik
invariant üretilmez (ADR-0052 §5).

```
error[E3009]: secret data flows to a public output
   ┌─ crypto.volt:92:5
20 │     trust_level = secret            -------------------- source trust level here
26 │     trust_level = public            -------------------- destination trust level here
92 │     debug_out = key_r[7:0] as u8
   │     ^^^^^^^^^   ----- @SecureCore (secret)
   │     @Debug (public)
   = reason: information from a higher trust level cannot reach a lower one; this could leak key material (ADR-0052)
   = help: if intentional, use declassify(expr, "reason")
```

### K3 — Çoklu Saat: Anotasyon Zorunlu

```volt
module CrossDomain {
    in  fast_clk : clock
    in  slow_clk : clock
    in  data     : u8       // ← HANGİSİ?
}
```

```
error[E3010]: sinyalin saat alanı belirsiz
  ┌─ design.volt:5:9
  │
3 │     in  fast_clk : clock
  │         -------- aday 1
4 │     in  slow_clk : clock
  │         -------- aday 2
5 │     in  data     : u8
  │         ^^^^ hangi alana ait olduğu belirsiz
  │
  = neden: modülde birden fazla saat var, sinyalin
           hangisine ait olduğu çıkarılamıyor
  = çözüm: in data : u8 @Fast
  = daha fazla: volt explain E3010
```

**Kritik UX kararı:** Bu hata sadece **çoklu saat** durumunda çıkar.
Tek saatli tasarımlar hiç görmez.

### K4 — Register Domain'i `on` Bloğundan Gelir

```volt
reg counter : u8 = 0     // domain yazılmadı

on fast_clk {
    counter <= counter + 1    // ← burada belirleniyor
}
```

```rust
fn infer_reg_domain(&mut self, reg: &RegDecl) -> DomainId {
    // Açık: reg(fast_clk) x : u8 = 0
    if let Some(d) = reg.domain {
        return self.resolve_domain(d);
    }

    // Hangi 'on' bloklarında yazılıyor?
    let writers = self.find_sequential_writers(reg.name);

    match writers.len() {
        0 => {
            // Hiç yazılmıyor → sabit gibi
            self.warn(W3001, reg.span,
                "register hiçbir 'on' bloğunda yazılmıyor");
            DomainId::Timeless
        }
        1 => self.domain_of_on_block(writers[0]),
        _ => {
            let domains: HashSet<_> = writers.iter()
                .map(|w| self.domain_of_on_block(*w))
                .collect();
            if domains.len() == 1 {
                *domains.iter().next().unwrap()
            } else {
                // ÇOK CİDDİ HATA: aynı register iki saatten yazılıyor
                self.error(E3011, reg.span,
                    "register birden fazla saat alanından yazılıyor",
                    "her register tek bir saat alanına ait olmalı");
                DomainId::Error
            }
        }
    }
}
```

### K5 — Kombinasyonel Yayılım (Birleştirme)

Bu çıkarımın kalbi:

```volt
let sum = a + b;   // sum'un domain'i?
```

**Kural:** Kombinasyonel ifadenin domain'i, operandlarının
domain'lerinin **birleşimi** (join).

```rust
fn join_domains(&mut self, a: DomainId, b: DomainId,
                span: Span) -> DomainId {
    use DomainId::*;
    match (a, b) {
        // Hata yayılımı
        (Error, _) | (_, Error) => Error,

        // Timeless her şeyle birleşir (sabitler)
        (Timeless, x) | (x, Timeless) => x,

        // Aynı domain → sorun yok
        (Explicit(x), Explicit(y)) if x == y => Explicit(x),

        // FARKLI DOMAIN → CDC İHLALİ
        (Explicit(x), Explicit(y)) => {
            self.error_cdc_combinational(x, y, span);
            Error
        }

        // Çözülmemiş → kısıt biriktir
        (Unresolved(v), x) | (x, Unresolved(v)) => {
            self.add_constraint(v, x);
            x
        }
    }
}
```

**Kombinasyonel CDC neden yasak:**

```volt
let bad = fast_signal & slow_signal;
//        ^^^^^^^^^^^^^^^^^^^^^^^^^ E3001

// Nedeni: iki farklı saatten gelen sinyaller kapıda
// birleşince geçici darbe (glitch) üretir.
// Bu darbe sonraki register'da yanlış yakalanabilir.
```

**Fonksiyon çağrısı (ADR-0081 Karar 9):** fn gövdesinin domain'i yoktur
(parametreler çağrıdan alır, const'lar `Timeless`). Çağrının domain'i
argüman domain'lerinin K5 join'idir; iki argüman farklı domain'den
geliyorsa **E3001 çağrı yerinde**. Muhafazakâr yön: gövdede kullanılmayan
parametre de join'e girer (parametre başına bağımlılık analizi yok;
kullanılmayan parametre zaten W1001). Güven seviyesi (K11) aynı biçimde
argümanların en yükseğidir; fn gövdesinde `declassify` **E3015** —
düşürme çağıranın modülünde, çağrının sonucuna yazılır. L1 gecikmesi
(ADR-0037) argümanların `combine`'ıdır (farklı gecikme E5010 çağrı
yerinde).

**Koşul ve seçim de operanddır (ADR-0083 Karar 8):** `if` ifadesinin
koşulu, match ifadesinin sınananı ve kol muhafızları sonucun join'ine
girer (`match fs { true => sa, _ => 0 }` = `fs ⊔ sa`). Aynı kural deyim
biçiminde de geçerlidir: `on` dışındaki blokta (`comb`) `if` koşulunun,
deyim `match`'inin sınananının ve kol muhafızının alanı dal içindeki her
atamanın sağ tarafına join edilir; hedefle uyuşmazlık K6'nın E3001'idir
— `comb { if fs { y = sa } else { y = 0 } }` ile `y = if fs { sa } else { 0 }`
aynı donanımdır, aynı tanıyı alır. İç içe koşulların farklı alanları da
join'de E3001'dir. `on` bloğunda koşul/sınanan/muhafız K7'nin E3012'si
kalır. Güven seviyesinde (K11) aynı akış: muhafız etiketi deyimde kolun
`pc`'sine, ifadede sonuca katılır. L1 gecikmesinde (ADR-0037) sınanan ve
muhafız kontrol sinyalidir, yalnız kollar `combine` edilir.

### K6 — Atama Domain Uyumu

```volt
out slow_out : u8 @Slow
slow_out = fast_data;     // ← E3001
```

```rust
fn check_assign_domain(&mut self, lhs: &LValue, rhs: Idx<Expr>) {
    let lhs_dom = self.lvalue_domain(lhs);
    let rhs_dom = self.expr_domain(rhs);

    match (lhs_dom, rhs_dom) {
        // Sabit her yere atanabilir
        (_, DomainId::Timeless) => {}
        (DomainId::Error, _) | (_, DomainId::Error) => {}
        (a, b) if a == b => {}
        (a, b) => self.error_cdc_assignment(a, b, lhs.span),
    }
}
```

### K7 — `on` Bloğu İçi Kısıtlar

```volt
on slow_clk {
    slow_reg <= fast_signal;   // ← E3001
}
```

Sıralı blokta:
- Yazılan sinyal bloğun domain'inde olmalı
- Okunan sinyaller de aynı domain'de olmalı
- Sabit ve `Timeless` istisna

### K8 — Modül Örnekleme

```volt
let uart = Uart {
    clk:  slow_clk,      // Uart'ın clk portu → Slow domain
    data: fast_data,     // ← E3001 (data portu Slow bekliyor)
};
```

```rust
fn check_instance_domains(&mut self, inst: &InstanceDecl) {
    let module = self.resolve_module(&inst.module_path);

    // 1. Saat portlarından modülün domain haritasını çıkar
    let mut mapping = HashMap::new();
    for binding in &inst.bindings {
        let port = module.port(binding.port_name);
        if self.is_clock_type(port.ty) {
            let actual = self.expr_domain(binding.value);
            mapping.insert(port.domain_id, actual);
        }
    }
    // 1a. Bağlamadan alan almayan saat çıkışı (K8c): açıklamasız ya da
    //     bağlanmamış sembolik alanlı çıkış (örnek, anahtar) başına yeni
    //     bir alan açar (`p.c0`).
    for out in module.clock_outputs() {
        if !mapping.contains_key(&out.domain_id) && !out.is_declared_domain() {
            mapping.insert(out.domain_id, self.new_domain(inst, out));
        }
    }

    // 2. Diğer portları bu haritaya göre kontrol et
    for binding in &inst.bindings {
        let port = module.port(binding.port_name);
        if self.is_clock_type(port.ty) { continue; }

        let expected = mapping.get(&port.domain_id)
            .copied()
            .unwrap_or(DomainId::Timeless);
        let actual = self.expr_domain(binding.value);

        if !self.domains_compatible(expected, actual) {
            self.error_cdc_port(binding, expected, actual);
        }
    }

    // 3. Saatsiz hedef (K8b): anotasyonsuz çıkışın alanı, modül
    //    özetinde bağlı olduğu girişlerin alanlarının K5 join'idir.
    //    Farklı iki alan → E3001 (kombinasyonel biçim) örnek sitesinde.
    //    Saatsiz Volt modülünün anotasyonlu çıkışı kendi alanında kalır;
    //    bağlı olduğu anotasyonsuz girişlere bağlanan değerler o alanda
    //    olmalıdır, değilse E3001 örnek sitesinde. Saatsiz extern'de
    //    anotasyonlu çıkışın bağımlılıkları kullanıcının beyanıdır:
    //    denetlenmez (anotasyonlu giriş adım 2'de denetlenir).
    if module.clock_ports().is_empty() {
        for out in module.outputs() {
            let deps = self.summary(module).comb_inputs(out);
            match out.domain {
                None => {
                    let dom = self.join_inputs(inst, deps);
                    self.set_instance_port_domain(inst, out, dom);
                }
                Some(own) if !module.is_extern() => {
                    self.check_inputs_in(inst, deps, own);
                }
                Some(_) => {}
            }
        }
    }
}
```

Saatli hedefte `inst.out` okuması portun haritadaki alanını taşır
(adım 1-2); saatsiz hedefte adım 3'ün sonucunu.

#### K8a — Extern Modül Sınırı (ADR-0047)

K8 `extern module` hedefleri için de geçerlidir. Extern gövdesi
olmadığından port anotasyonları sınırdaki TEK sözleşmedir:

```volt
extern module AsyncFifo {
    in  wr_clk  : clock @Src      // @Src, @Dst: SEMBOLİK alan
    in  wr_data : u8    @Src      // hiçbir yerde 'domain Src' yok
    out wr_full : bool  @Src
    in  rd_clk  : clock @Dst
    out rd_data : u8    @Dst
    in  rd_en   : bool  @Dst
}

let f = AsyncFifo {
    wr_clk:  sys_clk,     // @Src := SysDomain (adım 1)
    wr_data: pix_d,       // ← E3001: wr_data @Src = SysDomain bekliyor
    rd_clk:  pix_clk,     // @Dst := PixDomain
    rd_en:   pix_en,      // ✓
}
pix_q = f.rd_data         // f.rd_data @Dst = PixDomain (K8 haritası)
```

- `extern module` içinde çözülemeyen `@Ad` E3002 DEĞİL, extern'e özel
  **sembolik alan parametresidir** (`DefKind::DomainParam`,
  name-resolution.md §2). Bilinen bir `domain` adı ya da extern'in
  kendi clock portu (`@wr_clk`) olağan biçimde çözülür.
- Sembolik alan en az bir `clock` portunda taşınmalıdır; aksi halde
  hiç bağlanamaz → **E3002** (extern biçimi: "sembolik alanın clock
  portu yok").
- Birden fazla clock portu olan extern'de saat dışı her port anotasyon
  taşımalıdır → **E3010** (K3 sınırda uygulanır). Tek saatli extern K2
  gibi davranır (anotasyonsuz portlar o saatin alanında). Saatsiz
  extern'in içi görünmez: her çıkışı her girişine kombinasyonel bağlı
  sayılır (en kötü durum özeti, K8b); anotasyonsuz çıkış örnek sitesinde
  o girişlerin K5 join'ini taşır. `@Alan` anotasyonlu port kendi alanında
  kalır. Anotasyonlu çıkışın bağımlılıkları denetlenmez: gövde
  görünmediğinden kullanıcının beyanıdır; anotasyonlu girişe bağlanan
  değer K8 adım 2'deki gibi denetlenir. Yolları bağımsız ve farklı
  alanlarda olan saatsiz extern'in portlarına anotasyon yazılır.
- K8 adım 1'de aynı anahtara (sembolik ya da açık alan) iki farklı
  alandan saat bağlanırsa → **E3014**; anahtar `Error`'a düşer, port
  denetimleri kaskad E3001 üretmez. Bu kural sıradan modüller için de
  geçerlidir (iki clock portu aynı `@Alan`ı taşıyorsa).
- Bağlanmamış sembolik alan (`wr_clk` bağlanmadı) `Error`'dur:
  denetlenemez, yanlış pozitif de üretmez. Bu giriş tarafı içindir: bir
  saat ÇIKIŞININ sembolik alanını hiçbir bağlama vermez; o çıkış K8c'ye
  göre yeni bir alan açar.

#### K8b — Modül Özeti: Örnek Sınırında Kombinasyonel Bağımlılık (ADR-0114)

Her modül için bir kez bir **özet** çıkarılır: hangi çıkış portu hangi
giriş portuna KOMBİNASYONEL bağlıdır (aralarında register olmadan).
Örnek sitesi, çocuğun içini görmeden bu özeti kullanır:

```volt
module Pass {            // saatsiz: özet { y ← a }
    in  a : bool
    out y : bool
    y = a
}

module CdcBridge {
    in  fast_clk  : clock @Fast
    in  slow_clk  : clock @Slow
    in  fast_flag : bool  @Fast
    out slow_flag : bool  @Slow
    let p = Pass { a: fast_flag }   // p.y ← a ← fast_flag  →  p.y @Fast
    slow_flag = p.y                 // ← E3001 (K6)
}
```

Özetin kenarları modül gövdesinden çıkarılır:

- Sürekli atama, `let`, `comb` bloğu; koşul, `match` sınananı ve kol
  muhafızı da işlenendir (K5 son paragrafı). Fonksiyon çağrısının
  argümanları işlenendir (K5, ADR-0081 Karar 9). Atama hedefinin indeks,
  aralık ve part-select ifadeleri de işlenendir: `y[sel] = d`'de `y`,
  `sel`'e de bağlıdır.
- Modül düzeyi `for` isim çözümlemeden önce açılır (ADR-0056); açılmış
  gövde sıradan deyimlerdir.
- `on` bloğu, register ve `sync()`/`sync3()` yolu KESER.
- Alt örnek: `inst.out` okuması, çocuğun özetinde `out`un bağlı olduğu
  girişlere bağlanan ifadelerin okumasıdır. Özet çocuktan başlayarak
  hesaplanır; aynı modülün her örneği aynı özeti kullanır; generic
  modülün her açılımı (ADR-0041) ayrı modüldür ve ayrı özet alır.
  Örnekleme döngüsü zaten E1006'dır. Örnekler üzerinden kurulan
  kombinasyonel döngü özeti sonsuz kılmaz: özet bir erişilebilirlik
  kümesidir.
- Yerleşik primitifin özeti bir tablodur; her satırı primitifin
  ürettiği SystemVerilog'un kombinasyonel yol analiziyle (Yosys)
  denetlenir (ADR-0114 K7). `EdgeDetect`: `rising`, `falling`, `both` ←
  `signal`; `RoundRobinArbiter`, `PriorityArbiter`: `grant` ← `req`.
  Öteki primitiflerin (FIFO, RAM, `Counter`, `ShiftRegister`, CDC
  primitifleri) bütün çıkışları register'dır: özetleri boştur.
- Extern'in içi görünmez. Saatsiz extern'in her çıkışı her girişe bağlı
  sayılır (en kötü durum, K8a). Saatli extern'in özeti
  boştur: çıkışlar saat haritasından alanını alır (K8a) ve E4007 onun
  içinden geçen yolu görmez (ADR-0114 sınırı).
- Özet port düzeyindedir, bit düzeyinde değil: `y[0] = a`, `y[1] = b`
  olan `y` iki girişe de bağlıdır.

Özet üç yerde kullanılır:

1. **Saat alanı (K8 adım 3):** saatsiz hedefin anotasyonsuz çıkışı,
   özette bağlı olduğu girişlere bağlanan değerlerin K5 join'ini taşır;
   anotasyonlu giriş kendi alanıyla katılır. Saatsiz Volt modülünün
   `@Alan` anotasyonlu çıkışı kendi alanında kalır, ama özette bağlı
   olduğu anotasyonsuz girişlere bağlanan değerler o alanda olmalıdır:
   başka alandan gelen değer kapının içinden senkronizörsüz geçer →
   **E3001 örnek sitesinde**, o bağlamada, çıkış başına bir kez; çıkışın
   okumaları anotasyonun alanını taşır (kaskad yok). Anotasyonlu giriş
   modülün içinde denetlenir (K6), örnek sitesinde ikinci kez değil.
   Saatsiz extern'de anotasyonlu çıkışın bağımlılıkları denetlenmez:
   kullanıcının beyanıdır; anotasyonlu girişe bağlanan değer K8 adım
   2'deki gibi denetlenir (K8a). Saatli hedefte değişiklik yoktur.
2. **Tanının yeri:** saatsiz modül iki farklı alandan gelen girişleri
   aynı çıkışta birleştiriyorsa **E3001 örnek sitesinde** verilir,
   çıkış okunmasa da (kapı netlist'te vardır) — iki bağlama etiketlenir,
   not çıkışın hangi girişlere bağlı olduğunu söyler (`'And2.y' depends
   on 'a' and 'b'`). Örnek başına bir kez; çıkış `Error` olur, okumaları
   kaskad üretmez. Modülün içinde tanı yoktur (içeride anotasyonsuz
   portlar Timeless'tır); fonksiyon çağrısıyla aynı kural (K5). Bağımsız yollar
   (`y1 = a1`, `y2 = a2`) ayrı alanlardan beslenebilir; hiçbir girişi
   okumayan çıkış sabittir (Timeless). Çıkış başka bir alana atanırsa
   K6'nın E3001'i geçerlidir; `sync()` kaynağı bileşik olamadığından
   (`sync(p.y, clk)` E0003) çıkış önce bir `let` ile adlandırılır:
   `let p_y_raw = p.y` ve `slow_flag = sync(p_y_raw, slow_clk)`. Ad,
   birimdeki bir tanımla ya da bir örnek çıkışı için üretilen SV adıyla
   (`<örnek>_<port>`, ADR-0090) çakışırsa sıradaki boş ad (`p_y_raw_2`,
   `p_y_raw_3`, …) seçilir. Okuma bir `on`/`comb` bloğu içindeyse iki
   `let` bloğun üstüne yazılır (`let p_y_raw = p.y`, `let p_y_raw_sync =
   sync(p_y_raw, slow_clk)`) ve blok senkronize adı okur. `sync()` tek
   biti köprüler (K9): çok bitli çıkışta makinece uygulanan öneri yoktur.
3. **El sıkışma (E4007, ADR-0050 §4):** üretici `valid`'den `ready`'ye
   yol, örnek çıkışlarından özet üzerinden geçer; tanının notu yolu
   örnekle yazar (`tx.valid <- g.y (AndGate: y <- b) <- tx_ready`).
   Özet, hangi bağımlılığın yalnız saatsiz extern'in en kötü durum
   varsayımıyla kurulduğunu da taşır. Varsayımla kurulan yol da
   E4007'dir; tanının notu yolun varsayımla kurulduğunu söyler, çözüm
   `valid`'i register'da üretmektir. `@no_protocol_check` E4007'yi
   etkilemez (ADR-0050: yalnız protokol kontratları).

Güven seviyesi (K11) özeti kullanmaz: örnekleme kuralı (sınıflandırılmış
girişlerin en yükseği) tutucu olarak kalır.

#### K8c — Örneğin Saat Çıkışı ve Saat Kimliği (ADR-0150)

Bir örneğin saat çıkışı (PLL, saat tamponu; `extern` ya da Volt modülü)
alanını hiçbir saat bağlamasından almaz. Açıklaması yoksa
(`out c0 : clock`) ya da hiçbir giriş saatinin bağlamadığı sembolik bir
alansa (`out c1 : clock @Out1`), K8 adım 1'de (örnek, anahtar) başına
**yeni bir saat alanı** açılır: görünen adı `örnek.port` (`p.c0`), kenarı
K2'deki gibi posedge. Aynı sembolik adı taşıyan çıkışlar ve veri portları
o alanı paylaşır (bir anotasyon örnekte tek saattir, E3014'ün kuralı).
Giriş saatinin adıyla (`out o : clock @refclk`, saat tamponu) ya da
bildirilmiş bir alanla (`out c0 : clock @Fast`) açıklanmış çıkış bugünkü
gibi o alandadır.

```volt
extern module Pll2 {
    in  refclk : clock
    out c0     : clock          // her örnekte yeni alan: p.c0
    out c1     : clock @Out1    // bağlanmamış sembolik: yeni alan p.c1
}
let p  = Pll2 { refclk: osc }
let a0 = A { clk: p.c0, d: x }  // ← E3001: x @Osc, a0.d @p.c0 (K6)
let q  = Pll2 { refclk: osc }   // q.c0 p.c0'dan ayrı bir saattir
```

Aynı PLL'in iki çıkışı ilişkisiz saat sayılır; aralarındaki yol da bir
senkronizör ister. `sync()` bir örnek çıkışı saatini adlandıramaz
(`sync(x, p.c0)` desteklenmez): kesişme, saat portu o çıkışa bağlı bir
alt modülde yazılır. PLL saatini üst modülden saat çıkışı olarak vermek
(`cout = p.c0`) çıkışa bildirilmiş bir alan ister (`out c0 : clock @Fast`
ve `out cout : clock @Fast`); bildirilmiş alan kullanıcının "aynı saat"
beyanıdır.

**Saat kimliği.** "Bir saat" denetime göre şudur:

| Denetim | Saat kimliği |
|---|---|
| CDC (K5-K9, E3001) | alan |
| Reset paylaşımı (ADR-0065 R5/R5': E3003, W3010) | alan |
| Reset yakınsaması (ADR-0065 R6: E3003) | ağ (saat portu ya da örnek çıkışı) |
| Çok saat kipi (K2/K3: E3010) | port |

Reset paylaşımında bir otomatik reset portunu örnekleyen saatler: ham
reset portuyla beslenmeyen, reset'li ve flop sürebilen saat portları ve
otomatik reset'li bir çocuk saat portuna bağlanan örnek çıkışı saatleri
(reset'i çocuğun o saatinin reset'idir). Bir Volt çocuğu otomatik reset
portunu kendi içindeki bir saatte (bir örnek çıkışı saati; torunlarınınki
dahil) örnekliyorsa ebeveyn o porta bağladığı reset'in örnekleyicilerini
çocuğun örnekleyicilerinden alır (ADR-0158): çocuğun saat portu ebeveynin
ona bağladığı saattir (ham reset portuyla beslenen saat sayılmaz), iç saat
örnek yoluyla adlanır (`w.p.c0`) ve bildirilmiş alanı varsa o alandır,
yoksa örnek yoluyla ayrı bir saattir. Böyle bir çocuğa bağlanan saat yalnız
çocukta reset örnekliyorsa sayılır. Aynı tasarımın tek modüllü ve
hiyerarşik biçimi aynı tanıyı alır. Bir saat portu `on saat` /
`on saat.reset`, `reg(saat)`, reset taşıyan bir örnek bağlaması,
`sync(_, saat)` ya da modülün bir `sync()` kaynağını yakalayan saat
olarak (yakalama register'ı `sync_<x>_src`: kaynak açıklamalı bir port
ve bu saat alanının modüldeki ilk saat portuysa) flop sürer. Bir saatin
yalnız bir açıklamada geçmesi (`@saat`), yalnız bir saat çıkış portuna
atanması (`co = saat`, `cout = p.c0`) ya da yalnız kontratları örneklemesi
flop sürmez. Kenarsız alanın saati (`clock = none`) hiçbir flop süremez ve
reset örneklemez (ADR-0156). Aynı alandaki ikinci saat ayrı sayılmaz:
`in c1 : clock @c0` ile c0 ve c1 tek saattir. Modül bir örnek çıkışı
saatine reset senkronize edemez; o saatle çalışan çocuk ham reset portunu
alır ve senkronizörü kendi saatinde ekler. Saat bir çocuğun içindeyse
yol üstündeki her modül ham reset portu alır ve onu bağlar (`rst: rst`). Yakınsamada (R6) iki ağ, aynı
alanda olsalar da iki ayrı senkronizör zinciridir.

### K9 — `sync()` Köprüsü

Tek meşru CDC geçiş yolu:

```volt
out slow_data : u8 @Slow
slow_data = sync(fast_data, slow_clk);   // ✓ geçerli
```

```rust
// sync yerleşik fonksiyon — özel tip kuralı
fn synth_sync_call(&mut self, args: &[Idx<Expr>], span: Span) -> TypeId {
    if args.len() != 2 {
        return self.err_arity(2, args.len(), span);
    }

    let data_ty = self.synth(args[0]);
    let src_dom = self.expr_domain(args[0]);
    let dst_dom = self.clock_arg_domain(args[1]);

    // Aynı domain → gereksiz senkronizatör
    if src_dom == dst_dom {
        self.warn(W3002, span,
            "sync() aynı saat alanı içinde gereksiz",
            "doğrudan atama yeterli");
    }

    // Çok bitli veri uyarısı
    if let Some(w) = self.width_of(data_ty) {
        if w > 1 {
            self.warn(W3003, span,
                format!("{}-bit sinyal için iki-flop senkronizasyonu \
                         bit tutarlılığı garanti etmez", w),
                "gray kodlama veya AsyncFifo kullanın");
        }
    }

    self.set_expr_domain(span, dst_dom);   // çıkış hedef domain'de
    data_ty
}
```

**Neden çok bitli uyarısı:** İki-flop senkronizatör her biti
bağımsız senkronize eder. Bitler farklı saat kenarlarında
yakalanabilir → geçersiz ara değer. Bu Arch HDL'in de kabul
ettiği bir sınır.

**Kaynak reset olamaz (ADR-0124):** `sync()`/`sync3()` veri köprüsüdür;
kaynağın tipi `reset` ise E2003. Senkronizörün aşamaları hedef alanın
reset'iyle temizlenir: kaynak o reset'in kendisiyse çıkış reset assert
olduğu sürece temizdir (active_high reset hiç çıkmaz, active_low yalnız
tesadüfen). Reset ham reset portundan türetilen zincirle senkronlanır
(ADR-0065 §2) ve alt modüle otomatik reset portuyla gider; reset tipli bir
porta yalnız reset giriş portunun adı bağlanır (sv-mapping.md §9).

---

## 3. Çıkarım Akışı

```
1. MODÜL TARAMASI
   Clock portlarını topla
   Tek saat → default_domain belirle
   Çok saat → multi_clock_mode aç

2. PORT ATAMASI
   Açık @Domain varsa kullan
   Yoksa: tek saat → default; çok saat → E3010

3. REGISTER ATAMASI
   reg(clk) varsa kullan
   Yoksa: 'on' bloklarından çıkar (K4)

4. KOMBİNASYONEL YAYILIM
   İfade ağacında aşağıdan yukarı join (K5)
   Her join'de CDC kontrolü

5. ATAMA KONTROLÜ
   lhs.domain vs rhs.domain (K6)

6. ÖRNEK KONTROLÜ
   Saat bağlantılarından harita, sonra port kontrolü (K8)
   Saatsiz hedefte çıkış alanı modül özetinden (K8b; özetler
   çocuktan başlayarak, birim başına bir kez)

7. KISIT ÇÖZÜMÜ
   Kalan Unresolved değişkenler
   Çözülemezse → E3010
```

---

## 4. Hata Mesajları

### E3001 — Kombinasyonel CDC

```
error[E3001]: farklı saat alanları kombinasyonel olarak birleşemez
  ┌─ design.volt:14:15
  │
14│     let bad = fast_sig & slow_sig;
  │               ^^^^^^^^   ^^^^^^^^ @Slow (satır 6)
  │               │
  │               @Fast (satır 5)
  │
  = neden: iki saat alanından gelen sinyaller kapıda
           birleşince geçici darbe (glitch) üretir;
           bu darbe sonraki register'da yanlış yakalanır
  = çözüm: önce senkronize edin
           let synced = sync(fast_sig, slow_clk);
           let ok = synced & slow_sig;
  = daha fazla: volt explain E3001
```

### E3001 — Atama CDC

```
error[E3001]: saat alanları arasında doğrudan atama
  ┌─ design.volt:12:16
  │
12│     slow_out = fast_data;
  │     ^^^^^^^^   ^^^^^^^^^ @Fast (100 MHz)
  │     │
  │     @Slow (25 MHz)
  │
  = neden: hedef register kaynak sinyali kararsız anda
           yakalayabilir (metastabilite)
  = çözüm: slow_out = sync(fast_data, slow_clk);
  = not: 8-bit veri için AsyncFifo daha güvenli olabilir
  = daha fazla: volt explain E3001
```

### E3010 — Belirsiz Domain

```
error[E3010]: sinyalin saat alanı belirlenemiyor
  ┌─ design.volt:5:9
  │
3 │     in  fast_clk : clock
  │         -------- aday: @Fast
4 │     in  slow_clk : clock
  │         -------- aday: @Slow
5 │     in  data     : u8
  │         ^^^^
  │
  = neden: modülde birden fazla saat alanı var
  = çözüm: in data : u8 @Fast
  = daha fazla: volt explain E3010
```

---

## 5. Hata ve Uyarı Kodları

```
E3001  Saat alanı uyumsuzluğu (CDC)
E3002  Tanımsız saat alanı
E3003  Sıfırlama alanı uyumsuzluğu (RDC)
E3004  Sıfırlama sekans ihlali
E3005  Koşullu sıfırlama karşılanmadı
E3006  Güç alanı geçişi izolasyonsuz [V1]
E3007  Güç sekans ihlali [V1]
E3008  Retention eksik [V1]
E3009  Bilgi akışı ihlali (trust_level) (ADR-0052, K11)
E3010  Domain belirsiz (çoklu saat, anotasyon yok)
E3011  Register birden fazla domainden yazılıyor
E3012  'on' bloğunda yabancı domain sinyali okunuyor
E3013  Bundle alanları farklı saat alanlarında (ADR-0039)
E3014  Aynı sembolik saat alanına iki farklı saat bağlandı (ADR-0047)
E3015  Fonksiyon gövdesinde declassify (ADR-0081)

W3001  Register hiç yazılmıyor
W3002  Gereksiz sync() (aynı domain)
W3003  Çok bitli sync() — bit tutarlılığı garanti değil
W3004  Kullanılmayan domain tanımı
W3007  Harici çift yönlü sinyal senkronizasyonsuz okunuyor (ADR-0051)
W3008  Bilinçli güven düşürme (declassify) — gözden geçirilmeli (ADR-0052)
```

E0016 (gerekçesiz declassify) sözdizimi kodudur; grammar-full.ebnf §18.

---

## 6. UX Doğrulama Testi

Bu kuralların UX Anayasası'na uygunluğu:

```
SENARYO                          KULLANICI GÖRÜR MÜ?
──────────────────────────────────────────────────────
Tek saatli sayaç                 Hayır — domain görünmez
İki saat, anotasyonsuz           EVET — E3010, öğretici
İki saat, anotasyonlu, doğru     Hayır — sessiz geçer
İki saat, CDC ihlali             EVET — E3001, çözüm gösteriyor
sync() ile doğru köprü           Hayır — sessiz geçer
```

**Kural:** Kullanıcı sadece **gerçek bir sorun** olduğunda
domain kavramıyla karşılaşır. Bu UX Anayasası'nın
"cezalandırma" testinden geçer.

---

## 7. Uygulama Sırası

```
F2c-1 (1 hafta):
  DomainId, DomainInfo yapıları
  K1, K2 (açık anotasyon + tek saat)
  → Tek saatli tasarımlar çalışıyor

F2c-2 (1 hafta):
  K4, K5 (register + kombinasyonel yayılım)
  E3001 kombinasyonel hatası
  → CDC ihlali yakalanıyor ← VOLT'UN VAADİ

F2c-3 (1 hafta):
  K3, K6 (çoklu saat, atama)
  E3010 belirsizlik hatası

F2c-4 (1 hafta):
  K8, K9 (örnekleme, sync())
  Hata mesajı cilası
  → F2 tamamlandı
```

**F2c-2 sonu = projenin en önemli anı.** İlk kez CDC hatası
derlenmiyor.

---

## 8. Test Vektörleri

```
DURUM                                    BEKLENEN
──────────────────────────────────────────────────────────
Tek saat, anotasyonsuz                   ✓ derlenir
Tek saat, açık @Domain                   ✓ derlenir
İki saat, tümü anotasyonlu, uyumlu       ✓ derlenir
sync() ile CDC köprüsü                   ✓ derlenir
Sabit atama (Timeless)                   ✓ derlenir
──────────────────────────────────────────────────────────
İki saat, anotasyonsuz sinyal            ✗ E3010
Farklı domain doğrudan atama             ✗ E3001
Kombinasyonel domain karışımı            ✗ E3001
Register iki 'on' bloğunda               ✗ E3011
Tanımsız domain referansı                ✗ E3002
Extern: sembolik alan, doğru bağlanmış   ✓ derlenir (ADR-0047)
Extern: yanlış alandan port bağlama      ✗ E3001 (ADR-0047)
Extern: sembolik alana iki farklı saat   ✗ E3014 (ADR-0047)
Extern: sembolik alanın clock portu yok  ✗ E3002 (ADR-0047)
Extern: çok saat, anotasyonsuz port      ✗ E3010 (ADR-0047)
Saatsiz modül, çıkışı başka alana         ✗ E3001 (ADR-0114)
Saatsiz modül iki alanı birleştiriyor     ✗ E3001 örnek sitesinde (ADR-0114)
Saatsiz modül, bağımsız iki yol iki alan  ✓ derlenir (ADR-0114)
Saatsiz modül, sabit çıkış başka alana    ✓ derlenir (ADR-0114)
İç içe saatsiz modül, çıkışı başka alana  ✗ E3001 (ADR-0114)
Saatsiz extern, çıkışı başka alana        ✗ E3001 (ADR-0114)
Saatsiz modül çıkışı sync() ile köprüde   ✓ derlenir (ADR-0114)
Saatsiz extern, anotasyonlu bağımsız yol  ✓ derlenir (ADR-0114)
Saatsiz modül, @Fast çıkışa @Slow değer   ✗ E3001 örnek sitesinde (ADR-0114)
Saatsiz extern: beyanlı @Fast çıkış       ✓ derlenir: bağımlılığı denetlenmez (ADR-0114)
Saatsiz extern, varsayımsal valid→ready   ✗ E4007 (ADR-0114)
Aynı domain içinde sync()                ⚠ W3002
8-bit sync()                             ⚠ W3003
```
