//! Dosya sınırında görünürlük (ADR-0042 §3, name-resolution.md §3.3).
//!
//! Kök kapsam derleme birimi genelinde tektir; bir dosya başka dosyanın
//! öğesini yalnız `use` ile getirdiyse (adıyla, `as` takma adıyla ya da
//! glob ile) yalın adla kullanır. Kendi dosyasının öğeleri her zaman
//! görünür. Monomorfize örnekler (`Delay_4_8`) şablon adının (`Delay`)
//! görünürlüğünü devralır.
//!
//! Kural burada, tek yerdedir (#139): HIR çözücüsünün kök kapsam araması
//! (`volt-hir` `resolve::imports::scope_get`) ve ayrıştırıcının ad eşleyen
//! birim sonu adımları (sabit değerlendirmesi, bundle ve payload tipleri,
//! kapsam zincirinin kök çerçevesi) aynı [`RootFilter`]'ı sorar. Dosya
//! kapsamlarını `use` bildirimlerinden kuran `volt_syntax::unit::check_imports`
//! E1004/E1010/E1011'i de orada verir.
//!
//! Takma ad tablosu ([`AliasTable`]) da burada, tek yerde kurulur (#161,
//! ADR-0181): `parse_unit` onu dosya kapsamlarından bir kez kurar ve
//! `SourceFile::import_aliases`'a yazar. Takma adı gerçek öğeye bağlayan iki
//! adım (ayrıştırıcıda `import_alias`, çözücünün sonucuyla
//! `volt_hir::import_alias`) ve kök kapsam aramaları aynı tabloyu okur.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use volt_span::{FileId, Span};

use crate::local_names::written_name;
use crate::{Expr, ExprKind, Idx, ItemKind, Name, SourceFile};

/// Paket yolu — `soc::gpio` → `["soc", "gpio"]`.
pub type PackagePath = Vec<String>;

/// Bir dosyanın import'lardan gelen görünürlüğü.
#[derive(Debug, Default, Clone)]
pub struct FileScope {
    /// Bu dosyada yalın adıyla kullanılabilen dış öğeler: yerel ad →
    /// öğenin tanımlandığı dosya (name-resolution.md §3.3
    /// `file.visible[local] → def`).
    pub visible: HashMap<String, FileId>,
    /// Yerel ad → (paket, öğe adı, ilk import konumu) — E1010 için.
    /// Takma adların kaynağı ([`AliasTable::new`]).
    pub origin: HashMap<String, (PackagePath, String, Name)>,
}

/// Derleme biriminin dosya başına kapsamları.
pub type FileScopes = HashMap<FileId, FileScope>;

/// Birimin takma adları (`use a::X as J`) ve gerçek öğeye bağlanmış
/// kullanımları (#161, ADR-0181).
///
/// Bağlanan kullanımda yoldaki [`Name::text`] gerçek addır: öğeyi adıyla
/// arayan her geçit onu bulur. Yazılan ad burada kalır; gölgelemeyi ve
/// kullanıcının yazdığını gösteren iletiyi soran geçit onu okur.
#[derive(Debug, Default, Clone)]
pub struct AliasTable {
    /// Dosya → (takma ad → kök kapsamdaki gerçek ad).
    names: HashMap<FileId, HashMap<String, String>>,
    /// Bağlanmış kullanım: adın konumu ([`use_key`]) → yazılan ve gerçek ad.
    uses: HashMap<Span, AliasUse>,
}

/// Kullanımın anahtarı: adın kaynaktaki konumu, açılım bağlamı olmadan
/// (klonlar aynı konumu taşır). Derleyicinin ürettiği adın konumu sıfır
/// uzunluktadır ve her açılımda başka bir adı gösterebilir: bağlamıyla
/// birlikte anahtardır.
fn use_key(span: Span) -> Span {
    if span.start == span.end {
        span
    } else {
        span.with_ctx(0)
    }
}

/// Takma adla yazılmış bir kullanım.
#[derive(Debug, Clone)]
struct AliasUse {
    written: String,
    real: String,
}

impl AliasUse {
    /// `text` bu kullanımın bağlandığı öğenin adıysa gerçek addan sonraki
    /// eki: öğenin kendisinde boş, monomorfunda (`Gen_8`, `Gen_n1`)
    /// argüman eki.
    fn suffix<'n>(&self, text: &'n str) -> Option<&'n str> {
        let rest = text.strip_prefix(self.real.as_str())?;
        let argument = |r: &str| r.starts_with(|c: char| c == 'n' || c.is_ascii_digit());
        (rest.is_empty() || rest.strip_prefix('_').is_some_and(argument)).then_some(rest)
    }
}

