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

fn volt(tag: &str, design: &str, args: &[&str]) -> (bool, String) {
    let dir = std::env::temp_dir().join(format!("volt-trit-target-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    std::fs::write(dir.join("trit_target_test.volt"), design).expect("yaz");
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
        DESIGN,
        &["test", "trit_target_test.volt", "--target-dir", "build"],
    );
    assert!(ok, "{out}");
    assert!(out.contains("test result: ok. 3 passed; 0 failed"), "{out}");
    assert!(!out.contains("WIDTH"), "{out}");
}

/// Araç gerektirmez: tasarım tanısız derlenir.
#[test]
fn issue_803_the_design_builds_without_a_diagnostic() {
    let (ok, out) = volt("build", DESIGN, &["build", "trit_target_test.volt"]);
    assert!(ok, "{out}");
    assert!(!out.contains("error") && !out.contains("warning"), "{out}");
}

/// Sıfıra bölme: değer aranmaz.
const NO_VALUE: i64 = i64::MIN;

/// Bir girdi: t, s, r, c, k.
type Input = (i64, i64, i64, bool, u8);

/// `n` bitlik işaretli değer: alt n bit.
fn cut(n: u32, x: i64) -> i64 {
    (x << (64 - n)) >> (64 - n)
}

/// Çarpımın bir işlenenin içinde kaldığı biçim: çıkış genişliği, ifade ve
/// 0.1.27'nin değeri. ADR-0198: v0.2.0'a kadar yazılan değer değişmez.
struct Operand {
    out: u32,
    form: &'static str,
    value: fn(Input) -> i64,
}

/// `if c { s } else { t * (s * r) }`: çarpım 16 bittir, sığar.
fn picked((t, s, r, c, _): Input) -> i64 {
    if c {
        s
    } else {
        t * s * r
    }
}

/// `match k { 0 => t * (s * r), 1 => s, _ => r }`.
fn matched((t, s, r, _, k): Input) -> i64 {
    match k {
        0 => t * s * r,
        1 => s,
        _ => r,
    }
}

const PICKED: &str = "(if c { s } else { t * (s * r) })";
const MATCHED: &str = "(match k { 0 => t * (s * r), 1 => s, _ => r })";

/// Seçimin ortak genişliği 8 bittir; `P` seçim, `M` onun `match` biçimi.
/// `as`'ın altındaki toplam ve fark 9 bite, çarpım 16 bite kesilir (doğal
/// genişlik, ADR-0025), `-` kesilmez; `/` işleneninin yazıldığı bütün
/// bitleri okur, 12 bitlik hedefe yazılan bölmede 12 bittir (ADR-0041).
const OPERANDS: &[Operand] = &[
    Operand {
        out: 16,
        form: "(P + r) as i16",
        value: |i| cut(9, picked(i) + i.2),
    },
    Operand {
        out: 16,
        form: "((P + r) >> 1) as i16",
        value: |i| cut(9, picked(i) + i.2) >> 1,
    },
    Operand {
        out: 16,
        form: "(M + r) as i16",
        value: |i| cut(9, matched(i) + i.2),
    },
    Operand {
        out: 16,
        form: "(P - r) as i16",
        value: |i| cut(9, picked(i) - i.2),
    },
    Operand {
        out: 16,
        form: "(P * r) as i16",
        value: |i| cut(16, picked(i) * i.2),
    },
    Operand {
        out: 16,
        form: "(-P) as i16",
        value: |i| -picked(i),
    },
    Operand {
        out: 16,
        form: "((~(t * (s * r))) + r) as i16",
        value: |i| cut(8, !(i.0 * i.1 * i.2) + i.2),
    },
    Operand {
        out: 12,
        form: "P / 3",
        value: |i| cut(12, picked(i)) / 3,
    },
    Operand {
        out: 8,
        form: "P / 3",
        value: |i| cut(8, picked(i) / 3),
    },
    // 200 i8'e sığmaz, örüntüsü -56'dır; çarpımın genişliğinde de öyle.
    Operand {
        out: 16,
        form: "((t * (s * r)) + ((s + r) & 200)) as i16",
        value: |i| p(i) + ((i.1 + i.2) & -56),
    },
    // Genişleten `as`'ın işleneni i8'de bölünür: t = -1, s = -128 için
    // çarpım -128'e sarar (ADR-0145 Karar 8), -128 / -128 = 1.
    Operand {
        out: 24,
        form: "((s / (t * s)) as i8) as i24",
        value: |i| i.1.checked_div(cut(8, i.0 * i.1)).unwrap_or(NO_VALUE),
    },
    // Aynı genişlikteki `as`'ın işleneni de i8'de bölünür.
    Operand {
        out: 16,
        form: "(((s / (t * s)) as i8) | (t * (s * r))) as i16",
        value: |i| {
            i.1.checked_div(cut(8, i.0 * i.1))
                .map_or(NO_VALUE, |q| q | p(i))
        },
    },
    // İşareti değiştiren `as` sınırdır: işleneni u8'de yazılır, sonuç i8'den
    // işaretiyle genişler.
    Operand {
        out: 16,
        form: "(t * (s * r)) | (((s as u8) | (r as u8)) as i8)",
        value: |i| p(i) | i.1 | i.2,
    },
    // -200'ün 8 bitlik örüntüsü 56'dır.
    Operand {
        out: 16,
        form: "((t * (s * r)) + ((s + r) & -200)) as i16",
        value: |i| p(i) + ((i.1 + i.2) & 56),
    },
];

/// Değeri aranmayan, lint'i temiz olması gereken biçimler: çarpımın
/// yanındaki dar kaydırma, `~`, literal, iç seçim, aynı genişlikte `as`,
/// karşılaştırmanın iki yanı ve kesilen işlenen (#604).
const CLEAN: &[(&str, &str)] = &[
    ("i16", "((r >> 2) & (t * (s * r))) as i16"),
    ("i8", "(r << 2) - (t * (s * r))"),
    ("i8", "(~r) | (t * (s * r))"),
    ("i8", "(t * (s * r)) + 5"),
    ("i8", "(t * (s * r)) & -3"),
    ("i8", "(t * (s * r)) + KN"),
    ("i8", "if c { s } else { if s > r { t * (s * r) } else { r } }"),
    ("i16", "((M as i8) | (t * (s * r))) as i16"),
    ("i8", "((s as u8) as i8) ^ (t * (s * r))"),
    ("bool", "P == r"),
    ("bool", "M == (r & (t * (s + r)))"),
    ("bool", "((~r) | (t * (s + r))) == (r << 2)"),
    ("bool", "(P == r) && (r < P)"),
    ("i8", "((-w) as i8) ^ (match k { 0 => r, 1 => s, _ => t * (s * 3) })"),
    ("i8", "((w + w) as i8) % (((t * (if c { s } else { r })) / s) ^ (t * (s + r)))"),
    ("i9", "if c { -((t * (s * 3)) / s) } else { (r * r) >> 1 }"),
    ("i8", "(((t * ((s * r) + r)) << 2) | r) & (((t * ((s * r) >> 1)) - r) << 1)"),
    ("i8", "if c { (r << 2) / (~(t * ((s * r) >> 1))) } else { (r % r) + (t * (s * 3)) }"),
    ("i8", "((~(t * ((s * r) >> 1))) & (t * (s + r))) % (-3 * r)"),
    ("i12", "(if c { if c { ~-3 } else { t * (s * 3) } } else { if c { t * (w * w) } else { w } }) as i12"),
    // Toplam 8 bite kesilir, kesilmeden önce 9 bittir.
    ("i16", "(((~(s * r)) * (t * ((s * r) + r))) + (~s)) as i16"),
    // Çarpımın içindeki ve çarpımsız koldaki `<<`.
    ("i8", "(t * ((s * r) << 1)) | -3"),
    ("i8", "match k { 0 => t * (s * r), 1 => s, _ => (s + r) << k }"),
    // Toplamı 8 bite kesen `t * s`'tir, `<<` değil.
    ("i8", "((t * (s * r)) - ((s + r) << k)) + (t * s)"),
    // Kesilen `<<` önce 8 bite iner, sonra 9 bite genişler.
    ("i8", "((~r) << 3) ^ (((s * r) << 2) | (t * (s + r)))"),
    // Aynı tipe `as`: işleneni dış bölgenin içindedir.
    ("i8", "(t * (s + r)) | ((r & s) as i8)"),
    // `2 + 3` kolu 8 bittir: `<<` bölgesi ve tablo okuması da öyle.
    ("i8", "((if c { 2 + 3 } else { TB[k] }) << 1) & (t * (s * r))"),
];

fn spelled(form: &str) -> String {
    form.replace('P', PICKED).replace('M', MATCHED)
}

/// İşlenen olarak kalan geniş çarpım (#803): Verilator uyarmaz, değer
/// 0.1.27'nin yazdığıdır. t = 1, s = r = 100, c = false için toplam
/// 10000 + 100 = 10100, 9 bitte 10100 - 20 * 512 = -140; yarısı -70.
#[test]
fn issue_803_a_wide_product_inside_an_operand_keeps_the_value_of_the_operation() {
    simulate("operands", OPERANDS, CLEAN, &[-140, -70, -140]);
}

/// Verilator `forms`'u uyarısız derler ve `value`'ların değerini verir;
/// `clean` biçimlerinde yalnız uyarı aranır. `by_hand`, baştaki biçimlerin
/// t = 1, s = r = 100, c = false, k = 2 için elle hesaplanan değeridir.
fn simulate(tag: &str, forms: &[Operand], clean: &[(&str, &str)], by_hand: &[i64]) {
    for (o, &want) in forms.iter().zip(by_hand) {
        // `match k`'nin çarpım kolu k = 0'dadır.
        let k = if o.form.contains('M') { 0 } else { 2 };
        assert_eq!((o.value)((1, 100, 100, false, k)), want, "{}", o.form);
    }
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let mut ports = String::new();
    let mut body = String::new();
    for (i, o) in forms.iter().enumerate() {
        ports += &format!("    out y{i} : i{}\n", o.out);
        body += &format!("    y{i} = {}\n", spelled(o.form));
    }
    for (i, (ty, form)) in clean.iter().enumerate() {
        ports += &format!("    out z{i} : {ty}\n");
        body += &format!("    z{i} = {}\n", spelled(form));
    }
    let mut checks = String::new();
    for t in [1, -1, 0] {
        for (s, r) in [
            (100, 100),
            (10, 3),
            (100, 20),
            (100, -128),
            (-128, 77),
            (-7, 3),
            (-64, 5),
        ] {
            for (c, k) in [(false, 0), (true, 1), (false, 2)] {
                checks += &format!(
                    "    dut.tp = {};\n    dut.tn = {};\n    dut.s = {};\n    dut.r = {};\n    \
                     dut.w = 9;\n    dut.c = {c};\n    dut.k = {k};\n    step(1);\n",
                    t == 1,
                    t == -1,
                    s & 0xff,
                    r & 0xff
                );
                for (i, o) in forms.iter().enumerate() {
                    let want = (o.value)((t, s, r, c, k));
                    if want == NO_VALUE {
                        continue;
                    }
                    let want = want & ((1 << o.out) - 1);
                    checks += &format!("    assert_eq(dut.y{i}, {want});\n");
                }
            }
        }
    }
    let design = format!(
        "const KN : i8 = -3;\nconst TB : [i8; 4] = [100, -3, 7, 0];\n\nmodule Operands {{\n    in  tp : bool\n    in  tn : bool\n    \
         in  s : i8\n    in  r : i8\n    in  w : i12\n    in  c : bool\n    in  k : u2\n{ports}\n    \
         let t : Trit = if tp {{ 1 }} else if tn {{ -1 }} else {{ 0 }}\n{body}}}\n\n\
         test \"operands\" {{\n    let dut = Operands {{ }};\n{checks}}}\n"
    );
    let (ok, out) = volt(
        tag,
        &design,
        &["test", "trit_target_test.volt", "--target-dir", "build"],
    );
    assert!(ok, "{out}\n{design}");
    assert!(out.contains("test result: ok. 1 passed; 0 failed"), "{out}");
    assert!(!out.contains("WIDTH"), "{out}");
}

/// Kaydırma sol işleneninin tipindedir (type-inference.md): `r << n`, r : i8,
/// 8 bite kesilir, ondan sonra genişler (#816).
fn sh((_, _, r, _, _): Input, n: u8) -> i64 {
    cut(8, r << n)
}

/// `t * (s * r)`, 16 bit.
fn p((t, s, r, _, _): Input) -> i64 {
    t * s * r
}

const SHIFTED: &[Operand] = &[
    Operand {
        out: 16,
        form: "((t * (s * r)) + (r << 2)) as i16",
        value: |i| p(i) + sh(i, 2),
    },
    Operand {
        out: 16,
        form: "((t * (s * r)) - (r << 2)) as i16",
        value: |i| p(i) - sh(i, 2),
    },
    Operand {
        out: 16,
        form: "((t * (s * r)) * (r << 2)) as i16",
        value: |i| cut(16, p(i) * sh(i, 2)),
    },
    Operand {
        out: 16,
        form: "((t * (s * r)) / (r << 2)) as i16",
        value: |i| p(i).checked_div(sh(i, 2)).unwrap_or(NO_VALUE),
    },
    Operand {
        out: 16,
        form: "((t * (s * r)) & (r << 2)) as i16",
        value: |i| p(i) & sh(i, 2),
    },
    Operand {
        out: 16,
        form: "((t * (s * r)) ^ (r << 2)) as i16",
        value: |i| p(i) ^ sh(i, 2),
    },
    Operand {
        out: 16,
        form: "(t * (s * r)) & (r << 2)",
        value: |i| p(i) & sh(i, 2),
    },
    Operand {
        out: 16,
        form: "(t * (s * r)) ^ (r << 2)",
        value: |i| p(i) ^ sh(i, 2),
    },
    Operand {
        out: 16,
        form: "((t * (s * r)) % (r << 2)) as i16",
        value: |i| p(i).checked_rem(sh(i, 2)).unwrap_or(NO_VALUE),
    },
    Operand {
        out: 16,
        form: "((r << 2) - (t * (s * r))) as i16",
        value: |i| sh(i, 2) - p(i),
    },
    Operand {
        out: 16,
        form: "((t * (s * r)) & (r << k)) as i16",
        value: |i| p(i) & sh(i, i.4),
    },
    Operand {
        out: 16,
        form: "((t * (s + r)) + (r << 2)) as i16",
        // Toplam bugün 9 bittedir, `<<` olmadan da.
        value: |i| cut(9, i.0 * (i.1 + i.2) + sh(i, 2)),
    },
    Operand {
        out: 16,
        form: "((t * (s * r)) + ((r << 2) + s)) as i16",
        value: |i| p(i) + sh(i, 2) + i.1,
    },
    Operand {
        out: 16,
        form: "((t * (s * r)) & ((r << 2) >> 1)) as i16",
        value: |i| p(i) & (sh(i, 2) >> 1),
    },
    Operand {
        out: 16,
        form: "((t * (s * r)) & (~(r << 2))) as i16",
        value: |i| p(i) & !sh(i, 2),
    },
    Operand {
        out: 16,
        form: "((if c { r << 2 } else { t * (s * r) }) & -1) as i16",
        value: |i| if i.3 { sh(i, 2) } else { p(i) },
    },
    // (s + r) << 2 i9'dur: 800 - 1024 = -224; çarpım kesilmez.
    Operand {
        out: 16,
        form: "((t * (s * r)) + ((s + r) << 2)) as i16",
        value: |i| p(i) + cut(9, (i.1 + i.2) << 2),
    },
    Operand {
        out: 16,
        form: "(t * (s * r)) & ((s + r) << 2)",
        value: |i| p(i) & cut(9, (i.1 + i.2) << 2),
    },
    // Çarpım kaydırma kadar geniş, 9 bit; sıra değerden bağımsızdır.
    Operand {
        out: 16,
        form: "(t * (s + r)) | ((s + r) << 1)",
        value: |i| (i.0 * (i.1 + i.2)) | cut(9, (i.1 + i.2) << 1),
    },
    Operand {
        out: 16,
        form: "((s + r) << 2) & (t * (s * r))",
        value: |i| p(i) & cut(9, (i.1 + i.2) << 2),
    },
];

/// Sol işleneninde esnek bir çarpım olan `<<`: 0.1.27'nin değeri kalır
/// (ADR-0198).
/// Taban çarpımın 16 bitindedir (`t * (s + r)` 9), `<<` de.
const CARRIED: &[Operand] = &[
    Operand {
        out: 16,
        form: "(r * (t * (s * 3))) << 1",
        value: |i| cut(16, (i.2 * i.0 * i.1 * 3) << 1),
    },
    Operand {
        out: 16,
        form: "((r * (t * (s * 3))) << 1) as i16",
        value: |i| cut(16, (i.2 * i.0 * i.1 * 3) << 1),
    },
    Operand {
        out: 16,
        form: "(t * (s + r) + r) << 1",
        value: |i| cut(9, (i.0 * (i.1 + i.2) + i.2) << 1),
    },
    Operand {
        out: 16,
        form: "((t * (s + r) + r) << 1) as i16",
        value: |i| cut(9, (i.0 * (i.1 + i.2) + i.2) << 1),
    },
    Operand {
        out: 16,
        form: "(r * (t * (s * r))) << 1",
        value: |i| cut(16, (i.2 * p(i)) << 1),
    },
    Operand {
        out: 24,
        form: "(r * (t * (s * r))) << 1",
        value: |i| cut(16, (i.2 * p(i)) << 1),
    },
    Operand {
        out: 16,
        form: "((r * (t * (s * r))) << 1) as i16",
        value: |i| cut(16, (i.2 * p(i)) << 1),
    },
    Operand {
        out: 16,
        form: "(P << 1) as i16",
        value: |i| cut(16, picked(i) << 1),
    },
    Operand {
        out: 16,
        form: "(-(P << 1)) as i16",
        value: |i| cut(16, -(picked(i) << 1)),
    },
    // Toplam 10 bite kesilir (W2016).
    Operand {
        out: 16,
        form: "((t * (s + r)) + (P << 2)) as i16",
        value: |i| cut(10, i.0 * (i.1 + i.2) + (picked(i) << 2)),
    },
    // `t * s` 8 bittir: `|` da 8 bitte kalır, 280 & 0xff = 24.
    Operand {
        out: 16,
        form: "((t * s) << 1) | ((s + r) << 1)",
        value: |i| cut(8, ((i.0 * i.1) << 1) | ((i.1 + i.2) << 1)),
    },
    Operand {
        out: 16,
        form: "(t * s) | ((s + r) << 1)",
        value: |i| cut(8, (i.0 * i.1) | ((i.1 + i.2) << 1)),
    },
    Operand {
        out: 16,
        form: "(t * (P << 1)) as i16",
        value: |i| cut(16, i.0 * (picked(i) << 1)),
    },
    // Kaydırmayı kesen çarpımın tipi değildir: bölme (W2015), 9 bitlik
    // çarpımdan geniş kaydırma, yanında bir i8 daha olan kaydırma.
    Operand {
        out: 16,
        form: "((t * (s * r)) / ((s + r) << 1)) as i16",
        value: |i| {
            cut(8, p(i))
                .checked_div(cut(8, (i.1 + i.2) << 1))
                .unwrap_or(NO_VALUE)
        },
    },
    Operand {
        out: 16,
        form: "((t * (s * r)) % ((s + r) << 1)) as i16",
        value: |i| {
            cut(8, p(i))
                .checked_rem(cut(8, (i.1 + i.2) << 1))
                .unwrap_or(NO_VALUE)
        },
    },
    Operand {
        out: 16,
        form: "(t * (s + r)) | ((s * r) << 1)",
        value: |i| cut(9, (i.0 * (i.1 + i.2)) | ((i.1 * i.2) << 1)),
    },
    Operand {
        out: 16,
        form: "s & (((s + r) << 3) - (t * (s * r)))",
        value: |i| i.1 & cut(8, ((i.1 + i.2) << 3) - p(i)),
    },
    Operand {
        out: 16,
        form: "(t * (s * r)) & (s | ((s + r) << 1))",
        value: |i| cut(8, p(i) & (i.1 | ((i.1 + i.2) << 1))),
    },
    // Tabanında çarpım olan `<<` geniş bir çarpımın yanında da kesilir.
    Operand {
        out: 16,
        form: "((t * (s + r)) << 1) ^ (t * (s * r))",
        value: |i| cut(8, ((i.0 * (i.1 + i.2)) << 1) ^ p(i)),
    },
    // Esnek çarpım, dar görünen bir çarpımın içinde de esnektir (#817).
    Operand {
        out: 16,
        form: "(t * (s * r)) | ((t * (t * (s + r))) << 1)",
        value: |i| cut(8, p(i) | ((i.0 * i.0 * (i.1 + i.2)) << 1)),
    },
    // Kaydırma i8'dir; burada `|` işlenenlerini de 8 bite keser (#818).
    Operand {
        out: 16,
        form: "(t * (s * r)) | ((t * ((s + r) as i8)) << 1)",
        value: |i| cut(8, p(i) | (cut(8, i.0 * cut(8, i.1 + i.2)) << 1)),
    },
];

/// #816: çarpımın yanındaki `<<` 16 bitte hesaplanıyordu, i8'in attığı
/// bitler kalıyordu: r << 2 = 400, oysa i8'de 400 - 512 = -112.
#[test]
fn issue_816_a_left_shift_beside_a_trit_product_keeps_its_own_width() {
    let by_hand = [
        9888, 10112, -5888, -89, 10000, -10112, 10000, -10112, 32, -10112, 10000, 88, 9988, 9984,
        0, 10000, 9776, 9984, -40, 9984,
    ];
    simulate("shifted", SHIFTED, &[], &by_hand);
}

/// #816 ve #817 sol işleneninde esnek çarpım olmayan `<<`'yi düzeltir.
/// Ötekiler t = 1 iken Trit'siz eşlerinin değerindedir: (3 * 30) << 1 = 180,
/// i16'ya sığar; (120 + 20) << 1 = 280, i9'da 280 - 512 = -232.
#[test]
fn a_left_shift_of_a_trit_product_keeps_the_value_it_had() {
    for (o, want) in CARRIED.iter().zip([180, 180, 32, 32]) {
        assert_eq!((o.value)((1, 10, 3, false, 0)), want, "{}", o.form);
    }
    for (o, want) in CARRIED.iter().zip([12000, 12000, -232, -232]) {
        assert_eq!((o.value)((1, 100, 20, false, 0)), want, "{}", o.form);
    }
    let by_hand = [
        -5536, -5536, 88, 88, -31616, -31616, -31616, 20000, -20000, 264, -40, -12, 20000, 0, 16,
        232, 32, 16, -128, -112, -112,
    ];
    simulate("carried", CARRIED, &[], &by_hand);
}

/// `(t * s) << n`: `t * s` i8'dir, kaydırma da (#817).
fn ts((t, s, _, _, _): Input, n: u8) -> i64 {
    cut(8, cut(8, t * s) << n)
}

/// `t * (s + r)`, 9 bit.
fn q((t, s, r, _, _): Input) -> i64 {
    t * (s + r)
}

/// Sol işlenenindeki çarpımların hepsi somut tipte olan `<<` (#817).
const NARROW: &[Operand] = &[
    Operand {
        out: 16,
        form: "(t * (s + r)) | ((t * s) << 1)",
        value: |i| q(i) | ts(i, 1),
    },
    Operand {
        out: 16,
        form: "(t * (s + r)) ^ ((t * s) << 1)",
        value: |i| q(i) ^ ts(i, 1),
    },
    // Toplam 9 bittedir (W2016).
    Operand {
        out: 16,
        form: "((t * (s + r)) + ((t * s) << 1)) as i16",
        value: |i| cut(9, q(i) + ts(i, 1)),
    },
    Operand {
        out: 16,
        form: "(t * (s * r)) & ((t * s) << 2)",
        value: |i| p(i) & ts(i, 2),
    },
    Operand {
        out: 16,
        form: "((s * t) << 2) | (t * (s * r))",
        value: |i| p(i) | ts(i, 2),
    },
    Operand {
        out: 16,
        form: "((t * (s * r)) - ((t * (s & r)) << 1)) as i16",
        value: |i| p(i) - cut(8, (i.0 * (i.1 & i.2)) << 1),
    },
    Operand {
        out: 16,
        form: "((t * (s * r)) * (((t * s) & r) << 1)) as i16",
        value: |i| cut(16, p(i) * cut(8, (cut(8, i.0 * i.1) & i.2) << 1)),
    },
    Operand {
        out: 16,
        form: "(t * (s * r)) ^ ((~(t * s)) << 2)",
        value: |i| p(i) ^ cut(8, !cut(8, i.0 * i.1) << 2),
    },
    Operand {
        out: 16,
        form: "(t * (s * r)) | ((if c { t * s } else { r }) << 2)",
        value: |i| p(i) | if i.3 { ts(i, 2) } else { sh(i, 2) },
    },
    // Çarpımın içindeki çarpım da dardır.
    Operand {
        out: 16,
        form: "(t * (s * r)) | ((t * (t * s)) << 1)",
        value: |i| p(i) | cut(8, cut(8, i.0 * cut(8, i.0 * i.1)) << 1),
    },
    // `<<`'nin içinde `<<`: her kaydırma i8'dir.
    Operand {
        out: 16,
        form: "(t * (s * r)) | (((t * s) << 1) << 1)",
        value: |i| p(i) | ts(i, 2),
    },
    // İki yanda da dar çarpımlı `<<`.
    Operand {
        out: 16,
        form: "(((t * s) << 1) + ((t * r) << 1)) as i16",
        value: |i| ts(i, 1) + cut(8, cut(8, i.0 * i.2) << 1),
    },
    Operand {
        out: 16,
        form: "((t * (s * r)) + (((t * s) << 1) ^ ((t * r) << 2))) as i16",
        value: |i| p(i) + (ts(i, 1) ^ cut(8, cut(8, i.0 * i.2) << 2)),
    },
    // `s % r` i8'dir, `-s` i9 (type-inference.md §3.3).
    Operand {
        out: 16,
        form: "(t * (s * r)) | ((t * (s % r)) << 2)",
        value: |i| p(i) | cut(8, (i.0 * (i.1 % i.2)) << 2),
    },
    Operand {
        out: 16,
        form: "(t * (s * r)) | ((-t * s) << 1)",
        value: |i| p(i) | cut(8, cut(8, -i.0 * i.1) << 1),
    },
    Operand {
        out: 16,
        form: "(t * (s * r)) | ((t * (-s)) << 2)",
        value: |i| p(i) | cut(9, (i.0 * -i.1) << 2),
    },
];

/// #817: `t * s` i8'dir, kaydırması yanındaki geniş çarpımın bitlerinde
/// hesaplanıyordu: (t * s) << 1 = 200, oysa i8'de 200 - 256 = -56.
#[test]
fn issue_817_a_left_shift_of_a_narrow_trit_product_keeps_its_own_width() {
    // s = 100, r = 20: 120 | -56 = -8, 120 ^ -56 = -80, 120 - 56 = 64.
    for (o, want) in NARROW.iter().zip([-8, -80, 64]) {
        assert_eq!((o.value)((1, 100, 20, false, 0)), want, "{}", o.form);
    }
    simulate("narrow", NARROW, &[], &[]);
}

/// `as`'ın işleneninde, ondan geniş yazılan bir Trit çarpımı (#825). İlk altı
/// satır issue'nunkiler, `q` yerine `r` ile.
const CAST: &[Operand] = &[
    Operand {
        out: 16,
        form: "(r ^ (t * (s * r))) as i8",
        value: |i| cut(8, i.2 ^ p(i)),
    },
    Operand {
        out: 16,
        form: "(r + (t * (s * r))) as i8",
        value: |i| cut(8, i.2 + p(i)),
    },
    Operand {
        out: 16,
        form: "(r + (t * (s + r))) as i8",
        value: |i| cut(8, i.2 + q(i)),
    },
    Operand {
        out: 16,
        form: "(if c { r } else { t * (s * r) }) as i8",
        value: |i| cut(8, if i.3 { i.2 } else { p(i) }),
    },
    Operand {
        out: 16,
        form: "((r ^ (t * (s * r))) as i8) + s",
        value: |i| cut(8, i.2 ^ p(i)) + i.1,
    },
    Operand {
        out: 8,
        form: "if ((r ^ (t * (s * r))) as i8) == 17 { 1 } else { 0 }",
        value: |i| i64::from(cut(8, i.2 ^ p(i)) == 17),
    },
    // İşaret değişen, iç içe ve genişleyen dönüşüm.
    Operand {
        out: 16,
        form: "((r ^ (t * (s * r))) as u8) as i16",
        value: |i| (i.2 ^ p(i)) & 0xff,
    },
    Operand {
        out: 16,
        form: "((r ^ (t * (s * r))) as i8) as i8",
        value: |i| cut(8, i.2 ^ p(i)),
    },
    Operand {
        out: 16,
        form: "((r ^ (t * (s * r))) as u8) as i8",
        value: |i| cut(8, i.2 ^ p(i)),
    },
    Operand {
        out: 20,
        form: "((r ^ (t * (s * r))) as i8) as i16",
        value: |i| cut(8, i.2 ^ p(i)),
    },
    // Geniş bölgede, `~`'nin üstünde ve kaydırmanın altında.
    Operand {
        out: 16,
        form: "((r ^ (t * (s * r))) as i8) | (t * (s * r))",
        value: |i| cut(8, i.2 ^ p(i)) | p(i),
    },
    Operand {
        out: 16,
        form: "(~(r ^ (t * (s * r)))) as i8",
        value: |i| cut(8, !(i.2 ^ p(i))),
    },
    Operand {
        out: 16,
        form: "(((r ^ (t * (s * r))) as i8) >> 1)",
        value: |i| cut(8, i.2 ^ p(i)) >> 1,
    },
    // Yanındaki çarpım 9 bittir, dönüşümün işleneninden (16) dar.
    Operand {
        out: 16,
        form: "((r ^ (t * (s * r))) as i8) | (t * (s + r))",
        value: |i| cut(8, i.2 ^ p(i)) | q(i),
    },
    // Hedeften geniş yazılmayan işlenen kendi genişliğinde kalır.
    Operand {
        out: 16,
        form: "((t * s) as i8) | (t * (s * r))",
        value: |i| cut(8, i.0 * i.1) | p(i),
    },
    Operand {
        out: 16,
        form: "((r | (t * s)) as i8) ^ (t * (s * r))",
        value: |i| (i.2 | cut(8, i.0 * i.1)) ^ p(i),
    },
    Operand {
        out: 16,
        form: "(((r & (t * s)) as i8) as i8) | (t * (s * r))",
        value: |i| (i.2 & cut(8, i.0 * i.1)) | p(i),
    },
    // İşlenen bir `if`; geniş çarpım onun kolundaki dönüşümün içinde.
    Operand {
        out: 16,
        form: "((if c { s * (((t * (s * r)) + r) as i8) } else { ((t * (s * r)) + r) as i8 }) as i8) | (t * (s * r))",
        value: |i| {
            let x = cut(8, p(i) + i.2);
            cut(8, if i.3 { i.1 * x } else { x }) | p(i)
        },
    },
];

/// #825: `as` hedefinin tipinde bir değer verir (type-inference.md §3.6).
/// `r ^ (t * (s * r))` i8'dir, SV onu çarpımın 16 bitinde hesaplar; dönüşüm
/// genişlikler eşit diye kesmiyordu.
#[test]
fn issue_825_a_cast_cuts_a_wide_trit_product_to_its_target() {
    // s = r = 100: 10000 = 0x2710, 100 = 0x64. 0x2774 -> 0x74 = 116;
    // 10100 = 0x2774 -> 116; 300 = 0x12c -> 44; 0x10 = 16; 116 + 100.
    simulate("cast", CAST, &[], &[116, 116, 44, 16, 216, 0]);
}
