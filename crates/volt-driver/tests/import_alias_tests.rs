//! Takma adla içe aktarma (`use a::X as J`) bütün geçitlerde gerçek öğedir
//! (#161, ADR-0181).
//!
//! Şartname: name-resolution.md §3.3 ve ADR-0042 §3: `as` yerel adı
//! değiştirir, öğe aynıdır. Beklenen sonuç bu kuraldan gelir: bir tasarım
//! takma adla da gerçek adla da aynı tanıları ve aynı SystemVerilog'u verir.
//! Her biçim iki kez derlenir; `@` yerine bir kez takma ad, bir kez gerçek
//! ad yazılır. Düzeltmeden önce çözücüden sonraki geçitler öğeyi yazılan
//! adla arıyordu: değer konumunda takma ad SV'ye olduğu gibi iniyor
//! (sessiz), öteki konumlarda E0003, E2005, E2021, E3002 çıkıyordu.
//!
//! Verilator'daki değerler `tests/real_bugs/161_import_alias/`dedir
//! (`real_bugs` testi `volt test` ile koşar; beklenenler elle hesaplandı).

mod tools;

use std::path::{Path, PathBuf};
use std::process::Command;

use tools::Tool;

const OTHER: &str = "\
pub const X : u8 = 7
pub const N : u32 = 4
pub const ARR : [u8; 2] = [3, 9]
pub fn inc(a: u8) -> u8 { (a + 1) as u8 }
pub struct Pt { a : u8, b : u8 }
pub const PT : Pt = Pt { a: 3, b: 5 }
pub struct Nar { b : u4 }
pub const NAR : Nar = Nar { b: 5 }
pub const p_a : u8 = 9
pub enum St : bits<2> { A = 0, B = 1, C = 2 }
pub type Word = u8
pub type Clk = clock
pub domain Fast { clock = posedge, reset = sync active_high }
pub module Sub { in a : u8 out b : u8 b = a }
pub module Counter { in a : u8 out b : u8 b = a }
pub extern module Ext { in a : u8 out b : u8 }
";

/// Generic modül ayrı dosyada: örneklenmeyen şablon E2021 verir.
const GENS: &str = "\
pub module Gen<const W: u32> { in a : uint<W> out b : uint<W> b = a }
";

