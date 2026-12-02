# App step B2: file list and Audio tracks pane

Step B2 of `docs/APP-PLAN.md`, 2026-12-02. Code in `app/` (`editor.rs`,
`probing.rs`, `demo.rs`, `ui/tracks.slint`), one fix in `app-core`. What the
step built, where it differs from the approved mockup and why, and what we
learned about Slint on the way.

## 1. What the window does now

- **Reading files.** Every file added (Add files…, Add folder…, Explorer
  drop, "Open with") is read in the background by `app_core::probe`
  (mkvmerge `-J` and ffprobe), three files at a time, so a folder of films
  doesn't freeze the window. The result comes back to the UI thread through
  `slint::invoke_from_event_loop`. A file removed while it is read is simply
  dropped when its result arrives.
- **File list columns** as in the mockup: Duration (`h:mm:ss`), Size, Audio
  (the track players pick first: the first audio track marked default, else
  the first one, "DTS-HD MA 7.1, English"), New tracks ("FLAC 7.1, TrueHD
  7.1"), Status, Details. Statuses so far: **Ready** (new tracks set up),
  **No changes** (nothing added yet, secondary colour), **Failed** (red,
  with the reason in Details and its tooltip). Queued, Encoding, Completed
  and Skipped come with the queue (B3). While a file is being read its
  Status is empty; the mockup has no state for it and reading takes well
  under a second per file.
- **Status bar**: "No files", "1 file", "12 files · 6 ready".
- **Audio tracks pane**: shown when exactly one file is selected and it has
  been read; the first file added to a list with no selection is selected.
  Heading "Audio tracks" and the full path; columns Default, #, Codec,
  Format, Language, Track name; each source track followed by its new
  tracks (indented with the corner line), in the order the new file will
  have them (the engine puts each new track right after its source track).
- **Add FLAC / Add TrueHD** use the engine's `offer()`: off when the source
  track can't give that track, with the engine's reason as the tooltip; off
  without a tooltip once the copy is added. **Remove** on new tracks.
- **Default**: one radio button per audio row. Until the user picks one, the
  source's default track is shown and the plan keeps `DefaultAudio::Unchanged`
  (new tracks are never made default automatically, as the column's tooltip
  says). Removing the new track that was the default goes back to the
  source's default; removing an earlier new track keeps the default on the
  same track.
- **Track name** of each new track: "FLAC 7.1", "TrueHD 7.1" by default,
  editable. **Destination**: "<name> (DTS2TrueHD).mkv" next to the source,
  editable, Browse… opens the Save As dialog (rfd) in the destination's
  folder; ".mkv" is added if the name has no extension.
- The line above Destination names only what the file has: "Video,
  subtitles, chapters and attachments are copied over unchanged." / "Video,
  subtitles and chapters are…" / "Video is…" (the mockup's two variants).
- Each file keeps its own setup; switching files and back keeps every edit.

All of it except drawing lives in `editor.rs` (no Slint), tested without a
window. Start stays greyed out: it belongs to the queue (step B3).

## 2. Where the app differs from the mockup, on purpose

| Mockup | App | Why |
|---|---|---|
| DTS-HD HRA 6.1: Add TrueHD off, "Can't encode 6.1 to TrueHD. Use FLAC for this track." | On | The encoder writes 6.1 since step 7 and the Arc played it in Arc test 3. The tooltip text is the engine's and still appears for layouts TrueHD can't carry ("Can't encode 7.1 (wide) to TrueHD. Use FLAC for this track."). |
| AC-3 2.0 commentary: both buttons on | Both off, tooltip "Dolby Digital plays on the soundbar as it is. A copy would only be bigger." | Chris's decision of 2026-12-01 (AC-3, DD+, DD+ Atmos). |
| Start in the accent colour | Greyed out | Start does nothing until the queue (B3). |
| Name column shows a sort arrow | No sort | The list order is the queue order (open point in `docs/TODO.md`). |
| Radio buttons and text boxes drawn with browser controls | Windows-style radio drawn in `controls.slint`, Fluent `LineEdit` for text boxes (28 px high as in the mockup) | The mockup's controls stood in for the Windows ones. |

Labels the mockup only showed by example, and how the app writes them:
codec names "DTS-HD MA", "DTS-HD HRA", "DTS", "DTS:X", "TrueHD", "TrueHD
Atmos", "E-AC-3", "E-AC-3 Atmos", "AC-3", "FLAC", "PCM" plus the layout
("7.1", "5.1", "2.0", "1.0"; FFmpeg's name for layouts TrueHD can't carry,
"7.1 (wide)"); format "48 kHz, 24-bit", only the rate for AC-3 and E-AC-3,
whose bit depth means nothing; languages in English from the `isolang` crate
(ISO 639-1/639-3), with Matroska's bibliographic codes ("ger", "fre", "chi",
…) mapped first, "Undetermined" for "und", and a regional IETF tag added as
MKVToolNix shows it: "Spanish (es-419)". A file that can't be read says
"Not an MKV file", "Couldn't read the file" (the programs' own output belongs
in the log of step B3) or, without the tools, "Can't find ffprobe. Put it
back next to the app or download the app again."

