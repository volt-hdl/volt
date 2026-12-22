//! `@mmio` modüllerinin birim düzeyi kuralları (ADR-0044 §1-3, ADR-0191):
//!
//! - AXI4-Lite bundle'ları birim başına bir kez vardır: birimde aynı adla
//!   tanımlı bir bundle yoksa ilk `@mmio` modülü için üretilir, sonraki
//!   modüller onu kullanır (#220); birimdeki tanım üretilen bundle'ın
//!   kendisiyse (`struct port`, aynı alanlar, yönler ve tipler) üretilen
//!   modül onu kullanır, değilse kullanıcının tanımında tek bir E1003
//!   çıkar, üretilen kodda tanı çıkmaz (#244).
//! - `@mmio` ve `@reg` argümanları ve bu iki nitelik bir kez yazılır;
//!   ikinci yazım E1003'tür (ADR-0140'ın kuralı). `base` 4 bayta hizalıdır;
//!   hizasız taban E0015'tir (ADR-0044 §1'in offset kuralı).
//!
//! Beklenen tanılar elle, ADR'lerden; derleyicinin çıktısından değil. Bus
//! davranışı Verilator'da `volt test` ile ölçülür; Verilator yoksa
//! simülasyon testi atlanır, `VOLT_REQUIRE_TOOLS=verilator` ile düşer
//! (ADR-0079 §3).

mod tools;

use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-mmio-unit-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    dir
}

/// Bir tanı: kod, birincil etiketin dosyası, satırı ve sütunu.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Diag {
    code: String,
    file: String,
    line: u64,
    col: u64,
    message: String,
}

/// Dosyalar aynı dizine yazılır, `volt check --format json` ilkini
/// denetler (ötekiler `use` ile yüklenir); tanılar çıktı sırasıyla.
fn check_unit(tag: &str, files: &[(&str, &str)]) -> Vec<Diag> {
    let dir = temp_dir(tag);
    for (name, src) in files {
        std::fs::write(dir.join(name), src).expect("yaz");
    }
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .args(["--lang", "en", "check", "--format", "json", files[0].0])
        .current_dir(&dir)
        .output()
        .expect("volt çalışmalı");
    let _ = std::fs::remove_dir_all(&dir);
    let env: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("JSON değil ({e}): {}", String::from_utf8_lossy(&out.stderr)));
    env["diagnostics"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|d| {
            let primary = d["spans"]
                .as_array()
                .and_then(|s| s.iter().find(|s| s["primary"] == true))
                .cloned()
                .unwrap_or(Value::Null);
            Diag {
                code: d["code"].as_str().unwrap_or_default().to_string(),
                file: primary["file"].as_str().unwrap_or_default().to_string(),
                line: primary["start"]["line"].as_u64().unwrap_or_default(),
                col: primary["start"]["col"].as_u64().unwrap_or_default(),
                message: d["message"].as_str().unwrap_or_default().to_string(),
            }
        })
        .collect()
}

fn check(tag: &str, src: &str) -> Vec<Diag> {
    check_unit(tag, &[("case.volt", src)])
}

/// (kod, dosya, satır) üçlüleri.
fn where_(diags: &[Diag]) -> Vec<(String, String, u64)> {
    diags
        .iter()
        .map(|d| (d.code.clone(), d.file.clone(), d.line))
        .collect()
}

/// `marker` içeren ilk satırın numarası (1'den).
fn line_with(src: &str, marker: &str) -> u64 {
    src.lines()
        .position(|l| l.contains(marker))
        .map(|i| i as u64 + 1)
        .unwrap_or_else(|| panic!("işaret yok: {marker}"))
}

/// `marker`ın `nth` (0'dan) geçtiği yerin sütunu (1'den), kendi satırında.
fn col_of(src: &str, marker: &str, nth: usize) -> u64 {
    let at = src
        .match_indices(marker)
        .nth(nth)
        .unwrap_or_else(|| panic!("işaret yok: {marker} #{nth}"))
        .0;
    let line_start = src[..at].rfind('\n').map_or(0, |i| i + 1);
    (src[line_start..at].chars().count() + 1) as u64
}

