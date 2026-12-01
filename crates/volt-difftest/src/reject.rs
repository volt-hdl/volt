//! Beklenen ret ölçütü (#458): her tip için dilin tanımlamadığı işlemler
//! tek tabloda ([`UNDEFINED`]), her satır spesifikasyonun ya da bir
//! ADR'nin adlandırdığı tanı koduyla. Mod tanımsız birleşimi üretecin
//! işlenenleriyle (port, `-t`, `t * u`, iç içe ifade) üretir, `volt check`
//! ile denetler ve her ifadenin satırında tam o kodu bekler. Derleyici
//! ifadeyi kabul ederse ya da başka bir kodla reddederse fark sayılır.
//! Verilator gerekmez.
//!
//! Bugünkü spesifikasyona uyan bir üreteç `~t`'yi geçerli program olarak
//! hiç üretmez (ADR-0142); #434'ün sınıfı (tanımsız bir işlemin kabul
//! edilip sessizce yanlış kod üretmesi) ancak böyle görülür.
//!
//! Tablonun her satırı modelle de denetlenir: üretilen ifadeye modelin
//! verdiği kod satırın kodudur (`run_reject` aksi hâlde düşer). Tablo ile
//! model aynı kuralı iki yerde yazmaz: tablo hangi birleşimlerin
//! deneneceğini ve kaynağını, model kodun kuralını taşır.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use crate::ast::{BinOp, Expr, LitFmt, PortTy, UnOp};
use crate::gen::{Gen, Pool};
use crate::model::{Model, Reject};
use crate::print::{port_name, print, Style};
use crate::rng::Rng;

/// Tanımsız işlemin işleneninin tipi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operand {
    Trit,
    UInt,
    SInt,
    Bits,
    Bool,
    /// Soneksiz tam sayı literali.
    Lit,
    /// Değeri negatif olan literal tipli sabit: `-k`, `(a - b)` (#488).
    NegLit,
}

impl Operand {
    pub fn name(self) -> &'static str {
        match self {
            Operand::Trit => "Trit",
            Operand::UInt => "uN",
            Operand::SInt => "iN",
            Operand::Bits => "bits<N>",
            Operand::Bool => "bool",
            Operand::Lit => "integer literal",
            Operand::NegLit => "negative integer constant",
        }
    }
}

/// Dönüşüm hedefi (`a as T`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Trit,
    /// `uN` (N, 2 ya da işlenenin genişliği).
    UInt,
    /// `i1`: §3.6 `Trit → iN` yalnız N >= 2.
    SInt1,
    Bool,
    /// `bits<N>` (N, 2 ya da işlenenin genişliği).
    Bits,
}

/// Tanımsız işlem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Un(UnOp),
    Bin(BinOp),
    /// Bit seçme `a[i]`: işlenen tabandır.
    Index,
    /// İndeks `x[a]`: işlenen indekstir, taban `uN` ya da `bits<N>` (#465,
    /// #475).
    IndexBy,
    /// Parça seçiminin başlangıcı `x[a +: W]` (`true`) ya da `x[a -: W]`:
    /// işlenen başlangıçtır (#465, #475).
    PartBy(bool),
    /// Kaydırma miktarı `x << a` ya da `x >> a`: işlenen miktardır, kaydırılan
    /// `uN`, `iN` ya da `bits<N>` (#480).
    ShiftBy(BinOp),
    Cast(Target),
    /// Tipli `let`: literal `K` Trit bağlamında (`let r : Trit = K`).
    LetTrit,
}

impl Op {
    pub fn text(self) -> String {
        match self {
            Op::Un(op) => format!("{}a", op.sym()),
            Op::Bin(op) => format!("a {} b", op.sym()),
            Op::Index => "a[i]".into(),
            Op::IndexBy => "x[a]".into(),
            Op::PartBy(true) => "x[a +: W]".into(),
            Op::PartBy(false) => "x[a -: W]".into(),
            Op::ShiftBy(op) => format!("x {} a", op.sym()),
            Op::Cast(Target::Trit) => "a as Trit".into(),
            Op::Cast(Target::UInt) => "a as uN".into(),
            Op::Cast(Target::SInt1) => "a as i1".into(),
            Op::Cast(Target::Bool) => "a as bool".into(),
            Op::Cast(Target::Bits) => "a as bits<N>".into(),
            Op::LetTrit => "let r : Trit = K (K not in {-1, 0, +1})".into(),
        }
    }
}

/// Tablonun bir satırı: tip, tanımsız işlem, beklenen kod, kaynak.
#[derive(Clone, Copy, Debug)]
pub struct Undefined {
    pub on: Operand,
    pub op: Op,
    pub code: &'static str,
    pub source: &'static str,
}

