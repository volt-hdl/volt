//! İçinde büyüyen bir toplam olan Trit çarpımının hedefi (#803, #812): çarpım
//! iN'in doğal genişliğinde hesaplanır (`t * (s + s)`, s : i8, 9 bit,
//! ADR-0145). Dar hedefe açık dönüşümle iner, yanındaki dar işlenen ve kol
//! açıkça genişler; Verilator genişlik uyarısı vermez. Uyarı `volt test`'i
//! durdurur (#317): aşağıdaki tasarımın çalışması temiz lint'in kanıtıdır.
//!
//! Değerler elle hesaplandı: `Trit * iN` ternary MAC'tir, +1 → x, -1 → -x,
//! 0 → 0 (type-inference.md §3.3); dar hedef sonucun alt bitlerini tutar
//! (§4). Girdiler s = 100, r = 60; i8 deseni n + 256, i16 deseni n + 65536.
//!
//! Verilator yoksa test atlanır; `VOLT_REQUIRE_TOOLS=verilator` ile yokluk
//! testi düşürür (ADR-0079 §3).

mod tools;

use std::process::Command;

const DESIGN: &str = "\
fn weigh(t : Trit, x : i8, y : i8) -> i8 {
    t * (x + y)
}

module Pair {
    in  xs : [i8; 2]
    out lo : i8
    out hi : i8
    lo = xs[0]
    hi = xs[1]
}

module Triple {
    in  xs : [i8; 3]
    out lo : i8
    out mid : i8
    out hi : i8
    lo = xs[0]
    mid = xs[1]
    hi = xs[2]
}

module TritTargets {
    in  clk : clock
    in  tp : bool
    in  tn : bool
    in  s  : i8
    in  r  : i8
    in  c  : bool
    in  k  : u2
    out plain  : i8
    out wide   : i16
    out ops    : i8
    out signal : i8
    out mask   : i8
    out arm    : i8
    out inner  : i8
    out read   : i8
    out kase   : i8
    out chain  : i8
    out twice  : i8
    out swap   : i8
    out named  : i8
    out block  : i8
    out call   : i8
    out shift  : i8
    out invert : i8
    out cast   : u8
    out held   : i8
    out lo     : i8
    out hi     : i8
    out arr0   : i8
    out arr1   : i8
    out arr2   : i8
    out rep0   : i8
    out rep1   : i8
    out sel0   : i8
    out sel1   : i8

    let t : Trit = if tp { 1 } else if tn { -1 } else { 0 }
    let v : i8 = t * (s + r)
    reg acc : i8 = 0
    on clk {
        acc <= t * (s + r)
    }
    held = acc
    let pair = Pair { xs: [t * (s + r), s] }
    lo = pair.lo
    hi = pair.hi
    let triple = Triple { xs: [s, t * (s + r), s] }
    arr0 = triple.lo
    arr1 = triple.mid
    arr2 = triple.hi
    let rep = Pair { xs: [t * (s + r); 2] }
    rep0 = rep.lo
    rep1 = rep.hi
    let chosen = Pair { xs: if c { [t * (s + r), s] } else { [s, t * (s + r)] } }
    sel0 = chosen.lo
    sel1 = chosen.hi

    plain  = t * (s + s)
    wide   = t * (s + s)
    ops    = (t * (s + s)) + 200 / (4 ^ 1)
    signal = (t * (s + r)) + r
    mask   = (t * (s + r)) & r
    arm    = if c { t * (s + r) } else { s }
    inner  = if c { s } else { if s > r { t * (s + r) } else { r } }
    read   = (if c { t * (s + r) } else { s }) + r
    kase   = match k { 0 => t * (s + r), 1 => s, _ => r }
    chain  = (match k { 0 => t * (s + r), 1 => s, _ => r }) + r
    twice  = t * (t * (s + r))
    swap   = (s + r) * t
    named  = v
    comb {
        block = t * (s + r)
    }
    call   = weigh(t, s, r)
    shift  = ((t * (s + r)) + r) >> 1
    invert = ~((t * (s + r)) + r)
    cast   = ((t * (s + r)) + r) as u8
}

test \"plus one\" {
    let dut = TritTargets { };
    dut.tp = true;
    dut.tn = false;
    dut.s = 100;
    dut.r = 60;
    dut.c = true;
    dut.k = 0;
    step(1);
    // 100 + 100 = 200; 200 / (4 ^ 1) = 200 / 5 = 40.
    assert_eq(dut.plain, 200);
    assert_eq(dut.wide, 200);
    assert_eq(dut.ops, 240);
    // 100 + 60 = 160; 160 + 60 = 220; 160 & 60 = 1010_0000 & 0011_1100 = 32.
    assert_eq(dut.signal, 220);
    assert_eq(dut.mask, 32);
    assert_eq(dut.arm, 160);
    assert_eq(dut.inner, 100);
    assert_eq(dut.read, 220);
    assert_eq(dut.kase, 160);
    assert_eq(dut.chain, 220);
    assert_eq(dut.twice, 160);
    assert_eq(dut.swap, 160);
    assert_eq(dut.named, 160);
    assert_eq(dut.block, 160);
    assert_eq(dut.call, 160);
    // 220 >> 1 = 110; ~220 = -221, alt 8 biti 35.
    assert_eq(dut.shift, 110);
    assert_eq(dut.invert, 35);
    assert_eq(dut.cast, 220);
    assert_eq(dut.held, 160);
    // Dizinin geniş yazılan elemanı komşusunu kaydırırdı (#812; hi 200'dü).
    assert_eq(dut.lo, 160);
    assert_eq(dut.hi, 100);
    assert_eq(dut.arr0, 100);
    assert_eq(dut.arr1, 160);
    assert_eq(dut.arr2, 100);
    assert_eq(dut.rep0, 160);
    assert_eq(dut.rep1, 160);
    assert_eq(dut.sel0, 160);
    assert_eq(dut.sel1, 100);
}

