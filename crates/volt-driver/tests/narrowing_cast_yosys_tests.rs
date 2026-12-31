//! #604: an operation whose value depends on the width it runs at (`~`, an
//! unsigned `-`, `<<`), over a size cast that narrows, gives the same value
//! in Yosys (`volt verify`, synthesis) as in Verilator (`volt test`).
//!
//! The emitter writes a range select of a constant (`2'((8'hA5) >> 6)`),
//! the `as` of a constant name (`3'(8'd250)`, #595) and a select or `as` of
//! a composite value (`4'(9'(x) + 9'(y))`) as a size cast that narrows.
//! IEEE 1800 gives the cast its own width; Yosys 0.66 takes the width of
//! the cast's operand into the context too, so `~(2'((8'hA5) >> 6))` ran at
//! 8 bits there: `volt verify` reported E5001 for a contract that holds and
//! verified one that does not, with no diagnostic. Verilator was right.
//!
//! Every expected value is computed by hand from the specification
//! (type-inference §3.3: `a - b` of two uN is u(N+1), `a * b` is u(2N);
//! §3.4: `~x` keeps x's type, `-x` of iN is i(N+1); §3.5: a range select of
//! a uN is bits<M>; §3.6: `as uN` keeps the low N bits), with the reasoning
//! next to each form; never taken from the compiler or a simulator. The
//! text of the generated SystemVerilog is not compared.
//!
//! The sby tests skip without SymbiYosys and the simulation test without
//! Verilator; the tool job requires both (`VOLT_REQUIRE_TOOLS`, ADR-0079).

mod tools;

use std::path::{Path, PathBuf};
use std::process::Command;

use tools::Tool;

fn volt() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_volt"));
    cmd.env("VOLT_TOOL_BACKEND", "local").env("NO_COLOR", "1");
    cmd
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-narrowcast-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    dir
}

/// `volt verify` (bmc) on `top.volt` in `dir`; (exit code, stderr). A
/// contract of these designs is broken at cycle 2 at the earliest (on
/// 0.1.13 every form below verified at depth 2 and failed at depth 3, at
/// cycle 2): depth 4 leaves a margin.
fn verify(sby: &Path, dir: &Path) -> (Option<i32>, String) {
    let out = volt()
        .args([
            "--lang",
            "en",
            "verify",
            "--depth",
            "4",
            "-j",
            "1",
            "--target-dir",
        ])
        .arg(dir.join("build"))
        .arg(dir.join("top.volt"))
        .env("VOLT_SBY", sby)
        .output()
        .expect("volt çalışmalı");
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    // CI günlüğünde sby'nin koştuğu görünsün (atlanan test de "ok" yazar).
    eprintln!("--- volt verify ({})\n{err}", dir.display());
    (out.status.code(), err)
}

/// K = 0xA5 = 1010_0101: K[7:6] = 10, ~K[7:6] = 01 = 1, K[1:0] = 01.
/// U = 250 = 1111_1010: U as u3 = 010 = 2, ~(U as u3) = 101 = 5.
const CONSTS: &str = "const K : u8 = 0xA5\nconst U : u8 = 250\n";

