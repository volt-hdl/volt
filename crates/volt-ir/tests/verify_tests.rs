//! Doğrulayıcının testleri (RTL IR Aşama 2, ADR-0186; tasarım notu §7):
//! elle kurulmuş geçerli bir IR temiz; her kural için IR'yi bilerek bozan
//! bir test o kuralın ihlalini (ve yalnız onu) gösterir. Kurucudan
//! bağımsızdır: IR elle kurulur.

use volt_ir::{
    verify, Design, Dir, Encoding, EncodingId, EnumDef, EnumId, FieldSlot, Interp, Layout, Module,
    Origin, Rule, Signal, SignalKind, StructDef, StructId, ValueSet, ValueSetId, Violation,
};
use volt_span::{FileId, Span};

const U8: ValueSetId = ValueSetId(0);
const TRIT: ValueSetId = ValueSetId(1);
const ENUM: ValueSetId = ValueSetId(2);
const STRUCT: ValueSetId = ValueSetId(3);
const ARRAY: ValueSetId = ValueSetId(4);
const I4: ValueSetId = ValueSetId(5);
const BOOL: ValueSetId = ValueSetId(6);

const E_U8: EncodingId = EncodingId(0);
const E_TRIT: EncodingId = EncodingId(1);
const E_ENUM: EncodingId = EncodingId(2);
const E_STRUCT: EncodingId = EncodingId(3);
const E_PACKED: EncodingId = EncodingId(4);
const E_I4: EncodingId = EncodingId(5);
const E_UNPACKED: EncodingId = EncodingId(6);
const E_BOOL: EncodingId = EncodingId(7);

fn origin() -> Origin {
    Origin {
        span: Span::new(FileId(0), 0, 1),
    }
}

fn sig(name: &str, value_set: ValueSetId, encoding: EncodingId, kind: SignalKind) -> Signal {
    Signal {
        src_name: name.into(),
        value_set,
        encoding,
        kind,
        origin: origin(),
    }
}

fn plain(width: u32, interp: Interp) -> Encoding {
    Encoding {
        width,
        interp,
        layout: Layout::Plain,
    }
}

fn port(position: u32) -> SignalKind {
    SignalKind::Port {
        dir: Dir::In,
        position,
    }
}

/// Geçerli bir tasarım: `struct S { a : u8, b : i4 }`, `enum E { A, B, C }`.
fn valid() -> Design {
    Design {
        value_sets: vec![
            ValueSet::UInt { width: 8 },
            ValueSet::Trit,
            ValueSet::Enum(EnumId(0)),
            ValueSet::Struct(StructId(0)),
            ValueSet::Array { elem: U8, len: 4 },
            ValueSet::SInt { width: 4 },
            ValueSet::Bool,
        ],
        encodings: vec![
            plain(8, Interp::Unsigned),
            Encoding {
                width: 2,
                interp: Interp::TwosComplement,
                layout: Layout::TritCodes {
                    pos: 0b01,
                    zero: 0b00,
                    neg: 0b11,
                },
            },
            Encoding {
                width: 2,
                interp: Interp::Unsigned,
                layout: Layout::EnumCodes(EnumId(0)),
            },
            Encoding {
                width: 12,
                interp: Interp::Unsigned,
                layout: Layout::PackedStruct(vec![
                    FieldSlot {
                        name: "a".into(),
                        lsb: 4,
                        encoding: E_U8,
                    },
                    FieldSlot {
                        name: "b".into(),
                        lsb: 0,
                        encoding: E_I4,
                    },
                ]),
            },
            Encoding {
                width: 32,
                interp: Interp::Unsigned,
                layout: Layout::PackedArray { elem: E_U8, len: 4 },
            },
            plain(4, Interp::TwosComplement),
            Encoding {
                width: 32,
                interp: Interp::Unsigned,
                layout: Layout::UnpackedArray { elem: E_U8, len: 4 },
            },
            plain(1, Interp::Unsigned),
        ],
        enums: vec![EnumDef {
            name: "E".into(),
            codes: vec![0, 1, 2],
        }],
        structs: vec![StructDef {
            name: "S".into(),
            fields: vec![("a".into(), U8), ("b".into(), I4)],
        }],
        modules: vec![Module {
            name: "M".into(),
            signals: vec![
                sig("a", U8, E_U8, port(0)),
                sig("t", TRIT, E_TRIT, port(1)),
                sig("e", ENUM, E_ENUM, port(2)),
                sig("s", STRUCT, E_STRUCT, SignalKind::Wire),
                sig("r", ARRAY, E_UNPACKED, SignalKind::Reg),
                sig("x", ARRAY, E_PACKED, SignalKind::Let),
                sig("f", BOOL, E_BOOL, SignalKind::Let),
            ],
            origin: origin(),
        }],
    }
}

