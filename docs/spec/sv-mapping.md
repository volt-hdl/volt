# Volt → SystemVerilog Eşleme Spesifikasyonu

> STATÜ: BAĞLAYICI SPESİFİKASYON
> Her Volt yapısının ürettiği SystemVerilog burada tanımlıdır.
> Hedef standart: IEEE 1800-2017
> Karar kayıtları: ADR-0008 (çıktı stili §0, yasak liste §11), ADR-0012 (1:1 modül, isim korunumu İ1/İ2), ADR-0010 (string template üretim, CIRCT ertelendi), ADR-0151 (reset değeri çalışma zamanı değeri okumaz §3-4)

---

## 0. Temel İlkeler

```
İ1. İSİM KORUNUMU
    Volt'taki her tanımlayıcı SV'de aynı isimle görünür.
    → Constraints dosyaları (SDC/XDC) çalışmaya devam eder.

İ2. 1:1 MODÜL EŞLEMESİ
    Bir Volt modülü → bir SV modülü.
    → ECO mühendisi kaynağı tanıyabilir.

İ3. always_ff / always_comb
    Çıplak `always` ASLA kullanılmaz.
    → Lint araçları latch/race uyarısı vermez.

İ4. AÇIK GENİŞLİK
    Her sinyal genişliği açıkça yazılır: logic [7:0]
    → Örtük genişlik çıkarımı yok.

İ5. YORUM KORUNUMU
    /// belgeleme yorumları SV'ye aktarılır.
```

---

## 1. Modül

### Volt
```volt
/// 8-bit sayaç
module Counter {
    in  clk    : clock
    in  enable : bool
    out count  : u8
}
```

### SystemVerilog
```systemverilog
// 8-bit sayaç
module Counter (
    input  logic       clk,
    input  logic       rst,
    input  logic       enable,
    output logic [7:0] count
);
endmodule
```

**Kurallar:**
- `clock` tipi → `input logic clk`; saat çıkış portu (`out co : clock`,
  modülün sürdüğü saat: `co = ci`, `c0 = p.c0`) → `output logic co`,
  saat portlarının yerinde (ADR-0159). Çıkış saatinin alanı ve reset
  kuralı bir `extern` modülün saat çıkışınınkiyle aynıdır
  (domain-inference.md K8c)
- Reset portu **otomatik eklenir** (bkz. §7)
- Port sırası: clock → reset → diğer inputlar → inout/opendrain → outputlar
- `inout` / `opendrain` portu `inout wire` (IEEE 1800 23.2.2.3: inout bir
  net olmalı) — bkz. §17 (ADR-0051)
- Belgeleme yorumu `///` → `//` olarak aktarılır

---

## 2. Tipler

| Volt | SystemVerilog | Not |
|------|---------------|-----|
| `bool` | `logic` | tek bit |
| `u8` | `logic [7:0]` | işaretsiz |
| `u16` | `logic [15:0]` | |
| `u32` | `logic [31:0]` | |
| `u64` | `logic [63:0]` | |
| `i8` | `logic signed [7:0]` | işaretli |
| `i16` | `logic signed [15:0]` | |
| `i32` | `logic signed [31:0]` | |
| `bits<N>` | `logic [N-1:0]` | aritmetiksiz |
| `uint<N>` | `logic [N-1:0]` | genişliği sabit ifade (ADR-0041) |
| `sint<N>` | `logic signed [N-1:0]` | işaretli eşi (ADR-0041) |
| `clock` | `logic` | port bağlamında |
| `[T; N]` | `T_sv ad [0:N-1]` | unpacked dizi (ADR-0035); boyut isimden SONRA — sentez araçları BRAM/dağıtık RAM'e eşleyebilir. Yalnız `reg` bildirimlerinde |
| `[T; N]` port / `wire` | `logic [N*W-1:0] ad` | PAKETLENMİŞ vektör (ADR-0056): Yosys unpacked dizi portu kabul etmez. Eleman erişimi `ad[W*i +: W]` (literal indekste katlanır: `ad[8 +: 8]`), işaretli eleman `$signed(ad[...])`; bütün dizi ataması vektör kopyası |

**Örnek:**
```volt
in  data  : u8
in  flag  : bool
out sum   : i16
in  bus   : bits<4>
in  mem   : [u8; 16]
```
```systemverilog
input  logic       [7:0]  data,
input  logic              flag,
output logic signed [15:0] sum,
input  logic       [3:0]  bus,
input  logic       [7:0]  mem [15:0]
```

---

## 3. Register Bildirimi

### Volt
```volt
reg count : u8 = 0
```

### SystemVerilog
```systemverilog
logic [7:0] count;
```

**Kural:** Başlangıç değeri bildirimde değil, reset bloğunda
üretilir (bkz. §4).

**Kural:** Struct tipli register alan başına bir SV sinyalidir:
`reg p : P` → `p_a`, `p_b`; iç içe alan `p_i_x`, dizi alanı paketlenmiş
tek sinyal `p_arr` (ADR-0077 Karar 5; ad `<register>_<alan yolu>`, yol `_`
ile). Kısıt dosyaları register'ı bu adlarla seçer (cli-contract,
`get_cells {p_a_reg* p_b_reg*}`; ADR-0154).

**Kural:** Başlangıç değeri (reset değeri) her tipte bir çalışma
zamanı değeri okumaz (ADR-0151; struct için ADR-0077 Karar 4). Tanım
yapısaldır: ifadedeki her ad, ad çözümlemesindeki türüne göre
denetlenir. İzin verilen adlar: `const`, generic const parametresi,
enum varyantı, tip ve struct adı, fonksiyon (argümanları da bu kurala
uyar) ve argümanlarının fonksiyonu olan yerleşikler (`clog2`, `zext`
vb.). Port, register, `wire`, `let`, örnek ve örnek çıkışı, döngü
değişkeni, `sync()`, `prev()` ya da başka bir ad türü E2021'dir.
Literaller ad değildir. Değer hesaplanmaz: i128'e sığmayan literal ve
sabitten seçim (`K[3:0]`) kabul edilir. Gerekçe: değer reset etkinken
yüklenir; bir sinyal orada saat alanı ve güven denetimlerinin dışında
kalırdı, asenkron reset'te sinyal reset değeri standart bir flip-flop
değildir. Hiç örneklenmemiş generic şablonda da kural aynıdır (generic
parametre bir derleme zamanı adıdır); şablonun SV'si üretilmez (W1006).

