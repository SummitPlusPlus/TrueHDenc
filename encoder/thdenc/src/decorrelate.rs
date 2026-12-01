//! Decorrelation: storing a channel as what is left of it after the channels
//! below it have predicted it.
//!
//! The channels of a film are alike. The centre is in both front sums of a
//! fold, a back surround often carries what its side surround carries, the
//! left and right of a stereo mix share most of their sound. Coded one by
//! one, the common part is paid for in every channel that holds it. A
//! primitive matrix can take it out without losing a bit (AES 1999, §4.1):
//! with −1 on its destination the decoder computes
//!
//! ```text
//! channel = −stored + floor(Σ weight · lower channel)
//! ```
//!
//! so the encoder stores `floor(Σ weight · lower channel) − channel`, the
//! error of predicting the channel from the ones below it. Dolby's own
//! lossless matrices have this form (`docs/research/step3-surround-fold.md`
//! §1). A sum of a fold is restored by a matrix of that kind already, and
//! carries the weights in it (`fold.rs`).
//!
//! # Which channels predict which
//!
//! A channel is predicted from the channels with a lower number, as they are
//! stored, which may itself be what a prediction left of them. The encoder
//! goes through the channels from the lowest up; the decoder's matrices run
//! from the highest channel down, so each finds the channels below it still
//! as stored. Two things follow from that order:
//!
//! * a decoder of fewer channels has everything its channels were predicted
//!   from. The substreams of a 5.1 or 7.1 stream store channels 0 and 1, 2
//!   to 5 and 6 and 7, and a lower presentation undoes the predictions of
//!   its own channels in its own matrices (`fold.rs`);
//! * what the channels of one substream have in common with the ones below
//!   is taken out once, and the predictions add up: for sources without
//!   memory, predicting every channel from all the ones before it leaves the
//!   same total as any other way of taking the common part out.
//!
//! # How the weights are found
//!
//! What a channel costs is set by what its prediction filter cannot predict,
//! not by its loudness: a loud bass note is nearly free, the noise beside it
//! is not. So the weights are fitted where the cost is. The interval is cut
//! into stretches of 1024 samples. In each, the channel's own short-term
//! spectrum is taken out of it and out of the channels below it (a predictor
//! of eighth order by the covariance method), and both are divided by what
//! the predictor leaves of the channel there, so that every stretch counts by
//! the bits it costs. The weights are the least-squares fit of what is left
//! of the channel on what is left of the others, one set for the interval.
//! Then the fit is made again with the spectrum of what the first fit left,
//! which is the signal that is in fact coded.
//!
//! Whether a prediction is used is decided by counting: the channel is coded
//! the short way ([`cost`]) as it is and as the prediction leaves it, and the
//! prediction is taken when it saves clearly more than its matrix costs.

use crate::entropy;
use crate::matrix::{Matrix, MAX_CHANNELS, UNITY};
use crate::predict::{self, Filter, State, MAX_FIR};

/// Samples per stretch that gets its own predictor when a channel's cost is
/// estimated: about what the coder designs a filter on at 48 kHz.
const STRETCH: usize = 1024;
/// A prediction is used when it saves at least this share of the bits the
/// channel is estimated to cost, and at least `MIN_GAIN_BITS`. The estimate
/// is a short version of the coder, so a small gain may not be one.
const MIN_GAIN_SHARE: f64 = 0.005;
/// A prediction's matrix costs 30 to 150 bits.
const MIN_GAIN_BITS: f64 = 200.0;
/// Times the weights are fitted. The second fit is made on what the first
/// left, and is where most of the gain on real 7.1 comes from: one fit alone
/// leaves the streams 0.2 to 3.1 % larger and saves 8 % of the time
/// (`docs/research/step5-size-and-speed.md` §3).
const ROUNDS: usize = 2;

/// One channel predicted from the channels below it.
pub(crate) struct Prediction {
    /// The decoder's matrix: −1 on the destination, the weights elsewhere.
    pub matrix: Matrix,
    /// Estimated bits saved over the interval.
    pub gain: f64,
    /// What is stored in place of the channel.
    pub values: Vec<i32>,
}

