//! Kurucu: derleme biriminin AST'sinden ve anlamsal analizin sonucundan
//! IR'nin bildirimlerini kurar (RTL IR Aşama 2, ADR-0186).
//!
//! Kurucu hesap yapmaz, okur (tasarım notu §3.3'ün riski): tip tanım
//! tablosundan (`def_types`), genişlik ve işaret tip denetiminin tek
//! kaynaklarından (`TypeArena::bit_width`, `TypeArena::is_signed`, ADR-0137
//! §1), enum kodları tip denetiminin `enum_layout` sonucundan (`enum_codes`),
//! struct alanlarının yuvaları `struct_layout::layout`'tan gelir; o
//! fonksiyonun istediği genişlik sabitleri tip denetiminin sabit tablosundan
//! (`consts`, ADR-0171) okunur, değerlendirilmez. Tablo bir değeri
//! vermiyorsa bildirim kurulmaz ve nedeniyle [`Unbuilt`]'e yazılır.

use std::collections::HashMap;

use volt_ast::struct_layout;
use volt_ast::trit_code;
use volt_ast::{Idx, Item, ItemKind, ModuleDecl, Name, SourceFile, StmtKind};
use volt_hir::resolve::DefId;
use volt_hir::ty::{Ty, TypeId};
use volt_hir::{AnalysisResult, ConstValue};

use crate::{
    Design, Dir, Encoding, EncodingId, EnumDef, EnumId, FieldSlot, Interp, Layout, Module, Origin,
    ResetPolarity, ResetSpec, ResetSync, Signal, SignalKind, StructDef, StructId, ValueSet,
    ValueSetId,
};

/// Kurucunun sonucu: tasarım ve kurulamayan bildirimler.
#[derive(Debug, Clone, Default)]
pub struct Built {
    pub design: Design,
    pub unbuilt: Vec<Unbuilt>,
}

/// Kurulamayan bir bildirim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unbuilt {
    pub module: String,
    pub name: String,
    pub span: volt_span::Span,
    pub reason: UnbuiltReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnbuiltReason {
    /// Tip denetiminin tanım tablosunda tipi yok (ya da tip hata).
    NoType,
    /// Tipi bir sinyalin değil: örnek, demet, primitif.
    NotASignal,
    /// Enum ya da struct düzeni tabloda yok (düzen geçersiz ya da sabit
    /// tabloda değil).
    NoLayout,
}

/// Birimin IR'sini kurar. `ast` analizin girdisidir; `analysis` onun
/// `analyze_unit` sonucu (ad çözümü, tip denetimi, saat alanı).
pub fn build(ast: &SourceFile, analysis: &AnalysisResult) -> Built {
    let mut b = Builder {
        ast,
        an: analysis,
        out: Built::default(),
        value_sets: HashMap::new(),
        encodings: HashMap::new(),
        enums: HashMap::new(),
        structs: HashMap::new(),
    };
    for &item in &ast.items {
        if let ItemKind::Module(m) = &ast.items_arena[item].kind {
            // Örneklenmemiş generic şablon (ADR-0111): parametrelerinin
            // değeri yok, tasarımın bir modülü değil.
            if m.generics.is_empty() {
                b.module(m);
            }
        }
    }
    b.out
}

struct Builder<'a> {
    ast: &'a SourceFile,
    an: &'a AnalysisResult,
    out: Built,
    value_sets: HashMap<ValueSet, ValueSetId>,
    encodings: HashMap<Encoding, EncodingId>,
    /// Tip denetiminin enum kimliği (`DefId.0`) → IR'deki tanım.
    enums: HashMap<u32, EnumId>,
    /// Tip denetiminin struct kimliği → IR'deki tanım ve alan yuvaları.
    structs: HashMap<u32, (StructId, Vec<FieldSlot>)>,
}

impl<'a> Builder<'a> {
    fn module(&mut self, m: &ModuleDecl) {
        let name = m.name.text.clone();
        let mut signals = Vec::new();
        for (position, port) in m.ports.iter().enumerate() {
            let kind = SignalKind::Port {
                dir: match port.direction {
                    volt_ast::PortDir::In => Dir::In,
                    volt_ast::PortDir::Out => Dir::Out,
                    volt_ast::PortDir::InOut => Dir::InOut,
                    volt_ast::PortDir::OpenDrain => Dir::OpenDrain,
                },
                position: position as u32,
            };
            if let Some(s) = self.signal(&name, &port.name, kind) {
                signals.push(s);
            }
        }
        for &stmt in &m.body {
            let (decl_name, kind) = match &self.ast.stmts[stmt].kind {
                StmtKind::Wire(w) => (&w.name, SignalKind::Wire),
                StmtKind::Reg(r) => (&r.name, SignalKind::Reg),
                StmtKind::Let(l) => (&l.name, SignalKind::Let),
                _ => continue,
            };
            if let Some(s) = self.signal(&name, decl_name, kind) {
                signals.push(s);
            }
        }
        self.out.design.modules.push(Module {
            name,
            signals,
            origin: Origin { span: m.name.span },
        });
    }

