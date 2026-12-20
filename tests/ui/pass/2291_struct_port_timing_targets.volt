// A port of struct type is one SystemVerilog port per field (ADR-0077
// Karar 5): `@false_path` and `@multicycle` on it, and a module attribute
// that names it, write every field port (ADR-0190):
// set_false_path -from [get_ports {cfg_a cfg_b}].

domain A { clock = posedge, reset = none, frequency = 100.mhz }

struct Cfg {
    a : u8
    b : u8
}

@timing(max_delay(lim, acc) <= 5.ns)
module T {
    in  clk : clock @A
    @false_path
    in  cfg : Cfg @A
    in  lim : Cfg @A
    @multicycle(2)
    out o   : Cfg @A
    out q   : u8 @A

    reg acc : u8 = 0
    on clk { acc <= cfg.a ^ cfg.b ^ lim.a ^ lim.b }
    o = Cfg { a: acc, b: lim.a }
    q = acc
}
