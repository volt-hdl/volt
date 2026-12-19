//! `prev()` — ardışık kontratlar (ADR-0040).
//!
//! `prev(x)` bir önceki döngüdeki, `prev(x, N)` N döngü önceki değerdir
//! ve yalnız kontratlarda geçer (E5017 isim çözümlemede). İki üretim
//! biçimi:
//!
//! - `SvaMode::Inline`/`Separate` (`--emit=sva`, ticari araçlar):
//!   `$past(x)` / `$past(x, N)`.
//! - `SvaMode::Immediate` (`volt verify`, Yosys/SymbiYosys): Yosys'in
//!   Verilog ön ucu `$past`'i bilmez; her farklı argüman için
//!   `past_<x>_1 .. past_<x>_N` yardımcı register zinciri üretilir ve
//!   assertion'da zincirin halkası kullanılır. Reset değeri 0 — reset
//!   sonrası ilk döngüde `prev(x) == 0` kabul edilir.
//! - `SvaMode::Simulation` (`volt test`, ADR-0064): Immediate ile aynı
//!   zincir — simülasyonda da ilk döngü `prev(x) == 0` (formal ile aynı).
//!
//! `prev(x)`'in tipi `x`'in tipidir (ADR-0040). Yardımcı register'ın ve
//! değerin genişliği ve işareti tip denetiminin `x`'e verdiği tipten gelir
//! ([`Emitter::prev_sig`], #413, ADR-0137 §1, ADR-0141): esnek aritmetik
//! sonucu doğal genişliğinde (ADR-0025), `iN`, işaretli aralık ve `Trit`
//! işaretli. Tip denetimi genişlik vermiyorsa register bildirilmez, E2005.

use volt_ast::checked::CheckedValue;
use volt_ast::{Expr, ExprKind, Idx, ModuleDecl};
use volt_diagnostics::{lstr, ErrorCode};

use crate::expr::Sig;
use crate::{ClockPort, Emitter, SvaMode};

/// Yardımcı reg zinciri: (taban ad, kaynak ifade metni, genişlik ve işaret,
/// azami derinlik).
struct PastChain {
    base: String,
    src: String,
    sig: Sig,
    max_depth: u32,
}

impl<'a> Emitter<'a> {
    /// Çağrının hedefi `prev` yerleşiği mi? (Emitter isim çözümlemesine
    /// erişmez; `prev` prelude adıdır, gölgelenmesi E1xxx ile yakalanır.)
    pub(crate) fn is_prev_call(&self, callee: Idx<Expr>) -> bool {
        matches!(&self.ast.exprs[callee].kind,
            ExprKind::Path(p) if p.segments.len() == 1 && p.segments[0].text == "prev")
    }

    /// `prev(x[, N])` → `$past(x[, N])`; Immediate modda yardımcı reg adı.
    pub(crate) fn emit_prev(
        &mut self,
        call: Idx<Expr>,
        args: &[Idx<Expr>],
        ctx: Option<Sig>,
    ) -> String {
        let Some(&x) = args.first() else {
            return "1'b0".to_string();
        };
        if matches!(self.sva_mode, SvaMode::Immediate | SvaMode::Simulation) {
            if let Some(name) = self.past_regs.get(&call) {
                return name.clone();
            }
        }
        let depth = self.prev_depth(args);
        // `$past`'in argümanı öz-belirlenimlidir: değer `prev(x)`'in kendi
        // genişliğinde hesaplanır (`a + b` taşmasıyla, #413), çağrı daha
        // geniş bir bağlamda dursa da (`prev(a - b) + w`, w : u9: dış
        // bağlam 10 bittir, `a - b` 9 bitte sarar; type-inference.md
        // §3.10, #689). Genişliği olmayan argüman (`prev(5)`) bağlamla
        // boyutlanır.
        let own = self.prev_sig(call).or(ctx);
        let inner = self.emit_in_own_type(x, own);
        if depth == 1 {
            format!("$past({inner})")
        } else {
            format!("$past({inner}, {depth})")
        }
    }

