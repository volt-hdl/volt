// A two-clock FPGA top level: a clock generator (PLL) makes the core and
// the I/O clock from the board oscillator, the board reset button reaches
// every clock through its own synchronizer, and data crosses between the
// clocks through explicit bridges.
//
//   ClockedTop
//    ├── ClkWiz (extern PLL)       osc ──► core_clk (Core), io_clk (Io), locked
//    └── Fabric                    every register clocked by the PLL
//         ├── board_clk  (Board)   heartbeat LED; run and locked are captured here
//         ├── core_clk   (Core)    Ramp ─► Scaler (scaler.volt)
//         │                          │  AsyncFifo<Scaled, 8>
//         └── io_clk     (Io)      FrameTx: two bytes per sample, a running sum
//
// Clock domain crossings, all explicit (an unsynchronized one is E3001):
//   Board → Core   run, locked (1 bit each)   sync()
//   Core  → Io     scaled samples (a struct)  AsyncFifo<Scaled, 8>
//   Core  → Io     burst done (1 bit)         sync()
//
// The PLL (ADR-0150 pattern): its clock outputs are declared with the
// domains Core and Io, so a value clocked by core_clk is checked as a
// Core value. A sync() cannot name an instance clock (pll.core_clk), so
// everything clocked by the PLL lives in Fabric, whose clock ports are
// bound to the PLL outputs. For the same reason the raw reset goes to
// Fabric as a raw reset: Fabric adds one synchronizer per clock, and
// Ramp, Scaler and FrameTx take the synchronized reset through their
// automatic reset ports. A second child with its own raw reset on
// core_clk would release the reset twice (E3003).
//
// Simulation: rtl/clk_wiz_model.sv stands in for the vendor PLL (core_clk
// follows osc, io_clk is osc / 2, locked after four osc edges); volt test
// and volt verify read it through @source.
//
// Constraint files (volt build --emit=sdc,xdc): Fabric's files define
// board_clk, core_clk and io_clk with create_clock and time everything the
// PLL clocks. In ClockedTop's files the bridges clocked by the PLL outputs
// (the AsyncFifo's gray pointers, the sync() of done_r) get the periods of
// Core and Io, as in Fabric's files, but the PLL outputs themselves get no
// create_clock there: Volt writes create_clock on ports, not on the pin of
// an instance (a clock on pll/core_clk comes with #494). W0022 names
// pll.core_clk and pll.io_clk for that; time the PLL-clocked registers
// with Fabric's files.

package sample_link::clocked_top;

use sample_link::scaler::{Sample, Scaled, Scaler};

domain Board {
    clock = posedge,
    reset = sync active_low,
    frequency = 50.mhz,
}

domain Core {
    clock = posedge,
    reset = sync active_low,
    frequency = 100.mhz,
}

domain Io {
    clock = posedge,
    reset = sync active_low,
    frequency = 25.mhz,
}

@source("rtl/clk_wiz_model.sv")
extern module ClkWiz {
    in  refclk   : clock @Board
    out core_clk : clock @Core
    out io_clk   : clock @Io
    out locked   : bool  @Board
}

// A test pattern: BURST samples on channels 0, 1, 2, 3, 0, ... with the
// values 100, 600, 1100, ... (step 500), one each time the scaler is
// ready and the FIFO has room.
const BURST : u4 = 8

module Ramp {
    in  clk   : clock @Core
    in  go    : bool  @Core
    in  ready : bool  @Core
    in  full  : bool  @Core
    out s     : Sample @Core
    out v     : bool  @Core
    out done  : bool  @Core

    reg n_r     : u4  = 0
    reg value_r : u12 = 100

    let send = go && ready && !full && n_r < BURST
    on clk {
        if send {
            n_r     <= n_r + 1
            value_r <= value_r + 500
        }
    }

    invariant: n_r <= BURST

    s    = Sample { ch: n_r[1:0] as u2, value: value_r }
    v    = send
    done = n_r == BURST
}

enum TxState {
    Idle,
    Hi,
    Lo,
}

// Sends each sample as two bytes: {clip, 0, ch, value[11:8]} then
// value[7:0], and keeps the number of frames and the sum of the values.
module FrameTx {
    in  clk      : clock @Io
    in  empty    : bool  @Io
    in  data     : Scaled @Io
    out pop      : bool  @Io
    out tx_byte  : u8    @Io
    out tx_valid : bool  @Io
    out frames   : u8    @Io
    out sum      : u16   @Io
    out idle     : bool  @Io

