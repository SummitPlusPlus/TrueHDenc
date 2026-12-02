//! The file list: which paths become entries, in what order, and selection.
//!
//! Dropped or picked paths are files or folders. A folder adds the MKV files
//! directly inside it, not those in subfolders (the drop overlay says so).
//! A file that is already in the list isn't added twice.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use crate::editor::{Probe, Setup};
use crate::queue::Run;

/// One MKV file in the list.
#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub size: u64,
    pub selected: bool,
    /// What the engine read from the file, and its setup.
    pub probe: Probe,
    /// Its place in the queue (step B3).
    pub run: Run,
    /// Part of the queue's current or last run ("Encoding file 3 of 10").
    pub in_run: bool,
}

impl Entry {
    pub fn new(path: PathBuf, size: u64) -> Entry {
        Entry { path, size, selected: false, probe: Probe::Reading, run: Run::Idle, in_run: false }
    }

    /// The setup, once the file has been read.
    pub fn setup(&self) -> Option<&Setup> {
        match &self.probe {
            Probe::Ready(s) => Some(s),
            _ => None,
        }
    }

    pub fn setup_mut(&mut self) -> Option<&mut Setup> {
        match &mut self.probe {
            Probe::Ready(s) => Some(s),
            _ => None,
        }
    }
}

/// True for a path whose extension is `.mkv` in any case.
pub fn is_mkv(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("mkv"))
}

/// The MKV files a set of dropped or picked paths stands for, in the order
/// given; a folder's files are sorted the way Explorer sorts names.
pub fn expand(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for path in paths {
        if path.is_dir() {
            let mut inside: Vec<PathBuf> = match std::fs::read_dir(path) {
                Ok(dir) => dir.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.is_file() && is_mkv(p)).collect(),
                Err(_) => Vec::new(),
            };
            inside.sort_by(|a, b| natural_cmp(&file_name(a), &file_name(b)));
            out.extend(inside);
        } else if is_mkv(path) && path.is_file() {
            out.push(path.clone());
        }
    }
    out
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Name order as Explorer shows it: case-insensitive, runs of digits compared
/// as numbers ("Part 2" before "Part 10").
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let na: String = std::iter::from_fn(|| a.next_if(char::is_ascii_digit)).collect();
                let nb: String = std::iter::from_fn(|| b.next_if(char::is_ascii_digit)).collect();
                let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
                let ord = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb)).then_with(|| nb.len().cmp(&na.len()));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(x), Some(y)) => {
                let ord = x.to_lowercase().cmp(y.to_lowercase());
                if ord != Ordering::Equal {
                    return ord;
                }
                a.next();
                b.next();
            }
        }
    }
}

/// Key under which two spellings of the same file compare equal: absolute,
/// and case-insensitive as Windows file names are.
fn same_file_key(path: &Path) -> String {
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let s = abs.to_string_lossy();
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s.into_owned()
    }
}

/// The list shown in the window.
#[derive(Default, Debug)]
pub struct FileList {
    entries: Vec<Entry>,
    /// Row a Shift+click range starts from.
    anchor: Option<usize>,
}

impl FileList {
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Adds the MKV files the paths stand for; returns the new ones, which
    /// still have to be read. If no file was selected, the first new one is.
    pub fn add(&mut self, paths: &[PathBuf]) -> Vec<PathBuf> {
        let first = self.entries.len();
        let mut added = Vec::new();
        for path in expand(paths) {
            let key = same_file_key(&path);
            if self.entries.iter().any(|e| same_file_key(&e.path) == key) {
                continue;
            }
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            self.entries.push(Entry::new(path.clone(), size));
            added.push(path);
        }
        if !added.is_empty() && self.selected_count() == 0 {
            self.press(first, false, false);
        }
        added
    }

    /// Adds an entry as it is (the startup check's sample files).
    pub fn push(&mut self, entry: Entry) {
        self.entries.push(entry);
    }

