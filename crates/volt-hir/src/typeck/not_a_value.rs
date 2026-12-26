//! Değer yerinde değer olmayan bir ad (E2003, #778).
//!
//! Yalın adın tipi adlandırdığı değerin tipidir (type-inference.md §3.2).
//! Enum, struct, tip takma adı, modül, extern modül, fonksiyon, saat alanı
//! ve yerleşik fonksiyon adlarının değeri yoktur. Bu adların tasarımda
//! kendi yerleri vardır (`E::A`, `S { .. }`, `f(..)`, `@D`, örnekleme, tip
//! konumu) ve o yerler ifade olarak tiplenmez: buraya gelen ad bir değer
//! yerindedir. 0.1.25 bu adlara tanısız hata tipi verip adı SV'ye
//! yazıyordu; ad üretilen bir ada eşitse (`X_A`, `X::A`'nın sabiti) çıktı
//! sessizce yanlıştı.
//!
//! Kod E2003'tür: ad tanımlıdır (E1001 değil), türü bu yere uymaz; bir
//! örnek adı değer yerinde aynı kodu alır.

use volt_ast::{Expr, ExprKind, Idx, ItemKind, Port, PortDir, StructDecl, VariantData};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan};

use super::TypeChecker;
use crate::resolve::{DefId, DefKind};

/// Yardım metninde yazılan en çok struct alanı.
const SHOWN_FIELDS: usize = 3;

impl TypeChecker<'_, '_> {
    /// E2003 — değer yerindeki `path` ifadesi değeri olmayan `def`'i
    /// adlandırıyor. Sabit konumunda aynı adı sabit değerlendirici zaten
    /// E2021 ile reddetmiştir; ikinci tanı verilmez.
    pub(super) fn check_names_a_value(&mut self, path: Idx<Expr>, def: DefId) {
        let Some(what) = describe_valueless(self.res.def_kind(def)) else {
            return;
        };
        let ExprKind::Path(written) = &self.ast.exprs[path].kind else {
            return;
        };
        let Some(segment) = written.segments.last() else {
            return;
        };
        let span = segment.span;
        let rejected = |d: &Diagnostic| {
            !d.code.is_warning() && d.primary_span().is_some_and(|s| s.span == span)
        };
        if self.ev.diagnostics.iter().any(rejected) {
            return;
        }
        let name = self.ast.written_name(segment).into_owned();
        let help = self.valueless_help(def, &name);
        let mut diag = Diagnostic::error(
            ErrorCode::E2003,
            lstr!(en: "'{name}' is {what}, not a value"; tr: "'{name}' {what}, değer değil"),
            LabeledSpan::primary(
                span,
                lstr!(en: "a value is expected here"; tr: "burada bir değer bekleniyor"),
            ),
            help,
        );
        // Yerleşiğin kaynakta bildirimi yoktur.
        if self.res.item_of_def.contains_key(&def) {
            diag = diag.with_secondary(
                self.res.defs[def.0 as usize].span,
                lstr!(en: "'{name}' is declared here"; tr: "'{name}' burada bildiriliyor"),
            );
        }
        self.diagnostics.push(diag);
    }

    /// Adın yerine ne yazılacağı.
    fn valueless_help(&self, def: DefId, name: &str) -> String {
        let ast = self.ast;
        let item = self
            .res
            .item_of_def
            .get(&def)
            .map(|&item| &ast.items_arena[item].kind);
        match item {
            Some(ItemKind::Enum(e)) => {
                let plain = e
                    .variants
                    .iter()
                    .find(|v| matches!(v.data, VariantData::Unit));
                match plain {
                    Some(v) => {
                        let variant = &v.name.text;
                        lstr!(en: "write one of its variants, such as '{name}::{variant}'";
                              tr: "varyantlarından birini yazın, ör. '{name}::{variant}'")
                    }
                    None => lstr!(en: "write one of its variants: '{name}::<variant>'";
                                  tr: "varyantlarından birini yazın: '{name}::<varyant>'"),
                }
            }
            Some(ItemKind::Struct(s)) if s.is_port => {
                lstr!(en: "'{name}' groups ports: read one field of a port of this type";
                      tr: "'{name}' portları gruplar: bu tipte bir portun bir alanını okuyun")
            }
            Some(ItemKind::Struct(s)) => {
                let fields = literal_fields(s);
                lstr!(en: "write a struct literal: '{name} {{ {fields} }}'";
                      tr: "bir struct literali yazın: '{name} {{ {fields} }}'")
            }
            Some(ItemKind::TypeAlias(_)) => {
                lstr!(en: "write a signal or a constant of type '{name}'";
                      tr: "'{name}' tipinde bir sinyal ya da sabit yazın")
            }
            Some(ItemKind::Module(m)) => instance_help(name, &m.ports),
            Some(ItemKind::Extern(x)) => instance_help(name, &x.ports),
            Some(ItemKind::Domain(_)) => {
                lstr!(en: "write a signal or a constant; a domain name goes after '@' in a declaration, as in 'in d : u8 @{name}'";
                      tr: "bir sinyal ya da sabit yazın; alan adı bildirimde '@' işaretinden sonra gelir, ör. 'in d : u8 @{name}'")
            }
            Some(ItemKind::Fn(f)) => {
                let params: Vec<&str> = f.params.iter().map(|p| p.name.text.as_str()).collect();
                call_help(name, &params.join(", "))
            }
            // Yerleşik fonksiyon.
            Some(ItemKind::Const(_) | ItemKind::Test(_) | ItemKind::Error) | None => {
                call_help(name, "...")
            }
        }
    }
}

