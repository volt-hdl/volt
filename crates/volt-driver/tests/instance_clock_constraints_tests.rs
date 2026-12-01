//! #514 (ADR-0157): a clock output of an instance (`p.c0`, an extern PLL)
//! in the constraint files of the module that declares the instance.
//!
//! The domain of `p.c0` comes from domain inference
//! (docs/spec/domain-inference.md K8c, ADR-0150). Expected lines are from
//! ADR-0065 sec. 4.2 and docs/spec/cli-contract.md (constraint table), by
//! hand: in the targeted `.xdc` the path into a synchronizer's stage 0
//! is `set_max_delay -datapath_only T`, a gray pointer adds
//! `set_bus_skew ... T`; the generic `.sdc` writes
//! `set_max_delay -ignore_clock_latency T` for a gray pointer and
//! `set_false_path` for a 1-bit `sync()`. T is the period of the source
//! clock: Core 100 MHz is 10.000 ns, Io 25 MHz 40.000 ns, Osc 50 MHz
//! 20.000 ns. ADR-0157: a PLL clock gets no `create_clock` in the parent's
//! files (no clock on a pin, #494), its period bounds the bridges clocked
//! by it, and W0022 names it. A clock buffer's output in the domain of its
//! input (`out o : clock @i`) is that input clock.
//!
//! Before the fix, every bridge clocked by a PLL clock was `? -> ?` and
//! `set_false_path` in the parent's files, `set_bus_skew` was lost, and no
//! diagnostic named the clock (#514); a bridge whose source ran on a clock
//! buffer's output was `? -> cclk` and `set_false_path` too.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("volt-514-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dizini");
        Dir(dir)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let p = self.0.join(name);
        std::fs::write(&p, text).expect("kaynak yazılmalı");
        p
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `volt build --emit=sdc,xdc [extra] <file>` into `dir/build`.
struct Built {
    stderr: String,
    target: PathBuf,
}

impl Built {
    fn file(&self, module: &str, ext: &str) -> String {
        let p = self
            .target
            .join("constraints")
            .join(format!("{module}.{ext}"));
        std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{} okunmalı: {e}", p.display()))
    }

    /// W0022 ana iletileri, sırayla.
    fn w0022(&self) -> Vec<&str> {
        self.stderr
            .lines()
            .filter_map(|l| l.strip_prefix("warning[W0022]: "))
            .collect()
    }
}

fn build(dir: &Dir, file: &Path, extra: &[&str]) -> Built {
    let target = dir.0.join("build");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .args([
            "--lang",
            "en",
            "build",
            "--color",
            "never",
            "--emit=sdc,xdc",
        ])
        .args(extra)
        .arg("--target-dir")
        .arg(&target)
        .arg(file)
        .current_dir(&dir.0)
        .env_remove("VOLT_MANIFEST_DIR")
        .output()
        .expect("volt çalışmalı");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success(), "{}: {stderr}", file.display());
    Built { stderr, target }
}

/// Bir köprünün yorum satırı ve kural satırları (bir sonraki yorum
/// satırına kadar), `set_property` hariç.
fn bridge<'a>(text: &'a str, header: &str) -> Vec<&'a str> {
    let mut lines = text.lines().skip_while(|l| *l != header);
    assert_eq!(lines.next(), Some(header), "{header} yok:\n{text}");
    lines
        .take_while(|l| !l.starts_with('#') && !l.is_empty())
        .filter(|l| !l.starts_with("set_property"))
        .collect()
}

/// Çocuğun kendi dosyasındaki bir köprü kuralının ebeveyndeki biçimi:
/// hücre adları `<örnek>/` önekiyle.
fn prefixed(line: &str, inst: &str) -> String {
    line.replace("{", &format!("{{{inst}/"))
}

fn real_bug() -> PathBuf {
    root().join("tests/real_bugs/514_instance_clock_bridge.volt")
}

