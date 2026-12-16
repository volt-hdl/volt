//~ PASS
// #154: the field of a block struct `let` became the SystemVerilog name
// `p_x`, and a read of the port `p_x` in the same block took the field: y
// was 201 for p_x = 5, with no diagnostic. The same held for a wire, a
// register, another `let`, a loop variable and a const of that name. A name
// is resolved to its declaration in the scope chain (name-resolution.md
// sec. 2, 3.1); the local whose SystemVerilog name clashes gets a suffix
// (sv-mapping.md sec. 19). Fixed by the pull request that closes #154.
struct S {
    x : u8
}

module M {
    in  p_x : u8
    in  s   : u8
    out y   : u8
    out z   : u8
    comb {
        let p : S = S { x: s }
        y = p_x
        z = p.x
    }
}

// y is the port, z the field.
test "the port and the field keep their names" {
    let dut = M { };
    dut.p_x = 5;
    dut.s = 201;
    step(1);
    assert_eq(dut.y, 5);
    assert_eq(dut.z, 201);
}
