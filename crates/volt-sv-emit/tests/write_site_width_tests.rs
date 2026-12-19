//! Hedefe yazılan değer her yazma yerinde yalıtılır (#686, #687, #689;
//! ADR-0175).
//!
//! Daha geniş bir hedefe yazılan değer kendi genişliğinde hesaplanır, sonra
//! genişletilir. Biçimi ADR-0106 §6 tanımlar: değeri bağlama göre değişen
//! ifade (kaydırma, `~`) `W'($unsigned(...))` / `W'($signed(...))`, atom
//! `W'(...)`; ADR-0175 bu biçimi atama dışındaki yazma yerlerine de
//! uygular: yerleşik primitifin girişi, register'ın reset değeri, dizi
//! literalinin elemanı, struct'ın paketlenmiş vektörünün alanı. Buradaki
//! metin karşılaştırmaları bu iki ADR'nin tanımladığı biçimdir; değerler
//! Verilator'da `crates/volt-driver/tests/wide_target_write_tests.rs` ve
//! `tests/real_bugs/686_*.volt`, `687_*.volt` ile ölçülür.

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

fn has(out: &str, line: &str) {
    assert!(out.contains(line), "beklenen satır yok: {line}\n{out}");
}

// ═══ Yerleşik primitifin girişi (#686) ═══════════════════════════════════

#[test]
fn a_shift_bound_to_a_wider_primitive_input_is_isolated() {
    let out = sv("module M {
    in  clk : clock
    in  a   : u8
    out q   : u12
    let f = SyncFifo<u12, 2> { clk: clk, wr_data: a << 4, wr_en: true, rd_en: true }
    q = f.rd_data
}
");
    has(&out, "f_mem[f_wptr] <= (12'($unsigned(a << 4)));");
}

#[test]
fn a_bit_not_bound_to_a_wider_primitive_input_is_isolated() {
    let out = sv("module M {
    in  clk : clock
    in  a   : u8
    out q   : u12
    let m = Ram<u12, 4> { clk: clk, addr: 0 as bits<2>, wr_data: ~a, wr_en: true }
    q = m.rd_data
}
");
    has(&out, "m_mem[(2'd0)] <= (12'($unsigned(~a)));");
}

#[test]
fn a_signed_shift_bound_to_a_wider_primitive_input_keeps_its_sign() {
    let out = sv("module M {
    in  clk : clock
    in  s   : i8
    out q   : i12
    let f = SyncFifo<i12, 2> { clk: clk, wr_data: s << 1, wr_en: true, rd_en: true }
    q = f.rd_data
}
");
    has(&out, "f_mem[f_wptr] <= (12'($signed(s << 1)));");
}

/// Birleştirmenin öğesi SV'de öz-belirlenimlidir: dar yazılan atom
/// (`{s, a}`, 8 + 8 bit) 20 bitlik kaydırma register'ında öteki aşamayı
/// kaydırırdı. Atom açıkça genişletilir (ADR-0041, `W'(...)`).
#[test]
fn a_narrow_atom_bound_to_a_shift_register_input_is_widened() {
    let out = sv("module M {
    in  clk : clock
    in  a   : u8
    out q   : u12
    let s = ShiftRegister<u12, 2> { clk: clk, data_in: a, shift_en: true }
    q = s.data_out
}
");
    has(&out, "s_shift <= {s_shift[11:0], (12'(a))};");
}

/// Primitifin girişiyle aynı genişlikteki değer olduğu gibi yazılır: sarma
/// yalnız dar değere gelir.
#[test]
fn a_value_of_the_input_width_is_written_as_it_is() {
    let out = sv("module M {
    in  clk : clock
    in  w   : u12
    in  go  : bool
    out q   : u12
    let f = SyncFifo<u12, 2> { clk: clk, wr_data: w << 4, wr_en: go, rd_en: !go }
    q = f.rd_data
}
");
    has(&out, "f_mem[f_wptr] <= (w << 4);");
    has(&out, "assign f_do_wr = (go) && !f_full;");
    has(&out, "assign f_do_rd = (!go) && !f_empty;");
}

// ═══ Struct'ın paketlenmiş vektörü (#686, ADR-0087) ══════════════════════

const TAGGED: &str = "struct Tagged {
    tag  : u4
    data : u12
}
";

#[test]
fn a_narrow_field_of_a_packed_struct_is_widened_to_its_leaf() {
    let out = sv(&format!(
        "{TAGGED}module M {{
    in  clk : clock
    in  a   : u8
    in  t   : u4
    out q   : u4
    let f = SyncFifo<Tagged, 2> {{ clk: clk, wr_data: Tagged {{ tag: t, data: a }}, wr_en: true, rd_en: true }}
    q = f.rd_data.tag
}}
"
    ));
    has(&out, "f_mem[f_wptr] <= ({t, 12'(a)});");
}

