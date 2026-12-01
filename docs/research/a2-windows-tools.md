# App step A2: the tools the app ships for Windows

Step A2 of `docs/APP-PLAN.md` (2026-12-01). The app runs three programs as
subprocesses: `ffprobe.exe` (lists the tracks), `ffmpeg.exe` (decodes the
source track, writes FLAC, checks the new track bit for bit) and
`mkvmerge.exe` (writes the output file). CI builds or fetches all three and
checks them on a Windows runner; they land in one flat folder, the artifact
`tools-windows-x64-<commit>` of the job "Tools for Windows".

## 1. What is in the folder

| File | Where it comes from | Licence |
|---|---|---|
| `ffmpeg.exe`, `ffprobe.exe` | Our build: the pinned FFmpeg commit (`ffmpeg/` submodule) with `patches/`, cross-built on Ubuntu with mingw-w64 (`scripts/build-ffmpeg-windows.sh`) | LGPL 2.1 or later (`COPYING.LGPLv2.1.txt`, `README-FFmpeg.txt` with the configure line and where the source is) |
| `mkvmerge.exe` | The official MKVToolNix 102.0 Windows x64 release, unmodified, pinned by SHA-256 (`scripts/fetch-mkvmerge-windows.sh`) | GPL 2 (`COPYING-mkvmerge.txt`, `README-mkvmerge.txt` with the source links) |

Why mkvmerge and not FFmpeg for writing: the engine thread (A3) found that
FFmpeg's Matroska muxer loses BCP 47 regional language tags (es-419, en-GB)
and chapter names in several languages. FFmpeg is now only for reading,
decoding and checking.

Why the official mkvmerge build and not our own: it is a self-contained
static build by the author (checked: it starts on the Windows runner with
nothing but the system folders on PATH). Building it ourselves would need
Boost, libebml, libmatroska, fmt, pugixml, libFLAC, libvorbis, libogg and
more under mingw, hours of work for the same program. The app runs it as a
separate program, so its GPL does not reach the app; we pass the binary on
unmodified with its licence and the source location.

The SHA-256 of `mkvtoolnix-64-bit-102.0.7z`
(`cd63c42c…638b049`) was taken from CI's first download
(trust on first use; the sandbox here cannot reach mkvtoolnix.download).
The Windows job also prints the Authenticode signature of `mkvmerge.exe` as a
second, independent check of where it came from: on 2026-12-01 Windows
reported it "Valid, signature verified", signed by LINET Services GmbH,
Braunschweig (the company behind the official MKVToolNix Windows builds'
signature as observed; we did not find a statement of this on
mkvtoolnix.download from this sandbox).

## 2. The FFmpeg build

- **Same code as Linux.** `scripts/ffmpeg-config.sh` holds the configure
  options; the Linux build for the harness and the Windows build both source
  it, so the two decode with exactly the same decoders and patches.
- **Widened for real films** (was: a handful of demuxers and parsers for the
  harness): every demuxer, every parser and every bitstream filter, so any
  stream in a film can be read and listed; decoders `truehd mlp flac dca ac3
  ac3_fixed eac3` and PCM (`s16/s24/s32` LE and BE, `f32le f64le`, `bluray`,
  `dvd`); encoders `flac` and PCM; muxers `matroska webm truehd mlp wav w64
  flac framemd5 md5 streamhash framehash null s16le s24le s32le spdif`;
  zlib, which the Matroska demuxer needs for tracks mkvmerge stores
  zlib-compressed (it does for VobSub). No video, subtitle or image decoder:
  the app never decodes them. Side effect: ffprobe reports no size for
  cover art (an image attachment shown as a video stream), which the app
  does not need.
- **LGPL only.** No `--enable-gpl`, `--enable-version3` or `--enable-nonfree`;
  the build script stops if `config.h` says anything but
  "LGPL version 2.1 or later". No external library except zlib.
- **Static and self-contained.** `-static` links libgcc, winpthreads and zlib
  in; the build script fails if either program imports a DLL that is not part
  of Windows. They import only `KERNEL32`, `SHELL32`, `bcrypt` and `msvcrt`.
  FFmpeg's own manifest (long paths, UTF-8 code page) is linked in through
  windres. Size about 6.8 MB (`ffmpeg.exe`) and 6.6 MB (`ffprobe.exe`).
- **Cross-built, not built on Windows.** Ubuntu's mingw-w64 (GCC 13 posix,
  mingw-w64 11) and nasm; about 8 minutes on a 4-core runner, cached by the
  FFmpeg commit and the hashes of the scripts and patches.

## 3. The checks (`scripts/ffmpeg-check.py`, job "Tools for Windows (same PCM, files kept intact)")