/// Yazılabilir tek register'lı bir `@mmio` modülü.
fn regs_module(name: &str, base: &str, out: &str) -> String {
    format!(
        "@mmio(base = {base}, bus = AXI4Lite)
pub module {name} {{
    in  clk : clock
    out {out} : bool
    @reg(offset = 0x00, access = ReadWrite)
    control : {{
        enable : bool,
        @reserved : bits<31>,
    }}
    {out} = regs.control.enable
}}
"
    )
}

/// Üretilen bundle'ın kendisi (ADR-0044 §3: `examples/axi4lite_slave.volt`
/// ile aynı tanım).
const WRITE_ADDR: &str = "pub struct port AxiWriteAddr {
    out addr  : u32
    out prot  : u3
    out valid : bool
    in  ready : bool
}
";

// ═══ Bundle'lar birim başına bir kez (#220) ════════════════════════════

/// İki `@mmio` modülü bir dosyada: bundle'lar ilk modül için üretilir,
/// ikincisi onları kullanır. İki modül de yazılabilir register taşır, bu
/// yüzden `w.data`/`w.strb` okunur: tanı yoktur. Hata: ikinci modül
/// bundle'ları bulamıyor, 42 E1001 alıyordu.
#[test]
fn two_mmio_modules_in_one_file_compile() {
    let src = format!(
        "{}\n{}",
        regs_module("A", "0x4000_0000", "a_en"),
        regs_module("B", "0x4000_1000", "b_en")
    );
    let got = check("two-one-file", &src);
    assert_eq!(got, vec![], "{got:#?}");
}

/// Üç `@mmio` modülü: üçüncüsü de birinci için üretilen bundle'ları görür.
#[test]
fn three_mmio_modules_in_one_file_compile() {
    let src = format!(
        "{}\n{}\n{}",
        regs_module("A", "0x4000_0000", "a_en"),
        regs_module("B", "0x4000_1000", "b_en"),
        regs_module("C", "0x4000_2000", "c_en")
    );
    let got = check("three-one-file", &src);
    assert_eq!(got, vec![], "{got:#?}");
}

/// İkinci `@mmio` modülü başka bir dosyada (`use` ile yüklenir): bundle'lar
/// birimdedir, dosyada değil.
#[test]
fn two_mmio_modules_in_two_files_compile() {
    let main = format!(
        "use other::B;\n\n{}",
        regs_module("A", "0x4000_0000", "a_en")
    );
    let other = regs_module("B", "0x4000_1000", "b_en");
    let got = check_unit("two-files", &[("main.volt", &main), ("other.volt", &other)]);
    assert_eq!(got, vec![], "{got:#?}");
}

// ═══ Birimde aynı adlı tanım (#244) ════════════════════════════════════

/// Birimdeki tanım üretilen bundle'ın kendisiyse üretilen modül onu
/// kullanır (ADR-0044 §3, "birimde tanımlı değillerse ... üretilir"):
/// tanı yoktur. Hata: üretilen modül tanımı göremiyor, 8 E1001 alıyordu.
#[test]
fn a_declared_bundle_that_matches_is_used() {
    let src = format!("{WRITE_ADDR}\n{}", regs_module("G", "0x0", "en"));
    let got = check("declared-same", &src);
    assert_eq!(got, vec![], "{got:#?}");
}

/// Alanların sırası bundle'ı değiştirmez: düzleştirme alanları adlarıyla
/// açar (ADR-0039), aynı alanlar başka sırayla da aynı bundle'dır.
#[test]
fn a_declared_bundle_with_its_fields_in_another_order_is_used() {
    let decl = "pub struct port AxiReadData {
    out ready : bool
    in  valid : bool
    in  resp  : u2
    in  data  : u32
}
";
    let src = format!("{decl}\n{}", regs_module("G", "0x0", "en"));
    let got = check("declared-order", &src);
    assert_eq!(got, vec![], "{got:#?}");
}

