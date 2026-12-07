//! #614: the behaviours of the built-in primitives that docs/stdlib.md now
//! states, pinned in Verilator (`volt test`) and SymbiYosys (`volt verify`).
//! The maintainer decided (2026-12-07) to document today's circuits; if a
//! circuit changes, these tests break together with the sentence of
//! docs/stdlib.md they pin. Each `test` block names the sentence it checks.
//!
//! Both clocks of the wrapper see an edge in every `step` (equal rates).
//! The raw reset port `rst` feeds a two-stage synchronizer per clock
//! (ADR-0065): the primitives see an asserted `rst` one edge after it is
//! set, and a release two edges after it is cleared. Combinational
//! outputs are read through output ports after a `step`.
//!
//! The expected values are the documented behaviour, measured in the
//! v0.1.14 primitive review (05c1f95a) and again on this branch; they are
//! not taken from the generated SystemVerilog. Without Verilator or
//! SymbiYosys the tests skip; the tool job requires them
//! (`VOLT_REQUIRE_TOOLS`, ADR-0079).

mod tools;

use std::path::{Path, PathBuf};
use std::process::Command;

use tools::Tool;

const DESIGN_AND_TESTS: &str = "\
domain Wd {
    clock = posedge
    reset = sync active_high
}
domain Rd {
    clock = posedge
    reset = sync active_high
}
module W {
    in  wclk    : clock @Wd
    in  rclk    : clock @Rd
    in  rst     : reset(sync, active_high)
    in  en      : bool @Wd
    in  clr     : bool @Wd
    in  sig     : bool @Wd
    in  p       : bool @Wd
    in  send    : bool @Wd
    in  d       : u8 @Wd
    in  addr    : bits<2> @Wd
    in  wr_en   : bool @Wd
    in  wr_data : u8 @Wd
    in  b_addr  : bits<2> @Wd
    in  b_wr_en : bool @Wd
    in  rd_addr : bits<2> @Rd
    out cnt     : bits<2> @Wd
    out ov      : bool @Wd
    out ris     : bool @Wd
    out rc      : u8 @Wd
    out pc      : u8 @Rd
    out pe      : u8 @Rd
    out busy    : bool @Wd
    out vld     : bool @Rd
    out hd      : u8 @Rd
    out hc      : u8 @Rd
    out r_rd    : u8 @Wd
    out a_rd    : u8 @Wd
    out b_rd    : u8 @Wd
    out x_rd    : u8 @Rd

    let k = Counter<2> { clk: wclk, enable: en, clear: clr }
    let e = EdgeDetect { clk: wclk, signal: sig }
    let s = PulseSync { src_clk: wclk, pulse_in: p, dst_clk: rclk }
    let h = HandshakeSync<u8> { src_clk: wclk, data_in: d, send: send, dst_clk: rclk }
    let r = Ram<u8, 4> { clk: wclk, addr: addr, wr_data: wr_data, wr_en: wr_en }
    let m = DualPortRam<u8, 4> {
        clk: wclk,
        a_addr: addr, a_wr_data: wr_data, a_wr_en: wr_en,
        b_addr: b_addr, b_wr_data: wr_data + 1, b_wr_en: b_wr_en,
    }
    let x = AsyncDualPortRam<u8, 4> {
        wr_clk: wclk, wr_addr: addr, wr_data: wr_data, wr_en: wr_en,
        rd_clk: rclk, rd_addr: rd_addr,
    }

    // rcr: rising cycles seen by logic out of reset; pcr / per: cycles in
    // which pulse_out is high / its rising edges; hcr: cycles with valid.
    reg rcr : u8 @Wd = 0
    reg pcr : u8 @Rd = 0
    reg per : u8 @Rd = 0
    reg pq  : bool @Rd = false
    reg hcr : u8 @Rd = 0
    on wclk {
        if e.rising { rcr <= rcr + 1 }
    }
    on rclk {
        pq <= s.pulse_out
        if s.pulse_out { pcr <= pcr + 1 }
        if s.pulse_out && !pq { per <= per + 1 }
        if h.valid { hcr <= hcr + 1 }
    }
    cnt = k.count
    ov = k.overflow
    ris = e.rising
    rc = rcr
    pc = pcr
    pe = per
    busy = h.busy
    vld = h.valid
    hd = h.data_out
    hc = hcr
    r_rd = r.rd_data
    a_rd = m.a_rd_data
    b_rd = m.b_rd_data
    x_rd = x.rd_data
}

// Counter: a clear never raises overflow; with the count at all ones,
// clear and enable together give count 0 and overflow 0. The wrap from
// all ones under enable alone pulses overflow for one cycle.
test \"counter_clear_and_enable_at_all_ones\" {
    let dut = W { };
    dut.en = true;
    step(3);
    assert_eq(dut.cnt, 3);
    dut.clr = true;
    step(1);
    assert_eq(dut.cnt, 0);
    assert_eq(dut.ov, false);
    dut.clr = false;
    step(3);
    assert_eq(dut.cnt, 3);
    step(1);
    assert_eq(dut.cnt, 0);
    assert_eq(dut.ov, true);
    step(1);
    assert_eq(dut.ov, false);
}

