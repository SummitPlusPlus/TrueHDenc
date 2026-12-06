# App 0.2: Add or Replace, Dolby targets, sound check

Built 2026-12-06 after Chris's GO, from the plans in
`docs/research/add-or-replace.md`, `dolby-targets-per-dts-type.md` (§6) and
`drop-original-track.md`, and the approved mockup
<https://claude.ai/artifact/1Ad459qYZgXegppCuvmxHr>. This note records what
was built, what was measured, and where the build differs from the plans.

## 1. What the user sees

- Each source audio row has a format list, Add, and Replace (Keep once the
  track is replaced), at the mockup's sizes (list 184 × 26 px, Replace 70 px,
  the buttons column 354 px). The recommended format is first and ends in
  " (Recommended)", the way Windows 11 Settings writes it; no star.
- Nothing is added until Add or Replace is clicked (Chris, 2026-12-06).
- Add: a copy in the picked format; off, with "This track already has a … copy."
  as its tooltip, when the track already has one.
- Replace: adds the picked format if the track doesn't have it yet and leaves
  the track out of the new file. The row is drawn at 45 % opacity and its
  Default button is off. If it was the default track, its first new track
  becomes the default. Keep copies it again. Removing the last new track of a
  replaced track keeps the track again.
- The line under the table names the tracks left out ("Track 1 is left out.",
  "Tracks 1 and 2 are left out.").
- Lossy DTS rows show their bitrate in the Format column ("48 kHz, 768 kbps"),
  since it decides the E-AC-3 bitrate. New rows show the new track's format
  ("48 kHz, 1024 kbps", "48 kHz, 24-bit") and its label as codec and name
  ("E-AC-3 5.1").
- Dolby tracks (AC-3, E-AC-3, E-AC-3 Atmos, TrueHD, TrueHD Atmos) have a
  disabled list and buttons with "… plays on the soundbar as it is. A copy
  would only be bigger." TrueHD sources offered FLAC in 0.1; the mockup shows
  them like the other Dolby tracks, so 0.2 offers nothing for them.
- The Default column's tooltip gets the drop-original plan's ending: "New
  tracks aren't set as default automatically, unless they replace the default
  track."

The format list is drawn by the app (`FormatCombo` in `app/ui/controls.slint`)
instead of Slint's `ComboBox`: the mockup gives every entry a tooltip saying
what the format gives, and Slint's `ComboBox` has no per-entry tooltips. It
takes Up/Down to change the pick, Enter, Space or Alt+Down to open the list,
and reports itself to screen readers as a combo box with the picked entry as
its value.

## 2. How E-AC-3 and AC-3 copies are made

- FFmpeg's `eac3` and `ac3` encoders and muxers are enabled in our build
  (`scripts/ffmpeg-config.sh`).
- Bitrates as planned: E-AC-3 takes the smallest of 640, 768 and 1024 kbit/s
  that is at least the source's bitrate (mkvmerge's `BPS` tag, else
  ffprobe's `bit_rate`), 1024 for lossless sources, 640 for stereo and mono;
  AC-3 640 (448 for stereo and mono).
- 6.1 and 7.1 DTS: the DTS decoder's own 5.1 downmix (`-downmix 5.1(side)`),
  which uses the downmix coefficients the disc carries. Checked on the HRA,
  MA and DTS:X clips: the decoder gives 5.1(side) for all three. The app reads
  the decoded layout from the first frame (`ffprobe -show_frames` with the
  same decoder options) and folds itself if a stream ever decodes to more.
