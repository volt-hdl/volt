//~ E2010
//~ W2015
// #786: a literal operand of `/` or `%` that does not fit the width at
// which the operation is done. `a + b` (u8) is a flexible u8..u9
// (ADR-0025); 256 fits the u9, but the division into the u8 target is done
// at 8 bits, where 256 is 8'h0. A literal must fit the type its context
// gives it (type-inference.md sec. 4, E2010). 0.1.25 gave no diagnostic.
// Its values in Verilator 5.054, whose --lint-only -Wall gives no warning,
// against the exact ones (a = 200, b = 100, x = z = 100; for d a = 200,
// b = 1; for i x = 100, z = 0):
//   q  (a + b) / 8'h0       0, not 300 / 256 = 1
//   r  (a + b) % 8'h0       0, not 300 % 256 = 44
//   k  a * b / 8'hE8        0, not 20000 / 1000 = 20
//   d  8'h58 / (a * b)      0, not 600 / 200 = 3
//   i  (x + z) / 8'shC8     -1, not 100 / 200 = 0
//   l  ~3'd1 / 3'h2         3, not 6 / 10 = 0
// (a divisor of 0 is x in IEEE 1800; Verilator gives 0).
module M {
    in  a : u8
    in  b : u8
    in  x : i8
    in  z : i8
    out q : u8
    out r : u8
    out k : u8
    out d : u8
    out i : i8
    out l : u3
    q = (a + b) / 256
    r = (a + b) % 256
    k = a * b / 1000
    d = 600 / (a * b)
    i = (x + z) / 200
    l = ~1 / 10
}