    /// The entry for `path`, if it is still in the list.
    pub fn find_mut(&mut self, path: &Path) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|e| e.path == path)
    }

    /// The file the Audio tracks pane shows: the selected one, when exactly
    /// one is selected.
    pub fn current(&self) -> Option<usize> {
        let mut selected = self.entries.iter().enumerate().filter(|(_, e)| e.selected);
        match (selected.next(), selected.next()) {
            (Some((i, _)), None) => Some(i),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut Entry> {
        self.entries.get_mut(index)
    }

    pub fn selected_count(&self) -> usize {
        self.entries.iter().filter(|e| e.selected).count()
    }

    /// A click on a row, as in Explorer: alone it selects only that row, with
    /// Ctrl it toggles the row, with Shift it selects the range from the last
    /// clicked row.
    pub fn press(&mut self, index: usize, ctrl: bool, shift: bool) {
        if index >= self.entries.len() {
            return;
        }
        match (ctrl, shift, self.anchor) {
            (_, true, Some(anchor)) if anchor < self.entries.len() => {
                let (lo, hi) = (anchor.min(index), anchor.max(index));
                for (i, e) in self.entries.iter_mut().enumerate() {
                    let in_range = (lo..=hi).contains(&i);
                    e.selected = in_range || (ctrl && e.selected);
                }
            }
            (true, _, _) => {
                self.entries[index].selected = !self.entries[index].selected;
                self.anchor = Some(index);
            }
            _ => {
                for (i, e) in self.entries.iter_mut().enumerate() {
                    e.selected = i == index;
                }
                self.anchor = Some(index);
            }
        }
    }

    pub fn select_all(&mut self) {
        for e in &mut self.entries {
            e.selected = true;
        }
    }

    pub fn remove_selected(&mut self) {
        self.retain(|e| !e.selected);
    }

    /// Keeps the entries `keep` says yes to.
    pub fn retain(&mut self, keep: impl FnMut(&Entry) -> bool) {
        self.entries.retain(keep);
        self.anchor = None;
    }

    pub fn find(&self, path: &Path) -> Option<usize> {
        self.entries.iter().position(|e| e.path == path)
    }
}

/// File size as Explorer's details view rounds it in the mockup: "58.4 GB".
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["bytes", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} bytes");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dts2truehd-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(path: &Path, bytes: usize) {
        std::fs::write(path, vec![0u8; bytes]).unwrap();
    }

    #[test]
    fn folders_add_their_own_mkv_files_only() {
        let dir = tmp("folders");
        touch(&dir.join("Part 10.mkv"), 1);
        touch(&dir.join("part 2.MKV"), 1);
        touch(&dir.join("notes.txt"), 1);
        touch(&dir.join("audio.mka"), 1);
        std::fs::create_dir(dir.join("Extras")).unwrap();
        touch(&dir.join("Extras").join("Making of.mkv"), 1);
        std::fs::create_dir(dir.join("Folder.mkv")).unwrap();

        let got: Vec<String> = expand(std::slice::from_ref(&dir)).iter().map(|p| file_name(p)).collect();
        assert_eq!(got, ["part 2.MKV", "Part 10.mkv"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn files_keep_their_order_and_are_not_added_twice() {
        let dir = tmp("twice");
        let (b, a) = (dir.join("b.mkv"), dir.join("a.mkv"));
        touch(&b, 2048);
        touch(&a, 1);
        touch(&dir.join("c.txt"), 1);

        let mut list = FileList::default();
        assert_eq!(list.add(&[b.clone(), a.clone(), dir.join("c.txt"), dir.join("missing.mkv")]).len(), 2);
        // The same files again, once on their own and once through their folder.
        assert_eq!(list.add(std::slice::from_ref(&a)).len(), 0);
        assert_eq!(list.add(std::slice::from_ref(&dir)).len(), 0);
        if cfg!(windows) {
            let upper = PathBuf::from(a.to_string_lossy().to_uppercase());
            assert_eq!(list.add(&[upper]).len(), 0);
        }
        let names: Vec<String> = list.entries().iter().map(|e| file_name(&e.path)).collect();
        assert_eq!(names, ["b.mkv", "a.mkv"]);
        assert_eq!(list.entries()[0].size, 2048);
        // The first file added to a list with no selection is selected.
        assert_eq!(list.current(), Some(0));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unicode_and_long_paths() {
        let dir = tmp("unicode");
        let deep = dir.join("Ä".repeat(60)).join("ß".repeat(60)).join("日本語".repeat(20)).join("x".repeat(80));
        std::fs::create_dir_all(&deep).unwrap();
        let file = deep.join("Amélie (2001) – 日本語.mkv");
        touch(&file, 3);
        assert!(file.as_os_str().len() > 260);
        let mut list = FileList::default();
        assert_eq!(list.add(std::slice::from_ref(&deep)).len(), 1);
        assert_eq!(list.entries()[0].path, file);
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn list_of(n: usize) -> FileList {
        FileList { entries: (0..n).map(|i| Entry::new(format!("{i}.mkv").into(), 0)).collect(), anchor: None }
    }

    fn selected(list: &FileList) -> Vec<usize> {
        list.entries().iter().enumerate().filter(|(_, e)| e.selected).map(|(i, _)| i).collect()
    }

    #[test]
    fn selection_works_like_explorer() {
        let mut list = list_of(6);
        list.press(1, false, false);
        assert_eq!(selected(&list), [1]);
        list.press(4, false, true);
        assert_eq!(selected(&list), [1, 2, 3, 4]);
        list.press(2, false, true);
        assert_eq!(selected(&list), [1, 2]);
        list.press(5, true, false);
        assert_eq!(selected(&list), [1, 2, 5]);
        list.press(1, true, false);
        assert_eq!(selected(&list), [2, 5]);
        list.press(0, false, false);
        assert_eq!(selected(&list), [0]);
        list.select_all();
        assert_eq!(list.selected_count(), 6);
        list.press(3, false, false);
        list.remove_selected();
        assert_eq!(list.entries().len(), 5);
        assert_eq!(list.selected_count(), 0);
        list.press(99, false, false);
        assert_eq!(list.selected_count(), 0);
    }

    #[test]
    fn natural_order() {
        let mut names = vec!["b", "Part 10", "part 2", "A", "Part 02", "Part 1b", "Part 1a"];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(names, ["A", "b", "Part 1a", "Part 1b", "Part 02", "part 2", "Part 10"]);
    }

    #[test]
    fn sizes() {
        assert_eq!(format_size(0), "0 bytes");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(58_400_000_000), "54.4 GB");
        assert_eq!(format_size(62_706_000_000), "58.4 GB");
        assert_eq!(format_size(150 * 1024 * 1024), "150 MB");
    }
}
