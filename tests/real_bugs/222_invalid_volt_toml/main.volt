//~ EXIT 4
// #222: a Volt.toml that is not valid TOML (this one is `this is { not
// toml`) was ignored without a word: `volt check main.volt` and `volt
// build main.volt` compiled the file with the default settings and exited
// 0, so a setting the file was meant to carry was silently lost. The CLI
// contract gives exit code 4 for a broken Volt.toml (cli-contract §2,
// "Yapılandırma hatası: Volt.toml bozuk/eksik"); ADR-0160 §2 and ADR-0161:
// Volt.toml is read by one reader, a real TOML parser, and a file it
// cannot read stops every command that reads the project, file mode
// included, with exit code 4. Fixed by the pull request that closes #222
// and #538.
pub module M {
    in  a : u8
    out y : u8
    y = a
}
