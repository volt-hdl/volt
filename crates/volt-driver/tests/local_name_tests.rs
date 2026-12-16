//! Kaynakta yazılan ad kendi bildirimine ve kendi tipine bağlanır (#154,
//! #155, #714; name-resolution.md §2, §4, §6).
//!
//! Derleyici düz adlar üretir: struct sinyalinin yaprağı `p_x` (ADR-0077
//! Karar 5), bundle portunun düz portu `aw_addr` (ADR-0039), `@mmio`
//! register'ı `mmio_control` (ADR-0044), çift yönlü portun sürücüsü `dq_oe`
//! (ADR-0051), pipeline sınır register'ı `first_a_r` (ADR-0038). Aynı adı
//! taşıyan blok yereli (`let`, döngü değişkeni) ayrı bir bildirimdir:
//!
//! * değerler Verilator'da, kaynaktan elle hesaplanan sayılarla sınanır;
//! * derleyicinin iki bildirimi ayırmak için kullandığı iç ad (`p_x#1`) ne
//!   üretilen dosyalarda ne de bir tanıda görünür: tanı, yerelin adı hiç
//!   çakışmasaydı verilecek tanıdır;
//! * açılımda kaybolan bir adın (bundle portu, `regs`) ikinci bildirimi
//!   E1003'tür; `@mmio`'nun ürettiği AXI portlarının adı boştur.
//!
//! Araç yoksa simülasyon testleri atlanır; `VOLT_REQUIRE_TOOLS=verilator`
//! ile yokluk testi düşürür (ADR-0079 §3).

mod tools;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-localname-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    dir
}

fn volt(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_TOOL_BACKEND", "local")
        .env("NO_COLOR", "1")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("volt çalışmalı")
}

fn text(out: &Output) -> String {
    format!(
        "{}\n--- stderr\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn ui(rel: &str) -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/ui")
        .join(rel);
    std::fs::read_to_string(file).expect("ui dosyası")
}

// ═══ Değerler ═══════════════════════════════════════════════════════════

