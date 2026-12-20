//~ E0017
// A `struct port` bundle becomes one port per field, each with its own
// direction (ADR-0039, ADR-0077), so `@false_path` on the bundle port names
// no port of the generated SystemVerilog; up to 0.1.22 the attribute wrote
// nothing. It is rejected (ADR-0190): declare the inputs to constrain as
// plain ports.

domain A { clock = posedge, reset = none, frequency = 100.mhz }

struct port Link {
    out a : u8
    out b : u8
}

module T {
    in  clk : clock @A
    @false_path
    in  lk  : Link @A
    out q   : u8 @A
    reg r : u8 = 0
    on clk { r <= lk.a ^ lk.b }
    q = r
}
