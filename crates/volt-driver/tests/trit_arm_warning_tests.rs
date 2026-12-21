//! W2017 (ADR-0192, #746): ADR-0187 K2'nin geçiş uyarısı (ADR-0119 İ3).
//!
//! Geniş bir işaretli hedefe yazılan `if` ya da `match` ifadesinin kolu
//! olan `Trit × iN` çarpımı bugün kendi iN'inde sarar (ADR-0177 Karar 2,
//! ADR-0145 Karar 8; type-inference.md §3.3); v0.2.0'dan başlayarak hedefe
//! itilir. İki kural Trit = -1, öteki işlenen = iN::MIN köşesinde ayrılır:
//! bugün -2^(N-1), v0.2.0'da +2^(N-1). Uyarı bu kolda çıkar; çarpım hedef
//! genişliğindeyse ya da köşe derleme zamanında bilinen bir değerle
//! dışlanıyorsa çıkmaz. Uyarı reddetmez; `volt check` ve `volt build` aynı
//! uyarıyı verir, SV değişmez.
//!
//! Derlem testi uyarının yerlerini kilitler: ADR-0187'nin ölçtüğü üç test
//! dosyasındaki 13 kol, başka hiçbir yer. Verilator testi uyarılı kolun,
//! makine önerisinin uygulanmış biçiminin ve iki yolun köşedeki değerini
//! elle hesaplanmış değerlerle karşılaştırır.

mod shadow_corpus;
mod tools;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-tritarm-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    dir
}

/// `volt <cmd> --format json` `file` üzerinde; (çıkış kodu, zarf).
fn run_json(cmd: &str, file: &Path, target: Option<&Path>) -> (Option<i32>, Value) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_volt"));
    c.env("VOLT_LANG", "en")
        .env("NO_COLOR", "1")
        .args([cmd, "--format", "json"]);
    if let Some(t) = target {
        c.arg("--target-dir").arg(t);
    }
    let out = c.arg(file).output().expect("volt çalışmalı");
    let env: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "JSON değil ({e}): {}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (out.status.code(), env)
}

/// Bir W2017: satır, sütun, ileti, yardım ve tanının kendisi.
#[derive(Debug, Clone)]
struct Warn {
    line: u64,
    col: u64,
    message: String,
    help: String,
    diag: Value,
}

fn w2017(env: &Value) -> Vec<Warn> {
    env["diagnostics"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|d| d["code"] == "W2017")
        .map(|d| Warn {
            line: d["spans"][0]["start"]["line"].as_u64().unwrap_or(0),
            col: d["spans"][0]["start"]["col"].as_u64().unwrap_or(0),
            message: d["message"].as_str().unwrap_or_default().to_string(),
            help: d["help"].as_str().unwrap_or_default().to_string(),
            diag: d.clone(),
        })
        .collect()
}

/// `src` için `volt check` ve `volt build`: ikisi de çıkış 0 (uyarı
/// reddetmez), başka hata yok ve aynı W2017'ler.
fn warnings(tag: &str, src: &str) -> Vec<Warn> {
    let dir = temp_dir(tag);
    let file = dir.join("d.volt");
    std::fs::write(&file, src).expect("yaz");
    let (code, env) = run_json("check", &file, None);
    assert_eq!(code, Some(0), "{env:#}");
    let (bcode, benv) = run_json("build", &file, Some(&dir.join("build")));
    assert_eq!(bcode, Some(0), "{benv:#}");
    let w = w2017(&env);
    let pos = |v: &[Warn]| v.iter().map(|w| (w.line, w.col)).collect::<Vec<_>>();
    assert_eq!(
        pos(&w),
        pos(&w2017(&benv)),
        "check ve build aynı uyarıları vermeli"
    );
    let _ = std::fs::remove_dir_all(&dir);
    w
}

fn lines(w: &[Warn]) -> Vec<u64> {
    w.iter().map(|w| w.line).collect()
}

// ═══ İleti ═════════════════════════════════════════════════════════════

