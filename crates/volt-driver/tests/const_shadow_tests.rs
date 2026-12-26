//! Sabit gölgesi (RTL IR Aşama 1, #422, ADR-0171): SV üreticinin bir
//! sabitin değerini okuduğu her yerde verdiği değer, tip denetiminin sabit
//! değer tablosundaki (`CheckedTypes::const_value`, `enum_codes`) değerle
//! karşılaştırılır. Girdi genişlik gölgesininkidir (`shadow_corpus`).
//!
//! Sınıflar (ADR-0171):
//! - (a) iki taraf değer veriyor ve farklı: sessiz-yanlış adayı;
//! - (b1) üretici değer veriyor, tablo vermiyor: tip denetiminin görmediği
//!   bir değer donanıma giriyor (#500'ün biçimi). #632 tablonun son üç
//!   eksiğini kapattı; (b1) katıdır: tek bir okuma testi düşürür;
//! - (b2) tablo değer veriyor, üretici vermiyor: bugünkü E0003/E2005
//!   (#422'nin kalanı);
//! - bilinen boşluk: blok içi `for`'un bir yinelemesinde tablonun değeri
//!   yok ([`GAP_LOOP`]). #644 tablonun yineleme başına değerini getirdi
//!   (ADR-0182); bilinen boşluk katıdır: tek bir okuma testi düşürür;
//! - (c) dilin tanımladığı fark: kuralı ve dayandığı madde [`C_RULES`]'ta.
//!
//! Test (b1) ve bilinen boşluk için katıdır, öteki sınıflar için değil
//! (katı hâl Aşama 1'in geçişinden önce, ADR-0171 §6): tablo `--nocapture`
//! ile yazdırılır; bir (b1) ya da bilinen boşluk çıkarsa, bir sınıfın
//! sayısı ölçülenden ([`LIMITS`]) büyükse ya da bilinen listede
//! ([`KNOWN_A`]) olmayan bir (a) çıkarsa test düşer (ADR-0125 biçimi,
//! [`verdict`]). Sonraki PR'lar sayıları yalnız düşürür. Okumanın tablodaki
//! karşılığı okumanın yineleme zinciriyle aranır (`LoopChain::of`,
//! `CheckedTypes::const_value_in`). Kayıt üretilen SV'yi değiştirmez: her
//! birim kayıtlı ve kayıtsız iki kez üretilir, metinler aynı olmalı.

mod const_shadow;
mod shadow_corpus;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::Path;

use const_shadow::{
    compare_notes, root_expr, shapes, Class, Finding, Totals, Unit, B1_REASON, C_RULES, GAP_LOOP,
};
use shadow_corpus::{display_name, has_error};
use volt_ast::{Expr, Idx, SourceFile};
use volt_sv_emit::const_shadow::{record, ConstNote, Notes};
use volt_sv_emit::{ConstArrayStyle, SvaMode};

/// Okuma yerinin adı: kaydın adı ya da çağıran satırı içeren fonksiyon
/// (`#[track_caller]` satırından geriye ilk `fn`).
fn site_name(note: &ConstNote, sources: &mut HashMap<String, Vec<String>>) -> String {
    if let Some(site) = note.site {
        return site.to_string();
    }
    let file = note.caller.file().replace('\\', "/");
    let rel = file
        .rsplit_once("volt-sv-emit/src/")
        .map_or(file.as_str(), |(_, r)| r)
        .to_string();
    let lines = sources.entry(rel.clone()).or_insert_with(|| {
        let path = shadow_corpus::repo_root()
            .join("crates/volt-sv-emit/src")
            .join(&rel);
        std::fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    });
    let line = note.caller.line() as usize;
    let name = lines[..line.min(lines.len())]
        .iter()
        .rev()
        .find_map(|l| {
            let at = l.find("fn ")?;
            let before = &l[..at];
            if !(before.trim().is_empty()
                || before.trim_end().ends_with("pub(crate)")
                || before.trim_end().ends_with("pub"))
            {
                return None;
            }
            let rest = &l[at + 3..];
            let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_'))?;
            Some(rest[..end].to_string())
        })
        .unwrap_or_else(|| "?".to_string());
    format!("{rel}::{name}")
}

fn skip(
    totals: &mut Totals,
    reason: &'static str,
    main: &Path,
    d: &[volt_diagnostics::Diagnostic],
) {
    let codes: BTreeSet<&str> = d
        .iter()
        .filter(|d| !d.code.is_warning())
        .map(|d| d.code.as_str())
        .collect();
    let codes: Vec<&str> = codes.into_iter().collect();
    totals.skipped.entry(reason).or_default().push(format!(
        "{} [{}]",
        display_name(main),
        codes.join(" ")
    ));
}

