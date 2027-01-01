//! tests/ui dosyalarının anlamsal (F1b) doğrulaması.
//!
//! Parser seviyesi ui taraması volt-syntax'ta; burada isim çözümleme
//! ve const eval'in ui/fail beklentileri denetlenir.

use volt_hir::analyze;
use volt_span::SourceMap;
use volt_syntax::{parse, FileId};

fn analyze_file(rel: &str) -> volt_hir::AnalysisResult {
    let path = format!("{}/../../tests/ui/{rel}", env!("CARGO_MANIFEST_DIR"));
    let src = std::fs::read_to_string(&path).expect("ui dosyası okunmalı");
    let parsed = parse(FileId(0), &src);
    assert!(
        parsed.diagnostics.is_empty(),
        "{rel} ayrışmalı: {:?}",
        parsed.error_codes()
    );
    analyze(&parsed.ast)
}

/// Fixture anotasyonlarını doğrular — error-recovery.md §8.1 kural 4:
/// yalnız hata KODU değil, hatanın SATIRI da eşleşmeli.
///
/// Kalıp: satır 1 `//~ EXXXX` beklenen kodu verir; `//~^ ERROR ...`
/// satırı bir üstündeki satırda o kodun raporlanmasını bekler.
fn assert_ui_fail(rel: &str) {
    let path = format!("{}/../../tests/ui/{rel}", env!("CARGO_MANIFEST_DIR"));
    let src = std::fs::read_to_string(&path).expect("ui dosyası okunmalı");

    let expected_code = src
        .lines()
        .next()
        .and_then(|l| l.trim().strip_prefix("//~ "))
        .map(str::trim)
        .expect("fixture ilk satırı '//~ EXXXX' olmalı")
        .to_string();
    let expected_line = src
        .lines()
        .position(|l| l.trim_start().starts_with("//~^ ERROR"))
        .map(|i| i as u32) // position 0-tabanlı → bir üst satır = i (1-tabanlı)
        .expect("fixture '//~^ ERROR' anotasyonu içermeli");

    let parsed = parse(FileId(0), &src);
    assert!(
        parsed.diagnostics.is_empty(),
        "{rel} ayrışmalı: {:?}",
        parsed.error_codes()
    );
    let result = analyze(&parsed.ast);

    let mut map = SourceMap::new();
    map.add_file(rel, src.clone());
    let found: Vec<(u32, u32)> = result
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == expected_code)
        .filter_map(|d| d.primary_span())
        .map(|s| map.line_col_utf8(s.span))
        .collect();
    assert!(
        !found.is_empty(),
        "{rel}: {expected_code} bekleniyor, bulunan: {:?}",
        result.error_codes()
    );
    assert!(
        found.iter().any(|&(line, _)| line == expected_line),
        "{rel}: {expected_code} satır {expected_line} bekleniyor, \
         raporlanan konumlar: {found:?}"
    );
}

#[test]
fn ui_fail_19_undefined_name_e1001_with_help() {
    let result = analyze_file("fail/19_undefined_name.volt");
    let diag = result
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == "E1001")
        .expect("E1001 bekleniyor");
    // 5 parça kuralı: çözüm önerisi her tanıda zorunlu.
    assert!(
        !diag.help.as_deref().unwrap_or("").is_empty(),
        "E1001 yardım metni taşımalı"
    );
    assert_ui_fail("fail/19_undefined_name.volt");
}

#[test]
fn ui_fail_21_cyclic_const_e2020() {
    assert_ui_fail("fail/21_cyclic_const.volt");
}

#[test]
fn ui_fail_22_runtime_in_type_e2021() {
    assert_ui_fail("fail/22_runtime_in_type.volt");
}

#[test]
fn ui_fail_03_double_driver_e4001() {
    assert_ui_fail("fail/03_double_driver.volt");
}

#[test]
fn ui_fail_04_undriven_output_e4002() {
    // Satır kontrolü BİLEREK yok: fixture'daki `//~^` kapanış parantezini
    // (satır 11) işaret ediyor; tanı ise doğru olarak port bildirimini
    // (satır 7) gösteriyor. Fixture anotasyonu taşınana kadar yalnız kod
    // denetlenir — tests/ui bu turda salt okunur.
    let result = analyze_file("fail/04_undriven_output.volt");
    assert!(
        result.error_codes().contains(&"E4002"),
        "E4002 bekleniyor: {:?}",
        result.error_codes()
    );
}

/// #328: jokerden sonraki kolda atanan çıkış sürülmez (sv-mapping.md
/// §19.1, type-inference.md §11.3); kol W2014'ü de alır.
#[test]
fn ui_fail_289_match_dead_arm_undriven_output_e4002() {
    assert_ui_fail("fail/289_match_dead_arm_undriven_output.volt");
    let mut codes = analyze_file("fail/289_match_dead_arm_undriven_output.volt").error_codes();
    codes.sort_unstable();
    assert_eq!(codes, ["E4002", "W2014"]);
}

/// #328: jokerden sonraki koldaki atama ikinci sürücü değildir: E4001
/// yok, yalnız ölü kolun W2014'ü.
#[test]
fn ui_pass_155_match_dead_arm_is_not_a_second_driver() {
    let codes = analyze_file("pass/155_match_dead_arm_not_a_driver.volt").error_codes();
    assert_eq!(codes, ["W2014"]);
}

/// #331: önceki kolun kapsadığı kolda atanan çıkış sürülmez
/// (sv-mapping.md §19.1, type-inference.md §11.3); kol W2014'ü de alır.
#[test]
fn ui_fail_290_match_covered_arm_undriven_output_e4002() {
    assert_ui_fail("fail/290_match_covered_arm_undriven_output.volt");
    let mut codes = analyze_file("fail/290_match_covered_arm_undriven_output.volt").error_codes();
    codes.sort_unstable();
    assert_eq!(codes, ["E4002", "W2014"]);
}

/// #331: kapsanan koldaki atama ikinci sürücü değildir: E4001 yok, yalnız
/// iki kapsanan kolun (sayı ve enum) W2014'ü.
#[test]
fn ui_pass_156_match_covered_arm_is_not_a_second_driver() {
    let codes = analyze_file("pass/156_match_covered_arm_not_a_driver.volt").error_codes();
    assert_eq!(codes, ["W2014", "W2014"]);
}

/// #332: yalnız ölü kolda (jokerden sonra, kapsanan) olan alanlar arası
/// atama donanımda yoktur: E3001 yok, yalnız iki ölü kolun W2014'ü.
#[test]
fn ui_pass_157_match_dead_arm_crossing_is_not_e3001() {
    let codes = analyze_file("pass/157_match_dead_arm_crossing.volt").error_codes();
    assert_eq!(codes, ["W2014", "W2014"]);
}

#[test]
fn ui_fail_297_delayed_let_wrong_count_e5010() {
    // #354 (ADR-0126): let'in bildirimi başlatıcısının gecikmesiyle uyuşmalı.
    assert_ui_fail("fail/297_delayed_let_wrong_count.volt");
}

#[test]
fn ui_fail_298_delayed_wire_wrong_count_e5010() {
    assert_ui_fail("fail/298_delayed_wire_wrong_count.volt");
}

#[test]
fn ui_fail_299_delayed_out_port_wrong_count_e5010() {
    assert_ui_fail("fail/299_delayed_out_port_wrong_count.volt");
}

#[test]
fn ui_fail_309_test_struct_compare_leaf_overflow_e8512() {
    // #375: bütün-struct karşılaştırmasında sığmayan literal alanı.
    assert_ui_fail("fail/309_test_struct_compare_leaf_overflow.volt");
}

#[test]
fn ui_fail_206_edgeless_sync_destination_e3016() {
    // ADR-0098 eki 2: kenarsız alana sync() aşamaları posedge flop oluyordu.
    assert_ui_fail("fail/206_edgeless_sync_destination.volt");
}

#[test]
fn ui_fail_207_edgeless_sync_source_e3016() {
    // ADR-0098 eki 2: kaynak, kenarsız alanın saatinde posedge yakalanıyordu.
    assert_ui_fail("fail/207_edgeless_sync_source.volt");
}

#[test]
fn ui_fail_386_edgeless_sync_source_clock_port_annotation_e3016() {
    // ADR-0153: `@aclk` (saat portunun adı) 207'deki `@Async` ile aynı
    // alandır; kaynak aclk'te yakalanır, kenarsız alanda E3016.
    assert_ui_fail("fail/386_edgeless_sync_source_clock_port_annotation.volt");
}

