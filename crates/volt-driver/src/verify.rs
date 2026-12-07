//! `volt verify` — kontratları SymbiYosys ile kanıtlar (F4b, ADR-0055).
//!
//! Boru hattı: derle (SVA GÖMÜLÜ — bkz. volt-sv-emit/src/sby.rs
//! gerekçesi) → `build/formal/<iş>.sv` + tek `<iş>.sby` (kontratlı modül
//! başına bir sby GÖREVİ) üret → `sby -j N -f <iş>.sby` koştur →
//! görev akışını yorumla → raporu KAYNAK SIRASINDA yaz. Çıkış kodları
//! (cli-contract.md §2, ADR-0075): 0 tüm özellikler doğrulandı, 1 derleme
//! hatası, 3 sby yok / araç hatası (sby ERROR), 6 karşı örnek (FAIL),
//! 7 kanıtlanamadı (prove UNKNOWN: tümevarım tamamlanamadı), 8 zaman
//! aşımı (TIMEOUT). Birden çok durumda öncelik 6 > 3 > 8 > 7.
//!
//! Paralellik birimi MODÜLDÜR, kontrat değil: bir modülün tüm kontratları
//! tek BMC koşusunda birlikte denetlenir; kontrat başına ayrı koşu toplam
//! işi 3× büyütüp duvar süresini kısaltmadı (ADR-0055 ölçümü). `-j 1`
//! görevleri sırayla koşturur; sonuçlar her `-j` için aynıdır.
//!
//! sby bulunamadığında kurulum yardımı UX Anayasası biçiminde yazılır;
//! ayrıntılar `volt explain verify-setup` konusunda yaşar.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use volt_diagnostics::{
    lstr, render_human, render_short, Diagnostic, ErrorCode, LabeledSpan, NoteKind,
};
use volt_sv_emit::{sby_config_tasks, SbyExterns, SbyOptions, SbyTask, SvaMode, SvaProp};

use crate::extern_stage::{compile_for_tool, stage_extern_sources};
use crate::output::{Action, OutputRoot};
use crate::tool_backend::Runner;
use crate::verify_jobs::{run_sby_tasks, Jobs, RunConfig, TaskSpec, TaskStatus};
use crate::verify_plan::{environment_assumptions, owner_module_at, plan_tasks, TaskPlan};
use crate::verify_report::{progress_line, summary_block, verify_json, ModuleOutcome, PropInfo};
use crate::waves::{self, Session, WaveScope};
use crate::{render_diagnostics, OutputFormat};

/// `sby` çıktısının tek görevdeki özeti (ADR-0075: sby'nin beş durumu
/// ayrı raporlanır, ayrı çıkış koduyla).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SbyOutcome {
    /// `DONE (PASS ...)` — tüm özellikler doğrulandı.
    Pass,
    /// `DONE (FAIL ...)` — karşı örnek bulundu.
    Fail(SbyFailure),
    /// `DONE (UNKNOWN ...)` — prove kipi: temel durum geçti, tümevarım
    /// adımı başarısız; özellik doğru olabilir ama tümevarımsal değil.
    /// Konum tümevarım izindeki başarısız iddiadır.
    Unknown(SbyFailure),
    /// `DONE (TIMEOUT ...)` — `--timeout` süresi doldu.
    Timeout,
    /// Statü satırı yok ya da `DONE (ERROR ...)` — gerçek araç hatası.
    Error,
}

/// FAIL logundan çıkarılan konum bilgisi; alanlar log biçimine göre
/// eksik kalabilir (o durumda ilk kontrata düşülür).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SbyFailure {
    /// Üretilen .sv dosyasındaki 1-tabanlı satır (`bad.sv:23.5-...`).
    pub(crate) sv_line: Option<usize>,
    /// İhlalin görüldüğü BMC adımı (döngü).
    pub(crate) step: Option<u32>,
    /// Cover kipinde ulaşılamayan BÜTÜN cover satırları (log sırasıyla);
    /// `sv_line` bunların ilkidir. Derinlik sınırlı otomatik cover'lar
    /// buradan ayrılır (ADR-0086, `verify_depth`).
    pub(crate) unreached: Vec<usize>,
}

impl SbyFailure {
    /// Cover kipi: sby'nin ilk başarısızlığı ulaşılmayan bir cover'dır,
    /// bozulan bir iddia değil (#107). Karşı örnek yoktur.
    pub(crate) fn is_unreached_cover(&self) -> bool {
        self.sv_line.is_some_and(|l| self.unreached.contains(&l))
    }
}

/// Görev günlüğündeki Yosys iletileri (ADR-0165): gösterilecek `ERROR:`
/// satırları ve port boyutlandırma uyarıları, `SBY ... [görev] base: `
/// öneki atılmış, ilk görüldükleri sırada ve tekrarsız.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct YosysMessages {
    pub(crate) errors: Vec<String>,
    pub(crate) resized: Vec<String>,
}

/// Bir görevin sby günlüğündeki Yosys iletileri. Görev durumunu
/// [`interpret_sby_output`] okur; bu işlev aynı günlükten yalnız
/// kullanıcıya gösterilecek satırları alır.
pub(crate) fn yosys_messages(log: &str) -> YosysMessages {
    let mut msgs = YosysMessages::default();
    for line in log.lines() {
        let text = tool_text(line);
        let list = if text.contains("ERROR:") {
            &mut msgs.errors
        } else if text.starts_with("Warning: Resizing cell port ") {
            &mut msgs.resized
        } else {
            continue;
        };
        if !list.iter().any(|t| t == text) {
            list.push(text.to_string());
        }
    }
    msgs
}

/// `SBY 19:00:15 [top_top] base: extern_ext.sv:2: ERROR: ...` →
/// `extern_ext.sv:2: ERROR: ...`: görev etiketi, adım adı (`base`,
/// `engine_0`) ve smtbmc'nin `##  0:00:00` öneki atılır.
fn tool_text(line: &str) -> &str {
    let mut text = match line.find("] ") {
        Some(i) => &line[i + 2..],
        None => line,
    };
    if let Some((step, rest)) = text.split_once(": ") {
        if !step.is_empty() && !step.contains(' ') && step != "ERROR" && step != "Warning" {
            text = rest;
        }
    }
    if let Some(rest) = text.strip_prefix("##") {
        let rest = rest.trim_start();
        text = rest
            .split_once(char::is_whitespace)
            .map_or(rest, |(_, r)| r.trim_start());
    }
    text
}

/// Yosys satırının başındaki kopya adını (`extern_ext.sv:2: ...`)
/// kullanıcının dosyasına çevirir ve extern'i adlandırır
/// (`rtl/ext.sv:2: ... (extern Ext)`). Kopyaya bağlanamayan satır olduğu
/// gibi döner (ADR-0162'nin `$finish` için yaptığı çeviri).
fn map_copy_name(
    text: &str,
    copies: &[String],
    sources: &[volt_hir::ExternSourceFile],
    cwd: Option<&Path>,
) -> String {
    let Some((file, rest)) = text.split_once(':') else {
        return text.to_string();
    };
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 || !rest[digits..].starts_with(':') {
        return text.to_string();
    }
    let base = Path::new(file)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    match crate::extern_stage::copy_source(&base, copies, sources, cwd) {
        Some((module, shown)) => format!("{shown}:{rest} (extern {module})"),
        None => text.to_string(),
    }
}

/// Araç hatasında gösterilen en çok Yosys satırı; kalanı günlükte.
const MAX_ERROR_LINES: usize = 5;

/// `volt verify` paralellik ayarları (cli-contract.md §8a).
#[derive(Debug, Clone, Copy)]
pub(crate) struct VerifyArgs {
    pub(crate) jobs: Jobs,
    pub(crate) fail_fast: bool,
}

