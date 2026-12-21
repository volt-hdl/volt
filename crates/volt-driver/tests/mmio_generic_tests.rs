//! Generic `@mmio` modülü (#516): sürücü istenince E0003, SV yine üretilir.
//!
//! Generic bir `@mmio` modülünün her örneği ayrı bir modüldür (`Pwm<8>` →
//! `Pwm_8`), ama register haritası şablonun adını taşır. 0.1.23'te:
//! - `--emit=c,rust,regmap` hiçbir şey yazmıyor ve "no @mmio module in the
//!   unit" diyordu, çıkış kodu 0'dı;
//! - örneklenmemiş generic modülde ise SV'si olmayan bir donanımın
//!   sürücüsünü yazıyordu.
//!
//! Bakımcının kararı (#516, seçenek C, yalnız sürücü istendiğinde):
//! - Generic `@mmio` modülü olan birimde `--emit=c|rust|regmap|regmap-md`
//!   ve `--check-regmap` E0003 ile durur; çıkış kodu derleme hatasının
//!   kodu 1'dir (cli-contract §2).
//! - İleti modülün adını ve #516'yı anar.
//! - `volt check`, `volt build` ve `--emit=sva` bugünkü gibi geçer.
//!   Emsal: `--emit=sva`'da yalnız o çıktıda verilen E0003 (sv-mapping);
//!   ilke ADR-0160 (istenen çıktı üretilemezse başarı yok).
//!
//! Beklenen değerler elle, karardan; derleyicinin çıktısından değil.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

const PWM: &str = "@mmio(base = 0x4001_0000, bus = AXI4Lite)
pub module Pwm<const W : u32> {
    in  clk : clock
    out o   : bool
    @reg(offset = 0x00, access = ReadWrite)
    control : {
        enable : bool,
        @reserved : bits<31>,
    }
    o = regs.control.enable
}
";

/// `Pwm<8>`'i örnekleyen üst modül; bus portları düz portlardır.
const TOP: &str = "
pub module Top {
    in  clk : clock
    in  aw_addr : u32
    in  aw_prot : u3
    in  aw_valid : bool
    out aw_ready : bool
    in  w_data : u32
    in  w_strb : u4
    in  w_valid : bool
    out w_ready : bool
    out b_resp : u2
    out b_valid : bool
    in  b_ready : bool
    in  ar_addr : u32
    in  ar_prot : u3
    in  ar_valid : bool
    out ar_ready : bool
    out r_data : u32
    out r_resp : u2
    out r_valid : bool
    in  r_ready : bool
    out o   : bool
    let p = Pwm<8> { clk: clk, aw_addr: aw_addr, aw_prot: aw_prot, aw_valid: aw_valid,
        w_data: w_data, w_strb: w_strb, w_valid: w_valid, b_ready: b_ready,
        ar_addr: ar_addr, ar_prot: ar_prot, ar_valid: ar_valid, r_ready: r_ready }
    aw_ready = p.aw_ready
    w_ready = p.w_ready
    b_resp = p.b_resp
    b_valid = p.b_valid
    ar_ready = p.ar_ready
    r_data = p.r_data
    r_resp = p.r_resp
    r_valid = p.r_valid
    o = p.o
}
";

/// Generic olmayan bir `@mmio` modülü (aynı birimde ikinci modül).
const GPIO: &str = "
@mmio(base = 0x4000_0000, bus = AXI4Lite)
pub module Gpio {
    in  clk : clock
    out led : bool
    @reg(offset = 0x00, access = ReadWrite)
    out_reg : {
        led : bool,
        @reserved : bits<31>,
    }
    led = regs.out_reg.led
}
";

struct Run {
    out: Output,
    dir: PathBuf,
}

impl Run {
    fn code(&self) -> Option<i32> {
        self.out.status.code()
    }
    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.out.stderr).into_owned()
    }
    fn json(&self) -> Value {
        serde_json::from_slice(&self.out.stdout).unwrap_or_else(|e| {
            panic!(
                "JSON değil ({e}): {}\n{}",
                String::from_utf8_lossy(&self.out.stdout),
                self.stderr()
            )
        })
    }
    /// `build/` altındaki dosyalar, göreli ve sıralı.
    fn written(&self) -> Vec<String> {
        let mut found = Vec::new();
        walk(&self.dir.join("build"), &self.dir.join("build"), &mut found);
        found.sort();
        found
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(base, &p, out);
        } else {
            let rel = p.strip_prefix(base).unwrap().to_string_lossy();
            out.push(rel.replace('\\', "/"));
        }
    }
}

