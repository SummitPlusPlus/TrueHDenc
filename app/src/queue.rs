//! The queue (step B3 of `docs/APP-PLAN.md`): Start, Stop, Retry failed,
//! Clear completed, each file's status while the queue runs, and the status
//! bar's words. The file list is the queue: files are converted one at a time
//! in the order they were added. No Slint and no threads here, so all of it
//! is tested without a window; `runner.rs` runs the jobs and `main.rs` shows
//! the result.
//!
//! Wording follows the approved mockup (screens 5 and 6) and its text pass
//! (`/mnt/project-files/mockup/text-pass.md`): Ready, No changes, Queued,
//! Encoding, Completed, Failed, Skipped; "Encoding file 3 of 10", "41 minutes
//! remaining", "Queue finished at 8:42 · 8 completed, 2 failed, 2 skipped".

use std::path::{Path, PathBuf};
use std::time::Duration;

use app_core::Error;

use crate::editor::{self, FileColumns, Probe, StatusKind};
use crate::files::{Entry, FileList};

/// Where a file is in the queue.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Run {
    /// Not started: Ready or No changes, as its setup says.
    #[default]
    Idle,
    /// Stopped while it was being converted; otherwise like `Idle`.
    Stopped,
    Queued,
    Encoding(Live),
    Completed(PathBuf),
    Failed(Problem),
    /// Nothing to do in this run, and why ("No new tracks").
    Skipped(String),
}

/// How far the file being converted is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Live {
    /// 0 to 1.
    pub fraction: f64,
    pub remaining: Option<Duration>,
    /// "Encoding FLAC 7.1…", "Checking the new file…".
    pub stage: String,
}

/// Why a file didn't convert, and the log that says more.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    /// The whole message, for the problem line above the track table:
    /// "Encoding stopped at 1:12:44. The DTS-HD track is damaged at this point. Nothing was saved."
    pub message: String,
    /// The short form for the file list's Details column:
    /// "Source file is damaged at 1:12:44".
    pub detail: String,
    pub log: String,
}

impl Problem {
    pub fn of(error: &Error, log: String) -> Problem {
        Problem { message: error.to_string(), detail: short_detail(error), log }
    }
}

/// What the Details column says about a failed job (mockup screen 6).
pub fn short_detail(error: &Error) -> String {
    match error {
        Error::SourceDamaged { at, .. } => format!("Source file is damaged at {}", app_core::clock(*at)),
        Error::DestinationExists(_) => "The destination already exists".into(),
        Error::NotEnoughSpace { drive, .. } => format!("Not enough free space on {drive}"),
        Error::Mux(_) => "Couldn't write the new file".into(),
        Error::Tool { .. } | Error::ToolMissing(_) => {
            error.to_string().split(". ").next().unwrap_or_default().trim_end_matches('.').to_string()
        }
        other => {
            let text = other.to_string();
            let text = text.strip_suffix(" Nothing was saved.").unwrap_or(&text);
            text.trim_end_matches('.').to_string()
        }
    }
}

/// What the user picked in "Destination already exists" (or in Settings,
/// "If the file already exists").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    Replace,
    KeepBoth,
    Skip,
}

/// The "When done" choices of the toolbar (HandBrake's "When Done").
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WhenDone {
    #[default]
    Nothing,
    Sleep,
    ShutDown,
}