pub(crate) fn verify(
    file: &Path,
    out: &OutputRoot,
    format: OutputFormat,
    opts: SbyOptions,
    args: VerifyArgs,
) -> ExitCode {
    let start = Instant::now();
    let human = format == OutputFormat::Human;
    if human {
        eprintln!(
            "{}",
            lstr!(
                en: "   Verifying {}", file.display();
                tr: "  Doğrulanıyor {}", file.display()
            )
        );
    }

    let mut compiled = match compile_for_tool(file, SvaMode::Immediate, "verify") {
        Ok(c) => c,
        Err(code) => return code,
    };
    // ADR-0042 ek: yalnız ana dosyadan erişilebilen modüllerin kontratları.
    compiled.retain_reachable();
    // ADR-0097: saat kenarı olmayan kontrat sessizce düşmez (E5005).
    let unclocked = unclocked_diagnostics(&compiled.unclocked_contracts);
    if !unclocked.is_empty() {
        compiled.diagnostics.extend(unclocked);
        compiled.sv = None;
    }
    render_diagnostics(&compiled, format);

    let Some(sv) = compiled.sv.clone() else {
        if human {
            eprintln!(
                "{}",
                lstr!(
                    en: "     Error: verify failed due to {} error(s), {} warning(s)",
                        compiled.errors(), compiled.warnings();
                    tr: "     Hata: {} hata, {} uyarı nedeniyle doğrulama başarısız",
                        compiled.errors(), compiled.warnings()
                )
            );
        }
        if format == OutputFormat::Json {
            crate::print_json_envelope("verify", &compiled, &[], start);
        }
        return ExitCode::from(1);
    };

    // ADR-0097: görev = bir şey DENETLEYEN modül (kendi iddiaları ya da
    // altındaki örneklerin requires/assume yükümlülükleri), kaynak sırasında.
    let order: Vec<String> = compiled.modules.iter().map(|m| m.name.clone()).collect();
    let children = volt_sv_emit::instance_children(&compiled.ast);
    let plans = plan_tasks(&order, &children, &compiled.sva_props);
    if plans.is_empty() {
        // Hiçbir şey denetlemeyen koşu başarı değildir (E5006, çıkış 1).
        let diag = nothing_to_verify(file, &compiled);
        emit_diagnostic(&diag, &compiled, format);
        compiled.diagnostics.push(diag);
        if format == OutputFormat::Json {
            crate::print_json_envelope("verify", &compiled, &[], start);
        }
        return ExitCode::from(1);
    }
    let modules: Vec<String> = plans.iter().map(|p| p.module.clone()).collect();

    // ── ADIM 1: build/formal/ altına tek .sv + görevli .sby üret ──
    let formal_dir = out.dir().join("formal");
    if let Err(err) = out.create_dir_all(&formal_dir) {
        return err.report(Action::Write, &formal_dir);
    }
    let job = job_name(file);
    let sv_name = format!("{job}.sv");
    let sby_name = format!("{job}.sby");
    let sv_path = formal_dir.join(&sv_name);
    if let Err(err) = out.write(&sv_path, &sv) {
        return err.report(Action::Write, &sv_path);
    }
    // Extern gövdeleri (ADR-0076) sby'nin [files]/[script] listesinde,
    // üretilen SV'den önce.
    let reserved = [sv_name.as_str(), sby_name.as_str()];
    // ADR-0164: `.vlt` sby'ye verilmez, görev dizinine de kopyalanmaz;
    // başlık ve veri dosyaları okunmaz, yerleriyle kopyalanır, dizinleri
    // include dizinidir.
    let formal_sources: Vec<volt_hir::ExternSourceFile> = compiled
        .extern_sources
        .iter()
        .filter(|f| f.kind != volt_hir::SourceKind::VerilatorConfig)
        .cloned()
        .collect();
    let staged = match stage_extern_sources(out, &formal_sources, &formal_dir, &reserved) {
        Ok(staged) => staged,
        Err(code) => return code,
    };
    // Kopya adları `formal_sources` sırasıyla (`.vlt` süzülmüş): Yosys
    // satırındaki kopya adını kullanıcının dosyasına çevirmek için.
    let copy_names = staged.names();
    let extern_files = SbyExterns {
        sources: staged.formal_sources(),
        include_dirs: staged.include_dirs(),
        files: staged.formal_extras(),
    };
    let mut tasks = sby_tasks(&modules, &compiled.multiclock_modules);
    for (task, plan) in tasks.iter_mut().zip(&plans) {
        task.sub_defines = plan.sub_defines.clone();
    }
    let sby_path = formal_dir.join(&sby_name);
    let sby_text = sby_config_tasks(&tasks, &sv_name, &extern_files, &opts);
    if let Err(err) = out.write(&sby_path, sby_text) {
        return err.report(Action::Write, &sby_path);
    }
    // sby `-f` görev dizinlerini siler ve yeniden kurar; içindeki ya da
    // yolundaki bir bağlantıyı izlememesi için dizin önceden denetlenir.
    if let Err(err) = out.check_tree(&formal_dir) {
        return err.report(Action::Write, &formal_dir);
    }
    // ADR-0165 (#108): bir görevin önceki koşudan kalan izi silinir;
    // `build/formal/`'daki iz her zaman bu koşunundur.
    for task in &tasks {
        for suffix in ["cex", "induct"] {
            let trace = formal_dir.join(format!("{}_{suffix}.vcd", task.name));
            if let Err(err) = waves::remove_trace(out, &trace) {
                return err.report(Action::Write, &trace);
            }
        }
    }
    let mut artifacts = vec![
        sv_path.display().to_string(),
        sby_path.display().to_string(),
    ];

    // ── ADIM 2: sby'yi bul (VOLT_SBY > PATH > Docker, ADR-0094) ──
    let sby = match find_sby() {
        Ok(runner) => runner,
        Err(code) => return code,
    };
    // Sabitlenmiş formal imajında bitwuzla yok: sby konteyneri boşuna
    // başlatıp araç hatasıyla düşmek yerine bunu yalnız istendiğinde söyle.
    if let Runner::Docker(tool) = &sby {
        let solver = match opts.engine {
            volt_sv_emit::SbyEngine::Z3 => volt_tools::Tool::Z3,
            volt_sv_emit::SbyEngine::Boolector => volt_tools::Tool::Boolector,
            volt_sv_emit::SbyEngine::Yices => volt_tools::Tool::Yices,
            volt_sv_emit::SbyEngine::Bitwuzla => volt_tools::Tool::Bitwuzla,
        };
        if !volt_tools::docker::FORMAL_IMAGE_SOLVERS.contains(&solver) {
            print_engine_not_in_image(solver.name(), tool.image.name);
            return ExitCode::from(3);
        }
    }

    // ── ADIM 3: tek sby süreci, modül başına görev, -j N ──
    let jobs = args.jobs.resolve();
    let specs: Vec<TaskSpec> = tasks
        .iter()
        .map(|t| TaskSpec {
            name: t.name.clone(),
            workdir: format!("{job}_{}", t.name),
        })
        .collect();
    let prop_counts: Vec<(usize, usize)> = plans
        .iter()
        .map(|p| (p.checked.len(), p.assumed.len()))
        .collect();
    let total = specs.len();
    // ADR-0086: cover kipinde derinliğin yetmediği otomatik cover'lar
    // başarısızlık sayılmaz (ilerleme satırı ve --fail-fast da buna göre).
    let cover_props = compiled.sva_props.clone();
    let settle_cover = |idx: usize, outcome: SbyOutcome| {
        crate::verify_depth::settle(outcome, &modules[idx], &sv, &cover_props, opts.depth)
    };
    let run = RunConfig {
        sby: &sby,
        sby_file: &sby_name,
        cwd: &formal_dir,
        out,
        jobs,
        fail_fast: args.fail_fast,
        settle: (opts.mode == volt_sv_emit::SbyMode::Cover)
            .then_some(&settle_cover as &dyn Fn(usize, SbyOutcome) -> SbyOutcome),
    };
    let report = match run_sby_tasks(&run, &specs, |done, idx, status| {
        if human {
            eprintln!(
                "{}",
                progress_line(done, total, &modules[idx], prop_counts[idx], status)
            );
        }
    }) {
        Ok(r) => r,
        Err(err) => {
            eprintln!(
                "{}",
                lstr!(
                    en: "error: cannot run '{}': {}", runner_program(&sby).display(), err;
                    tr: "hata: '{}' çalıştırılamadı: {}", runner_program(&sby).display(), err
                )
            );
            return ExitCode::from(3);
        }
    };

    // Konteynerin kendi arızası (bellek, başlatma) araç hatasından önce.
    if matches!(sby, Runner::Docker(_)) {
        crate::tool_backend::report_container_failure(report.exit_code);
    }

    // ── ADIM 4: rapor — KAYNAK SIRASINDA (tamamlanma sırası değil) ──
    let mut outcomes: Vec<ModuleOutcome> = Vec::with_capacity(total);
    // Kopya adlarının kullanıcının dosyasına çevrisi (ADR-0162, sim'deki gibi).
    let cwd = std::env::current_dir().and_then(|d| d.canonicalize()).ok();
    let mut any_fail = false;
    // Karşı örneği olan bir başarısızlık (ulaşılmayan cover'lar değil, #107).
    let mut any_violation = false;
    let mut any_unknown = false;
    let mut any_timeout = false;
    let mut any_error = false;
    for (idx, module) in modules.iter().enumerate() {
        let result = &report.tasks[idx];
        let plan = &plans[idx];
        let info = |i: &usize, assumed: bool| {
            let p = &compiled.sva_props[*i];
            PropInfo {
                module: p.module_name.clone(),
                name: p.name.clone(),
                keyword: p.keyword,
                assumed,
            }
        };
        let props: Vec<PropInfo> = plan
            .checked
            .iter()
            .map(|i| info(i, false))
            .chain(plan.assumed.iter().map(|i| info(i, true)))
            .collect();
        let mut failed_prop = None;
        let mut not_reached = Vec::new();
        let mut reached = Vec::new();
        let auto_unreached = auto_unreached_of(&result.log, module, &sv, &compiled, &opts);
        if human {
            for d in &auto_unreached {
                eprintln!("{}", crate::verify_depth::note_line(module, d, opts.depth));
            }
        }
        let yosys = yosys_messages(&result.log);
        if !yosys.resized.is_empty() {
            print_resized_ports(module, &yosys.resized);
        }
        match &result.status {
            TaskStatus::Done {
                outcome: SbyOutcome::Pass,
                ..
            }
            | TaskStatus::Skipped => {}
            TaskStatus::Done {
                outcome: SbyOutcome::Fail(failure),
                ..
            } if opts.mode == volt_sv_emit::SbyMode::Cover
                && failure.is_unreached_cover()
                && self::failed_prop(
                    failure,
                    &sv,
                    (&compiled.sva_props, &plan.checked, &plan.scope),
                )
                .keyword
                    == "cover" =>
            {
                // #107: ulaşılmayan cover; karşı örnek yok, iz kopyalanmaz.
                // #611: sby cover kipinde her cover'ı bildirir: ulaşılmayan
                // her gerçek cover kendi E5001'ini alır (SV sırasıyla).
                any_fail = true;
                let scope = (&compiled.sva_props[..], &plan.checked[..], &plan.scope[..]);
                let mut covers = covers_at(&failure.unreached, &sv, scope);
                if covers.is_empty() {
                    covers.push(self::failed_prop(failure, &sv, scope));
                }
                for prop in covers {
                    let diag = unreached_cover_diagnostic(prop, opts.depth);
                    let diag = with_instance_sites(
                        diag,
                        &compiled.ast,
                        (module, &prop.module_name),
                        &result.log,
                    );
                    not_reached.push((prop.module_name.clone(), prop.name.clone()));
                    emit_diagnostic(&diag, &compiled, format);
                    compiled.diagnostics.push(diag);
                }
                failed_prop = not_reached.first().cloned();
                reached = covers_at(&reached_cover_lines(&result.log), &sv, scope)
                    .into_iter()
                    .map(|p| (p.module_name.clone(), p.name.clone()))
                    .collect();
            }
            TaskStatus::Done {
                outcome: SbyOutcome::Fail(failure),
                ..
            } => {
                any_fail = true;
                any_violation = true;
                let cex = copy_trace(
                    out,
                    &formal_dir,
                    &specs[idx].workdir,
                    &tasks[idx].name,
                    TraceKind::Counterexample,
                );
                if let Some(c) = &cex {
                    artifacts.push(c.display().to_string());
                }
                // Enum/Trit adları için GTKWave oturumu (ADR-0092).
                let session =
                    trace_session(out, cex.as_deref(), &compiled.waves, module, &mut artifacts);
                let (prop, diag) = counterexample_diagnostic(
                    module,
                    failure,
                    &sv,
                    (&compiled.sva_props, &plan.checked, &plan.scope),
                    cex.as_deref(),
                );
                let diag = with_instance_sites(diag, &compiled.ast, (module, &prop.0), &result.log);
                let diag = with_session_help(diag, cex.as_deref(), &session);
                failed_prop = Some(prop);
                emit_diagnostic(&diag, &compiled, format);
                compiled.diagnostics.push(diag);
            }
            TaskStatus::Done {
                outcome: SbyOutcome::Unknown(failure),
                ..
            } => {
                any_unknown = true;
                let trace = copy_trace(
                    out,
                    &formal_dir,
                    &specs[idx].workdir,
                    &tasks[idx].name,
                    TraceKind::Induction,
                );
                if let Some(t) = &trace {
                    artifacts.push(t.display().to_string());
                }
                let session = trace_session(
                    out,
                    trace.as_deref(),
                    &compiled.waves,
                    module,
                    &mut artifacts,
                );
                let (prop, diag) = unproven_diagnostic(
                    module,
                    failure,
                    &sv,
                    (&compiled.sva_props, &plan.checked, &plan.scope),
                    trace.as_deref(),
                    opts.depth,
                );
                let diag = with_session_note(diag, trace.as_deref(), &session);
                failed_prop = Some(prop);
                emit_diagnostic(&diag, &compiled, format);
                compiled.diagnostics.push(diag);
            }
            TaskStatus::Done {
                outcome: SbyOutcome::Timeout,
                ..
            } => {
                any_timeout = true;
                print_timeout(module, opts.timeout);
            }
            TaskStatus::Done {
                outcome: SbyOutcome::Error,
                ..
            }
            | TaskStatus::Missing => {
                any_error = true;
                let errors: Vec<String> = yosys
                    .errors
                    .iter()
                    .map(|e| map_copy_name(e, &copy_names, &formal_sources, cwd.as_deref()))
                    .collect();
                print_tool_error(
                    module,
                    &sby,
                    (&sby_name, &tasks[idx].name, &specs[idx].workdir),
                    &formal_dir,
                    report.exit_code,
                    &errors,
                );
                if let Some(solver) = missing_solver(&result.log) {
                    print_missing_solver(&solver);
                }
            }
        }
        outcomes.push(ModuleOutcome {
            module: module.clone(),
            task: tasks[idx].name.clone(),
            props,
            status: result.status.clone(),
            failed_prop,
            not_reached,
            reached,
            auto_unreached,
        });
    }
    let exit = verify_exit_status(any_fail, any_error, any_timeout, any_unknown);
    if any_error && !report.global_log.trim().is_empty() {
        print_global_log(&report.global_log);
    }

    if format == OutputFormat::Json {
        let mut envelope = crate::json_envelope("verify", &compiled, &artifacts, start);
        // ADR-0165: `success` çıkış koduyla aynıdır; araç hatası (3) ve
        // zaman aşımı (8) tanı üretmez ama başarı da değildir (ADR-0160).
        envelope["success"] = serde_json::json!(exit == 0);
        envelope["verify"] = verify_json(&outcomes, &opts, jobs, args.fail_fast);
        println!(
            "{}",
            serde_json::to_string_pretty(&envelope).expect("JSON zarfı")
        );
    }
    if human {
        eprintln!(
            "{}",
            lstr!(
                en: "    Finished {:.2}s", start.elapsed().as_secs_f64();
                tr: "    Tamamlandı {:.2}s", start.elapsed().as_secs_f64()
            )
        );
        print_environment_assumptions(&plans, &compiled.sva_props);
        eprintln!("{}", summary_block(&outcomes, &opts, jobs, start.elapsed()));
        if any_violation {
            eprintln!(
                "{}",
                lstr!(
                    en: "        Next: volt explain E5001   (how to read a counterexample)";
                    tr: "    Sıradaki: volt explain E5001   (karşı örnek nasıl okunur)"
                )
            );
        } else if any_fail {
            eprintln!(
                "{}",
                lstr!(
                    en: "        Next: volt explain E5001   (what a cover that is not reached means)";
                    tr: "    Sıradaki: volt explain E5001   (ulaşılmayan bir cover ne demek)"
                )
            );
        } else if any_unknown {
            eprintln!(
                "{}",
                lstr!(
                    en: "        Next: volt explain E5002   (why a true property can fail induction)";
                    tr: "    Sıradaki: volt explain E5002   (doğru bir özellik tümevarımda neden kalır)"
                )
            );
        }
    }
    ExitCode::from(exit)
}

