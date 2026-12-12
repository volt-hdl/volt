//! Bundle (port grubu) düzleştirme testleri — ADR-0039.
//!
//! `struct port` tipli modül portları parser sonunda `<port>_<alan>`
//! düz portlarına açılır; `in` port yönleri tersler; `aw.addr`
//! erişimleri düz isme yeniden yazılır.

use std::collections::HashSet;
use std::sync::mpsc;
use std::time::Duration;

use volt_ast::{BlockStmt, ExprKind, ItemKind, ModuleDecl, PortDir, StmtKind};
use volt_span::FileId;
use volt_syntax::parser::{parse, ParseResult};

fn p(src: &str) -> ParseResult {
    parse(FileId(0), src)
}

/// Asılmaya karşı korkuluk (#180): ayrıştırma ayrı iş parçacığında koşar;
/// bu sürede bitmezse girdi sonsuz döngüde ya da üstel işte demektir.
/// Süre iddia değildir: açılımın işi volt-syntax'ın `parser::work` birim
/// testlerinde sayılır (sayaç entegrasyon testinden görünmez).
const HANG_GUARD: Duration = Duration::from_secs(60);

/// [`p`], [`HANG_GUARD`] korkuluğuyla.
fn p_guarded(src: &str) -> ParseResult {
    let (tx, rx) = mpsc::channel();
    let src = src.to_string();
    std::thread::spawn(move || {
        let _ = tx.send(parse(FileId(0), &src));
    });
    rx.recv_timeout(HANG_GUARD)
        .expect("asılmadan ayrışmalı (korkuluk aşıldı ya da panik)")
}

fn module(res: &ParseResult, idx: usize) -> &ModuleDecl {
    let ItemKind::Module(m) = &res.ast.items_arena[res.ast.items[idx]].kind else {
        panic!("öğe {idx} modül olmalı");
    };
    m
}

fn ports(res: &ParseResult, idx: usize) -> Vec<(PortDir, String)> {
    module(res, idx)
        .ports
        .iter()
        .map(|p| (p.direction, p.name.text.clone()))
        .collect()
}

fn path_text(res: &ParseResult, e: volt_ast::Idx<volt_ast::Expr>) -> Option<String> {
    match &res.ast.exprs[e].kind {
        ExprKind::Path(p) if p.segments.len() == 1 => Some(p.segments[0].text.clone()),
        _ => None,
    }
}

const HANDSHAKE: &str =
    "struct port Handshake {\n    out data  : u8\n    out valid : bool\n    in  ready : bool\n}\n";

#[test]
fn out_bundle_keeps_declared_directions() {
    let src =
        format!("{HANDSHAKE}module M {{ out hs : Handshake\n hs.data = 0\n hs.valid = true }}");
    let res = p(&src);
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    assert_eq!(
        ports(&res, 1),
        vec![
            (PortDir::Out, "hs_data".into()),
            (PortDir::Out, "hs_valid".into()),
            (PortDir::In, "hs_ready".into()),
        ]
    );
}

#[test]
fn in_bundle_flips_every_field_direction() {
    let src = format!("{HANDSHAKE}module M {{ in hs : Handshake\n hs.ready = true }}");
    let res = p(&src);
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    assert_eq!(
        ports(&res, 1),
        vec![
            (PortDir::In, "hs_data".into()),
            (PortDir::In, "hs_valid".into()),
            (PortDir::Out, "hs_ready".into()),
        ]
    );
}

#[test]
fn inout_bundle_keeps_declared_directions() {
    let src = format!("{HANDSHAKE}module M {{ inout hs : Handshake }}");
    let res = p(&src);
    assert_eq!(ports(&res, 1)[0], (PortDir::Out, "hs_data".into()));
    assert_eq!(ports(&res, 1)[2], (PortDir::In, "hs_ready".into()));
}

#[test]
fn flattened_ports_keep_their_place_among_plain_ports() {
    let src = format!("{HANDSHAKE}module M {{ in clk : clock\n out hs : Handshake\n out done : bool\n done = true }}");
    let res = p(&src);
    let names: Vec<String> = ports(&res, 1).into_iter().map(|(_, n)| n).collect();
    assert_eq!(
        names,
        vec!["clk", "hs_data", "hs_valid", "hs_ready", "done"]
    );
}

#[test]
fn bundle_declared_after_module_still_flattens() {
    let src = format!("module M {{ out hs : Handshake\n hs.data = 0 }}\n{HANDSHAKE}");
    let res = p(&src);
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    assert_eq!(ports(&res, 0).len(), 3);
}

#[test]
fn two_bundle_ports_of_same_type_get_distinct_prefixes() {
    let src =
        format!("{HANDSHAKE}module M {{ in a : Handshake\n out b : Handshake\n b.data = a.data }}");
    let res = p(&src);
    let names: Vec<String> = ports(&res, 1).into_iter().map(|(_, n)| n).collect();
    assert_eq!(
        names,
        vec!["a_data", "a_valid", "a_ready", "b_data", "b_valid", "b_ready"]
    );
}

