//! Doğrulayıcı: IR'nin bildirimlere ait kuralları (tasarım notu §7;
//! ADR-0186). Doğrulayıcı çıktı üretmez, yalnız reddeder: bir kuralın
//! ihlali kullanıcı tanısı değil, kurucunun ya da tip denetiminin iç
//! hatasıdır. Bazı kurallar tip denetiminin bir kuralını bağımsız olarak
//! yeniden denetler; bu ADR-0137'nin "bir kez" kuralına aykırı değildir,
//! çünkü sonuç hiçbir çıktıya girmez (genişlik gölgesiyle aynı gerekçe).
//!
//! Bu adımın kuralları: V16 (bildirim kısmı), V18 ve D1–D5. Süreçlerin,
//! ifadelerin, köprülerin kuralları (V1–V15, V17, V19) o düğümlerle gelir.

use std::collections::HashSet;

use volt_ast::bit_width::Scalar;
use volt_ast::trit_code;

use crate::{Design, EncodingId, Interp, Layout, SignalKind, ValueSet, ValueSetId};

/// Doğrulayıcının kuralı. Her kural bir tanının ikinci, bağımsız denetimi
/// ya da IR'nin bir yapı kuralıdır.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Rule {
    /// V16 (bildirim kısmı): bir modülde kaynak adları tekil (E1003).
    V16,
    /// V18: her kodlamanın genişliği 1..=`MAX_WIDTH` (E2025).
    V18,
    /// D1: kodlama değer kümesine uyar: genişlik, yorum ve düzen türü
    /// değer kümesinden yeniden bulunanla aynı (ADR-0139 §2; tip
    /// denetiminin `bit_width` ve `is_signed`'ının ikinci denetimi).
    D1,
    /// D2: struct yuvaları kodlamanın genişliğini boşluksuz ve örtüşmesiz
    /// döşer; yuvanın genişliği alanın kodlamasınınki (ADR-0077 Karar 3).
    D2,
    /// D3: enum kodları ayrık, negatif değil ve kodlamanın genişliğine
    /// sığar (ADR-0074; E2030'un kodlama denetimleri).
    D3,
    /// D4: bir modülün portlarının konumları sinyal sırasında kesin artar
    /// (port sırası IR'de sabittir). Kurulamayan port bir boşluk bırakır;
    /// o, kurucunun [`crate::Unbuilt`] listesindedir.
    D4,
    /// D5: her kimlik kendi tablosunda (yapı kuralı).
    D5,
}

/// Bir kural ihlali.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub rule: Rule,
    /// Yer: `Modül.sinyal`, `kodlama #n`, `enum Ad` gibi.
    pub at: String,
    pub detail: String,
}

/// Tasarımı doğrular; ihlal yoksa boş liste. Kimlik ihlali (D5) varsa
/// öteki kurallar denetlenmez: tablolara güvenilmez.
pub fn verify(d: &Design) -> Vec<Violation> {
    let mut out = Vec::new();
    ids(d, &mut out);
    if !out.is_empty() {
        return out;
    }
    widths(d, &mut out);
    for m in &d.modules {
        let mut seen = HashSet::new();
        let mut last: Option<u32> = None;
        for s in &m.signals {
            let at = format!("{}.{}", m.name, s.src_name);
            if !seen.insert(s.src_name.as_str()) {
                out.push(Violation {
                    rule: Rule::V16,
                    at: at.clone(),
                    detail: "ad modülde iki kez bildirilmiş".into(),
                });
            }
            if let SignalKind::Port { position, .. } = s.kind {
                if let Some(prev) = last.filter(|&p| position <= p) {
                    out.push(Violation {
                        rule: Rule::D4,
                        at: at.clone(),
                        detail: format!("konumu {position}, önceki portunki {prev}"),
                    });
                }
                last = Some(position);
            }
            if let Err(detail) = agrees(d, s.value_set, s.encoding) {
                out.push(Violation {
                    rule: Rule::D1,
                    at,
                    detail,
                });
            }
        }
    }
    slots(d, &mut out);
    enum_codes(d, &mut out);
    out
}

