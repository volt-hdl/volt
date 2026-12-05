//! Üreticinin katlayamadığı sabitin tanı metni (#422, ADR-0167).
//!
//! Tip denetimi `as`, `~` ve `clog2` içeren sabiti hesaplar; SystemVerilog
//! üreticisi sabitleri kendi değerlendiricisiyle katlar ve onları henüz
//! bilmez. Kabul edilen girdi aynı kalır (E2005 ve E0003); metin nedeni
//! söyler: ileti ne oldu, reason notu neden, help değeri yazmayı (#498'in
//! enum E0003'ünün kalıbı, ADR-0125). Önce E2005 "cannot be determined at
//! compile time" ve "N must be a constant expression" diyordu; sabit
//! sabitti.

use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-unfold-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    dir
}

/// Bir tanı: kod, satır, ileti, reason notu, help.
#[derive(Debug, PartialEq, Eq)]
struct Diag {
    code: String,
    line: u64,
    message: String,
    reason: String,
    help: String,
}

/// `volt check --format json` (`lang` dilinde): çıkış kodu ve tanılar.
fn check(tag: &str, lang: &str, src: &str) -> (Option<i32>, Vec<Diag>) {
    let dir = temp_dir(tag);
    let file = dir.join("m.volt");
    std::fs::write(&file, src).expect("yazılmalı");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .current_dir(&dir)
        .args(["--lang", lang, "check", "--format", "json", "m.volt"])
        .output()
        .expect("volt çalışmalı");
    let _ = std::fs::remove_dir_all(&dir);
    let env: Value = serde_json::from_slice(&out.stdout).expect("json");
    let diags = env["diagnostics"]
        .as_array()
        .expect("tanılar")
        .iter()
        .map(|d| Diag {
            code: d["code"].as_str().unwrap_or_default().to_string(),
            line: d["spans"][0]["start"]["line"].as_u64().unwrap_or_default(),
            message: d["message"].as_str().unwrap_or_default().to_string(),
            reason: d["notes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|n| n["kind"] == "reason")
                .map(|n| n["text"].as_str().unwrap_or_default().to_string())
                .collect::<Vec<_>>()
                .join("|"),
            help: d["help"].as_str().unwrap_or_default().to_string(),
        })
        .collect();
    (out.status.code(), diags)
}

fn diag(code: &str, line: u64, message: &str, reason: &str, help: &str) -> Diag {
    Diag {
        code: code.to_string(),
        line,
        message: message.to_string(),
        reason: reason.to_string(),
        help: help.to_string(),
    }
}

/// Yalnız E2005 ve E0003 (W2010 gibi uyarılar bu testin konusu değil).
fn errors(diags: Vec<Diag>) -> Vec<Diag> {
    diags
        .into_iter()
        .filter(|d| d.code.starts_with('E'))
        .collect()
}

const WIDTH: &str = "the SystemVerilog emitter cannot fold the width of bits<N> yet";
const LENGTH: &str = "the SystemVerilog emitter cannot fold the length of [T; N] yet";

fn reason(what: &str, target: &str) -> String {
    format!(
        "the type checker computes this value, but the SystemVerilog emitter folds constants on its own and cannot fold {what} yet; without the value it cannot write {target} into the SystemVerilog"
    )
}

fn module_of_width(decl: &str) -> String {
    format!("{decl}\nmodule M {{\n    in  a : bits<W>\n    out y : bits<W>\n    y = a\n}}\n")
}

#[test]
fn a_width_constant_with_clog2_names_the_call_and_the_constant() {
    let (code, diags) = check(
        "w-clog2",
        "en",
        &module_of_width("const W : u32 = clog2(16)"),
    );
    assert_eq!(code, Some(1));
    let help =
        "write the value of 'W' as an integer literal in its declaration (see volt explain E2005)";
    let why = reason("a call to 'clog2'", "the width");
    assert_eq!(
        diags,
        vec![
            diag("E2005", 3, WIDTH, &why, help),
            diag("E2005", 4, WIDTH, &why, help),
        ]
    );
}

#[test]
fn a_width_constant_with_bit_not_names_the_operator() {
    let (code, diags) = check("w-not", "en", &module_of_width("const W : u32 = ~0 & 15"));
    assert_eq!(code, Some(1));
    let help =
        "write the value of 'W' as an integer literal in its declaration (see volt explain E2005)";
    let why = reason("'~'", "the width");
    assert_eq!(
        diags,
        vec![
            diag("E2005", 3, WIDTH, &why, help),
            diag("E2005", 4, WIDTH, &why, help),
        ]
    );
}

#[test]
fn a_cast_written_in_the_width_itself_asks_for_the_width() {
    let src = "module M {\n    in  a : bits<8 as u32>\n    out y : bits<8 as u32>\n    y = a\n}\n";
    let (code, diags) = check("w-direct", "en", src);
    assert_eq!(code, Some(1));
    let help = "write the width N of bits<N> as an integer literal (see volt explain E2005)";
    let why = reason("'as'", "the width");
    assert_eq!(
        diags,
        vec![
            diag("E2005", 2, WIDTH, &why, help),
            diag("E2005", 3, WIDTH, &why, help),
        ]
    );
}

const ARRAY: &str = "module M {\n    in  clk : clock\n    in  d : u8\n    out y : u8\n    reg r : [u8; LEN] = [0u8; 4]\n    on clk { r[0] <= d }\n    y = r[0]\n}\n";

#[test]
fn an_array_length_constant_with_clog2_names_the_call_and_the_constant() {
    let src = format!("const N : u32 = clog2(16)\n{}", ARRAY.replace("LEN", "N"));
    let (code, diags) = check("a-clog2", "en", &src);
    assert_eq!(code, Some(1));
    assert_eq!(
        diags,
        vec![diag(
            "E2005",
            6,
            LENGTH,
            &reason("a call to 'clog2'", "the length"),
            "write the value of 'N' as an integer literal in its declaration (see volt explain E2005)",
        )]
    );
}

#[test]
fn a_cast_written_in_the_length_itself_asks_for_the_length() {
    let (code, diags) = check("a-direct", "en", &ARRAY.replace("LEN", "4 as u32"));
    assert_eq!(code, Some(1));
    assert_eq!(
        diags,
        vec![diag(
            "E2005",
            5,
            LENGTH,
            &reason("'as'", "the length"),
            "write the length N of [T; N] as an integer literal (see volt explain E2005)",
        )]
    );
}

const INDEX: &str = "module M {\n    in  x : bits<8>\n    out y : bool\n    y = x[USE]\n}\n";

#[test]
fn a_constant_with_as_keeps_its_e0003_message_and_gives_the_reason() {
    let src = format!("const K : u32 = 5 as u2\n{}", INDEX.replace("USE", "K"));
    let (code, diags) = check("c-as", "en", &src);
    assert_eq!(code, Some(1));
    assert_eq!(
        errors(diags),
        vec![diag(
            "E0003",
            5,
            "not supported yet: constant 'K' whose value the SystemVerilog emitter cannot fold",
            &reason("'as'", "'K'"),
            "write the value of 'K' as an integer literal in its declaration (see volt explain E0003)",
        )]
    );
}

#[test]
fn the_help_names_the_constant_in_the_chain_that_holds_the_operator() {
    // `L` kullanılıyor, `~` `J`'de: reason `L`'yi yazamadığını, help `J`'nin
    // değerini yazmayı söyler.
    let src = format!(
        "const K : u8 = 5\nconst J : u32 = ~K & 7\nconst L : u32 = J + 1\n{}",
        INDEX.replace("USE", "L")
    );
    let (code, diags) = check("c-chain", "en", &src);
    assert_eq!(code, Some(1));
    assert_eq!(
        diags,
        vec![diag(
            "E0003",
            7,
            "not supported yet: constant 'L' whose value the SystemVerilog emitter cannot fold",
            &reason("'~'", "'L'"),
            "write the value of 'J' as an integer literal in its declaration (see volt explain E0003)",
        )]
    );
}

/// `C0 = 5 as u8`, `Ci = C(i-1)`, `x[Cn]`.
fn chain(n: u32) -> String {
    let mut src = String::from("const C0 : u32 = 5 as u8\n");
    for i in 1..=n {
        src.push_str(&format!("const C{i} : u32 = C{}\n", i - 1));
    }
    src + &INDEX.replace("USE", &format!("C{n}"))
}

#[test]
fn the_search_follows_constants_as_deep_as_the_emitters_evaluator() {
    // Ortak değerlendiricinin sınırı (`MAX_CONST_DEPTH` = 64): kök 0.
    // düzey. `x[C64]`'te `as` 64. düzeyde, bulunur; `x[C65]`'te 65. düzeyde,
    // aranmaz ve E0003 genel metnini alır.
    let (_, diags) = check("d64", "en", &chain(64));
    let found = errors(diags);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].reason, reason("'as'", "'C64'"));
    assert_eq!(
        found[0].help,
        "write the value of 'C0' as an integer literal in its declaration (see volt explain E0003)"
    );
    let (_, diags) = check("d65", "en", &chain(65));
    let found = errors(diags);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].reason, "");
    assert_eq!(
        found[0].help,
        "this is valid Volt but has no SystemVerilog mapping yet; express it with supported constructs (see volt explain E0003)"
    );
}

