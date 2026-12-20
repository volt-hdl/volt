//! Sözdizimsel saat/reset sınıflamasının izin listesi (#412, ADR-0137).
//!
//! `volt_ast::alias::signal_class` bir portun saat, reset ya da veri
//! olduğunu takma ad zincirinden okur. Derleyici çıktısını etkileyen
//! anlamsal karar tip denetiminden ya da ad çözümlemeden gelir
//! (`volt_hir::port_class::DefTypes`); zincir yalnız tip denetiminin
//! sonucuna ulaşamayan yerlerde, nedeniyle birlikte [`ALLOWED`]'da durur.
//! Test her `crates/*/src/**/*.rs` dosyasını tarar: listede olmayan yeni
//! bir çağıran ya da artık çağırmayan bir girdi testi düşürür (ADR-0125
//! biçiminde). Satır numarası değil, dosya ve fonksiyon eşlenir: kod
//! taşınınca liste değişmez (ADR-0133'teki gerekçe).
//!
//! Aynı tarama, reset örnekleyen saat kuralının sv-emit'teki kopyasını
//! (`reset_sync::samples_reset`, ADR-0152 C1) da izler: kural volt-hir'de
//! (`rdc::facts::reset_samplers`) ikinci kez yaşar ve sv-emit o sonucu
//! okuyamaz; kopyanın çağıranı [`ALLOWED_RESET`]'te, onu kaldıracak
//! adımla (C3, RTL IR) durur.
//!
//! `sync()` kaynağının yakalama saati de öyle (ADR-0153 A2a): kural
//! volt-hir'de alan çıkarımından okunur (kısıt modeli ve E3016), sv-emit
//! açıklama zincirinden (`sync_capture::sync_capture_clock`); kopyanın
//! çağıranları [`ALLOWED_CAPTURE`]'ta, onu kaldıracak adımla (A2b) durur.
//!
//! Kısıt modelinin hücre adları da (ADR-0154): bir register'ın adları tek
//! fonksiyondan (`constraints::cells::signal_cells`, struct yaprak adı
//! sv-emit'le ortak `volt_ast::struct_layout::leaf_signal`), ama sv-emit'in
//! ürettiği senkronizör, reset zinciri ve primitif register'larının adları
//! kısıt modelinde ikinci kez yazılır (`cells::generated_flop`); kopyanın
//! çağıranları [`ALLOWED_CELLS`]'te, onu kaldıracak adımla (B2) durur.
//!
//! `Trit`'in kodlaması da (#436, ADR-0139 Aşama 1): 2 bit, işaretli,
//! +1 = `01`, 0 = `00`, -1 = `11`, `10` kullanılmaz (ADR-0003, ADR-0062).
//! Tablo tek yerde (`volt_ast::trit_code`; bit sayısı
//! `volt_ast::bit_width::Scalar`); onu okuyanlar [`ALLOWED_TRIT`]'te
//! durur. Kodlamanın bir sonucunu tabloyu okumadan bilen yerler
//! (`10` geçersiz bir koddur, Trit işaretli bir sayıya genişler, ...)
//! okunacak bir ad taşımaz: onlar [`TRIT_UNLINKED`]'de, bağlandıkça
//! küçülen listede durur ve test her birinin hâlâ var olduğunu ve Trit'i
//! andığını denetler. Kodu SV literali olarak elle yazan bir yer
//! (`2'sb11`) ayrıca aranır ([`hand_written_trit_codes`]).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use volt_ast::trit_code;

/// İzinli bir çağıran: dosya (depo köküne göre), fonksiyon ve neden.
struct Allowed {
    file: &'static str,
    function: &'static str,
    /// Neden tip denetiminin sonucunu okuyamıyor.
    reason: &'static str,
    /// ADR-0137'nin geçiş sırasında girdiyi kaldıracak adım.
    until: &'static str,
}

/// Bugünkü çağıranlar (#234'ün düzeltmesi, PR #416).
const ALLOWED: [Allowed; 7] = [
    Allowed {
        file: "crates/volt-syntax/src/parser/desugar.rs",
        function: "single_clock",
        reason: "pipeline saati (E5011): ayrıştırma sırasında, ad çözümlemeden önce koşar",
        until: "orta vade: geçit ad çözümlemenin sonucunu okur (#415)",
    },
    Allowed {
        file: "crates/volt-syntax/src/parser/register_assign.rs",
        function: "reg_clocks",
        reason: "E0019 önerisinin saati: ayrıştırma sırasında, ad çözümlemeden önce koşar",
        until: "orta vade: geçit ad çözümlemenin sonucunu okur (#415)",
    },
    Allowed {
        file: "crates/volt-syntax/src/parser/mmio.rs",
        function: "module_clock",
        reason: "`@mmio` açılımının saati: ayrıştırıcıda, ad çözümlemeden önce koşar",
        until: "orta vade: geçit ad çözümlemenin sonucunu okur",
    },
    Allowed {
        file: "crates/volt-syntax/src/parser/auto_contract/scan.rs",
        function: "scan_module",
        reason: "otomatik kontratların saati: ayrıştırıcıda, ad çözümlemeden önce koşar",
        until: "orta vade: geçit ad çözümlemenin sonucunu okur",
    },
    Allowed {
        file: "crates/volt-hir/src/domain/rdc/mod.rs",
        function: "without_raw_reset_unused",
        reason: "W1001 süzgeci (ham reset portu): tip denetiminden önce, çözümleme \
                 hatalıyken de koşar",
        until: "kısa vade: süzgeç tip denetiminin sonucunu okur",
    },
    Allowed {
        file: "crates/volt-hir/src/sim.rs",
        function: "check_set_port",
        reason: "test blokları (E8503): birim düzeyinde tip denetimi olmadan denetlenir",
        until: "kısa vade: test blokları birimin tip denetimini okur",
    },
    Allowed {
        file: "crates/volt-lsp/src/analysis.rs",
        function: "clock_ports",
        reason: "LSP `on ` tamamlaması: yarım kodda tip denetimi yok (editör yardımcısı)",
        until: "kalıcı: editör yardımcısı (ADR-0137 Karar 1)",
    },
];

