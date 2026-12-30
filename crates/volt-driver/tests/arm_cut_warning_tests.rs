//! W2018 (ADR-0198, #802): hedefi olmayan bir `if` ya da `match`
//! ifadesinin kesilen kolu; v0.2.0 kuralının geçiş uyarısı.
//!
//! Beklenen yerler ADR-0198 Karar 4'ten elle yazılmıştır: uyarı, kesilen
//! kolun değeri ya da okuyan bağlamın değeri veya kabulü v0.2.0'da
//! değişebilecekse çıkar. Verilator testleri ADR'nin tablosunu ve yardımın
//! iki yolunu elle hesaplanmış değerlerle karşılaştırır. Kol, bağlam ve
//! genişlik bileşimlerinin taraması `arm_cut_scan_tests`'tedir.

mod shadow_corpus;
mod tools;

use std::path::{Path, PathBuf};
use std::process::Command;

use volt_diagnostics::{Diagnostic, ErrorCode};
use volt_hir::analyze;
use volt_syntax::{parse, FileId};

const PORTS: &str = "    in  a : u8
    in  b : u8
    in  d : u8
    in  z : u8
    in  w : u16
    in  n : u4
    in  s : i8
    in  r : i8
    in  q : i8
    in  t : Trit
    in  c : bool
    in  e : bool
    in  k : u2
";

/// Tanılar; ayrıştırma temizdir ve hata yoktur (uyarı reddetmez).
fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "{src}\n{:?}",
        parsed.diagnostics
    );
    let found = analyze(&parsed.ast).diagnostics;
    assert!(
        found.iter().all(|d| d.code.is_warning()),
        "{src}\n{found:#?}"
    );
    found
}

/// Kaynağın W2018'leri: uyarının gösterdiği metin, sırayla.
fn cut(src: &str) -> Vec<String> {
    diagnostics(src)
        .iter()
        .filter(|d| d.code == ErrorCode::W2018)
        .map(|d| {
            let span = d.primary_span().expect("konum").span;
            src[span.start as usize..span.end as usize].to_string()
        })
        .collect()
}

/// `body`'yi (`y`'yi `out` tipinde süren) bir modülde dener.
fn arms(out: &str, body: &str) -> Vec<String> {
    cut(&module(out, body))
}

fn module(out: &str, body: &str) -> String {
    let body = body.replace("SUM", "(if c { b } else { a + b })");
    let body = body.replace("FITS", "(if c { b } else { K + 1 })");
    format!("const K : u8 = 3\nconst KS : i8 = 3\n\nmodule M {{\n{PORTS}    out y : {out}\n    {body}\n}}\n")
}

// ═══ İleti ═════════════════════════════════════════════════════════════

fn only(src: &str) -> Diagnostic {
    let mut found = diagnostics(src);
    found.retain(|d| d.code == ErrorCode::W2018);
    assert_eq!(found.len(), 1, "{src}\n{found:#?}");
    found.remove(0)
}

fn help(d: &Diagnostic) -> &str {
    d.help.as_deref().expect("yardım")
}

/// ADR-0198 Karar 5'in metni, harfi harfine; makine önerisi yok.
#[test]
fn issue_802_the_message_names_both_widths_and_both_ways() {
    let d = only(&module("u16", "let v = SUM\n    y = v as u16"));
    assert_eq!(
        d.message,
        "this arm is cut to 8 bits, the width that the arms share (its natural width is 9); \
         from v0.2.0 it keeps its natural width (#802)"
    );
    assert_eq!(
        help(&d),
        "put the 'if' in a 'let' with an explicit width: 'let v : u9 = …' gives the v0.2.0 \
         value now, 'let v : u8 = …' keeps today's value"
    );
    assert_eq!(
        d.primary_span().map(|s| s.label.clone()),
        Some("a 9-bit arm of an 'if' whose arms share 8 bits".to_string())
    );
    assert!(d.suggestions.is_empty(), "{d:#?}");
}

