//! `volt test`, benzetimin beklenmedik bitişini testlerle uzlaştırır
//! (#377, ADR-0130) — uçtan uca, gerçek Verilator'da.
//!
//! Önceden sürücü benzetimin çıkış kodunu hiç okumuyordu ve yalnız
//! `VOLT-TEST-END` satırlarını sayıyordu: bir `extern` gövdesindeki
//! `$fatal` / `$error` testbench'i kesince yarıda kalan test ve ondan
//! sonrakiler rapordan sessizce düşüyor, koşu "ok" diyip 0 ile çıkıyordu.
//! Verilator 5.054 koşuyu keserken 1 ile çıkar — normal düşen testlerin
//! koduyla aynı — bu yüzden ayrım eksik `VOLT-TEST-END`'den yapılır.
//!
//! `$finish` (#382, ADR-0162) süreci bitirmez: testbench o testi bitirir,
//! test düşer ve sonraki testler koşar (dosyanın sonundaki testler).
//!
//! Verilator yoksa testler atlanır; `VOLT_REQUIRE_TOOLS=verilator` ile
//! (CI'ın araçlı işi) yokluk testi düşürür (ADR-0079 §3).

mod tools;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Değer 100'ü aşınca `<stop>` çağıran extern denetleyici + onu örnekleyen
/// tasarım. Testler `tests` ile eklenir.
fn design(tests: &str) -> String {
    design_with("", tests)
}

/// `design` + `M`'nin gövdesine eklenen satır (ör. bir kontrat).
fn design_with(extra: &str, tests: &str) -> String {
    format!(
        "\
@source(\"rtl/chk.sv\")
extern module Chk {{
    in  clk : clock
    in  v   : u8
}}

module M {{
    in  clk : clock
    in  a   : u8
    out q   : u8

    let c = Chk {{ clk: clk, v: a }}
    reg r : u8 = 0
    on clk {{ r <= a }}
    q = r
{extra}
}}
{tests}"
    )
}

fn checker(stop: &str) -> String {
    checker_body(&format!("always @(posedge clk) if (v > 8'd100) {stop};"))
}

fn checker_body(body: &str) -> String {
    format!("module Chk(input logic clk, input logic [7:0] v);\n  {body}\nendmodule\n")
}

/// `dut.a = <a>` sonra `q == <want>` bekleyen test.
fn test_block(name: &str, a: u32, want: u32) -> String {
    format!(
        "\ntest \"{name}\" {{\n    let dut = M {{ }};\n    dut.a = {a};\n    step(1);\n    assert_eq(dut.q, {want});\n}}\n"
    )
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-sim-stop-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("rtl")).expect("temp dizini");
    dir
}

/// Tasarımı ve denetleyiciyi yazar, `volt test` koşar (Verilator yoksa `None`).
fn run(tag: &str, stop: &str, tests: &str) -> Option<(Output, PathBuf)> {
    run_files(tag, (&checker(stop), &design(tests)), &[])
}

/// `run`, denetleyicinin ve tasarımın metniyle ve ek `volt test`
/// argümanlarıyla.
fn run_files(tag: &str, (chk, volt): (&str, &str), extra: &[&str]) -> Option<(Output, PathBuf)> {
    let verilator = tools::require(tools::Tool::Verilator)?;
    let dir = temp_dir(tag);
    std::fs::write(dir.join("rtl/chk.sv"), chk).expect("chk.sv");
    let file = dir.join("m_test.volt");
    std::fs::write(&file, volt).expect("tasarım");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .args(["test", "--no-waves", "--color", "never", "--target-dir"])
        .arg(dir.join("build"))
        .arg(&file)
        .args(extra)
        .current_dir(&dir)
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env("VOLT_VERILATOR", &verilator)
        .output()
        .expect("volt çalışmalı");
    Some((out, dir))
}

