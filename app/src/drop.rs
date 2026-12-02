//! Files dragged from Explorer onto the window.
//!
//! Slint (1.19) doesn't pass drops from other apps to its winit backend, so
//! the app listens to winit's own events through Slint's `unstable-winit-030`
//! hook. On Windows, winit registers an OLE drop target for the window and
//! reports a drag as one `HoveredFile` event per path when it enters, then
//! either `HoveredFileCancelled` (it left) or one `DroppedFile` per path.
//! `DragTracker` turns that sequence into the overlay's text and, on drop,
//! the list of paths to add.

use std::path::PathBuf;

/// What a drag event means for the window.
#[derive(Debug, PartialEq, Eq)]
pub enum DragUpdate {
    /// Show or update the overlay; `refused` when nothing in the drag can be
    /// added (mockup frame 11).
    Hover { heading: String, detail: String, refused: bool },
    /// Hide the overlay.
    Leave,
    /// A dropped path; the paths of one drop arrive one after another.
    Dropped(PathBuf),
}

#[derive(Default)]
pub struct DragTracker {
    hovered: Vec<PathBuf>,
    dropping: bool,
}

impl DragTracker {
    pub fn hovered(&mut self, path: PathBuf) -> DragUpdate {
        if self.dropping {
            // A new drag after a drop.
            self.hovered.clear();
            self.dropping = false;
        }
        self.hovered.push(path);
        let (heading, detail) = overlay_text(&self.hovered);
        DragUpdate::Hover { heading, detail, refused: refused(&self.hovered) }
    }

    pub fn cancelled(&mut self) -> DragUpdate {
        self.hovered.clear();
        self.dropping = false;
        DragUpdate::Leave
    }

    pub fn dropped(&mut self, path: PathBuf) -> DragUpdate {
        self.dropping = true;
        DragUpdate::Dropped(path)
    }
}

/// Whether nothing in the drag is an MKV file or a folder.
pub fn refused(paths: &[PathBuf]) -> bool {
    !paths.iter().any(|p| p.is_dir() || crate::files::is_mkv(p))
}

/// The overlay's two lines for the paths being dragged, as worded in the
/// mockup: "Add 2 files and 1 folder" / "Files in subfolders won't be added.",
/// or, with nothing that can be added, frame 11's "Can't add these files".
pub fn overlay_text(paths: &[PathBuf]) -> (String, String) {
    let folders = paths.iter().filter(|p| p.is_dir()).count();
    let files = paths.iter().filter(|p| !p.is_dir() && crate::files::is_mkv(p)).count();
    if files == 0 && folders == 0 {
        return ("Can't add these files".into(), "Only MKV files and folders can be added.".into());
    }
    let mut parts = Vec::new();
    if files > 0 {
        parts.push(count(files, "file", "files"));
    }
    if folders > 0 {
        parts.push(count(folders, "folder", "folders"));
    }
    let detail = if folders > 0 { "Files in subfolders won't be added." } else { "" };
    (format!("Add {}", parts.join(" and ")), detail.into())
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_wording() {
        let dir = std::env::temp_dir().join(format!("dts2truehd-drop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Season 1")).unwrap();
        std::fs::create_dir_all(dir.join("Season 2")).unwrap();
        for f in ["a.mkv", "b.MKV", "c.txt"] {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        let p = |s: &str| dir.join(s);

        let text = |paths: &[PathBuf]| overlay_text(paths);
        assert_eq!(
            text(&[p("a.mkv"), p("b.MKV"), p("Season 1")]),
            ("Add 2 files and 1 folder".into(), "Files in subfolders won't be added.".into())
        );
        assert_eq!(text(&[p("a.mkv")]), ("Add 1 file".into(), String::new()));
        assert_eq!(text(&[p("a.mkv"), p("c.txt")]), ("Add 1 file".into(), String::new()));
        assert_eq!(
            text(&[p("Season 1"), p("Season 2")]),
            ("Add 2 folders".into(), "Files in subfolders won't be added.".into())
        );
        assert_eq!(
            text(&[p("c.txt")]),
            ("Can't add these files".into(), "Only MKV files and folders can be added.".into())
        );
        assert!(refused(&[p("c.txt")]) && !refused(&[p("c.txt"), p("a.mkv")]));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn event_sequence() {
        let mut t = DragTracker::default();
        assert!(matches!(t.hovered("x.mkv".into()), DragUpdate::Hover { .. }));
        assert_eq!(t.cancelled(), DragUpdate::Leave);
        t.hovered("x.mkv".into());
        let DragUpdate::Hover { heading, .. } = t.hovered("y.mkv".into()) else { panic!() };
        assert_eq!(heading, "Add 2 files");
        assert_eq!(t.dropped("x.mkv".into()), DragUpdate::Dropped("x.mkv".into()));
        assert_eq!(t.dropped("y.mkv".into()), DragUpdate::Dropped("y.mkv".into()));
        // The next drag starts counting afresh.
        let DragUpdate::Hover { heading, .. } = t.hovered("z.mkv".into()) else { panic!() };
        assert_eq!(heading, "Add 1 file");
    }
}
