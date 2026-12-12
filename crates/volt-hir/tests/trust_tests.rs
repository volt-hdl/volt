//! Güven seviyesi / bilgi akışı testleri — ADR-0052 (domain-inference.md
//! K11): trust_level ayrıştırma sonrası E3009, declassify + W3008, K11
//! saat boyutu takma adı, sınıflandırılmamış sinyal çıkarımı, K8
//! örnekleme, sync() etiket korunumu ve geriye uyumluluk.

use volt_hir::{analyze, AnalysisResult, DomainId};
use volt_span::SourceMap;
use volt_syntax::{parse, FileId};

fn check(src: &str) -> AnalysisResult {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.is_empty(),
        "kaynak ayrışmalı: {:?}",
        parsed.error_codes()
    );
    analyze(&parsed.ast)
}

/// Yalnız akış/alan tanıları: kullanılmayan domain (W3004), port (W1001)
/// gibi bu özellikten bağımsız uyarılar test gürültüsüdür, elenir.
fn codes(src: &str) -> Vec<&'static str> {
    check(src)
        .error_codes()
        .into_iter()
        .filter(|c| matches!(*c, "E3001" | "E3009" | "E3010" | "W3008"))
        .collect()
}

fn count(src: &str, code: &str) -> usize {
    codes(src).iter().filter(|c| **c == code).count()
}

/// E3009 tanılarının birincil satırları (1 tabanlı).
fn e3009_lines(src: &str) -> Vec<u32> {
    let result = check(src);
    let mut map = SourceMap::new();
    map.add_file("t.volt", src.to_string());
    result
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "E3009")
        .filter_map(|d| d.primary_span())
        .map(|s| map.line_col_utf8(s.span).0)
        .collect()
}

const DOMAINS: &str = "domain SecureCore { clock = posedge, reset = sync active_high, trust_level = secret }\n\
                       domain Internal   { clock = posedge, reset = sync active_high, trust_level = confidential }\n\
                       domain Debug      { clock = posedge, reset = sync active_high, trust_level = public }\n";

fn with_domains(body: &str) -> String {
    format!("{DOMAINS}\n{body}\n")
}

// ═══ Kural: yüksekten düşüğe akış yasak ═══════════════════════════

