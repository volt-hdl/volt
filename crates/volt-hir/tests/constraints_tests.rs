//! Zamanlama kısıtı modeli testleri (ADR-0054, constraints/).
//!
//! Kapsam: domain frekansı → periyot, `@timing` biçimleri ve E0017
//! tanıları, alan frekansıyla tutarlılık, asenkron gruplar, üretilen
//! köprüler (sync/sync3/AsyncFifo/HandshakeSync/PulseSync/
//! AsyncDualPortRam), hiyerarşik önek, W0022'nin yalnız istek üzerine
//! üretilmesi ve W0021'in bu üç nitelik için susması.

use volt_diagnostics::Diagnostic;
use volt_hir::constraints::RESET_SYNC_STAGES;
use volt_hir::{analyze, collect_constraints, ConstraintResult, CrossingClass, PathKind, Target};
use volt_syntax::{parse, FileId};

fn parse_clean(src: &str) -> volt_ast::SourceFile {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "parse hataları: {:?}",
        parsed.error_codes()
    );
    parsed.ast
}

fn collect(src: &str) -> ConstraintResult {
    let ast = parse_clean(src);
    let a = analyze(&ast);
    collect_constraints(&ast, &a.resolve, &a.typeck, &a.domain)
}

fn codes(diags: &[Diagnostic]) -> Vec<&str> {
    diags.iter().map(|d| d.code.as_str()).collect()
}

const TWO_DOMAINS: &str = "domain Fast { clock = posedge, frequency = 100.mhz }\n\
                           domain Slow { clock = posedge, frequency = 25_175.khz }\n";

fn two_clock_module(attrs: &str, body: &str) -> String {
    format!(
        "{TWO_DOMAINS}{attrs}\nmodule M {{\n    in fast_clk : clock @Fast\n    in slow_clk : clock @Slow\n    \
         in a : u8 @Fast\n    out y : u8 @Slow\n    reg r : u8 = 0\n    on fast_clk {{ r <= a }}\n{body}\n}}\n"
    )
}

// ═══ Saatler ve periyot ═══════════════════════════════════════════

#[test]
fn domain_frequency_becomes_period_in_ps() {
    let r = collect(&two_clock_module("", "    y = sync(r, slow_clk)"));
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
    let m = &r.modules[0];
    assert_eq!(m.module, "M");
    assert_eq!(m.clocks.len(), 2);
    assert_eq!(m.clocks[0].port, "fast_clk");
    assert_eq!(m.clocks[0].freq_hz, Some(100_000_000));
    assert_eq!(m.clocks[0].period_ps(), Some(10_000));
    assert_eq!(m.clocks[1].freq_hz, Some(25_175_000));
    // 1e12 / 25175000 = 39721.947 → en yakına yuvarlanır.
    assert_eq!(m.clocks[1].period_ps(), Some(39_722));
}

#[test]
fn frequency_units_hz_khz_mhz_ghz_and_bare() {
    for (lit, hz) in [
        ("50.hz", 50u64),
        ("25_175.khz", 25_175_000),
        ("100.mhz", 100_000_000),
        ("1.ghz", 1_000_000_000),
        ("25175000", 25_175_000),
    ] {
        let src = format!(
            "domain D {{ clock = posedge, frequency = {lit} }}\nmodule M {{\n    in clk : clock @D\n    in a : u8\n    out y : u8\n    y = a\n}}\n"
        );
        let r = collect(&src);
        assert!(
            r.diagnostics.is_empty(),
            "{lit}: {:?}",
            codes(&r.diagnostics)
        );
        assert_eq!(r.modules[0].clocks[0].freq_hz, Some(hz), "{lit}");
    }
}

