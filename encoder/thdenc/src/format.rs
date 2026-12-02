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
/// Samples are interleaved in the order given for each layout: the order of
/// a WAVE file with that channel mask, which is also the order FFmpeg
/// decodes to. [`Layout::from_channel_mask`] finds the layout of a WAVE
/// channel mask. TrueHD has one surround pair, Ls/Rs, which takes either the
/// side or the back pair of a source that has only one of them.
///
/// Every layout of three channels or more also carries downmixes for
/// decoders of fewer channels. A layout of up to six channels has a stereo
/// downmix; one of seven or eight channels has a 5.1 (or 5.0, or 3.0)
/// downmix and a stereo downmix of that. The decoder of all channels returns
/// the input bit for bit. The downmixes are written out in
/// `encoder/thdenc/src/fold.rs` and `docs/research/step7-layouts-and-rates.md`.
///
/// Seven and eight channels go up to 96 kHz, as on Blu-ray; up to six
/// channels go up to 192 kHz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Layout {
    /// One channel, carried as a centre channel.
    Mono,
    /// Left, right.
    Stereo,
    /// 2.1: left, right, LFE. The stereo presentation is left and right as
    /// they are: a stereo downmix leaves the LFE out.
    Surround21,
    /// 3.0: left, right, centre.
    Surround30,
    /// 3.1: left, right, centre, LFE.
    Surround31,
    /// 4.0 as FFmpeg names it: left, right, centre, back centre (the "LCRS"
    /// of Dolby Surround, with one surround channel). The back centre is
    /// carried as TrueHD's Cs; 6-channel decoders get a 3.0 downmix with the
    /// back centre in left and right.
    Surround40,
    /// 4.1 as FFmpeg names it: left, right, centre, LFE, back centre.
    /// 6-channel decoders get a 3.1 downmix.
    Surround41,
    /// Quadraphonic: left, right, left surround, right surround.
    Quad,
    /// Quadraphonic with LFE: left, right, LFE, left surround, right
    /// surround.
    QuadLfe,
    /// 5.0: left, right, centre, left surround, right surround.
    Surround50,
    /// 5.1: left, right, centre, LFE, left surround, right surround.
    ///
    /// The stream also carries a stereo downmix for 2-channel decoders:
    /// `Lo = 0.414 · (L + 0.707 · C + 0.707 · Ls)` and the same on the right,
    /// without the LFE. A 6-channel decoder returns the input bit for bit.
    Surround51,
    /// 6.0: left, right, centre, back centre, left side, right side.
    /// 6-channel decoders get a 5.0 downmix with the back centre in both
    /// surrounds at −3 dB.
    Surround60,
    /// 6.1: left, right, centre, LFE, back centre, left side, right side, as
    /// on a DTS-ES disc. 6-channel decoders get a 5.1 downmix with the back
    /// centre in both surrounds at −3 dB.
    Surround61,
    /// 7.0: left, right, centre, left back, right back, left side, right
    /// side. 6-channel decoders get a 5.0 downmix.
    Surround70,
    /// 7.1: left, right, centre, LFE, left back, right back, left side,
    /// right side. This is the order of a 7.1 WAVE file and the order FFmpeg
    /// decodes DTS-HD and TrueHD to: the back pair comes before the side
    /// pair. (The stream itself holds the side pair first, as "Ls Rs", and
    /// the back pair as "Lrs Rrs"; the encoder reorders.)
    ///
    /// The stream also carries a 5.1 downmix for 6-channel decoders (each
    /// surround is the sum of the side and the back channel of its side, and
    /// the whole is 6 dB down so that it cannot overload) and a stereo
    /// downmix of that for 2-channel decoders. An 8-channel decoder returns
    /// the input bit for bit.
    Surround71,
}

/// WAVE channel mask bits (`WAVEFORMATEXTENSIBLE`, `dwChannelMask`), which
/// FFmpeg's channel layouts use as well.
mod mask {
    pub const FL: u32 = 0x1;
    pub const FR: u32 = 0x2;
    pub const FC: u32 = 0x4;
    pub const LFE: u32 = 0x8;
    pub const BL: u32 = 0x10;
    pub const BR: u32 = 0x20;
    pub const BC: u32 = 0x100;
    pub const SL: u32 = 0x200;
    pub const SR: u32 = 0x400;
    pub const FRONT: u32 = FL | FR;
    pub const BACK: u32 = BL | BR;
    pub const SIDE: u32 = SL | SR;
}

