//! `volt test` — test gruplarını Verilator ile derler, koşturur ve
//! cargo biçimli raporu basar.

use std::path::Path;
use std::process::ExitCode;

use volt_diagnostics::lstr;
use volt_sv_emit::{sim as tbgen, uses_sim_contracts, SimPort, SvaMode};

use super::contracts::{covers_in, merge_covers, ContractIndex, CoverCount};
use super::discover::Scope;
use super::report::{print_summary, print_test_lines, Totals};
use super::tb_output::{locate_finish, locate_missing_file, reconcile, GroupRun, TestOutcome};
use super::test_build::{collect_groups, compile_unit, test_count, TestGroup, TestUnit};
use super::test_files::{resolve_files, Origin};
use super::test_waves::{self, failed_tests, GroupWaves, WaveMode};
use super::verilator::{require_verilator, run_simulation, verilate, VerilateJob};
use super::{create_sim_dir, modules_of, write_file};
use crate::extern_stage::StagedExterns;
use crate::output::OutputRoot;
use crate::tool_backend::Runner;
use crate::Compiled;

/// `volt test` seçenekleri.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TestOptions<'a> {
    pub nocapture: bool,
    /// Kontrat izleyicileri (ADR-0064); `--no-contracts` kapatır.
    pub contracts: bool,
    /// Dalga formu kaydı (ADR-0095): `--waves` / `--no-waves`.
    pub waves: WaveMode,
    /// Çıktı kökü ve dizini (`--target-dir`, #221).
    pub out: &'a OutputRoot,
}

pub(crate) fn test(filter: Option<&str>, opts: TestOptions<'_>) -> ExitCode {
    match test_inner(filter, opts) {
        Ok(code) | Err(code) => code,
    }
}

fn test_inner(filter: Option<&str>, opts: TestOptions<'_>) -> Result<ExitCode, ExitCode> {
    let (files, name_filter, origin) = resolve_files(filter)?;

    // ── Derle (test dosyası + kardeşi) ve testleri doğrula ──
    let sva_mode = if opts.contracts {
        SvaMode::Simulation
    } else {
        SvaMode::None
    };
    let mut units = Vec::new();
    for file in &files {
        units.push(compile_unit(file, sva_mode)?);
    }

    // ── Testleri topla, süz, modüle göre grupla ──
    let (groups, total) = collect_groups(&units, name_filter)?;
    println!("running {total} tests");
    if total == 0 {
        // Hiç test koşmayan `volt test` geçmez (ADR-0160 §4): çıkış 2.
        crate::manifest_gate::print_plain(&no_test_ran(
            &origin,
            files.len(),
            test_count(&units),
            name_filter,
        ));
        return Err(ExitCode::from(2));
    }

    let verilator = require_verilator("volt test")?;

    // ── Grup başına verilate + koştur ──
    let mut totals = Totals::default();
    let mut covers: Vec<CoverCount> = Vec::new();
    for group in &groups {
        let unit = &units[group.unit];
        let (run, group_covers) = run_group(&verilator, unit, group, opts)?;
        totals.add(run);
        merge_covers(&mut covers, group_covers);
    }
    Ok(print_summary(&totals, &covers))
}

/// Taranan yer, iletide: "this project", "tests, rtl (the [test] paths
/// of Volt.toml)".
fn scope_text(scope: &Scope) -> String {
    match scope {
        Scope::Folder => lstr!(en: "this folder"; tr: "bu klasörde"),
        Scope::Project => lstr!(en: "this project"; tr: "bu projede"),
        Scope::Paths(p) => lstr!(
            en: "{} (the [test] paths of Volt.toml)", p.join(", ");
            tr: "{} içinde (Volt.toml'un [test] paths listesi)", p.join(", ")
        ),
    }
}