/// Reset örnekleyen saat kuralının sv-emit kopyasını çağıranlar (#507).
const ALLOWED_RESET: [Allowed; 1] = [Allowed {
    file: "crates/volt-sv-emit/src/instance.rs",
    function: "parent_synced_reset",
    reason: "çocuğun otomatik reset portuna bağlanacak zincirin saati: sv-emit volt-hir'e \
             bağlı değil (ADR-0136), `rdc::facts::reset_samplers`'ın sonucunu okuyamaz; \
             ayrışmayı üretimden sonra `child_reset::check` yakalar (ADR-0152 C2)",
    until: "C3: sv-emit reset örnekleyen saatleri RTL IR'den okur (v0.2.0)",
}];

/// `sync()` yakalama saati kuralının sv-emit kopyasını çağıranlar (#421).
const ALLOWED_CAPTURE: [Allowed; 2] = [
    Allowed {
        file: "crates/volt-sv-emit/src/lib.rs",
        function: "try_emit_sync_bridge",
        reason: "port kaynağının yakalama register'ı (`sync_<x>_src`): sv-emit volt-hir'e bağlı                  değil (ADR-0136), kaynağın alanını alan çıkarımından okuyamaz; kısıt modeli                  aynı hücreyi hedef alır (`sdc_emit_tests` hücre adı testi)",
        until: "A2b: sv-emit kaynak saati RTL IR'den okur (v0.2.0)",
    },
    Allowed {
        file: "crates/volt-sv-emit/src/flop_audit.rs",
        function: "audit_sync",
        reason: "yakalama flop'unun kenar denetimi (E3016): üretimle aynı saati denetler",
        until: "A2b: sv-emit kaynak saati RTL IR'den okur (v0.2.0)",
    },
];

/// sv-emit'in flop adlandırmasının kısıt modelindeki kopyasını çağıranlar
/// (#219, #511, ADR-0154).
const ALLOWED_CELLS: [Allowed; 3] = [
    Allowed {
        file: "crates/volt-hir/src/constraints/walk.rs",
        function: "sync_bridge",
        reason: "`sync()` köprüsünün aşama ve yakalama register'ları (`sync_<x>_stage<i>`, \
                 `sync_<x>_src`): sv-emit volt-hir'e bağlı değil (ADR-0136), kısıt modeli \
                 sv-emit'in ürettiği adları okuyamaz; ayrışmayı `sdc_emit_tests` hücre adı \
                 testi yakalar",
        until: "B2: kısıt modeli hücre adlarını RTL IR'den okur (v0.2.0)",
    },
    Allowed {
        file: "crates/volt-hir/src/constraints/walk.rs",
        function: "builtin_bridge",
        reason: "yerleşik CDC primitifinin geçiş register'ları (`<örnek>_<ad>`): sv-emit \
                 `builtin_prim` adlandırmasının kopyası, aynı nedenle",
        until: "B2: kısıt modeli hücre adlarını RTL IR'den okur (v0.2.0)",
    },
    Allowed {
        file: "crates/volt-hir/src/constraints/walk.rs",
        function: "reset_chains",
        reason: "ham reset bırakma zinciri (`rst_sync_<saat>_stage<i>`): sv-emit `reset_sync` \
                 adlandırmasının kopyası, aynı nedenle",
        until: "B2: kısıt modeli hücre adlarını RTL IR'den okur (v0.2.0)",
    },
];

