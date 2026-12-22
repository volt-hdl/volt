//! `@mmio` register haritası desugar'ı (ADR-0044).
//!
//! `@mmio(base, bus)` modülündeki `@reg(...) ad : { alanlar }`
//! bildirimleri parser sonunda tüketilir: AXI4-Lite slave arayüzü
//! (bundle portlar, ADR-0039), register saklayıcıları, adres çözümleme,
//! okuma çoklayıcısı, yazma mantığı ve otomatik kontratlar VOLT KAYNAK
//! METNİ olarak üretilir, kendi sentetik `FileId`'siyle ayrıştırılıp
//! modüle eklenir. Gövde ve kontratlardaki `regs.reg.alan` erişimleri
//! saklayıcıya yeniden yazılır. İsim çözümleme, tip denetimi ve SV
//! üretimi `@reg`'i HİÇ görmez (ADR-0038'in silme ilkesi).
//!
//! Sahiplik ve saklama:
//! - `volatile` olmayan, yazılabilir register BUS'a aittir: tam 32 bitlik
//!   `reg mmio_<reg> : u32` (rezerve bitler dahil — böylece `w_data` ve
//!   `w_strb`'nin her biti kullanılır, Verilator -Wall temiz kalır);
//!   okuma görünümü rezerve bitleri maskeler. RTL alanı `mmio_<reg>[hi:lo]`
//!   dilimiyle OKUR, yazması E4006.
//! - `volatile` register DONANIMA aittir: alan başına saklayıcı
//!   (`reg mmio_<reg>_<alan> : T`), RTL `<=` ile yazar, bus okur; `@w1c`
//!   alanı yazılım 1 yazınca temizlenir.
//! - ReadOnly + volatile olmayan register SABİTTİR: kimse yazmaz,
//!   sıfırlama değerini (0) okur; alanları `let` sabitidir.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use volt_ast::alias::{signal_class, SignalClass};
use volt_ast::bit_width::Scalar;
use volt_ast::local_names::LocalRenamer;
use volt_ast::mmio::{FieldDesc, FieldKind, RegAccess, RegDesc, RegMap};
use volt_ast::mmio_names::Origin;
use volt_ast::{
    AttrArg, Block, BlockStmt, ElseBranch, Expr, ExprKind, Idx, IfStmt, ItemKind, LValue,
    LValueSuffix, MatchArmBody, MmioRegDecl, Name, NumBase, Path, Stmt, StmtKind, TypeRef,
    TypeRefKind,
};
use volt_diagnostics::{lstr, Diagnostic, ErrorCode, LabeledSpan, NoteKind};
use volt_span::{FileId, Span};

use super::desugar::{collect_arm_idxs, expr_children, lvalue_suffix_exprs};
use super::mmio_bundles::{render_bundles, render_ports, Bundle};
use super::mono::scope::{duplicate_definition, Roots, Scopes};
use super::mono::unroll::decl_name;
use super::{GeneratedSource, Parser};

/// Register sözcüğü genişliği (AXI4-Lite veri yolu).
const WORD_BITS: u32 = 32;
/// Sentetik modülün adı — gövdesi kullanıcı modülüne aktarılır, kendisi
/// arenadan çıkarılır.
const SYNTH_MODULE: &str = "__VoltMmio";
/// Kullanıcı tarafındaki register tutamacı: `regs.control.enable`.
const REGS_HANDLE: &str = "regs";
/// Üretilen tüm isimlerin öneki.
const PREFIX: &str = "mmio_";
/// Desteklenen tek bus.
const BUS_AXI4LITE: &str = "AXI4Lite";
/// Tanınan `@reg` erişim türleri.
const ACCESS_NAMES: &[&str] = &["ReadWrite", "ReadOnly", "WriteOnly"];
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Access {
    ReadWrite,
    ReadOnly,
    WriteOnly,
}

impl Access {
    fn readable(self) -> bool {
        self != Access::WriteOnly
    }
    fn writable(self) -> bool {
        self != Access::ReadOnly
    }
}

/// Alan tipi (genişliğiyle); AXI bundle alanları da bununla yazılır
/// (`mmio_bundles`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FieldTy {
    Bool,
    Bits(u32),
    UInt(u32),
}

impl FieldTy {
    fn width(self) -> u32 {
        match self {
            FieldTy::Bool => Scalar::Bool.bits(),
            FieldTy::Bits(w) | FieldTy::UInt(w) => w,
        }
    }

    /// Volt tip yazımı (`bool`, `bits<8>`, `u8`).
    pub(super) fn volt(self) -> String {
        match self {
            FieldTy::Bool => "bool".to_string(),
            FieldTy::Bits(w) => format!("bits<{w}>"),
            FieldTy::UInt(w) => format!("u{w}"),
        }
    }

    /// Sıfır sabiti: `bits<N>` literal kabul etmez, genişliği bilinen
    /// bir kaynaktan açık dönüşüm gerekir (uyarısız: yalnız genişleme).
    fn zero(self) -> String {
        match self {
            FieldTy::Bool => "false".to_string(),
            FieldTy::UInt(_) => "0".to_string(),
            FieldTy::Bits(8) => "0u8 as bits<8>".to_string(),
            FieldTy::Bits(w) if w > 8 => format!("(0u8 as u{w}) as bits<{w}>"),
            FieldTy::Bits(w) => format!("((false as u1) as u{w}) as bits<{w}>"),
        }
    }
}

#[derive(Debug)]
struct FieldInfo {
    /// `@reserved` alanında None.
    name: Option<String>,
    /// Adın konumu (E1014); `@reserved` alanında None.
    name_span: Option<Span>,
    lo: u32,
    ty: FieldTy,
    self_clearing: bool,
    w1c: bool,
    /// `///` doc yorumu — yalnız yazılım tarafına (ADR-0053) aktarılır.
    doc: Option<String>,
}

impl FieldInfo {
    fn mask(&self) -> u64 {
        ((1u64 << self.ty.width()) - 1) << self.lo
    }
}

/// Register sahipliği — saklama biçimini belirler (modül belgesi).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    /// Tam sözcük `reg mmio_<reg> : u32`; alanlar dilim görünümü.
    Bus,
    /// Alan başına `reg`; RTL yazar.
    Hardware,
    /// Alan başına `let` sabiti (0).
    Const,
}

#[derive(Debug)]
struct RegInfo {
    name: String,
    /// `base + offset` — tam 32 bit adres karşılaştırması.
    addr: u64,
    /// `@reg(offset = ...)` — yazılım haritası taban göreli offset ister.
    offset: u64,
    access: Access,
    fields: Vec<FieldInfo>,
    owner: Owner,
    span: Span,
    /// Register adının konumu (E1014).
    name_span: Span,
    /// `///` doc yorumu — yazılım tarafına (ADR-0053) aktarılır.
    doc: Option<String>,
}

impl RegInfo {
    fn named(&self) -> impl Iterator<Item = &FieldInfo> {
        self.fields.iter().filter(|f| f.name.is_some())
    }
    fn field(&self, name: &str) -> Option<&FieldInfo> {
        self.named().find(|f| f.name.as_deref() == Some(name))
    }
    fn has_w1c(&self) -> bool {
        self.named().any(|f| f.w1c)
    }
    /// Adlandırılmış alan bitlerinin maskesi (rezerve bitler 0 okur).
    fn read_mask(&self) -> u64 {
        self.named().fold(0, |m, f| m | f.mask())
    }
    fn word(&self) -> String {
        format!("{PREFIX}{}", self.name)
    }
    fn rd(&self) -> String {
        format!("{PREFIX}{}_rd", self.name)
    }
}

/// RTL'e açılan haritanın yazılım tarafı kopyası (ADR-0053): aynı
/// `RegInfo` listesinden üretilir, bu yüzden sürücü ile RTL ayrışamaz.
fn regmap(module: &str, base: u64, doc: Option<String>, regs: &[RegInfo]) -> RegMap {
    let registers = regs
        .iter()
        .map(|r| RegDesc {
            name: r.name.clone(),
            offset: r.offset,
            address: r.addr,
            access: match r.access {
                Access::ReadWrite => RegAccess::ReadWrite,
                Access::ReadOnly => RegAccess::ReadOnly,
                Access::WriteOnly => RegAccess::WriteOnly,
            },
            volatile: r.owner == Owner::Hardware,
            doc: r.doc.clone(),
            fields: r
                .fields
                .iter()
                .map(|f| FieldDesc {
                    name: f.name.clone().unwrap_or_else(|| "_reserved".to_string()),
                    lsb: f.lo,
                    width: f.ty.width(),
                    kind: match f.ty {
                        FieldTy::Bool => FieldKind::Bool,
                        FieldTy::Bits(_) => FieldKind::Bits,
                        FieldTy::UInt(_) => FieldKind::UInt,
                    },
                    reserved: f.name.is_none(),
                    self_clearing: f.self_clearing,
                    w1c: f.w1c,
                    doc: f.doc.clone(),
                })
                .collect(),
        })
        .collect();
    RegMap {
        module: module.to_string(),
        base,
        bus: BUS_AXI4LITE.to_string(),
        doc,
        registers,
    }
}

/// Çarpışma kaynağının okunur adı ve konumu; üretici adında `None`.
fn origin_of(map: &RegMap, infos: &[RegInfo], o: Origin) -> Option<(String, Span)> {
    match o {
        Origin::Generator(_) => None,
        Origin::Register(i) => Some((
            format!("register '{}'", map.registers[i].name),
            infos[i].name_span,
        )),
        Origin::Field(i, j) => Some((
            format!(
                "field '{}.{}'",
                map.registers[i].name, map.registers[i].fields[j].name
            ),
            infos[i].fields[j].name_span?,
        )),
    }
}

fn flat_name(reg: &str, field: &str) -> String {
    format!("{PREFIX}{reg}_{field}")
}

/// `regs.<reg>.<alan>` için yeniden yazım hedefi.
#[derive(Debug, Clone)]
enum Rewrite {
    /// Düz isim (donanım saklayıcısı ya da sabit).
    Name(String),
    /// Bus sözcüğünün dilimi: `mmio_<reg>[hi:lo]` (+ `as uN`).
    View { word: String, lo: u32, ty: FieldTy },
}

