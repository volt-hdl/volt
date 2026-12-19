//! Tip denetiminin ifadelere verdiği genişlik ve işaret, AST'yi okuyan arka
//! uçlar için (#413, ADR-0137 §2, ADR-0141).
//!
//! Arka uçlar `volt-hir`'e bağlı değildir (ADR-0136 Aşama 3'e kadar
//! `volt-ast`'i okurlar). Tip denetiminin cevabı onlara bu tabloyla gelir:
//! `volt-hir` doldurur (`TypeckResult::checked_types`), sürücü üreticiye
//! verir, üretici okur. Tablo bir hesap yapmaz; genişlik
//! `TypeArena::bit_width`'ten, işaret `TypeArena::is_signed`'dan gelir.
//!
//! Anahtar kök AST'nin ifade indeksidir. Üretici fn açılımında (ADR-0081)
//! ve struct indirgemesinde (ADR-0077) AST'nin bir kopyası üzerinde
//! çalışır; kopya kök ifadeleri aynı indekste ve aynı konumda tutar, yeni
//! düğümleri sona ekler. Bu yüzden arama konumu da ister: kopyada aynı
//! indeksli ama başka konumlu düğüm kök ifade değildir.
//!
//! Genişlik ve işaret Trit'i i2'den ayırmaz; tipi Trit olan ifadeler ayrıca
//! işaretlenir ([`CheckedTypes::is_trit`]). Üretici Trit'i sözdiziminden
//! tanır (ADR-0062); literal ise tipini yalnız tip denetiminden alır: generic
//! `const S : Trit` parametresinin yerine geçen literal Trit'tir (#468).

use std::collections::HashMap;

use volt_span::Span;

use crate::{Expr, Idx, SourceFile};

/// Bir ifadenin tip denetimindeki değeri, arka ucun okuduğu biçimde.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckedValue {
    /// Genişliği olan tek sinyal: tam sayı, `bits`, `bool`, `Trit`, enum,
    /// paketlenmiş dizi (ADR-0056); esnek tipte doğal genişlik (ADR-0025).
    Bits { width: u32, signed: bool },
    /// Düz struct (ADR-0077): alanları [`CheckedTypes::field`] ile okunur.
    Struct(StructKey),
    /// Genişliği olmayan tip: boyutsuz literal, demet, örnek, hata.
    NoWidth,
}

/// Tablodaki bir struct tipinin kimliği.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StructKey(pub u32);

/// Tip denetiminin sabit değerlendiricisinin bir ifadeye verdiği değer
/// (RTL IR Aşama 1, #422, ADR-0171). Değer gösterimi `i128`'dir
/// (ADR-0167). Yalnız skaler değerler taşınır: dizi, demet ve struct
/// sabitinin skaler parçaları kendi ifadelerinin kaydıdır.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckedConst {
    /// Tam sayı (boyutsuz literal, `uN`, `iN`, `bits<N>` değerli ifade).
    Int(i128),
    /// `bool` değerli ifade.
    Bool(bool),
    /// Enum varyantı: kodu (açık değeri ya da bildirim sırası; ADR-0074).
    Variant(i128),
}

impl CheckedConst {
    /// Değerin bitleri bir tam sayı olarak: `bool` 0 ya da 1, varyant
    /// kodu, tam sayı kendisi.
    pub fn as_int(self) -> i128 {
        match self {
            CheckedConst::Int(n) | CheckedConst::Variant(n) => n,
            CheckedConst::Bool(b) => i128::from(b),
        }
    }
}

/// Yineleme zinciri (#644, ADR-0182): `comb` ya da `on` içindeki `for`'un
/// gövdesinde bir ifadenin değerinin bağlı olduğu döngü değişkenleri ve
/// bu yinelemedeki değerleri, dıştan içe. Tanının yineleme etiketiyle
/// (ADR-0172 §4) aynı zincirdir; değişken adıyla değil bildirildiği
/// konumla (`ForStmt::var`'ın aralığı) kimliklenir: aynı adı taşıyan iç
/// döngü değişkeni dıştakini gölgelediğinde de iki değişken ayrıdır.
///
/// Zinciri yalnız [`LoopChain::of`] kurar: tip denetimi tabloya yazarken,
/// üreticinin gölgesi okurken aynı kuralı kullanır.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct LoopChain(Vec<(Span, i128)>);

impl LoopChain {
    /// `expr`'in bu yinelemedeki zinciri. `open` açık döngülerdir, dıştan
    /// içe: (değişkenin bildirildiği konum, bu yinelemedeki değeri).
    /// `reads(e)`: `e` bir döngü değişkenini okuyan yolsa o değişkenin
    /// bildirildiği konum (her taraf kendi ad çözümüyle verir).
    ///
    /// Normalize kuralı: zincir, açık döngülerden `expr`'in alt ağacının
    /// okuduklarıdır, açık döngülerin sırasıyla (dıştan içe). Okunmayan
    /// değişken zincire girmez: ifadenin değeri ona bağlı değildir
    /// (const-eval.md §3: değerlendirme alt ifadelerden; §8: değişken o
    /// yinelemede bir literaldir). Okunan ama açık olmayan değişken (değeri
    /// bu yinelemede bağlı değil) de girmez. Hiçbir açık değişkeni
    /// okumayan ifadenin zinciri boştur: değeri yinelemeden bağımsızdır.
    pub fn of(
        ast: &SourceFile,
        expr: Idx<Expr>,
        open: &[(Span, i128)],
        mut reads: impl FnMut(Idx<Expr>) -> Option<Span>,
    ) -> LoopChain {
        let mut read = Vec::new();
        crate::visit::walk_expr(ast, expr, |e| read.extend(reads(e)));
        LoopChain(
            open.iter()
                .filter(|(declared, _)| read.contains(declared))
                .copied()
                .collect(),
        )
    }

