//~ EXIT 4
// #538: `[test] paths` was read by a hand-written line scanner that knew
// one form only (a one-line list of double-quoted strings). Every other
// form, valid TOML or not, gave an empty or wrong list without a word:
// `paths = ['tests']`, a multi-line list, `paths = []`, or this value that
// is not a list at all (`paths = 5`). `volt test` then ran no test and
// reported `test result: ok. 0 passed; 0 failed` with exit code 0, and the
// argument-less `volt check` checked no test file. ADR-0161: Volt.toml is
// read by one TOML reader, and a known key with a value of the wrong type
// is a Volt.toml error, exit code 4 (cli-contract §2), for every command
// that reads the project; ADR-0160 §4: a `volt test` that runs no test
// does not pass (exit code 2). Fixed by the pull request that closes #538
// and #222.
pub module M {
    in  a : u8
    out y : u8
    y = a
}