// EdgeDetect: the history register resets to 0; with signal high through
// reset, rising is 1 while reset lasts and in the first cycle after the
// release, so the logic out of reset counts one rising pulse although
// signal never rose.
test \"edgedetect_signal_high_through_reset\" {
    let dut = W { };
    dut.sig = true;
    step(3);
    assert_eq(dut.rc, 1);
    assert_eq(dut.ris, false);
    dut.rst = true;
    step(2);
    assert_eq(dut.ris, true);
    step(2);
    assert_eq(dut.ris, true);
    assert_eq(dut.rc, 0);
    dut.rst = false;
    step(1);
    assert_eq(dut.ris, true);
    step(1);
    assert_eq(dut.ris, true);
    step(1);
    assert_eq(dut.ris, false);
    step(5);
    assert_eq(dut.rc, 1);
}

// Ram and DualPortRam (both ports) drop a write while reset is asserted;
// AsyncDualPortRam's write port has no reset and writes.
test \"ram_writes_during_reset\" {
    let dut = W { };
    dut.addr = 1;
    dut.b_addr = 2;
    dut.rd_addr = 1;
    dut.wr_en = true;
    dut.b_wr_en = true;
    dut.wr_data = 10;
    step(1);
    dut.wr_en = false;
    dut.b_wr_en = false;
    step(1);
    assert_eq(dut.r_rd, 10);
    assert_eq(dut.a_rd, 10);
    assert_eq(dut.b_rd, 11);
    assert_eq(dut.x_rd, 10);
    dut.rst = true;
    step(1);
    dut.wr_en = true;
    dut.b_wr_en = true;
    dut.wr_data = 20;
    step(2);
    dut.wr_en = false;
    dut.b_wr_en = false;
    dut.rst = false;
    step(4);
    assert_eq(dut.r_rd, 10);
    assert_eq(dut.a_rd, 10);
    assert_eq(dut.b_rd, 11);
    assert_eq(dut.x_rd, 20);
}

// PulseSync: every source cycle with pulse_in high flips the toggle. At
// equal rates, pulse_in high for two cycles gives pulse_out high for two
// cycles with one rising edge.
test \"pulsesync_two_cycle_input\" {
    let dut = W { };
    dut.p = true;
    step(2);
    dut.p = false;
    step(8);
    assert_eq(dut.pc, 2);
    assert_eq(dut.pe, 1);
}

// PulseSync: a destination that samples every flip loses no pulse; at
// equal rates two pulses one cycle apart arrive as two pulses.
test \"pulsesync_pulses_one_cycle_apart\" {
    let dut = W { };
    dut.p = true;
    step(1);
    dut.p = false;
    step(1);
    dut.p = true;
    step(1);
    dut.p = false;
    step(8);
    assert_eq(dut.pc, 2);
    assert_eq(dut.pe, 2);
}

// HandshakeSync at equal rates: valid and the new data_out come on the
// 3rd edge after the accepting edge, valid for one cycle; busy stays high
// for 11 cycles.
test \"handshake_timing\" {
    let dut = W { };
    dut.send = true;
    dut.d = 11;
    step(1);
    dut.send = false;
    assert_eq(dut.busy, true);
    step(2);
    assert_eq(dut.vld, false);
    step(1);
    assert_eq(dut.vld, true);
    assert_eq(dut.hd, 11);
    step(1);
    assert_eq(dut.vld, false);
    step(6);
    assert_eq(dut.busy, true);
    step(1);
    assert_eq(dut.busy, false);
    step(10);
    assert_eq(dut.hc, 1);
    assert_eq(dut.hd, 11);
}

// HandshakeSync: a send while busy is dropped without a trace; data_out
// holds the value of the one transfer.
test \"handshake_send_while_busy\" {
    let dut = W { };
    dut.send = true;
    dut.d = 11;
    step(1);
    assert_eq(dut.busy, true);
    dut.d = 22;
    step(1);
    dut.send = false;
    step(20);
    assert_eq(dut.hc, 1);
    assert_eq(dut.hd, 11);
    assert_eq(dut.busy, false);
}

// HandshakeSync: with send held high, transfers repeat every 12 cycles at
// equal rates, and each carries the data_in of its own accepting edge.
test \"handshake_send_held_high\" {
    let dut = W { };
    dut.send = true;
    dut.d = 5;
    step(4);
    assert_eq(dut.vld, true);
    assert_eq(dut.hd, 5);
    dut.d = 6;
    step(11);
    assert_eq(dut.vld, false);
    step(1);
    assert_eq(dut.vld, true);
    assert_eq(dut.hd, 6);
    step(18);
    dut.send = false;
    step(20);
    assert_eq(dut.hc, 3);
    assert_eq(dut.hd, 6);
}
";

