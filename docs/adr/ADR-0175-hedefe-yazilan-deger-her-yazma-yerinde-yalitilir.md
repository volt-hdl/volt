# ADR-0175: Hedefe Yazılan Değer Her Yazma Yerinde Yalıtılır — SV Üreticisinde Bağlamlı İfade Yazımı Modüle Özeldir

> Statü: Önerildi
> İlgili: ADR-0041 (check kipinde aynı işaretli genişleme ve itme: bu ADR kuralı atama dışındaki yazma yerlerine uygular), ADR-0106 (§6'nın yalıtma biçimi `W'($unsigned(...))` / `W'($signed(...))`: aynı biçim, aynı yol), ADR-0136 (Aşama 1'in genişlik gölgesi: yazma yeri karşılaştırması "Sınırlar"da önerilir), ADR-0141 (`prev()`'in genişliği tip denetiminden: `$past` argümanı da o genişlikte yazılır)
> Issue: #686, #687, #689
> Tarih: 2026-12-14
> Etkilenen: `crates/volt-sv-emit/src/expr.rs` (`emit_expr` kalktı, `emit_prec` modüle özel; `emit_cond`, `emit_in_own_type` YENİ; dizi literalinin elemanı ve struct birleştirmesinin skaler yaprağı `emit_assigned` ile), `crates/volt-sv-emit/src/builtin_prim.rs` (`builtin_input`), `crates/volt-sv-emit/src/lib.rs` (reset değerleri; `match` sınananı, desen, `if` koşulu yeni girişlerle), `crates/volt-sv-emit/src/past.rs` (`$past` argümanı), `crates/volt-sv-emit/src/sva.rs`, `sim_contract.rs`, `match_expr.rs`, `trit.rs` (yeni girişler), `tests/real_bugs/686_prim_input_width.volt` (YENİ), `tests/real_bugs/687_reset_value_width.volt` (YENİ), `tests/ui/pass/686_wide_target_writes.volt` (YENİ), `crates/volt-driver/tests/wide_target_write_tests.rs` (YENİ), `crates/volt-sv-emit/tests/write_site_width_tests.rs` (YENİ), `crates/volt-sv-emit/tests/prev_emit_tests.rs`, ui/pass sayımı (`ui_pass_build_tests`, `ui_semantic_tests`, `parser_tests`), `CHANGELOG.md`
> DOKUNULMADI: tip denetimi; tanı kodları ve iletileri; atamanın, `let`'in ve kullanıcı modülü port bağlamasının SV'si; `docs/spec/`

## Sorun

Volt'ta bir ifadenin değeri işlenenlerinden gelir: kaydırma ve `~`
işlenenin tipindedir, genişlemez (type-inference.md §3.3, §3.4). Tipi
yazılmış bir hedefe aynı işaretli dar değer örtük genişler (§5,
ADR-0041); primitif girişi, `reg r : T = expr`'in reset değeri ve atama
aynı check kipindedir (§6). SystemVerilog'da ise atamanın sağ tarafı
bağlam belirlenimlidir: işlenenler önce hedefin genişliğine genişler.
`a << 4` (a : u8) 12 bitlik hedefte `0xFF0` olur; Volt'ta `0x0F0`'dır.

SV üreticisi bu farkı `emit_assigned` ile kapatır (ADR-0106 §6: değeri
genişliğe bağlı ifade kendi genişliğinde hesaplanır,
`W'($unsigned(...))` ile genişletilir). Ama ifadeyi bağlamıyla çıplak
yazan `emit_expr` de crate'in her yerinden çağrılabiliyordu ve hangisinin
çağrılacağı her yazma yerinin kendi seçimiydi. v0.1.19'da (560199fb)
`expr.rs` dışında 19 çağrı vardı; altısı ifadeden geniş bir bağlam
veriyordu. `expr.rs`'in içinde iki yer daha aynı şeyi yapıyordu.

Ölçüm (Verilator 5.054; a = 0xFF, b = 0x01, s = -128; elle hesaplanan
değer type-inference.md'den):

| Yazma yeri | Biçim | Elle | 0.1.19 |
|---|---|---|---|
| Primitif veri girişi (SyncFifo, AsyncFifo, Ram, DualPortRam A ve B, AsyncDualPortRam, HandshakeSync) | `a << 4` → u12 | 240 | 4080, tanısız (#686) |
| aynı | `~a` → u12 | 0 | 3840; Verilator WIDTHEXPAND |
| aynı | `(a + b) << 1` → u12 | 0 | 512; WIDTHEXPAND |
| aynı | `s << 1` → i12 | 0 | 3840; WIDTHEXPAND |
| ShiftRegister `data_in` | `a << 4` → u12 | 240 | 15 (birleştirme dar kaldı); WIDTHEXPAND |
| Primitife struct değeri, `SQ { y: n, x: a }` (y : u4, x : u12, n = 10) | `x`, `y` | 255, 10 | 2815, 0; WIDTHEXPAND |
| Reset değeri, skaler | `K << 4` → u12 | 240 | 4080, tanısız (#687) |
| Reset değeri, dizi (tekrar, liste, iki literalin koşullusu) | `K << 4` elemanı | 240 | 4080 |
| `on` bloğunda dizi literali | `[a << 4, ~a]` | 240, 0 | 4080, 3840 |
| Kontrat, `--emit=sva` | `prev(x - y) + w == v` (x = 0, y = 1, w = 0, v = 511) | tutar | `$past(10'(x) - 10'(y))` = 1023: iddia düşer |

`a + b` ve `b - a` gibi en üstte itilen aritmetik (ADR-0041) ile `-s`
bu yerlerde zaten doğruydu: itme hedefin genişliğinde hesaplamaktır.
Adres ve `req` girişleri `bits<N>`'dir; dar değer tip denetiminden geçmez
(E2001, E2003), bu girişlerde bağlam ifadenin kendi genişliğidir.

## Karar

### 1. Yazma yeri kuralı

Tipi belli bir hedefe değer yazan her yer değeri `emit_assigned` ile
yazar: önce ADR-0041'in itmesi, itilmeyen ve değeri genişliğe bağlı olan
ifade kendi genişliğinde hesaplanıp ADR-0106 §6'nın biçimiyle
genişletilir, dar atom `W'(...)` ile. Hedefler:

- atama, `let`, kullanıcı modülünün port bağlaması (değişmedi);
- yerleşik primitifin girişi (`builtin_input`);
- register'ın reset değeri: skaler, dizinin tekrar ve liste biçimi,
  bütün dizi değeri;
- dizi literalinin her elemanı (hedef eleman tipidir), literal nerede
  yazılırsa yazılsın;
- struct'ın paketlenmiş vektörünün (ADR-0087) skaler her yaprağı.
  Birleştirmenin öğesi SV'de öz-belirlenimlidir: dar yazılan öğe öteki
  yaprakları kaydırır. Dizi yaprağının literali iç birleştirmedir,
  elemanları aynı kuraldan geçer.

### 2. Bağlamlı ifade yazımı `expr.rs`'e özeldir

`emit_expr` kalkar, `emit_prec` modüle özel olur. `expr.rs` dışındaki kod
bir ifadeyi şu girişlerden biriyle yazar; her giriş konumunu adında
taşır:

| Giriş | Konum |
|---|---|
| `emit_assigned` | hedefe yazılan değer (Karar 1) |
| `emit_operand`, `emit_arm` | işlenen; `if`/`match` kolu (ADR-0177). İkisi de yalıtır. |
| `emit_plain` | bağlamsız konum (indeks, kaydırma miktarı) |
| `emit_cond` | 1 bitlik koşul; bağlam parametresi almaz |
| `emit_in_own_type` | bağlamı ifadenin kendi tipi olan konum: `match` sınananı, desen literali, `prev()` argümanı |

Yeni bir yazma yeri bu girişlerden birini seçmeden derlenemez: çıplak
yol görünür değildir (Rust'ın modül görünürlüğü; bir yorum ya da gözden
geçirme kuralı değil).

### 3. `prev()`'in argümanı kendi genişliğinde yazılır

`$past`'in argümanı `prev(x)`'in kendi genişliğiyle yazılır
(type-inference.md §3.10, ADR-0141); çağrı daha geniş bir işlemin
işleneni olsa da dış bağlam argümana girmez. Genişliği olmayan argüman
(`prev(5)`) bağlamla boyutlanır.

## 19 çağrının sınıflandırması

Satırlar 560199fb'ye göredir.

| Dosya | Satır | Yer | Sınıf | Gerekçe |
|---|---|---|---|---|
| `builtin_prim.rs` | 313 | `builtin_input` | hedefe yazan | girişin tipi hedeftir (§5); #686 |
| `lib.rs` | 2159 | skaler reset değeri | hedefe yazan | `reg r : T = expr`, check(expr, T) (§6); #687 |
| `lib.rs` | 2187 | dizi reset'i, tekrar | hedefe yazan | eleman tipine yazılır |
| `lib.rs` | 2198 | dizi reset'i, liste | hedefe yazan | eleman tipine yazılır |
| `lib.rs` | 2222 | dizi reset'i, bütün değer | hedefe yazan | iki literalin `if`/`match`'i; elemanlar `expr.rs`'te çıplak yazılıyordu |
| `past.rs` | 66 | `$past` argümanı | kendi tipi | dış bağlam veriliyordu; esnek aritmetikte ifadeden geniş (Karar 3) |
| `past.rs` | 162 | yardımcı register'ın kaynağı | kendi tipi | bağlam `prev_sig` (ADR-0141) |
| `lib.rs` | 2275 | deyim `match`'inin sınananı | kendi tipi | bağlam `scrutinee_sig` = doğal genişlik (§3.9) |
| `lib.rs` | 2382, 2384 | desen (sabit adı, literal) | kendi tipi | desen sınananın tipinde denetlenir (§4); literal o tipi alır |
| `lib.rs` | 2419, 2436 | `if`, `else if` koşulu | 1 bit | `bool` |
| `sva.rs` | 305, 512, 513, 530, 531, 536 | kontrat ifadesi, `->` yanları | 1 bit | `bool` |
| `sim_contract.rs` | 163 | izleyicinin kontrat ifadesi | 1 bit | `bool` |

İlk altı satır yanlıştı (#689'un saydığı dört yer, 2222 ve `past.rs`
66). `emit_prec`'in dışarıdaki iki çağrısı da yeni girişe geçti:
`match_expr.rs` 341 (match ifadesinin sınananı, kendi tipi) ve `trit.rs`
159 (Trit seçicisi, bağlamsız).

## Sonuçlar

**Davranış değişikliği.** Yukarıdaki tablodaki biçimlerin SV'si ve değeri
değişir: değer artık kaynağın söylediği değerdir. Derlemdeki (examples,
templates, demo, kitabın blokları, `tests/ui/pass`, `tests/ui/multifile`,
`tests/real_bugs`, `tests/fixtures`; 644 kaynak, 1338 çıktı dosyası)
hiçbir dosyanın çıktısı değişmedi (`volt build --single-file
--emit=sva,sdc,xdc,rust,c,regmap`, `volt check --format json`). Yeni tanı
kodu, sözdizimi ya da seçenek yok. Sessiz yanlış düzeltmesidir
(ADR-0100): son haneye girer.

## Test

- Değerler Verilator'da, elle hesaplanmış: `tests/real_bugs/686_*.volt`,
  `687_*.volt` (real-bug testi), `tests/ui/pass/686_wide_target_writes.volt`
  ve register biçimleri (`wide_target_write_tests.rs`).
- Biçim (ADR-0106 §6 ve bu ADR'nin Karar 1'i): `write_site_width_tests.rs`,
  `prev_emit_tests.rs`.
- Seeded-bug türü (ADR-0113) eklenmedi: derlem `volt check`'in tanı
  kodlarını ölçer; bu karar bir denetim ya da tanı kodu eklemez, hata SV
  değerindedir ve Verilator testleriyle ölçülür.

## Sınırlar

- `emit_in_own_type` verilen imzayı denetlemez: sözleşmesi adındadır.
  Genişlik gölgesine (ADR-0136 Aşama 1) bir yazma yeri karşılaştırması
  (hedefin genişliği ile yazılan metnin öz-belirlenimli genişliği) aynı
  sınıfı test zamanında yakalar; ayrı bir iş olarak önerilir.
- Paketlenmiş dizi portuna (ADR-0056) yazılan dizi literali
  (`out v : [u12; 2]`, `v = [a, b]`; port bağlaması `.v('{...})`)
  paketlenmemiş atama deseniyle yazılır ve Verilator reddeder (açık
  hata); #135'in köküdür, bu kararın kapsamında değildir.

## Reddedilen seçenekler

- **Yalnız dört çağrıyı değiştirmek.** Kök kalırdı: yeni bir yazma yeri
  aynı seçimi yeniden yanlış yapabilirdi (#686'dan sonra #687 böyle
  bulundu).
- **`emit_in_own_type`'ı `emit_assigned`'a yönlendirmek.** Bağlam ifadenin
  kendi tipiyken ikisi aynı değeri verir, ama `emit_assigned` hedefe
  yazılan `if`/`match`'in kollarını iter (ADR-0177); sınanan ve `prev()`
  argümanı bir hedef değildir.
