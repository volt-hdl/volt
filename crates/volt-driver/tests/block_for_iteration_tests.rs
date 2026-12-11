//! `comb` ve `on` içindeki `for`'un gövdesi her yineleme değeri için
//! denetlenir (#631, ADR-0172).
//!
//! 0.1.15'te tip denetimi gövdeyi değeri olmayan bir döngü değişkeniyle bir
//! kez denetliyordu: `i - 2` gibi bir ifadenin değeri bilinmiyor, değeri
//! okuyan kurallar çalışmıyordu. `r[i] <= r[i - 1]` (i = 0'da `r[-1]`, E2006)
//! ve `x >> (i - 2)` (E2024) tanısız derleniyor, üretici `r[0] <= r[-1];` ve
//! `x >> (-2)` yazıyordu; aynı satırlar modül düzeyi `for`'da tanı alıyordu.
//! Sabit genişlikli `x[i + 3 : i]` ise her zaman E2008 alıyordu.
//!
//! Beklenen kodlar ve iletiler ADR-0147'den (E2006), ADR-0149 Karar 6'dan
//! (E2024), ADR-0120'den (W2013) ve aynı satırların modül düzeyindeki
//! tanılarından elle yazıldı; not ve etiket modül düzeyi açılımın biçimidir
//! (ADR-0068, ADR-0056). Genişliği yinelemeye göre değişen seçimin E2008'i
//! ve döngü değişkenini okuyan tipin E2021'i bakımcının 2026-12-09
//! kararlarıdır (ADR-0172). Sim testlerinin değerleri dosyalarda elle
//! hesaplandı.

mod tools;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

fn temp_dir() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("volt-blockfor-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    dir
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Bir tanının okura görünen parçaları.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    code: String,
    line: u64,
    message: String,
    label: String,
    /// Birincil etiketin altındaki kaynak metni.
    under: String,
    help: String,
    /// (tür, metin) çiftleri.
    notes: Vec<(String, String)>,
    /// İkincil etiketler: (altındaki metin, etiket).
    secondary: Vec<(String, String)>,
}

/// `volt --lang <lang> check --format json`: çıkış kodu ve tanılar.
fn check(lang: &str, src: &str) -> (Option<i32>, Vec<Shown>) {
    let dir = temp_dir();
    std::fs::write(dir.join("m.volt"), src).expect("yazılmalı");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .current_dir(&dir)
        .args(["--lang", lang, "check", "--format", "json", "m.volt"])
        .output()
        .expect("volt çalışmalı");
    let _ = std::fs::remove_dir_all(&dir);
    let env: Value = serde_json::from_slice(&out.stdout).expect("json");
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let diags = env["diagnostics"]
        .as_array()
        .expect("tanılar")
        .iter()
        .map(|d| {
            let spans = d["spans"].as_array().cloned().unwrap_or_default();
            let under = |s: &Value| {
                let byte = |k: &str| s[k]["byte"].as_u64().expect("bayt") as usize;
                src[byte("start")..byte("end")].to_string()
            };
            let primary = spans
                .iter()
                .find(|s| s["primary"] == true)
                .expect("birincil etiket");
            Shown {
                code: text(&d["code"]),
                line: primary["start"]["line"].as_u64().unwrap_or_default(),
                message: text(&d["message"]),
                label: text(&primary["label"]),
                under: under(primary),
                help: text(&d["help"]),
                notes: d["notes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|n| (text(&n["kind"]), text(&n["text"])))
                    .collect(),
                secondary: spans
                    .iter()
                    .filter(|s| s["primary"] != true)
                    .map(|s| (under(s), text(&s["label"])))
                    .collect(),
            }
        })
        .collect();
    (out.status.code(), diags)
}

/// (kod, ileti) çiftleri, sırayla.
fn code_messages(src: &str) -> Vec<(String, String)> {
    check("en", src)
        .1
        .into_iter()
        .map(|d| (d.code, d.message))
        .collect()
}

/// Notun metni (`note` türünde, yineleme notu).
fn iteration_notes(d: &Shown) -> Vec<&str> {
    d.notes
        .iter()
        .filter(|(k, _)| k == "note")
        .map(|(_, t)| t.as_str())
        .collect()
}

// ═══ tests/ui/fail/6311..6323 ═════════════════════════════════════════

/// Dosyanın işaretli satırları: `//~^ ERROR <ileti>` (ya da `WARNING`) bir
/// üstteki kod satırını, `//~| ...` bir önceki işaretin satırını gösterir.
/// Satır numaraları 1'den başlar.
fn marked(src: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    let mut target = 0u64;
    for (i, l) in src.lines().enumerate() {
        let t = l.trim_start();
        let rest = if let Some(r) = t.strip_prefix("//~^ ") {
            r
        } else if let Some(r) = t.strip_prefix("//~| ") {
            r
        } else {
            target = i as u64 + 1;
            continue;
        };
        let msg = rest
            .strip_prefix("ERROR ")
            .or_else(|| rest.strip_prefix("WARNING "))
            .expect("ERROR ya da WARNING");
        out.push((target, msg.trim().to_string()));
    }
    out
}

#[test]
fn ui_fail_631_files_report_each_marked_line_and_nothing_else() {
    let dir = root().join("tests/ui/fail");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("ui/fail")
        .map(|e| e.expect("girdi").path())
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            name.starts_with("63") && name.contains("_block_for_")
        })
        .collect();
    files.sort();
    assert_eq!(files.len(), 13, "6311..6323: {files:?}");
    for file in files {
        let src = std::fs::read_to_string(&file).expect("okunmalı");
        let header: BTreeSet<&str> = src
            .lines()
            .map_while(|l| l.strip_prefix("//~ "))
            .map(str::trim)
            .collect();
        let mut want = marked(&src);
        let (exit, diags) = check("en", &src);
        let mut found: Vec<(u64, String)> =
            diags.iter().map(|d| (d.line, d.message.clone())).collect();
        want.sort();
        found.sort();
        assert_eq!(found, want, "{}\n{diags:#?}", file.display());
        let codes: BTreeSet<&str> = diags.iter().map(|d| d.code.as_str()).collect();
        assert_eq!(codes, header, "{}", file.display());
        let errors = header.iter().any(|c| c.starts_with('E'));
        assert_eq!(exit, Some(i32::from(errors)), "{}", file.display());
    }
}

