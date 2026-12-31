//! Generic `const S : Trit` parametresi Trit sinyaliyle aynı değeri verir
//! (#468, #471). Bakımcının kararı (#468): S'nin geçtiği her ifade, aynı
//! yerde bir Trit sinyali olsaydı alacağı tipi ve değeri alır. Bu test aynı
//! modülde her biçimi iki kez yazar, bir kez S ile, bir kez S'ye bağlanmış
//! Trit portu `t` ile; S = +1, 0, -1 örneklerinin (`F<1>`, `F<0>`, `F<-1>`,
//! #471 ile yazılabilir) her çıkış çifti Verilator'da aynı olmalıdır. Girdiler
//! A15 köşesini içerir (x = i8::MIN, z = i2::MIN; ADR-0145 Karar 8: Trit
//! çarpımı bir işlemin işleneniyken iN'de sarar). Önce (main) S'li çarpım
//! tamsayı çarpımı kuralıyla tipleniyordu: köşede `(-S * x) as i12` +128,
//! `(-t * x) as i12` -128 veriyordu; `S == 1` ve `match S` E2005 alıyordu;
//! `F<-1>` E0010 alıyordu. Elle hesaplanmış değerler
//! `tests/real_bugs/468_generic_trit_const.volt`'ta.
//!
//! #626: S'yle kurulan ve tipi Trit olmayan literal ağacı (`S + (-1)`, i3)
//! üreticide bağlamın genişliğinde bir literale katlanıyordu; yanındaki bit
//! işlemi i3 yerine hedefin genişliğinde yapılıyordu. `F<0 - 1>` örneği ve
//! p : i3 girişi (p = 3'te `p + 1` i3'te sarar) bu biçimleri sınar; elle
//! hesaplanmış değerler `tests/real_bugs/626_generic_trit_const_width.volt`'ta.
//!
//! Verilator yoksa test atlanır; `VOLT_REQUIRE_TOOLS=verilator` ile (CI'ın
//! araçlı işi) yokluk testi düşürür (ADR-0079 §3).

mod tools;

use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-gentrit-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    dir
}

