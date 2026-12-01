//! Portable storage: everything the app keeps lives in a `data` folder next
//! to `DTS2TrueHD.exe` (Chris, 2026-12-01: portable zip, fully
//! self-contained, nothing in AppData or the registry). Moving or deleting
//! the app's folder takes its settings with it.
//!
//! Step A1 keeps the window size and the folder last used in Add files… and
//! Add folder…; later steps add their settings and the logs (`data\logs`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const DATA_DIR: &str = "data";
const SETTINGS_FILE: &str = "settings.json";

/// The `data` folder next to the program.
pub fn data_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join(DATA_DIR))
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Folder the Add files… and Add folder… dialogs open in.
    pub last_folder: Option<PathBuf>,
    pub window: Option<WindowSize>,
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
        };
        s.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), s);
        assert!(!dir.join("settings.json.tmp").exists());

        // A damaged file falls back to the defaults; unknown keys are ignored.
        std::fs::write(dir.join(SETTINGS_FILE), b"{ not json").unwrap();
        assert_eq!(Settings::load(&dir), Settings::default());
        std::fs::write(dir.join(SETTINGS_FILE), br#"{"later_setting": 1, "last_folder": "C:\\x"}"#).unwrap();
        assert_eq!(Settings::load(&dir).last_folder, Some(PathBuf::from("C:\\x")));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn data_folder_is_next_to_the_program() {
        let dir = data_dir().unwrap();
        assert_eq!(dir.file_name().unwrap(), DATA_DIR);
        assert_eq!(dir.parent(), std::env::current_exe().unwrap().parent());
    }
}
