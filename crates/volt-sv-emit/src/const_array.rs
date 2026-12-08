//! Const diziler (ADR-0041): `const COEFFS : [i16; 8] = [1, 2, ...]`.
//!
//! Sabit indeks (`COEFFS[3]`, `COEFFS[i]` döngü değişkeniyle) derleme
//! zamanında elemana katlanır; değişken indeks (`COEFFS[idx]`) modül
//! içinde tek bir sabit tablo bildirimi üretir. Tablonun SV biçimi
//! [`ConstArrayStyle`] ile seçilir — Yosys/Verilator ölçümüne göre.

use volt_ast::{Expr, Idx, NumBase, TypeRefKind};
use volt_diagnostics::{lstr, ErrorCode};
use volt_span::Span;

use crate::expr::widen_sig;
use crate::{Emitter, Sig};

/// Değişken indeksli const dizi için üretilen SV biçimi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConstArrayStyle {
    /// `localparam logic signed [15:0] COEFFS [0:7] = '{...};` ve
    /// `COEFFS[idx]` — unpacked sabit dizi. Verilator kabul eder, Yosys
    /// (`read_verilog -sv`) unpacked localparam dizisini REDDEDER
    /// (ADR-0041 ölçüm notu); bu yüzden varsayılan değil.
    LocalparamArray,
    /// `function automatic ... COEFFS_at(input logic [2:0] i) case ...`
    /// ve `COEFFS_at(idx)` — tablo işlevi. Yosys ve Verilator -Wall
    /// ikisinde de temiz; varsayılan (ADR-0041).
    #[default]
    CaseFunction,
}

impl<'a> Emitter<'a> {
    /// Dizi tipli üst düzey const'un (eleman imzası, uzunluk, değer
    /// ifadesi); dizi tipli değilse sessizce None.
    pub(crate) fn array_const_info(&mut self, name: &str) -> Option<(Sig, u32, Idx<Expr>)> {
        let &(ty, value) = self.consts.get(name)?;
        if !matches!(
            self.ast.types[crate::alias::resolve(self.ast, ty)].kind,
            TypeRefKind::Array { .. }
        ) {
            return None;
        }
        let span = self.ast.types[ty].span;
        let (sig, len) = self.array_reg_sig(ty, span)?;
        Some((sig, len, value))
    }

