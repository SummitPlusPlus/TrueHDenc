//! `restart_header()` (Dolby 2018, §3.3 and §4.7.2) and the high-resolution
//! output timing field carried in it.

use crate::bits::BitWriter;
use crate::check::{shift_in, RESTART_HEADER_POLY};

/// `restart_sync_word` (2018, Table 20).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SyncWord {
    /// 0x31EA: the only word permitted in substream 0.
    A = 0x31EA,
    /// 0x31EB: permitted in substreams 1 and 2, and the word Dolby's encoder
    /// writes there. Its matrices carry a dither shift instead of weights
    /// for two noise channels (`matrix::Syntax`).
    B = 0x31EB,
}

#[derive(Debug, Clone)]
pub(crate) struct RestartHeader<'a> {
    pub sync_word: SyncWord,
    /// Sample number of the first sample of this block, modulo 65536.
    pub output_timing: u16,
    pub min_chan: u32,
    pub max_chan: u32,
    pub max_matrix_chan: u32,
    pub dither_shift: u32,
    pub dither_seed: u32,
    pub max_shift: u32,
    pub max_lsbs: u32,
    pub max_bits: u32,
    /// Check word of the restart interval that ends here.
    pub lossless_check: u8,
    /// This header's bit of the high-resolution output timing field.
    pub hires_output_timing: bool,
    /// Output position of each matrix channel.
    pub ch_assign: &'a [u32],
}

impl RestartHeader<'_> {
    /// Write the header and its CRC. The CRC covers every bit of the header
    /// before it (2018, §4.7.2), wherever the header sits in the segment.
    pub fn write(&self, w: &mut BitWriter) {
        debug_assert_eq!(self.ch_assign.len() as u32, self.max_matrix_chan + 1);
        let mut crc = 0u32;
        let mut put = |bits: u32, value: u32| {
            crc = shift_in(crc, RESTART_HEADER_POLY, 8, bits, value);
            w.put(bits, value);
        };
        put(14, self.sync_word as u32);
        put(16, u32::from(self.output_timing));
        put(4, self.min_chan);
        put(4, self.max_chan);
        put(4, self.max_matrix_chan);
        put(4, self.dither_shift);
        put(23, self.dither_seed);
        put(4, self.max_shift);
        put(5, self.max_lsbs);
        put(5, self.max_bits);
        put(5, self.max_bits);
        put(1, 0); // error_protect: no block_data_bits, no block_header_CRC
        put(8, u32::from(self.lossless_check));
        // The 16 bits Dolby's text calls reserved. The first is the
        // high-resolution output timing bit; the rest stay zero.
        put(1, u32::from(self.hires_output_timing));
        put(15, 0);
        for &a in self.ch_assign {
            put(6, a);
        }
        w.put(8, crc);
    }
}

/// Writer for the high-resolution output timing field.
///
/// `output_timing` wraps every 65,536 samples. One bit of every restart
/// header carries, serially, the upper 16 bits of the 32-bit sample number, so
/// a decoder can recover the absolute position. Dolby's text lists the bit as
/// reserved; the serialisation is the one the truehdd project worked out
/// (`truehd/src/utils/timing.rs`, Apache-2.0) and our checker follows
/// (`tools/thdcheck/src/hires.rs`). Read from the decoder's side:
///
/// * five 0 bits separate two fields, and five 0 bits precede the first;
/// * a field opens with a 1, then carries the value's binary digits, most
///   significant first and without leading zeros, with a 1 stuffed in after
///   every run of four 0 digits so that five 0 bits never occur inside;
/// * a closing 1 follows the last digit (or its stuffed 1).
///
/// The value is the upper half of the sample number of the access unit that
/// carries the field's opening bit.
#[derive(Debug, Clone)]
pub(crate) struct HiresTiming {
    /// Bits still to send, next one at the top of the low `len` bits.
    bits: u64,
    len: u32,
}

impl HiresTiming {
    pub fn new() -> Self {
        // The five 0 bits before the first field.
        Self { bits: 0, len: 5 }
    }

    /// The bit for the restart header of the access unit whose first sample
    /// is number `sample_number` (taken modulo 2^32).
    pub fn next_bit(&mut self, sample_number: u64) -> bool {
        if self.len == 0 {
            let (bits, len) = Self::field((sample_number >> 16) as u32 & 0xFFFF);
            self.bits = bits;
            self.len = len;
        }
        self.len -= 1;
        self.bits >> self.len & 1 != 0
    }