#[test]
fn issue_514_pll_clock_bridges_are_bounded_in_the_parent_files() {
    let dir = Dir::new("rb");
    let b = build(&dir, &real_bug(), &[]);
    let top = b.file("Top", "xdc");
    let fabric = b.file("Fabric", "xdc");
    // Top's bridges are Fabric's own bounds, with the `fab/` prefix.
    let fifo = bridge(&top, "# AsyncFifo 'fab/f': p.c0 -> p.c1");
    assert_eq!(
        fifo,
        [
            "set_max_delay -datapath_only 40.000 -from [get_cells {fab/f_rgray_reg*}] -to [get_cells {fab/f_rgray_s0_reg*}]",
            "set_bus_skew -from [get_cells {fab/f_rgray_reg*}] -to [get_cells {fab/f_rgray_s0_reg*}] 40.000",
            "set_max_delay -datapath_only 10.000 -from [get_cells {fab/f_wgray_reg*}] -to [get_cells {fab/f_wgray_s0_reg*}]",
            "set_bus_skew -from [get_cells {fab/f_wgray_reg*}] -to [get_cells {fab/f_wgray_s0_reg*}] 10.000",
            "set_false_path -from [get_cells {fab/f_mem_reg*}] -to [get_cells {fab/f_rd_data_reg*}]",
        ]
    );
    let own: Vec<String> = bridge(&fabric, "# AsyncFifo 'f': core_clk -> io_clk")
        .iter()
        .map(|l| prefixed(l, "fab"))
        .collect();
    assert_eq!(fifo, own, "Top'un FIFO sınırları Fabric'inkiyle aynı");
    let done = bridge(&top, "# sync 'fab/sync_done_r': p.c0 -> p.c1");
    assert_eq!(
        done,
        ["set_max_delay -datapath_only 10.000 -from [get_cells {fab/done_r_reg*}] -to [get_cells {fab/sync_done_r_stage0_reg*}]"]
    );
    let own: Vec<String> = bridge(&fabric, "# sync 'sync_done_r': core_clk -> io_clk")
        .iter()
        .map(|l| prefixed(l, "fab"))
        .collect();
    assert_eq!(done, own);

    // The generic .sdc: gray pointers bounded, the 1-bit sync() a false path.
    let sdc = b.file("Top", "sdc");
    assert_eq!(
        bridge(&sdc, "# AsyncFifo 'fab/f': p.c0 -> p.c1")[..2],
        [
            "set_max_delay -ignore_clock_latency 40.000 -from [get_cells {fab/f_rgray_reg*}] -to [get_cells {fab/f_rgray_s0_reg*}]",
            "set_max_delay -ignore_clock_latency 10.000 -from [get_cells {fab/f_wgray_reg*}] -to [get_cells {fab/f_wgray_s0_reg*}]",
        ]
    );
    assert_eq!(
        bridge(&sdc, "# sync 'fab/sync_done_r': p.c0 -> p.c1"),
        ["set_false_path -from [get_cells {fab/done_r_reg*}] -to [get_cells {fab/sync_done_r_stage0_reg*}]"]
    );

    // No clock on a pin (#494): the PLL clocks are named, not created.
    for text in [&top, &sdc] {
        let creates: Vec<&str> = text
            .lines()
            .filter(|l| l.starts_with("create_clock"))
            .collect();
        assert_eq!(
            creates,
            ["create_clock -name osc -period 20.000 [get_ports osc]"]
        );
        assert!(text.contains(
            "# p.c0: domain 'Core', 100000000 Hz -- instance clock output p/c0, no create_clock here (W0022)\n"
        ));
        assert!(text.contains(
            "# p.c1: domain 'Io', 25000000 Hz -- instance clock output p/c1, no create_clock here (W0022)\n"
        ));
        assert!(text.contains("# fab/rst_sync_core_clk: rst -> p.c0 (2 stages)\n"));
    }
    assert_eq!(
        b.w0022(),
        [
            "instance clock 'p.c0' gets no create_clock in the constraint files of 'Top'",
            "instance clock 'p.c1' gets no create_clock in the constraint files of 'Top'",
        ],
        "{}",
        b.stderr
    );
}

#[test]
fn issue_514_w0022_says_where_the_pll_clock_is_defined() {
    let dir = Dir::new("w0022");
    let b = build(&dir, &real_bug(), &[]);
    for (clock, domain, hz) in [("p.c0", "Core", 100_000_000), ("p.c1", "Io", 25_000_000)] {
        let pin = clock.replace('.', "/");
        for want in [
            format!("clock of domain '{domain}' ({hz} Hz); bridges clocked by it get its period"),
            format!(
                "reason: a register without a defined clock is not timed; in the files of 'Top' the timing tool leaves the paths between registers on '{clock}' unconstrained"
            ),
            format!(
                "help: Volt has no way to do this today: it writes create_clock on ports, not on the pin of an instance. Time the registers on '{clock}' with the constraint files of 'Fabric', where it is a clock port, or add a create_clock on pin '{pin}' to a constraint file of your own"
            ),
        ] {
            assert!(b.stderr.contains(&want), "{want}\n---\n{}", b.stderr);
        }
    }
    assert_eq!(b.stderr.matches("frequency declared here").count(), 2);
}

#[test]
fn issue_514_clock_groups_style_names_no_pll_clock() {
    let dir = Dir::new("groups");
    let b = build(&dir, &real_bug(), &["--sdc-style=clock-groups"]);
    for ext in ["sdc", "xdc"] {
        let top = b.file("Top", ext);
        // One clock port gets a create_clock: no group, and no
        // get_clocks of a clock the file does not define.
        assert!(!top.contains("set_clock_groups"), "{top}");
        assert!(!top.contains("fewer than two clocks"), "{top}");
        assert!(!top.contains("get_clocks"), "{top}");
        assert!(top.contains("# AsyncFifo 'fab/f': p.c0 -> p.c1\n"), "{top}");
    }
}

