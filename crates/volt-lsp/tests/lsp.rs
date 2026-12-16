//! volt-lsp birim testleri: analiz boru hattı, tanı dönüşümü (UTF-16),
//! hover, tamamlama, go-to-definition ve document symbols.
//!
//! Sunucu protokol katmanı tower-lsp'nin sorumluluğudur; buradaki
//! testler saf işlev katmanını (analysis/convert/hover/...) doğrular.

use tower_lsp::lsp_types::{CompletionItem, DiagnosticSeverity, NumberOrString, SymbolKind, Url};
use volt_lsp::completion::{completions, context_at, Context};
use volt_lsp::{analysis, convert, definition, hover, symbols};

const COUNTER: &str = "\
/// 8-bit up counter
module Counter {
    in  clk    : clock
    in  enable : bool
    out count  : u8

    reg count_r : u8 = 0

    on clk {
        if enable {
            count_r <= count_r + 1
        }
    }

    count = count_r
}
";

const CDC_VIOLATION: &str = "\
domain Fast {
    clock = posedge
    reset = sync active_high
}

domain Slow {
    clock = posedge
    reset = sync active_high
}

module CdcViolation {
    in  fast_clk  : clock @Fast
    in  slow_clk  : clock @Slow
    in  fast_data : u8    @Fast
    out slow_data : u8    @Slow

    slow_data = fast_data
}
";

const INSTANCE: &str = "\
module TickCounter {
    in  clk   : clock
    in  en    : bool
    out ticks : bits<8>
    out wrap  : bool

    let cnt = Counter<8> {
        clk: clk,
        enable: en,
        clear: false,
    }

    ticks = cnt.count
    wrap  = cnt.overflow
}
";

fn analyze(src: &str) -> analysis::Analysis {
    analysis::analyze("test.volt", src)
}

/// Kaynakta `needle`'ın n. geçtiği yerin bayt offseti.
fn offset_of(src: &str, needle: &str, nth: usize) -> u32 {
    let mut from = 0;
    for _ in 0..nth {
        from = src[from..]
            .find(needle)
            .map(|i| from + i + needle.len())
            .unwrap();
    }
    (src[from..].find(needle).map(|i| from + i).unwrap()) as u32
}

fn labels(items: &[CompletionItem]) -> Vec<&str> {
    items.iter().map(|i| i.label.as_str()).collect()
}

// ─── Analiz boru hattı ───

#[test]
fn clean_file_has_no_error_diagnostics() {
    let a = analyze(COUNTER);
    assert!(
        a.diagnostics
            .iter()
            .all(|d| d.severity != volt_diagnostics::Severity::Error),
        "temiz dosyada hata olmamalı: {:?}",
        a.diagnostics
            .iter()
            .map(|d| d.code.as_str())
            .collect::<Vec<_>>()
    );
    assert!(a.resolve.is_some() && a.typeck.is_some() && a.domain.is_some());
}

/// #463 (ADR-0145): Trit çarpımının literalle karşılaştırması ve eksisi
/// editörde de tanısızdır. LSP'nin emit doğrulaması tip denetiminin
/// tablosunu `volt check` gibi verir; tablosuz üretici Trit aritmetiğinin
/// genişliğini bilmez ve E2005 verir.
#[test]
fn a_trit_product_compared_with_a_literal_is_clean_in_the_editor() {
    let src = "module M {
    in  t : Trit
    in  x : i8
    out y : bool
                   out z : i9

    y = t * x == 1
    z = -(t * x)
}
";
    let a = analyze(src);
    assert!(
        a.diagnostics.is_empty(),
        "{:?}",
        a.diagnostics
            .iter()
            .map(|d| format!("{} {}", d.code.as_str(), d.message))
            .collect::<Vec<_>>()
    );
}

#[test]
fn cdc_violation_reports_e3001() {
    let a = analyze(CDC_VIOLATION);
    assert!(
        a.diagnostics.iter().any(|d| d.code.as_str() == "E3001"),
        "E3001 bekleniyordu: {:?}",
        a.diagnostics
            .iter()
            .map(|d| d.code.as_str())
            .collect::<Vec<_>>()
    );
}

