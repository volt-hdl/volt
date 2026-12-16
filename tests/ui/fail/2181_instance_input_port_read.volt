//~ E1009
// #218: an input port of a user module instance is not readable through the
// instance, like an input of a built-in primitive (ADR-0027). Every position
// of the read gets the same code. 0.1.20 wrote `s_x`, a name that the
// generated SystemVerilog does not declare.

struct Pair { hi : u4, lo : u4 }

module Sub {
    in  x : u8
    in  p : Pair
    out y : u8
    y = x ^ ((p.hi ^ p.lo) as u8)
}

fn flip(v : u8) -> u8 { v ^ 1 }

module Top {
    in  a : u8
    in  p : Pair
    in  c : bool
    in  i : u3
    out whole : u8
    out bit_i : bool
    out part  : bits<4>
    out field : u4
    out arm   : u8
    out pick  : u8
    out call  : u8
    out good  : u8

    let s = Sub { x: a, p: p }

    whole = s.x
    //~^ ERROR input port 'x' of 'Sub' cannot be read via field access
    bit_i = s.x[i]
    part  = s.x[3:0]
    field = s.p.hi
    arm   = if c { s.x } else { s.y }
    pick  = match c { true => s.x, _ => s.y }
    call  = flip(s.x)
    good  = s.y
}