// ═══ İç içe bundle ════════════════════════════════════════════════

const LINK: &str = "struct port Chan {\n    out data  : u8\n    in  ready : bool\n}\nstruct port Link {\n    out tx : Chan\n    in  rx : Chan\n}\n";

#[test]
fn nested_bundle_flattens_with_double_prefix() {
    let src = format!("{LINK}module M {{ out link : Link }}");
    let res = p(&src);
    let names: Vec<String> = ports(&res, 2).into_iter().map(|(_, n)| n).collect();
    assert_eq!(
        names,
        vec![
            "link_tx_data",
            "link_tx_ready",
            "link_rx_data",
            "link_rx_ready"
        ]
    );
}

#[test]
fn nested_in_field_flips_inner_directions() {
    let src = format!("{LINK}module M {{ out link : Link }}");
    let res = p(&src);
    let ps = ports(&res, 2);
    // tx: Chan bildirildiği gibi; rx: 'in rx' Chan'ı tersler.
    assert_eq!(ps[0], (PortDir::Out, "link_tx_data".into()));
    assert_eq!(ps[1], (PortDir::In, "link_tx_ready".into()));
    assert_eq!(ps[2], (PortDir::In, "link_rx_data".into()));
    assert_eq!(ps[3], (PortDir::Out, "link_rx_ready".into()));
}

#[test]
fn in_port_of_nested_bundle_flips_twice_on_in_fields() {
    let src = format!("{LINK}module M {{ in link : Link }}");
    let res = p(&src);
    let ps = ports(&res, 2);
    assert_eq!(ps[0], (PortDir::In, "link_tx_data".into()));
    assert_eq!(ps[1], (PortDir::Out, "link_tx_ready".into()));
    assert_eq!(ps[2], (PortDir::Out, "link_rx_data".into()));
    assert_eq!(ps[3], (PortDir::In, "link_rx_ready".into()));
}

#[test]
fn self_referential_bundle_terminates() {
    let src = "struct port Loop { out inner : Loop }\nmodule M { in l : Loop }";
    let res = p(src);
    // Sonsuz açılım yok; derinlik sınırı ile boş port listesi.
    assert!(ports(&res, 1).len() < 64);
}

// ═══ İfade yeniden yazımı ═════════════════════════════════════════

#[test]
fn field_access_in_module_body_rewritten_to_flat_path() {
    let src = format!("{HANDSHAKE}module M {{ in hs : Handshake\n out d : u8\n d = hs.data }}");
    let res = p(&src);
    let m = module(&res, 1);
    let StmtKind::Assign(a) = &res.ast.stmts[m.body[0]].kind else {
        panic!("atama bekleniyor");
    };
    assert_eq!(a.lhs.base.text, "d");
    assert_eq!(path_text(&res, a.rhs).as_deref(), Some("hs_data"));
}

#[test]
fn lvalue_field_suffix_rewritten_to_flat_base() {
    let src = format!("{HANDSHAKE}module M {{ out hs : Handshake\n hs.data = 0 }}");
    let res = p(&src);
    let m = module(&res, 1);
    let StmtKind::Assign(a) = &res.ast.stmts[m.body[0]].kind else {
        panic!("atama bekleniyor");
    };
    assert_eq!(a.lhs.base.text, "hs_data");
    assert!(a.lhs.suffixes.is_empty());
}

#[test]
fn lvalue_index_suffix_survives_rewrite() {
    let src = format!("{HANDSHAKE}module M {{ out hs : Handshake\n hs.data[3] = true }}");
    let res = p(&src);
    let m = module(&res, 1);
    let StmtKind::Assign(a) = &res.ast.stmts[m.body[0]].kind else {
        panic!("atama bekleniyor");
    };
    assert_eq!(a.lhs.base.text, "hs_data");
    assert_eq!(a.lhs.suffixes.len(), 1);
}

#[test]
fn field_access_in_contract_rewritten() {
    let src = format!("{HANDSHAKE}module M {{ in hs : Handshake\n cover: hs.valid\n }}");
    let res = p(&src);
    let m = module(&res, 1);
    assert_eq!(
        path_text(&res, m.contracts[0].expr).as_deref(),
        Some("hs_valid")
    );
}

#[test]
fn field_access_inside_on_block_rewritten() {
    let src = format!(
        "{HANDSHAKE}module M {{ in clk : clock\n in hs : Handshake\n reg r : u8 = 0\n on clk {{ if hs.valid {{ r <= hs.data }} }} }}"
    );
    let res = p(&src);
    let m = module(&res, 1);
    let StmtKind::On(on) = &res.ast.stmts[m.body[1]].kind else {
        panic!("on bloğu bekleniyor");
    };
    let BlockStmt::If(ifstmt) = &res.ast.blocks[on.body].stmts[0] else {
        panic!("if bekleniyor");
    };
    assert_eq!(path_text(&res, ifstmt.cond).as_deref(), Some("hs_valid"));
    let BlockStmt::NonBlockAssign { rhs, .. } = &res.ast.blocks[ifstmt.then_block].stmts[0] else {
        panic!("<= bekleniyor");
    };
    assert_eq!(path_text(&res, *rhs).as_deref(), Some("hs_data"));
}

