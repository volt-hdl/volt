//~ E2005
// #422 (ADR-0183): the type checker computes this value; the SystemVerilog
// emitter cannot fold `clog2(N)` as a width yet. The reads of the emitter that would take
// the value from the type checker's table move with the fix of #422
// (v0.2.0), not before: until then this input stays an error, and this file
// locks the diagnostic and its line. When #422 is fixed, the expected output
// of this file changes on purpose (ADR-0183 lists it).

const N : u8 = 16

module M {
    in  a : bits<clog2(N)>
    //~^ ERROR the SystemVerilog emitter cannot fold the width of bits<N> yet
    out y : bits<clog2(N)>
    //~^ ERROR the SystemVerilog emitter cannot fold the width of bits<N> yet
    y = a
}
