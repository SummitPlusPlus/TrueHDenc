//! When each access unit arrives at the decoder: Dolby's arrival schedule,
//! the peak data rate it is held to, and the decoder buffer model
//! (Dolby 2018, §2.6 and §2.7; `docs/research/step6-timing-and-buffers.md`).
//!
//! An access unit enters the decoder's FIFO at its `input_timing` and leaves
//! it when its frame is played. Dolby's encoder sends every unit as late as
//! two limits allow (measured on 71,935 of 71,935 units of both Dolby
//! references, `docs/research/strict-checker.md` §1):
//!
//! ```text
//! input_timing[n] = min(output_time[n] − one frame,
//!                       input_timing[n+1] − ceil(words[n] × 256 / peak_data_rate))
//! ```
//!
//! So the schedule runs backwards from the end of the stream, and is known
//! only once the last unit is: the encoder writes every unit with the plain
//! "one frame early" time and corrects the units that have to arrive earlier
//! when it finishes (the two phases of the plan).
//!
//! `peak_data_rate` is chosen as the lowest that keeps every unit's FIFO delay
//! within 75 ms and every decoder's FIFO within its size. That Dolby's
//! encoder chooses it this way is a claim of Swift_TrueHD's that our clips
//! cannot confirm (they are excerpts); it is the unconfirmed part of the
//! schedule.
//!
//! One addition to Dolby's rule: two units never arrive less than a quarter
//! frame apart. truehdd's verifier asks for that (TimingTooShort), and
//! Dolby's rule alone breaks it where a very small unit (digital silence)
//! comes right before units that are held back. Dolby's references never
//! come near it, so on them the two rules are the same.

use crate::format::Format;
use crate::Error;

/// Longest a unit may wait in the FIFO: 75 ms (truehdd's LatencyTooHigh, the
/// AES paper of 1999).
const MAX_DELAY_MS: usize = 75;

/// FIFO sizes of the 2ch, 6ch and 8ch decoder (truehdd, utils/fifo.rs; the
/// 120,000 bytes are Dolby 2018, §2.7).
pub(crate) const FIFO_LIMITS: [u32; 3] = [30_000, 90_000, 120_000];

/// What the decoders of one presentation need, as [`Schedule::solve`] found
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct DecoderBuffer {
    /// Channels of the decoder: 2, 6 or 8.
    pub channels: u8,
    /// Most bytes its FIFO holds at any time.
    pub bytes: u32,
    /// What its FIFO may hold.
    pub limit: u32,
}

/// The finished schedule.
#[derive(Debug, Clone)]
pub(crate) struct Solved {
    pub peak_data_rate: u32,
    /// Longest FIFO delay of any unit, in samples.
    pub max_delay: u32,
    pub buffers: Vec<DecoderBuffer>,
    /// Units whose `input_timing` differs from "one frame early".
    pub held_back: u64,
}

/// The sizes of every access unit written so far.
pub(crate) struct Schedule {
    spa: i64,
    max_delay: i64,
    /// The delay the peak rate is chosen for: 75 ms unless the caller asked
    /// for less ([`crate::Config::max_fifo_delay_ms`]).
    target_delay: i64,
    peak_limit: u32,
    /// Shortest step between two arrivals.
    min_gap: i64,
    /// Presentations with a decoder of their own: presentation k decodes
    /// substreams 0 to k.
    presentations: usize,
    /// Per unit and presentation, the 16-bit words a decoder of that
    /// presentation reads; the last one is the whole unit.
    words: Vec<u16>,
    /// Per unit, its first byte (check nibble and the top of the length).
    first_byte: Vec<u8>,
    /// Largest FIFO excess over one frame that any run of units ending at
    /// the previous unit needs at the peak limit; see [`Schedule::push`].
    run: i64,
}

impl Schedule {
    #[cfg(test)]
    pub fn new(format: &Format) -> Self {
        Self::with_target(format, MAX_DELAY_MS as u32)
    }

