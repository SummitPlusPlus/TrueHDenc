# Build plan: the Windows app

Status: written 2026-12-01. **Phase 1 released by Chris on 2026-12-01**
(GO with his answers to section 6: full bit-for-bit check on by default; Add
FLAC / Add TrueHD disabled on AC-3, DD+ and DD+ Atmos tracks; a portable zip,
fully self-contained, with settings in a folder next to the exe). Phases 2 and
3 wait for their own GO. Step log at the end of this file. Step A3 (conversion engine) done:
`app-core/`, `docs/research/app-engine.md`. The new file is written by
**mkvmerge**, not FFmpeg (section 2, "Remuxing fidelity").

The encoder is finished (`docs/ENCODER-PLAN.md`, steps 0 to 8 merged, Arc test 3
passed on 2026-12-01 for 7.1, 5.1 and 6.1). This plan turns it into the app
described in `docs/PLAN.md` (part 2) and drawn in the approved mockup
(https://claude.ai/artifact/Ha4uhBH2R5dCT14fQNoCQW, wording in
`/mnt/project-files/mockup/text-pass.md`).

Every step is one short thread, one pull request the thread merges itself, and
a gate that must be met before the next step that depends on it starts. Steps
are grouped into phases so Chris can release one phase at a time, as with the
encoder.

## 1. Try a movie now (faster interim option)

> **Faster interim option, not the app.** Three commands in a Command Prompt.
> It has none of the app's checks (no free-space check, no automatic post-check,
> no cleanup on failure), and the FFmpeg it uses is a third-party build, not
> ours. Use it to hear one film on the Arc while the app is built.

What you need on the Windows PC:

