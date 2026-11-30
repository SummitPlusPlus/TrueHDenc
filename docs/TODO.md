# To do

The project's open work. Tick an item off in the same PR that finishes it.

## App (part 2)

- [ ] Build the Windows app to the approved mockup:
      https://claude.ai/artifact/Ha4uhBH2R5dCT14fQNoCQW
      (UI text and its sources: `/mnt/project-files/mockup/text-pass.md` in the project files).
      Approved by Chris on 2026-11-30.
- [x] Decide the UI toolkit: **Slint** (Chris, 2026-11-30, no test app first).
- [ ] With Slint, accept files dropped from Explorer through the `unstable-winit-030`
      feature and `WinitWindowAccessor::on_winit_window_event` (winit's dropped and
      hovered file events). Slint doesn't expose these itself yet, so prove this early
      in the app build. Show "About Slint" in the About dialog (royalty-free license).

## Encoder (part 1)

- [x] Arc test 1 (`arc-test/`): A and B TrueHD 7.1 silent, C FLAC 7.1 plays (2026-11-30).
- [x] Arc test 2 (`docs/research/arc-test-2.md`), 2026-11-30: the silence is caused by
      `substream_info` 0x3C; 0x7C makes 7.1 TrueHD play; B's decode faults cause dropouts;
      FFmpeg-coded 5.1 TrueHD plays.
- [x] Strict TrueHD checker `tools/thdcheck/` (2026-11-30): Dolby's references pass clean, the
      silent and dropout clips of Arc tests 1 and 2 fail for the reasons the tests found.
      Findings: `docs/research/strict-checker.md`. An encoder is done when it returns PASS.
- [ ] Run `thdcheck` on every stream in `tests/harness.py`, next to `truehdd verify`
      (it decodes the 2ch and 6ch presentations too, which the harness does not check today).
- [ ] Get a complete Dolby TrueHD stream (first and last second of a title): our references
      are cut from one minute in, so they show neither how Dolby starts nor ends a stream.
- [ ] After test 2: choose the encoder base (extend hz-mlp as a separate GPL-3 program,
      patch FFmpeg, or FLAC only for 7.1), then the encoder threads (high effort):
      3-substream 0x7C layout with folds; Dolby metadata, DEE timing and limits;
      Windows build; Arc test 3 with our own encoder.
- [x] Arc test runner `tools/arc-monitor/` (bundled mpv, logs Sonos `HTAudioIn`): worked on
      the HTPC 2026-11-30. Next kits need a video that matches the audio.

## Build and release

- [ ] Decide CI: build ffmpeg and the app in a cloud session or with GitHub Actions,
      and publish releases as a zip.