/// ADR-0187'nin örneği: t * w (w : i8) i12 hedefe yazılan `if` kolunda.
/// İleti bugünkü değeri (-128) ve v0.2.0'ınkini (+128) söyler, neden
/// satırı kuralı, help iki yolu; makine önerisi kolu `(t * w) as i12`
/// yapar.
#[test]
fn issue_746_if_arm_gets_the_values_the_reason_and_both_ways() {
    let w = warnings(
        "if",
        "\
module M {
    in  t   : Trit
    in  w   : i8
    in  sel : bool
    out y   : i12
    y = if sel { t * w } else { 0 }
}
",
    );
    assert_eq!(w.len(), 1, "{w:#?}");
    let w = &w[0];
    assert_eq!((w.line, w.col), (6, 18));
    assert_eq!(
        w.message,
        "this Trit product arm is computed in i8 and gives -128 when the Trit is -1 and the \
         other operand is -128; from v0.2.0 it is computed at the 12 bits of the target and \
         gives +128"
    );
    assert_eq!(
        w.help,
        "to keep today's value, convert the product: '(t * w) as i12'; to get the v0.2.0 value \
         now, convert the other operand: 't * (w as i12)'"
    );
    let notes = w.diag["notes"].to_string();
    assert!(
        notes.contains("today a Trit product arm is the one exception") && notes.contains("(#668)"),
        "{:#}",
        w.diag
    );
    assert_eq!(w.diag["severity"], "warning");
    let s = &w.diag["suggestions"][0];
    let edits = std::iter::once(s)
        .chain(s["additional_edits"].as_array().into_iter().flatten())
        .map(|e| e["replacement"].as_str().unwrap_or_default().to_string())
        .collect::<Vec<_>>();
    assert_eq!(edits, ["(", ") as i12"], "{s:#}");
}

/// i2 çarpımın köşesi -2: ileti çarpımın kendi genişliğini ve değerini
/// söyler; Trit sağda ve eksiyle yazılmış (`w * -u`), help işlenenleri
/// kaynaktaki sırayla yazar.
#[test]
fn i2_product_and_a_negated_trit_on_the_right() {
    let w = warnings(
        "i2",
        "\
module M {
    in  u   : Trit
    in  z   : i2
    in  sel : bool
    out y   : i16
    y = match sel { true => z * -u, _ => 0 }
}
",
    );
    assert_eq!(w.len(), 1, "{w:#?}");
    assert_eq!(
        w[0].message,
        "this Trit product arm is computed in i2 and gives -2 when the Trit is -1 and the other \
         operand is -2; from v0.2.0 it is computed at the 16 bits of the target and gives +2"
    );
    assert_eq!(
        w[0].help,
        "to keep today's value, convert the product: '(z * -u) as i16'; to get the v0.2.0 value \
         now, convert the other operand: '(z as i16) * -u'"
    );
}

/// İşlenen bir ad yolu değilse help onu `…` ile yazar.
#[test]
fn help_writes_an_operand_that_is_not_a_name_as_an_ellipsis() {
    let w = warnings(
        "ellipsis",
        "\
module M {
    in  t   : Trit
    in  w   : [i8; 2]
    in  sel : bool
    out y   : i12
    y = if sel { t * w[1] } else { 0 }
}
",
    );
    assert_eq!(w.len(), 1, "{w:#?}");
    assert_eq!(
        w[0].help,
        "to keep today's value, convert the product: '(…) as i12'; to get the v0.2.0 value now, \
         convert the other operand: '… as i12'"
    );
}

// ═══ Uyarının çıktığı yerler ═══════════════════════════════════════════

