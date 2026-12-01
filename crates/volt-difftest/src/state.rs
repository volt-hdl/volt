//! Durum (#458, aşama 2): register'lar, `on` bloğu, reset ve `prev()`
//! geçmişi; model vektör dizisi üzerinde çevrim çevrim koşar.
//!
//! Kaynaklar (derleyiciden bağımsız, ADR-0108 §1):
//!
//! - `sv-mapping.md` §3: `reg r : T = K`; reset değeri bir çalışma zamanı
//!   değeri okumaz (port, register, `let`, ... E2021; ADR-0151). Değer
//!   reset bloğunda yüklenir.
//! - `sv-mapping.md` §4, §7: `on clk { ... }` bloğunun reset dalı otomatik
//!   eklenir (senkron, aktif-yüksek `rst`); reset etkinken her register
//!   bildirimindeki değeri alır, değilse gövde çalışır. Atamalar `<=`'dir:
//!   bir kenarda bütün register'lar kenardan önceki değerlerle hesaplanır
//!   (§19.2: `on` bloğunda bir register'ı okuyan ifade güncellenmeden
//!   önceki değeri görür). Atanmayan register (`if c { r <= e }`, c
//!   yanlış) değerini tutar (§4'ün `if (enable) count <= ...` eşlemesi).
//! - `type-inference.md` §5, §6: reset değeri ve `r <= e` register'ın tipine
//!   check kipinde atanır (ADR-0041 itmesi `Model::check`/`eval_check`).
//! - `type-inference.md` §3.10, ADR-0040, ADR-0141: `prev(x)` ve
//!   `prev(x, N)` x'in tipindedir (esnek tipte doğal genişlik); değer bir
//!   (N) döngü önceki değerdir; yalnız kontratta, N >= 1 tamsayı literali
//!   (aksi E5017).
//! - ADR-0040 §5, ADR-0064 ("Ölçüm"): reset sonrası ilk döngüde `prev(x)`
//!   tanımsızdır; `--emit=sva`'nın `$past`'i reset içindeki örneği okur
//!   (araç tanımlı). Fark testi `--emit=sva --sva inline` derler: model
//!   ilk N döngüde `prev(x, N)`'i karşılaştırmaz (`None`).
//!
//! **Çevrim.** Testbench (`harness::testbench`) önce bir reset kenarı
//! üretir (`rst = 1`); sonra her vektör i için girişleri yazar, çıkışları
//! basar (girişler ve kenardan önceki durum: çevrim i) ve saatin yükselen
//! kenarını üretir. Kontratlar o kenarda örneklenir (`disable iff (rst)`):
//! çevrim i'nin değerleriyle. Kenar durumu i'den i + 1'e taşır.

use crate::ast::{BinOp, Expr, LitFmt, PortTy};
use crate::model::{Model, Reject, Ty};
use crate::print::{print, Style};
use crate::value::mask;

/// Bir register: havuzda bir yuva (`Expr::Port(slot)`, adı `p<slot>`),
/// sahibi olan ifade, sabit reset değeri ve `on` bloğundaki ataması.
#[derive(Clone, Debug, PartialEq)]
pub struct Reg {
    pub slot: usize,
    /// Register'ın tipi (yuvanın tipi).
    pub ty: PortTy,
    /// Register'ı okuyan ifadenin kimliği: satırları onundur.
    pub owner: usize,
    /// Reset değeri: soneksiz literal ya da `K as bits<N>`.
    pub reset: Expr,
    pub update: Update,
}

/// `on` bloğundaki atama.
#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    /// `r <= e`
    Set(Expr),
    /// `if c { r <= a }` (değer tutulur) ya da `if c { r <= a } else { r <= b }`.
    If(Expr, Expr, Option<Expr>),
}

impl Update {
    /// Atamanın okuduğu yuvalar (koşul dahil).
    pub fn reads(&self, out: &mut Vec<usize>) {
        match self {
            Update::Set(e) => e.ports(out),
            Update::If(c, a, b) => {
                c.ports(out);
                a.ports(out);
                if let Some(b) = b {
                    b.ports(out);
                }
            }
        }
    }

    /// Atanan ifadeler (koşul hariç).
    pub fn values(&self) -> Vec<&Expr> {
        match self {
            Update::Set(e) => vec![e],
            Update::If(_, a, b) => std::iter::once(a).chain(b.as_ref()).collect(),
        }
    }
}

impl Reg {
    /// `reg p<slot> : T = K` satırı.
    pub fn decl(&self) -> String {
        format!(
            "reg {} : {} = {}",
            crate::print::port_name(self.slot),
            self.ty.volt(),
            print(&self.reset, Style::Min)
        )
    }