#[test]
fn nested_field_chain_rewritten() {
    let src = format!("{LINK}module M {{ in link : Link\n link.rx.data = link.tx.data }}");
    let res = p(&src);
    let m = module(&res, 2);
    let StmtKind::Assign(a) = &res.ast.stmts[m.body[0]].kind else {
        panic!("atama bekleniyor");
    };
    assert_eq!(a.lhs.base.text, "link_rx_data");
    assert_eq!(path_text(&res, a.rhs).as_deref(), Some("link_tx_data"));
}

#[test]
fn unknown_bundle_field_is_left_untouched() {
    let src = format!("{HANDSHAKE}module M {{ in hs : Handshake\n out d : u8\n d = hs.bogus }}");
    let res = p(&src);
    let m = module(&res, 1);
    let StmtKind::Assign(a) = &res.ast.stmts[m.body[0]].kind else {
        panic!("atama bekleniyor");
    };
    assert!(matches!(res.ast.exprs[a.rhs].kind, ExprKind::Field { .. }));
}

#[test]
fn field_access_on_non_bundle_name_is_left_untouched() {
    let src = format!("{HANDSHAKE}module M {{ in hs : Handshake\n out d : u8\n d = other.data }}");
    let res = p(&src);
    let m = module(&res, 1);
    let StmtKind::Assign(a) = &res.ast.stmts[m.body[0]].kind else {
        panic!("atama bekleniyor");
    };
    assert!(matches!(res.ast.exprs[a.rhs].kind, ExprKind::Field { .. }));
}

// ═══ Kaynak bilgisi, domain, span ═════════════════════════════════

#[test]
fn bundle_origin_records_port_bundle_path_and_flip() {
    let src = format!("{HANDSHAKE}module M {{ in hs : Handshake }}");
    let res = p(&src);
    let m = module(&res, 1);
    let origin = m.ports[2].bundle.as_ref().expect("bundle kaynağı");
    assert_eq!(origin.port.text, "hs");
    assert_eq!(origin.bundle, "Handshake");
    assert_eq!(origin.path, "ready");
    assert_eq!(origin.declared, PortDir::In);
    assert!(origin.flipped);
}

#[test]
fn nested_origin_path_is_dotted() {
    let src = format!("{LINK}module M {{ out link : Link }}");
    let res = p(&src);
    let m = module(&res, 2);
    let origin = m.ports[3].bundle.as_ref().expect("bundle kaynağı");
    assert_eq!(origin.path, "rx.ready");
    assert!(origin.flipped, "in rx alanı Chan'ı tersler");
}

#[test]
fn plain_ports_have_no_bundle_origin() {
    let res = p("module M { in a : u8\n out b : u8\n b = a }");
    assert!(module(&res, 0).ports.iter().all(|p| p.bundle.is_none()));
}

#[test]
fn port_level_domain_annotation_propagates_to_fields() {
    let src = format!("{HANDSHAKE}module M {{ in clk : clock @Fast\n in hs : Handshake @Fast }}");
    let res = p(&src);
    let m = module(&res, 1);
    assert!(m.ports[1..]
        .iter()
        .all(|p| p.domain.as_ref().map(|d| d.text.as_str()) == Some("Fast")));
}

#[test]
fn field_level_domain_annotation_overrides_port_annotation() {
    let src = "struct port Bus { out data : u8 @Slow\n in ready : bool }\nmodule M { in bus : Bus @Fast }";
    let res = p(src);
    let m = module(&res, 1);
    assert_eq!(m.ports[0].domain.as_ref().unwrap().text, "Slow");
    assert_eq!(m.ports[1].domain.as_ref().unwrap().text, "Fast");
}

#[test]
fn struct_port_field_domain_is_parsed() {
    let res = p("struct port Bus { out data : u8 @Slow }");
    let ItemKind::Struct(s) = &res.ast.items_arena[res.ast.items[0]].kind else {
        panic!("struct bekleniyor");
    };
    assert_eq!(s.fields[0].direction, Some(PortDir::Out));
    assert_eq!(s.fields[0].domain.as_ref().unwrap().text, "Slow");
}

#[test]
fn flattened_name_spans_are_unique() {
    let src = format!("{LINK}module M {{ in a : Link\n out b : Link }}");
    let res = p(&src);
    let spans: HashSet<_> = module(&res, 2).ports.iter().map(|p| p.name.span).collect();
    assert_eq!(spans.len(), 8, "decl_spans anahtarı çakışmamalı");
}