/// Hedefe yazılan her biçim: üretici bu kolların hepsini `emit_arm` ile
/// yazar ve Trit çarpımını i8'de yalıtır (ADR-0192, "Ölçüm"); K2 bu
/// satırları değiştirir.
#[test]
fn every_written_form_warns() {
    let w = warnings(
        "forms",
        "\
const KM : i8 = -128

struct S2 { f : i12, g : u4 }

fn pick(sel : bool, t : Trit, w : i8) -> i12 {
    if sel { t * w } else { 0 }
}

fn id12(x : i12) -> i12 {
    x
}

module Sub {
    in  p : i12
    out q : i12
    q = p
}

module M {
    in  clk : clock
    in  t   : Trit
    in  u   : Trit
    in  w   : i8
    in  sel : bool
    in  s2  : bool
    in  m   : u2
    out f1  : i12
    out f2  : i12
    out f3  : i12
    out f4  : i12
    out f5  : i12
    out f6  : i12
    out f7  : i12
    out f8  : i12
    out f9  : S2
    out f10 : [i12; 2]
    out f11 : [i12; 2]
    out f12 : i12
    out f13 : i12
    out f14 : i12
    out f15 : i12
    out f16 : i12

    f1 = if sel { t * w } else { 0 }
    f2 = match m { 0 => if s2 { t * w } else { 0 }, _ => 0 }
    f3 = if sel { match m { 0 => t * w, _ => 0 } } else { 0 }
    f4 = if !sel { 0 } else if s2 { w * t } else { 0 }
    f5 = if sel { -u * w } else { 0 }
    f6 = if sel { t * KM } else { 0 }
    let c = Sub { p: if sel { t * w } else { 0 } }
    f7 = c.q
    f8 = id12(if sel { t * w } else { 0 })
    f9 = S2 { f: if sel { t * w } else { 0 }, g: 0 }
    f10 = [if sel { t * w } else { 0 }, 0]
    f11 = [if sel { t * w } else { 0 }; 2]
    f12 = pick(sel, t, w)
    let l : i12 = if sel { t * w } else { 0 }
    f13 = l
    comb {
        f14 = match sel { true => t * w, _ => 0 }
    }
    reg r : i12 = 0
    on clk {
        r <= if sel { t * w } else { 0 }
    }
    f15 = r
    comb {
        let q : i12 = match sel { true => t * w, _ => 0 }
        f16 = q
    }
}
",
    );
    assert_eq!(
        lines(&w),
        [6, 44, 45, 46, 47, 48, 49, 50, 52, 53, 54, 55, 57, 60, 64, 68],
        "{w:#?}"
    );
}

/// Generic modülün gövdesi her monomorfta ayrı denetlenir: Trit
/// parametresi -1 olan örnekte uyarı var, +1 ve 0 olanlarda yok (değer
/// hiçbir girdide değişmez).
#[test]
fn a_generic_trit_parameter_decides_per_instance() {
    let generic = "\
module Gen<const G : Trit> {
    in  w   : i8
    in  sel : bool
    out y   : i12
    y = if sel { G * w } else { 0 }
}
";
    let top = |args: [&str; 2]| {
        format!(
            "{generic}
module Top {{
    in  w   : i8
    in  sel : bool
    out a   : i12
    out b   : i12
    let g1 = Gen<{}> {{ w: w, sel: sel }}
    a = g1.y
    let g2 = Gen<{}> {{ w: w, sel: sel }}
    b = g2.y
}}
",
            args[0], args[1]
        )
    };
    assert!(warnings("gen10", &top(["1", "0"])).is_empty());
    assert_eq!(lines(&warnings("gen1m", &top(["1", "-1"]))), [5]);
}

/// `for`'un her yinelemesi kendi değeriyle denetlenir: tablonun -128 olan
/// elemanlarında uyarı var (bir kez, yinelemeler notta), -128 içermeyen
/// tabloda yok.
#[test]
fn a_loop_iteration_decides_by_its_own_value() {
    let w = warnings(
        "loop",
        "\
const WS : [i8; 4] = [1, -128, 3, -128]
const WP : [i8; 2] = [1, 3]

module M {
    in  t   : Trit
    in  sel : bool
    out z   : [i12; 4]
    out p   : [i12; 2]
    for i in 0..4 {
        z[i] = if sel { t * WS[i] } else { 0 }
    }
    for i in 0..2 {
        p[i] = if sel { t * WP[i] } else { 0 }
    }
}
",
    );
    assert_eq!(lines(&w), [10], "{w:#?}");
    let notes = w[0].diag["notes"].to_string();
    assert!(notes.contains("2 unrolled 'for' iterations"), "{notes}");
}

// ═══ Uyarının çıkmadığı yerler ═════════════════════════════════════════

