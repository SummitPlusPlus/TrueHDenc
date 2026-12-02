//! Primitive matrices: how a decoder turns the channels a stream stores into
//! the channels of a presentation.
//!
//! A primitive matrix replaces one channel by a weighted sum of all channels
//! (AES 1999, §4.1 and Figure 4). A substream carries a list of them in the
//! block header after its restart header, and a decoder applies the list of
//! the highest substream it decodes, in order, to every sample period.
//!
//! The syntax and the arithmetic are the ones our checker reads and performs
//! (`tools/thdcheck/src/substream.rs`, `read_matrix_params` and `rematrix`),
//! which reproduce Dolby's own streams bit for bit:
//!
//! ```text
//! out[dest] = ((sum(coeff[c] * in[c]) >> 14) & -(1 << quant_step[dest])) + bypassed_lsb
//! ```
//!
//! Coefficients are fixed point with 14 fractional bits and lie in −2 ≤ c < 2.
//! Two cases make a matrix exactly invertible, so that an encoder can store
//! something other than the presentation's own channels and still give every
//! bit back (`fold.rs`):
//!
//! * the destination's own coefficient is −1: the decoder computes
//!   `−stored + rest`, the encoder stored `rest − wanted`;
//! * it is −2 and the matrix has a bypassed LSB: the decoder computes
//!   `−2·stored + rest + lsb`, so the stored channel has half the amplitude
//!   and the bit that halving loses travels beside it.

use crate::bits::BitWriter;

/// Channels a matrix can read and write: enough for 7.1.
pub(crate) const MAX_CHANNELS: usize = 8;
/// 1.0 as a coefficient.
pub(crate) const UNITY: i32 = 1 << 14;

/// Which of the two matrix syntaxes a substream uses. It follows from the
/// restart sync word (Dolby 2018, Table 20).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Syntax {
    /// 0x31EA: every matrix can also read two noise channels, so it has two
    /// more coefficient flags. We never use them.
    #[default]
    A,
    /// 0x31EB: every matrix ends with a 4-bit dither shift. We write 0, which
    /// switches the dither off.
    B,
}

/// One primitive matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Matrix {
    /// The matrix channel it replaces.
    pub dest: usize,
    /// Weight of every matrix channel, 14 fractional bits.
    pub coeffs: [i32; MAX_CHANNELS],
    /// One bit per sample period travels in the block data and is added to
    /// the result.
    pub bypass: bool,
}

impl Matrix {
    /// A matrix with the given non-zero weights.
    pub fn new(dest: usize, weights: &[(usize, i32)], bypass: bool) -> Self {
        let mut coeffs = [0; MAX_CHANNELS];
        for &(channel, weight) in weights {
            debug_assert!((-2 * UNITY..2 * UNITY).contains(&weight));
            coeffs[channel] = weight;
        }
        Self { dest, coeffs, bypass }
    }

    /// Fractional bits the coefficients need: the field sends `frac + 2` bits
    /// per coefficient, so low zero bits shared by all of them are free.
    fn frac_bits(&self) -> u32 {
        let all = self.coeffs.iter().fold(0, |a, &c| a | c);
        14 - all.trailing_zeros().min(14)
    }

    /// What a decoder does with this matrix on one sample period: `row` holds
    /// the matrix channels, `quant_step` is the destination's quantiser step
    /// in the substream that carries the matrix, `bypassed` the bit from the
    /// block data (0 without bypass).
    #[inline]
    pub fn apply(&self, row: &mut [i32], quant_step: u32, bypassed: i32) {
        let accum: i64 = row.iter().zip(&self.coeffs).map(|(&v, &c)| i64::from(v) * i64::from(c)).sum();
        row[self.dest] = (((accum >> 14) & -(1i64 << quant_step)) + i64::from(bypassed)) as i32;
    }

    /// The encoder's side of an exactly invertible matrix: `row` holds the
    /// matrix channels as the decoder has them after this matrix, and the
    /// result is what the destination has to hold before it, with the bit to
    /// bypass (0 for a matrix without one). The value is returned wide,
    /// because the caller has to see whether it fits a stored channel.
    ///
    /// The destination's own coefficient must be −1, or −2 with a bypassed
    /// LSB (see the module text). With −1 the destination must be a multiple
    /// of the quantiser step, and so is the result; a bypassed LSB needs a
    /// step of 0.
    #[inline]
    pub fn invert(&self, row: &[i32], quant_step: u32) -> (i64, u8) {
        let rest: i64 = row
            .iter()
            .zip(&self.coeffs)
            .enumerate()
            .filter(|&(c, _)| c != self.dest)
            .map(|(_, (&v, &c))| i64::from(v) * i64::from(c))
            .sum();
        let after = i64::from(row[self.dest]);
        if self.bypass {
            debug_assert!(self.coeffs[self.dest] == -2 * UNITY && quant_step == 0);
            // Decoder: after = −2·before + floor(rest) + lsb.
            let t = after - (rest >> 14);
            (-(t >> 1), (t & 1) as u8)
        } else {
            debug_assert!(self.coeffs[self.dest] == -UNITY && after.trailing_zeros() >= quant_step);
            // Decoder: after = −before + (floor(rest) cut to the step).
            (((rest >> 14) & -(1i64 << quant_step)) - after, 0)
        }
    }
}