    /// `path` bir dizi sabitine bağlanıyorsa adı (kapsam zinciriyle:
    /// yerel, döngü değişkeni ya da modül adı gölgeler — scope.rs).
    pub(crate) fn const_array_at(&self, path: Idx<Expr>) -> Option<&'a str> {
        let (name, ty, _) = self.const_path(path)?;
        matches!(
            self.ast.types[crate::alias::resolve(self.ast, ty)].kind,
            TypeRefKind::Array { .. }
        )
        .then_some(name)
    }

    /// Dizi sabitinin `i`. elemanı (derleme zamanı değeri); `path` dizi
    /// sabitine bağlanmıyorsa, sınır dışı ya da sabit olmayan elemanda None.
    #[cfg_attr(feature = "const-shadow", track_caller)]
    pub(crate) fn const_array_element(&self, path: Idx<Expr>, i: i128) -> Option<i128> {
        let value = volt_ast::const_eval::array_element(self.ast, self, path, i);
        #[cfg(feature = "const-shadow")]
        if let Some(e) = self
            .const_path(path)
            .and_then(|(_, _, v)| self.shadow_element(v, i))
        {
            self.note_const(
                e,
                Some("const_array_element"),
                std::panic::Location::caller(),
                value,
            );
        }
        value
    }

    /// Dizi literalinin elemanları: `[a, b, c]` ya da `[v; N]`; başka
    /// bir dizi sabitine referans da izlenir.
    #[cfg_attr(feature = "const-shadow", track_caller)]
    pub(crate) fn const_array_elements(&self, value: Idx<Expr>) -> Option<Vec<i128>> {
        let values = volt_ast::const_eval::array_elements(self.ast, self, value);
        #[cfg(feature = "const-shadow")]
        if let Some(values) = &values {
            let caller = std::panic::Location::caller();
            for (i, &v) in values.iter().enumerate() {
                if let Some(e) = self.shadow_element(value, i as i128) {
                    self.note_const(e, Some("const_array_elements"), caller, Some(v));
                }
            }
        }
        values
    }

    /// Sabit gölgesi (ADR-0171): dizi değerinin `i`. elemanının ifadesi
    /// (`[a, b]`'de `b`, `[v; N]`'de `v`; başka bir dizi sabitinin adı
    /// izlenir). Ortak değerlendiricinin `elements`'iyle aynı yol.
    #[cfg(feature = "const-shadow")]
    fn shadow_element(&self, value: Idx<Expr>, i: i128) -> Option<Idx<Expr>> {
        use volt_ast::{ArrayLitKind, ExprKind};
        match &self.ast.exprs[value].kind {
            ExprKind::ArrayLit(ArrayLitKind::List(items)) => {
                items.get(usize::try_from(i).ok()?).copied()
            }
            ExprKind::ArrayLit(ArrayLitKind::Repeat { value, .. }) => Some(*value),
            ExprKind::Path(_) => {
                let (_, _, v) = self.const_path(value)?;
                self.shadow_element(v, i)
            }
            // Ortak değerlendiricinin `elements`'i başka biçimde dizi bulmaz.
            ExprKind::IntLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Binary { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Index { .. }
            | ExprKind::Range { .. }
            | ExprKind::PartSelect { .. }
            | ExprKind::Field { .. }
            | ExprKind::Call { .. }
            | ExprKind::Cast { .. }
            | ExprKind::If { .. }
            | ExprKind::Match { .. }
            | ExprKind::StructLit { .. }
            | ExprKind::TupleLit(_)
            | ExprKind::Concat(_)
            | ExprKind::Todo { .. }
            | ExprKind::Error => None,
        }
    }

    /// `COEFFS[k]` üretimi. Taban dizi sabiti değilse None (normal yol).
    /// Sabit indeks → eleman literali; değişken indeks → tablo referansı
    /// (tablo bildirimi modül başına bir kez, `emit_const_array_decl`).
    pub(crate) fn try_emit_const_array_index(
        &mut self,
        base: Idx<Expr>,
        index: Idx<Expr>,
        ctx: Option<Sig>,
        span: Span,
    ) -> Option<String> {
        let name = self.const_array_at(base)?.to_string();
        let (sig, len, _) = self.array_const_info(&name)?;
        match self.eval_const(index) {
            Some(i) => match self.const_array_element(base, i) {
                // Eleman literali bağlam genişliğiyle boyutlanır (ADR-0041).
                Some(v) => Some(self.fmt_int(v, NumBase::Dec, widen_sig(Some(sig), ctx), span)),
                None => {
                    self.error(
                        ErrorCode::E2006,
                        lstr!(
                            en: "constant array index {i} out of bounds (length {len})";
                            tr: "sabit dizi indeksi {i} sınır dışı (uzunluk {len})"
                        ),
                        span,
                        &lstr!(en: "valid range: 0..{len}"; tr: "geçerli aralık: 0..{len}"),
                    );
                    Some("1'b0".to_string())
                }
            },
            None => {
                if !self.array_consts_used.contains(&name) {
                    self.array_consts_used.push(name.clone());
                }
                let idx = self.emit_plain(index);
                Some(match self.const_array_style {
                    ConstArrayStyle::LocalparamArray => format!("{name}[{idx}]"),
                    ConstArrayStyle::CaseFunction => format!("{name}_at({idx})"),
                })
            }
        }
    }

    /// Değişken indeksle kullanılan dizi sabitinin modül içi tablo
    /// bildirimi. TEK üretim noktası: biçim `const_array_style`'a bağlı.
    pub(crate) fn emit_const_array_decl(&mut self, name: &str) -> Option<String> {
        let (sig, len, value) = self.array_const_info(name)?;
        let span = self.ast.exprs[value].span;
        let Some(elems) = self.const_array_elements(value) else {
            self.error(
                ErrorCode::E2021,
                lstr!(
                    en: "the elements of constant array '{name}' cannot be evaluated at compile time";
                    tr: "'{name}' sabit dizisinin elemanları derleme zamanında hesaplanamıyor"
                ),
                span,
                &lstr!(en: "use integer literals or constants"; tr: "tam sayı literali ya da sabit kullanın"),
            );
            return None;
        };
        if elems.len() as u32 != len {
            self.error(
                ErrorCode::E2003,
                lstr!(
                    en: "constant array '{name}' has {} elements, its type declares {len}", elems.len();
                    tr: "'{name}' sabit dizisinin {} elemanı var, tipi {len} bildiriyor", elems.len()
                ),
                span,
                &lstr!(en: "match the literal to the declared length"; tr: "literali bildirilen uzunluğa eşitleyin"),
            );
            return None;
        }
        let lits: Vec<String> = elems
            .iter()
            .map(|&v| self.fmt_int(v, NumBase::Dec, Some(sig), span))
            .collect();
        Some(match self.const_array_style {
            ConstArrayStyle::LocalparamArray => format!(
                "    localparam {} {name} [0:{}] = '{{{}}};",
                sig.decl_type(),
                len - 1,
                lits.join(", ")
            ),
            ConstArrayStyle::CaseFunction => case_function(name, sig, len, &lits),
        })
    }
}

/// `function automatic <T> NAME_at(input logic [W-1:0] i)` tablo işlevi;
/// W = clog2(len) (en az 1), tanımsız indeks 0 döner.
fn case_function(name: &str, sig: Sig, len: u32, lits: &[String]) -> String {
    let iw = (32 - (len - 1).max(1).leading_zeros()).max(1);
    let zero = crate::zero_of(sig);
    let mut out = format!(
        "    function automatic {} {name}_at(input logic [{}:0] i);\n        case (i)\n",
        sig.decl_type(),
        iw - 1
    );
    for (k, lit) in lits.iter().enumerate() {
        out.push_str(&format!("            {k}: {name}_at = {lit};\n"));
    }
    out.push_str(&format!(
        "            default: {name}_at = {zero};\n        endcase\n    endfunction"
    ));
    out
}
