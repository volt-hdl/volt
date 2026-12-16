//! `sync()`/`sync3()` köprüsünün adı: `sync_<kaynak>_stage<i>`.
//!
//! Kaynak modülün bir sinyaliyse ad sinyalindir ve modülde tektir. Takma
//! adla içe aktarılan sabit (`use other::X as J`) gerçek adıyla anılır
//! (ADR-0181) ve `X` adlı bir sinyal onunla birlikte `sync()`'ten
//! geçebilir: iki ayrı kaynağın köprüleri aynı adı almamalıdır. Sinyal adını
//! korur, sabitin köprüsü `X_2`, `X_3` olur (sv-mapping.md §19'un eki).
//!
//! Üretici (register'lar) ve kısıt modeli (hücre desenleri) adı buradan
//! okur: ayrı hesaplasalar SDC'de var olmayan bir hücre yazardı.

use std::collections::{HashMap, HashSet};

use crate::{Expr, ExprKind, Idx, ModuleDecl, SourceFile, StmtKind};

/// Bir modülde takma adla yazılmış `sync()` kaynaklarının köprü adları.
#[derive(Debug, Clone, Default)]
pub struct SyncNames {
    /// Yazılan ad → köprünün adındaki kaynak.
    aliased: HashMap<String, String>,
}

impl SyncNames {
    /// `cells`: bir sinyalin SV adları (struct'ta yaprak başına bir ad).
    pub fn of_module(
        ast: &SourceFile,
        m: &ModuleDecl,
        cells: impl Fn(&str) -> Vec<String>,
    ) -> Self {
        let sources = sources(ast, m);
        let signals = sources.iter().filter_map(|&e| ast.local_name(e));
        let mut taken: HashSet<String> = signals.flat_map(cells).collect();
        let mut aliased = HashMap::new();
        for e in sources {
            let Some((written, real)) = aliased_source(ast, e) else {
                continue;
            };
            // Aynı adın ikinci `sync()`'i sinyaldeki gibi E1003'tür.
            if aliased.contains_key(&written) {
                continue;
            }
            // Alınmış ad sayısından bir fazla aday her zaman yeter.
            let suffixed = (2..).map(|n| format!("{real}_{n}"));
            let name = std::iter::once(real.to_string())
                .chain(suffixed)
                .take(taken.len() + 1)
                .find(|name| !taken.contains(name))
                .unwrap_or_default();
            taken.insert(name.clone());
            aliased.insert(written, name);
        }
        SyncNames { aliased }
    }

    /// `sync()` kaynağının köprü adındaki yazımı; tek parçalı yol değilse
    /// `None`. Struct sinyalinin yaprak adını çağıran üretir.
    pub fn source<'n>(&'n self, ast: &'n SourceFile, e: Idx<Expr>) -> Option<&'n str> {
        match aliased_source(ast, e) {
            Some((written, _)) => self.aliased.get(&written).map(String::as_str),
            None => ast.path_name(e),
        }
    }
}

/// Takma adla bağlanmış yolun (yazılan adı, gerçek adı).
fn aliased_source(ast: &SourceFile, e: Idx<Expr>) -> Option<(String, &str)> {
    let ExprKind::Path(p) = &ast.exprs[e].kind else {
        return None;
    };
    let [name] = p.segments.as_slice() else {
        return None;
    };
    let written = ast.import_aliases.written(name)?.into_owned();
    Some((written, name.text.as_str()))
}

/// Modülün `sync()`/`sync3()` çağrılarının kaynakları, kaynak sırasıyla:
/// çağrı bir atamanın ya da modül düzeyi bir `let`'in bütün değeridir
/// (ADR-0090 §3).
fn sources(ast: &SourceFile, m: &ModuleDecl) -> Vec<Idx<Expr>> {
    let value = |kind: &StmtKind| match kind {
        StmtKind::Assign(a) => Some(a.rhs),
        StmtKind::Let(l) => Some(l.value),
        StmtKind::Reg(_)
        | StmtKind::Wire(_)
        | StmtKind::Instance(_)
        | StmtKind::On(_)
        | StmtKind::Comb(_)
        | StmtKind::For(_)
        | StmtKind::Expr(_)
        | StmtKind::Error => None,
    };
    let values = m.body.iter().filter_map(|&s| value(&ast.stmts[s].kind));
    values
        .filter_map(|v| match &ast.exprs[v].kind {
            ExprKind::Call { callee, args }
                if matches!(ast.local_name(*callee), Some("sync" | "sync3")) =>
            {
                args.first().copied()
            }
            _ => None,
        })
        .collect()
}