/// Değeri v0.2.0'da değişmeyen kollar: hedef çarpım genişliğinde, çarpım
/// hedef genişliğinde, kol `as`'lı çarpım, işlenen konumundaki `if`
/// (hedefe yazılmaz), köşeyi dışlayan sabit, tam değerle hesaplanan
/// `const`, iki yol.
#[test]
fn arms_whose_value_does_not_change_do_not_warn() {
    let w = warnings(
        "quiet",
        "\
const K5 : i8 = 5
const TP : Trit = 1
const TM : Trit = -1
const WM : i8 = -128
const C : i12 = if true { TM * WM } else { 0 }

module M {
    in  t   : Trit
    in  w   : i8
    in  w12 : i12
    in  sel : bool
    out a   : i8
    out b   : i12
    out c   : i12
    out d   : i12
    out e   : i12
    out f   : i12
    out g   : i12
    out h   : i12
    out k   : i12
    a = if sel { t * w } else { 0 }
    b = if sel { t * w12 } else { 0 }
    c = if sel { t * (w as i12) } else { 0 }
    d = if sel { (t * w) as i12 } else { 0 }
    e = (if sel { t * w } else { 0 }) + 0
    f = if sel { t * K5 } else { 0 }
    g = if sel { TP * w } else { 0 }
    h = C
    let free = if sel { t * w } else { 0 }
    k = free
}
",
    );
    assert!(w.is_empty(), "{w:#?}");
}

// ═══ tests/ui ═══════════════════════════════════════════════════════════

/// ui/fail 746: W2017 `//~^ ERROR` satırının üstündeki satırda, iletisi
/// işaretin metniyle başlar; uyarı reddetmez, çıkış 0.
#[test]
fn ui_fail_746_trit_arm_push_warning() {
    let file = root().join("tests/ui/fail/746_trit_arm_push_warning.volt");
    let src = std::fs::read_to_string(&file).expect("fixture");
    assert!(src.starts_with("//~ W2017"), "{src}");
    let (marker, text) = src
        .lines()
        .enumerate()
        .find_map(|(i, l)| Some((i as u64, l.trim_start().strip_prefix("//~^ ERROR ")?)))
        .expect("//~^ ERROR satırı"); // üst satır (1 tabanlı)
    let (code, env) = run_json("check", &file, None);
    assert_eq!(code, Some(0), "{env:#}");
    let w = w2017(&env);
    assert_eq!(lines(&w), [marker], "{env:#}");
    assert!(w[0].message.starts_with(text), "{}", w[0].message);
}

/// ui/pass 746: iki yol, hedef genişliğinde çarpım, köşeyi dışlayan sabit
/// ve çarpım genişliğindeki hedef; W2017 yok.
#[test]
fn ui_pass_746_explicit_width_has_no_w2017() {
    let file = root().join("tests/ui/pass/746_trit_arm_explicit_width.volt");
    let (code, env) = run_json("check", &file, None);
    assert_eq!(code, Some(0), "{env:#}");
    assert!(w2017(&env).is_empty(), "{env:#}");
}

// ═══ Derlem ════════════════════════════════════════════════════════════

/// ADR-0187'nin ölçtüğü yerler (ADR-0192, "Ölçüm"): geniş hedefe yazılan
/// bir `if`/`match` ifadesinin kolu olan Trit çarpımı derlemde yalnız üç
/// test dosyasında var. W2017 bu 13 kolda çıkar, başka hiçbir yerde.
const EXPECTED: [&str; 13] = [
    "tests/real_bugs/463_trit_product_width.volt:53:19",
    "tests/real_bugs/662_trit_product_match_arm.volt:22:29",
    "tests/real_bugs/662_trit_product_match_arm.volt:54:21",
    "tests/real_bugs/662_trit_product_match_arm.volt:55:31",
    "tests/real_bugs/662_trit_product_match_arm.volt:56:31",
    "tests/real_bugs/662_trit_product_match_arm.volt:59:32",
    "tests/real_bugs/662_trit_product_match_arm.volt:60:28",
    "tests/real_bugs/662_trit_product_match_arm.volt:62:38",
    "tests/real_bugs/662_trit_product_match_arm.volt:65:43",
    "tests/real_bugs/662_trit_product_match_arm.volt:68:40",
    "tests/real_bugs/662_trit_product_match_arm.volt:72:34",
    "tests/real_bugs/662_trit_product_match_arm.volt:75:34",
    "tests/ui/pass/667_if_arm_push_forms.volt:53:21",
];

