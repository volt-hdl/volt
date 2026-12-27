#!/usr/bin/env python3
"""Did the fuzzer fuzz? A fail-closed check of a libFuzzer run (ADR-0143, #305).

libFuzzer starts by running every input of its corpus once (the replay); the line
`#N INITED ...` ends it. `-max_total_time` counts from the start of the
process, replay included, so a run whose replay eats the budget stops right
after INITED and still exits 0: the PR job of run 45873059789 replayed for
923 s and fuzzed for 0 s, green. This script reads a time-stamped libFuzzer
log and fails the job when

  - libFuzzer did not start (no `INFO: Seed:` line),
  - the replay did not end (no INITED line),
  - the run did not end (no `Done N runs in T second(s)` line: a crash, a
    timeout or a killed step), or
  - the real fuzz time, INITED to Done, is below half the budget.

It writes the run's figures to the job summary: corpus size, replay time,
real fuzz time, exec/s after INITED (the run counter's growth from INITED
to Done over that time), slow units. With --merge-log (the nightly job) it
also reads the corpus merge and decides whether the corpus may be saved
(`corpus_ok` in $GITHUB_OUTPUT): the merge ended in one attempt, and the
replay of the merged corpus reached the coverage (cov) and features (ft)
the merge measured on the restored corpus with the same binary, within
--tolerance.

    cargo +nightly fuzz run T DIR -- ARGS 2>&1 | python3 scripts/ci/fuzz_health.py stamp --out fuzz.log
    python3 scripts/ci/fuzz_health.py check --log fuzz.log --budget 1800 [--merge-log merge.log ...]
    python3 scripts/ci/fuzz_health.py check --log run.log --budget 60      # a `gh run view --log` file
    python3 scripts/ci/fuzz_health.py night --event schedule --schedule "23 19 * * 1"
    python3 scripts/ci/fuzz_health.py comparison --due true --merges success --compare success
    python3 scripts/ci/fuzz_health.py --self-test

`stamp` echoes its input and writes each line to --out after the Unix time
it arrived (`1764122296.681 #116192 INITED cov: ...`). `check` also reads
the logs GitHub keeps (`gh run view <id> --log`), whose lines carry the
runner's ISO time.

`night` and `comparison` belong to the LibAFL night (ADR-0195), which
compares the two engines once a week: `night` decides from the cron line
that started the run whether the comparison is due, `comparison` fails when
it was due and did not succeed.
"""

from __future__ import annotations

import argparse
import io
import os
import re
import sys
import tempfile
import time
from dataclasses import dataclass, field
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import BinaryIO, Callable, TextIO

sys.dont_write_bytecode = True  # no __pycache__ in the checkout

# The real fuzz time must be at least this share of the budget (ADR-0143).
MIN_FUZZ_SHARE = 0.5
# How far the merged corpus' replay may fall below the merge's own cov/ft
# before the corpus is not saved (ADR-0143). It covers the 0.1-0.3 % gap
# measured on the dispatch runs; a possible cause, not verified, is that the
# merge and the replay run in two processes with different HashMap seeds.
DEFAULT_TOLERANCE = 0.01
ARTIFACT_KINDS = ("crash", "timeout", "oom", "leak", "slow-unit")

STAMP_RE = re.compile(r"^(\d+(?:\.\d+)?) (.*)$")
GITHUB_RE = re.compile(r"(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)(?:\.(\d+))?Z ?(.*)$")
SEED_RE = re.compile(r"^INFO: Seed: \d+")
CORPUS_RE = re.compile(r"^INFO: seed corpus: files: (\d+) min: \d+b max: \d+b total: (\d+)b")
STATUS_RE = re.compile(r"^#(\d+)\s+(INITED|NEW|REDUCE|pulse|DONE|RELOAD)\b(.*)$")
COV_RE = re.compile(r"\bcov: (\d+)")
FT_RE = re.compile(r"\bft: (\d+)")
CORP_RE = re.compile(r"\bcorp: (\d+)/")
DONE_RE = re.compile(r"^Done (\d+) runs in (\d+) second\(s\)")
SLOW_RE = re.compile(r"^Slowest unit: (\d+) s:")
# compile_never_panics' own line (fuzz/fuzz_targets/compile_never_panics.rs).
STAGES_RE = re.compile(r"^STAGES: runs ([1-9]\d*)((?: [a-z]+ \d+)+)$")
# Inputs the target leaves after the parse because their loops unroll too far
# (#782); above this share of the runs the night would no longer fuzz the
# compiler, so it is red.
MAX_SKIPPED_SHARE = 0.01
TIMEOUT_RE = re.compile(r"ERROR: libFuzzer: timeout after (\d+) seconds")
MERGE_START_RE = re.compile(r"^MERGE-OUTER: (\d+) files, (\d+) in the initial corpus")
MERGE_ATTEMPT_RE = re.compile(r"^MERGE-OUTER: attempt (\d+)")
MERGE_END_RE = re.compile(
    r"^MERGE-OUTER: (\d+) new files with (\d+) new features added; (\d+) new coverage edges"
)
ARTIFACT_LINE_RE = re.compile(r"Test unit written to \S*?(crash|timeout|oom|leak|slow-unit)-")

# LibAFL (libafl_libfuzzer, ADR-0168, ADR-0195). It has no -max_total_time
# and prints no INITED or Done line, so the step writes FUZZ-START before it
# starts the fuzzer and FUZZ-END with the exit code of GNU timeout after it,
# both through `stamp`. Exit 124 is timeout's "the command ran until the
# budget"; LibAFL stops on SIGINT without writing an artifact (probe of
# 2026-12-07). "We imported N inputs from disk." ends LibAFL's replay of the
# corpus; its status lines count the executions and LibAFL's own edges.
LIBAFL_START_RE = re.compile(r"^FUZZ-START\b")
LIBAFL_END_RE = re.compile(r"^FUZZ-END exit=(-?\d+)")
LIBAFL_IMPORT_RE = re.compile(r"^We imported (\d+) inputs from disk\.")
LIBAFL_GLOBAL_RE = re.compile(r"\(GLOBAL\) run time: .*?\bcorpus: (\d+), objectives: (\d+), executions: (\d+)")
LIBAFL_EDGES_RE = re.compile(r"\(CLIENT\).*?(?<![\w])edges: (\d+)/\d+")
LIBAFL_TIMEOUT_RE = re.compile(r"Timeout in fuzz run")
BUDGET_REACHED = 124  # GNU timeout's exit code when the command ran until the budget
FOUND_KINDS = ("crash", "timeout", "oom", "slow-unit")

# The two cron lines of the LibAFL night: Mondays with the engine comparison,
# the other days without it (ADR-0195). GitHub hands a run the line that
# started it (`github.event.schedule`), so the night keeps its day however
# late it starts; the clock at the start does not say it (the night of Monday
# 2026-12-14 started on Tuesday at 14:43 UTC, 19 h 20 min late).
LIBAFL_WORKFLOW = Path(__file__).resolve().parents[2] / ".github" / "workflows" / "fuzz-libafl-nightly.yml"
COMPARISON_CRON = "23 19 * * 1"
PLAIN_CRON = "23 19 * * 0,2-6"


def parse_lines(text: str) -> list[tuple[float, str]]:
    """(Unix time, text) of every time-stamped line; other lines are dropped."""
    out = []
    for raw in text.splitlines():
        m = STAMP_RE.match(raw)
        if m:
            out.append((float(m[1]), m[2]))
            continue
        m = GITHUB_RE.search(raw)
        if m:
            base = datetime.strptime(m[1], "%Y-%m-%dT%H:%M:%S").replace(tzinfo=timezone.utc)
            frac = float("0." + m[2]) if m[2] else 0.0
            out.append((base.timestamp() + frac, m[3]))
    return out


@dataclass
class Status:
    t: float
    runs: int
    cov: int | None
    ft: int | None
    corp: int | None


def status(t: float, runs: str, rest: str) -> Status:
    def num(rx: re.Pattern[str]) -> int | None:
        m = rx.search(rest)
        return int(m[1]) if m else None

    return Status(t, int(runs), num(COV_RE), num(FT_RE), num(CORP_RE))


