//! Kısıt hedeflerinin hücre adı tablosu (ADR-0154, #219, #511).
//!
//! Kısıt dosyası bir register'ı hücre adıyla seçer: `get_cells {<ad>_reg*}`
//! (Vivado / Design Compiler geleneği, ADR-0054). `<ad>` üretilen SV'deki
//! sinyalin adıdır; struct tipli sinyal SV'de alan başına bir sinyaldir
//! (ADR-0077 Karar 5). [`signal_cells`] register'dan SV sinyal adlarına
//! giden kuralın tek yeridir: nitelik uçları (`walk::endpoint`) ve `sync()`
//! köprüleri (`walk::sync_bridges`) onu çağırır; yaprak adını sv-emit'in
//! struct indirgemesiyle aynı fonksiyondan alır
//! (`volt_ast::struct_layout::leaf_signal`).
//!
//! Modülün flop tablosu ([`CellTable`]) kullanıcı register'larını (struct
//! alanlarıyla), modelin ürettiği senkronizör ve reset zinciri
//! register'larını, yerleşik primitif örneklerini ve kullanıcı modülü
//! örneklerini (ADR-0189) tutar. Bir niteliğin, bir `sync()` köprüsünün
//! aşamalarının, yerleşik bir CDC primitifinin `-to` ve ASYNC_REG
//! hücrelerinin ya da bir reset zincirinin aşamalarının (ADR-0189)
//! `<ad>_reg*` deseni tablodaki başka bir flop'un hücresini (`<öteki>_reg…`)
//! ya da bir örnek hücresini de seçiyorsa E0017
//! ([`CellTable::diagnostics`]): kısıt o hücreye de uygulanırdı.
//!
//! Üretilen adlar ([`generated_flop`]) sv-emit'in adlandırmasının kısıt
//! modelindeki kopyasıdır (`try_emit_sync_bridge`, `reset_sync`,
//! `builtin_prim`): sv-emit volt-hir'e bağlı değildir (ADR-0136). Kopyanın
//! çağıranları ADR-0137 izin listesindedir
//! (`signal_class_callers_tests::ALLOWED_CELLS`); ayrışmayı
//! `sdc_emit_tests`'in hücre adı testi yakalar; tek kaynak B2'de (RTL IR).
//!
//! Yerleşik primitif örneği `i`'nin her flop'u `i_<ad>`'dır ve `<ad>` "reg"
//! içermez (`constraint_target_tests` üretilen SV'den denetler); bu yüzden
//! `c_reg*` deseni bir primitif flop'unu ancak örnek adı `c_reg` ile
//! başlıyorsa seçer. Durumsuz `PriorityArbiter` flop üretmez.

use volt_ast::builtin::BuiltinPrim;
use volt_ast::struct_signals::{ModuleSignals, StructTypes};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};
use volt_span::Span;

/// `sync()` köprüsünün register'larının öneki (sv-emit `try_emit_sync_bridge`).
pub(super) const SYNC_PREFIX: &str = "sync_";
/// Ham reset bırakma zincirinin öneki (sv-emit `reset_sync`).
pub(super) const RESET_PREFIX: &str = "rst_sync_";

/// Yeniden adlandırma önerisinde `_reg`'in yerine denenen parçalar.
const RENAMES: [&str; 4] = ["_r", "_q", "_d", "_n"];

/// Bir sinyalin bir SV sinyali: ad ve struct alanıysa alanın noktalı yolu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SignalCell {
    pub name: String,
    pub field: Option<String>,
}

/// Bir modül sinyalinin SV sinyalleri — register'dan hücre adlarına giden
/// kuralın tek yeri (ADR-0154): struct tipliyse yaprak başına bir ad
/// (`p` → `p_a`, `p_i_x`; `volt_ast::struct_layout::Leaf::signal`), değilse
/// kendi adı. Kısıt dosyası her ada `_reg*` ekler.
pub(super) fn signal_cells(
    types: &StructTypes,
    signals: &ModuleSignals,
    name: &str,
) -> Vec<SignalCell> {
    match signals.sigs.get(name).and_then(|s| types.layout(s)) {
        Some(layout) => layout
            .leaves
            .iter()
            .map(|l| SignalCell {
                name: l.signal(name),
                field: Some(l.dotted()),
            })
            .collect(),
        None => vec![SignalCell {
            name: name.to_string(),
            field: None,
        }],
    }
}

