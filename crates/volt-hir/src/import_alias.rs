//! Takma adlı değer, fn ve saat alanı adlarının gerçek öğeye bağlanması
//! (#161, ADR-0181).
//!
//! `use a::X as J` yerel adı değiştirir, öğe aynıdır (name-resolution.md
//! §3.3). Yalnız kök öğe adlandırabilen konumları ayrıştırıcı bağlar
//! (`volt_syntax` `import_alias`). Tek parçalı değer yolu ve `@Alan` bir
//! yereli ya da saat portunu da adlandırabilir; hangisi olduğunu ad çözücü
//! bilir, burada onun sonucu uygulanır ve ikinci bir kapsam gezgini
//! gerekmez. Takma adlar birimin tek tablosundan okunur
//! (`SourceFile::import_aliases`), yeniden hesaplanmaz.
//!
//! Birim yükleyicisi çağırır: sonraki her geçit (tip denetimi, kısıtlar,
//! üretici, test kardeşi, LSP) bağlanmış AST'yi görür.

use volt_ast::visibility::AliasTable;
use volt_ast::{ExprKind, ItemKind, Name, SourceFile, TypeRefKind};

use crate::resolve::{resolve_unit, ResolveResult};

/// Birimin kalan takma adlı kullanımlarını bağlar; takma ad yoksa bir şey
/// yapmaz.
pub(crate) fn bind_resolved_names(ast: &mut SourceFile) {
    if ast.import_aliases.is_empty() {
        return;
    }
    let Some(scopes) = &ast.file_scopes else {
        return;
    };
    let res = resolve_unit(ast, scopes);
    let mut b = Binder {
        table: std::mem::take(&mut ast.import_aliases),
        res: &res,
    };
    b.values(ast);
    b.types(ast);
    b.item_domains(ast);
    ast.import_aliases = b.table;
}

struct Binder<'a> {
    table: AliasTable,
    res: &'a ResolveResult,
}

impl Binder<'_> {
    /// Çözücü adı takma adın öğesine bağladıysa bağlar. Aynı adı taşıyan
    /// yerelin tanımı takma adı (`J`) taşır, öğenin tanımı gerçek adı (`X`).
    fn name(&mut self, name: &mut Name) {
        let Some(def) = self.res.use_spans.get(&name.span) else {
            return;
        };
        let def = &self.res.defs[def.0 as usize];
        if self.table.real(name.span.file, &name.text) == Some(def.name.as_str()) {
            self.table.bind(name);
        }
    }

    fn domain(&mut self, domain: &mut Option<Name>) {
        if let Some(name) = domain {
            self.name(name);
        }
    }

    /// Tek parçalı değer yolları: const, fn çağrısı, desendeki sabit.
    fn values(&mut self, ast: &mut SourceFile) {
        let all: Vec<_> = ast.exprs.iter_idx().map(|(i, _)| i).collect();
        for i in all {
            if let ExprKind::Path(path) = &mut ast.exprs[i].kind {
                if let [name] = path.segments.as_mut_slice() {
                    self.name(name);
                }
            }
        }
    }

    /// Generic argüman konumundaki çıplak ad (`Handshake<Q>`): ayrıştırıcı
    /// const ile tipi ayıramadığından ona dokunmaz.
    fn types(&mut self, ast: &mut SourceFile) {
        let all: Vec<_> = ast.types.iter_idx().map(|(i, _)| i).collect();
        for i in all {
            if let TypeRefKind::Path { path, .. } = &mut ast.types[i].kind {
                if let [name] = path.segments.as_mut_slice() {
                    self.name(name);
                }
            }
        }
    }

    /// Öğelerin `@Alan` notları. Gövde bildirimlerininki (`reg r : T @F`)
    /// yazıldığı gibi kalır: alanını geçitler metninden değil, çözücünün
    /// sonucundan (`use_spans`) okur.
    fn item_domains(&mut self, ast: &mut SourceFile) {
        for &i in &ast.items {
            match &mut ast.items_arena[i].kind {
                ItemKind::Module(m) => {
                    for p in &mut m.ports {
                        self.domain(&mut p.domain);
                    }
                }
                ItemKind::Extern(x) => {
                    for p in &mut x.ports {
                        self.domain(&mut p.domain);
                    }
                }
                ItemKind::Struct(s) => {
                    for f in &mut s.fields {
                        self.domain(&mut f.domain);
                    }
                }
                ItemKind::Domain(_)
                | ItemKind::Fn(_)
                | ItemKind::Enum(_)
                | ItemKind::Const(_)
                | ItemKind::TypeAlias(_)
                | ItemKind::Test(_)
                | ItemKind::Error => {}
            }
        }
    }
}