test \"minus one\" {
    let dut = TritTargets { };
    dut.tp = false;
    dut.tn = true;
    dut.s = 100;
    dut.r = 60;
    dut.c = false;
    dut.k = 1;
    step(1);
    // -200: i8 56, i16 65336; -200 + 40 = -160: 96.
    assert_eq(dut.plain, 56);
    assert_eq(dut.wide, 65336);
    assert_eq(dut.ops, 96);
    // -160: i8 96; -160 + 60 = -100: 156; 96 & 60 = 0110_0000 & 0011_1100 = 32.
    assert_eq(dut.signal, 156);
    assert_eq(dut.mask, 32);
    assert_eq(dut.arm, 100);
    assert_eq(dut.inner, 96);
    assert_eq(dut.read, 160);
    assert_eq(dut.kase, 100);
    assert_eq(dut.chain, 160);
    // -1 * (-1 * 160) = 160.
    assert_eq(dut.twice, 160);
    assert_eq(dut.swap, 96);
    assert_eq(dut.named, 96);
    assert_eq(dut.block, 96);
    assert_eq(dut.call, 96);
    // -100 >> 1 = -50: 206; ~(-100) = 99.
    assert_eq(dut.shift, 206);
    assert_eq(dut.invert, 99);
    assert_eq(dut.cast, 156);
    assert_eq(dut.held, 96);
    assert_eq(dut.lo, 96);
    assert_eq(dut.hi, 100);
    assert_eq(dut.arr0, 100);
    assert_eq(dut.arr1, 96);
    assert_eq(dut.arr2, 100);
    assert_eq(dut.rep0, 96);
    assert_eq(dut.rep1, 96);
    // c = false: çarpım ikinci elemandır.
    assert_eq(dut.sel0, 100);
    assert_eq(dut.sel1, 96);
}

test \"zero\" {
    let dut = TritTargets { };
    dut.tp = false;
    dut.tn = false;
    dut.s = 100;
    dut.r = 60;
    dut.c = true;
    dut.k = 2;
    step(1);
    // Çarpım 0'dır; geriye öteki işlenen kalır.
    assert_eq(dut.plain, 0);
    assert_eq(dut.wide, 0);
    assert_eq(dut.ops, 40);
    assert_eq(dut.signal, 60);
    assert_eq(dut.mask, 0);
    assert_eq(dut.arm, 0);
    assert_eq(dut.inner, 100);
    assert_eq(dut.read, 60);
    assert_eq(dut.kase, 60);
    assert_eq(dut.chain, 120);
    assert_eq(dut.twice, 0);
    assert_eq(dut.swap, 0);
    assert_eq(dut.named, 0);
    assert_eq(dut.block, 0);
    assert_eq(dut.call, 0);
    // 60 >> 1 = 30; ~60 = -61: 195.
    assert_eq(dut.shift, 30);
    assert_eq(dut.invert, 195);
    assert_eq(dut.cast, 60);
    assert_eq(dut.held, 0);
    assert_eq(dut.lo, 0);
    assert_eq(dut.hi, 100);
    assert_eq(dut.arr0, 100);
    assert_eq(dut.arr1, 0);
    assert_eq(dut.arr2, 100);
    assert_eq(dut.rep0, 0);
    assert_eq(dut.rep1, 0);
    assert_eq(dut.sel0, 0);
    assert_eq(dut.sel1, 100);
}
";

fn volt(tag: &str, args: &[&str]) -> (bool, String) {
    let dir = std::env::temp_dir().join(format!("volt-trit-target-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    std::fs::write(dir.join("trit_target_test.volt"), DESIGN).expect("yaz");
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

/// 0.1.27'de Verilator WIDTHTRUNC (`plain`) ve WIDTHEXPAND (`signal`) verdi,
/// `volt test` durdu.
#[test]
fn issue_803_a_wide_trit_product_reaches_its_target_without_a_lint_warning() {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let (ok, out) = volt(
        "sim",
        &["test", "trit_target_test.volt", "--target-dir", "build"],
    );
    assert!(ok, "{out}");
    assert!(out.contains("test result: ok. 3 passed; 0 failed"), "{out}");
    assert!(!out.contains("WIDTH"), "{out}");
}

/// Araç gerektirmez: tasarım tanısız derlenir.
#[test]
fn issue_803_the_design_builds_without_a_diagnostic() {
    let (ok, out) = volt("build", &["build", "trit_target_test.volt"]);
    assert!(ok, "{out}");
    assert!(!out.contains("error") && !out.contains("warning"), "{out}");
}
