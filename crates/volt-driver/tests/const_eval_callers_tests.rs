//! Ortak sabit değerlendiricinin kalan çağıranlarının izin listesi
//! (ADR-0183, ADR-0171 §6, ADR-0137 §4'ün biçimi).
//!
//! Tip denetimi her sabit ifadenin değerini hesaplar ve tabloya yazar
//! (`CheckedTypes::const_value_in`, ADR-0141). `volt_ast::const_eval`
//! aynı değerin ikinci hesabıdır: üretici, düzenler, test dili ve LSP onu
//! tip denetimine ulaşamadıkları ya da okuma yerleri henüz geçmediği için
//! çağırır. Geçiş okuma yeri başınadır (ADR-0183): bir yer tablodan okuyunca
//! girdisi bu listeden silinir. İki değerlendiricinin birlikte yaşaması
//! Aşama 5 ile biter.
//!
//! Test her `crates/*/src/**/*.rs` dosyasını tarar ve (dosya, fonksiyon)
//! çiftlerini listeyle karşılaştırır; listede olmayan yeni bir çağıran ya
//! da artık çağırmayan bir girdi testi düşürür (ADR-0125 biçiminde). Satır
//! numarası değil, dosya ve fonksiyon eşlenir (ADR-0133'teki gerekçe).
//!
//! - [`SHARED`]: modülün kendisine başvuranlar (`const_eval::eval`,
//!   `const_eval::const_int`, `Scope`, `Binding`, `MAX_CONST_DEPTH`, ...).
//!   Değerin genişlik sınırı `MAX_WIDTH` sayılmaz: değerlendirme değil,
//!   değer gösteriminin sınırıdır (ADR-0167; tip denetimi de onu okur).
//! - [`EMITTER`]: üreticinin değerlendirici kapısı `Emitter::eval_const`'ın
//!   çağıranları (`crates/volt-sv-emit/src`). Kapının kendisi `SHARED`'dadır.
//! - Üreticinin testlerinde tablosuz çağrı (`CheckedTypes::default()`)
//!   yalnız `typed::defense`'in iç hata testindedir (ADR-0185, bakımcı
//!   kararı 2026-12-19).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// İzinli bir çağıran: dosya (depo köküne göre), fonksiyon, neden ve onu
/// kaldıracak adım.
struct Allowed {
    file: &'static str,
    function: &'static str,
    /// Neden tip denetiminin tablosunu okumuyor.
    reason: &'static str,
    /// Girdiyi kaldıracak adım (ADR-0183).
    until: &'static str,
}

/// #422'nin biçimlerine ulaşan okuma yerleri: tablodan okumaları o
/// biçimleri kabul etmenin kendisidir (bakımcı kararı E4, 2026-12-19).
const UNTIL_422: &str = "v0.2.0: #422'nin düzeltmesiyle aynı değişiklikte (E4)";
/// Kopya düğümlerin kökü: fn açılımının hijyenle kopyaladığı ad yolu ve
/// struct indirgemesinin kurduğu düğümler tabloda yok (ADR-0185).
const UNTIL_ROOT: &str = "PR-5: kopya düğümlerin kökü (ADR-0171 §6), en geç Aşama 5";
/// Gölgede temiz olmayan, ya da gölgede hiç olmayan okumalar.
const UNTIL_STAGE5: &str = "Aşama 5: üretici ara temsili okur; iki değerlendirici birlikte yaşamaz";

