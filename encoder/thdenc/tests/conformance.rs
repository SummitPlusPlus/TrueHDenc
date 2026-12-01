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
    /// A full-scale square wave, each channel at its own pace: jumps of the
    /// whole range, which no predictor can code, at every place in an
    /// access unit.
    Square,
    /// One swelling tone and noise in every channel, each at its own level,
    /// and a little noise of its own: channels that predict each other.
    Alike,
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
            Signal::Square => {
                let (n, c) = (i / channels, i % channels);
                let half = 173 + 31 * c;
                [hi, lo][(n / half) % 2]
            }
            Signal::Alike => {
                // The common part is drawn once per sample period.
                let (n, c) = (i / channels, (i % channels) as i32);
                let mut common = Rng((seed | 1) ^ (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                let t = n as f64;
                let tone = full * 0.2 * (0.5 + 0.5 * (t * 0.0011).sin()) * (t * 0.07).sin();
                let shared = tone as i32 + (common.sample(bits) >> 4);
                shared / (1 + c % 3) + (rng.sample(bits) >> 10)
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
    assert!(report.verdict() == Verdict::Pass, "{what}\n{}", report.to_text(what));

    let decoded = report.facts.iter().find(|(k, _)| k.starts_with("Decoded presentations")).expect("decoded");
    let Value::List(presentations) = &decoded.1 else { panic!("not a list") };
    // 5.1 carries a stereo downmix in substream 0 and the six channels in
    // both substreams together; 7.1 a stereo downmix, a 5.1 downmix with
    // substream 1 and the eight channels with substream 2; mono and stereo
    // are one presentation (the checker names the channels of a 2-channel
    // decoder L and R, also when there is only one).
    let expected: &[&str] = match channels {
        8 => &["L R", "L R C LFE Ls Rs", "L R C LFE Ls Rs Lb Rb"],
        6 => &["L R", "L R C LFE Ls Rs"],
        _ => &[["L", "L R"][channels - 1]],
    };
    assert_eq!(presentations.len(), expected.len(), "{what}: presentations");
    // Every restart interval but the last is closed by a restart header that
    // carries its check word, for each presentation on its own.
    let intervals = units.div_ceil(128);
    let all_passed = format!("{0} of {0} passed", intervals - 1);
    for (p, labels) in presentations.iter().zip(expected) {
        assert!(matches!(field(p, "channels"), Value::Str(s) if s == labels), "{what}: channels of {labels}");
        assert!(matches!(field(p, "samples decoded"), Value::Int(n) if *n == frames as i64), "{what}: sample count");
        assert!(matches!(field(p, "lossless checks"), Value::Str(s) if *s == all_passed), "{what}: checks of {labels}");
    }

    // The widest presentation is the input, bit for bit.
    let p = presentations.last().unwrap();
    assert!(
        matches!(field(p, "pcm md5 (s24le, interleaved)"), Value::Str(m) if *m == pcm_md5(samples, channels, bits)),
        "{what}: PCM differs"
    );
}

/// MD5 of `samples` as 24-bit PCM in the order a TrueHD decoder puts the
/// channels out. For 7.1 that is not the input's order: a WAVE file has the
/// back pair before the side pair, the stream the side pair first.
fn pcm_md5(samples: &[i32], channels: usize, bits: u8) -> String {
    let order: &[usize] = if channels == 8 { &[0, 1, 2, 3, 6, 7, 4, 5] } else { &[0, 1, 2, 3, 4, 5][..channels] };
    let mut md5 = Md5::new();
    for frame in samples.chunks_exact(channels) {
        for &c in order {
            md5.update(&(frame[c] << (24 - bits)).to_le_bytes()[..3]);
        }
    }
    md5.hex()
}

fn run(layout: Layout, rate: u32, bits: u8, kind: Signal, frames: usize) {
    run_at_level(layout, rate, bits, bits, kind, frames);
}

/// Like `run`, with a signal that only uses the low `level` bits of the
/// `bits`-bit word.
fn run_at_level(layout: Layout, rate: u32, bits: u8, level: u8, kind: Signal, frames: usize) {
    let what = format!("{layout:?} {rate} Hz {bits}-bit {kind:?} at {level} bits, {frames} frames");
    let samples = signal(kind, frames, layout.channels(), level, frames as u64 * 31 + u64::from(rate));
    let stream = encode(layout, rate, bits, &samples);
    judge(&what, &stream, &samples, layout.channels(), bits);
}

/// 5.1 above 96 kHz and 7.1 above 48 kHz. Until the encoder schedules access
/// units through the decoder's buffer (step 6 of the plan), every access unit
/// has to stay below 18 Mbit/s on its own, and at these rates that leaves the
/// channels under 16 bits per sample (5.1) or about 23 (7.1), headers
/// included. Noise in every channel passes that at any level, and the first
/// access unit of a restart interval passes it with most loud audio. The
/// encoder refuses such a stream; these tests use quiet tones there.
fn tight(layout: Layout, rate: u32) -> bool {
    (layout == Layout::Surround51 && rate > 96_000) || (layout == Layout::Surround71 && rate > 48_000)
}

/// The rates a layout exists at: 7.1 goes up to 96 kHz.
fn rates_of(layout: Layout) -> impl Iterator<Item = u32> {
    RATES.into_iter().filter(move |&rate| layout != Layout::Surround71 || rate <= 96_000)
}

const SURROUND: [Layout; 2] = [Layout::Surround51, Layout::Surround71];
const LAYOUTS: [Layout; 4] = [Layout::Mono, Layout::Stereo, Layout::Surround51, Layout::Surround71];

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
    for layout in SURROUND {
        for rate in rates_of(layout) {
            for bits in [16, 20, 24] {
                if tight(layout, rate) {
                    run_at_level(layout, rate, bits, 16, Signal::Tones, rate as usize / 2 + 11);
                } else {
                    run(layout, rate, bits, Signal::Noise, rate as usize / 2 + 11);
                }
            }
        }
    }
}

/// Encode `samples` and return the error, from `write` or `finish`.
fn refusal(config: Config, samples: &[i32]) -> thdenc::Error {
    let mut enc = Encoder::new(config, Cursor::new(Vec::new())).unwrap();
    match enc.write(samples) {
        Err(e) => e,
        Ok(()) => enc.finish().expect_err("refused"),
    }
}

#[test]
fn audio_that_cannot_fit_18_mbit_is_refused() {
    // Six channels of full-scale noise at 192 kHz are 27.6 Mbit/s. The
    // decoder's buffer carries a short burst of that (20 ms
    // here), but not one second.
    let config = || Config::new(Layout::Surround51, 192_000, 24);
    judge(
        "5.1 noise burst at 192 kHz",
        &encode_with(config(), &signal(Signal::Noise, 3_840, 6, 24, 5)),
        &signal(Signal::Noise, 3_840, 6, 24, 5),
        6,
        24,
    );
    let error = refusal(config(), &signal(Signal::Noise, 192_000, 6, 24, 5));
    assert!(matches!(error, thdenc::Error::DataRateTooHigh { access_unit } if access_unit > 100), "{error:?}");
    assert!(error.to_string().contains("exceeds the 18 Mbit/s limit"));
}

#[test]
fn seven_one_above_96_khz_is_refused() {
    for rate in [176_400, 192_000] {
        let refused = Encoder::new(Config::new(Layout::Surround71, rate, 24), Cursor::new(Vec::new()));
        assert!(matches!(
            refused,
            Err(thdenc::Error::SampleRateTooHighForLayout { layout: Layout::Surround71, sample_rate }) if sample_rate == rate
        ));
    }
    // Eight channels of full-scale noise at 96 kHz are 18.4 Mbit/s, more
    // than TrueHD carries, for as long as the noise lasts.
    let error = refusal(Config::new(Layout::Surround71, 96_000, 24), &signal(Signal::Noise, 192_000, 8, 24, 5));
    assert!(matches!(error, thdenc::Error::DataRateTooHigh { .. }), "{error:?}");
}

#[test]
fn awkward_lengths() {
    for layout in LAYOUTS {
        for rate in [44_100, 48_000, 96_000, 192_000].into_iter().filter(|&r| rates_of(layout).any(|x| x == r)) {
            let au = 40 << [44_100, 96_000, 192_000].iter().filter(|&&r| rate >= r).count().saturating_sub(1);
            let interval = 128 * au;
            for frames in [1, 2, au - 1, au, au + 1, interval - 1, interval, interval + 1, interval + au, 5127] {
                if tight(layout, rate) {
                    run_at_level(layout, rate, 24, 16, Signal::Tones, frames);
                } else {
                    run(layout, rate, 24, Signal::Noise, frames);
                }
            }
        }
    }
}

#[test]
fn stress_signals() {
    // In 5.1, `Extremes` puts L, C and Ls at the same extreme at once: the
    // downmix reaches 2.41 times full scale, the most a fold has to hold.
    // In 7.1 it does the same with L, C, Ls and Lrs: 2.71 times, and the two
    // surrounds of a side at the most negative value at once, whose sum
    // needs a quarter where every other surround sum fits a half.
    for layout in LAYOUTS {
        for kind in [Signal::Extremes, Signal::Silence, Signal::Burst] {
            for bits in [16, 24] {
                run(layout, 48_000, bits, kind, 48_000 + 17);
            }
        }
    }
}

#[test]
fn predictable_signals_are_compressed_and_come_back() {
    for layout in LAYOUTS {
        for rate in [44_100, 48_000, 96_000, 192_000].into_iter().filter(|&r| rates_of(layout).any(|x| x == r)) {
            for bits in [16, 20, 24] {
                for kind in [Signal::Tones, Signal::Music] {
                    if tight(layout, rate) && bits > 16 {
                        continue;
                    }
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
fn jumps_are_coded_around() {
    // A unit with a jump is cut in two and only the part with the jump goes
    // without a filter; the rest of the square is a level, which the
    // predictor "the last sample again" codes in next to nothing.
    for layout in LAYOUTS {
        for bits in [16, 24] {
            let channels = layout.channels();
            let frames = 48_000 / 2 + 11;
            let samples = signal(Signal::Square, frames, channels, bits, 3);
            let stream = encode(layout, 48_000, bits, &samples);
            let what = format!("{layout:?} {bits}-bit square");
            judge(&what, &stream, &samples, channels, bits);
            // Mono and stereo store the square itself; a fold stores sums of
            // squares, which are staircases. Either way most of what is left
            // is the framing of 600 access units.
            let pcm = samples.len() * usize::from(bits) / 8;
            assert!(stream.len() < pcm / 3, "{what}: {} bytes for {pcm} of PCM", stream.len());
        }
    }
}

#[test]
fn channels_that_are_alike_are_predicted_from_each_other() {
    for layout in LAYOUTS.into_iter().filter(|l| l.channels() > 1) {
        for bits in [16, 24] {
            let channels = layout.channels();
            let frames = 128 * 40 * 3 + 5;
            let samples = signal(Signal::Alike, frames, channels, bits, 21);
            let mut sizes = Vec::new();
            for (decorrelation, threads) in [(true, 1), (true, 3), (false, 2)] {
                let mut config = Config::new(layout, 48_000, bits);
                config.decorrelation = decorrelation;
                config.threads = threads;
                let stream = encode_with(config, &samples);
                let what = format!("{layout:?} {bits}-bit alike, decorrelation {decorrelation}, {threads} threads");
                judge(&what, &stream, &samples, channels, bits);
                sizes.push(stream);
            }
            assert!(sizes[0] == sizes[1], "{layout:?} {bits}-bit: the stream depends on the thread count");
            // The shared noise is paid for once, not in every channel.
            let (with, without) = (sizes[0].len(), sizes[2].len());
            assert!(with * 10 < without * 9, "{layout:?} {bits}-bit: {with} bytes against {without}");
        }
    }
}

#[test]
fn every_restart_interval_stands_alone() {
    // A decoder may start at any restart header. Cut the first interval off
    // a stream and what is left must still decode to the rest of the input
    // with every check passing: no filter state crosses a restart, the
    // limits in each restart header cover its own interval, and each
    // interval brings its own matrices, shifts and steps. The 16-bit case
    // makes the folds use an output shift in loud intervals only.
    let (rate, au) = (48_000u32, 40usize);
    for (layout, bits) in [
        (Layout::Stereo, 24),
        (Layout::Surround51, 24),
        (Layout::Surround51, 16),
        (Layout::Surround71, 24),
        (Layout::Surround71, 16),
    ] {
        let channels = layout.channels();
        let mut samples = signal(Signal::Music, 128 * au * 5 + 13, channels, bits, 7);
        // Make the third interval loud in every channel at once.
        let full = (1 << (bits - 1)) - 1;
        for s in &mut samples[2 * 128 * au * channels..3 * 128 * au * channels] {
            *s = (*s * 3).clamp(-full, full);
        }
        let stream = encode(layout, rate, bits, &samples);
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
            let what = format!("{layout:?} {bits}-bit from interval {k}");
            let report = check(&stream[start..], &Options::default());
            assert_eq!(report.count_severity(Severity::Error), 0, "{what}\n{}", report.to_text("cut"));
            let decoded =
                report.facts.iter().find(|(key, _)| key.starts_with("Decoded presentations")).expect("decoded");
            let Value::List(presentations) = &decoded.1 else { panic!("not a list") };
            let md5 = pcm_md5(&samples[k * 128 * au * channels..], channels, bits);
            let widest = presentations.last().unwrap();
            assert!(
                matches!(field(widest, "pcm md5 (s24le, interleaved)"), Value::Str(m) if *m == md5),
                "{what}: PCM differs"
            );
            let all_passed = format!("{0} of {0} passed", 5 - k);
            for p in presentations {
                assert!(matches!(field(p, "lossless checks"), Value::Str(s) if *s == all_passed), "{what}: checks");
            }
        }
    }
}

#[test]
fn an_hour_of_sample_numbers() {
    // The timing fields must stay continuous when output_timing wraps (every
    // 65,536 samples) and as their value grows. Silence keeps this quick.
    run(Layout::Mono, 192_000, 16, Signal::Silence, 192_000 * 120);
}
