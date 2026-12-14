//! The sample files of the approved mockup, for `--startup-check --screen`:
//! CI draws the app with the same files as the mockup's screens, so the two
//! can be put side by side (gate of step B2 in `docs/APP-PLAN.md`). Only the
//! track lists are made up here; what the app does with them (columns,
//! buttons, tooltips, defaults) is the real code's.

use std::path::PathBuf;

use app_core::{AudioInfo, ChannelLayout, MediaInfo, SourceKind, Target, Track, TrackFlags, TrackKind};

use std::time::Duration;

use app_core::Error;

use crate::editor::{Probe, Setup};
use crate::files::{Entry, FileList};
use crate::queue::{Live, Problem, Run};

/// The mockup's screens that show files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// 3 · Single file: tracks set up.
    Single,
    /// 4 · Batch: files being set up.
    Setup,
    /// 5 · Batch running.
    Running,
    /// 6 · Batch finished, two files failed.
    Done,
    /// App 0.2 mockup "Add or Replace", as drawn: Sicario selected, nothing
    /// added; both tracks of Planes 2 replaced by E-AC-3.
    AddOrReplace,
    /// The same files with Planes 2 selected.
    Replaced,
    /// App 0.3: the same files, the commentaries of Sicario and Blade
    /// Runner 2049 removed, Sicario selected.
    Removed,
}

impl Screen {
    pub fn parse(name: &str) -> Option<Screen> {
        match name {
            "single" => Some(Screen::Single),
            "setup" => Some(Screen::Setup),
            "running" => Some(Screen::Running),
            "done" => Some(Screen::Done),
            "add-or-replace" => Some(Screen::AddOrReplace),
            "replaced" => Some(Screen::Replaced),
            "removed" => Some(Screen::Removed),
            _ => None,
        }
    }
}