    /// A schedule whose peak rate is the lowest that keeps every unit within
    /// `target_ms` (1 to 75) of the FIFO, if TrueHD's highest rate allows
    /// that, and within 75 ms otherwise.
    pub fn with_target(format: &Format, target_ms: u32) -> Self {
        let samples = |ms: usize| (format.sample_rate as usize * ms).div_ceil(1000) as i64;
        let max_delay = samples(MAX_DELAY_MS);
        Self {
            spa: format.samples_per_au as i64,
            max_delay,
            target_delay: samples(target_ms.clamp(1, MAX_DELAY_MS as u32) as usize).max(format.samples_per_au as i64),
            peak_limit: format.peak_limit,
            min_gap: format.samples_per_au as i64 / 4,
            presentations: format.substreams,
            words: Vec::new(),
            first_byte: Vec::new(),
            run: 0,
        }
    }

    pub fn units(&self) -> usize {
        self.first_byte.len()
    }

    /// Time a unit of `words` takes to arrive at `peak`.
    fn duration(&self, words: u16, peak: u32) -> i64 {
        ((i64::from(words) * 256 + i64::from(peak) - 1) / i64::from(peak)).max(self.min_gap)
    }

    /// Record the next unit: its first byte and the words each presentation's
    /// decoder reads of it.
    ///
    /// Fails as soon as the audio cannot be delivered even at the highest rate
    /// TrueHD allows. Then the delays the backward schedule gives grow past
    /// 75 ms: the delay of unit n is one frame plus the largest sum of
    /// (time to arrive − one frame) over the runs of units that start at n,
    /// and a run is known to be in the schedule once the unit after it is
    /// (the last unit always arrives one frame early).
    pub fn push(&mut self, first_byte: u8, words: &[u16]) -> Result<(), Error> {
        debug_assert_eq!(words.len(), self.presentations);
        if let Some(&previous) = self.words.last() {
            self.run = self.run.max(0) + self.duration(previous, self.peak_limit) - self.spa;
            if self.run > self.max_delay - self.spa {
                return Err(Error::DataRateTooHigh { access_unit: self.units() as u64 - 1 });
            }
        }
        self.first_byte.push(first_byte);
        self.words.extend_from_slice(words);
        Ok(())
    }

    fn total(&self, unit: usize) -> u16 {
        self.words[unit * self.presentations + self.presentations - 1]
    }

    /// FIFO delay of every unit at `peak` into `out`; false where one exceeds
    /// `limit` samples.
    fn delays(&self, peak: u32, limit: i64, out: &mut Vec<u16>) -> bool {
        let n = self.units();
        out.clear();
        out.resize(n, self.spa as u16);
        // The last unit has no successor, and Dolby's rate limit exempts it
        // (2018, §2.7). truehdd's verifier still asks that it arrive at the
        // peak rate within its own delay (DurationExceedsLatency), so it
        // arrives one frame early or, if it is larger than that allows, as
        // much earlier as it needs.
        let last = (i64::from(self.total(n - 1)) * 256 + i64::from(peak) - 1) / i64::from(peak);
        let mut delay = self.spa.max(last);
        if delay > limit {
            return false;
        }
        out[n - 1] = delay as u16;
        for unit in (0..n - 1).rev() {
            delay = self.spa.max(delay - self.spa + self.duration(self.total(unit), peak));
            if delay > limit {
                return false;
            }
            out[unit] = delay as u16;
        }
        true
    }

    /// Most bytes the FIFO of presentation `p` holds, with the delays given.
    /// A unit counts from its arrival until one frame after its output time,
    /// as truehdd's verifier counts it.
    fn fifo(&self, p: usize, delays: &[u16]) -> u32 {
        let bytes = |unit: usize| u32::from(self.words[unit * self.presentations + p]) * 2;
        let (mut head, mut depth, mut most) = (0usize, 0u32, 0u32);
        for (unit, &delay) in delays.iter().enumerate() {
            depth += bytes(unit);
            let arrival = unit as i64 * self.spa - i64::from(delay);
            while head < unit && (head as i64 + 1) * self.spa < arrival {
                depth -= bytes(head);
                head += 1;
            }
            most = most.max(depth);
        }
        most
    }

