// #467: a Trit value is recognized from the type checker's answer, not from
// the shape of the expression (ADR-0178). `Trit * iN` is an `iN` and is
// written as a selector (type-inference.md 3.3, ADR-0062); the negation of
// an `iN` is an `i(N+1)` (3.4), so each untyped `let q = -(E * x)` below is
// an i9. The generator took a value it did not recognize for a two-bit
// integer and wrote the negation 8 bits wide: -128 instead of +128 for
// x = -128.
//
// Every `E` here is a Trit that is not a declared name: the result of a
// cast, a field of a struct constant, an output of an instance (a scalar,
// an array element, a struct field), an output of a built-in primitive,
// and an untyped `let`, a `comb` local, an `if` arm and a function argument
// that hold one of them. `m_ref` is the control: a declared Trit. The
// values are checked in Verilator by
// crates/volt-driver/tests/trit_from_table_tests.rs.
struct W {
    t  : Trit
    ok : bool
}

const KW : W = W { t: -1, ok: true }

fn flip(a : Trit, x : i8) -> i9 {
    let q = -(a * x)
    q
}

module TritSource {
    in  a  : Trit
    out t  : Trit
    out ts : [Trit; 2]
    out w  : W
    t = a
    ts[0] = a
    ts[1] = a
    w = W { t: a, ok: true }
}

module TritValues {
    in  clk : clock
    in  tp  : bool
    in  tn  : bool
    in  x   : i8
    out m_ref : i9
    out m_cast : i9
    out m_castlet : i9
    out m_kfield : i9
    out m_inst : i9
    out m_instlet : i9
    out m_instarr : i9
    out m_instfld : i9
    out m_prim : i9
    out m_ifarm : i9
    out m_fnarg : i9
    out m_comb : i9

    let t : Trit = if tp { 1 } else if tn { -1 } else { 0 }
    let c = TritSource { a: t }
    let sr = ShiftRegister<Trit, 2> { clk: clk, shift_en: true, data_in: t }

    // Control: a Trit the generator always recognized.
    let q_ref = -(t * x)
    m_ref = q_ref
    // The result of a cast, and an untyped let that holds it.
    let q_cast = -((t as Trit) * x)
    m_cast = q_cast
    let u_cast = t as Trit
    let q_castlet = -(u_cast * x)
    m_castlet = q_castlet
    // A field of a struct constant (-1).
    let q_kfield = -(KW.t * x)
    m_kfield = q_kfield
    // An output of an instance, an untyped let that holds it, an element of
    // an array output and a field of a struct output.
    let q_inst = -(c.t * x)
    m_inst = q_inst
    let u_inst = c.t
    let q_instlet = -(u_inst * x)
    m_instlet = q_instlet
    let q_instarr = -(c.ts[1] * x)
    m_instarr = q_instarr
    let q_instfld = -(c.w.t * x)
    m_instfld = q_instfld
    // An output of a built-in primitive.
    let q_prim = -(sr.data_out * x)
    m_prim = q_prim
    // An if arm that holds an instance output.
    let q_ifarm = -((if tp { c.t } else { t }) * x)
    m_ifarm = q_ifarm
    // A function parameter whose argument is an instance output.
    m_fnarg = flip(c.t, x)
    // A local of a comb block that holds an element of an array output.
    comb {
        let tc = c.ts[0]
        let q_comb = -(tc * x)
        m_comb = q_comb
    }
}
