// #251: the public generic module `M` of package liba.
package liba;

pub module M<const A : u32> {
    in  x : u8
    out y : u8
    y = x ^ A
}
