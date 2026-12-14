//! One file's setup, as the Audio tracks pane shows it (step B2 of
//! `docs/APP-PLAN.md`): what each column of the file list and the track table
//! says, and what the format list, Add, Replace/Keep, Remove/Keep, Default,
//! Track name and Destination do to the file's [`Plan`]. No Slint here, so
//! all of it is tested without a window; `main.rs` copies the results into
//! the UI.
//!
//! Wording follows the approved mockups (app 0.1: screens 3 and 4 and the
//! text pass in `/mnt/project-files/mockup/text-pass.md`; app 0.2: "Add or
//! Replace", https://claude.ai/artifact/1Ad459qYZgXegppCuvmxHr, see
//! `docs/research/add-or-replace.md`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use app_core::{
    offer, rate_label, AudioInfo, ChannelLayout, DefaultAudio, MediaInfo, Offer, Plan, SourceKind, Target, Track,
    TrackKind,
};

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
    /// The format picked in each source track's list (mkvmerge ID to
    /// target); the recommended one while the user hasn't picked another.
    chosen: BTreeMap<u32, Target>,
}

/// A row of the track table that can be the default track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowRef {
    /// A track of the source file (mkvmerge ID).
    Source(u32),
    /// A new track (index into the plan's new tracks).
    New(usize),
}

/// Add, Replace/Keep or Remove/Keep on a source row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowButton {
    pub label: String,
    pub enabled: bool,
    pub tip: String,
}

/// An entry of a source row's format list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatItem {
    /// "TrueHD 7.1 (Recommended)", "E-AC-3 5.1".
    pub label: String,
    pub tip: String,
}

/// The tooltip of a removed track's format list, Add and Replace.
const REMOVED_TIP: &str = "This track is removed. Click Keep to copy it to the new file again.";

