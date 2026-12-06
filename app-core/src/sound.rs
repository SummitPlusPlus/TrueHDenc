//! The sound check of a lossy (E-AC-3 or AC-3) track: the track decoded from
//! the new file against the PCM that went into the encoder.
//!
//! A lossy copy can't decode to the source's samples, so the bit-for-bit
//! check of TrueHD and FLAC copies can't be used. What this check proves is
//! that the track is the source's audio, in the right place and on the right
//! speakers, coded the way a working encoder codes it:
//!
//! - **Length:** the same number of samples, within one coded frame.
//! - **Delay:** the decoded track lines up with the source within 1 ms
//!   (cross-correlation of the louder seconds, ±10 ms searched).
//! - **Channels:** no channel that has sound in the source is silent in the
//!   copy, and no other channel of the copy matches a source channel much
//!   better than its own (catches swapped channels).
//! - **Every second with sound** at least [`MIN_WINDOW_SNR_DB`] waveform SNR,
//!   measured below 8 kHz (the LFE channel below 120 Hz, the band the format
//!   carries for it).
//!
//! Why 10 dB below 8 kHz, and not 20 dB over the whole band
//! (`docs/research/app-020-add-or-replace.md` §3): on film audio the worst
//! second measures 25 to 36 dB, but on the hardest material there is
//! (uncorrelated noise in every channel) a working encoder only reaches
//! 11 dB full band, and 14 to 16 dB below 8 kHz, at 640 kbit/s. A shifted,
//! swapped, garbled or missing second measures 0 dB or less. 10 dB keeps every
//! good track and still stops every broken one.

/// The least SNR a second with sound may have, in dB (below 8 kHz).
pub(crate) const MIN_WINDOW_SNR_DB: f64 = 10.0;

/// The most the copy may be early or late, in seconds.
const MAX_DELAY: f64 = 0.001;
/// How far the delay is searched, in seconds.
const DELAY_SEARCH: f64 = 0.010;
/// A second counts as "with sound" from this level (RMS of all channels).
const SOUND_DBFS: f64 = -60.0;
/// A channel counts as having sound from this level (RMS over the track).
const CHANNEL_SOUND_DBFS: f64 = -60.0;
/// Seconds used to measure the delay: the first ones this loud.
const DELAY_DBFS: f64 = -40.0;
const DELAY_WINDOWS: usize = 5;

const FULL: f64 = 2147483648.0;

/// What the check found.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SoundReport {
    /// Seconds compared (with sound).
    pub windows: usize,
    /// SNR of the worst and the median second with sound, in dB.
    pub worst_db: Option<f64>,
    pub median_db: Option<f64>,
    /// Where the worst second starts, in seconds.
    pub worst_at: f64,
    /// Measured delay of the copy, in seconds (positive: late).
    pub delay: Option<f64>,
    pub reference_frames: u64,
    pub decoded_frames: u64,
}

