//! IR gölgesi ve doğrulayıcı (RTL IR Aşama 2, ADR-0186; tasarım notu §8
//! Aşama 2, "Nasıl sınanır").
//!
//! Derlemin (`shadow_corpus`) her biriminde:
//! - IR kurulur (`volt_ir::build`) ve doğrulanır (`volt_ir::verify`):
//!   hiçbir kural ihlal edilmez;
//! - üretici `ir-shadow` kaydıyla koşar ve her sinyalin IR kodlaması
//!   (genişlik, işaret) üreticinin sembol tablosuyla karşılaştırılır
//!   (`ir_shadow::compare`). Kayıt üretilen SV'yi değiştirmez.
//!
//! Bilinen tek (a) #443'tür (dizi tipli register). Başka bir (a) yeni bir
//! sessiz yanlış adayıdır: test düşer ve farkı listeler (ADR-0171 §1.5:
//! issue açılır, gölge bilinen listeyle ilerler).
//!
//! Koşu: `cargo test -p volt-driver --test ir_shadow_tests -- --nocapture`.

mod ir_shadow;
mod shadow_corpus;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

use ir_shadow::{Class, UnitReport};
use shadow_corpus::{display_name, for_each_input, has_error};
use volt_sv_emit::{ConstArrayStyle, SvaMode};

/// #443'ün derlemdeki örnekleri: dizi tipli register'ın sembolü elemanın
/// genişliğini taşır. Sayı ölçümdür; değişirse (yeni bir dizi register'ı
/// derleme girdi ya da #443 düzeldi) bu sayı aynı PR'da güncellenir.
const KNOWN_443: usize = 32;

#[derive(Default)]
struct Totals {
    files: usize,
    book: usize,
    units: usize,
    skipped: BTreeMap<&'static str, usize>,
    emitter_errors: usize,
    modules: usize,
    signals: usize,
    by_class: BTreeMap<&'static str, Vec<String>>,
    emitter_only: BTreeMap<&'static str, usize>,
    unbuilt_in_emitter: Vec<String>,
    unbuilt_elsewhere: BTreeMap<String, usize>,
    missed: Vec<String>,
    unknown_emitter: Vec<String>,
    module_mismatch: Vec<String>,
    violations: Vec<String>,
}

fn class_name(c: &Class) -> &'static str {
    match c {
        Class::Agree => "uyuşan",
        Class::KnownArrayReg443 => "(a) bilinen #443",
        Class::Differs => "(a) bilinmeyen",
        Class::NotInEmitter => "(b) üreticide yok",
    }
}

fn add(totals: &mut Totals, file: &str, r: UnitReport) {
    for f in r.findings {
        totals
            .by_class
            .entry(class_name(&f.class))
            .or_default()
            .push(format!("{file}: {}", f.line()));
    }
    for (kind, names) in r.emitter_only {
        *totals.emitter_only.entry(kind).or_default() += names.len();
    }
    for (at, why) in r.unbuilt_in_emitter {
        totals
            .unbuilt_in_emitter
            .push(format!("{file}: {at} ({why:?})"));
    }
    for (_, why) in r.unbuilt_elsewhere {
        *totals
            .unbuilt_elsewhere
            .entry(format!("{why:?}"))
            .or_default() += 1;
    }
    totals
        .missed
        .extend(r.missed.into_iter().map(|m| format!("{file}: {m}")));
    totals.unknown_emitter.extend(
        r.unknown_emitter
            .into_iter()
            .map(|m| format!("{file}: {m}")),
    );
    totals.module_mismatch.extend(
        r.module_mismatch
            .into_iter()
            .map(|m| format!("{file}: {m}")),
    );
}

