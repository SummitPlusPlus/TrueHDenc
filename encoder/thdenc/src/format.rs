//! What a configuration means in stream terms: frame length, channel
//! assignment fields and the presentation layout.

use crate::Error;

/// Access units between two major syncs. Dolby's text allows 8 to 128
/// (2018, §2.5) and calls 128 typical (§2.3); Dolby's own streams use 128
/// throughout (`docs/research/strict-checker.md` §8).
pub(crate) const MAJOR_SYNC_INTERVAL: u64 = 128;

/// Longest access unit the 12-bit length field can describe, in 16-bit words.
pub(crate) const MAX_ACCESS_UNIT_WORDS: usize = 0xFFF;

/// Highest data rate an FBA stream may reach (2018, §2.7).
pub(crate) const MAX_BITS_PER_SECOND: u64 = 18_000_000;

/// Channel layout of the audio handed to the encoder.
///
/// Samples are interleaved in the order given for each layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Layout {
    /// One channel, carried as a centre channel.
    Mono,
    /// Left, right.
    Stereo,
    /// 5.1: left, right, centre, LFE, left surround, right surround. This is
    /// the order of a 5.1 WAVE file, with either the side or the back pair
    /// as its surrounds.
    ///
    /// The stream also carries a stereo downmix for 2-channel decoders:
    /// `Lo = 0.414 · (L + 0.707 · C + 0.707 · Ls)` and the same on the right,
    /// without the LFE. A 6-channel decoder returns the input bit for bit.
    Surround51,
}

impl Layout {
    /// Channels per sample frame.
    pub fn channels(self) -> usize {
        match self {
            Layout::Mono => 1,
            Layout::Stereo => 2,
            Layout::Surround51 => 6,
        }
    }
}

/// The stream-level constants a configuration turns into.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Format {
    pub channels: usize,
    pub sample_rate: u32,
    /// `audio_sampling_frequency` (2018, Table 3).
    pub rate_code: u32,
    /// Samples in one access unit: 1/1200 s at multiples of 48 kHz, 1/1102.5 s
    /// at multiples of 44.1 kHz (2018, §2.2).
    pub samples_per_au: usize,
    /// Left shift that puts the input's most significant bit at bit 23.
    pub input_shift: u32,
    pub bit_depth: u32,
    /// 2ch, 6ch and 8ch presentation channel modifiers (2018, Tables 4, 5, 8).
    pub modifiers: [u32; 3],
    /// 6ch and 8ch presentation channel assignments (2018, Tables 7 and 10).
    pub assignment6: u32,
    pub assignment8: u32,
    /// `substream_info` (2018, Tables 14 and 15).
    pub substream_info: u32,
    /// Substreams in every access unit.
    pub substreams: usize,
    /// Highest `peak_data_rate` (units of 1/16 bit per sample) this stream
    /// may declare: the 15-bit field and the 18 Mbit/s limit.
    pub peak_limit: u32,
}