// ═══ Modül düzeyi for ile aynı tanılar ═══════════════════════════════

/// Aynı ifade blok içi `for`'da ve modül düzeyi `for`'da: kodlar ve
/// iletiler aynı, sırayla (#631'in ölçüm tablosu).
#[test]
fn block_and_module_level_loops_report_the_same_codes_and_messages() {
    let pairs = [
        // Kaydırma miktarı i = 0'da -2 (E2024).
        (
            "module M {\n    in  x : u8\n    out a : u8\n    comb {\n        for i in 0..1 { a = x >> (i - 2) }\n    }\n}\n",
            "module M {\n    in  x : u8\n    out a : u8\n    for i in 0..1 { a = x >> (i - 2) }\n}\n",
        ),
        // i = 2'de miktar 8, genişlik 8 (W2013).
        (
            "module M {\n    in  x : u8\n    out a : u8\n    comb {\n        for i in 2..3 { a = x >> (i + 6) }\n    }\n}\n",
            "module M {\n    in  x : u8\n    out a : u8\n    for i in 2..3 { a = x >> (i + 6) }\n}\n",
        ),
        // i = 5'te bit 8 (E2006).
        (
            "module M {\n    in  x : u8\n    out a : bits<4>\n    comb {\n        for i in 5..6 { a = x[i +: 4] }\n    }\n}\n",
            "module M {\n    in  x : u8\n    out a : bits<4>\n    for i in 5..6 { a = x[i +: 4] }\n}\n",
        ),
        // i = 3'te eleman 4 (E2006).
        (
            "module M {\n    in  xs : [u8; 4]\n    out ys : [u8; 4]\n    comb {\n        for i in 0..4 { ys[i] = xs[i + 1] }\n    }\n}\n",
            "module M {\n    in  xs : [u8; 4]\n    out ys : [u8; 4]\n    for i in 0..4 { ys[i] = xs[i + 1] }\n}\n",
        ),
        // İç içe: (0, 0) ve (1, 1) -1, (0, 1) -2; (1, 1)'de z[8].
        (
            "module M {\n    in  x : u8\n    in  z : [u8; 8]\n    out a : [u8; 4]\n    out b : [u8; 4]\n    comb {\n        for i in 0..2 {\n            for j in 0..2 {\n                a[i * 2 + j] = x >> (i - j - 1)\n                b[i * 2 + j] = z[i + j + 6]\n            }\n        }\n    }\n}\n",
            "module M {\n    in  x : u8\n    in  z : [u8; 8]\n    out a : [u8; 4]\n    out b : [u8; 4]\n    for i in 0..2 {\n        for j in 0..2 {\n            a[i * 2 + j] = x >> (i - j - 1)\n            b[i * 2 + j] = z[i + j + 6]\n        }\n    }\n}\n",
        ),
        // Sabit genişlikli aralık: tanı yok.
        (
            "module M {\n    in  x : u8\n    out a : bits<4>\n    comb {\n        for i in 0..1 { a = x[i + 3 : i] }\n    }\n}\n",
            "module M {\n    in  x : u8\n    out a : bits<4>\n    for i in 0..1 { a = x[i + 3 : i] }\n}\n",
        ),
        // Ters aralık i = 1'de x[0 : 1] (E2007).
        (
            "module M {\n    in  x : u8\n    out a : bits<2>\n    comb {\n        for i in 1..2 { a = x[i - 1 : i] }\n    }\n}\n",
            "module M {\n    in  x : u8\n    out a : bits<2>\n    for i in 1..2 { a = x[i - 1 : i] }\n}\n",
        ),
        // Negatif sınır, geçerli kullanım: tanı yok.
        (
            "module M {\n    in  x : u8\n    out a : [u8; 3]\n    comb {\n        for i in (0 - 2)..1 { a[i + 2] = x >> (i + 2) }\n    }\n}\n",
            "module M {\n    in  x : u8\n    out a : [u8; 3]\n    for i in (0 - 2)..1 { a[i + 2] = x >> (i + 2) }\n}\n",
        ),
    ];
    for (block, module) in pairs {
        assert_eq!(
            code_messages(block),
            code_messages(module),
            "\n{block}\n{module}"
        );
    }
}

// ═══ Not ve etiket: modül düzeyi açılımın biçimi ═════════════════════

#[test]
fn the_note_names_the_iteration_and_the_label_points_at_the_loop() {
    let src = std::fs::read_to_string(
        root().join("tests/ui/fail/6311_block_for_shift_register_reads_bit_minus_one.volt"),
    )
    .expect("okunmalı");
    let (_, diags) = check("en", &src);
    assert_eq!(diags.len(), 1, "{diags:#?}");
    let d = &diags[0];
    assert_eq!(d.under, "r[i - 1]");
    assert_eq!(
        iteration_notes(d),
        ["in the unrolled 'for' iteration i = 0"]
    );
    assert_eq!(
        d.secondary,
        [(
            "i in 0..4".to_string(),
            "'for' loop unrolled at compile time here".to_string()
        )]
    );
    let (_, tr) = check("tr", &src);
    assert_eq!(
        iteration_notes(&tr[0]),
        ["'for' döngüsünün i = 0 yinelemesinde"]
    );
}

#[test]
fn copies_of_one_diagnostic_fold_and_the_note_gives_the_values() {
    // İç içe döngü: -1 (0, 0) ve (1, 1)'de; -2 yalnız (0, 1)'de. Etiket
    // en dıştaki döngünün başlığında.
    let src =
        std::fs::read_to_string(root().join("tests/ui/fail/6318_block_for_nested_loops.volt"))
            .expect("okunmalı");
    let (_, diags) = check("en", &src);
    let got: Vec<(&str, Vec<&str>)> = diags
        .iter()
        .map(|d| (d.message.as_str(), iteration_notes(d)))
        .collect();
    assert_eq!(
        got,
        [
            (
                "invalid shift amount: -1",
                vec!["reported once; occurs in 2 unrolled 'for' iterations (i = 0..1, j = 0..1)"]
            ),
            (
                "invalid shift amount: -2",
                vec!["in the unrolled 'for' iteration i = 0, j = 1"]
            ),
            (
                "index 8 out of bounds (width 8)",
                vec!["in the unrolled 'for' iteration i = 1, j = 1"]
            ),
        ],
        "{diags:#?}"
    );
    for d in &diags {
        assert_eq!(d.secondary[0].0, "i in 0..2", "{d:#?}");
    }
}

