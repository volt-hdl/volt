//! Satır sonu taşıyan gerçek bir dosya adıyla uçtan uca derleme (#755):
//! adın kalanı üretilen dosyalara kod olarak giremez. Windows böyle bir
//! ada izin vermez; kaçışın kendisi her platformda
//! `volt-ast/tests/generated_text_tests.rs`'te ve üreticilerin
//! `source_name_tests.rs`'lerinde denetlenir.
#![cfg(unix)]

mod tools;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const DESIGN: &str = "@mmio(base = 0x0000_0100, bus = AXI4Lite)\nmodule Led {\n    \
    in clk : clock\n    out o : bool\n    \
    /// Led control.\n    \
    @reg(offset = 0x00, access = ReadWrite)\n    \
    ctrl : { run : bool, level : bits<31> }\n    \
    invariant: regs.ctrl.run || !regs.ctrl.run\n    o = regs.ctrl.run\n}\n";

fn work_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-name-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    dir
}

/// `DESIGN`'ı `name` adlı dosyaya yazar ve her çıktı türüyle derler.
fn build(tag: &str, name: &str) -> PathBuf {
    let dir = work_dir(tag);
    std::fs::write(dir.join(name), DESIGN).expect("kaynak");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .args(["--lang", "en", "build", "--target-dir", "out"])
        .arg("--emit=sva,rust,c,regmap,regmap-md,sdc,xdc")
        .arg(name)
        .current_dir(&dir)
        .output()
        .expect("volt çalışmalı");
    assert!(out.status.success(), "{}", text(&out));
    dir
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("dizin").flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, found);
        } else {
            found.push(path);
        }
    }
}

/// Hiçbir çıktıda adın ikinci satırı kendi satırı değildir.
#[test]
fn no_output_has_the_rest_of_the_name_on_a_line_of_its_own() {
    let dir = build("all", "a\nint injected;\n#pragma x.volt");
    let mut outputs = Vec::new();
    files(&dir.join("out"), &mut outputs);
    for ext in ["sv", "sva", "h", "rs", "json", "md", "sdc", "xdc"] {
        assert!(
            outputs
                .iter()
                .any(|p| p.extension().is_some_and(|e| e == ext)),
            "{ext} üretilmeli: {outputs:?}"
        );
    }
    for path in &outputs {
        let body = std::fs::read_to_string(path).expect("çıktı");
        assert!(
            !body.lines().any(|l| l.starts_with("int injected")),
            "{}:\n{body}",
            path.display()
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Başlık derlenir ve `injected`'ı bildirmez: aynı ad ardından bir işlev
/// olarak tanımlanabilir (hatada `int injected;` ile çakışırdı).
#[test]
fn the_c_header_compiles_and_does_not_declare_the_name() {
    let Some(cc) = tools::require(tools::Tool::Cc) else {
        return;
    };
    for (tag, name) in [
        ("c-lf", "a\nint injected;\n#pragma x.volt"),
        ("c-cr", "a\rint injected;\r#pragma x.volt"),
    ] {
        let dir = build(tag, name);
        std::fs::write(
            dir.join("main.c"),
            "#include \"out/sw/led.h\"\nstatic int injected(void) { return 0; }\n\
             int main(void) { return injected(); }\n",
        )
        .expect("main.c");
        let out = Command::new(&cc)
            .args(["-std=c99", "-Wall", "-Wextra", "-Werror", "-fsyntax-only"])
            .arg("main.c")
            .current_dir(&dir)
            .output()
            .expect("C derleyicisi çalışmalı");
        eprintln!(
            "--- cc -fsyntax-only (source_name_tests, {tag}): {}",
            out.status
        );
        assert!(out.status.success(), "{}", text(&out));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// `rustc` yorumdaki tek `\r`'yi de reddeder.
#[test]
fn the_rust_driver_compiles_and_does_not_define_the_name() {
    let Some(rustc) = tools::require(tools::Tool::Rustc) else {
        return;
    };
    for (tag, name) in [
        ("rs-lf", "a\npub fn injected() {}\n.volt"),
        ("rs-cr", "a\rpub fn injected() {}\r.volt"),
    ] {
        let dir = build(tag, name);
        std::fs::write(
            dir.join("main.rs"),
            "#[path = \"out/sw/led.rs\"]\nmod led;\npub use led::*;\npub fn injected() {}\n",
        )
        .expect("main.rs");
        let out = Command::new(&rustc)
            .args(["--edition=2021", "--crate-type=lib", "--emit=metadata"])
            .arg("main.rs")
            .current_dir(&dir)
            .output()
            .expect("rustc çalışmalı");
        eprintln!("--- rustc (source_name_tests, {tag}): {}", out.status);
        assert!(out.status.success(), "{}", text(&out));
        let driver = std::fs::read_to_string(dir.join("out/sw/led.rs")).expect("sürücü");
        assert!(!driver.contains("\npub fn injected"), "{driver}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// SV ve özellik dosyası Verilator'dan bulgusuz geçer; adın içindeki
/// modül tasarıma girmez.
#[test]
fn the_sv_passes_verilator_and_has_no_module_from_the_name() {
    let Some(verilator) = tools::require(tools::Tool::Verilator) else {
        return;
    };
    let dir = build("sv", "a\nmodule injected; endmodule\n.volt");
    let sv = std::fs::read_to_string(dir.join("out/rtl/Led.sv")).expect("SV");
    let sva = std::fs::read_to_string(dir.join("out/formal/led.sva")).expect("SVA");
    for body in [&sv, &sva] {
        assert!(!body.contains("\nmodule injected"), "{body}");
        assert!(body.contains("a\\nmodule injected"), "{body}");
    }
    let out = Command::new(&verilator)
        .args(["--lint-only", "-Wall", "--top-module", "Led"])
        .args(["out/rtl/Led.sv", "out/formal/led.sva"])
        .current_dir(&dir)
        .output()
        .expect("verilator çalışmalı");
    let log = text(&out);
    eprintln!("--- verilator --lint-only -Wall (source_name_tests)\n{log}");
    let findings = log.lines().filter(|l| l.starts_with('%')).count();
    assert!(out.status.success() && findings == 0, "{log}");
    let _ = std::fs::remove_dir_all(&dir);
}
