//! Which new tracks each source track offers (`docs/CONVERSIONS.md`).

use std::fmt;
use std::io::Cursor;

use crate::probe::{SourceKind, Track};

/// A new track's format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Target {
    Flac,
    TrueHd,
}

impl Target {
    pub fn name(self) -> &'static str {
        match self {
            Target::Flac => "FLAC",
            Target::TrueHd => "TrueHD",
        }
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Why a target is not offered for a track. `Display` gives the tooltip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unavailable {
    /// The track already is in this format.
    SameFormat(&'static str),
    /// A lossy Dolby track: the Arc plays it as it is (Chris, 2026-12-01).
    PlaysAsIs(&'static str),
    /// A codec the app doesn't convert.
    NotSupported(String),
    /// TrueHD can't carry this layout, rate or bit depth (thdenc's message).
    CantEncode { what: String, target: Target },
    /// FLAC can't hold this sample format (float, or more than 24 bits).
    FlacCantStore(String),
}

impl fmt::Display for Unavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unavailable::SameFormat(codec) => write!(f, "This track is already {codec}."),
            Unavailable::PlaysAsIs(codec) => {
                write!(f, "{codec} plays on the soundbar as it is. A copy would only be bigger.")
            }
            Unavailable::NotSupported(codec) => write!(f, "Can't convert {codec} tracks."),
            Unavailable::CantEncode { what, target: Target::TrueHd } => {
                write!(f, "Can't encode {what} to TrueHD. Use FLAC for this track.")
            }
            Unavailable::CantEncode { what, target } => write!(f, "Can't encode {what} to {target}."),
            Unavailable::FlacCantStore(what) => write!(f, "FLAC can't store {what}."),
        }
    }
}

/// What a source track offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub flac: Result<(), Unavailable>,
    pub truehd: Result<(), Unavailable>,
}

impl Offer {
    pub fn get(&self, target: Target) -> &Result<(), Unavailable> {
        match target {
            Target::Flac => &self.flac,
            Target::TrueHd => &self.truehd,
        }
    }
}

/// The new tracks `track` can give. `None` for tracks that aren't audio.
pub fn offer(track: &Track) -> Option<Offer> {
    let a = track.audio.as_ref()?;
    let lossy_dolby =
        |codec| Some(Offer { flac: Err(Unavailable::PlaysAsIs(codec)), truehd: Err(Unavailable::PlaysAsIs(codec)) });
    match a.source {
        SourceKind::Ac3 => return lossy_dolby("Dolby Digital"),
        SourceKind::Eac3 { atmos: false } => return lossy_dolby("Dolby Digital Plus"),
        SourceKind::Eac3 { atmos: true } => return lossy_dolby("Dolby Digital Plus Atmos"),
        SourceKind::Other => {
            let codec = a.codec_name.to_uppercase();
            return Some(Offer {
                flac: Err(Unavailable::NotSupported(codec.clone())),
                truehd: Err(Unavailable::NotSupported(codec)),
            });
        }
        _ => {}
    }
    let flac = if a.source == SourceKind::Flac {
        Err(Unavailable::SameFormat("FLAC"))
    } else {
        match a.bit_depth {
            Some(16..=24) => Ok(()),
            Some(b) => Err(Unavailable::FlacCantStore(format!("{b}-bit audio"))),
            None => Err(Unavailable::FlacCantStore(format!("{} audio", a.sample_fmt))),
        }
    };
    let truehd = if matches!(a.source, SourceKind::TrueHd | SourceKind::TrueHdAtmos) {
        Err(Unavailable::SameFormat("Dolby TrueHD"))
    } else {
        truehd_config(track).map(|_| ())
    };
    Some(Offer { flac, truehd })
}

/// The encoder configuration for a TrueHD copy of `track`, and the decoded
/// channel order to feed it (see [`crate::layout::ChannelLayout::truehd`]).
pub(crate) fn truehd_config(track: &Track) -> Result<(thdenc::Config, Option<Vec<usize>>), Unavailable> {
    let a = track.audio.as_ref().ok_or_else(|| Unavailable::NotSupported(track.codec.clone()))?;
    let cant = |what: String| Unavailable::CantEncode { what, target: Target::TrueHd };
    let (layout, order) = a.layout.truehd().map_err(|_| {
        cant(if a.layout.channels.is_empty() { format!("{} channels", a.channels) } else { a.layout.short_name() })
    })?;
    let bits = a.bit_depth.ok_or_else(|| cant(format!("{} audio", a.sample_fmt)))?;
    let config = thdenc::Config::new(layout, a.sample_rate, bits);
    // The encoder checks rate, depth and the rate limit for the layout.
    match thdenc::Encoder::new(config.clone(), Cursor::new(Vec::new())) {
        Ok(_) => Ok((config, order)),
        Err(thdenc::Error::UnsupportedBitDepth(b)) => Err(cant(format!("{b}-bit audio"))),
        Err(thdenc::Error::UnsupportedSampleRate(r)) => Err(cant(format!("{} kHz audio", khz(r)))),
        Err(thdenc::Error::SampleRateTooHighForLayout { sample_rate, .. }) => {
            Err(cant(format!("{} at {} kHz", layout.name(), khz(sample_rate))))
        }
        Err(e) => Err(cant(e.to_string())),
    }
}

fn khz(rate: u32) -> String {
    let k = f64::from(rate) / 1000.0;
    if rate % 1000 == 0 {
        format!("{k:.0}")
    } else {
        format!("{k:.1}")
    }
}