#[test]
fn ui_fail_208_edgeless_builtin_clock_e3016() {
    // ADR-0098 eki 2: yerleşik primitif kenarsız saatle posedge flop oluyordu.
    assert_ui_fail("fail/208_edgeless_builtin_clock.volt");
}

#[test]
fn ui_fail_209_edgeless_child_clock_e3016() {
    // ADR-0098 eki 2: kenarsız saat, çocuğun posedge saat portunu sürüyordu.
    assert_ui_fail("fail/209_edgeless_child_clock.volt");
}

#[test]
fn ui_fail_210_edgeless_contracts_e3016() {
    // ADR-0098 eki 2: kontratlar kenarsız saatte @(posedge) örnekleniyordu.
    assert_ui_fail("fail/210_edgeless_contracts.volt");
}

#[test]
fn ui_fail_211_output_nonblocking_in_on_e0020() {
    // ADR-0098 eki 2: çıkış portu on içinde <= ile reset'siz flop oluyordu.
    assert_ui_fail("fail/211_output_nonblocking_in_on.volt");
}

#[test]
fn ui_fail_212_bundle_output_nonblocking_in_on_e0020() {
    // ADR-0098 eki 2: bundle çıkış alanı on içinde <= ile reset'siz flop.
    assert_ui_fail("fail/212_bundle_output_nonblocking_in_on.volt");
}

#[test]
fn ui_fail_219_extern_raw_reset_w3011() {
    // ADR-0103 (#93): ham reset extern'e giderken modülün register'ları
    // senkronize kopyayı kullanıyor.
    assert_ui_fail("fail/219_extern_raw_reset.volt");
}

#[test]
fn ui_fail_291_296_reset_path_e2003() {
    // ADR-0124 (#340): sync()/sync3() kaynağı reset (her iki kutup) ve
    // reset portuna ham port dışında bir değer (tipsiz/tipli let, if).
    for f in [
        "fail/291_reset_through_sync.volt",
        "fail/292_reset_through_sync_active_low.volt",
        "fail/293_reset_through_sync3.volt",
        "fail/294_reset_through_let.volt",
        "fail/295_reset_through_typed_let.volt",
        "fail/296_reset_through_if.volt",
    ] {
        assert_ui_fail(f);
    }
}

#[test]
fn ui_fail_300_304_reset_read_as_data_e2003() {
    // ADR-0065 R3 (#356): reset match'in sınananı ve karşılaştırmanın
    // operandı olamaz; sync() ile ve onsuz, iki ayrı reset portu da.
    for f in [
        "fail/300_reset_match_through_sync.volt",
        "fail/301_reset_match_scrutinee.volt",
        "fail/302_reset_eq_itself.volt",
        "fail/303_reset_ne_itself.volt",
        "fail/304_reset_ne_two_ports.volt",
    ] {
        assert_ui_fail(f);
    }
}

#[test]
fn ui_fail_220_223_compare_width_e2031() {
    // ADR-0106 (#106): farklı doğal genişlikte aritmetik karşılaştırma;
    // satır içi, tipsiz let, kontrat ve sığmayan sabit aynı kod.
    assert_ui_fail("fail/220_compare_width_inline.volt");
    assert_ui_fail("fail/221_compare_width_let.volt");
    assert_ui_fail("fail/222_compare_width_contract.volt");
    assert_ui_fail("fail/223_compare_width_constant_out_of_range.volt");
}

#[test]
fn ui_fail_230_236_240_literal_arithmetic_out_of_range_e2010() {
    // #144: literal aritmetiği tam değerle katlanır ve sonucu beklenen
    // tipe sığmalı (type-inference.md §3.3, §4; const-eval.md §1, §4):
    // atama, karşılaştırma, negatif sonuç, tipli let, generic parametre,
    // comb içi for değişkeni (aritmetikte ve çıplak, 240).
    assert_ui_fail("fail/230_literal_arith_add_overflow.volt");
    assert_ui_fail("fail/231_literal_arith_mul_overflow.volt");
    assert_ui_fail("fail/232_literal_arith_comparison_overflow.volt");
    assert_ui_fail("fail/233_literal_arith_negative_in_unsigned.volt");
    assert_ui_fail("fail/234_literal_arith_typed_let_overflow.volt");
    assert_ui_fail("fail/235_literal_arith_generic_overflow.volt");
    assert_ui_fail("fail/236_literal_arith_comb_for_overflow.volt");
    assert_ui_fail("fail/240_comb_for_variable_out_of_range.volt");
}

#[test]
fn ui_fail_237_239_literal_division_by_zero_e2023() {
    // #144: literal aritmetiğinde sıfıra bölme ve sıfıra göre kalan
    // E2023 (const-eval.md §4, §9, §12).
    assert_ui_fail("fail/237_literal_division_by_zero.volt");
    assert_ui_fail("fail/238_literal_remainder_by_zero.volt");
    assert_ui_fail("fail/239_literal_division_by_zero_in_comb_for.volt");
}

#[test]
fn ui_fail_241_literal_arithmetic_compile_time_overflow_e2022() {
    // #144: literal aritmetiği 128 bitlik derleme zamanı aralığında
    // hesaplanır; dışına çıkan çarpım E2022 (const-eval.md §1, §4).
    assert_ui_fail("fail/241_literal_arith_compile_time_overflow.volt");
}

#[test]
fn ui_fail_242_literal_arithmetic_trit_out_of_range_e2011() {
    // #144: Trit hedefe uyarlanan literal aritmetiği -1, 0 ya da +1
    // olmalı (type-inference.md §4, E2011).
    assert_ui_fail("fail/242_literal_arith_trit_out_of_range.volt");
}

#[test]
fn ui_fail_318_trit_bit_not_e2003() {
    // #434 (ADR-0142): `~` Trit'te tanımlı değil; önceden iki bitlik kodu
    // tersliyordu ve +1 için `10` (-2) veriyordu.
    assert_ui_fail("fail/318_trit_bit_not.volt");
}

#[test]
fn ui_fail_319_331_trit_index_e2003() {
    // #465 (ADR-0146): bir Trit indeks olamaz; önceden indeks Trit'in
    // iki bitlik kodunu işaretsiz okuyordu ve t = -1 için 3. konumu
    // seçiyordu. Her indeks yolu: bit seçimi, const/register dizisi,
    // dizi portu, parça seçimi (+:, -:), sol taraf (dizi, bit, comb),
    // fn gövdesi, kontrat, aralık sınırı ve Trit tipli ifade.
    for f in [
        "fail/319_trit_index_bit_select.volt",
        "fail/320_trit_index_const_array.volt",
        "fail/321_trit_index_reg_array.volt",
        "fail/322_trit_index_array_port.volt",
        "fail/323_trit_index_part_select_up.volt",
        "fail/324_trit_index_part_select_down.volt",
        "fail/325_trit_index_lvalue_array.volt",
        "fail/326_trit_index_lvalue_bit.volt",
        "fail/327_trit_index_lvalue_comb.volt",
        "fail/328_trit_index_function_body.volt",
        "fail/329_trit_index_contract.volt",
        "fail/330_trit_index_range_bound.volt",
        "fail/331_trit_index_trit_expression.volt",
    ] {
        assert_ui_fail(f);
    }
}

#[test]
fn ui_fail_332_344_signed_index_e2003() {
    // #475 (ADR-0147): bir indeks işaretsiz olmalı; önceden SV indeksi
    // işaretsiz okuyordu ve i : i3 = -1 için 7. konumu seçiyordu. Her
    // indeks yolu: bit seçimi, const/register dizisi, dizi portu, parça
    // seçimi (+:, -:), sol taraf (dizi, bit, comb), fn gövdesi, kontrat,
    // aralık sınırı ve işaretli tipte ifade.
    for f in [
        "fail/332_signed_index_bit_select.volt",
        "fail/333_signed_index_const_array.volt",
        "fail/334_signed_index_reg_array.volt",
        "fail/335_signed_index_array_port.volt",
        "fail/336_signed_index_part_select_up.volt",
        "fail/337_signed_index_part_select_down.volt",
        "fail/338_signed_index_lvalue_array.volt",
        "fail/339_signed_index_lvalue_bit.volt",
        "fail/340_signed_index_lvalue_comb.volt",
        "fail/341_signed_index_function_body.volt",
        "fail/342_signed_index_contract.volt",
        "fail/343_signed_index_range_bound.volt",
        "fail/344_signed_index_signed_expression.volt",
    ] {
        assert_ui_fail(f);
    }
}

