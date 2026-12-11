//! Bağlamı genişlik vermeyen döngü değişkeninin E2005'i (#635).
//!
//! Döngü değişkeni her yinelemede soneksiz bir literaldir (const-eval.md
//! §8; bakımcı kararı 2026-12-09, ADR-0172 §3): `i < 3` iki soneksiz
//! literalin karşılaştırmasıdır ve E2005 alır, döngü dışındaki `1 < 3` gibi.
//! Kural değişmez; değişen tanıdır. 0.1.15 her açılan yineleme için ayrı
//! bir E2005 veriyor, her biri kullanıcının yazmadığı bir literali
//! (`'0'` .. `'7'`) adlandırıyordu: `comb`'da `for i in 0..8 { if i < 3 {
//! … } }` dokuz E2005. Şimdi döngü değişkeninden gelen işlenen için bir
//! kez, değişkeni adlandırarak, modül düzeyi açılımın notuyla (ADR-0068,
//! ADR-0172 §4) verilir; kullanıcının yazdığı literalin tanısı değişmez.
//!
//! Beklenen iletiler, notlar ve sayılar kaynaktan elle yazıldı: döngü
//! değişkeninden gelen her işlenen bir tanı, yazılmış her soneksiz literal
//! bir tanı (bugünkü `1 < 3` biçimi), notun aralığı döngünün aralığı.
//! Help'teki üç kod parçası (ADR-0125 §4) tetikleyiciye uygulanınca
//! derleme temiz biter; tip dönüşümü (`(i as u8)`) #652 ile eklendi.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

fn temp_dir() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("volt-loopwidth-{}-{n}", std::process::id()));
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

/// `volt build`: çıkış kodu, tanı satırları (stderr) ve üretilen SV.
fn build(src: &str) -> (Option<i32>, String, String) {
    let dir = temp_dir();
    std::fs::write(dir.join("m.volt"), src).expect("yazılmalı");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .current_dir(&dir)
        .args(["--lang", "en", "build", "--target-dir", "out", "m.volt"])
        .output()
        .expect("volt çalışmalı");
    let sv = std::fs::read_dir(dir.join("out/rtl"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "sv"))
        .map(|e| std::fs::read_to_string(e.path()).expect("sv"))
        .collect::<Vec<_>>()
        .join("\n");
    let _ = std::fs::remove_dir_all(&dir);
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        sv,
    )
}

const REASON: &str = "in each iteration a loop variable is an unsuffixed integer literal, and an unsuffixed literal takes its width from the operand or target it is used with; here nothing gives it one";

fn help(var: &str) -> String {
    format!(
        "give the other operand a width (e.g. 3u8 instead of 3), cast the loop variable (e.g. ({var} as u8) instead of {var}), or assign the loop variable to a typed let and use the let (e.g. let k : u8 = {var})"
    )
}

const LITERAL_HELP: &str = "assign to a target type or add a suffix (e.g. 42u8)";

fn loop_var(var: &str) -> String {
    format!("cannot determine the width of the loop variable '{var}'")
}

fn literal(value: &str) -> String {
    format!("cannot determine the width of the literal '{value}'")
}

fn once(n: u32, ranges: &str) -> String {
    format!("reported once; occurs in {n} unrolled 'for' iterations ({ranges})")
}

/// Kod satırları `comb { … }` içinde; `y` sekiz elemanlı.
fn comb(body: &str) -> String {
    comb_n(8, body)
}

/// Kod satırları `comb { … }` içinde; `y` `n` elemanlı (her elemanı
/// sürülür, E4002 üretimi durdurmaz).
fn comb_n(n: u32, body: &str) -> String {
    format!("module M {{\n    out y : [bool; {n}]\n    comb {{\n{body}    }}\n}}\n")
}

/// Kod satırları `on clk { … }` içinde.
fn on(body: &str) -> String {
    format!(
        "module M {{\n    in  clk : clock\n    out y : [bool; 8]\n    reg r : [bool; 8] = [false; 8]\n    on clk {{\n{body}    }}\n    y = r\n}}\n"
    )
}