/// D5.
fn ids(d: &Design, out: &mut Vec<Violation>) {
    let mut bad = |at: String, what: &str| {
        out.push(Violation {
            rule: Rule::D5,
            at,
            detail: format!("{what} tabloda yok"),
        })
    };
    let vs_ok = |v: ValueSetId| (v.0 as usize) < d.value_sets.len();
    let enc_ok = |e: EncodingId| (e.0 as usize) < d.encodings.len();
    for m in &d.modules {
        for s in &m.signals {
            let at = format!("{}.{}", m.name, s.src_name);
            if !vs_ok(s.value_set) {
                bad(at.clone(), "değer kümesi");
            }
            if !enc_ok(s.encoding) {
                bad(at, "kodlama");
            }
        }
    }
    for (i, v) in d.value_sets.iter().enumerate() {
        let at = format!("değer kümesi #{i}");
        match v {
            ValueSet::Enum(e) if (e.0 as usize) >= d.enums.len() => bad(at, "enum"),
            ValueSet::Struct(s) if (s.0 as usize) >= d.structs.len() => bad(at, "struct"),
            ValueSet::Array { elem, .. } if !vs_ok(*elem) => bad(at, "eleman değer kümesi"),
            _ => {}
        }
    }
    for s in &d.structs {
        for (name, v) in &s.fields {
            if !vs_ok(*v) {
                bad(format!("struct {}.{name}", s.name), "alan değer kümesi");
            }
        }
    }
    for (i, e) in d.encodings.iter().enumerate() {
        let at = format!("kodlama #{i}");
        match &e.layout {
            Layout::EnumCodes(id) if (id.0 as usize) >= d.enums.len() => bad(at, "enum"),
            Layout::PackedStruct(slots) => {
                for slot in slots {
                    if !enc_ok(slot.encoding) {
                        bad(format!("{at}.{}", slot.name), "yuva kodlaması");
                    }
                }
            }
            Layout::PackedArray { elem, .. } | Layout::UnpackedArray { elem, .. }
                if !enc_ok(*elem) =>
            {
                bad(at, "eleman kodlaması")
            }
            _ => {}
        }
    }
}

/// V18.
fn widths(d: &Design, out: &mut Vec<Violation>) {
    for (i, e) in d.encodings.iter().enumerate() {
        if e.width == 0 || e.width > volt_hir::MAX_WIDTH {
            out.push(Violation {
                rule: Rule::V18,
                at: format!("kodlama #{i}"),
                detail: format!("genişlik {} (1..={})", e.width, volt_hir::MAX_WIDTH),
            });
        }
    }
}

/// D1: `enc`, `vs`'nin kodlaması olabilir mi. Kimlikler D5'ten geçti.
fn agrees(d: &Design, vs: ValueSetId, enc: EncodingId) -> Result<(), String> {
    let v = &d.value_sets[vs.0 as usize];
    let e = &d.encodings[enc.0 as usize];
    let plain = |width: u32, interp: Interp| -> Result<(), String> {
        if e.width == width && e.interp == interp && e.layout == Layout::Plain {
            Ok(())
        } else {
            Err(format!(
                "{v:?}: beklenen {width} bit {interp:?} düz, kodlama {} bit {:?} {}",
                e.width,
                e.interp,
                layout_name(&e.layout)
            ))
        }
    };
    match v {
        ValueSet::Bool => plain(Scalar::Bool.bits(), Interp::Unsigned),
        ValueSet::Clock => plain(Scalar::Clock.bits(), Interp::Unsigned),
        ValueSet::Reset(_) => plain(Scalar::Reset.bits(), Interp::Unsigned),
        ValueSet::UInt { width } | ValueSet::Bits { width } => plain(*width, Interp::Unsigned),
        ValueSet::SInt { width } => plain(*width, Interp::TwosComplement),
        ValueSet::Trit => {
            let interp = if trit_code::SIGNED {
                Interp::TwosComplement
            } else {
                Interp::Unsigned
            };
            let codes = Layout::TritCodes {
                pos: trit_code::POS,
                zero: trit_code::ZERO,
                neg: trit_code::NEG,
            };
            if e.width == trit_code::WIDTH && e.interp == interp && e.layout == codes {
                Ok(())
            } else {
                Err(format!(
                    "Trit: kodlama {} bit {:?} {}",
                    e.width,
                    e.interp,
                    layout_name(&e.layout)
                ))
            }
        }
        ValueSet::Enum(id) => match e.layout {
            Layout::EnumCodes(c) if c == *id && e.interp == Interp::Unsigned => Ok(()),
            _ => Err(format!(
                "enum #{}: kodlama {:?} {}",
                id.0,
                e.interp,
                layout_name(&e.layout)
            )),
        },
        ValueSet::Struct(id) => {
            let def = &d.structs[id.0 as usize];
            let Layout::PackedStruct(slots) = &e.layout else {
                return Err(format!(
                    "struct {}: kodlama {}",
                    def.name,
                    layout_name(&e.layout)
                ));
            };
            if e.interp != Interp::Unsigned {
                return Err(format!("struct {}: yorum {:?}", def.name, e.interp));
            }
            if slots.len() != def.fields.len()
                || slots
                    .iter()
                    .zip(&def.fields)
                    .any(|(s, (f, _))| s.name != *f)
            {
                return Err(format!("struct {}: yuvalar alanlarla eşleşmiyor", def.name));
            }
            for (slot, (field, set)) in slots.iter().zip(&def.fields) {
                agrees(d, *set, slot.encoding)
                    .map_err(|why| format!("struct {}.{field}: {why}", def.name))?;
            }
            Ok(())
        }
        ValueSet::Array { elem, len } => {
            let (Layout::PackedArray { elem: el, len: n }
            | Layout::UnpackedArray { elem: el, len: n }) = e.layout
            else {
                return Err(format!("dizi: kodlama {}", layout_name(&e.layout)));
            };
            if n != *len || e.interp != Interp::Unsigned {
                return Err(format!(
                    "dizi: uzunluk {n} (beklenen {len}), yorum {:?}",
                    e.interp
                ));
            }
            let elem_width = d.encodings[el.0 as usize].width;
            if elem_width.checked_mul(*len) != Some(e.width) {
                return Err(format!(
                    "dizi: genişlik {} (eleman {elem_width} × {len})",
                    e.width
                ));
            }
            agrees(d, *elem, el).map_err(|why| format!("dizi elemanı: {why}"))
        }
    }
}