    /// Zincir boş mu: ifade hiçbir açık döngü değişkenini okumuyor.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// (bildirim konumu, değer) çiftleri, dıştan içe.
    pub fn pairs(&self) -> &[(Span, i128)] {
        &self.0
    }
}

/// Tip denetiminin cevapları ([modül belgesi](self)).
#[derive(Debug, Clone, Default)]
pub struct CheckedTypes {
    exprs: HashMap<Idx<Expr>, (Span, CheckedValue)>,
    structs: HashMap<StructKey, Vec<(String, CheckedValue)>>,
    /// Tipi Trit olan ifadeler ve konumları.
    trits: HashMap<Idx<Expr>, Span>,
    /// Sabit değerlendiricinin değer verdiği ifadeler ve konumları.
    consts: HashMap<Idx<Expr>, (Span, CheckedConst)>,
    /// Blok içi `for` gövdesinde döngü değişkeni okuyan ifadelerin
    /// yineleme başına değerleri (#644): ifade → (konum, zincir → değer).
    loop_consts: HashMap<Idx<Expr>, (Span, HashMap<LoopChain, CheckedConst>)>,
    /// Kodlaması geçerli enum'ların varyant kodları, bildirim sırasıyla;
    /// anahtar enum adının konumu.
    enum_codes: HashMap<Span, Vec<i128>>,
}

impl CheckedTypes {
    /// Kök AST ifadesinin sabit değeri.
    pub fn insert_const(&mut self, expr: Idx<Expr>, span: Span, value: CheckedConst) {
        self.consts.insert(expr, (span, value));
    }

    /// İfadenin sabit değeri: indeksi ve konumu kök AST'de tip denetiminin
    /// değer verdiği bir ifadeninkiyse. `None`: tip denetimi bu ifadeye
    /// değer vermedi (değerlendirmedi ya da değer sabit değil).
    pub fn const_value(&self, expr: Idx<Expr>, span: Span) -> Option<CheckedConst> {
        match self.consts.get(&expr) {
            Some(&(s, value)) if s == span => Some(value),
            _ => None,
        }
    }

    /// Kök AST ifadesinin bir yinelemedeki sabit değeri (#644); zinciri
    /// [`LoopChain::of`] kurar. Boş zincir yinelemeden bağımsız değerdir:
    /// [`Self::insert_const`] gibi.
    pub fn insert_loop_const(
        &mut self,
        expr: Idx<Expr>,
        span: Span,
        chain: LoopChain,
        value: CheckedConst,
    ) {
        if chain.is_empty() {
            self.insert_const(expr, span, value);
            return;
        }
        self.loop_consts
            .entry(expr)
            .or_insert_with(|| (span, HashMap::new()))
            .1
            .insert(chain, value);
    }

    /// İfadenin `chain` yinelemesindeki sabit değeri ([`Self::const_value`]
    /// gibi konum şartıyla). Zincirli kayıt yoksa yinelemeden bağımsız
    /// değeri: düz tabloya yalnız döngü değişkeni okumadan değerlendirilen
    /// değer girer.
    pub fn const_value_in(
        &self,
        expr: Idx<Expr>,
        span: Span,
        chain: &LoopChain,
    ) -> Option<CheckedConst> {
        let chained = match self.loop_consts.get(&expr) {
            Some((s, values)) if *s == span => values.get(chain).copied(),
            _ => None,
        };
        chained.or_else(|| self.const_value(expr, span))
    }

    /// Enum'un varyant kodları (`name` enum adının konumu).
    pub fn insert_enum_codes(&mut self, name: Span, codes: Vec<i128>) {
        self.enum_codes.insert(name, codes);
    }

    /// Kodlaması geçerli enum'un varyant kodları, bildirim sırasıyla.
    pub fn enum_codes(&self, name: Span) -> Option<&[i128]> {
        self.enum_codes.get(&name).map(Vec::as_slice)
    }

    /// Kök AST ifadesinin değeri.
    pub fn insert_expr(&mut self, expr: Idx<Expr>, span: Span, value: CheckedValue) {
        self.exprs.insert(expr, (span, value));
    }

    /// Kök AST ifadesinin tipi Trit'tir.
    pub fn insert_trit(&mut self, expr: Idx<Expr>, span: Span) {
        self.trits.insert(expr, span);
    }

