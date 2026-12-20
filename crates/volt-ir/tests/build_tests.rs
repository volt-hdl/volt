//! Kurucunun testleri (RTL IR Aşama 2, ADR-0186): her tip türü için IR'nin
//! değer kümesi ve kodlaması. Beklenen değerler spec'ten ve ADR'lerden elle
//! (type-inference.md §1; ADR-0003, -0035, -0056, -0062, -0065, -0074,
//! -0077); kurucunun çıktısından değil.

use volt_ir::{
    build, verify, Built, Design, Dir, Encoding, EncodingId, Interp, Layout, ResetPolarity,
    ResetSpec, ResetSync, Signal, SignalKind, UnbuiltReason, ValueSet,
};
use volt_syntax::{parse, FileId};

fn built(src: &str) -> Built {
    let parsed = parse(FileId(0), src);
    assert!(
        parsed.diagnostics.iter().all(|d| d.code.is_warning()),
        "ayrışmalı: {:?}",
        parsed.error_codes()
    );
    let analysis = volt_hir::analyze(&parsed.ast);
    assert!(!analysis.has_errors(), "{:?}", analysis.error_codes());
    let b = build(&parsed.ast, &analysis);
    assert_eq!(verify(&b.design), [], "kurulan IR doğrulanmalı");
    b
}

fn signal<'d>(d: &'d Design, module: &str, name: &str) -> &'d Signal {
    d.module(module)
        .unwrap_or_else(|| panic!("{module} modülü yok"))
        .signals
        .iter()
        .find(|s| s.src_name == name)
        .unwrap_or_else(|| panic!("{module}.{name} sinyali yok"))
}

fn enc(d: &Design, id: EncodingId) -> &Encoding {
    d.encoding(id).expect("kodlama tabloda")
}

fn plain(width: u32, interp: Interp) -> Encoding {
    Encoding {
        width,
        interp,
        layout: Layout::Plain,
    }
}

/// (değer kümesi, kodlama) çifti.
fn of<'d>(d: &'d Design, s: &Signal) -> (&'d ValueSet, &'d Encoding) {
    (
        d.value_set(s.value_set).expect("değer kümesi"),
        enc(d, s.encoding),
    )
}

const SCALARS: &str = "\
domain Core { clock = posedge, reset = async active_low }
domain Slow { clock = posedge, reset = sync active_high }
module M {
    in  clk : clock @Core
    in  rst_n : reset(async, active_low)
    in  b : bool @Core
    in  t : Trit @Core
    in  u : u8 @Core
    in  i : i12 @Core
    in  x : bits<5> @Core
    out y : u9 @Core
    let s = u + u
    let k = 5
    let d : Delayed<u4, 2> = 0
    y = s
}
module N {
    in  sclk : clock @Slow
    in  rst : reset(sync, active_high)
    in  a : u8 @Slow
    out q : u8 @Slow
    reg r : u8 = 0
    on sclk { r <= a }
    q = r
}
";