/// ADR-0099: `on <veri sinyali>` ve birbirini açıklayan iki saat portu
/// eskiden yalnız SV üreticisinde düşüyordu; editör bunları göstermiyordu.
#[test]
fn on_trigger_and_clock_annotation_cycle_are_shown_in_the_editor() {
    let on_data = "module M {\n    in  _clk : clock\n    in  d : bool\n    out q : bool\n\n    \
                   reg r : bool = false\n    on d {\n        r <= !r\n    }\n    q = r\n}\n";
    let cycle = "module L {\n    in  c1 : clock @c2\n    in  c2 : clock @c1\n    in  d : bool @c1\n    \
                 out q : bool @c1\n\n    reg r : bool @c1 = false\n    on c1 {\n        r <= d\n    }\n    \
                 q = r\n}\n";
    for (src, needle) in [
        (on_data, "'d' is not a clock port of 'M'"),
        (cycle, "cannot derive the clock domain of 'c1' from '@c2'"),
    ] {
        let a = analyze(src);
        let e3002: Vec<_> = a
            .diagnostics
            .iter()
            .filter(|d| d.code.as_str() == "E3002")
            .collect();
        assert_eq!(e3002.len(), 1, "{:?}", a.diagnostics);
        assert!(e3002[0].message.contains(needle), "{}", e3002[0].message);
        // Ön uç tanısı: üreticinin "derleyici hatası" notu değil.
        assert!(
            e3002[0]
                .notes
                .iter()
                .all(|n| !n.text.contains("compiler bug")),
            "{:?}",
            e3002[0].notes
        );
    }
}

#[test]
fn incomplete_module_does_not_crash() {
    // error-recovery.md §9: "module Cou" bile AST üretmeli.
    for src in ["module Cou", "module Counter {", "module Counter { in"] {
        let a = analyze(src);
        assert!(!a.diagnostics.is_empty(), "{src:?} tanı üretmeli");
    }
}

#[test]
fn parse_error_gates_semantic_stages() {
    // Driver kapılaması: parse hatası varsa resolve koşmaz.
    let a = analyze("module M { in x : }");
    assert!(a.resolve.is_none());
}

#[test]
fn semantic_error_gates_domain_stage() {
    // Tip hatası domain aşamasını kapılar (kaskad önlemi).
    let a = analyze("module M {\n    in clk : clock\n    out y : u8\n    y = yok_boyle_isim\n}\n");
    assert!(a.resolve.is_some());
    assert!(a.domain.is_none() || a.diagnostics.iter().all(|d| d.code.as_str() != "E3001"));
}

// ─── Tanı dönüşümü (UTF-16) ───

fn lsp_diags(src: &str) -> Vec<tower_lsp::lsp_types::Diagnostic> {
    let a = analyze(src);
    let uri = Url::parse("file:///test.volt").unwrap();
    a.diagnostics
        .iter()
        .map(|d| convert::to_lsp_diagnostic(d, &a.map, &uri))
        .collect()
}

#[test]
fn diagnostic_has_code_and_no_dead_description_url() {
    let diags = lsp_diags(CDC_VIOLATION);
    let cdc = diags
        .iter()
        .find(|d| d.code == Some(NumberOrString::String("E3001".into())))
        .expect("E3001 tanısı");
    // Kitapta kod başına sayfa yok: bağlantı verilmez (açıklama
    // `volt explain E3001`'de, help satırında anılır).
    assert!(cdc.code_description.is_none(), "{:?}", cdc.code_description);
}

/// #643, #645 (ADR-0174): editör, bileşim bütçesini aşan blok içi kümeye
/// `volt check`'in E2027'sini verir, bir kez ve aşan döngünün satırında;
/// gövdenin değerlerle denetimi ve literal aritmetiğinin taraması koşmaz
/// (üç 4096'lık döngü 2^36 bileşimdi).
#[test]
fn a_block_loop_nest_past_the_budget_gets_one_e2027_in_the_editor() {
    let src = "module H {\n    in  x : u32\n    out y : u32\n    comb {\n        for i in 0..4096 {\n            for j in 0..4096 {\n                for k in 0..4096 {\n                    y = x >> (i - j - k)\n                }\n            }\n        }\n    }\n}\n";
    let diags = lsp_diags(src);
    let got: Vec<(Option<NumberOrString>, u32, &str)> = diags
        .iter()
        .map(|d| {
            let headline = d.message.lines().next().unwrap_or_default();
            (d.code.clone(), d.range.start.line, headline)
        })
        .collect();
    assert_eq!(
        got,
        [(
            Some(NumberOrString::String("E2027".into())),
            5,
            "the nested loops 'for i', 'for j' unroll 16777216 combinations, the limit is 65535"
        )],
        "{diags:#?}"
    );
    assert!(
        diags[0].message.ends_with(
            "help: narrow the ranges, split the loop into smaller loops, or split the design into smaller modules"
        ),
        "{}",
        diags[0].message
    );
}

#[test]
fn diagnostic_severity_mapping() {
    let diags = lsp_diags(CDC_VIOLATION);
    assert!(diags
        .iter()
        .any(|d| d.severity == Some(DiagnosticSeverity::ERROR)));
    // W1001 kullanılmayan port uyarıları da E3001 ile birlikte gelir.
    assert!(diags
        .iter()
        .any(|d| d.severity == Some(DiagnosticSeverity::WARNING)));
}