/// Bundle başka bir dosyada tanımlı ve `use` ile getirilmiş: birimdedir,
/// üretilen modül onu kullanır.
#[test]
fn a_matching_bundle_in_another_file_is_used() {
    let main = format!(
        "use axi::AxiWriteAddr;\n\n{}",
        regs_module("G", "0x0", "en")
    );
    let got = check_unit(
        "declared-other-file",
        &[("main.volt", &main), ("axi.volt", WRITE_ADDR)],
    );
    assert_eq!(got, vec![], "{got:#?}");
}

/// Birimdeki tanım iki `@mmio` modülünün ikisine de yeter.
#[test]
fn a_matching_bundle_serves_two_mmio_modules() {
    let src = format!(
        "{WRITE_ADDR}\n{}\n{}",
        regs_module("A", "0x4000_0000", "a_en"),
        regs_module("B", "0x4000_1000", "b_en")
    );
    let got = check("declared-two", &src);
    assert_eq!(got, vec![], "{got:#?}");
}

/// Aynı adlı tanım üretilen bundle değilse üretilen modül onu kullanamaz:
/// tek bir E1003, birincil etiketi kullanıcının tanımında (case.volt'un
/// ilk satırı); üretilen kaynakta (`<mmio:G>`) tanı yoktur. Her satır bir
/// öğe türü: enum, modül, takma ad, sıradan struct, alanı farklı `struct
/// port`, yönü farklı alan, tipi farklı alan, fazla alan, eksik alan,
/// domain'li alan, generic `struct port`, sabit, fonksiyon, extern, domain.
/// Hata: bugün ilk beşi üretilen kodda 8 E1001 alıyor, sabit ve
/// fonksiyon üretilen bundle'da E1003 alıyordu.
#[test]
fn a_declaration_that_is_not_the_bundle_is_one_e1003_at_the_declaration() {
    let cases: &[(&str, &str)] = &[
        ("enum", "enum AxiWriteAddr { A, B }\n"),
        (
            "module",
            "module AxiWriteAddr {\n    in  a : bool\n    out b : bool\n    b = a\n}\n",
        ),
        (
            "alias",
            "pub struct port MyAw {\n    out addr  : u32\n    out prot  : u3\n    out valid : bool\n    in  ready : bool\n}\ntype AxiWriteAddr = MyAw\n",
        ),
        (
            "plain-struct",
            "struct AxiWriteAddr { addr : u32, prot : u3, valid : bool, ready : bool }\n",
        ),
        (
            "field-name",
            "pub struct port AxiWriteAddr {\n    out adr   : u32\n    out prot  : u3\n    out valid : bool\n    in  ready : bool\n}\n",
        ),
        (
            "field-direction",
            "pub struct port AxiWriteAddr {\n    out addr  : u32\n    out prot  : u3\n    out valid : bool\n    out ready : bool\n}\n",
        ),
        (
            "field-type",
            "pub struct port AxiWriteAddr {\n    out addr  : u16\n    out prot  : u3\n    out valid : bool\n    in  ready : bool\n}\n",
        ),
        (
            "extra-field",
            "pub struct port AxiWriteAddr {\n    out addr  : u32\n    out prot  : u3\n    out valid : bool\n    in  ready : bool\n    out user  : u4\n}\n",
        ),
        (
            "missing-field",
            "pub struct port AxiWriteAddr {\n    out addr  : u32\n    out valid : bool\n    in  ready : bool\n}\n",
        ),
        (
            "field-domain",
            "domain Bus { clock = posedge }\npub struct port AxiWriteAddr {\n    out addr  : u32 @Bus\n    out prot  : u3\n    out valid : bool\n    in  ready : bool\n}\n",
        ),
        (
            "generic",
            "pub struct port AxiWriteAddr<const W : u32> {\n    out addr  : uint<W>\n    out prot  : u3\n    out valid : bool\n    in  ready : bool\n}\n",
        ),
        ("const", "const AxiWriteAddr : u32 = 5\n"),
        ("fn", "fn AxiWriteAddr(a : u8) -> u8 { a }\n"),
        ("extern", "extern module AxiWriteAddr { in a : bool }\n"),
        ("domain", "domain AxiWriteAddr { clock = posedge }\n"),
    ];
    for (tag, decl) in cases {
        let src = format!("{decl}\n{}", regs_module("G", "0x0", "en"));
        let got = check(&format!("not-bundle-{tag}"), &src);
        let errors: Vec<_> = got
            .iter()
            .filter(|d| d.code.starts_with('E'))
            .cloned()
            .collect();
        let decl_line = line_with(&src, "AxiWriteAddr");
        let mut expected = vec![("E1003".to_string(), "case.volt".to_string(), decl_line)];
        if *tag == "generic" {
            // Generic `struct port` kendisi henüz desteklenmiyor (E0003,
            // ADR-0069); bundle kuralından bağımsız.
            expected.push(("E0003".to_string(), "case.volt".to_string(), decl_line));
        }
        assert_eq!(where_(&errors), expected, "{tag}: {got:#?}");
        assert!(
            errors[0].message.contains("AxiWriteAddr"),
            "{tag}: {got:#?}"
        );
        assert!(
            got.iter().all(|d| !d.file.starts_with("<mmio:")),
            "{tag}: üretilen kaynakta tanı: {got:#?}"
        );
    }
}