/// Each form is a `bool` that is true for every input. The ones marked
/// "Yosys 0.66 wrong" were folded to another value by Yosys before the fix
/// (measured on 0.1.13 with `volt verify` and `sat -prove`); the others were
/// right there and stay as a guard of the same positions.
const FORMS: [(&str, &str); 25] = [
    // ~K[7:6] = 01 (Yosys 0.66 wrong: ~ at 8 bits).
    ("cmp", "~K[7:6] == (1 as bits<2>)"),
    // The index is ~K[7:6] = 1: bit 1 of b (Yosys 0.66 wrong: index 253, x).
    ("index", "b[~K[7:6]] == b[1]"),
    // Start 1, width 2: x[2:1] (Yosys 0.66 wrong).
    ("start", "x[~K[7:6] +: 2] == x[2:1]"),
    // Shift amount 1 (Yosys 0.66 wrong: amount 253).
    ("amount", "x >> (~K[7:6] as u2) == x >> 1"),
    // ~(U as u3) = ~010 = 101 = 5 (Yosys 0.66 wrong).
    ("cut", "~(U as u3) == (5 as u3)"),
    // 01 >> 1 = 00 (Yosys 0.66 wrong: 8'hFD >> 1).
    ("shr", "(~K[7:6]) >> 1 == (0 as bits<2>)"),
    // u3 + u3 is u4: 5 + 0 = 5 (Yosys 0.66 wrong).
    ("arith", "~(U as u3) + (0 as u3) == 5"),
    // bits<2> 01 as u2 = 1, as u8 = 1 (Yosys 0.66 wrong).
    ("widen", "((~K[7:6]) as u2) as u8 == 1"),
    // c: ~K[7:6] = 1; !c: K[7:6] = 2 (Yosys 0.66 wrong).
    (
        "arms",
        "(if c { ~K[7:6] } else { K[7:6] }) == (if c { 1 as bits<2> } else { 2 as bits<2> })",
    ),
    // v = (x + y)[3:0]: ~v = 1100 exactly when v = 0011 (Yosys 0.66 wrong).
    (
        "value_not",
        "(~(x + y)[3:0] == (12 as bits<4>)) == ((x + y)[3:0] == (3 as bits<4>))",
    ),
    // u3 - u3 is u4: 2 - 3 = -1, 16 - 1 = 15 (Yosys 0.66 wrong: 8 bits).
    ("sub", "(U as u3) - (3 as u3) == 15"),
    // bits<2> 10 << 1 = 00 (Yosys 0.66 wrong: the shifted-out bit stayed).
    ("shl", "K[7:6] << 1 == (0 as bits<2>)"),
    // v << 2 in bits<4> is 0 exactly when v[1:0] = 0 (Yosys 0.66 wrong).
    (
        "value_shl",
        "((x + y)[3:0] << 2 == (0 as bits<4>)) == ((x + y)[1:0] == (0 as bits<2>))",
    ),
    // u4 - u4 is u5: v - 15 = 17 (32 - 15) exactly when v = 0; for v in
    // 1..15 it is 18..31 or 0 (Yosys 0.66 wrong).
    (
        "value_sub",
        "(((x + y)[3:0] as u4) - (15 as u4) == 17) == ((x + y)[3:0] == (0 as bits<4>))",
    ),
    // The same through `as u4` of the sum (u9), which keeps its low 4 bits.
    (
        "as_sub",
        "(((x + y) as u4) - (15 as u4) == 17) == ((x + y)[3:0] == (0 as bits<4>))",
    ),
    // Twice inverted: 10 (right in Yosys 0.66: the two errors cancel).
    ("nested", "~(~K[7:6]) == (2 as bits<2>)"),
    // i2 10 = -2, ~(-2) = 1 (right in Yosys 0.66: a signed value widens
    // by its sign, which `~` keeps).
    ("signed_not", "~(K[7:6] as i2) == (1 as i2)"),
    // K as i3 = 101 = -3, -(-3) = 3 in i4 (right in Yosys 0.66).
    ("neg", "-(K as i3) == 3"),
    // u3 * u3 is u6: 2 * 3 = 6 (right in Yosys 0.66: the product fits).
    ("mul", "(U as u3) * (3 as u3) == 6"),
    // v[0] is a bool; ! of it (right in Yosys 0.66).
    ("not", "!(x + y)[0] == ((x + y)[0] == false)"),
    // The narrowing cast on the other side of `==`: ~b is b ^ 1111 (four
    // bits; `^` gives the same low bits at any width). Yosys 0.66 ran ~b
    // at the 9 bits of the sum.
    (
        "beside_not",
        "(~b == ((x + y) as u4)) == ((b ^ (15 as u4)) == ((x + y) as u4))",
    ),
    // u4 - u4 is u5: (b - 1) mod 32 == v exactly when (v + 1) mod 32 == b
    // (b is 0..15). Yosys 0.66 ran b - 1 at 9 bits (0 - 1 = 511).
    (
        "beside_sub",
        "((b - (1 as u4)) == ((x + y) as u5)) == ((((x + y) as u5) + (1 as u5)) as u5 == (b as u5))",
    ),
    // Two arms, one a narrowing cast: c gives ~b == 15, that is b == 0;
    // !c gives v == 15.
    (
        "beside_arms",
        "((if c { ~b } else { (x + y) as u4 }) == (15 as u4)) == (if c { b == (0 as u4) } else { (x + y)[3:0] == (15 as bits<4>) })",
    ),
    // The same through `match`.
    (
        "beside_match",
        "((match c { true => ~b, _ => (x + y) as u4 }) == (15 as u4)) == (if c { b == (0 as u4) } else { (x + y)[3:0] == (15 as bits<4>) })",
    ),
    // ~b inside a bitwise operation beside the narrowing cast: ~b | 5 has
    // the low four bits of (b ^ 1111) | 0101 at any width, but Yosys 0.66
    // ran ~b at the 9 bits of the sum, so its high bits were 1 and the left
    // comparison was false for every input.
    (
        "beside_or",
        "((~b | (5 as u4)) == ((x + y) as u4)) == (((b ^ (15 as u4)) | (5 as u4)) == ((x + y) as u4))",
    ),
];

