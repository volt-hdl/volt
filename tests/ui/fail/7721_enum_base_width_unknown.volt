//~ E2021
//~ E2023
// #772 (ADR-0160): a base type whose width the type checker does not know
// gets the code of a port of the same type, and no E2005 after it.
enum D : bits<1 / 0> { X = 1, Y = 2 }
//~^ ERROR division by zero
enum T : bits<true> { X = 0, Y = 1 }
//~^ ERROR expected a constant expression

module M {
    in  s : bool
    out a : D
    out b : T

    a = if s { D::X } else { D::Y }
    b = if s { T::X } else { T::Y }
}
