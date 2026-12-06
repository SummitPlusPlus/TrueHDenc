//! Which new tracks each source track offers, the recommended one first
//! (`docs/CONVERSIONS.md`, `docs/research/dolby-targets-per-dts-type.md` §6,
//! `docs/research/add-or-replace.md`).

use std::fmt;
use std::io::Cursor;

use crate::layout::ChannelLayout;
use crate::probe::{AudioInfo, SourceKind, Track};

/// A new track's format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Target {
    Flac,
    TrueHd,
    /// Dolby Digital Plus (FFmpeg's `eac3` encoder): at most 5.1, 48 kHz.
    Eac3,
    /// Dolby Digital (FFmpeg's `ac3` encoder): at most 5.1, 640 kbit/s.
    Ac3,
}

impl Target {
    pub const ALL: [Target; 4] = [Target::TrueHd, Target::Eac3, Target::Ac3, Target::Flac];

    pub fn name(self) -> &'static str {
        match self {
            Target::Flac => "FLAC",
            Target::TrueHd => "TrueHD",
            Target::Eac3 => "E-AC-3",
            Target::Ac3 => "AC-3",
        }
    }

    /// E-AC-3 and AC-3: checked by sound, not bit for bit.
    pub fn is_lossy(self) -> bool {
        matches!(self, Target::Eac3 | Target::Ac3)
    }

    /// FFmpeg's encoder and raw format.
    pub(crate) fn ffmpeg_codec(self) -> &'static str {
        match self {
            Target::Flac => "flac",
            Target::TrueHd => "truehd",
            Target::Eac3 => "eac3",
            Target::Ac3 => "ac3",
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
    /// A Dolby track: the Arc plays it as it is (Chris, 2026-12-01).
    PlaysAsIs(&'static str),
    /// A codec the app doesn't convert.
    NotSupported(String),
    /// The target can't carry this layout, rate or bit depth.
    CantEncode { what: String, target: Target },
    /// FLAC can't hold this sample format (float, or more than 24 bits).
    FlacCantStore(String),
    /// A lossless track that only gets lossless copies (FLAC).
    KeepLossless(&'static str),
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
            Unavailable::KeepLossless(codec) => write!(f, "{codec} is lossless. Use TrueHD to keep it lossless."),
        }
    }
}

/// One entry of a source track's format list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Format {
    pub target: Target,
    /// The new track's layout.
    pub layout: ChannelLayout,
    pub sample_rate: u32,
    /// Bits per sample stored (TrueHD, FLAC).
    pub bits: Option<u8>,
    /// Bitrate in kbit/s (E-AC-3, AC-3).
    pub kbps: Option<u32>,
    /// What the format gives, for the list's tooltip.
    pub tip: String,
}

impl Format {
    /// "TrueHD 7.1", "E-AC-3 5.1": the format list's entry, the Codec column
    /// of the new track and its default name.
    pub fn label(&self) -> String {
        format!("{} {}", self.target.name(), self.layout.label())
    }

    /// "48 kHz, 24-bit", "48 kHz, 1024 kbps": the new track's Format column.
    pub fn detail(&self) -> String {
        match (self.bits, self.kbps) {
            (_, Some(k)) => format!("{}, {k} kbps", rate_label(self.sample_rate)),
            (Some(b), None) => format!("{}, {b}-bit", rate_label(self.sample_rate)),
            (None, None) => rate_label(self.sample_rate),
        }
    }
}

/// "48 kHz", "44.1 kHz".
pub fn rate_label(rate: u32) -> String {
    if rate % 1000 == 0 {
        format!("{} kHz", rate / 1000)
    } else {
        format!("{:.1} kHz", f64::from(rate) / 1000.0)
    }
}

/// What a source track offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// The formats the track can give, the recommended one first. Empty when
    /// it gives none (Dolby tracks, codecs the app doesn't convert).
    pub formats: Vec<Format>,
    /// Why each target missing from `formats` can't be made.
    pub missing: Vec<(Target, Unavailable)>,
}

impl Offer {
    pub fn get(&self, target: Target) -> Result<&Format, Unavailable> {
        if let Some(f) = self.formats.iter().find(|f| f.target == target) {
            return Ok(f);
        }
        Err(self
            .missing
            .iter()
            .find(|(t, _)| *t == target)
            .map(|(_, u)| u.clone())
            .unwrap_or_else(|| Unavailable::NotSupported(target.name().into())))
    }