/// `Trit`'in kodlamasını kodlama katmanından (`volt_ast::trit_code`)
/// okuyanlar (#436). Bit sayısını `Scalar::bits`'ten okumak buraya girmez
/// (ADR-0139 §2: genişliğin yeri orası).
const ALLOWED_TRIT: [Allowed; 9] = [
    Allowed {
        file: "crates/volt-ast/src/struct_layout.rs",
        function: "leaf_or_nested",
        reason: "Trit yaprağının işareti (`Leaf::signed`): struct düzeni Trit'in kodunu dile \
                 açar (ADR-0077 Karar 3); test raporu ve SV dilimi işareti buradan okur",
        until: "kalıcı: struct düzeni kodlama katmanının parçasıdır (ADR-0139 §2)",
    },
    Allowed {
        file: "crates/volt-hir/src/ty.rs",
        function: "is_signed",
        reason: "tip denetiminin işaret kaynağı (ADR-0141): Trit'in işaretli oluşu değer \
                 kümesinin değil 2 bitlik kodun bilgisidir",
        until: "ADR-0139 Aşama 2: ara temsil kodlamayı değer kümesinden ayrı taşır",
    },
    Allowed {
        file: "crates/volt-ir/src/build.rs",
        function: "lower",
        reason: "IR'nin Trit kodlaması (`Layout::TritCodes`) kodları katmandan alır: IR \
                 kodlamayı değer kümesinden ayrı taşır (ADR-0139 §3, ADR-0186)",
        until: "kalıcı: IR'nin kodlaması kodlama katmanından doldurulur (tasarım notu \
                §10.13, karar A)",
    },
    Allowed {
        file: "crates/volt-ir/src/verify.rs",
        function: "agrees",
        reason: "doğrulayıcının D1 kuralı Trit kodlamasını katmanın tablosuna karşı denetler \
                 (ADR-0186); çıktı üretmez, yalnız reddeder",
        until: "kalıcı: doğrulayıcı kodlamayı kodlama katmanına karşı denetler",
    },
    Allowed {
        file: "crates/volt-sv-emit/src/lib.rs",
        function: "sig_of_typeref",
        reason: "Trit sinyalinin SV bildirimi (`logic signed [1:0]`): üretici işareti AST \
                 tipinden kurar",
        until: "ADR-0139 Aşama 2: üretici kodlamayı ara temsilden okur",
    },
    Allowed {
        file: "crates/volt-sv-emit/src/trit.rs",
        function: "sv_code",
        reason: "`Trit * x` seçicisinin karşılaştırdığı kodun SV literali (ADR-0062 Karar 2)",
        until: "ADR-0139 Aşama 2: üretici kodlamayı ara temsilden okur",
    },
    Allowed {
        file: "crates/volt-sv-emit/src/trit.rs",
        function: "try_emit_trit_mul",
        reason: "seçici +1 ve -1'in kodunu seçer; öteki iki kod `else` dalında 0 verir \
                 (ADR-0062 Karar 2)",
        until: "ADR-0139 Aşama 2: üretici kodlamayı ara temsilden okur",
    },
    Allowed {
        file: "crates/volt-sv-emit/src/waves.rs",
        function: "trit_table",
        reason: "dalga süzgecinin kod → değer satırları (ADR-0092): görüntüleyici kodu görür",
        until: "kalıcı: dalga dosyası kodu taşır; tablo kodlama katmanından okunur",
    },
    Allowed {
        file: "crates/volt-sv-emit/src/waves.rs",
        function: "invalid_label",
        reason: "kullanılmayan kodun dalga formundaki etiketi: işaretli okunuşu (`invalid -2`)",
        until: "kalıcı: dalga dosyası kodu taşır; etiket kodlama katmanından okunur",
    },
];

/// `Trit`'in kodlamasının bir sonucunu tabloyu okumadan bilen yer: dosya,
/// fonksiyon, bildiği ve onu listeden çıkaracak adım.
struct Unlinked {
    file: &'static str,
    function: &'static str,
    knows: &'static str,
    until: &'static str,
}

/// Envanterin (`docs/design/ikili-varsayimlar-envanteri.md`, "Trit'in
/// temsilini bilen yerler") tablosundan kalanlar (#436). Liste taşındıkça
/// küçülür; yeni bir girdi bir ADR ister.
const TRIT_UNLINKED: [Unlinked; 9] = [
    Unlinked {
        file: "crates/volt-ast/src/struct_layout.rs",
        function: "has_enum_or_trit",
        knows: "Trit yaprağında her kod geçerli değildir (`10`): `bits → struct` yasağı",
        until: "kalıcı: ADR-0077 Karar 4'ün kuralı; kullanılmayan kodun varlığını \
                `trit_code::UNUSED` taşır",
    },
    Unlinked {
        file: "crates/volt-hir/src/typeck/structs.rs",
        function: "check_bits_to_struct",
        knows: "ham bitler geçersiz bir Trit kodu taşıyabilir (E2009)",
        until: "kalıcı: ADR-0077 Karar 4'ün kuralı (`has_enum_or_trit`'i okur)",
    },
    Unlinked {
        file: "crates/volt-hir/src/typeck/instance.rs",
        function: "check_memory_element",
        knows: "RAM öğesinin başlangıç bitleri geçersiz bir Trit kodu olabilir (E2009)",
        until: "kalıcı: ADR-0087'nin kuralı",
    },
    Unlinked {
        file: "crates/volt-hir/src/typeck/cast.rs",
        function: "check_cast_legal",
        knows: "Trit yalnız işaretli sayıya genişler (genişlik `Scalar`'dan); sayısal → Trit \
                yasak, çünkü her kod bir değer değildir",
        until: "ADR-0139 Aşama 3: değer kümesi sınırının kuralları kendi ADR'siyle",
    },
    Unlinked {
        file: "crates/volt-hir/src/typeck/binop.rs",
        function: "trit_arith_result",
        knows: "Trit yalnız işaretli tiple çarpılır; Trit ± Trit i3'tür",
        until: "kalıcı: type-inference.md §3.3'ün tip kuralı (değer kümesi, kod değil)",
    },
    Unlinked {
        file: "crates/volt-hir/src/sim_port.rs",
        function: "scalar_width",
        knows: "test dili Trit portunu sayı olarak yazmaz (kodu dışarı açmaz)",
        until: "#430: test dili Trit'i -1, 0, 1 değeriyle sürer ve bekler",
    },
    Unlinked {
        file: "crates/volt-sv-emit/src/trit_shape.rs",
        function: "is_trit_by_shape",
        knows: "tablonun tanımadığı ad yolunda (fn açılımının hijyenle kopyaladığı const) \
                Trit oluşu bildirimden okunur; tanımadığı Trit'in çarpımı düz SV `*` olur: \
                yalnız 2 bitlik ikiye tümleyen kodda doğru. Çarpım, eksi, `if` ve match \
                iç hatadır (ADR-0185); tablodaki düğümün cevabı tablodandır (#467)",
        until: "ADR-0136 Aşama 3: üretici ara temsili okur, sözdizimsel tanıma kalkar \
                (ADR-0178 Karar 2)",
    },
    Unlinked {
        file: "crates/volt-sv-emit/src/trit.rs",
        function: "trit_sum_sig",
        knows: "Trit ± Trit 3 bit işaretlidir (tip denetiminin `trit_arith_result`'ının \
                kopyası; yalnız `width_of` okur)",
        until: "ADR-0136 Aşama 3: toplamın genişliği ara temsilden (işlenenlerin Trit oluşu \
                #467'den beri tablodan; 3 bit burada yazılı kaldı)",
    },
    Unlinked {
        file: "crates/volt-difftest/src/harness.rs",
        function: "vectors",
        knows: "Trit portunun giriş vektörleri `00`, `01`, `11` kodlarıdır",
        until: "kalıcı: başvuru modeli derleyiciden bağımsızdır, `volt-*` bağımlılığı almaz \
                (ADR-0108)",
    },
];