/// Kod satırları modül gövdesinde; `y` sekiz elemanlı.
fn module(body: &str) -> String {
    module_n(8, body)
}

/// Kod satırları modül gövdesinde; `y` `n` elemanlı.
fn module_n(n: u32, body: &str) -> String {
    format!("module M {{\n    out y : [bool; {n}]\n{body}}}\n")
}

/// (ileti, altındaki metin, yineleme notları).
type Row = (String, String, Vec<String>);

/// Tanıların satırları, sırayla.
fn summary(diags: &[Shown]) -> Vec<Row> {
    diags
        .iter()
        .map(|d| {
            (
                d.message.clone(),
                d.under.clone(),
                d.notes
                    .iter()
                    .filter(|(k, _)| k == "note")
                    .map(|(_, t)| t.clone())
                    .collect(),
            )
        })
        .collect()
}

fn s(message: String, under: &str, notes: Vec<String>) -> Row {
    (message, under.to_string(), notes)
}

// ═══ tests/ui/fail/6351, 6352 ════════════════════════════════════════

/// Dosyanın işaretli satırları: `//~^ ERROR <ileti>` bir üstteki kod
/// satırını, `//~| ...` bir önceki işaretin satırını gösterir.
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
        let msg = rest.strip_prefix("ERROR ").expect("ERROR");
        out.push((target, msg.trim().to_string()));
    }
    out
}

#[test]
fn ui_fail_635_files_report_each_marked_line_and_nothing_else() {
    for name in [
        "6351_block_loop_variable_width.volt",
        "6352_module_loop_variable_width.volt",
    ] {
        let src =
            std::fs::read_to_string(root().join("tests/ui/fail").join(name)).expect("okunmalı");
        assert_eq!(src.lines().next(), Some("//~ E2005"), "{name}");
        let mut want = marked(&src);
        let (exit, diags) = check("en", &src);
        let mut found: Vec<(u64, String)> =
            diags.iter().map(|d| (d.line, d.message.clone())).collect();
        want.sort();
        found.sort();
        assert_eq!(found, want, "{name}\n{diags:#?}");
        assert!(
            diags.iter().all(|d| d.code == "E2005"),
            "{name}: {diags:#?}"
        );
        assert_eq!(exit, Some(1), "{name}");
    }
}

// ═══ Bir kez, değişkeni adlandırarak ═════════════════════════════════

#[test]
fn the_loop_variable_diagnostic_has_its_three_parts_and_the_iteration_note() {
    // ADR-0125: ne oldu (ileti ve etiket), neden (reason), ne yapabilirsin
    // (help); not ve ikincil etiket modül düzeyi açılımınki (ADR-0172 §4).
    let src = comb(
        "        for i in 0..8 {\n            y[i] = false\n            if i < 3 { y[i] = true }\n        }\n",
    );
    let (exit, diags) = check("en", &src);
    assert_eq!(exit, Some(1));
    assert_eq!(diags.len(), 2, "{diags:#?}");
    let d = &diags[0];
    assert_eq!(d.code, "E2005");
    assert_eq!(d.line, 6);
    assert_eq!(d.message, loop_var("i"));
    assert_eq!(d.under, "i");
    assert_eq!(d.label, "'i' is an unsuffixed literal in each iteration");
    assert_eq!(d.help, help("i"));
    assert_eq!(
        d.notes,
        [
            ("reason".to_string(), REASON.to_string()),
            ("note".to_string(), once(8, "i = 0..7")),
        ]
    );
    assert_eq!(
        d.secondary,
        [(
            "i in 0..8".to_string(),
            "'for' loop unrolled at compile time here".to_string()
        )]
    );
    // Yazılmış `3`'ün tanısı döngü dışındaki `1 < 3`'ünkiyle aynı biçimde.
    let lit = &diags[1];
    assert_eq!(
        (lit.message.as_str(), lit.under.as_str(), lit.label.as_str()),
        (literal("3").as_str(), "3", "")
    );
    assert_eq!(lit.help, LITERAL_HELP);
    assert!(lit.notes.is_empty() && lit.secondary.is_empty(), "{lit:#?}");
}

