# Step 0: test bench, size baseline and what the new checks found

2026-11-30, step 0 of `docs/ENCODER-PLAN.md`. Everything here was measured with
the tools in this repository: FFmpeg n9.1 (`ffmpeg/`), truehdd release 0.6.4,
`tools/thdcheck`, `tests/harness.py`.

## 1. What the harness checks now

For every stream an encoder writes, `tests/harness.py` still runs phase 1's
checks (lossless in FFmpeg and truehdd, `thd_inspect` clean, presentations
classified, Matroska remux), and its verdict column is unchanged so earlier
results can be compared (`--baseline`). Added in step 0:

| Check | How |
|---|---|
| Strict conformance | `thdcheck --json`: verdict and every rule hit |
| Every presentation in every decoder | Each presentation `thdcheck` decodes (2ch, 6ch, 8ch) is also decoded by FFmpeg (`-downmix stereo`, `-downmix 5.1(side)`, or the widest) and truehdd (`--presentation`), reordered to TrueHD channel order and compared per channel by MD5 of s24le. `agree`: no two decoders that returned it differ. `complete`: all three returned it |
| Second opinion | `truehdd verify --json` |
| HDMI packing | FFmpeg's `spdif` muxer (MAT), every warning recorded |
| Fourth decoder (informational) | hz-mlp's test-tree decoder, see §4 |

`harness.py --check-stream FILE.thd OUT` runs the new checks on a stream with no
source, which is how the Dolby references are checked. Both pass everything:

| Reference | thdcheck | Presentations | truehdd verify | MAT |
|---|---|---|---|---|
| `sample_7.1_TrueHD.mka` | PASS | 2ch, 6ch, 8ch identical in FFmpeg, truehdd, thdcheck | conformant | clean |
| `sample_7.1_MLP_FBA_TrueHD_Atmos.mka` | PASS | 2ch, 6ch, 8ch identical in FFmpeg, truehdd, thdcheck | conformant | clean |

FFmpeg's channel names map onto TrueHD's as L→FL, R→FR, C→FC, Ls→SL, Rs→SR,
Lb→BL, Rb→BR (the 8ch digests of Dolby's 7.1 match only with this mapping, so
TrueHD's Ls/Rs are FFmpeg's side pair).

## 2. Corpus added

- `--set stress`: mono, stereo, 5.1, 7.1 at 24-bit with every channel the same
  full-scale signal (square, sine, noise), digital silence, silence followed by
  a full-scale noise burst, and 16-bit audio in a 24-bit track; mono and stereo
  at 1, 39, 41 and 5,127 samples.
- `--set real`: the PCM FFmpeg decodes from Dolby's TrueHD 7.1 reference (60 s),
  the DTS-HD MA 7.1 clip (60 s) and the DTS:X clip's 7.1 bed (42 s).

## 3. Size baseline

The figure later steps are measured against. Same PCM in, bytes of the raw
`.thd` out. Dolby's stream is its own encode of that PCM (the 60 s excerpt in
`tests/reference/`, cut at a major sync by stream copy).

**7.1, Dolby reference PCM** (69,058,560 bytes of 24-bit PCM):

| Stream | Bytes | × Dolby | Notes |
|---|---|---|---|
| Dolby (3 substreams, real 2.0 and 5.1 folds) | 22,726,444 | 1.000 | thdcheck PASS |
| hz-mlp (harlettizer `d3eceec`) | 20,148,684 | 0.887 | 2 substreams, no folds; thdcheck FAIL on layout. `--presentation` writes the same bytes for channel input |
| subwoofa `f87f512` | 27,114,822 | 1.193 | 3 substreams with folds; thdcheck FAIL (huff_lsbs, lossless check) |
| FFmpeg n9.1 | n/a | | refuses 7.1: writes a 5.1 downmix (25,083,858 bytes) |
| FLAC -8 (for scale) | 18,803,723 | 0.827 | |

**5.1, Dolby's 6ch presentation** (FFmpeg `-downmix 5.1(side)` of the reference,
bit-identical in all three decoders), against Dolby's first two substreams cut
out with `tests/tools/thd_patch.py --keep-substreams 2`:

| Stream | Bytes | × Dolby | Notes |
|---|---|---|---|
| Dolby, substreams 0+1 (real stereo fold) | 19,766,396 | 1.000 | |
| FFmpeg n9.1 | 19,765,622 | 1.000 | lossless (same PCM MD5 as Dolby's 6ch); its 2ch layer is raw L/R, not a fold; PASS WITH WARNINGS |
| hz-mlp | 18,916,136 | 0.957 | PASS WITH WARNINGS |
| subwoofa | 18,972,048 | 0.960 | FAIL |
| FLAC -8 | 17,527,868 | 0.887 | |

**Reading.** Without folds, hz-mlp is 11 % smaller than Dolby at 7.1 and 4 %
smaller at 5.1. Dolby pays for its folds: the two 7.1-only channels cost Dolby
2.96 MB (15 % on top of its 5.1). hz-mlp's own notes report 6 to 11 % more with
folds; subwoofa, the only encoder here with real folds, is 19 % above Dolby and
not decodable cleanly. So the step 5 gate (≤ 1.05 × Dolby, with folds) asks for
folds about as cheap as Dolby's, and an encoder without folds beating Dolby is
not evidence that this is easy.

Other real clips, for later steps (bytes; FFmpeg is 5.1 only):

| Clip | hz-mlp | subwoofa | FFmpeg (5.1) | FLAC -8 |
|---|---|---|---|---|
| DTS-HD MA 7.1, 60 s | 40,736,188 | 41,289,134 | 31,138,590 | 38,570,421 |
| DTS:X 7.1 bed, 42 s | 8,443,612 | 10,551,592 | 7,354,072 | 7,667,865 |

## 4. hz-mlp's test-tree decoder as a fourth decoder

It builds with a 15-line test target (`scripts/build-candidates.sh`), but it is
not usable as a judge of Dolby-style streams:

- Its own header says it follows the shape of FFmpeg's `mlpdec.c`, and it reuses
  hz-mlp's bitstream reader, so it adds an implementation, not independent
  knowledge.
- On Dolby's 7.1 it refuses the 8ch presentation ("a matrix that adds dither is
  not decoded here") and reports lossless-check mismatches on the 2ch and 6ch
  presentations, where FFmpeg, truehdd and thdcheck all agree and pass every check.
- On subwoofa's streams it refuses "a matrix with bypassed low bits".

The harness runs it when `HZMLP_DECODE` is set and records whether it agrees
(`hzmlp_same`) or why it refused, but it never counts towards a verdict.

## 5. What the new checks found

- **thdcheck did not drop end-of-stream padding.** It digested the whole last
  access unit, while FFmpeg and truehdd drop the `zero_samples` the end-of-stream
  marker names (Dolby 2018 §4.6.4). Found on the DTS:X bed (42 s, not a whole
  number of access units), where thdcheck's PCM differed from both. Fixed in
  this step, with a fixture test (`end_of_stream_padding_is_not_output`). The
  lossless check is unaffected. This matters for step 1, whose gate includes a
  partial last frame.
- **truehdd keeps that padding on some short streams** (1, 39 and 5,127 samples
  from hz-mlp and subwoofa: 39, 1 and 33 extra samples). Phase 1 counted these
  as truehdd failures. The harness now cuts truehdd's output to thdcheck's
  sample count and records `truehdd_extra_samples`, so the old verdict column
  still shows them as FAIL, as in phase 1, while the new checks do not.
- **FFmpeg cannot always be asked for a presentation.** On a 5.0 stream from its
  own encoder, `-downmix stereo` returns all 5 channels. The harness reports
  that as "not every decoder", not as a disagreement.
- **FFmpeg's encoder breaks on full-scale in-phase input.** Its 5.1 stream of
  the in-phase full-scale square (7.1 input, downmixed) fails thdcheck with
  `block.huff-lsbs` and `block.sample-range`, and truehdd cannot parse it.

## 6. Full run against phase 1 (the step 0 gate)

GitHub Actions, workflow_dispatch run 46488948350 (full=true), 2026-11-30,
18:52 to 19:46 UTC: all 355 cases (phase 1's 320 plus the 35 new ones) with
thdenc, FFmpeg, harlettizer and subwoofa. Report and results:
[`baseline-step0-2026-11-30/`](baseline-step0-2026-11-30/); later steps compare
with `--baseline docs/research/baseline-step0-2026-11-30/results.json.gz`.

**Phase 1's verdict is reproduced for every one of the 320 old cases and all
three encoders (0 changed).** Phase 1 checks on all 355 cases:

| encoder | PASS | FAIL | downmixed | encode fail |
|---|---|---|---|---|
| FFmpeg | 176 | 64 | 115 | 0 |
| harlettizer | 167 | 12 | 0 | 176 |
| subwoofa | 89 | 212 | 22 | 32 |
| thdenc | 0 | 0 | 0 | 355 (skeleton, as expected) |

Step 0 checks on the streams written:

| encoder | streams | thdcheck PASS | PASS WITH WARNINGS | FAIL | presentations agree | every decoder returned every presentation | truehdd verify conformant | MAT clean |
|---|---|---|---|---|---|---|---|---|
| FFmpeg | 355 | 0 | 209 | 146 | 252 | 59 | 247 | 335 |
| harlettizer | 179 | 0 | 117 | 62 | 179 | 179 | 170 | 179 |
| subwoofa | 323 | 0 | 47 | 276 | 151 | 209 | 138 | 297 |

No existing encoder gets a clean PASS on any case. Where decoders disagree,
it is truehdd that differs from FFmpeg and thdcheck in most presentations
(FFmpeg's streams: 155 presentations, subwoofa's: 284), as phase 1 found for
truehdd on the widest one; FFmpeg is the odd one out in 37 and 74. On
harlettizer's streams all three always agree.

## 7. The version of truehdd

The plan named truehdd 0.7.2 as current. That is the version of its `truehd`
library on the main branch. The newest release of the program on 2026-11-30 is
tag 0.6.4 (library 0.7.4, 2026-11-14); crates.io stops at 0.6.3. The harness
builds tag 0.6.4 from git.