    /// `prev(x[, N])`'in değerinin genişliği ve işareti: tip denetiminin
    /// `x`'e verdiği tip (ADR-0040: `prev(x: T) -> T`), tek kaynak (#413,
    /// ADR-0141). Struct indirgemesinin yaprağıysa (ADR-0077) özgün
    /// argümanın tipinin o alanı (`StructNotes::prev_leaves`). Tip denetimi
    /// genişlik vermiyorsa `None`: çağıran onu bir varsayılanla doldurmaz.
    /// `prev()` olmayan çağrı `None`.
    pub(crate) fn prev_sig(&self, call: Idx<Expr>) -> Option<Sig> {
        let ExprKind::Call { callee, .. } = &self.ast.exprs[call].kind else {
            return None;
        };
        if !self.is_prev_call(*callee) {
            return None;
        }
        let value = match self.struct_notes.prev_leaves.get(&call) {
            Some((orig, path)) => {
                let v = self.prev_arg_value(*orig)?;
                self.checked.field(v, path)?
            }
            None => self.prev_arg_value(call)?,
        };
        match value {
            CheckedValue::Bits { width, signed } => Some(Sig { width, signed }),
            CheckedValue::Struct(_) | CheckedValue::NoWidth => None,
        }
    }

    /// Tip denetiminin `prev()` çağrısının argümanına verdiği değer; argüman
    /// kök AST'nin bir ifadesi değilse `None`.
    fn prev_arg_value(&self, call: Idx<Expr>) -> Option<CheckedValue> {
        let ExprKind::Call { args, .. } = &self.ast.exprs[call].kind else {
            return None;
        };
        let x = *args.first()?;
        self.checked.expr(x, self.ast.exprs[x].span)
    }

    /// İkinci argüman (döngü sayısı); yoksa ya da tip denetiminin tablosunda
    /// değeri yoksa 1 (ADR-0183). Ön uç sayının pozitif bir literal olduğunu
    /// denetler (E5017; generic parametre örnekte literale açılır).
    fn prev_depth(&self, args: &[Idx<Expr>]) -> u32 {
        args.get(1)
            .and_then(|&n| self.table_const(n))
            .map(|v| v.clamp(1, i128::from(u32::MAX)) as u32)
            .unwrap_or(1)
    }

