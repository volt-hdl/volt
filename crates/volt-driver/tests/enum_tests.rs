//! Enum desteği uçtan uca (ADR-0074): ui/fail tanılarının kodu ve satırı
//! (tip denetimi, SV üretimi ve parser katmanları birlikte), üretilen SV
//! biçimi (`localparam`, `case`/`default`, kod dönüşümü) ve otomatik
//! kontratlar.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn volt(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_volt"))
        .args(["--lang", "en"])
        .args(args)
        .output()
        .expect("volt çalışmalı")
}

fn check_json(file: &Path) -> Value {
    let out = volt(&["check", "--format", "json", file.to_str().unwrap()]);
    serde_json::from_slice(&out.stdout).expect("json")
}

/// `//~ KOD` + `//~^ ERROR` satırı: kod, anotasyonun üstündeki satırda
/// (1 tabanlı) raporlanmalı — `volt check`, bütün katmanlar.
fn assert_ui_fail(name: &str) {
    let file = root().join("tests/ui/fail").join(name);
    let src = std::fs::read_to_string(&file).expect("okunmalı");
    let code = src
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("//~ "))
        .expect("ilk satır //~ KOD")
        .trim()
        .to_string();
    let line = src
        .lines()
        .position(|l| l.trim_start().starts_with("//~^ ERROR"))
        .expect("//~^ ERROR satırı") as u64; // üst satır (1 tabanlı)
    let env = check_json(&file);
    let found: Vec<u64> = env["diagnostics"]
        .as_array()
        .expect("tanılar")
        .iter()
        .filter(|d| d["code"] == code.as_str())
        .filter_map(|d| d["spans"][0]["start"]["line"].as_u64())
        .collect();
    assert!(
        found.contains(&line),
        "{name}: {code} satır {line} bekleniyor, bulunan {found:?}\n{env:#}"
    );
}

#[test]
fn ui_fail_85_enum_match_missing_variant_e0014() {
    assert_ui_fail("85_enum_match_missing_variant.volt");
}

#[test]
fn ui_fail_86_enum_mixed_values_e2030() {
    assert_ui_fail("86_enum_mixed_values.volt");
}

#[test]
fn ui_fail_87_enum_ordering_e2003() {
    assert_ui_fail("87_enum_ordering.volt");
}

#[test]
fn ui_fail_88_uint_to_enum_cast_e2009() {
    assert_ui_fail("88_uint_to_enum_cast.volt");
}

#[test]
fn ui_fail_89_enum_unreachable_arm_w2014() {
    assert_ui_fail("89_enum_unreachable_arm.volt");
}

#[test]
fn ui_fail_97_numeric_unreachable_arm_w2014() {
    assert_ui_fail("97_numeric_unreachable_arm.volt");
}

#[test]
fn ui_fail_90_enum_payload_signal_e0003() {
    assert_ui_fail("90_enum_payload_signal.volt");
}

#[test]
fn ui_fail_91_enum_value_too_wide_e2010() {
    assert_ui_fail("91_enum_value_too_wide.volt");
}

#[test]
fn ui_fail_92_enum_sv_name_clash_e1003() {
    assert_ui_fail("92_enum_sv_name_clash.volt");
}

// ═══ SV üretimi ═══════════════════════════════════════════════════════

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-enum-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    dir
}

/// Kaynağı derler; (modül adı → SV) listesi.
fn build(tag: &str, src: &str, emit: Option<&str>) -> Vec<(String, String)> {
    let dir = temp_dir(tag);
    let file = dir.join(format!("{tag}.volt"));
    std::fs::write(&file, src).expect("yazılmalı");
    let target = dir.join("out");
    let mut args = vec!["build", "--target-dir", target.to_str().unwrap()];
    if let Some(e) = emit {
        args.push(e);
    }
    args.push(file.to_str().unwrap());
    let out = volt(&args);
    assert!(
        out.status.success(),
        "build başarısız:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let mut files = Vec::new();
    for sub in ["rtl", "formal"] {
        let Ok(rd) = std::fs::read_dir(target.join(sub)) else {
            continue;
        };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            files.push((name, std::fs::read_to_string(e.path()).unwrap()));
        }
    }
    files.sort();
    files
}

