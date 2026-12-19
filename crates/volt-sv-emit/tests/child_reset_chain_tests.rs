//! #507 (ADR-0152): ebeveynin ham reset'inden çocuğun otomatik `rst`
//! portuna bağlanan bırakma zinciri, çocuğun reset'li flop'larının
//! saatine ait olmalı (ADR-0065 §1, §5.2). Bağlantı metni
//! `.rst(rst_sync_<saat>_stage1)` ADR-0065 §1-§2'nin tanımladığı biçimdir
//! (zincir adı ve çocuğun otomatik portu); hangi saatin zinciri olduğu
//! ADR-0152 C1'in kuralıdır. Ölçüm tasarımları d01–d09 (v0.1.9 karar
//! belgesi §6.1); 0.1.8'in çıktısı her testin yorumunda.

mod typed;

use crate::typed::emit;
use volt_span::FileId;

fn parse(src: &str) -> volt_ast::SourceFile {
    let parsed = volt_syntax::parser::parse(FileId(0), src);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.error_codes());
    parsed.ast
}

/// Üretilen SV ve hata kodları.
fn emit_codes(src: &str) -> (String, Vec<String>) {
    let out = emit(&parse(src), "test.volt");
    let codes = out
        .diagnostics
        .iter()
        .map(|d| d.code.as_str().to_string())
        .collect();
    (out.sv, codes)
}

/// Savunma testi (`typed::defense`): ön uç girdiyi `rejected_by` ile
/// reddeder, sürücü onu üreticiye vermez; üretici yine de çağrılır.
fn emit_codes_rejected(src: &str, rejected_by: &str) -> (String, Vec<String>) {
    let out = typed::defense::emit_rejected(&parse(src), "test.volt", rejected_by);
    let codes = out
        .diagnostics
        .iter()
        .map(|d| d.code.as_str().to_string())
        .collect();
    (out.sv, codes)
}

/// `inst` örneğinin `.rst` bağlantısının değeri (hatasız üretim).
fn child_reset(src: &str, inst: &str) -> String {
    let (sv, codes) = emit_codes(src);
    assert!(codes.is_empty(), "{codes:?}\n{sv}");
    let at = sv
        .find(&format!(" {inst} (\n"))
        .unwrap_or_else(|| panic!("örnek {inst}:\n{sv}"));
    let line = sv[at..]
        .lines()
        .find(|l| l.trim_start().starts_with(".rst"))
        .unwrap_or_else(|| panic!(".rst bağlantısı:\n{sv}"));
    line[line.find('(').unwrap() + 1..line.rfind(')').unwrap()].to_string()
}

const AB: &str = "\
domain A { clock = posedge, reset = async active_high, frequency = 100.mhz }
domain B { clock = posedge, reset = async active_high, frequency = 50.mhz }
extern module Ext { in clk : clock @A in x : bool @A out y : bool @A }
";

/// İki saatli çocuk; `BODY` çocuğun gövdesi, ebeveyn `ca: a_clk, cb: b_clk`.
fn two_clocks(ports: &str, body: &str) -> String {
    format!(
        "{AB}
module Child {{
    {ports}
    in xa : bool @A
    in d  : bool @B
    out q : bool @B
    {body}
}}
module Top {{
    in ext_rst : reset(async, active_high)
    in a_clk : clock @A
    in b_clk : clock @B
    in xa : bool @A
    in d  : bool @B
    out q : bool @B
    let c = Child {{ ca: a_clk, cb: b_clk, xa: xa, d: d }}
    q = c.q
}}
"
    )
}

const CA_CB: &str = "in ca : clock @A\n    in cb : clock @B";
const CB_CA: &str = "in cb : clock @B\n    in ca : clock @A";
const FLOP_CB: &str = "reg r : bool = false\n    on cb { r <= d }\n    q = r";

#[test]
fn d01_unused_first_clock_is_not_a_candidate() {
    // 0.1.8: `.rst(rst_sync_a_clk_stage1)` — ca hiçbir şey sürmüyor.
    let src = two_clocks(CA_CB, FLOP_CB);
    assert_eq!(child_reset(&src, "c"), "rst_sync_b_clk_stage1");
}

#[test]
fn d02_first_clock_bound_only_to_an_extern_carries_no_reset() {
    // 0.1.8: `.rst(rst_sync_a_clk_stage1)` — extern bağlaması örnekliyor
    // sayılıyordu (ADR-0065 §5.2'ye aykırı).
    let src = two_clocks(
        CA_CB,
        &format!("let e = Ext {{ clk: ca, x: xa }}\n    {FLOP_CB}"),
    );
    assert_eq!(child_reset(&src, "c"), "rst_sync_b_clk_stage1");
}

#[test]
fn d03_port_order_does_not_decide() {
    // 0.1.8 de b_clk: d01'in port sırası ters.
    let src = two_clocks(CB_CA, FLOP_CB);
    assert_eq!(child_reset(&src, "c"), "rst_sync_b_clk_stage1");
}

