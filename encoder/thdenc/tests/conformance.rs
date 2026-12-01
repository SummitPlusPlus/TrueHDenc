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
fn judge(what: &str, stream: &[u8], samples: &[i32], layout: Layout, bits: u8) {
    let channels = layout.channels();
    let report = check(stream, &Options::default());
    let frames = samples.len() / channels;
    let units = frames.div_ceil(40 << (stream[8] >> 4 & 3));
    assert!(report.verdict() == Verdict::Pass, "{what}\n{}", report.to_text(what));

    let decoded = report.facts.iter().find(|(k, _)| k.starts_with("Decoded presentations")).expect("decoded");
    let Value::List(presentations) = &decoded.1 else { panic!("not a list") };
    // Up to six channels: a stereo downmix in substream 0 and all channels
    // in both substreams together. Seven and eight, and 4.0 and 4.1 (whose
    // back centre the 6-channel table has no place for): a stereo downmix, a
    // middle downmix with substream 1 and all channels with substream 2.
    // Mono and stereo are one presentation (the checker names the channels of
    // a 2-channel decoder L and R, also when there is only one).
    let (labels, _) = stream_order(layout);
    let all = labels.join(" ");
    let expected: Vec<String> = match (channels, middle_of(layout)) {
        (1, _) => vec!["L".into()],
        (2, _) => vec!["L R".into()],
        (_, Some(m)) => vec!["L R".into(), labels[..m].join(" "), all],
        (_, None) => vec!["L R".into(), all],
    };
    assert_eq!(presentations.len(), expected.len(), "{what}: presentations");
    // Every restart interval but the last is closed by a restart header that
    // carries its check word, for each presentation on its own.
    let intervals = units.div_ceil(128);
    let all_passed = format!("{0} of {0} passed", intervals - 1);
    for (p, labels) in presentations.iter().zip(&expected) {
        assert!(matches!(field(p, "channels"), Value::Str(s) if s == labels), "{what}: channels of {labels}");
        assert!(matches!(field(p, "samples decoded"), Value::Int(n) if *n == frames as i64), "{what}: sample count");
        assert!(matches!(field(p, "lossless checks"), Value::Str(s) if *s == all_passed), "{what}: checks of {labels}");
    }

    // The widest presentation is the input, bit for bit.
    let p = presentations.last().unwrap();
    assert!(
        matches!(field(p, "pcm md5 (s24le, interleaved)"), Value::Str(m) if *m == pcm_md5(samples, layout, bits)),
        "{what}: PCM differs"
    );
}

/// The channels of `layout` as a TrueHD decoder puts them out (the order of
/// the assignment bits of Dolby 2018, Tables 7 and 10), with the input
/// channel each is. A WAVE file has the back centre and the back pair before
/// the side pair, the stream the side pair (Ls Rs) first.
fn stream_order(layout: Layout) -> (Vec<&'static str>, Vec<usize>) {
    let (labels, order): (&[&str], &[usize]) = match layout {
        Layout::Mono => (&["C"], &[0]),
        Layout::Stereo => (&["L", "R"], &[0, 1]),
        Layout::Surround21 => (&["L", "R", "LFE"], &[0, 1, 2]),
        Layout::Surround30 => (&["L", "R", "C"], &[0, 1, 2]),
        Layout::Surround31 => (&["L", "R", "C", "LFE"], &[0, 1, 2, 3]),
        Layout::Surround40 => (&["L", "R", "C", "Cb"], &[0, 1, 2, 3]),
        Layout::Surround41 => (&["L", "R", "C", "LFE", "Cb"], &[0, 1, 2, 3, 4]),
        Layout::Quad => (&["L", "R", "Ls", "Rs"], &[0, 1, 2, 3]),
        Layout::QuadLfe => (&["L", "R", "LFE", "Ls", "Rs"], &[0, 1, 2, 3, 4]),
        Layout::Surround50 => (&["L", "R", "C", "Ls", "Rs"], &[0, 1, 2, 3, 4]),
        Layout::Surround51 => (&["L", "R", "C", "LFE", "Ls", "Rs"], &[0, 1, 2, 3, 4, 5]),
        Layout::Surround60 => (&["L", "R", "C", "Ls", "Rs", "Cb"], &[0, 1, 2, 4, 5, 3]),
        Layout::Surround61 => (&["L", "R", "C", "LFE", "Ls", "Rs", "Cb"], &[0, 1, 2, 3, 5, 6, 4]),
        Layout::Surround70 => (&["L", "R", "C", "Ls", "Rs", "Lb", "Rb"], &[0, 1, 2, 5, 6, 3, 4]),
        Layout::Surround71 => (&["L", "R", "C", "LFE", "Ls", "Rs", "Lb", "Rb"], &[0, 1, 2, 3, 6, 7, 4, 5]),
        _ => unreachable!("a layout this test does not know"),
    };
    (labels.to_vec(), order.to_vec())
}

