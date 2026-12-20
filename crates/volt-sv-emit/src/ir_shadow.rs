//! IR gölgesi (RTL IR Aşama 2, ADR-0186): yalnız testlerin açtığı
//! `ir-shadow` cargo özelliğiyle derlenir. Üretici bir modülü yazınca
//! sembol tablosunu (`symbols`: her bildirilen sinyalin genişliği ve
//! işareti) burada kaydeder; sürücünün testi (`ir_shadow_tests`) onu
//! IR'nin kodlamalarıyla karşılaştırır. Kayıt yalnız [`record`] içinde
//! açıktır ve hiçbir şeyi değiştirmez: üretilen SV aynı kalır.

use std::cell::RefCell;

use volt_ast::ModuleDecl;

use crate::{reset_port_set, reset_sync, Emitter, Sig};

/// Üreticinin yazdığı bir modülün bildirimleri.
#[derive(Debug, Clone)]
pub struct ModuleNote {
    pub module: String,
    /// Sembol tablosu, ada göre sıralı.
    pub symbols: Vec<(String, Sig)>,
    /// Üreticinin eklediği otomatik reset portları (ADR-0065 §1).
    pub reset_ports: Vec<String>,
    /// Reset senkronizörünün aşama register'ları (ADR-0065).
    pub reset_stages: Vec<String>,
}

thread_local! {
    static NOTES: RefCell<Option<Vec<ModuleNote>>> = const { RefCell::new(None) };
}

/// `f` koşarken bu iş parçacığında üreticinin yazdığı modüllerin
/// bildirimlerini toplar.
pub fn record<R>(f: impl FnOnce() -> R) -> (R, Vec<ModuleNote>) {
    NOTES.with(|n| *n.borrow_mut() = Some(Vec::new()));
    let out = f();
    let notes = NOTES.with(|n| n.borrow_mut().take()).unwrap_or_default();
    (out, notes)
}

impl Emitter<'_> {
    /// `emit_module`'ün ardından: modülün sembol tablosunu kaydeder;
    /// [`record`] dışında bir şey yapmaz.
    pub(crate) fn note_ir_shadow(&self, module: &ModuleDecl) {
        NOTES.with(|n| {
            let mut n = n.borrow_mut();
            let Some(notes) = n.as_mut() else {
                return;
            };
            let clocks = self.collect_clock_ports(module);
            let reset_ports = reset_port_set(&clocks)
                .iter()
                .map(|c| c.port_name().to_string())
                .collect();
            let reset_stages = clocks
                .iter()
                .filter(|c| c.raw_reset.is_some())
                .flat_map(|c| {
                    (0..reset_sync::RESET_SYNC_STAGES).map(|i| reset_sync::stage_name(&c.name, i))
                })
                .collect();
            let mut symbols: Vec<(String, Sig)> =
                self.symbols.iter().map(|(k, v)| (k.clone(), *v)).collect();
            symbols.sort_by(|a, b| a.0.cmp(&b.0));
            notes.push(ModuleNote {
                module: module.name.text.clone(),
                symbols,
                reset_ports,
                reset_stages,
            });
        });
    }
}
