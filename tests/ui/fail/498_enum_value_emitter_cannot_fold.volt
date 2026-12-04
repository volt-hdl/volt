//~ E0003
// #498 (ADR-0160, ADR-0083): a variant value that the type checker
// computes but the SystemVerilog emitter cannot fold yet (`as`, `clog2`,
// `~`) is E0003 at the value, once per enum however often the enum is
// used, instead of exit code 0 and undeclared localparams.
const K : u8 = 2

enum Ca : u8 { A = 5 as u8, B = 9 }
//~^ ERROR enum variant 'Ca::A' whose value the SystemVerilog emitter cannot fold
enum Cl : u8 { A = clog2(32), B = 9 }
//~^ ERROR enum variant 'Cl::A' whose value the SystemVerilog emitter cannot fold
enum Nt : u8 { A = ~K & 7, B = 9 }
//~^ ERROR enum variant 'Nt::A' whose value the SystemVerilog emitter cannot fold

module M {
    in  s : bool
    out a : Ca
    out b : Cl
    out c : Nt
    out d : bool

    a = if s { Ca::A } else { Ca::B }
    b = if s { Cl::A } else { Cl::B }
    c = if s { Nt::A } else { Nt::B }
    d = a == Ca::A || b == Cl::B || c != Nt::A
}