/// A second-order section (RBJ low-pass), run on f64 samples.
#[derive(Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn low_pass(rate: f64, cutoff: f64, q: f64) -> Biquad {
        let w = 2.0 * std::f64::consts::PI * cutoff.min(rate * 0.45) / rate;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        let a0 = 1.0 + alpha;
        Biquad {
            b0: (1.0 - c) / 2.0 / a0,
            b1: (1.0 - c) / a0,
            b2: (1.0 - c) / 2.0 / a0,
            a1: -2.0 * c / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn run(&mut self, x: f64) -> f64 {
        // Transposed direct form II.
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// A fourth-order Butterworth low-pass: two sections.
#[derive(Clone, Copy)]
struct LowPass([Biquad; 2]);

impl LowPass {
    fn new(rate: f64, cutoff: f64) -> LowPass {
        LowPass([Biquad::low_pass(rate, cutoff, 0.541_196_1), Biquad::low_pass(rate, cutoff, 1.306_563)])
    }

    #[inline]
    fn run(&mut self, x: f64) -> f64 {
        let y = self.0[0].run(x);
        self.0[1].run(y)
    }
}

/// Compares two streams of interleaved 32-bit samples, fed in pieces.
pub(crate) struct SoundCheck {
    channels: usize,
    rate: usize,
    /// Leading sample frames not compared (the encoder's start-up, which the
    /// engine fills with the source's first frames left out, see `engine.rs`).
    skip: u64,
    frame_tolerance: u64,
    lfe: Option<usize>,
    names: Vec<String>,
    // Filters for the reference and for the difference, per channel.
    lp_ref: Vec<LowPass>,
    lp_err: Vec<LowPass>,
    // The second being filled.
    win_sig: f64,
    win_err: f64,
    win_raw: f64,
    win_len: usize,
    win_start: u64,
    mono_ref: Vec<f64>,
    mono_dec: Vec<f64>,
    // Results so far.
    snrs: Vec<(f64, u64)>,
    lags: Vec<f64>,
    // Whole-track sums per channel, and of each source channel against each
    // copy channel (every fourth frame).
    ref_energy: Vec<f64>,
    dec_energy: Vec<f64>,
    cross: Vec<f64>,
    ref_sub: Vec<f64>,
    dec_sub: Vec<f64>,
    position: u64,
    reference_frames: u64,
    decoded_frames: u64,
}

impl SoundCheck {
    /// `channels` FFmpeg channel names in decoded order ("FL", "LFE"...).
    pub(crate) fn new(names: &[&str], rate: u32, skip: u64, frame_tolerance: u64) -> SoundCheck {
        let channels = names.len();
        let rate_f = f64::from(rate);
        let lfe = names.iter().position(|n| *n == "LFE");
        let lp = |c: usize| LowPass::new(rate_f, if Some(c) == lfe { 120.0 } else { 8000.0 });
        SoundCheck {
            channels,
            rate: rate as usize,
            skip,
            frame_tolerance,
            lfe,
            names: names.iter().map(|n| (*n).to_string()).collect(),
            lp_ref: (0..channels).map(lp).collect(),
            lp_err: (0..channels).map(lp).collect(),
            win_sig: 0.0,
            win_err: 0.0,
            win_raw: 0.0,
            win_len: 0,
            win_start: skip,
            mono_ref: Vec::with_capacity(rate as usize),
            mono_dec: Vec::with_capacity(rate as usize),
            snrs: Vec::new(),
            lags: Vec::new(),
            ref_energy: vec![0.0; channels],
            dec_energy: vec![0.0; channels],
            cross: vec![0.0; channels * channels],
            ref_sub: vec![0.0; channels],
            dec_sub: vec![0.0; channels],
            position: 0,
            reference_frames: 0,
            decoded_frames: 0,
        }
    }

    /// Counts frames of each stream (both must be counted in full, also past
    /// the end of the other).
    pub(crate) fn count(&mut self, reference_frames: u64, decoded_frames: u64) {
        self.reference_frames += reference_frames;
        self.decoded_frames += decoded_frames;
    }

    /// Compares the next frames that both streams have, interleaved.
    pub(crate) fn push(&mut self, reference: &[i32], decoded: &[i32]) {
        let ch = self.channels;
        let frames = reference.len().min(decoded.len()) / ch;
        for f in 0..frames {
            let r = &reference[f * ch..(f + 1) * ch];
            let d = &decoded[f * ch..(f + 1) * ch];
            let pos = self.position;
            self.position += 1;
            if pos < self.skip {
                continue;
            }
            let mut mr = 0.0;
            let mut md = 0.0;
            for c in 0..ch {
                let x = f64::from(r[c]) / FULL;
                let y = f64::from(d[c]) / FULL;
                let xl = self.lp_ref[c].run(x);
                let el = self.lp_err[c].run(x - y);
                self.win_sig += xl * xl;
                self.win_err += el * el;
                self.win_raw += x * x;
                self.ref_energy[c] += x * x;
                self.dec_energy[c] += y * y;
                if Some(c) != self.lfe {
                    mr += x;
                    md += y;
                }
                self.ref_sub[c] = x;
                self.dec_sub[c] = y;
            }
            if pos % 4 == 0 {
                for i in 0..ch {
                    let xi = self.ref_sub[i];
                    for j in 0..ch {
                        self.cross[i * ch + j] += xi * self.dec_sub[j];
                    }
                }
            }
            self.mono_ref.push(mr);
            self.mono_dec.push(md);
            self.win_len += 1;
            if self.win_len == self.rate {
                self.close_window();
            }
        }
    }

    fn close_window(&mut self) {
        let n = self.win_len as f64 * self.channels as f64;
        let rms_db = 10.0 * (self.win_raw / n).max(1e-30).log10();
        if rms_db >= SOUND_DBFS && self.win_sig > 0.0 {
            let snr = 10.0 * (self.win_sig / self.win_err.max(1e-30)).log10();
            self.snrs.push((snr, self.win_start));
            if rms_db >= DELAY_DBFS && self.lags.len() < DELAY_WINDOWS {
                if let Some(lag) = best_lag(&self.mono_ref, &self.mono_dec, (DELAY_SEARCH * self.rate as f64) as usize)
                {
                    self.lags.push(lag as f64 / self.rate as f64);
                }
            }
        }
        self.win_start += self.win_len as u64;
        self.win_sig = 0.0;
        self.win_err = 0.0;
        self.win_raw = 0.0;
        self.win_len = 0;
        self.mono_ref.clear();
        self.mono_dec.clear();
    }

    /// The verdict: the report, or what is wrong in words.
    pub(crate) fn finish(mut self) -> Result<SoundReport, (String, SoundReport)> {
        // A last part of at least half a second counts as a second.
        if self.win_len >= self.rate / 2 {
            self.close_window();
        }
        let mut sorted: Vec<f64> = self.snrs.iter().map(|s| s.0).collect();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let worst = self.snrs.iter().copied().min_by(|a, b| a.0.total_cmp(&b.0));
        let mut lags = self.lags.clone();
        lags.sort_by(|a, b| a.total_cmp(b));
        let report = SoundReport {
            windows: self.snrs.len(),
            worst_db: worst.map(|w| w.0),
            median_db: sorted.get(sorted.len() / 2).copied(),
            worst_at: worst.map_or(0.0, |w| w.1 as f64 / self.rate as f64),
            delay: lags.get(lags.len() / 2).copied(),
            reference_frames: self.reference_frames,
            decoded_frames: self.decoded_frames,
        };
        let fail = |m: String| Err((m, report.clone()));
        let (r, d) = (self.reference_frames, self.decoded_frames);
        if r.abs_diff(d) > self.frame_tolerance {
            return fail(format!("has {d} samples per channel instead of {r}"));
        }
        if let Some(delay) = report.delay {
            if delay.abs() > MAX_DELAY {
                return fail(format!(
                    "is {:.1} ms {}",
                    delay.abs() * 1000.0,
                    if delay > 0.0 { "late" } else { "early" }
                ));
            }
        }
        let ch = self.channels;
        let total = (self.position.saturating_sub(self.skip)).max(1) as f64;
        let sub = (total / 4.0).max(1.0);
        for i in 0..ch {
            let ref_db = 10.0 * (self.ref_energy[i] / total).max(1e-30).log10();
            if ref_db < CHANNEL_SOUND_DBFS {
                continue;
            }
            let name = &self.names[i];
            if self.dec_energy[i] < self.ref_energy[i] * 0.01 {
                return fail(format!("is silent in channel {name}"));
            }
            // Error energy of source channel i against copy channel j, on
            // every fourth frame: |r_i|² + |d_j|² − 2·r_i·d_j.
            let err = |j: usize| (self.ref_energy[i] + self.dec_energy[j]) / total * sub - 2.0 * self.cross[i * ch + j];
            let own = err(i);
            if let Some(j) = (0..ch).filter(|&j| j != i).find(|&j| err(j) < own / 2.0) {
                return fail(format!("has channel {name} where {} should be", self.names[j]));
            }
        }
        if let Some((snr, at)) = worst {
            if snr < MIN_WINDOW_SNR_DB {
                let at = at as f64 / self.rate as f64;
                return fail(format!(
                    "doesn't sound like the source at {} ({snr:.1} dB, at least {MIN_WINDOW_SNR_DB:.0} dB needed)",
                    crate::error::clock(at)
                ));
            }
        }
        Ok(report)
    }
}

/// The lag (in samples, positive: `decoded` late) at which the two signals
/// match best, searched within ±`max`; `None` if the window is too short.
fn best_lag(reference: &[f64], decoded: &[f64], max: usize) -> Option<i64> {
    let n = reference.len().min(decoded.len());
    if n <= 4 * max + 16 {
        return None;
    }
    let inner = max..n - max;
    let ref_energy: f64 = reference[inner.clone()].iter().map(|x| x * x).sum();
    if ref_energy <= 0.0 {
        return None;
    }
    let mut best = (f64::MIN, 0i64);
    for lag in -(max as i64)..=(max as i64) {
        let mut dot = 0.0;
        let mut dec_energy = 0.0;
        for k in inner.clone() {
            let y = decoded[(k as i64 + lag) as usize];
            dot += reference[k] * y;
            dec_energy += y * y;
        }
        let c = if dec_energy > 0.0 { dot / (ref_energy * dec_energy).sqrt() } else { 0.0 };
        if c > best.0 {
            best = (c, lag);
        }
    }
    Some(best.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// A few seconds of a different tone mix in each channel, with some noise.
    fn source(channels: usize, seconds: f64) -> Vec<i32> {
        let frames = (seconds * f64::from(RATE)) as usize;
        let mut seed = 7u32;
        let mut v = Vec::with_capacity(frames * channels);
        for i in 0..frames {
            let t = i as f64 / f64::from(RATE);
            for c in 0..channels {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = f64::from((seed >> 8) as i32 >> 8) / 32768.0 / 32768.0 * 0.05;
                let f = if c == 3 { 50.0 } else { 220.0 * (c as f64 + 1.0) * 1.13 };
                let x = 0.3 * (2.0 * std::f64::consts::PI * f * t).sin()
                    + 0.1 * (2.0 * std::f64::consts::PI * f * 2.7 * t).sin()
                    + noise;
                v.push((x * FULL) as i32);
            }
        }
        v
    }

    const NAMES: [&str; 6] = ["FL", "FR", "FC", "LFE", "SL", "SR"];

    fn check(reference: &[i32], decoded: &[i32]) -> Result<SoundReport, (String, SoundReport)> {
        let mut s = SoundCheck::new(&NAMES, RATE, 256, 1536);
        for (r, d) in reference.chunks(6 * 4000).zip(decoded.chunks(6 * 4000)) {
            s.push(r, d);
        }
        s.count((reference.len() / 6) as u64, (decoded.len() / 6) as u64);
        s.finish()
    }

    /// The copy as a lossy coder might give it: the source plus noise 30 dB down.
    fn coded(reference: &[i32]) -> Vec<i32> {
        let mut seed = 99u32;
        reference
            .iter()
            .map(|&x| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let n = f64::from((seed >> 8) as i32 >> 8) / 32768.0 / 32768.0;
                (f64::from(x) * (1.0 + 0.02 * n)) as i32
            })
            .collect()
    }

    #[test]
    fn a_good_copy_passes() {
        let r = source(6, 4.0);
        let report = check(&r, &coded(&r)).unwrap();
        assert_eq!(report.windows, 4);
        assert!(report.worst_db.unwrap() > 25.0, "{report:?}");
        assert_eq!(report.delay, Some(0.0));
    }

    #[test]
    fn a_shifted_copy_fails() {
        let r = source(6, 4.0);
        // 2 ms late.
        let mut d = vec![0i32; 96 * 6];
        d.extend_from_slice(&r[..r.len() - 96 * 6]);
        let (why, report) = check(&r, &d).unwrap_err();
        assert!(why.contains("ms late"), "{why}");
        assert!((report.delay.unwrap() - 0.002).abs() < 1e-9);
    }

    #[test]
    fn swapped_channels_fail() {
        let r = source(6, 3.0);
        let mut d = r.clone();
        for f in d.chunks_mut(6) {
            f.swap(4, 5);
        }
        let (why, _) = check(&r, &d).unwrap_err();
        assert!(why.contains("channel SL where SR should be"), "{why}");
    }

    #[test]
    fn a_silent_channel_fails() {
        let r = source(6, 3.0);
        let mut d = r.clone();
        for f in d.chunks_mut(6) {
            f[2] = 0;
        }
        let (why, _) = check(&r, &d).unwrap_err();
        assert!(why.contains("silent in channel FC"), "{why}");
    }

    #[test]
    fn a_broken_second_fails() {
        let r = source(6, 5.0);
        let mut d = r.clone();
        // The third second replaced with another part of the track.
        let s = 2 * RATE as usize * 6;
        let other: Vec<i32> = r[s + 7_000 * 6..s + 7_000 * 6 + RATE as usize * 6].to_vec();
        d[s..s + RATE as usize * 6].copy_from_slice(&other);
        let (why, report) = check(&r, &d).unwrap_err();
        assert!(why.starts_with("doesn't sound like the source at 0:00:02"), "{why}");
        assert!(report.worst_db.unwrap() < 3.0);
    }

    #[test]
    fn a_short_copy_fails_and_one_frame_is_fine() {
        let r = source(6, 3.0);
        let d = r[..r.len() - 2000 * 6].to_vec();
        let (why, _) = check(&r, &d).unwrap_err();
        assert!(why.starts_with("has 142000 samples per channel"), "{why}");
        let mut d = r.clone();
        d.extend(std::iter::repeat_n(0, 1536 * 6));
        check(&r, &d).unwrap();
    }

    #[test]
    fn identical_channels_are_not_called_swapped() {
        // L and R the same (a mono mix): either copy channel matches.
        let mut r = source(6, 3.0);
        for f in r.chunks_mut(6) {
            f[1] = f[0];
        }
        check(&r, &coded(&r)).unwrap();
    }

    #[test]
    fn lfe_is_compared_below_120_hz() {
        // The source's LFE also has a 440 Hz tone, which the encoder cuts
        // (it carries the LFE up to 120 Hz): still fine.
        let mut r = source(6, 3.0);
        let d = coded(&r);
        for (i, f) in r.chunks_mut(6).enumerate() {
            let t = i as f64 / f64::from(RATE);
            f[3] = f[3] / 2 + (0.2 * (2.0 * std::f64::consts::PI * 440.0 * t).sin() * FULL) as i32;
        }
        let mut d = d;
        for (i, f) in d.chunks_mut(6).enumerate() {
            f[3] /= 2;
            let _ = i;
        }
        check(&r, &d).unwrap();
    }

    #[test]
    fn silence_has_nothing_to_compare() {
        let r = vec![0i32; 6 * 48_000 * 2];
        let report = check(&r, &r).unwrap();
        assert_eq!((report.windows, report.worst_db, report.delay), (0, None, None));
    }
}