const FRAME: &str = "
extern module Pll {
    in  refclk : clock @Osc
    out c0     : clock @Core
    out c1     : clock @Io
}

module Fabric {
    in  core_clk : clock @Core
    in  io_clk   : clock @Io
    in  rst      : reset(sync, active_high)
    in  d        : u8 @Core
    in  v        : bool @Core
    out q        : u8 @Io
    out done     : bool @Io
    out late     : bool @Io

    reg n : u8 = 0
    reg done_r : bool = false
    on core_clk {
        n <= n + 1
        done_r <= n == 255
    }
    wire pop : bool @Io
    let f = AsyncFifo<u8, 8> { wr_clk: core_clk, wr_data: d, wr_en: v, rd_clk: io_clk, rd_en: pop }
    pop = !f.rd_empty
    reg o : u8 = 0
    on io_clk { o <= f.rd_data }
    q = o
    done = sync(done_r, io_clk)
    let full = n == 128
    late = sync(full, io_clk)
}

pub module Top {
    in  osc  : clock @Osc
    in  rst  : reset(sync, active_high)
    in  d    : u8 @Core
    in  v    : bool @Core
    out q    : u8 @Io
    out done : bool @Io
    out late : bool @Io
    let p = Pll { refclk: osc }
    let fab = Fabric { core_clk: p.c0, io_clk: p.c1, rst: rst, d: d, v: v }
    q = fab.q
    done = fab.done
    late = fab.late
}
";

/// The PLL's Core domain has no frequency: the bridges whose source runs on
/// p.c0 stay `set_false_path` (cli-contract.md: no source period), and the
/// warning is the domain's W0022, as before; p.c1 (Io, 25 MHz) bounds the
/// read pointer.
#[test]
fn frequency_less_pll_clock_keeps_its_false_paths_and_the_domain_warning() {
    let dir = Dir::new("nofreq");
    let src = format!(
        "domain Osc  {{ clock = posedge, reset = sync active_high, frequency = 50.mhz }}\n\
         domain Core {{ clock = posedge, reset = sync active_high }}\n\
         domain Io   {{ clock = posedge, reset = sync active_high, frequency = 25.mhz }}\n{FRAME}"
    );
    let file = dir.write("nofreq.volt", &src);
    let b = build(&dir, &file, &[]);
    let top = b.file("Top", "xdc");
    assert!(
        top.contains("# p.c0: domain 'Core' has no frequency -- no create_clock (W0022)\n"),
        "{top}"
    );
    assert!(
        top.contains(
            "# AsyncFifo 'fab/f': p.c0 -> p.c1\n\
             set_max_delay -datapath_only 40.000 -from [get_cells {fab/f_rgray_reg*}] -to [get_cells {fab/f_rgray_s0_reg*}]\n\
             set_bus_skew -from [get_cells {fab/f_rgray_reg*}] -to [get_cells {fab/f_rgray_s0_reg*}] 40.000\n\
             # source clock 'p.c0' has no frequency (W0022) -- set_false_path instead of set_max_delay\n\
             set_false_path -from [get_cells {fab/f_wgray_reg*}] -to [get_cells {fab/f_wgray_s0_reg*}]\n"
        ),
        "{top}"
    );
    assert!(top.contains(
        "# source clock 'p.c0' has no frequency (W0022) -- set_false_path instead of set_max_delay\n\
         set_false_path -from [get_cells {fab/done_r_reg*}] -to [get_cells {fab/sync_done_r_stage0_reg*}]\n"
    ));
    assert_eq!(
        b.w0022(),
        [
            "domain 'Core' has no frequency; no create_clock emitted for 'core_clk'",
            "instance clock 'p.c1' gets no create_clock in the constraint files of 'Top'",
        ],
        "{}",
        b.stderr
    );
}

/// A `sync()` whose source is a `let` names its source clock with
/// `-from [get_clocks ...]`; a PLL clock gets no create_clock in Top's
/// files, so `-datapath_only` (which needs a `-from`) cannot be written
/// there: the bridge stays a false path with its reason. Fabric's own file
/// bounds it with `-from [get_clocks core_clk]`.
#[test]
fn let_source_on_a_pll_clock_stays_a_false_path_with_its_reason() {
    let dir = Dir::new("let");
    let src = format!(
        "domain Osc  {{ clock = posedge, reset = sync active_high, frequency = 50.mhz }}\n\
         domain Core {{ clock = posedge, reset = sync active_high, frequency = 100.mhz }}\n\
         domain Io   {{ clock = posedge, reset = sync active_high, frequency = 25.mhz }}\n{FRAME}"
    );
    let file = dir.write("let.volt", &src);
    let b = build(&dir, &file, &[]);
    assert_eq!(
        bridge(&b.file("Fabric", "xdc"), "# sync 'sync_full': core_clk -> io_clk"),
        ["set_max_delay -datapath_only 10.000 -from [get_clocks core_clk] -to [get_cells {sync_full_stage0_reg*}]"]
    );
    let top = b.file("Top", "xdc");
    assert!(
        top.contains(
            "# sync 'fab/sync_full': p.c0 -> p.c1\n\
             # source clock 'p.c0' gets no create_clock here (W0022) -- set_false_path instead of set_max_delay\n\
             set_false_path -to [get_cells {fab/sync_full_stage0_reg*}]\n"
        ),
        "{top}"
    );
}