#[test]
fn the_message_of_a_match_and_of_a_signed_arm() {
    // Bölenin seçimi, bölümün kendisi değil.
    let d = only(&module("u8", "y = z / SUM"));
    assert!(help(&d).starts_with("put the 'if' in a 'let'"), "{d:#?}");
    let d = only(&module(
        "i32",
        "let v = match k { 0 => s, 1 => q, _ => s * r }\n    y = v as i32",
    ));
    assert!(d.message.contains("(its natural width is 16)"), "{d:#?}");
    assert_eq!(
        help(&d),
        "put the 'match' in a 'let' with an explicit width: 'let v : i16 = …' gives the v0.2.0 \
         value now, 'let v : i8 = …' keeps today's value"
    );
}

/// Seçim çevresindeki işlemin genişliğinde hesaplanıyorsa kol kesilmez,
/// değişen seçimin genişliğidir; `let`'e o işlem alınır. İşaretsiz `-`: 9
/// bitte 511, v0.2.0'da 10 bitte 1023.
#[test]
fn an_operation_around_the_select_is_the_one_to_put_in_a_let() {
    let d = only(&module("u16", "y = (FITS - z) as u16"));
    assert_eq!(
        d.message,
        "this 'if' is 8 bits wide, the width that the arms share, and this arm is 9 bits wide; \
         from v0.2.0 the 'if' is as wide as its widest arm (#802)"
    );
    assert_eq!(
        help(&d),
        "put the result of the '-' that reads this 'if' in a 'let' with an explicit width: \
         'let v : u10 = …' gives the v0.2.0 value now, 'let v : u9 = …' keeps today's value"
    );
    // `-x` de bir işlemdir: i9 bugün, v0.2.0'da i10.
    let d = only(&module(
        "i32",
        "let v = -(if c { s } else { s + r })\n    y = v as i32",
    ));
    assert!(
        help(&d).contains("the '-' that reads") && help(&d).contains("'let v : i10 = …'"),
        "{d:#?}"
    );
    // `~` işlenenini kendi genişliğinde okur: `let`'e seçim alınır.
    let d = only(&module("u16", "y = (~SUM) as u16"));
    assert!(help(&d).starts_with("put the 'if' in a 'let'"), "{d:#?}");
}

/// 64 bitten geniş tam sayı tipi yok: kaçınma yolu da yok (W2016 gibi).
#[test]
fn above_64_bits_the_help_offers_no_way_around() {
    let src = |w: u32| {
        format!(
            "module M {{
    in  a : u{w}
    in  b : u{w}
    in  c : bool
    out y : bool
    let v = if c {{ b }} else {{ a + b }}
    y = v == 5
}}
"
        )
    };
    let d = only(&src(63));
    assert!(help(&d).contains("'let v : u64 = …'"), "{d:#?}");
    let d = only(&src(64));
    assert_eq!(
        help(&d),
        "no integer type is 65 bits wide yet (the widest is 64), so the cut cannot be avoided \
         until the rule changes in v0.2.0; see issue #802"
    );
}

/// İç içe seçim ve işlem: iletideki doğal genişlik v0.2.0'ınkidir. İçteki
/// seçim 9 bit olur, toplam 10; yardımın genişliği de 10.
#[test]
fn the_natural_width_counts_the_selects_inside_the_arm() {
    let src = module(
        "u16",
        "let v = if e { d } else { SUM + z }\n    y = v as u16",
    );
    let found: Vec<Diagnostic> = diagnostics(&src)
        .into_iter()
        .filter(|d| d.code == ErrorCode::W2018)
        .collect();
    assert_eq!(found.len(), 2, "{found:#?}");
    assert!(
        found
            .iter()
            .any(|d| d.message.contains("(its natural width is 10)")
                && d.help
                    .as_deref()
                    .unwrap_or_default()
                    .contains("'let v : u10 = …'")),
        "{found:#?}"
    );
}

// ═══ Uyarının çıktığı yerler ═══════════════════════════════════════════