/// A weight as a matrix coefficient: rounded to a multiple of `grain` and
/// kept inside −2 < c < 2, so that a matrix which takes the prediction out
/// again can carry the weight with the other sign.
pub(crate) fn weight(w: f64, grain: i32) -> i32 {
    let (lowest, highest) = (f64::from(-2 * UNITY + grain), f64::from(2 * UNITY - grain));
    let grain = f64::from(grain);
    ((w * f64::from(UNITY) / grain).round() * grain).clamp(lowest, highest) as i32
}

/// Whether a saving of `gain` bits is worth a matrix, on a channel estimated
/// at `plain_bits`.
pub(crate) fn pays(gain: f64, plain_bits: f64) -> bool {
    gain >= MIN_GAIN_BITS && gain >= MIN_GAIN_SHARE * plain_bits
}

/// What a channel is estimated to cost, and the predictors that say so.
pub(crate) struct Cost {
    /// Bits of block data over the interval.
    pub bits: f64,
    /// Per stretch: its predictor and the energy the predictor leaves, per
    /// sample, in units of the quantiser step.
    stretches: Vec<([f64; MAX_FIR], f64)>,
}

/// The stretches of an interval of `frames` samples.
fn stretches(frames: usize) -> impl Iterator<Item = (usize, usize)> {
    let count = (frames / STRETCH).max(1);
    (0..count).map(move |i| (i * STRETCH, if i + 1 == count { frames } else { (i + 1) * STRETCH }))
}

/// Estimate the bits of a channel whose samples are multiples of `2^step`,
/// by coding it the short way: each stretch gets one filter, the
/// least-squares predictor of eighth order, and each block of `block`
/// samples the cheapest code for what the filter leaves. The coder proper
/// tries more filters and so comes out a little lower, on either side of a
/// comparison.
///
/// Where the audio jumps, the short way follows the coder too (`coder.rs`,
/// "Jumps"): the block with the jump goes without the filter, and the
/// stretch is also tried with the two steady predictors, since a design made
/// across a jump is bent by it. Without that a square wave is priced at many
/// times what it will cost, and every prediction of it looks like a gain.
///
/// A sample may be wider than 24 bits (a sum before it is predicted); a
/// block with such a sample counts as plain 24-bit samples.
pub(crate) fn cost(values: &[i32], step: u32, block: usize) -> Cost {
    let real: Vec<f64> = values.iter().map(|&v| f64::from(v >> step)).collect();
    let mut bits = 0u64;
    let mut list = Vec::new();
    let mut state = State::default();
    let mut units: Vec<i32> = Vec::new();
    let widest = 24 - step;
    // One stretch with one filter: its bits, the state after it and whether
    // a block had to go without the filter.
    let mut run = |filter: &Filter, mut state: State, stretch: &[i32]| -> (u64, State, bool) {
        let (mut bits, mut jumped) = (0u64, false);
        for chunk in stretch.chunks(block) {
            units.resize(chunk.len(), 0);
            let before = state;
            if !filter.residuals(&mut state, step, chunk, &mut units) {
                jumped = true;
                state = before;
                let fits = Filter::NONE.residuals(&mut state, step, chunk, &mut units);
                debug_assert!(fits);
                if units.iter().any(|&u| u >> (widest - 1) != 0 && u >> (widest - 1) != -1) {
                    bits += u64::from(widest) * chunk.len() as u64;
                    continue;
                }
            }
            bits += u64::from(entropy::best(&units, 0, widest).1);
        }
        (bits, state, jumped)
    };
    for (from, to) in stretches(values.len()) {
        let fit: predict::Fit<{ MAX_FIR + 1 }> = predict::fit(&real, from, to);
        let mut coeffs = [0f64; MAX_FIR];
        coeffs.copy_from_slice(&fit.coeffs[fit.orders][..MAX_FIR]);
        list.push((coeffs, fit.error[fit.orders] / (to - from) as f64 + 1.0 / 12.0));

        let stretch = &values[from..to];
        let mut best = run(&fit.filter().unwrap_or(Filter::NONE), state, stretch);
        if best.2 {
            for filter in Filter::steady() {
                let other = run(&filter, state, stretch);
                if other.0 < best.0 {
                    best = other;
                }
            }
        }
        bits += best.0;
        state = best.1;
    }
    Cost { bits: bits as f64, stretches: list }
}