    /// The format listed first and marked "(Recommended)".
    pub fn recommended(&self) -> Option<&Format> {
        self.formats.first()
    }

    /// Why nothing can be made, when nothing can.
    pub fn reason(&self) -> Option<&Unavailable> {
        if self.formats.is_empty() {
            self.missing.first().map(|(_, u)| u)
        } else {
            None
        }
    }
}

/// The new tracks `track` can give, the recommended one first. `None` for
/// tracks that aren't audio.
///
/// Recommended (Chris, 2026-12-05 and 06): TrueHD for lossless sources
/// (DTS-HD MA, DTS:X, PCM, FLAC), for DTS-HD HRA 6.1 and 7.1 (only TrueHD
/// keeps every channel) and for DTS at 44.1 kHz; E-AC-3 for every other DTS.
/// E-AC-3 and AC-3 are offered for every DTS and PCM track (6.1 and 7.1 as
/// 5.1, above 48 kHz at 48 kHz); FLAC wherever it can hold the audio, never
/// first. Dolby tracks get nothing: the soundbar plays them as they are.
pub fn offer(track: &Track) -> Option<Offer> {
    let a = track.audio.as_ref()?;
    let none =
        |why: Unavailable| Offer { formats: Vec::new(), missing: Target::ALL.map(|t| (t, why.clone())).to_vec() };
    match a.source {
        SourceKind::Ac3 => return Some(none(Unavailable::PlaysAsIs("Dolby Digital"))),
        SourceKind::Eac3 { atmos: false } => return Some(none(Unavailable::PlaysAsIs("Dolby Digital Plus"))),
        SourceKind::Eac3 { atmos: true } => return Some(none(Unavailable::PlaysAsIs("Dolby Digital Plus Atmos"))),
        SourceKind::TrueHd => return Some(none(Unavailable::PlaysAsIs("Dolby TrueHD"))),
        SourceKind::TrueHdAtmos => return Some(none(Unavailable::PlaysAsIs("Dolby TrueHD Atmos"))),
        SourceKind::Other => return Some(none(Unavailable::NotSupported(a.codec_name.to_uppercase()))),
        _ => {}
    }
    let order = if lossless_first(a) {
        [Target::TrueHd, Target::Eac3, Target::Ac3, Target::Flac]
    } else {
        [Target::Eac3, Target::Ac3, Target::TrueHd, Target::Flac]
    };
    let mut offer = Offer { formats: Vec::new(), missing: Vec::new() };
    for target in order {
        match format(track, a, target) {
            Ok(f) => offer.formats.push(f),
            Err(why) => offer.missing.push((target, why)),
        }
    }
    Some(offer)
}

/// Whether TrueHD is the recommended format (see [`offer`]).
fn lossless_first(a: &AudioInfo) -> bool {
    match a.source {
        SourceKind::DtsHdHra => a.channels > 6 || a.sample_rate == 44_100,
        s if s.is_dts() => s.is_lossless() || a.sample_rate == 44_100,
        _ => true,
    }
}

fn format(track: &Track, a: &AudioInfo, target: Target) -> Result<Format, Unavailable> {
    match target {
        Target::TrueHd => {
            let t = truehd_plan(track)?;
            let layout = ChannelLayout::from_mask(t.config.layout.channel_mask());
            Ok(Format {
                target,
                layout: label_layout(&layout, a),
                sample_rate: a.sample_rate,
                bits: Some(t.config.bit_depth),
                kbps: None,
                tip: truehd_tip(a, t.rounded_from.is_some()),
            })
        }
        Target::Flac => {
            flac_ok(a)?;
            Ok(Format {
                target,
                layout: a.layout.clone(),
                sample_rate: a.sample_rate,
                bits: a.bit_depth,
                kbps: None,
                tip: "Lossless. Players decode FLAC and send PCM, which the player or Windows can still change on the way."
                    .into(),
            })
        }
        // FLAC tracks keep their offer of app 0.1: TrueHD only.
        Target::Eac3 | Target::Ac3 if a.source == SourceKind::Flac => Err(Unavailable::KeepLossless("FLAC")),
        Target::Eac3 | Target::Ac3 => {
            let p = lossy_plan(a, target)?;
            let kbps = p.kbps;
            let tip = lossy_tip(a, &p, target);
            Ok(Format { target, layout: p.layout, sample_rate: p.sample_rate, bits: None, kbps: Some(kbps), tip })
        }
    }
}

