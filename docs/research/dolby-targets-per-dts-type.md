# The right Dolby target for each kind of DTS

2026-12-05/06. Plan only: nothing is built until Chris gives the GO.

**Why.** Chris's chain (Plex on Windows → TV → Sonos Arc Ultra over eARC) plays **no
DTS of any kind**. That is the reason the project exists. Every DTS track therefore
needs a Dolby (or PCM) copy, but not the same one: a lossless TrueHD copy of a lossy
DTS 5.1 track sounds the same as the original and is 2.7 times its size ("Planes 2"
nearly doubled). Chris's rule (2026-12-05): DTS-HD MA → TrueHD is required; plain DTS →
TrueHD is overkill; the app must offer the sensible Dolby target for each DTS version.

This replaces section 3 of `drop-original-track.md`, which wrongly said the Arc plays
the plain DTS core. (Sonos's page lists "DTS" for its home theater products, but
Chris's chain does not play it, and the app must not count on it anywhere.)

## 1. Facts checked

### FFmpeg's E-AC-3 (Dolby Digital Plus) encoder, at our pinned commit

Read in `libavcodec/ac3enc.c` and `eac3enc.c` at `74e4393595cf` (the `ffmpeg`
submodule):

- **5.1 at most.** The encoder accepts only the layouts of `ff_ac3_ch_layouts`: mono
  to 5.1 (side or back). No 6.1 or 7.1: it writes one independent substream and no
  dependent substream (`eac3enc.c`: "stream type = independent", "substream id = 0").
  FFmpeg ticket [#3595](https://trac.ffmpeg.org/ticket/3595) (">6 channels in E-AC-3")
  is still open.
- **AC-3's coding tools in an E-AC-3 frame.** It writes "AHT enabled = no" and "SPX
  enabled = no": no adaptive hybrid transform, no spectral extension. So per bit it
  codes like the AC-3 encoder. What E-AC-3 adds for us is a higher bitrate: AC-3
  stops at 640 kbit/s, FFmpeg's E-AC-3 goes up to 1024 kbit/s at 48 kHz (2048 words
  per 1536-sample frame).
- **32, 44.1 and 48 kHz only.** A 96 kHz source has to become 48 kHz first.
- **256 samples of encoder delay** (`initial_padding = AC3_BLOCK_SIZE`): the decoded
  track starts 5.3 ms late unless the engine compensates (measured below).
- Our build doesn't enable the encoder yet: `scripts/ffmpeg-config.sh` lists only
  `truehd, mlp, flac, pcm_*` encoders. `eac3` has to be added (LGPL, no new library).
  That is a build-config change, so the build PR updates `docs/CONVERSIONS.md`.

### Measured: bitrate against fidelity (`sample_5.1_DTS`, 1509 kbit/s DTS core)

Decoded with `-flags bitexact` as the engine does, encoded with FFmpeg 6.1.1 (same
encoder code as n9.1 for these paths), decoded again and compared with the source
PCM after removing the 256-sample delay. SNR is waveform error, not a listening
score, but it shows how much the bitrate buys:

| Encode | Size vs original | SNR per channel (dB) | Worst 1 s window | Median 1 s |
|---|---|---|---|---|
| AC-3 448k | 0.30 × | 20 to 28 | 19.8 dB | 22.9 dB |
| AC-3 640k | 0.42 × | 28 to 35 | 26.8 dB | 30.3 dB |
| E-AC-3 640k | 0.42 × | 27 to 30 | 25.1 dB | 29.6 dB |
| E-AC-3 768k | 0.51 × | 32 to 35 | 30.0 dB | 33.2 dB |
| **E-AC-3 1024k** | **0.68 ×** | **40 to 44** | **35.7 dB** | **43.1 dB** |
| (TrueHD, for comparison) | 2.8 × | lossless | | |

Reading: AC-3 640k and E-AC-3 640k are the same quality (as the code says), and each
step up in bitrate buys about 4 dB. 1024 kbit/s, FFmpeg's ceiling, is the closest a
lossy copy of a lossy track gets, and the file still gets **smaller** than with the
DTS original. Streaming services use 640 to 768 kbit/s for DD+; Blu-ray allows up to
1.7 Mbit/s; the DD+ format itself up to 6.1 Mbit/s, so 1024 is inside every limit.

### How the app tells the DTS kinds apart (`app-core/src/probe.rs`)

ffprobe's `profile` field (FFmpeg's `profiles.c`): `DTS`, `DTS-ES`, `DTS 96/24`,
`DTS-HD HRA`, `DTS-HD MA`, `DTS-HD MA + DTS:X`, `DTS-HD MA + DTS:X IMAX`, `DTS Express`.
The reference clips read as `DTS`, `DTS-HD HRA`, `DTS-HD MA` and `DTS-HD MA + DTS:X`.
Today `SourceKind::Dts` lumps DTS, DTS-ES, DTS 96/24 and DTS Express together; the
build splits them (or keeps the profile next to it) because they get different targets.