/// Uyumsuz tanım iki `@mmio` modülüne de engeldir, ama tanısı birdir:
/// kullanıcının tek tanımı tek hatadır.
#[test]
fn a_declaration_that_is_not_the_bundle_is_reported_once_for_two_modules() {
    let src = format!(
        "enum AxiWriteAddr {{ A, B }}\n\n{}\n{}",
        regs_module("A", "0x4000_0000", "a_en"),
        regs_module("B", "0x4000_1000", "b_en")
    );
    let got = check("not-bundle-two", &src);
    assert_eq!(
        where_(&got),
        vec![("E1003".to_string(), "case.volt".to_string(), 1)],
        "{got:#?}"
    );
}

/// İki ad iki tanımdır: her biri kendi E1003'ünü alır, kendi satırında.
#[test]
fn two_declarations_that_are_not_bundles_are_two_e1003() {
    let src = format!(
        "enum AxiWriteAddr {{ A, B }}\nenum AxiReadData {{ C, D }}\n\n{}",
        regs_module("G", "0x0", "en")
    );
    let got = check("not-bundle-two-names", &src);
    let mut at = where_(&got);
    at.sort();
    assert_eq!(
        at,
        vec![
            ("E1003".to_string(), "case.volt".to_string(), 1),
            ("E1003".to_string(), "case.volt".to_string(), 2),
        ],
        "{got:#?}"
    );
}

/// Birimde `@mmio` modülü yoksa bundle adları serbesttir: aynı adlı enum
/// tanısız derlenir.
#[test]
fn a_bundle_name_is_free_without_an_mmio_module() {
    let src = "enum AxiWriteAddr { A, B }

module M {
    in  a : bool
    out y : bool
    y = a
}
";
    let got = check("no-mmio", src);
    assert_eq!(got, vec![], "{got:#?}");
}

// ═══ Argümanlar ve nitelikler bir kez (ADR-0140'ın kuralı) ═════════════