/// Hiç test koşmadığında neden: dosya yok, dosyalarda test bloğu yok ya
/// da ad süzgeci hiçbir testle eşleşmedi. `files`: bulunan test dosyası,
/// `tests`: onlardaki bütün test blokları (süzgeçsiz).
fn no_test_ran(
    origin: &Origin,
    files: usize,
    tests: usize,
    filter: Option<&str>,
) -> volt_diagnostics::PlainError {
    let reason = Some(lstr!(
        en: "a test run that runs no test checks nothing, so it does not pass";
        tr: "hiç test koşmayan bir test koşusu hiçbir şeyi denetlemez, bu yüzden geçmez"
    ));
    let add_block = lstr!(
        en: "add a test block, test \"name\" {{ ... }}, to a *_test.volt file";
        tr: "bir *_test.volt dosyasına test bloğu ekleyin: test \"ad\" {{ ... }}"
    );
    if let (Some(f), true) = (filter, tests > 0) {
        let place = match origin {
            Origin::Given(p) => p.display().to_string(),
            Origin::Found(Scope::Paths(p)) => lstr!(
                en: "{}, the [test] paths of Volt.toml", p.join(", ");
                tr: "{} içinde, Volt.toml'un [test] paths listesi", p.join(", ")
            ),
            Origin::Found(scope) => scope_text(scope),
        };
        let count = if tests == 1 {
            lstr!(en: "1 test in {place}"; tr: "{place} 1 test")
        } else {
            lstr!(en: "{tests} tests in {place}"; tr: "{place} {tests} test")
        };
        return volt_diagnostics::PlainError {
            message: lstr!(
                en: "no test matches '{f}' ({count})";
                tr: "'{f}' hiçbir testle eşleşmiyor ({count})"
            ),
            at: None,
            reason: Some(lstr!(
                en: "the filter runs the tests whose name contains it, and no test name contains '{f}'";
                tr: "süzgeç adında onu içeren testleri koşar; hiçbir testin adında '{f}' yok"
            )),
            help: lstr!(
                en: "check the spelling of the filter; volt test without a filter runs every test and prints its name";
                tr: "süzgecin yazımını denetleyin; süzgeçsiz volt test bütün testleri koşar ve adlarını basar"
            ),
        };
    }
    let (message, help) = match origin {
        Origin::Given(p) => (
            lstr!(
                en: "no test ran: {} has no test block", p.display();
                tr: "hiç test koşmadı: {} dosyasında test bloğu yok", p.display()
            ),
            lstr!(
                en: "add a test block, test \"name\" {{ ... }}, to the file";
                tr: "dosyaya test bloğu ekleyin: test \"ad\" {{ ... }}"
            ),
        ),
        Origin::Found(scope) if files == 0 => {
            let place = scope_text(scope);
            let help = match scope {
                Scope::Paths(_) => lstr!(
                    en: "write the tests in a file whose name ends in _test.volt under these paths, or correct [test] paths in Volt.toml";
                    tr: "testleri bu yolların altında adı _test.volt ile biten bir dosyaya yazın ya da Volt.toml'daki [test] paths'i düzeltin"
                ),
                _ => lstr!(
                    en: "write the tests in a file whose name ends in _test.volt, for example counter_test.volt next to counter.volt";
                    tr: "testleri adı _test.volt ile biten bir dosyaya yazın, örneğin counter.volt'un yanına counter_test.volt"
                ),
            };
            (
                lstr!(
                    en: "no test ran: no *_test.volt file was found in {place}";
                    tr: "hiç test koşmadı: {place} *_test.volt dosyası bulunamadı"
                ),
                help,
            )
        }
        Origin::Found(scope) => {
            let place = scope_text(scope);
            let message = if files == 1 {
                lstr!(
                    en: "no test ran: 1 *_test.volt file in {place}, none with a test block";
                    tr: "hiç test koşmadı: {place} 1 *_test.volt dosyası var, test bloğu yok"
                )
            } else {
                lstr!(
                    en: "no test ran: {files} *_test.volt files in {place}, none with a test block";
                    tr: "hiç test koşmadı: {place} {files} *_test.volt dosyası var, hiçbirinde test bloğu yok"
                )
            };
            (message, add_block)
        }
    };
    volt_diagnostics::PlainError {
        message,
        at: None,
        reason,
        help,
    }
}

/// Modülün portları, SV'si ve onu üreten derleme (kontrat kimlikleri
/// için) test dosyasından ya da kardeşten gelir.
fn dut_of<'u>(
    unit: &'u TestUnit,
    module: &str,
) -> Option<(Vec<SimPort>, Option<String>, &'u Compiled)> {
    [Some(&unit.compiled), unit.sibling.as_ref()]
        .into_iter()
        .flatten()
        .find_map(|c| {
            modules_of(&c.ast)
                .into_iter()
                .find(|m| m.name.text == module)
                .map(|m| (tbgen::collect_sim_ports(&c.ast, m), c.sv.clone(), c))
        })
}