#[test]
fn clock_used_by_a_register_declaration_or_a_child_module_samples() {
    // `reg(cb)` ya da bir Volt modülü örneğine bağlama örnekler; ca
    // (kullanılmıyor) aday değildir.
    let reg_cb = "reg(cb) r : bool = false\n    on cb { r <= d }\n    q = r";
    assert_eq!(
        child_reset(&two_clocks(CA_CB, reg_cb), "c"),
        "rst_sync_b_clk_stage1"
    );
    let leaf = "module Leaf { in clk : clock @B in d : bool @B out q : bool @B \
                reg r : bool = false on clk { r <= d } q = r }\n";
    let src = format!(
        "{leaf}{}",
        two_clocks(
            CA_CB,
            "let e = Ext { clk: ca, x: xa }\n    let l = Leaf { clk: cb, d: d }\n    q = l.q"
        )
    );
    assert_eq!(child_reset(&src, "c"), "rst_sync_b_clk_stage1");
}

#[test]
fn d04_two_clock_ports_of_one_domain_are_one_clock() {
    // ADR-0150 Karar 1: saat kimliği alandır. c0 (A, yalnız extern) ve c1
    // (A, flop) aynı saattir; ilk adayın zinciri kalır (0.1.8 ile aynı).
    let src = "domain A { clock = posedge, reset = async active_high }
extern module Ext { in clk : clock @A in x : bool @A out y : bool @A }
module Child {
    in c0 : clock @A
    in c1 : clock @A
    in x : bool @A
    in d : bool @A
    out ya : bool @A
    out q : bool @A
    let e = Ext { clk: c0, x: x }
    ya = e.y
    reg r : bool = false
    on c1 { r <= d }
    q = r
}
module Top {
    in ext_rst : reset(async, active_high)
    in a_clk : clock @A
    in a2_clk : clock @A
    in x : bool @A
    in d : bool @A
    out ya : bool @A
    out q : bool @A
    let c = Child { c0: a_clk, c1: a2_clk, x: x, d: d }
    ya = c.ya
    q = c.q
}
";
    assert_eq!(child_reset(src, "c"), "rst_sync_a_clk_stage1");
}

#[test]
fn clock_annotated_with_another_clock_port_shares_its_identity() {
    // `in cb : clock @ca`: cb ca'nın alanındadır (flop_audit::port_domain
    // ile aynı sıra). ca kullanılmıyor ama alanı (A) cb'nin flop'larıyla
    // örnekliyor: ilk aday ca'nın zinciri kalır.
    let src = "domain A { clock = posedge, reset = async active_high }
module Child {
    in ca : clock @A
    in cb : clock @ca
    in d : bool @A
    out q : bool @A
    reg r : bool = false
    on cb { r <= d }
    q = r
}
module Top {
    in ext_rst : reset(async, active_high)
    in a_clk : clock @A
    in a2_clk : clock @A
    in d : bool @A
    out q : bool @A
    let c = Child { ca: a_clk, cb: a2_clk, d: d }
    q = c.q
}
";
    assert_eq!(child_reset(src, "c"), "rst_sync_a_clk_stage1");
}

/// d06: çocuğun reset'li flop'ları `ca`'da, `ca` bir PLL çıkışına bağlı;
/// `cb` (Osc) yalnız extern'e gider. `PLL_OUT` PLL çıkışının bildirimi.
fn pll_child(pll_out: &str) -> String {
    format!(
        "domain Osc  {{ clock = posedge, reset = async active_high, frequency = 50.mhz }}
domain Fast {{ clock = posedge, reset = async active_high, frequency = 200.mhz }}
extern module Pll {{ in refclk : clock @Osc {pll_out} }}
extern module Ext {{ in clk : clock @Osc in x : bool @Osc out y : bool @Osc }}
module Child {{
    in ca : clock @CA
    in cb : clock @Osc
    in x : bool @Osc
    in d : bool @CA
    out yo : bool @Osc
    out q : bool @CA
    let e = Ext {{ clk: cb, x: x }}
    yo = e.y
    reg r : bool = false
    on ca {{ r <= d }}
    q = r
}}
module Top {{
    in ext_rst : reset(async, active_high)
    in osc : clock @Osc
    in x : bool @Osc
    in d : bool @CA
    out yo : bool @Osc
    out q : bool @CA
    let p = Pll {{ refclk: osc }}
    let c = Child {{ ca: p.c0, cb: osc, x: x, d: d }}
    yo = c.yo
    q = c.q
}}
"
    )
}

#[test]
fn d06_flops_on_an_instance_clock_get_no_other_clocks_chain() {
    // 0.1.8: `.rst(rst_sync_osc_stage1)` — Osc'un zinciri Fast'taki
    // flop'u bırakıyordu. p.c0'ın zinciri yok, Top'un otomatik `rst`'si
    // yok: d07 gibi E4011 (açık hata).
    let src = pll_child("out c0 : clock @Fast").replace("@CA", "@Fast");
    let (sv, codes) = emit_codes(&src);
    assert_eq!(codes, ["E4011"], "{sv}");
}

