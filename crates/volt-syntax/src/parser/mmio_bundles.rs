//! `@mmio` modüllerinin AXI4-Lite bundle'ları: birimde bir kez (ADR-0044
//! §3, ADR-0191; #220, #244).
//!
//! Üretilen `@mmio` modülünün bus portları beş bundle tipindedir. Birimde
//! aynı adlı bir öğe yoksa bundle ilk `@mmio` modülünün sentetik kaynağında
//! üretilir; sonraki modüller onu kullanır. Öğe üretilen bundle'ın
//! kendisiyse (generic olmayan `struct port`; alanları aynı ad, yön ve
//! tipte, domain'siz; sıra serbest) üretilen modül onu kullanır. Değilse
//! kullanıcının öğesi birimde bir kez E1003 alır ve bundle iç adla
//! üretilir: üretilen kodda kaskad tanı çıkmaz.
//!
//! Port tipinin adı sentetik dosyada yazılır, tanımı başka bir dosyada
//! olabilir (kullanıcının dosyası ya da önceki modülün sentetik kaynağı).
//! Bundle düzleştirmesi adı yazıldığı dosyanın kapsamında çözer (#139):
//! sentetik dosyanın kapsamına tanımın dosyası eklenir.

use std::fmt::Write as _;

use volt_ast::visibility::item_name;
use volt_ast::{ItemKind, PortDir};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};
use volt_span::{FileId, Span};

use super::mmio::FieldTy;
use super::Parser;

/// Çakışmada üretilen bundle'ın iç adının öneki (`__VoltMmioAxiWriteAddr`).
const INTERNAL: &str = "__VoltMmio";

/// Bundle alanı: yön, ad, tip.
type Field = (PortDir, &'static str, FieldTy);

/// AXI4-Lite kanal bundle'ları (`examples/axi4lite_slave.volt` ile aynı
/// tanım): üretilen modüldeki port adı, bundle adı, alanlar.
const AXI_BUNDLES: &[(&str, &str, &[Field])] = &[
    (
        "aw",
        "AxiWriteAddr",
        &[
            (PortDir::Out, "addr", FieldTy::UInt(32)),
            (PortDir::Out, "prot", FieldTy::UInt(3)),
            (PortDir::Out, "valid", FieldTy::Bool),
            (PortDir::In, "ready", FieldTy::Bool),
        ],
    ),
    (
        "w",
        "AxiWriteData",
        &[
            (PortDir::Out, "data", FieldTy::UInt(32)),
            (PortDir::Out, "strb", FieldTy::UInt(4)),
            (PortDir::Out, "valid", FieldTy::Bool),
            (PortDir::In, "ready", FieldTy::Bool),
        ],
    ),
    (
        "b",
        "AxiWriteResp",
        &[
            (PortDir::In, "resp", FieldTy::UInt(2)),
            (PortDir::In, "valid", FieldTy::Bool),
            (PortDir::Out, "ready", FieldTy::Bool),
        ],
    ),
    (
        "ar",
        "AxiReadAddr",
        &[
            (PortDir::Out, "addr", FieldTy::UInt(32)),
            (PortDir::Out, "prot", FieldTy::UInt(3)),
            (PortDir::Out, "valid", FieldTy::Bool),
            (PortDir::In, "ready", FieldTy::Bool),
        ],
    ),
    (
        "r",
        "AxiReadData",
        &[
            (PortDir::In, "data", FieldTy::UInt(32)),
            (PortDir::In, "resp", FieldTy::UInt(2)),
            (PortDir::In, "valid", FieldTy::Bool),
            (PortDir::Out, "ready", FieldTy::Bool),
        ],
    ),
];

fn dir_word(dir: PortDir) -> &'static str {
    match dir {
        PortDir::In => "in",
        _ => "out",
    }
}

/// Birimde bir bundle'ın durumu.
pub(super) struct Bundle {
    /// Üretilen modüldeki port adı (`aw`).
    port: &'static str,
    /// Birimdeki adı (`AxiWriteAddr`).
    name: &'static str,
    fields: &'static [Field],
    /// Üretilen metinde port tipinin adı: birimdeki ad, çakışmada iç ad.
    ty_name: String,
    /// Tanımın dosyası; `None`: sıradaki modülün metninde üretilir.
    def: Option<FileId>,
    /// Henüz bildirilmemiş çakışma: kullanıcının öğesinin adı.
    clash: Option<Span>,
}