```volt
reg r : u8 = a              // ✗ E2021: 'a' bir port
reg r : u8 = 0              // ✓ sinyal 'on' bloğunda yüklenir
reg m : u4 = K[3:0] as u4   // ✓ sabitten seçim
```

---

## 4. Sıralı Blok (`on`)

### Volt
```volt
reg count : u8 = 0

on clk {
    if enable {
        count <= count + 1
    }
}
```

### SystemVerilog
```systemverilog
logic [7:0] count;

always_ff @(posedge clk) begin
    if (rst) begin
        count <= 8'd0;
    end else begin
        if (enable) begin
            count <= count + 8'd1;
        end
    end
end
```

**Kurallar:**
- Reset bloğu **otomatik eklenir**, `reg` bildirimindeki
  başlangıç değeri kullanılır; bu değer bir çalışma zamanı değeri
  okumaz (§3), asenkron reset varyantında da
- Varsayılan: senkron reset, aktif-yüksek
- Sayısal literaller genişliğe göre boyutlandırılır: `8'd1`
- Her `if` bloğu `begin`/`end` ile sarılır (lint dostu)

### Asenkron Reset Varyantı

```volt
domain AsyncDomain {
    clock = posedge
    reset = async active_low
}

module Foo {
    in clk : clock @AsyncDomain
    reg x : u8 = 0
    on clk { x <= x + 1 }
}
```
```systemverilog
always_ff @(posedge clk or negedge rst_n) begin
    if (!rst_n) begin
        x <= 8'd0;
    end else begin
        x <= x + 8'd1;
    end
end
```

---

## 5. Kombinasyonel Atama

### 5.1 Basit Bağlantı

```volt
out result : u8
result = count
```
```systemverilog
assign result = count;
```

### 5.2 `let` Bağlaması

```volt
let sum = a + b;
let doubled = sum << 1;
```
```systemverilog
wire [8:0] sum = a + b;
wire [9:0] doubled = sum << 1;
```

**Kural:** `let` → `wire`; genişlik açık tip yazılmışsa ANOTASYONDAN,
yoksa tip çıkarımından gelir (ADR-0041). Anotasyon operanddan genişse
operandlar boyut dönüşümüyle açık genişletilir: `let p : i32 = t * c`
(t, c: i16) → `wire signed [31:0] p = 32'(t) * 32'(c);` (§16).

### 5.3 Koşullu İfade

```volt
out y : u8
y = if sel { a } else { b }
```
```systemverilog
assign y = sel ? a : b;
```

### 5.4 Çok Dallı Koşul

```volt
y = if a { 1 } else if b { 2 } else { 3 }
```
```systemverilog
assign y = a ? 8'd1 : (b ? 8'd2 : 8'd3);
```

---

## 6. Operatörler

| Volt | SystemVerilog | Not |
|------|---------------|-----|
| `+` `-` `*` | `+` `-` `*` | doğrudan |
| `/` `%` | `/` `%` | sentez uyarısı üretilir |
| `&` `\|` `^` | `&` `\|` `^` | bit düzeyi |
| `~` | `~` | bit değilleme |
| `!` | `!` | mantıksal değilleme |
| `&&` `\|\|` | `&&` `\|\|` | mantıksal |
| `==` `!=` | `==` `!=` | |
| `<` `>` `<=` `>=` | `<` `>` `<=` `>=` | |
| `<<` | `<<` | sol kaydırma (işaretten bağımsız) |
| `>>` (işaretsiz sol operand) | `>>` | mantıksal kaydırma |
| `>>` (işaretli sol operand) | `>>>` | aritmetik kaydırma, işaret korunur (ADR-0036); sabit miktar K ≥ N ise `a >>> (N-1)` yazılır: değer aynıdır (her bit işaret biti), biçim Verilator 5.050–5.052'nin sabit büyük kaydırma hatasından kaçınır (ADR-0120) |
| `a as u16` | `{{8{1'b0}}, a}` | zero-extend |
| `a as i16` | `{{8{a[7]}}, a}` | sign-extend |
| `a as i32` (a: u32, aynı genişlik) | `$signed(a)` | işaret yeniden yorumlama (ADR-0036); öz-belirlenimli sınır |
| `a as u32` (a: i32, aynı genişlik) | `$unsigned(a)` | işaret yeniden yorumlama (ADR-0036) |
| `a[3]` | `a[3]` | bit seçimi |
| `a[7:4]` | `a[7:4]` | aralık seçimi |

**Genişlik kuralı:**
```volt
let s = a + b;   // a: u8, b: u8 → s: u9
```
```systemverilog
wire [8:0] s = {1'b0, a} + {1'b0, b};
```
Taşma genişlemesi açık zero-extend ile yapılır.

---

## 7. Reset Portu Üretimi

Reset portu kullanıcı yazmadan otomatik eklenir:

```
Domain reset ayarı          Üretilen port      always_ff
─────────────────────────────────────────────────────────────
sync, active_high (vars.)   input logic rst    @(posedge clk)
                                                if (rst)
sync, active_low            input logic rst_n  @(posedge clk)
                                                if (!rst_n)
async, active_high          input logic rst    @(posedge clk or
                                                  posedge rst)
async, active_low           input logic rst_n  @(posedge clk or
                                                  negedge rst_n)
none                        (port yok)         @(posedge clk)
                                                (reset bloğu yok)
```

**Açık reset kontrolü:**
```volt
in rst : reset(async, active_low)   // isim: rst_n olur
```

### 7.1 Ham reset ve çocuğun otomatik reset portu (ADR-0065, ADR-0152)

Ham reset portu (`in r : reset(...)`) beslediği her saat için iki aşamalı
bir bırakma zinciri üretir (`rst_sync_<saat>_stage0`, `_stage1`: asenkron
etkinleşme, saatin kenarıyla bırakma). O alanın register'ları zincirin son
aşamasıyla sıfırlanır; alan otomatik port almaz (ADR-0065 §1-§2).
Kenarsız alanın (`clock = none`) saatine zincir üretilmez: zincir bir
çocuğun otomatik reset'i için gerekiyorsa E3016 verilir; alana
`reset = none` yazılır (ADR-0156).

