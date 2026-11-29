//~ E2021
// #209 (ADR-0151): an array literal whose elements are signals is not a
// compile-time constant.
module M {
    in  clk : clock
    in  x   : u8
    out z   : u8

    reg arr : [u8; 2] = [x, x]
//~^ ERROR not a compile-time constant
    on clk { arr[0] <= arr[0] + 1 }
    z = arr[1] ^ arr[0]
}