/// Çalıştırılan `volt` komutunun çıktısı: (başarılı mı, stdout + stderr).
fn volt(tag: &str, src: &str, args: &[&str]) -> (bool, String) {
    let dir = temp_dir(tag);
    std::fs::write(dir.join("generic_trit.volt"), src).expect("yaz");
    let output = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1")
        .current_dir(&dir)
        .args(args)
        .output()
        .expect("volt");
    let _ = std::fs::remove_dir_all(&dir);
    let text = format!(
        "{}\n--- stderr\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.success(), text)
}

/// (çıkış tipi, S'li biçim, t'li biçim). `q` ile başlayan biçim tipsiz bir
/// `let`'tir: `let q<k>s = <biçim>` ve çıkış ona bağlanır.
const FORMS: &[(&str, &str, &str)] = &[
    // A15: `as`'ın işleneni olan çarpım iN'de sarar.
    ("i12", "(S * x) as i12", "(t * x) as i12"),
    ("i12", "(-S * x) as i12", "(-t * x) as i12"),
    ("i12", "(x * -S) as i12", "(x * -t) as i12"),
    ("i12", "(S * z) as i12", "(t * z) as i12"),
    ("i12", "(-S * z) as i12", "(-t * z) as i12"),
    // `+` ve karşılaştırmanın işleneni.
    ("i9", "S * x + x", "t * x + x"),
    ("bool", "(-S * x) < 0", "(-t * x) < 0"),
    ("bool", "S * x == x", "t * x == x"),
    // En üstte geniş hedef: çarpım hedefe itilir.
    ("i12", "-S * x", "-t * x"),
    // §3.4: `-z` i9.
    ("i9", "-(S * x)", "-(t * x)"),
    // Tipsiz `let`: çarpım i8'dir.
    ("i16", "q S * x", "q t * x"),
    ("i16", "q -S * x", "q -t * x"),
    // Trit değerli biçimler.
    ("Trit", "S", "t"),
    ("Trit", "-S", "-t"),
    ("Trit", "S * S", "t * t"),
    ("Trit", "if c { S } else { -S }", "if c { t } else { -t }"),
    (
        "Trit",
        "q if c { S } else { -S }",
        "q if c { t } else { -t }",
    ),
    // §3.3: Trit ± Trit i3; §3.6: Trit → i3.
    ("i3", "S + t", "t + t"),
    ("i3", "S as i3", "t as i3"),
    // S'yle katlanan literal ağacı Trit'tir (`S * 1`): seçicide Trit
    // genişliğinde yazılır.
    ("i8", "(S * 1) * x", "(t * 1) * x"),
    ("i8", "-(S * 1) * x", "-(t * 1) * x"),
    ("i8", "(S * S) * x", "(t * t) * x"),
    ("i8", "x * (S * -1)", "x * (t * -1)"),
    ("bool", "S * 1 == 1", "t * 1 == 1"),
    ("i5", "S as i5", "t as i5"),
    // fn açılımı (ADR-0081): parametrenin yerine geçen kopya S'nin tablodaki
    // değerini okur.
    ("i8", "scale(S, x)", "scale(t, x)"),
    ("i12", "scale(-S, x) as i12", "scale(-t, x) as i12"),
    // Karşılaştırma ve match: önce E2005.
    ("bool", "S == 1", "t == 1"),
    (
        "u4",
        "match S { 1 => 4, 0 => 5, _ => 6 }",
        "match t { 1 => 4, 0 => 5, _ => 6 }",
    ),
    // #626: S'yle kurulan literal ağacı (`S + (-1)`, i3) Trit aritmetiğidir;
    // yanındaki bit işlemi i3'te yapılır, `p + 0b1` orada sarar (p = 3).
    // Önce ağaç bağlamın genişliğinde bir literale katlanıyordu: S = 1, p =
    // 3 için S'li biçim -1, t'li biçim 7.
    (
        "i4",
        "0b11 - (S + (-1) | p + 0b1)",
        "0b11 - (t + (-1) | p + 0b1)",
    ),
    ("i4", "S + (-1) | p + 0b1", "t + (-1) | p + 0b1"),
    ("i4", "(S + 1 + 1 + 1) | p", "(t + 1 + 1 + 1) | p"),
    ("i4", "(S - 1 - 1 - 1 - 1) | p", "(t - 1 - 1 - 1 - 1) | p"),
    ("i4", "((S + 1) * 1) | p", "((t + 1) * 1) | p"),
    ("i4", "~(S + 1) | p", "~(t + 1) | p"),
    ("i5", "(S + 1) + p", "(t + 1) + p"),
    ("i4", "p - (S + (-1))", "p - (t + (-1))"),
    ("i4", "-(S + 1)", "-(t + 1)"),
    ("bool", "S + 1 == p", "t + 1 == p"),
    ("bool", "S - 1 < p", "t - 1 < p"),
    ("i3", "t * (S + 1)", "t * (t + 1)"),
    // `-S + 1` i3: ağacın Trit yaprağı tekli `-`'nin altında.
    (
        "i4",
        "0b11 - (-S + 1 | p + 0b1)",
        "0b11 - (-t + 1 | p + 0b1)",
    ),
    // `t * (S + 1)` i3'tür, Trit değil (§3.3, ternary MAC): dış çarpım
    // tamsayı çarpımıdır, Trit seçicisi değil.
    ("i6", "(t * (S + 1)) * p", "(t * (t + 1)) * p"),
    ("i8", "q (S + 1 + 1 + 1) | p", "q (t + 1 + 1 + 1) | p"),
];

fn design() -> String {
    design_with("Trit")
}

/// Tasarım, F'nin parametresi `const S : {param_ty}` ile. `V` ve `W` Trit'in
/// takma adlarıdır (`type V = W`, `type W = Trit`; #484).
fn design_with(param_ty: &str) -> String {
    let mut ports = String::new();
    let mut body = String::new();
    for (k, (ty, s, t)) in FORMS.iter().enumerate() {
        ports.push_str(&format!("    out s{k} : {ty}\n    out t{k} : {ty}\n"));
        for (name, form) in [(format!("s{k}"), s), (format!("t{k}"), t)] {
            match form.strip_prefix("q ") {
                Some(value) => {
                    body.push_str(&format!(
                        "    let q{name} = {value}\n    {name} = q{name}\n"
                    ));
                }
                None => body.push_str(&format!("    {name} = {form}\n")),
            }
        }
    }
    // Register: S ve t aynı değeri saklar.
    ports.push_str("    out rs : Trit\n    out rt : Trit\n");
    body.push_str(
        "    reg r1 : Trit = 0\n    reg r2 : Trit = 0\n    on clk {\n        r1 <= S\n        r2 <= t\n    }\n    rs = r1\n    rt = r2\n",
    );
    let mut top_ports = String::new();
    let mut top_body = String::new();
    // `F<0 - 1>`: generic argüman bir sabit ifadedir (ADR-0148 Karar 4).
    for (inst, arg) in [("p", "1"), ("z", "0"), ("n", "-1"), ("m", "0 - 1")] {
        top_body.push_str(&format!(
            "    let w{inst} : Trit = {arg}\n    let {inst} = F<{arg}> {{ clk: clk, x: x, z: zz, t: w{inst}, c: c, p: pp }}\n"
        ));
        for (k, (ty, _, _)) in FORMS.iter().enumerate() {
            for side in ["s", "t"] {
                top_ports.push_str(&format!("    out {inst}{side}{k} : {ty}\n"));
                top_body.push_str(&format!("    {inst}{side}{k} = {inst}.{side}{k}\n"));
            }
        }
        for side in ["s", "t"] {
            top_ports.push_str(&format!("    out {inst}r{side} : Trit\n"));
            top_body.push_str(&format!("    {inst}r{side} = {inst}.r{side}\n"));
        }
    }
    let mut tests = String::new();
    // Bit desenleri: x = -128 → 128, 5, 127; z = -2 → 2, 1; p : i3 = 3
    // (`p + 1` i3'te sarar, #626), -4 → 4, 0.
    for (v, (x, z, c, p)) in [
        (128, 2, "true", 3),
        (5, 1, "false", 4),
        (127, 2, "false", 0),
        (128, 1, "true", 3),
    ]
    .iter()
    .enumerate()
    {
        tests.push_str(&format!(
            "test \"S and t agree, vector {v}\" {{\n    let dut = Top {{ }};\n    dut.x = {x};\n    dut.zz = {z};\n    dut.c = {c};\n    dut.pp = {p};\n    step(2);\n"
        ));
        for inst in ["p", "z", "n", "m"] {
            for k in 0..FORMS.len() {
                tests.push_str(&format!("    assert_eq(dut.{inst}s{k}, dut.{inst}t{k});\n"));
            }
            tests.push_str(&format!("    assert_eq(dut.{inst}rs, dut.{inst}rt);\n"));
        }
        tests.push_str("}\n\n");
    }
    format!(
        "type V = W
type W = Trit

fn scale(a : Trit, v : i8) -> i8 {{
    a * v
}}

module F<const S : {param_ty}> {{
    in  clk : clock
    in  x   : i8
    in  z   : i2
    in  t   : Trit
    in  c   : bool
    in  p   : i3
{ports}{body}}}

module Top {{
    in  clk : clock
    in  x   : i8
    in  zz  : i2
    in  c   : bool
    in  pp  : i3
{top_ports}{top_body}}}

{tests}"
    )
}

/// Tek tanı W2019'dur (ADR-0199, #818): `p + 0b1` (i4) i3 bir ağacın yanında,
/// `S + 1 + 1 + 1` (v0.2.0'da i5) ve `S - 1 - 1 - 1 - 1` (i6) `p`'nin (i3)
/// yanında kesilir. Altı biçimdedir; S'li ve t'li hali aynı uyarıyı alır.
fn assert_only_the_cut_sums_warn(design: &str, out: &str) {
    let cut: Vec<usize> = design
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            ["| p + 0b1", " + 1 + 1 + 1) | p", " - 1 - 1 - 1 - 1) | p"]
                .iter()
                .any(|cut| line.contains(cut))
        })
        .map(|(n, _)| n + 1)
        .collect();
    assert_eq!(cut.len(), 12);
    assert!(out.contains("Result 0 error(s), 12 warning(s)"), "{out}");
    assert_eq!(out.matches("warning[W2019]").count(), 12, "{out}");
    for line in cut {
        assert!(out.contains(&format!("generic_trit.volt:{line}:")), "{out}");
    }
}

