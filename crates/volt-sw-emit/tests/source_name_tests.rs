//! Kaynak dosya adı C, Rust ve Markdown çıktısından kod ya da satır olarak
//! çıkamaz; JSON onu veri olarak taşır (#755).

use volt_ast::mmio::RegMap;
use volt_span::FileId;
use volt_sw_emit::{emit_c, emit_json, emit_markdown, emit_rust, EmitOpts};

const DESIGN: &str = "@mmio(base = 0x0000_0100, bus = AXI4Lite)\nmodule R {\n    \
    in clk : clock\n    out o : bool\n    \
    @reg(offset = 0x00, access = ReadWrite)\n    \
    c : { e : bool, @reserved : bits<31> }\n    o = regs.c.e\n}\n";

const HOSTILE: &[&str] = &[
    "a\nint injected;\n#pragma x.volt",
    "a\rint injected;",
    "a\u{2028}int injected;",
    "a\0b.volt",
    "a\\",
    "a\\ ",
    "a??/",
    "a*/ int injected; /*.volt",
];

fn map() -> RegMap {
    let parsed = volt_syntax::parser::parse(FileId(0), DESIGN);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.error_codes());
    parsed.regmaps.into_iter().next().expect("harita")
}

fn opts(source: &str) -> EmitOpts {
    EmitOpts {
        source: source.into(),
        version: "0.1.0".into(),
    }
}

/// C99'un ilk çeviri aşamaları: üçlü karakter, satır birleştirme (GCC
/// `\` ile satır sonu arasındaki boşluğu da atlar), sonra yorumlar. Tek
/// `\r` de satır sonudur.
fn c_code(text: &str) -> String {
    let text = text.replace("??/", "\\").replace('\r', "\n");
    let mut joined = String::new();
    for line in text.split_inclusive('\n') {
        match line.trim_end().strip_suffix('\\') {
            Some(head) => joined.push_str(head),
            None => joined.push_str(line),
        }
    }
    let mut out = String::new();
    let mut rest = joined.as_str();
    while let Some(at) = rest.find("//").into_iter().chain(rest.find("/*")).min() {
        out.push_str(&rest[..at]);
        let block = rest[at..].starts_with("/*");
        let end = if block { "*/" } else { "\n" };
        let body = &rest[at + 2..];
        let stop = body.find(end).expect("yorumun sonu");
        rest = &body[stop + if block { 2 } else { 0 }..];
    }
    out.push_str(rest);
    out
}

#[test]
fn a_source_name_stays_inside_the_c_comments() {
    let plain = emit_c(&map(), &opts("a.volt"));
    for name in HOSTILE {
        let hostile = emit_c(&map(), &opts(name));
        assert_eq!(c_code(&plain), c_code(&hostile), "{name:?}\n{hostile}");
        assert_eq!(plain.lines().count(), hostile.lines().count(), "{name:?}");
    }
}

/// `rustc` yorumda tek `\r`'yi ve yazı yönü denetimini de reddeder: ham
/// denetim karakteri hiç kalmaz.
#[test]
fn a_source_name_stays_inside_the_rust_comments() {
    let code = |t: &str| {
        t.lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let plain = emit_rust(&map(), &opts("a.volt"));
    for name in HOSTILE.iter().chain(&["a\u{202e}b.volt"]) {
        let hostile = emit_rust(&map(), &opts(name));
        assert_eq!(code(&plain), code(&hostile), "{name:?}\n{hostile}");
        assert!(
            !hostile.contains(['\r', '\0', '\u{2028}', '\u{202e}']),
            "{name:?}"
        );
    }
}

#[test]
fn a_source_name_stays_on_its_markdown_line() {
    let plain = emit_markdown(&map(), &opts("a.volt"));
    let hostile = emit_markdown(&map(), &opts("a\n\n# injected.volt"));
    assert_eq!(plain.lines().count(), hostile.lines().count(), "{hostile}");
    assert!(hostile.contains("- Source: `a\\n\\n# injected.volt` "));
}

/// JSON adı veri olarak verir: okuyan özgün adı geri alır.
#[test]
fn the_json_map_keeps_the_real_name() {
    for name in HOSTILE {
        let v: serde_json::Value =
            serde_json::from_str(&emit_json(&map(), &opts(name))).expect("JSON");
        assert_eq!(v["source"], *name);
    }
}

#[test]
fn an_ordinary_source_name_is_written_as_it_is() {
    for name in ["ölçüm dosyası.volt", "src\\a.volt"] {
        for emit in [emit_c, emit_rust, emit_markdown] {
            assert_eq!(
                emit(&map(), &opts(name)),
                emit(&map(), &opts("a.volt")).replace("a.volt", name)
            );
        }
    }
}