/// İzlenen bir sözdizimsel kural: adı, tanımının dosyası (taranmaz), izin
/// listesi, çağrıyı gizleyen joker içe aktarma ve hata metninin parçaları.
struct Tracked {
    name: &'static str,
    definition: &'static str,
    allowed: &'static [Allowed],
    glob: &'static str,
    what: &'static str,
    why: &'static str,
    how: &'static str,
}

const SIGNAL_CLASS: Tracked = Tracked {
    name: "signal_class",
    definition: "crates/volt-ast/src/alias.rs",
    allowed: &ALLOWED,
    glob: "alias::*",
    what: "sözdizimsel sınıflamanın (`volt_ast::alias::signal_class`) çağıranları izin \
           listesiyle uyuşmuyor",
    why: "derleyici çıktısını (üretilen dosyalar, tanılar, test sonuçları) etkileyen \
          saat/reset kararı tip denetiminden ya da ad çözümlemeden gelir; takma ad zinciri \
          aynı bilginin ikinci hesabıdır ve ondan ayrışabilir (#415). Zincir yalnız tip \
          denetimine ulaşamayan yerlerde, nedeni yazılı olarak kalır (ADR-0137).",
    how: "yeni kod portun sınıfını `volt_hir::port_class::DefTypes`'tan okusun \
          (`class`, `port`, `is_clock_port`, `is_raw_reset`). Yer tip denetiminden gerçekten önce \
          koşuyorsa (ayrıştırıcı, editör yardımcısı) nedenini ve onu kaldıracak adımı yazarak \
          `ALLOWED`'a ekle; ADR-0137'nin geçiş sırasına uymuyorsa önce bir ADR. Artık çağırmayan \
          girdiyi listeden sil; içe aktarmayı adıyla (`use volt_ast::alias::signal_class`) yaz.",
};

const RESET_SAMPLERS: Tracked = Tracked {
    name: "samples_reset",
    definition: "crates/volt-sv-emit/src/reset_sync.rs",
    allowed: &ALLOWED_RESET,
    glob: "reset_sync::*",
    what: "reset örnekleyen saat kuralının sv-emit kopyasının (`reset_sync::samples_reset`) \
           çağıranları izin listesiyle uyuşmuyor",
    why: "bir reset'i hangi saatlerin örneklediği volt-hir'de tek fonksiyondadır \
          (`rdc::facts::reset_samplers`, ADR-0137); sv-emit'teki kopya ondan ayrışabilir ve \
          ayrışma çocuğun reset'ini yanlış saatin zinciriyle bırakır (#507).",
    how: "yeni kod kopyayı çağırmasın; çağırması gerekiyorsa nedenini ve onu kaldıracak \
          adımı (C3, RTL IR) yazarak `ALLOWED_RESET`'e ekle. Artık çağırmayan girdiyi sil; \
          içe aktarmayı adıyla yaz.",
};

const SYNC_CAPTURE: Tracked = Tracked {
    name: "sync_capture_clock",
    definition: "crates/volt-sv-emit/src/sync_capture.rs",
    allowed: &ALLOWED_CAPTURE,
    glob: "sync_capture::*",
    what: "`sync()` yakalama saati kuralının sv-emit kopyasının            (`sync_capture::sync_capture_clock`) çağıranları izin listesiyle uyuşmuyor",
    why: "bir `sync()` kaynağının alanı alan çıkarımında bellidir; kısıt modeli ve E3016 onu           oradan okur (ADR-0153). sv-emit'teki kopya ondan ayrışırsa kısıt dosyası olmayan bir           yakalama register'ını hedef alır ya da port kaynağı yakalanmadan senkronize edilir           (#421).",
    how: "yeni kod kopyayı çağırmasın; çağırması gerekiyorsa nedenini ve onu kaldıracak adımı           (A2b, RTL IR) yazarak `ALLOWED_CAPTURE`'a ekle. Artık çağırmayan girdiyi sil; içe           aktarmayı adıyla yaz.",
};

const GENERATED_FLOPS: Tracked = Tracked {
    name: "generated_flop",
    definition: "crates/volt-hir/src/constraints/cells.rs",
    allowed: &ALLOWED_CELLS,
    glob: "cells::*",
    what: "sv-emit'in flop adlandırmasının kısıt modelindeki kopyasının \
           (`constraints::cells::generated_flop`) çağıranları izin listesiyle uyuşmuyor",
    why: "kısıt dosyası bir flop'u üretilen SV'deki adıyla seçer (`get_cells {<ad>_reg*}`); \
          senkronizör, reset zinciri ve primitif register'larının adını sv-emit koyar, kısıt \
          modelindeki kopya ondan ayrışırsa desen hiçbir hücreyi bulmaz ya da başka bir \
          flop'u seçer (#219, #511, ADR-0154).",
    how: "yeni kod kopyayı çağırmasın; register'ın kendi adları `cells::signal_cells`'ten \
          gelir. Üretilen bir flop'u adlandırmak gerekiyorsa nedenini ve onu kaldıracak adımı \
          (B2, RTL IR) yazarak `ALLOWED_CELLS`'e ekle. Artık çağırmayan girdiyi sil; içe \
          aktarmayı adıyla yaz.",
};