#[test]
fn a_diagnostic_of_every_iteration_is_reported_once() {
    // `w : u16`'yı `u8` elemana atamak her yinelemede aynı E2001'dir: bir
    // kez, dört yinelemeyi adlandıran notla.
    let src = "module M {\n    in  w : u16\n    out ys : [u8; 4]\n    comb {\n        for i in 0..4 { ys[i] = w }\n    }\n}\n";
    let (_, diags) = check("en", src);
    let e2001: Vec<&Shown> = diags.iter().filter(|d| d.code == "E2001").collect();
    assert_eq!(e2001.len(), 1, "{diags:#?}");
    assert_eq!(
        iteration_notes(e2001[0]),
        ["reported once; occurs in 4 unrolled 'for' iterations (i = 0..3)"]
    );
    let (_, tr) = check("tr", src);
    let note = tr
        .iter()
        .find(|d| d.code == "E2001")
        .map(|d| iteration_notes(d).join(""))
        .unwrap_or_default();
    assert_eq!(
        note,
        "bir kez raporlandı; 4 açılmış 'for' yinelemesinde geçiyor (i = 0..3)"
    );
}

#[test]
fn a_diagnostic_given_twice_in_one_iteration_counts_the_iteration_once() {
    // Aynı tipin iki kez çözüldüğü yerde (tipli `let`) aynı tanı bir
    // yinelemede iki kez verilebilir; not yine üç yineleme sayar.
    let src = "module M {\n    in  x : u8\n    out ys : [u8; 3]\n    comb {\n        for i in 0..3 {\n            let t : uint<i + 1> = 0\n            ys[i] = x + (t as u8)\n        }\n    }\n}\n";
    let (_, diags) = check("en", src);
    let e2021: Vec<&Shown> = diags.iter().filter(|d| d.code == "E2021").collect();
    assert_eq!(e2021.len(), 1, "{diags:#?}");
    assert_eq!(
        iteration_notes(e2021[0]),
        ["reported once; occurs in 3 unrolled 'for' iterations (i = 0..2)"]
    );
}

// ═══ Yineleme başına denetimin yan etkileri ═════════════════════════

#[test]
fn a_block_let_in_the_loop_body_has_one_driver() {
    // Gövdenin `let`'i her yinelemede aynı tanımdır: başlangıç sürücüsü bir
    // kez kaydedilir (iki kayıt E4001 olurdu).
    let src = "module M {\n    in  x : u8\n    out ys : [u8; 4]\n    comb {\n        for i in 0..4 {\n            let t : u8 = x >> i\n            ys[i] = t\n        }\n    }\n}\n";
    assert!(code_messages(src).is_empty(), "{:#?}", check("en", src).1);
    // İç içe döngünün ikinci dış yinelemesinde de.
    let src = "module M {\n    in  x : u8\n    out ys : [u8; 4]\n    comb {\n        for i in 0..2 {\n            for j in 0..2 {\n                let t : u8 = x >> j\n                ys[i * 2 + j] = t\n            }\n        }\n    }\n}\n";
    assert!(code_messages(src).is_empty(), "{:#?}", check("en", src).1);
}

#[test]
fn each_element_written_in_the_loop_counts_as_driven() {
    // `ys[i + 1]` 1..3'ü, `ys[0]` 0'ı sürer: dizi tam sürülür. Eleman
    // atlayan döngü E4012 alır (modül düzeyi `for`'daki gibi).
    let full = "module M {\n    in  x : u8\n    out ys : [u8; 4]\n    comb {\n        ys[0] = x\n        for i in 0..3 { ys[i + 1] = x }\n    }\n}\n";
    assert!(code_messages(full).is_empty(), "{:#?}", check("en", full).1);
    let gap = "module M {\n    in  x : u8\n    out ys : [u8; 4]\n    comb {\n        for i in 0..3 { ys[i + 1] = x }\n    }\n}\n";
    let codes: Vec<String> = check("en", gap).1.into_iter().map(|d| d.code).collect();
    assert_eq!(codes, ["E4012"]);
}

#[test]
fn an_empty_or_unbounded_loop_body_is_checked_once_without_a_value() {
    // Boş döngü (0..0) ve açma sınırını aşan döngü (E2027'yi üretici verir)
    // bugünkü gibi bir kez, değersiz denetlenir: değerden bağımsız tanı
    // yineleme notu almaz.
    for range in ["0..0", "0..5000"] {
        let src = format!(
            "module M {{\n    in  w : u16\n    out y : u8\n    comb {{\n        y = 0\n        for i in {range} {{ y = w }}\n    }}\n}}\n"
        );
        let (_, diags) = check("en", &src);
        let e2001: Vec<&Shown> = diags.iter().filter(|d| d.code == "E2001").collect();
        assert_eq!(e2001.len(), 1, "{range}: {diags:#?}");
        assert!(iteration_notes(e2001[0]).is_empty(), "{range}: {diags:#?}");
    }
    // 4096 yineleme sınırın içindedir: gövde her değerle denetlenir.
    let src = "module M {\n    in  w : u16\n    out y : u8\n    comb {\n        y = 0\n        for i in 0..4096 { y = w }\n    }\n}\n";
    let (_, diags) = check("en", src);
    let notes: Vec<Vec<&str>> = diags
        .iter()
        .filter(|d| d.code == "E2001")
        .map(iteration_notes)
        .collect();
    assert_eq!(
        notes,
        [vec![
            "reported once; occurs in 4096 unrolled 'for' iterations (i = 0..4095)"
        ]]
    );
}

