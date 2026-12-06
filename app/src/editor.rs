//! One file's setup, as the Audio tracks pane shows it (step B2 of
//! `docs/APP-PLAN.md`): what each column of the file list and the track table
//! says, and what Add FLAC, Add TrueHD, Remove, Default, Track name and
//! Destination do to the file's [`Plan`]. No Slint here, so all of it is
//! tested without a window; `main.rs` copies the results into the UI.
//!
//! Wording follows the approved mockup and its second text pass
//! (`/mnt/project-files/mockup/text-pass.md`).

use std::path::PathBuf;

use app_core::{offer, AudioInfo, ChannelLayout, DefaultAudio, MediaInfo, Plan, SourceKind, Target, Track, TrackKind};

/// What the app knows about a file in the list.
#[derive(Debug, Clone)]
pub enum Probe {
    /// mkvmerge and ffprobe are reading it.
    Reading,
    Ready(Box<Setup>),
    /// It can't be converted: the reason in words, and the programs' own
    /// output for Show log.
    Failed {
        reason: String,
        log: String,
    },
}

/// A probed file and the job the user is setting up for it.
#[derive(Debug, Clone)]
pub struct Setup {
    pub info: MediaInfo,
    pub plan: Plan,
}

/// A row of the track table that can be the default track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowRef {
    /// A track of the source file (mkvmerge ID).
    Source(u32),
    /// A new track (index into the plan's new tracks).
    New(usize),
}

/// Add FLAC or Add TrueHD on a source row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddButton {
    pub enabled: bool,
    /// Why it's disabled, shown as its tooltip; empty when there's nothing to explain.
    pub tip: String,
}

/// One row of the track table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackView {
    pub row: RowRef,
    /// The source track the row is or comes from.
    pub source: u32,
    /// "1" for the first audio track; empty on new tracks.
    pub number: String,
    pub codec: String,
    pub format: String,
    pub language: String,
    pub name: String,
    pub is_default: bool,
    pub add_flac: AddButton,
    pub add_truehd: AddButton,
}

/// The columns of a file's row in the file list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FileColumns {
    pub duration: String,
    pub audio: String,
    pub new_tracks: String,
    pub status: String,
    pub detail: String,
    pub status_kind: StatusKind,
    /// The Progress column's bar (0 to 1), while the file is converted.
    pub progress: Option<f64>,
}

/// How a status is drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StatusKind {
    #[default]
    Normal,
    /// No changes, Skipped, Queued: secondary text colour.
    Quiet,
    /// Failed: red and semibold.
    Problem,
}

impl Setup {
    pub fn new(info: MediaInfo) -> Setup {
        let plan = Plan::new(&info);
        Setup { info, plan }
    }

    /// Adds a new track; returns false if the source track doesn't offer it
    /// or already has it.
    pub fn add(&mut self, source: u32, target: Target) -> bool {
        let Ok(i) = self.plan.add(&self.info, source, target) else { return false };
        if let Some(track) = self.info.track(source) {
            self.plan.new_tracks[i].name = new_track_name(track, target);
        }
        true
    }

    /// Removes new track `index`. If it was the default, the default goes
    /// back to what the source file has.
    pub fn remove(&mut self, index: usize) {
        if index >= self.plan.new_tracks.len() {
            return;
        }
        self.plan.new_tracks.remove(index);
        self.plan.default_audio = match self.plan.default_audio {
            DefaultAudio::New(i) if i == index => DefaultAudio::Unchanged,
            DefaultAudio::New(i) if i > index => DefaultAudio::New(i - 1),
            d => d,
        };
    }

    pub fn rename(&mut self, index: usize, name: &str) {
        if let Some(n) = self.plan.new_tracks.get_mut(index) {
            n.name = name.to_string();
        }
    }

    /// The Destination box's text, as typed (spaces at the ends are only
    /// dropped by the checks before Start, so typing isn't disturbed).
    pub fn set_destination(&mut self, path: &str) {
        self.plan.destination = PathBuf::from(path);
    }

    /// The Default radio button picked on `row`.
    pub fn set_default(&mut self, row: RowRef) {
        if self.shown_default() == Some(row) {
            return;
        }
        self.plan.default_audio = match row {
            RowRef::Source(id) => DefaultAudio::Source(id),
            RowRef::New(i) => DefaultAudio::New(i),
        };
    }

    /// The row whose Default button is on. While the user hasn't picked one,
    /// the first audio track the source marks as default (players pick that
    /// one); none if no audio track is marked.
    pub fn shown_default(&self) -> Option<RowRef> {
        match self.plan.default_audio {
            DefaultAudio::Unchanged => self.info.audio_tracks().find(|t| t.default).map(|t| RowRef::Source(t.id)),
            DefaultAudio::Source(id) => Some(RowRef::Source(id)),
            DefaultAudio::New(i) => Some(RowRef::New(i)),
        }
    }

