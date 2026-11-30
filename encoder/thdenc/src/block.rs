//! `block()`: block header and block data.
//!
//! Dolby's public documents stop at the restart header. The block syntax is
//! the one our checker reads (`tools/thdcheck/src/substream.rs`), which was
//! validated against Dolby's own streams. What a block header may leave
//! unsaid after a restart header is taken from those streams too: Dolby's
//! encoder does not resend the presence flags, sends neither prediction
//! filter when there is none, and sends `output_shift` only when it is not
//! zero (`docs/research/step1-bitstream-core.md` §2).
//!
//! Step 1 writes plain coding only: no prediction filter, no Huffman code,
//! every sample as 24 bits.

use crate::bits::BitWriter;

/// Bits per sample in plain coding: the full 24-bit word.
pub(crate) const PLAIN_LSBS: u32 = 24;

/// The block header that follows a restart header, for a substream whose
/// channels `min_chan..=max_chan` are all sent in plain coding with no
/// matrix.
///
/// A restart header puts every decoding parameter back to its default: all
/// eight kinds of parameter may change, block size 8, no matrices, no output
/// shift, quantiser step 0, no filters, Huffman offset 0, no code book,
/// 24 LSB bits. The header states the block size and, as Dolby's encoder
/// does, each channel's coding parameters, and leaves the other defaults
/// alone.
pub(crate) fn write_restart_block_header(w: &mut BitWriter, block_size: usize, min_chan: u32, max_chan: u32) {
    w.put_bit(false); // the parameter presence flags stay 0xFF
    w.put_bit(true); // block size follows
    w.put(9, block_size as u32);
    w.put_bit(false); // matrix parameters: none, the default
    w.put_bit(false); // output_shift: 0 for every channel, the default
    w.put_bit(false); // quantiser step size: 0 for every channel, the default
    for _ in min_chan..=max_chan {
        w.put_bit(true); // channel parameters follow
        w.put_bit(false); // FIR filter: none, the default
        w.put_bit(false); // IIR filter: none, the default
        w.put_bit(false); // Huffman offset: 0, the default
        w.put(2, 0); // code book: none
        w.put(5, PLAIN_LSBS);
    }
}

/// Block data in plain coding: for every sample period, every channel's
/// sample as a 24-bit number offset by 2^23.
///
/// With no code book, a decoder reads `huff_lsbs` bits and subtracts
/// 2^(huff_lsbs − 1), so the stored number is the sample plus 2^23.
/// `samples` is interleaved and holds whole sample periods of 24-bit values.
pub(crate) fn write_plain_block_data(w: &mut BitWriter, samples: &[i32]) {
    for &s in samples {
        debug_assert!((-(1 << 23)..1 << 23).contains(&s));
        w.put(PLAIN_LSBS, (s + (1 << 23)) as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_samples_are_offset_binary() {
        let mut w = BitWriter::default();
        write_plain_block_data(&mut w, &[-(1 << 23), -1, 0, (1 << 23) - 1]);
        assert_eq!(w.into_bytes(), [0, 0, 0, 0x7F, 0xFF, 0xFF, 0x80, 0, 0, 0xFF, 0xFF, 0xFF]);
    }

    #[test]
    fn restart_block_header_for_stereo() {
        let mut w = BitWriter::default();
        write_restart_block_header(&mut w, 40, 0, 1);
        // 0 1 000101000 0 0 0, then twice 1 0 0 0 00 11000.
        assert_eq!(w.bit_len(), 14 + 2 * 11);
        w.put(4, 0);
        assert_eq!(w.into_bytes(), [0b0100_0101, 0b0000_0010, 0b0000_1100, 0b0100_0001, 0b1000_0000]);
    }
}