/// Üretilen ve ayrıştırılmış parçalar.
struct Generated {
    ports: Vec<volt_ast::Port>,
    contracts: Vec<volt_ast::Contract>,
    /// Bildirimler (reg/let) — kullanıcı gövdesinin ÖNÜNE girer.
    head: Vec<Idx<Stmt>>,
    /// on bloğu + çıkış atamaları — kullanıcı gövdesinin ARKASINA.
    tail: Vec<Idx<Stmt>>,
    /// `@w1c` temizleme blokları (düz alan adı, on deyimi).
    w1c: Vec<(String, Idx<Stmt>)>,
}

/// Beş parçalı tanı kısayolu: kod, konum, açıklama, etiket, öneri.
fn err(code: ErrorCode, span: Span, msg: String, label: String, help: String) -> Diagnostic {
    Diagnostic::error(code, msg, LabeledSpan::primary(span, label), help)
}

/// Adın üretilen sürücüde nasıl göründüğü (E1013 etiketi).
#[derive(Clone, Copy)]
enum SwName {
    Module,
    Register,
    Field,
}

/// Yinelenen niteliğin sahibi (E1003 iletisi).
#[derive(Clone, Copy)]
enum AttrOwner {
    Module,
    Register,
}

impl Parser<'_> {
    /// ADR-0078: `@mmio` adı üretilen Rust/C sürücüsünde işlev, parametre
    /// ya da tip adı olur; Rust, C ya da C++ anahtar sözcüğüyse E1013.
    fn check_sw_name(&mut self, name: &volt_ast::Name, kind: SwName) {
        let Some(lang) = volt_ast::reserved::sw_keyword_language(&name.text) else {
            return;
        };
        let n = &name.text;
        let label = match kind {
            SwName::Module => {
                lstr!(en: "register map module (a Rust struct)"; tr: "register haritası modülü (Rust struct'ı)")
            }
            SwName::Register => {
                lstr!(en: "register (driver method name)"; tr: "register (sürücü metot adı)")
            }
            SwName::Field => {
                lstr!(en: "field (driver method and parameter name)"; tr: "alan (sürücü metot ve parametre adı)")
            }
        };
        // Desugar geçidi kaskad penceresini kullanmaz (push_diag, #206):
        // her ad kendi tanısını alır.
        self.push_diag(err(
            ErrorCode::E1013,
            name.span,
            lstr!(en: "'{n}' is a {lang} keyword; the generated register-map driver would not compile"; tr: "'{n}' bir {lang} anahtar sözcüğü; üretilen register haritası sürücüsü derlenmez"),
            label,
            lstr!(en: "rename it, for example '{n}_' (@mmio names reach the Rust and C drivers verbatim; see volt explain E1013)"; tr: "yeniden adlandırın, örneğin '{n}_' (@mmio adları Rust ve C sürücülerine aynen iner; bkz. volt explain E1013)"),
        ));
    }

    /// ADR-0079 §2: iki `@mmio` adı (ya da bir ad ile üreticinin kendi adı)
    /// Rust/C sürücüsünde aynı tanımlayıcıya inerse E1014. Kural
    /// `volt_ast::mmio_names` — üreticilerle aynı kaynak.
    fn check_driver_names(&mut self, map: &RegMap, infos: &[RegInfo]) {
        for c in volt_ast::mmio_names::collisions(map) {
            // Anahtar sözcük olan ad zaten E1013 aldı; aynı ada ikinci tanı yok.
            if volt_ast::reserved::sw_keyword_language(&c.ident).is_some() {
                continue;
            }
            let Some((second, second_span)) = origin_of(map, infos, c.second) else {
                continue;
            };
            let (lang, ident) = (c.lang.name(), c.ident.as_str());
            let first = origin_of(map, infos, c.first);
            let (msg, label, help) = match (&first, c.first) {
                (Some((f, _)), _) => (
                    lstr!(en: "{second} and {f} both generate the {lang} identifier '{ident}' in the register-map driver"; tr: "{second} ve {f} register haritası sürücüsünde aynı {lang} tanımlayıcısını üretiyor: '{ident}'"),
                    lstr!(en: "generates '{ident}' a second time"; tr: "'{ident}' tanımlayıcısını ikinci kez üretiyor"),
                    lstr!(en: "rename one of them; Volt does not rename driver names behind your back (see volt explain E1014)"; tr: "ikisinden birini yeniden adlandırın; Volt sürücü adlarını arkanızdan değiştirmez (bkz. volt explain E1014)"),
                ),
                (None, Origin::Generator(what)) => (
                    lstr!(en: "{second} generates the {lang} identifier '{ident}', which the register-map driver already uses for {what}"; tr: "{second} {lang} tanımlayıcısı '{ident}' üretiyor; register haritası sürücüsü bu adı zaten kullanıyor ({what})"),
                    lstr!(en: "generates '{ident}'"; tr: "'{ident}' üretiyor"),
                    lstr!(en: "rename it; the driver's own names are fixed (see volt explain E1014)"; tr: "yeniden adlandırın; sürücünün kendi adları sabittir (bkz. volt explain E1014)"),
                ),
                (None, _) => continue,
            };
            let mut d = err(ErrorCode::E1014, second_span, msg, label, help);
            if let Some((_, span)) = first {
                d = d.with_secondary(
                    span,
                    lstr!(en: "also generates '{ident}'"; tr: "'{ident}' tanımlayıcısını bu da üretiyor"),
                );
            }
            // Desugar geçidi: pencere yok (push_diag, #206).
            self.push_diag(d);
        }
    }

    /// İki `@mmio` modülü aynı sürücü dosyasına (`build/sw/<kök>.*`) inerse
    /// ikincisi birincinin dosyalarının üzerine yazardı: E1014.
    fn check_driver_stem(
        &mut self,
        item: Idx<volt_ast::Item>,
        module: &str,
        stems: &mut Vec<(String, String)>,
    ) {
        let stem = volt_ast::mmio_names::file_stem(module);
        let ItemKind::Module(m) = &self.ast.items_arena[item].kind else {
            return;
        };
        let span = m.name.span;
        if let Some((_, other)) = stems.iter().find(|(s, _)| *s == stem) {
            let other = other.clone();
            self.push_diag(err(
                ErrorCode::E1014,
                span,
                lstr!(en: "@mmio modules '{other}' and '{module}' both write the driver files build/sw/{stem}.*"; tr: "@mmio modülleri '{other}' ve '{module}' aynı sürücü dosyalarını yazıyor: build/sw/{stem}.*"),
                lstr!(en: "would overwrite the driver of '{other}'"; tr: "'{other}' sürücüsünün üzerine yazardı"),
                lstr!(en: "rename one module so that the snake_case names differ (see volt explain E1014)"; tr: "snake_case adları ayrışacak şekilde bir modülü yeniden adlandırın (bkz. volt explain E1014)"),
            ));
        } else {
            stems.push((stem, module.to_string()));
        }
    }

    /// Birimdeki tüm `@mmio` modüllerini açar; `@mmio` olmayan modüldeki
    /// `@reg` bildirimlerini E0015 ile düşürür.
    pub(crate) fn desugar_mmio(&mut self) {
        let items: Vec<_> = self.ast.items.clone();
        // ADR-0079 §2: birimdeki sürücü dosya kökleri (`build/sw/<kök>.*`).
        let mut stems: Vec<(String, String)> = Vec::new();
        let roots = Roots::default();
        // AXI bundle'ları birimde bir kez (ADR-0191, #220, #244).
        let mut bundles = self.unit_bundles();
        for item in items {
            let regs = match &mut self.ast.items_arena[item].kind {
                ItemKind::Module(m) => std::mem::take(&mut m.mmio_regs),
                _ => continue,
            };
            let mmio = self.ast.items_arena[item]
                .attrs
                .iter()
                .position(|a| a.name.text == "mmio");
            self.report_repeated_mmio(item, mmio);
            let Some(attr_idx) = mmio else {
                for r in &regs {
                    self.push_diag(err(
                        ErrorCode::E0015,
                        r.span,
                        lstr!(en: "'@reg' register '{}' declared in a module without '@mmio'", r.name.text; tr: "'@reg' register'ı '{}' '@mmio' olmayan bir modülde bildirildi", r.name.text),
                        lstr!(en: "no '@mmio' on this module"; tr: "bu modülde '@mmio' yok"),
                        lstr!(en: "write @mmio(base = 0x4000_0000, bus = AXI4Lite) before 'module'"; tr: "'module' önüne @mmio(base = 0x4000_0000, bus = AXI4Lite) yazın"),
                    ));
                }
                continue;
            };
            let Some((base, module_name)) = self.mmio_header(item, attr_idx) else {
                continue;
            };
            if let ItemKind::Module(m) = &self.ast.items_arena[item].kind {
                let name = m.name.clone();
                self.check_sw_name(&name, SwName::Module);
            }
            let infos = self.collect_regs(regs, base);
            self.check_overlap(&infos);
            let clock = self.module_clock(item);
            let from = self.ast.items_arena[item].attrs[attr_idx].span;
            self.report_bundle_clashes(&mut bundles, &module_name, from);
            let text = self.render(&module_name, base, &infos, clock.as_deref(), &bundles);
            let file = FileId(self.next_synthetic);
            self.next_synthetic += 1;
            self.place_bundles(&mut bundles, file);
            let Some(gen) = self.parse_generated(file, &module_name, text, from) else {
                continue;
            };
            let doc = self.ast.items_arena[item].doc.clone();
            let map = regmap(&module_name, base, doc, &infos);
            self.check_driver_names(&map, &infos);
            self.check_driver_stem(item, &module_name, &mut stems);
            self.regmaps.push(map);
            self.rewrite_user_side(item, &infos, from, &roots);
            self.splice(item, gen);
        }
    }

    /// `@mmio(base = ..., bus = ...)` argümanları; hata varsa E0009 ve None.
    fn mmio_header(&mut self, item: Idx<volt_ast::Item>, attr_idx: usize) -> Option<(u64, String)> {
        let name = match &self.ast.items_arena[item].kind {
            ItemKind::Module(m) => m.name.text.clone(),
            _ => return None,
        };
        let args = attr_args(&self.ast.items_arena[item].attrs[attr_idx].args);
        let mut base = 0u64;
        let mut ok = true;
        let mut written: Vec<(Name, Span)> = Vec::new();
        for (arg_name, value) in args {
            let vspan = self.ast.exprs[value].span;
            if self.repeated_arg(&mut written, arg_name.as_ref(), vspan, "@mmio") {
                continue;
            }
            match arg_name.as_ref().map(|n| n.text.as_str()) {
                Some("base") => match self.int_lit(value) {
                    Some(v) if v <= u64::from(u32::MAX) => {
                        base = v;
                        self.check_base_alignment(v, vspan, &name);
                    }
                    _ => {
                        ok = false;
                        self.push_diag(err(
                            ErrorCode::E0009,
                            vspan,
                            lstr!(en: "'base' must be a 32-bit integer literal"; tr: "'base' 32 bitlik bir tam sayı literali olmalı"),
                            lstr!(en: "not a 32-bit literal"; tr: "32 bitlik literal değil"),
                            lstr!(en: "write it as @mmio(base = 0x4000_0000, bus = AXI4Lite)"; tr: "@mmio(base = 0x4000_0000, bus = AXI4Lite) biçiminde yazın"),
                        ));
                    }
                },
                Some("bus") => {
                    let bus = self.path_ident(value);
                    if bus.as_deref() != Some(BUS_AXI4LITE) {
                        ok = false;
                        let shown = bus.unwrap_or_else(|| "?".to_string());
                        self.push_diag(err(
                            ErrorCode::E0009,
                            vspan,
                            lstr!(en: "unsupported bus '{shown}'"; tr: "desteklenmeyen bus '{shown}'"),
                            lstr!(en: "only AXI4Lite is supported"; tr: "yalnız AXI4Lite destekleniyor"),
                            lstr!(en: "write bus = AXI4Lite (the one supported bus adapter)"; tr: "bus = AXI4Lite yazın (desteklenen tek bus adaptörü)"),
                        ));
                    }
                }
                other => {
                    ok = false;
                    let shown = other.unwrap_or("<positional>");
                    self.push_diag(err(
                        ErrorCode::E0009,
                        vspan,
                        lstr!(en: "unknown '@mmio' argument '{shown}'"; tr: "bilinmeyen '@mmio' argümanı '{shown}'"),
                        lstr!(en: "expected base = ... or bus = ..."; tr: "base = ... veya bus = ... bekleniyor"),
                        lstr!(en: "@mmio takes only 'base' and 'bus'"; tr: "@mmio yalnız 'base' ve 'bus' alır"),
                    ));
                }
            }
        }
        ok.then_some((base, name))
    }

    /// ADR-0140'ın kuralı nitelik argümanlarına (ADR-0191): adlı bir
    /// argüman bir kez yazılır; ikinci yazım, değeri ne olursa olsun, E1003
    /// alır ve okunmaz (ilk yazım geçerlidir). Konumsal argüman (`volatile`
    /// bayrağı) değer taşımaz, kurala girmez.
    fn repeated_arg(
        &mut self,
        written: &mut Vec<(Name, Span)>,
        name: Option<&Name>,
        value: Span,
        attr: &str,
    ) -> bool {
        let Some(name) = name else {
            return false;
        };
        let whole = Span::new(name.span.file, name.span.start, value.end).with_ctx(name.span.ctx);
        let Some((_, first)) = written.iter().find(|(n, _)| n.text == name.text) else {
            written.push((name.clone(), whole));
            return false;
        };
        let (key, first) = (name.text.as_str(), *first);
        self.push_diag(
            err(
                ErrorCode::E1003,
                whole,
                lstr!(en: "argument '{key}' is written twice in '{attr}'"; tr: "'{key}' argümanı '{attr}' içinde iki kez yazılmış"),
                lstr!(en: "second '{key}' argument"; tr: "ikinci '{key}' argümanı"),
                lstr!(en: "an argument has one value: keep one of the two '{key}' arguments and remove the other";
                      tr: "bir argümanın tek değeri vardır: iki '{key}' argümanından birini bırakıp ötekini silin"),
            )
            .with_secondary(first, lstr!(en: "'{key}' first written here"; tr: "'{key}' ilk burada yazıldı")),
        );
        true
    }

    /// `@{attr}` niteliğinin ikinci ve sonraki yazımları E1003 (ADR-0191):
    /// ilk nitelik geçerlidir, ötekiler okunmaz.
    fn report_repeated_attr(
        &mut self,
        attrs: &[volt_ast::Attribute],
        attr: &str,
        owner: &str,
        kind: AttrOwner,
    ) {
        let mut found = attrs.iter().filter(|a| a.name.text == attr);
        let Some(first) = found.next().map(|a| a.span) else {
            return;
        };
        let repeats: Vec<Span> = found.map(|a| a.span).collect();
        for span in repeats {
            let (msg, help) = match kind {
                AttrOwner::Module => (
                    lstr!(en: "'@{attr}' is written twice on module '{owner}'"; tr: "'@{attr}' '{owner}' modülünde iki kez yazılmış"),
                    lstr!(en: "a module has one register map: keep one of the two '@{attr}' attributes and remove the other";
                          tr: "bir modülün tek register haritası vardır: iki '@{attr}' niteliğinden birini bırakıp ötekini silin"),
                ),
                AttrOwner::Register => (
                    lstr!(en: "'@{attr}' is written twice on register '{owner}'"; tr: "'@{attr}' '{owner}' register'ında iki kez yazılmış"),
                    lstr!(en: "a register has one place in the map: keep one of the two '@{attr}' attributes and remove the other";
                          tr: "bir register'ın haritada tek yeri vardır: iki '@{attr}' niteliğinden birini bırakıp ötekini silin"),
                ),
            };
            self.push_diag(
                err(
                    ErrorCode::E1003,
                    span,
                    msg,
                    lstr!(en: "second '@{attr}'"; tr: "ikinci '@{attr}'"),
                    help,
                )
                .with_secondary(
                    first,
                    lstr!(en: "'@{attr}' first written here"; tr: "'@{attr}' ilk burada yazıldı"),
                ),
            );
        }
    }

    /// Modülün ikinci `@mmio` niteliği E1003 (`mmio`: ilkinin yeri).
    fn report_repeated_mmio(&mut self, item: Idx<volt_ast::Item>, mmio: Option<usize>) {
        if mmio.is_none() {
            return;
        }
        let ItemKind::Module(m) = &self.ast.items_arena[item].kind else {
            return;
        };
        let name = m.name.text.clone();
        let attrs = self.ast.items_arena[item].attrs.clone();
        self.report_repeated_attr(&attrs, "mmio", &name, AttrOwner::Module);
    }

    /// Register'lar `base + offset`'teki 32 bitlik sözcüklerdir (ADR-0044
    /// §1): `base` 4'ün katıdır, değilse E0015 (offset'in kuralı, ADR-0191).
    /// Açılım sürer: register'ların kendi tanıları da görünür.
    fn check_base_alignment(&mut self, base: u64, span: Span, module: &str) {
        if base.is_multiple_of(4) {
            return;
        }
        self.push_diag(err(
            ErrorCode::E0015,
            span,
            lstr!(en: "base {base:#x} of the @mmio module '{module}' is not 4-byte aligned"; tr: "'{module}' @mmio modülünün base'i {base:#x} 4 bayta hizalı değil"),
            lstr!(en: "not a multiple of 4"; tr: "4'ün katı değil"),
            lstr!(en: "registers are 32-bit words at base + offset: use a base that is a multiple of 4, for example 0x4000_0000";
                  tr: "register'lar base + offset'teki 32 bitlik sözcüklerdir: 4'ün katı bir base kullanın, örneğin 0x4000_0000"),
        ));
    }

    fn int_lit(&self, e: Idx<Expr>) -> Option<u64> {
        match &self.ast.exprs[e].kind {
            ExprKind::IntLit { value, .. } => u64::try_from(*value).ok(),
            _ => None,
        }
    }

    fn path_ident(&self, e: Idx<Expr>) -> Option<String> {
        match &self.ast.exprs[e].kind {
            ExprKind::Path(p) if p.segments.len() == 1 => Some(p.segments[0].text.clone()),
            _ => None,
        }
    }

    /// Alan tipini sınıflandırır (bool / bits<N> / uN; N literal).
    pub(super) fn field_ty(&self, ty: Idx<TypeRef>) -> Option<FieldTy> {
        let lit_width = |e: Idx<Expr>| {
            self.int_lit(e)
                .and_then(|w| u32::try_from(w).ok())
                .filter(|w| (1..=WORD_BITS).contains(w))
        };
        match &self.ast.types[ty].kind {
            TypeRefKind::Bool => Some(FieldTy::Bool),
            TypeRefKind::UInt(w) if u32::from(*w) <= WORD_BITS => {
                Some(FieldTy::UInt(u32::from(*w)))
            }
            TypeRefKind::UIntN(e) => lit_width(*e).map(FieldTy::UInt),
            TypeRefKind::Bits(e) => lit_width(*e).map(FieldTy::Bits),
            _ => None,
        }
    }

    /// `@reg` bildirimlerini doğrular ve RegInfo'ya çevirir; hatalı
    /// register düşer (E0009 argüman, E0015 yerleşim).
    fn collect_regs(&mut self, regs: Vec<MmioRegDecl>, base: u64) -> Vec<RegInfo> {
        let mut out: Vec<RegInfo> = Vec::new();
        let mut names: HashMap<String, Span> = HashMap::new();
        for r in regs {
            let Some(info) = self.collect_reg(&r, base) else {
                continue;
            };
            if let Some(prev) = names.get(&info.name) {
                self.push_diag(
                    err(
                        ErrorCode::E0015,
                        r.name.span,
                        lstr!(en: "register '{}' is declared twice", info.name; tr: "register '{}' iki kez bildirildi", info.name),
                        lstr!(en: "second declaration"; tr: "ikinci bildirim"),
                        lstr!(en: "give each register a unique name"; tr: "her register'a benzersiz bir ad verin"),
                    )
                    .with_secondary(*prev, lstr!(en: "first declaration"; tr: "ilk bildirim")),
                );
                continue;
            }
            names.insert(info.name.clone(), r.name.span);
            out.push(info);
        }
        out
    }

    fn collect_reg(&mut self, r: &MmioRegDecl, base: u64) -> Option<RegInfo> {
        let reg_attr = r.attrs.iter().find(|a| a.name.text == "reg")?;
        self.report_repeated_attr(&r.attrs, "reg", &r.name.text, AttrOwner::Register);
        self.check_sw_name(&r.name, SwName::Register);
        let attr_span = reg_attr.span;
        let args = attr_args(&reg_attr.args);
        let mut offset: Option<u64> = None;
        let mut access = Access::ReadWrite;
        let mut volatile = false;
        let mut ok = true;
        let mut written: Vec<(Name, Span)> = Vec::new();
        for (arg_name, value) in args {
            let vspan = self.ast.exprs[value].span;
            if self.repeated_arg(&mut written, arg_name.as_ref(), vspan, "@reg") {
                continue;
            }
            match arg_name.as_ref().map(|n| n.text.as_str()) {
                Some("offset") => match self.int_lit(value) {
                    Some(v) => offset = Some(v),
                    None => {
                        ok = false;
                        self.push_diag(err(
                            ErrorCode::E0009,
                            vspan,
                            lstr!(en: "'offset' must be an integer literal"; tr: "'offset' bir tam sayı literali olmalı"),
                            lstr!(en: "not a literal"; tr: "literal değil"),
                            lstr!(en: "write it as @reg(offset = 0x04, access = ReadWrite)"; tr: "@reg(offset = 0x04, access = ReadWrite) biçiminde yazın"),
                        ));
                    }
                },
                Some("access") => match self.path_ident(value).as_deref() {
                    Some("ReadWrite") => access = Access::ReadWrite,
                    Some("ReadOnly") => access = Access::ReadOnly,
                    Some("WriteOnly") => access = Access::WriteOnly,
                    other => {
                        ok = false;
                        let shown = other.unwrap_or("?").to_string();
                        let known = ACCESS_NAMES.join(", ");
                        self.push_diag(err(
                            ErrorCode::E0009,
                            vspan,
                            lstr!(en: "unknown access '{shown}'"; tr: "bilinmeyen erişim '{shown}'"),
                            lstr!(en: "expected {known}"; tr: "{known} bekleniyor"),
                            lstr!(en: "write access = ReadWrite, ReadOnly or WriteOnly"; tr: "access = ReadWrite, ReadOnly veya WriteOnly yazın"),
                        ));
                    }
                },
                None if self.path_ident(value).as_deref() == Some("volatile") => volatile = true,
                other => {
                    ok = false;
                    let shown = other.unwrap_or("<positional>").to_string();
                    self.push_diag(err(
                        ErrorCode::E0009,
                        vspan,
                        lstr!(en: "unknown '@reg' argument '{shown}'"; tr: "bilinmeyen '@reg' argümanı '{shown}'"),
                        lstr!(en: "expected offset = ..., access = ... or volatile"; tr: "offset = ..., access = ... veya volatile bekleniyor"),
                        lstr!(en: "@reg takes 'offset', 'access' and the 'volatile' flag"; tr: "@reg yalnız 'offset', 'access' ve 'volatile' bayrağını alır"),
                    ));
                }
            }
        }
        let Some(offset) = offset else {
            self.push_diag(err(
                ErrorCode::E0009,
                attr_span,
                lstr!(en: "'@reg' on '{}' has no 'offset'", r.name.text; tr: "'{}' üzerindeki '@reg' 'offset' içermiyor", r.name.text),
                lstr!(en: "offset is required"; tr: "offset zorunlu"),
                lstr!(en: "write it as @reg(offset = 0x00, access = ReadWrite)"; tr: "@reg(offset = 0x00, access = ReadWrite) biçiminde yazın"),
            ));
            return None;
        };
        if !ok {
            return None;
        }
        if volatile && access != Access::ReadOnly {
            self.push_diag(err(
                ErrorCode::E0009,
                attr_span,
                lstr!(en: "volatile register '{}' must be ReadOnly", r.name.text; tr: "volatile register '{}' ReadOnly olmalı", r.name.text),
                lstr!(en: "bus writes would race the hardware writes"; tr: "bus yazmaları donanım yazmalarıyla yarışırdı"),
                lstr!(en: "write access = ReadOnly, volatile; use a @w1c field for software-cleared flags"; tr: "access = ReadOnly, volatile yazın; yazılımın temizlediği bayraklar için @w1c alanı kullanın"),
            ));
            return None;
        }
        // Toplam 64 bitte de taşabilir (#759): taşan adres, sığmayan adres
        // gibi aralık dışıdır.
        let Some(addr) = base
            .checked_add(offset)
            .filter(|&a| offset % 4 == 0 && a <= u64::from(u32::MAX))
        else {
            self.push_diag(err(
                ErrorCode::E0015,
                attr_span,
                lstr!(en: "offset {offset:#x} of register '{}' is not a 4-byte aligned 32-bit address", r.name.text; tr: "'{}' register'ının offset'i {offset:#x} 4 bayta hizalı 32 bitlik bir adres değil", r.name.text),
                lstr!(en: "misaligned or out-of-range offset"; tr: "hizasız ya da aralık dışı offset"),
                lstr!(en: "registers are 32-bit words: use offsets 0x00, 0x04, 0x08, ..."; tr: "register'lar 32 bitlik sözcüktür: 0x00, 0x04, 0x08, ... offset'lerini kullanın"),
            ));
            return None;
        };
        let owner = if volatile {
            Owner::Hardware
        } else if access.writable() {
            Owner::Bus
        } else {
            Owner::Const
        };
        let fields = self.collect_fields(r, owner)?;
        Some(RegInfo {
            name: r.name.text.clone(),
            addr,
            offset,
            access,
            fields,
            owner,
            span: r.span,
            name_span: r.name.span,
            doc: r.doc.clone(),
        })
    }

    fn collect_fields(&mut self, r: &MmioRegDecl, owner: Owner) -> Option<Vec<FieldInfo>> {
        let mut fields = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut lo = 0u32;
        let mut ok = true;
        for f in &r.fields {
            // Enum alanı (ADR-0074 Karar 6): yazılım tarafının geçersiz
            // kod tasarımı (Rust TryFrom, C doğrulama) ayrı ADR'de.
            if let Some(e) = volt_ast::enum_layout::enum_of_type(&self.ast, f.ty) {
                ok = false;
                let name = e.name.text.clone();
                self.push_diag(err(
                    ErrorCode::E0003,
                    self.ast.types[f.ty].span,
                    lstr!(en: "not supported yet: enum-typed register map field ('{name}')"; tr: "henüz desteklenmiyor: enum tipli register haritası alanı ('{name}')"),
                    lstr!(en: "enum field"; tr: "enum alanı"),
                    lstr!(en: "declare the field as uN and decode it with a match in the module (see volt explain E0003)"; tr: "alanı uN olarak bildirin ve modülde match ile çözün (bkz. volt explain E0003)"),
                ));
                continue;
            }
            let Some(ty) = self.field_ty(f.ty) else {
                ok = false;
                self.push_diag(err(
                    ErrorCode::E0015,
                    self.ast.types[f.ty].span,
                    lstr!(en: "register field type must be bool, bits<N> or uN (N <= 32)"; tr: "register alanı tipi bool, bits<N> veya uN olmalı (N <= 32)"),
                    lstr!(en: "unsupported field type"; tr: "desteklenmeyen alan tipi"),
                    lstr!(en: "write the field as pins : bits<8> or enable : bool"; tr: "alanı pins : bits<8> ya da enable : bool olarak yazın"),
                ));
                continue;
            };
            let mut self_clearing = false;
            let mut w1c = false;
            for a in &f.attrs {
                match a.name.text.as_str() {
                    "reserved" => {}
                    "self_clearing" => self_clearing = true,
                    "w1c" => w1c = true,
                    other => {
                        ok = false;
                        self.push_diag(err(
                            ErrorCode::E0009,
                            a.span,
                            lstr!(en: "'@{other}' is not a register field attribute"; tr: "'@{other}' bir register alanı niteliği değil"),
                            lstr!(en: "expected @reserved, @self_clearing or @w1c"; tr: "@reserved, @self_clearing veya @w1c bekleniyor"),
                            lstr!(en: "remove the attribute, or use one of the field attributes above"; tr: "niteliği kaldırın ya da yukarıdaki alan niteliklerinden birini kullanın"),
                        ));
                    }
                }
            }
            if let Some(n) = &f.name {
                self.check_sw_name(n, SwName::Field);
            }
            let name = f.name.as_ref().map(|n| n.text.clone());
            if let Some(n) = &name {
                if !seen.insert(n.clone()) {
                    ok = false;
                    self.push_diag(err(
                        ErrorCode::E0015,
                        f.span,
                        lstr!(en: "field '{n}' is declared twice in register '{}'", r.name.text; tr: "'{n}' alanı '{}' register'ında iki kez bildirildi", r.name.text),
                        lstr!(en: "duplicate field"; tr: "yinelenen alan"),
                        lstr!(en: "give each field a unique name"; tr: "her alana benzersiz bir ad verin"),
                    ));
                }
            }
            if (self_clearing || w1c) && (name.is_none() || ty != FieldTy::Bool) {
                ok = false;
                self.push_diag(err(
                    ErrorCode::E0009,
                    f.span,
                    lstr!(en: "@self_clearing / @w1c apply only to named bool fields"; tr: "@self_clearing / @w1c yalnız adlandırılmış bool alanlara uygulanır"),
                    lstr!(en: "not a named bool field"; tr: "adlandırılmış bool alan değil"),
                    lstr!(en: "declare the flag as name : bool @w1c"; tr: "bayrağı ad : bool @w1c olarak bildirin"),
                ));
            }
            if w1c && owner != Owner::Hardware {
                ok = false;
                self.push_diag(err(
                    ErrorCode::E0009,
                    f.span,
                    lstr!(en: "@w1c field in a non-volatile register"; tr: "volatile olmayan register'da @w1c alanı"),
                    lstr!(en: "hardware must own the flag"; tr: "bayrağın sahibi donanım olmalı"),
                    lstr!(en: "declare the register as access = ReadOnly, volatile"; tr: "register'ı access = ReadOnly, volatile olarak bildirin"),
                ));
            }
            if self_clearing && owner != Owner::Bus {
                ok = false;
                self.push_diag(err(
                    ErrorCode::E0009,
                    f.span,
                    lstr!(en: "@self_clearing field in a register the bus cannot write"; tr: "bus'ın yazamadığı register'da @self_clearing alanı"),
                    lstr!(en: "nothing would ever set it"; tr: "onu hiçbir şey kuramazdı"),
                    lstr!(en: "self-clearing fields live in ReadWrite or WriteOnly, non-volatile registers"; tr: "self-clearing alanlar ReadWrite ya da WriteOnly, volatile olmayan register'larda yaşar"),
                ));
            }
            fields.push(FieldInfo {
                name,
                name_span: f.name.as_ref().map(|n| n.span),
                lo,
                ty,
                self_clearing,
                w1c,
                doc: f.doc.clone(),
            });
            lo += ty.width();
        }
        if lo > WORD_BITS {
            ok = false;
            self.push_diag(err(
                ErrorCode::E0015,
                r.span,
                lstr!(en: "fields of register '{}' total {lo} bits, more than the 32-bit word", r.name.text; tr: "'{}' register'ının alanları toplam {lo} bit, 32 bitlik sözcükten fazla", r.name.text),
                lstr!(en: "register overflows the word"; tr: "register sözcüğü taşırıyor"),
                lstr!(en: "shrink the fields or split the register into two words"; tr: "alanları küçültün ya da register'ı iki sözcüğe bölün"),
            ));
        }
        if ok && fields.iter().all(|f| f.name.is_none()) {
            ok = false;
            self.push_diag(err(
                ErrorCode::E0015,
                r.span,
                lstr!(en: "register '{}' has no named field", r.name.text; tr: "'{}' register'ının adlandırılmış alanı yok", r.name.text),
                lstr!(en: "only @reserved fields"; tr: "yalnız @reserved alanlar"),
                lstr!(en: "give the register at least one named field, or drop it"; tr: "register'a en az bir adlandırılmış alan verin ya da onu kaldırın"),
            ));
        }
        ok.then_some(fields)
    }

    /// Aynı adresteki iki register → E0015.
    fn check_overlap(&mut self, infos: &[RegInfo]) {
        for (i, a) in infos.iter().enumerate() {
            if let Some(b) = infos[..i].iter().find(|b| b.addr == a.addr) {
                self.push_diag(
                    err(
                        ErrorCode::E0015,
                        a.span,
                        lstr!(en: "registers '{}' and '{}' overlap at address {:#x}", b.name, a.name, a.addr; tr: "'{}' ve '{}' register'ları {:#x} adresinde çakışıyor", b.name, a.name, a.addr),
                        lstr!(en: "same offset as '{}'", b.name; tr: "'{}' ile aynı offset", b.name),
                        lstr!(en: "give each register its own 4-byte offset"; tr: "her register'a kendi 4 baytlık offset'ini verin"),
                    )
                    .with_secondary(b.span, lstr!(en: "'{}' declared here", b.name; tr: "'{}' burada bildirildi", b.name)),
                );
            }
        }
    }

    /// Modülün ilk `clock` portunun adı; yoksa None (üretim `clk` ekler).
    fn module_clock(&self, item: Idx<volt_ast::Item>) -> Option<String> {
        let ItemKind::Module(m) = &self.ast.items_arena[item].kind else {
            return None;
        };
        m.ports
            .iter()
            .find(|p| signal_class(&self.ast, p.ty) == SignalClass::Clock)
            .map(|p| p.name.text.clone())
    }

    // ═══ Metin üretimi ════════════════════════════════════════════

    /// Sentetik Volt kaynağı: birimde henüz olmayan AXI bundle'ları +
    /// `__VoltMmio` modülü.
    fn render(
        &self,
        module: &str,
        base: u64,
        regs: &[RegInfo],
        clock: Option<&str>,
        bundles: &[Bundle],
    ) -> String {
        let mut s = String::new();
        let _ = writeln!(
            s,
            "// Generated by the @mmio desugar (ADR-0044) for module {module}."
        );
        let _ = writeln!(
            s,
            "// base = {base:#010x}, bus = AXI4-Lite. Derived from the @reg declarations;"
        );
        let _ = writeln!(
            s,
            "// the text is not a file on disk, it is shown only in diagnostics."
        );
        render_bundles(&mut s, bundles);
        let clk = clock.unwrap_or("clk");
        let _ = write!(s, "\nmodule {SYNTH_MODULE} {{\n");
        if clock.is_none() {
            let _ = writeln!(s, "    in  clk : clock");
        }
        render_ports(&mut s, bundles);
        s.push('\n');
        render_contracts(&mut s, regs);
        render_decls(&mut s, regs);
        render_logic(&mut s, regs, clk);
        s.push_str("}\n");
        s
    }

    // ═══ Sentetik metnin ayrıştırılması ═══════════════════════════

    fn parse_generated(
        &mut self,
        file: FileId,
        module: &str,
        text: String,
        from: Span,
    ) -> Option<Generated> {
        let mut sub = Parser::new(file, &text);
        sub.ast = std::mem::take(&mut self.ast);
        sub.parse_items_only();
        let result = sub.finish();
        self.ast = result.ast;
        // Yalnız hata başarısızlıktır (#206): bir uyarı üretilen modülü
        // düşürseydi register mantığı RTL'den sessizce kaybolurdu.
        let failed = result
            .diagnostics
            .iter()
            .any(|d| d.severity == volt_diagnostics::Severity::Error);
        self.diagnostics.extend(result.diagnostics);
        self.generated.push(GeneratedSource {
            file,
            name: format!("<mmio:{module}>"),
            text,
        });
        // Sentetik modül listede son öğedir; arenada Error olarak kalır.
        let idx = self.ast.items.pop()?;
        let kind = std::mem::replace(&mut self.ast.items_arena[idx].kind, ItemKind::Error);
        let ItemKind::Module(mut m) = kind else {
            return None;
        };
        if failed {
            return None;
        }
        // "generated from" kökeni (ADR-0066 §4): metin sentetik kaynaktan,
        // konum kullanıcının `@mmio` niteliği.
        let source = self.generated.last().map_or("", |g| g.text.as_str());
        for c in &mut m.contracts {
            let span = self.ast.exprs[c.expr].span;
            let raw = source
                .get(span.start as usize..span.end as usize)
                .unwrap_or("?");
            c.auto = Some(volt_ast::AutoOrigin {
                rule: volt_ast::AutoRule::Mmio,
                text: raw.split_whitespace().collect::<Vec<_>>().join(" "),
                subject: format!("@mmio register map of {module}"),
                from,
                reach: volt_ast::AutoReach::Unknown,
            });
        }
        let mut head = Vec::new();
        let mut tail = Vec::new();
        let mut w1c = Vec::new();
        for si in m.body {
            match &self.ast.stmts[si].kind {
                StmtKind::Reg(_) | StmtKind::Let(_) if tail.is_empty() => head.push(si),
                StmtKind::On(on) => match self.w1c_target(on.body) {
                    Some(name) => w1c.push((name, si)),
                    None => tail.push(si),
                },
                _ => tail.push(si),
            }
        }
        Some(Generated {
            ports: m.ports,
            contracts: m.contracts,
            head,
            tail,
            w1c,
        })
    }

    /// Üretilen `on` bloğu bir w1c temizleyicisi mi? Yapısal tanıma: tek
    /// `if` (else'siz), gövdesinde tek `mmio_… <= false`. Ana blok her
    /// zaman birden çok deyim taşır, karışmaz.
    fn w1c_target(&self, block: Idx<Block>) -> Option<String> {
        let [BlockStmt::If(ifs)] = self.ast.blocks[block].stmts.as_slice() else {
            return None;
        };
        if ifs.else_branch.is_some() {
            return None;
        }
        let [BlockStmt::NonBlockAssign { lhs, rhs, .. }] =
            self.ast.blocks[ifs.then_block].stmts.as_slice()
        else {
            return None;
        };
        matches!(self.ast.exprs[*rhs].kind, ExprKind::BoolLit(false))
            .then(|| lhs.base.text.clone())
            .filter(|n| n.starts_with(PREFIX))
    }

    // ═══ Kullanıcı tarafı: E4006 + regs.reg.alan yeniden yazımı ═══

    /// `handle`: `regs` tutamacının bildirim yeri sayılan `@mmio` niteliği.
    /// Tutamaç modül kapsamının adıdır (ADR-0044 §1); blok `let`'i ya da
    /// döngü değişkeni onu gölgeler (name-resolution.md §2, §6; #137).
    fn rewrite_user_side(
        &mut self,
        item: Idx<volt_ast::Item>,
        regs: &[RegInfo],
        handle: Span,
        roots: &Roots,
    ) {
        let (body, contracts) = match &self.ast.items_arena[item].kind {
            ItemKind::Module(m) => (
                m.body.clone(),
                m.contracts.iter().map(|c| c.expr).collect::<Vec<_>>(),
            ),
            _ => return,
        };
        let mut map: HashMap<String, Rewrite> = HashMap::new();
        for r in regs {
            for f in r.named() {
                let field = f.name.as_deref().unwrap_or_default();
                let target = match r.owner {
                    Owner::Bus => Rewrite::View {
                        word: r.word(),
                        lo: f.lo,
                        ty: f.ty,
                    },
                    Owner::Hardware | Owner::Const => Rewrite::Name(flat_name(&r.name, field)),
                };
                map.insert(format!("{REGS_HANDLE}.{}.{field}", r.name), target);
            }
        }
        self.report_handle_duplicates(item, handle);
        // `regs.control.enable`'ın yazılacağı ad register'ındır; aynı adlı
        // blok yereli onu yakalamaz (#154).
        let generated: HashSet<String> = map
            .values()
            .map(|r| match r {
                Rewrite::Name(n) => n.clone(),
                Rewrite::View { word, .. } => word.clone(),
            })
            .collect();
        LocalRenamer::clashing(&mut self.ast, &generated).stmts(&body);
        let handle = volt_ast::Name {
            text: REGS_HANDLE.to_string(),
            span: handle,
        };
        let module_chain = |ast: &volt_ast::SourceFile| {
            let mut chain = Scopes::module(ast, item, roots);
            chain.declare_vanishing(&handle);
            chain
        };
        // E4006: bus'a ait ya da sabit alana RTL yazması (kaynak adlarıyla).
        let mut writes = Vec::new();
        let mut chain = module_chain(&self.ast);
        for &si in &body {
            self.collect_lvalues_stmt(si, &mut chain, &mut writes);
        }
        for (span, reg_name, field_name) in writes {
            let Some(r) = regs.iter().find(|r| r.name == reg_name) else {
                continue;
            };
            if r.owner == Owner::Hardware || r.field(&field_name).is_none() {
                continue;
            }
            self.push_diag(
                err(
                    ErrorCode::E4006,
                    span,
                    lstr!(en: "register field 'regs.{reg_name}.{field_name}' is owned by the bus; RTL cannot write it"; tr: "'regs.{reg_name}.{field_name}' register alanı bus'a ait; RTL ona yazamaz"),
                    lstr!(en: "written from RTL"; tr: "RTL'den yazılıyor"),
                    lstr!(en: "declare '{reg_name}' as @reg(..., access = ReadOnly, volatile) if the hardware drives it"; tr: "donanım sürüyorsa '{reg_name}' register'ını @reg(..., access = ReadOnly, volatile) olarak bildirin"),
                )
                .with_secondary(r.span, lstr!(en: "'{reg_name}' declared here without 'volatile'"; tr: "'{reg_name}' burada 'volatile' olmadan bildirildi"))
                .with_note(
                    NoteKind::Reason,
                    lstr!(en: "a non-volatile register is written by the generated bus logic; a second writer would be a double driver"; tr: "volatile olmayan register'ı üretilen bus mantığı yazar; ikinci yazar çift sürücü olurdu"),
                ),
            );
        }
        // Kontratlar modülün bütün bildirimlerini görür; gövde sıralıdır.
        let mut contract_chain = module_chain(&self.ast);
        for &si in &body {
            if let Some(name) = decl_name(&self.ast.stmts[si].kind) {
                contract_chain.declare_outer(name);
            }
        }
        self.scopes = contract_chain;
        for e in contracts {
            self.mmio_rw_expr(e, &map);
        }
        self.scopes = module_chain(&self.ast);
        for si in body {
            self.mmio_rw_stmt(si, &map);
        }
        self.scopes = Scopes::default();
    }

    /// `regs` modül kapsamının adıdır (ADR-0044 §1): aynı adlı port ya da
    /// gövde bildirimi ikinci bildirimdir, E1003 (name-resolution.md §6,
    /// #155). Tutamaç açılımda kaybolur, çözücü onu görmez.
    fn report_handle_duplicates(&mut self, item: Idx<volt_ast::Item>, handle: Span) {
        let ItemKind::Module(m) = &self.ast.items_arena[item].kind else {
            return;
        };
        let body = m
            .body
            .iter()
            .filter_map(|&s| decl_name(&self.ast.stmts[s].kind));
        // İkinciden sonrası çözücünün E1003'üdür.
        let second = m
            .ports
            .iter()
            .map(|p| &p.name)
            .chain(body)
            .find(|n| n.text == REGS_HANDLE);
        if let Some(name) = second {
            let d = duplicate_definition(REGS_HANDLE, name.span, handle);
            self.push_diag(d);
        }
    }

    fn collect_lvalues_stmt(
        &self,
        si: Idx<Stmt>,
        chain: &mut Scopes,
        out: &mut Vec<(Span, String, String)>,
    ) {
        match &self.ast.stmts[si].kind {
            StmtKind::Assign(a) => push_regs_lvalue(&a.lhs, chain, out),
            StmtKind::On(on) => self.collect_lvalues_block(on.body, chain, out),
            StmtKind::Comb(b) => self.collect_lvalues_block(*b, chain, out),
            StmtKind::For(f) => {
                chain.push();
                chain.declare_local(&f.var, true);
                self.collect_lvalues_block(f.body, chain, out);
                chain.pop();
            }
            kind => {
                if let Some(name) = decl_name(kind) {
                    chain.declare_outer(name);
                }
            }
        }
    }

    fn collect_lvalues_block(
        &self,
        bi: Idx<Block>,
        chain: &mut Scopes,
        out: &mut Vec<(Span, String, String)>,
    ) {
        chain.push();
        for bs in &self.ast.blocks[bi].stmts {
            match bs {
                BlockStmt::NonBlockAssign { lhs, .. } | BlockStmt::BlockAssign { lhs, .. } => {
                    push_regs_lvalue(lhs, chain, out);
                }
                BlockStmt::If(ifs) => self.collect_lvalues_if(ifs, chain, out),
                BlockStmt::Match(m) => {
                    // Tasarıma yazılmayan koldaki yazma ikinci yazıcı değildir
                    // (E4006, #331).
                    for arm in super::dead_arm::live_arms(&self.ast, &m.arms) {
                        if let MatchArmBody::Block(b) = &arm.body {
                            self.collect_lvalues_block(*b, chain, out);
                        }
                    }
                }
                BlockStmt::For(f) => {
                    chain.push();
                    chain.declare_local(&f.var, true);
                    self.collect_lvalues_block(f.body, chain, out);
                    chain.pop();
                }
                BlockStmt::Let(l) => {
                    chain.declare_local(&l.name, false);
                }
                BlockStmt::Error => {}
            }
        }
        chain.pop();
    }

    fn collect_lvalues_if(
        &self,
        ifs: &IfStmt,
        chain: &mut Scopes,
        out: &mut Vec<(Span, String, String)>,
    ) {
        self.collect_lvalues_block(ifs.then_block, chain, out);
        match &ifs.else_branch {
            Some(ElseBranch::Block(b)) => self.collect_lvalues_block(*b, chain, out),
            Some(ElseBranch::If(inner)) => self.collect_lvalues_if(inner, chain, out),
            None => {}
        }
    }

    // ─── Yeniden yazım yürüyüşü (bundle.rs ile aynı iskelet) ───

    fn mmio_rw_stmt(&mut self, si: Idx<Stmt>, map: &HashMap<String, Rewrite>) {
        let mut exprs: Vec<Idx<Expr>> = Vec::new();
        let mut blocks: Vec<Idx<Block>> = Vec::new();
        match &mut self.ast.stmts[si].kind {
            StmtKind::Reg(r) => exprs.push(r.init),
            StmtKind::Let(l) => exprs.push(l.value),
            StmtKind::Assign(a) => {
                if !self.scopes.is_local(&a.lhs.base.text) {
                    rw_lvalue(&mut a.lhs, map);
                }
                exprs.push(a.rhs);
                exprs.extend(a.lhs.suffixes.iter().flat_map(lvalue_suffix_exprs));
            }
            StmtKind::On(on) => blocks.push(on.body),
            StmtKind::Comb(b) => blocks.push(*b),
            StmtKind::For(f) => {
                // Modül düzeyi `for` (açılım bu geçitten sonra): değişkeni
                // gövdesini kuşatır.
                let f = f.clone();
                self.mmio_rw_expr(f.start, map);
                self.mmio_rw_expr(f.end, map);
                self.scopes.push();
                self.declare_block_local(&f.var, true);
                self.mmio_rw_block(f.body, map);
                self.scopes.pop();
                return;
            }
            StmtKind::Expr(e) => exprs.push(*e),
            StmtKind::Instance(inst) => {
                exprs.extend(inst.bindings.iter().map(|b| b.value));
            }
            StmtKind::Wire(_) | StmtKind::Error => {}
        }
        for e in exprs {
            self.mmio_rw_expr(e, map);
        }
        for b in blocks {
            self.mmio_rw_block(b, map);
        }
        // Modül içi sıralı (§4, §5).
        if let Some(name) = decl_name(&self.ast.stmts[si].kind).cloned() {
            self.scopes.declare_outer(&name);
        }
    }

    fn mmio_rw_block(&mut self, bi: Idx<Block>, map: &HashMap<String, Rewrite>) {
        let mut stmts = std::mem::take(&mut self.ast.blocks[bi].stmts);
        self.scopes.push();
        for bs in &mut stmts {
            self.mmio_rw_block_stmt(bs, map);
            if let BlockStmt::Let(l) = bs {
                self.declare_block_local(&l.name, false);
            }
        }
        self.ast.blocks[bi].stmts = stmts;
        if let Some(tail) = self.ast.blocks[bi].tail {
            self.mmio_rw_expr(tail, map);
        }
        self.scopes.pop();
    }

    fn mmio_rw_block_stmt(&mut self, bs: &mut BlockStmt, map: &HashMap<String, Rewrite>) {
        match bs {
            BlockStmt::NonBlockAssign { lhs, rhs, .. }
            | BlockStmt::BlockAssign { lhs, rhs, .. } => {
                if !self.scopes.is_local(&lhs.base.text) {
                    rw_lvalue(lhs, map);
                }
                self.mmio_rw_expr(*rhs, map);
                let idxs: Vec<Idx<Expr>> =
                    lhs.suffixes.iter().flat_map(lvalue_suffix_exprs).collect();
                for e in idxs {
                    self.mmio_rw_expr(e, map);
                }
            }
            BlockStmt::If(ifstmt) => self.mmio_rw_if(ifstmt, map),
            BlockStmt::Match(m) => {
                self.mmio_rw_expr(m.scrutinee, map);
                let (mut exprs, mut blocks) = (Vec::new(), Vec::new());
                collect_arm_idxs(&m.arms, &mut exprs, &mut blocks);
                for e in exprs {
                    self.mmio_rw_expr(e, map);
                }
                for b in blocks {
                    self.mmio_rw_block(b, map);
                }
            }
            BlockStmt::Let(l) => self.mmio_rw_expr(l.value, map),
            BlockStmt::For(f) => {
                self.mmio_rw_expr(f.start, map);
                self.mmio_rw_expr(f.end, map);
                self.scopes.push();
                self.declare_block_local(&f.var, true);
                self.mmio_rw_block(f.body, map);
                self.scopes.pop();
            }
            BlockStmt::Error => {}
        }
    }

    fn mmio_rw_if(&mut self, ifstmt: &IfStmt, map: &HashMap<String, Rewrite>) {
        self.mmio_rw_expr(ifstmt.cond, map);
        self.mmio_rw_block(ifstmt.then_block, map);
        match &ifstmt.else_branch {
            Some(ElseBranch::Block(b)) => self.mmio_rw_block(*b, map),
            Some(ElseBranch::If(inner)) => self.mmio_rw_if(inner, map),
            None => {}
        }
    }

    /// `regs.reg.alan` zincirini hedefe çevirir; eşleşmeyen düğümlerde
    /// çocuklara iner.
    fn mmio_rw_expr(&mut self, e: Idx<Expr>, map: &HashMap<String, Rewrite>) {
        if let Some(target) = self.mmio_field_chain(e).and_then(|k| map.get(&k)).cloned() {
            let span = self.ast.exprs[e].span;
            self.ast.exprs[e].kind = match target {
                Rewrite::Name(name) => ExprKind::Path(path(&name, span)),
                Rewrite::View { word, lo, ty } => self.view_kind(&word, lo, ty, span),
            };
            return;
        }
        let (exprs, blocks) = expr_children(&self.ast.exprs[e].kind);
        for c in exprs {
            self.mmio_rw_expr(c, map);
        }
        for b in blocks {
            self.mmio_rw_block(b, map);
        }
    }

    /// `mmio_<reg>[lo]` / `mmio_<reg>[hi:lo]` / `mmio_<reg>[hi:lo] as uN`.
    fn view_kind(&mut self, word: &str, lo: u32, ty: FieldTy, span: Span) -> ExprKind {
        let base = self.ast.exprs.alloc(Expr {
            span,
            kind: ExprKind::Path(path(word, span)),
        });
        let lit = |me: &mut Self, v: u32| {
            me.ast.exprs.alloc(Expr {
                span,
                kind: ExprKind::IntLit {
                    value: u128::from(v),
                    suffix: None,
                    base: NumBase::Dec,
                },
            })
        };
        match ty {
            FieldTy::Bool => ExprKind::Index {
                base,
                index: lit(self, lo),
            },
            FieldTy::Bits(w) => ExprKind::Range {
                base,
                hi: lit(self, lo + w - 1),
                lo: lit(self, lo),
            },
            FieldTy::UInt(w) => {
                let hi = lit(self, lo + w - 1);
                let lo_e = lit(self, lo);
                let range = self.ast.exprs.alloc(Expr {
                    span,
                    kind: ExprKind::Range { base, hi, lo: lo_e },
                });
                let uty = self.ast.types.alloc(TypeRef {
                    span,
                    kind: TypeRefKind::UInt(w as u8),
                });
                ExprKind::Cast {
                    expr: range,
                    ty: uty,
                }
            }
        }
    }

    /// `a.b.c` biçimindeki zinciri `"a.b.c"` anahtarına çevirir; taban
    /// tek segmentli bir yol değilse None.
    fn mmio_field_chain(&self, e: Idx<Expr>) -> Option<String> {
        let mut parts: Vec<&str> = Vec::new();
        let mut cur = e;
        loop {
            match &self.ast.exprs[cur].kind {
                ExprKind::Field { base, field } => {
                    parts.push(field.text.as_str());
                    cur = *base;
                }
                // Taban kapsam zincirinde çözülür (#137): yerel `regs`
                // tutamacı gölgeler.
                ExprKind::Path(p) if p.segments.len() == 1 && !parts.is_empty() => {
                    if self.scopes.is_local(&p.segments[0].text) {
                        return None;
                    }
                    parts.push(p.segments[0].text.as_str());
                    parts.reverse();
                    return Some(parts.join("."));
                }
                _ => return None,
            }
        }
    }

    /// Bir `on` bloğu (özyineli) verilen saklayıcıya `<=` ile yazıyor mu?
    fn block_assigns(&self, bi: Idx<Block>, name: &str) -> bool {
        self.ast.blocks[bi].stmts.iter().any(|bs| match bs {
            BlockStmt::NonBlockAssign { lhs, .. } => lhs.base.text == name,
            BlockStmt::If(ifs) => self.if_assigns(ifs, name),
            // Tasarıma yazılmayan kol yazmaz (#331).
            BlockStmt::Match(m) => super::dead_arm::live_arms(&self.ast, &m.arms)
                .into_iter()
                .any(|arm| match &arm.body {
                    MatchArmBody::Block(b) => self.block_assigns(*b, name),
                    MatchArmBody::Expr(_) => false,
                }),
            BlockStmt::For(f) => self.block_assigns(f.body, name),
            _ => false,
        })
    }

    fn if_assigns(&self, ifs: &IfStmt, name: &str) -> bool {
        self.block_assigns(ifs.then_block, name)
            || match &ifs.else_branch {
                Some(ElseBranch::Block(b)) => self.block_assigns(*b, name),
                Some(ElseBranch::If(inner)) => self.if_assigns(inner, name),
                None => false,
            }
    }

    // ═══ Birleştirme ══════════════════════════════════════════════

    fn splice(&mut self, item: Idx<volt_ast::Item>, gen: Generated) {
        let user_body = match &self.ast.items_arena[item].kind {
            ItemKind::Module(m) => m.body.clone(),
            _ => return,
        };
        // @w1c temizleyicileri: alanı yazan kullanıcı `on` bloğunun BAŞINA
        // girer (aynı döngüde donanım kurması yazılım temizlemesini yener);
        // böyle bir blok yoksa kendi bloğu olarak kalır.
        let mut extra_tail = Vec::new();
        for (field, on_stmt) in gen.w1c {
            let target = user_body
                .iter()
                .copied()
                .find(|&si| match &self.ast.stmts[si].kind {
                    StmtKind::On(on) => self.block_assigns(on.body, &field),
                    _ => false,
                });
            let Some(user_on) = target else {
                extra_tail.push(on_stmt);
                continue;
            };
            let (StmtKind::On(gen_on), StmtKind::On(user)) =
                (&self.ast.stmts[on_stmt].kind, &self.ast.stmts[user_on].kind)
            else {
                continue;
            };
            let (gen_block, user_block) = (gen_on.body, user.body);
            let clears = std::mem::take(&mut self.ast.blocks[gen_block].stmts);
            let mut stmts = std::mem::take(&mut self.ast.blocks[user_block].stmts);
            stmts.splice(0..0, clears);
            self.ast.blocks[user_block].stmts = stmts;
        }
        let ItemKind::Module(m) = &mut self.ast.items_arena[item].kind else {
            return;
        };
        m.ports.extend(gen.ports);
        m.contracts.extend(gen.contracts);
        let mut body = gen.head;
        body.extend(user_body);
        body.extend(gen.tail);
        body.extend(extra_tail);
        m.body = body;
    }
}