impl Undefined {
    pub fn text(&self) -> String {
        format!("{}: {}", self.on.name(), self.op.text())
    }
}

const fn row(on: Operand, op: Op, code: &'static str, source: &'static str) -> Undefined {
    Undefined {
        on,
        op,
        code,
        source,
    }
}

const A142_1: &str = "ADR-0142 §1, type-inference.md §3.4";
const A142_4: &str = "ADR-0142 §4";
const A146: &str = "ADR-0146, type-inference.md §3.5";
const A147: &str = "ADR-0147, type-inference.md §3.5";
const A149: &str = "ADR-0149, type-inference.md §3.3";
const A149_6: &str = "ADR-0149 §6, type-inference.md §3.3";
const CAST: &str = "type-inference.md §3.6";

/// Her tipin tanımsız işlemleri.
pub const UNDEFINED: &[Undefined] = &[
    row(Operand::Trit, Op::Un(UnOp::BitNot), "E2003", A142_1),
    row(Operand::Trit, Op::Bin(BinOp::And), "E2003", A142_4),
    row(Operand::Trit, Op::Bin(BinOp::Or), "E2003", A142_4),
    row(Operand::Trit, Op::Bin(BinOp::Xor), "E2003", A142_4),
    row(Operand::Trit, Op::Bin(BinOp::Shl), "E2003", A142_4),
    row(Operand::Trit, Op::Bin(BinOp::Shr), "E2003", A142_4),
    row(Operand::Trit, Op::Index, "E2003", A142_4),
    row(Operand::Trit, Op::IndexBy, "E2003", A146),
    row(Operand::Trit, Op::PartBy(true), "E2003", A146),
    row(Operand::Trit, Op::PartBy(false), "E2003", A146),
    row(Operand::SInt, Op::IndexBy, "E2003", A147),
    row(Operand::SInt, Op::PartBy(true), "E2003", A147),
    row(Operand::SInt, Op::PartBy(false), "E2003", A147),
    row(Operand::SInt, Op::ShiftBy(BinOp::Shl), "E2003", A149),
    row(Operand::SInt, Op::ShiftBy(BinOp::Shr), "E2003", A149),
    row(Operand::NegLit, Op::ShiftBy(BinOp::Shl), "E2024", A149_6),
    row(Operand::NegLit, Op::ShiftBy(BinOp::Shr), "E2024", A149_6),
    row(Operand::Trit, Op::Cast(Target::UInt), "E2009", CAST),
    row(Operand::Trit, Op::Cast(Target::SInt1), "E2009", CAST),
    row(Operand::Trit, Op::Cast(Target::Bool), "E2009", CAST),
    row(Operand::Trit, Op::Cast(Target::Bits), "E2009", CAST),
    row(
        Operand::UInt,
        Op::Cast(Target::Trit),
        "E2009",
        "type-inference.md §3.6, §10",
    ),
    row(
        Operand::SInt,
        Op::Cast(Target::Trit),
        "E2009",
        "type-inference.md §3.6, §10",
    ),
    row(Operand::Bits, Op::Cast(Target::Trit), "E2009", CAST),
    row(Operand::Bool, Op::Cast(Target::Trit), "E2009", CAST),
    row(Operand::Lit, Op::Cast(Target::Trit), "E2009", CAST),
    row(
        Operand::Lit,
        Op::LetTrit,
        "E2011",
        "type-inference.md §4, §7; ADR-0003",
    ),
    row(
        Operand::Bits,
        Op::Bin(BinOp::Add),
        "E2004",
        "type-inference.md §3.3",
    ),
    row(
        Operand::Bits,
        Op::Bin(BinOp::Sub),
        "E2004",
        "type-inference.md §3.3",
    ),
    row(
        Operand::Bits,
        Op::Bin(BinOp::Mul),
        "E2004",
        "type-inference.md §3.3",
    ),
    row(
        Operand::Bits,
        Op::Bin(BinOp::Div),
        "E2004",
        "type-inference.md §3.3",
    ),
    row(
        Operand::Bits,
        Op::Bin(BinOp::Rem),
        "E2004",
        "type-inference.md §3.3",
    ),
    row(
        Operand::UInt,
        Op::Un(UnOp::Neg),
        "E2002",
        "type-inference.md §3.4",
    ),
];

/// Bir ret örneği: tablo satırı, ifade, tipli `let`'in hedefi.
#[derive(Clone, Debug)]
pub struct RejectCase {
    pub row: usize,
    pub expr: Expr,
    pub target: Option<PortTy>,
}

