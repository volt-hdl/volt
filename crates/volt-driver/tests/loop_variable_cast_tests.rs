//! Blok içi `for`'da döngü değişkeninin `as`'ı (#652).
//!
//! Döngü değişkeni her yinelemede soneksiz bir literaldir (const-eval.md
//! §8; bakımcı kararı 2026-12-09); soneksiz literalin `as`'ı literalin
//! değerini hedef genişlikte alır (type-inference.md §3.6), `3 as u8` gibi.
//! Modül düzeyi `for` bunu yapıyordu (ayrıştırıcı değişkenin yerine literali
//! koyar, ADR-0056); `comb` ve `on` içindeki `for` ise `(i as u8) < 3` için
//! iki E2005 veriyordu ("cannot determine the width of the cast source" ve
//! döngü değişkeninin E2005'i). Şimdi blok içi `for` modül düzeyindekiyle
//! aynı tanıları alır: hedefe sığan değer tanısız, sığmayan değer her
//! yinelemesinde W2010 (ADR-0115), `bool` hedefi E2009.
//!
//! Beklenen tanılar elle yazıldı (kurallar yukarıda); modül düzeyi biçim
//! yalnız karşılaştırmanın öteki yanıdır. Değerler `tests/ui/pass/652_*`
//! dosyasında elle hesaplandı ve Verilator'da okunur.

mod tools;

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

fn temp_dir() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("volt-loopcast-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    dir
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Bir tanının satırdan bağımsız parçaları ve satırı.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    code: String,
    severity: String,
    line: u64,
    message: String,
    help: String,
    /// (tür, metin) çiftleri.
    notes: Vec<(String, String)>,
}

/// `volt --lang en check --format json`: çıkış kodu ve tanılar.
fn check(src: &str) -> (Option<i32>, Vec<Shown>) {
    let dir = temp_dir();
    std::fs::write(dir.join("m.volt"), src).expect("yazılmalı");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .current_dir(&dir)
        .args(["--lang", "en", "check", "--format", "json", "m.volt"])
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
            let primary = spans
                .iter()
                .find(|s| s["primary"] == true)
                .expect("birincil etiket");
            Shown {
                code: text(&d["code"]),
                severity: text(&d["severity"]),
                line: primary["start"]["line"].as_u64().expect("satır"),
                message: text(&d["message"]),
                help: text(&d["help"]),
                notes: d["notes"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(|n| (text(&n["kind"]), text(&n["text"])))
                    .collect(),
            }
        })
        .collect();
    (out.status.code(), diags)
}

/// Satırı atılmış tanı: (kod, ileti, notlar).
type Row = (String, String, Vec<(String, String)>);

fn rows(diags: &[Shown]) -> Vec<Row> {
    diags
        .iter()
        .map(|d| (d.code.clone(), d.message.clone(), d.notes.clone()))
        .collect()
}

