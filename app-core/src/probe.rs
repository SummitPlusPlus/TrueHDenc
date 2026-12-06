//! What is in a source file: `mkvmerge -J` for the container and the track
//! properties it writes back (language tags, flags, names), `ffprobe` for
//! codec details (DTS profile, channel layout, bit depth).

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::layout::ChannelLayout;
use crate::process::{command, describe, output, CancelToken};
use crate::{Error, Tools};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackKind {
    Video,
    Audio,
    Subtitles,
    Other,
}

/// Flags a track carries besides default and forced.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TrackFlags {
    pub original: bool,
    pub commentary: bool,
    pub hearing_impaired: bool,
    pub visual_impaired: bool,
    pub text_descriptions: bool,
}

/// What an audio track is, as far as conversion goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    /// DTS-HD Master Audio (lossless), without DTS:X.
    DtsHdMa,
    /// DTS-HD Master Audio with DTS:X objects: only the bed can be decoded.
    DtsX,
    /// DTS-HD High Resolution (lossy).
    DtsHdHra,
    /// DTS core (lossy), DTS-ES Matrix included (it reads as plain DTS).
    Dts,
    /// DTS-ES Discrete 6.1: a 5.1 core (the disc's own 5.1 downmix) and the
    /// back centre as an extension (lossy).
    DtsEs,
    /// DTS 96/24: a 48 kHz core and an extension above 24 kHz (lossy).
    Dts9624,
    /// DTS Express: low-rate secondary audio, usually commentary (lossy).
    DtsExpress,
    /// Dolby TrueHD without Atmos.
    TrueHd,
    /// Dolby TrueHD with Atmos: the 7.1 (or 5.1) presentation can be decoded.
    TrueHdAtmos,
    /// Dolby Digital Plus, with or without Atmos.
    Eac3 { atmos: bool },
    /// Dolby Digital.
    Ac3,
    /// FLAC.
    Flac,
    /// Uncompressed PCM.
    Pcm,
    /// Anything else (AAC, Opus, MP3, ...).
    Other,
}

impl SourceKind {
    fn of(codec_name: &str, profile: &str) -> SourceKind {
        match codec_name {
            "dts" => match profile {
                p if p.starts_with("DTS-HD MA + DTS:X") => SourceKind::DtsX,
                "DTS-HD MA" => SourceKind::DtsHdMa,
                "DTS-HD HRA" => SourceKind::DtsHdHra,
                "DTS-ES" => SourceKind::DtsEs,
                "DTS 96/24" => SourceKind::Dts9624,
                "DTS Express" => SourceKind::DtsExpress,
                _ => SourceKind::Dts,
            },
            "truehd" if profile.contains("Atmos") => SourceKind::TrueHdAtmos,
            "truehd" | "mlp" => SourceKind::TrueHd,
            "eac3" => SourceKind::Eac3 { atmos: profile.contains("Atmos") },
            "ac3" => SourceKind::Ac3,
            "flac" => SourceKind::Flac,
            c if c.starts_with("pcm_") => SourceKind::Pcm,
            _ => SourceKind::Other,
        }
    }

