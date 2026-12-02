//! Runs one file's job on a thread of its own (`app_core::run`) and hands
//! what it reports to the UI thread through Slint's event loop, as
//! `probing.rs` does for reading files.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::thread::JoinHandle;

use app_core::{CancelToken, Event, Failure, MediaInfo, Options, Plan, Progress, Report, Tools};
use slint::ComponentHandle;

use crate::{AppWindow, State};

/// What a job tells the window.
#[derive(Debug)]
pub enum Update {
    /// "Encoding FLAC 7.1…", "Writing the new file…", "Checking the new file…"
    Stage(String),
    Progress(Progress),
    Finished(Box<Result<Report, Failure>>),
}

/// The job being run.
pub struct Job {
    /// Tells this job's updates apart from those of a stopped one.
    pub id: u64,
    pub source: PathBuf,
    cancel: CancelToken,
    thread: Option<JoinHandle<()>>,
}

impl Job {
    /// Stops the job and waits until it has deleted what it wrote (child
    /// programs are killed within about 50 ms).
    pub fn stop(mut self) {
        self.cancel.cancel();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

type Receiver = (slint::Weak<AppWindow>, Rc<RefCell<State>>);

thread_local! {
    static RECEIVER: RefCell<Option<Receiver>> = const { RefCell::new(None) };
}

/// Sets the window and state that updates are delivered to.
pub fn set_receiver(app: &AppWindow, state: &Rc<RefCell<State>>) {
    RECEIVER.with(|r| *r.borrow_mut() = Some((app.as_weak(), state.clone())));
}

fn deliver(id: u64, update: Update) {
    let _ = slint::invoke_from_event_loop(move || {
        RECEIVER.with(|r| {
            let receiver = r.borrow().clone();
            if let Some((weak, state)) = receiver {
                if let Some(app) = weak.upgrade() {
                    crate::job_update(&app, &state, id, update);
                }
            }
        });
    });
}

/// Starts `plan` in the background as job `id`.
pub fn start(id: u64, tools: Tools, info: MediaInfo, plan: Plan, options: Options) -> Job {
    let cancel = CancelToken::new();
    let source = plan.source.clone();
    let c = cancel.clone();
    let thread = std::thread::spawn(move || {
        let mut on_event = |e: Event| match e {
            Event::Stage(_, text) => deliver(id, Update::Stage(text)),
            Event::Progress(p) => deliver(id, Update::Progress(p)),
            // The whole log comes with the result.
            Event::Log(_) => {}
        };
        let result = app_core::run(&tools, &info, &plan, &options, &c, &mut on_event);
        deliver(id, Update::Finished(Box::new(result)));
    });
    Job { id, source, cancel, thread: Some(thread) }
}