/// Değeri ya da kabulü seçimin genişliğine bağlı okuyanlar. İlk küme
/// kesilen biti okur; ikinci kümede kolun değeri (4) ortak genişliğe
/// sığar, değişen yalnız genişliktir.
#[test]
fn a_reader_that_sees_the_cut_or_the_width_warns() {
    for (out, body) in [
        ("u16", "let v = SUM\n    y = v as u16"),
        ("u16", "let v = SUM + z\n    y = v as u16"),
        ("u8", "y = SUM / 3"),
        ("u8", "y = SUM % 7"),
        ("u16", "y = SUM >> 1"),
        ("u16", "y = SUM << 1"),
        ("u16", "y = (SUM << 1) as u16"),
        ("bool", "y = SUM == 5"),
        ("bool", "y = SUM < K"),
        ("u8", "y = d >> SUM"),
        ("u16", "y = (~SUM) as u16"),
        ("u16", "y = (SUM - z) as u16"),
        ("u8", "y = match SUM { 0 => d, _ => z }"),
        ("bool", "y = SUM[n]"),
        ("bits<8>", "y = SUM as bits<8>"),
        ("bits<2>", "y = SUM[n +: 2]"),
    ] {
        assert_eq!(arms(out, body), ["a + b"], "{body}");
    }
    for (out, body) in [
        ("u16", "let v = FITS\n    y = v as u16"),
        ("bool", "y = FITS == z"),
        ("bool", "y = z < FITS"),
        ("u16", "y = (FITS - z) as u16"),
        ("u16", "y = (z - FITS) as u16"),
        ("u16", "y = (~FITS) as u16"),
        ("u16", "y = (FITS << 1) as u16"),
        ("bits<8>", "y = FITS as bits<8>"),
        ("u8", "y = match FITS { 0 => d, _ => z }"),
        ("bool", "y = FITS[n]"),
        // Toplam 9 bittir, v0.2.0'da 10 olur (E2009).
        ("bits<9>", "let v = FITS + z\n    y = v as bits<9>"),
    ] {
        assert_eq!(arms(out, body), ["K + 1"], "{body}");
    }
    // İşaretsiz `&`'in üst sınırı, sarabilen bir yandan (`FITS - b`) alınmaz.
    // a = 255, b = 200, ötekiler 0: bugün (4 - 200 + 256) & 455 = 4, y = 1;
    // v0.2.0'da (4 - 200 + 512) & 455 = 260, y = 86.
    let masked = "(FITS - b) & ((a + b) >> z)";
    assert_eq!(
        arms("u8", &format!("y = (if e {{ d }} else {{ {masked} }}) / 3")),
        [
            "((if c { b } else { K + 1 }) - b) & ((a + b) >> z)",
            "K + 1"
        ]
    );
    // İki yanın da maskesi bilinmez. b = 1, d = 0, c = false: bugün
    // 255 & 255, v0.2.0'da 511 & 511.
    let wraps = "(if c { b } else { d - b })";
    assert_eq!(
        arms("u9", &format!("y = {wraps} & {wraps}")),
        ["d - b", "d - b"]
    );
}

/// Kolu hiçbir gezinin uğramadığı bir ifadede: `Trit` çarpımının `as`
/// altındaki toplamı. Başka bir uyarı (W2010) onu susturmaz. t = 1,
/// s = r = 100, q = 0: bugün 10000 - 20 * 512 = -240, v0.2.0'da 10000.
#[test]
fn an_arm_that_no_walk_visits_warns_beside_another_warning() {
    let body = "let low = w as u8
    y = ((t * (if c { s + r } else { s * r })) + q) as i16";
    let src = module("i16", body);
    assert_eq!(cut(&src), ["s * r"]);
    assert!(diagnostics(&src).iter().any(|d| d.code == ErrorCode::W2010));
}

/// Üreticinin kolu yalıttığı `as` ve geniş işlem: `d - b` 8 bitte sarar.
#[test]
fn an_isolated_arm_warns_under_a_wide_cast_and_a_wide_operand() {
    for body in [
        "y = (if c { b } else { d - b }) as u16",
        "y = (if c { b } else { d - b }) + w",
    ] {
        assert_eq!(arms("u16", body), ["d - b"], "{body}");
    }
}

