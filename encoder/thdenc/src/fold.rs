//! Folds: what the substreams store so that a decoder of fewer channels gets a
//! real downmix and a decoder of all channels gets every input bit back.
//!
//! Substream 0 stores two channels, substream 1 the next four and, in 7.1,
//! substream 2 the last two. A decoder runs the primitive matrices of the
//! highest substream it decodes over the channels stored up to there (AES
//! 1999, §7.1 and Figure 17). So the stored channels are chosen such that the
//! first two are a stereo downmix up to a gain and, in 7.1, the first six a
//! 5.1 downmix up to gains, and the matrices of the last substream undo it
//! all.
//!
//! # The downmixes
//!
//! They are the same for every stream and every restart interval. `k` is
//! 181/256 (0.7070, −3.01 dB), the value Dolby's own encoder writes for 0.707
//! (`docs/research/step3-surround-fold.md` §1).
//!
//! 5.1 carries the stereo downmix of ITU-R BS.775 (centre and surrounds 3 dB
//! down, no LFE), scaled so that no input can overload it:
//!
//! ```text
//! Lo = g · (L + k·C + k·Ls)        g = 6786/16384 (0.41418, −7.66 dB)
//! Ro = g · (R + k·C + k·Rs)        the largest g with g · (1 + 2k) < 1
//! ```
//!
//! 7.1 carries a 5.1 downmix in which each side surround and its back
//! surround are added at full weight, as Dolby's own 7.1 stream adds them
//! (`docs/research/step4-seven-one.md` §1), and the whole is 6 dB down so
//! that the sum of two channels cannot overload:
//!
//! ```text
//! L' = L/2    R' = R/2    C' = C/2    LFE' = LFE/2
//! Ls' = (Ls + Lrs) / 2        Rs' = (Rs + Rrs) / 2
//! ```
//!
//! The stereo downmix of 7.1 is the BS.775 downmix of that 5.1, again as loud
//! as it can be without overload:
//!
//! ```text
//! Lo = g · (L + k·C + k·Ls + k·Lrs)        g = 5249/16384 (0.32037, −9.89 dB)
//! Ro = g · (R + k·C + k·Rs + k·Rrs)        the largest g with g · (1 + 3k) < 1
//! ```
//!
//! # What is stored
//!
//! The decoder's matrices are exactly invertible when the destination's own
//! coefficient is −1 (`matrix.rs`), so the natural thing to store in place of
//! a channel is a whole sum, negated: `−(L + k·C + k·Ls)` in place of L. The
//! last substream's matrices take the other channels out again, and a lower
//! substream's matrices only have to scale the sum. In 7.1 two kinds of sums
//! are stored: `−(Ls + Lrs)` in place of each side surround, and
//! `−(L + k·C + k·Ls + k·Lrs)` in place of each front channel.
//!
//! # Prediction inside the fold
//!
//! The stored channels are alike: both front sums hold the centre, a surround
//! sum is close to the back surround that is part of it. So each stored
//! channel may also be predicted from the stored channels below it
//! (`decorrelate.rs`), and what is stored then is what the prediction leaves.
//! That fits the fold without a matrix more for the sums:
//!
//! * A sum reads only channels above its own, and a prediction only channels
//!   below. The encoder goes through the channels from the lowest up and the
//!   decoder restores them from the highest down, so every matrix finds the
//!   channels above its own restored and the ones below as they are stored.
//! * A sum's restoring matrix has free coefficients on the channels below
//!   it: the weights of its prediction go there. A channel stored for itself
//!   (centre, LFE, the back surrounds) gets one matrix with −1 when it is
//!   predicted.
//! * A sum that is predicted is smaller, and may fit a stored channel with
//!   fewer halvings (below) than it needs plain.
//!
//! A substream may carry 8 matrices. When the chains of a 7.1 interval come
//! to more, the prediction of a plain channel that saves least is dropped and
//! the channels above it are fitted again.
//!
//! The lower presentations take the predictions out again. The stereo
//! decoder has both front sums and nothing else: when the second is
//! predicted from the first, one matrix (`+1` on the second, the weight on
//! the first) makes it plain before the two gains. The 5.1 decoder of 7.1
//! runs six matrices from channel 5 down, each of which undoes the prediction
//! of its channel and applies the gain of the downmix in one; the fronts then
//! take `k ×` the finished centre and surround out of the front sums. For
//! that to be exact, a prediction weight times the gain has to be a whole
//! coefficient, so the weights of channels 0 to 5 of 7.1 are multiples of a
//! grain (2 in a quiet interval, up to 8 when the downmix is shifted).
//!
//! # Headroom
//!
//! A sum can reach 2.41 times full scale in 5.1 and 3.12 times in 7.1. A
//! stored channel has to fit 24 bits, or a block that cannot be predicted
//! could not be written at all. Two tools make room, and together they
//! always suffice:
//!
//! 1. **Unused low bits.** When every sample of the interval ends in zero bits
//!    (16-bit or 20-bit audio in the 24-bit word), the stored channels are
//!    the input shifted right, and the decoder of all channels shifts its
//!    output back (`output_shift`). This costs nothing and is how Dolby's
//!    encoder makes room on its 20-bit reference. Two bits are enough for
//!    any input.
//! 2. **A bypassed LSB.** With no bits to spare, a sum is stored at half its
//!    size: the decoder's matrix has −2 on the stored channel, and the bit
//!    that halving drops travels in the block data, one bit per sample (the
//!    "lsb bypass" of AES 1999, Figure 16). Twice in a row gives a quarter,
//!    which holds any sum.
//!
//! The encoder takes the least that fits, per restart interval and per sum.
//! The lower substreams' matrices multiply by whatever was taken off, so the
//! downmix a listener gets does not change with it. Where such a coefficient
//! would reach 2, the lower presentation gets an output shift of its own and
//! half the coefficients, which is what Dolby's encoder does with its 5.1 and
//! stereo presentations (`step3-surround-fold.md` §1).

use crate::decorrelate;
use crate::format::Layout;
use crate::matrix::{Matrix, MAX_CHANNELS, UNITY};

/// Most matrices a substream may carry: what FFmpeg's decoder reads under the
/// sync words we write (`docs/ENCODER-PLAN.md`).
pub(crate) const MAX_MATRICES: usize = 8;
/// Weight of the centre and of a surround in a stereo downmix: 181/256.
const K: i32 = 11_584;
const HALF: i32 = UNITY / 2;
/// Gain of the stereo downmix of 5.1: 6786/16384.
#[cfg(test)]
const G_51: i32 = 6_786;
/// Gain of the stereo downmix of 7.1: 5249/16384.
#[cfg(test)]
const G_71: i32 = 5_249;
/// Gain of the 5.1 downmix of 7.1: 1/2.
const A: i32 = HALF;
/// Weight of the back centre in each surround of a 5.x downmix and in left
/// and right of the 3.x downmix of 4.0 and 4.1: 11776/16384 (0.7188,
/// −2.87 dB). `K` times it has to be a whole, even coefficient: the stereo
/// downmix holds the back centre at `K · KC` (8326/16384, 0.5082), the 5.x
/// downmix takes `K ×` each surround out of the front sums exactly, and a
/// sum stored at a quarter halves every weight in its restoring matrix
/// (`Sum::restoring`). 11776 = 23 · 512 is the multiple of 512 nearest
/// 0.7071 (11520, a multiple of 256 only, made `K · KC` odd and the loudest
/// stereo downmixes 256 steps off).
const KC: i32 = 11_776;
/// `K · KC`, exactly.
const KKC: i32 = (K as i64 * KC as i64 / UNITY as i64) as i32;
/// Most bits a sum is ever taken down by: 3.12 < 4.
const MAX_ATTENUATION: u32 = 2;
/// Largest quantiser step of the downmix channels. The input has at least 16
/// bits, so more than 8 zero bits at the low end of an interval are an
/// accident of the signal (near silence, a few impulses, a low square wave),
/// not its precision, and a downmix is never made coarser than 16 bits.
const MAX_STEP: u32 = 8;

/// A sum that is stored, negated, in place of the channel `dest`:
/// `dest + Σ weight · channel`.
pub(crate) struct Sum {
    dest: usize,
    terms: &'static [(usize, i32)],
}