fn sv_of<'a>(files: &'a [(String, String)], name: &str) -> &'a str {
    &files
        .iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| {
            panic!(
                "{name} yok: {:?}",
                files.iter().map(|f| &f.0).collect::<Vec<_>>()
            )
        })
        .1
}

const FSM: &str = "enum State { Idle, Run, Done }
enum Op : u4 { Add = 0, Sub = 1, Jal = 8 }

module Fsm {
    in  clk  : clock
    in  go   : bool
    out st   : State
    out code : u8

    reg s  : State = State::Idle
    reg op : Op    = Op::Add

    on clk {
        match s {
            State::Idle => { if go { s <= State::Run } }
            State::Run => { s <= State::Done  op <= Op::Jal }
            State::Done => { s <= State::Idle }
        }
    }

    st   = s
    code = op as u8
}

module Top {
    in  clk  : clock
    in  go   : bool
    out done : bool

    let f = Fsm { clk: clk, go: go }
    done = f.st == State::Done
}
";

#[test]
fn enum_signals_lower_to_logic_with_used_localparams() {
    let files = build("fsm", FSM, None);
    let fsm = sv_of(&files, "Fsm.sv");
    assert!(
        fsm.contains("    // enum State : Idle = 0, Run = 1, Done = 2\n"),
        "{fsm}"
    );
    assert!(
        fsm.contains("    localparam logic [1:0] State_Idle = 2'd0;"),
        "{fsm}"
    );
    assert!(
        fsm.contains("    localparam logic [1:0] State_Done = 2'd2;"),
        "{fsm}"
    );
    assert!(
        fsm.contains("    // enum Op : Add = 0, Sub = 1, Jal = 8\n"),
        "{fsm}"
    );
    assert!(
        fsm.contains("    localparam logic [3:0] Op_Jal = 4'd8;"),
        "{fsm}"
    );
    // Kullanılmayan varyant bildirilmez (Verilator UNUSEDPARAM).
    assert!(!fsm.contains("Op_Sub ="), "{fsm}");
    assert!(fsm.contains("output logic [1:0] st,  // State"), "{fsm}");
    assert!(fsm.contains("    logic [1:0] s;  // State"), "{fsm}");
    assert!(fsm.contains("    logic [3:0] op;  // Op"), "{fsm}");
}

#[test]
fn exhaustive_enum_match_makes_the_last_arm_default() {
    let files = build("case", FSM, None);
    let fsm = sv_of(&files, "Fsm.sv");
    assert!(fsm.contains("State_Idle: begin"), "{fsm}");
    assert!(fsm.contains("State_Run: begin"), "{fsm}");
    assert!(
        fsm.contains("default: begin // State_Done (and invalid codes)"),
        "{fsm}"
    );
    assert!(!fsm.contains("State_Done: begin"), "{fsm}");
}

#[test]
fn enum_to_uint_cast_zero_extends_with_a_size_cast() {
    let files = build("cast", FSM, None);
    let fsm = sv_of(&files, "Fsm.sv");
    assert!(fsm.contains("assign code = 8'(op);"), "{fsm}");
}

#[test]
fn every_module_file_declares_its_own_localparams() {
    let files = build("ports", FSM, None);
    let top = sv_of(&files, "Top.sv");
    assert!(
        top.contains("localparam logic [1:0] State_Done = 2'd2;"),
        "{top}"
    );
    assert!(!top.contains("State_Idle"), "{top}");
    assert!(top.contains("assign done = f_st == State_Done;"), "{top}");
}