    reg state_r  : TxState = TxState::Idle
    reg byte_r   : u8   = 0
    reg valid_r  : bool = false
    reg frames_r : u8   = 0
    reg sum_r    : u16  = 0

    let clip_b : u8 = if data.clip { 128 } else { 0 }
    let hi : u8 = clip_b | ((data.ch as u8) << 4) | ((data.value[11:8] as u4) as u8)
    let lo : u8 = data.value[7:0] as u8

    on clk {
        valid_r <= false
        match state_r {
            TxState::Idle => {
                if !empty {
                    state_r <= TxState::Hi
                }
            }
            TxState::Hi => {
                byte_r  <= hi
                valid_r <= true
                state_r <= TxState::Lo
            }
            TxState::Lo => {
                byte_r   <= lo
                valid_r  <= true
                frames_r <= frames_r + 1
                sum_r    <= sum_r + data.value
                state_r  <= TxState::Idle
            }
        }
    }

    pop      = state_r == TxState::Idle && !empty
    tx_byte  = byte_r
    tx_valid = valid_r
    frames   = frames_r
    sum      = sum_r
    idle     = state_r == TxState::Idle
}

module Fabric {
    in  board_clk : clock @Board
    in  core_clk  : clock @Core
    in  io_clk    : clock @Io
    in  rst_n     : reset(sync, active_low)
    in  run       : bool  @Board
    in  locked    : bool  @Board
    out led       : bool  @Board
    out tx_byte   : u8    @Io
    out tx_valid  : bool  @Io
    out frames    : u8    @Io
    out sum       : u16   @Io
    out done      : bool  @Io

    // ── Board ──────────────────────────────────────────────────────
    reg hb_r : u4 = 0
    on board_clk {
        hb_r <= hb_r + 1
    }
    led = hb_r[3]

    // ── Board → Core ───────────────────────────────────────────────
    let run_c    = sync(run, core_clk)
    let locked_c = sync(locked, core_clk)

    // ── Core ───────────────────────────────────────────────────────
    wire full  : bool  @Core
    wire ready : bool  @Core
    let ramp = Ramp { clk: core_clk, go: run_c && locked_c, ready: ready, full: full }
    let sc = Scaler {
        clk: core_clk,
        cfg_we: false, cfg_gain: 16,
        in_s: ramp.s, in_v: ramp.v,
    }
    ready = sc.ready

    reg done_r : bool = false
    on core_clk {
        done_r <= ramp.done && sc.idle
    }

    // ── Core → Io ──────────────────────────────────────────────────
    wire pop : bool @Io
    let fifo = AsyncFifo<Scaled, 8> {
        wr_clk: core_clk, wr_data: sc.out_s, wr_en: sc.out_v,
        rd_clk: io_clk, rd_en: pop,
    }
    full = fifo.wr_full
    let done_io = sync(done_r, io_clk)

    // ── Io ─────────────────────────────────────────────────────────
    let tx = FrameTx { clk: io_clk, empty: fifo.rd_empty, data: fifo.rd_data }
    pop      = tx.pop
    tx_byte  = tx.tx_byte
    tx_valid = tx.tx_valid
    frames   = tx.frames
    sum      = tx.sum
    done     = done_io && fifo.rd_empty && tx.idle
}

pub module ClockedTop {
    in  osc      : clock @Board
    in  rst_n    : reset(sync, active_low)
    in  run      : bool  @Board
    out led      : bool  @Board
    out tx_byte  : u8    @Io
    out tx_valid : bool  @Io
    out frames   : u8    @Io
    out sum      : u16   @Io
    out done     : bool  @Io

    let pll = ClkWiz { refclk: osc }
    let fab = Fabric {
        board_clk: osc, core_clk: pll.core_clk, io_clk: pll.io_clk,
        rst_n: rst_n, run: run, locked: pll.locked,
    }
    led      = fab.led
    tx_byte  = fab.tx_byte
    tx_valid = fab.tx_valid
    frames   = fab.frames
    sum      = fab.sum
    done     = fab.done
}