impl Layout {
    /// Every layout the encoder writes, narrowest first.
    pub const ALL: [Layout; 15] = [
        Layout::Mono,
        Layout::Stereo,
        Layout::Surround21,
        Layout::Surround30,
        Layout::Surround31,
        Layout::Surround40,
        Layout::Surround41,
        Layout::Quad,
        Layout::QuadLfe,
        Layout::Surround50,
        Layout::Surround51,
        Layout::Surround60,
        Layout::Surround61,
        Layout::Surround70,
        Layout::Surround71,
    ];

    /// Channels per sample frame.
    pub fn channels(self) -> usize {
        self.shape().order.len()
    }

    /// The layout's name as FFmpeg and most players write it: "5.1", "quad".
    pub fn name(self) -> &'static str {
        match self {
            Layout::Mono => "mono",
            Layout::Stereo => "stereo",
            Layout::Surround21 => "2.1",
            Layout::Surround30 => "3.0",
            Layout::Surround31 => "3.1",
            Layout::Surround40 => "4.0",
            Layout::Surround41 => "4.1",
            Layout::Quad => "quad",
            Layout::QuadLfe => "quad + LFE",
            Layout::Surround50 => "5.0",
            Layout::Surround51 => "5.1",
            Layout::Surround60 => "6.0",
            Layout::Surround61 => "6.1",
            Layout::Surround70 => "7.0",
            Layout::Surround71 => "7.1",
        }
    }

    /// The WAVE channel mask of the layout, in which order the samples are
    /// interleaved. Surrounds are given as the side pair; a source with the
    /// back pair instead has the same order.
    pub fn channel_mask(self) -> u32 {
        use mask::*;
        match self {
            Layout::Mono => FC,
            Layout::Stereo => FRONT,
            Layout::Surround21 => FRONT | LFE,
            Layout::Surround30 => FRONT | FC,
            Layout::Surround31 => FRONT | FC | LFE,
            Layout::Surround40 => FRONT | FC | BC,
            Layout::Surround41 => FRONT | FC | LFE | BC,
            Layout::Quad => FRONT | SIDE,
            Layout::QuadLfe => FRONT | LFE | SIDE,
            Layout::Surround50 => FRONT | FC | SIDE,
            Layout::Surround51 => FRONT | FC | LFE | SIDE,
            Layout::Surround60 => FRONT | FC | BC | SIDE,
            Layout::Surround61 => FRONT | FC | LFE | BC | SIDE,
            Layout::Surround70 => FRONT | FC | BACK | SIDE,
            Layout::Surround71 => FRONT | FC | LFE | BACK | SIDE,
        }
    }

    /// The layout of audio with the WAVE (or FFmpeg) channel mask `mask`,
    /// whose samples are interleaved in mask order.
    ///
    /// A layout's surround pair may be the side or the back pair. Masks whose
    /// order differs from the layout's (the back pair with a back centre, as
    /// in FFmpeg's "hexagonal" and "6.1(back)") are refused here: reorder the
    /// samples to the side-pair mask first. Anything TrueHD cannot carry or
    /// this encoder does not write is refused with
    /// [`Error::UnsupportedChannelMask`].
    pub fn from_channel_mask(mask: u32) -> Result<Layout, Error> {
        use mask::*;
        // The back pair as the surround pair: the same order, because the
        // back pair comes before every channel that follows the side pair.
        let as_side =
            if mask & BACK == BACK && mask & SIDE == 0 && mask & BC == 0 { mask & !BACK | SIDE } else { mask };
        Layout::ALL.into_iter().find(|l| l.channel_mask() == as_side).ok_or(Error::UnsupportedChannelMask(mask))
    }
}