/// Nitelik argümanları: (ad, değer) — konumsal argümanda ad None.
fn attr_args(args: &[AttrArg]) -> Vec<(Option<Name>, Idx<Expr>)> {
    args.iter()
        .map(|a| match a {
            AttrArg::Named { name, value } => (Some(name.clone()), *value),
            AttrArg::Positional(e) => (None, *e),
        })
        .collect()
}

fn path(name: &str, span: Span) -> Path {
    Path {
        span,
        segments: vec![Name {
            text: name.to_string(),
            span,
        }],
    }
}

/// `regs.<reg>.<alan>[...]` sol tarafı → (span, reg, alan).
fn push_regs_lvalue(lv: &LValue, chain: &Scopes, out: &mut Vec<(Span, String, String)>) {
    if lv.base.text != REGS_HANDLE || chain.is_local(&lv.base.text) {
        return;
    }
    let (Some(LValueSuffix::Field(r)), Some(LValueSuffix::Field(f))) =
        (lv.suffixes.first(), lv.suffixes.get(1))
    else {
        return;
    };
    out.push((lv.span, r.text.clone(), f.text.clone()));
}

/// Sol taraf: `regs.status.count <= x` → `mmio_status_count <= x`. Bus
/// sözcüğü görünümüne yazma zaten E4006 aldı; kaskad E1001 olmasın diye
/// yine de `mmio_<reg>` sözcüğüne çevrilir.
fn rw_lvalue(lv: &mut LValue, map: &HashMap<String, Rewrite>) {
    let (Some(LValueSuffix::Field(r)), Some(LValueSuffix::Field(f))) =
        (lv.suffixes.first(), lv.suffixes.get(1))
    else {
        return;
    };
    let key = format!("{}.{}.{}", lv.base.text, r.text, f.text);
    match map.get(&key) {
        Some(Rewrite::Name(name)) => {
            lv.base.text = name.clone();
            lv.suffixes.drain(..2);
        }
        Some(Rewrite::View { word, .. }) => {
            lv.base.text = word.clone();
            lv.suffixes.drain(..2);
        }
        None => {}
    }
}

