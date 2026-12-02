//! `block()`: the block header.
//!
//! Dolby's public documents stop at the restart header. The block syntax is
//! the one our checker reads (`tools/thdcheck/src/substream.rs`), which was
//! validated against Dolby's own streams. What a header may leave unsaid is
//! taken from those streams too: Dolby's encoder never resends the presence
//! flags, states matrices, output shift and quantiser step only in the block
//! after a restart header and only when they differ from the default, and
//! always sends the state of an IIR filter with the filter
//! (`docs/research/step1-bitstream-core.md` §2,
//! `docs/research/step2-lossless-coding.md` §1).

use crate::bits::BitWriter;
use crate::matrix::{self, Matrix, Syntax};
use crate::predict::{Filter, MAX_IIR};

/// The state an IIR filter starts from, as it is sent: each value in `bits`
/// bits after dropping `shift` low bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IirState {
    pub bits: u32,
    pub shift: u32,
    /// The values a decoder ends up with, newest first.
    pub values: [i32; MAX_IIR],
}

impl IirState {
    /// The closest state to `wanted` that the 4-bit size and shift fields can
    /// express: at most 15 bits per value, low bits dropped as needed.
    pub fn nearest(wanted: &[i32]) -> IirState {
        let width = wanted.iter().map(|&v| 33 - (v ^ (v >> 31)).leading_zeros()).max().unwrap_or(1);
        let all_zero = wanted.iter().all(|&v| v == 0);
        let (bits, shift) = if all_zero { (0, 0) } else { (width.min(15), width.saturating_sub(15)) };
        let mut values = [0; MAX_IIR];
        for (v, &w) in values.iter_mut().zip(wanted) {
            *v = w >> shift << shift;
        }
        IirState { bits, shift, values }
    }
}

/// A new prediction filter for one channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FilterChange {
    pub filter: Filter,
    /// The IIR part is stated: it is new, or the filter before had one that
    /// has to be switched off.
    pub with_iir: bool,
    /// State of the IIR filter, present whenever its order is not zero.
    pub iir_state: Option<IirState>,
}

/// The low `bits` bits of a signed number.
#[inline]
fn signed(bits: u32, v: i32) -> u32 {
    (v as u32) & ((1u32 << bits) - 1)
}

/// One channel's parameters: an optional new filter, an optional new offset,
/// and always the code book and `huff_lsbs`.
pub(crate) fn write_channel_params(
    w: &mut BitWriter,
    change: Option<&FilterChange>,
    offset: Option<i32>,
    book: u32,
    huff_lsbs: u32,
) {
    match change {
        None => w.put(2, 0), // neither filter changes
        Some(c) => {
            let f = &c.filter;
            w.put_bit(true);
            w.put(4, f.fir_order as u32);
            if f.fir_order > 0 {
                let field = f.fir_field();
                w.put(4, f.precision);
                w.put(5, field.bits);
                w.put(3, field.shift);
                for &coeff in &f.fir[..f.fir_order] {
                    w.put(field.bits, signed(field.bits, coeff >> field.shift));
                }
                w.put_bit(false); // a FIR filter carries no state
            }
            w.put_bit(c.with_iir);
            if c.with_iir {
                w.put(4, f.iir_order as u32);
                if f.iir_order > 0 {
                    let field = f.iir_field();
                    w.put(4, f.precision);
                    w.put(5, field.bits);
                    w.put(3, field.shift);
                    for &coeff in &f.iir[..f.iir_order] {
                        w.put(field.bits, signed(field.bits, coeff >> field.shift));
                    }
                    let state = c.iir_state.as_ref().expect("an IIR filter is sent with its state");
                    w.put_bit(true);
                    w.put(4, state.bits);
                    w.put(4, state.shift);
                    if state.bits > 0 {
                        for &v in &state.values[..f.iir_order] {
                            w.put(state.bits, signed(state.bits, v >> state.shift));
                        }
                    }
                }
            }
        }
    }
    w.put_bit(offset.is_some());
    if let Some(offset) = offset {
        w.put(15, signed(15, offset));
    }
    w.put(2, book);
    w.put(5, huff_lsbs);
}

/// What only the block after a restart header states: the matrices, the
/// output shift and the quantiser steps hold until the next restart header.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct RestartParams<'a> {
    /// The substream's primitive matrices, in the order a decoder applies
    /// them, and the syntax its sync word selects.
    pub matrices: &'a [Matrix],
    pub syntax: Syntax,
    /// `max_matrix_chan + 1`.
    pub matrix_channels: usize,
    /// Left shift of every matrix channel on its way out of the decoder.
    pub output_shift: u32,
    /// Quantiser step of every channel from channel 0 to the substream's
    /// last: for its own channels the low bits their samples do not use, for
    /// the channels below them the bits a matrix result is cleared of.
    pub quant_steps: &'a [u32],
}

