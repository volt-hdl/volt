//! Aşama 2 (#458): register, `prev()` ve `prev()`'li değişmez, Verilator'suz.
//! Üretecin register'ları modelde geçerlidir ve ifadelerindir; modülün
//! satırları sahiplerine eşlenir; Verilator'ın kontrat iletisi çevrime
//! eşlenir; model elle hesaplanmış dizilerle çevrim çevrim koşar.

use std::collections::BTreeMap;

use volt_difftest::ast::{BinOp, Expr, LitFmt, PortTy};
use volt_difftest::harness::{build, cycle_times, sv_owners_with, testbench, Case, Kind, Variant};
use volt_difftest::rng::Rng;
use volt_difftest::run::{assertion_failure, generate_batch, Batch, Config};
use volt_difftest::state::{simulate, PrevForm, PrevRhs, Reg, Update};

fn p(k: usize) -> Expr {
    Expr::Port(k)
}

fn lit(v: i128) -> Expr {
    Expr::Lit(v, LitFmt::Dec)
}

/// CI tohumunun ilk iki toplu koşusu: register'lar geçerli ifadelerindir,
/// modelde geçerlidir; reset değeri sabittir ve tipine sığar; yuvaları
/// başka bir ifade okumaz.
#[test]
fn generated_registers_belong_to_one_valid_expression() {
    let mut rng = Rng::new(Config::DEFAULT_SEED);
    let mut seen = 0;
    let mut own = 0;
    for _ in 0..2 {
        let b = generate_batch(&mut rng, 250, 16);
        let mut owner_of: BTreeMap<usize, usize> = BTreeMap::new();
        for c in &b.cases {
            assert!(c.is_valid() || c.regs.is_empty(), "{:?}", c.kind);
            assert_eq!(c.variants.contains(&Variant::S), !c.regs.is_empty());
            for r in &c.regs {
                seen += 1;
                assert_eq!(r.owner, c.id);
                assert_eq!(r.ty, b.ports[r.slot]);
                assert_eq!(r.check(&b.ports), Ok(()), "{r:?}");
                assert!(
                    matches!(r.ty, PortTy::UInt(_) | PortTy::SInt(_) | PortTy::Bits(_)),
                    "{r:?}"
                );
                owner_of.insert(r.slot, c.id);
                let mut reads = Vec::new();
                r.update.reads(&mut reads);
                if reads.contains(&r.slot) {
                    own += 1;
                }
            }
        }
        // Bir ifadenin okuduğu register yuvası yalnız onundur.
        for c in &b.cases {
            let mut read = Vec::new();
            c.expr.ports(&mut read);
            for k in read {
                if let Some(o) = owner_of.get(&k) {
                    assert_eq!(*o, c.id, "p{k} {:?}", c.expr);
                }
            }
        }
        // Çevrimler: giriş yuvası vektörün değeri, çevrim 0'da register
        // reset değerinde.
        assert_eq!(b.envs.len(), 16);
        for c in &b.cases {
            for r in &c.regs {
                let m = volt_difftest::model::Model { ports: &b.ports };
                assert_eq!(b.envs[0][r.slot], volt_difftest::state::reset_value(&m, r));
            }
        }
    }
    assert!(seen > 40, "{seen} register");
    assert!(own > 5, "{own} register kendini okuyor");
}

fn counter_case(ports: &[PortTy]) -> Case {
    let mut rng = Rng::new(3);
    let e = Expr::bin(BinOp::Add, p(0), p(1));
    let mut c = Case::new(5, e.clone(), ports, &mut rng);
    assert!(c.is_valid());
    c.set_regs(vec![Reg {
        slot: 1,
        ty: ports[1],
        owner: 5,
        reset: lit(3),
        update: Update::If(
            Expr::Index(Box::new(p(0)), Box::new(lit(0))),
            Expr::bin(BinOp::Add, p(1), lit(1)),
            None,
        ),
    }]);
    c.set_prev(
        PrevForm {
            depth: 2,
            explicit: true,
            op: BinOp::Eq,
            rhs: PrevRhs::Shadow,
        },
        ports,
    );
    c
}