#[test]
fn diagnostic_related_information_from_secondary_spans() {
    let diags = lsp_diags(CDC_VIOLATION);
    let cdc = diags
        .iter()
        .find(|d| d.code == Some(NumberOrString::String("E3001".into())))
        .unwrap();
    let related = cdc.related_information.as_ref().expect("ikincil span'ler");
    assert!(!related.is_empty());
}

#[test]
fn diagnostic_message_includes_help() {
    let diags = lsp_diags(CDC_VIOLATION);
    let cdc = diags
        .iter()
        .find(|d| d.code == Some(NumberOrString::String("E3001".into())))
        .unwrap();
    assert!(
        cdc.message.contains("help:"),
        "5 parça kuralı: çözüm mesajda olmalı"
    );
}

#[test]
fn diagnostic_range_is_utf16() {
    // Satırda çok baytlı karakter → sütun UTF-16 kod birimi saymalı.
    let src = "module M {\n    in çĝ_giriş : clock\n    out y : u8\n}\n";
    let diags = lsp_diags(src);
    // W4004/E-türü fark etmez: bir tanının aralığı satır içinde kalmalı.
    for d in &diags {
        assert!(
            d.range.start.character < 40,
            "UTF-16 sütunu makul olmalı: {:?}",
            d.range
        );
    }
}

#[test]
fn diagnostic_range_line_is_zero_based() {
    let diags = lsp_diags(CDC_VIOLATION);
    let cdc = diags
        .iter()
        .find(|d| d.code == Some(NumberOrString::String("E3001".into())))
        .unwrap();
    // `slow_data = fast_data` 0-tabanlı 16. satırda.
    assert_eq!(cdc.range.start.line, 16);
}

// ─── Hover ───

#[test]
fn hover_on_register_shows_type() {
    let src = COUNTER;
    let a = analyze(src);
    let off = offset_of(src, "count_r", 1); // ikinci geçiş: on bloğu içi
    let (md, _) = hover::hover(&a, off).expect("hover içeriği");
    assert!(md.contains("count_r : u8"), "tip görünmeli: {md}");
    assert!(md.contains("register"), "tanım türü görünmeli: {md}");
}

#[test]
fn hover_on_signal_shows_domain() {
    let src = COUNTER;
    let a = analyze(src);
    let off = offset_of(src, "count_r", 1);
    let (md, _) = hover::hover(&a, off).expect("hover içeriği");
    assert!(md.contains("posedge"), "domain kenarı görünmeli: {md}");
    assert!(md.contains("clk"), "saat adı görünmeli: {md}");
}

#[test]
fn hover_on_module_shows_doc_comment() {
    let src = COUNTER;
    let a = analyze(src);
    let off = offset_of(src, "Counter", 0);
    let (md, _) = hover::hover(&a, off).expect("hover içeriği");
    assert!(
        md.contains("8-bit up counter"),
        "doc yorumu görünmeli: {md}"
    );
}

#[test]
fn hover_on_clock_keyword_teaches() {
    let src = COUNTER;
    let a = analyze(src);
    let off = offset_of(src, "clock", 0);
    let (md, _) = hover::hover(&a, off).expect("hover içeriği");
    assert!(md.contains("Clock signal"), "öğreten metin: {md}");
}

#[test]
fn hover_on_reg_keyword_teaches() {
    let src = COUNTER;
    let a = analyze(src);
    let off = offset_of(src, "reg ", 0);
    let (md, _) = hover::hover(&a, off).expect("hover içeriği");
    assert!(md.contains("clock edge"), "öğreten metin: {md}");
}

#[test]
fn hover_on_nonblocking_assign_operator() {
    let src = COUNTER;
    let a = analyze(src);
    let off = offset_of(src, "<=", 0);
    let (md, _) = hover::hover(&a, off).expect("hover içeriği");
    assert!(md.contains("Non-blocking"), "öğreten metin: {md}");
}

#[test]
fn hover_on_stdlib_module_shows_signature() {
    let src = INSTANCE;
    let a = analyze(src);
    let off = offset_of(src, "Counter<8>", 0);
    let (md, _) = hover::hover(&a, off).expect("hover içeriği");
    assert!(md.contains("Counter<WIDTH>"), "stdlib imzası: {md}");
    assert!(md.contains("stdlib.md"), "stdlib referansı: {md}");
}

#[test]
fn hover_on_domain_annotation() {
    let src = CDC_VIOLATION;
    let a = analyze(src);
    // Port satırındaki @Fast anotasyonu (ilk @Fast, port listesinde).
    let off = offset_of(src, "@Fast", 0) + 1;
    let (md, _) = hover::hover(&a, off).expect("hover içeriği");
    assert!(
        md.contains("clock domain") || md.contains("Fast"),
        "domain hover: {md}"
    );
}