fn compare_unit(main: &Path, totals: &mut Totals) {
    let a = match shadow_corpus::analyze(main) {
        Ok(a) => a,
        Err(s) => {
            skip(totals, s.reason, main, &s.diagnostics);
            return;
        }
    };
    let ast = &a.unit.parsed.ast;
    let names = a.unit.source_names();
    let texts = volt_sv_emit::unit_source_texts(&names, &a.unit.map);
    let checked = a.analysis.typeck.checked_types(ast);
    // Kipler okuma yerlerini değiştirir: `prev(x, N)`'in N'i kontratlarda
    // (Separate) ve `volt verify`'ın düzeneğinde (Immediate) okunur.
    let mut notes = Notes::default();
    let mut refused: Vec<volt_span::Span> = Vec::new();
    for mode in [SvaMode::None, SvaMode::Separate, SvaMode::Immediate] {
        let emit = || {
            volt_sv_emit::emit_unit(
                ast,
                "shadow.volt",
                &texts,
                mode,
                ConstArrayStyle::default(),
                &checked,
            )
        };
        let plain = emit();
        let (recorded, mut part) = record(emit);
        let sva = |o: &volt_sv_emit::EmitOutput| {
            o.sva_files
                .iter()
                .map(|f| f.content.clone())
                .collect::<Vec<_>>()
        };
        assert!(
            plain.sv == recorded.sv && sva(&plain) == sva(&recorded),
            "{} ({mode:?}): sabit kaydı üretilen SV'yi değiştirdi",
            main.display()
        );
        refused.extend(
            recorded
                .diagnostics
                .iter()
                .filter(|d| matches!(d.code.as_str(), "E0003" | "E2005"))
                .flat_map(|d| d.spans.iter().filter(|l| l.primary).map(|l| l.span)),
        );
        // Üreticinin reddettiği birim de karşılaştırılır: (b2) bugünkü
        // E0003/E2005'lerdir (#422).
        if mode == SvaMode::None {
            totals.units += 1;
            if has_error(&recorded.diagnostics) {
                totals.emitter_errors.push(format!(
                    "{} [{}]",
                    display_name(main),
                    recorded
                        .diagnostics
                        .iter()
                        .filter(|d| !d.code.is_warning())
                        .map(|d| d.code.as_str())
                        .collect::<BTreeSet<_>>()
                        .into_iter()
                        .collect::<Vec<_>>()
                        .join(" ")
                ));
            }
        }
        notes.consts.append(&mut part.consts);
        notes.enums.append(&mut part.enums);
    }
    thread_local! {
        /// Okuma yerinin fonksiyon adı için okunan üretici kaynakları.
        static SOURCES: RefCell<HashMap<String, Vec<String>>> = RefCell::default();
    }
    compare_notes(
        &Unit {
            ast,
            checked: &checked,
            map: &a.unit.map,
            shapes: &shapes(ast, &a.analysis.resolve),
            refused: &refused,
        },
        &notes,
        &mut |n| SOURCES.with(|s| site_name(n, &mut s.borrow_mut())),
        &display_name,
        totals,
    );
}

