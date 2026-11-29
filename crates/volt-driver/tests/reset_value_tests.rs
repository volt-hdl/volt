//! Register'ın reset değeri derleme zamanı sabitidir (ADR-0151, #209),
//! `volt` ikilisi üzerinden.
//!
//! - `tests/ui/fail/*_reset_value_*`: her biri yalnız E2021'i, işaretli
//!   satırda verir (port, let, register, ifade, wire, örnek çıkışı, başka
//!   alandan sinyal, gizli sinyal, async reset, dizi, sabitten seçim).
//! - Tanının metni: ileti, etiket, reason, help (struct'ta sabit struct
//!   değerinin iki yazımı; sabitten bit ya da aralık seçiminde değeri
//!   doğrudan yazmak); makine önerisi yok; ADR numarası ve spec yolu yok.
//! - Generic: örneklenen modülde `= N` ve `= N * 2 + 1` kabul, sinyal
//!   E2021; hiç örneklenmemiş şablonda kural uygulanmaz (W1006).
//! - Help'in deseni uygulanınca tanı gider ve yeni tanı çıkmaz; Verilator'da
//!   değer reset bırakıldıktan bir çevrim sonra yüklenir (araç yoksa
//!   atlanır, `VOLT_REQUIRE_TOOLS` ile zorunluysa düşer, ADR-0079).

mod tools;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tools::Tool;

const TAG: &str = "_reset_value_";

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

fn volt() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_volt"));
    cmd.env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env_remove("VOLT_MANIFEST_DIR");
    cmd
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-reset-value-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    dir
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// `volt check --format=json` tanıları (dosya başına zarf).
fn check_json(file: &Path, lang: &str) -> Vec<Value> {
    let out = volt()
        .env("VOLT_LANG", lang)
        .args(["check", "--format=json"])
        .arg(file)
        .output()
        .expect("volt çalışmalı");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    serde_json::Deserializer::from_str(&stdout)
        .into_iter::<Value>()
        .map(|v| v.expect("json zarfı"))
        .flat_map(|env| env["diagnostics"].as_array().cloned().unwrap_or_default())
        .collect()
}

fn codes(diags: &[Value]) -> Vec<String> {
    let mut c: Vec<String> = diags
        .iter()
        .map(|d| d["code"].as_str().unwrap_or_default().to_string())
        .collect();
    c.sort();
    c
}

fn line_of(d: &Value) -> u64 {
    d["spans"][0]["start"]["line"].as_u64().expect("satır")
}

/// `src`'yi geçici bir dosyaya yazıp denetler.
fn check_src(tag: &str, src: &str) -> Vec<Value> {
    let dir = temp_dir(tag);
    let f = dir.join("m.volt");
    std::fs::write(&f, src).expect("yazılmalı");
    let diags = check_json(&f, "en");
    let _ = std::fs::remove_dir_all(&dir);
    diags
}

/// Tek E2021'in help'i.
fn e2021_help(diags: &[Value]) -> String {
    let e: Vec<&Value> = diags.iter().filter(|d| d["code"] == "E2021").collect();
    assert_eq!(e.len(), 1, "{diags:#?}");
    e[0]["help"].as_str().unwrap_or_default().to_string()
}

#[test]
fn every_reset_value_fail_fixture_reports_e2021_on_its_line() {
    let mut files: Vec<PathBuf> = std::fs::read_dir(repo("tests/ui/fail"))
        .expect("ui/fail okunmalı")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().contains(TAG))
        })
        .collect();
    files.sort();
    assert_eq!(files.len(), 13, "ADR-0151 ui/fail fixture sayısı");
    for file in &files {
        let src = std::fs::read_to_string(file).expect("okunmalı");
        assert!(src.starts_with("//~ E2021"), "{}", file.display());
        // `//~^ ERROR` bir üstündeki satırı işaretler (1 tabanlı: konumu).
        let line = src
            .lines()
            .position(|l| l.trim_start().starts_with("//~^ ERROR"))
            .expect("işaret") as u64;
        let diags = check_json(file, "en");
        let errors: Vec<(String, u64)> = diags
            .iter()
            .filter(|d| d["severity"] == "error")
            .map(|d| {
                (
                    d["code"].as_str().unwrap_or_default().to_string(),
                    line_of(d),
                )
            })
            .collect();
        assert_eq!(errors, [("E2021".to_string(), line)], "{}", file.display());
    }
}

