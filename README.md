# TrueHDenc

The DTS-To-TrueHD project: our own TrueHD encoder `thdenc` and the Windows app
`DTS2TrueHD`. It moved here from `SummitPlusPlus/DTS-To-TrueHD` on 2026-12-02 with
its full git history; the old repository's pull requests are kept in
`docs/history/` (see `docs/history/README.md`). "PR #N" in docs written before
the move means the old repository's PR N.

Tools to add FLAC or Dolby TrueHD audio tracks to MKV files so that 7.1 sources
play as 7.1 on a Sonos Arc Ultra through Plex.

Part 1 (this phase) is about the TrueHD encoder: getting a lossless, correctly
structured 7.1 TrueHD stream. Part 2 is the Windows app.

## Layout

| Path | What it is |
|---|---|
| `app/` | The Windows app `DTS2TrueHD.exe` (Rust, Slint). Plan: `docs/APP-PLAN.md`; step A1: window, file list, Explorer drag and drop, portable settings in `data\` next to the exe. |
| `encoder/thdenc/` | Our own TrueHD encoder library (Rust, Apache-2.0, clean-room). Step 0: empty skeleton. Plan: `docs/ENCODER-PLAN.md`. |
| `encoder/thdenc-cli/` | `thdenc`: WAV or raw PCM in, `.thd` out, for the harness and Arc clips. |
| `app-core/` | The app's conversion engine (no UI): probe, which new tracks each audio track offers, encode, write the new file with mkvmerge, check bit for bit. `dts2truehd-cli` runs it from a command line. Notes: `docs/research/app-engine.md`. |
| `tests/remux/` | Synthetic test film (Dolby Vision, PGS, attachments, IETF tags) for the engine's copy check. |
| `encoder/PROVENANCE.md` | Which sources each encoder module was written from. |
| `.github/workflows/ci.yml` | CI: Rust tests on Linux, Windows build check, harness on the quick sets, both Dolby references. |
| `ffmpeg/` | FFmpeg as a git submodule, pinned to release tag **n9.1** (`74e4393595cf`). Never edited in place. |
| `patches/` | Our FFmpeg changes as a `git format-patch` series (empty in phase 1). |
| `scripts/build-ffmpeg-linux.sh` | Builds ffmpeg/ffprobe for the test harness (pinned submodule + patches). |
| `scripts/build-candidates.sh` | Builds the third-party encoders/decoder the harness compares against, at pinned commits. |
| `tests/gen_samples.py` | Deterministic multichannel WAV generator (12 layouts, 16/24-bit, 44.1-192 kHz, 11 signals, awkward lengths, stress cases, real disc audio). |
| `tests/harness.py` | Encoder-neutral harness: encode, inspect, decode, sample-exact compare, `thdcheck` verdict, every presentation compared across FFmpeg, truehdd and `thdcheck`, `truehdd verify`, MAT packing. |
| `tests/tools/thd_inspect.py` | TrueHD bitstream inspector: major syncs, substreams, restart headers, matrices, all checksums. |
| `tools/thdcheck/` | Strict TrueHD conformance checker (Rust, no dependencies). An encoder is done when it returns PASS. |
| `tests/reference/` | Real Dolby TrueHD 7.1 reference clip and its inspection report. |
| `docs/research/` | Research notes and benchmark results. |

## Quick start (Linux)

```bash
git submodule update --init
EXTRA_CONFIGURE="--enable-muxer=spdif" scripts/build-ffmpeg-linux.sh   # -> build/ffmpeg-linux/install/bin
eval "$(scripts/build-candidates.sh)"          # harlettizer, subwoofa, truehdd 0.6.4, hz-mlp decoder
cargo build --release                          # thdenc
cargo build --release --manifest-path tools/thdcheck/Cargo.toml
pip install numpy
python3 tests/gen_samples.py tests/out/samples --set all
python3 tests/harness.py tests/out/samples tests/out/run --encoder thdenc,ffmpeg,harlettizer,subwoofa \
  --baseline docs/research/baseline-2026-11-30/results.json.gz
python3 tests/harness.py --check-stream some.thd tests/out/check   # checks on a stream without a source
python3 tests/tools/thd_inspect.py tests/reference/sample_7.1_TrueHD.mka
cargo run --release --manifest-path tools/thdcheck/Cargo.toml -- tests/reference/sample_7.1_TrueHD.mka
```

`tests/out/` and `build/` are not committed.
