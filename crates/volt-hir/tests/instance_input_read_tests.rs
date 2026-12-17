//! #218: bir kullanıcı modülü örneğinin GİRİŞ portu alan erişimiyle okunmaz
//! (E1009), yerleşik primitifteki gibi (ADR-0027). 0.1.20 tanı vermiyor,
//! SV'de bildirilmemiş bir ad (`s_x`) yazıyordu.

use volt_diagnostics::Diagnostic;
use volt_hir::analyze;
use volt_syntax::{parse, FileId};

const SUB: &str = "module Sub { in x : u8 in v : [u8; 4] out y : u8 y = x ^ v[0] }\n";

fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "kaynak ayrışmalı: {:?}",
        parsed.error_codes()
    );
    analyze(&parsed.ast).diagnostics
}

fn errors(src: &str) -> Vec<String> {
    diagnostics(src)
        .iter()
        .map(|d| d.code.as_str().to_string())
        .filter(|c| c.starts_with('E'))
        .collect()
}

/// `Sub`'ı örnekleyen modül; `body` örnekten sonraki deyimler.
fn top(out: &str, body: &str) -> String {
    format!(
        "{SUB}fn flip(a : u8) -> u8 {{ a ^ 1 }}\n\
         module Top {{\n    in clk : clock\n    in a : u8\n    in c : bool\n    in i : u3\n    \
         in v : [u8; 4]\n    out o : {out}\n    let s = Sub {{ x: a, v: v }}\n    {body}\n}}\n"
    )
}

/// Okumanın her konumu aynı koddur; kod bir kez çıkar.
#[test]
fn every_read_position_of_an_input_port_is_e1009() {
    for (out, body) in [
        ("u8", "o = s.x"),
        ("bool", "o = s.x[2]"),
        ("bool", "o = s.x[i]"),
        ("bits<4>", "o = s.x[3:0]"),
        ("u8", "o = s.v[1]"),
        ("u8", "o = s.x ^ s.y"),
        ("u8", "o = if c { s.x } else { s.y }"),
        ("bool", "o = if s.x == 3 { c } else { !c }"),
        ("u8", "o = match c { true => s.x, _ => s.y }"),
        ("u8", "o = match s.x { 0 => 1, _ => a }"),
        ("u8", "o = flip(s.x)"),
        ("u8", "let t = s.x\n    o = t"),
        ("u8", "comb { o = s.x }"),
        ("u8", "reg r : u8 = 0\n    on clk { r <= s.x }\n    o = r"),
        ("u8", "let t = Sub { x: s.x, v: v }\n    o = t.y"),
    ] {
        assert_eq!(errors(&top(out, body)), ["E1009"], "{body}");
    }
}

/// İleti, etiket ve help yerleşik primitifinkiyle aynı düzendedir; konum
/// port adıdır.
#[test]
fn the_message_has_the_layout_of_the_built_in_primitive() {
    let src = top("u8", "o = s.x");
    let found = diagnostics(&src);
    let user = found
        .iter()
        .find(|d| d.code.as_str() == "E1009")
        .expect("E1009");
    let prim = diagnostics(
        "module Top { in clk : clock in a : u8 in w : bool out o : u8 out p : u8\n\
         let s = SyncFifo<u8, 4> { clk: clk, wr_en: w, wr_data: a, rd_en: w }\n\
         o = s.rd_data p = s.wr_data }\n",
    );
    let prim = prim
        .iter()
        .find(|d| d.code.as_str() == "E1009")
        .expect("E1009");
    assert_eq!(
        user.message,
        prim.message
            .replace("wr_data", "x")
            .replace("SyncFifo", "Sub")
    );
    assert_eq!(user.help, prim.help);
    let span = user.primary_span().expect("konum").span;
    assert_eq!(&src[span.start as usize..span.end as usize], "x");
    let before = &src[..span.start as usize];
    assert!(before.ends_with("o = s."), "{before}");
}

/// Generic, `extern` ve `for` içindeki örnek de kullanıcı örneğidir.
#[test]
fn generic_extern_and_loop_instances_are_checked_too() {
    for src in [
        "module G<const N : u32> { in x : u8 out y : u8 y = x ^ N }\n\
         module Top { in a : u8 out o : u8 let s = G<3> { x: a } o = s.x ^ s.y }\n",
        "@source(\"x.sv\")\nextern module Ext { in x : u8 out y : u8 }\n\
         module Top { in a : u8 out o : u8 let s = Ext { x: a } o = s.x ^ s.y }\n",
    ] {
        assert_eq!(errors(src), ["E1009"], "{src}");
    }
    // Döngünün her yinelemesi kendi örneğidir.
    let looped = "module G { in x : u8 out y : u8 y = x ^ 1 }\n\
         module Top { in a : [u8; 2] out o : [u8; 2]\n\
         for i in 0..2 { let s = G { x: a[i] } o[i] = s.x } }\n";
    let found = errors(looped);
    assert!(!found.is_empty(), "{found:?}");
    assert!(found.iter().all(|c| c == "E1009"), "{found:?}");
}