/// Where the queue is on screens 5 and 6.
pub enum QueueDemo {
    Idle,
    /// Running: the whole queue's progress and time left.
    Running {
        fraction: f64,
        remaining: Duration,
    },
    /// Finished at this time.
    Finished(&'static str),
}

/// The log of the mockup's Show log window (frame 9).
pub const PRISONERS_LOG: &str = "DTS2TrueHD engine 0.1.0
ffmpeg n9.1, ffprobe n9.1, mkvmerge v102.0
Source: D:\\Movies\\Prisoners (2013)\\Prisoners (2013).mkv
Destination: D:\\Movies\\Prisoners (2013)\\Prisoners (2013) (DTS2TrueHD).mkv
New track: FLAC 7.1 from track 1
== Encoding FLAC 7.1…
ffmpeg -nostdin -hide_banner -v error -xerror -flags bitexact -i \"D:\\Movies\\Prisoners (2013)\\Prisoners (2013).mkv\" -map 0:1 -c:a flac -compression_level 8 -f flac \"D:\\Movies\\Prisoners (2013)\\Prisoners (2013) (DTS2TrueHD).mkv.parts\\track1.flac\" -map 0:1 -c:a pcm_s32le -f s32le pipe:1
ffmpeg: Decoding error: Invalid data found when processing input

FAILED: Encoding stopped at 1:12:44. The DTS-HD track is damaged at this point. Nothing was saved.
";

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

/// Where each file is on screens 5 (running) and 6 (done), as in the mockup.
const RUNNING: [&str; 12] = [
    "done", "done", "running", "queued", "queued", "queued", "queued", "queued", "skipped", "skipped", "queued",
    "queued",
];
const DONE: [&str; 12] =
    ["done", "mismatch", "failed", "done", "done", "done", "done", "done", "skipped", "skipped", "done", "done"];

/// Fills the list as the mockup's screen shows it.
pub fn fill(list: &mut FileList, screen: Screen) -> QueueDemo {
    if matches!(screen, Screen::AddOrReplace | Screen::Replaced | Screen::Removed) {
        fill_add_or_replace(list, if screen == Screen::Replaced { 1 } else { 0 }, screen == Screen::Removed);
        return QueueDemo::Idle;
    }
    let files = match screen {
        Screen::Single => 1,
        _ => LIBRARY.len(),
    };
    let states = match screen {
        Screen::Running => Some(RUNNING),
        Screen::Done => Some(DONE),
        _ => None,
    };
    for (i, &(name, duration, gb, layout, lang)) in LIBRARY.iter().take(files).enumerate() {
        let path = PathBuf::from(format!(r"D:\Movies\{name}\{name}.mkv"));
        let mut info = media(&path, duration, gb, layout, lang);
        if states.is_some() && name == "Prisoners (2013)" {
            prisoners(&mut info);
        }
        let mut setup = Setup::new(info);
        let state = states.map(|s| s[i]);
        match (screen, state) {
            (Screen::Single, _) => {
                setup.add(1, Target::Flac);
                setup.add(1, Target::TrueHd);
            }
            (Screen::Setup, _) if i < 6 => {
                setup.add(1, Target::Flac);
            }
            (_, Some(s)) if s != "skipped" => {
                setup.add(1, Target::Flac);
            }
            _ => {}
        }
        let mut entry = Entry::new(path, (gb * f64::from(1u32 << 30)) as u64);
        let destination = setup.plan.destination.clone();
        entry.probe = Probe::Ready(Box::new(setup));
        entry.selected = i == if states.is_some() { 2 } else { 0 };
        if let Some(s) = state {
            entry.in_run = s != "skipped";
            entry.run = match s {
                "done" => Run::Completed(destination),
                "running" => Run::Encoding(Live {
                    fraction: 0.43,
                    remaining: Some(Duration::from_secs(6 * 60)),
                    stage: "Encoding FLAC 7.1…".into(),
                }),
                "queued" => Run::Queued,
                "skipped" => Run::Skipped("No changes".into()),
                "mismatch" => Run::Failed(Problem::of(
                    &Error::Check("FLAC track came out as 5.1 instead of 7.1".into()),
                    String::new(),
                )),
                _ => Run::Failed(Problem::of(
                    &Error::SourceDamaged { at: 4364.0, codec: "DTS-HD".into(), detail: String::new() },
                    PRISONERS_LOG.into(),
                )),
            };
        }
        list.push(entry);
    }
    match screen {
        Screen::Running => QueueDemo::Running { fraction: 0.24, remaining: Duration::from_secs(41 * 60) },
        Screen::Done => QueueDemo::Finished("8:42"),
        _ => QueueDemo::Idle,
    }
}

/// Prisoners on screens 5 and 6: DTS-HD MA 7.1 and a French AC-3 5.1, no
/// attachments ("Video, subtitles and chapters are copied over unchanged.").
fn prisoners(info: &mut MediaInfo) {
    info.attachments = 0;
    info.tracks.retain(|t| t.id != 2);
    if let Some(t) = info.tracks.iter_mut().find(|t| t.id == 3) {
        t.language = "fre".into();
        t.name = Some("AC-3 5.1".into());
        if let Some(a) = t.audio.as_mut() {
            a.channels = 6;
            a.layout = ChannelLayout::parse("5.1(side)", 6);
        }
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
            bit_rate: None,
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

/// One audio track of the "Add or Replace" mockup's files.
struct Audio {
    source: SourceKind,
    layout: &'static str,
    rate: u32,
    /// Bits for lossless tracks, kbit/s for lossy ones.
    bits: Option<u8>,
    kbps: Option<u32>,
    lang: &'static str,
    name: &'static str,
}

const fn a(
    source: SourceKind,
    layout: &'static str,
    rate: u32,
    bits: Option<u8>,
    kbps: Option<u32>,
    lang: &'static str,
    name: &'static str,
) -> Audio {
    Audio { source, layout, rate, bits, kbps, lang, name }
}

use SourceKind::{Ac3, Dts, Dts9624, DtsEs, DtsExpress, DtsHdHra, DtsHdMa, DtsX, Pcm, TrueHdAtmos};

/// The files of the mockup: name, duration, size in GB, attachments, tracks.
const ADD_OR_REPLACE: &[(&str, f64, f64, usize, &[Audio])] = &[
    (
        "Sicario (2015)",
        7273.0,
        58.4,
        1,
        &[
            a(DtsHdMa, "7.1", 48_000, Some(24), None, "eng", "DTS-HD MA 7.1"),
            a(Dts, "5.1(side)", 48_000, Some(24), Some(768), "ger", "DTS 5.1"),
            a(Ac3, "stereo", 48_000, None, Some(192), "eng", "Commentary"),
        ],
    ),
    (
        "Planes 2 (2014)",
        5027.0,
        14.9,
        0,
        &[
            a(Dts, "5.1(side)", 48_000, Some(24), Some(1509), "ger", "DTS 5.1"),
            a(Dts, "5.1(side)", 48_000, Some(24), Some(1509), "eng", "DTS 5.1"),
        ],
    ),
    (
        "Blade Runner 2049 (2017)",
        9831.0,
        61.0,
        1,
        &[
            a(DtsX, "7.1", 48_000, Some(24), None, "eng", "DTS:X"),
            a(DtsExpress, "stereo", 48_000, Some(24), Some(192), "eng", "Commentary"),
        ],
    ),
    ("Heat (1995)", 10234.0, 52.3, 0, &[a(DtsHdMa, "5.1(side)", 48_000, Some(24), None, "eng", "DTS-HD MA 5.1")]),
    (
        "Ronin (1998)",
        7300.0,
        35.6,
        0,
        &[
            a(DtsHdHra, "7.1", 48_000, Some(24), Some(2046), "eng", "DTS-HD HRA 7.1"),
            a(DtsHdHra, "5.1(side)", 48_000, Some(24), Some(1509), "spa", "DTS-HD HRA 5.1"),
        ],
    ),
    (
        "Gladiator (2000)",
        9292.0,
        6.8,
        0,
        &[
            a(DtsEs, "6.1", 48_000, Some(24), Some(1509), "eng", "DTS-ES 6.1"),
            a(Ac3, "5.1(side)", 48_000, None, Some(448), "eng", "AC-3 5.1"),
        ],
    ),
    (
        "Casino Royale (2006)",
        8666.0,
        44.7,
        1,
        &[
            a(Pcm, "5.1(side)", 48_000, Some(24), None, "eng", "PCM 5.1"),
            a(Ac3, "stereo", 48_000, None, Some(192), "eng", "Commentary"),
        ],
    ),
    (
        "Live in Concert (2005)",
        6723.0,
        21.3,
        0,
        &[
            a(Dts9624, "5.1(side)", 96_000, Some(24), Some(1509), "eng", "DTS 96/24 5.1"),
            a(Pcm, "stereo", 96_000, Some(24), None, "eng", "PCM 2.0"),
        ],
    ),
    ("Arrival (2016)", 6972.0, 49.2, 1, &[a(TrueHdAtmos, "7.1", 48_000, Some(24), None, "eng", "TrueHD Atmos 7.1")]),
];

fn fill_add_or_replace(list: &mut FileList, selected: usize, remove_commentary: bool) {
    for (i, &(name, duration, gb, attachments, audio)) in ADD_OR_REPLACE.iter().enumerate() {
        let path = PathBuf::from(format!(r"D:\Movies\{name}\{name}.mkv"));
        let plain = |id: u32, kind: TrackKind| Track {
            id,
            ffmpeg_index: id as usize,
            kind,
            codec: String::new(),
            language: "eng".into(),
            language_ietf: None,
            name: None,
            default: false,
            forced: false,
            enabled: true,
            flags: TrackFlags::default(),
            start_ns: 0,
            frame_ns: None,
            audio: None,
        };
        let mut tracks = vec![plain(0, TrackKind::Video)];
        for (n, t) in audio.iter().enumerate() {
            let id = n as u32 + 1;
            let channels = match t.layout {
                "7.1" => 8,
                "6.1" => 7,
                "5.1(side)" => 6,
                _ => 2,
            };
            tracks.push(Track {
                language: t.lang.into(),
                name: Some(t.name.into()),
                default: n == 0,
                audio: Some(AudioInfo {
                    source: t.source,
                    codec_name: match t.source {
                        Ac3 => "ac3",
                        TrueHdAtmos => "truehd",
                        Pcm => "pcm_s24le",
                        _ => "dts",
                    }
                    .into(),
                    profile: String::new(),
                    channels,
                    layout: ChannelLayout::parse(t.layout, channels),
                    sample_rate: t.rate,
                    bit_depth: t.bits,
                    sample_fmt: if t.bits.is_some() { "s32p" } else { "fltp" }.into(),
                    bit_rate: t.kbps.map(|k| k * 1000),
                }),
                ..plain(id, TrackKind::Audio)
            });
        }
        let first_sub = tracks.len() as u32;
        tracks.extend((first_sub..first_sub + 3).map(|id| plain(id, TrackKind::Subtitles)));
        let info = MediaInfo {
            path: path.clone(),
            file_size: (gb * f64::from(1u32 << 30)) as u64,
            duration: Some(duration),
            title: None,
            tracks,
            attachments,
            chapters: 24,
        };
        let mut setup = Setup::new(info);
        // As drawn: both DTS tracks of Planes 2 replaced by E-AC-3.
        if name.starts_with("Planes 2") {
            setup.toggle_replace(1);
            setup.toggle_replace(2);
        }
        if remove_commentary {
            let commentary = setup.info.audio_tracks().find(|t| t.name.as_deref() == Some("Commentary")).map(|t| t.id);
            if let Some(id) = commentary {
                setup.toggle_remove(id);
            }
        }
        let mut entry = Entry::new(path, (gb * f64::from(1u32 << 30)) as u64);
        entry.probe = Probe::Ready(Box::new(setup));
        entry.selected = i == selected;
        list.push(entry);
    }
}