/// sv-emit'in ürettiği bir flop.
#[derive(Debug, Clone, Copy)]
pub(super) enum Generated<'a> {
    /// `sync()` köprüsünün `i`. aşaması: `sync_<kaynak>_stage<i>`.
    SyncStage(&'a str, usize),
    /// Başka alandan gelen port kaynağının yakalama register'ı: `sync_<kaynak>_src`.
    SyncCapture(&'a str),
    /// Ham reset bırakma zincirinin `i`. aşaması: `rst_sync_<saat>_stage<i>`.
    ResetStage(&'a str, usize),
    /// Yerleşik primitif örneğinin register'ı: `<örnek>_<ad>`.
    Prim(&'a str, &'a str),
}

/// sv-emit'in flop adlandırmasının kopyası (ADR-0154; çağıranları ADR-0137
/// izin listesinde, B2'ye kadar).
pub(super) fn generated_flop(g: Generated<'_>) -> String {
    match g {
        Generated::SyncStage(src, i) => format!("{SYNC_PREFIX}{src}_stage{i}"),
        Generated::SyncCapture(src) => format!("{SYNC_PREFIX}{src}_src"),
        Generated::ResetStage(clock, i) => format!("{RESET_PREFIX}{clock}_stage{i}"),
        Generated::Prim(inst, reg) => format!("{inst}_{reg}"),
    }
}

/// Bir hücre adının kaynaktaki sahibi.
#[derive(Debug, Clone)]
pub(super) enum OwnerKind {
    /// Kullanıcı register'ı; struct alanıysa alanın noktalı yolu.
    Reg(Option<String>),
    /// `sync()` köprüsü (sahibin adı köprünün kaynağı).
    Sync,
    /// Ham reset bırakma zinciri (sahibin adı saat portu).
    Reset,
    /// Yerleşik primitif örneği (tür adı).
    Prim(&'static str),
    /// Kullanıcı modülü ya da `extern` örneği (modül adı): hücresi örneğin
    /// adıdır (ADR-0189).
    Inst(String),
}

/// Yeniden adlandırılabilecek ad, tanının göstereceği konum ve tür.
#[derive(Debug, Clone)]
pub(super) struct Owner {
    pub name: String,
    pub span: Span,
    pub kind: OwnerKind,
}

/// Hücre adı `pre + ad + post` (`sync_` + `x` + `_stage0`): yeniden
/// adlandırma denemesi yalnız adı değiştirir.
#[derive(Debug, Clone)]
struct Cell {
    pre: String,
    name: String,
    post: String,
}

impl Cell {
    /// `cell`, `pre` ve `name` ile başlar.
    fn split(pre: &str, name: &str, cell: &str) -> Cell {
        let head = format!("{pre}{name}");
        debug_assert!(cell.starts_with(&head), "{cell} {head}");
        Cell {
            pre: pre.to_string(),
            name: name.to_string(),
            post: cell.get(head.len()..).unwrap_or_default().to_string(),
        }
    }

    fn text(&self, rename: Option<(&str, &str)>) -> String {
        let name = match rename {
            Some((old, new)) if old == self.name => new,
            _ => self.name.as_str(),
        };
        format!("{}{name}{}", self.pre, self.post)
    }
}

struct Flop {
    cell: Cell,
    owner: Owner,
}

impl Flop {
    /// `prefix` (`<desen tabanı>_reg`) ile başlayan bir hücresi var mı.
    fn selected_by(&self, prefix: &str, rename: Option<(&str, &str)>) -> bool {
        let cell = self.cell.text(rename);
        match self.owner.kind {
            // Yerleşik örneğin her flop'u `<örnek>_<ad>`, `<ad>` "reg"
            // içermez; kullanıcı örneğinin hücresi adının kendisidir.
            OwnerKind::Prim(_) | OwnerKind::Inst(_) => cell.starts_with(prefix),
            OwnerKind::Reg(_) | OwnerKind::Sync | OwnerKind::Reset => {
                format!("{cell}_reg").starts_with(prefix)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UseKind {
    /// Bir niteliğin bir ucu (`@timing(max_delay)`, `@false_path`, `@multicycle`).
    Attr,
    /// Bir `sync()` köprüsünün aşamaları (ilk aşamaya giden yol ve ASYNC_REG).
    Sync,
    /// Yerleşik CDC primitifi örneğinin geçiş `-to` hücreleri ve ASYNC_REG
    /// listesi (tür adı; ADR-0189). `-from` hücreleri denetlenmez.
    Prim(&'static str),
    /// Ham reset bırakma zincirinin aşamaları (XDC'de ASYNC_REG; ADR-0189).
    Reset,
}

/// Bir desen kullanımı: aynı kısıtta birlikte adlandırılan hücreler.
struct Use {
    kind: UseKind,
    span: Span,
    cells: Vec<Cell>,
}

/// Bir modülün flop tablosu ve desen kullanımları (yalnız modülün kendi
/// yürüyüşünde doldurulur; alt modül kendi yürüyüşünde denetlenir).
#[derive(Default)]
pub(super) struct CellTable {
    flops: Vec<Flop>,
    uses: Vec<Use>,
}

/// (kullanım, desen tabanı, flop) dizinleri.
struct Collision {
    use_idx: usize,
    base: String,
    flop: usize,
}

impl CellTable {
    /// Kullanıcı register'ı: [`signal_cells`]'in her adı bir flop.
    pub(super) fn reg(&mut self, name: &str, span: Span, cells: &[SignalCell]) {
        for c in cells {
            self.flops.push(Flop {
                cell: Cell::split("", name, &c.name),
                owner: Owner {
                    name: name.to_string(),
                    span,
                    kind: OwnerKind::Reg(c.field.clone()),
                },
            });
        }
    }

    /// Üretilen flop; hücre adı `pre` + sahibin adıyla başlar.
    pub(super) fn generated(&mut self, pre: &str, cell: &str, owner: Owner) {
        self.flops.push(Flop {
            cell: Cell::split(pre, &owner.name, cell),
            owner,
        });
    }

    /// Kullanıcı modülü ya da `extern` örneği: hücresi örneğin adıdır
    /// (ADR-0189).
    pub(super) fn inst(&mut self, name: &str, span: Span, module: &str) {
        self.flops.push(Flop {
            cell: Cell::split("", name, name),
            owner: Owner {
                name: name.to_string(),
                span,
                kind: OwnerKind::Inst(module.to_string()),
            },
        });
    }

    /// Flop üreten yerleşik primitif örneği.
    pub(super) fn prim(&mut self, prim: BuiltinPrim, name: &str, span: Span) {
        if prim == BuiltinPrim::PriorityArbiter {
            return;
        }
        self.flops.push(Flop {
            cell: Cell::split("", name, name),
            owner: Owner {
                name: name.to_string(),
                span,
                kind: OwnerKind::Prim(prim.name()),
            },
        });
    }

    /// Bir desen kullanımı: hücreler `pre` + `name` ile başlar.
    pub(super) fn add_use(
        &mut self,
        kind: UseKind,
        span: Span,
        pre: &str,
        name: &str,
        cells: &[String],
    ) {
        self.uses.push(Use {
            kind,
            span,
            cells: cells.iter().map(|c| Cell::split(pre, name, c)).collect(),
        });
    }

    fn collisions(&self, rename: Option<(&str, &str)>) -> Vec<Collision> {
        let mut out: Vec<Collision> = Vec::new();
        for (use_idx, u) in self.uses.iter().enumerate() {
            let own: Vec<String> = u.cells.iter().map(|c| c.text(rename)).collect();
            for base in &own {
                let prefix = format!("{base}_reg");
                for (flop, f) in self.flops.iter().enumerate() {
                    let theirs = f.cell.text(rename);
                    if own.contains(&theirs) || !f.selected_by(&prefix, rename) {
                        continue;
                    }
                    // Aynı sahibin (struct alanları, zincirin aşamaları)
                    // her flop'u için tek çakışma.
                    let same_owner = |c: &Collision| {
                        let o = &self.flops[c.flop].owner;
                        c.use_idx == use_idx && o.name == f.owner.name && o.span == f.owner.span
                    };
                    if out.iter().any(same_owner) {
                        continue;
                    }
                    out.push(Collision {
                        use_idx,
                        base: base.clone(),
                        flop,
                    });
                }
            }
        }
        out
    }

    /// Her (kullanım, flop sahibi) çakışması için bir E0017 (kullanım
    /// sırasıyla). `taken`: modülde
    /// adı kullanılan mı (öneri yeni bir çakışma yaratmamalı).
    pub(super) fn diagnostics(&self, taken: &dyn Fn(&str) -> bool) -> Vec<Diagnostic> {
        self.collisions(None)
            .iter()
            .map(|c| {
                let candidate = self.rename_candidate(c, taken);
                self.diagnostic(c, candidate)
            })
            .collect()
    }

    /// Flop'un sahibinin adında desenin seçtiği `_reg`'in yerine bir parça
    /// koyan, modülde kullanılmayan ve uygulanınca o adla hiçbir çakışma
    /// bırakmayan ilk ad.
    fn rename_candidate(&self, c: &Collision, taken: &dyn Fn(&str) -> bool) -> Option<String> {
        let f = &self.flops[c.flop];
        let name = f.owner.name.as_str();
        let at = c.base.len().checked_sub(f.cell.pre.len())?;
        if name.get(at..at + 4)? != "_reg" {
            return None;
        }
        RENAMES.iter().find_map(|rep| {
            let candidate = format!("{}{rep}{}", &name[..at], &name[at + 4..]);
            if taken(&candidate) {
                return None;
            }
            let rename = Some((name, candidate.as_str()));
            let still = self.collisions(rename).iter().any(|k| {
                self.flops[k.flop].owner.name == name
                    || self.uses[k.use_idx].cells.iter().any(|x| x.name == name)
            });
            (!still).then_some(candidate)
        })
    }

    fn diagnostic(&self, c: &Collision, candidate: Option<String>) -> Diagnostic {
        let u = &self.uses[c.use_idx];
        let f = &self.flops[c.flop];
        let base = &c.base;
        let target = u.cells.first().map_or("", |x| x.name.as_str());
        let owner = f.owner.name.as_str();
        let cell = f.cell.text(None);
        let (other_en, other_tr) = describe(&f.owner);
        let message = match u.kind {
            UseKind::Attr => lstr!(
                en: "constraint pattern '{base}_reg*' of '{target}' also selects the cells of {other_en}";
                tr: "'{target}' için kısıt deseni '{base}_reg*', {other_tr} hücrelerini de seçiyor"
            ),
            UseKind::Sync => lstr!(
                en: "constraint pattern '{base}_reg*' of the synchronizer of '{target}' also selects the cells of {other_en}";
                tr: "'{target}' senkronizörünün kısıt deseni '{base}_reg*', {other_tr} hücrelerini de seçiyor"
            ),
            UseKind::Prim(ty) => lstr!(
                en: "constraint pattern '{base}_reg*' of {ty} instance '{target}' also selects the cells of {other_en}";
                tr: "'{target}' {ty} örneğinin kısıt deseni '{base}_reg*', {other_tr} hücrelerini de seçiyor"
            ),
            UseKind::Reset => lstr!(
                en: "constraint pattern '{base}_reg*' of the reset synchronizer of clock '{target}' also selects the cells of {other_en}";
                tr: "'{target}' saatinin reset senkronizörünün kısıt deseni '{base}_reg*', {other_tr} hücrelerini de seçiyor"
            ),
        };
        let label = match u.kind {
            UseKind::Attr => {
                let pats: Vec<String> = u
                    .cells
                    .iter()
                    .map(|x| format!("{}_reg*", x.text(None)))
                    .collect();
                let pats = pats.join(" ");
                lstr!(en: "this constraint is written as get_cells {{{pats}}}";
                      tr: "bu kısıt get_cells {{{pats}}} olarak yazılır")
            }
            UseKind::Sync => lstr!(
                en: "this synchronizer is constrained as get_cells {{{base}_reg*}}";
                tr: "bu senkronizör get_cells {{{base}_reg*}} ile kısıtlanır"
            ),
            UseKind::Prim(_) => lstr!(
                en: "this instance is constrained as get_cells {{{base}_reg*}}";
                tr: "bu örnek get_cells {{{base}_reg*}} ile kısıtlanır"
            ),
            UseKind::Reset => lstr!(
                en: "the reset synchronizer of this clock is constrained as get_cells {{{base}_reg*}}";
                tr: "bu saatin reset senkronizörü get_cells {{{base}_reg*}} ile kısıtlanır"
            ),
        };
        let other_label = match f.owner.kind {
            OwnerKind::Prim(_) => lstr!(
                en: "its flip-flops are synthesized as {cell}_<register>_reg*";
                tr: "flop'ları sentezde {cell}_<register>_reg* olur"
            ),
            OwnerKind::Inst(_) => lstr!(
                en: "synthesized as the cell {cell}";
                tr: "sentezde {cell} hücresi olur"
            ),
            OwnerKind::Reg(_) | OwnerKind::Sync | OwnerKind::Reset => lstr!(
                en: "synthesized as {cell}_reg*";
                tr: "sentezde {cell}_reg* olur"
            ),
        };
        let help = match candidate {
            Some(new) => lstr!(
                en: "rename '{owner}' so that its cells no longer start with '{base}_reg', for example to '{new}'";
                tr: "'{owner}' adını hücreleri artık '{base}_reg' ile başlamayacak biçimde değiştirin, örneğin '{new}'"
            ),
            None => lstr!(
                en: "rename '{owner}' or '{target}' so that the cells of '{owner}' no longer start with '{base}_reg'";
                tr: "'{owner}' ya da '{target}' adını, '{owner}' hücreleri artık '{base}_reg' ile başlamayacak biçimde değiştirin"
            ),
        };
        Diagnostic::error(
            ErrorCode::E0017,
            message,
            LabeledSpan::primary(u.span, label),
            help,
        )
        .with_secondary(f.owner.span, other_label)
        .with_note(
            NoteKind::Reason,
            lstr!(
                en: "synthesis names the flip-flops of a register <name>_reg and <name>_reg[i], and get_cells {{{base}_reg*}} selects every cell whose name starts with {base}_reg: the constraint would also apply to {other_en}";
                tr: "sentez bir register'ın flop'larını <ad>_reg ve <ad>_reg[i] diye adlandırır; get_cells {{{base}_reg*}} adı {base}_reg ile başlayan her hücreyi seçer: kısıt '{owner}' için de geçerli olurdu"
            ),
        )
    }
}

/// Flop sahibinin tanıdaki adı (İngilizce, Türkçe tamlayan).
fn describe(o: &Owner) -> (String, String) {
    let n = &o.name;
    match &o.kind {
        OwnerKind::Reg(None) => (format!("register '{n}'"), format!("'{n}' register'ının")),
        OwnerKind::Reg(Some(field)) => (
            format!("field '{field}' of register '{n}'"),
            format!("'{n}' register'ının '{field}' alanının"),
        ),
        OwnerKind::Sync => (
            format!("the synchronizer of '{n}'"),
            format!("'{n}' senkronizörünün"),
        ),
        OwnerKind::Reset => (
            format!("the reset synchronizer of clock '{n}'"),
            format!("'{n}' saatinin reset senkronizörünün"),
        ),
        OwnerKind::Prim(ty) => (
            format!("{ty} instance '{n}'"),
            format!("'{n}' {ty} örneğinin"),
        ),
        OwnerKind::Inst(module) => (
            format!("{module} instance '{n}'"),
            format!("'{n}' {module} örneğinin"),
        ),
    }
}