    /// One complete field for `value`, with the five 0 bits that end it.
    fn field(value: u32) -> (u64, u32) {
        let (mut bits, mut len) = (1u64, 1u32);
        let mut zeros = 0;
        let digits = 32 - value.leading_zeros();
        for i in (0..digits).rev() {
            let digit = u64::from(value >> i & 1);
            bits = bits << 1 | digit;
            len += 1;
            zeros = if digit == 0 { zeros + 1 } else { 0 };
            if zeros == 4 {
                bits = bits << 1 | 1;
                len += 1;
                zeros = 0;
            }
        }
        // Closing 1, then five 0 bits.
        ((bits << 1 | 1) << 5, len + 6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The decoder's side of the field, as a plain state machine: the rules of
    /// truehdd's `HiresOutputTimingState` and our checker's `HiresState`,
    /// reduced to "what value does this bit sequence carry". Returns every
    /// completed value with the index of its opening bit, or `Err` at the
    /// first malformed bit.
    fn decode(bits: &[bool]) -> Result<Vec<(usize, u32)>, usize> {
        let mut out = Vec::new();
        let (mut state, mut value, mut start) = (0u32, 0u32, 0usize);
        for (i, &bit) in bits.iter().enumerate() {
            match state {
                0 => state = u32::from(!bit),
                1..=4 => state = if bit { 0 } else { state + 1 },
                5 => {
                    if !bit {
                        return Err(i);
                    }
                    (state, value, start) = (6, 0, i);
                }
                6..=10 => {
                    if bit {
                        value <<= state - 6;
                        state = if state == 10 { 6 } else { 11 };
                    } else if state == 10 {
                        return Err(i);
                    } else {
                        state += 1;
                    }
                }
                _ => {
                    if bit {
                        let k = state - 10;
                        value = (value << k) + (1 << (k - 1));
                        state = if state == 15 { 6 } else { 11 };
                    } else if state == 15 {
                        out.push((start, value));
                        state = 5;
                    } else {
                        state += 1;
                    }
                }
            }
        }
        Ok(out)
    }

    fn bits_of(field: (u64, u32)) -> Vec<bool> {
        (0..field.1).rev().map(|i| field.0 >> i & 1 != 0).collect()
    }

    #[test]
    fn small_values_have_the_shortest_fields() {
        let s = |v: u32| bits_of(HiresTiming::field(v)).iter().map(|&b| if b { '1' } else { '0' }).collect::<String>();
        assert_eq!(s(0), "1100000");
        assert_eq!(s(1), "11100000");
        assert_eq!(s(0b101011), "1101011100000");
        // A stuffed 1 after four 0 digits, also when they end the value.
        assert_eq!(s(0b10000), "1100001100000");
        assert_eq!(s(0b100000), "11000010100000");
    }

    #[test]
    fn every_16_bit_value_survives_the_decoder() {
        for value in 0..=0xFFFFu32 {
            let mut bits = vec![false; 5];
            bits.extend(bits_of(HiresTiming::field(value)));
            bits.extend(bits_of(HiresTiming::field(value ^ 0x5A5A)));
            assert_eq!(
                decode(&bits),
                Ok(vec![(5, value), (bits.len() - bits_of(HiresTiming::field(value ^ 0x5A5A)).len(), value ^ 0x5A5A)]),
                "value {value}"
            );
        }
    }

    #[test]
    fn fields_carry_the_position_of_their_opening_bit() {
        // One restart header every 128 access units of 40 samples.
        let mut t = HiresTiming::new();
        let step = 128 * 40u64;
        let bits: Vec<bool> = (0..4000u64).map(|i| t.next_bit(i * step)).collect();
        let fields = decode(&bits).expect("well formed");
        assert!(fields.len() > 200);
        assert_eq!(fields[0], (5, 0));
        for &(index, value) in &fields {
            assert_eq!(u64::from(value), (index as u64 * step) >> 16);
        }
        // The sample number wraps at 2^32.
        let mut t = HiresTiming { bits: 0, len: 0 };
        let bits: Vec<bool> = (0..40).map(|i| t.next_bit((1 << 32) + (3 << 16) + i)).collect();
        assert_eq!(decode(&[vec![false; 5], bits].concat()).unwrap()[0], (5, 3));
    }

    #[test]
    fn header_crc_covers_the_header_bits_only() {
        let h = RestartHeader {
            sync_word: SyncWord::A,
            output_timing: 0x1234,
            min_chan: 0,
            max_chan: 1,
            max_matrix_chan: 1,
            dither_shift: 0,
            dither_seed: 0,
            max_shift: 0,
            max_lsbs: 24,
            max_bits: 24,
            lossless_check: 0x5A,
            hires_output_timing: true,
            ch_assign: &[0, 1],
        };
        // The same header behind two and behind nine leading bits.
        let crc_at = |lead: u32| {
            let mut w = BitWriter::default();
            w.put(lead, (1 << lead) - 1);
            h.write(&mut w);
            let len = w.bit_len();
            w.align16();
            let bytes = w.into_bytes();
            let bit = |i: usize| u32::from(bytes[i >> 3] >> (7 - (i & 7)) & 1);
            assert_eq!(len - lead as usize, 113 + 2 * 6 + 8);
            let serial = (lead as usize..len - 8).fold(0, |r, i| shift_in(r, RESTART_HEADER_POLY, 8, 1, bit(i)));
            let stored = (len - 8..len).fold(0, |v, i| v << 1 | bit(i));
            assert_eq!(serial, stored);
            stored
        };
        assert_eq!(crc_at(2), crc_at(9));
    }
}