#[test]
fn an_expression_of_the_loop_variable_names_the_variable() {
    // `i + 1` her yinelemede katlanır (1..8); tanı değeri değil değişkeni
    // adlandırır, etiket ifadenin altındadır.
    for src in [
        comb("        for i in 0..8 {\n            y[i] = i + 1 < 3\n        }\n"),
        module("    for i in 0..8 {\n        y[i] = i + 1 < 3\n    }\n"),
    ] {
        let (_, diags) = check("en", &src);
        let d = diags
            .iter()
            .find(|d| d.under == "i + 1")
            .unwrap_or_else(|| panic!("{diags:#?}"));
        assert_eq!(
            d.message,
            "cannot determine the width of an expression built from the loop variable 'i'"
        );
        assert_eq!(d.label, "computed from 'i' in each iteration");
        assert_eq!(d.help, help("i"));
        assert_eq!(diags.len(), 2, "{diags:#?}");
    }
}

#[test]
fn an_expression_of_two_loop_variables_names_both() {
    // `i - j - 1` iki değişkenle kurulur; (0, 0)'da -1: ayrıştırıcı negatif
    // sonucu katlamaz, üretici katlar (`fold_literal_arith`).
    for src in [
        comb_n(
            4,
            "        for i in 0..2 {\n            for j in 0..2 {\n                y[i * 2 + j] = i - j - 1 < 3\n            }\n        }\n",
        ),
        module_n(
            4,
            "    for i in 0..2 {\n        for j in 0..2 {\n            y[i * 2 + j] = i - j - 1 < 3\n        }\n    }\n",
        ),
    ] {
        let (_, diags) = check("en", &src);
        let d = diags
            .iter()
            .find(|d| d.under == "i - j - 1")
            .unwrap_or_else(|| panic!("{diags:#?}"));
        assert_eq!(
            d.message,
            "cannot determine the width of an expression built from the loop variables 'i', 'j'"
        );
        assert_eq!(d.label, "computed from 'i', 'j' in each iteration");
        assert_eq!(
            summary(&diags),
            [
                s(
                    d.message.clone(),
                    "i - j - 1",
                    vec![once(4, "i = 0..1, j = 0..1")]
                ),
                s(
                    literal("3"),
                    "3",
                    if src.contains("comb") {
                        vec![]
                    } else {
                        vec![once(4, "i = 0..1, j = 0..1")]
                    }
                ),
            ],
            "{diags:#?}"
        );
    }
}

/// Her biçim (#635'in ölçüm tablosu) üç yerde: blokta `comb` ve `on`,
/// modül düzeyinde. Döngü değişkeninden gelen her işlenen bir tanı, yazılmış
/// her literal bir tanı; 0.1.15'te döngü değişkeni her yineleme için ayrı
/// tanı alıyordu (`i < 3`'te sekiz kez, toplam dokuz).
#[test]
fn every_form_gives_one_diagnostic_per_loop_variable_operand() {
    let all = once(8, "i = 0..7");
    let cases: Vec<(&str, &str, Vec<Row>)> = vec![
        (
            "i < 3",
            "i < 3",
            vec![
                s(loop_var("i"), "i", vec![all.clone()]),
                s(literal("3"), "3", vec![]),
            ],
        ),
        (
            "3 > i",
            "3 > i",
            vec![
                s(literal("3"), "3", vec![]),
                s(loop_var("i"), "i", vec![all.clone()]),
            ],
        ),
        (
            "i == 2",
            "i == 2",
            vec![
                s(loop_var("i"), "i", vec![all.clone()]),
                s(literal("2"), "2", vec![]),
            ],
        ),
        (
            "i + 1 < 3",
            "i + 1 < 3",
            vec![
                s(
                    "cannot determine the width of an expression built from the loop variable 'i'"
                        .to_string(),
                    "i + 1",
                    vec![all.clone()],
                ),
                s(literal("3"), "3", vec![]),
            ],
        ),
    ];
    for (name, cond, want) in cases {
        let block = format!(
            "        for i in 0..8 {{\n            if {cond} {{ y[i] = true }}\n        }}\n"
        );
        let comb_src = comb(&format!(
            "        for i in 0..8 {{ y[i] = false }}\n{block}"
        ));
        let on_src = on(&block.replace("y[i] = true", "r[i] <= true"));
        let module_src = module(&format!(
            "    for i in 0..8 {{\n        y[i] = {cond}\n    }}\n"
        ));
        for (place, src) in [("comb", comb_src), ("on", on_src), ("module", module_src)] {
            let (exit, diags) = check("en", &src);
            assert_eq!(exit, Some(1), "{name} {place}");
            assert!(
                diags.iter().all(|d| d.code == "E2005"),
                "{name} {place}: {diags:#?}"
            );
            let mut want = want.clone();
            if place == "module" {
                // Modül düzeyinde yazılmış literalin kopyaları da katlanır
                // (#635 öncesi de böyleydi, ADR-0068).
                for w in &mut want {
                    w.2 = vec![all.clone()];
                }
            }
            assert_eq!(summary(&diags), want, "{name} {place}: {diags:#?}");
        }
    }
}