/// The part of a block header before the channels. The presence flags stay
/// as they are.
///
/// `block_size` is given when it changes. `restart` is given in the block
/// after a restart header; each of its three parts is stated only when it
/// differs from what the restart header left in the decoder (no matrices, no
/// shift, steps of zero), as Dolby's encoder does.
pub(crate) fn write_header_start(w: &mut BitWriter, block_size: Option<usize>, restart: Option<&RestartParams>) {
    w.put_bit(false); // the parameter presence flags stay 0xFF
    w.put_bit(block_size.is_some());
    if let Some(size) = block_size {
        w.put(9, size as u32);
    }
    let r = restart.copied().unwrap_or_default();
    w.put_bit(!r.matrices.is_empty());
    if !r.matrices.is_empty() {
        matrix::write(w, r.matrices, r.matrix_channels, r.syntax);
    }
    w.put_bit(r.output_shift != 0);
    if r.output_shift != 0 {
        for _ in 0..r.matrix_channels {
            w.put(4, r.output_shift);
        }
    }
    let steps = r.quant_steps.iter().any(|&q| q != 0);
    w.put_bit(steps);
    if steps {
        for &q in r.quant_steps {
            w.put(4, q);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_block_header_for_plain_stereo() {
        let mut w = BitWriter::default();
        write_header_start(&mut w, None, Some(&RestartParams::default()));
        for _ in 0..2 {
            w.put_bit(true);
            write_channel_params(&mut w, None, None, 0, 24);
        }
        // 0 0 0 0 0, then twice 1 0 0 0 00 11000.
        assert_eq!(w.bit_len(), 5 + 2 * 11);
        w.put(5, 0);
        assert_eq!(w.into_bytes(), [0b0000_0100, 0b0001_1000, 0b1000_0011, 0b0000_0000]);
    }

    #[test]
    fn filters_offset_and_state_take_the_bits_the_syntax_gives_them() {
        let filter = Filter {
            fir_order: 2,
            iir_order: 1,
            precision: 10,
            fir: [1800, -960, 0, 0, 0, 0, 0, 0],
            iir: [-384, 0, 0, 0],
        };
        // FIR: 1800 and −960 share three low zero bits: 225 and −120, 9 bits.
        assert_eq!((filter.fir_field().bits, filter.fir_field().shift), (9, 3));
        assert_eq!((filter.iir_field().bits, filter.iir_field().shift), (3, 7));
        let state = IirState::nearest(&[-70_000]);
        assert_eq!((state.bits, state.shift, state.values[0]), (15, 3, -70_000));
        let change = FilterChange { filter, with_iir: true, iir_state: Some(state) };
        let mut w = BitWriter::default();
        write_channel_params(&mut w, Some(&change), Some(-3), 2, 13);
        let fir = 1 + 4 + 4 + 5 + 3 + 2 * 9 + 1;
        let iir = 1 + 4 + 4 + 5 + 3 + 3 + 1 + 4 + 4 + 15;
        assert_eq!(w.bit_len(), fir + iir + 1 + 15 + 2 + 5);

        // Switching both filters off states two orders of zero.
        let off = FilterChange { filter: Filter::NONE, with_iir: true, iir_state: None };
        let mut w = BitWriter::default();
        write_channel_params(&mut w, Some(&off), None, 0, 24);
        assert_eq!(w.bit_len(), 5 + 5 + 1 + 2 + 5);
    }

    #[test]
    fn an_iir_state_keeps_at_most_15_bits() {
        assert_eq!(IirState::nearest(&[0, 0]), IirState { bits: 0, shift: 0, values: [0; 4] });
        let s = IirState::nearest(&[5, -3]);
        assert_eq!((s.bits, s.shift, s.values), (4, 0, [5, -3, 0, 0]));
        let s = IirState::nearest(&[1 << 20, -12_345]);
        assert_eq!((s.bits, s.shift), (15, 7));
        assert_eq!(s.values, [1 << 20, -12_345 >> 7 << 7, 0, 0]);
    }

    #[test]
    fn header_start_states_block_size_and_steps_only_when_given() {
        let mut w = BitWriter::default();
        let restart = RestartParams { quant_steps: &[8, 8], matrix_channels: 2, ..RestartParams::default() };
        write_header_start(&mut w, Some(32), Some(&restart));
        assert_eq!(w.bit_len(), 5 + 9 + 8);
        w.put(2, 0);
        // 0 1 000100000 0 0 1 1000 1000
        assert_eq!(w.into_bytes(), [0b0100_0100, 0b0000_0110, 0b0010_0000]);
    }

    #[test]
    fn header_start_states_matrices_and_shift_after_a_restart() {
        use crate::matrix::UNITY;
        let matrices = [Matrix::new(0, &[(0, -UNITY), (2, -11_584)], false)];
        let restart = RestartParams {
            matrices: &matrices,
            syntax: Syntax::B,
            matrix_channels: 6,
            output_shift: 2,
            quant_steps: &[6, 6, 6, 0, 6, 6],
        };
        let mut w = BitWriter::default();
        write_header_start(&mut w, None, Some(&restart));
        // Two flags, the matrix flag and its list, the shift flag and six
        // shifts, the step flag and six steps.
        let list = 4 + 4 + 4 + 1 + 6 + 2 * 10 + 4;
        assert_eq!(w.bit_len(), 2 + 1 + list + 1 + 6 * 4 + 1 + 6 * 4);
    }
}