/// Modül: register'lar ve gölge zinciri deyimlerin başında, değişmez
/// kontratların arasında; satırlar ifadenin S ve P biçimlerinin; register
/// yuvası giriş portu değildir.
#[test]
fn the_module_declares_the_registers_and_the_invariant() {
    let ports = [PortTy::UInt(8), PortTy::UInt(8)];
    let c = counter_case(&ports);
    assert!(c.variants.contains(&Variant::P), "{:?}", c.variants);
    assert_eq!(c.variants.last(), Some(&Variant::S));
    let b = build(std::slice::from_ref(&c), &ports);
    let lines: Vec<&str> = b.text.lines().collect();
    assert!(lines.contains(&"    in p0 : u8"), "{}", b.text);
    // Dt'nin gövdesi (r biçiminin modülü kendi portlarını bildirir).
    let dt = &lines[..lines.iter().position(|l| *l == "}").unwrap()];
    assert!(
        !dt.iter().any(|l| l.starts_with("    in p1 ")),
        "{}",
        b.text
    );
    assert_eq!(b.inputs, vec![0]);
    assert_eq!(b.reg_owner.get(&1), Some(&Some(5)));
    assert_eq!(b.invariants, vec![5]);
    let own = |text: &str| {
        let at = lines
            .iter()
            .position(|l| *l == text)
            .unwrap_or_else(|| panic!("{text}\n{}", b.text));
        b.line_owner[at]
    };
    assert_eq!(
        own("    invariant: prev(p0 + p1, 2) == t5p_2"),
        Some((5, Variant::P))
    );
    assert_eq!(own("    reg p1 : u8 = 3"), Some((5, Variant::S)));
    assert_eq!(
        own("        if p0[0] { p1 <= p1 + 1 }"),
        Some((5, Variant::S))
    );
    assert_eq!(own("    reg t5p_2 : u9 = 0"), Some((5, Variant::P)));
    assert_eq!(own("        t5p_1 <= p0 + p1"), Some((5, Variant::P)));
    assert_eq!(own("        t5p_2 <= t5p_1"), Some((5, Variant::P)));
    // Kontratlar deyimlerden önce (grammar §4 `ModuleBody`).
    let inv = lines.iter().position(|l| l.contains("invariant:")).unwrap();
    let reg = lines.iter().position(|l| l.contains("reg ")).unwrap();
    assert!(inv < reg, "{}", b.text);
    // Testbench çevrimin kenar zamanını basar ve register'ı sürmez.
    let tb = testbench(&b, &ports, 4);
    assert!(tb.contains("$display(\"C %0d %0t\", i, $time);"), "{tb}");
    assert!(!tb.contains(" p1;"), "{tb}");
    // Rapor metni register'ları ve gölge zincirini gösterir.
    assert!(c.variant_text(Variant::S).contains("reg p1 : u8 = 3"));
    assert!(c.variant_text(Variant::P).contains("t5p_1 <= p0 + p1"));
}

/// Model, sayaç register'ını ve değişmezi elle hesaplanmış diziyle:
/// p1 = 3; p0'ın 0. biti 1 olan kenarda artar. `prev(p0 + p1, 2)` ile
/// gölge zinciri ikinci çevrimden sonra eşit.
#[test]
fn the_model_runs_the_register_and_the_invariant_cycle_by_cycle() {
    let ports = vec![PortTy::UInt(8), PortTy::UInt(8)];
    let c = counter_case(&ports);
    let vecs = vec![vec![1, 0], vec![2, 0], vec![3, 0], vec![5, 0], vec![0, 0]];
    let b = Batch::with_regs(vec![c], ports.clone(), vecs, Vec::new());
    let r: Vec<Option<u128>> = b.envs.iter().map(|e| e[1]).collect();
    // 3; kenar 0 (p0 = 1) → 4; kenar 1 (2) tutar; kenar 2 (3) → 5; kenar 3 (5) → 6.
    assert_eq!(r, vec![Some(3), Some(4), Some(4), Some(5), Some(6)]);
    let m = volt_difftest::model::Model { ports: &ports };
    let c = &b.cases[0];
    // a biçimi: p0 + p1 her çevrimde register'ın o çevrimdeki değeriyle.
    let a: Vec<Option<u128>> = b
        .envs
        .iter()
        .map(|e| c.expected_env(Variant::A, &m, e))
        .collect();
    assert_eq!(a, vec![Some(4), Some(6), Some(7), Some(10), Some(6)]);
    assert_eq!(
        c.prev_truth(&ports, &b.envs),
        vec![None, None, Some(true), Some(true), Some(true)]
    );
}

