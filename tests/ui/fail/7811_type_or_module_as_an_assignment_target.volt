//~ E2003
// #781: the name of a type, a module, a function or a clock domain is no
// signal.
enum E { A, B }
type Byte = u8

module C {
    in  a : u8
    out b : u8
    b = a
}

fn inc(x : u8) -> u8 {
    x
}

domain D {
    clock = posedge
    reset = sync active_high
}

module M {
    in  a : u8
    out z : u8
    z = inc(a)
    E = a
    //~^ ERROR 'E' is an enum, not a signal
    Byte = a
    //~^ ERROR 'Byte' is a type, not a signal
    C.a = a
    //~^ ERROR 'C' is a module, not a signal
    inc = a
    //~^ ERROR 'inc' is a function, not a signal
    D = a
    //~^ ERROR 'D' is a clock domain, not a signal
}
