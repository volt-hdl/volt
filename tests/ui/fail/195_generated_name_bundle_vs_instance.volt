//~ E1003
// ADR-0090: the field 'rx_data' of the bundle port 'hs' flattens to
// 'hs_rx_data' (ADR-0039) and the instance 'hs_rx' has an output 'data',
// the same SystemVerilog name. (An instance with the name of the port
// itself is a second declaration of 'hs': 1552, #155.)

struct port Handshake {
    out rx_data : u8
    out valid   : bool
    in  ready   : bool
}

module Src {
    out data : u8
    data = 1
}

module Sink {
    in  hs : Handshake
    out o  : u8

    let hs_rx = Src { }
//~^ ERROR 'hs_rx_data' is both field 'rx_data' of bundle port 'hs' and output 'data' of instance 'hs_rx'
    hs.ready = true
    o = hs_rx.data
}