/// Bilinmeyen register değeri (x) okuyan ifade karşılaştırılmaz; sözleşme
/// (g) x'li ifadede konmaz.
#[test]
fn an_unknown_register_value_is_not_compared() {
    let ports = vec![PortTy::UInt(4), PortTy::UInt(4)];
    let mut rng = Rng::new(1);
    let mut c = Case::new(0, Expr::bin(BinOp::Xor, p(1), p(0)), &ports, &mut rng);
    c.set_regs(vec![Reg {
        slot: 1,
        ty: PortTy::UInt(4),
        owner: 0,
        reset: lit(0),
        update: Update::Set(Expr::bin(BinOp::Div, lit(7), p(0))),
    }]);
    // `ensures` register okumaz (E1001): g yok.
    assert!(!c.variants.contains(&Variant::G), "{:?}", c.variants);
    let vecs = vec![vec![0, 0], vec![1, 0], vec![2, 0]];
    let b = Batch::with_regs(vec![c], ports.clone(), vecs, Vec::new());
    assert_eq!(b.envs[1][1], None);
    assert_eq!(b.envs[2][1], Some(7));
    let m = volt_difftest::model::Model { ports: &ports };
    assert_eq!(b.cases[0].expected_env(Variant::A, &m, &b.envs[1]), None);
    assert_eq!(
        b.cases[0].expected_env(Variant::A, &m, &b.envs[2]),
        Some(7 ^ 2)
    );
    // Register'sız ifadede x'li çevrim sözleşmeyi (g) düşürür: 7 / p0, p0 = 0.
    let mut d = Case::new(1, Expr::bin(BinOp::Div, lit(7), p(0)), &ports, &mut rng);
    assert!(d.variants.contains(&Variant::G));
    let envs = simulate(&ports, &[], &[vec![1, 0], vec![0, 0]]);
    d.drop_x_contract(&ports, &envs);
    assert!(!d.variants.contains(&Variant::G));
}

/// Üretilen SV'nin satırları: `inv_N` bloğu N'inci değişmezin, register
/// adının satırı sahibinin S biçiminin, `always_ff` bloğunun sahipsiz
/// satırları bloğun sahibinin; gölge halkası P'nin.
#[test]
fn sv_lines_of_registers_and_invariants_are_owned() {
    let sv = "    logic [7:0] p1;\n\
              \x20   always_ff @(posedge clk) begin\n\
              \x20       if (rst) begin\n\
              \x20           p1 <= 8'd3;\n\
              \x20       end else begin\n\
              \x20           if (p0[0]) begin\n\
              \x20               p1 <= p1 + 8'd1;\n\
              \x20           end\n\
              \x20       end\n\
              \x20   end\n\
              \x20   assign o9a = p0;\n\
              \x20   always_ff @(posedge clk) begin\n\
              \x20       t5p_1 <= 9'(p0) + 9'(p1);\n\
              \x20   end\n\
              \x20   property inv_0;\n\
              \x20       @(posedge clk) disable iff (rst)\n\
              \x20       $past(9'(p0) + 9'(p1), 2) == t5p_2;\n\
              \x20   endproperty\n\
              \x20   assert property (inv_0);\n";
    let mut regs = BTreeMap::new();
    regs.insert(1, Some(5));
    let own = sv_owners_with(sv, &[], &[5], &regs);
    let s = Some((5, Variant::S));
    let pv = Some((5, Variant::P));
    assert_eq!(own[0], s);
    assert_eq!(own[1], None);
    assert_eq!(own[2], None);
    assert_eq!(&own[3..10], &[s, s, s, s, s, s, s]);
    assert_eq!(own[10], Some((9, Variant::A)));
    assert_eq!(own[11], None);
    assert_eq!(own[12], pv);
    assert_eq!(own[13], pv);
    assert_eq!(&own[14..19], &[pv, pv, pv, pv, pv]);
}

