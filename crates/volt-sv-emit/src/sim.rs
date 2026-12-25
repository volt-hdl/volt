//! Verilator C++ testbench üretimi (ADR-0033).
//!
//! İki üreteç var: `run_testbench_cpp` (`volt run` — duman koşusu,
//! çevrim tablosu) ve `test_testbench_cpp` (`volt test` — test bloğu
//! betiğini yürütür, makine-okur `VOLT-*` satırları basar; sürücü bu
//! satırları cargo biçimli rapora çevirir). Üretilen kod İngilizcedir
//! (ADR-0026).

use volt_ast::{ItemKind, ModuleDecl, PortDir, ResetPolarity, SourceFile, TestBinOp};

use crate::sim_contract::{CONTRACT_INCLUDES, CONTRACT_PRELUDE};
use crate::sim_script::{
    cpp_string, printf_literal, uses_load, uses_port_check, uses_script_runtime, ScriptEmitter,
    LOAD_PRELUDE, PORT_PRELUDE, SCRIPT_PRELUDE,
};
use crate::sim_trace::{model_lines, Trace, TRACE_PRELUDE};
use crate::sim_width::{drive, may_be_wide, show_width, WIDE_PRELUDE};

/// Portun Verilator C++ modelindeki adı (ADR-0078): Verilator C++
/// sözcüğüyle çakışan üst modül portunu `__SYM__<ad>` diye adlandırır.
pub(crate) fn cpp_port(name: &str) -> std::borrow::Cow<'_, str> {
    volt_ast::reserved::verilator_symbol(name)
}

/// Testbench'in bilmesi gereken port özeti.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimPort {
    pub name: String,
    pub is_input: bool,
    pub is_clock: bool,
    /// Reset'i üreteç sürer (ADR-0065); veri gibi sıfırlanmaz/sürülmez.
    pub reset: Option<SimReset>,
    /// Bit genişliği; derleme zamanında çözülemezse `None`. 64'ten genişse
    /// (ya da bilinmiyorsa) `volt run` testbench'i portu `VlWide`
    /// yardımcılarıyla sürer ve basar (ADR-0095 §5).
    pub bits: Option<u32>,
}

/// Üretecin sürdüğü reset girişi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimReset {
    /// Ham reset portu (`in r : reset(...)`): etkinleşme polaritesiyle.
    Raw(ResetPolarity),
    /// Otomatik `rst`/`rst_n` portu: ham portu olmayan reset'li alanların
    /// ortak portu (üretilen SV'de olduğu gibi, `reset_port_set`).
    Auto(ResetPolarity),
}

impl SimReset {
    fn polarity(self) -> ResetPolarity {
        match self {
            SimReset::Raw(p) | SimReset::Auto(p) => p,
        }
    }
}

/// Modülün portlarını testbench özetine indirger. Reset girişleri
/// üretilen SV'deki gibidir: ham reset portları (ADR-0065)
/// `SimReset::Raw`, otomatik `rst`/`rst_n` portları — emitter'ın
/// `reset_port_set`'i — `SimReset::Auto`; üreteç yalnız bunları adıyla
/// sürer. Saat portu olmayan ya da `reset = none` alanlı modülün reset
/// portu yoktur (ADR-0098: önceden körü körüne `dut->rst` yazılıyordu).
pub fn collect_sim_ports(src: &SourceFile, module: &ModuleDecl) -> Vec<SimPort> {
    let mut ports: Vec<SimPort> = module
        .ports
        .iter()
        .map(|p| SimPort {
            name: p.name.text.clone(),
            is_input: p.direction == PortDir::In,
            is_clock: crate::clock_port_dir(src, p).is_some(),
            reset: None,
            // Port genişliği tip denetimiyle aynı kuraldan (#419).
            bits: volt_ast::bit_width::type_ref_bits(src, p.ty),
        })
        .collect();
    let clocks = crate::clock_ports_of(src, &crate::collect_domains(src), module);
    for (port, sim) in module.ports.iter().zip(ports.iter_mut()) {
        if crate::reset_sync::is_raw_reset(src, port) {
            let polarity = clocks
                .iter()
                .filter_map(|c| c.raw_reset.as_ref())
                .find(|r| r.name == port.name.text)
                .map_or(ResetPolarity::ActiveHigh, |r| r.polarity);
            sim.reset = Some(SimReset::Raw(polarity));
        }
    }
    // Struct portu SV'de yaprak başına bir porttur (ADR-0077): `p_a`, ...
    let ports: Vec<SimPort> = module
        .ports
        .iter()
        .zip(ports)
        .flat_map(|(port, sim)| match struct_leaves(src, port) {
            Some(leaves) => leaves
                .into_iter()
                .map(|(suffix, width)| SimPort {
                    name: format!("{}_{suffix}", port.name.text),
                    bits: Some(width),
                    ..sim.clone()
                })
                .collect(),
            None => vec![sim],
        })
        .collect();
    let mut ports = ports;
    for cfg in crate::reset_port_set(&clocks) {
        ports.push(SimPort {
            name: cfg.port_name().to_string(),
            is_input: false,
            is_clock: false,
            reset: Some(SimReset::Auto(cfg.polarity)),
            bits: Some(volt_ast::bit_width::Scalar::Reset.bits()),
        });
    }
    ports
}