    /// The track table: each audio track of the source, each followed by its
    /// new tracks, in the order the new file will have them.
    pub fn rows(&self) -> Vec<TrackView> {
        let default = self.shown_default();
        let mut rows = Vec::new();
        for (n, track) in self.info.audio_tracks().enumerate() {
            let Some(a) = track.audio.as_ref() else { continue };
            let offer = offer(track);
            let button = |target: Target| -> AddButton {
                let taken = self.plan.new_tracks.iter().any(|t| t.source == track.id && t.target == target);
                match offer.as_ref().map(|o| o.get(target)) {
                    Some(Ok(_)) => AddButton { enabled: !taken, tip: String::new() },
                    Some(Err(reason)) => AddButton { enabled: false, tip: reason.to_string() },
                    None => AddButton::default(),
                }
            };
            rows.push(TrackView {
                row: RowRef::Source(track.id),
                source: track.id,
                number: (n + 1).to_string(),
                codec: codec_label(a),
                format: format_label(a),
                language: language_label(track),
                name: track.name.clone().unwrap_or_default(),
                is_default: default == Some(RowRef::Source(track.id)),
                add_flac: button(Target::Flac),
                add_truehd: button(Target::TrueHd),
            });
            for (i, new) in self.plan.new_tracks.iter().enumerate().filter(|(_, t)| t.source == track.id) {
                rows.push(TrackView {
                    row: RowRef::New(i),
                    source: track.id,
                    number: String::new(),
                    codec: format!("{} {}", new.target.name(), layout_label(&a.layout)),
                    format: format_label(a),
                    language: language_label(track),
                    name: new.name.clone(),
                    is_default: default == Some(RowRef::New(i)),
                    add_flac: AddButton::default(),
                    add_truehd: AddButton::default(),
                });
            }
        }
        rows
    }

    /// The line under the track table: what else the new file gets unchanged.
    pub fn copied_line(&self) -> String {
        copied_line(&self.info)
    }

