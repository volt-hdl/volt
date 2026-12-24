# ADR-0195: LibAFL Kalıcı Gece İşi Olur — Her Gece Fuzz, Haftada Bir Karşılaştırma

> Statü: Uygulandı — 2026-12-24
> Önceki karar: ADR-0168 — denemenin kendisi (süre, karar 8-11); ADR-0168 karar 11'e göre
> İlgili: ADR-0168 (deneme: karar 9'un ölçütleri burada uygulanır; bu ADR onaylanınca uygulama PR'ı ADR-0168'in durumunu karar 11'e göre günceller), ADR-0143 (başarısızlıkta kapalı kuralları aynen), ADR-0123 (gecelik saatler), ADR-0194 (kalite hattının planı: yeni fuzz hedefi ve gece bütçesi)
> Issue: #457
> Tarih: 2026-12-22
> Etkilenen: bu PR'da yalnız `docs/adr/`. Uygulama PR'ında: `.github/workflows/fuzz-libafl-nightly.yml`, `scripts/ci/fuzz_health.py`, `.github/workflows/README.md`, `docs/adr/ADR-0168-libafl-denemesi.md` (durum satırı)

## Sorun

ADR-0168'in denemesi yedi geçerli geceyi 2026-12-14'te doldurdu; karar 8'in
istediği tablo ve karar yazılmadı. İş 2026-12-31'den sonra (`TRIAL_END`)
fuzz etmeden kırmızı olur. Karar 9'un cevabı ve kalıcı işin biçimi gerekir.

## Ölçüm

Deneme birleştirmeden sonraki ilk zamanlanmış geceyle başlar; geçerli gece,
karşılaştırma adımı ("Engine comparison") yeşil biten gecedir (karar 8).
Elle başlatılan 47921437662 (C − N = 84) bu yüzden sayılmaz. `C`: LibAFL'ın
derleminin libFuzzer'ınkine ve tohumlara eklediği kenar; `N`: gürültü.

| # | Koşu | Başlangıç (UTC) | dk | LibAFL exec/s | libFuzzer exec/s | C | N | C − N |
|---|---|---|---|---|---|---|---|---|
| 1 | 48002619110 | 12-08 | 73 | 346 | 212 | 180 | 24 | 156 |
| 2 | 48226434931 | 12-09 | 78 | 185 | 186 | 183 | 25 | 158 |
| 3 | 48504208715 | 12-10 | 76 | 319 | 135 | 197 | 34 | 163 |
| 4 | 48757500642 | 12-11 | 85 | 280 | 129 | 184 | 49 | 135 |
| 5 | 48961797394 | 12-12 | 94 | 180 | 126 | 199 | 25 | 174 |
| 6 | 49084707923 | 12-13 | 76 | 404 | 141 | 201 | 40 | 161 |
| 7 | 49246148711 | 12-14 | 78 | 423 | 178 | 207 | 29 | **178** |

Pencerenin dışındaki geceler (bilgi):

| Koşu | Başlangıç (UTC) | dk | LibAFL exec/s | libFuzzer exec/s | C − N |
|---|---|---|---|---|---|
| 49566521216 | 12-15 | 77 | 159 | 121 | 177 |
| 49758480682 | 12-16 | 97 | 157 | 131 | 207 |
| 49946317490 | 12-17 | 85 | 182 | 132 | 186 |
| 50177707805 | 12-17 22:54 | 88 | 89 | 131 | 142 |
| 50405618622 | 12-18 | 92 | 269 | 116 | 158 |
| 50547202205 | 12-19 | 95 | 417 | 126 | 183 |
| 50689314705 | 12-20 | 80 | 426 | 163 | 234 |
| 50946572593 | 12-22 | 63 | — | 138 | 237 (geçerli değil: karşılaştırma adımı kırmızı) |

Karar 9'un ölçütleri, yedi geçerli gecede:

| Ölçüt | Sonuç |
|---|---|
| 1. Hata: yeni bir kök neden | Yedi gecede yok |
| 2. Kapsam: yedinci gecede C − N ≥ 100, son üç gecede ≥ 50 | **Sağlandı:** 178; 174, 161, 178 |
| Kaldırma: LibAFL kaynaklı kırmızı gece ikiyi aşar | Sıfır |

Pencerenin dışındaki kanıt: 50946572593 `crates/volt-syntax/src/parser/mmio.rs:760`'taki
`base + offset` taşmasını buldu (#759, sessiz yanlış). Aynı girdi, aynı
commit'in (152bb3bb) libFuzzer ikilisinde de aynı satırda panikler
(Docker, çıkış 77): libFuzzer'ın denetimi yeterlidir, girdiye
ulaşamamıştır. 2026-12-07'den beri libFuzzer'ın 27 gece koşusunda ve PR
işinin 195 koşusunda crash 0'dır.

**Süre.** Bir gece 63-97 dakikadır; yedi geçerli gecenin biri (94) ADR-0168
karar 10'un 90 dakikalık eşiğini aşar. Dağılım (49246148711, 50405618622,
50547202205, 50689314705):

