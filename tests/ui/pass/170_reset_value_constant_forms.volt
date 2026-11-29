// #209 (ADR-0151): the reset value of every register is a compile-time
// constant (E2021 otherwise). These constant forms stay accepted: a
// literal, a constant expression, a const name, an enum variant, a generic
// const parameter of an instantiated module (substituted per instance,
// ADR-0041), an array literal of constants, a repeated array, a const
// struct and a struct literal with constant fields (ADR-0077 Decision 4),
// an element of a const array, a constant if and match, a negated bool, a
// negative literal, a Trit literal and a cast literal.
const K : u8 = 7
const C : [u8; 2] = [3, 4]
const F : bool = true

struct P {
    a : u8
    b : u8
}

const KP : P = P { a: 1, b: 2 }

enum Mode { Idle, Run }

module Gen<const N: u8> {
    in  clk : clock
    out y   : u8
    reg g0 : u8 = N
    reg g1 : u8 = N * 2 + 1
    on clk {
        g0 <= g0 + 1
        g1 <= g1 + 1
    }
    y = g0 ^ g1
}

module ResetValueConstantForms {
    in  clk : clock
    in  go  : bool
    out y   : u8
    out z   : bool
    out w   : i8
    out t   : Trit
    out m   : bool

    reg r_lit   : u8 = 5
    reg r_expr  : u8 = K + 1
    reg r_name  : u8 = K
    reg r_mode  : Mode = Mode::Idle
    reg r_arr   : [u8; 3] = [K, 1, K + 2]
    reg r_rep   : [u8; 4] = [0; 4]
    reg r_kp    : P = KP
    reg r_lp    : P = P { a: K, b: 0 }
    reg r_elem  : u8 = C[1]
    reg r_if    : u8 = if F { K } else { 0 }
    reg r_match : u8 = match K { 7 => 1, _ => 2 }
    reg r_not   : bool = !F
    reg r_neg   : i8 = -3
    reg r_trit  : Trit = -1
    reg r_cast  : u8 = 3 as u8

    let g = Gen<3> { clk: clk }

    on clk {
        r_lit <= r_lit + 1
        r_expr <= r_expr + 1
        r_name <= r_name + 1
        if go { r_mode <= Mode::Run }
        r_arr[0] <= r_arr[0] + 1
        r_rep[1] <= r_rep[1] + 1
        r_kp.b <= r_kp.b + 1
        r_lp.a <= r_lp.a + 1
        r_elem <= r_elem + 1
        r_if <= r_if + 1
        r_match <= r_match + 1
        r_not <= !r_not
        r_neg <= r_neg + 1
        r_trit <= -r_trit
        r_cast <= r_cast + 1
    }

    y = r_lit ^ r_expr ^ r_name ^ r_arr[2] ^ r_rep[1] ^ r_kp.b ^ r_lp.a ^ r_elem ^ r_if ^ r_match ^ r_cast ^ g.y
    z = r_not
    w = r_neg
    t = r_trit
    m = r_mode == Mode::Run
}