#[test]
fn nested_loops_are_checked_per_value_up_to_the_budget_of_65535_body_checks() {
    // İç içe döngülerin yineleme çarpımı modül düzeyi açılımın birim
    // başına bütçesine (65 535) kadar her değerle denetlenir: 255 × 256 =
    // 65 280. `i - j - 1` j = i'de -1'dir, 255 yinelemede.
    let nest = |outer: u32| {
        format!(
            "module M {{\n    in  x : u8\n    out y : u8\n    comb {{\n        y = 0\n        for i in 0..{outer} {{\n            for j in 0..256 {{ y = x >> (i - j - 1) }}\n        }}\n    }}\n}}\n"
        )
    };
    let (_, diags) = check("en", &nest(255));
    let minus_one: Vec<&Shown> = diags
        .iter()
        .filter(|d| d.message == "invalid shift amount: -1")
        .collect();
    assert_eq!(minus_one.len(), 1, "{:#?}", &diags[..diags.len().min(3)]);
    assert_eq!(
        iteration_notes(minus_one[0]),
        ["reported once; occurs in 255 unrolled 'for' iterations (i = 0..254, j = 0..254)"]
    );
    // 256 × 256 = 65 536 bütçeyi aşar: küme E2027 alır, gövdesi değerlerle
    // denetlenmez (ADR-0174). 0.1.16'da iç döngü bir kez, `j` değersiz
    // denetleniyor, miktar tanı almadan SV'ye yazılıyordu (#643).
    let (exit, diags) = check("en", &nest(256));
    let got: Vec<(&str, &str)> = diags
        .iter()
        .map(|d| (d.code.as_str(), d.message.as_str()))
        .collect();
    assert_eq!(
        got,
        [(
            "E2027",
            "the nested loops 'for i', 'for j' unroll 65536 combinations, the limit is 65535"
        )],
        "{:#?}",
        &diags[..diags.len().min(3)]
    );
    assert_eq!(exit, Some(1));
}

#[test]
fn a_literal_that_does_not_fit_is_reported_in_each_failing_iteration() {
    // `i + 2` u2'ye i = 2'de (4) ve i = 3'te (5) sığmaz: iki E2010, her
    // biri kendi yinelemesiyle (modül düzeyi `for`'daki gibi).
    let src = "module M {\n    out ys : [u2; 4]\n    comb {\n        for i in 0..4 { ys[i] = i + 2 }\n    }\n}\n";
    let (_, diags) = check("en", src);
    let got: Vec<(&str, Vec<&str>)> = diags
        .iter()
        .map(|d| (d.code.as_str(), iteration_notes(d)))
        .collect();
    assert_eq!(
        got,
        [
            ("E2010", vec!["in the unrolled 'for' iteration i = 2"]),
            ("E2010", vec!["in the unrolled 'for' iteration i = 3"]),
        ],
        "{diags:#?}"
    );
}

// ═══ Bakımcı kararları: değişen genişlik E2008, döngüye bağlı tip E2021 ═

#[test]
fn a_range_whose_width_changes_keeps_its_e2008_and_a_constant_width_compiles() {
    let changes = "module M {\n    in  x : bits<8>\n    out cs : [bool; 2]\n    comb {\n        for i in 0..2 { cs[i] = x[i : 0][0] }\n    }\n}\n";
    let (_, diags) = check("en", changes);
    let shown: Vec<(&str, &str, &str, &str)> = diags
        .iter()
        .map(|d| {
            (
                d.code.as_str(),
                d.message.as_str(),
                d.label.as_str(),
                d.help.as_str(),
            )
        })
        .collect();
    // 0.1.15'in E2008'i, aynı metin; i = 1'de genişlik 2 (i = 0'da 1).
    assert_eq!(
        shown,
        [(
            "E2008",
            "range bounds must be compile-time constants",
            "non-constant bound",
            "use x[i +: WIDTH] for a variable index"
        )],
        "{diags:#?}"
    );
    assert_eq!(
        iteration_notes(&diags[0]),
        ["in the unrolled 'for' iteration i = 1"]
    );
    // Parça seçiminin genişliği de.
    let part = "module M {\n    in  x : bits<8>\n    out cs : [bool; 2]\n    comb {\n        for i in 0..2 { cs[i] = x[0 +: i + 1][0] }\n    }\n}\n";
    let (_, diags) = check("en", part);
    let shown: Vec<(&str, &str)> = diags
        .iter()
        .map(|d| (d.code.as_str(), d.message.as_str()))
        .collect();
    assert_eq!(
        shown,
        [("E2008", "part-select width must be a compile-time constant")],
        "{diags:#?}"
    );
    // Sabit genişlik: tanı yok (aralık da parça seçimi de).
    for body in [
        "for i in 0..2 { cs[i] = x[i + 3 : i][0] }",
        "for i in 0..2 { cs[i] = x[i +: 4][0] }",
    ] {
        let src = format!(
            "module M {{\n    in  x : bits<8>\n    out cs : [bool; 2]\n    comb {{\n        {body}\n    }}\n}}\n"
        );
        assert!(code_messages(&src).is_empty(), "{src}");
    }
}

#[test]
fn a_type_that_reads_the_loop_variable_is_e2021_in_both_languages() {
    let src = std::fs::read_to_string(
        root().join("tests/ui/fail/6323_block_for_type_width_reads_loop_variable.volt"),
    )
    .expect("okunmalı");
    let (exit, diags) = check("en", &src);
    assert_eq!(exit, Some(1));
    assert_eq!(diags.len(), 1, "{diags:#?}");
    let d = &diags[0];
    assert_eq!(d.code, "E2021");
    assert_eq!(d.message, "expected a constant expression");
    assert_eq!(d.under, "i");
    assert_eq!(
        d.label,
        "the loop variable 'i' of a 'for' in a block changes from one iteration to the next"
    );
    assert_eq!(
        d.help,
        "use a width that does not depend on 'i', or write the 'for' at module level, \
         where each iteration declares its own signal"
    );
    assert!(
        d.notes.contains(&(
            "reason".to_string(),
            "a type in the body of a 'for' inside 'comb' or 'on' has one width for every iteration"
                .to_string()
        )),
        "{d:#?}"
    );
    let (_, tr) = check("tr", &src);
    let d = &tr[0];
    assert_eq!(d.message, "sabit ifade bekleniyor");
    assert_eq!(
        d.label,
        "blok içindeki 'for'un 'i' değişkeni yinelemeden yinelemeye değişir"
    );
    assert_eq!(
        d.help,
        "'i'ye bağlı olmayan bir genişlik yazın ya da 'for'u modül düzeyine alın; \
         orada her yineleme kendi sinyalini bildirir"
    );
    assert!(
        d.notes.contains(&(
            "reason".to_string(),
            "'comb' ya da 'on' içindeki 'for'un gövdesindeki bir tipin her yinelemede tek genişliği vardır"
                .to_string()
        )),
        "{d:#?}"
    );
}