fn rules(v: &[Violation]) -> Vec<Rule> {
    v.iter().map(|v| v.rule).collect()
}

/// `change` uygulanınca tek ihlal: `rule`, yeri `at`; ayrıntısı döner.
fn violation_of(rule: Rule, at: &str, change: impl FnOnce(&mut Design)) -> String {
    let mut d = valid();
    change(&mut d);
    let v = verify(&d);
    assert_eq!(rules(&v), [rule], "{v:?}");
    assert_eq!(v[0].at, at, "{v:?}");
    v[0].detail.clone()
}

fn signal<'d>(d: &'d mut Design, name: &str) -> &'d mut Signal {
    d.modules[0]
        .signals
        .iter_mut()
        .find(|s| s.src_name == name)
        .expect("sinyal")
}

fn push_encoding(d: &mut Design, e: Encoding) -> EncodingId {
    d.encodings.push(e);
    EncodingId(d.encodings.len() as u32 - 1)
}

#[test]
fn a_valid_design_has_no_violation() {
    assert_eq!(verify(&valid()), []);
    assert_eq!(verify(&Design::default()), []);
}

// ── V16 ────────────────────────────────────────────────────────────────

#[test]
fn v16_a_name_declared_twice_in_a_module() {
    violation_of(Rule::V16, "M.a", |d| {
        d.modules[0]
            .signals
            .push(sig("a", U8, E_U8, SignalKind::Wire))
    });
    // Aynı ad iki modülde ihlal değil.
    let mut d = valid();
    let mut other = d.modules[0].clone();
    other.name = "N".into();
    d.modules.push(other);
    assert_eq!(verify(&d), []);
}

// ── V18 ────────────────────────────────────────────────────────────────

#[test]
fn v18_an_encoding_of_width_zero_or_above_max_width() {
    let detail = violation_of(Rule::V18, "kodlama #8", |d| {
        push_encoding(d, plain(0, Interp::Unsigned));
    });
    assert!(detail.contains("genişlik 0"), "{detail}");
    violation_of(Rule::V18, "kodlama #8", |d| {
        push_encoding(d, plain(volt_hir::MAX_WIDTH + 1, Interp::Unsigned));
    });
    // Sınırlar: 1 ve MAX_WIDTH geçerli.
    let mut d = valid();
    push_encoding(&mut d, plain(volt_hir::MAX_WIDTH, Interp::Unsigned));
    push_encoding(&mut d, plain(1, Interp::TwosComplement));
    assert_eq!(verify(&d), []);
}

// ── D1 ─────────────────────────────────────────────────────────────────

#[test]
fn d1_an_integer_encoding_differs_in_width_sign_or_layout() {
    let wide = violation_of(Rule::D1, "M.a", |d| {
        signal(d, "a").encoding = push_encoding(d, plain(9, Interp::Unsigned));
    });
    assert!(wide.contains("9 bit"), "{wide}");
    violation_of(Rule::D1, "M.a", |d| signal(d, "a").encoding = E_I4);
    violation_of(Rule::D1, "M.a", |d| {
        signal(d, "a").encoding = push_encoding(d, plain(8, Interp::TwosComplement));
    });
    let layout = violation_of(Rule::D1, "M.a", |d| signal(d, "a").encoding = E_PACKED);
    assert!(layout.contains("paketli dizi"), "{layout}");
    // `iN` işaretli, `bits<N>` işaretsiz düz.
    violation_of(Rule::D1, "M.a", |d| {
        d.value_sets.push(ValueSet::SInt { width: 8 });
        signal(d, "a").value_set = ValueSetId(7);
    });
    let mut d = valid();
    d.value_sets.push(ValueSet::Bits { width: 8 });
    signal(&mut d, "a").value_set = ValueSetId(7);
    assert_eq!(verify(&d), []);
}

