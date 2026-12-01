//! The capture clock of a `sync()` source, two ways (ADR-0153, ADR-0156):
//!
//! - volt-hir: domain inference records it (`DomainResult::
//!   sync_capture_clocks`); reset sharing (R5/R5') counts it as a clock
//!   that samples the automatic reset (#531).
//! - volt-sv-emit: `sync_capture::sync_capture_clock` reads the annotation
//!   chain and clocks the capture register `sync_<x>_src` on it.
//!
//! The two must name the same clock port. The first test gives forms with
//! the clock computed by hand from ADR-0153 sec. 2 (A2a: the first clock
//! port, in port order, of the source's domain; none when that clock is
//! the destination; none for a source that is not an annotated port). The
//! second compares the two over the shadow corpus (`shadow_corpus`):
//! every unit that compiles and calls `sync`.

mod shadow_corpus;

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use volt_ast::ItemKind;

/// (module, clock) pairs.
type Pairs = BTreeSet<(String, String)>;

/// volt-hir's capture clocks of the unit at `main`, by module and port.
fn hir_captures(main: &Path) -> Option<Pairs> {
    let a = shadow_corpus::analyze(main).ok()?;
    let ast = &a.unit.parsed.ast;
    let mut out = Pairs::new();
    for &item in &ast.items {
        let ItemKind::Module(m) = &ast.items_arena[item].kind else {
            continue;
        };
        for p in &m.ports {
            let Some(def) = a.analysis.resolve.decl_spans.get(&p.name.span) else {
                continue;
            };
            if a.analysis.domain.sync_capture_clocks.contains(def) {
                out.insert((m.name.text.clone(), p.name.text.clone()));
            }
        }
    }
    Some(out)
}

/// The clocks of the `always_ff` blocks that assign a `sync_<x>_src`
/// register in the SystemVerilog `volt build` writes for `main`, and the
/// modules it writes (a file without a module writes none of the modules
/// it imports).
fn sv_captures(main: &Path, work: &Path) -> Option<(Pairs, BTreeSet<String>)> {
    let _ = std::fs::remove_dir_all(work);
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .args(["--lang", "en", "build", "--color", "never", "--target-dir"])
        .arg(work)
        .arg(main.file_name()?)
        .current_dir(main.parent()?)
        .output()
        .expect("volt çalışmalı");
    if !out.status.success() {
        let _ = std::fs::remove_dir_all(work);
        return None;
    }
    let mut pairs = Pairs::new();
    let mut modules = BTreeSet::new();
    let rtl = work.join("rtl");
    for entry in std::fs::read_dir(&rtl).ok()? {
        let text = std::fs::read_to_string(entry.ok()?.path()).ok()?;
        let mut module = String::new();
        let mut clock = String::new();
        for line in text.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("module ") {
                module = rest.split([' ', '(', '#']).next().unwrap_or("").to_string();
                modules.insert(module.clone());
            }
            if let Some(rest) = t.strip_prefix("always_ff @(") {
                // `posedge clk or posedge rst) begin`
                clock = rest.split_whitespace().nth(1).unwrap_or("").to_string();
                clock = clock.trim_end_matches(')').to_string();
            }
            if t.starts_with("sync_") && t.contains("_src <=") {
                pairs.insert((module.clone(), clock.clone()));
            }
        }
    }
    let _ = std::fs::remove_dir_all(work);
    Some((pairs, modules))
}

fn temp(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-capture-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    dir
}

const DOMAINS: &str = "domain A { clock = posedge, reset = sync active_high }\n\
                       domain B { clock = posedge, reset = sync active_high }\n";