    /// The codec's name as players show it ("DTS-HD MA", "Dolby TrueHD").
    pub fn name(self) -> &'static str {
        match self {
            SourceKind::DtsHdMa => "DTS-HD MA",
            SourceKind::DtsX => "DTS:X",
            SourceKind::DtsHdHra => "DTS-HD HRA",
            SourceKind::Dts => "DTS",
            SourceKind::DtsEs => "DTS-ES",
            SourceKind::Dts9624 => "DTS 96/24",
            SourceKind::DtsExpress => "DTS Express",
            SourceKind::TrueHd => "Dolby TrueHD",
            SourceKind::TrueHdAtmos => "Dolby TrueHD Atmos",
            SourceKind::Eac3 { atmos: false } => "Dolby Digital Plus",
            SourceKind::Eac3 { atmos: true } => "Dolby Digital Plus Atmos",
            SourceKind::Ac3 => "Dolby Digital",
            SourceKind::Flac => "FLAC",
            SourceKind::Pcm => "PCM",
            SourceKind::Other => "Audio",
        }
    }

    /// Whether FFmpeg's DTS decoder needs `-flags bitexact` (fixed point,
    /// integer output) for this source.
    pub(crate) fn is_dts(self) -> bool {
        matches!(
            self,
            SourceKind::DtsHdMa
                | SourceKind::DtsX
                | SourceKind::DtsHdHra
                | SourceKind::Dts
                | SourceKind::DtsEs
                | SourceKind::Dts9624
                | SourceKind::DtsExpress
        )
    }

    /// Whether the track holds the audio exactly (DTS-HD MA, TrueHD, FLAC,
    /// PCM): a lossy copy of it loses something, a lossless one nothing.
    pub fn is_lossless(self) -> bool {
        matches!(
            self,
            SourceKind::DtsHdMa
                | SourceKind::DtsX
                | SourceKind::TrueHd
                | SourceKind::TrueHdAtmos
                | SourceKind::Flac
                | SourceKind::Pcm
        )
    }
}

/// An audio track's format.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioInfo {
    pub source: SourceKind,
    /// FFmpeg's codec name ("dts", "truehd").
    pub codec_name: String,
    /// FFmpeg's profile ("DTS-HD MA + DTS:X"), empty if none.
    pub profile: String,
    pub channels: u32,
    pub layout: ChannelLayout,
    pub sample_rate: u32,
    /// Bits per sample of the decoded audio, if FFmpeg knows it.
    pub bit_depth: Option<u8>,
    /// FFmpeg's decoded sample format ("s32p", "fltp").
    pub sample_fmt: String,
    /// The track's bitrate in bit/s: what mkvmerge counted while writing it
    /// (the `BPS` statistics tag), else what the codec header says.
    pub bit_rate: Option<u32>,
}

impl AudioInfo {
    /// Floating-point samples (PCM float; lossy codecs FFmpeg decodes to
    /// float have no bit depth either and aren't converted).
    pub fn is_float(&self) -> bool {
        matches!(self.sample_fmt.as_str(), "flt" | "fltp" | "dbl" | "dblp")
    }
}

/// One track of the source file.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    /// mkvmerge's track ID (0-based, in file order); the app and the command
    /// line name tracks by it.
    pub id: u32,
    /// FFmpeg's stream index of the same track.
    pub ffmpeg_index: usize,
    pub kind: TrackKind,
    /// mkvmerge's codec name ("DTS-HD Master Audio", "HEVC/H.265/MPEG-H").
    pub codec: String,
    /// ISO 639-2 language ("eng", "und").
    pub language: String,
    /// IETF BCP 47 language ("en-US", "es-419"), if the file has one.
    pub language_ietf: Option<String>,
    pub name: Option<String>,
    pub default: bool,
    pub forced: bool,
    pub enabled: bool,
    pub flags: TrackFlags,
    /// Timestamp of the track's first block, in nanoseconds.
    pub start_ns: i64,
    /// Duration of one frame (Matroska's DefaultDuration), in nanoseconds.
    pub frame_ns: Option<u64>,
    pub audio: Option<AudioInfo>,
}

/// A probed source file.
#[derive(Debug, Clone)]
pub struct MediaInfo {
    pub path: PathBuf,
    pub file_size: u64,
    /// Length of the file, in seconds.
    pub duration: Option<f64>,
    pub title: Option<String>,
    pub tracks: Vec<Track>,
    pub attachments: usize,
    pub chapters: usize,
}

impl MediaInfo {
    pub fn track(&self, id: u32) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    pub fn audio_tracks(&self) -> impl Iterator<Item = &Track> {
        self.tracks.iter().filter(|t| t.kind == TrackKind::Audio)
    }
}