#[test]
fn flattened_name_spans_stay_on_the_port_line() {
    let src = format!("{HANDSHAKE}module M {{\n    in hs : Handshake\n}}");
    let res = p(&src);
    let m = module(&res, 1);
    let decl = m.ports[0].span;
    for port in &m.ports {
        assert!(port.name.span.start >= decl.start && port.name.span.end <= decl.end);
    }
}

// ═══ Sözdizimi hataları ═══════════════════════════════════════════

#[test]
fn struct_port_field_without_direction_is_parse_error() {
    let res = p("struct port Bad { data : u8 }");
    assert!(
        !res.diagnostics.is_empty(),
        "yönsüz struct port alanı hata vermeli"
    );
}

#[test]
fn plain_struct_field_with_direction_is_parse_error() {
    let res = p("struct Plain { out data : u8 }");
    assert!(
        !res.diagnostics.is_empty(),
        "sıradan struct alanı yön taşıyamaz"
    );
}

#[test]
fn generic_struct_port_is_not_flattened() {
    let res = p("struct port G<T> { out d : T }\nmodule M { in g : G<u8> }");
    assert_eq!(ports(&res, 1), vec![(PortDir::In, "g".into())]);
}

#[test]
fn plain_struct_type_port_is_not_flattened() {
    let res = p("struct Plain { d : u8 }\nmodule M { in g : Plain }");
    assert_eq!(ports(&res, 1), vec![(PortDir::In, "g".into())]);
}

// ═══ Yerleşik Handshake<T> (ADR-0050) ═════════════════════════════

fn contracts(res: &ParseResult, idx: usize) -> Vec<volt_ast::ContractKind> {
    module(res, idx).contracts.iter().map(|c| c.kind).collect()
}

fn let_value(res: &ParseResult, idx: usize, name: &str) -> volt_ast::Idx<volt_ast::Expr> {
    module(res, idx)
        .body
        .iter()
        .find_map(|&s| match &res.ast.stmts[s].kind {
            StmtKind::Let(l) if l.name.text == name => Some(l.value),
            _ => None,
        })
        .unwrap_or_else(|| panic!("let {name} yok"))
}

#[test]
fn builtin_handshake_out_port_flattens_to_data_valid_ready() {
    let res = p("module M { out tx : Handshake<u8>\n tx.data = 1\n tx.valid = true }");
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    assert_eq!(
        ports(&res, 0),
        vec![
            (PortDir::Out, "tx_data".into()),
            (PortDir::Out, "tx_valid".into()),
            (PortDir::In, "tx_ready".into()),
        ]
    );
}

#[test]
fn builtin_handshake_in_port_flips_directions() {
    let res = p("module M { in rx : Handshake<u8>\n rx.ready = true }");
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    assert_eq!(
        ports(&res, 0),
        vec![
            (PortDir::In, "rx_data".into()),
            (PortDir::In, "rx_valid".into()),
            (PortDir::Out, "rx_ready".into()),
        ]
    );
}

#[test]
fn builtin_handshake_marks_bundle_origin() {
    let res = p("module M { in rx : Handshake<u8>\n rx.ready = true }");
    let m = module(&res, 0);
    let origin = m.ports[1].bundle.as_ref().expect("bundle kaynağı");
    assert_eq!(origin.bundle, "Handshake");
    assert_eq!(origin.path, "valid");
    assert_eq!(origin.port.text, "rx");
    assert!(origin.flipped);
}

#[test]
fn builtin_handshake_struct_payload_flattens_fields() {
    let src = "struct Aw { addr : u32, prot : u3 }\nmodule M { in aw : Handshake<Aw>\n aw.ready = aw.data.prot == 0 }";
    let res = p(src);
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    let names: Vec<String> = ports(&res, 1).into_iter().map(|(_, n)| n).collect();
    assert_eq!(
        names,
        vec!["aw_data_addr", "aw_data_prot", "aw_valid", "aw_ready"]
    );
    let origin = module(&res, 1).ports[0].bundle.as_ref().unwrap();
    assert_eq!(origin.path, "data.addr");
}

#[test]
fn builtin_handshake_fired_rewrites_to_valid_and_ready() {
    let res = p(
        "module M { out tx : Handshake<u8>\n let f : bool = tx.fired\n tx.valid = true\n tx.data = 0 }",
    );
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    let e = let_value(&res, 0, "f");
    let ExprKind::Binary { op, lhs, rhs } = &res.ast.exprs[e].kind else {
        panic!("Binary bekleniyor: {:?}", res.ast.exprs[e].kind);
    };
    assert_eq!(*op, volt_ast::BinOp::And);
    assert_eq!(path_text(&res, *lhs).as_deref(), Some("tx_valid"));
    assert_eq!(path_text(&res, *rhs).as_deref(), Some("tx_ready"));
}

