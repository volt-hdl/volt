//! Register'ın reset değeri bir çalışma zamanı değeri okumaz (ADR-0151,
//! #209), `volt` ikilisi üzerinden. Kural yapısaldır: reset değerindeki her
//! adın türü ad çözümlemesinden okunur.
//!
//! - `tests/ui/fail/*_reset_value_*`: her biri yalnız E2021'i, işaretli
//!   satırda verir (port, let, register, ifade, wire, örnek çıkışı, başka
//!   alandan sinyal, gizli sinyal, async reset, dizi).
//! - Tanının metni: ileti, etiket, reason, help (struct'ta sabit struct
//!   değerinin iki yazımı); makine önerisi yok; ADR numarası ve spec yolu
//!   yok.
//! - Sabitten bit, aralık ve parça seçimi (struct literalinin içinde de),
//!   sabit argümanlı fonksiyon ve i128'e sığmayan geniş literal kabul;
//!   seçimin değeri Verilator'da doğru. Sinyal argümanlı fonksiyon,
//!   `sync()`, `match`'in sorgulanan ifadesi, koşulu ya da kolu sinyal
//!   okursa E2021; saf yerleşiğin (`clog2`) tanısı main'deki gibi kalır.
//! - Generic: örneklenen modülde `= N` ve `= N * 2 + 1` kabul, sinyal
//!   E2021; hiç örneklenmemiş şablonda da `= N` kabul, `= a` E2021.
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

/// `src`'nin tanı kodları (sıralı).
fn codes_of(tag: &str, src: &str) -> Vec<String> {
    codes(&check_src(tag, src))
}

/// Tek E2021'in help'i.
fn e2021_help(diags: &[Value]) -> String {
    let e: Vec<&Value> = diags.iter().filter(|d| d["code"] == "E2021").collect();
    assert_eq!(e.len(), 1, "{diags:#?}");
    e[0]["help"].as_str().unwrap_or_default().to_string()
}

/// Tek register'lı modül: `reg r : {ty} = {init}`; `a` bir giriş portu,
/// `y` register'ı (`{out}` ifadesiyle) okur.
fn one_reg(ty: &str, init: &str, out_ty: &str, out: &str) -> String {
    format!(
        "const K : u8 = 0xA5
struct P {{
    a : u4
    b : u8
}}
fn f(x : u8) -> u8 {{ x + 1 }}
module M {{
    in  clk : clock
    in  a   : u8
    out y   : {out_ty}
    out z   : u8
    reg r : {ty} = {init}
    on clk {{ r <= r }}
    y = {out}
    z = a
}}
"
    )
}

fn u8_reg(init: &str) -> String {
    one_reg("u8", init, "u8", "r")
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
    assert_eq!(files.len(), 12, "ADR-0151 ui/fail fixture sayısı");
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

/// Struct register'ı sinyal okursa E2021 (ADR-0077 Karar 4): help sabit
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

/// Sabitten bit, aralık ve parça seçimi bir sinyal okumaz: her tipte ve
/// struct literalinin içinde kabul (önce struct'ta E2021 alıyordu).
#[test]
fn a_selection_of_a_constant_is_accepted_in_every_type() {
    for (ty, init, out_ty, out) in [
        ("bool", "K[0]", "bool", "r"),
        ("u4", "K[3:0] as u4", "u4", "r"),
        ("u4", "K[2 +: 4] as u4", "u4", "r"),
        ("u4", "(K[3:0] as u4) + 1", "u4", "r"),
        (
            "P",
            "P { a: K[3:0] as u4, b: 0 }",
            "u8",
            "(r.a as u8) ^ r.b",
        ),
    ] {
        let diags = check_src("select", &one_reg(ty, init, out_ty, out));
        assert!(diags.is_empty(), "{init}: {diags:#?}");
    }
}

/// Fonksiyon modül sinyallerini göremez: sabit argümanla kabul, sinyal
/// argümanıyla E2021. Saf yerleşik reset değerini sinyal yapmaz: `clog2`
/// main'deki tanıyı (E0003) alır, E2021 almaz.
#[test]
fn a_function_reads_a_signal_only_through_its_arguments() {
    assert!(codes_of("fn-const", &u8_reg("f(3)")).is_empty());
    assert_eq!(codes_of("fn-signal", &u8_reg("f(a)")), ["E2021"]);
    assert_eq!(codes_of("clog2", &u8_reg("clog2(16)")), ["E0003"]);
}

/// `sync()` bir sinyalin senkronlanmış değerini okur: argümanı sabit olsa
/// da E2021. Tek argümanlı biçim (E2003) hiçbir port adlandırmaz; E2021'i
/// yalnız yerleşiğin kendisi verir (`builtin_is_pure`).
#[test]
fn sync_in_a_reset_value_is_e2021() {
    assert_eq!(codes_of("sync", &u8_reg("sync(K)")), ["E2003", "E2021"]);
}

/// `match`'in sorgulanan ifadesi, koşulu ya da kolu sinyal okursa E2021;
/// hepsi sabitse kabul.
#[test]
fn a_match_is_checked_in_its_scrutinee_guard_and_arms() {
    assert!(codes_of("match-ok", &u8_reg("match K { 7 => 1, _ => K }")).is_empty());
    for init in [
        "match a { 7 => 1, _ => 2 }",
        "match K { 7 => a, _ => 2 }",
        "match K { 7 => 1, _ => a }",
        "match K { 7 if a > 1 => 1, _ => 2 }",
    ] {
        let c = codes_of("match-signal", &u8_reg(init));
        assert!(c.iter().any(|x| x == "E2021"), "{init}: {c:?}");
    }
}

/// i128'e sığmayan literal (#207) bir sinyal okumaz: kabul. Değerini
/// `wide_literal_sim_tests.rs`'in #207 testleri Verilator'da sınar.
#[test]
fn a_literal_wider_than_i128_is_accepted() {
    for lit in [
        "0x8000_0000_0000_0000_0000_0000_0000_0000",
        "0xFFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF",
    ] {
        let src = format!(
            "module M {{
    in  clk : clock
    out y   : bits<128>
    reg r : bits<128> = {lit} as bits<128>
    on clk {{ r <= r }}
    y = r
}}
"
        );
        let diags = check_src("wide", &src);
        assert!(diags.is_empty(), "{lit}: {diags:#?}");
    }
}