/// Grubun SV, testbench ve (varsa) `.vlt` dosyalarını yazar; Verilator
/// girdilerini sırasıyla ve extern kaynaklarının benzetim dizinindeki
/// kopyalarını (`externs` sırasıyla, ADR-0164) döndürür. `trace_all` (`--waves`):
/// testbench her testi kendi VCD'sine izler (ADR-0095).
fn write_group_files(
    out: &OutputRoot,
    sim_dir: &Path,
    group: &TestGroup,
    ports: &[SimPort],
    (sv, externs): (&str, &[volt_hir::ExternSourceFile]),
    (tb_name, trace_all): (&str, bool),
) -> Result<(Vec<String>, StagedExterns), ExitCode> {
    let module = &group.module;
    create_sim_dir(out, sim_dir)?;
    let sv_name = format!("{module}.sv");
    write_file(out, &sim_dir.join(&sv_name), sv)?;
    // İzleyici yalnız SV'de DPI çağrısı varsa (kontratsız tasarımda
    // testbench ADR-0033/0058 çıktısıyla bayt bayt aynı kalır).
    let contracts = uses_sim_contracts(sv);
    let tb = if trace_all {
        let vcds: Vec<String> = group
            .tests
            .iter()
            .map(|t| test_waves::vcd_rel(module, &t.name))
            .collect();
        tbgen::test_testbench_cpp_traced(module, ports, &group.tests, contracts, &vcds)
    } else {
        tbgen::test_testbench_cpp_with(module, ports, &group.tests, contracts)
    };
    write_file(out, &sim_dir.join(tb_name), &tb)?;
    // `load` hedefleri yalnız adlarıyla açılır (ADR-0058): .vlt
    // dosyası SV'den ÖNCE verilir.
    let mut inputs = Vec::new();
    if !group.load_targets.is_empty() {
        let vlt_name = format!("load_{module}.vlt");
        let vlt = tbgen::load_config_vlt(&group.load_targets);
        write_file(out, &sim_dir.join(&vlt_name), &vlt)?;
        inputs.push(vlt_name);
    }
    // Extern gövdeleri (ADR-0076) üretilen SV'den önce; `.vlt`'leri
    // kaynaklarından önce, başlık ve veri dosyaları girdi değil (ADR-0164).
    let staged = crate::extern_stage::stage_extern_sources(
        out,
        externs,
        sim_dir,
        &[sv_name.as_str(), tb_name],
    )?;
    inputs.extend(staged.verilator_inputs());
    inputs.push(sv_name);
    Ok((inputs, staged))
}

/// Tek grubu derler ve koşturur; test satırlarını basar. Kontrat
/// ihlalleri ve cover sayıları kaynak konumuna eşlenmiş döner.
fn run_group(
    verilator: &Runner,
    unit: &TestUnit,
    group: &TestGroup,
    opts: TestOptions<'_>,
) -> Result<(GroupRun, Vec<CoverCount>), ExitCode> {
    let module = &group.module;
    let Some((ports, Some(sv), compiled)) = dut_of(unit, module) else {
        eprintln!(
            "{}",
            lstr!(
                en: "error: internal: module '{module}' passed checks but has no generated SV";
                tr: "hata: içsel: '{module}' modülü denetimden geçti ama üretilmiş SV'si yok"
            )
        );
        return Err(ExitCode::from(3));
    };

    // Alt dizindeki aynı adlı testler ayrı dizine (ADR-0089).
    let sim_dir = opts.out.dir().join("sim").join(unit.sim_key());
    let tb_name = format!("tb_{module}.cpp");
    let trace_all = opts.waves == WaveMode::All;
    if opts.waves != WaveMode::Off {
        test_waves::prepare_dir(opts.out, &sim_dir, module);
    }
    let (inputs, staged) = write_group_files(
        opts.out,
        &sim_dir,
        group,
        &ports,
        (&sv, &compiled.extern_sources),
        (&tb_name, trace_all),
    )?;

    let include_dirs = staged.include_dirs();
    let copies = staged.names();
    let job = VerilateJob {
        sim_dir: &sim_dir,
        inputs: &inputs,
        include_dirs: &include_dirs,
        tb_file: &tb_name,
        module,
        trace: trace_all,
        mdir: &format!("obj_{}", module.to_lowercase()),
    };
    let exe = verilate(verilator, opts.out, &job, &[])?;
    let output = run_simulation(verilator, &exe, &sim_dir, &[])?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if opts.nocapture {
        print!("{stdout}");
        eprint!("{stderr}");
    }
    let index = ContractIndex::new(&compiled.sva_props, &compiled.map, module);
    // ADR-0130: çıkış kodu ve eksik `VOLT-TEST-END` testlerle uzlaştırılır.
    let names: Vec<String> = group.tests.iter().map(|t| t.name.clone()).collect();
    let mut run = reconcile(module, &names, (&stdout, &stderr), output.status.code());
    let cwd = std::env::current_dir().and_then(|d| d.canonicalize()).ok();
    run.outcomes = std::mem::take(&mut run.outcomes)
        .into_iter()
        .map(|mut o| {
            o.contract = o.contract.map(|v| index.resolve(v));
            if let Some(f) = o.finish.as_mut() {
                locate_finish(f, &copies, &compiled.extern_sources, cwd.as_deref());
            }
            for m in &mut o.missing_files {
                locate_missing_file(m, &compiled.extern_sources, cwd.as_deref());
            }
            if let Some(f) = o.failure.as_mut() {
                f.labels = group
                    .value_asserts
                    .iter()
                    .find(|(loc, _)| *loc == f.loc)
                    .map(|(_, l)| l.clone());
            }
            o
        })
        .collect();
    print_test_lines(&run);
    let waves = GroupWaves {
        out: opts.out,
        sim_dir: &sim_dir,
        module,
        ports: &ports,
        compiled,
        include_dirs: &include_dirs,
    };
    run.outcomes = attach_waveforms(
        run.outcomes,
        &waves,
        (verilator, &inputs),
        group,
        (opts.waves, uses_sim_contracts(&sv)),
    );
    Ok((run, index.covers(&covers_in(&stdout))))
}