/// Trit'in sözdiziminden tanınmasını çağıranlar (#467, ADR-0178 Karar 2).
const ALLOWED_TRIT_SHAPE: [Allowed; 1] = [Allowed {
    file: "crates/volt-sv-emit/src/trit.rs",
    function: "is_trit",
    reason: "tip denetiminin tablosunda olmayan düğüm: fn açılımının hijyenle kopyaladığı \
             ad yolu (üretici her zaman tabloyla koşar; öteki kopyalar kökenini taşır, \
             ADR-0185); tablodaki düğümün cevabı tablodandır",
    until: "ADR-0136 Aşama 3: üretici ara temsili okur (v0.2.0)",
}];

const TRIT_SHAPE: Tracked = Tracked {
    name: "is_trit_by_shape",
    definition: "crates/volt-sv-emit/src/trit_shape.rs",
    allowed: &ALLOWED_TRIT_SHAPE,
    glob: "trit_shape::*",
    what: "Trit'in sözdiziminden tanınmasının (`is_trit_by_shape`) çağıranları izin \
           listesiyle uyuşmuyor",
    why: "bir ifadenin Trit oluşunu tip denetimi bilir ve tabloya yazar; üretici onu \
          biçiminden tahmin edince tanımadığı biçimde çarpım seçici yerine `*`, eksi de bir \
          bit dar yazıldı ve değer sessizce yanlış çıktı (#463, #467). Tahmin yalnız tablonun \
          tanımadığı düğüm için, tek çağıranla kalır (ADR-0178).",
    how: "yeni kod `Emitter::is_trit`'i çağırsın: tabloyu önce o okur. Sözdizimsel tanımayı \
          doğrudan çağırmak gerekiyorsa nedenini ve onu kaldıracak adımı yazarak \
          `ALLOWED_TRIT_SHAPE`'e ekle; önce bir ADR. Artık çağırmayan girdiyi sil.",
};

const TRIT_CODE: Tracked = Tracked {
    name: "trit_code",
    definition: "crates/volt-ast/src/trit_code.rs",
    allowed: &ALLOWED_TRIT,
    // Öğeyi tek tek içe aktarmak da (`use volt_ast::trit_code::POS`)
    // kullanımı adsız bırakır: modül adıyla okunur.
    glob: "trit_code::",
    what: "`Trit`'in kodlamasını (`volt_ast::trit_code`) okuyanlar izin listesiyle uyuşmuyor",
    why: "`Trit`'in kodu (2 bit, işaretli, +1 = `01`, -1 = `11`, `10` kullanılmaz; ADR-0062) \
          tek yerde durur ve onu bilen her yer sayılır: kodu bilen yer ne kadar azsa \
          kodlamayı ara temsilin arkasına almak o kadar küçük bir iştir (ADR-0139 §2, Aşama \
          1). Tabloyu okumayan bir kopya ondan ayrışabilir.",
    how: "yeni kod Trit'in kodunu bilmek zorunda mı? Değilse tip denetiminin sonucunu \
          (genişlik ve işaret: `TypeArena::bit_width`, `is_signed`) ya da `Scalar::bits`'i \
          okusun. Zorundaysa `volt_ast::trit_code`'u modül adıyla okusun (`trit_code::POS`) \
          ve nedeniyle, onu kaldıracak adımla `ALLOWED_TRIT`'e girsin. Artık okumayan \
          girdiyi sil.",
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Satırın yorum dışı kısmı (`//` sonrası atılır).
fn code_of(line: &str) -> &str {
    line.find("//").map_or(line, |i| &line[..i])
}

/// `ad` kelime olarak geçiyor mu (`signal_class_x` ya da `x_signal_class`
/// değil).
fn mentions(code: &str, name: &str) -> bool {
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    code.match_indices(name).any(|(i, _)| {
        let before = code[..i].chars().next_back();
        let after = code[i + name.len()..].chars().next();
        !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
    })
}

/// `fn ad` satırıysa fonksiyonun adı.
fn fn_name(line: &str) -> Option<&str> {
    let mut rest = line.trim_start();
    for prefix in ["pub(crate) ", "pub(super) ", "pub ", "const ", "async "] {
        rest = rest.strip_prefix(prefix).unwrap_or(rest);
    }
    let rest = rest.strip_prefix("fn ")?;
    let end = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    (end > 0).then(|| &rest[..end])
}

/// Bir kaynak metindeki başvurular: içe aktarma satırları ayrı, gerisi
/// içinde bulunduğu fonksiyonla. Dönüş: (fonksiyon başvuruları, kural dışı
/// içe aktarmalar).
fn references(text: &str, t: &Tracked) -> (Vec<String>, Vec<String>) {
    let mut calls = Vec::new();
    let mut bad_imports = Vec::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        if let Some(name) = fn_name(line) {
            current = Some(name.to_string());
        }
        let code = code_of(line);
        let trimmed = code.trim_start();
        let import = trimmed.starts_with("use ") || trimmed.starts_with("pub use ");
        // Modül bildirimi (`pub mod trit_code;`) başvuru değildir.
        if trimmed.starts_with("mod ") || trimmed.starts_with("pub mod ") {
            continue;
        }
        // `alias::*` içe aktarması çağrıları adsız bırakır; başka adla içe
        // aktarma da öyle.
        if import && code.contains(t.glob) {
            bad_imports.push(line.trim().to_string());
        }
        if !mentions(code, t.name) {
            continue;
        }
        if import {
            if code.contains(&format!("{} as ", t.name)) {
                bad_imports.push(line.trim().to_string());
            }
            continue;
        }
        calls.push(
            current
                .clone()
                .unwrap_or_else(|| "<fonksiyon dışı>".to_string()),
        );
    }
    (calls, bad_imports)
}

