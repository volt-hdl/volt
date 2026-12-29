//! Modül seviyesi `for` açılımı (ADR-0056) — anlamsal geçit ve tanı
//! bağlamı: açılmış yinelemeye düşen tanı kaynak satırını gösterir ve
//! "for i = k yinelemesinde" notu taşır.

use volt_diagnostics::NoteKind;
use volt_hir::analyze;
use volt_span::SourceMap;
use volt_syntax::{parse, FileId};

fn analyze_src(src: &str) -> volt_hir::AnalysisResult {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "ayrışmalı: {:?}",
        parsed.error_codes()
    );
    analyze(&parsed.ast)
}

fn analyze_file(rel: &str) -> volt_hir::AnalysisResult {
    let path = format!("{}/../../tests/ui/{rel}", env!("CARGO_MANIFEST_DIR"));
    let src = std::fs::read_to_string(&path).expect("ui dosyası okunmalı");
    analyze_src(&src)
}

const PE: &str = "module Pe { in clk : clock\n in a : u8\n out c : u8\n reg r : u8 = 0\n on clk { r <= a }\n c = r }\n";

#[test]
fn ui_pass_75_for_instantiation_clean() {
    let r = analyze_file("pass/75_for_instantiation.volt");
    assert!(!r.has_errors(), "{:?}", r.error_codes());
}

#[test]
fn ui_pass_76_nested_for_instantiation_clean() {
    let r = analyze_file("pass/76_nested_for_instantiation.volt");
    assert!(r.diagnostics.is_empty(), "{:?}", r.error_codes());
}

#[test]
fn ui_pass_77_bundle_array_clean() {
    let r = analyze_file("pass/77_bundle_array.volt");
    assert!(r.diagnostics.is_empty(), "{:?}", r.error_codes());
}

#[test]
fn unrolled_instances_resolve_and_typecheck_like_hand_written_ones() {
    let src = format!(
        "{PE}module Top {{ in clk : clock\n in bus : [u8; 4]\n out res : [u8; 4]\n for i in 0..4 {{ let pe = Pe {{ clk: clk, a: bus[i] }}\n res[i] = pe.c }} }}"
    );
    let r = analyze_src(&src);
    assert!(r.diagnostics.is_empty(), "{:?}", r.error_codes());
}

#[test]
fn error_inside_iteration_points_at_source_line_with_iteration_note() {
    // 3. yinelemede tip hatası: `a: bus[i]` yerine bool bağlanıyor.
    let src = format!(
        "{PE}module Top {{ in clk : clock\n in flag : bool\n out res : [u8; 3]\n for i in 0..3 {{\n let pe = Pe {{ clk: clk, a: flag }}\n res[i] = pe.c }} }}"
    );
    let parsed = parse(FileId(0), &src);
    assert!(parsed.diagnostics.is_empty());
    let r = analyze(&parsed.ast);
    let errs: Vec<_> = r
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "E2003")
        .collect();
    // ADR-0068: üç yinelemede AYNI tanı → bir kez, katlanan kopyalar notta.
    assert_eq!(
        errs.len(),
        1,
        "özdeş tanı bir kez raporlanır: {:?}",
        r.error_codes()
    );
    let d = errs[0];
    assert_eq!(d.folded_ctxs.len(), 2);
    let mut map = SourceMap::new();
    map.add_file("t.volt", src.clone());
    let let_line = src.lines().position(|l| l.contains("let pe = Pe")).unwrap() as u32 + 1;
    let (line, _) = map.line_col_utf8(d.primary_span().unwrap().span);
    assert_eq!(line, let_line, "kaynak satırı gösterilmeli");
    let note = d
        .notes
        .iter()
        .find(|n| n.kind == NoteKind::Note && n.text.contains("i = "))
        .unwrap_or_else(|| panic!("yineleme notu yok: {:?}", d.notes));
    assert!(
        note.text
            .contains("occurs in 3 unrolled 'for' iterations (i = 0..2)"),
        "{}",
        note.text
    );
    // İkincil etiket `for` deyimini gösterir.
    assert!(d.spans.iter().any(|s| !s.primary));
}

