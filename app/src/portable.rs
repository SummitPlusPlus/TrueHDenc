//! Portable storage: everything the app keeps lives in a `data` folder next
//! to `DTS2TrueHD.exe` (Chris, 2026-12-01: portable zip, fully
//! self-contained, nothing in AppData or the registry). Moving or deleting
//! the app's folder takes its settings with it.
//!
//! Step A1 keeps the window size and the folder last used in Add files… and
//! Add folder…; step B3 the Settings window's choices and the logs
//! (`data\logs`, one file per job).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const DATA_DIR: &str = "data";
const SETTINGS_FILE: &str = "settings.json";
pub const LOGS_DIR: &str = "logs";

/// The `data` folder next to the program.
pub fn data_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join(DATA_DIR))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Folder the Add files… and Add folder… dialogs open in.
    pub last_folder: Option<PathBuf>,
    pub window: Option<WindowSize>,
    /// Settings, "Add to the file name": "(DTS2TrueHD)".
    pub suffix: String,
    /// Settings, "If the file already exists".
    pub if_exists: IfExists,
    /// "Compare the new tracks with the source" (Chris, 2026-12-01: on).
    pub full_check: bool,
    /// "Also check video, subtitles, chapters and attachments".
    pub check_copies: bool,
    /// "Prevent the computer from sleeping while encoding".
    pub prevent_sleep: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            last_folder: None,
            window: None,
            suffix: app_core::DEFAULT_SUFFIX.into(),
            if_exists: IfExists::Ask,
            full_check: true,
            check_copies: false,
            prevent_sleep: true,
        }
    }
}

/// What Start does with a destination that already exists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum IfExists {
    #[default]
    Ask,
    Replace,
    KeepBoth,
    Skip,
}

impl IfExists {
    pub const LABELS: [&'static str; 4] = ["Ask", "Replace", "Keep both", "Skip"];

    pub fn from_index(i: i32) -> IfExists {
        match i {
            1 => IfExists::Replace,
            2 => IfExists::KeepBoth,
            3 => IfExists::Skip,
            _ => IfExists::Ask,
        }
    }

    pub fn index(self) -> i32 {
        self as i32
    }
}

/// The suffix as Settings keep it: spaces at the ends dropped, characters
/// Windows doesn't allow in file names removed, the default if nothing is left.
pub fn clean_suffix(typed: &str) -> String {
    let kept: String =
        typed.chars().filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')).collect();
    let kept = kept.trim();
    if kept.is_empty() {
        app_core::DEFAULT_SUFFIX.into()
    } else {
        kept.into()
    }
}

/// Window size in logical pixels, so it means the same on any display scale.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowSize {
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

impl Settings {
    /// Reads the settings; a missing or unreadable file gives the defaults.
    pub fn load(dir: &Path) -> Settings {
        std::fs::read(dir.join(SETTINGS_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Writes the settings through a temporary file, so a crash or a full
    /// disk never leaves a half-written file behind.
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{SETTINGS_FILE}.tmp"));
        let json = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, dir.join(SETTINGS_FILE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_defaults() {
        let dir = std::env::temp_dir().join(format!("dts2truehd-portable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(Settings::load(&dir), Settings::default());

        let s = Settings {
            last_folder: Some(PathBuf::from("D:\\Movies\\Amélie")),
            window: Some(WindowSize { width: 1280.0, height: 768.0, maximized: true }),
            suffix: "(TrueHD)".into(),
            if_exists: IfExists::KeepBoth,
            full_check: false,
            ..Settings::default()
        };
        s.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), s);
        assert!(!dir.join("settings.json.tmp").exists());

        // A damaged file falls back to the defaults; unknown keys are ignored.
        std::fs::write(dir.join(SETTINGS_FILE), b"{ not json").unwrap();
        assert_eq!(Settings::load(&dir), Settings::default());
        std::fs::write(dir.join(SETTINGS_FILE), br#"{"later_setting": 1, "last_folder": "C:\\x"}"#).unwrap();
        let loaded = Settings::load(&dir);
        assert_eq!(loaded.last_folder, Some(PathBuf::from("C:\\x")));
        // Settings missing from an older file keep their defaults.
        assert!(loaded.full_check && loaded.prevent_sleep && !loaded.check_copies);
        assert_eq!(loaded.suffix, "(DTS2TrueHD)");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn suffixes() {
        assert_eq!(clean_suffix("  (TrueHD) "), "(TrueHD)");
        assert_eq!(clean_suffix("a:b?"), "ab");
        assert_eq!(clean_suffix("  "), "(DTS2TrueHD)");
        assert_eq!(IfExists::from_index(IfExists::KeepBoth.index()), IfExists::KeepBoth);
    }

    #[test]
    fn data_folder_is_next_to_the_program() {
        let dir = data_dir().unwrap();
        assert_eq!(dir.file_name().unwrap(), DATA_DIR);
        assert_eq!(dir.parent(), std::env::current_exe().unwrap().parent());
    }
}