- **DTS-ES Discrete 6.1** carries the back centre as an extension (XCh); FFmpeg
  decodes 6.1 and subtracts it from the surrounds again (`dca_core.c`, "Undo embedded
  XCH downmix"). The 5.1 core is the disc's own 5.1 downmix of the 6.1 mix.
- **DTS-ES Matrix** has no extension: FFmpeg decodes 5.1 with the back centre
  matrixed into the surrounds (like Dolby Surround EX). It reads as `DTS`, and is
  treated as DTS 5.1. Both ES cases come from FFmpeg's code; we have no ES clip.
- **The disc's own 5.1 downmix** is available from the DTS decoder:
  `-downmix 5.1(side)` makes it use the downmix coefficients embedded in the stream
  instead of us folding channels. Checked on our clips: `sample_7.1_DTS-HD-HRA` comes
  out as 5.1, peak −1.0 dBFS; `sample_7.1_DTS-HD-MA` 5.1, peak −3.3 dBFS. No clipping,
  and the mix is the one the disc's mastering chose, not ours. (Plain `5.1` is
  refused by the decoder; the name must be `5.1(side)`.)
- **DTS 96/24** is a 48 kHz core plus an extension for the band above 24 kHz.
  `-core_only 1` decodes the 48 kHz core: exactly the audio under 24 kHz, no
  resampler needed. E-AC-3 cuts off below 24 kHz anyway.

### What reaches the Arc Ultra

From Sonos's [Supported home theater audio formats](https://support.sonos.com/en-us/article/supported-home-theater-audio-formats):
Arc Ultra plays Dolby Digital and Dolby Digital Plus (ARC or eARC), and Dolby TrueHD
and multichannel PCM with eARC. Chris's chain: TrueHD 7.1 / 5.1 from `thdenc` played
(Arc test 3), FLAC 7.1 / 5.1 played as PCM (Arc test 2). **Not yet checked on his
chain: DD+ made by FFmpeg, and DD+ at 1024 kbit/s.** Plex forum reports show DD+
passthrough working with Arcs, but that is not our test. The build ships a small
check kit for this (section 4).

## 2. Proposed target per DTS kind

"Suggested" = the button the app highlights; the others stay available.

