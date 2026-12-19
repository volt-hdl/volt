//~ E2005
// #422 (ADR-0183): the type checker computes this value; the SystemVerilog
// emitter cannot fold `clog2(N)` as an array length yet. The reads of the emitter that would take
// the value from the type checker's table move with the fix of #422
// (v0.2.0), not before: until then this input stays an error, and this file
// locks the diagnostic and its line. When #422 is fixed, the expected output
// of this file changes on purpose (ADR-0183 lists it).

const N : u8 = 16

module M {
    in  clk : clock
    in  a : u8
    out y : u8
    reg m : [u8; clog2(N)] = [0; clog2(N)]
    //~^ ERROR the SystemVerilog emitter cannot fold the length of [T; N] yet
    //~^^ ERROR cannot determine the width of the literal '0'
    on clk { m[0] <= a }
    y = m[0]
}
