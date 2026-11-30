//! Check words of the TrueHD bitstream.
//!
//! Polynomials and start values are the ones in Dolby's "TrueHD (MLP) high-level
//! bitstream description" (2018): major sync CRC §4.2.10, substream parity and
//! CRC §4.6.6-4.6.7, restart header CRC §4.7.2, check nibble §4.1.

/// MSB-first CRC over whole bytes.
fn crc_bytes(poly: u32, bits: u32, init: u32, data: &[u8]) -> u32 {
    let top = 1u32 << (bits - 1);
    let mask = ((1u64 << bits) - 1) as u32;
    let mut crc = init;
    for &b in data {
        crc ^= u32::from(b) << (bits - 8);
        for _ in 0..8 {
            crc = if crc & top != 0 { ((crc << 1) ^ poly) & mask } else { (crc << 1) & mask };
        }
    }
    crc
}

/// Major sync CRC: x^16 + x^5 + x^3 + x^2 + 1, register cleared, over every
/// byte of major_sync_info() before the CRC. Stored low byte first once the
/// register is byte-swapped, which is how every known decoder compares it.
pub fn major_sync_crc(info_without_crc: &[u8]) -> u16 {
    let n = info_without_crc.len();
    if n < 2 {
        return 0;
    }
    let crc = crc_bytes(0x002D, 16, 0, &info_without_crc[..n - 2]);
    let crc = ((crc & 0xFF) << 8) | (crc >> 8);
    (crc ^ (u32::from(info_without_crc[n - 2]) | u32::from(info_without_crc[n - 1]) << 8)) as u16
}

/// Substream CRC: x^8 + x^6 + x^5 + x + 1 over the segment, as the byte-wise
/// form of the spec's bit-serial definition (start value 0xA2 there).
pub fn substream_crc(segment: &[u8]) -> u8 {
    let n = segment.len();
    if n == 0 {
        return 0;
    }
    (crc_bytes(0x63, 8, 0x3C, &segment[..n - 1]) as u8) ^ segment[n - 1]
}

/// XOR of all bytes.
pub fn parity(data: &[u8]) -> u8 {
    data.iter().fold(0, |p, b| p ^ b)
}

/// Restart header CRC: x^8 + x^4 + x^3 + x^2 + 1 over the header's bits, from
/// `start_bit` of the segment (2 when the header opens the segment, after
/// block_header_exists and restart_header_exists) for `bit_len` bits, the CRC
/// field excluded. Bits are shifted in one by one with no final flush, as in
/// §4.6.7's algorithm.
pub fn restart_header_crc(segment: &[u8], start_bit: usize, bit_len: usize) -> Option<u8> {
    let end = start_bit + bit_len;
    if segment.len() * 8 < end {
        return None;
    }
    let mut crc: u32 = 0;
    for i in start_bit..end {
        let bit = u32::from(segment[i >> 3] >> (7 - (i & 7)) & 1);
        crc = (crc << 1) | bit;
        if crc & 0x100 != 0 {
            crc ^= 0x11D;
        }
    }
    Some(crc as u8)
}

/// Check nibble: the XOR of every 4-bit nibble of the minor sync (4-byte
/// header plus substream directory) must be 0xF.
pub fn nibble_xor(parts: &[&[u8]]) -> u8 {
    let p = parts.iter().fold(0u8, |p, s| p ^ parity(s));
    ((p >> 4) ^ p) & 0xF
}
