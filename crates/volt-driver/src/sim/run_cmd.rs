//! `volt run` — tek modülü serbest koşan testbench ile simüle eder.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use volt_ast::ModuleDecl;
use volt_diagnostics::lstr;
use volt_sv_emit::{sim as tbgen, uses_sim_contracts, SimPort, SvaMode};

use super::contracts::{
    cover_summary_lines, covers_in, parse_contract_fail, ContractIndex, ContractViolation,
};
use super::verilator::{
    require_verilator, run_simulation, vcd_mount_dir, vcd_path_for, verilate, VerilateJob,
};
use super::{create_sim_dir, modules_of, write_file};
use crate::extern_stage::{compile_for_tool, stage_extern_sources};
use crate::output::{Action, Origin, OutputRoot};
use crate::tool_backend::Runner;
use crate::waves::{self, Session, WaveScope};
use crate::{render_diagnostics, Compiled, OutputFormat};

/// `volt run` seçenekleri (cli-contract.md §7).
#[derive(Debug, Clone, Copy)]
pub(crate) struct RunOptions<'a> {
    pub cycles: u64,
    pub vcd: Option<&'a Path>,
    pub top: Option<&'a str>,
    /// Kontrat izleyicileri (ADR-0064) — `volt run`'da isteğe bağlı:
    /// duman uyarıcısı (girişler 1) tasarımın varsayımlarını gözetmez.
    pub contracts: bool,
    /// Çıktı kökü ve dizini (`--target-dir`, #221).
    pub out: &'a OutputRoot,
}

pub(crate) fn run(file: &Path, opts: RunOptions<'_>) -> ExitCode {
    match run_inner(file, opts) {
        Ok(code) | Err(code) => code,
    }
}

fn run_inner(file: &Path, opts: RunOptions<'_>) -> Result<ExitCode, ExitCode> {
    let RunOptions {
        cycles,
        vcd,
        top,
        out,
        ..
    } = opts;
    let start = Instant::now();
    let (compiled, sv) = compile_for_run(file, opts.contracts)?;

    // Üst modül seçimi: --top > dosyadaki tek modül.
    let module = select_top(&modules_of(&compiled.ast), top, file)?;
    // ADR-0078: Verilator model sınıfıyla çakışan üst port (E8513).
    let clashes = volt_hir::verilator_top_clashes(&compiled.ast, module);
    if !clashes.is_empty() {
        for diag in &clashes {
            eprintln!("{}", volt_diagnostics::render_human(diag, &compiled.map));
        }
        return Err(ExitCode::from(1));
    }
    let module_name = module.name.text.clone();
    let ports = tbgen::collect_sim_ports(&compiled.ast, module);

    let verilator = require_verilator("volt run")?;

    // build/sim/<stem>/ altına SV + tb yaz.
    let stem = file
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let sim_dir = out.dir().join("sim").join(&stem);
    let sv_name = format!("{module_name}.sv");
    // `--vcd` dosyasını simülasyon yazar; kökü VCD'nin dizinidir
    // (kullanıcının seçimi). Dosyanın kendisi simülasyondan önce denetlenir
    // (#221).
    let vcd_out = vcd.map(|p| (absolute_vcd(p), vcd_root(p)));
    if let (Some(p), Some((_, root))) = (vcd, &vcd_out) {
        root.check(p).map_err(|e| e.report(Action::Write, p))?;
    }
    create_sim_dir(out, &sim_dir)?;
    write_file(out, &sim_dir.join(&sv_name), &sv)?;
    // Extern gövdeleri (ADR-0076) üretilen SV'den önce.
    let staged =
        stage_extern_sources(out, &compiled.extern_sources, &sim_dir, &[sv_name.as_str()])?;
    let mut inputs = staged.verilator_inputs();
    inputs.push(sv_name);
    let include_dirs = staged.include_dirs();
    let contracts = uses_sim_contracts(&sv);
    // Docker'da VCD dizini de konteynere bağlanır (ADR-0094).
    let vcd_str = vcd_out
        .as_ref()
        .map(|(p, root)| vcd_path_for(&verilator, root, p))
        .transpose()?;
    let extra: Vec<PathBuf> = match (&verilator, &vcd_out) {
        (Runner::Docker(_), Some((p, root))) => vec![vcd_mount_dir(root, p)],
        _ => Vec::new(),
    };
    let extra: Vec<&Path> = extra.iter().map(PathBuf::as_path).collect();
    let tb = run_testbench(&module_name, &ports, cycles, vcd_str.as_deref(), contracts);
    write_file(out, &sim_dir.join("tb.cpp"), &tb)?;

    eprintln!(
        "{}",
        lstr!(
            en: "  Simulating {module_name} ({cycles} cycles)";
            tr: "  Simüle ediliyor {module_name} ({cycles} döngü)"
        )
    );
    let job = VerilateJob {
        sim_dir: &sim_dir,
        inputs: &inputs,
        include_dirs: &include_dirs,
        tb_file: "tb.cpp",
        module: &module_name,
        trace: vcd.is_some(),
        mdir: "obj_dir",
    };
    let exe = verilate(&verilator, out, &job, &extra)?;
    let stdout = simulate(&verilator, &exe, &sim_dir, &extra)?;
    let code = if contracts {
        let index = ContractIndex::new(&compiled.sva_props, &compiled.map, &module_name);
        report_contracts(&stdout, &index)
    } else {
        ExitCode::SUCCESS
    };
    // Enum/Trit adları için GTKWave oturumu (ADR-0092).
    let wave = vcd.zip(vcd_out.as_ref()).map(|(p, (_, root))| {
        let session = waves::write_or_warn(
            root,
            p,
            &compiled.waves,
            &module_name,
            WaveScope::Simulation,
        );
        (p, session)
    });
    print_finished(file, wave, start);
    Ok(code)
}

