//! `volt verify`'ın raporu (ADR-0165): sby'nin sonucu özetlenirken bilgi
//! kaybolmaz ve eski kalmaz.
//!
//! - #107: cover kipinde ulaşılmayan kullanıcı cover'ı "violated" değil,
//!   "not reached within depth N" diye yazılır; karşı örnekten söz
//!   edilmez. Çıkış 6 (ADR-0086, değişmedi).
//! - #611: cover kipinde sby her cover'ın sonucunu bildirir: ulaşılmayan
//!   her kullanıcı cover'ı kendi E5001'ini alır (SV sırasıyla), ulaşılan
//!   cover JSON'da `pass`; özet başarısız özellik sayar, modül değil.
//! - #108: bir görev başlarken o görevin önceki `<görev>_cex.vcd` ve
//!   `<görev>_induct.vcd` izleri (ve Volt'un oturumları) silinir:
//!   `build/formal/`'daki iz her zaman son koşunundur.
//! - #572: araç hatasında Yosys'in `ERROR:` satırları, `extern_<ad>`
//!   kopyası kullanıcının dosyasına çevrilerek gösterilir; özet hiçbir
//!   özelliğin denetlenmediğini söyler, "0 of N properties failed" demez.
//! - #573: Yosys'in port boyutlandırma uyarısı gösterilir (yalnız
//!   gösterim: çıkış kodu değişmez).
//! - JSON zarfının `success`'i çıkış koduyla aynıdır: araç hatası (3) ve
//!   zaman aşımı (8) `success: false`.
//!
//! Sahte sby (VOLT_SBY) ile araçsız uçtan uca; satırlar Docker'daki
//! `hdlc/formal:all` (sby 0.36, Yosys 0.66) çıktısından alındı
//! (ölçüm 2026-12-03). Gerçek sby varsa (CI'ın araçlı işi) aynı dört
//! durum gerçek araçla da sınanır.

mod tools;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tools::Tool;

fn volt() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_volt"));
    // Araç arka ucu açık: sby yoksa Docker'a sessizce düşülmez.
    cmd.env("VOLT_TOOL_BACKEND", "local");
    cmd.env_remove("VOLT_LANG");
    cmd
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-vreport-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    dir
}

/// Sahte sby'nin bir adımı.
enum Step {
    Echo(String),
    /// Göreli yola `dummy` içerikli bir dosya yaz (dizinleriyle).
    File(&'static str),
}

fn echo(line: &str) -> Step {
    Step::Echo(line.to_string())
}

#[cfg(windows)]
fn write_fake_sby(dir: &Path, steps: &[Step], exit: i32) -> PathBuf {
    let path = dir.join("sby.bat");
    let mut script = String::from("@echo off\r\n");
    for step in steps {
        match step {
            Step::Echo(line) => script.push_str(&format!("echo {line}\r\n")),
            Step::File(rel) => {
                let rel = rel.replace('/', "\\");
                if let Some((parent, _)) = rel.rsplit_once('\\') {
                    script.push_str(&format!("mkdir {parent} 2>nul\r\n"));
                }
                script.push_str(&format!("echo dummy> {rel}\r\n"));
            }
        }
    }
    script.push_str(&format!("exit /b {exit}\r\n"));
    std::fs::write(&path, script).expect("sahte sby yazılmalı");
    path
}

#[cfg(unix)]
fn write_fake_sby(dir: &Path, steps: &[Step], exit: i32) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("sby");
    let mut script = String::from("#!/bin/sh\n");
    for step in steps {
        match step {
            // Tek tırnaklı sh dizgesinde `'` yalnız '\'' ile yazılır;
            // Yosys satırları `'` ve ters tırnak taşır.
            Step::Echo(line) => {
                let quoted = line.replace('\'', r"'\''");
                script.push_str(&format!("echo '{quoted}'\n"));
            }
            Step::File(rel) => {
                if let Some((parent, _)) = rel.rsplit_once('/') {
                    script.push_str(&format!("mkdir -p {parent}\n"));
                }
                script.push_str(&format!("echo dummy > {rel}\n"));
            }
        }
    }
    script.push_str(&format!("exit {exit}\n"));
    std::fs::write(&path, script).expect("sahte sby yazılmalı");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    path
}

fn verify(dir: &Path, file: &str, sby: &Path, extra: &[&str]) -> Output {
    volt()
        .args(["--lang", "en", "verify", "-j", "1"])
        .args(extra)
        .arg("--target-dir")
        .arg(dir)
        .arg(dir.join(file))
        .current_dir(dir)
        .env("VOLT_SBY", sby)
        .output()
        .expect("volt çalışmalı")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

// ── #107: cover kipinde ulaşılmayan kullanıcı cover'ı ──────────────────

/// Kitabın `occupancy.volt`'u, üstteki `requires` aşırı katı
/// (`requires: !push`): `full` hiçbir derinlikte olamaz (seviye 0'da
/// kalır). Elle: `push` hiç 1 olmaz, `level_r` yalnız `pop && !push` ile
/// azalır, `requires: !(pop && empty)` 0'dan azalmayı yasaklar; `full`
/// (`level_r == 4`) ulaşılamaz.
const OCCUPANCY_STRICT: &str = "\
pub module Occupancy {
    in  clk   : clock
    in  push  : bool
    in  pop   : bool
    out level : u3
    out full  : bool
    out empty : bool

    requires: !push
    requires: !(pop && empty)

    reg level_r : u3 = 0

    on clk {
        if push && !pop {
            level_r <= level_r + 1
        } else if pop && !push {
            level_r <= level_r - 1
        }
    }

    level = level_r
    full  = level_r == 4
    empty = level_r == 0

    invariant: level_r <= 4
    cover: full
}
";

