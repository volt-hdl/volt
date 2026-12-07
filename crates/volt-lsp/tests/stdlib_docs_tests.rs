//! #613: dil sunucusunun stdlib metni ile `volt explain stdlib` aynı
//! kaynaktan gelir. Hover ve tamamlamanın ilk cümlesi explain listesindeki
//! satırdır (`stdlib_summary`); iki liste aynı primitifleri sayar.

use std::collections::BTreeSet;

use volt_diagnostics::explain::topics::{render_topic, stdlib_summary};
use volt_diagnostics::Lang;
use volt_lsp::docs::{stdlib_doc, STDLIB};

/// `volt explain stdlib` çıktısında primitif satırlarının adları: iki
/// boşluktan sonra büyük harfle başlayan, adı `<` ya da en az iki boşlukla
/// biten satırlar (sarılmış paragraf satırı tek boşlukla devam eder).
fn listed_names(lang: Lang) -> BTreeSet<String> {
    let page = render_topic("stdlib", lang, 200, false).expect("stdlib konusu");
    page.lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let name: String = line
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect();
            let rest = &line[name.len()..];
            let is_primitive = name.starts_with(|c: char| c.is_ascii_uppercase())
                && (rest.starts_with('<') || rest.starts_with("  "));
            is_primitive.then_some(name)
        })
        .collect()
}

#[test]
fn explain_and_the_language_server_list_the_same_twelve_primitives() {
    let lsp: BTreeSet<String> = STDLIB.iter().map(|d| d.name.to_string()).collect();
    assert_eq!(lsp.len(), 12, "{lsp:?}");
    assert_eq!(listed_names(Lang::En), lsp, "volt explain stdlib (en)");
    assert_eq!(listed_names(Lang::Tr), lsp, "volt explain stdlib (tr)");
}

#[test]
fn every_primitive_has_an_explain_line_in_both_languages() {
    for d in STDLIB {
        for lang in [Lang::En, Lang::Tr] {
            let summary = stdlib_summary(d.name, lang);
            assert!(
                summary.is_some_and(|s| !s.is_empty()),
                "{} ({lang:?}): {summary:?}",
                d.name
            );
        }
    }
}

#[test]
fn hover_text_starts_with_the_explain_line_and_ends_with_the_detail() {
    for d in STDLIB {
        let summary = stdlib_summary(d.name, Lang::En).expect("explain satırı");
        let doc = d.doc();
        let mut chars = summary.chars();
        let first = chars.next().expect("boş değil").to_ascii_uppercase();
        let expected = format!("{first}{}. {}", chars.as_str(), d.detail);
        assert_eq!(doc, expected, "{}", d.name);
    }
}

#[test]
fn dual_port_ram_has_two_read_write_ports_in_every_text() {
    // #613: explain listed "one write port, one read port"; the circuit
    // and docs/stdlib.md have two read/write ports, A and B.
    let doc = stdlib_doc("DualPortRam").expect("DualPortRam").doc();
    assert!(
        doc.starts_with("Two read/write ports, A and B, on one clock. "),
        "{doc}"
    );
    assert!(doc.ends_with("See docs/stdlib.md#dualportram."), "{doc}");
    assert_eq!(
        stdlib_summary("DualPortRam", Lang::Tr),
        Some("tek saatte iki okuma/yazma portu, A ve B")
    );
}

#[test]
fn counter_and_shift_register_lines_name_their_ports() {
    // #613: the list left out Counter's clear and described ShiftRegister
    // as a fixed-length delay line (no shift_en, no taps).
    assert_eq!(
        stdlib_summary("Counter", Lang::En),
        Some("wrap-around counter with enable, clear and overflow")
    );
    assert_eq!(
        stdlib_summary("ShiftRegister", Lang::En),
        Some("shifts in on shift_en; data_out and parallel taps")
    );
    assert_eq!(
        stdlib_summary("Counter", Lang::Tr),
        Some("enable, clear ve overflow'lu sarmalı sayaç")
    );
    assert_eq!(
        stdlib_summary("ShiftRegister", Lang::Tr),
        Some("shift_en ile kayar; data_out ve paralel taps")
    );
}

#[test]
fn a_name_matches_its_own_line_and_nothing_else() {
    // `DualPortRam` is a suffix of `AsyncDualPortRam`, `Ram` a prefix of
    // `RoundRobinArbiter`'s neighbours: each name finds its own line.
    assert_eq!(
        stdlib_summary("DualPortRam", Lang::En),
        Some("two read/write ports, A and B, on one clock")
    );
    assert_eq!(
        stdlib_summary("AsyncDualPortRam", Lang::En),
        Some("write on one clock, read on the other")
    );
    assert_eq!(
        stdlib_summary("Ram", Lang::En),
        Some("synchronous single-port memory")
    );
    assert_eq!(
        stdlib_summary("PulseSync", Lang::En),
        Some("carries a single-cycle pulse across")
    );
    assert_eq!(stdlib_summary("Dual", Lang::En), None);
    assert_eq!(stdlib_summary("Handshake", Lang::En), None);
    assert_eq!(stdlib_summary("NoSuchPrimitive", Lang::Tr), None);
}
