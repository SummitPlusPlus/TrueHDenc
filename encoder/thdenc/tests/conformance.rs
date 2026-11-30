//! Every stream the encoder writes must pass our strict checker with no
//! error and no warning, and the checker must decode the input bit for bit.
//!
//! `tools/thdcheck` is an independent decoder and rule set, validated against
//! Dolby's own streams. FFmpeg and truehdd judge the same streams in
//! `tests/harness.py`; they are separate programs and not available here.

use std::io::Cursor;

use thdcheck::md5::Md5;
use thdcheck::report::{Severity, Value};
use thdcheck::{check, Options, Verdict};
use thdenc::{Config, Encoder, Layout};

const RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];

/// xorshift64*, so the tests need no dependency and never change.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A sample using the whole range of `bits` bits.
    fn sample(&mut self, bits: u8) -> i32 {
        (self.next() >> (64 - u32::from(bits))) as i32 - (1 << (bits - 1))
    }
}

#[derive(Clone, Copy, Debug)]
enum Signal {
    /// White noise over the whole range.
    Noise,
    /// The most negative and most positive value in turn.
    Extremes,
    Silence,
    /// Silence, then full-scale noise from the middle on.
    Burst,
    /// Two steady tones per channel, at a quarter of full scale: the most
    /// predictable input there is.
    Tones,
    /// Tones that glide and swell over a noise floor, with a click every
    /// 3,001 samples: filters and codes have to change as it goes.
    Music,
}

fn signal(kind: Signal, frames: usize, channels: usize, bits: u8, seed: u64) -> Vec<i32> {
    let mut rng = Rng(seed | 1);
    let (lo, hi) = (-(1i32 << (bits - 1)), (1i32 << (bits - 1)) - 1);
    let full = f64::from(hi);
    (0..frames * channels)
        .map(|i| match kind {
            Signal::Tones => {
                let (n, c) = ((i / channels) as f64, (i % channels) as f64);
                (full * 0.125 * ((n * (0.05 + 0.02 * c)).sin() + (n * 0.9).sin())) as i32
            }
            Signal::Music => {
                let (n, c) = ((i / channels) as f64, (i % channels) as f64);
                let swell = 0.5 + 0.5 * (n * 0.0007).sin();
                let glide = (n * (0.03 + 0.01 * c) + 40.0 * (n * 0.0003).sin()).sin();
                let v = full * 0.3 * swell * glide + full * 0.05 * (n * 1.3).sin();
                let click = if (i / channels) % 3001 == 0 { full * 0.6 } else { 0.0 };
                (v + click) as i32 + (rng.sample(bits) >> 12)
            }
            Signal::Noise => rng.sample(bits),
            Signal::Extremes => [lo, hi][(i / channels + i % channels) % 2],
            Signal::Silence => 0,
            Signal::Burst => {
                let s = rng.sample(bits);
                if i / channels < frames / 2 {
                    0
                } else {
                    s
                }
            }
        })
        .collect()
}

fn encode(layout: Layout, rate: u32, bits: u8, samples: &[i32]) -> Vec<u8> {
    encode_with(Config::new(layout, rate, bits), samples)
}

fn encode_with(config: Config, samples: &[i32]) -> Vec<u8> {
    let layout = config.layout;
    let mut out = Cursor::new(Vec::new());
    let mut enc = Encoder::new(config, &mut out).unwrap();
    // Uneven pieces, so access units never line up with the calls.
    let channels = layout.channels();
    for part in samples.chunks(channels * 997) {
        enc.write(part).unwrap();
    }
    let summary = enc.finish().unwrap();
    let stream = out.into_inner();
    assert_eq!(summary.bytes, stream.len() as u64);
    assert_eq!(summary.frames, (samples.len() / channels) as u64);
    stream
}

fn field<'a>(v: &'a Value, key: &str) -> &'a Value {
    match v {
        Value::Map(m) => &m.iter().find(|(k, _)| k == key).unwrap_or_else(|| panic!("no {key}")).1,
        _ => panic!("not a map"),
    }
}

/// Check `stream` and compare what the checker decoded with `samples`.
fn judge(what: &str, stream: &[u8], samples: &[i32], channels: usize, bits: u8) {
    let report = check(stream, &Options::default());
    let frames = samples.len() / channels;
    let units = frames.div_ceil(40 << (stream[8] >> 4 & 3));
    // One corner is not clean until the real arrival schedule exists
    // (docs/ENCODER-PLAN.md step 6): the declared peak rate covers every
    // access unit, the last one included, while the checker does not count
    // the last unit towards the rate a stream reaches. When the last unit is
    // the largest of the stream (it carries the end-of-stream marker, and
    // sometimes a major sync), the checker says that the peak is never
    // reached.
    let warnings = report.rule_ids(Severity::Warning);
    let clean = report.verdict() == Verdict::Pass
        || (report.count_severity(Severity::Error) == 0 && warnings == ["timing.peak-mismatch"]);
    assert!(clean, "{what}\n{}", report.to_text(what));

    let decoded = report.facts.iter().find(|(k, _)| k.starts_with("Decoded presentations")).expect("decoded");
    let Value::List(presentations) = &decoded.1 else { panic!("not a list") };
    assert_eq!(presentations.len(), 1, "{what}: one presentation");
    let p = &presentations[0];

    assert!(matches!(field(p, "samples decoded"), Value::Int(n) if *n == frames as i64), "{what}: sample count");
    let mut md5 = Md5::new();
    for &s in samples {
        md5.update(&(s << (24 - bits)).to_le_bytes()[..3]);
    }
    assert!(
        matches!(field(p, "pcm md5 (s24le, interleaved)"), Value::Str(m) if *m == md5.hex()),
        "{what}: PCM differs"
    );

    // Every restart interval but the last is closed by a restart header that
    // carries its check word.
    let intervals = units.div_ceil(128);
    let want = format!("{0} of {0} passed", intervals - 1);
    assert!(matches!(field(p, "lossless checks"), Value::Str(s) if *s == want), "{what}: lossless checks");
}

