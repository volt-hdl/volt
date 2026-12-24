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

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::Arc;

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
/// üreticinin gölgesi okurken aynı kuralı kullanır. İfadenin okuduğu
/// değişkenleri [`LoopChain::reads`] bulur; okunanlar ifadenin alt ağacıyla
/// sabittir, tip denetimi onları ifade başına bir kez arar (#736).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct LoopChain(Vec<(Span, i128)>);

impl LoopChain {
    /// `expr`'in alt ağacının okuduğu döngü değişkenleri (bildirildikleri
    /// konum), [`LoopChain::of`] için. `reads(e)`: `e` bir döngü değişkenini
    /// okuyan yolsa o değişkenin bildirildiği konum (her taraf kendi ad
    /// çözümüyle verir).
    pub fn reads(
        ast: &SourceFile,
        expr: Idx<Expr>,
        mut reads: impl FnMut(Idx<Expr>) -> Option<Span>,
    ) -> Vec<Span> {
        let mut read = Vec::new();
        crate::visit::walk_expr(ast, expr, |e| read.extend(reads(e)));
        read
    }

    /// Bir ifadenin bu yinelemedeki zinciri. `read` ifadenin okuduğu
    /// değişkenlerdir ([`LoopChain::reads`]); `open` açık döngülerdir,
    /// dıştan içe: (değişkenin bildirildiği konum, bu yinelemedeki değeri).
    ///
    /// Normalize kuralı: zincir, açık döngülerden ifadenin alt ağacının
    /// okuduklarıdır, açık döngülerin sırasıyla (dıştan içe). Okunmayan
    /// değişken zincire girmez: ifadenin değeri ona bağlı değildir
    /// (const-eval.md §3: değerlendirme alt ifadelerden; §8: değişken o
    /// yinelemede bir literaldir). Okunan ama açık olmayan değişken (değeri
    /// bu yinelemede bağlı değil) de girmez. Hiçbir açık değişkeni
    /// okumayan ifadenin zinciri boştur: değeri yinelemeden bağımsızdır.
    pub fn of(read: &[Span], open: impl IntoIterator<Item = (Span, i128)>) -> LoopChain {
        LoopChain(
            open.into_iter()
                .filter(|(declared, _)| read.contains(declared))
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

    /// Zincirin değişkenleri, dıştan içe.
    fn vars(&self) -> impl Iterator<Item = Span> + Clone + '_ {
        self.0.iter().map(|&(declared, _)| declared)
    }
}

/// Blok içi `for` gövdesinde döngü değişkeni okuyan ifadelerin yineleme
/// başına sabit değerleri (#644, ADR-0182): anahtar ifade ve yineleme
/// zinciri ([`LoopChain`]). Tip denetimi yazar, [`CheckedTypes`] paylaşır
/// (kopyalamaz).
///
/// Kayıt sıkıdır (#736): bir ifadenin aynı değişkenleri taşıyan zincirleri
/// bir grupta toplanır; değişkenler grupta bir kez, kayıt yalnız zincirin
/// değerleri ve sabit değerdir. Bileşim bütçesindeki (ADR-0174) bir küme
/// ifade başına 65 535 kayıt yazabilir.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoopConsts(HashMap<Idx<Expr>, (Span, Vec<LoopGroup>)>);

impl LoopConsts {
    /// Kök AST ifadesinin `chain` yinelemesindeki değeri. `None`: bu
    /// yinelemede değeri yok (değerlendirme hata verdi ya da değer skaler
    /// değil); kayıt yine yazılır, `replace: false` ile gelen sonraki değer
    /// onun yerine geçmesin. `replace`: aynı zincirin kaydı varsa yerine
    /// geçer; `false` ise var olan kayıt kalır.
    pub fn insert(
        &mut self,
        expr: Idx<Expr>,
        span: Span,
        chain: &LoopChain,
        value: Option<CheckedConst>,
        replace: bool,
    ) {
        let (_, groups) = self.0.entry(expr).or_insert_with(|| (span, Vec::new()));
        let at = match groups
            .iter()
            .position(|g| g.vars.iter().copied().eq(chain.vars()))
        {
            Some(at) => at,
            None => {
                groups.push(LoopGroup::new(chain.vars().collect()));
                groups.len() - 1
            }
        };
        groups[at].insert(chain, value, replace);
    }

    /// İfadenin `chain` yinelemesindeki değeri: indeksi ve konumu kök AST'de
    /// tip denetiminin yazdığı bir ifadeninkiyse.
    pub fn get(&self, expr: Idx<Expr>, span: Span, chain: &LoopChain) -> Option<CheckedConst> {
        let (s, groups) = self.0.get(&expr)?;
        if *s != span {
            return None;
        }
        groups
            .iter()
            .find(|g| g.vars.iter().copied().eq(chain.vars()))?
            .get(chain)
    }
}

/// Bir ifadenin aynı değişkenleri taşıyan zincirlerinin kayıtları.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LoopGroup {
    /// Zincirin değişkenleri (bildirim konumları), dıştan içe.
    vars: Box<[Span]>,
    /// Kayıtların zincir değerleri, kayıt başına `vars.len()` tane,
    /// yazılış sırasıyla.
    keys: Ints,
    /// Kaydın değerinin türü ([`encode`]).
    kinds: Vec<u8>,
    /// Kaydın değerinin sayısı.
    values: Ints,
    /// Kayıtların sırası, zincir değerlerine göre artan: arama ikilidir.
    order: Vec<u32>,
}

impl LoopGroup {
    fn new(vars: Box<[Span]>) -> LoopGroup {
        LoopGroup {
            vars,
            keys: Ints::Narrow(Vec::new()),
            kinds: Vec::new(),
            values: Ints::Narrow(Vec::new()),
            order: Vec::new(),
        }
    }