/// The source's layout, so that a TrueHD copy of a "5.1" (back pair) track
/// is still called 5.1.
fn label_layout(truehd: &ChannelLayout, a: &AudioInfo) -> ChannelLayout {
    if truehd.channels.len() == a.layout.channels.len() {
        a.layout.clone()
    } else {
        truehd.clone()
    }
}

fn flac_ok(a: &AudioInfo) -> Result<(), Unavailable> {
    match a.source {
        SourceKind::Flac => Err(Unavailable::SameFormat("FLAC")),
        _ if a.is_float() => Err(Unavailable::FlacCantStore("floating-point audio".into())),
        _ => match a.bit_depth {
            Some(16..=24) => Ok(()),
            Some(b) => Err(Unavailable::FlacCantStore(format!("{b}-bit audio"))),
            None => Err(Unavailable::FlacCantStore(format!("{} audio", a.sample_fmt))),
        },
    }
}

fn truehd_tip(a: &AudioInfo, rounded: bool) -> String {
    match a.source {
        SourceKind::DtsHdMa | SourceKind::DtsX => {
            "Dolby TrueHD, lossless: the same sound as the DTS-HD track, bit for bit.".into()
        }
        SourceKind::Pcm if rounded => {
            "Dolby TrueHD, bitstreamed, so the player can't change it. The samples are rounded to 24 bits, the most TrueHD stores."
                .into()
        }
        SourceKind::Pcm => {
            "Dolby TrueHD, lossless and bitstreamed, so the player can't change it. About 0.6 times the size of the PCM track."
                .into()
        }
        SourceKind::Flac => "Dolby TrueHD, lossless and bitstreamed, so the player can't change it.".into(),
        SourceKind::DtsHdHra if a.channels > 6 => format!(
            "Dolby TrueHD {}. Only TrueHD keeps all {} channels; about 2.7 times the size of the DTS track.",
            a.layout.label(),
            a.channels
        ),
        SourceKind::DtsEs if a.channels > 6 => {
            "Lossless copy of this DTS track with the back centre as its own channel, about 3 times larger.".into()
        }
        _ => "Lossless copy of this DTS track: sounds the same, about 3 times larger.".into(),
    }
}

fn lossy_tip(a: &AudioInfo, p: &LossyPlan, target: Target) -> String {
    let lay = p.layout.label();
    if target == Target::Ac3 {
        return format!("Dolby Digital at {} kbps. For older receivers without Dolby Digital Plus.", p.kbps);
    }
    let how = if p.core_only {
        ", made from the track's 48 kHz core"
    } else if p.fold && a.source.is_dts() {
        ", using the track's own 5.1 downmix"
    } else if p.fold {
        ", downmixed to 5.1"
    } else if p.resample {
        ", resampled to 48 kHz"
    } else {
        ""
    };
    match a.source {
        SourceKind::DtsHdMa | SourceKind::DtsX => format!(
            "Dolby Digital Plus {lay} at {} kbps{how}. Lossy, about a fifth of the TrueHD track's size.",
            p.kbps
        ),
        SourceKind::Pcm => format!(
            "Dolby Digital Plus {lay} at {} kbps{how}. Lossy, about a quarter of the TrueHD track's size.",
            p.kbps
        ),
        _ if how.is_empty() => format!(
            "Dolby Digital Plus at {} kbps. Smaller than the DTS track and plays on Dolby-only soundbars.",
            p.kbps
        ),
        _ => format!("Dolby Digital Plus {lay} at {} kbps{how}.", p.kbps),
    }
}

/// How a TrueHD copy of a track is made.
#[derive(Debug, Clone)]
pub(crate) struct TrueHdPlan {
    pub config: thdenc::Config,
    /// The decoded channel to take for each of the layout's channels, when
    /// the order differs (see [`crate::layout::ChannelLayout::truehd`]).
    pub order: Option<Vec<usize>>,
    /// Source samples deeper than TrueHD stores (32-bit, float): rounded to
    /// 24 bits. The bit depth they came with (32 for float).
    pub rounded_from: Option<u8>,
}

