# Repository rules

- `docs/CONVERSIONS.md` is the source-format → target-format table. Any change
  that affects what can be decoded or encoded (FFmpeg pin or patches, build
  config, encoder work, app conversion logic) must update that table in the
  same commit or PR, with how the new mark was verified.
- Never edit `ffmpeg/` in place; FFmpeg changes live in `patches/` as a
  `git format-patch` series applied by the build scripts.
- `tests/reference/` holds real disc clips; keep `tests/reference/README.md`
  (description + SHA-256) in sync when adding one.
