//! Testbench çıktısının (sv-emit VOLT-* protokolü) ayrıştırılması.

use super::contracts::{parse_contract_fail, ContractViolation};

/// Bir test yürütülebilirinden ayrıştırılan tek test sonucu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TestOutcome {
    pub name: String,
    pub passed: bool,
    /// `VOLT-ASSERT-FAIL <kind> <loc> left=<l> right=<r>` ayrıntısı.
    pub failure: Option<AssertFailure>,
    /// `VOLT-CONTRACT-FAIL` — testi düşüren kontrat ihlali (ADR-0064).
    pub contract: Option<ContractViolation>,
    /// Düşen testin dalga formu açma satırı (ADR-0095); testbench
    /// çıktısında yok, sürücü ekler.
    pub waveform: Option<String>,
    /// Benzetim bu testin ortasında bitti (ADR-0130): `VOLT-TEST-BEGIN`
    /// basıldı, `VOLT-TEST-END` basılmadı. Böyle test kalmış sayılır.
    /// `parse_tb_output` yalnız yarıda kaldığını bilir (kod `None`, ileti
    /// yok); çıkış kodunu ve simülatör iletilerini `reconcile` doldurur.
    pub stop: Option<SimStop>,
    /// Tasarım bu testte `$finish` çağırdı (ADR-0162): testbench testi
    /// orada `VOLT-FINISH` ile bitirdi; testin geri kalanı koşmadı, test
    /// kalmış sayılır.
    pub finish: Option<Finish>,
    /// Simülatörün bu testte bulamadığı `$readmem` dosyaları (ADR-0164):
    /// bellek dosyanın değerleri yerine boş kaldı; test kalmış sayılır.
    pub missing_files: Vec<MissingFile>,
}

/// Simülatörün bulamadığı `$readmemh`/`$readmemb` dosyası (ADR-0164).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct MissingFile {
    /// Gövdenin verdiği ad (`rom.hex`), simülatörün satırından.
    pub file: String,
    /// Simülatörün satırı.
    pub message: String,
    /// Dosyayı okuyan gövde satırı: extern'in adı, kullanıcının dosyası
    /// ve satır; `locate_missing_file` doldurur.
    pub source: Option<(String, String, u32)>,
}

/// Tasarımın `$finish`'i (ADR-0162).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Finish {
    /// Simülatörün bu testteki son satırları (`VOLT-FINISH`'e kadar):
    /// Verilator'ın `- <dosya>:<satır>: Verilog $finish` satırı ve
    /// tasarımın kendi çıktısı, en çok `MAX_SIM_MESSAGES` satır.
    pub messages: Vec<String>,
    /// Verilator'ın `$finish` satırındaki konum: benzetim dizinine
    /// yerleştirilen dosyanın adı (`extern_chk.sv`) ve satır.
    pub at: Option<(String, u32)>,
    /// O dosya bir extern'in kaynağıysa extern'in adı ve kullanıcının
    /// dosyasının yolu (`Chk`, `rtl/chk.sv`); `locate_finish` doldurur.
    pub source: Option<(String, String)>,
}

/// Benzetim sürecinin beklenmedik bitişi (ADR-0130).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SimStop {
    /// Sürecin çıkış kodu; sinyalle sonlandıysa `None`.
    pub code: Option<i32>,
    /// Simülatörün kendi iletileri (`%Fatal`, `%Error` …): son
    /// `VOLT-TEST-BEGIN`'den sonraki protokol dışı stdout satırları ve
    /// stderr, en çok `MAX_SIM_MESSAGES` satır.
    pub messages: Vec<String>,
}

/// Hiçbir teste bağlanamayan beklenmedik bitiş: son testten sonra, iki
/// test arasında ya da ilk testten önce (ADR-0130).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GroupStop {
    pub module: String,
    /// Bitişten önce sonucu yazılan son test.
    pub after: Option<String>,
    pub stop: SimStop,
}

/// Bir grubun testbench koşusu, gruptaki testlerle uzlaştırılmış.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GroupRun {
    /// Sonucu olan testler; yarıda kalan test kalmış (`stop` dolu).
    pub outcomes: Vec<TestOutcome>,
    /// Hiç başlamayan testler, gruptaki sırasıyla. Geçti sayılmaz.
    pub not_run: Vec<String>,
    pub stop: Option<GroupStop>,
}

/// Raporda bir duruştan gösterilen en çok simülatör satırı.
const MAX_SIM_MESSAGES: usize = 20;