/// Bütün `crates/*/src/**/*.rs` dosyaları: (depo köküne göre yol, metin).
fn sources() -> Vec<(String, String)> {
    let root = repo_root();
    let mut files = Vec::new();
    let crates = std::fs::read_dir(root.join("crates")).expect("crates/ okunmalı");
    let mut dirs: Vec<PathBuf> = crates.filter_map(|e| e.ok().map(|e| e.path())).collect();
    dirs.sort();
    for dir in dirs {
        rust_files(&dir.join("src"), &mut files);
    }
    files
        .into_iter()
        .map(|path| {
            let rel = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .display()
                .to_string()
                .replace('\\', "/");
            let text = std::fs::read_to_string(&path).expect("kaynak okunmalı");
            (rel, text)
        })
        .collect()
}

/// Bütün `src/` dosyalarındaki (dosya, fonksiyon) başvuruları ve kural dışı
/// içe aktarmalar.
fn scan(t: &Tracked) -> (BTreeSet<(String, String)>, Vec<String>) {
    let mut found = BTreeSet::new();
    let mut bad = Vec::new();
    for (rel, text) in sources() {
        if rel == t.definition {
            continue;
        }
        let (calls, imports) = references(&text, t);
        for f in calls {
            found.insert((rel.clone(), f));
        }
        bad.extend(imports.into_iter().map(|l| format!("{rel}: {l}")));
    }
    (found, bad)
}

/// Taramanın sonucunu izin listesiyle karşılaştırır; ADR-0125 biçiminde
/// hata metni.
fn verdict(
    t: &Tracked,
    found: &BTreeSet<(String, String)>,
    bad_imports: &[String],
) -> Result<(), String> {
    let allowed: BTreeSet<(String, String)> = t
        .allowed
        .iter()
        .map(|a| (a.file.to_string(), a.function.to_string()))
        .collect();
    let new: Vec<_> = found.difference(&allowed).collect();
    let stale: Vec<_> = allowed.difference(found).collect();
    if new.is_empty() && stale.is_empty() && bad_imports.is_empty() {
        return Ok(());
    }
    let mut m = String::new();
    let _ = writeln!(m, "{}", t.what);
    let _ = writeln!(m, "ne oldu:");
    for (file, function) in &new {
        let _ = writeln!(m, "  listede olmayan çağıran: {file} `{function}`");
    }
    for (file, function) in &stale {
        let _ = writeln!(m, "  listede ama artık çağırmıyor: {file} `{function}`");
    }
    for line in bad_imports {
        let _ = writeln!(m, "  çağrıyı gizleyen içe aktarma: {line}");
    }
    let _ = writeln!(m, "neden: {}", t.why);
    let _ = writeln!(m, "ne yapabilirsin: {}", t.how);
    Err(m)
}

#[test]
fn every_caller_of_the_syntactic_class_is_on_the_allowlist() {
    check_tracked(&SIGNAL_CLASS);
}

#[test]
fn every_caller_of_the_emitter_reset_sampler_rule_is_on_the_allowlist() {
    check_tracked(&RESET_SAMPLERS);
}

#[test]
fn every_caller_of_the_emitter_sync_capture_rule_is_on_the_allowlist() {
    check_tracked(&SYNC_CAPTURE);
}

#[test]
fn every_caller_of_the_constraint_flop_name_copy_is_on_the_allowlist() {
    check_tracked(&GENERATED_FLOPS);
}

fn check_tracked(t: &Tracked) {
    let (found, bad) = scan(t);
    let mut report = String::new();
    for a in t.allowed {
        let _ = writeln!(
            report,
            "  {} `{}`: {} | {}",
            a.file, a.function, a.reason, a.until
        );
    }
    println!("izin listesi ({} çağıran):\n{report}", t.allowed.len());
    assert!(
        !found.is_empty(),
        "tarama hiç çağıran bulmadı: yol yanlış mı?"
    );
    if let Err(m) = verdict(t, &found, &bad) {
        panic!("{m}");
    }
}

/// Listede olmayan çağıran ve artık çağırmayan girdi testi düşürür; mesaj
/// ADR-0125'in üç parçasını taşır.
#[test]
fn a_new_caller_or_a_stale_entry_fails_with_what_why_and_how() {
    let mut found: BTreeSet<(String, String)> = ALLOWED
        .iter()
        .map(|a| (a.file.to_string(), a.function.to_string()))
        .collect();
    assert!(verdict(&SIGNAL_CLASS, &found, &[]).is_ok());
    found.insert((
        "crates/volt-sv-emit/src/lib.rs".to_string(),
        "clock_ports_of".to_string(),
    ));
    let first = found.iter().next().cloned().expect("girdi");
    found.remove(&first);
    let message = verdict(
        &SIGNAL_CLASS,
        &found,
        &["x.rs: use volt_ast::alias::*;".to_string()],
    )
    .expect_err("yeni çağıran testi düşürmeli");
    for part in [
        "ne oldu:",
        "neden:",
        "ne yapabilirsin:",
        "listede olmayan çağıran: crates/volt-sv-emit/src/lib.rs `clock_ports_of`",
        &format!("listede ama artık çağırmıyor: {} `{}`", first.0, first.1),
        "çağrıyı gizleyen içe aktarma: x.rs: use volt_ast::alias::*;",
    ] {
        assert!(message.contains(part), "`{part}` yok:\n{message}");
    }
}