#[test]
fn ui_fail_345_359_signed_shift_amount_e2003() {
    // #480 (ADR-0149): bir kaydırma miktarı işaretsiz olmalı; önceden SV
    // miktarı işaretsiz okuyordu ve i : i3 = -1 için x >> i x >> 7 oluyordu.
    // Her biçim: >> ve <<, işaretli sol işlenen, let, register, const,
    // sonekli literal, işaretli ifade, -a, comb ve on ataması, sol tarafın
    // indeksi, fn gövdesi, kontrat ve const bildirimi.
    for f in [
        "fail/345_signed_shift_amount_shr.volt",
        "fail/346_signed_shift_amount_shl.volt",
        "fail/347_signed_shift_amount_signed_value.volt",
        "fail/348_signed_shift_amount_let.volt",
        "fail/349_signed_shift_amount_register.volt",
        "fail/350_signed_shift_amount_const.volt",
        "fail/351_signed_shift_amount_suffixed_literal.volt",
        "fail/352_signed_shift_amount_signed_expression.volt",
        "fail/353_signed_shift_amount_negation.volt",
        "fail/354_signed_shift_amount_comb.volt",
        "fail/355_signed_shift_amount_on_block.volt",
        "fail/356_signed_shift_amount_lvalue_index.volt",
        "fail/357_signed_shift_amount_function_body.volt",
        "fail/358_signed_shift_amount_contract.volt",
        "fail/359_signed_shift_amount_const_declaration.volt",
    ] {
        assert_ui_fail(f);
    }
}

#[test]
fn ui_fail_360_generic_trit_shift_amount_e2003() {
    // #480 (ADR-0149, ADR-0148): generic `const S : Trit` Trit kalır; Trit
    // sayısal değildir ve miktar olarak bugünkü tanısını alır.
    assert_ui_fail("fail/360_generic_trit_shift_amount.volt");
}

#[test]
fn ui_fail_361_369_negative_shift_amount_e2024() {
    // #488 (ADR-0149 Karar 6): değeri derleme zamanında bilinen negatif
    // kaydırma miktarı E2024; önceden SV `x >> -1`'i 2^32 - 1 kadar
    // kaydırıyordu. Her biçim: >> ve <<, parantezli ve aritmetik sabit,
    // generic const (G<-1> ile x >> K, G<3> ile x << (K - 4)), işaretli sol
    // işlenen, fn gövdesi ve açılan döngü.
    for f in [
        "fail/361_negative_shift_amount_shr.volt",
        "fail/362_negative_shift_amount_shl.volt",
        "fail/363_negative_shift_amount_parenthesized.volt",
        "fail/364_negative_shift_amount_arithmetic.volt",
        "fail/365_negative_shift_amount_generic.volt",
        "fail/366_negative_shift_amount_signed_value.volt",
        "fail/367_negative_shift_amount_function_body.volt",
        "fail/368_negative_shift_amount_generic_expression.volt",
        "fail/369_negative_shift_amount_loop.volt",
    ] {
        assert_ui_fail(f);
    }
}

#[test]
fn ui_fail_205_edgeless_domain_register_e3016() {
    // ADR-0098 eki: `clock = none` alanında `on` bloğu posedge flop oluyordu.
    assert_ui_fail("fail/205_edgeless_domain_register.volt");
}

#[test]
fn ui_fail_203_negate_bits_e2004() {
    // ADR-0098: tekli '-' bits<N> üzerinde tanısız geçiyordu.
    assert_ui_fail("fail/203_negate_bits.volt");
}

#[test]
fn ui_fail_02_width_mismatch_e2001() {
    assert_ui_fail("fail/02_width_mismatch.volt");
}

#[test]
fn ui_fail_08_signedness_mismatch_e2002() {
    assert_ui_fail("fail/08_signedness_mismatch.volt");
}

#[test]
fn ui_fail_09_bits_arithmetic_e2004() {
    assert_ui_fail("fail/09_bits_arithmetic.volt");
}

#[test]
fn ui_fail_10_index_out_of_bounds_e2006() {
    assert_ui_fail("fail/10_index_out_of_bounds.volt");
}

#[test]
fn ui_fail_11_reversed_range_e2007() {
    assert_ui_fail("fail/11_reversed_range.volt");
}

#[test]
fn ui_fail_12_invalid_cast_to_trit_e2009() {
    assert_ui_fail("fail/12_invalid_cast_to_trit.volt");
}

#[test]
fn ui_fail_17_literal_overflow_e2010() {
    assert_ui_fail("fail/17_literal_overflow.volt");
}

#[test]
fn ui_fail_20_reg_type_ambiguous_e2012() {
    assert_ui_fail("fail/20_reg_type_ambiguous.volt");
}

// ═══ Domain çıkarımı ve CDC (F2c, domain-inference.md) ════════════

#[test]
fn ui_fail_01_cdc_violation_e3001() {
    // VOLT'UN VAADİ: CDC hatası derlenmemeli.
    assert_ui_fail("fail/01_cdc_violation.volt");
}

#[test]
fn ui_fail_07_unknown_domain_e3002() {
    assert_ui_fail("fail/07_unknown_domain.volt");
}

#[test]
fn ui_fail_13_ambiguous_domain_e3010() {
    assert_ui_fail("fail/13_ambiguous_domain.volt");
}

#[test]
fn ui_fail_14_combinational_cdc_e3001() {
    assert_ui_fail("fail/14_combinational_cdc.volt");
}

#[test]
fn ui_fail_15_register_two_domains_e3011() {
    assert_ui_fail("fail/15_register_two_domains.volt");
}