@dataclass
class FuzzLog:
    start: float | None = None
    seed_files: int | None = None
    seed_bytes: int | None = None
    inited: Status | None = None
    last: Status | None = None  # the last status line (cov/ft at the end)
    done_t: float | None = None
    done_runs: int | None = None
    slow: list[int] = field(default_factory=list)
    timeouts: int = 0
    stages: str | None = None  # the last STAGES line, as shares of its runs
    skipped: tuple[int, int] | None = None  # its `skipped` count and its runs
    unrecorded: tuple[int, int] | None = None  # its `unrecorded` count and its runs (#790)
    # LibAFL only (read_libafl): a status line was seen, FUZZ-END's exit code,
    # the objectives (crash, timeout, oom inputs) of the last status line.
    engine: str = "libfuzzer"
    started: bool = False
    end_exit: int | None = None
    objectives: int = 0

    @property
    def replay(self) -> float | None:
        if self.start is None or self.inited is None:
            return None
        return self.inited.t - self.start

    @property
    def fuzz(self) -> float | None:
        if self.inited is None or self.done_t is None:
            return None
        return self.done_t - self.inited.t

    @property
    def execs_per_s(self) -> float | None:
        # Below one second the rate says nothing (INITED and Done in the same
        # second: the run did not fuzz).
        if self.fuzz is None or self.done_runs is None or self.inited is None or self.fuzz < 1:
            return None
        return (self.done_runs - self.inited.runs) / self.fuzz


def read_fuzz(lines: list[tuple[float, str]]) -> FuzzLog:
    r = FuzzLog()
    for t, text in lines:
        if r.start is None and SEED_RE.match(text):
            r.start = t
        elif m := CORPUS_RE.match(text):
            r.seed_files, r.seed_bytes = int(m[1]), int(m[2])
        elif m := STATUS_RE.match(text):
            s = status(t, m[1], m[3])
            r.last = s
            if m[2] == "INITED" and r.inited is None:
                r.inited = s
        elif m := DONE_RE.match(text):
            r.done_t, r.done_runs = t, int(m[1])
        elif m := SLOW_RE.match(text):
            r.slow.append(int(m[1]))
        elif m := STAGES_RE.match(text):
            words = m[2].split()
            counts = {name: int(n) for name, n in zip(words[::2], words[1::2])}
            skipped = counts.pop("skipped", None)
            r.skipped = None if skipped is None else (skipped, int(m[1]))
            unrecorded = counts.pop("unrecorded", None)
            r.unrecorded = None if unrecorded is None else (unrecorded, int(m[1]))
            shares = [f"{name} {100 * n / int(m[1]):.1f} %" for name, n in counts.items()]
            r.stages = f"{', '.join(shares)} of {m[1]}"
        if TIMEOUT_RE.search(text):
            r.timeouts += 1
    return r


def read_libafl(lines: list[tuple[float, str]]) -> FuzzLog:
    """A LibAFL run in FuzzLog's terms: FUZZ-START is the start, the import
    line is INITED, FUZZ-END with exit 124 is Done; cov is LibAFL's edge count."""
    r = FuzzLog(engine="libafl")
    edges: int | None = None
    for t, raw in lines:
        text = raw.strip()
        if r.start is None and LIBAFL_START_RE.match(text):
            r.start = t
        elif m := LIBAFL_IMPORT_RE.match(text):
            if r.inited is None:
                runs = r.last.runs if r.last is not None else 0
                r.inited = Status(t, runs, edges, None, int(m[1]))
        elif m := LIBAFL_GLOBAL_RE.search(text):
            r.started = True
            r.objectives = int(m[2])
            r.last = Status(t, int(m[3]), edges, None, int(m[1]))
        elif m := LIBAFL_EDGES_RE.search(text):
            edges = int(m[1])
            if r.last is not None:
                r.last.cov = edges
        elif m := LIBAFL_END_RE.match(text):
            r.end_exit = int(m[1])
            if r.end_exit == BUDGET_REACHED:
                r.done_t = t
                r.done_runs = r.last.runs if r.last is not None else None
        if LIBAFL_TIMEOUT_RE.search(text):
            r.timeouts += 1
    return r


def artifact_lines(lines: list[tuple[float, str]]) -> dict[str, int]:
    """Files a libFuzzer run wrote, counted from its log ('Test unit written to')."""
    counts = dict.fromkeys(ARTIFACT_KINDS, 0)
    for _, text in lines:
        if m := ARTIFACT_LINE_RE.search(text):
            counts[m[1]] += 1
    return counts


@dataclass
class MergeLog:
    start: float | None = None
    end: float | None = None
    inputs: int | None = None
    attempts: int = 0
    files: int | None = None
    ft: int | None = None
    cov: int | None = None

    @property
    def seconds(self) -> float | None:
        if self.start is None or self.end is None:
            return None
        return self.end - self.start


def read_merge(lines: list[tuple[float, str]]) -> MergeLog:
    r = MergeLog()
    for t, text in lines:
        if r.start is None and (SEED_RE.match(text) or text.startswith("MERGE-OUTER:")):
            r.start = t
        if m := MERGE_START_RE.match(text):
            r.inputs = int(m[1])
        elif m := MERGE_ATTEMPT_RE.match(text):
            r.attempts = max(r.attempts, int(m[1]))
        elif m := MERGE_END_RE.match(text):
            r.end, r.files, r.ft, r.cov = t, int(m[1]), int(m[2]), int(m[3])
    return r


@dataclass
class DirStats:
    files: int
    bytes: int
    over: int  # files longer than --max-len


def dir_stats(path: Path, max_len: int) -> DirStats:
    files = size = over = 0
    for p in path.rglob("*"):
        if p.is_file():
            n = p.stat().st_size
            files, size, over = files + 1, size + n, over + (n > max_len)
    return DirStats(files, size, over)


def artifact_counts(path: Path | None) -> dict[str, int]:
    counts = dict.fromkeys(ARTIFACT_KINDS, 0)
    if path is not None and path.is_dir():
        for p in path.iterdir():
            for kind in ARTIFACT_KINDS:
                if p.name.startswith(kind + "-"):
                    counts[kind] += 1
    return counts


@dataclass
class Verdict:
    failures: list[str]
    corpus_ok: bool | None  # None: no merge given (the PR job saves nothing)
    rows: list[tuple[str, str]]


def mb(n: int | None) -> str:
    return "?" if n is None else f"{n / 1e6:.1f} MB"


def secs(x: float | None) -> str:
    return "—" if x is None else f"{x:.0f} s"