/// Düşen testlere dalga formu açma satırını ekler (ADR-0095 §3).
/// `OnFailure`: düşen testler izli yeniden koşar; `All`: ilk koşunun
/// kayıtları kullanılır, geçen testlerin oturumları da yazılır.
fn attach_waveforms(
    mut outcomes: Vec<TestOutcome>,
    waves: &GroupWaves<'_>,
    (runner, inputs): (&Runner, &[String]),
    group: &TestGroup,
    (mode, contracts): (WaveMode, bool),
) -> Vec<TestOutcome> {
    let hints: Vec<(String, String)> = match mode {
        WaveMode::Off => Vec::new(),
        WaveMode::All => {
            let hints: Vec<(String, String)> = group
                .tests
                .iter()
                .filter_map(|t| Some((t.name.clone(), waves.session_hint(&t.name)?)))
                .collect();
            let dir = waves.sim_dir.join(test_waves::WAVES_DIR);
            eprintln!(
                "{}",
                lstr!(
                    en: "   Waveforms {} test(s) of {} in {}", hints.len(), group.module, dir.display();
                    tr: "Dalga formları {} test ({}) {} içinde", hints.len(), group.module, dir.display()
                )
            );
            hints
        }
        WaveMode::OnFailure => {
            let failed = failed_tests(&group.tests, &outcomes);
            if failed.is_empty() {
                return outcomes;
            }
            eprintln!(
                "{}",
                lstr!(
                    en: "   Recording waveform of {} failed test(s) of {}", failed.len(), group.module;
                    tr: "  Kaydediliyor {} düşen testin ({}) dalga formu", failed.len(), group.module
                )
            );
            waves.rerun_failed(runner, inputs, &failed, contracts)
        }
    };
    for o in outcomes.iter_mut().filter(|o| !o.passed) {
        o.waveform = hints
            .iter()
            .find(|(name, _)| *name == o.name)
            .map(|(_, h)| h.clone());
    }
    outcomes
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "\
module Echo {
    in  clk : clock
    in  d   : u4
    out q   : u4

    reg hold : u4 = 0

    on clk {
        hold <= d
    }

    q = hold
}

test \"echo\" {
    let dut = Echo { };
    dut.d = 5;
    step(1);
    assert_eq(dut.q, 5);
}
";

    #[test]
    fn dut_of_finds_ports_and_sv_of_the_tested_module() {
        // Arrange
        let dir = std::env::temp_dir().join(format!("volt-sim-cmd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dizini");
        let file = dir.join("echo_test.volt");
        std::fs::write(&file, SOURCE).expect("yaz");

        // Act
        let unit = compile_unit(&file, SvaMode::None).unwrap_or_else(|_| panic!("derlenmeli"));
        let (groups, total) =
            collect_groups(std::slice::from_ref(&unit), None).unwrap_or_else(|_| panic!("grup"));

        // Assert
        assert_eq!(total, 1);
        assert_eq!(groups[0].module, "Echo");
        let (ports, sv, _) = dut_of(&unit, "Echo").expect("DUT bulunmalı");
        let names: Vec<&str> = ports.iter().map(|p| p.name.as_str()).collect();
        // Reset portu üretilen SV'deki gibi listededir (ADR-0098).
        assert_eq!(names, ["clk", "d", "q", "rst"]);
        assert!(sv.is_some_and(|text| text.contains("module Echo")));
        assert!(dut_of(&unit, "Missing").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
