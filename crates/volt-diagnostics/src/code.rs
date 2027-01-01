//! Hata ve uyarı kodları.
//!
//! Kaynaklar: grammar-full.ebnf §18, name-resolution.md, type-inference.md,
//! const-eval.md, domain-inference.md, Volt-Dil-Spesifikasyonu-v3.md.
//! `volt explain <KOD>` bu tablodan beslenir; açıklama metinleri
//! `messages/{en,tr}.rs` içinde yaşar (GLOSSARY.md terminolojisi).

use std::fmt;

use crate::messages;

macro_rules! error_codes {
    ($($variant:ident),* $(,)?) => {
        /// Spec'te tanımlı tüm tanı kodları.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[allow(clippy::upper_case_acronyms)]
        pub enum ErrorCode {
            $($variant),*
        }

        impl ErrorCode {
            /// Tanımlı tüm kodlar (volt explain listelemesi için).
            pub const ALL: &'static [ErrorCode] = &[$(ErrorCode::$variant),*];

            /// "E3001" biçiminde kod metni.
            pub fn as_str(&self) -> &'static str {
                match self { $(ErrorCode::$variant => stringify!($variant)),* }
            }
        }
    };
}

error_codes! {
    // ─── Sözdizimi (grammar-full.ebnf §18) ───
    E0001, E0002, E0003, E0004, E0005, E0006, E0007, E0008, E0009, E0010,
    E0011, E0012, E0013, E0014, E0015, E0016, E0017,
    // İç içelik / zincir derinliği sınırı (ADR-0080)
    E0018,
    // Register'a 'on' dışında '=' (ADR-0098)
    E0019,
    // Tele 'on' bloğunda '<=' (ADR-0098 eki)
    E0020,

    // ─── İsim çözümleme (name-resolution.md) ───
    E1001, E1002, E1003, E1004, E1005, E1006, E1007, E1008, E1009, E1010,
    E1011,
    // extern module SV kaynağı (ADR-0076)
    E1012,
    // Hedef dilin ayrılmış sözcüğü (ADR-0078)
    E1013,
    // Üretilen sürücüde ad çarpışması (ADR-0079)
    E1014,
    // Desendeki ad sabit değil (ADR-0085)
    E1015,
    // Standart kütüphane adlı extern / örneklenen modül (ADR-0102)
    E1016,

    // ─── Tip çıkarımı (type-inference.md) ───
    E2001, E2002, E2003, E2004, E2005, E2006, E2007, E2008, E2009, E2010,
    E2011, E2012,
    // Struct bildirimi ve literali (ADR-0077)
    E2013, E2014,
    // Fonksiyon sonucu ve saflığı (ADR-0081)
    E2015, E2016,

    // ─── Sabit değerlendirme (const-eval.md) ───
    E2020, E2021, E2022, E2023, E2024, E2025, E2026, E2027, E2028, E2029,
    // Enum kodlaması (ADR-0074)
    E2030,
    // Farklı genişlikte aritmetik karşılaştırma (ADR-0106)
    E2031,

    // ─── Saat/sıfırlama alanları (domain-inference.md) ───
    E3001, E3002, E3003, E3004, E3005, E3006, E3007, E3008, E3009, E3010,
    E3011, E3012, E3013, E3014,
    // fn gövdesinde declassify (ADR-0081)
    E3015,
    // Kenarsız (`clock = none`) alanda flop (ADR-0098 eki)
    E3016,

    // ─── Bağlantı/sürücü (type-inference.md) + bundle düzleştirme
    //     sınırları (ADR-0067: E4009 özyineli bundle, E4010 bütçe)
    //     + örnek portu bağlantısı (ADR-0072: E4011) ───
    E4001, E4002, E4003, E4004, E4005, E4006, E4007, E4008, E4009, E4010,
    E4011,
    // Sürülmeyen struct alanı / eksik bit kapsamı (ADR-0077)
    E4012,
    // Özyineli fonksiyon (ADR-0081)
    E4013,

    // ─── Davranışsal kontratlar (contracts) + L1 zamanlama (ADR-0037)
    //     + L2 pipeline sözdizimi (ADR-0038: E5011–E5016)
    //     + ardışık kontratlar prev() (ADR-0040: E5017)
    //     + saatsiz modül kontratı / boş doğrulama (ADR-0097: E5005, E5006) ───
    E5001, E5002, E5004, E5005, E5006, E5010, E5011, E5012, E5013, E5014, E5015, E5016, E5017,

    // ─── Bütçe ve zamanlama kontratları ───
    E6001, E6003, E6004,

    // ─── Sürümleme ───
    E7001, E7002,

    // ─── Simülasyon testleri (ADR-0033) ───
    E8501, E8502, E8503, E8504, E8505, E8506,
    // Test dili genişletme (ADR-0058)
    E8507, E8508, E8509, E8510, E8511,
    // Test port genişlik denetimi (ADR-0059)
    E8512,
    // Verilator model API çakışması (ADR-0078)
    E8513,

    // ─── Release disiplini ───
    E9001, E9002,
    // Register haritası tutarlılığı (ADR-0063)
    E9003, E9004,

    // ─── Uyarılar ───
    // W0023: tanı üst sınırı (ADR-0068)
    W0010, W0020, W0021, W0022, W0023, W1001, W1002, W1003, W1004, W1005, W2010, W2011,
    W2012, W2013,
    // Erişilemez enum match kolu (ADR-0074)
    W2014, W2020, W2021, W3001, W3002, W3003, W3004, W3005, W3006,
    W3007, W3008, W3009, W3010, W4001, W4002,
    // Simülasyonda izlenemeyen kontrat (ADR-0064)
    W5001,
    // Etkisiz nitelik: bağlanmayan ya da okunmayan yerde (ADR-0098)
    W0024,
    // Senkronize reset'li modülde ham reset extern'e gidiyor (ADR-0103)
    W3011,
    // Volt.toml'da bilinmeyen anahtar ya da bölüm (ADR-0099)
    W0025,
    // Hiç örneklenmemiş generic modül: SV üretilmez (ADR-0111, #143)
    W1006,
    // Bölmenin işleneni bölmeden önce kesiliyor; geçici (ADR-0112, #150)
    W2015,
    // Aritmetik işlenen işlemden önce kesiliyor; geçici (ADR-0116, #266)
    W2016,
    // Trit çarpımı kolu v0.2.0'da hedefe itilecek; geçici (ADR-0192, #746)
    W2017,
    // Hedefi olmayan if/match'in kolu kesiliyor; geçici (ADR-0198, #802)
    W2018,
    // Bit işleminin geniş işleneni kesiliyor; geçici (ADR-0199, #818)
    W2019,
}

impl ErrorCode {
    /// Aktif dildeki kısa açıklama (messages/{en,tr}.rs).
    pub fn description(&self) -> &'static str {
        messages::message(messages::lang(), *self)
    }

    /// "E3001" biçimindeki metni koda çevirir (büyük/küçük harf
    /// duyarsız). Tanınmayan kod için `None` — `volt explain` çıkış
    /// kodu 2 ile öneri üretir.
    pub fn parse(s: &str) -> Option<ErrorCode> {
        let upper = s.trim().to_ascii_uppercase();
        ErrorCode::ALL.iter().copied().find(|c| c.as_str() == upper)
    }

    /// W ile başlayan kodlar uyarıdır.
    pub fn is_warning(&self) -> bool {
        self.as_str().starts_with('W')
    }

    /// Kodun çevrim içi açıklama sayfası (cli-contract.md §5 JSON
    /// `explain_url`). Kitapta kod başına sayfa yok: `None` (JSON'da
    /// `null`); açıklama `volt explain <KOD>`tadır. Bölüm bağlantıları
    /// `explain` metinlerinin DAHA FAZLA kısmındadır.
    pub fn explain_url(&self) -> Option<String> {
        None
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.as_str(), self.description())
    }
}
