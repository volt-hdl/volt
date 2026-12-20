# ADR-0190: Struct Tipli Port Kısıt Ucu Her Alan Portunu Adlandırır, Bundle Portuna Kısıt E0017; Bir Örnekte Aynı Porta İkinci Bağlama E1003

> Statü: Uygulandı — 2026-12-21
> İlgili: ADR-0154 ("Sınırlar"daki "Struct port (#229)" maddesini kapatır: `signal_cells` port ucuna da uygulanır), ADR-0054 (uç nokta kuralı: port `get_ports`, alt modül portu `get_pins` ve `-through`; struct tipli port alan portlarına açılır), ADR-0077 (Karar 5: struct port SV'de alan başına bir port), ADR-0039 (bundle portu alan başına bir port; zamanlama nitelikleri açılan portlara taşınır), ADR-0140 (E1003'ün kapsam kuralı: domain alanı gibi bir örneğin bağlamaları da port adlarının kapsamıdır), ADR-0100 (sessiz yanlış düzeltmesi: yeni kod, yazım ve seçenek yok; v0.1.23), ADR-0117 (gerçek hata derlemi: `229_port_bound_twice_and_struct_port_target.volt`), ADR-0125 (tanı ne oldu, neden, ne yapılmalı)
> Issue: #229 (yalnız iki madde: çift bağlama ve struct porta `@false_path`/`@multicycle`; kalan maddeler açık)
> Tarih: 2026-12-20 (bakımcı kararı 2026-12-20: düz struct port alan portlarını alır, `struct port` bundle'ına yazılan kısıt E0017)
> Etkilenen: `crates/volt-hir/src/resolve/stmt.rs` (`check_repeated_bindings`, E1003), `crates/volt-hir/src/constraints/mod.rs` (`Target::Ports`, `Target::Pins`), `crates/volt-hir/src/constraints/walk.rs` (`endpoint` struct portu açar; `port_attr` bundle portunu reddeder), `crates/volt-syntax/src/parser/bundle.rs` (`timing_attrs`: açılan portlara zamanlama nitelikleri), `crates/volt-sdc-emit/src/render.rs` (`target`, `endpoints`), `crates/volt-diagnostics/src/explain/{en,tr}.rs` (E0017, E1003), `crates/volt-hir/tests/{resolve_tests,constraints_tests}.rs`, `crates/volt-driver/tests/constraint_target_tests.rs`, `tests/ui/fail/2291_port_bound_twice.volt` (YENİ), `tests/ui/fail/2292_false_path_on_bundle_port.volt` (YENİ), `tests/ui/pass/2291_struct_port_timing_targets.volt` (YENİ), `tests/real_bugs/229_port_bound_twice_and_struct_port_target.volt` (YENİ), `book/src/limitations.md`, `CHANGELOG.md`; spec yamaları (`cli-contract.md` kısıt tablosu, `name-resolution.md` E1003 satırı) bakımcıda

## Sorun

#229 on altı küçük maddeyi toplar; ikisi sessiz yanlıştır. Ölçüm (`main`
`5b7df3c5`, Volt 0.1.22):

1. **Aynı porta iki bağlama.** `let c = Child { x: 1, x: a }` tanısız
   derlenir; üretilen SV `.x(a)` yazar (sonuncusu kazanır). Kaynak hangi
   değerin geçerli olduğunu söylemez.
2. **Struct tipli porta kısıt.** `@false_path in cfg : Cfg` (`struct Cfg { a
   : u8, b : u8 }`) `set_false_path -from [get_ports cfg]` yazar, ama SV'de
   portlar `cfg_a` ve `cfg_b`'dir (ADR-0077 Karar 5): kısıt hiçbir portu
   seçmez. `@multicycle(2)` ve `out` yönü aynıdır (`-to [get_ports o]`, SV
   portları `o_a`, `o_b`).
3. **Bundle portuna kısıt.** `@false_path in lk : Link` (`struct port
   Link`) hiçbir satır yazmaz: ayrıştırıcı bundle portunu alanlarına açarken
   port niteliklerini atar (yalnız `@no_protocol_check` okunur).

## Karar

### 1. Struct tipli port uçları

Kısıt modelinin uç çözümlemesi (`endpoint`) bir port adı için de
`signal_cells`'i (ADR-0154) okur. Port struct tipliyse kısıt her alan
portunu adlandırır; adlar register alanlarıyla aynı yaprak adlarıdır
(`cfg_a`, iç içe `n_i_a`):

| Uç | Bugün | Bu ADR |
|---|---|---|
| üst modül portu | `[get_ports cfg]` | `[get_ports {cfg_a cfg_b}]` |
| alt modül portu (`-through`) | `[get_pins {u/cfg}]` | `[get_pins {u/cfg_a u/cfg_b}]` |