def judge(
    fuzz: FuzzLog | None,
    budget: int,
    merge: MergeLog | None = None,
    merge_expected: bool = False,
    restored: tuple[int, int, int] | None = None,
    corpus: DirStats | None = None,
    artifacts: dict[str, int] | None = None,
    tolerance: float = DEFAULT_TOLERANCE,
    replay: FuzzLog | None = None,
) -> Verdict:
    """Fail closed: every missing piece is a failure, never a pass.

    `replay` is used for a LibAFL run only: the libFuzzer binary's replay
    (-runs=0) of the corpus LibAFL leaves, the cov/ft the corpus is saved on.
    """
    failures: list[str] = []
    corpus_problems: list[str] = []
    rows: list[tuple[str, str]] = []

    if restored is not None:
        files, size, over = restored
        rows.append(("Restored corpus", f"{files} files, {mb(size)}; {over} longer than -max_len, cut to it"))

    if merge_expected:
        if merge is None:
            failures.append("merge: no log (the merge step did not run)")
            corpus_problems.append("no merge")
        else:
            rows.append(
                (
                    "Merge (-merge=1)",
                    f"{merge.inputs if merge.inputs is not None else '?'} → "
                    f"{merge.files if merge.files is not None else '?'} files in {secs(merge.seconds)}; "
                    f"cov {merge.cov}, ft {merge.ft}",
                )
            )
            if merge.end is None:
                failures.append("merge: no 'MERGE-OUTER: N new files' line (the merge did not end)")
                corpus_problems.append("merge did not end")
            if merge.attempts > 1:
                failures.append(
                    f"merge: {merge.attempts} attempts (an input crashed, timed out or ran out of memory; "
                    "see the crash-/timeout-/oom- files in the artifact)"
                )
                corpus_problems.append("merge needed more than one attempt")

    if fuzz is None:
        failures.append("fuzz: no log (the fuzz step did not run)")
        corpus_problems.append("no fuzz log")
    elif fuzz.engine == "libafl":
        judge_libafl(fuzz, budget, merge, replay, tolerance, rows, failures, corpus_problems)
    else:
        if fuzz.seed_files is not None:
            rows.append(("Corpus at start (seeds included)", f"{fuzz.seed_files} files, {mb(fuzz.seed_bytes)}"))
        rows.append(("Replay (start → INITED)", secs(fuzz.replay)))
        share = "" if fuzz.fuzz is None else f" ({100 * fuzz.fuzz / budget:.0f} % of the budget)"
        rows.append(("Real fuzz (INITED → Done)", f"{secs(fuzz.fuzz)} of {budget} s{share}"))
        eps = fuzz.execs_per_s
        rows.append(("exec/s after INITED", "—" if eps is None else f"{eps:.0f}"))
        slow = f"{len(fuzz.slow)}" + (f", slowest {max(fuzz.slow)} s" if fuzz.slow else "")
        rows.append(("Slow units (Slowest unit lines)", slow))
        if fuzz.stages is not None:
            rows.append(("Inputs that reached a stage without an error", fuzz.stages))
        if fuzz.skipped is not None:
            skipped, runs = fuzz.skipped
            share = f"{100 * skipped / runs:.2f} %"
            rows.append(
                ("Inputs skipped after the parse (#782)",
                 f"{skipped} of {runs} ({share}), limit {100 * MAX_SKIPPED_SHARE:.0f} %")
            )
            if skipped > MAX_SKIPPED_SHARE * runs:
                failures.append(
                    f"fuzz: {skipped} of {runs} inputs ({share}) were skipped because their loops unroll too far "
                    f"(#782); the limit is {100 * MAX_SKIPPED_SHARE:.0f} %"
                )
        if fuzz.unrecorded is not None:
            unrecorded, runs = fuzz.unrecorded
            rows.append(
                ("Inputs with a constant missing from the checked table (#790)",
                 f"{unrecorded} of {runs} ({100 * unrecorded / runs:.2f} %), counted, not a finding")
            )
        if fuzz.inited is not None:
            rows.append(
                ("INITED", f"cov {fuzz.inited.cov}, ft {fuzz.inited.ft}, corp {fuzz.inited.corp}, run {fuzz.inited.runs}")
            )
        if fuzz.last is not None and fuzz.done_t is not None:
            rows.append(("At the end", f"cov {fuzz.last.cov}, ft {fuzz.last.ft}, corp {fuzz.last.corp}, runs {fuzz.done_runs}"))

        if fuzz.start is None:
            failures.append("fuzz: no 'INFO: Seed:' line (libFuzzer did not start)")
        if fuzz.inited is None:
            failures.append("fuzz: no INITED line (the replay of the corpus did not end)")
            corpus_problems.append("no INITED")
        if fuzz.done_t is None:
            why = f"; {fuzz.timeouts} timeout(s)" if fuzz.timeouts else ""
            failures.append(f"fuzz: no 'Done N runs' line (crash, timeout or killed step{why})")
        if fuzz.fuzz is not None and fuzz.fuzz < MIN_FUZZ_SHARE * budget:
            failures.append(
                f"fuzz: real fuzz time {fuzz.fuzz:.0f} s is below half the budget ({budget} s); "
                f"the replay took {secs(fuzz.replay)}"
            )

        if merge is not None and merge.end is not None and fuzz.inited is not None:
            for name, before, after in (("cov", merge.cov, fuzz.inited.cov), ("ft", merge.ft, fuzz.inited.ft)):
                if before is None or after is None:
                    corpus_problems.append(f"{name} unknown")
                elif after < before * (1 - tolerance):
                    corpus_problems.append(
                        f"{name} fell from {before} (merge of the restored corpus) to {after} (replay of the merged corpus)"
                    )
            rows.append(
                ("Coverage kept", f"cov {merge.cov} → {fuzz.inited.cov}, ft {merge.ft} → {fuzz.inited.ft} (tolerance {tolerance:.1%})")
            )

    if corpus is not None:
        rows.append(("Corpus saved", f"{corpus.files} files, {mb(corpus.bytes)}; {corpus.over} longer than -max_len"))
        if merge is not None and merge.files is not None and corpus.files < merge.files:
            corpus_problems.append(f"corpus holds {corpus.files} files, fewer than the {merge.files} the merge wrote")
        if corpus.over:
            corpus_problems.append(f"{corpus.over} corpus files longer than -max_len")

    if artifacts is not None:
        rows.append(("Artifacts", ", ".join(f"{k} {v}" for k, v in artifacts.items())))

    corpus_ok = None
    if merge_expected:
        corpus_ok = not corpus_problems
        if corpus_problems:
            failures.append("corpus not saved: " + "; ".join(corpus_problems))
    rows.append(("Result", "pass" if not failures else "FAIL"))
    return Verdict(failures, corpus_ok, rows)


def judge_libafl(
    fuzz: FuzzLog,
    budget: int,
    merge: MergeLog | None,
    replay: FuzzLog | None,
    tolerance: float,
    rows: list[tuple[str, str]],
    failures: list[str],
    corpus_problems: list[str],
) -> None:
    """ADR-0143's rules for a LibAFL run (ADR-0168): it started, the replay
    ended, it ran until the budget and found nothing, it fuzzed for at least
    half the budget."""
    rows.append(("Replay (FUZZ-START → 'We imported')", secs(fuzz.replay)))
    share = "" if fuzz.fuzz is None else f" ({100 * fuzz.fuzz / budget:.0f} % of the budget)"
    rows.append(("Real fuzz ('We imported' → FUZZ-END)", f"{secs(fuzz.fuzz)} of {budget} s{share}"))
    eps = fuzz.execs_per_s
    rows.append(("exec/s after the import", "—" if eps is None else f"{eps:.0f}"))
    rows.append(("Slow units", "not reported by LibAFL (no -report_slow_units); see the replay of the corpus"))
    if fuzz.inited is not None:
        rows.append(("Import", f"{fuzz.inited.corp} inputs, LibAFL edges {fuzz.inited.cov}, executions {fuzz.inited.runs}"))
    if fuzz.last is not None:
        rows.append(
            ("At the end", f"corpus {fuzz.last.corp}, LibAFL edges {fuzz.last.cov}, executions {fuzz.last.runs}, "
                           f"objectives {fuzz.objectives}")
        )
    rows.append(("FUZZ-END", "—" if fuzz.end_exit is None else f"exit {fuzz.end_exit}"))

    if fuzz.start is None:
        failures.append("fuzz: no FUZZ-START line (the step did not start LibAFL)")
    if not fuzz.started:
        failures.append("fuzz: no (GLOBAL) status line (LibAFL did not start)")
    if fuzz.inited is None:
        failures.append("fuzz: no 'We imported N inputs from disk.' line (the replay of the corpus did not end)")
        corpus_problems.append("no import line")
    if fuzz.end_exit is None:
        failures.append("fuzz: no FUZZ-END line (the step was killed or cancelled)")
    elif fuzz.end_exit != BUDGET_REACHED:
        why = f"; {fuzz.timeouts} timeout(s)" if fuzz.timeouts else ""
        failures.append(
            f"fuzz: LibAFL stopped before its budget with exit {fuzz.end_exit} "
            f"(55: an input timed out; another code: a crash, an abort or an error{why})"
        )
    if fuzz.objectives:
        failures.append(f"fuzz: LibAFL reports {fuzz.objectives} objective(s) (crash, timeout or oom inputs in the artifact)")
    if fuzz.fuzz is not None and fuzz.fuzz < MIN_FUZZ_SHARE * budget:
        failures.append(
            f"fuzz: real fuzz time {fuzz.fuzz:.0f} s is below half the budget ({budget} s); "
            f"the import took {secs(fuzz.replay)}"
        )

    if replay is not None:
        slow = f"{len(replay.slow)}" + (f", slowest {max(replay.slow)} s" if replay.slow else "")
        cov = "—" if replay.inited is None else f"cov {replay.inited.cov}, ft {replay.inited.ft}"
        rows.append(("Replay of the corpus with the libFuzzer binary (-runs=0)", f"{cov}; slow units {slow}"))
    if merge is not None and merge.end is not None:
        if replay is None or replay.inited is None:
            corpus_problems.append("no replay of the corpus with the libFuzzer binary (no INITED)")
        else:
            for name, before, after in (("cov", merge.cov, replay.inited.cov), ("ft", merge.ft, replay.inited.ft)):
                if before is None or after is None:
                    corpus_problems.append(f"{name} unknown")
                elif after < before * (1 - tolerance):
                    corpus_problems.append(
                        f"{name} fell from {before} (merge of the restored corpus) to {after} (replay of LibAFL's corpus)"
                    )
            rows.append(
                ("Coverage kept", f"cov {merge.cov} → {replay.inited.cov}, ft {merge.ft} → {replay.inited.ft} "
                                  f"(tolerance {tolerance:.1%})")
            )


@dataclass
class Side:
    """One engine's side of the night's comparison (ADR-0168)."""

    label: str
    corpus: DirStats | None
    replay: FuzzLog | None  # the libFuzzer binary's replay (-runs=0) of the corpus
    run: FuzzLog | None  # the engine's own fuzz run of the night
    found: dict[str, int] | None  # files the run wrote: crash, timeout, oom, slow-unit