#[test]
fn builtin_handshake_stalled_rewrites_to_valid_and_not_ready() {
    let res = p("module M { in rx : Handshake<u8>\n let s : bool = rx.stalled\n rx.ready = true }");
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    let e = let_value(&res, 0, "s");
    let ExprKind::Binary { op, lhs, rhs } = &res.ast.exprs[e].kind else {
        panic!("Binary bekleniyor");
    };
    assert_eq!(*op, volt_ast::BinOp::And);
    assert_eq!(path_text(&res, *lhs).as_deref(), Some("rx_valid"));
    let ExprKind::Unary { op, operand } = &res.ast.exprs[*rhs].kind else {
        panic!("Unary Not bekleniyor");
    };
    assert_eq!(*op, volt_ast::UnOp::Not);
    assert_eq!(path_text(&res, *operand).as_deref(), Some("rx_ready"));
}

#[test]
fn builtin_handshake_fired_inside_contract_and_on_block() {
    let src = "module M { in clk : clock\n in rx : Handshake<u8>\n out n : u8\n cover: rx.fired\n reg c : u8 = 0\n on clk { if rx.fired { c <= c + 1 } }\n rx.ready = true\n n = c }";
    let res = p(src);
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    let m = module(&res, 0);
    let user_cover = m
        .contracts
        .iter()
        .find(|c| c.kind == volt_ast::ContractKind::Cover)
        .unwrap();
    assert!(matches!(
        res.ast.exprs[user_cover.expr].kind,
        ExprKind::Binary { .. }
    ));
}

#[test]
fn builtin_handshake_producer_gets_two_invariants() {
    let res = p("module M { out tx : Handshake<u8>\n tx.valid = true\n tx.data = 0 }");
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    use volt_ast::ContractKind::Invariant;
    assert_eq!(contracts(&res, 0), vec![Invariant, Invariant]);
}

#[test]
fn builtin_handshake_consumer_gets_two_assumes() {
    let res = p("module M { in rx : Handshake<u8>\n rx.ready = true }");
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    use volt_ast::ContractKind::Assume;
    assert_eq!(contracts(&res, 0), vec![Assume, Assume]);
}

#[test]
fn builtin_handshake_struct_payload_one_stability_contract_per_field() {
    let src =
        "struct Aw { addr : u32, prot : u3 }\nmodule M { in aw : Handshake<Aw>\n aw.ready = true }";
    let res = p(src);
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    // hold + addr + prot
    assert_eq!(contracts(&res, 1).len(), 3);
}

#[test]
fn builtin_handshake_hold_contract_shape() {
    let res = p("module M { out tx : Handshake<u8>\n tx.valid = true\n tx.data = 0 }");
    let m = module(&res, 0);
    // prev(tx_valid) && !prev(tx_ready) -> tx_valid
    let ExprKind::Binary { op, lhs, rhs } = &res.ast.exprs[m.contracts[0].expr].kind else {
        panic!("Imp bekleniyor");
    };
    assert_eq!(*op, volt_ast::BinOp::Imp);
    assert_eq!(path_text(&res, *rhs).as_deref(), Some("tx_valid"));
    let ExprKind::Binary {
        op: and,
        lhs: l,
        rhs: r,
    } = &res.ast.exprs[*lhs].kind
    else {
        panic!("And bekleniyor");
    };
    assert_eq!(*and, volt_ast::BinOp::And);
    let ExprKind::Call { callee, args } = &res.ast.exprs[*l].kind else {
        panic!("prev çağrısı bekleniyor");
    };
    assert_eq!(path_text(&res, *callee).as_deref(), Some("prev"));
    assert_eq!(path_text(&res, args[0]).as_deref(), Some("tx_valid"));
    assert!(matches!(res.ast.exprs[*r].kind, ExprKind::Unary { .. }));
    // data == prev(data)
    let ExprKind::Binary { rhs: eq, .. } = &res.ast.exprs[m.contracts[1].expr].kind else {
        panic!("Imp bekleniyor");
    };
    let ExprKind::Binary { op, lhs, .. } = &res.ast.exprs[*eq].kind else {
        panic!("Eq bekleniyor");
    };
    assert_eq!(*op, volt_ast::BinOp::Eq);
    assert_eq!(path_text(&res, *lhs).as_deref(), Some("tx_data"));
}

#[test]
fn builtin_handshake_array_payload_skips_stability_contract() {
    let res = p("module M { out tx : Handshake<[u8; 4]>\n tx.valid = true }");
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    assert_eq!(contracts(&res, 0).len(), 1);
}

/// Enum payload'ının eşitliği tanımlıdır (ADR-0050: tutma + kararlılık
/// `data == prev(data)`): iki kontrat. Hedefli mutasyon koşusunun kör
/// noktası (#139): `is_comparable`'ın yol kolu silinince kararlılık
/// kontratı düşüyordu.
#[test]
fn builtin_handshake_enum_payload_gets_a_stability_contract() {
    let res = p("enum Mode { A, B }\nmodule M { out tx : Handshake<Mode>\n tx.valid = true }");
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    assert_eq!(contracts(&res, 1).len(), 2);
}

