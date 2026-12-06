//! `DTS2TrueHD.exe --startup-check out.png [files…]`: measures how long the
//! window takes to its first drawn frame, saves that frame as a PNG and quits.
//! Used in step A1 to choose the renderer (start time and how sharp text is),
//! run once per renderer with `SLINT_BACKEND=winit-skia`, `winit-femtovg` or
//! `winit-software`, and by CI to show that the program starts and draws.
//! Writes `out.png` and `out.json` with the timings.
//!
//! Step B2 adds `--screen single|setup` (the mockup's sample files, see
//! `demo.rs`) and `--add-tracks` (once the files are read, add every new
//! track the audio tracks offer; since app 0.2 also Replace on the first
//! track that recommends E-AC-3), so CI can draw each screen of the mockup
//! in both themes. App 0.2 adds `--screen add-or-replace|replaced` (the
//! "Add or Replace" mockup).
//!
//! Step B3 adds `--screen running|done` (screens 5 and 6) and `--dialog
//! settings|countdown|log|exists` (frames 7 to 10): the dialog is opened as
//! well and drawn over the middle of the main window in the picture. Its
//! title bar is Windows' own, so it isn't in the picture. `--start` presses
//! Start once the files are set up and takes the picture when the queue has
//! finished: CI converts its test film with the app this way.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::ComponentHandle;

use crate::AppWindow;

/// Draws a second window (a dialog) for the picture.
pub type Snapshot = Box<dyn Fn() -> Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>>>;

/// `ready` says when the window shows what it should (every file read).
pub fn arm(
    app: &AppWindow,
    started: Instant,
    out: PathBuf,
    renderer: String,
    ready: Box<dyn Fn() -> bool>,
    over: Option<Snapshot>,
    max_wait: Duration,
) {
    let first_frame: Rc<Cell<Option<Duration>>> = Rc::new(Cell::new(None));
    let ff = first_frame.clone();
    let notifier = app.window().set_rendering_notifier(move |state, _| {
        if matches!(state, slint::RenderingState::AfterRendering) && ff.get().is_none() {
            ff.set(Some(started.elapsed()));
        }
    });
    let notifier_ok = notifier.is_ok();

    // Wait for the first frame, then a moment longer so the frame saved is
    // the settled one, and take it.
    let weak = app.as_weak();
    let timer = Rc::new(slint::Timer::default());
    let t = timer.clone();
    let event_loop_at = Instant::now();
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(20), move || {
        let waited = event_loop_at.elapsed();
        let frame = first_frame.get();
        if frame.is_none() && notifier_ok && waited < Duration::from_secs(30) {
            return;
        }
        if waited < frame.unwrap_or_default() + Duration::from_millis(500) {
            return;
        }
        if !ready() && waited < max_wait {
            return;
        }
        t.stop();
        let Some(app) = weak.upgrade() else { return };
        let result = save(&app, &out, &renderer, frame, notifier_ok, over.as_ref());
        if let Err(e) = result {
            let _ = std::fs::write(out.with_extension("error.txt"), e.to_string());
        }
        let _ = slint::quit_event_loop();
    });
    // The timer's closure holds the timer, which keeps it running after
    // this function returns; it stops itself when the check ends.
    drop(timer);
}

fn save(
    app: &AppWindow,
    out: &PathBuf,
    renderer: &str,
    frame: Option<Duration>,
    notifier_ok: bool,
    over: Option<&Snapshot>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut shot = app.window().take_snapshot()?;
    if let Some(dialog) = over.and_then(|f| f()) {
        paste_centered(&mut shot, &dialog);
    }
    let file = std::fs::File::create(out)?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), shot.width(), shot.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(shot.as_bytes())?;

    let json = serde_json::json!({
        "renderer": renderer,
        "first_frame_ms": frame.map(|d| d.as_secs_f64() * 1000.0),
        "rendering_notifier": notifier_ok,
        "scale_factor": app.window().scale_factor(),
        "width": shot.width(),
        "height": shot.height(),
    });
    std::fs::write(out.with_extension("json"), serde_json::to_vec_pretty(&json)?)?;
    Ok(())
}

/// Puts `top` in the middle of `base`, with a one-pixel grey frame around
/// it as Windows draws one.
fn paste_centered(
    base: &mut slint::SharedPixelBuffer<slint::Rgba8Pixel>,
    top: &slint::SharedPixelBuffer<slint::Rgba8Pixel>,
) {
    let (bw, bh) = (base.width() as usize, base.height() as usize);
    let (tw, th) = (top.width() as usize, top.height() as usize);
    let x0 = bw.saturating_sub(tw) / 2;
    let y0 = bh.saturating_sub(th) / 2;
    let frame = slint::Rgba8Pixel { r: 0x8A, g: 0x8A, b: 0x8A, a: 0xFF };
    let src = top.as_slice();
    let dst = base.make_mut_slice();
    for y in 0..th.min(bh) {
        for x in 0..tw.min(bw) {
            let (dx, dy) = (x0 + x, y0 + y);
            if dx >= bw || dy >= bh {
                continue;
            }
            let edge = x == 0 || y == 0 || x + 1 == tw || y + 1 == th;
            dst[dy * bw + dx] = if edge { frame } else { src[y * tw + x] };
        }
    }
}