/// Koşu sonundaki ihlal ve cover satırlarının raporu (ADR-0064). Bir
/// kontrat ihlali çıkış kodu 5'tir; varsayım ihlali duman uyarıcısının
/// sonucudur (tasarım hatası değil), yalnız raporlanır.
fn report_contracts(stdout: &str, index: &ContractIndex) -> ExitCode {
    let violations: Vec<ContractViolation> = stdout
        .lines()
        .filter_map(|l| l.strip_prefix("VOLT-CONTRACT-FAIL "))
        .filter_map(parse_contract_fail)
        .map(|v| index.resolve(v))
        .collect();
    for v in &violations {
        println!();
        for line in v.report_lines() {
            println!("{line}");
        }
    }
    let summary = cover_summary_lines(&index.covers(&covers_in(stdout)));
    if !summary.is_empty() {
        println!();
        for line in summary {
            println!("{line}");
        }
    }
    if violations.iter().any(|v| !v.is_assumption()) {
        ExitCode::from(5)
    } else {
        ExitCode::SUCCESS
    }
}

/// Simülasyonu koşturur ve çevrim tablosunu basar; izleyici satırları
/// (`VOLT-*`) tablodan ayıklanır ve ham çıktıyla döner.
fn simulate(
    runner: &Runner,
    exe: &Path,
    sim_dir: &Path,
    extra: &[&Path],
) -> Result<String, ExitCode> {
    let output = run_simulation(runner, exe, sim_dir, extra)?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    for line in stdout.lines().filter(|l| !l.starts_with("VOLT-")) {
        println!("{line}");
    }
    if !output.status.success() {
        eprintln!(
            "{}",
            lstr!(
                en: "error: simulation exited with code {:?}", output.status.code();
                tr: "hata: simülasyon {:?} koduyla çıktı", output.status.code()
            )
        );
        return Err(ExitCode::from(3));
    }
    Ok(stdout)
}

/// Dosyayı derler; SV üretilemediyse (hata) çıkış kodu 1.
fn compile_for_run(file: &Path, contracts: bool) -> Result<(Compiled, String), ExitCode> {
    eprintln!(
        "{}",
        lstr!(
            en: "   Compiling {}", file.display();
            tr: "   Derleniyor {}", file.display()
        )
    );
    let mode = if contracts {
        SvaMode::Simulation
    } else {
        SvaMode::None
    };
    let compiled = compile_for_tool(file, mode, "run")?;
    render_diagnostics(&compiled, OutputFormat::Human);
    let Some(sv) = compiled.sv.clone() else {
        eprintln!(
            "{}",
            lstr!(
                en: "     Error: run failed due to {} error(s), {} warning(s)",
                    compiled.errors(), compiled.warnings();
                tr: "     Hata: {} hata, {} uyarı nedeniyle koşu başarısız",
                    compiled.errors(), compiled.warnings()
            )
        );
        return Err(ExitCode::from(1));
    };
    Ok((compiled, sv))
}

