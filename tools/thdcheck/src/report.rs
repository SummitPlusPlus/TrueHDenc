//! Rule catalogue, findings and the report they add up to.

use std::collections::BTreeMap;
use std::fmt::Write as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Worth knowing, never affects the verdict.
    Info,
    /// The stream departs from what Dolby's encoder writes, or breaks a rule known
    /// only from decoder research. Hardware may or may not accept it.
    Warning,
    /// The stream breaks Dolby's published rules, cannot be decoded as written, or
    /// does something proven to mute real hardware.
    Error,
}

impl Severity {
    pub fn name(self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Error => "error",
        }
    }
}

/// Where a rule comes from. This is what a finding's weight rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// Dolby, "TrueHD (MLP) high-level bitstream description", 2018.
    Dolby2018,
    /// Dolby, "TrueHD (MLP) bitstreams within the ISO base media file format", 2019.
    Dolby2019,
    /// Syntax and limits every open decoder enforces (FFmpeg mlpdec, truehdd).
    Decoder,
    /// Rules found only in truehdd's verifier.
    Truehdd,
    /// Measured on the Sonos Arc Ultra (docs/research/arc-test-2.md).
    Hardware,
    /// What Dolby's own encoder does, measured on the reference streams.
    DeeProfile,
}

impl Basis {
    pub fn name(self) -> &'static str {
        match self {
            Basis::Dolby2018 => "Dolby 2018",
            Basis::Dolby2019 => "Dolby 2019",
            Basis::Decoder => "decoders",
            Basis::Truehdd => "truehdd",
            Basis::Hardware => "Arc Ultra",
            Basis::DeeProfile => "DEE profile",
        }
    }
}

pub struct Rule {
    pub id: &'static str,
    pub severity: Severity,
    pub basis: Basis,
    /// Section, table or file the rule can be checked against.
    pub reference: &'static str,
    pub title: &'static str,
}

macro_rules! rules {
    ($( $name:ident = ($id:literal, $sev:ident, $basis:ident, $refr:literal, $title:literal); )*) => {
        $( pub const $name: &Rule = &Rule {
            id: $id, severity: Severity::$sev, basis: Basis::$basis, reference: $refr, title: $title,
        }; )*
        pub const ALL_RULES: &[&Rule] = &[ $( $name ),* ];
    };
}

