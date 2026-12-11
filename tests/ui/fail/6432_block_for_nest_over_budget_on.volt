//~ E2027
// #643 (ADR-0174): the same limit in an `on` block. 4096 × 16 = 65 536
// combinations: E2027. 0.1.16 checked `j` without its value, so `r[j - 1]`
// at j = 0 (`r[-1]`, E2006) was written to SystemVerilog as `r[-1]`.

module NestOverBudgetOn {
    in  clk : clock
    in  d   : bool
    out q   : bool

    reg r : bits<16> = 0 as bits<16>

    on clk {
        r[0] <= d
        for i in 0..4096 {
            for j in 0..16 { r[j] <= r[j - 1] }
            //~^ ERROR the nested loops 'for i', 'for j' unroll 65536 combinations, the limit is 65535
        }
    }

    q = r[15]
}
