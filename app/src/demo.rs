//! The sample files of the approved mockup, for `--startup-check --screen`:
//! CI draws the app with the same files as the mockup's screens, so the two
//! can be put side by side (gate of step B2 in `docs/APP-PLAN.md`). Only the
//! track lists are made up here; what the app does with them (columns,
//! buttons, tooltips, defaults) is the real code's.

use std::path::PathBuf;

use app_core::{AudioInfo, ChannelLayout, MediaInfo, SourceKind, Target, Track, TrackFlags, TrackKind};

use crate::editor::{Probe, Setup};
use crate::files::{Entry, FileList};

/// The mockup's screens that show files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// 3 · Single file: tracks set up.
    Single,
    /// 4 · Batch: files being set up.
    Setup,
}

impl Screen {
    pub fn parse(name: &str) -> Option<Screen> {
        match name {
            "single" => Some(Screen::Single),
            "setup" => Some(Screen::Setup),
            _ => None,
        }
    }
}

/// Name, duration, size in GB and audio of each file, as in the mockup.
const LIBRARY: &[(&str, f64, f64, &str, &str)] = &[
    ("Sicario (2015)", 7273.0, 58.4, "7.1", "eng"),
    ("Arrival (2016)", 6972.0, 49.2, "7.1", "eng"),
    ("Prisoners (2013)", 9187.0, 41.7, "7.1", "eng"),
    ("Blade Runner 2049 (2017)", 9831.0, 61.0, "7.1", "eng"),
    ("Enemy (2013)", 5444.0, 27.9, "7.1", "eng"),
    ("Incendies (2010)", 7829.0, 33.5, "7.1", "fre"),
    ("No Country for Old Men (2007)", 7321.0, 38.8, "7.1", "eng"),
    ("Zodiac (2007)", 9448.0, 44.1, "7.1", "eng"),
    ("Heat (1995)", 10234.0, 52.3, "5.1(side)", "eng"),
    ("Ronin (1998)", 7300.0, 35.6, "7.1", "jpn"),
    ("Collateral (2004)", 7222.0, 36.2, "7.1", "eng"),
    ("Drive (2011)", 6012.0, 30.4, "7.1", "eng"),
];

/// Fills the list as the mockup's screen shows it.
pub fn fill(list: &mut FileList, screen: Screen) {
    let files = match screen {
        Screen::Single => 1,
        Screen::Setup => LIBRARY.len(),
    };
    for (i, &(name, duration, gb, layout, lang)) in LIBRARY.iter().take(files).enumerate() {
        let path = PathBuf::from(format!(r"D:\Movies\{name}\{name}.mkv"));
        let mut setup = Setup::new(media(&path, duration, gb, layout, lang));
        match screen {
            Screen::Single => {
                setup.add(1, Target::Flac);
                setup.add(1, Target::TrueHd);
            }
            Screen::Setup if i < 6 => {
                setup.add(1, Target::Flac);
            }
            Screen::Setup => {}
        }
        let mut entry = Entry::new(path, (gb * f64::from(1u32 << 30)) as u64);
        entry.probe = Probe::Ready(Box::new(setup));
        entry.selected = i == 0;
        list.push(entry);
    }
}

fn media(path: &std::path::Path, duration: f64, gb: f64, layout: &str, lang: &str) -> MediaInfo {
    let channels = |l: &str| match l {
        "7.1" => 8,
        "6.1" => 7,
        "5.1(side)" => 6,
        _ => 2,
    };
    let audio = |id: u32, source: SourceKind, layout: &str, lang: &str, bits: Option<u8>| Track {
        id,
        ffmpeg_index: id as usize,
        kind: TrackKind::Audio,
        codec: String::new(),
        language: lang.into(),
        language_ietf: None,
        name: None,
        default: id == 1,
        forced: false,
        enabled: true,
        flags: TrackFlags::default(),
        start_ns: 0,
        frame_ns: None,
        audio: Some(AudioInfo {
            source,
            codec_name: if source == SourceKind::Ac3 { "ac3" } else { "dts" }.into(),
            profile: String::new(),
            channels: channels(layout),
            layout: ChannelLayout::parse(layout, channels(layout)),
            sample_rate: 48000,
            bit_depth: bits,
            sample_fmt: if bits.is_some() { "s32p" } else { "fltp" }.into(),
        }),
    };
    let plain = |id: u32, kind: TrackKind| Track { kind, audio: None, ..audio(id, SourceKind::Other, "", "und", None) };
    let mut commentary = audio(3, SourceKind::Ac3, "stereo", "eng", None);
    commentary.name = Some("Commentary".into());
    // Track names as the mockup shows them.
    let mut ma = audio(1, SourceKind::DtsHdMa, layout, lang, Some(24));
    ma.name = Some(format!("DTS-HD MA {}", if layout == "7.1" { "7.1" } else { "5.1" }));
    let mut hra = audio(2, SourceKind::DtsHdHra, "6.1", "ger", Some(24));
    hra.name = Some("DTS-HD HRA 6.1".into());
    let mut tracks = vec![plain(0, TrackKind::Video), ma, hra, commentary];
    tracks.extend((4..13).map(|id| plain(id, TrackKind::Subtitles)));
    MediaInfo {
        path: path.to_path_buf(),
        file_size: (gb * f64::from(1u32 << 30)) as u64,
        duration: Some(duration),
        title: None,
        tracks,
        attachments: 1,
        chapters: 24,
    }
}