| Source (ffprobe profile) | Suggested target | Also offered | Not offered | Why |
|---|---|---|---|---|
| DTS-HD MA 7.1 / 5.1 / other layouts (`DTS-HD MA`) | **TrueHD**, same layout | FLAC | E-AC-3 | Lossless source: TrueHD keeps it lossless and 7.1. A lossy copy would throw that away. Chris: required. |
| DTS:X (`DTS-HD MA + DTS:X`, `… IMAX`) | **TrueHD 7.1** (the bed) | FLAC | E-AC-3 | As MA. Objects can't be decoded by any open decoder. |
| DTS-HD HRA 7.1 / 6.1 (`DTS-HD HRA`) | **TrueHD**, same layout | E-AC-3 5.1, FLAC | | DTS-HD family: Chris's rule, and only TrueHD keeps 7.1 (FFmpeg's E-AC-3 stops at 5.1). The TrueHD copy is 2.7 × the original, so E-AC-3 5.1 (from the disc's own 5.1 downmix, at 0.5 × the size) is there for anyone who'd rather have small. |
| DTS-HD HRA 5.1 | **E-AC-3 5.1** | TrueHD, FLAC | | Lossy and 5.1: TrueHD gains nothing but size. |
| DTS 5.1 core (`DTS`), incl. DTS-ES Matrix | **E-AC-3 5.1** | TrueHD, FLAC | | Chris: TrueHD is overkill. E-AC-3 1024k is smaller than the original. |
| DTS-ES Discrete 6.1 (`DTS-ES`) | **E-AC-3 5.1** (the disc's own 5.1 downmix) | TrueHD 6.1, FLAC | | "Normal DTS" family. The back centre goes into the surrounds the way the disc's mastering put it there; a 5.1 system plays it that way anyway. TrueHD 6.1 keeps the discrete back centre at 2.7 × the size. |
| DTS 96/24 (`DTS 96/24`) | **E-AC-3 5.1** at 48 kHz (core decoded) | TrueHD at 96 kHz, FLAC | | Lossy. The 96 kHz part is above what E-AC-3 carries. |
| DTS Express (`DTS Express`, commentary, usually 2.0) | **E-AC-3**, same layout | TrueHD, FLAC | | Low-bitrate lossy secondary track. |
| DTS mono / 2.0 / other layouts ≤ 5.1 | **E-AC-3**, same layout | TrueHD, FLAC | | Lossy. |
| PCM 5.1 / 7.1 / other layouts (`pcm_s16le`, `pcm_s24le`, …) | **TrueHD**, same layout | FLAC | E-AC-3 | Lossless: TrueHD keeps it bit for bit and is **bitstreamed** to the Arc as Dolby TrueHD, so the player can't change it. PCM (and FLAC, which the player decodes to PCM) goes through the player's and the OS's audio path, where it can be resampled, volume-scaled or downmixed without any sign of it (Chris, 2026-12-06). |
| PCM 2.0 / mono | **TrueHD**, same layout | FLAC | E-AC-3 | As above; stereo PCM plays everywhere, so a copy is optional. |

Lossless sources other than DTS keep today's offers; E-AC-3 is not offered for them
(it would only lose quality). For **PCM** (Chris has films with PCM 5.1, 2026-12-06) the suggested target is
**TrueHD**, same layout. The reason is bitstreaming: a Dolby track goes to the Arc
untouched and the Arc shows its format, so it is known to arrive as it is. PCM is sent
as PCM by the player, and the player or Windows can resample it, change its volume or
downmix it on the way without any sign of it (Chris, 2026-12-06). The same is why FLAC
(decoded to PCM by the player) is never the suggested target. As a side effect TrueHD
is smaller: about 0.6 × the size of 24-bit PCM (the 5.1 DTS clip decoded to 24-bit:
6.9 Mbit/s as PCM, 4.2 as TrueHD; quieter real mixes compress more), and with the
original left out (`drop-original-track.md`) the file shrinks. The app already
converts PCM to TrueHD bit for bit today (`docs/CONVERSIONS.md`, FLAC or PCM row); the
build only adds the suggested button. PCM in Matroska has no channel mask, so 6
channels are read as 5.1. AC-3, DD+, DD+ Atmos, TrueHD: unchanged, no new
track.

### E-AC-3 bitrate

The smallest of **640, 768, 1024 kbit/s** that is at least the source's bitrate, never
above 1024. A full-rate DTS core (1509 or 1536 kbit/s) gets 1024; a half-rate core
(754 or 768 kbit/s, common on DVDs and some European Blu-rays) gets 768; Express and
stereo get 640 at most, which for 2.0 is far above transparent. No Settings option
(one fewer thing to set; added later only if someone asks).

Why not AC-3: the Arc plays DD+, and AC-3's 640k ceiling measured 9 dB worse than
E-AC-3 1024k. AC-3 stays ⏳ in `docs/CONVERSIONS.md` for players that lack DD+.

## 3. In the app

### Track editor

- A third button, **Add E-AC-3**, next to Add FLAC and Add TrueHD. The Audio column
  already says "E-AC-3" and "AC-3", so the button uses the same name. New track title:
  "E-AC-3 5.1" (as "TrueHD 7.1" today).
- The suggested button uses the accent style (Slint's primary button, as Start in
  the toolbar); the others stay plain. Tooltips, in the mockup's tone:
  - Add E-AC-3 (DTS 5.1): "Dolby Digital Plus 5.1 at 1024 kbps. Smaller than the DTS
    track and plays on Dolby-only soundbars."
  - Add E-AC-3 (6.1/7.1 source): "Dolby Digital Plus 5.1, using the track's own 5.1
    downmix."
  - Add TrueHD (lossy DTS): "Lossless copy of this DTS track: sounds the same, about 3
    times larger."
  - Add E-AC-3 disabled (MA, DTS:X): "DTS-HD MA is lossless. Use TrueHD to keep it
    lossless." (same disabled-button tooltip pattern as today)
- The Audio column names the kind: "DTS-ES 6.1", "DTS 96/24 5.1", "DTS Express 2.0"
  instead of "DTS".
- The planned "Arc plays plain DTS" tooltip of `drop-original-track.md` §3 is dropped.

Wording check: HandBrake names its encoders "AC3", "E-AC3", "TrueHD", "FLAC 24-bit";
we keep the dash the Audio column already uses.

### Engine (`app-core`)

- `Target::Eac3 { bitrate }`; `offer.rs` returns the suggested target and the offers
  by the table above; `probe.rs` splits the DTS kinds by profile.
- Decode for E-AC-3: `-flags bitexact`, plus `-downmix 5.1(side)` for 6.1 / 7.1
  sources and `-core_only 1` for 96 kHz sources; encode with FFmpeg `-c:a eac3
  -b:a …` to a temporary `.eac3`, which mkvmerge muxes as today.
- **Delay:** compensate the 256-sample encoder delay so the new track lines up with
  the original (mkvmerge `--sync`, or trimming one frame and shifting). The check
  below requires it to land within 1 ms.
- FFmpeg build: add `eac3` to `--enable-encoder` (Linux and Windows share the list).

### The check after encoding

A lossy copy can't decode to the source's samples, so the bit-for-bit check becomes
two checks for E-AC-3 tracks:

1. **Stored stream, bit for bit.** The E-AC-3 packets in the new file are hashed and
   must match what the encoder wrote (nothing lost in muxing).
2. **Sound check against the source.** The new track is decoded from the new file and
   compared with the PCM that went into the encoder: same channels and layout, same
   length within one frame, delay within 1 ms, each channel matches its own source
   channel better than any other (catches swapped channels), no channel silent that
   wasn't, and every 1-second window with sound at least **20 dB** SNR. Measured at
   1024k: worst window 35.7 dB, so 20 dB leaves room for hard passages yet catches a
   broken, shifted or wrong-channel track at once. The build calibrates the threshold
   on every reference clip and the test film before fixing it.

The log line says which check ran: "Track 3: E-AC-3 matches the source (worst
second 35.7 dB)."

Settings' "Compare the new tracks with the source" covers both kinds.

### With "leave the original out" (`drop-original-track.md`)

Same design, one change: for a track whose original is left out and replaced by an
E-AC-3 copy, the sound check above is forced (as the bit-for-bit check is for
lossless copies). Remove's tooltip: "Leave this track out of the new file. The new
track is checked against it first." For Planes 2 that means: two DTS 5.1 tracks →
two E-AC-3 5.1 tracks at 1024k, originals left out → the audio takes about 0.68 × the
space of the original DTS tracks, instead of about 3.8 × with DTS plus TrueHD as today.
(If the tracks are DTS-HD MA instead, TrueHD with the original left out makes the file
smaller than the source, as measured.)

## 4. Arc check (Chris runs it himself)

A small zip, same style as the earlier kits: three clips from `sample_5.1_DTS` as
E-AC-3 5.1 at 640, 768 and 1024 kbit/s (made by the app's engine), plus one HRA 7.1 →
E-AC-3 5.1 downmix. Played in Plex HTPC; the Sonos app should show "Dolby Digital Plus
5.1" for each. If 1024 fails on his chain and 768 plays, the cap becomes 768 (one
constant). This decides the ✅ marks of the E-AC-3 column.

## 5. Effort

One build thread, **Opus 5.5, high effort recommended**: the sound check and the delay
compensation need care to be right on the first try (medium would work, with a higher
chance of a second CI round). FFmpeg config, profile split, offers and suggested
button, E-AC-3 encode path, delay, both checks, engine tests on every DTS clip,
Windows CI, light/dark screenshots of the editor, the Arc check kit. About **2 to 3
hours plus CI** (the FFmpeg rebuild on Windows adds CI time). Build it before
"leave the original out", which then only needs its forced-check line for E-AC-3.

**Faster/cheaper option (labeled as such):** Add E-AC-3 only for plain DTS 5.1, fixed
1024k, no profile split (ES, 96/24 and HRA keep today's offers), no suggested button,
check = stored-stream hash plus layout and length (no sound comparison). About 60 to
90 minutes, but DTS-ES, 96/24 and HRA 5.1 still only get the oversized lossless copy,
and a wrong-channel or shifted E-AC-3 track would not be caught.
