# Releasing Volt

The commands the maintainer runs on release day, in order. They are
written for a patch release, with v0.1.3 as the example: for another
release, replace `0.1.3` with the new number and `0.1.2` with the
previous one. A middle-digit release (`0.Y.0`) takes the same steps,
without the limits of the patch rules below. The release commit of
v0.1.0, which also removed the "no release yet" texts, is kept as a
record in [the appendix](#appendix-the-release-commit-of-v010).

The release policy is ADR-0100, the workflow ADR-0093 and ADR-0105; what
the text of a diagnostic may do in a patch release is ADR-0125 §7.
`.github/workflows/README.md` describes what `release.yml` does.

Agents and contributors may prepare the release pull request (step 1).
They do not merge it and do not run steps 4 to 7: the merge, the tag and
the GitHub Release are the maintainer's work (AGENTS.md). They may run
the dry run of the branch (1f).

Commands are for PowerShell on Windows unless a step says "Git Bash".
`gh` commands are the same in every shell.

## What a release run does, and what a dry run leaves out

`release.yml` runs in two modes:

| | Dry run (`gh workflow run release.yml --ref <branch>`) | Release run (push of tag `vX.Y.Z`) |
|---|---|---|
| Version check (Cargo = VS Code extension = tag) | yes (no tag) | yes |
| Four archives, smoke test on each platform (`volt --version` = `volt X.Y.Z (<commit>)`) | yes | yes |
| Install scripts against the four archives | yes | yes |
| `.vsix`, `SHA256SUMS` and `sha256sum -c` | yes | yes |
| Release notes from `docs/release-notes/vX.Y.Z.md`, checked | yes | yes |
| Workflow artifacts | yes | yes |
| `publish` job: provenance attestation (public Sigstore log) | **no** | yes |
| `publish` job: draft GitHub Release with every file | **no** | yes |

The `publish` job runs when `DRY_RUN` is `false` and is skipped
otherwise, and it is the one job with write permissions.

## Which branch a patch release comes from

Every release is tagged on a commit of `main`, with one exception: [the
safety valve](#the-safety-valve) below (ADR-0184). There is no
`next` branch and no `release/0.Y` maintenance branch: fixes go into
`main` and leave with the next release, with no backport (ADR-0100 §2).

**The middle-digit boundary.** A change belongs to the next middle digit
when its entry under `## [Yayımlanmadı]` does not pass the [patch
rules](#the-patch-rules), such as the width of operations (#266) or the
steps of ADR-0118. The pull request that merges the earliest such change
into `main` writes this paragraph directly under `## [Yayımlanmadı]`, and
every later pull request of that kind adds its number to the list:

```markdown
**0.2.0'a ait (ADR-0184).** Bu bölümde 0.1.x'in son hane kurallarını
geçmeyen değişiklik var: main'den çıkan sıradaki sürüm 0.2.0'dır. Sınırı
geçen ilk değişiklik #NNN (YYYY-AA-GG). 0.2.0 işleri: #NNN.
```

From that merge on, every release cut from `main` is 0.2.0 or later, and
0.1.x ends on `main`. The release pull request of 0.2.0 removes the
paragraph in step 1b and names its list in the summary of the release
notes. While the paragraph is absent, a patch release is cut from `main`
by the steps below. This command prints nothing while `main` has not
crossed the boundary:

```powershell
git fetch origin
git show origin/main:CHANGELOG.md | Select-String -Pattern "^\*\*0\.\d+\.0'a ait \(ADR-0184\)\.\*\*"
```

**A silent wrong result after the boundary.** When a fix of a silent
wrong result is merged into `main` after the boundary and has to leave
within the window of [Scope](#scope), the maintainer asks four questions
of every pull request in the paragraph's list (ADR-0184 §5):

1. **Complete on its own.** No step of the change it starts, as its ADR
   lists them, is left to an open pull request or issue; when the ADR
   splits its steps over releases, the steps on `main` stop at a point
   that can be released.
2. **A behavior change entry.** Its entry is marked "**Davranış
   değişikliği.**" and says what 0.1.x did, what happens now, whom it
   affects and what a user does about it, ready for the release notes'
   `## Behavior changes`.
3. **The book.** Every change a user can see is written in the book of
   `main`, and `book/tools/check_book.py` passes.
4. **The migration warning.** When the meaning of a rule changes, the
   migration warning of ADR-0119 (İ3) is part of a published 0.1.x
   release.

Yes to all four, for every pull request: 0.2.0 leaves early, from
`main`, by the steps below as a middle-digit release, and the open work
of the v0.2.0 milestone moves to v0.3.0. A no to any of them: the patch
release takes [the safety valve](#the-safety-valve). The answers and the choice go into the
description of the release pull request.

### The safety valve

A patch release from a short-lived branch, cut from the latest tag, that
carries the fixes of silent wrong results of the window and nothing else
(ADR-0184 §4). It is a narrow exception to ADR-0100 §2: it serves the
latest release, lives for one release, and the fixes stay on `main`. The
maintainer opens and deletes the branch and sets the tag; agents may
prepare the pull requests and run the dry runs, as in step 1. The
example is 0.1.23, after v0.1.22, while `main` has crossed the boundary.

**V1. The branch** (maintainer). Its name is `patch/` and the new
version:

```powershell
git fetch origin --tags
git switch -c patch/0.1.23 v0.1.22
git push -u origin patch/0.1.23
```

**V2. The release pull request.** One pull request into
`patch/0.1.23`. It starts with the fixes, one `git cherry-pick -x` for
each commit of `main` that fixes a silent wrong result within the window,
in the order of `main`:

```powershell
git switch -c chore/release-0.1.23 origin/patch/0.1.23
git cherry-pick -x <commit on main>
```

A fix can also reach `main` through a merge commit instead of a squash
(#801 in 0.1.27). Pick the merge commit, and name its parent on `main`:
`git cherry-pick -x -m 1 <merge commit>`; without `-m 1` Git refuses a
merge commit.

Each commit comes whole: the fix, its tests (`tests/real_bugs/`,
`tests/ui/`), its changes to `known_failures.json`, `KNOWN_MISSES` and
`.cargo/mutants.toml`, and the entry it removes from the book's "Known
bugs". Nothing else comes: no middle-digit work, no developer notes, no
fix of another kind. A conflict is resolved toward the old code (a name,
a place); when the fix needs code that belongs to 0.2, stop: the valve
does not apply, and [a fix the valve cannot
carry](#a-fix-the-valve-cannot-carry) says what happens.
v0.1.22 has no `## [Yayımlanmadı]`: the entry of each fix goes under a
new one. On a conflict in `.test-baseline` or `.github/badges.json`, run
`scripts/check-consistency.ps1 -Update`, which writes both files again;
they are never edited by hand.

Then steps 1a to 1e as written, on this branch, with `0.1.22` as the old
number and `0.1.23` as the new one, and with `--base patch/0.1.23` in
`gh pr create`. The description pairs each commit of `main` with its copy
on the branch.

**V3. CI.** Nothing is pushed to `patch/0.1.23` directly: everything
reaches it through a pull request. The checks of a pull request run
there as on `main` (their trigger is `pull_request`, for any base), but
the branch has no ruleset, so GitHub does not hold the merge until the
ten required checks of `main` pass. Read each of them in the log, by its
name (AGENTS.md, "Verifying CI from the logs"). These two commands list
the ten names from `main`'s ruleset:

```powershell
$id = gh api repos/volt-hdl/volt/rulesets --jq '.[] | select(.name == \"main protection\") | .id'
gh api "repos/volt-hdl/volt/rulesets/$id" --jq '.rules[] | select(.type == \"required_status_checks\") | .parameters.required_status_checks[].context'
```

"Known failures" and "Mutation exclusions" read the state of each issue
they name from GitHub as it is today. When one of them is red on the
branch's pull request because an issue it names was closed on `main`
after v0.1.22, the valve waits for a change to those checks (ADR-0184,
"Sınırlar"): an agent stops and reports it.

The dry run of the branch is step 1f with `$branch = 'chore/release-0.1.23'`.

**V4. A dry run of the merged commit.** Step 2, on the valve's branch,
selected by commit:

```powershell
git fetch origin
$branch = 'patch/0.1.23'
$head = git rev-parse "origin/$branch"
gh workflow run release.yml --ref $branch
$run = $null
foreach ($i in 1..12) {
    Start-Sleep 5   # the new run takes a few seconds to appear
    $run = gh run list --workflow release.yml --branch $branch --event workflow_dispatch --commit $head --limit 1 --json databaseId --jq '.[].databaseId'
    if ($run) { break }
}
if (-not $run) { throw "no dry run of $head on $branch" }
gh run watch $run --exit-status
gh run view $run --log | Select-String 'Smoke test [a-z0-9_-]+: volt|notice\]Dry run of Volt'
```

Four `Smoke test <target>: volt 0.1.23 (<commit>)` lines, where
`<commit>` is the short hash of `$head`.

**V5. The nightly runs.** Scheduled runs test `main` alone, so step 3
runs the four workflows by hand on the branch and checks those runs:

```powershell
$branch = 'patch/0.1.23'
$head = git rev-parse "origin/$branch"
foreach ($w in 'difftest.yml', 'metamorphic-nightly.yml', 'fuzz-nightly.yml', 'fuzz-compile-nightly.yml') { gh workflow run $w --ref $branch }
```

Wait for the four, then:

```powershell
$problems = 0
foreach ($w in 'difftest.yml', 'metamorphic-nightly.yml', 'fuzz-nightly.yml', 'fuzz-compile-nightly.yml') {
    $line = gh run list --workflow $w --branch $branch --event workflow_dispatch --commit $head --limit 1 --json databaseId,status,conclusion --jq '.[] | [.databaseId, .status, .conclusion] | @tsv'
    if (-not $line) { Write-Host "${w}: no run of $head on $branch"; $problems++; continue }
    $id, $status, $conclusion = $line -split "`t"
    Write-Host "${w}: run $id, $status $conclusion"
    if ($status -ne 'completed' -or $conclusion -ne 'success') { $problems++ }
}
"$problems nightly problem(s)"
```

Expected: four lines that end in `completed success`, then
`0 nightly problem(s)`. The runs read the Rust caches and the fuzz
corpora of `main` and write nothing `main` reads. A red metamorphic run
opens or updates the nightly issue, as a red night does.

**V6. Tag, release, publish** (maintainer). Step 4 with the branch in
place of `main`:

```powershell
git fetch origin
git tag -a v0.1.23 -m "Volt 0.1.23" origin/patch/0.1.23
git push origin v0.1.23
```

Then steps 5 to 8 as written. `release.yml` and `book.yml` do not depend
on the branch of the tagged commit: the book's root moves to the book of
v0.1.23, `/dev/` stays the book of `main`, and the install scripts
install v0.1.23 once step 7 marks it latest.

**V7. Record the release on `main`.** A pull request into `main` brings
three things: in `CHANGELOG.md`, the `## [0.1.23] - <date>` section of
the branch, as it is, between `## [Yayımlanmadı]` and `## [0.1.22]`,
with the entries of the fixes taken out of `## [Yayımlanmadı]`;
`docs/release-notes/v0.1.23.md`; and `main`'s version number 0.1.23
(step 1a, with `0.1.22` as the old number) with the status line of
`README.md`. The version on `main` stays the latest release's, as
"Before release day" expects. The recorded output of the book on `main`
stays as it is: `/dev/` describes `main`.

**V8. Delete the branch** (maintainer), after step 8:

```powershell
git push origin --delete patch/0.1.23
```

The tag keeps the commit; the book's root and the GitHub Release follow
the tag. A later silent wrong result while the boundary still stands
takes a new valve from the new latest tag: `patch/0.1.24` from v0.1.23.

### A fix the valve cannot carry

When the fix of a silent wrong result needs code that belongs to 0.2 (it
applies to the latest tag just by bringing 0.2 behavior with it), the
valve does not apply (ADR-0184 §7):

1. When the middle-digit work on `main` passes the four questions above,
   0.2.0 leaves early and carries the fix.
2. When it does not, the fix waits for 0.2.0. Until then the bug is an
   item of "Known issues" of the latest release: a pull request adds it
   to that release's notes on `main` (`docs/release-notes/v0.1.22.md`
   in the example), and the maintainer puts the same text into the notes
   of the published GitHub Release. The item links the issue, says which
   input gives a wrong result, and gives a workaround that was tested
   with the binary of the latest release and gave the right result; with
   no tested workaround it says "no workaround".
3. Meanwhile the middle-digit work that does not pass the four questions
   comes before other work, so that 0.2.0, and the fix with it, can
   leave.

The maintainer may depart from this rule; the reason goes into the
description of the release pull request.

## The patch rules

A patch release (`0.Y.Z`, `Z > 0`) brings fixes and nothing else
(ADR-0100 §1). Before the release pull request, read every entry under
`## [Yayımlanmadı]` in `CHANGELOG.md` and check:

- **No new feature**, no new CLI option, no new diagnostic code, no new
  JSON field.
- **The exception is a silent wrong result.** A fix of a bug that looked
  successful and gave a wrong result may reject input that the previous
  release accepted. The entry is marked "**Davranış değişikliği.**" and
  goes under "Behavior changes".
- **An ADR may extend these rules** for one kind of change; the entry
  names that ADR. ADR-0119 (İ3) allows a migration warning: a new warning
  that marks the places whose meaning changes in the next middle digit,
  changes no rule and rejects no input (`W2015` in 0.1.1, `W2016` in
  0.1.2).
- **Diagnostic text** (message, reason, note, help, `volt explain`) and
  the content of a machine suggestion may change (ADR-0125 §7), when no
  new code, option or JSON field comes with the change, the input that
  triggers the diagnostic stays the same, and the generated SV, SVA, SDC
  and driver output stay the same. Codes whose machine suggestion is
  added, changed or removed are listed under "Behavior changes"; text
  fixes alone are summed up in one line ("The diagnostic text of N codes
  was corrected"). A diagnostic that now appears, or no longer appears,
  for some input is a different matter: ADR-0100 judges it, not §7.

An entry that breaks these rules needs v0.2.0, and a patch release then
no longer comes from `main` ([Which branch a patch release comes
from](#which-branch-a-patch-release-comes-from)).

A fix of a silent wrong result does not wait for other fixes: it calls
for a patch release of its own (ADR-0100 §4), within the limit of
[Scope](#scope).

## Scope

The milestone of a release is its scope (maintainer's decisions,
2026-11-28 and 2026-12-03):

- The release leaves when the work in its milestone is done.
- Other open work is not put into the milestone. It is tracked with the
  `silent-wrong` label and the maintainer's triage notes.
- A milestone stays small: one family of related issues. It holds two to
  five issues that are not silent wrong results. Fixes of silent wrong
  results do not count toward that limit.
- Fixes of silent wrong results have a window of three days. The window
  opens when the earliest fix of a silent wrong result in the milestone
  is merged. Every fix of a silent wrong result merged within the window
  goes into the release. When the window closes, the work that is not
  merged moves to the next milestone, and the release leaves.
- A new silent wrong result of high impact calls for a release in the
  middle of a milestone (ADR-0100 §4).

## Before release day

- `main` is green, and the latest dry run on `main` is green.
- Every entry under `## [Yayımlanmadı]` passes the
  [patch rules](#the-patch-rules).
- The version is the same in `Cargo.toml` (`[workspace.package]`),
  `crates/volt-sv-emit/src/lib.rs` (`VOLT_VERSION`) and
  `editors/vscode/package.json`: the previous release's, `0.1.2`. Step 1
  raises it.

## 1. The release pull request

Start from an up-to-date `main`:

```powershell
git switch main
git pull --ff-only
git switch -c chore/release-0.1.3
```

The pull request has two commits: the new version number, then the
changelog, the release notes, the README and the book. The book's output
is recorded with a binary built from the commit that carries the new
number.

### 1a. The version number

The number appears in these files:

| File | What changes |
|---|---|
| `Cargo.toml` | `version` in `[workspace.package]` |
| `crates/volt-sv-emit/src/lib.rs` | `VOLT_VERSION` |
| `editors/vscode/package.json` | `"version"` |
| `editors/vscode/package-lock.json` | `"version"` of the package, twice |
| `editors/vscode/README.md` | the `.vsix` file name, twice |
| `tests/fixtures/counter.expected.sv` | the `// Version:` line |
| `crates/volt-driver/tests/golden/Table.sv` | the `// Version:` line |
| `Cargo.lock` | the version of every workspace crate |
| `fuzz/Cargo.lock` | the version of the seven crates the fuzz targets use: `volt-span`, `volt-diagnostics`, `volt-ast`, `volt-syntax`, `volt-hir`, `volt-ir`, `volt-sv-emit` (the last three since 0.1.27, for `compile_never_panics`) |
| `fuzz-libafl/Cargo.lock` | the version of the four crates its target uses: `volt-span`, `volt-diagnostics`, `volt-ast`, `volt-syntax`, for the LibAFL night (ADR-0168, ADR-0195) |

The `Cargo.toml` of each crate under `crates/` takes its version from
`[workspace.package]` (`version.workspace = true`), and so does a new
crate (`volt-ir` since 0.1.23): no crate's own `Cargo.toml` changes, and
its version appears in `Cargo.lock`.

`release.yml` checks that the Cargo version, the VS Code extension's
version and the tag agree; a `cli_tests` test checks that
`volt --version` prints the Cargo version. Without the two `// Version:`
lines, `emit_tests`, `cli_tests` and `sim_golden_tests` fail.

```powershell
$old = '0.1.2'; $new = '0.1.3'
$edits = [ordered]@{
    'Cargo.toml'                               = 'version = "{0}"'
    'crates/volt-sv-emit/src/lib.rs'           = 'VOLT_VERSION: &str = "{0}"'
    'editors/vscode/package.json'              = '"version": "{0}"'
    'editors/vscode/package-lock.json'         = '"version": "{0}"'
    'editors/vscode/README.md'                 = 'volt-hdl-{0}.vsix'
    'tests/fixtures/counter.expected.sv'       = '// Version: {0}'
    'crates/volt-driver/tests/golden/Table.sv' = '// Version: {0}'
}
foreach ($name in $edits.Keys) {
    $f = Join-Path $PWD $name
    $t = [IO.File]::ReadAllText($f)
    $from = $edits[$name] -f $old
    if (-not $t.Contains($from)) { Write-Host "${name}: '$from' not found"; continue }
    [IO.File]::WriteAllText($f, $t.Replace($from, ($edits[$name] -f $new)))
}
cargo update --workspace --offline
cargo update --manifest-path fuzz/Cargo.toml --offline --workspace
cargo update --manifest-path fuzz-libafl/Cargo.toml --offline --workspace
git diff --stat
```

No `not found` line, and `git diff --stat` shows ten files with one line
per occurrence. With 14 workspace crates:

```text
 Cargo.lock                               | 28 ++++++++++++++--------------
 Cargo.toml                               |  2 +-
 crates/volt-driver/tests/golden/Table.sv |  2 +-
 crates/volt-sv-emit/src/lib.rs           |  2 +-
 editors/vscode/README.md                 |  4 ++--
 editors/vscode/package-lock.json         |  4 ++--
 editors/vscode/package.json              |  2 +-
 fuzz-libafl/Cargo.lock                   |  8 ++++----
 fuzz/Cargo.lock                          | 14 +++++++-------
 tests/fixtures/counter.expected.sv       |  2 +-
 10 files changed, 34 insertions(+), 34 deletions(-)
```

`fuzz-libafl-nightly.yml` reads `fuzz-libafl/Cargo.lock` with
`cargo metadata --locked`, which fails while the lock file holds the
previous version.

A larger count in `editors/vscode/package-lock.json` means that a
dependency has the old number as its own version: undo that line.

```powershell
just check
git add Cargo.toml Cargo.lock fuzz/Cargo.lock fuzz-libafl/Cargo.lock crates/volt-sv-emit/src/lib.rs `
    editors/vscode/package.json editors/vscode/package-lock.json editors/vscode/README.md `
    tests/fixtures/counter.expected.sv crates/volt-driver/tests/golden/Table.sv
git commit -m "chore(release): bump the version to 0.1.3"
```

### 1b. The changelog

In `CHANGELOG.md`, the `## [Yayımlanmadı]` heading becomes
`## [0.1.3] - <today>`:

```powershell
$f = Join-Path $PWD 'CHANGELOG.md'
$t = [IO.File]::ReadAllText($f)
$t = $t -replace '(?m)^## \[Yay\S+\]$', "## [0.1.3] - $(Get-Date -Format yyyy-MM-dd)"
[IO.File]::WriteAllText($f, $t)
git diff --stat
```

The same in Git Bash:

```sh
sed -i "s/^## \[Yayımlanmadı\]\$/## [0.1.3] - $(date +%F)/" CHANGELOG.md
```

`git diff --stat` shows `CHANGELOG.md | 2 +-`: one heading, nothing else.
Then check by hand that every entry of the new `[0.1.3]` section marked
"**Davranış değişikliği.**" sits under its `### Behavior changes`
(ADR-0100 §3), and that the section has no behavior change in it that the
patch rules do not allow.

An entry may name an ADR with the status it had when the entry was
written ("ADR-0140 önerisi", "ADR-0121, Önerildi"). Compare each such
mention in the new section with the `> Statü:` line of the ADR in
`docs/adr/`: when the ADR is now `Uygulandı` or `Kabul edildi`, drop the
old status from the entry; when it is still `Önerildi`, leave the entry
as it is and say so in the pull request.

### 1c. The release notes

`docs/release-notes/v0.1.3.md`, in English, becomes the body of the
GitHub Release (ADR-0105):

- The top line is `# Volt 0.1.3`, followed by a short summary: what the
  release fixes, and whether upgrading is recommended.
- The earliest `##` section is `## Behavior changes`. It is built from
  the entries of the `[0.1.3]` section marked "**Davranış
  değişikliği.**": one item for each, in English, with its issue link,
  saying what 0.1.2 did and what 0.1.3 does for the same input. Codes
  whose machine suggestion was added, changed or removed are items there
  too; diagnostic text fixes are one line (ADR-0125 §7). When nothing
  changed, the section says "None."; it is never left out (ADR-0100 §3).
- What 0.1.2 did is measured with the published 0.1.2 (`volt --version`
  of the installed one), not with an earlier commit of `main` and not
  taken from a pull request's table: `main` may already hold another
  change of the same release. In v0.1.24, #757 described a unit with two
  `@mmio` modules on a `main` that had #751; the published 0.1.23 did not
  compile such a unit.
- Bugs that the release still has go under a "Known issues" section, as
  in `docs/release-notes/v0.1.2.md`.
- The summary ends with a trend line (maintainer's decision,
  2026-12-06). It says how many fixes of silent wrong results the
  release brings and how many new silent wrong results were found since
  the previous release. It also says how each of the two "Known bugs"
  lists of the book changed since the previous release: "Wrong results
  without a diagnostic" and "Errors, false warnings and failures", each
  as "from N to M". Nobody writes these numbers by hand. The fixes are
  the closed issues of the release's milestone with the `silent-wrong`
  label. The new ones are the issues with that label opened after the
  previous release commit. The list sizes come from comparing
  `book/src/limitations.md` as the release has it with the same file at
  the previous release's tag (`git show v0.1.2:book/src/limitations.md`),
  entry by entry. Count after 1d has brought "Known bugs" up to date:

```powershell
$prev = 'v0.1.2'; $milestone = 'v0.1.3'
function Measure-KnownBugs([string[]]$lines) {
    $count = [ordered]@{ 'Wrong results without a diagnostic' = 0; 'Errors, false warnings and failures' = 0 }
    $list = $null
    foreach ($line in $lines) {
        if ($line -match '^\*\*(Wrong results without a diagnostic|Errors, false warnings and failures)\.\*\*') { $list = $Matches[1] }
        elseif ($line -match '^#') { $list = $null }
        elseif ($list -and $line -match '^- \[#\d+\]') { $count[$list]++ }
    }
    $count
}
$before = Measure-KnownBugs (git show "${prev}:book/src/limitations.md")
$after = Measure-KnownBugs (Get-Content book/src/limitations.md -Encoding utf8)
foreach ($k in $after.Keys) { "${k}: from $($before[$k]) to $($after[$k])" }
$since = git log -1 --format=%cI $prev
$fixed = gh issue list -R volt-hdl/volt --milestone $milestone --label silent-wrong --state closed --json number --jq 'length'
$found = gh issue list -R volt-hdl/volt --label silent-wrong --state all --search "created:>=$since" --json number --jq 'length'
"fixes of silent wrong results: $fixed; new silent wrong results found: $found"
```

Then check the notes:

```powershell
python scripts/release/notes.py --check
python scripts/release/notes.py --build 0.1.3 (Join-Path $env:TEMP 'volt-0.1.3-notes.md')
```

The check prints `0 failure(s)`. The second command writes the body of
the GitHub Release as `release.yml` builds it, to read before the pull
request. Remove the file once it is read:

```powershell
Remove-Item (Join-Path $env:TEMP 'volt-0.1.3-notes.md')
```

### 1d. README and the book

**README.** In the status note, `Version 0.1.2 is the latest release`
becomes `Version 0.1.3 is the latest release`.

**Book.** The book at https://volthdl.org/ describes the latest release.
These pages show the version and output of `volt`:

| Page | What changes |
|---|---|
| `book/src/setup.md` | both `volt --version` outputs, "This book describes Volt 0.1.3.", both `volt doctor` outputs |
| `book/src/tour/install.md` | "recorded with Volt 0.1.3", the `volt --version` output, both `volt doctor` outputs |
| `book/src/tour/new-check-build.md` | "recorded with Volt 0.1.3", the `// Version:` line of the generated SV |
| `book/src/limitations.md` | "Known bugs": the entries of the bugs 0.1.3 fixes leave; every open bug a user of 0.1.3 can hit has an entry, with its issue and a workaround; the two list headings say "These open bugs of Volt 0.1.3" |

The open bugs for "Known bugs" come from the open issues with the
`silent-wrong` label, the open bugs of the later milestones and of no
milestone, and the maintainer's triage notes ([Scope](#scope)). Silent wrong
results and suspected ones go in the list "Wrong results without a
diagnostic", the others in "Errors, false warnings and failures"; the
"Known issues" section of the release notes says the same. When the
release changes the SystemVerilog generator, build the entries and
paragraphs that quote generated SystemVerilog again with the new binary
and compare: a fix elsewhere can change the quoted line, or turn an error
of the tool into a wrong result (#135 in v0.1.20).

Output in the book comes from a real run on the system the page names,
never typed by hand (AGENTS.md, "Book writing rules"). Build `volt` from
the commit of step 1a and record each output block again with it:

```powershell
cargo build -p volt-driver
$env:PATH = "$PWD\target\debug;$env:PATH"
volt --version
```

`volt --version` prints `volt 0.1.3 (<commit>)`, where `<commit>` is the
short hash of the commit of step 1a (`git rev-parse --short HEAD`).

`volt doctor` is recorded twice on each of the two pages, from the home
folder (the pages replace the user name with `you`): once with Docker
Desktop running, and once with Docker Desktop installed but not running.
For the second one, quit Docker Desktop, wait until `docker info` fails,
record, and start it again.

An agent does not quit Docker Desktop on the maintainer's machine. When
Docker Desktop is not running at the start (`docker info` fails), the
agent starts it, waits until `docker info` succeeds, records the
output with Docker Desktop running, leaves it running and says so in the pull request. It records
the second output with Docker Desktop running, pointing
`DOCKER_HOST` at a named pipe that does not exist for that one command:

```powershell
Set-Location $HOME
$env:DOCKER_HOST = 'npipe:////./pipe/volt_no_such_docker_engine'
docker info *> $null; "docker info exit=$LASTEXITCODE"   # 1: the daemon is not reachable
volt doctor
Remove-Item Env:DOCKER_HOST
```

`volt doctor` asks the daemon through `docker info`, so the code path is
the same as with Docker Desktop stopped: the `test, run`, `verify` and
`docker` lines say that the daemon is not running. The pull request says
that the output was recorded this way. When an image is not downloaded on the
recording machine, `volt doctor` prints `image not downloaded yet` under
its line; record the output as it is.

A page
whose output is recorded again for another reason also gets the line
"recorded with Volt 0.1.3"; a page that is not recorded again keeps its
line. `docs/roadmap.md` is not part of the release pull request.

### 1e. Check, commit, open the pull request

```powershell
just check
just consistency
just clippy-strict
git add CHANGELOG.md README.md docs/release-notes/v0.1.3.md `
    book/src/setup.md book/src/tour/install.md book/src/tour/new-check-build.md `
    book/src/limitations.md
git commit -m "chore(release): Volt 0.1.3"
git status --short
```

Add every other book page you recorded again to the `git add` line, and
the other files the release commit changes: the inventories in
`docs/design/` whose rows of the issues the release closes you marked,
and `.cargo/mutants.toml` when `just check` printed that `expect:` lines
name an old line number (`python scripts/ci/mutants_exclusions.py check
--offline --fix-lines` writes today's numbers into those lines and
changes nothing else; write them that way, not by hand).
`git status --short` prints nothing: no change is left out of the
commit. Then write the pull request's description into a file (it says
which ADR allows each behavior change), push and wait for CI:

```powershell
git push -u origin chore/release-0.1.3
gh pr create --title "chore(release): Volt 0.1.3" --body-file (Join-Path $env:TEMP 'release-0.1.3-pr.md')
gh pr checks --watch
```

An agent waits at most 60 minutes in each wait command, here and in 1f,
and reports what did not arrive when the time runs out (AGENTS.md,
"Waiting for CI").

The maintainer merges the pull request when CI is green.

### 1f. A dry run of the branch

A dry run of the branch finds a version that does not agree, an archive
that does not start or an install script that fails, before the merge.
It publishes nothing, so agents may run it. It runs on the pushed
commit; the selection by commit below fails instead of watching another
run:

```powershell
$branch = 'chore/release-0.1.3'
$head = git rev-parse HEAD
gh workflow run release.yml --ref $branch
$run = $null
foreach ($i in 1..12) {
    Start-Sleep 5   # the new run takes a few seconds to appear
    $run = gh run list --workflow release.yml --branch $branch --event workflow_dispatch --commit $head --limit 1 --json databaseId --jq '.[].databaseId'
    if ($run) { break }
}
if (-not $run) { throw "no dry run of $head on $branch" }
gh run watch $run --exit-status
gh run view $run --log | Select-String 'Smoke test [a-z0-9_-]+: volt|notice\]Dry run of Volt'
```

Four `Smoke test <target>: volt 0.1.3 (<commit>)` lines, one per
platform, where `<commit>` is the short hash of `$head`, and the run's
summary page says "Skipped: the publish job". Report the run ID in a
comment on the pull request.

A job on `macos-latest` (`Build aarch64-apple-darwin`, `Install scripts
aarch64-apple-darwin`) can fail before it starts, with "The job was not
acquired by Runner of type hosted even after multiple attempts": GitHub
had no macOS arm64 runner free. That is not a fault of the code. An
agent stops and reports it; the maintainer runs the failed jobs again
with `gh run rerun <run> --failed` and checks the smoke test lines of
the new attempt. The same job can also end as `cancelled` instead of
`failure` with the same message; `--failed` runs a cancelled job again
too. It can take several attempts, some hours apart, before a runner is
free: for v0.1.11 the job was cancelled this way twice and ran on the
third attempt.

A build job can also fail after the build and the smoke test passed, when
`actions/upload-artifact` hits a network error ("Failed to
CreateArtifact: Unable to make request: ENOTFOUND", run 52378671428,
attempt 4). That is not a fault of the code either: the failed job is
started again in the same way.

## 2. A dry run of the merged commit

```powershell
git switch main
git pull --ff-only
gh workflow run release.yml --ref main
Start-Sleep 10   # the new run takes a few seconds to appear
$run = gh run list --workflow release.yml --branch main --limit 1 --json databaseId --jq '.[0].databaseId'
gh run watch $run --exit-status
gh run view $run --log | Select-String 'Smoke test [a-z0-9_-]+: volt|notice\]Dry run of Volt'
gh run view $run --json headSha --jq .headSha
git rev-parse HEAD
```

Four `Smoke test <target>: volt 0.1.3 (<commit>)` lines, one per
platform, and the two commit hashes are the same. The run's summary page
says "Skipped: the publish job".

## 3. The nightly runs

Before the tag, the latest nightly runs of the differential test, the
metamorphic test, the parser's fuzzer and the whole compiler's fuzzer are
green on a `main` that holds the commit the tag goes on. If one of them
is red, no tag is set until the cause of the failure is understood
(maintainer's decision, 2026-11-27).
The pull request's own checks do not replace them: the nightly runs are
the large ones (the differential test's large run, the metamorphic test
with the nightly seed, the fuzzers on the nightly corpora). The LibAFL
night (`fuzz-libafl-nightly.yml`) is not in the list: it is for
information, and what it finds becomes an issue (ADR-0195).

Two red runs of v0.1.27 show what an understood cause is. Verilator
stopped with an internal error, so the shard compared nothing (#797, run
52536588277): the test runs again with a new seed
(`gh workflow run difftest.yml --ref main -f seed=<n>`). The reference
model lacked a rule, while the compiler was right and gave the same
diagnostics as the previous release (#807, run 52539858756): the
maintainer accepts such a run. Changing the seed until a run is green is
not evidence. The command below counts an accepted red run as a problem
all the same.

```powershell
git fetch origin
$release = git rev-parse origin/main
$problems = 0
foreach ($w in 'difftest.yml', 'metamorphic-nightly.yml', 'fuzz-nightly.yml', 'fuzz-compile-nightly.yml') {
    $line = gh run list --workflow $w --branch main --event schedule --limit 1 --json databaseId,headSha,status,conclusion --jq '.[] | [.databaseId, .headSha, .status, .conclusion] | @tsv'
    if (-not $line) { Write-Host "${w}: no scheduled run on main"; $problems++; continue }
    $id, $sha, $status, $conclusion = $line -split "`t"
    git merge-base --is-ancestor $release $sha
    $holds = ($LASTEXITCODE -eq 0)
    Write-Host "${w}: run $id on $sha, $status $conclusion, holds $($release.Substring(0, 8)): $holds"
    if ($status -ne 'completed' -or $conclusion -ne 'success' -or -not $holds) { $problems++ }
}
"$problems nightly problem(s)"
```

Expected: four lines that end in `completed success` and `True`, then
`0 nightly problem(s)`. `True` means that the run tested the commit of
the tag or a later `main` commit that contains it. A scheduled run starts
some hours after its time in the workflow file, so a release merged in
the evening is tested by the next night's runs. `False` on a green run
means that the run predates the release commit: wait for the next night,
or start the four workflows on `main` by hand
(`gh workflow run <file> --ref main`) and check their runs with
`--event workflow_dispatch` in place of `--event schedule`.

## 4. Tag and push

The tag goes on the commit the dry run and the nightly runs tested:

```powershell
git fetch origin
git tag -a v0.1.3 -m "Volt 0.1.3" origin/main
git push origin v0.1.3
```

The tag is exactly `v0.1.3`, no suffix (ADR-0100). The push starts
`release.yml` (release run) and `book.yml` (the book's root moves to
v0.1.3).

The book's root moves at this push, not when the GitHub Release is
published in step 7: `book.yml` puts the book of the latest release tag
at https://volthdl.org/, whether that tag has a published Release or
not (observed with v0.1.3). From the push until step 7, the root
describes 0.1.3 while the install scripts, which take
`releases/latest`, still install 0.1.2. Go through steps 5 to 7 without
a break; if the release run fails, delete the tag ([Undo](#undo-a-wrong-tag-before-publishing)),
which also moves the root back.

## 5. Watch the release run

```powershell
$run = gh run list --workflow release.yml --event push --limit 1 --json databaseId --jq '.[0].databaseId'
gh run watch $run --exit-status
gh release view v0.1.3 --json isDraft,name,assets --jq '.name, .isDraft, .assets[].name'
```

Expected: `Volt 0.1.3`, `true` (a draft), and eight files:
`volt-x86_64-pc-windows-msvc.zip`, `volt-x86_64-unknown-linux-musl.tar.gz`,
`volt-x86_64-apple-darwin.tar.gz`, `volt-aarch64-apple-darwin.tar.gz`,
`volt-hdl-0.1.3.vsix`, `install.sh`, `install.ps1`, `SHA256SUMS`.

If the run fails before `publish`, nothing was published: fix it on
`main`, delete the tag (step "Undo" below) and start again from step 2.

## 6. Check the draft's files

Download them into an empty folder:

```powershell
$dir = Join-Path $HOME 'volt-0.1.3-check'
New-Item -ItemType Directory -Force $dir | Out-Null
Set-Location $dir
gh release download v0.1.3 -R volt-hdl/volt
```

Check every file against `SHA256SUMS`, and that the list and the folder
hold the same files:

```powershell
$failed = 0
foreach ($line in Get-Content SHA256SUMS) {
    if ($line -notmatch '^([0-9a-f]{64}) [ *](.+)$') { Write-Host "unreadable line: $line"; $failed++; continue }
    $expected = $Matches[1]
    $name = $Matches[2]
    if (-not (Test-Path -LiteralPath $name)) { Write-Host "${name}: MISSING"; $failed++; continue }
    $actual = (Get-FileHash -Algorithm SHA256 -LiteralPath $name).Hash.ToLower()
    if ($actual -eq $expected) { Write-Host "${name}: OK" } else { Write-Host "${name}: FAILED"; $failed++ }
}
$listed = @(Get-Content SHA256SUMS).Count
$present = @(Get-ChildItem -File | Where-Object Name -ne 'SHA256SUMS').Count
if ($listed -ne $present) { Write-Host "SHA256SUMS lists $listed files, the folder has $present"; $failed++ }
"$failed problem(s)"
```

Expected: seven `OK` lines and `0 problem(s)`.

Check the provenance attestation of every file but `SHA256SUMS`:

```powershell
$failed = 0
foreach ($f in Get-ChildItem -File -Name | Where-Object { $_ -ne 'SHA256SUMS' }) {
    gh attestation verify $f -R volt-hdl/volt
    if ($LASTEXITCODE -ne 0) { Write-Host "${f}: attestation NOT verified"; $failed++ }
}
"$failed attestation problem(s)"
```

Expected: `0 attestation problem(s)`. Files from a dry run have no
attestation, so the same command reports a problem for each of them.

## 7. Publish

Read the draft's notes on the Releases page, then:

```powershell
gh release edit v0.1.3 --draft=false --latest
```

Do not mark it as a pre-release: the install scripts and the book's links
use `releases/latest`, which ignores drafts and pre-releases (ADR-0096).

## 8. After publishing

```powershell
gh workflow run install.yml
gh run list --workflow book.yml --limit 2
```

The `One-line install` jobs of `install.yml` now install 0.1.3 instead of
0.1.2. The book run that the tag push started in step 4 has already put
the v0.1.3 book at https://volthdl.org/; publishing does not rebuild it.
The `book.yml` list shows that run and the run on `main` it started.

## Undo (a wrong tag, before publishing)

```powershell
gh release delete v0.1.3 --yes
git push origin :refs/tags/v0.1.3
git tag -d v0.1.3
gh workflow run book.yml --ref main
```

The last command rebuilds the site: the root goes back to the book of
the latest release tag that is left, v0.1.2 (ADR-0100 §6). A provenance attestation, once written, stays in the public
log; it names the commit, and a later release of the same version from a
different commit gets its own.

## Appendix: the release commit of v0.1.0

Step 1 as it was run for v0.1.0, the earliest release, kept as a record.
It does not apply to a later release: the F0 heading and the "no release
yet" texts are gone, and step 1 above replaces it.

Start from an up-to-date `main`:

```powershell
git switch main
git pull --ff-only
git switch -c chore/release-0.1.0
```

In `CHANGELOG.md`, the `## [Yayımlanmadı]` heading becomes
`## [0.1.0] - <today>`. The old phase heading
`## [0.1.0] - 2026-09-03 — F0 tamamlandı` was a development phase, not a
release; rename it so that `[0.1.0]` appears once:

```powershell
$f = Join-Path $PWD 'CHANGELOG.md'
$t = [IO.File]::ReadAllText($f)
$t = $t -replace '(?m)^## \[0\.1\.0\] - 2026-09-03 .+$', '## F0 aşaması - 2026-09-03 — sürüm değil'
$t = $t -replace '(?m)^## \[Yay\S+\]$', "## [0.1.0] - $(Get-Date -Format yyyy-MM-dd)"
[IO.File]::WriteAllText($f, $t)
git diff --stat
```

The same in Git Bash:

```sh
sed -i -e "s/^## \[0\.1\.0\] - 2026-09-03 — F0 tamamlandı\$/## F0 aşaması - 2026-09-03 — sürüm değil/" \
       -e "s/^## \[Yayımlanmadı\]\$/## [0.1.0] - $(date +%F)/" CHANGELOG.md
```

`git diff --stat` shows `CHANGELOG.md | 4 ++--`: two headings, nothing
else. Then, under `### Behavior changes` of the new `[0.1.0]` section,
collect the entries marked "**Davranış değişikliği.**" further down
(ADR-0100 §3), by hand.

### README and roadmap: the "no release yet" texts

Four places in `README.md` and one section of `docs/roadmap.md` say that
no release exists. Change them in the same commit.

**a. README, status note.** Replace:

```markdown
> **Status:** early-stage project (started 2026-09). No release has been
> published yet: build Volt from source ([Installation](#installation)).
> Not used in production. No silicon. See [Limitations](#limitations).
```

with:

```markdown
> **Status:** early-stage project (started 2026-09). Version 0.1.0 is the
> earliest release; it makes no stability promise. Not used in production.
> No silicon. See [Limitations](#limitations).
```

**b. README, Installation.** Delete this paragraph (below the Linux and
macOS command):

```markdown
**No release has been published yet.** Until then, both commands print
`No Volt release has been published yet.` with the command that builds
Volt from source, and install nothing. Use **From source** below.
```

**c. README, Installation, VS Code.** Replace:

````markdown
**VS Code:** until the earliest release, package the extension from
source (Node.js 18 or later):

```sh
cd editors/vscode
npm ci
npx vsce package
code --install-extension volt-hdl-0.1.0.vsix
```

The extension starts
````

with:

```markdown
**VS Code:** download `volt-hdl-<version>.vsix` from the
[latest release](https://github.com/volt-hdl/volt/releases/latest) and
install it with `code --install-extension volt-hdl-<version>.vsix`. The
extension starts
```

**d. README, Limitations.** Replace:

```markdown
- **The VS Code extension is not published.** Until the earliest
  release, package it from `editors/vscode/` (see
  [Installation](#installation)); it is not on the Visual Studio
  Marketplace or Open VSX.
```

with:

```markdown
- **The VS Code extension is not on the Visual Studio Marketplace or
  Open VSX.** Each release carries it as a `.vsix` file.
```

**e. Roadmap.** Finished items leave `docs/roadmap.md`. Delete the whole
`## Toward v0.1` section: from its heading down to, not including,
`## Next`.

Then nothing that says "no release" is left. This command prints nothing:

```powershell
Select-String -Path README.md, docs/roadmap.md -Pattern 'published yet|until the earliest release|Toward v0.1'
```

Check, commit, open the pull request and wait for CI:

```powershell
just check
just consistency
git add CHANGELOG.md README.md docs/roadmap.md
git commit -m "chore(release): Volt 0.1.0"
git push -u origin chore/release-0.1.0
gh pr create --fill
gh pr checks --watch
```

Merge the pull request when CI is green.