#[test]
fn instance_clock_in_the_chain_domain_is_the_chain_clock() {
    // PLL çıkışı Osc alanında bildirilmiş (saat tamponu): p.c0 ile osc
    // aynı saattir (ADR-0150). Seçim ca'yı (bağlaması yol değil) atlar,
    // aynı alandaki cb'nin bağlandığı osc'un zinciri bağlanır; son
    // güvence p.c0'ı Osc sayar, tanı yok.
    let declared = pll_child("out c0 : clock @Osc").replace("@CA", "@Osc");
    assert_eq!(child_reset(&declared, "c"), "rst_sync_osc_stage1");
    // Çıkış giriş saatiyle açıklanmış (`@refclk`): kimliği refclk'e
    // bağlanan osc'unkidir.
    let buffered = pll_child("out c0 : clock @refclk").replace("@CA", "@Osc");
    assert_eq!(child_reset(&buffered, "c"), "rst_sync_osc_stage1");
    // Kimlik bağlanan çıkışın kendi anotasyonundan okunur, önündeki başka
    // bir çıkıştan (`c1 @Fast`) değil.
    let behind = pll_child("out c1 : clock @Fast out c0 : clock @refclk").replace("@CA", "@Osc");
    assert_eq!(child_reset(&behind, "c"), "rst_sync_osc_stage1");
}

#[test]
fn clock_buffer_loop_has_no_identity_and_ends() {
    // İki saat tamponu birbirinin çıkışını alıyor (`@i`: çıkış girişin
    // saatidir). Ön uç bu girdiyi reddeder (E1002), sürücü onu üreticiye
    // vermez; savunma yardımcısıyla üretilince kimlik araması derinlik
    // sınırında durur.
    // ca'nın kimliği çözülemez (osc değil): son güvence E3003 verir.
    let src = "domain Osc { clock = posedge, reset = async active_high }
extern module Buf { in i : clock @Osc out o : clock @i }
extern module Ext { in clk : clock @Osc in x : bool @Osc out y : bool @Osc }
module Child {
    in ca : clock @Osc
    in cb : clock @Osc
    in x : bool @Osc
    in d : bool @Osc
    out yo : bool @Osc
    out q : bool @Osc
    let e = Ext { clk: cb, x: x }
    yo = e.y
    reg r : bool = false
    on ca { r <= d }
    q = r
}
module Top {
    in ext_rst : reset(async, active_high)
    in osc : clock @Osc
    in x : bool @Osc
    in d : bool @Osc
    out yo : bool @Osc
    out q : bool @Osc
    let p = Buf { i: s.o }
    let s = Buf { i: p.o }
    let c = Child { ca: p.o, cb: osc, x: x, d: d }
    yo = c.yo
    q = c.q
}
";
    let (_, codes) = emit_codes_rejected(src, "E1002");
    assert_eq!(codes, ["E3003"]);
}

#[test]
fn d08_top_registers_keep_their_own_chain() {
    // Üstte yalnız atanan saat çıkışı; flop'lar a_clk'te (0.1.8 ile aynı).
    let src = "domain A { clock = posedge, reset = async active_high }
domain B { clock = posedge, reset = async active_high }
module Top {
    in ext_rst : reset(async, active_high)
    in a_clk : clock @A
    in b_clk : clock @B
    out co : clock @B
    in d : bool @A
    out q : bool @A
    co = b_clk
    reg r : bool = false
    on a_clk { r <= d }
    q = r
}
";
    let (sv, codes) = emit_codes(src);
    assert!(codes.is_empty(), "{codes:?}");
    assert!(
        sv.contains("always_ff @(posedge a_clk or posedge rst_sync_a_clk_stage1) begin"),
        "{sv}"
    );
}

#[test]
fn help_applied_child_synchronizes_its_own_clocks() {
    // E3003'ün (zincir biçimi) help'i: çocuğa ham reset portu ver, ham
    // reset'i bağla. d02 bu hâliyle hatasız; çocuğun flop'u kendi cb
    // zinciriyle bırakılır, ebeveyn zincir üretmez.
    let src = two_clocks(
        &format!("{CA_CB}\n    in rst : reset(async, active_high)"),
        &format!("let e = Ext {{ clk: ca, x: xa }}\n    {FLOP_CB}"),
    )
    .replace("xa: xa, d: d }", "xa: xa, d: d, rst: ext_rst }");
    let (sv, codes) = emit_codes(&src);
    assert!(codes.is_empty(), "{codes:?}\n{sv}");
    assert!(sv.contains(".rst(ext_rst)"), "{sv}");
    assert!(
        sv.contains("always_ff @(posedge cb or posedge rst_sync_cb_stage1) begin"),
        "{sv}"
    );
    assert_eq!(sv.matches("// reset synchronizer:").count(), 1, "{sv}");
}
