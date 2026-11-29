//! Bir kaydırma miktarı işaretsiz olmalı (#480, ADR-0149): `x >> i`
//! (i : iN) reddedilir (E2003) ve yardımı miktarı aynı genişlikte
//! işaretsize açıkça çevirmeyi gösterir: i : i3 için `x >> (i as u3)`. Bu
//! test yardımın kodunu `volt check`'in kendi çıktısından alır, miktarların
//! yerine koyar ve gerçek Verilator'da kaydırmanın sonucunu sınar (ADR-0125
//! §4: yardımdaki kod sınanır).
//!
//! Değerler spec'ten elle hesaplandı. `i as uN` işaret değişimidir
//! (type-inference.md §3.6): bitler aynı kalır, i3'te -1 = 111 → 7, -3 =
//! 101 → 5; i4'te -1 = 1111 → 15, -4 = 1100 → 12. Kaydırma sol işlenenin
//! tipindedir (§3.3); genişlik kadar ya da daha fazla kaydırma işaretsiz
//! `>>` ve `<<` için 0, işaretli `>>` için işaret bitleridir (ADR-0120).
//! x = 151 = 1001_0111, s aynı bitler (-105):
//!
//! | miktar | x >> m | x << m | s >> m |
//! |---|---|---|---|
//! | 7 | 0000_0001 = 1 | 1000_0000 = 128 | 1111_1111 = 255 (-1) |
//! | 2 | 0010_0101 = 37 | 0101_1100 = 92 | 1110_0101 = 229 (-27) |
//! | 5 | 0000_0100 = 4 | 1110_0000 = 224 | 1111_1100 = 252 (-4) |
//! | 15, 12 | 0 | 0 | 255 (-1) |
//! | 3 | 0001_0010 = 18 | 1011_1000 = 184 | 1111_0010 = 242 (-14) |
//!
//! Test dili portları bit deseni olarak yazar ve okur: i = -1 için 7, j =
//! -1 için 15, işaretli sonuç -1 için 255.
//!
//! Verilator yoksa Verilator kısmı atlanır; `VOLT_REQUIRE_TOOLS=verilator`
//! ile (CI'ın araçlı işi) yokluk testi düşürür (ADR-0079 §3).

mod tools;

use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-signedshift-{tag}-{}", std::process::id()));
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

/// Tasarım; `AI` `i`'nin, `AJ` `j`'nin miktar olarak yazımıyla değiştirilir.
const DESIGN: &str = "\
module SignedShift {
    in  i : i3
    in  j : i4
    in  x : u8
    in  s : i8
    out a : u8
    out b : u8
    out c : i8
    out d : u8
    out e : u8
    out f : i8

    a = x >> AI
    b = x << AI
    c = s >> AI
    d = x >> AJ
    e = x << AJ
    f = s >> AJ
}
";

const TESTS: &str = "
test \"minus one shifts by the largest amount\" {
    let dut = SignedShift { };
    dut.i = 7;
    dut.j = 15;
    dut.x = 151;
    dut.s = 151;
    step(1);
    // i = -1: as u3 = 7. j = -1: as u4 = 15, the width of x or more.
    assert_eq(dut.a, 1);
    assert_eq(dut.b, 128);
    assert_eq(dut.c, 255);
    assert_eq(dut.d, 0);
    assert_eq(dut.e, 0);
    assert_eq(dut.f, 255);
}

test \"a positive amount shifts by its value\" {
    let dut = SignedShift { };
    dut.i = 2;
    dut.j = 3;
    dut.x = 151;
    dut.s = 151;
    step(1);
    assert_eq(dut.a, 37);
    assert_eq(dut.b, 92);
    assert_eq(dut.c, 229);
    assert_eq(dut.d, 18);
    assert_eq(dut.e, 184);
    assert_eq(dut.f, 242);
}

test \"another negative amount keeps its bits\" {
    let dut = SignedShift { };
    dut.i = 5;
    dut.j = 12;
    dut.x = 151;
    dut.s = 151;
    step(1);
    // i = -3 (101): as u3 = 5. j = -4 (1100): as u4 = 12.
    assert_eq(dut.a, 4);
    assert_eq(dut.b, 224);
    assert_eq(dut.c, 252);
    assert_eq(dut.d, 0);
    assert_eq(dut.e, 0);
    assert_eq(dut.f, 255);
}
";

const HELP_PREFIX: &str =
    "= help: convert the amount explicitly to an unsigned number of the same width: ";

/// Yardımların `x >> (i as u3) for i : i3; ...` biçimindeki kodundan
/// miktarın tipi ve dönüşümü: (`i3`, `as u3`).
fn conversions(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix(HELP_PREFIX))
        .map(|help| {
            let (code, rest) = help
                .split_once(" for i : ")
                .unwrap_or_else(|| panic!("yardımda 'for i :' yok: {help}"));
            let ty = rest.split(';').next().unwrap_or("").to_string();
            let conv = code
                .split_once("(i ")
                .and_then(|(_, r)| r.strip_suffix(')'))
                .unwrap_or_else(|| panic!("yardımda (i ...) yok: {help}"))
                .to_string();
            (ty, conv)
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Tasarım işaretli miktarla reddedilir (altı E2003); yardımın kodu `volt
/// check`'in kendi çıktısından alınır, miktarların yerine konur, tasarım
/// bütün denetimlerden tanısız geçer (ADR-0125 §4) ve Verilator'da her
/// değer için elle hesaplanan sonucu verir.
#[test]
fn the_help_conversion_from_volt_check_shifts_by_the_right_amount_in_verilator() {
    let rejected = DESIGN.replace("AI", "i").replace("AJ", "j");
    let (ok, text) = volt("check", &rejected, &["check", "design.volt"]);
    assert!(!ok, "{text}");
    assert_eq!(
        text.matches("error[E2003]: a shift amount must be unsigned, found 'i3'")
            .count(),
        3,
        "{text}"
    );
    assert_eq!(
        text.matches("error[E2003]: a shift amount must be unsigned, found 'i4'")
            .count(),
        3,
        "{text}"
    );
    let conv = conversions(&text);
    assert_eq!(
        conv,
        [
            ("i3".to_string(), "as u3".to_string()),
            ("i4".to_string(), "as u4".to_string()),
        ],
        "{text}"
    );

    let fixed = DESIGN
        .replace("AI", &format!("(i {})", conv[0].1))
        .replace("AJ", &format!("(j {})", conv[1].1));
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
    assert!(out.contains("test result: ok. 3 passed; 0 failed"), "{out}");
}
