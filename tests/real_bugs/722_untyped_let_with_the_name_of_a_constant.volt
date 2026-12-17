//~ W1002
// #722: the function inliner looked the type of an argument up in a table
// that starts with the constants of the unit; a local without a written
// type did not replace the constant of the same name. `inv(X)` read the
// type u8 of the constant for the 5-bit `let X`, so the argument was not
// widened to the parameter and `~X` was computed at 5 bits: 30 instead of
// 254, with exit code 0. A local shadows an item (name-resolution.md 6), so
// `X` in the module is the local; a `let` without a type has the type of
// its value (type-inference.md 3), and a narrower value is widened to the
// type of the parameter before the body reads it (type-inference.md 5,
// ADR-0041). An untyped struct register and an untyped struct `let` had the
// same fault. `N` is the same question in the other direction: the body of
// `outer` names the constant, but its argument took the type of the port
// `K`, so `~K` was computed at 8 bits. Fixed by the pull request that
// closes #722: a local without a written type removes the constant from the
// table, and a path that comes from a function body is never a local.
struct Wide   { a : u8 }
struct Narrow { a : u5 }

const X : u8 = 7
const R : Wide = Wide { a: 1 }
const L : Wide = Wide { a: 1 }
const K : u8 = 7

fn inv(x: u8) -> u8 { ~x }
fn inv16(x: u16) -> u16 { ~x }
fn outer(a: u16) -> u16 { inv16(K) ^ a }

module M {
    in  clk    : clock
    in  rst    : reset
    in  b      : uint<5>
    out by_let : u8
    out other  : u8
    out by_reg : u8
    out field  : u8
    let X = b ^ 1
    let t = b ^ 1
    reg R = Narrow { a: 9 }
    let L = Narrow { a: b }
    on clk { R.a <= b }
    by_let = inv(X)
    other = inv(t)
    by_reg = inv(R.a)
    field = inv(L.a)
}

module N {
    in  K : u16
    out y : u16
    y = outer(K)
}

// b = 0: X = t = 0 ^ 1 = 1, widened to u8 0000_0001, inverted 1111_1110 =
// 254 (at 5 bits 1_1110 = 30). R and L hold 0, inverted 1111_1111 = 255
// (at 5 bits 31).
test "the name of a local does not change its type" {
    let dut = M { };
    dut.b = 0;
    step(5);
    assert_eq(dut.other, 254);
    assert_eq(dut.by_let, 254);
    assert_eq(dut.by_reg, 255);
    assert_eq(dut.field, 255);
}

// The constant 7 at 16 bits is 0000_0000_0000_0111, inverted 0xFFF8 =
// 65528 (at 8 bits 0x00F8 = 248); the port is 0.
test "a constant in a function body keeps its own type" {
    let dut = N { };
    dut.K = 0;
    step(1);
    assert_eq(dut.y, 65528);
}