/// Tarayıcı çağrıyı içinde bulunduğu fonksiyona bağlar; yorumdaki ad,
/// başka bir adın parçası ve adıyla içe aktarma sayılmaz; başka adla içe
/// aktarma kural dışıdır.
#[test]
fn the_scanner_finds_calls_by_function_and_ignores_comments() {
    let text = "use volt_ast::alias::{signal_class, SignalClass};\n\
                /// `signal_class` belgede\n\
                pub(super) fn first(ast: &A) -> bool {\n    \
                    // signal_class yorumda\n    \
                    let x = my_signal_class(ast);\n    \
                    signal_class(ast, t) == SignalClass::Clock\n\
                }\n\
                fn second() {\n    \
                    ports.iter().map(|p| volt_ast::alias::signal_class(a, p.ty))\n\
                }\n\
                use volt_ast::alias::signal_class as sc;\n";
    let (calls, bad) = references(text, &SIGNAL_CLASS);
    assert_eq!(calls, vec!["first".to_string(), "second".to_string()]);
    assert_eq!(
        bad,
        vec!["use volt_ast::alias::signal_class as sc;".to_string()]
    );
}

#[test]
fn every_caller_of_the_syntactic_trit_recognition_is_on_the_allowlist() {
    check_tracked(&TRIT_SHAPE);
}

#[test]
fn every_reader_of_the_trit_encoding_is_on_the_allowlist() {
    check_tracked(&TRIT_CODE);
}

/// `fn ad` satırından bir sonraki `fn` satırına kadar olan metin, yorumsuz.
fn function_text(text: &str, name: &str) -> Option<String> {
    let mut out: Option<String> = None;
    for line in text.lines() {
        match (fn_name(line), out.is_some()) {
            (Some(found), false) if found == name => out = Some(String::new()),
            (Some(_), true) => break,
            _ => {}
        }
        if let Some(body) = out.as_mut() {
            body.push_str(code_of(line));
            body.push('\n');
        }
    }
    out
}

/// [`TRIT_UNLINKED`]'in bir kaynak ağacına göre eskimiş girdileri: dosyası
/// ya da fonksiyonu kalmamış, ya da fonksiyonu artık Trit'i anmayan.
fn stale_unlinked(sources: &[(String, String)]) -> Vec<String> {
    let mut stale = Vec::new();
    for u in &TRIT_UNLINKED {
        let Some((_, text)) = sources.iter().find(|(rel, _)| rel == u.file) else {
            stale.push(format!("{}: dosya yok", u.file));
            continue;
        };
        match function_text(text, u.function) {
            None => stale.push(format!("{} `{}`: fonksiyon yok", u.file, u.function)),
            Some(body) if !body.to_lowercase().contains("trit") => {
                stale.push(format!("{} `{}`: artık Trit'i anmıyor", u.file, u.function))
            }
            Some(_) => {}
        }
    }
    stale
}

/// Tabloyu okumadan bilen yerler: her girdi hâlâ var ve Trit'i anıyor.
/// Yeni bir yeri bu test bulamaz (okunacak bir ad yoktur); bulduğu,
/// taşınmış ya da silinmiş bir yerin listede kalmasıdır.
#[test]
fn every_unlinked_trit_place_still_exists_and_mentions_trit() {
    let mut report = String::new();
    for u in &TRIT_UNLINKED {
        let _ = writeln!(
            report,
            "  {} `{}`: {} | {}",
            u.file, u.function, u.knows, u.until
        );
    }
    println!(
        "tabloyu okumadan bilen yerler ({}):\n{report}",
        TRIT_UNLINKED.len()
    );
    let stale = stale_unlinked(&sources());
    assert!(
        stale.is_empty(),
        "`Trit`'in kodlamasını tabloyu okumadan bilen yerlerin listesi eskimiş\n\
         ne oldu:\n  {}\n\
         neden: liste ikili varsayımlar envanterinin Trit satırlarını \
         güncel tutar (ADR-0139 Aşama 1); taşınan ya da kalkan bir yer listede kalırsa liste \
         küçülmez.\n\
         ne yapabilirsin: yer `volt_ast::trit_code`'u okumaya başladıysa girdiyi \
         `TRIT_UNLINKED`'den sil (tarama onu `ALLOWED_TRIT`'te ister); adı değiştiyse girdiyi \
         düzelt; kalktıysa sil.",
        stale.join("\n  ")
    );
}

/// `Trit` kodlarının SV literalleri (`2'sb00` ... `2'sb11`), tablodan.
fn trit_sv_literals() -> Vec<String> {
    let width = trit_code::WIDTH;
    (0..1u32 << width)
        .map(|code| format!("{width}'sb{code:0digits$b}", digits = width as usize))
        .collect()
}

/// Bir kaynak metinde, yorum dışında, bir Trit kodunu SV literali olarak
/// elle yazan fonksiyonlar.
fn hand_written_trit_codes(text: &str) -> Vec<String> {
    let literals = trit_sv_literals();
    let mut out = Vec::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        if let Some(name) = fn_name(line) {
            current = Some(name.to_string());
        }
        let code = code_of(line);
        if literals.iter().any(|l| code.contains(l.as_str())) {
            out.push(
                current
                    .clone()
                    .unwrap_or_else(|| "<fonksiyon dışı>".to_string()),
            );
        }
    }
    out
}