fn addr_lit(addr: u64) -> String {
    format!("{addr:#x}")
}

/// `x == A0 || x == A1 ...`; register yoksa `false`.
fn hit_expr(regs: &[RegInfo], signal: &str) -> String {
    if regs.is_empty() {
        return "false".to_string();
    }
    regs.iter()
        .map(|r| format!("{signal} == {}", addr_lit(r.addr)))
        .collect::<Vec<_>>()
        .join(" || ")
}

fn render_contracts(s: &mut String, regs: &[RegInfo]) {
    s.push_str("    // ADR-0044 S5: an access outside the map answers SLVERR.\n");
    let whit = hit_expr(regs, "prev(aw_addr)");
    let rhit = hit_expr(regs, "prev(ar_addr)");
    let _ = writeln!(
        s,
        "    invariant: prev(aw_valid) && prev(w_valid) && !prev({PREFIX}bvalid) && !({whit}) -> b_valid && b_resp == 2"
    );
    let _ = writeln!(
        s,
        "    invariant: prev(ar_valid) && !prev({PREFIX}rvalid) && !({rhit}) -> r_valid && r_resp == 2"
    );
    for r in regs.iter().filter(|r| r.owner == Owner::Const) {
        s.push_str("    // ADR-0044 S5: a ReadOnly register is not changed by a bus write:\n");
        s.push_str("    // it always reads back its reset value.\n");
        let _ = writeln!(
            s,
            "    invariant: prev(ar_valid) && !prev({PREFIX}rvalid) && prev(ar_addr) == {} -> r_data == 0",
            addr_lit(r.addr)
        );
    }
    if !regs.is_empty() {
        s.push_str("    // ADR-0044 S5: every register is reachable at least once.\n");
    }
    for r in regs {
        let a = addr_lit(r.addr);
        if r.access.readable() {
            let _ = writeln!(s, "    cover: ar_valid && ar_ready && ar_addr == {a}");
        } else {
            let _ = writeln!(s, "    cover: aw_valid && aw_ready && aw_addr == {a}");
        }
    }
    s.push('\n');
}

