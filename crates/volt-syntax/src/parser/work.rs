//! Ayrıştırmanın işi, yalnız test derlemesinde sayılır (#180, #557).
//!
//! "Kaynak patlaması yok" testleri süre ölçüyordu; yüklü bir makinede
//! süre sınırı ürün doğruyken de aşılıyordu (#557: 2 s sınırlı test
//! mutasyon tabanında düştü). Sayaçlar bilinen patlama sınıflarının
//! işini sayar: açılımın AST'ye her yazımı (ADR-0068 §6 yazma kapısı),
//! bundle ve Handshake payload alanlarının açılımı (ADR-0067), tip
//! çizgesinde bir düğümün hedeflerine her bakış (ADR-0069) ve kopyalanan
//! kapsam girdileri (#446, `mono::scope`), katlanan tanılar (#806). Sayım
//! iş parçacığı başınadır; ölçülen ayrıştırma ölçen iş parçacığında koşar.
//!
//! Aşağıdaki testler `tests/` altındaki entegrasyon testlerinin
//! ikizleridir: oradaki test işlevsel iddiaları ve asılmaya karşı cömert
//! bir korkuluğu taşır, "şu kadar işten fazlasını yapmaz" iddiası
//! buradadır (sayaçlar entegrasyon testinden görünmez).

use std::cell::Cell;

/// Sayılan iş türü.
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    /// Açılımın AST'ye bir yazımı (`mono::budget::AstWriter::write`).
    AstWrite,
    /// Bundle açılımında bir alana bakış (`bundle::expand`).
    BundleField,
    /// Handshake payload açılımında bir tipe iniş (`payload_fields`).
    PayloadField,
    /// Tip çizgesinde bir düğümün hedeflerine bakış (`type_graph`).
    TypeLookup,
    /// Katlanmak üzere özeti çıkarılan bir tanı (`mono::budget::fold_from`, #806).
    DiagnosticFold,
}

const KINDS: usize = 5;

thread_local! {
    static COUNTS: [Cell<usize>; KINDS] = const {
        [
            Cell::new(0),
            Cell::new(0),
            Cell::new(0),
            Cell::new(0),
            Cell::new(0),
        ]
    };
}

/// Bu iş parçacığında `kind` türünden bir iş birimi.
pub(crate) fn tick(kind: Kind) {
    COUNTS.with(|c| {
        let cell = &c[kind as usize];
        cell.set(cell.get() + 1);
    });
}

/// Bir ölçümün işi, türlerine göre.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Work {
    ast_writes: usize,
    bundle_fields: usize,
    payload_fields: usize,
    type_lookups: usize,
    diagnostic_folds: usize,
    scope_entries: usize,
}

impl Work {
    fn now() -> Self {
        let [a, b, p, t, d] = COUNTS.with(|c| std::array::from_fn(|i| c[i].get()));
        Work {
            ast_writes: a,
            bundle_fields: b,
            payload_fields: p,
            type_lookups: t,
            diagnostic_folds: d,
            scope_entries: super::mono::scope::entries_copied(),
        }
    }

    /// Bütün türlerin toplamı.
    fn total(&self) -> usize {
        self.ast_writes
            + self.bundle_fields
            + self.payload_fields
            + self.type_lookups
            + self.diagnostic_folds
            + self.scope_entries
    }
}

/// `f`'nin bu iş parçacığında yaptığı iş.
fn measure<R>(f: impl FnOnce() -> R) -> (R, Work) {
    let before = Work::now();
    let value = f();
    let after = Work::now();
    let work = Work {
        ast_writes: after.ast_writes - before.ast_writes,
        bundle_fields: after.bundle_fields - before.bundle_fields,
        payload_fields: after.payload_fields - before.payload_fields,
        type_lookups: after.type_lookups - before.type_lookups,
        diagnostic_folds: after.diagnostic_folds - before.diagnostic_folds,
        scope_entries: after.scope_entries - before.scope_entries,
    };
    (value, work)
}

/// `src`'yi derleyici yığınında ayrıştırır (derin girdiler de sığar);
/// sonuç ve ayrıştırmanın işi, aynı iş parçacığında ölçülür.
fn parse_counted(src: &str) -> (super::ParseResult, Work) {
    crate::with_compiler_stack(|| {
        measure(|| super::parse_on_current_stack(volt_span::FileId(0), src))
    })
}

#[cfg(test)]
mod tests {
    use super::super::bundle::MAX_NESTING;
    use super::*;
    use volt_ast::MAX_EXPANSION_NODES;