impl Format {
    pub fn new(layout: Layout, sample_rate: u32, bit_depth: u8) -> Result<Format, Error> {
        let rate_code = match sample_rate {
            48_000 => 0,
            96_000 => 1,
            192_000 => 2,
            44_100 => 8,
            88_200 => 9,
            176_400 => 10,
            _ => return Err(Error::UnsupportedSampleRate(sample_rate)),
        };
        if !(16..=24).contains(&bit_depth) {
            return Err(Error::UnsupportedBitDepth(bit_depth));
        }
        let (modifiers, assignment, substream_info, substreams) = match layout {
            // One substream carries the 2-channel presentation, and the 6ch
            // and 8ch presentations are declared as copies of it
            // (substream_info 0x14: bits 3-2 = 01, bits 6-4 = 001).
            //
            // "Mono" for the 2ch presentation. Tables 5 and 8 give the 6ch and
            // 8ch modifiers a meaning only for exactly two channels (L/R), so
            // they stay 0 for a lone centre channel.
            Layout::Mono => ([3, 0, 0], 0x02, 0x14, 1),
            Layout::Stereo => ([0, 0, 0], 0x01, 0x14, 1),
            // Substream 0 is a stereo downmix ("Stereo", Table 4: it is not
            // matrix-encoded surround), substreams 0 and 1 together the 6ch
            // presentation, and the 8ch presentation is declared as a copy of
            // that (0x3C: bits 3-2 = 11, bits 6-4 = 011). With surrounds
            // present the other two modifiers are Tables 6 and 9, "not
            // indicated". L/R, C, LFE and Ls/Rs: 0x0F in both assignments
            // (Tables 7 and 10).
            Layout::Surround51 => ([0, 0, 0], 0x0F, 0x3C, 2),
        };
        let peak_limit = (MAX_BITS_PER_SECOND * 16 / u64::from(sample_rate)).min(0x7FFF) as u32;
        Ok(Format {
            channels: layout.channels(),
            sample_rate,
            rate_code,
            samples_per_au: 40 << (rate_code & 3),
            input_shift: 24 - u32::from(bit_depth),
            bit_depth: u32::from(bit_depth),
            modifiers,
            assignment6: assignment,
            assignment8: assignment,
            substream_info,
            substreams,
            peak_limit,
        })
    }

    /// Samples in one sample frame times samples per access unit.
    pub fn values_per_au(&self) -> usize {
        self.samples_per_au * self.channels
    }

    /// `peak_data_rate` an access unit of `words` 16-bit words needs when the
    /// next one arrives `gap` samples later (2018, §2.7 and §4.2.6).
    pub fn rate_of(&self, words: usize, gap: usize) -> u32 {
        (words * 256).div_ceil(gap) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_lengths_follow_the_sample_rate() {
        for (sr, spa) in [(44_100, 40), (48_000, 40), (88_200, 80), (96_000, 80), (176_400, 160), (192_000, 160)] {
            assert_eq!(Format::new(Layout::Stereo, sr, 24).unwrap().samples_per_au, spa);
        }
        assert!(matches!(Format::new(Layout::Stereo, 32_000, 24), Err(Error::UnsupportedSampleRate(32_000))));
    }

    #[test]
    fn bit_depths_outside_16_to_24_are_refused() {
        assert!(matches!(Format::new(Layout::Mono, 48_000, 8), Err(Error::UnsupportedBitDepth(8))));
        assert!(matches!(Format::new(Layout::Mono, 48_000, 32), Err(Error::UnsupportedBitDepth(32))));
        assert_eq!(Format::new(Layout::Mono, 48_000, 16).unwrap().input_shift, 8);
        assert_eq!(Format::new(Layout::Mono, 48_000, 20).unwrap().input_shift, 4);
    }

    #[test]
    fn five_one_is_two_substreams_with_the_six_channel_assignment() {
        let f = Format::new(Layout::Surround51, 48_000, 24).unwrap();
        assert_eq!((f.channels, f.substreams, f.substream_info), (6, 2, 0x3C));
        assert_eq!((f.modifiers, f.assignment6, f.assignment8), ([0, 0, 0], 0x0F, 0x0F));
        assert_eq!(Format::new(Layout::Stereo, 48_000, 24).unwrap().substreams, 1);
    }

    #[test]
    fn peak_limit_is_18_mbit_or_the_field_width() {
        assert_eq!(Format::new(Layout::Stereo, 48_000, 24).unwrap().peak_limit, 6000);
        assert_eq!(Format::new(Layout::Stereo, 192_000, 24).unwrap().peak_limit, 1500);
        // 1875 bytes in 40 samples at 48 kHz is exactly 18 Mbit/s.
        let f = Format::new(Layout::Stereo, 48_000, 24).unwrap();
        assert_eq!(f.rate_of(1875 / 2 + 1, 40), 6004);
        assert_eq!(f.rate_of(937, 40), 5997);
    }
}