    /// `record` kaydının zincir değerleri ile `chain`'inkiler, sözlük sırası.
    fn cmp_key(&self, record: u32, chain: &LoopChain) -> Ordering {
        let width = self.vars.len();
        let start = record as usize * width;
        (start..start + width)
            .map(|i| self.keys.get(i))
            .cmp(chain.pairs().iter().map(|&(_, value)| value))
    }

    /// `chain`'in `order`'daki yeri: kaydı varsa `Ok`, yoksa sıranın
    /// bozulmayacağı yer `Err`.
    fn find(&self, chain: &LoopChain) -> Result<usize, usize> {
        self.order.binary_search_by(|&r| self.cmp_key(r, chain))
    }

    fn insert(&mut self, chain: &LoopChain, value: Option<CheckedConst>, replace: bool) {
        let (kind, number) = encode(value);
        match self.find(chain) {
            Ok(at) if replace => {
                let record = self.order[at] as usize;
                self.kinds[record] = kind;
                self.values.set(record, number);
            }
            Ok(_) => {}
            Err(at) => {
                let record = u32::try_from(self.kinds.len()).expect("kayıt sayısı u32'ye sığar");
                for &(_, v) in chain.pairs() {
                    self.keys.push(v);
                }
                self.kinds.push(kind);
                self.values.push(number);
                self.order.insert(at, record);
            }
        }
    }

    fn get(&self, chain: &LoopChain) -> Option<CheckedConst> {
        let record = self.order[self.find(chain).ok()?] as usize;
        decode(self.kinds[record], self.values.get(record))
    }
}

/// Kaydın değeri bir tür baytı ve bir sayı olarak: 0 değer yok, 1 tam
/// sayı, 2 `bool` (0 ya da 1), 3 enum varyantının kodu.
fn encode(value: Option<CheckedConst>) -> (u8, i128) {
    match value {
        None => (0, 0),
        Some(CheckedConst::Int(n)) => (1, n),
        Some(CheckedConst::Bool(b)) => (2, i128::from(b)),
        Some(CheckedConst::Variant(n)) => (3, n),
    }
}

fn decode(kind: u8, number: i128) -> Option<CheckedConst> {
    match kind {
        1 => Some(CheckedConst::Int(number)),
        2 => Some(CheckedConst::Bool(number != 0)),
        3 => Some(CheckedConst::Variant(number)),
        _ => None,
    }
}

/// Tam sayı dizisi: değerlerin hepsi `i64`'e sığdıkça dar, sığmayan ilk
/// değerle geniş (#736: kayıt başına bellek; döngü değerleri ve sabitler
/// çoğunlukla küçüktür).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Ints {
    Narrow(Vec<i64>),
    Wide(Vec<i128>),
}

impl Ints {
    fn get(&self, i: usize) -> i128 {
        match self {
            Ints::Narrow(v) => i128::from(v[i]),
            Ints::Wide(v) => v[i],
        }
    }

    /// `value` dar diziye sığmıyorsa dizi genişler.
    fn fit(&mut self, value: i128) {
        if let Ints::Narrow(v) = self {
            if i64::try_from(value).is_err() {
                *self = Ints::Wide(v.iter().map(|&n| i128::from(n)).collect());
            }
        }
    }

    fn push(&mut self, value: i128) {
        self.fit(value);
        match self {
            Ints::Narrow(v) => v.push(value as i64),
            Ints::Wide(v) => v.push(value),
        }
    }

    fn set(&mut self, i: usize, value: i128) {
        self.fit(value);
        match self {
            Ints::Narrow(v) => v[i] = value as i64,
            Ints::Wide(v) => v[i] = value,
        }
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
    /// yineleme başına değerleri (#644): tip denetiminin tablosu, paylaşılır.
    loop_consts: Arc<LoopConsts>,
    /// Kodlaması geçerli enum'ların varyant kodları, bildirim sırasıyla;
    /// anahtar enum adının konumu.
    enum_codes: HashMap<Span, Vec<i128>>,
    /// Aynı enum'ların kodlama genişliği (taban tipi varsa onunki).
    enum_widths: HashMap<Span, u32>,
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

    /// Blok içi `for`'ların yineleme başına değerleri (#644): tip
    /// denetiminin tablosu, kopyalanmadan.
    pub fn set_loop_consts(&mut self, table: Arc<LoopConsts>) {
        self.loop_consts = table;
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
        self.loop_consts
            .get(expr, span, chain)
            .or_else(|| self.const_value(expr, span))
    }

    /// Enum'un varyant kodları (`name` enum adının konumu).
    pub fn insert_enum_codes(&mut self, name: Span, codes: Vec<i128>) {
        self.enum_codes.insert(name, codes);
    }

    /// Kodlaması geçerli enum'un varyant kodları, bildirim sırasıyla.
    pub fn enum_codes(&self, name: Span) -> Option<&[i128]> {
        self.enum_codes.get(&name).map(Vec::as_slice)
    }

    /// Enum'un kodlama genişliği (`name` enum adının konumu).
    pub fn insert_enum_width(&mut self, name: Span, width: u32) {
        self.enum_widths.insert(name, width);
    }

    /// Kodlaması geçerli enum'un tip denetimindeki genişliği.
    pub fn enum_width(&self, name: Span) -> Option<u32> {
        self.enum_widths.get(&name).copied()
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
        t.insert_enum_width(a[x].span, 4);
        assert_eq!(t.enum_width(a[x].span), Some(4));
        assert_eq!(t.enum_width(a[y].span), None);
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