/// The matrix parameters of a block header: the list a decoder holds from
/// here to the next restart header. `channels` is `max_matrix_chan + 1`.
pub(crate) fn write(w: &mut BitWriter, matrices: &[Matrix], channels: usize, syntax: Syntax) {
    // Decoders read at most 8 under these two sync words.
    debug_assert!(matrices.len() <= 8 && channels <= MAX_CHANNELS);
    w.put(4, matrices.len() as u32);
    for m in matrices {
        debug_assert!(m.dest < channels && m.coeffs[channels..].iter().all(|&c| c == 0));
        let frac = m.frac_bits();
        w.put(4, m.dest as u32);
        w.put(4, frac);
        w.put_bit(m.bypass);
        for &c in &m.coeffs[..channels] {
            w.put_bit(c != 0);
            if c != 0 {
                w.put(frac + 2, (c >> (14 - frac)) as u32 & ((1 << (frac + 2)) - 1));
            }
        }
        match syntax {
            Syntax::A => w.put(2, 0), // no weight on either noise channel
            Syntax::B => w.put(4, 0), // dither shift: none
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coefficients_take_only_the_bits_they_need() {
        // −1 and 181/256: eight fractional bits.
        let m = Matrix::new(1, &[(1, -UNITY), (2, -11_584)], false);
        assert_eq!(m.frac_bits(), 8);
        // −2 alone needs none: the two integer bits say it.
        assert_eq!(Matrix::new(0, &[(0, -2 * UNITY)], true).frac_bits(), 0);
        assert_eq!(Matrix::new(0, &[(0, 6_786)], false).frac_bits(), 13);

        let mut w = BitWriter::default();
        write(&mut w, &[m], 6, Syntax::B);
        // count, dest, frac, bypass; six flags and two 10-bit values; dither.
        assert_eq!(w.bit_len(), 4 + 4 + 4 + 1 + 6 + 2 * 10 + 4);
        w.put(5, 0);
        // 0001 0001 1000 0 | 0 | 1 1100000000 | 1 1101001011 | 0 0 0 | 0000
        assert_eq!(w.into_bytes(), [0b0001_0001, 0b1000_0011, 0b1000_0000, 0b0111_0100, 0b1011_0000, 0b0000_0000]);

        let mut w = BitWriter::default();
        write(&mut w, &[Matrix::new(0, &[(0, -2 * UNITY)], true)], 2, Syntax::A);
        // 0001 0000 0000 1 | 1 10 | 0 | 00
        assert_eq!(w.bit_len(), 13 + 3 + 1 + 2);
        w.put(5, 0);
        assert_eq!(w.into_bytes(), [0b0001_0000, 0b0000_1110, 0b0000_0000]);
    }

    #[test]
    fn invert_gives_what_apply_takes_back() {
        let plain = Matrix::new(0, &[(0, -UNITY), (2, -11_584), (3, 8_192)], false);
        let halved = Matrix::new(0, &[(0, -2 * UNITY), (2, 5_792), (3, -UNITY)], true);
        for (x, c, s) in [(100, 7, 3), (-8_388_608, 8_388_607, -8_388_608), (5, -1, -2), (0, 0, 0), (-77, 12_345, -99)]
        {
            for (m, step) in [(plain, 0), (plain, 4), (halved, 0)] {
                let wanted = [x << step, 0, c << step, s << step];
                let (before, bit) = m.invert(&wanted, step);
                let mut row = wanted;
                row[0] = before as i32;
                m.apply(&mut row, step, i32::from(bit));
                assert_eq!(row, wanted, "{m:?} step {step}");
                assert!(bit == 0 || m.bypass);
            }
        }
    }

    #[test]
    fn apply_is_the_decoders_arithmetic() {
        // −stored + floor(−0.707·c): floor, not rounding towards zero.
        let m = Matrix::new(0, &[(0, -UNITY), (2, -11_584)], false);
        let mut row = [100, 7, 3, 0];
        m.apply(&mut row, 0, 0);
        assert_eq!(row, [-100 - 3, 7, 3, 0], "−2.12 floors to −3");
        // The quantiser step clears low bits of the sum, then the bypassed
        // bit is added.
        let m = Matrix::new(1, &[(1, -2 * UNITY), (0, UNITY)], true);
        let mut row = [5, -8];
        m.apply(&mut row, 2, 1);
        assert_eq!(row, [5, (21 & !3) + 1]);
    }
}