/// Bir argüman iki kez yazılırsa ikinci yazım E1003'tür, değeri ne olursa
/// olsun (aynı değer de); birincil etiket ikinci yazımda. Hata: `base`'in
/// son değeri sessizce alınıyordu (`#define R_BASE 0x50000003U`).
#[test]
fn an_mmio_argument_written_twice_is_e1003_at_the_second() {
    for (tag, header, arg) in [
        (
            "base",
            "@mmio(base = 0x4000_0000, bus = AXI4Lite, base = 0x5000_0000)",
            "base",
        ),
        (
            "same-base",
            "@mmio(base = 0x4000_0000, base = 0x4000_0000, bus = AXI4Lite)",
            "base",
        ),
        (
            "bus",
            "@mmio(bus = AXI4Lite, base = 0x4000_0000, bus = AXI4Lite)",
            "bus",
        ),
    ] {
        let src =
            regs_module("R", "0x0", "en").replacen("@mmio(base = 0x0, bus = AXI4Lite)", header, 1);
        let got = check(&format!("mmio-twice-{tag}"), &src);
        assert_eq!(
            got.iter()
                .map(|d| (d.code.clone(), d.line, d.col))
                .collect::<Vec<_>>(),
            vec![("E1003".to_string(), 1, col_of(&src, arg, 1))],
            "{tag}: {got:#?}"
        );
        assert!(
            got[0].message.contains(&format!("'{arg}'")),
            "{tag}: {got:#?}"
        );
    }
}

/// `@reg`'in `offset` ve `access` argümanları da bir kez yazılır. Hata:
/// son değer sessizce alınıyordu (register 0x04'te, ReadOnly).
#[test]
fn a_reg_argument_written_twice_is_e1003_at_the_second() {
    for (tag, reg, arg) in [
        (
            "offset",
            "@reg(offset = 0x00, access = ReadWrite, offset = 0x04)",
            "offset",
        ),
        (
            "access",
            "@reg(offset = 0x00, access = ReadWrite, access = ReadOnly)",
            "access",
        ),
    ] {
        let src = regs_module("R", "0x0", "en").replacen(
            "@reg(offset = 0x00, access = ReadWrite)",
            reg,
            1,
        );
        let got = check(&format!("reg-twice-{tag}"), &src);
        assert_eq!(
            got.iter()
                .map(|d| (d.code.clone(), d.line, d.col))
                .collect::<Vec<_>>(),
            vec![(
                "E1003".to_string(),
                line_with(&src, "@reg("),
                col_of(&src, arg, 1)
            )],
            "{tag}: {got:#?}"
        );
        assert!(
            got[0].message.contains(&format!("'{arg}'")),
            "{tag}: {got:#?}"
        );
    }
}

/// İki `@mmio` niteliği ya da bir register'da iki `@reg` niteliği: ikinci
/// nitelik E1003'tür. Hata: ilk nitelik sessizce alınıyor, ikincisi yok
/// sayılıyordu.
#[test]
fn an_mmio_or_reg_attribute_written_twice_is_e1003_at_the_second() {
    let base = regs_module("R", "0x0", "en");
    let two_mmio = base.replacen(
        "@mmio(base = 0x0, bus = AXI4Lite)\n",
        "@mmio(base = 0x0, bus = AXI4Lite)\n@mmio(base = 0x4000_0000, bus = AXI4Lite)\n",
        1,
    );
    let got = check("two-mmio-attrs", &two_mmio);
    assert_eq!(
        got.iter()
            .map(|d| (d.code.clone(), d.line, d.col))
            .collect::<Vec<_>>(),
        vec![("E1003".to_string(), 2, 1)],
        "{got:#?}"
    );
    let two_reg = base.replacen(
        "    @reg(offset = 0x00, access = ReadWrite)\n",
        "    @reg(offset = 0x00, access = ReadWrite)\n    @reg(offset = 0x04, access = ReadOnly)\n",
        1,
    );
    let got = check("two-reg-attrs", &two_reg);
    assert_eq!(
        got.iter()
            .map(|d| (d.code.clone(), d.line, d.col))
            .collect::<Vec<_>>(),
        vec![("E1003".to_string(), line_with(&two_reg, "offset = 0x04"), 5)],
        "{got:#?}"
    );
}