def compare(
    lf: Side, la: Side, union: MergeLog | None, noise: MergeLog | None
) -> tuple[list[tuple[str, str, str]], list[str]]:
    """The comparison table of one night; every missing piece is named.

    `union`: LibAFL's corpus merged into a copy of libFuzzer's and the seeds.
    `noise`: libFuzzer's corpus merged the same way into a copy of itself;
    what it "adds" is the target's own nondeterminism, the floor under which
    `union` says nothing (ADR-0168).
    """
    failures: list[str] = []
    for s in (lf, la):
        if s.corpus is None:
            failures.append(f"{s.label}: no corpus")
        if s.replay is None or s.replay.inited is None:
            failures.append(f"{s.label}: no replay of the corpus with the libFuzzer binary (no INITED)")
        if s.run is None or s.run.inited is None or s.run.done_t is None:
            failures.append(f"{s.label}: no fuzz log of the night, or the run did not end at its budget")
        if s.found is None:
            failures.append(f"{s.label}: no count of the files the run wrote")
    if union is None or union.end is None:
        failures.append("no merge of the two corpora (no 'MERGE-OUTER: N new files' line)")
    if noise is None or noise.end is None:
        failures.append("no merge of libFuzzer's corpus into a copy of itself (no 'MERGE-OUTER: N new files' line)")

    def both(f: Callable[[Side], str]) -> tuple[str, str]:
        return f(lf), f(la)

    def corpus(s: Side) -> str:
        return "—" if s.corpus is None else f"{s.corpus.files} files, {mb(s.corpus.bytes)}"

    def cov(s: Side) -> str:
        i = s.replay.inited if s.replay is not None else None
        return "—" if i is None else f"{i.cov} / {i.ft}"

    def slow(s: Side) -> str:
        return "—" if s.replay is None else str(len(s.replay.slow))

    def eps(s: Side) -> str:
        e = s.run.execs_per_s if s.run is not None else None
        return "—" if e is None else f"{e:.0f}"

    def gained(s: Side) -> str:
        # libFuzzer counts features (ft); LibAFL counts its own edges, another
        # measure: the two figures are each engine's progress, not comparable.
        r = s.run
        if r is None or r.inited is None or r.last is None:
            return "—"
        if r.engine == "libafl":
            return "—" if r.inited.cov is None or r.last.cov is None else f"LibAFL edges +{r.last.cov - r.inited.cov}"
        return "—" if r.inited.ft is None or r.last.ft is None else f"ft +{r.last.ft - r.inited.ft}"

    def fuzz_time(s: Side) -> str:
        return secs(s.run.fuzz if s.run is not None else None)

    def found(s: Side) -> str:
        return "—" if s.found is None else ", ".join(str(s.found.get(k, 0)) for k in FOUND_KINDS)

    def added(m: MergeLog | None) -> str:
        return "—" if m is None or m.end is None else f"{m.files} files, {m.ft} features, {m.cov} coverage edges"

    def margin() -> str:
        # The exit criterion's figure (ADR-0195, decision 7).
        if union is None or union.end is None or noise is None or noise.end is None:
            return "—"
        c, n = union.cov or 0, noise.cov or 0
        return f"{c} − {n} = {c - n} coverage edges"

    rows = [
        ("Corpus", *both(corpus)),
        ("Replay with the libFuzzer binary: cov / ft", *both(cov)),
        ("Slow inputs in the corpus (replay, -report_slow_units=2)", *both(slow)),
        ("LibAFL's corpus adds to libFuzzer's (-merge=1)", "—", added(union)),
        ("Noise: libFuzzer's corpus merged into a copy of itself (-merge=1)", added(noise), "—"),
        ("C − N: LibAFL's added edges minus the noise (exit criterion, ADR-0195)", "—", margin()),
        ("exec/s after the replay (the engine's own count)", *both(eps)),
        ("Gained in the night's run (INITED → end)", *both(gained)),
        ("Real fuzz time of the night", *both(fuzz_time)),
        ("Found in the run (crash, timeout, oom, slow-unit)", *both(found)),
    ]
    return rows, failures


def compare_markdown(title: str, rows: list[tuple[str, str, str]], failures: list[str]) -> str:
    out = [f"### {title}", "", "| | libFuzzer | LibAFL |", "|---|---|---|"]
    out += [f"| {k} | {a} | {b} |" for k, a, b in rows]
    if failures:
        out += ["", "**Incomplete** (ADR-0168: a comparison with a missing piece is red):", ""]
        out += [f"- {f}" for f in failures]
    return "\n".join(out) + "\n"


def markdown(title: str, v: Verdict) -> str:
    out = [f"### {title}", "", "| | |", "|---|---|"]
    out += [f"| {k} | {val} |" for k, val in v.rows]
    if v.failures:
        out += ["", "**Why it is red** (ADR-0143):", ""]
        out += [f"- {f}" for f in v.failures]
        out += [
            "",
            "What to do: open the step's log; for a crash or timeout, download the artifact and run "
            "`cargo +nightly fuzz run parse_never_panics <file>` (Linux or WSL, nightly).",
        ]
    return "\n".join(out) + "\n"


def comparison_due(event: str, schedule: str) -> bool:
    """Does this run compare the engines? A run by hand and Monday's cron
    line do. Any other trigger or line is an error, never a silent "no"."""
    if event == "workflow_dispatch":
        return True
    if event == "schedule" and schedule in (COMPARISON_CRON, PLAIN_CRON):
        return schedule == COMPARISON_CRON
    raise ValueError(
        f"event {event!r} with schedule {schedule!r}: expected a run by hand, {COMPARISON_CRON!r} or {PLAIN_CRON!r}"
    )


def comparison_problems(due: str, merges: str, compared: str) -> list[str]:
    """`merges` and `compared` are the outcomes of the comparison's two steps.
    Due: both succeeded. Not due: both were skipped. An empty or unknown
    `due` (the deciding step did not run) is a failure."""
    steps = (("the replays and merges", merges), ("the comparison table", compared))
    if due not in ("true", "false"):
        return [f"no decision whether this run compares the engines (got {due!r})"]
    want = "success" if due == "true" else "skipped"
    night = "a comparison night" if due == "true" else "a night without a comparison"
    return [f"{name}: outcome {got!r} on {night}, expected {want!r}" for name, got in steps if got != want]


def stamp(inp: BinaryIO, log: TextIO, echo: BinaryIO, clock: Callable[[], float] = time.time) -> int:
    """Echo every line and write it to `log` after the time it arrived."""
    n = 0
    for raw in iter(inp.readline, b""):
        echo.write(raw)
        echo.flush()
        line = raw.rstrip(b"\r\n").decode("utf-8", "replace")
        log.write(f"{clock():.3f} {line}\n")
        log.flush()
        n += 1
    return n


def read_log(path: Path | None) -> list[tuple[float, str]] | None:
    if path is None or not path.is_file():
        return None
    return parse_lines(path.read_text(encoding="utf-8", errors="replace"))


def check(a: argparse.Namespace) -> int:
    fuzz_lines = read_log(a.log)
    read = read_libafl if a.engine == "libafl" else read_fuzz
    fuzz = read(fuzz_lines) if fuzz_lines is not None else None
    replay = None
    if a.replay_log is not None:
        replay_lines = read_log(a.replay_log)
        replay = read_fuzz(replay_lines) if replay_lines is not None else None
    merge = None
    merge_expected = a.merge_log is not None
    if merge_expected:
        merge_lines = read_log(a.merge_log)
        if merge_lines is not None:
            merge = read_merge(merge_lines)
        elif a.restored_files == 0:
            merge_expected = False  # nothing restored, nothing to merge: a fresh corpus
    restored = None
    if a.restored_files is not None:
        restored = (a.restored_files, a.restored_bytes or 0, a.restored_over or 0)
    corpus = dir_stats(a.corpus, a.max_len) if a.corpus is not None and a.corpus.is_dir() else None
    artifacts = artifact_counts(a.artifacts) if a.artifacts is not None else None
    v = judge(fuzz, a.budget, merge, merge_expected, restored, corpus, artifacts, a.tolerance, replay)
    if a.merge_log is not None and not merge_expected:
        v.corpus_ok = fuzz is not None and fuzz.inited is not None
        if a.engine == "libafl":
            v.corpus_ok = v.corpus_ok and replay is not None and replay.inited is not None
    write_summary(markdown(a.title, v), a.summary)
    output = os.environ.get("GITHUB_OUTPUT")
    if output and v.corpus_ok is not None:
        with open(output, "a", encoding="utf-8") as f:
            f.write(f"corpus_ok={'true' if v.corpus_ok else 'false'}\n")
    for f in v.failures:
        print(f"::error title=Fuzz health::{f}")
    return 1 if v.failures else 0