    /// `on` bloğunun içindeki satırlar (girintisiz).
    pub fn body(&self) -> Vec<String> {
        let r = crate::print::port_name(self.slot);
        match &self.update {
            Update::Set(e) => vec![format!("{r} <= {}", print(e, Style::Min))],
            Update::If(c, a, None) => vec![format!(
                "if {} {{ {r} <= {} }}",
                print(c, Style::Min),
                print(a, Style::Min)
            )],
            Update::If(c, a, Some(b)) => vec![format!(
                "if {} {{ {r} <= {} }} else {{ {r} <= {} }}",
                print(c, Style::Min),
                print(a, Style::Min),
                print(b, Style::Min)
            )],
        }
    }

    /// Model register'ı geçerli sayıyor mu: reset değeri sabit ve tipe
    /// uyar, atanan her değer tipe check kipinde uyar, koşul `bool`.
    pub fn check(&self, ports: &[PortTy]) -> Result<(), Reject> {
        let model = Model { ports };
        let t = self.ty;
        if let Some(code) = reset_code(&model, &self.reset, t) {
            return Err(Reject::Invalid(code));
        }
        if let Update::If(c, ..) = &self.update {
            match model.synth(c)?.ty {
                Ty::Bool => {}
                _ => return Err(Reject::Invalid("E2003")),
            }
        }
        for v in self.update.values() {
            model.check(v, t)?;
        }
        Ok(())
    }
}

/// Reset değerinin tanısı (`sv-mapping.md` §3, ADR-0151): önce tipe
/// uyması (check kipi), sonra bir çalışma zamanı değeri okumaması. Port,
/// register (havuz yuvası) ve `let` (`Expr::Name`) çalışma zamanı
/// adlarıdır; literal ad değildir.
pub fn reset_code(model: &Model, init: &Expr, t: PortTy) -> Option<&'static str> {
    if let Err(Reject::Invalid(c)) = model.check(init, t) {
        return Some(c);
    }
    reads_runtime(init).then_some("E2021")
}

fn reads_runtime(e: &Expr) -> bool {
    matches!(e, Expr::Port(_) | Expr::Name(..)) || e.children().into_iter().any(reads_runtime)
}

/// `prev(x, N)`'in derinliğinin tanısı (ADR-0040 §2): N pozitif bir
/// tamsayı literali olmalı; değilse (sıfır, port, ifade) E5017.
pub fn prev_depth_code(depth: &Expr) -> Option<&'static str> {
    match depth {
        Expr::Lit(n, _) if *n >= 1 => None,
        _ => Some("E5017"),
    }
}

/// `prev()` RTL bağlamında (`let`, atama, `on` bloğu): E5017 (ADR-0040 §2).
pub const PREV_IN_RTL: &str = "E5017";

/// Bilinmeyen yuva (x) okumuyorsa ifadenin değeri.
pub fn eval_env(model: &Model, e: &Expr, env: &[Option<u128>]) -> Option<u128> {
    let mut read = Vec::new();
    e.ports(&mut read);
    if read.iter().any(|k| env[*k].is_none()) {
        return None;
    }
    let inp: Vec<u128> = env.iter().map(|v| v.unwrap_or(0)).collect();
    model.eval(e, &inp)
}

/// `eval_env`, check kipinde (`target`'e atanan değer).
pub fn eval_check_env(
    model: &Model,
    e: &Expr,
    target: PortTy,
    env: &[Option<u128>],
) -> Option<u128> {
    let mut read = Vec::new();
    e.ports(&mut read);
    if read.iter().any(|k| env[*k].is_none()) {
        return None;
    }
    let inp: Vec<u128> = env.iter().map(|v| v.unwrap_or(0)).collect();
    model
        .eval_check(e, target, &inp)
        .map(|v| v & mask(target.width()))
}

/// Reset değerinin örüntüsü (register'ın tipinde).
pub fn reset_value(model: &Model, r: &Reg) -> Option<u128> {
    let t = r.ty;
    model
        .eval_check(&r.reset, t, &[])
        .map(|v| v & mask(t.width()))
}

/// Bir kenarda register'ın yeni değeri: `env` çevrim i'nin değerleri
/// (girişler ve kenardan önceki durum).
pub fn next_value(model: &Model, r: &Reg, env: &[Option<u128>]) -> Option<u128> {
    let t = r.ty;
    match &r.update {
        Update::Set(e) => eval_check_env(model, e, t, env),
        Update::If(c, a, b) => match eval_env(model, c, env)? & 1 {
            1 => eval_check_env(model, a, t, env),
            _ => match b {
                Some(b) => eval_check_env(model, b, t, env),
                None => env[r.slot],
            },
        },
    }
}

