//! Türkçe uzun kod açıklamaları (`volt explain`, cli-contract.md §9).
//!
//! Terminoloji: docs/spec/GLOSSARY.md — BAĞLAYICI. `match` bilinçli
//! olarak joker kolsuz: yeni kod eklenince derleyici en.rs ile tr.rs'yi
//! birlikte zorlar. Kod parçacıkları, sinyal isimleri ve API adları
//! her iki dilde de ÇEVRİLMEDEN kalır (GLOSSARY.md §0).

use super::Explanation;
use crate::code::ErrorCode;

/// `code` için uzun Türkçe açıklama (cli-contract.md §9).
pub fn explanation(code: ErrorCode) -> Explanation {
    use ErrorCode::*;
    match code {
        // ─── Sözdizimi (grammar-full.ebnf §18) ───
        E0001 => Explanation::new(
            "Beklenmeyen token",
            "Ayrıştırıcı bu konumda geçerli olmayan bir token buldu.",
            "Dilbilgisi hangi token'ın hangisini izleyebileceğini kesin olarak tanımlar. Yersiz bir token genellikle yazım hatası, eksik bir ayraç ya da başka dilden alışkanlıkla yazılmış sözdizimi demektir. Ayrıştırıcı bir sonraki güvenli noktadan devam eder; sonraki tanılar gürültü olabilir — her zaman önce ilk hatayı düzeltin.",
            "module Counter {\n    out count : u8 = = 0    // ✗ E0001: ikinci '='\n}",
            "module Counter {\n    out count : u8 = 0      // ✓\n}",
        ),
        E0002 => Explanation::new(
            "Eksik kapanış ayracı",
            "Bir '{', '(' veya '[' açıldı ama hiç kapanmadı.",
            "Her ayraç dengeli olmalıdır. Tanı, kapanışın beklendiği noktayı ve ait olduğu açılışı gösterir. Genellikle düzenleme sırasında silinen bir satırdan ya da yanlış yere konmuş bir süslü parantezden kaynaklanır.",
            "module M {\n    in a : u1\n// ✗ E0002: '}' eksik",
            "module M {\n    in a : u1\n}               // ✓",
        ),
        E0003 => Explanation::new(
            "Ayrılmış anahtar kelime",
            "Bu anahtar kelime Volt diline ait ama bu sürümde henüz desteklenmiyor.",
            "Volt, planlanan özellikler için anahtar kelimeleri önceden ayırır; böylece bugün yazılan kod, özellik geldiğinde sessizce anlam değiştirmez. Ayrılmış kelimeyi kullanmak, ilgili dil sürümü destekleyene kadar hatadır.\n\nAynı kod bu sürümün henüz yazamadığı bir çıktıyı da raporlar. Generic bir @mmio modülünün sürücüsü (--emit=c, rust, regmap, regmap-md, --check-regmap) bunlardan biridir: her örnek ayrı bir modüldür ve Volt henüz örnek başına sürücü yazmıyor (#516). volt check ve SystemVerilog bundan etkilenmez; @mmio'yu generic parametresi olmayan ve generic mantığı örnekleyen bir modüle yazın.",
            "trait Resettable {      // ✗ E0003: 'trait' ayrılmış\n}",
            "// Geçerli dil sürümünün özelliklerini kullanın;\n// kelimenin ne zaman geleceği için yol haritasına bakın.",
        )
        .with_note(
            "E0003, ayrışan ama henüz uygulanmamış yapılar için de verilir; örneğin modüllerde tip generic argümanı, generic struct port, Handshake payload'u olarak port bundle'ı ve henüz SystemVerilog eşlemesi olmayan geçerli Volt ('henüz desteklenmiyor: sinyal tipi olarak struct tipi 'P'', match muhafızları, extern modül örnekleri). Bunları yalnız `volt build` değil `volt check` ve editör de raporlar. Fonksiyonlarda: generic `fn`, `fn` üzerinde `requires`/`ensures` ve `fn` gövdesinde `for` E0003'tür (`fn` gövdesindeki `match` ifadesi desteklenir; match kolu muhafızı hâlâ E0003). `comb` bloğunda, blok içi `for`'da ve kontratta çağrı tel açılmadan yerinde açılır; bu yüzden fonksiyonun bitlerini seçtiği (`x[3:0]`) parametreye verilen argüman, parametre tipinde bir sinyal adı olmalıdır; orada `f(a ^ b)` E0003 verir. Çözüm: `fn`'i modül düzeyi bir `let`'ten çağırın (`let t = f(a ^ b)`, sonra `t`'yi kullanın) ya da argümanı modül düzeyi bir `let`'e bağlayıp adını verin. Değer olarak kullanılan skaler `const` literale katlanır (aritmetik, bit işlemleri, kaydırma, karşılaştırma, `&&`/`||`/`!`, `if`, `match`); başka bir şeyle (ör. cast ya da yerleşik çağrı) kurulan sabit, çıktıda tanımsız ad yerine E0003 alır ('değeri SystemVerilog üreticisinin katlayamadığı 'N' sabiti'). Çözüm: değeri bu işleçlerle yazın. Enum varyantının değeri de aynı biçimde katlanır: SystemVerilog üreticisinin katlayamadığı değer (`A = 5 as u8`, `A = clog2(32)`, `A = ~K & 7`), tasarımın kullandığı her enum için bir kez, değerin üstünde E0003 alır ('değerini SystemVerilog üreticisinin katlayamadığı 'E::A' enum varyantı'). Çözüm: değeri tamsayı literali olarak yazın (`A = 5`). Struct `const`'unun alanı ve sabit dizinin elemanı da, tasarım onları nerede kullanırsa kullansın, aynı biçimde katlanır; SystemVerilog üreticisinin katlayamadığı değer Volt yazımıyla E0003 alır ('değeri SystemVerilog üreticisinin katlayamadığı 'Q.a' sabiti', ''T[0]' sabiti' ...). Çözüm: o değeri tamsayı literali olarak yazın.",
        ),
        E0004 => Explanation::new(
            "Blok sonlandırma ismi uyuşmuyor",
            "Kapanış '}' sonrasındaki isteğe bağlı isim, kapattığı bloğun adını tekrar etmelidir.",
            "Sondaki 'module <isim>' etiketi uzun dosyaları okunur tutmak içindir: '}' işaretinin hangi bloğu kapattığını belgeler. Uyuşmayan isim ya yeniden adlandırma sonrası bayatlamış bir etiket ya da sandığınızdan farklı bir bloğu kapatan bir parantez demektir.",
            "module Counter {\n    // ...\n} module Timer          // ✗ E0004: 'Counter' bekleniyordu",
            "module Counter {\n    // ...\n} module Counter        // ✓ (veya etiketi kaldırın)",
        ),
        E0005 => Explanation::new(
            "Geçersiz sayısal literal",
            "Literal, tabanının izin vermediği bir rakam veya biçim içeriyor.",
            "İkilik literaller yalnız 0 ve 1, sekizlik literaller 0-7 içerebilir. Yanlış rakam neredeyse her zaman yazım hatasıdır; bazen de yanlış taban öneki kullanılmıştır.",
            "let mask = 0b1021       // ✗ E0005: '2' ikilik rakam değil",
            "let mask = 0b1011       // ✓",
        ),
        E0006 => Explanation::new(
            "Sıralı blokta '=' kullanıldı",
            "'on' bloğu içinde register'lara '=' ile değil '<=' ile atama yapılır.",
            "Sıralı ('on') bloklar saat kenarında olanları tanımlar; bloklamayan '<=' her register güncellemesinin kenar ÖNCESİ değerleri kullanmasını sağlar. '=' anında güncelleme anlamı taşır ki sıralı donanımda bu yoktur; Volt sessizce yorum değiştirmek yerine reddeder.",
            "on clk {\n    r = r + 1           // ✗ E0006\n}",
            "on clk {\n    r <= r + 1          // ✓\n}",
        ),
        E0007 => Explanation::new(
            "Kombinasyonel blokta '<=' kullanıldı",
            "'on' blokları dışında sinyallere '<=' ile değil '=' ile atama yapılır.",
            "Kombinasyonel atamalar her an etkin olan kablolamayı tanımlar; doğru operatör bloklayan '='dir. '<=' yalnız 'on' blokları içindeki register güncellemelerine aittir; karışıklık genellikle ifadenin yanlış türde bir blokta olduğunu gösterir. Modül düzeyinde 'r <= r + 1' bir karşılaştırma olarak okunur ve hiçbir şey yapmaz; bu yüzden o da reddedilir: register sonraki değerini 'on clk { r <= r + 1 }' içinde alır.",
            "wire y : u8\ny <= a + b              // ✗ E0007",
            "wire y : u8\ny = a + b               // ✓",
        ),
        E0008 => Explanation::new(
            "'if' ifadesinde 'else' eksik",
            "Değer üreten bir 'if', koşul yanlışken değerin ne olacağını da söylemelidir.",
            "Donanımda 'else'siz değer üreten bir 'if', önceki değerini hatırlamak zorunda kalır — bu bir latch'tir; zamanlama hatalarının ve simülasyon/sentez uyumsuzluğunun en yaygın kaynaklarından biridir. Volt, 'else' dalını zorunlu kılarak latch'i imkânsızlaştırır.",
            "y = if enable { a }         // ✗ E0008: !enable iken değer?",
            "y = if enable { a } else { 0 }   // ✓",
        ),
        E0009 => Explanation::new(
            "Geçersiz nitelik argümanı",
            "Nitelik (attribute) mevcut, ancak argümanının biçimi veya tipi yanlış.",
            "Her nitelik kabul ettiği argüman listesini kesin olarak tanımlar. Yanlış argüman ya yok sayılır ya da istemediğiniz bir anlama gelirdi; Volt bunu ayrıştırma aşamasında reddeder.",
            "@multicycle(\"two\")      // ✗ E0009: tamsayı bekler\nreg r : u8 = 0",
            "@multicycle(2)          // ✓\nreg r : u8 = 0",
        ),
        E0010 => Explanation::new(
            "Karşılaştırma operatörleri zincirlenemez",
            "'a < b < c' gibi ifadeler geçersizdir; iki karşılaştırmayı açıkça yazın.",
            "Çoğu dilde 'a < b < c' sessizce '(a < b) < c' olarak ayrıştırılır — bir boolean ile bir sayı karşılaştırılır ve bu neredeyse hiçbir zaman kastedilen değildir. Volt zinciri doğrudan reddeder; niyet açıkça yazılmalıdır.",
            "ok = a < b < c          // ✗ E0010",
            "ok = (a < b) && (b < c) // ✓",
        ),
        E0011 => Explanation::new(
            "Beklenmeyen dosya sonu",
            "Dosya bir bildirimin veya bloğun ortasında bitti.",
            "Ayrıştırıcı hâlâ token bekliyordu — genellikle kapanış parantezi ya da bildirimin devamı. Sebep çoğunlukla kesilmiş bir dosya, dosya sonundaki kapatılmamış bir blok veya bir düzenleme kazasıdır.",
            "module M {\n    in a : u1\n    out y : u1\n// ✗ E0011: dosya burada bitiyor",
            "module M {\n    in a : u1\n    out y : u1\n    y = a\n}                       // ✓",
        ),
        E0012 => Explanation::new(
            "Geçersiz escape dizisi",
            "Metin, Volt'un tanımlamadığı bir ters bölü escape'i içeriyor.",
            "Yalnız sabit bir escape kümesi anlamlıdır. Bilinmeyen escape genellikle yazım hatası ya da tek ters bölüyle yazılmış bir Windows yoludur; sessizce geçirmek metni bozardı.",
            "let s = \"col\\qrow\"     // ✗ E0012: '\\q' escape değil",
            "let s = \"col\\tqrow\"    // ✓ ('\\t' sekme)",
        ),
        E0013 => Explanation::new(
            "Kapanmamış blok yorumu",
            "Bir '/*' yorumu açıldı ama eşleşen '*/' hiç gelmedi.",
            "'/*' sonrasındaki her şey yorum olarak yutulur; dosyanın kalanı fiilen yok olur. Bu, gerçek sebepten — eksik '*/'den — uzakta kafa karıştıran bir hata yağmuru olarak görünür.",
            "/* modülün açıklaması\nmodule M {              // ✗ E0013: hâlâ yorumun içinde",
            "/* modülün açıklaması */\nmodule M {              // ✓",
        ),
        E0014 => Explanation::new(
            "match her değeri kapsamıyor",
            "Bir 'match' deyimi ya da ifadesi bazı değerleri kolsuz bırakıyor: sayısal match'te '_' kolu yok ya da enum match'i bir varyantı atlıyor ve '_' kolu yok.",
            "Donanımda match bir 'case' yapısına iner; kolu olmayan bir değerin tanımlı bir eylemi olmaz (comb bloğunda bu bir mandaldır). Sayı üzerindeki match joker '_' koluyla bitmelidir. Enum üzerindeki match ise kapsayıcılık açısından denetlenir: bütün varyantları adlandırmak yeter, '_' isteğe bağlıdır. Bu durumda SON adlı kol SystemVerilog 'default'u olur — hiçbir varyanta ait olmayan kodlar (3 varyantlı enum 2 bittir; kod 3 kullanılmaz) son kolun eylemini alır. Tasarımın içinde böyle bir kod oluşamaz (enum değeri yalnız varyantlarından gelir — 'uN as Enum' reddedilir) ve otomatik üretilen durum-geçerli değişmezi bunu formal olarak kanıtlar; tek kaynak dışarıdan sürülen bir enum giriş portudur. Geçersiz kodların kendi kurtarma eylemi gerekiyorsa açık bir '_' kolu yazın. Sıralı blokta boş '_ => { }' kolu register değerlerini korur. 'match' ifadesi aynı kuralları izler: her kol bir değer verir, bu yüzden '_' kolunun da değeri vardır — u2'nin bütün değerlerini yazan match de '_' ister.",
            "y = match op { 0 => a, 1 => b }       // ✗ E0014: '_'sız ifade\non clk {\n    match state {\n        0 => { r <= 1 }     // ✗ E0014: '_' kolu yok\n    }\n    match s {             // enum State { Idle, Run, Done }\n        State::Idle => { r <= 1 }\n        State::Run  => { r <= 0 }   // ✗ E0014: State::Done eksik\n    }\n}",
            "y = match op { 0 => a, 1 => b, _ => 0 }   // ✓\non clk {\n    match state {\n        0 => { r <= 1 }\n        _ => { }            // ✓ diğer kodlar değerini korur\n    }\n    match s {\n        State::Idle => { r <= 1 }\n        State::Run  => { r <= 0 }\n        State::Done => { }          // ✓ her varyant adlı; geçersiz kodlar da buraya\n    }\n}",
        ),

        E0015 => Explanation::new(
            "MMIO register haritası yerleşim hatası",
            "Bir '@mmio' modülünde iki '@reg' register'ı çakışıyor ya da bir register 32 bitlik sözcüğe sığmıyor.",
            "'@mmio' modülü bellek eşlemeli bir register bloğudur: her '@reg' 'base + offset' adresinde bir 32 bitlik sözcük kaplar ve üretilen adres çözücü her adres için tam bir register seçer. Aynı offset'teki (ya da 4 bayta hizalı olmayan) iki register aynı bus erişimine birlikte cevap verirdi; çözücü üretilemez. '@mmio' modülünün 'base'i de aynı nedenle 4'ün katıdır: hizasız tabanla hiçbir register sözcük sınırında durmaz ve hiçbir hizalı 32 bitlik erişim ona ulaşmaz. Aynı hata, alanları toplam 32 biti aşan register'ı, bool / bits<N> / uN dışındaki alan tipini ve '@mmio' olmayan modüldeki '@reg' bildirimini de raporlar.",
            "@mmio(base = 0x4000_0000, bus = AXI4Lite)
module Regs {
    @reg(offset = 0x00, access = ReadWrite)
    a : { v : bits<8>, @reserved : bits<24> }
    @reg(offset = 0x00, access = ReadOnly, volatile)   // ✗ E0015: 'a' ile aynı offset
    b : { v : bits<8>, @reserved : bits<24> }
}",
            "@mmio(base = 0x4000_0000, bus = AXI4Lite)
module Regs {
    @reg(offset = 0x00, access = ReadWrite)
    a : { v : bits<8>, @reserved : bits<24> }
    @reg(offset = 0x04, access = ReadOnly, volatile)   // ✓ sonraki sözcük
    b : { v : bits<8>, @reserved : bits<24> }
}",
        ),

        // ─── İsim çözümleme (name-resolution.md) ───
        E0016 => Explanation::new(
            "Gerekçesiz declassify",
            "Bir 'declassify(ifade, \"gerekçe\")' çağrısının gerekçe dizesi eksik ya da boş.",
            "'declassify', bilginin yüksek güven seviyesinden düşüğe inebileceği tek meşru yoldur. Her böyle nokta, gözden geçirenin sonradan denetleyebilmesi gereken bir güvenlik kararıdır; bu yüzden dil gerekçeyi sözdiziminin parçası yapar: boş olmayan bir dize literali zorunludur ve derleyici her düşürme için ürettiği W3008 uyarısında bu gerekçeyi yineler. Gerekçesiz çağrı uyarı değil sözdizimi hatasıdır.",
            "busy = declassify(state != IDLE)                       // ✗ E0016: gerekçe yok\nbusy = declassify(state != IDLE, \"\")                   // ✗ E0016: gerekçe boş",
            "busy = declassify(state != IDLE, \"state visibility only\")   // ✓ gözden geçirilmiş, W3008 kaydeder",
        ),
        E0017 => Explanation::new(
            "Desteklenmeyen ya da tutarsız zamanlama kısıtı",
            "Bir @timing, @false_path ya da @multicycle niteliği derleyicinin çevirmediği bir biçim kullanıyor, port ya da register olmayan bir sinyali adlandırıyor ya da alan frekansıyla çelişiyor.",
            "Bu nitelikler uygulanır: 'volt build --emit=sdc' (ya da xdc) onları create_clock, set_max_delay, set_false_path ve set_multicycle_path satırlarına çevirir. Derleyicinin yarım anladığı bir biçim yine bir kısıt dosyası üretirdi; yazdığınız satırı sessizce içermeyen bir kısıt dosyası hiç olmamasından kötüdür. Bu yüzden desteklenmeyen her yazım uyarı değil hatadır.

Desteklenen biçimler: @timing(clk = 100.mhz) (saat portunun tam frekansı), @timing(clk >= 100.mhz) (en düşük), @timing(max_delay(a, b) <= 5.ns), @timing(min_delay(a, b) >= 1.ns), @false_path(from = a, to = b), @multicycle(from = a, to = b, cycles = N); register üstünde: @false_path, @multicycle(N). Frekans 25175000 (Hz), 25_175.khz, 100.mhz ya da 1.ghz olarak yazılır; gecikme her zaman birim taşır (ps, ns, us). Uç noktalar aynı modülün portları ya da register'larıdır — wire, let ve örnek çıkışları zamanlama uç noktası değildir. Saat gereksinimi alanın frekansıyla karşılaştırılır: '=' eşleşmeli, '>=' karşılanmalı.",
            "@timing(pix_clk >= 25.175.mhz)        // ✗ E0001: ondalık literal yok\n@timing(max_delay(a, b) <= 5)         // ✗ E0017: birimsiz gecikme\n@false_path(from = tmp, to = y)       // ✗ E0017: 'tmp' bir let, register değil\n@timing(clk = 50.mhz)                 // ✗ E0017: alan 100.mhz diyor",
            "@timing(pix_clk >= 25_175.khz)        // ✓ kHz yazımı\n@timing(max_delay(a, b) <= 5.ns)      // ✓\n@false_path(from = cfg_r, to = y)     // ✓ register -> port\n@timing(clk >= 50.mhz)                // ✓ gereksinim, 100.mhz karşılıyor",
        )
        .with_note(
            "Üretilen adlar Vivado / Design Compiler geleneğini izler: register'lar get_cells {ad_reg*} olur, struct register alan başına bir desen (get_cells {p_a_reg* p_b_reg*}; SystemVerilog alanları p_a ve p_b diye adlandırır), alt modül sinyalleri örnek önekini alır (fb/mem_reg*). Desen adı onunla başlayan her hücreyi seçer; slow register'ının yanında slow_reg adlı bir register varsa kısıt ikisine de uygulanırdı: bir niteliğin, bir senkronizör aşamasının, yerleşik bir geçişin hedef ya da ASYNC_REG hücrelerinin (fifo_wgray_s0_reg*) ya da ham reset senkronizörünün (rst_sync_clk_stage0_reg*) deseni modülün başka bir flop'unu da (register, struct alanı, üretilen senkronizör ya da reset senkronizörü, yerleşik primitif örneği) ya da bir modül örneğini (slow_reg_u) seçiyorsa E0017 verilir; ikisinden birini yeniden adlandırın (slow_reg yerine slow_r). Adı ötekini _reg olmadan uzatan register (slower) seçilmez. Struct tipli port alan başına bir porttur; ona yazılan kısıt her alan portunu adlandırır (get_ports {cfg_a cfg_b}). Bundle portu (struct port) tek bir port değildir; üstündeki @false_path ya da @multicycle E0017'dir: kısıtlanacak girişleri düz port olarak bildirin. set_clock_groups -asynchronous hiçbir nitelik olmadan alanlardan türetilir; sync()/AsyncFifo/HandshakeSync/PulseSync/AsyncDualPortRam geçişleri kendiliğinden set_false_path alır.",
        ),
        E0018 => Explanation::new(
            "İç içelik ya da zincir çok derin",
            "Bir ifade, blok, tip, desen ya da bildirim zinciri derleyicinin sınırından (256 kat) derin. Sınırın ötesindeki kısım atlanır ve derlenmez.",
            "Derleyicinin parser'dan sonraki her aşaması sözdizimi ağacını özyinelemeyle yürür. Rust'ta yığın taşması derleyicinin raporlayabileceği bir hata değildir: süreç öldürülür, editörde dil sunucusu da onunla ölür. Bu yüzden derinlik tek yerde sınırlanır: parser sınırdan derin ağaç kurmaz; sonraki aşamaların açtığı tip bildirimi zincirleri (tip takma adından tip takma adına, struct tipli struct alanı, enum varyant yükü) aynı biçimde sınırlanır.

Kat sayılan: her iç içe parantez, blok, 'if', 'match' ve tip; ayrıca kaynakta düz görünen zincirin her halkası. 'a + b + c + ...' her operatörde bir kat derinleşen bir ağaçtır; 'x[0][1]...', 'a.b.c...', 'a as u8 as u8' ve 'if ... else if ... else if ...' için de aynısı geçerlidir. Gerçek tasarımlar sınırın çok altında kalır: örneklerdeki ve test külliyatındaki en derin ifade birkaç düzine kattır. Yüzlerce terimlik zincir neredeyse her zaman üretilmiş koddur; dengeli biçim hem daha sığdır hem de daha iyi donanımdır (toplayıcı ağacının gecikmesi doğrusal değil logaritmiktir).",
            "y = a0 ^ a1 ^ a2 ^ ... ^ a299        // ✗ E0018: tek zincirde 299 halka",
            "let lo = a0 ^ a1 ^ ... ^ a149         // ✓ iki yarı, her biri 149 halka\nlet hi = a150 ^ a151 ^ ... ^ a299\ny = lo ^ hi",
        )
        .with_note(
            "Derleyici bu sınıra göre boyutlanmış sabit ve cömert yığınlı (64 MB) bir iş parçacığında koşar; denetim her platformda aynıdır: sınır işletim sisteminin varsayılan yığınına (Windows ana iş parçacığında 1 MB, Linux'ta 8 MB) bağlı değildir. Başka bir ifadenin içindeki (operand, koşul, port bağlaması, kontrat) 'match' ifadesi kol sayısı kadar derin bir koşullu zincire iner: orada 256'dan fazla kol E0018'dir. Match'i kendi let'ine verin (let v = match ...): bir let'in ya da atamanın tüm sağ tarafı olarak her boyutta bir SystemVerilog 'case'i olur.",
        ),
        E0019 => Explanation::new(
            "Register'a 'on' bloğu dışında '=' ile atama",
            "Register yeni değerini yalnız bir saat kenarında, bir 'on' bloğunda '<=' ile alır. Modül düzeyinde, bir 'comb' bloğunda ya da modül düzeyi bir 'for' içinde '=' ile atanınca bunun yerine kombinasyonel olarak sürülürdü.",
            "'on' bloğu dışında '=' her an etkin bir kablolamayı tanımlar: üretilen SystemVerilog 'assign r = ...' ya da bir 'always_comb' atamasıdır. Register'ın o zaman ne saat kenarı ne reset dalı olur; başlangıç değeri ('reg r : u8 = 3') kaybolur. Değer register'ın kendisini okuyorsa ('r = r + 1') çıkış doğrudan girişine geri beslenir: kombinasyonel döngü. Simülatörler bunu ya reddeder ya da keyfi bir değere oturtur, sentez kararsız bir halkaya çevirir.\n\nDeğer her saat çevriminde bir kez değişecekse atamayı bir 'on' bloğuna taşıyın ve '<=' kullanın. Sinyal gerçekten kombinasyonelse 'reg' yerine 'wire' (ya da 'let') olarak bildirin.",
            "reg r : u8 = 3\nr = r + 1               // ✗ E0019: assign r = r + 1, döngü",
            "reg r : u8 = 3\non clk { r <= r + 1 }   // ✓ her saatte bir adım, reset 3",
        )
        .with_note(
            "Modül düzeyinde öneri deyimi 'on <saat> { r <= değer }' ile değiştirir ('reg(clk)' saati, yoksa modülün tek saat portu). Bir 'comb' bloğunda ya da 'for' gövdesinde deyim tek başına taşınamadığı için biçimi yalnız yardım metni gösterir.",
        ),
        E0020 => Explanation::new(
            "Tele ya da çıkış portuna 'on' bloğunda '<=' ile atama",
            "Telin durumu yoktur: bir 'comb' bloğu ya da modül düzeyinde '=' ile sürülür. Bir 'on' bloğunda '<=' ile yazılınca saat kenarları arasında değer tutardı; bunu yalnız register yapar. Çıkış portu da aynı biçimde sürülür.",
            "'on' bloğunda '<=' değeri saat kenarında örnekler; sinyal bir flop olur. 'wire' bildiriminin reset değeri yoktur, o flop'un reset dalı boş kalırdı: reset sonrasında önceki değerini korur (donanımda bilinmez) ve kaynakta bunu söyleyen bir şey yoktur.\n\nSinyal bir saat çevriminden ötekine değer tutacaksa reset sonrası alacağı değerle register olarak bildirin: 'reg w : u8 = 0'. Kombinasyonelse bir 'comb' bloğunda ya da modül düzeyinde '=' ile atayın.",
            "wire w : u8\non clk { w <= d }       // ✗ E0020: reset değeri olmayan flop",
            "reg w : u8 = 0\non clk { w <= d }       // ✓ reset sonrası 0, sonra her saatte d",
        )
        .with_note(
            "bool ve tam sayı tiplerinde öneri bildirimi 'reg w : T = 0' (ya da '= false') olarak yeniden yazar, alan açıklamasını korur. Diğer tiplerde yardım metni '<reset value>' gösterir; reset değerini siz yazarsınız.\n\nAynısı çıkış portu için de geçerlidir ('out q : u8', 'on clk { q <= d }'), modülün çıkışı olan bundle alanı dahil: port bildiriminin reset değeri yoktur. Değeri bir register'da tutun ve portu ondan sürün: 'reg q_r : u8 = 0', 'on clk { q_r <= d }', 'q = q_r'.",
        ),
        E1001 => Explanation::new(
            "Tanımsız isim",
            "Bu isim, buradan görünen hiçbir yerde bildirilmemiş.",
            "Her sinyal, sabit, tip veya modül referans edilmeden önce bildirilmelidir. En yaygın sebep basit bir yazım hatasıdır; yeterince benzer bir isim varsa tanı en yakın adayı önerir.",
            "reg countr : u8 = 0\nresult = counter        // ✗ E1001: 'countr' mı demek istediniz?",
            "reg counter : u8 = 0\nresult = counter        // ✓",
        ),
        E1002 => Explanation::new(
            "Bildirimden önce kullanım",
            "İsim bu kapsamda var, ancak bildirildiği satırdan önce kullanılmış.",
            "Öğe düzeyindeki isimler her yerden görünür; ama yerel bildirimler (gövde içi 'let', 'const') yalnız bildirim noktasından sonra etkindir. Değeri daha önce okumak, henüz var olmayan bir şeyi okumak olurdu.",
            "y = LIMIT               // ✗ E1002\nconst LIMIT : u32 = 8;",
            "const LIMIT : u32 = 8;\ny = LIMIT               // ✓",
        ),
        E1003 => Explanation::new(
            "Aynı kapsamda çift tanım",
            "Aynı kapsamdaki iki bildirim aynı ismi kullanıyor.",
            "Bir kapsam içinde her isim benzersiz olmalıdır — aksi halde isme yapılan her başvuru belirsiz olurdu. İki bildirim de kasıtlıysa birini yeniden adlandırın; İÇ kapsamda gölgeleme serbesttir (ayrıca W1002 olarak raporlanır).\n\nÜretilen SystemVerilog modülü de bir kapsamdır. Volt bazı adları kendisi kurar: örnek çıkışı '<örnek>_<port>', yerleşik primitifin sinyalleri '<örnek>_<ad>', otomatik reset portu 'rst'/'rst_n', ham reset senkronizörü 'rst_sync_<saat>_stage<i>', sync() köprüsü 'sync_<kaynak>_src'/'sync_<kaynak>_stage<i>'. Böyle bir ad sizin bir adınıza (ya da kurulan başka bir ada) eşitse ileti adın nasıl kurulduğunu söyler ve iki yeri gösterir. Volt bu adları değiştirmez: portlar arayüzdür, senkronizör ve örnek sinyalleri zamanlama kısıtlarında ve dalga biçimlerinde adıyla geçer. Yalnız 'volt verify' ve 'volt test' çıktısında yaşayan yardımcı adlar (prev() register'ları, cover sayaçları) bunun yerine '_2' soneki alır.\n\nGeneric örnek '<modül>_<argüman değerleri>' modül adını alır: M<1, 8> 'M_1_8' modülü olur. İki farklı generic modül aynı modül adını kurarsa (M<1, 8> ve M_1<8> ikisi de 'M_1_8') ya da generic örnek başka bir modülün adını kurarsa bu da E1003'tür: modüllerden birini yeniden adlandırın.\n\nBir 'domain' bildirimi alanlarının kapsamıdır: her anahtar (clock, frequency, reset, reset_cycles, reset_sequence, trust_level) en çok bir kez yazılır. İki 'reset' satırı domain'e iki cevap verirdi ve derleyicinin domain'i okuyan bölümleri farklı birini alabilirdi; bu yüzden ileti iki satırı da gösterir: kastettiğinizi bırakıp ötekini silin.\n\nBir örneğin bağlamaları port adlarının kapsamıdır: Child { x: 1, x: a } x portuna iki değer verir ve kaynak hangisinin geçerli olduğunu söylemez. Her port bir kez bağlanır; ileti iki bağlamayı da gösterir.\n\nBir birimin iki modül adı harf büyüklüğünden fazlasıyla da ayrılmalıdır. Her modül adını taşıyan dosyalara yazılır (rtl/Foo.sv, constraints/Foo.sdc); dosya adlarında harf büyüklüğünü ayırmayan sistemlerde (Windows, macOS) rtl/Foo.sv ile rtl/foo.sv tek dosyadır; bir modülün kontratları her sistemde formal/<küçük harfli ad>.sva dosyasına gider. Bu yüzden 'Foo' ile 'foo' ya da M<8> ('M_8' modülü) ile 'm_8' modülü E1003'tür: birini yeniden adlandırın.\n\n'@mmio' ve '@reg' argümanları ve bu iki nitelik de bir kez yazılır: @mmio(base = 0x4000_0000, base = 0x5000_0000) register haritasına iki taban adresi verir ve kaynak hangisinin geçerli olduğunu söylemez. '@mmio' modülünün AXI4-Lite bundle adları (AxiWriteAddr, AxiWriteData, AxiWriteResp, AxiReadAddr, AxiReadData) bus portlarının tipleridir: birim bu adlardan birini bildiriyorsa bildirim bundle'ın kendisi olmalıdır (aynı alanlar, yönler ve tiplerle bir 'struct port'), modül onu kullanır; o adda başka bir öğe, o öğede E1003'tür.",
            "reg state : u2 = 0\nwire state : u2          // ✗ E1003\n\nlet timer = Timer { clk }\nout timer_irq : bool     // ✗ E1003: 'timer' + 'irq' de 'timer_irq'\n\ndomain Sys {\n    reset = none\n    reset = sync active_high   // ✗ E1003: 'reset' iki kez yazılmış\n}",
            "reg state      : u2 = 0\nwire state_next : u2     // ✓\n\nlet timer = Timer { clk }\nout irq_out : bool       // ✓\n\ndomain Sys {\n    reset = sync active_high   // ✓\n}",
        ),
        E1004 => Explanation::new(
            "Özel öğeye erişim",
            "Öğe mevcut ama 'pub' işaretli değil; modülünün dışından görünmez.",
            "Öğeler varsayılan olarak özeldir; böylece bir modülün iç yapısı kullanıcılarını bozmadan değişebilir. Öğe kamusal arayüzün parçası olacaksa tanımında 'pub' işaretleyin; değilse modülün kamusal API'si üzerinden erişin.",
            "// lib.volt içinde:  const DEPTH : u32 = 4;\nuse lib::DEPTH          // ✗ E1004: DEPTH özel",
            "// lib.volt içinde:  pub const DEPTH : u32 = 4;\nuse lib::DEPTH          // ✓",
        ),
        E1005 => Explanation::new(
            "Ad alanı olmayan öğede '::' kullanımı",
            "Yol operatörü '::' yalnız modül ve enum gibi ad alanlarında çalışır.",
            "'a::b', \"a ad alanının içinde b'yi ara\" demektir. 'a' bir sinyal veya değer ise içinde aranacak bir şey yoktur — yol anlamsızdır. Genellikle önek olarak yanlış isim kullanılmıştır.",
            "in data : u8\ny = data::first         // ✗ E1005: 'data' bir sinyal",
            "y = State::Idle         // ✓ ('State' bir enum)",
        ),
        E1006 => Explanation::new(
            "Döngüsel modül bağımlılığı",
            "İki veya daha fazla modül birbirini döngü oluşturacak şekilde içe aktarıyor.",
            "İsim çözümleme modülleri bağımlılık sırasıyla işler; döngü bu sırayı tanımsız kılar ve donanımda genellikle tasarımda bir katmanlama sorununa işaret eder. Ortak tanımları her ikisinin de içe aktarabileceği üçüncü bir modüle taşıyarak döngüyü kırın.",
            "// a.volt: use b::T\n// b.volt: use a::U     // ✗ E1006: a → b → a",
            "// common.volt: ikisinin de kullandığı pub tanımlar\n// a.volt ve b.volt: use common::...   // ✓",
        ),
        E1007 => Explanation::new(
            "Enum varyantı bulunamadı",
            "Enum mevcut, ancak bu isimde bir varyantı yok.",
            "Varyant isimleri derleme zamanında denetlenir; böylece bir yazım hatası sessizce yeni bir durum üretemez. Enum tanımına bakın — yakın bir eşleşme varsa tanı önerir.",
            "enum State { Idle, Busy }\nnext = State::Idl       // ✗ E1007",
            "next = State::Idle      // ✓",
        ),
        E1008 => Explanation::new(
            "Struct alanı bulunamadı",
            "Struct tipinde bu isimde bir alan yok.",
            "Alan erişimi struct bildirimine göre çözülür; bilinmeyen alan genellikle yazım hatası ya da struct yeniden düzenlendikten sonra güncellenmemiş bir kullanımdır.",
            "struct Pkt { data : u8, valid : bool }\nb = pkt.vaild           // ✗ E1008",
            "b = pkt.valid           // ✓",
        ),
        E1009 => Explanation::new(
            "Modül portu bulunamadı",
            "Örnekleme, modülün bildirmediği bir port ismine bağlantı yapıyor.",
            "Port bağlantıları modül bildirimiyle isme göre denetlenir; yeniden adlandırılmış veya yanlış yazılmış bir port, netlist'te sarkan bir kablo bırakmak yerine burada yakalanır.",
            "// module Fifo { in push : bool, ... }\nFifo { psuh: enq, ... } // ✗ E1009",
            "Fifo { push: enq, ... } // ✓",
        ),
        E1010 => Explanation::new(
            "Belirsiz import",
            "İki 'use' bildirimi aynı isim altında farklı öğeler getiriyor.",
            "İki import da kapsamdayken isme yalın bir başvuru iki öğeden birini de kastedebilir — Volt tahmin etmeyi reddeder. Import'lardan birini yeniden adlandırarak ya da kullanım yerinde tam yolu yazarak belirsizliği giderin.",
            "use fifo::Config\nuse uart::Config        // ✗ E1010: hangi 'Config'?",
            "use fifo::Config as FifoConfig\nuse uart::Config as UartConfig   // ✓",
        ),
        E1011 => Explanation::new(
            "Modül bulunamadı",
            "Bir 'use', derleme birimindeki hiçbir dosyanın sağlamadığı bir paketi adlandırıyor.",
            "'use soc::gpio::Gpio' bir dosya yükler: önce import eden dosyanın yanındaki './soc/gpio.volt', sonra Volt.toml'un bulunduğu dizine göre '<kök>/src/soc/gpio.volt', en son yerleşik 'std' ön eki. Hata, denenen tüm yolları listeler. Dosya var ama istenen öğeyi tanımlamıyorsa da aynı kod verilir — yardım metni paketin açık öğelerini sıralar.",
            "use soc::gpoi::Gpio     // ✗ E1011: hiçbir yerde soc/gpoi.volt yok",
            "use soc::gpio::Gpio     // ✓ examples/soc/gpio.volt 'package soc::gpio;' bildiriyor",
        ),
        E1012 => Explanation::new(
            "Extern modül kaynağı yok, proje dışında ya da başka bir dosyanın yerine düşüyor",
            "Bir extern modülün SystemVerilog'u gerekiyor ama '@source' yok, var olmayan bir dosyayı adlandırıyor, projenin dışına çıkıyor ya da başka bir dosyanın yerine kopyalanacak.",
            "'extern module' yalnız portları bildirir; gövdesi sizin yazdığınız ya da bir üreticinin verdiği SystemVerilog'dur. 'volt build' ve 'volt check' yalnız örneklemeyi üretir; ama 'volt run' ve 'volt test' tasarımı Verilator'a, 'volt verify' SymbiYosys'e verir ve ikisi de gövdesini hiç görmediği bir modülü simüle edemez, kanıtlayamaz. '@source(\"yol\")' dosyayı (ya da dosyaları) adlandırır; yol extern'ü bildiren .volt dosyasına göre görelidir ve proje içinde kalmalıdır — en yakın Volt.toml'un dizini, yoksa o dosyanın dizini (read_hex ile aynı kural). Eksik '@source' yalnız gövdeye ihtiyaç duyan komutlarda bildirilir. E1012 yerine kopyalanamayan bir '@source' dosyasını da kapsar; bu da yalnız o komutlarda bildirilir. Bu komutlar '@source' dosyalarını araçların çalıştığı tek dizine kopyalar. Başlık (.svh, .vh) ya da veri dosyası (.hex, .mem, .dat, .bin, .txt) adını ve '@source'unun bütün dosyalarını tutan dizinin altındaki dizinlerini korur, çünkü SystemVerilog onu o yolla include eder ya da okur ve simülatör onu o dizinde arar. İki ayrı dosya orada aynı yere düşecekse (ör. ikisi de \"rom.hex\" okuyan iki extern'in a/rom.hex ve b/rom.hex dosyaları) E1012 ikisini de adlandırır: bir kopya ötekinin yerini alamaz, birinin adını değiştirin.",
            "extern module Fifo {          // ✗ 'volt test'te E1012: gövde yok\n    in  clk : clock\n    ...\n}",
            "@source(\"rtl/fifo.sv\")\nextern module Fifo {          // ✓ Verilator ve sby rtl/fifo.sv'yi okur\n    in  clk : clock\n    ...\n}",
        ),
        E1013 => Explanation::new(
            "Ad, üretilen bir dilin ayrılmış sözcüğü",
            "Volt'un üretilen SystemVerilog'a ya da bir @mmio register haritasının Rust/C sürücüsüne yazdığı bir ad, o dilde anahtar sözcük.",
            "Volt adlarınızı çıktıda korur; böylece dış entegratör, dalga biçimi ve kısıt dosyası yazdığınız portu görür. Bu yalnız ad hedef dilde geçerliyse işler. SystemVerilog 248 sözcüğü ayırır (IEEE 1800-2017 Annex B; Verilog-2005'in bütün anahtar sözcüklerini kapsar): 'packed' adlı bir port ya da 'table' adlı bir register, Volt kaynağı doğru olsa bile üretilen .sv'yi her araçta sözdizimi hatası yapar. Volt'un sizin iki adınızı '_' ile birleştirerek kurduğu adlar da denetlenir: 'ondetect' alanlı 'pulsestyle' struct portu SystemVerilog'da 'pulsestyle_ondetect' portu olur ve bu bir anahtar sözcüktür; enum localparam'ları ('<Enum>_<Varyant>') ve örnek çıkış telleri ('<örnek>_<port>') için de aynısı geçerli. Volt adı arkanızdan kaçırmaz (\\packed) ya da değiştirmez (packed_v): ikisi de dış modülün bağlandığı port adını değiştirirdi. Bir @mmio register ya da alan adı üretilen Rust ve C sürücülerinde işlev ya da parametre adı da olur; bu yüzden Rust, C ya da C++ anahtar sözcüğü olamaz ('mod', 'loop', 'default', 'class', ...). Yalnız Verilator'ın kendi modelinde C++ sözcüğü olan adlar ('interrupt', 'char') hata değildir: SystemVerilog geçerlidir ve Volt bunları kendisi karşılar. Eşleşme büyük/küçük harfe duyarlıdır: 'Packed' geçerlidir.",
            "module Timer {\n    in  packed : u8          // ✗ E1013: SystemVerilog anahtar sözcüğü\n    out table  : u8          // ✗ E1013\n    table = packed\n}",
            "module Timer {\n    in  packed_in : u8      // ✓\n    out lut       : u8      // ✓\n    lut = packed_in\n}",
        ),
        E1014 => Explanation::new(
            "İki @mmio adı register haritası sürücüsünde aynı tanımlayıcıyı üretiyor",
            "Bir @mmio register haritası için üretilen Rust ya da C sürücüsü bu tanımlayıcıyı iki kez tanımlardı.",
            "Sürücüler adlarını sizinkilerden kurar: 'ctrl' register'ı 'ctrl_raw()' / 'CTRL_OFFSET', çok alanlı bir register'ın 'en' alanı 'ctrl_en()' / 'CTRL_EN_SHIFT' alır; C başlığı her şeyin önüne modülü koyar ('GPIO_CTRL', 'gpio_get_ctrl_en'). İki farklı ad buluşabilir: 'ctrl'in 'raw' alanı ile ham sözcük erişimcisi 'ctrl_raw'; 'irq.status_rx' alanı ile 'irq_status.rx' alanı ('irq_status_rx'); 'ctrl' ve 'Ctrl' register'ları (ikisi de 'CTRL_OFFSET'); 'new', 'read' ya da 'write' adlı bir register ile sürücünün kendi metotları; 'h' ya da 'base' adlı bir register ile başlığın 'GPIO_H' koruması ya da 'GPIO_BASE'; C setter parametresi olarak 'uint32_t' ya da bir makroyla aynı adlı alan; snake_case adı aynı dosyaya inen iki @mmio modülü ('GpioRegs' ve 'GPIORegs' ikisi de build/sw/gpio_regs.* yazar). Rust sürücüsü derlenmez, C başlığı biri ötekinin yerine geçerek sessizce bile derlenebilir, iki modül birbirinin dosyasının üzerine yazar. Volt iki adı da arkanızdan değiştirmez: sürücü API'si yazılımın çağırdığı şeydir. İkisinden birini yeniden adlandırın.",
            "@reg(offset = 0x00, access = ReadWrite)\nctrl : { raw : u8, en : bool, @reserved : bits<23> }   // ✗ E1014: 'ctrl_raw' iki kez",
            "@reg(offset = 0x00, access = ReadWrite)\nctrl : { data : u8, en : bool, @reserved : bits<23> }  // ✓",
        ),

        E1015 => Explanation::new(
            "Desendeki ad bir sabit olmalı",
            "Bir 'match' kolu deseni bir port, register, wire, 'let', döngü değişkeni ya da sabit olmayan başka bir şeyi adlandırıyor.",
            "Volt'ta desendeki ad, sınananın karşılaştırıldığı bir DEĞERDİR — 'LIMIT => ...' 'x == LIMIT' demektir — asla yeni bir değişken değildir (Volt'ta bağlama deseni yok). Değer derleme zamanında bilinmeli: bir 'const' ya da generic parametre. Bir sinyal her çevrim değişir, case etiketi olamaz; Rust'ta aynı ad sessizce yeni bir değişken bağlar ve her değeri yakalardı, Volt bu yüzden onu reddeder. Açıkça 'if' ile karşılaştırın ya da bir sabitle eşleyin. Hiç tanımlı olmayan ad E1001'dir (enum varyantı için fix-it 'Enum::Varyant' yazar).",
            "in  lim : u8
match x {
    lim => { hit <= true }     // ✗ E1015: 'lim' bir port
    _   => { }
}",
            "if x == lim { hit <= true }     // ✓ açık karşılaştırma

const LIMIT : u8 = 10
match x {
    LIMIT => { hit <= true }   // ✓ sabit
    _     => { }
}",
        ),
        E1016 => Explanation::new(
            "Modül bir standart kütüphane modülünün adını taşıyor",
            "Bir 'extern module' ya da başka bir modülün içine yerleştirilen bir modül, standart kütüphanenin yerleşik bir modülüyle aynı adı taşıyor (EdgeDetect, SyncFifo, Counter, AsyncFifo, ...).",
            "Standart kütüphanenin modülleri derleyicinin içindedir: 'let e = EdgeDetect { ... }' yerleşik kenar algılayıcıyı yerinde açar. Kendi modülünüz aynı adı taşıdığında, hiçbir şey söylenmeden yerleşik olan alınıyordu: extern'ün SystemVerilog'u hiç kullanılmıyor, derleme kimsenin bildirmediği telleri okuyan SystemVerilog ile başarılı olabiliyor ya da yerleşiğin generic argümanlarını isteyen bir hatayla düşüyordu. Volt artık bu adı reddeder. 'extern module' bildirildiği yerde raporlanır; bir Volt modülü yalnız başka bir modül onu yerleştirdiğinde, böylece 'Counter' adlı bir üst modül ('volt new' şablonu) geçerli kalır. Bir extern'ün adı SystemVerilog modülünün adıdır; 'Counter' adlı mevcut bir SystemVerilog modülü doğrudan bildirilemez: onu yerleştiren, başka adlı küçük bir SystemVerilog sarmalayıcı modül yazın ve sarmalayıcıyı bildirin. 'volt explain stdlib' yerleşik modülleri listeler.",
            "extern module Counter {       // ✗ E1016: yerleşik Counter<WIDTH>
    in  clk : clock
    out n   : u4
}",
            "// rtl/counter_wrap.sv: module CounterWrap(...); Counter u (...); endmodule
@source(\"rtl/counter_wrap.sv\", \"rtl/counter.sv\")
extern module CounterWrap {   // ✓
    in  clk : clock
    out n   : u4
}",
        ),

        // ─── Tip çıkarımı (type-inference.md) ───
        E2001 => Explanation::new(
            "Bit genişliği uyumsuzluğu",
            "Bu bağlantının iki tarafının bit genişlikleri farklı.",
            "Örtük daraltma üst bitleri sessizce düşürür — yalnız büyük değerlerde ortaya çıkan klasik donanım hatası kaynağı. Volt asla örtük daraltmaz: kesme 'as' ile açıkça yazılmalıdır. AYNI işaretli daha geniş bir hedefe genişleme yalnız hedef tip açıkça yazılmışsa (let/reg/port tipi ya da atama hedefi) örtüktür; yazılı hedefi olmayan farklı genişlikteki operandlar yine cast ister.",
            "in  a : u16\nout y : u8\ny = a                   // ✗ E2001: 16 bit 8 bite",
            "y = a as u8             // ✓ açık daraltma (W2010)\nout z : u32\nz = a                   // ✓ aynı işaretli genişleme, hedef yazılı",
        ),
        E2002 => Explanation::new(
            "İşaret uyumsuzluğu",
            "İşaretli ve işaretsiz değerler açık dönüşüm olmadan birleştirilmiş.",
            "Aynı bit deseni işaretli ve işaretsiz olarak farklı sayılar demektir (0xFF, u8'de 255 ama i8'de -1). Bunları örtük karıştırmak karşılaştırma ve aritmetiği sürprizli yapar; dönüşüm 'as' ile açıkça yazılmalıdır.",
            "in  a : i8\nin  b : u8\ny = a + b               // ✗ E2002",
            "y = a + (b as i8)       // ✓ (niyeti açıkça belirtin)",
        ),
        E2003 => Explanation::new(
            "Tip uyumsuzluğu",
            "İfadenin tipi bu konumun gerektirdiği tiple uyuşmuyor.",
            "Her bağlam belirli bir tip bekler: koşul bool ister, port bağlantısı portun bildirilen tipini ister. Başka bir şey vermek zorlanarak dönüştürülmek yerine reddedilir; çünkü örtük dönüşüm kuralları tam da ince hataların saklandığı yerdir.

Reset, tipinin yanında biçimi de denetlenen tek değerdir. Volt bir reset'i modüle girdiği yerde, reset giriş portunda ('in rst : reset(...)') senkronize eder ve oradan alt modüllere izler; bu yüzden bir örneğin reset portuna yalnız bu modülün bir reset giriş portu bağlanır ('rst: rst'). let, if ya da match ile yapılan kopya sıradan bir sinyaldir: onu hiçbir senkronizör bırakmaz ve hiçbir reset denetimi görmez. Reset veri olarak da okunmaz: match'in sınadığı değer ya da ==, != veya sıralama işleçlerinin operandı olamaz. Reset süresince davranış için bir register'ın reset değerini, yazılımın tetiklediği bir reset için ayrı bir bool girişi kullanın. sync() ve sync3() hiç reset almaz: flip-flop'larını hedef saatin reset'i temizler; o reset aynı reset ise çıkış reset assert olduğu sürece temiz kalır ve active_high bir reset hiç çıkmaz. Bir alt modülü sıfırlamak için ona reset portu yazmayın: Volt onun otomatik reset portunu bu modülün o saat için senkronize ettiği reset'e bağlar. Bir extern modül senkronize kopyayı henüz alamaz; reset giriş portunun kendisini bağlayın (yanındaki register'lar reset'ten başka bir çevrimde çıkıyorsa W3011 bunu söyler) ve bırakmayı SystemVerilog modülünün içinde senkronlayın.",
            "in  count : u8\ny = if count { a } else { b }   // ✗ E2003: u8 bool değil",
            "y = if count != 0 { a } else { b }   // ✓",
        )
        .with_note(
            "Çevresi tip bildirmediğinde (tipsiz let) 'if' ifadesinin dalları ve 'match' ifadesinin kolları tek tipte olmalı: 'let r = match op { 0 => a, _ => true }' E2003 \"match kolları farklı tipte\" verir. Tip bildirildiğinde (tipli let, atama hedefi, port) o tip 'if'teki gibi her kola itilir: 'let r : u9 = match op { 0 => a + b, _ => b }' a + b'yi 9 bitte hesaplar.

Bir operatör yalnız bazı tiplerde tanımlıdır. '~' bool, uN, iN, bits<N> ve bunların dizilerinin bitlerini tersler; Trit'te E2003'tür: Trit -1, 0 ya da +1'dir, '~' değerini değil onu kodlayan bitleri tersler ve +1'i kodlayan bitleri terslemek bu üç değerden hiçbiri olmayan bir desen verir. Trit'i '-' ile çevirin: 'y = ~t' E2003'tür, 'y = -t' +1'i -1'e, 0'ı 0'a, -1'i +1'e çevirir. Trit dizisinde her elemanı çevirin: 'a : [Trit; 2]' için 'for i in 0..2 { y[i] = -a[i] }'.

Kaydırma miktarı gibi indeks de Trit olamaz: -1 bir bit ya da eleman konumu değildir ve indeks Trit'i kodlayan bitleri işaretsiz bir sayı olarak okur. 'x[t]', 'arr[t]', 'x[t +: 2]' ve 'wa[t] <= d' E2003'tür; tipi Trit dizisi olan indeks de öyle. Trit'i açıkça çevirin: 'x[(t as i3 + 1) as u3]', t = -1, 0 ve +1 için x[0], x[1] ve x[2]'yi okur.

İndeks işaretsiz olmalıdır. SystemVerilog indeksi işaretsiz bir sayı olarak okur; bu yüzden negatif değerli işaretli bir indeks yüksek bir biti ya da elemanı seçerdi: 'i : i3' = -1 için 'x[i]' x[7]'yi okurdu. 'x[i]', 'arr[i]', 'x[i +: 2]', 'wa[i] <= d' ve 'const K : i8' ile 'x[K : 0]' aralık sınırı her işaretli tamsayı tipinde E2003'tür, değer hiç negatif olmasa da: kural tipe bakar. İndeksi açıkça tabanın adres genişliğinde işaretsiz bir sayıya çevirin: 'x : u8' için 'x[i as u3]', 'arr : [u8; 4]' için 'arr[i as u2]'; negatif bir değer o zaman büyük bir indeks olur, -1 as u3 = 7.

Kaydırma miktarı işaretsiz olmalıdır. SystemVerilog kaydırma miktarını işaretsiz bir sayı olarak okur; bu yüzden negatif değerli işaretli bir miktar büyük bir miktar kadar kaydırırdı: 'i : i3' = -1 için 'x >> i' 'x >> 7' olurdu, 'j : i4' = -1 için 'x >> j' 0. 'x >> i', 'x << i' ve 'const K : i8' ile 'x >> K' her işaretli tamsayı tipinde E2003'tür, değer hiç negatif olmasa da: kural tipe bakar. Miktarı açıkça aynı genişlikte işaretsiz bir sayıya çevirin: 'i : i3' için 'x >> (i as u3)'; -1 as u3 = 7, ve x'in genişliği kadar ya da daha fazla kaydırma 0 verir (işaretli x'te '>>' her biti işaret biti yapar).",
        ),
        E2004 => Explanation::new(
            "bits<N> tipinde aritmetik",
            "bits<N> ham bit kabıdır; sayısal anlamı yoktur, '+', '-', '*' uygulanamaz.",
            "Bir bits<N> değeri sayı da, bit maskesi de, bayrak kümesi de kodluyor olabilir — tip bilerek söylemez. Aritmetik sayısal niyet gerektirir: önce aynı genişlikte işaretli/işaretsiz tamsayıya dönüştürün. Bit işlemleri (&, |, ^) bits<N> üzerinde doğrudan çalışır.",
            "in  b : bits<8>\ny = b + 1               // ✗ E2004",
            "y = (b as u8) + 1       // ✓",
        ),
        E2005 => Explanation::new(
            "Genişlik ya da uzunluk belirlenemiyor",
            "Derleyici bu değerin kaç bit olduğunu (ya da dizinin kaç elemanı olduğunu) bilemiyor.",
            "Her donanım değerinin kesin bir genişliği olmalıdır. Literal genişliğini genellikle çevresinden (atandığı port veya register'dan) alır; böyle bir bağlam yoksa tipi açıkça yazın. Aynısı dönüşüm kaynağı, tipsiz let, sync() kaynağı, derleme zamanı sabiti olmayan bits<N> / [T; N] boyu ve indekslenmeden bütün değer olarak kullanılan sabit dizi için geçerlidir. Örnek bağlantı sorunları E4011, sabit olmayan döngü sınırı E2021'dir. 'as', '~' ya da 'clog2' gibi bir çağrıyla yazılmış genişlik ya da uzunluk sabitini tip denetimi hesaplar, ama SystemVerilog üreticisi onu henüz katlayamaz: tanı hangi işlemi ve hangi sabiti söyler; o sabitin değerini tamsayı literali olarak yazın. Boş dizi literali '[]' tipini verecek bir eleman taşımaz; dizi tipi beklenmeyen yerde o da E2005'tir: değerin kendisini yazın.",
            "let x = 5               // ✗ E2005: 5 kaç bit?",
            "let x : u8 = 5          // ✓",
        ),
        E2006 => Explanation::new(
            "İndeks veya aralık sınır dışı",
            "İndeks ya da aralık, değerin genişliğinin ötesine uzanıyor.",
            "Bir u8'in bitleri 0'dan 7'ye kadardır — 8. biti okumak var olmayan donanımı okumak olurdu. Sınır dışı seçimler her zaman tasarım hatasıdır; tanımsız kablolama üretmek yerine derleme zamanında reddedilir.",
            "in  a : u8\nb = a[8]                // ✗ E2006: geçerli bitler 0..7",
            "b = a[7]                // ✓ (en anlamlı bit)",
        ),
        E2007 => Explanation::new(
            "Ters aralık",
            "Aralığın sonu başından küçük.",
            "Aralıklar küçükten büyüğe yazılır ('start..end', start ≤ end). Ters aralık anlamlı bir şey seçmez ve neredeyse her zaman iki sınırın yanlışlıkla yer değiştirmesidir.",
            "b = a[5..2]             // ✗ E2007",
            "b = a[2..5]             // ✓",
        ),
        E2008 => Explanation::new(
            "Değişken aralık sınırı",
            "Aralık sınırları çalışma zamanı sinyali değil, derleme zamanı sabiti olmalıdır.",
            "Bit seçimi fiziksel kablolamayı belirler ve kablolama çalışma zamanında değişemez. Çalışma zamanında seçilen bir parça gerekiyorsa kaydırma + sabit genişlikli seçim ya da sabit aralıklar üzerinde bir mux kullanın.",
            "in  n : u3\nb = a[0..n]             // ✗ E2008: 'n' bir sinyal",
            "b = (a >> n)[0..4]      // ✓ kaydır, sonra sabit aralık",
        ),
        E2009 => Explanation::new(
            "Geçersiz tip dönüşümü",
            "'as' bu iki tip arasında dönüşüm yapamaz.",
            "Dönüşümler yalnız yapısı uyuşan sayısal/bit tipleri (u/i/bits) arasında tanımlıdır. Bir bool'u veya clock'u sayıya çevirmenin (ya da tersinin) tek ve açık bir anlamı yoktur — niyeti açık bir ifadeyle yazın.\n\nHam bitler asla örtük olarak enum'a (ya da enum veya Trit alanlı struct'a) dönmez: bitler hiçbir varyanta ait olmayan bir kod taşıyabilir. Aynı kural belleklere de uygulanır: Ram, DualPortRam ve AsyncDualPortRam böyle bir T'yi reddeder, çünkü hiç yazılmamış adres ham bit döndürür; bitleri saklayın (Ram<u8, ...>) ve alanı açıkça çözün.",
            "in  ck : clock\ny = ck as u1            // ✗ E2009: clock veri değildir",
            "y = if flag { 1 } else { 0 }    // ✓ (bool → sayı, açıkça)",
        ),
        E2010 => Explanation::new(
            "Literal hedef tipe sığmıyor",
            "Literalin ya da literal aritmetiğinin değeri bu tipin temsil edebileceği aralığın dışında.",
            "Bir u4 0..15 tutar; 200 atamak başka dillerde sessizce yalnız alt bitleri saklardı. Volt reddeder: ya tipi genişletin ya değeri düzeltin. Literal aritmetiği (5 + 2, generic N ile N / 3, döngü değişkeni i ile i * 2) derleme zamanında tam değerle hesaplanır ve sonuç aynı biçimde sığmalıdır; hedef genişliğe hiçbir zaman sarılmaz.",
            "let x : u4 = 200        // ✗ E2010: u4 en fazla 15
let y : u2 = 5 + 2      // ✗ E2010: 7 > 3",
            "let x : u8 = 200        // ✓
let y : u3 = 5 + 2      // ✓",
        ),
        E2011 => Explanation::new(
            "Geçersiz Trit literali",
            "Bir Trit (dengeli üçlü rakam) yalnız -1, 0 veya +1 olabilir.",
            "Trit, Volt'un üçlü aritmetik bloklarında kullanılan dengeli üçlü rakam tipidir. Başka hiçbir değerin üçlü kodlaması yoktur; literal derleme zamanında reddedilir.",
            "let t : Trit = 2        // ✗ E2011",
            "let t : Trit = 1        // ✓ (-1, 0, +1 geçerli)",
        ),
        E2012 => Explanation::new(
            "Register tipi belirlenemiyor",
            "Register'ın ne tip anotasyonu ne de tip çıkarılabilecek bir başlangıç değeri var.",
            "Register genişliği gerçek flip-flop'ları tanımlar; derleme zamanında bilinmelidir. Register'a açık bir tip ya da tipi belirsiz olmayan bir başlangıç değeri verin.",
            "reg r                   // ✗ E2012: genişlik bilinmiyor",
            "reg r : u8 = 0          // ✓",
        ),
        E2013 => Explanation::new(
            "Geçersiz struct bildirimi",
            "Bu düz struct bir veri değerini tanımlayamaz.",
            "Düz 'struct' tek yönlü bir veri değeridir: register'da tutulur, karşılaştırılır, 'as' ile dönüştürülür ve donanımda alan başına bir sinyale iner. Bu yüzden en az bir alanı olmalıdır (sıfır genişlikli değer sinyal değildir) ve alanları saat alanı ya da yön taşımaz — değerin tamamı onu tutan sinyalin alanındadır. Alan başına alan (domain), yön ve 'struct port' bundle'ları yönlü port alanlarını gruplayan, değer olmayan 'struct port'a aittir.",
            "struct Empty { }                // ✗ E2013: alan yok\nstruct P { a : u4 @Fast }        // ✗ E2013: alanda domain\nstruct Q { bus : AxiLite }       // ✗ E2013: AxiLite bir 'struct port'",
            "struct P { a : u4, b : bool }   // ✓\nin p : P @Fast                   // ✓ domain sinyalin üstünde\nstruct port Link { out d : P  in ready : bool }   // ✓ bundle struct taşıyabilir",
        ),
        E2014 => Explanation::new(
            "Struct literalinde eksik ya da yinelenen alan",
            "Struct'ın her alanı literalde tam bir kez verilmelidir.",
            "Donanımda her bitin açık bir kaynağı olmalıdır. Örtük varsayılan değer reset değerinde bir alanı sessizce sıfırlar, kombinasyonel mantıkta unutulan alanı gizler; bu yüzden struct literali bütün alanları, her birini bir kez, herhangi bir sırayla listeler ('P { a, b }' kısa biçimi aynı adlı yerel değerleri alır). Register'ın tek alanını değiştirmek için alana atayın: 'p.a <= x'.",
            "reg p : P = P { a: 0 }                 // ✗ E2014: 'b' alanı eksik\nlet q : P = P { a: 1, a: 2, b: true }  // ✗ E2014: 'a' iki kez",
            "reg p : P = P { a: 0, b: false }       // ✓\non clk { p.a <= x }                    // ✓ tek alanı güncelle",
        ),

        E2015 => Explanation::new(
            "Fonksiyonun sonucu yok",
            "Fonksiyon dönüş tipini bildirmeli ve gövdesini son ifadeyle bitirmelidir.",
            "Volt fonksiyonu adlı bir kombinasyonel ifadedir: gövdesi 'let' bağlamaları ve ardından hesapladığı değerdir; çağrının donanımı o değerdir. Dönüş tipi ya da son ifadesi olmayan fonksiyon hiçbir şey hesaplamaz, donanım anlamı yoktur. 'return' deyimi yoktur: erken dönüş bir öncelik kodlayıcısıdır ve if/else zinciri bunu açıkça söyler.",
            "fn parity(x: u8) {              // ✗ E2015: dönüş tipi yok\n    popcount(x) & 1\n}\nfn inc(a: u8) -> u8 {\n    let t = a + 1                // ✗ E2015: son ifade yok\n}",
            "fn inc(a: u8) -> u8 {\n    let t = a + 1\n    t                            // ✓ son ifade sonuçtur\n}",
        ),
        E2016 => Explanation::new(
            "Fonksiyon kombinasyonel değil",
            "Fonksiyon gövdesi durum tutamaz, sinyal süremez; imzası saat ya da sıfırlama alamaz.",
            "Fonksiyon çağrısı her çağrı yerinde bir kombinasyonel devreye dönüşür. Gövdedeki 'reg', 'on' ya da 'comb' bloğu, örnek ya da sync() çağrı yerinde görünmeyen register'lar kurar ve her çağrı sessizce bir kopya daha üretirdi. Atama bir ifadenin içinden sinyal sürerdi. Saat ya da sıfırlama parametresi fonksiyonu bir saat alanına bağlar; kombinasyonel bir değerin saat alanı yoktur. Durum gerekiyorsa modül yazın.",
            "fn acc(x: u8) -> u8 {\n    reg s : u8 = 0               // ✗ E2016: fonksiyonda durum\n    s\n}\nfn f(clk: clock, x: u8) -> u8 { x }   // ✗ E2016: saat parametresi",
            "fn sat_inc(a: u8) -> u8 {\n    if a == 255 { a } else { a + 1 }   // ✓ saf kombinasyonel\n}",
        ),

        // ─── Sabit değerlendirme (const-eval.md) ───
        E2020 => Explanation::new(
            "Döngüsel sabit bağımlılığı",
            "Bu sabiti hesaplamak kendi değerini gerektiriyor.",
            "Sabitler derleme zamanında bağımlılık sırasıyla hesaplanır; döngünün iyi tanımlı bir sonucu yoktur. Değerlerden birini bağımsız girdilerden hesaplayarak döngüyü kırın.",
            "const A : u32 = B + 1;\nconst B : u32 = A + 1;  // ✗ E2020: A → B → A",
            "const A : u32 = 4;\nconst B : u32 = A + 1;  // ✓",
        ),
        E2021 => Explanation::new(
            "Sabit ifade bekleniyor",
            "Bu konum derleme zamanı değeri istiyor, ama ifade bir çalışma zamanı sinyaline bağlı.",
            "Tip genişlikleri, dizi boyutları ve aralık sınırları donanımın kendisini biçimlendirir; tasarım kurulmadan önce sabitlenmelidir. Sinyali bir 'const' ile değiştirin ya da değişen kısım sabit boyutlu donanım üzerinde çalışma zamanında olacak şekilde yeniden yapılandırın. Bir register'ın reset değeri ('reg r : u8 = 0') de çalışma zamanı sinyali okumaz: literal, sabit, enum varyantı, generic parametre ve bunların fonksiyonlarından kurulur; port, register, wire, 'let' ya da örnek çıkışı adlandırmaz. Reset etkinken yüklenir; orada bir sinyal saat alanı ve güven denetimlerini atlar, asenkron reset'te de sentez standart bir flip-flop üretmez. Bir sabite resetleyin ve sinyali bir 'on' bloğunda yükleyin; reset bırakıldıktan bir çevrim sonra bir kez yüklemek için bir bayrak kullanın: 'reg started : bool = false' ve 'on clk { started <= true; if !started { r <= a } }'.",
            "in  n : u8\nwire buf : bits<n>      // ✗ E2021: 'n' çalışma zamanı verisi",
            "const N : u32 = 8;\nwire buf : bits<N>      // ✓",
        ),
        E2022 => Explanation::new(
            "Derleme zamanı taşması",
            "Bu sabit ifadeyi hesaplamak derleme zamanı aralığının dışına çıkıyor.",
            "Sabit ifadeler, her Volt tam sayı tipinden geniş 128 bitlik bir aralıkta tam değerle hesaplanır; bildirilen tipe sığmayan sonuç E2010'dur. Bu aralığın da dışına çıkan bir ara değerin tam değeri yoktur; sessiz sarmalama değil, hatadır.",
            "const X : u64 = 18446744073709551615 * 18446744073709551615  // ✗ E2022",
            "const X : u64 = 18446744073709551615                         // ✓",
        ),
        E2023 => Explanation::new(
            "Sıfıra bölme",
            "Bir sabit ifade sıfıra bölüyor (veya sıfırla kalan alıyor).",
            "Sıfıra bölmenin ne derleme zamanında ne donanımda bir değeri vardır. Bu hata çoğunlukla dolaylı görünür: bölen, sıfıra denk gelen başka bir sabittir — bu ifadeyi besleyen sabit zincirini kontrol edin.",
            "const STEP : u32 = 8 / (DEPTH - DEPTH);  // ✗ E2023",
            "const STEP : u32 = 8 / DEPTH;            // ✓ (DEPTH > 0)",
        ),
        E2024 => Explanation::new(
            "Geçersiz kaydırma miktarı",
            "Kaydırma miktarı derleme zamanında biliniyor ve negatif ya da bir sabit bildiriminde 128 veya daha büyük.",
            "SystemVerilog kaydırma miktarını işaretsiz bir sayı olarak okur; bu yüzden negatif bir miktar 2^32 - 1 kadar kaydırırdı: 'const K : u8 = 3' ile 'x >> (K - 4)' 600 bitlik x'i 2^32 - 1 kadar kaydırırdı, oysa iki sinyalin aynı çıkarması 511 kadar kaydırır. Kural miktarın tipine değil değerine bakar: 'x >> -1', 'x << (0 - 1)', 'x >> (K - 4)', generic 'const K : i8' ile 'G<-1>' içinde 'x >> K' ve bir for döngüsünde i = 0 için 'x >> (i - 1)' E2024'tür.

Bir sabit bildirimi 128 bitlik tamsayılarla hesaplanır ve 0 ile 127 arasında bir kaydırma miktarı alır: 'const C : u8 = 5 >> 200' de E2024'tür; ileti sonucu biliniyorsa söyler, burada 0.",
            "const K : u8 = 3
y = x >> (K - 4)            // ✗ E2024: miktar -1",
            "y = x << 1                  // ✓ öteki yön
y = x >> ((K - 4) as u9)    // ✓ 511 kaydırma",
        )
        .with_note(
            "'as' tipin genişliğinde keser, '~' tipin genişliğinde tersler: '(K - 4) as u9' 511'dir, 'const B : u8 = 5' ile '~B' 250'dir; ikisi de negatif değildir. İşaretli bir miktar ('const K : i8 = -1') ise E2003'tür, çünkü kaydırma miktarı işaretsiz olmalıdır. Bir tasarımda değerin genişliğinden küçük olmayan bilinen bir miktar ('x : u8' için 'x << 9') W2013 uyarısıdır: bütün bitler dışarı kayar.",
        ),
        E2025 => Explanation::new(
            "Geçersiz genişlik",
            "Genişlik, uygulama sınırı içinde pozitif bir tamsayı olmalıdır.",
            "bits<0> kablosu olmayan donanım olurdu; negatif veya devasa genişliğin fiziksel anlamı yoktur. Genişlikler genellikle başka sabitlerden hesaplanır — o hesapta alttan taşma veya yanlış işlenen arayın.",
            "wire w : bits<0>        // ✗ E2025",
            "wire w : bits<8>        // ✓",
        ),
        E2026 => Explanation::new(
            "Dizi boyutu sınır aşımı",
            "Bildirilen dizi, uygulama sınırından daha büyük.",
            "Devasa dizi boyutu neredeyse her zaman yanlış hesaplanmış bir sabittir (örneğin sarmalanmış bir çıkarma). Sınır, derleyiciyi ve sonraki araçları imkânsız bir tasarımla baş başa kalmaktan korur.",
            "wire mem : [u8; 1 << 40]    // ✗ E2026",
            "wire mem : [u8; 1024]       // ✓",
        ),
        E2027 => Explanation::new(
            "Döngü açma sınırı aşıldı",
            "Bu derleme zamanı 'for' döngüsü, açma (unrolling) sınırının ötesine genişliyor.",
            "'for'un her yinelemesi gerçek donanıma dönüşür: bir milyon yinelemelik döngü, gövdenin bir milyon kopyasıdır. Sınırın aşılması genellikle yanlış bir sabit sınırdır; tasarım gerçekten o kadar donanım istiyorsa belleğe veya sıralı bir sürece dönüştürün. 'comb' ya da 'on' içindeki iç içe döngüler bir küme olarak da sınırlıdır: gövdeleri döngü değerlerinin her bileşimi için bir kez denetlenir, bu yüzden yineleme sayılarının çarpımı en çok 65535 olabilir; dış döngüyü bölün ya da aralıkları daraltın. Aynı kod bir derleme biriminde açılan her şeyin toplam boyunu da sınırlar — açılan döngü gövdeleri, generic modül örneklemeleri ve açılan fonksiyon çağrıları tek bir AST düğüm bütçesini paylaşır. Gövdesinde başka bir fonksiyonu iki kez çağıran fonksiyon her seviyede ikiye katlanır; bu tür kısa bir zincir milyonlarca düğüm isteyebilir; bütçeyi aşan çağrı yeri raporlanır.",
            "for i in 0..10_000_000 {    // ✗ E2027\n    t[i] = d[i]\n}",
            "for i in 0..WIDTH {         // ✓ küçük bir sabitle sınırlı\n    t[i] = d[i]\n}",
        ),
        E2028 => Explanation::new(
            "Geçersiz aralık (end < start)",
            "Sabit aralığın sonu başından küçük.",
            "Aralıklar yukarı doğru yineler; end < start iken yinelenecek bir şey yoktur ve sınırlar neredeyse kesinlikle yer değiştirmiştir. Bilerek yazılmış boş aralık (start == end) geçerlidir — yalnız ters olanlar reddedilir.",
            "for i in 8..0 {         // ✗ E2028\n    t[i] = d[i]\n}",
            "for i in 0..8 {         // ✓\n    t[i] = d[i]\n}",
        ),
        E2029 => Explanation::new(
            "Sabit dizi indeksi sınır dışı",
            "Bu derleme zamanı indeksi dizinin sınırları dışında.",
            "Dizinin boyutu da indeks de derleme zamanında bilinir; sınır dışı erişim olasılık değil kesinliktir. Genellikle dizi boyutuyla uyuşmayan bir döngü sınırından kaynaklanır.",
            "wire t : [u8; 4]\ny = t[4]                // ✗ E2029: geçerli indeksler 0..3",
            "y = t[3]                // ✓",
        ),
        E2030 => Explanation::new(
            "Geçersiz enum kodlaması",
            "Enum'un varyantlarına tek ve belirsizliksiz bir donanım kodlaması verilemiyor.",
            "Enum düz bir bit vektörüne iner: varsayılan olarak varyantlar bildirim sırasıyla 0, 1, 2 ... numaralanır ve genişlik max(1, clog2(n)) olur. Açık değerler ('Add = 0, Jal = 8') ve taban tipi ('enum Op : u4') dış bir kodlamayı (opcode, belgelenmiş register kodu) tasarıma taşır. Kurallar: ya bütün varyantların açık değeri vardır ya hiçbirinin (karışık liste iki türlü okunur — 'A = 5'ten sonraki değer SystemVerilog ve Rust'ta 6'dır); değerler birbirinden farklıdır; taban tipi her varyanta yetecek genişlikte işaretsiz uN, uint<N> ya da bits<N>'dir; enum'un en az bir varyantı vardır.",
            "enum Op : u4 { Add = 0, Sub, Jal = 8 }   // ✗ E2030: karışık açık/örtük değer\nenum Mode : i4 { A = 0, B = 1 }          // ✗ E2030: taban tipi işaretsiz olmalı\nenum Dup { A = 1, B = 1 }                // ✗ E2030: yinelenen değer 1",
            "enum Op : u4 { Add = 0, Sub = 1, Jal = 8 }   // ✓\nenum Mode : u1 { A = 0, B = 1 }             // ✓",
        ),

        E2031 => Explanation::new(
            "Aritmetikten gelen farklı genişlikte değerlerin karşılaştırması",
            "Karşılaştırmanın bir yanı, öbür yanından bir ya da daha çok bit geniş bir aritmetik sonuç; Volt fazla bitlerin atılması mı tutulması mı gerektiğini bilmiyor.",
            "Toplama taşma bitini tutar: a ve b u3 iken 'b + 1' 4 bitlik bir değerdir (b = 7 için 8). 3 bitlik 'a' ile karşılaştırılırken taşma biti atılabilir, 3 bitte sarılır ('a == b + 1', a = 0 ve b = 7 için doğru), ya da tutulabilir (o zaman yanlış). İkisi de makul ve farklı sonuç verir; bu yüzden Volt genişliği yazmanızı ister. Aynısı tipsiz let ('let s = b + 1' taşma bitini tutar) ve kontratlar için de geçerlidir.\n\nYanlardan biri derleme anında bilinen bir sabitse ve öbür yanın genişliğine sığıyorsa kural uygulanmaz: 'count == LIMIT - 1' iki genişlikte de aynı sonucu verir. Geniş yan dar yana sığmayan bir sabitse karşılaştırma her çevrimde aynı sonucu verir ve hata bunu söyler.",
            "in  a : u3\nin  b : u3\nlet s = b + 1\n\ny = a == b + 1      // ✗ E2031: u3, 4 bitlik toplamla karşılaştırılıyor\nz = a == s          // ✗ E2031: s 4 bit genişliğinde",
            "y = a == (b + 1)[2:0] as u3     // ✓ 3 bitte sarsın\ny = (a as u4) == b + 1          // ✓ taşma kalsın\nz = a == s[2:0] as u3           // ✓ let ile de aynı\n\n// kontratta aynı iki yazım:\ninvariant: l == (prev(l) + 1)[2:0] as u3   // ✓\ninvariant: (l as u4) == prev(l) + 1        // ✓",
        )
        .with_note("'(b + 1)[2:0] as u3' alt 3 biti açıkça seçer; düz '(b + 1) as u3' aynı kesmedir ama her daraltan 'as' gibi uyarır (W2010). Tipli let de olur: 'let wrapped : u3 = b + 1' sarar, 'let widened : u4 = a' taşmayı tutar; let'in prev() tutamadığı kontratta 'as' kullanın."),

        // ─── Saat/sıfırlama alanları (domain-inference.md) ───
        E3001 => Explanation::new(
            "Saat Alanı Geçişi (CDC) İhlali",
            "İki farklı saat alanındaki sinyaller doğrudan bağlanamaz.",
            "Hedef flip-flop, kaynak sinyali kurulum (setup) veya tutma (hold) penceresi içinde yakalarsa metastabil duruma girer. Çıkış bir süre kararsız kalır ve sonra rastgele 0 veya 1'e yerleşir.\n\nBu hata Verilog'da sessizce derlenir ve genellikle silisyumda ortaya çıkar — hata ayıklamanın en pahalı noktasında. Volt geçişi derleme hatası yapar.",
            "domain Fast { clock = posedge }\ndomain Slow { clock = posedge }\n\nmodule Bad {\n    in  data   : u8 @Fast\n    out result : u8 @Slow\n\n    result = data          // ✗ E3001\n}",
            "result = sync(data, slow_clk)    // ✓ iki flip-flop",
        )
        .with_note("sync() her biti bağımsız senkronize eder. Çok bitli veride bitler farklı saat kenarlarında yakalanabilir (0b11111111 → 0b11110000 geçersiz ara değer). Çok bitli geçişlerde Gray kodlama (sayaçlar), AsyncFifo (veri akışı) veya handshake protokolü (kontrol) kullanın.\n\nSaatsiz bir modül kombinasyonel mantıktır. Yerleştirildiği yerde her çıkışı, o çıkışın bağlı olduğu girişlerin saat alanını taşır; içinden geçen bir geçiş aynı hatadır. Bir çıkış iki alandan gelen girişleri birleştirirse hata örneğin olduğu yerde raporlanır. Alan anotasyonu taşıyan çıkış o alanda kalır ve bağlı olduğu girişler de o alanda olmalıdır: başka alandan gelen değer de örneğin olduğu yerde raporlanır. Saatsiz bir extern modülün portları alan anotasyonu taşımıyorsa her çıkışı her girişe bağlı sayılır; anotasyon orada sizin beyanınızdır ve denetlenmez. sync() 'p.y'yi doğrudan alamaz: önce adlandırın ('let p_y_raw = p.y') ve adı senkronize edin.")
        .with_docs(&["https://volthdl.org/tour/cdc-error.html"]),
        E3002 => Explanation::new(
            "Tanımsız saat alanı",
            "'@' anotasyonu hiç bildirilmemiş bir alanı adlandırıyor.",
            "Her alan anotasyonu bir 'domain' bildirimine karşılık gelmelidir; derleyici saatini ve sıfırlama davranışını buradan öğrenir. Bilinmeyen alan adı genellikle yazım hatasıdır ya da bildirim içe aktarılmamış bir modüldedir.",
            "module M {\n    in data : u8 @Fasst    // ✗ E3002: 'domain Fasst' yok\n}",
            "domain Fast { clock = posedge }\nmodule M {\n    in data : u8 @Fast     // ✓\n}",
        )
        .with_docs(&["https://volthdl.org/tour/cdc-error.html"]),
        E3003 => Explanation::new(
            "Sıfırlama alanı geçişi (RDC)",
            "Bir reset bırakması ulaştığı her saate senkronlanmamış: tek bir asenkron reset portu birden çok saat alanınca paylaşılıyor, aynı ham reset bir saatte iki kez senkronlanıyor ya da bir ham reset portu beslediği alanla uyuşmuyor.",
            "Reset'i asenkron olarak etkinleştirmek zararsızdır; BIRAKMAK değildir. Bir saate senkron olan bırakma diğer her saate asenkrondur; ikinci alanın register'ları reset'ten farklı çevrimlerde çıkabilir ya da metastabil olabilir (recovery/removal ihlali). Volt polarite başına tek reset portu üretir ('rst' / 'rst_n'); aynı polariteli iki 'reset = async' alan tek portu paylaşır ve bırakması en fazla bir saate senkron olabilir. Çözüm ham reset'i açıkça almaktır: 'in rst_n : reset(async, active_low)'. Derleyici portun beslediği her saat için iki aşamalı bir bırakma senkronizörü ekler (asenkron etkinleştirme, senkron bırakma) ve her alanı kendi zincirinden sıfırlar. Aynı kod şunları da raporlar: bir saatte iki kez senkronlanan ham reset (ebeveyn ve bir örnek ayrı zincir ekler, iki bırakma farklı çevrimlere düşebilir), '(sync|async, polarite)' beslediği alandan farklı ham port, başka bir alanın otomatik portuyla aynı adı taşıyan ham port ve otomatik reset portu, çocuğun reset'li register'larından hiçbirinin çalışmadığı bir saatin bırakma senkronizörüne bağlanacak bir çocuk örneği (çocuğa ham bir reset portu verip ham reset'i ona bağlayın; çocuk kendi saatlerinin her birine bir senkronizör ekler). İki çocuk ham reset'i bir örnek çıkışının saatinde (bir PLL'in 'p.c0'ı) senkronluyorsa ebeveyn de onu o saate senkronlayamaz: çocukları o saati ve ham reset'i alan tek bir modüle, otomatik reset portlu çocukları olarak koyun.",
            "domain Fast { clock = posedge, reset = async active_low }\ndomain Slow { clock = posedge, reset = async active_low }\nmodule Top {\n    in fast_clk : clock @Fast    // ✗ E3003: 'rst_n' iki saate hizmet ediyor\n    in slow_clk : clock @Slow\n}",
            "module Top {\n    in fast_clk : clock @Fast\n    in slow_clk : clock @Slow\n    in rst_n : reset(async, active_low)   // ✓ saat başına bir senkronizör\n}",
        )
        .with_note("İki alan arasındaki VERİ geçişleri hâlâ E3001'dir; E3003 yalnız reset'in kendisiyle ilgilidir. 'reset = sync' bir alanın 'rst'yi başka bir saatle paylaşması daha hafif olan W3010'dur.")
        .with_docs(&["https://volthdl.org/tour/cdc-error.html"]),
        E3004 => Explanation::new(
            "Sıfırlama sekans ihlali",
            "Bir register, bağımlı olduğu alan serbest bırakılmadan önce sıfırlamadan çıkıyor.",
            "Sıfırlama bırakma sırası bir sözleşmedir: tüketici mantık üreticisinden önce uyanırsa henüz sıfırlanmamış taraftan gelen çöpü işler. Bildirilen sıfırlama sekansı, veri akışının bağımlılık yönüyle uyuşmalıdır.",
            "// Tüketici 1. adımda, üreticisi 2. adımda bırakılıyor\n// ✗ E3004: tüketici üreticiden önce uyanıyor",
            "// Önce üretici alanı, sonra tüketiciyi bırakın\n// ✓ sıra veri akışıyla uyumlu",
        ),
        E3005 => Explanation::new(
            "Koşullu sıfırlama karşılanmadı",
            "Bu register bazı yollarda yalnız garanti edilmeyen bir koşul altında sıfırlanıyor.",
            "Sıfırlama değeri bildiren bir register, sıfırlama her tetiklendiğinde o değeri gerçekten almalıdır. Sıfırlama ataması fazladan bir 'if' altındaysa register'ın eski (bilinmeyen) değerini koruduğu sıfırlama çevrimleri oluşur — bildirilen sıfırlama değeri yalan olur.",
            "on clk {\n    if mode == 0 {\n        r <= 0          // ✗ E3005: yalnız mode == 0 iken sıfırlanıyor\n    }\n}",
            "on clk {\n    r <= 0              // ✓ koşulsuz sıfırlama değeri\n}",
        ),
        E3006 => Explanation::new(
            "Güç alanı geçişi izolasyonsuz",
            "Bir sinyal, kapatılabilir bir güç alanından izolasyon hücresi olmadan çıkıyor.",
            "Kaynak alan kapandığında çıkışları tanımsız seviyelere sürüklenir; izolasyon (clamp_low, clamp_high veya latch) olmadan alıcı mantık çöp okur. Kapatılabilir bir alandan çıkan her geçiş izolasyon davranışını bildirmelidir.",
            "// src kapatılabilir PD1 alanında, izolasyon yok\ny = src                 // ✗ E3006",
            "@isolate(clamp_low)\ny = src                 // ✓ PD1 kapalıyken tanımlı değer",
        )
        .with_note("Güç alanları V1 özelliğidir; bu denetim F-serisi sürümlerde etkin değildir."),
        E3007 => Explanation::new(
            "Güç sekans ihlali",
            "Bir alan, bildirilen sıranın dışında açılıyor veya kapanıyor.",
            "Güç alanları birbirine bağımlıdır: bir ada, dayandığı raylar ve alanlar kararlı olmadan uyanmamalıdır. Bildirilen güç sekansı bağımlılık grafiğiyle karşılaştırılır; ihlaller derleme zamanında reddedilir.",
            "// PD2, PD1'e bağımlı ama önce açılıyor\n// ✗ E3007",
            "// Açılış sırası: PD1 → PD2\n// ✓ bildirilen bağımlılıkla uyumlu",
        )
        .with_note("Güç alanları V1 özelliğidir; bu denetim F-serisi sürümlerde etkin değildir."),
        E3008 => Explanation::new(
            "Retention eksik",
            "Kapatılabilir güç alanındaki durum kapanışta kayboluyor ama açılış sonrası okunuyor.",
            "Alan kapandığında register'ları içeriklerini kaybeder. Tasarım uyanınca o durumu okuyorsa register'lara retention hücresi gerekir (ya da durum açıkça yeniden kurulmalıdır). İkisini de bildirmemek hatadır; uyanış sonrası değer tanımsız olurdu.",
            "// reg cfg kapatılabilir PD1'de, uyanınca okunuyor\nreg cfg : u8 = 0        // ✗ E3008",
            "@retain\nreg cfg : u8 = 0        // ✓ değer kapanışı atlatır",
        )
        .with_note("Güç alanları V1 özelliğidir; bu denetim F-serisi sürümlerde etkin değildir."),
        E3009 => Explanation::new(
            "Bilgi akışı ihlali (trust_level)",
            "Yüksek güven seviyesindeki veri 'declassify'dan geçmeden daha düşük güvenli bir hedefe ulaşıyor.",
            "Bir domain 'trust_level = secret | confidential | public' taşıyabilir. Her sinyal alanının güven seviyesini devralır (saatteki K1/K2 gibi), bir ifade operandlarının en yüksek seviyesini taşır ve derleyici bu etiketi atamalar, 'let' bağlamaları, register'lar, 'if'/'match' koşulları ve örnek portları boyunca izler. Bilgi yalnız aynı ya da daha yüksek seviyeye akabilir: secret → public sızıntıdır, public → secret serbesttir, sabitler her yere uyar. Alanında 'trust_level' olmayan sinyaller sınıflandırılmamıştır: kendilerine yazılan en yüksek seviyeyi alırlar, dolayısıyla anotasyonsuz bir register bir sırrı aklayamaz. Tek meşru düşürme 'declassify(ifade, \"gerekçe\")'dır: değeri public yapar ve W3008 iz kaydı bırakır.",
            "domain SecureCore { trust_level = secret }\ndomain Debug      { trust_level = public }\n\nmodule KeyStore {\n    in  clk       : clock\n    in  key       : u128 @SecureCore\n    out debug_out : u8   @Debug\n    debug_out = key[7:0]                // ✗ E3009: gizli veri açık çıkışa akıyor\n}",
            "    out busy : bool @Debug\n    busy = declassify(state != IDLE, \"state visibility only\")   // ✓ bilinçli, W3008 kaydeder",
        )
        .with_note("trust_level taşıyan ama modülde clock portu olmayan bir domain yeni saat alanı AÇMAZ: sinyal modülün saatinde kalır (K11), anotasyon yalnız sınıflandırır. Güven yalnız tip seviyesinde denetlenir — üretilen SystemVerilog değişmez."),
        E3010 => Explanation::new(
            "Domain belirsiz",
            "Modülde birden çok saat alanı var ve bu sinyal hangisine ait olduğunu söylemiyor.",
            "Tek saatli tasarımda her şey otomatik çıkarılır; domain kavramını hiç görmezsiniz. İki alan var olduğu anda anotasyonsuz bir sinyal ikisine de ait olabilir — yanlış tahmin gerçek bir CDC'yi gizlerdi. Sinyali '@Domain' ile işaretleyin.",
            "module M {\n    in a : u8 @Fast\n    in b : u8 @Slow\n    wire t : u8         // ✗ E3010: @Fast mı @Slow mu?\n}",
            "    wire t : u8 @Fast   // ✓ açıkça belirtildi",
        )
        .with_docs(&["https://volthdl.org/tour/cdc-error.html"]),
        E3011 => Explanation::new(
            "Register birden fazla domainden yazılıyor",
            "Farklı saat alanlarındaki iki 'on' bloğu aynı register'ı yazıyor.",
            "Bir flip-flop'un tam olarak bir saat girişi vardır; iki alandan yazmak aslına sadık sentezlenemez ve simülasyonda yarış (race) üretir. Register'ı tek alanda tutun; diğer alanın verisini sync() veya FIFO ile taşıyın.",
            "on fast_clk { r <= a }\non slow_clk { r <= b }  // ✗ E3011",
            "on fast_clk {\n    r <= if sel { sync(b, fast_clk) } else { a }   // ✓ tek alan\n}",
        )
        .with_docs(&["https://volthdl.org/tour/cdc-error.html"]),
        E3012 => Explanation::new(
            "'on' bloğunda yabancı domain sinyali okunuyor",
            "'on' bloğunun saati bir alana ait, ama ifade başka alandan bir sinyal okuyor.",
            "Yabancı alanın sinyalini bu saatin kenarında okumak gizli bir CDC'dir — değer tam örneklenirken değişebilir. Okuma önce sync()'ten (tek bit) ya da uygun bir çok bitli köprüden geçmelidir.",
            "on slow_clk {\n    r <= fast_data      // ✗ E3012: fast_data @Fast\n}",
            "on slow_clk {\n    r <= sync(fast_data, slow_clk)   // ✓\n}",
        )
        .with_docs(&["https://volthdl.org/tour/cdc-error.html"]),

        E3013 => Explanation::new(
            "Bundle alanları farklı saat alanlarında çıkarıldı",
            "Bir bundle portunun düzleştirilmiş alanları farklı saat alanlarına düştü.",
            "Bundle (struct port) tek bir arayüzdür: bütün alanlar modül sınırını birlikte geçer, bu yüzden hepsi aynı saat alanında olmalıdır. Port anotasyonundan farklı bir alan seviyesi @Domain anotasyonu ya da farklı saatlerin bloklarından kullanılan alanlar arayüzü bir CDC sınırından böler. Portun tamamını tek bir alanla anotasyonlayın ya da arayüzü iki bundle'a ayırın.",
            "struct port Bus {\n    out data  : u8 @Fast\n    in  ready : bool @Slow    // ✗ E3013: aynı bundle, iki alan\n}",
            "struct port Bus {\n    out data  : u8\n    in  ready : bool\n}\nmodule M {\n    in  clk : clock\n    out bus : Bus @Fast         // ✓ bütün bundle tek alanda\n}",
        ),

        E3014 => Explanation::new(
            "Aynı sembolik saat alanına iki farklı saat bağlandı",
            "Bir örneğin iki saat portu aynı alan anotasyonunu taşıyor ama farklı saat alanlarından sürülüyor.",
            "extern module içinde tanımsız bir @Ad sembolik saat alanıdır: her örneklemede tam olarak bir gerçek alanı temsil eder, hangisi olduğuna saat bağlantısı karar verir. İki saat portu aynı sembolik alanı paylaşıyorsa sarmalanan SystemVerilog modülü o tarafta tek saatlidir — bu portları farklı saatlerden beslemek, derleyicinin içini göremediği kara kutunun içinde bir saat alanı geçişi açar. Aynı kural saat portları aynı @Alan adını taşıyan sıradan modüller için de geçerlidir.",
            "extern module ExtRegFile {
    in wr_clk : clock @Core
    in rd_clk : clock @Core   // tek alan, iki saat ucu
    ...
}
let rf = ExtRegFile {
    wr_clk: sys_clk,           // @Core := SysDomain
    rd_clk: pix_clk,           // ✗ E3014: @Core zaten SysDomain
}",
            "let rf = ExtRegFile {
    wr_clk: sys_clk,
    rd_clk: sys_clk,           // ✓ iki uç da SysDomain
}
// ya da çekirdek gerçekten çift saatliyse taraflara kendi alanlarını verin:
extern module ExtRegFile {
    in wr_clk : clock @Src
    in rd_clk : clock @Dst
    ...
}",
        )
        .with_docs(&["https://volthdl.org/tour/cdc-error.html"]),

        E3015 => Explanation::new(
            "Fonksiyonda declassify",
            "Güven seviyesi düşürme fonksiyon gövdesinde yazılamaz.",
            "declassify bir güvenlik kararıdır; bu yüzden Volt onu gerekçesiyle, yapıldığı yerde görünür tutar. Fonksiyon gövdesi her çağrı yerinde açılır; içindeki bir declassify her çağıranda görünmez bir düşürme olurdu. Fonksiyonu çağırın, sonucunu çağıran modülde, inceleyenin gördüğü yerde declassify edin.",
            "fn reveal(k: u8) -> u8 {\n    declassify(k, \"debug\")      // ✗ E3015\n}",
            "fn mix(k: u8) -> u8 { k ^ 0x5A }\n...\nlet shown = declassify(mix(key), \"maskeli değer\")   // ✓ modülde",
        ),

        E3016 => Explanation::new(
            "Saat kenarı olmayan alanın saatiyle flop",
            "'clock = none' ile bildirilmiş bir alanın saati, flop'ların kenarında örneklediği bir yerde kullanılıyor. Böyle bir alanın saat kenarı yoktur; onunla hiçbir şey örneklenemez.",
            "'clock = none', sinyalleri hiçbir saat kenarıyla zamanlanmayan bir alan bildirir; örneğin asenkron girişler. 'on' bloğu değerini saat kenarında örnekleyen bir register tanımlar; kenarı olmayan alanda örnekleme yapılacak bir an yoktur. Volt buna yine de '@(posedge clk)' üretiyordu: alanın var olmadığını söylediği bir kenarla zamanlanan bir flop.\n\nSinyal her saat çevriminde bir kez değişecekse alana kenarını verin ('clock = posedge' ya da 'negedge'). Kombinasyonelse 'on' bloğu yerine bir 'comb' bloğunda ya da modül düzeyinde '=' ile yazın. Kenarsız alandaki bir sinyali saatli bir alana almak için orada sync() ile okuyun.",
            "domain Async { clock = none }\nin clk : clock @Async\non clk { r <= d }        // ✗ E3016: örneklenecek kenar yok",
            "domain Async { clock = posedge }\non clk { r <= d }        // ✓ alanın saat kenarı var\n// ya da kombinasyonel:\ncomb { y = d }",
        )
        .with_note(
            "Yalnız 'on' blokları değil, flop üreten her kullanım denetlenir: sync() hedef saati; sync() kaynağı önce yakaladığında kaynağın alanının saat portu; yerleşik primitiflerin saat portları (SyncFifo, AsyncFifo, Ram, ...); alanı kenarlı olan alt modül saat portu; kontratların örneklendiği saat (modülün ilk saat portu); bir ham reset portunun, bir çocuğun otomatik reset'ini sıfırlayan bırakma zinciri (saatte iki flop): orada alana 'reset = none' yazılır, çünkü kenarı olmayan saat hiçbir register'ı zamanlamaz.",
        ),

        // ─── Bağlantı/sürücü (type-inference.md) ───
        E4001 => Explanation::new(
            "Çift sürücü",
            "Aynı sinyal (ya da aynı bitleri) iki kaynak tarafından sürülüyor.",
            "Tek kabloda iki sürücü elektriksel kısa devredir: anlaşamadıkları her an sonuç bir değer değil çekişmedir (contention). Kaynakları tek atamada birleştirin (mux veya öncelik ifadesi) — her an tam bir değer kazansın. Her kaynak sayılır: başka bloktaki atama, 'let' başlangıç değeri, giriş portu (örnekleyen üst modül sürer) ve alt modülün inout/opendrain portuna bağlı wire (o port üzerinden üç durumlu sürülür). Kısmi hedefler yalnız bitleri kesişirse çakışır: y[7:4] ve y[3:0] geçerli, y = a ve y[0] = b değil. Tek 'on' ya da 'comb' bloğundaki atamalar tek sürücüdür. Blok içindeki 'let' de bir değerin adıdır, değişken değildir: ona atama (t = b, t <= b) E4001'dir.",
            "y = a\ny = b                   // ✗ E4001: hangisi kazanır?\nlet v = a\nv = b                   // ✗ E4001: let başlangıcı v'yi zaten sürüyor",
            "y = if sel { b } else { a }  // ✓ tek sürücü\nlet v = if sel { b } else { a }  // ✓",
        ),
        E4002 => Explanation::new(
            "Sürücüsüz çıkış portu",
            "Bu çıkış portu bildirilmiş ama hiç atanmamış.",
            "Sürülmeyen çıkış boşta yüzer: alıcı mantık tanımsız bir seviye okur. Port gerçekten kullanılmıyorsa arayüzden kaldırın; kullanılıyorsa eksik atama bu modülde bir hatadır.",
            "module M {\n    out y : u8          // ✗ E4002: hiç atanmıyor\n}",
            "module M {\n    out y : u8\n    y = 0               // ✓ (veya gerçek bir değer)\n}",
        ),
        E4003 => Explanation::new(
            "Lineer port çift tüketim",
            "Lineer tipli (&inv T) bir port birden fazla yerde kullanılıyor.",
            "Lineer tipler tam-bir-kez-kullan kaynaklarını kodlar — örneğin tek tüketicisi olması gereken bir bus grant'i veya token. İki kez tüketmek kaynağı çoğaltmak olurdu. Tek tüketimi, kaynağın gerçek sahibi olan bileşenden geçirin.",
            "// grant : &inv Token\na = grant\nb = grant               // ✗ E4003: ikinci tüketim",
            "a = grant               // ✓ tam olarak bir tüketici",
        )
        .with_note("Lineer tipler V1 özelliğidir; bu denetim F-serisi sürümlerde etkin değildir."),
        E4004 => Explanation::new(
            "Lineer port tüketilmedi",
            "Lineer tipli (&inv T) bir port hiç kullanılmıyor.",
            "Lineer değer tam olarak bir kez tüketilmelidir — sessizce düşürmek temsil ettiği kaynağı (token, grant, tek atımlık tanıtıcı) kaybetmek olurdu. Port gerçekten gereksizse yok saymak yerine arayüzden kaldırın.",
            "// grant : &inv Token, hiç referans edilmiyor\n// ✗ E4004",
            "sink = grant            // ✓ tam bir kez tüketildi",
        )
        .with_note("Lineer tipler V1 özelliğidir; bu denetim F-serisi sürümlerde etkin değildir."),

        E4005 => Explanation::new(
            "Bundle alanının yönü ihlal edildi",
            "Etkin yönü giriş olan bir bundle alanına modül içinde atama yapılıyor.",
            "Her struct port alanı bir yön taşır. Port 'in' ile bildirilince bütün alanlar tersine çevrilir (out → in, in → out); böylece master ve slave tek tanımı paylaşır. Ters çevirme sonrası giriş olan bir alan dışarıdan sürülür; ona atama ikinci bir sürücü yaratır. Dışa bakan alanları sürün ya da portu ters yönle bildirin.",
            "struct port Req { out addr : u32, in ready : bool }\nmodule Slave {\n    in req : Req               // req.addr burada GİRİŞ\n    req.addr = 0               // ✗ E4005\n}",
            "module Slave {\n    in req : Req\n    req.ready = true           // ✓ 'in ready' çıkışa döner\n}",
        ),

        E4006 => Explanation::new(
            "Bus'a ait MMIO register alanına RTL'den yazıldı",
            "'volatile' olmayan bir '@reg' register'ının alanına modül gövdesinde atama yapılıyor.",
            "'@mmio' modülünde her register'ın tam bir yazarı vardır. 'volatile' olmayan register bus'a aittir: yazılım yazar, üretilen çözücü saklar, RTL yalnız okur ('let en = regs.control.enable'). Böyle bir alana RTL'den atama, üretilen yazma mantığının yanında ikinci bir sürücü yaratır. Donanımın güncellediği register'lar (durum, girişler, sayaçlar) 'volatile' bildirilir: RTL onları '<=' ile yazar, bus yalnız okur ('@w1c' alanı istisnadır — yazılım 1 yazarak temizler).",
            "@mmio(base = 0, bus = AXI4Lite)
module Gpio {
    in clk : clock
    in pins_in : u8
    @reg(offset = 0x08, access = ReadOnly)
    input : { pins : u8, @reserved : bits<24> }
    on clk { regs.input.pins <= pins_in }   // ✗ E4006: 'input' volatile değil
}",
            "@mmio(base = 0, bus = AXI4Lite)
module Gpio {
    in clk : clock
    in pins_in : u8
    @reg(offset = 0x08, access = ReadOnly, volatile)
    input : { pins : u8, @reserved : bits<24> }
    on clk { regs.input.pins <= pins_in }   // ✓ donanıma ait
}",
        ),

        E4013 => Explanation::new(
            "Özyineli fonksiyon",
            "Fonksiyon kendini doğrudan ya da başka fonksiyonlar üzerinden çağırıyor.",
            "Her fonksiyon çağrısı derleme zamanında donanıma açılır, çağrı başına bir kombinasyonel kopya. Özyineli çağrının dibi yoktur: 'f' bir 'f' kopyası içerir, o da bir 'f' kopyası, sonsuza dek. Derleme zamanı sınırlı donanım özyinelemesi döngüyle ya da her seviye için ayrı fonksiyonla yazılır.",
            "fn f(x: u8) -> u8 { f(x) }                  // ✗ E4013: f → f\nfn g(x: u8) -> u8 { h(x) + 1 }\nfn h(x: u8) -> u8 { g(x) }                  // ✗ E4013: g → h → g",
            "fn g(x: u8) -> u8 { h(x) + 1 }\nfn h(x: u8) -> u8 { x ^ 1 }                 // ✓ çağrı çizgesinde döngü yok",
        )
        .with_note(
            "Döngüdeki her fonksiyon bir kez raporlanır; döngüyü kapatan çağrı ve döngü yolu ('g → h → g') ile. Yalnız özyineli bir fonksiyonu çağıran fonksiyonlar raporlanmaz.",
        ),

        // ─── Davranışsal kontratlar ───
        E4007 => Explanation::new(
            "Handshake valid'i ready'ye kombinasyonel bağımlı",
            "Bir 'Handshake<T>' portunun üretici tarafı 'valid'i kombinasyonel bir yolla 'ready'den türetiyor.",
            "valid/ready el sıkışması iki sinyal de aynı çevrimde yüksekken tamamlanır. Protokol (Volt Handshake, AXI A3.3.1) yükümlülüğü üreticiye verir: verisi olunca 'valid'i yükseltir ve 'ready' gelene dek tutar; önce 'ready'ye bakmaz. Tüketici 'ready'yi 'valid'den türetmekte serbesttir. Üretici de 'ready'yi bekleseydi iki taraf birbirini sonsuza dek beklerdi. Derleyici sürekli atamaları, 'let' bağlarını ve 'comb' bloklarını (koşullar dâhil) 'valid'den 'ready'ye doğru izler; bir register ('on clk') yolu keser — 'valid'i register'lanmış durumdan üretin. Yol alt modül örneklerinin içinden de izlenir: bir Volt modülünden, saatsiz bir extern modülden (gövdesi görünmez, bu yüzden her çıkış her girişe bağlı sayılır) ve çıkışları kombinasyonel olan yerleşik modüllerden (EdgeDetect, RoundRobinArbiter, PriorityArbiter). Saatli bir extern modül bu denetim için opaktır. Yalnız bu varsayımla var olan yol da hatadır ve not bunu söyler: 'valid'i register'lanmış durumdan üretin, extern ne yaparsa yapsın yol kesilir. @no_protocol_check bu denetimi değiştirmez; yalnız portun otomatik protokol kontratlarını kapatır.",
            "module Producer {\n    in  clk : clock\n    out tx  : Handshake<u8>\n    tx.valid = tx.ready && have_data    // ✗ E4007: valid, ready'yi bekliyor\n    tx.data  = 0\n}",
            "module Producer {\n    in  clk : clock\n    out tx  : Handshake<u8>\n    reg valid_r : bool = false\n    on clk {\n        if tx.fired { valid_r <= false }\n        else if have_data { valid_r <= true }\n    }\n    tx.valid = valid_r                  // ✓ register'lanmış karar\n    tx.data  = 0\n}",
        ),
        E4008 => Explanation::new(
            "Çift yönlü port yanlış kullanımı",
            "Bir 'inout' ya da 'opendrain' porta doğrudan atama yapılıyor, 'on' bloğu dışında sürülüyor ya da olmayan bir üyesi kullanılıyor.",
            "Çift yönlü bir pad dış dünyayla paylaşılır; değeri sıradan bir ifade değildir: modül her an ya hattı sürer ya da diğer aygıtlara bırakır (yüksek empedans / pull-up). Volt bu kararı modülün kendi register'larında tutar (inout için <p>_oe ve <p>_out, opendrain için <p>_drive_low) — derleyici sentezler — ve tek üç durumlu tamponu 'assign p = enable ? value : \'z' olarak kendisi üretir. Sürekli atama 'p = ifade' veri yoluyla çekişen push-pull sürücü üretirdi; 'on' bloğu dışındaki sürme çağrısının durumu tutacak register'ı yoktur; başka üye adlarının pad üzerinde anlamı yoktur.\n\nTek işlemler: p.drive(değer) (inout), p.drive_low() (opendrain), p.release() — 'on clk' içinde deyim; p.read() — çözümlenmiş hat seviyesi, ifade; p.released / p.driving — sürücü durumu, kontratta ve ifadede. 'opendrain' portu her zaman 'bool'; 'inout' portu bool, uN, iN ya da bits<N>.",
            "module Pad {\n    in  clk : clock\n    in  en  : bool\n    opendrain sda : bool\n    sda = if en { false } else { true }    // ✗ E4008: açık drenaj hatta push-pull\n}",
            "module Pad {\n    in  clk : clock\n    in  en  : bool\n    opendrain sda : bool\n    on clk {\n        if en { sda.drive_low() } else { sda.release() }   // ✓ register'lanmış sürücü niyeti\n    }\n    invariant: !en -> sda.released\n}",
        ),

        E4009 => Explanation::new(
            "Özyineli tip",
            "Bir tip doğrudan ya da başka tipler üzerinden kendini içeriyor: bir struct ya da struct port alanı, bir enum varyant payload'ı ya da temel tipi, ya da bir tip takma adının hedefi tipe geri dönüyor.",
            "Her Volt tipi sabit sayıda bittir ve port grubu derleme zamanında düz portlara açılır, her yaprak alan bir port olur ('req_addr', 'req_ready', ...). Kendini içeren bir tipin sonlu genişliği yoktur: 'struct P { d : u8, f : P }' 8 + genişlik(P) bit isterdi, özyineli bir bundle 'req_req_addr', 'req_req_req_addr', ... diye sonsuza dek açılırdı. Döngü dizilerden ('[S; 4]'), demetlerden, enum payload'larından, tip takma adlarından ve generic argümanlardan ('Box<P>', Box parametresini saklıyorsa) geçebilir.",
            "struct port Req {\n    out addr : u32\n    in  req  : Req      // ✗ E4009: Req, Req içeriyor\n}\nstruct P {\n    d : u8\n    f : [P; 2]          // ✗ E4009: dizi üzerinden\n}\ntype T = T              // ✗ E4009",
            "struct port Req {\n    out addr  : u32\n    in  ready : bool    // ✓ yalnız yaprak alanlar ya da başka (özyineli olmayan) bir tip\n}\nstruct P {\n    d : u8\n    f : [u8; 2]\n}",
        )
        .with_note(
            "Döngüdeki her tip bir kez raporlanır; döngüyü kapatan üye ve döngü yolu ('A.b → B.a → A') ile. Özyineli bir tipe yalnızca başvuran tipler raporlanmaz ve açılmaz da; önce döngüyü giderin. Generic argüman ancak generic tip o parametreyi saklıyorsa sayılır: 'struct Tag<T> { v : u8 }' ile 'Tag<P>' sonludur.",
        ),
        E4010 => Explanation::new(
            "Bundle düzleştirme bütçesi aşıldı",
            "Bir modülün bundle portlarını açmak 4096'dan çok düz port üretirdi ya da bir bundle portu 8 seviyeden derin iç içe.",
            "Bundle düzleştirmesi tip çizgesinin biçimine göre üsteldir: iki alanı olan bir struct port'un iki alanı olan bir struct port'un ... her seviyede ikiye katlanır; bundle dizisi ([Bundle; N]) N ile çarpar. Döngü (E4009) olmasa da kazara elmas biçimli bir çizge milyonlarca port isteyebilir. Bütçe bunu bellek patlaması yerine bir tanıya çevirir: modül başına en çok 4096 düz port (16 alanlık bir arayüzün 256 elemanlı dizisi) ve en çok 8 seviye iç içelik. Gerçek arayüzler iki sınırın da çok altında kalır; daha fazlasına ihtiyaç duyan modül bölünmelidir.",
            "struct port Wide { out f0 : u8  /* ... f16 */ }   // 17 alan\nmodule Sink {\n    in ch : [Wide; 256]     // ✗ E4010: 256 x 17 = 4352 düz port\n}",
            "struct port Wide { out f0 : u8  /* ... f15 */ }   // 16 alan\nmodule Sink {\n    in ch : [Wide; 256]     // ✓ 4096 düz port, bütçe içinde\n}\n// ya da arayüzü birkaç modüle bölün",
        ),
        E4011 => Explanation::new(
            "Örnek portu bağlantı hatası",
            "Bir modül, extern modül ya da yerleşik örneğin bir portu donanımda anlamı olmayan biçimde bağlanmış.",
            "Örnekleme literali üst modülün sinyallerini alt modülün portlarına bağlar: her giriş ve saat bağlanmalıdır (varsayılan değer yok), çıkış inst.port olarak okunur ve literalde bağlanmaz, inout/opendrain port bir hattı paylaşır ve adıyla bir wire'a ya da çift yönlü porta bağlanmalıdır, alt modülün portlarını yalnız alt modül sürer — üst modül inst.port'a atayamaz. Saat alanında reset olan alt modül, üst modülde o alanın (reset'li) bir saatini de ister. Bu bir bağlantı hatasıdır, genişlik sorunu değil.",
            "let f = Filter { clk }                         // ✗ E4011: 'sample' girişi bağlanmamış\nlet g = Filter { clk, sample: x, result: y }   // ✗ E4011: çıkış literalde bağlanmış",
            "let f = Filter { clk, sample: x }\ny = f.result                                   // ✓",
        ),
        E4012 => Explanation::new(
            "Sinyalin bir kısmı hiç sürülmüyor",
            "Sinyal parça parça atanıyor ve bazı parçalarının sürücüsü yok.",
            "Alan alan (p.a = ..., p.b = ...) ya da dilim dilim (y[3:0] = ...) sürülen bir wire, çıkış portu ya da tipli 'let' in her alanı ve her biti sürülmelidir; sürülmeyen parça SystemVerilog'da X/sürücüsüzdür (Verilator UNDRIVEN der) ve Volt X üretmez. Bu, struct literalinin bütün alanları listelemesi kuralının (E2014) alan alan yazımdaki karşılığıdır. Register'lar muaftır: atanmayan alan değerini korur, reset değeri tamdır.",
            "wire p : P\np.a = x                 // ✗ E4012: 'p.b' alanı hiç sürülmüyor\nout y : u8\ny[3:0] = a              // ✗ E4012: 'y' sinyalinin 7..4 bitleri hiç sürülmüyor",
            "wire p : P\np.a = x\np.b = go                // ✓\ny = (a as u8)           // ✓ ya da y[7:4]'ü de sürün",
        ),

        E5001 => Explanation::new(
            "Kontrat ihlal edildi",
            "Formal doğrulama, bu modülün bir kontratını bozan bir yürütme buldu.",
            "Bir kontrat (invariant/ensures/assert) tasarımın erişilebilir her durumu için verilmiş bir sözdür. 'volt verify' bunu SymbiYosys'e kanıtlatmak istedi; çözücü ise kontratın yanlış olduğu bir duruma tasarımı sürükleyen somut bir girdi dizisi — bir karşı örnek — kurdu. Bu bir araç yanılsaması değildir: yazılmış RTL o duruma gerçekten ulaşabilir.\n\nDöngü döngü izlenen yolu görmek için karşı örnek dalga formunu (.vcd) inceleyin; ardından ya mantığı düzeltin ya da senaryo gerçek ortamda sahiden imkânsızsa girişleri 'requires'/'assume' kontratıyla kısıtlayın.\n\n'--mode cover'da roller yer değiştirir: E5001, yazdığınız bir cover'ın --depth içinde ulaşılmadığı demektir. Derleyicinin ürettiği cover (FSM geçişi, sayaç sarması) yalnız Volt resetten ona hiçbir yolun varmadığını kanıtlarsa hatadır; aksi hâlde gereken derinliği söyleyen ya da ulaşılmadığını bildiren bir nottur.",
            "module Ctrl {\n    invariant: !(busy && done)   // ✗ E5001: 7. döngüde ihlal\n}",
            "// 1) busy ve done'ın aynı anda yükselmediği mantığı kurun, ya da\n// 2) ortamı kısıtlayın:\nrequires: !(start && abort)",
        )
        .with_note(
            "Karşı örnek .vcd dosyası build/formal/ altına, .sby dosyasının yanına yazılır. 'gtkwave' ya da 'surfer' ile açın. BMC yalnızca --depth döngüye kadar arar; N derinlikte geçmek tam kanıt değildir — sınırsız tümevarım için --mode prove kullanın.",
        ),
        E5002 => Explanation::new(
            "Kontrat kanıtlanamadı",
            "--mode prove kipinde temel durum geçti ama tümevarım adımı başarısız oldu: kontrat doğru olabilir, ancak tümevarımsal değil (sby durumu UNKNOWN).",
            "k-tümevarım bir özelliği iki adımda kanıtlar. Temel durum reset'ten itibaren ilk --depth döngüyü denetler — karşı örnek bulmadı, bu yüzden bu E5001 değildir. Tümevarım adımı özelliğin HERHANGİ bir durumdan başlayan --depth ardışık döngüde tuttuğunu varsayar ve bir döngü sonra da tutup tutmadığını sorar. O keyfi durum tasarımın asla ulaşamayacağı bir durum olabilir; ör. hep birlikte ilerleyen ama birbirinden kopuk başlayan iki register. Çözücü böyle bir durum buldu, kanıt sonuçsuz kaldı. Çıkış kodu 7 (6 değil: hiçbir şey çürütülmedi; 3 değil: araç çökmedi).",
            "reg a : u8 = 0\nreg b : u8 = 0          // a ve b hep eşit\ninvariant: a <= 10      // ✗ E5002: tümevarım a != b durumundan başlayabilir",
            "invariant: a == b      // ✓ güçlendirici invariant: erişilemez başlangıç\ninvariant: a <= 10     //   durumlarını dışlar — artık tümevarımsal",
        )
        .with_note(
            "İki çare var: daha büyük bir --depth tümevarım adımına daha uzun geçmiş gösterir (kötü başlangıç durumu ihlale ancak çok döngü sonra dönüyorsa işe yarar); register'ları birbirine bağlayan ek bir invariant erişilemez başlangıç durumlarını ortadan kaldırır. Tümevarım izi build/formal/<görev>_induct.vcd dosyasına kopyalanır; ilk döngüleri çözücünün seçtiği erişilemez durumu gösterir.",
        ),
        E5004 => Explanation::new(
            "Kontrat ifadesi Bool değil",
            "requires/ensures/invariant/cover/assert/assume koşulları Bool tipinde olmalıdır.",
            "Bir kontrat ya sağlanan ya sağlanmayan bir özelliği bildirir; bu anlamı yalnız Bool tipinde bir ifade taşır. 'speed + 1' gibi sayısal bir ifadenin doğruluk değeri yoktur — derleyici onu bir iddiaya, varsayıma ya da kapsam hedefine çeviremez.",
            "module M {\n    in speed : u8\n    requires: speed + 1     // ✗ E5004: tip u9, bool değil\n}",
            "module M {\n    in speed : u8\n    requires: speed <= 2    // ✓ karşılaştırma bool üretir\n}",
        ),
        E5005 => Explanation::new(
            "Saat portu olmayan modüldeki kontrat doğrulanamaz",
            "'volt verify' kontratları bir saat kenarında denetler; saat portu olmayan modül onlara kenar vermez, kontratları da tek söz söylenmeden düşerdi.",
            "Volt'un ürettiği her formal denetim modülün ilk saat portunun kenarında, reset'iyle korunarak örneklenir. Salt kombinasyonel modülün böyle bir kenarı yoktur. Kontratları formal koşudan sessizce kayboluyordu ve 'volt verify' yine başarı bildiriyordu; düşen kontrat artık koşuyu durdurur.\n\nSaatsiz modül saatli bir modülün içinde örneklendiğinde de aynısı geçerlidir: 'requires'ı üst modülün yükümlülüğü olurdu ama denetlenecek bir kenar yoktur.",
            "module Comb {\n    in  a : u8\n    out b : u8\n    requires: a < 10      // ✗ E5005: Comb'un saat portu yok\n    b = a + 1\n}",
            "module Comb {\n    in  clk : clock\n    in  a   : u8\n    out b   : u8\n    requires: a < 10      // ✓ clk kenarında denetlenir\n    b = a + 1\n}",
        )
        .with_note(
            "Ya modüle bir saat portu verin ya da özelliği onu örnekleyen saatli modülde yazın. 'volt build' ve 'volt test' etkilenmez.",
        ),
        E5006 => Explanation::new(
            "Doğrulanacak bir şey yok",
            "Bu koşuda hiçbir özellik denetlenmiyor: iddia yok ve her 'requires'/'assume' kontratı yalnızca varsayılıyor.",
            "Hiçbir şey denetlemeyen formal koşu kendiliğinden geçer; 'kanıtlandı' demek yanlış bir iddia olurdu. 'volt verify' bu yüzden her görevin gerçekten denetlediği özellikleri sayar — görevin tepe modülünün 'invariant', 'ensures', 'assert' ve 'cover'ları ile altındaki her örneğin, üst modülün yükümlülüğü olan 'requires'/'assume' kontratları. Tepe modülün 'requires'ı ortam hakkında bir varsayımdır; raporlanır ama denetlenen bir özellik değildir.",
            "module Top {\n    in  clk : clock\n    in  x   : u8\n    out y   : u8\n    requires: x < 10      // ✗ E5006: yalnız varsayım, denetlenen yok\n    y = x\n}",
            "module Top {\n    in  clk : clock\n    in  x   : u8\n    out y   : u8\n    requires: x < 10\n    ensures:  y < 10      // ✓ denetlenen bir özellik\n    y = x\n}",
        )
        .with_note(
            "Çıkış kodu her hata gibi 1'dir: hiçbir şey doğrulamayan koşu başarı değildir.",
        ),
        E5010 => Explanation::new(
            "Zamanlama hizasızlığı",
            "@strict_timing modülünde boru hattı gecikmeleri farklı değerler doğrudan birleştirilemez.",
            "Boru hatlı bir tasarımda her sinyal, hatta belirli sayıda çevrim önce girmiş bir öğeye (bir komut, bir örnek) aittir — bu onun gecikmesidir (L1). 2 çevrim yaşındaki bir değeri 1 çevrim yaşındakiyle birleştirmek iki farklı öğeyi birleştirir; çoğunlukla eksik bir aşama register'ı ya da yanlış aşamadan yönlendirme demektir. @strict_timing modülünde derleyici her port (0), register (kaynak gecikmesi + 1) ve let (operand birleşimi) için bir gecikme izler ve operandları uyuşmayan işleci reddeder. Bir register, let, wire ya da çıkış portundaki Delayed<T, N> bildirimi bu yaş hakkında bir sözdür: derleyici değerin gecikmesini tam biliyorsa N onunla aynı olmalıdır, değilse bu hata bildirimde verilir.\n\nÇözüm, genç değer için gerçek bir aşama register'ıdır: 'reg a_d2 : Delayed<u32, 2> = 0', 'on' bloğunda 'a_d2 <= a' ile yüklenir ve 'a' yerine kullanılır. Bedeli, aradaki her çevrim için değerin genişliğinde bir register'dır.\n\nKarışım bilinçliyse (yönlendirme, bypass) sonucun gecikmesini bildirin: 'let fwd : Delayed<u32, 2> = ...'. Volt bundan sonra içindeki karışımı denetlemez. 'delay<K>(x)' bir aşama register'ı değildir: x'in çıkarılan gecikmesinden K çevrim yaşlı olduğunu söyleyen bir iddiadır, donanım eklemez ve Volt onu denetlemez. Yalnız x gerçekten zaten o kadar yaşlıysa doğrudur, örneğin x o K çevrim boyunca değişmiyorsa. Sabitler ve literaller muaftır: zamanlama taşımazlar.",
            "@strict_timing\nmodule P {\n    in  clk : clock\n    in  x   : u32\n    out sum : u32\n    reg a : Delayed<u32, 1> = 0\n    reg b : Delayed<u32, 2> = 0\n    on clk { a <= x  b <= a }\n    sum = a + b          // ✗ E5010: a 1 çevrim, b 2 çevrim yaşında\n}",
            "@strict_timing\nmodule P {\n    in  clk : clock\n    in  x   : u32\n    out sum : u32\n    reg a    : Delayed<u32, 1> = 0\n    reg b    : Delayed<u32, 2> = 0\n    reg a_d2 : Delayed<u32, 2> = 0   // aşama register'ı: bir çevrim sonraki a\n    on clk { a <= x  b <= a  a_d2 <= a }\n    sum = a_d2 + b       // ✓ iki değer de 2 çevrim yaşında\n}",
        ),
        E5011 => Explanation::new(
            "Geçersiz pipeline yapısı",
            "Aşama sayısı pipeline(N) ile eşleşmeli, aşama adları benzersiz olmalı, tam bir saat portu bulunmalı.",
            "pipeline(N) borunun derinliğini baştan bildirir; derleyici tüm aşama register'larını, stall ve flush muhafızlarını bundan türetir. N ile 'stage' bloklarının sayısının uyuşmaması, yinelenen aşama adı ya da belirsiz saat, üretilecek yapıyı tanımsız bırakır — bu yüzden sorun ileride kafa karıştıran bir hataya dönüşmeden burada reddedilir.",
            "pipeline(5) P {\n    in clk : clock\n    stage F { }\n    stage D { }      // ✗ E5011: 2 aşama var, 5 bildirildi\n}",
            "pipeline(2) P {\n    in clk : clock\n    stage F { }\n    stage D { }      // ✓ derinlik eşleşiyor\n}",
        ),
        E5012 => Explanation::new(
            "Geçersiz aşama referansı",
            "stage(X).y bilinen bir aşamayı ve X aşamasında zaten var olan bir değeri adlandırmalı.",
            "stage(X).y, 'y' değerini X aşamasının gördüğü haliyle okur: kendi aşamasındaki canlı sinyal ya da sonraki aşamaya taşıyan boru hattı register'ı. X bu pipeline'ın aşaması değilse (bilinmeyen ad, ya da stage(+9) gibi son aşamayı aşan göreli biçim), 'y' aşama-yerel bir değer değilse ya da X, 'y'yi tanımlayan aşamadan önceyse referans geçersizdir — değer o noktada henüz yoktur. Göreli biçimler (stage(+k)/stage(-k)) bulunulan aşamaya bağlıdır; yalnız aşama gövdesinde anlamlıdır.",
            "pipeline(2) P {\n    in clk : clock\n    stage F { let a : u32 = 1 }\n    stage D { let b : u32 = stage(+9).a }   // ✗ E5012: son aşamayı aşıyor\n}",
            "pipeline(2) P {\n    in clk : clock\n    stage F { let a : u32 = 1 }\n    stage D { let b : u32 = stage(-1).a }   // ✓ önceki aşama\n}",
        ),
        E5013 => Explanation::new(
            "Geçersiz stall/flush deyimi",
            "Stall kümesi boru hattının bitişik bir öneki olmalı; aşama listeleri gerçek aşamaları adlandırmalı.",
            "Bir aşamayı durdurmak, ondan önceki her aşamanın da durmasını gerektirir — aksi halde tutulan aşama, arkasından ilerlemeye devam eden aşama tarafından ezilir. Derleyici bu yüzden durdurulan kümenin ilk aşamadan başlayıp bitişik olmasını ister. Listesiz 'stall when koşul' biçimi bu öneki yazıldığı aşamadan çıkarır; modül seviyesinde çıpası olmadığından aşama listesi zorunludur. Flush listesi serbest biçimlidir ama bu pipeline'ın aşamalarını adlandırmalıdır.",
            "pipeline(3) P {\n    in clk : clock\n    stage F { }\n    stage D { }\n    stage X { }\n    stall D when hazard      // ✗ E5013: F'siz D önek değil\n}",
            "pipeline(3) P {\n    in clk : clock\n    stage F { }\n    stage D { }\n    stage X { }\n    stall F, D when hazard   // ✓ bitişik önek\n}",
        ),
        E5014 => Explanation::new(
            "Boru hattında taşınan değere açık skaler tip gerekli",
            "Aşama sınırını geçen aşama-yerel let, bool, uN, iN veya bits<K> ile anotasyonlanmalı.",
            "Bir aşamada tanımlanan değer sonraki bir aşamada okunduğunda derleyici, geçilen her sınır için bir register ve stall/flush için sıfır değerli bir bubble üretir. İkisi de somut tipe muhtaçtır: register bildirimi tipten yazılır, bubble tipin sıfırıdır (false ya da 0). Bu, 'reg tipi açık yazılmalı' kuralının (E2012) pipeline karşılığıdır. Yalnız kendi aşamasında tüketilen değerler anotasyonsuz kalabilir.",
            "pipeline(2) P {\n    in clk : clock\n    in x : u32\n    stage F { let a = x + 1 }\n    stage D { let b : u32 = a }   // ✗ E5014: 'a' sınırı geçiyor, tipi yok\n}",
            "pipeline(2) P {\n    in clk : clock\n    in x : u32\n    stage F { let a : u32 = x + 1 }\n    stage D { let b : u32 = a }   // ✓",
        ),
        E5015 => Explanation::new(
            "Aşama referansları üzerinden kombinasyonel çevrim",
            "Canlı değerlere yapılan stage(...) okumaları bağımlılık çevrimi oluşturmamalı.",
            "Bir değerin kendi tanım aşamasındaki stage(X).y okuması register değil düz bir teldir. İki böyle tel birbirine bağımlıysa — F aşamasındaki a, stage(D).b'yi okurken D aşamasındaki b, stage(F).a'yı okuyorsa — üretilen netlist kombinasyonel döngü içerir. Derleyici taşınan let'leri bağımlılığa göre sıralar ve her çevrimi reddeder. Döngüyü, bir yönü boru hattı register'ından geçirerek (değeri sonraki aşamadan referans ederek) ya da bir tarafı yerel yeniden hesaplayarak kırın.",
            "stage F { let a : u32 = stage(+1).b }\nstage D { let b : u32 = stage(-1).a }   // ✗ E5015: a → b → a",
            "stage F { let a : u32 = pc }\nstage D { let b : u32 = a + 4 }          // ✓ çevrimsiz",
        ),
        E5016 => Explanation::new(
            "Aşama-yerel değer adı benzersiz değil",
            "Pipeline içindeki her aşama-yerel let farklı bir ad taşımalı.",
            "Aşamalar arası referanslar adla yapılır (sonraki aşamadaki 'a', 'a'nın boru hattı kopyası demektir) ve üretilen register'lar <aşama>_<ad>_r diye adlandırılır. İki aşama da 'a' tanımlasaydı hem referans hem üretilen SystemVerilog belirsizleşirdi. Pipeline içinde gölgeleme yoktur; farklı adlar seçin — üretilen koddaki aşama öneki okunabilirliği korur.",
            "stage F { let v : u32 = 1 }\nstage D { let v : u32 = 2 }   // ✗ E5016: 'v' iki kez tanımlı",
            "stage F { let f_v : u32 = 1 }\nstage D { let d_v : u32 = 2 }  // ✓",
        ),

        E5017 => Explanation::new(
            "prev() kontrat dışında ya da geçersiz argümanla kullanıldı",
            "prev() yerleşiği RTL'de (let, atama, on/comb bloğu) geçiyor ya da argümanları (sinyal) / (sinyal, pozitif literal) biçiminde değil.",
            "prev(x) x'in bir önceki döngüdeki, prev(x, N) N döngü önceki değeridir; yalnız ardışık kontratlar (requires/ensures/invariant/cover/assert/assume) için vardır ve SVA'da $past(x)'e, Yosys akışında yardımcı register zincirine indirgenir. Donanımın örtük geçmişi yoktur: RTL'de geçmiş değer açık bir register olmalıdır ki saati, reset'i ve genişliği görünsün.",
            "module M {\n    in  clk : clock\n    in  x : u8\n    out y : u8\n    y = prev(x)              // ✗ E5017: RTL bağlamı\n}",
            "module M {\n    in  clk : clock\n    in  x : u8\n    out y : u8\n    reg x_r : u8 = 0\n    on clk { x_r <= x }\n    y = x_r                  // ✓ açık register\n    invariant: prev(x) == x_r   // ✓ prev() kontrat içinde\n}",
        ),

        // ─── Bütçe ve zamanlama kontratları ───
        E6001 => Explanation::new(
            "Kaynak bütçesi aşıldı",
            "Modül, @budget'in izin verdiğinden fazla kaynak (LUT, register, BRAM) kullanıyor.",
            "Bütçeler sözleşmedir: ekibin çipi bölüştürmesini ve büyümeyi son yerleştirme aşamasında değil derleme zamanında, erken yakalamasını sağlar. Aşım meşruysa bütçeyi bilinçli olarak, gözden geçirilen tek yerde yükseltin — anotasyonu silmeyin.",
            "@budget(regs = 100)\nmodule M { /* 140 register istiyor */ }   // ✗ E6001",
            "@budget(regs = 150)     // ✓ bilinçli yükseltildi\nmodule M { /* ... */ }",
        ),
        E6003 => Explanation::new(
            "@false_path kanıtlanamadı",
            "Nitelik bu yolun asla veri taşımadığını iddia ediyor, ama analiz yolun gerçekten var olduğunu buldu.",
            "@false_path, zamanlama analizine bir yolu yok saymasını söyler; yol gerçekse, yok saymak silisyumdaki gerçek bir zamanlama ihlalini gizler. Volt niteliği ancak yolun erişilmez olduğunu kanıtlayabildiğinde kabul eder — aksi halde mantığı düzeltin ya da iddiayı kaldırın.",
            "@false_path(from = a, to = y)\ny = if sel { a } else { b }     // ✗ E6003: a, y'ye ulaşıyor",
            "// Ya yolu gerçekten erişilmez yapın, ya da\ny = b                            // ✓ iddia artık kanıtlanabilir",
        ),
        E6004 => Explanation::new(
            "@multicycle pipeline derinliğiyle uyuşmuyor",
            "Bildirilen çok-çevrim sayısı, yoldaki gerçek register kademesi sayısından farklı.",
            "@multicycle(N), verinin yolu N çevrimde kat edeceği sözüyle zamanlamayı gevşetir. Gerçek pipeline daha sığsa gevşetilmiş denetim bir ihlali gizler; daha derinse kısıt boşa gider. Bildirim yapıyla uyuşmalıdır.",
            "@multicycle(2)\n// yolda aslında 3 register kademesi var   // ✗ E6004",
            "@multicycle(3)          // ✓ pipeline ile uyumlu",
        ),

        // ─── Sürümleme ───
        E7001 => Explanation::new(
            "SemVer ihlali: kırıcı değişiklik ama MAJOR bump yok",
            "Kamusal arayüz uyumsuz biçimde değişti, ama paket sürümü yalnız MINOR veya PATCH arttı.",
            "Tüketiciler MAJOR sürüme sabitlenir; aynı MAJOR altında uyumsuz bir port veya tip değişikliği derlemelerini — daha kötüsü donanımlarını — sessizce bozar. Ya uyumluluğu geri getirin ya MAJOR sürümü artırın.",
            "// v1.2.0 → v1.3.0, 'ready' portu kaldırılırken\n// ✗ E7001",
            "// v1.2.0 → v2.0.0, kaldırma belgelenmiş\n// ✓",
        ),
        E7002 => Explanation::new(
            "abi_version değişmeden arayüz değişti",
            "Modülün kablo düzeyindeki arayüzü değişti ama abi_version aynı kaldı.",
            "abi_version, diğer ekiplerin netlist ve kısıt dosyalarının anahtarıdır. Portlarda, genişliklerde veya zamanlama kontratlarındaki her değişiklik onu artırmalıdır; böylece entegrasyonlar çalışma zamanında gizemli biçimde değil, entegrasyon anında gürültüyle kırılır.",
            "// port genişliği u8 → u16, abi_version hâlâ 3\n// ✗ E7002",
            "@abi_version(4)         // ✓ değişiklikle birlikte artırıldı",
        ),

        // ─── Simülasyon testleri (ADR-0033) ───
        E8501 => Explanation::new(
            "Test bloğunda bilinmeyen modül örnekleniyor",
            "'let dut = X { };' deyimi var olmayan bir modülü adlıyor.",
            "Bir test tek bir tasarımı (DUT) sürer. Modül ya aynı dosyada tanımlı olmalı ya da — X_test.volt adlı dosyalar için — otomatik ayrıştırılan kardeş X.volt dosyasında bulunmalıdır. En sık neden modül adındaki yazım hatasıdır.",
            "test \"t\" {\n    let dut = Countr { };   // ✗ E8501: 'Countr' diye modül yok\n}",
            "test \"t\" {\n    let dut = Counter { };  // ✓\n}",
        ),
        E8502 => Explanation::new(
            "Test bloğunda bilinmeyen port",
            "Başvurulan port, örneklenen modülde tanımlı değil.",
            "Test deyimleri yalnız modülün bildirilen portlarına dokunabilir; iç register'lar testbench'ten görünmez. Tam ad için modülün port listesine bakın.",
            "dut.enabel = true;      // ✗ E8502: 'enabel' diye port yok",
            "dut.enable = true;      // ✓",
        ),
        E8503 => Explanation::new(
            "Giriş olmayan porta yazma",
            "Testten yalnız 'in' portları sürülebilir; saat portlarını simülatörün kendisi sürer.",
            "Çıkışları tasarım üretir — testbench'ten yazmak sürücü çakışması yaratırdı. Saati step() kendisi çevirir, örtük reset hattını da reset() yönetir; ikisine de doğrudan atama yapılamaz.",
            "dut.count = 3;          // ✗ E8503: 'count' bir çıkış",
            "step(3);                // ✓ count'u tasarım üretsin",
        ),
        E8504 => Explanation::new(
            "Çıkış olmayan porttan okuma",
            "Assert'ler ve okumalar yalnız 'out' portlarını gözleyebilir.",
            "Testbench tasarımı çıkışları üzerinden gözler. Bir girişi geri okumak yalnız testin kendi yazdığı değeri yansıtır; tasarım hakkında hiçbir şey doğrulamaz.",
            "assert_eq(dut.enable, 1);   // ✗ E8504: 'enable' bir giriş",
            "assert_eq(dut.count, 1);    // ✓",
        ),
        E8505 => Explanation::new(
            "Geçersiz test yerleşiği çağrısı",
            "Çağrı hiçbir test yerleşiğiyle eşleşmiyor ya da argümanları hatalı.",
            "Test gövdesi tam altı yerleşik tanır: tamsayı n >= 1 ile step(n), argümansız reset(), assert_eq(a, b), assert_ne(a, b), assert_true(a) ve assert_false(a). Bunların dışındaki her şey — bilinmeyen ad, yanlış argüman sayısı, step(0) — derleme anında reddedilir.",
            "step();                 // ✗ E8505: step çevrim sayısı ister",
            "step(1);                // ✓",
        ),
        E8506 => Explanation::new(
            "Test bloğunda tanımsız ya da yinelenen örnek adı",
            "Bir örnek 'let' deyiminden önce kullanılıyor ya da aynı ad iki kez bağlanıyor.",
            "Her test, tasarımını herhangi bir kullanımdan önce tek bir 'let dut = Modul { };' satırıyla adlandırır. Aynı adı yeniden bağlamak sonraki deyimleri belirsizleştirirdi.",
            "test \"t\" {\n    dut.enable = true;      // ✗ E8506: 'dut' henüz tanımsız\n}",
            "test \"t\" {\n    let dut = Counter { };\n    dut.enable = true;      // ✓\n}",
        ),
        E8507 => Explanation::new(
            "Test veri dosyası bulunamadı ya da proje dışında",
            "read_hex() var olmayan bir dosyayı ya da proje dizininden çıkan bir yolu gösteriyor.",
            "Test veri yolları test dosyasına göre çözülür ve bir test yalnız kendi projesindeki dosyaları okuyabilir (en yakın Volt.toml'un dizini; yoksa test dosyasının kendi dizini). Dışarı uzanan bir test — mutlak yol ya da proje kökünü aşan '..' — sonucu koştuğu makineye bağımlı kılar ve indirilen bir testin keyfi dosya okumasına izin verirdi.",
            "test \"t\" {\n    let dut = Soc { };\n    let rom = read_hex(\"../../secrets.hex\");   // ✗ E8507: projeden çıkıyor\n}",
            "test \"t\" {\n    let dut = Soc { };\n    let rom = read_hex(\"sw/hello.hex\");        // ✓ test dosyasına göre göreli\n}",
        ),
        E8508 => Explanation::new(
            "Bozuk hex veri dosyası",
            "read_hex()'e verilen dosya geçerli bir $readmemh metni değil.",
            "read_hex() Verilog $readmemh biçimini kabul eder: boşlukla ayrılmış onaltılık kelimeler, '_' ayırıcıları, '//' ve '/* */' yorumları ve yazma konumunu (eleman cinsinden) taşıyan '@adres'. 64 bitten geniş kelimeler, x/z basamakları, boş dosya ve 1M elemanı aşan adresler reddedilir; çünkü test betiği düz 64 bit değerlerle çalışır.",
            "// data.hex\n0000_0013\n0000_00G3        // ✗ E8508: 'G' onaltılık basamak değil",
            "// data.hex\n@0\n0000_0013 0000_0093   // ✓\n/* boşluk */ @8\nDEADBEEF",
        ),
        E8509 => Explanation::new(
            "load() hedefi bir bellek dizisi değil",
            "load()'un ilk argümanı test edilen tasarımın bir dizi yazmacını göstermelidir.",
            "load(dut.mem, veri) test verisini simüle edilen tasarımın belleğine doğrudan yazar; bu yüzden hedef dizi tipli bir 'reg' olmalıdır — testin modülünde (dut.mem) ya da bir alt örnekte (dut.cpu.mem). Portlar, wire'lar, skalar yazmaçlar ve bilinmeyen adlar yüklenemez. 64 bitten geniş elemanlar desteklenmez.",
            "test \"t\" {\n    let dut = Soc { };\n    let rom = [0x13, 0x93];\n    load(dut.halted, rom);      // ✗ E8509: 'halted' bir port\n}",
            "test \"t\" {\n    let dut = Soc { };\n    let rom = [0x13, 0x93];\n    load(dut.imem, rom);        // ✓ reg imem : [u32; 128]\n}",
        ),
        E8510 => Explanation::new(
            "load() kaynağı hedef diziye sığmıyor",
            "Veri hedef bellekten uzun ya da bir değer bir elemanın taşıyabileceğinden fazla bit istiyor.",
            "load() 0. elemanı 0. elemana kopyalar ve daha uzun hedefin kalanına dokunmaz — $readmemh gibi. Bellekten uzun veri ya da eleman genişliğine sığmayan kelime simülasyonda sessizce kırpılırdı ve çalıştığını sandığınız program bellekteki olmazdı. Bellek boyutu düz bir sayı değilse aynı denetim simülasyon anında yapılır ve testi düşürür.",
            "test \"t\" {\n    let dut = Soc { };             // reg imem : [u32; 2]\n    let rom = [1, 2, 3];\n    load(dut.imem, rom);           // ✗ E8510: 2'lik diziye 3 eleman\n}",
            "test \"t\" {\n    let dut = Soc { };             // reg imem : [u32; 4]\n    let rom = [1, 2, 3];\n    load(dut.imem, rom);           // ✓ imem[3] değerini korur\n}",
        ),
        E8511 => Explanation::new(
            "Test ifadesinde tip uyuşmazlığı",
            "Sayı beklenen yerde dizi ya da dizi beklenen yerde sayı kullanılmış.",
            "Test değerleri ya 64 bit sayıdır ya da bunların dizisidir. Portlar, step(), assert'ler, operatörler ve döngü sınırları sayı alır; indeksleme, len() ve load() kaynağı dizi alır. Dizi literalleri yalnız sabit sayı tutar ve boş olamaz; read_hex() string literali alır ve önce 'let' ile bağlanmalıdır.",
            "test \"t\" {\n    let dut = Sbox { };\n    let expected = [0x63, 0x7c];\n    assert_eq(dut.q, expected);      // ✗ E8511: sayı değil dizi\n}",
            "test \"t\" {\n    let dut = Sbox { };\n    let expected = [0x63, 0x7c];\n    assert_eq(dut.q, expected[0]);   // ✓\n}",
        ),
        E8512 => Explanation::new(
            "Değer port genişliğine sığmıyor",
            "Test, bir porta tipinin tutamayacağı bir sabit yazıyor ya da portu böyle bir sabitle karşılaştırıyor.",
            "Testbench porta düz bir C++ tamsayısı verir ve simülatör onu maskelemez: u3 porta 8 yazmak modelde başıboş bir bit bırakır; simülasyon donanımın asla bulunamayacağı bir durumu yürütür — tablo yanlış elemanı okur, karşılaştırma yanlış dala girer, hem de sessizce. Sabitler derleme zamanında denetlenir — literal, literallerden oluşan ifade, böyle bir değere bağlanmış 'let' (let n = 8; dut.addr = n) ve literal üst düzey const; test dilinde yeniden atama olmadığından sabit 'let' sabit kalır. Yalnız koşuda bilinen değer (port okuması, döngü sayacı, dizi elemanı) test koşarken denetlenir ve testi port, değer ve döngü yinelemesiyle düşürür. İşaretli port bit desenlerini (i8: 0..255) ve 0 - n biçiminde yazılmış negatif sayıları (-128'e kadar) kabul eder. Portlar hep bit deseni olarak okunur; bu yüzden portun en büyük değerini aşan bir sabitle karşılaştırma hiç eşleşemez.",
            "test \"t\" {\n    let dut = Table { };      // in addr : u3\n    dut.addr = 8;             // ✗ E8512: u3 0..7 tutar\n}",
            "test \"t\" {\n    let dut = Table { };      // in addr : u3\n    for i in 0..8 {\n        dut.addr = i;         // ✓ 0..7\n        step(1);\n    }\n}",
        ),
        E8513 => Explanation::new(
            "Üst modül portu Verilator model arayüzüyle çakışıyor",
            "'volt test' ya da 'volt run' ile simüle edilen modülün bir portu, Verilator'ın onun için ürettiği C++ sınıfının bir üyesiyle aynı adı taşıyor.",
            "Verilator üst modülü V<Üst> adlı bir C++ sınıfına çevirir; portlar bu sınıfın veri üyeleridir ve kendi arayüzünün yanında durur: eval(), final(), trace(), name(), contextp(), rootp ve birkaç tane daha. Bu adlardan birini taşıyan port derlenmeyen bir sınıf üretir ve Verilator onu yeniden adlandırmaz (yalnız 'char' gibi C++ anahtar sözcüklerini '__SYM__char' yapar; Volt'un test düzeneği buna uyar). SystemVerilog'un kendisi geçerlidir; 'volt check' ve 'volt build' modülü kabul eder, yalnız bu modül üst modül olarak simüle edilemez. Portu yeniden adlandırın ya da modülü örnekleyen bir sarmalayıcıyı simüle edin.",
            "module Probe {\n    in  clk  : clock\n    out name : u8            // ✗ 'volt test'te E8513: VProbe::name()\n}",
            "module Probe {\n    in  clk     : clock\n    out name_id : u8         // ✓\n}",
        ),

        // ─── Release disiplini ───
        E9001 => Explanation::new(
            "todo! ile release build yapılamaz",
            "Release modunda derlenirken hâlâ bir todo! yer tutucusu var.",
            "todo! bilerek bitmemiş mantığı işaretler — simülasyonda tuzak kurar, ama release netlist'inde gerçek ve tanımsız donanıma dönüşürdü. Release build, her todo! gerçeklenene ya da özellik gerçekten kesilene kadar ilerlemeyi reddeder.",
            "on clk {\n    r <= todo!(\"CRC\")   // ✗ E9001 (--release'te)\n}",
            "on clk {\n    r <= crc8(data)     // ✓ gerçeklendi\n}",
        ),
        E9002 => Explanation::new(
            "Determinizm ihlali",
            "Build, çalıştırmalar arasında değişen bir şeye (zaman, rastgelelik, ortam) bağlı.",
            "Aynı kaynak her zaman bit-özdeş çıktı üretmelidir — donanım incelemelerini, önbelleklemeyi ve sign-off'u güvenilir kılan budur. Zaman damgaları, rastgele tohumlar ve ortam okumaları tekrarlanabilirliği bozar; build yolunda reddedilir.",
            "const SEED : u32 = now();   // ✗ E9002: her build'de farklı",
            "const SEED : u32 = 0xC0FFEE;    // ✓ sabit ve incelenebilir",
        ),

        E9003 => Explanation::new(
            "Sürücü dosyası ile RTL arasında register haritası ayrışması",
            "Bir sürücü dosyası (.h, .rs ya da regmap .json), donanımda olmayan register offset'leri, maskeleri, erişim hakları ya da reset değerleri vaat ediyor.",
            "Firmware ile RTL çoğu zaman ayrı depolarda yaşar. İkisini tek @mmio haritasından üretmek bir offset'in iki kez yazılmasını önler; ama register haritasının gerçekten bozulduğu üç yola karşı korumaz: sürücüyle SystemVerilog'u ayrıştıran bir üretici hatası, RTL ilerledikten sonra firmware ağacında kalan bayat başlık ve üretilmiş dosyada elle yapılan düzenleme. Hiçbiri derlemeyi kırmaz: firmware derlenir, bitstream derlenir, ilk belirti kartta yanlış register'a giden bir yazmadır.

'volt check-regmap <tasarim.volt> --against <dosya>' dosyayı bir sürücünün verdiği sözlere (taban, register adı/offset/erişim/maske/reset, alan adı/konum/maske/davranış) indirger ve tasarımın haritasıyla karşılaştırır; yorum, boşluk ve bildirim sırası söz değildir, bu yüzden asla ayrışma sayılmaz. Üretilen her dosya '// regmap-hash:' taşır — dosyanın içeriğinden yeniden hesaplanan hash tasarımınkine eşitse ayrıntılı karşılaştırma atlanır. Aynı Volt sürümünün ürettiği dosyada erişimci kodu da belirteç belirteç karşılaştırılır; fonksiyon gövdesindeki el düzenlemesi böyle yakalanır. 'volt build --emit=c --check-regmap' aynı karşılaştırmayı yeni üretilen sürücüler ile SystemVerilog adres çözümlemesi arasında yapar.",
            "$ volt check-regmap gpio.volt --against firmware/gpio.h\nerror[E9003]: firmware/gpio.h içinde register haritası ayrışması\n  = GPIO_CONTROL offset: dosya 0x0C, RTL 0x10\n  = dosyada eksik: GPIO_IRQ_STATUS (0x14)",
            "$ volt build --emit=c --target-dir firmware/generated gpio.volt\n$ volt check-regmap gpio.volt --against firmware/generated/sw/gpio.h   // ✓ çıkış 0",
        )
        .with_note(
            "Not satırları hangi değerin hangi tarafta olduğunu söyler ('dosya' = denetlenen dosya, 'RTL' = tasarım). Neden satırı beyan edilen regmap-hash'e bakar: tasarımınkine eşitse dosya üretildikten sonra düzenlenmiştir; dosyanın kendi içeriğine eşitse dosya bayattır. CI'da '--format json' kullanın; ayrışmada çıkış kodu 1'dir.",
        ),
        E9004 => Explanation::new(
            "Volt'un üretmediği bir register haritası dosyası",
            "--against ile verilen dosya Volt'un ürettiği bir sürücü ya da regmap değil; karşılaştırılamaz.",
            "check-regmap yalnız Volt'un yazdığı biçimleri okur: --emit=c'nin .h'si, --emit=rust'ın .rs'si ve --emit=regmap'in .json'u; her biri '// Generated by Volt' ve '// regmap-hash:' ile imzalıdır (JSON'da regmap_hash anahtarı). Elle yazılmış bir başlığın sabit bir biçimi yoktur — hangi makronun offset olduğunu tahmin etmek gerçek bir uyumsuzluğu sessizliğe çevirirdi; bu yüzden böyle bir dosya açıkça reddedilir. İmzadan önce üretilmiş dosyalar tanınır ve ayrıca bildirilir: bir kez yeniden üretin.",
            "$ volt check-regmap gpio.volt --against legacy/gpio_regs.h\nerror[E9004]: legacy/gpio_regs.h Volt'un ürettiği bir register haritası değil",
            "$ volt build --emit=c gpio.volt          // yeniden üret, build/sw/gpio.h'yi kopyala\n$ volt check-regmap gpio.volt --against build/sw/gpio.h   // ✓",
        ),

        // ─── Uyarılar ───
        W0010 => Explanation::new(
            "Belirsiz operatör önceliği",
            "Bu ifade, göreli önceliği kolayca yanlış okunan operatörleri karıştırıyor.",
            "Önceliği derleyici bilir; ama sonraki okuyucu bilmeyebilir — öncelik hataları kod 'doğru göründüğü' için incelemeden sağ çıkar. Volt, bilinen tuzaklı birleşimlerde (kaydırma+aritmetik, bit işlemi+karşılaştırma) parantez ister.",
            "y = a & b == c          // ⚠ W0010: '==' '&'den önce bağlanır",
            "y = a & (b == c)        // ✓ niyet görünür",
        ),
        W0020 => Explanation::new(
            "Bilinmeyen nitelik",
            "Bu isimde bir nitelik (attribute) yok; yok sayılıyor.",
            "Nitelikler gerçek anlam taşır (zamanlama, bütçe, retention). Yanlış yazılmış nitelik sessizce hiçbir şey yapmaz — @false_path gibi bir şeyde bu, var sandığınız ama olmayan bir kısıt demektir. Yazımı nitelik listesiyle karşılaştırın.",
            "@multicyle(2)           // ⚠ W0020: yazım hatası, yok sayıldı\nreg r : u8 = 0",
            "@multicycle(2)          // ✓\nreg r : u8 = 0",
        ),
        W0021 => Explanation::new(
            "Nitelik ayrıştırılıyor ama henüz uygulanmıyor",
            "Nitelik sözdizimsel olarak geçerli, ama hiçbir derleyici geçidi okumuyor: ondan kısıt, denetim ya da çıktı üretilmiyor.",
            "Volt, kullanıcının yazdığını sessizce yok saymayı yasaklar. @budget, @version, @abi_version, @dft, @debug_visible, @debug_trace, @synthesis_target ve @domain gramerde (bu yüzden W0020 değil), ama bugün hiçbiri uygulanmıyor — @budget hiçbir şeyi denetlemez, @version hiçbir şeyi karşılaştırmaz. Bu uyarı olmasa var olmayan bir denetimin var olduğuna inanırdınız; boşluk ancak üretici aracında ya da silisyumda ortaya çıkardı.

Niteliği, uygulanmaya başladığı gün çalışsın diye tutun ve boşluğu açıkça kabul edin: aynı öğede @allow(unenforced) o öğe için (portlar ve gövde dâhil) W0021'i susturur; Volt.toml [lint] unenforced_attributes = \"allow\" tüm paket için susturur. Tanının ikinci notu bu derleyici sürümünde hâlâ uygulanmayan nitelikleri tek tek listeler.",
            "@budget(lut = 5000)   // ⚠ W0021: kullanım denetimi yok
module VgaTiming { /* ... */ }",
            "@budget(lut = 5000) @allow(unenforced)   // ✓ kabul edildi
module VgaTiming { /* ... */ }

// ya da paket genelinde, Volt.toml içinde:
// [lint]
// unenforced_attributes = \"allow\"",
        )
        .with_note(
            "@timing, @false_path ve @multicycle uygulanır: 'volt build --emit=sdc' (ya da xdc) onları build/constraints/<Modül>.sdc içinde create_clock, set_max_delay, set_false_path ve set_multicycle_path satırlarına çevirir; hatalı yazılmış olanı E0017'dir. Onlar için yazılmış bir @allow(unenforced) artık hiçbir şey yapmaz ve kaldırılabilir. @budget (E6001) ve sürüm denetimleri (E7001/E7002) henüz uygulanmıyor.",
        ),
        W0023 => Explanation::new(
            "Çok fazla tanı; kalanlar gizlendi",
            "Derleme raporlama sınırından (varsayılan 1000) fazla tanı üretti; yalnız ilkler gösteriliyor — hatalar uyarılardan önce, kaynak sırasında.",
            "Çok kez açılan bir şablondaki tek hata (açılmış 'for', çok argümanla örneklenen generic modül, bundle dizisi) kaç kopya olduğunu söyleyen bir notla tek tanıya katlanır; sınıra yalnız gerçekten FARKLI tanılar ulaşır. Binin üstünde listeyi kimse okumaz; sınır terminali, CI günlüklerini ve JSON tüketicilerini kullanılır tutar, bilinmeyen patlamalara karşı emniyet kemeridir. Hiçbir şey sessizce kaybolmaz: bu uyarı kaç tanının gizlendiğini söyler.",
            "$ volt check tasarim.volt\n...\nwarning[W0023]: çok fazla tanı: 1000 gösterildi, 64365 gizlendi",
            "$ volt check --max-diagnostics=0 tasarim.volt   // ✓ tümü, sınırsız\n$ volt check --max-diagnostics=50 tasarim.volt  // ✓ daha kısa liste",
        ),
        W0024 => Explanation::new(
            "Etkisiz nitelik",
            "Nitelik hiçbir şeye bağlanmıyor (bir kontratın, 'stage'in, 'use'un ya da kapanış '}'inin önünde) ya da hiçbir derleyici geçidinin okumadığı bir bildirime bağlı. Yok sayılır.",
            "Nitelik hemen ardından yazılan öğeye, porta, struct alanına ya da modül deyimine aittir (grammar-full.ebnf §2). Kontratlar, 'stage'/'stall'/'flush', 'use' ve 'package' nitelik almaz. Her nitelik belirli yerlerde okunur: @strict_timing ve @mmio modülde, @no_auto_contracts modülde ya da bir 'reg' bildiriminde, @no_protocol_check modülde ya da bir portta, @reg bir register haritası girdisinde, @offset ve @access yalnız @reg'in argümanı olarak. Başka bir yerde derleyici onu atardı; siz de olmayan bir ayarın yapıldığını sanırdınız.\n\nNiteliği yerine taşıyın ya da kaldırın. Bilinmeyen nitelik adı bunun yerine W0020, ayrıştırılan ama henüz hiçbir yerde uygulanmayan nitelik W0021 alır.",
            "module M {\n    @no_auto_contracts      // ✗ W0024: kontrat nitelik almaz\n    invariant: count < 10\n    @strict_timing in x : u8   // ✗ W0024: portta etkisi yok",
            "@no_auto_contracts @strict_timing   // ✓ modülde\nmodule M {\n    invariant: count < 10\n    in x : u8",
        ),
        W0025 => Explanation::new(
            "Volt.toml'da bilinmeyen anahtar ya da bölüm",
            "Volt.toml'da Volt'un okumadığı bir anahtar ya da bölüm var. Komut çıkış kodu 4 ile durur.",
            "Volt, Volt.toml'dan şu anahtarları okur: [package] içinde 'name', 'src' ve 'top'; [test] içinde 'paths'; [lint] içinde 'unenforced_attributes'; [ui] içinde 'lang'. Gerisi düşerdi; yanlış yazılmış bir anahtar ('src' yerine 'scr') varsayılanı söylemeden bırakır ve proje kastetmediğiniz bir dizinden derlenirdi. Kod W ile başlar ama tanı bir hatadır: Volt'un okuyamadığı her Volt.toml'da olduğu gibi komut hiçbir şey derlemeden durur (çıkış kodu 4). Tanı anahtarı adlandırır, o bölümde Volt'un okuduğu anahtarları sayar; bilinen bir anahtar bir iki harf uzaktaysa onu önerir.\n\nPaket yönetimi henüz yok: [dependencies] bölümü de bildirilir, çünkü içindeki hiçbir bağımlılık indirilmez ya da kullanılmaz. Bir projenin dosyaları arasında kodu 'use' ile paylaşın (bkz. volt explain E1011).",
            "[package]\nname = \"blinky\"\nscr  = \"rtl\"        # ✗ W0025: bilinmeyen anahtar 'scr'; 'src' mi demek istediniz?\n\n[dependencies]       # ✗ W0025: paket yönetimi henüz yok\nuart = \"1.0\"",
            "[package]\nname = \"blinky\"\nsrc  = \"rtl\"        # ✓",
        ),
        W0022 => Explanation::new(
            "Saat alanının frekansı yok; create_clock üretilmedi",
            "Kısıt dosyası istendi (--emit=sdc ya da xdc), ama bu saatin alanı 'frequency' bildirmiyor; create_clock satırı eksik.",
            "create_clock bir periyot ister. Onsuz zamanlama aracı o alandaki her yolu kısıtsız sayar: sentez hiçbir ihlal raporlamaz çünkü hiçbir şeyi denetlemez, tasarım her rapor yeşilken kartta düşer. Volt alanı @Ad anotasyonundan biliyor; eksik olan yalnız sayı. Uyarı alan başına (ya da anotasyonsuz saat portu başına) bir kez ve yalnız gerçekten kısıt dosyası üretilirken verilir — SDC istemeyen bir tasarımdan frekans istenmez.

Frekansı alanda bildirin ki alanı paylaşan her modül aynı biçimde kısıtlansın; modül üstünde @timing(clk = F) de boşluğu doldurur ama yalnız o modülde yaşar.

Aynı kod, alanının frekansı olan bir örnek saat çıkışını (bir PLL'in 'p.c0'ı) da adlandırır: örneği bildiren modülün kısıt dosyalarında create_clock almaz, çünkü Volt create_clock'u portlara yazar, bir örneğin pinine yazmaz. Onunla çalışan köprüler orada yine periyodunu alır; sürdüğü register'ları, saat portuna bağlandığı çocuğun dosyaları ya da pine sizin yazdığınız bir saat zamanlar.",
            "domain PixDomain {\n    clock = posedge,\n    reset = sync active_high,\n}                        // ⚠ W0022 --emit=sdc ile: pix_clk için periyot yok",
            "domain PixDomain {\n    clock = posedge,\n    reset = sync active_high,\n    frequency = 25_175.khz,   // ✓ create_clock -period 39.722\n}",
        )
        .with_note(
            "Frekansı olmayan saatler set_clock_groups dışında da kalır (tanımsız saatte get_clocks başarısız olur) ve üretilen false path'lerin -from [get_clocks ...] biçimine giremez; o kurallar register ve port adlarına düşer. Ondalık literal yok: 25.175 MHz 25_175.khz ya da 25175000 olarak yazılır.",
        ),
        W1001 => Explanation::new(
            "Kullanılmayan sinyal veya bağlama",
            "Bu isim bildirilmiş ama hiç okunmuyor.",
            "Ölü bildirimler birikir ve incelemelerde gerçek sinyalleri gizler. Değer bilerek kullanılmıyorsa (belgeleme, kısmi gerçekleme) ismin başına '_' koyup bunu açıkça belirtin; değilse silin.",
            "let scratch = a + b     // ⚠ W1001: hiç okunmuyor",
            "let _scratch = a + b    // ✓ açıkça kullanılmıyor (ya da silin)",
        ),
        W1002 => Explanation::new(
            "Gölgeleme",
            "İç kapsamdaki bir bildirim, zaten görünür olan bir ismi yeniden kullanıyor.",
            "İç isim, kapsamın kalanında dıştakini gizler — geçerlidir, ama özellikle uzun bloklarda 'değerim neden yanlış' karışıklığının sık kaynağıdır. İki değer gerçekten farklı şeylerse birini yeniden adlandırın.",
            "let limit = 8\nif en {\n    let limit = 4       // ⚠ W1002: dıştaki 'limit'i gizler\n}",
            "let limit = 8\nif en {\n    let fast_limit = 4  // ✓ ayrı isim\n}",
        ),
        W1003 => Explanation::new(
            "Yerleşik ismin gölgelenmesi",
            "Bu bildirim, yerleşik bir fonksiyon veya tipin adını yeniden kullanıyor.",
            "Bu satırdan sonra 'sync' (veya başka bir yerleşik) sizin yerel değerinizi ifade eder — kapsamdaki sonraki her yerleşik çağrısı sessizce yanlış şeye çözülür; sync() gibi CDC yardımcılarında bu tam olarak acıtan yerdir. Çakışmayan bir isim seçin.",
            "let sync = a & b        // ⚠ W1003: yerleşik sync()'i gizler",
            "let sync_mask = a & b   // ✓",
        ),
        W1004 => Explanation::new(
            "Yazılıp okunmayan register",
            "Bu register'a atama yapılıyor, ama değeri hiçbir yerde kullanılmıyor.",
            "Hiçbir şeyi beslemeyen flip-flop'lar ölü durumdur: alan ve güç harcarlar; genellikle tüketici mantık silinmiş veya yeniden adlandırılmış, üretici geride kalmıştır. Register'ı silin ya da onu okuması gereken mantığı yeniden bağlayın.",
            "reg dbg : u8 = 0\non clk { dbg <= data }  // ⚠ W1004: dbg'yi kimse okumuyor",
            "// Ya silin, ya gerçekten kullanın:\nresult = dbg            // ✓",
        ),
        W1005 => Explanation::new(
            "Kullanılmayan import",
            "Bu 'use' bildirimi hiç referans edilmeyen bir isim getiriyor.",
            "Bayat import'lar artık var olmayan bağımlılıkları ima eder ve başlığı tarayan okuyucuyu yavaşlatır. 'use'u kaldırın; bağımlılık yakında geri gelecekse bunu ölü bir import değil bir yorum söylesin.",
            "use fifo::AsyncFifo     // ⚠ W1005: hiç kullanılmıyor",
            "// (kaldırıldı)          // ✓",
        ),
        W1006 => Explanation::new(
            "Generic modül hiç örneklenmiyor; SystemVerilog üretilmez",
            "Bu dosyada generic modülü hiçbir şey örneklemiyor; modül şablon olarak kalır ve onun için SystemVerilog dosyası yazılmaz.",
            "Generic bir modül ancak somut argümanlarla örneklenince donanım olur: 'Fir<8> { ... }' 'Fir_8' modülünü üretir. Şablonun parametre değerleri yoktur, yazılacak bir şey yoktur; Volt henüz parametreli SystemVerilog modülü üretmiyor. Modülü kullanıldığı yerde örnekleyin ya da hiçbir şey ona ihtiyaç duymuyorsa silin. 'use' ile yüklenen bir dosyadaki şablon bu uyarıyı almaz.",
            "module Fir<const N: u32> {   // ⚠ W1006: hiç örneklenmiyor
    out y : u8
    y = N
}",
            "module Top {
    out z : u8
    let f = Fir<8> { }   // ✓ Fir_8 üretilir
    z = f.y
}",
        ),
        W2010 => Explanation::new(
            "Daraltıcı dönüşüm",
            "Bu 'as' dönüşümü üst bitleri düşürüyor — bilgi kaybı var.",
            "Dönüşüm açık olduğundan bu yalnız bir uyarıdır; ama düşen bitler gider: u16 → u8 yalnız alt baytı tutar. Değer hedef aralığı gerçekten aşabiliyorsa, davranış belgelensin diye bilinçli olarak maskeleyin veya doyurun (saturate). Hedefe sığmayan soneksiz literal ('0x1FF as bits<8>', '300 as u8') da aynı biçimde kesilir ve uyarı verir; sığan değeri yazın.",
            "in  big : u16\nsmall = big as u8       // ⚠ W2010: üst 8 bit düştü",
            "small = (big & 0xFF) as u8   // ✓ kesme açıkça yazıldı",
        ),
        W2011 => Explanation::new(
            "Kullanılmayan tip parametresi",
            "Generic parametre bildirilmiş ama hiçbir port, sinyal veya ifade kullanmıyor.",
            "Kullanılmayan parametre yine de her örneklemeyi değer vermeye zorlar; arayüzü boşuna genişletir. Kaldırın ya da yapılandırması beklenen mantığa bağlayın.",
            "module Fifo<DEPTH> {    // ⚠ W2011: DEPTH kullanılmıyor\n    in d : u8\n}",
            "module Fifo<DEPTH> {\n    wire mem : [u8; DEPTH]   // ✓ gerçekten kullanılıyor\n}",
        ),
        W2012 => Explanation::new(
            "Tip belirtilmedi, varsayılan kullanıldı",
            "Burada tip verilmedi; dilin varsayılanı uygulandı.",
            "Varsayılan hızlı taslakları kısa tutar; ama kalıcı kodda örtük genişlik bir inceleme tuzağıdır — okuyucu donanımı bilmek için varsayılanı bilmek zorundadır. Kod kalıcı olacaksa tipi yazın.",
            "const N = 8;            // ⚠ W2012: varsayılan tip kullanıldı",
            "const N : u32 = 8;      // ✓ açık",
        ),
        W2013 => Explanation::new(
            "Kaydırma miktarı genişliği aşıyor",
            "Değerin genişliği kadar veya daha fazla kaydırmak her biti dışarı kaydırır: sonuç 0'dır, işaretli değerin '>>'sinde ise her bit işaret bitidir.",
            "İfade geçerli ama sonucu artık kaydırılan bitlere bağlı değil. '<<' ile işaretsiz değerin ya da bits<N>'nin '>>'si her zaman 0 verir. İşaretli değerin (iN) '>>'si aritmetik kaydırmadır: boşalan bitler işaret bitiyle dolar; sonuç negatif olmayan değerde 0, negatif değerde -1'dir, '>> (N - 1)' ile aynı. İki durumda da bu neredeyse her zaman yanlış bir genişlik varsayımı ya da yanlış sabitten hesaplanmış bir kaydırma miktarıdır; iN değerin işaretini okumak için '>> (N - 1)' yazın.",
            "in  a : u8\nin  b : i8\ny = a << 8              // ⚠ W2013: sonuç her zaman 0\nz = b >> 8              // ⚠ W2013: 0 ya da -1 (b'nin işareti)",
            "y = a << 3              // ✓ (kaydırma < 8)\nz = b >> 7              // ✓ b'nin işareti, açıkça",
        ),
        W2014 => Explanation::new(
            "Erişilemez match kolu",
            "Bu 'match'in önceki bir kolu bu kolu zaten kapsıyor; bu kol hiç çalışmaz: önceki bir kol aynı varyantı ya da değeri adlandırıyor, ya da önceki bir '_' kolu her değeri yakalıyor.",
            "İlk eşleşen kol kazanır, match deyiminde de match ifadesinde de. Aynı varyant ya da değer için ikinci kol ölü donanımdır ve genellikle kopyala-yapıştır kaymasıdır (kol başka bir varyant için yazılmıştı). '_' kolundan sonraki kola da hiç ulaşılmaz, çünkü '_' önce eşleşir. Derleyici kolu üretilen SystemVerilog'dan çıkarır. İki gövdeyi birleştirin, kolun kastettiği varyantı ya da değeri yazın ya da kolu '_''nin önüne taşıyın.",
            "match s {\n    State::Idle => { a <= 1 }\n    State::Idle => { a <= 2 }   // ⚠ W2014: erişilemez\n    _ => { }\n}",
            "match s {\n    State::Idle => { a <= 1 }\n    State::Run  => { a <= 2 }   // ✓\n    _ => { }\n}",
        ),
        W2015 => Explanation::new(
            "Bölmenin işleneni bölmeden önce kesiliyor",
            "'/' ya da '%' işleminin bir işleneni, bölmenin yapıldığı genişlikten geniş bir aritmetik değer; üst bitleri bölmeden önce atılıyor.",
            "Toplam ve çarpım taşma bitini korur (iki u8'in 'a * b'si 16 bite kadar genişler), ama '/' ve '%' genişlemez: bölme iki işlenenin ortak genişliğinde, burada 8 bitte yapılır ve geniş işlenen önce ona kesilir. Öteki işlenen literalse bölme, sonucun girdiği yerin genişliğinde yapılır: u8'e yazılan '(a + b) / 2' 8 bitte bölünür. Bölüm, elle hesaplayacağınızdan farklı çıkabilir. Bu kural v0.2.0'da değişecek (issue #150); o zamana kadar Volt uyarır. Kastettiğiniz genişliği iki işlenende de 'as' ile yazın: uyarı kalkar ve değer kurala bağlı olmaz.",
            "out q : u8
q = a * b / c           // ⚠ W2015: 'a * b' 8 bite kesiliyor",
            "out q : u16
q = (a * b) as u16 / (c as u16)   // ✓ 16 bitte böler",
        ),
        W2016 => Explanation::new(
            "Aritmetik işlenen işlemden önce kesiliyor",
            "'+', '-' ya da '*' işleminin bir işleneni, işlemin yapıldığı genişlikten geniş bir aritmetik değer; üst bitleri işlemden önce atılıyor ve sonuç yanlış çıkabiliyor.",
            "Çarpım tam genişliğini korur (iki i32'nin 'a * b'si 64 bite kadar genişler), ama çevresindeki işlem iki işlenenin ortak genişliğinde ve kendi taşma bitiyle yapılır: 'a * b - a' 33 bitte hesaplanır ve çarpım önce 33 bite kesilir. a = b = 2^20 için sonuç 2^40 - 2^20 yerine -2^20 olur. Uyarı yalnız kesilen bitlerin okuduğunuz değere ulaşabildiği yerde verilir: bildirilmiş bir genişliğe atanan sonuç zaten o kadar bit tutar ve uyarı almaz. Bu kural v0.2.0'da değişecek (issue #266); o zamana kadar Volt uyarır. Ara sonucu genişliği açık yazılmış bir 'let'e alın: işlem o genişlikte yapılır, hiçbir şey kesilmez ve değer kurala bağlı olmaz. Aynı kural zincirin sonucunu da dar tutar, uyarı o zaman sonucun yerindedir (issue #824): iki u8'in 'a + b'si 9 bittir, ama '(a + b) + c' c ile 8 bitte buluşur ve 9 bitte kalır; 255 + 255 + 255, 253 olur. v0.2.0'dan başlayarak sonuç geniş işlenenden büyür ve 10 bittir. Bir zincir, bit yitiren en içteki işlemde tek uyarı alır. Genişliği açık 'let' burada da yeter: 'let v : u10 = a + b + c' 765'i tutar. İşlenen 64 bitten genişse (iki i64 ya da u64'ün çarpımı) henüz yeterince geniş bir tam sayı tipi yok ve v0.2.0'a kadar kesmeden kaçınmanın yolu yok; issue #266 bunu izliyor.",
            "in a : i32
in b : i32
p = a * b - a == -1048576   // ⚠ W2016: 'a * b' 33 bite kesiliyor
q = u + v + w + x           // ⚠ W2016: hepsi u8, q : u16; 'u + v + w' 9 bitte kalıyor",
            "let d : i64 = a * b - a    // ✓ 64 bitte hesaplanır
p = d == -1048576
let s : u10 = u + v + w    // ✓ 10 bitte hesaplanır
q = s + x",
        ),
        W2017 => Explanation::new(
            "Trit çarpımı kolu hedef genişliğinde hesaplanacak",
            "Daha geniş işaretli bir hedefe yazılan 'if' ya da 'match' ifadesinin bir kolu, hedeften dar bir Trit çarpımı. Bugün kendi genişliğinde hesaplanıyor ve bir durumda sarıyor; v0.2.0'dan başlayarak hedefin genişliğinde hesaplanacak ve o durumda başka bir değer verecek.",
            "Hedefe yazılan bir 'if' ya da 'match' ifadesinin kolu, o kolun ataması gibi hedefin genişliğinde hesaplanır. Bugün Trit çarpımı tek istisnadır: w : i8 iken 't * w' hedef i12 olsa da i8'de hesaplanır. İki kural yalnız Trit -1 ve w en küçük i8 değeri -128 olduğunda ayrılır: +128 i8'e sığmaz ve -128'e sarar, 12 bitte ise çarpım +128'dir. Bu yüzden bugün 'y = if sel { t * w } else { 0 }' -128, deyim biçimi 'if sel { y = t * w } else { y = 0 }' ise +128 verir. v0.2.0'dan başlayarak ifade deyim biçiminin değerini verecek (issue #668); o zamana kadar Volt değerin değişebileceği her yerde uyarır. Bugünkü değeri korumak için çarpımı hedef tipe dönüştürün, '(t * w) as i12'. v0.2.0'ın değerini bugünden almak için öteki işleneni dönüştürün, 't * (w as i12)'. İki yolda da değer kurala bağlı olmaz ve uyarı gider. Çarpımı zaten hedef kadar geniş olan, ya da Trit'i veya öteki işleneni bu durumu dışlayan bir sabit olan kol uyarı almaz.",
            "in  t : Trit
in  w : i8
out y : i12
y = if sel { t * w } else { 0 }   // ⚠ W2017: bugün -128, v0.2.0'dan başlayarak 128",
            "y = if sel { (t * w) as i12 } else { 0 }   // ✓ bugünkü değer, -128
y = if sel { t * (w as i12) } else { 0 }   // ✓ v0.2.0'ın değeri, 128",
        ),
        W2018 => Explanation::new(
            "if ya da match ifadesinin kolu ortak genişliğe kesiliyor",
            "Bir 'if' ya da 'match' ifadesinin kolu, kolların ortak genişliğinden geniş ve üst bitleri kesiliyor. v0.2.0'dan başlayarak ifade en geniş kolu kadar geniş olacak ve hiçbir şey kesilmeyecek; değer ya da çevresindeki kodun gördüğü genişlik değişebilir.",
            "Doğrudan bir hedefe yazılmayan 'if' ya da 'match' ifadesinin kendi genişliği vardır. Bugün bu, kolların ortak genişliğidir: a, b : u8 iken 'b' ve 'a + b' kolları 8 bitte buluşur ve 'a + b'nin taşma biti kaybolur; oysa 'let x = a + b' onu tutar. v0.2.0'dan başlayarak ifade en geniş kolunun doğal genişliğini, burada 9 biti koruyacak (issue #802). O zamana kadar Volt değişikliğin görülebileceği her yerde uyarır: tipsiz 'let'te; '/', '%', '>>', karşılaştırma, indeks ya da 'match'in sınananı gibi her bitin okunduğu yerde; işaretsiz '-' ya da '~' gibi genişliğin kendisinin önemli olduğu yerde; v0.2.0'ın E2009 ile reddedebileceği 'as bits<N>'te (karşılaştırmada E2031). İfadeyi genişliği açık bir 'let'e alın: geniş olanı v0.2.0'ın değerini bugünden verir, dar olanı bugünkü değeri korur; ikisinde de uyarı gider. Kolunda bir Trit çarpımı varsa yardım yalnız geniş olanı söyler: orada bugünkü değer, kolların ortak genişliğinden geniş olabilir. Tipli bir hedefe yazılan ya da kesilen bitlerini kimsenin okumadığı ifade uyarı almaz.",
            "in  a : u8
in  b : u8
in  c : bool
out y : u16
let v = if c { b } else { a + b }   // ⚠ W2018: bugün 8 bit, v0.2.0'dan başlayarak 9
y = v as u16",
            "let v : u9 = if c { b } else { a + b }   // ✓ v0.2.0'ın değeri
let w : u8 = if c { b } else { a + b }   // ✓ bugünkü değer",
        ),
        W2019 => Explanation::new(
            "Bit düzeyi işlemin işleneni dar işlenenin genişliğine kesiliyor",
            "Bir '&', '|' ya da '^' işleminin işleneni ötekinden geniş ve üst bitleri işlemden önce kesiliyor. v0.2.0'dan başlayarak doğal genişliğini koruyacak ve hiçbir şey kesilmeyecek; değer ya da çevresindeki kodun gördüğü genişlik değişebilir.",
            "Bugün '&', '|' ve '^' iki işlenenin ortak genişliğinde yapılır: a, b, c : u8 iken 'a * b' 16, 'c' 8 bittir; '(a * b) | c' bir u16'ya yazılsa da 8 bittir. v0.2.0'dan başlayarak işlenen doğal genişliğini, burada 16 biti koruyacak ve sonuç geniş işlenen kadar geniş olacak (issue #818). O zamana kadar Volt değişikliğin görülebileceği her yerde uyarır: daha geniş bir hedefte ya da 'as'ta; tipsiz 'let'te; '/', '%', '>>' ya da karşılaştırma gibi her bitin okunduğu yerde; v0.2.0'ın E2009 ile reddedebileceği 'as bits<N>' gibi genişliğin kendisinin önemli olduğu yerde (karşılaştırmada E2031). Sonucu geniş bir 'let'e almak yetmez, çünkü kesme işlemden öncedir: işleneni genişliği açık bir 'let'e alın. Geniş olanı, öteki işlenen 'as' ile dönüştürülünce, v0.2.0'ın değerini bugünden verir; dar olanı bugünkü değeri korur. Literal öteki yanın genişliğini alır, 'a * b & 0xFF' uyarı almaz; kesilen bitlerini kimsenin okumadığı işlem de almaz.",
            "in  a : u8
in  b : u8
in  c : u8
out y : u16
y = (a * b) | c   // ⚠ W2019: a = b = 16, c = 3 bugün 3, v0.2.0'dan başlayarak 259",
            "let v : u16 = a * b
y = v | (c as u16)   // ✓ v0.2.0'ın değeri, 259
let w : u8 = a * b
y = w | c            // ✓ bugünkü değer, 3",
        ),
        W2020 => Explanation::new(
            "Sabit koşul",
            "Bu koşul her zaman aynı değeri veriyor; dal hiç değişmiyor.",
            "'if'in bir kolu ölü donanımdır. Bazen kasıtlıdır (const ile yapılandırma), ama çoğunlukla koşul yanlış sabitleri ya da değişemeyecek bir sinyali karşılaştırır. Girdileri doğrulayın; yapılandırmaysa uyarı donmuş dalı belgeler.",
            "if WIDTH > 0 { y = a }  // ⚠ W2020: WIDTH sabit 8, hep doğru",
            "y = a                   // ✓ doğrudan söyleyin",
        ),
        W2021 => Explanation::new(
            "Kullanılmayan const bildirimi",
            "Bu sabit hiç referans edilmiyor.",
            "Ölü sabitler okuyucuyu kullanım aramaya sürükler ve çoğunlukla kaldırılmış özelliklerden artakalır. Silin; referans için tutulan bir protokol değerini belgeliyorsa bunu bir yorumla söyleyin.",
            "const RETRIES : u32 = 3;    // ⚠ W2021: hiç kullanılmıyor",
            "// (kaldırıldı)             // ✓",
        ),
        W3001 => Explanation::new(
            "Register hiç yazılmıyor",
            "Bu register okunuyor, ama hiçbir 'on' bloğu ona atama yapmıyor.",
            "Register sonsuza dek sıfırlama değerini tutar — okuyan mantık, durum tüketiyor gibi görünürken bir sabit tüketiyordur. Ya yazma mantığı eksiktir ya da register bir const ile değiştirilmelidir.",
            "reg state : u2 = 0\ny = state               // ⚠ W3001: state hiç yazılmıyor",
            "on clk { state <= next }    // ✓ yazma mantığı eklendi",
        ),
        W3002 => Explanation::new(
            "Gereksiz sync()",
            "Bu sync()'in iki tarafı da aynı saat alanında.",
            "sync() alanları köprülemek içindir; tek alan içinde yalnızca iki çevrim gecikme ve iki flip-flop alan ekler — boşuna. Kaldırın; ya da bir geçiş amaçlanmıştıysa iki tarafın gerçekte hangi alanda yaşadığını kontrol edin.",
            "// data ve clk ikisi de @Fast\ny = sync(data, clk)     // ⚠ W3002: aynı alan",
            "y = data                // ✓ doğrudan, fazladan gecikme yok",
        ),
        W3003 => Explanation::new(
            "Çok bitli sync()",
            "sync() çok bitli bir sinyale uygulanmış; bit tutarlılığı garanti değil.",
            "Her bit bağımsız senkronize olur; değişim sırasında alıcı eski ve yeni bitlerin karışımını görebilir (bir çevrim boyunca 0b1111 → 0b1100). Sayaçlar için Gray kodlama, veri akışları için AsyncFifo, kontrol için handshake, rastgele erişimli veri (kare tamponu, arama tablosu) için bellek dizisi geçişin kendisi olan AsyncDualPortRam kullanın — sync() tek başına yalnız tek bit için güvenlidir.",
            "slow_bus = sync(fast_bus, slow_clk)   // ⚠ W3003: 8 bit",
            "slow_bus = AsyncFifo { push: fast_bus, ... }   // ✓",
        )
        .with_docs(&["https://volthdl.org/tour/cdc-error.html"]),
        W3004 => Explanation::new(
            "Kullanılmayan domain tanımı",
            "Bu 'domain' bildirilmiş ama hiçbir sinyal veya blok ona ait değil.",
            "Kullanılmayan alan genellikle kaldırılmış bir saatten ya da bitmemiş bir entegrasyondan kalır. Donanımda maliyeti yoktur ama tasarımın kaç saati olduğu konusunda okuyucuyu yanıltır. Silin ya da orada yaşaması gereken sinyalleri işaretleyin.",
            "domain Debug { clock = posedge }    // ⚠ W3004: kimse kullanmıyor",
            "// (kaldırıldı)                     // ✓",
        ),
        W3005 => Explanation::new(
            "PulseSync asgari darbe aralığı",
            "PulseSync toggle protokolü kullanır; çok sık gelen kaynak darbeleri kaybolabilir ya da birleşebilir.",
            "PulseSync her kaynak darbesini bir seviye değişimine (toggle) çevirir, toggle'ı hedef alanda iki flop ile senkronize eder ve kenar sezimiyle darbeyi yeniden türetir. Toggle, pulse_in'in yüksek olduğu her kaynak çevriminde çevrilir; bu yüzden pulse_in her olay için bir kaynak çevrimi yüksek olmalıdır: iki çevrim yüksek tutulursa iki darbe sayılır. pulse_out, hedefin gördüğü her değişim için bir hedef çevrimi yüksektir. İkinci bir kaynak darbesi, hedef ilk değişimi örneklemeden toggle'ı geri çevirirse hedef hiç kenar görmez ve İKİ darbe de kaybolur. Hedef her değişimi örnekliyorsa darbe kaybolmaz, ama art arda çevrimlerde gördüğü değişimler birkaç çevrim yüksek kalan tek bir darbe olarak çıkar. Saat oranı derleme zamanında bilinmediğinden derleyici aralığı kanıtlayamaz; bunun yerine kullanım kısıtını hatırlatır: ardışık kaynak darbeleri arasında en az 3 hedef saat çevrimi bırakın ya da yoğun trafik için AsyncFifo/HandshakeSync kullanın.",
            "let ps = PulseSync { src_clk: fast_clk, pulse_in: p, dst_clk: slow_clk }   // ⚠ W3005",
            "// darbeler arasında >= 3 dst_clk çevrimi garanti edin, ya da:\nlet hs = HandshakeSync<u8> { ... }   // ✓ akış kontrolü yerleşik",
        ),
        W3006 => Explanation::new(
            "DualPortRam yazma-yazma çakışması",
            "İki RAM portu da aynı çevrimde yazabilir; aynı adresi hedeflerlerse B portu sessizce kazanır.",
            "DualPortRam tek saatte iki bağımsız okuma/yazma portu verir. Üretilen bellek önce A portunun, sonra B portunun yazmasını uygular; aynı çevrimde aynı adrese yazma yalnız B portunun verisini bırakır. Adresler çalışma zamanı değerleri olduğundan derleyici çakışmayı statik olarak dışlayamaz; her örneklemede kısıtı hatırlatır. Portların ayrık adres bölgelerine yazdığını yapısal olarak garanti edin (ör. bölge başına tek yazıcı) ya da yazıcıları tek portlu Ram önünde arbitre edin.",
            "let m = DualPortRam<u8, 256> { clk: clk, a_addr: x, ..., b_addr: y, ... }   // ⚠ W3006",
            "// a_wr_en && b_wr_en iken x != y garanti edin, ya da:\nlet m = Ram<u8, 256> { ... }   // ✓ tek yazıcı, çakışma yok",
        ),
        W3007 => Explanation::new(
            "Harici çift yönlü sinyal senkronizasyonsuz okunuyor",
            "Bir 'inout' / 'opendrain' portun seviyesi doğrudan okunuyor; hattın öbür ucu modülün saat alanı dışındaki bir aygıttır.",
            "Sıradan bir 'in' portun modülün alanında olduğuna güvenilir (K2). Çift yönlü pad farklıdır: tanımı gereği başka bir aygıt (I2C köle, SDRAM, veri yolu efendisi) sürer ve zamanlaması bu saatle ilgisizdir; doğrudan okuma asenkron bir sinyali örnekler ve yarı kararlı kalabilir. Bu yüzden okuma harici sayılır: önce sync() ile geçirin, senkronize kopyayı kullanın. Kontrat içindeki okumalar ve sync() kaynağı olan okuma raporlanmaz. Uyarı bilinçli olarak hata değildir: bir test tezgâhı ya da karşı tarafın aynı saati paylaştığı bilinen bir tasarım hattı doğrudan okuyabilir.",
            "module I2c {\n    in  clk : clock\n    opendrain sda : bool\n    reg bit_r : bool = false\n    on clk { bit_r <= sda.read() }    // ⚠ W3007: asenkron hat doğrudan örnekleniyor\n}",
            "module I2c {\n    in  clk : clock\n    opendrain sda : bool\n    wire sda_s : bool\n    sda_s = sync(sda.read(), clk)      // ✓ iki-flop senkronizatör\n    reg bit_r : bool = false\n    on clk { bit_r <= sda_s }\n}",
        ),
        W3008 => Explanation::new(
            "Bilinçli güven düşürme",
            "Bir 'declassify(ifade, \"gerekçe\")' çağrısı bilgiyi yüksek güven seviyesinden public'e indiriyor.",
            "Güven düşürme, güven kafesini geçmenin tek meşru yoludur; derleyici bunu asla engellemez — ama sessizce de geçirmez. Her çağrı, kaynak seviyesi ve yazarın yazdığı gerekçeyle bu uyarıyı üretir; böylece güvenlik incelemesi derleyici çıktısını okumaya iner: uyarılar, sınıflandırılmış bilginin bilinçli olarak açıklandığı yerlerin eksiksiz listesidir. Gerekçe hâlâ geçerliyse düzeltilecek bir şey yoktur; geçerli değilse çağrıyı kaldırın, akış yeniden E3009 hatası olur.",
            "    out busy : bool @Debug\n    busy = declassify(state != IDLE, \"state visibility only\")   // ⚠ W3008: secret → public, gerekçe kayıtlı",
            "// Çağrıyı koruyun, gerekçeyi gözden geçirin; uyarı bir kusur değil, iz kaydıdır.",
        ),
        W3009 => Explanation::new(
            "Asenkron reset'in senkron bırakıldığı varsayılıyor",
            "Birimde hiçbir yerde örneklenmeyen bir modülün 'reset = async' alanı var ama ham reset portu yok; otomatik reset portunun bırakmasını Volt'ta hiçbir şey senkronlamıyor.",
            "Otomatik 'rst' / 'rst_n' portu bir sözleşme taşır: aldığı reset, alanın saatine senkron bırakılır. Volt hiyerarşisi içinde derleyici bu sözü tutar — ebeveyn çocuğa kendi senkronlanmış reset'ini bağlar. Birimin kökünde bunu yapan yoktur: port bir pad'e ya da güç açılış reset'ine bağlanırsa bırakma asenkrondur ve alanın her flip-flop'u reset'ten farklı bir çevrimde çıkabilir. Uyarı bu varsayımı modül başına bir kez görünür kılar. Reset gerçekten dışarıdan geliyorsa ham port olarak bildirin, derleyici senkronizörü ekler; bir entegratör zaten senkronluyorsa (başka tasarıma teslim edilen IP) uyarı sözleşmeyi belgeler, değişiklik gerekmez.",
            "domain Core { clock = posedge, reset = async active_low }\nmodule Top {\n    in clk : clock @Core     // ⚠ W3009: 'rst_n' 'clk'e senkron varsayılıyor\n}",
            "module Top {\n    in clk : clock @Core\n    in rst_n : reset(async, active_low)   // ✓ derleyici bırakmayı senkronlar\n}",
        )
        .with_docs(&["https://volthdl.org/tour/cdc-error.html"]),
        W3010 => Explanation::new(
            "Senkron reset birden çok saat alanınca paylaşılıyor",
            "'reset = sync' (varsayılan) iki ya da daha çok saat alanı aynı üretilmiş 'rst' / 'rst_n' portunu kullanıyor; bırakması saatlerden en az birine asenkron.",
            "Senkron reset veri gibi örneklenir: her flip-flop onu D girişinde görür. Tek bir reset portu ilişkisiz iki saatin flip-flop'larına ulaştığında bırakıldığı kenar en az birine asenkrondur — asenkron reset bırakmasıyla aynı tehlike, yalnız reset yolu zamanlandığı için daha hafif. Tasarımın tepesinde düzeltme tek satırdır: ham reset'i açıkça bildirin, derleyici bırakmayı her saate senkronlar. Uyarı olarak kalır (R5' kararı), çünkü aynı saatlerde kendi flip-flop'ları olan bir ebeveynin altında örneklenen modülün henüz hatasız bir biçimi yok: kendi ham portu ikinci kez senkronlanır (E3003) ve tek otomatik portu yalnız bir saatin senkronlanmış reset'ini taşıyabilir. Yalnız bir şeyi sıfırlayan saatler sayılır: AsyncDualPortRam yazma tarafından ya da bir extern örneğinden başka bir şey sürmeyen saat reset örneklemez.",
            "domain Sys { clock = posedge, reset = sync active_high }\ndomain Pix { clock = posedge, reset = sync active_high }\nmodule Video {\n    in sys_clk : clock @Sys    // ⚠ W3010: 'rst' hem 'sys_clk' hem 'pix_clk' tarafından örnekleniyor\n    in pix_clk : clock @Pix\n}",
            "module Video {\n    in sys_clk : clock @Sys\n    in pix_clk : clock @Pix\n    in rst : reset(sync, active_high)   // ✓ saat başına bir bırakma senkronizörü\n}",
        )
        .with_note("Saatler alana göre sayılır: aynı alandaki iki saat portu ('in c1 : clock @c0' ya da ikisi de '@Core') tek saattir; yalnız atanan bir saat çıkış portu hiçbir şeyi sıfırlamaz. Bir örnek çıkışının saati (bir PLL'in 'p.c0'ı) da sayılır; bu modül ona reset senkronize edemez: reset'i burada ham port olarak bildirin ve 'p.c0' saatiyle çalışan çocuğun ham reset portuna bağlayın; çocuk onu kendi saatinde senkronlar. Böyle bir saatte birden çok çocuk varsa onları o saati ve ham reset'i alan tek bir modüle, otomatik reset portlu çocukları olarak koyun (iki çocuğun ham reset'i bir saatte senkronlaması E3003'tür).")
        .with_docs(&["https://volthdl.org/tour/cdc-error.html"]),
        W3011 => Explanation::new(
            "Modülün register'ları senkronize kopyayı kullanırken ham reset bir extern modüle gidiyor",
            "Ham bir reset portu ('in rst : reset(...)') bir extern örneğine bağlanmış; aynı modülün o saatteki register'ları ise Volt'un önlerine koyduğu senkronizör üzerinden sıfırlanıyor.",
            "Ham reset portu için Volt saat başına bir bırakma senkronizörü kurar: modülün register'ları reset'i hemen etkin, iki aşama sonra bir saat kenarında bırakılmış görür. Extern modül ise bağladığınız sinyalin kendisini, burada ham portu alır. Bu yüzden flip-flop'ları yanlarındaki register'lardan farklı bir çevrimde reset'ten çıkar ve SystemVerilog modülü bırakmayı kendisi senkronlamıyorsa bırakmaları saate hiç hizalı değildir; saat kenarına yakın bir bırakma recovery/removal zamanlamasını bozabilir. Verilator'ın lint'i aynı neti SYNCASYNCNET olarak raporlar. Çıktı değişmez: bu, farkın görülmesi için bir uyarıdır. Bugün senkronize kopyayı bir extern'e vermenin yolu yoktur; reset'i sync()'ten ya da bir let'ten geçirmek de yol değildir: bu E2003'tür, çünkü sync() reset'i assert olduğu sürece temiz tutar; SystemVerilog modülünün reset bırakmasını senkronladığını ya da birkaç çevrim arayla bırakmanın bu tasarımda zararsız olduğunu denetleyin.",
            "let det = RisePulse { clk: clk, rst: rst, level: b }   // ⚠ W3011: ham 'rst'
reg count_r : u8 = 0                                   // rst_sync_clk üzerinden reset
on clk { if det.rise { count_r <= count_r + 1 } }",
            "// RisePulse 'rst' bırakmasını 'clk'ye kendisi senkronlar,
// ya da flip-flop'larının reset'e ihtiyacı yoktur:
let det = RisePulse { clk: clk, level: b }              // ✓",
        ),
        W4001 => Explanation::new(
            "Kullanılmayan sinyal",
            "Netlist düzeyinde kullanılmayan sinyal denetimi için ayrılmıştır; bu derleyici üretmez. Sürülüp okunmayan wire W1001 ile bildirilir.",
            "Okunmayan sinyal eskiden aynı kullanım verisinden iki kez, W1001 ve W4001 olarak bildiriliyordu. Artık tek bildirim kaynak düzeyindeki W1001'dir. Kod, ayrıntılandırılmış tasarım üzerinde koşacak — kendisi ölü olan okuyucuları da görecek — bir analiz için ayrılmış kalır. Sentez okunmayan sinyali ve yalnız onu besleyen mantığı budar; tutmak kasıtlıysa (debug probu, ayrılmış pin) ismin başına '_' koyun.",
            "wire spare : u4         // ⚠ W1001: okuyucu yok",
            "wire _spare : u4        // ✓ açıkça tutuluyor",
        ),
        W4002 => Explanation::new(
            "Yazılıp hiç okunmayan register (netlist)",
            "Netlist düzeyinde bir denetim için ayrılmıştır; bu derleyici üretmez. Yazılıp okunmayan register W1004 ile bildirilir.",
            "Yazılıp okunmayan register eskiden aynı kullanım verisinden aynı iletiyle iki kez, W1004 ve W4002 olarak bildiriliyordu. Artık tek bildirim kaynak düzeyindeki W1004'tür. Kod, ayrıntılandırılmış tasarım üzerinde koşacak bir analiz için ayrılmış kalır: orada register yalnız kendisi ölü çıkan bir kodda okunuyor olabilir. Sentez okunmayan register'ın flip-flop'larını söker.",
            "reg stat : u8 = 0\non clk { stat <= s }   // ⚠ W1004: stat'ı kimse okumuyor",
            "result = stat           // ✓ netlist'te gözlemleniyor",
        ),
        W5001 => Explanation::new(
            "Kontrat simülasyonda izlenemiyor",
            "volt test kontratları simülasyon izleyicisi olarak koşturur, ama bu kontratın ifadesinin henüz SystemVerilog karşılığı yok; izleyicisi üretilmedi.",
            "Tasarımın geri kalanı yine test edilir ve diğer her kontrat yine izlenir; yalnız bu kontrat simülasyonda sessizce eksik kalır — bu yüzden raporlanır. 'volt verify' aynı SystemVerilog biçimine ihtiyaç duyar ve ifadeyi E0003 ile reddeder. Kontratı SystemVerilog'a inen yapılarla (operatörler, if-ifadesi, prev()) yeniden yazın ki iki akış da denetleyebilsin.",
            "invariant: match a { 0 => true, _ => a != 7 }   // ⚠ volt test'te W5001",
            "invariant: a == 0 || a != 7                     // ✓ izlenir ve kanıtlanabilir",
        )
        .with_note(
            "--no-contracts tüm izleyicileri kapatır ve bu uyarıyı da susturur.",
        ),
    }
}