/// Sabitten seçimin reset değeri Verilator'da doğru: K = 0xA5 için K[0]
/// = 1, K[3:0] = 5, K[2 +: 4] = 9, struct alanı 5; f(3) = 4.
#[test]
fn a_selection_of_a_constant_resets_to_its_value_in_simulation() {
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("select-sim");
    std::fs::write(
        dir.join("top.volt"),
        "const K : u8 = 0xA5
struct P {
    a : u4
    b : u8
}
fn f(x : u8) -> u8 { x + 1 }
module Sel {
    in  clk : clock
    out o_bit : bool
    out o_rng : u4
    out o_ps  : u4
    out o_pa  : u8
    out o_fn  : u8
    reg r_bit : bool = K[0]
    reg r_rng : u4 = K[3:0] as u4
    reg r_ps  : u4 = K[2 +: 4] as u4
    reg r_p   : P = P { a: K[3:0] as u4, b: 0 }
    reg r_fn  : u8 = f(3)
    on clk {
        r_bit <= !r_bit
        r_rng <= r_rng + 1
        r_ps <= r_ps + 1
        r_p.a <= r_p.a + 1
        r_fn <= r_fn + 1
    }
    o_bit = r_bit
    o_rng = r_rng
    o_ps = r_ps
    o_pa = (r_p.a as u8) ^ r_p.b
    o_fn = r_fn
}
",
    )
    .expect("yazılmalı");
    std::fs::write(
        dir.join("top_test.volt"),
        "test \"a selection of a constant is its value after reset\" {
    let dut = Sel { };
    reset();
    assert_eq(dut.o_bit, true);
    assert_eq(dut.o_rng, 5);
    assert_eq(dut.o_ps, 9);
    assert_eq(dut.o_pa, 5);
    assert_eq(dut.o_fn, 4);
    step(1);
    assert_eq(dut.o_bit, false);
    assert_eq(dut.o_rng, 6);
    assert_eq(dut.o_pa, 6);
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

/// Bir sinyalden seçim E2021 alır; sabitten seçim reset değerinin dışında
/// da (`z = K[3:0]`) tanı almaz.
#[test]
fn a_selection_of_a_signal_is_e2021() {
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

/// Hiç örneklenmemiş şablonda da kural aynı: generic const parametresi bir
/// derleme zamanı adıdır (`= N` kabul), port okuyan reset değeri E2021.
/// Şablondan SV üretilmez (W1006; hata varken bu uyarı çıkmaz).
#[test]
fn an_uninstantiated_generic_template_is_checked_by_name_kind() {
    let diags = check_src("template-n", &GENERIC.replace("INIT", "N"));
    assert_eq!(codes(&diags), ["W1006"], "{diags:#?}");
    let diags = check_src("template-a", &GENERIC.replace("INIT", "a"));
    assert_eq!(codes(&diags), ["E2021"], "{diags:#?}");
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
