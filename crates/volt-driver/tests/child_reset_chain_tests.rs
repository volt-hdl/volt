//! #507 (ADR-0152): ebeveynin ham reset'inden çocuğun otomatik `rst`
//! portuna bağlanan bırakma zinciri, çocuğun reset'li flop'larının
//! saatine ait olmalı — uçtan uca, `volt build`/`volt check` ve gerçek
//! Yosys'le.
//!
//! Özellik: Volt bir tasarımı kabul ederse düzleştirilmiş netlist'te
//! reset'i başka bir flop'un çıkışından gelen her asenkron reset'li flop,
//! o flop'la (zincirin son aşaması) aynı saat ağındadır. 0.1.8'de d01 ve
//! d02'de çocuğun `b_clk`'teki flop'u `a_clk`'teki zincirle bırakılıyordu
//! (OpenSTA bu recovery yolunu MET gösteriyor: zamanlama aracı yakalamaz).
//!
//! Son güvence (C2) üreticidedir; `volt check` ve dil sunucusu üreticiyi
//! çıktısız koşar (ADR-0070), yani tanıyı ikisi de görür (burada `volt
//! check` ile sınanır).
//!
//! Yosys yoksa netlist adımı atlanır; `VOLT_REQUIRE_TOOLS=yosys` ile (CI'ın
//! araçlı işi) yokluk testi düşürür (ADR-0079 §3).

mod tools;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel))
        .expect("fikstür okunmalı")
        .replace("\r\n", "\n")
}

/// d02 (`tests/real_bugs/507`): çocuğun ilk saati yalnız extern'e gider.
fn d02() -> String {
    fixture("tests/real_bugs/507_child_reset_chain.volt")
}

/// d01: çocuğun ilk saati hiç kullanılmıyor (extern örneği yok).
fn d01() -> String {
    d02()
        .replace(
            "    let e = Ext { clk: ca, x: xa }\n    ya = e.y\n",
            "    ya = xa\n",
        )
        .replace(
            "    in  ca : clock @A\n",
            "    in  ca : clock @A\n    // ca drives nothing\n",
        )
}

/// d03: d01, çocuğun port sırası ters.
fn d03() -> String {
    d01().replace(
        "    in  ca : clock @A\n    // ca drives nothing\n    in  cb : clock @B\n",
        "    in  cb : clock @B\n    in  ca : clock @A\n",
    )
}