/// `src`'nin test bloklarını `volt test` ile koşar; `passed`'i de geçmeli.
fn sim(tag: &str, src: &str, passed: usize) {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let dir = temp_dir(tag);
    std::fs::write(dir.join("case.volt"), src).expect("yaz");
    let out = volt(
        &dir,
        &["--lang", "en", "test", "case.volt", "--target-dir", "build"],
    );
    let text = text(&out);
    eprintln!("--- volt test (local_name_tests::{tag})\n{text}");
    assert!(out.status.success(), "{text}");
    assert!(
        text.contains(&format!("{passed} passed; 0 failed")),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Struct yaprağı ile port, `let`, döngü değişkeni, kök const; iki `let`in
/// iki struct tipi. Beklenen değerler dosyanın yorumlarında.
#[test]
fn a_struct_leaf_and_a_written_name_keep_their_values() {
    sim("leaf", &ui("pass/1541_struct_leaf_and_local_names.volt"), 2);
}

/// Düz port, sanal alan, sürücü register'ı, bus register'ı, aşama değeri ve
/// aynı adlı yerel.
#[test]
fn a_flat_name_and_a_local_name_keep_their_values() {
    sim("flat", &ui("pass/1542_flat_port_and_local_names.volt"), 3);
}

/// `@mmio`'nun ürettiği `aw`, `w`, `b`, `ar`, `r` portlarının adı kullanıcı
/// sinyaline açıktır: sinyaller de bus da doğru çalışır.
#[test]
fn the_generated_bus_ports_leave_their_names_free() {
    sim("bus", &ui("pass/1551_mmio_bus_names_stay_free.volt"), 1);
}

/// Adı başka bir bildirimin struct'ıyla aynı olan bildirimler: struct portu,
/// struct çıkışlı örnek, döngü değişkeni, fonksiyonun kök const'u, tip ve
/// desendeki kök const. a = 5, s = 201:
///
/// * `Swap`: içteki `p`'nin değeri dıştaki portu okur: {p.b, p.a} = 201, 5.
/// * `LongField`: portun `x_y` alanı 5, yerel `p_x`'in `y` alanı 201.
/// * `Instance`: örneğin çıkışı 5, aynı adlı `let` 201.
/// * `Loop`: port alanı 5; 4 bitlik 0b0101'in bir olan son biti 2: true, 2.
/// * `FnConst`: `f` gövdesi kök `K.x`'i okur: 7 ^ 5 = 2; telinki 201.
/// * `FnBlock`: blok yereli `K` 201; `f` yine 2.
/// * `FnPlain`: `h` kök `c` = 3'ü okur: 3 ^ 5 = 6; yerel `c.x` 201.
/// * `TypePattern`: `uint<g_x>` 3 bittir, 5 sığar: 5; a == g_x (3) iken
///   201, a = 5 iken 0.
#[test]
fn a_shadowed_struct_keeps_the_outer_value() {
    let src = r#"struct S { x : u8 }
struct Two { a : u8, b : u8 }
struct Long { x_y : u8 }
struct Short { y : u8 }
const K : S = S { x: 7 }
const c : u8 = 3
const g_x : u8 = 3
fn f(a: u8) -> u8 { K.x ^ a }
fn h(a: u8) -> u8 { c ^ a }
module Swap {
    in  p : Two
    out y : u8
    out z : u8
    comb {
        let p : Two = Two { a: p.b, b: p.a }
        y = p.a
        z = p.b
    }
}
module LongField {
    in  p : Long
    in  s : u8
    out y : u8
    out z : u8
    comb {
        let p_x : Short = Short { y: s }
        y = p.x_y
        z = p_x.y
    }
}
module Sub {
    in  d : S
    out q : S
    q = d
}
module Instance {
    in  a : u8
    in  s : u8
    out y : u8
    out z : u8
    wire w : S
    w = S { x: a }
    let u = Sub { d: w }
    y = u.q.x
    comb {
        let u : S = S { x: s }
        z = u.x
    }
}
module Loop {
    in  p : S
    in  a : bits<4>
    out y : u8
    out z : bool
    out n : u8
    y = p.x
    comb {
        z = false
        n = p.x
        for p in 0..4 {
            if a[p] {
                z = true
                n = p
            }
        }
    }
}
module FnConst {
    in  a : u8
    in  s : u8
    out y : u8
    out z : u8
    wire K : S
    K = S { x: s }
    y = f(a)
    z = K.x
}
module FnBlock {
    in  a : u8
    in  s : u8
    out y : u8
    out z : u8
    comb {
        let K : S = S { x: s }
        y = f(a)
        z = K.x
    }
}
module FnPlain {
    in  a : u8
    in  s : u8
    out y : u8
    out z : u8
    comb {
        let c : S = S { x: s }
        y = h(a)
        z = c.x
    }
}
module TypePattern {
    in  a : u8
    in  s : u8
    out y : u8
    out z : u8
    wire g : S
    g = S { x: s }
    let w : uint<g_x> = a as uint<g_x>
    y = w as u8
    z = match a { g_x => g.x, _ => 0 }
}
module Both {
    in  a  : u8
    in  s  : u8
    out y0 : u8
    out z0 : u8
    out y1 : u8
    out z1 : u8
    out y2 : u8
    out z2 : bool
    out n2 : u8
    wire two : Two
    two = Two { a: a, b: s }
    let m0 = Swap { p: two }
    y0 = m0.y
    z0 = m0.z
    wire long : Long
    long = Long { x_y: a }
    let m1 = LongField { p: long, s }
    y1 = m1.y
    z1 = m1.z
    wire one : S
    one = S { x: a }
    let m2 = Loop { p: one, a: a[3:0] }
    y2 = m2.y
    z2 = m2.z
    n2 = m2.n
}
test "a struct port and the local that shadows it" {
    let dut = Both { };
    dut.a = 5;
    dut.s = 201;
    step(1);
    assert_eq(dut.y0, 201);
    assert_eq(dut.z0, 5);
    assert_eq(dut.y1, 5);
    assert_eq(dut.z1, 201);
    assert_eq(dut.y2, 5);
    assert_eq(dut.z2, true);
    assert_eq(dut.n2, 2);
}
test "an instance and the local that shadows it" {
    let dut = Instance { };
    dut.a = 5;
    dut.s = 201;
    step(1);
    assert_eq(dut.y, 5);
    assert_eq(dut.z, 201);
}
test "a function reads the root constant, not the wire" {
    let dut = FnConst { };
    dut.a = 5;
    dut.s = 201;
    step(1);
    assert_eq(dut.y, 2);
    assert_eq(dut.z, 201);
}
test "a function reads the root constant, not the block let" {
    let dut = FnBlock { };
    dut.a = 5;
    dut.s = 201;
    step(1);
    assert_eq(dut.y, 2);
    assert_eq(dut.z, 201);
}
test "a function reads a plain constant, not the struct let" {
    let dut = FnPlain { };
    dut.a = 5;
    dut.s = 201;
    step(1);
    assert_eq(dut.y, 6);
    assert_eq(dut.z, 201);
}
test "a type and a pattern read the root constant" {
    let dut = TypePattern { };
    dut.a = 5;
    dut.s = 201;
    step(1);
    assert_eq(dut.y, 5);
    assert_eq(dut.z, 0);
    dut.a = 3;
    step(1);
    assert_eq(dut.y, 3);
    assert_eq(dut.z, 201);
}
"#;
    sim("shadow", src, 6);
}

/// Modül düzeyi `for`: döngü değişkeni `aw_addr` ve gövdenin `let aw_ack`'i
/// portun düz adlarıyla aynıdır. `aw.addr` portu okur; örnek çıkışları
/// s + 0 + s + 1 = 2s + 1 = 13 (s = 6), port 200.
const MODULE_FOR: &str = r#"struct port Req {
    out addr : u8
    in  ack  : bool
}
module Echo {
    in  i : u8
    out q : u8
    q = i
}
module Rows {
    in  aw   : Req
    in  s    : u8
    out y    : u8
    out z    : u8
    wire sums : [u8; 2]
    z = sums[0] + sums[1]
    aw.ack = true
    y = aw.addr
    for aw_addr in 0..2 {
        let aw_ack : u8 = s + aw_addr
        let e = Echo { i: aw_ack }
        sums[aw_addr] = e.q
    }
}
"#;

#[test]
fn a_module_level_loop_keeps_its_names() {
    let test = r#"test "loop names and the flat port" {
    let dut = Rows { };
    dut.aw_addr = 200;
    dut.s = 6;
    step(1);
    assert_eq(dut.y, 200);
    assert_eq(dut.z, 13);
}
"#;
    sim("modfor", &format!("{MODULE_FOR}{test}"), 1);
}

