//! Beklenen ret ölçütü (#458), derleyicisiz: tablonun her satırı örnek
//! üretir, modelin kodu satırın kodudur; sınıflandırma kabul edilen ve
//! başka kodla reddedilen ifadeyi fark sayar.

use volt_difftest::ast::{BinOp, UnOp};
use volt_difftest::reject::{classify, errors, generate, module, Op, Operand, UNDEFINED};

#[test]
fn every_row_generates_cases_the_model_rejects_with_the_rows_code() {
    let (cases, ports) = generate(458, 5);
    assert_eq!(cases.len(), UNDEFINED.len() * 5);
    for (ri, u) in UNDEFINED.iter().enumerate() {
        let mine: Vec<_> = cases.iter().filter(|c| c.row == ri).collect();
        assert_eq!(mine.len(), 5, "{}", u.text());
        for c in mine {
            assert_eq!(
                c.model_code(&ports),
                Some(u.code),
                "{}: {}",
                u.text(),
                c.line(0)
            );
        }
    }
}

/// #458'in istediği en az satırlar: Trit'te `~`, `&`, `|`, `^`, `<<`, `>>`
/// ve bit seçme, E2003 (ADR-0142); Trit indeks ve parça seçiminin Trit
/// başlangıcı, E2003 (ADR-0146, #465).
#[test]
fn the_table_has_the_trit_rows_of_adr_0142_with_e2003() {
    let want = [
        Op::Un(UnOp::BitNot),
        Op::Bin(BinOp::And),
        Op::Bin(BinOp::Or),
        Op::Bin(BinOp::Xor),
        Op::Bin(BinOp::Shl),
        Op::Bin(BinOp::Shr),
        Op::Index,
        Op::IndexBy,
        Op::PartBy(true),
        Op::PartBy(false),
    ];
    for op in want {
        let row = UNDEFINED
            .iter()
            .find(|u| u.on == Operand::Trit && u.op == op)
            .unwrap_or_else(|| panic!("Trit {} yok", op.text()));
        assert_eq!(row.code, "E2003", "{}", row.text());
    }
}

/// İşaretli indeks ve parça seçiminin işaretli başlangıcı, E2003
/// (ADR-0147, #475): SV indeksi işaretsiz okur.
#[test]
fn the_table_has_the_signed_index_rows_of_adr_0147_with_e2003() {
    for op in [Op::IndexBy, Op::PartBy(true), Op::PartBy(false)] {
        let row = UNDEFINED
            .iter()
            .find(|u| u.on == Operand::SInt && u.op == op)
            .unwrap_or_else(|| panic!("iN {} yok", op.text()));
        assert_eq!(row.code, "E2003", "{}", row.text());
        assert!(row.source.starts_with("ADR-0147"), "{}", row.source);
    }
}

/// İşaretli kaydırma miktarı, E2003 (ADR-0149, #480): SV miktarı işaretsiz
/// okur.
#[test]
fn the_table_has_the_signed_shift_amount_rows_of_adr_0149_with_e2003() {
    for op in [Op::ShiftBy(BinOp::Shl), Op::ShiftBy(BinOp::Shr)] {
        let row = UNDEFINED
            .iter()
            .find(|u| u.on == Operand::SInt && u.op == op)
            .unwrap_or_else(|| panic!("iN {} yok", op.text()));
        assert_eq!(row.code, "E2003", "{}", row.text());
        assert!(row.source.starts_with("ADR-0149"), "{}", row.source);
    }
}

/// Negatif sabit kaydırma miktarı, E2024 (ADR-0149 §6, #488): değeri
/// derleme zamanında bilinir ve negatiftir; SV miktarı işaretsiz okur.
#[test]
fn the_table_has_the_negative_constant_shift_amount_rows_with_e2024() {
    for op in [Op::ShiftBy(BinOp::Shl), Op::ShiftBy(BinOp::Shr)] {
        let row = UNDEFINED
            .iter()
            .find(|u| u.on == Operand::NegLit && u.op == op)
            .unwrap_or_else(|| panic!("negatif sabit {} yok", op.text()));
        assert_eq!(row.code, "E2024", "{}", row.text());
        assert!(row.source.starts_with("ADR-0149 §6"), "{}", row.source);
    }
}