#[test]
fn scalar_and_integer_signals_have_the_specified_encoding() {
    let b = built(SCALARS);
    let d = &b.design;
    let get = |n: &str| of(d, signal(d, "M", n));
    assert_eq!(get("clk"), (&ValueSet::Clock, &plain(1, Interp::Unsigned)));
    assert_eq!(
        get("rst_n"),
        (
            &ValueSet::Reset(Some(ResetSpec {
                sync: ResetSync::Async,
                polarity: ResetPolarity::ActiveLow
            })),
            &plain(1, Interp::Unsigned)
        )
    );
    assert_eq!(
        of(d, signal(d, "N", "rst")).0,
        &ValueSet::Reset(Some(ResetSpec {
            sync: ResetSync::Sync,
            polarity: ResetPolarity::ActiveHigh
        }))
    );
    assert_eq!(get("b"), (&ValueSet::Bool, &plain(1, Interp::Unsigned)));
    // ADR-0003, ADR-0062: 2 bit işaretli, +1 = 01, 0 = 00, -1 = 11.
    assert_eq!(
        get("t"),
        (
            &ValueSet::Trit,
            &Encoding {
                width: 2,
                interp: Interp::TwosComplement,
                layout: Layout::TritCodes {
                    pos: 0b01,
                    zero: 0b00,
                    neg: 0b11
                }
            }
        )
    );
    assert_eq!(
        get("u"),
        (&ValueSet::UInt { width: 8 }, &plain(8, Interp::Unsigned))
    );
    assert_eq!(
        get("i"),
        (
            &ValueSet::SInt { width: 12 },
            &plain(12, Interp::TwosComplement)
        )
    );
    assert_eq!(
        get("x"),
        (&ValueSet::Bits { width: 5 }, &plain(5, Interp::Unsigned))
    );
    // ADR-0025: `u + u` esnek [8, 9]; IR'de doğal genişliği, 9 bit.
    assert_eq!(
        get("s"),
        (&ValueSet::UInt { width: 9 }, &plain(9, Interp::Unsigned))
    );
    // Tipsiz literal `let` i32'dir (W2012, type-inference.md §6).
    assert_eq!(
        get("k"),
        (
            &ValueSet::SInt { width: 32 },
            &plain(32, Interp::TwosComplement)
        )
    );
    // `Delayed<T, N>` tip düzeyinde silinir (ADR-0037).
    assert_eq!(
        get("d"),
        (&ValueSet::UInt { width: 4 }, &plain(4, Interp::Unsigned))
    );
}

#[test]
fn ports_keep_their_direction_and_position_and_the_body_follows() {
    let b = built(SCALARS);
    let m = b.design.module("M").expect("M");
    let kinds: Vec<(&str, SignalKind)> = m
        .signals
        .iter()
        .map(|s| (s.src_name.as_str(), s.kind))
        .collect();
    let port = |dir, position| SignalKind::Port { dir, position };
    assert_eq!(
        kinds,
        [
            ("clk", port(Dir::In, 0)),
            ("rst_n", port(Dir::In, 1)),
            ("b", port(Dir::In, 2)),
            ("t", port(Dir::In, 3)),
            ("u", port(Dir::In, 4)),
            ("i", port(Dir::In, 5)),
            ("x", port(Dir::In, 6)),
            ("y", port(Dir::Out, 7)),
            ("s", SignalKind::Let),
            ("k", SignalKind::Let),
            ("d", SignalKind::Let),
        ]
    );
    // Köken: bildirimin adının konumu.
    let y = signal(&b.design, "M", "y");
    assert_eq!(
        &SCALARS[y.origin.span.start as usize..y.origin.span.end as usize],
        "y"
    );
    assert_eq!(
        &SCALARS[m.origin.span.start as usize..m.origin.span.end as usize],
        "M"
    );
}

#[test]
fn bidirectional_ports_keep_their_direction() {
    let b = built(
        "module P {\n    inout io : u4\n    opendrain od : bool\n    out o : u4\n    o = io\n}\n",
    );
    let kind = |n: &str| signal(&b.design, "P", n).kind;
    assert_eq!(
        kind("io"),
        SignalKind::Port {
            dir: Dir::InOut,
            position: 0
        }
    );
    assert_eq!(
        kind("od"),
        SignalKind::Port {
            dir: Dir::OpenDrain,
            position: 1
        }
    );
}

const AGGREGATES: &str = "\
enum Op : u4 { Add = 0, Sub = 1, Jal = 8 }
enum Plain { A, B, C }
struct Inner { x : u3, y : bool }
struct Pair { a : u4, s : Inner, arr : [u2; 3] }
module M {
    in  clk : clock
    in  op : Op
    in  pl : Plain
    in  p : Pair
    in  q : Pair
    in  arr : [i6; 4]
    out o : [i6; 4]
    wire w : [u6; 4]
    reg r : [i6; 4] = [0; 4]
    reg rp : Pair = Pair { a: 0, s: Inner { x: 0, y: false }, arr: [0; 3] }
    on clk { r <= arr; rp <= p }
    w = [0; 4]
    o = r
}
";

