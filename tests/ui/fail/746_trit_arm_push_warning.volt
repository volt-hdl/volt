//~ W2017
// #746: a Trit product as an arm of an if or match expression written to
// a wider signed target wraps in its own iN today (type-inference.md
// sec. 3.3, the Trit x iN paragraph) and is pushed to the target from
// v0.2.0. The two rules differ when the Trit is -1 and the other operand
// is iN::MIN: -1 * -128 in i8 is -128 today and +128 at the target width.
// The compiler warns at the arm; the output is generated as before.

module TritArmPushWarning {
    in  t   : Trit
    in  w   : i8
    in  sel : bool
    out y   : i12

    y = if sel { t * w } else { 0 }
//~^ ERROR this Trit product arm is computed in i8 and gives -128
}
