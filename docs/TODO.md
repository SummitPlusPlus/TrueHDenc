# To do

The project's open work. Tick an item off in the same PR that finishes it.

## App (part 2)

- [ ] Build the Windows app to the approved mockup:
      https://claude.ai/artifact/Ha4uhBH2R5dCT14fQNoCQW
      (UI text and its sources: `/mnt/project-files/mockup/text-pass.md` in the project files).
      Approved by Chris on 2026-11-30.
- [ ] Decide the UI toolkit: Slint or egui. Slint matches the mockup's Windows look
      out of the box but needs a workaround for files dropped from Explorer; egui
      handles drops natively but needs more custom styling.

## Encoder (part 1)

- [ ] Arc Ultra listening test with the clips in the project's `arc-test/` folder.
      The result decides encoder phase 2: if the Arc rejects or mis-plays 7.1 TrueHD,
      7.1 sources get FLAC only.

## Build and release

- [ ] Decide CI: build ffmpeg and the app in a cloud session or with GitHub Actions,
      and publish releases as a zip.
