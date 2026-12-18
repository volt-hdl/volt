//~ E1009
// #719: an inout or opendrain port of an instance is the net bound to it in
// the instance literal; there is no `<instance>_<port>` wire to read
// (ADR-0051, sv-mapping 17). Reading it through the instance is E1009, as
// for an input port (#218). 0.1.21 wrote `s_q`, a name that the generated
// SystemVerilog does not declare.

module Bi {
    inout     q  : u8
    opendrain od : bool
    out       y  : u8
    out       z  : bool
    y = q
    z = od
}

module Top {
    inout     pad  : u8
    opendrain line : bool
    out       p    : u8
    out       w    : bool
    out       good : u8

    let s = Bi { q: pad, od: line }

    p = s.q
    //~^ ERROR inout port 'q' of 'Bi' cannot be read via field access
    w = s.od
    good = s.y
}