    #[test]
    fn measuring_counts_only_the_work_inside_the_closure() {
        tick(Kind::AstWrite);
        let ((), work) = measure(|| {
            tick(Kind::BundleField);
            tick(Kind::BundleField);
            tick(Kind::TypeLookup);
        });
        assert_eq!(
            work,
            Work {
                bundle_fields: 2,
                type_lookups: 1,
                ..Work::default()
            }
        );
        assert_eq!(work.total(), 3);
    }

    fn fuzz_regressions() -> Vec<(String, String)> {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fuzz_regressions");
        let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
            .expect("tests/fuzz_regressions okunmalı")
            .map(|e| e.expect("dizin girdisi").path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("volt"))
            .collect();
        files.sort();
        files
            .into_iter()
            .map(|p| {
                let name = p.file_name().unwrap().to_string_lossy().into_owned();
                let src = String::from_utf8(std::fs::read(&p).expect("girdi okunmalı"))
                    .unwrap_or_else(|_| panic!("{name}: geçerli UTF-8 olmalı"));
                (name, src)
            })
            .collect()
    }

    /// İkiz: `tests/fuzz_regression_tests.rs`'nin bütün testleri (her
    /// girdi, tanı seli, desen klonu, yığın derinliği, kardeş `for`
    /// kapsam kopyası, #557). Her bulgu bir zamanlar süper-doğrusal iş
    /// yapıyordu: 2,8 M desen yazımı, 4008² kapsam girdisi, 8⁹ port. İş,
    /// açılım bütçesi (ADR-0068 §4: bir birimin açılımı en çok
    /// `MAX_EXPANSION_NODES` yazım) ile girdinin bayt sayısının toplamını
    /// aşmaz: bütçe dışındaki her iş kaynağa doğrusal. Ölçülen en ağır
    /// girdi 213 318 (kardeş `for`, bütçenin altında); bütçesiz yazımın ya
    /// da girdi başına kopyanın geri gelmesi sınırı katlarca aşar.
    #[test]
    fn every_fuzz_regression_input_works_within_the_budget_and_its_bytes() {
        let inputs = fuzz_regressions();
        assert!(inputs.len() >= 43, "{} girdi", inputs.len());
        let mut over = Vec::new();
        for (name, src) in &inputs {
            let (_, work) = parse_counted(src);
            let bound = MAX_EXPANSION_NODES + src.len();
            if work.total() > bound {
                over.push(format!("{name}: {} > {bound}: {work:?}", work.total()));
            }
        }
        assert!(over.is_empty(), "\n{}", over.join("\n"));
    }

    /// #806: bir döngünün tanıları her yinelemeden sonra katlanır; bir tanının
    /// özeti sabit sayıda çıkar, birikmiş bütün tanılarınki değil. İki
    /// biçim: iç sınır her kopyada E2027 verir (tek tanı kalır), iç aralık
    /// her kopyada başka metinle ters döner (E2028, tanılar ayrı kalır). Bir
    /// tanı iç ve dış döngüden birer kez geçer.
    #[test]
    fn folding_the_diagnostics_of_a_loop_is_linear_in_its_copies() {
        for (bounds, kept) in [("i..33334", 1), ("i..0", 999)] {
            let src = format!(
                "module M {{\n    for i in 0..1000 {{\n        for j in {bounds} {{ }}\n    }}\n}}\n"
            );
            let (res, work) = parse_counted(&src);
            assert!(work.diagnostic_folds <= 2 * 1000, "{bounds}: {work:?}");
            assert_eq!(res.diagnostics.len(), kept, "{bounds}");
        }
    }

    /// Kendi alanlarında kendini sekiz kez taşıyan port grubu ve payload.
    fn self_referential(payload: bool) -> String {
        let mut src = if payload {
            String::from("struct P {\n    d : u8,\n")
        } else {
            String::from("struct port Req {\n    out addr : u32\n")
        };
        for i in 0..8 {
            src.push_str(&if payload {
                format!("    f{i} : P,\n")
            } else {
                format!("    in r{i} : Req\n")
            });
        }
        src.push_str(if payload {
            "}\nmodule M {\n    in clk : clock\n    in x : Handshake<P>\n}"
        } else {
            "}\nmodule M { in req : Req }"
        });
        src
    }

    /// İkiz: `bundle_tests.rs`'nin `recursive_bundle_with_many_fields_*`
    /// ve `handshake_payload_recursive_struct_with_many_fields_*` testleri.
    /// Eski davranış 8⁹ port açıyordu (saatler, >10 GB). Döngüye ulaşan
    /// tip açılmaz (ADR-0069: açılım tip çizgesinin `recursive_types`
    /// kümesini atlar): hiç alan açılmaz; tip çizgesi tek düğüme sabit
    /// sayıda bakar.
    #[test]
    fn a_recursive_bundle_or_payload_expands_no_field() {
        for payload in [false, true] {
            let (res, work) = parse_counted(&self_referential(payload));
            assert_eq!(res.error_codes(), ["E4009"], "payload {payload}");
            assert_eq!(
                (work.bundle_fields, work.payload_fields, work.ast_writes),
                (0, 0, 0),
                "payload {payload}: {work:?}"
            );
            assert!(
                work.type_lookups <= LOOKUPS_PER_TYPE,
                "payload {payload}: {work:?}"
            );
        }
    }

