# App step A1: window, file list, Explorer drag and drop

Step A1 of `docs/APP-PLAN.md`, 2026-12-01. Code in `app/`, pull request #22.
What we learned building the Slint skeleton, for the steps that follow.

## 1. Explorer drag and drop works through winit's own events

Slint 1.19.1 doesn't pass drops from other apps to its winit backend (only
the Qt backend has them). The `unstable-winit-030` feature gives
`WinitWindowAccessor::on_winit_window_event`, a filter that sees every winit
`WindowEvent` before Slint does. Read in the Slint 1.19.1 source
(`i-slint-backend-winit`):

- Slint never calls `with_drag_and_drop`, so winit's default applies: on
  Windows winit registers an OLE `IDropTarget` for the window.
- winit 0.30.13 reports a drag as one `HoveredFile(PathBuf)` per path when it
  enters, then `HoveredFileCancelled` when it leaves, or one
  `DroppedFile(PathBuf)` per path on drop. All `DroppedFile` events of one
  drop arrive before control returns to the event loop, so the app collects
  them and adds them together on a zero-length timer (`app/src/main.rs`).
- The filter can be registered before the window is shown (it is stored on
  Slint's window adapter, which exists from `AppWindow::new()`).
- Because the hover events carry every path, the overlay can say what will be
  added ("Add 2 files and 1 folder") without any Win32 code. The Win32
  `IDropTarget` fallback from the plan isn't needed.
- Limit: winit always answers the drag with "copy", so Explorer's cursor
  can't show "not allowed" for a drag with no MKV file. The overlay says
  "Only MKV files can be added" instead (wording to confirm in step B1).
- Windows blocks drops from Explorer onto a program running as administrator
  (UIPI). The manifest asks for `asInvoker`; the readme mentions it.

Verified: unit tests for the event sequence and wording (`app/src/drop.rs`);
the overlay drawn in light and dark (`--startup-check … --drag`); the real
Explorer drop on Chris's PC is the gate of this step (section 6).

## 2. Accent colour and dark mode come from Slint

Slint 1.19 reads the Windows accent with `DwmGetColorizationColor` when the
window is created and its Fluent palette "accentifies" its own accent shades:
it keeps Fluent's lightness and takes the hue and chroma of the Windows
colour (`widgets/fluent/styling.slint`). With the Windows default accent that
gives exactly the mockup's #005FB8 (light) and #60CDFF (dark), so the app
uses `Palette.accent-background` instead of reading the registry or WinRT
itself. Light and dark follow winit's theme, which changes live.

Limit: Slint reads the accent only when the window opens (winit consumes
`WM_SETTINGCHANGE`), so a new accent shows after the app is restarted.

The selected-row colour is the accent at 10 % (light) or 14 % (dark) over
the list, which reproduces the mockup's #E5EEF8 and comes close to its
#353C45 while following any accent.

## 3. Lints: the workspace's `forbid(unsafe_code)` and Slint

Slint's generated UI code uses `#[allow(unsafe_code)]` locally, which
`forbid` rejects (E0453). The app crate sets `unsafe_code = "deny"` instead:
our own code still can't use `unsafe`, the generated code can. The encoder
crates keep `forbid`.

## 4. Portable storage

Chris, 2026-12-01: a portable zip, fully self-contained, settings next to the
exe. The app keeps everything in `data\` next to `DTS2TrueHD.exe`
(`app/src/portable.rs`): `data\settings.json` (window size, last folder of
the dialogs) now, logs in `data\logs\` from step A3/B3. Writes go through a
temporary file and a rename. If the folder can't be written (for example
under Program Files) the app still runs, it just doesn't keep settings.

## 5. Renderer: Skia, not yet measured on a real PC

The plan asked for the renderer to be chosen by measurement: start time and
how sharp text is. The program has `--startup-check out.png [--theme dark]
[--drag] [paths]`: it records the time from `main` to the first frame
presented (Slint's rendering notifier), saves the window through
`Window::take_snapshot` and quits. CI runs it with all three renderers in
light and dark (job "App (Windows)", artifact `app-startup-check`).

What CI can and can't tell (run of PR #22, 2026-12-01):

- The GitHub Windows runner has no screen: with Skia and FemtoVG the window
  never presents a frame (`first_frame_ms` stays empty after 30 s), and the
  software renderer has no rendering notifier at all. So **start time can't
  be measured in CI**.
- `take_snapshot` still draws the window off screen. The Skia and FemtoVG
  pictures are byte-identical, so on the runner both fall back to the same
  CPU path; they say nothing about GPU text. The software renderer's text is
  visibly lighter and thinner than that path (Segoe UI, 13 px).
- What CI does prove: the program starts on Windows, finds Segoe UI, lays out
  the mockup's window, and draws both themes.

Decision (2026-12-01): **Skia as the default, untested on a real PC.** Why
Skia: it is the renderer Slint recommends for desktop apps, it draws text
with Skia's own rasteriser (the best-looking of the three in Slint's
documentation and in the Linux pictures of this step), and it falls back by
itself from the GPU (wgpu, then OpenGL) to software drawing on a PC without a
usable graphics driver (`i-slint-renderer-skia` 1.19.1, `lib.rs`). Its cost
is size: `DTS2TrueHD.exe` is 24.8 MB with all three renderers built in.
Chris doesn't want the app run on his PC for us (2026-12-01), so the
comparison waits until he tries a zip himself; `SLINT_BACKEND=winit-femtovg`
(or `winit-software`) set before starting the program switches renderer
without a new build. Once measured, the two unused renderers can be left out
of the build, which makes the exe smaller.

## 6. Gate

Chris drops MKV files and a folder from Explorer onto the window, the files
appear, the window follows his theme and accent. CI green. The build for it:
`DTS2TrueHD-windows-x64-460b7e5.zip` in the project files (`app-a1/`), from
the CI run of PR #22.

## 7. Time

Estimate 60 to 90 minutes. Real: about 60 minutes of work (18:31 to 19:30
UTC), plus 22 minutes of CI for the Windows job (release build with Skia is
9 minutes of it).
