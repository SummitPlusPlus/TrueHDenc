# Repository rules

- `docs/CONVERSIONS.md` is the source-format → target-format table. Any change
  that affects what can be decoded or encoded (FFmpeg pin or patches, build
  config, encoder work, app conversion logic) must update that table in the
  same commit or PR, with how the new mark was verified.
- Never edit `ffmpeg/` in place; FFmpeg changes live in `patches/` as a
  `git format-patch` series applied by the build scripts.
- The real disc clips of `tests/reference/` are NOT in git (public repository,
  excerpts of Chris's discs): they live in the project files under
  `reference-clips/` and `scripts/get-reference-clips.sh` copies them in. Never
  commit audio from a disc. Keep `tests/reference/README.md` (description +
  SHA-256) in sync when adding one.
