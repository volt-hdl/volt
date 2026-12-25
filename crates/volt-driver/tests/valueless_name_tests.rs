//! Değeri olmayan ad değer yerinde (#778), `volt` ikilisiyle: tek E2003,
//! SV yazılmaz; içe aktarılan ad kullanıcının yazdığı adla gösterilir;
//! açılan `for` ve generic örnekler aynı yeri bir kez bildirir. Tanım
//! türlerinin hepsi `tests/ui/fail/778*`'dedir (`parity_tests` aynı
//! dosyalarda dil sunucusunun tanısını `volt check` ile karşılaştırır).

use std::path::{Path, PathBuf};
use std::process::Command;

const LIB: &str = "\
pub enum St : bits<2> { Idle = 0, Run = 1 }
pub struct Pt { a : u8, b : u8 }
pub type Word = u8
pub fn inc(a: u8) -> u8 { (a + 1) as u8 }
pub domain Fast { clock = posedge, reset = sync active_high }
pub module Sub { in a : u8 out b : u8 b = a }
pub extern module Ext { in a : u8 out b : u8 }
";

fn work_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-valueless-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    dir
}

/// `volt build` çıkış kodu ve hataların (kod, ileti, yardım) listesi.
fn build(dir: &Path, lang: &str, main: &str) -> (Option<i32>, Vec<(String, String, String)>) {
    std::fs::write(dir.join("lib.volt"), LIB).expect("lib");
    std::fs::write(dir.join("main.volt"), main).expect("main");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_volt"))
            .args(["--lang", lang])
            .args(args)
            .current_dir(dir)
            .output()
            .expect("volt çalışmalı")
    };
    let code = run(&["build", "main.volt", "--target-dir", "out"])
        .status
        .code();
    let out = run(&["check", "main.volt", "--format", "json"]);
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let errors = json["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .filter(|d| d["severity"] == "error")
        .map(|d| (text(&d["code"]), text(&d["message"]), text(&d["help"])))
        .collect();
    (code, errors)
}

fn has_output(dir: &Path) -> bool {
    dir.join("out/rtl")
        .read_dir()
        .is_ok_and(|mut d| d.next().is_some())
}

/// İçe aktarılan ad: gerçek adıyla ve takma adıyla. İleti ve yardım
/// kullanıcının yazdığı adı taşır.
#[test]
fn an_imported_name_is_reported_as_it_is_written() {
    let cases = [
        ("St", "an enum", "'@::Idle'"),
        ("Pt", "a struct", "'@ { a: ..., b: ... }'"),
        ("Word", "a type", "type '@'"),
        ("inc", "a function", "'@(a)'"),
        ("Fast", "a clock domain", "'in d : u8 @@'"),
        ("Sub", "a module", "'let u = @ { ... }', then 'u.b'"),
        ("Ext", "an extern module", "'let u = @ { ... }', then 'u.b'"),
    ];
    for (name, what, help) in cases {
        for (import, written) in [("", name), (" as Other", "Other")] {
            let dir = work_dir(&format!("import-{name}-{}", import.len()));
            let main = format!(
                "use lib::{name}{import}\nmodule M {{\n    out z : u8\n    z = {written}\n}}\n"
            );
            let (code, errors) = build(&dir, "en", &main);
            assert_eq!(code, Some(1), "{main}");
            assert!(!has_output(&dir), "{main}");
            assert_eq!(errors.len(), 1, "{main}\n{errors:?}");
            let (code, message, shown_help) = &errors[0];
            assert_eq!(code, "E2003", "{main}");
            assert_eq!(message, &format!("'{written}' is {what}, not a value"));
            let expected = if name == "Fast" {
                format!("'in d : u8 @{written}'")
            } else {
                help.replace('@', written)
            };
            assert!(shown_help.contains(&expected), "{shown_help}\n{expected}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

/// #778'in kendisi: ad üretilen bir ada eşit. 0.1.25 çıkış kodu 0 ile
/// `assign z = X_A;` yazıyordu.
#[test]
fn an_enum_name_equal_to_a_generated_name_writes_no_systemverilog() {
    let dir = work_dir("generated");
    let main = "enum X { A = 5, B = 6 }\nenum X_A { P, Q }\nmodule M {\n    in  x : X\n    \
                out k : bool\n    out z : u3\n    k = x == X::A\n    z = X_A\n}\n";
    let (code, errors) = build(&dir, "tr", main);
    assert_eq!(code, Some(1));
    assert!(!has_output(&dir));
    assert_eq!(
        errors,
        [(
            "E2003".to_string(),
            "'X_A' bir enum, değer değil".to_string(),
            "varyantlarından birini yazın, ör. 'X_A::P'".to_string()
        )]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Modül düzeyi `for`'un kopyaları ve generic örnekler kaynağın aynı
/// yerini gösterir: bir tanı.
#[test]
fn unrolled_and_generic_copies_report_the_place_once() {
    let dir = work_dir("copies");
    let main = "enum E { A, B }\nmodule G<const W: u32> {\n    in  a : uint<W>\n    \
                out z : uint<W>\n    z = a ^ E\n}\nmodule M {\n    in  a : u8\n    in  b : u4\n    \
                out y : u8\n    out n : u4\n    out p : [u8; 4]\n    let g = G<8> { a: a }\n    \
                let h = G<4> { a: b }\n    y = g.z\n    n = h.z\n    \
                for i in 0..4 {\n        p[i] = E\n    }\n}\n";
    let (code, errors) = build(&dir, "en", main);
    assert_eq!(code, Some(1));
    let messages: Vec<&str> = errors.iter().map(|e| e.1.as_str()).collect();
    assert_eq!(messages, ["'E' is an enum, not a value"; 2], "{errors:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
