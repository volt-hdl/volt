//! `sync()` kaynağının yakalama saati (ADR-0054, ADR-0153 A2a).
//!
//! Başka alandan gelen bir port kaynağı senkronizörden önce kendi
//! alanının saatinde yakalanır (`sync_<x>_src`). Kaynağın alanı alan
//! çıkarımında bellidir (docs/spec/domain-inference.md K1, ADR-0150), ama
//! sv-emit volt-hir'in sonucunu okuyamaz (ADR-0136, ADR-0062 Karar 4). Bu
//! yüzden alanı açıklama zincirinden okur: `@Alan` bir `domain`
//! bildirimiyse o alan; `@saat` aynı modülün bir saat portuysa onun alanı
//! (zincir izlenir); açıklamasız saat kendi örtük alanında.
//!
//! Kural volt-hir'deki iki yerle aynıdır ve onlardan ayrışmamalıdır: kısıt
//! modeli (`constraints/walk.rs`, `sync_bridge`: hedef aldığı
//! `sync_<x>_src` hücresi buradaki register'dır) ve E3016 denetimi
//! (`domain/sync.rs`, `check_sync_capture`). Sözdizimsel kopyanın
//! çağıranları ADR-0137'nin izin listesindedir
//! (`signal_class_callers_tests`, `ALLOWED_CAPTURE`); onu kaldıracak adım
//! A2b (sv-emit kaynak saati RTL IR'den okur, v0.2.0).

use std::collections::HashMap;

use volt_ast::{ModuleDecl, Port, SourceFile};

use crate::flop_audit::is_clock_type;
use crate::{ClockPort, DomainInfo};

/// Bir portun alanının kimliği, kaynaktan okunduğu biçimde.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DomainKey<'m> {
    /// `domain Ad { … }` bildirimi.
    Decl(&'m str),
    /// Açıklamasız portun (saatin) örtük alanı (K2): portun adı.
    Implicit(&'m str),
}

/// Portun alanı: açıklama zinciri bir `domain` bildirimine ya da
/// açıklamasız bir saate varana kadar izlenir. Bilinmeyen ad ya da döngü
/// (`@c2` / `@c1`) `None`.
pub(crate) fn domain_key<'m>(
    ast: &SourceFile,
    domains: &HashMap<String, DomainInfo>,
    module: &'m ModuleDecl,
    port: &'m Port,
) -> Option<DomainKey<'m>> {
    let mut cur = port;
    let mut seen: Vec<&str> = Vec::new();
    loop {
        let Some(ann) = &cur.domain else {
            return Some(DomainKey::Implicit(&cur.name.text));
        };
        if domains.contains_key(&ann.text) {
            return Some(DomainKey::Decl(&ann.text));
        }
        if seen.contains(&ann.text.as_str()) {
            return None;
        }
        seen.push(&ann.text);
        cur = module
            .ports
            .iter()
            .find(|p| p.name.text == ann.text && is_clock_type(ast, p))?;
    }
}

/// `sync(src, dst)`'nin yakalama saati: kaynak açıklamalı bir portsa,
/// alanının modüldeki ilk saat portu (port sırası); o saat hedef saatse
/// yakalama yoktur. Kaynak port değilse (register, `let`, `wire`) ya da
/// alanında saat portu yoksa `None`.
pub(crate) fn sync_capture_clock<'c>(
    ast: &SourceFile,
    domains: &HashMap<String, DomainInfo>,
    module: &ModuleDecl,
    clocks: &'c [ClockPort],
    src: &str,
    dst: &str,
) -> Option<&'c ClockPort> {
    let port = module.ports.iter().find(|p| p.name.text == src)?;
    port.domain.as_ref()?;
    let key = domain_key(ast, domains, module, port)?;
    let key_of = |name: &str| {
        let p = module.ports.iter().find(|p| p.name.text == name)?;
        domain_key(ast, domains, module, p)
    };
    clocks
        .iter()
        .find(|c| key_of(&c.name) == Some(key))
        .filter(|c| c.name != dst)
}