#[test]
fn separate_sva_file_carries_its_own_localparams() {
    let files = build("sva", FSM, Some("--emit=sva"));
    let sva = sv_of(&files, "fsm.sva");
    assert!(
        sva.contains("localparam logic [1:0] State_Idle = 2'd0;"),
        "{sva}"
    );
    assert!(
        sva.contains("state valid: s == State::Idle || s == State::Run || s == State::Done"),
        "{sva}"
    );
    assert!(
        sva.contains("s == State_Idle || s == State_Run || s == State_Done;"),
        "{sva}"
    );
}

#[test]
fn duplicate_arm_is_not_emitted() {
    let src = FSM.replace(
        "State::Done => { s <= State::Idle }",
        "State::Done => { s <= State::Idle }\n            State::Run => { s <= State::Idle }",
    );
    let files = build("dup", &src, None);
    let fsm = sv_of(&files, "Fsm.sv");
    assert_eq!(fsm.matches("State_Run: begin").count(), 1, "{fsm}");
}

/// ADR-0075: sayısal match'te erişilemez kol (W2014) enum'daki gibi
/// `case`'e yazılmaz; kısmen yeni değer taşıyan kol kalır. Kolun etiketi
/// yalnız yeni değeridir (`2'd0`): 1'i ilk kol alır (ADR-0075 §5), ikinci
/// `2'd1` etiketi Verilator CASEOVERLAP olurdu (#633; bu test önce
/// `2'd0, 2'd1: begin` bekliyordu).
#[test]
fn unreachable_numeric_arm_is_not_emitted() {
    let src = "module M {
    in  clk : clock
    in  x   : u2
    out y   : u8
    reg r : u8 = 0
    on clk {
        match x {
            1 => { r <= 1 }
            0x1 => { r <= 2 }
            0 | 1 => { r <= 3 }
            _ => { r <= 0 }
        }
    }
    y = r
}
";
    let files = build("numdup", src, None);
    let m = sv_of(&files, "M.sv");
    assert!(m.contains("2'd1: begin"), "{m}");
    assert!(!m.contains("r <= 8'd2;"), "{m}");
    assert!(m.contains("2'd0: begin"), "{m}");
    assert!(m.contains("r <= 8'd3;"), "{m}");
    assert_eq!(m.matches("2'd1").count(), 1, "{m}");
}

#[test]
fn enum_const_lowers_to_the_variant_localparam() {
    let src = "enum State { Idle, Run }
const START : State = State::Run
module M {
    in  clk : clock
    out y   : bool
    reg s : State = START
    on clk { s <= State::Idle }
    y = s == START
}
";
    let files = build("const", src, None);
    let m = sv_of(&files, "M.sv");
    assert!(m.contains("s <= State_Run;"), "{m}");
    assert!(m.contains("assign y = s == State_Run;"), "{m}");
}

