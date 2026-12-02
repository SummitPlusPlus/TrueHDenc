# App step B3: the queue

Step B3 of `docs/APP-PLAN.md`, 2026-12-02, pull request #5. Code in `app/`
(`queue.rs`, `runner.rs`, `system.rs`, `logs.rs`, `ui/dialogs.slint`) and one
engine addition (`Plan.replace`). Built to the approved mockup's screens 5 and
6 and frames 7 to 11 (frames approved by Chris on 2026-12-02, PR #3).

## 1. How the queue behaves

- **The list is the queue.** Start takes every Ready file in the order the
  files were added (no Name sorting, open question in `docs/TODO.md`) and
  converts one at a time. Files with no new tracks become **Skipped** ("No new
  tracks"). Completed and Failed files are left alone: Retry failed is how a
  failed file runs again.
- **Statuses**: Ready, No changes, Queued, Encoding (Details "6 minutes
  remaining", bar in the Progress column), Completed, Failed (short reason in
  Details, the full message in the problem line), Skipped. Before the engine
  has an estimate, Details shows the step ("Encoding FLAC 7.1").
- **Status bar** while running: "Encoding file 3 of 10" on the left, "41
  minutes remaining" and the whole queue's bar on the right. The queue's
  fraction weighs each file by its length, so a short extra moves the bar
  less than a film; time left is elapsed × (1 − f) / f once f > 1 % and 3 s
  have passed (the engine does the same per file). Title bar "0:41
  remaining – DTS2TrueHD", progress on the taskbar button (`ITaskbarList3`).
- **Afterwards**: "Queue finished at 8:42 · 8 completed, 2 failed, 2 skipped"
  (zero counts other than completed are left out); after Stop, "Queue stopped
  at …". Once a file is Ready again, the status bar goes back to "12 files ·
  3 ready".
- **Toolbar**: Start (accent) while something is Ready or nothing has run;
  Stop in its place while running; Retry failed (accent when Start is hidden,
  as in screen 6) and Clear completed once a run left results. When done
  shows with Start for more than one file, and while running (the mockup has
  it on screens 4 and 5, not on 3 or 6).
- **Stop** stops the file being converted: the engine kills its programs and
  deletes the partial file and temporary tracks (A3), the UI waits for that
  (well under a second). The file goes back to Ready with "Stopped. Nothing
  was saved." in Details; queued files go back to Ready; completed files stay.
  Closing the window while a file is converted does the same.
- **Locked files**: the Audio tracks pane is greyed out (as on screen 5) for
  queued, encoding and completed files. Changing a stopped, skipped or failed
  file makes it Ready again. The file being converted can't be removed;
  queued ones can.
- **Files set up during a run** wait for the next Start: they aren't added to
  the running queue. That keeps "file 3 of 10" and the destination check
  honest; if Chris wants them to join, it's a small change (TODO).
- **Problem line** (screen 6) for a failed file, with Retry (queues that file
  and starts), Show log and Open file location (the source, since nothing
  was saved). A file that couldn't be read gets the pane with only the problem
  line; Retry reads it again and Show log has mkvmerge's or ffprobe's output.

## 2. When done and keeping the PC awake

- **When done**: Do nothing, Sleep, Shut down (HandBrake's choices less "Quit
  HandBrake", APP-PLAN). It runs only when the queue finishes by itself, not
  after Stop, failures or not. The countdown window (frame 8) counts 60
  seconds ("Your PC will shut down in 52 seconds", "The queue finished at
  8:42.", bar), with Shut down now / Sleep now and Cancel (the accent button,
  as drawn). It stays on top. After it has run or been cancelled the choice
  goes back to Do nothing, so a later queue doesn't shut the PC down unasked;
  the choice isn't saved between sessions for the same reason.
- **Sleep** calls `SetSuspendState(FALSE, FALSE, FALSE)`: sleep, not
  hibernate. (`rundll32 powrprof.dll,SetSuspendState` hibernates when
  hibernation is on, so it wasn't used.) **Shut down** runs Windows'
  `shutdown.exe /s /t 0`, as HandBrake does.
- **Keeping awake**: `SetThreadExecutionState(ES_CONTINUOUS |
  ES_SYSTEM_REQUIRED)` on the UI thread from Start to the end of the run
  (Settings, on by default); the display may still turn off. Changing the
  setting during a run applies at once.
- These are the app's only `unsafe` calls (`system.rs`, which allows it; the
  crate denies `unsafe` everywhere else). The `windows` crate 0.62 was
  already in the build through Slint's dependencies.

## 3. The dialogs (frames 7 to 10)

Each is a Windows window of its own (`ui/dialogs.slint`) with Windows' title
bar; the mockup drew the title bars. They aren't modal (Slint has no modal
windows); each opens once and comes back to the front.

- **Settings** (frame 7). "Add to the file name" changes the destination of
  every file whose destination is still the one the old text gave; typed
  destinations stay. Characters Windows doesn't allow in names are dropped,
  an empty box goes back to "(DTS2TrueHD)". The example line shows the
  selected (or first) file's new name. "If the file already exists": Ask,
  Replace, Keep both, Skip. The two checks map to the engine's `full_check`
  and `check_copies`. Saved in `data\settings.json` on OK.
- **Destination already exists** (frame 10), at Start, for each Ready file
  whose destination is there (when Settings say Ask): Replace, Keep both
  (Explorer's naming, "… (2).mkv", the first free number), Skip ("The
  destination already exists" in Details), Cancel (nothing starts). "Do this
  for the next 2 conflicts" applies the answer to the rest.
- **Replace** needed an engine change: `Plan.replace` lets the checks before
  Start accept an existing destination, and the final rename swaps the new
  file in only after it has been written and checked, so the old file stays
  through a Stop or a failure. Engine test
  `replace_keeps_the_old_file_until_the_new_one_is_checked`.
- **Show log** (frame 9): the job's log, one line per row, commands and the
  programs' output in the secondary colour, steps bold, the FAILED line red,
  in Consolas (Cascadia Mono isn't on every Windows 10). Copy (through
  `arboard`, already in Slint's build), Open log folder, Close. The engine now
  also logs "New track: FLAC 7.1 from track 1" lines.
- **Logs**: every job's log is saved as `data\logs\2026-12-02 08-42-10
  Prisoners (2013).log` next to the program (CRLF line ends), also for files
  that couldn't be read. Settings say "Saved in the logs folder next to
  DTS2TrueHD.exe." as drawn; the folder is inside `data`, which holds
  everything the portable app keeps.

## 4. Drag with no MKV (frame 11)

Dragging only files that are neither MKV files nor folders shows the dashed
outline over the whole content area with "Can't add these files" / "Only MKV
files and folders can be added." (Slint draws only solid borders, so the
dashes are 6 px rectangles.) Dropping adds nothing. winit still answers the
drag with "copy", so Explorer's cursor can't show "not allowed" (A1 §1).

## 5. Slint findings

- **A callback named `start` shadows `LayoutAlignment.start`.** Inside a
  component with `callback start()`, `alignment: start;` is read as the
  callback ("Callback must be called"). Write `LayoutAlignment.start`.
- **`close` is a built-in function name** for windows; a callback called
  `close` gives a warning and calls fail. Named `close-clicked`.
- **`min-height: self.preferred-height`** on a `Window` is a binding loop;
  dialogs keep their preferred height without it.
- **Each window has its own `Palette`.** Setting the colour scheme on the main
  window doesn't reach the dialogs; the startup check sets it on each (the
  real app follows Windows in every window).
- **The testing backend can be set up once per process**, so the window tests
  run one after another inside one `#[test]`.

## 6. Checks

- `cargo test -p dts2truehd`: 27 tests, among them `queue::tests` (order,
  statuses, Stop, Retry, Clear completed, conflicts, Keep both naming,
  trimmed destinations, wording) and `ui_tests::window`, which drives the
  window: Start without the tools (every job fails at once with "Can't find
  ffmpeg", which runs the whole queue), the problem line, Retry failed, a
  failed file made Ready by changing it, and screen 5's Stop and Clear
  completed.
- CI "App (Windows)": screens 1 to 6 and frames 7 to 11 in light and dark
  (`--screen running|done`, `--dialog settings|countdown|log|exists`; a
  dialog is drawn over the middle of the main window, without its title bar),
  and the film-like test file converted through the app's own queue with
  the shipped tools (`--add-tracks --start`): the new file must have a TrueHD
  and a FLAC track and the job's log the bit-for-bit check.
- Checked here (Linux, Skia, Xvfb): every screen and dialog in both themes.
  Not checkable without a real Windows screen: taskbar progress, keeping
  awake, Sleep and Shut down (B3 gate, a batch Chris runs from the zip).

## 7. Time

Estimate 120 to 180 minutes. Real: about 100 minutes of work (07:37 to
09:20 UTC), plus CI.
