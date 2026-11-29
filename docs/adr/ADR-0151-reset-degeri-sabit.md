# ADR-0151: Register'ın Reset Değeri Derleme Zamanı Sabitidir — ADR-0077 Karar 4 Bütün Register'lara Genişler (E2021)

> Statü: Önerildi
> İlgili: ADR-0077 (Karar 4'ün struct register'ı için koyduğu "reset değeri sabit bir değerdir, aksi hâlde E2021" kuralı bütün tiplere genişler; struct'taki kural ve davranış değişmez), ADR-0088 (açıklamalı register'ın alanı; reset değeri artık bir alana ait değildir), ADR-0052 (güven seviyesi; reset değeri hiçbir seviyeye ait değildir), ADR-0137 (kural tek fonksiyonda: `check_reset_value`), ADR-0041 (monomorfizasyon: örneklenen generic modül yerine koymadan sonra denetlenir), ADR-0111 (hiç örneklenmemiş şablonun SV'si yazılmaz, W1006), ADR-0136 (iki sabit değerlendirici; sabitten seçim ikisinde de yok), ADR-0100 (sessiz yanlış düzeltmesi önce kabul edileni reddedebilir; yeni kod yok, v0.1.8), ADR-0125 (help metni son hanede değişebilir), ADR-0099 (help'in deseni gidiş-dönüş yapar; kullanıcı metninde ADR ve spec yolu yok), ADR-0113 (tohumlanmış hata türü `reset.signal-value`), ADR-0117 (gerçek hata derlemi: `209_reset_value_signal.volt`), ADR-0144 (fark testinin üreteci register üretmez; ret tablosuna satır gerekmez)
> Issue: #209
> Tarih: 2026-11-30
> Etkilenen: `crates/volt-hir/src/typeck/reset_value.rs` (YENİ: `check_reset_value`, `selects_from_constant`), `crates/volt-hir/src/typeck/structs.rs` (`check_struct_reset` kaldırıldı), `crates/volt-hir/src/typeck/stmt.rs` (`handle_reg`, `check_module`: `in_template`), `crates/volt-hir/src/typeck/mod.rs`, `crates/volt-diagnostics/src/explain/{en,tr}.rs` (E2021), `crates/volt-driver/tests/reset_value_tests.rs` (YENİ), `crates/volt-driver/tests/seeded_bugs/specials.rs`, `tests/ui/fail/372`–`384` (YENİ), `tests/ui/pass/170`–`171` (YENİ), `tests/real_bugs/209_reset_value_signal.volt` (YENİ), `book/src/limitations.md`, `CHANGELOG.md`; spec `sv-mapping.md` §3-4 ve `const-eval.md` §0/§2 için yama bakımcıda

## Sorun

Register'ın reset değeri (`reg r : u8 = 0`'daki `0`) reset etkinken
register'a yüklenir. Gramer orada herhangi bir ifadeye izin verir
(`RegDecl = "reg" … "=" Expr`); sabit olması gerektiği yalnız struct
register'ı için yazılıydı (ADR-0077 Karar 4, `typeck/structs.rs`
`check_struct_reset`). Öteki tiplerde reset değeri bir port, `let`,
register, ifade, `wire` ya da örnek çıkışı olabiliyordu ve bu okuma
hiçbir denetime girmiyordu:

