//~ E0003
// #422 (ADR-0183): the type checker computes this value; the SystemVerilog
// emitter cannot fold a constant whose value is `~K` yet. The reads of the emitter that would take
// the value from the type checker's table move with the fix of #422
// (v0.2.0), not before: until then this input stays an error, and this file
// locks the diagnostic and its line. When #422 is fixed, the expected output
// of this file changes on purpose (ADR-0183 lists it).

const K : u8 = 5
const W : u8 = ~K

module M {
    in  a : u8
    out y : u8
    y = a + W
    //~^ ERROR not supported yet: constant 'W' whose value the SystemVerilog emitter cannot fold
}