# ── self-test ────────────────────────────────────────────────────────────────

# Lines as libFuzzer prints them (the ones of run 45739110046, with the run
# counters and figures of that night).
START = ["INFO: Running with entropic power schedule (0xFF, 100).", "INFO: Seed: 252858782"]
SEEDS = "INFO: seed corpus: files: 116191 min: 1b max: 60143b total: 192309714b rss: 152Mb"
INITED = "#116192\tINITED cov: 22655 ft: 134473 corp: 14158/16Mb exec/s: 75 rss: 1443Mb"
NEW = "#116548\tNEW    cov: 22655 ft: 134475 corp: 14159/16Mb lim: 4096 exec/s: 76 rss: 1443Mb L: 3647/4096 MS: 2 InsertByte-InsertByte-"
DONE = "Done 127994 runs in 1900 second(s)"
SLOW = ["Slowest unit: 25 s:", "artifact_prefix='fuzz/artifacts/parse_never_panics/'; Test unit written to slow-unit-1"]


def stamped(*pairs: tuple[float, str]) -> list[tuple[float, str]]:
    return parse_lines("\n".join(f"{t:.3f} {s}" for t, s in pairs))


def merge_log(inputs: int, files: int, ft: int, cov: int, attempts: int = 1, end: bool = True) -> MergeLog:
    pairs = [(0.0, "INFO: Seed: 1"), (0.1, f"MERGE-OUTER: {inputs} files, 0 in the initial corpus, 0 processed earlier")]
    pairs += [(1.0 + k, f"MERGE-OUTER: attempt {k}") for k in range(1, attempts + 1)]
    if end:
        pairs.append((912.0, f"MERGE-OUTER: {files} new files with {ft} new features added; {cov} new coverage edges"))
    return read_merge(stamped(*pairs))


def libafl_log(
    import_t: float | None = 400.0,
    end_t: float = 1800.4,
    end_exit: int = 124,
    objectives: int = 0,
    end: bool = True,
    start: bool = True,
    status: bool = True,
) -> FuzzLog:
    """A LibAFL night as the step stamps it, with the lines libafl_libfuzzer 0.16.1 prints."""
    g = "[{kind}   #0]  (GLOBAL) run time: {s}s, clients: 1, corpus: {c}, objectives: {o}, executions: {x}, exec/sec: 26.34, edges_stability: 99.564%, edges: 20.409%, size_edges: 20.409%"
    c = "      (CLIENT) corpus: {c}, objectives: {o}, executions: {x}, exec/sec: 26.34, size_edges: {e}/74436 (20%), edges_stability: 15085/15151 (99%), edges: {e}/74436 (20%)"
    pairs: list[tuple[float, str]] = []
    if start:
        pairs.append((0.0, "FUZZ-START"))
    pairs.append((0.2, "INFO: inferred grimoire mutator (found 628/628 UTF-8 inputs); if this is undesired, set -grimoire=0"))
    if status:
        pairs += [(0.3, g.format(kind="UserStats", s=0, c=0, o=0, x=1)), (0.3, c.format(c=0, o=0, x=1, e=2230))]
    if import_t is not None:
        if status:
            pairs += [(import_t - 0.5, g.format(kind="Testcase ", s=int(import_t), c=1255, o=0, x=1554)),
                      (import_t - 0.5, c.format(c=1255, o=0, x=1554, e=15085))]
        pairs.append((import_t, "We imported 1255 inputs from disk."))
    if status:
        pairs += [(end_t - 0.4, g.format(kind="UserStats", s=int(end_t), c=1321, o=objectives, x=141554)),
                  (end_t - 0.4, c.format(c=1321, o=objectives, x=141554, e=15192))]
    if end:
        pairs.append((end_t, f"FUZZ-END exit={end_exit}"))
    return read_libafl(stamped(*pairs))


