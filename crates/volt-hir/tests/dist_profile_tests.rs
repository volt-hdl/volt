//! Yayımlanan ikilinin derleme profili (ADR-0194 K3): derleyicinin içindeki
//! bir aritmetik taşma sessizce sarmaz, derleyiciyi durdurur (#759'un sınıfı).
//!
//! `Cargo.toml` derleyicinin manifest okuyucusunun da kullandığı TOML
//! ayrıştırıcısıyla okunur; bu yüzden test bu crate'tedir.

use toml::de::DeTable;

/// Kök `Cargo.toml`'daki `[profile.<name>]`'in `overflow-checks` değeri.
fn overflow_checks(name: &str) -> Option<bool> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml");
    let text = std::fs::read_to_string(path).expect("kök Cargo.toml okunmalı");
    let table = DeTable::parse(&text).expect("kök Cargo.toml ayrışmalı");
    let profile = table
        .get_ref()
        .get("profile")
        .and_then(|p| p.get_ref().get(name))
        .unwrap_or_else(|| panic!("[profile.{name}] bulunmalı"));
    profile
        .get_ref()
        .get("overflow-checks")
        .and_then(|v| v.get_ref().as_bool())
}

#[test]
fn the_published_binary_is_built_with_overflow_checks() {
    assert_eq!(overflow_checks("dist"), Some(true));
}

/// `cargo build --release` geliştirme içindir, Rust'ın varsayılanında kalır.
#[test]
fn the_release_profile_is_unchanged() {
    assert_eq!(overflow_checks("release"), None);
}
