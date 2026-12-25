//~ E2025
// #780: `u0` is not a type: the integer names start at u1
// (grammar-full.ebnf) and a width of 0 is E2025 (const-eval.md). 0.1.25 gave
// no diagnostic for `const L : u0 = 5`, and since the constant had no type,
// the pattern was not checked against `s` either: it was written as `2'h1`,
// the low two bits of 5, so s = 1 gave y = 1 instead of 3 and Verilator
// accepted the file. Fixed by the pull request that closes #780.
const L : u0 = 5

module M {
    in  s : u2
    out y : u8
    y = match s { L => 1, _ => 3 }
}