fn render_decls(s: &mut String, regs: &[RegInfo]) {
    s.push_str("    // AXI4-Lite response state and the register storage.\n");
    let _ = writeln!(s, "    reg {PREFIX}bvalid : bool = false");
    let _ = writeln!(s, "    reg {PREFIX}berr   : bool = false");
    let _ = writeln!(s, "    reg {PREFIX}rvalid : bool = false");
    let _ = writeln!(s, "    reg {PREFIX}rerr   : bool = false");
    let _ = writeln!(s, "    reg {PREFIX}rdata  : u32  = 0");
    for r in regs {
        match r.owner {
            // Tam sözcük: rezerve bitler de saklanır (yazma yolu her biti
            // kullanır), okumada maskelenir.
            Owner::Bus => {
                let _ = writeln!(s, "    reg {} : u32 = 0", r.word());
            }
            Owner::Hardware | Owner::Const => {
                let kw = if r.owner == Owner::Const {
                    "let"
                } else {
                    "reg"
                };
                for f in r.named() {
                    let n = flat_name(&r.name, f.name.as_deref().unwrap_or_default());
                    let _ = writeln!(s, "    {kw} {n} : {} = {}", f.ty.volt(), f.ty.zero());
                }
            }
        }
    }
    s.push_str("\n    // Address decode.\n");
    let _ = writeln!(
        s,
        "    let {PREFIX}wr_fire : bool = aw_valid && w_valid && !{PREFIX}bvalid"
    );
    let _ = writeln!(
        s,
        "    let {PREFIX}rd_fire : bool = ar_valid && !{PREFIX}rvalid"
    );
    let _ = writeln!(
        s,
        "    let {PREFIX}whit : bool = {}",
        hit_expr(regs, "aw_addr")
    );
    let _ = writeln!(
        s,
        "    let {PREFIX}rhit : bool = {}",
        hit_expr(regs, "ar_addr")
    );
    let bus_written = regs.iter().any(|r| r.owner == Owner::Bus);
    if bus_written || regs.iter().any(RegInfo::has_w1c) {
        let _ = writeln!(
            s,
            "    let {PREFIX}we : bool = {PREFIX}wr_fire && aw_prot == 0 && {PREFIX}whit"
        );
    }
    if bus_written {
        let _ = writeln!(
            s,
            "    let {PREFIX}wmask : u32 = (if w_strb[0] {{ 0x000000FF }} else {{ 0 }}) | (if w_strb[1] {{ 0x0000FF00 }} else {{ 0 }})\n                        | (if w_strb[2] {{ 0x00FF0000 }} else {{ 0 }}) | (if w_strb[3] {{ 0xFF000000 }} else {{ 0 }})"
        );
    }
    s.push_str("\n    // Read view of every readable register (@reserved bits read 0).\n");
    for r in regs.iter().filter(|r| r.access.readable()) {
        let _ = writeln!(s, "    let {} : u32 = {}", r.rd(), compose_word(r));
    }
    s.push('\n');
}

