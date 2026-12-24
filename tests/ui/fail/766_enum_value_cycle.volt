//~ E2020
// The value of an enum variant that reads the variant itself, directly or
// through another variant, has no result.
// const-eval.md section 5

enum E { A = E::A }
//~^ ERROR cyclic constant dependency

enum F { A = F::B, B = F::A }
//~^ ERROR cyclic constant dependency

enum G { A = H::A }
enum H { A = G::A }
//~^ ERROR cyclic constant dependency

module EnumValueCycle {
    in  a : u8
    out y : u8

    y = a
}
