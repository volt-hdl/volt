//! Değeri derleme zamanında bilinen negatif kaydırma miktarı E2024'tür
//! (#488, ADR-0149 Karar 6): `x >> -1` reddedilir ve yardımı negatif
//! olmayan bir miktarı ya da öteki yönün işlecini gösterir: `x >> -1` için
//! `x << 1`. Bu test yardımın kodunu `volt check`'in kendi çıktısından alır,
//! kaydırmaların yerine koyar ve gerçek Verilator'da sonucu sınar (ADR-0125
//! §4: yardımdaki kod sınanır).
//!
//! Değerler spec'ten elle hesaplandı. Kaydırma sol işlenenin tipindedir
//! (type-inference.md §3.3): u8'de dışarı kayan bitler düşer; işaretli `<<`
//! de bit desenini kaydırır. x = 151 = 1001_0111, s aynı bitler (-105):
//!
//! | yardımın kodu | sonuç |
//! |---|---|
//! | `x << 1` (`x >> -1` için) | 0010_1110 = 46 |
//! | `x >> 3` (`x << -3` için) | 0001_0010 = 18 |
//! | `s << 1` (`s >> -1` için) | 0010_1110 = 46 |
//!
//! x = 1, s = 1: `x << 1` = 2, `x >> 3` = 0, `s << 1` = 2.
//!
//! Test dili portları bit deseni olarak yazar ve okur.
//!
//! Verilator yoksa Verilator kısmı atlanır; `VOLT_REQUIRE_TOOLS=verilator`
//! ile (CI'ın araçlı işi) yokluk testi düşürür (ADR-0079 §3).

mod tools;

use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-negshift-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    dir
}

/// `volt <args>` çıktısı (çıkış başarılı mı, stdout + stderr); kaynak
/// `design.volt` olarak yazılır, dizin sonra silinir.
fn volt(tag: &str, src: &str, args: &[&str]) -> (bool, String) {
    let dir = temp_dir(tag);
    std::fs::write(dir.join("design.volt"), src).expect("yaz");
    let output = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1")
        .current_dir(&dir)
        .args(args)
        .output()
        .expect("volt");
    let _ = std::fs::remove_dir_all(&dir);
    let text = format!(
        "{}\n--- stderr\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.success(), text)
}

const DESIGN: &str = "\
module NegativeShift {
    in  x : u8
    in  s : i8
    out a : u8
    out b : u8
    out c : i8

    a = x >> -1
    b = x << -3
    c = s >> -1
}
";

const TESTS: &str = "
test \"the other operator shifts by the absolute value\" {
    let dut = NegativeShift { };
    dut.x = 151;
    dut.s = 151;
    step(1);
    assert_eq(dut.a, 46);
    assert_eq(dut.b, 18);
    assert_eq(dut.c, 46);
}

test \"a small value\" {
    let dut = NegativeShift { };
    dut.x = 1;
    dut.s = 1;
    step(1);
    assert_eq(dut.a, 2);
    assert_eq(dut.b, 0);
    assert_eq(dut.c, 2);
}
";

const HELP_PREFIX: &str = "= help: write a non-negative amount, or the other shift operator \
                           for the other direction (";

/// Yardımların `(x << 1 for x >> -1)` biçimindeki kodundan (reddedilen,
/// önerilen) işleç-miktar çiftleri: (`>> -1`, `<< 1`).
fn rewrites(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix(HELP_PREFIX))
        .map(|help| {
            let body = help
                .strip_suffix(')')
                .unwrap_or_else(|| panic!("yardım ')' ile bitmeli: {help}"));
            let (to, from) = body
                .split_once(" for ")
                .unwrap_or_else(|| panic!("yardımda 'for' yok: {help}"));
            let strip = |s: &str| {
                s.strip_prefix("x ")
                    .unwrap_or_else(|| panic!("yardımın kodu 'x ' ile başlamalı: {help}"))
                    .to_string()
            };
            (strip(from), strip(to))
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Tasarım negatif miktarla reddedilir (üç E2024); yardımın kodu `volt
/// check`'in kendi çıktısından alınır, kaydırmaların yerine konur, tasarım
/// bütün denetimlerden tanısız geçer (ADR-0125 §4) ve Verilator'da elle
/// hesaplanan sonucu verir.
#[test]
fn the_help_code_from_volt_check_shifts_the_other_way_in_verilator() {
    let (ok, text) = volt("check", DESIGN, &["check", "design.volt"]);
    assert!(!ok, "{text}");
    assert_eq!(
        text.matches("error[E2024]: invalid shift amount: -1")
            .count(),
        2,
        "{text}"
    );
    assert_eq!(
        text.matches("error[E2024]: invalid shift amount: -3")
            .count(),
        1,
        "{text}"
    );
    let rw = rewrites(&text);
    assert_eq!(
        rw,
        [
            ("<< -3".to_string(), ">> 3".to_string()),
            (">> -1".to_string(), "<< 1".to_string()),
        ],
        "{text}"
    );

    let mut fixed = DESIGN.to_string();
    for (from, to) in &rw {
        fixed = fixed.replace(&format!(" {from}\n"), &format!(" {to}\n"));
    }
    assert!(!fixed.contains(" -"), "{fixed}");
    let (ok, text) = volt("help", &fixed, &["check", "design.volt"]);
    assert!(ok, "{text}");
    assert!(text.contains("Result 0 error(s), 0 warning(s)"), "{text}");

    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let (ok, out) = volt(
        "sim",
        &format!("{fixed}{TESTS}"),
        &["test", "design.volt", "--target-dir", "build"],
    );
    assert!(ok, "{out}");
    assert!(out.contains("test result: ok. 2 passed; 0 failed"), "{out}");
}
