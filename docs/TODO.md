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

- [ ] Arc Ultra listening test with the clips in the project's `arc-test/` folder.
      The result decides encoder phase 2: if the Arc rejects or mis-plays 7.1 TrueHD,
      7.1 sources get FLAC only.

## Build and release

- [ ] Decide CI: build ffmpeg and the app in a cloud session or with GitHub Actions,
      and publish releases as a zip.
