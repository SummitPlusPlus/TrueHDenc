//! What the queue asks of Windows: keep the PC awake while encoding, the
//! progress on the taskbar button, sleep or shut down when the queue is done
//! ("When done"), and opening Explorer at a folder or a file.
//!
//! The Windows calls are the only `unsafe` code of the app (the crate denies
//! it everywhere else): each is one documented Win32 or COM call with plain
//! arguments. On other systems (development builds) they do nothing, except
//! opening folders.

#![cfg_attr(windows, allow(unsafe_code))]

use std::path::Path;

/// Keeps the PC from going to sleep while `on` (the display may still turn
/// off, as HandBrake does it). Works for the thread that calls it, the UI
/// thread, until it is called again with `false` or the app ends.
pub fn keep_awake(on: bool) {
    #[cfg(windows)]
    {
        use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
        let flags = if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS };
        // SAFETY: takes flags only; returns the previous state.
        unsafe {
            SetThreadExecutionState(flags);
        }
    }
    #[cfg(not(windows))]
    let _ = on;
}

/// Puts the PC to sleep (not hibernate), as "When done: Sleep".
pub fn sleep() -> std::io::Result<()> {
    #[cfg(windows)]
    {
        // SAFETY: three flags; false = sleep, not forced, wake events allowed.
        let ok = unsafe { windows::Win32::System::Power::SetSuspendState(false, false, false) };
        if ok {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    }
    #[cfg(not(windows))]
    Err(std::io::Error::other("sleep is only available on Windows"))
}

/// Shuts the PC down, as "When done: Shut down" (Windows' own shutdown.exe,
/// as HandBrake does it).
pub fn shut_down() -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("shutdown.exe")
            .args(["/s", "/t", "0"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
    }
    #[cfg(not(windows))]
    Err(std::io::Error::other("shut down is only available on Windows"))
}

/// Opens Explorer at a folder ("Open log folder").
pub fn open_folder(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
}

/// Opens Explorer at the file's folder with the file selected ("Open file
/// location"); the folder alone if the file isn't there.
pub fn show_in_folder(file: &Path) {
    if !file.exists() {
        if let Some(dir) = file.parent() {
            open_folder(dir);
        }
        return;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Explorer wants `/select,"path"` as one argument, quoted its own way.
        let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", file.display())).spawn();
    }
    #[cfg(not(windows))]
    if let Some(dir) = file.parent() {
        open_folder(dir);
    }
}

/// The progress shown on the app's taskbar button.
#[derive(Default)]
pub struct Taskbar {
    #[cfg(windows)]
    list: Option<windows::Win32::UI::Shell::ITaskbarList3>,
}

impl Taskbar {
    /// `Some(0.0..=1.0)` shows a green bar, `None` removes it.
    pub fn set(&mut self, window: &slint::Window, progress: Option<f64>) {
        #[cfg(windows)]
        set_windows(self, window, progress);
        #[cfg(not(windows))]
        let _ = (window, progress);
    }
}

#[cfg(windows)]
fn set_windows(taskbar: &mut Taskbar, window: &slint::Window, progress: Option<f64>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::{ITaskbarList3, TaskbarList, TBPF_NOPROGRESS, TBPF_NORMAL};

    let handle = window.window_handle();
    let Ok(handle) = handle.window_handle() else { return };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    let hwnd = HWND(h.hwnd.get() as *mut core::ffi::c_void);
    if taskbar.list.is_none() {
        // SAFETY: COM is initialised on the UI thread by winit (OLE, for drag
        // and drop); creating the shell's taskbar object takes no arguments.
        let list: windows::core::Result<ITaskbarList3> =
            unsafe { CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER) };
        let Ok(list) = list else { return };
        // SAFETY: required once before the other calls.
        if unsafe { list.HrInit() }.is_err() {
            return;
        }
        taskbar.list = Some(list);
    }
    let Some(list) = &taskbar.list else { return };
    // SAFETY: `hwnd` is this app's own top-level window, alive while the
    // Slint window exists.
    unsafe {
        match progress {
            Some(p) => {
                let _ = list.SetProgressState(hwnd, TBPF_NORMAL);
                let _ = list.SetProgressValue(hwnd, (p.clamp(0.0, 1.0) * 1000.0) as u64, 1000);
            }
            None => {
                let _ = list.SetProgressState(hwnd, TBPF_NOPROGRESS);
            }
        }
    }
}
