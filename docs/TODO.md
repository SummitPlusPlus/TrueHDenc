# To do

The project's open work. Tick an item off in the same PR that finishes it.

## App (part 2)

- [ ] Build the Windows app to the approved mockup:
      https://claude.ai/artifact/Ha4uhBH2R5dCT14fQNoCQW
      (UI text and its sources: `/mnt/project-files/mockup/text-pass.md` in the project files).
      Approved by Chris on 2026-11-30. Build plan (steps, gates, estimates, a movie
      recipe to try before the app exists): `docs/APP-PLAN.md`. Phase 1 (A1 to A3)
      released by Chris 2026-12-01; phases 2 and 3 wait for their own GO.
      Step A1 (window, file list, Explorer drag and drop, portable settings,
      Windows CI) done: `docs/research/app-a1-skeleton.md`.
      Step A3 (conversion engine `app-core` and the test command
      `dts2truehd-cli`) done: `docs/research/app-engine.md`.
- [x] Decide the UI toolkit: **Slint** (Chris, 2026-11-30, no test app first).
- [x] With Slint, accept files dropped from Explorer through the `unstable-winit-030`
      feature and `WinitWindowAccessor::on_winit_window_event` (winit's dropped and
      hovered file events). Show "About Slint" in the About dialog (royalty-free
      license). Done in step A1, no Win32 fallback needed
      (`docs/research/app-a1-skeleton.md` §1).
- [x] Step B1 (2026-12-02, approved): Settings, When done countdown, Show log,
      Destination already exists and the no-MKV drag ("Can't add these files") drawn as
      mockup frames 7 to 11. B3 builds them exactly as drawn.
- [x] Step B2 (2026-12-02): file list columns and statuses, the Audio tracks pane
      (Add FLAC / Add TrueHD, Remove, Default, Track name, Destination + Browse…), files
      read in the background by the engine; pictures of mockup screens 1 to 4 from CI
      (artifact `app-screens`); `docs/research/app-b2-editor.md`.
- [ ] About window: draw it in the mockup first (no invented screens; A1 has a plain
      one). Decide whether the Name column sorts (the mockup shows a sort arrow; the app
      keeps the order files were added in, which is the queue order).