/// Araç gerektirmez: tasarım `volt check`'ten hatasız geçer, uyarısı kesilen
/// toplamlarınkidir. Main'de `S == 1` ve `match S` E2005, `F<-1>` E0010
/// alıyordu.
#[test]
fn the_design_checks_without_a_diagnostic() {
    let design = design();
    let (ok, out) = volt("check", &design, &["check", "generic_trit.volt"]);
    assert!(ok, "{out}");
    assert_only_the_cut_sums_warn(&design, &out);
}

#[test]
fn every_form_with_s_equals_the_form_with_a_trit_signal_in_verilator() {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let (_, out) = volt(
        "sim",
        &design(),
        &["test", "generic_trit.volt", "--target-dir", "build"],
    );
    assert!(out.contains("test result: ok. 4 passed; 0 failed"), "{out}");
}

/// #484 (ADR-0176): parametrenin tipi Trit'in takma adıyla da verilebilir
/// (`const S : W`, `type W = Trit`; zincir `type V = W`). Takma ad hedef
/// tipini adlandırır: S yine Trit'tir, tasarım hatasız denetlenir. Main'de
/// (560199fb) takma adlı S literal tipleniyordu: aynı tasarım E2001, E2003
/// ve E2005 alıyordu.
#[test]
fn the_design_with_an_alias_typed_parameter_checks_without_a_diagnostic() {
    for ty in ["W", "V"] {
        let design = design_with(ty);
        let (ok, out) = volt("alias-check", &design, &["check", "generic_trit.volt"]);
        assert!(ok, "const S : {ty}\n{out}");
        assert_only_the_cut_sums_warn(&design, &out);
    }
}

/// #484: takma ad zinciriyle bildirilen S'nin her biçimi, aynı yerdeki Trit
/// sinyalinin değerini verir (A15 köşesi dahil dört vektör).
#[test]
fn every_form_with_an_alias_typed_s_equals_the_form_with_a_trit_signal_in_verilator() {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let (_, out) = volt(
        "alias-sim",
        &design_with("V"),
        &["test", "generic_trit.volt", "--target-dir", "build"],
    );
    assert!(out.contains("test result: ok. 4 passed; 0 failed"), "{out}");
}
