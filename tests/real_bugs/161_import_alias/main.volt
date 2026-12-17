//~ W3002
// #161: an item imported under an alias (`use other::X as J`) was the real
// item for the resolver alone; the later stages looked the item up by the
// written name. `y = J` went into the SystemVerilog as the undeclared name
// `J` with exit code 0, and an alias of a struct, enum, type, fn, domain or
// module was refused with a misleading code (E0003, E2005, E3002).
// name-resolution.md §3.3 and ADR-0042 §3: `as` changes the local name, the
// item is the same, so the alias gives what the real name gives. Fixed by
// the pull request that closes #161 (ADR-0181): the alias is bound to the
// real item once, before the later stages.
use other::X as J;
use other::N as Len;
use other::inc as flip;
use other::Pair as Q;
use other::State as T;
use other::Word as W;
use other::Fast as F;
use other::Invert as Inv;
use other::Flag as On;

// Every position of the issue's table.
module M {
    in  clk    : clock @F
    in  rst    : reset @F
    in  a      : W @F
    in  n      : uint<Len> @F
    in  go     : bool @F
    out value  : u8 @F
    out masked : u8 @F
    out narrow : uint<Len> @F
    out hit    : bool @F
    out called : u8 @F
    out pair   : u8 @F
    out inv    : u8 @F
    out held   : u8 @F
    out busy   : bool @F

    let p = Q { a: a, b: J }
    let i = Inv { a: a }
    reg r : u8 @F = J
    reg s : T @F = T::Idle
    on clk {
        if go {
            r <= a
            s <= T::Busy
        }
    }
    value = J
    masked = a ^ J
    narrow = n
    hit = a == J
    called = flip(a)
    pair = p.a ^ p.b
    inv = i.b
    held = r
    busy = s == T::Busy
}

// A local that has the item's real name does not capture the alias.
module C {
    in  X : u8
    out y : u8
    y = X ^ J
}

// The alias as the source of `sync()` is the constant, and its
// synchronizer is not the one of the port that has the same real name
// (the port is in the domain of `clk`: W3002).
module B {
    in  clk    : clock
    in  rst    : reset
    in  Flag   : bool
    out fixed  : bool
    out synced : bool
    fixed = sync(On, clk)
    synced = sync(Flag, clk)
}

test "the alias has the value of the imported item" {
    let dut = M { };
    dut.a = 90;
    dut.n = 9;
    dut.go = false;
    step(2);
    // X = 7, so J is 7. 90 = 0x5A: 0x5A ^ 0x07 = 0x5D = 93; inc gives
    // 0x5A ^ 1 = 0x5B = 91; the pair is (90, 7), again 93; ~0x5A = 0xA5 =
    // 165. r resets to J = 7 and s to Idle.
    assert_eq(dut.value, 7);
    assert_eq(dut.masked, 93);
    assert_eq(dut.narrow, 9);
    assert_eq(dut.hit, 0);
    assert_eq(dut.called, 91);
    assert_eq(dut.pair, 93);
    assert_eq(dut.inv, 165);
    assert_eq(dut.held, 7);
    assert_eq(dut.busy, 0);
    // With go high the edge loads r with a = 12 and s with Busy.
    dut.a = 12;
    dut.go = true;
    step(1);
    assert_eq(dut.held, 12);
    assert_eq(dut.busy, 1);
    // a = 7 equals J, and 7 ^ 7 = 0.
    dut.a = 7;
    dut.go = false;
    step(1);
    assert_eq(dut.hit, 1);
    assert_eq(dut.masked, 0);
    assert_eq(dut.held, 12);
}

test "a port named X does not capture the alias of X" {
    let dut = C { };
    // y = 0x50 ^ 7 = 0x57 = 87; a captured alias would give X ^ X = 0.
    dut.X = 80;
    step(1);
    assert_eq(dut.y, 87);
}

test "the source of sync is the constant, not the port" {
    let dut = B { };
    dut.Flag = false;
    step(8);
    // Both values have passed two stages: the constant Flag is true, the
    // port Flag is false.
    assert_eq(dut.fixed, 1);
    assert_eq(dut.synced, 0);
}

test "an alias in a test block" {
    let dut = C { };
    // J is 7: y = 7 ^ 7 = 0.
    dut.X = J;
    step(1);
    assert_eq(dut.y, J ^ J);
}