#[test]
fn d1_bool_clock_and_reset_are_one_unsigned_plain_bit() {
    for set in [ValueSet::Bool, ValueSet::Clock, ValueSet::Reset(None)] {
        let mut d = valid();
        d.value_sets[BOOL.0 as usize] = set.clone();
        assert_eq!(verify(&d), [], "{set:?}");
        violation_of(Rule::D1, "M.f", |d| {
            d.value_sets[BOOL.0 as usize] = set.clone();
            signal(d, "f").encoding = push_encoding(d, plain(2, Interp::Unsigned));
        });
        violation_of(Rule::D1, "M.f", |d| {
            d.value_sets[BOOL.0 as usize] = set.clone();
            signal(d, "f").encoding = push_encoding(d, plain(1, Interp::TwosComplement));
        });
    }
}

#[test]
fn d1_a_trit_needs_its_two_bit_signed_codes() {
    let codes = |pos, zero, neg| Layout::TritCodes { pos, zero, neg };
    for (width, interp, layout) in [
        (2, Interp::TwosComplement, codes(0b10, 0b00, 0b11)),
        (2, Interp::TwosComplement, codes(0b01, 0b10, 0b11)),
        (2, Interp::TwosComplement, codes(0b01, 0b00, 0b10)),
        (2, Interp::Unsigned, codes(0b01, 0b00, 0b11)),
        (3, Interp::TwosComplement, codes(0b01, 0b00, 0b11)),
        (2, Interp::TwosComplement, Layout::Plain),
    ] {
        let detail = violation_of(Rule::D1, "M.t", |d| {
            signal(d, "t").encoding = push_encoding(
                d,
                Encoding {
                    width,
                    interp,
                    layout,
                },
            );
        });
        assert!(detail.starts_with("Trit"), "{detail}");
    }
}

#[test]
fn d1_an_enum_needs_its_own_unsigned_codes() {
    violation_of(Rule::D1, "M.e", |d| {
        d.enums.push(EnumDef {
            name: "F".into(),
            codes: vec![0, 1],
        });
        signal(d, "e").encoding = push_encoding(
            d,
            Encoding {
                width: 2,
                interp: Interp::Unsigned,
                layout: Layout::EnumCodes(EnumId(1)),
            },
        );
    });
    violation_of(Rule::D1, "M.e", |d| {
        signal(d, "e").encoding = push_encoding(
            d,
            Encoding {
                width: 2,
                interp: Interp::TwosComplement,
                layout: Layout::EnumCodes(EnumId(0)),
            },
        );
    });
    let detail = violation_of(Rule::D1, "M.e", |d| signal(d, "e").encoding = E_U8);
    assert!(detail.contains("düz"), "{detail}");
}

#[test]
fn d1_a_struct_needs_its_fields_in_slots_with_matching_encodings() {
    let detail = violation_of(Rule::D1, "M.s", |d| signal(d, "s").encoding = E_PACKED);
    assert!(detail.starts_with("struct S"), "{detail}");
    // Yorum işaretsiz.
    violation_of(Rule::D1, "M.s", |d| {
        let mut e = d.encodings[E_STRUCT.0 as usize].clone();
        e.interp = Interp::TwosComplement;
        signal(d, "s").encoding = push_encoding(d, e);
    });
    // Yuvanın adı alanınki değil.
    violation_of(Rule::D1, "M.s", |d| d.structs[0].fields[1].0 = "c".into());
    // Bir alan fazla.
    violation_of(Rule::D1, "M.s", |d| {
        d.structs[0].fields.push(("c".into(), BOOL))
    });
    // Alanın kodlaması değer kümesine uymuyor (iç içe denetim).
    let nested = violation_of(Rule::D1, "M.s", |d| d.structs[0].fields[1].1 = U8);
    assert!(nested.contains("S.b"), "{nested}");
}

