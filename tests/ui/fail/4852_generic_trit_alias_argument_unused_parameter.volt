//~ E2011
// #485 with #484 (ADR-0176): the same check for a parameter whose type is
// an alias of Trit and for a negative argument; -2 is outside {-1, 0, +1}.

type W = Trit

module Idle<const S : W> {
    in  x : u8
    out y : u8

    y = x
}

module Top {
    in  x : u8
    out y : u8

    let i = Idle<-2> { x: x }
    //~^ ERROR Trit literal must be {-1, 0, +1}
    y = i.y
}