/// How a layout of three channels or more is folded: the sums it stores and
/// the presentations below the widest.
///
/// Matrix channels are in the stream's order (`Layout::shape`): L R, then C,
/// LFE, Ls Rs as present, then Lrs Rrs or Cs. The two front sums come first
/// and are the stereo downmix up to its gain. A layout of seven or eight
/// channels (and 4.0 and 4.1, whose back centre Table 7 has no place for)
/// also has a middle presentation of its first `middle` channels, all at
/// gain `A`: each surround there is stored as the sum of itself and the
/// channels that fold into it, and every channel that folds into a front
/// channel of the middle presentation is in the front sum already, at the
/// weight that `K ×` the surround leaves when the front row takes it out.
pub(crate) struct Plan {
    sums: &'static [Sum],
    /// Gain of the stereo downmix, 14 fractional bits: the largest with
    /// which no input can overload it.
    pub stereo_gain: i32,
    /// Channels of the middle presentation, if the layout has one.
    pub middle: Option<usize>,
    /// Gain of the middle presentation.
    pub middle_gain: i32,
    /// For left and right of the middle presentation, the channels of it
    /// whose `K ×` the front row takes out of the front sum.
    made: [&'static [usize]; 2],
}

impl Plan {
    pub fn of(layout: Layout) -> Option<Plan> {
        const U: i32 = UNITY;
        let (sums, middle, made): (&'static [Sum], Option<usize>, [&'static [usize]; 2]) = match layout {
            Layout::Mono | Layout::Stereo => return None,
            // The stereo downmix of 2.1 is left and right as they are.
            Layout::Surround21 => (&[], None, [&[], &[]]),
            Layout::Surround30 | Layout::Surround31 => {
                (&[Sum { dest: 0, terms: &[(2, K)] }, Sum { dest: 1, terms: &[(2, K)] }], None, [&[], &[]])
            }
            Layout::Surround40 => (
                &[Sum { dest: 0, terms: &[(2, K), (3, KC)] }, Sum { dest: 1, terms: &[(2, K), (3, KC)] }],
                Some(3),
                [&[2], &[2]],
            ),
            Layout::Surround41 => (
                &[Sum { dest: 0, terms: &[(2, K), (4, KC)] }, Sum { dest: 1, terms: &[(2, K), (4, KC)] }],
                Some(4),
                [&[2], &[2]],
            ),
            Layout::Quad => (&[Sum { dest: 0, terms: &[(2, K)] }, Sum { dest: 1, terms: &[(3, K)] }], None, [&[], &[]]),
            Layout::QuadLfe => {
                (&[Sum { dest: 0, terms: &[(3, K)] }, Sum { dest: 1, terms: &[(4, K)] }], None, [&[], &[]])
            }
            Layout::Surround50 => (
                &[Sum { dest: 0, terms: &[(2, K), (3, K)] }, Sum { dest: 1, terms: &[(2, K), (4, K)] }],
                None,
                [&[], &[]],
            ),
            Layout::Surround51 => (&SUMS_51, None, [&[], &[]]),
            Layout::Surround60 => (
                &[
                    Sum { dest: 0, terms: &[(2, K), (3, K), (5, KKC)] },
                    Sum { dest: 1, terms: &[(2, K), (4, K), (5, KKC)] },
                    Sum { dest: 3, terms: &[(5, KC)] },
                    Sum { dest: 4, terms: &[(5, KC)] },
                ],
                Some(5),
                [&[2, 3], &[2, 4]],
            ),
            Layout::Surround61 => (
                &[
                    Sum { dest: 0, terms: &[(2, K), (4, K), (6, KKC)] },
                    Sum { dest: 1, terms: &[(2, K), (5, K), (6, KKC)] },
                    Sum { dest: 4, terms: &[(6, KC)] },
                    Sum { dest: 5, terms: &[(6, KC)] },
                ],
                Some(6),
                [&[2, 4], &[2, 5]],
            ),
            Layout::Surround70 => (
                &[
                    Sum { dest: 0, terms: &[(2, K), (3, K), (5, K)] },
                    Sum { dest: 1, terms: &[(2, K), (4, K), (6, K)] },
                    Sum { dest: 3, terms: &[(5, U)] },
                    Sum { dest: 4, terms: &[(6, U)] },
                ],
                Some(5),
                [&[2, 3], &[2, 4]],
            ),
            Layout::Surround71 => (&SUMS_71, Some(6), [&[2, 4], &[2, 5]]),
        };
        // The largest g with g · (1 + Σ weights) < 1 for both front sums.
        let total = sums
            .iter()
            .filter(|s| s.dest < 2)
            .map(|s| i64::from(U) + s.terms.iter().map(|&(_, w)| i64::from(w)).sum::<i64>())
            .max()
            .unwrap_or(i64::from(U));
        let stereo_gain = if total == i64::from(U) { U } else { ((i64::from(U) * i64::from(U) - 1) / total) as i32 };
        Some(Plan { sums, stereo_gain, middle, middle_gain: A, made })
    }
}

/// The sums of a 5.1 stream. Matrix channels are L R C LFE Ls Rs, the order
/// of the input and of the 6-channel presentation (Dolby 2018, Table 7).
const SUMS_51: [Sum; 2] = [Sum { dest: 0, terms: &[(2, K), (4, K)] }, Sum { dest: 1, terms: &[(2, K), (5, K)] }];

/// The sums of a 7.1 stream. Matrix channels are L R C LFE Ls Rs Lrs Rrs, the
/// order of the 8-channel presentation (Dolby 2018, Table 10). A sum reads
/// only channels above its own, and a decoder restores the channels from the
/// highest down, so the front sums find the surrounds restored.
const SUMS_71: [Sum; 4] = [
    Sum { dest: 0, terms: &[(2, K), (4, K), (6, K)] },
    Sum { dest: 1, terms: &[(2, K), (5, K), (7, K)] },
    Sum { dest: 4, terms: &[(6, UNITY)] },
    Sum { dest: 5, terms: &[(7, UNITY)] },
];

impl Sum {
    /// The matrices with which a decoder turns the stored sum back into the
    /// channel, when the sum is stored with `halvings` bypassed LSBs.
    fn restoring(&self, halvings: u32) -> Vec<Matrix> {
        let row = |own: i32, weight: &dyn Fn(i32) -> i32, bypass: bool| {
            let mut m = Matrix::new(self.dest, &[(self.dest, own)], bypass);
            for &(channel, w) in self.terms {
                m.coeffs[channel] = weight(w);
            }
            m
        };
        match halvings {
            // channel = −stored − rest
            0 => vec![row(-UNITY, &|w| -w, false)],
            // channel = −2·stored − rest + lsb
            1 => vec![row(-2 * UNITY, &|w| -w, true)],
            // half = −2·stored + rest/2 + lsb, then channel = −2·half + lsb.
            // `half` is −channel/2, so the sum is stored with its own sign.
            _ => vec![row(-2 * UNITY, &|w| w / 2, true), row(-2 * UNITY, &|_| 0, true)],
        }
    }

    /// What one stored unit is worth in the sum, as a signed power of two:
    /// the sum is `scale · stored`, to within the bits that halving dropped.
    fn scale(halvings: u32) -> i64 {
        if halvings == 2 {
            4
        } else {
            -(1 << halvings)
        }
    }
}

/// What a channel has to hold before a decoder runs `chain` (the matrices
/// that make the channel, in the decoder's order), for every sample period
/// of `rows`: the stored values, as wide as they come out, and the bypassed
/// bits, the first matrix's in the higher bit.
///
/// `rows` holds, interleaved, what the decoder has in the other channels at
/// that moment and the channel itself as it must come out. Every matrix is
/// inverted in the decoder's own arithmetic (`Matrix::invert`): products are
/// floored after 14 fractional bits, and with a quantiser step the low
/// `step` bits of what the other channels add are cleared. A step and a
/// bypassed LSB never meet: bits are only halved away when none are spare.
fn stored_for(chain: &[Matrix], rows: &[i32], channels: usize, step: u32) -> (Vec<i64>, Vec<u8>) {
    let dest = chain[0].dest;
    let frames = rows.len() / channels;
    let mut values = Vec::with_capacity(frames);
    let mut bypass = Vec::with_capacity(frames);
    let mut row = [0i32; MAX_CHANNELS];
    for frame in rows.chunks_exact(channels) {
        row[..channels].copy_from_slice(frame);
        // Backwards: the last matrix made the channel.
        let (mut wide, mut bits) = (0i64, 0u8);
        for (n, m) in chain.iter().enumerate().rev() {
            let (before, bit) = m.invert(&row[..channels], step);
            bits |= bit << (chain.len() - 1 - n);
            wide = before;
            row[dest] = before as i32;
        }
        values.push(wide);
        bypass.push(bits);
    }
    (values, bypass)
}