#[test]
fn the_text_is_in_turkish_too() {
    let (_, diags) = check("tr-w", "tr", &module_of_width("const W : u32 = clog2(16)"));
    assert_eq!(diags.len(), 2, "{diags:?}");
    assert_eq!(
        diags[0],
        diag(
            "E2005",
            3,
            "SystemVerilog üreticisi bits<N> genişliğini henüz katlayamıyor",
            "tip denetimi bu değeri hesaplıyor, ama SystemVerilog üreticisi sabitleri kendisi katlar ve 'clog2' çağrısı içeren bir sabiti henüz katlayamaz; değer olmadan genişliği SystemVerilog'a yazamaz",
            "'W' sabitinin değerini bildiriminde tamsayı literali olarak yazın (bkz. volt explain E2005)",
        )
    );
    let src = format!("const K : u32 = 5 as u2\n{}", INDEX.replace("USE", "K"));
    let (_, diags) = check("tr-c", "tr", &src);
    assert_eq!(
        errors(diags),
        vec![diag(
            "E0003",
            5,
            "henüz desteklenmiyor: değeri SystemVerilog üreticisinin katlayamadığı 'K' sabiti",
            "tip denetimi bu değeri hesaplıyor, ama SystemVerilog üreticisi sabitleri kendisi katlar ve 'as' içeren bir sabiti henüz katlayamaz; değer olmadan 'K' sabitini SystemVerilog'a yazamaz",
            "'K' sabitinin değerini bildiriminde tamsayı literali olarak yazın (bkz. volt explain E0003)",
        )]
    );
    let src = format!("const N : u32 = clog2(16)\n{}", ARRAY.replace("LEN", "N"));
    let (_, diags) = check("tr-a", "tr", &src);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(
        diags[0].message,
        "SystemVerilog üreticisi [T; N] uzunluğunu henüz katlayamıyor"
    );
    assert!(diags[0]
        .reason
        .ends_with("değer olmadan uzunluğu SystemVerilog'a yazamaz"));
    let (_, diags) = check("tr-direct", "tr", &ARRAY.replace("LEN", "4 as u32"));
    assert_eq!(
        diags[0].help,
        "[T; N]'deki N uzunluğunu tamsayı literali olarak yazın (bkz. volt explain E2005)"
    );
}

