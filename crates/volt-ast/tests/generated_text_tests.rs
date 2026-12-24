//! Üretilen dosyaya yazılan kaynak adının kaçışı (#755).

use volt_ast::generated_text::{c_comment, one_line, source_comment};

/// Olağan adlar bayt bayt aynı kalır: boşluk, Türkçe harf, Windows'un `\`
/// ayracı, tek `/`, `?`, `*`.
#[test]
fn ordinary_names_are_unchanged() {
    for name in [
        "",
        "uart_tx.volt",
        "my file (2).volt",
        "çığ_ölçüm.volt",
        "src\\alt dizin\\a.volt",
        "src/sub/a.volt",
        "what?.volt",
        "a??b.volt",
        "x*y.volt",
        "日本.volt",
    ] {
        assert_eq!(one_line(name), name);
        assert_eq!(source_comment(name), name);
    }
}

/// Satırı bitirebilen her karakter görünür bir kaçışla yazılır.
#[test]
fn line_ends_and_control_characters_are_written_as_escapes() {
    for (name, shown) in [
        ("a\nb", "a\\nb"),
        ("a\r\nb", "a\\r\\nb"),
        ("a\tb", "a\\tb"),
        ("a\0b", "a\\u{0}b"),
        ("a\u{b}\u{c}b", "a\\u{b}\\u{c}b"),
        ("a\u{7f}b", "a\\u{7f}b"),
        ("a\u{85}b", "a\\u{85}b"),
        ("a\u{2028}b\u{2029}", "a\\u{2028}b\\u{2029}"),
    ] {
        assert_eq!(one_line(name), shown);
        assert_eq!(source_comment(name), shown);
    }
}

/// Yazı yönü denetimleri de kaçırılır: `rustc` onları yorumda reddeder
/// (`text_direction_codepoint_in_comment`). Aralığın dışındaki komşular
/// kalır.
#[test]
fn text_direction_controls_are_written_as_escapes() {
    for c in ('\u{202a}'..='\u{202e}').chain('\u{2066}'..='\u{2069}') {
        assert_eq!(one_line(&c.to_string()), format!("\\u{{{:x}}}", c as u32));
    }
    for c in ['\u{2027}', '\u{202f}', '\u{2065}', '\u{206a}'] {
        assert_eq!(one_line(&c.to_string()), c.to_string());
    }
}

/// Sondaki `\` (ardında boşluk olsa da: GCC onu da birleştirir) yorumu
/// sonraki satıra sürdüremez; ortadaki `\` kalır.
#[test]
fn a_backslash_at_the_end_does_not_continue_the_comment() {
    assert_eq!(source_comment("a\\"), "a\\u{5c}");
    assert_eq!(source_comment("a\\  "), "a\\u{5c}  ");
    assert_eq!(source_comment("a\\\\"), "a\\\\u{5c}");
    assert_eq!(source_comment("dir\\a "), "dir\\a ");
}

/// `??/` C'nin üçlü karakterlerinde `\` demektir (C99).
#[test]
fn a_trigraph_backslash_is_broken() {
    assert_eq!(source_comment("a??/"), "a??\\u{2f}");
    assert_eq!(source_comment("??/b"), "??\\u{2f}b");
}

/// Blok yorumu ne biter ne iç içe açılır; ikinci uygulama metni değiştirmez.
#[test]
fn block_comment_marks_are_broken_once() {
    for (name, shown) in [
        ("a*/ int injected; /*b", "a*\\/ int injected; /\\*b"),
        ("*/*", "*\\/\\*"),
    ] {
        assert_eq!(c_comment(name), shown);
        assert_eq!(source_comment(name), shown);
        assert_eq!(c_comment(shown), shown);
        assert_eq!(source_comment(shown), shown);
    }
}