#[test]
fn single_iteration_diagnostic_keeps_the_per_iteration_note() {
    // Yalnız i = 2'de hata (o yinelemede sabit indeks taşar): katlama
    // yok, eski "i = 2 yinelemesinde" notu kalır.
    let src = format!(
        "{PE}module Top {{ in clk : clock\n in a : u8\n out res : [u8; 2]\n for i in 0..3 {{ let pe = Pe {{ clk: clk, a: a }}\n res[i] = pe.c }} }}"
    );
    let r = analyze_src(&src);
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.severity == volt_diagnostics::Severity::Error)
        .unwrap_or_else(|| panic!("taşma hatası bekleniyor: {:?}", r.error_codes()));
    assert!(d.folded_ctxs.is_empty(), "{d:?}");
    let note = d
        .notes
        .iter()
        .find(|n| n.text.contains("i = 2"))
        .unwrap_or_else(|| panic!("yineleme notu yok: {:?}", d.notes));
    assert!(
        note.text.contains("in the unrolled 'for' iteration i = 2"),
        "{}",
        note.text
    );
}

#[test]
fn nested_iteration_note_lists_both_variables() {
    let src = format!(
        "{PE}module Top {{ in clk : clock\n in flag : bool\n out res : [u8; 4]\n for y in 0..2 {{ for x in 0..2 {{ let pe = Pe {{ clk: clk, a: flag }}\n res[y * 2 + x] = pe.c }} }} }}"
    );
    let r = analyze_src(&src);
    let errs: Vec<_> = r
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "E2003")
        .collect();
    assert_eq!(errs.len(), 1, "{:?}", r.error_codes());
    let note = errs[0]
        .notes
        .iter()
        .find(|n| n.text.contains("y = 0..1, x = 0..1"))
        .unwrap_or_else(|| panic!("iç içe not yok: {:?}", errs[0].notes));
    assert!(
        note.text.contains("4 unrolled 'for' iterations"),
        "{}",
        note.text
    );
}

#[test]
fn generic_instantiations_of_a_faulty_module_fold_into_one_diagnostic() {
    // ADR-0041 mono: aynı hatalı şablon 6 farklı argümanla → 6 klon,
    // gövdedeki hata 6 kez üretilir; tek tanı + "6 generic instantiations".
    let mut src = String::from(
        "module W<const K : u32> { in a : u8\n out o : i8\n o = a }\nmodule Top { in a : u8\n out o : i8\n",
    );
    for k in 1..=6 {
        src.push_str(&format!(" let w{k} = W<{k}> {{ a: a }}\n"));
    }
    src.push_str(" o = w1.o }");
    let r = analyze_src(&src);
    let errs: Vec<_> = r
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "E2002")
        .collect();
    assert_eq!(errs.len(), 1, "{:?}", r.error_codes());
    assert_eq!(errs[0].folded_ctxs.len(), 5);
    let note = errs[0]
        .notes
        .iter()
        .find(|n| n.text.contains("6 generic instantiations"))
        .unwrap_or_else(|| panic!("örnekleme notu yok: {:?}", errs[0].notes));
    assert!(note.text.contains("reported once"), "{}", note.text);
}

#[test]
fn for_over_generic_arguments_folds_iterations_and_instantiations() {
    // `W<i>` 8 yinelemede 8 farklı monomorf; W'nin gövdesindeki hata
    // her klonda: tek tanı, "8 generic instantiations".
    let src = "const N : u32 = 8\nmodule W<const K : u32> { in a : u8\n out o : i8\n o = a }\nmodule Top { in a : u8\n out os : [i8; N]\n for i in 0..N { let w = W<i> { a: a }\n os[i] = w.o } }";
    let r = analyze_src(src);
    let errs: Vec<_> = r
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "E2002")
        .collect();
    assert_eq!(errs.len(), 1, "{:?}", r.error_codes());
    assert_eq!(errs[0].folded_ctxs.len(), 7);
    assert!(
        errs[0]
            .notes
            .iter()
            .any(|n| n.text.contains("8 generic instantiations")),
        "{:?}",
        errs[0].notes
    );
}

