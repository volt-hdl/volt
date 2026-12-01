//! Kapsam raporu (#458, aşama 0): CI'nın küçük koşusunun tohumuyla
//! (`Config::DEFAULT_SEED`) üretilen toplu koşular, Verilator'suz. Üretecin
//! bugün ürettiği her tür ([`LANGUAGE`]'da `generated`) en az bir kez çıkar
//! ve üretmediği hiçbir tür çıkmaz; her biçim en az bir ifadede vardır.
//! Bir tür sıfıra düşerse (ya da tabloya yazılmadan üretilmeye başlarsa)
//! test kırmızıdır.

use volt_difftest::coverage::{item_of, Coverage, LANGUAGE};
use volt_difftest::harness::Variant;
use volt_difftest::rng::Rng;
use volt_difftest::run::{generate_batch, Config};

/// CI'daki küçük koşunun ilk 2000 ifadesi (8 toplu koşu × 250).
fn ci_seed_coverage() -> Coverage {
    let mut rng = Rng::new(Config::DEFAULT_SEED);
    let mut cov = Coverage::default();
    for _ in 0..8 {
        let b = generate_batch(&mut rng, 250, 16);
        cov.add_cases(&b.cases, &b.ports);
    }
    cov
}

#[test]
fn every_kind_the_generator_produces_appears_with_the_ci_seed() {
    let cov = ci_seed_coverage();
    eprintln!("{}", cov.render());
    assert_eq!(cov.cases, 2000);
    let mut wrong = Vec::new();
    for i in LANGUAGE {
        let n = cov.count(i.key);
        if i.generated && n == 0 {
            wrong.push(format!("{}: generated, but 0 with the CI seed", i.key));
        }
        if !i.generated && n > 0 {
            wrong.push(format!(
                "{}: {n} with the CI seed, but the table says never generated",
                i.key
            ));
        }
    }
    for v in Variant::ALL {
        if cov.forms.get(&v).copied().unwrap_or(0) == 0 {
            wrong.push(format!("form {} ({}): 0", v.letter(), v.what()));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Raporun biçimi: üretilmeyen satır kaynağı ve sonraki adımıyla, sayılan
/// satır sayısıyla; özet satırı tablo ile sayaçlardan.
#[test]
fn the_report_names_what_is_never_generated() {
    let cov = ci_seed_coverage();
    let text = cov.render();
    let never = LANGUAGE.iter().filter(|i| !i.generated).count();
    assert!(
        text.starts_with(&format!(
            "difftest: coverage: expressions=2000 language-items={} generated={} never-generated={never}\n",
            LANGUAGE.len(),
            LANGUAGE.len() - never
        )),
        "{text}"
    );
    let arr = item_of("[T; N] (array)");
    assert!(
        text.contains(&format!(
            "  type [T; N] (array): 0 never generated ({}; {})\n",
            arr.source, arr.next
        )),
        "{text}"
    );
    assert!(
        text.contains(&format!("  operation a + b: {}\n", cov.count("a + b"))),
        "{text}"
    );
    assert!(text.contains("  form g (contract (ensures)): "), "{text}");
    assert!(
        text.contains("difftest: coverage by operand type: "),
        "{text}"
    );
    assert_eq!(cov.missing().len(), never);
}

/// #458: Trit, tanımlı işlemleriyle (`t ± u`, `t as iN`, karşılaştırma,
/// `-t`, Trit çarpımı) üretilir. `-t` ve Trit çarpımı #463 kapanana kadar
/// bir kapının arkasındaydı (ADR-0144 §5); kapı kalktı (ADR-0145). İşlem ve
/// işlenen tipi sayacı raporda.
#[test]
fn trit_and_its_operations_are_generated() {
    let cov = ci_seed_coverage();
    assert!(cov.count("Trit") > 0);
    let text = cov.render();
    let want = [
        "a + b on Trit",
        "a - b on Trit",
        "a as T on Trit",
        "a == b on Trit",
        "-a on Trit",
        "a * b on Trit",
    ];
    for k in want {
        let n = cov.op_types.get(k).copied().unwrap_or(0);
        assert!(n > 0, "{k}: 0\n{text}");
        assert!(text.contains(&format!("{k}={n}")), "{k}\n{text}");
    }
}

#[test]
#[should_panic(expected = "kapsam tablosunda yok")]
fn a_key_outside_the_table_is_a_programming_error() {
    item_of("a <=> b");
}

/// Geniş literalin (`K as bits<N>`, A14) işleneni literal sayılır: modelde
/// kendi başına tipi yoktur, "ill-typed" değildir.
#[test]
fn a_wide_literal_operand_counts_as_a_literal() {
    use volt_difftest::ast::{Expr, LitFmt, PortTy};
    use volt_difftest::harness::Case;
    let ports = [PortTy::Bits(128)];
    let e = Expr::cast(Expr::WideLit(1u128 << 127, LitFmt::Hex), PortTy::Bits(128));
    let mut rng = Rng::new(1);
    let c = Case::new(0, e, &ports, &mut rng);
    let mut cov = Coverage::default();
    cov.add_case(&c, &ports);
    assert_eq!(
        cov.op_types.get("a as T on integer literal (untyped)"),
        Some(&1),
        "{:?}",
        cov.op_types
    );
    assert_eq!(cov.op_types.get("a as T on ill-typed operand"), None);
    assert_eq!(cov.count("hexadecimal (0x)"), 1);
}

/// Kapsam her koşunun raporunda, en sonda (#458).
#[test]
fn the_run_report_ends_with_the_coverage() {
    let report = volt_difftest::Report {
        coverage: ci_seed_coverage(),
        ..volt_difftest::Report::default()
    };
    let text = report.render();
    let cov = report.coverage.render();
    assert!(text.ends_with(&cov), "{text}");
    assert!(
        text.contains("\ndifftest: coverage: expressions=2000 "),
        "{text}"
    );
    // Özet satırı ayrıştırıcısının (`difftest_summary.py`) satırı önde.
    assert!(text.starts_with("difftest: seed="), "{text}");
}

/// Aşama 2 (#458): register'lar ve `prev()`'li değişmez satır satır
/// sayılır; `prev()`'in işleneninin tipi (#413'ün alanı: esnek aralık,
/// işaret) ayrıca.
#[test]
fn registers_and_the_invariant_are_counted_row_by_row() {
    use volt_difftest::ast::{BinOp, Expr, LitFmt, PortTy};
    use volt_difftest::harness::Case;
    use volt_difftest::state::{PrevForm, PrevRhs, Reg, Update};
    let ports = [
        PortTy::UInt(8),
        PortTy::UInt(8),
        PortTy::Bits(4),
        PortTy::SInt(4),
        PortTy::Bool,
        PortTy::Bits(4),
        PortTy::UInt(8),
    ];
    let lit = |v| Expr::Lit(v, LitFmt::Dec);
    let e = Expr::bin(BinOp::Add, Expr::Port(0), Expr::Port(1));
    let mut c = Case::new(0, e, &ports, &mut Rng::new(1));
    c.set_regs(vec![
        Reg {
            slot: 1,
            ty: PortTy::UInt(8),
            owner: 0,
            reset: Expr::Lit(0, LitFmt::Hex),
            update: Update::Set(Expr::bin(BinOp::Add, Expr::Port(1), Expr::Port(0))),
        },
        Reg {
            slot: 2,
            ty: PortTy::Bits(4),
            owner: 0,
            reset: Expr::cast(Expr::WideLit(5, LitFmt::Dec), PortTy::Bits(4)),
            update: Update::If(Expr::Port(4), Expr::Port(2), None),
        },
        Reg {
            slot: 3,
            ty: PortTy::SInt(4),
            owner: 0,
            reset: lit(-1),
            update: Update::If(Expr::Port(4), lit(2), Some(Expr::Port(3))),
        },
        Reg {
            slot: 5,
            ty: PortTy::Bits(4),
            owner: 0,
            reset: Expr::cast(Expr::WideLit(0, LitFmt::Bin), PortTy::Bits(4)),
            update: Update::Set(Expr::Port(2)),
        },
        Reg {
            slot: 6,
            ty: PortTy::UInt(8),
            owner: 0,
            reset: lit(7),
            update: Update::Set(Expr::Port(0)),
        },
    ]);
    c.set_prev(
        PrevForm {
            depth: 3,
            explicit: true,
            op: BinOp::Lt,
            rhs: PrevRhs::Lit(300),
        },
        &ports,
    );
    let mut cov = Coverage::default();
    cov.add_case(&c, &ports);
    let want = [
        ("reg : uN/iN", 3),
        ("reg : bits<N>", 2),
        // Literal 0 ve `0b0 as bits<4>` sıfır; literal -1 ve 7, `5 as
        // bits<4>` sıfır değil (sayılar bilerek eşit değil).
        ("reset value 0", 2),
        ("reset value not 0", 3),
        ("r <= e", 3),
        ("if c { r <= e }", 1),
        ("if c { r <= e } else { r <= f }", 1),
        ("register read", 1),
        ("register read in its own assignment", 3),
        ("invariant: prev(..)", 1),
        ("prev(x, N)", 1),
        ("prev(x)", 0),
    ];
    for (k, n) in want {
        assert_eq!(cov.count(k), n, "{k}: {:?}", cov.items);
    }
    assert_eq!(cov.op_types.get("prev(x, N) on uN (N <= 64)"), Some(&1));
    assert_eq!(cov.op_types.get("prev(x, N) on a flex range"), Some(&1));
    assert_eq!(cov.forms.get(&Variant::S), Some(&1));
    assert_eq!(cov.forms.get(&Variant::P), Some(&1));
    // `prev(e)` (N = 1, yazılmamış) ayrı satır; işaretli işlenen.
    let mut d = Case::new(1, Expr::Port(3), &ports, &mut Rng::new(2));
    d.set_prev(
        PrevForm {
            depth: 1,
            explicit: false,
            op: BinOp::Ne,
            rhs: PrevRhs::Now,
        },
        &ports,
    );
    let mut cov = Coverage::default();
    cov.add_case(&d, &ports);
    assert_eq!(cov.count("prev(x)"), 1);
    assert_eq!(cov.count("prev(x, N)"), 0);
    assert_eq!(cov.op_types.get("prev(x) on iN (N <= 64)"), Some(&1));
    assert_eq!(cov.op_types.get("prev(x) on a flex range"), None);
    assert_eq!(cov.count("register read"), 0);
    // `prev(e, 1)` (açık yazılmış) `prev(x, N)` satırıdır.
    d.set_prev(
        PrevForm {
            depth: 1,
            explicit: true,
            op: BinOp::Ne,
            rhs: PrevRhs::Now,
        },
        &ports,
    );
    let mut cov = Coverage::default();
    cov.add_case(&d, &ports);
    assert_eq!(cov.count("prev(x)"), 0);
    assert_eq!(cov.count("prev(x, N)"), 1);
}