/// Kaydırma miktarı satırlarının örneği `x << a` / `x >> a`'dır: işlenen
/// miktardır, kaydırılan `uN`, `iN` ya da `bits<N>` portu; üçü de üretilir.
/// Miktar, satırın işleneni: `iN` satırında işaretli tamsayı, negatif sabit
/// satırında değeri negatif literal; negatif sabitin üç biçimi de üretilir.
#[test]
fn the_shift_amount_rows_shift_a_port_by_the_operand() {
    use volt_difftest::ast::Expr;
    use volt_difftest::model::{Model, Ty};
    let (cases, ports) = generate(458, 8);
    let m = Model { ports: &ports };
    let mut kinds = std::collections::BTreeSet::new();
    let mut forms = std::collections::BTreeSet::new();
    for c in &cases {
        let u = &UNDEFINED[c.row];
        let Op::ShiftBy(op) = u.op else { continue };
        let Expr::Bin(got, x, a) = &c.expr else {
            panic!("{}: {}", u.text(), c.line(0))
        };
        assert_eq!(*got, op, "{}", c.line(0));
        assert!(matches!(**x, Expr::Port(_)), "{}", c.line(0));
        let tx = m.synth(x).map(|t| t.ty);
        match tx {
            Ok(Ty::Int { signed, .. }) => kinds.insert(if signed { "iN" } else { "uN" }),
            Ok(Ty::Bits(_)) => kinds.insert("bits"),
            other => panic!("{}: {other:?}", c.line(0)),
        };
        let ta = m.synth(a).map(|t| t.ty);
        match u.on {
            Operand::SInt => assert!(
                matches!(ta, Ok(Ty::Int { signed: true, .. })),
                "{}: {ta:?}",
                c.line(0)
            ),
            Operand::NegLit => {
                assert!(
                    matches!(ta, Ok(Ty::Lit(v)) if v < 0),
                    "{}: {ta:?}",
                    c.line(0)
                );
                forms.insert(match &**a {
                    Expr::Lit(..) => "-k",
                    Expr::Un(UnOp::Neg, _) => "-(k)",
                    Expr::Bin(BinOp::Sub, ..) => "a - b",
                    other => panic!("{}: {other:?}", c.line(0)),
                });
            }
            other => panic!("{}: {other:?}", u.text()),
        }
    }
    assert_eq!(kinds.len(), 3, "{kinds:?}");
    assert_eq!(forms.len(), 3, "{forms:?}");
}

/// Satırların metni: tip ve işlem; her satır ayrı.
#[test]
fn every_row_has_its_own_text() {
    assert_eq!(UNDEFINED[0].text(), "Trit: ~a");
    let texts: std::collections::BTreeSet<String> = UNDEFINED.iter().map(|u| u.text()).collect();
    assert_eq!(texts.len(), UNDEFINED.len(), "{texts:?}");
    for t in [
        "Trit: a << b",
        "Trit: a[i]",
        "Trit: x[a]",
        "Trit: x[a +: W]",
        "Trit: x[a -: W]",
        "iN: x[a]",
        "iN: x[a +: W]",
        "iN: x[a -: W]",
        "iN: x << a",
        "iN: x >> a",
        "negative integer constant: x << a",
        "negative integer constant: x >> a",
        "Trit: a as i1",
        "Trit: a as bits<N>",
        "uN: a as Trit",
        "integer literal: let r : Trit = K (K not in {-1, 0, +1})",
        "bits<N>: a % b",
        "uN: -a",
    ] {
        assert!(texts.contains(t), "{t}: {texts:?}");
    }
}