#[test]
fn every_size_that_reads_the_loop_variable_is_e2021() {
    // `bits<>`, `sint<>`, dizi uzunluğu (bildirimde ve tipsiz `let`'in
    // tekrar literalinde) ve `as`'ın hedefi. Döngü değişkenini okumayan
    // tip ve modül düzeyi `for` tanı almaz.
    for (decl, line) in [
        (
            "    out ys : [u8; 2]",
            "let t : bits<i + 1> = 0 as bits<i + 1>\n            ys[i] = x",
        ),
        (
            "    out ys : [u8; 2]",
            "let t : sint<i + 2> = 0\n            ys[i] = x",
        ),
        (
            "    out ys : [u8; 2]",
            "let t : [u8; i + 1] = [x; i + 1]\n            ys[i] = t[0]",
        ),
        (
            "    out ys : [u8; 2]",
            "let t = [x; i + 1]\n            ys[i] = t[0]",
        ),
        ("    out ys : [u8; 2]", "ys[i] = (x as uint<i + 8>) as u8"),
    ] {
        let src = format!(
            "module M {{\n    in  x : u8\n{decl}\n    comb {{\n        for i in 0..2 {{\n            {line}\n        }}\n    }}\n}}\n"
        );
        let codes: BTreeSet<String> = check("en", &src).1.into_iter().map(|d| d.code).collect();
        assert!(codes.contains("E2021"), "{src}\n{codes:?}");
    }
    let fine = "module M {\n    in  x : u8\n    out ys : [u8; 2]\n    comb {\n        for i in 0..2 {\n            let t : uint<8> = x >> i\n            ys[i] = t\n        }\n    }\n}\n";
    assert!(code_messages(fine).is_empty(), "{:#?}", check("en", fine).1);
    let module_level = "module M {\n    in  x : u8\n    out ys : [u8; 2]\n    for i in 0..2 {\n        let t : uint<i + 1> = 1\n        ys[i] = x + (t as u8)\n    }\n}\n";
    assert!(
        code_messages(module_level).is_empty(),
        "{:#?}",
        check("en", module_level).1
    );
}

// ═══ tests/ui/pass/6311..6313: Verilator'da değerler ═════════════════

