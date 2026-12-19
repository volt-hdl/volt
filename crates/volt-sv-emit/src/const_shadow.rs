//! Sabit gölgesi (RTL IR Aşama 1, #422, ADR-0171): yalnız testlerin açtığı
//! `const-shadow` cargo özelliğiyle derlenir. Üretici bir sabitin değerini
//! okuduğu her yerde (`eval_const`, literal aritmetiği, kaydırma miktarı,
//! dizi sabitinin elemanı, genişlik, düzen sabitleri, enum kodları) kendi
//! değerini, okuma yerini ve ifadeyi burada kaydeder; sürücünün testi
//! (`const_shadow_tests`) kaydı tip denetiminin sabit değer tablosuyla
//! (`CheckedTypes::const_value`, `CheckedTypes::enum_codes`) karşılaştırır.
//! Kayıt yalnız [`record`] içinde açıktır ve hiçbir şeyi değiştirmez:
//! üretilen SV aynı kalır (genişlik gölgesinin biçimi, ADR-0136 §4).

use std::cell::RefCell;
use std::mem::Discriminant;
use std::panic::Location;

use volt_ast::checked::LoopChain;
use volt_ast::{Expr, ExprKind, Idx, SourceFile};
use volt_span::Span;

/// Üreticinin bir ifadeye verdiği sabit değer (bir okuma).
#[derive(Debug, Clone)]
pub struct ConstNote {
    /// İfadenin ait olduğu AST'nin adresi (genişlik gölgesindeki gibi: fn
    /// açılımı ve struct indirgemesi bir kopya üzerinde çalışır).
    pub ast: usize,
    pub expr: Idx<Expr>,
    pub span: Span,
    /// Kopyadaki ifadenin kök AST'deki aynı indeksli ifadeyle aynı tür
    /// olup olmadığını denetlemek için.
    pub kind: Discriminant<ExprKind>,
    /// fn açılımının kopya düğümünün fn gövdesindeki özgün düğümü
    /// (`InlineNotes::origins`) ve onun konumu.
    pub origin: Option<(Idx<Expr>, Span)>,
    /// Okuma yerinin adı (`fold_literal_arith` gibi) ya da `None`:
    /// [`Self::caller`]'ın fonksiyonu.
    pub site: Option<&'static str>,
    /// Okumayı yapan kaynak satırı (`#[track_caller]`).
    pub caller: &'static Location<'static>,
    /// Üreticinin değeri; `None`: katlayamadı.
    pub value: Option<i128>,
    /// Okumanın yineleme zinciri: blok içi `for` gövdesinde ifadenin
    /// okuduğu döngü değişkenleri ve bu yinelemedeki değerleri (#644,
    /// `LoopChain::of`); döngü dışında boş.
    pub chain: LoopChain,
}

/// Üreticinin bir enum'a verdiği kodlama (`enum_layout`).
#[derive(Debug, Clone)]
pub struct EnumNote {
    /// Enum adının konumu (tablonun anahtarı).
    pub name: Span,
    pub caller: &'static Location<'static>,
    /// Varyant kodları, bildirim sırasıyla; `None`: kodlama yok.
    pub codes: Option<Vec<i128>>,
}

/// Bir birimin kaydı.
#[derive(Debug, Default)]
pub struct Notes {
    pub consts: Vec<ConstNote>,
    pub enums: Vec<EnumNote>,
}

thread_local! {
    static NOTES: RefCell<Option<Notes>> = const { RefCell::new(None) };
}

/// `f` koşarken bu iş parçacığında üreticinin okuduğu sabit değerleri
/// toplar.
pub fn record<R>(f: impl FnOnce() -> R) -> (R, Notes) {
    NOTES.with(|n| *n.borrow_mut() = Some(Notes::default()));
    let out = f();
    let notes = NOTES.with(|n| n.borrow_mut().take()).unwrap_or_default();
    (out, notes)
}

/// Bir okumayı kaydeder; [`record`] dışında bir şey yapmaz.
pub(crate) fn note(
    ast: &SourceFile,
    expr: Idx<Expr>,
    origin: Option<Idx<Expr>>,
    site: Option<&'static str>,
    caller: &'static Location<'static>,
    value: Option<i128>,
    chain: LoopChain,
) {
    NOTES.with(|n| {
        if let Some(notes) = n.borrow_mut().as_mut() {
            let e = &ast.exprs[expr];
            notes.consts.push(ConstNote {
                ast: ast as *const SourceFile as usize,
                expr,
                span: e.span,
                kind: std::mem::discriminant(&e.kind),
                origin: origin.map(|o| (o, ast.exprs[o].span)),
                site,
                caller,
                value,
                chain,
            });
        }
    });
}

/// Bir enum kodlamasını kaydeder; [`record`] dışında bir şey yapmaz.
pub(crate) fn note_enum(name: Span, caller: &'static Location<'static>, codes: Option<Vec<i128>>) {
    NOTES.with(|n| {
        if let Some(notes) = n.borrow_mut().as_mut() {
            notes.enums.push(EnumNote {
                name,
                caller,
                codes,
            });
        }
    });
}
