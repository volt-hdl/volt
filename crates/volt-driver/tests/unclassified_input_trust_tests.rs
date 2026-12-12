//! Alt modülün sınıflandırılmamış giriş portu bağlananın güven seviyesini
//! alır (#210, domain-inference.md K11 ve K8).
//!
//! 0.1.17'de `module Mid { in x : u8; out o : u8 @Pub; o = x }` ve
//! `Mid { x: key }` (key @Sec) tanısız derleniyordu: bağlamanın etiketi
//! çocuğun portuna taşınmıyordu, secret bir değer sınıflandırılmamış girişten
//! public çıkışa geçiyordu. K11: sınıflandırılmamış sinyal kendisine yazılan
//! en yüksek seviyeyi alır (sabit nokta); bağlama bir yazmadır, `o = x`
//! secret → public, E3009. Örneğin sınıflandırılmamış çıkışının okuması
//! K8'in kuralıyla o örneğin girişlerinin en yükseğidir.
//!
//! Beklenen kodlar, satırlar ve iletiler spec'ten elle yazıldı (E3009'un
//! iletisi ve etiketleri K11'in örnek tanısının biçimidir).

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

fn temp_dir() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("volt-trust210-{}-{n}", std::process::id()));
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

/// Dosyanın işaretli satırları: `//~^ ERROR <ileti>` bir üstteki kod
/// satırını gösterir. Satır numaraları 1'den başlar.
fn marked(src: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    let mut target = 0u64;
    for (i, l) in src.lines().enumerate() {
        let Some(rest) = l.trim_start().strip_prefix("//~^ ") else {
            target = i as u64 + 1;
            continue;
        };
        let msg = rest.strip_prefix("ERROR ").expect("ERROR");
        out.push((target, msg.trim().to_string()));
    }
    out
}

fn ui(dir: &str, name: &str) -> String {
    std::fs::read_to_string(root().join("tests/ui").join(dir).join(name)).expect("okunmalı")
}

// ═══ tests/ui/fail/2101, 2102 ve tests/ui/pass/2101 ═══════════════════

#[test]
fn ui_fail_210_files_report_each_marked_line_and_nothing_else() {
    for name in [
        "2101_secret_through_unclassified_input_port.volt",
        "2102_secret_through_nested_unclassified_ports.volt",
    ] {
        let src = ui("fail", name);
        let header: BTreeSet<&str> = src
            .lines()
            .map_while(|l| l.strip_prefix("//~ "))
            .map(str::trim)
            .collect();
        let want = marked(&src);
        assert_eq!(want.len(), 1, "{name}: bir işaret");
        let (exit, diags) = check("en", &src);
        let found: Vec<(u64, String)> = diags.iter().map(|d| (d.line, d.message.clone())).collect();
        assert_eq!(found, want, "{name}\n{diags:#?}");
        let codes: BTreeSet<&str> = diags.iter().map(|d| d.code.as_str()).collect();
        assert_eq!(codes, header, "{name}");
        assert_eq!(exit, Some(1), "{name}");
    }
}

#[test]
fn ui_pass_210_per_instance_design_compiles_clean() {
    let src = ui("pass", "2101_unclassified_input_port_per_instance.volt");
    let (exit, diags) = check("en", &src);
    assert!(diags.is_empty(), "{diags:#?}");
    assert_eq!(exit, Some(0));
}

// ═══ Tanının parçaları ve önerinin gidiş-dönüşü ═══════════════════════

const DOMAINS: &str = "domain Sec { clock = posedge, reset = sync active_high, trust_level = secret }\n\
                       domain Pub { clock = posedge, reset = sync active_high, trust_level = public }\n";

/// #210'un en küçük biçimi; `body` Mid'in atamasıdır.
fn mid(body: &str) -> String {
    format!(
        "{DOMAINS}\nmodule Mid {{\n    in  x : u8\n    out o : u8 @Pub\n    {body}\n}}\n\n\
         module Top {{\n    in  key : u8 @Sec\n    out dbg : u8 @Pub\n    let m = Mid {{ x: key }}\n    dbg = m.o\n}}\n"
    )
}

#[test]
fn the_e3009_names_both_levels_at_the_assignment_in_the_child() {
    for (lang, message, help) in [
        (
            "en",
            "secret data flows to a public output",
            "if intentional, use declassify(expr, \"reason\")",
        ),
        (
            "tr",
            "secret veri public çıkış hedefine akıyor",
            "bilinçliyse declassify(ifade, \"gerekçe\") kullanın",
        ),
    ] {
        let (exit, diags) = check(lang, &mid("o = x"));
        assert_eq!(exit, Some(1), "{lang}");
        assert_eq!(diags.len(), 1, "{lang}: {diags:#?}");
        let d = &diags[0];
        assert_eq!(d.code, "E3009");
        assert_eq!(d.line, 7, "{lang}: Mid'in `o = x` satırı");
        assert_eq!(d.message, message);
        assert_eq!((d.under.as_str(), d.label.as_str()), ("o", "@Pub (public)"));
        assert_eq!(d.help, help);
        // Kaynak: Mid'deki `x` okuması, bağlanan secret değerin seviyesiyle.
        assert!(
            d.secondary
                .contains(&("x".to_string(), "@Sec (secret)".to_string())),
            "{lang}: {:?}",
            d.secondary
        );
    }
}

#[test]
fn the_declassify_of_the_help_removes_the_e3009_and_leaves_its_w3008() {
    let (exit, diags) = check("en", &mid("o = declassify(x, \"r\")"));
    let codes: Vec<&str> = diags.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, vec!["W3008"]);
    assert_eq!(exit, Some(0));
}

#[test]
fn binding_a_public_value_to_the_same_child_is_free() {
    // `key` doğrudan secret çıkışa gider; Mid'e public `ctl` bağlanır.
    let src = mid("o = x")
        .replace(
            "in  key : u8 @Sec\n",
            "in  key : u8 @Sec\n    in  ctl : u8 @Pub\n    out sec : u8 @Sec\n    sec = key\n",
        )
        .replace("Mid { x: key }", "Mid { x: ctl }");
    let (exit, diags) = check("en", &src);
    assert!(diags.is_empty(), "{diags:#?}");
    assert_eq!(exit, Some(0));
}