    /// İfadenin tipi Trit mi: indeksi ve konumu kök AST'deki Trit tipli bir
    /// ifadeninkiyse.
    pub fn is_trit(&self, expr: Idx<Expr>, span: Span) -> bool {
        self.trits.get(&expr) == Some(&span)
    }

    /// Struct tipinin alanları, bildirim sırasıyla.
    pub fn insert_struct(&mut self, key: StructKey, fields: Vec<(String, CheckedValue)>) {
        self.structs.insert(key, fields);
    }

    /// İfadenin değeri: indeksi ve konumu kök AST'deki bir ifadeninkiyse.
    pub fn expr(&self, expr: Idx<Expr>, span: Span) -> Option<CheckedValue> {
        match self.exprs.get(&expr) {
            Some(&(s, value)) if s == span => Some(value),
            _ => None,
        }
    }

    /// Struct değerinin `path` alan zincirindeki yaprağı (`["i", "x"]`:
    /// `v.i.x`).
    pub fn field(&self, value: CheckedValue, path: &[String]) -> Option<CheckedValue> {
        let mut cur = value;
        for name in path {
            let CheckedValue::Struct(key) = cur else {
                return None;
            };
            cur = self
                .structs
                .get(&key)?
                .iter()
                .find(|(n, _)| n == name)
                .map(|&(_, v)| v)?;
        }
        Some(cur)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::Arena;
    use crate::ExprKind;
    use volt_span::FileId;

    fn exprs() -> (Arena<Expr>, Idx<Expr>, Idx<Expr>) {
        let mut a = Arena::default();
        let x = a.alloc(Expr {
            span: Span::new(FileId(0), 0, 1),
            kind: ExprKind::Error,
        });
        let y = a.alloc(Expr {
            span: Span::new(FileId(0), 2, 3),
            kind: ExprKind::Error,
        });
        (a, x, y)
    }

    #[test]
    fn an_expression_is_found_only_at_its_own_span() {
        let (a, x, y) = exprs();
        let mut t = CheckedTypes::default();
        let v = CheckedValue::Bits {
            width: 9,
            signed: true,
        };
        t.insert_expr(x, a[x].span, v);
        assert_eq!(t.expr(x, a[x].span), Some(v));
        assert_eq!(t.expr(x, a[y].span), None, "kopyada başka konumlu düğüm");
        assert_eq!(t.expr(y, a[y].span), None, "kayıtsız ifade");
    }

    #[test]
    fn a_constant_is_found_only_at_its_own_span() {
        let (a, x, y) = exprs();
        let mut t = CheckedTypes::default();
        t.insert_const(x, a[x].span, CheckedConst::Int(-7));
        assert_eq!(t.const_value(x, a[x].span), Some(CheckedConst::Int(-7)));
        assert_eq!(
            t.const_value(x, a[y].span),
            None,
            "kopyada başka konumlu düğüm"
        );
        assert_eq!(t.const_value(y, a[y].span), None, "kayıtsız ifade");
    }

    #[test]
    fn a_constant_reads_as_an_integer() {
        assert_eq!(CheckedConst::Int(-7).as_int(), -7);
        assert_eq!(CheckedConst::Variant(9).as_int(), 9);
        assert_eq!(CheckedConst::Bool(true).as_int(), 1);
        assert_eq!(CheckedConst::Bool(false).as_int(), 0);
    }

    #[test]
    fn enum_codes_are_found_by_the_name_span() {
        let (a, x, y) = exprs();
        let mut t = CheckedTypes::default();
        t.insert_enum_codes(a[x].span, vec![5, 9]);
        assert_eq!(t.enum_codes(a[x].span), Some(&[5, 9][..]));
        assert_eq!(t.enum_codes(a[y].span), None);
    }

    #[test]
    fn a_trit_is_found_only_at_its_own_span() {
        let (a, x, y) = exprs();
        let mut t = CheckedTypes::default();
        t.insert_trit(x, a[x].span);
        assert!(t.is_trit(x, a[x].span));
        assert!(!t.is_trit(x, a[y].span), "kopyada başka konumlu düğüm");
        assert!(!t.is_trit(y, a[y].span), "kayıtsız ifade");
    }

    #[test]
    fn a_field_chain_walks_nested_structs() {
        let mut t = CheckedTypes::default();
        let leaf = CheckedValue::Bits {
            width: 5,
            signed: true,
        };
        t.insert_struct(StructKey(1), vec![("x".to_string(), leaf)]);
        t.insert_struct(
            StructKey(2),
            vec![
                ("ok".to_string(), CheckedValue::NoWidth),
                ("i".to_string(), CheckedValue::Struct(StructKey(1))),
            ],
        );
        let outer = CheckedValue::Struct(StructKey(2));
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(t.field(outer, &path(&["i", "x"])), Some(leaf));
        assert_eq!(t.field(outer, &path(&[])), Some(outer));
        assert_eq!(t.field(outer, &path(&["i", "y"])), None);
        assert_eq!(
            t.field(leaf, &path(&["x"])),
            None,
            "struct olmayanın alanı yok"
        );
        assert_eq!(
            t.field(CheckedValue::Struct(StructKey(3)), &path(&["x"])),
            None,
            "tabloda olmayan struct"
        );
    }
}
