//! Açılım kopyaları parser'ın yan tablolarını taşır (#212).
//!
//! Modül düzeyi `for` (ADR-0056) ve generic modül (ADR-0041) gövdeyi
//! klonlar; şablonun düğümleri tasarımdan çıkar. Parser'ın bir düğüme
//! bağladığı her yan tablo kaydı (`delay<K>`, `Delayed<T, N>`,
//! `declassify`, blok içi generic örnekleme, pipeline sabitlemesi)
//! klonda da bulunmalı: yoksa klon o bilgiyi kaybeder (#212: kopyada
//! `declassify` düştü, public çıkışa E3009 verildi).
//!
//! `every_side_table_is_listed` tabloları alan alan (`..` olmadan)
//! açar: yeni bir yan tablo eklenince bu dosya derlenmez ve tablo
//! aşağıdaki kopyalama sınamasına eklenir (sonraki tablo da unutulmasın).

use volt_ast::local_names::written_name;
use volt_ast::{BlockStmt, GenerateInfo, SourceFile, TimingInfo, TrustInfo};
use volt_syntax::{parse, FileId};

fn parsed(src: &str) -> SourceFile {
    let r = parse(FileId(0), src);
    assert!(r.diagnostics.is_empty(), "{:?}", r.error_codes());
    r.ast
}

/// Parser'ın düğüm anahtarlı yan tabloları ve açılımın kendi yazdıkları.
/// Yeni alan bu eşlemeyi bozar: `Parser` ise `copied` sınamasına bir
/// kaynak ekleyin; açılımın kendi tablosuysa nedenini yazın.
#[test]
fn every_side_table_is_listed() {
    let ast = parsed("module M {\n    in a : u8\n    out b : u8\n    b = a\n}\n");
    let SourceFile {
        packages: _,
        uses: _,
        items: _,
        items_arena: _,
        exprs: _,
        stmts: _,
        types: _,
        patterns: _,
        blocks: _,
        timing:
            TimingInfo {
                // Parser: `Delayed<T, N>` → `delayed_types_are_copied`.
                delayed_types: _,
                // Parser: `delay<K>(x)` → `delay_exprs_are_copied`.
                delay_exprs: _,
                // Pipeline desugar'ı (ad span'i anahtarlı): `pinned_lets_are_copied`.
                pinned: _,
            },
        // Parser: `declassify(e, "r")` → `declassify_is_copied_and_the_template_dropped`.
        trust: TrustInfo { declassify: _ },
        generate:
            GenerateInfo {
                // Açılımın kendisi yazar (yineleme kaydı), kopyalanmaz.
                iterations: _,
                // Parser: blok içi `let w = W<8> { .. }` → `block_generic_args_are_copied`.
                block_generic_args: _,
                // Açılımın kendisi yazar (yeniden adlandırma).
                source_names: _,
                // Monomorfizasyonun kendisi yazar.
                mono_generics: _,
                // Monomorfizasyonun kendisi yazar (`Cloner::subst_generic`).
                generic_literals: _,
                // Monomorfizasyonun kendisi yazar (`Mono::clone_template`,
                // `Mono::record_arg_sites`).
                mono_params: _,
                // Açılımın kendisi yazar; iç içe döngüde dışınki klona geçer.
                loop_literals: _,
                // Parser: `dq.drive(v)`'nin hedefi. Span `ctx`'siz tutulur,
                // klon aynı kaydı bulur, kopya gerekmez:
                // `a_drive_target_is_known_in_a_monomorph`.
                synthetic_targets: _,
            },
        // Dosya görünürlüğü: düğüm anahtarı yok.
        file_scopes: _,
        // Takma adlı kullanımlar: aralık `ctx`'siz aranır (klonun aralığı
        // kaynağınkidir), kopya gerekmez.
        import_aliases: _,
        // Kısayol adları: aralık `ctx`'siz karşılaştırılır (klonun aralığı
        // kaynağınkidir, `volt_hir` shorthand), kopya gerekmez.
        shorthands: _,
    } = &ast;
}

/// Bir span'in açılım bağlamı: 0 elle yazılmış kaynak, değilse bir
/// yineleme ya da monomorf klon.
fn copies(ctxs: impl Iterator<Item = u16>) -> usize {
    ctxs.filter(|&c| c != 0).count()
}

