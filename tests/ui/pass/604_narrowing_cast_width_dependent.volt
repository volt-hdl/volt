// #604: an operation whose value depends on the width it runs at (`~`, an
// unsigned `-`, `<<`) over a narrowing size cast. The emitter writes a
// range select of a constant (`2'((8'hA5) >> 6)`), the `as` of a constant
// name (`3'(8'd250)`) and a select or `as` of a composite value
// (`4'(9'(x) + 9'(y))`) as a size cast that narrows. Yosys 0.66 takes the
// width of such a cast's operand into its context, so the operation ran
// wider than IEEE 1800 says: Yosys read `b[~K[7:6]]` out of range ("Range
// select out of bounds") and folded the comparisons below to a wrong
// value, while Verilator read them right. Each such operation is now cut
// to its own width with a second size cast (`2'(~(2'((8'hA5) >> 6)))`).
// The values (K = 0xA5 = 1010_0101: K[7:6] = 10, ~K[7:6] = 01; U = 250 =
// 1111_1010: U as u3 = 010 = 2, ~(U as u3) = 101 = 5) are checked in
// Verilator and in sby by crates/volt-driver/tests/narrowing_cast_yosys_tests.rs.
// The assignment, the port binding and the reset value were right in
// Yosys already (the assignment cuts to the target's width); they stay
// here as the same forms in the positions the emitter writes differently.
const K : u8 = 0xA5
const U : u8 = 250

module NotChild {
    in  a : bits<2>
    out o : bits<2>
    o = a
}

module NarrowingCastWidthDependent {
    in  clk  : clock
    in  c    : bool
    in  b    : u4
    in  x    : u8
    in  y    : u8
    out r_cmp     : bool
    out r_not     : bool
    out r_start   : bits<2>
    out r_amount  : u8
    out r_cut     : bool
    out r_shr     : bool
    out r_arith   : bool
    out r_widen   : bool
    out r_arms    : bool
    out r_nested  : bool
    out r_signed  : bool
    out r_value   : bool
    out r_sub     : bool
    out r_shl     : bool
    out r_val_shl : bool
    out r_val_sub : bool
    out r_as_sub  : bool
    out r_assign  : bits<2>
    out r_port    : bits<2>
    out r_held    : bits<2>
    out r_b       : u4

    reg h : bits<2> = ~K[7:6]

    on clk {
        h <= h
    }

    r_cmp     = ~K[7:6] == (1 as bits<2>)
    r_not     = b[~K[7:6]]
    r_start   = x[~K[7:6] +: 2]
    r_amount  = x >> (~K[7:6] as u2)
    r_cut     = ~(U as u3) == (5 as u3)                          // W2010
    r_shr     = (~K[7:6]) >> 1 == (0 as bits<2>)
    r_arith   = ~(U as u3) + (0 as u3) == 5                      // W2010
    r_widen   = ((~K[7:6]) as u2) as u8 == 1
    r_arms    = (if c { ~K[7:6] } else { K[7:6] }) == (if c { 1 as bits<2> } else { 2 as bits<2> })
    r_nested  = ~(~K[7:6]) == (2 as bits<2>)
    r_signed  = ~(K[7:6] as i2) == (1 as i2)
    r_value   = (~(x + y)[3:0] == (12 as bits<4>)) == ((x + y)[3:0] == (3 as bits<4>))
    r_sub     = (U as u3) - (3 as u3) == 15                      // W2010
    r_shl     = K[7:6] << 1 == (0 as bits<2>)
    r_val_shl = ((x + y)[3:0] << 2 == (0 as bits<4>)) == ((x + y)[1:0] == (0 as bits<2>))
    r_val_sub = (((x + y)[3:0] as u4) - (15 as u4) == 17) == ((x + y)[3:0] == (0 as bits<4>))
    r_as_sub  = (((x + y) as u4) - (15 as u4) == 17) == ((x + y)[3:0] == (0 as bits<4>))  // W2010
    r_assign  = ~K[7:6]
    let child = NotChild { a: ~K[7:6] }
    r_port    = child.o
    r_held    = h
    r_b       = b
}
