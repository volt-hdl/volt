//~ E0003
// #600 (ADR-0160, ADR-0083): a field of a struct const and an element of a
// const array are written with their value, as a scalar const is. A value
// that the type checker computes but the SystemVerilog emitter cannot fold
// yet (`as`, `~`, `clog2`), also inside an `if` or a `match`, is E0003
// where the value is written, instead of the expression at the width of
// the place that uses it.
struct P {
    a : u8
}

const K : u8 = 5
const QC : P = P { a: 200 as u8 }
const QN : P = P { a: ~K }
const QL : P = P { a: clog2(16) }
const QW : P = P { a: 3 as u8 }
//~^ ERROR constant 'QW.a' whose value the SystemVerilog emitter cannot fold
const T : [u8; 2] = [7 as u8, 1]
//~^ ERROR constant 'T[0]' whose value the SystemVerilog emitter cannot fold
const TR : [u8; 2] = [7 as u8; 2]
//~^ ERROR constant 'TR[0]' whose value the SystemVerilog emitter cannot fold
const QF : P = P { a: if ~K == 250 { 1 } else { 2 } }
const QX : P = P { a: match ~K == 250 { true => 1, _ => 2 } }
const QI : P = if K > 1 { P { a: 9 as u8 } } else { P { a: 0 } }
//~^ ERROR constant 'QI.a' whose value the SystemVerilog emitter cannot fold
const TI : [u8; 2] = if K > 1 { [9 as u8, 1] } else { [0, 0] }
//~^ ERROR constant 'TI[0]' whose value the SystemVerilog emitter cannot fold

module Fields {
    out x : u8
    out y : u16
    out z : u8
    out w : u8
    out v : u8
    out u : u8

    x = QC.a
    //~^ ERROR constant 'QC.a' whose value the SystemVerilog emitter cannot fold
    y = QN.a
    //~^ ERROR constant 'QN.a' whose value the SystemVerilog emitter cannot fold
    z = QL.a
    //~^ ERROR constant 'QL.a' whose value the SystemVerilog emitter cannot fold
    w = QF.a
    //~^ ERROR constant 'QF.a' whose value the SystemVerilog emitter cannot fold
    v = QI.a
    u = QX.a
    //~^ ERROR constant 'QX.a' whose value the SystemVerilog emitter cannot fold
}

module Whole {
    in  clk : clock
    out p   : P
    out y   : u8

    reg r : [u8; 2] = T
    reg rr : [u8; 2] = TR
    reg ri : [u8; 2] = TI
    on clk {
        r <= r
        rr <= rr
        ri <= ri
    }
    p = QW
    y = r[1] + rr[1] + ri[1]
}
