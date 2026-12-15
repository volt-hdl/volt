# ADR-0179: Paketlenmiş Diziye Yazılan Dizi Literali Birleştirmedir — Eleman 0 Alt Bitlerde, Tekrar Biçimi Çoğaltma

> Statü: Önerildi
> İlgili: ADR-0035 (dizi register'ı unpacked'tır, literali atama desenidir: değişmez), ADR-0056 (dizi portu ve teli paketlenmiş vektördür, eleman i = `xs[W*i +: W]`; "Sınırlar"daki "dizi literali wire'a atanamaz" maddesi kapanır)
> Issue: #135
> Tarih: 2026-12-15
> Etkilenen: `crates/volt-sv-emit/src/expr.rs` (dizi literalinin kolları; `note_packed` YENİ), `crates/volt-sv-emit/src/lib.rs` (`packed_lits`, `note_packed_target` YENİ; atama yerleri, struct register'ının reset değeri), `crates/volt-sv-emit/src/instance.rs` (port bağlaması), `crates/volt-sv-emit/tests/packed_array_literal_tests.rs` (YENİ), `crates/volt-driver/tests/packed_array_literal_tests.rs` (YENİ), `tests/ui/pass/1350_packed_array_literals.volt` (YENİ), `tests/real_bugs/135_packed_array_literal.volt` (YENİ), `book/src/limitations.md` (#135 kalktı), `CHANGELOG.md`
> DOKUNULMADI: tip denetimi; tanı kodları ve iletileri; dizi register'ının SV'si; `docs/spec/`

## Sorun

Volt'ta `[a, b, c]` literalinin i. öğesi dizinin i. elemanıdır. SV
üreticisi literali tek biçimde yazıyordu: atama deseni, `'{a, b, c}` ya da
`'{default: v}` (ADR-0035). Bu biçim unpacked dizi içindir (`reg r : [T;
N]` → `logic [W-1:0] r [0:N-1]`). Dizi portu, dizi teli ve struct'ın dizi
alanı ise paketlenmiş vektördür (`logic [N*W-1:0]`, ADR-0056, ADR-0077).
SystemVerilog paketlenmiş vektöre yazılan deseni üst bitten başlayarak
bitlere dağıtır:

- eleman bir bitlikse desen derlenir ve sıra ters çıkar: `led : [bool; 4]`,
  `led = [true, false, false, false]` led[0] yerine led[3]'ü 1 yapar, tanı
  yoktur (sessiz yanlış);
- eleman daha genişse Verilator durur ("Assignment pattern missed
  initializing elements", `WIDTHTRUNC`).

ADR-0175'ten (#700) sonra eleman `emit_assigned` ile yazılır; bağlam bütün
vektörün imzası olduğundan bir bitlik eleman da vektörün genişliğine
genişletiliyordu (`'{default: 4'(x0)}`) ve 0.1.19'da derlenen `o = [x0; 4]`
Verilator'da duruyordu.

Kök: literalin kolu hedefin biçimini bilmiyordu. Bağlam imzası dizi
register'ında elemanın, paketlenmiş dizide bütün vektörün imzasıdır; iki
durum ayırt edilmiyordu.

## Karar

1. **Paketlenmiş diziye yazılan dizi literali birleştirmedir.** Liste
   biçimi `{xN-1, ..., x1, x0}`: eleman 0 alt bitlerdedir (ADR-0056'nın
   eleman seçimiyle aynı düzen). Tekrar biçimi `{N{v}}` çoğaltmasıdır.
2. **Her eleman eleman tipine yazılan değerdir** (ADR-0175): eleman
   imzasıyla `emit_assigned`. Birleştirmenin öğesi SV'de öz-belirlenimli
   olduğundan eleman tam eleman genişliğinde yazılır.
3. **Hedefin biçimini yazma yeri söyler.** Yazma yeri, değerin kendisi ya
   da `if`/`match` kolu olan literali hedefin eleman imzası ve uzunluğuyla
   işaretler (`note_packed`); kaynak üreticinin var olan bilgisidir:
   `packed_arrays` (port, tel, struct register'ının dizi alanı),
   `port_array` (çocuğun portu), struct yaprağının tipi. Literal işaretine
   bakar, hedefi yeniden hesaplamaz.
4. **İşaretsiz literal atama desenidir.** Dizi register'ı (ADR-0035)
   `packed_arrays`'te yoktur; `on` bloğundaki `r <= [a, b]` ve reset
   döngüsü bayt bayt aynı kalır.

Örnek (`o : [u8; 3]`, `p : [bool; 4]`):

| Volt | Önce | Şimdi |
|---|---|---|
| `o = [a, b, 7]` | `'{24'(a), 24'(b), 24'd7}` | `{8'd7, b, a}` |
| `p = [x; 4]` | `'{default: 4'(x)}` | `{4{x}}` |
| `o = if c { [a, b, 7] } else { [a; 3] }` | `c ? '{...} : '{default: ...}` | `c ? {8'd7, b, a} : {3{a}}` |

Yosys birleştirmeyi ve çoğaltmayı okur; atama desenini paketlenmiş
hedefte okumaz.

## Davranış

Geçerli tasarımın tanısı değişmez; üretilen SV'nin değeri düzelir. Bir
bitlik elemanlı liste literalini paketlenmiş diziye yazan tasarımda
elemanların sırası değişir. Depodaki derlemde (1203 girdi; `volt build
--single-file --emit=sva,sdc,xdc,rust,c,regmap`, `volt check --format
json`) hiçbir çıktı değişmedi: orada böyle bir literal yoktu. Yeni tanı
kodu, sözdizimi ya da seçenek yok. Sessiz yanlış düzeltmesidir (ADR-0100):
son haneye girer.

## Test

- Değerler Verilator'da, elle hesaplanmış:
  `tests/real_bugs/135_packed_array_literal.volt` (real-bug testi) ve
  `tests/ui/pass/1350_packed_array_literals.volt`
  (`crates/volt-driver/tests/packed_array_literal_tests.rs`).
- Karar 1-4'ün biçimi:
  `crates/volt-sv-emit/tests/packed_array_literal_tests.rs`.
- Seeded-bug türü (ADR-0113) eklenmedi: derlem `volt check`'in tanı
  kodlarını ölçer; bu karar bir denetim ya da tanı kodu eklemez.

## Sınırlar

- Doğrudan indekslenen literal (`[a, b][i]`) bir diziye yazılmaz, işaret
  almaz; Verilator onu bugünkü gibi açık hatayla reddeder.
- Kontrattaki dizi literali (`o == [a, b]`) ayrı bir sınırdır (yol
  haritası, "Array literals in contracts").
- Dizi register'ının bütün olarak paketlenmiş diziyle atanması #443'tür.

## Reddedilen seçenekler

- **Elemanları tek tek atamak** (`assign o[0 +: 8] = a; ...`). Port
  bağlamasında ve `if` kolunda yeri yoktur; tek atama birden çok satıra
  bölünürdü.
- **Bağlam imzasına "paketlenmiş dizi" bilgisini eklemek.** `Sig` her
  ifade yolundan geçer; bilgi yalnız literalin kendisine gerekir.
