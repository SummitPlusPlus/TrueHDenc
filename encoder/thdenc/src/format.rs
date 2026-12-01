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

/// `mix_level` of a presentation that is not a downmix: 105 dB, 70 + 35
/// (2018, §4.3), as in both of Dolby's references.
const MIX_LEVEL: u32 = 35;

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
    /// 7.1: left, right, centre, LFE, left back, right back, left side,
    /// right side. This is the order of a 7.1 WAVE file and the order FFmpeg
    /// decodes DTS-HD and TrueHD to: the back pair comes before the side
    /// pair. (The stream itself holds the side pair first, as "Ls Rs", and
    /// the back pair as "Lrs Rrs"; the encoder reorders.) Up to 96 kHz.
    ///
    /// The stream also carries a 5.1 downmix for 6-channel decoders (each
    /// surround is the sum of the side and the back channel of its side, and
    /// the whole is 6 dB down so that it cannot overload) and a stereo
    /// downmix of that for 2-channel decoders. An 8-channel decoder returns
    /// the input bit for bit.
    Surround71,
}

impl Layout {
    /// Channels per sample frame.
    pub fn channels(self) -> usize {
        match self {
            Layout::Mono => 1,
            Layout::Stereo => 2,
            Layout::Surround51 => 6,
            Layout::Surround71 => 8,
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
    /// For each matrix channel, the input channel it is taken from, where
    /// the stream's channel order is not the input's.
    pub input_order: Option<[usize; 8]>,
    /// 2ch, 6ch and 8ch `mix_level` (2018, §4.3): the peak mixing level of
    /// each presentation, 70 dB + value.
    pub mix_levels: [u32; 3],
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
        // Blu-ray carries 176.4 and 192 kHz with at most six channels
        // (`docs/research/truehd-atmos-survey.md`), and the 18 Mbit/s of the
        // format would not hold eight channels of real audio there either.
        if layout == Layout::Surround71 && sample_rate > 96_000 {
            return Err(Error::SampleRateTooHighForLayout { layout, sample_rate });
        }
        let (modifiers, assignment6, assignment8, substream_info, substreams) = match layout {
            // One substream carries the 2-channel presentation, and the 6ch
            // and 8ch presentations are declared as copies of it
            // (substream_info 0x14: bits 3-2 = 01, bits 6-4 = 001).
            //
            // "Mono" for the 2ch presentation. Tables 5 and 8 give the 6ch and
            // 8ch modifiers a meaning only for exactly two channels (L/R), so
            // they stay 0 for a lone centre channel.
            Layout::Mono => ([3, 0, 0], 0x02, 0x02, 0x14, 1),
            Layout::Stereo => ([0, 0, 0], 0x01, 0x01, 0x14, 1),
            // Substream 0 is a stereo downmix ("Stereo", Table 4: it is not
            // matrix-encoded surround), substreams 0 and 1 together the 6ch
            // presentation, and the 8ch presentation is declared as a copy of
            // that (0x3C: bits 3-2 = 11, bits 6-4 = 011). With surrounds
            // present the other two modifiers are Tables 6 and 9, "not
            // indicated". L/R, C, LFE and Ls/Rs: 0x0F in both assignments
            // (Tables 7 and 10).
            Layout::Surround51 => ([0, 0, 0], 0x0F, 0x0F, 0x3C, 2),
            // Three substreams, as in Dolby's own 7.1 stream
            // (`tests/reference/sample_7.1_TrueHD.inspect.txt`): a stereo
            // downmix, with substream 1 a 5.1 downmix, and with substream 2
            // the eight channels (0x7C: bits 3-2 = 11, bits 6-4 = 111). The
            // 8ch assignment adds Lb/Rb, bit 6 of Table 10, to the 5.1 one:
            // L R C LFE Ls Rs Lrs Rrs. The 6ch modifier says what the 5.1
            // downmix is, "not Dolby Surround EX encoded" (Table 6), as
            // Dolby's stream does; the 8ch modifier has no meaning with back
            // surrounds present (Table 9).
            Layout::Surround71 => ([0, 1, 0], 0x0F, 0x4F, 0x7C, 3),
        };
        // Mix levels. Dolby's 7.1 reference says 105 dB (35) for the 7.1,
        // and for each downmix 105 dB plus the gain by which that downmix
        // is quieter: 36 for its 5.1 (1 dB down) and 41 for its stereo (6 dB
        // down; `docs/research/step6-timing-and-buffers.md` §6). The source
        // says nothing about how it was mixed, so 105 dB, the level films are
        // mixed to, stands in for it; the downmixes add their own gains
        // (`fold.rs`): 7.66 dB for the stereo of 5.1, 6.02 and 9.89 dB for the
        // 5.1 and stereo of 7.1.
        let mix_levels = match layout {
            Layout::Mono | Layout::Stereo => [MIX_LEVEL; 3],
            Layout::Surround51 => [MIX_LEVEL + 8, MIX_LEVEL, MIX_LEVEL],
            Layout::Surround71 => [MIX_LEVEL + 10, MIX_LEVEL + 6, MIX_LEVEL],
        };
        // A 7.1 WAVE file has the back pair before the side pair.
        let input_order = (layout == Layout::Surround71).then_some([0, 1, 2, 3, 6, 7, 4, 5]);
        let peak_limit = (MAX_BITS_PER_SECOND * 16 / u64::from(sample_rate)).min(0x7FFF) as u32;
        Ok(Format {
            channels: layout.channels(),
            sample_rate,
            rate_code,
            samples_per_au: 40 << (rate_code & 3),
            input_shift: 24 - u32::from(bit_depth),
            bit_depth: u32::from(bit_depth),
            modifiers,
            assignment6,
            assignment8,
            input_order,
            mix_levels,
            substream_info,
            substreams,
            peak_limit,
        })
    }

    /// Samples in one sample frame times samples per access unit.
    pub fn values_per_au(&self) -> usize {
        self.samples_per_au * self.channels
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
    fn seven_one_is_three_substreams_up_to_96_khz() {
        let f = Format::new(Layout::Surround71, 96_000, 24).unwrap();
        assert_eq!((f.channels, f.substreams, f.substream_info, f.samples_per_au), (8, 3, 0x7C, 80));
        assert_eq!((f.modifiers, f.assignment6, f.assignment8), ([0, 1, 0], 0x0F, 0x4F));
        // Side pair before back pair in the stream, the other way in WAVE.
        assert_eq!(f.input_order, Some([0, 1, 2, 3, 6, 7, 4, 5]));
        assert_eq!(Format::new(Layout::Surround51, 48_000, 24).unwrap().input_order, None);
        for rate in [176_400, 192_000] {
            assert!(matches!(
                Format::new(Layout::Surround71, rate, 24),
                Err(Error::SampleRateTooHighForLayout { layout: Layout::Surround71, sample_rate }) if sample_rate == rate
            ));
            assert!(Format::new(Layout::Surround51, rate, 24).is_ok());
        }
    }

    #[test]
    fn peak_limit_is_18_mbit_or_the_field_width() {
        assert_eq!(Format::new(Layout::Stereo, 48_000, 24).unwrap().peak_limit, 6000);
        assert_eq!(Format::new(Layout::Stereo, 192_000, 24).unwrap().peak_limit, 1500);
    }
}
