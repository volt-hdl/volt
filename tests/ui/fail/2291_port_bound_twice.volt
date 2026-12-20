//~ E1003
// An instance binds each port once: `x` is bound to 1 and to `a`, and the
// source does not say which value the port takes. The bindings of an
// instance are a scope of port names, so the second binding is E1003
// (ADR-0190): keep one of the two.

module Child {
    in  x : u8
    out y : u8
    y = x
}

module T {
    in  a : u8
    out q : u8
    let c = Child { x: 1, x: a }
    q = c.y
}
