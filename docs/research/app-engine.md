# The conversion engine (app step A3)

Step A3 of `docs/APP-PLAN.md`, 2026-12-01. The engine is the crate
`app-core/` (library `app_core`, no UI) with a test command line
`dts2truehd-cli`. This note records what it does, why, and what was found on
the way, so later threads (B2, B3, C1) don't have to find it again.

## 1. The muxer: mkvmerge, not FFmpeg

The plan said FFmpeg's Matroska writer, with mkvmerge as a fallback if real
films showed problems. Chris suggested mkvmerge on 2026-12-01 ("in case you
think the other planned solution will be an issue"), so both were compared
before any mux code was written.

**Test file** (`tests/remux/fixture.mkv`, built by `tests/remux/make_fixture.py`,
see `tests/remux/README.md`): HEVC 10-bit with HDR10 colour data and Dolby
Vision profile 8.1 (an RPU in every access unit, dvvC configuration), a
generated DTS 5.1 track tagged `es-419` with the original flag (the first
version used 4 s of the DTS-HD MA disc clip), AC-3 commentary
in `en`, PGS subtitles in `pt-BR` and a forced PGS track in `es-419`, SubRip
in `de-CH` with the hearing-impaired flag, ASS in `zh-Hant`, a font as
attachment, two chapters with English and German names, global tags and a
title. Both tools then wrote the file again with a new TrueHD track after the
DTS track.

| | FFmpeg n9.1 (`-c copy -default_mode passthrough`) | mkvmerge 82 |
|---|---|---|
| Packets of every copied track | same (streamhash) | same |
| Dolby Vision configuration, HDR10 data | kept | kept |
| Default, forced, original, commentary, hearing-impaired flags | kept | kept |
| Attachment (name, MIME type, description) | kept | kept |
| IETF language tags (es-419, pt-BR, de-CH, zh-Hant) | **lost**: only the ISO 639-2 code is written (es-419 becomes "spa", so Plex shows "Spanish" instead of "Spanish (Latin America)") | kept |
| Chapter names in two languages | **one language** kept (FFmpeg writes `ChapterLanguage und`) | kept |
| Global tags | **one of three dropped** | kept |

FFmpeg n9.1's Matroska code has no support for `LanguageBCP47` at all
(`grep -i bcp47 ffmpeg/libavformat/matroska*.c` finds nothing), so this is not
a setting. **Decision: mkvmerge writes the new file; FFmpeg only decodes and
checks.** mkvmerge is bundled as the official MKVToolNix portable build
(step A2 pins 102.0 with its SHA-256), GPL-2.0, shipped as its own program with
its licence, like FFmpeg.

## 2. How a job runs

1. **Probe.** `mkvmerge -J` for the container and track properties (IETF
   language, flags, names, first timestamp, frame duration), `ffprobe -flags
   bitexact` for codec details (DTS profile, channel layout, bit depth as the
   fixed-point DTS decoder gives it). Tracks are matched by order; types must
   agree. Only Matroska files are accepted.
2. **Offer.** Per audio track, following `docs/CONVERSIONS.md` and Chris's
   answers of 2026-12-01: DTS (all kinds) and PCM offer FLAC and TrueHD;
   TrueHD (with or without Atmos) offers FLAC; FLAC offers TrueHD; AC-3, DD+
   and DD+ Atmos offer nothing ("plays on the soundbar as it is"); other codecs
   nothing. TrueHD is offered when `thdenc` accepts the layout, rate and depth
   (checked by building a `thdenc::Encoder`), otherwise the tooltip is
   "Can't encode 7.1 (wide) to TrueHD. Use FLAC for this track."
3. **Plan and checks before Start.** New tracks, names ("TrueHD 7.1"), default
   audio track (unchanged, a source track or a new track), destination
   ("Movie (DTS2TrueHD).mkv" next to the source). Refused if the destination
   exists or is the source, or if its drive lacks the source size plus twice
   the new tracks' estimate (80 % of the PCM size) plus 64 MB.
4. **Encode.** One `ffmpeg` per source track decodes it (`-flags bitexact` for
   DTS, `-xerror` so damage stops the job) to 32-bit PCM on its standard
   output and, if FLAC is wanted, writes the FLAC file in the same run. The
   engine hashes the PCM (MD5), reorders it where the layout needs it
   (hexagonal, 6.1(back)) and feeds `thdenc`, which writes a temporary `.thd`.
   Temporary files go to `<destination>.parts/` next to the destination.
5. **Mux.** `mkvmerge` writes `<destination>.partial`: the source with every
   track, plus each new track right after its source track, with the source
   track's language (IETF tag if present), its original / commentary /
   impaired flags, the planned name and default flag.
6. **Check.** The new file's track list against the plan: every copied track
   with the same codec, language, name and flags, default flags as chosen;
   each new track with the planned codec, channels, layout, rate, bit depth,
   language, name, start time, and a duration within one frame of its source
   track. Then (on by default) each new track is decoded from the new file and
   its MD5 and sample count compared with the PCM of step 4. Optionally
   (`check_copies`, the CLI's `--check-copies`) every copied track packet by
   packet (FFmpeg's framemd5), chapters, attachments, global tags, title and
   the track side data FFmpeg reads (Dolby Vision configuration, HDR).
7. The partial file is renamed to the destination. On Stop or any error the
   partial file and the temporary tracks are deleted ("Nothing was saved").

Child processes run without a console window, sit in a Windows job object
that ends them with the app, and are killed within about 50 ms of Stop.

## 3. Findings

- **mkvmerge and the locale.** In the "C" locale (no `LANG`, as in CI and this
  container) mkvmerge 82 can't open a file named "Amélie.mkv" ("open file
  error") and cuts its JSON at the first non-ASCII character it has to print
  (the title "2016 Dolby Atmos® Demo Disc" of a reference clip), with exit
  code 0. The engine sets `LC_ALL=C.UTF-8` for its child processes on Unix and
  passes `--output-charset UTF-8`. Windows builds take UTF-16 file names.
- **mkvmerge doesn't detect some raw TrueHD streams**: 7.1 at 96 kHz and 5.1
  at 192 kHz from `thdenc` are "not recognised" as raw `.thd` files (stereo up
  to 192 kHz and 5.1 at 96 kHz are). FFmpeg reads them, `thdcheck` passes
  them, and mkvmerge takes the same stream from a Matroska file. The engine
  asks `mkvmerge -J` first and, only if needed, copies the stream into a
  `.mka` with FFmpeg (`-c copy`). Worth reporting to MKVToolNix with a sample
  (TODO).
- English has different codes per build: mkvmerge 82 on Linux refuses
  `--ui-language en` and takes `en_US`, the official Windows 102.0 refuses
  `en_US` and takes `en` (both found by the A2 thread). The engine takes the
  code from `mkvmerge --ui-language list`, once per program.
- **mkvmerge re-derives audio timestamps** from the sample count: with a 1 ms
  time base some DTS packets move by up to 2 ms, payloads identical (A2
  thread). The copy check accepts 2.1 ms. On the fixture, every packet of
  every copied track came out with the same data and timestamps within 1 ms.
- **FFmpeg reports every TrueHD stream as 24-bit**: TrueHD doesn't carry the
  bit depth (`mlp_parse.c` sets 24 for FBA streams). A 16-bit source gives a
  TrueHD track shown as 24-bit whose lower 8 bits are zero; the bit-exact check
  is what proves it lossless.
- **PCM in Matroska has no channel mask**, so FFmpeg reports "6 channels"
  without a layout. The engine takes the WAVE default (mono, stereo, 5.1, 7.1)
  as Matroska's PCM uses it; other counts get no TrueHD offer.
- **mkvmerge adds a BCP 47 language tag to every track it copies** (app
  0.1.1, 2026-12-03). Matroska has the legacy ISO 639-2 `Language` ("eng")
  and `LanguageBCP47` ("en"). FFmpeg and older muxers write only the legacy
  element; mkvmerge (82 on Linux and 102.0 on Windows, Chris's logs) writes
  both, deriving the tag from the same language: eng becomes eng + en, ger
  becomes ger + de, und becomes und + und. App 0.1.0 compared both fields as
  they were, so every such file stopped with "Track 0 (AVC/H.264/MPEG-4p10)
  changed: language" (track 0 only because it is checked first). The test
  sources were all written by mkvmerge, so they had both fields and never
  showed it. The check now requires the legacy code to match, and the BCP 47
  tag too when the source has one; a tag mkvmerge added to a source without
  one is accepted (engine test `legacy_language_tags_only`, unit test
  `language_check_accepts_the_bcp47_tag_mkvmerge_adds`).
- **mkvmerge rewrites FFmpeg-made HEVC** (found 2026-12-03 with the same
  test). Remuxing an MKV whose HEVC track FFmpeg wrote, mkvmerge (82 and
  102.0) makes the first packet bigger (x265 test stream: 3687 to 6077
  bytes; it puts the parameter sets into it) and writes block durations
  that differ from FFmpeg's (42 ms frames read as 167 ms). Payloads of the
  other packets and every timestamp stay the same. HEVC that mkvmerge wrote
  (MakeMKV-style rips, raw `.hevc` muxed by mkvmerge) and FFmpeg-made H.264
  with B-frames come through packet for packet. So the optional copy check
  ("Also check video, subtitles, chapters and attachments") stops
  FFmpeg-made HEVC files with "Track 0 changed at packet 0"; with default
  settings they convert. Open in `docs/TODO.md`.
- FFmpeg gives the last chapter the file's length as its end when the chapter
  has none, so the new file (a frame longer) shows a later end; the check
  ignores the last chapter's end.
- FFmpeg's FLAC writer stores the channel mask (`WAVEFORMATEXTENSIBLE_CHANNEL_MASK`)
  and mkvmerge keeps it, so FLAC in MKV carries hexagonal and 6.1(back).

## 4. Results (Linux, FFmpeg n9.1 from `scripts/build-ffmpeg-linux.sh` with zlib, mkvmerge 82)

`cargo test --release -p app-core` (8 end-to-end tests at step A3, about 90 s on 4 cores; step B3 added a ninth, replacing an existing destination).
The first test (source rows) and the last (damaged source) read the disc clips,
which are not in the public repository: with `DTS2TRUEHD_NO_CLIPS=1`, as in CI,
they are skipped when the clips are missing, and fail without it. The other six
use generated files only, so CI runs them on Linux and Windows. Results with the
clips (copied by `scripts/get-reference-clips.sh`):

- Every source row of CONVERSIONS.md with a real clip: DTS-HD MA 7.1, DTS:X,
  DTS-HD HRA 7.1 and DTS 5.1 give TrueHD and FLAC; TrueHD 7.1 and TrueHD Atmos
  give FLAC; DD+ 5.1 and 7.1, DD+ Atmos 5.1 and 7.1 and AC-3 Surround EX give
  nothing. Every new track decodes (FFmpeg's own md5 muxer, independent of the
  engine) to exactly the source track's PCM.
- The other-layout row and the rates: FLAC-in-MKV sources in mono, 16-bit
  stereo at 44.1 kHz, 2.1, 3.0, 4.0, quad, 5.0, 5.1 at 192 kHz, hexagonal,
  6.1, 6.1(back), 7.0, 7.1 at 96 kHz each give a bit-exact TrueHD track;
  7.1(wide) and 7.1 at 192 kHz are refused with the tooltip text. PCM 5.1 in
  MKV gives TrueHD and FLAC.
- The fixture (DTS 5.1 generated): every copied track the same packet by packet, chapters,
  attachments, tags, Dolby Vision 8.1 configuration and HDR data kept; new
  tracks right after the DTS track with its `es-419` tag and original flag.
- Default flags for "unchanged", "a source track" and "a new track".
- Stop during encoding, writing and checking leaves only the source file.
- A source and destination under a path of more than 300 characters with
  accents, CJK and an emoji.
- A DTS-HD MA clip with 64 KB overwritten in the middle stops with
  "Encoding stopped at 0:00:30. The DTS-HD MA track is damaged at this point.
  Nothing was saved." and leaves nothing behind.

Speed on the one-minute DTS-HD MA 7.1 clip (4 cores): TrueHD with the quick
check 7.9 s, with the full bit-for-bit check 10.6 s (+34 %, the "about a
third" of the plan), TrueHD and FLAC with the full check 11.5 s. So a two-hour
film takes about 16 minutes for TrueHD on 4 cores, plus the time to read and
write the file.

## 5. Not done here

- The fidelity check on Chris's real films (plan section 5) is optional now:
  the fixture covers Dolby Vision, PGS, attachments and IETF tags. If wanted,
  `dts2truehd-cli convert Movie.mkv --add 1:truehd --check-copies` on his PC
  runs exactly that check and writes nothing if anything changed.
- Each source track that gets new tracks is decoded in its own pass over the
  file. Films usually have one; two would read the file twice.
- The progress weights are fixed estimates (encode 1, mux 0.15, each check
  0.15); B3 can replace them with measured speeds.
