//~ E0003
// #498: an enum variant value written with `as` passed `volt check` and
// `volt build` with exit code 0, but the generated SystemVerilog declared
// the port `y` one bit wide and used `E_A` and `E_B` without declaring
// them, so Verilator rejected it. The type checker computes the value (5);
// the SystemVerilog emitter folds constants on its own and cannot fold
// `as` yet. Right answer: an emitter that cannot produce the design stops
// with an error instead of reporting success (ADR-0160, fail closed), and
// a constant it cannot fold is E0003 (ADR-0083), as for a `const`. Fixed
// by the pull request that closes #498.
enum E : u8 { A = 5 as u8, B = 9 }

module M {
    in  s : bool
    out y : E
    y = if s { E::A } else { E::B }
}