    fn signal(&mut self, module: &str, name: &Name, kind: SignalKind) -> Option<Signal> {
        let ty = self
            .an
            .resolve
            .decl_spans
            .get(&name.span)
            .and_then(|def| self.an.typeck.def_types.get(def).copied());
        // Dizi tipli register paketsiz dizidir (ADR-0035); dizinin elemanı
        // ve öteki her dizi paketlidir (ADR-0056).
        let unpacked = kind == SignalKind::Reg;
        let lowered = match ty {
            Some(ty) => self.lower(ty, unpacked),
            None => Err(UnbuiltReason::NoType),
        };
        match lowered {
            Ok((value_set, encoding)) => Some(Signal {
                src_name: name.text.clone(),
                value_set,
                encoding,
                kind,
                origin: Origin { span: name.span },
            }),
            Err(reason) => {
                self.out.unbuilt.push(Unbuilt {
                    module: module.to_string(),
                    name: name.text.clone(),
                    span: name.span,
                    reason,
                });
                None
            }
        }
    }

    /// Tip denetiminin tipinden değer kümesi ve kodlama. `unpacked`: dizi
    /// ise paketsiz (yalnız en dış düzey).
    fn lower(
        &mut self,
        ty: TypeId,
        unpacked: bool,
    ) -> Result<(ValueSetId, EncodingId), UnbuiltReason> {
        let an = self.an;
        let types = &an.typeck.types;
        let int = |width: Option<u16>| width.map(u32::from).ok_or(UnbuiltReason::NoType);
        let (value_set, layout) = match types.ty(ty).clone() {
            Ty::Bool => (ValueSet::Bool, Layout::Plain),
            Ty::Clock => (ValueSet::Clock, Layout::Plain),
            Ty::Reset { spec } => (ValueSet::Reset(spec.map(reset_spec)), Layout::Plain),
            Ty::Trit => (
                ValueSet::Trit,
                Layout::TritCodes {
                    pos: trit_code::POS,
                    zero: trit_code::ZERO,
                    neg: trit_code::NEG,
                },
            ),
            // Esnek aralık doğal genişliğindeki somut tipidir
            // (`TypeArena::concrete`; `width_of` onu verir).
            Ty::UInt { .. } | Ty::UIntFlex { .. } => (
                ValueSet::UInt {
                    width: int(types.width_of(ty))?,
                },
                Layout::Plain,
            ),
            Ty::SInt { .. } | Ty::SIntFlex { .. } => (
                ValueSet::SInt {
                    width: int(types.width_of(ty))?,
                },
                Layout::Plain,
            ),
            Ty::Bits { .. } => (
                ValueSet::Bits {
                    width: int(types.width_of(ty))?,
                },
                Layout::Plain,
            ),
            // `Delayed<T, N>` tip düzeyinde silinir (ADR-0037).
            Ty::Delayed { inner, .. } => return self.lower(inner, unpacked),
            Ty::Enum(e) => {
                let id = self.enum_def(e.0)?;
                (ValueSet::Enum(id), Layout::EnumCodes(id))
            }
            Ty::Struct(s) => {
                let (id, slots) = self.struct_def(s.0)?;
                (ValueSet::Struct(id), Layout::PackedStruct(slots))
            }
            Ty::Array { elem, len } => {
                let (elem_set, elem_enc) = self.lower(elem, false)?;
                let layout = if unpacked {
                    Layout::UnpackedArray {
                        elem: elem_enc,
                        len,
                    }
                } else {
                    Layout::PackedArray {
                        elem: elem_enc,
                        len,
                    }
                };
                (
                    ValueSet::Array {
                        elem: elem_set,
                        len,
                    },
                    layout,
                )
            }
            Ty::Tuple(_) | Ty::Instance(_) | Ty::Builtin { .. } | Ty::IntLit => {
                return Err(UnbuiltReason::NotASignal)
            }
            Ty::Error => return Err(UnbuiltReason::NoType),
        };
        let width = types.bit_width(ty).ok_or(UnbuiltReason::NoLayout)?;
        let interp = if types.is_signed(ty) {
            Interp::TwosComplement
        } else {
            Interp::Unsigned
        };
        let encoding = Encoding {
            width,
            interp,
            layout,
        };
        Ok((
            self.intern_value_set(value_set),
            self.intern_encoding(encoding),
        ))
    }

