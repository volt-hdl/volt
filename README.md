# Volt

An HDL where clock domain crossing bugs won't compile.

> **Status:** early-stage project (started 2026-09). Version 0.1.17 is the
> latest release; it makes no stability promise. Not used in production.
> No silicon. See [Limitations](#limitations).

**Already have a SystemVerilog project?** You can start with one module:
a Volt module compiles to a SystemVerilog module that drops into your
design, and if you stop using Volt, the generated SystemVerilog stays in
your project ([how to start](https://volthdl.org/cookbook/existing-project.html),
[what you keep](#existing-systemverilog-in-both-directions)).

![A terminal: volt check reports error E3001 on crossing.volt, the sync() line from its help line is added in nano, and volt check reports 0 errors](demo/cdc-demo.gif)

The recording above, as text. `crossing.volt` passes a register from the
fast clock domain to the slow one without a synchronizer
([the code](demo/crossing.volt), from the book's
[clock domain crossing chapter](https://volthdl.org/tour/cdc-error.html)):

```sh
volt check crossing.volt
```

```text
    Checking crossing.volt
error[E3001]: direct assignment between clock domains
   ┌─ crossing.volt:27:9
   │
 3 │ domain Fast {
   │        ---- source @Fast defined here
   ·
 8 │ domain Slow {
   │        ---- destination @Slow defined here
   ·
27 │         led_r <= pressed_r
   │         ^^^^^    --------- @Fast
   │         │         
   │         @Slow
   │
   = reason: the destination register may sample the source signal during an unstable window (metastability)
   = note: for multi-bit data, AsyncFifo may be safer
   = help: sync() is written at module level: add 'let pressed_r_sync = sync(pressed_r, slow_clk)' above this block and read the synchronized name here
   = for more: volt explain E3001


    Finished 0.00s
      Result 1 error(s), 0 warning(s)
```

Exit code 1. The fix is the line from the help message, and the
synchronized name in the slow domain:

```diff
     }
 
+    let pressed_r_sync = sync(pressed_r, slow_clk)
+
     reg led_r : bool = false
     on slow_clk {
-        led_r <= pressed_r
+        led_r <= pressed_r_sync
     }
```

```sh
volt check crossing.volt
```

```text
    Checking crossing.volt
    Finished 0.00s
      Result 0 error(s), 0 warning(s)
       Next: volt build crossing.volt   (emit SystemVerilog)
```

Recorded from a script, with `volt` built from this repository
([how](book/CONTRIBUTING-BOOK.md#the-readme-demo)).

![CI](https://github.com/volt-hdl/volt/actions/workflows/ci.yml/badge.svg)
[![coverage](https://codecov.io/gh/volt-hdl/volt/graph/badge.svg)](https://codecov.io/gh/volt-hdl/volt)
![tests](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fraw.githubusercontent.com%2Fvolt-hdl%2Fvolt%2Fmain%2F.github%2Fbadges.json&query=%24.tests&label=tests&color=brightgreen)
![diagnostics](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fraw.githubusercontent.com%2Fvolt-hdl%2Fvolt%2Fmain%2F.github%2Fbadges.json&query=%24.diagnostic_codes&label=diagnostic%20codes&color=blue)
![license](https://img.shields.io/badge/license-Apache--2.0_OR_MIT-blue)

Volt has a Rust-like syntax and compiles to readable SystemVerilog. Clock
domains are part of the type system: a signal crossing from one domain to
another without a synchronizer is a compile error, not a silicon bug.

## The problem

SystemVerilog compiles this without a single warning:

```systemverilog
always_ff @(posedge slow_clk)
    slow_reg <= fast_signal;   // compiles fine
```

If `fast_signal` comes from another clock domain, this bug usually stays
invisible through simulation and surfaces in silicon as intermittent
metastability failures.

`tests/ui/fail/01_cdc_violation.volt` assigns a signal from domain `@Fast`
to a port in domain `@Slow` without a synchronizer. `volt build` rejects it:

```sh
volt build tests/ui/fail/01_cdc_violation.volt
```

The output, copied verbatim, with two `W1001` unused-port warnings
omitted:

```text
   Compiling tests/ui/fail/01_cdc_violation.volt
error[E3001]: direct assignment between clock domains
   ┌─ tests/ui/fail/01_cdc_violation.volt:21:5
   │
 5 │ domain Fast {
   │        ---- source @Fast defined here
   ·
10 │ domain Slow {
   │        ---- destination @Slow defined here
   ·
21 │     slow_data = fast_data
   │     ^^^^^^^^^   --------- @Fast
   │     │
   │     @Slow
   │
   = reason: the destination register may sample the source signal during an unstable window (metastability)
   = note: for multi-bit data, AsyncFifo may be safer
   = help: synchronize into the target domain with sync(): dest = sync(src, <clock of Slow>)
   = for more: volt explain E3001


     Error: build failed due to 1 error(s), 2 warning(s)
```

The build exits with code 1 and no SystemVerilog is produced. The fix is an
explicit bridge, `slow_data = sync(fast_data, slow_clk)`, which compiles to
a source-capture register plus a two-flop synchronizer in the target domain.
Single-clock modules need no domain annotations at all
([`tests/fixtures/counter.volt`](tests/fixtures/counter.volt)).

## Existing SystemVerilog, in both directions

**If you stop using Volt, the generated SystemVerilog stays with you.**
`volt build` writes one SystemVerilog module per Volt module, under the
same name. Ports, registers and `let` signals keep their Volt names,
`///` doc comments become `//` comments, registers are `always_ff` blocks
with explicit widths, and a generated synchronizer carries a comment
naming the crossing. The files need no Volt package, include or runtime:
Verilator 5.054, given the generated `PressCounter.sv` of the book example
below and the SystemVerilog module it uses, reports nothing with
`--lint-only -Wall`, and a hand-written SystemVerilog testbench drives it
by its port names. The file header names the `.volt` source. Two kinds of
comment point back to a source line: the expansion of a `fn` call
(`// next(count_r) — counter.volt:32` in the `Counter.sv` of `volt new`)
and, in the `.sva` file of `--emit=sva`, each contract property
(`// invariant from counter.volt:25`). Registers, `on` blocks and
assignments carry no line reference.

**You can start with one module.** A Volt module drops into a
SystemVerilog design like any other module, with one port you did not
write: the reset `rst`, which Volt adds for a clock domain with a reset
(the default domain has one). In the other direction, an existing SystemVerilog module is used
from Volt with `extern module` and `@source("rtl/x.sv")`, and `volt test`
simulates the two together. Limits: Volt does not read the SystemVerilog
file (a port mismatch is reported by Verilator, not by `volt check`),
an `extern` takes no parameters (a parameterized module runs with its
defaults, or behind a small wrapper), no reset port is added to an
`extern`, `volt build` does not copy the SystemVerilog file, and an
`extern` cannot be named like a standard library module (`E1016`; a
SystemVerilog module with such a name goes behind a wrapper). A worked
example, checked, tested and built:
[Using Volt in an existing project](https://volthdl.org/cookbook/existing-project.html).
What the generated files need, which tools read them in CI, and the steps
to go on with the SystemVerilog alone:
[If you stop using Volt](https://volthdl.org/dev/exit.html).

## What Volt checks at compile time

Each row is a failing test in `tests/ui/fail/`; `volt build` on that file
exits with code 1 and the listed error.

| Check | Error | Example |
|---|---|---|
| Clock domain crossing without a synchronizer | `E3001` | [`01_cdc_violation.volt`](tests/ui/fail/01_cdc_violation.volt) |
| Pipeline alignment: combining values of different latency (`Delayed<T, N>`, opt-in with `@strict_timing`) | `E5010` | [`31_delay_mismatch.volt`](tests/ui/fail/31_delay_mismatch.volt) |
| Information flow: `secret` data reaching a `public` output | `E3009` | [`55_trust_leak.volt`](tests/ui/fail/55_trust_leak.volt) |
| Handshake protocol: `valid` derived combinationally from `ready` | `E4007` | [`52_handshake_protocol_violation.volt`](tests/ui/fail/52_handshake_protocol_violation.volt) |

The information-flow check, as `volt build tests/ui/fail/55_trust_leak.volt`
prints it (the error alone):

```text
error[E3009]: secret data flows to a public output
   ┌─ tests/ui/fail/55_trust_leak.volt:31:5
   │
 9 │     trust_level = secret
   │     -------------------- source trust level here
   ·
15 │     trust_level = public
   │     -------------------- destination trust level here
   ·
31 │     debug_out = key_r
   │     ^^^^^^^^^   ----- @SecureCore (secret)
   │     │
   │     @Debug (public)
   │
   = reason: information from a higher trust level cannot reach a lower one; this could leak key material
   = help: if intentional, use declassify(expr, "reason")
   = for more: volt explain E3009
```

Every diagnostic code has a long-form explanation built into the
compiler, in English and Turkish: `volt explain E3009`, `volt explain
E3009 --lang=tr`.

## A CPU that runs C

[`examples/riscv_core.volt`](examples/riscv_core.volt) is an RV32IM + Zicsr
single-cycle core with traps, one external interrupt and a memory-mapped
UART. [`examples/riscv_sw/`](examples/riscv_sw/) holds a freestanding C
program built with a stock GCC (`-march=rv32im_zicsr -O2`, no libc):

```c
int main(void)
{
    puts("Hello from Volt!\n");

    volatile int a = 7, b = 6, ten = 10;
    int c = a * b;                 /* MUL -> 42 */
    putchar('0' + c / ten);        /* DIV -> 4  */
    putchar('0' + c % ten);        /* REM -> 2  */
    putchar('\n');
    return 0;
}
```

The test loads the committed `hello.hex` into the simulated SoC, captures
the UART output byte by byte and checks it against `Hello from Volt!\n42\n`.
In `examples/`, with Verilator installed or with Docker running (Volt then
runs Verilator in a container by itself):

```sh
volt test riscv_core_test.volt
```

Output trimmed (the Docker note and the cover summary left out):

```text
   Compiling riscv_core_test.volt
running 59 tests
test reset_drives_pc_to_zero ... ok
test nop_advances_pc_by_four ... ok
...
test uart_status_readable ... ok
test hello_program_prints_greeting ... ok

test result: ok. 59 passed; 0 failed
```

The same test asserts `cycles == 913` and `instrs == 847`: the program
executes 847 instructions in 913 cycles, with no trap and no stray bus
access. `hello.hex` is committed, so no RISC-V toolchain is needed to run it.

## Formal verification

Contracts are part of the language: `requires`, `ensures`, `invariant`,
`cover`, and `prev(x, N)` for values from earlier cycles. `volt verify`
generates a model and an `.sby` script, runs SymbiYosys and maps the result
back to the source line. On Windows, with SymbiYosys run by Volt in
Docker:

```sh
volt verify tests/ui/pass/23_provable_invariant.volt
```

```text
   Verifying tests/ui/pass/23_provable_invariant.volt
note: VOLT_TOOL_BACKEND=docker; running SymbiYosys in Docker (hdlc/formal:all)
     [1/1] BoundedCounter (2 properties) ... ok (0.30s)
    Finished 1.47s
      Result 2 properties verified in 1.5s (16 jobs; bmc, depth 20)
```

A violated contract exits with code 6 and points at the contract, with a
counterexample VCD:

```sh
volt verify tests/ui/fail/24_violated_invariant.volt
```

Output trimmed (the header and the Docker note left out):

```text
     [1/1] LeakyCounter (3 properties) ... FAIL (0.20s)
error[E5001]: contract violated
   ┌─ tests/ui/fail/24_violated_invariant.volt:12:16
   │
12 │     invariant: count_r < 5
   │                ^^^^^^^^^^^ violated at cycle 7
   │
   = reason: the 'invariant' contract of module 'LeakyCounter' does not hold for every reachable state
   = counterexample: build\formal\leakycounter_cex.vcd
   = help: open the counterexample with 'gtkwave' or 'surfer'
   = for more: volt explain E5001


    Finished 1.25s
    Failures:
      LeakyCounter.inv_0  E5001 contract violated at cycle 7
      Result 1 of 3 properties failed in 1.2s (16 jobs; bmc, depth 20)
        Next: volt explain E5001   (how to read a counterexample)
```

Limits: `volt verify` needs SymbiYosys, Yosys and an SMT solver, installed
(Linux, or WSL on Windows) or run by Volt itself in Docker. The engine is
`smtbmc` (solver boolector by default; bitwuzla, yices or z3 with
`--engine`; the Docker image has no bitwuzla). Sequential properties are limited to `prev()`; there
are no sequences (`##`) and no liveness properties.

## Hardware/software bridge

An `@mmio` register map generates the AXI4-Lite slave in the RTL and the
matching drivers (`volt build --emit=rust,c,regmap,regmap-md`). From
[`tests/ui/pass/72_mmio_driver_generation.volt`](tests/ui/pass/72_mmio_driver_generation.volt):

```text
@mmio(base = 0x4001_0000, bus = AXI4Lite)
module PwmRegs {
    /// Duty threshold: pwm is high while count < duty.
    @reg(offset = 0x04, access = ReadWrite)
    duty : { value : u16, @reserved : bits<16> }
    ...
}
```

Selected lines of the generated `build/sw/pwm_regs.rs` (`no_std`):

```rust
impl PwmRegs {
    pub const BASE: usize = 0x4001_0000;
    pub const DUTY_OFFSET: usize = 0x04;
    pub const DUTY_MASK: u32 = 0x0000_FFFF;
    // ...
    pub fn control_enable(&self) -> bool {
        (self.read(Self::CONTROL_OFFSET) & 0x1) != 0
    }
    // ...
}
```

Limits: the bus is AXI4-Lite and registers are 32 bits wide. No SVD,
IP-XACT or UVM output.

## Other features

- `pipeline(N)` blocks with generated stage registers — [ADR-0038](docs/adr/ADR-0038-pipeline-sozdizimi.md), [`examples/fir_filter.volt`](examples/fir_filter.volt)
- `Delayed<T, N>` latency types, aligned with a real stage register — [ADR-0037](docs/adr/ADR-0037-l1-zamanlama.md), [ADR-0127](docs/adr/ADR-0127-e5010-asama-registeri-tavsiyesi.md), [`tests/ui/pass/44_delayed_aligned.volt`](tests/ui/pass/44_delayed_aligned.volt); `delay<K>` is a claim that adds no register: [`tests/ui/pass/161_delay_is_a_claim.volt`](tests/ui/pass/161_delay_is_a_claim.volt)
- Port bundles (`struct port`) — [ADR-0039](docs/adr/ADR-0039-bundle-port-gruplari.md), [`tests/ui/pass/47_bundle_basic.volt`](tests/ui/pass/47_bundle_basic.volt)
- Structs as signal types (the field declared at the top takes the most significant bits; one SV signal per field) — [ADR-0077](docs/adr/ADR-0077-struct-destegi.md), [`examples/riscv_core.volt`](examples/riscv_core.volt) (`instr as RType`)
- Enum state types with exhaustive `match` and a generated state-valid invariant — [ADR-0074](docs/adr/ADR-0074-enum-destegi.md), [`examples/uart_tx.volt`](examples/uart_tx.volt), [`examples/i2c/`](examples/i2c/)
- Functions (`fn`) as pure combinational logic, expanded at each call site (no SV `function`; intermediate `let`s become named wires) — [ADR-0081](docs/adr/ADR-0081-fonksiyon-destegi.md), [`examples/riscv_core.volt`](examples/riscv_core.volt) (immediate decoding, `imm_i_of` … `imm_j_of`)
- `match` expressions (a `case` when the whole right-hand side) and block-level `let` in `on`/`comb` — [ADR-0083](docs/adr/ADR-0083-match-ifadesi-ve-blok-let.md), [`examples/riscv_alu.volt`](examples/riscv_alu.volt) (ALU result and branch condition), CSR and load-data selection in [`examples/riscv_core.volt`](examples/riscv_core.volt)
- `Handshake<T>` with generated valid/ready contracts — [ADR-0050](docs/adr/ADR-0050-handshake-primitifi.md), [`examples/axi4lite_slave.volt`](examples/axi4lite_slave.volt)
- `inout` / `opendrain` ports — [ADR-0051](docs/adr/ADR-0051-cift-yonlu-portlar.md), [`examples/i2c/`](examples/i2c/)
- SDC/XDC constraint output (`--emit=sdc,xdc`) — [ADR-0054](docs/adr/ADR-0054-sdc-uretimi.md), [`tests/ui/pass/74_sdc_multi_clock.volt`](tests/ui/pass/74_sdc_multi_clock.volt)
- Test language (`test` blocks, `read_hex`, `load`) run on Verilator — [ADR-0033](docs/adr/ADR-0033-test-bloklari-ve-simulasyon.md), [ADR-0058](docs/adr/ADR-0058-test-dili-genisletme.md), [`examples/uart_tx_test.volt`](examples/uart_tx_test.volt)
- Built-in standard library primitives (FIFOs, RAMs, arbiters, synchronizers) — [ADR-0027](docs/adr/ADR-0027-stdlib-mimarisi.md), [docs/stdlib.md](docs/stdlib.md)
- Language server (`volt lsp`) and a VS Code extension — [`editors/vscode/`](editors/vscode/)

More designs: [`examples/README.md`](examples/README.md).

## Limitations

The full list, with workarounds, is in the book:
[Known limitations](https://volthdl.org/limitations.html).
Planned work: [Roadmap](docs/roadmap.md).

- **RDC checking covers reset release, not reset ordering.** `E3003`
  reports an asynchronous reset port shared by several clock domains, a raw
  reset synchronized twice on one clock, and a raw reset port that does not
  match the domain it feeds. `W3009` marks an asynchronous reset whose
  release is assumed to be synchronized outside the unit, `W3010` a
  synchronous reset shared by several clocks (a warning, not an error).
  Reset sequencing (`E3004`) and conditional resets (`E3005`) are reserved
  and never emitted; `extern` modules carry no reset contract, and an
  `extern` connected to a raw reset port gets the unsynchronized reset
  (`W3011`). The
  generated `.sdc`/`.xdc` write no `set_clock_groups`, so a crossing the
  checker misses stays visible to the timing tool; CI proves this with
  OpenSTA on an injected crossing (ADR-0065).
- **No built-in simulator.** `volt run` and `volt test` require Verilator,
  installed or run by Volt itself in Docker.
- **SystemVerilog is the sole output language.** No VHDL.
- **Some constructs are not yet emitted.** A few constructs pass the type
  checker but are rejected at SystemVerilog generation with `E0003`.
  Plain structs are signal types (ADR-0077), but arrays of structs are
  not: the per-field mapping would split `[P; 256]` into one memory per
  field, measured at 5 iCE40 block RAMs instead of 1 and LUT RAM instead
  of a single RAMB18 on xc7, so they wait for a per-element packed mapping.
  Generic structs, `match` on a whole struct and whole-struct
  test-language comparisons wider than 64 bits are not supported either.
  Enums with plain variants are (`enum State { Idle, Run }`, explicit
  codes with `enum Op : u7 { ... }`, ADR-0074); enums with data-carrying
  variants, generic enums and enum arrays are not.
- **Functions are pure combinational logic, expanded at every call
  site** (ADR-0081). A `fn` body is `let`s plus a final expression: no
  `reg`, `on`, assignment, `return` or recursion (E2016, E4013). Generic
  functions, `requires`/`ensures` on a function, `for` inside a function
  body and array return types are rejected with `E0003`. A function cannot
  be called in a `const` initializer (`E2021`) or from the test language
  (`E8505`). In a `comb` block, a block-level `for` or a contract, an
  argument for a parameter whose bits the function selects must be a
  plain signal name (`E0003`); call the function from a module-level `let`
  instead. A file that holds functions and nothing else is a library: built on its
  own it writes no SystemVerilog, and modules import its functions with
  `use` ([`examples/riscv_imm.volt`](examples/riscv_imm.volt),
  [`examples/riscv_alu.volt`](examples/riscv_alu.volt)).
- **`match` expressions take literal, `A | B`, `_` and enum-variant
  patterns** (ADR-0083). Guards (`0 if c =>`) are rejected with `E0003`;
  range (`1..=3`), binding (`x @ …`) and struct patterns do not exist
  yet. The test language has no `if`/`match` expressions. A `match` that
  is the whole right-hand side of an assignment or `let` becomes a `case`;
  anywhere else it becomes a `?:` chain, limited to 256 arms (`E0018`).
  A scalar `const` used as a value is folded into a literal: integer
  arithmetic, bit operations, shifts, comparisons, `&&`/`||`/`!`, `if`
  and `match` fold; a `const` built from anything else (a cast, a builtin
  call) is rejected with `E0003` rather than left undefined in the output.
- **Sequential properties are limited to `prev()`.** No sequences, no
  liveness.
- **Formal verification requires SymbiYosys**, installed (Linux, or WSL
  on Windows) or run by Volt itself in Docker. In CI, the formal
  verification job is a required check; the timing proof (Yosys and
  OpenSTA, in Docker) runs on every pull request but is not a required
  check.
- **Register maps support AXI4-Lite with 32-bit registers**; reset values
  are always 0.
- **CDC bridges are limited to `sync()` / `sync3()` and the built-in
  dual-clock primitives.** User-written synchronizers are not recognized;
  a multi-bit `sync()` is a warning (`W3003`), not an error.
- **The VS Code extension is not on the Visual Studio Marketplace or
  Open VSX.** Each release carries it as a `.vsix` file.
- **Single maintainer, no external users yet.** No published crate, no
  paper, no FPGA board or tape-out results.

## How Volt compares

Several HDLs check clock domain crossings at compile time, including Clash,
Bluespec, Veryl, Arch and SpinalHDL. SpinalHDL and Arch also offer pipeline
constructs and formal flows. If you need a mature tool today, look at those
before Volt.

As of 2026-09 we found no compile-time information-flow checking combined
with compile-time CDC checking in the production-oriented HDLs we surveyed
(Clash, Bluespec, Veryl, Arch, Spade, Chisel, Amaranth, SpinalHDL, Hardcaml,
TL-Verilog, PipelineC, ROHD); see
[docs/research/rekabet-2026-09.md](docs/research/rekabet-2026-09.md).
Academic languages (SecVerilog, ChiselFlow) go further on information flow,
with formal noninterference proofs.

Full comparison with sources:
[docs/research/rekabet-2026-09.md](docs/research/rekabet-2026-09.md)
(in Turkish).

## Installation

**Windows** (PowerShell):

```powershell
irm https://volthdl.org/install.ps1 | iex
```

**Linux and macOS**:

```sh
curl -fsSL https://volthdl.org/install.sh | sh
```

The script downloads the newest release for your platform (Windows
x86_64, Linux x86_64, macOS Apple silicon and Intel), checks it against the
release's `SHA256SUMS`, puts `volt` into `%LOCALAPPDATA%\Programs\Volt\bin`
or `~/.volt/bin` and adds that folder to your `PATH`. No administrator
rights. Run it again to update; run it with `VOLT_UNINSTALL=1` to remove
the files and the `PATH` entry. Then open a new terminal and run `volt
doctor`.

Direct download links, checksum and provenance checks, the macOS
quarantine flag and the settings of the script (`VOLT_VERSION`,
`VOLT_INSTALL_DIR`, ...) are in the book:
[Install Volt](https://volthdl.org/tour/install.html).

**From source** (needs stable Rust):

```sh
git clone https://github.com/volt-hdl/volt
cd volt
cargo install --locked --path crates/volt-driver
```

**VS Code:** download `volt-hdl-<version>.vsix` from the
[latest release](https://github.com/volt-hdl/volt/releases/latest) and
install it with `code --install-extension volt-hdl-<version>.vsix`. The
extension starts
the language server as `volt lsp`, so `volt` must be on `PATH`; otherwise
set `volt.serverPath` to the full path of the binary.

**External tools:** `volt build`, `check`, `explain`, `new` and `lsp` need
nothing else. `volt test` and `volt run` need Verilator, `volt verify`
needs SymbiYosys; when they are missing and Docker is running, Volt runs
them in a digest-pinned image by itself (`verilator/verilator:v5.054`,
`hdlc/formal:all`; ~250 MB and ~404 MB, downloaded once).
`VOLT_TOOL_BACKEND=local` turns this off, `=docker` forces it. `volt
doctor` shows which way each command will run.

## Getting started

```sh
volt doctor                 # which commands work here, what to install
volt new blinky             # counter + test + contracts (volt new --list)
cd blinky
volt check counter.volt
volt test                   # Verilator, installed or in Docker
volt verify counter.volt    # SymbiYosys, installed or in Docker
```

Templates: `minimal` (default), `cdc` (two clock domains, `sync()`),
`fifo` (`SyncFifo`, struct values), `mmio` (`@mmio` register map, C/Rust
drivers). `volt init` does the same in an existing directory and never
overwrites a file. Every template is generated, simulated and formally
verified in CI.

## Documentation

- [docs/spec/](docs/spec/): the binding language specification (grammar,
  type inference, domain inference, SV mapping, CLI contract)
- [docs/adr/](docs/adr/): architecture decision records (in Turkish)
- [docs/stdlib.md](docs/stdlib.md): standard library reference
- [examples/README.md](examples/README.md): example designs with
  verification results
- [docs/roadmap.md](docs/roadmap.md): planned work, with the status of
  each item
- [Proposing Volt to your team](https://volthdl.org/dev/team.html): the
  license, who decides, the release policy, the known bugs, how releases
  are verified and how the compiler is tested, each with its source
- [docs/README.md](docs/README.md): full document index

## Contributing

- [CONTRIBUTING.md](CONTRIBUTING.md) explains how a change gets from an
  idea or an issue to a merged pull request, and what evidence it needs.
- [GOVERNANCE.md](GOVERNANCE.md) describes how Volt is run: roles, areas
  of the compiler, decisions, quality gates and releases.
- [SECURITY.md](SECURITY.md) says how to report a security problem
  privately and which versions get security fixes.

## License

Licensed under either of the Apache License, Version 2.0
([LICENSE-APACHE](LICENSE-APACHE)) or the MIT license
([LICENSE-MIT](LICENSE-MIT)), at your option.