/// Üst modül: `--top` verildiyse o ad, yoksa dosyadaki TEK modül.
/// Bulunamazsa kullanım hatası (çıkış kodu 2).
fn select_top<'a>(
    modules: &[&'a ModuleDecl],
    top: Option<&str>,
    file: &Path,
) -> Result<&'a ModuleDecl, ExitCode> {
    if let Some(name) = top {
        if let Some(m) = modules.iter().find(|m| m.name.text == name) {
            return Ok(*m);
        }
        eprintln!(
            "{}",
            lstr!(
                en: "error: no module named '{name}' in '{}'", file.display();
                tr: "hata: '{}' içinde '{name}' adlı modül yok", file.display()
            )
        );
        return Err(ExitCode::from(2));
    }
    match modules {
        [] => eprintln!(
            "{}",
            lstr!(
                en: "error: '{}' contains no module to simulate", file.display();
                tr: "hata: '{}' simüle edilecek modül içermiyor", file.display()
            )
        ),
        [only] => return Ok(*only),
        _ => eprintln!(
            "{}",
            lstr!(
                en: "error: '{}' contains {} modules — pick one with --top <module>",
                    file.display(), modules.len();
                tr: "hata: '{}' {} modül içeriyor — --top <modül> ile birini seçin",
                    file.display(), modules.len()
            )
        ),
    }
    Err(ExitCode::from(2))
}

/// Serbest koşan testbench; VCD yolu tb'ye mutlak ve `/` ile gömülür
/// (`vcd_path_for`: Docker'da konteyner yolu).
fn run_testbench(
    module: &str,
    ports: &[SimPort],
    cycles: u64,
    vcd: Option<&str>,
    contracts: bool,
) -> String {
    tbgen::run_testbench_cpp_with(module, ports, cycles, vcd, contracts)
}

/// `--vcd` dosyasının çıktı kökü: kullanıcının verdiği yolun dizini.
fn vcd_root(vcd: &Path) -> OutputRoot {
    OutputRoot::new(vcd.parent().unwrap_or(Path::new("")), Origin::Vcd)
}

/// VCD yolu kullanıcı cwd'sine göre çözülür; tb'ye mutlak gömülür.
fn absolute_vcd(vcd: &Path) -> PathBuf {
    if vcd.is_absolute() {
        vcd.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(vcd)
    }
}

/// Kapanış satırları: dalga formu, süre ve bağlama göre sonraki adım.
fn print_finished(file: &Path, wave: Option<(&Path, Session)>, start: Instant) {
    let vcd = wave.as_ref().map(|(p, _)| *p);
    if let Some((vcd_path, session)) = &wave {
        let hint = waves::open_hint(vcd_path, session);
        eprintln!(
            "{}",
            lstr!(
                en: "    Waveform {hint}";
                tr: "  Dalga formu {hint}"
            )
        );
    }
    eprintln!(
        "{}",
        lstr!(
            en: "    Finished {:.2}s", start.elapsed().as_secs_f64();
            tr: "    Tamamlandı {:.2}s", start.elapsed().as_secs_f64()
        )
    );
    // Bağlama göre sonraki adım: dalga formu alınmadıysa --vcd öner.
    // Proje kipinde komut dosya adı almaz (ADR-0095).
    let name = file.display();
    if vcd.is_none() && crate::project::is_project_mode() {
        eprintln!(
            "{}",
            lstr!(
                en: "        Next: volt test                   (run tests)\n              \
                     volt run --vcd waves.vcd   (record a waveform)";
                tr: "    Sıradaki: volt test                   (testleri koştur)\n              \
                     volt run --vcd dalga.vcd   (dalga formu kaydet)"
            )
        );
    } else if vcd.is_none() {
        eprintln!(
            "{}",
            lstr!(
                en: "        Next: volt test                        (run tests)\n              \
                     volt run --vcd waves.vcd {name}   (record a waveform)";
                tr: "    Sıradaki: volt test                        (testleri koştur)\n              \
                     volt run --vcd dalga.vcd {name}   (dalga formu kaydet)"
            )
        );
    } else {
        eprintln!(
            "{}",
            lstr!(
                en: "        Next: volt test   (run tests)";
                tr: "    Sıradaki: volt test   (testleri koştur)"
            )
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absolute_vcd_keeps_absolute_and_anchors_relative_to_cwd() {
        let cwd = std::env::current_dir().expect("cwd");
        assert_eq!(absolute_vcd(&cwd.join("w.vcd")), cwd.join("w.vcd"));
        assert_eq!(absolute_vcd(Path::new("w.vcd")), cwd.join("w.vcd"));
    }

    #[test]
    fn select_top_without_modules_is_a_usage_error() {
        let file = Path::new("empty.volt");
        assert!(select_top(&[], None, file).is_err());
        assert!(select_top(&[], Some("Top"), file).is_err());
    }
}
