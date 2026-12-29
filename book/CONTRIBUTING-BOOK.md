# Writing for the Volt book

This guide covers the book in `book/`. It is checked by
`book/tools/check_book.py` in CI (workflow `book.yml`): every rule marked
**(checked)** fails the build when broken.

## Readers

The book has two audiences at once:

- people new to hardware who have written software, and
- FPGA and ASIC engineers who know SystemVerilog.

The main text serves both. Extra detail for one group goes into a side
box (below). Neither group should feel the book was written for the
other.

The book does not assume that the reader knows the terminal, folders, an
editor or how to create a file. Setup (`src/setup.md`) teaches these, and
the pages after it link back to it.

## Guided pages (checked)

`src/setup.md`, the cookbook pages `src/cookbook/existing-project.md` and
`src/cookbook/reset-sync.md`, the tutorial chapters
`src/tutorial/two-clocks.md` and `src/tutorial/contracts-formal.md`, and
every chapter in `src/tour/` are *guided pages*: a beginner on Windows
follows them keystroke by keystroke. On top of the
rest of this guide they follow these rules.

1. **"Before you start" box.** The page opens with it, after the goal
   paragraph and above every section and code block. It
   says which window to use (and links Setup for how to open it), which
   folder to be in, with the `cd` command, and what must be running (for
   example Docker Desktop with "Engine running" when the page runs `volt
   test`, unless Verilator is installed). End the page by saying which
   folder the reader is left in when the next page needs another one.

   ````html
   <div class="before-you-start">

   **Before you start**

   - **Window:** a terminal ([how to open one](../setup.md#open-a-terminal)).
   - **Folder:** your `blinky` project. **Type this:**

     ```console
     cd ~/volt-projects/blinky
     ```

   - **Running:** Docker Desktop, with **Engine running** in its window.

   </div>
   ````

2. **Three kinds of blocks, each with a visible label** in the paragraph
   right above it. Blocks inside side boxes are reading material and need
   no label.

   | Label | Block | Rules |
   |---|---|---|
   | `**Type this:**` | a command, ```` ```console ```` (or ```` ```powershell ````, ```` ```sh ````) | no `$ ` prompt and no output: copied with the copy button, it runs as it is |
   | `**You should see:**` | what the command prints, ```` ```text,output ```` | `output` in the info string hides the copy button (`theme/volt.css`); a file the reader opens to look at is also `output` (```` ```volt,file=…,output ````) |
   | ``**Create this file:** `name` `` | the whole file, ```` ```volt,file=name ```` | the file name in backticks after the label, equal to `file=`; link Setup's "Create a file" section (`../setup.md#create-a-file`) at a page's earliest file |
   | ``**Replace this file:** `name` `` | the whole new file | as above, for a file the reader made earlier |

3. **Windows and macOS/Linux.** When the command differs, show both as two
   labelled blocks: `**Type this (Windows, PowerShell):**` and `**Type this
   (macOS and Linux):**` (or separate macOS and Linux blocks). A command
   that works everywhere, such as `cd ~/volt-projects`, is shown once. The
   same parenthesis may follow `**You should see**`. No mdBook plugin is
   used for this.

4. **Real output.** Every "You should see" block comes from a real run,
   on the system the page names; it is never typed or edited by hand. Two
   changes are allowed: shortening it as "Command output" below says, and
   replacing the recorder's user name in a path, which the page says.

`book/tools/check_book.py` checks rules 1 and 2: the box, the labels, no
`$ ` in a command block, `output` on output blocks, the file name on file
blocks.

## Tone

- Plain English. Short sentences, one idea each. Present tense, active
  voice, "you" for the reader, "we" for the book.
- Show, then explain: code or a command, then what it does.
- Define a term before using it, or link the glossary.
- State limits plainly. If Volt cannot do something, say so and point to
  the workaround.
- No hype, no jokes about other languages. Compare with SystemVerilog by
  facts: what you write there, what you write here, what changes.
- Numbers come from measurements, with the environment they were measured
  in ("45 s on a home connection", "Docker Desktop on Windows 11").

## Words we do not use (checked)

The same rule as the README: no marketing superlatives and no claims we
cannot back with a source. The checker rejects these words in prose
(outside code and inline code):

`revolutionary`, `only`, `first`, `first-class`, `unique`,
`unprecedented`, `game-changing`, `best-in-class`, `world-class`,
`blazing`, `effortless`.

`only` and `first` are banned even in harmless uses, so that no claim of
being the sole or earliest tool slips through. Rewrite instead:

| Instead of | Write |
|---|---|
| `only one clock` | "a single clock", "just one clock" |
| `the first test` | "the earliest test", "test 1", "the test above" |
| `first, install ...` | "start by installing ...", "step 1: install ..." |
| `read-only` (prose) | "cannot be written", or put it in `code` |

## Chapter layout

1. `# Title`: a noun phrase ("A counter", "Two clocks and CDC").
2. A goal paragraph of two or three sentences, "In this chapter you will
   ...", inside `<div class="chapter-goal">` (blank lines around the
   Markdown, as in a side box).
3. Sections that each build one step of the design.
4. A short recap and a link to the next chapter. In the Tutorial this is
   checked: the last section is `## What we learned`, a list of what the
   chapter taught, and a paragraph in it that starts with `Next:` links to
   the next written page (not a planned one).

Every chapter must be listed in `src/SUMMARY.md` (checked).

## Planned chapters (checked)

A chapter that is not written yet keeps its title and goal paragraph,
then a quote that starts with the line `> **This chapter is planned.**`
and lists existing material on the same topic ("Until then, these show
the same topic"): written pages of the book, files in the repository,
`volt explain` topics. `check_book.py` finds planned chapters by that
line, and checks:

- `src/SUMMARY.md` writes `(planned)` after the title of every planned
  chapter, and after no written one;
- `README.md`, `docs/release-notes/*.md` and every written page of the
  book link to no planned chapter: not on the site
  (`https://volthdl.org/...html`, `/dev/` too), not on GitHub,
  not with a relative link. The site root shows the book of the latest
  release, so a planned page stays empty there until the next release.
  `SUMMARY.md` and the planned chapters may link to planned chapters.

`python3 book/tools/check_book.py --links-only` runs this check alone; it
needs no `volt` binary. When you write a planned chapter, delete the quote
and the `(planned)` in `SUMMARY.md` in the same change.

## Side boxes

Two kinds, styled in `theme/volt.css` (solid green border and double blue
border, so they differ without colour too):

```html
<div class="box new-to-hw">

**New to hardware?** Clocks and flip-flops

Text in Markdown. The blank lines around it are required.

</div>

<div class="box from-sv">

**Coming from SystemVerilog?** Where is `always_ff`?

Text in Markdown.

</div>
```

Rules:

- **Skippable.** The main text must read correctly with every box
  removed. Never put a required step, a command or a code change in a
  box.
- **"New to hardware?"** explains a basic idea the main text relies on
  (clock, flip-flop, reset, metastability, testbench). No SystemVerilog in
  it.
- **"Coming from SystemVerilog?"** has three parts: the SystemVerilog you
  would write, what Volt does differently, and why. Keep the SV short and
  correct; it is read by people who know it well.
- One topic per box; after the bold label, a few words name the topic.
- At most one box of each kind per section.

## Code blocks (checked)

Every ```` ```volt ```` block is compiled with `volt check`. It must pass
with no error and no warning unless an attribute says otherwise.
Attributes follow the language, separated by commas:

| Info string | Meaning |
|---|---|
| ```` ```volt ```` | a complete file; must pass `volt check` cleanly |
| ```` ```volt,file=counter.volt ```` | also saved as `counter.volt` in the workspace of the part (one per directory: `tour/`, `tutorial/`, ..., filled in `SUMMARY.md` order, like the reader's project folder): a later `counter_test.volt` block finds its design; a later block with the same name replaces it |
| ```` ```volt,should_fail=E3001 ```` | wrong on purpose: `volt check` must fail with exactly `E3001` |
| ```` ```volt,should_warn=W2010 ```` | must pass with exactly the warning `W2010` |
| ```` ```volt,file=x_test.volt,test_fails ```` | a test file whose test is meant to fail (the checker expects `volt test` to exit 5) |
| ```` ```volt,from=templates/minimal/counter.volt ```` | must be identical to that repository file, so a template shown in the book cannot drift from the real one |
| ```` ```volt,file=counter.volt,output ```` | shown for reading ("You should see"), not created by the reader: checked like any block, shown without a copy button |
| ```` ```volt,file=occupancy.volt,verify=bmc:6 ```` | with `--run-tests`: `volt verify --mode bmc` on the saved file must exit with code 6 (a counterexample). The value is `MODE[@DEPTH][:EXIT]`: mode `bmc`, `prove` or `cover`, `@30` adds `--depth 30`, exit `0` (proved, the default), `6` or `7` (not proven). The attribute may repeat; the runs follow one another |
| ```` ```systemverilog,file=rtl/RisePulse.sv ```` | a SystemVerilog file the reader creates for an `extern` module's `@source`: saved in the workspace of the part, so that the ```` ```volt ```` blocks after it find it; not checked itself |

With `--run-tests` (on in CI), every block saved as `*_test.volt` also
runs `volt test`, and every `verify=` runs `volt verify`. They need
Verilator and SymbiYosys; with `--backend docker` Volt runs them in
Docker, one container at a time. The checker prints how long each
`volt verify` took.

- Show complete files. If a chapter changes one line, show the whole file
  again with the same `file=` name, or show the change as a `diff` block
  (not checked) followed by the full file.
- Say in the text when a block is wrong on purpose.
- Other languages (`console`, `text`, `systemverilog`, `toml`, `diff`) are
  not checked.

## Command output

- Copy output from a real run; never type it by hand. In the whole book a
  command block holds the command alone, with no `$ ` prompt, and the
  output goes into a block of its own, ```` ```text,output ```` (see
  "Guided pages" for the labels).
- Name the environment in the chapter (operating system, how Verilator
  ran). The Tour was recorded with Volt 0.1.0 on Windows 11 with Docker
  Desktop.
- Mark shortened output with `...` and say "(output trimmed)" in the
  text.

## The README demo

The animation at the top of `README.md`, `demo/cdc-demo.gif`, is recorded
from a script, with the code of the Tour chapter "A clock domain crossing
error":

| File | What it is |
|---|---|
| `demo/crossing.volt` | the design with the crossing; the chapter's `should_fail` block is `from=` this file |
| `demo/crossing_fixed.volt` | the fixed design; the chapter's next `crossing.volt` block is `from=` this file |
| `demo/cdc.tape` | the recording: `volt check`, the edit in nano, `volt check` again |
| `demo/Dockerfile` | an image with VHS, nano and a `volt` built from the repository |
| `demo/record.sh` | builds the image, records the GIF, prints the same flow as text |

The recording is made with [VHS](https://github.com/charmbracelet/vhs)
because it is a script: the commands and the keystrokes of the edit are
written in `cdc.tape`, so a new recording repeats the same steps with the
current compiler. VHS runs in its Docker image, which brings the terminal
(ttyd) and the GIF encoder (ffmpeg); nothing is installed on the host. A
session recorder such as asciinema records what someone types by hand,
and needs a second tool to make a GIF.

To record again, from the repository root:

```console
bash demo/record.sh
```

It needs Docker and bash (Git Bash on Windows). The script

1. stops if another container is running: one container at a time
   (AGENTS.md, "Machines with limited resources");
2. builds the image from `git archive HEAD`, so the `volt` in the
   recording is the committed source (Rust 1.95, a static Linux binary).
   Commit a compiler change before you record it;
3. records `demo/cdc.tape` and writes `demo/cdc-demo.gif`;
4. fails if the file edited in the recording differs from
   `demo/crossing_fixed.volt`;
5. runs the two `volt check` commands again without the terminal and
   prints their output. The text under the GIF in `README.md` is this
   output; replace it when it changes.

The tape's hidden setup line sets `VOLT_COLOR=always`, so the
diagnostics are coloured as in a terminal; the text under the GIF comes
from a second run with `NO_COLOR=1`.

The tape's `Sleep` lines keep the recording under 60 seconds. When the CDC
chapter changes its code, change `demo/crossing.volt` and
`demo/crossing_fixed.volt` with it (`check_book.py` fails while they
differ) and record again.

## Terms

Use the terms of [`docs/spec/GLOSSARY.md`](../docs/spec/GLOSSARY.md). Add
every hardware term the book introduces to `src/glossary.md`.

## Screenshots

Put images in `src/images/`, give them `class="screenshot"` and alt text
that says what the image shows. Say how the screenshot was made (for
example, GTKWave 3.3.116 on Linux).

## Building and checking locally

```console
cargo build -p volt-driver --bin volt
python3 book/tools/check_book.py --volt target/debug/volt
python3 book/tools/check_book.py --volt target/debug/volt --run-tests   # needs Verilator; with Docker add --backend docker
python3 book/tools/check_book.py --volt target/debug/volt --self-test   # the checker's own tests
mdbook serve book --open
```