/// `volt_ast::const_eval`'a başvuranlar.
const ALLOWED_SHARED: [Allowed; 13] = [
    Allowed {
        file: "crates/volt-ast/src/bit_width.rs",
        function: "bits_at",
        reason: "düzenin genişliği (`bits<N>`, dizi uzunluğu): volt-ast tip denetimine bağlı değil; test dili (sv-emit `sim.rs`, `sim_width.rs`, volt-hir `sim_port.rs`) onu çağırır",
        until: UNTIL_STAGE5,
    },
    Allowed {
        file: "crates/volt-ast/src/struct_signals.rs",
        function: "new",
        reason: "struct yaprak sinyallerinin dilimleri: kısıt modeli ve sv-emit `structs/` çağırır, tablo verilmez",
        until: UNTIL_STAGE5,
    },
    Allowed {
        file: "crates/volt-hir/src/sim_port.rs",
        function: "const_value",
        reason: "test dilinin port düzeni sabiti (uzunluk, enum değeri): test bloklarının denetimi tabloyu almıyor",
        until: UNTIL_STAGE5,
    },
    Allowed {
        file: "crates/volt-lsp/src/hover.rs",
        function: "struct_layout_of_def",
        reason: "LSP hover'ın struct düzeni: yarım kodda tip denetimi yok (editör yardımcısı)",
        until: UNTIL_STAGE5,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/const_array.rs",
        function: "const_array_element",
        reason: "#422: `[clog2(16), 3]` dizisinin elemanı bugün E2006 alır, tablo 4 verir; tablodan okumak biçimi kabul etmektir",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/const_array.rs",
        function: "const_array_elements",
        reason: "#422: elemanında `clog2` olan sabit dizinin değişken indeksli okuması bugün E2021 alır; tablodan okumak biçimi kabul etmektir",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/expr.rs",
        function: "eval_const",
        reason: "üreticinin kapısı: `ALLOWED_EMITTER`'daki yerler ortak değerlendiriciyi buradan çağırır",
        until: "son çağıranı tablodan okuyunca, en geç Aşama 5",
    },
    Allowed {
        file: "crates/volt-sv-emit/src/lib.rs",
        function: "sig_of_typeref",
        reason: "`bits<N>` genişliği ve E2005'in metni (`Unknown`, `MAX_CONST_DEPTH`): #422'nin genişlik biçimleri (`bits<clog2(N)>`, `bits<~K>`, `bits<K as u8>`) bugün E2005 alır",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/scope.rs",
        function: "bind",
        reason: "kapının ad çözümü: ortak değerlendirici adları üreticinin kapsam zinciriyle çözer (#376)",
        until: "kapıyla (`eval_const`) birlikte",
    },
    Allowed {
        file: "crates/volt-sv-emit/src/scope.rs",
        function: "impl Scope for Emitter",
        reason: "kapının ad çözümü: ortak değerlendirici adları üreticinin kapsam zinciriyle çözer (#376)",
        until: "kapıyla (`eval_const`) birlikte",
    },
    Allowed {
        file: "crates/volt-sv-emit/src/structs/mod.rs",
        function: "const_int",
        reason: "#422: struct alanı `bits<clog2(16)>` bugün E0003 alır, tablo 4 verir; struct indirgemesi tabloyu da almaz (`structs::lower`)",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/unfoldable.rs",
        function: "find",
        reason: "E2005 ve E0003'ün katlanamayan yapıyı adlandırması (`clog2`, `~`, `as`, derinlik): #422'nin tanıları",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/unfoldable.rs",
        function: "search",
        reason: "E2005 ve E0003'ün katlanamayan yapıyı adlandırması (`clog2`, `~`, `as`, derinlik): #422'nin tanıları",
        until: UNTIL_422,
    },
];