/// (biçim, dosya, gerçek ad, takma ad, `@` yerine ad yazılan gövde).
const FORMS: &[(&str, &str, &str, &str, &str)] = &[
    ("const_value", "other", "X", "J", "module M { out y : u8 y = @ }"),
    ("const_expr", "other", "X", "J", "module M { in a : u8 out y : u8 y = a ^ @ }"),
    ("const_index", "other", "X", "J", "module M { in a : u8 out y : bool y = a[@] }"),
    ("const_width", "other", "N", "J", "module M { in a : uint<@> out y : uint<@> y = a }"),
    ("const_array_len", "other", "N", "J", "module M { in a : [u8; @] out y : u8 y = a[1] }"),
    (
        "const_pattern", "other", "X", "J",
        "module M { in a : u8 out y : u8 y = match a { @ => 1, _ => 0 } }",
    ),
    (
        "const_reset_value", "other", "X", "J",
        "module M { in clk : clock in rst : reset in d : u8 out y : u8 reg r : u8 = @ on clk { r <= d } y = r }",
    ),
    ("const_of_const", "other", "X", "J", "const K : u8 = @\nmodule M { out y : u8 y = K }"),
    (
        "const_in_fn", "other", "X", "J",
        "fn f(a: u8) -> u8 { a ^ @ }\nmodule M { in a : u8 out y : u8 y = f(a) }",
    ),
    ("fn_call", "other", "inc", "up", "module M { in a : u8 out y : u8 y = @(a) }"),
    (
        "fn_in_fn", "other", "inc", "up",
        "fn f(a: u8) -> u8 { @(a) }\nmodule M { in a : u8 out y : u8 y = f(a) }",
    ),
    ("struct_port", "other", "Pt", "Q", "module M { in p : @ out y : u8 y = p.a }"),
    (
        "struct_literal", "other", "Pt", "Q",
        "module M { in a : u8 out y : @ y = @ { a: a, b: 1 } }",
    ),
    (
        "struct_let", "other", "Pt", "Q",
        "module M { in a : u8 out y : u8 let p = @ { a: a, b: 1 } y = p.a ^ p.b }",
    ),
    (
        "struct_reg", "other", "Pt", "Q",
        "module M { in clk : clock in rst : reset in a : u8 out y : u8 reg r : @ = @ { a: 0, b: 0 } on clk { r.a <= a } y = r.a ^ r.b }",
    ),
    ("enum_port", "other", "St", "T", "module M { in s : @ out y : bool y = s == @::B }"),
    (
        "enum_reg", "other", "St", "T",
        "module M { in clk : clock in rst : reset in go : bool out y : bool reg s : @ = @::A on clk { if go { s <= @::B } else { s <= @::C } } y = s == @::B }",
    ),
    (
        "enum_match", "other", "St", "T",
        "module M { in s : @ out y : u8 y = match s { @::A => 1, @::B => 2, @::C => 3 } }",
    ),
    ("type_port", "other", "Word", "W", "module M { in a : @ out y : @ y = a }"),
    (
        "type_cast", "other", "Word", "W",
        "module M { in a : u16 out y : u8 y = a[7:0] as @ }",
    ),
    ("type_of_type", "other", "Word", "W", "type V = @\nmodule M { in a : V out y : V y = a }"),
    (
        "clock_type", "other", "Clk", "C",
        "module M { in clk : @ in rst : reset in d : u8 out y : u8 reg r : u8 = 0 on clk { r <= d } y = r }",
    ),
    (
        "domain", "other", "Fast", "F",
        "module M { in clk : clock #@ in rst : reset #@ in d : u8 #@ out y : u8 #@ reg r : u8 #@ = 0 on clk { r <= d } y = r }",
    ),
    ("module", "other", "Sub", "T", "module M { in a : u8 out y : u8 let s = @ { a: a } y = s.b }"),
    ("extern", "other", "Ext", "T", "module M { in a : u8 out y : u8 let s = @ { a: a } y = s.b }"),
    (
        "generic_module", "gens", "Gen", "T",
        "module M { in a : u8 out y : u8 let s = @<8> { a: a } y = s.b }",
    ),
    (
        "pipeline", "other", "N", "J",
        "pipeline(2) P { in clk : clock in a : uint<@> out y : uint<@> stage A { let t : uint<@> = a } stage B { let u : uint<@> = t } y = stage(B).u }",
    ),
    (
        "register_block", "other", "X", "J",
        "#mmio(base = 0x4001_0000, bus = AXI4Lite)\nmodule R { in clk : clock out y : u8\n #reg(offset = 0x00, access = ReadWrite) duty : { value : u8, #reserved : bits<24> }\n y = regs.duty.value ^ @ }",
    ),
    (
        "primitive_payload", "other", "Pt", "Q",
        "module M { in clk : clock in we : bool in re : bool in d : @ out q : @ out e : bool let f = SyncFifo<@, 4> { clk, wr_en: we, wr_data: d, rd_en: re } q = f.rd_data e = f.empty }",
    ),
    (
        "handshake_payload", "other", "Pt", "Q",
        "module M { in clk : clock in rx : Handshake<@> out y : u8 rx.ready = true y = rx.data.a }",
    ),
    ("sync_source", "other", "X", "J", "module M { in clk : clock in rst : reset out y : u8 y = sync(@, clk) }"),
    // Otomatik kontratlar (ADR-0066) sabiti ve enum adını kopyalar.
    (
        "fsm_contracts", "other", "St", "T",
        "module M { in clk : clock in rst : reset in go : bool out y : bool reg s : @ = @::A on clk { match s { @::A => { if go { s <= @::B } } @::B => { s <= @::C } _ => { s <= @::A } } } y = s == @::B }",
    ),
    (
        "counter_contracts", "other", "X", "J",
        "module M { in clk : clock in rst : reset out y : u8 reg c : u8 = 0 on clk { if c == @ { c <= 0 } else { c <= c + 1 } } y = c }",
    ),
    (
        "fsm_in_generic", "other", "St", "T",
        "module G<const W: u32> { in clk : clock in d : uint<W> out q : uint<W> out y : bool reg s : @ = @::A on clk { match s { @::A => { s <= @::B } @::B => { s <= @::C } _ => { s <= @::A } } } y = s == @::B q = d }\nmodule M { in clk : clock in a : u8 in b : u4 out y : bool out p : u8 out q : u4 let g = G<8> { clk, d: a } let h = G<4> { clk, d: b } y = g.y ^ h.y p = g.q q = h.q }",
    ),
    ("const_array", "other", "ARR", "Z", "module M { in i : u1 out y : u8 out z : u8 y = @[1] z = @[i] }"),
    ("const_in_let", "other", "X", "J", "module M { in a : u8 out y : u8 let k = a ^ @ y = k }"),
    ("sync3_let", "other", "X", "J", "module M { in clk : clock in rst : reset out y : u8 let s = sync3(@, clk) y = s }"),
    ("struct_value_cast", "other", "Pt", "Q", "module M { in a : u8 out y : u32 y = (@ { a: a, b: 1 } as u16) as u32 }"),
    ("struct_value_eq", "other", "Pt", "Q", "module M { in a : u8 out y : bool y = @ { a: a, b: 1 } == @ { a: 1, b: a } }"),
    ("struct_block_let", "other", "Pt", "Q", "module M { in a : u8 out y : u8 comb { let p = @ { a: a, b: 2 }\n y = p.b } }"),
    // Derleyicinin iç adları (#154, #714): blok yereli, bir alanın ya da
    // portun düz adıyla aynı adı taşır. Değerleri Verilator'da
    // `tests/real_bugs/`deki 154 ve 714 sınar; takma ad aynı SV'yi verir.
    (
        "flat_name_of_a_field", "other", "Pt", "Q",
        "module M { in a : u8 in p_a : u8 out y : u8 comb { let p : @ = @ { a: a, b: 1 }\n y = p.a ^ p_a } }",
    ),
    (
        "flat_name_of_a_bundle", "other", "X", "J",
        "struct port Req { out addr : u8 }\nmodule M { in aw : Req in s : u8 out y : u8 comb { let aw_addr : u8 = s ^ @\n y = aw.addr ^ aw_addr } }",
    ),
    (
        "flat_name_of_a_handshake", "other", "Word", "W",
        "module M { in clk : clock in rx : Handshake<@> in no : bool out y : bool rx.ready = true comb { let rx_valid = no\n y = rx.fired ^ rx_valid } }",
    ),
    (
        "block_lets_of_two_types", "other", "Pt", "Q",
        "struct Rev { b : u8, a : u8 }\nmodule M { in a : u8 out y : u16 out z : u16 comb { let p : @ = @ { a: a, b: 1 }\n y = p as u16 } comb { let p : Rev = Rev { a: a, b: 1 }\n z = p as u16 } }",
    ),
];