#[test]
fn emitter_constants_are_compared_with_the_type_checker() {
    let mut totals = Totals::default();
    let (files, book) =
        shadow_corpus::for_each_input("const-shadow", &mut |path| compare_unit(path, &mut totals));
    let mut report = String::new();
    let _ = writeln!(
        report,
        "sabit gölgesi: {files} dosya + {book} kitap bloğu; derlenen birim {}; atlanan {:?}",
        totals.units,
        totals
            .skipped
            .iter()
            .map(|(r, v)| (*r, v.len()))
            .collect::<BTreeMap<_, _>>()
    );
    let _ = writeln!(
        report,
        "okuma {}, karşılaştırma {}, kopya eşleşen {}, kopya kökenle {}, enum {}",
        totals.reads, totals.comparisons, totals.copy_matched, totals.copy_origin, totals.enums
    );
    for ((class, reason), n) in &totals.by_class {
        let _ = writeln!(report, "  {class:?}\t{n}\t{reason}");
    }
    for f in &totals.emitter_errors {
        let _ = writeln!(report, "  üretici hatası (karşılaştırıldı): {f}");
    }
    let _ = writeln!(report, "okuma yeri başına:");
    for (site, classes) in &totals.by_site {
        let _ = writeln!(report, "  {site}: {classes:?}");
    }
    for f in &totals.findings {
        let _ = writeln!(
            report,
            "  [{:?}] {} | {} | {} | `{}` | üretici {} | tablo {}",
            f.class, f.reason, f.site, f.location, f.snippet, f.emitted, f.checked
        );
    }
    println!("{report}");
    assert!(totals.units > 0, "hiç birim karşılaştırılmadı\n{report}");
    assert!(
        totals.comparisons > 0,
        "hiç okuma karşılaştırılmadı\n{report}"
    );
    assert!(
        totals.enums > 0,
        "hiç enum kodlaması karşılaştırılmadı\n{report}"
    );
    assert!(book > 0, "kitapta volt bloğu bulunmadı\n{report}");
    // Her okuma yeri derlemde en az bir kez karşılaştırılır: kaydı
    // bozulan ya da artık çağrılmayan yer burada görünür.
    for site in SITES {
        assert!(
            totals.by_site.contains_key(site),
            "`{site}` okuma yeri derlemde hiç karşılaştırılmadı\n{report}"
        );
    }
    if let Err(message) = verdict(&totals) {
        panic!("{message}");
    }
}

/// Derlemde en az bir kez görülen okuma yerleri (ADR-0171'in envanteri).
/// Değeri tip denetiminin tablosundan okuyan yer (ADR-0183:
/// `builtin_prim.rs::builtin_inst_info`, `past.rs::prev_depth`) ortak
/// değerlendiriciyi çağırmaz, gölgede kaydı yoktur ve listeden çıkar.
const SITES: [&str; 13] = [
    "fold_literal_arith",
    "fold_const_path (loop)",
    "const_int (top level)",
    "const_array_element",
    "const_array_elements",
    "sig_of_typeref (width)",
    "enum_layout (kodlar)",
    "generate.rs::for_bounds",
    "lib.rs::match_arm_label",
    "lib.rs::array_reg_sig",
    "enums.rs::arm_cover",
    "expr.rs::write_const_value",
    "expr.rs::shift_amount",
];

/// Bilinen (a) ayrışmaları: (konum, issue). Her (a) bir issue'ya bağlıdır;
/// issue'su henüz açılmamış bulgu "issue bekliyor" notuyla girer
/// (ADR-0171, bakımcı kararı §10.15: gölge ilerler). Bu PR'ın ölçümünde
/// (a) yoktur.
const KNOWN_A: [(&str, &str); 0] = [];

/// Ölçülen sayılar (ADR-0171 §5); bir sınıfın sayısı bunu geçerse
/// test düşer. Sonraki PR'lar sayıları yalnız düşürür. (c) sınırlanmaz:
/// kuralı dilin kuralıdır ve sayısı derlemin fn çağrılarıyla büyür;
/// gerekçesi [`C_RULES`]'ta olmalıdır.
const LIMITS: [(Class, &str, usize); 4] = [
    // Bilinen boşluğun sınırı yok (katı, #644): 297 okuma tablonun
    // yineleme başına değeriyle uyuşan oldu.
    // Üretici değeri katlamaz, ifadeyi SV'ye yazar (`K as u3`, `K[7:6]`,
    // `~B`, `K - 1`, enum tipli sabit adı): SystemVerilog hesaplar.
    // +1 #667'den (bakımcı onayı 2026-12-12; #632'nin kapsamı): hedefe
    // yazılan `if` ifadesinin kolu kök atama gibi `pushes_into`'dan geçer
    // (ADR-0177) ve işlenenini `fold_literal_arith`'e sorar:
    // tests/ui/pass/600:56 `if A + 1 > 255 { P { a: (A + 1) / 4 } }`
    // kolundaki `A + 1` (tablo 256). Üretilen SV değişmedi.
    // +4 #686/#689'dan (bakımcı onayı 2026-12-14): struct'ın paketlenmiş
    // vektörünün yaprağı ve dizi literalinin elemanı hedefe yazılan değer
    // gibi `emit_assigned`'dan, yani `pushes_into`'dan geçer (ADR-0175) ve
    // işlenenini `fold_literal_arith`'e sorar; gölge daha çok okuma
    // kaydeder. tests/ui/pass/600 satır 48, 51, 52 ve 57'deki `A + 1`
    // (`P { a: (A + 1) / 2 }`, `[(A + 1) / 2, 1]`, `SA { v: [...] }`,
    // `[(A + 1) / 2; 2]`; tablo 256). Üretilen SV değişmedi.
    (Class::B2, "üretici değeri SV ifadesi olarak yazıyor", 140),
    // #422'nin kalanı: üretici E0003/E2005 verir (`5 as u8` enum değeri).
    (Class::B2, "üretici reddediyor (E0003/E2005)", 2),
    (Class::B2, "üretici kodlamıyor", 1),
    // Struct indirgemesinin kurduğu düğümler (yaprak dilimlerinin
    // sınırları) ve kökeni yazılmamış fn açılımı kopyaları.
    // +44 #686/#689'dan (bakımcı onayı 2026-12-14): paketlenmiş vektörün
    // yaprağı `emit_assigned`'dan geçer (ADR-0175), o da yaprak diliminin
    // kendi genişliğini okur (`expr.rs::own_width`); gölge kökü olmayan bu
    // düğümlerde daha çok okuma kaydeder. Var olan dosyalardan +30:
    // tests/ui/pass/610 (26), tests/real_bugs/610 (2), tests/ui/pass/618
    // (2), hepsi `d as SP` biçimindeki struct dönüşümünün yaprak
    // dilimleri. Bu PR'ın eklediği dosyalardan +14:
    // tests/real_bugs/686_prim_input_width.volt (7) ve
    // tests/ui/pass/686_wide_target_writes.volt (7), primitife verilen
    // struct değeri ve okunan alanları. Üretilen SV değişmedi.
    (Class::Unmatched, "kopya düğüm, kökü yok", 462),
];

