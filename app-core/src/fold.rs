//! Folding 6.1 and 7.1 (or other layouts the AC-3 family can't carry) to 5.1
//! for E-AC-3 and AC-3 copies, when the source has no 5.1 downmix of its own
//! (PCM always; DTS only if FFmpeg's decoder can't give one).
//!
//! ITU-R BS.775 for the surrounds: a back pair goes into the side pair at
//! −3 dB (`k` = 0.7071), a back centre into both side channels at −3 dB; a
//! back pair without a side pair simply becomes the side pair. Then the whole
//! mix is scaled by the largest gain at which no output channel can overload
//! (`1 / (1 + k)` = −4.65 dB for 6.1 and 7.1), the same guard `thdenc` puts
//! on its downmixes, so the fold never clips and every channel keeps its
//! balance (`docs/research/dolby-targets-per-dts-type.md` §6).

use crate::layout::ChannelLayout;

const K: f64 = std::f64::consts::FRAC_1_SQRT_2;

const FL: u32 = 0x1;
const FR: u32 = 0x2;
const FC: u32 = 0x4;
const LFE: u32 = 0x8;
const BL: u32 = 0x10;
const BR: u32 = 0x20;
const BC: u32 = 0x100;
const SL: u32 = 0x200;
const SR: u32 = 0x400;

/// A fold from one layout to another, as a matrix.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Fold {
    inputs: usize,
    outputs: usize,
    /// (input channel, output channel, weight), the gain included.
    terms: Vec<(usize, usize, f64)>,
    /// The gain applied to the whole mix (1 when nothing is added up).
    pub gain: f64,
}

impl Fold {
    /// The fold from `from` to `to`, `None` if a channel of `from` has no
    /// place in `to` (wides, heights).
    pub(crate) fn new(from: &ChannelLayout, to: &ChannelLayout) -> Option<Fold> {
        let out_index = |bit: u32| to.channels.iter().position(|&c| c == bit);
        let from_mask = from.mask();
        let has_side = from_mask & (SL | SR) != 0;
        let mut terms = Vec::new();
        for (i, &bit) in from.channels.iter().enumerate() {
            let targets: Vec<(u32, f64)> = match bit {
                FL | FR | FC | LFE | SL | SR => vec![(bit, 1.0)],
                BL if has_side => vec![(SL, K)],
                BR if has_side => vec![(SR, K)],
                BL => vec![(SL, 1.0)],
                BR => vec![(SR, 1.0)],
                BC => vec![(SL, K), (SR, K)],
                _ => return None,
            };
            for (t, w) in targets {
                // A channel `to` doesn't have (LFE into 5.0) is dropped.
                if let Some(o) = out_index(t) {
                    terms.push((i, o, w));
                } else if t != LFE {
                    return None;
                }
            }
        }
        let outputs = to.channels.len();
        let loudest =
            (0..outputs).map(|o| terms.iter().filter(|t| t.1 == o).map(|t| t.2).sum::<f64>()).fold(0.0, f64::max);
        let gain = if loudest > 1.0 { 1.0 / loudest } else { 1.0 };
        for t in &mut terms {
            t.2 *= gain;
        }
        Some(Fold { inputs: from.channels.len(), outputs, terms, gain })
    }

    /// Folds interleaved frames into `out` (cleared first).
    pub(crate) fn apply(&self, input: &[i32], out: &mut Vec<i32>) {
        out.clear();
        let mut frame = vec![0f64; self.outputs];
        for f in input.chunks_exact(self.inputs) {
            frame.iter_mut().for_each(|x| *x = 0.0);
            for &(i, o, w) in &self.terms {
                frame[o] += f64::from(f[i]) * w;
            }
            out.extend(frame.iter().map(|&x| x.round().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(name: &str, n: u32) -> ChannelLayout {
        ChannelLayout::parse(name, n)
    }

    #[test]
    fn seven_one_folds_into_the_side_pair_without_overload() {
        let f = Fold::new(&l("7.1", 8), &l("5.1(side)", 6)).unwrap();
        assert!((f.gain - 1.0 / (1.0 + K)).abs() < 1e-12);
        // Full scale in every channel: the surrounds reach full scale, no more.
        let max = i32::MAX;
        let mut out = Vec::new();
        f.apply(&[max; 8], &mut out);
        // 7.1 order: FL FR FC LFE BL BR SL SR -> FL FR FC LFE SL SR.
        assert_eq!(out[4], max);
        assert_eq!(out[5], max);
        assert!((f64::from(out[0]) - f64::from(max) * f.gain).abs() < 1.0);
        // The back left goes to the left surround only.
        f.apply(&[0, 0, 0, 0, 1_000_000, 0, 0, 0], &mut out);
        assert_eq!(out, [0, 0, 0, 0, (1e6 * K * f.gain).round() as i32, 0]);
    }

    #[test]
    fn back_centre_goes_into_both_surrounds() {
        let f = Fold::new(&l("6.1", 7), &l("5.1(side)", 6)).unwrap();
        // 6.1 order: FL FR FC LFE BC SL SR.
        let mut out = Vec::new();
        f.apply(&[0, 0, 0, 0, 1_000_000, 0, 0], &mut out);
        let s = (1e6 * K * f.gain).round() as i32;
        assert_eq!(out, [0, 0, 0, 0, s, s]);
    }

    #[test]
    fn a_back_pair_alone_is_the_side_pair() {
        let f = Fold::new(&l("5.1", 6), &l("5.1(side)", 6)).unwrap();
        assert_eq!(f.gain, 1.0);
        let mut out = Vec::new();
        f.apply(&[1, 2, 3, 4, 5, 6], &mut out);
        assert_eq!(out, [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn wides_have_no_place() {
        assert!(Fold::new(&l("7.1(wide)", 8), &l("5.1(side)", 6)).is_none());
    }
}
