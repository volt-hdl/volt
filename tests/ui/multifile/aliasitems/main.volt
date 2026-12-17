//~ PASS
// #161: an item imported with `as` is the same item under a local name
// (name-resolution.md §3.3), in every position that can name it.
use lib::MASK as M;
use lib::WIDTH as W;
use lib::flip as up;
use lib::Pair as P;
use lib::State as S;
use lib::Word as Byte;
use lib::Fast as F;
use lib::Pass as Through;

module Top {
    in  clk   : clock @F
    in  rst   : reset @F
    in  a     : Byte @F
    in  n     : uint<W> @F
    in  p     : P @F
    in  s     : S @F
    out value : u8 @F
    out width : uint<W> @F
    out call  : Byte @F
    out pair  : P @F
    out state : S @F
    out sub   : u8 @F
    out array : [bool; W] @F

    reg r : u8 @F = M
    on clk { r <= a ^ M }

    let t = Through { a: r }

    value = M
    width = n
    call = up(a)
    pair = P { a: p.b, b: M }
    state = match s {
        S::Idle => S::Busy,
        S::Busy => S::Done,
        _ => S::Idle,
    }
    sub = t.b
    for i in 0..W { array[i] = a[i] }
}
