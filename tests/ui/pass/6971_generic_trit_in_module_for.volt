// #697 (ADR-0176): a generic const parameter declared `Trit` (or through
// an alias of Trit, #484) is a Trit in the body of a module-level `for` and
// of a nested one, as it is outside the loop: `S * x` is the Trit product
// i8 (type-inference.md sec. 3.3), `-S` is a Trit, `S + 1` is the Trit sum
// i3. `K + 1` (K : u8) is literal arithmetic, as before.

type W = Trit

module Taps<const N : u32, const S : Trit, const K : u8> {
    in  x  : i8
    out ps : [i8; 2]
    out ns : [Trit; 2]
    out ss : [i3; 2]
    out ks : [u8; 2]
    out qs : [i8; 2]

    for i in 0..N {
        let p = S * x
        ps[i] = p
        ns[i] = -S
        ss[i] = S + 1
        ks[i] = K + 1
    }
    for a in 0..1 {
        for b in 0..N {
            qs[a + b] = -S * x
        }
    }
}

module AliasTaps<const N : u32, const S : W> {
    in  x  : i8
    out ps : [i8; 2]

    for i in 0..N {
        ps[i] = S * x
    }
}

module GenericTritInModuleFor {
    in  x  : i8
    out p0 : i8
    out p1 : i8
    out n0 : Trit
    out n1 : Trit
    out s0 : i3
    out s1 : i3
    out k0 : u8
    out k1 : u8
    out q0 : i8
    out q1 : i8
    out a0 : i8
    out a1 : i8

    let t = Taps<2, 1, 5> { x: x }
    let u = AliasTaps<2, -1> { x: x }
    p0 = t.ps[0]
    p1 = t.ps[1]
    n0 = t.ns[0]
    n1 = t.ns[1]
    s0 = t.ss[0]
    s1 = t.ss[1]
    k0 = t.ks[0]
    k1 = t.ks[1]
    q0 = t.qs[0]
    q1 = t.qs[1]
    a0 = u.ps[0]
    a1 = u.ps[1]
}