/// The encoder configuration for a TrueHD copy of `track`, and how its
/// samples are fed to it.
pub(crate) fn truehd_plan(track: &Track) -> Result<TrueHdPlan, Unavailable> {
    let a = track.audio.as_ref().ok_or_else(|| Unavailable::NotSupported(track.codec.clone()))?;
    let cant = |what: String| Unavailable::CantEncode { what, target: Target::TrueHd };
    let (layout, order) = a.layout.truehd().map_err(|_| {
        cant(if a.layout.channels.is_empty() { format!("{} channels", a.channels) } else { a.layout.short_name() })
    })?;
    // TrueHD stores 16 to 24 bits. 8-bit PCM goes in as 16 (exactly), 32-bit
    // and float are rounded to 24 (Chris, 2026-12-06: the best choice for
    // them; 24 bits reach 144 dB below full scale).
    let source_bits = if a.is_float() { Some(32) } else { a.bit_depth };
    let source_bits = source_bits.ok_or_else(|| cant(format!("{} audio", a.sample_fmt)))?;
    let bits = source_bits.clamp(16, 24);
    let rounded_from = (source_bits > 24 || a.is_float()).then_some(source_bits);
    let config = thdenc::Config::new(layout, a.sample_rate, bits);
    // The encoder checks rate, depth and the rate limit for the layout.
    match thdenc::Encoder::new(config.clone(), Cursor::new(Vec::new())) {
        Ok(_) => Ok(TrueHdPlan { config, order, rounded_from }),
        Err(thdenc::Error::UnsupportedBitDepth(b)) => Err(cant(format!("{b}-bit audio"))),
        Err(thdenc::Error::UnsupportedSampleRate(r)) => Err(cant(format!("{} audio", rate_label(r)))),
        Err(thdenc::Error::SampleRateTooHighForLayout { sample_rate, .. }) => {
            Err(cant(format!("{} at {}", layout.name(), rate_label(sample_rate))))
        }
        Err(e) => Err(cant(e.to_string())),
    }
}

/// The layouts FFmpeg's AC-3 and E-AC-3 encoders take (`ff_ac3_ch_layouts`),
/// without the LFE bit, which each may add.
const AC3_MASKS: [u32; 9] = [0x4, 0x3, 0x103, 0x7, 0x603, 0x33, 0x107, 0x607, 0x37];
/// Channels a fold to 5.1 knows where to put: fronts, centre, LFE, side,
/// back and back-centre surrounds.
const FOLDABLE: u32 = 0x1 | 0x2 | 0x4 | 0x8 | 0x10 | 0x20 | 0x100 | 0x200 | 0x400;
const LFE: u32 = 0x8;

/// How the PCM for an E-AC-3 or AC-3 copy is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LossyPlan {
    /// The new track's layout.
    pub layout: ChannelLayout,
    pub sample_rate: u32,
    pub kbps: u32,
    /// More channels than 5.1, or a layout the encoder doesn't take: made 5.1
    /// (5.0 without LFE). For DTS with an LFE the decoder is asked for the
    /// track's own 5.1 downmix (`-downmix 5.1(side)`); whatever it can't
    /// downmix, the engine folds ([`crate::fold`]).
    pub fold: bool,
    /// Ask FFmpeg's DTS decoder for its 5.1 downmix.
    pub decoder_downmix: bool,
    /// DTS 96/24: decode the 48 kHz core only (`-core_only 1`).
    pub core_only: bool,
    /// The decode is resampled to `sample_rate` (sources above 48 kHz, and
    /// rates the encoder doesn't take).
    pub resample: bool,
}

pub(crate) fn lossy_plan(a: &AudioInfo, target: Target) -> Result<LossyPlan, Unavailable> {
    let mask = a.layout.mask();
    let cant = |what: String| Unavailable::CantEncode { what, target };
    if mask == 0 {
        return Err(cant(format!("{} channels", a.channels)));
    }
    let (layout, fold) = if AC3_MASKS.contains(&(mask & !LFE)) {
        // AC-3 has one surround pair; FFmpeg's decoders call it the side
        // pair, so a back-pair source is written (and checked) as side.
        if mask & 0x30 != 0 && mask & 0x600 == 0 {
            (ChannelLayout::from_mask((mask & !0x30) | 0x600), false)
        } else {
            (a.layout.clone(), false)
        }
    } else if mask & !FOLDABLE == 0 && mask & 0x3 == 0x3 {
        (ChannelLayout::from_mask(0x607 | (mask & LFE)), true)
    } else {
        return Err(cant(a.layout.short_name()));
    };
    let core_only = a.source == SourceKind::Dts9624;
    let decoded_rate = if core_only && a.sample_rate > 48_000 { a.sample_rate / 2 } else { a.sample_rate };
    let (sample_rate, resample) = match decoded_rate {
        32_000 | 44_100 | 48_000 => (decoded_rate, false),
        _ => (48_000, true),
    };
    let channels = layout.channels.len();
    let kbps = match target {
        Target::Ac3 if channels <= 2 => 448,
        Target::Ac3 => 640,
        _ => eac3_kbps(a, channels),
    };
    Ok(LossyPlan {
        layout,
        sample_rate,
        kbps,
        fold,
        decoder_downmix: fold && a.source.is_dts() && mask & LFE != 0,
        core_only,
        resample,
    })
}

