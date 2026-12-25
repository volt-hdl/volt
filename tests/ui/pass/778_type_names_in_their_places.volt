// #778: the names of types, modules, functions and domains where they are
// legal: an enum before '::', a struct before its literal, a type after ':'
// and 'as', a function before its arguments, a module in an instance, a
// domain after '@'. None of these is a value position.
domain Fast {
    clock = posedge
    reset = sync active_high
}

enum E : bits<2> { A = 0, B = 1 }

struct P {
    lo : u8
    hi : u8
}

type Byte = u8

const N : u32 = 8
const L : u8 = 3
const _BITS : u32 = clog2(8)
const START : P = P { lo: 1, hi: 2 }

fn twice(x : Byte) -> u8 {
    x << 1
}

module Child<const W : u32> {
    in  a : uint<W>
    out b : uint<W>
    b = a
}

module Echo {
    in  a : u8
    out b : u8
    b = a
}

module M {
    in  clk : clock @Fast
    in  a : Byte @Fast
    in  e : E @Fast
    out z : u8 @Fast
    out p : P @Fast
    out same : bool @Fast
    out w : u8 @Fast
    reg r : P = START
    let c = Child<N> { a: twice(a) }
    let d = Echo { a: c.b }
    on clk {
        r <= P { lo: d.b, hi: a as Byte }
    }
    p = r
    z = match e { E::A => a, _ => 0 }
    same = e == E::B
    w = L
}
