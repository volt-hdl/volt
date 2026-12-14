//~ E2003
// #484 (ADR-0176): the declared type of a generic const parameter is
// followed through a chain of aliases (`type V = W`, `type W = Trit`): S is
// a Trit, and a Trit is not assignable to i8 (type-inference.md sec. 5).
// The alias form was typed as an integer literal and `y = S` wrote 1.

type V = W
type W = Trit

module Level<const S : V> {
    out y : i8

    y = S
    //~^ ERROR type mismatch: expected 'i8', found 'Trit'
}

module Top {
    out y : i8

    let l = Level<1> { }
    y = l.y
}
