//! `@source` dosyalarının araçlara verilişi (ADR-0164, #568, #569, #571):
//! uzantıya göre sınıflandırma, başlık ve veri dosyalarının kendi
//! adlarıyla yerleşimi, include dizinleri, `.vlt`'nin yalnız Verilator'a
//! gidişi ve simülatörün bulamadığı `$readmem` dosyasında testin kalması.
//!
//! Girdiler `tests/fixtures/extern_files/<durum>/`; her test durumu geçici
//! bir dizine kopyalar ve `volt`'u orada koşar. Beklenen değerler
//! fikstürlerin yorumlarında elle hesaplanmıştır (veri dosyalarının
//! satırları), derleyicinin çıktısından alınmamıştır.
//!
//! Gerçek Verilator ve sby gerekir: yoksa testler atlanır; araçlı işte
//! (`VOLT_REQUIRE_TOOLS`) yokluk testi düşürür (ADR-0079 §3).

mod tools;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("depo kökü")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("dizin");
    for entry in std::fs::read_dir(from).expect("fikstür dizini") {
        let entry = entry.expect("girdi");
        let dest = to.join(entry.file_name());
        if entry.file_type().expect("tür").is_dir() {
            copy_dir(&entry.path(), &dest);
        } else {
            std::fs::copy(entry.path(), &dest).expect("kopya");
        }
    }
}

/// `tests/fixtures/extern_files/<case>`'in geçici kopyası.
fn fixture(case: &str, tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-extern-files-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&repo().join("tests/fixtures/extern_files").join(case), &dir);
    dir
}

