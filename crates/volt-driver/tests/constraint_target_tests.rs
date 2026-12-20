//! Kısıt hedeflerinin hücre adları (#219, #511, ADR-0154).
//!
//! Bir register'ın kısıt dosyasındaki hücre adları üretilen SV'nin
//! adlandırma kuralından tek bir tablodan türer: struct register alan
//! başına bir SV sinyalidir (ADR-0077 Karar 5), kısıt da alan başına bir
//! desen yazar (`get_cells {p_a_reg* p_b_reg*}`, ADR-0154 bu biçimi
//! tanımlar). Bir niteliğin ya da `sync()` aşamasının `<ad>_reg*` deseni
//! modülün başka bir flop'unun hücrelerini de seçiyorsa E0017 (ADR-0154):
//! tanı iki adı, nedeni ve yeniden adlandırmayı söyler; önerilen ad
//! uygulanınca tanı gider.
//!
//! SDC/XDC metni ADR-0054 ve ADR-0154'ün tanımladığı biçimle karşılaştırılır;
//! struct alanlarının adları elle değil, üretilen SV'deki register
//! bildirimlerinden okunur (tablonun SV kuralından türediği).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn volt() -> Command {
    Command::new(env!("CARGO_BIN_EXE_volt"))
}

fn root() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volt-cell-target-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dizini");
    dir
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{} okunmalı: {e}", path.display()))
}

/// `volt build --emit=sdc,xdc` hedef dizinin `b/` altına.
fn build(dir: &Path, source: &Path) -> Output {
    volt()
        .args(["build", "--emit=sdc,xdc", "--target-dir"])
        .arg(dir.join("b"))
        .arg(source)
        .env_remove("VOLT_LANG")
        .output()
        .expect("volt çalışmalı")
}

fn check(source: &Path) -> Output {
    volt()
        .arg("check")
        .arg(source)
        .env_remove("VOLT_LANG")
        .output()
        .expect("volt çalışmalı")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn write(dir: &Path, name: &str, src: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, src).expect("kaynak yazılmalı");
    path
}

/// Modül SV'sinde `<=` ile atanan sinyaller: register'lar (flop'lar).
fn sv_registers(sv: &str) -> BTreeSet<String> {
    sv.lines()
        .filter_map(|l| {
            let t = l.trim_start();
            let end = t
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(t.len());
            let (name, rest) = t.split_at(end);
            let rest = rest.trim_start();
            let rest = if rest.starts_with('[') {
                &rest[rest.rfind(']').map_or(0, |i| i + 1)..]
            } else {
                rest
            };
            (!name.is_empty() && rest.trim_start().starts_with("<=")).then(|| name.to_string())
        })
        .collect()
}

/// Satırdaki `[get_cells {...}]` gruplarının desenleri, sırasıyla.
fn cell_groups(line: &str) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(i) = rest.find("[get_cells {") {
        let after = &rest[i + "[get_cells {".len()..];
        let end = after.find('}').expect("kapanmamış get_cells");
        out.push(
            after[..end]
                .split_whitespace()
                .map(str::to_string)
                .collect(),
        );
        rest = &after[end..];
    }
    out
}

const PAIR_DESIGN_HEAD: &str = "domain A { clock = posedge, reset = none, frequency = 100.mhz, }\n";

// ═══ #511: struct register alanlarına açılır ══════════════════════