- [x] Step B3 (2026-12-02, PR #5): Start / Stop, Retry failed, Clear completed, queue
      statuses and progress (list, status bar, title bar, taskbar), When done with the
      60-second countdown, keeping the PC awake, Settings, Show log (also with the
      programs' output for "Couldn't read the file"), Destination already exists (Replace
      keeps the old file until the new one is checked), the no-MKV drag; spaces at the
      ends of the Destination dropped at Start. `docs/research/app-b3-queue.md`.
- [ ] B3 gate: Chris runs a batch from the zip in `app-b3/` (Stop mid-file keeps completed
      files and deletes the partial one, Retry failed, When done countdown). Not seen on a
      real Windows screen yet: taskbar progress, keeping awake, Sleep / Shut down, the
      dialogs' title bars.
- [ ] Queue: files set up while the queue runs wait for the next Start (they aren't
      added to the running queue). Ask Chris if he wants them to join it.
- [ ] Measure Slint's renderers on a real Windows PC (start time, text sharpness):
      the app uses Skia untested (CI's runner has no screen, so it can't tell;
      `docs/research/app-a1-skeleton.md` §5). Only from a zip Chris runs himself
      if he wants to (`SLINT_BACKEND=winit-femtovg` switches); never on his PC for us.
      Then drop the unused renderers from the build (smaller exe).
- [ ] Settings (step B1/B3): the accent colour is read when the window opens; a
      changed Windows accent shows after a restart (Slint 1.19 limit).
- [x] App step A2 (2026-12-01): `ffmpeg.exe`, `ffprobe.exe` (our build) and
      `mkvmerge.exe` (official, pinned) for Windows as the CI artifact
      `tools-windows-x64-<sha>`; findings in `docs/research/a2-windows-tools.md`.
- [ ] When MKVToolNix releases a new version: move `scripts/fetch-mkvmerge-windows.sh`
      to it (pin the new SHA-256 after checking it) and recheck the 2 ms DTS
      timestamp shift (`docs/research/a2-windows-tools.md` §4).
- [x] Step C1 (2026-12-02, PR #6): release `app-v0.1.0`, the portable zip with the tools,
      licences and notices (also every Rust crate, Skia and its libraries), the Visual
      C++ runtime next to the exe, the tools' source code on the release; CI runs the
      zip on a new standard account. `docs/research/app-c1-release.md`.
- [ ] Real-movie Arc test (APP-PLAN 5.3, includes the fidelity check of 5.2): Chris
      runs `/mnt/project-files/app-release/RESULT-SHEET.md` with the release zip and
      sends back the sheet and the app's `data\logs`. A fail gets fixed in 0.1.1.
- [x] App 0.1.1 (2026-12-03): the check after writing stopped every MKV whose tracks
      carry only the legacy language code ("Track 0 changed: language", Chris's
      first real files); it now accepts the BCP 47 tag mkvmerge adds.
      `docs/research/app-engine.md` §3.
- [x] Copy check and FFmpeg-made HEVC (app 0.2, Chris 2026-12-06 chose option 1): the
      check accepts exactly mkvmerge's change (packet 0 compared without the VPS, SPS
      and PPS NAL units mkvmerge adds; video block durations of HEVC not compared),
      everything else bit for bit. Engine test `legacy_language_tags_only` runs with the
      copy check on. `docs/research/app-020-add-or-replace.md` §5.
- [ ] Run the clip-based engine tests with our FFmpeg build (`DTS2TRUEHD_FFMPEG`,
      `DTS2TRUEHD_FFPROBE`): with Ubuntu's FFmpeg 6 `damaged_source_stops_with_the_time`
      fails (the damaged clip decodes without an error); with ours all pass. Found
      2026-12-03.
- [x] App 0.2 (Chris's GO 2026-12-06), built as planned in
      `docs/research/drop-original-track.md`, `dolby-targets-per-dts-type.md` and
      `add-or-replace.md`, notes in `docs/research/app-020-add-or-replace.md`:
      - format list per source track (recommended first, "(Recommended)" after its
        name, no star), Add and Replace/Keep, exactly as the approved mockup; nothing
        added until Add or Replace is clicked;
      - Replace leaves the original out (the old "leave the original track out" item):
        row dimmed, default moves to its first new track, its copy always checked;
      - E-AC-3 (recommended for lossy DTS) and AC-3 for every DTS and PCM track, with
        the DTS decoder's own 5.1 downmix or a BS.775 fold for 6.1 / 7.1, 48 kHz at
        most; sound check plus stored-packet MD5 instead of bit for bit;
      - 32-bit and float PCM give 24-bit TrueHD; Dolby TrueHD sources offer nothing.
- [x] App 0.3 (Chris's GO 2026-12-14): Remove/Keep on every source audio track, to
      leave a track (a commentary, say) out with nothing added. Not on tracks with new
      tracks (Replace) or the last audio track; a removed default passes to the first
      track that stays. `docs/research/remove-track.md`.
- [ ] Remove for subtitle tracks too (offered in the 0.3 plan, not asked for yet).
- [ ] Arc check for app 0.2 (Chris runs `/mnt/project-files/app-020-arc-check/`): DD+
      5.1 at 640, 768 and 1024 kbit/s and 96 kHz TrueHD on his chain. Until then the
      DD+ cells of `docs/CONVERSIONS.md` are checked in FFmpeg only.
- [ ] Sound check threshold: 10 dB per second below 8 kHz, set from synthetic noise
      (the hardest case for E-AC-3); real clips measure 29 to 50 dB. Revisit it with the
      worst seconds of Chris's real films from the logs of app 0.2
      (`docs/research/app-020-add-or-replace.md` §3).
- [ ] E-AC-3 7.1: Arc check kit built 2026-12-27 (GO "Arc kit first"), Chris runs
      `/mnt/project-files/eac3-71-arc-check/`. Then app 0.4 (separate GO) with FFmpeg
      PR #21668 as `patches/0002` (drop it when the pin includes it); its core must undo
      the DTS downmix gain (§9). DD+ Atmos (JOC) not wanted (Chris 2026-12-27).
      `docs/research/eac3-71-and-joc.md` §7, §9.
- [ ] Before any E-AC-3 encoder work: get ETSI TS 102 366 V1.4.1 and TS 103 420 V1.2.1
      (free PDFs; etsi.org is blocked in cloud sessions, so Chris allows it or uploads them
      to `research/` in the project files).
- [ ] Code-signing certificate (optional, costs money): would stop SmartScreen's
      "Windows protected your PC" on first start. Ask Chris before buying one.
- [ ] When Slint or skia-bindings are updated: check whether rust-skia publishes a
      static-runtime (`-static`) Windows build; then link the C runtime in
      (`+crt-static`) and drop the three Visual C++ DLLs from the zip.

## Encoder (part 1)

- [x] Arc test 1 (`arc-test/`): A and B TrueHD 7.1 silent, C FLAC 7.1 plays (2026-11-30).
- [x] Arc test 2 (`docs/research/arc-test-2.md`), 2026-11-30: the silence is caused by
      `substream_info` 0x3C; 0x7C makes 7.1 TrueHD play; B's decode faults cause dropouts;
      FFmpeg-coded 5.1 TrueHD plays.
- [x] Strict TrueHD checker `tools/thdcheck/` (2026-11-30): Dolby's references pass clean, the
      silent and dropout clips of Arc tests 1 and 2 fail for the reasons the tests found.
      Findings: `docs/research/strict-checker.md`. An encoder is done when it returns PASS.
- [x] Run `thdcheck` on every stream in `tests/harness.py`, next to `truehdd verify`, and
      compare every presentation across FFmpeg, truehdd and `thdcheck` (encoder step 0,
      2026-11-30; `docs/research/step0-test-bench.md`).
- [ ] Get a complete Dolby TrueHD stream (first and last second of a title): our references
      are cut from one minute in, so they show neither how Dolby starts nor ends a stream.
- [x] Choose the encoder base (Chris, 2026-11-30): our own Rust encoder, written clean-room.
      Extending hz-mlp, patching FFmpeg and FLAC only were dropped (FLAC for 7.1 stays the
      fallback if a checker-clean stream still fails on the Arc).
- [ ] Build the encoder `thdenc` as laid out in `docs/ENCODER-PLAN.md` (steps 0 to 9, each
      with its gate, grouped into phases A to D). Chris releases one phase at a time:
      phases A (steps 0 to 2) and B (steps 3 and 4) released 2026-11-30, C (steps 5 and 6)
      and D (steps 7 to 9) released 2026-12-01. Step 0 (test
      bench, skeleton, CI) done. Step 1 (bitstream core: mono and stereo, stored without
      compression, every check word, library interface) done; findings in
      `docs/research/step1-bitstream-core.md`. Step 2 (lossless coding: FIR and IIR
      prediction, the three code books, parameters chosen by counting bits) done; on
      real mono and stereo audio the streams are smaller than FFmpeg's and hz-mlp's,
      findings in `docs/research/step2-lossless-coding.md`. Step 3 (5.1 in two
      substreams with a real stereo downmix that never has to be dropped) done;
      findings in `docs/research/step3-surround-fold.md`. Step 4 (7.1 in three
      substreams as Dolby lays it out, with real 5.1 and stereo downmixes) done;
      findings in `docs/research/step4-seven-one.md`. Phase B is complete. Step 5
      (channels predicted from each other inside the folds, jumps coded around,
      restart intervals on several cores) done; 0.904 × Dolby's size on its own 7.1
      reference, findings in `docs/research/step5-size-and-speed.md`. Step 6 (Dolby's
      arrival schedule, peak rate, decoder buffers, mix levels) done; findings in
      `docs/research/step6-timing-and-buffers.md`. Phase C is complete. Phase D
      (steps 7 to 9) released 2026-12-01. Step 7 (every layout from mono to
      7.1, Blu-ray rate limits, random and soak tests, interface frozen in
      `encoder/INTERFACE.md`) done; findings in
      `docs/research/step7-layouts-and-rates.md`. Step 8 (`thdenc.exe` for Windows x64
      from CI, byte for byte the Linux build's streams; the Arc test 3 kit) done;
      findings in `docs/research/step8-windows-and-arc-kit.md`. Each
      step's thread fills in the step log at the end of that file.
- [ ] Chris to decide (step 6 §6 and §9): should the stereo downmixes carry a dialogue
      level that brings them back to the loudness of the full mix, as Dolby's 7.1 title
      does (+6 dB there; ours would be +10 dB for 7.1 and +8 dB for 5.1)? Without DRC a
      decoder that applies it could clip loud passages, so it stays off for now.
- [x] Next Arc kit (step 8): our streams keep up to 75 ms in the decoder's FIFO, Dolby's
      7.1 reference 18 ms. Arc test 3 has the film at 72 ms (clip 5), the same audio at
      18 ms (clip 6, `thdenc --max-delay 18`), the loud film at 74 ms and ten minutes at
      up to 74.5 ms.
- [x] Arc kit (step 8): add a 6.1 clip (Arc test 3, clip 4: speaker test with the back
      centre in the third substream).
- [x] **Arc test 3 (Chris, 2026-12-01)**: every clip played; 7.1, 5.1 and 6.1 shown as
      Dolby TrueHD 7.1 / 5.1 / 6.1, ten minutes without a gap, 75 ms delay fine
      (`docs/research/step8-windows-and-arc-kit.md` §4). The kit is in the project files under
      `arc-test-3/arc-test-3-kit.zip`, the result sheet in
      `docs/research/arc-test-3/RESULT-SHEET.md`. It replaces the early check after step 4.
      Then step 9 evaluates it: 7.1 to ✅ in `docs/CONVERSIONS.md`, or one difference per
      clip as in test 2.
- [x] Publish the first Windows release `thdenc-v0.1.0` (approved by Chris 2026-12-01):
      published 2026-12-02 by `release.yml` on the merge that raised thdenc to 0.1.0
      (`docs/CI.md`, Releases). Cloud sessions can't push tags
      (`docs/research/cloud-tag-push.md`), so the workflow tags the merge itself; it
      never tags a commit that still holds the disc clips, such as `476f052`.
- [ ] Next Arc kits: don't use the three DD+ Atmos JOC16 1280k excerpts as listening
      material: as FFmpeg decodes them they are front-left calibration noise
      (`docs/research/step8-windows-and-arc-kit.md` §4).
- [x] App: get the layout from ffprobe's channel layout with `Layout::from_channel_mask`;
      map hexagonal and 6.1(back) sources to the side-pair order; offer FLAC for
      `UnsupportedChannelMask` (wides, front-centre pairs, heights). Done in step A3
      (`app-core/src/layout.rs`; the engine reorders the samples itself).
- [ ] Optional second size pass for 7.1 (Chris decides; the size gate of step 5 is met
      without it): our 7.1 with both downmixes is 1.9 % and 3.2 % larger than hz-mlp's
      7.1 without any on two of three real clips. The open points are listed in
      `docs/research/step5-size-and-speed.md` §6 and §8.
- [ ] Measure the encoder's speed on a machine with 8 cores (step 5's target is 12 ×
      real time for 7.1 at 48 kHz on 8 threads; four cores reach 10.6 to 12.0 ×).
- [x] ~~Early Arc check of our own 7.1 and 5.1~~ (`arc-check-step4/`): replaced by Arc
      test 3, whose clips 2, 5 and 7 are the same tests from the current encoder (step 8).
- [x] Arc test runner `tools/arc-monitor/` (bundled mpv, logs Sonos `HTAudioIn`): worked on
      the HTPC 2026-11-30. Next kits need a video that matches the audio.

- [ ] Optional: fidelity check on one or two of Chris's films with Dolby Vision or PGS
      (`dts2truehd-cli convert Movie.mkv --add 1:truehd --check-copies` on his PC). The
      remux fixture `tests/remux/fixture.mkv` already covers Dolby Vision 8.1, HDR10, PGS,
      SRT, ASS, attachments, two-language chapters and IETF tags. Not blocking.
- [ ] Report to MKVToolNix: raw TrueHD 7.1 at 96 kHz and 5.1 at 192 kHz from `thdenc`
      isn't recognised by mkvmerge 82 (as `.thd`); the engine wraps such streams in a
      `.mka` first (`docs/research/app-engine.md` §3). Check with the pinned 102.0 first.
- [ ] Engine: a file with two source tracks to convert is read once per source track;
      decode both in one FFmpeg run if that turns out to matter on real films.

## Build and release

- [x] Decide where long runs go: GitHub Actions from a pushed branch (Chris, 2026-11-30).
      `.github/workflows/ci.yml` runs Rust tests on Linux, a Windows build check and the
      harness; "Run workflow" with full=true runs the whole corpus.
- [x] Actions minutes ran out on 2026-12-01 (2,000 a month while private, about 2,540 used
      in two days). The repository is public since then, so runners are free. CI now skips
      docs-only changes and runs only the jobs whose files a pull request changed; rules
      and the measured cost per job in `docs/CI.md`.
- [x] Disc clips out of the public repository (Chris, 2026-12-01: move them out, rewrite
      the history, drop clip tests from CI). They live in the project files under
      `reference-clips/`; `scripts/get-reference-clips.sh` copies them in. What CI no longer
      checks and threads run in a session instead: `docs/CI.md`.
- [ ] Chris: ask GitHub Support to purge the clips from the old pull request refs and
      cached views after the history rewrite (only the owner can; `docs/CI.md`).
- [ ] Report to truehdd: `decode` keeps the end-of-stream padding when the last access unit
      carries a restart header (`docs/research/step1-bitstream-core.md`, section 6).
- [x] Publish releases automatically (2026-12-02): a merge that raises a version and adds
      its CHANGELOG section makes `release.yml` tag the merge and publish the zip CI tested
      (`docs/CI.md`, Releases). thdenc is wired in.
- [ ] App releases: add the app to `scripts/release.py` and `release.yml` (tag `app-v<version>`,
      `app/CHANGELOG.md`, the portable zip of step C1) when Chris gives the GO for them.