#[test]
fn unknown_frequency_unit_is_e0017() {
    let r = collect("domain D { clock = posedge, frequency = 100.thz }\nmodule M {\n    in clk : clock @D\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    assert_eq!(codes(&r.diagnostics), vec!["E0017"]);
    assert_eq!(r.modules[0].clocks[0].freq_hz, None);
}

#[test]
fn unannotated_clock_port_is_its_own_domain_without_frequency() {
    let r =
        collect("module M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    let c = &r.modules[0].clocks[0];
    assert_eq!(c.domain, "clk");
    assert_eq!(c.freq_hz, None);
    assert!(c.domain_span.is_none());
}

#[test]
fn module_without_clock_port_has_no_constraints_entry() {
    let r = collect("module M {\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    assert!(r.modules.is_empty());
    assert!(r.diagnostics.is_empty());
}

// ═══ @timing saat gereksinimleri ══════════════════════════════════

#[test]
fn timing_exact_supplies_frequency_when_domain_has_none() {
    let r = collect("@timing(clk = 100.mhz)\nmodule M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
    let c = &r.modules[0].clocks[0];
    assert_eq!(c.freq_hz, Some(100_000_000));
    assert_eq!(
        c.freq_source,
        Some(volt_hir::constraints::FreqSource::Timing)
    );
}

#[test]
fn timing_exact_matching_domain_is_silent() {
    let r = collect("domain D { clock = posedge, frequency = 100.mhz }\n@timing(clk = 100000000)\nmodule M {\n    in clk : clock @D\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
}

#[test]
fn timing_exact_conflicting_with_domain_is_e0017_with_domain_label() {
    let r = collect("domain D { clock = posedge, frequency = 100.mhz }\n@timing(clk = 50.mhz)\nmodule M {\n    in clk : clock @D\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    assert_eq!(codes(&r.diagnostics), vec!["E0017"]);
    let d = &r.diagnostics[0];
    assert!(
        d.message.contains("50000000") && d.message.contains("100000000"),
        "{}",
        d.message
    );
    assert_eq!(d.spans.len(), 2, "alan bildirimi ikincil etiket almalı");
    // Model alan değerini korur.
    assert_eq!(r.modules[0].clocks[0].freq_hz, Some(100_000_000));
}

#[test]
fn timing_at_least_met_is_silent_and_keeps_domain_value() {
    let r = collect("domain D { clock = posedge, frequency = 100.mhz }\n@timing(clk >= 40.mhz)\nmodule M {\n    in clk : clock @D\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
    assert_eq!(r.modules[0].clocks[0].freq_hz, Some(100_000_000));
}

#[test]
fn timing_at_least_not_met_is_e0017() {
    let r = collect("domain D { clock = posedge, frequency = 20.mhz }\n@timing(clk >= 40.mhz)\nmodule M {\n    in clk : clock @D\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    assert_eq!(codes(&r.diagnostics), vec!["E0017"]);
    assert!(
        r.diagnostics[0].message.contains(">= 40000000"),
        "{}",
        r.diagnostics[0].message
    );
}

#[test]
fn timing_on_unknown_clock_port_is_e0017() {
    let r = collect("@timing(nope >= 40.mhz)\nmodule M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    assert_eq!(codes(&r.diagnostics), vec!["E0017"]);
    assert!(r.diagnostics[0].spans[0].label.contains("not a clock port"));
}

#[test]
fn timing_upper_bound_on_clock_is_e0017() {
    let r = collect("@timing(clk <= 40.mhz)\nmodule M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    assert_eq!(codes(&r.diagnostics), vec!["E0017"]);
}

#[test]
fn empty_timing_is_e0017() {
    let r = collect(
        "@timing\nmodule M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    y = a\n}\n",
    );
    assert_eq!(codes(&r.diagnostics), vec!["E0017"]);
}

// ═══ Yol kısıtları ════════════════════════════════════════════════

#[test]
fn max_delay_and_min_delay_forms() {
    let r = collect("@timing(max_delay(a, y) <= 5.ns, min_delay(a, y) >= 250.ps)\nmodule M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    reg r : u8 = 0\n    on clk { r <= a }\n    y = r\n}\n");
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
    let p = &r.modules[0].paths;
    assert_eq!(p.len(), 2);
    assert_eq!(p[0].kind, PathKind::MaxDelay(5_000));
    assert_eq!(p[0].from, Some(Target::Port("a".into())));
    assert_eq!(p[0].to, Some(Target::Port("y".into())));
    assert_eq!(p[1].kind, PathKind::MinDelay(250));
}

#[test]
fn delay_without_unit_is_e0017() {
    let r = collect("@timing(max_delay(a, y) <= 5)\nmodule M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    assert_eq!(codes(&r.diagnostics), vec!["E0017"]);
    assert!(
        r.diagnostics[0].spans[0].label.contains("unit"),
        "{:?}",
        r.diagnostics[0].spans[0].label
    );
}

#[test]
fn max_delay_with_wrong_operator_is_e0017() {
    let r = collect("@timing(max_delay(a, y) >= 5.ns)\nmodule M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    assert_eq!(codes(&r.diagnostics), vec!["E0017"]);
}

#[test]
fn false_path_from_register_to_port() {
    let r = collect("@false_path(from = cfg_r, to = y)\nmodule M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    reg cfg_r : u8 = 0\n    on clk { cfg_r <= a }\n    y = cfg_r\n}\n");
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
    let p = &r.modules[0].paths[0];
    assert_eq!(p.kind, PathKind::FalsePath);
    assert_eq!(p.from, Some(Target::Cells(vec!["cfg_r".into()])));
    assert_eq!(p.to, Some(Target::Port("y".into())));
}

#[test]
fn false_path_on_let_is_e0017_not_an_endpoint() {
    let r = collect("@false_path(from = tmp, to = y)\nmodule M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    let tmp : u8 = a + 1\n    y = tmp\n}\n");
    assert_eq!(codes(&r.diagnostics), vec!["E0017"]);
    assert!(r.diagnostics[0].spans[0].label.contains("wire/let"));
}

#[test]
fn false_path_on_unknown_name_is_e0017() {
    let r = collect("@false_path(from = ghost, to = y)\nmodule M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    assert_eq!(codes(&r.diagnostics), vec!["E0017"]);
}

#[test]
fn false_path_on_module_without_endpoints_is_e0017() {
    let r = collect("@false_path\nmodule M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    assert_eq!(codes(&r.diagnostics), vec!["E0017"]);
}

#[test]
fn multicycle_on_register_statement_targets_that_register() {
    let r = collect("module M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    @multicycle(2)\n    reg r : u8 = 0\n    on clk { r <= a }\n    y = r\n}\n");
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
    let p = &r.modules[0].paths[0];
    assert_eq!(p.kind, PathKind::Multicycle(2));
    assert_eq!(p.from, None);
    assert_eq!(p.to, Some(Target::Cells(vec!["r".into()])));
}

#[test]
fn multicycle_on_module_with_from_to_cycles() {
    let r = collect("@multicycle(from = a, to = r, cycles = 3)\nmodule M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    reg r : u8 = 0\n    on clk { r <= a }\n    y = r\n}\n");
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
    assert_eq!(r.modules[0].paths[0].kind, PathKind::Multicycle(3));
}

#[test]
fn multicycle_without_cycles_is_e0017() {
    let r = collect("@multicycle(from = a, to = y)\nmodule M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    assert_eq!(codes(&r.diagnostics), vec!["E0017"]);
}

#[test]
fn false_path_on_input_port_is_from_that_port() {
    let r = collect("module M {\n    in clk : clock\n    @false_path\n    in cfg : u8\n    out y : u8\n    reg r : u8 = 0\n    on clk { r <= cfg }\n    y = r\n}\n");
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
    let p = &r.modules[0].paths[0];
    assert_eq!(p.from, Some(Target::Port("cfg".into())));
    assert_eq!(p.to, None);
}

#[test]
fn timing_on_a_port_or_register_is_e0017() {
    let r = collect("module M {\n    @timing(clk = 100.mhz)\n    in clk : clock\n    in a : u8\n    out y : u8\n    @timing(clk = 100.mhz)\n    reg r : u8 = 0\n    on clk { r <= a }\n    y = r\n}\n");
    assert_eq!(codes(&r.diagnostics), vec!["E0017", "E0017"]);
}

// ═══ Gruplar ve köprüler ══════════════════════════════════════════

#[test]
fn two_domains_form_two_async_groups() {
    let r = collect(&two_clock_module("", "    y = sync(r, slow_clk)"));
    let m = &r.modules[0];
    assert_eq!(
        m.groups,
        vec![vec!["fast_clk".to_string()], vec!["slow_clk".to_string()]]
    );
    assert_eq!(m.async_groups().len(), 2);
}

#[test]
fn same_domain_clocks_share_a_group_and_no_clock_groups_emitted() {
    let r = collect("domain D { clock = posedge, frequency = 100.mhz }\nmodule M {\n    in clk_a : clock @D\n    in clk_b : clock @D\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    let m = &r.modules[0];
    assert_eq!(m.groups.len(), 1);
    assert!(m.async_groups().is_empty());
}

#[test]
fn clock_without_frequency_leaves_the_async_groups() {
    let r = collect("domain Fast { clock = posedge, frequency = 100.mhz }\ndomain Slow { clock = posedge }\nmodule M {\n    in fast_clk : clock @Fast\n    in slow_clk : clock @Slow\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    let m = &r.modules[0];
    assert_eq!(m.groups.len(), 2);
    assert!(
        m.async_groups().is_empty(),
        "tek tanımlı saatle grup üretilmez"
    );
}

#[test]
fn sync_bridge_from_register_into_stage0() {
    let r = collect(&two_clock_module("", "    y = sync(r, slow_clk)"));
    let b = &r.modules[0].bridges[0];
    assert_eq!(b.kind, "sync");
    assert_eq!(b.name, "sync_r");
    assert_eq!(b.from_clock.as_deref(), Some("fast_clk"));
    assert_eq!(b.to_clock.as_deref(), Some("slow_clk"));
    assert_eq!(b.rules.len(), 1);
    assert_eq!(b.rules[0].kind, PathKind::FalsePath);
    assert_eq!(b.rules[0].from, Some(Target::Cells(vec!["r".into()])));
    assert_eq!(
        b.rules[0].to,
        Some(Target::Cells(vec!["sync_r_stage0".into()]))
    );
    assert_eq!(b.async_regs, vec!["sync_r_stage0", "sync_r_stage1"]);
}

#[test]
fn sync3_has_three_async_regs() {
    let r = collect(&two_clock_module("", "    y = sync3(r, slow_clk)"));
    let b = &r.modules[0].bridges[0];
    assert_eq!(b.kind, "sync3");
    assert_eq!(b.async_regs.len(), 3);
}

#[test]
fn sync_of_annotated_port_uses_capture_register() {
    // Port başka alandan geliyor: sv-emit `sync_<src>_src` yakalama
    // register'ı üretir; geçiş oradan stage0'a.
    let r = collect(&two_clock_module("", "    y = sync(a, slow_clk)"));
    let b = &r.modules[0].bridges[0];
    assert_eq!(
        b.rules[0].from,
        Some(Target::Cells(vec!["sync_a_src".into()]))
    );
    assert_eq!(b.from_clock.as_deref(), Some("fast_clk"));
}

#[test]
fn sync_of_let_traces_source_clock_through_expression() {
    let src = two_clock_module("", "    let n : u8 = r + 1\n    y = sync(n, slow_clk)");
    let r = collect(&src);
    let b = &r.modules[0].bridges[0];
    assert_eq!(b.from_clock.as_deref(), Some("fast_clk"));
    assert_eq!(b.rules[0].from, Some(Target::Clock("fast_clk".into())));
}

#[test]
fn builtin_bridges_async_fifo_handshake_pulse_ram() {
    let src = format!(
        "{TWO_DOMAINS}module M {{\n    in fast_clk : clock @Fast\n    in slow_clk : clock @Slow\n    in d : u8 @Fast\n    in go : bool @Fast\n    out q : u8 @Slow\n    out v : bool @Slow\n    out p : bool @Slow\n    out m : bool @Slow\n    \
         let f = AsyncFifo<u8, 4> {{ wr_clk: fast_clk, wr_data: d, wr_en: go, rd_clk: slow_clk, rd_en: v }}\n    \
         let h = HandshakeSync<u8> {{ src_clk: fast_clk, data_in: d, send: go, dst_clk: slow_clk }}\n    \
         let ps = PulseSync {{ src_clk: fast_clk, pulse_in: go, dst_clk: slow_clk }}\n    \
         let ram = AsyncDualPortRam<bool, 16> {{ wr_clk: fast_clk, wr_addr: 0, wr_data: go, wr_en: go, rd_clk: slow_clk, rd_addr: 1 }}\n    \
         q = f.rd_data\n    v = h.valid\n    p = ps.pulse_out\n    m = ram.rd_data\n}}\n"
    );
    let r = collect(&src);
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
    let b = &r.modules[0].bridges;
    let kinds: Vec<&str> = b.iter().map(|b| b.kind).collect();
    assert_eq!(
        kinds,
        vec![
            "AsyncFifo",
            "HandshakeSync",
            "PulseSync",
            "AsyncDualPortRam"
        ]
    );
    assert_eq!(b[0].rules.len(), 3);
    assert_eq!(
        b[0].rules[0].from,
        Some(Target::Cells(vec!["f_rgray".into()]))
    );
    assert_eq!(
        b[0].rules[0].to,
        Some(Target::Cells(vec!["f_rgray_s0".into()]))
    );
    assert_eq!(
        b[0].async_regs,
        vec!["f_rgray_s0", "f_rgray_s1", "f_wgray_s0", "f_wgray_s1"]
    );
    assert_eq!(b[1].rules.len(), 3);
    assert_eq!(b[1].async_regs.len(), 4);
    assert_eq!(
        b[2].rules[0].to,
        Some(Target::Cells(vec!["ps_sync0".into()]))
    );
    assert_eq!(b[2].async_regs, vec!["ps_sync0", "ps_sync1", "ps_sync2"]);
    assert_eq!(
        b[3].rules[0].from,
        Some(Target::Cells(vec!["ram_mem".into()]))
    );
    assert_eq!(
        b[3].rules[0].to,
        Some(Target::Cells(vec!["ram_rd_data".into()]))
    );
    assert!(b[3].async_regs.is_empty());
    for bridge in b {
        assert_eq!(bridge.from_clock.as_deref(), Some("fast_clk"));
        assert_eq!(bridge.to_clock.as_deref(), Some("slow_clk"));
    }
}

#[test]
fn sub_module_bridges_get_instance_prefix_and_mapped_clocks() {
    let src = format!(
        "{TWO_DOMAINS}module Sub {{\n    in f : clock @Fast\n    in s : clock @Slow\n    in a : bool @Fast\n    out y : bool @Slow\n    y = sync(a, s)\n}}\n\
         @false_path(from = ctl, to = out_r)\nmodule Sub2 {{\n    in f : clock @Fast\n    in ctl : bool\n    out o : bool\n    reg out_r : bool = false\n    on f {{ out_r <= ctl }}\n    o = out_r\n}}\n\
         module Top {{\n    in fast_clk : clock @Fast\n    in slow_clk : clock @Slow\n    in x : bool @Fast\n    out y : bool @Slow\n    out o : bool @Fast\n    \
         let u = Sub {{ f: fast_clk, s: slow_clk, a: x }}\n    let w = Sub2 {{ f: fast_clk, ctl: x }}\n    y = u.y\n    o = w.o\n}}\n"
    );
    let r = collect(&src);
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
    let top = r.modules.iter().find(|m| m.module == "Top").unwrap();
    assert_eq!(top.bridges.len(), 1);
    let b = &top.bridges[0];
    assert_eq!(b.name, "u/sync_a");
    assert_eq!(b.from_clock.as_deref(), Some("fast_clk"));
    assert_eq!(b.to_clock.as_deref(), Some("slow_clk"));
    assert_eq!(
        b.rules[0].from,
        Some(Target::Cells(vec!["u/sync_a_src".into()]))
    );
    assert_eq!(b.async_regs[0], "u/sync_a_stage0");
    // Alt modülün @false_path'i üstte önekli, alt modülün portu get_pins.
    assert_eq!(top.paths.len(), 1);
    assert_eq!(top.paths[0].from, Some(Target::Pin("w/ctl".into())));
    assert_eq!(top.paths[0].to, Some(Target::Cells(vec!["w/out_r".into()])));
    // Alt modülün kendi girişi öneksiz.
    let sub2 = r.modules.iter().find(|m| m.module == "Sub2").unwrap();
    assert_eq!(sub2.paths[0].from, Some(Target::Port("ctl".into())));
}

#[test]
fn sub_module_clock_requirement_checked_against_parent_frequency() {
    let src = "domain Slow { clock = posedge, frequency = 10.mhz }\n\
               @timing(clk >= 40.mhz)\nmodule Fastish {\n    in clk : clock\n    in a : u8\n    out y : u8\n    y = a\n}\n\
               module Top {\n    in slow_clk : clock @Slow\n    in a : u8\n    out y : u8\n    let u = Fastish { clk: slow_clk, a: a }\n    y = u.y\n}\n";
    let r = collect(src);
    assert_eq!(codes(&r.diagnostics), vec!["E0017"]);
    // Alt modül kendi başına (frekansı bilinmeyen saat) gereksinimi doldurur.
    let sub = r.modules.iter().find(|m| m.module == "Fastish").unwrap();
    assert_eq!(sub.clocks[0].freq_hz, Some(40_000_000));
}

#[test]
fn e0017_reported_once_per_location_across_parents() {
    let src = "@timing(max_delay(a, y) <= 5)\nmodule Sub {\n    in clk : clock\n    in a : u8\n    out y : u8\n    y = a\n}\n\
               module A {\n    in clk : clock\n    in a : u8\n    out y : u8\n    let u = Sub { clk, a }\n    y = u.y\n}\n\
               module B {\n    in clk : clock\n    in a : u8\n    out y : u8\n    let u = Sub { clk, a }\n    y = u.y\n}\n";
    let r = collect(src);
    assert_eq!(codes(&r.diagnostics), vec!["E0017"]);
}

// ═══ W0022 yalnız istek üzerine ═══════════════════════════════════

#[test]
fn missing_frequency_warnings_once_per_domain() {
    let src = "domain Sys { clock = posedge }\n\
               module A {\n    in clk : clock @Sys\n    in a : u8\n    out y : u8\n    y = a\n}\n\
               module B {\n    in clk : clock @Sys\n    in free : clock\n    in a : u8\n    out y : u8\n    y = a\n}\n";
    let r = collect(src);
    assert!(r.diagnostics.is_empty(), "W0022 collect'te üretilmez");
    let w = r.missing_frequency_warnings();
    assert_eq!(
        codes(&w),
        vec!["W0022", "W0022"],
        "Sys bir kez + anotasyonsuz 'free'"
    );
    assert!(w[0].message.contains("'Sys'"), "{}", w[0].message);
    assert!(w[1].message.contains("'free'"), "{}", w[1].message);
}

#[test]
fn analyze_reports_e0017_but_never_w0022() {
    let src = "domain Sys { clock = posedge }\n@timing(max_delay(a, y) <= 5)\nmodule M {\n    in clk : clock @Sys\n    in a : u8\n    out y : u8\n    reg r : u8 = 0\n    on clk { r <= a }\n    y = r\n}\n";
    let a = analyze(&parse_clean(src));
    let codes = a.error_codes();
    assert!(codes.contains(&"E0017"), "{codes:?}");
    assert!(
        !codes.contains(&"W0022"),
        "W0022 yalnız --emit=sdc'de: {codes:?}"
    );
}

#[test]
fn enforced_timing_attributes_no_longer_warn_w0021() {
    let src = "@timing(clk = 100.mhz)\n@false_path(from = a, to = y)\n@multicycle(from = a, to = y, cycles = 2)\nmodule M {\n    in clk : clock\n    in a : u8\n    out y : u8\n    reg r : u8 = 0\n    on clk { r <= a }\n    y = r\n}\n";
    let a = analyze(&parse_clean(src));
    assert!(a.diagnostics.is_empty(), "{:?}", a.error_codes());
}

// ═══ ADR-0065: geçiş sınıfları ve ham reset zincirleri ═══════════

fn all_bridges_src() -> String {
    format!(
        "{TWO_DOMAINS}module M {{\n    in fast_clk : clock @Fast\n    in slow_clk : clock @Slow\n    in d : u8 @Fast\n    in go : bool @Fast\n    out q : u8 @Slow\n    out v : bool @Slow\n    out p : bool @Slow\n    out m : bool @Slow\n    \
         let f = AsyncFifo<u8, 4> {{ wr_clk: fast_clk, wr_data: d, wr_en: go, rd_clk: slow_clk, rd_en: v }}\n    \
         let h = HandshakeSync<u8> {{ src_clk: fast_clk, data_in: d, send: go, dst_clk: slow_clk }}\n    \
         let ps = PulseSync {{ src_clk: fast_clk, pulse_in: go, dst_clk: slow_clk }}\n    \
         let ram = AsyncDualPortRam<bool, 16> {{ wr_clk: fast_clk, wr_addr: 0, wr_data: go, wr_en: go, rd_clk: slow_clk, rd_addr: 1 }}\n    \
         q = f.rd_data\n    v = h.valid\n    p = ps.pulse_out\n    m = ram.rd_data\n}}\n"
    )
}

#[test]
fn builtin_crossings_carry_class_and_their_own_source_clock() {
    let r = collect(&all_bridges_src());
    let got: Vec<(String, CrossingClass, Option<String>)> = r.modules[0]
        .bridges
        .iter()
        .flat_map(|b| &b.rules)
        .map(|rule| {
            let c = rule.crossing.clone().expect("köprü kuralı sınıf taşır");
            (
                rule.from.as_ref().unwrap().name().to_string(),
                c.class,
                c.src_clock,
            )
        })
        .collect();
    let fast = Some("fast_clk".to_string());
    let slow = Some("slow_clk".to_string());
    assert_eq!(
        got,
        vec![
            ("f_rgray".into(), CrossingClass::Gray, slow.clone()),
            ("f_wgray".into(), CrossingClass::Gray, fast.clone()),
            ("f_mem".into(), CrossingClass::Data, fast.clone()),
            ("h_req".into(), CrossingClass::Control, fast.clone()),
            ("h_ack".into(), CrossingClass::Control, slow.clone()),
            ("h_data_q".into(), CrossingClass::Data, fast.clone()),
            ("ps_toggle".into(), CrossingClass::Control, fast.clone()),
            ("ram_mem".into(), CrossingClass::Data, fast),
        ]
    );
}

#[test]
fn sync_crossing_is_control_from_the_source_domain() {
    let r = collect(&two_clock_module("", "    y = sync(r, slow_clk)"));
    let c = r.modules[0].bridges[0].rules[0].crossing.clone().unwrap();
    assert_eq!(c.class, CrossingClass::Control);
    assert_eq!(c.src_clock.as_deref(), Some("fast_clk"));
}

#[test]
fn user_path_rules_are_not_crossings() {
    let r = collect(&two_clock_module(
        "@multicycle(from = a, to = r, cycles = 2)",
        "    y = sync(r, slow_clk)",
    ));
    assert_eq!(r.modules[0].paths.len(), 1);
    assert!(r.modules[0].paths[0].crossing.is_none());
}

const ASYNC_DOMAINS: &str =
    "domain Fast { clock = posedge, reset = async active_low, frequency = 100.mhz }\n\
     domain Slow { clock = posedge, reset = async active_low, frequency = 50.mhz }\n\
     domain Free { clock = posedge, reset = none, frequency = 10.mhz }\n";

#[test]
fn unannotated_raw_reset_feeds_every_domain_with_a_reset() {
    let src = format!(
        "{ASYNC_DOMAINS}module M {{\n    in fast_clk : clock @Fast\n    in slow_clk : clock @Slow\n    in free_clk : clock @Free\n    \
         in ext_rst_n : reset(async, active_low)\n    in a : bool @Fast\n    out y : bool @Fast\n    \
         reg f : bool = false\n    reg s : bool = false\n    on fast_clk {{ f <= a }}\n    on slow_clk {{ s <= a }}\n    y = f\n}}\n"
    );
    let m = &collect(&src).modules[0];
    assert_eq!(m.raw_resets, vec!["ext_rst_n"]);
    let chains: Vec<(&str, Option<&str>, &Vec<String>)> = m
        .reset_chains
        .iter()
        .map(|c| (c.raw_port.as_str(), c.clock.as_deref(), &c.stages))
        .collect();
    assert_eq!(
        chains.len(),
        2,
        "reset = none alanı zincir almaz: {chains:?}"
    );
    assert_eq!(chains[0].0, "ext_rst_n");
    assert_eq!(chains[0].1, Some("fast_clk"));
    assert_eq!(
        chains[0].2,
        &vec![
            "rst_sync_fast_clk_stage0".to_string(),
            "rst_sync_fast_clk_stage1".to_string()
        ]
    );
    assert_eq!(chains[1].1, Some("slow_clk"));
    assert_eq!(m.reset_chains[0].stages.len(), RESET_SYNC_STAGES);
}

#[test]
fn annotated_raw_resets_feed_only_their_domain() {
    let src = format!(
        "{ASYNC_DOMAINS}module M {{\n    in fast_clk : clock @Fast\n    in slow_clk : clock @Slow\n    \
         in rf : reset(async, active_low) @Fast\n    in a : bool @Fast\n    out y : bool @Fast\n    \
         reg f : bool = false\n    reg s : bool = false\n    on fast_clk {{ f <= a }}\n    on slow_clk {{ s <= a }}\n    y = f\n}}\n"
    );
    let m = &collect(&src).modules[0];
    assert_eq!(m.reset_chains.len(), 1, "yalnız @Fast beslenir");
    assert_eq!(m.reset_chains[0].raw_port, "rf");
    assert_eq!(m.reset_chains[0].clock.as_deref(), Some("fast_clk"));
}

#[test]
fn module_without_raw_reset_has_no_chains() {
    let src = format!(
        "{ASYNC_DOMAINS}module M {{\n    in fast_clk : clock @Fast\n    in a : bool @Fast\n    out y : bool @Fast\n    y = a\n}}\n"
    );
    let m = &collect(&src).modules[0];
    assert!(m.raw_resets.is_empty());
    assert!(m.reset_chains.is_empty());
}

#[test]
fn child_chain_gets_instance_prefix_and_parent_clock_name() {
    let src = format!(
        "{ASYNC_DOMAINS}module Leaf {{\n    in c : clock @Fast\n    in r : reset(async, active_low)\n    in a : bool @Fast\n    out y : bool @Fast\n    \
         reg q : bool = false\n    on c {{ q <= a }}\n    y = q\n}}\n\
         module Top {{\n    in fast_clk : clock @Fast\n    in ext_rst_n : reset(async, active_low)\n    in a : bool @Fast\n    out y : bool @Fast\n    \
         let u = Leaf {{ c: fast_clk, r: ext_rst_n, a: a }}\n    y = u.y\n}}\n"
    );
    let r = collect(&src);
    let top = r.modules.iter().find(|m| m.module == "Top").unwrap();
    assert_eq!(top.raw_resets, vec!["ext_rst_n"]);
    let names: Vec<(&str, &str, Option<&str>)> = top
        .reset_chains
        .iter()
        .map(|c| {
            (
                c.stages[0].as_str(),
                c.raw_port.as_str(),
                c.clock.as_deref(),
            )
        })
        .collect();
    // Top'un kendi zinciri yok: flop'u yok, çocuk ham portu kendisi
    // senkronlar — sv-emit o zinciri üretmez (ADR-0072), kısıt da yok.
    assert_eq!(names, vec![("u/rst_sync_c_stage0", "r", Some("fast_clk"))]);
}

/// ADR-0072: flop'suz, yalnız ham portu çocuğa geçiren ara seviyenin
/// zinciri tüketilmez; sv-emit onu üretmediği için SDC de kısıtlamaz.
/// Çocuğun OTOMATİK reset'li saatine bağlanan saatin zinciri ise
/// tüketilir (zincir çıkışı çocuğun `rst_n` portuna gider).
#[test]
fn reset_chain_only_where_consumed() {
    let pass_through = format!(
        "{ASYNC_DOMAINS}module Leaf {{\n    in c : clock @Fast\n    in r : reset(async, active_low)\n    in a : bool @Fast\n    out y : bool @Fast\n    \
         reg q : bool = false\n    on c {{ q <= a }}\n    y = q\n}}\n\
         module Top {{\n    in fast_clk : clock @Fast\n    in ext_rst_n : reset(async, active_low)\n    in a : bool @Fast\n    out y : bool @Fast\n    \
         let u = Leaf {{ c: fast_clk, r: ext_rst_n, a: a }}\n    y = u.y\n}}\n"
    );
    let r = collect(&pass_through);
    let top = r.modules.iter().find(|m| m.module == "Top").unwrap();
    assert!(
        top.reset_chains
            .iter()
            .all(|c| c.stages[0].starts_with("u/")),
        "{:?}",
        top.reset_chains
    );

    let auto_child = format!(
        "{ASYNC_DOMAINS}module Leaf {{\n    in c : clock @Fast\n    in a : bool @Fast\n    out y : bool @Fast\n    \
         reg q : bool = false\n    on c {{ q <= a }}\n    y = q\n}}\n\
         module Top {{\n    in fast_clk : clock @Fast\n    in ext_rst_n : reset(async, active_low)\n    in a : bool @Fast\n    out y : bool @Fast\n    \
         let u = Leaf {{ c: fast_clk, a: a }}\n    y = u.y\n}}\n"
    );
    let r = collect(&auto_child);
    let top = r.modules.iter().find(|m| m.module == "Top").unwrap();
    let stages: Vec<&str> = top
        .reset_chains
        .iter()
        .map(|c| c.stages[0].as_str())
        .collect();
    assert_eq!(stages, ["rst_sync_fast_clk_stage0"]);
}

// ═══ Domain alanları (#420, ADR-0140) ════════════════════════════

/// Saatin kenarı domain bildiriminin `clock` alanından gelir (ortak
/// okuyucu `DomainDecl::clock_edge`); yazılmamışsa yükselen kenar
/// (grammar-full.ebnf §3, ClockEdge; sv-mapping.md varsayılanı).
#[test]
fn a_clock_takes_the_edge_of_its_domain_declaration() {
    let src = "domain Fall { clock = negedge, frequency = 50.mhz }\n\
               domain Rise { frequency = 25.mhz }\n\
               module M {\n    in f_clk : clock @Fall\n    in r_clk : clock @Rise\n    \
               in a : bool @Fall\n    out y : bool @Rise\n    reg q : bool = false\n    \
               on f_clk { q <= a }\n    y = sync(q, r_clk)\n}\n";
    let r = collect(src);
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
    let edges: Vec<(&str, volt_ast::ClockEdge)> = r.modules[0]
        .clocks
        .iter()
        .map(|c| (c.port.as_str(), c.edge))
        .collect();
    assert_eq!(
        edges,
        [
            ("f_clk", volt_ast::ClockEdge::Negedge),
            ("r_clk", volt_ast::ClockEdge::Posedge)
        ]
    );
}

/// `reset = none` domain'inde ham reset zinciri yoktur; senkron reset'li
/// domain'de vardır (ADR-0065 §2). Alan ortak okuyucudan
/// (`DomainDecl::reset`), SV ile aynı alan.
#[test]
fn a_reset_free_domain_gets_no_reset_chain() {
    let module = |reset: &str| {
        format!(
            "domain D {{ clock = posedge, frequency = 50.mhz, reset = {reset} }}\n\
             module M {{\n    in clk : clock @D\n    in rst : reset(sync, active_high)\n    \
             in a : u8 @D\n    out y : u8 @D\n    reg q : u8 = 0\n    on clk {{ q <= a }}\n    y = q\n}}\n"
        )
    };
    let chains = |reset: &str| -> Vec<String> {
        let r = collect(&module(reset));
        r.modules[0]
            .reset_chains
            .iter()
            .map(|c| c.stages[0].clone())
            .collect()
    };
    assert_eq!(chains("sync active_high"), ["rst_sync_clk_stage0"]);
    assert!(chains("none").is_empty());
}

// ═══ Hücre adı tablosu: başka bir flop'u seçen desen (#219, ADR-0154) ═══
//
// Bir niteliğin ya da `sync()` aşamasının `<ad>_reg*` deseni modülün başka
// bir flop'unun hücresini (`<öteki>_reg…`) de seçiyorsa E0017. Tablo
// kullanıcı register'larını (struct alanları dahil), üretilen senkronizör
// ve reset zinciri register'larını ve yerleşik primitif örneklerini bilir.

fn one_clock(attrs: &str, body: &str) -> String {
    format!(
        "domain A {{ clock = posedge, reset = none, frequency = 100.mhz }}\n\
         domain B {{ clock = posedge, reset = none, frequency = 50.mhz }}\n\
         struct Pair {{ a : u8, b : u8 }}\n{attrs}\nmodule M {{\n    in clk : clock @A\n    \
         in b_clk : clock @B\n    in d : u8 @A\n    out q : u8 @A\n{body}\n}}\n"
    )
}

fn e0017_messages(r: &ConstraintResult) -> Vec<String> {
    r.diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "E0017")
        .map(|d| d.message.clone())
        .collect()
}

#[test]
fn attribute_pattern_selecting_another_register_is_e0017() {
    let r = collect(&one_clock(
        "",
        "    @multicycle(4)\n    reg slow : u8 = 0\n    reg slow_reg : u8 = 0\n    \
         on clk { slow <= d\n slow_reg <= slow }\n    q = slow_reg",
    ));
    let m = e0017_messages(&r);
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(
        m[0].contains("'slow_reg*'") && m[0].contains("'slow_reg'"),
        "{m:?}"
    );
}

#[test]
fn a_name_extending_the_target_without_reg_is_not_selected() {
    let r = collect(&one_clock(
        "",
        "    @multicycle(4)\n    reg slow : u8 = 0\n    reg slower : u8 = 0\n    reg slow_re : u8 = 0\n    \
         on clk { slow <= d\n slower <= slow\n slow_re <= slow }\n    q = slower ^ slow_re",
    ));
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
}

#[test]
fn struct_field_pattern_selecting_a_register_is_e0017() {
    let r = collect(&one_clock(
        "",
        "    @multicycle(2)\n    reg p : Pair = Pair { a: 0, b: 0 }\n    reg p_a_reg : u8 = 0\n    \
         on clk { p <= Pair { a: d, b: d }\n p_a_reg <= p.a }\n    q = p_a_reg ^ p.b",
    ));
    let m = e0017_messages(&r);
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(
        m[0].contains("'p_a_reg*'") && m[0].contains("'p_a_reg'"),
        "{m:?}"
    );
}

#[test]
fn fields_of_the_same_register_do_not_select_each_other() {
    // `p_a_reg*`'in seçtiği `p_a_reg_x` zaten aynı kısıtın hücresi.
    let src = one_clock(
        "struct Odd { a : u8, a_reg_x : u8 }",
        "    @false_path\n    reg p : Odd = Odd { a: 0, a_reg_x: 0 }\n    \
         on clk { p <= Odd { a: d, a_reg_x: d } }\n    q = p.a ^ p.a_reg_x",
    );
    let r = collect(&src);
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
}

#[test]
fn the_other_endpoint_of_the_same_rule_is_another_register() {
    let r = collect(&one_clock(
        "@timing(max_delay(x, x_reg_y) <= 5.ns)",
        "    reg x : u8 = 0\n    reg x_reg_y : u8 = 0\n    on clk { x <= d\n x_reg_y <= x }\n    q = x_reg_y",
    ));
    assert_eq!(e0017_messages(&r).len(), 1, "{:?}", e0017_messages(&r));
}

#[test]
fn every_colliding_endpoint_of_one_attribute_is_reported() {
    let r = collect(&one_clock(
        "@timing(max_delay(cfg, acc) <= 5.ns)",
        "    reg cfg : u8 = 0\n    reg cfg_reg_x : u8 = 0\n    reg acc : u8 = 0\n    reg acc_regs : u8 = 0\n    \
         on clk { cfg <= d\n cfg_reg_x <= d\n acc <= cfg\n acc_regs <= cfg_reg_x }\n    q = acc ^ acc_regs",
    ));
    let m = e0017_messages(&r);
    assert_eq!(m.len(), 2, "{m:?}");
    assert!(
        m[0].contains("'cfg_reg_x'") && m[1].contains("'acc_regs'"),
        "{m:?}"
    );
}

#[test]
fn sync_stage_pattern_selecting_a_register_is_e0017() {
    let r = collect(&one_clock(
        "",
        "    out y : bool @B\n    out z : bool @B\n    reg x : bool = false\n    on clk { x <= d[0] }\n    \
         reg sync_x_stage1_regq : bool = false\n    on b_clk { sync_x_stage1_regq <= y }\n    \
         y = sync(x, b_clk)\n    z = sync_x_stage1_regq\n    q = d",
    ));
    let m = e0017_messages(&r);
    assert_eq!(m.len(), 1, "ASYNC_REG ikinci aşamayı da adlandırır: {m:?}");
    assert!(m[0].contains("'sync_x_stage1_reg*'"), "{m:?}");
}

#[test]
fn sync_source_pattern_is_not_checked() {
    // `-from [get_cells {x_reg*}] -to [get_cells {sync_x_stage0_reg*}]`:
    // `x_reg*` `x_reg_b`'yi de seçer, ama `-to` aşaması yalnız `x`'ten
    // beslenir; yol kümesi değişmez (b04 ölçümü). ADR-0154 yalnız
    // niteliklerin ve senkronizör aşamalarının desenini denetler.
    let r = collect(&one_clock(
        "",
        "    out y : bool @B\n    out y2 : bool @B\n    reg x : bool = false\n    reg x_reg_b : bool = false\n    \
         on clk { x <= d[0]\n x_reg_b <= d[1] }\n    y = sync(x, b_clk)\n    y2 = sync(x_reg_b, b_clk)\n    q = d",
    ));
    assert!(e0017_messages(&r).is_empty(), "{:?}", e0017_messages(&r));
}

#[test]
fn attribute_pattern_selecting_a_generated_synchronizer_is_e0017() {
    // `sync_d_reg*` üretilen `sync_d_reg_src` ve `sync_d_reg_stage0/1`'i seçer.
    let r = collect(&one_clock(
        "",
        "    in d_reg : bool @A\n    out y : bool @B\n    @false_path\n    reg sync_d : u8 = 0\n    \
         on clk { sync_d <= d }\n    y = sync(d_reg, b_clk)\n    q = sync_d",
    ));
    let m = e0017_messages(&r);
    assert!(!m.is_empty(), "{:?}", codes(&r.diagnostics));
    assert!(
        m.iter()
            .all(|s| s.contains("'sync_d_reg*'") && s.contains("synchronizer of 'd_reg'")),
        "{m:?}"
    );
}

#[test]
fn attribute_pattern_selecting_a_reset_synchronizer_is_e0017() {
    let src = "domain R { clock = posedge, reset = sync active_high, frequency = 100.mhz }\n\
               module M {\n    in reg_clk : clock @R\n    in ext_rst : reset(sync, active_high)\n    \
               in d : u8 @R\n    out q : u8 @R\n    @false_path\n    reg rst_sync : u8 = 0\n    \
               on reg_clk { rst_sync <= d }\n    q = rst_sync\n}\n";
    let r = collect(src);
    let m = e0017_messages(&r);
    assert_eq!(m.len(), 1, "{:?}", codes(&r.diagnostics));
    assert!(
        m[0].contains("'rst_sync_reg*'") && m[0].contains("reset synchronizer of clock 'reg_clk'"),
        "{m:?}"
    );
}

#[test]
fn attribute_pattern_selecting_a_builtin_instance_is_e0017_unless_it_has_no_flop() {
    let stateful = one_clock(
        "",
        "    @false_path\n    reg f : u8 = 0\n    on clk { f <= d }\n    \
         let f_reg_q = SyncFifo<u8, 4> { clk: clk, wr_data: d, wr_en: true, rd_en: true }\n    \
         q = f ^ f_reg_q.rd_data",
    );
    let m = e0017_messages(&collect(&stateful));
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("SyncFifo instance 'f_reg_q'"), "{m:?}");
    // PriorityArbiter durumsuzdur: flop'u yok, desen bir şey seçmez.
    let stateless = one_clock(
        "",
        "    out g : bits<4> @A\n    @false_path\n    reg f : u8 = 0\n    on clk { f <= d }\n    \
         let f_reg_a = PriorityArbiter<4> { clk: clk, req: d[3:0] as bits<4> }\n    g = f_reg_a.grant\n    q = f",
    );
    let r = collect(&stateless);
    assert!(e0017_messages(&r).is_empty(), "{:?}", e0017_messages(&r));
}

#[test]
fn a_child_module_collision_is_reported_once_at_its_attribute() {
    let src = "domain A { clock = posedge, reset = none, frequency = 100.mhz }\n\
               module Sub {\n    in clk : clock @A\n    in d : u8 @A\n    out q : u8 @A\n    \
               @multicycle(3)\n    reg acc : u8 = 0\n    reg acc_reg : u8 = 0\n    \
               on clk { acc <= d\n acc_reg <= acc }\n    q = acc_reg\n}\n\
               module Top {\n    in clk : clock @A\n    in d : u8 @A\n    out q : u8 @A\n    out q2 : u8 @A\n    \
               let u = Sub { clk: clk, d: d }\n    let u_2 = Sub { clk: clk, d: d }\n    q = u.q\n    q2 = u_2.q\n}\n";
    let r = collect(src);
    assert_eq!(e0017_messages(&r).len(), 1, "{:?}", e0017_messages(&r));
}

#[test]
fn each_attribute_on_the_register_reports_its_own_collision() {
    let r = collect(&one_clock(
        "@timing(max_delay(slow, acc) <= 5.ns)",
        "    @multicycle(4)\n    reg slow : u8 = 0\n    reg slow_reg : u8 = 0\n    reg acc : u8 = 0\n    \
         on clk { slow <= d\n slow_reg <= slow\n acc <= slow }\n    q = slow_reg ^ acc",
    ));
    assert_eq!(e0017_messages(&r).len(), 2, "{:?}", e0017_messages(&r));
}

#[test]
fn one_pattern_selecting_two_registers_reports_each() {
    let r = collect(&one_clock(
        "",
        "    @multicycle(4)\n    reg slow : u8 = 0\n    reg slow_reg : u8 = 0\n    reg slow_regx : u8 = 0\n    \
         on clk { slow <= d\n slow_reg <= slow\n slow_regx <= slow }\n    q = slow_reg ^ slow_regx",
    ));
    let m = e0017_messages(&r);
    assert_eq!(m.len(), 2, "{m:?}");
    assert!(
        m[0].contains("'slow_reg'") && m[1].contains("'slow_regx'"),
        "{m:?}"
    );
}

#[test]
fn a_struct_register_selected_by_a_pattern_is_one_diagnostic() {
    // `q_reg*` `q_reg`'in iki alanını da seçer: bir sahip, bir tanı.
    let r = collect(&one_clock(
        "",
        "    @false_path\n    reg q_r : u8 = 0\n    reg q_r_reg : Pair = Pair { a: 0, b: 0 }\n    \
         on clk { q_r <= d\n q_r_reg <= Pair { a: q_r, b: d } }\n    q = q_r_reg.a ^ q_r_reg.b",
    ));
    let m = e0017_messages(&r);
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("field 'a' of register 'q_r_reg'"), "{m:?}");
}

fn e0017_helps(r: &ConstraintResult) -> Vec<String> {
    r.diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "E0017")
        .map(|d| d.help.clone().unwrap_or_default())
        .collect()
}

#[test]
fn the_suggested_name_is_not_one_already_in_use() {
    let r = collect(&one_clock(
        "",
        "    @multicycle(4)\n    reg slow : u8 = 0\n    reg slow_reg : u8 = 0\n    reg slow_r : u8 = 0\n    \
         on clk { slow <= d\n slow_reg <= slow\n slow_r <= slow }\n    q = slow_reg ^ slow_r",
    ));
    let h = e0017_helps(&r);
    assert_eq!(h.len(), 1, "{h:?}");
    assert!(
        h[0].contains("rename 'slow_reg'") && h[0].contains("for example to 'slow_q'"),
        "{h:?}"
    );
}

/// Önerilen ad modülde bir `let`, `wire` ya da örnek adıysa da kullanılmaz
/// (yalnız register değil; mutasyon kapısı, `Scope::declares`).
#[test]
fn the_suggested_name_is_not_a_net_or_an_instance_name() {
    for taken in [
        "    let slow_r = d ^ 1",
        "    wire slow_r : u8\n    slow_r = d ^ 1",
        "    let slow_r = Counter<8> { clk: clk, enable: true, clear: false }",
    ] {
        let r = collect(&one_clock(
            "",
            &format!(
                "    @multicycle(4)\n    reg slow : u8 = 0\n    reg slow_reg : u8 = 0\n{taken}\n    \
                 on clk {{ slow <= d\n slow_reg <= slow }}\n    q = slow_reg"
            ),
        ));
        let h = e0017_helps(&r);
        assert_eq!(h.len(), 1, "{taken}: {h:?}");
        assert!(h[0].contains("for example to 'slow_q'"), "{taken}: {h:?}");
    }
}

#[test]
fn the_suggested_name_does_not_make_a_new_collision() {
    // `slow_reg` de kısıtlı: `slow_r` olsa deseni `slow_r_reg*`, `slow_r_regz`'yi
    // seçerdi. Öneri bir sonraki adı verir.
    let r = collect(&one_clock(
        "",
        "    @multicycle(4)\n    reg slow : u8 = 0\n    @false_path\n    reg slow_reg : u8 = 0\n    \
         reg slow_r_regz : u8 = 0\n    \
         on clk { slow <= d\n slow_reg <= slow\n slow_r_regz <= slow }\n    q = slow_reg ^ slow_r_regz",
    ));
    let h = e0017_helps(&r);
    assert_eq!(h.len(), 1, "{h:?}");
    assert!(h[0].contains("for example to 'slow_q'"), "{h:?}");
}

#[test]
fn no_name_is_suggested_when_reg_is_in_a_generated_prefix() {
    // `rst_sync_reg_clk_stage0`: `_reg` saat portunun adında değil, üretilen
    // önekin sınırında; yardım iki addan birini değiştirmeyi söyler.
    let src = "domain R { clock = posedge, reset = sync active_high, frequency = 100.mhz }\n\
               module M {\n    in reg_clk : clock @R\n    in ext_rst : reset(sync, active_high)\n    \
               in d : u8 @R\n    out q : u8 @R\n    @false_path\n    reg rst_sync : u8 = 0\n    \
               on reg_clk { rst_sync <= d }\n    q = rst_sync\n}\n";
    let h = e0017_helps(&collect(src));
    assert_eq!(h.len(), 1, "{h:?}");
    assert!(h[0].contains("rename 'reg_clk' or 'rst_sync'"), "{h:?}");
    assert!(!h[0].contains("for example"), "{h:?}");
}

// ═══ Yerleşik primitifin ve reset zincirinin desenleri, örnek adları (#527, ADR-0189) ═══
//
// ADR-0154'ün tablosu üç kullanıma genişler: yerleşik CDC primitifinin
// `-to` ve ASYNC_REG desenleri, ham reset zincirinin ASYNC_REG deseni;
// tablo kullanıcı modülü örneklerini de bilir. Primitifin `-from` deseni
// `sync()` kaynağı gibi denetlenmez: `-to` hücresi yalnız kendi
// kaynağından beslenir, seçilen öteki flop'tan ona yol yoktur.

/// AsyncFifo `fifo` (yazma `clk`, okuma `b_clk`) ve gövde.
fn fifo_module(body: &str) -> String {
    one_clock(
        "",
        &format!(
            "    in we : bool @A\n    in re : bool @B\n    out rq : u8 @B\n    \
             let fifo = AsyncFifo<u8, 16> {{ wr_clk: clk, rd_clk: b_clk, wr_en: we, wr_data: d, rd_en: re }}\n    \
             rq = fifo.rd_data\n{body}"
        ),
    )
}

#[test]
fn builtin_crossing_destination_pattern_selecting_a_register_is_e0017() {
    // `-to [get_cells {fifo_wgray_s0_reg*}]` (ve ASYNC_REG) kullanıcının
    // `fifo_wgray_s0_regq`'sunu da seçer: `fifo_wgray_regx → fifo_wgray_s0_regq`
    // yolu gevşerdi.
    let r = collect(&fifo_module(
        "    reg fifo_wgray_regx : u8 = 0\n    reg fifo_wgray_s0_regq : u8 = 0\n    \
         on clk { fifo_wgray_regx <= d\n fifo_wgray_s0_regq <= fifo_wgray_regx }\n    q = fifo_wgray_s0_regq",
    ));
    let m = e0017_messages(&r);
    assert_eq!(m.len(), 1, "{:?}", codes(&r.diagnostics));
    assert_eq!(
        m[0],
        "constraint pattern 'fifo_wgray_s0_reg*' of AsyncFifo instance 'fifo' also selects the cells of register 'fifo_wgray_s0_regq'"
    );
    let h = e0017_helps(&r);
    assert!(
        h[0].contains("rename 'fifo_wgray_s0_regq'")
            && h[0].contains("for example to 'fifo_wgray_s0_rq'"),
        "{h:?}"
    );
}

#[test]
fn builtin_crossing_source_pattern_is_not_checked() {
    // `-from [get_cells {fifo_wgray_reg*}]` seçer, ama `fifo_wgray_s0` yalnız
    // `fifo_wgray`'den beslenir: yol kümesi değişmez (#527 ölçümü).
    let r = collect(&fifo_module(
        "    reg fifo_wgray_regx : u8 = 0\n    reg fifo_mem_regx : u8 = 0\n    \
         on clk { fifo_wgray_regx <= d\n fifo_mem_regx <= d }\n    q = fifo_wgray_regx ^ fifo_mem_regx",
    ));
    assert!(e0017_messages(&r).is_empty(), "{:?}", e0017_messages(&r));
}

#[test]
fn builtin_async_reg_only_and_destination_only_patterns_are_checked() {
    // `fifo_rgray_s1` yalnız ASYNC_REG listesinde, `fifo_rd_data` yalnız
    // veri geçişinin `-to`'sunda.
    for (reg, pattern) in [
        ("fifo_rgray_s1_regq", "fifo_rgray_s1_reg*"),
        ("fifo_rd_data_regq", "fifo_rd_data_reg*"),
    ] {
        let r = collect(&fifo_module(&format!(
            "    reg {reg} : u8 = 0\n    on clk {{ {reg} <= d }}\n    q = {reg}"
        )));
        let m = e0017_messages(&r);
        assert_eq!(m.len(), 1, "{reg}: {:?}", codes(&r.diagnostics));
        assert!(
            m[0].contains(&format!("'{pattern}'")) && m[0].contains(&format!("register '{reg}'")),
            "{m:?}"
        );
    }
}

#[test]
fn every_crossing_primitive_checks_its_patterns() {
    // HandshakeSync, PulseSync ve AsyncDualPortRam'in `-to` hücreleri.
    for (inst, reg) in [
        (
            "out o : u8 @B\n    let h = HandshakeSync<u8> { src_clk: clk, dst_clk: b_clk, data_in: d, send: true }\n    o = h.data_out",
            "h_req_s0_regq",
        ),
        (
            "out o : bool @B\n    let h = PulseSync { src_clk: clk, dst_clk: b_clk, pulse_in: true }\n    o = h.pulse_out",
            "h_sync0_regq",
        ),
        (
            "out o : u8 @B\n    let h = AsyncDualPortRam<u8, 16> { wr_clk: clk, rd_clk: b_clk, wr_en: true, wr_addr: d[3:0] as bits<4>, wr_data: d, rd_addr: 0 as bits<4> }\n    o = h.rd_data",
            "h_rd_data_regq",
        ),
    ] {
        let r = collect(&one_clock(
            "",
            &format!("    {inst}\n    reg {reg} : u8 = 0\n    on clk {{ {reg} <= d }}\n    q = {reg}"),
        ));
        let m = e0017_messages(&r);
        assert_eq!(m.len(), 1, "{reg}: {:?}", codes(&r.diagnostics));
        assert!(m[0].contains(&format!("register '{reg}'")), "{m:?}");
    }
}

#[test]
fn a_builtin_collision_in_a_child_module_is_reported_once() {
    let src = "domain A { clock = posedge, reset = none, frequency = 100.mhz }\n\
               domain B { clock = posedge, reset = none, frequency = 50.mhz }\n\
               module Sub {\n    in clk : clock @A\n    in b_clk : clock @B\n    in d : u8 @A\n    out q : u8 @A\n    \
               out rq : u8 @B\n    \
               let fifo = AsyncFifo<u8, 16> { wr_clk: clk, rd_clk: b_clk, wr_en: true, wr_data: d, rd_en: true }\n    \
               rq = fifo.rd_data\n    reg fifo_wgray_s1_regq : u8 = 0\n    on clk { fifo_wgray_s1_regq <= d }\n    \
               q = fifo_wgray_s1_regq\n}\n\
               module Top {\n    in clk : clock @A\n    in b_clk : clock @B\n    in d : u8 @A\n    out q : u8 @A\n    \
               out q2 : u8 @A\n    out r : u8 @B\n    out r2 : u8 @B\n    \
               let u = Sub { clk: clk, b_clk: b_clk, d: d }\n    let u_2 = Sub { clk: clk, b_clk: b_clk, d: d }\n    \
               q = u.q\n    q2 = u_2.q\n    r = u.rq\n    r2 = u_2.rq\n}\n";
    let r = collect(src);
    assert_eq!(e0017_messages(&r).len(), 1, "{:?}", e0017_messages(&r));
}

/// Ham reset portu `rst` (`reset = async`) `clk`'nin alanını besler: zincir
/// `rst_sync_clk_stage0/1`, XDC'de ASYNC_REG.
fn raw_reset_module(body: &str) -> String {
    format!(
        "domain R {{ clock = posedge, reset = async active_low, frequency = 100.mhz }}\n\
         module M {{\n    in clk : clock @R\n    in rst_n : reset(async, active_low)\n    \
         in d : u8 @R\n    out q : u8 @R\n{body}\n}}\n"
    )
}

#[test]
fn reset_synchronizer_pattern_selecting_a_register_is_e0017() {
    let r = collect(&raw_reset_module(
        "    reg rst_sync_clk_stage1_regx : u8 = 0\n    on clk { rst_sync_clk_stage1_regx <= d }\n    \
         q = rst_sync_clk_stage1_regx",
    ));
    let m = e0017_messages(&r);
    assert_eq!(m.len(), 1, "{:?}", codes(&r.diagnostics));
    assert_eq!(
        m[0],
        "constraint pattern 'rst_sync_clk_stage1_reg*' of the reset synchronizer of clock 'clk' also selects the cells of register 'rst_sync_clk_stage1_regx'"
    );
    let clean = collect(&raw_reset_module(
        "    reg rst_sync_clk_stage1x : u8 = 0\n    on clk { rst_sync_clk_stage1x <= d }\n    q = rst_sync_clk_stage1x",
    ));
    assert!(
        e0017_messages(&clean).is_empty(),
        "{:?}",
        e0017_messages(&clean)
    );
}

/// `slow` kısıtlı; alt modül `Sub` örneği adının sonuna göre seçilir ya da
/// seçilmez.
fn instance_module(attr_target: &str, inst: &str) -> String {
    format!(
        "domain A {{ clock = posedge, reset = none, frequency = 100.mhz }}\n\
         module Sub {{\n    in clk : clock @A\n    in a : u8 @A\n    out y : u8 @A\n    reg r : u8 = 0\n    \
         on clk {{ r <= a }}\n    y = r\n}}\n\
         module M {{\n    in clk : clock @A\n    in d : u8 @A\n    out q : u8 @A\n    out z : u8 @A\n    \
         {attr_target}\n    reg slow : u8 = 0\n    on clk {{ slow <= d }}\n    q = slow\n    \
         let {inst} = Sub {{ clk: clk, a: slow }}\n    z = {inst}.y\n}}\n"
    )
}

#[test]
fn an_instance_whose_name_starts_with_a_constrained_register_reg_is_e0017() {
    let r = collect(&instance_module("@multicycle(2)", "slow_reg_u"));
    let m = e0017_messages(&r);
    assert_eq!(m.len(), 1, "{:?}", codes(&r.diagnostics));
    assert_eq!(
        m[0],
        "constraint pattern 'slow_reg*' of 'slow' also selects the cells of Sub instance 'slow_reg_u'"
    );
    let h = e0017_helps(&r);
    assert!(
        h[0].contains("rename 'slow_reg_u'") && h[0].contains("for example to 'slow_r_u'"),
        "{h:?}"
    );
    let r = collect(&instance_module("@false_path", "slow_u"));
    assert!(e0017_messages(&r).is_empty(), "{:?}", e0017_messages(&r));
}

#[test]
fn an_extern_instance_and_a_builtin_destination_select_instances_too() {
    // Extern örneği de bir hücredir; primitifin `-to` deseni de onu seçer.
    let src = one_clock(
        "extern module Box { in clk : clock in a : u8 out y : u8 }",
        "    in we : bool @A\n    in re : bool @B\n    out rq : u8 @B\n    out z : u8 @A\n    \
         let fifo = AsyncFifo<u8, 16> { wr_clk: clk, rd_clk: b_clk, wr_en: we, wr_data: d, rd_en: re }\n    \
         rq = fifo.rd_data\n    let fifo_wgray_s0_reg_b = Box { clk: clk, a: d }\n    z = fifo_wgray_s0_reg_b.y\n    q = d",
    );
    let m = e0017_messages(&collect(&src));
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("Box instance 'fifo_wgray_s0_reg_b'"), "{m:?}");
}

// ═══ Struct tipli port uçları (#229, ADR-0190) ═══════════════════════
//
// Struct tipli port SV'de alan başına bir porttur (ADR-0077 Karar 5):
// kısıt her alan portunu adlandırır (`get_ports {cfg_a cfg_b}`), alt
// modülde her alan pinini. `struct port` bundle'ı uç olamaz: E0017.

fn struct_port_module(attr: &str, decl: &str, body: &str) -> String {
    format!(
        "domain A {{ clock = posedge, reset = none, frequency = 100.mhz }}\n\
         struct Cfg {{ a : u8, b : u8 }}\n\
         struct Nest {{ i : Cfg, c : bool }}\n\
         struct port Link {{ out a : u8, out b : u8 }}\n{attr}\n\
         module M {{\n    in clk : clock @A\n{decl}\n    out q : u8 @A\n    reg r : u8 = 0\n{body}\n    q = r\n}}\n"
    )
}

fn ports(names: &[&str]) -> Option<Target> {
    Some(Target::Ports(names.iter().map(|s| s.to_string()).collect()))
}

#[test]
fn false_path_on_a_struct_input_port_names_every_field_port() {
    let r = collect(&struct_port_module(
        "",
        "    @false_path\n    in cfg : Cfg @A",
        "    on clk { r <= cfg.a ^ cfg.b }",
    ));
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
    let p = &r.modules[0].paths[0];
    assert_eq!(p.from, ports(&["cfg_a", "cfg_b"]));
    assert_eq!(p.to, None);
}

#[test]
fn multicycle_on_a_struct_output_port_and_module_endpoints_name_every_field_port() {
    let out = collect(&struct_port_module(
        "",
        "    in d : u8 @A\n    @multicycle(2)\n    out o : Cfg @A",
        "    on clk { r <= d }\n    o = Cfg { a: r, b: d }",
    ));
    assert!(out.diagnostics.is_empty(), "{:?}", codes(&out.diagnostics));
    assert_eq!(out.modules[0].paths[0].to, ports(&["o_a", "o_b"]));
    let module = collect(&struct_port_module(
        "@timing(max_delay(n, r) <= 5.ns)",
        "    in n : Nest @A",
        "    on clk { r <= n.i.a ^ n.i.b ^ (n.c as u8) }",
    ));
    assert!(
        module.diagnostics.is_empty(),
        "{:?}",
        codes(&module.diagnostics)
    );
    let p = &module.modules[0].paths[0];
    assert_eq!(p.from, ports(&["n_i_a", "n_i_b", "n_c"]));
    assert_eq!(p.to, Some(Target::Cells(vec!["r".into()])));
}

#[test]
fn a_struct_port_of_a_child_module_names_every_field_pin() {
    let src = "domain A { clock = posedge, reset = none, frequency = 100.mhz }\n\
               struct Cfg { a : u8, b : u8 }\n\
               module Sub {\n    in clk : clock @A\n    @false_path\n    in cfg : Cfg @A\n    out q : u8 @A\n    \
               reg r : u8 = 0\n    on clk { r <= cfg.a ^ cfg.b }\n    q = r\n}\n\
               module Top {\n    in clk : clock @A\n    in c : Cfg @A\n    out q : u8 @A\n    \
               let u = Sub { clk: clk, cfg: c }\n    q = u.q\n}\n";
    let r = collect(src);
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
    let top = r.modules.iter().find(|m| m.module == "Top").expect("Top");
    assert_eq!(
        top.paths[0].from,
        Some(Target::Pins(vec!["u/cfg_a".into(), "u/cfg_b".into()]))
    );
}

#[test]
fn a_plain_port_stays_one_port() {
    let r = collect(&struct_port_module(
        "",
        "    @false_path\n    in cfg_a : u8 @A",
        "    on clk { r <= cfg_a }",
    ));
    assert_eq!(
        r.modules[0].paths[0].from,
        Some(Target::Port("cfg_a".into()))
    );
}

#[test]
fn false_path_or_multicycle_on_a_bundle_port_is_e0017() {
    for attr in ["@false_path", "@multicycle(2)"] {
        let r = collect(&struct_port_module(
            "",
            &format!("    {attr}\n    in lk : Link @A"),
            "    on clk { r <= lk.a ^ lk.b }",
        ));
        let d: Vec<_> = r
            .diagnostics
            .iter()
            .filter(|d| d.code.as_str() == "E0017")
            .collect();
        assert_eq!(
            d.len(),
            1,
            "{attr}: bundle'ın iki alanı, tek tanı: {:?}",
            codes(&r.diagnostics)
        );
        let label = &d[0].spans[0].label;
        assert!(
            label.contains("'lk' is a bundle port ('struct port Link')"),
            "{label}"
        );
        assert!(r.modules[0].paths.is_empty(), "{attr}: kısıt yazılmaz");
    }
}

// ═══ Örnek saat çıkışı (#514, ADR-0157) ═══════════════════════════

/// Frekanslı alanlı PLL çıkışı (Core 100 MHz) ve saat tamponu çıkışı
/// (`@i`: girişinin alanı, Osc) çocuk saat portlarına bağlı.
const PLL_AND_BUFFER: &str = "domain Osc  { clock = posedge, reset = none, frequency = 50.mhz }
domain Core { clock = posedge, reset = none, frequency = 100.mhz }
domain Io   { clock = posedge, reset = none }
extern module Pll {
    in  refclk : clock @Osc
    out c0     : clock @Core
    out c1     : clock @Io
}
extern module Bufg {
    in  i : clock
    out o : clock @i
}
module Child {
    in  clk  : clock @Core
    in  oclk : clock @Osc
    out q    : bool @Osc
    reg n : u8 = 0
    reg hit : bool = false
    on clk {
        n <= n + 1
        hit <= n == 255
    }
    q = sync(hit, oclk)
}
module Slow {
    in  clk : clock @Io
    in  d   : bool @Io
    out q   : bool @Io
    reg r : bool = false
    on clk { r <= d }
    q = r
}
module Top {
    in  osc : clock @Osc
    out q   : bool @Osc
    out q2  : bool @Io
    let p = Pll { refclk: osc }
    let b = Bufg { i: osc }
    let c = Child { clk: p.c0, oclk: b.o }
    let s = Slow { clk: p.c1, d: false }
    let c2 = Child { clk: p.c0, oclk: osc }
    q = c.q
    q2 = s.q
}
";

#[test]
fn instance_clock_output_enters_the_model_without_a_create_clock() {
    let r = collect(PLL_AND_BUFFER);
    assert!(r.diagnostics.is_empty(), "{:?}", codes(&r.diagnostics));
    let top = r.modules.iter().find(|m| m.module == "Top").unwrap();
    let names: Vec<&str> = top.clocks.iter().map(|c| c.port.as_str()).collect();
    // b.o is osc (the buffer's output is in the domain of its input); p.c0
    // is listed once although two children are bound to it.
    assert_eq!(names, ["osc", "p.c0", "p.c1"]);
    let c0 = &top.clocks[1];
    assert_eq!(c0.domain, "Core");
    assert_eq!(c0.freq_hz, Some(100_000_000));
    assert_eq!(c0.period_ps(), Some(10_000));
    assert!(c0.domain_span.is_some());
    let inst = c0.instance.as_ref().unwrap();
    assert_eq!(
        (
            inst.pin.as_str(),
            inst.local.as_str(),
            inst.module.as_str(),
            inst.child.as_str()
        ),
        ("p/c0", "p.c0", "Top", "Child")
    );
    assert!(!c0.creates_clock());
    assert!(top.clocks[0].creates_clock());
    assert_eq!(top.clocks[2].freq_hz, None);
    assert!(!top.clocks[2].creates_clock());
    let defined: Vec<&str> = top.defined_clocks().map(|c| c.port.as_str()).collect();
    assert_eq!(defined, ["osc"]);
    // Three domains, one clock with a create_clock: no async group.
    assert_eq!(top.groups.len(), 3);
    assert!(top.async_groups().is_empty());
    // The bridges name the clocks; the buffer's output is osc.
    let names: Vec<(&str, Option<&str>, Option<&str>)> = top
        .bridges
        .iter()
        .map(|b| {
            (
                b.name.as_str(),
                b.from_clock.as_deref(),
                b.to_clock.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        names,
        [
            ("c/sync_hit", Some("p.c0"), Some("osc")),
            ("c2/sync_hit", Some("p.c0"), Some("osc")),
        ]
    );
}

#[test]
fn instance_clock_with_a_frequency_gets_one_w0022_and_one_without_none() {
    let r = collect(PLL_AND_BUFFER);
    let w = r.missing_frequency_warnings();
    let msgs: Vec<&str> = w.iter().map(|d| d.message.as_str()).collect();
    // Io has no frequency: its W0022 is the child's clock port (Slow.clk),
    // not p.c1. p.c0 is named once, at the binding found earliest.
    assert_eq!(
        msgs,
        [
            "domain 'Io' has no frequency; no create_clock emitted for 'clk'",
            "instance clock 'p.c0' gets no create_clock in the constraint files of 'Top'",
        ]
    );
    let d = &w[1];
    assert_eq!(d.code.as_str(), "W0022");
    assert!(d
        .help
        .as_deref()
        .unwrap()
        .contains("add a create_clock on pin 'p/c0'"));
    assert!(d
        .help
        .as_deref()
        .unwrap()
        .contains("the constraint files of 'Child'"));
    let p = d.primary_span().unwrap();
    let src = PLL_AND_BUFFER;
    assert_eq!(&src[p.span.start as usize..p.span.end as usize], "p.c0");
    assert!(PLL_AND_BUFFER[..p.span.start as usize].ends_with("let c = Child { clk: "));
}

#[test]
fn clock_groups_keep_to_the_clocks_with_a_create_clock() {
    let src = "domain Osc  { clock = posedge, reset = none, frequency = 50.mhz }
domain Aux  { clock = posedge, reset = none, frequency = 25.mhz }
domain Core { clock = posedge, reset = none, frequency = 100.mhz }
extern module Pll {
    in  refclk : clock @Osc
    out c0     : clock @Core
}
module Child {
    in  clk : clock @Core
    in  d   : bool @Core
    out q   : bool @Core
    reg r : bool = false
    on clk { r <= d }
    q = r
}
module Top {
    in  osc : clock @Osc
    in  aux : clock @Aux
    in  a   : bool @Aux
    out y   : bool @Aux
    out q   : bool @Core
    reg r : bool = false
    on aux { r <= a }
    y = r
    let p = Pll { refclk: osc }
    let c = Child { clk: p.c0, d: false }
    q = c.q
}
";
    let r = collect(src);
    let top = r.modules.iter().find(|m| m.module == "Top").unwrap();
    assert_eq!(top.groups.len(), 3);
    assert_eq!(
        top.async_groups(),
        vec![vec!["osc".to_string()], vec!["aux".to_string()]]
    );
}

/// Saat tamponunun çıkışı girişinin saatidir (ADR-0157 Karar 1): çocuğun
/// `@timing(clk >= F)` gereksinimi, çocuk doğrudan o porta bağlanmış gibi
/// üst saate karşı denetlenir (ADR-0054). 50 MHz < 80 MHz: E0017; 100 MHz
/// gereksinimi karşılar.
#[test]
fn child_timing_requirement_through_a_clock_buffer_is_checked_against_the_input_clock() {
    let src = |mhz: u32| {
        format!(
            "domain Osc {{ clock = posedge, reset = none, frequency = {mhz}.mhz }}
extern module Bufg {{
    in  i : clock
    out o : clock @i
}}
@timing(clk >= 80.mhz)
module Child {{
    in  clk : clock
    in  d   : bool @clk
    out q   : bool @clk
    reg r : bool = false
    on clk {{ r <= d }}
    q = r
}}
module Top {{
    in  osc : clock @Osc
    in  d   : bool @Osc
    out q   : bool @Osc
    let b = Bufg {{ i: osc }}
    let c = Child {{ clk: b.o, d: d }}
    q = c.q
}}
"
        )
    };
    let slow = collect(&src(50));
    assert_eq!(codes(&slow.diagnostics), ["E0017"]);
    assert!(
        slow.diagnostics[0]
            .message
            .contains("requires 'clk' >= 80000000 Hz, but its domain 'Osc' runs at 50000000 Hz"),
        "{}",
        slow.diagnostics[0].message
    );
    let fast = collect(&src(100));
    assert!(
        fast.diagnostics.is_empty(),
        "{:?}",
        codes(&fast.diagnostics)
    );
}

#[test]
fn a_timing_attribute_on_a_handshake_port_is_e0017() {
    // Yerleşik `Handshake<T>` da bundle'dır: alanları (`valid`, `ready`,
    // `data`) kendi yönleri olan ayrı portlardır (ADR-0050, ADR-0190).
    let r = collect(
        "domain A { clock = posedge, reset = none, frequency = 100.mhz }\n\
         module M {\n    in clk : clock @A\n    @multicycle(2)\n    in rx : Handshake<u8> @A\n    \
         out q : u8 @A\n    reg r : u8 = 0\n    on clk { if rx.fired { r <= rx.data } }\n    \
         rx.ready = true\n    q = r\n}\n",
    );
    let d: Vec<_> = r
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "E0017")
        .collect();
    assert_eq!(d.len(), 1, "{:?}", codes(&r.diagnostics));
    assert!(
        d[0].spans[0]
            .label
            .contains("'rx' is a bundle port ('Handshake')"),
        "{}",
        d[0].spans[0].label
    );
}

#[test]
fn a_bundle_port_attribute_of_an_instantiated_child_is_reported_once() {
    let src = "domain A { clock = posedge, reset = none, frequency = 100.mhz }\n\
               struct port Link { out a : u8, out b : u8 }\n\
               module Sub {\n    in clk : clock @A\n    @false_path\n    in lk : Link @A\n    out q : u8 @A\n    \
               reg r : u8 = 0\n    on clk { r <= lk.a ^ lk.b }\n    q = r\n}\n\
               module Top {\n    in clk : clock @A\n    in lk : Link @A\n    out q : u8 @A\n    \
               out q2 : u8 @A\n    let u = Sub { clk: clk, lk: lk }\n    \
               let u_2 = Sub { clk: clk, lk: lk }\n    q = u.q\n    q2 = u_2.q\n}\n";
    let r = collect(src);
    let n = r
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "E0017")
        .count();
    assert_eq!(n, 1, "{:?}", codes(&r.diagnostics));
    for m in &r.modules {
        assert!(
            m.paths
                .iter()
                .all(|p| !matches!(p.kind, PathKind::FalsePath)),
            "{}: bundle portunun niteliği kısıt yazmaz",
            m.module
        );
    }
}

#[test]
fn a_field_port_target_names_its_ports_joined_by_spaces() {
    assert_eq!(
        Target::Ports(vec!["cfg_a".into(), "cfg_b".into()]).name(),
        "cfg_a cfg_b"
    );
    assert_eq!(
        Target::Pins(vec!["u/cfg_a".into(), "u/cfg_b".into()]).name(),
        "u/cfg_a u/cfg_b"
    );
}