impl RejectCase {
    /// Modüldeki satırı: `let r<k> = e` ya da `let r<k> : T = e`.
    pub fn line(&self, k: usize) -> String {
        match self.target {
            Some(t) => format!(
                "    let r{k} : {} = {}",
                t.volt(),
                print(&self.expr, Style::Min)
            ),
            None => format!("    let r{k} = {}", print(&self.expr, Style::Min)),
        }
    }

    /// Modelin kodu (tablonun koduyla aynı olmalı).
    pub fn model_code(&self, ports: &[PortTy]) -> Option<&'static str> {
        let m = Model { ports };
        let r = match self.target {
            Some(t) => m.check(&self.expr, t).map(|_| ()),
            None => m.synth(&self.expr).map(|_| ()),
        };
        match r {
            Err(Reject::Invalid(c)) => Some(c),
            _ => None,
        }
    }
}

fn operand(g: &mut Gen, on: Operand, w: u32, d: u32) -> Expr {
    match on {
        Operand::Trit => g.trit_any(d),
        Operand::UInt => g.int_exact(false, w, d),
        Operand::SInt => g.int_exact(true, w, d),
        Operand::Bits => g.bits(w, d),
        Operand::Bool => g.boolean(d),
        Operand::Lit => Expr::Lit(i128::from(g.rng.range(0, 1)), LitFmt::Dec),
        Operand::NegLit => negative_constant(g),
    }
}

/// Değeri negatif olan literal tipli sabit (#488): negatif literal `-k`,
/// `-` ile `-(k)` ya da `(a - b)`, a < b. Değeri derleme zamanında bilinir;
/// tipi literaldir, işaretli tamsayı değil. Üç biçim de üretilir.
fn negative_constant(g: &mut Gen) -> Expr {
    let k = i128::from(g.rng.range(1, 9));
    match g.rng.range(0, 2) {
        0 => Expr::Lit(-k, LitFmt::Dec),
        1 => {
            let fmt = g.rng.pick(&[LitFmt::Dec, LitFmt::Hex, LitFmt::Bin]);
            Expr::un(UnOp::Neg, Expr::Lit(k, fmt))
        }
        _ => {
            // a ∈ 0..=4, b ∈ 5..=9: a < b, değer a - b negatif.
            let a = i128::from(g.rng.range(0, 4));
            let b = i128::from(g.rng.range(5, 9));
            Expr::bin(
                BinOp::Sub,
                Expr::Lit(a, LitFmt::Dec),
                Expr::Lit(b, LitFmt::Dec),
            )
        }
    }
}

/// İndekslenen taban: `w` bitlik `uN` ya da `bits<w>` portu.
fn selectable(g: &mut Gen, w: u32) -> Expr {
    let t = if g.rng.chance(50) {
        PortTy::UInt(w)
    } else {
        PortTy::Bits(w)
    };
    g.pool.leaf(g.rng, t)
}

/// Kaydırılan değer: `w` bitlik `uN`, `iN` ya da `bits<w>` portu (#480).
fn shiftable(g: &mut Gen, w: u32) -> Expr {
    let t = match g.rng.range(0, 2) {
        0 => PortTy::UInt(w),
        1 => PortTy::SInt(w),
        _ => PortTy::Bits(w),
    };
    g.pool.leaf(g.rng, t)
}

/// Satırın bir örneği; işlenenler üretecten, iç içelik 0–2.
fn instance(g: &mut Gen, u: &Undefined) -> (Expr, Option<PortTy>) {
    let d = g.rng.range(0, 2);
    let w = g.rng.range(2, 24);
    let a = operand(g, u.on, w, d);
    match u.op {
        Op::Un(op) => (Expr::un(op, a), None),
        Op::Bin(op) if op.is_shift() => {
            let amt = if g.rng.chance(50) {
                Expr::Lit(i128::from(g.rng.range(0, 2)), LitFmt::Dec)
            } else {
                let aw = g.rng.range(1, 3);
                g.pool.leaf(g.rng, PortTy::UInt(aw))
            };
            (Expr::bin(op, a, amt), None)
        }
        Op::Bin(op) => {
            let sd = g.rng.range(0, 2);
            let b = operand(g, u.on, w, sd);
            (Expr::bin(op, a, b), None)
        }
        Op::Index => {
            let i = if g.rng.chance(50) {
                Expr::Lit(i128::from(g.rng.range(0, 1)), LitFmt::Dec)
            } else {
                g.pool.leaf(g.rng, PortTy::UInt(1))
            };
            (Expr::Index(Box::new(a), Box::new(i)), None)
        }
        Op::IndexBy => {
            let x = selectable(g, w);
            (Expr::Index(Box::new(x), Box::new(a)), None)
        }
        Op::PartBy(up) => {
            let x = selectable(g, w);
            let pw = g.rng.range(1, w);
            (Expr::Part(Box::new(x), Box::new(a), pw, up), None)
        }
        Op::ShiftBy(op) => {
            let x = shiftable(g, w);
            (Expr::bin(op, x, a), None)
        }
        Op::Cast(t) => {
            let n = if g.rng.chance(50) { 2 } else { w };
            let t = match t {
                Target::Trit => PortTy::Trit,
                Target::UInt => PortTy::UInt(n),
                Target::SInt1 => PortTy::SInt(1),
                Target::Bool => PortTy::Bool,
                Target::Bits => PortTy::Bits(n),
            };
            (Expr::cast(a, t), None)
        }
        Op::LetTrit => {
            let k = i128::from(g.rng.range(2, 9));
            let fmt = g.rng.pick(&[LitFmt::Dec, LitFmt::Hex, LitFmt::Bin]);
            (Expr::Lit(k, fmt), Some(PortTy::Trit))
        }
    }
}

