# Volt Stdlib — Yerleşik Primitifler

Volt stdlib'i derleyicide yerleşiktir (ADR-0027 Seçenek B, ADR-0029):
primitifler isim çözümlemede tanınır, SV gövdeleri volt-sv-emit'te
şablon olarak üretilir ve `volt verify` akışında her primitif kendi
formal kontratlarını getirir. Tek saatli primitiflerin (`SyncFifo`,
`Ram`, `DualPortRam`, `Counter`, `ShiftRegister`, `RoundRobinArbiter`,
`PriorityArbiter`, `EdgeDetect`) ve `AsyncDualPortRam`'in kontratları
`--mode prove` ile kanıtlanır;
`AsyncFifo`, `HandshakeSync` ve `PulseSync`'in kontratları ise, iki
saat portu ayrı saatlere bağlıyken, yalnız sınırlı derinlikte (`bmc`,
varsayılan kip) denetlenir: `--mode prove` onlar için `E5002`
(tümevarım adımı kapanmadı, çıkış kodu 7) verir, bu yüzden bu üçünden
birini iki saatle kullanan bir tasarımın `--mode prove`'dan 0 koduyla
çıkmasını beklemeyin (ayrıntı ve iki portun aynı saate bağlı olduğu
durum [aşağıda](#cdc-primitifleri-adr-0027)). Primitif
kontratları primitifin kendi iç tutarlılığını denetler, yanlış
kullanımını DENETLEMEZ: doluya yazma, boştan okuma, meşgulken `send` ya
da aynı adrese iki yazma hiçbir primitif kontratını düşürmez. Bunları
yasaklamak için kendi modülünüzde bir kontrat yazın (her primitifin
"Ne denetler" satırı). Kullanım yüzeyi her yerde aynıdır:

```volt
let ornek = PrimitifAdi<T, BOYUT> {
    port: sinyal,
    ...
}
cikis = ornek.cikis_portu
```

- Girişler örnekleme bloğunda bağlanır; çıkışlar alan erişimiyle okunur.
- Saat portları modülün basit bir saat portuna bağlanmalıdır.
- Kullanıcı aynı adla modül tanımlarsa kullanıcı modülü kazanır.

| Primitif | Saat | Generic | Tanı |
|---|---|---|---|
| [SyncFifo](#syncfifo) | tek | `<T, DEPTH>` | E2025 |
| [Ram](#ram) | tek | `<T, DEPTH>` | E2025 |
| [DualPortRam](#dualportram) | tek | `<T, DEPTH>` | E2025, W3006 |
| [Counter](#counter) | tek | `<WIDTH>` | E2025 |
| [ShiftRegister](#shiftregister) | tek | `<T, LEN>` | E2025 |
| [RoundRobinArbiter](#roundrobinarbiter) | tek | `<N>` | E2025 |
| [PriorityArbiter](#priorityarbiter) | tek | `<N>` | E2025 |
| [EdgeDetect](#edgedetect) | tek | — | — |
| [Handshake](#handshake-tek-saat-bundle) | tek (bundle) | `<T>` | E4007 |
| [AsyncFifo](#asyncfifo-cdc) | çift (CDC) | `<T, DEPTH>` | E2025 |
| [HandshakeSync](#handshakesync-cdc) | çift (CDC) | `<T>` | — |
| [PulseSync](#pulsesync-cdc) | çift (CDC) | — | W3005 |
| [AsyncDualPortRam](#asyncdualportram-cdc) | çift (CDC) | `<T, DEPTH>` | E2025, W3006 |
| [Reset senkronizörü](#reset-senkronizörü-ham-reset-portu-adr-0065) | saat başına | — | E3003, E3010, W3009, W3010 |

Sabit generic kuralları: `DEPTH` 2..=65536 arası bir iki kuvveti
(E2025); `WIDTH` 1..=64; `LEN` ve `N` 2..=64. Sabit argüman derleme
zamanı tam sayı literali olmalıdır (E2008).

---

## SyncFifo

```volt
SyncFifo<T, DEPTH>   // DEPTH: iki kuvveti, 2..=65536
```

Tek saat alanında, doluluk sayaçlı FIFO.

| Port | Yön | Tip | Açıklama |
|---|---|---|---|
| `clk` | in | clock | Tek saat |
| `wr_data` | in | `T` | Yazılacak veri |
| `wr_en` | in | bool | Yazma isteği (doluysa yok sayılır) |
| `full` | out | bool | `count == DEPTH` |
| `rd_data` | out | `T` | Senkron okuma (bir çevrim gecikmeli) |
| `rd_en` | in | bool | Okuma isteği (boşsa yok sayılır) |
| `empty` | out | bool | `count == 0` |

**Kontratlar** (`volt verify`):

- `invariant: count <= DEPTH` — doluluk sınırı.
- `invariant: !(full && empty)` — tek saatte İKİ bayrak birlikte doğru
  olamaz. AsyncFifo'da bu kontrat iki-flop senkronizasyon gecikmesi
  yüzünden zayıflatılmıştır; SyncFifo'da tam haliyle KANITLANIR.
- `cover: full`, `cover: empty`.

**Ne denetler:** doluluk sayacının sınırını ve iki bayrağın tutarlılığını.
Doluya yazma ve boştan okuma bir kontrat ihlali değildir (istek yok
sayılır); bunu yasaklayan bir kullanıcı kontratı, örneğin
`!(pop && empty)`, serbest girişlerle 2. çevrimde düşer.

**Ne zaman kullanılmalı:** aynı saat alanında üretici/tüketici
ayrıştırması, ani yük (burst) yumuşatma, boru hattı geri basıncı.

**Ne zaman kullanılmamalı:** yazma ve okuma FARKLI saat alanlarındaysa
`AsyncFifo` kullanın. Tersine, tek saat alanındaysanız AsyncFifo yerine
SyncFifo kullanın — gray kod pointer ve senkronizatör maliyeti
gereksizdir ve `!(full && empty)` garantisini kaybedersiniz.

```volt
let fifo = SyncFifo<u8, 16> { clk: clk, wr_data: din, wr_en: push, rd_en: pop }
dout  = fifo.rd_data
full  = fifo.full
empty = fifo.empty
```

## Ram

```volt
Ram<T, DEPTH>   // DEPTH: iki kuvveti, 2..=65536
```

Tek portlu senkron RAM, okuma-önce (read-first): aynı çevrimde yazılan
adres okunursa ESKİ değer döner. Bellek içeriği resetlenmez. Reset
etkinken yazma YAPILMAZ: `wr_en` reset boyunca 1 olsa da bellek
değişmez (`AsyncDualPortRam`'in yazma portu ise reset sırasında da
yazar).

| Port | Yön | Tip | Açıklama |
|---|---|---|---|
| `clk` | in | clock | Tek saat |
| `addr` | in | `bits<clog2(DEPTH)>` | Okuma/yazma adresi |
| `wr_data` | in | `T` | Yazılacak veri |
| `wr_en` | in | bool | Yazma etkin |
| `rd_data` | out | `T` | Senkron okuma (bir çevrim gecikmeli) |

**Kontratlar:** `invariant: addr < DEPTH` — DEPTH iki kuvveti
olduğundan clog2(DEPTH) bitlik adres yapısal olarak aralıktadır;
kontrat bu garantiyi kanıt olarak belgeler.

**Ne denetler:** hiçbir şeyi; kontrat adresin genişliğinden ötürü her
zaman doğrudur.

**Ne zaman kullanılmalı:** tablo/tampon depolama, tek erişimcili
scratchpad. FPGA sentezinde block RAM'e eşlenir.

**Ne zaman kullanılmamalı:** aynı çevrimde iki bağımsız erişim
gerekiyorsa `DualPortRam`; birkaç kelimelik durum için `reg` yeterlidir.

```volt
let spad = Ram<u16, 256> { clk: clk, addr: addr, wr_data: wdata, wr_en: we }
rdata = spad.rd_data
```

## DualPortRam

```volt
DualPortRam<T, DEPTH>   // DEPTH: iki kuvveti, 2..=65536
```

Aynı saatte iki bağımsız okuma/yazma portu. Her iki port da
okuma-önce davranır. **W3006:** iki port aynı çevrimde AYNI adrese
yazarsa B portu sessizce kazanır; derleyici adres çakışmasını statik
dışlayamadığından her örneklemede uyarır. Portların ayrık adres
bölgelerine yazdığını yapısal olarak garanti edin ya da yazıcıları
tek portlu `Ram` önünde arbitre edin. `Ram` gibi, reset etkinken iki
portun yazması da YAPILMAZ.

| Port | Yön | Tip |
|---|---|---|
| `clk` | in | clock |
| `a_addr`, `b_addr` | in | `bits<clog2(DEPTH)>` |
| `a_wr_data`, `b_wr_data` | in | `T` |
| `a_wr_en`, `b_wr_en` | in | bool |
| `a_rd_data`, `b_rd_data` | out | `T` |

**Kontratlar:** `invariant: a_addr < DEPTH`, `invariant: b_addr < DEPTH`.

**Ne denetler:** hiçbir şeyi; iki kontrat da adresin genişliğinden ötürü
her zaman doğrudur. Aynı çevrimde aynı adrese iki yazma (W3006) bir
kontrat ihlali değildir; bunu yasaklayan bir kullanıcı kontratı, örneğin
`!(a_we && b_we && a_addr == b_addr)`, serbest girişlerle 2. çevrimde
düşer.

**Sentez:** blok RAM'inde iki yazma portu olmayan ailelerde DualPortRam
blok RAM'e EŞLENMEZ, flip-flop ve LUT'a açılır. Ölçülen
(`DualPortRam<u16, 1024>`, Yosys): `synth_xilinx` tek RAMB18E1 (iki
port); `synth_ice40` 16.384 flip-flop ve 46.514 LUT4, çünkü iCE40'ın
blok RAM'i (SB_RAM40_4K) tek yazma portludur. Böyle bir ailede iki
yazıcıyı tek portlu `Ram` önünde arbitre edin.

**Ne zaman kullanılmalı:** aynı çevrimde iki erişimci (ör. CPU + DMA
okuması, ping-pong tamponu).

**Ne zaman kullanılmamalı:** tek erişimci varsa `Ram`; yazıcılar aynı
bölgeyi paylaşıyorsa önce arbitrasyon. İki port FARKLI saat
alanlarındaysa DualPortRam kullanılamaz (tek `clk` portu; öteki alandan
bağlanan her port E3001) — `AsyncDualPortRam` kullanın, karşılaştırma
[aşağıda](#dualportram-mı-asyncdualportram-mı).

## Counter

```volt
Counter<WIDTH>   // WIDTH: 1..=64
```

Enable/clear'lı sarmalı (wrap-around) sayaç; `clear` `enable`'dan
önceliklidir. `overflow`, sayaç tüm birlerden sıfıra sardığı çevrimde
BİR çevrim yüksek kalan darbedir. `clear` hiçbir zaman `overflow`
üretmez: sayaç tüm birlerdeyken `clear` ve `enable` aynı çevrimde
gelirse `count` 0 olur ve `overflow` 0 kalır.

| Port | Yön | Tip |
|---|---|---|
| `clk` | in | clock |
| `enable` | in | bool |
| `clear` | in | bool |
| `count` | out | `bits<WIDTH>` |
| `overflow` | out | bool |

**Kontratlar:** `invariant: count < (1 << WIDTH)`; `cover: overflow`.

**Ne denetler:** sayacın davranışını denetlemez: invariant WIDTH bitlik
`count`'un genişliğinden ötürü her zaman doğrudur. Cover, `overflow`'a
ulaşılabildiğini gösterir.

**Ne zaman kullanılmalı:** olay sayma, zaman bölme, adres üretme.

**Ne zaman kullanılmamalı:** keyfî bir üst sınırda sarmak (örneğin
mod-10) gerekiyorsa sayaç deseni elle yazılır (bkz.
`tests/ui/pass/23_provable_invariant.volt`).

```volt
let cnt = Counter<8> { clk: clk, enable: en, clear: clr }
ticks = cnt.count
wrap  = cnt.overflow
```

## ShiftRegister

```volt
ShiftRegister<T, LEN>   // LEN: 2..=64
```

Seri-paralel dönüşüm: her `shift_en` çevriminde `data_in` en genç
aşamaya girer, `data_out` en eski aşamayı verir, `taps` tüm LEN
aşamayı düzleştirilmiş `bits<LEN * width(T)>` olarak sunar
(en eski aşama en üst dilimde).

| Port | Yön | Tip |
|---|---|---|
| `clk` | in | clock |
| `data_in` | in | `T` |
| `shift_en` | in | bool |
| `data_out` | out | `T` |
| `taps` | out | `bits<LEN * width(T)>` |

**Kontratlar:** `cover: shift_en` (kaydırma erişilebilir).

**Ne denetler:** invariant'ı yoktur; cover yalnız kaydırmaya
ulaşılabildiğini gösterir.

**Ne zaman kullanılmalı:** seri hat alıcıları (UART/SPI benzeri),
sabit gecikme hatları, örüntü sezimi için pencere.

**Ne zaman kullanılmamalı:** rastgele erişimli tampon gerekiyorsa
`Ram`; tek çevrimlik gecikme için tek `reg` yeterlidir.

```volt
let sr = ShiftRegister<bool, 8> { clk: clk, data_in: bit_in, shift_en: strobe }
oldest = sr.data_out
window = sr.taps
```

## RoundRobinArbiter

```volt
RoundRobinArbiter<N>   // N: 2..=64
```

Dönen öncelikli arbiter. Grant aynı çevrimde (kombinasyonel) üretilir;
kayıtlı maske son grant edilen bitin ÜSTÜNÜ öncelikli tutar, en üst
bit grant edilince sarar. Düşük indeks önce gelir.

| Port | Yön | Tip |
|---|---|---|
| `clk` | in | clock |
| `req` | in | `bits<N>` |
| `grant` | out | `bits<N>` |

**Kontratlar:**

- `invariant: popcount(grant) <= 1` — `(grant & (grant-1)) == 0`
  biçiminde kanıtlanır (bir-sıcak ya da sıfır).
- `invariant: grant & req == grant` — grant yalnız isteyene verilir.
- `cover: grant[k]` her k için — her istekçi grant alabilir (sınırlı
  erişilebilirlik).

**Ne denetler:** arbiter'ın kendi çıkışını: en çok bir grant ve yalnız
isteyene grant. İsteklerin biçimi (ör. bir istekçinin isteğini bırakıp
bırakmadığı) denetlenmez.

**Ne zaman kullanılmalı:** eşit öncelikli çok istekçili paylaşım
(bellek portu, veri yolu) — açlık (starvation) istenmediğinde.

**Ne zaman kullanılmamalı:** istekçiler doğal öncelik taşıyorsa
`PriorityArbiter`.

```volt
let rr = RoundRobinArbiter<4> { clk: clk, req: req }
grant_rr = rr.grant
```

## PriorityArbiter

```volt
PriorityArbiter<N>   // N: 2..=64
```

Sabit öncelikli, tamamen kombinasyonel arbiter: `req[0]` en yüksek
öncelik. Durum tutmaz; `clk` yalnız kontrat örneklemesi içindir.
Kontratlar ve denetledikleri RoundRobinArbiter ile aynıdır.

**Ne zaman kullanılmalı:** doğal öncelik sırası olan istekler
(ör. hata işleyici > normal trafik).

**Ne zaman kullanılmamalı:** düşük öncelikli istekçinin açlığı kabul
edilemezse `RoundRobinArbiter`.

## EdgeDetect

```volt
EdgeDetect   // generic argüman yok
```

Tek saat alanında kenar algılama: bir çevrimlik geçmiş register'ından
`rising`/`falling`/`both` türetilir. Çıkışlar kombinasyoneldir:
`rising = signal && !önceki`, `falling = !signal && önceki`.

**Reset:** geçmiş register'ı reset'te 0'a döner. `signal` reset boyunca
1 ise `rising` reset sürerken ve reset bırakıldıktan sonraki ilk
çevrimde 1'dir; reset'ten çıkan mantık bu yüzden, sinyal hiç yükselmediği
halde, BİR `rising` darbesi görür. Bu darbeyi istemiyorsanız reset'ten
sonraki ilk çevrimin `rising`'ini kendi mantığınızda yok sayın.

| Port | Yön | Tip |
|---|---|---|
| `clk` | in | clock |
| `signal` | in | bool |
| `rising` | out | bool |
| `falling` | out | bool |
| `both` | out | bool |

**Kontratlar:** `invariant: both == (rising | falling)`;
`cover: rising`, `cover: falling`.

**Ne denetler:** çıkışların kendi arasındaki tutarlılığı; `both` devrede
`signal ^ önceki` olarak üretildiğinden invariant her zaman doğrudur.

**Ne zaman kullanılmalı:** aynı saat alanındaki bir seviyeden darbe
türetme (buton, durum değişimi).

**Ne zaman kullanılmamalı:** `signal` BAŞKA bir saat alanından
geliyorsa EdgeDetect senkronizasyon İÇERMEZ — darbeyi alanlar arası
taşımak için `PulseSync` kullanın; çok bitli veri için
`AsyncFifo`/`HandshakeSync`.

```volt
let ed = EdgeDetect { clk: clk, signal: btn }
pressed = ed.rising
```

---

## Handshake (tek saat, bundle)

```volt
in  rx : Handshake<T>     // tüketici: data/valid giriş, ready çıkış
out tx : Handshake<T>     // üretici:  data/valid çıkış, ready giriş
```

Tek saat alanında valid/ready el sıkışması (ADR-0050). Diğer
primitiflerden farklı olarak örneklenen bir modül DEĞİL, yerleşik bir
`struct port` bundle'ıdır (ADR-0039): port tipi olarak yazılır, parser
düz portlara açar.

| Alan | Yön (`out tx`) | Tip | Açıklama |
|---|---|---|---|
| `data` | out | `T` | Taşınan veri; `T` sade bir `struct` ise alanları `tx_data_<alan>` düz portlarına açılır (`tx.data.addr`) |
| `valid` | out | bool | Üretici verisi hazır; `ready` gelene dek yüksek kalır |
| `ready` | in | bool | Tüketici bu çevrimde alabilir |
| `fired` | (sanal) | bool | `valid && ready` — transfer bu çevrimde gerçekleşti |
| `stalled` | (sanal) | bool | `valid && !ready` — üretici bekliyor |

`in rx : Handshake<T>` her alanın yönünü tersler. Üretilen SV düzdür:
`tx_data`, `tx_valid`, `tx_ready` (struct payload: `tx_data_addr`, ...).
Kullanıcı aynı adla `struct port Handshake` tanımlarsa kullanıcı tanımı
kazanır.

**Kontratlar** (`volt verify`, OTOMATİK — her Handshake portu için):

| Kural | `out` (üretici) | `in` (tüketici) |
|---|---|---|
| `prev(valid) && !prev(ready) -> valid` | invariant | assume |
| `prev(valid) && !prev(ready) -> data == prev(data)` (düz veri alanı başına) | invariant | assume |

Tüketici tarafta `assume`: modül kendi girişini kanıtlayamaz, ortamdan
bekler (ADR-0040 ile aynı gerekçe). Dizi/tuple payload için veri kuralı
üretilmez. Kapatmak için `@no_protocol_check` (port ya da modül
düzeyi) — protokolü bilerek konuşmayan bir izleme çıkışı gibi.

**E4007:** üretici tarafta `valid`, `ready`'ye kombinasyonel bağımlı
olamaz (sürekli atama, `let`, `comb` bloğu üzerinden izlenir; `on`
bloğu yolu keser). Tüketici `ready`yi `valid`den türetebilir.

```volt
module Producer {
    in  clk : clock
    out tx  : Handshake<u8>
    reg valid_r : bool = false
    on clk {
        if tx.fired { valid_r <= false } else { valid_r <= true }
    }
    tx.data  = 42
    tx.valid = valid_r
}
module Consumer {
    in  clk : clock
    in  rx  : Handshake<u8>
    reg acc : u8 = 0
    on clk { if rx.fired { acc <= acc + rx.data } }
    rx.ready = true
}
```

**Ne zaman kullanılmalı:** aynı saat alanında iki modül arasında geri
basınçlı veri aktarımı; AXI4-Lite/AXI-Stream benzeri kanallar
(`examples/axi4lite_slave.volt`: beş kanal = beş `Handshake<Payload>`).

**Ne zaman kullanılmamalı:** iki taraf FARKLI saatteyse — `Handshake<T>`
senkronizasyon içermez, alan denetimi bağlamayı E3001 ile reddeder.
Alanlar arası tek transfer için `HandshakeSync<T>`, akış için
`AsyncFifo`.

## Handshake mı, HandshakeSync mı?

| | `Handshake<T>` | `HandshakeSync<T>` |
|---|---|---|
| Ne | Port tipi (bundle) | Örneklenen modül |
| Saat | tek alan | iki alan (`src_clk` → `dst_clk`) |
| Protokol | valid/ready, her çevrim transfer olabilir | 4 fazlı req/ack, transfer başına birkaç çevrim (iki yönde 2-flop) |
| Geri basınç | `ready` | `busy` |
| Kontrat | otomatik tutma + veri kararlılığı (invariant/assume) | req yüksekken veri kararlılığı, transfer cover'ı |
| Kullan | modüller arası kanal, bus arayüzü | seyrek, tek seferlik CDC transferi |

Karar kuralı: **aynı saatteyse `Handshake<T>`, değilse
`HandshakeSync<T>`** (akış için `AsyncFifo`). Farklı saatte `Handshake`
kullanmak mümkün değildir: derleyici karşı alandan bağlanan her alanı
reddeder (E3001/E3013).

---

## CDC primitifleri (ADR-0027)

**Kontratlar ve `--mode prove`:** iki saat portu ayrı saatlere
bağlıyken `AsyncFifo`, `HandshakeSync` ve `PulseSync`'in invariant'ları
`bmc` ile geçer, ama `volt verify --mode prove` her biri için `E5002`
(tümevarım adımı kapanmadı) verir ve çıkış kodu 7 olur. Bu, primitiften
başka bir şey içermeyen, iki saatli bir tasarımda varsayılan derinlikte
(20) ölçüldü; primitifin kontratı her iki saatli tasarımda aynı
üretildiğinden, bu üçünden birini iki saatle kullanan bir tasarımın
`--mode prove`'dan 0 koduyla çıkmasını beklemeyin. Bu üç primitifin
kontratları orada sınırlı derinlikte (`bmc`, `--depth`) denetlenmiş
sayılmalıdır. İki saat portu aynı saate bağlıyken (ADR-0169'un
ölçümü) `HandshakeSync` ve `PulseSync`'in kontratları `--mode prove`
ile kanıtlanır, `AsyncFifo`'nunki yine `E5002` verir.
`AsyncDualPortRam`'in kontratları `--mode prove` ile kanıtlanır.

### AsyncFifo (CDC)

```volt
AsyncFifo<T, DEPTH>   // DEPTH: iki kuvveti, 2..=65536
```

Gray kod pointer'lı çift saatli FIFO. Portlar: `wr_clk`, `wr_data`,
`wr_en`, `wr_full` (yazma/kaynak alanı); `rd_clk`, `rd_data`, `rd_en`,
`rd_empty` (okuma/hedef alanı). Kontratlar: doluluk sınırı invariant'ı,
`wr_full`/`rd_empty` cover'ları. `!(full && empty)` iki-flop
senkronizasyon gecikmesi nedeniyle ZAYIFLATILMIŞTIR (ADR-0027) — tek
saat alanındaysanız bu garantiyi veren `SyncFifo`'yu kullanın.

**Ne denetler:** iki pointer arasındaki farkın DEPTH'i aşmadığını
(`bmc`, yukarıya bakın). Doluya yazma ve boştan okuma, SyncFifo'daki
gibi, bir kontrat ihlali değildir.

**Kullanım:** farklı saat alanları arasında veri AKIŞI.

### HandshakeSync (CDC)

```volt
HandshakeSync<T>
```

4-fazlı req/ack ile tek transfer; veri kaynak alanda ack gelene dek
stabil tutulur. Kontrat: req yüksekken veri stabilite invariant'ı;
transfer cover'ı.

| Port | Yön | Alan | Açıklama |
|---|---|---|---|
| `src_clk` | in | kaynak | Kaynak saati |
| `data_in` | in | kaynak | Aktarılacak veri; kabul edildiği kenarda alınır |
| `send` | in | kaynak | Aktarım isteği; `busy` 0 iken bir kenarda 1 ise kabul edilir |
| `busy` | out | kaynak | Aktarım sürüyor: `req` ya da kaynağa senkronize edilmiş `ack` yüksek |
| `dst_clk` | in | hedef | Hedef saati |
| `data_out` | out | hedef | Son aktarılan veri; bir sonraki aktarıma dek tutulur |
| `valid` | out | hedef | `data_out` yeni değerini aldığında BİR `dst_clk` çevrimi yüksek darbe |

Davranış (eşit saat hızlarında ölçüldü):

- `busy` 1 iken gelen `send` İZ BIRAKMADAN yok sayılır: kuyruğa girmez,
  tanı ya da kontrat ihlali vermez. Veriyi kaybetmemek için `send`'i
  yalnız `busy` 0 iken verin.
- `send` sürekli 1 tutulursa aktarımlar art arda yinelenir; her aktarım
  kendi kabul kenarındaki `data_in`'i taşır.
- Kabul edilen `send`'den sonra `req` hedefte iki flop'tan geçer:
  `valid` ve yeni `data_out` kabul kenarından sonraki 3. `dst_clk`
  kenarında gelir.
  `busy` ise dört fazın hepsini (req ↑, ack ↑, req ↓, ack ↓; her biri
  karşı alanda iki flop) bekler: eşit hızda 11 çevrim yüksek kalır, yani
  en sık 12 çevrimde bir aktarım yapılır. `busy` ve `valid`in tanımı
  sekiz farklı saat oranında da aynı ölçüldü; süreler oranla değişir.

**Ne denetler:** `req` yüksekken tutulan verinin değişmediğini (`bmc`,
yukarıya bakın). Meşgulken `send` bir kontrat ihlali değildir.

**Kullanım:** seyrek, tek seferlik alanlar arası transferler. Aynı
saat alanı içinde valid/ready kanalı için `Handshake<T>` bundle'ı
(bkz. [Handshake mı, HandshakeSync mı?](#handshake-mı-handshakesync-mı)).

### PulseSync (CDC)

```volt
PulseSync
```

Toggle + kenar sezimi ile tek darbe geçişi. Portlar: `src_clk`,
`pulse_in`; `dst_clk`, `pulse_out`. **W3005:** ardışık kaynak
darbeleri arasında en az 3 hedef saat çevrimi gerekir; daha sık
darbeler kaybolabilir ya da birleşebilir. Kontrat: toggle bütünlüğü
invariant'ı (ADR-0027'de zayıflatma gerekçesi).

**`pulse_in` bir çevrimliktir:** devre `pulse_in`'in 1 olduğu HER
kaynak çevriminde toggle'ı çevirir, yani her olay için `pulse_in`'i BİR
`src_clk` çevrimi yüksek tutun. Bir seviyeyi taşımak istiyorsanız önce
kaynak alanda `EdgeDetect` ile darbeye çevirin. `pulse_out`, hedefin
gördüğü her toggle için bir `dst_clk` çevrimi yüksektir. Ölçülen
davranış:

- Eşit saat hızlarında iki çevrim yüksek tutulan `pulse_in` iki darbe
  sayılır: `pulse_out` iki çevrim yüksek kalır (tek yükselen kenar).
- Hedef her toggle'ı örnekleyecek kadar hızlıysa yakın darbeler
  kaybolmaz: eşit hızlarda bir çevrim arayla gelen iki darbe iki ayrı
  `pulse_out` darbesi verir; art arda çevrimlerdeki darbeler ise tek,
  uzun bir darbeye birleşir.
- Hedef yavaşsa iki hedef örneği arasına çift sayıda toggle düşerse bu
  darbelerin hepsi kaybolur, tek sayıda düşerse tek bir darbe çıkar.
  Kaynak hedeften 3,5 kat hızlı ve darbeler sıkken 77 darbenin 18'i
  ulaştı. Aralık 3 hedef çevrimi ya da daha fazlaysa ölçülen sekiz saat
  oranının hiçbirinde darbe kaybolmadı.

**Ne denetler:** toggle'ın yalnız `pulse_in`'e yanıt olarak değiştiğini
(`bmc`, yukarıya bakın). Darbe aralığını denetlemez; onu W3005 hatırlatır.

**Kullanım:** alanlar arası tek bitlik darbe taşıma. Aynı alan içinde
kenar/darbe türetmek için `EdgeDetect` yeterlidir ve 2-3 çevrimlik
senkronizatör gecikmesi taşımaz.

### AsyncDualPortRam (CDC)

```volt
AsyncDualPortRam<T, DEPTH>   // DEPTH: iki kuvveti, 2..=65536
```

Domain-aware çift saatli bellek (ADR-0049): yazma portu `wr_clk`
alanında, okuma portu `rd_clk` alanında yaşar. Senkronizatör, gray kod
ya da FIFO YOKTUR — her portun adresi ve verisi kendi alanında kalır,
**bellek dizisinin kendisi CDC sınırıdır**. Bu tam olarak sentez
araçlarının gerçek çift saatli (true dual-port) block RAM'e eşlediği
kalıptır; üretilen SV'de yazma portu resetsiz saf `always_ff`, okuma
portu bir çevrim gecikmeli register'dır (Yosys `synth_xilinx`: tek
RAMB18E1, hiç FDRE yok). Yazma portu resetsiz olduğundan reset etkinken
de yazar; `Ram` ve `DualPortRam` reset sırasında yazmaz.

| Port | Yön | Tip | Alan | Açıklama |
|---|---|---|---|---|
| `wr_clk` | in | clock | @Src | Yazma saati |
| `wr_addr` | in | `bits<clog2(DEPTH)>` | @Src | Yazma adresi |
| `wr_data` | in | `T` | @Src | Yazılacak veri |
| `wr_en` | in | bool | @Src | Yazma etkin |
| `rd_clk` | in | clock | @Dst | Okuma saati |
| `rd_addr` | in | `bits<clog2(DEPTH)>` | @Dst | Okuma adresi (her çevrim okunur, `rd_en` yok) |
| `rd_data` | out | `T` | @Dst | Senkron okuma (bir `rd_clk` gecikmeli) |

`@Src`/`@Dst` ADR-0047'nin sembolik alanlarıdır: her örneklemede
`wr_clk`/`rd_clk` bağlantıları onları gerçek alanlara bağlar, diğer
portlar o haritaya göre denetlenir. Yanlış alandan bağlanan port
**E3001**, `rd_data` okuması `rd_clk`'nin alanını taşır.

**Kontratlar** (`volt verify`, her adres KENDİ saatinde örneklenir):

- `invariant: wr_addr < DEPTH` (`wr_clk`'ta) ve `invariant: rd_addr <
  DEPTH` (`rd_clk`'ta) — DEPTH iki kuvveti olduğundan yapısal garanti.
- `cover: wr_en` — okuma portu her çevrim okuduğundan bu "eş zamanlı
  okuma ve yazma"nın erişilebilirliğidir.
- Alanlar arası kontrat YAZILMAZ (kullanıcı kodunda da E3001 olurdu).

**Ne denetler:** iki invariant da adreslerin genişliğinden ötürü her
zaman doğrudur; cover yazmaya ulaşılabildiğini gösterir. Aynı adrese
karşı saatten okuma (W3006) bir kontrat ihlali değildir.

**Eş zamanlı erişim — W3006 (çift saatli biçim):** yazma ile AYNI
adresin diğer saatten okunması çakışırsa okunan değer TANIMSIZDIR —
eski değer, yeni değer ya da (gerçek donanımda) metastabil bir örnek
olabilir. Bunu hiçbir senkronizatör sıralayamaz; iki saat arasında
"aynı çevrim" tanımlı değildir. Derleyici adres çakışmasını statik
dışlayamadığından her örneklemede W3006 üretir. Sözleşme kullanıcıda:
okuyucuyu yazılmakta olan adreslerden uzak tutun (ping-pong bölgeler,
okumadan önce `HandshakeSync`/`PulseSync` ile "hazır" sinyali) ya da
tek bayat örneğe tahammül edin (kare tamponu: piksel bir kare geç
görünür).

**Ne zaman kullanılmalı:** bir alanda yazılıp diğerinde RASTGELE
ERİŞİMLE okunan veri — kare tamponları, arama tabloları, örnek
tamponları, DMA hedef bellekleri.

**Ne zaman kullanılmamalı:** veri SIRALI akıyorsa `AsyncFifo` (geri
basınç ve tam/boş bayraklarıyla); tek sözcük seyrek geçiyorsa
`HandshakeSync`; iki port aynı saatteyse `DualPortRam` (iki tarafta
da okuma+yazma, aynı-çevrim davranışı tanımlı).

```volt
let fb = AsyncDualPortRam<bool, 8192> {
    wr_clk: sys_clk, wr_addr: wr_addr, wr_data: wr_bit, wr_en: wr_en,
    rd_clk: pix_clk, rd_addr: rd_addr,
}
pixel = fb.rd_data
```

## DualPortRam mı, AsyncDualPortRam mı?

| | `DualPortRam<T, DEPTH>` | `AsyncDualPortRam<T, DEPTH>` |
|---|---|---|
| Saat | tek `clk` | `wr_clk` + `rd_clk` |
| Portlar | A ve B: her ikisi okuma+yazma | yazma portu + okuma portu |
| Aynı adrese aynı çevrimde | tanımlı: B kazanır (W3006) | tanımsız okuma (W3006) |
| Reset etkinken yazma | yapılmaz | yapılır (yazma portu resetsiz) |
| CDC | yok — öteki alandan bağlanan port E3001 | bellek dizisi sınırdır; adresler alan denetiminden geçer |
| Sentez | 1 BRAM (TDP, tek saat); iCE40'ta BRAM'e eşlenmez | 1 BRAM (TDP, iki saat) |
| Kullan | CPU + DMA, ping-pong, aynı saatte iki erişimci | kare tamponu, LUT, bir alanda yaz / ötekinde oku |

Karar kuralı: **portlar aynı saatteyse DualPortRam, değilse
AsyncDualPortRam.** Aynı saatte AsyncDualPortRam kullanmak hata
değildir ama okuma portunun yazma yeteneğini ve tanımlı çakışma
davranışını kaybedersiniz. Farklı saatte DualPortRam kullanmak mümkün
değildir: derleyici her yanlış alanlı bağlamayı reddeder.

Çok bitli CDC karar tablosu (W3003'ün önerdiği dört yol):

| Veri biçimi | Primitif |
|---|---|
| Sıralı akış (stream) | `AsyncFifo<T, N>` |
| Tek transfer | `HandshakeSync<T>` |
| (aynı saat — CDC değil) | `Handshake<T>` bundle'ı |
| Sayaç | gray kodlama (`AsyncFifo` içinde hazır) |
| Rastgele erişim | `AsyncDualPortRam<T, N>` |

## Reset senkronizörü — ham reset portu (ADR-0065)

Reset'in etkinleşmesi (assert) asenkron olabilir; **bırakılması**
(deassert) her saate senkron gelmelidir, yoksa alanın flip-flop'ları
reset'ten farklı çevrimlerde çıkar ya da metastabil olur
(recovery/removal ihlali). Volt'ta reset bir değer değil, alan
özelliğidir; senkronizör bu yüzden bir çağrı (`reset_sync(...)`) değil,
**ham reset portunun** varlığından türetilir:

```volt
domain Fast { clock = posedge, reset = async active_low }
domain Slow { clock = posedge, reset = async active_low }

module Top {
    in fast_clk : clock @Fast
    in slow_clk : clock @Slow
    in rst_n    : reset(async, active_low)   // ham: hiçbir saate senkron değil
    ...
}
```

Derleyici ham portun beslediği her saat portu için iki aşamalı bir
zincir üretir (asenkron etkinleşme, senkron bırakma) ve alanın
register'larını zincirin son aşamasıyla sıfırlar:

```systemverilog
    // reset synchronizer: rst_n -> fast_clk (async assert, sync release)
    logic rst_sync_fast_clk_stage0;
    logic rst_sync_fast_clk_stage1;
    always_ff @(posedge fast_clk or negedge rst_n) begin
        if (!rst_n) begin
            rst_sync_fast_clk_stage0 <= 1'b0;
            rst_sync_fast_clk_stage1 <= 1'b0;
        end else begin
            rst_sync_fast_clk_stage0 <= 1'b1;
            rst_sync_fast_clk_stage1 <= rst_sync_fast_clk_stage0;
        end
    end
    always_ff @(posedge fast_clk or negedge rst_sync_fast_clk_stage1) ...
```

Bağlama kuralları:

| Durum | Davranış |
|---|---|
| Tek, anotasyonsuz ham port | Modülün reset'li (`none` dışı) bütün alanlarını besler. |
| `in r : reset(...) @D` | Yalnız `D` alanını besler. Birden çok ham port varsa hepsi anotasyonlu olmalı (E3010). |
| `reset(sync\|async, polarite)` | Beslediği alanın `reset`'iyle aynı olmalı (E3003). Yazılmazsa (`in r : reset`) alandan alınır. |
| Beslenmeyen alan | Otomatik `rst`/`rst_n` portunu alır; ham port o adı taşıyamaz (E3003). |
| `sync` alan | Aynı zincir; flop'lar zincir çıkışını senkron reset olarak okur. |
| Çocuk modül | Otomatik reset portuna ebeveynin zincir çıkışı bağlanır; çocuk yeniden senkronlamaz. |
| Çocuğa ham portu geçirmek | Aynı ham reset aynı saatte ikinci kez senkronlanırsa E3003 (yakınsama). |

İlgili tanılar:

| Kod | Ne zaman |
|---|---|
| E3003 | Tek asenkron otomatik port iki saat alanınca paylaşılıyor; aynı ham reset bir saatte iki zincirle senkronlanıyor; ham port türü alanınkinden farklı; ham port adı otomatik portla çakışıyor. |
| E3010 | Birden çok ham portta anotasyonsuz olan var. |
| W3009 | Birimde örneklenmeyen (kök) modülün `async` alanı otomatik portla: bırakmanın dışarıda senkronlandığı varsayılıyor. |
| W3010 | `sync` (varsayılan) reset iki saat alanınca paylaşılıyor. Geçici olarak uyarı (ADR-0065). |

Simülasyon: `volt test` / `volt run` üreteci ham portu polaritesiyle
2 çevrim etkin tutar, bıraktıktan sonra zincir uzunluğu kadar (2) çevrim
daha bekler — test, reset'ten çıkmış bir tasarımla başlar. Formal: kontrat
`disable iff` ve ilk çevrim reset varsayımı zincir çıkışına uygulanır.
Zincir uzunluğu sabit 2'dir (`@reset_stages(N)` gelecek iş).

## Otomatik FSM ve sayaç kontratları (ADR-0066)

Handshake ve `@mmio` gibi, derleyici iki yaygın yapı için kontratı
kendiliğinden yazar. Kontratlar yalnız SVA'ya (`volt verify`) ve
simülasyon izleyicisine (`volt test`) gider; **üretilen RTL değişmez**.

| Yapı | Tanıma | Üretilen |
|---|---|---|
| Durum makinesi | `reg s : uN`, her yazma sabit (`s <= 2`, `s <= IDLE`), `on clk { match s { 0 => ..., _ => ... } }` | kol `a` içindeki her `s <= b` için `cover: prev(s) == a && s == b` (geçiş); hiçbir geçişin hedefi olmayan durum için `cover: s == v` |
| Sınırlı sayaç | `reg r : uN`, yazmalar sabit ya da `r + 1`; her artış `if r == E { ... } else { r <= r + 1 }` (ya da `r >= E` / `r < E` / `r != E`) korumasında, `E` sabit | `invariant: r <= E` ve `cover: r == E` (sarma noktası) |

Üretilmeyenler: "durum geçerli" invariant'ı (`_` kolu E0014 ile zaten
zorunlu), genişlik sınırı (`uN` sarar), serbest sayaçlar (korumasız
`r <= r + 1`), 16'dan çok geçişli FSM'in geçiş cover'ları (yerine durum
cover'ları; 16'dan çok durum varsa hiçbiri). Tanınan biçimin dışında TEK
bir yazma bile register'ı aday dışı bırakır — yanlış alarm yerine kontrat
yok. Yalnız modülün ilk saat portundaki register'lar aday olur. Elle
yazılmış aynı kontrat varsa tekrar üretilmez.

Kapatma: `@no_auto_contracts` modülün önünde (hepsi) ya da `reg`
deyiminin önünde (o register). Handshake/@mmio kontratlarını etkilemez.

```volt
@no_auto_contracts
reg scratch_r : u4 = 0        // bu sayaç için kontrat üretilmez
```

Kullanıcı yazmadığı kontratın nereden geldiğini her raporda görür:

```
---- frame ----
  contract violated: auto-generated counter bound invariant (uart_tx.volt:66)
    invariant: clk_count_r <= CLKS_PER_BIT - 1
  at cycle 47
  in instance: dut
  generated from: uart_tx.volt:66 (wrap check on clk_count_r)
```

`volt test` cover özetinde otomatik cover'lar `auto FSM transition` /
`auto counter wrap` etiketi taşır; `NEVER HIT` bir test kapsam boşluğuna
işaret eder. `volt verify --mode cover` ulaşılamayan otomatik cover için
E5001 verir (ölü kol, hiç sarmayan sayaç); çok derin sayaçlar (ör. VGA
800 çevrim) BMC derinliğine sığmaz — kapsam kipinde o modülde
`@no_auto_contracts` ya da daha büyük `--depth` gerekir.
