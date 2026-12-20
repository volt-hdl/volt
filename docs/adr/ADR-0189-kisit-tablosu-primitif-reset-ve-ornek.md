# ADR-0189: Kısıt Hücre Tablosu Yerleşik Primitifin ve Reset Zincirinin Desenlerini, Örnek Hücrelerini Kapsar — `-to` ve ASYNC_REG Denetlenir, `-from` Denetlenmez

> Statü: Uygulandı — 2026-12-21
> İlgili: ADR-0154 ("Sınırlar"daki "Denetlenmeyen desenler" maddesini kapatır: yerleşik primitifin `-to` ve ASYNC_REG desenleri, ham reset zincirinin ASYNC_REG deseni ve kullanıcı modülü örnekleri aynı tabloya girer; kural ve tanı aynıdır), ADR-0065 (köprülerin ve reset zincirlerinin desenleri: hangi kısıtın hangi hücreyi adlandırdığı), ADR-0054 (`<ad>_reg*` geleneği), ADR-0100 (sessiz yanlış düzeltmesi: önce kabul edilen bir girdi E0017 alabilir; yeni kod ve yazım yok, v0.1.23), ADR-0117 (gerçek hata derlemi: `527_primitive_pattern_and_instance_name.volt`), ADR-0125 (tanı ne oldu, neden, ne yapılmalı), ADR-0099 (önerilen ad uygulanınca tanı gider)
> Issue: #527
> Tarih: 2026-12-20 (bakımcı kararı 2026-12-20: `-to` ve ASYNC_REG desenleri denetlenir, `-from` desenleri denetlenmez)
> Etkilenen: `crates/volt-hir/src/constraints/cells.rs` (`UseKind::Prim`, `UseKind::Reset`, `OwnerKind::Inst`, `CellTable::inst`; tanı metinleri), `crates/volt-hir/src/constraints/walk.rs` (`table_flops` örnekleri ekler; `builtin_bridge` ve `body` desen kullanımlarını ekler), `crates/volt-diagnostics/src/explain/{en,tr}.rs` (E0017), `crates/volt-hir/tests/constraints_tests.rs`, `crates/volt-driver/tests/constraint_target_tests.rs`, `tests/ui/fail/5271_builtin_crossing_pattern_catches_register.volt` (YENİ), `tests/ui/fail/5272_constraint_pattern_catches_instance.volt` (YENİ), `tests/ui/fail/5273_reset_chain_pattern_catches_register.volt` (YENİ), `tests/real_bugs/527_primitive_pattern_and_instance_name.volt` (YENİ), `book/src/limitations.md`, `CHANGELOG.md`; spec yaması (`cli-contract.md` kısıt kuralları) bakımcıda

## Sorun

ADR-0154 bir niteliğin uçlarının ve bir `sync()` köprüsünün aşamalarının
`<ad>_reg*` desenini modülün flop tablosuyla karşılaştırır; başka bir
flop'u da seçen desen E0017'dir. "Sınırlar" iki boşluk bıraktı:

1. Kısıt modelinin yerleşik CDC primitifleri (`AsyncFifo`, `HandshakeSync`,
   `PulseSync`, `AsyncDualPortRam`) ve ham reset bırakma zincirleri için
   yazdığı desenler denetlenmiyordu.
2. Tablo flop'ları tutar, kullanıcı modülü örneklerini tutmaz; adı
   `<register>_reg` ile başlayan bir örnek hücresi de desene girer.

Ölçüm (`main` `5b7df3c5`, `volt build --emit=sdc,xdc`, Volt 0.1.22):