/// Testbench'in olağan bitişi: her test sonucunu yazar ve süreç, kalan
/// test yoksa 0, varsa 1 ile çıkar (sv-emit `test_testbench`). Bunun
/// dışındaki her bitiş simülatörün koşuyu kestiğini gösterir (`$fatal`,
/// `$error`, `$stop`, başarısız `assert`, çökme): yarıda kalan test
/// kalır, başlamayanlar "not run" olur, teste bağlanamayan bitiş grubun
/// duruşudur (ADR-0130). Verilator koşuyu keserken de 1 ile çıkar; bu
/// yüzden çıkış kodu tek başına yetmez, eksik `VOLT-TEST-END` de bakılır.
/// `$finish` süreci bitirmez: testbench o testi bitirir, test kalır ve
/// sonraki testler koşar (ADR-0162); kural `parse_tb_output`'tadır, olağan
/// bitişin parçasıdır.
pub(super) fn reconcile(
    module: &str,
    tests: &[String],
    (stdout, stderr): (&str, &str),
    code: Option<i32>,
) -> GroupRun {
    let mut outcomes = parse_tb_output(stdout);
    let not_run: Vec<String> = tests
        .iter()
        .filter(|t| !outcomes.iter().any(|o| o.name == **t))
        .cloned()
        .collect();
    let interrupted = outcomes.iter().any(|o| o.stop.is_some());
    // Testbench'in kendi gördüğü kalan test: süreç 1 ile çıkar. Sürücünün
    // kalmış saydığı ama testbench'in `ok` bitirdiği test (`$readmem`
    // dosyası bulunamadı, ADR-0164) çıkış kodunu değiştirmez.
    let failed = stdout
        .lines()
        .filter_map(|l| l.strip_prefix("VOLT-TEST-END "))
        .any(|rest| rest.trim_end().ends_with(" fail"));
    let expected = i32::from(failed);
    if !interrupted && not_run.is_empty() && code == Some(expected) {
        return GroupRun {
            outcomes,
            not_run,
            stop: None,
        };
    }
    let stop = SimStop {
        code,
        messages: sim_messages(stdout, stderr),
    };
    if let Some(o) = outcomes.iter_mut().find(|o| o.stop.is_some()) {
        o.stop = Some(stop);
        return GroupRun {
            outcomes,
            not_run,
            stop: None,
        };
    }
    let after = outcomes.last().map(|o| o.name.clone());
    GroupRun {
        outcomes,
        not_run,
        stop: Some(GroupStop {
            module: module.to_string(),
            after,
            stop,
        }),
    }
}

/// Simülatörün iletileri: son `VOLT-TEST-BEGIN`'den (yoksa baştan)
/// sonraki protokol dışı stdout satırları, ardından stderr.
fn sim_messages(stdout: &str, stderr: &str) -> Vec<String> {
    let lines: Vec<&str> = stdout.lines().collect();
    // Başlangıç satırının kendisi de alınır; protokol satırı olarak elenir.
    let start = lines
        .iter()
        .rposition(|l| l.starts_with("VOLT-TEST-BEGIN "))
        .unwrap_or(0);
    lines[start..]
        .iter()
        .copied()
        .chain(stderr.lines())
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty() && !l.starts_with("VOLT-"))
        .take(MAX_SIM_MESSAGES)
        .map(str::to_string)
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AssertFailure {
    pub kind: String,
    pub loc: String,
    pub left: u64,
    pub right: u64,
    /// `loop=i=3,j=1` — hata `for` içindeyse sayaç değerleri (ADR-0058).
    pub loop_ctx: Option<String>,
    /// `port=addr:u3` — port genişlik hatasında (ad, tip) (ADR-0059).
    pub port: Option<(String, String)>,
    /// Enum değerli karşılaştırmada varyant adları (ADR-0074); testbench
    /// çıktısında yok, sürücü iddianın konumundan ekler.
    pub labels: Option<crate::sim_lower::ValueLabels>,
}