rules! {
    // ---- access unit framing
    AU_LENGTH = ("au.length", Error, Dolby2018, "§4.1.2",
        "access_unit_length must describe a complete access unit");
    AU_NIBBLE = ("au.check-nibble", Error, Dolby2018, "§4.1.1",
        "the nibbles of the MLP sync and substream directory must XOR to 0xF");
    AU_FIRST_MAJOR = ("au.first-major-sync", Error, Dolby2018, "§5.1",
        "the stream must start with a major sync");
    AU_FALSE_SYNC = ("au.false-sync", Warning, Dolby2018, "§4.5.2",
        "a minor sync must not start its directory with 0xF872");
    // ---- major sync
    SYNC_INTERVAL = ("sync.interval", Error, Dolby2018, "§2.5, §5.1",
        "major syncs must be 8 to 128 access units apart (the first two units may both carry one)");
    SYNC_SIGNATURE = ("sync.signature", Error, Dolby2018, "§4.2.3",
        "signature must be 0xB752");
    SYNC_CRC = ("sync.crc", Error, Dolby2018, "§4.2.10",
        "major_sync_info_CRC must match");
    SYNC_SAMPLE_RATE = ("sync.sample-rate", Error, Dolby2018, "Table 3",
        "audio_sampling_frequency must be a defined code");
    SYNC_RESERVED = ("sync.reserved-bits", Warning, Dolby2018, "§3.3, Table 12",
        "reserved bits of the major sync should be zero");
    SYNC_MULTICHANNEL_TYPE = ("sync.multichannel-type", Warning, Dolby2019, "§3.1",
        "6ch/8ch_multichannel_type must be 0");
    SYNC_CONSTANT = ("sync.constant-fields", Error, Dolby2019, "§2.6",
        "sample rate, channel modifiers and assignments, substream count and substream_info must not change");
    SYNC_FLAGS = ("sync.flags", Warning, Dolby2018, "Table 12",
        "flags bit 11 is only allowed with more than six channels in the 8-channel presentation");
    SYNC_PEAK_LIMIT = ("sync.peak-rate-limit", Error, Dolby2018, "§2.7",
        "peak_data_rate must not declare more than 18 Mbit/s");
    SYNC_ASSIGNMENT = ("sync.channel-assignment", Error, Dolby2018, "Tables 7, 10, 11",
        "channel assignments must not allocate more than six / eight channels or use reserved bits");
    SYNC_EXTRA_MEANING = ("sync.extra-channel-meaning", Error, Dolby2018, "§4.2.9",
        "a 16-channel presentation needs 16ch_channel_meaning in the major sync");
    SYNC_VARIES = ("sync.metadata-varies", Info, Dolby2018, "§4.3",
        "channel_meaning values change during the stream");
    // ---- presentation layout
    LAYOUT_ILLEGAL = ("layout.substream-info-illegal", Error, Dolby2018, "Tables 14, 15",
        "substream_info must not use an illegal 6ch or 8ch code");
    LAYOUT_RESERVED = ("layout.substream-info-reserved", Warning, Dolby2018, "§4.2.9",
        "bits 1-0 of substream_info are reserved and should be zero");
    LAYOUT_COPY = ("layout.copy-mismatch", Warning, Dolby2018, "Table 15",
        "an 8ch presentation declared as a copy of the 6ch one must name the substreams the 6ch one uses");
    LAYOUT_COUNT = ("layout.substream-count", Error, Hardware, "arc-test-2.md (clip D1); truehdd sync.rs",
        "the substreams present must be exactly the ones substream_info puts in a presentation");
    LAYOUT_EXTENDED = ("layout.extended-info", Error, Dolby2018, "Tables 13, 16",
        "extended_substream_info and substream_info must be a permitted pair");
    LAYOUT_CHANNELS = ("layout.presentation-channels", Error, Dolby2018, "§4.2.9, Tables 7, 10",
        "a presentation must not decode to more channels than its decoder class (2, 6, 8, 16)");
    LAYOUT_ASSIGNMENT = ("layout.assignment-mismatch", Error, Dolby2018, "§4.2.2",
        "format_info's channel assignment must match the channels the presentation decodes to");
    LAYOUT_COPY_ASSIGNMENT = ("layout.copy-assignment", Error, Dolby2018, "§4.2.2, Table 15",
        "a presentation declared as a copy must not claim a different channel assignment than its source");
    LAYOUT_RANGES = ("layout.channel-ranges", Error, Decoder, "FFmpeg mlpdec.c, truehdd verify (disc rules)",
        "the substreams of a presentation must carry channel ranges that join without gaps or overlaps from channel 0");
    // ---- restart header
    RESTART_PRESENCE = ("restart.presence", Error, Dolby2018, "§2.5, §4.5.2",
        "every substream starts with a restart header in a major sync unit, and only there");
    RESTART_SYNC = ("restart.sync-word", Error, Dolby2018, "Table 20",
        "restart_sync_word must be the one permitted for the substream");
    RESTART_SYNC_SS1 = ("restart.sync-word-substream1", Warning, Truehdd, "restart_header.rs",
        "substream 1 may use 0x31EA only when it completes the 6ch presentation");
    RESTART_CRC = ("restart.crc", Error, Dolby2018, "§4.7.2",
        "restart_header_CRC must match");
    RESTART_TIMING_MISMATCH = ("restart.output-timing-mismatch", Error, Dolby2018, "§2.7",
        "output_timing must be the same in every substream of an access unit");
    RESTART_TIMING_SEQUENCE = ("restart.output-timing-sequence", Error, Dolby2018, "§4.7.2",
        "output_timing must be the sample number of the block it starts, so it advances one frame per access unit");
    RESTART_MAX_BITS = ("restart.max-bits", Warning, Truehdd, "restart_header.rs",
        "the two max_bits fields must be equal");
    RESTART_CH_ASSIGN = ("restart.ch-assign", Error, Decoder, "FFmpeg mlpdec.c, truehdd restart_header.rs",
        "ch_assign must be a permutation of the matrix channels");
    RESTART_CHANNELS = ("restart.channels", Error, Decoder, "FFmpeg mlpdec.c, truehdd restart_header.rs",
        "channel numbers in the restart header must be in range for the sync word");
    RESTART_RESERVED = ("restart.reserved-bits", Warning, Dolby2018, "§3.3.8",
        "reserved bits of the restart header should be zero");
    RESTART_ERROR_PROTECT = ("restart.error-protect", Info, Dolby2018, "§4.7.2",
        "error_protect is set (block_data_bits and block_header_CRC present)");
    RESTART_HIRES = ("restart.hires-output-timing", Warning, Truehdd, "utils/timing.rs",
        "the high-resolution output timing field must be well formed, continuous and equal in all substreams");
    RESTART_LOSSLESS = ("restart.lossless-check", Error, Decoder, "FFmpeg mlpdec.c, truehdd restart_header.rs",
        "lossless_check must match the PCM this checker decoded for the presentation");
    // ---- blocks and segments
    BLOCK_SYNTAX = ("block.syntax", Error, Decoder, "FFmpeg mlpdec.c",
        "the substream segment must parse");
    BLOCK_COUNT = ("block.count", Error, Dolby2018, "§4.6.1",
        "at most four blocks per segment under 0x31EA, two under 0x31EB and 0x31EC");
    BLOCK_SIZE = ("block.size", Error, Dolby2018, "§2.4, §2.5",
        "a block holds 8 samples to one frame, and a segment's blocks add up to exactly one frame");
    BLOCK_HUFF_LSBS = ("block.huff-lsbs", Error, Truehdd, "block.rs, channel.rs (fatal); clip B2 drops out on the Arc, arc-test-2.md",
        "huff_lsbs must not exceed max_lsbs from the restart header (or 24)");
    BLOCK_QUANT_STEP = ("block.quant-step", Error, Decoder, "FFmpeg mlpdec.c, truehdd block.rs",
        "quantiser step size must not exceed huff_lsbs");
    BLOCK_OUTPUT_SHIFT = ("block.output-shift", Error, Truehdd, "block.rs; FFmpeg mlpdec.c",
        "output_shift must be 0 to max_shift");
    BLOCK_FILTER = ("block.filter", Error, Decoder, "FFmpeg mlpdec.c, truehdd filter.rs",
        "prediction filter parameters must be within the decoder's limits");
    BLOCK_MATRIX = ("block.matrix", Error, Decoder, "FFmpeg mlpdec.c, truehdd matrix.rs",
        "primitive matrix parameters must be within the decoder's limits");
    BLOCK_SAMPLE_RANGE = ("block.sample-range", Error, Truehdd, "block.rs (Huffman saturation)",
        "a decoded residual must fit 24 bits");
    BLOCK_MAX_BITS = ("block.max-bits", Warning, Truehdd, "process/decode.rs",
        "decoded samples must fit the max_bits the restart header declares");
    SEGMENT_LENGTH = ("segment.length", Error, Decoder, "FFmpeg mlpdec.c, truehdd substream.rs",
        "the blocks must end exactly where the substream directory says the segment ends");
    SEGMENT_PARITY = ("segment.parity", Error, Dolby2018, "§4.6.6",
        "substream_parity must match");
    SEGMENT_CRC = ("segment.crc", Error, Dolby2018, "§4.6.7",
        "substream_CRC must match");
    SEGMENT_NO_CRC = ("segment.no-crc", Info, Dolby2018, "§4.5.3",
        "a substream carries no parity and CRC");
    SEGMENT_TERMINATOR = ("segment.terminator", Error, Dolby2018, "§4.6.2-4.6.5",
        "the end-of-stream marker must be well formed, in every substream, in the last access unit only");
    SEGMENT_NO_TERMINATOR = ("segment.no-terminator", Info, Dolby2018, "§4.6.2",
        "the stream has no end-of-stream marker (normal for an excerpt)");
    EXTRA_DATA = ("extra-data.framing", Error, Dolby2018, "§4.8",
        "EXTRA_DATA must have a valid length nibble, length and parity");
    EXTRA_PADDING = ("extra-data.padding", Warning, Truehdd, "extra_data.rs",
        "padding after the last substream should be all zeros");
    // ---- timing and buffer model
    TIMING_GAP_ZERO = ("timing.input-order", Error, Dolby2018, "§2.7",
        "input_timing must increase from one access unit to the next");
    TIMING_RATE_LIMIT = ("timing.rate-limit", Error, Dolby2018, "§2.7",
        "size[n] / (input_timing[n+1] - input_timing[n]) must not exceed 18 Mbit/s");
    TIMING_PEAK_EXCEEDED = ("timing.peak-exceeded", Error, Dolby2018, "§4.2.6",
        "no access unit may arrive faster than the declared peak_data_rate allows");
    TIMING_PEAK_MISMATCH = ("timing.peak-mismatch", Warning, DeeProfile, "Dolby 2018 §4.2.6; docs/research/strict-checker.md",
        "peak_data_rate should be the rate the stream is scheduled to: reached, or at least holding some access unit back");
    TIMING_UNDERRUN = ("timing.underrun", Error, Dolby2018, "§2.6",
        "an access unit must not arrive after its presentation time");
    TIMING_LATENCY_LOW = ("timing.latency-low", Warning, Truehdd, "block.rs (LatencyTooLow)",
        "an access unit must arrive at least one frame before its presentation time");
    TIMING_LATENCY_HIGH = ("timing.latency-high", Warning, Truehdd, "block.rs (LatencyTooHigh); MLP AES 1999",
        "FIFO delay must not exceed 75 ms");
    TIMING_GAP = ("timing.input-gap", Warning, Truehdd, "access_unit.rs (TimingTooShort, TimingTooLong)",
        "input_timing steps must be between a quarter frame and 75 ms");
    TIMING_FIFO = ("timing.fifo-overflow", Error, Dolby2018, "§2.7",
        "the decoder FIFO must never hold more than 120,000 bytes");
    TIMING_FIFO_PRESENTATION = ("timing.fifo-presentation", Warning, Truehdd, "utils/fifo.rs",
        "the 2ch and 6ch decoders' FIFOs must stay within 30,000 and 90,000 bytes");
    TIMING_CONSTANT_DELAY = ("timing.constant-delay-flag", Error, Dolby2018, "Table 12",
        "flags bit 15 says the FIFO delay is constant, so it must be");
    TIMING_DEE = ("timing.dee-schedule", Warning, DeeProfile, "docs/research/strict-checker.md",
        "each access unit should arrive as late as the peak rate and its presentation time allow, as in Dolby's encoder, but never less than a quarter frame before the next");
    // ---- presentations
    FOLD_RAW = ("fold.not-a-downmix", Warning, DeeProfile, "docs/research/phase1-findings.md §1",
        "a lower presentation should be a downmix of the higher one, not its first channels unchanged");
    DECODE_SKIPPED = ("decode.not-verified", Info, Decoder, "truehdd matrix.rs",
        "a substream was parsed but its audio was not decoded");
}