| Adım | dk |
|---|---|
| Araçlar ve derleme | 4-5 |
| LibAFL derleminin küçültülmesi | 6-8 |
| Fuzz | 30 |
| LibAFL derleminin yeniden oynatılması | 6-7 |
| libFuzzer derleminin yeniden oynatılması ve iki birleştirme (yalnız karşılaştırma) | **31-45** |

## Karar

**Bakımcı 2026-12-22'de kabul etti (#457).**

1. **LibAFL kalır** (ADR-0168 karar 9, ölçüt 2). libFuzzer'ın gece işi ve
   PR işi değişmez; libFuzzer'ın yerine geçmesi bu kararda yoktur.
2. **Saat ve bütçe aynı:** her gün 19:23 UTC, 1800 s fuzz.
3. **Karşılaştırma haftada bir:** libFuzzer derleminin yeniden oynatılması,
   birleştirmeler ve "Engine comparison" yalnız pazartesi gecesinde ve elle
   başlatmada koşar. Öteki geceler ~45-50 dk sürer (tahmin: yukarıdaki
   adımların toplamı). Haftalık toplam 7 × 80 ≈ 560
   dakikadan 6 × 48 + 80 ≈ 370 dakikaya iner (tahmin).
4. **Kapı değil:** iş zorunlu denetim olmaz. Kuralları ADR-0143'ünkilerdir
   (başarısızlıkta kapalı, `corpus_ok` ile kayıt).
5. **Kırmızı gece görünür olur:** `scripts/ci/nightly_issue.py`'ye
   `fuzz-libafl` türü eklenir; kırmızı gece başlığı sabit bir issue açar ya
   da açık olanına yazar (fark testi ve metamorfik gecelerdeki düzen).
   #759'u bulan gece bugün yalnız kırmızı bir koşuydu.
6. **`TRIAL_END` kalkar.** Uygulama PR'ı "Trial window" adımını siler ve
   ADR-0168'in durumunu günceller. PR 2026-12-31'den önce birleşmelidir:
   sonrasında iş her gece fuzz etmeden kırmızı olur; derlem önbelleği de
   kullanılmadığında yedi günde düşer (ADR-0168 karar 11).
7. **Çıkış ölçütü.** Art arda dört haftalık karşılaştırmada C − N < 50 ise ve
   bu sürede LibAFL yeni bir hata bulmadıysa iş kaldırılır. Denemenin
   unutulmaması için olan `TRIAL_END`'in yerini bu ölçüt alır; haftalık
   adım değeri iş özetine yazar.
8. **Hedef:** iş `parse_never_panics` ile sürer. ADR-0194'ün yeni hedefi
   önce libFuzzer'da koşar; LibAFL'ın hangi hedefi koşacağı o hedefin ilk
   haftalık ölçümünden sonra seçilir.

## Seçenekler

| | Seçenek | Yarar | Bedel |
|---|---|---|---|
| **a** | **Kalır, karşılaştırma haftalık (öneri)** | Kapsam farkı ve ikinci motor kalır | Gecede ~48 dk (tahmin) |
| b | Kalır, iş olduğu gibi | Değişiklik yalnız `TRIAL_END` | Gecede 63-97 dk; yarısı ölçüm |
| c | Kaldırılır | Gecede ~80 dk boşalır | Karar 9'un kendi ölçütüne aykırı; #759'u bulan motor gider |
| d | LibAFL'ın derlemi libFuzzer'ın gecesine de verilir | libFuzzer 142-237 kenarı hazır alır (tahmin) | İki zincir bağlanır, C ölçüsü anlamını yitirir; ayrı bir karar |

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz; dilin bir yazımı değişmez.
2. **Çıkarım (İ2):** uygulanmaz.
3. **Anlam değişikliği (İ3):** yok; yalnız CI.
4. **Niyet tahmini (İ4):** uygulanmaz.
5. **Metamorfik yeniden yazım:** uygulanmaz.

## Uygulama

Tek PR: "Trial window" adımının silinmesi, haftalık koşul, `nightly_issue.py`
türü ve öz-testi, iş akışı README'si, ADR-0168'in durumu. Doğrulama:
`fuzz_health.py --self-test`, `nightly_issue.py --self-test` ve elle
başlatılan bir koşunun logu.

## Sınırlar

- Hata ölçütü yedi gecede sağlanmadı; karar kapsam ölçütüne dayanır. #759
  ek kanıttır, ölçütün kendisi değil.
- `C − N` libFuzzer ikilisinin ayrıştırıcıdaki kenar sayısıdır; bulunan
  kenarların hataya dönüşme oranını söylemez.
- LibAFL'ın exec/s'si geceden geceye 89-426 arasında oynar; nedeni ölçülmedi.