/// Çıkış okuması, girişin bağlanması ve bilinmeyen port değişmez.
#[test]
fn output_reads_bindings_and_unknown_ports_are_unchanged() {
    for (out, body) in [
        ("u8", "o = s.y"),
        ("bool", "o = s.y[i]"),
        ("u8", "o = if c { s.y } else { a }"),
        ("u8", "o = flip(s.y)"),
        ("u8", "let t = Sub { x: s.y, v: v }\n    o = t.y"),
    ] {
        assert_eq!(errors(&top(out, body)), Vec::<String>::new(), "{body}");
    }
    let found = diagnostics(&top("u8", "o = s.xx"));
    let unknown = found
        .iter()
        .find(|d| d.code.as_str() == "E1009")
        .expect("E1009");
    assert!(
        unknown.message.contains("has no port 'xx'"),
        "{}",
        unknown.message
    );
}

// ═══ #719: çift yönlü port ═════════════════════════════════════════════

/// `inout` ve `opendrain` portu olan modül; `pad` ona bağlanır.
fn bidirectional(kind: &str, ty: &str, out: &str, body: &str) -> String {
    format!(
        "module Bi {{ {kind} q : {ty} out y : {ty} y = q }}\n\
         fn flip(a : u8) -> u8 {{ a ^ 1 }}\n\
         module Top {{\n    {kind} pad : {ty}\n    in c : bool\n    in i : u3\n    \
         out o : {out}\n    let s = Bi {{ q: pad }}\n    {body}\n}}\n"
    )
}

/// #719: örneğin çift yönlü portunu alan erişimiyle okumak da E1009'dur.
/// Örneğin `<örnek>_<port>` teli yoktur (ADR-0051, sv-mapping §17); 0.1.21
/// tanı vermiyor, SV'de bildirilmemiş `s_q` yazıyordu. Okumanın her
/// konumu aynı koddur.
#[test]
fn every_read_position_of_a_bidirectional_port_is_e1009() {
    for (out, body) in [
        ("u8", "o = s.q"),
        ("bool", "o = s.q[i]"),
        ("bits<4>", "o = s.q[3:0]"),
        ("u8", "o = s.q ^ s.y"),
        ("u8", "o = if c { s.q } else { s.y }"),
        ("u8", "o = match c { true => s.q, _ => s.y }"),
        ("u8", "o = flip(s.q)"),
        ("u8", "let t = s.q\n    o = t"),
        ("u8", "comb { o = s.q }"),
    ] {
        assert_eq!(
            errors(&bidirectional("inout", "u8", out, body)),
            ["E1009"],
            "{body}"
        );
    }
    for body in ["o = s.q", "o = !s.q", "o = if c { s.q } else { s.y }"] {
        assert_eq!(
            errors(&bidirectional("opendrain", "bool", "bool", body)),
            ["E1009"],
            "{body}"
        );
    }
}

/// İleti girişinkiyle aynı düzendedir, port türünü söyler; konum port
/// adıdır. Help bağlı ağı okumayı anlatır; makine önerisi yoktur (bağlı
/// ağı okumak o ağın W3007'sini yeniden verir).
#[test]
fn the_bidirectional_read_names_its_kind_and_the_bound_net() {
    for (kind, ty) in [("inout", "u8"), ("opendrain", "bool")] {
        let src = bidirectional(kind, ty, ty, "o = s.q");
        let found = diagnostics(&src);
        let d = found
            .iter()
            .find(|d| d.code.as_str() == "E1009")
            .expect("E1009");
        assert_eq!(
            d.message,
            format!("{kind} port 'q' of 'Bi' cannot be read via field access")
        );
        assert_eq!(
            d.help.as_deref(),
            Some("a bidirectional port is the net bound to it in the instance literal ('q: <net>'); read that net directly")
        );
        assert!(d.suggestions.is_empty(), "{:?}", d.suggestions);
        let span = d.primary_span().expect("konum").span;
        assert_eq!(&src[span.start as usize..span.end as usize], "q");
        assert!(src[..span.start as usize].ends_with("o = s."));
    }
}

/// Çift yönlü portun bağlanması ve çıkışın okunması değişmez.
#[test]
fn binding_a_bidirectional_port_and_reading_an_output_are_unchanged() {
    for body in ["o = s.y", "o = s.y ^ 1", "o = flip(s.y)"] {
        assert_eq!(
            errors(&bidirectional("inout", "u8", "u8", body)),
            Vec::<String>::new(),
            "{body}"
        );
    }
}
