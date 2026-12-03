# Proposing Volt to your team

<div class="chapter-goal">

The questions a manager or a lead engineer asks before a team tries a
new hardware language, with Volt's answer to each and the file in the
repository where that answer is written. The numbers come from the
repository at Volt 0.1.12 and from the CI run of that commit; each says
where it was read.

</div>

## What state is Volt in?

Volt is an early-stage project, started in September 2026. Version
0.1.12 came out on 2026-12-03; it is the thirteenth release, and 0.1.0
came out on 2026-11-04 (`git tag`). It makes no stability promise, it is
not used in production, and there are no FPGA board or tape-out results:
the examples run in simulation and formal verification. Volt has one
maintainer and no external users yet. Sources:
[README](https://github.com/volt-hdl/volt#readme) ("Status",
"Limitations"), [Known limitations](limitations.md#stability).

## Under which license?

Volt is licensed under the Apache License 2.0 or the MIT license, at your
option: [`LICENSE-APACHE`](https://github.com/volt-hdl/volt/blob/main/LICENSE-APACHE),
[`LICENSE-MIT`](https://github.com/volt-hdl/volt/blob/main/LICENSE-MIT),
the `license` field of the root `Cargo.toml`, and the decision record
[ADR-0001](https://github.com/volt-hdl/volt/blob/main/docs/adr/ADR-0001-lisans-politikasi.md)
(in Turkish). A contribution is licensed under the same terms
([`CONTRIBUTING.md`](https://github.com/volt-hdl/volt/blob/main/CONTRIBUTING.md#license)).
A new dependency of the compiler is added in a pull request that gives
the reason
([`AGENTS.md`](https://github.com/volt-hdl/volt/blob/main/AGENTS.md#code-rules)).

The repository says nothing about the license of the files Volt
generates; [If you stop using Volt](exit.md#the-license-of-the-generated-files)
says what is written and what is not.

## Who decides what Volt becomes?

[`GOVERNANCE.md`](https://github.com/volt-hdl/volt/blob/main/GOVERNANCE.md)
describes the roles. The maintainer owns the language, the
specification, the design decisions and the releases, and merges pull
requests. The structure has room for area owners (front end, analysis,
back end, diagnostics, command line, quality infrastructure, release);
today every area is owned by the maintainer.

- A small decision, such as how to fix a bug within the existing rules,
  is made in the pull request.
- A rule decision (what a design means, a new diagnostic, a behavior
  change) is written as an architecture decision record (ADR) and
  approved or rejected by the maintainer. Approved decision text never
  changes; a later decision is a new ADR. The ADRs are in
  [`docs/adr/`](https://github.com/volt-hdl/volt/tree/main/docs/adr),
  in Turkish; the language specification in
  [`docs/spec/`](https://github.com/volt-hdl/volt/tree/main/docs/spec)
  is in English.
- AI coding agents work for the person who runs them, follow
  [`AGENTS.md`](https://github.com/volt-hdl/volt/blob/main/AGENTS.md),
  and never merge, tag or release.

## How are security problems reported?

Privately, with the **Report a vulnerability** button on the
repository's Security tab
([`SECURITY.md`](https://github.com/volt-hdl/volt/blob/main/SECURITY.md)).
That page says what counts as a security problem (a bypass of a check
that a design relies on for security, such as `E3009`; a problem in the
toolchain, the installers or the release files), what to include, and
what happens next: a fix in a private fork, released with a security
advisory, and an answer within a week as the aim. Security fixes go into
the next patch release of the latest minor version.

## What can change when we upgrade?

The release policy is
[ADR-0100](https://github.com/volt-hdl/volt/blob/main/docs/adr/ADR-0100-0x-surum-politikasi.md)
(in Turkish), summed up in
[`RELEASING.md`](https://github.com/volt-hdl/volt/blob/main/RELEASING.md#the-patch-rules)
and in [`GOVERNANCE.md`](https://github.com/volt-hdl/volt/blob/main/GOVERNANCE.md#planning-and-rhythm):

| Release | May change | Example |
|---|---|---|
| Middle digit, `0.Y.0` | anything: syntax, diagnostics, the generated SystemVerilog, exit codes, options; code that compiled may stop compiling | `0.2.0`, not released yet |
| Last digit, `0.Y.Z` | fixes; no new feature, option, diagnostic code or JSON field | `0.1.12` |

A last-digit release has written exceptions. The main one: the fix of a
silent wrong result, a bug where Volt looked successful and gave a wrong
result, may reject input that the release before accepted. The others are
narrow: a warning that marks the places whose meaning changes in the
next middle digit (ADR-0119), a change of the generated SystemVerilog
that keeps every value and makes a Volt command work again on a valid
design (ADR-0122), and the text of a diagnostic (ADR-0125 §7).

Volt supports the latest release and no other: fixes go into `main` and
leave with the next release, with no backports (ADR-0100 §2). Version 1.0
waits for three things, each its own decision: a written promise of what
the public interface is, a lock file for builds, and package
dependencies (ADR-0100 §5).

**Where behavior changes are written.** Every release note,
[`docs/release-notes/vX.Y.Z.md`](https://github.com/volt-hdl/volt/tree/main/docs/release-notes),
has a "Behavior changes" section, and every version in
[`CHANGELOG.md`](https://github.com/volt-hdl/volt/blob/main/CHANGELOG.md)
starts with `### Behavior changes` (the changelog entries are in
Turkish). A behavior change is anything that gives another result for
the same input: code that compiled and now gets an error or a warning,
other generated SystemVerilog, SVA, constraints or drivers, another
diagnostic code, exit code, option, default or JSON field (ADR-0100 §3).
Each entry says who is affected and what to do. The note of 0.1.12 lists
three, and says that the release can turn a CI job that passes today
red.

**Pin the version you use.** The install script takes `VOLT_VERSION`
([Install Volt](tour/install.md)), and every file Volt generates (the
SystemVerilog, the assertions, the constraints, the drivers and the
register maps) names the version that wrote it.

## Where are the known bugs?

In this book: [Known limitations, "Known bugs"](limitations.md#known-bugs).
Each entry links its issue and gives a workaround. At 0.1.12 the page
lists them in two groups:

- **Wrong results without a diagnostic** (16 entries, one of them
  suspected and not reproduced yet): the design compiles and the result
  differs from what the source says.
- **Errors, false warnings and failures** (29 entries): Volt stops or
  warns where nothing is wrong, a step fails, or a command uses something
  other than what you gave it without saying so.

The release note of each version repeats both lists under "Known
issues". A wrong result that the compiler accepts is reported as a
public issue titled `silent-wrong:`
([`SECURITY.md`](https://github.com/volt-hdl/volt/blob/main/SECURITY.md#what-to-report-privately)).

Two rules keep these lists honest:

- **Fail closed**
  ([ADR-0160](https://github.com/volt-hdl/volt/blob/main/docs/adr/ADR-0160-hataya-kapali-kullanici-araclari.md),
  in Turkish). A Volt command that cannot do its job, or finds nothing to
  do, does not report success: `volt test` that ran no test exits with 2,
  and an unreadable `Volt.toml` stops the command with exit code 4. Both
  were successes in 0.1.11 and are behavior changes of 0.1.12.
- **A fixed bug stays tested.** The smallest reproduction of every fixed
  silent wrong result goes into `tests/real_bugs/`, which runs on every
  pull request; in the CI run of 0.1.12 it held 63 reproductions. A
  failure that an open issue reproduces is listed with that issue in
  `crates/volt-driver/tests/metamorphic/known_failures.json` (5 entries
  at 0.1.12), and a CI job fails when the issue of an entry is closed
  while the entry still stands.

## How do we check that a download is genuine?

The install script checks the archive against the release's `SHA256SUMS`
and installs nothing if they differ ([Install Volt](tour/install.md)).
To check a download yourself, here the Windows archive of 0.1.12 with the
[GitHub CLI](https://cli.github.com/) (recorded on Windows 11 with
GitHub CLI 2.100.0):

**Type this (Windows, PowerShell):**

```powershell
gh release download v0.1.12 -R volt-hdl/volt -p volt-x86_64-pc-windows-msvc.zip -p SHA256SUMS
(Get-FileHash volt-x86_64-pc-windows-msvc.zip -Algorithm SHA256).Hash
Select-String volt-x86_64-pc-windows-msvc.zip SHA256SUMS
```

**You should see:**

```text,output
0E534CEFC25D01A3A35826A96289A22EC90D8E60086326D6545A7FEE385B64F7

SHA256SUMS:6:0e534cefc25d01a3a35826a96289a22ec90d8e60086326d6545a7fee385b64f7  volt-x86_64-pc-windows-msvc.zip
```

The two hashes are equal (the case of the letters does not matter). On
Linux, `grep volt-x86_64-unknown-linux-musl.tar.gz SHA256SUMS | sha256sum -c`
prints `OK`; on macOS use `shasum -a 256 -c`.

Each archive also carries a build provenance attestation, written by the
release workflow to the public Sigstore log. It ties the archive to the
workflow and the tag that built it:

**Type this:**

```console
gh attestation verify volt-x86_64-pc-windows-msvc.zip -R volt-hdl/volt
```

**You should see:**

```text,output
Loaded digest sha256:0e534cefc25d01a3a35826a96289a22ec90d8e60086326d6545a7fee385b64f7 for file://volt-x86_64-pc-windows-msvc.zip
Loaded 1 attestation from GitHub API

The following policy criteria will be enforced:
- Predicate type must match:................ https://slsa.dev/provenance/v1
- Source Repository Owner URI must match:... https://github.com/volt-hdl
- Source Repository URI must match:......... https://github.com/volt-hdl/volt
- Subject Alternative Name must match regex: (?i)^https://github\.com/volt-hdl/volt/
- OIDC Issuer must match:................... https://token.actions.githubusercontent.com

✓ Verification succeeded!

The following 1 attestation matched the policy criteria

- Attestation #1
  - Build repo:..... volt-hdl/volt
  - Build workflow:. .github/workflows/release.yml@refs/tags/v0.1.12
  - Signer repo:.... volt-hdl/volt
  - Signer workflow: .github/workflows/release.yml@refs/tags/v0.1.12
```

What a release run builds and checks before it publishes (four
platforms, a smoke test on each, the install scripts against the
archives) is in
[`RELEASING.md`](https://github.com/volt-hdl/volt/blob/main/RELEASING.md#what-a-release-run-does-and-what-a-dry-run-leaves-out).

## How is the compiler tested?

Nine checks must pass before a pull request can merge into `main` (the
repository's ruleset for `main`, read with `gh api
repos/volt-hdl/volt/rules/branches/main`). The numbers in this table come
from the repository at 0.1.12 and from the CI run of that commit on
`main` (run 47134511341), unless the row says otherwise.

| Required check | What it runs | Numbers |
|---|---|---|
| Format + Lint + Tests | `cargo fmt --check`, clippy with warnings as errors, every test of the workspace | 5,473 tests in `.test-baseline`, a count that may not go down: 4,929 `#[test]` functions, 162 designs that must compile (`tests/ui/pass/`) and 382 that must fail with a given code (`tests/ui/fail/`) |
| Verilator lint | every test of the workspace again, with Verilator 5.054, Yosys and SymbiYosys installed and required | 261 tests asked for a tool, none skipped (`Tool ledger [integration]: ... SKIP: 0`) |
| Tool coverage | that every test that needs a tool ran with the tool required in some job | |
| Formal verification | `volt verify` on fixed designs: a provable one, a violated one (exit 6 and a counterexample), a 154-property SoC | |
| Docker backend | `volt test` and `volt verify` on a machine without Verilator or SymbiYosys, with Volt running them in the pinned Docker images | |
| Book code examples | every `volt` block of this book through `volt check`; every test in Verilator, every proof in SymbiYosys | |
| Spec-code consistency | `just consistency`: diagnostic codes against the specification, the headers and links of the ADRs, the test count, the links of the README and this book, the CI settings | |
| Mutation test summary | mutation testing of the Rust lines the pull request changes: a change to the code that no test notices fails the check, unless it is classified with a reason ([ADR-0109](https://github.com/volt-hdl/volt/blob/main/docs/adr/ADR-0109-mutasyon-testi.md)) | pull request #553: 150 mutants, 113 caught, 0 missed, 37 that do not build (run 47106136566) |
| Mutation exclusions match their mutants | every exclusion of the mutation gate names exactly the mutants it was written for; an exclusion that waits for an issue fails the check when that issue is closed | |

Inside the "Verilator lint" job run three more checks, each with its
summary in the log:

- **The output check.** Every output of 209 designs goes to the tool
  that reads it: the SystemVerilog to Verilator `-Wall` and Yosys, the
  drivers to C, C++ and Rust compilers.
  [If you stop using Volt](exit.md#which-tools-read-them) lists them.
- **The differential test**
  ([ADR-0108](https://github.com/volt-hdl/volt/blob/main/docs/adr/ADR-0108-fark-ve-metamorfik-test.md)).
  Random expressions are compiled, the generated SystemVerilog is
  simulated in Verilator, and every value is compared with a reference
  model written from the specification, independent of the compiler. In
  run 47134511341: 2,123 accepted expressions, 237,779 values compared,
  0 differences.
- **The metamorphic test and the real-bug corpus**
  ([ADR-0117](https://github.com/volt-hdl/volt/blob/main/docs/adr/ADR-0117-metamorfik-test-ve-gercek-hata-derlemi.md)).
  A design is rewritten into a form the specification calls equivalent,
  and both forms must give the same diagnostics and the same hardware:
  618 designs in the pull-request tier. The 63 reproductions of
  `tests/real_bugs/` run next to it.

Not required, but run on every pull request: OpenSTA reads the generated
`.sdc` files and checks that an unsynchronized crossing stays visible to
the timing tool; 120 seconds of fuzzing; a coverage report. Every night,
with a new seed each night: the differential test on four runs of 12,500
expressions, the metamorphic test on the whole corpus, and 30 minutes of
fuzzing. A red night of the differential or the metamorphic test opens
an issue
([`GOVERNANCE.md`](https://github.com/volt-hdl/volt/blob/main/GOVERNANCE.md#quality-gates);
[`.github/workflows/README.md`](https://github.com/volt-hdl/volt/blob/main/.github/workflows/README.md),
in Turkish).

What this testing does not cover: the generated SystemVerilog is read by
Verilator, Yosys and OpenSTA, not by a commercial simulator, synthesis or
timing tool, and no design has run on an FPGA board.

## Can we start with one module?

Yes. A Volt module is a SystemVerilog module in the generated file, so it
drops into an existing design; the rest stays SystemVerilog. An existing
SystemVerilog module is used from Volt with `extern`, and `volt test`
simulates the two together.
[Using Volt in an existing project](cookbook/existing-project.md) does
this step by step, with the limits of `extern`.

## What if we stop?

The generated files stay with you and need no Volt package, include or
runtime. [If you stop using Volt](exit.md) shows a generated file in
full, lists what the files refer to and which tools read them, and takes
a project out of Volt step by step.

## What Volt does not do today

[Known limitations](limitations.md) lists every limit with its
workaround, in sections: [Language](limitations.md#language),
[Clock and reset domains](limitations.md#clock-and-reset-domains),
[Simulation and tests](limitations.md#simulation-and-tests),
[Formal verification](limitations.md#formal-verification),
[Generated output](limitations.md#generated-output),
[Editor](limitations.md#editor),
[Projects and installation](limitations.md#projects-and-installation).
The ones a team meets early:

- SystemVerilog is the sole output language; there is no VHDL output.
- No built-in simulator: `volt test` and `volt run` need Verilator,
  installed or run by Volt in Docker.
- No parameterized SystemVerilog modules: a generic module becomes one
  SystemVerilog module per set of arguments (`Fir_8`).
- `extern` modules take no parameters, and Volt does not read their
  SystemVerilog: a port mismatch is reported by Verilator, not by
  `volt check`.
- Sequential properties are limited to `prev()`: no sequences, no
  liveness.
- Register maps are AXI4-Lite with 32-bit registers; no SVD, IP-XACT or
  UVM output.
- No package dependencies: shared files are copied into the project.
- The design decisions (ADRs) are in Turkish.
