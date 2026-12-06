// #595: a constant folds to a literal in SystemVerilog, and the cast of a
// constant name used to select bits of that literal (`(-8'sd1)[2:0]`,
// `{{8{(-8'sd1)[7]}}, (-8'sd1)}`), which SystemVerilog does not allow.
// Every position below wrote such a select; each now compiles to valid
// SystemVerilog: an index, the start of a part-select, a shift amount, an
// assignment, a widening to a signed and to an unsigned type, a
// comparison, an arithmetic operand, a reset value, a port binding, and a
// function argument both as a wire and substituted in a block. Values:
// K as u3 = 7, P as u3 = 2, U as u3 = 1 (W2010 says it cuts),
// K as i16 = -1, K as u16 = 65535. The width of a part-select and a range
// bound written with `as` (`x[0 +: P as u2]`, `x[K as u3 : 4]`) also
// compile, but the emitter does not know their width (the width shadow
// test reports it), so they are checked in
// crates/volt-driver/tests/const_cast_select_sim_tests.rs instead.
const K : i8 = -1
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

module ConstCastSelect {
    in  clk    : clock
    in  x      : u8
    in  d      : u3
    out idx    : bool
    out start  : bits<2>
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
