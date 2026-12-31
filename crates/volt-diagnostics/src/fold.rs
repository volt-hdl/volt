//! Özdeş tanı katlama (ADR-0068).
//!
//! Parser katmanı desugar'ları bir şablonu çok kez açar: modül seviyesi
//! `for` (ADR-0056), generic monomorfizasyon (ADR-0041), bundle dizileri
//! (ADR-0056). Şablondaki tek bir hata her kopyada yeniden tanılanır —
//! fuzz bulgusu 2'de iç içe iki `for` 283² = 65 303 özdeş E2005 üretti.
//! Aynı hatanın kopyaları bilgi taşımaz; katlanır. FARKLI tanılar
//! (yineleme değerini taşıyan mesaj, farklı etiket, farklı not) ayrı
//! kalır. Tanı, iletisinin kopyadan kopyaya değiştiğini kendisi söylerse
//! ([`Diagnostic::message_varies`], E2027) ileti kimliğe girmez: aynı yer,
//! kod ve neden bir tanıdır, ilk kopyanın iletisi kalır (#806).
//!
//! Kimlik ([`Identity`]): kod + önem + mesaj + tüm etiketli span'ler
//! (`Span.ctx` HARİÇ) + notlar. `ctx` klonu ayırt eden tek alandır
//! (ADR-0041); kaynak konumu aynıysa kullanıcı için aynı yerdir. Çözüm
//! (`help`) ve öneriler kimliğe DAHİL DEĞİLDİR: açılım gövdedeki adları
//! yeniden adlandırır (`t` → `t_0`, `t_1`) ve çözüm metni bu üretilmiş
//! adı taşıyabilir (W2012 "let t_0 : i32 = ..."); aynı kaynak konumu
//! için ilk kopyanın çözümü kalır. Katlanan kopyaların birincil
//! `ctx`'leri kalan tanının [`Diagnostic::folded_ctxs`] listesine
//! eklenir; not metnini üreten katman (volt-hir `annotate_generate`)
//! bunları yineleme/örnekleme bilgisine çevirir.

use std::collections::HashMap;

use volt_span::FileId;

use crate::{Diagnostic, ErrorCode, Note, Severity};

/// Katlama kimliği — hash ve eşitlik TEK tanımdan türer.
#[derive(Hash, PartialEq, Eq)]
struct Identity {
    code: ErrorCode,
    severity: Severity,
    message: String,
    /// (dosya, başlangıç, bitiş, etiket, birincil mi) — `ctx` yok.
    spans: Vec<(FileId, u32, u32, String, bool)>,
    notes: Vec<Note>,
}

fn identity(d: &Diagnostic) -> Identity {
    Identity {
        code: d.code,
        severity: d.severity,
        message: if d.message_varies {
            String::new()
        } else {
            d.message.clone()
        },
        spans: d
            .spans
            .iter()
            .map(|s| {
                (
                    s.span.file,
                    s.span.start,
                    s.span.end,
                    s.label.clone(),
                    s.primary,
                )
            })
            .collect(),
        notes: d.notes.clone(),
    }
}

/// İki tanı aynı kimlikte mi: kod, önem, mesaj, etiketli span'ler
/// (`Span.ctx` hariç) ve notlar; çözüm/öneri/`folded_ctxs` bakılmaz.
pub fn same_identity(a: &Diagnostic, b: &Diagnostic) -> bool {
    identity(a) == identity(b)
}

/// Etiketli tanıları özdeş kimlikte ([`same_identity`]) katlar; her
/// tanının etiketleri (ör. blok içi `for` yinelemesinin değerleri) katlanan
/// tanıda toplanır. Sıra ilk görülme sırasıdır. Blok içi `for`'un gövdesi
/// her yineleme için denetlenir (ADR-0172): aynı tanının yinelemelerdeki
/// kopyaları bir kez gösterilir, etiketleri yinelemeleri adlandırır.
pub struct TaggedFolder<T> {
    seen: HashMap<Identity, usize>,
    kept: Vec<(Diagnostic, Vec<T>)>,
}

impl<T> Default for TaggedFolder<T> {
    fn default() -> Self {
        TaggedFolder {
            seen: HashMap::new(),
            kept: Vec::new(),
        }
    }
}

impl<T> TaggedFolder<T> {
    /// `d`'yi etiketleriyle ekler; özdeş bir tanı varsa etiketler ona
    /// eklenir.
    pub fn push(&mut self, d: Diagnostic, tags: impl IntoIterator<Item = T>) {
        let id = identity(&d);
        if let Some(&i) = self.seen.get(&id) {
            self.kept[i].1.extend(tags);
            return;
        }
        self.seen.insert(id, self.kept.len());
        self.kept.push((d, tags.into_iter().collect()));
    }

    /// Katlanmış tanılar, ilk görülme sırasıyla, etiketleriyle.
    pub fn finish(self) -> Vec<(Diagnostic, Vec<T>)> {
        self.kept
    }
}

/// Açılmış kopyaların tanılarını tek tek alıp katlar; katlanan her
/// kopyanın birincil `ctx`'i (ve kendi `folded_ctxs`'i) kalan tanıya
/// eklenir. Bir tanının özeti eklenirken bir kez çıkar: açılım döngüsü
/// her yinelemeden sonra kendi yeni tanılarını ekler, birikmişleri
/// yeniden özetlemez (#806: iş kopya sayısının karesiyle büyüyordu).
#[derive(Default)]
pub struct CopyFolder {
    seen: HashMap<Identity, usize>,
    kept: Vec<Diagnostic>,
}

impl CopyFolder {
    pub fn push(&mut self, d: Diagnostic) {
        let id = identity(&d);
        let Some(&i) = self.seen.get(&id) else {
            self.seen.insert(id, self.kept.len());
            self.kept.push(d);
            return;
        };
        let k = &mut self.kept[i];
        k.folded_messages_differ |= d.folded_messages_differ || d.message != k.message;
        if let Some(p) = d.primary_span() {
            k.folded_ctxs.push(p.span.ctx);
        }
        k.folded_ctxs.extend(d.folded_ctxs);
    }

    /// Katlanmış tanılar, ilk görülme sırasıyla.
    pub fn finish(self) -> Vec<Diagnostic> {
        self.kept
    }
}

/// `diags[from..]` içindeki özdeş tanıları ilk görülene katlar
/// ([`CopyFolder`]); sıra korunur, `from` öncesine dokunulmaz.
pub fn fold_duplicates(diags: &mut Vec<Diagnostic>, from: usize) {
    if diags.len().saturating_sub(from) < 2 {
        return;
    }
    let mut folder = CopyFolder::default();
    for d in diags.drain(from..) {
        folder.push(d);
    }
    diags.extend(folder.finish());
}
