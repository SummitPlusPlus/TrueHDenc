//! Running ffmpeg, ffprobe and mkvmerge as child processes.
//!
//! Every child starts without a console window, sits in a Windows job object
//! that ends it when the app ends (even after a crash), and is killed within
//! about 50 ms when the job's [`CancelToken`] is used.

use std::io::{self, Read};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// Stops a running job from another thread (the Stop button).
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks the job to stop. Child processes are killed, the encoder stops,
    /// and every file the job wrote is deleted.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Most of a child's error output kept for the log.
const STDERR_KEEP: usize = 256 * 1024;

/// A command line as text for the log, with arguments quoted where needed.
pub(crate) fn describe(cmd: &Command) -> String {
    let mut out = quote(&cmd.get_program().to_string_lossy());
    for a in cmd.get_args() {
        out.push(' ');
        out.push_str(&quote(&a.to_string_lossy()));
    }
    out
}

fn quote(s: &str) -> String {
    if !s.is_empty() && !s.contains([' ', '"', '\'', '(', ')', '&', ';', '|']) {
        s.to_string()
    } else {
        format!("\"{}\"", s.replace('"', "\\\""))
    }
}

/// A command for one of the tools, set up to run in the background.
pub(crate) fn command(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    cmd.stdin(Stdio::null());
    // mkvmerge converts file names and its output with the locale's
    // character set: in the "C" locale it can't open "Amélie.mkv" and cuts
    // its JSON at the first "®". (On Windows it uses UTF-16 file names.)
    #[cfg(unix)]
    cmd.env("LC_ALL", "C.UTF-8");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// A started child. Its error output is collected on a thread of its own;
/// a watcher kills it when the token is cancelled.
pub(crate) struct Running {
    child: Arc<Mutex<Child>>,
    done: Arc<AtomicBool>,
    watcher: Option<JoinHandle<()>>,
    stderr: Option<JoinHandle<String>>,
    pub stdout: Option<ChildStdout>,
    /// Set when the command was given `Stdio::piped()` for its input.
    pub stdin: Option<ChildStdin>,
}

impl Running {
    /// Starts `cmd`. Standard output is piped when `stdout` is true and
    /// discarded otherwise; standard error is always collected.
    pub(crate) fn start(mut cmd: Command, cancel: &CancelToken, stdout: bool) -> io::Result<Running> {
        cmd.stdout(if stdout { Stdio::piped() } else { Stdio::null() });
        cmd.stderr(Stdio::piped());
        let mut child = cmd.spawn()?;
        job::adopt(&child);
        let out = child.stdout.take();
        let input = child.stdin.take();
        let mut err = child.stderr.take().expect("stderr is piped");
        let stderr = std::thread::spawn(move || {
            let mut keep = Vec::new();
            let mut buf = [0u8; 8192];
            while let Ok(n) = err.read(&mut buf) {
                if n == 0 {
                    break;
                }
                keep.extend_from_slice(&buf[..n]);
                if keep.len() > STDERR_KEEP * 2 {
                    keep.drain(..keep.len() - STDERR_KEEP);
                }
            }
            if keep.len() > STDERR_KEEP {
                keep.drain(..keep.len() - STDERR_KEEP);
            }
            String::from_utf8_lossy(&keep).into_owned()
        });
        let child = Arc::new(Mutex::new(child));
        let done = Arc::new(AtomicBool::new(false));
        let watcher = {
            let (child, done, cancel) = (child.clone(), done.clone(), cancel.clone());
            std::thread::spawn(move || {
                while !done.load(Ordering::SeqCst) {
                    if cancel.is_cancelled() {
                        let _ = child.lock().map(|mut c| c.kill());
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            })
        };
        Ok(Running { child, done, watcher: Some(watcher), stderr: Some(stderr), stdout: out, stdin: input })
    }

    /// Kills the child now (used when the caller gives up on it).
    pub(crate) fn kill(&self) {
        let _ = self.child.lock().map(|mut c| c.kill());
    }

    /// Waits for the child to end. Returns its exit status and error output.
    pub(crate) fn wait(mut self) -> io::Result<(ExitStatus, String)> {
        drop(self.stdin.take());
        drop(self.stdout.take());
        let status = loop {
            // Poll so that the watcher can take the lock to kill the child.
            if let Some(status) = self.child.lock().expect("child lock").try_wait()? {
                break status;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        self.done.store(true, Ordering::SeqCst);
        if let Some(w) = self.watcher.take() {
            let _ = w.join();
        }
        let stderr = self.stderr.take().map(|h| h.join().unwrap_or_default()).unwrap_or_default();
        Ok((status, stderr))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if self.watcher.is_some() {
            // Dropped without wait(): the caller gave up, so the child goes.
            self.kill();
            let _ = self.child.lock().map(|mut c| c.wait());
            self.done.store(true, Ordering::SeqCst);
            if let Some(w) = self.watcher.take() {
                let _ = w.join();
            }
        }
    }
}

/// Runs a command to the end and returns its standard output.
pub(crate) fn output(cmd: Command, cancel: &CancelToken) -> io::Result<(ExitStatus, Vec<u8>, String)> {
    let mut run = Running::start(cmd, cancel, true)?;
    let mut out = Vec::new();
    if let Some(mut s) = run.stdout.take() {
        s.read_to_end(&mut out)?;
    }
    let (status, err) = run.wait()?;
    Ok((status, out, err))
}

#[cfg(windows)]
mod job {
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use std::sync::OnceLock;

    use win32job::{ExtendedLimitInfo, Job};

    /// One job for every child: closing its last handle (when the app ends,
    /// however it ends) kills whatever is still running in it.
    fn job() -> Option<&'static Job> {
        static JOB: OnceLock<Option<Job>> = OnceLock::new();
        JOB.get_or_init(|| {
            let mut info = ExtendedLimitInfo::new();
            info.limit_kill_on_job_close();
            Job::create_with_limit_info(&info).ok()
        })
        .as_ref()
    }

    pub(super) fn adopt(child: &Child) {
        if let Some(job) = job() {
            let _ = job.assign_process(child.as_raw_handle() as isize);
        }
    }
}

#[cfg(not(windows))]
mod job {
    pub(super) fn adopt(_child: &std::process::Child) {}
}
