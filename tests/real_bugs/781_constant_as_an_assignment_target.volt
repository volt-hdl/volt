//~ E2003
// #781: `c_b = d` assigns to a constant. An assignment drives a signal: a
// wire, a register, an output port (type-inference.md sec. 11); a constant
// is none of them. 0.1.25 gave no diagnostic and wrote `assign c_b = d;`.
// The wire of the output c.b has the name c_b in the generated
// SystemVerilog, so that wire had two drivers, the instance and the input
// d. C drives b with a constant, and Verilator (--lint-only -Wall) gave no
// warning. Fixed by the pull request that closes #781.
const c_b : u8 = 0

module C {
    in  a : u8
    out b : u8
    out e : u8
    b = 7
    e = a
}

module M {
    in  a : u8
    in  d : u8
    out z : u8
    out y : u8
    let c = C { a: a }
    c_b = d
    z = c.b
    y = c.e
}
