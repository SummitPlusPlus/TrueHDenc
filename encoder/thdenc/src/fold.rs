//! The stereo fold of a 5.1 programme: what the two substreams store so that
//! a 2-channel decoder gets a real downmix and a 6-channel decoder gets every
//! input bit back.
//!
//! Substream 0 stores two channels and substream 1 the other four. A 6-channel
//! decoder runs substream 1's primitive matrices over all six stored channels;
//! a 2-channel decoder runs substream 0's over the first two alone (AES 1999,
//! §7.1 and Figure 17). So the first two stored channels are the downmix, up
//! to a gain, and substream 1's matrices undo it.
//!
//! The downmix is the same for every stream and every restart interval:
//!
//! ```text
//! Lo = g · (L + k·C + k·Ls)        k = 181/256  (0.7070, −3.01 dB)
//! Ro = g · (R + k·C + k·Rs)        g = 6786/16384 (0.41418, −7.66 dB)
//! ```
//!
//! which is the stereo downmix of ITU-R BS.775 (centre and surrounds 3 dB
//! down, no LFE), scaled so that no input can overload it: g is the largest
//! gain with 14 fractional bits for which g · (1 + 2k) stays below 1. `k` is
//! the value Dolby's own encoder writes for 0.707
//! (`docs/research/step3-surround-fold.md` §1).
//!
//! # Headroom
//!
//! The decoder's matrices are exactly invertible only when the destination's
//! own coefficient is −1, so the natural thing to store is the sum
//! `L + k·C + k·Ls` at full gain, which can reach 2.41 times full scale. A
//! stored channel has to fit 24 bits, or a block that cannot be predicted
//! could not be written at all. Two tools make room, and together they
//! always suffice:
//!
//! 1. **Unused low bits.** When every sample of the interval ends in zero bits
//!    (16-bit or 20-bit audio in the 24-bit word), the stored channels are
//!    the input shifted right, and the 6-channel decoder shifts its output
//!    back (`output_shift`). This costs nothing and is how Dolby's encoder
//!    makes room on its 20-bit reference. Two bits are enough for any input.
//! 2. **A bypassed LSB.** With no bits to spare, the fold is stored at half
//!    its size: the decoder's matrix has −2 on the stored channel, and the
//!    bit that halving drops travels in the block data, one bit per sample
//!    (the "lsb bypass" of AES 1999, Figure 16). Twice in a row gives a
//!    quarter, which holds 2.41 times full scale.
//!
//! The encoder takes the least that fits, per restart interval and per fold
//! channel. Substream 0's matrices multiply by `g` times whatever was taken
//! off, so the downmix a listener gets does not change with it.

use crate::matrix::{Matrix, UNITY};

/// Matrix channels of a 5.1 stream: L R C LFE Ls Rs, the order of the input
/// and of the 6-channel presentation (Dolby 2018, Table 7).
pub(crate) const CHANNELS: usize = 6;
const CENTRE: usize = 2;
/// Left and right: the fold channels and the surround each one takes in.
const SIDES: [(usize, usize); 2] = [(0, 4), (1, 5)];

/// Weight of the centre and of a surround in the downmix: 181/256.
const K: i32 = 11_584;
/// Gain of the whole downmix: 6786/16384.
const G: i32 = 6_786;
/// Most bits a stream is ever taken down by: 2.41 < 4.
const MAX_ATTENUATION: u32 = 2;
/// Largest quantiser step of the fold channels. The input has at least 16
/// bits, so more than 8 zero bits at the low end of an interval are an
/// accident of the signal (near silence, a few impulses, a low square wave),
/// not its precision, and the downmix is never made coarser than 16 bits.
const MAX_STEP: u32 = 8;