/// Vektör dizisi üzerinde çevrim çevrim: `[çevrim][yuva]`. Giriş yuvası
/// vektörün değerini, register yuvası o çevrimin (kenardan önceki)
/// durumunu taşır; `None` bilinmeyen (x) değerdir. Çevrim 0 reset
/// değerleriyle başlar.
pub fn simulate(ports: &[PortTy], regs: &[Reg], vecs: &[Vec<u128>]) -> Vec<Vec<Option<u128>>> {
    let model = Model { ports };
    let mut state: Vec<Option<u128>> = regs.iter().map(|r| reset_value(&model, r)).collect();
    let mut out = Vec::with_capacity(vecs.len());
    for v in vecs {
        let mut env: Vec<Option<u128>> = ports
            .iter()
            .enumerate()
            .map(|(k, p)| v.get(k).map(|x| x & mask(p.width())))
            .collect();
        for (r, s) in regs.iter().zip(&state) {
            env[r.slot] = *s;
        }
        state = regs.iter().map(|r| next_value(&model, r, &env)).collect();
        out.push(env);
    }
    out
}

/// `prev()`'li kontratın sağ yanı (`invariant: prev(e, N) op sağ`).
#[derive(Clone, Debug, PartialEq)]
pub enum PrevRhs {
    /// Literal (`e`'nin doğal tipine sığar).
    Lit(i128),
    /// N halkalı gölge register zinciri: `t<id>p_1 <= e`,
    /// `t<id>p_k <= t<id>p_(k-1)`; reset değeri 0. Karşılaştırma son halkayla.
    Shadow,
    /// İfadenin kendisi (aynı çevrimdeki değeri).
    Now,
}

/// `invariant: prev(e, N) op sağ` biçimi (P).
#[derive(Clone, Debug, PartialEq)]
pub struct PrevForm {
    pub depth: u32,
    /// N = 1 iken `prev(e, 1)` mi (yoksa `prev(e)`)?
    pub explicit: bool,
    pub op: BinOp,
    pub rhs: PrevRhs,
}

/// Gölge zincirinin k'inci halkasının adı.
pub fn shadow_name(id: usize, k: u32) -> String {
    format!("t{id}p_{k}")
}

impl PrevForm {
    /// `prev(e)` ya da `prev(e, N)`.
    pub fn prev_text(&self, e: &Expr) -> String {
        if self.depth == 1 && !self.explicit {
            format!("prev({})", print(e, Style::Min))
        } else {
            format!("prev({}, {})", print(e, Style::Min), self.depth)
        }
    }

    pub fn rhs_text(&self, id: usize, e: &Expr) -> String {
        match &self.rhs {
            PrevRhs::Lit(k) if *k < 0 => format!("({k})"),
            PrevRhs::Lit(k) => format!("{k}"),
            PrevRhs::Shadow => shadow_name(id, self.depth),
            PrevRhs::Now => crate::print::print_operand(e, self.op, Style::Min),
        }
    }

    /// Kontrat satırı (girintisiz).
    pub fn contract(&self, id: usize, e: &Expr) -> String {
        format!(
            "invariant: {} {} {}",
            self.prev_text(e),
            self.op.sym(),
            self.rhs_text(id, e)
        )
    }

    /// Gölge zincirinin bildirimleri ve `on` bloğu (girintisiz), yoksa boş.
    pub fn shadow_lines(&self, id: usize, e: &Expr, nat: PortTy) -> Vec<String> {
        if self.rhs != PrevRhs::Shadow {
            return Vec::new();
        }
        let reset = shadow_reset(nat).map_or("0".into(), |r| print(&r, Style::Min));
        let mut out: Vec<String> = (1..=self.depth)
            .map(|k| format!("reg {} : {} = {reset}", shadow_name(id, k), nat.volt()))
            .collect();
        out.push("on clk {".into());
        out.push(format!(
            "    {} <= {}",
            shadow_name(id, 1),
            print(e, Style::Min)
        ));
        for k in 2..=self.depth {
            out.push(format!(
                "    {} <= {}",
                shadow_name(id, k),
                shadow_name(id, k - 1)
            ));
        }
        out.push("}".into());
        out
    }