/// `x: ..., y: ...`; uzun struct'ta ilk [`SHOWN_FIELDS`] alan ve `...`.
fn literal_fields(s: &StructDecl) -> String {
    let mut fields: Vec<String> = s
        .fields
        .iter()
        .take(SHOWN_FIELDS)
        .map(|f| format!("{}: ...", f.name.text))
        .collect();
    if s.fields.len() > SHOWN_FIELDS {
        fields.push("...".to_string());
    }
    fields.join(", ")
}

fn call_help(name: &str, args: &str) -> String {
    lstr!(en: "call it with its arguments: '{name}({args})'";
          tr: "argümanlarıyla çağırın: '{name}({args})'")
}

fn instance_help(name: &str, ports: &[Port]) -> String {
    // Düzleştirilmiş bundle alanının düz adı kaynakta yazılmaz.
    let output = ports
        .iter()
        .find(|p| p.direction == PortDir::Out && p.bundle.is_none());
    match output {
        Some(p) => {
            let port = &p.name.text;
            lstr!(en: "read an output of an instance: 'let u = {name} {{ ... }}', then 'u.{port}'";
                  tr: "bir örneğin çıkışını okuyun: 'let u = {name} {{ ... }}', sonra 'u.{port}'")
        }
        None => {
            lstr!(en: "read an output of an instance: 'let u = {name} {{ ... }}', then 'u.<output>'";
                      tr: "bir örneğin çıkışını okuyun: 'let u = {name} {{ ... }}', sonra 'u.<çıkış>'")
        }
    }
}

/// Bu türden bir adın değeri yoksa ne olduğu; değeri olan ya da tanısı
/// başka yerde verilen türlerde `None`.
pub(super) fn describe_valueless(kind: DefKind) -> Option<String> {
    Some(match kind {
        DefKind::Enum => lstr!(en: "an enum"; tr: "bir enum"),
        DefKind::Struct => lstr!(en: "a struct"; tr: "bir struct"),
        DefKind::TypeAlias => lstr!(en: "a type"; tr: "bir tip"),
        DefKind::Module => lstr!(en: "a module"; tr: "bir modül"),
        DefKind::ExternModule => lstr!(en: "an extern module"; tr: "bir extern modül"),
        DefKind::Function => lstr!(en: "a function"; tr: "bir fonksiyon"),
        DefKind::Builtin(_) => {
            lstr!(en: "a built-in function"; tr: "bir yerleşik fonksiyon")
        }
        DefKind::Domain => lstr!(en: "a clock domain"; tr: "bir saat alanı"),
        // Çözülemeyen ad ve içe aktarma tanısını ad çözümlemede aldı.
        DefKind::Error | DefKind::Import => return None,
        // Generic parametre örneklemede literale dönüşür (ADR-0041);
        // örneklenmeyen şablonun gövdesi üretilmez.
        DefKind::GenericParam | DefKind::DomainParam => return None,
        DefKind::EnumVariant { .. }
        | DefKind::Const
        | DefKind::Port { .. }
        | DefKind::Register
        | DefKind::Wire
        | DefKind::Instance
        | DefKind::LocalBinding
        | DefKind::LoopVar
        | DefKind::PatternBinding => return None,
    })
}

/// Bu türden bir adın değeri yok mu (tanısı [`TypeChecker::check_names_a_value`]).
pub(super) fn has_no_value(kind: DefKind) -> bool {
    describe_valueless(kind).is_some()
}