/// One restart interval of 5.1, folded.
pub(crate) struct Fold {
    /// What substream 0 stores: the two fold channels, interleaved.
    pub front: Vec<i32>,
    /// What substream 1 stores: C, LFE, Ls, Rs, interleaved.
    pub rest: Vec<i32>,
    /// `output_shift` of all six channels of the 6-channel presentation.
    pub shift: u32,
    /// The zero bits every stored sample still ends in after the shift. It is
    /// the quantiser step of the two fold channels: substream 0 codes them
    /// with it, and both substreams declare it for matrix channels 0 and 1,
    /// which makes a decoder clear that many low bits of what a matrix
    /// writes there. So the downmix has the precision of the input (at most
    /// 8 bits are taken, `MAX_STEP`), and no less: a step taken from the
    /// stored samples themselves could be larger by accident (a steady
    /// level, a square wave) and would then cut bits off the downmix that
    /// the audio does use.
    pub step: u32,
    /// Substream 1's matrices: they turn the stored channels back into the
    /// input (before `shift`).
    pub restore: Vec<Matrix>,
    /// Per sample period, the bypassed LSBs of `restore`'s matrices that have
    /// one, the first matrix in the highest bit. Empty when none has.
    pub bypass: Vec<u8>,
    /// Substream 0's matrices: they turn its two channels into the downmix.
    pub downmix: [Matrix; 2],
}

/// One fold channel, stored with `halvings` bypassed LSBs.
struct Side {
    stored: Vec<i32>,
    /// The bits of the matrices in `matrices` order, first in the higher bit.
    bypass: Vec<u8>,
    halvings: u32,
}

impl Fold {
    /// Fold `samples`: interleaved 5.1, 24-bit values, whole sample periods.
    pub fn new(samples: &[i32]) -> Fold {
        debug_assert!(samples.len() % CHANNELS == 0);
        // Zero bits at the low end of every sample. Silence has none to tell.
        let all = samples.iter().fold(0, |a, &s| a | s);
        let spare = if all == 0 { 0 } else { all.trailing_zeros() };

        // The smallest shift with which both sides fit; where the spare bits
        // run out, bypassed LSBs make up the rest.
        let mut shift = 0;
        let sides = loop {
            let step = (spare - shift).min(MAX_STEP);
            let most = if shift == spare.min(MAX_ATTENUATION) { MAX_ATTENUATION } else { 0 };
            let found = SIDES.map(|side| (0..=most).find_map(|h| fold_side(samples, side, shift, step, h)));
            match found {
                [Some(left), Some(right)] => break [left, right],
                _ => shift += 1,
            }
        };
        let step = (spare - shift).min(MAX_STEP);

        let mut restore = Vec::with_capacity(4);
        let mut bypass_bits = 0;
        for (&(front, surround), side) in SIDES.iter().zip(&sides) {
            match side.halvings {
                0 => restore.push(Matrix::new(front, &[(front, -UNITY), (CENTRE, -K), (surround, -K)], false)),
                1 => restore.push(Matrix::new(front, &[(front, -2 * UNITY), (CENTRE, -K), (surround, -K)], true)),
                _ => {
                    restore.push(Matrix::new(front, &[(front, -2 * UNITY), (CENTRE, K / 2), (surround, K / 2)], true));
                    restore.push(Matrix::new(front, &[(front, -2 * UNITY)], true));
                }
            }
            bypass_bits += side.halvings;
        }
        let frames = samples.len() / CHANNELS;
        let bypass = if bypass_bits == 0 {
            Vec::new()
        } else {
            // A side that is not halved has no bits.
            let bits = |side: &Side, i: usize| side.bypass.get(i).copied().unwrap_or(0);
            (0..frames).map(|i| (bits(&sides[0], i) << sides[1].halvings) | bits(&sides[1], i)).collect()
        };

        // The stored fold is the sum divided by 2^(shift + halvings), negated
        // unless it was halved twice. Substream 0 puts back the sign and
        // everything but the downmix gain.
        let downmix = [0, 1].map(|c| {
            let h = sides[c].halvings;
            let gain = G << (shift + h);
            Matrix::new(c, &[(c, if h == 2 { gain } else { -gain })], false)
        });

        let front = (0..frames).flat_map(|i| [sides[0].stored[i], sides[1].stored[i]]).collect();
        let rest = samples.chunks_exact(CHANNELS).flat_map(|f| [f[2], f[3], f[4], f[5]].map(|s| s >> shift)).collect();
        let fold = Fold { front, rest, shift, step, restore, bypass, downmix };
        debug_assert!(fold.restored() == samples, "the fold does not come back");
        fold
    }

