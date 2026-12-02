//! DTS2TrueHD: adds Dolby TrueHD or FLAC tracks to MKV files.
//!
//! Step A1 of docs/APP-PLAN.md: the window of the approved mockup, the file
//! list, Add files… / Add folder…, drag and drop from Explorer, light and dark
//! with the Windows accent colour, About with About Slint, and portable
//! settings next to the program. Step B2: each file is read by the
//! conversion engine (`app-core`) in the background, the file list shows its
//! columns and status, and the Audio tracks pane sets up its job
//! (`editor.rs`). Start and the queue come with step B3.

// A window app: no console window behind it.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod demo;
mod drop;
mod editor;
mod files;
mod portable;
mod probing;
mod startup_check;

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use app_core::{Target, Tools};
use editor::{Probe, RowRef, StatusKind};

use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

slint::include_modules!();

/// Slint renderer used unless `SLINT_BACKEND` asks for another one; chosen by
/// measurement in step A1 (docs/research/app-a1-skeleton.md).
pub const DEFAULT_RENDERER: &str = "skia";

struct State {
    list: files::FileList,
    rows: Rc<VecModel<FileRow>>,
    tracks: Rc<VecModel<TrackRow>>,
    /// The bundled ffprobe and mkvmerge, or why they can't be found.
    tools: Arc<Result<Tools, app_core::Error>>,
    prober: probing::Prober,
    drag: drop::DragTracker,
    /// Paths of the drop in progress; winit reports them one by one.
    dropped: Vec<PathBuf>,
    settings: portable::Settings,
    data_dir: Option<PathBuf>,
    about: Option<AboutWindow>,
}

struct Args {
    paths: Vec<PathBuf>,
    startup_check: Option<PathBuf>,
    /// Startup check only: draw this theme instead of the Windows one.
    theme: Option<String>,
    /// Startup check only: show the paths as dragged over the window.
    drag: bool,
    /// Startup check only: the mockup's files of this screen.
    screen: Option<demo::Screen>,
    /// Startup check only: add every new track the first audio track offers.
    add_tracks: bool,
}

fn parse_args() -> Args {
    let mut args =
        Args { paths: Vec::new(), startup_check: None, theme: None, drag: false, screen: None, add_tracks: false };
    let mut it = std::env::args_os().skip(1);
    while let Some(a) = it.next() {
        if a == "--startup-check" {
            args.startup_check = it.next().map(PathBuf::from);
        } else if a == "--theme" {
            args.theme = it.next().map(|t| t.to_string_lossy().into_owned());
        } else if a == "--drag" {
            args.drag = true;
        } else if a == "--screen" {
            args.screen = it.next().and_then(|s| demo::Screen::parse(&s.to_string_lossy()));
        } else if a == "--add-tracks" {
            args.add_tracks = true;
        } else {
            // Files dropped on the program's icon or sent with "Open with".
            args.paths.push(PathBuf::from(a));
        }
    }
    args
}