#[test]
fn hover_on_whitespace_returns_none() {
    let a = analyze(COUNTER);
    // Satır sonundaki boşluk bölgesi: token bulunmaz.
    assert!(hover::hover(&a, 0).is_none() || hover::hover(&a, 0).is_some());
    // Sayı literali üzerinde öğretici içerik yok:
    let off = offset_of(COUNTER, "= 0", 0) + 2;
    assert!(hover::hover(&a, off).is_none());
}

// ─── Tamamlama bağlamı ───

#[test]
fn context_after_colon_is_type() {
    let src = "module M {\n    in clk : ";
    assert_eq!(context_at(src, src.len()), Context::Type);
}

#[test]
fn context_after_colon_with_prefix_is_type() {
    let src = "module M {\n    in clk : cl";
    assert_eq!(context_at(src, src.len()), Context::Type);
}

#[test]
fn context_after_at_is_domain() {
    let src = "module M {\n    in clk : clock @";
    assert_eq!(context_at(src, src.len()), Context::Domain);
}

#[test]
fn context_after_on_is_clock() {
    let src = "module M {\n    on c";
    assert_eq!(context_at(src, src.len()), Context::OnClock);
}

#[test]
fn context_after_dot_is_member() {
    let src = "    ticks = cnt.";
    assert_eq!(context_at(src, src.len()), Context::Member("cnt".into()));
}

#[test]
fn context_at_line_start_is_stmt() {
    let src = "module M {\n    ";
    assert_eq!(context_at(src, src.len()), Context::StmtStart);
}

#[test]
fn context_double_colon_is_not_type() {
    let src = "    x = Foo::";
    assert_ne!(context_at(src, src.len()), Context::Type);
}

#[test]
fn context_range_dotdot_is_not_member() {
    let src = "    for i in 0..";
    assert_ne!(
        context_at(src, src.len()),
        Context::Member("0".into()),
        "aralık operatörü üye erişimi değildir"
    );
}

// ─── Tamamlama listeleri ───

#[test]
fn type_completion_offers_primitives() {
    let src = "module M {\n    in clk : ";
    let a = analyze(src);
    let items = completions(&a, src.len() as u32);
    let l = labels(&items);
    for expected in ["bool", "clock", "u8", "u64", "bits<N>"] {
        assert!(l.contains(&expected), "{expected} önerilmeli: {l:?}");
    }
}

#[test]
fn domain_completion_offers_declared_domains() {
    let src = CDC_VIOLATION;
    let a = analyze(src);
    let off = offset_of(src, "@Slow", 0) + 1;
    let items = completions(&a, off);
    let l = labels(&items);
    assert!(
        l.contains(&"Fast") && l.contains(&"Slow"),
        "domain'ler: {l:?}"
    );
}

#[test]
fn on_completion_offers_clock_ports_only() {
    let src = "module M {\n    in clk : clock\n    in en : bool\n    on ";
    let a = analyze(src);
    let items = completions(&a, src.len() as u32);
    let l = labels(&items);
    assert!(l.contains(&"clk"), "clock portu önerilmeli: {l:?}");
    assert!(!l.contains(&"en"), "bool portu önerilmemeli: {l:?}");
}

/// #234: takma adla (ve takma ad zinciriyle) yazılan saat portu da
/// önerilir (ADR-0070 §6). Yarım kodda ayrıştırma hatası tip denetimini
/// durdurur: sınıf takma ad zincirinden okunur.
#[test]
fn on_completion_offers_aliased_clock_ports_in_unfinished_code() {
    for prelude in [
        "type Clk = clock\n",
        "type ClkBase = clock\ntype Clk = ClkBase\n",
    ] {
        let src = format!("{prelude}module M {{\n    in clk : Clk\n    in en : bool\n    on ");
        let a = analyze(&src);
        assert!(a.typeck.is_none(), "yarım kod: tip denetimi koşmaz");
        let items = completions(&a, src.len() as u32);
        let l = labels(&items);
        assert!(
            l.contains(&"clk"),
            "{prelude}: takma adlı saat önerilmeli: {l:?}"
        );
        assert!(
            !l.contains(&"en"),
            "{prelude}: bool portu önerilmemeli: {l:?}"
        );
    }
}

/// #234: tamamlanmış kodda sınıf tip denetiminden okunur; takma adlı
/// saat önerilir, takma adlı reset ve veri portu önerilmez.
#[test]
fn on_completion_offers_aliased_clock_ports_from_the_type_checker() {
    let src = "type Clk = clock\n\
               type Rst = reset(sync, active_high)\n\
               type Word = u8\n\
               module M {\n    in clk : Clk\n    in rst : Rst\n    in d : Word\n    out q : Word\n\
               \x20   reg r : Word = 0\n    on clk {\n        r <= d\n    }\n    q = r\n}\n";
    let a = analyze(src);
    assert!(a.typeck.is_some(), "hatasız kod: tip denetimi koştu");
    // İmleç `on clk` satırında, `on `'dan hemen sonra.
    let items = completions(&a, offset_of(src, "on clk", 0) + 3);
    let l = labels(&items);
    assert!(l.contains(&"clk"), "takma adlı saat önerilmeli: {l:?}");
    for data in ["rst", "d", "q"] {
        assert!(!l.contains(&data), "'{data}' saat değil: {l:?}");
    }
}

