//! What one file's job does: the new tracks, their names, the default track
//! and where the new file goes; and the checks before it starts.

use std::path::{Path, PathBuf};

use crate::offer::{offer, Target};
use crate::probe::{MediaInfo, Track, TrackKind};
use crate::Error;

/// One new track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTrack {
    /// The source track it is made from (mkvmerge track ID).
    pub source: u32,
    pub target: Target,
    /// Track name; [`default_name`] unless the user changed it.
    pub name: String,
}

/// Which audio track players pick first in the new file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DefaultAudio {
    /// As in the source; new tracks are not default.
    #[default]
    Unchanged,
    /// This source track (mkvmerge ID); every other audio track is not default.
    Source(u32),
    /// This new track (index into [`Plan::new_tracks`]); every other audio
    /// track is not default.
    New(usize),
}

/// One file's job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub source: PathBuf,
    pub destination: PathBuf,
    /// In the order they are added; each lands right after its source track.
    pub new_tracks: Vec<NewTrack>,
    pub default_audio: DefaultAudio,
    /// Audio tracks of the source left out of the new file. With a new track
    /// made from it, that is the app's Replace: the new track is then always
    /// checked against it, whatever `Options::full_check` says
    /// (`drop-original-track.md` §4). Without one, the app's Remove: the
    /// track is simply not copied (`docs/research/remove-track.md`).
    pub left_out: Vec<u32>,
    /// Replace a file that already exists at the destination. The old file
    /// stays until the new one is finished and checked, then the new one
    /// takes its place. Without it, an existing destination stops the job.
    pub replace: bool,
}

/// How a job checks its result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Decode each new track from the new file and compare it bit for bit with
    /// the source track (Chris, 2026-12-01: on by default).
    pub full_check: bool,
    /// Also compare every copied track packet by packet, and the chapters,
    /// attachments and tags (reads source and new file once more; for the
    /// fidelity check on real films and the tests).
    pub check_copies: bool,
    /// Encoder threads; `None` = one per core.
    pub threads: Option<usize>,
}

impl Default for Options {
    fn default() -> Self {
        Options { full_check: true, check_copies: false, threads: None }
    }
}

/// What the app adds to the file name unless Settings say otherwise.
pub const DEFAULT_SUFFIX: &str = "(DTS2TrueHD)";

/// "Movie (DTS2TrueHD).mkv" next to "Movie.mkv".
pub fn default_destination(source: &Path) -> PathBuf {
    destination_with_suffix(source, DEFAULT_SUFFIX)
}

/// "Movie <suffix>.mkv" next to "Movie.mkv" (the Settings' "Add to the file
/// name"). An empty suffix gives "Movie.mkv", which the checks before Start
/// refuse when it is the source itself.
pub fn destination_with_suffix(source: &Path, suffix: &str) -> PathBuf {
    let stem = source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let suffix = suffix.trim();
    if suffix.is_empty() {
        source.with_file_name(format!("{stem}.mkv"))
    } else {
        source.with_file_name(format!("{stem} {suffix}.mkv"))
    }
}

/// The name Windows Explorer gives the second copy of a file: "Movie (2).mkv",
/// then "(3)" and so on; the first one for which `taken` is false.
pub fn numbered_destination(destination: &Path, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let stem = destination.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = destination.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2u32..).map(|n| destination.with_file_name(format!("{stem} ({n}){ext}"))).find(|p| !taken(p)).expect("a free name")
}

/// "TrueHD 7.1", "E-AC-3 5.1", "FLAC 2.0": the format list's label.
pub fn default_name(track: &Track, target: Target) -> String {
    match offer(track).as_ref().map(|o| o.get(target)) {
        Some(Ok(f)) => f.label(),
        _ => {
            let layout = track.audio.as_ref().map(|a| a.layout.label()).unwrap_or_default();
            format!("{} {layout}", target.name()).trim().to_string()
        }
    }
}

impl Plan {
    /// A job that adds nothing yet, writing to the default destination.
    pub fn new(info: &MediaInfo) -> Plan {
        Plan {
            source: info.path.clone(),
            destination: default_destination(&info.path),
            new_tracks: Vec::new(),
            default_audio: DefaultAudio::Unchanged,
            left_out: Vec::new(),
            replace: false,
        }
    }

    /// Adds a `target` copy of track `source`, named by [`default_name`].
    pub fn add(&mut self, info: &MediaInfo, source: u32, target: Target) -> Result<usize, Error> {
        let track = info.track(source).ok_or_else(|| Error::Plan(format!("The file has no track {source}.")))?;
        let offer = offer(track).ok_or_else(|| Error::Plan(format!("Track {source} isn't an audio track.")))?;
        offer.get(target).map_err(|reason| Error::Unavailable { track: source, target, reason })?;
        if self.new_tracks.iter().any(|n| n.source == source && n.target == target) {
            return Err(Error::Plan(format!("Track {source} already gets a {target} copy.")));
        }
        self.new_tracks.push(NewTrack { source, target, name: default_name(track, target) });
        Ok(self.new_tracks.len() - 1)
    }

