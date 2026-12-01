//~ E0017
// #219: a timing attribute on a register is written to the constraint
// files as get_cells {<name>_reg*} (docs/spec/cli-contract.md: register
// cells follow the Vivado / Design Compiler convention <name>_reg). Here
// the pattern of `slow`, {slow_reg*}, also matched the cells of the second
// register `slow_reg` (slow_reg_reg[0..7]): OpenSTA found 16 cells instead
// of 8, and the four-cycle relaxation applied to a register the attribute
// does not name, with no diagnostic (`volt check` reported nothing).
// ADR-0154: the constraint model derives every register's cell names from
// one table, and a pattern that would also select another flip-flop of the
// module is E0017 (rename one of the registers). Fixed by the pull request
// that closes #219 and #511.

domain A { clock = posedge, reset = none, frequency = 100.mhz, }

module T {
    in  clk : clock @A
    in  d   : u8 @A
    out q   : u8 @A
    out q2  : u8 @A

    @multicycle(4)
    reg slow     : u8 = 0
    reg slow_reg : u8 = 0

    on clk {
        slow     <= d
        slow_reg <= slow
    }
    q  = slow
    q2 = slow_reg
}