fn cleanup(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

fn volt(dir: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_volt"));
    cmd.current_dir(dir)
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1");
    cmd
}

/// `volt test top_test.volt` (Verilator yoksa `None`).
fn volt_test(dir: &Path) -> Option<Output> {
    let verilator = tools::require(tools::Tool::Verilator)?;
    Some(
        volt(dir)
            .args(["test", "--no-waves", "top_test.volt"])
            .env("VOLT_VERILATOR", &verilator)
            .output()
            .expect("volt test"),
    )
}

/// `volt verify top.volt` (sby yoksa `None`).
fn volt_verify(dir: &Path) -> Option<Output> {
    let sby = tools::require(tools::Tool::Sby)?;
    Some(
        volt(dir)
            .args(["verify", "top.volt"])
            .env("VOLT_SBY", &sby)
            .output()
            .expect("volt verify"),
    )
}

fn text(out: &Output) -> String {
    format!(
        "{}\n--- stderr ---\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

// ═══ $readmem dosyası bulunamaz: test kalır (#568) ═══════════════════

/// #568: dosyalar `rom.sv`'nin yanında ama `@source`'ta değil. Önceden
/// Verilator `$readmem file not found` uyarısıyla belleği 0 bıraktı,
/// Volt uyarıyı göstermedi ve kaynağa göre yanlış olan onaylar geçti
/// ("1 passed", çıkış 0). Şimdi test kalır; rapor iki dosyayı ve
/// gövdedeki satırlarını (rom.sv:5 `$readmemh`, rom.sv:6 `$readmemb`)
/// söyler.
#[test]
fn issue_568_a_readmem_file_the_simulator_does_not_find_fails_the_test() {
    let dir = fixture("readmem_missing", "missing");
    let Some(out) = volt_test(&dir) else {
        return cleanup(&dir);
    };
    let t = text(&out);
    assert_eq(out.status.code(), Some(5), &t);
    assert!(t.contains("test address_0_reads_zero ... FAILED"), "{t}");
    assert!(t.contains("test result: FAILED. 0 passed; 1 failed"), "{t}");
    for (file, line) in [("rom.hex", 5), ("rom.mem", 6)] {
        assert!(
            t.contains(&format!(
                "  the simulator did not find '{file}', which the design reads with $readmem (extern Rom, rom.sv:{line})"
            )),
            "{t}"
        );
        assert!(
            t.contains(&format!(
                "    simulator: %Warning: {file}:0: $readmem file not found"
            )),
            "{t}"
        );
    }
    assert!(
        t.contains("  help: list the file in the @source of the extern"),
        "{t}"
    );
    cleanup(&dir);
}

fn assert_eq(got: Option<i32>, want: Option<i32>, t: &str) {
    assert!(got == want, "exit code {got:?}, expected {want:?}\n{t}");
}

// ═══ Veri dosyaları kendi adlarıyla ═════════════════════════════════

/// `@source`'taki `.hex` ve `.mem` derlenmez, kendi adlarıyla kopyalanır:
/// `$readmemh` ve `$readmemb` onları bulur, bellek dosyanın değerlerini
/// taşır. Önceden `.hex` kaynak sanılıyordu (`extern_rom.hex:1:1: syntax
/// error`, çıkış 3).
#[test]
fn a_data_file_in_source_loads_the_memory() {
    let dir = fixture("readmem_listed", "listed");
    let Some(out) = volt_test(&dir) else {
        return cleanup(&dir);
    };
    let t = text(&out);
    assert_eq(out.status.code(), Some(0), &t);
    assert!(t.contains("test result: ok. 1 passed; 0 failed"), "{t}");
    cleanup(&dir);
}

/// `rtl/rom.sv` `data/rom.hex` okur: dosyalar hepsini tutan dizinin
/// (`rtl/`) altındaki yerlerini korur.
#[test]
fn a_data_file_in_a_subfolder_is_found_by_its_path() {
    let dir = fixture("readmem_subdir", "subdir");
    let Some(out) = volt_test(&dir) else {
        return cleanup(&dir);
    };
    let t = text(&out);
    assert_eq(out.status.code(), Some(0), &t);
    assert!(t.contains("1 passed; 0 failed"), "{t}");
    cleanup(&dir);
}

/// Aynı adlı iki dosya (`a/rom.hex`, `b/rom.hex`) dizinleriyle yerleşir,
/// biri ötekini ezmez.
#[test]
fn two_data_files_with_one_name_keep_their_folders() {
    let dir = fixture("same_name", "same-name");
    let Some(out) = volt_test(&dir) else {
        return cleanup(&dir);
    };
    let t = text(&out);
    assert_eq(out.status.code(), Some(0), &t);
    assert!(t.contains("1 passed; 0 failed"), "{t}");
    cleanup(&dir);
}

/// Bir koşuda `@source`'ta olan, sonra çıkarılan veri dosyası benzetim
/// dizininde kalmaz: ikinci koşu onu bulamaz ve test kalır (eski kopyayla
/// geçmez).
#[test]
fn a_data_file_removed_from_source_is_not_read_from_an_earlier_run() {
    let dir = fixture("readmem_listed", "stale");
    let Some(first) = volt_test(&dir) else {
        return cleanup(&dir);
    };
    assert_eq(first.status.code(), Some(0), &text(&first));
    let top = dir.join("top.volt");
    let src = std::fs::read_to_string(&top).expect("top.volt");
    let changed = src.replace(
        "@source(\"rom.sv\", \"rom.hex\", \"rom.mem\")",
        "@source(\"rom.sv\", \"rom.mem\")",
    );
    assert_ne!(src, changed, "fikstür değişti");
    std::fs::write(&top, changed).expect("top.volt");
    let second = volt_test(&dir).expect("Verilator ilk koşuda vardı");
    let t = text(&second);
    assert_eq(second.status.code(), Some(5), &t);
    assert!(t.contains("$readmem file not found"), "{t}");
    assert!(t.contains("did not find 'rom.hex'"), "{t}");
    cleanup(&dir);
}

/// İki extern'in iki ayrı dosyası benzetimin tek çalışma dizininde aynı
/// yere (`rom.hex`) düşerdi: `run`, `test` ve `verify` E1012 ile durur
/// (çıkış 1), hiçbir kopya ötekini ezmez. `check` ve `build` dosyaları
/// kopyalamaz, bunu sormaz.
#[test]
fn two_files_placed_at_one_path_are_rejected_with_e1012() {
    let dir = fixture("same_path_conflict", "conflict");
    for args in [&["check", "top.volt"][..], &["build", "top.volt"][..]] {
        let out = volt(&dir).args(args).output().expect("volt");
        assert_eq(out.status.code(), Some(0), &text(&out));
    }
    let out = volt(&dir)
        .args(["test", "--no-waves", "top_test.volt"])
        .env("VOLT_VERILATOR", dir.join("no-such-verilator"))
        .output()
        .expect("volt test");
    let t = text(&out);
    assert_eq(out.status.code(), Some(1), &t);
    assert!(t.contains("error[E1012]"), "{t}");
    assert!(
        t.contains("'b/rom.hex' of extern module 'RomB' would be placed at 'rom.hex'"),
        "{t}"
    );
    let out = volt(&dir)
        .args(["verify", "top.volt"])
        .env("VOLT_SBY", dir.join("no-such-sby"))
        .output()
        .expect("volt verify");
    let t = text(&out);
    assert_eq(out.status.code(), Some(1), &t);
    assert!(t.contains("error[E1012]"), "{t}");
    cleanup(&dir);
}

/// Tanınmayan uzantı (`.vg`) önceki gibi derlenir: gövde orada.
#[test]
fn a_file_with_an_unknown_extension_is_compiled() {
    let dir = fixture("unknown_ext", "unknown");
    let Some(out) = volt_test(&dir) else {
        return cleanup(&dir);
    };
    let t = text(&out);
    assert_eq(out.status.code(), Some(0), &t);
    assert!(t.contains("1 passed; 0 failed"), "{t}");
    cleanup(&dir);
}

/// Tanınmayan uzantılı bir veri dosyası (`rom.init`) derlenir ve derleyici
/// durur (çıkış 3): dosyasız koşup geçmez (hataya kapalı).
#[test]
fn a_data_file_with_an_unknown_extension_stops_the_compiler() {
    let dir = fixture("unknown_data", "unknown-data");
    let Some(out) = volt_test(&dir) else {
        return cleanup(&dir);
    };
    let t = text(&out);
    assert_eq(out.status.code(), Some(3), &t);
    assert!(t.contains("rom.init"), "{t}");
    assert!(!t.contains("passed;"), "{t}");
    cleanup(&dir);
}

// ═══ Başlıklar ve include dizinleri (#569) ══════════════════════════

/// `rtl/masked.sv` yanındaki `mask.svh`'yi ve `rtl/include/offset.svh`'yi
/// include eder. Önceden `Cannot find include file` (çıkış 3).
#[test]
fn issue_569_headers_in_source_are_found_by_include_in_test() {
    let dir = fixture("include", "include-test");
    let Some(out) = volt_test(&dir) else {
        return cleanup(&dir);
    };
    let t = text(&out);
    assert_eq(out.status.code(), Some(0), &t);
    assert!(t.contains("1 passed; 0 failed"), "{t}");
    cleanup(&dir);
}

/// Aynı başlıklar `volt verify`'da: Yosys `read_verilog -I` ile bulur ve
/// kontrat kanıtlanır. Önceden `Can't open include file` (çıkış 3).
#[test]
fn issue_569_headers_in_source_are_found_by_include_in_verify() {
    let dir = fixture("include", "include-verify");
    let Some(out) = volt_verify(&dir) else {
        return cleanup(&dir);
    };
    assert_eq(out.status.code(), Some(0), &text(&out));
    cleanup(&dir);
}

// ═══ .vlt yalnız Verilator'a (#571) ═════════════════════════════════

/// `rtl/waivers.vlt` `@source`'ta kaynaktan SONRA yazılı; Verilator'a
/// kaynaklardan önce verilir ve uyarıyı kapatır.
#[test]
fn issue_571_a_vlt_file_waives_the_warning_in_test() {
    let dir = fixture("vlt", "vlt-test");
    let Some(out) = volt_test(&dir) else {
        return cleanup(&dir);
    };
    let t = text(&out);
    assert_eq(out.status.code(), Some(0), &t);
    assert!(t.contains("1 passed; 0 failed"), "{t}");
    cleanup(&dir);
}

/// `volt verify` `.vlt`'yi okumaz: kontrat kanıtlanır. Önceden Yosys onu
/// SV sanıyordu (`verilator_config`, araç hatası, çıkış 3).
#[test]
fn issue_571_volt_verify_does_not_read_a_vlt_file() {
    let dir = fixture("vlt", "vlt-verify");
    let Some(out) = volt_verify(&dir) else {
        return cleanup(&dir);
    };
    assert_eq(out.status.code(), Some(0), &text(&out));
    let sby = std::fs::read_to_string(dir.join("build/formal/top.sby")).expect("top.sby");
    assert!(!sby.contains(".vlt"), "{sby}");
    let copied: Vec<_> = std::fs::read_dir(dir.join("build/formal"))
        .expect("build/formal")
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .filter(|n| n.ends_with(".vlt"))
        .collect();
    assert!(copied.is_empty(), "{copied:?}");
    cleanup(&dir);
}

// ═══ volt verify veri dosyasını bulur ═══════════════════════════════

/// `$readmemh`/`$readmemb` gövdesi formal'de de dosyalarını bulur ve
/// kontratlar (dosyanın değerleri) kanıtlanır. Önceden Yosys `Can not open
/// file rom.hex` (araç hatası, çıkış 3).
#[test]
fn volt_verify_reads_the_data_files_of_source() {
    let dir = fixture("readmem_listed", "verify-listed");
    let Some(out) = volt_verify(&dir) else {
        return cleanup(&dir);
    };
    assert_eq(out.status.code(), Some(0), &text(&out));
    cleanup(&dir);
}

/// Alt dizindeki veri dosyası formal'de de yolundan bulunur.
#[test]
fn volt_verify_reads_a_data_file_in_a_subfolder() {
    let dir = fixture("readmem_subdir", "verify-subdir");
    let Some(out) = volt_verify(&dir) else {
        return cleanup(&dir);
    };
    assert_eq(out.status.code(), Some(0), &text(&out));
    cleanup(&dir);
}

/// Dosyası `@source`'ta olmayan gövde formal'de hataya kapalı kalır
/// (araç hatası, çıkış 3; Yosys'in satırını göstermek ayrı iş).
#[test]
fn volt_verify_fails_closed_without_the_data_file() {
    let dir = fixture("readmem_missing", "verify-missing");
    let src = std::fs::read_to_string(dir.join("top.volt")).expect("top.volt");
    // Doğrulanacak bir kontrat olsun (yoksa E5006).
    let with_contract = src.replace(
        "    bin_data = r.bin_data\n}",
        "    bin_data = r.bin_data\n\n    invariant: addr != 0 || hex_data == 0x11\n}",
    );
    assert_ne!(src, with_contract, "fikstür değişti");
    std::fs::write(dir.join("top.volt"), with_contract).expect("top.volt");
    let Some(out) = volt_verify(&dir) else {
        return cleanup(&dir);
    };
    assert_eq(out.status.code(), Some(3), &text(&out));
    cleanup(&dir);
}
