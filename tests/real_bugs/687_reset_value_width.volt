//~ PASS
// #687: the reset value of a register was written into the generated
// SystemVerilog as a bare expression. In the reset branch the value is the
// right-hand side of an assignment to the register, so SystemVerilog
// computed `K << 4` (K : u8) at the register's 12 bits: the register reset
// to 0xA50 for K = 0xA5, with no diagnostic, while `direct = K << 4` gave
// 0x050. `reg r : T = expr` checks `expr` against `T` like an assignment
// (type-inference.md, section 6); it is not folded by the constant
// evaluator (ADR-0151), so the value is the one the expression has in its
// own type: a shift and `~` have the type of their operand and do not
// widen (type-inference.md 3.3 and 3.4). The same holds for each element
// of an array register's reset value.
// Fixed by the pull request that closes #687: the reset value is written
// like an assignment to the register, computed at its own width and then
// widened (ADR-0175).
const K : u8 = 0xA5

module M {
    in  clk  : clock
    in  en   : bool
    in  d    : u12
    out q_shl : u12
    out q_not : u12
    out rep0  : u12
    out rep1  : u12
    out lst0  : u12
    out lst1  : u12

    reg r_shl : u12 = K << 4
    reg r_not : u12 = ~K
    reg rep   : [u12; 2] = [K << 4; 2]
    reg lst   : [u12; 2] = [K << 4, ~K]

    on clk {
        if en {
            r_shl  <= d
            r_not  <= d
            rep[0] <= d
            lst[0] <= d
        }
    }

    q_shl = r_shl
    q_not = r_not
    rep0  = rep[0]
    rep1  = rep[1]
    lst0  = lst[0]
    lst1  = lst[1]
}

// K = 0xA5 = 1010_0101. `K << 4` is a u8: 0101_0000 = 0x50 = 80 (at 12 bits
// 0xA50 = 2640). `~K` is a u8: 0101_1010 = 0x5A = 90 (at 12 bits 0xF5A =
// 3930). With `en` low every register keeps its reset value.
test "reset values" {
    let dut = M { };
    dut.en = false;
    step(2);
    assert_eq(dut.q_shl, 80);
    assert_eq(dut.q_not, 90);
    assert_eq(dut.rep0, 80);
    assert_eq(dut.rep1, 80);
    assert_eq(dut.lst0, 80);
    assert_eq(dut.lst1, 90);
}

// A write replaces the reset value; the elements that are not written keep
// theirs.
test "a write replaces the reset value" {
    let dut = M { };
    dut.en = true;
    dut.d = 0x123;
    step(2);
    assert_eq(dut.q_shl, 291);
    assert_eq(dut.q_not, 291);
    assert_eq(dut.rep0, 291);
    assert_eq(dut.rep1, 80);
    assert_eq(dut.lst0, 291);
    assert_eq(dut.lst1, 90);
}
