//! Volt aritmetik anlamı ile üretilen SystemVerilog arasında fark ve
//! metamorfik test (ADR-0108).
//!
//! - [`model`]: spesifikasyondan doğrudan yazılmış referans model;
//!   derleyiciden bağımsız (bu crate'in bağımlılığı yok).
//! - [`state`]: durumun modeli (#458, aşama 2): register'ın reset değeri
//!   ve `on` bloğundaki ataması, `prev()` geçmişi; vektör dizisi üzerinde
//!   çevrim çevrim.
//! - [`gen`]: tip yönlü rastgele ifade üreteci (`+ - * ~ & | ^ << >>`,
//!   karşılaştırma, bit/aralık/parça seçimi, `as`, işaretli/işaretsiz,
//!   1–64 bit tam sayı, 1–70 bit `bits<N>`, `Trit`, iç içelik 1–5);
//!   yaprak bazen ifadenin bir register'ıdır (tam sayı, `bits<N>`).
//! - [`harness`]: ifadeleri satır içi, `let`'te, karşılaştırmada ve
//!   sözleşmede; let'e çıkarılmış, ek parantezli ve yer değiştirmiş
//!   biçimleriyle, register'larıyla ve `prev()`'li değişmezle tek modülde
//!   toplar; testbench ve vektörler.
//! - [`hygiene`]: R biçimi — ifade bir fn gövdesinde, gövdenin adları
//!   çağıranın döngü değişkeni ve yerelleriyle çakışır (#128).
//! - [`coverage`]: üretecin ürettiği tipler, işlemler ve biçimler; dilin
//!   ifade düzeyindeki listesi ve hiç üretilmeyenler (#458).
//! - [`reject`]: beklenen ret ölçütü — her tipin tanımsız işlemleri ve
//!   durumun tanımsız biçimleri (reset değeri, `prev()`) tablolarda,
//!   beklenen tanı koduyla; yalnız `volt check`, Verilator'suz (#458).
//!   Komut: `cargo run -p volt-difftest --example volt-difftest-reject --
//!   --volt <yol>`.
//! - [`run`]: `volt check` → `volt build` → Verilator → karşılaştırma,
//!   farkların küçültülmesi ve rapor.

pub mod ast;
pub mod coverage;
pub mod gen;
pub mod harness;
pub mod hygiene;
pub mod model;
pub mod print;
pub mod regress;
pub mod reject;
pub mod rng;
pub mod run;
pub mod state;
pub mod value;

pub use run::{run, Config, Report, Tools};