/// Bir birimi kurar, doğrular, üreticiyle karşılaştırır.
fn unit(main: &Path, totals: &mut Totals) {
    let a = match shadow_corpus::analyze(main) {
        Ok(a) => a,
        Err(s) => {
            *totals.skipped.entry(s.reason).or_default() += 1;
            return;
        }
    };
    let file = display_name(main);
    let ast = &a.unit.parsed.ast;
    let built = volt_ir::build(ast, &a.analysis);
    for v in volt_ir::verify(&built.design) {
        totals
            .violations
            .push(format!("{file}: {:?} {}: {}", v.rule, v.at, v.detail));
    }
    let names = a.unit.source_names();
    let sources = volt_sv_emit::unit_source_texts(&names, &a.unit.map);
    let checked = a.analysis.typeck.checked_types(ast);
    let emit = || {
        volt_sv_emit::emit_unit(
            ast,
            "shadow.volt",
            &sources,
            SvaMode::None,
            ConstArrayStyle::default(),
            &checked,
        )
    };
    let plain = emit();
    let (recorded, notes) = volt_sv_emit::ir_shadow::record(emit);
    assert_eq!(
        plain.sv, recorded.sv,
        "{file}: IR gölgesinin kaydı üretilen SV'yi değiştirdi"
    );
    if has_error(&recorded.diagnostics) {
        totals.emitter_errors += 1;
        return;
    }
    totals.units += 1;
    totals.modules += built.design.modules.len();
    totals.signals += built
        .design
        .modules
        .iter()
        .map(|m| m.signals.len())
        .sum::<usize>();
    add(totals, &file, ir_shadow::compare(ast, &built, &notes));
}

/// Derlemin bir kez koşturulan sonucu (iki test paylaşır).
fn corpus() -> &'static Totals {
    static TOTALS: OnceLock<Totals> = OnceLock::new();
    TOTALS.get_or_init(|| {
        let mut totals = Totals::default();
        let (files, book) = for_each_input("ir-shadow", &mut |p| unit(p, &mut totals));
        totals.files = files;
        totals.book = book;
        totals
    })
}

fn count(t: &Totals, class: &Class) -> usize {
    t.by_class.get(class_name(class)).map_or(0, Vec::len)
}

fn report(t: &Totals) -> String {
    let mut s = format!(
        "IR gölgesi: {} dosya + {} kitap bloğu; {} birim ({} modül, {} sinyal); atlanan {:?}, üretici hatası {}\n",
        t.files, t.book, t.units, t.modules, t.signals, t.skipped, t.emitter_errors
    );
    for (class, list) in &t.by_class {
        s += &format!("  {class}: {}\n", list.len());
    }
    s += &format!("  üreticiye özgü: {:?}\n", t.emitter_only);
    s += &format!(
        "  (b) IR kuramadı, üreticide var: {}; kurulmayan, üreticide yok: {:?}\n",
        t.unbuilt_in_emitter.len(),
        t.unbuilt_elsewhere
    );
    s += &format!(
        "  kurucunun kaçırdığı: {}; bilinmeyen üretici adı: {}; modül eşleşmeyen: {}; doğrulayıcı ihlali: {}\n",
        t.missed.len(),
        t.unknown_emitter.len(),
        t.module_mismatch.len(),
        t.violations.len()
    );
    s
}

fn listed(title: &str, list: &[String]) -> String {
    let mut s = format!("{title} ({}):\n", list.len());
    for line in list.iter().take(40) {
        s += &format!("  {line}\n");
    }
    s
}

#[test]
fn ir_encodings_are_compared_with_the_emitters_declarations() {
    let t = corpus();
    eprintln!("{}", report(t));
    for line in t
        .by_class
        .get(class_name(&Class::KnownArrayReg443))
        .into_iter()
        .flatten()
    {
        eprintln!("  #443: {line}");
    }
    assert!(
        t.units >= 400,
        "derlem küçüldü: {} birim\n{}",
        t.units,
        report(t)
    );
    assert!(count(t, &Class::Agree) > 0, "{}", report(t));
    let differs = t
        .by_class
        .get(class_name(&Class::Differs))
        .cloned()
        .unwrap_or_default();
    assert!(
        differs.is_empty(),
        "IR ile üretici bir sinyalin genişliğinde ya da işaretinde ayrışıyor: yeni bir sessiz \
         yanlış adayı (ADR-0171 §1.5: silent-wrong issue'su açılır, ayrışma bilinen listeye o \
         issue'yla girer)\n{}",
        listed("(a) bilinmeyen", &differs)
    );
    assert!(
        t.missed.is_empty(),
        "kurucu özgün modülde bildirilen bir sinyali kurmadı\n{}",
        listed("kaçırılan", &t.missed)
    );
    assert!(
        t.unknown_emitter.is_empty(),
        "üreticinin tablosunda kaynağı bilinmeyen bir ad var: ne özgün modülde bildirilmiş, ne \
         reset adı, ne bir fn açılımının adı\n{}",
        listed("bilinmeyen üretici adı", &t.unknown_emitter)
    );
    assert!(
        t.module_mismatch.is_empty(),
        "{}",
        listed("modül eşleşmeyen", &t.module_mismatch)
    );
    assert_eq!(
        count(t, &Class::KnownArrayReg443),
        KNOWN_443,
        "#443'ün örnek sayısı değişti (dizi tipli register: sembol elemanın genişliğinde)\n{}",
        report(t)
    );
    let not_in = t
        .by_class
        .get(class_name(&Class::NotInEmitter))
        .cloned()
        .unwrap_or_default();
    // (b) bugün sıfır (ölçüm): bir taraf sinyali bilmiyorsa gölge eksiktir.
    assert!(
        not_in.is_empty(),
        "IR'nin kurduğu bir sinyal üreticinin tablosunda yok\n{}",
        listed("(b) üreticide yok", &not_in)
    );
    assert!(
        t.unbuilt_in_emitter.is_empty(),
        "üreticinin bildirdiği bir sinyali IR kuramadı (tablo bir bilgiyi vermiyor)\n{}",
        listed("(b) IR kuramadı", &t.unbuilt_in_emitter)
    );
}

