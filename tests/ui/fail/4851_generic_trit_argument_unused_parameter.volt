//~ E2011
// #485 (ADR-0176): a Trit is -1, 0 or +1 (ADR-0003), and the argument of
// a generic `const S : Trit` must be in that set also when the module does
// not use S (type-inference.md sec. 3.2: an argument outside the set gets
// E2011, as a literal in a Trit context does). The value was checked where
// S was used, so `Idle<2>` was accepted.

module Idle<const S : Trit> {
    in  x : u8
    out y : u8

    y = x
}

module Top {
    in  x : u8
    out y : u8

    let i = Idle<2> { x: x }
    //~^ ERROR Trit literal must be {-1, 0, +1}
    y = i.y
}
