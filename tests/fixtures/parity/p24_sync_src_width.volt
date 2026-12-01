// parity: ok
domain A { clock = posedge
 reset = sync active_high }
domain B { clock = posedge
 reset = sync active_high }
module M {
    in  ca : clock @A
    in  cb : clock @B
    in  ext_rst : reset(sync, active_high)
    in  x  : bool  @A
    out y  : bool  @B
    let t = sync(x, cb)
    y = t
}