/// The test names of `DESIGN_AND_TESTS`, each with the item of #614 it pins.
const PINNED: &[(&str, &str)] = &[
    ("counter_clear_and_enable_at_all_ones", "#614 item 1"),
    ("edgedetect_signal_high_through_reset", "#614 item 2"),
    ("ram_writes_during_reset", "#614 item 3"),
    ("pulsesync_two_cycle_input", "#614 item 4"),
    ("pulsesync_pulses_one_cycle_apart", "#614 item 4"),
    ("handshake_timing", "#614 item 5"),
    ("handshake_send_while_busy", "#614 item 5"),
    ("handshake_send_held_high", "#614 item 5"),
];

/// One module per dual-clock primitive, holding nothing but it (#614 item 6).
const DUAL_CLOCK: &str = "\
domain Wd {
    clock = posedge
    reset = sync active_high
}
domain Rd {
    clock = posedge
    reset = sync active_high
}
module PAf {
    in wclk : clock @Wd
    in rclk : clock @Rd
    in rst : reset(sync, active_high)
    in we : bool @Wd
    in d : u8 @Wd
    in re : bool @Rd
    out q : u8 @Rd
    let f = AsyncFifo<u8, 4> { wr_clk: wclk, wr_data: d, wr_en: we, rd_clk: rclk, rd_en: re }
    q = f.rd_data
}
module PHs {
    in wclk : clock @Wd
    in rclk : clock @Rd
    in rst : reset(sync, active_high)
    in send : bool @Wd
    in d : u8 @Wd
    out q : u8 @Rd
    let h = HandshakeSync<u8> { src_clk: wclk, data_in: d, send: send, dst_clk: rclk }
    q = h.data_out
}
module PPs {
    in wclk : clock @Wd
    in rclk : clock @Rd
    in rst : reset(sync, active_high)
    in p : bool @Wd
    out o : bool @Rd
    let s = PulseSync { src_clk: wclk, pulse_in: p, dst_clk: rclk }
    o = s.pulse_out
}
module PAd {
    in wclk : clock @Wd
    in rclk : clock @Rd
    in rst : reset(sync, active_high)
    in wa : bits<2> @Wd
    in we : bool @Wd
    in d : u8 @Wd
    in ra : bits<2> @Rd
    out q : u8 @Rd
    let x = AsyncDualPortRam<u8, 4> { wr_clk: wclk, wr_addr: wa, wr_data: d, wr_en: we, rd_clk: rclk, rd_addr: ra }
    q = x.rd_data
}
";

fn volt() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_volt"));
    cmd.env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1");
    cmd
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-stdlib-doc-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    dir
}

fn output_text(output: &std::process::Output) -> String {
    format!(
        "{}\n--- stderr\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn documented_single_and_dual_clock_behaviours_hold_in_simulation() {
    if tools::require(Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir("sim");
    std::fs::write(dir.join("prims_test.volt"), DESIGN_AND_TESTS).expect("yaz");
    let output = volt()
        .current_dir(&dir)
        .args(["test", "prims_test.volt", "--target-dir", "build"])
        .output()
        .expect("volt test");
    let out = output_text(&output);
    let _ = std::fs::remove_dir_all(&dir);
    for (name, item) in PINNED {
        assert!(
            out.contains(&format!("test {name} ... ok")),
            "{item}: {name} did not pass\n{out}"
        );
    }
    assert!(
        out.contains(&format!(
            "test result: ok. {} passed; 0 failed",
            PINNED.len()
        )),
        "{out}"
    );
    assert_eq!(output.status.code(), Some(0), "{out}");
}

/// `volt verify --mode <mode>` on `top.volt` in `dir`; (exit code, output).
fn verify(sby: &Path, dir: &Path, mode: &str) -> (Option<i32>, String) {
    let output = volt()
        .args(["verify", "--mode", mode, "-j", "1", "--target-dir"])
        .arg(dir.join("build"))
        .arg(dir.join("top.volt"))
        .env("VOLT_SBY", sby)
        .output()
        .expect("volt verify");
    (output.status.code(), output_text(&output))
}

#[test]
fn dual_clock_primitive_contracts_pass_bmc_and_are_not_proven_by_prove() {
    // docs/stdlib.md, "CDC primitifleri": the invariants of AsyncFifo,
    // HandshakeSync and PulseSync pass bmc and end in E5002 (exit 7) under
    // --mode prove at the default depth; AsyncDualPortRam's are proven.
    let Some(sby) = tools::require(Tool::Sby) else {
        return;
    };
    let dir = temp_dir("prove");
    std::fs::write(dir.join("top.volt"), DUAL_CLOCK).expect("yaz");

    let (code, out) = verify(&sby, &dir, "bmc");
    assert_eq!(code, Some(0), "bmc:\n{out}");

    let (code, out) = verify(&sby, &dir, "prove");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, Some(7), "prove:\n{out}");
    for property in ["PAf.f_inv_0", "PHs.h_inv_0", "PPs.s_inv_0"] {
        assert!(
            out.contains(&format!("{property}  E5002 not proven")),
            "prove: {property}\n{out}"
        );
    }
    assert!(
        out.contains("PAd (3 properties) ... ok"),
        "prove: PAd\n{out}"
    );
    assert!(
        out.contains("Result 0 of 10 properties failed, 3 not proven"),
        "prove:\n{out}"
    );
}