    /// The 2-channel presentation as a decoder computes it, interleaved.
    pub fn stereo(&self) -> Vec<i32> {
        let mut out = self.front.clone();
        for row in out.chunks_exact_mut(2) {
            self.downmix[0].apply(row, self.step, 0);
            self.downmix[1].apply(row, self.step, 0);
        }
        out
    }

    /// The 6-channel presentation as a decoder computes it, interleaved.
    fn restored(&self) -> Vec<i32> {
        let lsbs: Vec<usize> = self.restore.iter().map(|m| usize::from(m.bypass)).collect();
        let total: usize = lsbs.iter().sum();
        let mut out = Vec::with_capacity(self.front.len() * 3);
        for (i, (front, rest)) in self.front.chunks_exact(2).zip(self.rest.chunks_exact(4)).enumerate() {
            let mut row = [front[0], front[1], rest[0], rest[1], rest[2], rest[3]];
            let mut left = total;
            for (m, &n) in self.restore.iter().zip(&lsbs) {
                left -= n;
                let bit = if n == 0 { 0 } else { i32::from((self.bypass[i] >> left) & 1) };
                m.apply(&mut row, self.step, bit);
            }
            out.extend(row.map(|v| v << self.shift));
        }
        out
    }
}

/// Store one side's fold with `halvings` bypassed LSBs, after taking `shift`
/// zero bits off the input. `None` when a stored sample does not fit 24 bits.
///
/// Each arm is the inverse of the decoder's matrices for it (`Fold::new`), in
/// the decoder's own arithmetic (`Matrix::apply`): products are floored after
/// 14 fractional bits, and with a quantiser step the low `step` bits of a
/// sum are cleared. A step and a bypassed LSB never meet: bits are only
/// halved away when none are spare.
fn fold_side(samples: &[i32], (front, surround): (usize, usize), shift: u32, step: u32, halvings: u32) -> Option<Side> {
    debug_assert!(halvings == 0 || step == 0);
    let frames = samples.len() / CHANNELS;
    let mask = -(1i64 << step);
    let k = i64::from(K);
    let mut stored = Vec::with_capacity(frames);
    let mut bypass = Vec::with_capacity(if halvings == 0 { 0 } else { frames });
    for frame in samples.chunks_exact(CHANNELS) {
        let [x, c, s] = [frame[front], frame[CENTRE], frame[surround]].map(|v| i64::from(v >> shift));
        let value = match halvings {
            // Decoder: x = −stored + floor(−k·c − k·s).
            0 => (((-k * c - k * s) >> 14) & mask) - x,
            // Decoder: x = −2·stored + floor(−k·c − k·s) + lsb.
            1 => {
                let t = x - ((-k * c - k * s) >> 14);
                bypass.push((t & 1) as u8);
                -(t >> 1)
            }
            // Decoder: half = −2·stored + floor(k/2·c + k/2·s) + lsb, then
            // x = −2·half + lsb. `half` is −x/2, so the fold is stored with
            // its own sign.
            _ => {
                let t = -(x >> 1) - ((k / 2 * c + k / 2 * s) >> 14);
                bypass.push((((t & 1) << 1) | (x & 1)) as u8);
                -(t >> 1)
            }
        };
        if !(-(1 << 23)..1 << 23).contains(&value) {
            return None;
        }
        stored.push(value as i32);
    }
    Some(Side { stored, bypass, halvings })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: i32 = (1 << 23) - 1;

    fn noise(frames: usize, bits: u32, seed: u64) -> Vec<i32> {
        let mut state = seed | 1;
        (0..frames * CHANNELS)
            .map(|_| {
                state ^= state >> 12;
                state ^= state << 25;
                state ^= state >> 27;
                let v = (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> (64 - bits)) as i32 - (1 << (bits - 1));
                v << (24 - bits)
            })
            .collect()
    }

    /// The downmix the module documents, in floating point.
    fn reference(samples: &[i32]) -> Vec<f64> {
        let (g, k) = (f64::from(G) / 16_384.0, f64::from(K) / 16_384.0);
        samples
            .chunks_exact(CHANNELS)
            .flat_map(|f| {
                let f = |c: usize| f64::from(f[c]);
                [g * (f(0) + k * f(2) + k * f(4)), g * (f(1) + k * f(2) + k * f(5))]
            })
            .collect()
    }

    /// Fold, check that the 6-channel presentation is the input, and return
    /// the fold with the largest distance of the stereo presentation from
    /// the reference downmix.
    fn check(samples: &[i32]) -> (Fold, f64) {
        let fold = Fold::new(samples);
        assert!(fold.restored() == samples);
        assert!(fold.restore.len() <= 4);
        assert!(fold.front.iter().all(|v| (-(1 << 23)..1 << 23).contains(v)));
        let stereo = fold.stereo();
        assert!(stereo.iter().all(|v| (-(1 << 23)..1 << 23).contains(v)), "the downmix overloads");
        let worst = stereo.iter().zip(reference(samples)).map(|(&a, b)| (f64::from(a) - b).abs()).fold(0.0, f64::max);
        (fold, worst)
    }

    #[test]
    fn quiet_audio_is_stored_at_full_gain() {
        let x: Vec<i32> = noise(4000, 24, 1).iter().map(|&s| s >> 2).collect();
        let (fold, worst) = check(&x);
        assert_eq!((fold.shift, fold.step, fold.restore.len()), (0, 0, 2));
        assert!(fold.bypass.is_empty());
        assert_eq!(fold.downmix.map(|m| m.coeffs[m.dest]), [-G, -G]);
        // Two floors: one in the fold, one in the downmix gain.
        assert!(worst < 2.0, "{worst}");
    }

    #[test]
    fn loud_24_bit_audio_is_halved_with_a_bypassed_lsb() {
        // Full-scale noise: the sum of three channels passes full scale
        // somewhere in every interval, and twice full scale now and then.
        let x = noise(4000, 24, 2);
        let (fold, worst) = check(&x);
        assert_eq!((fold.shift, fold.step), (0, 0));
        assert_eq!(fold.bypass.len(), 4000);
        assert!(fold.restore.iter().all(|m| m.bypass && m.coeffs[m.dest] == -2 * UNITY));
        assert!(worst < 4.0, "{worst}");
    }

    #[test]
    fn every_channel_at_full_scale_in_phase_still_folds() {
        for value in [FULL, -FULL - 1] {
            let mut x = vec![value; 6 * 500];
            // One odd and one even sample, so both values of each LSB occur.
            x[..6].copy_from_slice(&[value ^ 1; 6]);
            let (fold, worst) = check(&x);
            // 2.41 times full scale: a quarter, by two matrices a side.
            assert_eq!(fold.restore.len(), 4);
            assert_eq!(fold.downmix.map(|m| m.coeffs[m.dest]), [4 * G, 4 * G]);
            assert!(fold.bypass.iter().all(|&b| b < 16));
            assert!(fold.front.iter().all(|v| v.abs() > 5_000_000), "{}", fold.front[0]);
            assert!(worst < 4.0, "{worst}");
            // The downmix is just below full scale and has the input's sign.
            let top = fold.stereo()[0];
            assert!(top.signum() == value.signum() && top.abs() > 8_380_000, "{top}");
        }
    }

    #[test]
    fn spare_low_bits_are_used_before_a_bypass() {
        // 16-bit audio at full scale: two of its eight zero bits make room.
        let x = noise(4000, 16, 3);
        let (fold, worst) = check(&x);
        assert!(fold.shift >= 1 && fold.shift <= 2, "{}", fold.shift);
        assert_eq!(fold.step, 8 - fold.shift);
        assert!(fold.bypass.is_empty() && fold.restore.len() == 2);
        assert_eq!(fold.downmix.map(|m| m.coeffs[m.dest]), [-(G << fold.shift); 2]);
        // The stored channels keep the zero bits the shift left them.
        assert!(fold.front.iter().chain(&fold.rest).all(|v| v.trailing_zeros() >= fold.step));
        // The downmix of 16-bit audio is cut to the stored precision.
        assert!(worst < f64::from(1 << (fold.step + 1)), "{worst}");

        // Quiet 16-bit audio needs no shift and keeps all eight.
        let quiet: Vec<i32> = x.iter().map(|&s| s >> 10 << 8).collect();
        let (fold, _) = check(&quiet);
        assert_eq!((fold.shift, fold.step), (0, 8));

        // One spare bit and a sum beyond twice full scale: the shift takes
        // one bit, a bypassed LSB the other.
        let mut x = vec![FULL & !1; 6 * 100];
        x[3] = 2; // the LFE keeps the spare bit at one
        let (fold, _) = check(&x);
        assert_eq!((fold.shift, fold.step, fold.restore.len()), (1, 0, 2));
        assert_eq!(fold.downmix.map(|m| m.coeffs[m.dest]), [-4 * G, -4 * G]);
    }

    #[test]
    fn each_side_takes_what_it_needs() {
        // Loud on the left only: the right side is stored at full gain.
        let mut x: Vec<i32> = noise(2000, 24, 4).iter().map(|&s| s >> 3).collect();
        for frame in x.chunks_exact_mut(6).step_by(7) {
            frame[0] = FULL;
            frame[2] = FULL - 2;
            frame[4] = FULL - 5;
        }
        let (fold, worst) = check(&x);
        assert_eq!(fold.restore.len(), 3);
        assert_eq!(
            fold.restore.iter().map(|m| (m.dest, m.bypass)).collect::<Vec<_>>(),
            [(0, true), (0, true), (1, false)]
        );
        assert_eq!(fold.downmix.map(|m| m.coeffs[m.dest]), [4 * G, -G]);
        assert!(fold.bypass.iter().all(|&b| b < 4));
        assert!(worst < 4.0, "{worst}");
        // And the other way round, with one halving.
        for frame in x.chunks_exact_mut(6) {
            frame.swap(0, 1);
            frame.swap(4, 5);
            frame[2] >>= 2;
        }
        let (fold, _) = check(&x);
        assert_eq!(fold.restore.iter().map(|m| (m.dest, m.bypass)).collect::<Vec<_>>(), [(0, false), (1, true)]);
        assert_eq!(fold.downmix.map(|m| m.coeffs[m.dest]), [-G, -2 * G]);
        assert!(fold.bypass.iter().all(|&b| b < 2));
    }

    #[test]
    fn silence_and_single_channels() {
        let (fold, worst) = check(&[0; 6 * 64]);
        assert_eq!((fold.shift, fold.step, worst), (0, 0, 0.0));
        assert!(fold.front.iter().all(|&v| v == 0));
        // Only the LFE plays: it is not part of the downmix.
        let x: Vec<i32> = (0..6 * 64).map(|i| if i % 6 == 3 { 1 << 20 } else { 0 }).collect();
        let (fold, _) = check(&x);
        assert!(fold.front.iter().all(|&v| v == 0));
        assert_eq!(fold.step, 8, "never coarser than 16 bits");
        // Only the centre plays: it reaches both sides alike.
        let x: Vec<i32> = (0..6 * 64).map(|i| if i % 6 == 2 { 1_000_000 + i } else { 0 }).collect();
        let (fold, _) = check(&x);
        assert!(fold.front.chunks_exact(2).all(|f| f[0] == f[1] && f[0] != 0));
    }

    #[test]
    fn the_downmix_cannot_overload() {
        // The largest sums the weights allow, of either sign, with every
        // rounding against us.
        let top = i64::from(FULL) + ((i64::from(K) * i64::from(FULL)) >> 13) + 2;
        assert!(((top * i64::from(G)) >> 14) < 1 << 23);
        assert!((top + 2) / 4 < 1 << 23);
    }
}