Düz port değişmez (`[get_ports cfg_a]`). Kural nitelikten bağımsızdır:
port üstündeki `@false_path`/`@multicycle` ve modül niteliğinin
(`@timing(max_delay(cfg, r) <= 5.ns)`, `@false_path(from = cfg, …)`)
adlandırdığı port aynı açılır. `get_ports {a b}` SDC ve XDC'de liste
sorgusudur; köşeli ayraç ve süslü ayraç biçimi `get_cells {…}` ile
aynıdır.

### 2. Bundle portuna kısıt E0017

`struct port` bundle'ı (ve yerleşik `Handshake<T>`) tek bir port değildir:
alanları kendi yönleriyle ayrı portlardır, bir kısmı modüle girer, bir
kısmı çıkar. Portun yönünden türeyen `-from`/`-to` bundle için anlam
taşımaz. Ayrıştırıcı `@false_path`, `@multicycle` ve `@timing`
niteliklerini açılan portlara taşır; kısıt modeli bundle'dan gelen porttaki
`@false_path`/`@multicycle`'ı E0017 ile reddeder (nitelik konumunda bir
tanı):

```
error[E0017]: unsupported timing constraint form
   │     @false_path
   │     ^^^^^^^^^^^ 'lk' is a bundle port ('struct port Link'): its fields are separate ports with their own directions
   = help: declare the inputs to constrain as plain ports with @false_path on them, or put @false_path on the register a field feeds
```

`@timing` bir porta yazılınca bugün de E0017'dir ("@timing belongs on the
module"); bundle portunda artık o tanı çıkar.

### 3. Aynı porta ikinci bağlama E1003

Bir örneğin bağlamaları port adlarının kapsamıdır (ADR-0140'ın domain
alanı kuralı gibi): aynı port adı ikinci kez bağlanınca E1003. Ad
çözümleyici her tekrar için bir tanı verir; ilk bağlama ikinci etikettir.
Kural kullanıcı modülüne, `extern` modüle, yerleşik primitife ve generic
örneğe uygulanır; generic bir modülün içindeki tekrar bir kez raporlanır.

```
error[E1003]: port 'x' is bound twice in instance 'c' of 'Child'
   │     let c = Child { x: 1, x: a }
   │                     -     ^ second binding of 'x'
   │                     'x' first bound here
   = help: a port takes one value: keep one of the two 'x' bindings and remove the other
```

Makine önerisi yoktur: hangi bağlamanın kalacağını derleyici bilemez
(İ4).

## İlke denetimi

1. **Beyan (İ1):** uygulanmaz; yeni yazım yok.
2. **Çıkarım (İ2):** alan portlarının adları üretilen SV'nin adlarıdır;
   tek kaynaktan (`signal_cells`) gelir.
3. **Anlam değişikliği (İ3):** sessiz yanlış düzeltmesi (ADR-0100). Yeni
   tanı kodu, nitelik, seçenek ya da yazım yok. Davranış değişiklikleri:
   struct tipli port ucu olan kısıt dosyalarının metni değişir (önce hiçbir
   portu seçmeyen satır şimdi alan portlarını seçer); bundle portundaki
   `@false_path`/`@multicycle` ve bir örnekte aynı porta ikinci bağlama
   önce kabul edilir, şimdi hatadır. CHANGELOG'da "Davranış değişikliği".
4. **Niyet tahmini (İ4):** çift bağlamada derleyici bir değeri seçmez;
   bundle portunda hangi alanın kastedildiğini tahmin etmez.

## Doğrulama

- **Önce kırmızı:** `tests/ui/fail/2291`, `2292` ve `tests/real_bugs/229`
  main'de 0 hatayla derlenir; `resolve_tests`'in beş E1003 testi,
  `constraints_tests`'in struct port testleri ve `constraint_target_tests`'in
  `struct_port_endpoints_name_every_field_port_in_sdc_and_xdc`,
  `a_struct_port_of_a_child_is_every_field_pin_in_the_parent`,
  `ui_fail_2291…`, `ui_fail_2292…` testleri main'de düşer; dalda geçer.
- Struct port testi SDC ve XDC'de yazılan her `get_ports` adının üretilen
  SV modülünün portu olduğunu denetler.

## Sınırlar

- **#229'un kalan on dört maddesi** bu ADR'nin dışındadır.
- **Struct dizisi tipli port** (ADR-0077 "Struct dizisi — sonra") ve bundle
  dizisi kısıt ucu olarak ölçülmedi; `signal_cells` dizi düzenini açmaz.