#[test]
fn the_module_owns_one_line_per_case() {
    let (cases, ports) = generate(1, 2);
    let (text, owner) = module(&cases, &ports);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), owner.len());
    assert_eq!(lines[0], "module Rj {");
    assert_eq!(*lines.last().unwrap(), "}");
    for (k, c) in cases.iter().enumerate() {
        let at = owner.iter().position(|o| *o == Some(k)).expect("satır");
        assert_eq!(lines[at], c.line(k));
        assert!(
            lines[at].starts_with(&format!("    let r{k}")),
            "{}",
            lines[at]
        );
    }
    // `let r : Trit = K` satırı tiplidir.
    let typed = cases
        .iter()
        .position(|c| c.target.is_some())
        .expect("tipli");
    assert!(cases[typed].line(typed).contains(" : Trit = "));
}

/// Kabul edilen ve başka kodla reddedilen ifade fark; beklenen kod fark
/// değil; bir satırın ilk kodu sayılır.
#[test]
fn accepted_and_other_code_are_differences() {
    let (cases, ports) = generate(7, 1);
    let (text, owner) = module(&cases, &ports);
    let line_of = |k: usize| owner.iter().position(|o| *o == Some(k)).unwrap() + 1;
    let mut out = String::from("rj.volt:1:1: warning[W1001]: unused\n");
    for (k, c) in cases.iter().enumerate() {
        let code = UNDEFINED[c.row].code;
        match k {
            0 => {}
            1 => out.push_str(&format!("rj.volt:{}:9: error[E9999]: other\n", line_of(k))),
            _ => {
                out.push_str(&format!(
                    "rj.volt:{}:9: error[{code}]: expected\n",
                    line_of(k)
                ));
                out.push_str(&format!("rj.volt:{}:9: error[E0001]: second\n", line_of(k)));
            }
        }
    }
    let rep = classify(7, 1, &cases, &owner, &text, &out).expect("sınıflandırma");
    assert_eq!(rep.cases(), cases.len());
    assert_eq!(rep.diffs(), 2);
    assert!(!rep.ok());
    assert_eq!(rep.rows[cases[0].row].accepted, 1);
    assert_eq!(rep.rows[cases[1].row].other.get("E9999"), Some(&1));
    let r = rep.render();
    assert!(
        r.starts_with(&format!(
            "difftest-reject: seed=7 rows={} cases={} rejected-as-expected={} accepted=1 other-code=1 diffs=2\n",
            UNDEFINED.len(),
            cases.len(),
            cases.len() - 2
        )),
        "{r}"
    );
    let u0 = &UNDEFINED[cases[0].row];
    assert!(
        r.contains(&format!(
            "difftest-reject: diff: {} — expected {}, compiler accepted: {}\n",
            u0.text(),
            u0.code,
            cases[0].line(0).trim()
        )),
        "{r}"
    );
    assert!(r.contains(", ACCEPTED 1"), "{r}");
    assert!(r.contains(", E9999 1"), "{r}");
    // Hepsi beklenen kodla: fark yok.
    let mut good = String::new();
    for (k, c) in cases.iter().enumerate() {
        let code = UNDEFINED[c.row].code;
        good.push_str(&format!("rj.volt:{}:9: error[{code}]: x\n", line_of(k)));
    }
    let rep = classify(7, 1, &cases, &owner, &text, &good).unwrap();
    assert!(rep.ok(), "{}", rep.render());
    assert!(rep.findings.is_empty());
    assert!(!rep.render().contains("ACCEPTED"), "{}", rep.render());
    // Hiç örneği olmayan satır da koşuyu düşürür.
    let rest: Vec<_> = cases.iter().filter(|c| c.row != 0).cloned().collect();
    let (text, owner) = module(&rest, &ports);
    let mut good = String::new();
    for (k, c) in rest.iter().enumerate() {
        let at = owner.iter().position(|o| *o == Some(k)).unwrap() + 1;
        good.push_str(&format!(
            "rj.volt:{at}:9: error[{}]: x\n",
            UNDEFINED[c.row].code
        ));
    }
    let rep = classify(7, 1, &rest, &owner, &text, &good).unwrap();
    assert_eq!(rep.diffs(), 0);
    assert_eq!(rep.rows[0].cases, 0);
    assert!(!rep.ok());
}

