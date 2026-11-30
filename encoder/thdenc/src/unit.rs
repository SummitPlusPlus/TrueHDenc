//! `access_unit()` and `substream_segment()` (Dolby 2018, §3.3, §4.1, §4.5,
//! §4.6).

use crate::bits::BitWriter;
use crate::check;
use crate::format::MAX_ACCESS_UNIT_WORDS;
use crate::sync::MAJOR_SYNC_BYTES;

/// `terminatorA` (2018, §4.6.1).
const TERMINATOR_A: u32 = 0x348D3;
/// `terminatorB` (2018, §4.6.5).
const TERMINATOR_B: u32 = 0x1234;

/// Finish a substream segment whose blocks are in `w`: the last block's
/// `last_block_in_segment` bit must already be written.
///
/// Pads to a 16-bit boundary, adds the end-of-stream marker when this is the
/// last access unit (`end_of_stream` is the number of sample periods of
/// padding in it), then the parity and CRC bytes. The returned bytes are what
/// the substream directory's end pointer counts.
pub(crate) fn finish_segment(mut w: BitWriter, end_of_stream: Option<usize>) -> Vec<u8> {
    w.align16();
    if let Some(zero_samples) = end_of_stream {
        w.put(18, TERMINATOR_A);
        if zero_samples > 0 {
            debug_assert!(zero_samples < 1 << 13);
            w.put_bit(true); // zero_samples_indicated
            w.put(13, zero_samples as u32);
        } else {
            w.put_bit(false);
            w.put(13, TERMINATOR_B);
        }
    }
    let mut bytes = w.into_bytes();
    let (parity, crc) = (check::substream_parity(&bytes), check::substream_crc(&bytes));
    bytes.push(parity);
    bytes.push(crc);
    bytes
}

/// Put an access unit together: MLP sync, the major sync when there is one,
/// the substream directory and the segments. Returns `None` when the unit
/// would be longer than `access_unit_length` can say.
///
/// Every segment gets `crc_present`, no segment carries the extra directory
/// word (dynamic range control), and there is no `EXTRA_DATA`.
pub(crate) fn assemble(
    input_timing: u16,
    major_sync: Option<&[u8; MAJOR_SYNC_BYTES]>,
    segments: &[Vec<u8>],
) -> Option<Vec<u8>> {
    let body: usize = segments.iter().map(Vec::len).sum();
    let total = 4 + major_sync.map_or(0, |m| m.len()) + 2 * segments.len() + body;
    debug_assert_eq!(total % 2, 0);
    if total / 2 > MAX_ACCESS_UNIT_WORDS {
        return None;
    }

    let mut directory = BitWriter::with_capacity(2 * segments.len());
    let mut end = 0;
    for segment in segments {
        end += segment.len() / 2;
        directory.put_bit(false); // extra_substream_word
        directory.put_bit(major_sync.is_none()); // restart_nonexistent
        directory.put_bit(true); // crc_present
        directory.put_bit(false); // reserved
        directory.put(12, end as u32); // substream_end_ptr, in words from the end of the directory
    }
    let directory = directory.into_bytes();

    let words = total / 2;
    let mut header = [(words >> 8) as u8, words as u8, (input_timing >> 8) as u8, input_timing as u8];
    // The check nibble covers what a minor sync also has: these four bytes
    // and the directory, not major_sync_info() (2018, §4.1).
    header[0] |= check::check_nibble(&[&header, &directory]) << 4;

    let mut unit = Vec::with_capacity(total);
    unit.extend_from_slice(&header);
    if let Some(m) = major_sync {
        unit.extend_from_slice(m);
    }
    unit.extend_from_slice(&directory);
    for segment in segments {
        unit.extend_from_slice(segment);
    }
    debug_assert_eq!(unit.len(), total);
    Some(unit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nibbles_xor(bytes: &[u8]) -> u8 {
        let x = bytes.iter().fold(0, |x, &b| x ^ b);
        (x >> 4) ^ (x & 0xF)
    }

    #[test]
    fn minor_unit_layout_and_check_nibble() {
        let seg = vec![0x12, 0x34, 0x56, 0x78];
        let u = assemble(0xFFD8, None, std::slice::from_ref(&seg)).unwrap();
        assert_eq!(u.len(), 10);
        assert_eq!(u[0] & 0x0F, 0);
        assert_eq!(u[1], 5);
        assert_eq!(u[2..4], [0xFF, 0xD8]);
        // restart_nonexistent and crc_present set, end pointer 2 words.
        assert_eq!(u[4..6], [0x60, 0x02]);
        assert_eq!(nibbles_xor(&u[..6]), 0xF);
        assert_eq!(u[6..], seg[..]);
    }

    #[test]
    fn major_unit_keeps_the_major_sync_out_of_the_check_nibble() {
        let ms = [0xA5u8; MAJOR_SYNC_BYTES];
        let u = assemble(7, Some(&ms), &[vec![1, 2], vec![3, 4, 5, 6]]).unwrap();
        assert_eq!(u.len(), 4 + 28 + 4 + 6);
        assert_eq!(u[4..32], ms);
        // Restart present; end pointers are cumulative: 1 word, then 3.
        assert_eq!(u[32..36], [0x20, 0x01, 0x20, 0x03]);
        assert_eq!(nibbles_xor(&u[..4]) ^ nibbles_xor(&u[32..36]), 0xF);
    }

    #[test]
    fn a_unit_longer_than_the_length_field_is_refused() {
        assert!(assemble(0, None, &[vec![0; 8184]]).is_some());
        assert!(assemble(0, None, &[vec![0; 8186]]).is_none());
    }

    #[test]
    fn end_of_stream_marker_follows_the_padding() {
        let mut w = BitWriter::default();
        w.put(3, 0b101);
        let plain = finish_segment(w.clone(), Some(0));
        assert_eq!(plain[..6], [0xA0, 0x00, 0xD2, 0x34, 0xD2, 0x34]);
        assert_eq!(plain[6], check::substream_parity(&plain[..6]));
        assert_eq!(plain[7], check::substream_crc(&plain[..6]));
        let padded = finish_segment(w.clone(), Some(39));
        // terminatorA, zero_samples_indicated, 13 bits of 39.
        assert_eq!(padded[2..6], [0xD2, 0x34, 0xE0, 0x27]);
        assert_eq!(finish_segment(w, None).len(), 4);
    }
}