#[cfg(test)]
mod tests {
    use volt_diagnostics::Diagnostic;
    use volt_syntax::{parse, FileId};

    use super::super::testutil::diagnostics;

    /// Değer yerinde sınanan tanımlar ve hepsini taşıyan önek.
    const DEFS: &str = "enum E { A, B }\nstruct S {\n    x : u8\n}\ntype T = u8\n\
        module C {\n    in  a : u8\n    out b : u8\n    b = a\n}\n\
        extern module X {\n    in  d : u8\n    out q : u8\n}\n\
        domain D {\n    clock = posedge\n    reset = sync active_high\n}\n\
        fn f(x : u8, n : u8) -> u8 {\n    x ^ n\n}\n";

    /// Tanım adı ve iletide geçen türü.
    const KINDS: [(&str, &str); 9] = [
        ("E", "an enum"),
        ("S", "a struct"),
        ("T", "a type"),
        ("C", "a module"),
        ("X", "an extern module"),
        ("f", "a function"),
        ("D", "a clock domain"),
        ("clog2", "a built-in function"),
        ("sync", "a built-in function"),
    ];

    fn design(body: &str) -> String {
        format!("{DEFS}module M {{\n    in  clk : clock\n    in  rst : reset\n    in  a : u8\n    out z : u8\n{body}\n}}\n")
    }