/// How a layout is laid out in the stream.
pub(crate) struct Shape {
    /// For each matrix channel, in the stream's order, the input channel it
    /// is taken from.
    pub order: &'static [usize],
    /// Where the matrix channels of each substream end: substream `k` holds
    /// channels `ends[k - 1]` (0 for the first) up to `ends[k]`.
    pub ends: &'static [usize],
    /// 2ch, 6ch and 8ch presentation channel modifiers (2018, Tables 4 to 9).
    pub modifiers: [u32; 3],
    /// 6ch and 8ch presentation channel assignments (2018, Tables 7 and 10).
    pub assignment6: u32,
    pub assignment8: u32,
}

impl Layout {
    /// One substream carries mono and stereo, and the 6ch and 8ch
    /// presentations are declared as copies of it. Up to six channels take
    /// two substreams: a stereo downmix in the first, the rest of the
    /// channels in the second, and the 8ch presentation a copy of the 6ch
    /// one. Seven and eight channels take three, as Dolby's own 7.1 stream
    /// does: the stereo downmix, then what makes the 6ch downmix of it, then
    /// the channels Table 7 has no place for.
    ///
    /// The stream holds the channels in the order of the assignment bits
    /// (L/R, C, LFE, Ls/Rs, then Lb/Rb and Cs of Table 10).
    ///
    /// Modifiers: "Mono" for the 2ch presentation of mono (Table 4). Tables
    /// 5 and 8 give the 6ch and 8ch modifiers a meaning only for exactly two
    /// channels, Tables 6 and 9 only with Ls/Rs present (and in the 8ch
    /// presentation no other surrounds), so they are 0, "not indicated",
    /// except that the 5.1 or 5.0 downmix of 7.1 and 7.0 is "not Dolby
    /// Surround EX encoded" (Table 6) as in Dolby's own 7.1 stream. The 5.x
    /// downmix of 6.0 and 6.1 holds the back centre in both surrounds, which
    /// is close to what Surround EX encoding does but was not made by it, so
    /// it says nothing.
    pub(crate) fn shape(self) -> Shape {
        let shape = |order, ends, modifiers, assignment6, assignment8| Shape {
            order,
            ends,
            modifiers,
            assignment6,
            assignment8,
        };
        const NONE: [u32; 3] = [0, 0, 0];
        match self {
            Layout::Mono => shape(&[0], &[1], [3, 0, 0], 0x02, 0x02),
            Layout::Stereo => shape(&[0, 1], &[2], NONE, 0x01, 0x01),
            Layout::Surround21 => shape(&[0, 1, 2], &[2, 3], NONE, 0x05, 0x05),
            Layout::Surround30 => shape(&[0, 1, 2], &[2, 3], NONE, 0x03, 0x03),
            Layout::Surround31 => shape(&[0, 1, 2, 3], &[2, 4], NONE, 0x07, 0x07),
            Layout::Surround40 => shape(&[0, 1, 2, 3], &[2, 3, 4], NONE, 0x03, 0x83),
            Layout::Surround41 => shape(&[0, 1, 2, 3, 4], &[2, 4, 5], NONE, 0x07, 0x87),
            Layout::Quad => shape(&[0, 1, 2, 3], &[2, 4], NONE, 0x09, 0x09),
            Layout::QuadLfe => shape(&[0, 1, 2, 3, 4], &[2, 5], NONE, 0x0D, 0x0D),
            Layout::Surround50 => shape(&[0, 1, 2, 3, 4], &[2, 5], NONE, 0x0B, 0x0B),
            Layout::Surround51 => shape(&[0, 1, 2, 3, 4, 5], &[2, 6], NONE, 0x0F, 0x0F),
            // Input L R C Cs Ls Rs, stream L R C Ls Rs Cs.
            Layout::Surround60 => shape(&[0, 1, 2, 4, 5, 3], &[2, 5, 6], NONE, 0x0B, 0x8B),
            // Input L R C LFE Cs Ls Rs, stream L R C LFE Ls Rs Cs.
            Layout::Surround61 => shape(&[0, 1, 2, 3, 5, 6, 4], &[2, 6, 7], NONE, 0x0F, 0x8F),
            // A WAVE file has the back pair before the side pair, the stream
            // the side pair (Ls Rs) first and the back pair (Lrs Rrs) last.
            Layout::Surround70 => shape(&[0, 1, 2, 5, 6, 3, 4], &[2, 5, 7], [0, 1, 0], 0x0B, 0x4B),
            Layout::Surround71 => shape(&[0, 1, 2, 3, 6, 7, 4, 5], &[2, 6, 8], [0, 1, 0], 0x0F, 0x4F),
        }
    }
}