/// `src`'yi geçici bir dizinde `case.volt` olarak yazar ve `volt` ile
/// koşar; çıktı dizini `build/`.
fn volt(tag: &str, src: &str, args: &[&str]) -> Run {
    let dir = std::env::temp_dir().join(format!("volt-mmio-generic-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("case.volt"), src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .arg("--lang")
        .arg("en")
        .args(args)
        .current_dir(&dir)
        .output()
        .expect("volt çalışmalı");
    Run { out, dir }
}

fn build(tag: &str, src: &str, extra: &[&str]) -> Run {
    let mut args = vec!["build", "case.volt", "--target-dir", "build"];
    args.extend_from_slice(extra);
    volt(tag, src, &args)
}

/// JSON zarfındaki tanılar: (kod, birincil satır, ileti).
fn diags(v: &Value) -> Vec<(String, u64, String)> {
    v["diagnostics"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|d| {
            let line = d["spans"]
                .as_array()
                .and_then(|s| s.iter().find(|s| s["primary"] == true))
                .and_then(|s| s["start"]["line"].as_u64())
                .unwrap_or_default();
            (
                d["code"].as_str().unwrap_or_default().to_string(),
                line,
                d["message"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect()
}

fn instantiated() -> String {
    format!("{PWM}{TOP}")
}

/// Sürücü isteyen her bayrak: tek E0003, `@mmio` satırında (1), ileti
/// modülün adını ve #516'yı anar; çıkış kodu 1, `build/` boş, yanlış not
/// yok.
#[test]
fn a_driver_request_for_a_generic_mmio_module_is_e0003() {
    let src = instantiated();
    for flag in [
        "--emit=c",
        "--emit=rust",
        "--emit=regmap",
        "--emit=regmap-md",
        "--emit=c,rust,regmap",
        "--emit=sva,c",
        "--check-regmap",
    ] {
        let tag = flag.trim_start_matches('-').replace([',', '='], "-");
        let run = build(&tag, &src, &[flag]);
        assert_eq!(run.code(), Some(1), "{flag}: {}", run.stderr());
        let err = run.stderr();
        assert!(!err.contains("no @mmio module"), "{flag}: {err}");
        assert!(err.contains("error[E0003]"), "{flag}: {err}");
        assert_eq!(run.written(), Vec::<String>::new(), "{flag}");

        let json = build(&format!("{tag}-json"), &src, &[flag, "--format", "json"]);
        assert_eq!(json.code(), Some(1), "{flag}");
        let got = diags(&json.json());
        assert_eq!(got.len(), 1, "{flag}: {got:#?}");
        let (code, line, message) = &got[0];
        assert_eq!((code.as_str(), *line), ("E0003", 1), "{flag}: {message}");
        assert!(message.contains("'Pwm'"), "{flag}: {message}");
        assert!(message.contains("#516"), "{flag}: {message}");
        assert!(
            message.contains("generic @mmio module"),
            "{flag}: {message}"
        );
    }
}

/// Örneklenmemiş generic `@mmio` modülü: 0.1.23 SV yazmadan `pwm.h`
/// yazıyordu (donanımı olmayan sürücü). Şimdi aynı E0003.
#[test]
fn a_driver_request_for_an_uninstantiated_generic_mmio_module_is_e0003() {
    let run = build("uninst", PWM, &["--emit=c", "--format", "json"]);
    assert_eq!(run.code(), Some(1));
    let codes: Vec<String> = diags(&run.json()).into_iter().map(|d| d.0).collect();
    assert!(codes.contains(&"E0003".to_string()), "{codes:?}");
    assert_eq!(run.written(), Vec::<String>::new());
}

/// Aynı birimde generic olmayan bir `@mmio` modülü de varsa birim yine
/// durur: kural birim düzeyindedir, yarım bir sürücü kümesi yazılmaz.
#[test]
fn a_unit_with_a_generic_and_a_plain_mmio_module_writes_no_driver() {
    let src = format!("{}{GPIO}", instantiated());
    let run = build("mixed", &src, &["--emit=c", "--format", "json"]);
    assert_eq!(run.code(), Some(1));
    let got = diags(&run.json());
    assert_eq!(got.len(), 1, "{got:#?}");
    assert_eq!((got[0].0.as_str(), got[0].1), ("E0003", 1));
    assert_eq!(run.written(), Vec::<String>::new());
}

/// Sürücü istenmezse bugünkü gibi: `volt check` tanısız, `volt build`
/// ve `--emit=sva` çıkış 0 ile `Pwm_8.sv`'yi yazar.
#[test]
fn check_build_and_sva_of_a_generic_mmio_module_still_pass() {
    let src = instantiated();
    let check = volt("check", &src, &["check", "case.volt", "--format", "json"]);
    assert_eq!(check.code(), Some(0), "{}", check.stderr());
    assert_eq!(diags(&check.json()), vec![]);
    for (tag, extra) in [("plain", &[][..]), ("sva", &["--emit=sva"][..])] {
        let run = build(tag, &src, extra);
        assert_eq!(run.code(), Some(0), "{tag}: {}", run.stderr());
        let files = run.written();
        assert!(
            files.contains(&"rtl/Pwm_8.sv".to_string()),
            "{tag}: {files:?}"
        );
        assert!(
            files.contains(&"rtl/Top.sv".to_string()),
            "{tag}: {files:?}"
        );
        assert!(
            !files.iter().any(|f| f.starts_with("sw/")),
            "{tag}: {files:?}"
        );
    }
}

/// Generic olmayan `@mmio` modülünün sürücüsü değişmez.
#[test]
fn a_plain_mmio_module_still_gets_its_driver() {
    let run = build("plain-gpio", GPIO, &["--emit=c,rust,regmap"]);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(
        run.written()
            .into_iter()
            .filter(|f| f.starts_with("sw/"))
            .collect::<Vec<_>>(),
        vec!["sw/gpio.h", "sw/gpio.json", "sw/gpio.rs"]
    );
}
