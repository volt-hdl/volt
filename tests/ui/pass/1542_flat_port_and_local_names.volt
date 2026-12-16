// #154: the parser rewrites a member of a bundle port (ADR-0039), of a
// Handshake (ADR-0050), of a bidirectional port (ADR-0051), of the @mmio
// handle (ADR-0044) and a pipeline value read in a later stage (ADR-0038)
// to a name of its own (`aw.addr` is the port `aw_addr`). The member keeps
// its meaning where a block `let` or a loop variable has that name: the
// local shadows the flat name (W1002), not the member
// (name-resolution.md sec. 2, 6). Values are computed by hand next to each
// test; before the fix every member below read the local.
struct port Req {
    out addr : u8
    in  ack  : bool
}

module FlatPorts {
    in    clk : clock
    in    aw  : Req
    in    rx  : Handshake<u8>
    inout dq  : bits<8>
    in    s   : u8
    in    no  : bool
    out   member  : u8
    out   named   : u8
    out   looped  : u8
    out   acked   : bool
    out   fired   : bool
    out   data    : u8
    out   driving : bool
    out   held    : bool

    rx.ready = true

    // The local and the member in one expression each.
    comb {
        let aw_addr : u8 = s
        member = aw.addr
        named = aw_addr
    }
    comb {
        looped = 0
        for aw_addr in 0..3 {
            looped = aw.addr
        }
    }

    // The member as the target of an assignment.
    comb {
        let aw_ack : bool = no
        aw.ack = true
        acked = aw_ack
    }

    comb {
        let rx_valid : bool = no
        fired = rx.fired && !rx_valid
    }
    data = rx.data

    reg driving_r : bool = false
    reg held_r : bool = true
    on clk {
        let dq_oe : bool = no
        dq.drive(s as bits<8>)
        driving_r <= dq.driving
        held_r <= dq_oe
    }
    driving = driving_r
    held = held_r
}

@mmio(base = 0x4000_0000, bus = AXI4Lite)
module FlatRegs {
    in  clk    : clock
    in  s      : u8
    out enable : bool
    out count  : u8
    out named  : u8
    @reg(offset = 0x00, access = ReadWrite)
    control : {
        enable : bool,
        @reserved : bits<31>,
    }
    @reg(offset = 0x04, access = ReadOnly, volatile)
    status : {
        count : u8,
        @reserved : bits<24>,
    }
    comb {
        let mmio_control : bits<32> = 0xFFFF_FFFF as bits<32>
        enable = regs.control.enable || mmio_control == (0 as bits<32>)
    }
    reg local_r : u8 = 0
    on clk {
        let mmio_status_count : u8 = s
        regs.status.count <= 5
        local_r <= mmio_status_count
    }
    count = regs.status.count
    named = local_r
}

pipeline(2) StageNames {
    in  clk : clock
    in  x   : u32
    in  q   : u32
    out z   : u32
    out w   : u32
    reg rz : u32 = 0
    reg rw : u32 = 0
    stage First {
        let a : u32 = x + 1
    }
    stage Second {
        if x > 3 {
            let first_a_r : u32 = q
            rz <= a
            rw <= first_a_r
        }
    }
    z = rz
    w = rw
}

// rx.fired = valid && ready = true; `no` is false.
test "a member reads its port" {
    let dut = FlatPorts { };
    dut.aw_addr = 5;
    dut.rx_valid = true;
    dut.rx_data = 1;
    dut.s = 201;
    dut.no = false;
    step(3);
    assert_eq(dut.member, 5);
    assert_eq(dut.named, 201);
    assert_eq(dut.looped, 5);
    assert_eq(dut.acked, false);
    assert_eq(dut.aw_ack, true);
    assert_eq(dut.fired, true);
    assert_eq(dut.data, 1);
    assert_eq(dut.driving, true);
    assert_eq(dut.held, false);
}

// No bus write: control keeps its reset value 0, so enable is false.
test "a member reads its register" {
    let dut = FlatRegs { };
    dut.s = 201;
    step(3);
    assert_eq(dut.enable, false);
    assert_eq(dut.count, 5);
    assert_eq(dut.named, 201);
}

// The stage value is x + 1 = 6, the local is q.
test "a stage value reads its register" {
    let dut = StageNames { };
    dut.x = 5;
    dut.q = 201;
    step(4);
    assert_eq(dut.z, 6);
    assert_eq(dut.w, 201);
}
