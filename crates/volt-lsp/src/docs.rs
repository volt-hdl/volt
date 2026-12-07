//! Öğreten editör içerikleri (Volt-UX-Anayasası §"LSP: Öğreten Editör"):
//! anahtar kelime hover metinleri ve stdlib modül referansı
//! (docs/stdlib.md ile eşzamanlı tutulur).

use volt_diagnostics::explain::topics::stdlib_summary;
use volt_diagnostics::Lang;
use volt_syntax::TokenKind;

/// Anahtar kelime / operatör hover metni. Kullanıcıya kavramı öğretir,
/// gramer tekrarı yapmaz.
pub fn keyword_doc(kind: TokenKind) -> Option<&'static str> {
    Some(match kind {
        TokenKind::KwClock => "**clock** — Clock signal. Domain is inferred automatically.",
        TokenKind::KwReg => "**reg** — Register. Updated on clock edge.",
        TokenKind::KwWire => "**wire** — Named combinational signal; must be driven exactly once.",
        TokenKind::KwLet => "**let** — Local binding for an expression or a module instance.",
        TokenKind::KwOn => {
            "**on** — Sequential block. Statements run on the clock edge; use `<=` inside."
        }
        TokenKind::KwComb => "**comb** — Combinational block. Use `=` inside; no clock involved.",
        TokenKind::KwDomain => {
            "**domain** — Declares a clock domain. Signals from different domains \
             cannot mix without an explicit synchronizer (`sync()`, `AsyncFifo`, ...)."
        }
        TokenKind::KwModule => "**module** — Hardware module with ports and a body.",
        TokenKind::KwIn => "**in** — Input port.",
        TokenKind::KwOut => "**out** — Output port; must be driven.",
        TokenKind::KwInout => "**inout** — Bidirectional port.",
        TokenKind::KwReset => "**reset** — Reset signal; polarity and sync come from the domain.",
        TokenKind::KwIf => "**if** — Conditional; both branches must drive the same signals.",
        TokenKind::KwMatch => "**match** — Exhaustive pattern matching.",
        TokenKind::KwFor => "**for** — Compile-time generate loop.",
        TokenKind::KwConst => "**const** — Compile-time constant.",
        TokenKind::KwBits => "**bits<N>** — Raw bit vector; no arithmetic, only bitwise ops.",
        TokenKind::Le => {
            "**<=** — Non-blocking assignment (clocked). Inside `on` blocks the value \
             updates on the next clock edge. In expressions: less-or-equal."
        }
        TokenKind::Eq => "**=** — Continuous assignment (combinational).",
        TokenKind::At => "**@** — Clock domain annotation, e.g. `@Fast`.",
        _ => return None,
    })
}

/// Stdlib modülü referans girdisi (docs/stdlib.md ile aynı imzalar).
pub struct StdlibDoc {
    pub name: &'static str,
    pub signature: &'static str,
    /// Tanımdan sonra gelen ayrıntı: ölçülmüş davranış, sabit generic
    /// aralığı ve docs/stdlib.md bağlantısı.
    pub detail: &'static str,
}

impl StdlibDoc {
    /// Hover ve tamamlama metni. İlk cümle `volt explain stdlib`'in bu
    /// primitif için yazdığı satırdır (tek kaynak, #613); ayrıntı ardından
    /// gelir.
    pub fn doc(&self) -> String {
        let summary = stdlib_summary(self.name, Lang::En).unwrap_or(self.name);
        let mut chars = summary.chars();
        let head: String = chars
            .next()
            .into_iter()
            .flat_map(char::to_uppercase)
            .collect();
        format!("{head}{}. {}", chars.as_str(), self.detail)
    }
}

/// 12 yerleşik primitif — ADR-0027/ADR-0029/ADR-0049, docs/stdlib.md.
pub const STDLIB: &[StdlibDoc] = &[
    StdlibDoc {
        name: "SyncFifo",
        signature: "SyncFifo<T, DEPTH>",
        detail: "Single clock, occupancy counter; a write when full and a read \
                 when empty are ignored. DEPTH: power of two, 2..=65536. \
                 See docs/stdlib.md#syncfifo.",
    },
    StdlibDoc {
        name: "Ram",
        signature: "Ram<T, DEPTH>",
        detail: "Read before write, one-cycle read latency; a write while reset \
                 is asserted is dropped. DEPTH: power of two, 2..=65536. \
                 See docs/stdlib.md#ram.",
    },
    StdlibDoc {
        name: "DualPortRam",
        signature: "DualPortRam<T, DEPTH>",
        detail: "Both ports read before write; when both write the same address \
                 in one cycle, port B's data is kept (W3006). A write while reset \
                 is asserted is dropped. Not mapped to block RAM on iCE40. \
                 DEPTH: power of two, 2..=65536. See docs/stdlib.md#dualportram.",
    },
    StdlibDoc {
        name: "Counter",
        signature: "Counter<WIDTH>",
        detail: "A clear wins over enable and never raises overflow; overflow is \
                 high for one cycle when the count wraps from all ones to zero. \
                 WIDTH: 1..=64. See docs/stdlib.md#counter.",
    },
    StdlibDoc {
        name: "ShiftRegister",
        signature: "ShiftRegister<T, LEN>",
        detail: "data_out is the oldest stage; taps holds all LEN stages, the \
                 oldest in the top slice. LEN: 2..=64. \
                 See docs/stdlib.md#shiftregister.",
    },
    StdlibDoc {
        name: "RoundRobinArbiter",
        signature: "RoundRobinArbiter<N>",
        detail: "Combinational grant; the priority rotates after each served \
                 request. N: 2..=64. See docs/stdlib.md#roundrobinarbiter.",
    },
    StdlibDoc {
        name: "PriorityArbiter",
        signature: "PriorityArbiter<N>",
        detail: "Combinational, holds no state; req[0] has the highest priority. \
                 N: 2..=64. See docs/stdlib.md#priorityarbiter.",
    },
    StdlibDoc {
        name: "EdgeDetect",
        signature: "EdgeDetect",
        detail: "One-cycle pulses from a history register that resets to 0: a \
                 signal held high through reset gives one rising pulse after \
                 reset. See docs/stdlib.md#edgedetect.",
    },
    StdlibDoc {
        name: "AsyncFifo",
        signature: "AsyncFifo<T, DEPTH>",
        detail: "The safe way to move a stream of multi-bit data between \
                 domains. DEPTH: power of two, 2..=65536. \
                 See docs/stdlib.md#asyncfifo-cdc.",
    },
    StdlibDoc {
        name: "HandshakeSync",
        signature: "HandshakeSync<T>",
        detail: "A send while busy is dropped; valid is high for one destination \
                 cycle and data_out holds until the next transfer. \
                 See docs/stdlib.md#handshakesync-cdc.",
    },
    StdlibDoc {
        name: "PulseSync",
        signature: "PulseSync",
        detail: "Every source cycle with pulse_in high counts as a pulse; keep at \
                 least 3 destination clock cycles between pulses (W3005). \
                 See docs/stdlib.md#pulsesync-cdc.",
    },
    StdlibDoc {
        name: "AsyncDualPortRam",
        signature: "AsyncDualPortRam<T, DEPTH>",
        detail: "The array itself is the crossing (no synchronizers, \
                 BRAM-friendly); the write port has no reset. A read of an \
                 address being written from the other clock is undefined \
                 (W3006). See docs/stdlib.md#asyncdualportram-cdc.",
    },
];

pub fn stdlib_doc(name: &str) -> Option<&'static StdlibDoc> {
    STDLIB.iter().find(|d| d.name == name)
}