    /// Model biçimi geçerli sayıyor mu (`e`'nin doğal tipi `nat`)?
    /// Karşılaştırma sentezle denetlenir: `prev(e, N)` doğal tipte bir
    /// yuva, sağ yan aynı tipte (§3.10: `prev(x: T) -> T`).
    pub fn valid(&self, ports: &[PortTy], e: &Expr, nat: PortTy) -> bool {
        if self.depth == 0 {
            return false;
        }
        if self.rhs == PrevRhs::Shadow && shadow_reset(nat).is_none() {
            return false;
        }
        let (ext, cmp) = self.comparison(ports, e, nat);
        (Model { ports: &ext })
            .synth(&cmp)
            .is_ok_and(|t| t.ty == Ty::Bool)
    }

    /// Karşılaştırma, genişletilmiş yuvalarla: `prev(e, N)` yuvası
    /// (`ports.len()`), gölge halkası (`ports.len() + 1`).
    fn comparison(&self, ports: &[PortTy], e: &Expr, nat: PortTy) -> (Vec<PortTy>, Expr) {
        let mut ext = ports.to_vec();
        ext.push(nat);
        ext.push(nat);
        let lhs = Expr::Port(ports.len());
        let rhs = match &self.rhs {
            PrevRhs::Lit(k) => Expr::Lit(*k, LitFmt::Dec),
            PrevRhs::Shadow => Expr::Port(ports.len() + 1),
            PrevRhs::Now => e.clone(),
        };
        (ext, Expr::bin(self.op, lhs, rhs))
    }

    /// Her çevrimde kontratın değeri: `None` karşılaştırılmaz (ilk N
    /// çevrim, ADR-0040 §5; ya da bir değer x).
    pub fn truth(
        &self,
        ports: &[PortTy],
        e: &Expr,
        nat: PortTy,
        envs: &[Vec<Option<u128>>],
    ) -> Vec<Option<bool>> {
        let model = Model { ports };
        let shadow = self.shadow(ports, e, nat, envs);
        let (ext, cmp) = self.comparison(ports, e, nat);
        let ext_model = Model { ports: &ext };
        let n = self.depth as usize;
        (0..envs.len())
            .map(|i| {
                if i < n {
                    return None;
                }
                let past = eval_env(&model, e, &envs[i - n])?;
                let mut env = envs[i].clone();
                env.push(Some(past & mask(nat.width())));
                env.push(shadow.get(i).copied().flatten());
                eval_env(&ext_model, &cmp, &env).map(|v| v & 1 == 1)
            })
            .collect()
    }

    /// Gölge zincirinin son halkası her çevrimde (kenardan önce); gölge
    /// yoksa boş. Register olarak çevrim çevrim hesaplanır: reset 0, ilk
    /// halka `e`'yi (check kipinde, `nat`'a), sonrakiler öncekini alır.
    fn shadow(
        &self,
        ports: &[PortTy],
        e: &Expr,
        nat: PortTy,
        envs: &[Vec<Option<u128>>],
    ) -> Vec<Option<u128>> {
        if self.rhs != PrevRhs::Shadow {
            return Vec::new();
        }
        let model = Model { ports };
        let reset = shadow_reset(nat).and_then(|r| model.eval_check(&r, nat, &[]));
        let mut ring = vec![reset; self.depth as usize];
        let mut out = Vec::with_capacity(envs.len());
        for env in envs {
            out.push(*ring.last().expect("derinlik >= 1"));
            let head = eval_check_env(&model, e, nat, env);
            ring.rotate_right(1);
            ring[0] = head;
        }
        out
    }
}