/// Gölgenin kararı (ADR-0171): bilinen listede olmayan (a) yok, (b1) yok
/// (#632), (c) gerekçeleri [`C_RULES`]'ta, sınıf sayıları [`LIMITS`]'i
/// geçmiyor. Değilse
/// hata metni ADR-0125'in üç parçasını taşır.
fn verdict(totals: &Totals) -> Result<(), String> {
    let mut what = Vec::new();
    for f in &totals.findings {
        let known = KNOWN_A.iter().any(|(loc, _)| *loc == f.location);
        match f.class {
            Class::A if !known => what.push(format!(
                "  (a) yeni sessiz-yanlış adayı: {} | {} `{}`: üretici {}, tablo {}",
                f.site, f.location, f.snippet, f.emitted, f.checked
            )),
            Class::B1 => what.push(format!(
                "  (b1) tablo değer vermiyor: {} | {} `{}`: üretici {}",
                f.site, f.location, f.snippet, f.emitted
            )),
            Class::KnownGap => what.push(format!(
                "  bilinen boşluk, tablo bu yinelemenin değerini taşımıyor: {} | {} `{}`: üretici {}",
                f.site, f.location, f.snippet, f.emitted
            )),
            Class::C if !C_RULES.contains(&f.reason) => what.push(format!(
                "  (c) listede olmayan gerekçe `{}`: {} `{}`",
                f.reason, f.location, f.snippet
            )),
            Class::Agree
            | Class::BothNone
            | Class::A
            | Class::B2
            | Class::C
            | Class::Unmatched => {}
        }
    }
    for &(class, reason, limit) in &LIMITS {
        let n = totals.by_class.get(&(class, reason)).copied().unwrap_or(0);
        if n > limit {
            what.push(format!(
                "  {class:?} \"{reason}\": {n}, bu PR'ın ölçümü {limit}"
            ));
        }
    }
    for (&(class, reason), &n) in &totals.by_class {
        let listed = LIMITS.iter().any(|&(c, r, _)| c == class && r == reason);
        if matches!(class, Class::B2 | Class::KnownGap | Class::Unmatched) && !listed {
            what.push(format!("  {class:?} \"{reason}\": {n}, sınırı yok"));
        }
    }
    if what.is_empty() {
        return Ok(());
    }
    Err(format!(
        "sabit gölgesi: SV üreticisi ile tip denetiminin sabit değerleri ayrışıyor\n\
         ne oldu:\n{}\n\
         neden: üretici bir sabitin değerini kendi değerlendiricisiyle bulur ve \
         donanıma o yazılır; Volt'taki anlamı tip denetiminin değeridir. (a) iki \
         değerin farkıdır: donanım tip denetiminin denetlediğinden başka bir \
         değerle çalışır. (b1) tip denetiminin görmediği bir değerin donanıma \
         girmesi, (b2) tip denetiminin kabul ettiğini üreticinin katlayamamasıdır; \
         bilinen boşluk blok içi `for`'un bir yinelemesinde tablonun değerinin \
         olmamasıdır. Sayıları RTL IR Aşama 1'in geçişinden önce yalnız düşer (ADR-0171).\n\
         ne yapabilirsin: spec'e göre doğru değeri bul (const-eval.md, ADR-0167). \
         Yeni bir (a) bir \"silent-wrong\" issue'sudur: issue'yu aç ve bulguyu \
         KNOWN_A'ya issue numarasıyla ekle; susturan bir istisna eklenmez. Sayı \
         (b1) ya da (b2)'de arttıysa yeni girdinin hangi okuma yerinden geldiğine \
         bak (tablo `--nocapture` ile yazdırılır): tip denetimi değeri biliyorsa \
         tabloya yazdır. (b1)'in sınırı yoktur, değeri tabloya yazılmalıdır \
         (#632); bilinen boşluğun da sınırı yoktur: tip denetimi değeri o \
         yinelemenin zinciriyle (LoopChain::of) yazmalıdır (#644). (b2) bilerek \
         eklenen bir biçimse sayıyı nedeniyle LIMITS'te \
         güncelle. Yeni bir (c) gerekçesi dilin bir kuralına dayanır ve bir ADR \
         ile C_RULES'a girer.",
        what.join("\n")
    ))
}

