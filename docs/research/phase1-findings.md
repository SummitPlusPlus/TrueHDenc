# Phase 1 findings: TrueHD 7.1

2026-11-30. Everything here was measured with the tools in this repository:
FFmpeg n9.1 (`ffmpeg/` submodule), `tests/tools/thd_inspect.py`, `tests/harness.py`,
and the independent `truehdd` 0.6.3 decoder. Raw results:
[`baseline-2026-11-30/`](baseline-2026-11-30/).

## 1. What real Dolby 7.1 TrueHD looks like

From `tests/reference/sample_7.1_TrueHD.mka` (non-Atmos, 48 kHz / 24-bit, 60 s).
All 71,936 access units pass every integrity check, and FFmpeg and truehdd decode
it to identical PCM (truehdd emits TrueHD channel order L R C LFE Ls Rs Lb Rb).

| Field | Value |
|---|---|
| Substreams | 3, `substream_info` 0x7c |
| Substream 0 (2ch presentation) | channels 0–1, sync **0x31ea**, max_matrix_channel 1, 2 matrices |
| Substream 1 (6ch presentation) | channels 2–5, sync **0x31eb**, max_matrix_channel 5, 6 matrices |
| Substream 2 (8ch presentation) | channels 6–7, sync **0x31eb**, max_matrix_channel 7, 5 matrices, matrix noise shift 4 |
| `channel_arrangement` / `channel_arrangement8` | 0x0f (L R C LFE Ls Rs) / 0x4f (+ Lrs Rrs) |
| Presentation modifiers | ch2 = 1 (Lt/Rt), ch6 = 1, ch8 = 0 |
| Peak rate declared | 4.698 Mbit/s; average 3.03 Mbit/s |
| Restart interval | every 128 access units (562 major syncs in 60 s) |

The lower presentations are **real lossless downmixes**: the matrices fold centre
at ≈0.707 and surrounds at ≈0.35, and each higher substream's matrices invert them.
The full inspector output is `tests/reference/sample_7.1_TrueHD.inspect.txt`.

The Atmos reference (`sample_7.1_MLP_FBA_TrueHD_Atmos.mka`) is built differently.
Its 8ch substream recodes all channels 0–7 rather than adding two, and a 4th
substream (sync 0x31ec) carries 14 Atmos elements. That is out of scope here.

## 2. Stock FFmpeg (n9.1) TrueHD encoder

- **7.1, 7.0 and 6.1 input is silently downmixed to 5.1** (all 90 such cases). FFmpeg
  picks the nearest supported layout without a warning. The app must never rely
  on the stock encoder for more than 6 channels.
- Up to 5.1 it decodes bit-exactly in FFmpeg's own decoder (167 of 220 cases fully pass).
- **Inputs of one access unit or less (1–41 samples) produce an undecodable stream** (10 cases).
  This is harmless for films, but it is a bug.
- **truehdd disagrees with 53 FFmpeg-encoded streams that FFmpeg itself decodes
  bit-exactly** (impulses, full-scale white noise, square waves). truehdd decodes
  Dolby's reference identically to FFmpeg, so this points to encoder output that
  only FFmpeg's lenient decoder accepts. Its "stereo presentation" is also the raw L/R channels.
- Code facts (from the plan): the TrueHD layout list ends at 5.1; the encoder only
  ever writes 0x31ea restart headers; FFmpeg's decoder refuses an 8-channel substream
  unless it is 0x31eb.

## 3. Existing open-source encoders

| | harlettizer (`hz-mlp`, `xtask mlp`) | subwoofa (`sw-codec-truehd`) |
|---|---|---|
| Commit tested | `d3eceec` (2026-11-09) | `f87f512` (2026-10-17) |
| License | GPL-3.0-or-later | GPL-3.0 |
| Layouts | 1, 2, 6, 8 channels (others refused) | all 12 tested layouts |
| Lossless in FFmpeg | **138 / 138** encoded cases | fails on 39 cases (incl. "Lossless check failed" on 16-bit 3.0/3.1/4.0) |
| Lossless in truehdd | all 138, apart from 6 sub-access-unit inputs where truehdd keeps the last unit's padding (a decoder behaviour, not an encoder fault) | fails on most cases; on a 60 s 7.1 file truehdd rejects hundreds of units ("huff_lsbs exceeds max_lsbs") |
| 7.1 structure | 2 substreams: 2ch (0x31ea, raw L/R) + 8ch (0x31eb, channels 2–7) | 3 substreams like Dolby: 2ch, 6ch, 8ch |
| Real downmix presentations | no (folds only for object programmes) | yes: stereo and 5.1 folds |
| Size, 7.1 real-ish signals | median 0.238 × raw | median 0.278 × raw |
| Speed | ~0.12 s per 3 s of 7.1 | ~2.5× faster |

Neither tool refuses 7.1 at 176.4/192 kHz (Blu-ray allows 7.1 only up to 96 kHz),
and neither refuses incompressible input that exceeds TrueHD's 18 Mbit/s ceiling
(full-scale white noise at 88.2 kHz and above). An encoder for this project must
enforce both.

**Reading:**
- harlettizer is the only encoder that is lossless and accepted by both decoders.
  It is missing Dolby's 6ch layer and a real stereo fold for channel-based 7.1.
- subwoofa has the right structure, but its streams fail the independent decoder and
  sometimes FFmpeg too. It is not usable as an encoder, though its matrix design is
  worth reading.

## 4. Open question only hardware can answer

Does the Arc Ultra play a 2-substream 7.1 stream as 7.1, or does it need Dolby's
3-substream layout? The test clips in `/mnt/project-files/arc-test/` answer it:

- `arc_test_A_truehd71_harlettizer.mkv`: 2 substreams, lossless in both decoders
- `arc_test_B_truehd71_subwoofa.mkv`: 3 substreams with folds, lossless in FFmpeg, rejected in places by truehdd
- `arc_test_C_flac71.mkv`: FLAC 7.1 control

All three carry the same 60 s channel-identification signal: each speaker in
turn plays its own tone, with as many beeps as its position (L 1, R 2, C 3, LFE 4,
Lb 5, Rb 6, Ls 7, Rs 8). All three decode to the same PCM (MD5 `0156e062`).

## 5. Options for phase 2

1. **Patch FFmpeg** (the original plan): 0x31eb headers, a 3rd substream, real folds,
   rate/peak limits, plus fixing the short-input and truehdd-disagreement bugs. High effort.
2. **Build on harlettizer's `hz-mlp`** (a Rust crate, the same language as the app): add the 6ch
   substream and channel-based folds using its existing fold machinery, plus rate/peak
   limits. It starts from an encoder that is already lossless in two decoders.
   Licensing: linking it makes the app GPL-3. That is fine for personal use and a free
   release, but the app's source would have to be published with any binary we distribute.
3. **Ship FLAC only for 7.1**: already works bit-exactly today (see `docs/CONVERSIONS.md`).
   This is the PLAN.md fallback if the Arc rejects 7.1 TrueHD.

Which of 1 or 2 is right depends on the Arc test in section 4.