/// Testbench stdout'unu sonuçlara çevirir (sv-emit VOLT-* protokolü).
/// `VOLT-TEST-BEGIN`'i basılıp `VOLT-TEST-END`'i basılmayan test (süreç
/// testin ortasında bitti) kalmış bir sonuç olarak en sona eklenir.
/// `VOLT-FINISH`'li test (tasarım `$finish` çağırdı, ADR-0162) geçmez:
/// testin bütün adımları koşmadı. Simülatörün `$readmem file not found`
/// dediği test (ADR-0164) geçmez: bellek dosyanın değerleri yerine boş
/// kaldı. Kural yalnız buradadır.
pub(super) fn parse_tb_output(out: &str) -> Vec<TestOutcome> {
    let mut results = Vec::new();
    let mut pending_fail: Option<AssertFailure> = None;
    let mut pending_contract: Option<ContractViolation> = None;
    let mut pending_finish: Option<Finish> = None;
    let mut begun: Option<&str> = None;
    // Geçerli testin protokol dışı satırları (simülatörün ve tasarımın).
    let mut section: Vec<&str> = Vec::new();
    for line in out.lines() {
        if let Some(rest) = line.strip_prefix("VOLT-ASSERT-FAIL ") {
            pending_fail = parse_assert_fail(rest);
        } else if let Some(rest) = line.strip_prefix("VOLT-CONTRACT-FAIL ") {
            pending_contract = parse_contract_fail(rest);
        } else if line.trim_end() == "VOLT-FINISH" {
            pending_finish = Some(finish_of(&section));
        } else if let Some(name) = line.strip_prefix("VOLT-TEST-BEGIN ") {
            begun = Some(name);
            section.clear();
        } else if let Some(rest) = line.strip_prefix("VOLT-TEST-END ") {
            let (name, status) = match rest.rsplit_once(' ') {
                Some(pair) => pair,
                None => continue,
            };
            begun = None;
            let missing_files = missing_files_of(&section);
            section.clear();
            let finish = pending_finish.take();
            results.push(TestOutcome {
                name: name.to_string(),
                passed: status == "ok" && finish.is_none() && missing_files.is_empty(),
                failure: pending_fail.take(),
                contract: pending_contract.take(),
                waveform: None,
                stop: None,
                finish,
                missing_files,
            });
        } else if !line.starts_with("VOLT-") {
            section.push(line);
        }
    }
    if let Some(name) = begun {
        results.push(TestOutcome {
            name: name.to_string(),
            passed: false,
            failure: pending_fail.take(),
            contract: pending_contract.take(),
            waveform: None,
            stop: Some(SimStop {
                code: None,
                messages: Vec::new(),
            }),
            finish: pending_finish.take(),
            missing_files: missing_files_of(&section),
        });
    }
    results
}

/// Verilator'ın bulunamayan `$readmem` dosyası satırı:
/// `%Warning: rom.hex:0: $readmem file not found` (`$readmemh` ve
/// `$readmemb` aynı satırı yazar; dosyanın adı gövdenin verdiğidir).
const READMEM_NOT_FOUND: &str = ": $readmem file not found";

/// Testin satırlarındaki bulunamayan `$readmem` dosyaları, sırasıyla.
fn missing_files_of(section: &[&str]) -> Vec<MissingFile> {
    section
        .iter()
        .map(|l| l.trim())
        .filter_map(|line| {
            let rest = line.strip_suffix(READMEM_NOT_FOUND)?;
            let named = rest.strip_prefix("%Warning")?;
            let named = named.split_once(": ").map_or(named, |(_, n)| n);
            let file = named.rsplit_once(':').map_or(named, |(f, _)| f);
            Some(MissingFile {
                file: file.to_string(),
                message: line.to_string(),
                source: None,
            })
        })
        .collect()
}

/// Bulunamayan dosyayı okuyan gövde satırını bulur: extern kaynaklarında
/// ve başlıklarında (kullanıcının dosyalarında) dosyanın adını tırnak
/// içinde anan ilk `$readmem` satırı; `//` ile başlayan satır sayılmaz.
/// Yol `cwd`'ye göre göreli gösterilir. Ad hesaplanıyorsa (parametre,
/// makro) satır bulunmaz ve yer yazılmaz.
pub(super) fn locate_missing_file(
    missing: &mut MissingFile,
    externs: &[volt_hir::ExternSourceFile],
    cwd: Option<&std::path::Path>,
) {
    let quoted = format!("\"{}\"", missing.file);
    let readers = externs.iter().filter(|e| {
        matches!(
            e.kind,
            volt_hir::SourceKind::Compiled | volt_hir::SourceKind::Header
        )
    });
    for src in readers {
        let Ok(text) = std::fs::read_to_string(&src.path) else {
            continue;
        };
        let hit = text.lines().position(|l| {
            !l.trim_start().starts_with("//") && l.contains("$readmem") && l.contains(&quoted)
        });
        if let Some(i) = hit {
            let shown = cwd
                .and_then(|dir| src.path.strip_prefix(dir).ok())
                .unwrap_or(&src.path);
            let line = u32::try_from(i + 1).unwrap_or(u32::MAX);
            missing.source = Some((src.module.clone(), shown.display().to_string(), line));
            return;
        }
    }
}