#[test]
fn a_shifted_field_of_a_packed_struct_is_isolated_at_its_own_width() {
    let out = sv(&format!(
        "{TAGGED}module M {{
    in  clk : clock
    in  a   : u8
    in  t   : u4
    out q   : u4
    let f = SyncFifo<Tagged, 2> {{ clk: clk, wr_data: Tagged {{ tag: t, data: a << 4 }}, wr_en: true, rd_en: true }}
    q = f.rd_data.tag
}}
"
    ));
    has(&out, "f_mem[f_wptr] <= ({t, 12'($unsigned(a << 4))});");
}

/// Dizi alanı paketlenmiş vektördür (ADR-0056, eleman 0 düşük bitlerde):
/// literalinin her elemanı eleman tipine yazılan değerdir.
#[test]
fn an_array_field_of_a_packed_struct_isolates_each_element() {
    let out = sv("struct Pair {
    tag : u4
    v   : [u12; 2]
}
module M {
    in  clk : clock
    in  a   : u8
    in  t   : u4
    out q   : u4
    let f = SyncFifo<Pair, 2> { clk: clk, wr_data: Pair { tag: t, v: [a << 4, ~a] }, wr_en: true, rd_en: true }
    q = f.rd_data.tag
}
");
    has(
        &out,
        "f_mem[f_wptr] <= ({t, {12'($unsigned(~a)), 12'($unsigned(a << 4))}});",
    );
}

// ═══ Reset değeri (#687) ═════════════════════════════════════════════════

const RESET_HEAD: &str = "const K : u8 = 0xA5
module M {
    in  clk : clock
    in  en  : bool
    in  d   : u12
    out q   : u12
";

#[test]
fn a_scalar_reset_value_is_isolated() {
    let out = sv(&format!(
        "{RESET_HEAD}    reg r : u12 = K << 4
    reg n : u12 = ~K
    on clk {{ if en {{ r <= d
        n <= d }} }}
    q = r ^ n
}}
"
    ));
    has(&out, "r <= 12'($unsigned(8'hA5 << 4));");
    has(&out, "n <= 12'($unsigned(~8'hA5));");
}

#[test]
fn the_repeat_form_of_an_array_reset_value_is_isolated() {
    let out = sv(&format!(
        "{RESET_HEAD}    reg r : [u12; 2] = [K << 4; 2]
    on clk {{ if en {{ r[0] <= d }} }}
    q = r[1]
}}
"
    ));
    has(
        &out,
        "for (int volt_i = 0; volt_i < 2; volt_i = volt_i + 1) r[volt_i] <= 12'($unsigned(8'hA5 << 4));",
    );
}

#[test]
fn the_list_form_of_an_array_reset_value_isolates_each_element() {
    let out = sv(&format!(
        "{RESET_HEAD}    reg r : [u12; 2] = [K << 4, ~K]
    on clk {{ if en {{ r[0] <= d }} }}
    q = r[1]
}}
"
    ));
    has(&out, "r[0] <= 12'($unsigned(8'hA5 << 4));");
    has(&out, "r[1] <= 12'($unsigned(~8'hA5));");
}

/// Bütün dizi değeri (iki literalin koşullusu): her kolun her elemanı.
#[test]
fn a_conditional_array_reset_value_isolates_the_elements_of_each_arm() {
    let out = sv(&format!(
        "const SEL : bool = true
{RESET_HEAD}    reg r : [u12; 2] = if SEL {{ [~K, K << 4] }} else {{ [K << 4; 2] }}
    on clk {{ if en {{ r[0] <= d }} }}
    q = r[1]
}}
"
    ));
    has(
        &out,
        "r <= 1'd1 ? '{12'($unsigned(~8'hA5)), 12'($unsigned(8'hA5 << 4))} : '{default: 12'($unsigned(8'hA5 << 4))};",
    );
}

// ═══ Dizi literalinin elemanı ════════════════════════════════════════════

#[test]
fn an_array_literal_assigned_in_an_on_block_isolates_each_element() {
    let out = sv("module M {
    in  clk : clock
    in  a   : u8
    out q   : u12
    reg r : [u12; 2] = [0; 2]
    on clk { r <= [a << 4, a] }
    q = r[0] ^ r[1]
}
");
    has(&out, "r <= '{12'($unsigned(a << 4)), 12'(a)};");
}

// ═══ Kendi tipindeki konumlar değişmez ═══════════════════════════════════

/// `match` sınananı ve desen literali sınananın kendi (doğal) genişliğinde
/// yazılır (type-inference.md §3.9); koşul 1 bittir. Bu konumlarda bağlam
/// ifadenin kendi tipidir: sarma gelmez.
#[test]
fn a_scrutinee_a_pattern_and_a_condition_are_written_in_their_own_type() {
    let out = sv("module M {
    in  clk : clock
    in  a   : u8
    in  b   : u8
    in  go  : bool
    out q   : u12
    reg r : u12 = 0
    on clk {
        if go && a == b {
            match a << 1 {
                4 => { r <= 1 }
                _ => { r <= 0 }
            }
        }
    }
    q = r
}
");
    has(&out, "if (go && a == b) begin");
    has(&out, "case (a << 1)");
    has(&out, "8'd4: begin");
}
