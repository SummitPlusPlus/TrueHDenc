# thdenc changelog

Each version has a `## x.y.z` section. Merging a pull request that raises the
version in `encoder/thdenc-cli/Cargo.toml` and `encoder/thdenc/Cargo.toml`
and adds its section here publishes the release `thdenc-vx.y.z`; the section
becomes the release notes (`docs/CI.md`, Releases).

## 0.1.0

First release of `thdenc`, our own Dolby TrueHD encoder, for Windows x64.

- `thdenc.exe` encodes 16 to 24-bit PCM (WAV or raw) at 44.1 to 192 kHz, in
  any layout from mono to 7.1, to a raw TrueHD stream (`.thd`). 7.1 carries
  three substreams with the 2.0 and 5.1 presentations, as Dolby's own encoder
  writes it.
- `thdcheck.exe`, the strict checker, is included: it reports PASS, warnings
  or errors for `.thd` files, and for `.mka` and `.mkv` with `ffmpeg.exe`.
- Played on a Sonos Arc Ultra through Plex as Dolby TrueHD 7.1, 5.1 and 6.1
  (Arc test 3, 2026-12-01).
- The Windows build writes the same bytes as the Linux build on the test
  corpus, on one thread and on many.
- Options: `--threads`, `--max-delay` (1 to 75 ms of decoder delay),
  `--no-iir`, `--no-decorrelation`. `thdenc --help` lists them all.
