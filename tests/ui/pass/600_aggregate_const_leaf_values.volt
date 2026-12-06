// #600 (const-eval.md section 4, ADR-0167 decision 1): every scalar part
// of an aggregate constant, a field of a struct const at any depth, an
// element of an array field, an element of a const array, is computed
// exactly and written with its value at its declared type, as a scalar
// const is, wherever the design uses it: a field read, a whole struct
// assigned, compared or used as a reset value, a whole const array as a
// reset value, a field that reads another const's field, a field inside a
// generic module, a struct const whose value is an `if` or a `match`, a
// field whose value is a `match`, a repeated array. A field of an enum
// type keeps its variant. A field that names a scalar const (the
// workaround that #600 gave) is written the same.
// `crates/volt-driver/tests/aggregate_const_leaf_tests.rs` runs this design
// in Verilator, and there also a const array whose value is an `if` or a
// `match` as a reset value.
struct P {
    a : u8
}

struct O {
    p : P
    c : u8
}

struct R2 {
    b : u8
}

struct SA {
    v : [u8; 2]
}

struct PI {
    s : i8
}

struct PB {
    ok : bool
}

enum E : u8 { X = 1, Y = 2 }

struct PE {
    e : E
}

const A : u8 = 255
const B : i8 = 127
const Q : P = P { a: (A + 1) / 2 }
const R : R2 = R2 { b: Q.a + 1 }
const N : O = O { p: P { a: (A + 1) / 2 }, c: 1 }
const T : [u8; 2] = [(A + 1) / 2, 1]
const S : SA = SA { v: [(A + 1) / 2, 1u8] }
const QI : PI = PI { s: (B + 1) / 2 }
const QB : PB = PB { ok: A + 1 > 255 }
const QE : PE = PE { e: if A + 1 > 255 { E::Y } else { E::X } }
const QS : P = if A + 1 > 255 { P { a: (A + 1) / 4 } } else { P { a: 0 } }
const TR : [u8; 2] = [(A + 1) / 2; 2]
const QA : u8 = (A + 1) / 2
const QK : P = P { a: QA }
const QM : P = P { a: match A == 255 { true => (A + 1) / 2, _ => 0 } }
const QMS : P = match A == 255 { true => P { a: (A + 1) / 4 }, _ => P { a: 0 } }
const TM : [u8; 2] = [match A == 255 { true => (A + 1) / 2, _ => 0 }, 1]

module Gen<const K : u8> {
    out y : u8

    y = Q.a + K
}

module AggregateConstLeaves {
    in  clk            : clock
    out nested         : u8
    out field_of_field : u8
    out signed_field   : i8
    out bool_field     : bool
    out enum_field     : bool
    out whole          : bool
    out generic        : u8
    out arr_elem       : u8
    out arr_reset      : u8
    out arr_field      : u8
    out arr_field_stored : u8
    out sv             : SA
    out if_struct      : u8
    out repeat_reset   : u8
    out workaround     : u8
    out match_field    : u8
    out match_reset    : u8
    out match_struct   : u8
    out match_arr      : u8

    reg ra : [u8; 2] = T
    reg rs : SA = S
    reg rt : [u8; 2] = TR
    reg gm : u8 = QM.a
    reg rm : [u8; 2] = TM
    on clk {
        gm <= gm
        rm[0] <= rm[0]
        ra[0] <= ra[0]
        rs <= rs
        rt[1] <= rt[1]
    }

    let g = Gen<1> { }

    nested = N.p.a
    field_of_field = R.b
    signed_field = QI.s
    bool_field = QB.ok
    enum_field = QE.e == E::Y
    whole = Q == P { a: 128 }
    generic = g.y
    arr_elem = T[0]
    arr_reset = ra[0]
    sv = S
    arr_field = sv.v[0]
    arr_field_stored = rs.v[0]
    if_struct = QS.a
    repeat_reset = rt[1]
    workaround = QK.a
    match_field = QM.a
    match_reset = gm
    match_struct = QMS.a
    match_arr = rm[0]
}
