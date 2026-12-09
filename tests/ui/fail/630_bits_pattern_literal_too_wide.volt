//~ E2010
// #630 (ADR-0173): a value pattern on a bits<N> subject must fit in
// 0..2^N - 1 (E2010), as on uN. 9 does not fit in bits<3>: it was written
// 3'h1 and the arm was taken for bt == 1. 0x133 (307) does not fit in
// instr[6:0], a bits<7>: it was written 7'h33, so the decoder matched
// opcode 0x33. The rule is the same in a match statement and in a fn body.

fn pick(v: bits<3>) -> u2 {
    match v { 10 => 1, _ => 3 }
    //~^ ERROR literal 10 does not fit in type bits<3> (maximum 7)
}

module BitsPatternLiteralTooWide {
    in  clk   : clock
    in  bt    : bits<3>
    in  instr : u32
    out y     : u2
    out hit   : bool
    out s     : u2
    out f     : u2

    y = match bt { 9 => 1, _ => 3 }
    //~^ ERROR literal 9 does not fit in type bits<3> (maximum 7)
    hit = match instr[6:0] { 0x133 => true, _ => false }
    //~^ ERROR literal 307 does not fit in type bits<7> (maximum 127)

    reg r : u2 = 0
    on clk {
        match bt {
            8 => { r <= 1 }
            //~^ ERROR literal 8 does not fit in type bits<3> (maximum 7)
            _ => { r <= 3 }
        }
    }
    s = r
    f = pick(bt)
}
