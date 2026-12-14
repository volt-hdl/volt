//~ E2003
// #697 with #484 (ADR-0176): a parameter whose type is an alias of Trit is
// a Trit in the body of a module-level `for`; a Trit is not assignable to
// i8 (type-inference.md sec. 5). Inside the loop `ys[i] = S` wrote 1.

type W = Trit

module Level<const N : u32, const S : W> {
    out ys : [i8; 1]

    for i in 0..N {
        ys[i] = S
        //~^ ERROR type mismatch: expected 'i8', found 'Trit'
    }
}

module Top {
    out y : i8

    let l = Level<1, 1> { }
    y = l.ys[0]
}