- `domain/walk.rs` "init sabittir" varsayımıyla reset değerinin alanını
  hesaplıyor ama denetlemiyordu: başka alandan bir sinyal (`a @Fast`,
  `r` `slow_clk`'te) senkronizörsüz ve E3001'siz yükleniyordu; açıklamalı
  register'da (`reg r : u8 @Slow = a`) da. Aynı okuma `on` bloğunda E3001
  alır.
- `trust.rs` `StmtKind::Reg`'i atlıyordu: gizli bir sinyal açık bir
  register'a (`reg r : u8 @Pub = key`) ya da açık çıkışın okuduğu
  sınıflandırılmamış bir register'a E3009'suz giriyordu.
- Asenkron reset'te sinyal reset değeri standart bir flop değildir: Yosys
  0.66 `synth_xilinx` aynı 8 bitlik register'ı 8 LDCE (mandal) + 8 FDCE +
  8 FDPE ile, "Emulating async set + reset" uyarılarıyla kuruyor; genel
  `synth` 8 `$_ALDFF_PN_` ve "Async reset value is not constant!".

Ölçüm (v0.1.7, `4adc9360`; dal tabanı `ee91a160`'ta aynı): port, `let`,
register, ifade, `wire`, örnek çıkışı, başka alandan sinyal, gizli sinyal,
async reset ve dizi literalinin hepsi 0 hatayla derleniyordu; reset dalında
sinyal yazılıyordu (`if (rst) r <= a;`).

## Karar

### 1. Kural

Her register'ın reset değeri derleme zamanı sabitidir; tip denetiminin
sabit değerlendiricisi bir değer vermiyorsa E2021. ADR-0077 Karar 4'ün
struct kuralı böylece bütün tiplere genişler; struct'ta kural ve davranış
değişmez (sabit alanlı literal ya da `const` struct, yine E2021).

Sabit kalan biçimler: literal, sabit ifade (`K + 1`), `const` adı, enum
varyantı (`release::force`), örneklenen generic modülün const
parametresi (`N`, `N * 2 + 1`), sabitlerden dizi literali ve `[0; 4]`,
`const` struct ve sabit alanlı struct literali, sabit dizinin elemanı
(`C[1]`), sabit `if` ve `match`, `!F`, negatif literal, Trit literali,
`as` ile dönüşüm (`3 as u8`, `9 as u3`) ve `~K`. Sabit olmayan biçimler:
port, `let`, register, `wire`, örnek çıkışı ve bunları içeren her ifade.

Sabit bir değer hiçbir saat alanına ve güven seviyesine ait değildir
(Timeless). Böylece `walk.rs`'in "init sabittir" varsayımı doğru olur ve
`trust.rs`'in reg bildirimini atlaması doğru olur; güven geçidine ve alan
çıkarımına ikinci bir kural eklenmez.

### 2. Tek kaynak (ADR-0137)

Kural tek fonksiyondadır: `typeck/reset_value.rs` `check_reset_value`.
`handle_reg` her register için onu çağırır; struct'a özel
`check_struct_reset` kaldırıldı. Sabitlik, struct kuralının kullandığı
değerlendirmedir (`ConstEvaluator::const_eval`, tanıları geri alınarak).

### 3. Generic şablon

Monomorfizasyondan (ADR-0041) sonra generic parametreli kalan modül hiç
örneklenmemiş şablondur (ADR-0111); parametrelerinin değeri yoktur ve
SV'si yazılmaz (W1006). Kural orada uygulanmaz (`TypeChecker::in_template`,
`check_module`'de kurulur). Örneklenen her modül yerine koymadan sonra
denetlenir: `= N` ve `= N * 2 + 1` kabul, `= a` E2021.

### 4. Tanı (ADR-0125, ADR-0099)

Yeni tanı kodu yok: E2021.

- İleti: `the reset value of register 'r' is not a compile-time constant`
  (struct iletisinin genel biçimi: "struct register" yerine "register").
  Etiket: `not a constant`.
- Reason notu: `the reset value is loaded while reset is asserted; a
  signal there skips the clock domain and trust checks, and with an
  asynchronous reset synthesis does not produce a standard flip-flop`.
- Help: `reset 'r' to a constant and load the signal in an 'on' block; to
  load it once, one cycle after reset is released: reg started : bool =
  false; on clk { started <= true; if !started { r <= <signal> } }`.
  Struct'ta "a constant" yerine "a constant (P { ... } with constant
  fields, or a const P)".
- Reset değerinde tabanı bir tamsayı sabiti olan bit, aralık ya da parça
  seçimi varsa (`K[0]`, `K[3:0]`, `K[2 +: 4]`; `selects_from_constant`)
  help önce değeri doğrudan yazmayı söyler: `a bit or range selection of
  a constant is not evaluated at compile time yet: write its value
  directly (for example = 0x5); to load a signal instead, reset 'r' to a
  constant and load the signal in an 'on' block`.
- Makine önerisi yok: sabitin ve sinyalin yeri kullanıcının
  tasarımındadır. Help'in deseni sınandı: uygulanınca tanı gider ve yeni
  tanı çıkmaz (`the_help_applied_removes_the_diagnostic_and_adds_none`);
  Verilator'da değer reset bırakıldıktan bir çevrim sonra yüklenir, ikinci
  reset'ten sonra yeni pin değeri yüklenir
  (`the_help_loads_the_value_one_cycle_after_reset_in_simulation`).
- `volt explain E2021` reset değerini, gerekçesini, deseni ve sabitten
  seçimin bugünkü sınırını anlatır.

### 5. Testler

- `tests/ui/fail/372`–`384` (E2021, yalnız o kod, işaretli satırda):
  port, `let`, register, ifade, `wire`, örnek çıkışı, başka alandan
  sinyal, açıklamalı register'a başka alandan sinyal, gizli sinyal açık
  register'a, gizli sinyal sınıflandırılmamış register'a, async reset,
  dizi, sabitten aralık seçimi.
- `tests/ui/pass/170` (sabit biçimler, örneklenen generic dahil), `171`
  (`9 as u3`, `~K`).
- `crates/volt-driver/tests/reset_value_tests.rs` (YENİ, 10 test): fail
  dosyalarının taraması, metin (en, tr), struct help'i, sabitten seçim
  (bit, aralık, parça, ifade içinde) ve değeri yazılmış biçimi, sinyalden
  ve reset değeri dışındaki seçim, generic (örneklenen ve şablon), help'in
  gidiş-dönüşü ve Verilator'da sınaması.
- `tests/real_bugs/209_reset_value_signal.volt` (`E2021`, ADR-0117).
- Değişen mevcut test: `crates/volt-hir/tests/typeck_tests.rs`
  `reg_without_type_infers_from_non_literal_init` tipsiz register'ın
  tipini bir porttan (`reg r = a`) çıkarıyordu; o biçim artık E2021.
  Çıkarım literal olmayan bir sabitten (`const` adı) sınanır; port
  biçiminin E2021 aldığı ve tipinin yine u8 çıkarıldığı ayrıca denetlenir.
- Tohumlanmış hata türü `reset.signal-value` (ADR-0113): `pass/130`'da
  `@Fast` register'ın reset değeri `@Slow` tel, `pass/71`'de reset değeri
  gizli register'dan kurulan açık çıkış; beklenen E2021 bu ADR'den.

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz; yeni yazım yok.
2. **Çıkarım (İ2):** reset değerinin alanı ve güven seviyesi çıkarılmaz;
   sabit olduğu için hiçbirine ait değildir.
3. **Anlam değişikliği (İ3):** önce kabul edilen girdi reddedilir.
   Sabit olmayan her reset değeri E2021 alır. Buna tek saatli ve aynı
   güven seviyeli doğru programlar da girer (port, `let`, register,
   ifade, `wire`, örnek çıkışı; karar belgesinin 209a ölçümü): bunlarda
   CDC ya da güven deliği yoktur ama kural onları da reddeder. Gerekçe
   ADR-0100'ün sessiz yanlış istisnasıdır: önceki çıktı başka alandan ve
   gizli sinyali denetimsiz yüklüyordu, async reset'te standart olmayan
   donanım üretiyordu. CHANGELOG'da "Davranış değişikliği". Depoda
   değişen dosya yok: karar belgesinin ölçüm kopyası 620 struct dışı reset
   değerinin 620'sini sabit buldu; bu PR'ın çıktı karşılaştırmasında
   mevcut dosyalarda fark yalnız iki struct E2021'inin ileti metnindedir.
4. **Niyet tahmini (İ4):** derleyici bir sinyal reset değerinin "aynı
   alanda olduğu için güvenli" olduğunu tahmin etmez; kural biçime
   bakar.

## Doğrulama

Bkz. pull request (#209): komutlar, çıkış kodları ve CI logları orada.
Özet:

- **Ölçüm (main `ee91a160`):** karar belgesinin `209*.volt` dosyaları
  belgenin §6'sıyla aynı sonucu verdi. Sabit biçimler bugün kabul; #422'nin
  biçimleri (`as` ile kesilen değer, `clog2` ya da `~` içeren genişlik)
  tip denetiminin değerlendiricisinde değer verir; bugün reddedilenler
  (`const K : u8 = 5 as u2` E0003, `bits<W>` E2005, satır içi `clog2(16)`
  E0003) dalda birebir aynı tanıyı alır, ek E2021 yok.
- **Önce kırmızı:** main kaynağıyla `reset_value_tests`'in 8 testi düştü
  (şablon testi ve araçsız atlanan Verilator testi yeşil); `real_bugs`
  "#209 expect E2021 got PASS"; ui/fail 372–384 main'de tanısız.
- **Çıktı karşılaştırması (ADR-0147 yöntemi):** bkz. PR.

## Sınırlar

- **Sabitten bit ya da aralık seçimi reddedilir.** `reg b : bool = K[0]`
  ve `reg r : u4 = K[3:0] as u4` (`const K : u8 = 0xA5`) önce kabul edilen
  doğru biçimlerdi; tip denetiminin sabit değerlendiricisi tamsayı
  sabitinde seçimi değerlendirmediği için şimdi E2021 alırlar. Depoda
  böyle bir reset değeri yok. Çözümü değeri yazmaktır (`= 0x5`, `= true`);
  help bunu söyler. Struct'ta aynı biçim önce de E2021 alıyordu
  (`P { a: K[3:0] as u4, b: 0 }`) ve değişmez.
- **Örneklenmemiş şablondaki sinyal reset değeri tanı almaz.** Şablondan
  SV üretilmez (W1006); şablon örneklendiğinde her örnek denetlenir.
- **Reset değeri olarak ayrışmayan ya da üretilemeyen biçimler bugünkü
  tanılarını alır:** birleştirme `{K1, K2}` E0001 ("expected initial
  value"), `zext(…)` gibi ifade içi çağrılar E0003. Bu ADR onlara
  dokunmaz.
- **#422'nin biçimleri:** `9 as u3` ve `~K` reset değeri olarak kabul
  edilir (tip denetimi değerlendirir); SV üreticisinin değerlendiricisinin
  katlayamadığı sabitler (`const K : u8 = 5 as u2`, `clog2` ya da `~`
  içeren genişlik) bugünkü E0003 ve E2005'lerini alır.
- **"Reset'te pin değerini yükle" deseni bir çevrim gecikmeli yazılır**
  (strap pinleri): `reg started : bool = false; on clk { started <= true;
  if !started { mode <= mode_pins } }`. Değer reset bırakıldıktan sonraki
  ilk kenarda yüklenir; reset süresince register sabit değerindedir.

## Reddedilenler

- **#209-B: reset değeri register'ın alanında bir okuma gibi
  denetlensin** (başka alan E3001, yüksek güven E3009, async'te sabit
  şartı). Tek saatli doğru programları korur ama iki kural ve iki geçiş
  ister: register'ın alanı `on` bloğundan sonra belli olur (K4), güven
  geçidinde reg için yeni bir akış kenarı sabit nokta hesabına girer.
  İki mutasyon yüzeyi, iki tohumlanmış hata türü. Bakımcı kararı (#209-A).
- **#209-C: reset sırasında bir sinyali yükleyen açık bir yazım** (ör.
  `on clk.reset { … }`). Yeni yazım: son haneye girmez (ADR-0100);
  ihtiyaç ölçülürse v0.2.0'da.
- **İki sabit değerlendiriciyi birden sabitten seçimle genişletmek.**
  Ölçüldü: yalnız tip denetiminin değerlendiricisi genişleyince SV
  üreticisininki (`volt_ast::const_eval`) aynı değeri hesaplayamıyor;
  `enum E : u8 { A = K[3:0], B = 9 }` denetimden geçip geçersiz SV
  üretiyor (`E_A` tanımsız, port 1 bit), genişlik ve `const` bağlamları
  E2021 yerine E2005 ya da E0003 alıyor, bugün kabul edilen sınır dışı
  sabit indeks (`x[K[2:0]]`, `x : [u8; 4]`) E2006 alıyor. İki
  değerlendiriciyi birlikte genişletmek sabitler ailesinin ayrı bir
  işidir ve ADR-0136'nın ikinci değerlendiriciyi kaldırma planıyla
  birlikte düşünülmelidir.
- **Seçimi yalnız reset değeri bağlamında değerlendirmek.** Bağlama göre
  değişen bir değerlendirme tek kaynağı (ADR-0137) zayıflatır: aynı ifade
  reset değerinde sabit, genişlikte sabit değil olurdu.