/// Channels of the middle presentation of a layout of three substreams.
fn middle_of(layout: Layout) -> Option<usize> {
    match layout {
        Layout::Surround40 => Some(3),
        Layout::Surround41 => Some(4),
        Layout::Surround60 | Layout::Surround70 => Some(5),
        Layout::Surround61 | Layout::Surround71 => Some(6),
        _ => None,
    }
}

/// MD5 of `samples` as 24-bit PCM in the order a TrueHD decoder puts the
/// channels out.
fn pcm_md5(samples: &[i32], layout: Layout, bits: u8) -> String {
    let channels = layout.channels();
    let (_, order) = stream_order(layout);
    let mut md5 = Md5::new();
    for frame in samples.chunks_exact(channels) {
        for &c in &order {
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
    judge(&what, &stream, &samples, layout, bits);
}

/// Layouts and rates at which 24-bit noise in every channel comes close to
/// TrueHD's 18 Mbit/s or above it (16 Mbit/s of PCM; 5.1 above 96 kHz, 7.1
/// above 48 kHz). The encoder refuses noise above the limit for longer than
/// the decoder's buffer carries it; these tests use quiet tones there.
fn tight(layout: Layout, rate: u32) -> bool {
    layout.channels() as u64 * u64::from(rate) * 24 > 16_000_000
}

/// The rates a layout exists at: more than six channels go up to 96 kHz.
fn rates_of(layout: Layout) -> impl Iterator<Item = u32> {
    RATES.into_iter().filter(move |&rate| layout.channels() <= 6 || rate <= 96_000)
}

/// Every layout the encoder writes.
const LAYOUTS: [Layout; 15] = Layout::ALL;

/// The layouts with downmixes.
fn surround() -> impl Iterator<Item = Layout> {
    LAYOUTS.into_iter().filter(|l| l.channels() > 2)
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
    for layout in surround() {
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
        Layout::Surround51,
        24,
    );
    let error = refusal(config(), &signal(Signal::Noise, 192_000, 6, 24, 5));
    assert!(matches!(error, thdenc::Error::DataRateTooHigh { access_unit } if access_unit > 100), "{error:?}");
    assert!(error.to_string().contains("exceeds the 18 Mbit/s limit"));
}

#[test]
fn more_than_six_channels_above_96_khz_are_refused() {
    for layout in LAYOUTS {
        for rate in [176_400, 192_000] {
            let made = Encoder::new(Config::new(layout, rate, 24), Cursor::new(Vec::new()));
            if layout.channels() <= 6 {
                assert!(made.is_ok(), "{layout:?} at {rate} Hz");
                continue;
            }
            let Err(error) = made else { panic!("{layout:?} at {rate} Hz is not refused") };
            assert!(
                matches!(error, thdenc::Error::SampleRateTooHighForLayout { layout: l, sample_rate } if l == layout && sample_rate == rate),
                "{error:?}"
            );
            assert_eq!(
                error.to_string(),
                format!(
                    "{} at {rate} Hz is not supported (TrueHD carries 6.1, 7.0 and 7.1 up to 96000 Hz)",
                    layout.name()
                )
            );
        }
    }
    // Eight channels of full-scale noise at 96 kHz are 18.4 Mbit/s, more
    // than TrueHD carries, for as long as the noise lasts.
    let error = refusal(Config::new(Layout::Surround71, 96_000, 24), &signal(Signal::Noise, 192_000, 8, 24, 5));
    assert!(matches!(error, thdenc::Error::DataRateTooHigh { .. }), "{error:?}");
}

#[test]
fn other_configurations_are_refused_with_a_reason() {
    for rate in [0, 8_000, 22_050, 32_000, 64_000, 384_000] {
        let error = Encoder::new(Config::new(Layout::Stereo, rate, 24), Cursor::new(Vec::new())).err().unwrap();
        assert!(matches!(error, thdenc::Error::UnsupportedSampleRate(r) if r == rate), "{error:?}");
        assert!(error.to_string().contains("44100, 48000, 88200, 96000, 176400 and 192000 Hz"));
    }
    for bits in [0, 8, 15, 25, 32] {
        let error = Encoder::new(Config::new(Layout::Stereo, 48_000, bits), Cursor::new(Vec::new())).err().unwrap();
        assert!(matches!(error, thdenc::Error::UnsupportedBitDepth(b) if b == bits), "{error:?}");
    }
    let mut enc = Encoder::new(Config::new(Layout::Surround61, 48_000, 20), Cursor::new(Vec::new())).unwrap();
    assert!(matches!(enc.write(&[0; 13]), Err(thdenc::Error::PartialFrame { samples: 13, channels: 7 })));
    // A call refused for its input takes nothing from it, and the encoder
    // goes on.
    enc.write(&[0; 7]).unwrap();
    assert_eq!(enc.finish().unwrap().frames, 1);
    let mut enc = Encoder::new(Config::new(Layout::Surround40, 48_000, 16), Cursor::new(Vec::new())).unwrap();
    let error = enc.write(&[0, 0, 32_768, 0]).unwrap_err();
    assert!(matches!(error, thdenc::Error::SampleOutOfRange { value: 32_768, bit_depth: 16 }), "{error:?}");
    let enc = Encoder::new(Config::new(Layout::QuadLfe, 48_000, 24), Cursor::new(Vec::new())).unwrap();
    assert!(matches!(enc.finish(), Err(thdenc::Error::NoAudio)));
}

#[test]
fn channel_masks_find_their_layout() {
    for layout in LAYOUTS {
        assert_eq!(Layout::from_channel_mask(layout.channel_mask()).unwrap(), layout);
        assert_eq!(layout.channel_mask().count_ones() as usize, layout.channels(), "{layout:?}");
    }
    // The back pair stands in for the side pair where the order is the same.
    for (mask, layout) in
        [(0x33, Layout::Quad), (0x3B, Layout::QuadLfe), (0x37, Layout::Surround50), (0x3F, Layout::Surround51)]
    {
        assert_eq!(Layout::from_channel_mask(mask).unwrap(), layout, "{mask:#x}");
    }
    // Heights, wides, front centres, the back pair beside a back centre
    // (another order), a back centre without left and right, two LFEs.
    for mask in [0, 0x1_003F, 0x63F | 0xC0, 0x13F, 0x137, 0x103, 0x104, 0x7FF, 0x8000_0003] {
        let error = Layout::from_channel_mask(mask).unwrap_err();
        assert!(matches!(error, thdenc::Error::UnsupportedChannelMask(m) if m == mask), "{mask:#x}");
        assert!(error.to_string().starts_with("channel layout "), "{error}");
    }
    assert_eq!(
        Layout::from_channel_mask(0x13F).unwrap_err().to_string(),
        "channel layout FL+FR+FC+LFE+BL+BR+BC is not supported (TrueHD carries mono, stereo, 2.1, 3.0, 3.1, \
         4.0 (L R C Cs), 4.1, quad, quad + LFE, 5.0, 5.1, 6.0, 6.1, 7.0 and 7.1)"
    );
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
                        judge(&format!("{what}, IIR {iir}"), &stream, &samples, layout, bits);
                        sizes.push(stream.len());
                    }
                    // Well below the input: tones to under a third of it, or
                    // under 40 % in the folded layouts with fewer channels
                    // besides the two front sums, each of which carries four
                    // to eight of the tones (3.0 to 6.1: 31 to 37 %).
                    let pcm = samples.len() * usize::from(bits) / 8;
                    let tones = if layout.channels() <= 2 || [Layout::Surround51, Layout::Surround71].contains(&layout)
                    {
                        pcm / 3
                    } else {
                        pcm * 2 / 5
                    };
                    let limit = if matches!(kind, Signal::Tones) { tones } else { pcm * 3 / 4 };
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
            judge(&what, &stream, &samples, layout, bits);
            // Mono, stereo and 2.1 store the square itself: most of what is
            // left is the framing of 600 access units. A fold stores sums of
            // full-scale squares, staircases that cost about 13 bits a sample
            // in each front sum whatever the layout; with few channels
            // besides the fronts that is up to 47 % of the PCM (3.0 and 6.0,
            // `docs/research/step7-layouts-and-rates.md`).
            let pcm = samples.len() * usize::from(bits) / 8;
            let limit = if layout.channels() <= 2 || layout == Layout::Surround21 { pcm / 3 } else { pcm / 2 };
            assert!(stream.len() < limit, "{what}: {} bytes for {pcm} of PCM", stream.len());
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
                judge(&what, &stream, &samples, layout, bits);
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
        (Layout::Surround21, 24),
        (Layout::Surround41, 20),
        (Layout::Surround51, 24),
        (Layout::Surround51, 16),
        (Layout::Surround61, 24),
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
            let md5 = pcm_md5(&samples[k * 128 * au * channels..], layout, bits);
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

/// One random configuration and input, encoded in random pieces and judged.
/// Returns what was run, for the log.
fn random_case(rng: &mut Rng, longest: usize) -> String {
    let pick = |rng: &mut Rng, n: usize| (rng.next() % n as u64) as usize;
    let layout = LAYOUTS[pick(rng, LAYOUTS.len())];
    let rates: Vec<u32> = rates_of(layout).collect();
    let rate = rates[pick(rng, rates.len())];
    let bits = 16 + pick(rng, 9) as u8;
    let kinds = [
        Signal::Noise,
        Signal::Extremes,
        Signal::Silence,
        Signal::Burst,
        Signal::Tones,
        Signal::Music,
        Signal::Square,
        Signal::Alike,
    ];
    let mut kind = kinds[pick(rng, kinds.len())];
    // Noise near or above 18 Mbit/s is refused when it lasts; keep it quiet.
    let mut level = bits - pick(rng, 5).min(usize::from(bits - 16)) as u8;
    if tight(layout, rate) && matches!(kind, Signal::Noise | Signal::Burst | Signal::Extremes | Signal::Square) {
        (kind, level) = (Signal::Tones, 16);
    }
    let frames = 1 + pick(rng, longest);
    let seed = rng.next();
    let samples = signal(kind, frames, layout.channels(), level, seed);
    let mut config = Config::new(layout, rate, bits);
    config.iir_prediction = rng.next() % 4 != 0;
    config.decorrelation = rng.next() % 4 != 0;
    config.threads = 1 + pick(rng, 4);
    let what = format!(
        "{layout:?} {rate} Hz {bits}-bit {kind:?} at {level} bits, {frames} frames, seed {seed:#x}, \
         IIR {}, decorrelation {}, {} threads",
        config.iir_prediction, config.decorrelation, config.threads
    );
    let mut out = Cursor::new(Vec::new());
    let mut enc = Encoder::new(config, &mut out).unwrap();
    let channels = layout.channels();
    let mut done = 0;
    while done < frames {
        let n = (1 + pick(rng, 5000)).min(frames - done);
        enc.write(&samples[done * channels..(done + n) * channels]).unwrap();
        done += n;
    }
    let summary = enc.finish().unwrap();
    assert_eq!(summary.frames, frames as u64, "{what}");
    judge(&what, &out.into_inner(), &samples, layout, bits);
    what
}

#[test]
fn random_configurations_come_back() {
    // Every layout, rate, bit depth from 16 to 24, signal, length, setting
    // and way of cutting the input into calls, drawn at random but the same
    // on every run.
    let mut rng = Rng(0x7E57_0007);
    for _ in 0..120 {
        random_case(&mut rng, 3 * 128 * 80);
    }
}

/// The same for as long as `THDENC_SOAK_SECONDS` says (default 600), with
/// inputs up to a minute long and a new seed every run unless
/// `THDENC_SOAK_SEED` gives one. CI runs it with "Run workflow" and long=true.
#[test]
#[ignore]
fn soak() {
    let seconds: u64 = std::env::var("THDENC_SOAK_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(600);
    let seed = std::env::var("THDENC_SOAK_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or_else(|| {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64
    });
    eprintln!("soak: seed {seed} for {seconds} s");
    let mut rng = Rng(seed);
    let start = std::time::Instant::now();
    let mut cases = 0;
    while start.elapsed().as_secs() < seconds {
        let what = random_case(&mut rng, 48_000 * 60);
        cases += 1;
        eprintln!("soak {cases}: {what}");
    }
    eprintln!("soak: {cases} cases in {} s, every one PASS and bit for bit", start.elapsed().as_secs());
}