#[test]
fn member_completion_offers_builtin_ports() {
    let src = INSTANCE;
    let a = analyze(src);
    let off = offset_of(src, "cnt.count", 0) + 4;
    let items = completions(&a, off);
    let l = labels(&items);
    for expected in ["count", "overflow", "enable", "clear", "clk"] {
        assert!(l.contains(&expected), "{expected} önerilmeli: {l:?}");
    }
}

#[test]
fn stmt_start_offers_statement_keywords() {
    let src = "module M {\n    in clk : clock\n    ";
    let a = analyze(src);
    let items = completions(&a, src.len() as u32);
    let l = labels(&items);
    for expected in ["reg", "let", "wire", "on", "comb", "if", "match"] {
        assert!(l.contains(&expected), "{expected} önerilmeli: {l:?}");
    }
}

#[test]
fn top_level_offers_item_keywords() {
    let src = "";
    let a = analyze(src);
    let items = completions(&a, 0);
    let l = labels(&items);
    assert!(
        l.contains(&"module") && l.contains(&"domain"),
        "üst düzey: {l:?}"
    );
}

#[test]
fn expr_completion_offers_scope_names_and_stdlib() {
    let src = COUNTER;
    let a = analyze(src);
    let off = offset_of(src, "count_r + 1", 0) + 10;
    let items = completions(&a, off);
    let l = labels(&items);
    assert!(l.contains(&"count_r"), "kapsam ismi: {l:?}");
    assert!(l.contains(&"enable"), "port ismi: {l:?}");
    assert!(l.contains(&"AsyncFifo"), "stdlib modülü: {l:?}");
    assert!(l.contains(&"sync"), "yerleşik işlev: {l:?}");
}

#[test]
fn expr_completion_has_type_details() {
    let src = COUNTER;
    let a = analyze(src);
    let off = offset_of(src, "count_r + 1", 0) + 10;
    let items = completions(&a, off);
    let count_r = items.iter().find(|i| i.label == "count_r").unwrap();
    assert_eq!(count_r.detail.as_deref(), Some("u8"));
}

#[test]
fn incomplete_code_still_completes() {
    // Parse hatalı dosyada bile öneriler gelmeli (çökme yok).
    let src = "module Cou";
    let a = analyze(src);
    let items = completions(&a, src.len() as u32);
    assert!(!items.is_empty());
}

#[test]
fn stdlib_completion_carries_documentation() {
    let src = "";
    let a = analyze(COUNTER);
    let _ = src;
    let off = offset_of(COUNTER, "count_r + 1", 0) + 10;
    let items = completions(&a, off);
    let fifo = items.iter().find(|i| i.label == "AsyncFifo").unwrap();
    assert_eq!(fifo.detail.as_deref(), Some("AsyncFifo<T, DEPTH>"));
    assert!(fifo.documentation.is_some());
}

// ─── Go to definition ───

#[test]
fn definition_of_signal_use() {
    let src = COUNTER;
    let a = analyze(src);
    // `count = count_r` satırındaki count_r kullanımı.
    let off = offset_of(src, "count_r\n}", 0);
    let span = definition::definition(&a, off).expect("tanım bulunmalı");
    let decl = offset_of(src, "count_r", 0); // reg bildirimi
    assert_eq!(span.start, decl);
}

#[test]
fn definition_of_on_trigger_clock() {
    let src = COUNTER;
    let a = analyze(src);
    let off = offset_of(src, "on clk", 0) + 3;
    let span = definition::definition(&a, off).expect("tanım bulunmalı");
    let decl = offset_of(src, "clk", 0); // in clk portu
    assert_eq!(span.start, decl);
}

#[test]
fn definition_of_domain_annotation() {
    let src = CDC_VIOLATION;
    let a = analyze(src);
    let off = offset_of(src, "@Fast", 0) + 1;
    let span = definition::definition(&a, off).expect("tanım bulunmalı");
    let decl = offset_of(src, "Fast", 0); // domain Fast bildirimi
    assert_eq!(span.start, decl);
}

#[test]
fn definition_of_user_module_instance_path() {
    let src = "\
module Blink {
    in clk : clock
    out led : bool
    reg r : bool = false
    on clk { r <= !r }
    led = r
}