/// Bir biçim: (çıkışın eleman tipi, eleman sayısı, döngü başlığı, atama;
/// `{d}` hedefin adı).
type Form = (&'static str, u32, &'static str, &'static str);

/// `for`'un `comb` içinde, `on` içinde ve modül düzeyinde yazıldığı üç
/// kaynak.
fn three(form: Form) -> [String; 3] {
    let (ty, n, head, stmt) = form;
    let comb = format!(
        "module M {{\n    out y : [{ty}; {n}]\n    comb {{\n        {head} {{\n            {}\n        }}\n    }}\n}}\n",
        stmt.replace("{d}", "y")
    );
    let reset = if ty == "bool" {
        "false".to_string()
    } else {
        format!("0 as {ty}")
    };
    let on = format!(
        "module M {{\n    in  clk : clock\n    out y : [{ty}; {n}]\n    reg r : [{ty}; {n}] = [{reset}; {n}]\n    on clk {{\n        {head} {{\n            {}\n        }}\n    }}\n    y = r\n}}\n",
        stmt.replace("{d}", "r").replacen(" = ", " <= ", 1)
    );
    let module = format!(
        "module M {{\n    out y : [{ty}; {n}]\n    {head} {{\n        {}\n    }}\n}}\n",
        stmt.replace("{d}", "y")
    );
    [comb, on, module]
}

/// Hedefe sığan biçimler: üç konumda da tanısız derlenir. 0.1.16'da blok
/// içi her biçim iki E2005 alıyordu (iç içe biçim dört).
const FITTING: &[Form] = &[
    ("bool", 8, "for i in 0..8", "{d}[i] = (i as u8) < 3"),
    ("u4", 8, "for i in 0..8", "{d}[i] = (i as u4) + 1"),
    ("i8", 8, "for i in 0..8", "{d}[i] = (i as i8) - 4"),
    ("bits<3>", 8, "for i in 0..8", "{d}[i] = i as bits<3>"),
    ("i8", 8, "for i in -4..4", "{d}[i + 4] = i as i8"),
    // Tekli `-` bir bit genişletir (type-inference.md §3.4): i9.
    ("i9", 8, "for i in 0..8", "{d}[i] = -(i as i8)"),
    // Döngü değişkeniyle kurulan literal aritmetiği de her yinelemede
    // soneksiz literaldir (type-inference.md §3.3).
    ("u4", 8, "for i in 0..8", "{d}[i] = (i + 8) as u4"),
    ("u8", 8, "for i in 0..8", "{d}[i] = (i * 2 + 1) as u8 + 1"),
];

#[test]
fn a_cast_of_the_loop_variable_that_fits_compiles_clean_in_comb_on_and_at_module_level() {
    for &form in FITTING {
        for src in three(form) {
            let (exit, diags) = check(&src);
            assert_eq!((exit, diags.len()), (Some(0), 0), "{src}\n{diags:#?}");
        }
    }
}

#[test]
fn nested_loops_cast_each_variable_in_comb_on_and_at_module_level() {
    let nested = |d: &str, assign: &str, indent: &str| {
        format!(
            "{indent}for i in 0..2 {{\n{indent}    for j in 0..4 {{\n{indent}        {d}[i * 4 + j] {assign} (i as u8) + (j as u8)\n{indent}    }}\n{indent}}}\n"
        )
    };
    for src in [
        format!(
            "module M {{\n    out y : [u8; 8]\n    comb {{\n{}    }}\n}}\n",
            nested("y", "=", "        ")
        ),
        format!(
            "module M {{\n    in  clk : clock\n    out y : [u8; 8]\n    reg r : [u8; 8] = [0 as u8; 8]\n    on clk {{\n{}    }}\n    y = r\n}}\n",
            nested("r", "<=", "        ")
        ),
        format!(
            "module M {{\n    out y : [u8; 8]\n{}}}\n",
            nested("y", "=", "    ")
        ),
    ] {
        let (exit, diags) = check(&src);
        assert_eq!((exit, diags.len()), (Some(0), 0), "{src}\n{diags:#?}");
    }
}

/// W2010'un iletisi ve yineleme notu, elle (ADR-0115; not ADR-0068):
/// `value` `u{width}`'e sığmıyor, alt bitleri `kept`; `i` yinelemenin değeri.
fn cut(value: u32, width: u32, kept: u32, i: u32) -> Row {
    (
        "W2010".to_string(),
        format!(
            "the literal {value} does not fit in u{width}; the cast keeps its low {width} bits (0x{kept:X})"
        ),
        vec![(
            "note".to_string(),
            format!("in the unrolled 'for' iteration i = {i}"),
        )],
    )
}

#[test]
fn a_value_that_does_not_fit_gets_the_w2010_of_the_module_level_for_in_each_iteration() {
    let forms: [(Form, Vec<Row>); 3] = [
        (
            ("u8", 10, "for i in 250..260", "{d}[i - 250] = i as u8"),
            (256..260).map(|v| cut(v, 8, v - 256, v)).collect(),
        ),
        (
            ("u4", 8, "for i in 0..8", "{d}[i] = (i + 12) as u4"),
            // i = 4..7: 16..19.
            (16..20).map(|v| cut(v, 4, v - 16, v - 12)).collect(),
        ),
        (
            ("u4", 4, "for i in 14..18", "{d}[i - 14] = i as u4"),
            (16..18).map(|v| cut(v, 4, v - 16, v)).collect(),
        ),
    ];
    for (form, want) in forms {
        for src in three(form) {
            let (exit, diags) = check(&src);
            assert_eq!(exit, Some(0), "{src}\n{diags:#?}");
            let mut got = rows(&diags);
            got.sort();
            assert_eq!(got, want, "{src}");
            assert!(diags.iter().all(|d| d.severity == "warning"), "{diags:#?}");
        }
    }
}

#[test]
fn a_bool_target_gets_the_e2009_of_the_module_level_for() {
    let want = vec![(
        "E2009".to_string(),
        "cast 'integer literal' → 'bool' is invalid".to_string(),
    )];
    for form in [
        ("bool", 2, "for i in 0..2", "{d}[i] = i as bool"),
        ("bool", 8, "for i in 0..8", "{d}[i] = i as bool"),
    ] {
        for src in three(form) {
            let (exit, diags) = check(&src);
            assert_eq!(exit, Some(1), "{src}");
            let got: Vec<(String, String)> = diags
                .iter()
                .map(|d| (d.code.clone(), d.message.clone()))
                .collect();
            assert_eq!(got, want, "{src}\n{diags:#?}");
        }
    }
}

#[test]
fn a_block_for_in_a_generic_module_casts_the_loop_variable() {
    let generic = |body: &str| {
        format!(
            "module G<const N: u32> {{\n    out y : [bool; N]\n{body}}}\n\nmodule Top {{\n    out o : [bool; 4]\n    let g = G<4> {{}}\n    o = g.y\n}}\n"
        )
    };
    for src in [
        generic("    comb {\n        for i in 0..N {\n            y[i] = (i as u8) < 3\n        }\n    }\n"),
        generic("    for i in 0..N {\n        y[i] = (i as u8) < 3\n    }\n"),
    ] {
        let (exit, diags) = check(&src);
        assert_eq!((exit, diags.len()), (Some(0), 0), "{src}\n{diags:#?}");
    }
}

/// Bağlamı genişlik vermeyen döngü değişkeninin E2005'i (#635) değişmez:
/// `as` olmayan işlenen hâlâ tanı alır.
#[test]
fn the_loop_variable_without_a_cast_still_gets_its_e2005() {
    let form = (
        "bool",
        8,
        "for i in 0..8",
        "{d}[i] = (i as u8) == 2 || i < 3",
    );
    for src in three(form) {
        let (exit, diags) = check(&src);
        assert_eq!(exit, Some(1), "{src}");
        let mut got: Vec<(String, String)> = diags
            .iter()
            .map(|d| (d.code.clone(), d.message.clone()))
            .collect();
        got.sort();
        assert_eq!(
            got,
            [
                (
                    "E2005".to_string(),
                    "cannot determine the width of the literal '3'".to_string()
                ),
                (
                    "E2005".to_string(),
                    "cannot determine the width of the loop variable 'i'".to_string()
                ),
            ],
            "{src}\n{diags:#?}"
        );
    }
}

// ═══ tests/ui/fail/652, tests/ui/pass/652 ═══════════════════════════

/// Dosyanın işaretli satırları: `//~^ WARNING <ileti>` bir üstteki kod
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
        let msg = rest.strip_prefix("WARNING ").expect("WARNING");
        out.push((target, msg.trim().to_string()));
    }
    out
}

