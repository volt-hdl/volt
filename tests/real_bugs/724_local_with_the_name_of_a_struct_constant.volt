//~ W1002
// #724: the struct lowering asked whether a name was a struct signal of
// the module, and when it was not, took the struct constant of the same
// name. A port, `wire`, `reg` or `let` named `X` that is not a struct was
// read as the constant `X` under `as`: `y = X as u16` was written
// `assign y = {8'd1, 8'd2};`, 258 for every input, with exit code 0; a
// comparison, an untyped `let q = X`, an `if` arm under `as` and a
// contract on the port got a wrong E0003; `Pass { a: X as u16 }` bound
// the constant. A local shadows an item of an outer scope
// (name-resolution.md 6, with W1002), so `X` in these modules is the
// local; a name is bound to its own declaration (ADR-0181, decisions 6
// and 8). Fixed by the pull request that closes #724: the struct of a
// path comes from the declaration the path names, and the constant is
// read only where no local of the module has the name.
struct P { a : u8, b : u8 }
const X : P = P { a: 1, b: 2 }

module Port {
    in  X       : u16
    in  c       : u16
    out by_cast : u16
    out by_eq   : bool
    out by_let  : u16
    out by_if   : u16

    requires: X != 3

    by_cast = X as u16
    by_eq = X == c
    let q = X
    by_let = q
    by_if = (if c == 0 { c } else { X }) as u16
}

module Pass {
    in  a : u16
    out q : u16
    q = a
}

module Bind {
    in  X : u16
    out y : u16
    let s = Pass { a: X as u16 }
    y = s.q
}

module Wire {
    in  b : u16
    out y : u16
    wire X : u16
    X = b
    y = X as u16
}

module Reg {
    in  clk : clock
    in  rst : reset
    in  b   : u16
    out y   : u16
    reg X : u16 = 0
    on clk { X <= b }
    y = X as u16
}

module TypedLet {
    in  b : u16
    out y : u16
    let X : u16 = b
    y = X as u16
}

module UntypedLet {
    in  b : u16
    out y : u16
    let X = b
    y = X as u16
}

// X = 300 (0x012C), c = 300: the cast u16 -> u16 keeps 300 (the constant
// would be {1, 2} = 1 * 256 + 2 = 258); X == c is true; q is X, 300;
// c != 0 selects X, 300.
// X = 7, c = 5: 7, false, 7, and c != 0 selects X, 7.
test "a port with the name of a struct constant is the port" {
    let dut = Port { };
    dut.X = 300;
    dut.c = 300;
    step(1);
    assert_eq(dut.by_cast, 300);
    assert_eq(dut.by_eq, true);
    assert_eq(dut.by_let, 300);
    assert_eq(dut.by_if, 300);
    dut.X = 7;
    dut.c = 5;
    step(1);
    assert_eq(dut.by_cast, 7);
    assert_eq(dut.by_eq, false);
    assert_eq(dut.by_let, 7);
    assert_eq(dut.by_if, 7);
}

// Each signal X carries b = 300, so y = X as u16 = 300 (the constant
// would give 258).
test "a port read in a binding is the port" {
    let dut = Bind { };
    dut.X = 300;
    step(1);
    assert_eq(dut.y, 300);
}

test "a wire with the name of a struct constant is the wire" {
    let dut = Wire { };
    dut.b = 300;
    step(1);
    assert_eq(dut.y, 300);
}

// The register takes b = 300 at a clock edge after reset: 300.
test "a register with the name of a struct constant is the register" {
    let dut = Reg { };
    dut.b = 300;
    step(2);
    assert_eq(dut.y, 300);
}

test "a typed let with the name of a struct constant is the let" {
    let dut = TypedLet { };
    dut.b = 300;
    step(1);
    assert_eq(dut.y, 300);
}

test "an untyped let with the name of a struct constant is the let" {
    let dut = UntypedLet { };
    dut.b = 300;
    step(1);
    assert_eq(dut.y, 300);
}