/// The forms as outputs of one module; `contracts` adds an invariant per
/// form. Every input is read by some form.
fn design(contracts: bool) -> String {
    let mut src = format!(
        "{CONSTS}\nmodule Forms {{\n    in  _clk : clock\n    in  c    : bool\n    \
         in  b    : u4\n    in  x    : u8\n    in  y    : u8\n    out b_all : u4\n"
    );
    for (name, _) in FORMS {
        src.push_str(&format!("    out ok_{name} : bool\n"));
    }
    src.push_str("\n    b_all = b\n");
    for (name, form) in FORMS {
        src.push_str(&format!("    ok_{name} = {form}\n"));
    }
    if contracts {
        src.push('\n');
        for (name, _) in FORMS {
            src.push_str(&format!("    invariant: ok_{name}\n"));
        }
    }
    src.push_str("}\n");
    src
}

#[test]
fn every_form_holds_in_yosys() {
    let Some(sby) = tools::require(Tool::Sby) else {
        return;
    };
    let dir = temp_dir("forms");
    std::fs::write(dir.join("top.volt"), design(true)).expect("kaynak yazılmalı");
    let (code, err) = verify(&sby, &dir);
    // Every invariant holds (bmc exit 0); before the fix the solver broke
    // an invariant Yosys folded wrong (E5001, exit 6).
    assert_eq!(code, Some(0), "{err}");
    assert!(
        err.contains(&format!("{} properties verified", FORMS.len())),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_contract_that_does_not_hold_is_e5001() {
    // The issue's form, negated: false for every input, so the invariant is
    // E5001 (exit 6). Before the fix Yosys folded `~K[7:6] == 1` to 0 and
    // `volt verify` reported the negation verified (exit 0).
    let Some(sby) = tools::require(Tool::Sby) else {
        return;
    };
    let dir = temp_dir("negated");
    let src = format!(
        "{CONSTS}\nmodule Negated {{\n    in  _clk : clock\n    out z    : bool\n\n    \
         z = ~K[7:6] == (1 as bits<2>)\n\n    invariant: !z\n}}\n"
    );
    std::fs::write(dir.join("top.volt"), src).expect("kaynak yazılmalı");
    let (code, err) = verify(&sby, &dir);
    assert_eq!(code, Some(6), "{err}");
    assert!(
        err.contains("E5001") && err.contains("Negated.inv_0"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn real_bug_604_verifies() {
    let Some(sby) = tools::require(Tool::Sby) else {
        return;
    };
    let dir = temp_dir("realbug");
    std::fs::copy(
        repo().join("tests/real_bugs/604_const_range_select_bit_not.volt"),
        dir.join("top.volt"),
    )
    .expect("kopya");
    let (code, err) = verify(&sby, &dir);
    assert_eq!(code, Some(0), "{err}");
    assert!(err.contains("2 properties verified"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The same forms in Verilator: every one is true for each input below,
/// before and after the fix (the second size cast cuts nothing in IEEE
/// 1800). The inputs make the composite forms take both sides: x + y =
/// 0x92 (v = 0010), 0x03 (v = 0011, ~v = 1100), 0x100 (v = 0000, v - 15 =
/// 17), 0x1FE (v = 1110); c both ways; b with bit 1 set and clear.
#[test]
fn every_form_holds_in_verilator() {
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("sim");
    let mut src = design(false);
    let inputs: [(bool, u8, u8, u8); 4] = [
        (true, 0x2, 0x5B, 0x37),
        (false, 0xD, 0x01, 0x02),
        (true, 0x6, 0x80, 0x80),
        (false, 0x9, 0xFF, 0xFF),
    ];
    for (i, (c, b, x, y)) in inputs.iter().enumerate() {
        src.push_str(&format!(
            "\ntest \"forms {i}\" {{\n    let dut = Forms {{ }};\n    dut.c = {c};\n    \
             dut.b = {b};\n    dut.x = {x};\n    dut.y = {y};\n    step(1);\n"
        ));
        for (name, _) in FORMS {
            src.push_str(&format!("    assert_true(dut.ok_{name});\n"));
        }
        src.push_str("}\n");
    }
    std::fs::write(dir.join("case.volt"), src).expect("yaz");
    let out = volt()
        .env("VOLT_LANG", "en")
        .current_dir(&dir)
        .args(["test", "case.volt", "--target-dir", "build"])
        .output()
        .expect("volt test");
    let text = format!(
        "{}\n--- stderr\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    eprintln!("--- volt test (narrowing_cast_yosys_tests)\n{text}");
    assert!(out.status.success(), "{text}");
    assert!(
        text.contains(&format!("{} passed; 0 failed", inputs.len())),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// #825: an `as` whose operand SystemVerilog computes wider than its type
/// (a Trit product, ADR-0145) is a size cast that narrows, too. `n`, `d`,
/// `m` and `g` hold each side in a `let` of the declared type, where nothing
/// is beside a cast; `x ^ (t * (s * r))` is an i4 (type-inference 3.3) and is
/// computed at 8 bits. Without the cut of the operation beside the cast,
/// Yosys 0.66 breaks invariants 0 to 4.
const PRODUCT: &str = "module Product {
    in  _clk : clock
    in  t : Trit
    in  s : i4
    in  r : i4
    in  q : i4
    in  a : u4
    in  c : bool
    out o : bool
    out ok0 : bool
    out ok1 : bool
    out ok2 : bool
    out ok3 : bool
    out ok4 : bool
    out ok5 : bool
    out ok6 : bool

    let g : i4 = q ^ (t * (s * r))
    let u : u4 = g as u4
    let n : u4 = ~a
    let d : u5 = u - a
    let m : i5 = t * (s + r)
    o = c
    ok0 = (((q ^ (t * (s * r))) as u4) ^ (~a)) >> 1 == (u ^ n) >> 1
    ok1 = (((q ^ (t * (s * r))) as u4) - a) >> 1 == d >> 1
    ok2 = ((if c { ~a } else { (q ^ (t * (s * r))) as u4 }) == (15 as u4)) == (if c { a == (0 as u4) } else { g == -1 })
    ok3 = ((match c { true => ~a, _ => (q ^ (t * (s * r))) as u4 }) == (15 as u4)) == (if c { a == (0 as u4) } else { g == -1 })
    ok4 = ((~a) == ((q ^ (t * (s * r))) as u4)) == (n == u)
    ok5 = ((((q ^ (t * (s * r))) as i4) | (t * (s + r))) as i8) == (((g as i5) | m) as i8)
    ok6 = ((q ^ (t * (s * r))) as i4) == g

    invariant: ok0
    invariant: ok1
    invariant: ok2
    invariant: ok3
    invariant: ok4
    invariant: ok5
    invariant: ok6
}
";

#[test]
fn issue_825_a_cast_that_cuts_a_trit_product_holds_in_yosys() {
    let Some(sby) = tools::require(Tool::Sby) else {
        return;
    };
    let dir = temp_dir("product");
    std::fs::write(dir.join("top.volt"), PRODUCT).expect("kaynak yazılmalı");
    let (code, err) = verify(&sby, &dir);
    assert_eq!(code, Some(0), "{err}");
    assert!(err.contains("7 properties verified"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}