/// `Emitter::eval_const`'ı çağıranlar.
const ALLOWED_EMITTER: [Allowed; 22] = [
    Allowed {
        file: "crates/volt-sv-emit/src/builtin_prim.rs",
        function: "builtin_inst_info",
        reason: "gölgede temiz (uyuşan 91); sabit argüman ön uçta literal (E2008), generic parametre örnekte açılır",
        until: "ADR-0183'ün ilk yeri: bu PR'da tablodan okur",
    },
    Allowed {
        file: "crates/volt-sv-emit/src/const_array.rs",
        function: "try_emit_const_array_index",
        reason: "gölgede bugün temiz (uyuşan 30, iki taraf değersiz 6); PR-3'ün kapsamında değildi, #422'nin biçimlerine ulaşıp ulaşmadığı ölçülmedi",
        until: UNTIL_STAGE5,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/enums.rs",
        function: "arm_cover",
        reason: "#422: desen sabiti `K = clog2(16)` bugün E0003 alır, tablo 4 verir",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/enums.rs",
        function: "enum_layout",
        reason: "#498'in kalanı: `A = 5 as u8` varyant değeri bugün E0003 alır (gölgede B2 1)",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/enums.rs",
        function: "refuse_unfoldable_enum",
        reason: "#498'in kalanı: `A = 5 as u8` varyant değeri bugün E0003 alır (gölgede B2 1)",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/expr.rs",
        function: "emit_plain_text",
        reason: "#422: üretici `K as u3`, `~B`, `K[7:6]` gibi değerleri SV ifadesi olarak yazar, tablo değeri bilir (gölgede B2 31); tablodan okumak çıktıyı değiştirir",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/expr.rs",
        function: "index_width_mismatch",
        reason: "#422'nin biçimleri (gölgede B2 20) ve köksüz kopya (15)",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/expr.rs",
        function: "is_selectable_base",
        reason: "köksüz kopya (gölgede 108) ve fn parametresi (c, 2)",
        until: UNTIL_ROOT,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/expr.rs",
        function: "own_width",
        reason: "köksüz kopya: struct indirgemesinin yaprak dilimleri (gölgede 262)",
        until: UNTIL_ROOT,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/expr.rs",
        function: "packed_view",
        reason: "köksüz kopya: paketli görünümün dilimi (gölgede 25)",
        until: UNTIL_ROOT,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/expr.rs",
        function: "part_select_from_value",
        reason: "fn gövdesindeki global sabitin adı (`[S -: 2]`, `[0 +: W]`) fn açılımında köksüz kopyadır (ADR-0185): tablo cevap vermez, bugün kabul edilen girdinin çıktısı değişirdi",
        until: UNTIL_ROOT,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/expr.rs",
        function: "select_from_value",
        reason: "gölgede bugün temiz (uyuşan 132); PR-3'ün kapsamında değildi, #422'nin biçimlerine ulaşıp ulaşmadığı ölçülmedi",
        until: UNTIL_STAGE5,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/expr.rs",
        function: "shift_amount",
        reason: "#422: `i8 >> clog2(256)` bugün E0003 alır, tablo 8 verir; fn parametresi (`fn f(a: i8, k: u8) { a >> k }`) kalıcı olarak (c): değer çağrının argümanına bağlıdır, tip denetimi gövdeye tek değer veremez; fn gövdesindeki global sabit köksüz kopyadır",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/expr.rs",
        function: "sized_index",
        reason: "köksüz kopya (gölgede 6)",
        until: UNTIL_ROOT,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/expr.rs",
        function: "width_dependent",
        reason: "#422'nin biçimleri: üretici değeri SV ifadesi olarak yazar (gölgede B2 1)",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/expr.rs",
        function: "write_const_value",
        reason: "#422: sabitin değeri `clog2`, `~` ya da `as` ise E0003 burada verilir (`tests/ui/fail/4225`..`4227`)",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/generate.rs",
        function: "for_bounds",
        reason: "64 düzeyden derin sabit zinciri (`for i in 0..C79`) bugün E2021 alır: ortak değerlendiricinin derinlik sınırı bir savunmadır, dilin kuralı değil; tablo değer verir ve girdi sessizce kabul edilirdi",
        until: "derinlik sınırının kararı (ADR-0183), en geç Aşama 5",
    },
    Allowed {
        file: "crates/volt-sv-emit/src/let_width.rs",
        function: "comparison_ctx",
        reason: "#422: `x == (K as u8) - 1` ve `x == ~K - 1` bugün tanısız kabul edilir; üretici katlamaz, karşılaştırma 9 bitte yazılır; tablonun değeriyle 8 bitte yazılırdı (çıktı değişir)",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/lib.rs",
        function: "array_reg_sig",
        reason: "#422: `[u8; clog2(N)]` bugün E2005 alır, tablo değer verir; 64 düzeyden derin zincir de öyle",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/lib.rs",
        function: "lvalue_sig",
        reason: "#422: `r[clog2(16):3]` ve `r[H:3]` (H = clog2(16)) bugün E0003 alır, tablo 4 verir",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/lib.rs",
        function: "match_arm_label",
        reason: "#422'nin biçimleri: üretici değeri SV ifadesi olarak yazar (gölgede B2 1)",
        until: UNTIL_422,
    },
    Allowed {
        file: "crates/volt-sv-emit/src/past.rs",
        function: "prev_depth",
        reason: "gölgede temiz (uyuşan 20); `prev(x, N)`'nin sayısı ön uçta pozitif literal (E5017)",
        until: "ADR-0183'ün ikinci yeri: bu PR'da tablodan okur",
    },
];