#[test]
fn multibit_enum_through_sync_warns_w3003() {
    let src = "enum State { Idle, Run, Done }
domain Fast { clock = posedge }
domain Slow { clock = posedge }
module M {
    in  fclk : clock @Fast
    in  sclk : clock @Slow
    in  a : State @Fast
    out y : State @Slow
    y = sync(a, sclk)
}
";
    let dir = temp_dir("w3003");
    let file = dir.join("w.volt");
    std::fs::write(&file, src).unwrap();
    let env = check_json(&file);
    let codes: Vec<&str> = env["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|d| d["code"].as_str())
        .collect();
    assert!(codes.contains(&"W3003"), "{codes:?}");
    // İki varyantlı enum tek bittir: uyarı yok.
    std::fs::write(&file, src.replace("{ Idle, Run, Done }", "{ Idle, Run }")).unwrap();
    let env = check_json(&file);
    assert!(
        !env["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["code"] == "W3003"),
        "{env:#}"
    );
}

#[test]
fn untyped_let_of_enum_type_is_a_valid_match_scrutinee() {
    // Bulgu: tipsiz `let t = s` enum tipli olduğu hâlde sv-emit onu enum
    // saymıyor, yol desenlerine yanlış E0003 veriyordu.
    let src = "enum State { Idle, Run }
module M {
    in  clk : clock
    out y   : bool
    reg s : State = State::Idle
    reg r : bool = false
    let t = s
    on clk {
        match t {
            State::Idle => { r <= true }
            State::Run => { r <= false }
        }
        s <= State::Run
    }
    y = r
}
";
    let files = build("letscrut", src, None);
    let m = sv_of(&files, "M.sv");
    assert!(m.contains("State_Idle: begin"), "{m}");
    // İki varyant tek biti doldurur: geçersiz kod yok, yorum da demez.
    assert!(
        m.contains(
            "default: begin // State_Run
"
        ),
        "{m}"
    );
    assert!(!m.contains("invalid codes"), "{m}");
}

/// 1.2: `(and invalid codes)` yalnız hiçbir varyanta ait olmayan kod
/// varsa yazılır — 2^n varyantlı (yoğun) enum'da `default` yalnız son
/// kolun varyantlarıdır; açık değerli seyrek enum'da boş kodlar vardır.
#[test]
fn default_comment_mentions_invalid_codes_only_when_they_exist() {
    let src = |decl: &str, last: &str| {
        format!(
            "{decl}
module M {{
    in  clk : clock
    out y   : bool
    reg s : S = S::A
    on clk {{
        match s {{
            S::A => {{ s <= S::B }}
            S::{last} => {{ s <= S::A }}
        }}
    }}
    y = s == S::A
}}
"
        )
    };
    // Varsayılan kodlama, 4 varyant / 2 bit: yoğun.
    let dense = build(
        "dense4",
        &src("enum S { A, B, C, D }", "B | S::C | S::D"),
        None,
    );
    let m = sv_of(&dense, "M.sv");
    assert!(
        m.contains(
            "default: begin // S_B, S_C, S_D
"
        ),
        "{m}"
    );
    assert!(!m.contains("invalid codes"), "{m}");
    // Açık değerli, 2 bitte 2 varyant (kod 1 ve 3 boş): seyrek.
    let sparse = build("sparse", &src("enum S { A = 0, B = 2 }", "B"), None);
    let m = sv_of(&sparse, "M.sv");
    assert!(
        m.contains("default: begin // S_B (and invalid codes)"),
        "{m}"
    );
}

// ═══ Üreticinin katlayamadığı varyant değeri (#498) ═══════════════════
//
// Tip denetimi açık değeri hesaplıyor; SystemVerilog üreticisi sabitleri
// kendi değerlendiricisiyle katlar ve `as`, `clog2`, `~`'yi henüz
// katlayamaz. Önce: `volt check` ve `volt build` çıkış 0, port 1 bit,
// `E_A`/`E_B` bildirilmemiş. Doğrusu (ADR-0160 hataya kapalı, ADR-0083
// katlanamayan sabite E0003): enum'un bildiriminde, değerin üstünde, enum
// başına bir E0003.

/// `volt check --format json` (İngilizce): çıkış kodu ve tanılar (kod,
/// satır, ileti). Geçici dizin dönüşten önce silinir.
fn check_src(tag: &str, src: &str) -> (Option<i32>, Vec<(String, u64, String)>) {
    let dir = temp_dir(tag);
    let file = dir.join(format!("{tag}.volt"));
    std::fs::write(&file, src).expect("yazılmalı");
    let out = volt(&["check", "--format", "json", file.to_str().unwrap()]);
    let _ = std::fs::remove_dir_all(&dir);
    let env: Value = serde_json::from_slice(&out.stdout).expect("json");
    let diags = env["diagnostics"]
        .as_array()
        .expect("tanılar")
        .iter()
        .map(|d| {
            (
                d["code"].as_str().unwrap_or_default().to_string(),
                d["spans"][0]["start"]["line"].as_u64().unwrap_or_default(),
                d["message"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    (out.status.code(), diags)
}

const UNFOLDABLE: &str =
    "not supported yet: enum variant 'E::A' whose value the SystemVerilog emitter cannot fold";

#[test]
fn ui_fail_498_enum_value_emitter_cannot_fold_e0003() {
    // Her `//~^ ERROR <ileti>` satırının üstünde tam bir E0003 ve o ileti;
    // başka tanı yok (enum başına bir kez: her enum iki yerde kullanılıyor).
    let file = root().join("tests/ui/fail/498_enum_value_emitter_cannot_fold.volt");
    let src = std::fs::read_to_string(&file).expect("okunmalı");
    let expected: Vec<(u64, String)> = src
        .lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let text = l.trim_start().strip_prefix("//~^ ERROR ")?;
            Some((i as u64, text.trim().to_string()))
        })
        .collect();
    assert_eq!(expected.len(), 3, "üç biçim: as, clog2, ~");
    let env = check_json(&file);
    let found: Vec<(String, u64, String)> = env["diagnostics"]
        .as_array()
        .expect("tanılar")
        .iter()
        .map(|d| {
            (
                d["code"].as_str().unwrap_or_default().to_string(),
                d["spans"][0]["start"]["line"].as_u64().unwrap_or_default(),
                d["message"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    assert_eq!(found.len(), expected.len(), "{env:#}");
    for (line, text) in &expected {
        assert!(
            found
                .iter()
                .any(|(c, l, m)| c == "E0003" && l == line && m.ends_with(text.as_str())),
            "satır {line}: E0003 '{text}' bekleniyor\n{env:#}"
        );
    }
}

#[test]
fn enum_value_the_emitter_cannot_fold_is_e0003_once_wherever_the_enum_is_used() {
    // Enum 1. satırda; her kullanım yeri tek bir E0003 verir, yeri değerin
    // satırı, başka tanı yok (yanıltıcı E2005 ya da "path patterns" yok).
    // Taban tipli ve tabansız enum (tabansızda genişlik de değerlerden).
    const DECLS: [&str; 2] = [
        "enum E : u8 { A = 5 as u8, B = 9 }\n",
        "enum E { A = 5 as u8, B = 9 }\n",
    ];
    let cases = [
        (
            "port",
            "module M {\n    in  s : bool\n    out y : E\n    y = if s { E::A } else { E::B }\n}\n",
        ),
        (
            "reg",
            "module M {\n    in  clk : clock\n    in  s : bool\n    out y : u8\n    reg r : E = E::B\n    on clk { if s { r <= E::A } }\n    y = r as u8\n}\n",
        ),
        (
            "match",
            "module M {\n    in  e : E\n    out y : bool\n    y = match e { E::A => true, E::B => false }\n}\n",
        ),
        (
            "compare",
            "module M {\n    in  e : E\n    out y : bool\n    y = e == E::A\n}\n",
        ),
        (
            "variant_only",
            "module M {\n    in  s : bool\n    out y : u8\n    y = if s { E::A as u8 } else { 0 }\n}\n",
        ),
        (
            "enum_const",
            "const R : E = E::A\nmodule M {\n    out y : u8\n    y = R as u8\n}\n",
        ),
        (
            "two_modules",
            "module N {\n    in  e : E\n    out y : bool\n    y = e == E::B\n}\nmodule M {\n    in  s : bool\n    out y : E\n    y = if s { E::A } else { E::B }\n}\n",
        ),
    ];
    for (i, decl) in DECLS.iter().enumerate() {
        for (tag, body) in cases {
            let (code, diags) = check_src(&format!("fold-{tag}-{i}"), &format!("{decl}{body}"));
            assert_eq!(code, Some(1), "{tag} {decl}: {diags:?}");
            assert_eq!(
                diags,
                vec![("E0003".to_string(), 1, UNFOLDABLE.to_string())],
                "{tag} {decl}"
            );
        }
    }
}

#[test]
fn enum_value_the_emitter_cannot_fold_stops_volt_build() {
    // `volt build`: çıkış 1, SV yazılmaz.
    let dir = temp_dir("fold-build");
    let file = dir.join("m.volt");
    std::fs::write(
        &file,
        "enum E : u8 { A = clog2(32), B = 9 }\nmodule M {\n    in  s : bool\n    out y : E\n    y = if s { E::A } else { E::B }\n}\n",
    )
    .expect("yazılmalı");
    let target = dir.join("out");
    let out = volt(&[
        "build",
        "--target-dir",
        target.to_str().unwrap(),
        file.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let rtl = target.join("rtl").join("M.sv").exists();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("error[E0003]"), "{stderr}");
    assert!(!rtl, "SV yazılmamalı");
}

#[test]
fn enum_value_the_emitter_cannot_fold_has_reason_and_help_in_both_languages() {
    // ADR-0125: ne oldu (ileti), neden (reason notu), ne yapabilirsin (help).
    let dir = temp_dir("fold-text");
    let file = dir.join("m.volt");
    std::fs::write(
        &file,
        "enum E : u8 { A = 5 as u8, B = 9 }\nmodule M {\n    in  s : bool\n    out y : E\n    y = if s { E::A } else { E::B }\n}\n",
    )
    .expect("yazılmalı");
    let run = |lang: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_volt"))
            .args([
                "--lang",
                lang,
                "check",
                "--no-color",
                file.to_str().unwrap(),
            ])
            .output()
            .expect("volt çalışmalı");
        String::from_utf8_lossy(&out.stderr).into_owned()
    };
    let (en, tr) = (run("en"), run("tr"));
    let _ = std::fs::remove_dir_all(&dir);
    for needle in [
        "error[E0003]: not supported yet: enum variant 'E::A' whose value the SystemVerilog emitter cannot fold",
        "= reason: the type checker computes this value, but the SystemVerilog emitter folds constants on its own and cannot fold 'as', '~' or a function call such as 'clog2' yet",
        "= help: write the value as an integer literal, for example 'A = 5' (see volt explain E0003)",
    ] {
        assert!(en.contains(needle), "{needle}\n{en}");
    }
    for needle in [
        "error[E0003]: henüz desteklenmiyor: değerini SystemVerilog üreticisinin katlayamadığı 'E::A' enum varyantı",
        "= neden: tip denetimi bu değeri hesaplıyor, ama SystemVerilog üreticisi sabitleri kendisi katlar ve 'as', '~' ya da 'clog2' gibi bir fonksiyon çağrısını henüz katlayamaz",
        "= çözüm: değeri tamsayı literali olarak yazın, örneğin 'A = 5' (bkz. volt explain E0003)",
    ] {
        assert!(tr.contains(needle), "{needle}\n{tr}");
    }
}

#[test]
fn the_help_code_applied_to_the_unfoldable_value_compiles_clean() {
    // ADR-0125 §4: help'teki kod (`A = 5`) tetikleyiciye uygulanınca E0003
    // gider, yeni tanı çıkmaz.
    let before = "enum E : u8 { A = 5 as u8, B = 9 }\nmodule M {\n    in  s : bool\n    out y : E\n    y = if s { E::A } else { E::B }\n}\n";
    let (code, diags) = check_src("fold-help-before", before);
    assert_eq!((code, diags.len()), (Some(1), 1), "{diags:?}");
    let after = before.replace("A = 5 as u8", "A = 5");
    let (code, diags) = check_src("fold-help-after", &after);
    assert_eq!((code, diags), (Some(0), Vec::new()));
}

#[test]
fn enum_values_the_emitter_folds_stay_accepted() {
    // Ortak değerlendiricinin katladığı biçimler (literal, const adı,
    // aritmetik) değişmez: tanı yok, çıkış 0.
    for (tag, decl) in [
        ("lit", "enum E : u8 { A = 5, B = 9 }"),
        ("name", "const K : u8 = 5\nenum E : u8 { A = K, B = 9 }"),
        (
            "arith",
            "const K : u8 = 4\nenum E : u8 { A = K + 1, B = 9 }",
        ),
        (
            "nobase",
            "const K : u8 = 4\nenum E { A = K * 2 - 3, B = 9 }",
        ),
    ] {
        let src = format!(
            "{decl}\nmodule M {{\n    in  s : bool\n    out y : E\n    y = if s {{ E::A }} else {{ E::B }}\n}}\n"
        );
        let (code, diags) = check_src(&format!("fold-ok-{tag}"), &src);
        assert_eq!((code, diags), (Some(0), Vec::new()), "{tag}");
    }
}

#[test]
fn unused_enum_and_other_unsupported_enums_keep_their_outcome() {
    // Kullanılmayan enum SV'ye inmez: tanı yok (generic ve katlanamayan
    // `const` gibi, tanı kullanımdadır). Generic ve veri taşıyan enum kendi
    // E0003'ünü alır, yeni tanı eklenmez.
    let (code, diags) = check_src(
        "fold-unused",
        "enum E : u8 { A = 5 as u8, B = 9 }\nmodule M {\n    in  s : bool\n    out y : bool\n    y = s\n}\n",
    );
    assert_eq!((code, diags), (Some(0), Vec::new()));
    let (code, diags) = check_src(
        "fold-generic",
        "enum G<T> { A, B }\nmodule M {\n    out y : G<u8>\n    y = G::A\n}\n",
    );
    assert_eq!(code, Some(1));
    assert_eq!(
        diags,
        vec![(
            "E0003".to_string(),
            3,
            "not supported yet: generic enum 'G' as a signal type".to_string()
        )]
    );
    // Generic ve veri taşıyan enum'un varyantından cast bugünkü E2005'ini
    // korur (yeni tanının yerini almaz, sessiz geçmez).
    for (tag, decl, variant) in [
        ("fold-generic-cast", "enum G<T> { A, B }", "G::A"),
        (
            "fold-generic-value-cast",
            "enum G<T> { A = 5 as u8, B = 9 }",
            "G::A",
        ),
        ("fold-payload-cast", "enum P { A(u8), B }", "P::B"),
    ] {
        let (code, diags) = check_src(
            tag,
            &format!("{decl}\nmodule M {{\n    out y : u8\n    y = {variant} as u8\n}}\n"),
        );
        assert_eq!(code, Some(1), "{tag}");
        assert_eq!(
            diags,
            vec![(
                "E2005".to_string(),
                4,
                "cannot determine the width of the cast source".to_string()
            )],
            "{tag}"
        );
    }
    // Açık değeri katlanamayan generic enum da yalnız kendi E0003'ünü alır.
    let (code, diags) = check_src(
        "fold-generic-value",
        "enum G<T> { A = 5 as u8, B = 9 }\nmodule M {\n    out y : G<u8>\n    y = G::A\n}\n",
    );
    assert_eq!(code, Some(1));
    assert_eq!(
        diags,
        vec![(
            "E0003".to_string(),
            3,
            "not supported yet: generic enum 'G' as a signal type".to_string()
        )]
    );
    let (code, diags) = check_src(
        "fold-payload",
        "enum P { A(u8), B }\nmodule M {\n    in  _c : P\n    out y : bool\n    y = true\n}\n",
    );
    assert_eq!(code, Some(1));
    assert_eq!(
        diags,
        vec![(
            "E0003".to_string(),
            3,
            "not supported yet: enum 'P' with data-carrying variants ('P::A')".to_string()
        )]
    );
}
