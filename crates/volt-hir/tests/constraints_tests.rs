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
    assert_eq!(p.from, Some(Target::Cells("cfg_r".into())));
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
    assert_eq!(p.to, Some(Target::Cells("r".into())));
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
    assert_eq!(b.rules[0].from, Some(Target::Cells("r".into())));
    assert_eq!(b.rules[0].to, Some(Target::Cells("sync_r_stage0".into())));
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
    assert_eq!(b.rules[0].from, Some(Target::Cells("sync_a_src".into())));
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
    assert_eq!(b[0].rules[0].from, Some(Target::Cells("f_rgray".into())));
    assert_eq!(b[0].rules[0].to, Some(Target::Cells("f_rgray_s0".into())));
    assert_eq!(
        b[0].async_regs,
        vec!["f_rgray_s0", "f_rgray_s1", "f_wgray_s0", "f_wgray_s1"]
    );
    assert_eq!(b[1].rules.len(), 3);
    assert_eq!(b[1].async_regs.len(), 4);
    assert_eq!(b[2].rules[0].to, Some(Target::Cells("ps_sync0".into())));
    assert_eq!(b[2].async_regs, vec!["ps_sync0", "ps_sync1", "ps_sync2"]);
    assert_eq!(b[3].rules[0].from, Some(Target::Cells("ram_mem".into())));
    assert_eq!(b[3].rules[0].to, Some(Target::Cells("ram_rd_data".into())));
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
    assert_eq!(b.rules[0].from, Some(Target::Cells("u/sync_a_src".into())));
    assert_eq!(b.async_regs[0], "u/sync_a_stage0");
    // Alt modülün @false_path'i üstte önekli, alt modülün portu get_pins.
    assert_eq!(top.paths.len(), 1);
    assert_eq!(top.paths[0].from, Some(Target::Pin("w/ctl".into())));
    assert_eq!(top.paths[0].to, Some(Target::Cells("w/out_r".into())));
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