/// İşaretli biçimler. `-x`'in tipi esnemez: i9 hedefe bugün sığar,
/// v0.2.0'da i10 olur (E2001); i16 hedefe sığar. En küçük değer / -1 bir
/// bit fazlasını ister. `Trit × iN` kendi genişliğinde sarar.
#[test]
fn signed_readers_warn_where_the_type_or_the_corner_moves() {
    let v = "(if c { s } else { s + r })";
    for (out, body) in [
        ("i9", format!("y = -{v}")),
        ("i16", format!("y = ({v} / q) as i16")),
        ("i16", format!("y = (t * {v}) as i16")),
        ("i16", format!("y = (~{v}) as i16")),
    ] {
        assert_eq!(arms(out, &body), ["s + r"], "{body}");
    }
    let fits = "(if c { s } else { KS + 1 })";
    for (out, body) in [
        // `-x` i9'dur, v0.2.0'da i10 olur: `s as i9` ile toplanamaz (E2001).
        ("i16", format!("y = (-{fits}) + (s as i9)")),
        // t = -1, s = -128, q = 0: bugün çarpım 8 bitte -128, v0.2.0'da 128.
        ("i9", format!("y = (t * {fits}) + q")),
    ] {
        assert_eq!(arms(out, &body), ["KS + 1"], "{body}");
    }
    // Alt bitleri, sığan bölümü ve tam sığan tipi genişlik değiştirmez.
    for (out, body) in [
        ("i8", format!("y = (t * {v}) + q")),
        ("i9", format!("y = {v} / q")),
        ("i10", format!("y = -{v}")),
        ("i8", format!("y = ({fits} >> 1) / 3")),
        // ~3 + 125 = 121, ~4 + 125 = 120: 8 bite sığar.
        (
            "i8",
            "y = ((~(if c { KS } else { KS + 1 })) + 125) / 3".into(),
        ),
    ] {
        assert!(arms(out, &body).is_empty(), "{body}");
    }
    // İşaretli `~x` = -x - 1'dir; sığan kolda genişlik değeri değiştirmez.
    assert!(arms("i16", "y = (~(if c { s } else { KS + 1 })) as i16").is_empty());
    assert!(arms("i16", &format!("y = -{v}")).is_empty());
    assert!(arms("i8", &format!("y = t * {v}")).is_empty());
}

/// Kesilen her kol kendi yerinde, bir kez; ortak genişlikteki kol değil.
#[test]
fn every_cut_arm_warns_once_at_its_own_place() {
    assert_eq!(
        arms(
            "u32",
            "let v = match k { 0 => b, 1 => a + b, 2 => 7, _ => a * b }\n    y = v as u32"
        ),
        ["a + b", "a * b"]
    );
    assert_eq!(
        arms(
            "u32",
            "let v = if c { a + b } else { a * b }\n    y = v as u32"
        ),
        ["a * b"]
    );
    assert_eq!(
        arms(
            "u16",
            "let v = if e { d } else { if c { b } else { a + b } }\n    y = v as u16"
        ),
        ["a + b"]
    );
}

/// Seçimin yeri: `on` ve `comb` içi `let`, fonksiyon gövdesi, koşul,
/// struct alanı ve örnek portu.
#[test]
fn the_warning_does_not_depend_on_where_the_expression_stands() {
    let src = "\
struct P { f : u8 }

fn half(a : u8, b : u8, c : bool) -> u8 {
    (if c { b } else { a + b }) / 2
}

module Sub {
    in  p : u8
    out q : u8
    q = p
}

module M {
    in  clk : clock
    in  a : u8
    in  b : u8
    in  c : bool
    out y1 : u8
    out y2 : u16
    out y3 : u8
    out y4 : P
    out y5 : u8
    reg r : u8 = 0
    on clk {
        let v = if c { b } else { a + b }
        r <= v
    }
    y1 = r
    comb {
        let v = if c { b } else { a * b }
        y2 = v as u16
    }
    y3 = if (if c { b } else { a - b }) > 5 { half(a, b, c) } else { 0 }
    y4 = P { f: (if c { b } else { a + 1 }) / 3 }
    let sub = Sub { p: (if c { b } else { a + 2 }) % 3 }
    y5 = sub.q
}
";
    let mut found = cut(src);
    found.sort();
    assert_eq!(
        found,
        ["a * b", "a + 1", "a + 2", "a + b", "a + b", "a - b"]
    );
}

