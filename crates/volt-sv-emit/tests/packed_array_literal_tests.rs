//! Paketlenmiş diziye yazılan dizi literalinin biçimi (#135; ADR-0179).
//!
//! Dizi portu, dizi teli ve struct'ın dizi alanı paketlenmiş vektördür
//! (ADR-0056, ADR-0077): liste literali `{xN-1, ..., x0}`, tekrar literali
//! `{N{v}}` yazılır; eleman, eleman tipine yazılan değerdir (ADR-0175).
//! Dizi register'ı unpacked'tır ve atama desenini korur (ADR-0035). Metin
//! karşılaştırmaları bu ADR'lerin tanımladığı biçimdir; değerler
//! Verilator'da `crates/volt-driver/tests/packed_array_literal_tests.rs` ve
//! `tests/real_bugs/135_packed_array_literal.volt` ile ölçülür.

mod typed;

use crate::typed::emit;
use volt_span::FileId;

fn sv(src: &str) -> String {
    let parsed = volt_syntax::parser::parse(FileId(0), src);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.error_codes());
    let out = emit(&parsed.ast, "test.volt");
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    out.sv
}

/// `out` satırı içerir ve hiçbir yerinde atama deseni yoktur.
fn packed(out: &str, line: &str) {
    assert!(out.contains(line), "beklenen satır yok: {line}\n{out}");
    assert!(!out.contains("'{"), "atama deseni kalmış:\n{out}");
}

// ═══ Atama: çıkış portu, tel, comb ═══════════════════════════════════════

#[test]
fn a_list_assigned_to_an_array_port_puts_element_zero_in_the_low_bits() {
    let out = sv("module M {
    in  a : u8
    in  b : u8
    out o : [u8; 3]
    o = [a, b, 7]
}
");
    packed(&out, "assign o = {8'd7, b, a};");
}

#[test]
fn a_repeat_assigned_to_an_array_wire_is_a_replication() {
    let out = sv("module M {
    in  x : bool
    out y : bool
    wire w : [bool; 4]
    w = [x; 4]
    y = w[3]
}
");
    packed(&out, "assign w = {4{x}};");
}

/// Bağlam elemanın tipidir, bütün vektör değil: dar eleman 12 bite
/// genişler (24'e değil), kaydırma kendi genişliğinde yalıtılır.
#[test]
fn an_element_is_widened_to_the_element_type() {
    let out = sv("module M {
    in  a : u8
    out l : [u12; 2]
    out r : [u12; 2]
    l = [a, a << 4]
    r = [a; 2]
}
");
    packed(&out, "assign l = {12'($unsigned(a << 4)), 12'(a)};");
    packed(&out, "assign r = {2{12'(a)}};");
}

#[test]
fn a_literal_in_a_comb_block_is_a_concatenation() {
    let out = sv("module M {
    in  a : u8
    in  b : u8
    out o : [u8; 2]
    comb {
        o = [a, b]
    }
}
");
    packed(&out, "o = {b, a};");
}

// ═══ Koşullu değerin kolları ═════════════════════════════════════════════

#[test]
fn the_literals_of_nested_conditional_arms_are_concatenations() {
    let out = sv("module M {
    in  a : u8
    in  b : u8
    in  c : bool
    in  d : bool
    out o : [u8; 2]
    o = if c { [a, b] } else if d { [b, a] } else { [a; 2] }
}
");
    packed(&out, "assign o = c ? {b, a} : (d ? {a, b} : {2{a}});");
}

#[test]
fn the_literals_of_match_arms_are_concatenations() {
    let out = sv("module M {
    in  a : u8
    in  b : u8
    in  s : u2
    out o : [u8; 2]
    o = match s { 0 => [a, b], _ => [b; 2] }
}
");
    packed(&out, "2'd0: o = {b, a};");
    packed(&out, "default: o = {2{b}};");
}

// ═══ Çocuğun dizi portu ve struct'ın dizi alanı ══════════════════════════

#[test]
fn a_literal_bound_to_a_childs_array_port_is_a_concatenation() {
    let out = sv("module C {
    in  v : [u8; 2]
    out q : u8
    q = v[0]
}
module M {
    in  a : u8
    in  b : u8
    out q : u8
    let c = C { v: [a, b] }
    q = c.q
}
");
    packed(&out, ".v({b, a}),");
}

#[test]
fn a_conditional_literal_in_the_vector_of_a_struct_is_a_concatenation() {
    let out = sv("struct P {
    t : u4
    v : [u8; 2]
}
module M {
    in  clk : clock
    in  a   : u8
    in  b   : u8
    in  c   : bool
    out q   : u8
    let f = SyncFifo<P, 2> { clk: clk, wr_data: P { t: 3, v: if c { [a, b] } else { [b; 2] } }, wr_en: true, rd_en: true }
    q = f.rd_data.v[0]
}
");
    packed(&out, "c ? {b, a} : {2{b}}");
}

#[test]
fn the_packed_field_of_a_struct_register_takes_concatenations() {
    let out = sv("const SEL : bool = true
struct P {
    t : u4
    v : [u8; 2]
}
module M {
    in  clk : clock
    in  a   : u8
    in  b   : u8
    out q   : u8
    out t   : u4
    reg r : P = P { t: 0, v: if SEL { [1, 2] } else { [3; 2] } }
    on clk {
        r.v <= [a, b]
    }
    q = r.v[0]
    t = r.t
}
");
    packed(&out, "{8'd2, 8'd1} : {2{8'd3}};");
    packed(&out, "r_v <= {b, a};");
}

// ═══ Dizi register'ı: unpacked, atama deseni (ADR-0035) ══════════════════

#[test]
fn an_array_register_keeps_the_assignment_pattern() {
    let out = sv("module M {
    in  clk : clock
    in  a   : u8
    in  b   : u8
    in  c   : bool
    out q   : u8
    reg r : [u8; 2] = [1, 2]
    on clk {
        if c {
            r <= [a, b]
        } else {
            r <= [a; 2]
        }
    }
    q = r[0]
}
");
    for line in [
        "r[0] <= 8'd1;",
        "r[1] <= 8'd2;",
        "r <= '{a, b};",
        "r <= '{default: a};",
    ] {
        assert!(out.contains(line), "beklenen satır yok: {line}\n{out}");
    }
}