impl AliasTable {
    /// Dosya kapsamlarından kurar. Tek çağıran `parse_unit`'tir.
    pub fn new(scopes: &FileScopes) -> Self {
        let mut names: HashMap<FileId, HashMap<String, String>> = HashMap::new();
        for (&file, scope) in scopes {
            for (local, (_, item, _)) in &scope.origin {
                if local != item {
                    let of_file = names.entry(file).or_default();
                    of_file.insert(local.clone(), item.clone());
                }
            }
        }
        AliasTable {
            names,
            uses: HashMap::new(),
        }
    }

    /// Birimde takma ad yok mu?
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// `file`da takma ad olan `local`in gerçek adı.
    pub fn real(&self, file: FileId, local: &str) -> Option<&str> {
        self.names.get(&file)?.get(local).map(String::as_str)
    }

    /// `file`ın `real` adlı kök öğeye verdiği takma ad; birden çoksa
    /// sıralamada ilki (çıktı her koşuda aynı).
    pub fn alias_of(&self, file: FileId, real: &str) -> Option<&str> {
        self.names
            .get(&file)?
            .iter()
            .filter(|(_, r)| r.as_str() == real)
            .map(|(alias, _)| alias.as_str())
            .min()
    }

    /// `name` bir takma adsa onu gerçek öğeye bağlar: metni gerçek ad olur,
    /// yazılan ad tabloda kalır.
    pub fn bind(&mut self, name: &mut Name) {
        let Some(real) = self.real(name.span.file, &name.text).map(str::to_string) else {
            return;
        };
        let written = std::mem::replace(&mut name.text, real.clone());
        self.uses
            .insert(use_key(name.span), AliasUse { written, real });
    }

    /// Bağlanmış kullanımların konum anahtarları (açılım bağlamı sıfır).
    pub fn bound_spans(&self) -> impl Iterator<Item = Span> + '_ {
        self.uses.keys().copied()
    }

    /// Derleyicinin `to` konumunda ürettiği ad `from`un kopyasıdır: bağlama
    /// kopyada da geçerlidir (otomatik kontratlar).
    pub fn copy_use(&mut self, from: &Name, to: Span) {
        let Some(bound) = self.use_of(from.span).cloned() else {
            return;
        };
        self.uses.insert(use_key(to), bound);
    }

    /// Konumdaki kullanım. Sıfır uzunluklu konum açılımda klonlanmışsa
    /// kayıt kaynağın bağlamındadır.
    fn use_of(&self, span: Span) -> Option<&AliasUse> {
        self.uses
            .get(&use_key(span))
            .or_else(|| self.uses.get(&span.with_ctx(0)))
    }

    /// Bağlanmış kullanımda yazılan ad (monomorfta argüman ekiyle); ad
    /// takma adla bağlanmamışsa `None`.
    pub fn written(&self, name: &Name) -> Option<Cow<'_, str>> {
        let bound = self.use_of(name.span)?;
        Some(match bound.suffix(&name.text)? {
            "" => Cow::Borrowed(bound.written.as_str()),
            suffix => Cow::Owned(format!("{}{suffix}", bound.written)),
        })
    }
}