    /// Immediate mod: modül kontratlarındaki her `prev()` için yardımcı
    /// register zinciri bildirimi + `always_ff` blokları. `past_regs`
    /// haritasını doldurur; kontrat ifadeleri bundan SONRA üretilmeli.
    pub(crate) fn past_reg_block(
        &mut self,
        module: &'a ModuleDecl,
        clock: &ClockPort,
        indent: usize,
    ) -> Option<String> {
        self.past_regs.clear();
        let mut calls = Vec::new();
        for c in &module.contracts {
            collect_prev_calls(self.ast, c.expr, &mut calls);
        }
        if calls.is_empty() {
            return None;
        }

        let mut chains: Vec<PastChain> = Vec::new();
        let mut anon = 0u32;
        for call in calls {
            let ExprKind::Call { args, .. } = &self.ast.exprs[call].kind else {
                continue;
            };
            let args = args.clone();
            let Some(&x) = args.first() else {
                continue;
            };
            let depth = self.prev_depth(&args);
            let sig = self.prev_sig(call);
            #[cfg(feature = "width-shadow")]
            crate::width_shadow::note_helper(
                self.ast,
                call,
                x,
                self.struct_notes.prev_leaves.get(&call).cloned(),
                sig,
            );
            let Some(sig) = sig else {
                self.prev_width_unknown(x);
                continue;
            };
            // Kaynak register'ın genişliğinde (atamanın bağlamı): `a + b`
            // taşmasıyla yazılır, Verilator WIDTHEXPAND vermez.
            let src = self.emit_in_own_type(x, Some(sig));
            let idx = match chains.iter().position(|c| c.src == src && c.sig == sig) {
                Some(i) => i,
                None => {
                    let simple = matches!(
                        &self.ast.exprs[x].kind,
                        ExprKind::Path(p) if p.segments.len() == 1
                    );
                    let wanted = if simple {
                        format!("past_{src}")
                    } else {
                        anon += 1;
                        format!("past_e{anon}")
                    };
                    // `<taban>_<k>` bir modül adıyla çakışırsa taban `_2`,
                    // `_3`… alır (ADR-0090 §2): zincir yalnız formal/sim
                    // çıktısında yaşar, kontrat metni aynı adı kullanır.
                    let others: Vec<&str> = chains.iter().map(|c| c.base.as_str()).collect();
                    let base = crate::sv_collisions::fresh_name(&wanted, |b| {
                        self.chain_base_taken(b, &others)
                    });
                    chains.push(PastChain {
                        base,
                        src,
                        sig,
                        max_depth: 0,
                    });
                    chains.len() - 1
                }
            };
            chains[idx].max_depth = chains[idx].max_depth.max(depth);
            let name = format!("{}_{depth}", chains[idx].base);
            self.past_regs.insert(call, name);
        }

        let ind = " ".repeat(indent);
        let edge = clock.info.flop_edge();
        let reset = (!clock.info.reset.is_none()).then(|| clock.info.reset.condition());
        let mut out = vec![format!(
            "{ind}// prev() helper registers (ADR-0040): value N cycles ago, 0 after reset"
        )];
        for chain in &chains {
            let ty = chain.sig.decl_type();
            for k in 1..=chain.max_depth {
                out.push(format!("{ind}{ty} {}_{k};", chain.base));
            }
            let links: Vec<(String, String)> = (1..=chain.max_depth)
                .map(|k| {
                    let from = if k == 1 {
                        chain.src.clone()
                    } else {
                        format!("{}_{}", chain.base, k - 1)
                    };
                    (format!("{}_{k}", chain.base), from)
                })
                .collect();
            let shift = links
                .iter()
                .map(|(to, from)| format!("{ind}        {to} <= {from};"))
                .collect::<Vec<_>>()
                .join("\n");
            match &reset {
                None => out.push(format!(
                    "{ind}always_ff @({edge} {}) begin\n{shift}\n{ind}end",
                    clock.name
                )),
                Some(cond) => {
                    let clear = links
                        .iter()
                        .map(|(to, _)| format!("{ind}        {to} <= '0;"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    out.push(format!(
                        "{ind}always_ff @({edge} {}) begin\n\
                         {ind}    if ({cond}) begin\n{clear}\n\
                         {ind}    end else begin\n{shift}\n\
                         {ind}    end\n\
                         {ind}end",
                        clock.name
                    ));
                }
            }
        }
        Some(out.join("\n"))
    }
}

impl Emitter<'_> {
    /// E2005: tip denetimi `prev()`'in argümanına genişlik vermedi (boyutsuz
    /// literal, demet ...). Yardımcı register bir varsayılanla (1 bit)
    /// bildirilmez (#413).
    fn prev_width_unknown(&mut self, x: Idx<Expr>) {
        let span = self.ast.exprs[x].span;
        self.error(
            ErrorCode::E2005,
            lstr!(
                en: "cannot determine the width of the prev() argument";
                tr: "prev() argümanının genişliği belirlenemiyor"
            ),
            span,
            &lstr!(
                en: "prev(x) holds a value of x's type; give the value a type with a width, for example prev(x as u8)";
                tr: "prev(x), x'in tipinde bir değer tutar; değere genişliği olan bir tip verin, örneğin prev(x as u8)"
            ),
        );
    }
}

/// Kontrat ifadesindeki `prev(...)` çağrıları, iç çağrılar önce
/// (iç içe `prev(prev(x))` dıştaki üretilirken içtekinin adı hazır olsun).
/// Her ifade biçimine iner (`volt_ast::visit`): dizi/tuple/struct literali
/// içindeki `prev()` de yardımcı zincire bağlanır (ADR-0098 eki; önceden
/// toplanmıyor, Immediate/Simulation kipinde `$past` yedeğine düşüyordu).
fn collect_prev_calls(ast: &volt_ast::SourceFile, e: Idx<Expr>, out: &mut Vec<Idx<Expr>>) {
    let children = volt_ast::visit::expr_children(&ast.exprs[e].kind);
    for c in children {
        collect_prev_calls(ast, c, out);
    }
    if let ExprKind::Call { callee, .. } = &ast.exprs[e].kind {
        if matches!(&ast.exprs[*callee].kind,
            ExprKind::Path(p) if p.segments.len() == 1 && p.segments[0].text == "prev")
        {
            out.push(e);
        }
    }
}
