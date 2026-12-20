//~ E1003
// #229: two of its items. (1) An instance that binds the port `x` twice,
// `Child { x: 1, x: a }`, compiled with no diagnostic and the generated
// SystemVerilog bound the last value, `.x(a)`; (2) `@false_path` on the
// input `cfg` of struct type wrote set_false_path -from [get_ports cfg],
// but the SystemVerilog ports are `cfg_a` and `cfg_b` (ADR-0077 Karar 5),
// so the constraint matched no port (measured with Volt 0.1.22). ADR-0190:
// the second binding of a port is E1003, and a timing endpoint of struct
// type names every field port, get_ports {cfg_a cfg_b}; the
// constraint_target_tests check the second part, as this runner reads the
// codes alone. Fixed by the pull request that refers to #229.

domain A { clock = posedge, reset = none, frequency = 100.mhz }

struct Cfg {
    a : u8
    b : u8
}

module Child {
    in  x : u8
    out y : u8
    y = x
}

module T {
    in  clk : clock @A
    in  a   : u8 @A
    @false_path
    in  cfg : Cfg @A
    out q   : u8 @A
    out p   : u8 @A

    reg r : u8 = 0
    on clk { r <= cfg.a ^ cfg.b }
    q = r

    let c = Child { x: 1, x: a }
    p = c.y
}
