//! Kaynak dosya adı üretilen SV, C++, `.sby` ve GTKWave dosyalarından kod
//! ya da satır olarak çıkamaz (#755).

mod typed;

use crate::typed::emit_full;
use volt_span::FileId;
use volt_sv_emit::{
    gtkw_text, run_testbench_cpp, sby_config_tasks, test_testbench_cpp, SbyExterns, SbyOptions,
    SbyTask, SimPort, SvaMode, TbAssertKind, TbStep, TbTest, TbValue, WaveSession,
};

/// Adı yazan her yorumu üreten tasarım: modül başlığı, `invariant`
/// yorumu, otomatik sayaç kontratı ve açılan fn çağrısı.
const DESIGN: &str = "fn inc(a: u8) -> u8 { a + 1 }\n\
    module M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    \
    reg r : u4 = 0\n    on clk { if r == 9 { r <= 0 } else { r <= r + 1 } }\n    \
    invariant: r <= 9\n    y = inc(a)\n}\n";

const HOSTILE: &[&str] = &[
    "a\nint injected;\n`define X\n.volt",
    "a\rint injected;",
    "a\0b.volt",
    "a\\",
    "a*/ int injected; /*.volt",
];

/// `(birleşik SV + modül SV'leri + .sva'lar)`.
fn texts(name: &str, mode: SvaMode) -> Vec<String> {
    let parsed = volt_syntax::parse(FileId(0), DESIGN);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.error_codes());
    let out = emit_full(&parsed.ast, name, DESIGN, mode);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let mut all = vec![out.sv];
    all.extend(out.modules.into_iter().map(|m| m.sv));
    all.extend(out.sva_files.into_iter().map(|f| f.content));
    all
}

/// Yorum satırları dışındaki satırlar.
fn code(text: &str) -> Vec<&str> {
    text.split(['\n', '\r'])
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect()
}

#[test]
fn a_source_name_stays_inside_the_sv_comments() {
    for mode in [
        SvaMode::None,
        SvaMode::Separate,
        SvaMode::Inline,
        SvaMode::Immediate,
        SvaMode::Simulation,
    ] {
        let plain = texts("a.volt", mode);
        for name in HOSTILE {
            let hostile = texts(name, mode);
            assert_eq!(plain.len(), hostile.len());
            for (p, h) in plain.iter().zip(&hostile) {
                assert_eq!(code(p), code(h), "{name:?}\n{h}");
                assert_eq!(p.lines().count(), h.lines().count(), "{name:?}\n{h}");
                assert!(!h.contains('\0'), "{name:?}");
            }
        }
    }
}

/// Olağan adın geçtiği her satır adı olduğu gibi taşır: kaçış yok.
#[test]
fn an_ordinary_source_name_is_written_as_it_is() {
    for name in ["ölçüm dosyası.volt", "src\\a.volt"] {
        for mode in [
            SvaMode::None,
            SvaMode::Separate,
            SvaMode::Inline,
            SvaMode::Immediate,
            SvaMode::Simulation,
        ] {
            let plain: Vec<String> = texts("a.volt", mode)
                .iter()
                .map(|t| t.replace("a.volt", name))
                .collect();
            assert_eq!(texts(name, mode), plain);
        }
    }
}

fn ports() -> Vec<SimPort> {
    vec![SimPort {
        name: "clk".into(),
        is_input: true,
        is_clock: true,
        reset: None,
        bits: Some(1),
    }]
}

/// C++ metninde dize literali satır sonu taşıyamaz; testin konumu
/// rapora kaçırılmış biçimiyle basılır (`\` C++'ta ikilenir).
#[test]
fn a_test_file_name_cannot_break_the_cpp_string_of_an_assert() {
    let cpp = |name: &str| {
        test_testbench_cpp(
            "M",
            &ports(),
            &[TbTest {
                name: "t".into(),
                steps: vec![TbStep::Assert {
                    kind: TbAssertKind::Eq,
                    left: TbValue::Lit(1),
                    right: TbValue::Lit(2),
                    loc: format!("{name}:5"),
                }],
            }],
        )
    };
    let plain = cpp("a.volt");
    let hostile = cpp("a\n\"); int injected; (\".volt");
    assert_eq!(plain.lines().count(), hostile.lines().count(), "{hostile}");
    assert!(
        hostile.contains(r#"assert_eq a\\n\"); int injected; (\".volt:5 left"#),
        "{hostile}"
    );
}

/// `volt run --vcd` yolu C++ dize literalidir: `"`, `\` ve denetim
/// karakterleri C++ kaçışıyla yazılır, açılan dosya aynı dosyadır.
#[test]
fn a_vcd_path_is_a_cpp_string_literal() {
    let cpp = |vcd: &str| run_testbench_cpp("M", &ports(), 3, Some(vcd));
    assert!(cpp("çıktı dizini/w.vcd").contains("vcd.open(\"çıktı dizini/w.vcd\");"));
    // Sekizlik kaçış üç hanelidir: ardından gelen rakam ona katılmaz.
    assert!(cpp("a\n1\"b\\c.vcd").contains(r#"vcd.open("a\0121\"b\\c.vcd");"#));
}

/// `@source`'taki ad `.sby`'ye satır ekleyemez.
#[test]
fn an_extern_file_name_cannot_add_a_line_to_the_sby_file() {
    let sby = |name: &str| {
        let externs = SbyExterns {
            sources: vec![format!("extern_{name}.sv")],
            include_dirs: vec![format!("inc_{name}")],
            files: vec![format!("{name}.hex"), format!("d/{name}.svh")],
        };
        let task = SbyTask {
            name: "m".into(),
            top: "M".into(),
            multiclock: false,
            sub_defines: Vec::new(),
        };
        sby_config_tasks(&[task], "m.sv", &externs, &SbyOptions::default())
    };
    let hostile = sby("a\nshell injected\n");
    assert_eq!(
        sby("a").lines().count(),
        hostile.lines().count(),
        "{hostile}"
    );
    assert!(sby("é").contains("read_verilog -sv -noassert -noassume -Iinc_é extern_é.sv\n"));
    assert!(sby("é").contains("\nextern_é.sv\né.hex\nd/é.svh d/é.svh\nm.sv\n"));
}

/// İz yolu `.gtkw`'ye satır ekleyemez.
#[test]
fn a_vcd_path_cannot_add_a_line_to_the_gtkwave_session() {
    let session = WaveSession {
        tables: Vec::new(),
        traces: Vec::new(),
    };
    let text = gtkw_text(&session, "a\n[timestart] 5\n.vcd", &[]);
    assert_eq!(text.lines().count(), 2, "{text}");
    assert!(gtkw_text(&session, "çıktı/a.vcd", &[]).ends_with("[dumpfile] \"çıktı/a.vcd\"\n"));
}