#[test]
fn ui_fail_652_reports_each_marked_line_and_nothing_else() {
    let name = "652_block_loop_variable_cast_cut.volt";
    let src = std::fs::read_to_string(root().join("tests/ui/fail").join(name)).expect("okunmalı");
    assert_eq!(src.lines().next(), Some("//~ W2010"), "{name}");
    let mut want = marked(&src);
    want.sort();
    assert_eq!(want.len(), 6, "{name}");
    let (exit, diags) = check(&src);
    let mut found: Vec<(u64, String)> = diags.iter().map(|d| (d.line, d.message.clone())).collect();
    found.sort();
    assert_eq!(exit, Some(0), "{name}\n{diags:#?}");
    assert_eq!(found, want, "{name}\n{diags:#?}");
}

#[test]
fn ui_pass_652_checks_clean() {
    let src =
        std::fs::read_to_string(root().join("tests/ui/pass/652_block_loop_variable_cast.volt"))
            .expect("okunmalı");
    let (exit, diags) = check(&src);
    assert_eq!((exit, diags.len()), (Some(0), 0), "{diags:#?}");
}

/// `tests/ui/pass/652`'nin elle hesaplanmış değerleri Verilator'da.
#[test]
fn ui_pass_652_reads_the_values_computed_by_hand_in_verilator() {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let name = "652_block_loop_variable_cast.volt";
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
    let _ = std::fs::remove_dir_all(&dir);
    // CI günlüğünde testin Verilator'da koştuğu görünsün.
    eprintln!("--- volt test (loop_variable_cast_tests, ui/pass/{name})\n{text}");
    assert!(out.status.success(), "{text}");
    assert!(text.contains("1 passed; 0 failed"), "{text}");
}
