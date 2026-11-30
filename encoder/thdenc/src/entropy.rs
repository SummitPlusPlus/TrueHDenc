//! Entropy coding of one channel's residuals: the three Huffman code books,
//! the plain LSB bits behind every code, and the offset.
//!
//! A decoder turns what it reads back into a residual like this (our checker,
//! `tools/thdcheck/src/substream.rs`, `read_block_data`):
//!
//! ```text
//! value    = (symbol << lsb_bits) + lsb          symbol is 0 without a code book
//! residual = (value + huff_offset − bias) << quant_step
//! ```
//!
//! `lsb_bits` is `huff_lsbs − quant_step`, and `bias` centres each book on
//! zero: `(7 << lsb_bits) + (1 << (lsb_bits + 2 − book))` for book 1 to 3 and
//! `1 << (lsb_bits − 1)` without a book, a term being left out when its shift
//! would be negative. Here a residual is always counted in units of the
//! quantiser step (`residual >> quant_step`), so the step itself never
//! appears.
//!
//! There is no escape code. A block's `lsb_bits` therefore has to be large
//! enough for its largest residual, and the best choice is the cheapest of
//! the few that fit, found by counting the bits of each.
//!
//! What Dolby's encoder is seen to do sets two limits here
//! (`docs/research/step2-lossless-coding.md` §1): an offset other than zero
//! is only ever combined with plain coding, never with a code book.

use crate::bits::BitWriter;

/// `(code, length)` of every symbol of the three code books. Symbol 7 stands
/// for zero. The same tables as our checker's.
const BOOKS: [&[(u16, u8)]; 3] = [
    &[
        (0x01, 9),
        (0x01, 8),
        (0x01, 7),
        (0x01, 6),
        (0x01, 5),
        (0x01, 4),
        (0x01, 3),
        (0x04, 3),
        (0x05, 3),
        (0x06, 3),
        (0x07, 3),
        (0x03, 3),
        (0x05, 4),
        (0x09, 5),
        (0x11, 6),
        (0x21, 7),
        (0x41, 8),
        (0x81, 9),
    ],
    &[
        (0x01, 9),
        (0x01, 8),
        (0x01, 7),
        (0x01, 6),
        (0x01, 5),
        (0x01, 4),
        (0x01, 3),
        (0x02, 2),
        (0x03, 2),
        (0x03, 3),
        (0x05, 4),
        (0x09, 5),
        (0x11, 6),
        (0x21, 7),
        (0x41, 8),
        (0x81, 9),
    ],
    &[
        (0x01, 9),
        (0x01, 8),
        (0x01, 7),
        (0x01, 6),
        (0x01, 5),
        (0x01, 4),
        (0x01, 3),
        (0x01, 1),
        (0x03, 3),
        (0x05, 4),
        (0x09, 5),
        (0x11, 6),
        (0x21, 7),
        (0x41, 8),
        (0x81, 9),
    ],
];

/// Code lengths per book, padded with zeros.
const LENGTHS: [[u8; 18]; 3] = {
    let mut t = [[0u8; 18]; 3];
    let mut b = 0;
    while b < 3 {
        let mut s = 0;
        while s < BOOKS[b].len() {
            t[b][s] = BOOKS[b][s].1;
            s += 1;
        }
        b += 1;
    }
    t
};

/// Largest `huff_lsbs` a decoder accepts, and the width a residual must fit.
pub(crate) const MAX_HUFF_LSBS: u32 = 24;
/// `huff_offset` is a signed 15-bit field.
const OFFSET_MIN: i32 = -(1 << 14);
const OFFSET_MAX: i32 = (1 << 14) - 1;
/// How many values of `lsb_bits`, from the smallest that fits, are costed.
const LSB_CHOICES: u32 = 5;

/// How one channel's residuals are coded: what a decoder holds after reading
/// the channel's parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Coding {
    /// 0 for plain coding, 1 to 3 for a Huffman code book.
    pub book: u32,
    /// Plain bits per sample: `huff_lsbs` minus the quantiser step.
    pub lsb_bits: u32,
    /// `huff_offset`, in units of the quantiser step.
    pub offset: i32,
}

