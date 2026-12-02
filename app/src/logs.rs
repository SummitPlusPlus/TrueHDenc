//! Job logs: one text file per converted (or refused) file in `data\logs`
//! next to the program, and the lines Show log draws (mockup frame 9).

use std::path::{Path, PathBuf};

/// How Show log draws a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// What the app did: source, destination, new tracks, results.
    Normal = 0,
    /// Command lines and the programs' own output.
    Quiet = 1,
    /// A step: "== Encoding FLAC 7.1…".
    Step = 2,
    /// "FAILED: …".
    Failure = 3,
}

/// Lines the engine writes in its own words; everything else in a log is a
/// command line or a program's output.
const OWN: &[&str] =
    &["DTS2TrueHD", "Source:", "Destination:", "New track:", "Track ", "Replacing ", "Done in ", "Copied tracks"];

pub fn kind(line: &str) -> Kind {
    if line.starts_with("FAILED") {
        Kind::Failure
    } else if line.starts_with("== ") {
        Kind::Step
    } else if OWN.iter().any(|p| line.starts_with(p)) {
        Kind::Normal
    } else {
        Kind::Quiet
    }
}

/// The log's lines without the blank ones.
pub fn lines(log: &str) -> Vec<(String, Kind)> {
    log.lines().filter(|l| !l.trim().is_empty()).map(|l| (l.to_string(), kind(l))).collect()
}

/// Saves a job's log as `data\logs\2026-12-02 08-42-10 Prisoners (2013).log`.
pub fn save(data_dir: Option<&Path>, source: &Path, log: &str) -> Option<PathBuf> {
    let dir = data_dir?.join(crate::portable::LOGS_DIR);
    std::fs::create_dir_all(&dir).ok()?;
    let stem = source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let stamp = chrono::Local::now().format("%Y-%m-%d %H-%M-%S");
    let path = dir.join(format!("{stamp} {stem}.log"));
    // Windows line ends, so Notepad on older Windows shows the lines too.
    std::fs::write(&path, log.replace("\r\n", "\n").replace('\n', "\r\n")).ok()?;
    Some(path)
}

/// The folder Open log folder shows.
pub fn folder(data_dir: Option<&Path>) -> Option<PathBuf> {
    Some(data_dir?.join(crate::portable::LOGS_DIR))
}

/// "8:42": the local time as the status bar and the countdown say it.
pub fn clock_now() -> String {
    chrono::Local::now().format("%-H:%M").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_kinds_as_in_the_mockup() {
        let log = "DTS2TrueHD engine 0.1.0\nffmpeg n9.1, ffprobe n9.1, mkvmerge v102.0\nSource: D:\\Movies\\x.mkv\n\
                   New track: FLAC 7.1 from track 1\n== Encoding FLAC 7.1…\nffmpeg -nostdin -i x.mkv\n\n\
                   FAILED: Encoding stopped at 1:12:44.\n";
        let kinds: Vec<Kind> = lines(log).into_iter().map(|(_, k)| k).collect();
        assert_eq!(
            kinds,
            [Kind::Normal, Kind::Quiet, Kind::Normal, Kind::Normal, Kind::Step, Kind::Quiet, Kind::Failure]
        );
    }

    #[test]
    fn saved_next_to_the_program() {
        let dir = std::env::temp_dir().join(format!("dts2truehd-logs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = save(Some(&dir), Path::new("D:/Movies/Prisoners (2013).mkv"), "a\nb\n").unwrap();
        assert!(path.starts_with(dir.join("logs")));
        assert!(path.to_string_lossy().ends_with(" Prisoners (2013).log"), "{}", path.display());
        assert_eq!(std::fs::read(&path).unwrap(), b"a\r\nb\r\n");
        assert_eq!(save(None, Path::new("x.mkv"), "a"), None);
        std::fs::remove_dir_all(dir).unwrap();
        assert!(clock_now().contains(':'));
    }
}