/// `x` with each stretch's predictor taken out, and divided by the root of
/// the energy the target has left there: a fit to the result weighs every
/// stretch by the bits it costs, not by its loudness.
fn whiten(x: &[f64], by: &Cost) -> Vec<f64> {
    let mut out = Vec::with_capacity(x.len());
    for ((from, to), (coeffs, left)) in stretches(x.len()).zip(&by.stretches) {
        let scale = 1.0 / left.sqrt();
        for n in from..to {
            let mut v = x[n];
            for (k, &c) in coeffs.iter().enumerate().take(n) {
                v -= c * x[n - 1 - k];
            }
            out.push(v * scale);
        }
    }
    out
}

/// Solve the normal equations `g w = r` of `size` unknowns. A small ridge
/// keeps channels that say the same thing from blowing the weights up.
#[allow(clippy::needless_range_loop)] // Cholesky reads better by index
fn solve(g: &[[f64; MAX_CHANNELS]; MAX_CHANNELS], r: &[f64; MAX_CHANNELS], size: usize) -> [f64; MAX_CHANNELS] {
    let mut l = [[0f64; MAX_CHANNELS]; MAX_CHANNELS];
    let mut w = [0f64; MAX_CHANNELS];
    for j in 0..size {
        let mut d = g[j][j] * (1.0 + 1e-9);
        for k in 0..j {
            d -= l[j][k] * l[j][k];
        }
        if d.is_nan() || d <= g[j][j] * 1e-12 || d <= 0.0 {
            return w;
        }
        l[j][j] = d.sqrt();
        for i in j + 1..size {
            let mut s = g[i][j];
            for k in 0..j {
                s -= l[i][k] * l[j][k];
            }
            l[i][j] = s / l[j][j];
        }
    }
    let mut y = [0f64; MAX_CHANNELS];
    for i in 0..size {
        let mut s = r[i];
        for k in 0..i {
            s -= l[i][k] * y[k];
        }
        y[i] = s / l[i][i];
    }
    for i in (0..size).rev() {
        let mut s = y[i];
        for k in i + 1..size {
            s -= l[k][i] * w[k];
        }
        w[i] = s / l[i][i];
    }
    w
}

/// Fit `others` to `target` so that what is left of it costs least.
///
/// `plain` is the target's own cost at the step `step`. `store` is given one
/// weight per entry of `others` (what to take out of the target is
/// `Σ weight · other`) and returns what would then be stored, with whatever
/// the caller wants to keep about it, or `None` when that cannot be stored.
/// The fit is made twice: first with the target's own spectrum taken out of
/// everything, then with the spectrum of what the first fit left. Returns
/// the cheaper result and its estimated bits, or `None` when the channels
/// have too little in common to pay for a matrix.
pub(crate) fn fit<T>(
    target: &[i32],
    plain: Cost,
    others: &[&[f64]],
    step: u32,
    block: usize,
    mut store: impl FnMut(&[f64]) -> Option<(T, Vec<i32>)>,
) -> Option<(T, Vec<i32>, f64)> {
    if target.len() < 4 * MAX_FIR || others.is_empty() {
        return None;
    }
    let mut by = plain;
    let target: Vec<f64> = target.iter().map(|&v| f64::from(v)).collect();
    let mut best: Option<(T, Vec<i32>, f64)> = None;
    for round in 0..ROUNDS {
        let wanted = whiten(&target, &by);
        let given: Vec<Vec<f64>> = others.iter().map(|o| whiten(o, &by)).collect();
        let mut g = [[0f64; MAX_CHANNELS]; MAX_CHANNELS];
        let mut r = [0f64; MAX_CHANNELS];
        for (i, a) in given.iter().enumerate() {
            r[i] = a.iter().zip(&wanted).map(|(x, y)| x * y).sum();
            for (j, b) in given.iter().enumerate().take(i + 1) {
                g[i][j] = a.iter().zip(b).map(|(x, y)| x * y).sum();
                g[j][i] = g[i][j];
            }
        }
        let weights = solve(&g, &r, given.len());
        if round == 0 {
            // What the fit explains of the target, weighted the way bits
            // are: half a bit per sample for every halving of what is left.
            // Far below the price of a matrix, the exact count is not worth
            // making.
            let all: f64 = wanted.iter().map(|v| v * v).sum();
            let explained: f64 = r.iter().zip(&weights).map(|(r, w)| r * w).sum();
            let left = (1.0 - explained / all).clamp(1e-9, 1.0);
            if all <= 0.0 || -0.5 * target.len() as f64 * left.log2() < MIN_GAIN_BITS / 2.0 {
                return None;
            }
        }
        let Some((kept, values)) = store(&weights[..given.len()]) else { break };
        by = cost(&values, step, block);
        if best.as_ref().is_none_or(|b| by.bits < b.2) {
            best = Some((kept, values, by.bits));
        }
    }
    best
}