- 6.1 and 7.1 PCM (and DTS where the decoder can't downmix): ITU-R BS.775
  fold into 5.1 (back pair into the side pair at −3 dB, back centre into both
  at −3 dB), then −4.65 dB overall so that no sum can clip.
- AC-3 has one surround pair; FFmpeg's decoders call it the side pair, so a
  back-pair 5.1 source is written as 5.1(side) and checked against that.
- DTS 96/24: its 48 kHz core (`-core_only 1`), no resampling. Other rates
  above 48 kHz: resampled to 48 kHz by FFmpeg's own resampler (`aresample=48000`).
- Encoder delay: FFmpeg's AC-3 and E-AC-3 encoders delay the audio by 256
  samples (their `initial_padding`) and Matroska doesn't carry it. The engine
  drops the first 256 sample frames of the encoder's input, so the decoded
  copy lines up with the source to the sample (measured delay 0 on every
  clip). The first 5.3 ms of the copy is therefore silence; the decoded copy
  is the source length rounded up to the next 1536-sample frame.

## 3. The sound check

A lossy copy can't decode to the source's samples, so the bit-for-bit check
can't apply. The plan (`dolby-targets-per-dts-type.md` §4) asked for the
stored packets' hash plus a sound check with at least 20 dB per one-second
window. Built:

1. **Stored packets:** `ffmpeg -c copy -f md5` of the new track in the new
   file equals the MD5 of the encoder's own output file. Nothing changed the
   stream on its way into the file.
2. **Sound:** the new track is decoded from the new file and compared, in
   lockstep, with a fresh decode of the source through the same downmix,
   fold and resampling (its MD5 must equal the one taken while encoding):
   length within one 1536-sample frame; delay within 1 ms
   (cross-correlation, ±10 ms, median of the first five seconds louder than
   −40 dBFS); no channel with sound in the source silent in the copy; no
   other channel of the copy closer to a source channel than its own (error
   energy less than half); and every second with sound (−60 dBFS or louder)
   at least 10 dB SNR, measured below 8 kHz (4th-order Butterworth), the LFE
   below 120 Hz.

Why 10 dB below 8 kHz and not 20 dB over the whole band: the worst second of
a working encoder depends on the material far more than the plan assumed.

| Material | Worst second, full band | Worst second, below 8 kHz |
|---|---|---|
| Disc clips, E-AC-3 1024 kbit/s | 35.7 dB (plan's measurement) | 40.2 to 45.9 dB |
| Disc clips, AC-3 640 kbit/s | about 25 dB | 28.8 to 33.1 dB |
| Generated tones + noise (test film, PCM tests), both | | 29.1 to 62 dB |
| Uncorrelated noise in every channel, 640 kbit/s | about 11 dB | 14 to 16 dB |
| Copy shifted by 2 ms, swapped channels, garbled second | 0 dB or less | 0 dB or less |

Uncorrelated full-band noise is the hardest case for any perceptual coder
(no masking structure, no inter-channel redundancy), and a working encoder
gets only 11 dB over the whole band, which 20 dB would reject. Above 8 kHz
E-AC-3 and AC-3 code with less precision by design (and AC-3 at 640 kbit/s
cuts off around 20 kHz), so measuring below 8 kHz judges what the encoder
must keep. 10 dB is under every good result and far above every broken one.
The unit tests in `app-core/src/sound.rs` cover each failure (shifted 2 ms,
swapped pair, silent channel, one broken second, short copy, LFE).

The log line names the result, for example: "Track 4: E-AC-3 matches the
source (worst second 41.8 dB at 0:00:07, median 47.4 dB, delay 0.00 ms); its
packets are the ones the encoder wrote (MD5 …)."

## 4. Replace

`Plan.left_out` lists the source tracks the new file leaves out
(`mkvmerge --audio-tracks !ids`). Each must have a new track; a left-out
track can't be the default (the window moves the default to its first new
track). The copies of a left-out track are always checked in full, even with
"Check every new track after writing" off, and nothing is saved if a check
fails. The check after writing reads the left-out track's duration from the
source file.

## 5. Copy check and FFmpeg-made HEVC

Chris chose option 1 (2026-12-06): accept exactly what mkvmerge changes. For
HEVC tracks the copy check no longer compares block durations, and when
packet 0 differs it reads packet 0 of both files (`ffprobe -show_packets
-show_data`), splits both into NAL units (length prefixes of 4 bytes, else 2,
else 1: the first size that splits the whole packet exactly) and compares them without the VPS, SPS and PPS
units (types 32 to 34). Equal: the log says "mkvmerge put the HEVC parameter
sets (N bytes) into the first packet; the packet is otherwise the same." Any
other difference still stops the file. The engine test
`legacy_language_tags_only` makes such a file (FFmpeg copy with the
parameter sets moved out of the packets by `filter_units=remove_types=32|33|34`)
and now runs with the copy check on.

## 6. 32-bit and float PCM

TrueHD stores 24 bits at most. The engine rounds every sample to the nearest
24-bit step (half up; the top step can't round up) and counts samples at full
scale, which it logs as clipped. The encoder's input MD5 is taken after
rounding, so the bit-for-bit check compares the new track with exactly the
rounded samples. FLAC can't store 32-bit or float and is not offered. Engine
test `pcm_32_bit_and_float_to_truehd_24_bit` checks independently that every
decoded sample is on a 24-bit step and within half a step of the source.

## 7. Tests

- `app-core` unit tests: offer lists per source kind, lossy plans, fold,
  sound check, HEVC NAL parsing.
- Engine tests (`app-core/tests/engine.rs`): every real clip with every
  format it offers in one file; PCM 7.1 / 5.1 / 96 kHz stereo to E-AC-3 and
  AC-3; 32-bit and float PCM to TrueHD 24-bit; Replace of two DTS tracks
  ("Planes 2") with the full check off; HEVC copy check.
- App tests: the editor's rows, Add, Replace/Keep, default moves; the window
  test drives the format list, Add and Replace through Slint's testing
  backend.
- CI's "App (Windows)" job converts its test film through the app with
  `--add-tracks` (every offered format of every audio track, Replace on the
  DTS 5.1 track) and checks the log for both sound-check lines and that no
  DTS track is left in the new file. New screenshots `12-add-or-replace` and
  `13-replaced` show the mockup's files in both themes.

## 8. Arc check kit

`/mnt/project-files/app-020-arc-check/` (not in git: excerpts of Chris's
discs), built by `scripts/make-arc-check-020.py` with the app's engine
(`dts2truehd-cli`), played with Arc test 3's runner: Dolby's TrueHD 7.1 as
the control, an E-AC-3 5.1 speaker test, E-AC-3 5.1 at 640, 768 and
1024 kbit/s and AC-3 5.1 at 640 kbit/s from the DTS 5.1 excerpt, and TrueHD
7.1 at 96 kHz (the DTS-HD MA excerpt resampled), with `RESULT-SHEET.md`.
Engine check results: E-AC-3 worst second 26.3 dB (640k), 31.9 dB (768k),
40.2 dB (1024k); AC-3 28.8 dB; delay 0 on all; TrueHD bit for bit.

The HRA 7.1 excerpt through the DTS decoder's own 5.1 downmix gives an
E-AC-3 stream byte for byte equal to the DTS 5.1 excerpt's: that excerpt is
the same disc's core, and the decoder's 5.1 downmix of HRA 7.1 is exactly
the core. That also confirms the downmix path on a real disc.

Until Chris has played the kit, the DD+ cells of `docs/CONVERSIONS.md` are
checked in FFmpeg only.