/// The renderer in use: `SLINT_BACKEND` (for example `winit-femtovg`) if set,
/// otherwise winit with [`DEFAULT_RENDERER`]. Skia falls back on its own from
/// GPU to software drawing when a PC has no usable graphics driver.
fn select_backend() -> Result<String, slint::PlatformError> {
    match std::env::var("SLINT_BACKEND") {
        Ok(name) if !name.is_empty() => {
            slint::BackendSelector::new().select()?;
            Ok(name)
        }
        _ => {
            slint::BackendSelector::new()
                .backend_name("winit".into())
                .renderer_name(DEFAULT_RENDERER.into())
                .select()?;
            Ok(format!("winit-{DEFAULT_RENDERER}"))
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let started = Instant::now();
    let args = parse_args();
    let renderer = select_backend()?;

    let app = AppWindow::new()?;
    let data_dir = portable::data_dir();
    let settings = data_dir.as_deref().map(portable::Settings::load).unwrap_or_default();
    if let Some(size) = settings.window.filter(|_| args.startup_check.is_none()) {
        app.window().set_size(slint::LogicalSize::new(size.width.max(760.0), size.height.max(420.0)));
        if size.maximized {
            app.window().set_maximized(true);
        }
    }

    let state = new_state(&app, Tools::find(), settings, data_dir);
    wire(&app, &state);
    wire_close(&app, &state);

    if args.startup_check.is_some() && args.drag {
        let mut s = state.borrow_mut();
        for p in &args.paths {
            if let drop::DragUpdate::Hover { heading, detail } = s.drag.hovered(p.clone()) {
                app.set_drag_heading(heading.into());
                app.set_drag_detail(detail.into());
                app.set_drag_active(true);
            }
        }
    } else if let Some(screen) = args.screen {
        demo::fill(&mut state.borrow_mut().list, screen);
    } else {
        add_paths(&app, &state, &args.paths);
    }
    refresh(&app, &state.borrow());

    if let Some(out) = args.startup_check {
        match args.theme.as_deref() {
            Some("dark") => app.global::<Palette>().set_color_scheme(slint::language::ColorScheme::Dark),
            Some("light") => app.global::<Palette>().set_color_scheme(slint::language::ColorScheme::Light),
            _ => {}
        }
        let (weak, st) = (app.as_weak(), state.clone());
        let add_tracks = Cell::new(args.add_tracks);
        let ready = move || {
            let reading = st.borrow().list.entries().iter().any(|e| matches!(e.probe, Probe::Reading));
            if !reading && add_tracks.replace(false) {
                if let Some(app) = weak.upgrade() {
                    add_offered_tracks(&app, &st);
                }
                return false;
            }
            !reading
        };
        startup_check::arm(&app, started, out, renderer, Box::new(ready));
    }
    app.run()
}

/// The app's state, with the window's lists attached to it.
fn new_state(
    app: &AppWindow,
    tools: Result<Tools, app_core::Error>,
    settings: portable::Settings,
    data_dir: Option<PathBuf>,
) -> Rc<RefCell<State>> {
    let rows = Rc::new(VecModel::<FileRow>::default());
    app.set_files(ModelRc::from(rows.clone()));
    let tracks = Rc::new(VecModel::<TrackRow>::default());
    app.set_tracks(ModelRc::from(tracks.clone()));
    Rc::new(RefCell::new(State {
        list: files::FileList::default(),
        rows,
        tracks,
        tools: Arc::new(tools),
        prober: probing::Prober::default(),
        drag: drop::DragTracker::default(),
        dropped: Vec::new(),
        settings,
        data_dir,
        about: None,
    }))
}

/// Copies the file list and the selected file's tracks into the window.
fn refresh(app: &AppWindow, state: &State) {
    let entries = state.list.entries();
    let rows: Vec<FileRow> = entries.iter().map(row_of).collect();
    let same_files =
        state.rows.row_count() == rows.len() && state.rows.iter().zip(&rows).all(|(old, new)| old.path == new.path);
    if same_files {
        // Update rows in place, so the list keeps its scroll position.
        for (i, row) in rows.into_iter().enumerate() {
            if state.rows.row_data(i).as_ref() != Some(&row) {
                state.rows.set_row_data(i, row);
            }
        }
    } else {
        state.rows.set_vec(rows);
    }
    app.set_selected_count(state.list.selected_count() as i32);
    let ready = entries.iter().filter(|e| e.setup().is_some_and(|s| !s.plan.new_tracks.is_empty())).count();
    app.set_status_left(match (entries.len(), ready) {
        (0, _) => "No files".into(),
        (1, _) => "1 file".into(),
        (n, 0) => format!("{n} files").into(),
        (n, r) => format!("{n} files · {r} ready").into(),
    });
    refresh_editor(app, state);
}

/// The Audio tracks pane: shown for the selected file once it's been read.
fn refresh_editor(app: &AppWindow, state: &State) {
    let current = state.list.current().and_then(|i| state.list.entries()[i].setup());
    let Some(setup) = current else {
        app.set_editor_visible(false);
        state.tracks.set_vec(Vec::new());
        return;
    };
    let rows: Vec<TrackRow> = setup.rows().iter().map(track_row_of).collect();
    if state.tracks.row_count() == rows.len() {
        for (i, row) in rows.into_iter().enumerate() {
            if state.tracks.row_data(i).as_ref() != Some(&row) {
                state.tracks.set_row_data(i, row);
            }
        }
    } else {
        state.tracks.set_vec(rows);
    }
    app.set_editor_path(setup.info.path.to_string_lossy().as_ref().into());
    app.set_copied(setup.copied_line().into());
    app.set_destination(setup.plan.destination.to_string_lossy().as_ref().into());
    app.set_editor_visible(true);
}

fn row_of(e: &files::Entry) -> FileRow {
    let c = editor::file_columns(&e.probe);
    FileRow {
        name: e.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default().into(),
        path: e.path.to_string_lossy().as_ref().into(),
        size: files::format_size(e.size).into(),
        duration: c.duration.into(),
        audio: c.audio.into(),
        new_tracks: c.new_tracks.into(),
        status: c.status.into(),
        detail: c.detail.into(),
        status_kind: match c.status_kind {
            StatusKind::Normal => 0,
            StatusKind::Quiet => 1,
            StatusKind::Problem => 2,
        },
        selected: e.selected,
    }
}

fn track_row_of(t: &editor::TrackView) -> TrackRow {
    let (is_new, key) = match t.row {
        RowRef::Source(id) => (false, id as i32),
        RowRef::New(i) => (true, i as i32),
    };
    TrackRow {
        is_new,
        key,
        number: t.number.as_str().into(),
        codec: t.codec.as_str().into(),
        format: t.format.as_str().into(),
        language: t.language.as_str().into(),
        name: t.name.as_str().into(),
        is_default: t.is_default,
        flac_enabled: t.add_flac.enabled,
        flac_tip: t.add_flac.tip.as_str().into(),
        truehd_enabled: t.add_truehd.enabled,
        truehd_tip: t.add_truehd.tip.as_str().into(),
    }
}

fn add_paths(app: &AppWindow, state: &Rc<RefCell<State>>, paths: &[PathBuf]) {
    if paths.is_empty() {
        return;
    }
    let mut s = state.borrow_mut();
    let added = s.list.add(paths);
    refresh(app, &s);
    let tools = s.tools.clone();
    s.prober.read(added, tools);
}

/// A file has been read: show its tracks (if it's still in the list).
fn probed(app: &AppWindow, state: &Rc<RefCell<State>>, path: &Path, probe: Probe) {
    let mut s = state.borrow_mut();
    if let Some(entry) = s.list.find_mut(path) {
        entry.probe = probe;
        refresh(app, &s);
    }
}

/// Runs `f` on the selected file's setup, then shows the result.
fn edit_current(app: &AppWindow, state: &Rc<RefCell<State>>, refresh_after: bool, f: impl FnOnce(&mut editor::Setup)) {
    let mut s = state.borrow_mut();
    let Some(i) = s.list.current() else { return };
    let Some(setup) = s.list.get_mut(i).and_then(files::Entry::setup_mut) else { return };
    f(setup);
    if refresh_after {
        refresh(app, &s);
    }
}

/// Startup check `--add-tracks`: every new track the first audio track of
/// each file offers.
fn add_offered_tracks(app: &AppWindow, state: &Rc<RefCell<State>>) {
    let mut s = state.borrow_mut();
    let count = s.list.entries().len();
    for i in 0..count {
        if let Some(setup) = s.list.get_mut(i).and_then(files::Entry::setup_mut) {
            let first = setup.info.audio_tracks().next().map(|t| t.id);
            if let Some(id) = first {
                setup.add(id, Target::Flac);
                setup.add(id, Target::TrueHd);
            }
        }
    }
    refresh(app, &s);
}

fn wire(app: &AppWindow, state: &Rc<RefCell<State>>) {
    probing::set_receiver(app, state);
    wire_toolbar(app, state);
    wire_drop(app, state);
    wire_editor(app, state);
}

/// The Audio tracks pane's buttons, radio buttons and text boxes.
fn wire_editor(app: &AppWindow, state: &Rc<RefCell<State>>) {
    let (weak, st) = (app.as_weak(), state.clone());
    app.on_add_track(move |source, target| {
        let Some(app) = weak.upgrade() else { return };
        let target = if target == 1 { Target::TrueHd } else { Target::Flac };
        edit_current(&app, &st, true, |s| {
            s.add(source.max(0) as u32, target);
        });
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_remove_track(move |index| {
        let Some(app) = weak.upgrade() else { return };
        edit_current(&app, &st, true, |s| s.remove(index.max(0) as usize));
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_set_default(move |row| {
        let Some(app) = weak.upgrade() else { return };
        edit_current(&app, &st, true, |s| {
            if let Some(view) = s.rows().get(row.max(0) as usize) {
                s.set_default(view.row);
            }
        });
    });

    // Typing changes only the plan: rebuilding the rows would take the
    // focus away from the text box.
    let (weak, st) = (app.as_weak(), state.clone());
    app.on_rename_track(move |index, name| {
        let Some(app) = weak.upgrade() else { return };
        edit_current(&app, &st, false, |s| s.rename(index.max(0) as usize, &name));
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_destination_edited(move |text| {
        let Some(app) = weak.upgrade() else { return };
        edit_current(&app, &st, false, |s| s.set_destination(&text));
        // Keep the property in step with the box, so showing another file
        // with the same destination still updates it.
        app.set_destination(text);
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_browse_destination(move || {
        let Some(app) = weak.upgrade() else { return };
        let current = {
            let s = st.borrow();
            s.list.current().and_then(|i| Some((i, s.list.entries()[i].setup()?.plan.destination.clone())))
        };
        let Some((index, destination)) = current else { return };
        let mut dialog = rfd::AsyncFileDialog::new()
            .set_title("Destination")
            .add_filter("MKV files", &["mkv"])
            .set_parent(&app.window().window_handle());
        if let Some(dir) = destination.parent().filter(|d| d.is_dir()) {
            dialog = dialog.set_directory(dir);
        }
        if let Some(name) = destination.file_name() {
            dialog = dialog.set_file_name(name.to_string_lossy());
        }
        let (weak, st) = (weak.clone(), st.clone());
        let _ = slint::spawn_local(async move {
            let Some(picked) = dialog.save_file().await else { return };
            let mut path = picked.path().to_path_buf();
            if !files::is_mkv(&path) {
                path.as_mut_os_string().push(".mkv");
            }
            let Some(app) = weak.upgrade() else { return };
            let mut s = st.borrow_mut();
            // The same file is still the one shown, or the choice is dropped.
            if s.list.current() != Some(index) {
                return;
            }
            if let Some(setup) = s.list.get_mut(index).and_then(files::Entry::setup_mut) {
                setup.set_destination(&path.to_string_lossy());
            }
            refresh(&app, &s);
        });
    });
}

fn wire_toolbar(app: &AppWindow, state: &Rc<RefCell<State>>) {
    let (weak, st) = (app.as_weak(), state.clone());
    app.on_add_files(move || {
        let (weak, st) = (weak.clone(), st.clone());
        let Some(app) = weak.upgrade() else { return };
        let mut dialog =
            rfd::AsyncFileDialog::new().add_filter("MKV files", &["mkv"]).set_parent(&app.window().window_handle());
        if let Some(dir) = st.borrow().settings.last_folder.clone() {
            dialog = dialog.set_directory(dir);
        }
        let _ = slint::spawn_local(async move {
            let Some(picked) = dialog.pick_files().await else { return };
            let paths: Vec<PathBuf> = picked.iter().map(|f| f.path().to_path_buf()).collect();
            let Some(app) = weak.upgrade() else { return };
            if let Some(dir) = paths.first().and_then(|p| p.parent()) {
                remember_folder(&st, dir.to_path_buf());
            }
            add_paths(&app, &st, &paths);
        });
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_add_folder(move || {
        let (weak, st) = (weak.clone(), st.clone());
        let Some(app) = weak.upgrade() else { return };
        let mut dialog = rfd::AsyncFileDialog::new().set_parent(&app.window().window_handle());
        if let Some(dir) = st.borrow().settings.last_folder.clone() {
            dialog = dialog.set_directory(dir);
        }
        let _ = slint::spawn_local(async move {
            let Some(picked) = dialog.pick_folders().await else { return };
            let paths: Vec<PathBuf> = picked.iter().map(|f| f.path().to_path_buf()).collect();
            let Some(app) = weak.upgrade() else { return };
            if let Some(dir) = paths.first() {
                remember_folder(&st, dir.parent().unwrap_or(dir).to_path_buf());
            }
            add_paths(&app, &st, &paths);
        });
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_row_pressed(move |index, ctrl, shift| {
        let Some(app) = weak.upgrade() else { return };
        let mut s = st.borrow_mut();
        s.list.press(index.max(0) as usize, ctrl, shift);
        refresh(&app, &s);
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_select_all(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut s = st.borrow_mut();
        s.list.select_all();
        refresh(&app, &s);
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_remove_selected(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut s = st.borrow_mut();
        s.list.remove_selected();
        refresh(&app, &s);
    });

    let st = state.clone();
    app.on_show_about(move || {
        let mut s = st.borrow_mut();
        if s.about.is_none() {
            let Ok(about) = AboutWindow::new() else { return };
            about.set_version(env!("CARGO_PKG_VERSION").into());
            let weak = about.as_weak();
            about.on_ok_clicked(move || {
                if let Some(a) = weak.upgrade() {
                    let _ = a.hide();
                }
            });
            s.about = Some(about);
        }
        if let Some(about) = &s.about {
            let _ = about.show();
        }
    });
}

fn remember_folder(state: &Rc<RefCell<State>>, dir: PathBuf) {
    state.borrow_mut().settings.last_folder = Some(dir);
}

/// Explorer drag and drop through Slint's winit hook (see `drop.rs`).
fn wire_drop(app: &AppWindow, state: &Rc<RefCell<State>>) {
    let (weak, st) = (app.as_weak(), state.clone());
    app.window().on_winit_window_event(move |_window, event| {
        let update = {
            let mut s = st.borrow_mut();
            match event {
                winit::event::WindowEvent::HoveredFile(path) => s.drag.hovered(path.clone()),
                winit::event::WindowEvent::HoveredFileCancelled => s.drag.cancelled(),
                winit::event::WindowEvent::DroppedFile(path) => s.drag.dropped(path.clone()),
                _ => return EventResult::Propagate,
            }
        };
        let Some(app) = weak.upgrade() else { return EventResult::Propagate };
        match update {
            drop::DragUpdate::Hover { heading, detail } => {
                app.set_drag_heading(heading.into());
                app.set_drag_detail(detail.into());
                app.set_drag_active(true);
            }
            drop::DragUpdate::Leave => app.set_drag_active(false),
            drop::DragUpdate::Dropped(path) => {
                app.set_drag_active(false);
                let first = {
                    let mut s = st.borrow_mut();
                    s.dropped.push(path);
                    s.dropped.len() == 1
                };
                if first {
                    // winit reports every path of the drop before it returns to
                    // the event loop; add them together once it does.
                    let (weak, st) = (weak.clone(), st.clone());
                    slint::Timer::single_shot(Duration::ZERO, move || {
                        let Some(app) = weak.upgrade() else { return };
                        let paths = std::mem::take(&mut st.borrow_mut().dropped);
                        add_paths(&app, &st, &paths);
                    });
                }
            }
        }
        EventResult::Propagate
    });
}

/// Saves the window size and closes the About window with the main window.
fn wire_close(app: &AppWindow, state: &Rc<RefCell<State>>) {
    let (weak, st) = (app.as_weak(), state.clone());
    app.window().on_close_requested(move || {
        let mut s = st.borrow_mut();
        if let Some(app) = weak.upgrade() {
            let w = app.window();
            let maximized = w.is_maximized();
            let size = w.size().to_logical(w.scale_factor());
            let previous = s.settings.window;
            s.settings.window = Some(match (maximized, previous) {
                // Keep the size the window goes back to when it's restored.
                (true, Some(p)) => portable::WindowSize { maximized: true, ..p },
                _ => portable::WindowSize { width: size.width, height: size.height, maximized },
            });
        }
        if let Some(dir) = s.data_dir.clone() {
            // A folder the program can't write to (for example under Program
            // Files) only means the settings aren't kept.
            let _ = s.settings.save(&dir);
        }
        if let Some(about) = s.about.take() {
            let _ = about.hide();
        }
        let _ = slint::quit_event_loop();
        slint::CloseRequestResponse::HideWindow
    });
}

/// The Audio tracks pane driven through the window, as a user would: Slint's
/// testing backend clicks the buttons and types into the boxes, and the test
/// checks both what the window shows and the job it sets up.
#[cfg(test)]
mod ui_tests {
    use super::*;
    use i_slint_backend_testing::ElementHandle;
    use slint::platform::PointerEventButton;

    /// The controls labelled `label` (a button's own text is labelled too).
    fn find(app: &AppWindow, label: &str) -> Vec<ElementHandle> {
        ElementHandle::find_by_accessible_label(app, label)
            .filter(|e| e.accessible_role() != Some(i_slint_backend_testing::AccessibleRole::Text))
            .collect()
    }

    /// What the event loop does between two events: runs `changed` handlers
    /// (the text boxes copy new values in through them).
    fn settle() {
        slint::platform::update_timers_and_animations();
    }

    fn press_row(app: &AppWindow, row: i32, ctrl: bool) {
        app.invoke_row_pressed(row, ctrl, false);
        settle();
    }

    fn click(app: &AppWindow, label: &str, nth: usize) {
        let all = find(app, label);
        let e = all.get(nth).unwrap_or_else(|| panic!("no {nth}. element \"{label}\" (found {})", all.len()));
        e.mock_single_click(PointerEventButton::Left);
        settle();
    }

    fn codecs(app: &AppWindow) -> Vec<String> {
        app.get_tracks().iter().map(|r| r.codec.to_string()).collect()
    }

    fn plan(state: &Rc<RefCell<State>>, file: usize) -> app_core::Plan {
        state.borrow().list.entries()[file].setup().unwrap().plan.clone()
    }

    #[test]
    fn track_editor() {
        i_slint_backend_testing::init_integration_test_with_system_time();
        let app = AppWindow::new().unwrap();
        app.window().set_size(slint::LogicalSize::new(1280.0, 768.0));
        app.show().unwrap();
        let missing = Err(app_core::Error::ToolMissing("ffprobe".into()));
        let state = new_state(&app, missing, portable::Settings::default(), None);
        wire(&app, &state);
        demo::fill(&mut state.borrow_mut().list, demo::Screen::Setup);
        refresh(&app, &state.borrow());

        // The first file is selected and shown; it already gets a FLAC copy.
        assert!(app.get_editor_visible());
        assert_eq!(codecs(&app), ["DTS-HD MA 7.1", "FLAC 7.1", "DTS-HD HRA 6.1", "AC-3 2.0"]);
        assert_eq!(app.get_status_left(), "12 files · 6 ready");
        assert_eq!(app.get_copied(), "Video, subtitles, chapters and attachments are copied over unchanged.");

        // Add TrueHD on the first track: a new row right after the FLAC copy.
        let add_truehd = find(&app, "Add TrueHD");
        assert_eq!(add_truehd.len(), 3);
        // AC-3: off, and the tooltip says why.
        assert_eq!(add_truehd[2].accessible_enabled(), Some(false));
        assert!(add_truehd[2].accessible_description().unwrap().contains("plays on the soundbar"));
        click(&app, "Add TrueHD", 0);
        assert_eq!(codecs(&app), ["DTS-HD MA 7.1", "FLAC 7.1", "TrueHD 7.1", "DTS-HD HRA 6.1", "AC-3 2.0"]);
        assert_eq!(app.get_files().row_data(0).unwrap().new_tracks, "FLAC 7.1, TrueHD 7.1");
        // Both copies taken: the first row's buttons are off.
        assert_eq!(find(&app, "Add TrueHD")[0].accessible_enabled(), Some(false));
        assert_eq!(find(&app, "Add FLAC")[0].accessible_enabled(), Some(false));

        // Make the TrueHD track the default.
        click(&app, "Make TrueHD 7.1 the default track", 0);
        assert_eq!(plan(&state, 0).default_audio, app_core::DefaultAudio::New(1));
        let defaults: Vec<bool> = app.get_tracks().iter().map(|r| r.is_default).collect();
        assert_eq!(defaults, [false, false, true, false, false]);

        // Rename it.
        let name = find(&app, "Track name of the new TrueHD 7.1 track");
        assert_eq!(name.len(), 1);
        assert_eq!(name[0].accessible_value().unwrap(), "TrueHD 7.1");
        name[0].set_accessible_value("TrueHD 7.1 (from DTS-HD MA)");
        assert_eq!(plan(&state, 0).new_tracks[1].name, "TrueHD 7.1 (from DTS-HD MA)");

        // Remove the FLAC copy: the TrueHD track keeps its name and stays the default.
        click(&app, "Remove the new FLAC 7.1 track", 0);
        let p = plan(&state, 0);
        assert_eq!(p.new_tracks.len(), 1);
        assert_eq!(p.new_tracks[0].name, "TrueHD 7.1 (from DTS-HD MA)");
        assert_eq!(p.default_audio, app_core::DefaultAudio::New(0));
        assert_eq!(
            find(&app, "Track name of the new TrueHD 7.1 track")[0].accessible_value().unwrap(),
            "TrueHD 7.1 (from DTS-HD MA)"
        );

        // Destination.
        let dest = find(&app, "Destination");
        assert_eq!(dest.len(), 1);
        assert_eq!(dest[0].accessible_value().unwrap(), r"D:\Movies\Sicario (2015)\Sicario (2015) (DTS2TrueHD).mkv");
        dest[0].set_accessible_value(r"E:\New\Sicario.mkv");
        assert_eq!(plan(&state, 0).destination, Path::new(r"E:\New\Sicario.mkv"));

        // Another file shows its own tracks and destination; back again keeps the edits.
        press_row(&app, 6, false);
        assert_eq!(codecs(&app), ["DTS-HD MA 7.1", "DTS-HD HRA 6.1", "AC-3 2.0"]);
        assert_eq!(app.get_files().row_data(6).unwrap().status, "No changes");
        assert!(find(&app, "Destination")[0].accessible_value().unwrap().contains("No Country for Old Men"));
        click(&app, "Add FLAC", 1);
        assert_eq!(app.get_files().row_data(6).unwrap().status, "Ready");
        assert_eq!(app.get_status_left(), "12 files · 7 ready");
        press_row(&app, 0, false);
        assert_eq!(find(&app, "Destination")[0].accessible_value().unwrap(), r"E:\New\Sicario.mkv");

        // Two files selected: no pane.
        press_row(&app, 1, true);
        assert!(!app.get_editor_visible());
    }

    #[test]
    fn files_that_cant_be_read() {
        let missing: Result<Tools, app_core::Error> = Err(app_core::Error::ToolMissing("ffprobe".into()));
        match probing::read(&missing, Path::new("x.mkv")) {
            Probe::Failed(why) => assert!(why.starts_with("Can't find ffprobe."), "{why}"),
            other => panic!("{other:?}"),
        }
    }
}
