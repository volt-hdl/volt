//~ PASS
// #714: two block `let`s of one name with different struct types in one
// module both got the type of the last one: the emitter kept the struct type
// of a signal by its name, for the whole module. `p as u8` of the upper
// `let` packed the fields of T, b above a, and y was 0x59 instead of 0x95,
// with no diagnostic. A `let` is visible in its own block
// (name-resolution.md sec. 2, 4) and has its own type. Fixed by the pull
// request that closes #714.
struct S {
    a : u4
    b : u4
}

struct T {
    b : u4
    a : u4
}

module M {
    in  h : u4
    in  l : u4
    out y : u8
    out z : u8
    comb {
        let p : S = S { a: h, b: l }
        y = p as u8
    }
    comb {
        let p : T = T { a: h, b: l }
        z = p as u8
    }
}

// The field declared at the top is in the high bits (ADR-0077 Karar 3):
// S is {a, b} = {9, 5} = 0x95 and T is {b, a} = {5, 9} = 0x59.
test "each let packs its own struct" {
    let dut = M { };
    dut.h = 9;
    dut.l = 5;
    step(1);
    assert_eq(dut.y, 0x95);
    assert_eq(dut.z, 0x59);
}
