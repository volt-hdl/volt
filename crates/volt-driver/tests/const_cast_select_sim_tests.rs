//! Bir sabitin `as` dönüşümü, sabitin SV'de katlandığı literalin bit
//! seçimi olmadan (#595), davranış olarak, gerçek Verilator'da
//! (`volt test`).
//!
//! Kural: `as uN` değerin alt N bitini bırakır (type-inference.md §3.6,
//! ADR-0115; ADR-0167 Karar 2 tip denetimine aynı değeri verir): i8'de -1
//! = 1111_1111, `-1 as u3` = 111 = 7; işaretli kaynağın daha geniş hedefe
//! dönüşümü işaret genişletmedir (sv-mapping.md §6: `a as i16` →
//! `{{8{a[7]}}, a}`), `-1 as i16` = 0xFFFF, `-1 as u16` = 0xFFFF; `9 as
//! u3` = 1. Beklenen değerler bu kurallardan elle yazıldı (her testin
//! yorumunda); derleyici ya da simülatör çıktısından alınmadı. Üretilen
//! SV'nin metni karşılaştırılmaz.
//!
//! Düzeltmeden önce üretici sabit adının dönüşümünü basit sinyal gibi
//! yazıyordu: ad literale katlanır, sonra dilimlenirdi (`x[(-8'sd1)[2:0]]`,
//! `{{8{(-8'sd1)[7]}}, (-8'sd1)}`). SV literalden bit seçemez; Verilator
//! sözdizimi hatası verir ve `volt test` dururdu (`volt build` çıkış 0).
//!
//! Verilator yoksa testler atlanır; `VOLT_REQUIRE_TOOLS=verilator` ile
//! (CI'ın araçlı işi) yokluk testi düşürür (ADR-0079 §3).

mod tools;

use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-constcast-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    dir
}