fn layout_name(l: &Layout) -> &'static str {
    match l {
        Layout::Plain => "düz",
        Layout::TritCodes { .. } => "Trit kodları",
        Layout::EnumCodes(_) => "enum kodları",
        Layout::PackedStruct(_) => "paketli struct",
        Layout::PackedArray { .. } => "paketli dizi",
        Layout::UnpackedArray { .. } => "paketsiz dizi",
    }
}

/// D2.
fn slots(d: &Design, out: &mut Vec<Violation>) {
    for (i, e) in d.encodings.iter().enumerate() {
        let Layout::PackedStruct(slots) = &e.layout else {
            continue;
        };
        let mut by_lsb: Vec<(u32, u32, &str)> = slots
            .iter()
            .map(|s| {
                (
                    s.lsb,
                    d.encodings[s.encoding.0 as usize].width,
                    s.name.as_str(),
                )
            })
            .collect();
        by_lsb.sort();
        let mut next = 0u32;
        let mut fault = None;
        for (lsb, width, name) in by_lsb {
            if lsb != next {
                fault = Some(format!("'{name}' yuvası {lsb}. bitte, beklenen {next}"));
                break;
            }
            next = next.saturating_add(width);
        }
        if fault.is_none() && next != e.width {
            fault = Some(format!("yuvalar {next} bit, kodlama {} bit", e.width));
        }
        if let Some(detail) = fault {
            out.push(Violation {
                rule: Rule::D2,
                at: format!("kodlama #{i}"),
                detail,
            });
        }
    }
}

/// D3.
fn enum_codes(d: &Design, out: &mut Vec<Violation>) {
    for e in &d.encodings {
        let Layout::EnumCodes(id) = e.layout else {
            continue;
        };
        let def = &d.enums[id.0 as usize];
        let at = format!("enum {}", def.name);
        let mut seen = HashSet::new();
        let fits = |c: i128| c >= 0 && (e.width >= 127 || c < 1i128 << e.width);
        let fault = if def.codes.is_empty() {
            Some("varyantı yok".to_string())
        } else if let Some(c) = def.codes.iter().find(|&&c| !seen.insert(c)) {
            Some(format!("{c} kodu iki kez"))
        } else {
            def.codes
                .iter()
                .find(|&&c| !fits(c))
                .map(|c| format!("{c} kodu {} bite sığmıyor", e.width))
        };
        if let Some(detail) = fault {
            out.push(Violation {
                rule: Rule::D3,
                at,
                detail,
            });
        }
    }
}