- `thdenc.exe` from `thdenc-windows/thdenc-windows-x64.zip` in the project files
  (the CI build of PR #18, the same program Arc test 3 used).
- A Windows FFmpeg build, for example the "release essentials" build from
  gyan.dev or a BtbN "lgpl" build (both linked from ffmpeg.org). Any FFmpeg from
  6.1 on has what the recipe needs. Our own Windows FFmpeg is step A2 below.

Run in **Command Prompt** (`cmd.exe`), not Windows PowerShell 5.1: PowerShell
before 7.4 passes data between two programs as text and damages the audio.

```bat
rem 1. List the audio tracks; note the position of the DTS-HD MA track (0 = first audio track).
ffprobe -v error -select_streams a -show_entries stream=index,codec_name,profile,channel_layout,bits_per_raw_sample:stream_tags=language,title -of compact "Movie.mkv"

rem 2. Decode that track and encode it to TrueHD (pcm_s24le for a 24-bit source, pcm_s16le for 16-bit).
ffmpeg -v error -i "Movie.mkv" -map 0:a:0 -c:a pcm_s24le -f wav - | thdenc - -o "Movie.thd"

rem 3. Write a new file: everything from the movie, plus the TrueHD track as the last audio track.
rem    N = number of audio tracks the movie already has (the new track's audio position).
ffmpeg -v error -i "Movie.mkv" -i "Movie.thd" -map 0 -map 1:a -c copy -default_mode passthrough ^
  -metadata:s:a:N language=eng -metadata:s:a:N "title=TrueHD 7.1" -disposition:a:N 0 ^
  "Movie (DTS2TrueHD).mkv"
```

To make the new track the default, add `-disposition:a:0 0 -disposition:a:N default`
(the first number is the track that is default today). `thdcheck Movie.thd`
checks the stream before step 3 if wanted.

**Checked here on 2026-12-01** (Linux, FFmpeg 6.1.1, `thdenc` from main, the
one-minute `samples/sample_7.1_DTS-HD-MA.mka`): the pipe works (WAV from a pipe
has no length, `thdenc` reads to the end); the stream gets PASS from `thdcheck`
with no finding; the new file has the DTS-HD MA and the TrueHD 7.1 track with
the language, title and default flags as set; the TrueHD track decodes to
exactly the source's 32-bit PCM (same MD5). Speed: 60 s of 7.1 took 7.9 s on
4 cores, so a two-hour film takes about 15 minutes on 4 cores, less on more.
The disk needs room for the new file (source size plus about 2 to 4 GB for a
two-hour 7.1 track) and the `.thd` (2 to 4 GB, delete it afterwards).

**Where this fits:** this is the earliest point Chris can play a real film. It
doubles as a first real-movie Arc check (section 5): a whole film from start to
end, with seeking, which Arc test 3 did not cover.

## 2. How the app works

Same as `docs/PLAN.md` part 2; these are the choices this plan makes, with why.

**Processes.** The app runs our own `ffprobe.exe` and `ffmpeg.exe` as child
processes (no linking, as planned) and links the `thdenc` library through its
frozen interface (`encoder/INTERFACE.md`). Children start without a console
window and sit in a Windows job object, so they end when the app ends, even
after a crash.

**One file, two passes.**

1. *Encode pass.* For each new TrueHD track, `ffmpeg` decodes the source track
   to PCM on its standard output (exact bit depth, explicit layout, the
   fixed-point DTS decoder via `-flags bitexact` as `docs/CONVERSIONS.md`
   requires); the app feeds it to `thdenc::Encoder`, whose sink is a temporary
   `.thd` next to the destination. Why a file and not a pipe into the mux:
   `Encoder::finish` goes back to fill in the peak rate and arrival times, so
   the stream is only complete at the end. New FLAC tracks are encoded by
   FFmpeg in the same pass where possible, into a temporary `.mka`.
2. *Mux pass.* One `ffmpeg -c copy` writes the new file from the source and
   the temporary tracks, with `-default_mode passthrough` so every track keeps
   exactly the default flag the user chose (checked above: without it FFmpeg's
   Matroska writer can set flags of its own). It writes to `<name>.partial`
   and renames at the end; on Stop or failure the partial file and the
   temporary tracks are deleted, so "Nothing was saved" in the mockup is true.

**Track order in the new file** is the order the Audio tracks pane shows: each
new track right after its source track. Other streams keep their order.

**What each source track offers** follows `docs/CONVERSIONS.md`. Add TrueHD is
enabled when `Layout::from_channel_mask` accepts the track's layout (mono to
7.1, including 6.1 now), with the tooltip text kept from the mockup but naming
the real reason (for example "Can't encode 7.1 (wide) to TrueHD. Use FLAC for
this track."). Hexagonal and 6.1(back) sources are reordered to the side-pair
order as the TODO says.

**Checks.** Before Start: free space on the destination drive (source size
plus the new tracks' estimated size) and a destination that doesn't exist yet.
After each file: `ffprobe` on the new file (every source stream present, each
new track's codec, channels, layout, sample rate and bit depth as planned,
duration within one frame, default flags as chosen), the encoder's `Summary`,
and, if Chris chooses it (question 2), a full decode of each new track compared
bit for bit with the source track. A difference fails the file with the
mockup's wording ("FLAC track came out as 5.1 instead of 7.1").

**Progress and time remaining** come from the encoder's `on_progress` (TrueHD)
and `ffmpeg -progress pipe:1` (FLAC and mux), weighted by measured speed per
pass. Shown in the file row, the status bar, the title bar ("0:41 remaining")
and the Windows taskbar button. While a queue runs the app keeps Windows from
sleeping (`SetThreadExecutionState`, as HandBrake does).

**Remuxing fidelity.** *Decided in step A3 (2026-12-01): mkvmerge writes the
new file.* On a test film with Dolby Vision, PGS, attachments and IETF language
tags, FFmpeg's Matroska writer turned "es-419" into "spa", kept one chapter
language of two and dropped a tag; mkvmerge kept everything, and both kept
every packet (`docs/research/app-engine.md` §1). Chris had suggested mkvmerge
the same day. The rest of this paragraph is the original plan: FFmpeg's Matroska writer is what Arc tests 1 to 3 used
and Plex played. Real films carry more than our test clips (Dolby Vision and
HDR10+ data, PGS subtitles, attachments, chapters, tags, IETF language codes),
so step A3 compares source and output stream by stream on real films. If FFmpeg
drops something that matters, the fallback is bundling `mkvmerge` for the mux
pass only; that would be a separate decision for Chris.

**UI.** Slint 1.19.1 (latest, 2026-11-24), Fluent style, light and dark from
Windows, the user's accent colour read from Windows. Slint still only accepts
drops from other apps with its Qt backend, not with winit (checked in its
changelog up to 1.19.1), so Explorer drag and drop goes through the
`unstable-winit-030` hook as planned; if that hook can't deliver what the drop
overlay needs (the file count while hovering), the fallback is the Win32
`IDropTarget` interface on the window handle. Native Add files…, Add folder…
and Browse… dialogs via `rfd`. About dialog with "About Slint".

## 3. Steps

Models: **Opus 5.5 for every step**; there is no codec work in this plan. Fable
is only needed if the encoder itself has to change (for example the open
downmix-loudness question in `docs/TODO.md`). "Effort" is the thread's effort
level; per Chris's rule, steps marked high are where high is worth it.

Estimates are agent work per step, without CI waits. For calibration: the
encoder plan estimated 6 to 10 hours and took about 9.9 hours (steps 0 to 8,
step log in `docs/ENCODER-PLAN.md`), with the overruns in steps that grew test
setups. The ranges below assume the same.

### Phase 1: foundation and engine

| Step | What | Why | Gate | Estimate | Model, effort |
|---|---|---|---|---|---|
| **A1** App skeleton | `app/` crate in the workspace: Slint window with the mockup's title bar, toolbar and empty state; Explorer drop through the winit hook (fallback `IDropTarget`); Add files… / Add folder…; light, dark and accent colour; renderer chosen by measurement (Skia vs FemtoVG: text sharpness, start time); About dialog with About Slint; Windows CI build and zip. | Proves the two Slint risks (Explorer drop, native look) before anything depends on them. | Chris drops MKVs and a folder from Explorer, the paths appear, the window follows his theme and accent. CI green. | 60 to 90 min | Opus 5.5, medium |
| **A2** Our FFmpeg for Windows | `ffmpeg.exe` and `ffprobe.exe` cross-built in CI from the pinned FFmpeg commit with `patches/` (mingw-w64, static, LGPL only), the Linux configure list widened to what copying real films needs (all demuxers' parsers and bitstream filters for copy, audio decoders of every source row). | The app ships one FFmpeg we know, with our decoder patch, instead of a third-party build. | On the Windows runner: decoding every reference clip gives the same PCM as the Linux build (MD5); a test MKV with video, subtitles, chapters and attachments copies through unchanged. | 45 to 90 min | Opus 5.5, medium |
| **A3** Conversion engine | `app-core` library with no UI: ffprobe model, which targets each track offers, job plan (order, default, names, language), the two passes, Stop, cleanup, free-space and destination checks, post-check, logs; a small test command line on top. CONVERSIONS.md rows updated to "via the app". | All conversion logic gets tested in CI without a window; the UI only shows it. | CI end to end on Linux and Windows: every source row of CONVERSIONS.md gives the expected new tracks, each decodes bit for bit to its source, every other stream copies unchanged (packet hashes), default flags as set, Stop leaves no files, Unicode and long paths work. Then the fidelity check on 2 or 3 of Chris's real films (section 5). | 150 to 240 min | Opus 5.5, **high** |

A1 and A2 run in parallel. A3 starts with A2 (CI's Linux FFmpeg is enough until
A2's Windows build lands).

**Milestone after phase 1:** the test command line of A3 converts a film with
our FFmpeg and all the app's checks, which replaces the section 1 recipe.

### Phase 2: the app as drawn

| Step | What | Why | Gate | Estimate | Model, effort |
|---|---|---|---|---|---|
| **B1** Mockup additions | Frames in the approved canvas, in its exact style, for what it doesn't show yet: Settings, the "When done" countdown before sleep or shutdown, "Show log", "Destination already exists". No change to the approved screens. | The rule is no invented screens; these four have to be drawn before they're built. | Chris approves the frames. | 30 to 45 min | Opus 5.5, medium |
| **B2** File list and track editor | The approved screens wired to the engine: file table, Audio tracks pane, Add FLAC / Add TrueHD, Remove, Default radio, editable Track name, Destination + Browse…, drop overlay, statuses, every text from the mockup's second text pass. | The main screens, built to match the mockup. | Side-by-side screenshots of each mockup screen in light and dark next to the app, reviewed by Chris; Slint UI tests for the editor. | 120 to 180 min | Opus 5.5, medium |
| **B3** Queue | Start / Stop, Retry failed, Clear completed, progress in row, status bar, title bar and taskbar, error panel with Show log and Open file location, When done (Do nothing, Sleep, Shut down), Settings, staying awake while encoding. | Batch processing as planned, with Stop keeping finished files. | A batch of the sample clips on Chris's PC: Stop mid-file keeps completed files and deletes the partial one, Retry failed works, When done shows the countdown. | 120 to 180 min | Opus 5.5, medium |

B1 can run during phase 1. B2 needs A1, A3 and B1's approval for the
dialogs it touches; B3 needs B2.

### Phase 3: release

| Step | What | Why | Gate | Estimate | Model, effort |
|---|---|---|---|---|---|
| **C1** Release | Portable zip from CI (app, `ffmpeg.exe`, `ffprobe.exe`, `mkvmerge.exe` (the muxer since A3), licences and notices for FFmpeg LGPL, MKVToolNix GPL, Slint, `thdenc` Apache-2.0, a short readme), tag `app-v0.1.0`; CONVERSIONS.md and TODO.md updated. | One download Chris unzips and runs. | Zip runs on a clean Windows account; the real-movie Arc test below passes. | 45 to 60 min | Opus 5.5, medium |

### Totals

About 9.5 to 15 hours of agent work across 7 threads, all on Opus 5.5, no
Fable. Chris's own time: about 5 min (A1), 10 min (B1), 10 min (B2), 15 min
(B3), 45 min (real-movie test), plus the section 1 recipe if he tries it.

## 4. Gates at a glance

```
now ─ section 1 recipe (Chris, optional) ─ first real film on the Arc
GO phase 1 ─ A1 ∥ A2 ─ A3 ─ fidelity check on real films
GO phase 2 ─ B1 (Chris approves frames) ─ B2 (Chris reviews look) ─ B3 (Chris runs a batch)
GO phase 3 ─ C1 ─ real-movie Arc test ─ app-v0.1.0
```

## 5. Where real films and the Arc come in

1. **Now, optional:** the section 1 recipe on one film Chris picks.
2. **After A3:** fidelity check on 2 or 3 of Chris's films with different
   features (one with Dolby Vision or HDR10+, one with PGS subtitles and
   attachments). The thread converts them on Chris's PC through Remote Control
   (nothing is uploaded), compares source and output with `ffprobe` (streams,
   flags, languages, side data such as Dolby Vision configuration, chapters,
   attachments, tags) and reports anything that changed.
3. **After C1, the real-movie Arc test** (replaces nothing, adds what Arc test 3
   didn't cover). On Plex to the Arc Ultra: the Sonos app shows Dolby TrueHD
   7.1 (and FLAC 7.1 as multichannel PCM); start, seek forward and back, pause,
   chapter skip, switch between the DTS-HD and the new track and back, play the
   last minutes to the end; subtitles still listed; Plex still shows Dolby
   Vision or HDR where the source had it. A result sheet in the style of the
   earlier tests comes with the release.

## 5b. Later plans (each waits for its own GO)

- **Dolby target per kind of DTS** (2026-12-05): Chris's chain plays no DTS at all.
  DTS-HD MA / DTS:X / HRA 7.1 → TrueHD; lossy DTS (5.1 core, DTS-ES, 96/24, Express,
  HRA 5.1) → Dolby Digital Plus (E-AC-3) 5.1. `docs/research/dolby-targets-per-dts-type.md`.
- **Leave the original track out** (2026-12-05): `docs/research/drop-original-track.md`.

## 6. Questions for Chris with the GO

1. **GO for phase 1** (A1, A2, A3)? Phases 2 and 3 would wait for their own GO,
   as with the encoder.
2. **Check after encoding:** quick check (ffprobe: codec, channels, layout,
   duration, flags) or also a full bit-for-bit check of each new track against
   its source (adds about a third more time per file)? Recommended: full check
   on by default, with a Settings option to turn it off.
3. **Lossy Dolby source tracks** (AC-3, DD+, DD+ Atmos): the mockup shows Add
   FLAC / Add TrueHD enabled on them, but CONVERSIONS.md marks them ❌ (the Arc
   plays them already; a copy is only bigger). Recommended: buttons disabled
   with a tooltip, same look as the 6.1 tooltip in the mockup.
4. **Packaging:** portable zip (recommended: no installer, unzip and run) or an
   installer? Either way the app is unsigned, so Windows SmartScreen asks once
   ("More info", "Run anyway") unless a code-signing certificate is bought.
5. **Real films for the fidelity check after A3:** which 2 or 3 (ideally one
   with Dolby Vision or HDR10+, one with PGS subtitles)? Only the file names
   are needed now; the check runs on your PC, nothing is uploaded.

## 7. Step log

| Step | Thread | Estimate | Real time | Notes |
|---|---|---|---|---|
| A1 | "Build app phase 1" (2026-12-01) | 60 to 90 min | about 60 min, plus 22 min CI | PR #22. Explorer drop through the winit hook, no Win32 fallback needed; accent from Slint's Fluent palette; Skia as the default renderer, not yet measured on a real PC: CI's Windows runner has no screen (`docs/research/app-a1-skeleton.md`). |
| A2 | "Build our FFmpeg for Windows" (2026-12-01) | 45 to 90 min | about 95 min, plus about 75 min waiting on CI (one CI stop for billing) | PR #25 (first #21, closed by the history rewrite). `ffmpeg.exe`/`ffprobe.exe` cross-built (static, LGPL only, only Windows' own DLLs), configure options shared with Linux; `mkvmerge.exe` official 102.0, SHA-256 pinned, because the engine writes with mkvmerge. Gate met on the Windows runner: same PCM as Linux on every reference clip, long and non-ASCII paths, mkvmerge keeps every stream (the copy check runs on mkvmerge, as the app no longer copies with FFmpeg). `docs/research/a2-windows-tools.md` |
| A3 | "Build the conversion engine" (2026-12-01) | 150 to 240 min | about 75 min of work, plus CI waits | PR #26 (first #23, closed by the history rewrite). mkvmerge writes the new file (FFmpeg lost IETF language tags, chapter languages and a global tag); 8 end-to-end tests on Linux and on Windows with the shipped tools; the remux fixture is fully generated (`docs/research/app-engine.md`). |
| B1 | "Draw the missing app screens" (2026-12-02) | 30 to 45 min | about 20 min | Frames 7 to 11 added to the approved mockup (light and dark, shared `Dialogs.dc.html`): Settings, When done countdown, Show log, Destination already exists, drag with no MKV. Existing screens unchanged. Wording from HandBrake's `Resources.resx` and the Windows copy-conflict dialog. Approved by Chris 2026-12-02 07:12 UTC. |
| B2 | "Build the file list and track editor" (2026-12-02) | 120 to 180 min | about 85 min, plus CI | Every column, status and control of mockup screens 1 to 4 wired to `app-core` (files read in the background); 6.1 offers TrueHD and AC-3/DD+ don't, unlike the mockup, on purpose; Slint UI test drives the editor; CI draws screens 1 to 4 in light and dark (artifact `app-screens`) and the zip carries the tools. Found and fixed: files with cover art were refused by the engine (`docs/research/app-b2-editor.md` §3). |
| C1 | "Release the app" (2026-12-02) | 45 to 60 min | about 70 min, plus CI | PR #6. Found: the exe needed the Visual C++ runtime, which a clean Windows lacks (CI's runners have it, so only reading the imports showed it); rust-skia has no static-runtime build, so the three runtime DLLs ship next to the exe. Zip with mkvmerge too (the muxer since A3), LICENSE/NOTICE/THIRD-PARTY-NOTICES (303 crates, Skia and 12 libraries in it), the tools' source code as a second release file. CI runs the zip on a new standard account. Fidelity check of section 5.2 folded into the real-movie Arc test kit (the app's own "Also check video, subtitles, chapters and attachments"), which Chris runs himself: `/mnt/project-files/app-release/`. `docs/research/app-c1-release.md` |