/// #511'in en küçük örneği (`tests/real_bugs/511`): üç nitelik de struct
/// register'ın alan hücrelerini adlandırır, SDC'de ve XDC'de aynı satırla
/// (ADR-0054 nitelik → komut eşlemesi, ADR-0154 alan başına desen).
#[test]
fn issue_511_struct_register_constraints_name_the_field_cells() {
    let dir = temp_dir("511");
    let out = build(
        &dir,
        &root().join("tests/real_bugs/511_struct_register_timing.volt"),
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let sv = read(&dir.join("b/rtl/T.sv"));
    let regs = sv_registers(&sv);
    for leaf in ["p_a", "p_b", "h_a", "h_b", "m_a", "m_b"] {
        assert!(
            regs.contains(leaf),
            "SV'de '{leaf}' register'ı yok: {regs:?}"
        );
    }
    for ext in ["sdc", "xdc"] {
        let text = read(&dir.join(format!("b/constraints/T.{ext}")));
        for line in [
            "set_max_delay 5.000 -from [get_cells {p_a_reg* p_b_reg*}] -to [get_cells {acc_reg*}]",
            "set_false_path -to [get_cells {h_a_reg* h_b_reg*}]",
            "set_multicycle_path 2 -setup -to [get_cells {m_a_reg* m_b_reg*}]",
            "set_multicycle_path 1 -hold -to [get_cells {m_a_reg* m_b_reg*}]",
        ] {
            assert!(text.contains(line), "{ext}: `{line}` yok:\n{text}");
        }
        for gone in ["{p_reg*}", "{h_reg*}", "{m_reg*}"] {
            assert!(
                !text.contains(gone),
                "{ext}: SV'de olmayan hücre `{gone}`:\n{text}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// İç içe struct ve dizi alanı: desen grubu, üretilen SV'de struct
/// register'ın yaprak register'larının TAMAMI ve yalnız onlardır (alan
/// adları SV'den okunur). Komşu `cfg_ab` ve `slower` hiçbir desene girmez.
#[test]
fn nested_struct_and_array_fields_are_the_leaf_registers_of_the_sv() {
    let dir = temp_dir("nested");
    let src = root().join("tests/ui/pass/173_struct_register_timing_targets.volt");
    let out = build(&dir, &src);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let regs = sv_registers(&read(&dir.join("b/rtl/StructTiming.sv")));
    let leaves = |base: &str| -> BTreeSet<String> {
        regs.iter()
            .filter(|r| r.starts_with(&format!("{base}_")) && *r != "cfg_ab")
            .cloned()
            .collect()
    };
    let rec = leaves("rec");
    assert_eq!(
        rec,
        ["rec_a", "rec_arr", "rec_i_x", "rec_i_y"]
            .map(String::from)
            .into(),
        "SV'nin yaprakları (ADR-0077 Karar 5)"
    );
    for ext in ["sdc", "xdc"] {
        let text = read(&dir.join(format!("b/constraints/StructTiming.{ext}")));
        let mut seen = 0;
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let groups = cell_groups(line);
            let bases = |g: &Vec<String>| -> BTreeSet<String> {
                g.iter()
                    .map(|p| p.strip_suffix("_reg*").expect("_reg* deseni").to_string())
                    .collect()
            };
            if line.starts_with("set_multicycle_path 2 -setup -from") {
                assert_eq!(bases(&groups[0]), leaves("cfg"), "{ext}: {line}");
                assert_eq!(bases(&groups[1]), rec, "{ext}: {line}");
                seen += 1;
            }
            if line.starts_with("set_false_path -to") {
                assert_eq!(bases(&groups[0]), leaves("hold"), "{ext}: {line}");
                seen += 1;
            }
            if line.starts_with("set_max_delay 6.000") {
                assert_eq!(bases(&groups[0]), leaves("cfg"), "{ext}: {line}");
                assert_eq!(
                    bases(&groups[1]),
                    ["acc".to_string()].into(),
                    "{ext}: {line}"
                );
                seen += 1;
            }
            for g in &groups {
                for p in g {
                    for neighbour in ["cfg_ab", "slower"] {
                        assert!(
                            !format!("{neighbour}_reg").starts_with(p.trim_end_matches('*')),
                            "{ext}: `{p}` komşu '{neighbour}'i seçiyor: {line}"
                        );
                    }
                }
            }
        }
        assert_eq!(seen, 3, "{ext}: üç nitelik satırı bekleniyor:\n{text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `sync()` köprüsü ve nitelik aynı tablodan aynı adları alır: struct
/// register `p`'nin `sync()` köprülerinin kaynak desenleri ile `p`'ye
/// yazılan `@false_path`'in desen grubu aynı kümedir.
#[test]
fn a_sync_bridge_and_an_attribute_name_the_same_field_cells() {
    let dir = temp_dir("same");
    let src = write(
        &dir,
        "same.volt",
        "domain A { clock = posedge, reset = none, frequency = 100.mhz, }\n\
         domain B { clock = posedge, reset = none, frequency = 50.mhz, }\n\
         struct Flags { a : bool, b : bool }\n\
         @false_path(from = p, to = q)\n\
         module S {\n    in  a_clk : clock @A\n    in  b_clk : clock @B\n    in  d : bool @A\n    \
         out q : bool @A\n    out y : Flags @B\n    \
         reg p : Flags = Flags { a: false, b: false }\n    \
         on a_clk {\n        p <= Flags { a: d, b: !d }\n    }\n    \
         q = p.a\n    y = sync(p, b_clk)\n}\n",
    );
    let out = build(&dir, &src);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    for ext in ["sdc", "xdc"] {
        let text = read(&dir.join(format!("b/constraints/S.{ext}")));
        let mut bridge_sources = BTreeSet::new();
        let mut attribute = BTreeSet::new();
        for line in text.lines() {
            let groups = cell_groups(line);
            if line.contains("sync_p_") && line.contains(" -from ") {
                bridge_sources.extend(groups[0].iter().cloned());
            }
            if line.starts_with("set_false_path -from") && line.contains("[get_ports q]") {
                attribute.extend(groups[0].iter().cloned());
            }
        }
        assert_eq!(
            attribute,
            ["p_a_reg*", "p_b_reg*"].map(String::from).into(),
            "{ext}:\n{text}"
        );
        assert_eq!(bridge_sources, attribute, "{ext}:\n{text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

// ═══ #219: başka bir flop'u seçen desen E0017 ═══════════════════════

/// `tests/ui/fail/387`: `cfg`'nin deseni `cfg_reg*`, `cfg_reg_x`'in
/// hücrelerini de seçer. Tanı iki adı, deseni, nedeni ve yeniden
/// adlandırmayı söyler; `volt build` kısıt dosyası yazmaz.
#[test]
fn ui_fail_387_a_pattern_that_selects_another_register_is_e0017() {
    let src = root().join("tests/ui/fail/387_constraint_pattern_catches_register.volt");
    let out = check(&src);
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert_eq!(err.matches("error[E0017]").count(), 1, "{err}");
    for part in [
        "constraint pattern 'cfg_reg*' of 'cfg' also selects the cells of register 'cfg_reg_x'",
        "this constraint is written as get_cells {cfg_reg*}",
        "synthesized as cfg_reg_x_reg*",
        "= reason: synthesis names the flip-flops of a register",
        "= help: rename 'cfg_reg_x' so that its cells no longer start with 'cfg_reg', for example to 'cfg_r_x'",
        "explain E0017",
    ] {
        assert!(err.contains(part), "`{part}` yok:\n{err}");
    }
    let dir = temp_dir("387");
    let built = build(&dir, &src);
    assert_eq!(built.status.code(), Some(1), "{}", stderr(&built));
    assert!(!dir.join("b/constraints").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// `tests/ui/fail/388`: senkronizörün ilk aşama deseni
/// `sync_x_stage0_reg*` kullanıcının `sync_x_stage0_regq` register'ını da
/// seçer (b05 ölçümü: ASYNC_REG ve false path ona da uygulanıyordu).
#[test]
fn ui_fail_388_a_synchronizer_pattern_that_selects_a_register_is_e0017() {
    let out = check(&root().join("tests/ui/fail/388_sync_stage_pattern_catches_register.volt"));
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert_eq!(err.matches("error[E0017]").count(), 1, "{err}");
    for part in [
        "constraint pattern 'sync_x_stage0_reg*' of the synchronizer of 'x' also selects the cells of register 'sync_x_stage0_regq'",
        "this synchronizer is constrained as get_cells {sync_x_stage0_reg*}",
        "for example to 'sync_x_stage0_rq'",
    ] {
        assert!(err.contains(part), "`{part}` yok:\n{err}");
    }
}

/// Hedefin adını `_reg` olmadan uzatan komşu (`slower`, struct alanı
/// `p_a`'nın yanında `p_ab`) hiçbir desene girmez: tanı yok.
#[test]
fn a_name_that_extends_a_target_without_reg_is_not_e0017() {
    let dir = temp_dir("slower");
    let src = write(
        &dir,
        "slower.volt",
        &format!(
            "{PAIR_DESIGN_HEAD}struct Pair {{ a : u8, b : u8 }}\n\
             module T {{\n    in clk : clock @A\n    in d : u8 @A\n    out q : u8 @A\n    \
             @multicycle(2)\n    reg slow : u8 = 0\n    reg slower : u8 = 0\n    \
             @false_path\n    reg p : Pair = Pair {{ a: 0, b: 0 }}\n    reg p_ab : u8 = 0\n    \
             on clk {{\n        slow <= d\n        slower <= slow\n        \
             p <= Pair {{ a: d, b: d }}\n        p_ab <= p.a ^ p.b\n    }}\n    \
             q = slower ^ p_ab\n}}\n"
        ),
    );
    let out = check(&src);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(!stderr(&out).contains("[E0017]"), "{}", stderr(&out));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Help'teki yeniden adlandırma uygulanır (adın her geçtiği yer): o tanı
/// gider, yeni bir hata ya da uyarı çıkmaz (ADR-0099, ADR-0125 §4). Birden
/// çok çakışma varsa her öneri birini kaldırır; sonunda tasarım temizdir
/// ve kısıt dosyaları yazılır.
#[test]
fn applying_the_suggested_rename_clears_the_diagnostic() {
    let dir = temp_dir("rename");
    let sources = [
        ("219.volt", read(&root().join("tests/real_bugs/219_constraint_prefix_capture.volt"))),
        ("387.volt", read(&root().join("tests/ui/fail/387_constraint_pattern_catches_register.volt"))),
        ("388.volt", read(&root().join("tests/ui/fail/388_sync_stage_pattern_catches_register.volt"))),
        // #527 (ADR-0189): primitifin `-to`/ASYNC_REG deseni, örnek adı ve
        // reset zincirinin ASYNC_REG deseni.
        ("5271.volt", read(&root().join("tests/ui/fail/5271_builtin_crossing_pattern_catches_register.volt"))),
        ("5272.volt", read(&root().join("tests/ui/fail/5272_constraint_pattern_catches_instance.volt"))),
        ("5273.volt", read(&root().join("tests/ui/fail/5273_reset_chain_pattern_catches_register.volt"))),
        ("527.volt", read(&root().join("tests/real_bugs/527_primitive_pattern_and_instance_name.volt"))),
        // Üç çakışma (b02 ölçümü): iki uç da başka register'ı seçer,
        // `@false_path`'in deseni de.
        (
            "three.volt",
            format!(
                "{PAIR_DESIGN_HEAD}@timing(max_delay(cfg, acc) <= 5.ns)\n\
                 module T {{\n    in clk : clock @A\n    in d : u8 @A\n    out q : u8 @A\n    \
                 reg cfg : u8 = 0\n    reg cfg_reg_x : u8 = 0\n    reg acc : u8 = 0\n    \
                 reg acc_regs : u8 = 0\n    @false_path\n    reg st : u8 = 0\n    reg st_reg2 : u8 = 0\n    \
                 on clk {{\n        cfg <= d\n        cfg_reg_x <= d\n        acc <= cfg\n        \
                 acc_regs <= cfg_reg_x\n        st <= d\n        st_reg2 <= st\n    }}\n    \
                 q = acc ^ acc_regs ^ st_reg2\n}}\n"
            ),
        ),
        // Struct alanının deseni (b03 ölçümü): `p_a_reg*` kullanıcının
        // `p_a_reg`'ini seçer.
        (
            "leaf.volt",
            format!(
                "{PAIR_DESIGN_HEAD}struct Pair {{ a : u8, b : u8 }}\n\
                 module T {{\n    in clk : clock @A\n    in d : u8 @A\n    out q : u8 @A\n    \
                 @multicycle(2)\n    reg p : Pair = Pair {{ a: 0, b: 0 }}\n    reg p_a_reg : u8 = 0\n    \
                 on clk {{\n        p <= Pair {{ a: d, b: d }}\n        p_a_reg <= p.a\n    }}\n    \
                 q = p_a_reg ^ p.b\n}}\n"
            ),
        ),
    ];
    for (name, text) in sources {
        let mut text = text;
        let mut path = write(&dir, name, &text);
        let mut before = stderr(&check(&path)).matches("error[E0017]").count();
        assert!(before > 0, "{name}: E0017 bekleniyor");
        let mut steps = 0;
        while before > 0 {
            let err = stderr(&check(&path));
            let (old, new) = suggested_rename(&err)
                .unwrap_or_else(|| panic!("{name}: help'te önerilen ad yok:\n{err}"));
            text = rename_word(&text, &old, &new);
            path = write(&dir, name, &text);
            let out = check(&path);
            let after_err = stderr(&out);
            let after = after_err.matches("error[E0017]").count();
            assert_eq!(
                after,
                before - 1,
                "{name}: '{old}' → '{new}' bir tanıyı kaldırmalı:\n{after_err}"
            );
            before = after;
            steps += 1;
            assert!(steps <= 3, "{name}: öneriler bitmiyor");
        }
        let out = check(&path);
        let err = stderr(&out);
        assert_eq!(out.status.code(), Some(0), "{name}: {err}");
        assert!(
            !err.contains("error[") && !err.contains("warning["),
            "{name}: yeni tanı:\n{err}"
        );
        let built = build(&dir, &path);
        assert_eq!(built.status.code(), Some(0), "{name}: {}", stderr(&built));
        assert!(dir.join("b/constraints").exists(), "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `help: rename 'eski' ... for example to 'yeni'` → (eski, yeni).
fn suggested_rename(err: &str) -> Option<(String, String)> {
    let help = err.lines().find(|l| l.contains("= help: rename '"))?;
    let quoted = |after: &str| -> Option<String> {
        let rest = &help[help.find(after)? + after.len()..];
        Some(rest[..rest.find('\'')?].to_string())
    };
    Some((quoted("rename '")?, quoted("for example to '")?))
}

/// `old` tanımlayıcısının her bütün-kelime geçişini `new` yapar.
fn rename_word(text: &str, old: &str, new: &str) -> String {
    let is_ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find(old) {
        let before = rest[..i].chars().next_back();
        let after = rest[i + old.len()..].chars().next();
        out.push_str(&rest[..i]);
        if before.is_some_and(is_ident) || after.is_some_and(is_ident) {
            out.push_str(old);
        } else {
            out.push_str(new);
        }
        rest = &rest[i + old.len()..];
    }
    out.push_str(rest);
    out
}

// ═══ Tablonun yerleşik primitif kuralı ════════════════════════════

/// Tablo yerleşik primitif örneğinin flop'larını örnek adıyla bilir:
/// örnek `i`'nin her flop'u `i_<ad>`'dır ve `<ad>` "reg" içermez; böylece
/// `c_reg*` deseni bir primitif flop'unu ancak örnek adı `c_reg` ile
/// başlıyorsa seçer (ADR-0154). Durumsuz PriorityArbiter flop üretmez. Bu
/// test üretilen SV'den bu varsayımı denetler.
#[test]
fn every_builtin_flop_carries_its_instance_prefix_and_no_reg() {
    let dir = temp_dir("prims");
    let src = write(
        &dir,
        "prims.volt",
        "domain F { clock = posedge, frequency = 100.mhz }\n\
         domain S { clock = posedge, frequency = 50.mhz }\n\
         module Prims {\n    in clk : clock @F\n    in s_clk : clock @S\n    in din : u8 @F\n    \
         in push : bool @F\n    in pop : bool @F\n    in addr : bits<6> @F\n    in s_pop : bool @S\n    \
         in s_addr : bits<6> @S\n    \
         out o1 : bool @F\n    out o2 : bits<8> @F\n    out o3 : bits<8> @F\n    out o4 : bool @F\n    \
         out o5 : u8 @F\n    out o6 : bits<4> @F\n    out o7 : bits<4> @F\n    out o8 : u8 @F\n    \
         out o9 : u8 @S\n    out o10 : u8 @S\n    out o11 : bool @S\n    out o12 : u8 @S\n    \
         let fifo = SyncFifo<u8, 16> { clk: clk, wr_data: din, wr_en: push, rd_en: pop }\n    \
         o1 = fifo.empty\n    \
         let cnt = Counter<8> { clk: clk, enable: push, clear: pop }\n    o2 = cnt.count\n    \
         let sr = ShiftRegister<bool, 8> { clk: clk, data_in: push, shift_en: pop }\n    o3 = sr.taps\n    \
         let ed = EdgeDetect { clk: clk, signal: push }\n    o4 = ed.rising\n    \
         let dp = DualPortRam<u8, 64> { clk: clk, a_addr: addr, a_wr_data: din, a_wr_en: push, \
         b_addr: addr, b_wr_data: din, b_wr_en: pop }\n    o5 = dp.a_rd_data\n    \
         let rr = RoundRobinArbiter<4> { clk: clk, req: 0b1010 as bits<4> }\n    o6 = rr.grant\n    \
         let pa = PriorityArbiter<4> { clk: clk, req: 0b0110 as bits<4> }\n    o7 = pa.grant\n    \
         let ram = Ram<u8, 64> { clk: clk, addr: addr, wr_data: din, wr_en: push }\n    o8 = ram.rd_data\n    \
         let af = AsyncFifo<u8, 16> { wr_clk: clk, wr_data: din, wr_en: push, rd_clk: s_clk, rd_en: s_pop }\n    \
         o9 = af.rd_data\n    \
         let hs = HandshakeSync<u8> { src_clk: clk, data_in: din, send: push, dst_clk: s_clk }\n    \
         o10 = hs.data_out\n    \
         let ps = PulseSync { src_clk: clk, pulse_in: push, dst_clk: s_clk }\n    o11 = ps.pulse_out\n    \
         let ar = AsyncDualPortRam<u8, 64> { wr_clk: clk, wr_addr: addr, wr_data: din, wr_en: push, \
         rd_clk: s_clk, rd_addr: s_addr }\n    o12 = ar.rd_data\n}\n",
    );
    let out = build(&dir, &src);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let regs = sv_registers(&read(&dir.join("b/rtl/Prims.sv")));
    let insts = [
        "fifo", "cnt", "sr", "ed", "dp", "rr", "pa", "ram", "af", "hs", "ps", "ar",
    ];
    let mut owned: BTreeSet<&str> = BTreeSet::new();
    for r in &regs {
        let owners: Vec<&str> = insts
            .iter()
            .copied()
            .filter(|i| r.starts_with(&format!("{i}_")))
            .collect();
        assert_eq!(
            owners.len(),
            1,
            "'{r}' tek bir örneğin önekini taşımalı: {owners:?}"
        );
        let inner = &r[owners[0].len() + 1..];
        assert!(
            !inner.contains("reg"),
            "'{r}': primitif iç adı 'reg' içeriyor"
        );
        owned.insert(owners[0]);
    }
    let without: Vec<&str> = insts
        .iter()
        .copied()
        .filter(|i| !owned.contains(i))
        .collect();
    assert_eq!(
        without,
        ["pa"],
        "flop'u olmayan örnekler; SV register'ları: {regs:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ═══ #527: primitif ve reset zinciri desenleri, örnek adları (ADR-0189) ═══

/// `check`'in stderr'i `parts`'ın her birini içerir; tek E0017, çıkış 1.
fn one_e0017_with(path: &Path, parts: &[&str]) {
    let out = check(path);
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert_eq!(err.matches("error[E0017]").count(), 1, "{err}");
    for part in parts {
        assert!(err.contains(part), "`{part}` yok:\n{err}");
    }
}

/// `tests/ui/fail/5271`: AsyncFifo'nun yazma işaretçisi geçişinin `-to`
/// deseni `fifo_wgray_s0_reg*` (ve ASYNC_REG'i) `fifo_wgray_s0_regq`'yu da
/// seçer (#527 ölçümü); `volt build` kısıt dosyası yazmaz.
#[test]
fn ui_fail_5271_a_builtin_crossing_pattern_that_selects_a_register_is_e0017() {
    let src = root().join("tests/ui/fail/5271_builtin_crossing_pattern_catches_register.volt");
    one_e0017_with(
        &src,
        &[
            "constraint pattern 'fifo_wgray_s0_reg*' of AsyncFifo instance 'fifo' also selects the cells of register 'fifo_wgray_s0_regq'",
            "this instance is constrained as get_cells {fifo_wgray_s0_reg*}",
            "synthesized as fifo_wgray_s0_regq_reg*",
            "= reason: synthesis names the flip-flops of a register",
            "= help: rename 'fifo_wgray_s0_regq' so that its cells no longer start with 'fifo_wgray_s0_reg', for example to 'fifo_wgray_s0_rq'",
            "explain E0017",
        ],
    );
    let dir = temp_dir("5271");
    let built = build(&dir, &src);
    assert_eq!(built.status.code(), Some(1), "{}", stderr(&built));
    assert!(!dir.join("b/constraints").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// `tests/ui/fail/5272`: `@multicycle(2) reg slow`'un deseni `slow_reg*`,
/// `slow_reg_u` örneğinin hücresini de seçer.
#[test]
fn ui_fail_5272_a_pattern_that_selects_an_instance_is_e0017() {
    one_e0017_with(
        &root().join("tests/ui/fail/5272_constraint_pattern_catches_instance.volt"),
        &[
            "constraint pattern 'slow_reg*' of 'slow' also selects the cells of Sub instance 'slow_reg_u'",
            "synthesized as the cell slow_reg_u",
            "for example to 'slow_r_u'",
        ],
    );
}

/// `tests/ui/fail/5273`: reset senkronizörünün ASYNC_REG deseni
/// `rst_sync_clk_stage1_reg*` kullanıcının `rst_sync_clk_stage1_regx`'ini
/// de seçer.
#[test]
fn ui_fail_5273_a_reset_chain_pattern_that_selects_a_register_is_e0017() {
    one_e0017_with(
        &root().join("tests/ui/fail/5273_reset_chain_pattern_catches_register.volt"),
        &[
            "constraint pattern 'rst_sync_clk_stage1_reg*' of the reset synchronizer of clock 'clk' also selects the cells of register 'rst_sync_clk_stage1_regx'",
            "the reset synchronizer of this clock is constrained as get_cells {rst_sync_clk_stage1_reg*}",
            "for example to 'rst_sync_clk_stage1_rx'",
        ],
    );
}

/// Primitifin `-from` deseni (`fifo_wgray_reg*`) tek başına seçtiği
/// register için tanı vermez: `fifo_wgray_s0` yalnız `fifo_wgray`'den
/// beslenir (#527 ölçümü, ADR-0189); kısıt dosyaları yazılır.
#[test]
fn a_register_selected_only_by_a_builtin_source_pattern_is_accepted() {
    let dir = temp_dir("527src");
    let text =
        read(&root().join("tests/ui/fail/5271_builtin_crossing_pattern_catches_register.volt"))
            .replace("fifo_wgray_s0_regq", "fifo_late");
    let src = write(&dir, "src.volt", &text);
    let out = build(&dir, &src);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let sdc = read(&dir.join("b/constraints/T.sdc"));
    assert!(sdc.contains("-from [get_cells {fifo_wgray_reg*}]"), "{sdc}");
    let _ = std::fs::remove_dir_all(&dir);
}

// ═══ #229: struct tipli port uçları ve çift bağlama (ADR-0190) ═════════

/// Üretilen SV modülünün port adları (`input`/`output` satırlarından).
fn sv_ports(sv: &str) -> BTreeSet<String> {
    sv.lines()
        .map(str::trim_start)
        .filter(|l| l.starts_with("input ") || l.starts_with("output "))
        .filter_map(|l| {
            l.trim_end_matches(',')
                .split_whitespace()
                .last()
                .map(str::to_string)
        })
        .collect()
}

/// `get_ports {...}` ve `get_ports x` içindeki adlar.
fn sdc_port_names(sdc: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = sdc;
    while let Some(i) = rest.find("[get_ports ") {
        rest = &rest[i + "[get_ports ".len()..];
        let end = rest.find(']').expect("kapanan köşeli ayraç");
        let inner = rest[..end].trim_matches(|c| c == '{' || c == '}');
        out.extend(inner.split_whitespace().map(str::to_string));
        rest = &rest[end..];
    }
    out
}

/// `tests/ui/pass/2291`: struct tipli portun her alanı kendi SV portudur
/// (ADR-0077 Karar 5); `@false_path`, `@multicycle` ve onu adlandıran
/// `@timing(max_delay)` her alan portunu yazar (ADR-0190 bu biçimi
/// tanımlar). Yazılan her port adı üretilen SV'nin portudur.
#[test]
fn struct_port_endpoints_name_every_field_port_in_sdc_and_xdc() {
    let dir = temp_dir("structport");
    let out = build(
        &dir,
        &root().join("tests/ui/pass/2291_struct_port_timing_targets.volt"),
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let sv = read(&dir.join("b/rtl/T.sv"));
    let ports = sv_ports(&sv);
    for dialect in ["sdc", "xdc"] {
        let text = read(&dir.join(format!("b/constraints/T.{dialect}")));
        for line in [
            "set_false_path -from [get_ports {cfg_a cfg_b}]",
            "set_max_delay 5.000 -from [get_ports {lim_a lim_b}] -to [get_cells {acc_reg*}]",
            "set_multicycle_path 2 -setup -to [get_ports {o_a o_b}]",
            "set_multicycle_path 1 -hold -to [get_ports {o_a o_b}]",
        ] {
            assert!(text.contains(line), "{dialect}: `{line}` yok:\n{text}");
        }
        for name in sdc_port_names(&text) {
            assert!(
                ports.contains(&name),
                "{dialect}: '{name}' SV'de port değil: {ports:?}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Alt modülün struct portu: üst modülün dosyası alan pinlerinden geçen
/// yolu yazar (`-through`, ADR-0079 §1.3), her alan pini bir ad.
#[test]
fn a_struct_port_of_a_child_is_every_field_pin_in_the_parent() {
    let dir = temp_dir("structpin");
    let src = write(
        &dir,
        "pins.volt",
        &format!(
            "{PAIR_DESIGN_HEAD}struct Cfg {{ a : u8, b : u8 }}\n\
             module Sub {{\n    in clk : clock @A\n    @false_path\n    in cfg : Cfg @A\n    out q : u8 @A\n    \
             reg r : u8 = 0\n    on clk {{ r <= cfg.a ^ cfg.b }}\n    q = r\n}}\n\
             module Top {{\n    in clk : clock @A\n    in c : Cfg @A\n    out q : u8 @A\n    \
             let u = Sub {{ clk: clk, cfg: c }}\n    q = u.q\n}}\n"
        ),
    );
    let out = build(&dir, &src);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let sdc = read(&dir.join("b/constraints/Top.sdc"));
    assert!(
        sdc.contains("set_false_path -through [get_pins {u/cfg_a u/cfg_b}]"),
        "{sdc}"
    );
    let child = read(&dir.join("b/constraints/Sub.sdc"));
    assert!(
        child.contains("set_false_path -from [get_ports {cfg_a cfg_b}]"),
        "{child}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `tests/ui/fail/2292`: `struct port` bundle'ı tek bir port değildir;
/// nitelik E0017 alır (0.1.22 hiçbir satır yazmıyordu).
#[test]
fn ui_fail_2292_a_timing_attribute_on_a_bundle_port_is_e0017() {
    one_e0017_with(
        &root().join("tests/ui/fail/2292_false_path_on_bundle_port.volt"),
        &[
            "'lk' is a bundle port ('struct port Link')",
            "explain E0017",
        ],
    );
}

/// `tests/ui/fail/2291`: aynı porta ikinci bağlama E1003; ilk bağlama ikinci
/// etiket, yardım birini bırakmayı söyler.
#[test]
fn ui_fail_2291_a_port_bound_twice_is_e1003() {
    let out = check(&root().join("tests/ui/fail/2291_port_bound_twice.volt"));
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert_eq!(err.matches("error[E1003]").count(), 1, "{err}");
    for part in [
        "port 'x' is bound twice in instance 'c' of 'Child'",
        "second binding of 'x'",
        "'x' first bound here",
        "= help: a port takes one value: keep one of the two 'x' bindings and remove the other",
        "explain E1003",
    ] {
        assert!(err.contains(part), "`{part}` yok:\n{err}");
    }
}
