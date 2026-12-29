# AGENTS.md

Rules for everyone who changes this repository: maintainers, contributors
and AI coding agents. They hold on every machine and in every session,
local or cloud. Where a rule names an ADR, the ADR is the source; this
file is the summary.

Volt is a hardware description language with a Rust-like syntax. It
compiles to SystemVerilog and checks clock domain safety in its type
system: an unsynchronized clock domain crossing is a compile error.

## Build and test

```
cargo build && cargo test                         # whole workspace
cargo run -p volt-driver -- build <file.volt>     # compile one file
```

The `justfile` holds the gates (`just --list`):

| Recipe | When | What |
|---|---|---|
| `just check` | before every commit | `cargo fmt --check`, clippy with `-D warnings`, all tests; zero warnings |
| `just clippy-strict` | before every push | nightly clippy and clippy for the Linux target: `#[cfg(unix)]` code is invisible to clippy on Windows, and CI runs on Linux |
| `just consistency` | before every commit | spec-code consistency (`scripts/check-consistency.{sh,ps1}`) |
| `just weekly` | weekly | coverage, consistency, benchmarks, fuzz |
| `just coverage` | as needed | report in `target/llvm-cov/html/` |
| `just bench` | local machines, never CI | baseline in `crates/volt-syntax/benches/baseline.json` |

## Documents and their precedence

When documents disagree, the higher one wins:

1. `docs/design/Volt-UX-Anayasasi.md` (the UX constitution)
2. `docs/adr/` (architecture decision records)
3. `docs/spec/` (the language specification)
4. `docs/design/`
5. `docs/research/` (background, not binding)

`docs/spec/` file names say their subject: `grammar-full.ebnf`,
`operator-precedence.md`, `ast-nodes.md`, `error-recovery.md`,
`name-resolution.md`, `type-inference.md`, `domain-inference.md` (clock
domains, CDC), `const-eval.md`, `sv-mapping.md`, `cli-contract.md`;
`GLOSSARY.md` (terminology) and `README.md` (index, translation status).
The target language of `docs/spec/` is English. Today the binding text of
each document is the file in `docs/spec/` itself: `operator-precedence.md`
and `README.md` are in English, `GLOSSARY.md` is in both languages, the
others are still in Turkish. `docs/spec/tr/` holds translations. Before
translating a term, look it up in `GLOSSARY.md`.

## Areas you do not edit

- **`docs/spec/` is not edited.** A new or changed rule gets a new ADR.
  New diagnostic codes are defined in an ADR (the consistency check reads
  codes from `docs/spec/` and `docs/adr/`). The exception is a pull
  request that applies a patch the maintainer approved: an agent applies
  one when the task text gives the patch and its SHA256, not otherwise.
- **`docs/research/` is never edited.** It is background material.
- **ADR decision text never changes.** A decision that changes or extends
  an earlier one is a new ADR.

## ADR rules