def self_test() -> int:
    failures: list[str] = []

    def expect(name: str, cond: bool, detail: object = "") -> None:
        if not cond:
            failures.append(f"{name}: {detail}")

    def red(name: str, v: Verdict, needle: str) -> None:
        expect(name, any(needle in f for f in v.failures), f"want a failure with {needle!r}, got {v.failures}")

    # 1. The night of 45739110046: 1530 s of replay, 370 s of fuzzing out
    #    of 1800 s. Red: below half the budget.
    night = read_fuzz(stamped((0, START[0]), (0, START[1]), (0.5, SEEDS), (367, SLOW[0]), (367, SLOW[1]),
                              (1529.7, INITED), (1530.3, NEW), (1900.2, DONE)))
    expect("night: replay", round(night.replay or 0) == 1530, night.replay)
    expect("night: fuzz", round(night.fuzz or 0) == 370, night.fuzz)
    expect("night: exec/s", round(night.execs_per_s or 0) == 32, night.execs_per_s)  # 11802 runs / 370.5 s
    expect("night: slow units", night.slow == [25], night.slow)
    expect("night: seed corpus", (night.seed_files, night.seed_bytes) == (116191, 192309714))
    expect("night: end cov/ft", night.last is not None and night.last.ft == 134475)
    red("night", judge(night, 1800), "below half the budget")

    # 2. The PR job of 45873059789, read from GitHub's own log format:
    #    923 s of replay, INITED and DONE in the same second. Red.
    gh = "\n".join(
        [
            "Fuzz (60 s)\tparse_never_panics (60 s)\t2026-11-26T18:06:28.9490178Z INFO: Seed: 2828469600",
            "Fuzz (60 s)\tparse_never_panics (60 s)\t2026-11-26T18:06:29.4391551Z INFO: seed corpus: files: 116290 min: 1b max: 60143b total: 192450490b rss: 152Mb",
            "Fuzz (60 s)\tparse_never_panics (60 s)\t2026-11-26T18:21:52.7577659Z #116291\tINITED cov: 22646 ft: 134424 corp: 14163/16355Kb exec/s: 125 rss: 1273Mb",
            "Fuzz (60 s)\tparse_never_panics (60 s)\t2026-11-26T18:21:52.7578406Z #116291\tDONE   cov: 22646 ft: 134424 corp: 14163/16355Kb lim: 4096 exec/s: 125 rss: 1273Mb",
            "Fuzz (60 s)\tparse_never_panics (60 s)\t2026-11-26T18:21:52.7578983Z Done 116291 runs in 923 second(s)",
        ]
    )
    pr = read_fuzz(parse_lines(gh))
    expect("PR: replay", round(pr.replay or 0) == 924, pr.replay)
    expect("PR: fuzz", (pr.fuzz or 1) < 0.01, pr.fuzz)
    expect("PR: no exec/s without fuzz time", pr.execs_per_s is None, pr.execs_per_s)
    red("PR", judge(pr, 60), "below half the budget")

    # 3. A healthy night: 200 s of replay, 1610 s of fuzzing. Green, and the
    #    figures land in the summary.
    good_pairs = [(0, START[1]), (1, SEEDS), (200, INITED), (201, NEW), (1810, DONE)]
    good = read_fuzz(stamped(*good_pairs))
    v = judge(good, 1800)
    expect("good: no failure", v.failures == [], v.failures)
    md = markdown("t", v)
    for needle in ("| Replay (start → INITED) | 200 s |", "| Real fuzz (INITED → Done) | 1610 s of 1800 s (89 % of the budget) |",
                   "| exec/s after INITED | 7 |", "| Result | pass |"):
        expect(f"good: summary has {needle!r}", needle in md, md)

    # 3b. compile_never_panics counts the inputs that reached each stage; the
    #     last count is in the summary, a log without one has no such row.
    expect("good: no stage row", "Inputs that reached" not in md, md)
    staged = read_fuzz(stamped((0, START[1]), (200, INITED), (300, "STAGES: runs 4096 parse 400 resolve 200 type 100 semantic 90 emit 80"),
                               (400, "STAGES: runs 8192 parse 900 resolve 500 type 300 semantic 250 emit 200"), (1810, DONE)))
    v = judge(staged, 1800)
    expect("stages: no failure", v.failures == [], v.failures)
    row = "| Inputs that reached a stage without an error | parse 11.0 %, resolve 6.1 %, type 3.7 %, semantic 3.1 %, emit 2.4 % of 8192 |"
    expect("stages: summary", row in markdown("t", v), markdown("t", v))

    # 3c. The inputs skipped for #782: counted in the summary, red above 1 %.
    def skipping(n: int) -> FuzzLog:
        line = f"STAGES: runs 8000 parse 880 emit 200 skipped {n}"
        return read_fuzz(stamped((0, START[1]), (200, INITED), (400, line), (1810, DONE)))

    v = judge(skipping(80), 1800)
    expect("skipped 1 %: passes", v.failures == [], v.failures)
    row = "| Inputs skipped after the parse (#782) | 80 of 8000 (1.00 %), limit 1 % |"
    expect("skipped: summary", row in markdown("t", v), markdown("t", v))
    expect("skipped: not a stage", "| parse 11.0 %, emit 2.5 % of 8000 |" in markdown("t", v), markdown("t", v))
    red("skipped above 1 %", judge(skipping(81), 1800), "81 of 8000 inputs")

    # 3d. The constants missing from the checked table (#790): counted, no finding.
    line = "STAGES: runs 8000 parse 880 emit 200 skipped 0 unrecorded 160"
    v = judge(read_fuzz(stamped((0, START[1]), (200, INITED), (400, line), (1810, DONE))), 1800)
    expect("unrecorded: passes", v.failures == [], v.failures)
    row = "| Inputs with a constant missing from the checked table (#790) | 160 of 8000 (2.00 %), counted, not a finding |"
    expect("unrecorded: summary", row in markdown("t", v), markdown("t", v))
    expect("unrecorded: not a stage", "| parse 11.0 %, emit 2.5 % of 8000 |" in markdown("t", v), markdown("t", v))

    # 4. Exactly half the budget passes; one second less fails.
    half = read_fuzz(stamped((0, START[1]), (100, INITED), (1000, DONE)))
    expect("half: passes", judge(half, 1800).failures == [], judge(half, 1800).failures)
    red("half - 1 s", judge(read_fuzz(stamped((0, START[1]), (101, INITED), (1000, DONE))), 1800), "below half")

    # 5. Broken logs, each red for its own reason.
    no_inited = read_fuzz(stamped((0, START[1]), (1, SEEDS), (400, "#65536\tpulse  cov: 22107 ft: 107992 corp: 8945/3792Kb exec/s: 199 rss: 1038Mb")))
    red("log cut during the replay", judge(no_inited, 60), "no INITED line")
    red("log cut during the replay: no Done either", judge(no_inited, 60), "no 'Done N runs' line")
    cut = read_fuzz(stamped((0, START[1]), (5, INITED), (6, NEW)))
    red("log cut after INITED", judge(cut, 60), "no 'Done N runs' line")
    timeout = read_fuzz(stamped((0, START[1]), (5, INITED), (16, "==2134== ERROR: libFuzzer: timeout after 10 seconds")))
    red("timeout", judge(timeout, 60), "1 timeout(s)")
    red("empty log", judge(read_fuzz([]), 60), "libFuzzer did not start")
    red("no log", judge(None, 60), "the fuzz step did not run")
    red("untimed lines are not evidence", judge(read_fuzz(parse_lines(f"{START[1]}\n{INITED}\n{DONE}")), 60), "no INITED line")

    # 6. The nightly merge: 115692 restored files kept to 14158; the merged
    #    corpus' replay reaches the same cov/ft. corpus_ok, green.
    m = merge_log(115692, 14158, 134473, 22655)
    expect("merge: figures", (m.inputs, m.files, m.ft, m.cov, round(m.seconds or 0)) == (115692, 14158, 134473, 22655, 912), m)
    corpus = DirStats(14170, 16_000_000, 0)
    v = judge(good, 1800, m, True, (115692, 191_000_000, 2255), corpus, dict.fromkeys(ARTIFACT_KINDS, 0))
    expect("merge: green", v.failures == [] and v.corpus_ok is True, v.failures)
    expect("merge: summary", "| Merge (-merge=1) | 115692 → 14158 files in 912 s; cov 22655, ft 134473 |" in markdown("t", v), markdown("t", v))

    # 7. Broken merges: not saved, and red.
    for name, broken, needle in (
        ("merge without its last line", merge_log(115692, 0, 0, 0, end=False), "did not end"),
        ("merge in two attempts", merge_log(115692, 14158, 134473, 22655, attempts=2), "2 attempts"),
        ("merge lost coverage", merge_log(115692, 14158, 140000, 22655), "ft fell from 140000"),
    ):
        v = judge(good, 1800, broken, True, None, corpus)
        expect(f"{name}: not saved", v.corpus_ok is False, v.corpus_ok)
        red(name, v, needle)
    v = judge(good, 1800, None, True)
    expect("merge log missing: not saved", v.corpus_ok is False, v.corpus_ok)
    red("merge log missing", v, "the merge step did not run")
    v = judge(good, 1800, m, True, None, DirStats(100, 1, 0))
    red("corpus smaller than the merge", v, "fewer than the 14158")
    v = judge(good, 1800, m, True, None, DirStats(14170, 1, 3))
    red("corpus file over -max_len", v, "3 corpus files longer than -max_len")
    # Within the tolerance: 1 % below the merge is kept.
    m2 = merge_log(115692, 14158, 135800, 22655)  # 134473 >= 135800 * 0.99
    expect("tolerance: kept", judge(good, 1800, m2, True, None, corpus).corpus_ok is True)
    # A crash during fuzzing (no Done) still saves a sound corpus: the next
    # night keeps the coverage reached, the run is red.
    v = judge(cut, 60, m, True, None, corpus)
    expect("crash: corpus still saved", v.corpus_ok is True and v.failures, (v.corpus_ok, v.failures))

    # 8. stamp: echoes bytes unchanged, stamps every line, survives bad UTF-8.
    src = io.BytesIO(b"INFO: Seed: 1\n#5\tINITED cov: 1 ft: 2 corp: 3/1b\n\xff\xfe\nDone 9 runs in 1 second(s)")
    echo, log = io.BytesIO(), io.StringIO()
    clock = iter([10.0, 12.0, 13.0, 75.5]).__next__
    n = stamp(src, log, echo, clock)
    expect("stamp: echo", echo.getvalue() == src.getvalue(), echo.getvalue())
    expect("stamp: line count", n == 4, n)
    back = read_fuzz(parse_lines(log.getvalue()))
    expect("stamp: round trip", (back.replay, back.fuzz, back.done_runs) == (2.0, 63.5, 9), (back.replay, back.fuzz, back.done_runs))

    # 9. The directory figures and the artifact counts, on disk.
    with tempfile.TemporaryDirectory() as d:
        root = Path(d)
        (root / "a").write_bytes(b"x" * 4096)
        (root / "b").write_bytes(b"x" * 4097)
        expect("dir_stats", dir_stats(root, 4096) == DirStats(2, 8193, 1), dir_stats(root, 4096))
        for name in ("slow-unit-1", "slow-unit-2", "timeout-3", "crash-4", "other"):
            (root / name).write_bytes(b"")
        counts = artifact_counts(root)
        expect("artifacts", counts == {"crash": 1, "timeout": 1, "oom": 0, "leak": 0, "slow-unit": 2}, counts)
        expect("artifacts: missing dir", artifact_counts(root / "none") == dict.fromkeys(ARTIFACT_KINDS, 0))

    # 10. LibAFL (ADR-0168): lines as libafl_libfuzzer 0.16.1 prints them
    #     (the probe of 2026-12-07); the step writes FUZZ-START and FUZZ-END.
    #     A healthy night: 400 s of import, the budget reached (exit 124 of
    #     GNU timeout). Green, and the figures land in the summary.
    la = libafl_log(import_t=400.0, end_t=1800.4)
    expect("libafl: replay", round(la.replay or 0) == 400, la.replay)
    expect("libafl: fuzz", round(la.fuzz or 0) == 1400, la.fuzz)
    expect("libafl: exec/s", round(la.execs_per_s or 0) == 100, la.execs_per_s)  # 140000 executions / 1400 s
    expect("libafl: import", la.inited is not None and (la.inited.corp, la.inited.cov) == (1255, 15085), la.inited)
    expect("libafl: end", la.last is not None and (la.last.corp, la.last.cov, la.last.runs) == (1321, 15192, 141554), la.last)
    v = judge(la, 1800)
    expect("libafl: green", v.failures == [], v.failures)
    md = markdown("t", v)
    for needle in ("| Replay (FUZZ-START → 'We imported') | 400 s |",
                   "| Real fuzz ('We imported' → FUZZ-END) | 1400 s of 1800 s (78 % of the budget) |",
                   "| exec/s after the import | 100 |", "| Result | pass |"):
        expect(f"libafl: summary has {needle!r}", needle in md, md)

    # 11. LibAFL logs that must be red, each for its own reason.
    for name, log, needle in (
        ("libafl: an input timed out (exit 55)", libafl_log(end_exit=55, objectives=1), "exit 55"),
        ("libafl: objective reported", libafl_log(objectives=1), "1 objective(s)"),
        ("libafl: killed step (no FUZZ-END)", libafl_log(end=False), "no FUZZ-END line"),
        ("libafl: import never ended", libafl_log(import_t=None), "no 'We imported"),
        ("libafl: import ate the budget", libafl_log(import_t=901.0), "below half the budget"),
        ("libafl: no FUZZ-START", libafl_log(start=False), "no FUZZ-START line"),
        ("libafl: never printed a status", libafl_log(status=False), "LibAFL did not start"),
        ("libafl: a libFuzzer log", read_libafl(stamped(*good_pairs)), "no FUZZ-START line"),
    ):
        red(name, judge(log, 1800), needle)
    expect("libafl: exactly half passes", judge(libafl_log(import_t=900.4), 1800).failures == [],
           judge(libafl_log(import_t=900.4), 1800).failures)

    # 12. The LibAFL corpus is saved when the libFuzzer binary's replay of it
    #     (-runs=0) reaches the cov/ft the merge measured; LibAFL's own edge
    #     counter is another measure and is never compared with cov.
    replay = read_fuzz(stamped((0, START[1]), (240, INITED), (240.1, "Done 116192 runs in 240 second(s)")))
    v = judge(la, 1800, m, True, None, corpus, None, DEFAULT_TOLERANCE, replay)
    expect("libafl merge: saved", v.failures == [] and v.corpus_ok is True, v.failures)
    expect("libafl merge: coverage row", "| Coverage kept | cov 22655 → 22655, ft 134473 → 134473 (tolerance 1.0%) |"
           in markdown("t", v), markdown("t", v))
    v = judge(la, 1800, m, True, None, corpus)
    expect("libafl merge without a replay: not saved", v.corpus_ok is False, v.corpus_ok)
    red("libafl merge without a replay", v, "no replay of the corpus")
    v = judge(la, 1800, merge_log(115692, 14158, 140000, 22655), True, None, corpus, None, DEFAULT_TOLERANCE, replay)
    red("libafl merge lost coverage", v, "ft fell from 140000")

    # 13. The night's comparison table (ADR-0168): both corpora replayed with
    #     one libFuzzer binary, LibAFL's corpus merged into libFuzzer's.
    lf_night = read_fuzz(parse_lines(gh))  # a libFuzzer night read from GitHub's log format
    lf_night_found = artifact_lines(parse_lines(
        "2026-11-26T18:21:52.1Z artifact_prefix='fuzz/artifacts/parse_never_panics/'; "
        "Test unit written to fuzz/artifacts/parse_never_panics/slow-unit-abc\n"))
    expect("artifact lines", lf_night_found == {**dict.fromkeys(ARTIFACT_KINDS, 0), "slow-unit": 1}, lf_night_found)
    union = merge_log(28000, 37, 412, 9)
    lf_side = Side("libFuzzer", DirStats(14234, 15_400_000, 0), replay, lf_night, lf_night_found)
    la_side = Side("LibAFL", DirStats(9000, 7_000_000, 0), replay, la, dict.fromkeys(ARTIFACT_KINDS, 0))
    noise = merge_log(28000, 5, 40, 2)
    rows, cfail = compare(lf_side, la_side, union, noise)
    expect("compare: complete", cfail == [], cfail)
    table = compare_markdown("t", rows, cfail)
    for needle in ("| Corpus | 14234 files, 15.4 MB | 9000 files, 7.0 MB |",
                   "| Replay with the libFuzzer binary: cov / ft | 22655 / 134473 | 22655 / 134473 |",
                   "| LibAFL's corpus adds to libFuzzer's (-merge=1) | — | 37 files, 412 features, 9 coverage edges |",
                   "| Noise: libFuzzer's corpus merged into a copy of itself (-merge=1) "
                   "| 5 files, 40 features, 2 coverage edges | — |",
                   "| exec/s after the replay (the engine's own count) | — | 100 |",
                   "| Gained in the night's run (INITED → end) | ft +0 | LibAFL edges +107 |",
                   "| Found in the run (crash, timeout, oom, slow-unit) | 0, 0, 0, 1 | 0, 0, 0, 0 |"):
        expect(f"compare: table has {needle!r}", needle in table, table)
    _, cfail = compare(lf_side, Side("LibAFL", None, None, None, None), None, None)
    for needle in ("LibAFL: no corpus", "LibAFL: no replay", "LibAFL: no fuzz log", "no merge of the two corpora",
                   "no merge of libFuzzer's corpus into a copy of itself"):
        expect(f"compare: missing piece {needle!r}", any(needle in f for f in cfail), cfail)

    # The exit criterion's figure (ADR-0195, decision 7): 9 edges added, 2 of
    # noise; negative when the noise is larger; none when a merge is missing.
    expect("compare: C - N", "| — | 9 − 2 = 7 coverage edges |" in table, table)
    rows, _ = compare(lf_side, la_side, noise, union)
    expect("compare: C - N negative", "| 2 − 9 = -7 coverage edges |" in compare_markdown("t", rows, []), rows)
    for name, u, n in (("union", None, noise), ("noise", union, None),
                       ("noise end", union, merge_log(28000, 5, 40, 2, end=False))):
        rows, cfail = compare(lf_side, la_side, u, n)
        row = [r for r in rows if r[0].startswith("C − N")]
        expect(f"compare: no C - N without {name}", bool(cfail) and [r[2] for r in row] == ["—"], (row, cfail))

    # 14. The weekly comparison (ADR-0195): the workflow has these two cron
    #     lines and no other, at one time of day, and together they start
    #     every day of the week once.
    crons = re.findall(r'^\s*- cron: "([^"]*)"', LIBAFL_WORKFLOW.read_text(encoding="utf-8"), re.M)
    expect("night: the workflow's cron lines", sorted(crons) == sorted((COMPARISON_CRON, PLAIN_CRON)), crons)

    def cron_days(line: str) -> list[int]:
        days: list[int] = []
        for part in line.split()[4].replace("*", "0-6").split(","):
            low, _, high = part.partition("-")
            days += range(int(low), int(high or low) + 1)
        return days

    expect("night: every day once", sorted(cron_days(COMPARISON_CRON) + cron_days(PLAIN_CRON)) == list(range(7)))
    expect("night: one time of day", COMPARISON_CRON.split()[:4] == PLAIN_CRON.split()[:4])
    #     Real starts of the job, up to 19 h 20 min late: the cron line of the
    #     day each was set for (the latest 19:23 UTC before the start) decides,
    #     so a Monday night that starts on Tuesday compares, and a Tuesday
    #     night does not.
    minute, hour = (int(x) for x in COMPARISON_CRON.split()[:2])
    for start, set_for, due in (
        ("2026-12-14T08:39", "2026-12-13", False),  # Sunday's night, started on Monday
        ("2026-12-15T14:43", "2026-12-14", True),  # Monday's, started on Tuesday
        ("2026-12-16T08:57", "2026-12-15", False),  # Tuesday's, on Wednesday
        ("2026-12-17T22:54", "2026-12-17", False),
        ("2026-12-20T22:34", "2026-12-20", False),
        ("2026-12-21T19:23", "2026-12-21", True),  # Monday's, on time (not a real start)
        ("2026-12-22T01:39", "2026-12-21", True),  # Monday's, on Tuesday
        ("2026-12-22T23:54", "2026-12-22", False),  # Tuesday's, on Tuesday
    ):
        at = datetime.fromisoformat(start)
        day = at.date() - timedelta(days=(at.hour, at.minute) < (hour, minute))
        expect(f"night {start}: set for", day.isoformat() == set_for, day)
        weekday = day.isoweekday() % 7  # cron's: 0 is Sunday
        lines = [c for c in crons if weekday in cron_days(c)]
        expect(f"night {start}: comparison", [comparison_due("schedule", c) for c in lines] == [due], lines)
    expect("night: by hand", comparison_due("workflow_dispatch", ""))
    for event, line in (("schedule", ""), ("schedule", "23 19 * * *"), ("push", ""), ("", "")):
        try:
            comparison_due(event, line)
            failures.append(f"night: event {event!r}, schedule {line!r} accepted")
        except ValueError:
            pass

    # 15. The comparison's verdict, fail closed: skipped is green on a night
    #     without it alone; on a comparison night every outcome but success is
    #     red, and so is a missing decision.
    expect("comparison: not due, skipped", comparison_problems("false", "skipped", "skipped") == [])
    expect("comparison: due, done", comparison_problems("true", "success", "success") == [])
    for due, merges, compared, count in (
        ("true", "skipped", "skipped", 2),
        ("true", "failure", "success", 1),
        ("true", "success", "failure", 1),
        ("true", "success", "skipped", 1),
        ("true", "success", "cancelled", 1),
        ("true", "", "", 2),
        ("false", "success", "skipped", 1),
        ("false", "skipped", "failure", 1),
        ("", "skipped", "skipped", 1),
        ("True", "success", "success", 1),
    ):
        got = comparison_problems(due, merges, compared)
        expect(f"comparison: due={due!r} {merges!r} {compared!r} is red", len(got) == count, got)

    if failures:
        for f in failures:
            print(f"fuzz_health self-test FAIL {f}")
        return 1
    print(
        "fuzz_health self-test: ok (night 45739110046 and PR 45873059789 red; healthy run green; "
        "half the budget; log cut before INITED and before Done, timeout, empty log red; "
        "merge kept, broken merges not saved; stamp round trip; LibAFL: healthy night green, "
        "timeout exit, objective, killed step, unfinished or late import, no FUZZ-START red, "
        "corpus saved on the libFuzzer replay; comparison table complete with its noise row and C − N, "
        "missing pieces named; weekly comparison: Monday's cron line at every sampled delay, skipped is red when due)"
    )
    return 0