/// Reads a source file. Only Matroska files are accepted.
pub fn probe(tools: &Tools, path: &Path) -> Result<MediaInfo, Error> {
    probe_with(tools, path, &CancelToken::new())
}

pub(crate) fn probe_with(tools: &Tools, path: &Path, cancel: &CancelToken) -> Result<MediaInfo, Error> {
    let file_size = std::fs::metadata(path).map_err(|e| Error::io(path, e))?.len();
    let mkv = mkvmerge_json(tools, path, cancel)?;
    let ff = ffprobe_json(tools, path, cancel)?;
    parse(path, file_size, &mkv, &ff)
}

pub(crate) fn mkvmerge_json(tools: &Tools, path: &Path, cancel: &CancelToken) -> Result<Value, Error> {
    let mut cmd = tools.mkvmerge_command();
    cmd.arg("-J").arg(path);
    let what = describe(&cmd);
    let (_, out, err) = output(cmd, cancel).map_err(|e| Error::tool(&tools.mkvmerge, e))?;
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    serde_json::from_slice(&out).map_err(|e| Error::Probe(format!("{what}: {e}\n{err}")))
}

pub(crate) fn ffprobe_json(tools: &Tools, path: &Path, cancel: &CancelToken) -> Result<Value, Error> {
    let mut cmd = command(&tools.ffprobe);
    // bitexact: DTS is reported as FFmpeg's fixed-point decoder gives it
    // (s32p, 24 bits), the way the engine decodes it.
    cmd.args(["-v", "error", "-flags", "bitexact", "-show_streams", "-show_format", "-show_chapters", "-of", "json"])
        .arg(path);
    let what = describe(&cmd);
    let (status, out, err) = output(cmd, cancel).map_err(|e| Error::tool(&tools.ffprobe, e))?;
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    if !status.success() {
        return Err(Error::Probe(format!("{what}: {}", err.trim())));
    }
    serde_json::from_slice(&out).map_err(|e| Error::Probe(format!("{what}: {e}")))
}

/// Whether an ffprobe stream is a Matroska track. FFmpeg also lists each
/// attachment as a stream, and an image attachment (the cover art of many
/// rips) as a video stream with the `attached_pic` disposition; mkvmerge
/// lists neither as a track.
pub(crate) fn is_track(stream: &Value) -> bool {
    stream["codec_type"].as_str() != Some("attachment") && stream["disposition"]["attached_pic"].as_i64() != Some(1)
}

fn s(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string)
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