/// Gölge halkasının reset değeri: tam sayı ve Trit `0`, `bits<N>`
/// `0 as bits<N>`; `bool`'un literali yok (gölge üretilmez).
pub fn shadow_reset(nat: PortTy) -> Option<Expr> {
    match nat {
        PortTy::UInt(_) | PortTy::SInt(_) | PortTy::Trit => Some(Expr::Lit(0, LitFmt::Dec)),
        PortTy::Bits(w) => Some(Expr::cast(Expr::WideLit(0, LitFmt::Hex), PortTy::Bits(w))),
        PortTy::Bool => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::UnOp;

    fn p(k: usize) -> Expr {
        Expr::Port(k)
    }

    fn lit(v: i128) -> Expr {
        Expr::Lit(v, LitFmt::Dec)
    }

    /// Elle hesaplanmış küçük dizi: sayaç `r : u3 = 5`, `r <= r + p0`
    /// (u3'e itilir, 8'de sarar). p0 = 1, 2, 3, 0 → r = 5, 6, 0, 3, 3.
    #[test]
    fn a_counter_starts_at_its_reset_value_and_wraps_at_its_width() {
        let ports = [PortTy::UInt(3), PortTy::UInt(3)];
        let r = Reg {
            slot: 1,
            ty: ports[1],
            owner: 0,
            reset: lit(5),
            update: Update::Set(Expr::bin(BinOp::Add, p(1), p(0))),
        };
        assert_eq!(r.check(&ports), Ok(()));
        let vecs = vec![vec![1, 0], vec![2, 0], vec![3, 0], vec![0, 0], vec![7, 0]];
        let envs = simulate(&ports, &[r], &vecs);
        let got: Vec<Option<u128>> = envs.iter().map(|e| e[1]).collect();
        assert_eq!(got, vec![Some(5), Some(6), Some(0), Some(3), Some(3)]);
        // Giriş yuvası vektörün değeri.
        assert_eq!(envs[2][0], Some(3));
    }

    /// `if c { r <= a }`: c yanlışken değer tutulur; `else` dalı atar.
    /// İşaretli register: `r : i4 = -2`.
    #[test]
    fn a_conditional_assignment_holds_or_takes_the_else_branch() {
        let ports = [
            PortTy::Bool,
            PortTy::SInt(4),
            PortTy::SInt(4),
            PortTy::SInt(4),
        ];
        let hold = Reg {
            slot: 2,
            ty: ports[2],
            owner: 0,
            reset: lit(-2),
            update: Update::If(p(0), p(1), None),
        };
        let both = Reg {
            slot: 3,
            ty: ports[3],
            owner: 0,
            reset: lit(0),
            update: Update::If(p(0), p(1), Some(Expr::un(UnOp::BitNot, p(1)))),
        };
        assert_eq!(hold.check(&ports), Ok(()));
        assert_eq!(both.check(&ports), Ok(()));
        // (c, a): (0, 3), (1, 3), (0, 5), (1, -8)
        let vecs = vec![
            vec![0, 3, 0, 0],
            vec![1, 3, 0, 0],
            vec![0, 5, 0, 0],
            vec![1, 0x8, 0, 0],
            vec![0, 0, 0, 0],
        ];
        let envs = simulate(&ports, &[hold, both], &vecs);
        let h: Vec<Option<u128>> = envs.iter().map(|e| e[2]).collect();
        let b: Vec<Option<u128>> = envs.iter().map(|e| e[3]).collect();
        // -2 = 0xE; tutar, 3 alır, tutar, -8 alır.
        assert_eq!(h, vec![Some(0xE), Some(0xE), Some(3), Some(3), Some(8)]);
        // 0; ~3 = 0xC; 3; ~5 = 0xA; -8 = 8.
        assert_eq!(b, vec![Some(0), Some(0xC), Some(3), Some(0xA), Some(8)]);
    }

    /// İki register aynı kenarda eski değerlerle güncellenir (`<=`):
    /// `a <= b`, `b <= a` yer değiştirir.
    #[test]
    fn registers_update_from_the_values_before_the_edge() {
        let ports = [PortTy::UInt(4), PortTy::UInt(4)];
        let a = Reg {
            slot: 0,
            ty: ports[0],
            owner: 0,
            reset: lit(1),
            update: Update::Set(p(1)),
        };
        let b = Reg {
            slot: 1,
            ty: ports[1],
            owner: 0,
            reset: lit(9),
            update: Update::Set(p(0)),
        };
        let envs = simulate(&ports, &[a, b], &vec![vec![0, 0]; 4]);
        let got: Vec<(Option<u128>, Option<u128>)> = envs.iter().map(|e| (e[0], e[1])).collect();
        assert_eq!(
            got,
            vec![
                (Some(1), Some(9)),
                (Some(9), Some(1)),
                (Some(1), Some(9)),
                (Some(9), Some(1))
            ]
        );
    }

    /// Bilinmeyen değer (sıfıra bölme, x) register'a girer ve okunduğu
    /// yerde karşılaştırılmaz; register yeniden atanınca bilinir.
    #[test]
    fn an_unknown_value_poisons_the_register_until_it_is_assigned_again() {
        let ports = [PortTy::UInt(4), PortTy::UInt(4), PortTy::Bool];
        let r = Reg {
            slot: 1,
            ty: ports[1],
            owner: 0,
            reset: lit(0),
            update: Update::If(p(2), Expr::bin(BinOp::Div, lit(8), p(0)), Some(p(1))),
        };
        let vecs = vec![
            vec![0, 0, 1], // 8 / 0: x
            vec![2, 0, 0], // tutar (else r <= r): x
            vec![2, 0, 1], // 8 / 2 = 4
            vec![0, 0, 0],
        ];
        let envs = simulate(&ports, &[r], &vecs);
        let got: Vec<Option<u128>> = envs.iter().map(|e| e[1]).collect();
        assert_eq!(got, vec![Some(0), None, None, Some(4)]);
    }

    /// `bits<N>` register'ı `K as bits<N>` reset değeriyle; `~r` her
    /// kenarda tersler.
    #[test]
    fn a_bits_register_resets_to_its_cast_literal() {
        let ports = [PortTy::Bits(4)];
        let r = Reg {
            slot: 0,
            ty: ports[0],
            owner: 0,
            reset: Expr::cast(Expr::WideLit(0xA, LitFmt::Hex), PortTy::Bits(4)),
            update: Update::Set(Expr::un(UnOp::BitNot, p(0))),
        };
        assert_eq!(r.check(&ports), Ok(()));
        assert_eq!(r.decl(), "reg p0 : bits<4> = 0xA as bits<4>");
        assert_eq!(r.body(), vec!["p0 <= ~p0".to_string()]);
        let envs = simulate(&ports, &[r], &vec![vec![0]; 3]);
        let got: Vec<Option<u128>> = envs.iter().map(|e| e[0]).collect();
        assert_eq!(got, vec![Some(0xA), Some(0x5), Some(0xA)]);
    }

    /// Reset değeri bir çalışma zamanı değeri okursa E2021; önce tip
    /// (E2001 gibi) gelir (ADR-0151).
    #[test]
    fn a_reset_value_that_reads_a_signal_is_e2021() {
        let ports = [PortTy::UInt(8), PortTy::UInt(8)];
        let m = Model { ports: &ports };
        assert_eq!(reset_code(&m, &lit(3), PortTy::UInt(8)), None);
        assert_eq!(reset_code(&m, &p(0), PortTy::UInt(8)), Some("E2021"));
        let e = Expr::bin(BinOp::Xor, p(0), lit(1));
        assert_eq!(reset_code(&m, &e, PortTy::UInt(8)), Some("E2021"));
        let named = Expr::Name("s".into(), Box::new(lit(1)));
        assert_eq!(reset_code(&m, &named, PortTy::UInt(8)), Some("E2021"));
        // Tip önce: u8 hedefe 9 bit, E2001.
        let wide = Expr::un(UnOp::Neg, Expr::cast(p(0), PortTy::SInt(8)));
        assert_eq!(reset_code(&m, &wide, PortTy::SInt(8)), Some("E2001"));
        let r = Reg {
            slot: 1,
            ty: ports[1],
            owner: 0,
            reset: p(0),
            update: Update::Set(p(0)),
        };
        assert_eq!(r.check(&ports), Err(Reject::Invalid("E2021")));
    }

    #[test]
    fn a_prev_depth_must_be_a_positive_literal() {
        assert_eq!(prev_depth_code(&lit(1)), None);
        assert_eq!(prev_depth_code(&lit(4)), None);
        assert_eq!(prev_depth_code(&lit(0)), Some("E5017"));
        assert_eq!(prev_depth_code(&p(0)), Some("E5017"));
        assert_eq!(PREV_IN_RTL, "E5017");
    }

    /// #413'ün biçimi, elle: `a`, `b` : u8; `prev(a + b) != 300` 9 bitte
    /// (§3.10). a + b = 150 + 150 = 300 olan çevrimden sonraki çevrimde
    /// yanlış; ilk çevrimde karşılaştırılmaz (ADR-0040 §5).
    #[test]
    fn prev_of_a_sum_keeps_the_carry() {
        let ports = [PortTy::UInt(8), PortTy::UInt(8)];
        let e = Expr::bin(BinOp::Add, p(0), p(1));
        let f = PrevForm {
            depth: 1,
            explicit: false,
            op: BinOp::Ne,
            rhs: PrevRhs::Lit(300),
        };
        assert!(f.valid(&ports, &e, PortTy::UInt(9)));
        assert_eq!(f.contract(4, &e), "invariant: prev(p0 + p1) != 300");
        let vecs = vec![vec![150, 150], vec![22, 22], vec![1, 2], vec![255, 45]];
        let envs = simulate(&ports, &[], &vecs);
        // 8 bitte 300 = 44: 22 + 22 = 44 çevrimi yanlış olmamalı.
        assert_eq!(
            f.truth(&ports, &e, PortTy::UInt(9), &envs),
            vec![None, Some(false), Some(true), Some(true)]
        );
        // Literal doğal genişliğe sığmalı: 600 u9'a sığmaz.
        let big = PrevForm {
            rhs: PrevRhs::Lit(600),
            ..f
        };
        assert!(!big.valid(&ports, &e, PortTy::UInt(9)));
    }

    /// İşaretli `prev`: `sa : i8`, `prev(sa, 2) < 0`; -1 iki çevrim sonra
    /// doğru (işaretsiz okunsa 255 < 0 yanlış olurdu).
    #[test]
    fn prev_of_a_signed_value_compares_signed() {
        let ports = [PortTy::SInt(8)];
        let f = PrevForm {
            depth: 2,
            explicit: true,
            op: BinOp::Lt,
            rhs: PrevRhs::Lit(0),
        };
        assert!(f.valid(&ports, &p(0), PortTy::SInt(8)));
        assert_eq!(f.contract(0, &p(0)), "invariant: prev(p0, 2) < 0");
        let vecs = vec![vec![0xFF], vec![1], vec![0x80], vec![0], vec![0]];
        let envs = simulate(&ports, &[], &vecs);
        assert_eq!(
            f.truth(&ports, &p(0), PortTy::SInt(8), &envs),
            vec![None, None, Some(true), Some(false), Some(true)]
        );
    }

    /// Gölge zinciri: `prev(e, 3) == t<id>p_3` üçüncü çevrimden sonra hep
    /// doğru; zincirin reset değeri 0, ilk üç çevrim karşılaştırılmaz.
    #[test]
    fn the_shadow_chain_equals_prev_after_its_depth() {
        let ports = [PortTy::UInt(4), PortTy::UInt(4)];
        let e = Expr::bin(BinOp::Sub, p(0), p(1)); // u5, sarar
        let f = PrevForm {
            depth: 3,
            explicit: true,
            op: BinOp::Eq,
            rhs: PrevRhs::Shadow,
        };
        assert!(f.valid(&ports, &e, PortTy::UInt(5)));
        assert_eq!(f.contract(7, &e), "invariant: prev(p0 - p1, 3) == t7p_3");
        assert_eq!(
            f.shadow_lines(7, &e, PortTy::UInt(5)),
            vec![
                "reg t7p_1 : u5 = 0",
                "reg t7p_2 : u5 = 0",
                "reg t7p_3 : u5 = 0",
                "on clk {",
                "    t7p_1 <= p0 - p1",
                "    t7p_2 <= t7p_1",
                "    t7p_3 <= t7p_2",
                "}"
            ]
        );
        let vecs: Vec<Vec<u128>> = (0..8).map(|i| vec![i % 16, (3 * i) % 16]).collect();
        let envs = simulate(&ports, &[], &vecs);
        let t = f.truth(&ports, &e, PortTy::UInt(5), &envs);
        assert_eq!(&t[..3], &[None, None, None]);
        assert!(t[3..].iter().all(|v| *v == Some(true)), "{t:?}");
        // Gölge: çevrim 3'te ilk çevrimin değeri, 0 - 0 = 0; çevrim 4'te
        // 1 - 3 = -2, u5'te 30.
        let sh = f.shadow(&ports, &e, PortTy::UInt(5), &envs);
        assert_eq!(&sh[..5], &[Some(0), Some(0), Some(0), Some(0), Some(30)]);
    }

    /// Atamanın okuduğu yuvalar koşul ve iki dal; atanan değerler koşulsuz.
    /// `if`/`else` satırının metni.
    #[test]
    fn an_update_reads_its_condition_and_both_branches() {
        let u = Update::If(p(0), p(1), Some(p(2)));
        let mut r = Vec::new();
        u.reads(&mut r);
        assert_eq!(r, vec![0, 1, 2]);
        assert_eq!(u.values(), vec![&p(1), &p(2)]);
        let mut r = Vec::new();
        Update::Set(p(3)).reads(&mut r);
        assert_eq!(r, vec![3]);
        assert_eq!(Update::If(p(0), p(1), None).values(), vec![&p(1)]);
        let reg = Reg {
            slot: 1,
            ty: PortTy::UInt(4),
            owner: 0,
            reset: lit(0),
            update: u,
        };
        assert_eq!(
            reg.body(),
            vec!["if p0 { p1 <= p1 } else { p1 <= p2 }".to_string()]
        );
    }

    /// Model register'ı reddeder: atanan değer tipe sığmaz (E2001), koşul
    /// `bool` değil (E2003), `else` dalı tipe uymaz.
    #[test]
    fn a_register_with_an_ill_typed_update_is_invalid() {
        let ports = [PortTy::Bool, PortTy::UInt(4), PortTy::UInt(8)];
        let reg = |update| Reg {
            slot: 1,
            ty: PortTy::UInt(4),
            owner: 0,
            reset: lit(0),
            update,
        };
        assert_eq!(
            reg(Update::Set(p(2))).check(&ports),
            Err(Reject::Invalid("E2001"))
        );
        assert_eq!(
            reg(Update::If(p(1), p(1), None)).check(&ports),
            Err(Reject::Invalid("E2003"))
        );
        assert_eq!(
            reg(Update::If(p(0), p(1), Some(p(2)))).check(&ports),
            Err(Reject::Invalid("E2001"))
        );
        assert_eq!(
            reg(Update::If(p(0), p(1), Some(p(1)))).check(&ports),
            Ok(())
        );
    }

    /// Yazım: `prev(e, 1)` (açık), negatif literal parantezde, gölgesiz
    /// biçimin zinciri yok; derinlik 0 geçersiz.
    #[test]
    fn the_invariant_text_and_its_edge_cases() {
        let ports = [PortTy::SInt(4)];
        let f = PrevForm {
            depth: 1,
            explicit: true,
            op: BinOp::Gt,
            rhs: PrevRhs::Lit(-3),
        };
        assert!(f.valid(&ports, &p(0), PortTy::SInt(4)));
        assert_eq!(f.contract(2, &p(0)), "invariant: prev(p0, 1) > (-3)");
        assert!(f.shadow_lines(2, &p(0), PortTy::SInt(4)).is_empty());
        let zero = PrevForm {
            depth: 0,
            ..f.clone()
        };
        assert!(!zero.valid(&ports, &p(0), PortTy::SInt(4)));
        let now = PrevForm {
            explicit: false,
            rhs: PrevRhs::Now,
            ..f
        };
        let e = Expr::un(UnOp::Neg, p(0));
        assert_eq!(now.contract(2, &e), "invariant: prev(-p0) > -p0");
        // p0 = 1, 2, -1, 3 → -p0 (i5) = -1, -2, 1, -3: -1 > -2, -2 > 1,
        // 1 > -3.
        assert!(now.valid(&ports, &e, PortTy::SInt(5)));
        let envs = simulate(&ports, &[], &[vec![1], vec![2], vec![0xF], vec![3]]);
        assert_eq!(
            now.truth(&ports, &e, PortTy::SInt(5), &envs),
            vec![None, Some(true), Some(false), Some(true)]
        );
        assert_eq!(shadow_name(12, 3), "t12p_3");
        assert_eq!(shadow_reset(PortTy::Bool), None);
        assert_eq!(
            shadow_reset(PortTy::Bits(3)),
            Some(Expr::cast(Expr::WideLit(0, LitFmt::Hex), PortTy::Bits(3)))
        );
    }

    /// Karşılaştırmanın yuvaları: `prev(e, N)` `ports.len()`'te, gölge
    /// halkası ayrı bir yuvada (`ports.len() + 1`), ikisi de doğal tipte.
    #[test]
    fn the_shadow_has_its_own_slot_in_the_comparison() {
        let ports = [PortTy::UInt(3), PortTy::Bool];
        let f = PrevForm {
            depth: 2,
            explicit: true,
            op: BinOp::Eq,
            rhs: PrevRhs::Shadow,
        };
        let (ext, cmp) = f.comparison(&ports, &p(0), PortTy::UInt(3));
        assert_eq!(ext.len(), 4);
        assert_eq!(&ext[2..], &[PortTy::UInt(3), PortTy::UInt(3)]);
        assert_eq!(cmp, Expr::bin(BinOp::Eq, p(2), p(3)));
    }

    /// `bool`'un gölgesi yok; literal yalnız sayısal ve Trit'te.
    #[test]
    fn bool_has_no_shadow_and_no_literal_comparison() {
        let ports = [PortTy::Bool, PortTy::Bits(5), PortTy::Trit];
        let shadow = PrevForm {
            depth: 1,
            explicit: false,
            op: BinOp::Eq,
            rhs: PrevRhs::Shadow,
        };
        assert!(!shadow.valid(&ports, &p(0), PortTy::Bool));
        assert!(shadow.valid(&ports, &p(1), PortTy::Bits(5)));
        assert!(shadow.valid(&ports, &p(2), PortTy::Trit));
        let now = PrevForm {
            rhs: PrevRhs::Now,
            op: BinOp::Ne,
            ..shadow.clone()
        };
        assert!(now.valid(&ports, &p(0), PortTy::Bool));
        let lit1 = PrevForm {
            rhs: PrevRhs::Lit(1),
            ..shadow.clone()
        };
        assert!(!lit1.valid(&ports, &p(0), PortTy::Bool));
        assert!(lit1.valid(&ports, &p(2), PortTy::Trit));
        assert!(!PrevForm {
            rhs: PrevRhs::Lit(2),
            ..shadow
        }
        .valid(&ports, &p(2), PortTy::Trit));
    }
}
