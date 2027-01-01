//! Geçiş uyarılarının taramalarında (`arm_cut_scan_tests`,
//! `bitwise_cut_scan_tests`) v0.2.0'ın modeli.
//!
//! Model derleyiciden bağımsızdır, kuralı metinden okur: ADR-0188 K1
//! (işlemin üst ucu işlenenlerin doğal genişliğinden; `& | ^` için ADR-0199),
//! ADR-0198 Karar 1 (seçimin üst ucu kolların doğal genişliğinin büyüğü),
//! ADR-0041 (hedefe itme), ADR-0106 (karşılaştırma). Bugünkü değer
//! Verilator'dandır.

use std::process::Command;

use volt_hir::analyze;
use volt_syntax::{parse, FileId};

use super::tools;

pub const PORTS: &str = "    in  a : u8
    in  b : u8
    in  z : u8
    in  s : i8
    in  r : i8
    in  q : i8
    in  c : bool
    in  e : bool
    in  t : Trit
";

/// `iN`/`uN` aralığı; literalin genişliği yok.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ty {
    Lit,
    Bool,
    Int { signed: bool, lo: u32, hi: u32 },
}

#[derive(Clone)]
pub enum E {
    /// Girdi: ad, işaret, sırası.
    In(&'static str, bool, usize),
    /// `const K : u8 = 3`, `const KS : i8 = 3`.
    Const(&'static str, bool),
    Lit(i128),
    Bin(&'static str, Box<E>, Box<E>),
    Not(Box<E>),
    Neg(Box<E>),
    If(usize, Box<E>, Box<E>),
    As(Box<E>, bool, u32),
    Bits(Box<E>, u32),
    /// `x[hi:lo]`.
    Range(Box<E>, u32, u32),
    /// `t * x`: tipi `x`'inkidir, esnekse aralığı da (ADR-0062, ADR-0145).
    Trit(Box<E>),
}

pub const A: E = E::In("a", false, 0);
pub const B: E = E::In("b", false, 1);
pub const Z: E = E::In("z", false, 2);
pub const S: E = E::In("s", true, 3);
pub const R: E = E::In("r", true, 4);
pub const Q: E = E::In("q", true, 5);
/// `c` ve `e` girdilerinin sırası.
pub const C: usize = 6;
pub const D: usize = 7;
pub const T: usize = 8;

pub fn bin(op: &'static str, l: E, r: E) -> E {
    E::Bin(op, Box::new(l), Box::new(r))
}
pub fn sel(t: E, f: E) -> E {
    E::If(C, Box::new(t), Box::new(f))
}

/// v0.2.0'da reddedilir: sınırın adı.
pub type Reject = &'static str;

pub fn wrap(v: i128, signed: bool, width: u32) -> i128 {
    let m = 1i128 << width;
    let low = v.rem_euclid(m);
    if signed && low >= m / 2 {
        low - m
    } else {
        low
    }
}

pub fn int(signed: bool, width: u32) -> Ty {
    Ty::Int {
        signed,
        lo: width,
        hi: width,
    }
}

/// Ortak alt uç ve doğal genişliğin büyüğü; kesişim boşsa bugünkü hata.
pub fn join(l: Ty, r: Ty) -> Result<Ty, Reject> {
    match (l, r) {
        (Ty::Lit, t) | (t, Ty::Lit) => Ok(t),
        (
            Ty::Int { signed, lo, hi },
            Ty::Int {
                signed: rs,
                lo: rlo,
                hi: rhi,
            },
        ) if signed == rs => {
            let lo = lo.max(rlo);
            if lo > hi.min(rhi) {
                return Err("E2001/E2003");
            }
            let hi = hi.max(rhi);
            Ok(Ty::Int { signed, lo, hi })
        }
        (l, r) if l == r => Ok(l),
        _ => Err("E2002"),
    }
}

pub fn width(t: Ty) -> Option<u32> {
    match t {
        Ty::Int { hi, .. } => Some(hi),
        Ty::Lit | Ty::Bool => None,
    }
}

pub fn ty(e: &E) -> Result<Ty, Reject> {
    Ok(match e {
        E::In(_, signed, _) | E::Const(_, signed) => int(*signed, 8),
        E::Lit(_) => Ty::Lit,
        E::Not(x) | E::Trit(x) => ty(x)?,
        E::Neg(x) => match ty(x)? {
            Ty::Int { hi, .. } => int(true, hi + 1),
            t => t,
        },
        E::If(_, t, f) => join(ty(t)?, ty(f)?)?,
        E::As(x, signed, w) => {
            ty(x)?;
            int(*signed, *w)
        }
        E::Bits(x, w) => {
            if width(ty(x)?) != Some(*w) {
                return Err("E2009");
            }
            int(false, *w)
        }
        E::Range(x, hi, lo) => {
            ty(x)?;
            int(false, hi - lo + 1)
        }
        E::Bin(op, l, r) => {
            let (lt, rt) = (ty(l)?, ty(r)?);
            if *op == ">>" || *op == "<<" {
                return Ok(lt);
            }
            let t = join(lt, rt)?;
            let Ty::Int { signed, lo, hi } = t else {
                return Ok(if *op == "==" || *op == "<" {
                    Ty::Bool
                } else {
                    t
                });
            };
            match *op {
                "==" | "<" => {
                    let known = matches!(**l, E::Const(..)) || matches!(**r, E::Const(..));
                    let (lw, rw) = (width(lt), width(rt));
                    if lw.is_some() && rw.is_some() && lw != rw && !known {
                        return Err("E2031");
                    }
                    Ty::Bool
                }
                "+" | "-" => Ty::Int {
                    signed,
                    lo,
                    hi: hi + 1,
                },
                "*" => Ty::Int {
                    signed,
                    lo,
                    hi: 2 * hi,
                },
                _ => t,
            }
        }
    })
}

pub fn fit(v: i128, t: Ty) -> i128 {
    match t {
        Ty::Int { signed, hi, .. } => wrap(v, signed, hi),
        Ty::Lit | Ty::Bool => v,
    }
}

pub fn apply(op: &str, x: i128, y: i128) -> i128 {
    match op {
        "+" => x + y,
        "-" => x - y,
        "*" => x * y,
        "/" => x / y,
        "%" => x % y,
        "&" => x & y,
        "|" => x | y,
        "^" => x ^ y,
        "==" => i128::from(x == y),
        "<" => i128::from(x < y),
        "<<" => x << y.min(100),
        ">>" => x >> y.min(100),
        _ => unreachable!("{op}"),
    }
}

/// `e`'nin doğal genişliğindeki değeri. Çağıran `ty`'nin kabul ettiğini
/// bilir.
pub fn value(e: &E, input: &[i128]) -> i128 {
    let t = ty(e).expect("kabul edilen biçim");
    match e {
        E::In(_, _, i) => input[*i],
        E::Const(..) => 3,
        E::Lit(v) => *v,
        E::Not(x) => fit(!value(x, input), t),
        E::Neg(x) => -value(x, input),
        E::Trit(x) => fit(input[T] * value(x, input), t),
        E::If(c, x, y) => value(if input[*c] == 1 { x } else { y }, input),
        E::As(x, signed, w) => wrap(value(x, input), *signed, *w),
        E::Bits(x, w) => wrap(value(x, input), false, *w),
        E::Range(x, hi, lo) => wrap(value(x, input) >> lo, false, hi - lo + 1),
        E::Bin(op, l, r) => fit(apply(op, value(l, input), value(r, input)), t),
    }
}

/// `e`'nin `iN`/`uN` hedefe yazılması: kol ve işlenenleri hedefe sığan
/// aritmetik hedefin genişliğinde yapılır (ADR-0041, ADR-0187).
pub fn written(e: &E, signed: bool, w: u32, input: &[i128]) -> Result<i128, Reject> {
    if let E::If(c, x, y) = e {
        let arms = [written(x, signed, w, input)?, written(y, signed, w, input)?];
        return Ok(arms[usize::from(input[*c] == 0)]);
    }
    if let E::Bin(op @ ("+" | "-" | "*" | "/" | "%"), l, r) = e {
        let fits = |t: Ty| match t {
            Ty::Lit => true,
            Ty::Bool => false,
            Ty::Int { signed: s, hi, .. } => s == signed && hi <= w,
        };
        if fits(ty(l)?) && fits(ty(r)?) {
            return Ok(wrap(apply(op, value(l, input), value(r, input)), signed, w));
        }
    }
    match ty(e)? {
        Ty::Int { signed: s, .. } if s != signed => Err("E2002"),
        Ty::Int { lo, .. } if lo > w => Err("E2001"),
        _ => Ok(wrap(value(e, input), signed, w)),
    }
}

pub fn text(e: &E) -> String {
    let p = |e: &E| match e {
        E::In(..) | E::Const(..) | E::Lit(_) => text(e),
        _ => format!("({})", text(e)),
    };
    let i = |signed: bool| if signed { "i" } else { "u" };
    match e {
        E::In(n, ..) | E::Const(n, _) => (*n).to_string(),
        E::Lit(v) => v.to_string(),
        E::Bin(op, l, r) => format!("{} {op} {}", p(l), p(r)),
        E::Not(x) => format!("~{}", p(x)),
        E::Neg(x) => format!("-{}", p(x)),
        E::Trit(x) => format!("t * {}", p(x)),
        E::If(c, t, f) => format!(
            "if {} {{ {} }} else {{ {} }}",
            if *c == C { "c" } else { "e" },
            text(t),
            text(f)
        ),
        E::As(x, s, w) => format!("{} as {}{w}", p(x), i(*s)),
        E::Bits(x, w) => format!("{} as bits<{w}>", p(x)),
        E::Range(x, hi, lo) => format!("{}[{hi}:{lo}]", p(x)),
    }
}

/// Seçimi okuyan ifadeler.
pub fn contexts(v: &E, signed: bool) -> Vec<E> {
    let (x, k) = if signed {
        (Q, E::Const("KS", true))
    } else {
        (Z, E::Const("K", false))
    };
    let mut out = vec![v.clone(), E::Not(Box::new(v.clone()))];
    for op in ["+", "-", "*", "/", "%", "&", "|", "^", "==", "<"] {
        out.push(bin(op, v.clone(), x.clone()));
        out.push(bin(op, v.clone(), E::Lit(5)));
        out.push(bin(op, v.clone(), k.clone()));
    }
    for op in ["-", "+", "<"] {
        out.push(bin(op, v.clone(), v.clone()));
    }
    for op in [">>", "<<"] {
        out.push(bin(op, v.clone(), E::Lit(1)));
    }
    let masked = bin("&", v.clone(), E::Lit(15));
    let sum = bin("+", v.clone(), x.clone());
    out.extend([
        bin("-", x.clone(), v.clone()),
        bin("/", masked, E::Lit(3)),
        bin("/", sum.clone(), E::Lit(3)),
        bin("*", bin("/", v.clone(), E::Lit(3)), x.clone()),
        bin("+", bin("-", v.clone(), x.clone()), x.clone()),
        bin("+", v.clone(), bin("+", x.clone(), x.clone())),
        E::Not(Box::new(sum)),
        E::If(D, Box::new(v.clone()), Box::new(x)),
        E::Bits(Box::new(v.clone()), 8),
        E::Range(Box::new(v.clone()), 6, 1),
    ]);
    if signed {
        out.push(E::Neg(Box::new(v.clone())));
    } else {
        out.push(bin(">>", B, v.clone()));
        out.push(bin("<<", B, v.clone()));
    }
    out
}

/// Bir biçim: hedefi ve (tipsiz `let`'te) `let`'e yazılan ifade.
pub struct Form {
    signed: bool,
    width: u32,
    expr: E,
    named: bool,
}

/// İfadenin hedefleri: tipsiz `let`, üç genişlikte atama, `as`, bölme ve
/// karşılaştırma.
pub fn readers(e: &E, signed: bool) -> Vec<Form> {
    let form = |width, expr, named| Form {
        signed,
        width,
        expr,
        named,
    };
    if compares(e) {
        return vec![Form {
            signed: false,
            width: 8,
            expr: e.clone(),
            named: false,
        }];
    }
    if matches!(e, E::Bits(..) | E::Range(..)) {
        return vec![Form {
            signed: false,
            width: 16,
            expr: E::As(
                Box::new(E::As(Box::new(e.clone()), false, width_of(e))),
                false,
                16,
            ),
            named: false,
        }];
    }
    let cast = |x: &E, w| E::As(Box::new(x.clone()), signed, w);
    vec![
        form(32, cast(e, 32), true),
        form(8, e.clone(), false),
        form(9, e.clone(), false),
        form(16, e.clone(), false),
        form(8, cast(e, 8), false),
        form(9, cast(e, 9), false),
        form(32, cast(e, 32), false),
        form(8, bin("/", e.clone(), E::Lit(3)), false),
        form(16, cast(&bin("/", e.clone(), E::Lit(3)), 16), false),
    ]
}

pub fn width_of(e: &E) -> u32 {
    match e {
        E::Bits(_, w) => *w,
        E::Range(_, hi, lo) => hi - lo + 1,
        _ => unreachable!("bits ya da aralık"),
    }
}

/// Karşılaştırma: `if … { 1 } else { 0 }` olarak yazılır, modelde değeri
/// aynı 1 ya da 0'dır.
pub fn compares(e: &E) -> bool {
    matches!(e, E::Bin("==" | "<", ..))
}

impl Form {
    pub fn body(&self, out: &str) -> String {
        if self.named {
            let E::As(inner, s, w) = &self.expr else {
                unreachable!("tipsiz let `as` ile okunur")
            };
            let p = if *s { "i" } else { "u" };
            return format!(
                "    let v_{out} = {}\n    {out} = v_{out} as {p}{w}\n",
                text(inner)
            );
        }
        if compares(&self.expr) {
            return format!("    {out} = if {} {{ 1 }} else {{ 0 }}\n", text(&self.expr));
        }
        format!("    {out} = {}\n", text(&self.expr))
    }

    fn port(&self, out: &str) -> String {
        let p = if self.signed { "i" } else { "u" };
        format!("    out {out} : {p}{}\n", self.width)
    }

    /// v0.2.0'ın değeri, çıkışın bit deseni.
    pub fn next(&self, input: &[i128]) -> Result<i128, Reject> {
        let v = written(&self.expr, self.signed, self.width, input)?;
        Ok(wrap(v, false, self.width))
    }
}

pub const HEAD: &str = "const K : u8 = 3\nconst KS : i8 = 3\n\n";

/// Bugün kabul edilen biçimin geçiş uyarıları; reddedilen `None`.
pub fn codes(form: &Form) -> Option<Vec<String>> {
    let src = format!(
        "{HEAD}module M {{\n{PORTS}{}{}}}\n",
        form.port("y"),
        form.body("y")
    );
    let parsed = parse(FileId(0), &src);
    assert!(parsed.diagnostics.is_empty(), "{src}");
    let found = analyze(&parsed.ast).diagnostics;
    if found.iter().any(|d| !d.code.is_warning()) {
        return None;
    }
    Some(found.iter().map(|d| d.code.as_str().to_string()).collect())
}

/// Köşeler: 0, 1, en büyük, işaret biti, 455'in girdileri. `z` ve `q`
/// bölendir, 0 olmaz.
pub fn inputs() -> Vec<[i128; 9]> {
    let mut out = Vec::new();
    // `t`: -128 olan köşede 1. `-1 * -128` kendi tipine sığmaz; bugünkü SV
    // onu bölgenin genişliğinde yazar (#819), bu taramaların konusu değil.
    let corners = [
        (255, 200, 1, 127, 127, 1, 1),
        (0, 1, 1, -128, -128, -1, 1),
        (0, 0, 255, 127, 1, -128, 1),
        (128, 128, 127, -128, 127, 127, 1),
        (1, 255, 200, -1, -128, 3, 1),
        (3, 8, 5, 1, -1, -3, -1),
        (254, 2, 3, 100, 100, 2, -1),
        (17, 0, 1, 0, 0, 1, 0),
    ];
    for (a, b, z, s, r, q, t) in corners {
        for ce in 0..4 {
            out.push([a, b, z, s, r, q, ce & 1, ce >> 1, t]);
        }
    }
    out
}

/// Biçimleri derler: geçiş uyarısı alan sayılır, almayan v0.2.0'da da
/// kabul edilmeli ve Verilator'da v0.2.0'ın değerini vermelidir. Sayılar:
/// uyarısız, uyarılı, uyarılı olup v0.2.0'da reddedilen.
pub fn scan(name: &str, forms: impl Iterator<Item = Form>) -> [usize; 3] {
    let inputs = inputs();
    let (mut quiet, mut warned, mut changing) = (Vec::new(), 0, 0);
    for form in forms {
        let Some(codes) = codes(&form) else {
            continue;
        };
        let rejected = form.next(&inputs[0]).err();
        if codes
            .iter()
            .any(|c| ["W2015", "W2016", "W2018", "W2019"].contains(&c.as_str()))
        {
            warned += 1;
            changing += usize::from(rejected.is_some());
            continue;
        }
        assert_eq!(rejected, None, "uyarısız ret: {}", form.body("y"));
        quiet.push(form);
    }
    let counts = [quiet.len(), warned, changing];
    eprintln!(
        "{name}: uyarısız {}, uyarılı {warned} (v0.2.0'da ret {changing})",
        quiet.len()
    );
    if tools::require(tools::Tool::Verilator).is_some() {
        simulate(name, &quiet, &inputs);
    }
    counts
}

/// Uyarısız biçimler tek modülün çıkışlarıdır; okundukları her girdide
/// v0.2.0'ın değerini vermeliler.
pub fn simulate(name: &str, forms: &[Form], inputs: &[[i128; 9]]) {
    let mut src = format!("{HEAD}module Scan {{\n{PORTS}");
    for (i, f) in forms.iter().enumerate() {
        src += &f.port(&format!("y{i}"));
    }
    for (i, f) in forms.iter().enumerate() {
        src += &f.body(&format!("y{i}"));
    }
    src += "}\n";
    // Her girdi kendi testinde: C++ derleyicisinin süresi işlevin boyuyla
    // doğrusaldan hızlı büyür.
    for (n, input) in inputs.iter().enumerate() {
        src += &format!("\ntest \"input {n}\" {{\n    let dut = Scan {{ }};\n");
        for (port, v) in ["a", "b", "z", "s", "r", "q"].iter().zip(input) {
            src += &format!("    dut.{port} = {};\n", wrap(*v, false, 8));
        }
        src += &format!(
            "    dut.c = {};\n    dut.e = {};\n    dut.t = {};\n    step(1);\n",
            input[C] == 1,
            input[D] == 1,
            wrap(input[T], false, 2)
        );
        // Biçim işaretsiz ve işaretli taşmanın köşelerinde (0, 1) ve öteki
        // altı köşenin ikisinde okunur; `c`/`e` çifti köşeden köşeye döner.
        let corner = n / 4;
        let here =
            |i: &usize| (i + corner) % 4 == n % 4 && (corner < 2 || (i / 4) % 3 == corner % 3);
        for (i, f) in forms.iter().enumerate().filter(|(i, _)| here(i)) {
            let v = f.next(input).expect("kabul edilen biçim");
            src += &format!("    assert_eq(dut.y{i}, {v});\n");
        }
        src += "}\n";
    }
    let dir = std::env::temp_dir().join(format!("volt-cutscan-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    std::fs::write(dir.join("scan_test.volt"), &src).expect("yaz");
    let output = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_TOOL_BACKEND", "local")
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1")
        .current_dir(&dir)
        .args(["test", "scan_test.volt", "--target-dir", "build"])
        .output()
        .expect("volt test");
    let _ = std::fs::remove_dir_all(&dir);
    let out = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(0), "{out}");
    let passed = format!("test result: ok. {} passed; 0 failed", inputs.len());
    assert!(out.contains(&passed), "{out}");
}