// ═══ İç ad görünmez ═════════════════════════════════════════════════════

/// İç adın işareti bir tanımlayıcının sonunda (`p_x#1`, `aw_addr#`). SV'nin
/// `#`'leri (`M #(...)`, `##1`, `#0`) bir tanımlayıcıya bitişik değildir.
fn internal_name(text: &str) -> Option<&str> {
    text.lines().find(|l| {
        let b = l.as_bytes();
        (1..b.len()).any(|i| b[i] == b'#' && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_'))
    })
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("dizin").flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, out);
        } else {
            out.push(p);
        }
    }
}

/// Bütün üretilen dosyalar (SV, SVA, SDC, XDC, Rust, C, register haritası)
/// yazılan adları taşır; SV'de çakışan yerel `<ad>_2` olur (sv-mapping.md
/// §19).
#[test]
fn no_internal_name_in_a_generated_file() {
    let cases = [
        ("leaf", ui("pass/1541_struct_leaf_and_local_names.volt")),
        ("flat", ui("pass/1542_flat_port_and_local_names.volt")),
        ("modfor", MODULE_FOR.to_string()),
    ];
    for (tag, src) in cases {
        let dir = temp_dir(&format!("out-{tag}"));
        std::fs::write(dir.join("case.volt"), src).expect("yaz");
        let out = volt(
            &dir,
            &[
                "--lang",
                "en",
                "build",
                "--emit=sva,sdc,xdc,rust,c,regmap",
                "case.volt",
                "--target-dir",
                "build",
            ],
        );
        let log = text(&out);
        assert!(out.status.success(), "{tag}: {log}");
        assert_eq!(internal_name(&log), None, "{tag}");
        let mut produced = Vec::new();
        files(&dir.join("build"), &mut produced);
        assert!(
            produced
                .iter()
                .any(|p| p.extension().is_some_and(|e| e == "sv")),
            "{tag}: {produced:?}"
        );
        for p in produced {
            let bytes = std::fs::read(&p).expect("üretilen dosya");
            let body = String::from_utf8_lossy(&bytes);
            assert_eq!(internal_name(&body), None, "{tag}: {}", p.display());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// `volt check`'in bütün çıktısı, süre satırı ve dosya yolu dışında.
fn diagnostics(tag: &str, lang: &str, src: &str) -> String {
    let dir = temp_dir(tag);
    std::fs::write(dir.join("case.volt"), src).expect("yaz");
    let human = volt(&dir, &["--lang", lang, "check", "case.volt"]);
    let json = volt(
        &dir,
        &["--lang", lang, "check", "--format", "json", "case.volt"],
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(internal_name(&text(&json)), None, "{tag} ({lang})\n{src}");
    let env: Value = serde_json::from_slice(&json.stdout).expect("json");
    assert!(env["diagnostics"].is_array(), "{env}");
    let human = text(&human);
    assert_eq!(internal_name(&human), None, "{tag} ({lang})\n{src}");
    // (önem, kod, satır, ileti, yardım)
    let mut rows: Vec<String> = env["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["code"] != "W1002")
        .map(|d| {
            let primary = d["spans"]
                .as_array()
                .and_then(|s| s.iter().find(|s| s["primary"] == true));
            format!(
                "{} {} {} {} | {}",
                d["severity"],
                d["code"],
                primary.map_or(Value::Null, |p| p["start"]["line"].clone()),
                d["message"],
                d["help"]
            )
        })
        .collect();
    rows.sort();
    rows.join("\n")
}

/// Bloğunda `NAME` yerelini kullanan tasarım; portun düz adları `aw_addr`
/// ve `aw_ack`.
fn design(name: &str, body: &str) -> String {
    format!(
        r#"struct port Req {{
    out addr : u8
    in  ack  : bool
}}
struct P {{ x : u8 }}
enum St {{ A, B }}
fn f(a: u8) -> u8 {{ a }}
module M {{
    in  aw : Req
    in  s  : u8
    in  n  : bool
    out y  : u8
    out z  : u8
    aw.ack = n
    comb {{
        y = aw.addr
        z = 0
{}
    }}
}}
"#,
        body.replace("NAME", name)
    )
}

/// Yerelin adı portun düz adıyla (`aw_addr`) aynı olunca tanılar, adı taze
/// olan aynı girdinin tanılarıdır (W1002 dışında: gölgeleme gerçektir); iki
/// dilde de iç ad görünmez.
#[test]
fn a_local_with_a_flat_name_gets_the_diagnostics_of_any_other_name() {
    // (etiket, beklenen kodlardan biri, gövde); kodlar diagnostic
    // tanımlarından, derleyici çıktısından değil.
    let cases: [(&str, &str, &str); 24] = [
        ("unused", "W1001", "let NAME : u8 = s"),
        ("operand", "E2003", "let NAME : u8 = s\n z = NAME + n"),
        ("init", "E2003", "let NAME : bool = s\n z = NAME as u8"),
        ("cond", "E2003", "let NAME : u8 = s\n if NAME { z = 1 }"),
        ("trunc", "E2001", "let NAME : u16 = 300\n z = NAME"),
        ("sign", "E2002", "let NAME : i8 = s as i8\n z = NAME"),
        ("arg", "E2003", "let NAME : bool = n\n z = f(NAME)"),
        ("index", "E2006", "let NAME : u8 = s\n z = NAME[9] as u8"),
        ("field", "E1008", "let NAME : P = P { x: s }\n z = NAME.zz"),
        (
            "twice",
            "E1003",
            "let NAME : u8 = s\n let NAME : u8 = s\n z = NAME",
        ),
        ("driven", "E4001", "let NAME : u8 = s\n NAME = 3\n z = NAME"),
        ("space", "E1005", "let NAME : u8 = s\n z = NAME::x"),
        (
            "width",
            "E2005",
            "let NAME : u8 = s\n let q : uint<NAME> = 3\n z = 1",
        ),
        (
            "cast",
            "E2005",
            "let NAME : u8 = s\n z = (s as uint<NAME>) as u8",
        ),
        (
            "length",
            "E0003",
            "let NAME : u8 = s\n let q : [u8; NAME] = [0; NAME]\n z = q[0]",
        ),
        ("literal", "E0003", "let NAME : u8 = s\n z = NAME { x: 3 }"),
        (
            "pattern",
            "E1015",
            "let NAME : u8 = s\n z = match s { NAME => 1, _ => 2 }",
        ),
        (
            "arm",
            "E1015",
            "let NAME : u8 = s\n match s { NAME | 3 => { z = 1 }, _ => { z = 2 } }",
        ),
        (
            "loop-arm",
            "E1015",
            "for NAME in 0..2 { match s { NAME => { z = 1 }, _ => { z = 2 } } }",
        ),
        ("bound", "E2021", "for NAME in 0..s { z = NAME as u8 }"),
        ("limit", "E2027", "for NAME in 0..9000 { z = 1 }"),
        ("reversed", "E2028", "for NAME in 4..2 { z = 1 }"),
        (
            "bit",
            "E2006",
            "for NAME in 0..4 { if s[NAME + 6] { z = 1 } }",
        ),
        (
            "loop-width",
            "E2021",
            "for NAME in 1..3 { let q : uint<NAME> = 1\n z = q as u8 }",
        ),
    ];
    for (tag, code, body) in cases {
        for lang in ["en", "tr"] {
            let flat = diagnostics(tag, lang, &design("aw_addr", body));
            let fresh = diagnostics(tag, lang, &design("zq_addr", body));
            assert!(flat.contains(&format!("\"{code}")), "{tag}: {flat}");
            assert_eq!(flat, fresh.replace("zq_addr", "aw_addr"), "{tag} ({lang})");
        }
    }
}

/// Modül düzeyi `for`'un değişkeni açılımda literale döner; iletileri
/// yazılan adı gösterir.
#[test]
fn a_module_level_loop_with_a_flat_name_gets_the_diagnostics_of_any_other_name() {
    let head = "struct port Req { out addr : u8 }\n\
                module Echo { in i : u8\n out q : u8\n q = i }\n\
                module M {\n in aw : Req\n in s : u8\n out y : u8\n y = aw.addr\n";
    let cases = [
        (
            "bound",
            "E2021",
            "for NAME in 0..s { let e = Echo { i: s } }",
        ),
        (
            "limit",
            "E2027",
            "for NAME in 0..9000 { let e = Echo { i: s } }",
        ),
        (
            "reversed",
            "E2028",
            "for NAME in 3..1 { let e = Echo { i: s } }",
        ),
        (
            "value",
            "E2",
            "for NAME in 0..2 { let e = Echo { i: NAME + 300 } }",
        ),
        (
            "let",
            "E2003",
            "for k in 0..2 { let NAME : bool = s\n let e = Echo { i: s } }",
        ),
    ];
    for (tag, code, body) in cases {
        for lang in ["en", "tr"] {
            let tag = format!("mod-{tag}");
            let src = |name: &str| format!("{head}{}\n}}\n", body.replace("NAME", name));
            let flat = diagnostics(&tag, lang, &src("aw_addr"));
            let fresh = diagnostics(&tag, lang, &src("zq_addr"));
            assert!(flat.contains(&format!("\"{code}")), "{tag}: {flat}");
            assert_eq!(flat, fresh.replace("zq_addr", "aw_addr"), "{tag} ({lang})");
        }
    }
}

/// Gölgeleme uyarısı yazılan adla verilir ve portu gösterir.
#[test]
fn the_shadowing_warning_names_the_written_name() {
    for (lang, message) in [
        ("en", "'aw_addr' shadows a definition in an outer scope"),
        ("tr", "'aw_addr'"),
    ] {
        let dir = temp_dir(&format!("w1002-{lang}"));
        let src = design("aw_addr", "let NAME : u8 = s\n z = NAME");
        std::fs::write(dir.join("case.volt"), src).expect("yaz");
        let out = volt(
            &dir,
            &["--lang", lang, "check", "--format", "json", "case.volt"],
        );
        let _ = std::fs::remove_dir_all(&dir);
        let env: Value = serde_json::from_slice(&out.stdout).expect("json");
        let hits: Vec<&Value> = env["diagnostics"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| d["code"] == "W1002")
            .collect();
        assert_eq!(hits.len(), 1, "{env}");
        assert!(
            hits[0]["message"]
                .as_str()
                .is_some_and(|m| m.contains(message)),
            "{env}"
        );
    }
}

/// `M.sv`, kaynak satırı dışında.
fn module_sv(tag: &str, src: &str) -> String {
    let dir = temp_dir(&format!("sv-{tag}"));
    std::fs::write(dir.join("case.volt"), src).expect("yaz");
    let out = volt(&dir, &["build", "--target-dir", "out", "case.volt"]);
    let sv = std::fs::read_to_string(dir.join("out/rtl/M.sv"));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.status.success(), "{tag}: {}", text(&out));
    sv.expect("M.sv")
        .lines()
        .filter(|l| !l.starts_with("// Source:"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Kök const'un adı bir struct alanının düz adıyla aynı (`g_x`, `g.x`):
/// tipteki ad her konumda const'tur (name-resolution.md §2). Const'a
/// başka bir ad verilince donanım değişmez.
#[test]
fn a_root_constant_in_a_type_is_not_the_field() {
    let cases = [
        (
            "generic",
            "let f = SyncFifo<uint<NAME>, 4> { clk, wr_en: c, wr_data: a as uint<NAME>, rd_en: c }\n\
             z = f.rd_data as u8",
        ),
        (
            "then",
            "comb { z = 0\n if c { let t : uint<NAME> = 5\n z = t as u8 } }",
        ),
        (
            "else",
            "comb { if c { z = 0 } else { let t : uint<NAME> = 5\n z = t as u8 } }",
        ),
        (
            "else-if",
            "comb { z = 0\n if c { z = 1 } else if a == 3 { let t : uint<NAME> = 5\n z = t as u8 } }",
        ),
        (
            "arm",
            "comb { match a { 0 => { let t : uint<NAME> = 5\n z = t as u8 }, _ => { z = 0 }, } }",
        ),
        (
            "for",
            "comb { z = 0\n for i in 0..2 { let t : uint<NAME> = 5\n z = t as u8 } }",
        ),
    ];
    for (tag, body) in cases {
        let src = format!(
            "struct S {{ x : u8 }}\nconst NAME : u32 = 4\nmodule M {{\n in clk : clock\n \
             in a : u8\n in c : bool\n out y : u8\n out z : u8\n wire g : S\n \
             g = S {{ x: a }}\n y = g.x\n {body}\n}}\n"
        );
        let flat = module_sv(tag, &src.replace("NAME", "g_x"));
        let fresh = module_sv(tag, &src.replace("NAME", "zq"));
        assert_eq!(flat, fresh, "{tag}");
    }
}

/// Desteklenmeyen konumdaki bütün struct E0003 alır; SV'ye bildirilmemiş
/// bir ad yazılmaz. Aynı adlı yerelin kendi alanları etkilenmez.
#[test]
fn a_whole_struct_in_an_unsupported_position_is_reported() {
    let src = "struct S { x : u8 }\nmodule M {\n in p : S\n in q : S\n in i : uint<1>\n \
               out y : u8\n out z : u8\n y = [p, q][i].x\n \
               comb { let q : S = S { x: 3 }\n z = q.x }\n}\n";
    let dir = temp_dir("whole");
    std::fs::write(dir.join("case.volt"), src).expect("yaz");
    let out = volt(
        &dir,
        &["--lang", "en", "check", "--format", "json", "case.volt"],
    );
    let _ = std::fs::remove_dir_all(&dir);
    let env: Value = serde_json::from_slice(&out.stdout).expect("json");
    let hits = env["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| {
            d["code"] == "E0003"
                && d["message"]
                    .as_str()
                    .is_some_and(|m| m.contains("a whole struct 'S' value"))
        })
        .count();
    assert_eq!(hits, 2, "{env}");
}

// ═══ İkinci bildirim (E1003, #155) ══════════════════════════════════════

/// (birincil satır, önceki bildirimin satırı, ileti); yalnız E1003.
fn duplicates(tag: &str, src: &str) -> Vec<(u64, u64, String)> {
    let dir = temp_dir(tag);
    std::fs::write(dir.join("case.volt"), src).expect("yaz");
    let out = volt(
        &dir,
        &["--lang", "en", "check", "--format", "json", "case.volt"],
    );
    let _ = std::fs::remove_dir_all(&dir);
    let env: Value = serde_json::from_slice(&out.stdout).expect("json");
    let line = |d: &Value, primary: bool| {
        d["spans"]
            .as_array()
            .and_then(|s| s.iter().find(|s| s["primary"] == primary))
            .and_then(|s| s["start"]["line"].as_u64())
            .unwrap_or(0)
    };
    let mut rows: Vec<(u64, u64, String)> = env["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["severity"] == "error")
        .map(|d| {
            assert_eq!(d["code"], "E1003", "{env}");
            (
                line(d, true),
                line(d, false),
                d["message"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

fn line_of(src: &str, part: &str) -> u64 {
    let i = src.lines().position(|l| l.contains(part));
    i.unwrap_or_else(|| panic!("satır yok: {part}")) as u64 + 1
}

/// `//~^ ERROR` satırının üstündeki her bildirim tam bir E1003 alır,
/// ötekiler almaz.
fn assert_marked(tag: &str, src: &str) {
    let want: Vec<(u64, String)> = src
        .lines()
        .enumerate()
        .filter_map(|(i, l)| Some((i as u64, l.strip_prefix("//~^ ERROR ")?.to_string())))
        .collect();
    let got: Vec<(u64, String)> = duplicates(tag, src)
        .into_iter()
        .map(|(line, _, m)| (line, m))
        .collect();
    assert!(!want.is_empty());
    assert_eq!(got, want, "{tag}");
}

#[test]
fn ui_fail_1552_a_bundle_port_name_declared_twice() {
    assert_marked("1552", &ui("fail/1552_bundle_port_name_taken.volt"));
}

#[test]
fn ui_fail_1553_the_register_handle_name_declared() {
    assert_marked("1553", &ui("fail/1553_mmio_handle_name_taken.volt"));
}

/// İkincil etiket önceki bildirimdir: bundle portu önce de yazılsa sonra da.
#[test]
fn the_previous_definition_is_the_earlier_one() {
    let src = "struct port Req { out addr : u8 }\n\
               module M {\n\
               in aw : Req // port\n\
               out y : u8\n\
               wire aw : u8 // tel\n\
               aw = 3\n\
               y = aw\n\
               }\n\
               module N {\n\
               in aw : u8 // düz\n\
               in aw : Req // demet\n\
               out y : u8\n\
               y = aw\n\
               }\n";
    let message = "'aw' is already defined in this scope".to_string();
    assert_eq!(
        duplicates("previous", src),
        vec![
            (
                line_of(src, "// tel"),
                line_of(src, "// port"),
                message.clone()
            ),
            (line_of(src, "// demet"), line_of(src, "// düz"), message),
        ]
    );
}

/// Bundle portunu içeren çifti ayrıştırıcı raporlar; iki düz bildirimin
/// çifti ad çözümlemenindir, ikisi aynı satırı iki kez raporlamaz. Adı
/// değişen ikinci bildirimden sonra üçüncü raporlanır.
#[test]
fn a_declaration_is_reported_once() {
    let src = "struct port Req { out addr : u8 }\n\
               module M {\n\
               in aw : Req\n\
               out y : u8\n\
               let aw : u8 = 3 // iki\n\
               let aw : u8 = 4 // üç\n\
               y = aw\n\
               }\n";
    let lines = |src: &str| -> Vec<u64> { duplicates("third", src).iter().map(|d| d.0).collect() };
    assert_eq!(lines(src), vec![line_of(src, "// iki")]);
    let renamed = src.replace("let aw : u8 = 3", "let b : u8 = 3");
    assert_eq!(lines(&renamed), vec![line_of(src, "// üç")]);
}

/// Generic modülün iki örneklemesi kaynak satırı başına tek E1003 verir.
#[test]
fn a_generic_module_is_reported_once_per_line() {
    let src = "struct port Req { out addr : u8 }\n\
               module G<const N: u32> {\n\
               in aw : Req\n\
               in s : uint<N>\n\
               out y : uint<N>\n\
               wire aw : u8 // tel\n\
               aw = 3\n\
               y = s\n\
               }\n\
               module Top {\n\
               in s : u8\n\
               in t : u16\n\
               out y : u8\n\
               out z : u16\n\
               let a = G<8> { s }\n\
               let b = G<16> { s: t }\n\
               y = a.y\n\
               z = b.y\n\
               }\n";
    let lines: Vec<u64> = duplicates("generic", src).iter().map(|d| d.0).collect();
    assert_eq!(lines, vec![line_of(src, "// tel")]);
}

/// Blok yereli ayrı bir kapsamdadır (§2): portun adını gölgeler (W1002),
/// ikinci bildirim değildir. `@mmio` olmayan modülde `regs` sıradan bir
/// addır; farklı modüllerin aynı adlı portları karşılaşmaz.
#[test]
fn a_name_in_another_scope_is_not_a_second_declaration() {
    let src = "struct port Req { out addr : u8 }\n\
               module A {\n in aw : Req\n in s : u8\n out y : u8\n out z : u8\n\
               wire regs : u8\n regs = s\n z = regs\n\
               comb { let aw : u8 = s\n y = aw }\n}\n\
               module B {\n in aw : u8\n out y : u8\n y = aw\n}\n";
    assert_eq!(duplicates("scope", src), vec![]);
    assert_eq!(
        duplicates("bus", &ui("pass/1551_mmio_bus_names_stay_free.volt")),
        vec![]
    );
}