#[test]
fn the_help_applied_compiles_clean() {
    // ADR-0125 §4: help'in dediği yapılınca (değer tamsayı literali; hesap
    // elle: clog2(16) = 4, ~0 & 15 = 15, 5 as u2 = 1, ~5 (u8) & 7 = 250 & 7
    // = 2) tanı gider, yenisi çıkmaz.
    let cases = [
        module_of_width("const W : u32 = 4"),
        module_of_width("const W : u32 = 15"),
        "module M {\n    in  a : bits<8>\n    out y : bits<8>\n    y = a\n}\n".to_string(),
        format!("const N : u32 = 4\n{}", ARRAY.replace("LEN", "N")),
        ARRAY.replace("LEN", "4"),
        format!("const K : u32 = 1\n{}", INDEX.replace("USE", "K")),
        format!(
            "const K : u8 = 5\nconst J : u32 = 2\nconst L : u32 = J + 1\n{}",
            INDEX.replace("USE", "L")
        ),
    ];
    for (i, src) in cases.iter().enumerate() {
        let (code, diags) = check(&format!("help-{i}"), "en", src);
        assert_eq!((code, diags), (Some(0), Vec::new()), "{src}");
    }
}

#[test]
fn volt_explain_e2005_tells_this_case_in_both_languages() {
    // Help `volt explain E2005`'e gönderir; açıklama bu durumu anlatmalı.
    let explain = |lang: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_volt"))
            .args(["--lang", lang, "explain", "E2005"])
            .output()
            .expect("volt çalışmalı");
        // Satır kaydırması tek boşluğa iner.
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let en = explain("en");
    assert!(
        en.contains("the SystemVerilog emitter cannot fold it yet: the diagnostic says which operation and which constant"),
        "{en}"
    );
    let tr = explain("tr");
    assert!(
        tr.contains("SystemVerilog üreticisi onu henüz katlayamaz: tanı hangi işlemi ve hangi sabiti söyler"),
        "{tr}"
    );
}
