//! DTS2TrueHD: adds Dolby TrueHD or FLAC tracks to MKV files.
//!
//! Step A1 of docs/APP-PLAN.md: the window of the approved mockup, the file
//! list, Add files… / Add folder…, drag and drop from Explorer, light and dark
//! with the Windows accent colour, About with About Slint, and portable
//! settings next to the program. The conversion engine comes with step A3.

// A window app: no console window behind it.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod drop;
mod files;
mod portable;
mod startup_check;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

slint::include_modules!();

/// Slint renderer used unless `SLINT_BACKEND` asks for another one; chosen by
/// measurement in step A1 (docs/research/app-a1-skeleton.md).
pub const DEFAULT_RENDERER: &str = "skia";

struct State {
    list: files::FileList,
    rows: Rc<VecModel<FileRow>>,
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
}

fn parse_args() -> Args {
    let mut args = Args { paths: Vec::new(), startup_check: None, theme: None, drag: false };
    let mut it = std::env::args_os().skip(1);
    while let Some(a) = it.next() {
        if a == "--startup-check" {
            args.startup_check = it.next().map(PathBuf::from);
        } else if a == "--theme" {
            args.theme = it.next().map(|t| t.to_string_lossy().into_owned());
        } else if a == "--drag" {
            args.drag = true;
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
    let rows = Rc::new(VecModel::<FileRow>::default());
    app.set_files(ModelRc::from(rows.clone()));

    if let Some(size) = settings.window.filter(|_| args.startup_check.is_none()) {
        app.window().set_size(slint::LogicalSize::new(size.width.max(760.0), size.height.max(420.0)));
        if size.maximized {
            app.window().set_maximized(true);
        }
    }

    let state = Rc::new(RefCell::new(State {
        list: files::FileList::default(),
        rows,
        drag: drop::DragTracker::default(),
        dropped: Vec::new(),
        settings,
        data_dir,
        about: None,
    }));

    wire_toolbar(&app, &state);
    wire_drop(&app, &state);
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
        startup_check::arm(&app, started, out, renderer);
    }
    app.run()
}

/// Copies the file list into the window.
fn refresh(app: &AppWindow, state: &State) {
    let entries = state.list.entries();
    let same_files = state.rows.row_count() == entries.len()
        && state.rows.iter().zip(entries).all(|(row, e)| row.path == e.path.to_string_lossy().as_ref());
    if same_files {
        // Only the selection changed: update rows in place, so the list keeps its scroll position.
        for (i, e) in entries.iter().enumerate() {
            let mut row = state.rows.row_data(i).unwrap();
            if row.selected != e.selected {
                row.selected = e.selected;
                state.rows.set_row_data(i, row);
            }
        }
    } else {
        state.rows.set_vec(entries.iter().map(row_of).collect::<Vec<_>>());
    }
    app.set_selected_count(state.list.selected_count() as i32);
    app.set_status_left(match entries.len() {
        0 => "No files".into(),
        1 => "1 file".into(),
        n => format!("{n} files").into(),
    });
}

fn row_of(e: &files::Entry) -> FileRow {
    FileRow {
        name: e.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default().into(),
        path: e.path.to_string_lossy().as_ref().into(),
        size: files::format_size(e.size).into(),
        selected: e.selected,
    }
}

fn add_paths(app: &AppWindow, state: &Rc<RefCell<State>>, paths: &[PathBuf]) {
    if paths.is_empty() {
        return;
    }
    let mut s = state.borrow_mut();
    s.list.add(paths);
    refresh(app, &s);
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