impl SourceFile {
    /// Birimin kök kapsam süzgeci.
    pub fn root_filter(&self) -> RootFilter<'_> {
        RootFilter::new(self.file_scopes.as_ref(), &self.import_aliases)
    }

    /// Ad, içe aktarılan bir kök öğeye takma adla mı bağlandı? Öyleyse
    /// aynı adlı bir yerel bildirim onu yakalamaz.
    pub fn is_alias_use(&self, name: &Name) -> bool {
        self.import_aliases.written(name).is_some()
    }

    /// Kullanıcının yazdığı ad: takma adla bağlanan kullanımda takma ad,
    /// değilse adın kendisi (blok yerelinin iç adı gösterilmez,
    /// [`written_name`]).
    pub fn written_name<'n>(&'n self, name: &'n Name) -> Cow<'n, str> {
        self.import_aliases
            .written(name)
            .unwrap_or_else(|| Cow::Borrowed(written_name(&name.text)))
    }

    /// `real` adlı kök öğenin `file`da yazılabilen adı: öğe orada yalnız
    /// takma adla görünüyorsa takma ad (`use a::St as T`'de `T`), değilse
    /// gerçek adı. Yazılacak kaynağı veren yardım bunu kullanır; öğeyi
    /// tanımından anlatan ileti gerçek adı gösterir (ADR-0181 Karar 7,
    /// #725).
    pub fn visible_name<'n>(&'n self, file: FileId, real: &'n str) -> &'n str {
        let Some(alias) = self.import_aliases.alias_of(file, real) else {
            return real;
        };
        let imported = self
            .file_scopes
            .as_ref()
            .and_then(|scopes| scopes.get(&file))
            .is_some_and(|scope| scope.visible.contains_key(real));
        let own = self.items.iter().any(|&i| {
            item_name(&self.items_arena[i].kind)
                .is_some_and(|n| n.text == real && n.span.file == file)
        });
        if imported || own {
            real
        } else {
            alias
        }
    }

    /// Tek parçalı yolun adı, neye bağlandığına bakmadan.
    pub fn path_name(&self, e: Idx<Expr>) -> Option<&str> {
        self.single_segment(e).map(|name| name.text.as_str())
    }

    /// Bir yereli (port, register, `let`, örnek, parametre) adlandırabilen
    /// tek parçalı yolun adı. Takma adla bağlanmış yol kök öğeyi
    /// adlandırır: metni bir yerelin adıyla aynı olsa da yerel ad değildir
    /// (ADR-0181). Yerelleri adıyla arayan geçitler buradan sorar.
    pub fn local_name(&self, e: Idx<Expr>) -> Option<&str> {
        self.single_segment(e)
            .filter(|name| !self.is_alias_use(name))
            .map(|name| name.text.as_str())
    }

    /// [`Self::local_name`], açılmış ağaçta: `root_paths` fn açılımının ve
    /// struct indirgemesinin kullanım yerine taşıdığı kök kapsam yollarıdır
    /// (#154). Takma ad yolun kendisinden okunur ve kopyalarında da
    /// geçerlidir; taşınmış yol yalnız düğümünden tanınır. Yolun bir yereli
    /// adlandırıp adlandırmadığı açılımdan sonra buradan sorulur.
    pub fn local_name_in(&self, root_paths: &HashSet<Idx<Expr>>, e: Idx<Expr>) -> Option<&str> {
        self.local_name(e).filter(|_| !root_paths.contains(&e))
    }

    fn single_segment(&self, e: Idx<Expr>) -> Option<&Name> {
        match &self.exprs[e].kind {
            ExprKind::Path(path) => match path.segments.as_slice() {
                [name] => Some(name),
                _ => None,
            },
            _ => None,
        }
    }
}

/// Kök kapsam süzgeci. `scopes` yoksa (tek dosya) süzgeç yoktur: her kök
/// öğe görünür.
#[derive(Debug, Clone, Copy)]
pub struct RootFilter<'a> {
    scopes: Option<&'a FileScopes>,
    aliases: &'a AliasTable,
}

impl<'a> RootFilter<'a> {
    pub fn new(scopes: Option<&'a FileScopes>, aliases: &'a AliasTable) -> Self {
        RootFilter { scopes, aliases }
    }

    /// `name`in adlandırdığı kök öğenin adı; `def_file` kök adın tanım
    /// dosyasını verir. Takma adla bağlanmış kullanım görünürdür, bağlanmamış
    /// ad dosyasının kapsamında süzülür.
    pub fn visible_root(
        &self,
        name: &'a Name,
        def_file: impl Fn(&str) -> Option<FileId>,
    ) -> Option<&'a str> {
        let local = name.text.as_str();
        if self.aliases.written(name).is_some() {
            return def_file(local).map(|_| local);
        }
        let root = self.root_name(name.span.file, local);
        self.sees(name.span.file, local, def_file(root)?)
            .then_some(root)
    }

    /// `file`da yazılan yalın `local` adının kök kapsamdaki adı: takma ad
    /// (`use a::B as C`'de `C`) gerçek ada (`B`) açılır.
    pub fn root_name<'n>(&self, file: FileId, local: &'n str) -> &'n str
    where
        'a: 'n,
    {
        self.aliases.real(file, local).unwrap_or(local)
    }

    /// `def_file`da tanımlı kök öğe, `file`da `local` yerel adıyla görünür
    /// mü? Kendi dosyasının öğesi her zaman; başka dosyanınki yalnız o
    /// dosyadan getirilmişse (monomorf örnek şablon adıyla).
    pub fn sees(&self, file: FileId, local: &str, def_file: FileId) -> bool {
        let Some(scopes) = self.scopes else {
            return true;
        };
        if def_file == file {
            return true;
        }
        scopes.get(&file).is_some_and(|s| {
            s.visible.get(local) == Some(&def_file)
                || s.visible.get(mono_base(local)) == Some(&def_file)
        })
    }

    /// `file`da `local` adıyla görünen aday: `candidates` kök adı aynı
    /// olan öğelerdir (tanım dosyası, değer). Aynı ad iki dosyada E1003'tür
    /// (ADR-0042 §4); yine de görünen tanım seçilir, öteki asla.
    pub fn pick<T: Copy>(
        &self,
        file: FileId,
        local: &str,
        candidates: &[(FileId, T)],
    ) -> Option<T> {
        candidates
            .iter()
            .find(|(def_file, _)| self.sees(file, local, *def_file))
            .map(|&(_, v)| v)
    }
}

