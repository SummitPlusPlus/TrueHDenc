//! What `substream_info` says about the presentations (Dolby 2018, §4.2.8-4.2.9,
//! Tables 13-16), independent of what the substreams actually contain.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    Two,
    Six,
    Eight,
    Sixteen,
}

impl Class {
    pub fn max_channels(self) -> usize {
        match self {
            Class::Two => 2,
            Class::Six => 6,
            Class::Eight => 8,
            Class::Sixteen => 16,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Class::Two => "2ch",
            Class::Six => "6ch",
            Class::Eight => "8ch",
            Class::Sixteen => "16ch",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Presentation {
    pub class: Class,
    /// Substreams the presentation is decoded from, ascending.
    pub substreams: Vec<usize>,
    /// Set when the field declares the presentation to be a copy of a lower one.
    pub copy_of: Option<Class>,
}

impl Presentation {
    pub fn top(&self) -> usize {
        *self.substreams.last().unwrap()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Layout {
    pub presentations: Vec<Presentation>,
    pub illegal_6ch: bool,
    pub illegal_8ch: bool,
    /// Table 15 codes 010/011 name the 6ch presentation's substreams; set when
    /// they do not match what bits 3-2 say.
    pub copy_mismatch: bool,
    pub reserved_bits: u32,
    /// Substream count the field implies.
    pub expected_substreams: usize,
}

pub fn decode(substream_info: u32, extended: u32) -> Layout {
    let mut l = Layout { reserved_bits: substream_info & 3, ..Layout::default() };
    l.presentations.push(Presentation { class: Class::Two, substreams: vec![0], copy_of: None });

    let six_code = substream_info >> 2 & 3;
    let six: Option<(Vec<usize>, Option<Class>)> = match six_code {
        1 => Some((vec![0], Some(Class::Two))),
        2 => Some((vec![1], None)),
        3 => Some((vec![0, 1], None)),
        _ => None,
    };
    match &six {
        Some((s, c)) => l.presentations.push(Presentation { class: Class::Six, substreams: s.clone(), copy_of: *c }),
        None => l.illegal_6ch = true,
    }

    let eight_code = substream_info >> 4 & 7;
    let eight: Option<(Vec<usize>, Option<Class>)> = match eight_code {
        1 => Some((vec![0], Some(Class::Two))),
        2 => Some((vec![1], Some(Class::Six))),
        3 => Some((vec![0, 1], Some(Class::Six))),
        4 => Some((vec![2], None)),
        5 => Some((vec![0, 2], None)),
        6 => Some((vec![1, 2], None)),
        7 => Some((vec![0, 1, 2], None)),
        _ => None,
    };
    match &eight {
        Some((s, c)) => {
            if *c == Some(Class::Six) {
                l.copy_mismatch = six.as_ref().map(|(ss, _)| ss != s).unwrap_or(true);
            }
            l.presentations.push(Presentation { class: Class::Eight, substreams: s.clone(), copy_of: *c })
        }
        None => l.illegal_8ch = true,
    }

    if substream_info & 0x80 != 0 {
        let s = match extended & 3 {
            0 => vec![3],
            1 => vec![2, 3],
            2 => vec![1, 2, 3],
            _ => vec![0, 1, 2, 3],
        };
        l.presentations.push(Presentation { class: Class::Sixteen, substreams: s, copy_of: None });
    }

    l.expected_substreams = l.presentations.iter().flat_map(|p| p.substreams.iter().copied()).max().unwrap_or(0) + 1;
    l
}

/// Table 16: with a 16-channel presentation, each extended_substream_info value
/// permits only some 6ch/8ch codes.
pub fn extended_pair_permitted(substream_info: u32, extended: u32) -> bool {
    let six = substream_info >> 2 & 3;
    let eight = substream_info >> 4 & 7;
    match extended & 3 {
        0 => (4..=7).contains(&eight) && (1..=3).contains(&six),
        1 => eight == 4 && (six == 2 || six == 3),
        2 => eight == 6 && six == 2,
        _ => eight == 7 && six == 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sets(info: u32, ext: u32) -> Vec<(Class, Vec<usize>)> {
        decode(info, ext).presentations.into_iter().map(|p| (p.class, p.substreams)).collect()
    }

    #[test]
    fn dolby_seven_one() {
        // tests/reference/sample_7.1_TrueHD.mka
        let l = decode(0x7C, 0);
        assert_eq!(sets(0x7C, 0), [(Class::Two, vec![0]), (Class::Six, vec![0, 1]), (Class::Eight, vec![0, 1, 2])]);
        assert_eq!(l.expected_substreams, 3);
        assert!(!l.copy_mismatch && !l.illegal_6ch && !l.illegal_8ch);
    }

    #[test]
    fn five_one_value_claims_no_third_substream() {
        // 0x3C is right for 5.1 and is what clips A, B and D1 wrote for 7.1.
        let l = decode(0x3C, 0);
        assert_eq!(l.expected_substreams, 2);
        assert_eq!(l.presentations[2].copy_of, Some(Class::Six));
        assert_eq!(l.presentations[2].substreams, vec![0, 1]);
        assert!(!l.copy_mismatch);
    }

    #[test]
    fn dolby_atmos_reference() {
        // tests/reference/sample_7.1_MLP_FBA_TrueHD_Atmos.mka
        assert_eq!(
            sets(0xCC, 1),
            [(Class::Two, vec![0]), (Class::Six, vec![0, 1]), (Class::Eight, vec![2]), (Class::Sixteen, vec![2, 3])]
        );
        assert!(extended_pair_permitted(0xCC, 1));
        assert!(!extended_pair_permitted(0xFC, 1));
        assert!(extended_pair_permitted(0xFC, 3));
    }

    #[test]
    fn illegal_and_mismatched_codes() {
        assert!(decode(0x70, 0).illegal_6ch);
        assert!(decode(0x0C, 0).illegal_8ch);
        // "copy of the 6ch presentation in substreams 0 and 1" while the 6ch one is in substream 1
        assert!(decode(0x38, 0).copy_mismatch);
        assert_eq!(decode(0x14, 0).expected_substreams, 1);
    }
}