/// `volatile` bayrağının iki yazımı aynı şeyi söyler: kural yalnız değer
/// taşıyan argümanlar ve nitelikler içindir, tanı yoktur.
#[test]
fn the_volatile_flag_written_twice_is_accepted() {
    let src = "@mmio(base = 0x0, bus = AXI4Lite)
module T {
    in  clk  : clock
    in  tick : bool
    out cnt  : u16
    @reg(offset = 0x00, access = ReadOnly, volatile, volatile)
    status : {
        count : u16,
        @reserved : bits<16>,
    }
    on clk {
        if tick {
            regs.status.count <= regs.status.count + 1
        }
    }
    cnt = regs.status.count
}
";
    let got = check("volatile-twice", src);
    // Yazılabilir register yok: `w.data` ve `w.strb` okunmaz (ADR-0044 §2).
    assert!(got.iter().all(|d| d.code == "W1001"), "{got:#?}");
}

// ═══ Hizalı taban (ADR-0044 §1) ════════════════════════════════════════

/// Register'lar `base + offset`'teki 32 bitlik sözcüklerdir: `base` 4'ün
/// katı olmalıdır. Hizasız taban E0015'tir, `@mmio`'nun satırında,
/// `base`'in değerinde. Hata: kabul ediliyordu ve hiçbir hizalı 32 bitlik
/// erişim register'lara ulaşmıyordu.
#[test]
fn an_unaligned_base_is_e0015() {
    for base in ["0x4000_0002", "0x4000_0001", "0x3", "0xFFFF_FFFF"] {
        let src = regs_module("R", base, "en");
        let got = check(&format!("unaligned-{base}"), &src);
        assert_eq!(
            got.iter()
                .map(|d| (d.code.clone(), d.line, d.col))
                .collect::<Vec<_>>(),
            vec![("E0015".to_string(), 1, col_of(&src, base, 0))],
            "{base}: {got:#?}"
        );
    }
}

/// 4'ün katı olan taban kabul edilir; en büyük hizalı taban da.
#[test]
fn an_aligned_base_is_accepted() {
    for base in ["0x4000_0004", "0xFFFF_FFFC", "0x0"] {
        let got = check(&format!("aligned-{base}"), &regs_module("R", base, "en"));
        assert_eq!(got, vec![], "{base}: {got:#?}");
    }
}

// ═══ Davranış: iki modülün bus'ı (Verilator) ═══════════════════════════

/// İki `@mmio` modülü bir dosyada, Verilator'da: her modül kendi tabanında
/// yazılır ve okunur; ötekinin adresi kendi haritasında değildir, SLVERR
/// (`b_resp == 2`) alır (ADR-0044 §4, §5). Beklenen değerler elle:
/// `aw_valid` ve `w_valid` birlikte yüksekken bir kenar yazmayı yapar ve
/// cevabı (`b_valid`) kurar; `ar_valid` yüksekken bir kenar okuma
/// sözcüğünü `r_data`'ya koyar (`templates/mmio` ile aynı zamanlama).
#[test]
fn two_mmio_modules_answer_on_their_own_base_in_simulation() {
    let Some(_verilator) = tools::require(tools::Tool::Verilator) else {
        return;
    };
    let src = format!(
        "{}\n{}\n{}",
        regs_module("A", "0x4000_0000", "a_en"),
        regs_module("B", "0x4000_1000", "b_en"),
        r#"test "a write to the base of B is outside the map of A" {
    let dut = A { };
    dut.b_ready = true;
    dut.w_strb = 0xF;
    dut.w_data = 1;
    dut.aw_addr = 0x4000_1000;       // B's register, not in A's map
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);
    dut.aw_valid = false;
    dut.w_valid = false;
    assert_eq(dut.b_valid, true);
    assert_eq(dut.b_resp, 2);        // SLVERR: no register of A there
    assert_eq(dut.a_en, false);      // A's register is not written
}