Ebeveyn bir çocuğu örneklediğinde çocuğun otomatik `rst`/`rst_n` portuna
şu bağlanır:

1. **Aday saatler.** Çocuğun o porta ait saatlerinden reset örnekleyenler
   aday olur. Bir saat, çocukta `on saat`, `reg(saat)`, flop'larını
   reset'leyen bir yerleşik saat portu, bir Volt modülü örneğinin bağlaması
   ya da `sync(_, saat)` ile kullanılıyorsa reset örnekler. Bir
   `extern module` örneğinin bağlaması ve reset'siz yerleşik saat portu
   (`AsyncDualPortRam.wr_clk`) reset taşımaz; hiç kullanılmayan saat reset
   örneklemez. Saat kimliği alandır (ADR-0150): reset örnekleyen bir
   saatin alanındaki her saat adaydır. Hiçbir saat reset örneklemiyorsa
   bütün saatler adaydır. Bir `sync()` kaynağının yakalama register'ının
   saati bu listede yoktur; o register'ın reset'i iki alanda
   paylaşılıyorsa volt-hir bunu R5/R5' ile çocukta bildirir (E3003,
   W3010; domain-inference.md K8c, ADR-0156).
2. **Zincir.** Adaylardan, ebeveynde reset'i ham portla beslenen ve aynı
   polariteli bir saat portuna bağlananın zinciri bağlanır (çocuğun port
   sırasıyla ilki): `.rst(rst_sync_<ebeveyn saati>_stage1)`.
3. **Zincir yoksa** ebeveynin aynı adlı otomatik portu bağlanır; ebeveynin
   öyle bir portu yoksa E4011.

Üretici bağladığı zinciri denetler: zincirin saati, çocuğun o portu okuyan
register'larının (portu geçirdiği alt örneklerinkiler dahil) saatlerinden
hiçbiriyle aynı alanda değilse bağlantı üretilmez, E3003. Böyle bir çocuk
reset'i kendisi senkronlar: ham bir reset portu alır ve ebeveynin ham
reset'i ona bağlanır (`in rst : reset(async, active_high)`,
`rst: ext_rst`).
Register'lardan biri çocuğun bir saat portunda değil de içindeki bir
saatte (bir örnek çıkışı saati; torunlarınınki dahil) çalışıyorsa ebeveyn
ona reset senkronlayamaz: bağlantı üretilmez, E4011 (aynı tasarımın tek
modüllü biçimindeki adım 3 gibi; ADR-0158). Yol üstündeki her modül ham
reset portu alır ve onu bağlar; o saatle çalışan modül senkronizörü kendi
saatinde ekler.

---

## 8. CDC Köprüsü

### Volt
```volt
out slow_data : u8
slow_data = sync(fast_data, slow_clk)
```

### SystemVerilog
```systemverilog
// CDC senkronizatörü: fast_clk -> slow_clk
logic [7:0] sync_fast_data_stage0;
logic [7:0] sync_fast_data_stage1;

always_ff @(posedge slow_clk) begin
    if (rst) begin
        sync_fast_data_stage0 <= 8'd0;
        sync_fast_data_stage1 <= 8'd0;
    end else begin
        sync_fast_data_stage0 <= fast_data;
        sync_fast_data_stage1 <= sync_fast_data_stage0;
    end
end

assign slow_data = sync_fast_data_stage1;
```

**Kurallar:**
- İsimlendirme: `sync_<kaynak_sinyal>_stage<N>`
- İki flip-flop varsayılan (3 için `sync3()` kullanılır)
- Yorum satırı otomatik eklenir (SDC için ipucu)
- SDC'de `set_false_path` üretilir (F4'te)
- Kaynak `reset` tipinde olamaz: E2003 (ADR-0124). Aşamalar hedef alanın
  reset'iyle temizlenir; kaynak o reset'in kendisiyse çıkış reset assert
  olduğu sürece temiz kalır ve active_high bir reset hiç çıkmaz. Bir
  reset'in senkronizörü, ham reset portundan türetilen bırakma zinciridir
  (§7, ADR-0065 §2).

---

## 9. Modül Örnekleme

### Volt
```volt
let u = Uart { clk: clk, data: tx_data };
out busy : bool
busy = u.busy;
```

### SystemVerilog
```systemverilog
logic u_busy;

Uart u (
    .clk  (clk),
    .rst  (rst),
    .data (tx_data),
    .busy (u_busy)
);

assign busy = u_busy;
```

**Kurallar:**
- İsimli port bağlama (positional asla kullanılmaz)
- Çıkış sinyalleri için `<örnek>_<port>` wire üretilir; bir Volt
  modülünün saat çıkış portu da bir çıkıştır (`logic cp_co;`,
  `.co (cp_co)`, okuması `cp.co`), örnek literalinde ona değer yazmak
  E4011'dir (ADR-0159)
- Clock ve reset otomatik bağlanır
- Reset tipli bir porta yalnız ebeveynin reset giriş portunun adı
  bağlanır (`rst: rst` ya da kısayol `rst`); `let`, `if`, `match` ya da
  `sync()` ile türetilen değer E2003'tür (ADR-0065 §1, ADR-0124). Çocuğa
  ebeveynin senkronize reset'ini vermenin yolu çocukta reset portu
  yazmamaktır: otomatik portu ebeveynin o saat için zincir çıkışına
  bağlanır.
- ADR-0041: çıkış telleri modül gövdesinin BAŞINDA bildirilir (kullanım
  sırasından bağımsız); reset, hedef modülün saat alanı yapılandırmasından
  üst modülün aynı adlı reset portuna bağlanır; bağlanmamış giriş portu
  E4011 (ADR-0072); generic argümanlı örnekleme monomorfizasyonla somut modül adına
  (`FirFilter<8, 16>` → `FirFilter_8_16`) çevrilmiş olarak gelir