#[test]
fn capture_clock_forms_by_hand() {
    // (tag, module body, expected capture clock of module M)
    let forms: [(&str, &str, Option<&str>); 9] = [
        (
            "domain",
            "in a_clk : clock @A\n in b_clk : clock @B\n in d : bool @A\n out q : bool @B\n q = sync(d, b_clk)",
            Some("a_clk"),
        ),
        (
            "clockport",
            "in a_clk : clock @A\n in b_clk : clock @B\n in d : bool @a_clk\n out q : bool @B\n q = sync(d, b_clk)",
            Some("a_clk"),
        ),
        (
            "chain",
            "in c0 : clock @A\n in c1 : clock @c0\n in b_clk : clock @B\n in d : bool @c1\n out q : bool @B\n q = sync(d, b_clk)",
            Some("c0"),
        ),
        (
            "order",
            "in b_clk : clock @B\n in a2 : clock @A\n in a1 : clock @A\n in d : bool @A\n out q : bool @B\n q = sync(d, b_clk)",
            Some("a2"),
        ),
        (
            "samedomain",
            "in c0 : clock @A\n in c1 : clock @A\n in d : bool @A\n out q : bool @A\n q = sync(d, c1)",
            Some("c0"),
        ),
        (
            "isdest",
            "in c0 : clock @A\n in c1 : clock @A\n in d : bool @A\n out q : bool @A\n q = sync(d, c0)",
            None,
        ),
        (
            "implicit",
            "in clk_a : clock\n in clk_b : clock\n in d : bool @clk_a\n out q : bool @clk_b\n q = sync(d, clk_b)",
            Some("clk_a"),
        ),
        (
            "register",
            "in a_clk : clock @A\n in b_clk : clock @B\n in d : bool @A\n out q : bool @B\n reg r : bool = false\n on a_clk { r <= d }\n q = sync(r, b_clk)",
            None,
        ),
        (
            "sync3",
            "in a_clk : clock @A\n in b_clk : clock @B\n in d : bool @A\n out q : bool @B\n q = sync3(d, b_clk)",
            Some("a_clk"),
        ),
    ];
    for (tag, body, want) in forms {
        let dir = temp(tag);
        let main = dir.join("m.volt");
        std::fs::write(&main, format!("{DOMAINS}module M {{\n {body}\n}}\n")).expect("yazılmalı");
        let want: Pairs = want
            .into_iter()
            .map(|c| ("M".to_string(), c.to_string()))
            .collect();
        let hir = hir_captures(&main).unwrap_or_else(|| panic!("{tag}: derlenmeli"));
        let (sv, _) =
            sv_captures(&main, &dir.join("build")).unwrap_or_else(|| panic!("{tag}: üretilmeli"));
        assert_eq!(hir, want, "{tag}: volt-hir");
        assert_eq!(sv, want, "{tag}: volt-sv-emit");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn hir_and_sv_emit_capture_the_same_clock_across_the_corpus() {
    let work = temp("corpus");
    let mut compared = 0;
    let mut captures = 0;
    let mut diffs = Vec::new();
    shadow_corpus::for_each_input("capture", &mut |main: &Path| {
        let Ok(text) = std::fs::read_to_string(main) else {
            return;
        };
        if !text.contains("sync") {
            return;
        }
        let Some(hir) = hir_captures(main) else {
            return;
        };
        let Some((sv, modules)) = sv_captures(main, &work.join("build")) else {
            return;
        };
        if modules.is_empty() {
            return;
        }
        let hir: Pairs = hir
            .into_iter()
            .filter(|(m, _)| modules.contains(m))
            .collect();
        compared += 1;
        captures += sv.len();
        if hir != sv {
            diffs.push(format!(
                "{}: volt-hir {hir:?}, volt-sv-emit {sv:?}",
                shadow_corpus::display_name(main)
            ));
        }
    });
    let _ = std::fs::remove_dir_all(&work);
    println!("capture clocks: {compared} units compared, {captures} capture registers");
    assert!(compared >= 50, "too few units: {compared}");
    assert!(captures >= 10, "too few capture registers: {captures}");
    assert!(
        diffs.is_empty(),
        "the two rules disagree:\n{}",
        diffs.join("\n")
    );
}