/// Gerçek adı taşıyan bir yerel takma adı yakalamaz: (biçim, gerçek ad,
/// takma ad, gövde). `@` yerine takma adlı dosyada takma ad, ötekinde
/// gerçek ad yazılır; `%` yereldir: takma adlı dosyada gerçek adın aynısı,
/// ötekinde çakışmayan `zz`. İki SV yerelin adı dışında aynıdır.
const CAPTURES: &[(&str, &str, &str, &str)] = &[
    ("port", "X", "J", "module M { in % : u8 out y : u8 y = % ^ @ }"),
    ("let", "X", "J", "module M { in a : u8 out y : u8 let % = a y = % ^ @ }"),
    ("reg", "X", "J", "module M { in clk : clock in rst : reset in a : u8 out y : u8 reg % : u8 = @ on clk { % <= a ^ @ } y = % }"),
    ("wire", "X", "J", "module M { in a : u8 out y : u8 wire % : u8 % = a ^ @ y = % }"),
    ("instance", "X", "J", "use other::Sub;\nmodule M { in a : u8 out y : u8 let % = Sub { a: @ } y = %.b ^ @ }"),
    ("block_let", "X", "J", "module M { in a : u8 out y : u8 comb { let % = a\n y = % ^ @ } }"),
    ("block_for", "X", "J", "module M { in a : bits<8> out y : bits<8> comb { for % in 0..8 { y[%] = a[%] ^ @[%] } } }"),
    ("module_for", "X", "J", "module M { in a : [u8; 2] out y : [u8; 2] for % in 0..2 { y[%] = a[%] ^ @ } }"),
    ("generic", "X", "J", "module G<const %: u32> { out y : u8 y = @ + % }\nmodule M { out y : u8 let g = G<1> { } y = g.y }"),
    ("fn_param", "X", "J", "fn f(%: u8) -> u8 { % ^ @ }\nmodule M { in a : u8 out y : u8 y = f(a) }"),
    ("fn_let", "X", "J", "fn f(b: u8) -> u8 { let % : u8 = b\n % ^ @ }\nmodule M { in a : u8 out y : u8 y = f(a) }"),
    ("fn_argument", "X", "J", "fn f(b: u8) -> u8 { b ^ 1 }\nmodule M { in % : u16 out y : u8 y = f(@) ^ (%[7:0] as u8) }"),
    ("index", "X", "J", "module M { in a : u8 in % : u8 out y : bool y = a[@] ^ %[@] }"),
    ("match_arm", "X", "J", "module M { in % : u8 out y : u8 y = match % { @ => 1, _ => 0 } }"),
    ("contract", "X", "J", "module M { in clk : clock in % : u8 out y : u8 requires: % != @ y = % }"),
    ("counter_contract", "X", "J", "module M { in clk : clock in rst : reset out y : u8 reg % : u8 = 0 on clk { if % == @ { % <= 0 } else { % <= % + 1 } } y = % }"),
    ("fn_call", "inc", "up", "module M { in % : u8 out y : u8 y = @(%) }"),
    ("fn_call_in_block", "inc", "up", "module M { in a : u8 out y : u8 comb { let % = a\n y = @(%) } }"),
    ("width", "N", "J", "module M { in % : uint<@> out y : uint<@> y = % }"),
    ("struct_type", "Pt", "Q", "module M { in % : @ out y : u8 y = %.a ^ %.b }"),
    ("enum_type", "St", "T", "module M { in % : @ out y : bool y = % == @::B }"),
    ("struct_const", "PT", "Q", "use other::Pt;\nmodule M { in % : Pt out y : u8 out z : Pt y = @.a ^ %.a z = @ }"),
    // Örneğin çıkışı `b : u8`, sabitin alanı `b : u4`: argümanın tipi sabitten gelir.
    ("struct_const_vs_instance", "NAR", "K", "use other::Sub;\nfn f(x: u8) -> u8 { x ^ (x >> 1) }\nmodule M { in a : u8 out y : u8 out z : u8 let % = Sub { a: a } y = f(@.b) z = %.b }"),
    ("module", "Sub", "T", "module M { in % : u8 out y : u8 let s = @ { a: % } y = s.b }"),
    ("sync_source", "X", "J", "module M { in clk : clock in rst : reset in % : u16 out y : u8 out z : u16 y = sync(@, clk) z = % }"),
    ("block_let_flat_name", "X", "J", "use other::Pt;\nmodule M { in a : u8 in p_a : u8 out y : u8 comb { let p : Pt = Pt { a: a, b: 1 }\n let % = p.a\n y = % ^ @ ^ p_a } }"),
    ("block_lets_of_two_types", "PT", "Q", "use other::Pt;\nuse other::Nar;\nmodule M { in a : u8 out y : u8 out z : u8 comb { let % : Pt = Pt { a: a, b: 1 }\n y = %.b ^ @.b } comb { let % : Nar = Nar { b: 2 }\n z = (%.b as u8) ^ @.b } }"),
    ("domain", "Fast", "F", "module M { in clk : clock #@ in rst : reset #@ in % : u8 #@ out y : u8 #@ reg r : u8 #@ = 0 on clk { r <= % } y = r }"),
];

/// Takma adı taşıyan bir yerel takma adı gölgeler (name-resolution.md §6):
/// ad yerele bağlanır, içe aktarılan öğeye değil. (biçim, gövde, aynı
/// tasarımın çakışmayan `zz` yereliyle yazımı.)
const SHADOWS: &[(&str, &str)] = &[
    ("port", "module M { in % : u8 out y : u8 y = % }"),
    ("let", "module M { in a : u8 out y : u8 let % = a y = % }"),
    ("block_let", "module M { in a : u8 out y : u8 comb { let % = a\n y = % } }"),
    ("block_for", "module M { in a : bits<8> out y : bits<8> comb { for % in 0..8 { y[%] = a[%] } } }"),
    ("module_for", "module M { in a : [u8; 2] out y : [u8; 2] for % in 0..2 { y[%] = a[%] } }"),
    ("generic", "module G<const %: u32> { out y : u8 y = % }\nmodule M { out y : u8 let g = G<1> { } y = g.y }"),
    ("fn_param", "fn f(%: u8) -> u8 { % }\nmodule M { in a : u8 out y : u8 y = f(a) }"),
    ("fn_let", "fn f(b: u8) -> u8 { let % : u8 = b\n % }\nmodule M { in a : u8 out y : u8 y = f(a) }"),
    ("sync_source", "module M { in clk : clock in rst : reset in % : u8 out y : u8 y = sync(%, clk) }"),
];

/// Yerel, takma adı yalnız bir öğenin yazılabildiği konumda da gölgeler
/// (name-resolution.md §6): kullanım yerelin adıdır ve reddedilir, takma
/// adın öğesine bağlanmaz. (biçim, içe aktarma, gövde, iletinin bir parçası.)
const SHADOWED_ITEMS: &[(&str, &str, &str, &str)] = &[
    (
        "module_by_port", "Sub as T",
        "module M { in T : u8 out y : u8 let s = T { a: T } y = s.b }",
        "error[E1001]: 'T' is not a module",
    ),
    (
        "struct_by_generic", "Pt as T",
        "module G<const T: u32> { in a : u8 out y : u8 let q = T { a: a, b: 1 } y = q.a }\nmodule M { in a : u8 out y : u8 let g = G<3> { a: a } y = g.y }",
        "error[E1001]: 'T' is not a module",
    ),
    (
        "type_by_generic", "Word as T",
        "module G<const T: u32> { in a : T out y : u8 y = a }\nmodule M { in a : u8 out y : u8 let g = G<3> { a: a } y = g.y }",
        "user-defined type 'T' as a signal type",
    ),
    // Çıplak generic argüman bir tipi de bir değeri de adlandırabilir.
    (
        "instance_argument_by_port", "Word as J",
        "module M { in clk : clock in J : u8 out y : bool let f = SyncFifo<J, 4> { clk, wr_en: true, wr_data: J, rd_en: true } y = f.empty }",
        "user-defined type 'J' as a signal type",
    ),
    (
        "type_argument_by_port", "Word as J",
        "module M { in clk : clock in J : u8 in rx : Handshake<J> out y : u8 rx.ready = true y = rx.data }",
        "user-defined type 'J' as a signal type",
    ),
];