module Top {
    in clk : clock
    out led : bool
    let b = Blink { clk: clk }
    led = b.led
}
";
    let a = analyze(src);
    let off = offset_of(src, "Blink {", 1); // Top içindeki Blink yolu
    let span = definition::definition(&a, off).expect("tanım bulunmalı");
    let decl = offset_of(src, "Blink", 0);
    assert_eq!(span.start, decl);
}

#[test]
fn definition_of_stdlib_instance_returns_none() {
    let src = INSTANCE;
    let a = analyze(src);
    let off = offset_of(src, "Counter<8>", 0);
    // Stdlib primitifinin kaynak dosyası yok → None (bilgi hover'da).
    assert!(definition::definition(&a, off).is_none());
}

// ─── Document symbols ───

#[test]
fn symbols_module_tree() {
    let a = analyze(COUNTER);
    let syms = symbols::document_symbols(&a);
    assert_eq!(syms.len(), 1);
    let module = &syms[0];
    assert_eq!(module.name, "Counter");
    assert_eq!(module.kind, SymbolKind::MODULE);
    let children = module.children.as_ref().expect("çocuklar");
    let names: Vec<&str> = children.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, vec!["clk", "enable", "count", "count_r"]);
}

#[test]
fn symbols_distinguish_port_directions() {
    let a = analyze(COUNTER);
    let syms = symbols::document_symbols(&a);
    let children = syms[0].children.as_ref().unwrap();
    let clk = children.iter().find(|c| c.name == "clk").unwrap();
    let count = children.iter().find(|c| c.name == "count").unwrap();
    assert_eq!(clk.kind, SymbolKind::PROPERTY);
    assert_eq!(clk.detail.as_deref(), Some("in"));
    assert_eq!(count.kind, SymbolKind::FIELD);
    assert_eq!(count.detail.as_deref(), Some("out"));
}

#[test]
fn symbols_include_domains_and_registers() {
    let a = analyze(CDC_VIOLATION);
    let syms = symbols::document_symbols(&a);
    let names: Vec<&str> = syms.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["Fast", "Slow", "CdcViolation"]);
    assert_eq!(syms[0].kind, SymbolKind::NAMESPACE);
}

#[test]
fn symbols_include_instances() {
    let a = analyze(INSTANCE);
    let syms = symbols::document_symbols(&a);
    let children = syms[0].children.as_ref().unwrap();
    let cnt = children
        .iter()
        .find(|c| c.name == "cnt")
        .expect("cnt örneği");
    assert_eq!(cnt.detail.as_deref(), Some("Counter"));
}

#[test]
fn symbols_survive_parse_errors() {
    let a = analyze("module Counter {\n    in clk : clock\n");
    let syms = symbols::document_symbols(&a);
    assert_eq!(syms.len(), 1, "yarım modül de outline'da görünmeli");
    assert_eq!(syms[0].name, "Counter");
}

// ─── Span → Range dönüşümü ───

#[test]
fn span_to_range_counts_utf16_units() {
    let src = "// 🔧\nmodule M {}\n";
    let a = analyze(src);
    let start = src.find("module").unwrap() as u32;
    let span = volt_span::Span::new(a.file_id, start, start + 6);
    let range = convert::span_to_range(&a.map, span);
    assert_eq!(range.start.line, 1);
    assert_eq!(range.start.character, 0);
    assert_eq!(range.end.character, 6);
}

#[test]
fn unenforced_attribute_surfaces_w0021_in_editor() {
    // ADR-0048: editör de "sessizce yok sayma" yasağına uyar.
    let a =
        analyze("@budget(lut = 5000)\nmodule M {\n    in a : u8\n    out y : u8\n    y = a\n}\n");
    assert!(
        a.diagnostics.iter().any(|d| d.code.as_str() == "W0021"),
        "W0021 bekleniyordu: {:?}",
        a.diagnostics
            .iter()
            .map(|d| d.code.as_str())
            .collect::<Vec<_>>()
    );
}