fn parse(path: &Path, file_size: u64, mkv: &Value, ff: &Value) -> Result<MediaInfo, Error> {
    let container = &mkv["container"];
    if let Some(errors) = mkv["errors"].as_array().filter(|e| !e.is_empty()) {
        let text: Vec<&str> = errors.iter().filter_map(Value::as_str).map(str::trim).collect();
        return Err(Error::Probe(text.join(" ")));
    }
    if container["recognized"] != Value::Bool(true) {
        return Err(Error::NotMatroska(path.to_path_buf()));
    }
    if container["type"].as_str() != Some("Matroska") {
        return Err(Error::NotMatroska(path.to_path_buf()));
    }
    let streams: Vec<&Value> =
        ff["streams"].as_array().map(|a| a.iter().filter(|s| is_track(s)).collect()).unwrap_or_default();
    let mkv_tracks = mkv["tracks"].as_array().cloned().unwrap_or_default();
    if streams.len() != mkv_tracks.len() {
        return Err(Error::Probe(format!(
            "mkvmerge lists {} tracks, FFmpeg {} streams in {}",
            mkv_tracks.len(),
            streams.len(),
            path.display()
        )));
    }
    let mut tracks = Vec::new();
    for (t, st) in mkv_tracks.iter().zip(streams) {
        let p = &t["properties"];
        let kind = match t["type"].as_str() {
            Some("video") => TrackKind::Video,
            Some("audio") => TrackKind::Audio,
            Some("subtitles") => TrackKind::Subtitles,
            _ => TrackKind::Other,
        };
        let ff_kind = match st["codec_type"].as_str() {
            Some("video") => TrackKind::Video,
            Some("audio") => TrackKind::Audio,
            Some("subtitle") => TrackKind::Subtitles,
            _ => TrackKind::Other,
        };
        if kind != ff_kind {
            return Err(Error::Probe(format!(
                "track {} is {kind:?} for mkvmerge but {ff_kind:?} for FFmpeg in {}",
                t["id"],
                path.display()
            )));
        }
        let audio = (kind == TrackKind::Audio).then(|| {
            let codec_name = s(&st["codec_name"]).unwrap_or_default();
            let profile = s(&st["profile"]).filter(|p| p != "unknown").unwrap_or_default();
            let channels = st["channels"].as_u64().unwrap_or(0) as u32;
            let sample_fmt = s(&st["sample_fmt"]).unwrap_or_default();
            let fmt_bits = match sample_fmt.as_str() {
                "s16" | "s16p" => Some(16),
                "s32" | "s32p" => Some(32),
                _ => None,
            };
            let bits = num(&st["bits_per_raw_sample"]).map(|b| b as u8).filter(|&b| b > 0).or(fmt_bits);
            // mkvmerge's statistics tag: "BPS", or "BPS-eng" from older muxers.
            let bps = st["tags"].as_object().and_then(|tags| {
                tags.iter().find(|(k, _)| k.as_str() == "BPS" || k.starts_with("BPS-")).and_then(|(_, v)| num(v))
            });
            let bit_rate = bps.or_else(|| num(&st["bit_rate"])).filter(|&b| b > 0.0).map(|b| b as u32);
            AudioInfo {
                source: SourceKind::of(&codec_name, &profile),
                bit_rate,
                layout: ChannelLayout::parse(st["channel_layout"].as_str().unwrap_or(""), channels),
                sample_rate: num(&st["sample_rate"]).unwrap_or(0.0) as u32,
                bit_depth: bits,
                codec_name,
                profile,
                channels,
                sample_fmt,
            }
        });
        tracks.push(Track {
            id: t["id"].as_u64().unwrap_or(0) as u32,
            ffmpeg_index: st["index"].as_u64().unwrap_or(0) as usize,
            kind,
            codec: s(&t["codec"]).unwrap_or_default(),
            language: s(&p["language"]).unwrap_or_else(|| "und".into()),
            language_ietf: s(&p["language_ietf"]),
            name: s(&p["track_name"]),
            default: p["default_track"].as_bool().unwrap_or(true),
            forced: p["forced_track"].as_bool().unwrap_or(false),
            enabled: p["enabled_track"].as_bool().unwrap_or(true),
            flags: TrackFlags {
                original: p["flag_original"].as_bool().unwrap_or(false),
                commentary: p["flag_commentary"].as_bool().unwrap_or(false),
                hearing_impaired: p["flag_hearing_impaired"].as_bool().unwrap_or(false),
                visual_impaired: p["flag_visual_impaired"].as_bool().unwrap_or(false),
                text_descriptions: p["flag_text_descriptions"].as_bool().unwrap_or(false),
            },
            start_ns: p["minimum_timestamp"].as_i64().unwrap_or(0),
            frame_ns: p["default_duration"].as_u64(),
            audio,
        });
    }
    let duration =
        container["properties"]["duration"].as_f64().map(|ns| ns / 1e9).or_else(|| num(&ff["format"]["duration"]));
    Ok(MediaInfo {
        path: path.to_path_buf(),
        file_size,
        duration,
        title: s(&container["properties"]["title"]),
        tracks,
        attachments: mkv["attachments"].as_array().map_or(0, Vec::len),
        chapters: ff["chapters"].as_array().map_or(0, Vec::len),
    })
}
