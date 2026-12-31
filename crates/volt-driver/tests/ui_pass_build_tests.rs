//! `tests/ui/pass` fixture'ları derlenir de: `volt build` hatasız SV
//! üretmeli. Anlamsal harness (volt-hir `ui_semantic_tests`) yalnız HIR
//! analizini koşar; emit'in reddettiği bir "pass" fixture'ı orada
//! görünmez (62_extern_domains böyle kaldı — ADR-0071).
//!
//! İstisna yalnız gerekçeli işaretle: `//~ CHECK-ONLY: <neden>` — fixture
//! bilinçli olarak yalnız denetim kuralını gösterir, SV'si anlamsızdır.
//! İşaretli dosya build'den geçerse işaret bayattır ve test düşer.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const MARKER: &str = "//~ CHECK-ONLY";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn pass_fixtures() -> Vec<PathBuf> {
    let dir = root().join("tests/ui/pass");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("ui/pass okunmalı")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "volt"))
        .collect();
    files.sort();
    files
}

/// `//~ CHECK-ONLY: <neden>` satırı: `Ok(None)` işaret yok, `Ok(Some)`
/// gerekçe, `Err` gerekçesiz ya da bozuk işaret.
fn check_only_reason(text: &str) -> Result<Option<String>, String> {
    let Some(line) = text.lines().map(str::trim).find(|l| l.starts_with(MARKER)) else {
        return Ok(None);
    };
    let reason = line[MARKER.len()..]
        .strip_prefix(':')
        .map(str::trim)
        .unwrap_or_default();
    if reason.is_empty() {
        return Err(format!(
            "gerekçesiz işaret: '{line}' (biçim: '{MARKER}: <neden>')"
        ));
    }
    Ok(Some(reason.to_string()))
}

fn build_ok(file: &Path, target: &Path) -> Result<(), String> {
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .args(["--lang", "en", "build", "--format", "json", "--target-dir"])
        .arg(target)
        .arg(file)
        .output()
        .expect("volt çalışmalı");
    let env: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("JSON değil ({e}): {}", String::from_utf8_lossy(&out.stderr)))?;
    if env["success"] == true && out.status.success() {
        return Ok(());
    }
    let errors: Vec<String> = env["diagnostics"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|d| d["severity"] == "error")
        .map(|d| format!("{}: {}", d["code"], d["message"]))
        .collect();
    Err(errors.join("; "))
}

