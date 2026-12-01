//~ PASS
// Guarded by crates/volt-driver/tests/constraint_target_tests.rs
// (issue_511_struct_register_constraints_name_the_field_cells): the
// real-bug runner reads only the codes of `volt check`, which are PASS on
// 0.1.8 too; the test reads the generated .sdc and .xdc.
// #511: a struct register is one SystemVerilog signal per field (ADR-0077
// Karar 5: `p` is p_a and p_b, so its cells are p_a_reg* and p_b_reg*),
// but a timing attribute on it was written as get_cells {p_reg*}, a cell
// the netlist does not have. OpenSTA printed "Warning 349: instance
// 'p_reg*' not found" and dropped the constraint with exit code 0: the
// 5 ns limit below was not applied (the path p_a -> acc was timed against
// the 10 ns period), and the false path into h and the multicycle path
// into m were lost too. ADR-0154: the constraint names come from the same
// field rule as the SV, {p_a_reg* p_b_reg*}. Fixed by the pull request
// that closes #219 and #511.

domain A { clock = posedge, reset = none, frequency = 100.mhz, }

struct Pair { a : u8, b : u8 }

@timing(max_delay(p, acc) <= 5.ns)
module T {
    in  clk : clock @A
    in  d   : u8 @A
    out q   : u8 @A
    out q2  : u8 @A
    out q3  : u8 @A

    reg p   : Pair = Pair { a: 0, b: 0 }
    @false_path
    reg h   : Pair = Pair { a: 0, b: 0 }
    @multicycle(2)
    reg m   : Pair = Pair { a: 0, b: 0 }
    reg acc : u8 = 0

    on clk {
        p   <= Pair { a: d, b: d }
        h   <= p
        m   <= p
        acc <= p.a ^ p.b
    }
    q  = acc
    q2 = h.a ^ h.b
    q3 = m.a ^ m.b
}