#[test]
fn nested_loops_name_each_variable_once() {
    // `i < j`: iki işlenen de döngü değişkeni; her biri bir tanı, not iki
    // değişkenin aralığını söyler.
    let comb_src = comb(
        "        for i in 0..8 {\n            y[i] = false\n            for j in 0..2 {\n                if i < j { y[i] = true }\n            }\n        }\n",
    );
    let (_, diags) = check("en", &comb_src);
    let both = once(16, "i = 0..7, j = 0..1");
    assert_eq!(
        summary(&diags),
        [
            s(loop_var("i"), "i", vec![both.clone()]),
            s(loop_var("j"), "j", vec![both]),
        ]
    );
    let module_src = module(
        "    for i in 0..8 {\n        for j in 0..1 {\n            y[i] = i < j\n        }\n    }\n",
    );
    let (_, diags) = check("en", &module_src);
    let both = once(8, "i = 0..7, j = 0");
    assert_eq!(
        summary(&diags),
        [
            s(loop_var("i"), "i", vec![both.clone()]),
            s(loop_var("j"), "j", vec![both]),
        ]
    );
}

#[test]
fn a_single_iteration_and_a_negative_range_use_the_module_level_note() {
    // Tek yinelemede not o yinelemeyi adlandırır; negatif sınırda aralık
    // negatif değerlerle yazılır.
    for (n, range, index, note) in [
        (
            1,
            "0..1",
            "i",
            "in the unrolled 'for' iteration i = 0".to_string(),
        ),
        (8, "-2..6", "i + 2", once(8, "i = -2..5")),
    ] {
        let comb_src = comb_n(
            n,
            &format!("        for i in {range} {{\n            y[{index}] = i < 3\n        }}\n"),
        );
        let module_src = module_n(
            n,
            &format!("    for i in {range} {{\n        y[{index}] = i < 3\n    }}\n"),
        );
        for src in [comb_src, module_src] {
            let (_, diags) = check("en", &src);
            let d = diags
                .iter()
                .find(|d| d.message == loop_var("i"))
                .unwrap_or_else(|| panic!("{diags:#?}"));
            let notes: Vec<&str> = d
                .notes
                .iter()
                .filter(|(k, _)| k == "note")
                .map(|(_, t)| t.as_str())
                .collect();
            assert_eq!(notes, [note.as_str()], "{src}");
        }
    }
}

#[test]
fn the_diagnostic_comes_where_its_first_copy_was() {
    // Sıra 0.1.15'tekiyle aynı: ilk kopyanın verildiği yer. İkinci döngü
    // değişkeni tanısı ilkinin eklenmesiyle kayan yerine girer.
    let src = comb(
        "        for i in 0..8 {\n            y[i] = false\n            if i < 3 { y[i] = true }\n            if 1 < i { y[i] = true }\n        }\n",
    );
    let (_, diags) = check("en", &src);
    let all = once(8, "i = 0..7");
    assert_eq!(
        summary(&diags),
        [
            s(loop_var("i"), "i", vec![all.clone()]),
            s(literal("3"), "3", vec![]),
            s(literal("1"), "1", vec![]),
            s(loop_var("i"), "i", vec![all]),
        ]
    );
    assert_eq!(
        diags.iter().map(|d| d.line).collect::<Vec<_>>(),
        [6, 6, 7, 7]
    );
}