#[derive(Debug, Clone)]
pub struct Finding {
    pub au: Option<usize>,
    pub substream: Option<usize>,
    pub message: String,
}

#[derive(Default)]
pub struct RuleTally {
    pub count: usize,
    pub first_au: Option<usize>,
    pub last_au: Option<usize>,
    pub examples: Vec<Finding>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Warnings,
    Fail,
}

impl Verdict {
    pub fn name(self) -> &'static str {
        match self {
            Verdict::Pass => "PASS",
            Verdict::Warnings => "PASS WITH WARNINGS",
            Verdict::Fail => "FAIL",
        }
    }

    pub fn exit_code(self) -> i32 {
        match self {
            Verdict::Pass => 0,
            Verdict::Warnings => 1,
            Verdict::Fail => 2,
        }
    }
}

/// Simple ordered key/value tree for the facts section, so text and JSON
/// output are rendered from the same data.
#[derive(Debug, Clone)]
pub enum Value {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    List(Vec<Value>),
    Map(Vec<(String, Value)>),
}

impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Value::Str(s.to_string())
    }
}
impl From<String> for Value {
    fn from(s: String) -> Self {
        Value::Str(s)
    }
}
impl From<usize> for Value {
    fn from(v: usize) -> Self {
        Value::Int(v as i64)
    }
}
impl From<u32> for Value {
    fn from(v: u32) -> Self {
        Value::Int(i64::from(v))
    }
}
impl From<i64> for Value {
    fn from(v: i64) -> Self {
        Value::Int(v)
    }
}
impl From<f64> for Value {
    fn from(v: f64) -> Self {
        Value::Float(v)
    }
}
impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Value::Bool(v)
    }
}

