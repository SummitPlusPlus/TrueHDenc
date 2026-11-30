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
- [ ] Arc test 2 (`arc-test-2/` in the project files, `docs/research/arc-test-2.md`):
      Chris listens and fills in `RESULT-SHEET.md`. Kit built 2026-11-30.
- [ ] Strict TrueHD checker on top of `truehdd verify` (high effort), awaiting GO. Proposed in the
      phase 2 plan: https://claude.ai/artifact/Dv24ryeQCutgmXvoowAegt
- [ ] After test 2: choose the encoder base (extend hz-mlp as a separate GPL-3 program,
      patch FFmpeg, or FLAC only for 7.1), then the encoder threads (high effort):
      3-substream 0x7C layout with folds; Dolby metadata, DEE timing and limits;
      Windows build; Arc test 3 with our own encoder.
- [ ] Arc test runner `tools/arc-monitor/` (plays the clips with bundled mpv, logs Sonos `HTAudioIn`):
      written 2026-11-30, first run on the HTPC still to come.

## Build and release

- [ ] Decide CI: build ffmpeg and the app in a cloud session or with GitHub Actions,
      and publish releases as a zip.
