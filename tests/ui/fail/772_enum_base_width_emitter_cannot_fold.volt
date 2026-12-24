//~ E2005
// #772 (ADR-0074, ADR-0160): the type checker computes the declared width
// of the base type, but the SystemVerilog emitter cannot fold it and would
// write a narrower enum. One E2005 per enum at the base type, however often
// the enum is used.
const W : u32 = clog2(16)

enum Ca : bits<clog2(16)> { X = 1, Y = 2 }
//~^ ERROR enum 'Ca' declares the width 4, but the SystemVerilog emitter would write the width 2
enum Cn : uint<W> { X, Y }
//~^ ERROR enum 'Cn' declares the width 4, but the SystemVerilog emitter would write the width 1

module M {
    in  s : bool
    out a : Ca
    out b : Cn
    out c : bool

    a = if s { Ca::X } else { Ca::Y }
    b = if s { Cn::X } else { Cn::Y }
    c = a == Ca::X || b == Cn::Y
}