    /// 13 seviye, her seviyede bir sonrakinin iki alanı: 2¹³ yaprak.
    fn diamond(payload: bool) -> String {
        let mut src = String::from(if payload {
            "struct L13 { d : u8 }\n"
        } else {
            "struct port L13 { out d : u8 }\n"
        });
        for i in (0..13).rev() {
            let n = i + 1;
            src.push_str(&if payload {
                format!("struct L{i} {{ a : L{n}, b : L{n} }}\n")
            } else {
                format!("struct port L{i} {{ out a : L{n}\n out b : L{n} }}\n")
            });
        }
        src.push_str(if payload {
            "module M {\n    in clk : clock\n    in x : Handshake<L0>\n}"
        } else {
            "module M { in x : L0 }"
        });
        src
    }

    /// İkiz: `bundle_tests.rs`'nin `diamond_dag_expansion_is_bounded_by_budget`
    /// ve `handshake_payload_diamond_is_bounded_by_budget` testleri.
    /// Açılım ilk aşımda durur (ADR-0067: derinlik `MAX_NESTING`'i ya da
    /// port bütçesini ilk aşan dal E4010, sonrası açılmaz). Bundle açılımı
    /// bir yol boyunca iner: 0..=MAX_NESTING derinliklerinin her birinde
    /// `a`'ya bakar ve aşımdan sonra `b`'ye bakıp döner, toplam
    /// `2 * (MAX_NESTING + 1)` bakış. Payload açılımı 0..=MAX_NESTING + 1
    /// derinliklerine birer kez iner; MAX_NESTING + 1'de aşım. Durmayan
    /// açılım 2¹³ yaprağa iner.
    #[test]
    fn a_diamond_stops_expanding_at_the_first_overflow() {
        let (res, work) = parse_counted(&diamond(false));
        assert_eq!(res.error_codes(), ["E4010"]);
        assert!(work.bundle_fields <= 2 * (MAX_NESTING + 1), "{work:?}");
        let (res, work) = parse_counted(&diamond(true));
        assert_eq!(res.error_codes(), ["E4010"]);
        assert!(work.payload_fields <= MAX_NESTING + 2, "{work:?}");
        // Tip çizgesi: 14 düğüm, düğüm başına sabit bakış.
        assert!(work.type_lookups <= 14 * LOOKUPS_PER_TYPE, "{work:?}");
    }

    /// Tip çizgesinin bir denetimde bir düğümün hedeflerine kaç kez
    /// baktığı, yol notu hariç: bileşenler iki kez (döngü ve derinlik
    /// denetimi), döngü kenarları bir kez. Yol notu yalnız
    /// `MAX_PATH_COMPONENT` (64) tipe kadar olan bileşende aranır.
    const LOOKUPS_PER_TYPE: usize = 3;

    /// `n` tipten halka: `S(i)` → `S(i + 1 mod n)`.
    fn ring(n: usize, port: bool) -> String {
        let (kw, dir) = if port {
            ("struct port", "out ")
        } else {
            ("struct", "")
        };
        let mut s = String::new();
        for i in 0..n {
            s.push_str(&format!("{kw} S{i} {{ {dir}n : S{} }}\n", (i + 1) % n));
        }
        s.push_str("module M { in a : S0 }\n");
        s
    }

    /// İkiz: `type_graph_tests.rs::large_cycle_is_linear_and_reports_component_size`.
    /// ADR-0067'nin döngü araması halkada süper-doğrusaldı (2000 struct
    /// port: 0,79 s release); Tarjan ve yalnız küçük bileşende yol notu
    /// doğrusaldır: 3000 tipte düğüm başına sabit bakış. Her E4009 için
    /// yol arayan not 3000² bakış yapardı.
    #[test]
    fn a_large_cycle_looks_at_each_type_a_constant_number_of_times() {
        let n = 3000;
        for port in [false, true] {
            let (res, work) = parse_counted(&ring(n, port));
            assert_eq!(
                res.error_codes().iter().filter(|c| **c == "E4009").count(),
                n
            );
            assert!(
                work.type_lookups <= n * LOOKUPS_PER_TYPE,
                "port {port}: {work:?}"
            );
            assert_eq!(work.total(), work.type_lookups, "port {port}: {work:?}");
        }
    }
}