/// Generic parametre ve yineleme değeri kolun aralığına girer: b + 0 sekiz
/// bite sığar, b + 1 sığmaz.
#[test]
fn a_known_value_decides_per_instance_and_per_iteration() {
    let src = |n: u32| {
        format!(
            "module Gen<const N : u8> {{
    in  b : u8
    in  c : bool
    out y : u8
    y = (if c {{ b }} else {{ b + N }}) / 3
}}

module Top {{
    in  b : u8
    in  c : bool
    out y : u8
    let g = Gen<{n}> {{ b: b, c: c }}
    y = g.y
}}
"
        )
    };
    assert!(cut(&src(0)).is_empty());
    assert_eq!(cut(&src(1)), ["b + N"]);
    let src = |count: u32| {
        format!(
            "module M {{
    in  b : u8
    in  c : bool
    out y : [u8; 2]
    comb {{
        y = [0, 0]
        for i in 0..{count} {{
            y[i] = (if c {{ b }} else {{ b + i }}) / 3
        }}
    }}
}}
"
        )
    };
    assert!(cut(&src(1)).is_empty());
    assert_eq!(cut(&src(2)), ["b + i"]);
}

// ═══ Uyarının çıkmadığı yerler ═════════════════════════════════════════

#[test]
fn a_form_that_v0_2_0_does_not_change_is_quiet() {
    for (out, body) in [
        // Somut hedefe yazılan seçim ve yardımın iki yolu.
        ("u16", "y = SUM"),
        ("u8", "y = SUM"),
        ("u16", "let v : u9 = SUM\n    y = v as u16"),
        ("u16", "let v : u8 = SUM\n    y = v as u16"),
        // Bugünkü SV zaten doğal genişlikteki değeri verir.
        ("u16", "y = SUM as u16"),
        ("u16", "y = SUM + w"),
        ("u16", "y = SUM / 3"),
        ("u16", "y = (SUM + z) as u16"),
        ("u16", "y = ((SUM / 3) * z) as u16"),
        // Yalnız kesilmeyen alt bitler okunur.
        ("u8", "y = SUM + z"),
        ("u8", "y = SUM as u8"),
        ("u8", "y = ~SUM"),
        ("u8", "y = SUM << 1"),
        ("u8", "y = (SUM & 15) / 3"),
        ("u8", "y = ((~SUM) & 15) / 3"),
        ("u9", "y = (if c { b } else { d - b }) & z"),
        ("bool", "y = SUM[3]"),
        ("bits<6>", "y = SUM[6:1]"),
        ("bits<2>", "y = SUM[1 +: 2]"),
        // Kolun değeri sığar ve okuyan genişliğe bağlı değildir.
        ("u8", "y = FITS / 3"),
        ("u16", "y = FITS >> 1"),
        ("bool", "y = FITS == 5"),
        ("bool", "y = FITS < K"),
        ("u8", "y = d >> FITS"),
        ("u16", "y = (FITS + z) as u16"),
        ("u8", "y = (if c { b } else { (a + b) >> 1 }) / 3"),
        ("u8", "y = (if c { b } else { (a + b) & 7 }) / 3"),
        // Hiçbir kol ortak genişlikten geniş değil.
        ("u16", "let v = if c { b } else { a }\n    y = v as u16"),
        ("u16", "let v = if c { b } else { 7 }\n    y = v as u16"),
        (
            "u16",
            "let v = if c { a + b } else { a - b }\n    y = v as u16",
        ),
    ] {
        assert!(arms(out, body).is_empty(), "{body}");
    }
    // `const` tam değerle hesaplanır.
    let constant = "const A : u8 = 200
const B : u8 = 100
const C : u16 = (if false { A } else { A + B }) as u16
const D : u8 = (if false { A } else { A + B }) / 3
";
    assert!(cut(constant).is_empty());
}

// ═══ Öteki geçiş uyarıları ═════════════════════════════════════════════