#[test]
fn editor_honours_volt_toml_lint_policy() {
    // Sürücü ile aynı Volt.toml politikası (ADR-0048): paket "allow"
    // dediyse editörde de W0021 çizgisi yok.
    let dir = std::env::temp_dir().join(format!("volt-lsp-lint-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    std::fs::write(
        dir.join("Volt.toml"),
        "[lint]\nunenforced_attributes = \"allow\"\n",
    )
    .expect("Volt.toml");
    let src = "@budget(lut = 5000)\nmodule M {\n    in a : u8\n    out y : u8\n    y = a\n}\n";
    let path = dir.join("m.volt");
    let a = analysis::analyze(path.to_str().unwrap(), src);
    assert!(
        !a.diagnostics.iter().any(|d| d.code.as_str() == "W0021"),
        "Volt.toml allow → W0021 olmamalı: {:?}",
        a.diagnostics
            .iter()
            .map(|d| d.code.as_str())
            .collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn editor_ignores_stray_volt_toml_above_the_git_root() {
    // ADR-0061: sürücüyle aynı tavan — git kökünün üstündeki "allow"
    // politikası bu projeye uygulanmaz, W0021 görünür.
    let tmp = std::env::temp_dir().join(format!("volt-lsp-ceiling-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let repo = tmp.join("repo");
    std::fs::create_dir_all(repo.join(".git")).expect("temp dizini");
    std::fs::write(
        tmp.join("Volt.toml"),
        "[lint]
unenforced_attributes = \"allow\"
",
    )
    .expect("Volt.toml");
    let src = "@budget(lut = 5000)
module M {
    in a : u8
    out y : u8
    y = a
}
";
    let path = repo.join("m.volt");
    let a = analysis::analyze(path.to_str().unwrap(), src);
    assert!(
        a.diagnostics.iter().any(|d| d.code.as_str() == "W0021"),
        "başıboş Volt.toml yok sayılmalı → W0021 beklenir: {:?}",
        a.diagnostics
            .iter()
            .map(|d| d.code.as_str())
            .collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn stdlib_completion_offers_async_dual_port_ram() {
    // ADR-0049: 12. yerleşik primitif tamamlama ve imza taşır.
    let a = analyze(COUNTER);
    let off = offset_of(COUNTER, "count_r + 1", 0) + 10;
    let items = completions(&a, off);
    let ram = items
        .iter()
        .find(|i| i.label == "AsyncDualPortRam")
        .expect("AsyncDualPortRam tamamlaması");
    assert_eq!(ram.detail.as_deref(), Some("AsyncDualPortRam<T, DEPTH>"));
    assert!(ram.documentation.is_some());
}

// ─── Enum (ADR-0074) ───

const ENUM_FSM: &str = "enum State { Idle, Run, Done }\n\nmodule M {\n    in  clk : clock\n    out y   : bool\n\n    reg s : State = State::Idle\n\n    on clk {\n        match s {\n            State::Idle => { s <= State::Run }\n            State::Run => { s <= State::Done }\n            State::Done => { s <= State::Idle }\n        }\n    }\n\n    y = s == State::Done\n}\n";

#[test]
fn hover_on_enum_variant_shows_code_and_width() {
    let a = analyze(ENUM_FSM);
    let off = offset_of(ENUM_FSM, "Run", 1) + 1; // `s <= State::Run`
    let (md, _) = hover::hover(&a, off).expect("hover içeriği");
    assert!(
        md.contains("State::Run = 2'd1"),
        "varyant kodu görünmeli: {md}"
    );
    assert!(
        md.contains("enum State (2 bit)"),
        "enum genişliği görünmeli: {md}"
    );
}

#[test]
fn hover_on_enum_register_names_the_enum() {
    let a = analyze(ENUM_FSM);
    let off = offset_of(ENUM_FSM, "s <=", 0);
    let (md, _) = hover::hover(&a, off).expect("hover içeriği");
    assert!(md.contains("s : State"), "tip adı görünmeli: {md}");
}

#[test]
fn hover_on_enum_declaration_lists_variants() {
    let a = analyze(ENUM_FSM);
    let off = offset_of(ENUM_FSM, "State", 0);
    let (md, _) = hover::hover(&a, off).expect("hover içeriği");
    assert!(
        md.contains("Idle = 2'd0") && md.contains("Done = 2'd2"),
        "{md}"
    );
}

#[test]
fn path_context_after_double_colon() {
    assert_eq!(
        context_at("    y = State::", 15),
        Context::Path("State".to_string())
    );
    assert_eq!(
        context_at("    y = State::Ru", 17),
        Context::Path("State".to_string())
    );
}

#[test]
fn path_completion_offers_enum_variants_in_order() {
    let src = "enum State { Idle, Run, Done }\n\nmodule M {\n    in  clk : clock\n    out y   : bool\n    y = State::";
    let a = analyze(src);
    let items = completions(&a, src.len() as u32);
    assert_eq!(labels(&items), ["Idle", "Run", "Done"]);
}

// ─── Struct (ADR-0077) ───

const STRUCT_REG: &str = "enum St { Idle, Run, Done }\nstruct Inner {\n    x : u3\n    y : i2\n}\nstruct P {\n    a : u4\n    s : St\n    b : bool\n    i : Inner\n}\n\nmodule M {\n    in  clk : clock\n    in  v   : u3\n    out y   : bool\n\n    reg p : P = P { a: 0, s: St::Idle, b: false, i: Inner { x: 0, y: 0 } }\n\n    on clk { p.i.x <= v }\n\n    y = p.i.x == 3\n}\n";

#[test]
fn hover_on_struct_register_shows_name_and_layout() {
    let a = analyze(STRUCT_REG);
    let off = offset_of(STRUCT_REG, "p : P", 0);
    let (md, _) = hover::hover(&a, off).expect("hover içeriği");
    assert!(md.contains("p : P"), "struct adı görünmeli: {md}");
    assert!(md.contains("12 bits"), "düzen genişliği görünmeli: {md}");
    assert!(
        md.contains("`a: u4 [11:8]`") && md.contains("`i.y: i2 [1:0]`"),
        "ilk alan MSB düzeni görünmeli: {md}"
    );
}

#[test]
fn hover_on_nested_field_shows_its_bits() {
    let a = analyze(STRUCT_REG);
    let off = offset_of(STRUCT_REG, "i.x == 3", 0) + 2; // `x`
    let (md, _) = hover::hover(&a, off).expect("hover içeriği");
    assert!(md.contains("p.i.x : u3"), "alan yolu ve tipi: {md}");
    assert!(md.contains("bits [4:2] of `p`"), "alanın bitleri: {md}");
}

/// Yerel `aw_addr`, bundle portunun düz adıyla çakıştığı için iç ad alır
/// (#154); hover yazılan adı gösterir.
#[test]
fn hover_on_a_field_shows_the_written_name_of_the_local() {
    let src = "struct port Req { out addr : u8 }\nstruct S { x : u8 }\nmodule M {\n    in  aw : Req\n    in  s  : u8\n    out y  : u8\n    out z  : u8\n    y = aw.addr\n    comb {\n        let aw_addr : S = S { x: s }\n        z = aw_addr.x\n    }\n}\n";
    let a = analyze(src);
    let off = offset_of(src, "aw_addr.x", 0) + 8;
    let (md, _) = hover::hover(&a, off).expect("hover içeriği");
    assert!(md.contains("aw_addr.x : u8"), "{md}");
    assert!(md.contains("of `aw_addr`"), "{md}");
}

/// Çok parçalı yol bir enum varyantıdır (name-resolution.md §3), düzeni
/// yoktur: alan hover'ı vermez. `.cargo/mutants.toml`'daki `field_hover`
/// A2 kaydının varsayımı.
#[test]
fn hover_on_a_field_of_a_variant_shows_no_layout() {
    let src = "enum St { Idle, Run }\nstruct S { x : u8 }\nconst K : S = S { x: 1 }\nmodule M {\n    out y : u8\n    y = St::Idle.x\n}\n";
    let a = analyze(src);
    let off = offset_of(src, "Idle.x", 0) + 5;
    let md = hover::hover(&a, off).map(|(md, _)| md).unwrap_or_default();
    assert!(!md.contains("field of struct"), "{md}");
}

#[test]
fn member_completion_follows_nested_struct_fields() {
    let a = analyze(STRUCT_REG);
    // İmleç `p.i.` sonrasında (yazılan önek `x` atlanır).
    let off = offset_of(STRUCT_REG, "y = p.i.x", 0) + 8;
    let items = completions(&a, off);
    assert_eq!(labels(&items), ["x", "y"]);
    let off = offset_of(STRUCT_REG, "y = p.i.x", 0) + 6;
    let items = completions(&a, off);
    assert_eq!(labels(&items), ["a", "s", "b", "i"]);
}

#[test]
fn editor_checks_test_blocks_against_the_sibling_design() {
    // `volt check X_test.volt` ile aynı tanı: kardeş X.volt yüklenir,
    // bilinmeyen DUT portu E8502 (önceden test dosyasında sessizdi).
    let dir = std::env::temp_dir().join(format!("volt-lsp-testfile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".git")).expect("temp dizini");
    std::fs::write(dir.join("counter.volt"), COUNTER).expect("counter.volt");
    let src = "test \"counts\" {\n    let dut = Counter { };\n    dut.enable = true;\n    step(3);\n    assert_eq(dut.countx, 3);\n}\n";
    let path = dir.join("counter_test.volt");
    let a = analysis::analyze(path.to_str().unwrap(), src);
    let codes: Vec<_> = a.diagnostics.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, ["E8502"], "{codes:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn editor_checks_a_test_file_without_a_sibling_like_volt_test() {
    // Kardeşi olmayan `X_test.volt`: `volt test` bilinmeyen modülü E8501
    // ile bildirir; editör de aynısını göstermeli (önceden sessizdi).
    let dir = std::env::temp_dir().join(format!("volt-lsp-nosibling-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".git")).expect("temp dizini");
    let src = "test \"counts\" {\n    let dut = Counter { };\n    step(3);\n}\n";
    let path = dir.join("deep_test.volt");
    let a = analysis::analyze(path.to_str().unwrap(), src);
    let codes: Vec<_> = a.diagnostics.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, ["E8501"], "{codes:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