#[test]
fn d1_an_array_needs_its_length_width_and_element() {
    let detail = violation_of(Rule::D1, "M.r", |d| signal(d, "r").encoding = E_U8);
    assert!(detail.starts_with("dizi"), "{detail}");
    let unpacked = |len, width, interp, elem| Encoding {
        width,
        interp,
        layout: Layout::UnpackedArray { elem, len },
    };
    for (e, why) in [
        (
            unpacked(3, 24, Interp::Unsigned, E_U8),
            "uzunluk 3 (beklenen 4)",
        ),
        (
            unpacked(4, 33, Interp::Unsigned, E_U8),
            "genişlik 33 (eleman 8 × 4)",
        ),
        (
            unpacked(4, 32, Interp::TwosComplement, E_U8),
            "yorum TwosComplement",
        ),
        (unpacked(4, 32, Interp::Unsigned, E_BOOL), "eleman 1 × 4"),
    ] {
        let mut d = valid();
        signal(&mut d, "r").encoding = push_encoding(&mut d, e);
        let v = verify(&d);
        assert_eq!(rules(&v), [Rule::D1], "{why}: {v:?}");
        assert!(v[0].detail.contains(why), "{why}: {v:?}");
    }
    // Genişliği tutan ama değer kümesine uymayan eleman (iç içe denetim).
    let nested = violation_of(Rule::D1, "M.r", |d| {
        let el = push_encoding(d, plain(8, Interp::TwosComplement));
        signal(d, "r").encoding = push_encoding(d, unpacked(4, 32, Interp::Unsigned, el));
    });
    assert!(nested.starts_with("dizi elemanı: "), "{nested}");
    // Eleman genişliği × uzunluk taşarsa da uymaz.
    violation_of(Rule::D1, "M.r", |d| {
        d.value_sets[ARRAY.0 as usize] = ValueSet::Array {
            elem: U8,
            len: u32::MAX,
        };
        signal(d, "x").value_set = U8;
        signal(d, "x").encoding = E_U8;
    });
}

// ── D2 ─────────────────────────────────────────────────────────────────

fn struct_slots(d: &mut Design) -> &mut Vec<FieldSlot> {
    let Layout::PackedStruct(slots) = &mut d.encodings[E_STRUCT.0 as usize].layout else {
        panic!("struct kodlaması")
    };
    slots
}

#[test]
fn d2_struct_slots_must_tile_the_width() {
    // Boşluk: b 1. bitte başlıyor.
    let gap = violation_of(Rule::D2, "kodlama #3", |d| struct_slots(d)[1].lsb = 1);
    assert!(gap.contains("'b' yuvası 1. bitte, beklenen 0"), "{gap}");
    // Örtüşme: a 3. bitte (b [3:0] ile).
    violation_of(Rule::D2, "kodlama #3", |d| struct_slots(d)[0].lsb = 3);
    // Yuvalar genişliği doldurmuyor (ya da aşıyor).
    for width in [11, 13] {
        let mut d = valid();
        d.encodings[E_STRUCT.0 as usize].width = width;
        let v = verify(&d);
        assert!(rules(&v).contains(&Rule::D2), "{width}: {v:?}");
    }
    let short = {
        let mut d = valid();
        d.encodings[E_STRUCT.0 as usize].width = 13;
        verify(&d)
            .into_iter()
            .find(|v| v.rule == Rule::D2)
            .expect("D2")
            .detail
    };
    assert_eq!(short, "yuvalar 12 bit, kodlama 13 bit");
}

// ── D3 ─────────────────────────────────────────────────────────────────

#[test]
fn d3_enum_codes_are_distinct_non_negative_and_fit() {
    let twice = violation_of(Rule::D3, "enum E", |d| d.enums[0].codes = vec![0, 1, 1]);
    assert!(twice.contains("1 kodu iki kez"), "{twice}");
    violation_of(Rule::D3, "enum E", |d| d.enums[0].codes = vec![0, -1, 2]);
    // 2 bit: 3 sığar, 4 sığmaz.
    let mut d = valid();
    d.enums[0].codes = vec![0, 1, 3];
    assert_eq!(verify(&d), []);
    let wide = violation_of(Rule::D3, "enum E", |d| d.enums[0].codes = vec![0, 1, 4]);
    assert!(wide.contains("4 kodu 2 bite sığmıyor"), "{wide}");
    violation_of(Rule::D3, "enum E", |d| d.enums[0].codes.clear());
}