/// Ret modunun ifadeleri ve portları: her satırdan `per_row` örnek.
pub fn generate(seed: u64, per_row: usize) -> (Vec<RejectCase>, Vec<PortTy>) {
    let mut rng = Rng::new(seed);
    let mut pool = Pool::default();
    let mut cases = Vec::new();
    for (ri, u) in UNDEFINED.iter().enumerate() {
        for _ in 0..per_row {
            let mut g = Gen {
                rng: &mut rng,
                pool: &mut pool,
            };
            let (expr, target) = instance(&mut g, u);
            cases.push(RejectCase {
                row: ri,
                expr,
                target,
            });
        }
    }
    (cases, pool.ports)
}

pub const MODULE: &str = "Rj";

/// Ret modunun Volt modülü; `r<k>` satırı `cases[k]`'nindir.
pub fn module(cases: &[RejectCase], ports: &[PortTy]) -> (String, Vec<Option<usize>>) {
    let mut lines: Vec<(String, Option<usize>)> = vec![(format!("module {MODULE} {{"), None)];
    let mut used = Vec::new();
    for c in cases {
        c.expr.ports(&mut used);
    }
    used.sort_unstable();
    used.dedup();
    for k in used {
        lines.push((
            format!("    in {} : {}", port_name(k), ports[k].volt()),
            None,
        ));
    }
    for (k, c) in cases.iter().enumerate() {
        lines.push((c.line(k), Some(k)));
    }
    lines.push(("}".into(), None));
    let mut text = String::new();
    let mut owner = Vec::new();
    for (l, o) in lines {
        text.push_str(&l);
        text.push('\n');
        owner.push(o);
    }
    (text, owner)
}

/// Bir satırın sonucu.
#[derive(Clone, Debug, Default)]
pub struct RowResult {
    pub cases: usize,
    /// Beklenen kodla reddedilen.
    pub as_expected: usize,
    /// Tanısız kabul edilen.
    pub accepted: usize,
    /// Başka kodla reddedilen: kod → sayı.
    pub other: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, Default)]
pub struct RejectReport {
    pub seed: u64,
    pub per_row: usize,
    /// `UNDEFINED` sırasıyla.
    pub rows: Vec<RowResult>,
    /// `STATE_UNDEFINED` sırasıyla (#458, aşama 2); yalnız `run_reject`'te
    /// dolu, `classify` boş bırakır.
    pub state_rows: Vec<RowResult>,
    /// Her fark: satırın metni, beklenen kod, derleyicinin cevabı.
    pub findings: Vec<String>,
}

impl RejectReport {
    fn all_rows(&self) -> impl Iterator<Item = &RowResult> {
        self.rows.iter().chain(&self.state_rows)
    }

    pub fn cases(&self) -> usize {
        self.all_rows().map(|r| r.cases).sum()
    }

    pub fn diffs(&self) -> usize {
        self.all_rows()
            .map(|r| r.accepted + r.other.values().sum::<usize>())
            .sum()
    }

    pub fn ok(&self) -> bool {
        self.diffs() == 0 && self.all_rows().all(|r| r.cases > 0)
    }

    pub fn render(&self) -> String {
        let mut s = String::new();
        let accepted: usize = self.all_rows().map(|r| r.accepted).sum();
        let as_expected: usize = self.all_rows().map(|r| r.as_expected).sum();
        let _ = writeln!(
            s,
            "difftest-reject: seed={} rows={} cases={} rejected-as-expected={} accepted={} other-code={} diffs={}",
            self.seed,
            self.rows.len() + self.state_rows.len(),
            self.cases(),
            as_expected,
            accepted,
            self.diffs() - accepted,
            self.diffs()
        );
        let texts = UNDEFINED
            .iter()
            .map(|u| (u.text(), u.code, u.source))
            .zip(&self.rows)
            .chain(
                STATE_UNDEFINED
                    .iter()
                    .map(|u| (u.text(), u.code, u.source))
                    .zip(&self.state_rows),
            );
        for ((text, code, source), r) in texts {
            let mut line = format!(
                "  {text} — expected {code} ({source}): {} cases, {code} {}",
                r.cases, r.as_expected
            );
            if r.accepted > 0 {
                let _ = write!(line, ", ACCEPTED {}", r.accepted);
            }
            for (c, n) in &r.other {
                let _ = write!(line, ", {c} {n}");
            }
            let _ = writeln!(s, "{line}");
        }
        for f in &self.findings {
            let _ = writeln!(s, "difftest-reject: diff: {f}");
        }
        s
    }
}