/// W2015 ve W2016 işlenenin yerinde, W2018 kolun yerindedir: ikisi de
/// doğruysa ikisi de kalır, aynı konumda iki uyarı çıkmaz. W2017 hedefe
/// yazılan kolundur, orada kesilen ortak genişlik yoktur.
#[test]
fn two_transition_warnings_never_share_a_place() {
    let transition = [
        ErrorCode::W2015,
        ErrorCode::W2016,
        ErrorCode::W2017,
        ErrorCode::W2018,
    ];
    for (out, body, expected) in [
        // Bölünen seçim 8 bite, kolu 9 bite kesilir.
        (
            "u8",
            "y = (if c { a + b } else { a * b }) / 3",
            &["W2015 if c { a + b } else { a * b }", "W2018 a * b"][..],
        ),
        // Koldaki çıkarmanın işleneni ve kolun kendisi.
        (
            "u32",
            "let v = if c { b } else { a * b - a }\n    y = v as u32",
            &["W2016 a * b", "W2018 a * b - a"],
        ),
        ("i12", "y = if c { t * s } else { 0 }", &["W2017 t * s"]),
        ("u8", "y = SUM / 3", &["W2018 a + b"]),
    ] {
        let src = module(out, body);
        let mut found: Vec<((u32, u32), String)> = diagnostics(&src)
            .iter()
            .filter(|d| transition.contains(&d.code))
            .map(|d| {
                let s = d.primary_span().expect("konum").span;
                let text = &src[s.start as usize..s.end as usize];
                ((s.start, s.end), format!("{} {text}", d.code.as_str()))
            })
            .collect();
        let texts: Vec<&str> = found.iter().map(|(_, t)| t.as_str()).collect();
        assert_eq!(texts, expected, "{body}");
        found.sort();
        found.dedup_by_key(|(span, _)| *span);
        assert_eq!(found.len(), expected.len(), "{body}: aynı konum");
    }
}

// ═══ tests/ui ve derlem ════════════════════════════════════════════════

fn fixture(name: &str) -> String {
    let path = shadow_corpus::repo_root().join("tests/ui").join(name);
    std::fs::read_to_string(&path)
        .expect("fikstür")
        .replace("\r\n", "\n")
}

#[test]
fn ui_802_the_warned_form_and_the_two_ways() {
    let src = fixture("fail/802_if_arm_cut_warning.volt");
    assert!(src.starts_with("//~ W2018"), "{src}");
    assert_eq!(cut(&src), ["a + b"]);
    assert!(cut(&fixture("pass/802_if_arm_explicit_width.volt")).is_empty());
}

/// `dir` altındaki `.volt` dosyaları (`target`, `build` ve noktalı dizinler
/// hariç), sıralı.
fn volt_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir).expect("dizin");
    let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() {
            if name != "target" && name != "build" && !name.starts_with('.') {
                volt_files(&path, out);
            }
        } else if name.ends_with(".volt") {
            out.push(path);
        }
    }
}

/// Bir birimin W2018 sayısı, `volt check`'in anlamsal aşamalarıyla.
fn unit_count(main: &Path) -> usize {
    let Ok(unit) = volt_hir::unit_load::load_unit(main) else {
        return 0;
    };
    if shadow_corpus::has_error(&unit.parsed.diagnostics)
        || shadow_corpus::has_error(&unit.diagnostics)
    {
        return 0;
    }
    let imports = volt_hir::check_imports(&unit.parsed.ast, &unit.info);
    volt_hir::analyze_unit(&unit.parsed.ast, &imports.scopes)
        .diagnostics
        .iter()
        .filter(|d| d.code == ErrorCode::W2018)
        .count()
}