#[test]
fn secret_to_public_output_is_e3009() {
    let src = with_domains(
        "module M {\n    in  key : u8 @SecureCore\n    out dbg : u8 @Debug\n    dbg = key\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
    assert_eq!(e3009_lines(&src), vec![8]);
}

#[test]
fn secret_to_confidential_is_e3009() {
    let src = with_domains(
        "module M {\n    in  key : u8 @SecureCore\n    out cfg : u8 @Internal\n    cfg = key\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
}

#[test]
fn confidential_to_public_is_e3009() {
    let src = with_domains(
        "module M {\n    in  cfg : u8 @Internal\n    out dbg : u8 @Debug\n    dbg = cfg\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
}

#[test]
fn public_to_secret_is_free() {
    let src = with_domains(
        "module M {\n    in  ctl : bool @Debug\n    out gate : bool @SecureCore\n    gate = !ctl\n}",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

#[test]
fn same_level_is_free() {
    let src = with_domains(
        "module M {\n    in  a : u8 @SecureCore\n    out b : u8 @SecureCore\n    in  c : u8 @Debug\n    out d : u8 @Debug\n    b = a\n    d = c\n}",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

#[test]
fn constants_fit_every_level() {
    let src = with_domains(
        "module M {\n    out s : u8 @SecureCore\n    out p : u8 @Debug\n    s = 0\n    p = 255\n}",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

// ═══ K5 eşleniği: ifade en yüksek seviyeyi taşır ══════════════════

#[test]
fn mixed_expression_takes_highest_level() {
    // secret & public → secret; public hedefe akamaz.
    let src = with_domains(
        "module M {\n    in  key : u8 @SecureCore\n    in  pubv : u8 @Debug\n    out dbg : u8 @Debug\n    let mixed = key & pubv\n    dbg = mixed\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
    assert_eq!(e3009_lines(&src), vec![10]);
}

#[test]
fn mixed_expression_flows_upwards() {
    let src = with_domains(
        "module M {\n    in  key : u8 @SecureCore\n    in  pubv : u8 @Debug\n    out s : u8 @SecureCore\n    let mixed = key & pubv\n    s = mixed\n}",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

#[test]
fn slice_and_cast_keep_the_label() {
    let src = with_domains(
        "module M {\n    in  key : bits<128> @SecureCore\n    out dbg : u8 @Debug\n    dbg = key[7:0] as u8\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
}

#[test]
fn if_expression_condition_carries_the_label() {
    // `dbg = if key[0] { 1 } else { 0 }` = `dbg = key[0]`.
    let src = with_domains(
        "module M {\n    in  key : u8 @SecureCore\n    out dbg : u8 @Debug\n    dbg = if key[0] { 1 } else { 0 }\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
}

// ═══ K2/K4 eşleniği: register ve wire alanının seviyesini alır ═══

#[test]
fn register_in_secret_clock_domain_is_secret() {
    let src = with_domains(
        "module M {\n    in  clk : clock @SecureCore\n    in  d : u8 @Debug\n    out dbg : u8 @Debug\n    reg r : u8 = 0\n    on clk { r <= d }\n    dbg = r\n}",
    );
    // r, alanı (SecureCore) gereği secret; public çıkışa akamaz.
    assert_eq!(codes(&src), vec!["E3009"]);
    assert_eq!(e3009_lines(&src), vec![11]);
}

#[test]
fn write_of_secret_into_public_register_is_e3009_at_the_write() {
    let src = with_domains(
        "module M {\n    in  clk : clock @SecureCore\n    in  key : u8 @SecureCore\n    reg(Debug) dbg_r : u8 = 0\n    on clk { dbg_r <= key }\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
    assert_eq!(e3009_lines(&src), vec![9]);
}

// ═══ Sınıflandırılmamış sinyaller: yazılan en yüksek seviyeyi alır ═

#[test]
fn unclassified_register_cannot_launder_a_secret() {
    // clk anotasyonsuz: tmp sınıflandırılmamış → key yazılınca secret olur.
    let src = with_domains(
        "module M {\n    in  clk : clock\n    in  key : u8 @SecureCore\n    out dbg : u8 @Debug\n    reg tmp : u8 = 0\n    on clk { tmp <= key }\n    dbg = tmp\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
    assert_eq!(e3009_lines(&src), vec![11]);
}

#[test]
fn unclassified_register_fed_only_by_public_stays_free() {
    let src = with_domains(
        "module M {\n    in  clk : clock\n    in  key : u8 @SecureCore\n    in  ctl : u8 @Debug\n    out dbg : u8 @Debug\n    out s : u8 @SecureCore\n    reg tmp : u8 = 0\n    on clk { tmp <= ctl }\n    dbg = tmp\n    s = key\n}",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

#[test]
fn feedback_register_reaches_fixpoint() {
    // tmp <= tmp + key: geri besleme, sabit nokta tek turda secret'a çıkar.
    let src = with_domains(
        "module M {\n    in  clk : clock\n    in  key : u8 @SecureCore\n    out dbg : u8 @Debug\n    reg tmp : u8 = 0\n    on clk { tmp <= tmp + key }\n    dbg = tmp\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
}

#[test]
fn chain_of_unclassified_lets_propagates() {
    let src = with_domains(
        "module M {\n    in  key : u8 @SecureCore\n    out dbg : u8 @Debug\n    let a = key + 1\n    let b = a ^ 3\n    let c = b\n    dbg = c\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
    assert_eq!(e3009_lines(&src), vec![11]);
}

// ═══ Örtük akış: koşula bağlı yazma koşulun bilgisini taşır ═══════

#[test]
fn implicit_flow_through_if_condition_is_e3009() {
    let src = with_domains(
        "module M {\n    in  clk : clock\n    in  key : u8 @SecureCore\n    reg(Debug) dbg_r : bool = false\n    on clk {\n        if key[0] { dbg_r <= true } else { dbg_r <= false }\n    }\n}",
    );
    assert_eq!(count(&src, "E3009"), 2);
}

#[test]
fn implicit_flow_through_match_scrutinee_is_e3009() {
    let src = with_domains(
        "module M {\n    in  clk : clock\n    in  key : u2 @SecureCore\n    reg(Debug) dbg_r : bool = false\n    on clk {\n        match key {\n            0 => { dbg_r <= true }\n            _ => { dbg_r <= false }\n        }\n    }\n}",
    );
    assert_eq!(count(&src, "E3009"), 2);
}

#[test]
fn secret_index_into_public_array_is_e3009() {
    let src = with_domains(
        "module M {\n    in  clk : clock\n    in  key : u2 @SecureCore\n    in  v : bool @Debug\n    reg(Debug) tbl_r : [bool; 4] = [false; 4]\n    on clk { tbl_r[key] <= v }\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
}

// ═══ declassify — tek meşru düşürme, W3008 iz kaydı ═══════════════

#[test]
fn declassify_allows_the_flow_and_warns_w3008() {
    let src = with_domains(
        "module M {\n    in  key : u8 @SecureCore\n    out status : bool @Debug\n    status = declassify(key != 0, \"key presence only\")\n}",
    );
    assert_eq!(codes(&src), vec!["W3008"]);
}

#[test]
fn w3008_carries_reason_and_source_level() {
    let src = with_domains(
        "module M {\n    in  key : u8 @SecureCore\n    out status : bool @Debug\n    status = declassify(key != 0, \"key presence only\")\n}",
    );
    let result = check(&src);
    let w = result
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == "W3008")
        .expect("W3008");
    assert!(w.message.contains("key presence only"), "{}", w.message);
    let primary = w.primary_span().expect("birincil etiket");
    assert!(
        primary.label.contains("secret") && primary.label.contains("public"),
        "{}",
        primary.label
    );
    assert!(primary.label.contains("@SecureCore"), "{}", primary.label);
}

#[test]
fn every_declassify_is_one_w3008() {
    let src = with_domains(
        "module M {\n    in  key : u8 @SecureCore\n    out a : bool @Debug\n    out b : bool @Debug\n    out c : u8 @Debug\n    a = declassify(key != 0, \"presence\")\n    b = declassify(key[0], \"parity bit\")\n    c = declassify(key, \"whole key, test build\")\n}",
    );
    assert_eq!(count(&src, "W3008"), 3);
    assert_eq!(count(&src, "E3009"), 0);
}

#[test]
fn declassified_value_is_public_afterwards() {
    // let ile bağlanan declassify sonucu public'tir, register'dan geçse de.
    let src = with_domains(
        "module M {\n    in  clk : clock\n    in  key : u8 @SecureCore\n    out dbg : bool @Debug\n    let p = declassify(key != 0, \"presence\")\n    reg r : bool = false\n    on clk { r <= p }\n    dbg = r\n}",
    );
    assert_eq!(codes(&src), vec!["W3008"]);
}

#[test]
fn declassify_of_unclassified_value_still_warns() {
    // trust_level yok, yine de iz kaydı.
    let src =
        "module M {\n    in  a : u8\n    out b : bool\n    b = declassify(a != 0, \"why not\")\n}";
    let result = check(src);
    assert_eq!(codes(src), vec!["W3008"]);
    let w = result
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == "W3008")
        .unwrap();
    assert!(
        w.primary_span().unwrap().label.contains("unclassified"),
        "{}",
        w.primary_span().unwrap().label
    );
}

#[test]
fn declassify_only_covers_its_own_expression() {
    // declassify(a) & key → key hâlâ secret.
    let src = with_domains(
        "module M {\n    in  key : u8 @SecureCore\n    out dbg : u8 @Debug\n    dbg = declassify(key, \"partial\") & key\n}",
    );
    let c = codes(&src);
    assert!(c.contains(&"E3009") && c.contains(&"W3008"), "{c:?}");
}

// ═══ K9: sync() saati değiştirir, etiketi korur ═══════════════════

#[test]
fn sync_preserves_the_trust_label() {
    let src = "domain Fast { clock = posedge, reset = sync active_high, trust_level = secret }\n\
               domain Slow { clock = posedge, reset = sync active_high, trust_level = public }\n\
               module M {\n    in  fast_clk : clock @Fast\n    in  slow_clk : clock @Slow\n    in  flag : bool @Fast\n    out out_flag : bool @Slow\n    out_flag = sync(flag, slow_clk)\n}";
    // CDC köprüsü doğru (E3001 yok) ama gizli bit açık alana geçemez.
    assert_eq!(codes(src), vec!["E3009"]);
}

#[test]
fn sync_with_declassify_is_the_sanctioned_bridge() {
    let src = "domain Fast { clock = posedge, reset = sync active_high, trust_level = secret }\n\
               domain Slow { clock = posedge, reset = sync active_high, trust_level = public }\n\
               module M {\n    in  fast_clk : clock @Fast\n    in  slow_clk : clock @Slow\n    in  flag : bool @Fast\n    out out_flag : bool @Slow\n    out_flag = sync(declassify(flag, \"status bit\"), slow_clk)\n}";
    assert_eq!(codes(src), vec!["W3008"]);
}

// ═══ K11: trust_level'lı anotasyon saat alanı AÇMAZ ═══════════════

#[test]
fn trust_only_annotation_does_not_open_a_clock_domain() {
    // Tek saat, iki güven bölgesi: E3001 yok, sinyaller aynı saat alanında.
    let src = with_domains(
        "module M {\n    in  clk : clock @SecureCore\n    in  key : u8 @SecureCore\n    in  ctl : bool @Debug\n    out s : u8 @SecureCore\n    reg r : u8 = 0\n    on clk { if ctl { r <= key } }\n    s = r\n}",
    );
    let result = check(&src);
    assert!(codes(&src).is_empty(), "{:?}", result.error_codes());
    let clk_dom = result.domain.signal_domains.values().next().copied();
    assert!(clk_dom.is_some());
    // Bütün sinyaller tek alanda.
    let distinct: std::collections::HashSet<_> = result
        .domain
        .signal_domains
        .values()
        .filter_map(|d| match d {
            DomainId::Explicit(i) => Some(*i),
            _ => None,
        })
        .collect();
    assert_eq!(distinct.len(), 1, "{distinct:?}");
}

#[test]
fn trust_only_annotation_in_multi_clock_module_is_ambiguous_e3010() {
    let src = "domain Fast { clock = posedge, reset = sync active_high }\n\
               domain Slow { clock = posedge, reset = sync active_high }\n\
               domain Debug { clock = posedge, reset = sync active_high, trust_level = public }\n\
               module M {\n    in  fast_clk : clock @Fast\n    in  slow_clk : clock @Slow\n    in  d : u8 @Debug\n    out q : u8 @Fast\n    q = d\n}";
    assert!(codes(src).contains(&"E3010"), "{:?}", codes(src));
}

#[test]
fn trust_domain_anchored_by_a_clock_port_is_a_clock_domain() {
    // Debug bir clock portunda taşınıyor → gerçek saat alanı, E3001 korunur.
    let src = with_domains(
        "module M {\n    in  sclk : clock @SecureCore\n    in  dclk : clock @Debug\n    in  d : u8 @Debug\n    out q : u8 @SecureCore\n    q = d\n}",
    );
    assert!(codes(&src).contains(&"E3001"), "{:?}", codes(&src));
}

#[test]
fn annotation_without_trust_level_keeps_old_behaviour() {
    // Geriye uyumluluk: trust_level'sız, saatle taşınmayan anotasyon
    // eskisi gibi ayrı alandır (E3001).
    let src = "domain Other { clock = posedge, reset = sync active_high }\n\
               module M {\n    in  clk : clock\n    in  d : u8 @Other\n    out q : u8\n    reg r : u8 = 0\n    on clk { r <= d }\n    q = r\n}";
    assert!(codes(src).contains(&"E3001"), "{:?}", codes(src));
}

// ═══ K8: örnekleme ════════════════════════════════════════════════

#[test]
fn secret_into_public_input_port_of_instance_is_e3009() {
    let src = with_domains(
        "module Sink {\n    in  clk : clock\n    in  d : u8 @Debug\n    out q : u8 @Debug\n    q = d\n}\n\
         module Top {\n    in  clk : clock\n    in  key : u8 @SecureCore\n    out o : u8 @SecureCore\n    let s = Sink { clk: clk, d: key }\n    o = s.q\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
    assert_eq!(e3009_lines(&src), vec![15]);
}

#[test]
fn instance_output_carries_the_port_level() {
    let src = with_domains(
        "module Src {\n    in  clk : clock\n    in  k : u8 @SecureCore\n    out q : u8 @SecureCore\n    q = k\n}\n\
         module Top {\n    in  clk : clock\n    in  key : u8 @SecureCore\n    out dbg : u8 @Debug\n    let s = Src { clk: clk, k: key }\n    dbg = s.q\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
    assert_eq!(e3009_lines(&src), vec![16]);
}

#[test]
fn unclassified_submodule_cannot_launder_a_secret() {
    // Adder hiç trust bilmez; çıkışı girişlerinin en yükseğini taşır.
    let src = with_domains(
        "module Adder {\n    in  a : u8\n    in  b : u8\n    out sum : u8\n    sum = a + b\n}\n\
         module Top {\n    in  key : u8 @SecureCore\n    out dbg : u8 @Debug\n    let add = Adder { a: key, b: 1 }\n    dbg = add.sum\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
}

#[test]
fn unclassified_submodule_with_public_inputs_is_free() {
    let src = with_domains(
        "module Adder {\n    in  a : u8\n    in  b : u8\n    out sum : u8\n    sum = a + b\n}\n\
         module Top {\n    in  ctl : u8 @Debug\n    out dbg : u8 @Debug\n    let add = Adder { a: ctl, b: 1 }\n    dbg = add.sum\n}",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

#[test]
fn aliased_port_at_instantiation_binds_to_the_single_clock() {
    // K11 örneklemede: @Debug portu hedefte saat taşımıyor → üst modülün
    // saat alanından bağlanır, E3001 çıkmaz.
    let src = with_domains(
        "module Leaf {\n    in  clk : clock\n    in  ctl : bool @Debug\n    out q : bool @Debug\n    reg r : bool = false\n    on clk { r <= ctl }\n    q = r\n}\n\
         module Top {\n    in  clk : clock\n    in  ctl : bool @Debug\n    out q : bool @Debug\n    let l = Leaf { clk: clk, ctl: ctl }\n    q = l.q\n}",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

// ═══ K8 + K11: sınıflandırılmamış giriş portu bağlananın seviyesini alır (#210)

/// `Mid`'in `x` girişi sınıflandırılmamış: K11'e göre kendisine yazılan
/// en yüksek seviyeyi alır; örnek bağlaması da bir yazmadır. `out_ann`
/// `o`'nun anotasyonu, `bind` Top'ta `x`'e bağlanan değer.
fn mid_passthrough(out_ann: &str, bind: &str) -> String {
    with_domains(&format!(
        "module Mid {{\n    in  x : u8\n    out o : u8{out_ann}\n    o = x\n}}\n\
         module Top {{\n    in  key : u8 @SecureCore\n    in  ctl : u8 @Debug\n    in  raw : u8\n    out sec : u8 @SecureCore\n    let m = Mid {{ x: {bind} }}\n    sec = m.o\n}}"
    ))
}

#[test]
fn secret_through_unclassified_input_port_to_public_output_is_e3009() {
    // #210: tanı Mid'in içinde, `o = x` satırında (satır 8).
    let src = mid_passthrough(" @Debug", "key");
    assert_eq!(codes(&src), vec!["E3009"]);
    assert_eq!(e3009_lines(&src), vec![8]);
}

#[test]
fn public_or_unclassified_value_through_unclassified_input_port_is_free() {
    for bind in ["ctl", "raw", "0"] {
        for out_ann in [" @Debug", " @SecureCore", ""] {
            let src = mid_passthrough(out_ann, bind);
            assert!(
                codes(&src).is_empty(),
                "{bind} {out_ann:?}: {:?}",
                codes(&src)
            );
        }
    }
}

#[test]
fn secret_through_unclassified_input_port_to_secret_output_is_free() {
    for out_ann in [" @SecureCore", ""] {
        let src = mid_passthrough(out_ann, "key");
        assert!(codes(&src).is_empty(), "{out_ann:?}: {:?}", codes(&src));
    }
}

#[test]
fn confidential_through_unclassified_input_port_to_public_output_is_e3009() {
    let src = with_domains(
        "module Mid {\n    in  x : u8\n    out o : u8 @Debug\n    o = x\n}\n\
         module Top {\n    in  cfg : u8 @Internal\n    out sec : u8 @Internal\n    let m = Mid { x: cfg }\n    sec = m.o\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
    assert_eq!(e3009_lines(&src), vec![8]);
}

/// İç içe: Top → Mid.x (sınıflandırılmamış) → Sink.d; `sink` Sink'in
/// tanımı. Sabit nokta seviyeyi iki örnek boyunca taşır.
fn nested(sink: &str, bind: &str) -> String {
    with_domains(&format!(
        "{sink}\nmodule Mid {{\n    in  x : u8\n    out o : u8\n    let s = Sink {{ d: x }}\n    o = s.q\n}}\n\
         module Top {{\n    in  key : u8 @SecureCore\n    in  ctl : u8 @Debug\n    out sec : u8 @SecureCore\n    let m = Mid {{ x: {bind} }}\n    sec = m.o\n}}"
    ))
}

#[test]
fn secret_reaches_a_public_output_two_instances_down() {
    // Sink'in çıkışı public: tanı Sink'in içinde, `q = d` (satır 8).
    let sink = "module Sink {\n    in  d : u8\n    out q : u8 @Debug\n    q = d\n}";
    let src = nested(sink, "key");
    assert_eq!(codes(&src), vec!["E3009"]);
    assert_eq!(e3009_lines(&src), vec![8]);
    assert!(codes(&nested(sink, "ctl")).is_empty());
}

#[test]
fn secret_into_a_public_input_port_two_instances_down() {
    // Sink'in girişi public: tanı Mid'deki bağlamada (satır 13).
    let sink = "module Sink {\n    in  d : u8 @Debug\n    out q : u8\n    q = d\n}";
    let src = nested(sink, "key");
    assert_eq!(codes(&src), vec!["E3009"]);
    assert_eq!(e3009_lines(&src), vec![13]);
    assert!(codes(&nested(sink, "ctl")).is_empty());
}

#[test]
fn secret_through_an_unclassified_child_into_a_public_output_of_the_middle() {
    // Sink hiç trust bilmez; Mid'in public çıkışı s.q'dan beslenir.
    let src = with_domains(
        "module Sink {\n    in  d : u8\n    out q : u8\n    q = d\n}\n\
         module Mid {\n    in  x : u8\n    out o : u8 @Debug\n    let s = Sink { d: x }\n    o = s.q\n}\n\
         module Top {\n    in  key : u8 @SecureCore\n    out sec : u8 @SecureCore\n    let m = Mid { x: key }\n    sec = m.o\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
    assert_eq!(e3009_lines(&src), vec![14]);
}

#[test]
fn unclassified_register_in_the_child_cannot_launder_the_input() {
    let src = with_domains(
        "module Mid {\n    in  clk : clock\n    in  x : u8\n    out o : u8 @Debug\n    reg r : u8 = 0\n    on clk { r <= x }\n    o = r\n}\n\
         module Top {\n    in  clk : clock @SecureCore\n    in  key : u8 @SecureCore\n    out sec : u8 @SecureCore\n    let m = Mid { clk, x: key }\n    sec = m.o\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
    assert_eq!(e3009_lines(&src), vec![11]);
}

#[test]
fn generic_child_takes_the_bound_level_too() {
    let src = with_domains(
        "module Mid<const N: u8> {\n    in  x : u8\n    out o : u8 @Debug\n    o = x + N\n}\n\
         module Top {\n    in  key : u8 @SecureCore\n    out sec : u8 @SecureCore\n    let m = Mid<1> { x: key }\n    sec = m.o\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
    assert_eq!(e3009_lines(&src), vec![8]);
}

#[test]
fn one_definition_two_instances_check_the_body_once() {
    // Modül tanımı tek: `x` iki bağlamanın en yükseğini alır (K11), `o = x`
    // bir kez denetlenir.
    let src = with_domains(
        "module Mid {\n    in  x : u8\n    out o : u8 @Debug\n    o = x\n}\n\
         module Top {\n    in  key : u8 @SecureCore\n    in  ctl : u8 @Debug\n    out sec : u8 @SecureCore\n    out dbg : u8 @Debug\n    let m1 = Mid { x: key }\n    let m2 = Mid { x: ctl }\n    sec = m1.o\n    dbg = m2.o\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
    assert_eq!(e3009_lines(&src), vec![8]);
}

#[test]
fn an_unclassified_output_keeps_the_level_of_its_own_instance() {
    // K8: örneğin sınıflandırılmamış çıkışı o örneğin girişlerinin en
    // yükseğini taşır; aynı tanımın secret bağlanmış başka bir örneği
    // public örneğin çıkışını secret yapmaz.
    let src = with_domains(
        "module Mid {\n    in  x : u8\n    out o : u8\n    o = x\n}\n\
         module Top {\n    in  key : u8 @SecureCore\n    in  ctl : u8 @Debug\n    out sec : u8 @SecureCore\n    out dbg : u8 @Debug\n    let m1 = Mid { x: key }\n    let m2 = Mid { x: ctl }\n    sec = m1.o\n    dbg = m2.o\n}",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
    // Örnekler yer değiştirince public hedefe secret örnek akar.
    let swapped = src
        .replace("dbg = m2.o", "dbg = m1.o")
        .replace("sec = m1.o", "sec = m2.o");
    assert_eq!(codes(&swapped), vec!["E3009"]);
    assert_eq!(e3009_lines(&swapped), vec![18]);
}

#[test]
fn an_unclassified_output_of_a_nested_child_keeps_the_level_of_its_own_instance() {
    // Aynı kural iki örnek boyunca: Mid içindeki Sink örneği Mid'in
    // tanımına aittir, ama Top'taki m2'nin çıkışı m2'nin bağlamasıyla
    // belirlenir.
    let src = with_domains(
        "module Sink {\n    in  d : u8\n    out q : u8\n    q = d\n}\n\
         module Mid {\n    in  x : u8\n    out o : u8\n    let s = Sink { d: x }\n    o = s.q\n}\n\
         module Top {\n    in  key : u8 @SecureCore\n    in  ctl : u8 @Debug\n    out sec : u8 @SecureCore\n    out dbg : u8 @Debug\n    let m1 = Mid { x: key }\n    let m2 = Mid { x: ctl }\n    sec = m1.o\n    dbg = m2.o\n}",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

#[test]
fn an_unclassified_output_still_carries_a_secret_of_its_own_module() {
    // Çocuğun kendi sırrı (secret girişinden, sınıflandırılmamış register
    // üzerinden) örneğin çıkışına taşınır; secret girişe bir sabit
    // bağlandığından örneğin bağlamalarının en yükseği public'tir.
    let src = with_domains(
        "module Mix {\n    in  clk : clock\n    in  k : u8 @SecureCore\n    in  x : u8\n    out o : u8\n    reg r : u8 = 0\n    on clk { r <= k }\n    o = r ^ x\n}\n\
         module Top {\n    in  clk : clock @Debug\n    in  ctl : u8 @Debug\n    out dbg : u8 @Debug\n    let m = Mix { clk, k: 0, x: ctl }\n    dbg = m.o\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
}

#[test]
fn a_binding_into_a_classified_port_is_checked_at_the_fixed_point_only() {
    // `r`'nin etiketi sabit nokta turlarında yükselir: önce `cfg`'den
    // confidential, `t` secret olunca secret. Bağlamanın denetimi sabit
    // noktanın sonucuyla bir kez yapılır: tek E3009, secret.
    let src = with_domains(
        "module Sink {\n    in  d : u8 @Debug\n    out q : u8 @Debug\n    q = d\n}\n\
         module Top {\n    in  clk : clock\n    in  key : u8 @SecureCore\n    in  cfg : u8 @Internal\n    out o   : u8 @Debug\n    reg r : u8 = 0\n    reg t : u8 = 0\n    let s = Sink { d: r }\n    on clk {\n        r <= cfg ^ t\n        t <= key\n    }\n    o = s.q\n}",
    );
    let result = check(&src);
    let messages: Vec<&str> = result
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "E3009")
        .map(|d| d.message.as_str())
        .collect();
    assert_eq!(messages, vec!["secret data flows to a public port"]);
    assert_eq!(e3009_lines(&src), vec![17]);
}

#[test]
fn the_source_label_of_a_secret_of_the_child_is_at_the_instance_read() {
    // Çocuğun kendi sırrı örnek okumasıyla üst modüle gelir: E3009'un
    // kaynak etiketi okumanın yerindedir (`m.o`), çocuğun gövdesinde değil.
    let src = with_domains(
        "module Mix {\n    in  clk : clock\n    in  k : u8 @SecureCore\n    in  x : u8\n    out o : u8\n    reg r : u8 = 0\n    on clk { r <= k }\n    o = r ^ x\n}\n\
         module Top {\n    in  clk : clock @Debug\n    in  ctl : u8 @Debug\n    out dbg : u8 @Debug\n    let m = Mix { clk, k: 0, x: ctl }\n    dbg = m.o\n}",
    );
    let result = check(&src);
    let d = result
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == "E3009")
        .expect("E3009");
    let text = |s: &volt_diagnostics::LabeledSpan| &src[s.span.start as usize..s.span.end as usize];
    let source: Vec<(&str, &str)> = d
        .spans
        .iter()
        .filter(|s| s.label == "@SecureCore (secret)")
        .map(|s| (text(s), s.label.as_str()))
        .collect();
    assert_eq!(source, vec![("m.o", "@SecureCore (secret)")]);
}

// ═══ Tanı biçimi (5 parça) ════════════════════════════════════════

#[test]
fn e3009_names_both_levels_and_points_at_both_domains() {
    let src = with_domains(
        "module M {\n    in  key : u8 @SecureCore\n    out dbg : u8 @Debug\n    dbg = key\n}",
    );
    let result = check(&src);
    let d = result
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == "E3009")
        .expect("E3009");
    assert_eq!(d.message, "secret data flows to a public output");
    let primary = d.primary_span().unwrap();
    assert_eq!(primary.label, "@Debug (public)");
    let labels: Vec<&str> = d.spans.iter().map(|s| s.label.as_str()).collect();
    assert!(labels.contains(&"@SecureCore (secret)"), "{labels:?}");
    assert!(labels.contains(&"source trust level here"), "{labels:?}");
    assert!(
        labels.contains(&"destination trust level here"),
        "{labels:?}"
    );
    assert!(d.help.as_deref().unwrap_or("").contains("declassify"));
    assert!(d
        .notes
        .iter()
        .any(|n| n.text.contains("higher trust level")));
}

#[test]
fn e3009_sink_kind_names_register_and_port() {
    let reg = with_domains(
        "module M {\n    in  clk : clock\n    in  key : u8 @SecureCore\n    reg(Debug) r : u8 = 0\n    on clk { r <= key }\n}",
    );
    let msg = |src: &str| {
        check(src)
            .diagnostics
            .into_iter()
            .find(|d| d.code.as_str() == "E3009")
            .map(|d| d.message)
            .unwrap_or_default()
    };
    assert_eq!(msg(&reg), "secret data flows to a public register");
    let port = with_domains(
        "module Sink {\n    in  d : u8 @Debug\n    out q : u8 @Debug\n    q = d\n}\n\
         module Top {\n    in  key : u8 @SecureCore\n    out o : u8 @SecureCore\n    let s = Sink { d: key }\n    o = s.q\n}",
    );
    assert_eq!(msg(&port), "secret data flows to a public port");
}

// ═══ Geriye uyumluluk ═════════════════════════════════════════════

#[test]
fn modules_without_trust_level_are_untouched() {
    // Aynı yapı, trust_level yok: ne E3009 ne W3008 — hiçbir tanı.
    let src = "domain A { clock = posedge, reset = sync active_high }\n\
               module M {\n    in  clk : clock @A\n    in  key : u8\n    out dbg : u8\n    reg r : u8 = 0\n    on clk { r <= key }\n    dbg = r\n}";
    assert!(codes(src).is_empty(), "{:?}", codes(src));
}

#[test]
fn trust_result_exposes_domain_levels() {
    let src = with_domains(
        "module M {\n    in  a : u8 @SecureCore\n    out b : u8 @SecureCore\n    b = a\n}",
    );
    let result = check(&src);
    let levels: Vec<Option<volt_ast::TrustLevel>> =
        result.domain.domains.iter().map(|d| d.trust).collect();
    assert_eq!(
        levels,
        vec![
            Some(volt_ast::TrustLevel::Secret),
            Some(volt_ast::TrustLevel::Confidential),
            Some(volt_ast::TrustLevel::Public)
        ]
    );
    assert!(result.domain.domains.iter().all(|d| d.trust_span.is_some()));
}

#[test]
fn trust_level_ordering_is_public_confidential_secret() {
    use volt_ast::TrustLevel::*;
    assert!(Public < Confidential && Confidential < Secret);
    assert_eq!(volt_ast::TrustLevel::parse("secret"), Some(Secret));
    assert_eq!(volt_ast::TrustLevel::parse("top_secret"), None);
    assert_eq!(Confidential.as_str(), "confidential");
}

// ═══ Struct (ADR-0077 Karar 6): struct tek seviye taşır ═══════════

#[test]
fn struct_register_takes_the_highest_level_written_to_any_field() {
    // p.a <= key (secret), p.b <= ctl (public): p secret'tır (join) —
    // public alanı okumak bile public çıkışa sızdırır.
    let src = with_domains(
        "struct P {\n    a : u8\n    b : u8\n}\nmodule M {\n    in  clk : clock\n    in  key : u8 @SecureCore\n    in  ctl : u8 @Debug\n    out dbg : u8 @Debug\n    reg p : P = P { a: 0, b: 0 }\n    on clk {\n        p.a <= key\n        p.b <= ctl\n    }\n    dbg = p.b\n}",
    );
    assert_eq!(codes(&src), vec!["E3009"]);
}

#[test]
fn struct_register_fed_only_by_public_fields_stays_free() {
    let src = with_domains(
        "struct P {\n    a : u8\n    b : u8\n}\nmodule M {\n    in  clk : clock\n    in  ctl : u8 @Debug\n    out dbg : u8 @Debug\n    reg p : P = P { a: 0, b: 0 }\n    on clk {\n        p.a <= ctl\n        p.b <= ctl\n    }\n    dbg = p.b\n}",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

// ═══ ADR-0083 Karar 8 — muhafızın örtük akışı ═════════════════════

#[test]
fn implicit_flow_through_a_match_guard_is_e3009() {
    let stmt = with_domains(
        "module M {\n    in  clk : clock\n    in  a : u2 @Debug\n    in  key : u8 @SecureCore\n    reg(Debug) dbg_r : bool = false\n    on clk {\n        match a {\n            0 if key[0] => { dbg_r <= true }\n            _ => { dbg_r <= false }\n        }\n    }\n}",
    );
    assert_eq!(count(&stmt, "E3009"), 1);
    let expr = with_domains(
        "module M {\n    in  a : u2 @Debug\n    in  key : u8 @SecureCore\n    out dbg : bool @Debug\n    dbg = match a { 0 if key[0] => true, _ => false }\n}",
    );
    assert_eq!(codes(&expr), vec!["E3009"]);
}

#[test]
fn a_public_match_guard_is_free() {
    let src = with_domains(
        "module M {\n    in  a : u2 @Debug\n    out dbg : bool @Debug\n    dbg = match a { 0 if a[1] => true, _ => false }\n}",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

// ═══ Extern portunun seviyesi: tek saat portunun anotasyonu ═══════

/// `Vault`'un anotasyonsuz portları, tek saat portunun alanını (gizli)
/// taşır; `clock_ty` saat portunun yazılışıdır (doğrudan ya da takma ad,
/// #234: takma ad tipin kendisi gibi davranır, ADR-0070 §6).
fn vault_read_into_public(prelude: &str, clock_ty: &str) -> String {
    with_domains(&format!(
        "{prelude}extern module Vault {{\n    in  vclk : {clock_ty} @SecureCore\n    in  addr : u8\n    out data : u8\n}}\nmodule M {{\n    in  clk  : clock @Debug\n    in  addr : u8 @Debug\n    out dbg  : u8 @Debug\n    let v = Vault {{ vclk: clk, addr: addr }}\n    dbg = v.data\n}}"
    ))
}

#[test]
fn an_extern_output_takes_the_level_of_its_single_clock_port() {
    for (prelude, clock_ty) in [
        ("", "clock"),
        ("type Clk = clock\n", "Clk"),
        ("type Clk0 = clock\ntype Clk = Clk0\n", "Clk"),
    ] {
        let src = vault_read_into_public(prelude, clock_ty);
        assert_eq!(codes(&src), vec!["E3009"], "{clock_ty}: {src}");
    }
}

// ═══ #211: wire ve let üzerindeki güven etiketi (K1 + K11) ════════
//
// domain-inference.md K1 (ADR-0088): `wire`, `let` (modül ve blok)
// bildirimindeki `@Ad` sinyalin alanını sabitler ve denetlenir; K11
// (ADR-0052 §2, "K1 açık anotasyon"): `@Ad` trust_level taşıyorsa
// sinyalin seviyesi o seviyedir. Takma ad saat alanı açmasa da (K11)
// güven boyutunu anotasyon belirler. `with_domains` gövdesi 5. satırda
// başlar.

#[test]
fn a_secret_wire_in_a_public_clock_takes_its_annotation() {
    let src = with_domains(
        "module M {\n    in  clk : clock @Debug\n    in  key : u8 @SecureCore\n    out o : u8 @SecureCore\n    wire w : u8 @SecureCore\n    w = key\n    o = w\n}",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

#[test]
fn a_secret_wire_still_cannot_reach_a_public_output() {
    // Etiket wire'ı secret yapar: sızıntı artık okumada (o = w), yazmada değil.
    let src = with_domains(
        "module M {\n    in  clk : clock @Debug\n    in  key : u8 @SecureCore\n    out o : u8\n    wire w : u8 @SecureCore\n    w = key\n    o = w\n}",
    );
    assert_eq!(e3009_lines(&src), vec![11]);
}

#[test]
fn a_public_wire_in_a_clockless_module_rejects_a_secret() {
    let src = with_domains(
        "module M {\n    in  key : u8 @SecureCore\n    out o : u8 @SecureCore\n    wire w : u8 @Debug\n    w = key\n    o = w\n}",
    );
    assert_eq!(e3009_lines(&src), vec![9]);
}

#[test]
fn a_public_wire_in_a_secret_clock_rejects_a_secret() {
    let src = with_domains(
        "module M {\n    in  clk : clock @SecureCore\n    in  key : u8 @SecureCore\n    out o : u8 @SecureCore\n    wire w : u8 @Debug\n    w = key\n    o = w\n}",
    );
    assert_eq!(e3009_lines(&src), vec![10]);
}

#[test]
fn a_confidential_wire_sits_between_secret_and_public() {
    // Kafesin ortası: secret yazılamaz, public okunamaz.
    let src = with_domains(
        "module M {\n    in  key : u8 @SecureCore\n    out o : u8 @Debug\n    wire w : u8 @Internal\n    w = key\n    o = w\n}",
    );
    assert_eq!(e3009_lines(&src), vec![9, 10]);
}

#[test]
fn a_secret_module_let_in_a_public_clock_takes_its_annotation() {
    let src = with_domains(
        "module M {\n    in  clk : clock @Debug\n    in  key : u8 @SecureCore\n    out o : u8 @SecureCore\n    let w : u8 @SecureCore = key\n    o = w\n}",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

#[test]
fn a_secret_module_let_still_cannot_reach_a_public_output() {
    let src = with_domains(
        "module M {\n    in  clk : clock @Debug\n    in  key : u8 @SecureCore\n    out o : u8\n    let w : u8 @SecureCore = key\n    o = w\n}",
    );
    assert_eq!(e3009_lines(&src), vec![10]);
}

#[test]
fn a_public_module_let_rejects_a_secret_value() {
    // Saatsiz, secret saatli ve public saatli modülde aynı sonuç.
    for clk in [
        "",
        "    in  clk : clock @SecureCore\n",
        "    in  clk : clock @Debug\n",
    ] {
        let src = with_domains(&format!(
            "module M {{\n{clk}    in  key : u8 @SecureCore\n    out o : u8 @SecureCore\n    let w : u8 @Debug = key\n    o = w\n}}"
        ));
        let line = if clk.is_empty() { 8 } else { 9 };
        assert_eq!(e3009_lines(&src), vec![line], "{src}");
    }
}

#[test]
fn the_e3009_of_a_let_points_at_its_annotation() {
    // E3001'in `let` biçimi gibi (ADR-0088): birincil etiket açıklamada,
    // ikincil etiket değerde.
    let src = with_domains(
        "module M {\n    in  key : u8 @SecureCore\n    out o : u8 @SecureCore\n    let w : u8 @Debug = key\n    o = w\n}",
    );
    let result = check(&src);
    let e = result
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == "E3009")
        .expect("E3009");
    let primary = e.primary_span().expect("birincil etiket");
    assert_eq!(
        &src[primary.span.start as usize..primary.span.end as usize],
        "Debug"
    );
    assert!(
        primary.label.contains("@Debug (public)"),
        "{}",
        primary.label
    );
    assert!(
        e.spans.iter().any(|l| !l.primary
            && &src[l.span.start as usize..l.span.end as usize] == "key"
            && l.label.contains("@SecureCore (secret)")),
        "{:?}",
        e.spans
    );
}

#[test]
fn a_public_block_let_rejects_a_secret_value() {
    let src = with_domains(
        "module M {\n    in  key : u8 @SecureCore\n    out o : u8 @SecureCore\n    comb {\n        let w : u8 @Debug = key\n        o = w\n    }\n}",
    );
    assert_eq!(e3009_lines(&src), vec![9]);
}

#[test]
fn a_secret_block_let_in_a_public_clock_takes_its_annotation() {
    let src = with_domains(
        "module M {\n    in  clk : clock @Debug\n    in  key : u8 @SecureCore\n    out o : u8 @SecureCore\n    comb {\n        let w : u8 @SecureCore = key\n        o = w\n    }\n}",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

#[test]
fn a_secret_block_let_still_cannot_reach_a_public_output() {
    let src = with_domains(
        "module M {\n    in  clk : clock @Debug\n    in  key : u8 @SecureCore\n    out o : u8\n    comb {\n        let w : u8 @SecureCore = key\n        o = w\n    }\n}",
    );
    assert_eq!(e3009_lines(&src), vec![11]);
}

#[test]
fn a_public_block_let_under_a_secret_condition_is_implicit_flow() {
    // Dalın koşulu bağlamanın kaynağıdır (K11 örtük akış), değer sabit olsa da.
    let src = with_domains(
        "module M {\n    in  clk : clock @SecureCore\n    in  key : u8 @SecureCore\n    reg r : u8 = 0\n    on clk {\n        if key[0] {\n            let w : u8 @Debug = 1\n            r <= w\n        }\n    }\n}",
    );
    assert_eq!(e3009_lines(&src), vec![11]);
}

#[test]
fn a_let_annotated_with_a_clock_port_takes_that_ports_level() {
    // ADR-0052 §2: `@clk` ise o portun alanı (portlarda olduğu gibi).
    let src = with_domains(
        "module M {\n    in  clk : clock @Debug\n    in  key : u8 @SecureCore\n    out o : u8 @SecureCore\n    let w : u8 @clk = key\n    o = w\n}",
    );
    assert_eq!(e3009_lines(&src), vec![9]);
}

#[test]
fn an_unannotated_let_still_takes_the_level_written_to_it() {
    // Etiketsiz let sınıflandırılmamış kalır (sabit nokta): public saatli
    // modülde secret değeri taşır, secret çıkışa serbestçe akar.
    let src = with_domains(
        "module M {\n    in  clk : clock @Debug\n    in  key : u8 @SecureCore\n    out o : u8 @SecureCore\n    out p : u8\n    let w = key\n    o = w\n    p = w\n}",
    );
    assert_eq!(e3009_lines(&src), vec![12]);
}

#[test]
fn a_let_annotated_with_a_domain_without_trust_level_stays_unclassified() {
    // trust_level'sız `@Ad` güven boyutu söylemez: sabit nokta sürer.
    let src = format!(
        "domain Plain {{ clock = posedge, reset = sync active_high }}\n{}",
        with_domains(
            "module M {\n    in  clk : clock @Plain\n    in  key : u8 @SecureCore\n    out o : u8 @Debug\n    let w : u8 @Plain = key\n    o = w\n}",
        )
    );
    assert_eq!(e3009_lines(&src), vec![11]);
}

// ═══ #212: declassify açılan for ve generic gövdesinde kalır ═══════

#[test]
fn declassify_survives_a_module_level_for() {
    let src = with_domains(
        "module M {\n    in  key : [u8; 2] @SecureCore\n    out dbg : [bool; 2] @Debug\n    for i in 0..2 {\n        dbg[i] = declassify(key[i] != 0, \"presence\")\n    }\n}",
    );
    assert_eq!(count(&src, "E3009"), 0, "{:?}", codes(&src));
    assert!(count(&src, "W3008") >= 1, "{:?}", codes(&src));
}

#[test]
fn declassify_survives_a_nested_module_level_for() {
    let src = with_domains(
        "module M {\n    in  key : [[u8; 2]; 2] @SecureCore\n    out dbg : [[bool; 2]; 2] @Debug\n    for i in 0..2 {\n        for j in 0..2 {\n            dbg[i][j] = declassify(key[i][j] != 0, \"presence\")\n        }\n    }\n}",
    );
    assert_eq!(count(&src, "E3009"), 0, "{:?}", codes(&src));
    assert!(count(&src, "W3008") >= 1, "{:?}", codes(&src));
}

#[test]
fn declassify_survives_a_generic_module() {
    let src = with_domains(
        "module G<const N: u32> {\n    in  key : [u8; N] @SecureCore\n    out dbg : [bool; N] @Debug\n    for i in 0..N {\n        dbg[i] = declassify(key[i] != 0, \"presence\")\n    }\n}\nmodule H<const W: u32> {\n    in  key : u8 @SecureCore\n    out dbg : bool @Debug\n    dbg = declassify(key != 0, \"presence\")\n}\nmodule Top {\n    in  key : [u8; 2] @SecureCore\n    out a : [bool; 2] @Debug\n    out b : bool @Debug\n    let g = G<2> { key: key }\n    let h = H<8> { key: key[0] }\n    a = g.dbg\n    b = h.dbg\n}",
    );
    assert_eq!(count(&src, "E3009"), 0, "{:?}", codes(&src));
    assert!(count(&src, "W3008") >= 2, "{:?}", codes(&src));
}

#[test]
fn a_copied_declassify_names_the_level_it_lowers() {
    // Kopyadaki W3008 kaynağın seviyesini adlandırır: şablonun
    // çözümlenmemiş düğümü ("unclassified") raporlanmaz.
    let src = with_domains(
        "module M {\n    in  key : [u8; 2] @SecureCore\n    out dbg : [bool; 2] @Debug\n    for i in 0..2 {\n        dbg[i] = declassify(key[i] != 0, \"presence\")\n    }\n}",
    );
    let result = check(&src);
    let labels: Vec<&str> = result
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "W3008")
        .filter_map(|d| d.primary_span())
        .map(|l| l.label.as_str())
        .collect();
    assert!(!labels.is_empty());
    for l in labels {
        assert!(l.contains("@SecureCore (secret)"), "{l}");
    }
}

#[test]
fn a_leak_beside_a_copied_declassify_is_still_e3009() {
    // Yalnız declassify'ın kendi ifadesi düşer: aynı gövdedeki çıplak
    // okuma her yinelemede E3009.
    let src = with_domains(
        "module M {\n    in  key : [u8; 2] @SecureCore\n    out dbg : [bool; 2] @Debug\n    out raw : [bool; 2] @Debug\n    for i in 0..2 {\n        dbg[i] = declassify(key[i] != 0, \"presence\")\n        raw[i] = key[i] != 0\n    }\n}",
    );
    assert!(count(&src, "E3009") >= 1, "{:?}", codes(&src));
    assert!(
        e3009_lines(&src).iter().all(|&l| l == 11),
        "{:?}",
        e3009_lines(&src)
    );
}

#[test]
fn an_annotated_let_is_read_in_every_kind_of_block() {
    // else-if dalı, else dalı, match kolu ve blok içi `for` gövdesi: her
    // etiketli `let` public; secret değer her birinde E3009.
    let src = with_domains(
        "module M {\n    in  clk : clock @SecureCore\n    in  key : u8 @SecureCore\n    in  sel : u2 @Debug\n    reg r : u8 = 0\n    on clk {\n        if sel == 0 {\n            r <= key\n        } else if sel == 1 {\n            let a : u8 @Debug = key\n            r <= a\n        } else {\n            let b : u8 @Debug = key\n            r <= b\n        }\n        match sel {\n            0 => {\n                let c : u8 @Debug = key\n                r <= c\n            }\n            _ => { }\n        }\n        for i in 0..1 {\n            let d : u8 @Debug = key\n            r <= d\n        }\n    }\n}",
    );
    assert_eq!(e3009_lines(&src), vec![14, 17, 22, 28]);
}
