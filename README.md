# DTS-To-TrueHD

Tools to add FLAC or Dolby TrueHD audio tracks to MKV files so that 7.1 sources
play as 7.1 on a Sonos Arc Ultra through Plex.

Part 1 (this phase) is about the TrueHD encoder: getting a lossless, correctly
structured 7.1 TrueHD stream. Part 2 is the Windows app.

## Layout

| Path | What it is |
|---|---|
| `ffmpeg/` | FFmpeg as a git submodule, pinned to release tag **n9.1** (`74e4393595cf`). Never edited in place. |
| `patches/` | Our FFmpeg changes as a `git format-patch` series (empty in phase 1). |
| `scripts/build-ffmpeg-linux.sh` | Builds ffmpeg/ffprobe for the test harness (pinned submodule + patches). |
| `scripts/build-candidates.sh` | Builds the third-party encoders/decoder the harness compares against, at pinned commits. |
| `tests/gen_samples.py` | Deterministic multichannel WAV generator (12 layouts, 16/24-bit, 44.1-192 kHz, 11 signals, awkward lengths). |
| `tests/harness.py` | Encoder-neutral harness: encode, inspect, decode with two decoders, sample-exact compare, check every presentation, remux to MKV. |
| `tests/tools/thd_inspect.py` | TrueHD bitstream inspector: major syncs, substreams, restart headers, matrices, all checksums. |
| `tools/thdcheck/` | Strict TrueHD conformance checker (Rust, no dependencies). An encoder is done when it returns PASS. |
| `tests/reference/` | Real Dolby TrueHD 7.1 reference clip and its inspection report. |
| `docs/research/` | Research notes and benchmark results. |

## Quick start (Linux)

```bash
git submodule update --init
scripts/build-ffmpeg-linux.sh                 # -> build/ffmpeg-linux/install/bin
eval "$(scripts/build-candidates.sh)"          # optional: harlettizer, subwoofa, truehdd
pip install numpy
python3 tests/gen_samples.py tests/out/samples --set all
python3 tests/harness.py tests/out/samples tests/out/run --encoder ffmpeg,harlettizer,subwoofa
python3 tests/tools/thd_inspect.py tests/reference/sample_7.1_TrueHD.mka
cargo run --release --manifest-path tools/thdcheck/Cargo.toml -- tests/reference/sample_7.1_TrueHD.mka
```

`tests/out/` and `build/` are not committed.