/// AST öğesinin adı (test/hata öğeleri adsızdır).
pub fn item_name(kind: &ItemKind) -> Option<&Name> {
    match kind {
        ItemKind::Module(m) => Some(&m.name),
        ItemKind::Domain(d) => Some(&d.name),
        ItemKind::Fn(f) => Some(&f.name),
        ItemKind::Struct(s) => Some(&s.name),
        ItemKind::Enum(e) => Some(&e.name),
        ItemKind::Const(c) => Some(&c.name),
        ItemKind::TypeAlias(t) => Some(&t.name),
        ItemKind::Extern(x) => Some(&x.name),
        ItemKind::Test(_) | ItemKind::Error => None,
    }
}

/// `Fifo_8_16` → `Fifo`: monomorfizasyon son ekini (`_<sayı>`*) atar.
pub fn mono_base(name: &str) -> &str {
    let mut base = name;
    while let Some((head, tail)) = base.rsplit_once('_') {
        if tail.is_empty() || !tail.bytes().all(|b| b.is_ascii_digit()) {
            break;
        }
        base = head;
    }
    base
}

#[cfg(test)]
mod tests {
    use super::*;
    use volt_span::Span;

    fn scopes() -> FileScopes {
        // Dosya 1, dosya 0'dan `X`'i `J` adıyla ve `Fifo`'yu getirir.
        let mut s = FileScope::default();
        s.visible.insert("J".into(), FileId(0));
        s.visible.insert("Fifo".into(), FileId(0));
        s.origin.insert(
            "J".into(),
            (
                vec!["lib".into()],
                "X".into(),
                Name {
                    text: "J".into(),
                    span: Span::new(FileId(1), 0, 1),
                },
            ),
        );
        HashMap::from([(FileId(1), s)])
    }

    #[test]
    fn own_file_items_are_always_visible() {
        let s = scopes();
        let a = AliasTable::new(&s);
        let v = RootFilter::new(Some(&s), &a);
        assert!(v.sees(FileId(1), "K", FileId(1)));
        assert!(v.sees(FileId(2), "K", FileId(2)));
    }

    #[test]
    fn other_file_items_are_visible_only_when_imported_from_that_file() {
        let s = scopes();
        let a = AliasTable::new(&s);
        let v = RootFilter::new(Some(&s), &a);
        assert!(v.sees(FileId(1), "J", FileId(0)));
        assert!(!v.sees(FileId(1), "K", FileId(0)));
        // Getirilen ad başka bir dosyanın aynı adlı öğesini açmaz.
        assert!(!v.sees(FileId(1), "J", FileId(2)));
        // Getirmeyen dosya hiçbir dış öğeyi görmez.
        assert!(!v.sees(FileId(2), "J", FileId(0)));
    }

    #[test]
    fn monomorph_inherits_the_template_import() {
        let s = scopes();
        let a = AliasTable::new(&s);
        let v = RootFilter::new(Some(&s), &a);
        assert!(v.sees(FileId(1), "Fifo_8_16", FileId(0)));
        assert!(!v.sees(FileId(1), "Fifo_8_16", FileId(2)));
    }

    #[test]
    fn alias_maps_to_the_root_name_only_in_its_file() {
        let s = scopes();
        let a = AliasTable::new(&s);
        let v = RootFilter::new(Some(&s), &a);
        assert_eq!(v.root_name(FileId(1), "J"), "X");
        assert_eq!(v.root_name(FileId(1), "K"), "K");
        assert_eq!(v.root_name(FileId(0), "J"), "J");
    }

    #[test]
    fn without_unit_scopes_everything_is_visible() {
        let a = AliasTable::default();
        let v = RootFilter::new(None, &a);
        assert!(v.sees(FileId(1), "K", FileId(0)));
        assert_eq!(v.root_name(FileId(1), "J"), "J");
    }

    fn name(text: &str, file: u32, start: u32, ctx: u16) -> Name {
        Name {
            text: text.into(),
            span: Span::new(FileId(file), start, start + 1).with_ctx(ctx),
        }
    }

