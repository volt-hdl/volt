//! W2016'nın büyüyen toplam kapsamı (ADR-0200, #824): ileti ve yardım,
//! `tests/ui` dosyaları, öteki geçiş uyarılarının "natural width" sayısı ve
//! ADR'nin tablosundaki değerler.

mod tools;

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `src`'yi kendi dizininde derler; (çıkış kodu, çıktı).
fn volt(tag: &str, lang: &str, src: &str, args: &[&str]) -> (Option<i32>, String) {
    let dir = std::env::temp_dir().join(format!("volt-growsum-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    std::fs::write(dir.join("m_test.volt"), src).expect("yaz");
    let output = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", lang)
        .env("NO_COLOR", "1")
        .current_dir(&dir)
        .args(args)
        .output()
        .expect("volt çalışmalı");
    let _ = std::fs::remove_dir_all(&dir);
    let out = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.code(), out)
}

fn check(tag: &str, lang: &str, src: &str) -> String {
    let (code, out) = volt(tag, lang, src, &["check", "m_test.volt"]);
    assert_eq!(code, Some(0), "uyarı reddetmez: {out}");
    out
}

fn module(ports: &str, body: &str) -> String {
    format!("module M {{\n    {ports}\n    {body}\n}}\n")
}

// ═══ İleti ve yardım (Karar 4) ═══════════════════════════════════════════

const U8S: &str = "in a : u8\n    in b : u8\n    in c : u8\n    in d : u8\n    out y : u16";

#[test]
fn the_message_names_the_result_and_the_help_a_let_as_wide_as_the_chain() {
    let src = module(U8S, "y = (a + b + c + d) >> 1");
    let en = check("en", "en", &src);
    for text in [
        "warning[W2016]: the result of this '+' is 9 bits wide: it grows from the width that its operands share; from v0.2.0 it grows from the wider operand and is 10 bits wide (#824)",
        "9 bits today, 10 bits from v0.2.0",
        "'let v : u11 = …' computes it at 11 bits and gives the v0.2.0 value now; write 'as u11' on the operands that 'v' then meets",
        "volt explain W2016",
    ] {
        assert!(en.contains(text), "{text}\n{en}");
    }
    let tr = check("tr", "tr", &src);
    for text in [
        "bu '+' işleminin sonucu 9 bit: işlenenlerinin ortak genişliğinden büyüyor; v0.2.0'dan başlayarak geniş olan işlenenden büyüyecek ve 10 bit olacak (#824)",
        "bugün 9 bit, v0.2.0'dan başlayarak 10 bit",
        "'let v : u11 = …' onu 11 bitte hesaplar",
        "'as u11' yazın",
    ] {
        assert!(tr.contains(text), "{text}\n{tr}");
    }
}

/// Farkın görüldüğü en dıştaki işlem uyarının kendisiyse `v`'nin yanına
/// dönüşüm gerekmez: `u16`'ya yazılan `v + d` 16 bitte yapılır (ADR-0041).
#[test]
fn a_sum_that_is_its_own_chain_needs_no_cast_beside_it() {
    let out = check("target", "en", &module(U8S, "y = a + b + c + d"));
    assert!(out.contains("'let v : u10 = …'"), "{out}");
    assert!(!out.contains("that 'v' then meets"), "{out}");
    let signed = "in a : i8\n    in b : i8\n    in c : i8\n    out y : i16";
    let out = check("own", "en", &module(signed, "y = (a - b - c) as i16"));
    assert!(out.contains("the result of this '-' is 9 bits"), "{out}");
    assert!(out.contains("'let v : i10 = …'"), "{out}");
    assert!(!out.contains("that 'v' then meets"), "{out}");
}

/// 64 bitten geniş tam sayı tipi yok: 32 bitlik üç çarpanın K1'deki
/// genişliği 128'dir.
#[test]
fn a_result_wider_than_every_integer_type_has_no_way_around() {
    let wide = "in a : u32\n    in b : u32\n    in c : u32\n    out y : bool";
    let src = module(wide, "y = a * b * c > 5");
    let en = check("wide-en", "en", &src);
    assert!(
        en.contains("no integer type is 128 bits wide yet (the widest is 64)"),
        "{en}"
    );
    let tr = check("wide-tr", "tr", &src);
    assert!(
        tr.contains("henüz 128 bit genişliğinde tam sayı tipi yok (en genişi 64)"),
        "{tr}"
    );
}

/// Kök 64 bite sığıyorsa genişliği söylenir: 8 bitlik dört çarpan 64 bit.
#[test]
fn the_widest_integer_type_is_still_a_way_around() {
    let out = check(
        "edge",
        "en",
        &module(&U8S.replace("u16", "u64"), "y = (a * b * c * d) as u64"),
    );
    assert!(out.contains("'let v : u64 = …'"), "{out}");
}

// ═══ Öteki uyarıların genişliği (Karar 5) ════════════════════════════════

/// `(s + r) + r` 10 bittir, `(s * r) + r` 17, `(s + r) * r` 18: içteki
/// kesme de kalkar.
#[test]
fn the_natural_width_in_every_transition_warning_is_the_one_of_v0_2_0() {
    let ports = "in t : Trit\n    in s : i8\n    in r : i8\n    in c : bool\n    out y : i32";
    for (tag, code, body, width) in [
        ("w2015", "W2015", "y = (((s + r) + r) / s) as i32", 10),
        ("w2016", "W2016", "y = (((s + r) * r) + s) as i32", 18),
        (
            "w2018",
            "W2018",
            "let v = if c { s } else { (s + r) + r }\n    y = v as i32",
            10,
        ),
        (
            "w2018t",
            "W2018",
            "let v = if c { s } else { t * ((s * r) + r) }\n    y = v as i32",
            17,
        ),
        ("w2019", "W2019", "y = ((s + r) + r) | s", 10),
    ] {
        let out = check(tag, "en", &module(ports, body));
        let line = out
            .lines()
            .find(|l| l.contains(&format!("warning[{code}]")))
            .unwrap_or_else(|| panic!("{code}: {out}"));
        assert!(
            line.contains(&format!("natural width is {width})")),
            "{body}\n{line}"
        );
    }
}

/// `S + 1` (`S : Trit` generic) i3'tür, literal değil (#626): `& | ^`'nin
/// öteki yanı ona uymaz, seçimin kolu kesilir.
#[test]
fn an_arm_beside_a_generic_trit_sum_warns() {
    let select = |other: &str| {
        format!(
            "module G<const S : Trit> {{\n    in p : i3\n    in q : i3\n    in t : Trit\n    in e : bool\n    out y : i6\n    y = (if e {{ p }} else {{ p * q }}) & (({other} + 1) + 1)\n}}\n\nmodule Top {{\n    in p : i3\n    in q : i3\n    in t : Trit\n    in e : bool\n    out y : i6\n    let g = G<1> {{ p: p, q: q, t: t, e: e }}\n    y = g.y\n}}\n"
        )
    };
    for (tag, other) in [("generic", "S"), ("signal", "t")] {
        let out = check(tag, "en", &select(other));
        assert!(out.contains("warning[W2018]"), "{other}: {out}");
    }
}

// ═══ tests/ui ═══════════════════════════════════════════════════════════

#[test]
fn ui_824_the_warned_form_and_the_ways_around() {
    let fixture =
        |name: &str| std::fs::read_to_string(root().join("tests/ui").join(name)).expect("fikstür");
    let src = fixture("fail/824_growing_sum_warning.volt");
    assert!(src.starts_with("//~ W2016"), "{src}");
    let out = check("ui-fail", "en", &src);
    assert_eq!(out.matches("warning[").count(), 1, "{out}");
    assert!(
        out.contains("m_test.volt:16:9") && out.contains("warning[W2016]"),
        "{out}"
    );
    let out = check(
        "ui-pass",
        "en",
        &fixture("pass/824_growing_sum_explicit_width.volt"),
    );
    assert!(!out.contains("warning["), "{out}");
}

// ═══ Verilator: bugünkü değerler ve yardımın yolları ═════════════════════

/// ADR-0200'ün tablosu ve Karar 4 ile 6'nın değerleri, elle: bugünkü kural
/// (ADR-0025) her toplamı 9, her çarpımı 16 bitte sarar.
/// 765 - 512 = 253; 253 + 255 = 508; 508 / 4 = 127; 255 * 255 = 65025,
/// 65025 * 255 mod 2^16 = 767, 767 * 255 = 195585; 127 * 3 - 512 = -131,
/// -131 + 127 = -4. `/`: (510 - 256) / 3 = 84. Yollar: 4 * 255 = 1020.
const SIM: &str = "\
module Sums {
    in  a : u8
    in  b : u8
    in  c : u8
    in  d : u8
    in  e : i8
    in  t : Trit
    in  p : u8
    in  q : u8
    out left   : u16
    out right  : u16
    out shift  : u8
    out named  : u16
    out cast   : u16
    out above  : bool
    out cube   : u24
    out fourth : u32
    out minus  : i16
    out trit   : i16
    out same   : bool
    out ratio  : u8
    out three  : u16
    out pairs  : u16
    out low    : u8
    out way    : u16
    out near   : u16
    left = a + b + c + d
    right = a + (b + (c + d))
    shift = (a + b + c + d) >> 2
    let n = a + b + c
    named = n as u16
    cast = (a + b + c) as u16
    above = a + b + c > 500
    cube = (a * b * c) as u24
    fourth = a * b * c * d
    minus = e + e + e + e
    trit = (e + (t * (e + e))) + e
    same = a + b + c == a + b
    ratio = (a + b) / (p + q)
    three = a + b + c
    pairs = (a + b) + (c + d)
    low = a + b + c + d
    let v : u11 = a + b + c
    way = v + (d as u11)
    let w : u10 = a + b + c
    near = w + d
}