/// Sınanan bir karar için tek bulgulu toplam.
fn totals_with(class: Class, reason: &'static str, location: &str) -> Totals {
    let mut totals = Totals::default();
    *totals.by_class.entry((class, reason)).or_default() += 1;
    totals.findings.insert(Finding {
        class,
        reason,
        site: "expr.rs::shift_amount".to_string(),
        location: location.to_string(),
        snippet: "x >> (K - 4)".to_string(),
        emitted: "-1".to_string(),
        checked: "511".to_string(),
    });
    totals
}

/// Yeni bir (a) testi düşürür; mesaj ADR-0125'in üç parçasını, yeri ve
/// iki değeri taşır.
#[test]
fn a_new_silent_wrong_candidate_fails_with_what_why_and_how() {
    let message = verdict(&totals_with(Class::A, "farklı değer", "yeni.volt:3:9"))
        .expect_err("(a) testi düşürmeli");
    for part in [
        "ne oldu:",
        "neden:",
        "ne yapabilirsin:",
        "(a) yeni sessiz-yanlış adayı",
        "expr.rs::shift_amount",
        "yeni.volt:3:9",
        "üretici -1, tablo 511",
    ] {
        assert!(message.contains(part), "`{part}` yok:\n{message}");
    }
}

/// Listede olmayan bir (c) gerekçesi testi düşürür; listedekiler, uyuşan ve
/// iki tarafı değersiz karşılaştırmalar düşürmez.
#[test]
fn only_the_listed_rules_are_expected_differences() {
    let message = verdict(&totals_with(Class::C, "yeni bir gerekçe", "y.volt:1:1"))
        .expect_err("listede olmayan (c) testi düşürmeli");
    assert!(message.contains("(c) listede olmayan gerekçe"), "{message}");
    for rule in C_RULES {
        assert!(
            verdict(&totals_with(Class::C, rule, "y.volt:1:1")).is_ok(),
            "{rule}"
        );
    }
    assert!(verdict(&totals_with(Class::Agree, "aynı değer", "y.volt:1:1")).is_ok());
    assert!(verdict(&totals_with(
        Class::BothNone,
        "iki taraf da değersiz",
        "y.volt:1:1"
    ))
    .is_ok());
}

/// Tek bir (b1) testi düşürür (#632: tablo üreticinin katladığı her değeri
/// taşır); mesaj okuma yerini, konumu ve üreticinin değerini söyler.
#[test]
fn a_single_b1_read_fails() {
    let message = verdict(&totals_with(Class::B1, B1_REASON, "b.volt:4:2"))
        .expect_err("(b1) testi düşürmeli");
    for part in [
        "ne oldu:",
        "(b1) tablo değer vermiyor",
        "expr.rs::shift_amount",
        "b.volt:4:2",
        "üretici -1",
    ] {
        assert!(message.contains(part), "`{part}` yok:\n{message}");
    }
    assert!(
        !LIMITS.iter().any(|&(c, ..)| c == Class::B1),
        "(b1) sınırsız olmamalı"
    );
}