#[test]
fn the_diagnostic_names_the_register_the_reason_and_the_one_cycle_pattern() {
    let diags = check_json(&repo("tests/ui/fail/372_reset_value_port.volt"), "en");
    assert_eq!(codes(&diags), ["E2021"], "{diags:#?}");
    let d = &diags[0];
    assert_eq!(
        d["message"],
        "the reset value of register 'r' is not a compile-time constant"
    );
    assert_eq!(d["spans"][0]["label"], "not a constant");
    assert_eq!(
        d["help"],
        "reset 'r' to a constant and load the signal in an 'on' block; to load it once, \
         one cycle after reset is released: reg started : bool = false; on clk { started <= true; \
         if !started { r <= <signal> } }"
    );
    let notes: Vec<&str> = d["notes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|n| n["text"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(
        notes,
        [
            "the reset value is loaded while reset is asserted; a signal there skips the clock \
          domain and trust checks, and with an asynchronous reset synthesis does not produce a \
          standard flip-flop"
        ],
        "{d:#?}"
    );
    assert!(
        d["suggestions"].as_array().is_none_or(Vec::is_empty),
        "makine önerisi olmamalı: {d:#?}"
    );
    let all = d.to_string();
    assert!(!all.contains("ADR"), "{all}");
    assert!(!all.contains(".md"), "{all}");
}

#[test]
fn the_turkish_text_names_the_register() {
    let diags = check_json(&repo("tests/ui/fail/372_reset_value_port.volt"), "tr");
    assert_eq!(codes(&diags), ["E2021"], "{diags:#?}");
    assert_eq!(
        diags[0]["message"],
        "'r' register'ının reset değeri derleme zamanı sabiti değil"
    );
    let help = diags[0]["help"].as_str().unwrap_or_default();
    assert!(
        help.starts_with("'r' register'ını bir sabite resetleyin"),
        "{help}"
    );
}

/// Struct register'ının kuralı değişmedi (ADR-0077 Karar 4): help sabit
/// struct değerinin iki yazımını söyler.
#[test]
fn a_struct_register_is_told_the_two_forms_of_a_constant_struct() {
    let diags = check_json(
        &repo("tests/ui/fail/119_struct_reset_not_constant.volt"),
        "en",
    );
    assert_eq!(codes(&diags), ["E2021"], "{diags:#?}");
    assert_eq!(
        diags[0]["message"],
        "the reset value of register 'p' is not a compile-time constant"
    );
    let help = diags[0]["help"].as_str().unwrap_or_default();
    assert!(
        help.starts_with(
            "reset 'p' to a constant (Pair { ... } with constant fields, or a const Pair) and \
             load the signal in an 'on' block"
        ),
        "{help}"
    );
}

const WRITE_THE_VALUE: &str = "a bit or range selection of a constant is not evaluated at \
                               compile time yet: write its value directly (for example = 0x5)";

/// Sabitten bit, aralık ve parça seçimi E2021 alır (ADR-0151 Sınırlar);
/// help değeri doğrudan yazmayı söyler. Değerin kendisi kabul edilir.
#[test]
fn a_selection_of_a_constant_is_e2021_and_the_help_says_write_the_value() {
    for init in [
        "K[0]",
        "K[3:0] as u4",
        "K[2 +: 4] as u4",
        "(K[3:0] as u4) + 1",
    ] {
        let ty = if init == "K[0]" { "bool" } else { "u4" };
        let src = format!(
            "const K : u8 = 0xA5
module M {{
    in  clk : clock
    out y   : {ty}
    reg r : {ty} = {init}
    on clk {{ r <= r }}
    y = r
}}
"
        );
        let diags = check_src("select", &src);
        assert_eq!(codes(&diags), ["E2021"], "{init}: {diags:#?}");
        let help = e2021_help(&diags);
        assert!(help.starts_with(WRITE_THE_VALUE), "{init}: {help}");
        assert!(
            help.contains("to load a signal instead, reset 'r' to a constant and load the signal in an 'on' block"),
            "{init}: {help}"
        );
    }
    let written = "const K : u8 = 0xA5
module M {
    in  clk : clock
    out y   : u4
    out z   : bool
    reg r : u4 = 0x5
    reg b : bool = true
    on clk { r <= r; b <= b }
    y = r
    z = b
}
";
    assert!(check_src("written", written).is_empty());
}

/// Seçim bir sinyalden ya da reset değerinin dışındaysa help sinyal
/// desenini söyler.
#[test]
fn a_selection_of_a_signal_or_outside_the_reset_value_gets_the_signal_help() {
    let src = "const K : u8 = 0xA5
module M {
    in  clk : clock
    in  x   : u8
    out y   : u4
    out z   : u4
    reg r : u4 = x[3:0] as u4
    reg s : u8 = x
    on clk { r <= r; s <= s }
    y = r ^ (s[3:0] as u4)
    z = K[3:0] as u4
}
";
    let diags = check_src("signal-select", src);
    assert_eq!(codes(&diags), ["E2021", "E2021"], "{diags:#?}");
    for d in &diags {
        let help = d["help"].as_str().unwrap_or_default();
        assert!(!help.contains("write its value directly"), "{help}");
        assert!(help.contains("if !started"), "{help}");
    }
}

