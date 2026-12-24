//! Üretilen dosyalara yazılan yabancı metnin kaçışı (#755, ADR-0191):
//! kaynak dosya adı yazıldığı satırdan ve yorumdan çıkamaz.
//!
//! Dosya adı Linux ve macOS'ta `/` ile NUL dışında her karakteri
//! taşıyabilir; satır sonu, adın kalanını sürücüye ya da SystemVerilog'a
//! kod olarak yazıyordu. Olağan adlar (boşluk, Türkçe harf, Windows'un `\`
//! ayracı) bayt bayt aynı kalır.

/// Metni tek satırda tutar: denetim karakterleri (satır sonu, `\r`, NUL,
/// ...), U+2028, U+2029 ve yazı yönü denetimleri (`rustc` yorumda
/// reddeder) görünür kaçışla yazılır (`\n`, `\u{2028}`). Yorum olmayan
/// satırlar içindir (`.sby`, `.gtkw`); yorumda [`source_comment`].
pub fn one_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let hidden = matches!(
            c,
            '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        );
        if c.is_control() || hidden {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}

/// Kaynak dosya adının yorumdaki yazılışı; üretilen her dilde (C, Rust,
/// SystemVerilog, Tcl, Markdown) aynıdır. [`one_line`] ve [`c_comment`]'e
/// ek olarak:
///
/// - `??/` (C'nin üçlü karakteri, `\` demektir) → `??\u{2f}`
/// - sondaki `\` (ardında boşluk olsa da) → `\u{5c}`: C'de ve Tcl'de
///   yorumu sonraki satıra sürdürürdü.
pub fn source_comment(name: &str) -> String {
    let text = c_comment(&one_line(name).replace("??/", "??\\u{2f}"));
    let body = text.trim_end();
    match body.strip_suffix('\\') {
        Some(head) => format!("{head}\\u{{5c}}{}", &text[body.len()..]),
        None => text,
    }
}

/// C blok yorumunun (`/* ... */`) içine yazılacak metin (ADR-0191, #220):
/// `*/` yorumu bitiremez, `/*` iç içe yorum açmaz. İki karakterin arasına
/// ters bölü girer: `*/` → `*\/`, `/*` → `/\*`. Ters bölünün ardından
/// `/` ya da `*` gelir, satır sonu hiç gelmez. Tek `\r` boşluk olur: GCC
/// onu satır sonu sayar, ve metindeki bir ters bölüyle satır birleştirip
/// (`*\<CR>/` → `*/`) yorumu bitirirdi. Satır sonu (`\n`) yalnız modül
/// doc'unun satırları arasında kalır; her satır ` *` ile başladığından bir
/// birleştirme `*/` kuramaz.
pub fn c_comment(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev = None;
    for c in text.chars() {
        let c = if c == '\r' { ' ' } else { c };
        if matches!((prev, c), (Some('*'), '/') | (Some('/'), '*')) {
            out.push('\\');
        }
        out.push(c);
        prev = Some(c);
    }
    out
}