/// Struct tipli portun yaprak sonekleri (`a`, `i_x`) ve genişlikleri;
/// struct değilse `None`.
fn struct_leaves(src: &SourceFile, port: &volt_ast::Port) -> Option<Vec<(String, u32)>> {
    let decl = volt_ast::struct_layout::struct_of_type(src, port.ty)?;
    let layout =
        volt_ast::struct_layout::layout(src, decl, &mut |e| crate::structs::const_int(src, e))
            .ok()?;
    Some(
        layout
            .leaves
            .iter()
            .map(|l| (l.suffix(), l.width))
            .collect(),
    )
}

/// `sources` içinde adı verilen modülü bulur.
pub fn find_module<'a>(
    sources: &[&'a SourceFile],
    name: &str,
) -> Option<(&'a SourceFile, &'a ModuleDecl)> {
    for src in sources {
        for idx in &src.items {
            if let ItemKind::Module(m) = &src.items_arena[*idx].kind {
                if m.name.text == name {
                    return Some((*src, m));
                }
            }
        }
    }
    None
}

/// Bir test betiğinin tek adımı — sürücü, AST `TestStmt`'lerini satır
/// numaralarını çözerek bu biçime indirger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TbStep {
    /// `dut.port = v;` — değerin porta sığdığı derleme zamanında kanıtlı.
    SetPort { port: String, value: TbValue },
    /// `dut.port = <hesaplanmış>;` — değer yazılmadan önce port
    /// genişliğine göre denetlenir; sığmıyorsa test düşer (ADR-0059).
    SetPortChecked {
        port: String,
        value: TbValue,
        check: TbPortCheck,
    },
    /// Hesaplanmış değer, hiçbir porta yazılmadan, `check`'in genişliğine
    /// göre denetlenir; sığmıyorsa test `port_overflow` ile düşer
    /// (`SetPortChecked`'in denetimi, yazmasız). Bütün-struct
    /// karşılaştırmasında literal alanı (#375): `name` alanın yoludur
    /// (`q.a`).
    CheckValue {
        name: String,
        value: TbValue,
        check: TbPortCheck,
    },
    /// `step(n);`
    Step(u64),
    /// `reset();`
    Reset,
    /// `assert_*(...)` — `loc` insan-okur konumdur (`dosya.volt:24`).
    Assert {
        kind: TbAssertKind,
        left: TbValue,
        right: TbValue,
        loc: String,
    },
    /// Sonraki deyimlerin kaynak konumu (`dosya.volt:24`) — çalışma
    /// zamanı hatası (indeks, bölme, load) raporu için (ADR-0058).
    Loc(String),
    /// `step(<ifade>);` — çevrim sayısı çalışma zamanında hesaplanır.
    StepBy(TbValue),
    /// `let n = <ifade>;`
    LetScalar { name: String, value: TbValue },
    /// `let a = [..];` / `let a = read_hex("..");` — içerik derleme
    /// zamanında bilinir ve testbench'e gömülür.
    LetArray { name: String, data: Vec<u64> },
    /// `for v in start..end { body }` — çalışma zamanı döngüsü.
    For {
        var: String,
        start: TbValue,
        end: TbValue,
        body: Vec<TbStep>,
    },
    /// `load(dut.mem, source);` — `target` Verilator kök yapısındaki düz
    /// addır (`Soc__DOT__cpu__DOT__imem`); `elem_bits` biliniyorsa
    /// değerler o genişliğe göre denetlenir.
    Load {
        target: String,
        source: String,
        elem_bits: Option<u32>,
    },
}

