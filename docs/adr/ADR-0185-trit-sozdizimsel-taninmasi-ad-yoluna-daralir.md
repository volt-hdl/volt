# ADR-0185: Trit'in Sözdizimsel Tanınması Ad Yoluna Daralır — Ulaşılamayan Biçimler İç Hatadır

> Statü: Önerildi
> İlgili: ADR-0178 (Karar 2'nin sözdizimsel tanıması yalnız tablonun tanımadığı ad yolunda kalır; çarpım, eksi, `if` ve match kolları kalkar)
> Issue: #467
> Tarih: 2026-12-19 (bakımcı kararı 2026-12-19: ulaşılamayan kollar kalkar, kaldırılan biçimler iç hataya düşer, fonksiyonun tümden kalkması ara temsil PR'ına kalır)
> Etkilenen: `crates/volt-sv-emit/src/trit_shape.rs` (`is_trit_by_shape`), `crates/volt-sv-emit/src/trit.rs` (belge), `crates/volt-sv-emit/tests/trit_emit_tests.rs` (iki YENİ test), `crates/volt-sv-emit/tests/typed/mod.rs` (`defense::emit_with_empty_table`), `crates/volt-driver/tests/signal_class_callers_tests.rs` (`ALLOWED_TRIT_SHAPE` ve `Unlinked` gerekçesi)
> DOKUNULMADI: üretilen SV, SVA, SDC, XDC, Rust, C ve register haritası; tanılar ve metinleri; tip denetimi ve tablonun içeriği; `docs/spec/`; ADR-0178'in karar metni

## Sorun

ADR-0178 üreticinin bir ifadenin Trit oluşunu tip denetiminin
tablosundan okumasını kararlaştırdı. Tablonun tanımadığı düğüm için eski
sözdizimsel tanıma (`is_trit_by_shape`) izin listesinde kaldı. O gün
tablonun tanımadığı düğümler iki yerden geliyordu: üreticinin kendi
kurduğu kopyalar ve tablosuz üretim (`emit`, `emit_full`,
`emit_full_opts`). Bu girişler yalnız volt-sv-emit'in kendi testlerinde
kullanılıyordu ve bu ADR'nin PR'ında kalktı: testler tip denetiminden
geçen bir yardımcıya taşındı, üretici artık her yolda tabloyla koşar
(ADR-0141 Karar 5'in "varsayılan yok" kuralı her yolda geçerli olur).

Tablosuz üretim kalkınca fonksiyonun kollarından hangisinin hâlâ
ulaşılabilir olduğu sorusu doğdu. Ulaşılamayan bir kol iki zarar verir.
Birincisi, mutantları hiçbir testle öldürülemez. İkincisi, bir gün bir
düğüm o kola yine gelirse, tahmini sessizce iş görür; #463 ve #467'nin
kökü de böyle bir tahmindi.

## Ölçüm

`is_trit_by_shape`'e geçici bir sayaç kondu ve sürücünün yolu
(`volt check`, `volt build --emit=sva`) bu derlemin 745 girdisinde koşuldu:
`tests/`, `examples/`, kitabın ve demonun Volt dosyaları. Fonksiyona
yalnız bir girdi ulaştı: `tests/ui/pass/113_fn_nested_call.volt`. O girdi
yalnız ad yolu kolunu çalıştırıyor: iç içe fn çağrısında global sabit `K`.

Çarpım, eksi, `if` ve match kollarına ulaşmak için hedefli adaylar da
denendi; hiçbiri ulaşmadı:

- iç içe fn argümanında Trit çarpımı (`id(t * 1)`, `id(1 * t)`,
  `id(id(...))`, `inc(t) * 1`);
- `on` ve `comb` blokları, blok yerelleri, `for` döngüleri;
- kontratlar (SVA kipinde) ve `prev(a * 1)`;
- generic modülde `const S : Trit` parametresi.

Ön ucun reddettiği girdiler de bu kollara ulaşmadı. Bunlar 28 hedefli
Trit girdisidir: E1001, E1003, E1009, E2001, E2003, E2011, E4001 ve
E4013 tanılı adaylar; aralarında tanımsız ad, aynı adlı iki öğe, fazla
argüman ve özyineleme de var. Göçün savunma testleri de (ön ucun
reddettiği girdi, gerçek tabloyla üretim) iç hataya düşmez. Tip
denetimi gezdiği her ifadeye, hatalı olana da (`Ty::Error`) bir değer
yazar.

## Neden ulaşılamaz

1. **fn açılımının kopyaları kökenini taşır.** Açılım
   (`inline/expand.rs`) her kopyanın kökenini `InlineNotes::origins`'e
   yazar: `inst` gövdedeki düğümü, `clone_of_name` parametre ve `let`
   adını, `clone_tree` şablonun kökenini. `is_trit` tablo cevap vermezse
   kökenin kaydını okur (`checked_trit`). Kopyalanan çarpım, eksi, `if`
   ve match bu yoldan cevaplanır. Tek istisna, gövdedeki global ad
   yoludur. `inst` onu kökensiz kopyalar ve `global_paths`'e yazar
   (ADR-0081 hijyeni: çağıranın aynı adlı yereli onu yakalamaz). Ad yolu
   kolunun ulaşılabilir kalmasının nedeni budur.
2. **struct indirgemesi bu biçimleri kurmaz.** İndirgeme yalnız şu
   düğümleri kurar: eşitlik ve eşitsizlik yeniden yazımları, primitif
   girişlerinin `Cast` sarmalayıcısı (`prim.rs`'in `pack_inputs`'u) ve
   primitif veri okumasının ham kopyası.
3. **generic örnekleme ayrıştırıcıdadır.** Örneklenmiş gövdeler
   (`volt-syntax/src/parser/mono`) tip denetiminden önce kurulur; tablo
   onları kendi düğümleri olarak tanır.

## Karar

1. **Ad yolu kolu kalır.** `Path` ve `Index` düğümünün Trit oluşu
   bildirimden okunur: sabitin tipi, modülün Trit adları, süreç yereli.
   Bu kol tablolu bir testle sınanır:
   `trit_emit_tests::a_constant_copied_into_a_function_keeps_its_declared_type`.
   Testte global sabit `K`, iç içe fn çağrısıyla iki kez kopyalanır. `K`
   Trit ise çarpım seçiciyle (ADR-0062), `i8` ise düz `*` ile yazılır.
   Kolun bugünkü iki mutantını (`-> true`, `-> false`) bu test öldürür;
   bu, atılabilir bir worktree'de elle denendi.
2. **Çarpım, eksi, `if` ve match iç hatadır.** Bu biçimler fonksiyona
   gelirse tablo eksiktir. Üretici Trit oluşunu biçimden tahmin etmez,
   sessizce `false` da demez: üreticinin var olan iç hata yoluna düşer
   (`unreachable!`). Yeni tanı kodu yoktur (ADR-0100).
   `trit_emit_tests::a_shape_the_table_does_not_know_is_an_internal_error`
   dört biçimi ön uçtan geçen girdiyle sınar. Tabloyu boş verir
   (`typed::defense::emit_with_empty_table`), çünkü ön ucun reddettiği
   girdi de bu kollara ulaşmaz (Ölçüm).
3. **Öteki biçimler `false` döner.** Bu kural değişmez:
   - Literalin tipini yalnız tip denetimi bilir (#468).
   - Alan erişimi, çağrı, dönüşüm, karşılaştırma ve öteki işlemlerin
     Trit oluşu sözdiziminden hiç tanınmadı; bunlar tablodan cevaplanır.
4. **Fonksiyonun tümden kalkması ara temsile kalır.** ADR-0136 Aşama 3'te
   üretici ara temsili okur ve sözdizimsel tanıma kalkar. Bu, IR crate'inin
   PR'ında yapılır. O güne kadar çağıranı tektir (`Emitter::is_trit`) ve
   izin listesindedir (ADR-0137 §4).

## Sınırlar

- Ad yolu kolu hâlâ kuralın ikinci kopyasıdır (ADR-0137 §1). Global sabit
  kopyasına köken yazılması onu da kaldırabilirdi, ama bu açılımın hijyen
  kaydını değiştirir; o iş ara temsilin işidir.
- İç hata bir paniktir. Sürücü onu yakalamaz, derleme yanlış çıktı yerine
  iç hatayla durur. Bu, bilinçli olarak sessiz yanlışa tercih edilir.

## Doğrulama

- volt-sv-emit testleri tablolu yoldan geçer; tablosuz giriş yoktur.
- Derlem `main` ile bayt bayt aynıdır: `volt check --format json` ve
  `volt build` çıktıları (SV, SVA, SDC, XDC, Rust, C, register haritası).
- Sabit gölgesinin sayıları değişmez.
