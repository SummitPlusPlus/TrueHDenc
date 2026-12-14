//! DTS2TrueHD: adds Dolby TrueHD or FLAC tracks to MKV files.
//!
//! Step A1 of docs/APP-PLAN.md: the window of the approved mockup, the file
//! list, Add files… / Add folder…, drag and drop from Explorer, light and dark
//! with the Windows accent colour, About with About Slint, and portable
//! settings next to the program. Step B2: each file is read by the
//! conversion engine (`app-core`) in the background, the file list shows its
//! columns and status, and the Audio tracks pane sets up its job
//! (`editor.rs`). Step B3: the queue (`queue.rs`, `runner.rs`): Start, Stop,
//! Retry failed, Clear completed, progress in the list, status bar, title
//! bar and taskbar, When done with its countdown, keeping the PC awake
//! (`system.rs`), Settings, Show log (`logs.rs`) and "Destination already
//! exists".

// A window app: no console window behind it.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod demo;
mod drop;
mod editor;
mod files;
mod logs;
mod portable;
mod probing;
mod queue;
mod runner;
mod startup_check;
mod system;

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use app_core::{Options, Target, Tools};
use editor::{Probe, RowRef, StatusKind};
use queue::{Conflict, Run, WhenDone};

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
    queue: QueueState,
    dialogs: Dialogs,
}

/// The queue's state beyond each file's own (`queue::Run`).
#[derive(Default)]
struct QueueState {
    active: Option<Active>,
    /// When the last run ended ("8:42") and whether it was stopped.
    last: Option<(String, bool)>,
    when_done: WhenDone,
    taskbar: system::Taskbar,
    /// Destinations that already exist, still to be answered before Start.
    conflicts: Vec<PathBuf>,
    /// The last job's number.
    jobs: u64,
}

/// A running queue.
struct Active {
    started: Instant,
    /// The file being converted; `None` between two files (and in the demo).
    job: Option<runner::Job>,
    /// The whole queue: 0 to 1, and the time left once it can be estimated.
    fraction: f64,
    remaining: Option<Duration>,
}

/// The windows besides the main one; each is made when first needed.
#[derive(Default)]
struct Dialogs {
    settings: Option<SettingsWindow>,
    log: Option<LogWindow>,
    /// The log Show log shows, for Copy.
    log_text: String,
    exists: Option<ExistsWindow>,
    countdown: Option<(CountdownWindow, Rc<slint::Timer>)>,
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
    /// Startup check only: also open this window (settings, countdown, log,
    /// exists) and draw it over the main window.
    dialog: Option<String>,
    /// Startup check only: press Start once the files are set up and take
    /// the picture when the queue has finished.
    start: bool,
}

fn parse_args() -> Args {
    let mut args = Args {
        paths: Vec::new(),
        startup_check: None,
        theme: None,
        drag: false,
        screen: None,
        add_tracks: false,
        dialog: None,
        start: false,
    };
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
        } else if a == "--start" {
            args.start = true;
        } else if a == "--dialog" {
            args.dialog = it.next().map(|d| d.to_string_lossy().into_owned());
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
            if let drop::DragUpdate::Hover { heading, detail, refused } = s.drag.hovered(p.clone()) {
                app.set_drag_heading(heading.into());
                app.set_drag_detail(detail.into());
                app.set_drag_refused(refused);
                app.set_drag_active(true);
            }
        }
    } else if let Some(screen) = args.screen {
        let mut s = state.borrow_mut();
        match demo::fill(&mut s.list, screen) {
            demo::QueueDemo::Idle => {}
            demo::QueueDemo::Running { fraction, remaining } => {
                s.queue.active =
                    Some(Active { started: Instant::now(), job: None, fraction, remaining: Some(remaining) });
                s.queue.when_done = WhenDone::Sleep;
            }
            demo::QueueDemo::Finished(at) => s.queue.last = Some((at.to_string(), false)),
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
        let (weak, st) = (app.as_weak(), state.clone());
        let add_tracks = Cell::new(args.add_tracks);
        let start = Cell::new(args.start);
        let ready = move || {
            let reading = st.borrow().list.entries().iter().any(|e| matches!(e.probe, Probe::Reading));
            if reading {
                return false;
            }
            let Some(app) = weak.upgrade() else { return true };
            if add_tracks.replace(false) {
                add_offered_tracks(&app, &st);
                return false;
            }
            if start.replace(false) {
                start_queue(&app, &st);
                return false;
            }
            st.borrow().queue.active.is_none()
        };
        let over = args.dialog.as_deref().and_then(|d| open_demo_dialog(&app, &state, d));
        // Each window has its own palette: draw the dialog in the asked theme too.
        {
            let scheme = app.global::<Palette>().get_color_scheme();
            let d = &state.borrow().dialogs;
            let set = |p: Palette| p.set_color_scheme(scheme);
            if let Some(w) = &d.settings {
                set(w.global::<Palette>());
            }
            if let Some((w, _)) = &d.countdown {
                set(w.global::<Palette>());
            }
            if let Some(w) = &d.log {
                set(w.global::<Palette>());
            }
            if let Some(w) = &d.exists {
                set(w.global::<Palette>());
            }
        }
        let wait = Duration::from_secs(if args.start { 900 } else { 60 });
        startup_check::arm(&app, started, out, renderer, Box::new(ready), over, wait);
    }
    app.run()
}

