//! Reading added files in the background: `app_core::probe` runs mkvmerge
//! and ffprobe, which takes a moment per file, so a few worker threads read
//! the files one after another while the window stays responsive. Each
//! result goes back to the UI thread through Slint's event loop.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use app_core::{Error, Tools};
use slint::ComponentHandle;

use crate::editor::{Probe, Setup};
use crate::{AppWindow, State};

/// Files read at the same time: enough to hide the wait of each program,
/// few enough not to swamp a hard drive.
const WORKERS: usize = 3;

#[derive(Default)]
pub struct Prober {
    queue: Arc<Mutex<Queue>>,
}

#[derive(Default)]
struct Queue {
    paths: VecDeque<PathBuf>,
    workers: usize,
}

type Receiver = (slint::Weak<AppWindow>, Rc<RefCell<State>>);

thread_local! {
    /// Where results go on the UI thread.
    static RECEIVER: RefCell<Option<Receiver>> = const { RefCell::new(None) };
}

/// Sets the window and state that results are delivered to.
pub fn set_receiver(app: &AppWindow, state: &Rc<RefCell<State>>) {
    RECEIVER.with(|r| *r.borrow_mut() = Some((app.as_weak(), state.clone())));
}

impl Prober {
    /// Reads `paths` in the background.
    pub fn read(&self, paths: Vec<PathBuf>, tools: Arc<Result<Tools, Error>>) {
        if paths.is_empty() {
            return;
        }
        let mut q = self.queue.lock().expect("probe queue");
        q.paths.extend(paths);
        while q.workers < WORKERS && q.workers < q.paths.len() {
            q.workers += 1;
            let (queue, tools) = (self.queue.clone(), tools.clone());
            std::thread::spawn(move || work(&queue, &tools));
        }
    }
}

fn work(queue: &Mutex<Queue>, tools: &Result<Tools, Error>) {
    loop {
        let path = {
            let mut q = queue.lock().expect("probe queue");
            match q.paths.pop_front() {
                Some(p) => p,
                None => {
                    q.workers -= 1;
                    return;
                }
            }
        };
        let probe = read(tools, &path);
        let _ = slint::invoke_from_event_loop(move || {
            RECEIVER.with(|r| {
                let receiver = r.borrow().clone();
                if let Some((weak, state)) = receiver {
                    if let Some(app) = weak.upgrade() {
                        crate::probed(&app, &state, &path, probe);
                    }
                }
            });
        });
    }
}

/// What the app shows for a file: its setup, or why it can't be converted.
pub fn read(tools: &Result<Tools, Error>, path: &std::path::Path) -> Probe {
    let tools = match tools {
        Ok(t) => t,
        Err(e) => return Probe::Failed { reason: e.to_string(), log: failure_log(path, e) },
    };
    match app_core::probe(tools, path) {
        Ok(info) => Probe::Ready(Box::new(Setup::new(info))),
        Err(e) => Probe::Failed { reason: failure_text(&e), log: failure_log(path, &e) },
    }
}

/// What Show log says about a file that couldn't be read: the programs' own
/// output, which is too long for the list.
fn failure_log(path: &std::path::Path, e: &Error) -> String {
    let detail = match e {
        Error::Probe(detail) => detail.clone(),
        other => other.to_string(),
    };
    format!(
        "DTS2TrueHD {}\nSource: {}\n== Reading the file…\n{}\nFAILED: {}\n",
        env!("CARGO_PKG_VERSION"),
        path.display(),
        detail.trim_end(),
        failure_text(e)
    )
}

/// The Details text of a file that couldn't be read. The engine's message for
/// an unreadable file carries the program's own output, which belongs in
/// Show log, not in the list.
fn failure_text(e: &Error) -> String {
    match e {
        Error::NotMatroska(_) => "Not an MKV file".into(),
        Error::Probe(_) => "Couldn't read the file".into(),
        other => other.to_string(),
    }
}