#[test]
fn bundle_array_elements_fold_the_same_resolution_error() {
    // `[Bus; 16]` düzleştirmesi alan tipini her eleman için çözer (ctx 0):
    // bilinmeyen tip tek E1001 + "identical occurrences" notu.
    let src = "struct port Bus { in a : u8\n in b : Nope\n out c : u8 }\nmodule M { in x : [Bus; 16]\n out y : u8\n y = x[0].a }";
    let r = analyze_src(src);
    let errs: Vec<_> = r
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "E1001")
        .collect();
    assert_eq!(errs.len(), 1, "{:?}", r.error_codes());
    assert!(
        errs[0].folded_ctxs.len() >= 15,
        "{}",
        errs[0].folded_ctxs.len()
    );
    assert!(
        errs[0]
            .notes
            .iter()
            .any(|n| n.text.contains("identical occurrences")),
        "{:?}",
        errs[0].notes
    );
}

#[test]
fn iteration_specific_errors_stay_separate_after_folding() {
    // res uzunluğu 2, döngü 0..4: i = 2 ve i = 3'te farklı mesajlı taşma
    // hataları — iki ayrı tanı, her biri kendi yineleme notuyla.
    let src = format!(
        "{PE}module Top {{ in clk : clock\n in a : u8\n out res : [u8; 2]\n for i in 0..4 {{ let pe = Pe {{ clk: clk, a: a }}\n res[i] = pe.c }} }}"
    );
    let r = analyze_src(&src);
    let errs: Vec<_> = r
        .diagnostics
        .iter()
        .filter(|d| d.severity == volt_diagnostics::Severity::Error)
        .collect();
    assert_eq!(errs.len(), 2, "{:?}", r.error_codes());
    assert!(errs.iter().all(|d| d.folded_ctxs.is_empty()));
    let notes: Vec<String> = errs
        .iter()
        .flat_map(|d| d.notes.iter().map(|n| n.text.clone()))
        .collect();
    assert!(notes.iter().any(|n| n.contains("i = 2")), "{notes:?}");
    assert!(notes.iter().any(|n| n.contains("i = 3")), "{notes:?}");
}

#[test]
fn diagnostics_outside_loops_carry_no_iteration_note() {
    let src = format!(
        "{PE}module Top {{ in clk : clock\n in flag : bool\n out res : [u8; 2]\n out z : u8\n for i in 0..2 {{ let pe = Pe {{ clk: clk, a: 0 }}\n res[i] = pe.c }}\n z = flag }}"
    );
    let r = analyze_src(&src);
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == "E2003")
        .expect("z = flag tip hatası");
    assert!(d
        .notes
        .iter()
        .all(|n| !n.text.contains("yineleme") && !n.text.contains("iteration")));
}

#[test]
fn annotate_generate_is_idempotent() {
    let src = format!(
        "{PE}module Top {{ in clk : clock\n in flag : bool\n out res : [u8; 2]\n for i in 0..2 {{ let pe = Pe {{ clk: clk, a: flag }}\n res[i] = pe.c }} }}"
    );
    let parsed = parse(FileId(0), &src);
    let r = analyze(&parsed.ast);
    let twice = volt_hir::annotate_generate(&parsed.ast, r.diagnostics.clone());
    for (a, b) in r.diagnostics.iter().zip(&twice) {
        assert_eq!(a.notes.len(), b.notes.len());
        assert_eq!(a.spans.len(), b.spans.len());
    }
}

#[test]
fn instance_name_from_loop_is_not_visible_after_the_loop() {
    // Döngü kapsamı: `pe` yalnız yineleme içinde; dışarıda E1001.
    let src = format!(
        "{PE}module Top {{ in clk : clock\n in a : u8\n out res : [u8; 2]\n out z : u8\n for i in 0..2 {{ let pe = Pe {{ clk: clk, a: a }}\n res[i] = pe.c }}\n z = pe.c }}"
    );
    let r = analyze_src(&src);
    assert!(r.error_codes().contains(&"E1001"), "{:?}", r.error_codes());
}

#[test]
fn array_ports_and_wires_typecheck_with_element_access() {
    let r = analyze_src("module M { in a : [i8; 4]\n out c : [i16; 4]\n wire w : [i16; 4]\n for i in 0..4 { w[i] = a[i] as i16\n c[i] = w[i] } }");
    assert!(r.diagnostics.is_empty(), "{:?}", r.error_codes());
}