#[test]
fn enum_signals_carry_the_codes_of_the_type_checker() {
    let b = built(AGGREGATES);
    let d = &b.design;
    let (set, e) = of(d, signal(d, "M", "op"));
    let ValueSet::Enum(id) = set else {
        panic!("{set:?}")
    };
    let def = d.enum_def(*id).expect("enum tanımı");
    // ADR-0074: açık temsil u4, açık değerler.
    assert_eq!(
        (def.name.as_str(), def.codes.as_slice()),
        ("Op", &[0, 1, 8][..])
    );
    assert_eq!(
        e,
        &Encoding {
            width: 4,
            interp: Interp::Unsigned,
            layout: Layout::EnumCodes(*id)
        }
    );
    // Temsili yazılmamış üç varyant: 2 bit, kodlar sıra.
    let (set, e) = of(d, signal(d, "M", "pl"));
    let ValueSet::Enum(pl) = set else {
        panic!("{set:?}")
    };
    assert_eq!(d.enum_def(*pl).expect("enum").codes, [0, 1, 2]);
    assert_eq!(e.width, 2);
}

#[test]
fn struct_fields_sit_in_slots_with_the_first_field_at_the_msb() {
    let b = built(AGGREGATES);
    let d = &b.design;
    let p = signal(d, "M", "p");
    let (set, e) = of(d, p);
    let ValueSet::Struct(id) = set else {
        panic!("{set:?}")
    };
    let def = d.struct_def(*id).expect("struct tanımı");
    assert_eq!(def.name, "Pair");
    let names: Vec<&str> = def.fields.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["a", "s", "arr"]);
    // ADR-0077 Karar 3: a[13:10] s[9:6] arr[5:0]; s = x[3:1] y[0].
    assert_eq!((e.width, e.interp), (14, Interp::Unsigned));
    let Layout::PackedStruct(slots) = &e.layout else {
        panic!("{:?}", e.layout)
    };
    let slot = |n: &str| slots.iter().find(|s| s.name == n).expect("yuva");
    assert_eq!((slot("a").lsb, enc(d, slot("a").encoding).width), (10, 4));
    assert_eq!((slot("s").lsb, enc(d, slot("s").encoding).width), (6, 4));
    assert_eq!(
        (slot("arr").lsb, enc(d, slot("arr").encoding).width),
        (0, 6)
    );
    let Layout::PackedStruct(inner) = &enc(d, slot("s").encoding).layout else {
        panic!("iç struct paketli olmalı")
    };
    let lsbs: Vec<(&str, u32)> = inner.iter().map(|s| (s.name.as_str(), s.lsb)).collect();
    assert_eq!(lsbs, [("x", 1), ("y", 0)]);
    // Struct alanındaki dizi paketlidir (ADR-0056).
    assert!(matches!(
        enc(d, slot("arr").encoding).layout,
        Layout::PackedArray { len: 3, .. }
    ));
    // Aynı struct tek tanım, aynı kodlama tek kimlik.
    let q = signal(d, "M", "q");
    assert_eq!((q.value_set, q.encoding), (p.value_set, p.encoding));
    assert_eq!(d.structs.len(), 2, "Pair ve Inner");
    // Struct register'ı da paketli struct (yaprakları paketli).
    let rp = signal(d, "M", "rp");
    assert_eq!((rp.value_set, rp.encoding), (p.value_set, p.encoding));
}