/// Generic struct payload'ı (`Pair<u8>`) eşitliği tanımlı bir tip değildir
/// (ADR-0050: kararlılık kontratı `==` ister; struct değil, ADR-0039'un
/// generic struct sınırı onu açmaz): yalnız tutma kontratı, 1. Hedefli
/// mutasyon koşusunun kör noktası (#139): `is_comparable`'ın `&&` → `||`
/// mutantı `data == prev(data)` ekliyordu (kullanıcıya görünen sonucu:
/// `tx.data` için W1001 kayboluyordu).
#[test]
fn builtin_handshake_generic_struct_payload_skips_stability_contract() {
    let res =
        p("struct Pair<T> { a : T }\nmodule M { out tx : Handshake<Pair<u8>>\n tx.valid = true }");
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    assert_eq!(contracts(&res, 1).len(), 1);
}

/// Argümansız generic struct payload'ı sade struct sayılmaz, alanlarına
/// açılmaz: `data` tek, opak port kalır (sıra: data, valid, ready) ve HIR
/// onu E0003 ile reddeder ("generic struct type as a signal type").
/// Hedefli mutasyon koşusunun kör noktası (#139):
/// `collect_plain_struct_defs`'in koşulu → `true` mutantı onu `tx_data_a :
/// T`'ye açıyor, kullanıcı E0003 yerine E1001 'T' görüyordu.
#[test]
fn builtin_handshake_bare_generic_struct_payload_stays_opaque() {
    let res =
        p("struct Pair<T> { a : T }\nmodule M { out tx : Handshake<Pair>\n tx.valid = true }");
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    let names: Vec<String> = ports(&res, 1).into_iter().map(|(_, n)| n).collect();
    assert_eq!(names, vec!["tx_data", "tx_valid", "tx_ready"]);
}

#[test]
fn no_protocol_check_on_port_suppresses_contracts() {
    let res = p(
        "module M { @no_protocol_check out tx : Handshake<u8>\n tx.valid = true\n tx.data = 0 }",
    );
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    assert!(contracts(&res, 0).is_empty());
    assert_eq!(ports(&res, 0).len(), 3);
}

#[test]
fn no_protocol_check_on_module_suppresses_all_handshake_contracts() {
    let res = p("@no_protocol_check\nmodule M { in rx : Handshake<u8>\n out tx : Handshake<u8>\n tx.valid = rx.valid\n tx.data = rx.data\n rx.ready = tx.ready }");
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    assert!(contracts(&res, 0).is_empty());
}

#[test]
fn user_struct_port_named_handshake_wins_over_builtin() {
    let src =
        format!("{HANDSHAKE}module M {{ out hs : Handshake\n hs.data = 0\n hs.valid = true }}");
    let res = p(&src);
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    assert!(contracts(&res, 1).is_empty());
    assert_eq!(
        module(&res, 1).ports[0].bundle.as_ref().unwrap().bundle,
        "Handshake"
    );
}

#[test]
fn builtin_handshake_needs_exactly_one_type_argument() {
    // İki argümanlı ya da argümansız 'Handshake' yerleşik değildir;
    // port olduğu gibi kalır (isim çözümleme ilgilenir).
    let res = p("module M { out tx : Handshake<u8, u8> }");
    assert_eq!(ports(&res, 0).len(), 1);
    let res = p("module M { out tx : Handshake }");
    assert_eq!(ports(&res, 0).len(), 1);
}

#[test]
fn builtin_handshake_in_extern_module_flattens_without_contracts() {
    let res = p("extern module X { in clk : clock\n out tx : Handshake<u8> }");
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    let ItemKind::Extern(x) = &res.ast.items_arena[res.ast.items[0]].kind else {
        panic!("extern bekleniyor");
    };
    let names: Vec<&str> = x.ports.iter().map(|p| p.name.text.as_str()).collect();
    assert_eq!(names, vec!["clk", "tx_data", "tx_valid", "tx_ready"]);
}

#[test]
fn builtin_handshake_nested_struct_payload_flattens_recursively() {
    let src = "struct Inner { x : u8, y : bool }\nstruct Outer { a : u4, i : Inner }\nmodule M { out tx : Handshake<Outer>\n tx.valid = true\n tx.data.a = 0\n tx.data.i.x = 0\n tx.data.i.y = false }";
    let res = p(src);
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    let names: Vec<String> = ports(&res, 2).into_iter().map(|(_, n)| n).collect();
    assert_eq!(
        names,
        vec![
            "tx_data_a",
            "tx_data_i_x",
            "tx_data_i_y",
            "tx_valid",
            "tx_ready"
        ]
    );
    // hold + a + i.x + i.y
    assert_eq!(contracts(&res, 2).len(), 4);
}

