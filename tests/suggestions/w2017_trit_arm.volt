// suggestion: W2017
// A Trit product as an arm of an if expression written to a wider target
// wraps in its own i8 today and is pushed to the target from v0.2.0: with
// t = -1 and w = -128 the arm gives -128 today and +128 in v0.2.0. The
// fix converts the product, '(t * w) as i12': the product is then the
// operand of 'as', wraps in i8 under both rules and keeps today's value.
module TritArm {
    in  t   : Trit
    in  w   : i8
    in  sel : bool
    out y   : i12

    y = if sel { t * w } else { 0 }
}
