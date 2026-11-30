//! Check words of the TrueHD bitstream.
//!
//! Dolby defines all three CRCs the same way (2018, §4.2.10, §4.6.7, §4.7.2):
//! the bits are shifted into a register from the right, and whenever a bit
//! falls out at the top the polynomial is subtracted. The check word is the
//! register after the last bit, with no zero bits flushed through afterwards.
//! In other words it is the remainder of `start · x^n + message` divided by
//! the polynomial.

/// Shift the low `bits` bits of `value` into `register`, most significant
/// first. `poly` includes its top term (bit `width`).
#[inline]
pub(crate) fn shift_in(register: u32, poly: u32, width: u32, bits: u32, value: u32) -> u32 {
    let mut r = register;
    for i in (0..bits).rev() {
        r = (r << 1) | (value >> i & 1);
        if r >> width & 1 != 0 {
            r ^= poly;
        }
    }
    r
}

/// x^16 + x^5 + x^3 + x^2 + 1 (2018, §4.2.10).
const MAJOR_SYNC_POLY: u32 = 0x1_002D;
/// x^8 + x^4 + x^3 + x^2 + 1 (2018, §4.7.2).
pub(crate) const RESTART_HEADER_POLY: u32 = 0x11D;
/// x^8 + x^6 + x^5 + x + 1 (2018, §4.6.7).
const SUBSTREAM_POLY: u32 = 0x163;
const SUBSTREAM_START: u8 = 0xA2;

/// `major_sync_info_CRC` over the bytes of `major_sync_info()` before it.
pub(crate) fn major_sync_crc(info_without_crc: &[u8]) -> u16 {
    info_without_crc.iter().fold(0, |r, &b| shift_in(r, MAJOR_SYNC_POLY, 16, 8, u32::from(b))) as u16
}

/// `x · 2^8` modulo the substream polynomial, for every byte `x`: shifting a
/// whole byte into the register is then one lookup and one XOR.
const SUBSTREAM_TABLE: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut x = 0;
    while x < 256 {
        let mut r = x as u32;
        let mut i = 0;
        while i < 8 {
            r <<= 1;
            if r & 0x100 != 0 {
                r ^= SUBSTREAM_POLY;
            }
            i += 1;
        }
        t[x] = r as u8;
        x += 1;
    }
    t
};

/// `substream_CRC` over the bytes of `substream_segment()`.
pub(crate) fn substream_crc(segment: &[u8]) -> u8 {
    segment.iter().fold(SUBSTREAM_START, |r, &b| SUBSTREAM_TABLE[r as usize] ^ b)
}

/// `substream_parity`: every byte of the segment XORed together, then with
/// 0xA9 so that a stream of zeros fails the check (2018, §4.6.6).
pub(crate) fn substream_parity(segment: &[u8]) -> u8 {
    segment.iter().fold(0xA9, |p, &b| p ^ b)
}

/// `check_nibble` for an MLP sync whose other nibbles XOR to `others`: the
/// XOR of every nibble, this one included, must be 0xF (2018, §4.1).
pub(crate) fn check_nibble(parts: &[&[u8]]) -> u8 {
    let x = parts.iter().flat_map(|p| p.iter()).fold(0u8, |x, &b| x ^ b);
    ((x >> 4) ^ x ^ 0xF) & 0xF
}

/// The lossless check of one restart interval.
///
/// Not in Dolby's public text beyond the field name. The rule is the one our
/// checker verified on Dolby's own streams (`docs/research/strict-checker.md`,
/// "Also confirmed"): every output sample, as 24 bits, is shifted left by its
/// matrix channel number modulo 8 and XORed into one word, and the word is
/// folded to 8 bits. The value goes into the *next* restart header.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct LosslessCheck(u32);

impl LosslessCheck {
    #[inline]
    pub fn add(&mut self, matrix_channel: usize, sample: i32) {
        self.0 ^= (sample as u32 & 0xFF_FFFF) << (matrix_channel & 7);
    }

    pub fn value(self) -> u8 {
        let x = self.0 ^ (self.0 >> 16);
        (x ^ (x >> 8)) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first major sync of Dolby's own 7.1 encode
    /// (`tests/reference/sample_7.1_TrueHD.mka`, bytes 4 to 31 of the stream).
    const DOLBY_MAJOR_SYNC: [u8; 28] = [
        0xF8, 0x72, 0x6F, 0xBA, 0x00, 0x57, 0x80, 0x4F, 0xB7, 0x52, 0x00, 0x00, 0x00, 0x00, 0x86, 0x1E, 0x30, 0x7C,
        0x00, 0x3E, 0x4B, 0x4F, 0xE4, 0x07, 0xE3, 0x00, 0x47, 0xD9,
    ];

    #[test]
    fn major_sync_crc_matches_dolbys_stream() {
        let stored = u16::from(DOLBY_MAJOR_SYNC[26]) << 8 | u16::from(DOLBY_MAJOR_SYNC[27]);
        assert_eq!(major_sync_crc(&DOLBY_MAJOR_SYNC[..26]), stored);
    }

    #[test]
    fn substream_crc_table_equals_the_bit_serial_definition() {
        let data: Vec<u8> = (0..=255u8).map(|i| i.wrapping_mul(167).wrapping_add(13)).collect();
        let serial = data.iter().fold(u32::from(SUBSTREAM_START), |r, &b| shift_in(r, SUBSTREAM_POLY, 8, 8, b.into()));
        assert_eq!(u32::from(substream_crc(&data)), serial);
        // An empty segment leaves the start value.
        assert_eq!(substream_crc(&[]), 0xA2);
    }

    #[test]
    fn parity_fails_on_all_zeros() {
        assert_eq!(substream_parity(&[0, 0, 0, 0]), 0xA9);
        assert_eq!(substream_parity(&[0x12, 0x34]), 0xA9 ^ 0x26);
    }

    #[test]
    fn check_nibble_makes_all_nibbles_xor_to_f() {
        let header = [0x00, 0x7B, 0xFF, 0xD8];
        let dir = [0x60, 0x79];
        let n = check_nibble(&[&header, &dir]);
        let all = header.iter().chain(&dir).fold(n << 4, |x, &b| x ^ b);
        assert_eq!((all >> 4) ^ (all & 0xF), 0xF);
    }

    #[test]
    fn lossless_check_shifts_by_channel_and_folds() {
        let mut c = LosslessCheck::default();
        assert_eq!(c.value(), 0);
        c.add(0, 0x12_3456);
        assert_eq!(c.value(), 0x12 ^ 0x34 ^ 0x56);
        // The same sample on channel 1 cancels only if it is shifted by one.
        c.add(1, 0x12_3456 >> 1);
        assert_eq!(c.value(), 0);
        // Negative samples are taken as 24-bit two's complement.
        let mut c = LosslessCheck::default();
        c.add(0, -1);
        assert_eq!(c.value(), 0xFF);
    }
}
