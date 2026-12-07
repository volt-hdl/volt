//~ E0003
// ADR-0090 sec. 3: sync() builds a register chain at module level; inside
// an expression it has no mapping, an element select of its array result
// included — bind it first (`let s = sync(v, bclk)`, then `s[1]`). The
// SystemVerilog emitter rests on this: the one call whose result it
// selects an array element from is prev() (#618).

domain A {
    clock = posedge
    reset = sync active_high
}
domain B {
    clock = posedge
    reset = sync active_high
}

module SyncElement {
    in  aclk : clock @A
    in  bclk : clock @B
    in  v    : [u4; 2] @A
    out y    : u4 @B

    reg q : [u4; 2] = [0, 0]
    on aclk { q <= v }
    y = sync(q, bclk)[1]
//~^ ERROR sync() inside an expression or a block
}
