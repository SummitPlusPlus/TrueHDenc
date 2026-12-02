//! `DTS2TrueHD.exe --startup-check out.png [files…]`: measures how long the
//! window takes to its first drawn frame, saves that frame as a PNG and quits.
//! Used in step A1 to choose the renderer (start time and how sharp text is),
//! run once per renderer with `SLINT_BACKEND=winit-skia`, `winit-femtovg` or
//! `winit-software`, and by CI to show that the program starts and draws.
//! Writes `out.png` and `out.json` with the timings.
//!
//! Step B2 adds `--screen single|setup` (the mockup's sample files, see
//! `demo.rs`) and `--add-tracks` (once the files are read, add every new
//! track the first audio track offers), so CI can draw each screen of the
//! mockup in both themes.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::ComponentHandle;

use crate::AppWindow;

/// `ready` says when the window shows what it should (every file read).
pub fn arm(app: &AppWindow, started: Instant, out: PathBuf, renderer: String, ready: Box<dyn Fn() -> bool>) {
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
        if !ready() && waited < Duration::from_secs(60) {
            return;
        }
        t.stop();
        let Some(app) = weak.upgrade() else { return };
        let result = save(&app, &out, &renderer, frame, notifier_ok);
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
) -> Result<(), Box<dyn std::error::Error>> {
    let shot = app.window().take_snapshot()?;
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