/// Bu PR'ın uyarıyı göstermek için yazdığı iki örnek: öneri fikstürü ve
/// ui/fail 746. Başka yeni bir yer derlemde W2017 alırsa test düşer.
const OWN_EXAMPLES: [&str; 2] = [
    "tests/suggestions/w2017_trit_arm.volt:13:18",
    "tests/ui/fail/746_trit_arm_push_warning.volt:15:18",
];

/// `dir` altındaki `.volt` dosyaları (özyineli; `target`, `build` ve
/// noktalı dizinler hariç), sıralı.
fn volt_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let name = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if p.is_dir() {
            if name != "target" && name != "build" && !name.starts_with('.') {
                volt_files(&p, out);
            }
        } else if p.extension().is_some_and(|x| x == "volt") {
            out.push(p);
        }
    }
}

/// Bir birimin W2017'leri, `volt check`'in anlamsal aşamalarıyla (yükleme,
/// import, analiz); ayrıştırılamayan birim boş.
fn unit_w2017(main: &Path) -> Vec<(u32, u32)> {
    let Ok(unit) = volt_hir::unit_load::load_unit(main) else {
        return Vec::new();
    };
    if shadow_corpus::has_error(&unit.parsed.diagnostics)
        || shadow_corpus::has_error(&unit.diagnostics)
    {
        return Vec::new();
    }
    let imports = volt_hir::check_imports(&unit.parsed.ast, &unit.info);
    if shadow_corpus::has_error(&imports.diagnostics) {
        return Vec::new();
    }
    let analysis = volt_hir::analyze_unit(&unit.parsed.ast, &imports.scopes);
    analysis
        .diagnostics
        .iter()
        .filter(|d| d.code == volt_diagnostics::ErrorCode::W2017)
        .filter_map(|d| d.spans.iter().find(|s| s.primary))
        .map(|s| unit.map.line_col_utf8(s.span))
        .collect()
}

#[test]
fn corpus_warns_exactly_where_adr_0187_measured() {
    let root = root();
    let mut files = Vec::new();
    for d in ["examples", "tests", "templates", "demo", "crates"] {
        volt_files(&root.join(d), &mut files);
    }
    assert!(files.len() > 1000, "{} dosya", files.len());
    let mut hits = Vec::new();
    for f in &files {
        for (line, col) in unit_w2017(f) {
            hits.push(format!("{}:{line}:{col}", shadow_corpus::display_name(f)));
        }
    }
    let work = temp_dir("book");
    let mut book_hits = Vec::new();
    let blocks = shadow_corpus::book_blocks(&work, &mut |p| {
        for (line, col) in unit_w2017(p) {
            book_hits.push(format!("{}:{line}:{col}", p.display()));
        }
    });
    let _ = std::fs::remove_dir_all(&work);
    eprintln!(
        "trit_arm_warning_tests: {} .volt dosyası, {blocks} kitap bloğu; W2017: {} + {}",
        files.len(),
        hits.len(),
        book_hits.len()
    );
    assert!(blocks > 20, "{blocks} kitap bloğu");
    assert!(book_hits.is_empty(), "{}", book_hits.join("\n"));
    let (own, measured): (Vec<String>, Vec<String>) = hits
        .into_iter()
        .partition(|h| OWN_EXAMPLES.iter().any(|o| h == o));
    assert_eq!(measured, EXPECTED, "{}", measured.join("\n"));
    assert_eq!(own, OWN_EXAMPLES, "{}", own.join("\n"));
}

// ═══ Verilator: uyarılı kol bugünkü değeri, öneri aynı değeri verir ════