/// `VOLT-FINISH`'ten önceki satırlardan `$finish`'in ayrıntısı: son
/// `MAX_SIM_MESSAGES` dolu satır (Verilator'ın `$finish` satırı sonuncudur)
/// ve o satırdaki konum.
fn finish_of(section: &[&str]) -> Finish {
    let lines: Vec<&str> = section
        .iter()
        .map(|l| l.trim_end())
        .filter(|l| !l.trim().is_empty())
        .collect();
    let skip = lines.len().saturating_sub(MAX_SIM_MESSAGES);
    Finish {
        messages: lines[skip..].iter().map(|l| l.to_string()).collect(),
        at: lines.iter().rev().find_map(|l| finish_site(l)),
        source: None,
    }
}

/// Verilator 5'in `$finish` satırı: `- extern_chk.sv:2: Verilog $finish`.
fn finish_site(line: &str) -> Option<(String, u32)> {
    let rest = line
        .trim()
        .strip_prefix("- ")?
        .strip_suffix(": Verilog $finish")?;
    let (file, n) = rest.rsplit_once(':')?;
    Some((file.to_string(), n.parse().ok()?))
}

/// `$finish`'in dosyası yerleştirilen bir extern kopyasıysa (`copies[i]`,
/// `externs[i]`'nin benzetim dizinindeki adı) extern'i ve kullanıcının
/// dosyasını `finish.source`'a yazar. Yol `cwd`'ye göre göreli gösterilir
/// (çözülmüş `@source` yolu kanoniktir); altında değilse olduğu gibi.
pub(super) fn locate_finish(
    finish: &mut Finish,
    copies: &[String],
    externs: &[volt_hir::ExternSourceFile],
    cwd: Option<&std::path::Path>,
) {
    let Some((file, _)) = &finish.at else {
        return;
    };
    let Some(src) = copies
        .iter()
        .position(|c| c == file)
        .and_then(|i| externs.get(i))
    else {
        return;
    };
    let shown = cwd
        .and_then(|dir| src.path.strip_prefix(dir).ok())
        .unwrap_or(&src.path);
    finish.source = Some((src.module.clone(), shown.display().to_string()));
}

