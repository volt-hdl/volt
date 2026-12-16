//~ E1003
// #251: a unit has one module namespace (ADR-0042): the second generic `M`
// is E1003 at its definition in libb.volt. 0.1.20 said "undefined name:
// 'M_8'" here, at the instance.
use liba::M;
use libb::B;

module Top {
    in  x : u8
    out a : u8
    out b : u8
    let p = M<8> { x: x }
    let q = B { x: x }
    a = p.y
    b = q.y
}