#[test]
fn two_loops_in_one_block_each_name_their_own_header() {
    let src = comb(
        "        for i in 0..4 {\n            y[i] = i < 3\n        }\n        for k in 4..8 {\n            y[k] = k < 3\n        }\n",
    );
    let (_, diags) = check("en", &src);
    type Loop<'a> = (&'a str, &'a [(String, String)], Vec<&'a str>);
    let loops: Vec<Loop> = diags
        .iter()
        .filter(|d| d.message.contains("loop variable"))
        .map(|d| {
            (
                d.message.as_str(),
                d.secondary.as_slice(),
                d.notes
                    .iter()
                    .filter(|(k, _)| k == "note")
                    .map(|(_, t)| t.as_str())
                    .collect(),
            )
        })
        .collect();
    let here = "'for' loop unrolled at compile time here".to_string();
    assert_eq!(
        loops,
        [
            (
                loop_var("i").as_str(),
                &[("i in 0..4".to_string(), here.clone())][..],
                vec![once(4, "i = 0..3").as_str()]
            ),
            (
                loop_var("k").as_str(),
                &[("k in 4..8".to_string(), here)][..],
                vec![once(4, "k = 4..7").as_str()]
            ),
        ]
    );
}

// ═══ Döngü dışında değişmez ══════════════════════════════════════════