def write_summary(text: str, summary: str | None) -> None:
    print(text)
    summary = summary or os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as f:
            f.write(text + "\n")


def compare_cmd(a: argparse.Namespace) -> int:
    """The night's comparison of the two engines (ADR-0168); red when a piece is missing."""

    def fuzz_of(path: Path | None, reader: Callable[[list[tuple[float, str]]], FuzzLog]) -> FuzzLog | None:
        lines = read_log(path)
        return reader(lines) if lines is not None else None

    def corpus_of(path: Path) -> DirStats | None:
        return dir_stats(path, a.max_len) if path.is_dir() else None

    night_lines = read_log(a.libfuzzer_run_log)
    lf = Side(
        "libFuzzer",
        corpus_of(a.libfuzzer_corpus),
        fuzz_of(a.libfuzzer_replay, read_fuzz),
        read_fuzz(night_lines) if night_lines is not None else None,
        artifact_lines(night_lines) if night_lines is not None else None,
    )
    la = Side(
        "LibAFL",
        corpus_of(a.libafl_corpus),
        fuzz_of(a.libafl_replay, read_fuzz),
        fuzz_of(a.libafl_log, read_libafl),
        artifact_counts(a.libafl_artifacts) if a.libafl_artifacts.is_dir() else None,
    )
    union_lines = read_log(a.union_log)
    union = read_merge(union_lines) if union_lines is not None else None
    noise_lines = read_log(a.noise_log)
    noise = read_merge(noise_lines) if noise_lines is not None else None
    rows, failures = compare(lf, la, union, noise)
    rows.insert(0, ("Source", a.libfuzzer_source, a.libafl_source))
    write_summary(compare_markdown(a.title, rows, failures), a.summary)
    for f in failures:
        print(f"::error title=Engine comparison::{f}")
    return 1 if failures else 0