## 3. Engine fix: files with cover art couldn't be read

Building the screens with the film-like test file of step A2 (which carries
a cover JPEG) showed **"Couldn't read the file"**: FFmpeg lists an image
attachment as a *video stream* with the `attached_pic` disposition, mkvmerge
doesn't list it as a track, and `probe` refused the file because the counts
differed ("mkvmerge lists 8 tracks, FFmpeg 9 streams"). Many rips carry a
`cover.jpg`, so the app would have refused them. `probe` (and the duration
check of the post-check) now skip `attached_pic` streams. The engine test
`cover_art_attachment` adds a cover to the remux fixture and converts it;
it fails without the fix. No conversion mark changes (`docs/CONVERSIONS.md`).

## 4. Slint findings

- **Typing breaks a text box's binding.** `text: row.name` on a `LineEdit`
  stops following `row.name` once the user types (the edit sets the
  property). The text box (`TextBox` in `tracks.slint`) therefore copies a
  new value in with `changed value => { self.text = root.value; }`. Typing
  only updates the plan, not the rows, so the box keeps its focus and caret;
  the Destination property is set to what was typed, so showing another file
  with the same destination still refreshes the box.
- **`changed` handlers run in the event loop**, not when the property is
  set. UI tests call `slint::platform::update_timers_and_animations()` after
  each action to let them run.
- **UI tests need debug info.** `i-slint-backend-testing`'s `ElementHandle`
  finds elements only when the UI is compiled with
  `CompilerConfiguration::with_debug_info(true)`; `build.rs` turns it on for
  every profile except release. A `Text` element is found by its text as an
  accessible label too, so the tests look for controls (role other than
  text).
- **Tooltips** come from Slint 1.19's `Tooltip` element, also on greyed-out
  buttons (the tooltip has its own hover area). Not yet seen on a real
  Windows screen (CI has none).

## 5. Checks

- `cargo test -p dts2truehd`: 19 tests, among them `editor::tests` (rows,
  defaults, names, columns, languages) and `ui_tests::track_editor`, which
  drives the real window through Slint's testing backend: clicks Add
  TrueHD, the Default radio button and Remove, types a track name and a
  destination, switches files and back.
- CI job "App (Windows)" draws the mockup's screens 1 to 4 in light and
  dark (`--startup-check … --screen single|setup`, the mockup's sample files
  from `demo.rs`, everything else the real code) and the film-like test file
  read by the shipped ffprobe and mkvmerge (`--add-tracks`): artifact
  `app-screens`. The zip now carries the `tools` folder, so the build reads
  files on a PC.
- Checked here (Linux, Skia, Xvfb) with the test file made from the disc
  clips: DTS-HD MA 7.1, TrueHD 7.1 and AC-3 rows, buttons and names as
  expected.

## 6. Time

Estimate 120 to 180 minutes. Real: about 85 minutes of work (06:58 to
08:25 UTC), plus CI.