/// Cover kipinde ulaşılmayan, ölü olduğu kanıtlanmamış otomatik
/// cover'lar (ADR-0086); ham sby logundan (düzeltilmemiş sonuç).
fn auto_unreached_of(
    log: &str,
    module: &str,
    sv: &str,
    compiled: &crate::Compiled,
    opts: &SbyOptions,
) -> Vec<crate::verify_depth::AutoUnreached> {
    if opts.mode != volt_sv_emit::SbyMode::Cover {
        return Vec::new();
    }
    match interpret_sby_output(log) {
        SbyOutcome::Fail(f) => {
            crate::verify_depth::split_unreached(
                module,
                &f.unreached,
                sv,
                &compiled.sva_props,
                opts.depth,
            )
            .1
        }
        _ => Vec::new(),
    }
}

/// Çıkış kodu önceliği (ADR-0075, cli-contract.md §2): karşı örnek (6) >
/// araç hatası (3) > zaman aşımı (8) > kanıtlanamadı (7) > başarı (0).
/// En kesin ve en eyleme dönük sonuç baskındır.
/// JSON `success` da bu sayıdan okunur (ADR-0165).
fn verify_exit_status(fail: bool, error: bool, timeout: bool, unknown: bool) -> u8 {
    if fail {
        6
    } else if error {
        3
    } else if timeout {
        8
    } else if unknown {
        7
    } else {
        0
    }
}

fn emit_diagnostic(diag: &Diagnostic, compiled: &crate::Compiled, format: OutputFormat) {
    match format {
        OutputFormat::Human => eprintln!("{}", render_human(diag, &compiled.map)),
        OutputFormat::Short => eprintln!("{}", render_short(diag, &compiled.map)),
        OutputFormat::Json => {}
    }
}

/// E5005 (ADR-0097): kontratı olup saat portu olmayan, ana dosyadan
/// erişilebilir modüller. Konum ilk kontratın ifadesidir.
fn unclocked_diagnostics(list: &[volt_sv_emit::UnclockedContracts]) -> Vec<Diagnostic> {
    list.iter()
        .map(|u| {
            let name = &u.module;
            let count = u.count;
            Diagnostic::error(
                ErrorCode::E5005,
                lstr!(
                    en: "module '{name}' has {count} contract(s) but no clock port, so 'volt verify' cannot check them";
                    tr: "'{name}' modülünde {count} kontrat var ama saat portu yok; 'volt verify' onları denetleyemez"
                ),
                LabeledSpan::primary(
                    u.span,
                    lstr!(en: "no clock edge to check this on"; tr: "bunun denetleneceği saat kenarı yok"),
                ),
                lstr!(
                    en: "add a clock port to '{name}', or state the property in the clocked module that instantiates it";
                    tr: "'{name}' modülüne bir saat portu ekleyin ya da özelliği onu örnekleyen saatli modülde yazın"
                ),
            )
            .with_note(
                NoteKind::Reason,
                lstr!(
                    en: "contracts are sampled on the module's first clock edge; without one they would be dropped from the formal run without a word";
                    tr: "kontratlar modülün ilk saat kenarında örneklenir; kenar yoksa formal koşudan tek söz söylenmeden düşerlerdi"
                ),
            )
        })
        .collect()
}

/// E5006 (ADR-0097): hiçbir görev bir şey denetlemiyor. Birimde kontrat
/// hiç yoksa konum ilk modülün adıdır; yalnız varsayımlar varsa ilki.
fn nothing_to_verify(file: &Path, compiled: &crate::Compiled) -> Diagnostic {
    let props = &compiled.sva_props;
    let first_module =
        compiled
            .ast
            .items
            .iter()
            .find_map(|&i| match &compiled.ast.items_arena[i].kind {
                volt_ast::ItemKind::Module(m)
                    if compiled.modules.iter().any(|s| s.name == m.name.text) =>
                {
                    Some(m.name.span)
                }
                _ => None,
            });
    let span = props
        .first()
        .map(|p| p.span)
        .or(first_module)
        .unwrap_or_else(|| volt_span::Span::new(volt_span::FileId(0), 0, 0));
    let owners = contract_modules(props);
    let (label, note) = if owners.is_empty() {
        (
            lstr!(en: "no contract in this design"; tr: "bu tasarımda kontrat yok"),
            lstr!(
                en: "'{}' and the modules it instantiates have no contract, so a formal run would prove nothing",
                    file.display();
                tr: "'{}' ve örneklediği modüllerde kontrat yok; formal koşu hiçbir şey kanıtlamazdı",
                    file.display()
            ),
        )
    } else {
        let names: Vec<String> = props
            .iter()
            .map(|p| format!("{}.{} ({})", p.module_name, p.name, p.keyword))
            .collect();
        (
            lstr!(en: "only assumed, never checked"; tr: "yalnız varsayılıyor, hiç denetlenmiyor"),
            lstr!(
                en: "every contract here is an assumption about the environment: {}; a 'requires' is checked only where its module is instantiated",
                    names.join(", ");
                tr: "buradaki her kontrat ortam hakkında bir varsayım: {}; bir 'requires' yalnız modülünün örneklendiği yerde denetlenir",
                    names.join(", ")
            ),
        )
    };
    Diagnostic::error(
        ErrorCode::E5006,
        lstr!(en: "nothing to verify: no property is checked"; tr: "doğrulanacak bir şey yok: hiçbir özellik denetlenmiyor"),
        LabeledSpan::primary(span, label),
        lstr!(
            en: "add an 'invariant:', 'ensures:', 'assert:' or 'cover:' line, or verify the module that instantiates this one";
            tr: "bir 'invariant:', 'ensures:', 'assert:' ya da 'cover:' satırı ekleyin ya da bu modülü örnekleyen modülü doğrulayın"
        ),
    )
    .with_note(NoteKind::Reason, note)
}

/// Hiçbir görevde denetlenmeyen requires/assume'lar (birimin tepe
/// modüllerinin ortam varsayımları): sayılmaz, ama sessiz de kalmaz.
fn print_environment_assumptions(plans: &[TaskPlan], props: &[SvaProp]) {
    let env = environment_assumptions(plans, props);
    if env.is_empty() {
        return;
    }
    let names: Vec<String> = env
        .iter()
        .map(|&i| format!("{}.{}", props[i].module_name, props[i].name))
        .collect();
    eprintln!(
        "{}",
        lstr!(
            en: "        Note {} assumption(s) about the environment, not verified: {}",
                env.len(), names.join(", ");
            tr: "           Not ortam hakkında {} varsayım, doğrulanmadı: {}",
                env.len(), names.join(", ")
        )
    );
}

/// Kontratlı modüller, kaynak sırasında ve teklenmiş.
fn contract_modules(props: &[SvaProp]) -> Vec<String> {
    let mut modules: Vec<String> = Vec::new();
    for prop in props {
        if !modules.contains(&prop.module_name) {
            modules.push(prop.module_name.clone());
        }
    }
    modules
}