test "B takes the write at its own base and reads it back" {
    let dut = B { };
    dut.b_ready = true;
    dut.r_ready = true;
    dut.w_strb = 0xF;
    dut.w_data = 1;
    dut.aw_addr = 0x4000_1000;
    dut.aw_valid = true;
    dut.w_valid = true;
    step(1);
    dut.aw_valid = false;
    dut.w_valid = false;
    assert_eq(dut.b_valid, true);
    assert_eq(dut.b_resp, 0);        // OKAY
    assert_eq(dut.b_en, true);       // enable is bit 0 of the word
    dut.ar_addr = 0x4000_1000;
    dut.ar_valid = true;
    step(1);
    dut.ar_valid = false;
    assert_eq(dut.r_valid, true);
    assert_eq(dut.r_resp, 0);
    assert_eq(dut.r_data, 1);
}
"#
    );
    let dir = temp_dir("sim-two");
    std::fs::write(dir.join("case.volt"), &src).expect("yaz");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_TOOL_BACKEND", "local")
        .env("NO_COLOR", "1")
        .current_dir(&dir)
        .args(["--lang", "en", "test", "case.volt", "--target-dir", "build"])
        .output()
        .expect("volt test");
    let _ = std::fs::remove_dir_all(&dir);
    let text = format!(
        "{}\n--- stderr\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    // CI günlüğünde testin Verilator'da koştuğu görünsün (atlanan test de
    // "ok" yazar).
    eprintln!("--- volt test (mmio_unit_tests::two_mmio_modules_answer_on_their_own_base_in_simulation)\n{text}");
    assert!(out.status.success(), "{text}");
    assert!(text.contains("2 passed; 0 failed"), "{text}");
}

// ═══ Register adresi 32 bite sığar (#759) ══════════════════════════════

/// Register `base + offset`'te durur ve bu 32 bitlik bir adrestir (ADR-0044
/// §1, §6): sığmayan ya da 4'ün katı olmayan offset `@reg`'in satırında tek
/// E0015'tir. Hata: toplam 64 bitte taşınca sarıyordu; register tabanın
/// altına (ilk satır: 0x3FFF_FFFC) ya da başka bir modülün adresine
/// tanısız yerleşiyordu (hata ayıklama derlemesi panikliyordu).
#[test]
fn an_offset_that_leaves_the_32_bit_address_space_is_e0015() {
    for (base, offset) in [
        ("0x4000_0000", "0xFFFF_FFFF_FFFF_FFFC"), // 2^64'ü aşar, sarar: 0x3FFF_FFFC
        ("0x4000_0000", "0xFFFF_FFFF_C000_0000"), // tam 2^64, sarar: 0
        ("0x4", "0xFFFF_FFFF_FFFF_FFFC"),         // tam 2^64, sarar: 0
        ("0x0", "0xFFFF_FFFF_FFFF_FFFC"),         // taşmaz, 32 bite sığmaz
        ("0x4000_0000", "0xC000_0000"),           // 2^32: 32 bite bir sözcük fazla
        ("0x4000_0000", "0x02"),                  // sığar, 4'ün katı değil
    ] {
        let src =
            regs_module("R", base, "en").replace("offset = 0x00", &format!("offset = {offset}"));
        let got = check(&format!("range-{base}-{offset}"), &src);
        assert_eq!(
            where_(&got),
            vec![(
                "E0015".to_string(),
                "case.volt".to_string(),
                line_with(&src, "@reg(")
            )],
            "{base} + {offset}: {got:#?}"
        );
    }
}

/// Son hizalı 32 bitlik sözcük (0xFFFF_FFFC) geçerli bir adrestir; tabandan
/// ya da offset'ten gelir.
#[test]
fn the_last_aligned_32_bit_word_is_accepted() {
    for (base, offset) in [
        ("0xFFFF_FFFC", "0x00"),
        ("0x4000_0000", "0xBFFF_FFFC"),
        ("0x0", "0xFFFF_FFFC"),
    ] {
        let src =
            regs_module("R", base, "en").replace("offset = 0x00", &format!("offset = {offset}"));
        let got = check(&format!("last-{base}-{offset}"), &src);
        assert_eq!(got, vec![], "{base} + {offset}: {got:#?}");
    }
}

// ═══ tests/ui fikstürleri ══════════════════════════════════════════════