fn text(out: &Output) -> String {
    format!(
        "{}\n--- stderr ---\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn cleanup(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn issue_377_fatal_in_an_extern_fails_the_test_and_the_rest_are_not_run() {
    // #377'nin örneği: 2. test denetleyiciyi tetikler ($fatal), 3. test
    // (q = 1, beklenen 99) düşmeliydi ama hiç koşmaz. Önceden: "1 passed;
    // 0 failed", çıkış 0.
    let tests = [
        test_block("first ok", 5, 5),
        test_block("trips checker", 200, 200),
        test_block("never runs", 1, 99),
    ]
    .concat();
    let Some((out, dir)) = run("fatal", "$fatal(1, \"value out of range\")", &tests) else {
        return;
    };
    let all = text(&out);
    assert_eq!(out.status.code(), Some(5), "{all}");
    assert!(all.contains("test first_ok ... ok"), "{all}");
    assert!(all.contains("test trips_checker ... FAILED"), "{all}");
    assert!(all.contains("test never_runs ... not run"), "{all}");
    assert!(
        all.contains("the simulation stopped during this test (exit code 1)"),
        "{all}"
    );
    // Simülatörün kendi iletisi rapora taşınır.
    assert!(
        all.contains("%Fatal") && all.contains("value out of range"),
        "{all}"
    );
    assert!(
        all.contains("test result: FAILED. 1 passed; 1 failed; 1 not run"),
        "{all}"
    );
    cleanup(&dir);
}

#[test]
fn an_error_in_the_last_test_fails_it_although_no_test_is_left() {
    // Son test $error ile kesilir: başlamamış test yok ve süreç, normal
    // düşen bir koşu gibi 1 ile çıkar. Kalan test yine de düşer.
    let tests = [
        test_block("one", 5, 5),
        test_block("two", 6, 6),
        test_block("trips checker", 200, 200),
    ]
    .concat();
    let Some((out, dir)) = run("error", "$error(\"value out of range\")", &tests) else {
        return;
    };
    let all = text(&out);
    assert_eq!(out.status.code(), Some(5), "{all}");
    assert!(all.contains("test trips_checker ... FAILED"), "{all}");
    assert!(
        all.contains("test result: FAILED. 2 passed; 1 failed\n"),
        "{all}"
    );
    assert!(!all.contains("not run"), "{all}");
    cleanup(&dir);
}

#[test]
fn passing_and_failing_tests_keep_their_result_when_the_simulation_ends_normally() {
    // Denetleyici hiç tetiklenmez: sonuçlar ve özet satırı eskisi gibi.
    let tests = [test_block("passes", 5, 5), test_block("fails", 7, 8)].concat();
    let Some((out, dir)) = run("normal", "$fatal(1, \"unreachable\")", &tests) else {
        return;
    };
    let all = text(&out);
    assert_eq!(out.status.code(), Some(5), "{all}");
    assert!(all.contains("test passes ... ok"), "{all}");
    assert!(all.contains("test fails ... FAILED"), "{all}");
    assert!(all.contains("assert_eq failed at"), "{all}");
    assert!(
        all.contains("test result: FAILED. 1 passed; 1 failed\n"),
        "{all}"
    );
    assert!(
        !all.contains("not run") && !all.contains("simulation stopped"),
        "{all}"
    );
    cleanup(&dir);
}

// ═══ $finish (#382, ADR-0162) ═══════════════════════════════════════
//
// `$finish` süreci bitirmez: her test kendi `VerilatedContext`'iyle koşar.
// Önceden testbench `gotFinish()`'e bakmıyordu; `$finish` çağrılan test
// koşmayı sürdürüyor ve geçebiliyordu (#382: denetleyicisi başarısız olan
// test "ok"). Şimdi testbench testi orada bitirir, test düşer, sonraki
// testler koşar.

/// Gövdesi `body` olan test bloğu.
fn block(name: &str, body: &str) -> String {
    format!("\ntest \"{name}\" {{\n    let dut = M {{ }};\n{body}}}\n")
}

/// `$finish`'in raporu: ne oldu (extern ve kullanıcının dosyası), simülatör
/// satırı, neden ve ne yapılabilir (ADR-0162, ADR-0125).
fn assert_finish_report(all: &str, test: &str) {
    assert!(all.contains(&format!("test {test} ... FAILED")), "{all}");
    let block = &all[all
        .find(&format!("---- {test} ----"))
        .unwrap_or_else(|| panic!("{test} bloğu yok:\n{all}"))..];
    let lines: Vec<&str> = block.lines().take(5).collect();
    assert!(
        lines[1].starts_with("  the design called $finish during this test (extern Chk, ")
            && lines[1].ends_with("chk.sv:2), so the rest of the test did not run"),
        "{all}"
    );
    assert_eq!(
        lines[2], "    simulator: - extern_chk.sv:2: Verilog $finish",
        "{all}"
    );
    assert_eq!(
        lines[3],
        "  reason: $finish ends the simulation, and a test passes only when every one of its steps ran",
        "{all}"
    );
    assert_eq!(
        lines[4],
        "  help: write the check in Volt (a contract or an assert_eq), or report the failure from the extern body with $error or $fatal",
        "{all}"
    );
}

#[test]
fn issue_382_finish_in_an_extern_fails_the_test_and_the_next_tests_still_run() {
    // #382'nin biçimi: denetleyici hatayı `$finish` ile bildirir. Önceden
    // (Verilator 5.054): "trips in reset" geçiyordu, "trips checker" yalnız
    // `$finish`'ten sonra koşan `assert_eq(q, 99)` yüzünden düşüyordu
    // ("3 passed; 1 failed"). Raporda hiç assert_eq hatası olmaması
    // `$finish`'ten sonraki adımın koşmadığını gösterir.
    let tests = [
        block(
            "ok case",
            "    dut.a = 5;\n    step(1);\n    assert_eq(dut.q, 5);\n",
        ),
        block(
            "trips checker",
            "    dut.a = 200;\n    step(1);\n    assert_eq(dut.q, 99);\n",
        ),
        // reset() saati sürer: denetleyici resetin içinde tetiklenir ve
        // test reset()'ten sonra biter.
        block("trips in reset", "    dut.a = 200;\n    reset();\n"),
        block(
            "after",
            "    dut.a = 7;\n    step(1);\n    assert_eq(dut.q, 7);\n",
        ),
    ]
    .concat();
    let Some((out, dir)) = run("finish", "$finish", &tests) else {
        return;
    };
    let all = text(&out);
    assert_eq!(out.status.code(), Some(5), "{all}");
    assert!(all.contains("test ok_case ... ok"), "{all}");
    assert_finish_report(&all, "trips_checker");
    assert_finish_report(&all, "trips_in_reset");
    assert!(all.contains("test after ... ok"), "{all}");
    assert!(!all.contains("assert_eq failed"), "{all}");
    // " ... not run": raporun "did not run" cümlesi `$finish`'li testi anlatır.
    assert!(!all.contains(" ... not run"), "{all}");
    assert!(
        all.contains("test result: FAILED. 2 passed; 2 failed\n"),
        "{all}"
    );
    cleanup(&dir);
}

#[test]
fn a_finish_in_the_last_test_fails_it_with_contracts_on_and_nocapture_shows_the_raw_lines() {
    // Son test; kontrat izleyicileri açık (tasarımda hiç ihlal edilmeyen bir
    // invariant var). `step(3)`: denetleyici her posedge'de tetiklenirdi
    // (önceden üç `Verilog $finish` satırı ve sonraki `assert_eq`'in
    // hatası); `run_cycle` `$finish`'ten sonra modeli değerlendirmez, ham
    // çıktıda tek satır kalır.
    let tests = [
        block(
            "one",
            "    dut.a = 5;\n    step(1);\n    assert_eq(dut.q, 5);\n",
        ),
        block(
            "trips checker",
            "    dut.a = 200;\n    step(3);\n    assert_eq(dut.q, 99);\n",
        ),
    ]
    .concat();
    let volt = design_with("    invariant: a <= 250", &tests);
    let Some((out, dir)) = run_files(
        "finish-last",
        (&checker("$finish"), &volt),
        &["--nocapture"],
    ) else {
        return;
    };
    let all = text(&out);
    assert_eq!(out.status.code(), Some(5), "{all}");
    // --nocapture: the testbench's raw lines come first.
    let stdout = String::from_utf8_lossy(&out.stdout);
    let raw = stdout
        .find("VOLT-TEST-BEGIN trips_checker\n- extern_chk.sv:2: Verilog $finish\nVOLT-FINISH\nVOLT-TEST-END trips_checker fail\n")
        .unwrap_or_else(|| panic!("ham satırlar:\n{all}"));
    assert!(
        raw < stdout.find("test one ... ok").expect("rapor"),
        "{all}"
    );
    assert_eq!(stdout.matches("Verilog $finish").count(), 2, "{all}");
    assert!(!all.contains("VOLT-CONTRACT-FAIL"), "{all}");
    assert_finish_report(&all, "trips_checker");
    assert!(
        !all.contains("simulation stopped") && !all.contains(" ... not run"),
        "{all}"
    );
    assert!(
        all.contains("test result: FAILED. 1 passed; 1 failed\n"),
        "{all}"
    );
    cleanup(&dir);
}

#[test]
fn an_initial_finish_fails_every_test_before_its_first_step() {
    // `initial $finish`: her test kendi bağlamında, başındaki resette biter.
    // "no step" adım atmaz; testin başındaki denetim olmasa geçerdi.
    let tests = [
        block(
            "steps",
            "    dut.a = 5;\n    step(1);\n    assert_eq(dut.q, 5);\n",
        ),
        block("no step", "    assert_eq(dut.q, 0);\n"),
    ]
    .concat();
    let chk = checker_body("initial $finish;");
    let Some((out, dir)) = run_files("finish-initial", (&chk, &design(&tests)), &[]) else {
        return;
    };
    let all = text(&out);
    assert_eq!(out.status.code(), Some(5), "{all}");
    assert_finish_report(&all, "steps");
    assert_finish_report(&all, "no_step");
    assert!(
        all.contains("test result: FAILED. 0 passed; 2 failed\n"),
        "{all}"
    );
    assert!(!all.contains(" ... not run"), "{all}");
    cleanup(&dir);
}

#[test]
fn a_finish_that_never_runs_changes_nothing() {
    // Denetleyici hiç tetiklenmez: sonuçlar, özet ve kod eskisi gibi.
    let tests = [test_block("passes", 5, 5), test_block("fails", 7, 8)].concat();
    let Some((out, dir)) = run("finish-never", "$finish", &tests) else {
        return;
    };
    let all = text(&out);
    assert_eq!(out.status.code(), Some(5), "{all}");
    assert!(all.contains("test passes ... ok"), "{all}");
    assert!(all.contains("test fails ... FAILED"), "{all}");
    assert!(all.contains("assert_eq failed at"), "{all}");
    assert!(!all.contains("$finish"), "{all}");
    assert!(
        all.contains("test result: FAILED. 1 passed; 1 failed\n"),
        "{all}"
    );
    cleanup(&dir);
}