/// ADR-0070 §3.3: açılım bağlamayı `t_0` diye yeniden adlandırır; W2012
/// çözümü kullanıcının yazmadığı bu adı göstermemeli.
#[test]
fn w2012_help_in_unrolled_body_does_not_leak_generated_name() {
    volt_diagnostics::set_lang(volt_diagnostics::Lang::En);
    let r = analyze_src(
        "module M {\n    out o : [i32; 4]\n    for i in 0..4 {\n        let t = 3\n        o[i] = t\n    }\n}\n",
    );
    let w = r
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == "W2012")
        .expect("W2012 beklenir");
    let help = w.help.as_deref().unwrap_or_default();
    assert!(!help.contains("t_0"), "üretilmiş ad sızdı: {help}");
    assert!(help.contains(": i32"), "{help}");
}

// ═══ Kaynak adı (ADR-0072) ═══════════════════════════════════════════

/// Açılmış gövdedeki okunmayan `let` W1001'i üretilmiş adla (`unused_0`,
/// `unused_1`, ...) değil kaynak adıyla verir: kopyaların mesajı özdeş
/// olur, tek tanıya katlanır ve `_` önerisi kaynağa yazılabilir.
#[test]
fn w1001_in_unrolled_body_uses_source_name_and_folds() {
    volt_diagnostics::set_lang(volt_diagnostics::Lang::En);
    let r = analyze_src(
        "module M {\n    in  bus : [u8; 3]\n    out o : [u8; 3]\n    for i in 0..3 {\n        let unused = bus[i] + 1\n        o[i] = bus[i]\n    }\n}\n",
    );
    let w: Vec<_> = r
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "W1001")
        .collect();
    assert_eq!(w.len(), 1, "katlanmalı: {w:?}");
    assert_eq!(w[0].message, "unused binding: 'unused'");
    assert_eq!(
        w[0].folded_ctxs.len(),
        2,
        "ilk kopya + 2 katlanan: {:?}",
        w[0]
    );
    assert_eq!(
        w[0].help.as_deref(),
        Some("add a '_' prefix to silence: _unused")
    );
}

/// İç içe açılımda iç adın kaynağı dış yinelemenin üretilmiş adı değil
/// (`inner_0_1` → `inner`, `inner_0` değil).
#[test]
fn w1001_in_nested_unrolled_body_uses_source_name() {
    volt_diagnostics::set_lang(volt_diagnostics::Lang::En);
    let r = analyze_src(
        "module M {\n    in  bus : [u8; 4]\n    out o : [u8; 4]\n    for i in 0..2 {\n        for j in 0..2 {\n            let inner = bus[i * 2 + j]\n            o[i * 2 + j] = bus[i * 2 + j]\n        }\n    }\n}\n",
    );
    let msgs: Vec<&str> = r
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "W1001")
        .map(|d| d.message.as_str())
        .collect();
    assert_eq!(msgs, ["unused binding: 'inner'"]);
}

/// Aynı ad gövdede iki kez: E1003 kaynak adını gösterir ve katlanır.
#[test]
fn e1003_in_unrolled_body_uses_source_name() {
    volt_diagnostics::set_lang(volt_diagnostics::Lang::En);
    let r = analyze_src(
        "module M {\n    in  bus : [u8; 2]\n    out o : [u8; 2]\n    for i in 0..2 {\n        let v = bus[i]\n        let v = bus[i]\n        o[i] = v\n    }\n}\n",
    );
    let e: Vec<_> = r
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "E1003")
        .collect();
    assert_eq!(e.len(), 1, "{e:?}");
    assert_eq!(e[0].message, "'v' is already defined in this scope");
}

/// Kullanıcının kendisi `x_0` yazdıysa ad olduğu gibi kalır (yan tablo
/// yalnız açılımın ürettiği adları taşır).
#[test]
fn hand_written_suffixed_name_is_not_rewritten() {
    volt_diagnostics::set_lang(volt_diagnostics::Lang::En);
    let r =
        analyze_src("module M {\n    in  a : u8\n    out o : u8\n    let x_0 = a\n    o = a\n}\n");
    let msgs: Vec<&str> = r.diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(msgs, ["unused binding: 'x_0'"]);
}