impl Coding {
    /// What a restart header leaves behind: plain 24-bit samples.
    pub const RESTART: Coding = Coding { book: 0, lsb_bits: MAX_HUFF_LSBS, offset: 0 };

    /// Plain coding wide enough for any 24-bit sample at quantiser step `q`.
    pub fn plain(q: u32) -> Coding {
        Coding { book: 0, lsb_bits: MAX_HUFF_LSBS - q, offset: 0 }
    }

    /// The number added to a residual before it is split into symbol and LSBs.
    #[inline]
    fn bias(self) -> i64 {
        let l = self.lsb_bits;
        let half = |shift: i64| if shift >= 0 { 1i64 << shift } else { 0 };
        match self.book {
            0 => half(i64::from(l) - 1),
            b => (7i64 << l) + half(i64::from(l) + 2 - i64::from(b)),
        }
    }

    /// Bits `units` take in this coding, or `None` when one of them cannot be
    /// expressed.
    pub fn cost(self, units: &[i32]) -> Option<u32> {
        let add = self.bias() - i64::from(self.offset);
        let l = self.lsb_bits;
        if self.book == 0 {
            let limit = 1i64 << l;
            return units.iter().all(|&u| (0..limit).contains(&(i64::from(u) + add))).then_some(l * units.len() as u32);
        }
        let lengths = &LENGTHS[self.book as usize - 1];
        let mut bits = l * units.len() as u32;
        for &u in units {
            let symbol = (i64::from(u) + add) >> l;
            if !(0..18).contains(&symbol) || lengths[symbol as usize] == 0 {
                return None;
            }
            bits += u32::from(lengths[symbol as usize]);
        }
        Some(bits)
    }

    /// Write one residual. It must be one that [`cost`](Self::cost) accepts.
    #[inline]
    pub fn write(self, w: &mut BitWriter, unit: i32) {
        let value = i64::from(unit) + self.bias() - i64::from(self.offset);
        let l = self.lsb_bits;
        if self.book > 0 {
            let (code, len) = BOOKS[self.book as usize - 1][(value >> l) as usize];
            w.put(u32::from(len), u32::from(code));
        }
        if l > 0 {
            w.put(l, (value & ((1i64 << l) - 1)) as u32);
        }
    }
}