/// İzlenen bir kapı: ad, nerede taranır, tanımı (taranmaz), izin listesi ve
/// hata metninin parçaları.
struct Tracked {
    /// Raporda kapının adı.
    label: &'static str,
    /// Taranan dizinin öneki (depo köküne göre).
    scope: &'static str,
    /// Kapının tanımı: (dosya, fonksiyon ya da `*` bütün dosya).
    definition: (&'static str, &'static str),
    allowed: &'static [Allowed],
    what: &'static str,
    why: &'static str,
    how: &'static str,
}

const WHY: &str = "tip denetimi her sabit ifadenin değerini bir kez hesaplar ve tabloya yazar \
                   (ADR-0141); ortak değerlendirici aynı değerin ikinci hesabıdır ve ondan \
                   ayrışabilir (#422: `clog2`, `~`, `as`, derin zincir). İkinci hesap yalnız \
                   tabloya ulaşamayan ya da henüz geçmemiş yerlerde, nedeni ve onu kaldıracak \
                   adımla kalır (ADR-0183).";

const SHARED: Tracked = Tracked {
    label: "volt_ast::const_eval",
    scope: "crates/",
    definition: ("crates/volt-ast/src/const_eval.rs", "*"),
    allowed: &ALLOWED_SHARED,
    what: "ortak sabit değerlendiriciye (`volt_ast::const_eval`) başvuranlar izin listesiyle \
           uyuşmuyor",
    why: WHY,
    how: "yeni kod sabitin değerini tip denetiminin tablosundan okusun (üreticide \
          `Emitter::table_const`, öteki yerlerde `CheckedTypes::const_value_in`). Yer tabloya \
          gerçekten ulaşamıyorsa (ayrıştırıcı, editör yardımcısı) nedenini ve onu kaldıracak \
          adımı yazarak `ALLOWED_SHARED`'a ekle; ADR-0183'ün sırasına uymuyorsa önce bir ADR. \
          Artık başvurmayan girdiyi sil; içe aktarmayı adıyla yaz (`*` ve `as` değil).",
};