def night_cmd(a: argparse.Namespace) -> int:
    try:
        due = comparison_due(a.event, a.schedule)
    except ValueError as err:
        print(f"::error title=Engine comparison::{err}")
        return 1
    print(f"engine comparison due: {due} (event {a.event}, schedule {a.schedule or '(none)'})")
    output = os.environ.get("GITHUB_OUTPUT")
    if output:
        with open(output, "a", encoding="utf-8") as f:
            f.write(f"compare={'true' if due else 'false'}\n")
    return 0


def comparison_cmd(a: argparse.Namespace) -> int:
    problems = comparison_problems(a.due, a.merges, a.compare)
    if problems:
        text = "**Engine comparison: red** (ADR-0195)\n\n" + "\n".join(f"- {p}" for p in problems)
    elif a.due == "true":
        text = "Engine comparison: done (table above)."
    else:
        text = "Engine comparison: not due tonight; it runs on Monday nights and in runs by hand (ADR-0195)."
    write_summary(text, a.summary)
    for p in problems:
        print(f"::error title=Engine comparison::{p}")
    return 1 if problems else 0


def main() -> int:
    # The summary has arrows; a Windows console's code page lacks them.
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")  # type: ignore[union-attr]
    if sys.argv[1:] == ["--self-test"]:
        return self_test()
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("stamp", help="echo stdin and write it, time-stamped, to --out")
    s.add_argument("--out", type=Path, required=True)
    c = sub.add_parser("check", help="judge a run and write its summary")
    c.add_argument("--log", type=Path, required=True, help="time-stamped libFuzzer log of the fuzz run")
    c.add_argument("--budget", type=int, required=True, help="-max_total_time in seconds")
    c.add_argument("--merge-log", type=Path, help="time-stamped log of the corpus merge (nightly)")
    c.add_argument("--restored-files", type=int)
    c.add_argument("--restored-bytes", type=int)
    c.add_argument("--restored-over", type=int, help="restored files longer than --max-len")
    c.add_argument("--corpus", type=Path, help="the corpus directory after the run")
    c.add_argument("--artifacts", type=Path, help="libFuzzer's artifact directory")
    c.add_argument("--max-len", type=int, default=4096)
    c.add_argument("--tolerance", type=float, default=DEFAULT_TOLERANCE)
    c.add_argument("--title", default="Fuzz")
    c.add_argument("--summary", help="markdown file to append to (default: $GITHUB_STEP_SUMMARY)")
    c.add_argument("--engine", choices=("libfuzzer", "libafl"), default="libfuzzer",
                   help="libafl: --log is a LibAFL run between FUZZ-START and FUZZ-END lines (ADR-0168)")
    c.add_argument("--replay-log", type=Path,
                   help="libafl: the libFuzzer binary's replay (-runs=0) of the corpus LibAFL left")
    k = sub.add_parser("compare", help="the night's comparison of libFuzzer and LibAFL (ADR-0168)")
    k.add_argument("--libfuzzer-corpus", type=Path, required=True)
    k.add_argument("--libfuzzer-replay", type=Path, required=True, help="the libFuzzer binary's -runs=0 log of it")
    k.add_argument("--libfuzzer-run-log", type=Path, required=True,
                   help="the log of the libFuzzer night that saved that corpus (gh run view --log)")
    k.add_argument("--libfuzzer-source", default="?", help="where the libFuzzer corpus came from (its cache key)")
    k.add_argument("--libafl-corpus", type=Path, required=True)
    k.add_argument("--libafl-replay", type=Path, required=True, help="the libFuzzer binary's -runs=0 log of it")
    k.add_argument("--libafl-log", type=Path, required=True, help="the stamped LibAFL run of this job")
    k.add_argument("--libafl-artifacts", type=Path, required=True)
    k.add_argument("--libafl-source", default="?", help="where the LibAFL corpus came from")
    k.add_argument("--union-log", type=Path, required=True,
                   help="libFuzzer -merge=1 of LibAFL's corpus into a copy of libFuzzer's")
    k.add_argument("--noise-log", type=Path, required=True,
                   help="libFuzzer -merge=1 of libFuzzer's corpus into a copy of itself: the floor")
    k.add_argument("--max-len", type=int, default=4096)
    k.add_argument("--title", default="libFuzzer and LibAFL")
    k.add_argument("--summary", help="markdown file to append to (default: $GITHUB_STEP_SUMMARY)")
    n = sub.add_parser("night", help="does this run compare the engines? writes compare=true|false (ADR-0195)")
    n.add_argument("--event", required=True, help="github.event_name")
    n.add_argument("--schedule", default="", help="github.event.schedule, the cron line that started the run")
    w = sub.add_parser("comparison", help="fail when a due comparison did not succeed (ADR-0195)")
    w.add_argument("--due", required=True, help="the compare output of `night`; empty is a failure")
    w.add_argument("--merges", required=True, help="outcome of the replay and merge step")
    w.add_argument("--compare", required=True, help="outcome of the comparison table's step")
    w.add_argument("--summary", help="markdown file to append to (default: $GITHUB_STEP_SUMMARY)")
    a = ap.parse_args()
    if a.cmd == "night":
        return night_cmd(a)
    if a.cmd == "comparison":
        return comparison_cmd(a)
    if a.cmd == "stamp":
        with open(a.out, "w", encoding="utf-8") as log:
            stamp(sys.stdin.buffer, log, sys.stdout.buffer)
        return 0
    if a.cmd == "compare":
        return compare_cmd(a)
    if a.budget <= 0:
        ap.error(f"--budget must be positive: {a.budget}")
    return check(a)


if __name__ == "__main__":
    sys.exit(main())
