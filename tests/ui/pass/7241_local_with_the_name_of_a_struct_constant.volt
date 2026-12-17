// #724: a port, `wire`, `reg` or `let` that has the name of a struct
// constant shadows it (name-resolution.md 6, W1002), so every read of the
// name reads the local: a comparison, an untyped `let`, an `if` arm under
// `as` and a contract compile as they do with any other name. Each of
// them got E0003 ("struct 'P' value expression") before the fix.
struct P { a : u8, b : u8 }
const X : P = P { a: 1, b: 2 }

module Port {
    in  clk  : clock
    in  X    : u16
    in  c    : u16
    out eq   : bool
    out same : u16
    out arm  : u16
    out held : u16

    requires: X != 3
    assert:   prev(X) != 3 || X != 3

    eq = X == c
    let q = X
    same = q
    arm = (if c == 0 { c } else { X }) as u16
    reg last : u16 = 0
    on clk { last <= X }
    held = last
}

module Wire {
    in  b  : u16
    in  c  : u16
    out eq : bool
    out y  : u16
    wire X : u16
    X = b
    eq = X == c
    let q = X
    y = q
}

module Reg {
    in  clk : clock
    in  b   : u16
    in  c   : u16
    out eq  : bool
    out y   : u16
    reg X : u16 = 0
    on clk { X <= b }
    eq = X == c
    let q = X
    y = q
}

module TypedLet {
    in  b  : u16
    in  c  : u16
    out eq : bool
    out y  : u16
    let X : u16 = b
    eq = X == c
    y = (if c == 0 { c } else { X }) as u16
}

module UntypedLet {
    in  b  : u16
    in  c  : u16
    out eq : bool
    out y  : u16
    let X = b
    eq = X == c
    let q = X
    y = q
}