/// a06b: the clock buffer's output is in the domain of its input
/// (`out o : clock @i`, ADR-0150), the board clock osc: the bridge from a
/// register on it is bounded by osc's period, and nothing is new to warn
/// about.
#[test]
fn clock_buffer_output_is_the_clock_of_its_input() {
    let dir = Dir::new("buf");
    let file = dir.write(
        "buf.volt",
        "domain Osc  { clock = posedge, reset = none, frequency = 50.mhz }
domain Core { clock = posedge, reset = none, frequency = 100.mhz }

extern module Bufg {
    in  i : clock
    out o : clock @i
}

module Child {
    in  clk  : clock @Osc
    in  cclk : clock @Core
    in  d    : bool @Osc
    out q    : bool @Core
    reg r : bool = false
    on clk { r <= d }
    q = sync(r, cclk)
}

pub module Top {
    in  osc  : clock @Osc
    in  cclk : clock @Core
    in  d    : bool @Osc
    out q    : bool @Core
    let b = Bufg { i: osc }
    let c = Child { clk: b.o, cclk: cclk, d: d }
    q = c.q
}
",
    );
    let b = build(&dir, &file, &[]);
    let top = b.file("Top", "xdc");
    assert_eq!(
        bridge(&top, "# sync 'c/sync_r': osc -> cclk"),
        ["set_max_delay -datapath_only 20.000 -from [get_cells {c/r_reg*}] -to [get_cells {c/sync_r_stage0_reg*}]"]
    );
    assert!(!top.contains("instance clock"), "{top}");
    assert!(b.w0022().is_empty(), "{}", b.stderr);
}

/// The PLL inside a child (Mid), its clock bound to Mid's child (Leaf):
/// Top's files reach it through Mid (`mid/p.c0`, pin `mid/p/c0`); one
/// W0022 names the module that declares the instance.
#[test]
fn pll_inside_a_child_is_named_with_its_path_in_the_top_files() {
    let dir = Dir::new("nested");
    let file = dir.write(
        "nested.volt",
        "domain Osc  { clock = posedge, reset = none, frequency = 50.mhz }
domain Core { clock = posedge, reset = none, frequency = 100.mhz }

extern module Pll {
    in  refclk : clock @Osc
    out c0     : clock @Core
}

module Leaf {
    in  clk  : clock @Core
    in  oclk : clock @Osc
    out q    : bool @Osc
    reg n : u8 = 0
    reg hit : bool = false
    on clk {
        n <= n + 1
        hit <= n == 255
    }
    q = sync(hit, oclk)
}

module Mid {
    in  osc : clock @Osc
    out q   : bool @Osc
    let p = Pll { refclk: osc }
    let leaf = Leaf { clk: p.c0, oclk: osc }
    q = leaf.q
}

pub module Top {
    in  osc : clock @Osc
    out q   : bool @Osc
    let mid = Mid { osc: osc }
    q = mid.q
}
",
    );
    let b = build(&dir, &file, &[]);
    let top = b.file("Top", "xdc");
    assert!(
        top.contains("# mid/p.c0: domain 'Core', 100000000 Hz -- instance clock output mid/p/c0, no create_clock here (W0022)\n"),
        "{top}"
    );
    assert_eq!(
        bridge(&top, "# sync 'mid/leaf/sync_hit': mid/p.c0 -> osc"),
        ["set_max_delay -datapath_only 10.000 -from [get_cells {mid/leaf/hit_reg*}] -to [get_cells {mid/leaf/sync_hit_stage0_reg*}]"]
    );
    let mid = b.file("Mid", "xdc");
    assert_eq!(
        bridge(&mid, "# sync 'leaf/sync_hit': p.c0 -> osc"),
        ["set_max_delay -datapath_only 10.000 -from [get_cells {leaf/hit_reg*}] -to [get_cells {leaf/sync_hit_stage0_reg*}]"]
    );
    assert_eq!(
        b.w0022(),
        ["instance clock 'p.c0' gets no create_clock in the constraint files of 'Mid'"],
        "{}",
        b.stderr
    );
}