/// `annotate_generate`, döngünün başlığını zaten etiketleyen tanıya
/// başlığın etiketini ikinci kez eklemez; yineleme notu yine eklenir
/// (ADR-0056). Etiketsiz tanıya başlık etiketi bir kez eklenir.
/// Mutasyon kapısı (#635, ADR-0109 §4, B): `annotate_one`'ın başlık
/// span'i tanıda var mı korumasını `true` yapan mutant bu testle düşer.
#[test]
fn annotate_generate_labels_the_loop_header_once() {
    use volt_diagnostics::{Diagnostic, ErrorCode, LabeledSpan};
    let src =
        "module M {\n    out y : [bool; 2]\n    for i in 0..2 {\n        y[i] = true\n    }\n}\n";
    let parsed = parse(FileId(0), src);
    let (&ctx, it) = parsed
        .ast
        .generate
        .iterations
        .iter()
        .find(|(_, it)| it.value == 0)
        .expect("i = 0 yinelemesi");
    let header = it.for_span;
    // Gövdedeki bir konum: yinelemenin ctx'iyle.
    let body = volt_span::Span { ctx, ..header };
    let raw = |with_header: bool| {
        let d = Diagnostic::error(ErrorCode::E2005, "m", LabeledSpan::primary(body, "p"), "h");
        if with_header {
            d.with_secondary(header, "the loop")
        } else {
            d
        }
    };
    for with_header in [true, false] {
        let out = volt_hir::annotate_generate(&parsed.ast, vec![raw(with_header)]);
        assert_eq!(out.len(), 1);
        let at_header = out[0].spans.iter().filter(|s| s.span == header).count();
        assert_eq!(
            at_header, 1,
            "başlık bir kez etiketlenir (tanıda vardı: {with_header}): {:?}",
            out[0].spans
        );
        assert_eq!(out[0].notes.len(), 1, "yineleme notu: {:?}", out[0].notes);
        assert!(out[0].notes[0].text.contains("i = 0"), "{:?}", out[0].notes);
    }
}

/// #806: dış döngünün kopyalarında başka sayıda aşılan iç sınırın notu,
/// kaç kopyada aşıldığını ve gösterilen sayının hangi kopyanın olduğunu
/// söyler. 4100 - i > 4096: i = 0..3, dört kopya.
#[test]
fn issue_806_the_note_counts_the_copies_and_names_the_one_that_is_shown() {
    let notes = |src: &str| {
        let parsed = parse(FileId(0), src);
        let mut found = volt_hir::annotate_generate(&parsed.ast, parsed.diagnostics);
        found.retain(|d| d.message.contains("the limit is 4096"));
        assert_eq!(found.len(), 1, "{found:#?}");
        let notes: Vec<String> = found[0].notes.iter().map(|n| n.text.clone()).collect();
        (found[0].message.clone(), notes)
    };
    let (message, note) =
        notes("module M {\n    for i in 0..5 {\n        for j in i..4100 { }\n    }\n}");
    assert_eq!(
        message,
        "'for j' unrolls 4100 iterations, the limit is 4096"
    );
    assert_eq!(
        note,
        [
            "reported once; occurs in 4 unrolled 'for' iterations (i = 0..3); the values differ, \
             the message shows those of i = 0"
        ]
    );
    // Her kopyada aynı sayı: ek yok.
    let (_, note) =
        notes("module M {\n    for i in 0..5 {\n        for j in 0..5000 { }\n    }\n}");
    assert_eq!(
        note,
        ["reported once; occurs in 5 unrolled 'for' iterations (i = 0..4)"]
    );
    // Generic örneklemeler: döngü yok, ilk örneğin sayısı.
    let (message, note) = notes(
        "module G<const N : u32> {\n    for j in 0..N { }\n}\n\
         module M {\n    let a = G<5000> { }\n    let b = G<6000> { }\n}",
    );
    assert_eq!(
        message,
        "'for j' unrolls 5000 iterations, the limit is 4096"
    );
    assert_eq!(
        note,
        [
            "reported once; occurs in 2 generic instantiations; the values differ, the message \
             shows those of the earliest copy"
        ]
    );
}