- `AsyncFifo` örneği `fifo`, kullanıcı register'ları `fifo_wgray_regx` ve
  `fifo_wgray_s0_regq` (`fifo_wgray_s0_regq <= fifo_wgray_regx`). SDC
  `set_max_delay -ignore_clock_latency 10.000 -from [get_cells
  {fifo_wgray_reg*}] -to [get_cells {fifo_wgray_s0_reg*}]`, XDC aynı
  uçlarla `set_max_delay -datapath_only` ve `set_bus_skew`, ayrıca
  `set_property ASYNC_REG TRUE [get_cells {fifo_rgray_s0_reg* … fifo_wgray_s0_reg*
  fifo_wgray_s1_reg*}]`. `-to` deseni `fifo_wgray_s0_regq_reg*`'ı da
  seçer: alan içi `fifo_wgray_regx → fifo_wgray_s0_regq` yolu normal
  zamanlaması yerine geçişin sınırını alır, register ASYNC_REG olur. `-from`
  deseni de `fifo_wgray_regx_reg*`'ı seçer, ama üretilen SV'de
  `fifo_wgray_s0` yalnız `fifo_wgray`'den beslenir (`fifo_wgray_s0 <=
  fifo_wgray;`): seçilen öteki flop'tan `-to` hücresine yol yoktur, yol
  kümesi değişmez.
- Ham reset portu `rst_n`, kullanıcı register'ı `rst_sync_clk_stage0_regx`:
  XDC `set_property ASYNC_REG TRUE [get_cells {rst_sync_clk_stage0_reg*
  rst_sync_clk_stage1_reg*}]` bu register'ı da seçer.
- `@multicycle(2) reg slow` ve `let slow_reg_u = Sub { … }`: `set_multicycle_path
  2 -setup -to [get_cells {slow_reg*}]` (ve `-hold`) örnek hücresi
  `slow_reg_u`'yu seçer; düzleştirilmiş bir netlistte örneğin flop'ları
  `slow_reg_u/…` ya da `slow_reg_u.…` adlarını alır ve aynı desene girer.
  Bir zamanlama aracında ölçülmedi (Sınırlar).

Üçü de tanısızdı.

## Karar

### 1. Tablonun yeni kullanımları

ADR-0154 §3'ün kuralı ("bir desen tablodaki başka bir flop'un hücresini de
seçiyorsa E0017") üç yeni desen kullanımına uygulanır; denetim yine modülün
kendi yürüyüşündedir (alt modüldeki çakışma bir kez, alt modülde):

- **Yerleşik CDC primitifi:** her geçişin `-to` hücresi (`<örnek>_rgray_s0`,
  `<örnek>_wgray_s0`, `<örnek>_rd_data`, `<örnek>_req_s0`, `<örnek>_ack_s0`,
  `<örnek>_data_out`, `<örnek>_sync0`) ve ASYNC_REG listesinin her hücresi
  (`<örnek>_rgray_s1`, `<örnek>_wgray_s1`, `<örnek>_req_s1`, …). Bir
  örneğin bütün bu desenleri tek kullanımdır: aynı sahibin her flop'u için
  tek tanı.
- **Ham reset bırakma zinciri:** zincirin her aşaması
  (`rst_sync_<saat>_stage<i>`, XDC'de ASYNC_REG). Desen yalnız XDC'ye
  yazılır; denetim lehçeden bağımsızdır (kısıt modeli `volt check`'te de
  koşar).
- **Kullanıcı modülü ve `extern` örnekleri** tabloya flop gibi girer:
  örnek hücresi örneğin adıdır, `<ad>_reg*` deseni örneği adı `<ad>_reg`
  ile başlıyorsa seçer (yerleşik primitif örneğinin ADR-0154 kuralı).
  Durumsuz `PriorityArbiter` ve öteki yerleşikler ADR-0154'teki gibi
  kalır.

### 2. `-from` desenleri denetlenmez

Yerleşik primitifin `-from` desenleri (`<örnek>_rgray`, `<örnek>_wgray`,
`<örnek>_mem`, `<örnek>_req`, `<örnek>_ack`, `<örnek>_data_q`,
`<örnek>_toggle`) ADR-0154'ün `sync()` kaynak deseni gibi denetlenmez: her
geçişin `-to` hücresi yalnız kendi `-from` hücresinden beslenir, desenin
seçtiği öteki flop'tan ona yol yoktur. `fifo_wgray_regx` tek başına kabul
edilir; kısıt dosyası yazılır.

### 3. Tanı

ADR-0154'ün tanısı; yalnız kullanımı ve sahibi anlatan parçalar yenidir
(ADR-0125: ne oldu, neden, ne yapılmalı):

```
error[E0017]: constraint pattern 'fifo_wgray_s0_reg*' of AsyncFifo instance 'fifo' also selects the cells of register 'fifo_wgray_s0_regq'
   │     let fifo = AsyncFifo<u8, 16> { … }
   │         ---- this instance is constrained as get_cells {fifo_wgray_s0_reg*}
   │     reg fifo_wgray_s0_regq : u8 = 0
   │         ------------------ synthesized as fifo_wgray_s0_regq_reg*
   = reason: synthesis names the flip-flops of a register <name>_reg and <name>_reg[i], and get_cells {fifo_wgray_s0_reg*} selects every cell whose name starts with fifo_wgray_s0_reg: the constraint would also apply to register 'fifo_wgray_s0_regq'
   = help: rename 'fifo_wgray_s0_regq' so that its cells no longer start with 'fifo_wgray_s0_reg', for example to 'fifo_wgray_s0_rq'
