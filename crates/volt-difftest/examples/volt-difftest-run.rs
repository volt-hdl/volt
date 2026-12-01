//! Fark testi (ADR-0108) verilen bir `volt` ikilisiyle: yayımlanmış eski
//! bir sürümün bilinen hatasını yeniden bulmak için (#458'in kuralı: aşama
//! 2, v0.1.3'te #413'ü bulmalı). `volt-driver`'ın `difftest_tests`'i ile
//! aynı koşucu (`volt_difftest::run`); ikili depoya girmez.
//!
//! ```text
//! cargo run --release -p volt-difftest --example volt-difftest-run -- \
//!     --volt <volt> [--verilator <verilator>] [--verilator-flag F]... \
//!     [--seed N] [--count N] [--batch N] [--minimize N] [--skip LETTERS] \
//!     [--work DIR] [--out FILE]
//! ```
//!
//! `--skip t,r`: o biçimler üretilmez (`Config::skip`); bir biçimden eski
//! bir sürüm için (v0.1.3 generic Trit sabitini, t, ayrıştıramaz).
//!
//! `--verilator-flag` verilmezse `volt test`'in seçeneği (`-fno-dfg`,
//! `volt_tools::VERILATOR_BUILD_FLAGS`; bu crate `volt-*`'a bağlanmaz,
//! ADR-0108 §1). Çıkış kodu: fark yoksa 0, fark varsa 1, kullanım hatasında
//! 2.

use std::path::PathBuf;
use std::process::ExitCode;

use volt_difftest::{Config, Tools};

const USAGE: &str = "usage: volt-difftest-run --volt <path> [--verilator <path>] [--verilator-flag F]... [--seed N] [--count N] [--batch N] [--minimize N] [--skip LETTERS] [--work DIR] [--out FILE]";

struct Args {
    tools: Tools,
    cfg: Config,
    work: PathBuf,
    out: Option<PathBuf>,
}

fn number<T: std::str::FromStr>(name: &str, v: &str) -> Result<T, String> {
    v.parse().map_err(|_| format!("{name} {v}: not a number"))
}

fn parse(mut it: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut volt = None;
    let mut verilator = PathBuf::from("verilator");
    let mut flags = Vec::new();
    let mut cfg = Config::from_env();
    let mut work = None;
    let mut out = None;
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().ok_or(format!("{name} needs a value"));
        match a.as_str() {
            "--volt" => volt = Some(PathBuf::from(value("--volt")?)),
            "--verilator" => verilator = PathBuf::from(value("--verilator")?),
            "--verilator-flag" => flags.push(value("--verilator-flag")?),
            "--seed" => cfg.seed = number("--seed", &value("--seed")?)?,
            "--count" => cfg.count = number("--count", &value("--count")?)?,
            "--batch" => cfg.batch = number("--batch", &value("--batch")?)?,
            "--minimize" => cfg.minimize = number("--minimize", &value("--minimize")?)?,
            "--skip" => cfg.skip = Config::parse_skip(&value("--skip")?)?,
            "--work" => work = Some(PathBuf::from(value("--work")?)),
            "--out" => out = Some(PathBuf::from(value("--out")?)),
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    let volt = volt.ok_or("--volt is required")?;
    if flags.is_empty() {
        flags.push("-fno-dfg".to_string());
    }
    let work = work.unwrap_or_else(|| {
        std::env::temp_dir().join(format!(
            "volt-difftest-run-{}-{}",
            std::process::id(),
            cfg.seed
        ))
    });
    Ok(Args {
        tools: Tools {
            volt,
            verilator,
            verilator_flags: flags,
        },
        cfg,
        work,
        out,
    })
}

fn main() -> ExitCode {
    let args = match parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let skip: Vec<String> = args
        .cfg
        .skip
        .iter()
        .map(|v| v.letter().to_string())
        .collect();
    println!(
        "difftest-run: volt={} verilator={} flags={} seed={} count={} skip={}",
        args.tools.volt.display(),
        args.tools.verilator.display(),
        args.tools.verilator_flags.join(" "),
        args.cfg.seed,
        args.cfg.count,
        skip.join(",")
    );
    let _ = std::fs::remove_dir_all(&args.work);
    std::fs::create_dir_all(&args.work).expect("work directory");
    let report = volt_difftest::run(&args.cfg, &args.tools, &args.work);
    let text = report.render();
    print!("{text}");
    if let Some(out) = &args.out {
        std::fs::write(out, &text).expect("--out");
    }
    let _ = std::fs::remove_dir_all(&args.work);
    if report.ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