/// Modül → sby görevi; görev adı küçük harf modül adıdır, çakışırsa
/// (`Foo`/`foo`) sıra numarası eklenir — sby görev adları tekil olmalı.
fn sby_tasks(modules: &[String], multiclock_modules: &[String]) -> Vec<SbyTask> {
    let mut used: Vec<String> = Vec::new();
    modules
        .iter()
        .map(|module| {
            let base = sanitize(&module.to_lowercase());
            let mut name = base.clone();
            let mut n = 2;
            while used.contains(&name) {
                name = format!("{base}_{n}");
                n += 1;
            }
            used.push(name.clone());
            SbyTask {
                name,
                top: module.clone(),
                multiclock: multiclock_modules.iter().any(|m| m == module),
                sub_defines: Vec::new(),
            }
        })
        .collect()
}

/// `.sby` iş adı: girdi dosyasının kök adı (`top.volt` → `top`); sby
/// çalışma dizinleri `<iş>_<görev>` olur.
fn job_name(file: &Path) -> String {
    let stem = file
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = sanitize(&stem);
    if name.is_empty() {
        "verify".to_string()
    } else {
        name
    }
}

/// sby görev/iş adı alfabesi: `[A-Za-z0-9_]`, diğerleri `_`.
fn sanitize(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Araç hatası mesajı: yeniden koşturma ipucu görevi tek başına seçer.
/// Docker'da (ADR-0094) yeniden koşturma yerel sby isterdi: ipucu
/// görevin ana makinedeki günlük dosyasını gösterir.
fn print_tool_error(
    module: &str,
    sby: &Runner,
    (sby_name, task, workdir): (&str, &str, &str),
    formal_dir: &Path,
    exit_code: Option<i32>,
    errors: &[String],
) {
    let code = exit_code
        .map(|c| c.to_string())
        .unwrap_or_else(|| "-".into());
    let log = formal_dir.join(workdir).join("logfile.txt");
    let (head, tail) = match sby {
        Runner::Docker(tool) => {
            let image = tool.image.name;
            (
                lstr!(
                    en: "error: SymbiYosys reported a tool error for module '{module}' \
                         (sby status ERROR, exit code {code}, in Docker {image})";
                    tr: "hata: SymbiYosys '{module}' modülü için araç hatası bildirdi \
                         (sby durumu ERROR, çıkış kodu {code}, Docker {image} içinde)"
                ),
                lstr!(
                    en: "  = note: the tool itself failed; this says nothing about the contracts\n  \
                         = help: the full log is in '{}'",
                        log.display();
                    tr: "  = not: aracın kendisi başarısız oldu; bu kontratlar hakkında bir şey söylemez\n  \
                         = çözüm: tam log '{}' dosyasında",
                        log.display()
                ),
            )
        }
        Runner::Local(sby) => (
            lstr!(
                en: "error: SymbiYosys reported a tool error for module '{module}' \
                     (sby status ERROR, exit code {code})";
                tr: "hata: SymbiYosys '{module}' modülü için araç hatası bildirdi \
                     (sby durumu ERROR, çıkış kodu {code})"
            ),
            lstr!(
                en: "  = note: the tool itself failed; this says nothing about the contracts\n  \
                     = help: re-run '{} -f {sby_name} {task}' in '{}' to see the full log",
                    sby.display(), formal_dir.display();
                tr: "  = not: aracın kendisi başarısız oldu; bu kontratlar hakkında bir şey söylemez\n  \
                     = çözüm: tam log için '{} -f {sby_name} {task}' komutunu '{}' içinde \
                     yeniden çalıştırın",
                    sby.display(), formal_dir.display()
            ),
        ),
    };
    eprintln!("{head}");
    // ADR-0165 (#572): aracın neden düştüğü, Yosys'in kendi satırıyla.
    for line in errors.iter().take(MAX_ERROR_LINES) {
        eprintln!("    yosys: {line}");
    }
    if errors.len() > MAX_ERROR_LINES {
        let more = errors.len() - MAX_ERROR_LINES;
        eprintln!(
            "{}",
            lstr!(
                en: "    ... {more} more error line(s) in '{}'", log.display();
                tr: "    ... {more} hata satırı daha '{}' dosyasında", log.display()
            )
        );
    }
    eprintln!("{tail}");
}

/// Yosys'in port boyutlandırma uyarısı (ADR-0165, #573): yalnız gösterim,
/// çıkış kodunu değiştirmez. Satırlar tekrarsızdır.
fn print_resized_ports(module: &str, lines: &[String]) {
    eprintln!(
        "{}",
        lstr!(
            en: "warning: Yosys resized a port of an instance in module '{module}': \
                 the SystemVerilog module and its extern declaration give the port different widths";
            tr: "uyarı: Yosys '{module}' modülündeki bir örneğin portunu yeniden boyutlandırdı: \
                 SystemVerilog modülü ve onun extern bildirimi porta farklı genişlik veriyor"
        )
    );
    for line in lines {
        eprintln!("    yosys: {line}");
    }
    eprintln!(
        "{}",
        lstr!(
            en: "  = note: the proof uses the IEEE 1800 connection (an input is truncated, \
                 an output is zero-extended); volt test rejects the same mismatch\n  \
                 = help: make the port widths of the extern declaration match the SystemVerilog module";
            tr: "  = not: kanıt IEEE 1800 bağlantısını kullanır (giriş kesilir, çıkış sıfırla \
                 genişler); volt test aynı uyuşmazlığı reddeder\n  \
                 = çözüm: extern bildirimindeki port genişliklerini SystemVerilog modülüyle aynı yapın"
        )
    );
}

/// yosys-smtbmc'nin "çözücü yok" satırı (ADR-0082): `SMT Solver
/// 'boolector' not found in path.` → `boolector`. Varsayılan motor
/// değişince eski kurulumda (yalnız z3) ilk görülen hata budur.
fn missing_solver(log: &str) -> Option<String> {
    log.lines().find_map(|line| {
        let rest = &line[line.find("SMT Solver ")? + "SMT Solver ".len()..];
        if !rest.contains("not found in path") {
            return None;
        }
        let name: String = rest
            .trim_start_matches('\'')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        (!name.is_empty()).then_some(name)
    })
}

/// `--engine` çözücüsü Docker köprüsünün imajında yok (bitwuzla).
fn print_engine_not_in_image(solver: &str, image: &str) {
    eprintln!(
        "{}",
        lstr!(
            en: "error: the SMT solver '{solver}' is not in the Docker image {image}\n  \
                 = help: pick --engine boolector, yices or z3, or install sby and \
                 {solver} locally (OSS CAD Suite)\n  \
                 = for more: volt explain verify-setup";
            tr: "hata: '{solver}' SMT çözücüsü {image} Docker imajında yok\n  \
                 = çözüm: --engine boolector, yices ya da z3 seçin veya sby ile \
                 {solver} çözücüsünü yerel kurun (OSS CAD Suite)\n  \
                 = daha fazla: volt explain verify-setup"
        )
    );
}

/// Eksik çözücü için yardım: kur ya da kurulu olanı `--engine` ile seç.
fn print_missing_solver(solver: &str) {
    eprintln!(
        "{}",
        lstr!(
            en: "  = reason: the SMT solver '{solver}' is not installed where sby runs\n  \
                 = help: install it, or pick an installed solver with \
                 --engine boolector|bitwuzla|yices|z3\n  \
                 = for more: volt explain verify-setup";
            tr: "  = neden: '{solver}' SMT çözücüsü sby'nin çalıştığı yerde kurulu değil\n  \
                 = çözüm: kurun ya da kurulu bir çözücüyü \
                 --engine boolector|bitwuzla|yices|z3 ile seçin\n  \
                 = daha fazla: volt explain verify-setup"
        )
    );
}

/// sby `DONE (TIMEOUT)`: süre doldu, sonuç yok (çıkış 8).
fn print_timeout(module: &str, timeout: Option<u32>) {
    let after = timeout
        .map(|s| lstr!(en: " after {s}s"; tr: " {s} sn sonra"))
        .unwrap_or_default();
    eprintln!(
        "{}",
        lstr!(
            en: "error: SymbiYosys timed out for module '{module}'{after} (sby status TIMEOUT)\n  \
                 = note: no result either way — the contracts were neither proven nor refuted\n  \
                 = help: raise --timeout, lower --depth, or try another --engine (bitwuzla is often fastest on large designs)";
            tr: "hata: SymbiYosys '{module}' modülü için{after} zaman aşımına uğradı (sby durumu TIMEOUT)\n  \
                 = not: iki yönde de sonuç yok — kontratlar ne kanıtlandı ne çürütüldü\n  \
                 = çözüm: --timeout değerini artırın, --depth değerini düşürün ya da başka bir --engine deneyin (büyük tasarımlarda çoğu zaman en hızlısı bitwuzla)"
        )
    );
}

/// Göreve ait olmayan sby satırları (yapılandırma hatası gibi) — en
/// fazla 20 satır, araç hatası varsa bir kez.
fn print_global_log(log: &str) {
    let lines: Vec<&str> = log.lines().filter(|l| !l.trim().is_empty()).collect();
    let shown = lines.len().min(20);
    eprintln!(
        "{}",
        lstr!(en: "  = note: sby output:"; tr: "  = not: sby çıktısı:")
    );
    for line in &lines[..shown] {
        eprintln!("      {line}");
    }
    if lines.len() > shown {
        eprintln!("      ...");
    }
}

/// G/Ç hatası: mesaj + çıkış kodu 3 (cli-contract.md §2).
/// UX Anayasası biçiminde kurulum yardımı (goal ADIM 3).
fn print_sby_not_found() {
    eprintln!(
        "{}",
        lstr!(
            en: "error: SymbiYosys not found\n\n  \
                 = reason: 'volt verify' uses SymbiYosys for formal verification\n  \
                 = help: install options:\n      \
                 Linux:   apt install yosys boolector, then pip install symbiyosys\n      \
                 Docker:  install Docker; Volt then runs sby in hdlc/formal:all\n      \
                 Windows: install Docker Desktop (Volt then runs sby in a container) or use WSL\n  \
                 = note: 'volt build' and 'volt check' do not need SymbiYosys\n  \
                 = for more: volt explain verify-setup";
            tr: "hata: SymbiYosys bulunamadı\n\n  \
                 = neden: 'volt verify' formal doğrulama için SymbiYosys kullanır\n  \
                 = çözüm: kurulum seçenekleri:\n      \
                 Linux:   apt install yosys boolector, ardından pip install symbiyosys\n      \
                 Docker:  Docker kurun; Volt sby'yi hdlc/formal:all içinde çalıştırır\n      \
                 Windows: Docker Desktop kurun (Volt sby'yi konteynerde çalıştırır) ya da WSL kullanın\n  \
                 = not: 'volt build' ve 'volt check' SymbiYosys gerektirmez\n  \
                 = daha fazla: volt explain verify-setup"
        )
    );
}

/// `sby`: önce VOLT_SBY, sonra PATH (tek kaynak `volt-tools`,
/// ADR-0084), yoksa Docker (ADR-0094); hiçbiri yoksa kurulum yardımı.
fn find_sby() -> Result<Runner, ExitCode> {
    crate::tool_backend::resolve(volt_tools::Tool::Sby, &print_sby_not_found)
}

/// Başlatılan program (hata iletisi): yerel sby ya da docker.
fn runner_program(runner: &Runner) -> &Path {
    match runner {
        Runner::Local(path) => path,
        Runner::Docker(tool) => &tool.docker,
    }
}

/// sby log metnini özetler. Statü `DONE (PASS/FAIL/...)` satırından,
/// konum `Assert/Assume failed in ...: dosya.sv:SATIR...` satırından,
/// döngü `... step N` izlerinden okunur.
pub(crate) fn interpret_sby_output(log: &str) -> SbyOutcome {
    #[derive(Clone, Copy)]
    enum Done {
        Pass,
        Fail,
        Unknown,
        Timeout,
        Error,
    }
    let mut status: Option<Done> = None;
    let mut last_step: Option<u32> = None;
    let mut failure: Option<SbyFailure> = None;
    let mut unreached: Vec<usize> = Vec::new();

    for line in log.lines() {
        if let Some(step) = parse_step(line) {
            last_step = Some(step);
        }
        // Cover kipinde başarısızlık "Unreached cover statement at dosya.sv:N"
        // satırıdır (ADR-0066: otomatik cover'lar bu kipi sık kullandırır).
        if (line.contains("Assert failed in")
            || line.contains("Assume failed in")
            || line.contains("Unreached cover statement at"))
            && failure.is_none()
        {
            failure = Some(SbyFailure {
                sv_line: parse_sv_line(line),
                step: last_step,
                unreached: Vec::new(),
            });
        }
        if line.contains("Unreached cover statement at") {
            if let Some(l) = parse_sv_line(line).filter(|l| !unreached.contains(l)) {
                unreached.push(l);
            }
        }
        let done = [
            ("DONE (PASS", Done::Pass),
            ("DONE (FAIL", Done::Fail),
            ("DONE (UNKNOWN", Done::Unknown),
            ("DONE (TIMEOUT", Done::Timeout),
            ("DONE (ERROR", Done::Error),
        ];
        if let Some(&(_, d)) = done.iter().find(|(tag, _)| line.contains(tag)) {
            status = Some(d);
        }
    }
    match status {
        Some(Done::Pass) => SbyOutcome::Pass,
        Some(Done::Fail) => SbyOutcome::Fail(SbyFailure {
            unreached,
            ..failure.unwrap_or_default()
        }),
        // Tümevarım adım numarası kullanıcı döngüsü değildir: yalnız konum.
        Some(Done::Unknown) => SbyOutcome::Unknown(SbyFailure {
            sv_line: failure.and_then(|f| f.sv_line),
            step: None,
            unreached: Vec::new(),
        }),
        Some(Done::Timeout) => SbyOutcome::Timeout,
        Some(Done::Error) | None => SbyOutcome::Error,
    }
}

/// Cover kipi (#611): sby'nin ulaştığı cover'ların SV satırları
/// (`Reached cover statement in step 2 at C2: c.sv:44.21-44.30`), log
/// sırasıyla ve tekrarsız. Özetin küçük harfli `reached cover statement`
/// satırları aynı cover'ları yineler, okunmaz.
pub(crate) fn reached_cover_lines(log: &str) -> Vec<usize> {
    let mut lines: Vec<usize> = Vec::new();
    for line in log
        .lines()
        .filter(|l| l.contains("Reached cover statement"))
    {
        if let Some(l) = parse_sv_line(line).filter(|l| !lines.contains(l)) {
            lines.push(l);
        }
    }
    lines
}

/// "Checking assertions in step 7.." → 7. Satırdaki son `step N`.
fn parse_step(line: &str) -> Option<u32> {
    let idx = line.rfind("step ")?;
    let digits: String = line[idx + 5..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// "... bad.sv:23.5-23.30" → 23. `.sv:` sonrası ilk sayı.
fn parse_sv_line(line: &str) -> Option<usize> {
    let idx = line.find(".sv:")?;
    let digits: String = line[idx + 4..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// Üretilen SV'de `line_1based` konumundan yukarı tarayarak property
/// adını çıkarır — smtbmc konumu bazen `assert property (adı);`
/// satırını, bazen property gövdesindeki ifadeyi işaret eder.
pub(crate) fn prop_name_at(sv: &str, line_1based: usize) -> Option<String> {
    let lines: Vec<&str> = sv.lines().collect();
    if lines.is_empty() {
        return None;
    }
    let idx = line_1based.saturating_sub(1).min(lines.len() - 1);
    lines[..=idx].iter().rev().find_map(|l| prop_in_line(l))
}

/// Tek satırdan property adı. Öncelik `// volt:<ad>` işaretidir
/// (SvaMode::Immediate); `assert property (inv_0);` ve
/// `property inv_0;` biçimleri de tanınır.
fn prop_in_line(line: &str) -> Option<String> {
    if let Some(idx) = line.rfind("// volt:") {
        let name: String = line[idx + 8..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() {
            return Some(name);
        }
    }
    let t = line.trim();
    for verb in ["assert property (", "assume property (", "cover property ("] {
        if let Some(rest) = t.strip_prefix(verb) {
            return rest.split(')').next().map(str::to_string);
        }
    }
    let rest = t.strip_prefix("property ")?;
    let name = rest.split(';').next()?.trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

/// Görevin kontrat görünümü: tüm kontratlar, görevde denetlenenlerin
/// indisleri ve görevin kapsamındaki modüller (tepe + altındakiler).
type TaskProps<'p, 'a> = (&'p [SvaProp], &'a [usize], &'a [String]);

/// FAIL → ((sahibi modül, kontrat adı), E5001 tanısı). Konum eşlenemezse
/// görevin ilk denetlenen kontratına düşülür (tanı yine 5 parça taşır).
/// `module` görevin tepesidir; kontrat altındaki bir örneğin olabilir
/// (ADR-0097).
fn counterexample_diagnostic(
    module: &str,
    failure: &SbyFailure,
    sv: &str,
    props: TaskProps<'_, '_>,
    cex: Option<&Path>,
) -> ((String, String), Diagnostic) {
    let prop = failed_prop(failure, sv, props);

    let label = match failure.step {
        Some(step) => lstr!(
            en: "violated at cycle {step}";
            tr: "{step}. döngüde ihlal edildi"
        ),
        None => lstr!(en: "violated"; tr: "ihlal edildi"),
    };
    let mut diag = Diagnostic::error(
        ErrorCode::E5001,
        lstr!(en: "contract violated"; tr: "kontrat ihlal edildi"),
        LabeledSpan::primary(prop.span, label),
        lstr!(
            en: "open the counterexample with 'gtkwave' or 'surfer'";
            tr: "karşı örneği 'gtkwave' ya da 'surfer' ile açın"
        ),
    )
    .with_note(NoteKind::Reason, violation_reason(module, prop));
    diag = with_origin_and_trace(diag, prop, cex);
    ((prop.module_name.clone(), prop.name.clone()), diag)
}

/// Cover kipinde ulaşılmayan cover → E5001 (ADR-0086), ulaşılmadığını
/// söyleyen sözlerle (ADR-0165, #107): karşı örnek yoktur, çevrim yoktur.
fn unreached_cover_diagnostic(prop: &SvaProp, depth: u32) -> Diagnostic {
    let diag = Diagnostic::error(
        ErrorCode::E5001,
        lstr!(en: "cover not reached"; tr: "cover'a ulaşılmadı"),
        LabeledSpan::primary(
            prop.span,
            lstr!(
                en: "not reached within depth {depth}";
                tr: "{depth} derinliği içinde ulaşılmadı"
            ),
        ),
        lstr!(
            en: "check the 'requires' and 'assume' contracts, or try a larger --depth";
            tr: "'requires' ve 'assume' kontratlarını denetleyin ya da daha büyük bir --depth deneyin"
        ),
    )
    .with_note(
        NoteKind::Reason,
        lstr!(
            en: "no input sequence that keeps the 'requires' and 'assume' contracts reaches this condition within --depth {depth}";
            tr: "'requires' ve 'assume' kontratlarını koruyan hiçbir girdi dizisi --depth {depth} içinde bu koşula ulaşmıyor"
        ),
    );
    with_origin_and_trace(diag, prop, None)
}

/// E5001 nedeni. Kontrat görevin tepesinin değilse altındaki bir örneğin
/// kontratıdır: requires/assume ise ihlal üst modülün yükümlülüğüdür
/// (ADR-0097), değilse örnek üst modülün bağlamında bozulmuştur.
fn violation_reason(task: &str, prop: &SvaProp) -> String {
    let owner = &prop.module_name;
    let kw = prop.keyword;
    if owner == task {
        return lstr!(
            en: "the '{kw}' contract of module '{task}' does not hold for every reachable state";
            tr: "'{task}' modülünün '{kw}' kontratı erişilebilir her durumda sağlanmıyor"
        );
    }
    if crate::verify_plan::is_obligation(prop) {
        return lstr!(
            en: "'{task}' instantiates '{owner}' and drives its inputs, so the '{kw}' contract of '{owner}' is an obligation of '{task}' — and '{task}' breaks it";
            tr: "'{task}' modülü '{owner}' modülünü örnekler ve girişlerini sürer; '{owner}' modülünün '{kw}' kontratı '{task}' modülünün yükümlülüğüdür — ve '{task}' onu bozuyor"
        );
    }
    lstr!(
        en: "the '{kw}' contract of module '{owner}' fails inside an instance of '{owner}' in '{task}'";
        tr: "'{owner}' modülünün '{kw}' kontratı '{task}' içindeki bir '{owner}' örneğinde bozuluyor"
    )
}

/// smtbmc'nin ilk `Assert failed in Parent.bad.x: ...` satırındaki yolun
/// görev tepesinin hemen altındaki örnek adı (`bad`).
fn failing_instance(log: &str, task: &str) -> Option<String> {
    let line = log.lines().find(|l| l.contains("Assert failed in "))?;
    let rest = &line[line.find("Assert failed in ")? + "Assert failed in ".len()..];
    let path = rest.split(':').next()?.trim();
    let mut segs = path.split('.');
    (segs.next()? == task).then_some(())?;
    segs.next().map(str::to_string)
}

/// Görev tepesindeki, sahibi modülün doğrudan örnekleri ikincil etiket
/// olur: karşı örnek üst modülü gösterir (ADR-0097). smtbmc ihlalin örnek
/// yolunu verdiyse (`Assert failed in Parent.bad:`) yalnız o örnek
/// etiketlenir. Sahibi derindeyse (üç seviye) etiket yok; neden notu
/// görevi adlandırır.
fn with_instance_sites(
    mut diag: Diagnostic,
    ast: &volt_ast::SourceFile,
    (task, owner): (&str, &str),
    log: &str,
) -> Diagnostic {
    if owner == task {
        return diag;
    }
    let failing = failing_instance(log, task);
    let Some(top) = ast
        .items
        .iter()
        .find_map(|&i| match &ast.items_arena[i].kind {
            volt_ast::ItemKind::Module(m) if m.name.text == task => Some(m),
            _ => None,
        })
    else {
        return diag;
    };
    for &s in &top.body {
        let volt_ast::StmtKind::Instance(inst) = &ast.stmts[s].kind else {
            continue;
        };
        let [seg] = inst.module_path.segments.as_slice() else {
            continue;
        };
        let picked = failing.as_deref().is_none_or(|f| f == inst.name.text);
        if seg.text == owner && picked {
            diag = diag.with_secondary(
                inst.name.span,
                lstr!(
                    en: "instance '{}' of '{owner}' in '{task}'", inst.name.text;
                    tr: "'{task}' içindeki '{owner}' örneği '{}'", inst.name.text
                ),
            );
        }
    }
    diag
}

/// UNKNOWN → ((sahibi modül, kontrat adı), E5002 tanısı, ADR-0075). Konum
/// tümevarım izindeki başarısız iddiadır; eşlenemezse görevin ilk
/// denetlenen kontratı.
fn unproven_diagnostic(
    module: &str,
    failure: &SbyFailure,
    sv: &str,
    props: TaskProps<'_, '_>,
    trace: Option<&Path>,
    depth: u32,
) -> ((String, String), Diagnostic) {
    let prop = failed_prop(failure, sv, props);
    let diag = Diagnostic::error(
        ErrorCode::E5002,
        lstr!(en: "contract not proven: the induction step failed"; tr: "kontrat kanıtlanamadı: tümevarım adımı başarısız"),
        LabeledSpan::primary(
            prop.span,
            lstr!(en: "not inductive at depth {depth}"; tr: "{depth} derinliğinde tümevarımsal değil"),
        ),
        lstr!(
            en: "try a larger --depth, or add an invariant that makes the property inductive";
            tr: "daha büyük bir --depth deneyin ya da özelliği tümevarımsal yapan bir invariant ekleyin"
        ),
    )
    .with_note(NoteKind::Reason, {
        // ADR-0097: kontrat görevin altındaki bir örneğin olabilir.
        let owner = &prop.module_name;
        let ctx = if owner == module {
            String::new()
        } else {
            lstr!(en: " in the task of '{module}'"; tr: ", '{module}' görevinde")
        };
        lstr!(
            en: "no counterexample exists within {depth} cycles from reset, but the induction step starts from an arbitrary state — possibly unreachable — and the '{}' contract of module '{owner}' fails from there{ctx} (sby status UNKNOWN)",
                prop.keyword;
            tr: "reset'ten itibaren {depth} döngüde karşı örnek yok; ama tümevarım adımı keyfi — belki erişilemez — bir durumdan başlar ve '{owner}' modülünün '{}' kontratı oradan bozulur{ctx} (sby durumu UNKNOWN)",
                prop.keyword
        )
    });
    let diag = with_origin_and_trace(diag, prop, None);
    // Tümevarım izi karşı örnek DEĞİLDİR (erişilemez durumdan başlayabilir):
    // "= counterexample:" etiketi yanıltırdı.
    let diag = match trace {
        Some(t) => diag.with_note(
            NoteKind::Note,
            lstr!(
                en: "induction trace (may start from an unreachable state): {}", t.display();
                tr: "tümevarım izi (erişilemez bir durumdan başlayabilir): {}", t.display()
            ),
        ),
        None => diag,
    };
    ((prop.module_name.clone(), prop.name.clone()), diag)
}

/// sby'nin başarısız iddia satırını kontrata eşler: satırın modülü
/// (`module <Ad>` başlığı) + `// volt:<ad>` işareti — alt örneğin kontratı
/// üst görevde de doğru sahibine eşlenir (ADR-0097). Adaylar görevin
/// kapsamındaki (tepe + altındaki örnekler) modüllerin kontratlarıdır: SV
/// dışına düşen satır (sona kıstırılır) ilgisiz bir modüle eşlenmesin.
/// Eşlenemezse görevin ilk denetlenen kontratı (tanı yine 5 parça taşır).
fn failed_prop<'p>(failure: &SbyFailure, sv: &str, props: TaskProps<'p, '_>) -> &'p SvaProp {
    let (all, checked, _) = props;
    failure
        .sv_line
        .and_then(|line| prop_at(line, sv, props))
        .or_else(|| checked.first().map(|&i| &all[i]))
        .expect("görevin en az bir denetlenen kontratı olmalı")
}

/// SV satırının kontratı: satırın modülü görevin kapsamındaysa o modülün
/// `// volt:<ad>` işaretli kontratı (ADR-0097).
fn prop_at<'p>(line: usize, sv: &str, props: TaskProps<'p, '_>) -> Option<&'p SvaProp> {
    let (props, _, scope) = props;
    let name = prop_name_at(sv, line)?;
    let owner = owner_module_at(sv, line)?;
    if !scope.contains(&owner) {
        return None;
    }
    props
        .iter()
        .find(|p| p.module_name == owner && p.name == name)
}

/// Cover kipi (#611): sby'nin bildirdiği cover satırlarının kontratları,
/// SV sırasıyla ve tekrarsız; eşlenemeyen satır atlanır.
fn covers_at<'p>(lines: &[usize], sv: &str, props: TaskProps<'p, '_>) -> Vec<&'p SvaProp> {
    let mut sorted = lines.to_vec();
    sorted.sort_unstable();
    let mut covers: Vec<&SvaProp> = Vec::new();
    for prop in sorted.into_iter().filter_map(|l| prop_at(l, sv, props)) {
        if !covers.iter().any(|c| std::ptr::eq(*c, prop)) {
            covers.push(prop);
        }
    }
    covers
}

/// Otomatik kontratın kökeni (ADR-0066 §4) ve iz dosyası notu.
fn with_origin_and_trace(mut diag: Diagnostic, prop: &SvaProp, trace: Option<&Path>) -> Diagnostic {
    if prop
        .auto
        .as_ref()
        .is_some_and(|a| a.reach == volt_sv_emit::CoverReach::Never)
    {
        diag = diag.with_note(
            NoteKind::Note,
            lstr!(
                en: "structurally unreachable: no sequence of states from reset leads here, at any depth";
                tr: "yapısal olarak ulaşılamaz: resetten buraya varan bir durum dizisi yok, hiçbir derinlikte"
            ),
        );
    }
    // ADR-0066 §4: kullanıcı yazmadığı kontratın nereden geldiğini görür.
    if let Some(auto) = &prop.auto {
        if auto.from != prop.span {
            diag = diag.with_secondary(
                auto.from,
                lstr!(en: "generated from here"; tr: "buradan üretildi"),
            );
        }
        diag = diag.with_note(
            NoteKind::Note,
            lstr!(
                en: "auto-generated {} contract '{}', generated from {}", auto.rule, auto.text, auto.subject;
                tr: "otomatik üretilmiş {} kontratı '{}', kaynağı: {}", auto.rule, auto.text, auto.subject
            ),
        );
    }
    if let Some(trace) = trace {
        diag = diag.with_note(NoteKind::Counterexample, trace.display().to_string());
    }
    diag
}

/// Kopyalanan izin yanına GTKWave oturumu (ADR-0092); yazılan `.gtkw`
/// çıktı listesine eklenir.
fn trace_session(
    out: &OutputRoot,
    trace: Option<&Path>,
    info: &volt_sv_emit::WaveInfo,
    module: &str,
    artifacts: &mut Vec<String>,
) -> Session {
    let Some(trace) = trace else {
        return Session::None;
    };
    let session = waves::write_or_warn(out, trace, info, module, WaveScope::Formal);
    if let Session::Written(gtkw) = &session {
        artifacts.push(gtkw.display().to_string());
    }
    session
}

/// Oturum yazıldıysa E5001 önerisi iki dosyayı birlikte açan komuttur;
/// yoksa (ya da `.gtkw` kullanıcınınsa) öneri değişmez.
fn with_session_help(mut diag: Diagnostic, cex: Option<&Path>, session: &Session) -> Diagnostic {
    if let (Some(cex), Session::Written(_)) = (cex, session) {
        let hint = waves::open_hint(cex, session);
        diag.help = Some(lstr!(
            en: "open the counterexample with enum names: {hint}";
            tr: "karşı örneği enum adlarıyla açın: {hint}"
        ));
    }
    diag
}

/// Tümevarım izinde öneri derinlikle ilgilidir; oturum ayrı bir not.
fn with_session_note(diag: Diagnostic, trace: Option<&Path>, session: &Session) -> Diagnostic {
    match (trace, session) {
        (Some(trace), Session::Written(_)) => diag.with_note(
            NoteKind::Note,
            lstr!(
                en: "waveform with enum names: {}", waves::open_hint(trace, session);
                tr: "enum adlarıyla dalga formu: {}", waves::open_hint(trace, session)
            ),
        ),
        _ => diag,
    }
}

/// Kopyalanacak sby izi.
#[derive(Clone, Copy)]
enum TraceKind {
    /// BMC/temel durum karşı örneği → `<görev>_cex.vcd`.
    Counterexample,
    /// prove UNKNOWN'da tümevarım adımının izi → `<görev>_induct.vcd`.
    Induction,
}

/// sby'nin `<iş>_<görev>/engine_0/` altındaki izini `build/formal/`
/// köküne kopyalar; iz üretilmediyse `None`.
fn copy_trace(
    out: &OutputRoot,
    formal_dir: &Path,
    workdir: &str,
    stem: &str,
    kind: TraceKind,
) -> Option<PathBuf> {
    let (names, suffix): (&[&str], &str) = match kind {
        TraceKind::Counterexample => (&["trace.vcd", "trace_tb.vcd"], "cex"),
        TraceKind::Induction => (&["trace_induct.vcd"], "induct"),
    };
    let engine_dir = formal_dir.join(workdir).join("engine_0");
    let trace = names
        .iter()
        .map(|n| engine_dir.join(n))
        .find(|p| p.is_file())?;
    let dest = formal_dir.join(format!("{stem}_{suffix}.vcd"));
    out.copy(&trace, &dest).ok()?;
    Some(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_FAIL_LOG: &str = "\
SBY 12:00:01 [counter] engine_0: ##   0:00:00  Checking assumptions in step 6..
SBY 12:00:01 [counter] engine_0: ##   0:00:00  Checking assertions in step 7..
SBY 12:00:01 [counter] engine_0: ##   0:00:00  BMC failed!
SBY 12:00:01 [counter] engine_0: ##   0:00:00  Assert failed in Counter: counter.sv:23.9-23.28
SBY 12:00:01 [counter] engine_0: ##   0:00:00  Writing trace to VCD file: engine_0/trace.vcd
SBY 12:00:01 [counter] DONE (FAIL, rc=2)
";

    const SAMPLE_PASS_LOG: &str = "\
SBY 12:00:01 [counter] engine_0: ##   0:00:00  Checking assertions in step 19..
SBY 12:00:01 [counter] engine_0: ##   0:00:00  Status: passed
SBY 12:00:01 [counter] DONE (PASS, rc=0)
";

    #[test]
    fn interpret_fail_log_extracts_line_and_step() {
        let SbyOutcome::Fail(failure) = interpret_sby_output(SAMPLE_FAIL_LOG) else {
            panic!("FAIL bekleniyor");
        };
        assert_eq!(failure.sv_line, Some(23));
        assert_eq!(failure.step, Some(7));
    }

    /// Cover kipi (ADR-0066): ulaşılamayan cover'ın satırı okunur — E5001
    /// modülün ilk kontratına değil, ulaşılamayan cover'a işaret eder.
    #[test]
    fn interpret_cover_log_extracts_the_unreached_cover_line() {
        let log = "\
SBY 14:36:54 [dead] engine_0: ##   0:00:00  Checking cover reachability in step 19..
SBY 14:36:54 [dead] engine_0: ##   0:00:00  Unreached cover statement at dead.sv:59.20-59.96 ($cover$dead.sv:59$26).
SBY 14:36:54 [dead] engine_0: ##   0:00:00  Unreached cover statement at dead.sv:55.20-55.70 ($cover$dead.sv:55$25).
SBY 14:36:54 [dead] DONE (FAIL, rc=2)
";
        let SbyOutcome::Fail(failure) = interpret_sby_output(log) else {
            panic!("FAIL bekleniyor");
        };
        assert_eq!(failure.sv_line, Some(59));
        // ADR-0086: cover kipinde bütün ulaşılamayan satırlar, log sırasıyla.
        assert_eq!(failure.unreached, [59, 55]);
        let sv = "a\nb\n        if (!(rst)) cover (x); // volt:cov_1\n";
        assert_eq!(prop_name_at(sv, 3).as_deref(), Some("cov_1"));
    }

    /// #611: gerçek sby 0.36 cover günlüğü (hdlc/formal:all, C2 tasarımı).
    /// Ulaşılan cover satırı okunur; özetin küçük harfli yinelemesi,
    /// `Unreached` satırları ve `Reached TIMEOUT` okunmaz.
    const C2_COVER_LOG: &str = "\
SBY 23:24:32 [c_c2] engine_0: ##   0:00:00  Checking cover reachability in step 2..
SBY 23:24:32 [c_c2] engine_0: ##   0:00:00  Reached cover statement in step 2 at C2: c.sv:44.21-44.30 (_witness_.check_cover_c_sv_44_11)
SBY 23:24:32 [c_c2] engine_0: ##   0:00:00  Reached cover statement in step 3 at C2: c.sv:44.21-44.30 (_witness_.check_cover_c_sv_44_11)
SBY 23:24:32 [c_c2] engine_0: ##   0:00:00  Reached cover statement in step 3 at C2: c.sv:32.21-32.30 (_witness_.check_cover_c_sv_32_11)
SBY 23:24:32 [c_c2] engine_0: ##   0:00:00  Unreached cover statement at C2: c.sv:40.21-40.30 (_witness_.check_cover_c_sv_40_8)
SBY 23:24:32 [c_c2] engine_0: ##   0:00:00  Unreached cover statement at C2: c.sv:36.21-36.30 (_witness_.check_cover_c_sv_36_5)
SBY 23:24:32 [c_c2] summary:   reached cover statement C2._witness_.check_cover_c_sv_48_11 at c.sv:48.21-48.30 step 2
SBY 23:24:32 [c_c2] summary: unreached cover statements:
SBY 23:24:32 [c_c2] summary:   C2._witness_.check_cover_c_sv_36_5 at c.sv:36.21-36.30
SBY 23:24:32 [c_c2] Reached TIMEOUT (2 seconds) at c.sv:52.1-52.2
SBY 23:24:32 [c_c2] DONE (FAIL, rc=2)
";

    #[test]
    fn reached_cover_lines_reads_each_reached_cover_once() {
        assert_eq!(reached_cover_lines(C2_COVER_LOG), [44, 32]);
        assert!(reached_cover_lines(SAMPLE_FAIL_LOG).is_empty());
        let SbyOutcome::Fail(failure) = interpret_sby_output(C2_COVER_LOG) else {
            panic!("FAIL bekleniyor");
        };
        assert_eq!(failure.unreached, [40, 36]);
    }

    /// #611: cover satırları kontratlarına SV sırasıyla, tekrarsız eşlenir;
    /// görev kapsamı dışındaki modülün satırı ve işaretsiz satır atlanır.
    #[test]
    fn covers_at_maps_lines_in_sv_order_once_each() {
        let sv = "module C2 (\n\
                  if (!(rst)) cover (r); // volt:cov_0\n\
                  if (!(rst)) cover (s); // volt:cov_1\n\
                  // tail of cov_1\n\
                  endmodule\n\
                  module D (\n\
                  if (!(rst)) cover (t); // volt:cov_0\n\
                  endmodule\n";
        let span = volt_span::Span::new(volt_span::FileId(0), 0, 1);
        let prop = |module: &str, name: &str| SvaProp {
            module_name: module.to_string(),
            name: name.to_string(),
            keyword: "cover",
            span,
            primitive: None,
            auto: None,
        };
        let props = [prop("C2", "cov_0"), prop("C2", "cov_1"), prop("D", "cov_0")];
        let scope = ["C2".to_string()];
        let task = (&props[..], &[0usize, 1][..], &scope[..]);
        let names = |lines: &[usize]| -> Vec<String> {
            covers_at(lines, sv, task)
                .iter()
                .map(|p| format!("{}.{}", p.module_name, p.name))
                .collect()
        };
        // 4. satır cov_1'in altında: yukarı taranınca yine cov_1.
        assert_eq!(names(&[4, 3, 2, 7]), ["C2.cov_0", "C2.cov_1"]);
        assert!(names(&[1, 7]).is_empty());
        assert_eq!(prop_at(3, sv, task).map(|p| p.name.as_str()), Some("cov_1"));
    }

    #[test]
    fn interpret_pass_log() {
        assert_eq!(interpret_sby_output(SAMPLE_PASS_LOG), SbyOutcome::Pass);
    }

    #[test]
    fn interpret_empty_log_is_tool_error() {
        assert_eq!(interpret_sby_output(""), SbyOutcome::Error);
        assert_eq!(
            interpret_sby_output("SBY 12:00:01 [x] DONE (ERROR, rc=16)\n"),
            SbyOutcome::Error
        );
    }

    /// ADR-0075: gerçek prove UNKNOWN çıktısı (hdlc/formal, sby 0.36) —
    /// "tool error" değil; tümevarımda bozulan iddianın satırı okunur,
    /// tümevarım adım numarası döngü sayılmaz.
    #[test]
    fn interpret_prove_unknown_log_names_the_non_inductive_assert() {
        let log = "\
SBY 16:34:39 [n_shadow] engine_0.basecase: ##   0:00:00  Checking assertions in step 7..
SBY 16:34:39 [n_shadow] engine_0.induction: ##   0:00:00  Trying induction in step 8..
SBY 16:34:39 [n_shadow] engine_0.induction: ##   0:00:00  Temporal induction failed!
SBY 16:34:39 [n_shadow] engine_0.induction: ##   0:00:00  Assert failed in Shadow: n.sv:40.20-40.42 ($assert$n.sv:40$26)
SBY 16:34:39 [n_shadow] summary: engine_0 (smtbmc z3) returned pass for basecase
SBY 16:34:39 [n_shadow] summary: engine_0 (smtbmc z3) returned FAIL for induction
SBY 16:34:39 [n_shadow] DONE (UNKNOWN, rc=4)
";
        assert_eq!(
            interpret_sby_output(log),
            SbyOutcome::Unknown(SbyFailure {
                sv_line: Some(40),
                step: None,
                unreached: Vec::new(),
            })
        );
    }

    #[test]
    fn interpret_timeout_and_error_are_distinct() {
        let timeout = "\
SBY 16:34:51 [t_shadow] Reached TIMEOUT (2 seconds). Terminating all subprocesses.
SBY 16:34:51 [t_shadow] DONE (TIMEOUT, rc=8)
";
        assert_eq!(interpret_sby_output(timeout), SbyOutcome::Timeout);
        assert_eq!(
            interpret_sby_output("SBY 16:34:57 [e_shadow] DONE (ERROR, rc=16)\n"),
            SbyOutcome::Error
        );
    }

    #[test]
    fn missing_solver_is_read_from_the_smtbmc_line() {
        let log = "SBY 18:04:50 [t_m] engine_0: ##   0:00:00  Solver: bitwuzla\n\
                   SBY 18:04:50 [t_m] engine_0: ##   0:00:00  SMT Solver 'bitwuzla' not found in path.\n\
                   SBY 18:04:50 [t_m] DONE (ERROR, rc=16)\n";
        assert_eq!(missing_solver(log).as_deref(), Some("bitwuzla"));
        // Kabuk tırnakları yutmuş olabilir (sahte sby, eski sürümler).
        assert_eq!(
            missing_solver("SMT Solver yices not found in path.").as_deref(),
            Some("yices")
        );
        assert_eq!(missing_solver("SBY [t_m] DONE (ERROR, rc=16)\n"), None);
        assert_eq!(missing_solver("SMT Solver 'z3' returned an error"), None);
    }

    #[test]
    fn exit_code_precedence() {
        assert_eq!(verify_exit_status(false, false, false, false), 0);
        assert_eq!(verify_exit_status(true, true, true, true), 6);
        assert_eq!(verify_exit_status(false, true, true, true), 3);
        assert_eq!(verify_exit_status(false, false, true, true), 8);
        assert_eq!(verify_exit_status(false, false, false, true), 7);
    }

    #[test]
    fn fail_log_without_location_still_fails() {
        let log = "SBY 12:00:01 [m] DONE (FAIL, rc=2)\n";
        assert_eq!(
            interpret_sby_output(log),
            SbyOutcome::Fail(SbyFailure::default())
        );
    }

    #[test]
    fn prop_name_found_on_assert_line() {
        let sv = "module Counter (\n);\n    property inv_0;\n        @(posedge clk)\n        \
                  count_r <= 8'd10;\n    endproperty\n    assert property (inv_0);\nendmodule\n";
        // Satır 7: assert property satırının kendisi.
        assert_eq!(prop_name_at(sv, 7), Some("inv_0".to_string()));
    }

    #[test]
    fn prop_name_found_scanning_up_from_property_body() {
        let sv = "    property ens_1;\n        @(posedge clk)\n        a |-> b;\n    endproperty\n";
        // Satır 3: property gövdesindeki ifade — yukarı tarama bulmalı.
        assert_eq!(prop_name_at(sv, 3), Some("ens_1".to_string()));
    }

    #[test]
    fn prop_name_via_volt_marker_on_immediate_assert() {
        let sv = "    always @(posedge clk)\n        \
                  if (!(rst)) assert (count_r <= 8'd10); // volt:inv_0\n";
        assert_eq!(prop_name_at(sv, 2), Some("inv_0".to_string()));
    }

    #[test]
    fn prop_name_out_of_range_clamps_to_last_line() {
        let sv = "    assume property (req_0);\n";
        assert_eq!(prop_name_at(sv, 999), Some("req_0".to_string()));
    }

    #[test]
    fn parse_helpers_reject_garbage() {
        assert_eq!(parse_step("no numbers here"), None);
        assert_eq!(parse_sv_line("Assert failed somewhere else"), None);
        assert_eq!(prop_in_line("assign x = y;"), None);
    }

    #[test]
    fn job_name_uses_sanitized_file_stem() {
        assert_eq!(job_name(Path::new("examples/soc/top.volt")), "top");
        assert_eq!(
            job_name(Path::new("23_provable_invariant.volt")),
            "23_provable_invariant"
        );
        assert_eq!(job_name(Path::new("odd-name.v2.volt")), "odd_name_v2");
    }

    #[test]
    fn sby_tasks_keep_source_order_and_dedupe_case_collisions() {
        let modules = ["SocTop".to_string(), "Gpio".to_string(), "GPIO".to_string()];
        let tasks = sby_tasks(&modules, &["Gpio".to_string()]);
        let names: Vec<&str> = tasks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["soctop", "gpio", "gpio_2"]);
        assert_eq!(tasks[1].top, "Gpio");
        assert!(tasks[1].multiclock);
        assert!(!tasks[0].multiclock);
    }

    /// ADR-0097: çok örnekli üst modülde yalnız düşen örnek etiketlenir.
    #[test]
    fn failing_instance_is_read_from_the_smtbmc_path() {
        let log = "SBY 19:31:56 [m_parent] engine_0: ##   0:00:00  Assert failed in Parent.bad: \
                   m.sv:34.21-34.39 (_witness_.check_assert_m_sv_34_10)\n";
        assert_eq!(failing_instance(log, "Parent").as_deref(), Some("bad"));
        let own = "engine_0: ##   0:00:00  Assert failed in Parent: m.sv:9.1-9.5\n";
        assert_eq!(failing_instance(own, "Parent"), None);
        assert_eq!(failing_instance(log, "Other"), None);
        assert_eq!(failing_instance("DONE (FAIL, rc=2)", "Parent"), None);
    }

    #[test]
    fn contract_modules_dedupes_in_first_seen_order() {
        let prop = |m: &str, n: &str| SvaProp {
            module_name: m.to_string(),
            name: n.to_string(),
            keyword: "invariant",
            span: volt_span::Span::new(volt_span::FileId(0), 0, 0),
            primitive: None,
            auto: None,
        };
        let props = [prop("B", "inv_0"), prop("A", "inv_0"), prop("B", "inv_1")];
        assert_eq!(contract_modules(&props), ["B", "A"]);
    }

    /// ADR-0066 §4: otomatik kontratın E5001'i kökenini söyler; köken
    /// ifadeden farklı yerdeyse (ör. `@mmio` niteliği) ikincil etiket alır.
    #[test]
    fn auto_contract_counterexample_names_its_origin() {
        let at = |s: u32| volt_span::Span::new(volt_span::FileId(0), s, s + 4);
        let auto = |from| volt_sv_emit::AutoProp {
            rule: "counter bound",
            text: "r <= 9".to_string(),
            subject: "wrap check on r".to_string(),
            from,
            reach: volt_sv_emit::CoverReach::Unknown,
        };
        let prop = |from| SvaProp {
            module_name: "C".to_string(),
            name: "inv_0".to_string(),
            keyword: "invariant",
            span: at(10),
            primitive: None,
            auto: Some(auto(from)),
        };
        let failure = SbyFailure {
            sv_line: None,
            step: Some(3),
            unreached: Vec::new(),
        };
        let (name, diag) =
            counterexample_diagnostic("C", &failure, "", (&[prop(at(10))], &[0], &[]), None);
        assert_eq!(name, ("C".to_string(), "inv_0".to_string()));
        assert_eq!(diag.spans.len(), 1, "köken = ifade: ikincil etiket yok");
        let note = diag
            .notes
            .iter()
            .find(|n| n.kind == NoteKind::Note)
            .expect("köken notu");
        assert!(note.text.contains("counter bound"), "{}", note.text);
        assert!(note.text.contains("r <= 9"), "{}", note.text);
        assert!(note.text.contains("wrap check on r"), "{}", note.text);

        let (_, diag) =
            counterexample_diagnostic("C", &failure, "", (&[prop(at(40))], &[0], &[]), None);
        assert_eq!(diag.spans.len(), 2);
        assert_eq!(diag.spans[1].span, at(40));
    }

    /// ADR-0165 (#572): sby'nin öneki atılır, adım adı yalnız boşluksuz
    /// bir sözcükse ve `ERROR`/`Warning` değilse atılır.
    #[test]
    fn tool_text_strips_the_sby_prefix_and_the_step() {
        assert_eq!(
            tool_text("SBY 19:00:15 [top_top] base: extern_ext.sv:2: ERROR: x"),
            "extern_ext.sv:2: ERROR: x"
        );
        assert_eq!(tool_text("SBY 19:00:15 [top_top] ERROR: x"), "ERROR: x");
        assert_eq!(
            tool_text("SBY 1 [t] Warning: Resizing a"),
            "Warning: Resizing a"
        );
        assert_eq!(
            tool_text("SBY 1 [t] engine_0: ##   0:00:00  ERROR: y"),
            "ERROR: y"
        );
        // Boşluk içeren ön söz adım adı değildir.
        assert_eq!(
            tool_text("SBY 1 [t] two words: ERROR: z"),
            "two words: ERROR: z"
        );
        assert_eq!(tool_text(": ERROR: e"), ": ERROR: e");
        assert_eq!(tool_text("no prefix"), "no prefix");
    }

    /// ADR-0165 (#572): yalnız `<kopya>:<satır>:` biçimi çevrilir;
    /// başka her satır olduğu gibi kalır.
    #[test]
    fn map_copy_name_translates_only_a_known_copy_with_a_line() {
        let sources = vec![volt_hir::ExternSourceFile {
            module: "Ext".to_string(),
            path: PathBuf::from("/p/rtl/ext.sv"),
            written: "rtl/ext.sv".to_string(),
            span: volt_span::Span::new(volt_span::FileId(0), 0, 0),
            kind: volt_hir::SourceKind::Compiled,
            place: None,
        }];
        let copies = vec!["extern_ext.sv".to_string()];
        let cwd = Some(std::path::Path::new("/p"));
        let shown = PathBuf::from("rtl/ext.sv").display().to_string();
        let map = |t: &str| map_copy_name(t, &copies, &sources, cwd);
        assert_eq!(
            map("extern_ext.sv:2: ERROR: syntax error"),
            format!("{shown}:2: ERROR: syntax error (extern Ext)")
        );
        assert_eq!(
            map("/src/extern_ext.sv:12: ERROR: e"),
            format!("{shown}:12: ERROR: e (extern Ext)")
        );
        for raw in [
            "extern_ext.sv:2x: ERROR: e",
            "extern_ext.sv::2: ERROR: e",
            "extern_ext.sv:2",
            "other.sv:2: ERROR: e",
            "ERROR: no file",
            "no colon",
        ] {
            assert_eq!(map(raw), raw);
        }
    }

    /// ADR-0165: ERROR satırları ve boyutlandırma uyarıları ayrı, sırasıyla
    /// ve tekrarsız toplanır; ötekiler alınmaz.
    #[test]
    fn yosys_messages_collects_errors_and_resizes_once() {
        let log = "SBY 1 [t] base: a.sv:1: ERROR: one\n\
                   SBY 1 [t] base: Warning: Resizing cell port T.e.y from 8 bits to 4 bits.\n\
                   SBY 1 [t] base: Warning: something else\n\
                   SBY 1 [t] base: a.sv:1: ERROR: one\n\
                   SBY 1 [t] base: Warning: Resizing cell port T.e.y from 8 bits to 4 bits.\n\
                   SBY 1 [t] engine_0: ERROR: two\n";
        let m = yosys_messages(log);
        assert_eq!(m.errors, vec!["a.sv:1: ERROR: one", "ERROR: two"]);
        assert_eq!(
            m.resized,
            vec!["Warning: Resizing cell port T.e.y from 8 bits to 4 bits."]
        );
    }

    /// #107: ilk başarısız satır ulaşılmayan cover satırlarından biri
    /// olduğunda.
    #[test]
    fn unreached_cover_is_the_failing_line_among_the_unreached() {
        let f = |sv_line, unreached: Vec<usize>| SbyFailure {
            sv_line,
            step: Some(19),
            unreached,
        };
        assert!(f(Some(7), vec![3, 7]).is_unreached_cover());
        assert!(!f(Some(7), vec![3]).is_unreached_cover());
        assert!(!f(None, vec![7]).is_unreached_cover());
    }
}