/// `src`'yi (tasarım + test blokları) `volt test` ile koşar; `passed` test
/// geçmeli, hiçbiri düşmemeli.
fn sim(tag: &str, src: &str, passed: usize) {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir(tag);
    std::fs::write(dir.join("case.volt"), src).expect("yaz");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1")
        .current_dir(&dir)
        .args(["test", "case.volt", "--target-dir", "build"])
        .output()
        .expect("volt test");
    let text = format!(
        "{}\n--- stderr\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    // CI günlüğünde testin Verilator'da koştuğu görünsün (atlanan test de
    // "ok" yazar).
    eprintln!("--- volt test (const_cast_select_sim_tests::{tag})\n{text}");
    assert!(out.status.success(), "{text}");
    assert!(
        text.contains(&format!("{passed} passed; 0 failed")),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// #595'in iki biçimi: `x[K as u3]`, K = -1 (indeks 7) ve K = 1 (indeks 1).
/// - x = 0x80 (1000_0000): bit 7 = 1, bit 1 = 0.
/// - x = 0x02 (0000_0010): bit 7 = 0, bit 1 = 1.
/// - x = 0x7D (0111_1101): bit 7 ve bit 1 = 0; bit 0 ve bit 6 1'dir, yanlış
///   bir kesme onları okurdu.
#[test]
fn issue_595_index_of_a_cut_constant() {
    sim(
        "index",
        r#"const K : i8 = -1
const J : i8 = 1

module M {
    in  x : u8
    out y : bool
    out z : bool
    y = x[K as u3]
    z = x[J as u3]
}
test "bit 7" {
    let dut = M { };
    dut.x = 0x80;
    step(1);
    assert_true(dut.y);
    assert_false(dut.z);
}
test "bit 1" {
    let dut = M { };
    dut.x = 0x02;
    step(1);
    assert_false(dut.y);
    assert_true(dut.z);
}
test "neither" {
    let dut = M { };
    dut.x = 0x7D;
    step(1);
    assert_false(dut.y);
    assert_false(dut.z);
}
"#,
        3,
    );
}

/// Üreticinin literali seçtiği her konum: `tests/ui/pass/595_const_cast_select.volt`'un
/// tasarımı ve parça seçimi genişliği (`width`) ile aralık sınırı (`bound`).
/// Bu ikisinin genişliğini üretici bilmez (ortak değerlendirici `as`'ı
/// katlamaz); genişlik gölgesi testi onları korpusta kapsam boşluğu sayar,
/// bu yüzden yalnız burada. K = -1, P = 2, U = 9:
/// K as u3 = 7, P as u3 = 2, P as u2 = 2, U as u3 = 1, K as i16 = 0xFFFF,
/// K as u16 = 0xFFFF.
/// x = 0xB4 = 1011_0100:
/// - idx = x[7] = 1;
/// - start = x[2 +: 2] = x[3:2] = 01 = 1;
/// - width = x[0 +: 2] = x[1:0] = 00 = 0;
/// - bound = x[7:4] = 1011 = 0xB;
/// - shl = x << 1, u8: 0x168 mod 0x100 = 0x68;
/// - sum = x + 7 = 0xB4 + 7 = 0xBB (u8'e sığar);
/// - eq: d == 7 (d = 7 → 1, d = 6 → 0);
/// - cut_u, by_fn, port = 7;
/// - held: `reg r : u3 = K as u3`, reset değeri 7; bir kenardan sonra d;
/// - inl: `s` blok içinde `cut(K)` alır (ikame kipi): reset 0, kenardan
///   sonra 7.
#[test]
fn issue_595_every_position_of_a_cut_constant() {
    sim(
        "positions",
        r#"const K : i8 = -1
const P : i8 = 2
const U : u8 = 9

fn cut(a: i8) -> u3 {
    a as u3
}

module CastChild {
    in  a : u3
    out b : u3
    b = a
}

module M {
    in  clk    : clock
    in  x      : u8
    in  d      : u3
    out idx    : bool
    out start  : bits<2>
    out width  : bits<2>
    out bound  : bits<4>
    out shl    : u8
    out cut_u  : u3
    out wide_i : i16
    out wide_u : u16
    out eq     : bool
    out sum    : u8
    out by_fn  : u3
    out port   : u3
    out held   : u3
    out inl    : u3

    reg r : u3 = K as u3
    reg s : u3 = 0

    on clk {
        r <= d
        for i in 0..2 {
            s <= cut(K)
        }
    }

    idx = x[K as u3]
    start = x[P as u3 +: 2]
    width = x[0 +: P as u2]
    bound = x[K as u3 : 4]
    shl = x << (U as u3)
    cut_u = K as u3
    wide_i = K as i16
    wide_u = K as u16
    eq = d == (K as u3)
    sum = x + (K as u3)
    by_fn = cut(K)
    let child = CastChild { a: K as u3 }
    port = child.b
    held = r
    inl = s
}
test "combinational positions" {
    let dut = M { };
    dut.x = 0xB4;
    dut.d = 7;
    step(1);
    assert_true(dut.idx);
    assert_eq(dut.start, 1);
    assert_eq(dut.width, 0);
    assert_eq(dut.bound, 0xB);
    assert_eq(dut.shl, 0x68);
    assert_eq(dut.cut_u, 7);
    assert_eq(dut.wide_i, 0xFFFF);
    assert_eq(dut.wide_u, 0xFFFF);
    assert_true(dut.eq);
    assert_eq(dut.sum, 0xBB);
    assert_eq(dut.by_fn, 7);
    assert_eq(dut.port, 7);
    dut.d = 6;
    step(1);
    assert_false(dut.eq);
}
test "reset value and block substitution" {
    let dut = M { };
    dut.d = 3;
    reset();
    assert_eq(dut.held, 7);
    assert_eq(dut.inl, 0);
    step(1);
    assert_eq(dut.held, 3);
    assert_eq(dut.inl, 7);
}
"#,
        2,
    );
}