#[test]
fn an_error_no_case_owns_breaks_the_run() {
    let (cases, ports) = generate(3, 1);
    let (text, owner) = module(&cases, &ports);
    let err = classify(
        3,
        1,
        &cases,
        &owner,
        &text,
        "rj.volt:1:1: error[E0001]: x\n",
    );
    assert!(err.is_err());
}

#[test]
fn short_diagnostics_parse_to_line_and_code() {
    let t = "rj.volt:12:9: error[E2003]: operator '~' is not defined for 'Trit'\n\
             rj.volt:3:1: warning[W1001]: unused\n\
             other.volt:4:1: error[E2001]: elsewhere\n\
             \x20 rj.volt:20:7: error[E2009]: cast\n";
    assert_eq!(
        errors(t, "rj.volt"),
        vec![(12, "E2003".to_string()), (20, "E2009".to_string())]
    );
}

/// İkili satırların ikinci işleneni: kaydırmada miktar (literal ya da uN
/// port), öteki işlemlerde satırın tipinden bir ifade.
#[test]
fn the_second_operand_follows_the_operation() {
    use volt_difftest::ast::Expr;
    use volt_difftest::model::{Model, Ty};
    let (cases, ports) = generate(458, 8);
    let m = Model { ports: &ports };
    let ty = |e: &Expr| m.synth(e).map(|t| t.ty);
    for c in &cases {
        let u = &UNDEFINED[c.row];
        let Op::Bin(op) = u.op else { continue };
        let Expr::Bin(_, a, b) = &c.expr else {
            panic!("{}: {}", u.text(), c.line(0))
        };
        let tb = ty(b);
        if op.is_shift() {
            assert!(
                matches!(tb, Ok(Ty::Lit(_)) | Ok(Ty::Int { signed: false, .. })),
                "{}: {} ({tb:?})",
                u.text(),
                c.line(0)
            );
        } else {
            assert_eq!(
                std::mem::discriminant(&tb.unwrap()),
                std::mem::discriminant(&ty(a).unwrap()),
                "{}: {}",
                u.text(),
                c.line(0)
            );
        }
    }
}

// ── Durum (#458, aşama 2) ───────────────────────────────────────────

use volt_difftest::reject::{
    classify_state, generate_state, state_modules, RowResult, StateOp, STATE_UNDEFINED,
};

/// Durum satırları: reset değeri bir çalışma zamanı değeri okur (E2021,
/// #209'un biçimi port), `prev()`'in derinliği pozitif literal değil ya da
/// `prev()` RTL'de (E5017). Her satırın her örneğinde modelin kodu satırın
/// kodudur.
#[test]
fn the_state_rows_name_e2021_and_e5017_and_the_model_agrees() {
    let texts: Vec<String> = STATE_UNDEFINED.iter().map(|u| u.text()).collect();
    for t in [
        "uN: reg r : T = e (e reads a port)",
        "iN: reg r : T = e (e reads a port)",
        "bits<N>: reg r : T = e (e reads a port)",
        "uN: reg r : T = s (s a let)",
        "iN: reg r : T = q (q a register)",
        "uN: prev(x, n) (n a port)",
        "iN: prev(x, 0)",
        "bits<N>: let r = prev(x) (outside a contract)",
    ] {
        assert!(texts.iter().any(|x| x == t), "{t}: {texts:?}");
    }
    for u in STATE_UNDEFINED {
        let want = if u.op.resolver() { "E5017" } else { "E2021" };
        assert_eq!(u.code, want, "{}", u.text());
    }
    let (cases, ports) = generate_state(458, 5);
    assert_eq!(cases.len(), STATE_UNDEFINED.len() * 5);
    for c in &cases {
        let u = &STATE_UNDEFINED[c.row];
        assert_eq!(c.model_code(&ports), Some(u.code), "{}: {c:?}", u.text());
    }
}

