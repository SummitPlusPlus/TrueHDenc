//! Access unit framing and the major sync.

use crate::bits::{BitReader, Eof};
use crate::crc;

pub const FORMAT_SYNC_FBA: u32 = 0xF872_6FBA;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MajorSync {
    pub rate_code: u32,
    pub sample_rate: Option<u32>,
    pub mc_type6: u32,
    pub mc_type8: u32,
    pub format_reserved: u32,
    pub mod2: u32,
    pub mod6: u32,
    pub assign6: u32,
    pub mod8: u32,
    pub assign8: u32,
    pub signature: u32,
    pub flags: u32,
    pub reserved16: u32,
    pub variable_rate: bool,
    pub peak_data_rate: u32,
    pub substreams: usize,
    pub reserved2: u32,
    pub extended_substream_info: u32,
    pub substream_info: u32,
    pub cm_reserved6: u32,
    pub control_enabled: [bool; 3],
    pub cm_reserved1: u32,
    pub drc_start_up_gain: i32,
    pub dialnorm2: u32,
    pub mix2: u32,
    pub dialnorm6: u32,
    pub mix6: u32,
    pub source6: u32,
    pub dialnorm8: u32,
    pub mix8: u32,
    pub source8: u32,
    pub cm_reserved_last: u32,
    pub extra_present: bool,
    pub extra: Option<ExtraChannelMeaning>,
    /// Length of major_sync_info() in bytes, CRC included.
    pub size: usize,
    pub crc_ok: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraChannelMeaning {
    pub length_words: u32,
    pub dialnorm16: u32,
    pub mix16: u32,
    pub channel_count: u32,
    pub dyn_object_only: bool,
    pub lfe_present: Option<bool>,
    pub content_description: Option<u32>,
}

/// The fields Dolby's ISO BMFF document (2019, §2.6) requires to stay constant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstantFields {
    pub rate_code: u32,
    pub mc_type6: u32,
    pub mc_type8: u32,
    pub mod2: u32,
    pub mod6: u32,
    pub assign6: u32,
    pub mod8: u32,
    pub assign8: u32,
    pub substreams: usize,
    pub substream_info: u32,
    pub extended_substream_info: u32,
}

pub fn sample_rate(code: u32) -> Option<u32> {
    match code {
        0 => Some(48_000),
        1 => Some(96_000),
        2 => Some(192_000),
        8 => Some(44_100),
        9 => Some(88_200),
        10 => Some(176_400),
        _ => None,
    }
}

impl MajorSync {
    /// `data` starts at format_sync (byte 4 of the access unit).
    pub fn parse(data: &[u8]) -> Result<MajorSync, Eof> {
        let mut b = BitReader::new(data);
        b.skip(32)?;
        let rate_code = b.get(4)?;
        let mc_type6 = b.get(1)?;
        let mc_type8 = b.get(1)?;
        let format_reserved = b.get(2)?;
        let mod2 = b.get(2)?;
        let mod6 = b.get(2)?;
        let assign6 = b.get(5)?;
        let mod8 = b.get(2)?;
        let assign8 = b.get(13)?;
        let signature = b.get(16)?;
        let flags = b.get(16)?;
        let reserved16 = b.get(16)?;
        let variable_rate = b.bit()?;
        let peak_data_rate = b.get(15)?;
        let substreams = b.get(4)? as usize;
        let reserved2 = b.get(2)?;
        let extended_substream_info = b.get(2)?;
        let substream_info = b.get(8)?;
        let cm_reserved6 = b.get(6)?;
        let control_enabled = [b.bit()?, b.bit()?, b.bit()?];
        let cm_reserved1 = b.get(1)?;
        let drc_start_up_gain = b.get_s(7)?;
        let dialnorm2 = b.get(6)?;
        let mix2 = b.get(6)?;
        let dialnorm6 = b.get(5)?;
        let mix6 = b.get(6)?;
        let source6 = b.get(5)?;
        let dialnorm8 = b.get(5)?;
        let mix8 = b.get(6)?;
        let source8 = b.get(6)?;
        let cm_reserved_last = b.get(1)?;
        let extra_present = b.bit()?;
        let mut size = 28;
        let mut extra = None;
        if extra_present {
            let length_words = b.get(4)?;
            let extra_bits = (length_words as usize + 1) * 16;
            size += extra_bits / 8;
            let mut e = ExtraChannelMeaning {
                length_words,
                dialnorm16: 0,
                mix16: 0,
                channel_count: 0,
                dyn_object_only: false,
                lfe_present: None,
                content_description: None,
            };
            if substream_info & 0x80 != 0 {
                let mut x = b.clone();
                e.dialnorm16 = x.get(5)?;
                e.mix16 = x.get(6)?;
                e.channel_count = x.get(5)? + 1;
                e.dyn_object_only = x.bit()?;
                if e.dyn_object_only {
                    e.lfe_present = Some(x.bit()?);
                } else {
                    e.content_description = Some(x.get(4)?);
                }
            }
            b.skip(extra_bits - 4)?;
            extra = Some(e);
        }
        b.skip(16)?;
        if data.len() < size {
            return Err(Eof);
        }
        let stored = u16::from(data[size - 2]) | u16::from(data[size - 1]) << 8;
        let crc_ok = crc::major_sync_crc(&data[..size - 2]) == stored;
        Ok(MajorSync {
            rate_code,
            sample_rate: sample_rate(rate_code),
            mc_type6,
            mc_type8,
            format_reserved,
            mod2,
            mod6,
            assign6,
            mod8,
            assign8,
            signature,
            flags,
            reserved16,
            variable_rate,
            peak_data_rate,
            substreams,
            reserved2,
            extended_substream_info,
            substream_info,
            cm_reserved6,
            control_enabled,
            cm_reserved1,
            drc_start_up_gain,
            dialnorm2,
            mix2,
            dialnorm6,
            mix6,
            source6,
            dialnorm8,
            mix8,
            source8,
            cm_reserved_last,
            extra_present,
            extra,
            size,
            crc_ok,
        })
    }

