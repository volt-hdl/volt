// #135: an array literal written to a packed array (ADR-0056: an array
// port, an array `wire`, the array field of a struct) is a concatenation
// with element 0 in the low bits, the repeat form a replication (ADR-0179).
// It was emitted as an assignment pattern, which SystemVerilog spreads over
// the bits of the vector from the top. Each element is a value written to
// the element type: computed at its own width, then widened (ADR-0175).
//
// PackedLits writes a literal at every place that takes one: an assignment
// to an output and to a wire, a `comb` block, an `if` and a `match` arm, a
// child's array port and the array field of a struct port. PackedLitRegs
// writes one to the packed array field of a struct register, in the reset
// value and in the `on` block. The values are checked in Verilator by
// crates/volt-driver/tests/packed_array_literal_tests.rs.
type Byte = u8
type Triple = [Byte; 3]

const FLIP : bool = true

struct Packet {
    tag  : u4
    body : [u12; 2]
}

struct Flags {
    busy  : bool
    flags : [bool; 3]
}

module PackedLitSink {
    in  xs   : [u12; 3]
    in  ys   : [bool; 2]
    in  pkt  : Packet
    out x0   : u12
    out x1   : u12
    out x2   : u12
    out y0   : bool
    out y1   : bool
    out tag  : u4
    out body : [u12; 2]
    x0 = xs[0]
    x1 = xs[1]
    x2 = xs[2]
    y0 = ys[0]
    y1 = ys[1]
    tag  = pkt.tag
    body = pkt.body
}

module PackedLits {
    in  a     : u8
    in  b     : u8
    in  s     : i4
    in  x     : bool
    in  y     : bool
    in  sel   : u2
    out bools : [bool; 4]
    out all   : [bool; 4]
    out words : [u12; 3]
    out same  : [u12; 2]
    out neg   : [i8; 2]
    out trits : [Trit; 3]
    out bytes : Triple
    out one   : [u8; 1]
    out pick  : [u8; 2]
    out cases : [u8; 2]
    out inner : [u8; 2]
    out x0    : u12
    out x1    : u12
    out x2    : u12
    out y0    : bool
    out y1    : bool
    out tag   : u4
    out body  : [u12; 2]

    wire w : Triple
    let u = PackedLitSink {
        xs: [a, a << 4, ~a],
        ys: if x { [x, y] } else { [y; 2] },
        pkt: Packet { tag: 9, body: if y { [a << 4, b] } else { [b; 2] } },
    }

    bools = [x, y, !x, false]
    all   = [x; 4]
    words = [a, a << 4, ~a]
    same  = [a << 4; 2]
    neg   = [s, 100]
    trits = [1, 0, -1]
    w     = [a, b, 7]
    bytes = w
    one   = [a]
    comb {
        pick = if x { [a, b] } else { [b, a] }
        if y {
            inner = [a, b]
        } else {
            inner = [b; 2]
        }
    }
    cases = match sel { 0 => [a, b], 1 => [b; 2], _ => [b, a] }

    x0 = u.x0
    x1 = u.x1
    x2 = u.x2
    y0 = u.y0
    y1 = u.y1
    tag  = u.tag
    body = u.body
}

module PackedLitRegs {
    in  clk  : clock
    in  en   : bool
    in  x    : bool
    out rst_flags : [bool; 3]
    out wr_flags  : [bool; 3]

    reg held : Flags = Flags { busy: false, flags: if FLIP { [true, false, false] } else { [false; 3] } }
    reg live : Flags = Flags { busy: false, flags: [false; 3] }
    on clk {
        if en {
            held.flags <= [false; 3]
        }
        live.flags <= [x, false, !x]
    }

    rst_flags = held.flags
    wr_flags  = live.flags
}
