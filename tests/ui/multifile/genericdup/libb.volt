// #251: package libb has a private generic module with the name of liba's.
package libb;

module M<const A : u32> {
    in  x : u8
    out y : u8
    y = x & A
}

pub module B {
    in  x : u8
    out y : u8
    let m = M<8> { x: x }
    y = m.y
}