/// The cheapest coding for `units`, with its cost in bits of block data.
///
/// `current` is the offset the decoder holds: sending another one costs 15
/// bits, which `offset_bits` charges, so that a coding that keeps the offset
/// wins a tie. `max_lsb_bits` is `24 − quant_step`. Every residual must fit
/// `max_lsb_bits` signed bits; then plain coding at that width always exists
/// and the result is never worse than it.
pub(crate) fn best(units: &[i32], current_offset: i32, max_lsb_bits: u32) -> (Coding, u32) {
    let (lo, hi) = units.iter().fold((i32::MAX, i32::MIN), |(lo, hi), &u| (lo.min(u), hi.max(u)));
    let (lo, hi) = if units.is_empty() { (0, 0) } else { (i64::from(lo), i64::from(hi)) };
    let n = units.len() as u32;
    let mut best = (Coding::plain(MAX_HUFF_LSBS - max_lsb_bits), u32::MAX);
    let mut consider = |coding: Coding, data_bits: u32| {
        let total = data_bits + offset_bits(coding.offset, current_offset);
        if total < best.1 {
            best = (coding, total);
        }
    };

    // Plain coding: the narrowest field that spans the block, placed with the
    // offset. Any offset from hi − 2^(l−1) + 1 to lo + 2^(l−1) centres it;
    // the one the decoder already holds is free, then zero, then the middle.
    let span = (hi - lo + 1) as u64;
    let mut l = 64 - (span - 1).leading_zeros();
    while l <= max_lsb_bits {
        let half = if l > 0 { 1i64 << (l - 1) } else { 0 };
        let (from, to) = ((hi - half + 1).max(i64::from(OFFSET_MIN)), (lo + half).min(i64::from(OFFSET_MAX)));
        if l == 0 {
            // No bits at all: every residual equals the offset.
            if (i64::from(OFFSET_MIN)..=i64::from(OFFSET_MAX)).contains(&lo) {
                consider(Coding { book: 0, lsb_bits: 0, offset: lo as i32 }, 0);
            }
        } else if from <= to {
            let offset = if (from..=to).contains(&i64::from(current_offset)) {
                current_offset
            } else if (from..=to).contains(&0) {
                0
            } else {
                ((from + to) >> 1) as i32
            };
            consider(Coding { book: 0, lsb_bits: l, offset }, l * n);
            // A wider field may reach an offset that costs nothing to send.
            if offset == current_offset || offset == 0 {
                break;
            }
        }
        l += 1;
    }

    // Code books, always with a zero offset. The books span 9, 8 and 7.5
    // steps of 2^lsb_bits to either side of zero, so lsb_bits starts where
    // the peak first fits. Each further bit costs one bit per sample and
    // shortens codes; after LSB_CHOICES widths every sample has its book's
    // shortest code and nothing more can be gained.
    let peak = hi.max(-lo - 1).max(0) as u64;
    for book in 1..=3u32 {
        let (reach, shortest) = [(9u64, 3), (8, 2), (8, 1)][book as usize - 1];
        let mut l = 0;
        while l < max_lsb_bits && peak >= reach << l {
            l += 1;
        }
        let mut tried = 0;
        while l <= max_lsb_bits && tried < LSB_CHOICES && n * (l + shortest) < best.1 {
            let coding = Coding { book, lsb_bits: l, offset: 0 };
            if let Some(bits) = coding.cost(units) {
                tried += 1;
                let total = bits + offset_bits(0, current_offset);
                if total < best.1 {
                    best = (coding, total);
                }
            }
            l += 1;
        }
    }
    best
}

