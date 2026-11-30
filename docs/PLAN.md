# MKV Audio Track Adder — Project Plan

## Goal
A small Windows app (Rust) to drop an MKV onto, pick existing audio tracks, and add
extra audio tracks encoded as **FLAC** or **Dolby TrueHD**, so 7.1 sources can play on a
Sonos Arc Ultra (Dolby + PCM only; accepts 7.1 multichannel PCM and TrueHD over eARC).

Background: Plex only decodes the 5.1 core of DTS-HD, so DTS-HD 7.1 arrives as PCM 5.1.
A FLAC 7.1 track (decoded by Plex to 7.1 PCM) or a TrueHD 7.1 track (bitstreamed) fixes this.

## Part 1 — ffmpeg TrueHD encoder: add 7.1
> **Superseded on 2026-11-30.** Arc tests 1 and 2 and the strict checker showed that a
> patched FFmpeg encoder is not the way (`docs/research/`). Chris chose to write our own
> TrueHD encoder in Rust: see [`ENCODER-PLAN.md`](ENCODER-PLAN.md). FFmpeg stays unpatched
> and only decodes and muxes; the app links the encoder as a library. The text below is
> kept as the original plan.

- Current state (`libavcodec/mlpenc.c`, FFmpeg master): TrueHD encoder is
  `AV_CODEC_CAP_EXPERIMENTAL` (`-strict -2`), supports layouts up to **5.1**, at most
  **2 substreams** (`num_substreams = 1 + (channels > 2)`): stereo presentation + full.
  Feature work stopped Oct 2023; only maintenance since.
- Work: add a 3rd substream for the 8-channel presentation (7.1 = 5.1 + Lrs/Rrs),
  matching major sync fields (ch8 presentation, channel_arrangement8, substream_info),
  matrices so decoders can reconstruct each presentation.
- Keep it as a **patch file + build script** against a pinned FFmpeg commit (own build,
  not intended for upstream).
- Verification:
  - Lossless round-trip: decode with ffmpeg's TrueHD decoder, compare sample-exact vs input
    (multiple layouts, 16/24-bit, 48/96 kHz, silence, full-scale noise, real content).
  - `ffprobe` must report `truehd`, 8 channels, correct layout (no silent downmix).
  - Hardware test on the Arc Ultra: 7.1 per-speaker identification clip; Sonos app must
    show "Dolby TrueHD 7.1"; listen for clicks/dropouts.
- **Decision point:** if the Arc rejects or mis-plays 7.1 TrueHD, ship FLAC only for 7.1
  sources. No TrueHD 5.1 downmix option (decided).
- Build: cross-compile `ffmpeg.exe` + `ffprobe.exe` for Windows (mingw-w64) in the cloud.
  Minimal config (decoders needed for source formats, flac + truehd encoders, matroska).

## Part 2 — Rust Windows app
- GUI: **Slint** (decided 2026-11-30, replacing egui/eframe), single .exe; cross-compiled
  (`x86_64-pc-windows-gnu`) in the cloud, tested by the user on Windows. Slint doesn't
  expose files dropped from Explorer yet; use the `unstable-winit-030` feature and
  `WinitWindowAccessor::on_winit_window_event` (winit dropped/hovered file events), tested
  early in the real build. The About dialog shows "About Slint" (royalty-free license).
- UI: follows the approved mockup (https://claude.ai/artifact/Ha4uhBH2R5dCT14fQNoCQW).
- Runs the bundled custom `ffmpeg.exe` / `ffprobe.exe` as subprocesses (no linking).
- Flow:
  1. Drag & drop (or open) an MKV → list audio tracks via `ffprobe -show_streams -of json`
     (index, codec, channels/layout, sample rate, bit depth, language, title, default flag).
  2. For any track: add one or more new tracks, codec **FLAC** or **TrueHD**
     (TrueHD only offered where the channel layout is supported by our encoder).
  3. Track list editor: **user chooses which track is the default** (any track, original
     or new). New tracks are *not* made default automatically.
  4. Output: always a **new file** (never modify the original), by default next to the
     source as `<name> (DTS2TrueHD).mkv`; the destination can be changed per file. Copy all existing streams
     (video, audio, subs, attachments, chapters) unchanged; append new tracks.
  5. Carry over language; title like "FLAC 7.1" / "TrueHD 7.1" (editable).
  6. Progress bar via `ffmpeg -progress pipe:1`; Stop button (finished files are kept).
  7. Post-check for TrueHD/FLAC outputs: codec + channel count match the source, else
     report an error.
- Encoding details: preserve bit depth (24-bit → `-sample_fmt s32`), keep sample rate,
  explicit channel layout to prevent auto-downmix.

## Additions (2026-11-30)
- Batch processing: a list of files, each set up on its own, processed one at a time.
- File picker (Add files…, Add folder…) in addition to drag & drop.

## Licensing
FFmpeg is LGPL; personal use. Keep the patch in the repo.

## Open items
- CI: build ffmpeg + app in a cloud session or GitHub Actions; release artifacts as a zip.
