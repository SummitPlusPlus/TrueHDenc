# DTS2TrueHD changelog

Each version has a `## x.y.z` section. Merging a pull request that raises the
version in `app/Cargo.toml` and adds its section here publishes the release
`app-vx.y.z`; the section becomes the release notes (`docs/CI.md`, Releases).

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
