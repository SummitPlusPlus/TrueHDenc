//! Channel layouts as FFmpeg describes them, and what TrueHD makes of them.

use thdenc::Layout;

/// FFmpeg's channel names and their WAVE mask bits (`libavutil/channel_layout.h`).
const CHANNELS: &[(&str, u32)] = &[
    ("FL", 0x1),
    ("FR", 0x2),
    ("FC", 0x4),
    ("LFE", 0x8),
    ("BL", 0x10),
    ("BR", 0x20),
    ("FLC", 0x40),
    ("FRC", 0x80),
    ("BC", 0x100),
    ("SL", 0x200),
    ("SR", 0x400),
    ("TC", 0x800),
    ("TFL", 0x1000),
    ("TFC", 0x2000),
    ("TFR", 0x4000),
    ("TBL", 0x8000),
    ("TBC", 0x10000),
    ("TBR", 0x20000),
];

/// FFmpeg's named layouts (`channel_layout_map` in `libavutil/channel_layout.c`),
/// each in the order FFmpeg decodes it to.
const NAMED: &[(&str, &str)] = &[
    ("mono", "FC"),
    ("stereo", "FL+FR"),
    ("2.1", "FL+FR+LFE"),
    ("3.0", "FL+FR+FC"),
    ("3.0(back)", "FL+FR+BC"),
    ("4.0", "FL+FR+FC+BC"),
    ("quad", "FL+FR+BL+BR"),
    ("quad(side)", "FL+FR+SL+SR"),
    ("3.1", "FL+FR+FC+LFE"),
    ("5.0", "FL+FR+FC+BL+BR"),
    ("5.0(side)", "FL+FR+FC+SL+SR"),
    ("4.1", "FL+FR+FC+LFE+BC"),
    ("5.1", "FL+FR+FC+LFE+BL+BR"),
    ("5.1(side)", "FL+FR+FC+LFE+SL+SR"),
    ("6.0", "FL+FR+FC+BC+SL+SR"),
    ("6.0(front)", "FL+FR+FLC+FRC+SL+SR"),
    ("3.1.2", "FL+FR+FC+LFE+TFL+TFR"),
    ("hexagonal", "FL+FR+FC+BL+BR+BC"),
    ("6.1", "FL+FR+FC+LFE+BC+SL+SR"),
    ("6.1(back)", "FL+FR+FC+LFE+BL+BR+BC"),
    ("6.1(front)", "FL+FR+LFE+FLC+FRC+SL+SR"),
    ("7.0", "FL+FR+FC+BL+BR+SL+SR"),
    ("7.0(front)", "FL+FR+FC+FLC+FRC+SL+SR"),
    ("7.1", "FL+FR+FC+LFE+BL+BR+SL+SR"),
    ("7.1(wide)", "FL+FR+FC+LFE+BL+BR+FLC+FRC"),
    ("7.1(wide-side)", "FL+FR+FC+LFE+FLC+FRC+SL+SR"),
    ("5.1.2", "FL+FR+FC+LFE+SL+SR+TFL+TFR"),
    ("octagonal", "FL+FR+FC+BL+BR+BC+SL+SR"),
    ("5.1.4", "FL+FR+FC+LFE+BL+BR+TFL+TFR+TBL+TBR"),
    ("7.1.2", "FL+FR+FC+LFE+BL+BR+SL+SR+TFL+TFR"),
    ("7.1.4", "FL+FR+FC+LFE+BL+BR+SL+SR+TFL+TFR+TBL+TBR"),
];

/// A source track's channels in the order FFmpeg decodes them to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelLayout {
    /// FFmpeg's description ("7.1", "5.1(side)", "FL+FR+LFE", "6 channels").
    pub description: String,
    /// The WAVE mask bit of each channel, in decoded order; empty when FFmpeg
    /// only knows the channel count.
    pub channels: Vec<u32>,
}

impl ChannelLayout {
    /// Parses FFmpeg's description of a layout (as `ffprobe` prints it).
    pub fn parse(description: &str, count: u32) -> ChannelLayout {
        let d = description.trim();
        let list = NAMED.iter().find(|(n, _)| *n == d).map(|(_, l)| (*l).to_string()).or_else(|| {
            // "6 channels (FL+FR+...)" or a bare "FL+FR+...".
            let inner = match (d.find('('), d.rfind(')')) {
                (Some(a), Some(b)) if b > a && d[..a].trim_end().ends_with("channels") => &d[a + 1..b],
                _ => d,
            };
            inner.contains('+').then(|| inner.to_string()).or_else(|| bit(inner).map(|_| inner.to_string()))
        });
        // Without a layout (PCM in Matroska, which has no channel mask) the
        // WAVE default for the channel count, as Matroska's PCM uses it.
        let list = list.or_else(|| {
            let default = match count {
                1 => "mono",
                2 => "stereo",
                6 => "5.1",
                8 => "7.1",
                _ => return None,
            };
            NAMED.iter().find(|(n, _)| *n == default).map(|(_, l)| (*l).to_string())
        });
        let channels = list
            .and_then(|l| l.split('+').map(|c| bit(c.trim())).collect::<Option<Vec<u32>>>())
            .filter(|c| c.len() == count as usize)
            .unwrap_or_default();
        ChannelLayout { description: d.to_string(), channels }
    }

    /// The WAVE channel mask, 0 when the channels are not known.
    pub fn mask(&self) -> u32 {
        self.channels.iter().fold(0, |m, c| m | c)
    }