#[test]
fn ui_pass_631_designs_read_the_values_computed_by_hand_in_verilator() {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    for (name, tests) in [
        ("6311_block_for_constant_width_range.volt", 2),
        ("6312_block_for_negative_bound.volt", 1),
        ("6313_block_for_shift_register.volt", 1),
    ] {
        let dir = temp_dir();
        std::fs::copy(root().join("tests/ui/pass").join(name), dir.join(name)).expect("kopya");
        let out = Command::new(env!("CARGO_BIN_EXE_volt"))
            .env("VOLT_TOOL_BACKEND", "local")
            .env("VOLT_LANG", "en")
            .env("NO_COLOR", "1")
            .current_dir(&dir)
            .args(["test", name, "--target-dir", "build"])
            .output()
            .expect("volt test");
        let text = format!(
            "{}\n--- stderr\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        // CI günlüğünde testin Verilator'da koştuğu görünsün.
        eprintln!("--- volt test (block_for_iteration_tests, ui/pass/{name})\n{text}");
        assert!(out.status.success(), "{name}\n{text}");
        assert!(
            text.contains(&format!("{tests} passed; 0 failed")),
            "{name}\n{text}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// ═══ Döngü durumu yinelemeler ve döngüler arasında sızmıyor ═════════
//
// Bu testler 5edfa78a'nın mutasyon kapısının kaçırdığı mutantları
// öldürür (koşu 48372554165, ADR-0109 §4 B). Beklenen kodlar ve notlar
// aynı ADR'lerden ve yukarıdaki testlerin biçiminden elle yazıldı.

/// Tanıların (kod, ileti) çiftleri, sıralı.
fn sorted_code_messages(src: &str) -> Vec<(String, String)> {
    let mut got = code_messages(src);
    got.sort();
    got
}

#[test]
fn a_narrowing_cast_takes_the_w2016_away_inside_and_before_the_loop() {
    // `(a * b - a)` (i32) 33 bitte hesaplanır; `as i32` alt 32 biti okur,
    // W2016 geri alınır (ADR-0116 Karar 2.3): döngüden önce de, döngünün
    // her yinelemesinde de. Daraltmanın W2010'u kalır: döngüden önce bir,
    // döngüde iki yinelemede bir (katlanmış). Gövdenin öteki satırı i = 0'da
    // -2, i = 1'de -1 ile kayar: iki E2024 (ADR-0149 Karar 6), ikisi de
    // kalır.
    let src = "module M {\n    in  a : i32\n    in  b : i32\n    in  x : u8\n    out p : bool\n    out q : bool\n    out y : u8\n    comb {\n        p = (a * b - a) as i32 == 3\n        q = false\n        y = 0\n        for i in 0..2 {\n            if (a * b - a) as i32 == 3 { q = true }\n            y = x >> (i - 2)\n        }\n    }\n}\n";
    assert_eq!(
        sorted_code_messages(src),
        [
            ("E2024".to_string(), "invalid shift amount: -1".to_string()),
            ("E2024".to_string(), "invalid shift amount: -2".to_string()),
            (
                "W2010".to_string(),
                "33-bit → 32-bit narrowing, upper bits are truncated".to_string()
            ),
            (
                "W2010".to_string(),
                "33-bit → 32-bit narrowing, upper bits are truncated".to_string()
            ),
        ],
        "{:#?}",
        check("en", src).1
    );
}

#[test]
fn a_width_that_changes_with_the_outer_loop_is_e2008_in_the_inner_loop() {
    // `x[i : 0]` iç döngünün gövdesinde: genişliği dış döngünün i'siyle
    // değişir (i = 0'da 1, i = 1'de 2): E2008 (ADR-0172), iç döngü her dış
    // yinelemede yeniden başlasa da.
    let src = "module M {\n    in  x : bits<8>\n    out cs : [bool; 4]\n    comb {\n        for i in 0..2 {\n            for j in 0..2 { cs[i * 2 + j] = x[i : 0][0] }\n        }\n    }\n}\n";
    let codes: Vec<String> = check("en", src).1.into_iter().map(|d| d.code).collect();
    assert_eq!(codes, ["E2008"], "{:#?}", check("en", src).1);
}

/// `y = x >> (<amount>)` iki iç içe blok içi döngünün gövdesinde.
fn nested_shift(outer: &str, inner: &str, amount: &str) -> String {
    format!(
        "module M {{\n    in  x : u8\n    out y : u8\n    comb {{\n        y = 0\n        for i in {outer} {{\n            for j in {inner} {{ y = x >> ({amount}) }}\n        }}\n    }}\n}}\n"
    )
}

#[test]
fn the_budget_counts_iterations_of_loops_that_do_not_start_at_zero() {
    // Yineleme sayısı `e - s`'dir (ADR-0172 Karar 6): 100..101 bir,
    // 0..400 dört yüz yineleme, çarpım 400, bütçenin içinde. j = 0'da miktar
    // -1: E2024.
    let (_, diags) = check("en", &nested_shift("100..101", "0..400", "j - 1"));
    let shifts: Vec<(&str, Vec<&str>)> = diags
        .iter()
        .filter(|d| d.code == "E2024")
        .map(|d| (d.message.as_str(), iteration_notes(d)))
        .collect();
    assert_eq!(
        shifts,
        [(
            "invalid shift amount: -1",
            vec!["in the unrolled 'for' iteration i = 100, j = 0"]
        )],
        "{diags:#?}"
    );
    // 30000..30001 bir yinelemedir, açma sınırının (4096) ve bütçenin
    // içinde: 0..2 ile çarpım 2. j = 30000'de miktar -1.
    let (_, diags) = check("en", &nested_shift("0..2", "30000..30001", "j - 30001"));
    let shifts: Vec<(&str, Vec<&str>)> = diags
        .iter()
        .filter(|d| d.code == "E2024")
        .map(|d| (d.message.as_str(), iteration_notes(d)))
        .collect();
    assert_eq!(
        shifts,
        [(
            "invalid shift amount: -1",
            vec!["reported once; occurs in 2 unrolled 'for' iterations (i = 0..1, j = 30000)"]
        )],
        "{diags:#?}"
    );
}

#[test]
fn a_nest_over_the_budget_is_rejected_and_its_elements_stay_driven() {
    // 256 × 256 = 65 536 bütçeyi aşar: küme E2027 alır (ADR-0174), gövdesi
    // değerlerle denetlenmez. 0.1.16'da iç döngü değişkeni değersiz, bir
    // kez denetleniyordu ve `j + 1`'in E2010'u yalnız "in the iteration
    // j = 255" notuyla veriliyordu; artık küme bütçenin içine inince
    // verilir.
    let src = "module M {\n    out y : u8\n    comb {\n        y = 0\n        for i in 0..256 {\n            for j in 0..256 { y = j + 1 }\n        }\n    }\n}\n";
    let codes: Vec<String> = check("en", src).1.into_iter().map(|d| d.code).collect();
    assert_eq!(codes, ["E2027"], "{:#?}", check("en", src).1);
    // Reddedilen kümenin sürücüleri kaydedilir: `ys[j]` j'nin sınırlarındaki
    // elemanları sürer (0..255). 256. eleman hiç sürülmez: E4012, kümenin
    // bütçesinden bağımsız (modül düzeyi `for`'daki gibi). 256 elemanlı
    // dizide kaskad yoktur, yalnız E2027.
    let src = |len: u32| {
        format!("module M {{\n    in  x : u8\n    out ys : [u8; {len}]\n    comb {{\n        for i in 0..256 {{\n            for j in 0..256 {{ ys[j] = x }}\n        }}\n    }}\n}}\n")
    };
    let codes: Vec<String> = check("en", &src(257))
        .1
        .into_iter()
        .map(|d| d.code)
        .collect();
    assert_eq!(codes, ["E2027", "E4012"], "{:#?}", check("en", &src(257)).1);
    let codes: Vec<String> = check("en", &src(256))
        .1
        .into_iter()
        .map(|d| d.code)
        .collect();
    assert_eq!(codes, ["E2027"], "{:#?}", check("en", &src(256)).1);
}

#[test]
fn an_inner_loop_left_empty_by_the_outer_value_has_no_value_from_before() {
    // İç döngü 0..(2 - i): i = 0'da j 0..1, i = 1'de j 0, i = 2'de boş.
    // j = 0'da miktar -1: iki yinelemede, (0, 0) ve (1, 0). Boş döngünün
    // gövdesi değersiz denetlenir (ADR-0172); önceki dış yinelemenin j'si
    // ona geçmez.
    let (_, diags) = check("en", &nested_shift("0..3", "0..(2 - i)", "j - 1"));
    let shifts: Vec<(&str, Vec<&str>)> = diags
        .iter()
        .filter(|d| d.code == "E2024")
        .map(|d| (d.message.as_str(), iteration_notes(d)))
        .collect();
    assert_eq!(
        shifts,
        [(
            "invalid shift amount: -1",
            vec!["reported once; occurs in 2 unrolled 'for' iterations (i = 0..1, j = 0)"]
        )],
        "{diags:#?}"
    );
}

// ═══ Değersiz değişkenin değerleri: artan sıra ve ilk hatada durma ═══
//
// Açma sınırını (4096) aşan döngünün değişkeni değersizdir: literal ifadesi
// değişkenin her değeriyle denetlenir, ilk sığmayan değerde durur ve onu
// adlandırır (`for_each_assignment`). Kümenin bileşim bütçesi (ADR-0174)
// böyle bir döngüyü de sayar: iki iç içe 4096 üstü döngü en az 4097²
// bileşimdir ve E2027 alır, bu yüzden bir ifadede en çok bir değersiz
// değişken gezilir. İki değişkenin gezilme sırası (son değişken en hızlı)
// gezme fonksiyonunun birim testindedir (`literal_fold.rs`,
// `value_less_variables_are_walked_last_fastest_and_stop_at_the_first_misfit`).
// Önce bu test iki iç içe `0..5000` döngüsüyle kuruluyordu.

#[test]
fn a_value_less_variable_is_walked_upward_and_stops_at_the_first_misfit() {
    // `i - 1` u8'e i = 0'da (-1) ve i = 257..4999'da (256..4998) sığmaz.
    // Artan sırada ilk sığmayan i = 0'dır; azalan sırada i = 4999,
    // durmasaydı son sığmayan i = 4999 adlandırılırdı.
    let src = "module M {\n    out y : u8\n    comb {\n        y = 0\n        for i in 0..5000 { y = i - 1 }\n    }\n}\n";
    let (_, diags) = check("en", src);
    let e2010: Vec<(&str, Vec<&str>)> = diags
        .iter()
        .filter(|d| d.code == "E2010")
        .map(|d| (d.message.as_str(), iteration_notes(d)))
        .collect();
    assert_eq!(
        e2010,
        [(
            "literal expression evaluates to -1, which does not fit in type u8 (0..=255)",
            vec!["in the iteration i = 0"]
        )],
        "{diags:#?}"
    );
}

/// Kümenin ortasındaki boş döngü (`0..0`) çarpıma girmez: gövdesi bir kez
/// denetlenir ve içindeki döngüler dış döngülerin çarpımıyla sayılır
/// (ADR-0174 §1). `i` 256 değeriyle, boş `e`'nin gövdesi her `i` için bir
/// kez, içindeki `j` 256 değeriyle denetlenir: 65 536 bileşim, E2027.
/// Boş döngü 0 ile çarpılsaydı altındaki küme hiç sayılmaz, 65 536 gövde
/// denetimi bütçesiz kalırdı (gate run 48840864649).
#[test]
fn an_empty_loop_inside_a_nest_keeps_the_count_of_the_loops_around_it() {
    let src = |inner: &str| {
        format!(
            "module M {{\n    in  x : u32\n    out y : u32\n    comb {{\n        y = 0\n        for i in 0..256 {{\n            for e in 0..0 {{\n                for j in 0..{inner} {{ y = x }}\n            }}\n        }}\n    }}\n}}\n"
        )
    };
    assert_eq!(
        code_messages(&src("256")),
        [(
            "E2027".to_string(),
            "the nested loops 'for i', 'for j' unroll 65536 combinations, the limit is 65535"
                .to_string()
        )]
    );
    assert_eq!(code_messages(&src("255")), Vec::<(String, String)>::new());
}

/// Döngü değişkeninin `as`'ı (#652) yinelemenin değeriyle hesaplanır:
/// literal aritmetiği değişkenin değerini `loop_values`'tan okur, değeri
/// bağlı olmayan değişkende hesap yoktur. Reddedilen kümenin gövdesi
/// değer bağlanmadan denetlenir ve tanıları atılır (ADR-0174): 4096 × 16
/// kümede `(j + 14) as u4` yalnız E2027 alır, ne W2010 ne E2005. Bütçenin
/// hemen altındaki 4095 × 16 kümede aynı cast j = 2..15'te (16..29) u4'e
/// sığmaz ve W2010 alır, E2005 almaz.
#[test]
fn a_cast_of_the_loop_variable_is_not_evaluated_in_a_rejected_nest() {
    let src = |outer: u32| {
        format!(
            "module M {{\n    out a : u4\n    comb {{\n        a = 0 as u4\n        for i in 0..{outer} {{\n            for j in 0..16 {{ a = (j + 14) as u4 }}\n        }}\n    }}\n}}\n"
        )
    };
    let codes = |outer: u32| -> Vec<String> {
        check("en", &src(outer))
            .1
            .into_iter()
            .map(|d| d.code)
            .collect()
    };
    assert_eq!(codes(4096), ["E2027"]);
    let below = codes(4095);
    assert!(below.iter().any(|c| c == "W2010"), "{below:?}");
    assert!(
        below.iter().all(|c| c == "W2010"),
        "bütçenin altında yalnız W2010 beklenir: {below:?}"
    );
}

#[test]
fn two_nested_value_less_loops_are_past_the_budget() {
    // Önceki sıra testinin kurulumu (iki iç içe `0..5000`): 25 000 000
    // bileşim, E2027 (ADR-0174); gövde gezilmez, E2010 yok.
    for expr in ["i - j", "j - i"] {
        let src = format!(
            "module M {{\n    out y : u8\n    comb {{\n        y = 0\n        for i in 0..5000 {{\n            for j in 0..5000 {{ y = {expr} }}\n        }}\n    }}\n}}\n"
        );
        assert_eq!(
            code_messages(&src),
            [(
                "E2027".to_string(),
                "the nested loops 'for i', 'for j' unroll 25000000 combinations, the limit is 65535"
                    .to_string()
            )],
            "{expr}"
        );
    }
}

// ═══ Kümenin bileşim bütçesi: E2027 (ADR-0174, #643, #645) ═══════════

/// `tests/ui/fail/6431`–`6435` (#643) ve `6451` (#645): her işaretli satır
/// ve başka tanı yok. 6431–6433 ve 6451 bütçeyi aşar (E2027, bir kez, aşan
/// döngünün başlığında); 6434 (65 280) ve 6435 (65 535) bütçenin içindedir,
/// gövde her değerle denetlenir (E2006).
#[test]
fn ui_fail_643_and_645_files_report_each_marked_line_and_nothing_else() {
    let dir = root().join("tests/ui/fail");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("ui/fail")
        .map(|e| e.expect("girdi").path())
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            (name.starts_with("643") || name.starts_with("645")) && name.contains("_block_for_")
        })
        .collect();
    files.sort();
    assert_eq!(files.len(), 6, "6431..6435, 6451: {files:?}");
    for file in files {
        let src = std::fs::read_to_string(&file).expect("okunmalı");
        let header: BTreeSet<&str> = src
            .lines()
            .map_while(|l| l.strip_prefix("//~ "))
            .map(str::trim)
            .collect();
        let mut want = marked(&src);
        let (exit, diags) = check("en", &src);
        let mut found: Vec<(u64, String)> =
            diags.iter().map(|d| (d.line, d.message.clone())).collect();
        want.sort();
        found.sort();
        assert_eq!(found, want, "{}\n{diags:#?}", file.display());
        let codes: BTreeSet<&str> = diags.iter().map(|d| d.code.as_str()).collect();
        assert_eq!(codes, header, "{}", file.display());
        assert_eq!(exit, Some(1), "{}", file.display());
    }
}

/// `tests/ui/pass/6431` (65 280 bileşim) ve `6432` (tam 65 535) tanısız
/// derlenir.
#[test]
fn ui_pass_643_nests_within_the_budget_compile_clean() {
    for name in [
        "6431_block_for_nest_below_budget.volt",
        "6432_block_for_nest_at_the_budget.volt",
    ] {
        let src =
            std::fs::read_to_string(root().join("tests/ui/pass").join(name)).expect("okunmalı");
        let (exit, diags) = check("en", &src);
        assert!(diags.is_empty(), "{name}: {diags:#?}");
        assert_eq!(exit, Some(0), "{name}");
    }
}

/// E2027'nin parçaları (ADR-0125): ne oldu (döngüler ve bileşim sayısı,
/// etiket aşan döngünün başlığında), neden, ne yapılabilir; iki dilde.
#[test]
fn the_nest_e2027_says_what_why_and_what_to_do_in_both_languages() {
    let src = "module M {\n    in  x : u32\n    out a : u32\n    comb {\n        for i in 0..4096 {\n            for j in 0..16 { a = x >> (j - 1) }\n        }\n    }\n}\n";
    for (lang, message, label, help, reason) in [
        (
            "en",
            "the nested loops 'for i', 'for j' unroll 65536 combinations, the limit is 65535",
            "too many combinations",
            "narrow the ranges, split the loop into smaller loops, or split the design into smaller modules",
            "the body of a 'for' inside 'comb' or 'on' is checked once for each combination of loop values, up to the unrolling budget of a module-level 'for'",
        ),
        (
            "tr",
            "iç içe 'for i', 'for j' döngüleri 65536 bileşime açılıyor, sınır 65535",
            "çok fazla bileşim",
            "aralıkları daraltın, döngüyü daha küçük döngülere bölün ya da tasarımı daha küçük modüllere bölün",
            "'comb' ya da 'on' içindeki 'for'un gövdesi döngü değerlerinin her bileşimi için bir kez denetlenir; sınır modül düzeyi 'for' açılımının bütçesidir",
        ),
    ] {
        let (exit, diags) = check(lang, src);
        assert_eq!(exit, Some(1), "{lang}");
        assert_eq!(diags.len(), 1, "{lang}: {diags:#?}");
        let d = &diags[0];
        assert_eq!(
            (d.code.as_str(), d.line, d.message.as_str(), d.label.as_str(), d.under.as_str()),
            ("E2027", 6, message, label, "j in 0..16"),
            "{lang}"
        );
        assert_eq!(d.help, help, "{lang}");
        let reasons: Vec<&str> = d
            .notes
            .iter()
            .filter(|(k, _)| k != "note")
            .map(|(_, t)| t.as_str())
            .collect();
        assert_eq!(reasons, [reason], "{lang}: {d:#?}");
        assert!(iteration_notes(d).is_empty(), "{lang}: {d:#?}");
        assert!(d.secondary.is_empty(), "{lang}: {d:#?}");
    }
}

/// `volt build` aynı E2027'yi verir ve SV yazmaz: üretici reddedilen
/// kümeyi açmaz (tip denetiminin hatası üretimden önce durdurur). Aynı
/// küme modül düzeyinde de E2027 alır (açılım bütçesi).
#[test]
fn build_reports_the_same_e2027_and_writes_no_systemverilog() {
    let src = "module M {\n    in  x : u32\n    out a : u32\n    comb {\n        for i in 0..4096 {\n            for j in 0..16 { a = x >> (j - 1) }\n        }\n    }\n}\n";
    let dir = temp_dir();
    std::fs::write(dir.join("m.volt"), src).expect("yazılmalı");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .current_dir(&dir)
        .args([
            "--lang",
            "en",
            "build",
            "--format",
            "json",
            "--single-file",
            "--target-dir",
            "out",
            "m.volt",
        ])
        .output()
        .expect("volt çalışmalı");
    let env: Value = serde_json::from_slice(&out.stdout).expect("json");
    let built: Vec<(String, String)> = env["diagnostics"]
        .as_array()
        .expect("tanılar")
        .iter()
        .map(|d| {
            (
                d["code"].as_str().unwrap_or_default().to_string(),
                d["message"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    let rtl = dir.join("out").join("rtl");
    let rtl_exists = rtl.exists();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(built, code_messages(src));
    assert_eq!(
        built,
        [(
            "E2027".to_string(),
            "the nested loops 'for i', 'for j' unroll 65536 combinations, the limit is 65535"
                .to_string()
        )]
    );
    assert!(!rtl_exists, "SV yazılmamalı");
    let module_level = "module M {\n    in  x : u32\n    out y : u32\n    y = x\n    for i in 0..4096 {\n        for j in 0..16 { let t : u32 = x >> (j - 1) }\n    }\n}\n";
    let codes: Vec<String> = code_messages(module_level)
        .into_iter()
        .map(|(c, _)| c)
        .collect();
    assert_eq!(codes, ["E2027"]);
}