/// The stream-level constants a configuration turns into.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Format {
    pub layout: Layout,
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
    /// 2ch, 6ch and 8ch presentation channel modifiers (2018, Tables 4 to 9).
    pub modifiers: [u32; 3],
    /// 6ch and 8ch presentation channel assignments (2018, Tables 7 and 10).
    pub assignment6: u32,
    pub assignment8: u32,
    /// For each matrix channel, the input channel it is taken from, where
    /// the stream's channel order is not the input's.
    pub input_order: Option<&'static [usize]>,
    /// Where the matrix channels of each substream end ([`Shape::ends`]).
    pub ends: &'static [usize],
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

/// Most channels a layout may have above 96 kHz.
const MAX_CHANNELS_ABOVE_96K: usize = 6;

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
        let shape = layout.shape();
        let channels = shape.order.len();
        // Blu-ray carries 176.4 and 192 kHz with at most six channels
        // (`docs/research/truehd-atmos-survey.md`), and the 18 Mbit/s of the
        // format would not hold eight channels of real audio there either.
        if channels > MAX_CHANNELS_ABOVE_96K && sample_rate > 96_000 {
            return Err(Error::SampleRateTooHighForLayout { layout, sample_rate });
        }
        let substreams = shape.ends.len();
        // Bits 3-2: 01 the 6ch presentation is a copy of the 2ch one, 11 it is
        // substreams 0 and 1. Bits 6-4: 001 the 8ch presentation is a copy of
        // the 2ch one, 011 of the 6ch one in substreams 0 and 1, 111 it is
        // substreams 0, 1 and 2 (Tables 14 and 15).
        let substream_info = [0x14, 0x3C, 0x7C][substreams - 1];
        // Mix levels. Dolby's 7.1 reference says 105 dB (35) for the 7.1,
        // and for each downmix 105 dB plus the gain by which that downmix
        // is quieter: 36 for its 5.1 (1 dB down) and 41 for its stereo (6 dB
        // down; `docs/research/step6-timing-and-buffers.md` §6). The source
        // says nothing about how it was mixed, so 105 dB, the level films are
        // mixed to, stands in for it; the downmixes add their own gains
        // (`fold.rs`), rounded to whole dB: 7.66 dB for the stereo of 5.1,
        // 6.02 and 9.89 dB for the 5.1 and stereo of 7.1.
        let plan = crate::fold::Plan::of(layout);
        let db = |gain: i32| (20.0 * (f64::from(crate::matrix::UNITY) / f64::from(gain)).log10()).round() as u32;
        let mix_levels = match plan {
            None => [MIX_LEVEL; 3],
            Some(plan) => {
                let middle = if plan.middle.is_some() { db(plan.middle_gain) } else { 0 };
                [MIX_LEVEL + db(plan.stereo_gain), MIX_LEVEL + middle, MIX_LEVEL]
            }
        };
        let identity = shape.order.iter().enumerate().all(|(i, &c)| i == c);
        let peak_limit = (MAX_BITS_PER_SECOND * 16 / u64::from(sample_rate)).min(0x7FFF) as u32;
        Ok(Format {
            layout,
            channels,
            sample_rate,
            rate_code,
            samples_per_au: 40 << (rate_code & 3),
            input_shift: 24 - u32::from(bit_depth),
            bit_depth: u32::from(bit_depth),
            modifiers: shape.modifiers,
            assignment6: shape.assignment6,
            assignment8: shape.assignment8,
            input_order: (!identity).then_some(shape.order),
            ends: shape.ends,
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
        assert_eq!(f.input_order, Some(&[0, 1, 2, 3, 6, 7, 4, 5][..]));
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