/// E-AC-3 bitrate (`dolby-targets-per-dts-type.md` §2): for a lossy source
/// the smallest of 640, 768 and 1024 kbit/s that is at least the source's
/// bitrate; 1024 for lossless sources; stereo and mono at most 640.
fn eac3_kbps(a: &AudioInfo, channels: usize) -> u32 {
    let cap = if channels <= 2 { 640 } else { 1024 };
    if a.source.is_lossless() {
        return cap;
    }
    match a.bit_rate {
        Some(b) => [640, 768, 1024].into_iter().find(|&k| k * 1000 >= b).unwrap_or(1024).min(cap),
        None => cap,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::{TrackFlags, TrackKind};

    fn track(source: SourceKind, layout: &str, channels: u32, rate: u32, bits: Option<u8>, kbps: u32) -> Track {
        Track {
            id: 1,
            ffmpeg_index: 1,
            kind: TrackKind::Audio,
            codec: String::new(),
            language: "eng".into(),
            language_ietf: None,
            name: None,
            default: true,
            forced: false,
            enabled: true,
            flags: TrackFlags::default(),
            start_ns: 0,
            frame_ns: None,
            audio: Some(AudioInfo {
                source,
                codec_name: match source {
                    SourceKind::Pcm => "pcm_s24le",
                    SourceKind::Flac => "flac",
                    _ => "dts",
                }
                .into(),
                profile: String::new(),
                channels,
                layout: ChannelLayout::parse(layout, channels),
                sample_rate: rate,
                bit_depth: bits,
                sample_fmt: if bits.is_some() { "s32p" } else { "flt" }.into(),
                bit_rate: (kbps > 0).then_some(kbps * 1000),
            }),
        }
    }

    fn list(t: &Track) -> Vec<String> {
        offer(t).unwrap().formats.iter().map(|f| format!("{} {}", f.label(), f.detail())).collect()
    }

    /// The format lists of the approved mockup (add-or-replace.md).
    #[test]
    fn format_lists_follow_the_plan() {
        use SourceKind::*;
        let cases: &[(Track, &[&str])] = &[
            (
                track(DtsHdMa, "7.1", 8, 48_000, Some(24), 5979),
                &[
                    "TrueHD 7.1 48 kHz, 24-bit",
                    "E-AC-3 5.1 48 kHz, 1024 kbps",
                    "AC-3 5.1 48 kHz, 640 kbps",
                    "FLAC 7.1 48 kHz, 24-bit",
                ],
            ),
            (
                track(DtsX, "7.1", 8, 48_000, Some(24), 3457),
                &[
                    "TrueHD 7.1 48 kHz, 24-bit",
                    "E-AC-3 5.1 48 kHz, 1024 kbps",
                    "AC-3 5.1 48 kHz, 640 kbps",
                    "FLAC 7.1 48 kHz, 24-bit",
                ],
            ),
            (
                track(Dts, "5.1(side)", 6, 48_000, Some(24), 1509),
                &[
                    "E-AC-3 5.1 48 kHz, 1024 kbps",
                    "AC-3 5.1 48 kHz, 640 kbps",
                    "TrueHD 5.1 48 kHz, 24-bit",
                    "FLAC 5.1 48 kHz, 24-bit",
                ],
            ),
            (
                track(Dts, "5.1(side)", 6, 48_000, Some(24), 754),
                &[
                    "E-AC-3 5.1 48 kHz, 768 kbps",
                    "AC-3 5.1 48 kHz, 640 kbps",
                    "TrueHD 5.1 48 kHz, 24-bit",
                    "FLAC 5.1 48 kHz, 24-bit",
                ],
            ),
            (
                track(DtsHdHra, "7.1", 8, 48_000, Some(24), 2046),
                &[
                    "TrueHD 7.1 48 kHz, 24-bit",
                    "E-AC-3 5.1 48 kHz, 1024 kbps",
                    "AC-3 5.1 48 kHz, 640 kbps",
                    "FLAC 7.1 48 kHz, 24-bit",
                ],
            ),
            (
                track(DtsHdHra, "5.1(side)", 6, 48_000, Some(24), 1509),
                &[
                    "E-AC-3 5.1 48 kHz, 1024 kbps",
                    "AC-3 5.1 48 kHz, 640 kbps",
                    "TrueHD 5.1 48 kHz, 24-bit",
                    "FLAC 5.1 48 kHz, 24-bit",
                ],
            ),
            (
                track(DtsEs, "6.1", 7, 48_000, Some(24), 1509),
                &[
                    "E-AC-3 5.1 48 kHz, 1024 kbps",
                    "AC-3 5.1 48 kHz, 640 kbps",
                    "TrueHD 6.1 48 kHz, 24-bit",
                    "FLAC 6.1 48 kHz, 24-bit",
                ],
            ),
            (
                track(Dts9624, "5.1(side)", 6, 96_000, Some(24), 1509),
                &[
                    "E-AC-3 5.1 48 kHz, 1024 kbps",
                    "AC-3 5.1 48 kHz, 640 kbps",
                    "TrueHD 5.1 96 kHz, 24-bit",
                    "FLAC 5.1 96 kHz, 24-bit",
                ],
            ),
            (
                track(DtsExpress, "stereo", 2, 48_000, Some(24), 192),
                &[
                    "E-AC-3 2.0 48 kHz, 640 kbps",
                    "AC-3 2.0 48 kHz, 448 kbps",
                    "TrueHD 2.0 48 kHz, 24-bit",
                    "FLAC 2.0 48 kHz, 24-bit",
                ],
            ),
            (
                track(Dts, "5.1(side)", 6, 44_100, Some(24), 1411),
                &[
                    "TrueHD 5.1 44.1 kHz, 24-bit",
                    "E-AC-3 5.1 44.1 kHz, 1024 kbps",
                    "AC-3 5.1 44.1 kHz, 640 kbps",
                    "FLAC 5.1 44.1 kHz, 24-bit",
                ],
            ),
            (
                track(Pcm, "5.1", 6, 48_000, Some(24), 0),
                &[
                    "TrueHD 5.1 48 kHz, 24-bit",
                    "E-AC-3 5.1 48 kHz, 1024 kbps",
                    "AC-3 5.1 48 kHz, 640 kbps",
                    "FLAC 5.1 48 kHz, 24-bit",
                ],
            ),
            (
                track(Pcm, "stereo", 2, 96_000, Some(24), 0),
                &[
                    "TrueHD 2.0 96 kHz, 24-bit",
                    "E-AC-3 2.0 48 kHz, 640 kbps",
                    "AC-3 2.0 48 kHz, 448 kbps",
                    "FLAC 2.0 96 kHz, 24-bit",
                ],
            ),
            (
                track(Pcm, "7.1", 8, 48_000, Some(16), 0),
                &[
                    "TrueHD 7.1 48 kHz, 16-bit",
                    "E-AC-3 5.1 48 kHz, 1024 kbps",
                    "AC-3 5.1 48 kHz, 640 kbps",
                    "FLAC 7.1 48 kHz, 16-bit",
                ],
            ),
            // 32-bit and float PCM: TrueHD at 24 bits (Chris, 2026-12-06); FLAC can't.
            (
                track(Pcm, "5.1", 6, 48_000, Some(32), 0),
                &["TrueHD 5.1 48 kHz, 24-bit", "E-AC-3 5.1 48 kHz, 1024 kbps", "AC-3 5.1 48 kHz, 640 kbps"],
            ),
            (
                track(Pcm, "5.1", 6, 48_000, None, 0),
                &["TrueHD 5.1 48 kHz, 24-bit", "E-AC-3 5.1 48 kHz, 1024 kbps", "AC-3 5.1 48 kHz, 640 kbps"],
            ),
            // 7.1 at 192 kHz: more than TrueHD carries, E-AC-3 first.
            (
                track(Pcm, "7.1", 8, 192_000, Some(24), 0),
                &["E-AC-3 5.1 48 kHz, 1024 kbps", "AC-3 5.1 48 kHz, 640 kbps", "FLAC 7.1 192 kHz, 24-bit"],
            ),
            // Wides: only FLAC.
            (track(DtsHdMa, "7.1(wide)", 8, 48_000, Some(24), 0), &["FLAC 7.1 (wide) 48 kHz, 24-bit"]),
            // FLAC keeps its offer: TrueHD only.
            (track(Flac, "5.1(side)", 6, 48_000, Some(24), 0), &["TrueHD 5.1 48 kHz, 24-bit"]),
        ];
        for (t, want) in cases {
            let a = t.audio.as_ref().unwrap();
            assert_eq!(list(t), *want, "{:?} {}", a.source, a.layout.description);
        }
    }

    #[test]
    fn dolby_tracks_offer_nothing() {
        for (source, codec) in [
            (SourceKind::Ac3, "Dolby Digital"),
            (SourceKind::Eac3 { atmos: true }, "Dolby Digital Plus Atmos"),
            (SourceKind::TrueHd, "Dolby TrueHD"),
            (SourceKind::TrueHdAtmos, "Dolby TrueHD Atmos"),
        ] {
            let o = offer(&track(source, "7.1", 8, 48_000, None, 0)).unwrap();
            assert!(o.formats.is_empty());
            assert_eq!(
                o.reason().unwrap().to_string(),
                format!("{codec} plays on the soundbar as it is. A copy would only be bigger.")
            );
        }
    }

    #[test]
    fn how_lossy_copies_are_made() {
        let p = |t: &Track, target| lossy_plan(t.audio.as_ref().unwrap(), target).unwrap();
        // DTS 7.1 with LFE: the decoder's own 5.1 downmix.
        let ma = p(&track(SourceKind::DtsHdMa, "7.1", 8, 96_000, Some(24), 0), Target::Eac3);
        assert!(ma.fold && ma.decoder_downmix && ma.resample && !ma.core_only);
        assert_eq!((ma.layout.ffmpeg_name().as_str(), ma.sample_rate), ("FL+FR+FC+LFE+SL+SR", 48_000));
        // PCM 7.1: folded by the engine.
        let pcm = p(&track(SourceKind::Pcm, "7.1", 8, 48_000, Some(24), 0), Target::Ac3);
        assert!(pcm.fold && !pcm.decoder_downmix && !pcm.resample);
        // 96/24: the core, no resampling.
        let core = p(&track(SourceKind::Dts9624, "5.1(side)", 6, 96_000, Some(24), 1509), Target::Eac3);
        assert!(core.core_only && !core.resample && !core.fold);
        assert_eq!(core.sample_rate, 48_000);
        // 5.1 with the back pair needs no fold; AC-3's surround pair is
        // written as the side pair.
        let back = p(&track(SourceKind::Pcm, "5.1", 6, 48_000, Some(24), 0), Target::Eac3);
        assert!(!back.fold);
        assert_eq!(back.layout.mask(), 0x60F);
    }

    #[test]
    fn tooltips() {
        let o = offer(&track(SourceKind::DtsHdHra, "7.1", 8, 48_000, Some(24), 2046)).unwrap();
        assert_eq!(
            o.formats[0].tip,
            "Dolby TrueHD 7.1. Only TrueHD keeps all 8 channels; about 2.7 times the size of the DTS track."
        );
        assert_eq!(o.formats[1].tip, "Dolby Digital Plus 5.1 at 1024 kbps, using the track's own 5.1 downmix.");
        let o = offer(&track(SourceKind::Dts, "5.1(side)", 6, 48_000, Some(24), 1509)).unwrap();
        assert_eq!(
            o.formats[0].tip,
            "Dolby Digital Plus at 1024 kbps. Smaller than the DTS track and plays on Dolby-only soundbars."
        );
        assert_eq!(o.formats[1].tip, "Dolby Digital at 640 kbps. For older receivers without Dolby Digital Plus.");
        let o = offer(&track(SourceKind::Pcm, "7.1", 8, 48_000, Some(24), 0)).unwrap();
        assert_eq!(
            o.formats[1].tip,
            "Dolby Digital Plus 5.1 at 1024 kbps, downmixed to 5.1. Lossy, about a quarter of the TrueHD track's size."
        );
    }
}