/// Çalışma zamanı port genişlik denetimi (ADR-0059).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TbPortCheck {
    /// Port genişliği; `None` = derleyici çözemedi, denetim Verilator
    /// modelindeki C++ depolama tipine göre yapılır.
    pub bits: Option<u32>,
    /// İşaretli port aralıktaki negatif sayıyı (`0 - 1`) da kabul eder.
    pub signed: bool,
    /// Raporda görünen tip adı (`u3`); genişlik bilinmiyorsa `?`.
    pub type_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TbAssertKind {
    Eq,
    Ne,
    True,
    False,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TbValue {
    Lit(u64),
    /// `dut.port` okuması.
    Port(String),
    /// Yerel değişken ya da döngü sayacı.
    Var(String),
    /// `len(dizi)`
    Len(String),
    /// `dizi[indeks]` — sınır dışı indeks testi düşürür.
    Index {
        array: String,
        index: Box<TbValue>,
    },
    /// `!x`
    Not(Box<TbValue>),
    Binary {
        op: TestBinOp,
        lhs: Box<TbValue>,
        rhs: Box<TbValue>,
    },
}

/// `load` hedeflerini Verilator'a açan yapılandırma dosyası (`.vlt`):
/// yalnız adı geçen bellekler `public_flat_rw` olur, tasarımın geri
/// kalanı eniyilenmeye devam eder. Girdi: (sahip modül, yazmaç adı).
pub fn load_config_vlt(targets: &[(String, String)]) -> String {
    let mut out =
        String::from("// This file was generated by Volt. DO NOT EDIT.\n`verilator_config\n");
    for (module, var) in targets {
        out.push_str(&format!(
            "public_flat_rw -module \"{module}\" -var \"{var}\"\n"
        ));
    }
    out
}

/// Tek testin adı (görünen ad, boşluksuz) ve adımları.
#[derive(Debug, Clone)]
pub struct TbTest {
    pub name: String,
    pub steps: Vec<TbStep>,
}

/// Giriş saat portlarını bir tam çevrim sürer: posedge + eval, negedge +
/// eval. Çıkış saat portunu (#495) modelin kendisi sürer.
/// (`eval()` Verilator modelinin devre değerlendirme API'sidir — kod
/// yürütme değildir.) İzleyiciler açıksa çevrim sayacı posedge'den
/// ÖNCE artar: N. çevrimin kenarında yakalanan ihlal `cycle=N`'dir.
/// `halt` (`volt test`, ADR-0162): tasarım `$finish` çağırdıysa benzetim
/// bitmiştir ve model bir daha değerlendirilmez (iki `eval`'ın her birinden
/// önce bakılır): `$finish`'ten sonra yeni çıktı, ihlal ya da dalga formu
/// çevrimi oluşmaz. `volt run` testbench'i bunu taşımaz (bayt bayt aynı
/// kalır).
fn cycle_fn(ports: &[SimPort], trace: Trace, contracts: bool, halt: bool) -> String {
    let mut set_high = String::new();
    let mut set_low = String::new();
    for p in ports.iter().filter(|p| p.is_clock && p.is_input) {
        set_high.push_str(&format!("    dut->{} = 1;\n", cpp_port(&p.name)));
        set_low.push_str(&format!("    dut->{} = 0;\n", cpp_port(&p.name)));
    }
    let dump = match trace {
        Trace::Param => "    ctx->timeInc(1);\n    tfp->dump(ctx->time());\n",
        Trace::Global => "    ctx->timeInc(1);\n    if (volt_tfp) volt_tfp->dump(ctx->time());\n",
        Trace::Off => "    ctx->timeInc(1);\n",
    };
    let tfp_param = if trace == Trace::Param {
        ", VerilatedVcdC* tfp"
    } else {
        ""
    };
    let count = if contracts { "    ++volt_cycle;\n" } else { "" };
    let (halt_first, halt_again) = if halt {
        (
            "    // $finish ended the simulation: do not evaluate the model again (ADR-0162)\n\
             \x20   if (ctx->gotFinish()) return;\n",
            "    if (ctx->gotFinish()) return;\n",
        )
    } else {
        ("", "")
    };
    format!(
        "static void run_cycle(TOP* dut, VerilatedContext* ctx{tfp_param}) {{\n\
         {halt_first}{count}{set_high}    dut->eval();\n{dump}\
         {halt_again}{set_low}    dut->eval();\n{dump}}}\n"
    )
}

/// 2 çevrimlik reset yardımcısı: modülün reset girişleri polaritesiyle
/// sürülür. Ham reset portlu modülde (ADR-0065) bırakmadan sonra
/// senkronizör zinciri kadar çevrim beklenir: test, bugünkü gibi
/// reset'ten çıkmış bir tasarımla başlar. Reset portu yoksa (saatsiz
/// modül, `reset = none`) sürülecek bir şey yoktur; test sıfırlanmış
/// girişlerle hemen başlar.
fn reset_fn(ports: &[SimPort], trace: bool) -> String {
    let (param, arg) = if trace {
        (", VerilatedVcdC* tfp", ", tfp")
    } else {
        ("", "")
    };
    let resets: Vec<(&str, ResetPolarity)> = ports
        .iter()
        .filter_map(|p| Some((p.name.as_str(), p.reset?.polarity())))
        .collect();
    if resets.is_empty() {
        // Verilator'ın ilk `eval()`'i modeli oturtur ve saatin önceki
        // değerini kaydeder; o yapılmadan ilk `run_cycle`'ın posedge'i
        // kenar sayılmaz (ölçüldü: `reset = none` kaydedicisi 1 çevrim
        // sonra hâlâ 0).
        let unused = if trace { "    (void)tfp;\n" } else { "" };
        return format!(
            "static void apply_reset(TOP* dut, VerilatedContext* ctx{param}) {{\n\
             \x20   // no reset port (no clock, or reset = none): settle the model\n\
             \x20   (void)ctx;\n\
             {unused}\x20   dut->eval();\n\
             }}\n"
        );
    }
    let raw = ports
        .iter()
        .any(|p| matches!(p.reset, Some(SimReset::Raw(_))));
    let level =
        |p: ResetPolarity, asserted: bool| u8::from((p == ResetPolarity::ActiveHigh) == asserted);
    let mut out = format!("static void apply_reset(TOP* dut, VerilatedContext* ctx{param}) {{\n");
    for &(name, p) in &resets {
        out.push_str(&format!(
            "    dut->{} = {};\n",
            cpp_port(name),
            level(p, true)
        ));
    }
    out.push_str(&format!(
        "    run_cycle(dut, ctx{arg});\n    run_cycle(dut, ctx{arg});\n"
    ));
    for &(name, p) in &resets {
        out.push_str(&format!(
            "    dut->{} = {};\n",
            cpp_port(name),
            level(p, false)
        ));
    }
    if raw {
        out.push_str("    // reset synchronizer release (ADR-0065)\n");
        for _ in 0..crate::reset_sync::RESET_SYNC_STAGES {
            out.push_str(&format!("    run_cycle(dut, ctx{arg});\n"));
        }
    }
    out.push_str("}\n");
    out
}

fn header(module: &str, trace: bool, contracts: bool) -> String {
    let mut out = String::new();
    out.push_str("// This file was generated by Volt. DO NOT EDIT.\n");
    out.push_str(&format!("#include \"V{module}.h\"\n"));
    out.push_str("#include \"verilated.h\"\n");
    if trace {
        out.push_str("#include \"verilated_vcd_c.h\"\n");
    }
    out.push_str("#include <cstdio>\n");
    if contracts {
        out.push_str(CONTRACT_INCLUDES);
    }
    out.push('\n');
    out.push_str(&format!("using TOP = V{module};\n\n"));
    if contracts {
        out.push_str(CONTRACT_PRELUDE);
        out.push('\n');
    }
    out
}

/// `volt run` testbench'i: 2 çevrim reset, `cycle 0` satırı, ardından
/// saat dışı girişler 1'e sürülür ve her çevrimde saat dışı tüm portlar
/// tablo satırı olarak basılır (cli-contract.md §7).
pub fn run_testbench_cpp(
    module: &str,
    ports: &[SimPort],
    cycles: u64,
    vcd_file: Option<&str>,
) -> String {
    run_testbench_cpp_with(module, ports, cycles, vcd_file, false)
}

/// `run_testbench_cpp` + kontrat izleyicileri (ADR-0064, `volt run
/// --contracts`): ihlaller ve cover sayaçları koşu SONUNDA
/// `VOLT-CONTRACT-FAIL` / `VOLT-COVER` satırları olarak basılır —
/// koşu durmaz. `contracts` yalnız SV izleyici içeriyorsa doğru olmalı.
pub fn run_testbench_cpp_with(
    module: &str,
    ports: &[SimPort],
    cycles: u64,
    vcd_file: Option<&str>,
    contracts: bool,
) -> String {
    let trace = vcd_file.is_some();
    let cols: Vec<&SimPort> = ports
        .iter()
        .filter(|p| !p.is_clock && p.reset.is_none())
        .collect();

    // 64 bitten geniş (ya da genişliği bilinmeyen) port `VlWide`
    // olabilir: yardımcıyla sürülür ve basılır (ADR-0095 §5). Yalnız böyle
    // bir port varsa eklenir — dar portlu testbench bayt bayt aynı kalır.
    let wide = cols.iter().any(|p| may_be_wide(p.bits));

    let mut out = header(module, trace, contracts);
    if wide {
        out.push_str(WIDE_PRELUDE);
        out.push('\n');
    }
    let cycle_trace = if trace { Trace::Param } else { Trace::Off };
    out.push_str(&cycle_fn(ports, cycle_trace, contracts, false));
    out.push('\n');
    out.push_str(&reset_fn(ports, trace));
    out.push('\n');

    // Sütun genişlikleri üretim anında sabitlenir (deterministik çıktı).
    let widths: Vec<usize> = cols
        .iter()
        .map(|p| {
            let name = p.name.len().max(5);
            if may_be_wide(p.bits) {
                name.max(show_width(p.bits))
            } else {
                name
            }
        })
        .collect();
    let mut head = format!("{:>5}", "cycle");
    let mut dashes = "-----".to_string();
    for (p, w) in cols.iter().zip(&widths) {
        head.push_str(&format!("  {:>w$}", p.name, w = w));
        dashes.push_str(&format!("  {}", "-".repeat(*w)));
    }

    out.push_str("int main(int argc, char** argv) {\n");
    out.push_str("    VerilatedContext ctx;\n");
    out.push_str("    ctx.commandArgs(argc, argv);\n");
    out.push_str("    TOP dut(&ctx);\n");
    if let Some(vcd) = vcd_file {
        out.push_str("    Verilated::traceEverOn(true);\n");
        out.push_str("    VerilatedVcdC vcd;\n");
        out.push_str("    dut.trace(&vcd, 99);\n");
        out.push_str(&format!("    vcd.open(\"{}\");\n", cpp_string(vcd)));
    }
    let tfp_arg = if trace { ", &vcd" } else { "" };
    // Girişler resetten önce sıfırlanır (belirsiz başlangıç yok).
    for p in cols.iter().filter(|p| p.is_input) {
        out.push_str(&drive(p, 0));
    }
    out.push_str(&format!("    apply_reset(&dut, &ctx{tfp_arg});\n"));
    if contracts {
        out.push_str("    volt_contracts_begin();\n");
    }
    out.push('\n');
    out.push_str(&format!("    std::printf(\"{head}\\n\");\n"));
    out.push_str(&format!("    std::printf(\"{dashes}\\n\");\n"));

    // Satır basıcı: cycle + saat dışı portlar.
    let mut fmt = "%5llu".to_string();
    let mut args = String::new();
    for (p, w) in cols.iter().zip(&widths) {
        if may_be_wide(p.bits) {
            fmt.push_str(&format!("  %{w}s"));
            args.push_str(&format!(", volt_show(dut.{}).c_str()", cpp_port(&p.name)));
        } else {
            fmt.push_str(&format!("  %{w}llu"));
            args.push_str(&format!(", (unsigned long long)dut.{}", cpp_port(&p.name)));
        }
    }
    out.push_str(&format!(
        "    std::printf(\"{fmt}\\n\", (unsigned long long)0{args});\n\n"
    ));
    // Duman stimulusu: saat dışı girişler 1 (ADR-0033 — gerçek
    // doğrulama volt test'indir).
    for p in cols.iter().filter(|p| p.is_input) {
        out.push_str(&drive(p, 1));
    }
    out.push_str(&format!(
        "    for (unsigned long long c = 1; c <= {cycles}ULL; ++c) {{\n"
    ));
    out.push_str(&format!("        run_cycle(&dut, &ctx{tfp_arg});\n"));
    out.push_str(&format!("        std::printf(\"{fmt}\\n\", c{args});\n"));
    out.push_str("    }\n");
    if trace {
        out.push_str("    vcd.close();\n");
    }
    out.push_str("    dut.final();\n");
    if contracts {
        out.push_str("    volt_contracts_dump();\n");
        out.push_str("    volt_cover_summary();\n");
    }
    out.push_str("    return 0;\n");
    out.push_str("}\n");
    out
}

/// `volt test` testbench'i: her test taze DUT örneğiyle koşar, sonuç
/// `VOLT-TEST-BEGIN/END` ve ilk hata `VOLT-ASSERT-FAIL` satırlarıyla
/// stdout'a yazılır. Tasarım `$finish` çağırırsa test, modeli
/// değerlendiren adımdan sonra `VOLT-FINISH` satırıyla orada düşer
/// (ADR-0162). Çıkış kodu: kalan test sayısı 0 ise 0, değilse 1.
pub fn test_testbench_cpp(module: &str, ports: &[SimPort], tests: &[TbTest]) -> String {
    test_testbench_cpp_with(module, ports, tests, false)
}

/// `test_testbench_cpp` + kontrat izleyicileri (ADR-0064): her saat
/// ilerleten adımdan sonra ilk ihlal testi düşürür (`VOLT-CONTRACT-FAIL`),
/// cover sayaçları `main` sonunda `VOLT-COVER` satırlarıyla basılır.
/// `contracts` yalnız SV izleyici içeriyorsa doğru olmalı: DPI'sız
/// tasarımda Verilator `svGetScope`'u bağlamaz.
pub fn test_testbench_cpp_with(
    module: &str,
    ports: &[SimPort],
    tests: &[TbTest],
    contracts: bool,
) -> String {
    test_testbench(module, ports, tests, contracts, None)
}

/// `test_testbench_cpp_with` + dalga formu (ADR-0095): `tests[i]` izini
/// `vcds[i]` dosyasına yazar (yol yürütülebilirin çalışma dizinine göre).
/// Verilator `--trace` ile derlenmelidir.
pub fn test_testbench_cpp_traced(
    module: &str,
    ports: &[SimPort],
    tests: &[TbTest],
    contracts: bool,
    vcds: &[String],
) -> String {
    assert_eq!(tests.len(), vcds.len(), "test başına bir VCD yolu");
    test_testbench(module, ports, tests, contracts, Some(vcds))
}

fn test_testbench(
    module: &str,
    ports: &[SimPort],
    tests: &[TbTest],
    contracts: bool,
    vcds: Option<&[String]>,
) -> String {
    let script = tests.iter().any(|t| uses_script_runtime(&t.steps));
    let loads = tests.iter().any(|t| uses_load(&t.steps));

    let mut out = header(module, vcds.is_some(), contracts);
    if vcds.is_some() {
        out.push_str(TRACE_PRELUDE);
        out.push('\n');
    }
    if script {
        // <cstddef> ve betik yardımcıları yalnız ADR-0058 özellikleri
        // kullanılırsa eklenir; aksi hâlde çıktı ADR-0033 ile aynıdır.
        out.push_str("#include <cstddef>\n");
        if loads {
            out.push_str(&format!("#include \"V{module}___024root.h\"\n"));
            out.push_str("#include <functional>\n#include <vector>\n");
        }
        out.push('\n');
        out.push_str(SCRIPT_PRELUDE);
        if loads {
            out.push_str(LOAD_PRELUDE);
        }
        out.push('\n');
    }
    if tests.iter().any(|t| uses_port_check(&t.steps)) {
        out.push_str(PORT_PRELUDE);
        out.push('\n');
    }
    let cycle_trace = if vcds.is_some() {
        Trace::Global
    } else {
        Trace::Off
    };
    out.push_str(&cycle_fn(ports, cycle_trace, contracts, true));
    out.push('\n');
    out.push_str(&reset_fn(ports, false));
    out.push('\n');

    for (i, test) in tests.iter().enumerate() {
        // Her test KENDİ VerilatedContext'ini kurar: Verilator, zamanı
        // ilerlemiş bir context'e ikinci model eklenmesine izin vermez.
        out.push_str(&format!("static bool test_{i}() {{\n"));
        out.push_str("    VerilatedContext uctx;\n");
        out.push_str("    VerilatedContext* ctx = &uctx;\n");
        out.push_str(&model_lines(vcds.map(|v| v[i].as_str())));
        let test_loads = uses_load(&test.steps);
        if script {
            out.push_str("    volt_fault = 0;\n");
        }
        if test_loads {
            out.push_str("    std::vector<std::function<void()>> volt_loads;\n");
        }
        for p in ports
            .iter()
            .filter(|p| p.is_input && !p.is_clock && p.reset.is_none())
        {
            out.push_str(&format!("    dut.{} = 0;\n", cpp_port(&p.name)));
        }
        out.push_str("    apply_reset(&dut, ctx);\n");
        if contracts {
            // Çevrim sayacı ve ihlal listesi her testte sıfırdan başlar.
            out.push_str("    volt_contracts_begin();\n");
        }
        let mut emitter = ScriptEmitter::new(test_loads).with_contracts(contracts);
        // `initial $finish` ends the simulation in the reset above.
        emitter.finish_check();
        emitter.emit_steps(&test.steps);
        out.push_str(&emitter.finish());
        out.push_str("    dut.final();\n");
        out.push_str("    return true;\n");
        out.push_str("}\n\n");
    }

    out.push_str("int main(int, char**) {\n");
    out.push_str("    int failed = 0;\n");
    for (i, test) in tests.iter().enumerate() {
        let name = printf_literal(&test.name);
        out.push_str(&format!(
            "    std::printf(\"VOLT-TEST-BEGIN {}\\n\");\n",
            name
        ));
        out.push_str(&format!(
            "    if (test_{i}()) std::printf(\"VOLT-TEST-END {} ok\\n\");\n",
            name
        ));
        out.push_str(&format!(
            "    else {{ ++failed; std::printf(\"VOLT-TEST-END {} fail\\n\"); }}\n",
            name
        ));
    }
    if contracts {
        out.push_str("    volt_cover_summary();\n");
    }
    out.push_str("    return failed == 0 ? 0 : 1;\n");
    out.push_str("}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counter_ports() -> Vec<SimPort> {
        vec![
            SimPort {
                name: "clk".into(),
                is_input: true,
                is_clock: true,
                reset: None,
                bits: Some(1),
            },
            SimPort {
                name: "enable".into(),
                is_input: true,
                is_clock: false,
                reset: None,
                bits: Some(1),
            },
            SimPort {
                name: "count".into(),
                is_input: false,
                is_clock: false,
                reset: None,
                bits: Some(8),
            },
            // Varsayılan alanın otomatik portu (`collect_sim_ports` ekler).
            SimPort {
                name: "rst".into(),
                is_input: false,
                is_clock: false,
                reset: Some(SimReset::Auto(ResetPolarity::ActiveHigh)),
                bits: Some(1),
            },
        ]
    }

    #[test]
    fn run_tb_has_table_header_and_smoke_stimulus() {
        let cpp = run_testbench_cpp("Counter", &counter_ports(), 10, None);
        assert!(cpp.contains("#include \"VCounter.h\""));
        assert!(cpp.contains("cycle  enable  count"));
        assert!(cpp.contains("-----  ------  -----"));
        // Reset öncesi girişler 0, duman stimulusu 1.
        assert!(cpp.contains("dut.enable = 0;"));
        assert!(cpp.contains("dut.enable = 1;"));
        assert!(cpp.contains("c <= 10ULL"));
        // VCD kapalıyken trace başlığı yok.
        assert!(!cpp.contains("verilated_vcd_c.h"));
    }

    #[test]
    fn run_tb_vcd_enables_trace() {
        let cpp = run_testbench_cpp("Counter", &counter_ports(), 5, Some("waves.vcd"));
        assert!(cpp.contains("verilated_vcd_c.h"));
        assert!(cpp.contains("vcd.open(\"waves.vcd\")"));
        assert!(cpp.contains("vcd.close()"));
        assert!(cpp.contains("tfp->dump(ctx->time())"));
    }

    #[test]
    fn run_tb_toggles_clock_and_resets_two_cycles() {
        let cpp = run_testbench_cpp("Counter", &counter_ports(), 1, None);
        assert!(cpp.contains("dut->clk = 1;"));
        assert!(cpp.contains("dut->clk = 0;"));
        assert!(cpp.contains("dut->rst = 1;"));
        // apply_reset gövdesinde iki run_cycle çağrısı.
        let reset_body = cpp
            .split("apply_reset")
            .nth(1)
            .expect("apply_reset gövdesi");
        assert_eq!(reset_body.matches("run_cycle").count(), 2);
    }

    #[test]
    fn test_tb_emits_protocol_lines_and_asserts() {
        let tests = vec![TbTest {
            name: "start_bit_is_low".into(),
            steps: vec![
                TbStep::SetPort {
                    port: "enable".into(),
                    value: TbValue::Lit(1),
                },
                TbStep::Step(2),
                TbStep::Assert {
                    kind: TbAssertKind::Eq,
                    left: TbValue::Port("count".into()),
                    right: TbValue::Lit(2),
                    loc: "counter_test.volt:5".into(),
                },
                TbStep::Reset,
                TbStep::Assert {
                    kind: TbAssertKind::False,
                    left: TbValue::Port("count".into()),
                    right: TbValue::Lit(0),
                    loc: "counter_test.volt:7".into(),
                },
            ],
        }];
        let cpp = test_testbench_cpp("Counter", &counter_ports(), &tests);
        assert!(cpp.contains("VOLT-TEST-BEGIN start_bit_is_low"));
        assert!(cpp.contains("VOLT-TEST-END start_bit_is_low ok"));
        assert!(cpp.contains("VOLT-ASSERT-FAIL assert_eq counter_test.volt:5"));
        assert!(cpp.contains("((unsigned long long)dut.count) == (2ULL)"));
        assert!(cpp.contains("((unsigned long long)dut.count) == 0"));
        // Her test taze DUT kurar ve reset uygular.
        assert!(cpp.contains("static bool test_0()"));
        assert!(cpp.contains("VerilatedContext uctx;"));
        assert_eq!(cpp.matches("apply_reset(&dut, ctx);").count(), 2);
        assert!(cpp.contains("return failed == 0 ? 0 : 1;"));
    }

    /// ADR-0078: Verilator C++ sözcüğü olan üst portu `__SYM__<ad>` diye
    /// adlandırır; testbench her erişimde o üyeyi yazar.
    #[test]
    fn cpp_word_ports_use_verilator_symbol_names() {
        let port = |name: &str, is_input: bool, is_clock: bool| SimPort {
            name: name.into(),
            is_input,
            is_clock,
            reset: None,
            bits: Some(1),
        };
        let ports = vec![
            port("char", true, true),
            port("interrupt", true, false),
            port("stack", false, false),
        ];
        let tests = vec![TbTest {
            name: "t".into(),
            steps: vec![
                TbStep::SetPort {
                    port: "interrupt".into(),
                    value: TbValue::Lit(1),
                },
                TbStep::Step(1),
                TbStep::Assert {
                    kind: TbAssertKind::Eq,
                    left: TbValue::Port("stack".into()),
                    right: TbValue::Lit(1),
                    loc: "t.volt:3".into(),
                },
            ],
        }];
        let cpp = test_testbench_cpp("Irq", &ports, &tests);
        assert!(cpp.contains("dut->__SYM__char = 1;"), "{cpp}");
        assert!(cpp.contains("dut.__SYM__interrupt = 0;"), "{cpp}");
        assert!(cpp.contains("dut.__SYM__interrupt = 1ULL;"), "{cpp}");
        assert!(
            cpp.contains("(unsigned long long)dut.__SYM__stack"),
            "{cpp}"
        );
        for bare in ["dut->char ", "dut.interrupt ", "dut.stack)"] {
            assert!(!cpp.contains(bare), "{bare}: {cpp}");
        }
        let run = run_testbench_cpp("Irq", &ports, 2, None);
        assert!(run.contains("dut.__SYM__interrupt = 1;"), "{run}");
        assert!(
            run.contains("(unsigned long long)dut.__SYM__stack"),
            "{run}"
        );
    }

    #[test]
    fn test_tb_fresh_dut_per_test() {
        let mk = |name: &str| TbTest {
            name: name.into(),
            steps: vec![TbStep::Step(1)],
        };
        let cpp = test_testbench_cpp("Counter", &counter_ports(), &[mk("a"), mk("b")]);
        assert!(cpp.contains("test_0"));
        assert!(cpp.contains("test_1"));
        assert_eq!(cpp.matches("TOP dut(ctx);").count(), 2);
    }
}