    /// Presentation `p` (substreams 0 to p) is decoded by a 2ch, 6ch or 8ch
    /// decoder for p = 0, 1, 2; in mono and stereo the 2ch decoder is the
    /// only one, in 5.1 the 8ch decoder decodes what the 6ch one does.
    fn fits(&self, peak: u32, limit: i64, delays: &mut Vec<u16>) -> bool {
        self.delays(peak, limit, delays) && (0..self.presentations).all(|p| self.fifo(p, delays) <= FIFO_LIMITS[p])
    }

    /// Choose the peak rate and the arrival of every unit.
    pub fn solve(&self) -> Result<(Solved, Vec<u16>), Error> {
        let mut delays = Vec::with_capacity(self.units());
        // No unit takes more than two frames to arrive. In Dolby's streams
        // none takes more than 1.85 (`strict-checker.md` §1), and FFmpeg's
        // MAT packer warns of "unusual frame timing" from 512 samples between
        // two arrivals at 48 kHz. Only short streams, where the lowest peak
        // that fits 75 ms can be very low, ever reach this floor.
        let largest = (0..self.units()).map(|unit| self.total(unit)).max().unwrap_or(0);
        let floor = (u64::from(largest) * 256).div_ceil(2 * self.spa as u64) as u32;
        let (mut lo, mut hi) = (floor.clamp(1, self.peak_limit), self.peak_limit);
        if !self.fits(hi, self.max_delay, &mut delays) {
            return Err(self.refusal(hi, &mut delays));
        }
        // A shorter delay than 75 ms, if one was asked for and the highest
        // rate allows it.
        let limit = if self.fits(hi, self.target_delay, &mut delays) { self.target_delay } else { self.max_delay };
        // More rate never makes a unit arrive earlier, so a delay or a FIFO
        // that fits at one peak fits at every higher one.
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.fits(mid, limit, &mut delays) {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        let peak = lo;
        assert!(self.delays(peak, limit, &mut delays));
        let buffers = (0..self.presentations)
            .map(|p| DecoderBuffer { channels: [2, 6, 8][p], bytes: self.fifo(p, &delays), limit: FIFO_LIMITS[p] })
            .collect();
        let solved = Solved {
            peak_data_rate: peak,
            max_delay: u32::from(delays.iter().copied().max().unwrap_or(0)),
            buffers,
            held_back: delays.iter().filter(|&&d| i64::from(d) != self.spa).count() as u64,
        };
        Ok((solved, delays))
    }

    /// Why the stream does not fit even at the highest peak.
    fn refusal(&self, peak: u32, delays: &mut Vec<u16>) -> Error {
        if !self.delays(peak, self.max_delay, delays) {
            return Error::DataRateTooHigh { access_unit: delays.len().saturating_sub(1) as u64 };
        }
        for p in 0..self.presentations {
            let bytes = self.fifo(p, delays);
            let limit = FIFO_LIMITS[p];
            if bytes > limit {
                return Error::DecoderBufferTooSmall { channels: [2, 6, 8][p], bytes, limit };
            }
        }
        Error::DataRateTooHigh { access_unit: self.units() as u64 - 1 }
    }

    /// The four header bytes of every unit whose arrival differs from one
    /// frame early, with the stream offset of each: `(offset, bytes)`.
    /// `output_timing` of unit n is n frames (the stream starts at sample 0).
    pub fn patches<'a>(&'a self, delays: &'a [u16]) -> impl Iterator<Item = (u64, [u8; 4])> + 'a {
        let spa = self.spa;
        let mut offset = 0u64;
        (0..self.units()).filter_map(move |unit| {
            let at = offset;
            let words = self.total(unit);
            offset += u64::from(words) * 2;
            let delay = i64::from(delays[unit]);
            if delay == spa {
                return None;
            }
            let output = unit as i64 * spa;
            let (old, new) = ((output - spa) as u16, (output - delay) as u16);
            let nibbles = |t: u16| ((t >> 12) ^ (t >> 8) ^ (t >> 4) ^ t) as u8 & 0xF;
            let first = self.first_byte[unit] ^ ((nibbles(old) ^ nibbles(new)) << 4);
            Some((at, [first, words as u8, (new >> 8) as u8, new as u8]))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::Layout;

    fn stereo() -> Format {
        Format::new(Layout::Stereo, 48_000, 24).unwrap()
    }

    fn seven_one() -> Format {
        Format::new(Layout::Surround71, 48_000, 24).unwrap()
    }

    /// A 7.1 unit of `w` words, a tenth of it stereo and half of it 5.1.
    fn split(w: u16) -> [u16; 3] {
        [w / 10, w / 2, w]
    }

    /// The schedule written out forwards, as the checker reads it.
    fn arrivals(delays: &[u16], spa: i64) -> Vec<i64> {
        delays.iter().enumerate().map(|(n, &d)| n as i64 * spa - i64::from(d)).collect()
    }

    #[test]
    fn even_units_are_spread_over_the_75_ms() {
        let mut s = Schedule::new(&stereo());
        for _ in 0..1000 {
            s.push(0, &[100]).unwrap();
        }
        let (solved, delays) = s.solve().unwrap();
        // 100 × 256 / 40 = 640 would send every unit in its own frame. A
        // lower rate makes each unit take a little longer, and the delay
        // grows towards the start of the stream: 999 units may each take
        // 3560 / 999 samples more than a frame, 43 samples at 596.
        assert_eq!(solved.peak_data_rate, 596);
        assert_eq!(solved.max_delay, 43 + 999 * 3);
        assert!(delays.windows(2).all(|w| w[0] >= w[1]));
        // The last unit takes 43 samples at that rate, more than its frame,
        // so it arrives 43 samples early.
        assert_eq!(delays[999], 43);
        assert_eq!(solved.held_back, 1000);
    }

    #[test]
    fn a_burst_is_sent_ahead_at_the_peak_and_follows_dolbys_rule() {
        let mut s = Schedule::new(&seven_one());
        let sizes: Vec<u16> = (0..2000).map(|n| if (500..800).contains(&n) { 500 } else { 100 }).collect();
        for &w in &sizes {
            s.push(0, &split(w)).unwrap();
        }
        let (solved, delays) = s.solve().unwrap();
        let peak = solved.peak_data_rate;
        // The burst needs 500 × 256 / 40 = 3200 if sent in its own frames,
        // but can be spread over 75 ms (3600 samples): the 300 units may
        // each take 11 samples more than a frame, 51 samples, at
        // 500 × 256 / 51 = 2510. Neither the buffers nor the two-frame floor
        // (1600) bind.
        assert_eq!(peak, 2510);
        assert!(solved.max_delay <= 3600 && solved.max_delay > 3300, "{}", solved.max_delay);
        assert!(solved.buffers.iter().all(|b| b.bytes <= b.limit), "{:?}", solved.buffers);
        // One less and the delays no longer fit.
        assert!(!s.delays(peak - 1, s.max_delay, &mut Vec::new()));
        let its = arrivals(&delays, 40);
        for n in 0..sizes.len() - 1 {
            let dur = s.duration(sizes[n], peak);
            assert_eq!(its[n], (n as i64 * 40 - 40).min(its[n + 1] - dur), "unit {n}");
            assert!(i64::from(sizes[n]) * 256 <= (its[n + 1] - its[n]) * i64::from(peak));
        }
        assert!(solved.held_back > 200);
    }

    #[test]
    fn a_shorter_delay_target_raises_the_peak() {
        let sizes: Vec<u16> = (0..2000).map(|n| if (500..800).contains(&n) { 500 } else { 100 }).collect();
        let solve = |ms: u32| {
            let mut s = Schedule::with_target(&seven_one(), ms);
            for &w in &sizes {
                s.push(0, &split(w)).unwrap();
            }
            s.solve().unwrap().0
        };
        let (wide, narrow) = (solve(75), solve(18));
        // 18 ms is 864 samples: each burst unit may take 864 / 300 more
        // than its frame, so the peak is close to the 3200 of one frame each.
        assert!(narrow.max_delay <= 864, "{}", narrow.max_delay);
        assert!(narrow.peak_data_rate > wide.peak_data_rate && narrow.peak_data_rate <= 3200);
        assert_eq!(solve(76).peak_data_rate, wide.peak_data_rate);
        // 0 counts as 1 ms (48 samples): the burst units then arrive within
        // little more than their own frame.
        assert!(solve(0).max_delay <= 48);
    }

    #[test]
    fn no_unit_takes_more_than_two_frames() {
        // Two units: the lowest peak that fits 75 ms would be tiny, and the
        // first unit would take thousands of samples to arrive.
        let mut s = Schedule::new(&stereo());
        s.push(0, &[150]).unwrap();
        s.push(0, &[32]).unwrap();
        let (solved, delays) = s.solve().unwrap();
        assert_eq!(solved.peak_data_rate, 480);
        let its = arrivals(&delays, 40);
        assert!(its[1] - its[0] <= 80);
    }

    #[test]
    fn arrivals_stay_a_quarter_frame_apart() {
        let mut s = Schedule::new(&seven_one());
        for n in 0..400 {
            s.push(
                0,
                &split(if n < 200 {
                    20
                } else if n < 230 {
                    1200
                } else {
                    100
                }),
            )
            .unwrap();
        }
        let (_, delays) = s.solve().unwrap();
        let its = arrivals(&delays, 40);
        assert!(its.windows(2).all(|w| w[1] - w[0] >= 10));
        assert!(its.windows(2).any(|w| w[1] - w[0] == 10));
    }

    #[test]
    fn a_full_decoder_buffer_raises_the_peak() {
        // 5.1 at 192 kHz, nearly all of it in the stereo substream: the 2ch
        // decoder's 30,000 bytes bind long before the 75 ms (14,400 samples)
        // would.
        let f = Format::new(Layout::Surround51, 192_000, 24).unwrap();
        let mut s = Schedule::new(&f);
        for n in 0..3000 {
            let w: u16 = if (1000..1100).contains(&n) { 1000 } else { 100 };
            s.push(0, &[w - 10, w]).unwrap();
        }
        let (solved, delays) = s.solve().unwrap();
        assert!(solved.buffers[0].bytes <= 30_000 && solved.buffers[0].bytes > 25_000, "{:?}", solved.buffers);
        assert!(solved.max_delay < 7200, "{}", solved.max_delay);
        assert_eq!(solved.buffers[0].limit, 30_000);
        assert_eq!(solved.buffers[1].limit, 90_000);
        // At the next lower peak some buffer or delay would not fit.
        assert!(!s.fits(solved.peak_data_rate - 1, s.max_delay, &mut delays.clone()));
    }

    #[test]
    fn audio_that_cannot_be_delivered_is_refused_while_it_is_written() {
        let mut s = Schedule::new(&stereo());
        // 4000 words a frame is 25,600 per 40 samples, far above the limit of
        // 6000: the delay grows by about 130 samples a unit.
        let failed = (0..100).map(|_| s.push(0, &[4000])).position(|r| r.is_err());
        let at = failed.expect("refused");
        assert!(at > 20 && at < 40, "{at}");
    }

    #[test]
    fn patches_keep_the_check_nibble() {
        let mut s = Schedule::new(&stereo());
        let sizes = [300u16, 3000, 3000, 3000, 300, 300];
        // A header as `unit::assemble` writes it, with the plain time.
        let header = |n: usize, w: u16, t: u16| {
            let mut h = [(w >> 8) as u8, w as u8, (t >> 8) as u8, t as u8];
            let x = h.iter().fold(0u8, |x, &b| x ^ b);
            h[0] |= ((x >> 4) ^ (x & 0xF) ^ 0xF ^ (n as u8 & 0xF)) << 4;
            h
        };
        for (n, &w) in sizes.iter().enumerate() {
            s.push(header(n, w, (n as i64 * 40 - 40) as u16)[0], &[w]).unwrap();
        }
        let (_, delays) = s.solve().unwrap();
        let patches: Vec<_> = s.patches(&delays).collect();
        assert!(!patches.is_empty());
        let mut offset = 0;
        for (n, &w) in sizes.iter().enumerate() {
            if let Some((at, bytes)) = patches.iter().find(|p| p.0 == offset) {
                let t = (n as i64 * 40 - i64::from(delays[n])) as u16;
                assert_eq!(*bytes, header(n, w, t), "unit {n} at {at}");
            }
            offset += u64::from(w) * 2;
        }
    }
}