    /// Whether the job changes anything: new tracks, or tracks left out.
    pub fn has_changes(&self) -> bool {
        !self.new_tracks.is_empty() || !self.left_out.is_empty()
    }

    /// Checks the job against the file it was made for.
    pub fn validate(&self, info: &MediaInfo) -> Result<(), Error> {
        if !self.has_changes() {
            return Err(Error::Plan("No new tracks and no tracks removed.".into()));
        }
        let mut seen = Vec::new();
        for n in &self.new_tracks {
            let track =
                info.track(n.source).ok_or_else(|| Error::Plan(format!("The file has no track {}.", n.source)))?;
            let offer = offer(track).ok_or_else(|| Error::Plan(format!("Track {} isn't an audio track.", n.source)))?;
            offer.get(n.target).map_err(|reason| Error::Unavailable { track: n.source, target: n.target, reason })?;
            if seen.contains(&(n.source, n.target)) {
                return Err(Error::Plan(format!("Track {} gets two {} copies.", n.source, n.target)));
            }
            seen.push((n.source, n.target));
        }
        for &id in &self.left_out {
            if info.track(id).map(|t| t.kind) != Some(TrackKind::Audio) {
                return Err(Error::Plan(format!("Track {id} isn't an audio track.")));
            }
        }
        let kept = info.audio_tracks().filter(|t| !self.left_out.contains(&t.id)).count();
        if info.audio_tracks().next().is_some() && kept + self.new_tracks.len() == 0 {
            return Err(Error::Plan("Every audio track is removed. Keep at least one.".into()));
        }
        match self.default_audio {
            DefaultAudio::Source(id) if info.track(id).map(|t| t.kind) != Some(TrackKind::Audio) => {
                return Err(Error::Plan(format!("Track {id} isn't an audio track.")))
            }
            DefaultAudio::Source(id) if self.left_out.contains(&id) => {
                return Err(Error::Plan(format!("Track {id} is the default track but is left out.")))
            }
            DefaultAudio::Unchanged
                if info.audio_tracks().any(|t| t.default && self.left_out.contains(&t.id))
                    && !info.audio_tracks().any(|t| t.default && !self.left_out.contains(&t.id)) =>
            {
                return Err(Error::Plan("The default track is left out. Pick another default track.".into()))
            }
            DefaultAudio::New(i) if i >= self.new_tracks.len() => {
                return Err(Error::Plan(format!("There is no new track {i}.")))
            }
            _ => {}
        }
        Ok(())
    }

    /// Bytes the new tracks take: for TrueHD and FLAC estimated from the
    /// source's PCM size (about 80 % of it, more than they need on real
    /// audio), for E-AC-3 and AC-3 their bitrate. Left-out tracks aren't
    /// subtracted, so the estimate stays on the safe side.
    pub fn estimated_new_bytes(&self, info: &MediaInfo) -> u64 {
        let seconds = info.duration.unwrap_or(0.0);
        self.new_tracks
            .iter()
            .filter_map(|n| {
                let track = info.track(n.source)?;
                let a = track.audio.as_ref()?;
                if n.target.is_lossy() {
                    let kbps = offer(track)?.get(n.target).ok()?.kbps?;
                    return Some((f64::from(kbps) * 125.0 * seconds) as u64);
                }
                let bits = a.bit_depth.unwrap_or(24).clamp(16, 24);
                let pcm = f64::from(a.sample_rate) * f64::from(a.channels) * f64::from(bits) / 8.0;
                Some((pcm * seconds * 0.8) as u64)
            })
            .sum()
    }

    /// The checks before Start: the destination is new and not the source,
    /// and its drive has room for the new file and the temporary tracks.
    pub fn preflight(&self, info: &MediaInfo) -> Result<(), Error> {
        self.validate(info)?;
        if same_file(&self.destination, &self.source) {
            return Err(Error::DestinationIsSource);
        }
        if self.destination.exists() && !self.replace {
            return Err(Error::DestinationExists(self.destination.clone()));
        }
        let dir = parent_dir(&self.destination);
        if !dir.is_dir() {
            return Err(Error::Io { path: dir, message: "The folder doesn't exist.".into() });
        }
        let new = self.estimated_new_bytes(info);
        // The new file (source plus new tracks), the temporary tracks while
        // the file is written, and some room to spare. A file being replaced
        // stays until the new one is checked, so it frees nothing.
        let needed = info.file_size + 2 * new + 64 * 1024 * 1024;
        let available = fs4::available_space(&dir).map_err(|e| Error::io(&dir, e))?;
        if available < needed {
            return Err(Error::NotEnoughSpace { drive: drive_name(&dir), needed: info.file_size + new, available });
        }
        Ok(())
    }
}

pub(crate) fn parent_dir(p: &Path) -> PathBuf {
    match p.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

fn drive_name(dir: &Path) -> String {
    let full = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        if let Some(Component::Prefix(p)) = full.components().next() {
            match p.kind() {
                Prefix::Disk(d) | Prefix::VerbatimDisk(d) => return format!("{}:", d as char),
                _ => {}
            }
        }
    }
    full.display().to_string()
}
