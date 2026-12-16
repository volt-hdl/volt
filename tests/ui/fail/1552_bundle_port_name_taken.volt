//~ E1003
// #155: a bundle port is a declaration of the module scope; a second
// declaration of its name there is E1003 (name-resolution.md sec. 6), the
// error two plain signals get. Before the fix each module below compiled:
// the port was expanded to its fields before name resolution.
struct port Req {
    out addr : u8
}

module Src {
    out q : u8
    q = 1
}

module LetTwice {
    in  aw : Req
    out y  : u8
    let aw : u8 = 3
//~^ ERROR 'aw' is already defined in this scope
    y = aw
}

module RegTwice {
    in  clk : clock
    in  aw  : Req
    out y   : u8
    reg aw : u8 = 3
//~^ ERROR 'aw' is already defined in this scope
    on clk { aw <= 4 }
    y = aw
}

module WireTwice {
    in  aw : Req
    out y  : u8
    wire aw : u8
//~^ ERROR 'aw' is already defined in this scope
    aw = 3
    y = aw
}

module InstanceTwice {
    in  aw : Req
    out y  : u8
    let aw = Src { }
//~^ ERROR 'aw' is already defined in this scope
    y = aw.q
}

module PortAfter {
    in  aw : Req
    in  aw : u8
//~^ ERROR 'aw' is already defined in this scope
    out y  : u8
    y = aw
}

module PortBefore {
    in  aw : u8
    in  aw : Req
//~^ ERROR 'aw' is already defined in this scope
    out y  : u8
    y = aw
}

module HandshakeTwice {
    in  rx : Handshake<u8>
    out y  : u8
    let rx : u8 = 3
//~^ ERROR 'rx' is already defined in this scope
    y = rx
}

module BundleArrayTwice {
    in  ch : [Req; 2]
    out y  : u8
    let ch : u8 = 3
//~^ ERROR 'ch' is already defined in this scope
    y = ch
}