/// `assert_eq dosya.volt:24 left=1 right=0` → AssertFailure.
pub(super) fn parse_assert_fail(rest: &str) -> Option<AssertFailure> {
    let mut parts = rest.split_whitespace();
    let kind = parts.next()?.to_string();
    let loc = parts.next()?.to_string();
    let left = parts.next()?.strip_prefix("left=")?.parse().ok()?;
    let right = parts.next()?.strip_prefix("right=")?.parse().ok()?;
    let (mut loop_ctx, mut port) = (None, None);
    for extra in parts {
        if let Some(vars) = extra.strip_prefix("loop=") {
            loop_ctx = Some(vars.replace('=', " = ").replace(',', ", "));
        } else if let Some((name, ty)) = extra.strip_prefix("port=").and_then(|p| p.split_once(':'))
        {
            port = Some((name.to_string(), ty.to_string()));
        }
    }
    Some(AssertFailure {
        kind,
        loc,
        left,
        right,
        loop_ctx,
        port,
        labels: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_tb_output_reads_ok_and_fail() {
        let out = "VOLT-TEST-BEGIN a\nVOLT-TEST-END a ok\n\
                   VOLT-TEST-BEGIN b\n\
                   VOLT-ASSERT-FAIL assert_eq uart_tx_test.volt:24 left=1 right=0\n\
                   VOLT-TEST-END b fail\n";
        let results = parse_tb_output(out);
        assert_eq!(results.len(), 2);
        assert!(results[0].passed);
        assert!(results[0].failure.is_none());
        assert!(!results[1].passed);
        let f = results[1].failure.as_ref().expect("hata ayrıntısı");
        assert_eq!(f.kind, "assert_eq");
        assert_eq!(f.loc, "uart_tx_test.volt:24");
        assert_eq!((f.left, f.right), (1, 0));
    }

    #[test]
    fn parse_assert_fail_reads_port_and_loop_context() {
        let f = parse_assert_fail(
            "port_overflow t_test.volt:14 left=8 right=3 loop=i=8,j=1 port=addr:u3",
        )
        .expect("ayrışmalı");
        assert_eq!(f.kind, "port_overflow");
        assert_eq!((f.left, f.right), (8, 3));
        assert_eq!(f.loop_ctx.as_deref(), Some("i = 8, j = 1"));
        assert_eq!(f.port, Some(("addr".to_string(), "u3".to_string())));
    }

    #[test]
    fn parse_tb_output_attaches_contract_violation_to_its_test() {
        let out = "VOLT-TEST-BEGIN a\n\
                   VOLT-CONTRACT-FAIL Cnt.inv_0 cycle=6 inst=TOP.Cnt\n\
                   VOLT-TEST-END a fail\n\
                   VOLT-TEST-BEGIN b\nVOLT-TEST-END b ok\nVOLT-COVER Cnt.cov_0 3\n";
        let results = parse_tb_output(out);
        assert_eq!(results.len(), 2);
        let v = results[0].contract.as_ref().expect("ihlal");
        assert_eq!((v.id.as_str(), v.cycle), ("Cnt.inv_0", 6));
        assert!(results[0].failure.is_none());
        assert!(results[1].contract.is_none());
    }

    #[test]
    fn parse_tb_output_ignores_noise_lines() {
        let out = "some verilator chatter\nVOLT-TEST-END only ok\n";
        let results = parse_tb_output(out);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "only");
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| n.to_string()).collect()
    }

    /// Verilator 5.054'ün `$fatal`'da bastığı çıktı (#377): ikinci test
    /// ortada kesilir, süreç 1 ile çıkar, üçüncü test hiç başlamaz.
    const FATAL_RUN: &str = "VOLT-TEST-BEGIN first_ok\nVOLT-TEST-END first_ok ok\n\
                             VOLT-TEST-BEGIN trips_checker\n\
                             [4] %Fatal: extern_chk.sv:2: Assertion failed in TOP.M.c: value out of range\n\
                             %Error: extern_chk.sv:2: Verilog $stop\nAborting...\n";

    #[test]
    fn parse_tb_output_keeps_a_test_that_began_but_never_ended_as_failed() {
        let results = parse_tb_output(FATAL_RUN);
        assert_eq!(results.len(), 2);
        assert!(results[0].passed && results[0].stop.is_none());
        assert_eq!(results[1].name, "trips_checker");
        assert!(!results[1].passed);
        assert!(results[1].stop.is_some());
    }

    #[test]
    fn reconcile_fails_the_interrupted_test_and_lists_the_tests_that_never_ran() {
        let tests = names(&["first_ok", "trips_checker", "never_runs"]);
        let run = reconcile("M", &tests, (FATAL_RUN, ""), Some(1));
        assert_eq!(run.outcomes.len(), 2);
        assert!(run.outcomes[0].passed);
        let stopped = &run.outcomes[1];
        assert!(!stopped.passed);
        let stop = stopped.stop.as_ref().expect("duruş");
        assert_eq!(stop.code, Some(1));
        assert_eq!(
            stop.messages,
            [
                "[4] %Fatal: extern_chk.sv:2: Assertion failed in TOP.M.c: value out of range",
                "%Error: extern_chk.sv:2: Verilog $stop",
                "Aborting...",
            ]
        );
        assert_eq!(run.not_run, ["never_runs"]);
        assert!(run.stop.is_none(), "duruş teste bağlandı");
    }

    #[test]
    fn reconcile_leaves_a_normal_run_unchanged() {
        // Hepsi geçti, çıkış 0; biri kaldı, çıkış 1 (testbench'in sözleşmesi).
        let ok = "VOLT-TEST-BEGIN a\nVOLT-TEST-END a ok\nVOLT-TEST-BEGIN b\nVOLT-TEST-END b ok\n";
        let run = reconcile("M", &names(&["a", "b"]), (ok, ""), Some(0));
        assert_eq!(run.outcomes, parse_tb_output(ok));
        assert!(run.not_run.is_empty() && run.stop.is_none());
        let failing = "VOLT-TEST-BEGIN a\n\
                       VOLT-ASSERT-FAIL assert_eq t.volt:3 left=1 right=2\n\
                       VOLT-TEST-END a fail\nVOLT-TEST-BEGIN b\nVOLT-TEST-END b ok\n";
        let run = reconcile("M", &names(&["a", "b"]), (failing, ""), Some(1));
        assert_eq!(run.outcomes, parse_tb_output(failing));
        assert!(run.not_run.is_empty() && run.stop.is_none());
    }

    #[test]
    fn reconcile_reports_an_unexpected_exit_after_the_last_test_as_a_group_stop() {
        let ok = "VOLT-TEST-BEGIN a\nVOLT-TEST-END a ok\n";
        // Hepsi geçti ama süreç 1 ile (ya da sinyalle) çıktı.
        for code in [Some(1), Some(134), None] {
            let run = reconcile("M", &names(&["a"]), (ok, "boom\n"), code);
            assert!(run.outcomes[0].passed, "{code:?}");
            let s = run.stop.expect("grup duruşu");
            assert_eq!(s.module, "M");
            assert_eq!(s.after.as_deref(), Some("a"));
            assert_eq!(s.stop.code, code);
            assert_eq!(s.stop.messages, ["boom"]);
        }
        // Kalan test var ama süreç 0 ile çıktı: testbench 1 vermeliydi.
        let failing = "VOLT-TEST-BEGIN a\nVOLT-TEST-END a fail\n";
        let run = reconcile("M", &names(&["a"]), (failing, ""), Some(0));
        assert!(run.stop.is_some());
    }

    #[test]
    fn reconcile_reports_a_run_that_ended_between_tests_or_before_the_first() {
        // Süreç iki test arasında 0 ile bitti: kalan test "not run".
        let between = "VOLT-TEST-BEGIN a\nVOLT-TEST-END a ok\n";
        let run = reconcile("M", &names(&["a", "b"]), (between, ""), Some(0));
        assert_eq!(run.not_run, ["b"]);
        assert_eq!(run.stop.expect("duruş").after.as_deref(), Some("a"));
        // Hiçbir test başlamadı.
        let run = reconcile("M", &names(&["a"]), ("", "segfault\n"), None);
        assert_eq!(run.not_run, ["a"]);
        let s = run.stop.expect("duruş");
        assert_eq!(s.after, None);
        assert_eq!(s.stop.messages, ["segfault"]);
    }

    #[test]
    fn sim_messages_start_after_the_last_test_begin_and_are_capped() {
        let noisy: String = (0..30).map(|i| format!("line {i}\n")).collect();
        let out = format!("old chatter\nVOLT-TEST-BEGIN a\n{noisy}");
        let msgs = sim_messages(&out, "");
        assert_eq!(msgs.len(), MAX_SIM_MESSAGES);
        assert_eq!(msgs[0], "line 0");
        // Başlangıç satırı yoksa baştan; boş satırlar ve protokol satırları atlanır.
        assert_eq!(
            sim_messages("a\n\nVOLT-COVER x 1\n", "  \nb  \n"),
            ["a", "b"]
        );
    }

    /// Verilator 5.054'ün #382'deki çıktısı: ikinci test denetleyiciyi
    /// tetikler, tasarım `$finish` çağırır, testbench testi `VOLT-FINISH`
    /// ile bitirir; üçüncü test koşar.
    const FINISH_RUN: &str = "VOLT-TEST-BEGIN ok_case\nVOLT-TEST-END ok_case ok\n\
                              VOLT-TEST-BEGIN trips_checker\n\
                              CHECK v=200\n\
                              - extern_chk.sv:2: Verilog $finish\n\
                              VOLT-FINISH\n\
                              VOLT-TEST-END trips_checker fail\n\
                              VOLT-TEST-BEGIN after\nVOLT-TEST-END after ok\n";

    #[test]
    fn a_test_the_design_ended_with_finish_fails_with_the_simulator_lines() {
        let results = parse_tb_output(FINISH_RUN);
        assert_eq!(results.len(), 3);
        assert!(results[0].passed && results[0].finish.is_none());
        let trips = &results[1];
        assert!(!trips.passed);
        assert!(trips.stop.is_none() && trips.failure.is_none());
        let f = trips.finish.as_ref().expect("$finish");
        assert_eq!(
            f.messages,
            ["CHECK v=200", "- extern_chk.sv:2: Verilog $finish"]
        );
        assert_eq!(f.at, Some(("extern_chk.sv".to_string(), 2)));
        assert_eq!(f.source, None);
        // The next test ran and has its own, clean result.
        assert!(results[2].passed && results[2].finish.is_none());
    }

    #[test]
    fn a_finish_fails_the_test_even_when_its_end_line_says_ok() {
        // The rule is the driver's, not only the testbench's (ADR-0162).
        let out = "VOLT-TEST-BEGIN a\nVOLT-FINISH\nVOLT-TEST-END a ok\n\
                   VOLT-TEST-BEGIN b\nVOLT-TEST-END b ok\n";
        let results = parse_tb_output(out);
        assert!(!results[0].passed);
        let f = results[0].finish.as_ref().expect("$finish");
        assert!(f.messages.is_empty() && f.at.is_none());
        assert!(results[1].passed && results[1].finish.is_none());
    }

    #[test]
    fn the_finish_lines_are_the_last_ones_of_the_test_and_capped() {
        let noisy: String = (0..30).map(|i| format!("line {i}\n")).collect();
        let out = format!(
            "VOLT-TEST-BEGIN a\nVOLT-TEST-END a ok\nVOLT-TEST-BEGIN b\n{noisy}\
             VOLT-COVER x 1\n\n- chk.sv:9: Verilog $finish\nVOLT-FINISH\nVOLT-TEST-END b fail\n"
        );
        let f = parse_tb_output(&out)[1].finish.clone().expect("$finish");
        assert_eq!(f.messages.len(), MAX_SIM_MESSAGES);
        assert_eq!(f.messages[0], "line 11");
        assert_eq!(
            f.messages.last().map(String::as_str),
            Some("- chk.sv:9: Verilog $finish")
        );
        assert_eq!(f.at, Some(("chk.sv".to_string(), 9)));
    }

    /// Verilator 5.054, gövdenin `$readmemh`'i dosyayı bulamayınca (#568):
    /// uyarıyı yazar, belleği 0 bırakır, testbench testi `ok` bitirir.
    const READMEM_RUN: &str = "VOLT-TEST-BEGIN reads_rom\n\
                               %Warning: rom.hex:0: $readmem file not found\n\
                               %Warning: data/b.mem:0: $readmem file not found\n\
                               VOLT-TEST-END reads_rom ok\n\
                               VOLT-TEST-BEGIN other\n\
                               loading rom.hex with $readmemh\n\
                               VOLT-TEST-END other ok\n";

    /// ADR-0164: simülatörün bulamadığı `$readmem` dosyası testi düşürür;
    /// her dosya adıyla ve simülatörün satırıyla kaydedilir. Onu anan
    /// başka bir satır (tasarımın `$display`'i) testi düşürmez.
    #[test]
    fn a_readmem_file_the_simulator_did_not_find_fails_the_test() {
        let results = parse_tb_output(READMEM_RUN);
        assert_eq!(results.len(), 2);
        let rom = &results[0];
        assert!(!rom.passed);
        assert!(rom.stop.is_none() && rom.finish.is_none() && rom.failure.is_none());
        let files: Vec<(&str, &str)> = rom
            .missing_files
            .iter()
            .map(|m| (m.file.as_str(), m.message.as_str()))
            .collect();
        assert_eq!(
            files,
            [
                ("rom.hex", "%Warning: rom.hex:0: $readmem file not found"),
                (
                    "data/b.mem",
                    "%Warning: data/b.mem:0: $readmem file not found"
                ),
            ]
        );
        assert!(rom.missing_files.iter().all(|m| m.source.is_none()));
        assert!(results[1].passed && results[1].missing_files.is_empty());
    }

    /// Testbench her testi `ok` bitirip 0 ile çıktı: koşu olağandır
    /// (duruş yok), `$readmem`'li test yine kalır.
    #[test]
    fn reconcile_keeps_a_run_with_a_missing_readmem_file_normal() {
        let names = vec!["reads_rom".to_string(), "other".to_string()];
        let run = reconcile("M", &names, (READMEM_RUN, ""), Some(0));
        assert!(run.stop.is_none() && run.not_run.is_empty());
        assert!(run.outcomes.iter().all(|o| o.stop.is_none()));
        assert!(!run.outcomes[0].passed && run.outcomes[1].passed);
        // Testbench'in kendi kalan testi varken 1 ile çıkar: o da olağan.
        let out = format!("{READMEM_RUN}VOLT-TEST-BEGIN c\nVOLT-TEST-END c fail\n");
        let names = vec!["reads_rom".into(), "other".into(), "c".into()];
        let run = reconcile("M", &names, (&out, ""), Some(1));
        assert!(run.stop.is_none() && run.outcomes.iter().all(|o| o.stop.is_none()));
    }

    /// Dosyayı okuyan gövde satırı: extern kaynaklarında ve başlıklarında
    /// dosyanın adını tırnak içinde anan ilk `$readmem` çağrısı; yorum
    /// satırı sayılmaz, bulunamazsa yer yazılmaz.
    #[test]
    fn locate_missing_file_names_the_extern_and_the_line_of_the_body() {
        let dir = std::env::temp_dir().join(format!("volt-locate-readmem-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("rtl")).expect("dizin");
        let sv = dir.join("rtl").join("rom.sv");
        std::fs::write(
            &sv,
            "module Rom;\n  // initial $readmemh(\"rom.hex\", old);\n  logic [7:0] m [0:3];\n  \
             initial $readmemh( \"rom.hex\" , m);\nendmodule\n",
        )
        .expect("sv");
        let hex = dir.join("rtl").join("rom.hex");
        std::fs::write(&hex, "11\n").expect("hex");
        let file = |module: &str, path: &std::path::Path| volt_hir::ExternSourceFile {
            module: module.to_string(),
            path: path.to_path_buf(),
            written: String::new(),
            span: volt_span::Span::new(volt_span::FileId(0), 0, 0),
            kind: volt_hir::source_kind(path),
            place: None,
        };
        let externs = [file("Rom", &hex), file("Rom", &sv)];
        let mut m = MissingFile {
            file: "rom.hex".to_string(),
            message: String::new(),
            source: None,
        };
        locate_missing_file(&mut m, &externs, Some(&dir));
        let shown = std::path::Path::new("rtl")
            .join("rom.sv")
            .display()
            .to_string();
        assert_eq!(m.source, Some(("Rom".to_string(), shown, 4)));
        let mut other = MissingFile {
            file: "table.hex".to_string(),
            message: String::new(),
            source: None,
        };
        locate_missing_file(&mut other, &externs, Some(&dir));
        assert_eq!(other.source, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn finish_site_reads_verilators_line_only() {
        assert_eq!(
            finish_site("  - extern_1_chk.sv:12: Verilog $finish  "),
            Some(("extern_1_chk.sv".to_string(), 12))
        );
        assert_eq!(
            finish_site("- C:/x/chk.sv:3: Verilog $finish"),
            Some(("C:/x/chk.sv".to_string(), 3))
        );
        for other in [
            "extern_chk.sv:2: Verilog $finish",
            "- extern_chk.sv:x: Verilog $finish",
            "- extern_chk.sv: Verilog $finish",
            "- extern_chk.sv:2: Verilog $stop",
        ] {
            assert_eq!(finish_site(other), None, "{other}");
        }
    }

    #[test]
    fn reconcile_keeps_a_run_with_a_finished_test_normal() {
        // The finished test failed, so exit code 1 is the testbench's own:
        // nothing is "not run" and there is no stop.
        let tests = names(&["ok_case", "trips_checker", "after"]);
        let run = reconcile("M", &tests, (FINISH_RUN, ""), Some(1));
        assert!(run.not_run.is_empty() && run.stop.is_none());
        assert!(run.outcomes.iter().all(|o| o.stop.is_none()));
        assert_eq!(run.outcomes, parse_tb_output(FINISH_RUN));
    }

    #[test]
    fn locate_finish_names_the_extern_and_the_users_file() {
        let externs = vec![
            volt_hir::ExternSourceFile {
                module: "Pll".to_string(),
                path: std::path::PathBuf::from("/p/rtl/chk.sv"),
                written: String::new(),
                span: volt_span::Span::new(volt_span::FileId(0), 0, 0),
                kind: volt_hir::SourceKind::Compiled,
                place: None,
            },
            volt_hir::ExternSourceFile {
                module: "Chk".to_string(),
                path: std::path::PathBuf::from("/p/ip/chk.sv"),
                written: String::new(),
                span: volt_span::Span::new(volt_span::FileId(0), 0, 0),
                kind: volt_hir::SourceKind::Compiled,
                place: None,
            },
        ];
        let copies = names(&["extern_chk.sv", "extern_1_chk.sv"]);
        let at = |file: &str| Finish {
            messages: Vec::new(),
            at: Some((file.to_string(), 2)),
            source: None,
        };
        let cwd = std::path::Path::new("/p");
        let mut f = at("extern_1_chk.sv");
        locate_finish(&mut f, &copies, &externs, Some(cwd));
        assert_eq!(f.source, Some(("Chk".to_string(), "ip/chk.sv".to_string())));
        // Not under the working directory: the path as it is.
        let mut f = at("extern_chk.sv");
        locate_finish(&mut f, &copies, &externs, Some(std::path::Path::new("/q")));
        assert_eq!(
            f.source,
            Some(("Pll".to_string(), "/p/rtl/chk.sv".to_string()))
        );
        // A file that is no extern's copy, or no location at all: nothing.
        let mut f = at("M.sv");
        locate_finish(&mut f, &copies, &externs, Some(cwd));
        assert_eq!(f.source, None);
        let mut f = Finish {
            at: None,
            ..at("x")
        };
        locate_finish(&mut f, &copies, &externs, Some(cwd));
        assert_eq!(f.source, None);
    }

    #[test]
    fn parse_assert_fail_rejects_malformed() {
        assert!(parse_assert_fail("assert_eq file:1 left=x right=0").is_none());
        assert!(parse_assert_fail("assert_eq").is_none());
    }
}