#[test]
fn user_generic_struct_port_named_handshake_disables_builtin() {
    let src = "struct port Handshake<T> { out req : T\n in ack : bool }\nmodule M { out tx : Handshake<u8> }";
    let res = p(src);
    // Ne kullanıcı tanımı (generic, ADR-0039 sınırı) ne yerleşik açılır.
    assert_eq!(ports(&res, 1).len(), 1);
    assert!(contracts(&res, 1).is_empty());
}

// ═══ Özyineli bundle ve düzleştirme bütçesi (ADR-0067) ═════════════
//
// Fuzz bulgusu: `struct port Req { in req : Req }` sessizce 8 seviye
// açılıyordu; k tane kendine dönen alan k^9 port üretip belleği
// tüketiyordu. Döngü E4009'dur, bütçe (port sayısı / derinlik) E4010.

fn count_code(res: &ParseResult, code: &str) -> usize {
    res.error_codes().iter().filter(|c| **c == code).count()
}

#[test]
fn self_referential_struct_port_is_e4009_and_not_flattened() {
    let res = p(
        "struct port Req {\n    out addr : u32\n    in  req  : Req\n}\nmodule M { in req : Req }",
    );
    assert_eq!(count_code(&res, "E4009"), 1, "{:?}", res.error_codes());
    assert_eq!(ports(&res, 1), vec![(PortDir::In, "req".into())]);
}

#[test]
fn mutually_recursive_struct_ports_are_e4009_once_each() {
    let res = p("struct port A { in b : B }\nstruct port B { in a : A }\nmodule M { in x : A }");
    assert_eq!(count_code(&res, "E4009"), 2, "{:?}", res.error_codes());
    assert_eq!(ports(&res, 2), vec![(PortDir::In, "x".into())]);
}

/// Açılmadığının iş sayımı: `parser::work`'ün
/// `a_recursive_bundle_or_payload_expands_no_field` ikizi.
#[test]
fn recursive_bundle_with_many_fields_is_not_expanded() {
    // Eski davranış: 8^9 port (saatler, >10 GB). Şimdi: tanı, açılım yok.
    let mut src = String::from("struct port Req {\n    out addr : u32\n");
    for i in 0..8 {
        src.push_str(&format!("    in r{i} : Req\n"));
    }
    src.push_str("}\nmodule M { in req : Req }");
    let res = p_guarded(&src);
    assert_eq!(count_code(&res, "E4009"), 1);
    assert_eq!(ports(&res, 1).len(), 1);
}

#[test]
fn acyclic_bundle_chain_is_not_e4009() {
    let res = p("struct port C { out d : u8 }\nstruct port B { in c : C }\nstruct port A { in b : B\n out c : C }\nmodule M { in x : A }");
    assert!(
        !res.error_codes().contains(&"E4009"),
        "{:?}",
        res.error_codes()
    );
    assert_eq!(
        ports(&res, 3),
        vec![
            (PortDir::In, "x_b_c_d".into()),
            (PortDir::In, "x_c_d".into())
        ]
    );
}

#[test]
fn handshake_payload_recursive_struct_is_e4009_and_opaque() {
    let res = p(
        "struct P { d : u8, f : P }\nmodule M {\n    in clk : clock\n    in x : Handshake<P>\n}",
    );
    assert_eq!(count_code(&res, "E4009"), 1, "{:?}", res.error_codes());
    let names: Vec<String> = ports(&res, 1).into_iter().map(|(_, n)| n).collect();
    assert_eq!(names, vec!["clk", "x_data", "x_valid", "x_ready"]);
}

/// Açılmadığının iş sayımı: `parser::work`'ün
/// `a_recursive_bundle_or_payload_expands_no_field` ikizi.
#[test]
fn handshake_payload_recursive_struct_with_many_fields_is_not_expanded() {
    let mut src = String::from("struct P {\n    d : u8,\n");
    for i in 0..8 {
        src.push_str(&format!("    f{i} : P,\n"));
    }
    src.push_str("}\nmodule M {\n    in clk : clock\n    in x : Handshake<P>\n}");
    let res = p_guarded(&src);
    assert_eq!(count_code(&res, "E4009"), 1);
}

#[test]
fn bundle_array_over_port_budget_is_e4010() {
    // 256 eleman × 17 alan = 4352 > 4096.
    let mut src = String::from("struct port Big {\n");
    for i in 0..17 {
        src.push_str(&format!("    out f{i} : u8\n"));
    }
    src.push_str("}\nmodule M { in ch : [Big; 256] }");
    let res = p(&src);
    assert_eq!(count_code(&res, "E4010"), 1, "{:?}", res.error_codes());
    assert!(ports(&res, 1).len() <= 4096);
}

#[test]
fn bundle_array_within_port_budget_is_clean() {
    // 256 × 16 = 4096: sınır dahil.
    let mut src = String::from("struct port Big {\n");
    for i in 0..16 {
        src.push_str(&format!("    out f{i} : u8\n"));
    }
    src.push_str("}\nmodule M { in ch : [Big; 256] }");
    let res = p(&src);
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    assert_eq!(ports(&res, 1).len(), 4096);
}

