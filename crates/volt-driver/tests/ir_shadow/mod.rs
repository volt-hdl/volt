//! IR gölgesinin karşılaştırması (RTL IR Aşama 2, ADR-0186; tasarım notu
//! §8 Aşama 2, gölge (a)): her sinyalin IR kodlamasının genişliği ve işareti
//! üreticinin sembol tablosundaki `Sig` ile. `ir_shadow_tests` derlemde,
//! `examples/ir_check.rs` tek bir tasarımda kullanır.
//!
//! Struct tipli sinyal üreticide yapraklarına indirgenir (ADR-0077): IR'nin
//! struct sinyali yaprak başına, yaprağın adı volt-ast'in tek kuralıyla
//! (`struct_layout::leaf_signal`, ADR-0154) karşılaştırılır.
//!
//! Sınıflar (ADR-0136 §1):
//! - uyuşan: genişlik ve işaret aynı;
//! - (a): ikisi de var, farklı. Bilinen tek kural #443: dizi tipli
//!   register'ın sembolü elemanın genişliğini taşır (SV bildirimi
//!   `logic [W-1:0] r [0:N-1]` doğru, ama bütün diziyi okuyan genişlik
//!   hesabı onu W bit sanar). Öteki her (a) yeni bir sessiz yanlış adayıdır;
//! - (b): IR'de var, üreticinin tablosunda yok; ya da üreticide var, IR
//!   kuramadı ([`volt_ir::Unbuilt`]);
//! - üreticiye özgü ad: otomatik reset portu, reset zinciri aşaması ve fn
//!   açılımının telleri (birimin bir fn'sinin adıyla başlayan, özgün
//!   modülde bildirilmemiş ad; ADR-0081): bu adımın kapsamı dışında,
//!   sayılır. Özgün modülde bildirilip IR'de olmayan ad kurucunun hatası,
//!   bu türlerin hiçbirine girmeyen ad bilinmeyen bir üretici adıdır.

#![allow(dead_code)]

use std::collections::{BTreeMap, HashMap, HashSet};

use volt_ast::struct_layout::leaf_signal;
use volt_ast::{ItemKind, SourceFile, StmtKind};
use volt_ir::{Design, Interp, Layout, UnbuiltReason};
use volt_sv_emit::ir_shadow::ModuleNote;
use volt_sv_emit::Sig;

/// Bir karşılaştırmanın sonucu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Class {
    Agree,
    /// (a), bilinen: #443.
    KnownArrayReg443,
    /// (a), bilinmeyen.
    Differs,
    /// (b): IR'de var, üreticinin tablosunda yok.
    NotInEmitter,
}

/// Bir sinyalin (ya da struct yaprağının) karşılaştırması.
#[derive(Debug, Clone)]
pub struct Finding {
    pub module: String,
    /// Üreticideki ad (struct'ta yaprağın adı).
    pub name: String,
    pub class: Class,
    /// IR: (genişlik, işaretli).
    pub ir: (u32, bool),
    pub emitter: Option<(u32, bool)>,
}

impl Finding {
    pub fn line(&self) -> String {
        let (w, s) = self.ir;
        let emitter = match self.emitter {
            Some((w, s)) => format!("{w} bit{}", if s { " işaretli" } else { "" }),
            None => "yok".into(),
        };
        format!(
            "{}.{}: IR {w} bit{}, üretici {emitter}",
            self.module,
            self.name,
            if s { " işaretli" } else { "" }
        )
    }
}

/// Bir birimin gölge sonucu.
#[derive(Debug, Default)]
pub struct UnitReport {
    pub findings: Vec<Finding>,
    /// Üreticiye özgü adlar, türe göre.
    pub emitter_only: BTreeMap<&'static str, Vec<String>>,
    /// (b): üreticide var, IR kuramadı (neden).
    pub unbuilt_in_emitter: Vec<(String, UnbuiltReason)>,
    /// Kurulamayan ve üreticide de olmayan bildirim (neden).
    pub unbuilt_elsewhere: Vec<(String, UnbuiltReason)>,
    /// Özgün modülde bildirilmiş, üreticide var, IR'de yok: kurucunun hatası.
    pub missed: Vec<String>,
    /// Üreticide var; ne özgün modülde, ne reset adı, ne fn açılımı.
    pub unknown_emitter: Vec<String>,
    /// IR'de olup üreticinin yazmadığı modül ya da tersi.
    pub module_mismatch: Vec<String>,
}

pub const RESET_PORT: &str = "otomatik reset portu";
pub const RESET_STAGE: &str = "reset zinciri aşaması";
pub const EXPANSION: &str = "fn açılımı";

/// IR'nin bir sinyalinden üreticide beklenen ad ve (genişlik, işaret);
/// struct yaprak yaprak. Dizi register'ı için elemanın (genişlik, işaret)'i.
struct Expected {
    name: String,
    ir: (u32, bool),
    unpacked_elem: Option<(u32, bool)>,
}

fn sig_of(design: &Design, enc: volt_ir::EncodingId) -> (u32, bool) {
    let e = design.encoding(enc).expect("kodlama tabloda");
    (e.width, e.interp == Interp::TwosComplement)
}

