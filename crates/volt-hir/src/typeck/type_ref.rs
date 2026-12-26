//! AST tip referansı → arena tipi (type-inference.md §1): yerleşik
//! tipler, `bits<N>`/`uint<N>`/`sint<N>` (ADR-0041), diziler, demetler,
//! struct/enum adları ve tip takma adları.

use volt_ast::{Expr, Idx, ItemKind, TypeRef, TypeRefKind};

use super::TypeChecker;
use crate::consteval::{MAX_ARRAY_LEN, MAX_WIDTH};
use crate::resolve::{widened_int_width, DefKind};
use crate::ty::{EnumId, StructId, Ty, TypeId};

// Tip denetimi genişliği `u16` tutar (`Ty::Bits { width }` ve
// kardeşleri); sınır o gösterimin en büyüğüdür, ikisi ayrışamaz (#418).
// Aşağıdaki `n as u16` dönüşümleri buna dayanır.
const _: () = assert!(MAX_WIDTH == u16::MAX as u32);

impl TypeChecker<'_, '_> {
    /// AST tip referansı → arena tipi. Aralık dışı genişlik E2025'tir
    /// (`resolve_sized`); modül düzeyi bildirimlerinkini
    /// check_type_positions önceden verir ve tanı bir kez yazılır.
    pub(super) fn resolve_type_ref(&mut self, ty_idx: Idx<TypeRef>) -> TypeId {
        // Blok içi `for`'un gövdesinde genişliği ya da uzunluğu döngü
        // değişkenini okuyan tip E2021'dir (ADR-0172); önbelleğe girmez,
        // her yinelemede aynı tanı katlanır.
        if let Some((def, at)) = self.loop_var_in_type(ty_idx) {
            self.loop_dependent_size(def, at);
            return self.types.error();
        }
        if let Some(&cached) = self.type_ref_cache.get(&ty_idx) {
            return cached;
        }
        let ty = self.resolve_type_ref_uncached(ty_idx);
        self.type_ref_cache.insert(ty_idx, ty);
        ty
    }

    fn resolve_type_ref_uncached(&mut self, ty_idx: Idx<TypeRef>) -> TypeId {
        let ast = self.ast;
        match &ast.types[ty_idx].kind {
            TypeRefKind::Bool => self.types.bool_ty(),
            TypeRefKind::Clock => self.types.intern(Ty::Clock),
            TypeRefKind::Reset(spec) => {
                let spec = spec.map(Into::into);
                self.types.intern(Ty::Reset { spec })
            }
            TypeRefKind::UInt(w) => self.types.intern(Ty::UInt {
                width: u16::from(*w),
            }),
            TypeRefKind::SInt(w) => self.types.intern(Ty::SInt {
                width: u16::from(*w),
            }),
            TypeRefKind::Trit => self.types.intern(Ty::Trit),
            // `bits<N>` / `uint<N>` / `sint<N>` (ADR-0041): genişlik sabiti
            // aynı yoldan çözülür; geçersiz genişlik tanısı consteval'de.
            kind @ (TypeRefKind::Bits(e) | TypeRefKind::UIntN(e) | TypeRefKind::SIntN(e)) => {
                self.resolve_sized(kind, *e)
            }
            TypeRefKind::Array { elem, len } => {
                let elem_ty = self.resolve_type_ref(*elem);
                match self.try_const_eval(*len) {
                    Some(n) if (0..=MAX_ARRAY_LEN as i128).contains(&n) => {
                        self.types.intern(Ty::Array {
                            elem: elem_ty,
                            len: n as u32,
                        })
                    }
                    _ => self.types.error(),
                }
            }
            TypeRefKind::Tuple(items) => {
                let tys: Vec<TypeId> = items.iter().map(|&t| self.resolve_type_ref(t)).collect();
                self.types.intern(Ty::Tuple(tys))
            }
            TypeRefKind::Path { path, .. } => {
                if path.segments.len() == 1 {
                    if let Some(ty) = self.widened_int(ty_idx, &path.segments[0].text) {
                        return ty;
                    }
                }
                self.resolve_named_type(ty_idx)
            }
            TypeRefKind::Error => self.types.error(),
        }
    }

    /// Sabit genişlikli aile: genişlik `1..=MAX_WIDTH` aralığında bir
    /// derleme zamanı sabiti olmalı. Değeri bilinen ama aralık dışı
    /// genişlik E2025'tir (ifade başına bir kez; modül düzeyi bildirimleri
    /// `check_type_positions` önceden raporlar, takma ad hedefi, blok içi
    /// `let` ve fonksiyon imzası burada raporlanır, #418). Sabit olmayan
    /// genişlik (çözülmemiş generic parametre) sessiz Error'dır.
    fn resolve_sized(&mut self, kind: &TypeRefKind, width: Idx<Expr>) -> TypeId {
        match self.try_const_eval(width) {
            Some(n) if (1..=i128::from(MAX_WIDTH)).contains(&n) => {
                let width = n as u16;
                let ty = match kind {
                    TypeRefKind::UIntN(_) => Ty::UInt { width },
                    TypeRefKind::SIntN(_) => Ty::SInt { width },
                    TypeRefKind::Bits(_) => Ty::Bits { width },
                    TypeRefKind::Bool
                    | TypeRefKind::Clock
                    | TypeRefKind::Reset(_)
                    | TypeRefKind::UInt(_)
                    | TypeRefKind::SInt(_)
                    | TypeRefKind::Trit
                    | TypeRefKind::Array { .. }
                    | TypeRefKind::Tuple(_)
                    | TypeRefKind::Path { .. }
                    | TypeRefKind::Error => {
                        unreachable!("resolve_sized yalnız bits/uint/sint<N> ile çağrılır")
                    }
                };
                self.types.intern(ty)
            }
            Some(_) => {
                let _ = self.ev.eval_type_arg(width);
                self.types.error()
            }
            None => self.types.error(),
        }
    }