/// İki modül: tip denetiminin satırları (`Rs`) ve ad çözümlemenin
/// satırları (`Rp`): E5017 tip denetiminin tanılarını gizler. Kontrat
/// deyimlerden önce; öteki register giriş portu değildir.
#[test]
fn the_state_rows_run_in_two_modules() {
    let (cases, ports) = generate_state(7, 2);
    let [(rs, rs_owner), (rp, rp_owner)] = state_modules(&cases, &ports);
    assert!(rs.starts_with("module Rs {\n    in clk : clock\n"), "{rs}");
    assert!(rp.starts_with("module Rp {\n    in clk : clock\n"), "{rp}");
    assert_eq!(rs.lines().count(), rs_owner.len());
    assert_eq!(rp.lines().count(), rp_owner.len());
    for (k, c) in cases.iter().enumerate() {
        let (text, owner) = if STATE_UNDEFINED[c.row].op.resolver() {
            (&rp, &rp_owner)
        } else {
            (&rs, &rs_owner)
        };
        let lines: Vec<&str> = text.lines().collect();
        let mine: Vec<&str> = owner
            .iter()
            .enumerate()
            .filter(|(_, o)| **o == Some(k))
            .map(|(i, _)| lines[i])
            .collect();
        assert!(!mine.is_empty(), "{k}: {text}");
        match STATE_UNDEFINED[c.row].op {
            StateOp::ResetReadsPort => assert!(mine[0].starts_with(&format!("    reg r{k} : "))),
            StateOp::ResetReadsLet => {
                assert!(mine[0].starts_with(&format!("    let s{k} = ")), "{mine:?}");
                assert_eq!(mine[1], format!("    reg r{k} : {} = s{k}", c.ty.volt()));
            }
            StateOp::ResetReadsReg => {
                let q = c.aux_reg.unwrap();
                assert_eq!(mine[0], format!("    reg p{q} : {} = 0", c.ty.volt()));
                assert!(!text.contains(&format!("in p{q} :")), "{text}");
            }
            StateOp::PrevDepthNotLiteral | StateOp::PrevDepthZero => {
                assert!(mine[0].starts_with("    invariant: prev("), "{mine:?}");
                assert_eq!(mine.len(), 1, "{mine:?}");
            }
            StateOp::PrevInRtl => {
                assert!(
                    mine[0].starts_with(&format!("    let r{k} = prev(")),
                    "{mine:?}"
                )
            }
        }
    }
    // Kontratlar deyimlerden önce.
    let rp_lines: Vec<&str> = rp.lines().collect();
    let last_inv = rp_lines
        .iter()
        .rposition(|l| l.contains("invariant:"))
        .unwrap();
    let first_let = rp.lines().position(|l| l.contains(" let ")).unwrap();
    assert!(last_inv < first_let, "{rp}");
}