/// `volt check --format=short` çıktısının hata satırları: (satır, kod).
pub fn errors(text: &str, file: &str) -> Vec<(usize, String)> {
    let prefix = format!("{file}:");
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.trim_start().strip_prefix(&prefix) else {
            continue;
        };
        let mut it = rest.splitn(3, ':');
        let (Some(l), Some(_), Some(msg)) = (it.next(), it.next(), it.next()) else {
            continue;
        };
        let Some(code) = msg.trim_start().strip_prefix("error[") else {
            continue;
        };
        if let Ok(l) = l.parse() {
            out.push((l, code.chars().take_while(|c| *c != ']').collect()));
        }
    }
    out
}

/// Derleyicinin çıktısını tabloyla karşılaştırır. Bir satırın ilk kodu
/// sayılır; sahipsiz satırda hata koşunun kendisinin bozuk olduğunu
/// söyler (`Err`).
pub fn classify(
    seed: u64,
    per_row: usize,
    cases: &[RejectCase],
    owner: &[Option<usize>],
    module_text: &str,
    check_output: &str,
) -> Result<RejectReport, String> {
    let mut first: BTreeMap<usize, String> = BTreeMap::new();
    for (l, code) in errors(check_output, "rj.volt") {
        match owner.get(l.wrapping_sub(1)).copied().flatten() {
            Some(k) => {
                first.entry(k).or_insert(code);
            }
            None => {
                return Err(format!(
                    "error on line {l}, which no case owns:\n{check_output}\n--- rj.volt\n{module_text}"
                ))
            }
        }
    }
    let mut rep = RejectReport {
        seed,
        per_row,
        rows: vec![RowResult::default(); UNDEFINED.len()],
        state_rows: Vec::new(),
        findings: Vec::new(),
    };
    for (k, c) in cases.iter().enumerate() {
        let u = &UNDEFINED[c.row];
        let r = &mut rep.rows[c.row];
        r.cases += 1;
        let text = c.line(k).trim().to_string();
        match first.get(&k) {
            Some(code) if code == u.code => r.as_expected += 1,
            Some(code) => {
                *r.other.entry(code.clone()).or_default() += 1;
                rep.findings.push(format!(
                    "{} — expected {}, compiler {code}: {text}",
                    u.text(),
                    u.code
                ));
            }
            None => {
                r.accepted += 1;
                rep.findings.push(format!(
                    "{} — expected {}, compiler accepted: {text}",
                    u.text(),
                    u.code
                ));
            }
        }
    }
    Ok(rep)
}

// ── Durum (#458, aşama 2) ───────────────────────────────────────────

/// Durumun tanımsız biçimi: register'ın reset değeri ve `prev()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateOp {
    /// `reg r : T = e`, e bir portu okur (#209'un biçimi).
    ResetReadsPort,
    /// `let s = e; reg r : T = s`.
    ResetReadsLet,
    /// `reg q : T = 0; reg r : T = q`.
    ResetReadsReg,
    /// `invariant: prev(x, n) == x`, n bir port.
    PrevDepthNotLiteral,
    /// `invariant: prev(x, 0) == x`.
    PrevDepthZero,
    /// `let r = prev(x)`: RTL bağlamında `prev()`.
    PrevInRtl,
}

impl StateOp {
    pub fn text(self) -> &'static str {
        match self {
            StateOp::ResetReadsPort => "reg r : T = e (e reads a port)",
            StateOp::ResetReadsLet => "reg r : T = s (s a let)",
            StateOp::ResetReadsReg => "reg r : T = q (q a register)",
            StateOp::PrevDepthNotLiteral => "prev(x, n) (n a port)",
            StateOp::PrevDepthZero => "prev(x, 0)",
            StateOp::PrevInRtl => "let r = prev(x) (outside a contract)",
        }
    }

    /// Ad çözümlemenin tanısı (E5017) tip denetimininkileri gizler: bu
    /// satırlar ayrı bir `volt check` koşusundadır (`state_modules`).
    pub fn resolver(self) -> bool {
        matches!(
            self,
            StateOp::PrevDepthNotLiteral | StateOp::PrevDepthZero | StateOp::PrevInRtl
        )
    }
}

