# DTS2TrueHD changelog

Each version has a `## x.y.z` section. Merging a pull request that raises the
version in `app/Cargo.toml` and adds its section here publishes the release
`app-vx.y.z`; the section becomes the release notes (`docs/CI.md`, Releases).

## 0.3.0

- New: Remove on every audio track. It leaves the track out of the new file
  without adding anything, for example a commentary you don't want. The row
  is greyed out and the button changes to Keep, which brings the track back.
  A file with only removed tracks is just copied into the new file, so it is
  done in a few minutes, and the check after writing still confirms every
  other track is unchanged.
- Remove isn't offered on a track that already has new tracks (use Replace)
  or on the last audio track left. If you remove the default track, the
  first audio track that stays becomes the default.
- A file with nothing to do is skipped as "No changes" (was "No new tracks").

## 0.2.0

- Each audio track now has a format list, Add and Replace. The list shows
  every format the track can be turned into, with the recommended one first
  and marked "(Recommended)": Dolby TrueHD for DTS-HD MA, DTS:X, DTS-HD HRA
  7.1 and PCM; Dolby Digital Plus (E-AC-3) 5.1 for DTS 5.1, DTS-ES,
  DTS 96/24, DTS Express and DTS-HD HRA 5.1. Hover over an entry to see what
  it gives. Nothing is added until you click Add or Replace.
- New: Dolby Digital Plus (E-AC-3) 5.1 at 640 to 1024 kbps and Dolby Digital
  (AC-3) 5.1 at 640 kbps for every DTS and PCM track. 6.1 and 7.1 tracks are
  downmixed to 5.1 (DTS with the disc's own downmix), and audio above 48 kHz
  is converted to 48 kHz.
- New: Replace puts the new track in place of the original, so the new file
  isn't much bigger than the source (for example, a film with two DTS 5.1
  tracks). The original is left out of the new file only after the new track
  has been checked against it, even if checking is turned off in Settings.
  Keep copies the original again.
- E-AC-3 and AC-3 tracks are checked by sound: each second must match the
  source, on the same speakers and in time, and the stored track must be
  exactly what the encoder wrote. The log shows the result.
- 32-bit and floating-point PCM tracks can now be turned into 24-bit TrueHD.
- Dolby TrueHD tracks no longer offer FLAC: the soundbar plays them as they
  are.
- "Also check video, subtitles, chapters and attachments" no longer stops
  files whose HEVC video was written by FFmpeg: it accepts the parameter
  sets mkvmerge adds to the first packet and checks everything else as
  before.
- Lossy DTS tracks show their bitrate in the Format column.

## 0.1.1

- Fixed: files whose tracks only carry the old three-letter language code
  (MKVs made with FFmpeg and some other tools) stopped after writing with
  "Track 0 (...) changed: language. Nothing was saved." mkvmerge adds the
  newer language tag (for example "en" next to "eng") to every track it
  copies; the check now accepts that and still makes sure the language
  itself is unchanged.

## 0.1.0

First release of DTS2TrueHD for Windows x64: a portable app that adds Dolby
TrueHD or FLAC audio tracks to MKV files, so that 7.1 DTS-HD films play as 7.1
on a Sonos Arc Ultra through Plex.

- Unzip and run. Nothing to install: FFmpeg, ffprobe and mkvmerge come in the
  `tools` folder, settings and logs stay in a `data` folder next to the
  program. Nothing goes to AppData or the registry.
- Drag MKV files or folders from Explorer, or use Add files... and
  Add folder.... For each audio track, Add TrueHD or Add FLAC adds a new
  track right after it, with the same language and flags; you pick the
  default track and the track names.
- The new file is written next to the source as "Name (DTS2TrueHD).mkv" (or
  where you choose). Every video, audio and subtitle track, chapter and
  attachment is copied unchanged; the source file is never touched.
- After each file the new tracks are decoded again and compared bit for bit
  with the source. Settings can also compare every copied track packet by
  packet, with chapters and attachments.
- Queue with Start, Stop, Retry failed and Clear completed; progress in the
  list, status bar, title bar and taskbar; Sleep or Shut down when done, with
  a 60-second countdown; the PC stays awake while encoding.
- Sources: DTS-HD Master Audio, DTS-HD High Resolution, DTS, DTS:X (its 7.1
  bed), PCM and FLAC to TrueHD and FLAC; TrueHD to FLAC. Layouts from mono to
  7.1. Dolby Digital and Dolby Digital Plus tracks already play on the Arc,
  so the app offers nothing for them. `docs/CONVERSIONS.md` in the repository
  has the full table.
- The TrueHD encoder is our own (`thdenc`, Apache-2.0); its 7.1, 5.1 and 6.1
  streams played on the Arc Ultra as Dolby TrueHD (Arc test 3).

The program isn't signed, so Windows SmartScreen asks the first time: click
"More info", then "Run anyway".