/// Kabul edilen ve başka kodla reddedilen durum örneği fark; sahipsiz
/// satırdaki hata koşuyu bozar.
#[test]
fn accepted_state_forms_are_differences() {
    let (cases, ports) = generate_state(9, 1);
    let [(rs, rs_owner), _] = state_modules(&cases, &ports);
    let line_of = |k: usize| rs_owner.iter().rposition(|o| *o == Some(k)).unwrap() + 1;
    let ks: Vec<usize> = (0..cases.len())
        .filter(|k| !STATE_UNDEFINED[cases[*k].row].op.resolver())
        .collect();
    let mut out = String::new();
    for (n, k) in ks.iter().enumerate() {
        match n {
            0 => {}
            1 => out.push_str(&format!("rs.volt:{}:5: error[E2001]: x\n", line_of(*k))),
            _ => out.push_str(&format!("rs.volt:{}:5: error[E2021]: x\n", line_of(*k))),
        }
    }
    let mut rows = vec![RowResult::default(); STATE_UNDEFINED.len()];
    let mut findings = Vec::new();
    classify_state(
        &cases,
        &rs_owner,
        "rs.volt",
        &rs,
        &out,
        &mut rows,
        &mut findings,
    )
    .unwrap();
    assert_eq!(rows.iter().map(|r| r.cases).sum::<usize>(), ks.len());
    assert_eq!(
        rows.iter().map(|r| r.as_expected).sum::<usize>(),
        ks.len() - 2
    );
    assert_eq!(rows[cases[ks[0]].row].accepted, 1);
    assert_eq!(rows[cases[ks[1]].row].other.get("E2001"), Some(&1));
    assert_eq!(findings.len(), 2);
    assert!(
        findings[0].contains("compiler accepted: reg r"),
        "{findings:?}"
    );
    let bad = classify_state(
        &cases,
        &rs_owner,
        "rs.volt",
        &rs,
        "rs.volt:1:1: error[E0001]: x\n",
        &mut rows,
        &mut findings,
    );
    assert!(bad.is_err());
}

/// Raporun özeti ve satırları iki tabloyu birlikte sayar; durum satırının
/// kabulü fark.
#[test]
fn the_report_counts_both_tables() {
    use volt_difftest::reject::RejectReport;
    let one = RowResult {
        cases: 1,
        as_expected: 1,
        ..RowResult::default()
    };
    let mut state_rows = vec![one.clone(); STATE_UNDEFINED.len()];
    state_rows[0] = RowResult {
        cases: 2,
        as_expected: 1,
        accepted: 1,
        ..RowResult::default()
    };
    let rep = RejectReport {
        seed: 3,
        per_row: 1,
        rows: vec![one; UNDEFINED.len()],
        state_rows,
        findings: vec!["x".into()],
    };
    let n = UNDEFINED.len() + STATE_UNDEFINED.len();
    assert_eq!(rep.cases(), n + 1);
    assert_eq!(rep.diffs(), 1);
    assert!(!rep.ok());
    let r = rep.render();
    assert!(
        r.starts_with(&format!(
            "difftest-reject: seed=3 rows={n} cases={} rejected-as-expected={n} accepted=1 other-code=0 diffs=1\n",
            n + 1
        )),
        "{r}"
    );
    let u = &STATE_UNDEFINED[0];
    assert!(
        r.contains(&format!(
            "  {} — expected {} ({}): 2 cases, {} 1, ACCEPTED 1\n",
            u.text(),
            u.code,
            u.source,
            u.code
        )),
        "{r}"
    );
    // Hiç örneği olmayan durum satırı da koşuyu düşürür.
    let mut empty = rep.clone();
    empty.state_rows[0] = RowResult::default();
    empty.findings.clear();
    assert_eq!(empty.diffs(), 0);
    assert!(!empty.ok());
}

/// #209'un biçimi birkaç yazımla üretilir: port, `p ^ 1`, `p + 1` (tam
/// sayı), `~p` (`bits<N>`); ilk tanı hepsinde E2021.
#[test]
fn the_reset_forms_of_209_vary() {
    use volt_difftest::ast::{BinOp, Expr, UnOp};
    let (cases, _) = generate_state(458, 8);
    let mut seen = std::collections::BTreeSet::new();
    for c in cases
        .iter()
        .filter(|c| STATE_UNDEFINED[c.row].op == StateOp::ResetReadsPort)
    {
        seen.insert(match &c.x {
            Expr::Port(_) => "port",
            Expr::Bin(BinOp::Xor, ..) => "xor",
            Expr::Bin(BinOp::Add, ..) => "add",
            Expr::Un(UnOp::BitNot, _) => "not",
            other => panic!("{other:?}"),
        });
    }
    assert_eq!(
        seen.into_iter().collect::<Vec<_>>(),
        vec!["add", "not", "port", "xor"]
    );
}