    /// `u9`, `i33` gibi genişletilmiş tam sayı aileleri (parser Path verir).
    /// Genişliği geçersiz ad (`u0`) E2025'tir (#780).
    fn widened_int(&mut self, ty_idx: Idx<TypeRef>, name: &str) -> Option<TypeId> {
        let Some((width, signed)) = widened_int_width(name)? else {
            self.ev.check_int_name(ty_idx);
            return Some(self.types.error());
        };
        let width = width as u16;
        Some(if signed {
            self.types.intern(Ty::SInt { width })
        } else {
            self.types.intern(Ty::UInt { width })
        })
    }

    /// Tip referansı `Trit` mi: `Trit`'in kendisi ya da ona çözülen bir
    /// takma ad zinciri (`type V = W`, `type W = Trit`). Tipi kurmaz, yalnız
    /// çözücünün bağladığı takma adları hedefine kadar izler. Zincir
    /// birimdeki öğelerden uzun olamaz: kendine dönen zincir (takma ad
    /// döngüsü) bu sınırda biter ve Trit değildir.
    pub(super) fn declared_trit(&self, mut ty_idx: Idx<TypeRef>) -> bool {
        for _ in 0..=self.ast.items_arena.len() {
            match &self.ast.types[ty_idx].kind {
                TypeRefKind::Trit => return true,
                TypeRefKind::Path { .. } => {}
                TypeRefKind::Bool
                | TypeRefKind::Clock
                | TypeRefKind::Reset(_)
                | TypeRefKind::UInt(_)
                | TypeRefKind::SInt(_)
                | TypeRefKind::Bits(_)
                | TypeRefKind::UIntN(_)
                | TypeRefKind::SIntN(_)
                | TypeRefKind::Array { .. }
                | TypeRefKind::Tuple(_)
                | TypeRefKind::Error => return false,
            }
            let Some(&def) = self.res.type_resolutions.get(&ty_idx) else {
                return false;
            };
            let Some(&item_idx) = self.res.item_of_def.get(&def) else {
                return false;
            };
            let ItemKind::TypeAlias(alias) = &self.ast.items_arena[item_idx].kind else {
                return false;
            };
            ty_idx = alias.target;
        }
        false
    }

    fn resolve_named_type(&mut self, ty_idx: Idx<TypeRef>) -> TypeId {
        let ast = self.ast;
        let Some(&def) = self.res.type_resolutions.get(&ty_idx) else {
            return self.types.error();
        };
        match self.res.def_kind(def) {
            DefKind::Struct => self.types.intern(Ty::Struct(StructId(def.0))),
            DefKind::Enum => self.enum_used(EnumId(def.0)),
            DefKind::TypeAlias => {
                if self.alias_stack.contains(&def) {
                    return self.types.error();
                }
                let Some(&item_idx) = self.res.item_of_def.get(&def) else {
                    return self.types.error();
                };
                let ItemKind::TypeAlias(alias) = &ast.items_arena[item_idx].kind else {
                    return self.types.error();
                };
                self.alias_stack.push(def);
                let ty = self.resolve_type_ref(alias.target);
                self.alias_stack.pop();
                ty
            }
            // Tip olmayan tanım: tanısı isim çözümlemede.
            DefKind::Module
            | DefKind::Domain
            | DefKind::Function
            | DefKind::EnumVariant { .. }
            | DefKind::Const
            | DefKind::ExternModule
            | DefKind::Port { .. }
            | DefKind::Register
            | DefKind::Wire
            | DefKind::Instance
            | DefKind::LocalBinding
            | DefKind::LoopVar
            | DefKind::PatternBinding
            | DefKind::GenericParam
            | DefKind::DomainParam
            | DefKind::Builtin(_)
            | DefKind::Import
            | DefKind::Error => self.types.error(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::def_ty;

    fn module(port_ty: &str) -> String {
        format!("module M {{\n    in  a : {port_ty}\n    out y : bool\n\n    let _x = a\n    y = true\n}}\n")
    }

    #[test]
    fn widened_and_generic_integer_families_resolve_to_the_same_types() {
        assert_eq!(def_ty(&module("u9"), "_x"), "u9");
        assert_eq!(def_ty(&module("uint<9>"), "_x"), "u9");
        assert_eq!(def_ty(&module("sint<12>"), "_x"), "i12");
        assert_eq!(def_ty(&module("bits<5>"), "_x"), "bits<5>");
    }

    #[test]
    fn const_width_and_array_length_are_evaluated() {
        let src = "const W : u32 = 4\n\nmodule M {\n    in  a : [bits<W>; 3]\n    out y : bool\n\n    let _x = a\n    y = true\n}\n";
        assert_eq!(def_ty(src, "_x"), "[bits<4>; 3]");
    }

    #[test]
    fn type_alias_resolves_to_its_target() {
        let src = "type Byte = u8\n\nmodule M {\n    in  a : Byte\n    out y : bool\n\n    let _x = a\n    y = true\n}\n";
        assert_eq!(def_ty(src, "_x"), "u8");
    }
}