fn fits(values: &[i64]) -> bool {
    values.iter().all(|v| (-(1 << 23)..1 << 23).contains(v))
}

/// How a decoder of fewer channels gets its presentation from the stored
/// channels.
pub(crate) struct Downmix {
    /// Channels of the presentation: the first so many stored channels.
    pub channels: usize,
    /// The matrices of the substream that completes the presentation.
    pub matrices: Vec<Matrix>,
    /// `output_shift` of every channel of the presentation.
    pub output_shift: u32,
}

/// One row of a downmix: the destination, its weights on channels as they
/// are stored (14 fractional bits, as wide as they come out), and its weights
/// on channels that earlier rows have already turned into channels of the
/// presentation.
type Row = (usize, Vec<(usize, i64)>, Vec<(usize, i32)>);

/// What a stored channel is, for the presentations below.
#[derive(Clone, Copy, Default)]
struct Stored {
    /// What one stored unit is worth in the channel or sum it stands for,
    /// output shift included.
    scale: i64,
    /// The weights with which the channels below predict it, as the first
    /// matrix of its chain carries them, and that matrix's own coefficient
    /// (1 or 2, without its sign).
    weights: [i32; MAX_CHANNELS],
    own: i64,
    /// A channel stored for itself (not a sum) that is predicted: the
    /// decoder's matrix gives `−stored + Σ weight · lower`.
    negated: bool,
    /// Estimated bits the prediction saves.
    gain: f64,
}

impl Stored {
    /// The weights of `factor ×` the channel or sum this stands for, on the
    /// channels as stored: its own channel `c` and the ones that predict it.
    fn weights_of(&self, c: usize, factor: i64) -> Vec<(usize, i64)> {
        let own = if self.negated { -factor * self.scale } else { factor * self.scale };
        let mut list = vec![(c, own)];
        for (i, &w) in self.weights.iter().enumerate().filter(|&(_, &w)| w != 0) {
            // A sum: plain = stored − Σ w·lower / own. A predicted channel:
            // channel = −stored + Σ w·lower.
            let sign = if self.negated { 1 } else { -1 };
            let exact = factor * self.scale * i64::from(w);
            debug_assert!(exact % (self.own * i64::from(UNITY)) == 0, "a weight off the grain");
            list.push((i, sign * exact / (self.own * i64::from(UNITY))));
        }
        list
    }
}

/// One restart interval of a layout of three channels or more, folded.
pub(crate) struct Fold {
    /// Channels of the programme.
    pub channels: usize,
    /// What the substreams store, interleaved in matrix channel order:
    /// substream 0 codes channels 0 and 1, the others the channels up to
    /// the ends the layout gives them (`Layout::shape`).
    pub stored: Vec<i32>,
    /// `output_shift` of every channel of the widest presentation.
    pub shift: u32,
    /// The zero bits every stored sample still ends in after the shift. It is
    /// the quantiser step of the channels a downmix is made in: their
    /// substreams code them with it, and every substream declares it for the
    /// channels its matrices write to, which makes a decoder clear that many
    /// low bits of what a matrix writes there. So a downmix has the
    /// precision of the input (at most 8 bits are taken, `MAX_STEP`), and no
    /// less: a step taken from the stored samples themselves could be larger
    /// by accident (a steady level, a square wave) and would then cut bits
    /// off the downmix that the audio does use.
    pub step: u32,
    /// The last substream's matrices: they turn the stored channels back
    /// into the input (before `shift`), from the highest channel down.
    pub restore: Vec<Matrix>,
    /// Per sample period, the bypassed LSBs of `restore`'s matrices that have
    /// one, the first matrix in the highest bit. Empty when none has.
    pub bypass: Vec<u8>,
    /// The presentations below the widest, narrowest first: stereo, and in
    /// a layout of three substreams also the middle one (5.1 for 7.1).
    pub lower: Vec<Downmix>,
    /// The channels of the last substream that a matrix of `restore` writes
    /// to: they hold what the channels below did not predict
    /// (`decorrelate.rs`), and are coded with the step `step`.
    pub predicted: [bool; MAX_CHANNELS],
}

impl Fold {
    /// Fold `samples`: interleaved `layout` in matrix channel order, 24-bit
    /// values, whole sample periods.
    ///
    /// With `decorrelation`, a stored channel is also predicted from the
    /// stored channels below it where that makes the stream smaller.
    pub fn new(samples: &[i32], layout: Layout, decorrelation: bool, block: usize) -> Fold {
        let plan = Plan::of(layout).expect("a layout of three channels or more");
        let ends = layout.shape().ends;
        let channels = layout.channels();
        // The channels the last substream codes.
        let top = ends[ends.len() - 2];
        // A lower presentation takes a prediction out with roundings of its
        // own, a step or two away from what the last substream restores.
        // Where a downmix channel is at the very end of the range (both
        // surrounds of a side at the most negative value), that step would
        // take it past the end. Such a channel is then stored without
        // prediction, which a lower presentation scales exactly.
        let mut barred = [false; MAX_CHANNELS];
        loop {
            let fold = Fold::build(samples, &plan, channels, top, decorrelation, block, &mut barred);
            let mut over = [false; MAX_CHANNELS];
            for downmix in &fold.lower {
                for frame in fold.presentation(downmix).chunks_exact(downmix.channels) {
                    for (c, v) in frame.iter().enumerate() {
                        over[c] |= !(-(1 << 23)..1 << 23).contains(v);
                    }
                }
            }
            // Without predictions the downmixes fit by their gains
            // (`the_downmixes_cannot_overload`), so this ends.
            let news = (0..channels).any(|c| over[c] && !barred[c]);
            debug_assert!(news || !over.contains(&true), "an exact downmix overloads");
            if !news {
                return fold;
            }
            for c in 0..channels {
                barred[c] |= over[c];
            }
        }
    }