/// Bits it costs to move the decoder's offset from `current` to `wanted`.
#[inline]
pub(crate) fn offset_bits(wanted: i32, current: i32) -> u32 {
    if wanted == current {
        0
    } else {
        15
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The decoder's side, written from the rule at the top of this file.
    fn decode(bytes: &[u8], coding: Coding, count: usize) -> Vec<i32> {
        let mut pos = 0usize;
        let mut get = |bits: u32| {
            let mut v = 0u32;
            for _ in 0..bits {
                v = v << 1 | u32::from(bytes[pos >> 3] >> (7 - (pos & 7)) & 1);
                pos += 1;
            }
            v
        };
        let l = coding.lsb_bits as i64;
        (0..count)
            .map(|_| {
                let mut value = 0i64;
                if coding.book > 0 {
                    let book = BOOKS[coding.book as usize - 1];
                    let (mut code, mut len) = (0u16, 0u8);
                    value = loop {
                        code = code << 1 | get(1) as u16;
                        len += 1;
                        if let Some(symbol) = book.iter().position(|&e| e == (code, len)) {
                            break symbol as i64;
                        }
                        assert!(len < 9, "not a code");
                    };
                }
                if l > 0 {
                    value = (value << l) + i64::from(get(l as u32));
                }
                let sign_shift = l + if coding.book > 0 { 2 - i64::from(coding.book) } else { -1 };
                let mut offset = i64::from(coding.offset);
                if coding.book > 0 {
                    offset -= 7 << l;
                }
                if sign_shift >= 0 {
                    offset -= 1 << sign_shift;
                }
                (value + offset) as i32
            })
            .collect()
    }

    fn round_trip(units: &[i32], coding: Coding) {
        let bits = coding.cost(units).unwrap_or_else(|| panic!("{coding:?} cannot hold {units:?}"));
        let mut w = BitWriter::default();
        for &u in units {
            coding.write(&mut w, u);
        }
        assert_eq!(w.bit_len(), bits as usize, "{coding:?}");
        w.align16();
        assert_eq!(decode(&w.into_bytes(), coding, units.len()), units, "{coding:?}");
    }

    #[test]
    fn books_are_prefix_free() {
        for book in BOOKS {
            for (i, &(a, la)) in book.iter().enumerate() {
                for &(b, lb) in &book[i + 1..] {
                    let (short, long, ls, ll) = if la <= lb { (a, b, la, lb) } else { (b, a, lb, la) };
                    assert_ne!(long >> (ll - ls), short, "one code starts another");
                }
            }
        }
    }

    #[test]
    fn every_book_covers_its_whole_range_and_nothing_more() {
        for l in [0u32, 1, 2, 5, 11] {
            // Book 1: −9·2^l to 9·2^l − 1. Book 2: −8·2^l to 8·2^l − 1.
            // Book 3: 7.5 steps to either side, 7 when there are no LSBs.
            let ranges = [
                (-(9i64 << l), (9i64 << l) - 1),
                (-(8i64 << l), (8i64 << l) - 1),
                if l == 0 { (-7, 7) } else { (-(15i64 << (l - 1)), (15i64 << (l - 1)) - 1) },
            ];
            for (book, &(lo, hi)) in (1u32..).zip(&ranges) {
                let coding = Coding { book, lsb_bits: l, offset: 0 };
                let step = ((hi - lo) / 97).max(1) as usize;
                let all: Vec<i32> = (lo..=hi).step_by(step).chain([hi]).map(|v| v as i32).collect();
                round_trip(&all, coding);
                assert_eq!(coding.cost(&[(lo - 1) as i32]), None, "book {book} l {l}");
                assert_eq!(coding.cost(&[(hi + 1) as i32]), None, "book {book} l {l}");
            }
        }
    }

    #[test]
    fn plain_coding_with_and_without_offset() {
        round_trip(&[-8, 7, 0, -1], Coding { book: 0, lsb_bits: 4, offset: 0 });
        round_trip(&[1000, 1007, 993], Coding { book: 0, lsb_bits: 4, offset: 1000 });
        round_trip(&[-5, -5, -5], Coding { book: 0, lsb_bits: 0, offset: -5 });
        assert_eq!(Coding { book: 0, lsb_bits: 4, offset: 0 }.cost(&[8]), None);
        round_trip(&[-(1 << 23), (1 << 23) - 1], Coding::RESTART);
    }

    #[test]
    fn best_is_never_beaten_by_a_search_of_everything() {
        let mut seed = 0x2545_F491u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for round in 0..400 {
            let width = 1 + round % 22;
            let centre = if round % 5 == 0 { (next() % 40_000) as i32 - 20_000 } else { 0 };
            let units: Vec<i32> = (0..40)
                .map(|_| {
                    // Roughly Laplacian: the difference of two geometric draws.
                    let a = (next() >> (64 - width)) as i64 * (next() % 4) as i64 / 3;
                    let b = (next() >> (64 - width)) as i64 * (next() % 4) as i64 / 3;
                    (a - b) as i32 + centre
                })
                .collect();
            let (coding, bits) = best(&units, 0, 24);
            round_trip(&units, coding);
            assert_eq!(bits, coding.cost(&units).unwrap() + offset_bits(coding.offset, 0));
            // Nothing with a zero offset and any lsb_bits is cheaper.
            for book in 0..=3 {
                for l in 0..=24 {
                    if let Some(other) = (Coding { book, lsb_bits: l, offset: 0 }).cost(&units) {
                        assert!(bits <= other, "{coding:?} {bits} but book {book} l {l} needs {other}: {units:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn silence_costs_nothing_and_the_held_offset_is_kept() {
        assert_eq!(best(&[0; 40], 0, 24), (Coding { book: 0, lsb_bits: 0, offset: 0 }, 0));
        // 300 ± 3 fits three bits around the offset the decoder holds.
        let (coding, bits) = best(&[297, 303, 300, 299], 301, 24);
        assert_eq!((coding.offset, coding.lsb_bits, bits), (301, 3, 12));
        // A full-scale block has only the plain 24-bit coding.
        assert_eq!(best(&[-(1 << 23), (1 << 23) - 1], 0, 24), (Coding::RESTART, 48));
    }
}