/// Okuma sözcüğü: bus sözcüğü maskelenir, donanım/sabit alanlar bileşir.
fn compose_word(r: &RegInfo) -> String {
    if r.owner == Owner::Bus {
        let mask = r.read_mask();
        return if mask == u64::from(u32::MAX) {
            r.word()
        } else {
            format!("{} & {mask:#010x}", r.word())
        };
    }
    let terms: Vec<String> = r
        .named()
        .map(|f| {
            let n = flat_name(&r.name, f.name.as_deref().unwrap_or_default());
            match f.ty {
                FieldTy::Bool => format!("(if {n} {{ {:#x} }} else {{ 0 }})", 1u64 << f.lo),
                FieldTy::Bits(w) => shifted(&format!("(({n} as u{w}) as u32)"), f.lo),
                FieldTy::UInt(_) => shifted(&format!("({n} as u32)"), f.lo),
            }
        })
        .collect();
    terms.join(" | ")
}

fn shifted(term: &str, lo: u32) -> String {
    if lo == 0 {
        term.to_string()
    } else {
        format!("({term} << {lo})")
    }
}

fn render_logic(s: &mut String, regs: &[RegInfo], clk: &str) {
    let _ = writeln!(s, "    on {clk} {{");
    let _ = writeln!(s, "        if {PREFIX}wr_fire {{");
    let _ = writeln!(s, "            {PREFIX}bvalid <= true");
    let _ = writeln!(
        s,
        "            {PREFIX}berr   <= aw_prot != 0 || !{PREFIX}whit"
    );
    s.push_str("        }\n");
    let _ = writeln!(s, "        if {PREFIX}bvalid && b_ready {{");
    let _ = writeln!(s, "            {PREFIX}bvalid <= false");
    s.push_str("        }\n");
    let _ = writeln!(s, "        if {PREFIX}rd_fire {{");
    let _ = writeln!(s, "            {PREFIX}rvalid <= true");
    let _ = writeln!(
        s,
        "            {PREFIX}rerr   <= ar_prot != 0 || !{PREFIX}rhit"
    );
    let readable: Vec<&RegInfo> = regs.iter().filter(|r| r.access.readable()).collect();
    if readable.is_empty() {
        let _ = writeln!(s, "            {PREFIX}rdata <= 0");
    } else {
        s.push_str("            match ar_addr {\n");
        for r in &readable {
            let _ = writeln!(
                s,
                "                {} => {{ {PREFIX}rdata <= {} }}",
                addr_lit(r.addr),
                r.rd()
            );
        }
        let _ = writeln!(s, "                _ => {{ {PREFIX}rdata <= 0 }}");
        s.push_str("            }\n");
    }
    s.push_str("        }\n");
    let _ = writeln!(s, "        if {PREFIX}rvalid && r_ready {{");
    let _ = writeln!(s, "            {PREFIX}rvalid <= false");
    s.push_str("        }\n");
    // @self_clearing: bir döngülük darbe — aşağıdaki yazma bunu yener.
    for r in regs {
        for f in r.named().filter(|f| f.self_clearing) {
            let _ = writeln!(s, "        {}[{}] <= false", r.word(), f.lo);
        }
    }
    let written: Vec<&RegInfo> = regs.iter().filter(|r| r.owner == Owner::Bus).collect();
    if !written.is_empty() {
        let _ = writeln!(s, "        if {PREFIX}we {{");
        s.push_str("            match aw_addr {\n");
        for r in &written {
            let w = r.word();
            let _ = writeln!(
                s,
                "                {} => {{ {w} <= ({w} & ~{PREFIX}wmask) | (w_data & {PREFIX}wmask) }}",
                addr_lit(r.addr)
            );
        }
        s.push_str("                _ => { }\n");
        s.push_str("            }\n");
        s.push_str("        }\n");
    }
    s.push_str("    }\n");
    // @w1c: her alan için ayrı blok; splice kullanıcı bloğuna taşır.
    for r in regs {
        for f in r.named().filter(|f| f.w1c) {
            let n = flat_name(&r.name, f.name.as_deref().unwrap_or_default());
            let _ = writeln!(s, "    on {clk} {{");
            let _ = writeln!(
                s,
                "        if {PREFIX}we && aw_addr == {} && w_strb[{}] && w_data[{}] {{",
                addr_lit(r.addr),
                f.lo / 8,
                f.lo
            );
            let _ = writeln!(s, "            {n} <= false");
            s.push_str("        }\n    }\n");
        }
    }
    s.push_str("\n    // AXI4-Lite handshake outputs.\n");
    let _ = writeln!(s, "    aw_ready = {PREFIX}wr_fire");
    let _ = writeln!(s, "    w_ready  = {PREFIX}wr_fire");
    let _ = writeln!(s, "    b_valid  = {PREFIX}bvalid");
    let _ = writeln!(s, "    b_resp   = if {PREFIX}berr {{ 2 }} else {{ 0 }}");
    let _ = writeln!(s, "    ar_ready = {PREFIX}rd_fire");
    let _ = writeln!(s, "    r_valid  = {PREFIX}rvalid");
    let _ = writeln!(s, "    r_resp   = if {PREFIX}rerr {{ 2 }} else {{ 0 }}");
    let _ = writeln!(s, "    r_data   = {PREFIX}rdata");
}