- Generic argüman bir derleme zamanı sabitidir (ADR-0148, #471): literal,
  negatif literal (`Scaled<-1>`), parantezli ya da aritmetik sabit ifade
  (`Scaled<(-1)>`, `Scaled<0 - 1>`) ya da örneğin bulunduğu dosyadan
  görünen ve modül kapsamında gölgelenmeyen bir kök const'un adı
  (`Scaled<NEG>`). Değer parametrenin tipine sığmalıdır (`const K : i8`
  için `P<-129>`, işaretsiz parametreye negatif değer: E2010); sabit
  olmayan argüman E2008. `Ad<…> { … }` bir örneklemedir: `<` ile `>`
  arasındaki sabit ifade bir karşılaştırma zinciri sayılmaz; `>`'dan sonra
  `{` gelmeyen `a < -1 > b` ifadedir ve E0010 alır (operator-precedence.md
  §2.1)
- Generic örneğin modül adı: modül adı, ardından her argüman değeri için
  `_` ve değerin ondalık yazılışı (`FirFilter<8, 16>` → `FirFilter_8_16`,
  `FirFilter<0x10, 2>` → `FirFilter_16_2`); negatif değer `n` ve
  büyüklüğünün ondalık yazılışıdır, `-` bir SV adında olamaz
  (`Scaled<-1>`, `Scaled<(-1)>`, `Scaled<0 - 1>` ve `Scaled<NEG>` →
  `Scaled_n1`). Aynı modülün aynı argüman
  değerleriyle her örneği aynı modülü kullanır. Üretilen modül adı derleme
  biriminin modül ad alanındadır: iki FARKLI generic modül aynı adı
  kurarsa (`M<1, 8>` ve `M_1<8>` ikisi de `M_1_8`) ya da üretilen ad
  birimde kalan başka bir modülün (generic olmayan modül ya da hiç
  örneklenmeyen generic modül) adıysa E1003. Volt üretilen adı kendiliğinden
  değiştirmez (ADR-0090); modüllerden biri yeniden adlandırılır. Kural
  örneklerin yazılış sırasından ve birimdeki dosya sırasından bağımsızdır
  (#205)
- Generic modülün her örneği her generic parametreye bir argüman verir;
  generic parametrelerin varsayılan değeri yoktur (gramerde `GenericParam`
  `= değer` almaz). Generic argümansız örnek (`M_1<const C: u32>` için
  `M_1 { ... }`) ADR-0041'in argüman sayısı kuralıyla E2003'tür ve hiçbir
  modül adına bağlanmaz: başka bir örneğin kurduğu ad şablonun adıyla aynı
  olsa da (`M<1>` → `M_1`) (#249)
- Her modül adını taşıyan dosyalara yazılır (`rtl/<Modül>.sv`,
  `constraints/<Modül>.sdc`, `constraints/<Modül>.xdc`); SVA dosyası ve
  denetleyici modülü adın küçük harflisini kullanır (`formal/<modül>.sva`,
  `<modül>_sva`). Bu yüzden birimde kalan iki modülün adı (generic olmayan
  modül, hiç örneklenmeyen generic modül ya da generic örneğin ürettiği
  ad) yalnız harf büyüklüğüyle ayrılırsa (`Foo` ve `foo`; `M<8>` → `M_8`
  ve `m_8`) E1003: dosya adlarında harf büyüklüğünü ayırmayan sistemlerde
  (Windows, macOS) iki modülün RTL ve kısıt dosyaları, her sistemde SVA
  dosyaları tek dosya olurdu. Örneklenen generic modülün kendi adı birimde
  kalmaz, dosya yazmaz ve sayılmaz (`bar<1>` → `bar_1` ile `Bar` ayrıdır).
  Volt adı değiştirmez (ADR-0090); kural örneklerin ve dosyaların sırasından
  bağımsızdır, tanı kaynakta sonra gelen addadır (#250)

---

## 10. Sayısal Literaller

| Volt | SystemVerilog | Not |
|------|---------------|-----|
| `0` | `8'd0` | hedef genişliğe göre |
| `42` | `8'd42` | |
| `0xFF` | `8'hFF` | |
| `0b1010` | `4'b1010` | |
| `-1` (i8) | `-8'sd1` | işaretli |
| `true` | `1'b1` | |
| `false` | `1'b0` | |

**Kural:** Literal genişliği bağlamdan çıkarılır. Belirsizse
E2005 hatası verilir.

**Skaler const:** SV'de bildirilmez; kullanıldığı yerde değeriyle,
bildirilen tipin genişliğinde yazılır, bağlam daha genişse bağlamın
genişliğinde (`const B : u8 = 200` u8 çıkışta `8'd200`, u16 çıkışta
`16'd200`). Değer tipine sığdığı için (const-eval.md §4, sığma) iki
genişlik aynı değeri verir.

**Toplu const:** Struct `const`'unun alanı (iç içe alan ve dizi alanının
elemanı dahil) ve sabit dizinin elemanı SV'de bildirilmez; kullanıldığı
her yerde (alan okuma, bütün struct'ın ataması, port bağlantısı,
karşılaştırması ve reset değeri, bütün dizinin reset değeri) skaler const
gibi değeriyle, alanın ya da elemanın bildirilen tipinin genişliğinde
yazılır, bağlam daha genişse bağlamın genişliğinde. Değer kesin
hesaplanır (const-eval.md §4): `const A : u8 = 255` ile
`const Q : P = P { a: (A + 1) / 2 }` için `Q.a` u8 çıkışta `8'd128`,
u16 çıkışta `16'd128`; ifade (`(8'd255 + 8'd1) / 8'd2`) yazılmaz.

---

## 11. Üretilmeyecek SV Yapıları (Yasak Liste)

```
✗ always            → always_ff veya always_comb
✗ reg               → logic
✗ wire (reg için)   → logic
✗ initial           → hiç kullanılmaz
✗ #delay            → hiç kullanılmaz
✗ pozisyonel bağlama → isimli bağlama
✗ örtük genişlik    → her zaman açık
✗ x veya z değeri   → hiç üretilmez (İSTİSNA: çift yönlü port tamponu
                       `assign p = en ? v : 'z`, yalnız derleyici
                       kalıbı — §17, ADR-0051; x hâlâ üretilmez)
✗ casex / casez     → case ile açık karşılaştırma
```

---

## 12. Dosya Başlığı

Her üretilen SV dosyası şu başlıkla başlar:

```systemverilog
// Bu dosya Volt tarafından otomatik üretilmiştir.
// Kaynak: counter.volt
// Volt sürümü: 0.1.0
// Üretim tarihi: (deterministik build'de üretilmez)
//
// DÜZENLEMEYİN — değişiklikler kaynak dosyada yapılmalıdır.

`default_nettype none
```

**Not:** `--release` modunda tarih yazılmaz (determinizm için).
`` `default_nettype none `` örtük wire bildirimini engeller.

---

## 13. Doğrulama

Üretilen her SV dosyası şu kontrollerden geçmelidir:

```bash
verilator --lint-only -Wall design.sv
# Sıfır uyarı bekleniyor

iverilog -t null design.sv
# Sözdizimi kontrolü

yosys -p "read_verilog -sv design.sv; hierarchy -check; check"
# Sentezlenebilirlik kontrolü
```

CI bu üç kontrolü her commit'te çalıştırır.

---

## 14. Bundle Portları (ADR-0039)

Bundle (`struct port`) DÜZLEŞİR; SV `interface`/`modport` ÜRETİLMEZ.
Her alan `<port>_<alan>` adlı bağımsız bir port olur; iç içe bundle
`<port>_<alan>_<alt_alan>`. Yön alanın bildirilen yönüdür, port `in`
ile bildirilmişse tersine çevrilir. Port sırası kaynak sırasıdır
(bundle alanları bildirildikleri yerde açılır); §1'deki in/inout/out
gruplaması düz portlara uygulanır.

### Volt

```volt
struct port AxiWriteAddr {
    out addr  : u32
    out valid : bool
    in  ready : bool
}

module Slave {
    in aw : AxiWriteAddr
    aw.ready = true
}
```

### SystemVerilog

```systemverilog
module Slave (
    input  logic [31:0] aw_addr,
    input  logic        aw_valid,
    output logic        aw_ready
);
    assign aw_ready = 1'b1;
endmodule
```

Gerekçe: SV `interface` sentez ve lint araçlarında (özellikle modport
yönleri, parametreli arayüzler ve hiyerarşi düzleştirme) tutarsız
desteklenir; düz portlar her araçta çalışır ve üretilen RTL'nin
Volt kaynağıyla bire bir izlenebilirliğini korur. Test bloklarında ve
örnekleme bağlamalarında da düz ad kullanılır (`dut.aw_addr`).

---

## 15. Ardışık Kontratlar — `prev()` (ADR-0040)

`prev(x)` bir önceki döngüdeki, `prev(x, N)` N döngü önceki değerdir;
yalnız kontratlarda geçerlidir (RTL'de E5017) ve `x`'in saat alanında
değerlendirilir (başka alanla karışım E3001).

| Volt | `--emit=sva` (Inline/Separate) | `volt verify` (Immediate, Yosys) |
|---|---|---|
| `prev(x)` | `$past(x)` | `past_x_1` yardımcı register |
| `prev(x, 3)` | `$past(x, 3)` | `past_x_1 → past_x_2 → past_x_3` zinciri |

Yosys'in Verilog ön ucu `$past`'i bilmediğinden Immediate modda her
farklı argüman için bir register zinciri üretilir; reset değeri 0'dır
(reset sonrası ilk döngüde `prev(x) == 0`). Aynı argümanın tüm
derinlikleri tek zinciri paylaşır; bileşik argüman `past_e<k>_N` adını
alır.

Yardımcı register `x`'in tipindedir (type-inference.md §3.10,
ADR-0141): işaretsiz tip `logic [W-1:0]` (1 bit `logic`), işaretli tip
(`iN`, işaretli aralık, `Trit`) `logic signed [W-1:0]`; `W` tip
denetiminin genişliğidir, esnek tipte doğal genişlik. Kaynak o
genişlikte yazılır ve karşılaştırma `prev(x)`'in genişliğindedir:

| Volt (`a`, `b` : `u8`; `sa` : `i8`) | `--emit=sva` | `volt verify` / `volt test` |
|---|---|---|
| `prev(a + b) != 300` | `$past(9'(a) + 9'(b)) != 9'd300` | `logic [8:0] past_e1_1;` `past_e1_1 <= 9'(a) + 9'(b);` `past_e1_1 != 9'd300` |
| `prev(sa) < sb` | `$past(sa) < sb` | `logic signed [7:0] past_sa_1;` `past_sa_1 < sb` |

`$past`'in argümanı öz-belirlenimlidir; bağlam yoksa `prev(x)`'in
genişliğinde yazılır.

Tip denetimi genişliği olmayan argümanı (boyutsuz literal `prev(5)`,
demet `prev((a, b))`) reddetmez (type-inference.md §3.10); kural bu
eşlemededir. `volt test` ve `volt verify`'da yardımcı register
bildirilmez ve argüman E2005 alır ("cannot determine the width of the
prev() argument"). `--emit=sva`'da `$past`'in argümanı karşılaştırmanın
genişliğini alabilir: `prev(5) == a` (`a` : `u8`) `$past(8'd5) == a`
yazılır; bağlam da yoksa (`prev(5) == 5`) literal E2005 alır. Demet
`--emit=sva`'da E0003'tür.

```systemverilog
// prev() helper registers (ADR-0040): value N cycles ago, 0 after reset
logic past_b_valid_1;
always_ff @(posedge clk) begin
    if (rst) begin
        past_b_valid_1 <= '0;
    end else begin
        past_b_valid_1 <= b_valid;
    end
end
// invariant from axi4lite_slave.volt:83
always @(posedge clk)
    if (!(rst)) assert (!(past_b_valid_1 && !past_b_ready_1) || b_valid); // volt:inv_5
```

---

## 16. Genişleme, Const Diziler, Açılan Döngüler (ADR-0041)

### 16.1 Açık genişletme — boyut dönüşümü

Volt, hedef tipi açıkça yazılmış aynı-işaret genişlemeyi kabul eder
(type-inference.md §5). SV'de bağlam-belirlenimli genişlik aynı değeri
verir ama Verilator `-Wall` WIDTHEXPAND uyarır; bu yüzden emitter
genişlemeyi boyut dönüşümüyle AÇIK basar:

```volt
let p : i32 = t * c          // t, c : i16
result = s                   // result : i32, s : i16
```
```systemverilog
wire signed [31:0] p = 32'(t) * 32'(c);
assign result = 32'(s);
```

Kural: aritmetik operandın etkin bağlamı `max(ifade genişliği, hedef)`;
bağlamdan dar ATOM operand (`x`, `arr[i]`, `inst_out`) `W'(x)` ile sarılır,
bileşik alt ifadeye bağlam içeri aktarılır. Literaller zaten bağlam
genişliğiyle boyutlanır. Boyut dönüşümü işaretli operandda işaret,
işaretsizde sıfır genişletir. Kaydırmanın sol operandına dış bağlam
itilmez; karşılaştırma operandları kendi genişliklerinde kalır.

Aynı biçim bileşik ifade cast'lerinde de kullanılır: `(a + b) as i32` →
`32'(a + b)`, `(a + b) as u8` → `8'(a + b)`. Basit sinyal cast'leri §6'daki
`{{N{x[msb]}}, x}` / `x[W-1:0]` biçimlerini korur.

### 16.2 Const diziler

```volt
const COEFFS : [i16; 8] = [1, 2, 3, 4, 4, 3, 2, 1]
let p0 : i32 = taps[0] * COEFFS[0]      // sabit indeks
let c  : i16 = COEFFS[sel]              // sinyal indeks
reg   k : [i16; 8] = COEFFS             // reg başlatıcı
```
```systemverilog
function automatic logic signed [15:0] COEFFS_at(input logic [2:0] i);
    case (i)
        0: COEFFS_at = 16'sd1;
        1: COEFFS_at = 16'sd2;
        // ...
        7: COEFFS_at = 16'sd1;
        default: COEFFS_at = 16'sd0;
    endcase
endfunction

wire signed [31:0] p0 = 32'(taps[0]) * 32'sd1;   // katlandı
wire signed [15:0] c = COEFFS_at(sel);
// reset dalında: k[0] <= 16'sd1; k[1] <= 16'sd2; ...
```

- Sabit indeks (literal, sabit ifade, açılmış döngü değişkeni) elemanı
  LİTERALE katlar; SV'de dizi adı görünmez.
- Sinyal indeks: modül gövdesinin başında bir kez tablo işlevi bildirilir
  (`function automatic logic signed [15:0] COEFFS_at(input logic [2:0] i)`
  + `case`) ve erişim `COEFFS_at(idx)` olur. Ölçüm (ADR-0041): Yosys
  `read_verilog -sv` unpacked `localparam` dizisini reddeder, tablo işlevi
  Yosys ve Verilator -Wall'da temiz; `localparam` biçimi emitter'da
  `ConstArrayStyle::LocalparamArray` ile seçilebilir yedek olarak kalır.
- Çıplak dizi referansı yalnız reg başlatıcısında; başka konumda E2005.
- Negatif sabit değerler `(-16'sd2)` olarak basılır.

### 16.3 Döngü açma, `comb`, `wire`

```volt
reg taps : [i16; 4] = [0; 4]
wire acc : i32
on clk {
    for i in 1..4 { taps[i] <= taps[i - 1] }
    taps[0] <= sample
}
comb {
    acc = 0
    for i in 0..4 { acc = acc + taps[i] * COEFFS[i] }
}
```
```systemverilog
logic signed [15:0] taps [0:3];
logic signed [31:0] acc;

always_ff @(posedge clk) begin
    if (rst) begin
        for (int volt_i = 0; volt_i < 4; volt_i = volt_i + 1) taps[volt_i] <= 16'sd0;
    end else begin
        taps[1] <= taps[0];
        taps[2] <= taps[1];
        taps[3] <= taps[2];
        taps[0] <= sample;
    end
end

always_comb begin
    acc = 32'sd0;
    acc = acc + 32'(taps[0]) * 32'sd1;
    acc = acc + 32'(taps[1]) * 32'sd2;
    acc = acc + 32'(taps[2]) * 32'sd3;
    acc = acc + 32'(taps[3]) * 32'sd4;
end
```

- `for` sınırları derleme zamanı sabiti olmalı (const-eval.md §8); değilse
  E2021 (ADR-0072). Gövde her iterasyon için açılır, döngü değişkeni literale ikame
  edilir. Modül seviyesi `for` gövdesindeki `=` atamaları `assign`
  satırlarına açılır. `on`/`comb` içindeki `for`'un gövdesini tip
  denetimi her iterasyonun değeriyle denetler (ADR-0172, const-eval.md
  §8): `taps[i - 1]` `i = 0`'da E2006 alır, döngü 1'den başlar. Sınırlar
  negatif olabilir. İç içe döngü kümesinin bileşim sayısı en çok
  65 535'tir; aşan küme E2027 alır ve açılmaz (ADR-0174, const-eval.md
  §8).
- `wire x : T` → `logic ... x;` bildirimi; sürücüsü `comb` ya da `assign`.
- `comb { }` → `always_comb begin ... end`; aynı blok içinde art arda
  tam atama tek sürücü sayılır (type-inference.md §11.2).

---

## 17. Çift Yönlü Portlar — `inout` / `opendrain` (ADR-0051)

### Volt
```volt
module Pad {
    in  clk : clock
    in  en  : bool
    opendrain sda : bool          // yalnız bool; pull-up harici, kablolu-VE
    inout     dq  : bits<8>       // bool / uN / iN / bits<N>
    out level : bool

    invariant: !en -> sda.released      // sürücü niyeti: !sda_drive_low

    wire sda_s : bool
    sda_s = sync(sda.read(), clk)       // dış aygıt: önce senkronize (W3007)

    on clk {
        if en { sda.drive_low() } else { sda.release() }
        if en { dq.drive(0 as bits<8>) } else { dq.release() }
    }
    level = sda_s
}
```

### SystemVerilog
```systemverilog
module Pad (
    input  logic       clk,
    input  logic       rst,
    input  logic       en,
    inout  wire        sda,
    inout  wire [7:0]  dq,
    output logic       level
);
    logic sda_drive_low;          // parser'ın sentezlediği sürücü register'ları
    logic dq_oe;
    logic [7:0] dq_out;
    ...                           // always_ff: reset'te serbest (1'b0), sonra <=

    // opendrain pad (ADR-0051): driven only while sda_drive_low is high
    assign sda = sda_drive_low ? 1'b0 : 1'bz;
    // inout pad (ADR-0051): driven only while dq_oe is high
    assign dq = dq_oe ? dq_out : {8{1'bz}};
endmodule
```

**Kurallar:**
- Sürücü durumu register'dır: `p.drive(v)` → `p_oe <= 1; p_out <= v`,
  `p.drive_low()` → `p_drive_low <= 1`, `p.release()` → enable `<= 0`;
  yalnız `on` bloğunda. Doğrudan atama (`p = e`, `p <= e`) E4008.
- Okuma `p.read()` net'in kendisidir (`sda`); ayrı `sda_in` teli yok.
- `p.released` = `!<enable>`, `p.driving` = `<enable>` — kontratlar
  sürücü NİYETİNİ kanıtlar, `z` değerini değil.
- Yalnız sürülen (ya da `released`/`driving` ile gözlenen) port tampon
  alır; yalnız okunan pad için `assign` üretilmez.
- Örnekleme: çift yönlü port üst modülün `wire`ına ya da kendi çift
  yönlü portuna ADIYLA bağlanır (`.sda(sda_bus)`); bağlanan tel net
  olur — `inout` için `wire`, `opendrain` için `tri1` (pull-up +
  kablolu-VE; birden çok pad aynı tele bağlanabilir). `<örnek>_<port>`
  çıkış teli üretilmez; ifade bağlamak / bağlamamak E4011 (ADR-0072).
- Formal (`volt verify`, Immediate) çıktısı: Yosys serbest `'z` netini
  sabit 0 okur; bu modda dış aygıt `(* anyseq *) logic p_ext;` +
  `assign p = enable ? value : p_ext;` ile modellenir (serbestken
  serbest değer), `tri1` yerine düz `wire` yazılır.
- Verilator: `-Wall` lint temiz; `--cc` iç tri-state netlerini çözer,
  üst seviye `inout` için `--pins-inout-enables` gerekir.

## 18. Fonksiyonlar — Çağrı Yerinde Açılım (ADR-0081)

fn SV'de görünmez (`function` üretilmez): her çağrı, çağıran modülde
kendi kombinasyonel devresine açılır. İndirgeme emit'ten ve struct
indirgemesinden (§14, ADR-0077) ÖNCE, AST kopyası üzerinde koşar; fn
çağrılmayan birimde yapılmaz (çıktı byte-aynı).

**Tel kipi** — modül `let`'i, atama, örnek bağlantısı ve argümanları modül
düzeyi adlar olan `on` bloğu çağrısı:

| Üretilen tel | Ad |
|---|---|
| çağrı örneği (fn başına 0'dan, kaynak sırası; önce dış çağrı) | `<fn>_<k>` |
| fn'in canlı her `let`'i | `<fn>_<k>_<let>` |
| yerine doğrudan yazılamayan argüman | `<fn>_<k>_<param>` |

- Sonuç teli `<fn>_<k>`; çağrı bir modül `let`inin ya da atamasının tüm
  sağ tarafıysa ve hedefin tipi dönüş tipiyse yazılmaz (`k` yine ayrılır).
- Argüman parametrenin tipinde yol/alan/dizi elemanıysa doğrudan yazılır;
  literal parametre tipinde boyutlandırılır; diğerleri tel alır (örtük
  genişleme telin tipinde korunur). Struct literal argümanı alan başına
  telledir (`br_taken_0_o_a`, `br_taken_0_o_b`).
- Teller çağrıyı içeren deyimden (ya da `always_ff`'ten) hemen önce,
  bağımlılık sırasıyla, başlık yorumuyla:

```systemverilog
    // imm_b(instr0) — dec.volt:35
    wire [31:0] imm_b_0_sign = $unsigned(($signed(instr0) >>> 31 << 12));
    wire [31:0] imm_b_0_mid = (instr0 >> 7 & 32'd1) << 11 | (instr0 >> 25 & 32'h3F) << 5;
    wire [31:0] imm_b_0 = imm_b_0_sign | imm_b_0_mid | (instr0 >> 8 & 32'hF) << 1;
```

- Üretilen adlar kendi aralarında çakışırsa (`let` parametreyi gölgeler,
  struct tipli telin yaprağı bir `let` teliyle aynı ad olur) sonraki ad
  `_2`, `_3`, … soneki alır (`sh_0_a_2`, `mk_0_2_a`). Kullanıcının
  bildirdiği bir adla çakışma **E1003** çağrı yerinde.

**İkame kipi** — `comb` bloğu, blok içi `for`, blok yereline başvuran
argümanlı `on` çağrısı, kontrat (her SVA kipi), `reg` başlangıcı: tel
yok; parametreler argümanla, `let`'ler değerleriyle yer değiştirir.
Parametre tipinde olmayan argüman, her `let` değeri (tel kipindeki
telinin genişliğinde: tipliyse tipi, tipsizse telin çıkarılan genişliği)
ve bağlama duyarlı sonuç SV boyut dönüşümüyle (`W'(e)`) sarılır — Volt'ta
argüman parametre tipine check edilir (ADR-0041), SV'de genişlik
çevreden gelirdi; iki kip aynı değeri üretir:

```systemverilog
    always_comb begin
        m = 8'(8'(8'(xs[0 +: 8] + 8'd1) ^ k) + (8'(8'(xs[0 +: 8] + 8'd1) ^ k) >> 1));
    end
```

Bu kipte struct parametreye ad olmayan argüman, gövdenin bitlerini
seçtiği parametreye parametre tipinde ad olmayan argüman ya da bitleri
seçilen bir `let` **E0003** (tel kurulamaz); açılmış yükseklik 256'yı aşarsa **E0018** çağrı yerinde.

**Hijyen:** gövdedeki adlar fn kapsamında çözülür (parametre, önceki
`let`, kök öğe); gövdedeki const çağıranın aynı adlı sinyaline değil
const'un değerine iner.

**Doğrulama:** her fn gövdesi, çağrılmasa da, bir kez emit edilip atılır
(iç çağrılar çağrılanın dönüş tipinde port); SV'ye inemeyen yapı (örn.
`match` ifadesi) fn tanımında, çağrı sayısından bağımsız bir kez E0003.

**Bütçe:** açılım volt-hir'de önceden hesaplanır (ADR-0068 bütçesi,
E2027 çağrı yerinde); emitter savunma olarak aynı sınırı uygular ve aşan
çağrıyı açmaz.

## 19. Match İfadesi ve Blok `let`'i (ADR-0083)

### 19.1 Match ifadesi — yere göre biçim

Match ifadesi bir atamanın ya da `let`'in **tüm** sağ tarafıysa (kök
konum) deyim biçimine (§4, ADR-0032) iner; hedef her kolda tekrarlanır:

```volt
let r = match op { 0 => a, 1 | 2 => b, _ => a ^ b }
q <= match mode { Mode::Idle => q, Mode::Load => d, Mode::Shift => q << 1 }
```
```systemverilog
logic [7:0] r;
always_comb begin
    case (op)
        2'd0: r = a;
        2'd1, 2'd2: r = b;
        default: r = a ^ b;
    endcase
end
// on bloğunda:
case (mode)
    Mode_Idle: q <= q;
    Mode_Load: q <= d;
    default: q <= q << 1; // Mode_Shift (and invalid codes)
endcase
```

Kök konumlar: modül `let`'i ve bütün sinyale modül ataması (`always_comb`
süreci), `on`/`comb` içindeki atama (`<=`/`=`), blok `let`'i, fn'in tel
kipindeki sonuç/`let` teli. Kısmi hedefli modül ataması (`y[3:0] = …`)
iç biçimde kalır (aynı sinyalin `assign`'lı öteki parçalarıyla süreç
karışmaz).