/// Bundle'ı bütün tip yolu adlandırır: argümanlı ya da iki parçalı yol
/// aynı adı taşısa da bundle değildir ve port olarak açılmaz.
const NOT_A_BUNDLE: &[(&str, &str, &str)] = &[
    (
        "arguments",
        "struct port B { out a : u8 }\nmodule M { in p : B<u8> out y : u8 y = p.a }",
        "error[E0003]",
    ),
    (
        "two_segments",
        "struct port B { out a : u8 }\nmodule M { in p : B::x out y : u8 y = p.a }",
        "error[E1005]",
    ),
];

/// Takma adlı sabitin köprüsü, gerçek adını taşıyan sinyalinkiyle aynı adı
/// almaz; sinyalin köprüsü adını korur (ADR-0181 Karar 9). (biçim, içe
/// aktarma, gövde, (ilk aşama, aldığı değer).)
type Bridge = (
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);
const BRIDGES: &[Bridge] = &[
    (
        "port", "X as J",
        "module M { in clk : clock in rst : reset in X : u8 out y : u8 out z : u8 y = sync(J, clk) z = sync(X, clk) }",
        &[("sync_X_stage0", "X"), ("sync_X_2_stage0", "8'd7")],
    ),
    (
        "port_then_let", "X as J",
        "module M { in clk : clock in rst : reset in X : u8 out y : u8 out z : u8 z = sync(X, clk) let s = sync3(J, clk) y = s }",
        &[("sync_X_stage0", "X"), ("sync_X_2_stage0", "8'd7")],
    ),
    (
        "taken_suffix", "X as J",
        "module M { in clk : clock in rst : reset in X : u8 in X_2 : u8 out y : u8 out z : u8 out w : u8 y = sync(J, clk) z = sync(X, clk) w = sync(X_2, clk) }",
        &[("sync_X_stage0", "X"), ("sync_X_2_stage0", "X_2"), ("sync_X_3_stage0", "8'd7")],
    ),
    (
        "two_aliases", "X as J;\nuse other::X as K",
        "module M { in clk : clock in rst : reset out y : u8 out z : u8 y = sync(J, clk) z = sync(K, clk) }",
        &[("sync_X_stage0", "8'd7"), ("sync_X_2_stage0", "8'd7")],
    ),
    (
        "struct_leaf", "p_a as J;\nuse other::Pt",
        "module M { in clk : clock in rst : reset in p : Pt out y : u8 out z : Pt y = sync(J, clk) z = sync(p, clk) }",
        &[("sync_p_a_stage0", "p_a"), ("sync_p_b_stage0", "p_b"), ("sync_p_a_2_stage0", "8'd9")],
    ),
    (
        "port_without_sync", "X as J",
        "module M { in clk : clock in rst : reset in X : u8 out y : u8 out z : u8 y = sync(J, clk) z = X }",
        &[("sync_X_stage0", "8'd7")],
    ),
    // Başka bir çağrının argümanı köprü adı almaz.
    (
        "port_in_another_call", "X as J;\nuse other::inc",
        "module M { in clk : clock in rst : reset in X : u8 out y : u8 out z : u8 y = sync(J, clk) z = inc(X) }",
        &[("sync_X_stage0", "8'd7")],
    ),
];

fn unit(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-alias-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    for (name, text) in files {
        std::fs::write(dir.join(name), text).expect("yaz");
    }
    dir
}

/// Derler: (başarılı mı, tanı metni, dosya adı sırasıyla bütün SV, SVA ve
/// kısıt dosyaları).
fn build(dir: &Path) -> (bool, String, String) {
    build_emitting(dir, "--emit=sva,sdc,xdc")
}

fn build_emitting(dir: &Path, emit: &str) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1")
        .current_dir(dir)
        .args([
            "build",
            "main.volt",
            "--single-file",
            emit,
            "--target-dir",
            "build",
        ])
        .output()
        .expect("volt build");
    let mut sv = Vec::new();
    let mut stack = vec![dir.join("build")];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p
                .extension()
                .is_some_and(|x| ["sv", "sva", "sdc", "xdc"].iter().any(|e| x == *e))
            {
                sv.push((p.clone(), std::fs::read_to_string(&p).expect("sv")));
            }
        }
    }
    sv.sort();
    let sv = sv
        .into_iter()
        .map(|(_, t)| t)
        .collect::<Vec<_>>()
        .join("\n");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).to_string(),
        sv,
    )
}

