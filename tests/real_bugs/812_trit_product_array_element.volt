//~ PASS
// #812: `g = [t * (s + s), s]` was written `{s, <9 bits>}`: the product has
// the 9 bits of `s + s` (ADR-0145), an element of `[i8; 2]` has 8, and in a
// concatenation the extra bit moved the elements after it: g[1] was 200 for
// t = 1, s = 100. An element is a value written to the element type
// (type-inference.md 4): it keeps the lower 8 bits and element 1 is `s`.
// Fixed in #811.
module M {
    in  t : Trit
    in  s : i8
    out g : [i8; 2]
    g = [t * (s + s), s]
}

module Top {
    in  t : Trit
    in  s : i8
    out lo : i8
    out hi : i8
    let m = M { t: t, s: s }
    lo = m.g[0]
    hi = m.g[1]
}

test "the wide element does not move its neighbour" {
    let dut = Top { };
    dut.t = 1;
    dut.s = 100;
    step(1);
    // 100 + 100 = 200; element 1 is s.
    assert_eq(dut.lo, 200);
    assert_eq(dut.hi, 100);
    // -1 has the Trit code 3: -200 + 256 = 56.
    dut.t = 3;
    step(1);
    assert_eq(dut.lo, 56);
    assert_eq(dut.hi, 100);
}