/// Öneri fikstürü (`tests/suggestions/w2017_trit_arm.volt`) olduğu gibi
/// ve makine önerisi uygulanmış olarak, aynı dosyada iki modül; yanlarında
/// v0.2.0'ın değerini bugünden veren yol ve deyim biçimi.
///
/// Beklenen değerler elle (type-inference.md §3.3, ADR-0145 Karar 8):
/// t = -1 (Trit portunun iki bitlik deseni 3), w = -128 (desen 0x80;
/// test dili eksi sayı yazmaz, deseni yazar). Bir test tek örnek sürer:
/// her modül iki girdiyle ayrı testte. Kol `t * w` i8'de -1 · -128 = +128'i
/// -128'e sarar, i12'ye işaretiyle genişler: 0xf80 = 3968 (port bit
/// desenini okur). Önerinin `(t * w) as i12`'si `as`'ın işleneni olarak
/// da i8'de sarar: 3968. `t * (w as i12)` 12 bitte +128 = 128; deyim
/// biçiminde çarpım hedefe en üstte yazılır ve itilir: 128. t = +1,
/// w = 5'te dördü de 5.
#[test]
fn warned_arm_and_applied_suggestion_give_todays_value_in_simulation() {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let fixture = root().join("tests/suggestions/w2017_trit_arm.volt");
    let original = std::fs::read_to_string(&fixture).expect("fikstür");
    let (code, env) = run_json("check", &fixture, None);
    assert_eq!(code, Some(0), "{env:#}");
    let w = w2017(&env);
    assert_eq!(w.len(), 1, "{env:#}");
    let s = &w[0].diag["suggestions"][0];
    let mut edits: Vec<(usize, usize, String)> = std::iter::once(s)
        .chain(s["additional_edits"].as_array().into_iter().flatten())
        .map(|e| {
            (
                e["span"]["start"]["byte"].as_u64().expect("start") as usize,
                e["span"]["end"]["byte"].as_u64().expect("end") as usize,
                e["replacement"].as_str().expect("replacement").to_string(),
            )
        })
        .collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut fixed = original.clone();
    for (start, end, text) in edits {
        fixed.replace_range(start..end, &text);
    }
    assert!(
        fixed.contains("y = if sel { (t * w) as i12 } else { 0 }"),
        "{fixed}"
    );
    let fixed = fixed.replace("module TritArm {", "module TritArmFixed {");
    let src = format!(
        "{original}
{fixed}
module TritArmWays {{
    in  t    : Trit
    in  w    : i8
    in  sel  : bool
    out soon : i12
    out stmt : i12
    soon = if sel {{ t * (w as i12) }} else {{ 0 }}
    comb {{
        if sel {{ stmt = t * w }} else {{ stmt = 0 }}
    }}
}}

test \"warned arm, -1 * -128: today's value\" {{
    let dut = TritArm {{ }};
    dut.t = 3;
    dut.w = 128;
    dut.sel = true;
    step(1);
    assert_eq(dut.y, 3968);
}}

test \"suggestion applied, -1 * -128: today's value\" {{
    let dut = TritArmFixed {{ }};
    dut.t = 3;
    dut.w = 128;
    dut.sel = true;
    step(1);
    assert_eq(dut.y, 3968);
}}

test \"other operand converted and statement form, -1 * -128: 128\" {{
    let dut = TritArmWays {{ }};
    dut.t = 3;
    dut.w = 128;
    dut.sel = true;
    step(1);
    assert_eq(dut.soon, 128);
    assert_eq(dut.stmt, 128);
}}

test \"warned arm, +1 * 5\" {{
    let dut = TritArm {{ }};
    dut.t = 1;
    dut.w = 5;
    dut.sel = true;
    step(1);
    assert_eq(dut.y, 5);
}}

test \"suggestion applied, +1 * 5\" {{
    let dut = TritArmFixed {{ }};
    dut.t = 1;
    dut.w = 5;
    dut.sel = true;
    step(1);
    assert_eq(dut.y, 5);
}}

test \"other operand converted and statement form, +1 * 5\" {{
    let dut = TritArmWays {{ }};
    dut.t = 1;
    dut.w = 5;
    dut.sel = true;
    step(1);
    assert_eq(dut.soon, 5);
    assert_eq(dut.stmt, 5);
}}
"
    );
    let dir = temp_dir("sim");
    std::fs::write(dir.join("arm_test.volt"), &src).expect("yaz");
    let output = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1")
        .current_dir(&dir)
        .args(["test", "arm_test.volt", "--target-dir", "build"])
        .output()
        .expect("volt test");
    let out = format!(
        "{}\n--- stderr\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(output.status.code(), Some(0), "{out}\n--- kaynak\n{src}");
    assert!(out.contains("test result: ok. 6 passed; 0 failed"), "{out}");
    // Yalnız uyarılı özgün kol W2017 alır.
    assert_eq!(out.matches("warning[W2017]").count(), 1, "{out}");
}