/// Tek bir bilinen boşluk okuması testi düşürür (#644: tablo blok içi
/// `for`'un her yinelemesindeki değeri taşır); mesaj okuma yerini, konumu
/// ve üreticinin değerini söyler. Bilinen boşluğun sınırı yoktur.
#[test]
fn a_single_known_gap_read_fails() {
    let message = verdict(&totals_with(Class::KnownGap, GAP_LOOP, "g.volt:7:3"))
        .expect_err("bilinen boşluk testi düşürmeli");
    for part in [
        "ne oldu:",
        "bilinen boşluk, tablo bu yinelemenin değerini taşımıyor",
        "expr.rs::shift_amount",
        "g.volt:7:3",
        "üretici -1",
        "LoopChain::of",
    ] {
        assert!(message.contains(part), "`{part}` yok:\n{message}");
    }
    assert!(
        !LIMITS.iter().any(|&(c, ..)| c == Class::KnownGap),
        "bilinen boşluk sınırsız olmamalı"
    );
}

/// Bir sınıfın sayısı bu PR'ın ölçümünü geçince test düşer; ölçüme eşitse
/// düşmez. Sınırı yazılmamış bir (b) gerekçesi de düşürür.
#[test]
fn a_count_above_the_measured_limit_fails() {
    let (class, reason, limit) = LIMITS[0];
    let mut totals = Totals::default();
    totals.by_class.insert((class, reason), limit);
    assert!(verdict(&totals).is_ok(), "ölçüme eşit sayı düşürmemeli");
    totals.by_class.insert((class, reason), limit + 1);
    let message = verdict(&totals).expect_err("sınırın üstü düşürmeli");
    assert!(
        message.contains(&format!("bu PR'ın ölçümü {limit}")),
        "{message}"
    );
    let message = verdict(&totals_with(Class::B2, "yeni bir boşluk", "y.volt:1:1"))
        .expect_err("sınırı olmayan gerekçe düşürmeli");
    assert!(message.contains("sınırı yok"), "{message}");
    let message = verdict(&totals_with(
        Class::KnownGap,
        "issue'suz boşluk",
        "y.volt:1:1",
    ))
    .expect_err("sınırı olmayan bilinen boşluk düşürmeli");
    assert!(message.contains("sınırı yok"), "{message}");
}

/// Derlemde olmayan blok içi `for` biçimleri (#644): iç içe iki ve üç
/// döngü, döngüden bağımsız ifade, turlar arası aynı değer (`i / 4 + 2`
/// her turda 2), sınırı sabitten gelen ve dış değişkene bağlı iç sınır
/// (`0..(N - i)`), aynı adla gölgeleme. (Modül düzeyi `for`'un gövdesi
/// `comb`/`on` taşımaz: generate `for`'un içinde blok içi `for` yazılamaz.)
const LOOP_FORMS: [(&str, &str); 6] = [
    (
        "nested_two",
        "module M {\n    in  clk : clock\n    in  a : bits<8>\n    out y : bits<6>\n    reg r : bits<6> = 0 as bits<6>\n    on clk {\n        for i in 0..3 {\n            for j in 0..2 { r[i * 2 + j] <= a[i + j] }\n        }\n    }\n    y = r\n}\n",
    ),
    (
        "nested_three",
        "module M {\n    in  a : [bool; 8]\n    out y : [bool; 8]\n    wire w : [bool; 8]\n    comb {\n        for i in 0..2 {\n            for j in 0..2 {\n                for k in 0..2 { w[i * 4 + j * 2 + k] = a[k * 4 + j * 2 + i] }\n            }\n        }\n    }\n    y = w\n}\n",
    ),
    (
        "independent",
        "const K : u8 = 2\nmodule M {\n    in  a : [bool; 8]\n    out y : [bool; 4]\n    wire w : [bool; 4]\n    comb {\n        for i in 0..4 { w[i] = a[K + 1] }\n    }\n    y = w\n}\n",
    ),
    (
        "same_value",
        "module M {\n    in  a : [bool; 8]\n    out y : [bool; 4]\n    wire w : [bool; 4]\n    comb {\n        for i in 0..4 { w[i] = a[i / 4 + 2] }\n    }\n    y = w\n}\n",
    ),
    (
        "const_bound",
        "const N : u8 = 3\nmodule M {\n    in  a : [bool; 8]\n    out y : [bool; 8]\n    wire w : [bool; 8]\n    comb {\n        for i in 0..8 { w[i] = false }\n        for i in 0..N {\n            for j in 0..(N - i) { w[i * N + j] = a[i + j] }\n        }\n    }\n    y = w\n}\n",
    ),
    (
        "shadowed_name",
        "module M {\n    in  a : [bool; 8]\n    out y : [bool; 6]\n    wire w : [bool; 6]\n    comb {\n        for i in 0..2 {\n            for i in 0..3 { w[i] = a[i + 1] }\n            for j in 3..6 { w[j] = a[i] }\n        }\n    }\n    y = w\n}\n",
    ),
];

