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

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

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

/// Bütün `src/` dosyalarındaki (dosya, fonksiyon) başvuruları ve kural dışı
/// içe aktarmalar.
fn scan(t: &Tracked) -> (BTreeSet<(String, String)>, Vec<String>) {
    let root = repo_root();
    let mut files = Vec::new();
    let crates = std::fs::read_dir(root.join("crates")).expect("crates/ okunmalı");
    let mut dirs: Vec<PathBuf> = crates.filter_map(|e| e.ok().map(|e| e.path())).collect();
    dirs.sort();
    for dir in dirs {
        rust_files(&dir.join("src"), &mut files);
    }
    let mut found = BTreeSet::new();
    let mut bad = Vec::new();
    for path in files {
        let rel = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string()
            .replace('\\', "/");
        if rel == t.definition {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("kaynak okunmalı");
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