    /// "FLAC 7.1, TrueHD 7.1" for the file list's New tracks column.
    pub fn new_tracks_label(&self) -> String {
        self.plan
            .new_tracks
            .iter()
            .filter_map(|n| {
                let a = self.info.track(n.source)?.audio.as_ref()?;
                Some(format!("{} {}", n.target.name(), layout_label(&a.layout)))
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// What the file list shows for a file.
pub fn file_columns(probe: &Probe) -> FileColumns {
    match probe {
        Probe::Reading => FileColumns::default(),
        Probe::Failed { reason, .. } => FileColumns {
            status: "Failed".into(),
            detail: reason.clone(),
            status_kind: StatusKind::Problem,
            ..FileColumns::default()
        },
        Probe::Ready(s) => {
            let ready = !s.plan.new_tracks.is_empty();
            FileColumns {
                duration: s.info.duration.map(app_core::clock).unwrap_or_default(),
                audio: audio_summary(&s.info),
                new_tracks: s.new_tracks_label(),
                status: if ready { "Ready" } else { "No changes" }.into(),
                detail: String::new(),
                status_kind: if ready { StatusKind::Normal } else { StatusKind::Quiet },
                progress: None,
            }
        }
    }
}

/// "DTS-HD MA 7.1, English": the audio track players pick first (the first
/// one marked default, else the first one).
pub fn audio_summary(info: &MediaInfo) -> String {
    let track = info.audio_tracks().find(|t| t.default).or_else(|| info.audio_tracks().next());
    match track.and_then(|t| Some((t, t.audio.as_ref()?))) {
        Some((t, a)) => format!("{}, {}", codec_label(a), language_label(t)),
        None => String::new(),
    }
}

/// "Video, subtitles, chapters and attachments are copied over unchanged."
/// naming only what the file has.
pub fn copied_line(info: &MediaInfo) -> String {
    let has = |kind| info.tracks.iter().any(|t| t.kind == kind);
    let mut parts = Vec::new();
    if has(TrackKind::Video) {
        parts.push("video");
    }
    if has(TrackKind::Subtitles) {
        parts.push("subtitles");
    }
    if info.chapters > 0 {
        parts.push("chapters");
    }
    if info.attachments > 0 {
        parts.push("attachments");
    }
    let Some((last, rest)) = parts.split_last() else { return String::new() };
    let list = if rest.is_empty() { (*last).to_string() } else { format!("{} and {last}", rest.join(", ")) };
    let verb = if parts == ["video"] { "is" } else { "are" };
    let mut line = format!("{list} {verb} copied over unchanged.");
    line[..1].make_ascii_uppercase();
    line
}

/// The name a new track gets: "TrueHD 7.1", "FLAC 2.0".
pub fn new_track_name(track: &Track, target: Target) -> String {
    match track.audio.as_ref() {
        Some(a) => format!("{} {}", target.name(), layout_label(&a.layout)),
        None => target.name().to_string(),
    }
}

/// The codec as the mockup writes it: "DTS-HD MA 7.1", "AC-3 2.0".
pub fn codec_label(a: &AudioInfo) -> String {
    let codec = match a.source {
        SourceKind::DtsHdMa => "DTS-HD MA".to_string(),
        SourceKind::DtsX => "DTS:X".to_string(),
        SourceKind::DtsHdHra => "DTS-HD HRA".to_string(),
        SourceKind::Dts => "DTS".to_string(),
        SourceKind::DtsEs => "DTS-ES".to_string(),
        SourceKind::Dts9624 => "DTS 96/24".to_string(),
        SourceKind::DtsExpress => "DTS Express".to_string(),
        SourceKind::TrueHd => "TrueHD".to_string(),
        SourceKind::TrueHdAtmos => "TrueHD Atmos".to_string(),
        SourceKind::Eac3 { atmos: false } => "E-AC-3".to_string(),
        SourceKind::Eac3 { atmos: true } => "E-AC-3 Atmos".to_string(),
        SourceKind::Ac3 => "AC-3".to_string(),
        SourceKind::Flac => "FLAC".to_string(),
        SourceKind::Pcm => "PCM".to_string(),
        SourceKind::Other => a.codec_name.to_uppercase(),
    };
    format!("{codec} {}", layout_label(&a.layout))
}

/// "7.1", "5.1", "2.0", "1.0"; FFmpeg's name for layouts TrueHD can't carry
/// ("7.1 (wide)").
pub fn layout_label(layout: &ChannelLayout) -> String {
    match layout.short_name().as_str() {
        "mono" => "1.0".into(),
        "stereo" => "2.0".into(),
        "" => format!("{} ch", layout.channels.len()),
        other => other.to_string(),
    }
}

/// "48 kHz, 24-bit"; only the rate when the codec has no fixed bit depth.
pub fn format_label(a: &AudioInfo) -> String {
    let rate = if a.sample_rate.is_multiple_of(1000) {
        format!("{} kHz", a.sample_rate / 1000)
    } else {
        format!("{:.1} kHz", f64::from(a.sample_rate) / 1000.0)
    };
    let lossy_dolby = matches!(a.source, SourceKind::Ac3 | SourceKind::Eac3 { .. });
    match a.bit_depth {
        Some(bits) if !lossy_dolby => format!("{rate}, {bits}-bit"),
        _ => rate,
    }
}

/// The track's language in English ("English", "German"). A regional IETF
/// tag is shown after it as MKVToolNix does ("Spanish (es-419)").
pub fn language_label(track: &Track) -> String {
    if let Some(tag) = track.language_ietf.as_deref().filter(|t| !t.is_empty()) {
        let primary = tag.split('-').next().unwrap_or(tag);
        if let Some(name) = language_name(primary) {
            return if primary.len() == tag.len() { name } else { format!("{name} ({tag})") };
        }
    }
    language_name(&track.language).unwrap_or_else(|| track.language.clone())
}

/// English name of an ISO 639-1, 639-2 (bibliographic or terminology) or
/// 639-3 code. Matroska's legacy language element uses ISO 639-2/B ("ger",
/// "fre"), which isolang doesn't know, so those are mapped first.
fn language_name(code: &str) -> Option<String> {
    const BIBLIOGRAPHIC: &[(&str, &str)] = &[
        ("alb", "sqi"),
        ("arm", "hye"),
        ("baq", "eus"),
        ("bur", "mya"),
        ("chi", "zho"),
        ("cze", "ces"),
        ("dut", "nld"),
        ("fre", "fra"),
        ("geo", "kat"),
        ("ger", "deu"),
        ("gre", "ell"),
        ("ice", "isl"),
        ("mac", "mkd"),
        ("mao", "mri"),
        ("may", "msa"),
        ("per", "fas"),
        ("rum", "ron"),
        ("slo", "slk"),
        ("tib", "bod"),
        ("wel", "cym"),
    ];
    let code = code.to_ascii_lowercase();
    if code == "und" || code.is_empty() {
        return Some("Undetermined".into());
    }
    let code = BIBLIOGRAPHIC.iter().find(|(b, _)| *b == code).map_or(code.as_str(), |(_, t)| t);
    let lang = match code.len() {
        2 => isolang::Language::from_639_1(code),
        3 => isolang::Language::from_639_3(code),
        _ => None,
    }?;
    // isolang has "Modern Greek (1453-)", "Spanish; Castilian" style names:
    // keep the common part.
    let name = lang.to_name();
    let name = name.split(" (").next().unwrap_or(name);
    let name = name.split(';').next().unwrap_or(name);
    Some(match name {
        "Modern Greek" => "Greek".to_string(),
        n => n.to_string(),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use app_core::{TrackFlags, TrackKind};
    use std::path::Path;

    pub fn audio(id: u32, source: SourceKind, layout: &str, channels: u32, bits: Option<u8>) -> Track {
        Track {
            id,
            ffmpeg_index: id as usize,
            kind: TrackKind::Audio,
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
            audio: Some(AudioInfo {
                source,
                codec_name: match source {
                    SourceKind::Ac3 => "ac3",
                    SourceKind::Eac3 { .. } => "eac3",
                    _ => "dts",
                }
                .into(),
                profile: String::new(),
                channels,
                layout: ChannelLayout::parse(layout, channels),
                sample_rate: 48000,
                bit_depth: bits,
                sample_fmt: if bits.is_some() { "s32p" } else { "fltp" }.into(),
                bit_rate: None,
            }),
        }
    }

    pub fn other(id: u32, kind: TrackKind) -> Track {
        Track { kind, audio: None, ..audio(id, SourceKind::Other, "", 0, None) }
    }

    /// The single file of the mockup: DTS-HD MA 7.1 (default), DTS-HD HRA
    /// 6.1 German, AC-3 2.0 commentary.
    pub fn sicario() -> MediaInfo {
        let mut ma = audio(1, SourceKind::DtsHdMa, "7.1", 8, Some(24));
        ma.default = true;
        let mut hra = audio(2, SourceKind::DtsHdHra, "6.1", 7, Some(24));
        hra.language = "ger".into();
        let mut ac3 = audio(3, SourceKind::Ac3, "stereo", 2, None);
        ac3.name = Some("Commentary".into());
        MediaInfo {
            path: Path::new("D:/Movies/Sicario (2015)/Sicario (2015).mkv").to_path_buf(),
            file_size: 58 << 30,
            duration: Some(7273.0),
            title: None,
            tracks: vec![other(0, TrackKind::Video), ma, hra, ac3, other(4, TrackKind::Subtitles)],
            attachments: 1,
            chapters: 12,
        }
    }

    #[test]
    fn rows_follow_the_mockup() {
        let mut s = Setup::new(sicario());
        assert!(s.add(1, Target::Flac));
        assert!(s.add(1, Target::TrueHd));
        let rows = s.rows();
        let codecs: Vec<&str> = rows.iter().map(|r| r.codec.as_str()).collect();
        assert_eq!(codecs, ["DTS-HD MA 7.1", "FLAC 7.1", "TrueHD 7.1", "DTS-HD HRA 6.1", "AC-3 2.0"]);
        let numbers: Vec<&str> = rows.iter().map(|r| r.number.as_str()).collect();
        assert_eq!(numbers, ["1", "", "", "2", "3"]);
        assert_eq!(rows[0].format, "48 kHz, 24-bit");
        assert_eq!(rows[4].format, "48 kHz");
        assert_eq!(rows[3].language, "German");
        assert_eq!(rows[1].name, "FLAC 7.1");
        assert_eq!(rows[4].name, "Commentary");
        // Both copies taken: the buttons of track 1 are off, without a tooltip.
        assert_eq!(rows[0].add_flac, AddButton { enabled: false, tip: String::new() });
        // 6.1 is offered as TrueHD since Arc test 3.
        assert!(rows[3].add_truehd.enabled);
        // AC-3: both off, with the reason (Chris, 2026-12-01).
        assert!(!rows[4].add_flac.enabled && !rows[4].add_truehd.enabled);
        assert!(rows[4].add_truehd.tip.contains("plays on the soundbar"), "{}", rows[4].add_truehd.tip);
        assert_eq!(s.new_tracks_label(), "FLAC 7.1, TrueHD 7.1");
        assert_eq!(s.copied_line(), "Video, subtitles, chapters and attachments are copied over unchanged.");
    }

    #[test]
    fn default_follows_the_radio_and_survives_removal() {
        let mut s = Setup::new(sicario());
        assert_eq!(s.shown_default(), Some(RowRef::Source(1)));
        s.add(1, Target::Flac);
        s.add(2, Target::TrueHd);
        // Clicking the track that already is the default changes nothing.
        s.set_default(RowRef::Source(1));
        assert_eq!(s.plan.default_audio, DefaultAudio::Unchanged);
        s.set_default(RowRef::New(1));
        assert_eq!(s.plan.default_audio, DefaultAudio::New(1));
        let defaults: Vec<bool> = s.rows().iter().map(|r| r.is_default).collect();
        // Rows: MA 7.1, its FLAC, HRA 6.1, its TrueHD, AC-3.
        assert_eq!(defaults, [false, false, false, true, false]);
        // Removing an earlier new track keeps the default on the same track.
        s.remove(0);
        assert_eq!(s.plan.default_audio, DefaultAudio::New(0));
        // Removing the default track goes back to the source's default.
        s.remove(0);
        assert_eq!(s.plan.default_audio, DefaultAudio::Unchanged);
        assert_eq!(s.shown_default(), Some(RowRef::Source(1)));
    }

    #[test]
    fn names_and_destination() {
        let mut s = Setup::new(sicario());
        assert_eq!(s.plan.destination, Path::new("D:/Movies/Sicario (2015)/Sicario (2015) (DTS2TrueHD).mkv"));
        s.add(1, Target::TrueHd);
        s.rename(0, "Dolby TrueHD 7.1");
        assert_eq!(s.plan.new_tracks[0].name, "Dolby TrueHD 7.1");
        s.set_destination("E:\\Out\\Sicario.mkv");
        assert_eq!(s.plan.destination, Path::new("E:\\Out\\Sicario.mkv"));
        // A second copy of the same kind isn't added.
        assert!(!s.add(1, Target::TrueHd));
        assert!(!s.add(3, Target::Flac));
    }

    #[test]
    fn file_list_columns() {
        let mut s = Setup::new(sicario());
        let c = file_columns(&Probe::Ready(Box::new(s.clone())));
        assert_eq!(
            (c.duration.as_str(), c.audio.as_str(), c.status.as_str(), c.status_kind),
            ("2:01:13", "DTS-HD MA 7.1, English", "No changes", StatusKind::Quiet)
        );
        s.add(1, Target::Flac);
        let c = file_columns(&Probe::Ready(Box::new(s)));
        assert_eq!((c.new_tracks.as_str(), c.status.as_str()), ("FLAC 7.1", "Ready"));
        let c = file_columns(&Probe::Failed { reason: "Couldn't read the file.".into(), log: String::new() });
        assert_eq!((c.status.as_str(), c.status_kind), ("Failed", StatusKind::Problem));
    }

    #[test]
    fn copied_line_names_what_the_file_has() {
        let mut info = sicario();
        info.attachments = 0;
        assert_eq!(copied_line(&info), "Video, subtitles and chapters are copied over unchanged.");
        info.chapters = 0;
        info.tracks.retain(|t| t.kind != TrackKind::Subtitles);
        assert_eq!(copied_line(&info), "Video is copied over unchanged.");
        info.tracks.retain(|t| t.kind != TrackKind::Video);
        assert_eq!(copied_line(&info), "");
    }

    #[test]
    fn languages() {
        let mut t = audio(1, SourceKind::DtsHdMa, "7.1", 8, Some(24));
        for (code, name) in [
            ("eng", "English"),
            ("ger", "German"),
            ("deu", "German"),
            ("fre", "French"),
            ("jpn", "Japanese"),
            ("gre", "Greek"),
            ("spa", "Spanish"),
            ("und", "Undetermined"),
            ("qaa", "qaa"),
        ] {
            t.language = code.into();
            assert_eq!(language_label(&t), name, "{code}");
        }
        t.language = "spa".into();
        t.language_ietf = Some("es-419".into());
        assert_eq!(language_label(&t), "Spanish (es-419)");
        t.language_ietf = Some("de".into());
        assert_eq!(language_label(&t), "German");
    }

    #[test]
    fn layouts_and_formats() {
        let t = audio(1, SourceKind::Ac3, "mono", 1, None);
        assert_eq!(codec_label(t.audio.as_ref().unwrap()), "AC-3 1.0");
        let t = audio(1, SourceKind::DtsHdMa, "7.1(wide)", 8, Some(24));
        assert_eq!(codec_label(t.audio.as_ref().unwrap()), "DTS-HD MA 7.1 (wide)");
        let mut t = audio(1, SourceKind::DtsHdMa, "stereo", 2, Some(16));
        t.audio.as_mut().unwrap().sample_rate = 44100;
        assert_eq!(format_label(t.audio.as_ref().unwrap()), "44.1 kHz, 16-bit");
    }
}