/// Derlemde W2018 alan dosyalar ve uyarı sayısı (ADR-0198 "Doğrulama").
/// Örnekler, şablonlar ve kitap uyarısızdır.
#[test]
fn the_corpus_warns_in_these_files_and_nowhere_else() {
    let mut files = Vec::new();
    for dir in ["examples", "tests", "templates", "demo", "crates"] {
        volt_files(&shadow_corpus::repo_root().join(dir), &mut files);
    }
    let mut hits = Vec::new();
    for file in &files {
        let count = unit_count(file);
        if count > 0 {
            hits.push(format!("{} {count}", shadow_corpus::display_name(file)));
        }
    }
    let work = std::env::temp_dir().join(format!("volt-armcut-book-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    let mut in_book = 0;
    let blocks = shadow_corpus::book_blocks(&work, &mut |main| in_book += unit_count(main));
    let _ = std::fs::remove_dir_all(&work);
    assert!(
        files.len() > 1000 && blocks > 20,
        "{} {blocks}",
        files.len()
    );
    assert_eq!(in_book, 0);
    assert_eq!(
        hits,
        [
            "tests/fixtures/parity/mx12_block_let_and_match_ok.volt 1",
            "tests/ui/fail/802_if_arm_cut_warning.volt 1",
        ]
    );
}

// ═══ Değerler ══════════════════════════════════════════════════════════

/// ADR-0198'in tablosu ve yardımın iki yolu, a = 255, b = 200, c = false:
/// a + b = 455 = 256 + 199, a * b = 51000 = 199 · 256 + 56 (9 bitte 312),
/// 199 / 3 = 66, 199 % 7 = 3, 0 - 200 = -200: 8 bitte 56, 9 bitte 312.
/// `-` ve `~`: b = 0, c = true, z = 1 iken 0 - 1, 9 bitte 511; 10 bitte
/// 1023. c = false iken ~4, 8 bitte 251, 9 bitte 507.
#[test]
fn todays_values_and_the_values_of_the_two_ways_in_simulation() {
    if tools::require(tools::Tool::Verilator).is_none() {
        return;
    }
    let forms: [(&str, &str, u32); 25] = [
        ("let v = SUM", "v as u32", 199),
        ("let v = match k { 0 => b, _ => a + b }", "v as u32", 199),
        ("let v = if c { b } else { a * b }", "v as u32", 56),
        ("let v = if c { a + b } else { a * b }", "v as u32", 312),
        ("", "SUM >> 1", 99),
        ("let v : u8 = SUM / 3", "v as u32", 66),
        ("let v : u8 = SUM % 7", "v as u32", 3),
        ("", "(if c { b } else { d - b }) as u32", 56),
        // Uyarısız: bugün de doğal genişlikteki değer.
        ("", "SUM as u32", 455),
        ("", "SUM + (w as u32)", 455),
        ("let v : u16 = SUM / 3", "v as u32", 151),
        ("let v : u16 = SUM % 7", "v as u32", 0),
        // Yardımın iki yolu.
        ("let v : u9 = SUM", "v as u32", 455),
        ("let v : u8 = SUM", "v as u32", 199),
        ("let v : u16 = if c { b } else { a * b }", "v as u32", 51000),
        ("let v : u9 = if c { b } else { d - b }", "v as u32", 312),
        // Genişliği okuyanlar: bugün, sonra yardımın iki yolu.
        ("", "(~FITS) as u32", 251),
        ("let v : u9 = FITS", "(~v) as u32", 507),
        ("let v : u8 = FITS", "(~v) as u32", 251),
        ("", "((if e { d } else { K + 1 }) - z) as u32", 511),
        // `as` altındaki bölme: 312 / 3; 8 bitlik `let` 56 / 3 verirdi.
        (
            "",
            "((if c { a + b } else { a * b }) / 3) as u8 as u32",
            104,
        ),
        (
            "let v : u9 = if c { a + b } else { a * b }",
            "(v / 3) as u8 as u32",
            104,
        ),
        (
            "let v : u8 = if c { a + b } else { a * b }",
            "(v / 3) as u8 as u32",
            18,
        ),
        (
            "let v : u10 = (if e { d } else { K + 1 }) - z",
            "v as u32",
            1023,
        ),
        (
            "let v : u9 = (if e { d } else { K + 1 }) - z",
            "v as u32",
            511,
        ),
    ];
    let mut src = format!("const K : u8 = 3\n\nmodule Table {{\n{PORTS}");
    for i in 0..forms.len() {
        src += &format!("    out y{i} : u32\n");
    }
    let expand = |text: &str| {
        text.replace("SUM", "(if c { b } else { a + b })")
            .replace("FITS", "(if c { b } else { K + 1 })")
    };
    for (i, (named, read, _)) in forms.iter().enumerate() {
        let name = format!("v{i}");
        let own = |text: &str| {
            expand(text)
                .replace("let v ", &format!("let {name} "))
                .replace("v as", &format!("{name} as"))
                .replace("(v /", &format!("({name} /"))
                .replace("~v", &format!("~{name}"))
        };
        src += &format!("    {}\n    y{i} = {}\n", own(named), own(read));
    }
    src +=
        "}\n\ntest \"table\" {\n    let dut = Table { };\n    dut.a = 255;\n    dut.b = 200;\n    \
            dut.d = 0;\n    dut.z = 1;\n    dut.w = 0;\n    dut.k = 1;\n    dut.c = false;\n    \
            dut.e = true;\n    step(1);\n";
    for (i, (_, _, value)) in forms.iter().enumerate() {
        src += &format!("    assert_eq(dut.y{i}, {value});\n");
    }
    src += "}\n";
    let dir = std::env::temp_dir().join(format!("volt-armcut-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    std::fs::write(dir.join("table_test.volt"), &src).expect("yaz");
    let output = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1")
        .current_dir(&dir)
        .args(["test", "table_test.volt", "--target-dir", "build"])
        .output()
        .expect("volt test");
    let _ = std::fs::remove_dir_all(&dir);
    let out = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(0), "{out}\n{src}");
    assert!(out.contains("test result: ok. 1 passed; 0 failed"), "{out}");
}

/// Bir `as`'ın kaynağında "bugünkü değeri korur" genişliği SV'nin
/// yazdığı genişliktir, `as`'ınki değil (#792): bölünenin bir biti
/// yitecekse kaynak doğal genişliğinde yazılır. Değerleri
/// `todays_values_and_the_values_of_the_two_ways_in_simulation` ölçer.
#[test]
fn the_width_that_keeps_todays_value_is_the_one_the_sv_uses() {
    for (out, body, today) in [
        // 9 bit: 8 bitlik `let` a + b'nin üst bitini yitirir.
        (
            "u8",
            "y = ((if c { a + b } else { a * b }) / 3) as u8",
            "u9",
        ),
        ("u8", "y = ((SUM + z) / 3) as u8", "u9"),
        // Çarpım 16 bitliktir; `as u9`'da ise 9 bitte yazılır.
        ("u8", "y = ((SUM / 3) * z) as u8", "u16"),
        (
            "u9",
            "y = (((if c { b } else { a * b }) / 3) * z) as u9",
            "u9",
        ),
        // Kesen, öteki bölmedir: ağacın tamamı doğal genişliktedir.
        (
            "u9",
            "y = (((if c { b } else { a * b }) / 3) * ((a * d) / 3)) as u9",
            "u16",
        ),
        // `-x` esnemez, i9'dur: `let v : i8 = -(…)` derlenmez.
        ("i8", "y = (-(if c { s } else { s + r })) as i8", "i9"),
    ] {
        let d = only(&module(out, body));
        let keeps = format!("'let v : {today} = …' keeps today's value");
        assert!(help(&d).contains(&keeps), "{body}: {}", help(&d));
    }
}

/// Kolunda Trit çarpımı olan seçimde yardım bugünkü değeri koruyan bir
/// genişlik söylemez: SV seçimi çarpımın genişliğinde (16 bit) hesaplar,
/// `as i9` onun 9 bitini okur, 8 bitlik `let` bir bit yitirirdi. v0.2.0'ın
/// değerini veren yol kalır. Çarpım kolun dışındaysa iki yol da yazılır.
#[test]
fn a_trit_product_in_an_arm_leaves_the_v0_2_0_way_alone_in_the_help() {
    for (out, body) in [
        ("i9", "y = (if c { s } else { t * (s * r) }) as i9"),
        ("i9", "y = (match k { 0 => s, _ => t * (s * r) }) as i9"),
        ("i16", "y = ((if c { s } else { t * (s * r) }) + q) as i16"),
        ("i9", "y = (if c { s } else { (t * (s * r)) >> 1 }) as i9"),
    ] {
        let d = only(&module(out, body));
        assert!(
            help(&d).contains("gives the v0.2.0 value now"),
            "{body}: {}",
            help(&d)
        );
        assert!(!help(&d).contains("today"), "{body}: {}", help(&d));
    }
    let d = only(&module(
        "i16",
        "y = ((if c { s } else { s * r }) + (t * q)) as i16",
    ));
    assert!(help(&d).contains("keeps today's value"), "{}", help(&d));
}

/// Türkçe ileti ve yardım aynı sayıları taşır.
#[test]
fn the_turkish_message_carries_the_same_widths() {
    let dir = std::env::temp_dir().join(format!("volt-armcut-tr-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    let file = dir.join("m.volt");
    std::fs::write(&file, module("u16", "let v = SUM\n    y = v as u16")).expect("yaz");
    let output = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_LANG", "tr")
        .env("NO_COLOR", "1")
        .arg("check")
        .arg(&file)
        .output()
        .expect("volt check");
    let _ = std::fs::remove_dir_all(&dir);
    let out = String::from_utf8_lossy(&output.stderr).into_owned()
        + &String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(
        out.contains("W2018") && out.contains("doğal genişliği 9"),
        "{out}"
    );
    assert!(
        out.contains("'let v : u9 = …'") && out.contains("'let v : u8 = …'"),
        "{out}"
    );
}