#[test]
fn outside_a_loop_the_literal_diagnostic_is_unchanged() {
    // `1 < 3`: iki tanı, 0.1.15'in biçimi (etiket yok, not yok, help aynı).
    for src in [
        comb_n(
            1,
            "        y[0] = false\n        if 1 < 3 { y[0] = true }\n",
        ),
        module_n(1, "    y[0] = 1 < 3\n"),
    ] {
        let (exit, diags) = check("en", &src);
        assert_eq!(exit, Some(1));
        let got: Vec<(&str, &str, &str, &str, usize, usize)> = diags
            .iter()
            .map(|d| {
                (
                    d.message.as_str(),
                    d.under.as_str(),
                    d.label.as_str(),
                    d.help.as_str(),
                    d.notes.len(),
                    d.secondary.len(),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                (literal("1").as_str(), "1", "", LITERAL_HELP, 0, 0),
                (literal("3").as_str(), "3", "", LITERAL_HELP, 0, 0),
            ],
            "{src}"
        );
    }
}

// ═══ Help'teki kod (ADR-0125 §4) ════════════════════════════════════

/// Help'in üç yolu tetikleyiciye uygulanınca: hata kalmaz, yeni hata ya da
/// uyarı çıkmaz. (1) öteki işlenene genişlik: `3` → `3u8`; (2) döngü
/// değişkenine tip dönüşümü: `i` → `(i as u8)` (#652); (3) döngü
/// değişkeni tipli bir `let`'e: `let k : u8 = i`, koşulda `k`.
#[test]
fn the_help_code_applied_to_the_trigger_compiles_clean() {
    let suffixed = [
        comb("        for i in 0..8 {\n            y[i] = false\n            if i < 3u8 { y[i] = true }\n        }\n"),
        on("        for i in 0..8 {\n            if i < 3u8 { r[i] <= true }\n        }\n"),
        module("    for i in 0..8 {\n        y[i] = i < 3u8\n    }\n"),
        comb("        for i in 0..8 {\n            y[i] = i + 1 < 3u8\n        }\n"),
    ];
    let with_let = [
        comb("        for i in 0..8 {\n            let k : u8 = i\n            y[i] = k < 3\n        }\n"),
        on("        for i in 0..8 {\n            let k : u8 = i\n            if k < 3 { r[i] <= true }\n        }\n"),
        module("    for i in 0..8 {\n        let k : u8 = i\n        y[i] = k < 3\n    }\n"),
        // İki değişken: birini `let`'e almak ötekine genişlik verir.
        comb("        for i in 0..8 {\n            y[i] = false\n            for j in 0..2 {\n                let k : u8 = i\n                if k < j { y[i] = true }\n            }\n        }\n"),
        comb("        for i in 0..8 {\n            let k : u8 = i\n            y[i] = k + 1 < 3\n        }\n"),
    ];
    let cast = [
        comb("        for i in 0..8 {\n            y[i] = false\n            if (i as u8) < 3 { y[i] = true }\n        }\n"),
        on("        for i in 0..8 {\n            if (i as u8) < 3 { r[i] <= true }\n        }\n"),
        module("    for i in 0..8 {\n        y[i] = (i as u8) < 3\n    }\n"),
        comb("        for i in 0..8 {\n            y[i] = (i as u8) + 1 < 3\n        }\n"),
        // İki değişken: birine tip dönüşümü ötekine genişlik verir.
        comb("        for i in 0..8 {\n            y[i] = false\n            for j in 0..2 {\n                if (i as u8) < j { y[i] = true }\n            }\n        }\n"),
    ];
    for src in suffixed.iter().chain(&cast).chain(&with_let) {
        let (exit, diags) = check("en", src);
        assert_eq!((exit, diags.len()), (Some(0), 0), "{src}\n{diags:#?}");
        let (exit, stderr, sv) = build(src);
        assert_eq!(exit, Some(0), "{src}\n{stderr}");
        assert!(sv.contains("module M"), "{src}\n{sv}");
    }
}

// ═══ Türkçe metin ═══════════════════════════════════════════════════

#[test]
fn the_turkish_text_has_the_same_parts() {
    let src = comb(
        "        for i in 0..8 {\n            y[i] = false\n            if i < 3 { y[i] = true }\n        }\n",
    );
    let (_, diags) = check("tr", &src);
    let d = &diags[0];
    assert_eq!(d.message, "'i' döngü değişkeninin genişliği belirlenemiyor");
    assert_eq!(d.label, "'i' her yinelemede soneksiz bir literal");
    assert_eq!(
        d.help,
        "öteki işlenene bir genişlik verin (ör. 3 yerine 3u8), döngü değişkenine tip dönüşümü uygulayın (ör. i yerine (i as u8)) ya da döngü değişkenini tipli bir let'e atayıp let'i kullanın (ör. let k : u8 = i)"
    );
    assert_eq!(
        d.notes,
        [
            (
                "reason".to_string(),
                "döngü değişkeni her yinelemede soneksiz bir tamsayı literalidir; soneksiz literal genişliğini birlikte kullanıldığı işlenenden ya da hedeften alır, burada genişlik veren bir şey yok".to_string()
            ),
            (
                "note".to_string(),
                "bir kez raporlandı; 8 açılmış 'for' yinelemesinde geçiyor (i = 0..7)".to_string()
            ),
        ]
    );
    assert_eq!(
        d.secondary,
        [(
            "i in 0..8".to_string(),
            "'for' döngüsü burada derleme zamanında açıldı".to_string()
        )]
    );
    let expr = check(
        "tr",
        &module_n(
            4,
            "    for i in 0..2 {\n        for j in 0..2 {\n            y[i * 2 + j] = i + j + 1 < 3\n        }\n    }\n",
        ),
    )
    .1;
    let messages: Vec<(&str, &str)> = expr
        .iter()
        .map(|d| (d.message.as_str(), d.label.as_str()))
        .collect();
    assert_eq!(
        messages[0],
        (
            "'i', 'j' döngü değişkenleriyle kurulan ifadenin genişliği belirlenemiyor",
            "her yinelemede 'i', 'j' ile hesaplanıyor"
        ),
        "{expr:#?}"
    );
    let one = check(
        "tr",
        &module("    for i in 0..8 {\n        y[i] = i + 1 < 3\n    }\n"),
    )
    .1;
    assert_eq!(
        one[0].message,
        "'i' döngü değişkeniyle kurulan ifadenin genişliği belirlenemiyor"
    );
}