    /// `src`'nin sabit değerlendirme ve tip denetimi hataları.
    fn all_errors(src: &str) -> Vec<Diagnostic> {
        let parsed = parse(FileId(0), src);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.error_codes());
        crate::analyze(&parsed.ast)
            .diagnostics
            .into_iter()
            .filter(|d| !d.code.is_warning())
            .collect()
    }

    /// Hatanın birincil konumundaki kaynak metni.
    fn at<'s>(src: &'s str, d: &Diagnostic) -> &'s str {
        let span = d.primary_span().expect("birincil konum").span;
        &src[span.start as usize..span.end as usize]
    }

    #[test]
    fn every_kind_of_definition_without_a_value_is_an_error_at_its_name() {
        for (name, what) in KINDS {
            let src = design(&format!("    z = {name}"));
            let diags: Vec<_> = diagnostics(&src);
            assert_eq!(diags.len(), 1, "{name}: {diags:?}");
            assert_eq!(diags[0].code.as_str(), "E2003", "{name}");
            assert_eq!(diags[0].message, format!("'{name}' is {what}, not a value"));
            assert_eq!(at(&src, &diags[0]), name);
        }
    }

    #[test]
    fn a_value_position_reports_the_name_once_and_nothing_else() {
        let bodies = [
            "    z = a + @",
            "    z = @ & a",
            "    z = ~@",
            "    z = if a == 1 { @ } else { 3 }",
            "    z = if @ { a } else { 3 }",
            "    z = match a { 0 => @, _ => 1 }",
            "    z = match @ { 0 => a, _ => 1 }",
            "    z = @ as u8",
            "    z = @[0] as u8",
            "    z = @[3:0] as u8",
            "    z = if a[@] { a } else { 3 }",
            "    z = @.x",
            "    z = f(@, a)",
            "    let c = C { a: @ }\n    z = c.b",
            "    let k = @\n    z = k",
            "    let k : u8 = @\n    z = k",
            "    reg r : u8 = @\n    on clk {\n        r <= a\n    }\n    z = r",
            "    reg r : u8 = 0\n    on clk {\n        r <= @\n    }\n    z = r",
            "    comb {\n        z = @\n    }",
            "    comb {\n        z = 0\n        if @ {\n            z = a\n        }\n    }",
            "    z = a\n    cover: z == @",
            "    z = a\n    cover: prev(@) == a",
            "    reg r : u8 = 1 + @\n    on clk {\n        r <= a\n    }\n    z = r",
            "    z = zext(@)",
        ];
        let mut wrong = Vec::new();
        for (name, _) in KINDS {
            for body in bodies {
                let src = design(&body.replace('@', name));
                let found: Vec<_> = all_errors(&src)
                    .iter()
                    .map(|d| (d.code.as_str(), at(&src, d).to_string(), d.message.clone()))
                    .collect();
                let as_expected = match found.as_slice() {
                    [(code, place, _)] => *code == "E2003" && place == name,
                    _ => false,
                };
                if !as_expected {
                    wrong.push((name, body, found));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_constant_position_keeps_its_one_diagnostic() {
        // Sabit değerlendirici bu adları zaten E2021 ile reddediyor.
        for (name, _) in KINDS {
            for src in [
                format!("{DEFS}const K : u8 = {name}\n"),
                format!("{DEFS}enum V : bits<4> {{ Q = {name} }}\n"),
                design(&format!("    wire w : uint<{name}>\n    w = a\n    z = w")),
            ] {
                let errors = all_errors(&src);
                assert_eq!(errors.len(), 1, "{src}\n{errors:#?}");
                assert_eq!(errors[0].code.as_str(), "E2021", "{src}");
            }
        }
    }

    #[test]
    fn the_help_shows_what_to_write_instead() {
        for (name, help) in [
            ("E", "write one of its variants, such as 'E::A'"),
            ("S", "write a struct literal: 'S { x: ... }'"),
            (
                "T",
                "write a signal or a constant of type 'T'",
            ),
            (
                "C",
                "read an output of an instance: 'let u = C { ... }', then 'u.b'",
            ),
            (
                "X",
                "read an output of an instance: 'let u = X { ... }', then 'u.q'",
            ),
            ("f", "call it with its arguments: 'f(x, n)'"),
            (
                "D",
                "write a signal or a constant; a domain name goes after '@' in a declaration, as in 'in d : u8 @D'",
            ),
            ("clog2", "call it with its arguments: 'clog2(...)'"),
        ] {
            let diags = diagnostics(&design(&format!("    z = {name}")));
            assert_eq!(diags[0].help.as_deref(), Some(help), "{name}");
        }
    }

    #[test]
    fn the_help_follows_the_shape_of_the_declaration() {
        for (item, name, help) in [
            (
                "enum P { Data(u8), Empty }",
                "P",
                "write one of its variants, such as 'P::Empty'",
            ),
            (
                "enum P { Data(u8) }",
                "P",
                "write one of its variants: 'P::<variant>'",
            ),
            (
                "struct P {\n    a : u8\n    b : u8\n    c : u8\n}",
                "P",
                "write a struct literal: 'P { a: ..., b: ..., c: ... }'",
            ),
            (
                "struct P {\n    a : u8\n    b : u8\n    c : u8\n    d : u8\n}",
                "P",
                "write a struct literal: 'P { a: ..., b: ..., c: ..., ... }'",
            ),
            (
                "struct port P {\n    out a : u8\n}",
                "P",
                "'P' groups ports: read one field of a port of this type",
            ),
            (
                "module P {\n    in  a : u8\n    cover: a == 1\n}",
                "P",
                "read an output of an instance: 'let u = P { ... }', then 'u.<output>'",
            ),
            (
                "struct port B {\n    out x : u8\n}\nmodule P {\n    in  a : u8\n    out b : B\n    out c : u8\n    b.x = a\n    c = a\n}",
                "P",
                "read an output of an instance: 'let u = P { ... }', then 'u.c'",
            ),
            (
                "fn p() -> u8 {\n    7\n}",
                "p",
                "call it with its arguments: 'p()'",
            ),
        ] {
            let src = format!("{item}\nmodule M {{\n    out z : u8\n    z = {name}\n}}\n");
            let errors = all_errors(&src);
            let help_of = |d: &Diagnostic| d.help.clone().unwrap_or_default();
            assert!(
                errors.iter().any(|d| help_of(d) == help),
                "{item}\n{errors:#?}"
            );
        }
    }

    #[test]
    fn an_error_at_another_place_does_not_hide_this_one() {
        let src = format!("const K : u8 = E\n{}", design("    z = E"));
        let errors = all_errors(&src);
        let codes: Vec<_> = errors.iter().map(|d| d.code.as_str()).collect();
        assert_eq!(codes, ["E2021", "E2003"], "{errors:#?}");
    }

    #[test]
    fn a_declared_name_is_shown_where_it_is_declared_and_a_builtin_is_not() {
        let secondary = |name: &str| {
            let src = design(&format!("    z = {name}"));
            let d = diagnostics(&src).remove(0);
            d.spans
                .iter()
                .filter(|s| !s.primary)
                .map(|s| (s.span.start as usize, s.label.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            secondary("E"),
            [(
                DEFS.find("E {").expect("E"),
                "'E' is declared here".to_string()
            )]
        );
        assert_eq!(secondary("clog2"), []);
    }

    #[test]
    fn a_name_in_an_unrolled_or_repeated_body_is_an_error_per_place_in_the_source() {
        let src = design(
            "    reg r : u8 = 0\n    on clk {\n        for i in 0..4 {\n            r[i] <= E\n        }\n    }\n    z = r",
        );
        assert_eq!(all_errors(&src).len(), 1);
    }
}