    /// The fold of `samples`, with no prediction of the channels `barred`.
    /// Channels whose prediction has to go for the matrix budget are added
    /// to the list.
    fn build(
        samples: &[i32],
        plan: &Plan,
        channels: usize,
        top: usize,
        decorrelation: bool,
        block: usize,
        barred: &mut [bool; MAX_CHANNELS],
    ) -> Fold {
        debug_assert!(channels >= 3 && samples.len() % channels == 0);
        let sums = plan.sums;
        let frames = samples.len() / channels;
        // Zero bits at the low end of every sample. Silence has none to tell.
        let all = samples.iter().fold(0, |a, &s| a | s);
        let spare = if all == 0 { 0 } else { all.trailing_zeros() };

        // The smallest shift with which every sum fits; where the spare bits
        // run out, bypassed LSBs make up the rest.
        let mut shift = 0;
        let (rows, halvings): (Vec<i32>, Vec<u32>) = loop {
            let step = (spare - shift).min(MAX_STEP);
            let most = if shift == spare.min(MAX_ATTENUATION) { MAX_ATTENUATION } else { 0 };
            let rows: Vec<i32> = samples.iter().map(|&s| s >> shift).collect();
            let found: Option<Vec<u32>> = sums
                .iter()
                .map(|sum| (0..=most).find(|&h| fits(&stored_for(&sum.restoring(h), &rows, channels, step).0)))
                .collect();
            match found {
                Some(halvings) => break (rows, halvings),
                None => shift += 1,
            }
        };
        let step = (spare - shift).min(MAX_STEP);
        // In the channels the last substream codes (from `top` on), a channel
        // that is not predicted keeps the step of its own samples.

        // Channel by channel from the lowest: what it stores, and the chain
        // of matrices that makes the channel of it again. A decoder runs the
        // chains from the highest channel down, so each finds the channels
        // below it as they are stored and the ones above it restored, which
        // is what `work` holds when the channel's turn comes here.
        // Whether the middle downmix may need an output shift of its own: it
        // does when a stored channel is two bits down.
        let deepest = u32::from(shift + halvings.iter().max().copied().unwrap_or(0) >= 2);
        let (work, chains, bypasses, kinds) = loop {
            let mut work = rows.clone();
            let mut chains: Vec<Vec<Matrix>> = vec![Vec::new(); channels];
            let mut bypasses: Vec<Vec<u8>> = vec![Vec::new(); channels];
            let mut kinds = [Stored::default(); MAX_CHANNELS];
            let mut sounding: Vec<usize> = Vec::new();
            for c in 0..channels {
                let mut kind = Stored { scale: 1 << shift, own: 1, ..Stored::default() };
                let narrow = |values: &[i64]| -> Vec<i32> { values.iter().map(|&v| v as i32).collect() };
                let mut values: Option<Vec<i64>> = None;
                let may_predict = decorrelation && !barred[c] && !sounding.is_empty();
                // The middle downmix (5.1 of 7.1) carries every weight on its
                // channels at the gain of the downmix, as a coefficient of
                // its own that has to be exact: `scale · weight / (2 · own)`,
                // and half of that when the downmix is shifted. So a weight
                // is a multiple of what makes that whole. Elsewhere it is as
                // fine as a coefficient can be.
                let grain = |own: u32, bits_taken: u32| -> i32 {
                    if plan.middle.is_some_and(|m| c < m) {
                        (((2 * own) << deepest) >> bits_taken.min(4)).max(own) as i32
                    } else {
                        own as i32
                    }
                };
                if let Some(n) = sums.iter().position(|sum| sum.dest == c) {
                    let most = halvings[n];
                    let chain = sums[n].restoring(most);
                    let (plain, bits) = stored_for(&chain, &work, channels, step);
                    let mut choice = (chain, plain, bits, most);
                    if may_predict && choice.1.iter().any(|&v| v != 0) {
                        let plain = decorrelate::cost(&narrow(&choice.1), step, block);
                        let plain_bits = plain.bits + f64::from(most) * frames as f64;
                        let mut plain = Some(plain);
                        let lower: Vec<Vec<f64>> = sounding
                            .iter()
                            .map(|&i| work.iter().skip(i).step_by(channels).map(|&v| f64::from(v)).collect())
                            .collect();
                        let lower: Vec<&[f64]> = lower.iter().map(Vec::as_slice).collect();
                        // A sum that its lower channels predict may fit a
                        // stored channel with fewer halvings, or none: the
                        // fewest that pay are taken. (Taking the count that
                        // saves most was tried: the same on film audio, and
                        // on identical full-scale channels it takes the
                        // matrices other predictions need,
                        // `docs/research/step5-size-and-speed.md` §6.)
                        for h in 0..=most {
                            let chain = sums[n].restoring(h);
                            let own = if h == 0 { 1.0 } else { 2.0 };
                            let target = narrow(&stored_for(&chain, &work, channels, step).0);
                            let by = match plain.take_if(|_| h == most) {
                                Some(plain) => plain,
                                None => decorrelate::cost(&target, step, block),
                            };
                            let fitted = decorrelate::fit(&target, by, &lower, step, block, |weights| {
                                let mut chain = chain.clone();
                                for (&i, &w) in sounding.iter().zip(weights) {
                                    // stored = plain + Σ w·lower / own.
                                    chain[0].coeffs[i] = decorrelate::weight(-own * w, grain(own as u32, h + shift));
                                }
                                if sounding.iter().all(|&i| chain[0].coeffs[i] == 0) {
                                    return None;
                                }
                                let (wide, bits) = stored_for(&chain, &work, channels, step);
                                fits(&wide).then(|| ((chain, bits), wide.iter().map(|&v| v as i32).collect()))
                            });
                            if let Some(((chain, bits), stored, cost)) = fitted {
                                let gain = plain_bits - cost - f64::from(h) * frames as f64;
                                if decorrelate::pays(gain, plain_bits) {
                                    kind.weights = chain[0].coeffs;
                                    kind.weights[c..].fill(0);
                                    kind.own = own as i64;
                                    kind.gain = gain;
                                    choice = (chain, stored.iter().map(|&v| i64::from(v)).collect(), bits, h);
                                    break;
                                }
                            }
                        }
                    }
                    kind.scale = Sum::scale(choice.3) << shift;
                    if choice.3 > 0 {
                        bypasses[c] = choice.2;
                    }
                    chains[c] = choice.0;
                    values = Some(choice.1);
                } else if may_predict {
                    let column_or: i32 = work.iter().skip(c).step_by(channels).fold(0, |a, &v| a | v);
                    let own_step = if c >= top { decorrelate::step_of(column_or) } else { step };
                    if let Some(p) =
                        decorrelate::predict(&work, channels, c, &sounding, step, own_step, grain(1, shift), block)
                    {
                        kind.weights = p.matrix.coeffs;
                        kind.weights[c..].fill(0);
                        kind.negated = true;
                        kind.gain = p.gain;
                        chains[c] = vec![p.matrix];
                        values = Some(p.values.iter().map(|&v| i64::from(v)).collect());
                    }
                }
                if let Some(values) = values {
                    for (frame, &value) in work.chunks_exact_mut(channels).zip(&values) {
                        frame[c] = value as i32;
                    }
                }
                if work.iter().skip(c).step_by(channels).any(|&v| v != 0) {
                    sounding.push(c);
                }
                kinds[c] = kind;
            }
            // The last substream carries every chain. Where that is more
            // matrices than a decoder reads, the prediction that saves least
            // goes, and the channels above it are fitted again.
            if chains.iter().map(Vec::len).sum::<usize>() <= MAX_MATRICES {
                break (work, chains, bypasses, kinds);
            }
            let least = (0..channels)
                .filter(|&c| kinds[c].negated)
                .min_by(|&a, &b| kinds[a].gain.total_cmp(&kinds[b].gain))
                .expect("the sums alone are at most eight matrices");
            barred[least] = true;
        };

        let restore: Vec<Matrix> = chains.iter().rev().flatten().copied().collect();
        let bypass = if bypasses.iter().all(Vec::is_empty) {
            Vec::new()
        } else {
            // In the order of `restore`; a chain without a bypass has no bits.
            (0..frames)
                .map(|i| {
                    (0..channels).rev().filter(|&c| !bypasses[c].is_empty()).fold(0, |bits, c| {
                        let count = chains[c].iter().filter(|m| m.bypass).count();
                        (bits << count) | bypasses[c][i]
                    })
                })
                .collect()
        };
        let mut predicted = [false; MAX_CHANNELS];
        for c in top..channels {
            predicted[c] = !chains[c].is_empty();
        }

        // The stereo downmix: the two stored front sums, each at its gain.
        // A front sum that the other predicts is first made plain again. In
        // 2.1 the fronts are not sums, and a right channel predicted from
        // the left one is made from the left one before that is scaled.
        let g = i64::from(plan.stereo_gain);
        let mut stereo = if kinds[1].negated {
            Downmix::new(2, &[(1, kinds[1].weights_of(1, g), vec![]), (0, kinds[0].weights_of(0, g), vec![])])
        } else {
            Downmix::new(2, &[(0, kinds[0].weights_of(0, g), vec![]), (1, vec![(1, g * kinds[1].scale)], vec![])])
        };
        if !kinds[1].negated && kinds[1].weights[0] != 0 {
            let back = -i64::from(kinds[1].weights[0]) / kinds[1].own;
            stereo.matrices.insert(0, Matrix::new(1, &[(1, UNITY), (0, back as i32)], false));
        }
        let mut lower = vec![stereo];
        if let Some(middle) = plan.middle {
            let a = i64::from(plan.middle_gain);
            // From the highest channel down, like the last substream: each
            // row reads the channels below it as they are stored. The
            // surrounds and the centre come out first, at the gain of the
            // downmix, and the fronts take them out of the front sums.
            let rows: Vec<Row> = (0..middle)
                .rev()
                .map(|c| {
                    let made = if c < 2 { plan.made[c].iter().map(|&m| (m, -K)).collect() } else { vec![] };
                    (c, kinds[c].weights_of(c, a), made)
                })
                .collect();
            lower.push(Downmix::new(middle, &rows));
        }

        let fold = Fold { channels, stored: work, shift, step, restore, bypass, lower, predicted };
        debug_assert!(fold.restored() == samples, "the fold does not come back");
        fold
    }