#[test]
fn ui_pass_fixtures_build_unless_marked_check_only() {
    let target = std::env::temp_dir().join(format!("volt-uipass-build-{}", std::process::id()));
    let mut bad = Vec::new();
    let (mut built, mut check_only) = (0, 0);
    for file in pass_fixtures() {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&file).expect("okunmalı");
        let marked = match check_only_reason(&text) {
            Ok(m) => m.is_some(),
            Err(e) => {
                bad.push(format!("{name}: {e}"));
                continue;
            }
        };
        let dir = target.join(file.file_stem().unwrap());
        match (build_ok(&file, &dir), marked) {
            (Ok(()), false) => built += 1,
            (Err(_), true) => check_only += 1,
            (Err(e), false) => bad.push(format!("{name}: build edilemiyor: {e}")),
            (Ok(()), true) => bad.push(format!(
                "{name}: CHECK-ONLY işaretli ama build'den geçiyor — işareti kaldırın"
            )),
        }
    }
    let _ = std::fs::remove_dir_all(&target);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // Sayım, dizin okuması sessizce boş kalırsa testin boşuna geçmesini
    // önler; ui_semantic_tests.rs ve parser_tests.rs sayımlarıyla aynı.
    // ADR-0114: 141-146 modül özeti (saatsiz alt modül, extern, el sıkışma);
    // 148 saatsiz modülün anotasyonlu çıkışı (K8); 149 takma adlı saatli
    // extern. 147 karar B ile ui/fail/255 oldu (varsayımsal yol
    // @no_protocol_check ile de E4007). #205: 150 iki generic modülün iki
    // ayrı modül adı. #249: 151 generic örnek argümanlı, generic olmayan
    // modül argümansız. #250: 152 harf büyüklüğünden fazlasıyla ayrılan
    // modül adları. #266: 153 ara sonucu açık genişlikte (W2016 yok).
    // #303: 154 aynı genişlik `as` zinciri daha geniş bağlamda. #328: 155
    // jokerden sonraki koldaki atama ikinci sürücü değil. #331: 156
    // kapsanan koldaki atama ikinci sürücü değil. #332: 157 ölü koldaki
    // alanlar arası atama E3001 değil. #340 (ADR-0124): 158 reset portu
    // yazılmayan çocuk, 159 ham reset portunun kendisinin bağlanması.
    // #354 (ADR-0126): 160 gerçek gecikmesiyle uyuşan Delayed bildirimleri.
    // #232 (ADR-0127): 161 `delay<K>` bir
    // iddiadır, register eklemez. #373: 162 struct değerli sync()
    // kaynakları (tipsiz let/reg dâhil). #419: 163 her skaler tipin her
    // kullanım yerinde tek genişliği. #420: 164 her domain alanı bir kez.
    // #413: 165 prev() yardımcı register'ı x'in tipinde. #434 (ADR-0142):
    // 166 Trit'in tersi `-t`. #463 (ADR-0145): 167 Trit'in tanındığı
    // yerler (struct alanı, dizi elemanı, fn parametresi, generic const,
    // comb/on yereli), gölgenin girdisi. #208, #79 (ADR-0150): 168 PLL'in
    // bildirilmiş alanlı saat çıkışı, 169 aynı alanda iki saat portu.
    // #209 (ADR-0151): 170 reset değerinin sabit biçimleri, 171 `as` ve
    // `~` ile yazılan reset değeri. #372, #421 (ADR-0153): 172 alan
    // çıkarımının bildiği her sync() kaynağı biçimi. #219, #511
    // (ADR-0154): 173 struct register'daki zamanlama nitelikleri. #539
    // (ADR-0158): 174 çocuğun PLL saatine her seviyede ham reset, 175
    // reset'i yalnız çocuğun PLL saatinde örneklenen tasarım. #495
    // (ADR-0159): 176 Volt modülünün saat çıkışı, 177 PLL sarmalayıcısının
    // saat çıkışı (iki seviye, `@source` ile extern PLL). #422 (ADR-0167):
    // 395 `as`'ın kesilmiş değeriyle kaydırma ve indeks. #500 (ADR-0167
    // Karar 6): 500 sabitten seçimle yazılmış, sınır içi indeksler. #595:
    // 595 sabit adının `as`'ı her konumda literalden seçim yapmadan. #214
    // (ADR-0167): 214 sonucu tipine sığan hesaplanmış const'lar. #490
    // (ADR-0167 Karar 5): 490 negatif olmayan sabit miktarlar (`as`, `~`),
    // atama ve karşılaştırma. #600 (ADR-0167): 600 toplu sabitin her skaler
    // parçası değeriyle yazılır. #604: 604 değeri genişliğe bağlı işlem,
    // daraltan boyut dönüşümünün üstünde. #610: 610 primitif çıkışından ve
    // dönüşümden okunan struct'ın işaretli alanı. #618: 618 struct'ın dizi
    // alanının elemanı, örnek çıkışının dizisi. #634: 634 enum değerli iç
    // içe koşulun genişleten `as`'ı. #631 (ADR-0172): 6311 blok içi
    // `for`'da sabit genişlikli aralık, 6312 negatif başlangıçlı blok içi
    // `for`, 6313 blok içi `for`'lu kaydırma yazmacı. #630 (ADR-0173): 630
    // `bits<N>` ve `bool` sınanana sığan değer desenleri. #626: 626 generic
    // Trit sabitiyle kurulan literal ağacı Trit aritmetiğidir. #633: 633
    // kısmen örtüşen `match` kolları. #652: 652 blok içi `for`'da döngü
    // değişkeninin `as`'ı. #643 (ADR-0174): 6431 bütçenin altındaki iç içe
    // blok `for` kümesi, 6432 tam bütçedeki küme. #210: 2101 sınıflandırılmamış
    // giriş portunun örnek başına okunan çıkışı. #211: 2111 public saatli
    // modülde @Sec etiketli wire ve `let`. #212: 2121 açılan `for` ve generic
    // gövdede `declassify`. #658: 658 literal aritmetiğinin `as`'ı.
    // #667: 667 `if` ifadesinin kolu hedefe itilir. #217: 2171 aynı
    // gecikmeli comb ve `on` yazımları, geri besleme, bildirimli wire.
    // #245: 2451 aşama sınırını geçen `bits<8>` (stall, flush), 2452
    // `bits<W>`, 2453 `bits<1>`. #484 (ADR-0176): 4841 takma adla
    // bildirilen generic Trit parametresi. #697: 6971 modül düzeyi `for`
    // gövdesindeki generic Trit parametresi.
    // #627: 6271 daraltan dönüşümün yanındaki `~`, dar bağlamda.
    // #154, #714: 1541 struct yaprağı, 1542 düz port ve aynı adlı yerel;
    // #155: 1551 `@mmio` portlarının boş kalan adları.
    // #724: 7241 struct sabitiyle aynı adlı, struct olmayan yereller.
    // #229 (ADR-0190): 2291 struct tipli port kısıt uçları.
    // #746 (ADR-0192): 746 W2017'nin iki yolu ve değeri değişmeyen kollar.
    // #802 (ADR-0198): 802 W2018'in iki yolu ve bir şey yitirmeyen biçimler.
    // #220, #244 (ADR-0191): 7320 bir birimde iki `@mmio` modülü, 7321
    // birimin bildirdiği AXI bundle'ı.
    // #793: 793 kesilen biti sonuca ulaşmayan literal ağaçları.
    // #818 (ADR-0199): 818 W2019'un iki yolu ve bir şey yitirmeyen biçimler.
    // #824 (ADR-0200): 824 büyüyen toplamın yolları ve bir şey yitirmeyenler.
    assert_eq!((built, check_only), (211, 0));
}

#[test]
fn check_only_marker_requires_a_reason() {
    assert_eq!(check_only_reason("module M {}\n"), Ok(None));
    assert_eq!(
        check_only_reason("//~ CHECK-ONLY: yalnız tip kuralı\nmodule M {}\n"),
        Ok(Some("yalnız tip kuralı".to_string()))
    );
    assert!(check_only_reason("//~ CHECK-ONLY\n").is_err());
    assert!(check_only_reason("//~ CHECK-ONLY:   \n").is_err());
    assert!(check_only_reason("//~ CHECK-ONLY neden\n").is_err());
}