/// Verilator'ın kontrat iletisi: SV satırı ve zaman; testbench'in çevrim
/// zamanları (`C <çevrim> <zaman>`) aynı yazımda (Verilator 5.054).
#[test]
fn a_contract_message_maps_to_its_cycle() {
    let out = "C 0 3000\nC 1 6000\n[6000] %Error: Dt.sv:71: Assertion failed in tb.dut: 'assert' failed.\n-Info: Dt.sv:71: Verilog $stop, ignored due to +verilator+error+limit\nC 2 9000\n";
    let times = cycle_times(out);
    assert_eq!(times.get("6000"), Some(&1));
    assert_eq!(times.len(), 3);
    let fired: Vec<(usize, Option<String>)> = out.lines().filter_map(assertion_failure).collect();
    assert_eq!(fired, vec![(71, Some("6000".to_string()))]);
    assert_eq!(
        assertion_failure("%Error: Dt.sv:12: Assertion failed in tb.dut"),
        Some((12, None))
    );
    assert_eq!(assertion_failure("[3000] %Error: tb.sv:9: other"), None);
}

/// P biçimi: ifadelerin yarısında (değişken seçimliler hariç); her tipte
/// geçerli; `bool`'da yalnız kendisiyle, `bits<N>`'de literalsiz. Register
/// okuyan ifadede `ensures` (g) yok, `invariant` (p) var.
#[test]
fn the_invariant_form_follows_the_natural_type() {
    let mut rng = Rng::new(Config::DEFAULT_SEED);
    let b = generate_batch(&mut rng, 250, 16);
    let mut with = 0;
    let mut valid = 0;
    for c in &b.cases {
        let Kind::Valid(nat) = c.kind else {
            assert!(c.prev.is_none());
            continue;
        };
        valid += 1;
        let Some(f) = &c.prev else {
            continue;
        };
        with += 1;
        assert!(f.valid(&b.ports, &c.expr, nat), "{f:?} {:?}", c.expr);
        // `$past`'in içinde değişken indeks yok (Verilator 5.054).
        assert!(
            !volt_difftest::harness::has_variable_select(&c.expr),
            "{:?}",
            c.expr
        );
        assert!((1..=4).contains(&f.depth));
        match nat {
            PortTy::Bool => assert_eq!(f.rhs, PrevRhs::Now),
            PortTy::Bits(_) => assert!(!matches!(f.rhs, PrevRhs::Lit(_))),
            _ => {}
        }
        if !c.regs.is_empty() {
            assert!(!c.variants.contains(&Variant::G), "{:?}", c.variants);
        }
        if f.rhs == PrevRhs::Shadow {
            assert!(matches!(f.op, BinOp::Eq | BinOp::Le | BinOp::Ge), "{f:?}");
        }
    }
    // Yarısı; değişken seçimli ifadeler hariç.
    assert!(with * 4 > valid && with * 2 < valid, "{with}/{valid}");
}

/// `simulate`: girişi vektörden, register'ı durumdan; boş register
/// kümesinde çevrimler vektörlerdir.
#[test]
fn without_registers_the_cycles_are_the_vectors() {
    let ports = [PortTy::UInt(3), PortTy::Bits(2)];
    let vecs = vec![vec![7, 3], vec![1, 2]];
    let envs = simulate(&ports, &[], &vecs);
    assert_eq!(envs, vec![vec![Some(7), Some(3)], vec![Some(1), Some(2)]]);
}

/// Eski bir sürüm için atlanan biçimler (`VOLT_DIFFTEST_SKIP`, örneğin
/// v0.1.3'te t); register satırları (s) atlanamaz.
#[test]
fn skipped_variants_are_parsed_by_their_letters() {
    assert_eq!(Config::parse_skip("t, r"), Ok(vec![Variant::T, Variant::R]));
    assert_eq!(Config::parse_skip(""), Ok(vec![]));
    assert!(Config::parse_skip("s").is_err());
    assert!(Config::parse_skip("x").is_err());
    assert!(Config::parse_skip("tt").is_err());
}