    fn intern_value_set(&mut self, v: ValueSet) -> ValueSetId {
        let sets = &mut self.out.design.value_sets;
        *self.value_sets.entry(v.clone()).or_insert_with(|| {
            sets.push(v);
            ValueSetId(sets.len() as u32 - 1)
        })
    }

    fn intern_encoding(&mut self, e: Encoding) -> EncodingId {
        let encs = &mut self.out.design.encodings;
        *self.encodings.entry(e.clone()).or_insert_with(|| {
            encs.push(e);
            EncodingId(encs.len() as u32 - 1)
        })
    }

    /// Öğe tanımının AST öğesi.
    fn item(&self, def: u32) -> Option<&'a Item> {
        let (ast, an) = (self.ast, self.an);
        let idx: Idx<Item> = *an.resolve.item_of_def.get(&DefId(def))?;
        Some(&ast.items_arena[idx])
    }

    fn enum_def(&mut self, def: u32) -> Result<EnumId, UnbuiltReason> {
        if let Some(&id) = self.enums.get(&def) {
            return Ok(id);
        }
        let Some(ItemKind::Enum(decl)) = self.item(def).map(|i| &i.kind) else {
            return Err(UnbuiltReason::NoLayout);
        };
        let codes = self
            .an
            .typeck
            .enum_codes
            .get(&decl.name.span)
            .cloned()
            .ok_or(UnbuiltReason::NoLayout)?;
        let name = decl.name.text.clone();
        let enums = &mut self.out.design.enums;
        enums.push(EnumDef { name, codes });
        let id = EnumId(enums.len() as u32 - 1);
        self.enums.insert(def, id);
        Ok(id)
    }

    fn struct_def(&mut self, def: u32) -> Result<(StructId, Vec<FieldSlot>), UnbuiltReason> {
        if let Some(found) = self.structs.get(&def) {
            return Ok(found.clone());
        }
        let ast = self.ast;
        let Some(ItemKind::Struct(decl)) = self.item(def).map(|i| &i.kind) else {
            return Err(UnbuiltReason::NoLayout);
        };
        let an = self.an;
        let consts = &an.typeck.consts;
        let layout = struct_layout::layout(ast, decl, &mut |e| match consts.get(&e) {
            Some(ConstValue::Int(n)) => Some(*n),
            _ => None,
        })
        .map_err(|_| UnbuiltReason::NoLayout)?;
        let fields = an
            .typeck
            .types
            .struct_fields(volt_hir::ty::StructId(def))
            .ok_or(UnbuiltReason::NoLayout)?
            .to_vec();
        let mut slots = Vec::new();
        let mut defs = Vec::new();
        for (name, ty) in fields {
            let (set, encoding) = self.lower(ty, false)?;
            let (lsb, _) = layout
                .field_bits(std::slice::from_ref(&name))
                .ok_or(UnbuiltReason::NoLayout)?;
            slots.push(FieldSlot {
                name: name.clone(),
                lsb,
                encoding,
            });
            defs.push((name, set));
        }
        let structs = &mut self.out.design.structs;
        structs.push(StructDef {
            name: decl.name.text.clone(),
            fields: defs,
        });
        let id = StructId(structs.len() as u32 - 1);
        self.structs.insert(def, (id, slots.clone()));
        Ok((id, slots))
    }
}

fn reset_spec(spec: volt_hir::ty::ResetSpec) -> ResetSpec {
    ResetSpec {
        sync: match spec.sync {
            volt_hir::ty::ResetSync::Sync => ResetSync::Sync,
            volt_hir::ty::ResetSync::Async => ResetSync::Async,
            volt_hir::ty::ResetSync::None => ResetSync::None,
        },
        polarity: match spec.polarity {
            volt_hir::ty::ResetPolarity::ActiveHigh => ResetPolarity::ActiveHigh,
            volt_hir::ty::ResetPolarity::ActiveLow => ResetPolarity::ActiveLow,
        },
    }
}