/// Extern'in Yosys için kara kutusu.
const EXT_STUB: &str = "(* blackbox *)\nmodule Ext(input clk, input x, output y);\nendmodule\n";

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("volt-507-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dizini");
        Dir(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn volt(dir: &Path, args: &[&str], src: &str) -> std::process::Output {
    let file = dir.join("top.volt");
    std::fs::write(&file, src).expect("tasarım");
    Command::new(env!("CARGO_BIN_EXE_volt"))
        .args(["--lang", "en"])
        .args(args)
        .arg(&file)
        .current_dir(dir)
        .env_remove("VOLT_MANIFEST_DIR")
        .output()
        .expect("volt çalışmalı")
}

/// `volt build`: kabul edildi mi, çıktı metni.
fn build(dir: &Path, src: &str) -> (bool, String) {
    let target = dir.join("build");
    let target = target.to_str().expect("yol");
    let out = volt(
        dir,
        &["build", "--color", "never", "--target-dir", target],
        src,
    );
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

/// `volt check --format json`: (kod, birincil satır) listesi.
fn check(dir: &Path, src: &str) -> Vec<(String, u64)> {
    let out = volt(dir, &["check", "--format", "json"], src);
    let json: Value = serde_json::from_slice(&out.stdout).expect("JSON");
    json["diagnostics"]
        .as_array()
        .expect("dizi")
        .iter()
        .map(|d| {
            let line = d["spans"]
                .as_array()
                .and_then(|s| s.iter().find(|s| s["primary"] == true))
                .and_then(|s| s["start"]["line"].as_u64())
                .unwrap_or(0);
            (d["code"].as_str().unwrap_or_default().to_string(), line)
        })
        .collect()
}

fn codes(diags: &[(String, u64)]) -> Vec<&str> {
    let mut c: Vec<&str> = diags.iter().map(|(c, _)| c.as_str()).collect();
    c.sort_unstable();
    c
}

/// Düzleştirilmiş `Top`'ta reset'i bir flop çıkışından gelen asenkron
/// reset'li flop'lar: (flop saati, reset'ini süren flop'un saati) çiftleri.
/// Yosys yoksa `None`.
fn reset_release_clocks(dir: &Path) -> Option<Vec<(String, String)>> {
    let yosys = tools::require(tools::Tool::Yosys)?;
    let rtl = dir.join("build").join("rtl");
    std::fs::write(rtl.join("ext_stub.v"), EXT_STUB).expect("stub");
    let mut files: Vec<String> = std::fs::read_dir(&rtl)
        .expect("rtl")
        .map(|e| e.expect("girdi").path())
        .filter(|p| p.extension().is_some_and(|x| x == "sv"))
        .map(|p| format!("\"{}\"", p.display()))
        .collect();
    files.sort();
    let json = dir.join("top.json");
    let script = format!(
        "read_verilog \"{}\"; read_verilog -sv {}; hierarchy -check -top Top; proc; flatten; opt_clean; write_json \"{}\"",
        rtl.join("ext_stub.v").display(),
        files.join(" "),
        json.display()
    );
    let out = Command::new(&yosys)
        .args(["-q", "-p", &script])
        .output()
        .expect("yosys çalışmalı");
    assert!(
        out.status.success(),
        "yosys başarısız:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let net: Value =
        serde_json::from_slice(&std::fs::read(&json).expect("json")).expect("geçerli json");
    let cells: Vec<&Value> = net["modules"]["Top"]["cells"]
        .as_object()
        .expect("hücreler")
        .values()
        .filter(|c| c["type"] == "$adff")
        .map(|c| &c["connections"])
        .collect();
    // Q biti → o flop'un saati.
    let mut clock_of_q: HashMap<String, String> = HashMap::new();
    for c in &cells {
        for q in c["Q"].as_array().expect("Q") {
            clock_of_q.insert(q.to_string(), c["CLK"].to_string());
        }
    }
    Some(
        cells
            .iter()
            .filter_map(|c| {
                let [arst] = c["ARST"].as_array()?.as_slice() else {
                    return None;
                };
                let src = clock_of_q.get(&arst.to_string())?;
                Some((c["CLK"].to_string(), src.clone()))
            })
            .collect(),
    )
}

/// Tasarım kabul edilir, çocuğun `rst`'si `b_clk`'in zincirine bağlanır ve
/// (Yosys varsa) netlist'te her flop kendi saatinin zinciriyle bırakılır.
fn assert_released_on_own_clock(tag: &str, src: &str) {
    let dir = Dir::new(tag);
    let (accepted, text) = build(&dir.0, src);
    assert!(accepted, "{tag}: {text}");
    let top = std::fs::read_to_string(dir.0.join("build/rtl/Top.sv")).expect("Top.sv");
    // ADR-0065 §1-§2'nin bağlantı biçimi; seçim ADR-0152 C1.
    assert!(top.contains(".rst(rst_sync_b_clk_stage1)"), "{tag}:\n{top}");
    if let Some(pairs) = reset_release_clocks(&dir.0) {
        assert!(!pairs.is_empty(), "{tag}: zincirle bırakılan flop yok");
        for (flop, chain) in &pairs {
            assert_eq!(
                flop, chain,
                "{tag}: flop başka bir saatin zinciriyle bırakılıyor: {pairs:?}"
            );
        }
    }
}

#[test]
fn issue_507_child_reset_is_released_on_its_registers_clock() {
    assert_released_on_own_clock("d01", &d01());
    assert_released_on_own_clock("d02", &d02());
    assert_released_on_own_clock("d03", &d03());
}

#[test]
fn ui_fail_384_instance_clock_child_is_e4011_on_the_instance() {
    // d06: çocuğun flop'ları p.c0'da, öteki saati yalnız extern'e gider.
    // 0.1.8 osc'un zincirini bağlıyordu; şimdi d07 gibi E4011.
    let src = fixture("tests/ui/fail/384_child_reset_instance_clock.volt");
    let dir = Dir::new("384");
    let line = marked_line(&src);
    assert_eq!(check(&dir.0, &src), [("E4011".to_string(), line)]);
    let (accepted, text) = build(&dir.0, &src);
    assert!(!accepted && text.contains("error[E4011]"), "{text}");
    assert!(!dir.0.join("build/rtl/Top.sv").exists());
}

#[test]
fn ui_fail_385_chain_of_a_clock_without_reset_flops_is_e3003() {
    let src = fixture("tests/ui/fail/385_child_reset_chain_without_flop.volt");
    let dir = Dir::new("385");
    let line = marked_line(&src);
    let diags = check(&dir.0, &src);
    let errors: Vec<&(String, u64)> = diags.iter().filter(|(c, _)| c.starts_with('E')).collect();
    assert_eq!(errors, [&("E3003".to_string(), line)], "{diags:?}");
    // `volt build` aynı tanıyı verir ve SV yazmaz (ADR-0070).
    let (accepted, text) = build(&dir.0, &src);
    assert!(
        !accepted
            && text.contains(
                "error[E3003]: reset 'rst' of instance 'fb' is released on clock 'sys_clk', \
                 but the registers it resets run on 'pix_clk'"
            ),
        "{text}"
    );
    assert!(!dir.0.join("build/rtl/Top.sv").exists());
}

#[test]
fn help_of_the_chain_e3003_round_trips() {
    // ADR-0125 §4 / ADR-0099: help'in kodu tetikleyiciye uygulanınca hata
    // gider, yeni bir hata ya da güvenlik uyarısı çıkmaz. Fb ham reset'i
    // alır ve kendi saatlerinde senkronlar; W3010 da gider.
    let src = fixture("tests/ui/fail/385_child_reset_chain_without_flop.volt");
    let dir = Dir::new("385-help");
    let before = check(&dir.0, &src);
    assert_eq!(
        codes(&before),
        ["E3003", "W1004", "W3006", "W3010"],
        "{before:?}"
    );
    let fixed = src
        .replace(
            "    in  pix_clk : clock   @Pix\n    in  wa ",
            "    in  pix_clk : clock   @Pix\n    in  rst     : reset(sync, active_high)\n    in  wa ",
        )
        .replace("wd: true, ra: ra }", "wd: true, ra: ra, rst: rst }");
    assert_ne!(fixed, src);
    let after = check(&dir.0, &fixed);
    assert_eq!(codes(&after), ["W1004", "W3006"], "{after:?}");
    let (accepted, text) = build(&dir.0, &fixed);
    assert!(accepted, "{text}");
}

/// `//~^ ERROR` işaretinin üstündeki satır (1 tabanlı).
fn marked_line(src: &str) -> u64 {
    src.lines()
        .position(|l| l.trim_start().starts_with("//~^ ERROR"))
        .expect("işaret") as u64
}