const GENERIC: &str = "module G<const N: u8> {
    in  clk : clock
    in  a   : u8
    out y   : u8
    reg r0 : u8 = N
    reg r1 : u8 = N * 2 + 1
    reg r2 : u8 = INIT
    on clk {
        r0 <= r0 + 1
        r1 <= r1 + 1
        r2 <= r2 + 1
    }
    y = r0 ^ r1 ^ r2 ^ a
}
";

#[test]
fn an_instantiated_generic_module_is_checked_after_substitution() {
    let top = "module Top {
    in  clk : clock
    in  a   : u8
    out y   : u8
    let g = G<3> { clk: clk, a: a }
    y = g.y
}
";
    let ok = format!("{}{top}", GENERIC.replace("INIT", "N + 4"));
    assert!(check_src("generic-ok", &ok).is_empty());
    let bad = format!("{}{top}", GENERIC.replace("INIT", "a"));
    let diags = check_src("generic-bad", &bad);
    assert_eq!(codes(&diags), ["E2021"], "{diags:#?}");
    assert_eq!(
        diags[0]["message"],
        "the reset value of register 'r2' is not a compile-time constant"
    );
}

/// Hiç örneklenmemiş şablonda kural uygulanmaz: parametrelerin değeri yok,
/// SV üretilmez (W1006, ADR-0151 Sınırlar).
#[test]
fn an_uninstantiated_generic_template_is_not_checked() {
    for init in ["N", "a"] {
        let diags = check_src("template", &GENERIC.replace("INIT", init));
        assert_eq!(codes(&diags), ["W1006"], "{init}: {diags:#?}");
    }
}

/// Help'in deseni: reset'te pin değerini yüklemek yerine bir "başladı"
/// bayrağı. Önce E2021 (ve kullanılmayan `clk` için W1001); desen help
/// metninden kurulur (`<signal>` → `mode_pins`), uygulanınca hiç tanı
/// kalmaz.
const BEFORE: &str = "module Strap {
    in  clk       : clock
    in  mode_pins : u4
    out mode_o    : u4
    reg mode : u4 = mode_pins
    mode_o = mode
}
";

fn applied_help(tag: &str) -> String {
    let dir = temp_dir(tag);
    let f = dir.join("m.volt");
    std::fs::write(&f, BEFORE).expect("yazılmalı");
    let diags = check_json(&f, "en");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(codes(&diags), ["E2021", "W1001"], "{diags:#?}");
    let help = e2021_help(&diags);
    let pattern = help
        .split_once("released: ")
        .expect("desen")
        .1
        .replace("<signal>", "mode_pins")
        .replacen("; on clk", "\n    on clk", 1);
    BEFORE.replace(
        "    reg mode : u4 = mode_pins\n",
        &format!("    reg mode : u4 = 0\n    {pattern}\n"),
    )
}

#[test]
fn the_help_applied_removes_the_diagnostic_and_adds_none() {
    let after = applied_help("before-applied");
    assert!(after.contains("reg started : bool = false"), "{after}");
    let diags = check_src("after", &after);
    assert!(diags.is_empty(), "{after}\n{diags:#?}");
}

#[test]
fn the_help_loads_the_value_one_cycle_after_reset_in_simulation() {
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("sim");
    std::fs::write(dir.join("top.volt"), applied_help("before-sim")).expect("yazılmalı");
    // Değerler elle (ADR-0033): reset() dönünce mode reset değerinde (0),
    // started false. İlk kenarda !started: mode <= mode_pins (9), started
    // <= true. Sonra mode değişmez (pin 3 olsa da). İkinci reset() 0'a ve
    // started false'a döndürür; ilk kenar yeni pin değerini (3) yükler.
    std::fs::write(
        dir.join("top_test.volt"),
        "test \"the pins are loaded one cycle after reset\" {
    let dut = Strap { };
    dut.mode_pins = 9;
    reset();
    assert_eq(dut.mode_o, 0);
    step(1);
    assert_eq(dut.mode_o, 9);
    dut.mode_pins = 3;
    step(2);
    assert_eq(dut.mode_o, 9);
    reset();
    assert_eq(dut.mode_o, 0);
    step(1);
    assert_eq(dut.mode_o, 3);
}
",
    )
    .expect("yazılmalı");
    let out = volt()
        .current_dir(&dir)
        .args(["test", "top_test.volt"])
        .output()
        .expect("volt test çalışmalı");
    let log = text(&out);
    assert_eq!(out.status.code(), Some(0), "{log}");
    assert!(log.contains("1 passed; 0 failed"), "{log}");
    let _ = std::fs::remove_dir_all(&dir);
}