    /// A lower presentation as a decoder computes it, interleaved.
    pub fn presentation(&self, downmix: &Downmix) -> Vec<i32> {
        let mut out = Vec::with_capacity(self.stored.len() / self.channels * downmix.channels);
        let mut row = [0i32; MAX_CHANNELS];
        for frame in self.stored.chunks_exact(self.channels) {
            let row = &mut row[..downmix.channels];
            row.copy_from_slice(&frame[..downmix.channels]);
            for m in &downmix.matrices {
                m.apply(row, self.step, 0);
            }
            out.extend(row.iter().map(|&v| v << downmix.output_shift));
        }
        out
    }

    /// The widest presentation as a decoder computes it, interleaved.
    fn restored(&self) -> Vec<i32> {
        let lsbs: Vec<usize> = self.restore.iter().map(|m| usize::from(m.bypass)).collect();
        let total: usize = lsbs.iter().sum();
        let mut out = Vec::with_capacity(self.stored.len());
        let mut row = [0i32; MAX_CHANNELS];
        for (i, frame) in self.stored.chunks_exact(self.channels).enumerate() {
            let row = &mut row[..self.channels];
            row.copy_from_slice(frame);
            let mut left = total;
            for (m, &n) in self.restore.iter().zip(&lsbs) {
                left -= n;
                let bit = if n == 0 { 0 } else { i32::from((self.bypass[i] >> left) & 1) };
                m.apply(row, self.step, bit);
            }
            out.extend(row.iter().map(|&v| v << self.shift));
        }
        out
    }
}