impl Bundle {
    /// `out addr : u32, out prot : u3, ...` (yardım satırı).
    fn field_list(&self) -> String {
        self.fields
            .iter()
            .map(|&(dir, name, ty)| format!("{} {name} : {}", dir_word(dir), ty.volt()))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Bundle tanımları (yalnız bu modülün metninde üretilecekler) ve
/// `__VoltMmio`'nun bus portları.
pub(super) fn render_bundles(s: &mut String, bundles: &[Bundle]) {
    for b in bundles.iter().filter(|b| b.def.is_none()) {
        let _ = write!(s, "\npub struct port {} {{\n", b.ty_name);
        for &(dir, name, ty) in b.fields {
            let _ = writeln!(s, "    {:<3} {name:<5} : {}", dir_word(dir), ty.volt());
        }
        s.push_str("}\n");
    }
}

/// `in  aw : AxiWriteAddr` ... satırları.
pub(super) fn render_ports(s: &mut String, bundles: &[Bundle]) {
    for b in bundles {
        let _ = writeln!(s, "    in  {:<2} : {}", b.port, b.ty_name);
    }
}

impl Parser<'_> {
    /// Birimin beş bundle'ı: kullanıcının aynı adlı öğesine göre.
    pub(super) fn unit_bundles(&self) -> Vec<Bundle> {
        AXI_BUNDLES
            .iter()
            .map(|&(port, name, fields)| {
                let found = self.ast.items.iter().find_map(|&i| {
                    let item = &self.ast.items_arena[i];
                    item_name(&item.kind)
                        .filter(|n| n.text == name)
                        .map(|n| (item, n.span))
                });
                let (def, clash) = match found {
                    None => (None, None),
                    Some((item, _)) if self.is_bundle(&item.kind, fields) => {
                        (Some(item.span.file), None)
                    }
                    Some((_, span)) => (None, Some(span)),
                };
                let ty_name = if clash.is_some() {
                    format!("{INTERNAL}{name}")
                } else {
                    name.to_string()
                };
                Bundle {
                    port,
                    name,
                    fields,
                    ty_name,
                    def,
                    clash,
                }
            })
            .collect()
    }

    /// Öğe üretilen bundle'ın kendisi mi: generic olmayan `struct port`,
    /// her alan bir kez, aynı yön ve tipte, domain'siz.
    fn is_bundle(&self, kind: &ItemKind, fields: &[Field]) -> bool {
        let ItemKind::Struct(s) = kind else {
            return false;
        };
        s.is_port
            && s.generics.is_empty()
            && s.fields.len() == fields.len()
            && fields.iter().all(|&(dir, name, ty)| {
                s.fields.iter().any(|f| {
                    f.name.text == name
                        && f.direction == Some(dir)
                        && f.domain.is_none()
                        && self.field_ty(f.ty) == Some(ty)
                })
            })
    }

    /// Kullanıcının üretilen bundle olmayan öğesi: birimde bir kez E1003,
    /// birincil etiket öğenin adında. `at`: onu isteyen `@mmio` niteliği.
    pub(super) fn report_bundle_clashes(&mut self, bundles: &mut [Bundle], module: &str, at: Span) {
        for b in bundles.iter_mut() {
            let Some(span) = b.clash.take() else {
                continue;
            };
            let (name, fields) = (b.name, b.field_list());
            // Desugar geçidi kaskad penceresini kullanmaz (push_diag, #206).
            self.push_diag(
                Diagnostic::error(
                    ErrorCode::E1003,
                    lstr!(en: "'{name}' is already defined, but it is not the AXI4-Lite bundle that the @mmio module '{module}' uses";
                          tr: "'{name}' zaten tanımlı, ama '{module}' @mmio modülünün kullandığı AXI4-Lite bundle'ı değil"),
                    LabeledSpan::primary(
                        span,
                        lstr!(en: "not the AXI4-Lite bundle '{name}'"; tr: "AXI4-Lite bundle'ı '{name}' değil"),
                    ),
                    lstr!(en: "rename it, or declare it as the bundle: pub struct port {name} with the fields {fields}";
                          tr: "yeniden adlandırın ya da bundle olarak bildirin: {fields} alanlarıyla pub struct port {name}"),
                )
                .with_secondary(
                    at,
                    lstr!(en: "'{module}' has a bus port of type '{name}'"; tr: "'{module}' modülünün '{name}' tipinde bir bus portu var"),
                )
                .with_note(
                    NoteKind::Reason,
                    lstr!(en: "an @mmio module uses the bundle of this name when the unit declares it, and generates it otherwise; a unit has one item of each name";
                          tr: "@mmio modülü birim bu adda bir bundle bildiriyorsa onu kullanır, bildirmiyorsa üretir; birimde her addan bir öğe vardır"),
                ),
            );
        }
    }

    /// `file`: bu modülün sentetik kaynağı. Orada üretilen bundle'ın tanımı
    /// artık o dosyadadır; başka dosyada tanımlı olanlar o dosyanın
    /// kapsamına eklenir.
    pub(super) fn place_bundles(&mut self, bundles: &mut [Bundle], file: FileId) {
        let mut scope = self
            .ast
            .file_scopes
            .as_mut()
            .map(|scopes| scopes.entry(file).or_default());
        for b in bundles.iter_mut() {
            match b.def {
                None => b.def = Some(file),
                Some(def) => {
                    if let Some(scope) = scope.as_mut() {
                        scope.visible.insert(b.ty_name.clone(), def);
                    }
                }
            }
        }
    }
}