#[cfg(test)]
mod tests {
    use super::*;
    use volt_span::FileId;

    /// #206: bir uyarı başarısızlık değildir. Üretilen metnin ayrıştırılması
    /// yalnız uyarı verirse üretilen modül düşmemeli; düşerse register
    /// mantığı RTL'den kaybolur ve kullanıcı yalnız bir uyarı görür.
    #[test]
    fn a_warning_in_the_generated_text_keeps_the_generated_module() {
        let mut p = Parser::new(FileId(0), "");
        let text = "module G {\n in a : u8\n in b : u8\n in c : u8\n out o : u8\n \
                    o = a & b | c\n}\n"
            .to_string();
        let generated = p.parse_generated(FileId(1), "G", text, Span::new(FileId(0), 0, 0));
        let codes: Vec<_> = p.diagnostics.iter().map(|d| d.code.as_str()).collect();
        assert_eq!(codes, ["W0010"]);
        let generated = generated.expect("uyarı üretilen modülü düşürmemeli");
        assert_eq!(generated.ports.len(), 4);
        assert_eq!(generated.tail.len(), 1, "o = a & b | c gövdede kalmalı");
    }

    /// Hata ise modül düşer (yarım üretilmiş mantık RTL'e girmez); hata
    /// tanılardadır, kaynak reddedilir.
    #[test]
    fn an_error_in_the_generated_text_drops_the_generated_module() {
        let mut p = Parser::new(FileId(0), "");
        let text = "module G {\n in a : u8\n out o : u8\n o = a )\n}\n".to_string();
        let generated = p.parse_generated(FileId(1), "G", text, Span::new(FileId(0), 0, 0));
        assert!(p
            .diagnostics
            .iter()
            .any(|d| d.severity == volt_diagnostics::Severity::Error));
        assert!(generated.is_none());
    }
}