/// Durum tablosunun bir satırı.
#[derive(Clone, Copy, Debug)]
pub struct StateUndefined {
    pub on: Operand,
    pub op: StateOp,
    pub code: &'static str,
    pub source: &'static str,
}

impl StateUndefined {
    pub fn text(&self) -> String {
        format!("{}: {}", self.on.name(), self.op.text())
    }
}

const fn srow(
    on: Operand,
    op: StateOp,
    code: &'static str,
    source: &'static str,
) -> StateUndefined {
    StateUndefined {
        on,
        op,
        code,
        source,
    }
}

const RESET: &str = "sv-mapping.md §3, ADR-0151";
const PREV_ARGS: &str = "ADR-0040 §2, type-inference.md §3.10";

/// Durumun tanımsız biçimleri (#458, aşama 2): reset değeri bir çalışma
/// zamanı değeri okur (E2021; #209 v0.1.7'ye kadar kabul ediliyordu), ve
/// `prev()`'in derinliği pozitif bir literal değildir ya da `prev()` RTL'de
/// kullanılır (E5017).
pub const STATE_UNDEFINED: &[StateUndefined] = &[
    srow(Operand::UInt, StateOp::ResetReadsPort, "E2021", RESET),
    srow(Operand::SInt, StateOp::ResetReadsPort, "E2021", RESET),
    srow(Operand::Bits, StateOp::ResetReadsPort, "E2021", RESET),
    srow(Operand::UInt, StateOp::ResetReadsLet, "E2021", RESET),
    srow(Operand::SInt, StateOp::ResetReadsReg, "E2021", RESET),
    srow(
        Operand::UInt,
        StateOp::PrevDepthNotLiteral,
        "E5017",
        PREV_ARGS,
    ),
    srow(Operand::SInt, StateOp::PrevDepthZero, "E5017", PREV_ARGS),
    srow(Operand::Bits, StateOp::PrevInRtl, "E5017", PREV_ARGS),
];

/// Durum satırının bir örneği. `x`: reset değeri (`ResetReads*`) ya da
/// `prev()`'in argümanı; `ty`: register'ın ya da `x`'in tipi; `depth`:
/// `prev()`'in derinliği; `aux`: `let`'in ya da öteki register'ın yuvası.
#[derive(Clone, Debug)]
pub struct StateCase {
    pub row: usize,
    pub ty: PortTy,
    pub x: Expr,
    pub depth: Option<Expr>,
    /// `ResetReadsReg`: reset değeri 0 olan öteki register'ın yuvası.
    pub aux_reg: Option<usize>,
}

impl StateCase {
    fn op(&self) -> StateOp {
        STATE_UNDEFINED[self.row].op
    }

    /// Kontrat satırı (girintisiz), varsa.
    pub fn contract(&self) -> Option<String> {
        let d = self.depth.as_ref()?;
        if self.op() == StateOp::PrevInRtl {
            return None;
        }
        let x = print(&self.x, Style::Min);
        Some(format!(
            "invariant: prev({x}, {}) == {x}",
            print(d, Style::Min)
        ))
    }

    /// Deyim satırları (girintisiz); sahibi bu örnektir.
    pub fn stmts(&self, k: usize) -> Vec<String> {
        let t = self.ty.volt();
        match self.op() {
            StateOp::ResetReadsPort => {
                vec![format!("reg r{k} : {t} = {}", print(&self.x, Style::Min))]
            }
            StateOp::ResetReadsLet => {
                let Expr::Name(n, e) = &self.x else {
                    unreachable!("let'i okuyan reset değeri")
                };
                vec![
                    format!("let {n} = {}", print(e, Style::Min)),
                    format!("reg r{k} : {t} = {n}"),
                ]
            }
            StateOp::ResetReadsReg => {
                let q = self.aux_reg.expect("öteki register");
                vec![
                    format!("reg {} : {t} = 0", port_name(q)),
                    format!("reg r{k} : {t} = {}", port_name(q)),
                ]
            }
            StateOp::PrevInRtl => vec![format!("let r{k} = prev({})", print(&self.x, Style::Min))],
            StateOp::PrevDepthNotLiteral | StateOp::PrevDepthZero => Vec::new(),
        }
    }

    /// Modelin kodu (`state`): tablonun koduyla aynı olmalı.
    pub fn model_code(&self, ports: &[PortTy]) -> Option<&'static str> {
        let m = Model { ports };
        match self.op() {
            StateOp::ResetReadsPort | StateOp::ResetReadsLet | StateOp::ResetReadsReg => {
                crate::state::reset_code(&m, &self.x, self.ty)
            }
            StateOp::PrevDepthNotLiteral | StateOp::PrevDepthZero => {
                crate::state::prev_depth_code(self.depth.as_ref()?)
            }
            StateOp::PrevInRtl => Some(crate::state::PREV_IN_RTL),
        }
    }
}