/// Üretilen dosyaların yorum dışındaki satırları (kısıt dosyasında `#`):
/// takma adın uzunluğu sütunları değiştirir, tasarımı değil.
fn design(sv: &str) -> String {
    sv.lines()
        .filter(|l| !l.starts_with("# "))
        .map(|l| l.split("//").next().unwrap_or("").trim_end())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// `@` adın yeridir; `#` gövdede düz `@` yazar (`#@`: saat alanı notu,
/// `#mmio`, `#reg`: nitelik).
fn form(tag: &str, file: &str, import: &str, body: &str, name: &str) -> (bool, String, String) {
    let main = format!(
        "use {file}::{import};\n{}\n",
        body.replace('@', name).replace('#', "@")
    );
    let dir = unit(
        tag,
        &[
            ("other.volt", OTHER),
            ("gens.volt", GENS),
            ("main.volt", &main),
        ],
    );
    let out = build(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    for text in [&out.1, &out.2] {
        assert!(!has_internal_name(text), "{tag}: iç ad sızdı\n{text}");
    }
    out
}

/// Derleyicinin blok yerellerine verdiği iç ad (`p#1`, #154).
fn has_internal_name(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    chars
        .windows(3)
        .any(|w| w[0].is_ascii_alphanumeric() && w[1] == '#' && w[2].is_ascii_digit())
}

/// `text`teki `from` adlarını (türemiş sinyal adlarının `_` ile ayrılan
/// parçaları dahil: `zz_a`, `f_0_zz`) `to` yapar.
fn rename(text: &str, from: &str, to: &str) -> String {
    let word = |c: char| c.is_ascii_alphanumeric();
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(word) {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let end = tail.find(|c| !word(c)).unwrap_or(tail.len());
        let token = &tail[..end];
        out.push_str(if token == from { to } else { token });
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

/// Generic parametre takma adı yalnız kendi öğesinde gölgeler
/// (name-resolution.md §2, §6). `Pad`in `W`si başka dosyadadır ve `main`deki
/// `W { … }` ile aynı bayt aralığına düşer: konum dosyasıyla birlikte
/// okunmazsa `W` burada gölgeli sayılır ve `Sub`a bağlanmaz.
fn a_generic_parameter_of_another_file_does_not_shadow_the_alias() {
    let pad = format!(
        "pub module Pad<const W: u32> {{ in a : uint<W> out b : uint<W>\n// {}\nb = a }}\n",
        "-".repeat(400)
    );
    let main = "use other::Sub as W;\nuse pad::Pad;\n\
        module M { in a : u8 out y : u8 let p = Pad<8> { a: a } let s = W { a: p.b } y = s.b }\n";
    let dir = unit(
        "other-generic",
        &[
            ("other.volt", OTHER),
            ("pad.volt", &pad),
            ("main.volt", main),
        ],
    );
    let (ok, text, sv) = build(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(ok, "{text}");
    assert!(sv.contains("Sub s ("), "{sv}");
}

/// Aynı adlı bir port ya da blok `let`i fn'i gölgeler (name-resolution.md
/// §6): çağrı o yerelin adıdır, fn'in değil; açılmaz, reddedilir.
fn a_call_of_a_shadowed_function_is_not_expanded() {
    for (tag, body) in [
        (
            "port",
            "module M { in f : u8 in a : u8 out y : u8 y = f(a) ^ f }",
        ),
        (
            "let",
            "module M { in a : u8 out y : u8 comb { let f = a\n y = f(a) } }",
        ),
    ] {
        let body = format!("fn f(x: u8) -> u8 {{ x ^ 1 }}\n{body}");
        let (ok, text, _) = form(&format!("shadowed-fn-{tag}"), "other", "X", &body, "X");
        assert!(!ok && text.contains("error[E0003]"), "{tag}\n{text}");
    }
}

/// Blok yerelini okuyan argüman modül düzeyinde bir tele yazılamaz: yerel
/// orada yoktur (ADR-0081 Karar 13, ikame kipi). Yerelin adı (`zz`) yalnız
/// `always_ff` bloğunun içinde geçer.
fn a_block_local_argument_does_not_leave_its_block() {
    let body = "fn f(x: u8) -> u8 { x ^ (x >> 1) }\n\
        module M { in clk : clock in rst : reset in a : u8 out y : u8 reg r : u8 = 0\n\
        on clk { let zz = a ^ 5\n r <= f(zz) } y = r }";
    let (ok, text, sv) = form("block-local-arg", "other", "X", body, "X");
    assert!(ok, "{text}");
    let sv = design(&sv);
    let block = sv.find("begin : on_0").expect("on bloğu");
    assert!(!sv[..block].contains("zz"), "{sv}");
    assert!(sv[block..].contains("zz = a ^ 8'd5;"), "{sv}");
}

/// `tests/ui/multifile/aliasitems`: her öğe türü takma adla, tek tasarımda;
/// derleme tanısızdır ve takma adların hiçbiri SV'ye inmez.
#[test]
fn the_aliasitems_fixture_compiles_clean() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/ui/multifile/aliasitems");
    let read = |f: &str| std::fs::read_to_string(base.join(f)).expect("fixture");
    let dir = unit(
        "fixture",
        &[
            ("lib.volt", &read("lib.volt")),
            ("main.volt", &read("main.volt")),
        ],
    );
    // Kısıt dosyası istenmez: frekansı yazılmamış alan W0022 verir.
    let (ok, text, sv) = build_emitting(&dir, "--emit=sva");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(ok, "{text}");
    assert!(
        !text.contains("error[") && !text.contains("warning["),
        "{text}"
    );
    assert!(sv.contains("assign value = 8'd7;"), "{sv}");
    for alias in ["Through", "Byte", "up("] {
        assert!(!design(&sv).contains(alias), "{alias}\n{sv}");
    }
}

/// Kullanıcının yazdığı yolu alıntılayan ileti yazılan adı, öğeyi
/// tanımından anlatan ileti gerçek adı gösterir (ADR-0181 Karar 7).
/// (biçim, içe aktarma, takma ad, gövde, iletide geçen metin.)
const MESSAGES: &[(&str, &str, &str, &str, &str)] = &[
    (
        "not_a_module", "St as T", "T",
        "module M { in a : u8 out y : u8 let s = @ { a: a } y = s.b }",
        "error[E1001]: 'T' is not a module",
    ),
    (
        "not_a_domain", "Pt as Q", "Q",
        "module M { in clk : clock #@ in a : u8 out y : u8 reg r : u8 = 0 on clk { r <= a } y = r }",
        "error[E3002]: 'Q' is not a clock domain",
    ),
    (
        "constant_pattern", "X as J", "J",
        "module M { in a : u2 out y : u8 y = match a { @ => 1, _ => 0 } }",
        "constant 'J'",
    ),
    (
        "unknown_variant", "St as T", "T",
        "module M { out y : bool out z : @ z = @::A y = z == @::Q }",
        "'St'",
    ),
    (
        "stdlib_name", "Counter as K", "K",
        "module M { in a : u8 out y : u8 let s = @ { a: a } y = s.b }",
        "error[E1016]: module 'Counter' has the name of a standard library module",
    ),
];

#[test]
fn a_message_quotes_the_name_the_user_wrote() {
    for &(tag, import, alias, body, want) in MESSAGES {
        let (ok, text, _) = form(&format!("msg-{tag}"), "other", import, body, alias);
        assert!(!ok, "{tag}: reddedilmeli");
        assert!(text.contains(want), "{tag}: '{want}' yok\n{text}");
    }
}

/// Otomatik kontratın metni kaynaktaki adları gösterir: takma ad ve enum
/// adı kullanıcının yazdığı gibi (ADR-0066 §4).
#[test]
fn an_automatic_contract_shows_the_written_name() {
    let body = "module M { in clk : clock in rst : reset out y : u8 reg c : u8 = 0 on clk { if c == @ { c <= 0 } else { c <= c + 1 } } y = c }";
    let (ok, text, sv) = form("text-counter", "other", "X as J", body, "J");
    assert!(ok, "{text}");
    assert!(sv.contains("auto counter bound: c <= J)"), "{sv}");
}

/// Test dosyası (`m_test.volt`) kendi takma adlarıyla: DUT, sabit, varyant
/// ve struct literali; gerçek adı taşıyan test yereli takma adı yakalamaz.
#[test]
fn an_alias_in_a_test_file_names_the_real_item() {
    let design = "use other::Pt;\nuse other::St;\nmodule M { in a : u8 in s : St in p : Pt out y : u8 y = if s == St::B { a } else { p.a } }\n";
    let test = "use other::Sub as T;\nuse other::X as J;\nuse other::St as S;\nuse other::Pt as Q;\n\
        test \"m\" { let dut = M { }; dut.a = J; dut.s = S::B; dut.p = Q { a: J, b: 2 }; step(1); assert_eq(dut.y, J); }\n\
        test \"sub\" { let dut = T { }; dut.a = J; step(1); assert_eq(dut.b, J); }\n";
    let check = |tag: &str, test: &str| {
        let dir = unit(
            tag,
            &[
                ("other.volt", OTHER),
                ("m.volt", design),
                ("m_test.volt", test),
            ],
        );
        let out = Command::new(env!("CARGO_BIN_EXE_volt"))
            .env("VOLT_LANG", "en")
            .env("NO_COLOR", "1")
            .current_dir(&dir)
            .args(["check", "m_test.volt"])
            .output()
            .expect("volt check");
        let _ = std::fs::remove_dir_all(&dir);
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    };
    let (ok, text) = check("test-file", test);
    assert!(ok, "{text}");
    // #726: `X` yereli `J`yi yakalamaz; `J` içe aktarılan sabittir
    // (ADR-0181). 0.1.21 burada E8506 veriyordu. Değeri Verilator'da
    // `a_test_local_with_the_real_name_does_not_capture_the_alias` denetler.
    let captured = "use other::Sub as T;\nuse other::X as J;\n\
        test \"c\" { let dut = T { }; let X = 1; dut.a = X; step(1); assert_eq(dut.b, J ^ 6); }\n";
    let (ok, text) = check("test-capture", captured);
    assert!(ok && !text.contains("error["), "{text}");
}

#[test]
fn a_local_that_has_the_real_name_does_not_capture_the_alias() {
    let mut wrong = Vec::new();
    for &(tag, real, alias, body) in CAPTURES {
        let tag = format!("cap-{tag}");
        let plain = body.replace('%', "zz");
        let (ok, text, want) = form(&format!("{tag}-r"), "other", real, &plain, real);
        assert!(
            ok && !want.is_empty(),
            "{tag}: gerçek adla derlenmeli\n{text}"
        );
        let import = format!("{real} as {alias}");
        let body = body.replace('%', real);
        let (ok, text, got) = form(&format!("{tag}-a"), "other", &import, &body, alias);
        if !ok {
            let first = text.lines().find(|l| l.starts_with("error")).unwrap_or("");
            wrong.push(format!("{tag}: {first}"));
        } else if design(&got) != rename(&design(&want), "zz", real) {
            wrong.push(format!(
                "{tag}: SV farklı\n{}\n-- beklenen\n{}",
                design(&got),
                design(&want)
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} biçim:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn a_local_shadows_the_import_where_an_item_is_expected() {
    for &(tag, import, body, want) in SHADOWED_ITEMS {
        let (ok, text, _) = form(&format!("item-{tag}"), "other", import, body, "");
        assert!(!ok && text.contains(want), "{tag}: '{want}' yok\n{text}");
    }
    for &(tag, body, want) in NOT_A_BUNDLE {
        let (ok, text, _) = form(&format!("bundle-{tag}"), "other", "X", body, "");
        assert!(!ok && text.contains(want), "{tag}: '{want}' yok\n{text}");
    }
}

/// Kısıt dosyaları üreticinin yazdığı register'ları adlandırır: var olmayan
/// hücreye yazılan `set_false_path` geçersizdir.
#[test]
fn the_synchronizers_of_a_constant_and_a_signal_do_not_share_a_name() {
    for &(tag, import, body, want) in BRIDGES {
        let (ok, text, out) = form(&format!("bridge-{tag}"), "other", import, body, "");
        assert!(ok, "{tag}\n{text}");
        let mut paths: Vec<&str> = out
            .lines()
            .filter(|l| l.starts_with("set_false_path") && l.contains("{sync_"))
            .collect();
        // İki kısıt dosyası da (SDC, XDC) her köprüyü bir kez yazar.
        assert_eq!(paths.len(), 2 * want.len(), "{tag}\n{out}");
        for (cell, value) in want {
            let line = format!("{cell} <= {value};");
            assert_eq!(out.matches(&line).count(), 1, "{tag}: '{line}'\n{out}");
            let target = format!("{{{cell}_reg");
            let before = paths.len();
            paths.retain(|l| !l.contains(&target));
            assert_eq!(before - paths.len(), 2, "{tag}: '{target}'\n{out}");
        }
    }
}

/// Aynı kaynak bir modülde iki kez köprülenemez (E1003); takma adla da.
#[test]
fn a_second_synchronizer_of_the_same_source_is_refused() {
    let body = "module M { in clk : clock in rst : reset out y : u8 out z : u8 y = sync(@, clk) z = sync(@, clk) }";
    for (import, name) in [("X", "X"), ("X as J", "J")] {
        let (ok, text, _) = form(&format!("twice-{name}"), "other", import, body, name);
        assert!(!ok && text.contains("error[E1003]"), "{name}\n{text}");
    }
}

/// Örnekle aynı adı taşıyan blok yereli struct'tır: `s.b` örneğin çıkışı
/// (u8) değil yerelin alanıdır (u4) ve gövdenin okuduğu yerde parametrenin
/// tipine genişletilir (`8'(…)`, ADR-0081 Karar 12 ve 13). Örneğin çıkışı
/// parametrenin tipindedir: olduğu gibi yazılır.
#[test]
fn the_type_of_an_argument_is_the_type_of_the_block_local() {
    let body = "use other::Sub;\nfn inv(x: u8) -> u8 { ~x }\n\
        module M { in a : u8 in n : u4 out y : u8 out z : u8 out w : u8 let s = Sub { a: a } z = s.b w = inv(s.b)\n\
        comb { let s = Nar { b: n }\n y = inv(s.b) } }";
    let (ok, text, sv) = form("local-type", "other", "Nar", body, "");
    assert!(ok, "{text}");
    assert!(sv.contains("assign w = ~s_b;"), "{sv}");
    assert!(sv.contains("s_b_2 = n;"), "{sv}");
    assert!(sv.contains("~(8'(s_b_2))"), "{sv}");
    // Aynısı yalın adla: blok yereli `a` u4, port `a` u8.
    let body = "fn inv(x: u8) -> u8 { ~x }\n\
        module M { in a : u8 in n : u4 out y : u8 out w : u8 w = inv(a)\n\
        comb { let a = n ^ 1\n y = inv(a) } }";
    let (ok, text, sv) = form("local-type-scalar", "other", "Nar", body, "");
    assert!(ok, "{text}");
    assert!(sv.contains("assign w = ~a;"), "{sv}");
    let y = sv.lines().find(|l| l.trim_start().starts_with("y = "));
    assert!(y.is_some_and(|l| l.contains("~(8'(a")), "{sv}");
}

#[test]
fn a_local_that_has_the_alias_shadows_the_import() {
    a_generic_parameter_of_another_file_does_not_shadow_the_alias();
    a_call_of_a_shadowed_function_is_not_expanded();
    a_block_local_argument_does_not_leave_its_block();
    let mut wrong = Vec::new();
    for &(tag, body) in SHADOWS {
        let tag = format!("sh-{tag}");
        let plain = body.replace('%', "zz");
        let (ok, text, want) = form(&format!("{tag}-r"), "other", "X as J", &plain, "J");
        assert!(
            ok && !want.is_empty(),
            "{tag}: çakışmayan adla derlenmeli\n{text}"
        );
        let body = body.replace('%', "J");
        let (ok, text, got) = form(&format!("{tag}-a"), "other", "X as J", &body, "J");
        if !ok {
            let first = text.lines().find(|l| l.starts_with("error")).unwrap_or("");
            wrong.push(format!("{tag}: {first}"));
        } else if design(&got) != rename(&design(&want), "zz", "J") {
            wrong.push(format!(
                "{tag}: SV farklı\n{}\n-- beklenen\n{}",
                design(&got),
                design(&want)
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} biçim:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn an_alias_gives_the_same_design_as_the_real_name_in_every_position() {
    let mut wrong = Vec::new();
    for &(tag, file, real, alias, body) in FORMS {
        let (ok, text, want) = form(&format!("{tag}-r"), file, real, body, real);
        assert!(
            ok && !want.is_empty(),
            "{tag}: gerçek adla derlenmeli\n{text}"
        );
        let import = format!("{real} as {alias}");
        let (ok, text, got) = form(&format!("{tag}-a"), file, &import, body, alias);
        if !ok {
            let first = text.lines().find(|l| l.starts_with("error")).unwrap_or("");
            wrong.push(format!("{tag}: {first}"));
        } else if design(&got) != design(&want) {
            wrong.push(format!("{tag}: SV farklı"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} biçim:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// #725: yazılacak kaynağı veren yardım, enum'u dosyanın gördüğü adla
/// yazar (ADR-0181 Karar 7): `use other::St as T` ile `T::B`, `St::B` değil.
/// Öğeyi tanımından anlatan ileti gerçek adı korur. (biçim, gövde, yardımda
/// geçen metin, iletide geçen metin.)
const ENUM_HELPS: &[(&str, &str, &str, &str)] = &[
    (
        "e0014_expression",
        "module M { in s : @ out y : u8 y = match s { @::A => 1, @::C => 2 } }",
        "help: add an arm for each missing variant (T::B => <value>)",
        "'match' on enum 'St' does not cover every variant: missing St::B",
    ),
    (
        "e0014_statement",
        "module M { in clk : clock in rst : reset in s : @ out y : u8 reg r : u8 = 0 on clk { match s { @::A => { r <= 1 } } } y = r }",
        "help: add an arm for each missing variant (T::B => { })",
        "missing St::B, St::C",
    ),
    (
        "e2009_into_enum",
        "module M { in raw : u2 out y : @ y = raw as @ }",
        "s = T::A",
        "cast 'u2' → 'St' is invalid",
    ),
    (
        "e2009_narrow",
        "module M { in s : @ out y : u1 y = s as u1 }",
        "help: cast to at least 2 bits: T as u2",
        "cast 'St' → 'u1' loses information",
    ),
    (
        "e2003_pattern",
        "module M { in s : @ out y : u8 y = match s { @::A => 1, 3 => 2, _ => 0 } }",
        "(T::...)",
        "cannot match a value of enum 'St'",
    ),
];

#[test]
fn a_help_writes_the_enum_with_the_name_the_file_sees() {
    for &(tag, body, help, message) in ENUM_HELPS {
        let (ok, text, _) = form(&format!("help-{tag}"), "other", "St as T", body, "T");
        assert!(!ok, "{tag}: reddedilmeli\n{text}");
        assert!(text.contains(help), "{tag}: '{help}' yok\n{text}");
        assert!(text.contains(message), "{tag}: '{message}' yok\n{text}");
        // Yardım dosyanın görmediği gerçek adı yazılacak kaynak olarak
        // vermez.
        for line in text.lines().filter(|l| l.contains("help:")) {
            assert!(
                !line.contains("St::") && !line.contains("St as"),
                "{tag}: {line}"
            );
        }
        // Takma adsız içe aktarmada yardım gerçek adı yazar.
        let (_, plain, _) = form(&format!("help-{tag}-plain"), "other", "St", body, "St");
        let help_plain = help.replace("T::", "St::").replace("T as", "St as");
        assert!(
            plain.contains(&help_plain),
            "{tag}: '{help_plain}' yok\n{plain}"
        );
    }
}

/// #725, ADR-0125 §4: yardımın yazdırdığı kod takma adla uygulanınca
/// tanı gider ve yeni hata ya da uyarı çıkmaz. (biçim, önce, sonra: yardımın
/// kodu yerine konmuş gövde.)
const ENUM_HELP_ROUND_TRIPS: &[(&str, &str, &str)] = &[
    (
        "e0014_expression",
        "module M { in s : @ out y : u8 y = match s { @::A => 1, @::C => 2 } }",
        "module M { in s : @ out y : u8 y = match s { @::A => 1, @::C => 2, @::B => 3 } }",
    ),
    (
        "e0014_statement",
        "#timing(clk = 100.mhz) module M { in clk : clock in rst : reset in s : @ out y : u8 reg r : u8 = 0 on clk { match s { @::A => { r <= 1 } } } y = r }",
        "#timing(clk = 100.mhz) module M { in clk : clock in rst : reset in s : @ out y : u8 reg r : u8 = 0 on clk { match s { @::A => { r <= 1 } @::B => { } @::C => { } } } y = r }",
    ),
    (
        "e2009_into_enum",
        "module M { in raw : u2 out y : @ y = raw as @ }",
        "module M { in raw : u2 out y : @ comb { match raw { 0 => { y = @::A } _ => { y = @::A } } } }",
    ),
    (
        "e2009_narrow",
        "module M { in s : @ out y : u1 y = s as u1 }",
        "module M { in s : @ out y : u2 y = s as u2 }",
    ),
    (
        "e2003_pattern",
        "module M { in s : @ out y : u8 y = match s { @::A => 1, 3 => 2, _ => 0 } }",
        "module M { in s : @ out y : u8 y = match s { @::A => 1, @::B => 2, _ => 0 } }",
    ),
];

/// `main.volt`a düşen tanıların başlık satırları (`other.volt`un kendi
/// W2010'u sayılmaz).
fn main_file_headers(text: &str) -> Vec<String> {
    let mut header = "";
    let mut out = Vec::new();
    for line in text.lines() {
        if line.starts_with("error[") || line.starts_with("warning[") {
            header = line;
        } else if line.contains("┌─") && line.contains("main.volt") {
            out.push(header.to_string());
        }
    }
    out
}

#[test]
fn the_help_code_with_the_alias_compiles_clean() {
    for &(tag, before, after) in ENUM_HELP_ROUND_TRIPS {
        let (ok, text, _) = form(&format!("rt-{tag}-before"), "other", "St as T", before, "T");
        assert!(!ok, "{tag}: önce reddedilmeli\n{text}");
        let had = main_file_headers(&text);
        let (ok, text, _) = form(&format!("rt-{tag}-after"), "other", "St as T", after, "T");
        assert!(ok, "{tag}: sonra derlenmeli\n{text}");
        // Yeni tanı yok: kalan her tanı (W0022 gibi) önce de vardı.
        for h in main_file_headers(&text) {
            assert!(had.contains(&h), "{tag}: yeni tanı {h}\n{text}");
        }
    }
}

/// `tests/ui/multifile/aliasenumhelp` (#725): yardım `S::Busy` yazar,
/// ileti enum'u tanımındaki adıyla (`State`) anar.
#[test]
fn the_aliasenumhelp_fixture_writes_the_alias_in_its_help() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/ui/multifile/aliasenumhelp");
    let out = Command::new(env!("CARGO_BIN_EXE_volt"))
        .env("VOLT_LANG", "en")
        .env("NO_COLOR", "1")
        .current_dir(&base)
        .args(["check", "main.volt"])
        .output()
        .expect("volt check");
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{text}");
    assert!(
        text.contains("error[E0014]: 'match' on enum 'State' does not cover every variant: missing State::Busy"),
        "{text}"
    );
    assert!(
        text.contains("help: add an arm for each missing variant (S::Busy => <value>)"),
        "{text}"
    );
}

/// #726: gerçek adı taşıyan test yereli takma adı yakalamaz. Değerler
/// elle: `other::X` = 7 (`OTHER`), yerel `X` = 1. `dut.a = X` → `b` = 1;
/// `J` içe aktarılan sabittir: `b ^ J` = 1 ^ 7 = 6, `J + X` = 7 + 1 = 8.
/// Yerel `J` ise takma adı gölgeler (name-resolution.md §6): `J` = 2.
#[test]
fn a_test_local_with_the_real_name_does_not_capture_the_alias() {
    let test = "use other::Sub as T;\nuse other::X as J;\n\
        test \"real name local\" { let dut = T { }; let X = 1; dut.a = X; step(1); \
        assert_eq(dut.b, 1); assert_eq(dut.b ^ J, 6); assert_eq(J + X, 8); }\n\
        test \"alias local\" { let dut = T { }; let J = 2; dut.a = J; step(1); assert_eq(dut.b, 2); }\n";
    let dir = unit("test-726", &[("other.volt", OTHER), ("m_test.volt", test)]);
    let run = |cmd: &str| {
        Command::new(env!("CARGO_BIN_EXE_volt"))
            .env("VOLT_LANG", "en")
            .env("NO_COLOR", "1")
            .env("VOLT_TOOL_BACKEND", "local")
            .current_dir(&dir)
            .args([cmd, "m_test.volt"])
            .output()
            .expect("volt")
    };
    let out = run("check");
    let text = String::from_utf8_lossy(&out.stderr).to_string();
    assert!(out.status.success() && !text.contains("error["), "{text}");
    if tools::require(Tool::Verilator).is_some() {
        let out = run("test");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.status.code(), Some(0), "{log}");
        assert!(log.contains("2 passed; 0 failed"), "{log}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// #725: gerçek ad da içe aktarılmışsa (`use other::St;` ve
/// `use other::St as T;`) dosya onu görür; help gerçek adı yazar
/// (`SourceFile::visible_name`).
#[test]
fn a_help_writes_the_real_name_when_the_file_also_imports_it() {
    let body = "module M { in s : @ out y : u8 y = match s { @::A => 1, St::C => 2 } }";
    let (ok, text, _) = form("help-both", "other", "St;\nuse other::St as T", body, "T");
    assert!(!ok, "{text}");
    assert!(
        text.contains("help: add an arm for each missing variant (St::B => <value>)"),
        "{text}"
    );
}