```

- Reset zinciri: `constraint pattern 'rst_sync_clk_stage1_reg*' of the
  reset synchronizer of clock 'clk' also selects …`; etiket saat portunda,
  `the reset synchronizer of this clock is constrained as get_cells {…}`.
- Örnek: `… also selects the cells of Sub instance 'slow_reg_u'`; ikinci
  etiket `synthesized as the cell slow_reg_u`. Öneri örneğin adındaki
  `_reg`'i değiştirir (`slow_r_u`).

Önerilen ad ADR-0154'teki gibi sınanır (modülde kullanılmayan, uygulanınca
o adla çakışma bırakmayan ilk ad); uygulanınca tanı gider (ADR-0099).

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz; yeni yazım yok.
2. **Çıkarım (İ2):** desenler üretilen SV'nin adlarından türer; tablo
   üretilen her hücre adını bilir.
3. **Anlam değişikliği (İ3):** sessiz yanlış düzeltmesi (ADR-0100). Yeni
  tanı kodu, seçenek ya da yazım yok; üretilen dosyalar değişmez. Önce
  kabul edilen bir girdi E0017 alabilir: adı bir primitifin ya da reset
  zincirinin `-to`/ASYNC_REG hücresiyle `_reg` üzerinden başlayan bir
  register ya da örnek, ya da adı kısıtlı bir register'ın `<ad>_reg`'iyle
  başlayan bir örnek. CHANGELOG'da "Davranış değişikliği".
4. **Niyet tahmini (İ4):** derleyici hangi hücrenin kastedildiğini tahmin
   etmez; reddeder ve yeniden adlandırmayı önerir.

## Doğrulama

- **Önce kırmızı:** `tests/ui/fail/5271`, `5272`, `5273` ve
  `tests/real_bugs/527` main'de 0 hatayla derlenir; `constraints_tests`'in
  yeni testleri ve `constraint_target_tests`'in `ui_fail_5271/5272/5273`
  testleri main'de düşer; dalda geçer.
- `a_register_selected_only_by_a_builtin_source_pattern_is_accepted`:
  yalnız `-from` deseninin seçtiği register kabul edilir, kısıt dosyası
  yazılır.
- Öneri gidiş-dönüşü (`applying_the_suggested_rename_clears_the_diagnostic`)
  üç yeni fikstürü ve gerçek hata dosyasını kapsar.

## Sınırlar

- **Zamanlama aracında ölçülmedi.** Örnek hücresinin seçilmesinin bir
  zamanlama aracındaki etkisi (hiyerarşik hücreyi `-to`'da genişletip
  genişletmemesi, düzleştirilmiş adlarda `*`'ın hiyerarşi ayıracını geçip
  geçmemesi) araca göre değişir; bu ADR deseni, aracın onu nasıl
  çözdüğünden bağımsız olarak çakışma sayar.
- **B2 ile kalkabilir.** Kesin hücre adları (ADR-0154 Sınırlar, B2) gelince
  bu ret de gevşeyebilir.