1. **Same PCM as Linux.** Every reference clip in `tests/reference/` and the
   test film: the MD5 of each audio track's decoded PCM in the decoder's own
   sample format, decoded by default and with `-flags bitexact`, and the MD5
   of every packet as read. The Windows build must match the Linux build's
   values exactly (made by the Linux job and handed over as an artifact).
2. **Awkward paths.** The test film copied into folders named
   `Filme & Serien – Größe\日本語 «Test»` and into a path over 300
   characters: the same fingerprint as from the plain path.
3. **mkvmerge keeps everything.** For the test film and two disc clips:
   FFmpeg encodes the first audio track to FLAC, mkvmerge adds it (language
   `es-419`, a non-ASCII track name, not default) the way the engine does.
   Every original stream must keep its packets (payload MD5 in order,
   timestamps within 2 ms, see §4), codec parameters, colour and HDR side
   data, flags, language and title; chapters and attachments unchanged; the
   new FLAC must decode to the source's PCM bit for bit.

The **test film** (built on Linux by `make-test-mkv`, 10 s, about 12 MB):
H.264 SDR and HEVC 10-bit HDR10 (mastering display and content light level),
DTS-HD MA 7.1, TrueHD 7.1 and AC-3 EX (commentary flag) cut by mkvmerge from
the disc clips, SubRip, ASS (default + forced) and PGS (hearing impaired)
subtitles, three chapters with German and Japanese titles, a font attachment
and cover art. The PGS stream is written by the script (FFmpeg has no PGS
encoder): three captions in Blu-ray .sup format that FFmpeg's decoder reads.
Without the disc clips (they left the public repository and CI on
2026-12-01, `DTS2TRUEHD_NO_CLIPS=1`), the test film's audio is generated
instead (FLAC 7.1 24-bit, TrueHD 5.1, DTS 5.1, AC-3 5.1 and E-AC-3 5.1 from
a test signal, one track per decoder the app needs) and the checks run on the
test film alone; with the clips present (a session that ran
`scripts/get-reference-clips.sh`) they run on every clip as before. The
results in §5 are from runs with the clips.
Dolby Vision is covered by the engine's fixture (A3,
`tests/remux/make_fixture.py`), not here.

## 4. Findings

- **mkvmerge v82 and the 1 ms time base.** Adding a track to a file whose
  DTS track has 1 ms timestamps (as MakeMKV and mkvmerge write by default),
  mkvmerge re-derives the DTS timestamps from the sample count (10.667 ms a
  frame) and some move by 2 ms; TrueHD timestamps move by at most 1 ms.
  Payloads are untouched. Harmless for playback (well below lip-sync
  tolerance), but a strict copy check needs that tolerance.
- **FFmpeg-written sources** are rounded worse: its Matroska muxer writes
  each DTS frame as 10 or 11 ms, and mkvmerge then moves more packets. Real
  films come from MakeMKV or mkvmerge, so the test film is made with
  mkvmerge too.
- **Text subtitles:** from an FFmpeg-written source, mkvmerge changed one
  SubRip packet by a byte (line ends). The check compares text subtitle
  payloads with line ends normalised.
- **The English UI code differs by build**: Linux v82 knows `en_US` and
  refuses `en`; the official Windows 102.0 knows `en` and refuses `en_US`.
  Take it from `mkvmerge --ui-language list` (the check and the engine do).
- **Every demuxer means probing can guess wrong on raw streams.** With all
  demuxers built, FFmpeg took four very short raw TrueHD streams of the
  harness (1 to 653 access units) for MPEG-TS and failed to open them
  ("could not find codec parameters"). The harness now names the demuxer
  for `.thd` and `.mlp` (`-f truehd` / `-f mlp`), as the scripts already did.
  Rule for the app: always pass `-f truehd` when FFmpeg reads a raw `.thd`.
- Cover art needs a decoder for its size: without one, FFmpeg cannot write
  it to `framemd5` (fingerprints leave cover art out; mkvmerge keeps
  attachments, checked by their bytes).

## 5. Results (CI on PR #21, 2026-12-01)

- Same PCM: 18 files, 20 audio tracks, default and bitexact decode, plus
  the packets of every file: **0 differences** between the Windows and the
  Linux build (float decoders included: AC-3, E-AC-3, lossy DTS).
- Paths: the test film from a 76-character path with non-ASCII folder and
  file names and from a 342-character path: same fingerprint.
- mkvmerge 102.0 on Windows, adding a FLAC track to the test film, the
  DTS-HD MA clip and the TrueHD clip: every original stream kept, chapters
  and attachments unchanged, the FLAC bit for bit the source's PCM.
- `ffmpeg.exe`, `ffprobe.exe` and `mkvmerge.exe` start with only
  `C:\Windows\system32` and `C:\Windows` on PATH.