const FOR_AND_GENERIC: &str = "\
domain Sec { clock = posedge, reset = sync active_high, trust_level = secret }
domain Pub { clock = posedge, reset = sync active_high, trust_level = public }
module G<const N: u32> {
    in  key : u8 @Sec
    out dbg : bool @Pub
    dbg = declassify(key != 0, \"presence\")
}
module M {
    in  key : [u8; 2] @Sec
    out dbg : [bool; 2] @Pub
    out one : bool @Pub
    for i in 0..2 {
        dbg[i] = declassify(key[i] != 0, \"presence\")
    }
    let g = G<4> { key: key[0] }
    one = g.dbg
}
";

#[test]
fn declassify_is_copied_and_the_template_dropped() {
    let ast = parsed(FOR_AND_GENERIC);
    let ctxs: Vec<u16> = ast
        .trust
        .declassify
        .keys()
        .map(|&e| ast.exprs[e].span.ctx)
        .collect();
    // İki yineleme + bir monomorf klon; şablonların kaydı (ctx 0) kalmaz:
    // onların düğümleri tasarımda yok, W3008'i kopyalar verir.
    assert_eq!(copies(ctxs.iter().copied()), 3, "{ctxs:?}");
    assert_eq!(ctxs.len(), 3, "{ctxs:?}");
    for (&e, site) in &ast.trust.declassify {
        let ctx = ast.exprs[e].span.ctx;
        assert_eq!(site.span.ctx, ctx, "kaydın span'i klonun bağlamını taşır");
        assert_eq!(site.reason_span.ctx, ctx);
        assert_eq!(site.reason, "presence");
    }
}

#[test]
fn declassify_in_a_nested_for_is_copied_once_per_iteration() {
    let ast = parsed(
        "module M {\n    in  key : [[u8; 2]; 3]\n    out dbg : [[bool; 2]; 3]\n    for i in 0..3 {\n        for j in 0..2 {\n            dbg[i][j] = declassify(key[i][j] != 0, \"presence\")\n        }\n    }\n}\n",
    );
    let ctxs: Vec<u16> = ast
        .trust
        .declassify
        .keys()
        .map(|&e| ast.exprs[e].span.ctx)
        .collect();
    // 3 × 2 iç yineleme; dış yinelemenin ara kopyası da şablondur.
    assert_eq!(ctxs.len(), 6, "{ctxs:?}");
    assert_eq!(copies(ctxs.into_iter()), 6);
}

#[test]
fn a_declassify_outside_any_expansion_is_kept() {
    let ast = parsed(
        "module M {\n    in  key : u8\n    out dbg : bool\n    dbg = declassify(key != 0, \"presence\")\n}\n",
    );
    assert_eq!(ast.trust.declassify.len(), 1);
}

#[test]
fn delay_exprs_are_copied() {
    let ast = parsed(
        "module G<const N: u32> {\n    in  clk : clock\n    in  d : u32\n    out q : u32\n    reg s1 : u32 = 0\n    on clk { s1 <= d }\n    q = delay<1>(s1)\n}\nmodule M {\n    in  clk : clock\n    in  d : [u32; 2]\n    out q : [u32; 2]\n    out r : u32\n    reg s : [u32; 2] = [0; 2]\n    on clk { s <= d }\n    for i in 0..2 {\n        q[i] = delay<1>(s[i])\n    }\n    let g = G<1> { clk: clk, d: d[0] }\n    r = g.q\n}\n",
    );
    let ctxs = ast
        .timing
        .delay_exprs
        .keys()
        .map(|&e| ast.exprs[e].span.ctx);
    assert_eq!(copies(ctxs), 3);
}

#[test]
fn delayed_types_are_copied() {
    let ast = parsed(
        "module G<const N: u32> {\n    in  clk : clock\n    in  d : u32\n    out q : u32\n    reg s1 : Delayed<u32, 1> = 0\n    on clk { s1 <= d }\n    q = s1\n}\nmodule M {\n    in  clk : clock\n    in  d : u32\n    out q : u32\n    let g = G<1> { clk: clk, d: d }\n    q = g.q\n}\n",
    );
    let ctxs = ast
        .timing
        .delayed_types
        .keys()
        .map(|&t| ast.types[t].span.ctx);
    assert_eq!(copies(ctxs), 1);
}

/// Blok yereli `dq_oe`, `dq.drive(v)`'nin yazdığı register'ın adını taşır
/// (ADR-0051). Elle yazılan modülde de iki monomorfta da atamanın hedefi
/// register'dır; yerel onu yakalamaz (#154).
#[test]
fn a_drive_target_is_known_in_a_monomorph() {
    let ast = parsed(
        "module G<const N: u32> {\n    in  clk : clock\n    in  no : bool\n    in  v : uint<N>\n    out q : uint<N>\n    inout dq : uint<N>\n    reg r : uint<N> = 0\n    on clk {\n        let dq_oe : bool = no\n        if dq_oe { r <= v }\n        dq.drive(v)\n    }\n    q = r\n}\nmodule P {\n    in  clk : clock\n    in  no : bool\n    in  v : u8\n    inout dq : u8\n    inout da : u8\n    inout db : uint<4>\n    out q : u8\n    out q4 : uint<4>\n    reg r : u8 = 0\n    on clk {\n        let dq_oe : bool = no\n        if dq_oe { r <= v }\n        dq.drive(v)\n    }\n    let a = G<8> { clk, no, v, dq: da }\n    let b = G<4> { clk, no, v: v as uint<4>, dq: db }\n    q = a.q ^ r\n    q4 = b.q\n}\n",
    );
    let mut enables = 0;
    for (_, b) in ast.blocks.iter_idx() {
        let local = b.stmts.iter().find_map(|s| match s {
            BlockStmt::Let(l) => Some(l.name.text.as_str()),
            _ => None,
        });
        let Some(local) = local else { continue };
        assert_eq!(written_name(local), "dq_oe");
        if local == "dq_oe" {
            continue; // `G`'nin şablonu: tasarımda yok, açılmaz
        }
        for s in &b.stmts {
            if let BlockStmt::NonBlockAssign { lhs, .. } = s {
                assert_ne!(lhs.base.text, local, "hedef yereli gösteriyor");
                enables += usize::from(lhs.base.text == "dq_oe");
            }
        }
    }
    // P ve iki monomorf.
    assert_eq!(enables, 3);
}

#[test]
fn block_generic_args_are_copied() {
    // Blok içi örnekleme iç içe döngüde iki kez klonlanır: dış yinelemenin
    // kopyası (ctx ≠ 0) iç döngünün şablonudur; iç yinelemenin kopyası
    // modül düzeyine kaldırılınca kaydı `InstanceDecl::generic_args`a
    // taşınır.
    let ast = parsed(
        "module W<const N: u32> {\n    in  a : u8\n    out y : u8\n    y = a\n}\nmodule M {\n    in  a : [[u8; 2]; 2]\n    out y : [[u8; 2]; 2]\n    for i in 0..2 {\n        for j in 0..2 {\n            let w = W<8> { a: a[i][j] }\n            y[i][j] = w.y\n        }\n    }\n}\n",
    );
    let ctxs: Vec<u16> = ast
        .generate
        .block_generic_args
        .keys()
        .map(|&e| ast.exprs[e].span.ctx)
        .collect();
    assert_eq!(copies(ctxs.iter().copied()), 2, "{ctxs:?}");
}

#[test]
fn pinned_lets_have_no_expansion_path_today() {
    // Pipeline desugar'ı (ADR-0038) `stage(...)` okuyan modül düzeyi
    // `let`'i sabitler (ad span'i anahtarlı). Bugün hiçbir açılım
    // sabitlenmiş bir adı klonlamaz: pipeline generic parametre almaz ve
    // gövdedeki `for`un `let`'i sabitlenmez. `Cloner::tag_name` yine de
    // kopyalar; bu değişirse (ctx ≠ 0 kayıt) kopyanın sınaması buraya
    // yazılır.
    let ast = parsed(
        "pipeline(2) P {\n    in  clk : clock\n    in  d : u8\n    out q : [u8; 2]\n    out r : u8\n    stage A {\n        let x : u8 = d\n    }\n    stage B {\n        let y : u8 = x\n    }\n    let t : u8 = stage(B).y\n    r = t\n    for i in 0..2 {\n        let u : u8 = stage(B).y\n        q[i] = u\n    }\n}\n",
    );
    let ctxs: Vec<u16> = ast.timing.pinned.keys().map(|s| s.ctx).collect();
    assert_eq!(ctxs, vec![0], "{ctxs:?}");
}