/// Startup check `--dialog`: opens one of the dialogs as the mockup's frames
/// 7 to 10 show it, and returns what draws it for the picture.
fn open_demo_dialog(app: &AppWindow, state: &Rc<RefCell<State>>, which: &str) -> Option<startup_check::Snapshot> {
    match which {
        "settings" => {
            show_settings(app, state);
            let w = state.borrow().dialogs.settings.as_ref()?.as_weak();
            Some(Box::new(move || w.upgrade().and_then(|w| w.window().take_snapshot().ok())))
        }
        "countdown" => {
            start_countdown(app, state, WhenDone::ShutDown, "8:42".into());
            let s = state.borrow();
            let (w, timer) = s.dialogs.countdown.as_ref()?;
            timer.stop();
            w.set_heading(countdown_heading(WhenDone::ShutDown, 52).into());
            w.set_left(52.0 / COUNTDOWN as f32);
            let w = w.as_weak();
            Some(Box::new(move || w.upgrade().and_then(|w| w.window().take_snapshot().ok())))
        }
        "log" => {
            show_log(app, state);
            let w = state.borrow().dialogs.log.as_ref()?.as_weak();
            Some(Box::new(move || w.upgrade().and_then(|w| w.window().take_snapshot().ok())))
        }
        "exists" => {
            let prisoners = state.borrow().list.entries().get(2)?.path.clone();
            let more: Vec<PathBuf> =
                state.borrow().list.entries().iter().skip(3).take(2).map(|e| e.path.clone()).collect();
            state.borrow_mut().queue.conflicts = std::iter::once(prisoners).chain(more).collect();
            ask_next_conflict(app, state);
            let w = state.borrow().dialogs.exists.as_ref()?.as_weak();
            Some(Box::new(move || w.upgrade().and_then(|w| w.window().take_snapshot().ok())))
        }
        _ => None,
    }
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
    let when_done: Vec<slint::SharedString> = WhenDone::LABELS.iter().map(|&l| l.into()).collect();
    app.set_when_done_choices(ModelRc::new(VecModel::from(when_done)));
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
        queue: QueueState::default(),
        dialogs: Dialogs::default(),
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
    let busy_selected = entries.iter().any(|e| e.selected && matches!(e.run, Run::Encoding(_)));
    app.set_remove_enabled(state.list.selected_count() > 0 && !busy_selected);
    refresh_queue(app, state);
    refresh_editor(app, state);
}

/// The toolbar, status bar, title bar and taskbar for where the queue is.
fn refresh_queue(app: &AppWindow, state: &State) {
    let list = &state.list;
    let counts = queue::counts(list);
    let files = list.entries().len();
    let running = state.queue.active.is_some();
    let has_results = counts.completed > 0
        || list.entries().iter().any(|e| matches!(e.run, Run::Failed(_)))
        || (state.queue.last.is_some() && counts.failed > 0);
    let start_visible = counts.ready > 0 || !has_results;
    app.set_running(running);
    app.set_start_visible(start_visible);
    app.set_start_enabled(counts.ready > 0);
    app.set_results_visible(has_results);
    app.set_retry_enabled(counts.failed > 0);
    app.set_when_done_visible(running || (start_visible && files > 1));
    app.set_when_done(state.queue.when_done.index());

    let status = if let Some(active) = &state.queue.active {
        app.set_overall_progress(active.fraction as f32);
        app.set_status_right(active.remaining.map(queue::remaining_text).unwrap_or_default().into());
        queue::running_line(list)
    } else {
        match (files, counts.ready, &state.queue.last) {
            (0, _, _) => "No files".into(),
            (_, 0, Some((at, stopped))) => queue::finished_line(at, *stopped, &counts),
            (1, _, _) => "1 file".into(),
            (n, 0, None) => format!("{n} files"),
            (n, r, _) => format!("{n} files · {r} ready"),
        }
    };
    app.set_status_left(status.into());
    let title = match state.queue.active.as_ref().and_then(|a| a.remaining) {
        Some(r) => format!("{} remaining – DTS2TrueHD", queue::short_remaining(r)),
        None => "DTS2TrueHD".into(),
    };
    app.set_window_title(title.into());
}

/// "Encoding stopped at 1:12:44." and the rest, for the problem line.
fn split_problem(message: &str) -> (String, String) {
    match message.find(". ") {
        Some(i) => (message[..=i].to_string(), message[i + 2..].to_string()),
        None if message.ends_with('.') => (message.to_string(), String::new()),
        None => (format!("{message}."), String::new()),
    }
}