    #[test]
    fn a_bound_use_carries_the_real_name_and_keeps_the_written_one() {
        let mut a = AliasTable::new(&scopes());
        assert!(!a.is_empty());
        let mut j = name("J", 1, 40, 0);
        assert_eq!(a.written(&j), None);
        a.bind(&mut j);
        assert_eq!(j.text, "X");
        assert_eq!(a.written(&j).as_deref(), Some("J"));
        // Açılım klonu aynı konumu başka bağlamla taşır.
        assert_eq!(a.written(&name("X", 1, 40, 3)).as_deref(), Some("J"));
        // Elle yazılmış gerçek ad ve aynı konumu paylaşan başka ad değil.
        assert_eq!(a.written(&name("X", 1, 50, 0)), None);
        assert_eq!(a.written(&name("J", 1, 40, 0)), None);
    }

    #[test]
    fn a_copied_name_keeps_the_binding_at_its_own_position() {
        let mut a = AliasTable::new(&scopes());
        let mut j = name("J", 1, 40, 0);
        a.bind(&mut j);
        // Üretilen adın konumu sıfır uzunlukta, açılım bağlamı 3.
        let at = |ctx: u16| Span::new(FileId(1), 60, 60).with_ctx(ctx);
        a.copy_use(&j, at(3));
        let copy = |ctx: u16| Name {
            text: "X".into(),
            span: at(ctx),
        };
        assert_eq!(a.written(&copy(3)).as_deref(), Some("J"));
        // Başka açılımın aynı konumdaki adı bağlı değil.
        assert_eq!(a.written(&copy(4)), None);
        assert_eq!(a.written(&copy(0)), None);
        // Bağlı olmayan adın kopyası da bağlı değil.
        a.copy_use(&name("X", 1, 50, 0), at(5));
        assert_eq!(a.written(&copy(5)), None);
    }

    #[test]
    fn only_an_alias_of_the_file_is_bound() {
        let mut a = AliasTable::new(&scopes());
        for (text, file) in [("K", 1), ("J", 0), ("Fifo", 1)] {
            let mut n = name(text, file, 40, 0);
            a.bind(&mut n);
            assert_eq!(n.text, text);
            assert_eq!(a.written(&n), None);
        }
    }

    #[test]
    fn a_monomorph_of_a_bound_template_keeps_the_alias_with_its_arguments() {
        let mut a = AliasTable::new(&scopes());
        a.bind(&mut name("J", 1, 40, 0));
        let written = |t: &str| a.written(&name(t, 1, 40, 0)).map(Cow::into_owned);
        assert_eq!(written("X_8_16").as_deref(), Some("J_8_16"));
        assert_eq!(written("X_n1").as_deref(), Some("J_n1"));
        assert_eq!(written("X_tra"), None);
        assert_eq!(written("X2"), None);
    }

    #[test]
    fn visible_root_names_the_item_behind_a_bound_and_an_unbound_name() {
        let s = scopes();
        let mut a = AliasTable::new(&s);
        let defs = |n: &str| (n == "X").then_some(FileId(0));
        let (free, mut bound) = (name("J", 1, 40, 0), name("J", 1, 60, 0));
        a.bind(&mut bound);
        let v = RootFilter::new(Some(&s), &a);
        assert_eq!(v.visible_root(&free, defs), Some("X"));
        assert_eq!(v.visible_root(&bound, defs), Some("X"));
        // Getirilmemiş gerçek ad görünmez; tanımı olmayan ad da.
        assert_eq!(v.visible_root(&name("X", 1, 70, 0), defs), None);
        assert_eq!(v.visible_root(&bound, |_| None), None);
    }

    #[test]
    fn pick_takes_the_visible_candidate() {
        let s = scopes();
        let a = AliasTable::new(&s);
        let v = RootFilter::new(Some(&s), &a);
        let c = [(FileId(2), 'a'), (FileId(0), 'b')];
        assert_eq!(v.pick(FileId(1), "J", &c), Some('b'));
        assert_eq!(v.pick(FileId(2), "J", &c), Some('a'));
        assert_eq!(v.pick(FileId(3), "J", &c), None);
    }

    #[test]
    fn mono_base_strips_numeric_suffixes_only() {
        assert_eq!(mono_base("Fifo_8_16"), "Fifo");
        assert_eq!(mono_base("Fifo"), "Fifo");
        assert_eq!(mono_base("uart_tx"), "uart_tx");
        assert_eq!(mono_base("Shift_reg_4"), "Shift_reg");
        assert_eq!(mono_base("x_"), "x_");
        assert_eq!(mono_base("_"), "_");
    }
}