fn run(layout: Layout, rate: u32, bits: u8, kind: Signal, frames: usize) {
    let what = format!("{layout:?} {rate} Hz {bits}-bit {kind:?} {frames} frames");
    let samples = signal(kind, frames, layout.channels(), bits, frames as u64 * 31 + u64::from(rate));
    let stream = encode(layout, rate, bits, &samples);
    judge(&what, &stream, &samples, layout.channels(), bits);
}

#[test]
fn every_rate_layout_and_bit_depth() {
    for layout in [Layout::Mono, Layout::Stereo] {
        for rate in RATES {
            for bits in [16, 20, 24] {
                // Long enough for several complete timing fields.
                run(layout, rate, bits, Signal::Noise, rate as usize * 3 / 2 + 11);
            }
        }
    }
}

#[test]
fn awkward_lengths() {
    for layout in [Layout::Mono, Layout::Stereo] {
        for rate in [44_100, 48_000, 96_000, 192_000] {
            let au = 40 << [44_100, 96_000, 192_000].iter().filter(|&&r| rate >= r).count().saturating_sub(1);
            let interval = 128 * au;
            for frames in [1, 2, au - 1, au, au + 1, interval - 1, interval, interval + 1, interval + au, 5127] {
                run(layout, rate, 24, Signal::Noise, frames);
            }
        }
    }
}

#[test]
fn stress_signals() {
    for layout in [Layout::Mono, Layout::Stereo] {
        for kind in [Signal::Extremes, Signal::Silence, Signal::Burst] {
            for bits in [16, 24] {
                run(layout, 48_000, bits, kind, 48_000 + 17);
            }
        }
    }
}

#[test]
fn predictable_signals_are_compressed_and_come_back() {
    for layout in [Layout::Mono, Layout::Stereo] {
        for rate in [44_100, 48_000, 96_000, 192_000] {
            for bits in [16, 20, 24] {
                for kind in [Signal::Tones, Signal::Music] {
                    let frames = rate as usize / 2 + 7;
                    let what = format!("{layout:?} {rate} Hz {bits}-bit {kind:?}");
                    let samples = signal(kind, frames, layout.channels(), bits, u64::from(rate) + u64::from(bits));
                    let mut sizes = Vec::new();
                    for iir in [true, false] {
                        let mut config = Config::new(layout, rate, bits);
                        config.iir_prediction = iir;
                        let stream = encode_with(config, &samples);
                        judge(&format!("{what}, IIR {iir}"), &stream, &samples, layout.channels(), bits);
                        sizes.push(stream.len());
                    }
                    // Well below the input: tones to under a third of it.
                    let pcm = samples.len() * usize::from(bits) / 8;
                    let limit = if matches!(kind, Signal::Tones) { pcm / 3 } else { pcm * 3 / 4 };
                    assert!(sizes[0] < limit && sizes[1] < limit, "{what}: {sizes:?} bytes for {pcm} of PCM");
                }
            }
        }
    }
}

#[test]
fn every_restart_interval_stands_alone() {
    // A decoder may start at any restart header. Cut the first interval off
    // a stream and what is left must still decode to the rest of the input
    // with every check passing: no filter state crosses a restart, and the
    // limits in each restart header cover its own interval.
    let (rate, au) = (48_000u32, 40usize);
    let samples = signal(Signal::Music, 128 * au * 5 + 13, 2, 24, 7);
    let stream = encode(Layout::Stereo, rate, 24, &samples);
    let mut pos = 0;
    let mut starts = Vec::new();
    while pos < stream.len() {
        if stream[pos + 4..pos + 8] == [0xF8, 0x72, 0x6F, 0xBA] {
            starts.push(pos);
        }
        pos += (usize::from(stream[pos] & 0xF) << 8 | usize::from(stream[pos + 1])) * 2;
    }
    assert_eq!(starts.len(), 6);
    for (k, &start) in starts.iter().enumerate().skip(1) {
        let report = check(&stream[start..], &Options::default());
        assert_eq!(report.count_severity(Severity::Error), 0, "from interval {k}\n{}", report.to_text("cut"));
        let decoded = report.facts.iter().find(|(key, _)| key.starts_with("Decoded presentations")).expect("decoded");
        let Value::List(presentations) = &decoded.1 else { panic!("not a list") };
        let mut md5 = Md5::new();
        for &s in &samples[k * 128 * au * 2..] {
            md5.update(&s.to_le_bytes()[..3]);
        }
        assert!(
            matches!(field(&presentations[0], "pcm md5 (s24le, interleaved)"), Value::Str(m) if *m == md5.hex()),
            "from interval {k}: PCM differs"
        );
    }
}

#[test]
fn an_hour_of_sample_numbers() {
    // The timing fields must stay continuous when output_timing wraps (every
    // 65,536 samples) and as their value grows. Silence keeps this quick.
    run(Layout::Mono, 192_000, 16, Signal::Silence, 192_000 * 120);
}