/// The suffix of the recommended entry, as Windows 11 Settings writes it.
pub const RECOMMENDED: &str = " (Recommended)";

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
    /// A source track left out of the new file (Replace or Remove): drawn
    /// dimmed, its Default button off.
    pub dimmed: bool,
    /// Left out with nothing in its place (Remove): its format list is off.
    pub removed: bool,
    /// Source rows: the format list, the recommended entry first; empty
    /// when the track offers nothing.
    pub formats: Vec<FormatItem>,
    /// The entry picked in the list.
    pub selected: usize,
    /// Why the track offers nothing (Dolby tracks): the tooltip of the list
    /// and its buttons.
    pub off_tip: String,
    pub add: RowButton,
    pub replace: RowButton,
    /// "Remove", or "Keep" on a removed track (app 0.3).
    pub remove: RowButton,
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
        Setup { info, plan, chosen: BTreeMap::new() }
    }

    fn offer_of(&self, source: u32) -> Option<Offer> {
        self.info.track(source).and_then(offer)
    }

    /// The format picked in the list of track `source`.
    pub fn chosen(&self, source: u32) -> Option<Target> {
        let offer = self.offer_of(source)?;
        let picked = self.chosen.get(&source).copied().filter(|t| offer.get(*t).is_ok());
        picked.or_else(|| offer.recommended().map(|f| f.target))
    }

    /// Picks entry `index` of track `source`'s format list.
    pub fn choose(&mut self, source: u32, index: usize) {
        if let Some(f) = self.offer_of(source).and_then(|o| o.formats.get(index).cloned()) {
            self.chosen.insert(source, f.target);
        }
    }

    /// Add: a copy of track `source` in the format picked in its list.
    pub fn add_chosen(&mut self, source: u32) -> bool {
        if self.is_removed(source) {
            return false;
        }
        match self.chosen(source) {
            Some(target) => self.add(source, target),
            None => false,
        }
    }

    /// Adds a new track; returns false if the source track doesn't offer it
    /// or already has it.
    pub fn add(&mut self, source: u32, target: Target) -> bool {
        self.plan.add(&self.info, source, target).is_ok()
    }

    fn has_new(&self, source: u32) -> bool {
        self.plan.new_tracks.iter().any(|n| n.source == source)
    }

    pub fn is_left_out(&self, source: u32) -> bool {
        self.plan.left_out.contains(&source)
    }

    /// Replace, or Keep on a track that is replaced. Replace adds the picked
    /// format (unless the track already has it) and leaves the track out of
    /// the new file; if it was the default track, its first new track takes
    /// that place. Keep copies the track to the new file again.
    pub fn toggle_replace(&mut self, source: u32) {
        if self.is_removed(source) {
            return;
        }
        if self.is_left_out(source) {
            self.plan.left_out.retain(|&id| id != source);
            return;
        }
        let Some(target) = self.chosen(source) else { return };
        let taken = self.plan.new_tracks.iter().any(|n| n.source == source && n.target == target);
        if !taken && !self.add(source, target) {
            return;
        }
        let was_default = self.shown_default() == Some(RowRef::Source(source));
        self.plan.left_out.push(source);
        if was_default {
            self.plan.default_audio = self.first_new(source).map_or(DefaultAudio::Unchanged, DefaultAudio::New);
        }
    }

    /// A track left out with nothing in its place (Remove).
    pub fn is_removed(&self, source: u32) -> bool {
        self.is_left_out(source) && !self.has_new(source)
    }

    /// Audio tracks the new file will have: the kept source tracks and the
    /// new ones.
    fn audio_out(&self) -> usize {
        self.info.audio_tracks().filter(|t| !self.is_left_out(t.id)).count() + self.plan.new_tracks.len()
    }

    /// Why track `source` can't be removed, if it can't: it has new tracks
    /// (Replace does that), or it's the only audio track left.
    fn remove_blocked(&self, source: u32) -> Option<&'static str> {
        if self.has_new(source) {
            Some("This track has new tracks. Use Replace to put a new track in its place.")
        } else if self.audio_out() <= 1 {
            Some("The new file needs at least one audio track.")
        } else {
            None
        }
    }

    /// Remove, or Keep on a removed track. Remove leaves the track out of
    /// the new file with nothing in its place (a commentary, say); if it was
    /// the default track, the first audio track that stays takes that place.
    /// Keep copies the track to the new file again.
    pub fn toggle_remove(&mut self, source: u32) {
        if self.is_removed(source) {
            self.plan.left_out.retain(|&id| id != source);
            return;
        }
        if self.info.track(source).and_then(|t| t.audio.as_ref()).is_none()
            || self.is_left_out(source)
            || self.remove_blocked(source).is_some()
        {
            return;
        }
        let was_default = self.shown_default() == Some(RowRef::Source(source));
        self.plan.left_out.push(source);
        if was_default {
            self.plan.default_audio = match self.first_out() {
                Some(RowRef::Source(id)) => DefaultAudio::Source(id),
                Some(RowRef::New(i)) => DefaultAudio::New(i),
                None => DefaultAudio::Unchanged,
            };
        }
    }

    /// The first audio track of the new file, in table order.
    fn first_out(&self) -> Option<RowRef> {
        self.info.audio_tracks().find_map(|t| {
            if !self.is_left_out(t.id) {
                Some(RowRef::Source(t.id))
            } else {
                self.first_new(t.id).map(RowRef::New)
            }
        })
    }

    fn first_new(&self, source: u32) -> Option<usize> {
        self.plan.new_tracks.iter().position(|n| n.source == source)
    }

    /// Removes new track `index`. If it was the default, the default goes
    /// back to what the source file has. Removing the last new track of a
    /// replaced track keeps that track again.
    pub fn remove(&mut self, index: usize) {
        if index >= self.plan.new_tracks.len() {
            return;
        }
        let source = self.plan.new_tracks.remove(index).source;
        self.plan.default_audio = match self.plan.default_audio {
            DefaultAudio::New(i) if i == index => DefaultAudio::Unchanged,
            DefaultAudio::New(i) if i > index => DefaultAudio::New(i - 1),
            d => d,
        };
        if !self.has_new(source) {
            self.plan.left_out.retain(|&id| id != source);
        }
        // The source's own default track may be left out: its first new
        // track stands in for it.
        if self.plan.default_audio == DefaultAudio::Unchanged {
            if let Some(t) = self.info.audio_tracks().find(|t| t.default).filter(|t| self.is_left_out(t.id)) {
                if let Some(i) = self.first_new(t.id) {
                    self.plan.default_audio = DefaultAudio::New(i);
                }
            }
        }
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
        if self.shown_default() == Some(row) || matches!(row, RowRef::Source(id) if self.is_left_out(id)) {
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
            let formats: Vec<FormatItem> = offer
                .iter()
                .flat_map(|o| o.formats.iter())
                .enumerate()
                .map(|(i, f)| FormatItem {
                    label: if i == 0 { format!("{}{RECOMMENDED}", f.label()) } else { f.label() },
                    tip: f.tip.clone(),
                })
                .collect();
            let chosen = self.chosen(track.id);
            let picked = offer.as_ref().zip(chosen).and_then(|(o, t)| o.get(t).ok().cloned());
            let selected =
                offer.as_ref().zip(chosen).and_then(|(o, t)| o.formats.iter().position(|f| f.target == t)).unwrap_or(0);
            let left_out = self.is_left_out(track.id);
            let removed = self.is_removed(track.id);
            let (add, replace) = match &picked {
                _ if removed => (
                    RowButton { label: "Add".into(), enabled: false, tip: REMOVED_TIP.into() },
                    RowButton { label: "Replace".into(), enabled: false, tip: REMOVED_TIP.into() },
                ),
                Some(f) => {
                    let label = f.label();
                    let taken = self.plan.new_tracks.iter().any(|t| t.source == track.id && t.target == f.target);
                    let add = RowButton {
                        label: "Add".into(),
                        enabled: !taken,
                        tip: if taken {
                            format!("This track already has a {label} copy.")
                        } else {
                            format!("Add a {label} track and keep this one.")
                        },
                    };
                    let replace = if left_out {
                        RowButton {
                            label: "Keep".into(),
                            enabled: true,
                            tip: "Copy this track to the new file again.".into(),
                        }
                    } else {
                        RowButton {
                            label: "Replace".into(),
                            enabled: true,
                            tip: format!(
                                "Put {label} in place of this track. The new track is checked against it first."
                            ),
                        }
                    };
                    (add, replace)
                }
                None => (
                    RowButton { label: "Add".into(), ..RowButton::default() },
                    RowButton { label: "Replace".into(), ..RowButton::default() },
                ),
            };
            let remove = if removed {
                RowButton { label: "Keep".into(), enabled: true, tip: "Copy this track to the new file again.".into() }
            } else {
                match self.remove_blocked(track.id) {
                    Some(why) => RowButton { label: "Remove".into(), enabled: false, tip: why.into() },
                    None => RowButton {
                        label: "Remove".into(),
                        enabled: true,
                        tip: "Leave this track out of the new file.".into(),
                    },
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
                dimmed: left_out,
                removed,
                formats,
                selected,
                off_tip: offer.as_ref().and_then(|o| o.reason()).map(ToString::to_string).unwrap_or_default(),
                add,
                replace,
                remove,
            });
            for (i, new) in self.plan.new_tracks.iter().enumerate().filter(|(_, t)| t.source == track.id) {
                let f = offer.as_ref().and_then(|o| o.get(new.target).ok());
                rows.push(TrackView {
                    row: RowRef::New(i),
                    source: track.id,
                    number: String::new(),
                    codec: new_track_name(track, new.target),
                    format: f.map(|f| f.detail()).unwrap_or_else(|| format_label(a)),
                    language: language_label(track),
                    name: new.name.clone(),
                    is_default: default == Some(RowRef::New(i)),
                    dimmed: false,
                    removed: false,
                    formats: Vec::new(),
                    selected: 0,
                    off_tip: String::new(),
                    add: RowButton::default(),
                    replace: RowButton::default(),
                    remove: RowButton::default(),
                });
            }
        }
        rows
    }

    /// The line under the track table: what else the new file gets
    /// unchanged, and which audio tracks are left out.
    pub fn copied_line(&self) -> String {
        let numbers: Vec<String> = self
            .info
            .audio_tracks()
            .enumerate()
            .filter(|(_, t)| self.is_left_out(t.id))
            .map(|(n, _)| (n + 1).to_string())
            .collect();
        let left = match numbers.split_last() {
            None => String::new(),
            Some((one, [])) => format!("Track {one} is left out."),
            Some((last, rest)) => format!("Tracks {} and {last} are left out.", rest.join(", ")),
        };
        [copied_line(&self.info), left].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
    }

    /// "FLAC 7.1, TrueHD 7.1" for the file list's New tracks column; when
    /// only tracks are removed, "Track 3 removed".
    pub fn new_tracks_label(&self) -> String {
        if self.plan.new_tracks.is_empty() {
            let numbers: Vec<String> = self
                .info
                .audio_tracks()
                .enumerate()
                .filter(|(_, t)| self.is_removed(t.id))
                .map(|(n, _)| (n + 1).to_string())
                .collect();
            return match numbers.split_last() {
                None => String::new(),
                Some((one, [])) => format!("Track {one} removed"),
                Some((last, rest)) => format!("Tracks {} and {last} removed", rest.join(", ")),
            };
        }
        self.plan
            .new_tracks
            .iter()
            .filter_map(|n| Some(new_track_name(self.info.track(n.source)?, n.target)))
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
            let ready = s.plan.has_changes();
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

/// The name a new track gets, and its Codec column: "TrueHD 7.1",
/// "E-AC-3 5.1", "FLAC 2.0".
pub fn new_track_name(track: &Track, target: Target) -> String {
    app_core::default_name(track, target)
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

/// "48 kHz, 24-bit" for lossless tracks, "48 kHz, 768 kbps" for lossy DTS
/// (the bitrate decides the E-AC-3 copy's); only the rate for Dolby's lossy
/// codecs.
pub fn format_label(a: &AudioInfo) -> String {
    let rate = rate_label(a.sample_rate);
    if a.source.is_dts() && !a.source.is_lossless() {
        if let Some(bps) = a.bit_rate {
            return format!("{rate}, {} kbps", bps / 1000);
        }
    }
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
        // Nothing is added until Add or Replace (Chris, 2026-12-06).
        assert!(s.plan.new_tracks.is_empty());
        let rows = s.rows();
        let labels: Vec<&str> = rows[0].formats.iter().map(|f| f.label.as_str()).collect();
        assert_eq!(labels, ["TrueHD 7.1 (Recommended)", "E-AC-3 5.1", "AC-3 5.1", "FLAC 7.1"]);
        assert_eq!(rows[0].selected, 0);
        assert_eq!(
            rows[0].add,
            RowButton { label: "Add".into(), enabled: true, tip: "Add a TrueHD 7.1 track and keep this one.".into() }
        );
        assert_eq!(
            rows[0].replace.tip,
            "Put TrueHD 7.1 in place of this track. The new track is checked against it first."
        );
        assert!(rows[0].formats[1].tip.contains("own 5.1 downmix"), "{}", rows[0].formats[1].tip);
        // HRA 6.1: TrueHD keeps every channel, so it comes first.
        assert_eq!(rows[1].formats[0].label, "TrueHD 6.1 (Recommended)");
        // AC-3: nothing to pick, and the tooltip says why (Chris, 2026-12-01).
        assert!(rows[2].formats.is_empty() && !rows[2].add.enabled && !rows[2].replace.enabled);
        assert_eq!(rows[2].off_tip, "Dolby Digital plays on the soundbar as it is. A copy would only be bigger.");

        // Pick E-AC-3 and add it, then FLAC.
        s.choose(1, 1);
        assert!(s.add_chosen(1));
        s.choose(1, 3);
        assert!(s.add_chosen(1));
        let rows = s.rows();
        let codecs: Vec<&str> = rows.iter().map(|r| r.codec.as_str()).collect();
        assert_eq!(codecs, ["DTS-HD MA 7.1", "E-AC-3 5.1", "FLAC 7.1", "DTS-HD HRA 6.1", "AC-3 2.0"]);
        let numbers: Vec<&str> = rows.iter().map(|r| r.number.as_str()).collect();
        assert_eq!(numbers, ["1", "", "", "2", "3"]);
        assert_eq!(rows[0].selected, 3);
        assert_eq!(rows[0].format, "48 kHz, 24-bit");
        assert_eq!(rows[1].format, "48 kHz, 1024 kbps");
        assert_eq!(rows[2].format, "48 kHz, 24-bit");
        assert_eq!(rows[4].format, "48 kHz");
        assert_eq!(rows[3].language, "German");
        assert_eq!(rows[1].name, "E-AC-3 5.1");
        assert_eq!(rows[4].name, "Commentary");
        // FLAC is picked and taken: Add is off and says so.
        assert!(!rows[0].add.enabled);
        assert_eq!(rows[0].add.tip, "This track already has a FLAC 7.1 copy.");
        assert_eq!(s.new_tracks_label(), "E-AC-3 5.1, FLAC 7.1");
        assert_eq!(s.copied_line(), "Video, subtitles, chapters and attachments are copied over unchanged.");
    }

    #[test]
    fn replace_leaves_the_track_out_and_keep_brings_it_back() {
        let mut s = Setup::new(sicario());
        assert_eq!(s.shown_default(), Some(RowRef::Source(1)));
        // Replace the default track with its recommended format.
        s.toggle_replace(1);
        assert_eq!(s.plan.left_out, [1]);
        assert_eq!(s.plan.new_tracks.len(), 1);
        assert_eq!(s.plan.new_tracks[0].target, Target::TrueHd);
        // Its new track takes the default.
        assert_eq!(s.plan.default_audio, DefaultAudio::New(0));
        s.plan.validate(&s.info).unwrap();
        let rows = s.rows();
        assert!(rows[0].dimmed && !rows[0].is_default && rows[1].is_default);
        assert_eq!(rows[0].replace.label, "Keep");
        assert_eq!(rows[0].replace.tip, "Copy this track to the new file again.");
        // A left-out track can't be the default.
        s.set_default(RowRef::Source(1));
        assert_eq!(s.plan.default_audio, DefaultAudio::New(0));

        // Replace the second one with E-AC-3: the line under the table names both.
        s.choose(2, 1);
        s.toggle_replace(2);
        assert_eq!(s.plan.new_tracks[1].target, Target::Eac3);
        assert_eq!(
            s.copied_line(),
            "Video, subtitles, chapters and attachments are copied over unchanged. Tracks 1 and 2 are left out."
        );
        // Keep: track 2 is copied again, its new track stays.
        s.toggle_replace(2);
        assert_eq!(s.plan.left_out, [1]);
        assert_eq!(s.plan.new_tracks.len(), 2);
        assert!(s.copied_line().ends_with(" Track 1 is left out."));

        // Replace on a track that already has the picked format adds nothing.
        s.toggle_replace(2);
        assert_eq!(s.plan.new_tracks.len(), 2);
        // Removing the last new track of a replaced track keeps it again.
        s.remove(1);
        assert_eq!(s.plan.left_out, [1]);
        // Removing the default new track, the replaced track's last one: the
        // track is kept again and is the default again.
        s.remove(0);
        assert!(s.plan.left_out.is_empty());
        assert_eq!(s.shown_default(), Some(RowRef::Source(1)));
    }

    #[test]
    fn remove_leaves_a_track_out_with_nothing_added() {
        let mut s = Setup::new(sicario());
        let rows = s.rows();
        assert_eq!(
            rows[2].remove,
            RowButton { label: "Remove".into(), enabled: true, tip: "Leave this track out of the new file.".into() }
        );
        // The commentary (AC-3, which offers no format) can be removed.
        s.toggle_remove(3);
        assert_eq!(s.plan.left_out, [3]);
        assert!(s.plan.new_tracks.is_empty());
        s.plan.validate(&s.info).unwrap();
        let rows = s.rows();
        assert!(rows[2].dimmed && rows[2].removed);
        assert_eq!(rows[2].remove.label, "Keep");
        assert!(!rows[2].add.enabled && !rows[2].replace.enabled);
        assert_eq!(
            s.copied_line(),
            "Video, subtitles, chapters and attachments are copied over unchanged. Track 3 is left out."
        );
        let c = file_columns(&Probe::Ready(Box::new(s.clone())));
        assert_eq!((c.new_tracks.as_str(), c.status.as_str()), ("Track 3 removed", "Ready"));
        // A removed track gets nothing added: Add and Replace do nothing.
        s.toggle_remove(2);
        assert!(!s.add_chosen(2));
        s.toggle_replace(2);
        assert_eq!(s.plan.left_out, [3, 2]);
        assert!(s.plan.new_tracks.is_empty());
        s.toggle_remove(2);

        // The default track: the first track that stays takes its place.
        s.toggle_remove(1);
        assert_eq!(s.plan.left_out, [3, 1]);
        assert_eq!(s.plan.default_audio, DefaultAudio::Source(2));
        assert_eq!(s.shown_default(), Some(RowRef::Source(2)));
        s.plan.validate(&s.info).unwrap();
        let c = file_columns(&Probe::Ready(Box::new(s.clone())));
        assert_eq!(c.new_tracks, "Tracks 1 and 3 removed");
        // The last audio track can't go.
        let rows = s.rows();
        assert_eq!(
            rows[1].remove,
            RowButton {
                label: "Remove".into(),
                enabled: false,
                tip: "The new file needs at least one audio track.".into()
            }
        );
        s.toggle_remove(2);
        assert_eq!(s.plan.left_out, [3, 1]);

        // Keep brings a track back; the default stays where it is.
        s.toggle_remove(1);
        assert_eq!(s.plan.left_out, [3]);
        assert_eq!(s.shown_default(), Some(RowRef::Source(2)));
        s.toggle_remove(3);
        assert!(s.plan.left_out.is_empty() && !s.plan.has_changes());

        // A track with new tracks isn't removed: Replace does that.
        s.add(2, Target::TrueHd);
        let rows = s.rows();
        assert!(!rows[1].remove.enabled);
        assert_eq!(rows[1].remove.tip, "This track has new tracks. Use Replace to put a new track in its place.");
        s.toggle_remove(2);
        assert!(s.plan.left_out.is_empty());
        // Replace and Remove side by side; the default stays on track 2.
        s.toggle_replace(1);
        s.toggle_remove(3);
        assert_eq!(s.plan.left_out, [1, 3]);
        assert_eq!(s.plan.default_audio, DefaultAudio::Source(2));
        s.plan.validate(&s.info).unwrap();
        // New tracks are named in the file list, not the removed ones.
        assert_eq!(s.new_tracks_label(), "TrueHD 6.1, TrueHD 7.1");
    }

    #[test]
    fn lossy_dts_shows_its_bitrate() {
        let mut t = audio(1, SourceKind::Dts, "5.1(side)", 6, Some(24));
        t.audio.as_mut().unwrap().bit_rate = Some(768_000);
        assert_eq!(format_label(t.audio.as_ref().unwrap()), "48 kHz, 768 kbps");
        let mut t = audio(1, SourceKind::DtsExpress, "stereo", 2, Some(24));
        t.audio.as_mut().unwrap().bit_rate = Some(192_000);
        assert_eq!(codec_label(t.audio.as_ref().unwrap()), "DTS Express 2.0");
        assert_eq!(format_label(t.audio.as_ref().unwrap()), "48 kHz, 192 kbps");
        let o = Setup::new(MediaInfo { tracks: vec![t], ..sicario() }).rows();
        assert_eq!(o[0].formats[0].label, "E-AC-3 2.0 (Recommended)");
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