/// Her biçimde üreticinin her okuması tablonun o yinelemedeki değeriyle
/// karşılaştırılır: hepsi uyuşan ya da iki taraf değersizdir; bilinen
/// boşluk yoktur (#644 öncesi 46 okuma bilinen boşluktu).
#[test]
fn loop_forms_have_a_table_value_in_every_iteration() {
    let dir = std::env::temp_dir().join(format!("volt-const-loops-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    let mut report = String::new();
    for (tag, src) in LOOP_FORMS {
        let path = dir.join(format!("{tag}.volt"));
        std::fs::write(&path, src).expect("yazılmalı");
        let mut totals = Totals::default();
        compare_unit(&path, &mut totals);
        let _ = writeln!(
            report,
            "  {tag}: birim {}, atlanan {:?}, karşılaştırma {}, {:?}",
            totals.units, totals.skipped, totals.comparisons, totals.by_class
        );
        for f in &totals.findings {
            let _ = writeln!(
                report,
                "    [{:?}] {} | {} | `{}` | üretici {} | tablo {}",
                f.class, f.site, f.location, f.snippet, f.emitted, f.checked
            );
        }
        let agree = totals
            .by_class
            .get(&(Class::Agree, "aynı değer"))
            .copied()
            .unwrap_or(0);
        assert!(
            totals.units == 1
                && agree > 0
                && totals
                    .by_class
                    .keys()
                    .all(|(c, _)| matches!(c, Class::Agree | Class::BothNone)),
            "{tag}: her okuma uyuşmalı\n{report}"
        );
        if let Err(message) = verdict(&totals) {
            panic!("{tag}: {message}\n{report}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    println!("blok içi for biçimleri:\n{report}");
}

/// #422'nin kalanı: tip denetiminin kabul ettiği, üreticinin E0003/E2005
/// ile reddettiği sabit biçimleri. Her biri (kaynak, beklenen kod,
/// reddedilen ifade, tablonun değeri). Değerler spec'ten elle: `clog2(16)`
/// 4 (const-eval.md §6); `~250` `u8`'de 5 ve `~5` 250 (ADR-0167 Karar 3:
/// `~` işleneninin tipinin genişliğinde); `260 as u8` 4 ve `300 as u8` 44
/// (ADR-0167 Karar 2: `as` keser); `5 as u8` 5.
const REFUSED: [(&str, &str, &str, &str, Option<i128>); 12] = [
    (
        "width_clog2",
        "const N : u8 = 16\nmodule M {\n    in  a : bits<clog2(N)>\n    out y : bits<clog2(N)>\n    y = a\n}\n",
        "E2005",
        "clog2(N)",
        Some(4),
    ),
    (
        "width_not",
        "const K : u8 = 250\nmodule M {\n    in  a : bits<~K>\n    out y : bits<~K>\n    y = a\n}\n",
        "E2005",
        "~K",
        Some(5),
    ),
    (
        "width_cast",
        "const K : u16 = 260\nmodule M {\n    in  a : bits<K as u8>\n    out y : bits<K as u8>\n    y = a\n}\n",
        "E2005",
        "K as u8",
        Some(4),
    ),
    (
        "array_len",
        "const N : u8 = 16\nmodule M {\n    in  clk : clock\n    in  a : u8\n    out y : u8\n    reg m : [u8; clog2(N)] = [0; clog2(N)]\n    on clk { m[0] <= a }\n    y = m[0]\n}\n",
        "E2005",
        "clog2(N)",
        Some(4),
    ),
    (
        "const_clog2",
        "const W : u8 = clog2(16)\nmodule M {\n    in  a : u8\n    out y : u8\n    y = a + W\n}\n",
        "E0003",
        "clog2(16)",
        Some(4),
    ),
    (
        "const_cast",
        "const W : u8 = 300 as u8\nmodule M {\n    in  a : u8\n    out y : u8\n    y = a + W\n}\n",
        "E0003",
        "300 as u8",
        Some(44),
    ),
    (
        "const_not",
        "const K : u8 = 5\nconst W : u8 = ~K\nmodule M {\n    in  a : u8\n    out y : u8\n    y = a + W\n}\n",
        "E0003",
        "~K",
        Some(250),
    ),
    (
        "enum_cast",
        "enum E : u8 { A = 5 as u8, B = 9 }\nmodule M {\n    in  e : E\n    out y : bool\n    y = e == E::A\n}\n",
        "E0003",
        "5 as u8",
        Some(5),
    ),
    (
        "leaf_clog2",
        "struct P {\n    a : u8\n}\nconst Q : P = P { a: clog2(16) }\nmodule M {\n    out y : u8\n    y = Q.a\n}\n",
        "E0003",
        "clog2(16)",
        Some(4),
    ),
    (
        "index_clog2",
        "module M {\n    in  a : u8\n    out y : bool\n    y = a[clog2(16)]\n}\n",
        "E0003",
        "clog2(16)",
        Some(4),
    ),
    (
        "shift_clog2",
        "module M {\n    in  a : u8\n    out y : u8\n    y = a >> clog2(16)\n}\n",
        "E0003",
        "clog2(16)",
        Some(4),
    ),
    (
        "inline_clog2",
        "module M {\n    in  a : u8\n    out y : u8\n    y = a + clog2(16)\n}\n",
        "E0003",
        "clog2(16)",
        None,
    ),
];

#[test]
fn the_refused_constant_forms_of_issue_422_have_a_table_value() {
    let dir = std::env::temp_dir().join(format!("volt-const-refused-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("geçici dizin");
    let mut report = String::new();
    for (tag, src, code, text, want) in REFUSED {
        let path = dir.join(format!("{tag}.volt"));
        std::fs::write(&path, src).expect("yazılmalı");
        let a = shadow_corpus::analyze(&path).unwrap_or_else(|s| {
            panic!(
                "{tag}: tip denetimi kabul etmeli: {} {:?}",
                s.reason, s.diagnostics
            )
        });
        let ast = &a.unit.parsed.ast;
        let names = a.unit.source_names();
        let texts = volt_sv_emit::unit_source_texts(&names, &a.unit.map);
        let checked = a.analysis.typeck.checked_types(ast);
        let (out, notes) = record(|| {
            volt_sv_emit::emit_unit(
                ast,
                "shadow.volt",
                &texts,
                SvaMode::None,
                ConstArrayStyle::default(),
                &checked,
            )
        });
        let codes: BTreeSet<&str> = out
            .diagnostics
            .iter()
            .filter(|d| !d.code.is_warning())
            .map(|d| d.code.as_str())
            .collect();
        let root_addr = ast as *const SourceFile as usize;
        let root_exprs: HashMap<Idx<Expr>, &Expr> = ast.exprs.iter_idx().collect();
        let mut seen = Vec::new();
        for n in &notes.consts {
            let Some((e, _)) = root_expr(&root_exprs, root_addr, n) else {
                continue;
            };
            let span = ast.exprs[e].span;
            if a.unit
                .map
                .source(span.file)
                .get(span.start as usize..span.end as usize)
                != Some(text)
            {
                continue;
            }
            let table = checked.const_value(e, span).map(|v| v.as_int());
            seen.push((n.value, table));
        }
        // Reddedilen ifade kök AST'de (kaynak metniyle) ve tablonun değeri.
        let table = ast
            .exprs
            .iter_idx()
            .find(|(_, x)| {
                a.unit
                    .map
                    .source(x.span.file)
                    .get(x.span.start as usize..x.span.end as usize)
                    == Some(text)
            })
            .and_then(|(e, x)| checked.const_value(e, x.span))
            .map(|v| v.as_int());
        let _ = writeln!(
            report,
            "  {tag}: üretici {codes:?}, `{text}` tablo {table:?}, okumalar {seen:?}"
        );
        assert_eq!(
            codes.into_iter().collect::<Vec<_>>(),
            [code],
            "{tag}\n{report}"
        );
        assert_eq!(table, want, "{tag}: tablonun değeri\n{report}");
        match want {
            // (b2): üretici okur, katlayamaz; tablo değeri verir.
            Some(_) => assert!(
                !seen.is_empty() && seen.iter().all(|&(e, t)| e.is_none() && t == want),
                "{tag}: üretici okumalı ve katlamamalı\n{report}"
            ),
            // Değer konumundaki çağrı: üretici okumaz (E0003 "fonksiyon
            // çağrısı"), tip denetimi değerlendirmez.
            None => assert!(seen.is_empty(), "{tag}: okuma beklenmiyor\n{report}"),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    println!("#422'nin reddedilen biçimleri:\n{report}");
}