/// The Audio tracks pane: shown for the selected file once it's been read,
/// or with just the problem line for a file that couldn't be read.
fn refresh_editor(app: &AppWindow, state: &State) {
    let entry = state.list.current().map(|i| &state.list.entries()[i]);
    let problem = entry.and_then(|e| match (&e.run, &e.probe) {
        (Run::Failed(p), _) => Some(p.message.clone()),
        (_, Probe::Failed { reason, .. }) => Some(reason.clone()),
        _ => None,
    });
    let (lead, rest) = problem.as_deref().map(split_problem).unwrap_or_default();
    app.set_problem_lead(lead.into());
    app.set_problem_rest(rest.into());
    app.set_editor_locked(entry.is_some_and(queue::is_locked));
    if let Some(e) = entry.filter(|e| matches!(e.probe, Probe::Failed { .. })) {
        state.tracks.set_vec(Vec::new());
        app.set_editor_path(e.path.to_string_lossy().as_ref().into());
        app.set_editor_has_setup(false);
        app.set_editor_visible(true);
        return;
    }
    app.set_editor_has_setup(true);
    let Some(setup) = entry.and_then(files::Entry::setup) else {
        app.set_editor_visible(false);
        state.tracks.set_vec(Vec::new());
        return;
    };
    let rows: Vec<TrackRow> = setup.rows().iter().map(track_row_of).collect();
    if state.tracks.row_count() == rows.len() {
        for (i, row) in rows.into_iter().enumerate() {
            if !state.tracks.row_data(i).is_some_and(|old| same_row(&old, &row)) {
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
    let c = queue::columns(e);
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
        show_progress: c.progress.is_some(),
        progress: c.progress.unwrap_or(0.0) as f32,
    }
}

/// Whether two rows show the same (models compare by identity, so the
/// format lists are compared entry by entry). Rows that didn't change are
/// left alone, so an open format list or a text box being typed in stays.
fn same_row(a: &TrackRow, b: &TrackRow) -> bool {
    let items = |r: &TrackRow| r.formats.iter().collect::<Vec<FormatItem>>();
    let mut a2 = a.clone();
    a2.formats = b.formats.clone();
    a2 == *b && items(a) == items(b)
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
        dimmed: t.dimmed,
        formats: Rc::new(slint::VecModel::from(
            t.formats
                .iter()
                .map(|f| FormatItem { label: f.label.as_str().into(), tip: f.tip.as_str().into() })
                .collect::<Vec<_>>(),
        ))
        .into(),
        selected: t.selected as i32,
        off_tip: t.off_tip.as_str().into(),
        add_enabled: t.add.enabled,
        add_tip: t.add.tip.as_str().into(),
        replace_label: t.replace.label.as_str().into(),
        replace_enabled: t.replace.enabled,
        replace_tip: t.replace.tip.as_str().into(),
        removed: t.removed,
        remove_label: t.remove.label.as_str().into(),
        remove_enabled: t.remove.enabled,
        remove_tip: t.remove.tip.as_str().into(),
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
    let suffix = s.settings.suffix.clone();
    if let Some(entry) = s.list.find_mut(path) {
        entry.probe = probe;
        // The name Settings ask for ("Add to the file name").
        if let Some(setup) = entry.setup_mut() {
            setup.plan.destination = app_core::destination_with_suffix(&setup.info.path, &suffix);
        }
        refresh(app, &s);
    }
}

/// Runs `f` on the selected file's setup, then shows the result. A file
/// that is queued, being converted or done can't be changed; one that was
/// stopped, skipped or failed is set up anew.
fn edit_current(app: &AppWindow, state: &Rc<RefCell<State>>, refresh_after: bool, f: impl FnOnce(&mut editor::Setup)) {
    let mut s = state.borrow_mut();
    let Some(i) = s.list.current() else { return };
    let Some(entry) = s.list.get_mut(i) else { return };
    if queue::is_locked(entry) {
        return;
    }
    if matches!(entry.run, Run::Stopped | Run::Skipped(_) | Run::Failed(_)) {
        entry.run = Run::Idle;
    }
    let Some(setup) = entry.setup_mut() else { return };
    f(setup);
    if refresh_after {
        refresh(app, &s);
    }
}

/// Startup check `--add-tracks`: every new track each audio track of each
/// file offers, and Replace on the first track whose recommended format is
/// E-AC-3 (CI converts its test film this way, so the queue goes through
/// every encoder, the sound check and a left-out track on Windows).
fn add_offered_tracks(app: &AppWindow, state: &Rc<RefCell<State>>) {
    let mut s = state.borrow_mut();
    let count = s.list.entries().len();
    for i in 0..count {
        if let Some(setup) = s.list.get_mut(i).and_then(files::Entry::setup_mut) {
            let offers: Vec<(u32, app_core::Offer)> =
                setup.info.audio_tracks().filter_map(|t| Some((t.id, app_core::offer(t)?))).collect();
            for (id, offer) in &offers {
                for f in &offer.formats {
                    setup.add(*id, f.target);
                }
            }
            let lossy = offers.iter().find(|(_, o)| o.recommended().is_some_and(|f| f.target == Target::Eac3));
            if let Some((id, _)) = lossy {
                setup.toggle_replace(*id);
            }
        }
    }
    refresh(app, &s);
}

fn wire(app: &AppWindow, state: &Rc<RefCell<State>>) {
    probing::set_receiver(app, state);
    runner::set_receiver(app, state);
    wire_toolbar(app, state);
    wire_drop(app, state);
    wire_editor(app, state);
    wire_queue(app, state);
}

/// The Audio tracks pane's buttons, radio buttons and text boxes.
fn wire_editor(app: &AppWindow, state: &Rc<RefCell<State>>) {
    let (weak, st) = (app.as_weak(), state.clone());
    app.on_choose_format(move |source, index| {
        let Some(app) = weak.upgrade() else { return };
        edit_current(&app, &st, true, |s| s.choose(source.max(0) as u32, index.max(0) as usize));
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_add_track(move |source| {
        let Some(app) = weak.upgrade() else { return };
        edit_current(&app, &st, true, |s| {
            s.add_chosen(source.max(0) as u32);
        });
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_replace_track(move |source| {
        let Some(app) = weak.upgrade() else { return };
        edit_current(&app, &st, true, |s| s.toggle_replace(source.max(0) as u32));
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_remove_source(move |source| {
        let Some(app) = weak.upgrade() else { return };
        edit_current(&app, &st, true, |s| s.toggle_remove(source.max(0) as u32));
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
            drop::DragUpdate::Hover { heading, detail, refused } => {
                app.set_drag_heading(heading.into());
                app.set_drag_detail(detail.into());
                app.set_drag_refused(refused);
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
        // Closing while a file is converted stops it: what it wrote is deleted.
        let job = s.queue.active.take().and_then(|a| a.job);
        let dialogs = std::mem::take(&mut s.dialogs);
        drop(s);
        if let Some(job) = job {
            job.stop();
        }
        system::keep_awake(false);
        hide_dialogs(dialogs);
        let _ = slint::quit_event_loop();
        slint::CloseRequestResponse::HideWindow
    });
}

/// Seconds the When done countdown gives before the PC sleeps or shuts down
/// (HandBrake waits 60 seconds too).
const COUNTDOWN: u32 = 60;

/// The toolbar's queue buttons, the problem line's buttons and the dialogs.
fn wire_queue(app: &AppWindow, state: &Rc<RefCell<State>>) {
    let (weak, st) = (app.as_weak(), state.clone());
    app.on_start(move || {
        if let Some(app) = weak.upgrade() {
            start_queue(&app, &st);
        }
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_stop(move || {
        if let Some(app) = weak.upgrade() {
            stop_queue(&app, &st);
        }
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_retry_failed(move || {
        let Some(app) = weak.upgrade() else { return };
        let (queued, reread) = {
            let mut s = st.borrow_mut();
            queue::retry_failed(&mut s.list)
        };
        let tools = st.borrow().tools.clone();
        st.borrow().prober.read(reread, tools);
        refresh(&app, &st.borrow());
        if queued > 0 {
            launch(&app, &st);
        }
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_retry(move || {
        let Some(app) = weak.upgrade() else { return };
        let retry = {
            let mut s = st.borrow_mut();
            let Some(path) = s.list.current().map(|i| s.list.entries()[i].path.clone()) else { return };
            if s.queue.active.is_none() {
                queue::new_run(&mut s.list);
            }
            (queue::retry_one(&mut s.list, &path), path)
        };
        match retry {
            (queue::Retry::Queued, _) => {
                refresh(&app, &st.borrow());
                launch(&app, &st);
            }
            (queue::Retry::Reread, path) => {
                let tools = st.borrow().tools.clone();
                st.borrow().prober.read(vec![path], tools);
                refresh(&app, &st.borrow());
            }
            (queue::Retry::Nothing, _) => {}
        }
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_clear_completed(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut s = st.borrow_mut();
        queue::clear_completed(&mut s.list);
        if s.list.entries().is_empty() {
            s.queue.last = None;
        }
        refresh(&app, &s);
    });

    let st = state.clone();
    app.on_when_done_changed(move |i| {
        st.borrow_mut().queue.when_done = WhenDone::from_index(i);
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_show_settings(move || {
        if let Some(app) = weak.upgrade() {
            show_settings(&app, &st);
        }
    });

    let (weak, st) = (app.as_weak(), state.clone());
    app.on_show_log(move || {
        if let Some(app) = weak.upgrade() {
            show_log(&app, &st);
        }
    });

    let st = state.clone();
    app.on_open_location(move || {
        let s = st.borrow();
        let Some(e) = s.list.current().map(|i| &s.list.entries()[i]) else { return };
        match &e.run {
            Run::Completed(dest) => system::show_in_folder(dest),
            _ => system::show_in_folder(&e.path),
        }
    });
}

/// Start: checks the destinations, asks about those that exist (unless
/// Settings say what to do), then runs the queue.
fn start_queue(app: &AppWindow, state: &Rc<RefCell<State>>) {
    let mut s = state.borrow_mut();
    if s.queue.active.is_some() || !s.queue.conflicts.is_empty() {
        return;
    }
    let check = queue::check_start(&mut s.list);
    if check.queued == 0 {
        refresh(app, &s);
        return;
    }
    let choice = match s.settings.if_exists {
        portable::IfExists::Ask => None,
        portable::IfExists::Replace => Some(Conflict::Replace),
        portable::IfExists::KeepBoth => Some(Conflict::KeepBoth),
        portable::IfExists::Skip => Some(Conflict::Skip),
    };
    match choice {
        None if !check.conflicts.is_empty() => {
            s.queue.conflicts = check.conflicts;
            drop(s);
            ask_next_conflict(app, state);
        }
        _ => {
            for path in &check.conflicts {
                queue::resolve(&mut s.list, path, choice.expect("set"));
            }
            queue::begin(&mut s.list);
            drop(s);
            launch(app, state);
        }
    }
}

/// "Destination already exists" for the first unanswered conflict.
fn ask_next_conflict(app: &AppWindow, state: &Rc<RefCell<State>>) {
    let mut s = state.borrow_mut();
    let Some(source) = s.queue.conflicts.first().cloned() else { return };
    let Some(dest) = s.list.find(&source).and_then(|i| Some(s.list.entries()[i].setup()?.plan.destination.clone()))
    else {
        return;
    };
    let more = s.queue.conflicts.len() - 1;
    if s.dialogs.exists.is_none() {
        let Ok(w) = ExistsWindow::new() else { return };
        let (weak, st) = (app.as_weak(), state.clone());
        w.on_choose(move |i| {
            let Some(app) = weak.upgrade() else { return };
            answer_conflict(&app, &st, i);
        });
        let st = state.clone();
        w.window().on_close_requested(move || {
            st.borrow_mut().queue.conflicts.clear();
            slint::CloseRequestResponse::HideWindow
        });
        s.dialogs.exists = Some(w);
    }
    let w = s.dialogs.exists.as_ref().expect("made");
    w.set_file_name(dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default().into());
    w.set_folder(dest.parent().map(|d| d.display().to_string()).unwrap_or_default().into());
    w.set_more(more as i32);
    w.set_for_all(false);
    let _ = w.show();
}

/// Replace (0), Keep both (1), Skip (2) or Cancel (3) in "Destination already exists".
fn answer_conflict(app: &AppWindow, state: &Rc<RefCell<State>>, choice: i32) {
    let mut s = state.borrow_mut();
    let for_all = s.dialogs.exists.as_ref().is_some_and(|w| w.get_for_all());
    if let Some(w) = &s.dialogs.exists {
        let _ = w.hide();
    }
    let choice = match choice {
        0 => Conflict::Replace,
        1 => Conflict::KeepBoth,
        2 => Conflict::Skip,
        _ => {
            s.queue.conflicts.clear();
            refresh(app, &s);
            return;
        }
    };
    let answered: Vec<PathBuf> = if for_all {
        std::mem::take(&mut s.queue.conflicts)
    } else if s.queue.conflicts.is_empty() {
        Vec::new()
    } else {
        vec![s.queue.conflicts.remove(0)]
    };
    for path in &answered {
        queue::resolve(&mut s.list, path, choice);
    }
    if s.queue.conflicts.is_empty() {
        queue::begin(&mut s.list);
        drop(s);
        launch(app, state);
    } else {
        drop(s);
        ask_next_conflict(app, state);
    }
}

/// Runs the queued files, one after another.
fn launch(app: &AppWindow, state: &Rc<RefCell<State>>) {
    {
        let mut s = state.borrow_mut();
        if s.queue.active.is_some() {
            return;
        }
        s.queue.active = Some(Active { started: Instant::now(), job: None, fraction: 0.0, remaining: None });
        s.queue.last = None;
        if s.settings.prevent_sleep {
            system::keep_awake(true);
        }
    }
    next_job(app, state);
}

/// Starts the next queued file, or ends the run when none is left.
fn next_job(app: &AppWindow, state: &Rc<RefCell<State>>) {
    let mut s = state.borrow_mut();
    loop {
        let Some(i) = queue::next(&s.list) else {
            let when_done = s.queue.when_done;
            let at = finish(app, &mut s, false);
            drop(s);
            if when_done != WhenDone::Nothing {
                start_countdown(app, state, when_done, at);
            }
            return;
        };
        let tools = s.tools.clone();
        let options =
            Options { full_check: s.settings.full_check, check_copies: s.settings.check_copies, threads: None };
        s.queue.jobs += 1;
        let id = s.queue.jobs;
        let data_dir = s.data_dir.clone();
        let entry = s.list.get_mut(i).expect("in range");
        let Some(setup) = entry.setup().filter(|s| s.plan.has_changes()) else {
            entry.run = Run::Skipped("No changes".into());
            continue;
        };
        let (info, plan) = (setup.info.clone(), setup.plan.clone());
        match tools.as_ref() {
            Ok(tools) => {
                entry.run = Run::Encoding(queue::Live::default());
                let job = runner::start(id, tools.clone(), info, plan, options);
                if let Some(active) = s.queue.active.as_mut() {
                    active.job = Some(job);
                }
                refresh(app, &s);
                return;
            }
            Err(e) => {
                let log = format!("Source: {}\nFAILED: {e}\n", plan.source.display());
                logs::save(data_dir.as_deref(), &plan.source, &log);
                entry.run = Run::Failed(queue::Problem::of(e, log));
            }
        }
    }
}

/// What a job reports, on the UI thread.
fn job_update(app: &AppWindow, state: &Rc<RefCell<State>>, id: u64, update: runner::Update) {
    let mut s = state.borrow_mut();
    let Some(active) = s.queue.active.as_mut() else { return };
    let Some(source) = active.job.as_ref().filter(|j| j.id == id).map(|j| j.source.clone()) else { return };
    let Some(i) = s.list.find(&source) else { return };
    match update {
        runner::Update::Stage(text) => {
            if let Run::Encoding(live) = &mut s.list.get_mut(i).expect("found").run {
                live.stage = text;
            }
        }
        runner::Update::Progress(p) => {
            if let Run::Encoding(live) = &mut s.list.get_mut(i).expect("found").run {
                live.fraction = p.fraction;
                live.remaining = p.remaining;
            }
            let fraction = queue::overall_fraction(&s.list);
            let active = s.queue.active.as_mut().expect("running");
            let elapsed = active.started.elapsed().as_secs_f64();
            active.fraction = fraction;
            active.remaining = (fraction > 0.01 && elapsed > 3.0)
                .then(|| Duration::from_secs_f64(elapsed / fraction * (1.0 - fraction)));
        }
        runner::Update::Finished(result) => {
            if let Some(job) = s.queue.active.as_mut().and_then(|a| a.job.take()) {
                // The thread has sent its last message: this returns at once.
                job.stop();
            }
            let data_dir = s.data_dir.clone();
            let entry = s.list.get_mut(i).expect("found");
            match *result {
                Ok(report) => {
                    logs::save(data_dir.as_deref(), &source, &report.log);
                    entry.run = Run::Completed(report.destination);
                }
                Err(f) if f.error == app_core::Error::Cancelled => entry.run = Run::Stopped,
                Err(f) => {
                    logs::save(data_dir.as_deref(), &source, &f.log);
                    entry.run = Run::Failed(queue::Problem::of(&f.error, f.log));
                }
            }
            let fraction = queue::overall_fraction(&s.list);
            if let Some(a) = s.queue.active.as_mut() {
                a.fraction = fraction;
            }
            drop(s);
            next_job(app, state);
            return;
        }
    }
    let progress = s.queue.active.as_ref().map(|a| a.fraction);
    refresh(app, &s);
    s.queue.taskbar.set(app.window(), progress);
}

/// Ends the run; returns the time it ended ("8:42").
fn finish(app: &AppWindow, s: &mut State, stopped: bool) -> String {
    s.queue.active = None;
    let at = logs::clock_now();
    s.queue.last = Some((at.clone(), stopped));
    system::keep_awake(false);
    s.queue.taskbar.set(app.window(), None);
    refresh(app, s);
    at
}

/// Stop: the file being converted is stopped (its partial file deleted),
/// the queued ones go back to Ready, completed files stay.
fn stop_queue(app: &AppWindow, state: &Rc<RefCell<State>>) {
    let job = {
        let mut s = state.borrow_mut();
        queue::stop(&mut s.list);
        s.queue.active.as_mut().and_then(|a| a.job.take())
    };
    if let Some(job) = job {
        job.stop();
    }
    let mut s = state.borrow_mut();
    if s.queue.active.is_some() {
        finish(app, &mut s, true);
    }
}

/// "Your PC will shut down in 52 seconds"
fn countdown_heading(action: WhenDone, seconds: u32) -> String {
    let unit = if seconds == 1 { "second" } else { "seconds" };
    match action {
        WhenDone::Sleep => format!("Your PC will go to sleep in {seconds} {unit}"),
        _ => format!("Your PC will shut down in {seconds} {unit}"),
    }
}

/// The When done countdown (mockup frame 8). The choice goes back to
/// "Do nothing" once it has run or been cancelled, so the next queue
/// doesn't shut the PC down unasked.
fn start_countdown(app: &AppWindow, state: &Rc<RefCell<State>>, action: WhenDone, at: String) {
    let Ok(w) = CountdownWindow::new() else { return };
    w.set_heading(countdown_heading(action, COUNTDOWN).into());
    w.set_line(format!("The queue finished at {at}.").into());
    w.set_left(1.0);
    w.set_now_label(if action == WhenDone::Sleep { "Sleep now" } else { "Shut down now" }.into());

    let act = move || {
        let _ = match action {
            WhenDone::Sleep => system::sleep(),
            WhenDone::ShutDown => system::shut_down(),
            WhenDone::Nothing => Ok(()),
        };
    };
    let close = {
        let (weak, st) = (app.as_weak(), state.clone());
        move || {
            let mut s = st.borrow_mut();
            if let Some((w, timer)) = s.dialogs.countdown.take() {
                timer.stop();
                let _ = w.hide();
            }
            s.queue.when_done = WhenDone::Nothing;
            if let Some(app) = weak.upgrade() {
                refresh(&app, &s);
            }
        }
    };

    let timer = Rc::new(slint::Timer::default());
    let left = Cell::new(COUNTDOWN);
    let (weak, close_t) = (w.as_weak(), close.clone());
    timer.start(slint::TimerMode::Repeated, Duration::from_secs(1), move || {
        let n = left.get().saturating_sub(1);
        left.set(n);
        if let Some(w) = weak.upgrade() {
            w.set_heading(countdown_heading(action, n).into());
            w.set_left(n as f32 / COUNTDOWN as f32);
        }
        if n == 0 {
            // Closing first: the timer is dropped with the window's entry.
            let close_t = close_t.clone();
            slint::Timer::single_shot(Duration::ZERO, move || {
                close_t();
                act();
            });
        }
    });
    let close_now = close.clone();
    w.on_now(move || {
        close_now();
        act();
    });
    let close_cancel = close.clone();
    w.on_cancel(close_cancel);
    w.window().on_close_requested(move || {
        close();
        slint::CloseRequestResponse::HideWindow
    });
    let _ = w.show();
    state.borrow_mut().dialogs.countdown = Some((w, timer));
}

/// Settings (mockup frame 7).
fn show_settings(app: &AppWindow, state: &Rc<RefCell<State>>) {
    let mut s = state.borrow_mut();
    if s.dialogs.settings.is_none() {
        let Ok(w) = SettingsWindow::new() else { return };
        let choices: Vec<slint::SharedString> = portable::IfExists::LABELS.iter().map(|&l| l.into()).collect();
        w.set_if_exists_choices(ModelRc::new(VecModel::from(choices)));

        let (weak, st) = (w.as_weak(), state.clone());
        w.on_suffix_edited(move |text| {
            if let Some(w) = weak.upgrade() {
                w.set_example(settings_example(&st.borrow(), &text).into());
            }
        });
        let (weak, app_weak, st) = (w.as_weak(), app.as_weak(), state.clone());
        w.on_ok(move || {
            let (Some(w), Some(app)) = (weak.upgrade(), app_weak.upgrade()) else { return };
            let mut s = st.borrow_mut();
            let old = s.settings.suffix.clone();
            let new = portable::clean_suffix(&w.get_suffix());
            s.settings.suffix = new.clone();
            s.settings.if_exists = portable::IfExists::from_index(w.get_if_exists());
            s.settings.full_check = w.get_full_check();
            s.settings.check_copies = w.get_check_copies();
            s.settings.prevent_sleep = w.get_prevent_sleep();
            if old != new {
                rename_destinations(&mut s.list, &old, &new);
            }
            if let Some(dir) = s.data_dir.clone() {
                let _ = s.settings.save(&dir);
            }
            // A running queue follows the new choice at once.
            if s.queue.active.is_some() {
                system::keep_awake(s.settings.prevent_sleep);
            }
            refresh(&app, &s);
            let _ = w.hide();
        });
        let weak = w.as_weak();
        w.on_cancel(move || {
            if let Some(w) = weak.upgrade() {
                let _ = w.hide();
            }
        });
        let st = state.clone();
        w.on_open_logs(move || {
            if let Some(dir) = logs::folder(st.borrow().data_dir.as_deref()) {
                system::open_folder(&dir);
            }
        });
        s.dialogs.settings = Some(w);
    }
    let w = s.dialogs.settings.as_ref().expect("made");
    w.set_suffix(s.settings.suffix.as_str().into());
    w.set_example(settings_example(&s, &s.settings.suffix).into());
    w.set_if_exists(s.settings.if_exists.index());
    w.set_full_check(s.settings.full_check);
    w.set_check_copies(s.settings.check_copies);
    w.set_prevent_sleep(s.settings.prevent_sleep);
    let _ = w.show();
}

/// "Sicario (2015) (DTS2TrueHD).mkv": the selected (or first) file's new name.
fn settings_example(s: &State, suffix: &str) -> String {
    let entries = s.list.entries();
    let source = s.list.current().or(if entries.is_empty() { None } else { Some(0) }).map(|i| entries[i].path.clone());
    let source = source.unwrap_or_else(|| PathBuf::from("Movie.mkv"));
    let dest = app_core::destination_with_suffix(&source, &portable::clean_suffix(suffix));
    dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A new "Add to the file name": files whose destination is still the one
/// the old suffix gave get the new one; destinations typed by hand stay.
fn rename_destinations(list: &mut files::FileList, old: &str, new: &str) {
    for i in 0..list.entries().len() {
        let entry = list.get_mut(i).expect("in range");
        if queue::is_locked(entry) {
            continue;
        }
        if let Some(setup) = entry.setup_mut() {
            let source = setup.info.path.clone();
            if setup.plan.destination == app_core::destination_with_suffix(&source, old) {
                setup.plan.destination = app_core::destination_with_suffix(&source, new);
            }
        }
    }
}

/// Show log (mockup frame 9) for the selected file.
fn show_log(app: &AppWindow, state: &Rc<RefCell<State>>) {
    let _ = app;
    let mut s = state.borrow_mut();
    let Some(entry) = s.list.current().map(|i| &s.list.entries()[i]) else { return };
    let log = match (&entry.run, &entry.probe) {
        (Run::Failed(p), _) => p.log.clone(),
        (_, Probe::Failed { log, .. }) => log.clone(),
        _ => return,
    };
    let name = entry.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if s.dialogs.log.is_none() {
        let Ok(w) = LogWindow::new() else { return };
        let st = state.clone();
        w.on_copy(move || {
            let text = st.borrow().dialogs.log_text.clone();
            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                let _ = clipboard.set_text(text);
            }
        });
        let st = state.clone();
        w.on_open_logs(move || {
            if let Some(dir) = logs::folder(st.borrow().data_dir.as_deref()) {
                system::open_folder(&dir);
            }
        });
        let weak = w.as_weak();
        w.on_close_clicked(move || {
            if let Some(w) = weak.upgrade() {
                let _ = w.hide();
            }
        });
        s.dialogs.log = Some(w);
    }
    let lines: Vec<LogLine> =
        logs::lines(&log).into_iter().map(|(text, kind)| LogLine { text: text.into(), kind: kind as i32 }).collect();
    let w = s.dialogs.log.as_ref().expect("made");
    w.set_file_name(name.into());
    w.set_lines(ModelRc::new(VecModel::from(lines)));
    let _ = w.show();
    s.dialogs.log_text = log;
}

fn hide_dialogs(d: Dialogs) {
    if let Some(w) = d.settings {
        let _ = w.hide();
    }
    if let Some(w) = d.log {
        let _ = w.hide();
    }
    if let Some(w) = d.exists {
        let _ = w.hide();
    }
    if let Some((w, timer)) = d.countdown {
        timer.stop();
        let _ = w.hide();
    }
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

    fn track_editor() {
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

        // Each format list starts on its recommended format.
        let combo = |n: u32| find(&app, &format!("Format of the new track made from track {n}"));
        assert_eq!(combo(1)[0].accessible_value().unwrap(), "TrueHD 7.1 (Recommended)");
        assert_eq!(combo(2)[0].accessible_value().unwrap(), "TrueHD 6.1 (Recommended)");
        // AC-3: off, and the tooltip says why.
        let add_ac3 = find(&app, "Add a new track made from track 3");
        assert_eq!(add_ac3[0].accessible_enabled(), Some(false));
        assert!(add_ac3[0].accessible_description().unwrap().contains("plays on the soundbar"));
        assert_eq!(combo(3)[0].accessible_enabled(), Some(false));

        // Add on the first track: TrueHD, a new row right after the FLAC copy.
        click(&app, "Add a new track made from track 1", 0);
        assert_eq!(codecs(&app), ["DTS-HD MA 7.1", "FLAC 7.1", "TrueHD 7.1", "DTS-HD HRA 6.1", "AC-3 2.0"]);
        assert_eq!(app.get_files().row_data(0).unwrap().new_tracks, "FLAC 7.1, TrueHD 7.1");
        // TrueHD is taken: Add is off and says so; picking E-AC-3 turns it on.
        let add = find(&app, "Add a new track made from track 1");
        assert_eq!(add[0].accessible_enabled(), Some(false));
        assert_eq!(add[0].accessible_description().unwrap(), "This track already has a TrueHD 7.1 copy.");
        app.invoke_choose_format(1, 1);
        settle();
        assert_eq!(combo(1)[0].accessible_value().unwrap(), "E-AC-3 5.1");
        assert_eq!(find(&app, "Add a new track made from track 1")[0].accessible_enabled(), Some(true));
        app.invoke_choose_format(1, 0);
        settle();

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

        // Replace track 2: TrueHD 6.1 goes in its place, its row dims and
        // the button reads Keep; the line under the table says it's left out.
        click(&app, "Replace track 2", 0);
        assert_eq!(plan(&state, 0).left_out, [2]);
        assert_eq!(codecs(&app), ["DTS-HD MA 7.1", "TrueHD 7.1", "DTS-HD HRA 6.1", "TrueHD 6.1", "AC-3 2.0"]);
        assert!(app.get_tracks().row_data(2).unwrap().dimmed);
        assert!(app.get_copied().ends_with(" Track 2 is left out."), "{}", app.get_copied());
        click(&app, "Keep track 2", 0);
        assert!(plan(&state, 0).left_out.is_empty());
        assert!(!app.get_tracks().row_data(2).unwrap().dimmed);
        click(&app, "Remove the new TrueHD 6.1 track", 0);

        // Remove track 3, the commentary: nothing is added, its row dims and
        // the button reads Keep; Keep brings it back.
        click(&app, "Remove track 3", 0);
        assert_eq!(plan(&state, 0).left_out, [3]);
        assert!(app.get_tracks().row_data(3).unwrap().dimmed && app.get_tracks().row_data(3).unwrap().removed);
        assert!(app.get_copied().ends_with(" Track 3 is left out."), "{}", app.get_copied());
        click(&app, "Keep track 3", 0);
        assert!(plan(&state, 0).left_out.is_empty());

        // Another file shows its own tracks and destination; back again keeps the edits.
        press_row(&app, 6, false);
        assert_eq!(codecs(&app), ["DTS-HD MA 7.1", "DTS-HD HRA 6.1", "AC-3 2.0"]);
        assert_eq!(app.get_files().row_data(6).unwrap().status, "No changes");
        assert!(find(&app, "Destination")[0].accessible_value().unwrap().contains("No Country for Old Men"));
        click(&app, "Add a new track made from track 2", 0);
        assert_eq!(app.get_files().row_data(6).unwrap().status, "Ready");
        assert_eq!(app.get_status_left(), "12 files · 7 ready");
        press_row(&app, 0, false);
        assert_eq!(find(&app, "Destination")[0].accessible_value().unwrap(), r"E:\New\Sicario.mkv");

        // Two files selected: no pane.
        press_row(&app, 1, true);
        assert!(!app.get_editor_visible());
    }

    /// Start, the queue's statuses, Retry failed and Stop, through the
    /// window. Without the tools every job fails at once ("Can't find …"),
    /// which runs the whole queue without converting anything.
    fn queue_through_the_window() {
        let app = AppWindow::new().unwrap();
        app.window().set_size(slint::LogicalSize::new(1280.0, 768.0));
        app.show().unwrap();
        let missing = Err(app_core::Error::ToolMissing("ffmpeg".into()));
        let state = new_state(&app, missing, portable::Settings::default(), None);
        wire(&app, &state);
        let _ = demo::fill(&mut state.borrow_mut().list, demo::Screen::Setup);
        refresh(&app, &state.borrow());
        assert!(app.get_start_visible() && app.get_start_enabled() && app.get_when_done_visible());
        assert!(!app.get_results_visible());

        click(&app, "Start", 0);
        let statuses: Vec<String> = app.get_files().iter().map(|r| r.status.to_string()).collect();
        assert_eq!(statuses[..7], ["Failed", "Failed", "Failed", "Failed", "Failed", "Failed", "Skipped"]);
        let row = app.get_files().row_data(0).unwrap();
        assert_eq!(row.detail, "Can't find ffmpeg");
        assert!(!app.get_running());
        assert!(app.get_status_left().contains(" · 0 completed, 6 failed, 6 skipped"), "{}", app.get_status_left());
        // Nothing left to start: Retry failed takes Start's place.
        assert!(!app.get_start_visible() && app.get_results_visible() && app.get_retry_enabled());
        assert!(!app.get_when_done_visible());
        // The selected file's problem line, and its tracks can be changed again.
        assert_eq!(app.get_problem_lead(), "Can't find ffmpeg.");
        assert!(app.get_problem_rest().starts_with("Put it back"));
        assert!(!app.get_editor_locked());
        // Changing a failed file makes it Ready again.
        click(&app, "Add a new track made from track 1", 0);
        assert_eq!(app.get_files().row_data(0).unwrap().status, "Ready");
        assert!(app.get_start_visible() && app.get_start_enabled());
        click(&app, "Retry failed", 0);
        assert_eq!(app.get_files().row_data(1).unwrap().status, "Failed");
        assert_eq!(app.get_files().row_data(0).unwrap().status, "Ready");
    }

    /// Screen 5: Stop puts the running and queued files back, keeps the
    /// completed ones, and the status bar says when it stopped.
    fn running_screen_and_stop() {
        let app = AppWindow::new().unwrap();
        app.show().unwrap();
        let missing = Err(app_core::Error::ToolMissing("ffmpeg".into()));
        let state = new_state(&app, missing, portable::Settings::default(), None);
        wire(&app, &state);
        {
            let mut s = state.borrow_mut();
            let demo::QueueDemo::Running { fraction, remaining } = demo::fill(&mut s.list, demo::Screen::Running)
            else {
                panic!()
            };
            s.queue.active = Some(Active { started: Instant::now(), job: None, fraction, remaining: Some(remaining) });
        }
        refresh(&app, &state.borrow());
        assert!(app.get_running());
        assert_eq!(app.get_status_left(), "Encoding file 3 of 10");
        assert_eq!(app.get_status_right(), "41 minutes remaining");
        assert_eq!(app.get_window_title(), "0:41 remaining – DTS2TrueHD");
        let prisoners = app.get_files().row_data(2).unwrap();
        assert_eq!((prisoners.status.as_str(), prisoners.detail.as_str()), ("Encoding", "6 minutes remaining"));
        assert!(prisoners.show_progress);
        assert!(app.get_editor_locked());
        // The file being converted can't be removed.
        assert!(!app.get_remove_enabled());

        click(&app, "Stop", 0);
        assert!(!app.get_running());
        let statuses: Vec<String> = app.get_files().iter().map(|r| r.status.to_string()).collect();
        assert_eq!(statuses[..4], ["Completed", "Completed", "Ready", "Ready"]);
        assert_eq!(app.get_files().row_data(2).unwrap().detail, "Stopped. Nothing was saved.");
        assert!(app.get_start_visible() && app.get_results_visible());
        assert_eq!(app.get_status_left(), "12 files · 8 ready");
        click(&app, "Clear completed", 0);
        assert_eq!(app.get_files().row_count(), 10);
    }

    /// Slint's testing backend can be set up once per process, so the
    /// window tests run one after another in one test.
    #[test]
    fn window() {
        i_slint_backend_testing::init_integration_test_with_system_time();
        track_editor();
        queue_through_the_window();
        running_screen_and_stop();
    }

    #[test]
    fn files_that_cant_be_read() {
        let missing: Result<Tools, app_core::Error> = Err(app_core::Error::ToolMissing("ffprobe".into()));
        match probing::read(&missing, Path::new("x.mkv")) {
            Probe::Failed { reason, log } => {
                assert!(reason.starts_with("Can't find ffprobe."), "{reason}");
                assert!(log.contains("FAILED: Can't find ffprobe."), "{log}");
            }
            other => panic!("{other:?}"),
        }
    }
}
