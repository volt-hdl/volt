# Introduction

Volt is a command-line tool: it has no window of its own. You write your
designs in a text editor and run `volt` commands in a terminal (PowerShell
on Windows, Terminal on macOS and Linux). [Setup](setup.md) shows how,
step by step, if you have never used a terminal.

Volt is also the name of the language those designs are written in, a
hardware description language. You describe digital circuits in a
Rust-like syntax, and the compiler writes readable SystemVerilog for your
FPGA or ASIC tools. Clock domains are part of the type system: a signal
that crosses from one clock domain to another without a synchronizer is a
compile error.

This book teaches Volt by building things. [Setup](setup.md) gets your
computer ready: a terminal, a folder, an editor, Volt and Docker Desktop.
Then come three parts:

- **Part I, the Tour**, takes about 15 minutes. You create a project,
  meet a clock domain crossing error, fix it, run tests and look at a
  waveform.
- **Part II, the Tutorial**, builds one design per chapter: a counter, a
  state machine, a UART, a design with two clocks, and more.
- **Part III, the Cookbook**, is a set of recipes for common hardware
  tasks: a Volt module in an existing SystemVerilog project, FIFOs,
  crossings, reset synchronizers, register maps, pipelines.

**Already have a SystemVerilog project?** You can start with one module.
[Using Volt in an existing project](cookbook/existing-project.md) places
a Volt module in a SystemVerilog design and tests the two together; the
rest of the design stays SystemVerilog. If you stop using Volt, the
generated SystemVerilog stays in your project:
[If you stop using Volt](exit.md) shows what you keep and how to go on
without Volt. [Proposing Volt to your team](team.md) answers the
questions a team asks before it starts (license, releases, known bugs,
how the compiler is tested), each with its source.

> **Status.** Volt is an early-stage project (version 0.1). The Tour and
> the counter chapter are written; the other chapters list what they will
> cover and point to working examples in the repository.

## Two kinds of readers

This book is written for two groups at once:

- people who are **new to hardware** and have written software before, and
- **FPGA and ASIC engineers** who know SystemVerilog.

The main text is for both. It explains what to type and what happens. Two
kinds of side boxes add detail for one group. You can skip either kind;
the main text reads the same without them.

<div class="box new-to-hw">

**New to hardware?**

Boxes like this one explain a hardware idea the main text uses: a clock, a
flip-flop, a reset. If you have designed digital logic before, skip them.

</div>

<div class="box from-sv">

**Coming from SystemVerilog?**

Boxes like this one show the SystemVerilog you would write for the same
thing, what Volt does differently, and why. If SystemVerilog is new to you,
skip them.

</div>

## Code in this book

Every Volt example in this book is checked by `volt check` in continuous
integration, and the tests in it run in Verilator. Some examples are
wrong on purpose, to show an error; the text says so each time. Command
output is copied from real runs; the chapter says where it ran.

Setup and the Tour label every block: **Type this** is a command to
copy, **You should see** is what it prints, and **Create this file**
gives a file's name and contents. [Setup](setup.md#the-three-kinds-of-blocks-in-this-book)
explains the three.

The source of this book is in the
[`book/`](https://github.com/volt-hdl/volt/tree/main/book) directory of the
Volt repository. Corrections are welcome.