ADRs live in `docs/adr/` as `ADR-NNNN-<slug>.md`, numbered in sequence
(take the next free number; check open pull requests for a number in use).
The full rules are in `docs/adr/README.md` ("Durum sözlüğü ve başlık
bloğu"); `just consistency` (checks 9-12) enforces them.

- **Header block.** The `>` lines after the title. It has exactly one
  `> Statü:` line whose value is one of the seven words of the status
  vocabulary, optionally followed by ` — ` and a free-text note:
  `Uygulandı` (in force and in the code), `Kabul edildi` (in force, part
  of its plan not in the code yet), `Rezerve` (a name, keyword or code
  reserved, no mechanism), `Kısmen yerini aldı: ADR-X` (part replaced by
  ADR-X), `Yerini aldı: ADR-X` (wholly replaced), `Reddedildi`,
  `Önerildi` (written, waiting for the maintainer's approval).
- **The header lines are the one part of an existing ADR you may edit**:
  its status and link lines. The decision text stays as written.
- **Links go both ways.**
  - Replacement: the new ADR has `> Önceki karar: ADR-X — …`, and ADR-X's
    status names the new ADR (`Yerini aldı:` or `Kısmen yerini aldı:`).
  - Other relations (implements, extends, closes a limitation):
    `> İlgili: ADR-X (…), ADR-Y (…)` in the new ADR, and the older ADR's
    `> İlgili:` line lists the newer one.
- **Index.** Every ADR appears exactly once in a table of
  `docs/adr/README.md`, linked to its file, with the same status as its
  header.
- Every link target in a header must exist.

## Code rules

- **No `unsafe` code.**
- **Never delete or skip a test**: no `#[ignore]`, no removal, no
  commenting out. A test that is wrong is fixed, with the reason in the
  commit body.
- **New dependencies** go through `[workspace.dependencies]` in the root
  `Cargo.toml`, in a pull request that gives the reason.
- **Every diagnostic has five parts**: error code, location, description,
  a fix-it suggestion, and the spec reference (the `volt explain <CODE>`
  line). Text shown to users (diagnostics, `volt explain`, `volt doctor`)
  carries no ADR numbers and no spec file paths (ADR-0099).
- **Every compiler suggestion round-trips**: applied, it removes the
  diagnostic and adds no new error or warning (`tests/suggestions/`,
  ADR-0099).
- **A new feature has at least one pass and one fail test** in
  `tests/ui/`.

## Tests: a failing test before the fix

- For a bug fix, write the test that reproduces the bug, run it and see it
  fail, then fix the code and see it pass. Name these tests in the report
  ("failed before, passes after").
- **A flaky test is a bug:** do not rerun it to green or lengthen its
  sleeps; find whether the product or the test is at fault and fix that.
  Tests wait on conditions with a timeout, not on fixed sleeps.
- `tests/ui/pass/` must compile; `tests/ui/fail/` must produce the
  expected diagnostic, and each file starts with `//~ EXXXX` (or `WXXXX`).
  Numeric file prefixes do not repeat within a directory.
- `tests/fixtures/` holds input and expected-output pairs.
- **Emitter tests test behavior.** A test of the emitter checks what the
  generated SV does: its value in Verilator simulation, computed by hand
  from the spec, or a clean Verilator lint. It compares the SV text only
  where an ADR defines that form, and names the ADR in a comment. The
  compiler's current text is not an expected value. A mutant that
  survives the behavior tests is not killed with a text test: it is
  classified (A2 with the reason, or open until the issue it depends on
  is fixed).
- Apply mutants by hand only in a throwaway worktree, never in the
  working copy; after each check, confirm with `git diff` that the source
  is back to its committed state.
- **Expression semantics (ADR-0108).** The differential test
  (`crates/volt-difftest`, run by `difftest_tests` in the tool job)
  compares the generated SV in Verilator with a reference model written
  from the spec, independent of the compiler: the crate has no
  dependencies, never add a `volt-*` one. Every root cause it finds gets
  its minimized example, with the issue number, in
  `crates/volt-difftest/src/regress.rs`, and at least one example per
  issue carries expected values computed by hand from the spec (`pin`),
  with the reasoning in a comment: the runner checks them against
  Verilator without the model. Where the spec is silent, the
  model's reading is an assumption tag in `model.rs` and a row in
  ADR-0108; a difference that only such a reading makes is an issue with
  the options for the maintainer to decide, not a fix.
- **Safety checks (ADR-0113).** A PR that adds a safety check or a
  diagnostic code that guards a safety property adds at least one
  mutation kind to the seeded-bug corpus
  (`crates/volt-driver/tests/seeded_bugs/`). The expected code of every
  mutant comes from the spec, by hand, never from the compiler's output.
  A missed mutant goes into `KNOWN_MISSES` with its `silent-wrong` issue;
  a fix that makes a listed mutant caught removes its entry in the same
  PR.
- **Compare with the latest release.** A pull request that changes the
  meaning of expressions or what is accepted is compared with the binary
  of the latest published release, and lists three groups: accepted by
  both with another value; an error before, accepted now; right before,
  rejected now. Each class gets an entry in `CHANGELOG.md`. (In #801 this
  found three defects and one refusal that was too broad.)
- **Real-bug corpus and metamorphic test (ADR-0117).** A pull request
  that fixes a silent-wrong issue adds the issue's smallest reproduction
  to `tests/real_bugs/` (one file per issue, the number in its name, the
  expected codes in its `//~` lines; `tests/real_bugs/README.md`) and
  removes the issue's entries from
  `crates/volt-driver/tests/metamorphic/known_failures.json`; the "Known
  failures" workflow fails while an entry names a closed issue or one the
  pull request closes. A failure of the metamorphic test that an open
  issue reproduces is listed there with that issue; a new failure gets a
  new `silent-wrong` issue first. Every rewrite of the metamorphic test
  cites the spec sentence or ADR that makes its two forms equivalent;
  where the spec is silent there is no rewrite, and the gap is reported
  as a finding.
- **Mutation gate (ADR-0109 and its appendix "PR kapısı").** Every pull
  request runs `mutants.yml` on the mutants of the Rust lines it changes;
  no targeted run is started by hand for them. Each missed mutant that no
  `exclude_re` entry of `.cargo/mutants.toml` covers is classified as
  ADR-0109 section 4 says and settled in the same pull request:
  - B (a blind spot) gets a test that kills it.
  - A1 or A2 (an equivalent mutant) gets an `exclude_re` entry with its
    reason and its proof (for A2 a permanent test of the assumption).
  - C (suspect: the mutant suggests that today's behavior contradicts the
    spec) gets an issue with "silent-wrong?" in its title and is not
    fixed in that pull request. Its `exclude_re` entry has a reason that
    opens with `C.` and names the issue on one `# issue: #N` line (#283).
    The "Mutation exclusions" job fails when that issue is closed, or
    when a pull request closes it while the entry still stands: the pull
    request that fixes the bug removes the entry.

  Every `exclude_re` entry names the file, the change and the function,
  never a line; where the same change occurs more than once in the
  function, the column tells them apart (ADR-0133). It names its mutants
  in `# expect:` lines, whose line number is information only (`check
  --fix-lines` updates it). An ambiguous entry fails the check, which
  runs in the "Mutation exclusions" job and in `just check` (which skips
  it, saying so, when the pinned cargo-mutants is not installed). Every
  source file of a crate's `src/` is in mutation scope unless
  `exclude_globs` lists it with its reason (`just consistency`, check
  19). Runs by hand (`-f re=`, `-f gate_base=`) are for work outside a
  pull request; `-f re=` always comes with `-f expect=<n>`, the number of
  mutants the regex was written for, and the run fails when its list
  holds another number.
- **Mutation gate: speed never changes the result (ADR-0128).** The
  gate's tests start in the order of the nextest profile `mutants`
  (`.config/nextest.toml`): the test binaries the pull request touches
  first, the slow Verilator binaries of volt-driver last; the order
  decides when a test starts, never whether it runs. A volt-driver test
  binary whose tests take 40 s or more in total belongs in that profile's
  slow list; every name there must be a test binary of the workspace
  (`scripts/ci/mutants_nextest.py check`). A pull request that changes how
  the gate runs (`mutants.yml`, `.cargo/mutants.toml`,
  `.config/nextest.toml`) compares a reference run with
  `scripts/ci/mutants_compare.py` (ADR-0128, "Doğrulama yöntemi"): the
  same mutants, each with the same outcome; a setting that changes any
  outcome is reverted. A check that needs the whole unmutated suite (the
  tool ledger's `--min-ran`, the peak memory, the reuse stamp) belongs in
  the one `baseline` job of the run (§2), not in a shard. The test
  timeout per mutant never goes below `MUTANTS_TIMEOUT_FLOOR_SECONDS`
  (§3). After a push that changes only files under a package's `tests/`,
  the gate retests only what that push can change (ADR-0129, #364): put a
  test for a missed mutant in a test file, not in the source file's
  `#[cfg(test)] mod tests`, and the next push does not retest the whole
  list.
- Tests write into a temporary directory, never into the checkout; a
  child process (`volt`, a fake tool) runs there too. After `just check`,
  `git status` is clean; CI fails when the tests change or create a file.
- **Set the tool backend explicitly** in every test, golden or script
  that runs `volt test`, `volt run` or `volt verify`:
  `VOLT_TOOL_BACKEND=local` (a missing tool fails the test or skips it
  under the ADR-0079 rule), or `auto` on purpose in a test of the Docker
  fallback itself. Never rely on the default, which silently falls back to
  Docker. `book/tools/check_book.py` defaults to `local`; `--backend
  docker` opts in. CI jobs that have the tools set `VOLT_REQUIRE_TOOLS`,
  so a missing tool fails instead of skipping (ADR-0079, ADR-0099).

## Generated files: `.test-baseline` and `.github/badges.json`

Never edit them by hand. Regenerate both with
`scripts/check-consistency.ps1 -Update` (Windows) or
`scripts/check-consistency.sh --update` (Unix) after adding tests. The
test count can never go below `.test-baseline`.

## Branches, commits and pull requests

1. Branch from an up-to-date `main`: `<type>/<short-name>`, where type is
   `feat`, `fix`, `refactor`, `docs`, `chore` or `test`.
2. Commit message: `<type>(<scope>): <summary>`. The body says what
   changed, why, and which ADR. **Language:** the commit subject and the
   pull request title are in English; commit and pull request bodies may
   be in Turkish. Bodies name an issue as `Refs #N`, never `Closes` or
   `Fixes`: the maintainer closes issues.
3. Push the branch and open a pull request with `gh pr create`. After a
   push, do not change the description with `gh pr edit`; put later facts
   in a comment. An edit starts `known-failures.yml` and the required
   check of `mutants-exclusions.yml` again.
4. Wait for CI (`gh pr checks <number> --watch`) and verify the result in
   the logs (next section).
   **Do not push while the mutation gate runs**: a new push cancels the
   run. When it has finished, settle its missed mutants in one push. When
   the task explicitly allows an earlier push, collect the missed mutants
   of the finished shards before it.
5. Stop there. **Never merge a pull request, push to `main`, push a tag,
   or create, edit or publish a release.** No force pushes, no
   `--no-verify`, no `gh pr merge --admin`. The maintainer merges, tags
   and releases.
6. Remove any git worktrees you created.

An agent does not open, close or edit issues: where a rule asks for an
issue, it proposes the English text in its report. For people,
[CONTRIBUTING.md](CONTRIBUTING.md) holds.

Evidence branches are the only exception to running pre-commit checks:
the branch name starts with `evidence/`, the commit that deliberately
reverts a fix may skip the checks (not the git hooks), the branch is
deleted when the evidence is recorded, and the PR description says so and
quotes the log lines as text. In a workflow, `set +e` or `|| true` must
never hide a failure. It is allowed only when (a) the exit code is
captured and checked explicitly in the same step, (b) the command only
prints diagnostics on a path that already fails the step, or (c) a
non-zero exit is a normal outcome (`grep` finding no match) and the step
then checks the result it needed. A short comment says which case it is. A workflow written for an evidence branch follows the
same rule, and the evidence is a red run of the normal CI.

## Verifying CI from the logs

A green check mark is not evidence. A step can pass while the tests it was
meant to run were skipped (a tool was not found), a job can be
informational, and a step can succeed after swallowing an error. Read the
log:

```
gh run view <run-id> --log          # or --log-failed for a red run
```

Confirm in the log that the test summaries report the expected counts and
no failures, that tool-dependent tests ran rather than skipped, and that
every step you expected actually ran. Quote the run ID and the lines you
checked in the report.

**Waiting for CI.** Wait with `gh pr checks <PR> --watch` or with the
full SHA (`git rev-parse HEAD`), never a short SHA. Every wait command
has a time limit of at most 60 minutes; when it runs out, stop and report
what did not arrive. A command that selects by a filter or a pattern (a
run list, a regex, a glob) does not go on silently when its result is
empty or not what was expected: it fails, or says so plainly.

**A test that needs a tool counts as passed only when the log of the job
it ran in shows that it did not skip.** `ok` in `cargo test` output is not
evidence: a test that skips prints `ok` too (ADR-0107).

- Every tool lookup in a test goes through
  `crates/volt-driver/tests/tools/mod.rs`: `tools::require(Tool::X)`, or
  `tools::opt_in("VAR")` for a heavy test behind a variable such as
  `VOLT_DOCKER_E2E`. Never look for a tool another way in a test. Each
  lookup lands in the tool ledger (`VOLT_TOOL_LEDGER`).
- The "Verilator lint" job installs the tools and runs every test of the
  workspace with `VOLT_REQUIRE_TOOLS=all`: there is no list of test files
  to extend, and tool tests are never filtered out of that job.
- Every job that runs tests ends with a `Tool ledger [<job>]: ... SKIP: N`
  line. In a job that installs the tools, N must be 0 or the job fails;
  the "Tool coverage" job fails when a tool test seen in any job never ran
  with its tool required. Quote the `SKIP: 0` line of the tool job and the
  result of "Tool coverage" in the report.

## Windows PowerShell 5.1

Windows PowerShell 5.1 passes a double quote inside an argument to a
native program without escaping it, so the argument splits in two. With
`gh`:

- **Filter `gh` output with its own `--jq`**, not with a separate `jq`
  (Windows does not have one by default) or a parse in PowerShell:
  `gh pr view <number> --json state --jq .state`. A double quote inside
  the expression is written `\"`.
- **Pass a body through a file.** Write the body of a pull request, an
  issue or a comment to a file and give it with `--body-file`, never as
  `--body "..."`: a double quote in the text splits the argument. Write
  the file as UTF-8: `[IO.File]::WriteAllText` does, while `Set-Content`
  in 5.1 writes the ANSI code page.

## Banned words

Prose does not use the words below. The rule covers the book
(`book/src/`), `README.md`, `CHANGELOG.md`, `docs/roadmap.md`, the release
notes, `RELEASING.md`, issues and comments, commit subjects, pull request
titles and bodies, and new code comments. It does not cover code, inline
code and tool options (`--lint-only`), nor, today, the `volt explain`
texts.

`revolutionary`, `only`, `first`, `first-class`, `unique`,
`unprecedented`, `game-changing`, `best-in-class`, `world-class`,
`blazing`, `effortless`.

`book/tools/check_book.py` (`BANNED_WORDS`) checks the book alone;
elsewhere the writer checks. `book/CONTRIBUTING-BOOK.md` ("Words we do
not use") shows how to rewrite a sentence without them.

## Book writing rules

Before you change anything under `book/`, read
[book/CONTRIBUTING-BOOK.md](book/CONTRIBUTING-BOOK.md) and follow it
(guided pages, labelled blocks, output from a real run, chapter recaps).
`book/tools/check_book.py` enforces a part of it.

## Machines with limited resources

- Before running cargo, set:

  ```
  CARGO_BUILD_JOBS=2
  CARGO_PROFILE_DEV_DEBUG=line-tables-only
  CARGO_PROFILE_TEST_DEBUG=line-tables-only
  ```

  The two debug levels are also the defaults of `Cargo.toml` (line tables
  for the workspace, no debug info for dependencies); setting them does
  no harm.

- **Check the free disk space before a long local job and while it runs**
  (a full test suite, coverage, a build in a new worktree): `just disk`
  prints it, with the size of every worktree's `target/`. Below 20 GB
  free, stop the job and free space first.
- **No heavy work inside Docker**: no mutation testing, coverage or
  repeated builds in a container. Docker's virtual disk grows with what
  runs inside it and does not shrink by itself when the files are
  deleted; in November 2026 it filled the C: drive twice. The mutation
  gate runs in CI, never locally (`.cargo/mutants.toml` allows listing
  the mutants and trying one small file with `-j 1`).
- **Remove what a finished job leaves**: a worktree you created
  (`git worktree remove`), and every `target/` directory you made for it
  (a worktree's own, or a `CARGO_TARGET_DIR` of a measurement).
- **Run one Docker container at a time, with 2 minutes between two.**
  `volt test`, `volt run` and `volt verify` start a container when the
  tools are not installed locally (the Docker bridge, ADR-0094); formal
  and simulation containers count too. Check that `docker ps` is empty
  before starting another.
- **Each worktree uses its own `target/`.** A shared one once linked a
  library with a mutant in it into a clean tree.
- Heavy formal runs (cover or BMC depth above 20, full-core equivalence)
  run one at a time, with `-j 1`.
- A formal run expected to take longer than 30 minutes does not run
  locally: propose moving it to a nightly GitHub Actions job.

## Secrets and personal data

- Never write a token, password, key or other credential into a file, a
  commit, a pull request, an issue, a comment or a log. Workflows use
  `${{ secrets.* }}` or `github.token` and never echo them.
- Keep personal data out of the repository: no e-mail addresses beyond
  git metadata, no user names, no absolute local paths.

## Reports

Reports are written in Turkish. A claim without evidence is marked
"(tahmin)", with what would settle it. When a task ends, the final report
and the pull request (its description, or a comment for what became known
after the push) contain:

- **What changed and why**, with the ADR numbers.
- **Tests:** which ones failed before the change and pass after it.
- **Verification:** the commands run locally and their exit codes (`just
  check`, `just consistency`, `just clippy-strict`), and what could not
  run locally and why (a tool or platform missing).
- **CI:** the run IDs and the result as read in the logs.
- **Behavior changes:** input that was accepted and is now rejected, or
  output that differs. They go into `CHANGELOG.md` marked
  "**Davranış değişikliği.**".
- **Open findings:** each one classified (a silent wrong result, an
  explicit error, an enhancement, or a decision to make), with a short
  reproduction, and either a GitHub issue or the roadmap item it belongs
  to.
- **Skipped work:** anything left out, out of scope or not verified, said
  plainly.

## Releases

The release policy before 1.0 is ADR-0100: release tags are exactly
`vX.Y.Z`; in 0.x a new middle digit may break existing code and a new
last digit brings bug fixes; the latest release is the supported one;
every release note has a "Behavior changes" section. The notes of release
X.Y.Z are `docs/release-notes/vX.Y.Z.md`, in English (ADR-0105). The
release-day commands are in `RELEASING.md`; `.github/workflows/README.md`
describes the workflow and its dry run (ADR-0093, ADR-0105). Releases and
tags are the maintainer's work.

## Repository layout

- `crates/`: `volt-span` → `volt-diagnostics` → `volt-ast` →
  `volt-syntax` → `volt-hir` → `volt-lower`; the emitters `volt-sv-emit`,
  `volt-sdc-emit`, `volt-sw-emit`; `volt-ir` (the RTL IR on top of
  `volt-hir`, for now a dev-dependency of `volt-driver` that the tests
  build, ADR-0186); `volt-lsp`; `volt-tools`; `volt-difftest` (ADR-0108);
  and `volt-driver` (the `volt` binary) on top.
- `tests/ui/{pass,fail}/`, `tests/fixtures/`, `tests/suggestions/`,
  `tests/quickfix/`, `tests/fuzz_regressions/` (see `tests/README.md`).
- `demo/`: the README demo, recorded from a VHS script
  (`book/CONTRIBUTING-BOOK.md`, "The README demo").
- `book/`: the Volt book (mdBook), published to
  https://volthdl.org/ (the latest release) and
  https://volthdl.org/dev/ (main).
- `docs/`: specification, ADRs, design documents, roadmap.

## A note for contributors

The ADRs in `docs/adr/` are written in Turkish, and so is their index. An
English summary index is planned: see
[English summary of the design decisions](docs/roadmap.md#english-summary-of-the-design-decisions)
in the roadmap. For people, the place to start is
[CONTRIBUTING.md](CONTRIBUTING.md).