/// Kodu elle yazan yer yok: üretici literali `trit_code`'dan kurar.
#[test]
fn no_source_writes_a_trit_code_as_an_sv_literal_by_hand() {
    let mut found = Vec::new();
    for (rel, text) in sources() {
        for function in hand_written_trit_codes(&text) {
            found.push(format!("{rel} `{function}`"));
        }
    }
    assert!(
        found.is_empty(),
        "bir `Trit` kodu SV literali olarak elle yazılmış\n\
         ne oldu:\n  {}\n\
         neden: Trit'in kodları tek yerde durur (`volt_ast::trit_code`, ADR-0139 §2); elle \
         yazılan bir `2'sb11` tablodan ayrışabilir ve tarama onu okuyan olarak sayamaz.\n\
         ne yapabilirsin: literali tablodan kur (`volt-sv-emit/src/trit.rs` `sv_code`) ve \
         okuyan fonksiyonu `ALLOWED_TRIT`'e ekle.",
        found.join("\n  ")
    );
}

/// `volt explain waves`'in metni kullanılmayan kodu tablonun okuduğu gibi
/// adlandırır (`invalid -2`); metin elle yazılıdır, bu test onu tabloya
/// bağlar.
#[test]
fn the_explain_text_names_the_unused_trit_code_as_the_table_reads_it() {
    let path = "crates/volt-diagnostics/src/explain/topics.rs";
    let text = std::fs::read_to_string(repo_root().join(path)).expect("kaynak okunmalı");
    let reading = trit_code::signed_reading(trit_code::UNUSED).expect("iki bitlik kod");
    let label = format!("'invalid {reading}'");
    assert_eq!(label, "'invalid -2'");
    assert_eq!(
        text.matches(label.as_str()).count(),
        2,
        "{path}: `{label}` İngilizce ve Türkçe metinde birer kez geçmeli"
    );
}

/// Okuyan tarayıcısı: modül bildirimi başvuru değildir, öğeyi tek tek içe
/// aktarmak kural dışıdır, modül adıyla okuma fonksiyonuna bağlanır.
#[test]
fn the_trit_scanner_counts_module_reads_and_rejects_item_imports() {
    let text = "pub mod trit_code;\n\
                use volt_ast::trit_code;\n\
                use volt_ast::trit_code::POS;\n\
                use volt_ast::trit_code::{NEG, ZERO};\n\
                fn reads() -> u32 {\n    \
                    trit_code::POS\n\
                }\n\
                fn silent() -> u32 {\n    \
                    // trit_code::NEG yorumda\n    \
                    my_trit_code()\n\
                }\n";
    let (calls, bad) = references(text, &TRIT_CODE);
    assert_eq!(calls, vec!["reads".to_string()]);
    assert_eq!(
        bad,
        vec![
            "use volt_ast::trit_code::POS;".to_string(),
            "use volt_ast::trit_code::{NEG, ZERO};".to_string(),
        ]
    );
}

/// Elle yazılan kodun tarayıcısı: dört literalin her biri bulunur, yorumdaki
/// ve işaretsiz (`2'b11`, enum kodu) yazım sayılmaz.
#[test]
fn the_hand_written_code_scanner_finds_each_signed_literal() {
    assert_eq!(trit_sv_literals(), ["2'sb00", "2'sb01", "2'sb10", "2'sb11"]);
    let text = "const TOP: &str = \"2'sb10\";\n\
                fn zero() -> &'static str {\n    \"2'sb00\"\n}\n\
                fn pos() -> &'static str {\n    \"x == 2'sb01\"\n}\n\
                fn neg() -> &'static str {\n    \"2'sb11\"\n}\n\
                fn clean() -> &'static str {\n    \
                    // 2'sb11 yorumda\n    \
                    \"2'b11 3'sb011\"\n\
                }\n";
    assert_eq!(
        hand_written_trit_codes(text),
        ["<fonksiyon dışı>", "zero", "pos", "neg"]
    );
}

/// Eskimiş girdi: dosyası olmayan, fonksiyonu olmayan ve Trit'i anmayan
/// yer ayrı ayrı bildirilir; bugünkü ağaçta hiçbiri yok.
#[test]
fn a_stale_unlinked_entry_is_reported_with_its_reason() {
    assert_eq!(stale_unlinked(&sources()), Vec::<String>::new());
    let first = &TRIT_UNLINKED[0];
    let second = &TRIT_UNLINKED[1];
    let mut tree: Vec<(String, String)> = sources()
        .into_iter()
        .filter(|(rel, _)| rel != first.file)
        .collect();
    for (rel, text) in &mut tree {
        if rel == second.file {
            *text = format!(
                "fn {}() {{\n    // Trit yorumda\n    0\n}}\n",
                second.function
            );
        }
    }
    let stale = stale_unlinked(&tree);
    assert!(
        stale.contains(&format!("{}: dosya yok", first.file)),
        "{stale:?}"
    );
    assert!(
        stale.contains(&format!(
            "{} `{}`: artık Trit'i anmıyor",
            second.file, second.function
        )),
        "{stale:?}"
    );
    let third = TRIT_UNLINKED
        .iter()
        .find(|u| u.file != first.file && u.file != second.file)
        .expect("üçüncü dosya");
    for (rel, text) in &mut tree {
        if rel == third.file {
            *text = "fn other() {}\n".to_string();
        }
    }
    assert!(
        stale_unlinked(&tree).contains(&format!(
            "{} `{}`: fonksiyon yok",
            third.file, third.function
        )),
        "{third:?}",
        third = third.function
    );
}

#[test]
fn function_text_is_the_function_without_its_comments() {
    let text = "fn a() {\n    1 // bir\n}\n\nfn b() {\n    2\n}\n";
    assert_eq!(
        function_text(text, "a").as_deref(),
        Some("fn a() {\n    1 \n}\n\n")
    );
    assert_eq!(
        function_text(text, "b").as_deref(),
        Some("fn b() {\n    2\n}\n")
    );
    assert_eq!(function_text(text, "c"), None);
}