#[test]
fn an_array_register_is_unpacked_and_every_other_array_is_packed() {
    let b = built(AGGREGATES);
    let d = &b.design;
    let elem = |l: &Layout| match l {
        Layout::PackedArray { elem, len } | Layout::UnpackedArray { elem, len } => (*elem, *len),
        other => panic!("{other:?}"),
    };
    // ADR-0056: port ve tel paketli; eleman i6, uzunluk 4, 24 bit.
    for name in ["arr", "o", "w"] {
        let (set, e) = of(d, signal(d, "M", name));
        assert!(
            matches!(set, ValueSet::Array { len: 4, .. }),
            "{name}: {set:?}"
        );
        assert!(
            matches!(e.layout, Layout::PackedArray { .. }),
            "{name}: {e:?}"
        );
        assert_eq!((e.width, e.interp), (24, Interp::Unsigned), "{name}");
    }
    // ADR-0035: dizi tipli register paketsiz; genişliği yine eleman × uzunluk.
    let (set, e) = of(d, signal(d, "M", "r"));
    assert_eq!(set, of(d, signal(d, "M", "arr")).0);
    assert!(matches!(e.layout, Layout::UnpackedArray { .. }), "{e:?}");
    assert_eq!((e.width, e.interp), (24, Interp::Unsigned));
    let (el, len) = elem(&e.layout);
    assert_eq!(len, 4);
    assert_eq!(enc(d, el), &plain(6, Interp::TwosComplement));
    // Paketli ve paketsiz aynı elemanı paylaşır.
    let (packed_elem, _) = elem(&enc(d, signal(d, "M", "arr").encoding).layout);
    assert_eq!(packed_elem, el);
}

#[test]
fn a_generic_template_is_no_module_and_its_instance_is() {
    let b = built(
        "module Reg<const W: u32> {\n    in  clk : clock\n    in  d : uint<W>\n    out q : uint<W>\n    reg r : uint<W> = 0\n    on clk { r <= d }\n    q = r\n}\n\
         module Top {\n    in  clk : clock\n    in  d : u8\n    out q : u8\n    let u = Reg<8> { clk: clk, d: d }\n    q = u.q\n}\n",
    );
    let names: Vec<&str> = b.design.modules.iter().map(|m| m.name.as_str()).collect();
    assert!(!names.contains(&"Reg"), "{names:?}");
    assert!(
        names.contains(&"Reg_8") && names.contains(&"Top"),
        "{names:?}"
    );
    let (set, _) = of(&b.design, signal(&b.design, "Reg_8", "r"));
    assert_eq!(set, &ValueSet::UInt { width: 8 });
}

#[test]
fn a_port_whose_type_is_not_a_signal_is_reported_unbuilt() {
    // Payload'lı enum ve demet: tip denetimi bildirimi kabul eder,
    // üretici sinyal tipi olarak E0003 verir (ADR-0074 Karar 1); IR onu
    // kuramaz ve nedenini yazar. Port sırası boşlukla korunur (D4).
    let b = built(
        "enum Msg { Data(u8), Idle }\n\
         module M {\n    in  a : u8\n    in  m : Msg\n    in  t : (u8, u8)\n    out y : u8\n    y = a\n}\n",
    );
    let unbuilt: Vec<(&str, UnbuiltReason)> = b
        .unbuilt
        .iter()
        .map(|u| (u.name.as_str(), u.reason))
        .collect();
    assert_eq!(
        unbuilt,
        [
            ("m", UnbuiltReason::NoLayout),
            ("t", UnbuiltReason::NotASignal)
        ]
    );
    assert!(b.unbuilt.iter().all(|u| u.module == "M"));
    let y = signal(&b.design, "M", "y");
    assert_eq!(
        y.kind,
        SignalKind::Port {
            dir: Dir::Out,
            position: 3
        }
    );
}

#[test]
fn equal_value_sets_and_encodings_are_stored_once() {
    let b = built(
        "module A {\n    in a : u8\n    out y : u8\n    y = a\n}\nmodule B {\n    in a : u8\n    in b : i8\n    out y : u8\n    y = a\n}\n",
    );
    let d = &b.design;
    let ids = |m: &str, n: &str| {
        let s = signal(d, m, n);
        (s.value_set, s.encoding)
    };
    assert_eq!(ids("A", "a"), ids("B", "y"));
    assert_ne!(ids("B", "a"), ids("B", "b"));
    assert_eq!(d.value_sets.len(), 2, "{:?}", d.value_sets);
    assert_eq!(d.encodings.len(), 2, "{:?}", d.encodings);
}