/// Üretilen SV'de `marker`'ın 1 tabanlı satırı (ilk koşu yalnız dosyaları
/// üretir; sahte sby araç hatası verir).
fn sv_line_of(dir: &Path, file: &str, job: &str, marker: &str) -> usize {
    let sby = write_fake_sby(dir, &[echo("SBY 1 [none] DONE (ERROR, rc=16)")], 16);
    verify(dir, file, &sby, &[]);
    let sv = std::fs::read_to_string(dir.join("formal").join(format!("{job}.sv"))).expect("SV");
    sv.lines()
        .position(|l| l.contains(marker))
        .map(|i| i + 1)
        .expect(marker)
}

fn unreached_cover_run(tag: &str, extra: &[&str]) -> (Output, PathBuf) {
    let dir = temp_dir(tag);
    std::fs::write(dir.join("occupancy.volt"), OCCUPANCY_STRICT).expect("kaynak");
    let line = sv_line_of(&dir, "occupancy.volt", "occupancy", "volt:cov_0");
    let task = "occupancy_occupancy";
    let sby = write_fake_sby(
        &dir,
        &[
            echo(&format!(
                "SBY 19:00:11 [{task}] engine_0: ##   0:00:00  Checking cover reachability in step 19.."
            )),
            echo(&format!(
                "SBY 19:00:11 [{task}] engine_0: ##   0:00:00  Unreached cover statement at occupancy.sv:{line}.27-{line}.40 ($cover$occupancy.sv:{line}$14)."
            )),
            echo(&format!("SBY 19:00:11 [{task}] DONE (FAIL, rc=2)")),
        ],
        2,
    );
    let mut args = vec!["--mode", "cover"];
    args.extend_from_slice(extra);
    (verify(&dir, "occupancy.volt", &sby, &args), dir)
}