/// Durum satırının bir örneği; işlenenler üretecten.
fn state_instance(g: &mut Gen, row: usize, k: usize) -> StateCase {
    let u = &STATE_UNDEFINED[row];
    let w = g.rng.range(2, 24);
    let ty = match u.on {
        Operand::UInt => PortTy::UInt(w),
        Operand::SInt => PortTy::SInt(w),
        Operand::Bits => PortTy::Bits(w),
        _ => unreachable!("durum satırları uN, iN ve bits<N>"),
    };
    let leaf = |g: &mut Gen| g.pool.leaf(g.rng, ty);
    let mut c = StateCase {
        row,
        ty,
        x: Expr::Lit(0, LitFmt::Dec),
        depth: None,
        aux_reg: None,
    };
    match u.op {
        StateOp::ResetReadsPort => {
            // Port, ya da portu okuyan tipi doğru bir ifade: ilk tanı E2021.
            let p = leaf(g);
            c.x = match (ty, g.rng.range(0, 2)) {
                (_, 0) => p,
                (PortTy::Bits(_), _) => Expr::un(UnOp::BitNot, p),
                (_, 1) => Expr::bin(BinOp::Xor, p, Expr::Lit(1, LitFmt::Dec)),
                _ => Expr::bin(BinOp::Add, p, Expr::Lit(1, LitFmt::Dec)),
            };
        }
        StateOp::ResetReadsLet => {
            let p = leaf(g);
            c.x = Expr::Name(format!("s{k}"), Box::new(p));
        }
        StateOp::ResetReadsReg => {
            g.pool.ports.push(ty);
            let q = g.pool.ports.len() - 1;
            c.aux_reg = Some(q);
            c.x = Expr::Port(q);
        }
        StateOp::PrevDepthNotLiteral => {
            c.x = leaf(g);
            let dw = g.rng.range(1, 3);
            c.depth = Some(g.pool.leaf(g.rng, PortTy::UInt(dw)));
        }
        StateOp::PrevDepthZero => {
            c.x = leaf(g);
            c.depth = Some(Expr::Lit(0, LitFmt::Dec));
        }
        StateOp::PrevInRtl => {
            c.x = leaf(g);
            c.depth = Some(Expr::Lit(1, LitFmt::Dec));
        }
    }
    c
}

/// Durum satırlarının örnekleri ve yuvaları: her satırdan `per_row`.
pub fn generate_state(seed: u64, per_row: usize) -> (Vec<StateCase>, Vec<PortTy>) {
    let mut rng = Rng::new(seed);
    let mut pool = Pool::default();
    let mut cases = Vec::new();
    for row in 0..STATE_UNDEFINED.len() {
        for _ in 0..per_row {
            let mut g = Gen {
                rng: &mut rng,
                pool: &mut pool,
            };
            let k = cases.len();
            cases.push(state_instance(&mut g, row, k));
        }
    }
    (cases, pool.ports)
}

pub const STATE_MODULES: [&str; 2] = ["Rs", "Rp"];

/// Durum satırlarının iki modülü: tip denetimi aşamasının satırları (`Rs`,
/// reset değeri) ve ad çözümlemenin satırları (`Rp`, `prev()`). Her biri
/// (metin, satır sahipleri: `cases` indeksi).
pub fn state_modules(cases: &[StateCase], ports: &[PortTy]) -> [(String, Vec<Option<usize>>); 2] {
    let make = |resolver: bool, name: &str| {
        let mine: Vec<usize> = (0..cases.len())
            .filter(|k| cases[*k].op().resolver() == resolver)
            .collect();
        let regs: Vec<usize> = mine.iter().filter_map(|k| cases[*k].aux_reg).collect();
        let mut used = Vec::new();
        for k in &mine {
            let c = &cases[*k];
            c.x.ports(&mut used);
            if let Some(d) = &c.depth {
                d.ports(&mut used);
            }
        }
        used.sort_unstable();
        used.dedup();
        used.retain(|k| !regs.contains(k));
        let mut lines: Vec<(String, Option<usize>)> = vec![
            (format!("module {name} {{"), None),
            ("    in clk : clock".into(), None),
        ];
        for k in used {
            lines.push((
                format!("    in {} : {}", port_name(k), ports[k].volt()),
                None,
            ));
        }
        for k in &mine {
            if let Some(l) = cases[*k].contract() {
                lines.push((format!("    {l}"), Some(*k)));
            }
        }
        for k in &mine {
            for l in cases[*k].stmts(*k) {
                lines.push((format!("    {l}"), Some(*k)));
            }
        }
        lines.push(("}".into(), None));
        let mut text = String::new();
        let mut owner = Vec::new();
        for (l, o) in lines {
            text.push_str(&l);
            text.push('\n');
            owner.push(o);
        }
        (text, owner)
    };
    [make(false, STATE_MODULES[0]), make(true, STATE_MODULES[1])]
}