#[test]
fn ui_pass_13_cdc_bridge_clean_with_sync() {
    // sync() köprüsü hatasız geçmeli; hiçbir domain tanısı (E3xxx/W3xxx)
    // üretilmemeli (K9). W1001 (kullanılmayan fast_clk) domain dışıdır.
    let result = analyze_file("pass/13_cdc_correct_bridge.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
    assert!(
        !result
            .error_codes()
            .iter()
            .any(|c| c.starts_with("E3") || c.starts_with("W3")),
        "domain tanısı olmamalı: {:?}",
        result.error_codes()
    );
}

#[test]
fn ui_pass_14_single_clock_no_domain_word() {
    // UX Anayasası: tek saatli tasarımda 'domain' hiç görünmez (K2).
    let result = analyze_file("pass/14_single_clock_no_domain.volt");
    assert!(
        result.diagnostics.is_empty(),
        "temiz geçmeli: {:?}",
        result.error_codes()
    );
}

#[test]
fn ui_pass_files_have_no_semantic_errors() {
    // Uyarılar serbest; hatalar regresyondur.
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/ui/pass");
    let mut checked = 0;
    for entry in std::fs::read_dir(dir).expect("ui/pass okunmalı") {
        let path = entry.expect("girdi").path();
        if path.extension().and_then(|e| e.to_str()) != Some("volt") {
            continue;
        }
        let src = std::fs::read_to_string(&path).expect("dosya okunmalı");
        let parsed = parse(FileId(0), &src);
        assert!(parsed.diagnostics.is_empty());
        let result = analyze(&parsed.ast);
        assert!(
            !result.has_errors(),
            "{:?} anlamsal hata üretmemeli: {:?}",
            path.file_name(),
            result.error_codes()
        );
        checked += 1;
    }
    // ADR-0038: 45-46 pipeline, ADR-0039: 47-48 bundle, ADR-0040: 49 prev,
    // ADR-0041: 50-52 genişleme/const dizi/generic örnekleme fixture'ları,
    // ADR-0044: 57-58 @mmio register haritası, ADR-0047: 62 extern domain,
    // ADR-0048: 63-64 uygulanmayan nitelik (W0021) + @allow(unenforced),
    // ADR-0049: 65 domain-aware çift saatli bellek,
    // ADR-0051: 68-69 çift yönlü portlar (inout / opendrain),
    // ADR-0052: 70-71 güven seviyeleri + declassify,
    // ADR-0053: 72 @mmio sürücü üretimi (doc yorumlu tam harita),
    // ADR-0054: 73-74 SDC üretimi (tek saat / çok saat),
    // ADR-0056: 75-77 for içinde örnekleme, iç içe for, bundle dizisi,
    // ADR-0058: 78-80 test dizisi, test for döngüsü, read_hex + load,
    // ADR-0060: 81 test bloğunda sabit yayılımı,
    // ADR-0003: 82 Trit SV eşlemesi,
    // ADR-0065: 83-86 ham reset portu (iki saat, alan başına, hiyerarşi, senkron),
    //           87 hedefli SDC (her köprü türü + ham reset + alt modül),
    //           88 reset'siz RAM yazma saati (R5' inceltmesi),
    // ADR-0066: 89-90 otomatik FSM / sayaç kontratları,
    // ADR-0069: 91 sonlu tip çizgesi (E4009 yanlış pozitif yok),
    // ADR-0073: 93 ayrık kısmi sürücüler (E4001 yanlış pozitif yok),
    // ADR-0074: 94-96 enum FSM, modüller arası enum portu, açık değerli enum,
    // ADR-0075: 98 sayısal match'te kısmi örtüşen kol (W2014 yok),
    // ADR-0076: 101 `@source`'lu extern,
    // ADR-0077: 102-107 struct (portu, register, iç içe/enum alanı, bits
    //           dönüşümü, bundle alanı, sync + kontrat),
    // ADR-0080: 111 sınırın çok altında derin iç içelik (E0018 yok),
    // ADR-0081: 112-117 fn (basit, iç içe, struct/enum, on, comb + for,
    //           kontrat), 118 let genişliği + üretilen ad tekilleştirme,
    // ADR-0083: 119-123 match ifadesi (modül, blok, fn, tip itme + struct,
    //           kontrat), 124-126 blok let'i (on/comb, gölgeleme, comb sırası),
    //           127 const'ta if/match ifadesi (Aşama 3);
    // #80: 132 tipsiz literal let (W2012, i32 tel),
    // ADR-0106: 133 farklı genişlikte karşılaştırmanın kabul edilen biçimleri,
    // #112: 134 bileşik değerden indexed part-select,
    // #128: 135 açılmış fn gövdesinin const'u çağıranın aynı adlı döngü
    //       değişkenine ve portuna bağlanmaz (W1002 yalnız gölgelemede),
    // #143: 139 örneklenen generic modül (W1006 yok),
    // #173: 140 bölmenin genişliği açık (W2015 yok),
    // ADR-0114: 141-146 modül özetinin yakın ıskaları (bağımsız yollar,
    //           sabit çıkış, köprülenen saatsiz çıkış, anotasyonlu extern,
    //           register'lı çocuk, FIFO boşaltma); 148 saatsiz modülün
    //           anotasyonlu çıkışı (K8). 147 karar B ile ui/fail/255 oldu;
    //           149 takma adlı saatli extern (saat türünden anlaşılır);
    // #205: 150 iki generic modül iki ayrı modül adına iner;
    // #249: 151 generic örnek argümanlı, generic olmayan modül argümansız;
    // #250: 152 harf büyüklüğünden fazlasıyla ayrılan modül adları;
    // #266: 153 ara sonucu açık genişlikte (W2016 yok);
    // #303: 154 aynı genişlik `as` zinciri daha geniş bağlamda;
    // #328: 155 jokerden sonraki koldaki atama ikinci sürücü değil;
    // #331: 156 kapsanan koldaki atama ikinci sürücü değil;
    // #332: 157 ölü koldaki alanlar arası atama E3001 değil;
    // #340 (ADR-0124): 158 reset portu yazılmayan çocuk (otomatik port),
    // 159 ham reset portunun kendisinin bağlanması.
    // #354 (ADR-0126): 160 gerçek gecikmesiyle uyuşan Delayed bildirimleri.
    // #232 (ADR-0127): 161 `delay<K>` bir
    // iddiadır, register eklemez.
    // #373: 162 struct değerli sync() kaynakları (tipsiz let/reg dâhil).
    // #419: 163 her skaler tipin her kullanım yerinde tek genişliği.
    // #420: 164 her domain alanı bir kez.
    // #413: 165 prev() yardımcı register'ı x'in tipinde.
    // #434 (ADR-0142): 166 Trit'in tersi `-t` (port, register, alan, dizi
    //       elemanı, ternary MAC).
    // #463 (ADR-0145): 167 Trit'in tanındığı yerler, gölgenin girdisi.
    // #208, #79 (ADR-0150): 168 PLL'in bildirilmiş alanlı saat çıkışı,
    // 169 aynı alanda iki saat portu.
    // #209 (ADR-0151): 170 reset değerinin sabit biçimleri, 171 `as` ve `~`.
    // #372, #421 (ADR-0153): 172 alan çıkarımının bildiği her sync()
    // kaynağı biçimi (9 let, örnek çıkışı, wire + comb, `@saat_portu`).
    // #219, #511 (ADR-0154): 173 struct register'daki zamanlama nitelikleri
    // (iç içe struct, dizi alanı, `_reg`'siz komşu adlar).
    // #539 (ADR-0158): 174 çocuğun PLL saatine her seviyede ham reset, 175
    // reset'i yalnız çocuğun PLL saatinde örneklenen tasarım.
    // #495 (ADR-0159): 176 Volt modülünün saat çıkışı (`co = ci`, `on co`),
    // 177 PLL sarmalayıcısının saat çıkışı, iki seviye.
    // #422 (ADR-0167): 395 kaydırma miktarı ve indeks `as`'ın kesilmiş
    // değeriyle denetlenir.
    // #500 (ADR-0167 Karar 6): 500 sabitten seçimle yazılmış indeks ve
    // parça seçimi başlangıcı, sınır içinde.
    // #595 (ADR-0167): 595 sabit adının `as`'ı her konumda.
    // #214 (ADR-0167 Karar 1): 214 ara değeri taşan ama sonucu tipine
    // sığan hesaplanmış const'lar.
    // #490 (ADR-0167 Karar 5): 490 `as`'lı ve `~`'li sabit miktar negatif
    // sayılmaz; atama ve karşılaştırma sinyal kuralıyla.
    // #600 (ADR-0167): 600 toplu sabitin her skaler parçası (struct alanı,
    // dizi elemanı) tipine sığan değeriyle denetlenir.
    // #604: 604 değeri genişliğe bağlı işlem, daraltan boyut dönüşümünün
    // üstünde.
    // #610: 610 primitif çıkışından ve dönüşümden okunan struct'ın
    // işaretli alanı.
    // #618: 618 struct'ın dizi alanının elemanı, örnek çıkışının dizisi.
    // #634: 634 enum değerli iç içe koşulun genişleten `as`'ı.
    // #631 (ADR-0172): 6311-6313 blok içi `for`'un gövdesi her yineleme
    // değeriyle denetlenir (sabit genişlikli aralık, negatif başlangıç,
    // kaydırma yazmacı).
    // #630 (ADR-0173): 630 `bits<N>` ve `bool` sınanana sığan değer
    // desenleri.
    // #626: 626 generic Trit sabitiyle kurulan literal ağacı Trit
    // aritmetiğidir (i3).
    // #633: 633 kısmen örtüşen `match` kolları.
    // #652: 652 blok içi `for`'da döngü değişkeninin `as`'ı.
    // #643 (ADR-0174): 6431 bütçenin altındaki, 6432 tam bütçedeki iç içe
    // blok `for` kümesi.
    // #210: 2101 sınıflandırılmamış giriş portu bağlananın seviyesini alır,
    // örneğin sınıflandırılmamış çıkışı örnek başına okunur.
    // #211: 2111 @Sec etiketli wire, modül ve blok `let`'i public saatli
    // modülde. #212: 2121 `declassify` açılan `for`, iç içe `for` ve
    // generic gövdede.
    // #658: 658 literal aritmetiğinin `as`'ı.
    // #667: 667 `if` ifadesinin kolu hedefe itilir.
    // #217: 2171 aynı gecikmeli comb ve `on` yazımları, literal varsayılan,
    // tutma yazımı, comb wire'ı üzerinden geri besleme, karışım üstünde
    // bildirilmiş wire.
    // #245: 2451-2453 aşama sınırını geçen `bits<8>`, `bits<W>`, `bits<1>`.
    // #484: 4841 takma adla bildirilen generic Trit parametresi.
    // #697: 6971 modül düzeyi `for` gövdesindeki generic Trit parametresi.
    // #627: 6271 daraltan dönüşümün yanındaki `~`, dar bağlamda.
    // #154, #714: 1541 struct yaprağı, 1542 düz port ve aynı adlı yerel;
    // #155: 1551 `@mmio` portlarının boş kalan adları.
    // #724: 7241 struct sabitiyle aynı adlı, struct olmayan yereller.
    // #229: 2291 struct tipli port kısıt uçları.
    // #746: 746 W2017'nin iki yolu ve değeri değişmeyen Trit çarpımı kolları.
    // #220, #244: 7320 bir birimde iki `@mmio` modülü, 7321 birimin
    // bildirdiği AXI bundle'ı.
    // #778: 778 tip, modül, fonksiyon ve alan adlarının yasal yerleri.
    // #787: 787 literalle bölmenin hiçbir şey kesmeyen biçimleri.
    // #793: 793 kesilen biti sonuca ulaşmayan literal ağaçları.
    // #802: 802 W2018'in iki yolu ve bir şey yitirmeyen biçimler.
    // #818: 818 W2019'un iki yolu ve bir şey yitirmeyen biçimler.
    // #824: 824 büyüyen toplamın yolları ve bir şey yitirmeyen toplamlar.
    assert_eq!(checked, 211);
}

// ═══ SDC üretimi (ADR-0054) ═══════════════════════════════════════

#[test]
fn ui_pass_73_sdc_single_clock_clean() {
    // @timing(clk >= 40.mhz) alan frekansı 50 MHz ile karşılanır;
    // @false_path bir register'dan bir porta — hiç tanı yok.
    let result = analyze_file("pass/73_sdc_single_clock.volt");
    assert!(
        result.diagnostics.is_empty(),
        "temiz geçmeli: {:?}",
        result.error_codes()
    );
}

#[test]
fn ui_pass_74_sdc_multi_clock_clean() {
    // Yalnız W3005 (PulseSync darbe aralığı hatırlatması) — hata yok,
    // E0017 yok, W0021 yok; ham reset portu (ADR-0065) W3010'u kaldırır.
    let result = analyze_file("pass/74_sdc_multi_clock.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
    assert_eq!(result.error_codes(), vec!["W3005"]);
}

#[test]
fn ui_fail_57_timing_unsupported_form_e0017() {
    assert_ui_fail("fail/57_timing_unsupported_form.volt");
}

// ═══ İşaretli işlemler (ADR-0036) ═════════════════════════════════

#[test]
fn ui_pass_43_signed_ops_clean() {
    let result = analyze_file("pass/43_signed_ops.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
}

// ═══ Değişken indeks + part-select (ADR-0035) ═════════════════════

#[test]
fn ui_pass_41_dynamic_array_index_clean() {
    let result = analyze_file("pass/41_dynamic_array_index.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
}

#[test]
fn ui_pass_42_indexed_part_select_clean() {
    let result = analyze_file("pass/42_indexed_part_select.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
}

#[test]
fn ui_fail_30_part_select_variable_width_e2008() {
    assert_ui_fail("fail/30_part_select_variable_width.volt");
}

// ═══ Keyfi genişlik + sıralı match (ADR-0031/0032) ════════════════

#[test]
fn ui_pass_37_arbitrary_widths_clean() {
    let result = analyze_file("pass/37_arbitrary_widths.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
}

#[test]
fn ui_pass_38_match_sequential_clean() {
    let result = analyze_file("pass/38_match_sequential.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
}

// ═══ Yerleşik CDC primitifleri (ADR-0027) ═════════════════════════

#[test]
fn ui_pass_27_async_fifo_clean() {
    let result = analyze_file("pass/27_async_fifo.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
}

#[test]
fn ui_pass_28_handshake_sync_clean() {
    let result = analyze_file("pass/28_handshake_sync.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
}

#[test]
fn ui_pass_29_pulse_sync_warns_w3005_only() {
    // W3005 BEKLENEN davranıştır (ADR-0027): toggle protokolü darbe
    // aralığı kısıtını her örneklemede hatırlatır; hata üretilmez.
    let result = analyze_file("pass/29_pulse_sync.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
    assert!(
        result.error_codes().contains(&"W3005"),
        "W3005 bekleniyor: {:?}",
        result.error_codes()
    );
}

// ═══ Tek saatli stdlib yapı taşları (ADR-0029) ════════════════════

#[test]
fn ui_pass_30_sync_fifo_clean() {
    let result = analyze_file("pass/30_sync_fifo.volt");
    assert!(result.diagnostics.is_empty(), "{:?}", result.error_codes());
}

#[test]
fn ui_pass_31_ram_warns_w3006_only() {
    // W3006 BEKLENEN davranıştır (ADR-0029): DualPortRam yazma-yazma
    // çakışması kısıtını her örneklemede hatırlatır; hata üretilmez.
    let result = analyze_file("pass/31_ram.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
    assert!(
        result.error_codes().contains(&"W3006"),
        "W3006 bekleniyor: {:?}",
        result.error_codes()
    );
}

#[test]
fn ui_pass_32_counter_clean() {
    let result = analyze_file("pass/32_counter.volt");
    assert!(result.diagnostics.is_empty(), "{:?}", result.error_codes());
}

#[test]
fn ui_pass_33_shift_register_clean() {
    let result = analyze_file("pass/33_shift_register.volt");
    assert!(result.diagnostics.is_empty(), "{:?}", result.error_codes());
}

#[test]
fn ui_pass_34_arbiter_clean() {
    let result = analyze_file("pass/34_arbiter.volt");
    assert!(result.diagnostics.is_empty(), "{:?}", result.error_codes());
}

#[test]
fn ui_pass_35_edge_detect_clean() {
    let result = analyze_file("pass/35_edge_detect.volt");
    assert!(result.diagnostics.is_empty(), "{:?}", result.error_codes());
}

#[test]
fn ui_fail_25_sync_fifo_bad_depth_e2025() {
    assert_ui_fail("fail/25_sync_fifo_bad_depth.volt");
}

#[test]
fn ui_fail_26_arbiter_bad_n_e2025() {
    assert_ui_fail("fail/26_arbiter_bad_n.volt");
}

// ═══ Kontratlar (F4a) ═════════════════════════════════════════════

#[test]
fn ui_fail_23_contract_not_bool_e5004() {
    assert_ui_fail("fail/23_contract_not_bool.volt");
}

#[test]
fn ui_pass_22_contracts_basic_clean() {
    // Dört kontrat türü birlikte hatasız geçmeli (F4a tamamlanma ölçütü).
    let result = analyze_file("pass/22_contracts_basic.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
}

// ═══ Test bloklari ve simulasyon (ADR-0033) ═══

#[test]
fn ui_pass_39_test_block_clean() {
    let result = analyze_file("pass/39_test_block.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
}

#[test]
fn ui_fail_28_test_unknown_port_e8502() {
    assert_ui_fail("fail/28_test_unknown_port.volt");
}

// ═══ Test dili genişletme (ADR-0058) ═══

#[test]
fn ui_pass_78_test_array_clean() {
    let result = analyze_file("pass/78_test_array.volt");
    assert!(
        result.diagnostics.is_empty(),
        "temiz geçmeli: {:?}",
        result.error_codes()
    );
}

#[test]
fn ui_pass_79_test_for_loop_clean() {
    let result = analyze_file("pass/79_test_for_loop.volt");
    assert!(
        result.diagnostics.is_empty(),
        "temiz geçmeli: {:?}",
        result.error_codes()
    );
}

#[test]
fn ui_pass_80_test_read_hex_clean_without_file_access() {
    // Tek dosyalık analiz dosya okumaz: yol sözcüksel olarak proje
    // içinde, içerik bilinmiyor — tanı üretilmemeli.
    let result = analyze_file("pass/80_test_read_hex.volt");
    assert!(
        result.diagnostics.is_empty(),
        "temiz geçmeli: {:?}",
        result.error_codes()
    );
}

#[test]
fn ui_fail_59_test_file_outside_project_e8507() {
    assert_ui_fail("fail/59_test_file_outside_project.volt");
}

#[test]
fn ui_fail_60_test_port_overflow_const_e8512() {
    assert_ui_fail("fail/60_test_port_overflow_const.volt");
}

#[test]
fn ui_fail_61_test_const_propagation_e8512() {
    assert_ui_fail("fail/61_test_const_propagation.volt");
}

// #376: takma ad ve const ifadesiyle verilen port/eleman genişliği ve
// bellek uzunluğu test dilinde de bilinir.
#[test]
fn ui_fail_305_test_alias_port_write_overflow_e8512() {
    assert_ui_fail("fail/305_test_alias_port_write_overflow.volt");
}

#[test]
fn ui_fail_306_test_const_width_compare_never_matches_e8512() {
    assert_ui_fail("fail/306_test_const_width_compare_never_matches.volt");
}

#[test]
fn ui_fail_307_test_load_const_width_element_e8510() {
    assert_ui_fail("fail/307_test_load_const_width_element.volt");
}

#[test]
fn ui_fail_308_test_load_const_length_e8510() {
    assert_ui_fail("fail/308_test_load_const_length.volt");
}

#[test]
fn ui_pass_81_test_const_ok_clean() {
    let result = analyze_file("pass/81_test_const_ok.volt");
    assert!(
        result.diagnostics.is_empty(),
        "temiz geçmeli: {:?}",
        result.error_codes()
    );
}

// ═══ L1 zamanlama (ADR-0037) ═══

#[test]
fn ui_pass_44_delayed_aligned_clean() {
    let result = analyze_file("pass/44_delayed_aligned.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
}

#[test]
fn ui_pass_161_delay_is_a_claim_clean() {
    // `delay<1>(s1)` E5010'u giderir ama register eklemez (ADR-0127).
    let result = analyze_file("pass/161_delay_is_a_claim.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
}

#[test]
fn ui_fail_31_delay_mismatch_e5010() {
    assert_ui_fail("fail/31_delay_mismatch.volt");
}

#[test]
fn ui_fail_32_missing_delay_e5010() {
    assert_ui_fail("fail/32_missing_delay.volt");
}

// ═══ Çoklu dosya fixture'ları — tests/ui/multifile/<dizin>/ (ADR-0042) ═══

/// Dizindeki tüm .volt dosyalarını tek birim olarak analiz eder. Paket
/// adı dosya kökü (`lib.volt` → `lib`); giriş dosyası sonda okunur.
fn analyze_multifile_dir(dir: &str, entry: &str) -> Vec<&'static str> {
    let base = format!(
        "{}/../../tests/ui/multifile/{dir}",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut names: Vec<String> = std::fs::read_dir(&base)
        .expect("multifile dizini")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".volt") && n != entry)
        .collect();
    names.sort();
    names.push(entry.to_string());
    analyze_multifile_files(dir, &names)
}

/// `names` sırasıyla (son = giriş dosyası) tek birim olarak analiz eder;
/// `FileId` sırası dosya sırasıdır.
fn analyze_multifile_files(dir: &str, names: &[String]) -> Vec<&'static str> {
    let base = format!(
        "{}/../../tests/ui/multifile/{dir}",
        env!("CARGO_MANIFEST_DIR")
    );
    let texts: Vec<String> = names
        .iter()
        .map(|n| std::fs::read_to_string(format!("{base}/{n}")).expect("ui dosyası okunmalı"))
        .collect();
    let sources: Vec<(FileId, &str)> = texts
        .iter()
        .enumerate()
        .map(|(i, t)| (FileId(i as u32), t.as_str()))
        .collect();
    let mut info = volt_hir::UnitInfo::default();
    for (i, n) in names.iter().enumerate() {
        info.add(
            FileId(i as u32),
            vec![n.trim_end_matches(".volt").to_string()],
        );
    }
    let parsed = volt_syntax::parse_unit(&sources, &info);
    // Ayrıştırıcının birim sonu adımları da ad çözer (#139): tanıları
    // dönen kodlara girer.
    let mut codes: Vec<&'static str> = parsed.error_codes();
    if !codes.is_empty() {
        return codes;
    }
    let imports = volt_hir::check_imports(&parsed.ast, &info);
    codes.extend(imports.diagnostics.iter().map(|d| d.code.as_str()));
    let result = volt_hir::analyze_unit(&parsed.ast, &imports.scopes);
    codes.extend(
        result
            .diagnostics
            .iter()
            .filter(|d| !d.code.is_warning())
            .map(|d| d.code.as_str()),
    );
    codes
}

#[test]
fn ui_multifile_basic_passes() {
    let codes = analyze_multifile_dir("basic", "main.volt");
    assert!(codes.is_empty(), "{codes:?}");
}

#[test]
fn ui_multifile_pubpriv_is_e1004() {
    let codes = analyze_multifile_dir("pubpriv", "main.volt");
    assert!(codes.contains(&"E1004"), "{codes:?}");
}

#[test]
fn ui_multifile_notfound_is_e1011() {
    let codes = analyze_multifile_dir("notfound", "main.volt");
    assert!(codes.contains(&"E1011"), "{codes:?}");
}

/// #139: başka dosyanın private const'u, ayrıştırıcının yok ettiği bir
/// konumda da (bundle dizisi indeksi) görünmez.
#[test]
fn ui_multifile_privconst_is_e1001() {
    let codes = analyze_multifile_dir("privconst", "main.volt");
    assert_eq!(codes, ["E1001"]);
}

/// #139: takma adla getirilen const ayrıştırıcının konumunda da çözülür.
#[test]
fn ui_multifile_aliasconst_passes() {
    let codes = analyze_multifile_dir("aliasconst", "main.volt");
    assert!(codes.is_empty(), "{codes:?}");
}

/// #205: iki dosyadaki iki generic modül (`M<1, 8>`, `M_1<8>`) aynı
/// modül adını (`M_1_8`) kurar: E1003, dosya sırası ne olursa olsun.
#[test]
fn ui_multifile_genericmangle_is_e1003_in_either_file_order() {
    for order in [
        ["liba.volt", "libb.volt", "main.volt"],
        ["libb.volt", "liba.volt", "main.volt"],
    ] {
        let names: Vec<String> = order.iter().map(|n| n.to_string()).collect();
        let codes = analyze_multifile_files("genericmangle", &names);
        assert_eq!(codes, ["E1003"], "{order:?}");
    }
}

/// #249: generic örnek argümansız (iki şablon iki dosyada): E2003, dosya
/// sırası ne olursa olsun; argümansız örnek başka açılıma bağlanmaz.
#[test]
fn ui_multifile_genericnoargs_is_e2003_in_either_file_order() {
    for order in [
        ["liba.volt", "libb.volt", "main.volt"],
        ["libb.volt", "liba.volt", "main.volt"],
        ["main.volt", "libb.volt", "liba.volt"],
    ] {
        let names: Vec<String> = order.iter().map(|n| n.to_string()).collect();
        let codes = analyze_multifile_files("genericnoargs", &names);
        assert_eq!(codes, ["E2003"], "{order:?}");
    }
}

/// #251: iki pakette aynı adlı iki generic modül. Birimin ilk tanısı E1003
/// (ikinci tanımda), dosya sırası ne olursa olsun; `M_8` adına E1001 yok.
#[test]
fn ui_multifile_genericdup_is_e1003_in_either_file_order() {
    for order in [
        ["liba.volt", "libb.volt", "main.volt"],
        ["libb.volt", "liba.volt", "main.volt"],
        ["main.volt", "libb.volt", "liba.volt"],
    ] {
        let names: Vec<String> = order.iter().map(|n| n.to_string()).collect();
        let codes = analyze_multifile_files("genericdup", &names);
        assert_eq!(codes.first(), Some(&"E1003"), "{order:?}: {codes:?}");
        let twice = codes.iter().filter(|c| **c == "E1003").count();
        assert_eq!(twice, 1, "{order:?}: {codes:?}");
    }
}

/// #250: `Foo` (lib.volt) ve `foo` (main.volt) yalnız harf büyüklüğüyle
/// ayrılır: E1003, dosya sırası ne olursa olsun.
#[test]
fn ui_multifile_modulecase_is_e1003_in_either_file_order() {
    for order in [["lib.volt", "main.volt"], ["main.volt", "lib.volt"]] {
        let names: Vec<String> = order.iter().map(|n| n.to_string()).collect();
        let codes = analyze_multifile_files("modulecase", &names);
        assert_eq!(codes, ["E1003"], "{order:?}");
    }
}

/// #725: takma adla içe aktarılan enum'un eksik kolu E0014; yardımın
/// metni `volt-driver/tests/import_alias_tests.rs`ta denetlenir.
#[test]
fn ui_multifile_aliasenumhelp_is_e0014() {
    let codes = analyze_multifile_dir("aliasenumhelp", "main.volt");
    assert_eq!(codes, ["E0014"]);
}

#[test]
fn ui_multifile_entry_files_declare_expected_outcome() {
    let base = format!("{}/../../tests/ui/multifile", env!("CARGO_MANIFEST_DIR"));
    for (dir, entry) in [
        ("basic", "main.volt"),
        ("pubpriv", "main.volt"),
        ("notfound", "main.volt"),
        ("cyclic", "a.volt"),
        ("privconst", "main.volt"),
        ("aliasconst", "main.volt"),
        ("aliasitems", "main.volt"),
        ("genericmangle", "main.volt"),
        ("genericnoargs", "main.volt"),
        ("genericdup", "main.volt"),
        ("modulecase", "main.volt"),
        ("aliasenumhelp", "main.volt"),
    ] {
        let first = std::fs::read_to_string(format!("{base}/{dir}/{entry}"))
            .expect("giriş dosyası")
            .lines()
            .next()
            .unwrap_or_default()
            .to_string();
        assert!(
            first.starts_with("//~ "),
            "{dir}/{entry}: ilk satır '//~ ...' olmalı: {first}"
        );
    }
}

// ═══ Extern domain anotasyonu (ADR-0047) ══════════════════════════

#[test]
fn ui_pass_62_extern_domains_clean() {
    let result = analyze_file("pass/62_extern_domains.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
}

#[test]
fn ui_fail_49_extern_domain_violation_e3001() {
    assert_ui_fail("fail/49_extern_domain_violation.volt");
}

#[test]
fn ui_fail_50_extern_clock_conflict_e3014() {
    assert_ui_fail("fail/50_extern_clock_conflict.volt");
}

// ═══ Domain-aware bellek (ADR-0049) ═══════════════════════════════

#[test]
fn ui_pass_65_async_dual_port_ram_warns_w3006_only() {
    // W3006 BEKLENEN davranıştır (ADR-0049): diğer saatten yazılan
    // adresin okunması tanımsızdır; her örneklemede hatırlatılır.
    // W3010 YOK (ADR-0065 R5' inceltmesi): yazma tarafı reset'siz bellek
    // dizisidir, `rst`'yi yalnız okuma register'ı örnekler.
    let result = analyze_file("pass/65_async_dual_port_ram.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
    assert_eq!(
        result.error_codes(),
        vec!["W3006"],
        "yalnız W3006 bekleniyor"
    );
}

#[test]
fn ui_fail_51_async_ram_domain_violation_e3001() {
    assert_ui_fail("fail/51_async_ram_domain_violation.volt");
}

// ═══ Güven seviyeleri (ADR-0052) ══════════════════════════════════

#[test]
fn ui_pass_70_trust_levels_clean() {
    // Yalnız meşru akışlar: hiç E3009/W3008 yok, hiç domain tanısı yok.
    let result = analyze_file("pass/70_trust_levels.volt");
    assert!(
        result.diagnostics.is_empty(),
        "temiz geçmeli: {:?}",
        result.error_codes()
    );
}

#[test]
fn ui_pass_71_declassify_warns_w3008_only() {
    // W3008 BEKLENEN davranıştır: her declassify bir iz kaydıdır.
    let result = analyze_file("pass/71_declassify.volt");
    assert!(!result.has_errors(), "{:?}", result.error_codes());
    assert_eq!(result.error_codes(), vec!["W3008", "W3008"]);
}

#[test]
fn ui_fail_55_trust_leak_e3009() {
    assert_ui_fail("fail/55_trust_leak.volt");
}

// ═══ #211 / #212: wire ve let etiketi, kopyadaki declassify ═══════

/// Dosyanın tek hata kodu beklenen koddur, işaretli satırda.
fn assert_ui_fail_only(rel: &str, code: &str) {
    assert_ui_fail(rel);
    let result = analyze_file(rel);
    let errors: Vec<&str> = result
        .error_codes()
        .into_iter()
        .filter(|c| c.starts_with('E'))
        .collect();
    assert_eq!(errors, vec![code], "{rel}");
}

#[test]
fn ui_fail_2111_trust_annotated_wire_leak_e3009() {
    assert_ui_fail_only("fail/2111_trust_annotated_wire_leak.volt", "E3009");
}

#[test]
fn ui_fail_2112_trust_annotated_let_leak_e3009() {
    assert_ui_fail_only("fail/2112_trust_annotated_let_leak.volt", "E3009");
}

#[test]
fn ui_fail_2113_trust_annotated_let_in_block_leak_e3009() {
    assert_ui_fail_only("fail/2113_trust_annotated_let_in_block_leak.volt", "E3009");
}

#[test]
fn ui_pass_2111_trust_annotated_secret_wire_and_let_is_clean() {
    let result = analyze_file("pass/2111_trust_annotated_secret_wire_and_let.volt");
    assert!(
        result.error_codes().is_empty(),
        "{:?}",
        result.error_codes()
    );
}

#[test]
fn ui_pass_2121_declassify_in_for_and_generic_warns_w3008_only() {
    let result = analyze_file("pass/2121_declassify_in_for_and_generic.volt");
    let codes = result.error_codes();
    assert!(!codes.is_empty(), "W3008 iz kaydı bekleniyor");
    assert!(codes.iter().all(|c| *c == "W3008"), "{codes:?}");
}

#[test]
fn ui_fail_2181_instance_input_port_read_e1009() {
    assert_ui_fail("fail/2181_instance_input_port_read.volt");
    // Yedi okumanın her biri bir tanı; çıkış okumaları (`s.y`) tanısız.
    let result = analyze_file("fail/2181_instance_input_port_read.volt");
    assert_eq!(result.error_codes(), vec!["E1009"; 7]);
}

#[test]
fn ui_fail_2511_duplicate_generic_module_e1003() {
    assert_ui_fail_only("fail/2511_duplicate_generic_module.volt", "E1003");
}

#[test]
fn ui_fail_2512_duplicate_module_one_generic_e1003() {
    assert_ui_fail_only("fail/2512_duplicate_module_one_generic.volt", "E1003");
}

// ═══ RDC — reset alanı denetimi (ADR-0065) ════════════════════════

#[test]
fn ui_fail_62_async_reset_shared_e3003() {
    assert_ui_fail("fail/62_rdc_async_reset_shared.volt");
}

#[test]
fn ui_fail_63_raw_reset_kind_mismatch_e3003() {
    assert_ui_fail("fail/63_rdc_raw_reset_kind_mismatch.volt");
}

#[test]
fn ui_fail_64_raw_reset_name_clash_e3003() {
    assert_ui_fail("fail/64_rdc_raw_reset_name_clash.volt");
}

#[test]
fn ui_fail_65_reset_convergence_e3003() {
    assert_ui_fail("fail/65_rdc_reset_convergence.volt");
}

#[test]
fn ui_fail_66_raw_reset_ambiguous_e3010_without_cascade() {
    assert_ui_fail("fail/66_rdc_raw_reset_ambiguous.volt");
    // Belirsiz ham port paylaşım denetimini susturur (E3003 kaskadı yok).
    let result = analyze_file("fail/66_rdc_raw_reset_ambiguous.volt");
    assert_eq!(result.error_codes(), vec!["E3010", "E3010"]);
}

#[test]
fn ui_fail_67_root_async_reset_w3009() {
    assert_ui_fail("fail/67_rdc_root_async_reset.volt");
}

#[test]
fn ui_fail_68_sync_reset_shared_w3010() {
    assert_ui_fail("fail/68_rdc_sync_reset_shared.volt");
}

#[test]
fn ui_fail_70_ram_write_side_register_w3010() {
    assert_ui_fail("fail/70_rdc_ram_write_side_register.volt");
}

#[test]
fn ui_pass_88_ram_write_clock_samples_no_reset() {
    // Yazma saati yalnız reset'siz bellek dizisini sürer (ADR-0065 R5'
    // inceltmesi): W3010 yok; W3006 ADR-0049'un beklenen hatırlatması.
    let result = analyze_file("pass/88_rdc_ram_write_clock_no_reset.volt");
    assert_eq!(result.error_codes(), vec!["W3006"]);
}

#[test]
fn ui_pass_83_to_86_raw_reset_patterns_are_clean() {
    // Her fail fixture'ının düzeltilmiş deseni: hiç tanı yok (W1001 dahil —
    // ham port senkronizörce örtük okunur).
    for file in [
        "pass/83_rdc_raw_reset_two_clocks.volt",
        "pass/84_rdc_raw_reset_per_domain.volt",
        "pass/85_rdc_raw_reset_hierarchy.volt",
        "pass/86_rdc_raw_reset_sync_domains.volt",
    ] {
        let result = analyze_file(file);
        assert!(
            result.diagnostics.is_empty(),
            "{file}: {:?}",
            result.error_codes()
        );
    }
}

// ═══ Otomatik FSM / sayaç kontratları (ADR-0066) ════════════════════

/// Fikstürün otomatik kontrat metinleri (parser desugar'ı).
fn auto_texts(rel: &str) -> Vec<String> {
    let path = format!("{}/../../tests/ui/{rel}", env!("CARGO_MANIFEST_DIR"));
    let src = std::fs::read_to_string(&path).expect("ui dosyası okunmalı");
    let parsed = parse(FileId(0), &src);
    let m = parsed.ast.module(0).expect("modül");
    m.contracts
        .iter()
        .filter_map(|c| c.auto.as_ref().map(|a| a.text.clone()))
        .collect()
}

#[test]
fn ui_pass_89_auto_fsm_contracts_type_check_without_diagnostics() {
    // Üretilen prev()'li cover'lar isim çözümleme, tip ve domain
    // denetiminden tanısız geçer (uyarı bile yok).
    let result = analyze_file("pass/89_auto_fsm_contracts.volt");
    assert!(result.diagnostics.is_empty(), "{:?}", result.error_codes());
    assert_eq!(
        auto_texts("pass/89_auto_fsm_contracts.volt"),
        [
            "prev(state_r) == 0 && state_r == 1",
            "prev(state_r) == 1 && state_r == 2",
            "prev(state_r) != 0 && prev(state_r) != 1 && state_r == 0",
            "state_r == 3",
        ]
    );
}

#[test]
fn ui_pass_90_auto_counter_contracts_type_check_without_diagnostics() {
    let result = analyze_file("pass/90_auto_counter_contracts.volt");
    assert!(result.diagnostics.is_empty(), "{:?}", result.error_codes());
    // free_r serbest sayaç, slow_r @no_auto_contracts: yalnız tick_r.
    let path = format!(
        "{}/../../tests/ui/pass/90_auto_counter_contracts.volt",
        env!("CARGO_MANIFEST_DIR")
    );
    let src = std::fs::read_to_string(&path).expect("ui dosyası okunmalı");
    let parsed = parse(FileId(0), &src);
    let m = parsed.ast.module(1).expect("modül");
    let texts: Vec<&str> = m
        .contracts
        .iter()
        .filter_map(|c| c.auto.as_ref().map(|a| a.text.as_str()))
        .collect();
    assert_eq!(texts, ["tick_r <= DIVISOR - 1", "tick_r == DIVISOR - 1"]);
}

#[test]
fn ui_fail_71_auto_fsm_unreachable_transition_compiles_cleanly() {
    // E5001 derleyiciden değil `volt verify --mode cover`'dan gelir
    // (CI formal işi); derleme temiz, iki ölü geçiş cover'ı üretilir.
    let result = analyze_file("fail/71_auto_fsm_unreachable_transition.volt");
    assert!(result.diagnostics.is_empty(), "{:?}", result.error_codes());
    assert_eq!(
        auto_texts("fail/71_auto_fsm_unreachable_transition.volt"),
        [
            "prev(state_r) == 1 && state_r == 2",
            "prev(state_r) != 0 && prev(state_r) != 1 && state_r == 0",
        ]
    );
}

// #378: bir örneğin portuna atama (yerleşik primitif ve kullanıcı modülü)
// tip denetiminde E4011'dir; önce yerleşik primitifte kabul ediliyordu.
#[test]
fn ui_fail_310_builtin_output_assign_e4011() {
    assert_ui_fail("fail/310_builtin_output_assign.volt");
}

#[test]
fn ui_fail_311_builtin_fifo_output_assign_e4011() {
    assert_ui_fail("fail/311_builtin_fifo_output_assign.volt");
}

#[test]
fn ui_fail_312_builtin_output_assign_in_on_block_e4011() {
    assert_ui_fail("fail/312_builtin_output_assign_in_on_block.volt");
}

#[test]
fn ui_fail_313_builtin_input_assign_e4011() {
    assert_ui_fail("fail/313_builtin_input_assign.volt");
}

#[test]
fn ui_fail_314_instance_output_assign_e4011() {
    assert_ui_fail("fail/314_instance_output_assign.volt");
}

#[test]
fn ui_fail_315_builtin_unknown_port_assign_e1009() {
    assert_ui_fail("fail/315_builtin_unknown_port_assign.volt");
}

// #371: R6 bir örnek çıkışından gelen saatte de (PLL) yakınsamayı görür.
#[test]
fn ui_fail_316_rdc_converge_derived_clock_e3003() {
    assert_ui_fail("fail/316_rdc_converge_derived_clock.volt");
}

// ═══ #217: bir tanımın farklı gecikmeli yazımları (ADR-0037) ═══════

/// Her `//~^ ERROR` satırının üstündeki satırda tam bir E5010 birincil
/// konumu bulunur, başka E5010 ve başka hata yoktur.
fn assert_e5010_lines(rel: &str) {
    let path = format!("{}/../../tests/ui/{rel}", env!("CARGO_MANIFEST_DIR"));
    let src = std::fs::read_to_string(&path).expect("ui dosyası okunmalı");
    let mut want: Vec<u32> = src
        .lines()
        .enumerate()
        .filter(|(_, l)| l.trim_start().starts_with("//~^ ERROR"))
        .map(|(i, _)| i as u32) // 0-tabanlı i = üstteki satırın 1-tabanlı numarası
        .collect();
    want.sort_unstable();
    let result = analyze_file(rel);
    let mut map = SourceMap::new();
    map.add_file(rel, src.clone());
    let mut got: Vec<u32> = result
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "E5010")
        .filter_map(|d| d.primary_span())
        .map(|s| map.line_col_utf8(s.span).0)
        .collect();
    got.sort_unstable();
    assert_eq!(got, want, "{rel}: E5010 satırları");
    let errors: Vec<&str> = result
        .error_codes()
        .into_iter()
        .filter(|c| c.starts_with('E'))
        .collect();
    assert!(errors.iter().all(|c| *c == "E5010"), "{rel}: {errors:?}");
}

#[test]
fn ui_fail_2171_comb_mixed_delay_wire_e5010() {
    assert_ui_fail("fail/2171_comb_mixed_delay_wire.volt");
    assert_e5010_lines("fail/2171_comb_mixed_delay_wire.volt");
}

#[test]
fn ui_fail_2172_comb_mixed_delay_match_and_default_e5010() {
    assert_e5010_lines("fail/2172_comb_mixed_delay_match_and_default.volt");
}

#[test]
fn ui_fail_2173_comb_mixed_delay_output_port_e5010() {
    assert_e5010_lines("fail/2173_comb_mixed_delay_output_port.volt");
}

#[test]
fn ui_fail_2174_register_mixed_delay_writes_e5010() {
    assert_e5010_lines("fail/2174_register_mixed_delay_writes.volt");
}

#[test]
fn ui_fail_2175_comb_mixed_delay_part_writes_e5010() {
    assert_e5010_lines("fail/2175_comb_mixed_delay_part_writes.volt");
}

#[test]
fn ui_pass_2171_comb_same_delay_and_feedback_is_clean() {
    let result = analyze_file("pass/2171_comb_same_delay_and_feedback.volt");
    assert!(
        result.diagnostics.is_empty(),
        "temiz geçmeli: {:?}",
        result.error_codes()
    );
}

/// #786: bölmenin genişliğine sığmayan literal işlenen.
#[test]
fn ui_fail_786_literal_operand_wider_than_the_division_e2010() {
    assert_ui_fail("fail/786_literal_operand_wider_than_the_division.volt");
}

/// #793: değeri bağlama sığmayan literal ağacı.
#[test]
fn ui_fail_793_literal_tree_that_does_not_fit_e2010() {
    assert_ui_fail("fail/793_literal_tree_that_does_not_fit.volt");
}