impl Downmix {
    /// A presentation of `channels` channels from one matrix per row. A
    /// coefficient has to lie in −2 ≤ c < 2, so where a weight on a stored
    /// channel is beyond that, every such weight is halved and the
    /// presentation is shifted up one bit after the matrices instead. The
    /// weights on channels that earlier rows made stay: those channels are
    /// already at half size then.
    fn new(channels: usize, rows: &[Row]) -> Downmix {
        let fits = |shift: u32| {
            rows.iter()
                .flat_map(|(_, weights, _)| weights)
                .all(|&(_, w)| (-2 * i64::from(UNITY)..2 * i64::from(UNITY)).contains(&(w >> shift)))
        };
        let output_shift = (0..).find(|&shift| fits(shift)).expect("some shift fits");
        // Halving must not round: the weights are chosen so that it does not.
        debug_assert!(rows.iter().flat_map(|(_, weights, _)| weights).all(|&(_, w)| w % (1 << output_shift) == 0));
        debug_assert!(output_shift <= 1);
        let matrices = rows
            .iter()
            .map(|(dest, weights, made)| {
                let mut m = Matrix::new(*dest, made, false);
                for &(c, w) in weights {
                    m.coeffs[c] = (w >> output_shift) as i32;
                }
                m
            })
            .collect();
        Downmix { channels, matrices, output_shift }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: i32 = (1 << 23) - 1;

    fn noise(frames: usize, channels: usize, bits: u32, seed: u64) -> Vec<i32> {
        let mut state = seed | 1;
        (0..frames * channels)
            .map(|_| {
                state ^= state >> 12;
                state ^= state << 25;
                state ^= state >> 27;
                let v = (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> (64 - bits)) as i32 - (1 << (bits - 1));
                v << (24 - bits)
            })
            .collect()
    }

    /// The downmixes the module documents, as rows of (matrix channel,
    /// weight) before the gain, narrowest first. Written out per layout, apart
    /// from the plans they check.
    fn documented(layout: Layout) -> Vec<Vec<Vec<(usize, f64)>>> {
        let unit = f64::from(UNITY);
        let (k, kc) = (f64::from(K) / unit, f64::from(KC) / unit);
        let kkc = f64::from(KKC) / unit;
        let pair = |l: Vec<(usize, f64)>, r: Vec<(usize, f64)>| vec![l, r];
        let one = |c: usize| vec![(c, 1.0)];
        match layout {
            Layout::Surround21 => vec![pair(one(0), one(1))],
            Layout::Surround30 | Layout::Surround31 => vec![pair(vec![(0, 1.0), (2, k)], vec![(1, 1.0), (2, k)])],
            Layout::Surround40 | Layout::Surround41 => {
                let cs = if layout == Layout::Surround40 { 3 } else { 4 };
                let mut middle = vec![vec![(0, 1.0), (cs, kc)], vec![(1, 1.0), (cs, kc)], one(2)];
                if cs == 4 {
                    middle.push(one(3));
                }
                vec![pair(vec![(0, 1.0), (2, k), (cs, kc)], vec![(1, 1.0), (2, k), (cs, kc)]), middle]
            }
            Layout::Quad => vec![pair(vec![(0, 1.0), (2, k)], vec![(1, 1.0), (3, k)])],
            Layout::QuadLfe => vec![pair(vec![(0, 1.0), (3, k)], vec![(1, 1.0), (4, k)])],
            Layout::Surround50 => vec![pair(vec![(0, 1.0), (2, k), (3, k)], vec![(1, 1.0), (2, k), (4, k)])],
            Layout::Surround51 => vec![pair(vec![(0, 1.0), (2, k), (4, k)], vec![(1, 1.0), (2, k), (5, k)])],
            Layout::Surround60 | Layout::Surround61 => {
                let lfe = usize::from(layout == Layout::Surround61);
                let (ls, rs, cs) = (3 + lfe, 4 + lfe, 5 + lfe);
                let mut middle = vec![one(0), one(1), one(2)];
                if lfe == 1 {
                    middle.push(one(3));
                }
                middle.push(vec![(ls, 1.0), (cs, kc)]);
                middle.push(vec![(rs, 1.0), (cs, kc)]);
                vec![
                    pair(vec![(0, 1.0), (2, k), (ls, k), (cs, kkc)], vec![(1, 1.0), (2, k), (rs, k), (cs, kkc)]),
                    middle,
                ]
            }
            Layout::Surround70 | Layout::Surround71 => {
                let lfe = usize::from(layout == Layout::Surround71);
                let (ls, rs, lb, rb) = (3 + lfe, 4 + lfe, 5 + lfe, 6 + lfe);
                let mut middle = vec![one(0), one(1), one(2)];
                if lfe == 1 {
                    middle.push(one(3));
                }
                middle.push(vec![(ls, 1.0), (lb, 1.0)]);
                middle.push(vec![(rs, 1.0), (rb, 1.0)]);
                vec![pair(vec![(0, 1.0), (2, k), (ls, k), (lb, k)], vec![(1, 1.0), (2, k), (rs, k), (rb, k)]), middle]
            }
            Layout::Mono | Layout::Stereo => unreachable!(),
        }
    }

    /// The documented downmixes of `samples`, in floating point, narrowest
    /// first.
    fn reference(samples: &[i32], layout: Layout) -> Vec<Vec<f64>> {
        let plan = Plan::of(layout).unwrap();
        let unit = f64::from(UNITY);
        let gains = [f64::from(plan.stereo_gain) / unit, f64::from(plan.middle_gain) / unit];
        documented(layout)
            .iter()
            .zip(gains)
            .map(|(rows, gain)| {
                samples
                    .chunks_exact(layout.channels())
                    .flat_map(|f| {
                        rows.iter().map(move |row| gain * row.iter().map(|&(c, w)| w * f64::from(f[c])).sum::<f64>())
                    })
                    .collect()
            })
            .collect()
    }

    fn layout_of(channels: usize) -> Layout {
        if channels == 6 {
            Layout::Surround51
        } else {
            Layout::Surround71
        }
    }

    /// Fold, check that the widest presentation is the input and that every
    /// stored channel and every presentation fits 24 bits, and return the
    /// fold with the largest distance of each lower presentation from its
    /// reference downmix.
    fn check(samples: &[i32], channels: usize) -> (Fold, Vec<f64>) {
        check_layout(samples, layout_of(channels), false)
    }

    /// The same, with or without prediction between the stored channels.
    fn check_with(samples: &[i32], channels: usize, decorrelation: bool) -> (Fold, Vec<f64>) {
        check_layout(samples, layout_of(channels), decorrelation)
    }

    fn check_layout(samples: &[i32], layout: Layout, decorrelation: bool) -> (Fold, Vec<f64>) {
        let fits = |v: &i32| (-(1 << 23)..1 << 23).contains(v);
        let channels = layout.channels();
        let fold = Fold::new(samples, layout, decorrelation, 40);
        assert!(fold.restored() == samples);
        assert!(fold.restore.len() <= MAX_MATRICES);
        assert!(decorrelation || fold.restore.len() <= channels.max(2 * Plan::of(layout).unwrap().sums.len()));
        assert!(fold.stored.iter().all(fits));
        assert_eq!(fold.lower.len(), layout.shape().ends.len() - 1);
        let worst = fold
            .lower
            .iter()
            .zip(reference(samples, layout))
            .map(|(downmix, reference)| {
                assert!(downmix.matrices.len() <= 8);
                let pcm = fold.presentation(downmix);
                assert!(pcm.iter().all(fits), "the {}-channel downmix overloads", downmix.channels);
                pcm.iter().zip(reference).map(|(&a, b)| (f64::from(a) - b).abs()).fold(0.0, f64::max)
            })
            .collect();
        (fold, worst)
    }

    /// Own coefficients of the stereo matrices that apply the gains.
    fn stereo_gains(fold: &Fold) -> [i32; 2] {
        let gains = &fold.lower[0].matrices[fold.lower[0].matrices.len() - 2..];
        [0, 1].map(|c| gains[c].coeffs[c])
    }

    /// Channels that share a common part, each with a part of its own
    /// `own_bits` wide; the common part is `common_bits` wide.
    fn alike(frames: usize, channels: usize, common_bits: u32, own_bits: u32, seed: u64) -> Vec<i32> {
        let common = noise(frames, 1, common_bits, seed);
        let own = noise(frames, channels, own_bits, seed + 1);
        own.chunks_exact(channels)
            .zip(&common)
            .flat_map(|(frame, &c)| {
                frame.iter().enumerate().map(move |(i, &v)| {
                    let v = (c >> (24 - common_bits)) / (i as i32 % 3 + 1) + (v >> (24 - own_bits));
                    v.clamp(-FULL - 1, FULL)
                })
            })
            .collect()
    }

    /// Mean square of the stored channels above the first.
    fn power(fold: &Fold) -> f64 {
        let above = fold.stored.chunks_exact(fold.channels).flat_map(|f| &f[1..]);
        above.map(|&v| f64::from(v) * f64::from(v)).sum::<f64>() / fold.stored.len() as f64
    }

    /// The stored channels `range` of every sample period.
    fn stored(fold: &Fold, range: std::ops::Range<usize>) -> Vec<i32> {
        fold.stored.chunks_exact(fold.channels).flat_map(|f| f[range.clone()].to_vec()).collect()
    }

    #[test]
    fn quiet_audio_is_stored_at_full_gain() {
        let x: Vec<i32> = noise(4000, 6, 24, 1).iter().map(|&s| s >> 2).collect();
        let (fold, worst) = check(&x, 6);
        assert_eq!((fold.shift, fold.step, fold.restore.len()), (0, 0, 2));
        assert!(fold.bypass.is_empty());
        assert_eq!(stereo_gains(&fold), [-G_51, -G_51]);
        assert_eq!(fold.lower[0].output_shift, 0);
        // Two floors: one in the fold, one in the downmix gain.
        assert!(worst[0] < 2.0, "{worst:?}");
    }

    #[test]
    fn loud_24_bit_audio_is_halved_with_a_bypassed_lsb() {
        // Full-scale noise: the sum of three channels passes full scale
        // somewhere in every interval, and twice full scale now and then.
        let x = noise(4000, 6, 24, 2);
        let (fold, worst) = check(&x, 6);
        assert_eq!((fold.shift, fold.step), (0, 0));
        assert_eq!(fold.bypass.len(), 4000);
        assert!(fold.restore.iter().all(|m| m.bypass && m.coeffs[m.dest] == -2 * UNITY));
        assert!(worst[0] < 4.0, "{worst:?}");
    }

    #[test]
    fn every_channel_at_full_scale_in_phase_still_folds() {
        for value in [FULL, -FULL - 1] {
            let mut x = vec![value; 6 * 500];
            // One odd and one even sample, so both values of each LSB occur.
            x[..6].copy_from_slice(&[value ^ 1; 6]);
            let (fold, worst) = check(&x, 6);
            // 2.41 times full scale: a quarter, by two matrices a side.
            assert_eq!(fold.restore.len(), 4);
            assert_eq!(stereo_gains(&fold), [4 * G_51, 4 * G_51]);
            assert!(fold.bypass.iter().all(|&b| b < 16));
            assert!(stored(&fold, 0..2).iter().all(|v| v.abs() > 5_000_000));
            assert!(worst[0] < 4.0, "{worst:?}");
            // The downmix is just below full scale and has the input's sign.
            let top = fold.presentation(&fold.lower[0])[0];
            assert!(top.signum() == value.signum() && top.abs() > 8_380_000, "{top}");
        }
    }

    #[test]
    fn spare_low_bits_are_used_before_a_bypass() {
        // 16-bit audio at full scale: two of its eight zero bits make room.
        let x = noise(4000, 6, 16, 3);
        let (fold, worst) = check(&x, 6);
        assert!(fold.shift >= 1 && fold.shift <= 2, "{}", fold.shift);
        assert_eq!(fold.step, 8 - fold.shift);
        assert!(fold.bypass.is_empty() && fold.restore.len() == 2);
        assert_eq!(stereo_gains(&fold), [-(G_51 << fold.shift); 2]);
        // The stored channels keep the zero bits the shift left them.
        assert!(fold.stored.iter().all(|v| v.trailing_zeros() >= fold.step));
        // The downmix of 16-bit audio is cut to the stored precision.
        assert!(worst[0] < f64::from(1 << (fold.step + 1)), "{worst:?}");

        // Quiet 16-bit audio needs no shift and keeps all eight.
        let quiet: Vec<i32> = x.iter().map(|&s| s >> 10 << 8).collect();
        let (fold, _) = check(&quiet, 6);
        assert_eq!((fold.shift, fold.step), (0, 8));

        // One spare bit and a sum beyond twice full scale: the shift takes
        // one bit, a bypassed LSB the other.
        let mut x = vec![FULL & !1; 6 * 100];
        x[3] = 2; // the LFE keeps the spare bit at one
        let (fold, _) = check(&x, 6);
        assert_eq!((fold.shift, fold.step, fold.restore.len()), (1, 0, 2));
        assert_eq!(stereo_gains(&fold), [-4 * G_51, -4 * G_51]);
    }

    #[test]
    fn each_side_takes_what_it_needs() {
        // Loud on the left only: the right side is stored at full gain.
        let mut x: Vec<i32> = noise(2000, 6, 24, 4).iter().map(|&s| s >> 3).collect();
        for frame in x.chunks_exact_mut(6).step_by(7) {
            frame[0] = FULL;
            frame[2] = FULL - 2;
            frame[4] = FULL - 5;
        }
        let (fold, worst) = check(&x, 6);
        assert_eq!(fold.restore.len(), 3);
        assert_eq!(
            fold.restore.iter().map(|m| (m.dest, m.bypass)).collect::<Vec<_>>(),
            [(1, false), (0, true), (0, true)]
        );
        assert_eq!(stereo_gains(&fold), [4 * G_51, -G_51]);
        assert!(fold.bypass.iter().all(|&b| b < 4));
        assert!(worst[0] < 4.0, "{worst:?}");
        // And the other way round, with one halving.
        for frame in x.chunks_exact_mut(6) {
            frame.swap(0, 1);
            frame.swap(4, 5);
            frame[2] >>= 2;
        }
        let (fold, _) = check(&x, 6);
        assert_eq!(fold.restore.iter().map(|m| (m.dest, m.bypass)).collect::<Vec<_>>(), [(1, true), (0, false)]);
        assert_eq!(stereo_gains(&fold), [-G_51, -2 * G_51]);
        assert!(fold.bypass.iter().all(|&b| b < 2));
    }

    #[test]
    fn silence_and_single_channels() {
        let (fold, worst) = check(&[0; 6 * 64], 6);
        assert_eq!((fold.shift, fold.step, worst[0]), (0, 0, 0.0));
        assert!(fold.stored.iter().all(|&v| v == 0));
        // Only the LFE plays: it is not part of the downmix.
        let x: Vec<i32> = (0..6 * 64).map(|i| if i % 6 == 3 { 1 << 20 } else { 0 }).collect();
        let (fold, _) = check(&x, 6);
        assert!(stored(&fold, 0..2).iter().all(|&v| v == 0));
        assert_eq!(fold.step, 8, "never coarser than 16 bits");
        // Only the centre plays: it reaches both sides alike.
        let x: Vec<i32> = (0..6 * 64).map(|i| if i % 6 == 2 { 1_000_000 + i } else { 0 }).collect();
        let (fold, _) = check(&x, 6);
        assert!(stored(&fold, 0..2).chunks_exact(2).all(|f| f[0] == f[1] && f[0] != 0));
    }

    #[test]
    fn the_downmixes_cannot_overload() {
        // The largest sums the weights allow, of either sign, with every
        // rounding against us.
        let full = i64::from(FULL) + 1;
        let top_51 = full + ((i64::from(K) * full) >> 13) + 2;
        assert!(((top_51 * i64::from(G_51)) >> 14) < 1 << 23);
        let top_71 = full + 3 * ((i64::from(K) * full) >> 14) + 4;
        assert!(((top_71 * i64::from(G_71)) >> 14) < 1 << 23);
        // A quarter of either fits a stored channel, with room for the bits
        // that halving rounds.
        assert!((top_51 + 4) / 4 < 1 << 23 && (top_71 + 4) / 4 < 1 << 23);
    }

    #[test]
    fn quiet_seven_one_needs_one_matrix_per_sum() {
        let x: Vec<i32> = noise(4000, 8, 24, 5).iter().map(|&s| s >> 2).collect();
        let (fold, worst) = check(&x, 8);
        assert_eq!((fold.shift, fold.step), (0, 0));
        assert!(fold.bypass.is_empty());
        // From the highest channel down: the surrounds are restored before
        // the fronts that read them.
        assert_eq!(fold.restore.iter().map(|m| m.dest).collect::<Vec<_>>(), [5, 4, 1, 0]);
        assert!(fold.restore.iter().all(|m| m.coeffs[m.dest] == -UNITY));
        // Channels 2, 3, 6 and 7 are stored as they are.
        for (frame, stored) in x.chunks_exact(8).zip(fold.stored.chunks_exact(8)) {
            assert_eq!([frame[2], frame[3], frame[6], frame[7]], [stored[2], stored[3], stored[6], stored[7]]);
            assert_eq!(stored[4], -(frame[4] + frame[6]));
        }
        assert_eq!(stereo_gains(&fold), [-G_71, -G_71]);
        let surround = &fold.lower[1];
        assert_eq!((surround.channels, surround.output_shift, surround.matrices.len()), (6, 0, 6));
        assert_eq!(surround.matrices.iter().map(|m| m.dest).collect::<Vec<_>>(), [5, 4, 3, 2, 1, 0]);
        // Half the stored surround sum, and half the front sum less the
        // centre and the surround the rows before have made.
        assert_eq!(surround.matrices[0].coeffs[..6], [0, 0, 0, 0, 0, -A]);
        assert_eq!(surround.matrices[5].coeffs[..6], [-A, 0, -K, 0, -K, 0]);
        // Stereo: two floors. 5.1: one in the stored sum, one in the row.
        assert!(worst[0] < 2.0 && worst[1] < 3.0, "{worst:?}");
    }

    #[test]
    fn loud_seven_one_folds_with_bypassed_lsbs() {
        let x = noise(4000, 8, 24, 6);
        let (fold, worst) = check(&x, 8);
        assert_eq!((fold.shift, fold.step), (0, 0));
        assert_eq!(fold.bypass.len(), 4000);
        assert!(fold.restore.iter().all(|m| m.bypass));
        assert!(worst[0] < 4.0 && worst[1] < 6.0, "{worst:?}");
    }

    #[test]
    fn seven_one_at_full_scale_in_phase_still_folds() {
        for value in [FULL, -FULL - 1] {
            let mut x = vec![value; 8 * 500];
            x[..8].copy_from_slice(&[value ^ 1; 8]);
            let (fold, worst) = check(&x, 8);
            // A front sum is 3.12 times full scale: a quarter. A surround
            // sum is twice full scale: a half holds it, except for two
            // channels at the most negative value, whose half is one more
            // than a stored channel can hold.
            let per_surround = if value < 0 { 2 } else { 1 };
            assert_eq!(fold.restore.len(), 2 * per_surround + 4, "{value}");
            assert_eq!(stereo_gains(&fold), [4 * G_71, 4 * G_71]);
            // A front weight of 4a is +2, one more than a coefficient can
            // be: the 5.1 presentation is shifted up one bit instead.
            let surround = &fold.lower[1];
            assert_eq!(surround.output_shift, 1);
            assert_eq!(surround.matrices[5].coeffs[0], 2 * A);
            assert!(worst[0] < 4.0 && worst[1] < 8.0, "{worst:?}");
            let pcm = fold.presentation(surround);
            // Fronts 6 dB down, surrounds at full scale, all with the sign
            // of the input.
            assert!(pcm[8 * 6..].chunks_exact(6).all(|f| f.iter().all(|v| v.signum() == value.signum())));
            assert!((pcm[48].abs() - 4_194_304).abs() < 8 && pcm[52].abs() >= FULL - 1, "{:?}", &pcm[48..54]);
            let top = fold.presentation(&fold.lower[0])[0];
            assert!(top.signum() == value.signum() && top.abs() > 8_380_000, "{top}");
        }
    }

    #[test]
    fn seven_one_uses_spare_low_bits_first() {
        let x = noise(4000, 8, 16, 7);
        let (fold, worst) = check(&x, 8);
        assert!(fold.shift >= 1 && fold.shift <= 2, "{}", fold.shift);
        assert_eq!(fold.step, 8 - fold.shift);
        assert!(fold.bypass.is_empty() && fold.restore.len() == 4);
        assert!(fold.stored.iter().all(|v| v.trailing_zeros() >= fold.step));
        assert_eq!(stereo_gains(&fold), [-(G_71 << fold.shift); 2]);
        // With two bits shifted, the centre's own weight would be 4a, which
        // is +2 and one more than a coefficient can be.
        assert_eq!(fold.lower[1].output_shift, fold.shift - 1);
        let precision = f64::from(1 << (fold.step + fold.lower[1].output_shift));
        assert!(worst[0] < 2.0 * f64::from(1 << fold.step) && worst[1] < 2.5 * precision, "{worst:?}");
    }

    #[test]
    fn each_sum_of_seven_one_takes_what_it_needs() {
        // Loud in the left surrounds only.
        let mut x: Vec<i32> = noise(2000, 8, 24, 8).iter().map(|&s| s >> 4).collect();
        for frame in x.chunks_exact_mut(8).step_by(5) {
            frame[4] = FULL - 3;
            frame[6] = FULL - 8;
        }
        let (fold, worst) = check(&x, 8);
        // Left surround sum halved, left front sum (1.5 times full scale
        // with both surrounds at −3 dB) halved, the right side plain.
        assert_eq!(
            fold.restore.iter().map(|m| (m.dest, m.bypass)).collect::<Vec<_>>(),
            [(5, false), (4, true), (1, false), (0, true)]
        );
        assert_eq!(stereo_gains(&fold), [-2 * G_71, -G_71]);
        assert_eq!(fold.lower[1].output_shift, 0);
        assert_eq!(fold.lower[1].matrices[1].coeffs[4], -UNITY);
        assert_eq!(fold.lower[1].matrices[0].coeffs[5], -A);
        assert!(fold.bypass.iter().all(|&b| b < 4));
        assert!(worst[0] < 4.0 && worst[1] < 6.0, "{worst:?}");
    }

    #[test]
    fn predicted_channels_come_back_and_leave_the_downmixes_alone() {
        // Quiet, loud 24-bit, and 16-bit in the 24-bit word.
        for (channels, common_bits, own_bits, shift) in
            [(6, 20, 12, 0), (8, 20, 12, 0), (6, 24, 16, 0), (8, 24, 16, 0), (6, 16, 9, 8), (8, 16, 9, 8)]
        {
            let x: Vec<i32> = alike(4000, channels, common_bits, own_bits, 11)
                .iter()
                .map(|&v| v.clamp(-32_768, 32_767 << 8 >> shift) << shift)
                .collect();
            let (plain, _) = check(&x, channels);
            let (fold, worst) = check_with(&x, channels, true);
            let case = format!("{channels} channels, {common_bits} bits");
            // Every channel above the first is mostly what the first holds.
            assert!(power(&fold) * 8.0 < power(&plain), "{case}: {} against {}", power(&fold), power(&plain));
            assert!(fold.restore.len() > plain.restore.len() || fold.bypass.len() < plain.bypass.len(), "{case}");
            assert!(fold.stored.iter().all(|v| v.trailing_zeros() >= fold.step));
            // The limits of the gate: 4 and 8 steps of the input.
            let lsb = f64::from(1 << (fold.step + fold.shift));
            assert!(worst[0] < 4.0 * lsb, "{case}: stereo {worst:?}");
            assert!(channels == 6 || worst[1] < 8.0 * lsb, "{case}: 5.1 {worst:?}");
        }
    }

    #[test]
    fn a_predicted_front_sum_is_made_plain_for_stereo() {
        let x = alike(4000, 6, 20, 10, 12);
        let (fold, worst) = check_with(&x, 6, true);
        // Both fronts hold the common part: the second sum is predicted
        // from the first inside its restoring matrix.
        let second = fold.restore.iter().find(|m| m.dest == 1).unwrap();
        assert!(second.coeffs[0] != 0);
        let stereo = &fold.lower[0];
        assert_eq!(stereo.matrices.iter().map(|m| m.dest).collect::<Vec<_>>(), [1, 0, 1]);
        assert_eq!((stereo.matrices[0].coeffs[0], stereo.matrices[0].coeffs[1]), (-second.coeffs[0], UNITY));
        assert_eq!(stereo_gains(&fold), [-G_51, -G_51]);
        assert!(worst[0] < 3.0, "{worst:?}");
    }

    #[test]
    fn eight_alike_channels_keep_to_eight_matrices() {
        // Every channel can be predicted: four sums and four plain channels
        // are eight matrices, which is all a substream carries.
        let x = alike(4000, 8, 20, 12, 13);
        let (fold, _) = check_with(&x, 8, true);
        assert_eq!(fold.restore.len(), 8);
        assert_eq!(fold.restore.iter().map(|m| m.dest).collect::<Vec<_>>(), [7, 6, 5, 4, 3, 2, 1, 0]);
        assert_eq!(fold.predicted[6..8], [true, true]);
        // Loud: a sum that needs two halvings has two matrices, and a plain
        // channel goes without its prediction to make room.
        let loud: Vec<i32> = alike(4000, 8, 24, 20, 14);
        let (plain, _) = check(&loud, 8);
        let (fold, _) = check_with(&loud, 8, true);
        assert!(plain.restore.len() > 4, "the case needs halvings");
        assert!(fold.restore.len() <= MAX_MATRICES);
    }

    #[test]
    fn in_phase_full_scale_needs_fewer_bypassed_bits_when_predicted() {
        let mut x = vec![FULL; 6 * 500];
        x[..6].copy_from_slice(&[FULL ^ 1; 6]);
        let (plain, _) = check(&x, 6);
        let (fold, worst) = check_with(&x, 6, true);
        let bits = |f: &Fold| f.restore.iter().filter(|m| m.bypass).count();
        // The second front sum is the first: predicted, it is next to
        // nothing and needs no room.
        assert!(bits(&fold) < bits(&plain), "{} against {}", bits(&fold), bits(&plain));
        assert!(worst[0] < 4.0, "{worst:?}");
    }

    #[test]
    fn a_downmix_at_the_end_of_the_range_stays_inside_it() {
        // Every channel the same square between the two ends of the range.
        // Half the sum of two surrounds at the most negative value is that
        // value itself, and the rounding of a prediction that the 5.1
        // presentation takes out would carry it past the end.
        for channels in [6, 8] {
            let x: Vec<i32> =
                (0..5120).flat_map(|n| vec![if (n / 240) % 2 == 0 { FULL } else { -FULL - 1 }; channels]).collect();
            // `check_with` fails when a presentation leaves the 24 bits.
            let (_, worst) = check_with(&x, channels, true);
            assert!(worst[0] < 4.0 && worst.iter().all(|&w| w < 8.0), "{worst:?}");
        }
    }

    /// The layouts of three channels or more.
    fn folded_layouts() -> impl Iterator<Item = Layout> {
        Layout::ALL.into_iter().filter(|l| l.channels() > 2)
    }

    /// Every weight of every sum is even, so that a sum stored at a quarter
    /// can halve it exactly.
    fn plan_weights_even() -> bool {
        folded_layouts().all(|l| Plan::of(l).unwrap().sums.iter().all(|s| s.terms.iter().all(|&(_, w)| w % 2 == 0)))
    }

    #[test]
    fn plans_match_the_layouts() {
        for layout in folded_layouts() {
            let plan = Plan::of(layout).unwrap();
            let ends = layout.shape().ends;
            // A middle presentation exactly where there are three substreams.
            assert_eq!(plan.middle, (ends.len() == 3).then(|| ends[1]), "{layout:?}");
            for sum in plan.sums {
                // A sum reads only channels above its own.
                assert!(sum.terms.iter().all(|&(c, _)| c > sum.dest && c < layout.channels()), "{layout:?}");
            }
            // No input can overload the stereo downmix, and it is as loud as
            // it can be: one unit more would.
            let worst =
                documented(layout)[0].iter().map(|row| row.iter().map(|&(_, w)| w).sum::<f64>()).fold(0.0, f64::max);
            let g = f64::from(plan.stereo_gain) / f64::from(UNITY);
            assert!(g * worst < 1.0 + 1e-12, "{layout:?}");
            assert!(plan.stereo_gain == UNITY || (g + 1.0 / f64::from(UNITY)) * worst >= 1.0, "{layout:?}");
        }
        assert_eq!(KKC, 8_326);
        assert!(plan_weights_even());
        assert_eq!(i64::from(K) * i64::from(KC) % i64::from(UNITY), 0);
    }

    #[test]
    fn every_layout_folds_and_comes_back() {
        // Loud and quiet noise, 16-bit in the 24-bit word, every channel at
        // the same extreme, and alike channels with prediction between them.
        for layout in folded_layouts() {
            let channels = layout.channels();
            let mut cases: Vec<(String, Vec<i32>)> = vec![
                ("24-bit noise".into(), noise(3000, channels, 24, 21)),
                ("18-bit noise".into(), noise(3000, channels, 18, 22)),
                ("16-bit noise".into(), noise(3000, channels, 16, 23)),
                ("alike".into(), alike(3000, channels, 24, 16, 24)),
                ("quiet alike".into(), alike(3000, channels, 20, 12, 25)),
            ];
            for (name, v) in [("most positive", FULL), ("most negative", -FULL - 1)] {
                cases.push((name.into(), vec![v; channels * 400]));
            }
            cases.push((
                "square".into(),
                (0..5120).flat_map(|n| vec![if (n / 240) % 2 == 0 { FULL } else { -FULL - 1 }; channels]).collect(),
            ));
            for (name, x) in &cases {
                for decorrelation in [false, true] {
                    let (fold, worst) = check_layout(x, layout, decorrelation);
                    let lsb = f64::from(1 << (fold.step + fold.shift));
                    let case = format!("{layout:?} {name}, decorrelation {decorrelation}");
                    // The limits of the gate: 4 and 8 steps of the input.
                    assert!(worst[0] < 4.0 * lsb, "{case}: stereo {worst:?}");
                    assert!(worst.len() == 1 || worst[1] < 8.0 * lsb, "{case}: middle {worst:?}");
                }
            }
        }
    }

    #[test]
    fn the_stereo_of_two_one_is_left_and_right() {
        let x = alike(4000, 3, 20, 12, 26);
        for decorrelation in [false, true] {
            let (fold, worst) = check_layout(&x, Layout::Surround21, decorrelation);
            assert_eq!(worst, [0.0]);
            let stereo = fold.presentation(&fold.lower[0]);
            assert!(stereo.chunks_exact(2).zip(x.chunks_exact(3)).all(|(s, x)| s == &x[..2]));
        }
    }
}