    /// How `thdenc` carries this layout: its [`Layout`] and, when the decoded
    /// order is not the layout's order, the decoded channel to take for each
    /// of the layout's channels.
    ///
    /// A back surround pair without a side pair counts as the side pair (as
    /// for FFmpeg's "5.1", "hexagonal" and "6.1(back)"), which only renames
    /// the speakers TrueHD calls Ls and Rs.
    pub fn truehd(&self) -> Result<(Layout, Option<Vec<usize>>), thdenc::Error> {
        const BACK: u32 = 0x30;
        const SIDE: u32 = 0x600;
        if self.channels.is_empty() {
            return Err(thdenc::Error::UnsupportedChannelMask(0));
        }
        let mask = self.mask();
        let side_from_back = mask & BACK == BACK && mask & SIDE == 0;
        let renamed: Vec<u32> = self
            .channels
            .iter()
            .map(|&c| match c {
                0x10 if side_from_back => 0x200,
                0x20 if side_from_back => 0x400,
                c => c,
            })
            .collect();
        let new_mask = renamed.iter().fold(0, |m, c| m | c);
        let layout = Layout::from_channel_mask(new_mask).map_err(|_| thdenc::Error::UnsupportedChannelMask(mask))?;
        // The layout's order is ascending mask bits.
        let mut order: Vec<usize> = (0..renamed.len()).collect();
        order.sort_by_key(|&i| renamed[i]);
        let identity = order.iter().enumerate().all(|(i, &o)| i == o);
        Ok((layout, (!identity).then_some(order)))
    }

    /// The name a player shows for the TrueHD track ("7.1"), or FFmpeg's
    /// description when TrueHD can't carry the layout.
    pub fn short_name(&self) -> String {
        match self.truehd() {
            Ok((l, _)) => l.name().to_string(),
            Err(_) => self.description.replace('(', " ("),
        }
    }
}

impl ChannelLayout {
    /// A layout from WAVE mask bits, in FFmpeg's order (ascending bits).
    pub fn from_mask(mask: u32) -> ChannelLayout {
        let channels: Vec<u32> = CHANNELS.iter().map(|(_, b)| *b).filter(|b| mask & b != 0).collect();
        let names = channels.iter().map(|&b| channel_name(b)).collect::<Vec<_>>().join("+");
        let description = NAMED.iter().find(|(_, l)| *l == names).map(|(n, _)| (*n).to_string()).unwrap_or(names);
        ChannelLayout { description, channels }
    }

    /// FFmpeg's name of each channel, in decoded order ("FL", "LFE").
    pub fn names(&self) -> Vec<&'static str> {
        self.channels.iter().map(|&b| channel_name(b)).collect()
    }

    /// FFmpeg's description to pass to `-ch_layout` ("5.1(side)", "FL+FR+LFE").
    pub fn ffmpeg_name(&self) -> String {
        self.names().join("+")
    }

    /// "7.1", "5.1", "2.0", "1.0", as the app's Codec column writes it;
    /// FFmpeg's name for layouts TrueHD can't carry ("7.1 (wide)").
    pub fn label(&self) -> String {
        match self.short_name().as_str() {
            "mono" => "1.0".into(),
            "stereo" => "2.0".into(),
            "" => format!("{} ch", self.channels.len()),
            other => other.to_string(),
        }
    }
}

fn channel_name(bit: u32) -> &'static str {
    CHANNELS.iter().find(|(_, b)| *b == bit).map_or("?", |(n, _)| n)
}

fn bit(name: &str) -> Option<u32> {
    CHANNELS.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_layouts_map_to_truehd() {
        let cases = [
            ("mono", 1, Some(Layout::Mono), false),
            ("stereo", 2, Some(Layout::Stereo), false),
            ("5.1", 6, Some(Layout::Surround51), false),
            ("5.1(side)", 6, Some(Layout::Surround51), false),
            ("7.1", 8, Some(Layout::Surround71), false),
            ("6.1", 7, Some(Layout::Surround61), false),
            ("6.1(back)", 7, Some(Layout::Surround61), true),
            ("hexagonal", 6, Some(Layout::Surround60), true),
            ("7.1(wide)", 8, None, false),
            ("5.1.2", 8, None, false),
        ];
        for (name, n, want, reordered) in cases {
            let l = ChannelLayout::parse(name, n);
            assert_eq!(l.channels.len(), n as usize, "{name}");
            match (l.truehd(), want) {
                (Ok((got, order)), Some(want)) => {
                    assert_eq!(got, want, "{name}");
                    assert_eq!(order.is_some(), reordered, "{name}");
                }
                (Err(_), None) => {}
                (got, want) => panic!("{name}: {got:?} vs {want:?}"),
            }
        }
    }

    #[test]
    fn hexagonal_order_puts_back_centre_before_the_surround_pair() {
        let (_, order) = ChannelLayout::parse("hexagonal", 6).truehd().unwrap();
        assert_eq!(order.unwrap(), vec![0, 1, 2, 5, 3, 4]);
        let (_, order) = ChannelLayout::parse("6.1(back)", 7).truehd().unwrap();
        assert_eq!(order.unwrap(), vec![0, 1, 2, 3, 6, 4, 5]);
    }

    #[test]
    fn unnamed_and_unknown_layouts() {
        let l = ChannelLayout::parse("6 channels (FL+FR+FC+LFE+SL+SR)", 6);
        assert_eq!(l.mask(), 0x60F);
        let l = ChannelLayout::parse("FR+FL", 2);
        assert_eq!(l.truehd().unwrap(), (Layout::Stereo, Some(vec![1, 0])));
        let l = ChannelLayout::parse("6 channels", 6);
        assert_eq!(l.truehd().unwrap(), (Layout::Surround51, None));
        let l = ChannelLayout::parse("5 channels", 5);
        assert!(l.channels.is_empty() && l.truehd().is_err());
    }
}