impl WhenDone {
    pub const LABELS: [&'static str; 3] = ["Do nothing", "Sleep", "Shut down"];

    pub fn from_index(i: i32) -> WhenDone {
        match i {
            1 => WhenDone::Sleep,
            2 => WhenDone::ShutDown,
            _ => WhenDone::Nothing,
        }
    }

    pub fn index(self) -> i32 {
        self as i32
    }
}

/// Whether a file would be converted if the queue started now.
pub fn is_ready(entry: &Entry) -> bool {
    matches!(entry.run, Run::Idle | Run::Stopped) && entry.setup().is_some_and(|s| !s.plan.new_tracks.is_empty())
}

/// Whether the Audio tracks pane can change this file: not while it waits in
/// the queue or is being converted, and not once it's done.
pub fn is_locked(entry: &Entry) -> bool {
    matches!(entry.run, Run::Queued | Run::Encoding(_) | Run::Completed(_))
}

/// The file list's columns for a file, with its place in the queue.
pub fn columns(entry: &Entry) -> FileColumns {
    let mut c = editor::file_columns(&entry.probe);
    match &entry.run {
        Run::Idle => {}
        Run::Stopped => {
            if is_ready(entry) {
                c.detail = "Stopped. Nothing was saved.".into();
            }
        }
        Run::Queued => {
            c.status = "Queued".into();
            c.status_kind = StatusKind::Quiet;
        }
        Run::Encoding(live) => {
            c.status = "Encoding".into();
            c.status_kind = StatusKind::Normal;
            c.detail = match live.remaining {
                Some(r) => remaining_text(r),
                None => live.stage.trim_end_matches('…').to_string(),
            };
            c.progress = Some(live.fraction);
        }
        Run::Completed(_) => {
            c.status = "Completed".into();
            c.status_kind = StatusKind::Normal;
        }
        Run::Failed(p) => {
            c.status = "Failed".into();
            c.detail = p.detail.clone();
            c.status_kind = StatusKind::Problem;
        }
        Run::Skipped(why) => {
            c.status = "Skipped".into();
            c.detail = why.clone();
            c.status_kind = StatusKind::Quiet;
            c.new_tracks = String::new();
        }
    }
    c
}

/// "41 minutes remaining", as Windows Explorer and the mockup say it.
pub fn remaining_text(d: Duration) -> String {
    let minutes = d.as_secs().div_ceil(60);
    match minutes {
        0 | 1 if d.as_secs() < 60 => "Less than a minute remaining".into(),
        1 => "1 minute remaining".into(),
        m if m < 60 => format!("{m} minutes remaining"),
        m => {
            let (h, m) = (m / 60, m % 60);
            let hours = if h == 1 { "1 hour".to_string() } else { format!("{h} hours") };
            match m {
                0 => format!("{hours} remaining"),
                1 => format!("{hours} 1 minute remaining"),
                m => format!("{hours} {m} minutes remaining"),
            }
        }
    }
}

/// "0:41" for the title bar ("0:41 remaining – DTS2TrueHD").
pub fn short_remaining(d: Duration) -> String {
    let minutes = d.as_secs().div_ceil(60);
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

/// What Start would do: the files it queues, and those whose destination is
/// already there (each needs an answer first unless Settings give one).
#[derive(Debug, Default, PartialEq)]
pub struct StartCheck {
    pub queued: usize,
    pub conflicts: Vec<PathBuf>,
}

/// Before Start: drops spaces at the ends of each Destination (the box
/// keeps what was typed until now) and finds destinations that exist.
pub fn check_start(list: &mut FileList) -> StartCheck {
    let mut check = StartCheck::default();
    for i in 0..list.entries().len() {
        let entry = list.get_mut(i).expect("in range");
        // A new Start: what the last one skipped is looked at again.
        if matches!(entry.run, Run::Skipped(_)) {
            entry.run = Run::Idle;
        }
        if !is_ready(entry) {
            continue;
        }
        let setup = entry.setup_mut().expect("ready");
        let typed = setup.plan.destination.to_string_lossy().into_owned();
        let trimmed = typed.trim();
        if trimmed.len() != typed.len() {
            setup.plan.destination = PathBuf::from(trimmed);
        }
        check.queued += 1;
        if setup.plan.destination.exists() && !setup.plan.replace {
            check.conflicts.push(entry.path.clone());
        }
    }
    check
}

/// Applies the answer to a destination that already exists.
pub fn resolve(list: &mut FileList, source: &Path, choice: Conflict) {
    let destinations: Vec<PathBuf> =
        list.entries().iter().filter_map(|e| Some(e.setup()?.plan.destination.clone())).collect();
    let Some(entry) = list.find_mut(source) else { return };
    match choice {
        Conflict::Replace => {
            if let Some(s) = entry.setup_mut() {
                s.plan.replace = true;
            }
        }
        Conflict::KeepBoth => {
            if let Some(s) = entry.setup_mut() {
                let taken = |p: &Path| p.exists() || destinations.iter().any(|d| d == p);
                s.plan.destination = app_core::numbered_destination(&s.plan.destination, taken);
            }
        }
        Conflict::Skip => entry.run = Run::Skipped("The destination already exists".into()),
    }
}

/// Start: every ready file is queued, in list order; files with nothing to
/// add are skipped for this run. Completed and failed files stay as they are
/// (Retry failed queues those). Returns how many files were queued.
pub fn begin(list: &mut FileList) -> usize {
    let mut queued = 0;
    for i in 0..list.entries().len() {
        let entry = list.get_mut(i).expect("in range");
        entry.in_run = false;
        let has_setup = entry.setup().is_some();
        if is_ready(entry) {
            entry.run = Run::Queued;
            entry.in_run = true;
            queued += 1;
        } else if has_setup && matches!(entry.run, Run::Idle | Run::Stopped) {
            entry.run = Run::Skipped(NO_NEW_TRACKS.into());
        }
    }
    queued
}

const NO_NEW_TRACKS: &str = "No new tracks";

/// The next file to convert: the first queued one in list order.
pub fn next(list: &FileList) -> Option<usize> {
    list.entries().iter().position(|e| e.run == Run::Queued)
}

/// Stop: the file being converted and the queued ones go back to how they
/// were before Start (the engine deletes what the stopped job wrote).
pub fn stop(list: &mut FileList) {
    for i in 0..list.entries().len() {
        let entry = list.get_mut(i).expect("in range");
        match entry.run {
            Run::Encoding(_) => entry.run = Run::Stopped,
            Run::Queued => entry.run = Run::Idle,
            _ => {}
        }
    }
}

/// A new run starts counting afresh ("Encoding file 1 of 2").
pub fn new_run(list: &mut FileList) {
    for i in 0..list.entries().len() {
        list.get_mut(i).expect("in range").in_run = false;
    }
}

/// Retry failed: queues every file whose job failed. Files that couldn't be
/// read are returned, to be read again.
pub fn retry_failed(list: &mut FileList) -> (usize, Vec<PathBuf>) {
    let mut queued = 0;
    let mut reread = Vec::new();
    for i in 0..list.entries().len() {
        let entry = list.get_mut(i).expect("in range");
        entry.in_run = false;
        if matches!(entry.run, Run::Failed(_)) {
            entry.run = Run::Queued;
            entry.in_run = true;
            queued += 1;
        } else if matches!(entry.probe, Probe::Failed { .. }) {
            entry.probe = Probe::Reading;
            reread.push(entry.path.clone());
        }
    }
    (queued, reread)
}

/// Retry for one file (the problem line's button).
pub fn retry_one(list: &mut FileList, source: &Path) -> Retry {
    let Some(entry) = list.find_mut(source) else { return Retry::Nothing };
    if matches!(entry.run, Run::Failed(_)) {
        entry.run = Run::Queued;
        entry.in_run = true;
        Retry::Queued
    } else if matches!(entry.probe, Probe::Failed { .. }) {
        entry.probe = Probe::Reading;
        Retry::Reread
    } else {
        Retry::Nothing
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Retry {
    Queued,
    Reread,
    Nothing,
}

/// Clear completed: completed files leave the list.
pub fn clear_completed(list: &mut FileList) {
    list.retain(|e| !matches!(e.run, Run::Completed(_)));
}

/// "Encoding file 3 of 10" while the queue runs.
pub fn running_line(list: &FileList) -> String {
    let run: Vec<&Entry> = list.entries().iter().filter(|e| e.in_run).collect();
    let finished = run.iter().filter(|e| matches!(e.run, Run::Completed(_) | Run::Failed(_))).count();
    format!("Encoding file {} of {}", (finished + 1).min(run.len().max(1)), run.len())
}

/// The whole run's progress (0 to 1): each file counts by its length, so a
/// short extra weighs less than a film.
pub fn overall_fraction(list: &FileList) -> f64 {
    let weight = |e: &Entry| e.setup().and_then(|s| s.info.duration).unwrap_or(1.0).max(1.0);
    let (mut total, mut done) = (0.0, 0.0);
    for e in list.entries().iter().filter(|e| e.in_run) {
        let w = weight(e);
        total += w;
        done += match &e.run {
            Run::Completed(_) | Run::Failed(_) => w,
            Run::Encoding(live) => w * live.fraction,
            _ => 0.0,
        };
    }
    if total > 0.0 {
        (done / total).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Counts for the status bar once the queue has finished.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub ready: usize,
    pub completed: usize,
    pub failed: usize,
    pub skipped: usize,
}

pub fn counts(list: &FileList) -> Counts {
    let mut c = Counts::default();
    for e in list.entries() {
        match &e.run {
            Run::Completed(_) => c.completed += 1,
            Run::Failed(_) => c.failed += 1,
            Run::Skipped(_) => c.skipped += 1,
            _ if is_ready(e) => c.ready += 1,
            _ => {}
        }
        if matches!(e.probe, Probe::Failed { .. }) && !matches!(e.run, Run::Failed(_)) {
            c.failed += 1;
        }
    }
    c
}

/// "Queue finished at 8:42 · 8 completed, 2 failed, 2 skipped".
pub fn finished_line(at: &str, stopped: bool, c: &Counts) -> String {
    let mut parts = vec![format!("{} completed", c.completed)];
    if c.failed > 0 {
        parts.push(format!("{} failed", c.failed));
    }
    if c.skipped > 0 {
        parts.push(format!("{} skipped", c.skipped));
    }
    let what = if stopped { "Queue stopped" } else { "Queue finished" };
    format!("{what} at {at} · {}", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{tests::sicario, Setup};
    use app_core::Target;

    fn entry(name: &str, ready: bool) -> Entry {
        let mut info = sicario();
        info.path = PathBuf::from(format!("/nowhere/{name}.mkv"));
        let mut setup = Setup::new(info);
        if ready {
            setup.add(1, Target::Flac);
        }
        let mut e = Entry::new(setup.info.path.clone(), 1);
        e.probe = Probe::Ready(Box::new(setup));
        e
    }

    fn list(ready: &[bool]) -> FileList {
        let mut l = FileList::default();
        for (i, r) in ready.iter().enumerate() {
            l.push(entry(&format!("f{i}"), *r));
        }
        l
    }

    fn statuses(l: &FileList) -> Vec<String> {
        l.entries().iter().map(|e| columns(e).status).collect()
    }

    #[test]
    fn a_run_goes_through_the_files_in_list_order() {
        let mut l = list(&[true, false, true, true]);
        assert_eq!(statuses(&l), ["Ready", "No changes", "Ready", "Ready"]);
        assert_eq!(begin(&mut l), 3);
        assert_eq!(statuses(&l), ["Queued", "Skipped", "Queued", "Queued"]);
        assert_eq!(columns(&l.entries()[1]).detail, "No new tracks");

        let i = next(&l).unwrap();
        assert_eq!(i, 0);
        let remaining = Some(Duration::from_secs(360));
        l.get_mut(i).unwrap().run = Run::Encoding(Live { fraction: 0.43, remaining, stage: String::new() });
        assert!(is_locked(&l.entries()[0]));
        let c = columns(&l.entries()[0]);
        assert_eq!((c.status.as_str(), c.detail.as_str(), c.progress), ("Encoding", "6 minutes remaining", Some(0.43)));
        assert_eq!(running_line(&l), "Encoding file 1 of 3");
        // Three files of the same length: 0.43 of the first.
        assert!((overall_fraction(&l) - 0.43 / 3.0).abs() < 1e-9);

        l.get_mut(0).unwrap().run = Run::Completed("/nowhere/f0 (DTS2TrueHD).mkv".into());
        assert_eq!(next(&l), Some(2));
        let err = Error::SourceDamaged { at: 4364.0, codec: "DTS-HD".into(), detail: String::new() };
        l.get_mut(2).unwrap().run = Run::Failed(Problem::of(&err, "log".into()));
        assert_eq!(running_line(&l), "Encoding file 3 of 3");
        l.get_mut(3).unwrap().run = Run::Completed("x".into());
        assert_eq!(next(&l), None);
        assert_eq!(statuses(&l), ["Completed", "Skipped", "Failed", "Completed"]);
        assert_eq!(columns(&l.entries()[2]).detail, "Source file is damaged at 1:12:44");
        let c = counts(&l);
        assert_eq!(c, Counts { ready: 0, completed: 2, failed: 1, skipped: 1 });
        assert_eq!(finished_line("8:42", false, &c), "Queue finished at 8:42 · 2 completed, 1 failed, 1 skipped");

        // Retry failed queues the failed file only, and the run counts it again.
        assert_eq!(retry_failed(&mut l), (1, vec![]));
        assert_eq!(statuses(&l), ["Completed", "Skipped", "Queued", "Completed"]);
        assert_eq!(next(&l), Some(2));
        // Clear completed.
        clear_completed(&mut l);
        assert_eq!(statuses(&l), ["Skipped", "Queued"]);
    }

    #[test]
    fn stop_puts_files_back() {
        let mut l = list(&[true, true, true]);
        begin(&mut l);
        l.get_mut(0).unwrap().run = Run::Completed("x".into());
        l.get_mut(1).unwrap().run = Run::Encoding(Live::default());
        stop(&mut l);
        assert_eq!(statuses(&l), ["Completed", "Ready", "Ready"]);
        assert_eq!(columns(&l.entries()[1]).detail, "Stopped. Nothing was saved.");
        assert_eq!(columns(&l.entries()[2]).detail, "");
        assert_eq!(finished_line("21:05", true, &counts(&l)), "Queue stopped at 21:05 · 1 completed");
        // Start again: the stopped and the waiting file, not the completed one.
        assert_eq!(begin(&mut l), 2);
        assert_eq!(statuses(&l), ["Completed", "Queued", "Queued"]);
        assert_eq!(running_line(&l), "Encoding file 1 of 2");
    }

    #[test]
    fn destinations_are_trimmed_and_conflicts_found() {
        let dir = std::env::temp_dir().join(format!("dts2truehd-queue-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut l = list(&[true, true, true]);
        let taken = dir.join("Taken.mkv");
        std::fs::write(&taken, b"x").unwrap();
        std::fs::write(dir.join("Taken (2).mkv"), b"x").unwrap();
        let set = |l: &mut FileList, i: usize, d: String| {
            l.get_mut(i).unwrap().setup_mut().unwrap().set_destination(&d);
        };
        set(&mut l, 0, format!("  {}  ", taken.display()));
        set(&mut l, 1, taken.display().to_string());
        set(&mut l, 2, dir.join("Free.mkv").display().to_string());
        let check = check_start(&mut l);
        assert_eq!(check.queued, 3);
        assert_eq!(check.conflicts, [l.entries()[0].path.clone(), l.entries()[1].path.clone()]);
        assert_eq!(l.entries()[0].setup().unwrap().plan.destination, taken);

        let (p0, p1) = (l.entries()[0].path.clone(), l.entries()[1].path.clone());
        resolve(&mut l, &p0, Conflict::KeepBoth);
        assert_eq!(l.entries()[0].setup().unwrap().plan.destination, dir.join("Taken (3).mkv"));
        resolve(&mut l, &p1, Conflict::Replace);
        assert!(l.entries()[1].setup().unwrap().plan.replace);
        assert_eq!(check_start(&mut l).conflicts, Vec::<PathBuf>::new());
        resolve(&mut l, &p1, Conflict::Skip);
        assert_eq!(begin(&mut l), 2);
        assert_eq!(statuses(&l), ["Queued", "Skipped", "Queued"]);
        assert_eq!(columns(&l.entries()[1]).detail, "The destination already exists");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn files_that_could_not_be_read_are_read_again() {
        let mut l = list(&[true]);
        let mut bad = Entry::new("/nowhere/bad.mkv".into(), 1);
        bad.probe = Probe::Failed { reason: "Couldn't read the file".into(), log: "mkvmerge: …".into() };
        l.push(bad);
        assert_eq!(counts(&l).failed, 1);
        assert_eq!(retry_one(&mut l, Path::new("/nowhere/bad.mkv")), Retry::Reread);
        assert!(matches!(l.entries()[1].probe, Probe::Reading));
        assert_eq!(retry_one(&mut l, Path::new("/nowhere/f0.mkv")), Retry::Nothing);
    }

    #[test]
    fn words() {
        assert_eq!(remaining_text(Duration::from_secs(20)), "Less than a minute remaining");
        assert_eq!(remaining_text(Duration::from_secs(60)), "1 minute remaining");
        assert_eq!(remaining_text(Duration::from_secs(41 * 60 - 10)), "41 minutes remaining");
        assert_eq!(remaining_text(Duration::from_secs(3600)), "1 hour remaining");
        assert_eq!(remaining_text(Duration::from_secs(2 * 3600 + 5 * 60)), "2 hours 5 minutes remaining");
        assert_eq!(short_remaining(Duration::from_secs(41 * 60)), "0:41");
        assert_eq!(short_remaining(Duration::from_secs(3 * 3600 + 5)), "3:01");
        let e = Error::Check("FLAC track came out as 5.1 instead of 7.1".into());
        assert_eq!(short_detail(&e), "FLAC track came out as 5.1 instead of 7.1");
        assert_eq!(e.to_string(), "FLAC track came out as 5.1 instead of 7.1. Nothing was saved.");
        let e = Error::NotEnoughSpace { drive: "D:".into(), needed: 1, available: 0 };
        assert_eq!(short_detail(&e), "Not enough free space on D:");
        assert_eq!(WhenDone::from_index(2), WhenDone::ShutDown);
    }
}
