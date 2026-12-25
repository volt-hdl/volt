//! Enum'un bildirilen taban genişliği sessizce düşmez (#772, ADR-0074,
//! ADR-0160).
//!
//! Tip denetimi `bits<clog2(16)>`'yı 4 bit hesaplar; SystemVerilog
//! üreticisi `clog2`'yi katlayamaz ve varyantların sığdığı en küçük
//! genişliği yazıyordu (2 bit, tanısız). Kural: iki genişlik farklıysa ve
//! enum kullanılıyorsa taban tipinde bir kez E2005; eşitse tanı yok.
//! Genişliği tip denetiminin de bilmediği taban tipinde aynı tipli portun
//! kodu (E2023, E2021) tek başına.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const E4: &str = "enum E : bits<clog2(16)> { X = 1, Y = 2 }";

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-enum-base-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    dir
}

#[derive(Debug)]
struct Diag {
    code: String,
    file: String,
    line: u64,
    /// Birincil aralığın kaynak metni (tek satırlık aralık).
    text: String,
    message: String,
    reason: String,
    help: String,
}

/// `volt check --format json m.volt`: çıkış kodu ve hatalar.
fn check_in(dir: &Path, lang: &str) -> (Option<i32>, Vec<Diag>) {
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .current_dir(dir)
        .args(["--lang", lang, "check", "--format", "json", "m.volt"])
        .output()
        .expect("volt çalışmalı");
    let env: Value = serde_json::from_slice(&out.stdout).expect("json");
    let diags = env["diagnostics"]
        .as_array()
        .expect("tanılar")
        .iter()
        .map(|d| {
            let span = &d["spans"][0];
            let file = span["file"].as_str().unwrap_or_default().to_string();
            let line = span["start"]["line"].as_u64().unwrap_or_default();
            let col = |at: &str| span[at]["col"].as_u64().unwrap_or_default() as usize;
            let name = Path::new(&file).file_name().expect("dosya adı");
            let src = std::fs::read_to_string(dir.join(name)).expect("kaynak");
            let text = src
                .lines()
                .nth(line as usize - 1)
                .and_then(|l| l.get(col("start") - 1..col("end") - 1))
                .unwrap_or_default()
                .to_string();
            let str_of = |v: &Value| v.as_str().unwrap_or_default().to_string();
            Diag {
                code: str_of(&d["code"]),
                file: name.to_string_lossy().into_owned(),
                line,
                text,
                message: str_of(&d["message"]),
                reason: d["notes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|n| n["kind"] == "reason")
                    .map(|n| str_of(&n["text"]))
                    .collect(),
                help: str_of(&d["help"]),
            }
        })
        .filter(|d| d.code.starts_with('E'))
        .collect();
    (out.status.code(), diags)
}

fn check(tag: &str, src: &str) -> (Option<i32>, Vec<Diag>) {
    let dir = temp_dir(tag);
    std::fs::write(dir.join("m.volt"), src).expect("yazılmalı");
    let result = check_in(&dir, "en");
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// `volt build m.volt`: çıkış kodu ve üretilen SV'nin tamamı.
fn build(tag: &str, src: &str) -> (Option<i32>, String) {
    let dir = temp_dir(tag);
    std::fs::write(dir.join("m.volt"), src).expect("yazılmalı");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .current_dir(&dir)
        .args(["build", "m.volt", "--target-dir", "out"])
        .output()
        .expect("volt çalışmalı");
    let sv = std::fs::read_to_string(dir.join("out/rtl/M.sv")).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    (out.status.code(), sv)
}

/// Enum'un her kullanıldığı yer: `E`'nin 4 biti SV'ye 2 bit inerdi.
const USES: [(&str, &str); 14] = [
    (
        "port",
        "module M {\n    in  a : bool\n    out o : E\n    o = if a { E::X } else { E::Y }\n}\n",
    ),
    (
        "let",
        "module M {\n    in  a : bool\n    out o : bool\n    let e : E = if a { E::X } else { E::Y }\n    o = e == E::X\n}\n",
    ),
    (
        "untyped-let",
        "module M {\n    in  a : bool\n    out o : bool\n    let e = if a { E::X } else { E::Y }\n    o = e == E::X\n}\n",
    ),
    (
        "wire",
        "module M {\n    in  a : bool\n    out o : bool\n    wire e : E\n    e = if a { E::X } else { E::Y }\n    o = e == E::X\n}\n",
    ),
    (
        "reg",
        "module M {\n    in  clk : clock\n    in  a : bool\n    out o : bool\n    reg e : E = E::X\n    on clk { e <= if a { E::X } else { E::Y } }\n    o = e == E::X\n}\n",
    ),
    (
        "struct",
        "struct S { e : E, b : u8 }\nmodule M {\n    in  s : S\n    out o : S\n    o = s\n}\n",
    ),
    (
        "fifo",
        "module M {\n    in  clk : clock\n    in  w : bool\n    in  r : bool\n    in  d : E\n    out o : E\n    out e : bool\n    let f = SyncFifo<E, 4> { clk: clk, wr_en: w, wr_data: d, rd_en: r }\n    o = f.rd_data\n    e = f.empty\n}\n",
    ),
    (
        "child",
        "module B {\n    in  e : E\n    out q : bool\n    q = e == E::X\n}\nmodule M {\n    in  e : E\n    out o : bool\n    let b = B { e: e }\n    o = b.q\n}\n",
    ),
    (
        "extern",
        "extern module R {\n    in  e : E\n    out q : E\n}\nmodule M {\n    in  a : bool\n    out o : bool\n    let r = R { e: if a { E::X } else { E::Y } }\n    o = r.q == E::X\n}\n",
    ),
    (
        "match",
        "module M {\n    in  e : E\n    out o : bool\n    o = match e { E::X => true, E::Y => false }\n}\n",
    ),
    (
        "cast",
        "module M {\n    in  a : bits<4>\n    out o : bool\n    o = a == (E::X as bits<4>)\n}\n",
    ),
    (
        "const",
        "const K : E = E::Y\nmodule M {\n    in  a : bits<4>\n    out o : bool\n    o = a == (K as bits<4>)\n}\n",
    ),
    (
        "function",
        "fn f(e : E) -> bool { e == E::X }\nmodule M {\n    in  a : bool\n    out o : bool\n    o = f(if a { E::X } else { E::Y })\n}\n",
    ),
    (
        "alias",
        "type T = E\nmodule M {\n    in  a : bool\n    out o : T\n    o = if a { E::X } else { E::Y }\n}\n",
    ),
];

#[test]
fn every_use_of_a_narrowed_enum_is_one_e2005_at_the_base_type() {
    for (name, body) in USES {
        let (code, diags) = check(&format!("use-{name}"), &format!("{E4}\n{body}"));
        assert_eq!(code, Some(1), "{name}: {diags:?}");
        assert_eq!(diags.len(), 1, "{name}: {diags:?}");
        let d = &diags[0];
        assert_eq!(
            (d.code.as_str(), d.line, d.text.as_str()),
            ("E2005", 1, "bits<clog2(16)>"),
            "{name}"
        );
    }
}

#[test]
fn volt_build_refuses_the_same_design_and_writes_no_sv() {
    let (code, sv) = build("build", &format!("{E4}\n{}", USES[0].1));
    assert_eq!((code, sv.as_str()), (Some(1), ""));
}

#[test]
fn the_text_gives_both_widths_the_reason_and_the_number_to_write() {
    let (_, diags) = check("text", &format!("{E4}\n{}", USES[0].1));
    assert_eq!(
        diags[0].message,
        "enum 'E' declares the width 4, but the SystemVerilog emitter would write the width 2"
    );
    assert_eq!(
        diags[0].reason,
        "the type checker computes the declared width, but the SystemVerilog emitter folds constants on its own and cannot fold a call to 'clog2' yet; it would use the smallest width that holds the variants"
    );
    assert_eq!(
        diags[0].help,
        "write the width as a number: enum E : bits<4> (see volt explain E2005)"
    );
}

/// ADR-0099: help'in yazdığı taban tipi yerine konunca derlenir ve port
/// bildirilen 4 bittir. Her yazılış kendi ailesini (`bits`, `uint`) korur.
#[test]
fn the_base_type_the_help_names_compiles_with_the_declared_width() {
    let forms = [
        ("bits", "", "bits<clog2(16)>", "bits<4>"),
        ("uint", "", "uint<clog2(16)>", "uint<4>"),
        ("const", "const W : u32 = clog2(16)\n", "bits<W>", "bits<4>"),
        ("cast", "", "bits<4 as u8>", "bits<4>"),
        ("alias", "type T = uint<clog2(16)>\n", "T", "uint<4>"),
    ];
    for (tag, before, base, fixed) in forms {
        let src = |base: &str| format!("{before}enum E : {base} {{ X = 1, Y = 2 }}\n{}", USES[0].1);
        let (_, diags) = check(&format!("help-{tag}"), &src(base));
        assert_eq!(diags.len(), 1, "{tag}: {diags:?}");
        let d = &diags[0];
        assert_eq!((d.code.as_str(), d.text.as_str()), ("E2005", base), "{tag}");
        assert!(
            d.help.contains(&format!("enum E : {fixed} (")),
            "{tag}: {}",
            d.help
        );
        let (code, sv) = build(&format!("help-{tag}"), &src(fixed));
        assert_eq!(code, Some(0), "{tag}");
        assert!(sv.contains("output logic [3:0] o"), "{tag}: {sv}");
    }
}

/// Genişlikler eşitse tanı yok ve SV, genişliği sayıyla yazılmış
/// tasarımınkiyle bayt bayt aynı (aynı tip, ADR-0074).
#[test]
fn equal_widths_give_no_diagnostic_and_the_same_sv_as_the_number() {
    let two = |w: &str| format!("enum E : bits<{w}> {{ X = 1, Y = 2 }}\n{}", USES[0].1);
    let five = |w: &str| {
        format!(
            "enum E : bits<{w}> {{ A, B, C, D, F }}\nmodule M {{\n    in  a : bool\n    out o : E\n    o = if a {{ E::A }} else {{ E::F }}\n}}\n"
        )
    };
    for (tag, folded, number, port) in [
        ("two", two("clog2(4)"), two("2"), "output logic [1:0] o"),
        ("five", five("clog2(8)"), five("3"), "output logic [2:0] o"),
    ] {
        let (code, diags) = check(&format!("eq-{tag}"), &folded);
        assert!(code == Some(0) && diags.is_empty(), "{tag}: {diags:?}");
        let (code, sv) = build(&format!("eq-{tag}"), &folded);
        assert_eq!(code, Some(0), "{tag}");
        assert!(sv.contains(port), "{tag}: {sv}");
        assert_eq!(sv, build(&format!("eq-{tag}"), &number).1, "{tag}");
    }
}

#[test]
fn an_unused_enum_gets_no_diagnostic() {
    for (tag, base) in [("clog2", "clog2(16)"), ("div", "1 / 0"), ("true", "true")] {
        let src = format!(
            "enum E : bits<{base}> {{ X = 1, Y = 2 }}\nmodule M {{\n    in  a : bool\n    out o : bool\n    o = a\n}}\n"
        );
        let (code, diags) = check(&format!("unused-{tag}"), &src);
        assert!(code == Some(0) && diags.is_empty(), "{tag}: {diags:?}");
    }
}

/// Genişliği tip denetiminin de bilmediği taban tipi: aynı tipli portun
/// kodu, bir kez, ardından E2005 yok (hataya kapalı, ADR-0160).
#[test]
fn an_unknown_base_width_gets_the_code_of_a_port_once() {
    for (tag, before, width, expected) in [
        ("div", "", "1 / 0", "E2023"),
        ("true", "", "true", "E2021"),
        ("enum-cast", "enum F { A = 4 }\n", "F::A as u8", "E2021"),
        ("undefined", "", "Q", "E1001"),
        ("cycle", "const L : u32 = L\n", "L", "E2020"),
        (
            "overflow",
            "",
            "170141183460469231731687303715884105727 + 1",
            "E2022",
        ),
    ] {
        let port = format!(
            "{before}module M {{\n    in  a : bits<{width}>\n    out o : bool\n    o = a[0]\n}}\n"
        );
        let codes = |d: &[Diag]| d.iter().map(|d| d.code.clone()).collect::<Vec<_>>();
        let (_, as_port) = check(&format!("unk-port-{tag}"), &port);
        assert_eq!(codes(&as_port), [expected], "{tag} (port)");
        for (use_name, body) in USES {
            let src = format!("{before}enum E : bits<{width}> {{ X = 1, Y = 2 }}\n{body}");
            let (code, diags) = check(&format!("unk-{tag}-{use_name}"), &src);
            assert_eq!(code, Some(1), "{tag}, {use_name}");
            assert_eq!(codes(&diags), [expected], "{tag}, {use_name}: {diags:?}");
            assert_eq!(diags[0].text, as_port[0].text, "{tag}, {use_name}");
        }
    }
}

/// Taban genişliği bir döngüden gelen enum (#766 ile #772 birlikte): enum
/// kullanılsa da kullanılmasa da döngünün E2020'si tek tanıdır. Döngü bir
/// enum değerinden geçince 0.1.24 burada yığın taşmasıyla ölüyordu.
/// Sabitin adı `L`: `USES` içindeki bir gövde `K`'yi bildirir.
#[test]
fn a_base_width_from_a_cycle_is_one_e2020_and_nothing_else() {
    let unused = "module M {\n    in  a : bool\n    out o : bool\n    o = a\n}\n";
    let variants = "{ X = 1, Y = 2 }";
    for (tag, src, at) in [
        (
            "const",
            format!("const L : u32 = L\nenum E : bits<L> {variants}\n"),
            "L",
        ),
        (
            "const-below",
            format!("enum E : bits<L> {variants}\nconst L : u32 = L\n"),
            "L",
        ),
        (
            "const-of-enum-value",
            format!(
                "enum F {{ A = F::A }}\nconst L : u32 = F::A as u32\nenum E : bits<L> {variants}\n"
            ),
            "A",
        ),
        (
            "enum-value",
            format!("enum F {{ A = F::A }}\nenum E : bits<F::A as u8> {variants}\n"),
            "A",
        ),
    ] {
        for (use_name, body) in USES.into_iter().chain([("unused", unused)]) {
            let (code, diags) = check(&format!("cyc-{tag}-{use_name}"), &format!("{src}{body}"));
            assert_eq!(code, Some(1), "{tag}, {use_name}: {diags:?}");
            assert_eq!(diags.len(), 1, "{tag}, {use_name}: {diags:?}");
            assert_eq!(
                (diags[0].code.as_str(), diags[0].text.as_str()),
                ("E2020", at),
                "{tag}, {use_name}"
            );
        }
        let (code, sv) = build(&format!("cyc-{tag}"), &format!("{src}{}", USES[0].1));
        assert_eq!((code, sv.as_str()), (Some(1), ""), "{tag}");
    }
}

/// İki enum aynı takma adı paylaşır, yalnız ikincisi kullanılır: tanı yine
/// çıkar; ikisi de kullanılınca bir kez.
#[test]
fn enums_that_share_an_alias_report_its_width_once() {
    let head = "type T = bits<1 / 0>\nenum A : T { P = 1, Q = 2 }\nenum E : T { X = 1, Y = 2 }\n";
    let both = "module M {\n    in  p : A\n    in  e : E\n    out o : bool\n    o = p == A::P && e == E::X\n}\n";
    for (tag, body) in [("second", USES[0].1), ("both", both)] {
        let (code, diags) = check(&format!("shared-{tag}"), &format!("{head}{body}"));
        assert_eq!(code, Some(1), "{tag}");
        assert_eq!(diags.len(), 1, "{tag}: {diags:?}");
        assert_eq!(
            (diags[0].code.as_str(), diags[0].text.as_str()),
            ("E2023", "1 / 0")
        );
    }
}

#[test]
fn an_imported_enum_is_reported_in_the_file_that_declares_it() {
    let dir = temp_dir("import");
    std::fs::write(dir.join("types.volt"), format!("pub {E4}\n")).expect("yazılmalı");
    std::fs::write(dir.join("m.volt"), format!("use types::E\n{}", USES[0].1)).expect("yazılmalı");
    let (code, diags) = check_in(&dir, "en");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, Some(1), "{diags:?}");
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(
        (
            diags[0].code.as_str(),
            diags[0].file.as_str(),
            diags[0].text.as_str()
        ),
        ("E2005", "types.volt", "bits<clog2(16)>")
    );
}