test \"every input at its largest value\" {
    let dut = Sums { };
    dut.a = 255;
    dut.b = 255;
    dut.c = 255;
    dut.d = 255;
    dut.e = 127;
    dut.t = 1;
    dut.p = 1;
    dut.q = 2;
    step(1);
    assert_eq(dut.left, 508);
    assert_eq(dut.right, 508);
    assert_eq(dut.shift, 127);
    assert_eq(dut.named, 253);
    assert_eq(dut.cast, 253);
    assert_eq(dut.above, false);
    assert_eq(dut.cube, 767);
    assert_eq(dut.fourth, 195585);
    assert_eq(dut.minus, 65532);
    assert_eq(dut.trit, 65532);
    assert_eq(dut.same, false);
    assert_eq(dut.ratio, 84);
    assert_eq(dut.three, 765);
    assert_eq(dut.pairs, 1020);
    assert_eq(dut.low, 252);
    assert_eq(dut.way, 1020);
    assert_eq(dut.near, 1020);
}
";

#[test]
fn the_table_of_the_adr_holds_in_simulation() {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let args = ["test", "m_test.volt", "--target-dir", "build"];
    let (code, out) = volt("sim", "en", SIM, &args);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("test result: ok. 1 passed; 0 failed"), "{out}");
}

/// Araç gerektirmez: değeri değişecek on bir satırda W2016, `ratio`'nun iki
/// işleneninde W2015; son dört satırda uyarı yok.
#[test]
fn the_table_of_the_adr_warns_where_the_value_changes() {
    let out = check("table", "en", SIM);
    assert_eq!(out.matches("warning[W2016]").count(), 11, "{out}");
    assert_eq!(out.matches("warning[W2015]").count(), 2, "{out}");
    assert_eq!(out.matches("warning[").count(), 13, "{out}");
}