/// Predict channel `dest` of `rows` (interleaved, `channels` channels) from
/// the channels `from` below it, if that pays.
///
/// `step` is the quantiser step the channel is coded with when it is
/// predicted: every sample of the channels involved ends in that many zero
/// bits, and so does what is stored. `own_step` is the step it is coded with
/// otherwise. The weights are multiples of `grain`, and `block` is the
/// length of the coder's blocks.
#[allow(clippy::too_many_arguments)]
pub(crate) fn predict(
    rows: &[i32],
    channels: usize,
    dest: usize,
    from: &[usize],
    step: u32,
    own_step: u32,
    grain: i32,
    block: usize,
) -> Option<Prediction> {
    let column = |c: usize| -> Vec<f64> { rows.iter().skip(c).step_by(channels).map(|&v| f64::from(v)).collect() };
    let target: Vec<i32> = rows.iter().skip(dest).step_by(channels).copied().collect();
    let others: Vec<Vec<f64>> = from.iter().map(|&c| column(c)).collect();
    let others: Vec<&[f64]> = others.iter().map(Vec::as_slice).collect();
    let own = cost(&target, own_step, block);
    let plain = own.bits;
    let by = if own_step == step { own } else { cost(&target, step, block) };
    let (matrix, values, bits) = fit(&target, by, &others, step, block, |weights| {
        let mut matrix = Matrix::new(dest, &[(dest, -UNITY)], false);
        for (&c, &w) in from.iter().zip(weights) {
            matrix.coeffs[c] = weight(w, grain);
        }
        if from.iter().all(|&c| matrix.coeffs[c] == 0) {
            return None;
        }
        let mut values = Vec::with_capacity(target.len());
        let fits = rows.chunks_exact(channels).all(|frame| {
            let (wide, _) = matrix.invert(frame, step);
            values.push(wide as i32);
            (-(1 << 23)..1 << 23).contains(&wide)
        });
        fits.then_some((matrix, values))
    })?;
    let gain = plain - bits;
    pays(gain, plain).then_some(Prediction { matrix, gain, values })
}

