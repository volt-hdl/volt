# ADR-0178: Trit'in Tanınması Tip Denetiminden — `is_trit` Tabloyu Okur, Sözdizimsel Tanıma İzin Listesinde Kalır

> Statü: Önerildi
> İlgili: ADR-0145 (Trit aritmetiğinin genişliği tablodan; "Sınırlar"daki bilinen risk bu ADR'yle kapanır), ADR-0141 (`CheckedTypes` tablosu: üretici ifadenin Trit oluşunu da oradan okur), ADR-0137 (§1 ve §4: sözdizimsel tanıma ikinci kopyadır, çağıranı izin listesindedir), ADR-0136 (Aşama 2'nin bir adımı; sözdizimsel yol Aşama 3'te kalkar), ADR-0185 (sözdizimsel tanıma ad yoluna daralır; çarpım, eksi, `if` ve match iç hatadır)
> Issue: #467
> Tarih: 2026-12-14
> Etkilenen: `crates/volt-sv-emit/src/trit.rs` (`is_trit` tabloyu okur), `crates/volt-sv-emit/src/trit_shape.rs` (YENİ: `is_trit_by_shape`, eski sözdizimsel tanıma), `crates/volt-driver/tests/trit_from_table_tests.rs` (YENİ), `crates/volt-driver/tests/signal_class_callers_tests.rs` (`ALLOWED_TRIT_SHAPE`), `tests/ui/pass/467_trit_values_from_the_table.volt` (YENİ), `tests/real_bugs/467_trit_value_not_a_name.volt` (YENİ), `book/src/limitations.md` (#467 kalktı), `CHANGELOG.md`
> DOKUNULMADI: tip denetimi ve tablonun içeriği; tanı kodları ve iletileri; `docs/spec/`; Trit'in kodlaması (`volt_ast::trit_code`, #436); `let_width.rs`

## Sorun

SV üreticisi bir ifadenin Trit olup olmadığını biçiminden tanıyordu (`is_trit`, trit.rs): ad (Trit adları kümesi),
indeks, `-`, `*`, `if`/`match`; literal için tablo (#468). İki karar bu cevaba bağlıdır: çarpımın seçici olarak
yazılması (ADR-0062) ve Trit aritmetiğinin genişliğinin tablodan okunması (ADR-0145 Karar 1). Tanıyıcının
bilmediği biçimde ifade üreticinin kendi genişlik hesabına düşüyor (`int_range`), Trit iki bitlik tam sayı
sayılıyor ve #463'ün hatası geri geliyordu (ADR-0145 "Sınırlar").

Ölçüm (2026-12-14, 0.1.19, Verilator 5.054): `let q = -(E * x)`, `x : i8` = -128, `t` = ±1. `Trit * iN` bir
`iN`'dir ve sarar (type-inference.md §3.3, ADR-0145 Karar 8); `-(iN)` bir `i(N+1)`'dir (§3.4): doğrusu i9'da
+128. Aşağıdaki `E`'lerde tel 8 bit, çarpım `*`, değer -128 çıkıyordu (tanı yok):

- örnek çıkışı `c.t` (#467'nin bildiği biçim), onun dizi elemanı `c.ts[1]` ve struct alanı `c.w.t`;
- yerleşik primitifin çıkışı (`ShiftRegister<Trit, N>.data_out`, `SyncFifo<Trit, N>.rd_data`);
- dönüşümden dönen değer `t as Trit`;
- struct sabitinin alanı `KW.t`;
- bunlardan birini tutan tipsiz `let`, `comb`/`on` yereli, `if` kolu ve fn argümanı (`flip(c.t, x)`).

Tip denetimi doğru cevabı bilir ve tabloya yazar: `CheckedTypes` tipi olan her kök ifadeyi kaydeder ve tipi
Trit olanı işaretler (`insert_trit`, #468). Üretici bu işareti yalnız literal için okuyordu.

## Karar

1. **Bir ifadenin Trit oluşu tablodan okunur.** `is_trit(e)`: tablo `e`'yi tanıyorsa (kendisi, ya da fn açılımının
   kopyasıysa kökeni, ADR-0145 Karar 5) cevap tablonun Trit işaretidir. Seçici ile genişlik aynı cevaba bağlı kalır.
2. **Sözdizimsel tanıma yalnız tablonun tanımadığı düğüm için kalır** (`is_trit_by_shape`, trit_shape.rs):
   üreticinin kendi kurduğu kopyalar ve tablosuz üretim (`emit()`; birim testleri). Kuralın ikinci kopyasıdır
   (ADR-0137 §1): tek çağıranı `is_trit`'tir ve izin listesinde nedeniyle durur (`ALLOWED_TRIT_SHAPE`, ADR-0137
   §4). Ara temsille (ADR-0136 Aşama 3) kalkar. Alt ifadeler yine `is_trit`'e sorulur.
3. **İki cevap çelişirse tablo kazanır.** Tablo düğümü tanıyor ve Trit demiyorsa ifade Trit değildir.
4. **`let_width.rs` değişmez.** `is_trit_arith` aynı `is_trit`'i sorar; tablonun Trit dediği aritmetik
   `checked_trit_range`'e gider, tablo genişlik vermezse E2005 (ADR-0145 Karar 3; yeni kod yok).
5. **Tabloya yeni alan eklenmez.** Gereken kayıt (#468'in Trit işareti) vardır. Değer kümesinin kalıcı yeri ara
   temsildir (ADR-0139, ADR-0136 §3).

## Seçenekler

| | Seçenek | Artı | Eksi |
|---|---|---|---|
| A | `is_trit` tabloyu okur, sözdizim yalnız tabloda olmayan düğümde (**seçilen**) | Ölçülen bütün biçimleri kapatır; tabloya alan eklenmez; ADR-0145'in yolu | Sözdizimsel yol küçülerek kalır |
| B | Sözdizimsel tanıma tümüyle kalkar; tabloda olmayan düğümde E2005 | Tek kaynak | Tablosuz üretim yolu ve üreticinin kopyaları için köken kaydı gerekir; ara temsilin işini AST kopyalarında yeniden yapar |
| C | Biçim biçim ekleme (`Field`, `Cast` kolları) | En küçük | Kuralın ikinci kopyası büyür (ADR-0137 §1); bir sonraki biçim yine kaçar: #463 ve #467 böyle oluştu |
| D | Ara temsili beklemek, biçimleri Known bugs'a yazmak | Kod riski yok | Ölçülmüş sessiz yanlış açık kalır |

## Doğrulama

- **Sayım (kod yazılmadan önce, geçici ölçüm kodu; depoda değil).** Derlemin 614 girdisi ve 60 ölçüm tasarımı
  üretildi, `is_trit`'e sorulan her ifadede sözdizimsel cevap tabloyla karşılaştırıldı (8 328 soru):
  sözdizimi Trit deyip tablonun demediği ifade **0** (Karar 3 bugünkü hiçbir tasarımı değiştirmez); tablonun
  Trit deyip sözdiziminin demediği 294 soru, hepsi ölçüm tasarımlarında, yukarıdaki biçimlerde; tablonun
  tanımadığı düğüm 2 (ikisi de Trit değil).
- **Değer.** `crates/volt-driver/tests/trit_from_table_tests.rs` ve `tests/real_bugs/467_trit_value_not_a_name.volt`:
  on bir biçim ve denetim, elle hesaplanmış değerlerle Verilator'da. Düzeltmeden önce x = -128'li iki test düşer
  (384 okunur, beklenen 128), sonra beşi de geçer.
- **Derlem.** Düzeltmeden önceki ve sonraki ikili derlemin bütün girdilerinde karşılaştırılır; fark yalnız yeni
  eklenen iki dosyada beklenir (derlemde bu biçimleri taşıyan başka tasarım yoktu).

## Davranış değişikliği

Ölçülen biçimlerde üretilen SV değişir: tel 8 yerine 9 bit, çarpım `*` yerine seçici. Değer yalnız `x = iN::MIN`'de
değişir (yanlıştan doğruya). Sessiz yanlış düzeltmesidir (ADR-0100). Tanı, yazım, seçenek eklenmez.

## Sınırlar

- Sözdizimsel yol tablonun tanımadığı düğümler için kalır (Karar 2); ara temsile kadar.
- `trit_sum_sig` `Trit ± Trit`'in 3 bitini hâlâ kendisi yazar (işlenenlerin Trit oluşunu tablodan sorar);
  `TRIT_UNLINKED`'de durur.
- Genişlik gölgesi (ADR-0136 Aşama 1) fn açılımının kopyalarını karşılaştırmaz (#702); `flip(c.t, x)` biçimini
  bu ADR'nin Verilator testi tutar.
- #484 (takma adla bildirilen generic Trit parametresi) bu ADR'nin konusu değildir: orada tip denetimi literale
  Trit demiyordu (ADR-0176 düzeltti); tablo doğru olunca bu okuma onu da taşır.