#[test]
fn the_verifier_accepts_every_unit_of_the_corpus() {
    let t = corpus();
    assert!(t.units >= 400, "derlem küçüldü: {} birim", t.units);
    assert!(
        t.violations.is_empty(),
        "{}",
        listed("doğrulayıcı ihlali", &t.violations)
    );
}

/// Satır içi bir birim: analiz, IR, üreticinin kaydı.
struct Inline {
    analyzed: shadow_corpus::Analyzed,
    built: volt_ir::Built,
    notes: Vec<volt_sv_emit::ir_shadow::ModuleNote>,
}

impl Inline {
    fn new(src: &str) -> Inline {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "volt-ir-shadow-unit-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("geçici dizin");
        let path = dir.join("top.volt");
        std::fs::write(&path, src).expect("kaynak yazılmalı");
        let analyzed = shadow_corpus::analyze(&path);
        let _ = std::fs::remove_dir_all(&dir);
        let analyzed = analyzed
            .unwrap_or_else(|s| panic!("birim derlenmeli: {} {:?}", s.reason, s.diagnostics));
        let ast = &analyzed.unit.parsed.ast;
        let built = volt_ir::build(ast, &analyzed.analysis);
        let names = analyzed.unit.source_names();
        let sources = volt_sv_emit::unit_source_texts(&names, &analyzed.unit.map);
        let checked = analyzed.analysis.typeck.checked_types(ast);
        let (out, notes) = volt_sv_emit::ir_shadow::record(|| {
            volt_sv_emit::emit_unit(
                ast,
                "top.volt",
                &sources,
                SvaMode::None,
                ConstArrayStyle::default(),
                &checked,
            )
        });
        assert!(!has_error(&out.diagnostics), "{:?}", out.diagnostics);
        Inline {
            analyzed,
            built,
            notes,
        }
    }

    fn compare(&self) -> UnitReport {
        ir_shadow::compare(&self.analyzed.unit.parsed.ast, &self.built, &self.notes)
    }
}

fn finding<'r>(r: &'r UnitReport, name: &str) -> &'r ir_shadow::Finding {
    r.findings
        .iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("{name} karşılaştırılmalı: {:?}", r.findings))
}

/// #443'ün örneği: `reg r : [u6; 4]` IR'de 24 bitlik paketsiz dizi,
/// üreticinin sembolünde 6 bit (elemanın genişliği). Gölge onu bilinen
/// (a) olarak görür; `in arr : [u6; 4]` (paketli, 24 bit) uyuşur.
#[test]
fn an_array_register_is_the_known_443_difference() {
    let u = Inline::new(
        "module UseArray {\n\
         \x20   in  clk : clock\n\
         \x20   in  arr : [u6; 4]\n\
         \x20   out all : [u6; 4]\n\
         \x20   reg r : [u6; 4] = [0; 4]\n\
         \x20   on clk { r <= arr }\n\
         \x20   all = r\n\
         }\n",
    );
    let r = u.compare();
    let reg = finding(&r, "r");
    assert_eq!(reg.class, Class::KnownArrayReg443, "{}", reg.line());
    assert_eq!((reg.ir, reg.emitter), ((24, false), Some((6, false))));
    let port = finding(&r, "arr");
    assert_eq!((port.class.clone(), port.ir), (Class::Agree, (24, false)));
}