#[test]
fn d3_a_wide_enum_encoding_holds_any_non_negative_code() {
    for width in [126, 127, 128] {
        let mut d = valid();
        d.encodings[E_ENUM.0 as usize].width = width;
        d.enums[0].codes = vec![0, 1, (1i128 << 125) + 7];
        assert_eq!(verify(&d), [], "{width}");
        d.enums[0].codes.push(-3);
        assert!(rules(&verify(&d)).contains(&Rule::D3), "{width}");
    }
}

// ── D4 ─────────────────────────────────────────────────────────────────

#[test]
fn d4_port_positions_increase_along_the_signals() {
    let swapped = violation_of(Rule::D4, "M.t", |d| {
        signal(d, "a").kind = port(1);
        signal(d, "t").kind = port(0);
    });
    assert_eq!(swapped, "konumu 0, önceki portunki 1");
    violation_of(Rule::D4, "M.t", |d| signal(d, "t").kind = port(0));
    // Kurulamayan port bir boşluk bırakır: ihlal değil.
    let mut d = valid();
    signal(&mut d, "e").kind = port(5);
    assert_eq!(verify(&d), []);
    // Sıra modül başına.
    let mut d = valid();
    let other = d.modules[0].clone();
    d.modules.push(Module {
        name: "N".into(),
        ..other
    });
    assert_eq!(verify(&d), []);
}

// ── D5 ─────────────────────────────────────────────────────────────────

/// Kimlikler tablonun uzunluğunda (bir fazla): sınır.
#[test]
fn d5_every_id_must_be_in_its_table() {
    violation_of(Rule::D5, "M.a", |d| {
        signal(d, "a").value_set = ValueSetId(7)
    });
    violation_of(Rule::D5, "M.a", |d| signal(d, "a").encoding = EncodingId(8));
    violation_of(Rule::D5, "değer kümesi #2", |d| {
        d.value_sets[ENUM.0 as usize] = ValueSet::Enum(EnumId(1))
    });
    violation_of(Rule::D5, "değer kümesi #3", |d| {
        d.value_sets[STRUCT.0 as usize] = ValueSet::Struct(StructId(1))
    });
    violation_of(Rule::D5, "değer kümesi #4", |d| {
        d.value_sets[ARRAY.0 as usize] = ValueSet::Array {
            elem: ValueSetId(7),
            len: 4,
        }
    });
    violation_of(Rule::D5, "struct S.b", |d| {
        d.structs[0].fields[1].1 = ValueSetId(7)
    });
    violation_of(Rule::D5, "kodlama #2", |d| {
        d.encodings[E_ENUM.0 as usize].layout = Layout::EnumCodes(EnumId(1))
    });
    violation_of(Rule::D5, "kodlama #3.a", |d| {
        struct_slots(d)[0].encoding = EncodingId(8)
    });
    violation_of(Rule::D5, "kodlama #4", |d| {
        d.encodings[E_PACKED.0 as usize].layout = Layout::PackedArray {
            elem: EncodingId(8),
            len: 4,
        }
    });
    violation_of(Rule::D5, "kodlama #6", |d| {
        d.encodings[E_UNPACKED.0 as usize].layout = Layout::UnpackedArray {
            elem: EncodingId(8),
            len: 4,
        }
    });
}

#[test]
fn d5_hides_the_other_rules_when_a_table_is_broken() {
    let mut d = valid();
    signal(&mut d, "a").encoding = EncodingId(99);
    d.modules[0]
        .signals
        .push(sig("t", TRIT, E_TRIT, SignalKind::Wire));
    d.encodings[E_BOOL.0 as usize].width = 0;
    let v = verify(&d);
    assert_eq!(rules(&v), [Rule::D5], "{v:?}");
    assert_eq!(v[0].detail, "kodlama tabloda yok");
}

#[test]
fn violations_of_several_rules_are_all_reported() {
    let mut d = valid();
    d.modules[0]
        .signals
        .push(sig("a", U8, E_U8, SignalKind::Wire));
    d.encodings[E_BOOL.0 as usize].width = 0;
    d.enums[0].codes = vec![0, 0];
    let mut got = rules(&verify(&d));
    got.sort();
    // V18 ve D1 (f'nin 0 bitlik kodlaması), V16, D3.
    assert_eq!(got, [Rule::V16, Rule::V18, Rule::D1, Rule::D3]);
}