/// The zero bits every sample of a channel ends in, as a quantiser step.
pub(crate) fn step_of(all: i32) -> u32 {
    if all == 0 {
        0
    } else {
        all.trailing_zeros().min(15)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(len: usize, seed: u64, amplitude: i32) -> Vec<i32> {
        let mut state = seed | 1;
        (0..len)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                ((state >> 40) as i32 - (1 << 23)) / ((1 << 23) / amplitude)
            })
            .collect()
    }

    fn interleave(columns: &[Vec<i32>]) -> Vec<i32> {
        (0..columns[0].len()).flat_map(|i| columns.iter().map(move |c| c[i])).collect()
    }

    /// The decoder's side: the matrix applied to the stored channels.
    fn undo(p: &Prediction, rows: &[i32], channels: usize, step: u32) -> Vec<i32> {
        rows.chunks_exact(channels)
            .zip(&p.values)
            .map(|(frame, &v)| {
                let mut row = frame.to_vec();
                row[p.matrix.dest] = v;
                p.matrix.apply(&mut row, step, 0);
                row[p.matrix.dest]
            })
            .collect()
    }

    #[test]
    fn a_channel_that_repeats_another_is_stored_as_nearly_nothing() {
        let a = noise(4000, 3, 1 << 20);
        let own = noise(4000, 4, 16);
        // Three quarters of the first channel and a little of its own.
        let b: Vec<i32> = a.iter().zip(&own).map(|(&x, &y)| x - (x >> 2) + y).collect();
        let rows = interleave(&[a, b.clone()]);
        let p = predict(&rows, 2, 1, &[0], 0, 0, 1, 40).expect("it pays");
        assert_eq!((p.matrix.dest, p.matrix.coeffs[1]), (1, -UNITY));
        assert!((p.matrix.coeffs[0] - 3 * UNITY / 4).abs() <= 2, "{}", p.matrix.coeffs[0]);
        assert!(p.values.iter().all(|v| v.abs() < 600), "what is left is the channel's own part");
        assert!(p.gain > 4000.0 * 8.0, "{}", p.gain);
        assert_eq!(undo(&p, &rows, 2, 0), b);
    }

    #[test]
    fn unrelated_and_silent_channels_are_left_alone() {
        let rows = interleave(&[noise(4000, 5, 1 << 20), noise(4000, 6, 1 << 20), vec![0; 4000]]);
        assert!(predict(&rows, 3, 1, &[0], 0, 0, 1, 40).is_none());
        assert!(predict(&rows, 3, 2, &[0, 1], 0, 0, 1, 40).is_none(), "silence needs no prediction");
        assert!(predict(&[1, 2, 3, 4], 2, 1, &[0], 0, 0, 1, 40).is_none(), "too short to judge");
    }

    #[test]
    fn a_prediction_keeps_the_quantiser_step_and_comes_back_exactly() {
        // 16-bit audio in the 24-bit word: everything ends in 8 zero bits.
        let a: Vec<i32> = noise(3000, 8, 1 << 14).iter().map(|v| v << 8).collect();
        let c: Vec<i32> = noise(3000, 9, 1 << 14).iter().map(|v| v << 8).collect();
        let b: Vec<i32> = a.iter().zip(&c).map(|(&x, &y)| ((x >> 9) + (y >> 13)) << 8).collect();
        let rows = interleave(&[a, c, b.clone()]);
        let p = predict(&rows, 3, 2, &[0, 1], 8, 8, 8, 40).expect("channel 2 is half of channel 0");
        assert!(p.values.iter().all(|v| v.trailing_zeros() >= 8));
        assert_eq!(undo(&p, &rows, 3, 8), b);
    }

    #[test]
    fn what_does_not_fit_24_bits_is_not_offered() {
        // The second channel is the first, inverted, at full scale, plus a
        // little noise: whatever is offered has to fit a stored channel.
        let a: Vec<i32> = (0..2000).map(|i| if i % 3 == 0 { 8_388_607 } else { -8_388_608 }).collect();
        let b: Vec<i32> =
            a.iter().zip(noise(2000, 2, 8)).map(|(&v, n)| (-1 - v).clamp(-8_388_600, 8_388_600) + n).collect();
        let rows = interleave(&[a, b.clone()]);
        if let Some(p) = predict(&rows, 2, 1, &[0], 0, 0, 1, 40) {
            assert!(p.values.iter().all(|v| (-(1 << 23)..1 << 23).contains(v)));
            assert_eq!(undo(&p, &rows, 2, 0), b);
        }
    }

    #[test]
    fn a_square_wave_is_priced_as_the_coder_codes_it() {
        // Between the two ends of the range, a jump every 240 samples: the
        // coder pays for the block with the jump and next to nothing for
        // the level. Priced with one bent filter per stretch it would come
        // to more than half the plain 24 bits a sample.
        let x: Vec<i32> = (0..5120).map(|n| if (n / 240) % 2 == 0 { (1 << 23) - 1 } else { -(1 << 23) }).collect();
        let bits = cost(&x, 0, 40).bits;
        assert!(bits < 5120.0 * 24.0 / 4.0, "{bits}");
        assert!(bits > 21.0 * 40.0 * 20.0, "the 21 blocks with a jump are not free: {bits}");
    }

    #[test]
    fn weights_stay_on_the_grain_and_in_range() {
        assert_eq!(weight(0.5, 8), UNITY / 2);
        assert_eq!(weight(0.70703125, 8), 11_584);
        assert_eq!(weight(5.0, 8), 2 * UNITY - 8);
        assert_eq!(weight(-5.0, 8), -2 * UNITY + 8);
        assert_eq!(weight(0.0002, 8), 0);
        assert_eq!(weight(0.0002, 1), 3);
        assert_eq!(weight(5.0, 1), 2 * UNITY - 1);
    }
}