pub fn map(items: Vec<(&str, Value)>) -> Value {
    Value::Map(items.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub struct Report {
    pub max_examples: usize,
    tallies: BTreeMap<&'static str, (&'static Rule, RuleTally)>,
    pub facts: Vec<(String, Value)>,
}

impl Report {
    pub fn new(max_examples: usize) -> Self {
        Self { max_examples, tallies: BTreeMap::new(), facts: Vec::new() }
    }

    pub fn add(&mut self, rule: &'static Rule, au: Option<usize>, substream: Option<usize>, message: String) {
        let max = self.max_examples;
        let entry = self.tallies.entry(rule.id).or_insert_with(|| (rule, RuleTally::default()));
        let t = &mut entry.1;
        t.count += 1;
        if let Some(a) = au {
            t.first_au.get_or_insert(a);
            t.last_au = Some(a);
        }
        if t.examples.len() < max {
            t.examples.push(Finding { au, substream, message });
        }
    }

    pub fn fact(&mut self, key: &str, value: impl Into<Value>) {
        self.facts.push((key.to_string(), value.into()));
    }

    pub fn count(&self, rule: &Rule) -> usize {
        self.tallies.get(rule.id).map_or(0, |t| t.1.count)
    }

    pub fn count_severity(&self, sev: Severity) -> usize {
        self.tallies.values().filter(|(r, _)| r.severity == sev).map(|(_, t)| t.count).sum()
    }

    pub fn rule_ids(&self, sev: Severity) -> Vec<&'static str> {
        self.tallies.values().filter(|(r, _)| r.severity == sev).map(|(r, _)| r.id).collect()
    }

    pub fn verdict(&self) -> Verdict {
        if self.count_severity(Severity::Error) > 0 {
            Verdict::Fail
        } else if self.count_severity(Severity::Warning) > 0 {
            Verdict::Warnings
        } else {
            Verdict::Pass
        }
    }

    fn sorted(&self) -> Vec<&(&'static Rule, RuleTally)> {
        let mut v: Vec<_> = self.tallies.values().collect();
        v.sort_by(|a, b| b.0.severity.cmp(&a.0.severity).then(a.0.id.cmp(b.0.id)));
        v
    }

    pub fn to_text(&self, name: &str) -> String {
        let mut o = String::new();
        let _ = writeln!(o, "thdcheck: {name}");
        let _ = writeln!(o);
        for (k, v) in &self.facts {
            write_text_value(&mut o, k, v, 0);
        }
        let _ = writeln!(o);
        let findings = self.sorted();
        if findings.is_empty() {
            let _ = writeln!(o, "Findings: none");
        } else {
            let _ = writeln!(o, "Findings");
        }
        for (rule, t) in findings {
            let span = match (t.first_au, t.last_au) {
                (Some(a), Some(b)) if a != b => format!(", access units {a} to {b}"),
                (Some(a), _) => format!(", access unit {a}"),
                _ => String::new(),
            };
            let _ = writeln!(
                o,
                "  {:<7} {}  x{}{}\n          rule: {}\n          basis: {}, {}",
                rule.severity.name(),
                rule.id,
                t.count,
                span,
                rule.title,
                rule.basis.name(),
                rule.reference
            );
            for f in &t.examples {
                let mut at = String::new();
                if let Some(a) = f.au {
                    let _ = write!(at, "au {a}");
                }
                if let Some(s) = f.substream {
                    let _ = write!(at, "{}substream {s}", if at.is_empty() { "" } else { ", " });
                }
                if !at.is_empty() {
                    at.push_str(": ");
                }
                if at.is_empty() && f.message.is_empty() {
                    continue;
                }
                let _ = writeln!(o, "          - {at}{}", f.message);
            }
            if t.count > t.examples.len() {
                let _ = writeln!(o, "          - ... {} more", t.count - t.examples.len());
            }
        }
        let _ = writeln!(o);
        let _ = writeln!(
            o,
            "Verdict: {}  ({} errors, {} warnings, {} notes)",
            self.verdict().name(),
            self.count_severity(Severity::Error),
            self.count_severity(Severity::Warning),
            self.count_severity(Severity::Info)
        );
        o
    }

    pub fn to_json(&self, name: &str) -> String {
        let mut findings = Vec::new();
        for (rule, t) in self.sorted() {
            let examples = t
                .examples
                .iter()
                .map(|f| {
                    let mut m: Vec<(&str, Value)> = Vec::new();
                    if let Some(a) = f.au {
                        m.push(("au", a.into()));
                    }
                    if let Some(s) = f.substream {
                        m.push(("substream", s.into()));
                    }
                    m.push(("message", f.message.clone().into()));
                    map(m)
                })
                .collect();
            let mut m: Vec<(&str, Value)> = vec![
                ("rule", rule.id.into()),
                ("severity", rule.severity.name().into()),
                ("basis", rule.basis.name().into()),
                ("reference", rule.reference.into()),
                ("title", rule.title.into()),
                ("count", t.count.into()),
            ];
            if let Some(a) = t.first_au {
                m.push(("first_au", a.into()));
            }
            if let Some(a) = t.last_au {
                m.push(("last_au", a.into()));
            }
            m.push(("examples", Value::List(examples)));
            findings.push(map(m));
        }
        let root = map(vec![
            ("file", name.into()),
            ("verdict", self.verdict().name().into()),
            ("errors", self.count_severity(Severity::Error).into()),
            ("warnings", self.count_severity(Severity::Warning).into()),
            ("notes", self.count_severity(Severity::Info).into()),
            ("facts", Value::Map(self.facts.clone())),
            ("findings", Value::List(findings)),
        ]);
        let mut o = String::new();
        write_json(&mut o, &root, 0);
        o.push('\n');
        o
    }
}

