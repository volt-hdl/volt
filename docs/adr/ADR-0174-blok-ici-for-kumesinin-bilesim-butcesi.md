# ADR-0174: Blok İçi İç İçe `for` Kümesinin Bileşim Bütçesi 65 535'tir — Bütçeyi Aşan Küme E2027 Alır, Hiçbir İç Döngü Değersiz Denetlenmez

> Statü: Uygulandı — 2026-12-11
> İlgili: ADR-0172 (§6: bütçeyi aşacak iç döngü değersiz denetleniyordu; bu ADR kümeyi reddeder, ADR-0172'nin Sınırlar'ındaki "Denetim bütçesi" ve "Literal aritmetiğinin taraması" maddelerini kapatır), ADR-0056 (modül seviyesi açılımın u16 `Span.ctx` bütçesi), ADR-0041 (blok içi `for`'u üretici açar; döngü başına 4096), ADR-0100 (sessiz yanlış düzeltmesi son hanede; önce kabul edilen girdiyi reddedebilir), ADR-0125 (iletinin biçimi), ADR-0070 (check, build ve LSP aynı tanıyı verir)
> Issue: #643, #645
> Tarih: 2026-12-11 (bakımcının kararı 2026-12-11)
> Etkilenen: `crates/volt-hir/src/typeck/block_for.rs` (ön sayım, ret, E2027), `crates/volt-hir/src/typeck/stmt.rs` (`check_for`: kümenin başı), `crates/volt-hir/src/typeck/mod.rs` (`in_nest`, `rejected_nest`), `crates/volt-hir/src/typeck/literal_fold.rs` (reddedilen kümede gezme yok), `crates/volt-diagnostics/src/explain/{en,tr}.rs` (E2027 açıklaması)
> DOKUNULMADI: derlenen tasarımların üretilen SV'si, SVA, SDC, XDC, sürücüleri; tanı kodları (E2027 var olan koddur); döngü başına 4096 sınırı ve iletisi; modül seviyesi açılımın bütçeleri ve iletileri; bütçenin içindeki kümelerin tanıları

## Sorun

`comb` ve `on` içindeki `for`'un gövdesi döngü değişkeninin her değeri
için denetlenir (ADR-0172). İç içe döngülerde bu denetim çarpım kadar
yapılır; ADR-0172 §6 çarpımı 65 535 ile sınırladı ve bu sayıyı aşacak iç
döngüyü bir kez, değişkeni değersiz denetledi. Değersiz denetlenen
döngüde değeri okuyan kurallar (E2006, E2024, W2013, E2010) çalışmaz;
üretici ise kümeyi çarpım sınırı olmadan açar. Sonuç (#643): 4096 × 16
bir kümede `r[j - 1]` tanı almadan `r[-1]` olarak SV'ye yazılıyordu, oysa
aynı gövde 255 × 256'da E2006 alır.

Değersiz denetlenen değişken literal aritmetiğinde aralığıyla taranır:
`for_each_assignment` ifadedeki değersiz değişkenlerin her bileşimini
dener. Üç iç içe 4096'lık döngüde `x >> (i - j - k)` 2³⁶ bileşim demektir
ve `volt check` dakikalarca sürer (#645). Taramaya bir sınır koymak
sessiz bir sınır olurdu (#152).

## Karar

Bakımcının kararı (2026-12-11): bütçe kümeye göredir (bugünkü
`MAX_BLOCK_CHECKS` anlamı: bir dış döngünün içindeki iç içe döngülerin
çarpımı), birim başına toplam değildir. Önce derlenen tasarımları
reddedebilir (ADR-0100); CHANGELOG'da Davranış değişikliği olarak yazılır.

### 1. Küme ve bileşim sayısı

Küme, deyim düzeyinde iç içe döngülerdir: yineleme sayısı bilinen bir
döngü ve gövdesindeki (`if` dalları ve `match` kolları dahil; ifade kolu
blok taşımaz, E0001) bütün döngüler. Kümenin bileşim sayısı dıştan içe
her yoldaki yineleme sayılarının çarpımıdır ve en çok 65 535'tir
(`MAX_BLOCK_CHECKS = u16::MAX`, modül seviyesi açılımın derleme birimi
başına `Span.ctx` bütçesi). Bütçe kümeye göredir: kardeş kümeler ve
aynı kümedeki kardeş döngüler ayrı yollardır, toplanmaz.

İç döngünün sınırı dış döngünün değerine bağlı olabilir (`0..(300 * i)`):
çarpım dış değer bağlıyken, gövdenin denetimindeki aynı hesapla
(`for_bounds`) bulunur.

Yineleme sayısı bilinen her döngü çarpıma girer: değerlerle denetlenen
(en çok 4096) ve 4096'yı aşan. 4096'yı aşan döngü üreticiden döngü başına
E2027 alır ve tip denetiminde değersiz denetlenir; çarpıma girmezse
5000 × 5000 × 5000 bir küme literal aritmetiğinde #645'teki gibi
taranırdı. Boş döngü ve sınırı sabit olmayan döngü (E2021) çarpıma
girmez: gövdesi bir kez denetlenir, içinde başlayan küme kendi başından
sayılır.

Küme en az iki döngüdür. Tek başına 65 535'i aşan döngü 4096'yı da aşar
ve üreticinin döngü başına E2027'sini bugünkü metniyle alır; tip
denetimi ona ikinci bir E2027 vermez.

### 2. Tanı

Bütçeyi aşan küme E2027 alır (yeni kod yok). Tanı kümede bir kez verilir,
bütçeyi aşan döngünün başlığında (`j in 0..16`): modül seviyesinin
E2027'leri (döngü başına sınır, `Span.ctx` bütçesi, AST düğüm bütçesi) de
sınırın aşıldığı döngüde verilir. İleti kümenin o yoldaki döngülerini ve
bileşim sayısını adlandırır; en dış döngünün konumu iletideki ilk addır.

```
error[E2027]: the nested loops 'for i', 'for j' unroll 65536 combinations, the limit is 65535
   ┌─ tests/real_bugs/643_block_for_nest_over_budget.volt:19:17
   │
19 │             for j in 0..16 { a = x >> (j - 1) }
   │                 ^^^^^^^^^^ too many combinations
   │
   = reason: the body of a 'for' inside 'comb' or 'on' is checked once for each combination of loop values, up to the unrolling budget of a module-level 'for'
   = help: narrow the ranges, split the loop into smaller loops, or split the design into smaller modules
   = for more: volt explain E2027
```

Biçim ADR-0125'in üç parçasıdır: ne oldu (ileti), neden (not), ne
yapılabilir (help). Help'in parçaları modül seviyesi E2027'lerinin
yardımlarından gelir ("narrow the ranges", "split the design into
smaller modules"); "split the loop into smaller loops" dış döngüyü
bölmektir (`0..2048` ve `2048..4096`, aynı gövde, aynı anlam). Makine
önerisi yoktur: hangi döngünün nasıl bölüneceği tasarımcının kararıdır.

### 3. Ön sayım ve reddedilen kümenin gövdesi

Kümenin başı, gövdeyi denetlemeden önce kümeyi sayar: iç döngülere iner,
değerlerle denetlenecek döngünün değerini bağlar ve bütçeyi ilk aşan
döngüde durur. Sayımın tanıları atılır (denetim onları yeniden verir);
iş en çok bütçe kadar döngü girişidir. Bütçenin içindeki kümenin
denetimi değişmez.

Reddedilen kümenin gövdesi bir kez, değişkenleri değersiz, yalnız
sürücü kayıtları için denetlenir ve tanıları atılır: gövdenin sürdüğü
çıkış ve dizi elemanları sürülmüş sayılır, E4002 ya da E4012 kaskadı
çıkmaz. İç döngüler yineleme başına denetlenmez; literal aritmetiği
bileşim gezmez (`for_each_assignment` reddedilen kümede değersiz
değişkenli ifadeyi atlar). Küme dışındaki tanılar kalır. Tip
denetiminde hata olduğundan üretici çalışmaz: küme SV'ye inmez.

### 4. Modül seviyesiyle tutarlılık

Modül seviyesi `for` ayrıştırıcıda açılır ve iki bütçesi vardır: derleme
birimi başına 65 535 `Span.ctx` ve 262 144 AST düğümü
(`MAX_EXPANSION_NODES`). Blok içi küme modül seviyesinin `Span.ctx`
bütçesini kendi sınırı olarak alır, ama küme başına; derleme birimine
toplanmaz. Ölçümde (aşağıda) modül seviyesinde her kümede AST düğüm
bütçesi `Span.ctx` bütçesinden önce devreye girer: 255 × 256 de modül
seviyesinde E2027 alır. Blok içi üreticinin döngü başına 4096 dışında
bir sınırı yoktur. Bu, bakımcının küme başına bütçesiyle çelişmez: blok
içi kümenin gövdesi bir kez yazılır, modül seviyesinin her yinelemesi ise
kendi düğümlerini taşır.

### 5. #645

#645'in örneği (üç iç içe `0..4096`, `x >> (i - j - k)`) 2³⁶ bileşimdir;
ön sayım ikinci döngüde (4096 × 4096) durur ve E2027 verir, literal
aritmetiği bileşim gezmez. Bütçenin içindeki en kötü durum 65 535
bileşimdir: literal aritmetiği her ifade için en çok 65 535 değerlendirme
yapar, değersiz değişken kalmadığından tarama da bütçeyle sınırlıdır.
literal_fold'a yeni bir sınır konmadı.

## Ölçüm

Ölçüm Windows'ta, release ikilileri, `main` f289ed10 ve bu dal; `volt
check --format json --max-diagnostics=0`, tek çalıştırma. Gövdeler:
`idx` `a = r[j - 1]` (ya da `r[j] <= r[j - 1]`), `shr` `x >> (j - 1)`,
`sel` `x[i + j]`, `shr2`/`shr645` `x >> (i - j - k)`.

| Küme | main (comb ve on) | dal (comb ve on) | modül seviyesi (main = dal) |
|---|---|---|---|
| 4096 × 16 | tanı yok, ~0,1 s; SV 65 561 / 65 566 satır | E2027, ~0,012 s, SV yok | E2027 (AST düğüm bütçesi), ~0,25 s |
| 256 × 256 | tanı yok, ~0,1 s; SV üretilir | E2027, ~0,012 s | E2027, ~0,25 s |
| 16 × 16 × 256 | tanı yok, ~0,1 s; SV üretilir | E2027, ~0,013 s | E2027, ~0,25 s |
| 255 × 256 | E2006 (1, `sel` 478), E2024 (1, `shr2` 256) + W2013; 0,06–0,23 s | aynı tanılar, aynı süre | E2027, ~0,25 s |
| 4096 × 4096 × 4096 | 130 s'de bitmedi | E2027, ~0,012 s | E2027, ~0,25 s |
| 16 × 5000, 5000 × 5000, 5000³ | E2027 (üretici, döngü başına) | E2027 (küme) | — |

#645 ve bütçenin altındaki en kötü durum (`volt check`, medyan; 4096³ beş,
65 280 üç çalıştırma):

| Girdi | main release | dal release | main debug | dal debug |
|---|---|---|---|---|
| 4096³, `y = x >> (i - j - k)` (#645) | 130 s'de bitmedi | 0,010 s, E2027 | — | 0,013 s, E2027 |
| 4096³, `y = i + j + k` | 60 s'de bitmedi | 0,010 s, E2027 | — | 0,013 s, E2027 |
| 4096³, `y = i + j + k`, modülde başka bir tip hatası (üretici çalışmaz) | 60 s'de bitmedi | 0,013 s | — | — |
| 4096³, `y = x >> (i - j - k)`, modülde başka bir tip hatası | 0,029 s | 0,011 s | — | — |
| 256³, `y = x >> (i - j - k)` | 29,4 s; SV 16 777 235 satır | 0,011 s, E2027 | — | — |
| 16 × 16 × 255, on sabit aritmetik ifadesi (bütçenin altı) | 1,23 s | 1,20 s | 11,0 s | 11,7 s |
| aynısı, modülde başka bir tip hatası (üretici çalışmaz) | — | 0,52 s | 5,9 s | 6,1 s |

#645'in iki kaynağı vardır. Sorudaki `x >> (i - j - k)`'nin tip
denetimi main'de de kısadır (tip hatası üreticiyi durdurunca 0,029 s):
`volt check`'i asan, kümeyi 2³⁶ deyime açan üreticidir (`volt check`
üreticiyi çalıştırır, ADR-0070). Literal aritmetiğinin taraması ise
gövdedeki ifadenin kendisi literal olduğunda (`y = i + j + k`) tip
denetiminde asar. Dalda ikisi de E2027 alır ve tip hatası üreticiyi
durdurur.

Bütçenin altındaki en kötü durum main'de ve dalda aynı süreyi alır
(release 1,2 s); dalın eklentisi ön sayımdır (debug 0,4 s). Debug
ikilisinde süre 10 s'yi aşar, main'de de: tip denetimi (yineleme başına
denetim, ADR-0172) ve üretici yaklaşık yarı yarıya paylaşır.

Çıktı karşılaştırması (main f289ed10 ve dalın release ikilileri; `volt
check --format json`, süre alanı dışında, ve `volt build --single-file
--emit=sva,sdc,xdc,rust,c,regmap`; `examples`, `templates`, `demo`,
`tests/ui`, `tests/fixtures`, `tests/real_bugs` ve kitabın `volt`
blokları, 1048 girdi): 1042 girdinin tanıları, çıkış kodları ve bütün
çıktıları bayt bayt aynıdır. Farklı altı girdi bu değişikliğin yeni test
dosyaları (main'de tanısız derlenen ya da 120 s'de bitmeyen, dalda E2027)
ve `tests/real_bugs/152`'dir (41³: 122 E2010 yerine bir E2027).

## İlke denetimi

- **Yeni kod, sözdizimi, seçenek yok (ADR-0100).** E2027 var olan
  koddur; açma bütçesini aşan yapının kodudur.
- **Sessiz yanlış düzeltmesi önce kabul edileni reddeder (ADR-0100):**
  son hane. 65 535'i aşan blok içi kümeler önce derleniyordu.
- **Sessiz sınır yok (#152).** Bütçe bir tanıdır; literal aritmetiğinin
  taramasına sınır konmadı.
- **Kullanıcı metninde ADR numarası ve spec yolu yok (ADR-0099).**
- **check, build ve LSP aynı tanıyı verir (ADR-0070).** Tanı tip
  denetiminden gelir; üçü de aynı aşamayı çalıştırır.

## Doğrulama

- `crates/volt-hir/src/typeck/block_for.rs` birim testleri: 65 535 ve
  65 536, iletinin döngüleri ve konumu, kümeye göre bütçe, dış değere
  bağlı iç sınır, `if`/`match` kollarındaki döngüler, 4096'yı aşan ve
  sınırı sabit olmayan döngü, tek döngü, reddedilen kümenin sürücüleri,
  küme dışındaki tanılar.
- `crates/volt-hir/src/typeck/literal_fold.rs`: #645 kümesi bir bileşim
  değerlendirmeden E2027 alır (değerlendirme sayacı 0); bütçenin altında
  65 280 bileşim tam değerlendirilir; iki değersiz değişkenin gezme sırası.
- `crates/volt-driver/tests/block_for_iteration_tests.rs`: `tests/ui/fail`
  ve `tests/ui/pass` dosyaları, iki dilde ileti, `build`'in aynı tanısı ve
  SV yazmaması, reddedilen kümenin elemanları.
- `crates/volt-lsp/tests/lsp.rs`: editörde tek E2027.
- `tests/real_bugs/643_block_for_nest_over_budget.volt`.

## Sınırlar

- **Bütçe küme başınadır.** Bir derleme biriminde birçok küme, her biri
  65 535'e kadar denetlenir; birimin toplam denetim işi sınırlanmaz
  (bakımcının kararı).
- **Bütçenin altındaki küme.** 65 535 bileşimli bir kümenin denetimi ve
  açılımı bugünkü süresini alır (on ifadeli 65 280 bileşim release 1,2 s,
  debug 11 s; main'de de). Bu ADR süreyi değil, bileşim sayısını sınırlar.
- **Değersiz değişkenin taraması.** 4096'yı aşan tek bir döngünün
  değişkeni literal aritmetiğinde aralığıyla taranır (en çok aralık
  kadar); iki değersiz değişken artık bir ifadede birlikte gezilmez.

## Reddedilenler

- **Birim başına toplam bütçe.** Bakımcı reddetti: birbirinden bağımsız
  kümeler birbirinin bütçesini tüketirdi.
- **Tanıyı en dış döngüde vermek.** Modül seviyesinin E2027'leri sınırın
  aşıldığı döngüde verilir; iletideki döngü listesi en dış döngüyü zaten
  adlandırır.
- **literal_fold'un taramasına sınır.** Sınırı aşan ifade tanısız
  kalırdı (#152).
- **4096'yı aşan döngüyü çarpıma katmamak.** 5000 × 5000 × 5000 bir küme
  literal aritmetiğinde #645'teki gibi taranırdı.
