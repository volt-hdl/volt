// #746: the two ways around W2017 (a Trit product arm narrower than the
// target it is written to). Converting the product keeps today's value:
// the product is the operand of 'as' and wraps in i8 under both rules
// (type-inference.md sec. 3.3). Converting the other operand computes the
// product at 12 bits, the value v0.2.0 gives the arm. A product as wide
// as the target, a constant operand that is not -128 and an arm written
// to a target of the product's own width are not changed by v0.2.0. None
// of these arms gets W2017.

const K5 : i8 = 5

module TritArmExplicitWidth {
    in  t   : Trit
    in  w   : i8
    in  w12 : i12
    in  sel : bool
    out keep : i12
    out soon : i12
    out wide : i12
    out kon  : i12
    out same : i8

    keep = if sel { (t * w) as i12 } else { 0 }
    soon = if sel { t * (w as i12) } else { 0 }
    wide = match sel { true => t * w12, _ => 0 }
    kon = if sel { t * K5 } else { 0 }
    same = if sel { t * w } else { 0 }
}