/// Struct tipli sinyal üreticide yapraklarına iner (ADR-0077); gölge onu
/// yaprak adlarıyla (`p_a`, `p_b`) karşılaştırır, işaret dahil.
#[test]
fn a_struct_signal_is_compared_leaf_by_leaf() {
    let u = Inline::new(
        "struct Pair { a : u3, b : i5 }\n\
         module M {\n\
         \x20   in  clk : clock\n\
         \x20   in  p : Pair\n\
         \x20   out q : Pair\n\
         \x20   reg r : Pair = Pair { a: 0, b: 0 }\n\
         \x20   on clk { r <= p }\n\
         \x20   q = r\n\
         }\n",
    );
    let r = u.compare();
    for (name, sig) in [
        ("p_a", (3, false)),
        ("p_b", (5, true)),
        ("q_a", (3, false)),
        ("r_b", (5, true)),
    ] {
        let f = finding(&r, name);
        assert_eq!((f.class.clone(), f.ir), (Class::Agree, sig), "{}", f.line());
    }
    assert!(r.missed.is_empty() && r.unknown_emitter.is_empty(), "{r:?}");
}

const SMALL: &str = "module M {\n\
                     \x20   in  clk : clock\n\
                     \x20   in  a : u8\n\
                     \x20   out y : u8\n\
                     \x20   reg r : u8 = 0\n\
                     \x20   on clk { r <= a }\n\
                     \x20   y = r\n\
                     }\n";

/// Üreticinin genişliği IR'ninkinden farklıysa (ve #443'ün kuralı değilse)
/// sınıf bilinmeyen (a)'dır: korpus testi onunla düşer.
#[test]
fn a_width_the_emitter_does_not_share_is_an_unknown_difference() {
    let mut u = Inline::new(SMALL);
    assert_eq!(finding(&u.compare(), "r").class, Class::Agree);
    let sym = u.notes[0]
        .symbols
        .iter_mut()
        .find(|(n, _)| n == "r")
        .expect("r üreticinin tablosunda");
    sym.1.width = 9;
    let r = u.compare();
    let f = finding(&r, "r");
    assert_eq!(
        (f.class.clone(), f.emitter),
        (Class::Differs, Some((9, false)))
    );
}

/// Özgün modülde bildirilen ve üreticinin yazdığı bir sinyali kurucu
/// kurmadıysa gölge onu kurucunun hatası sayar; üreticinin tablosunda
/// kaynağı bilinmeyen bir ad ayrı listelenir.
#[test]
fn a_signal_the_builder_misses_and_a_name_from_nowhere_are_reported() {
    let mut u = Inline::new(SMALL);
    let r = u.compare();
    assert!(r.missed.is_empty() && r.unknown_emitter.is_empty(), "{r:?}");
    u.built.design.modules[0]
        .signals
        .retain(|s| s.src_name != "r");
    let sig = u.notes[0].symbols[0].1;
    u.notes[0].symbols.push(("ghost".to_string(), sig));
    let r = u.compare();
    assert_eq!(r.missed, ["M.r"]);
    assert_eq!(r.unknown_emitter, ["M.ghost"]);
}

/// Otomatik reset portu ve reset zinciri üreticiye özgüdür (reset
/// senkronizörü adımı): sayılır, karşılaştırılmaz.
#[test]
fn reset_names_of_the_emitter_are_counted_apart() {
    let u = Inline::new(
        "domain Sys { clock = posedge, reset = async active_low }\n\
         module M {\n\
         \x20   in  clk : clock @Sys\n\
         \x20   in  a : u8 @Sys\n\
         \x20   out y : u8 @Sys\n\
         \x20   reg r : u8 = 0\n\
         \x20   on clk { r <= a }\n\
         \x20   y = r\n\
         }\n",
    );
    let r = u.compare();
    assert_eq!(
        r.emitter_only.get(ir_shadow::RESET_PORT).map(Vec::as_slice),
        Some(&["M.rst_n".to_string()][..]),
        "{r:?}"
    );
    assert!(r.missed.is_empty() && r.unknown_emitter.is_empty(), "{r:?}");
}