/// Açılımın ilk aşımda durduğunun iş sayımı: `parser::work`'ün
/// `a_diamond_stops_expanding_at_the_first_overflow` ikizi.
#[test]
fn diamond_dag_expansion_is_bounded_by_budget() {
    // Döngü yok ama 13 seviye × 2 alan = 2^13 = 8192 yaprak; bütçe keser.
    let mut src = String::from("struct port L13 { out d : u8 }\n");
    for i in (0..13).rev() {
        let n = i + 1;
        src.push_str(&format!(
            "struct port L{i} {{ out a : L{n}\n out b : L{n} }}\n"
        ));
    }
    src.push_str("module M { in x : L0 }");
    let res = p_guarded(&src);
    assert_eq!(count_code(&res, "E4010"), 1, "{:?}", res.error_codes());
    assert!(!res.error_codes().contains(&"E4009"));
    assert!(ports(&res, 14).len() <= 4096);
}

#[test]
fn nesting_deeper_than_eight_is_e4010_not_silent_truncation() {
    let mut src = String::from("struct port L10 { out d : u8 }\n");
    for i in (0..10).rev() {
        let n = i + 1;
        src.push_str(&format!("struct port L{i} {{ out n : L{n} }}\n"));
    }
    src.push_str("module M { in x : L0 }");
    let res = p(&src);
    assert_eq!(count_code(&res, "E4010"), 1, "{:?}", res.error_codes());
}

/// Sınırın içi (ADR-0067, `MAX_NESTING = 8`, `depth > 8` hata): port
/// `L0` ile derinlik 0'da açılır, her iç içe alan bir artırır; `L0 → …
/// → L8` zincirinde en derin bundle `L8` derinlik 8'dedir, E4010 yok.
/// Tek yaprak: `x` + sekiz `_n` + `_d`. Hedefli mutasyon koşusunun kör
/// noktası (#139): `expand`'in `>` → `>=` mutantı bunu reddediyordu.
#[test]
fn nesting_exactly_eight_deep_is_flattened() {
    let mut src = String::from("struct port L8 { out d : u8 }\n");
    for i in (0..8).rev() {
        let n = i + 1;
        src.push_str(&format!("struct port L{i} {{ out n : L{n} }}\n"));
    }
    src.push_str("module M { in x : L0 }");
    let res = p(&src);
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    let leaf = format!("x{}_d", "_n".repeat(8));
    assert_eq!(ports(&res, 9), vec![(PortDir::In, leaf)]);
}

/// Handshake payload'ında aynı sınır yaprak tipte de sayılır: payload
/// `L0` derinlik 0'dadır, `Lk` derinlik k'da, `Lk`'nın `u8` alanı k + 1'de
/// (`payload_fields` derinliği tipten önce denetler). `L0 → … → L7`
/// zincirinde yaprak derinlik 8'dedir: temiz, payload yedi `_n` + `_d`
/// alanına açılır. `L0 → … → L8`'de yaprak 9'dadır: E4010. Hedefli
/// mutasyon koşusunun kör noktası (#139): `payload_fields`'in `>` → `>=`
/// mutantı ilkini reddediyordu.
#[test]
fn handshake_payload_nesting_limit_counts_the_leaf() {
    let chain = |last: usize| {
        let mut src = format!("struct L{last} {{ d : u8 }}\n");
        for i in (0..last).rev() {
            let n = i + 1;
            src.push_str(&format!("struct L{i} {{ n : L{n} }}\n"));
        }
        src.push_str("module M {\n    in clk : clock\n    in x : Handshake<L0>\n}");
        src
    };
    let res = p(&chain(7));
    assert!(res.diagnostics.is_empty(), "{:?}", res.error_codes());
    let leaf = format!("x_data{}_d", "_n".repeat(7));
    let names: Vec<String> = ports(&res, 8).into_iter().map(|(_, n)| n).collect();
    assert!(names.contains(&leaf), "{names:?}");
    let res = p(&chain(8));
    assert_eq!(count_code(&res, "E4010"), 1, "{:?}", res.error_codes());
}

/// Açılımın ilk aşımda durduğunun iş sayımı: `parser::work`'ün
/// `a_diamond_stops_expanding_at_the_first_overflow` ikizi.
#[test]
fn handshake_payload_diamond_is_bounded_by_budget() {
    let mut src = String::from("struct L13 { d : u8 }\n");
    for i in (0..13).rev() {
        let n = i + 1;
        src.push_str(&format!("struct L{i} {{ a : L{n}, b : L{n} }}\n"));
    }
    src.push_str("module M {\n    in clk : clock\n    in x : Handshake<L0>\n}");
    let res = p_guarded(&src);
    assert_eq!(count_code(&res, "E4010"), 1, "{:?}", res.error_codes());
    assert!(ports(&res, 14).len() <= 4096);
}