    pub fn constant_fields(&self) -> ConstantFields {
        ConstantFields {
            rate_code: self.rate_code,
            mc_type6: self.mc_type6,
            mc_type8: self.mc_type8,
            mod2: self.mod2,
            mod6: self.mod6,
            assign6: self.assign6,
            mod8: self.mod8,
            assign8: self.assign8,
            substreams: self.substreams,
            substream_info: self.substream_info,
            extended_substream_info: self.extended_substream_info,
        }
    }

    /// 40 samples at 44.1/48 kHz, doubling with each rate step (2018 §2.2).
    pub fn samples_per_au(&self) -> usize {
        40 << (self.rate_code & 3)
    }

    /// 75 ms in samples, rounded up.
    pub fn samples_per_75ms(&self) -> usize {
        let sr = self.sample_rate.unwrap_or(48_000) as usize;
        (sr * 75).div_ceil(1000)
    }
}

/// One entry of the substream directory.
#[derive(Debug, Clone, Copy, Default)]
pub struct DirEntry {
    pub extra_word: bool,
    pub restart_nonexistent: bool,
    pub crc_present: bool,
    pub reserved: bool,
    /// End of the segment in bytes from the end of the directory.
    pub end: usize,
    pub drc_word: Option<u16>,
}

pub fn parse_directory(data: &[u8], substreams: usize) -> Result<(Vec<DirEntry>, usize), Eof> {
    let mut b = BitReader::new(data);
    let mut v = Vec::with_capacity(substreams);
    for _ in 0..substreams {
        let mut e = DirEntry {
            extra_word: b.bit()?,
            restart_nonexistent: b.bit()?,
            crc_present: b.bit()?,
            reserved: b.bit()?,
            end: b.get(12)? as usize * 2,
            drc_word: None,
        };
        if e.extra_word {
            e.drc_word = Some(b.get(16)? as u16);
        }
        v.push(e);
    }
    Ok((v, b.pos() / 8))
}

// ---------------------------------------------------------------- channel labels

const ASSIGN6: [&[&str]; 5] = [&["L", "R"], &["C"], &["LFE"], &["Ls", "Rs"], &["Tfl", "Tfr"]];
const ASSIGN8: [&[&str]; 13] = [
    &["L", "R"],
    &["C"],
    &["LFE"],
    &["Ls", "Rs"],
    &["Tfl", "Tfr"],
    &["Lsc", "Rsc"],
    &["Lb", "Rb"],
    &["Cb"],
    &["Tc"],
    &["Lsd", "Rsd"],
    &["Lw", "Rw"],
    &["Tfc"],
    &["LFE2"],
];

/// Channels of the 6-channel presentation, in output order (2018 Table 7).
pub fn labels6(assign: u32) -> Vec<&'static str> {
    (0..5).filter(|i| assign >> i & 1 != 0).flat_map(|i| ASSIGN6[i].iter().copied()).collect()
}

/// Channels of the 8-channel presentation (2018 Tables 10 and 11).
pub fn labels8(assign: u32, flags: u32) -> Vec<&'static str> {
    if flags & 0x0800 != 0 {
        let mut v: Vec<&'static str> =
            (0..4).filter(|i| assign >> i & 1 != 0).flat_map(|i| ASSIGN8[i].iter().copied()).collect();
        if assign & 0x10 != 0 {
            v.extend(["Tsl", "Tsr"]);
        }
        v
    } else {
        (0..13).filter(|i| assign >> i & 1 != 0).flat_map(|i| ASSIGN8[i].iter().copied()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_follow_the_spec_tables() {
        assert_eq!(labels6(0x0F), ["L", "R", "C", "LFE", "Ls", "Rs"]);
        assert_eq!(labels8(0x4F, 0), ["L", "R", "C", "LFE", "Ls", "Rs", "Lb", "Rb"]);
        assert_eq!(labels8(0x1F, 0x0800), ["L", "R", "C", "LFE", "Ls", "Rs", "Tsl", "Tsr"]);
    }

    #[test]
    fn frame_sizes() {
        assert_eq!(sample_rate(9), Some(88_200));
        assert_eq!(sample_rate(5), None);
    }
}
