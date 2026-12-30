# ADR-0187: `if` ve `match` İfadesinin Kolu Deyim Biçimiyle Aynı Değeri Verir mi — v0.2.0 İçin Koldaki Trit Çarpımının Kuralı (#668)

> Statü: Kabul edildi — 2026-12-20 (bakımcı kararı)
> İlgili: ADR-0177 (bugünkü kural K1; bu ADR v0.2.0 için K2'yi seçer, K2'yi uygulayan PR'da ADR-0177 Karar 2'nin yerini alır), ADR-0145 (Karar 8'in "seçim" maddesi K2 ile değişir; `t * x`'in tipinin i(N+1) olup olmaması v0.2'ye bırakılmıştı: seçenek K4, seçilmedi), ADR-0188 (aynı karar oturumu: #122'nin açık ifade okumaları), ADR-0192 ("Uygulama" 1. adımı: geçiş uyarısı W2017, v0.1.24), ADR-0198 (hedefe yazılmayan seçimin kolu v0.2.0'da doğal genişliğinde kalır; hedefe yazılan kolun kuralı değişmez)
> Issue: #668; geçiş uyarısı #746 (v0.1.24)
> Tarih: 2026-12-20 (karar oturumu); bakımcının kararı 2026-12-20: K2, takvim A (geçiş uyarısı v0.1.24, kural v0.2.0)
> Etkilenen (K2): `crates/volt-sv-emit/src/expr.rs` (`emit_arm_prec`'in Trit çarpımı kolu), `tests/real_bugs/463_trit_product_width.volt` (o6), `tests/real_bugs/662_trit_product_match_arm.volt`, `tests/ui/pass/667_if_arm_push_forms.volt` (`trit`), `crates/volt-driver/tests/if_arm_push_tests.rs` (yorum), fark testinin modeli ve `regress.rs` (kol biçimi üretilirse), `crates/volt-driver/tests/metamorphic/` (yeni yeniden yazım), `book/src/limitations.md`, `CHANGELOG.md`, ADR-0145 ve ADR-0177'nin Statü satırları (K2'yi uygulayan PR'da); spec yaması bakımcıya ayrı verilir

## Özet

Soru: **Geniş bir hedefe yazılan `if` ya da `match` ifadesinin kolundaki
Trit çarpımı v0.2.0'da da kendi iN'inde mi sarsın (bugün), yoksa her kol
gibi hedefe mi itilsin (ifade biçimi deyim biçimiyle hep aynı değeri
versin)?**

Karar (bakımcı, 2026-12-20): **K2**, her kol hedefe itilir. Geçiş
uyarısı v0.1.24'te çıkar (#746), kural v0.2.0'da uygulanır ("Uygulama").
Kod ve spec bu ADR'nin PR'ında değişmez.

## Sorun

Bugün (ADR-0177, v0.1.18) bir `if` ya da `match` ifadesi, aynı girdide
deyim biçiminden farklı değer verebilir. Geniş bir hedefe yazılan kolda
sıradan aritmetik hedefe itilir (type-inference.md §4, §5; ADR-0041),
ama Trit çarpımı kendi iN'inde sarar (ADR-0145 Karar 8, "seçim").
Deyim biçimi hedefe en üstte yazar; orada çarpım itilir ve sarmaz:

```volt
// t : Trit = -1, w : i8 = -128, sel = true, y : i12
y = if sel { t * w } else { 0 }                  // -128 (i8'de sarar): 0xf80
y = match sel { true => t * w, _ => 0 }          // -128
comb { if sel { y = t * w } else { y = 0 } }     // +128 (itilir): 0x080
y = t * w                                        // +128 (en üstte itilir)
```

Fark yalnız t = -1 ve w = iN::MIN köşesindedir: -w iN'e sığmaz.
Başka her girdide iki biçim aynı değeri verir.

ADR-0177 bugünkü iki kuralı korudu ve `if` ile `match`'i birbirine
uydurdu (K1); "her kol itilir, Trit çarpımı dahil" (K2) v0.2.0'a
bırakıldı (#668).

## Ölçüm

main 5b7df3c (`volt 0.1.22`), Verilator 5.054 (Docker), 2026-12-20.
Örnek: yukarıdaki dört biçim ve tipli `let l : i12 = if sel { t * w }
else { 0 }`, t = -1, w = -128 (desen 0x80), sel = true:

| Biçim | Elle (K1) | Verilator | K2'de |
|---|---|---|---|
| `if` ifadesi | 3968 (-128) | 3968 | 128 |
| `match` ifadesi | 3968 | 3968 | 128 |
| tipli `let` + `if` ifadesi | 3968 | 3968 | 128 |
| `comb` içinde `if` deyimi | 128 | 128 | 128 |
| en üstte `t * w` | 128 | 128 | 128 |

`volt check` beşinde de tanı vermez. `volt build` kolu yalıtır:
`emit_arm_prec` (`crates/volt-sv-emit/src/expr.rs:892-903`) kol bir
Trit çarpımıysa (`trit_product_int_side`) onu doğal genişliğinde basar
ve `W'($signed(...))` ile sarar; öteki kollar `emit_assigned` ile
hedefe itilir.

**Derlem** (examples 44, templates 8, kitabın 33 Volt bloğu, tests/ui
689, tests/real_bugs 102, tests/fixtures 256, tests/suggestions 60,
tests/quickfix 8, demo 2 dosya; Trit geçen 63 dosya tek tek tarandı).
Geniş bir hedefe yazılan `if`/`match` ifadesinin kolu olan Trit
çarpımı yalnız üç test dosyasında var:

- `tests/real_bugs/463_trit_product_width.volt` (o6: 3968),
- `tests/real_bugs/662_trit_product_match_arm.volt` (11 çıkış: if_w,
  m_w, m_gen, m_enum, m_int, m_comb, m_cl, m_let, m_on, m_negw, m_z),
- `tests/ui/pass/667_if_arm_push_forms.volt` (`trit`: 3968).

examples, templates, kitap ve fixtures'ta böyle bir kol yok. Bu üç
dosyanın beklenen değerleri bugünkü kuralı sabitler (K1'in testleri).

## Seçenekler

### K1 — Bugünkü kural kalır

Koldaki Trit çarpımı kendi iN'inde sarar; sıradan aritmetik itilir
(ADR-0177). Kitap ve `limitations.md` ifade ile deyim biçiminin bu
köşede ayrıldığını yazar.

- Artı: hiçbir değer değişmez; geçiş uyarısı, kod ve test değişikliği
  yok. Spec bu kuralı bugün zaten yazıyor (type-inference.md §3.3, Trit
  × iN paragrafı).
- Eksi: bir `if` deyimini ifadeye çevirmek (ya da tersi) bu köşede
  değeri değiştirir; kullanıcı bunu kod okuyarak göremez. Kural iki
  istisna taşır ("kola itilir, Trit çarpımı hariç"); üreticide ayrı bir
  yol (`emit_arm_prec`'in Trit kolu) kalır. Metamorfik test ifade ile
  deyim biçimini eşdeğer sayamaz.

### K2 — Her kol itilir, Trit çarpımı dahil (seçildi)

Geniş bir hedefe yazılan `if` ya da `match` ifadesinin her kolu, o kol
hedefe doğrudan yazılsaydı nasıl hesaplanacaksa öyle hesaplanır: en
üstteki Trit çarpımı hedefe itilir (ADR-0145 Karar 8'in en üst kuralı),
sarmaz. Bir `if`/`match` ifadesi hedefe yazıldığında her zaman deyim
biçimiyle aynı değeri verir. İşlenen konumundaki çarpım (`(t * w) as
i12`, `t * w + 1`, karşılaştırma, bit işlemi) değişmez: kendi iN'inde
sarar.

- Artı: tek kural ("kol, hedefe yazılan bir atamadır"); ifade ile deyim
  biçimi her girdide aynı donanımı verir. Üreticinin özel yolu kalkar
  (`emit_arm` `emit_assigned`'a iner). Metamorfik teste "ifade ↔ deyim"
  yeniden yazımı eklenebilir: §3.7/§3.9'un değiştirilmiş metni iki biçimi
  eşdeğer sayar (ADR-0117'nin "spec cümlesi" şartı). Yeni anlam bilgi
  kaybetmez (sarma yok).
- Eksi: bugün derlenen bir tasarımın değeri t = -1, w = iN::MIN
  köşesinde değişir (3968 → 128). Bu bir anlam değişikliğidir, sessiz
  yanlış düzeltmesi değildir: ADR-0177 K1'i spec'in kuralı yaptı. ADR-0119
  İ3'ün dört koşulu gerekir; dördüncüsü, değişmeden önceki bir sürümde
  çıkan bir geçiş uyarısıdır ("Uygulama"). Kolun çarpımı hedef
  genişliğinde hesaplanır: Trit çarpımı çarpıcı değil seçici ve
  eksidir (ADR-0062), eksi devresi N bitten hedef genişliğine büyür
  (tahmin: birkaç LUT; ölçülmedi).

### K4 — `t * x`'in tipi i(N+1) olur (`-x` gibi)

ADR-0145 Karar 8'in v0.2'ye bıraktığı soru. Çarpım hiçbir yerde
sarmaz: tipi iN değil i(N+1)'dir; ifade, deyim ve işlenen biçimi aynı
değeri verir.

- Artı: Trit çarpımının bütün taşma kuralları kalkar (`-x`'in i(N+1)
  kuralıyla aynı aile, ADR-0025 eki A10).
- Eksi: her `t * x`'in tipi değişir. `let y : i8 = t * x` E2001 olur
  (i9 i8'e sığmaz); iki yanı aynı genişlikte olması gereken
  karşılaştırma (E2031) ve tipsiz `let`'in teli değişir. `examples/`'ın
  bir dosyası doğrudan etkilenir:
  `examples/hybrid_accel/ternary_pe.volt:33` (`let product : i9 = weight
  * act_w`, `act_w : i9`) K4'te i10'u i9'a yazar ve E2001 alır (kod
  okunarak; tip denetimi değiştirilmeden çalıştırılamaz). Derlemde Trit
  geçen ve `*` içeren 29 dosya var; kaçının reddedileceği ölçülmedi
  (tahmin: çoğu, Trit çarpımını aynı genişlikte tutan test dosyaları;
  uygulama PR'ının derlem karşılaştırması çözer). Spec'in "ternary MAC deseni"
  yorumu (§3.3, `Trit × sayı → sayının tipi`) ve ADR-0062'nin donanım
  modeli değişir. Seçilmedi; istenirse ayrı bir issue'yla yeniden
  açılır.

### K3 — Hiçbir kol itilmez

ADR-0177'de reddedildi (spec §4'ün check kipi değişirdi, bugün doğru
olan `a - b` kolu değişirdi). Yeniden önerilmez.

## Karar

Bakımcının kararı, 2026-12-20: **K2.**

1. v0.2.0'dan başlayarak geniş bir hedefe yazılan `if` ya da `match`
   ifadesinin her kolu hedefe itilir; kol olan Trit çarpımı da en
   üstteki çarpım gibi hedefin genişliğinde hesaplanır ve sarmaz. Hedefe
   yazılan bir `if`/`match` ifadesi, her kolunda hedefe atayan deyim
   biçimiyle her girdide aynı değeri verir.
2. ADR-0145 Karar 8'in işlenen listesinden "seçim" çıkar; geri kalanı
   (`as`, `+`/`-` işleneni, bit işlemi, karşılaştırma) aynen kalır:
   işlenen konumundaki Trit çarpımı kendi iN'inde sarar.
3. Takvim A: ADR-0119 İ3'ün geçiş uyarısı v0.1.24'te yayımlanır (#746);
   kural v0.2.0'da uygulanır.

v0.2.0 yayımlanana dek yürürlükteki kural ADR-0177'dir. ADR-0145 ve
ADR-0177'nin Statü satırları bu PR'da değişmez; K2'yi uygulayan PR
değiştirir ("Uygulama", 2. adım).

## Gerekçe

1. **Yazımdan bağımsızlık (ADR-0119 İ2.4).** Aynı niyetin iki yazımı
   (koşullu ifade ve koşullu atama) aynı çıkarımı vermelidir; bugün bu
   koşul iN::MIN köşesinde bozuk. #662 ve #667 aynı ayrışmanın iki
   yüzüydü: derleyicinin kendisi iki yolu iki ayrı kuralla yazıyordu.
2. **Tek kural daha az yanlış okunur.** "Kol hedefe yazılan bir
   atamadır" kuralı istisnasızdır; kullanıcı `if` ifadesini deyime
   çevirirken değeri yeniden düşünmez.
3. **Güvenli yön (İ3.2).** Yeni değer matematiksel değerdir (+128);
   bilgi kaybetmez.
4. **Ölçülen etki küçüktür.** Derlemde bu biçim yalnız bu kuralı sınayan
   üç test dosyasında var; kullanıcıya dönük derlemde (examples,
   templates, kitap) yok. Kullanıcı tasarımlarında yaygınlık bilinmiyor
   (tahmin: nadir; Trit çarpımı, iN::MIN ve geniş hedefin üçü birden
   gerekir).
5. **K4 değil, çünkü** tip değişikliği her Trit çarpımına dokunur ve
   bugün derlenen tasarımları reddeder; #668'in sorusu yalnız kolun
   kuralıdır.

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz; yeni bir yazım istenmez.
2. **Çıkarım (İ2):** tip denetimi değişmez; check kipi beklenen tipi
   bugün de her kola iter (`check_inner`, ADR-0177 "Gerekçe"). Yalnız
   üreticinin kol için ayrı yolu kalkar.
3. **Anlam değişikliği (İ3):** K2 var olan bir kuralın anlamını
   değiştirir; dört koşul:
   1. *Yaygın yanlış okuma:* #668, #662, #667 ve metamorfik testin
      `if-to-match` ilişkisi (#215) aynı beklentiyi gösterir: kol,
      hedefe yazılan atama gibi okunur. Kullanıcı derleminde ölçüm yok
      (tahmin; bakımcının yargısı, ADR-0119 "son karar").
   2. *Güvenli yön:* evet (sarma kalkar).
   3. *Maliyet görünür:* geçiş uyarısının yardım satırı çarpımın hedef
      genişliğinde hesaplanacağını söyler.
   4. *Önce geçiş uyarısı:* gerekir ("Uygulama", 1. adım).
4. **Niyet tahmini (İ4):** uygulanmaz.

## Uygulama

Üç PR, bu sırayla:

1. **Geçiş uyarısı (v0.1.24, #746; son hane, ADR-0119 İ3 istisnası).** Yeni bir
   W kodu (W2 ailesinin sıradaki boş numarası; numarası ve metni o PR'ın
   ADR'sinde, bu ADR'de değil): tip denetimi, geniş bir hedefe yazılan
   `if`/`match` ifadesinin kolu bir `Trit × iN` çarpımıysa (iN hedeften
   dar) kolun konumunda uyarır. İleti ne olduğunu (bu kol t = -1,
   x = iN::MIN'de sarar), neyin değişeceğini (0.2.0'da hedefe itilir,
   +2^(N-1)) ve ne yapılabileceğini söyler (ADR-0125): bugünkü değeri
   korumak için `(t * x) as iM`, yeni değeri bugünden almak için
   `t * (x as iM)` (M hedefin genişliği; ikisi de kuraldan bağımsız,
   §3.3). Makine önerisi verilirse gidiş-dönüş testinden geçer
   (ADR-0099). Uyarı reddetmez, SV değişmez. Derlemde çıkacağı yerler:
   yukarıdaki üç test dosyası (`//~` satırları ya da uyarı kabulü).
   **Sıra şartı:** uyarı 0.2 sınırından önce bir 0.1.x sürümünde
   çıkmazsa K2 v0.3.0'a kayar (ADR-0184: sınır geçilince main'den 0.1.x
   çıkmaz; uyarı o zaman 0.2.x'te yayımlanır).
2. **Kural (v0.2.0, sınırı geçen PR'lardan biri; 1. adım yayımlandıktan
   sonra).** `emit_arm_prec`'in
   Trit çarpımı kolu kalkar (kol `emit_assigned` ile yazılır); geçiş
   uyarısı kalkar. Testler: üç dosyanın beklenen değerleri 3968 → 128
   (her birinde yorumda bu ADR ve elle hesap), `if_arm_push_tests.rs`'in
   yorumu. Kırmızı önce: değerler değiştirilip eski ikiliyle düşmesi
   gösterilir. Fark testi: model `if`/`match` ifadesi üretmez (bugün
   üreteçte kol biçimi yok; `ast.rs`); kol biçimi eklenecekse
   `regress.rs`'e sınırın iki yanı (0x080, 0xF80'in kol karşılığı)
   elle hesaplanmış değerlerle. CHANGELOG'da "**Davranış
   değişikliği.**" maddesi ve sürüm notunun "Behavior changes" bölümü.
   K2'yi uygulayan PR, ADR-0145 ve ADR-0177'nin Statü'sünü "Kısmen
   yerini aldı: ADR-0187" yapar (ADR-0145: "— Karar 8'in 'seçim'
   maddesi", ADR-0177: "— Karar 2") ve bu ADR'ye iki `> Önceki karar:`
   satırını ekler (tutarlılık denetimi, kontrol 11).
3. **Metamorfik yeniden yazım (aynı ya da sonraki PR).** "Hedefe yazılan
   `if`/`match` ifadesi ↔ her kolda atama yapan `if`/`match` deyimi";
   kaynak cümle değiştirilmiş §3.7/§3.9 (spec yaması).

**Spec:** `docs/spec/` bu PR'da değişmez. K2'nin metni, ADR-0188'in
kararlarıyla birlikte tek bir yamadadır, bakımcının notlar klasöründe:
`v020/karar/patches/v020-ifade-kararlari.patch` (K2 için:
type-inference.md §3.3'ün Trit × iN paragrafı ve örnekleri, §3.7'ye
eşdeğerlik cümlesi, §5'in itme notu). Spec, kural PR'ından (2. adım)
önce uygulanır; o güne dek spec bugünkü kuralı (K1) yazar.

**İ3 geçiş uyarısı:** K2 için gerekir (1. adım, v0.1.24).

## Sınırlar

- Ölçüm tek bir hedef genişliğinde (i12) ve i8 çarpımla yapıldı; ADR-0177
  ve ADR-0145'in doğrulamaları başka biçimleri (generic Trit sabiti,
  register, `-v * w`) aynı kuralla sınar.
- Kullanıcı tasarımlarında bu kolun ne sıklıkta bulunduğu bilinmiyor
  (tahmin). Geçiş uyarısı yayımlandıktan sonra kullanıcı geri bildirimi
  bunu ölçer.
- #327 (tam kapsayan kollardan sonraki muhafızlı kol, ifade ve deyim
  biçimi farklı tanı alıyor) aynı "ifade biçimi deyim biçimini izler"
  ilkesine bağlanabilir; bu ADR onu karara bağlamaz.