const EMITTER: Tracked = Tracked {
    label: "Emitter::eval_const",
    scope: "crates/volt-sv-emit/src/",
    definition: ("crates/volt-sv-emit/src/expr.rs", "eval_const"),
    allowed: &ALLOWED_EMITTER,
    what: "üreticinin değerlendirici kapısını (`Emitter::eval_const`) çağıranlar izin \
           listesiyle uyuşmuyor",
    why: WHY,
    how: "yeni okuma `Emitter::table_const`'ı çağırsın; tablo cevap vermezse bugünkü tanı \
          verilir, değer tahmin edilmez (ADR-0141 Karar 5). Bir yer tablodan okumaya geçince \
          girdisini `ALLOWED_EMITTER`'dan sil (geçiş okuma yeri başınadır, ADR-0183).",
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

/// `crates/*/<sub>/**/*.rs` dosyaları: (depo köküne göre yol, metin).
fn crate_files(sub: &str) -> Vec<(String, String)> {
    let root = repo_root();
    let mut files = Vec::new();
    let crates = std::fs::read_dir(root.join("crates")).expect("crates/ okunmalı");
    let mut dirs: Vec<PathBuf> = crates.filter_map(|e| e.ok().map(|e| e.path())).collect();
    dirs.sort();
    for dir in dirs {
        rust_files(&dir.join(sub), &mut files);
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

/// Satırın yorum dışı kısmı (`//` sonrası atılır).
fn code_of(line: &str) -> &str {
    line.find("//").map_or(line, |i| &line[..i])
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `name` kelime olarak geçtiği konumlar.
fn word_at(code: &str, name: &str) -> Vec<usize> {
    code.match_indices(name)
        .filter(|&(i, _)| {
            let before = code[..i].chars().next_back();
            let after = code[i + name.len()..].chars().next();
            !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
        })
        .map(|(i, _)| i)
        .collect()
}

/// `fn ad` ya da `impl` satırıysa öğenin adı (`impl Scope for Emitter`).
fn item_name(line: &str) -> Option<String> {
    let mut rest = line.trim_start();
    for prefix in ["pub(crate) ", "pub(super) ", "pub ", "const ", "async "] {
        rest = rest.strip_prefix(prefix).unwrap_or(rest);
    }
    if let Some(f) = rest.strip_prefix("fn ") {
        let end = f.find(|c: char| !is_ident(c)).unwrap_or(f.len());
        return (end > 0).then(|| f[..end].to_string());
    }
    let body = rest.strip_prefix("impl")?;
    let body = body.split('{').next().unwrap_or(body);
    // Yol ve ömür atılır: `impl volt_ast::const_eval::Scope for Emitter<'_>`
    // → `impl Scope for Emitter`.
    let words: Vec<String> = body
        .split_whitespace()
        .map(|w| {
            let w = w.rsplit("::").next().unwrap_or(w);
            w.split('<').next().unwrap_or(w).to_string()
        })
        .filter(|w| !w.is_empty())
        .collect();
    Some(format!("impl {}", words.join(" ")))
}

/// `const_eval`'dan içe aktarılan adlar (`MAX_WIDTH` hariç) ve kural dışı
/// içe aktarmalar (`*`, `as`, çok satırlı süslü parantez).
fn imported_names(line: &str) -> (Vec<String>, Option<String>) {
    let code = code_of(line).trim();
    let Some(at) = code.find("const_eval::") else {
        return (Vec::new(), None);
    };
    let rest = &code[at + "const_eval::".len()..];
    let list = rest.trim_end_matches(';');
    let bad = list.contains('*')
        || list.contains(" as ")
        || (list.starts_with('{') && !list.ends_with('}'));
    let names = list
        .trim_start_matches('{')
        .trim_end_matches('}')
        .split(',')
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty() && n != "MAX_WIDTH")
        .collect();
    (names, bad.then(|| line.trim().to_string()))
}

/// Satır ortak değerlendiriciye başvuruyor mu: `const_eval::X` (X
/// `MAX_WIDTH` değil) ya da içe aktarılmış bir ad.
fn mentions_shared(code: &str, imported: &[String]) -> bool {
    word_at(code, "const_eval").into_iter().any(|i| {
        let after = &code[i + "const_eval".len()..];
        after.starts_with("::") && !after[2..].starts_with("MAX_WIDTH")
    }) || imported.iter().any(|n| !word_at(code, n).is_empty())
}

/// Bir kaynak metindeki başvurular, içinde bulundukları öğeyle. Dönüş:
/// (öğe başvuruları, kural dışı içe aktarmalar).
fn references(text: &str, t: &Tracked, skip_fn: Option<&str>) -> (Vec<String>, Vec<String>) {
    let shared = t.label == SHARED.label;
    let mut imported = Vec::new();
    if shared {
        for line in text.lines() {
            let trimmed = code_of(line).trim_start();
            if trimmed.starts_with("use ") || trimmed.starts_with("pub use ") {
                imported.extend(imported_names(line).0);
            }
        }
    }
    let mut calls = Vec::new();
    let mut bad = Vec::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        if let Some(name) = item_name(code_of(line)) {
            current = Some(name);
        }
        let code = code_of(line);
        let trimmed = code.trim_start();
        if trimmed.starts_with("mod ") || trimmed.starts_with("pub mod ") {
            continue;
        }
        if current.is_some() && current.as_deref() == skip_fn {
            continue;
        }
        let import = trimmed.starts_with("use ") || trimmed.starts_with("pub use ");
        let hit = if shared {
            if import {
                let (names, wrong) = imported_names(line);
                bad.extend(wrong);
                // Yeniden dışa aktarma kapıyı başka bir yola açar: başvurudur.
                // Fonksiyon içindeki içe aktarma o fonksiyonun başvurusudur.
                (trimmed.starts_with("pub use ") || line.starts_with(char::is_whitespace))
                    && !names.is_empty()
            } else {
                mentions_shared(code, &imported)
            }
        } else {
            !word_at(code, "eval_const").is_empty()
        };
        if !hit {
            continue;
        }
        let owner = if import && trimmed.starts_with("pub use ") {
            "pub use".to_string()
        } else {
            current
                .clone()
                .unwrap_or_else(|| "<fonksiyon dışı>".to_string())
        };
        calls.push(owner);
    }
    (calls, bad)
}

/// Kapının bütün (dosya, öğe) başvuruları ve kural dışı içe aktarmalar.
fn scan(t: &Tracked) -> (BTreeSet<(String, String)>, Vec<String>) {
    let mut found = BTreeSet::new();
    let mut bad = Vec::new();
    for (rel, text) in crate_files("src") {
        if !rel.starts_with(t.scope) {
            continue;
        }
        let (def_file, def_fn) = t.definition;
        let skip_fn = if rel == def_file {
            if def_fn == "*" {
                continue;
            }
            Some(def_fn)
        } else {
            None
        };
        let (calls, imports) = references(&text, t, skip_fn);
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

fn check_tracked(t: &Tracked) {
    let (found, bad) = scan(t);
    let files: BTreeSet<&str> = t.allowed.iter().map(|a| a.file).collect();
    let mut report = String::new();
    for a in t.allowed {
        let _ = writeln!(
            report,
            "  {} `{}`: {} | {}",
            a.file, a.function, a.reason, a.until
        );
    }
    println!(
        "{} izin listesi ({} çağıran, {} dosya):\n{report}",
        t.label,
        t.allowed.len(),
        files.len()
    );
    for (file, function) in &found {
        println!("  bulunan: {file} `{function}`");
    }
    assert!(
        !found.is_empty(),
        "tarama hiç çağıran bulmadı: yol yanlış mı?"
    );
    if let Err(m) = verdict(t, &found, &bad) {
        panic!("{m}");
    }
}

#[test]
fn every_caller_of_the_shared_const_evaluator_is_on_the_allowlist() {
    check_tracked(&SHARED);
}

#[test]
fn every_caller_of_the_emitter_const_evaluator_is_on_the_allowlist() {
    check_tracked(&EMITTER);
}

/// Üreticinin testlerinde tablosuz çağrı (`CheckedTypes::default()`):
/// yalnız `typed::defense`'in iç hata testinde (ADR-0185; bakımcı kararı
/// 2026-12-19). Öteki her test tip denetiminden geçer ve tablosunu okur
/// (`typed`'in girişleri, `typed::emit_sources`).
const EMPTY_TABLE: (&str, &str) = (
    "crates/volt-sv-emit/tests/typed/mod.rs",
    "emit_with_empty_table",
);

/// `text`'te `CheckedTypes::default()`'u yazan öğeler.
fn empty_table_owners(text: &str) -> Vec<String> {
    let mut owners = Vec::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        let code = code_of(line);
        if let Some(name) = item_name(code) {
            current = Some(name);
        }
        if code.contains("CheckedTypes::default()") {
            owners.push(
                current
                    .clone()
                    .unwrap_or_else(|| "<fonksiyon dışı>".to_string()),
            );
        }
    }
    owners
}

#[test]
fn emitter_tests_use_the_empty_table_only_in_the_defense_test() {
    let mut found = BTreeSet::new();
    for (rel, text) in crate_files("tests") {
        if !rel.starts_with("crates/volt-sv-emit/tests/") {
            continue;
        }
        for owner in empty_table_owners(&text) {
            found.insert((rel.clone(), owner));
        }
    }
    let want: BTreeSet<(String, String)> =
        [(EMPTY_TABLE.0.to_string(), EMPTY_TABLE.1.to_string())].into();
    assert_eq!(
        found, want,
        "üreticinin testlerinde tablosuz çağrı yalnız `typed::defense::emit_with_empty_table`'da \
         kalır (ADR-0185). Yeni test girdisini `typed`'in girişleriyle (`emit_full`, \
         `emit_sources`, ...) tip denetiminden geçirsin; ön ucun reddettiği girdi \
         `typed::defense`'in reddi doğrulayan girişlerini kullanır"
    );
    let defense = std::fs::read_to_string(repo_root().join(EMPTY_TABLE.0)).expect("okunmalı");
    let module = defense
        .find("pub mod defense")
        .expect("`typed::defense` modülü");
    let at = defense
        .find(&format!("fn {}", EMPTY_TABLE.1))
        .expect("iç hata testinin girişi");
    assert!(
        at > module,
        "`{}` `typed::defense`'in içinde olmalı",
        EMPTY_TABLE.1
    );
}

/// Tarayıcı başvuruyu içinde bulunduğu öğeye bağlar; yorumdaki ad,
/// `MAX_WIDTH`, başka bir adın parçası ve kapsam dışı içe aktarma
/// sayılmaz; içe aktarılan ad, fonksiyon içi içe aktarma, `impl` ve
/// yeniden dışa aktarma sayılır; `*` ve `as` kural dışıdır.
#[test]
fn the_shared_scanner_finds_references_by_item_and_ignores_the_width_limit() {
    let text = "use volt_ast::const_eval::{Binding, MAX_CONST_DEPTH};\n\
                use volt_ast::const_eval::MAX_WIDTH;\n\
                pub use volt_ast::const_eval::Unknown;\n\
                /// `volt_ast::const_eval::eval` belgede\n\
                fn reader(ast: &A) -> u32 {\n    \
                    // const_eval::eval yorumda\n    \
                    let w = MAX_WIDTH + volt_ast::const_eval::MAX_WIDTH;\n    \
                    let x = my_const_eval::eval(ast);\n    \
                    MAX_CONST_DEPTH\n\
                }\n\
                impl volt_ast::const_eval::Scope for Emitter<'_> {\n    \
                    fn bind(&self) -> B {\n        \
                        use volt_ast::const_eval::Binding as Bd;\n        \
                        Bd::Free\n    \
                    }\n\
                }\n\
                fn second() {\n    \
                    crate::const_eval::const_int(ast, e)\n\
                }\n\
                use volt_ast::const_eval::*;\n";
    let (calls, bad) = references(text, &SHARED, None);
    assert_eq!(
        calls,
        [
            "pub use",
            "reader",
            "impl Scope for Emitter",
            "bind",
            "second"
        ]
        .map(String::from)
        .to_vec()
    );
    assert_eq!(
        bad,
        [
            "use volt_ast::const_eval::Binding as Bd;",
            "use volt_ast::const_eval::*;"
        ]
        .map(String::from)
        .to_vec()
    );
}

/// Üreticinin kapısının taraması kapının kendi gövdesini atlar ve başka
/// bir adın parçasını (`eval_const_x`) saymaz.
#[test]
fn the_emitter_scanner_skips_the_gate_itself() {
    let text = "fn eval_const(&self, idx: I) -> Option<i128> {\n    \
                    eval_const_inner(idx)\n\
                }\n\
                fn reader(&self) {\n    \
                    let a = self.eval_const(i);\n    \
                    let b = self.table_const(i);\n    \
                    let c = eval_const_scoped(i);\n\
                }\n";
    let (calls, bad) = references(text, &EMITTER, Some("eval_const"));
    assert_eq!(calls, vec!["reader".to_string()]);
    assert!(bad.is_empty());
}

/// Listede olmayan çağıran ve artık çağırmayan girdi testi düşürür; mesaj
/// ADR-0125'in üç parçasını taşır.
#[test]
fn a_new_caller_or_a_stale_entry_fails_with_what_why_and_how() {
    let mut found: BTreeSet<(String, String)> = ALLOWED_EMITTER
        .iter()
        .map(|a| (a.file.to_string(), a.function.to_string()))
        .collect();
    assert!(verdict(&EMITTER, &found, &[]).is_ok());
    found.insert((
        "crates/volt-sv-emit/src/new_site.rs".to_string(),
        "new_reader".to_string(),
    ));
    let dropped = found.iter().next().cloned().expect("girdi");
    found.remove(&dropped);
    let message = verdict(
        &EMITTER,
        &found,
        &["x.rs: use volt_ast::const_eval::*;".to_string()],
    )
    .expect_err("yeni çağıran testi düşürmeli");
    for part in [
        "ne oldu:",
        "neden:",
        "ne yapabilirsin:",
        "listede olmayan çağıran: crates/volt-sv-emit/src/new_site.rs `new_reader`",
        &format!(
            "listede ama artık çağırmıyor: {} `{}`",
            dropped.0, dropped.1
        ),
        "çağrıyı gizleyen içe aktarma: x.rs: use volt_ast::const_eval::*;",
    ] {
        assert!(message.contains(part), "`{part}` yok:\n{message}");
    }
}

/// Her girdinin nedeni ve kaldıracak adımı yazılıdır; bir (dosya, öğe)
/// listede bir kez geçer.
#[test]
fn every_entry_has_a_reason_and_a_step() {
    for list in [&ALLOWED_SHARED[..], &ALLOWED_EMITTER[..]] {
        let mut seen = BTreeSet::new();
        for a in list {
            assert!(
                !a.reason.trim().is_empty() && !a.until.trim().is_empty(),
                "{} `{}`: neden ve adım yazılı olmalı",
                a.file,
                a.function
            );
            assert!(
                seen.insert((a.file, a.function)),
                "{} `{}` iki kez",
                a.file,
                a.function
            );
        }
    }
}