Başka her konumda (operand, koşul, indeks, port bağlaması, kontrat, fn
ikame kipi) `if` ifadesinin genellemesi olan üçlü zincirdir:

```systemverilog
assign r3 = ((op == 2'd0) ? ((eop == AluOp_Add) ? a : b) : 8'd20) + 8'd1;
```

- Alternatif `(s == k1 || s == k2)`; enum etiketi `localparam`'dır.
- Kapsayıcı `_`'sız enum match'inde son adlı kol `default`'tur (case) ya
  da zincirin son `else`'idir (üçlü) — geçersiz kodlar ikisinde de son
  kolu alır (ADR-0074 Karar 4). İlk joker koldan sonraki kollar ve
  önceki kolların kapsadığı kol yazılmaz (W2014).
- İç konumdaki zincirin yüksekliği yazılan kol sayısıdır; yaprak kol
  gövdesi (ad, literal) kat eklemez, gövdedeki işleçler zincirin
  yüksekliğine eklenir. İç içe match'te (kol gövdesinde, muhafızda ya da
  sınananda) yükseklik, en dıştaki iç match'ten başlayan yol üzerindeki
  kol sayıları ile işleç katlarının toplamıdır: yaprak gövdeli 256 kollu
  match 256'dır, gövdesi `a ^ k` olan 256 kollu match 257, 128 kollu bir
  match'in kolundaki 128 kollu match 256. Yükseklik 256'yı aşarsa
  **E0018** ("match'i bir `let`'e verin" — kök konum her boyutta
  `case`'tir). Sınır, ADR-0080'deki derinlik korumasıdır: üretilen ifade
  derleyiciyi ve SV araçlarını bilinen yığın derinliğinde tutar.
  Sınanan her desen literali için bir kez yazılır; toplam kopya
  `MAX_EXPANSION_NODES`'u aşarsa **E2027**. İki sınır `check`, `build` ve
  LSP'de aynı emit'ten gelir (ADR-0070).

### 19.2 Blok `let`'i — süreç yereli

```volt
on clk {
    let s = a + b
    if en { let t = s ^ a; r <= t }
}
comb { y = 0; let t = y; if c { y = a }; z = t }
```
```systemverilog
always_ff @(posedge clk) begin : on_0
    logic [7:0] s;
    logic [7:0] t;
    if (rst) begin
        r <= 8'd0;
    end else begin
        s = a + b;
        if (en) begin
            t = s ^ a;
            r <= t;
        end
    end
end
always_comb begin : comb_0
    logic [7:0] t;
    t = 8'd0;
    y = 8'd0;
    t = y;
    if (c) begin
        y = a;
    end
    z = t;
end
```

- Yerel içeren süreç adlı bloktur: `on_<k>` / `comb_<k>` (`k`, modüldeki
  `on` ya da `comb` bloklarının kaynak sırası; modül adıyla çakışırsa
  `_2`). Yerel içermeyen sürecin çıktısı değişmez.
- Bildirim süreç başında, **ilk değersiz** (bildirimde ilk değer Yosys'te
  hata, Verilator'da IMPLICITSTATIC); değer bildirim noktasında blocking
  atamadır. `on` bloğunda gövde sıfırlama dalının dışında (`else`) kalır;
  bir register'ı okuyan `let` güncellenmeden önceki değeri görür.
- `always_comb`'da her yerel süreç başında sıfırlanır: dal içindeki
  yerel her yolda atanmazsa Yosys mandal hatası verir. Değer hiç okunmaz
  (`let` bildiriminden önce görünmez).
- Modül düzeyi bir SV adıyla (port, reg, tel, modül `let`'i, fn açılım
  teli, örnek çıkışı, enum `localparam`'ı) ya da süreçteki başka bir
  yerelle çakışan ad `<ad>_2`, `<ad>_3`… olur — gölgeleme SV'de ad
  yakalamasına yol açmaz. `for` içindeki `let` her iterasyonda aynı yereli
  yeniden atar. Blok `let` adı SV anahtar sözcüğüyse **E1013**.
- Modül teline taşıma kullanılmaz: `comb` bloğunda `let`'i bloğun son
  değerine bağlar ya da döngü kurar (ADR-0083 §5.5).

