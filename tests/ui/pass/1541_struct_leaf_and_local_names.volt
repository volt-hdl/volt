// #154, #714: a struct value becomes one SystemVerilog signal per field
// (ADR-0077 Karar 5: `p` with the field `x` is `p_x`). That name is the
// compiler's, not the source's: a source `p_x` means its own declaration and
// `p.x` means the field of the `p` in scope, with the type of that `p`
// (name-resolution.md sec. 2, 3.1, 4). Each output below reads both sides of
// one such pair. The values are computed by hand for a = 5, s = 201,
// p_x = 9; before the fix every group read the wrong one of the two.
struct Byte {
    x : u8
}

struct Nested {
    i : Byte
}

struct Pair {
    a : u8
    b : u8
}

struct Flagged {
    w : bool
    x : u8
}

struct Signed {
    x : i8
}

struct LongField {
    x_y : u8
}

struct ShortField {
    y : u8
}

const k_x : u8 = 7
const g_x : u8 = 3
const K : Byte = Byte { x: 7 }

module LeafNames {
    in  a   : u8
    in  s   : u8
    in  p_x : u8

    out port_name    : u8
    out port_field   : u8
    out before_name  : u8
    out before_field : u8
    out after_name   : u8
    out after_field  : u8
    out inner        : u8
    out looped       : u8
    out nested       : u8
    out root_const   : u8
    out module_const : u8
    out module_field : u8
    out swap_a       : u8
    out swap_b       : u8
    out long_field   : u8
    out short_field  : u8

    // A port and the field of a block `let`.
    comb {
        let p : Byte = Byte { x: s }
        port_name = p_x
        port_field = p.x
    }

    // Another `let` of the block, in both orders.
    comb {
        let q_x : u8 = a
        let q : Byte = Byte { x: s }
        before_name = q_x
        before_field = q.x
    }
    comb {
        let q : Byte = Byte { x: s }
        let q_x : u8 = a
        after_name = q_x
        after_field = q.x
    }

    // An inner block, a loop variable, a nested struct.
    comb {
        let q : Byte = Byte { x: s }
        inner = 0
        if a != 0 {
            let q_x : u8 = a
            inner = q.x ^ q_x
        }
    }
    comb {
        let q : Byte = Byte { x: s }
        looped = 0
        for q_x in 0..3 {
            looped = q.x
        }
    }
    comb {
        let n : Nested = Nested { i: Byte { x: s } }
        let n_i_x : u8 = a
        nested = n.i.x ^ n_i_x
    }

    // A root const, against a block `let` and against a module-level wire.
    comb {
        let k : Byte = Byte { x: s }
        root_const = k_x ^ k.x
    }
    wire g : Byte
    g = Byte { x: s }
    module_const = g_x ^ g.x

    // A block `let` with the name of a module-level struct's field.
    wire m : Byte
    m = Byte { x: s }
    comb {
        let m_x : u8 = a
        module_field = m.x ^ m_x
    }

    // The value of the inner `w` is read in the outer scope, every field.
    wire w : Pair
    w = Pair { a: a, b: s }
    comb {
        let w : Pair = Pair { a: w.b, b: w.a }
        swap_a = w.a
        swap_b = w.b
    }

    // Two structs whose fields meet in one name: u + x_y and u_x + y.
    comb {
        let u : LongField = LongField { x_y: a }
        let u_x : ShortField = ShortField { y: s }
        long_field = u.x_y
        short_field = u_x.y
    }
}

module LetTypes {
    in  a : u8
    in  s : u8

    out one_byte    : u8
    out one_flagged : u8
    out one_set     : bool
    out branch      : u8
    out branch_set  : bool
    out negative    : bool
    out unsigned_x  : u8
    out plain       : u8
    out outer       : u8
    out const_field : u8
    out local_field : u8
    out local_set   : bool

    // Two blocks, one name, two struct types.
    comb {
        let t : Byte = Byte { x: s }
        one_byte = t.x
    }
    comb {
        let t : Flagged = Flagged { w: true, x: a }
        one_flagged = t.x
        one_set = t.w
    }

    // The two branches of one `if`.
    comb {
        if a > 3 {
            let t : Byte = Byte { x: s }
            branch = t.x
            branch_set = false
        } else {
            let t : Flagged = Flagged { w: true, x: a }
            branch = t.x
            branch_set = t.w
        }
    }

    // The signedness of the field comes from the `let`'s own type.
    comb {
        let t : Signed = Signed { x: s as i8 }
        negative = t.x < 0
    }
    comb {
        let t : Byte = Byte { x: s }
        unsigned_x = t.x >> 4
    }

    // A plain `let` shadows a struct; outside its block `m` is the struct.
    wire m : Byte
    m = Byte { x: s }
    outer = m.x
    comb {
        let m : u8 = a
        plain = m
    }

    // A struct const and a block `let` of another struct type.
    const_field = K.x
    comb {
        let K : Flagged = Flagged { w: true, x: s }
        local_field = K.x
        local_set = K.w
    }
}

// 201 = 0b1100_1001, 5 = 0b0000_0101: 201 ^ 5 = 0b1100_1100 = 204;
// 7 ^ 201 = 0b1100_1110 = 206; 3 ^ 201 = 0b1100_1010 = 202.
test "each name reads its own declaration" {
    let dut = LeafNames { };
    dut.a = 5;
    dut.s = 201;
    dut.p_x = 9;
    step(1);
    assert_eq(dut.port_name, 9);
    assert_eq(dut.port_field, 201);
    assert_eq(dut.before_name, 5);
    assert_eq(dut.before_field, 201);
    assert_eq(dut.after_name, 5);
    assert_eq(dut.after_field, 201);
    assert_eq(dut.inner, 204);
    assert_eq(dut.looped, 201);
    assert_eq(dut.nested, 204);
    assert_eq(dut.root_const, 206);
    assert_eq(dut.module_const, 202);
    assert_eq(dut.module_field, 204);
    assert_eq(dut.swap_a, 201);
    assert_eq(dut.swap_b, 5);
    assert_eq(dut.long_field, 5);
    assert_eq(dut.short_field, 201);
}

// 201 as i8 is -55, below 0; 201 >> 4 = 12. a = 5 > 3 takes the branch of
// the `if`, a = 2 the `else`.
test "each let keeps its own type" {
    let dut = LetTypes { };
    dut.a = 5;
    dut.s = 201;
    step(1);
    assert_eq(dut.one_byte, 201);
    assert_eq(dut.one_flagged, 5);
    assert_eq(dut.one_set, true);
    assert_eq(dut.branch, 201);
    assert_eq(dut.branch_set, false);
    assert_eq(dut.negative, true);
    assert_eq(dut.unsigned_x, 12);
    assert_eq(dut.plain, 5);
    assert_eq(dut.outer, 201);
    assert_eq(dut.const_field, 7);
    assert_eq(dut.local_field, 201);
    assert_eq(dut.local_set, true);
    dut.a = 2;
    step(1);
    assert_eq(dut.branch, 2);
    assert_eq(dut.branch_set, true);
    assert_eq(dut.one_flagged, 2);
}