/// #107 (failed before, passes after): E5001 kalır, çıkış 6; ama ileti
/// "not reached", "violated" değil; karşı örnekten söz edilmez.
#[test]
fn unreached_user_cover_says_not_reached_not_violated() {
    let (out, dir) = unreached_cover_run("cov", &[]);
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(6), "{err}");
    assert!(err.contains("error[E5001]: cover not reached"), "{err}");
    assert!(err.contains("not reached within depth 20"), "{err}");
    assert!(
        err.contains("Occupancy.cov_0  E5001 cover not reached within depth 20"),
        "{err}"
    );
    assert!(
        err.contains("check the 'requires' and 'assume' contracts, or try a larger --depth"),
        "{err}"
    );
    for wrong in [
        "violated",
        "does not hold for every reachable state",
        "counterexample",
    ] {
        assert!(!err.contains(wrong), "'{wrong}' yazılmamalı:\n{err}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// #107, JSON: tanı aynı metni taşır; kontratın durumu `fail` kalır
/// (kullanıcı cover'ı ulaşılmadı: başarısızlık, ADR-0086).
#[test]
fn unreached_user_cover_json_carries_the_same_words() {
    let (out, dir) = unreached_cover_run("covjson", &["--format", "json"]);
    assert_eq!(out.status.code(), Some(6), "{}", stderr(&out));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON zarfı");
    assert_eq!(v["success"], false);
    let d = &v["diagnostics"][0];
    assert_eq!(d["code"], "E5001");
    assert_eq!(d["message"], "cover not reached");
    assert_eq!(d["spans"][0]["label"], "not reached within depth 20");
    let text = d.to_string();
    assert!(!text.contains("violated"), "{text}");
    assert!(!text.contains("counterexample"), "{text}");
    let cover = v["verify"]["properties"]
        .as_array()
        .expect("dizi")
        .iter()
        .find(|p| p["name"] == "cov_0")
        .expect("cov_0")
        .clone();
    assert_eq!(cover["status"], "fail");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Cover kipinde bir ASSERT bozulursa ileti değişmez (karşı örnek vardır).
#[test]
fn assert_failure_in_cover_mode_stays_violated() {
    let dir = temp_dir("covassert");
    std::fs::write(dir.join("occupancy.volt"), OCCUPANCY_STRICT).expect("kaynak");
    let line = sv_line_of(&dir, "occupancy.volt", "occupancy", "volt:inv_0");
    let task = "occupancy_occupancy";
    let sby = write_fake_sby(
        &dir,
        &[
            echo(&format!(
                "SBY 19:00:11 [{task}] engine_0: ##   0:00:00  Checking assertions in step 4.."
            )),
            echo(&format!(
                "SBY 19:00:11 [{task}] engine_0: ##   0:00:00  Assert failed in Occupancy: occupancy.sv:{line}.1-{line}.5"
            )),
            echo(&format!("SBY 19:00:11 [{task}] DONE (FAIL, rc=2)")),
        ],
        2,
    );
    let out = verify(&dir, "occupancy.volt", &sby, &["--mode", "cover"]);
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(6), "{err}");
    assert!(err.contains("error[E5001]: contract violated"), "{err}");
    assert!(err.contains("violated at cycle 4"), "{err}");
    assert!(!err.contains("not reached"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

// ── #611: cover kipinde sby her cover'ın sonucunu bildirir ─────────────

/// Issue #611'in tasarımı. Elle: `r` ve `s` false başlar; `r <= r && a`
/// ve `s <= s` onları hiçbir zaman true yapmaz, `a` serbest girdidir.
/// C2: cov_0 (`r`) ve cov_1 (`s`) ulaşılamaz, cov_2 (`a`) ulaşılır.
/// C3: cov_0 (`a`) ulaşılır, cov_1 (`r`) ve cov_2 (`r && a`) ulaşılamaz.
const COVERS_C2_C3: &str = "\
module C2 {
    in  clk : clock
    in  a   : bool
    out q   : bool
    reg r : bool = false
    reg s : bool = false
    on clk {
        r <= r && a
        s <= s
    }
    q = r
    cover: r
    cover: s
    cover: a
}
module C3 {
    in  clk : clock
    in  a   : bool
    out q   : bool
    reg r : bool = false
    on clk { r <= r && a }
    q = r
    cover: a
    cover: r
    cover: r && a
}
";

/// Üretilen SV'de `module` başlığından sonraki `marker` satırı (1 tabanlı).
fn sv_line_in(sv: &str, module: &str, marker: &str) -> usize {
    let start = sv
        .lines()
        .position(|l| l.starts_with(&format!("module {module} ")))
        .unwrap_or_else(|| panic!("module {module} yok:\n{sv}"));
    sv.lines()
        .enumerate()
        .skip(start)
        .find(|(_, l)| l.contains(marker))
        .map(|(i, _)| i + 1)
        .unwrap_or_else(|| panic!("{module} {marker} yok:\n{sv}"))
}

/// Gerçek sby 0.36 cover günlüğünün satırları (hdlc/formal:all, ölçüm
/// 2026-12-07): ulaşılan her cover adımıyla, ulaşılmayanlar sonda; özet
/// satırları da (küçük harfle) aynı cover'ları sayar.
fn cover_log(task: &str, module: &str, reached: &[usize], unreached: &[usize]) -> Vec<Step> {
    let pre = format!("SBY 23:24:32 [{task}]");
    let mut steps = vec![echo(&format!(
        "{pre} engine_0: ##   0:00:00  Checking cover reachability in step 0.."
    ))];
    for l in reached {
        steps.push(echo(&format!(
            "{pre} engine_0: ##   0:00:00  Reached cover statement in step 2 at {module}: c.sv:{l}.21-{l}.30 (_witness_.check_cover_c_sv_{l}_5)"
        )));
    }
    for l in unreached {
        steps.push(echo(&format!(
            "{pre} engine_0: ##   0:00:00  Unreached cover statement at {module}: c.sv:{l}.21-{l}.30 (_witness_.check_cover_c_sv_{l}_5)"
        )));
    }
    steps.push(echo(&format!(
        "{pre} summary: engine_0 (smtbmc boolector) returned FAIL"
    )));
    for l in reached {
        steps.push(echo(&format!(
            "{pre} summary:   reached cover statement {module}._witness_.check_cover_c_sv_{l}_5 at c.sv:{l}.21-{l}.30 step 2"
        )));
    }
    steps.push(echo(&format!("{pre} summary: unreached cover statements:")));
    for l in unreached {
        steps.push(echo(&format!(
            "{pre} summary:   {module}._witness_.check_cover_c_sv_{l}_5 at c.sv:{l}.21-{l}.30"
        )));
    }
    steps.push(echo(&format!("{pre} DONE (FAIL, rc=2)")));
    steps
}

/// C2/C3'ü sahte sby ile koşturur: sby'nin satırları SV'deki gerçek
/// cover satırlarına işaret eder.
fn covers_run(tag: &str, extra: &[&str]) -> (Output, PathBuf) {
    let dir = temp_dir(tag);
    std::fs::write(dir.join("c.volt"), COVERS_C2_C3).expect("kaynak");
    sv_line_of(&dir, "c.volt", "c", "volt:cov_0");
    let sv = std::fs::read_to_string(dir.join("formal").join("c.sv")).expect("SV");
    let at = |m: &str, c: &str| sv_line_in(&sv, m, &format!("volt:{c}"));
    let mut steps = cover_log(
        "c_c2",
        "C2",
        &[at("C2", "cov_2")],
        &[at("C2", "cov_0"), at("C2", "cov_1")],
    );
    steps.extend(cover_log(
        "c_c3",
        "C3",
        &[at("C3", "cov_0")],
        &[at("C3", "cov_1"), at("C3", "cov_2")],
    ));
    let sby = write_fake_sby(&dir, &steps, 2);
    let mut args = vec!["--mode", "cover", "--depth", "8"];
    args.extend_from_slice(extra);
    (verify(&dir, "c.volt", &sby, &args), dir)
}

/// #611 (failed before, passes after): ulaşılmayan her kullanıcı cover'ı
/// kendi E5001'ini alır, SV sırasıyla; ulaşılan cover başarısızlık
/// listesinde yoktur; özet başarısız ÖZELLİK sayar (4), modül değil (2).
#[test]
fn every_unreached_cover_gets_its_own_e5001() {
    let (out, dir) = covers_run("cov611", &[]);
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(6), "{err}");
    assert_eq!(
        err.matches("error[E5001]: cover not reached").count(),
        4,
        "{err}"
    );
    // Kaynak satırları: C2'nin cover'ları 12-14, C3'ünkü 23-25.
    let at: Vec<usize> = ["c.volt:12:", "c.volt:13:", "c.volt:24:", "c.volt:25:"]
        .iter()
        .map(|l| err.find(l).unwrap_or_else(|| panic!("{l} yok:\n{err}")))
        .collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "SV sırası: {err}");
    for reached in ["c.volt:14:", "c.volt:23:"] {
        assert!(!err.contains(reached), "{reached} ulaşıldı:\n{err}");
    }
    let failures = [
        "C2.cov_0  E5001 cover not reached within depth 8\n",
        "C2.cov_1  E5001 cover not reached within depth 8\n",
        "C3.cov_1  E5001 cover not reached within depth 8\n",
        "C3.cov_2  E5001 cover not reached within depth 8\n",
    ];
    let pos: Vec<usize> = failures
        .iter()
        .map(|l| err.find(l).unwrap_or_else(|| panic!("{l} yok:\n{err}")))
        .collect();
    assert!(pos.windows(2).all(|w| w[0] < w[1]), "kaynak sırası: {err}");
    assert!(
        !err.contains("C2.cov_2  E5001") && !err.contains("C3.cov_0  E5001"),
        "{err}"
    );
    assert!(err.contains("Result 4 of 6 properties failed in"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #611, JSON: ulaşılan cover `pass`, ulaşılmayan her cover `fail` ve
/// kendi tanısı; hiçbiri `unproven` değil (sby her cover'ı bildirdi).
#[test]
fn reached_covers_pass_and_every_unreached_cover_fails_in_json() {
    let (out, dir) = covers_run("cov611json", &["--format", "json"]);
    assert_eq!(out.status.code(), Some(6), "{}", stderr(&out));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON zarfı");
    assert_eq!(v["success"], false);
    let props: Vec<(String, String)> = v["verify"]["properties"]
        .as_array()
        .expect("dizi")
        .iter()
        .map(|p| {
            (
                format!(
                    "{}.{}",
                    p["module"].as_str().unwrap(),
                    p["name"].as_str().unwrap()
                ),
                p["status"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let expected = [
        ("C2.cov_0", "fail"),
        ("C2.cov_1", "fail"),
        ("C2.cov_2", "pass"),
        ("C3.cov_0", "pass"),
        ("C3.cov_1", "fail"),
        ("C3.cov_2", "fail"),
    ];
    let expected: Vec<(String, String)> = expected
        .iter()
        .map(|(n, s)| (n.to_string(), s.to_string()))
        .collect();
    assert_eq!(props, expected);
    let lines: Vec<u64> = v["diagnostics"]
        .as_array()
        .expect("tanılar")
        .iter()
        .map(|d| {
            assert_eq!(d["code"], "E5001");
            assert_eq!(d["message"], "cover not reached");
            d["spans"][0]["start"]["line"].as_u64().expect("satır")
        })
        .collect();
    assert_eq!(lines, [12, 13, 24, 25]);
    let mods = v["verify"]["modules"].as_array().expect("modüller");
    assert!(mods.iter().all(|m| m["status"] == "fail"), "{mods:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// ADR-0086 aynen: derinliği yetmeyen otomatik sayaç cover'ı nottur
/// (`needs-depth`); yanındaki iki ulaşılmayan kullanıcı cover'ı ayrı
/// E5001'ler, ulaşılan kullanıcı cover'ı `pass`.
const COVERS_WITH_AUTO: &str = "\
module Deep {
    in  clk : clock
    in  a   : bool
    out q   : u8
    reg c : u8 = 0
    reg s : bool = false
    on clk {
        if c != 255 { c <= c + 1 }
        s <= s
    }
    q = c
    cover: s
    cover: a
    cover: s && a
}
";

fn auto_cover_run(tag: &str, extra: &[&str]) -> (Output, PathBuf) {
    let dir = temp_dir(tag);
    std::fs::write(dir.join("c.volt"), COVERS_WITH_AUTO).expect("kaynak");
    sv_line_of(&dir, "c.volt", "c", "volt:cov_0");
    let sv = std::fs::read_to_string(dir.join("formal").join("c.sv")).expect("SV");
    assert!(sv.contains("auto counter wrap: c == 255"), "{sv}");
    let at = |c: &str| sv_line_in(&sv, "Deep", &format!("volt:{c}"));
    // cov_0..cov_2 kullanıcının, cov_3 otomatik sarma cover'ı.
    let steps = cover_log(
        "c_deep",
        "Deep",
        &[at("cov_1")],
        &[at("cov_3"), at("cov_0"), at("cov_2")],
    );
    let sby = write_fake_sby(&dir, &steps, 2);
    let mut args = vec!["--mode", "cover", "--depth", "8"];
    args.extend_from_slice(extra);
    (verify(&dir, "c.volt", &sby, &args), dir)
}

/// #611 (failed before, passes after).
#[test]
fn auto_cover_notes_stay_next_to_several_unreached_user_covers() {
    let (out, dir) = auto_cover_run("cov611auto", &[]);
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(6), "{err}");
    assert!(
        err.contains("Note Deep.cov_3: auto cover 'c == 255'") && err.contains("needs --depth"),
        "{err}"
    );
    assert_eq!(
        err.matches("error[E5001]: cover not reached").count(),
        2,
        "{err}"
    );
    assert!(
        err.contains("c.volt:12:") && err.contains("c.volt:14:"),
        "{err}"
    );
    assert!(!err.contains("auto-generated counter wrap"), "{err}");
    assert!(
        err.contains("Deep.cov_0  E5001 cover not reached within depth 8\n")
            && err.contains("Deep.cov_2  E5001 cover not reached within depth 8\n"),
        "{err}"
    );
    assert!(
        err.contains(
            "Result 2 of 4 properties failed, 1 auto cover(s) not reached at this depth in"
        ),
        "{err}"
    );

    let (out, dir2) = auto_cover_run("cov611autojson", &["--format", "json"]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON zarfı");
    let statuses: Vec<&str> = v["verify"]["properties"]
        .as_array()
        .expect("dizi")
        .iter()
        .map(|p| p["status"].as_str().unwrap())
        .collect();
    assert_eq!(statuses, ["fail", "pass", "fail", "needs-depth"]);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

/// Yerleşik primitif: SyncFifo'nun otomatik cover'ları (`f_cov_0` dolu,
/// `f_cov_1` boş) SV'de kullanıcının cover'larından önce gelir. Elle: `s`
/// false başlar ve `s <= s` onu değiştirmez; cov_0 (`s`) ulaşılamaz.
const COVERS_WITH_FIFO: &str = "\
module V {
    in  clk : clock
    in  d   : u8
    in  we  : bool
    out q   : u8
    let f = SyncFifo<u8, 2> { clk: clk, wr_data: d, wr_en: we, rd_en: true }
    q = f.rd_data
    reg s : bool = false
    on clk { s <= s }
    cover: s
    cover: we
}
";

/// #611 (failed before, passes after): ulaşılmayan primitif cover'ı
/// kullanıcının ulaşılmayan cover'ını gizlemez; ikisi de E5001, SV
/// sırasıyla (önce primitif).
#[test]
fn an_unreached_primitive_cover_does_not_hide_the_users() {
    let dir = temp_dir("cov611fifo");
    std::fs::write(dir.join("v.volt"), COVERS_WITH_FIFO).expect("kaynak");
    sv_line_of(&dir, "v.volt", "v", "volt:cov_0");
    let sv = std::fs::read_to_string(dir.join("formal").join("v.sv")).expect("SV");
    let at = |c: &str| sv_line_in(&sv, "V", &format!("// volt:{c}"));
    assert!(at("f_cov_0") < at("cov_0"), "{sv}");
    let steps = cover_log(
        "v_v",
        "V",
        &[at("f_cov_1"), at("cov_1")],
        &[at("f_cov_0"), at("cov_0")],
    );
    let sby = write_fake_sby(&dir, &steps, 2);
    let args = ["--mode", "cover", "--depth", "12"];
    let out = verify(&dir, "v.volt", &sby, &args);
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(6), "{err}");
    assert_eq!(
        err.matches("error[E5001]: cover not reached").count(),
        2,
        "{err}"
    );
    let fifo = err.find("v.volt:6:").expect("primitifin satırı");
    let user = err.find("v.volt:10:").expect("kullanıcının cover'ı");
    assert!(fifo < user, "{err}");
    assert!(
        err.contains("V.f_cov_0  E5001 cover not reached within depth 12\n")
            && err.contains("V.cov_0  E5001 cover not reached within depth 12\n"),
        "{err}"
    );

    let json = [&args[..], &["--format", "json"]].concat();
    let out = verify(&dir, "v.volt", &sby, &json);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON zarfı");
    let status = |name: &str| {
        v["verify"]["properties"]
            .as_array()
            .expect("dizi")
            .iter()
            .find(|p| p["name"] == name)
            .unwrap_or_else(|| panic!("{name} yok: {v}"))["status"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(
        ["f_cov_0", "f_cov_1", "cov_0", "cov_1"].map(status),
        ["fail", "pass", "fail", "pass"]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ── #108: eski izler ──────────────────────────────────────────────────

const THREE_STEP: &str = "\
@no_auto_contracts
module Count {
    in  clk : clock
    in  en  : bool
    out q   : u4

    reg c : u4 = 0
    on clk {
        if en && c != 9 { c <= c + 1 }
    }
    q = c

    invariant: c <= 9
}
";

/// #108 (failed before, passes after): FAIL karşı örnek yazar; ardından
/// geçen koşu onu siler. Aynısı prove UNKNOWN'ın tümevarım izi için.
#[test]
fn a_passing_run_removes_the_traces_of_an_earlier_failure() {
    let dir = temp_dir("stale");
    std::fs::write(dir.join("count.volt"), THREE_STEP).expect("kaynak");
    let task = "count_count";
    let cex = dir.join("formal").join("count_cex.vcd");
    let induct = dir.join("formal").join("count_induct.vcd");

    let failing = write_fake_sby(
        &dir,
        &[
            Step::File("count_count/engine_0/trace.vcd"),
            echo(&format!(
                "SBY 12:00:01 [{task}] engine_0: ## 0:00:00 Checking assertions in step 3.."
            )),
            echo(&format!(
                "SBY 12:00:01 [{task}] engine_0: ## 0:00:00 Assert failed in Count: count.sv:9999.1-9999.5"
            )),
            echo(&format!("SBY 12:00:01 [{task}] DONE (FAIL, rc=2)")),
        ],
        2,
    );
    let out = verify(&dir, "count.volt", &failing, &[]);
    assert_eq!(out.status.code(), Some(6), "{}", stderr(&out));
    assert!(cex.is_file(), "karşı örnek yazılmalı: {}", stderr(&out));

    let unknown = write_fake_sby(
        &dir,
        &[
            Step::File("count_count/engine_0/trace_induct.vcd"),
            echo(&format!(
                "SBY 16:34:39 [{task}] engine_0.induction: ##   0:00:00  Assert failed in Count: count.sv:9999.20-9999.42"
            )),
            echo(&format!("SBY 16:34:39 [{task}] DONE (UNKNOWN, rc=4)")),
        ],
        4,
    );
    let out = verify(&dir, "count.volt", &unknown, &["--mode", "prove"]);
    assert_eq!(out.status.code(), Some(7), "{}", stderr(&out));
    assert!(induct.is_file(), "tümevarım izi yazılmalı");
    assert!(
        !cex.exists(),
        "UNKNOWN koşusundan sonra önceki FAIL'in izi kalmamalı"
    );

    let passing = write_fake_sby(
        &dir,
        &[echo(&format!("SBY 12:00:02 [{task}] DONE (PASS, rc=0)"))],
        0,
    );
    let out = verify(&dir, "count.volt", &passing, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(
        !cex.exists() && !induct.exists(),
        "geçen koşudan sonra iz kalmamalı"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Kullanıcının `.gtkw`'si (Volt işareti yok) silinmez; Volt'un oturumu
/// izle birlikte silinir.
#[test]
fn removing_a_stale_trace_keeps_the_users_own_session() {
    let dir = temp_dir("stalegtkw");
    std::fs::write(dir.join("count.volt"), THREE_STEP).expect("kaynak");
    let formal = dir.join("formal");
    std::fs::create_dir_all(&formal).expect("formal");
    std::fs::write(formal.join("count_cex.vcd"), "old").expect("iz");
    std::fs::write(formal.join("count_cex.gtkw"), "[dumpfile] \"mine\"\n").expect("oturum");
    let passing = write_fake_sby(
        &dir,
        &[echo("SBY 12:00:02 [count_count] DONE (PASS, rc=0)")],
        0,
    );
    let out = verify(&dir, "count.volt", &passing, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(!formal.join("count_cex.vcd").exists());
    assert!(
        formal.join("count_cex.gtkw").is_file(),
        "kullanıcının oturumu kalmalı"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ── #572: araç hatasında Yosys'in satırı ve özet ──────────────────────

const EXT_TOP: &str = "\
@source(\"rtl/ext.sv\")
extern module Ext {
    in  clk : clock
    in  a   : u8
    out y   : u8
}

module Top {
    in  clk : clock
    in  a   : u8
    out y   : u8

    let e = Ext { clk: clk, a: a }
    y = e.y

    invariant: (y == 1) == (a >= 1 && a <= 5)
}
";

/// sv/d1_inside sondası (ölçüm 2026-12-03).
const EXT_INSIDE: &str = "\
module Ext(input logic clk, input logic [7:0] a, output logic [7:0] y);
    assign y = (a inside {[8'd1:8'd5]}) ? 8'd1 : 8'd0;
endmodule
";

fn ext_dir(tag: &str) -> PathBuf {
    let dir = temp_dir(tag);
    std::fs::create_dir_all(dir.join("rtl")).expect("rtl");
    std::fs::write(dir.join("rtl").join("ext.sv"), EXT_INSIDE).expect("ext.sv");
    std::fs::write(dir.join("top.volt"), EXT_TOP).expect("top.volt");
    dir
}

fn tool_error_steps(lines: &[&str]) -> Vec<Step> {
    let mut steps = vec![echo(
        "SBY 19:00:15 [top_top] base: starting process \"cd top_top/src; yosys -ql ../model/design.log ../model/design.ys\"",
    )];
    steps.extend(
        lines
            .iter()
            .map(|l| echo(&format!("SBY 19:00:15 [top_top] base: {l}"))),
    );
    steps.push(echo("SBY 19:00:15 [top_top] base: finished (returncode=1)"));
    steps.push(echo("SBY 19:00:15 [top_top] base: task failed. ERROR."));
    steps.push(echo(
        "SBY 19:00:15 [top_top] summary: engine_0 did not produce any traces",
    ));
    steps.push(echo("SBY 19:00:15 [top_top] DONE (ERROR, rc=16)"));
    steps.push(echo("SBY 19:00:15 The following tasks failed: ['top']"));
    steps
}

/// #572 (failed before, passes after): Yosys'in hata satırı ekranda,
/// kopya adı (`extern_ext.sv`) kullanıcının dosyasına (`rtl/ext.sv`)
/// çevrilmiş; özet hiçbir özelliğin denetlenmediğini söyler.
#[test]
fn tool_error_shows_the_yosys_error_in_the_users_file() {
    let dir = ext_dir("toolerr");
    let sby = write_fake_sby(
        &dir,
        &tool_error_steps(&["extern_ext.sv:2: ERROR: syntax error, unexpected TOK_ID"]),
        16,
    );
    let out = verify(&dir, "top.volt", &sby, &[]);
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(3), "{err}");
    let shown = Path::new("rtl").join("ext.sv").display().to_string();
    assert!(
        err.contains(&format!(
            "yosys: {shown}:2: ERROR: syntax error, unexpected TOK_ID (extern Ext)"
        )),
        "{err}"
    );
    assert!(!err.contains("extern_ext.sv:2"), "{err}");
    assert!(
        err.contains("Result: no property was checked (tool error)"),
        "{err}"
    );
    assert!(!err.contains("properties failed"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Dosyasız satır ve kopyaya bağlanamayan ad olduğu gibi yazılır;
/// yinelenen satır bir kez; beşten fazlası sayılır ve günlüğe gönderilir.
#[test]
fn tool_error_lines_are_deduplicated_limited_and_never_invented() {
    let dir = ext_dir("toolerrmany");
    let mut lines = vec![
        "ERROR: Can't open include file `fifo_defs.svh'!",
        "ERROR: Can't open include file `fifo_defs.svh'!",
        "other.sv:7: ERROR: syntax error, unexpected ':'",
    ];
    let more = [
        "extern_ext.sv:3: ERROR: e3",
        "extern_ext.sv:4: ERROR: e4",
        "extern_ext.sv:5: ERROR: e5",
        "extern_ext.sv:6: ERROR: e6",
        "extern_ext.sv:7: ERROR: e7",
    ];
    lines.extend(more);
    let sby = write_fake_sby(&dir, &tool_error_steps(&lines), 16);
    let out = verify(&dir, "top.volt", &sby, &[]);
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(3), "{err}");
    assert_eq!(
        err.matches("yosys: ERROR: Can't open include file `fifo_defs.svh'!")
            .count(),
        1,
        "{err}"
    );
    assert!(
        err.contains("yosys: other.sv:7: ERROR: syntax error, unexpected ':'\n"),
        "{err}"
    );
    // 7 farklı satır: 5'i gösterilir, 2'si günlükte.
    assert_eq!(err.matches("    yosys: ").count(), 5, "{err}");
    // Tam satır: "12 more" de "2 more" içerir.
    assert!(err.contains("\n    ... 2 more error line(s) in '"), "{err}");
    assert!(err.contains("logfile.txt"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Tam beş satır: hepsi gösterilir, "more" satırı yazılmaz (sınır
/// beşi kapsar).
#[test]
fn tool_error_with_exactly_five_lines_lists_them_all() {
    let dir = ext_dir("toolerrfive");
    let lines = [
        "extern_ext.sv:3: ERROR: e3",
        "extern_ext.sv:4: ERROR: e4",
        "extern_ext.sv:5: ERROR: e5",
        "extern_ext.sv:6: ERROR: e6",
        "extern_ext.sv:7: ERROR: e7",
    ];
    let sby = write_fake_sby(&dir, &tool_error_steps(&lines), 16);
    let out = verify(&dir, "top.volt", &sby, &[]);
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(3), "{err}");
    assert_eq!(err.matches("    yosys: ").count(), 5, "{err}");
    assert!(!err.contains("more error line(s)"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Adım adı olmayan satır (`[görev] ERROR: ...`), smtbmc'nin `##  zaman`
/// önekli satırı ve adım adsız uyarı da okunur; ötekiler gösterilmez.
#[test]
fn tool_error_lines_without_a_step_or_with_a_time_prefix_are_read() {
    let dir = ext_dir("toolerrforms");
    let steps = vec![
        echo("SBY 19:00:15 [top_top] Warning: Resizing cell port Top.e.a from 8 bits to 4 bits."),
        echo("SBY 19:00:15 [top_top] ERROR: sby could not start the engine"),
        echo("SBY 19:00:15 [top_top] engine_0: ##   0:00:00  ERROR: smtbmc stopped"),
        echo("SBY 19:00:15 [top_top] engine_0: ##   0:00:00  Checking assertions in step 0.."),
        echo("SBY 19:00:15 [top_top] base: task failed. ERROR."),
        echo("SBY 19:00:15 [top_top] DONE (ERROR, rc=16)"),
    ];
    let sby = write_fake_sby(&dir, &steps, 16);
    let out = verify(&dir, "top.volt", &sby, &[]);
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(3), "{err}");
    assert!(
        err.contains("    yosys: ERROR: sby could not start the engine\n"),
        "{err}"
    );
    assert!(err.contains("    yosys: ERROR: smtbmc stopped\n"), "{err}");
    assert!(
        err.contains("    yosys: Warning: Resizing cell port Top.e.a from 8 bits to 4 bits.\n"),
        "{err}"
    );
    assert_eq!(err.matches("    yosys: ").count(), 3, "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Biri geçen, biri araç hatası veren iki görev: denetlenen özellikler
/// doğrulandı, ötekiler denetlenmedi; "0 of N failed" yok.
#[test]
fn partial_tool_error_counts_the_unchecked_properties() {
    let dir = temp_dir("partial");
    let mut src = String::new();
    for name in ["Alpha", "Beta"] {
        src.push_str(&THREE_STEP.replace("Count", name));
        src.push('\n');
    }
    std::fs::write(dir.join("two.volt"), src).expect("kaynak");
    let sby = write_fake_sby(
        &dir,
        &[
            echo("SBY 12:00:02 [two_alpha] DONE (PASS, rc=0)"),
            echo("SBY 12:00:02 [two_beta] base: ERROR: Module `\\Ext' is a blackbox/whitebox module."),
            echo("SBY 12:00:02 [two_beta] DONE (ERROR, rc=16)"),
        ],
        16,
    );
    let out = verify(&dir, "two.volt", &sby, &[]);
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(3), "{err}");
    assert!(
        err.contains("Result 1 of 2 properties verified, 1 not checked (tool error)"),
        "{err}"
    );
    assert!(!err.contains("properties failed"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Biri zaman aşımına uğrayan, biri araç hatası veren iki görev: hiçbir
/// özellik doğrulanmadı, özet "verified" demez; zaman aşımını ve
/// denetlenmeyenleri sayar.
#[test]
fn tool_error_with_a_timeout_does_not_say_verified() {
    let dir = temp_dir("errtimeout");
    let mut src = String::new();
    for name in ["Alpha", "Beta"] {
        src.push_str(&THREE_STEP.replace("Count", name));
        src.push('\n');
    }
    std::fs::write(dir.join("two.volt"), src).expect("kaynak");
    let sby = write_fake_sby(
        &dir,
        &[
            echo("SBY 12:00:02 [two_alpha] Reached TIMEOUT (2 seconds). Terminating all subprocesses."),
            echo("SBY 12:00:02 [two_alpha] DONE (TIMEOUT, rc=8)"),
            echo("SBY 12:00:02 [two_beta] base: ERROR: Module `\\Ext' is a blackbox/whitebox module."),
            echo("SBY 12:00:02 [two_beta] DONE (ERROR, rc=16)"),
        ],
        16,
    );
    let out = verify(&dir, "two.volt", &sby, &[]);
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(3), "{err}");
    assert!(!err.contains("verified"), "{err}");
    assert!(err.contains("1 module task(s) timed out"), "{err}");
    assert!(err.contains("1 not checked (tool error)"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

// ── #573: port boyutlandırma uyarısı ──────────────────────────────────

/// #573 (failed before, passes after): geçen koşu uyarıyı gösterir, aynı
/// satır bir kez; çıkış 0 kalır.
#[test]
fn port_resizing_warning_is_shown_once_and_keeps_exit_0() {
    let dir = ext_dir("resize");
    let sby = write_fake_sby(
        &dir,
        &[
            echo("SBY 19:00:29 [top_top] base: Warning: Resizing cell port Top.e.y from 8 bits to 4 bits."),
            echo("SBY 19:00:29 [top_top] base: Warning: Resizing cell port Top.e.a from 8 bits to 4 bits."),
            echo("SBY 19:00:29 [top_top] base: Warning: Resizing cell port Top.e.y from 8 bits to 4 bits."),
            echo("SBY 19:00:29 [top_top] DONE (PASS, rc=0)"),
        ],
        0,
    );
    let out = verify(&dir, "top.volt", &sby, &[]);
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(0), "{err}");
    assert!(
        err.contains("warning: Yosys resized a port of an instance in module 'Top'"),
        "{err}"
    );
    assert_eq!(
        err.matches("yosys: Warning: Resizing cell port Top.e.y from 8 bits to 4 bits.")
            .count(),
        1,
        "{err}"
    );
    assert!(
        err.contains("yosys: Warning: Resizing cell port Top.e.a from 8 bits to 4 bits."),
        "{err}"
    );
    assert!(err.contains("Result 1 property verified"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

// ── JSON `success` = çıkış kodu 0 ──────────────────────────────────────

/// Sessiz yanlış (failed before, passes after): araç hatası ve zaman
/// aşımında JSON `success: true` diyordu.
#[test]
fn json_success_follows_the_exit_code() {
    let dir = ext_dir("jsonok");
    let cases: [(Vec<Step>, i32, Option<i32>, bool); 3] = [
        (
            tool_error_steps(&["extern_ext.sv:2: ERROR: syntax error, unexpected TOK_ID"]),
            16,
            Some(3),
            false,
        ),
        (
            vec![
                echo("SBY 16:34:51 [top_top] Reached TIMEOUT (5 seconds). Terminating all subprocesses."),
                echo("SBY 16:34:51 [top_top] DONE (TIMEOUT, rc=8)"),
            ],
            8,
            Some(8),
            false,
        ),
        (
            vec![echo("SBY 12:00:02 [top_top] DONE (PASS, rc=0)")],
            0,
            Some(0),
            true,
        ),
    ];
    for (steps, sby_exit, code, success) in cases {
        let sby = write_fake_sby(&dir, &steps, sby_exit);
        let out = verify(&dir, "top.volt", &sby, &["--format", "json"]);
        assert_eq!(out.status.code(), code, "{}", stderr(&out));
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON zarfı");
        assert_eq!(v["success"], success, "{v}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

// ── Gerçek sby (araçlı iş) ─────────────────────────────────────────────

fn real(dir: &Path, file: &str, sby: &Path, extra: &[&str]) -> (Option<i32>, String) {
    let out = verify(dir, file, sby, extra);
    (out.status.code(), stderr(&out))
}

#[test]
fn real_sby_unreached_user_cover_is_not_reached() {
    let Some(sby) = tools::require(Tool::Sby) else {
        return;
    };
    let dir = temp_dir("realcov");
    std::fs::write(dir.join("occupancy.volt"), OCCUPANCY_STRICT).expect("kaynak");
    let (code, err) = real(&dir, "occupancy.volt", &sby, &["--mode", "cover"]);
    assert_eq!(code, Some(6), "{err}");
    assert!(
        err.contains("Occupancy.cov_0  E5001 cover not reached within depth 20"),
        "{err}"
    );
    assert!(!err.contains("violated"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #611 gerçek araçla: sby C2/C3'ün altı cover'ını da bildirir; dört
/// ulaşılmayan cover dört E5001, iki ulaşılan cover `pass`.
#[test]
fn real_sby_reports_every_cover_of_c2_and_c3() {
    let Some(sby) = tools::require(Tool::Sby) else {
        return;
    };
    let dir = temp_dir("realcov611");
    std::fs::write(dir.join("c.volt"), COVERS_C2_C3).expect("kaynak");
    let (code, err) = real(&dir, "c.volt", &sby, &["--mode", "cover", "--depth", "8"]);
    assert_eq!(code, Some(6), "{err}");
    assert_eq!(
        err.matches("error[E5001]: cover not reached").count(),
        4,
        "{err}"
    );
    for l in ["C2.cov_0", "C2.cov_1", "C3.cov_1", "C3.cov_2"] {
        assert!(
            err.contains(&format!("{l}  E5001 cover not reached within depth 8\n")),
            "{l}:\n{err}"
        );
    }
    assert!(err.contains("Result 4 of 6 properties failed in"), "{err}");
    let out = verify(
        &dir,
        "c.volt",
        &sby,
        &["--mode", "cover", "--depth", "8", "--format", "json"],
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON zarfı");
    let statuses: Vec<&str> = v["verify"]["properties"]
        .as_array()
        .expect("dizi")
        .iter()
        .map(|p| p["status"].as_str().unwrap())
        .collect();
    assert_eq!(statuses, ["fail", "fail", "pass", "pass", "fail", "fail"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn real_sby_passing_run_leaves_no_stale_counterexample() {
    let Some(sby) = tools::require(Tool::Sby) else {
        return;
    };
    let dir = temp_dir("realstale");
    // Kitabın ilk sürümü: boş tamponda pop sayacı 7'ye sarar (çevrim 3).
    let broken =
        OCCUPANCY_STRICT.replace("    requires: !push\n    requires: !(pop && empty)\n", "");
    std::fs::write(dir.join("occupancy.volt"), &broken).expect("kaynak");
    let (code, err) = real(&dir, "occupancy.volt", &sby, &[]);
    assert_eq!(code, Some(6), "{err}");
    let cex = dir.join("formal").join("occupancy_cex.vcd");
    assert!(cex.is_file(), "{err}");
    std::fs::write(dir.join("occupancy.volt"), OCCUPANCY_STRICT).expect("kaynak");
    let (code, err) = real(&dir, "occupancy.volt", &sby, &[]);
    assert_eq!(code, Some(0), "{err}");
    assert!(!cex.exists(), "eski karşı örnek kalmamalı");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn real_sby_tool_error_shows_the_yosys_line() {
    let Some(sby) = tools::require(Tool::Sby) else {
        return;
    };
    let dir = ext_dir("realerr");
    let (code, err) = real(&dir, "top.volt", &sby, &[]);
    assert_eq!(code, Some(3), "{err}");
    let shown = Path::new("rtl").join("ext.sv").display().to_string();
    assert!(
        err.contains(&format!("yosys: {shown}:2: ERROR: syntax error")),
        "{err}"
    );
    assert!(
        err.contains("Result: no property was checked (tool error)"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn real_sby_port_resizing_warning_is_shown() {
    let Some(sby) = tools::require(Tool::Sby) else {
        return;
    };
    let dir = temp_dir("realresize");
    std::fs::create_dir_all(dir.join("rtl")).expect("rtl");
    // sv/e1_port_width sondası: gövde 4 bit, bildirim u8.
    std::fs::write(
        dir.join("rtl").join("ext.sv"),
        "module Ext(input logic clk, input logic [3:0] a, output logic [3:0] y);\n    \
         assign y = a;\nendmodule\n",
    )
    .expect("ext.sv");
    std::fs::write(
        dir.join("top.volt"),
        EXT_TOP.replace(
            "invariant: (y == 1) == (a >= 1 && a <= 5)",
            "invariant: y <= 15",
        ),
    )
    .expect("top.volt");
    let (code, err) = real(&dir, "top.volt", &sby, &[]);
    assert_eq!(code, Some(0), "{err}");
    assert!(
        err.contains("yosys: Warning: Resizing cell port Top.e.y from 8 bits to 4 bits."),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