/// `volt check` çıktısını durum tablosuyla karşılaştırır (bir örneğin ilk
/// kodu); `rows` ve `findings`'e ekler. Sahipsiz satırda hata koşunun
/// bozuk olduğunu söyler (`Err`).
pub fn classify_state(
    cases: &[StateCase],
    owner: &[Option<usize>],
    file: &str,
    module_text: &str,
    check_output: &str,
    rows: &mut [RowResult],
    findings: &mut Vec<String>,
) -> Result<(), String> {
    let mut code_of: BTreeMap<usize, String> = BTreeMap::new();
    for (l, code) in errors(check_output, file) {
        match owner.get(l.wrapping_sub(1)).copied().flatten() {
            Some(k) => {
                code_of.entry(k).or_insert(code);
            }
            None => {
                let head = format!("error on line {l}, which no case owns:\n{check_output}");
                return Err(format!("{head}\n--- {file}\n{module_text}"));
            }
        }
    }
    let owned: BTreeSet<usize> = owner.iter().flatten().copied().collect();
    for k in owned {
        let c = &cases[k];
        let u = &STATE_UNDEFINED[c.row];
        let r = &mut rows[c.row];
        r.cases += 1;
        let mut lines: Vec<String> = c.contract().into_iter().collect();
        lines.extend(c.stmts(k));
        let text = lines.join("; ");
        match code_of.get(&k) {
            Some(code) if code == u.code => r.as_expected += 1,
            Some(code) => {
                *r.other.entry(code.clone()).or_default() += 1;
                findings.push(format!(
                    "{} — expected {}, compiler {code}: {text}",
                    u.text(),
                    u.code
                ));
            }
            None => {
                r.accepted += 1;
                findings.push(format!(
                    "{} — expected {}, compiler accepted: {text}",
                    u.text(),
                    u.code
                ));
            }
        }
    }
    Ok(())
}

fn volt_check(volt: &Path, work: &Path, file: &str) -> String {
    let out = Command::new(volt)
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1")
        .current_dir(work)
        .args(["check", "--format=short", "--max-diagnostics=0", file])
        .output()
        .unwrap_or_else(|e| panic!("{} çalıştırılamadı: {e}", volt.display()));
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// Ret modu: `volt` ikilisiyle (yolu çağıran verir; v0.1.3 gibi bir sürüm
/// de olabilir) üç `volt check`: ifade tablosu (`rj.volt`) ve durum
/// tablosunun iki aşaması (`rs.volt`, `rp.volt`). `work` dizini koşunun
/// dosyalarını tutar.
pub fn run_reject(volt: &Path, seed: u64, per_row: usize, work: &Path) -> RejectReport {
    let (cases, ports) = generate(seed, per_row);
    for c in &cases {
        let u = &UNDEFINED[c.row];
        assert_eq!(
            c.model_code(&ports),
            Some(u.code),
            "tablo ile model ayrışıyor: {} — {}",
            u.text(),
            c.line(0).trim()
        );
    }
    let (text, owner) = module(&cases, &ports);
    std::fs::create_dir_all(work).expect("çalışma dizini");
    std::fs::write(work.join("rj.volt"), &text).expect("rj.volt");
    let output = volt_check(volt, work, "rj.volt");
    let mut rep =
        classify(seed, per_row, &cases, &owner, &text, &output).unwrap_or_else(|e| panic!("{e}"));
    let (scases, sports) = generate_state(seed, per_row);
    for c in &scases {
        let u = &STATE_UNDEFINED[c.row];
        assert_eq!(
            c.model_code(&sports),
            Some(u.code),
            "durum tablosu ile model ayrışıyor: {} — {:?}",
            u.text(),
            c
        );
    }
    rep.state_rows = vec![RowResult::default(); STATE_UNDEFINED.len()];
    for (name, (text, owner)) in STATE_MODULES.iter().zip(state_modules(&scases, &sports)) {
        let file = format!("{}.volt", name.to_lowercase());
        std::fs::write(work.join(&file), &text).expect("durum modülü");
        let output = volt_check(volt, work, &file);
        classify_state(
            &scases,
            &owner,
            &file,
            &text,
            &output,
            &mut rep.state_rows,
            &mut rep.findings,
        )
        .unwrap_or_else(|e| panic!("{e}"));
    }
    rep
}
