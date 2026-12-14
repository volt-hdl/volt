// #484 (ADR-0176): a generic const parameter whose declared type is an
// alias of Trit (`type W = Trit`, or a chain `type V = W`) is a Trit, as
// `const S : Trit` is (ADR-0148): `S * x` is a Trit product (i8,
// type-inference.md sec. 3.3), `-S` is a Trit, `-(S * x)` is i9 (sec. 3.4),
// S compares with a Trit literal and is the subject of a match. The second
// parameter of `Pair` shows that the type of each parameter is its own.
// `Idle` does not read S: its argument is still in the value set of Trit
// (#485).

type V = W
type W = Trit

fn negt(t : Trit) -> Trit {
    let n = -t
    n
}

module Scaled<const S : W> {
    in  x : i8
    in  c : bool
    out y : i8
    out z : Trit
    out m : i9
    out v : i8
    out w : Trit
    out k : u4
    out e : bool

    let p = S * x
    y = p
    let n = -S
    z = n
    let q = -(S * x)
    m = q
    let r = negt(S) * x
    v = r
    let s = if c { S } else { -S }
    w = s
    k = match S { 1 => 4, 0 => 5, _ => 6 }
    e = S == 1
}

module Chained<const S : V> {
    in  x : i8
    out y : i8

    let p = -S * x
    y = p
}

module Pair<const K : u8, const S : W> {
    in  x : i8
    out y : i8
    out n : u8

    y = S * x
    n = K
}

module Idle<const S : W> {
    in  x : i8
    out y : i8

    y = x
}

module GenericTritAlias {
    in  x  : i8
    in  c  : bool
    out py : i8
    out pz : Trit
    out pm : i9
    out pv : i8
    out pw : Trit
    out pk : u4
    out pe : bool
    out ny : i8
    out zy : i8
    out cy : i8
    out qy : i8
    out qn : u8
    out iy : i8

    let si = Idle<-1> { x: x }
    iy = si.y
    let sp = Scaled<1> { x: x, c: c }
    let sn = Scaled<-1> { x: x, c: c }
    let sz = Scaled<0> { x: x, c: c }
    let sh = Chained<-1> { x: x }
    let sq = Pair<7, 1> { x: x }
    py = sp.y
    pz = sp.z
    pm = sp.m
    pv = sp.v
    pw = sp.w
    pk = sp.k
    pe = sp.e
    ny = sn.y
    zy = sz.y
    cy = sh.y
    qy = sq.y
    qn = sq.n
}
