//! `major_sync_info()` (Dolby 2018, §3.3 and §4.2 to §4.3).

use crate::bits::BitWriter;
use crate::check;
use crate::format::Format;

pub(crate) const FORMAT_SYNC_FBA: u32 = 0xF872_6FBA;
pub(crate) const SIGNATURE: u32 = 0xB752;
/// `major_sync_info()` without `extra_channel_meaning`, CRC included.
pub(crate) const MAJOR_SYNC_BYTES: usize = 28;

/// "No level change": the decoder applies (value − 31) dB (2018, §4.3).
const DIALOGUE_NORM_UNITY: u32 = 31;

/// The fields of the major sync that this encoder sets.
///
/// Everything not listed is written as zero: both multichannel types, every
/// reserved field, `flags` (the FIFO delay is not promised to be constant and
/// the 8ch assignment uses Table 10), the control-enabled bits (there are no
/// DRC words), the DRC start up gain and the source formats, and there is no
/// `extra_channel_meaning`. Dialogue levels are 31, no level change, in all
/// three presentations.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MajorSync {
    pub rate_code: u32,
    pub modifiers: [u32; 3],
    pub assignment6: u32,
    pub assignment8: u32,
    pub mix_levels: [u32; 3],
    /// In units of 1/16 bit per sample period.
    pub peak_data_rate: u32,
    pub substreams: u32,
    pub substream_info: u32,
}

impl MajorSync {
    pub fn new(format: &Format, peak_data_rate: u32) -> Self {
        Self {
            rate_code: format.rate_code,
            modifiers: format.modifiers,
            assignment6: format.assignment6,
            assignment8: format.assignment8,
            mix_levels: format.mix_levels,
            peak_data_rate,
            substreams: format.substreams as u32,
            substream_info: format.substream_info,
        }
    }

    pub fn to_bytes(self) -> [u8; MAJOR_SYNC_BYTES] {
        let mut w = BitWriter::with_capacity(MAJOR_SYNC_BYTES);
        w.put(32, FORMAT_SYNC_FBA);
        // format_info (Table 2)
        w.put(4, self.rate_code);
        w.put(1, 0); // 6ch_multichannel_type
        w.put(1, 0); // 8ch_multichannel_type
        w.put(2, 0); // reserved
        w.put(2, self.modifiers[0]);
        w.put(2, self.modifiers[1]);
        w.put(5, self.assignment6);
        w.put(2, self.modifiers[2]);
        w.put(13, self.assignment8);
        w.put(16, SIGNATURE);
        w.put(16, 0); // flags
        w.put(16, 0); // reserved
        w.put(1, 1); // variable_rate: lossless coding does not give a constant rate
        w.put(15, self.peak_data_rate);
        w.put(4, self.substreams);
        w.put(2, 0); // reserved
        w.put(2, 0); // extended_substream_info
        w.put(8, self.substream_info);
        // channel_meaning()
        w.put(6, 0); // reserved
        w.put(3, 0); // 2ch, 6ch, 8ch control_enabled
        w.put(1, 0); // reserved
        w.put(7, 0); // drc_start_up_gain
        w.put(6, DIALOGUE_NORM_UNITY); // 2ch_dialogue_norm
        w.put(6, self.mix_levels[0]); // 2ch_mix_level
        w.put(5, DIALOGUE_NORM_UNITY); // 6ch_dialogue_norm
        w.put(6, self.mix_levels[1]); // 6ch_mix_level
        w.put(5, 0); // 6ch_source_format
        w.put(5, DIALOGUE_NORM_UNITY); // 8ch_dialogue_norm
        w.put(6, self.mix_levels[2]); // 8ch_mix_level
        w.put(6, 0); // 8ch_source_format
        w.put(1, 0); // reserved
        w.put(1, 0); // extra_channel_meaning_present
        let mut bytes = w.into_bytes();
        let crc = check::major_sync_crc(&bytes);
        bytes.extend_from_slice(&crc.to_be_bytes());
        bytes.try_into().expect("major_sync_info is 28 bytes")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::Layout;

    #[test]
    fn stereo_major_sync_has_the_expected_bytes() {
        let f = Format::new(Layout::Stereo, 48_000, 24).unwrap();
        let b = MajorSync::new(&f, 0x1234).to_bytes();
        assert_eq!(b[..4], [0xF8, 0x72, 0x6F, 0xBA]);
        // 48 kHz, stereo modifiers, 6ch assignment L/R, 8ch assignment L/R.
        assert_eq!(b[4..8], [0x00, 0x00, 0x80, 0x01]);
        assert_eq!(b[8..10], [0xB7, 0x52]);
        assert_eq!(b[10..14], [0, 0, 0, 0]);
        assert_eq!(b[14..16], [0x92, 0x34]);
        assert_eq!(b[16..18], [0x10, 0x14]);
        // channel_meaning: 17 zero bits, then dialogue level 31 and mix
        // level 35 for each presentation, source formats 0:
        // 011111 100011 11111 100011 00000 11111 100011 000000 0 0.
        assert_eq!(b[18..26], [0x00, 0x00, 0x3F, 0x1F, 0xE3, 0x07, 0xE3, 0x00]);
        assert_eq!(u16::from_be_bytes([b[26], b[27]]), check::major_sync_crc(&b[..26]));
    }

    #[test]
    fn five_one_announces_two_substreams_and_0x3c() {
        let f = Format::new(Layout::Surround51, 48_000, 24).unwrap();
        let b = MajorSync::new(&f, 1).to_bytes();
        // Modifiers 0, 6ch assignment 01111, 8ch assignment 0x000F.
        assert_eq!(b[4..8], [0x00, 0x07, 0x80, 0x0F]);
        assert_eq!(b[16..18], [0x20, 0x3C]);
    }

    #[test]
    fn seven_one_announces_three_substreams_and_0x7c() {
        let f = Format::new(Layout::Surround71, 48_000, 24).unwrap();
        let b = MajorSync::new(&f, 1).to_bytes();
        // The same four bytes as Dolby's own 7.1 stream but for the 2ch
        // modifier, which is "Stereo" here and Lt/Rt (01) there: modifiers
        // 00 and 01, 6ch assignment 01111, modifier 00, 8ch assignment 0x004F.
        assert_eq!(b[4..8], [0x00, 0x17, 0x80, 0x4F]);
        assert_eq!(b[16..18], [0x30, 0x7C]);
        // Mix levels 45, 41 and 35: 105 dB plus the gain of each downmix.
        assert_eq!(b[18..26], [0x00, 0x00, 0x3F, 0x6F, 0xE9, 0x07, 0xE3, 0x00]);
    }

    #[test]
    fn mono_is_a_centre_channel_with_the_mono_modifier() {
        let f = Format::new(Layout::Mono, 96_000, 16).unwrap();
        let b = MajorSync::new(&f, 1).to_bytes();
        // rate 0001, then modifier 11 for the 2ch presentation, assignment C.
        assert_eq!(b[4..8], [0x10, 0xC1, 0x00, 0x02]);
    }
}