fn expected(
    design: &Design,
    name: &str,
    enc: volt_ir::EncodingId,
    path: &mut Vec<String>,
    out: &mut Vec<Expected>,
) {
    let e = design.encoding(enc).expect("kodlama tabloda");
    match &e.layout {
        Layout::PackedStruct(slots) => {
            for slot in slots {
                path.push(slot.name.clone());
                expected(design, name, slot.encoding, path, out);
                path.pop();
            }
        }
        layout => {
            let leaf = if path.is_empty() {
                name.to_string()
            } else {
                leaf_signal(name, path)
            };
            let unpacked_elem = match layout {
                Layout::UnpackedArray { elem, .. } => Some(sig_of(design, *elem)),
                _ => None,
            };
            out.push(Expected {
                name: leaf,
                ir: sig_of(design, enc),
                unpacked_elem,
            });
        }
    }
}

/// Birimin fn adları (açılımın telleri `<fn>_<n>...` adını taşır, ADR-0081).
fn fn_names(ast: &SourceFile) -> Vec<String> {
    ast.items
        .iter()
        .filter_map(|&i| match &ast.items_arena[i].kind {
            ItemKind::Fn(f) => Some(f.name.text.clone()),
            _ => None,
        })
        .collect()
}

/// Özgün AST'de modülün bildirdiği adlar (port, wire, reg, let).
fn declared(ast: &SourceFile) -> HashMap<String, HashSet<String>> {
    let mut out: HashMap<String, HashSet<String>> = HashMap::new();
    for &item in &ast.items {
        let ItemKind::Module(m) = &ast.items_arena[item].kind else {
            continue;
        };
        let names = out.entry(m.name.text.clone()).or_default();
        names.extend(m.ports.iter().map(|p| p.name.text.clone()));
        for &s in &m.body {
            match &ast.stmts[s].kind {
                StmtKind::Wire(w) => names.insert(w.name.text.clone()),
                StmtKind::Reg(r) => names.insert(r.name.text.clone()),
                StmtKind::Let(l) => names.insert(l.name.text.clone()),
                _ => continue,
            };
        }
    }
    out
}

/// Birimi karşılaştırır: `ast` özgün AST (kurucunun girdisi), `built`
/// kurucunun sonucu, `notes` üreticinin bu birimde yazdığı modüller.
pub fn compare(ast: &SourceFile, built: &volt_ir::Built, notes: &[ModuleNote]) -> UnitReport {
    let mut r = UnitReport::default();
    let design = &built.design;
    let declared = declared(ast);
    let fns = fn_names(ast);
    let by_name: HashMap<&str, &ModuleNote> =
        notes.iter().map(|n| (n.module.as_str(), n)).collect();
    for m in &design.modules {
        if !by_name.contains_key(m.name.as_str()) {
            r.module_mismatch
                .push(format!("{}: IR'de var, üretici yazmadı", m.name));
        }
    }
    for note in notes {
        let Some(m) = design.module(&note.module) else {
            r.module_mismatch
                .push(format!("{}: üretici yazdı, IR'de yok", note.module));
            continue;
        };
        let symbols: HashMap<&str, Sig> =
            note.symbols.iter().map(|(n, s)| (n.as_str(), *s)).collect();
        let mut matched: HashSet<String> = HashSet::new();
        let mut want = Vec::new();
        for s in &m.signals {
            expected(design, &s.src_name, s.encoding, &mut Vec::new(), &mut want);
        }
        for w in want {
            let emitter = symbols.get(w.name.as_str()).map(|s| (s.width, s.signed));
            let class = match emitter {
                None => Class::NotInEmitter,
                Some(e) if e == w.ir => Class::Agree,
                Some(e) if Some(e) == w.unpacked_elem => Class::KnownArrayReg443,
                Some(_) => Class::Differs,
            };
            matched.insert(w.name.clone());
            r.findings.push(Finding {
                module: m.name.clone(),
                name: w.name,
                class,
                ir: w.ir,
                emitter,
            });
        }
        let unbuilt: HashMap<&str, UnbuiltReason> = built
            .unbuilt
            .iter()
            .filter(|u| u.module == m.name)
            .map(|u| (u.name.as_str(), u.reason))
            .collect();
        let empty = HashSet::new();
        let declared_here = declared.get(&m.name).unwrap_or(&empty);
        for (name, _) in &note.symbols {
            if matched.contains(name) {
                continue;
            }
            let at = format!("{}.{name}", m.name);
            if note.reset_ports.contains(name) {
                r.emitter_only.entry(RESET_PORT).or_default().push(at);
            } else if note.reset_stages.contains(name) {
                r.emitter_only.entry(RESET_STAGE).or_default().push(at);
            } else if let Some(&reason) = unbuilt.get(name.as_str()).or_else(|| {
                // Kurulamayan struct sinyalinin yaprağı (`s` → `s_a`).
                unbuilt
                    .iter()
                    .find(|(u, _)| name.starts_with(&format!("{u}_")))
                    .map(|(_, reason)| reason)
            }) {
                r.unbuilt_in_emitter.push((at, reason));
            } else if declared_here.contains(name) {
                r.missed.push(at);
            } else if fns.iter().any(|f| name.starts_with(&format!("{f}_"))) {
                r.emitter_only.entry(EXPANSION).or_default().push(at);
            } else {
                r.unknown_emitter.push(at);
            }
        }
        for (name, &reason) in &unbuilt {
            if !symbols.contains_key(name) {
                r.unbuilt_elsewhere
                    .push((format!("{}.{name}", m.name), reason));
            }
        }
    }
    r
}