/// `tests/ui/fail/7320`–`7324`: her dosya ilk satırındaki kodu, `//~^
/// ERROR` işaretinin bir üstündeki satırda ve tek tanı olarak verir;
/// ileti işaretteki metni taşır. `759` ve `7591` de (#759).
#[test]
fn ui_fail_7320_to_7324_report_their_code_on_the_marked_line() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/ui/fail");
    for name in [
        "7320_mmio_base_written_twice.volt",
        "7321_mmio_reg_offset_written_twice.volt",
        "7322_mmio_reg_attribute_twice.volt",
        "7323_mmio_unaligned_base.volt",
        "7324_mmio_bundle_name_taken.volt",
        "759_mmio_offset_wraps_below_base.volt",
        "7591_mmio_offset_wraps_into_another_module.volt",
    ] {
        let src = std::fs::read_to_string(root.join(name)).expect("fikstür");
        let code = src
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("//~ "))
            .unwrap_or_else(|| panic!("{name}: ilk satır //~ KOD değil"))
            .trim()
            .to_string();
        let marker = line_with(&src, "//~^ ERROR");
        let text = src.lines().nth(marker as usize - 1).unwrap();
        let text = text.split_once("//~^ ERROR ").unwrap().1.trim();
        let got = check(&format!("ui-{}", &name[..4]), &src);
        assert_eq!(
            where_(&got),
            vec![(code, "case.volt".to_string(), marker - 1)],
            "{name}: {got:#?}"
        );
        assert!(got[0].message.contains(text), "{name}: {got:#?}");
    }
}

/// `tests/ui/pass/7320` ve `7321` tanısız derlenir.
#[test]
fn ui_pass_7320_and_7321_compile_without_a_diagnostic() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/ui/pass");
    for name in [
        "7320_mmio_two_modules_one_unit.volt",
        "7321_mmio_declared_bundle.volt",
    ] {
        let src = std::fs::read_to_string(root.join(name)).expect("fikstür");
        let got = check(&format!("ui-pass-{}", &name[..4]), &src);
        assert_eq!(got, vec![], "{name}: {got:#?}");
    }
}

/// Bundle çakışmasının yardımı bundle'ı alanlarıyla söyler: yazılan
/// bildirim, kullanıcının öğesinin yerine konunca birim tanısız derlenir
/// (ADR-0191 §1, ADR-0099'un "uygulanan öneri tanıyı kaldırır" kuralı
/// metin yardımına da). Beş bundle'ın her biri için.
#[test]
fn the_bundle_clash_help_declares_a_bundle_that_compiles() {
    for name in [
        "AxiWriteAddr",
        "AxiWriteData",
        "AxiWriteResp",
        "AxiReadAddr",
        "AxiReadData",
    ] {
        let module = regs_module("G", "0x4000_0000", "en");
        let src = format!("enum {name} {{ A, B }}\n\n{module}");
        let dir = temp_dir(&format!("help-{name}"));
        std::fs::write(dir.join("case.volt"), &src).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_volt"))
            .args(["--lang", "en", "check", "--format", "json", "case.volt"])
            .current_dir(&dir)
            .output()
            .expect("volt çalışmalı");
        let _ = std::fs::remove_dir_all(&dir);
        let env: Value = serde_json::from_slice(&out.stdout).expect("JSON");
        let diags = env["diagnostics"].as_array().expect("tanılar");
        assert_eq!(diags.len(), 1, "{name}: {diags:#?}");
        let help = diags[0]["help"].as_str().expect("yardım");
        let (_, decl) = help
            .split_once("declare it as the bundle: ")
            .unwrap_or_else(|| panic!("{name}: {help}"));
        let (head, fields) = decl
            .split_once(" with the fields ")
            .unwrap_or_else(|| panic!("{name}: {help}"));
        assert_eq!(head, format!("pub struct port {name}"), "{help}");
        let body: String = fields.split(", ").map(|f| format!("    {f}\n")).collect();
        let fixed = format!("{head} {{\n{body}}}\n\n{module}");
        let got = check(&format!("help-fixed-{name}"), &fixed);
        assert_eq!(got, vec![], "{name}: {fixed}");
    }
}