fn write_text_value(o: &mut String, key: &str, v: &Value, indent: usize) {
    let pad = "  ".repeat(indent);
    match v {
        Value::Map(items) => {
            let _ = writeln!(o, "{pad}{key}");
            for (k, v) in items {
                write_text_value(o, k, v, indent + 1);
            }
        }
        Value::List(items) if items.iter().any(|i| matches!(i, Value::Map(_))) => {
            let _ = writeln!(o, "{pad}{key}");
            for (i, item) in items.iter().enumerate() {
                write_text_value(o, &format!("[{i}]"), item, indent + 1);
            }
        }
        _ => {
            let _ = writeln!(o, "{pad}{key:<w$} {}", scalar_text(v), w = 30usize.saturating_sub(indent * 2));
        }
    }
}

fn scalar_text(v: &Value) -> String {
    match v {
        Value::Str(s) => s.clone(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => format!("{f:.3}"),
        Value::Bool(b) => if *b { "yes" } else { "no" }.to_string(),
        Value::List(items) => items.iter().map(scalar_text).collect::<Vec<_>>().join(" "),
        Value::Map(_) => String::new(),
    }
}

fn json_string(o: &mut String, s: &str) {
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
}

fn write_json(o: &mut String, v: &Value, indent: usize) {
    let pad = " ".repeat(indent + 1);
    match v {
        Value::Str(s) => json_string(o, s),
        Value::Int(i) => {
            let _ = write!(o, "{i}");
        }
        Value::Float(f) if f.is_finite() => {
            let _ = write!(o, "{f}");
        }
        Value::Float(_) => o.push_str("null"),
        Value::Bool(b) => o.push_str(if *b { "true" } else { "false" }),
        Value::List(items) => {
            if items.is_empty() {
                o.push_str("[]");
                return;
            }
            o.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                o.push_str(&pad);
                write_json(o, item, indent + 1);
                o.push_str(if i + 1 < items.len() { ",\n" } else { "\n" });
            }
            o.push_str(&" ".repeat(indent));
            o.push(']');
        }
        Value::Map(items) => {
            if items.is_empty() {
                o.push_str("{}");
                return;
            }
            o.push_str("{\n");
            for (i, (k, item)) in items.iter().enumerate() {
                o.push_str(&pad);
                json_string(o, k);
                o.push_str(": ");
                write_json(o, item, indent + 1);
                o.push_str(if i + 1 < items.len() { ",\n" } else { "\n" });
            }
            o.push_str(&" ".repeat(indent));
            o.push('}');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_ids_are_unique() {
        let mut ids: Vec<_> = ALL_RULES.iter().map(|r| r.id).collect();
        ids.sort_unstable();
        let n = ids.len();
        ids.dedup();
        assert_eq!(n, ids.len());
    }

    #[test]
    fn verdict_follows_the_worst_finding() {
        let mut r = Report::new(3);
        assert_eq!(r.verdict(), Verdict::Pass);
        r.add(SEGMENT_NO_TERMINATOR, None, None, "x".into());
        assert_eq!(r.verdict(), Verdict::Pass);
        r.add(TIMING_DEE, Some(1), None, "x".into());
        assert_eq!(r.verdict(), Verdict::Warnings);
        r.add(SYNC_CRC, Some(2), None, "x \"quoted\"".into());
        assert_eq!(r.verdict(), Verdict::Fail);
        assert!(r.to_json("f").contains("\\\"quoted\\\""));
    }
}
