//! IR'nin elle denetimi (RTL IR Aşama 2, ADR-0186): bir tasarım dosyasında
//! IR'yi kurar, doğrular ve IR gölgesini (her sinyalin IR kodlaması ↔
//! üreticinin bildirdiği genişlik ve işaret) koşturur. Kaynaktan, tek komut:
//!
//! ```text
//! cargo run -p volt-driver --example ir_check -- path/to/top.volt
//! ```
//!
//! Örnek volt-driver'ın dev-dependency'leriyle derlenir: volt-ir ve
//! üreticinin `ir-shadow` özelliği onlarla gelir. Kullanıcı ikilisi (`volt`)
//! bunların hiçbirini içermez; açan bir ortam değişkeni ya da seçenek yoktur
//! (#735). Çıkış kodu: 0 temiz; 1 doğrulayıcı ihlali, bilinmeyen ayrışma ya
//! da kurucunun kaçırdığı sinyal; 2 kullanım hatası ya da derlenmeyen birim.

#[path = "../tests/ir_shadow/mod.rs"]
mod ir_shadow;
#[path = "../tests/shadow_corpus/mod.rs"]
mod shadow_corpus;

use std::path::Path;
use std::process::ExitCode;

use ir_shadow::Class;
use volt_sv_emit::{ConstArrayStyle, SvaMode};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [path] = args.as_slice() else {
        eprintln!("kullanım: cargo run -p volt-driver --example ir_check -- <dosya.volt>");
        return ExitCode::from(2);
    };
    let a = match shadow_corpus::analyze(Path::new(path)) {
        Ok(a) => a,
        Err(s) => {
            eprintln!("{path}: {}; IR kurulmadı", s.reason);
            for d in s.diagnostics.iter().filter(|d| !d.code.is_warning()) {
                eprintln!("  {}: {}", d.code.as_str(), d.message);
            }
            return ExitCode::from(2);
        }
    };
    let ast = &a.unit.parsed.ast;
    let built = volt_ir::build(ast, &a.analysis);
    let violations = volt_ir::verify(&built.design);
    let signals: usize = built.design.modules.iter().map(|m| m.signals.len()).sum();
    println!(
        "IR: {} modül, {signals} sinyal, {} kurulamayan bildirim, {} doğrulayıcı ihlali",
        built.design.modules.len(),
        built.unbuilt.len(),
        violations.len()
    );
    for u in &built.unbuilt {
        println!("  kurulamadı: {}.{} ({:?})", u.module, u.name, u.reason);
    }
    for v in &violations {
        println!("  ihlal {:?} {}: {}", v.rule, v.at, v.detail);
    }
    let mut failed = !violations.is_empty();

    let names = a.unit.source_names();
    let sources = volt_sv_emit::unit_source_texts(&names, &a.unit.map);
    let checked = a.analysis.typeck.checked_types(ast);
    let (out, notes) = volt_sv_emit::ir_shadow::record(|| {
        volt_sv_emit::emit_unit(
            ast,
            path,
            &sources,
            SvaMode::None,
            ConstArrayStyle::default(),
            &checked,
        )
    });
    if shadow_corpus::has_error(&out.diagnostics) {
        println!("gölge: üretici hata verdi, karşılaştırma yok");
        return exit(failed);
    }
    let r = ir_shadow::compare(ast, &built, &notes);
    let count = |c: Class| r.findings.iter().filter(|f| f.class == c).count();
    println!(
        "gölge: uyuşan {}, (a) bilinen #443 {}, (a) bilinmeyen {}, (b) üreticide yok {}, \
         (b) IR kuramadı {}",
        count(Class::Agree),
        count(Class::KnownArrayReg443),
        count(Class::Differs),
        count(Class::NotInEmitter),
        r.unbuilt_in_emitter.len()
    );
    for f in r.findings.iter().filter(|f| f.class != Class::Agree) {
        println!("  {:?}: {}", f.class, f.line());
    }
    for (kind, names) in &r.emitter_only {
        println!("  üreticiye özgü ({kind}): {}", names.len());
    }
    for (what, list) in [
        ("kurucunun kaçırdığı", &r.missed),
        ("bilinmeyen üretici adı", &r.unknown_emitter),
        ("modül eşleşmeyen", &r.module_mismatch),
    ] {
        for line in list {
            println!("  {what}: {line}");
        }
        failed |= !list.is_empty();
    }
    failed |= count(Class::Differs) > 0;
    exit(failed)
}

fn exit(failed: bool) -> ExitCode {
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
