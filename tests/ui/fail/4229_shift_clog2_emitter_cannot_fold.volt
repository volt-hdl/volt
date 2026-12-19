//~ E0003
// #422 (ADR-0183): the type checker computes this value; the SystemVerilog
// emitter cannot fold `clog2(16)` as a shift amount yet. The reads of the emitter that would take
// the value from the type checker's table move with the fix of #422
// (v0.2.0), not before: until then this input stays an error, and this file
// locks the diagnostic and its line. When #422 is fixed, the expected output
// of this file changes on purpose (ADR-0183 lists it).

module M {
    in  a : u8
    out y : u8
    y = a >> clog2(16)
    //~^ ERROR not supported yet: function calls inside expressions
}
