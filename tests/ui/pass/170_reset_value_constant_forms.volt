// #209 (ADR-0151): the reset value of every register is a compile-time
// constant (E2021 otherwise). These constant forms stay accepted: a
// literal, a constant expression, a const name, an enum variant, a generic
// const parameter of an instantiated module (substituted per instance,
// ADR-0041), an array literal of constants, a repeated array, a const
// struct and a struct literal with constant fields (ADR-0077 Decision 4),
// an element of a const array, a constant if and match, a negated bool, a
// negative literal, a Trit literal, a cast literal, a bit, range and
// part-select of a constant (also inside a struct literal) and a function
// called with constants. The rule is structural: a reset value names no
// port, register, wire, let, instance output or other run-time value.
const K : u8 = 7
const KS : u8 = 0xA5
const C : [u8; 2] = [3, 4]
const F : bool = true

struct P {
    a : u8
    b : u8
}

const KP : P = P { a: 1, b: 2 }

struct Q {
    a : u4
    b : u8
}

fn plus_one(x : u8) -> u8 { x + 1 }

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
    out u   : bool
    out v   : u4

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
    reg r_bit   : bool = KS[0]
    reg r_rng   : u4 = KS[3:0] as u4
    reg r_ps    : u4 = KS[2 +: 4] as u4
    reg r_q     : Q = Q { a: KS[3:0] as u4, b: 0 }
    reg r_fn    : u8 = plus_one(3)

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
        r_bit <= !r_bit
        r_rng <= r_rng + 1
        r_ps <= r_ps + 1
        r_q.a <= r_q.a + 1
        r_fn <= r_fn + 1
    }

    y = r_lit ^ r_expr ^ r_name ^ r_arr[2] ^ r_rep[1] ^ r_kp.b ^ r_lp.a ^ r_elem ^ r_if ^ r_match ^ r_cast ^ r_q.b ^ r_fn ^ g.y
    z = r_not
    w = r_neg
    t = r_trit
    m = r_mode == Mode::Run
    u = r_bit
    v = r_rng ^ r_ps ^ r_q.a
}
