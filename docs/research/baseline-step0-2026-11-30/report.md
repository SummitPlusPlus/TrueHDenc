# TrueHD harness report

FFmpeg: `/home/runner/work/DTS-To-TrueHD/DTS-To-TrueHD/build/ffmpeg-linux/install/bin/ffmpeg`  truehdd: `/home/runner/work/DTS-To-TrueHD/DTS-To-TrueHD/build/candidates/tools/bin/truehdd`  thdcheck: `/home/runner/work/DTS-To-TrueHD/DTS-To-TrueHD/tools/thdcheck/target/release/thdcheck`  hz-mlp decoder: `/home/runner/work/DTS-To-TrueHD/DTS-To-TrueHD/build/candidates/tools/bin/hzmlp-decode`

## Summary

Phase 1 checks (lossless in FFmpeg and truehdd, `thd_inspect` clean):

| encoder | cases | PASS | FAIL | downmixed | encode fail |
|---|---|---|---|---|---|
| ffmpeg | 355 | 176 | 64 | 115 | 0 |
| harlettizer | 355 | 167 | 12 | 0 | 176 |
| subwoofa | 355 | 89 | 212 | 22 | 32 |
| thdenc | 355 | 0 | 0 | 0 | 355 |

Step 0 checks, on every stream that was written:

| encoder | streams | thdcheck PASS | PASS WITH WARNINGS | FAIL | all presentations agree | every decoder returned every presentation | truehdd verify conformant | MAT packs clean |
|---|---|---|---|---|---|---|---|---|
| ffmpeg | 355 | 0 | 209 | 146 | 252 | 59 | 247 | 335 |
| harlettizer | 179 | 0 | 117 | 62 | 179 | 179 | 170 | 179 |
| subwoofa | 323 | 0 | 47 | 276 | 151 | 209 | 138 | 297 |
| thdenc | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

thdcheck rules hit (streams per rule):

| encoder | severity | rule | streams |
|---|---|---|---|
| ffmpeg | error | `block.sample-range` | 61 |
| ffmpeg | error | `layout.assignment-mismatch` | 44 |
| ffmpeg | error | `layout.copy-assignment` | 44 |
| ffmpeg | error | `block.huff-lsbs` | 36 |
| ffmpeg | error | `block.filter` | 34 |
| ffmpeg | error | `au.first-major-sync` | 16 |
| ffmpeg | error | `timing.peak-exceeded` | 16 |
| ffmpeg | error | `timing.rate-limit` | 8 |
| ffmpeg | warning | `restart.hires-output-timing` | 339 |
| ffmpeg | warning | `timing.peak-mismatch` | 332 |
| ffmpeg | warning | `fold.not-a-downmix` | 259 |
| ffmpeg | warning | `timing.dee-schedule` | 16 |
| harlettizer | error | `layout.assignment-mismatch` | 60 |
| harlettizer | error | `layout.copy-assignment` | 60 |
| harlettizer | error | `layout.presentation-channels` | 60 |
| harlettizer | error | `timing.underrun` | 5 |
| harlettizer | warning | `timing.dee-schedule` | 166 |
| harlettizer | warning | `timing.peak-mismatch` | 143 |
| harlettizer | warning | `fold.not-a-downmix` | 109 |
| harlettizer | warning | `restart.hires-output-timing` | 36 |
| harlettizer | warning | `timing.latency-low` | 5 |
| subwoofa | error | `restart.lossless-check` | 193 |
| subwoofa | error | `block.huff-lsbs` | 161 |
| subwoofa | error | `layout.copy-assignment` | 148 |
| subwoofa | error | `layout.substream-count` | 104 |
| subwoofa | error | `block.sample-range` | 73 |
| subwoofa | error | `layout.assignment-mismatch` | 66 |
| subwoofa | error | `timing.peak-exceeded` | 31 |
| subwoofa | error | `timing.rate-limit` | 8 |
| subwoofa | error | `segment.terminator` | 5 |
| subwoofa | warning | `restart.hires-output-timing` | 323 |
| subwoofa | warning | `timing.peak-mismatch` | 301 |
| subwoofa | warning | `timing.dee-schedule` | 31 |
| subwoofa | warning | `fold.not-a-downmix` | 20 |

## Against the baseline

Baseline: `docs/research/baseline-2026-11-30/results.json.gz`. Verdict column only (checks 1-6).

| encoder | cases compared | same verdict | changed | missing in baseline |
|---|---|---|---|---|
| ffmpeg | 355 | 320 | 0 | 35 |
| harlettizer | 355 | 320 | 0 | 35 |
| subwoofa | 355 | 320 | 0 | 35 |
| thdenc | 355 | 0 | 0 | 355 |

## Cases

| case | encoder | verdict | thdcheck, step 0 checks | substreams (sync, ch, mmc) | 6ch pres | 2ch pres | size vs FLAC | stream errors |
|---|---|---|---|---|---|---|---|---|
| core_2.1_16b_48000_correlated_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.079 | 0 |
| core_2.1_16b_48000_correlated_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_correlated_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 0.386 | 0 |
| core_2.1_16b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_dc_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 10.013 | 0 |
| core_2.1_16b_48000_dc_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_dc_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 8.447 | 0 |
| core_2.1_16b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_ident_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 3.977 | 0 |
| core_2.1_16b_48000_ident_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 4.123 | 0 |
| core_2.1_16b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.304 | 0 |
| core_2.1_16b_48000_impulse_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 0.994 | 0 |
| core_2.1_16b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_lsb_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.523 | 0 |
| core_2.1_16b_48000_lsb_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_lsb_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.162 | 0 |
| core_2.1_16b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_pink_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.113 | 0 |
| core_2.1_16b_48000_pink_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.064 | 0 |
| core_2.1_16b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_silence_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 9.158 | 0 |
| core_2.1_16b_48000_silence_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_silence_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 10.732 | 0 |
| core_2.1_16b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_square_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.070 | 0 |
| core_2.1_16b_48000_square_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.062 | 0 |
| core_2.1_16b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_sweep_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.489 | 0 |
| core_2.1_16b_48000_sweep_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_sweep_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.073 | 0 |
| core_2.1_16b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_tones_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.954 | 0 |
| core_2.1_16b_48000_tones_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_tones_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.316 | 0 |
| core_2.1_16b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_white_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.114 | 0 |
| core_2.1_16b_48000_white_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_16b_48000_white_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.059 | 0 |
| core_2.1_16b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_correlated_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.052 | 0 |
| core_2.1_24b_48000_correlated_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_correlated_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 0.415 | 0 |
| core_2.1_24b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_dc_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 10.391 | 0 |
| core_2.1_24b_48000_dc_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_dc_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 8.371 | 0 |
| core_2.1_24b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_ident_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 2.293 | 0 |
| core_2.1_24b_48000_ident_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 2.423 | 0 |
| core_2.1_24b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.246 | 0 |
| core_2.1_24b_48000_impulse_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.163 | 0 |
| core_2.1_24b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_lsb_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.507 | 0 |
| core_2.1_24b_48000_lsb_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_lsb_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.159 | 0 |
| core_2.1_24b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_pink_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.070 | 0 |
| core_2.1_24b_48000_pink_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.040 | 0 |
| core_2.1_24b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_silence_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 9.049 | 0 |
| core_2.1_24b_48000_silence_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_silence_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 10.604 | 0 |
| core_2.1_24b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_square_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.038 | 0 |
| core_2.1_24b_48000_square_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.035 | 0 |
| core_2.1_24b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_sweep_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.175 | 0 |
| core_2.1_24b_48000_sweep_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_sweep_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 0.930 | 0 |
| core_2.1_24b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_tones_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.234 | 0 |
| core_2.1_24b_48000_tones_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_tones_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 0.812 | 0 |
| core_2.1_24b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_white_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.075 | 0 |
| core_2.1_24b_48000_white_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_2.1_24b_48000_white_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.039 | 0 |
| core_2.1_24b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_correlated_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.079 | 0 |
| core_3.0_16b_48000_correlated_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_correlated_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 0.443 | 0 |
| core_3.0_16b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_dc_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 10.060 | 0 |
| core_3.0_16b_48000_dc_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_dc_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 8.583 | 0 |
| core_3.0_16b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_ident_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 3.922 | 0 |
| core_3.0_16b_48000_ident_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 4.895 | 0 |
| core_3.0_16b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.305 | 0 |
| core_3.0_16b_48000_impulse_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.042 | 0 |
| core_3.0_16b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_lsb_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.519 | 0 |
| core_3.0_16b_48000_lsb_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_lsb_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.255 | 0 |
| core_3.0_16b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_pink_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.114 | 0 |
| core_3.0_16b_48000_pink_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.065 | 0 |
| core_3.0_16b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_silence_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 9.200 | 0 |
| core_3.0_16b_48000_silence_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_silence_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 10.795 | 0 |
| core_3.0_16b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_square_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.070 | 0 |
| core_3.0_16b_48000_square_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.128 | 0 |
| core_3.0_16b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_sweep_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.489 | 0 |
| core_3.0_16b_48000_sweep_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_sweep_3s | subwoofa | FAIL | FAIL | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.247 | 0 |
| core_3.0_16b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_tones_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.951 | 0 |
| core_3.0_16b_48000_tones_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_tones_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.507 | 0 |
| core_3.0_16b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_white_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.114 | 0 |
| core_3.0_16b_48000_white_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_16b_48000_white_3s | subwoofa | FAIL | FAIL | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.078 | 0 |
| core_3.0_16b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_correlated_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.052 | 0 |
| core_3.0_24b_48000_correlated_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_correlated_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 0.512 | 0 |
| core_3.0_24b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_dc_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 10.438 | 0 |
| core_3.0_24b_48000_dc_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_dc_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 8.506 | 0 |
| core_3.0_24b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_ident_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 2.275 | 0 |
| core_3.0_24b_48000_ident_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 2.324 | 0 |
| core_3.0_24b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.247 | 0 |
| core_3.0_24b_48000_impulse_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.223 | 0 |
| core_3.0_24b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_lsb_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.507 | 0 |
| core_3.0_24b_48000_lsb_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_lsb_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.303 | 0 |
| core_3.0_24b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_pink_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.070 | 0 |
| core_3.0_24b_48000_pink_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.040 | 0 |
| core_3.0_24b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_silence_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 9.090 | 0 |
| core_3.0_24b_48000_silence_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_silence_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 10.665 | 0 |
| core_3.0_24b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_square_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.038 | 0 |
| core_3.0_24b_48000_square_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.075 | 0 |
| core_3.0_24b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_sweep_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.175 | 0 |
| core_3.0_24b_48000_sweep_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_sweep_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 0.937 | 0 |
| core_3.0_24b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_tones_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.232 | 0 |
| core_3.0_24b_48000_tones_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_tones_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 0.860 | 0 |
| core_3.0_24b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_white_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | not present (decoder returned 3 ch) | 1.075 | 0 |
| core_3.0_24b_48000_white_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.0_24b_48000_white_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-2 m2 |  | fold | 1.052 | 0 |
| core_3.0_24b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_correlated_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.062 | 0 |
| core_3.1_16b_48000_correlated_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_correlated_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 0.363 | 0 |
| core_3.1_16b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_dc_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 11.336 | 0 |
| core_3.1_16b_48000_dc_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_dc_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 6.895 | 0 |
| core_3.1_16b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_ident_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 3.848 | 0 |
| core_3.1_16b_48000_ident_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 4.474 | 0 |
| core_3.1_16b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.052 | 0 |
| core_3.1_16b_48000_impulse_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 0.824 | 0 |
| core_3.1_16b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_lsb_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.428 | 0 |
| core_3.1_16b_48000_lsb_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_lsb_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.147 | 0 |
| core_3.1_16b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_pink_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.092 | 0 |
| core_3.1_16b_48000_pink_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.049 | 0 |
| core_3.1_16b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_silence_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 9.347 | 0 |
| core_3.1_16b_48000_silence_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_silence_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 10.630 | 0 |
| core_3.1_16b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_square_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.067 | 0 |
| core_3.1_16b_48000_square_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.106 | 0 |
| core_3.1_16b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_sweep_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.417 | 0 |
| core_3.1_16b_48000_sweep_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_sweep_3s | subwoofa | FAIL | FAIL | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.091 | 0 |
| core_3.1_16b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_tones_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.850 | 0 |
| core_3.1_16b_48000_tones_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_tones_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.381 | 0 |
| core_3.1_16b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_white_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.097 | 0 |
| core_3.1_16b_48000_white_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_16b_48000_white_3s | subwoofa | FAIL | FAIL | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.059 | 0 |
| core_3.1_16b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_correlated_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.041 | 0 |
| core_3.1_24b_48000_correlated_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_correlated_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 0.476 | 0 |
| core_3.1_24b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_dc_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 12.724 | 0 |
| core_3.1_24b_48000_dc_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_dc_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 8.398 | 0 |
| core_3.1_24b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_ident_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 2.269 | 0 |
| core_3.1_24b_48000_ident_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 2.345 | 0 |
| core_3.1_24b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.002 | 0 |
| core_3.1_24b_48000_impulse_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 0.960 | 0 |
| core_3.1_24b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_lsb_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.414 | 0 |
| core_3.1_24b_48000_lsb_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_lsb_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.181 | 0 |
| core_3.1_24b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_pink_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.057 | 0 |
| core_3.1_24b_48000_pink_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.030 | 0 |
| core_3.1_24b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_silence_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 9.201 | 0 |
| core_3.1_24b_48000_silence_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_silence_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 10.463 | 0 |
| core_3.1_24b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_square_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.037 | 0 |
| core_3.1_24b_48000_square_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.062 | 0 |
| core_3.1_24b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_sweep_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.141 | 0 |
| core_3.1_24b_48000_sweep_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_sweep_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 0.766 | 0 |
| core_3.1_24b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_tones_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.198 | 0 |
| core_3.1_24b_48000_tones_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_tones_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 0.864 | 0 |
| core_3.1_24b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_white_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.064 | 0 |
| core_3.1_24b_48000_white_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_3.1_24b_48000_white_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.039 | 0 |
| core_3.1_24b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_correlated_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.063 | 0 |
| core_4.0_16b_48000_correlated_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_correlated_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 0.358 | 0 |
| core_4.0_16b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_dc_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 11.333 | 0 |
| core_4.0_16b_48000_dc_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_dc_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 6.912 | 0 |
| core_4.0_16b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_ident_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 3.786 | 0 |
| core_4.0_16b_48000_ident_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 5.005 | 0 |
| core_4.0_16b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.052 | 0 |
| core_4.0_16b_48000_impulse_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 0.861 | 0 |
| core_4.0_16b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_lsb_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.425 | 0 |
| core_4.0_16b_48000_lsb_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_lsb_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.180 | 0 |
| core_4.0_16b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_pink_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.094 | 0 |
| core_4.0_16b_48000_pink_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.049 | 0 |
| core_4.0_16b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_silence_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 9.345 | 0 |
| core_4.0_16b_48000_silence_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_silence_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 10.640 | 0 |
| core_4.0_16b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_square_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.067 | 0 |
| core_4.0_16b_48000_square_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.149 | 0 |
| core_4.0_16b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_sweep_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.417 | 0 |
| core_4.0_16b_48000_sweep_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_sweep_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.057 | 0 |
| core_4.0_16b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_tones_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.861 | 0 |
| core_4.0_16b_48000_tones_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_tones_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.444 | 0 |
| core_4.0_16b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_white_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.097 | 0 |
| core_4.0_16b_48000_white_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_16b_48000_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.062 | 0 |
| core_4.0_16b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_correlated_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.040 | 0 |
| core_4.0_24b_48000_correlated_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_correlated_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 0.480 | 0 |
| core_4.0_24b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_dc_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 12.722 | 0 |
| core_4.0_24b_48000_dc_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_dc_3s | subwoofa | FAIL | FAIL | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 8.428 | 0 |
| core_4.0_24b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_ident_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 2.329 | 0 |
| core_4.0_24b_48000_ident_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 2.400 | 0 |
| core_4.0_24b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.002 | 0 |
| core_4.0_24b_48000_impulse_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.008 | 0 |
| core_4.0_24b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_lsb_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.415 | 0 |
| core_4.0_24b_48000_lsb_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_lsb_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.210 | 0 |
| core_4.0_24b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_pink_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.057 | 0 |
| core_4.0_24b_48000_pink_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.030 | 0 |
| core_4.0_24b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_silence_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 9.199 | 0 |
| core_4.0_24b_48000_silence_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_silence_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 10.474 | 0 |
| core_4.0_24b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_square_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.037 | 0 |
| core_4.0_24b_48000_square_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.089 | 0 |
| core_4.0_24b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_sweep_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.141 | 0 |
| core_4.0_24b_48000_sweep_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_sweep_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 0.656 | 0 |
| core_4.0_24b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_tones_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.203 | 0 |
| core_4.0_24b_48000_tones_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_tones_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 0.859 | 0 |
| core_4.0_24b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_white_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | not present (decoder returned 4 ch) | 1.064 | 0 |
| core_4.0_24b_48000_white_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.0_24b_48000_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-3 m3 |  | fold | 1.041 | 0 |
| core_4.0_24b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_correlated_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.051 | 0 |
| core_4.1_16b_48000_correlated_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_correlated_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 0.311 | 0 |
| core_4.1_16b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_dc_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 11.200 | 0 |
| core_4.1_16b_48000_dc_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_dc_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 6.832 | 0 |
| core_4.1_16b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_ident_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 3.956 | 0 |
| core_4.1_16b_48000_ident_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 4.831 | 0 |
| core_4.1_16b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 0.914 | 0 |
| core_4.1_16b_48000_impulse_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 0.727 | 0 |
| core_4.1_16b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_lsb_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.366 | 0 |
| core_4.1_16b_48000_lsb_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_lsb_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.106 | 0 |
| core_4.1_16b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_pink_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.082 | 0 |
| core_4.1_16b_48000_pink_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_pink_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.039 | 0 |
| core_4.1_16b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_silence_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 9.579 | 0 |
| core_4.1_16b_48000_silence_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_silence_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 10.521 | 0 |
| core_4.1_16b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_square_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.068 | 0 |
| core_4.1_16b_48000_square_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.133 | 0 |
| core_4.1_16b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_sweep_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.377 | 0 |
| core_4.1_16b_48000_sweep_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_sweep_3s | subwoofa | FAIL | FAIL | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.000 | 0 |
| core_4.1_16b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_tones_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.798 | 0 |
| core_4.1_16b_48000_tones_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_tones_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.357 | 0 |
| core_4.1_16b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_white_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.088 | 0 |
| core_4.1_16b_48000_white_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_16b_48000_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.050 | 0 |
| core_4.1_16b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_correlated_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.034 | 0 |
| core_4.1_24b_48000_correlated_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_correlated_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 0.452 | 0 |
| core_4.1_24b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_dc_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 12.863 | 0 |
| core_4.1_24b_48000_dc_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_dc_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 8.273 | 0 |
| core_4.1_24b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_ident_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 2.360 | 0 |
| core_4.1_24b_48000_ident_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 2.424 | 0 |
| core_4.1_24b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 0.878 | 0 |
| core_4.1_24b_48000_impulse_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 0.855 | 0 |
| core_4.1_24b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_lsb_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.357 | 0 |
| core_4.1_24b_48000_lsb_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_lsb_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.129 | 0 |
| core_4.1_24b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_pink_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.051 | 0 |
| core_4.1_24b_48000_pink_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_pink_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.024 | 0 |
| core_4.1_24b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_silence_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 9.394 | 0 |
| core_4.1_24b_48000_silence_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_silence_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 10.318 | 0 |
| core_4.1_24b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_square_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.038 | 0 |
| core_4.1_24b_48000_square_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.079 | 0 |
| core_4.1_24b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_sweep_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.125 | 0 |
| core_4.1_24b_48000_sweep_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_sweep_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 0.675 | 0 |
| core_4.1_24b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_tones_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.183 | 0 |
| core_4.1_24b_48000_tones_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_tones_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 0.866 | 0 |
| core_4.1_24b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_white_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.058 | 0 |
| core_4.1_24b_48000_white_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_4.1_24b_48000_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.033 | 0 |
| core_4.1_24b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_correlated_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.052 | 0 |
| core_5.0_16b_48000_correlated_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_correlated_3s | subwoofa | FAIL | FAIL | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 0.321 | 0 |
| core_5.0_16b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_dc_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 11.252 | 0 |
| core_5.0_16b_48000_dc_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_dc_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 6.901 | 0 |
| core_5.0_16b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_ident_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 3.916 | 0 |
| core_5.0_16b_48000_ident_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 5.258 | 0 |
| core_5.0_16b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 0.915 | 0 |
| core_5.0_16b_48000_impulse_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 0.725 | 0 |
| core_5.0_16b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_lsb_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.367 | 0 |
| core_5.0_16b_48000_lsb_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_lsb_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.108 | 0 |
| core_5.0_16b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_pink_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.083 | 0 |
| core_5.0_16b_48000_pink_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.038 | 0 |
| core_5.0_16b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_silence_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 9.624 | 0 |
| core_5.0_16b_48000_silence_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_silence_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 10.571 | 0 |
| core_5.0_16b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_square_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.068 | 0 |
| core_5.0_16b_48000_square_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.134 | 0 |
| core_5.0_16b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_sweep_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.377 | 0 |
| core_5.0_16b_48000_sweep_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_sweep_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 0.944 | 0 |
| core_5.0_16b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_tones_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.801 | 0 |
| core_5.0_16b_48000_tones_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_tones_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.328 | 0 |
| core_5.0_16b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_white_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.088 | 0 |
| core_5.0_16b_48000_white_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_16b_48000_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.055 | 0 |
| core_5.0_16b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_correlated_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.034 | 0 |
| core_5.0_24b_48000_correlated_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_correlated_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 0.479 | 0 |
| core_5.0_24b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_dc_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 12.922 | 0 |
| core_5.0_24b_48000_dc_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_dc_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 8.343 | 0 |
| core_5.0_24b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_ident_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 2.412 | 0 |
| core_5.0_24b_48000_ident_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 2.617 | 0 |
| core_5.0_24b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 0.878 | 0 |
| core_5.0_24b_48000_impulse_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 0.853 | 0 |
| core_5.0_24b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_lsb_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.358 | 0 |
| core_5.0_24b_48000_lsb_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_lsb_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.129 | 0 |
| core_5.0_24b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_pink_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.050 | 0 |
| core_5.0_24b_48000_pink_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.024 | 0 |
| core_5.0_24b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_silence_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 9.438 | 0 |
| core_5.0_24b_48000_silence_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_silence_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 10.366 | 0 |
| core_5.0_24b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_square_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.038 | 0 |
| core_5.0_24b_48000_square_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.080 | 0 |
| core_5.0_24b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_sweep_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.125 | 0 |
| core_5.0_24b_48000_sweep_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_sweep_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 0.583 | 0 |
| core_5.0_24b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_tones_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.196 | 0 |
| core_5.0_24b_48000_tones_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_tones_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 0.824 | 0 |
| core_5.0_24b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_white_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | not present (decoder returned 5 ch) | 1.058 | 0 |
| core_5.0_24b_48000_white_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_5.0_24b_48000_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-4 m4 |  | fold | 1.037 | 0 |
| core_5.0_24b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_16b_48000_correlated_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.044 | 0 |
| core_5.1_16b_48000_correlated_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.209 | 0 |
| core_5.1_16b_48000_correlated_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.292 | 0 |
| core_5.1_16b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_16b_48000_dc_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 12.535 | 0 |
| core_5.1_16b_48000_dc_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 6.948 | 0 |
| core_5.1_16b_48000_dc_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 6.916 | 0 |
| core_5.1_16b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_16b_48000_ident_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 3.758 | 0 |
| core_5.1_16b_48000_ident_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 2.767 | 0 |
| core_5.1_16b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 4.755 | 0 |
| core_5.1_16b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_16b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 0.807 | 0 |
| core_5.1_16b_48000_impulse_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.603 | 0 |
| core_5.1_16b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.626 | 0 |
| core_5.1_16b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_16b_48000_lsb_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.325 | 0 |
| core_5.1_16b_48000_lsb_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.441 | 0 |
| core_5.1_16b_48000_lsb_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.056 | 0 |
| core_5.1_16b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_16b_48000_pink_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.075 | 0 |
| core_5.1_16b_48000_pink_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.128 | 0 |
| core_5.1_16b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.033 | 0 |
| core_5.1_16b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_16b_48000_silence_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 9.804 | 0 |
| core_5.1_16b_48000_silence_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 6.507 | 0 |
| core_5.1_16b_48000_silence_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 10.453 | 0 |
| core_5.1_16b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_16b_48000_square_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.077 | 0 |
| core_5.1_16b_48000_square_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.133 | 0 |
| core_5.1_16b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.131 | 0 |
| core_5.1_16b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_16b_48000_sweep_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.350 | 0 |
| core_5.1_16b_48000_sweep_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.305 | 0 |
| core_5.1_16b_48000_sweep_3s | subwoofa | FAIL | FAIL | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.892 | 0 |
| core_5.1_16b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_16b_48000_tones_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.758 | 0 |
| core_5.1_16b_48000_tones_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.570 | 0 |
| core_5.1_16b_48000_tones_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.273 | 0 |
| core_5.1_16b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_16b_48000_white_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.082 | 0 |
| core_5.1_16b_48000_white_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.101 | 0 |
| core_5.1_16b_48000_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.046 | 0 |
| core_5.1_16b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_24b_48000_correlated_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.029 | 0 |
| core_5.1_24b_48000_correlated_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.189 | 0 |
| core_5.1_24b_48000_correlated_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.462 | 0 |
| core_5.1_24b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_24b_48000_dc_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 14.679 | 0 |
| core_5.1_24b_48000_dc_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 7.104 | 0 |
| core_5.1_24b_48000_dc_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 8.358 | 0 |
| core_5.1_24b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_24b_48000_ident_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 2.309 | 0 |
| core_5.1_24b_48000_ident_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.640 | 0 |
| core_5.1_24b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 2.531 | 0 |
| core_5.1_24b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_24b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 0.773 | 0 |
| core_5.1_24b_48000_impulse_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.584 | 0 |
| core_5.1_24b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.732 | 0 |
| core_5.1_24b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_24b_48000_lsb_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.316 | 0 |
| core_5.1_24b_48000_lsb_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.994 | 0 |
| core_5.1_24b_48000_lsb_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.074 | 0 |
| core_5.1_24b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_24b_48000_pink_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.046 | 0 |
| core_5.1_24b_48000_pink_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.032 | 0 |
| core_5.1_24b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.020 | 0 |
| core_5.1_24b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_24b_48000_silence_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 9.580 | 0 |
| core_5.1_24b_48000_silence_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 6.358 | 0 |
| core_5.1_24b_48000_silence_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 10.214 | 0 |
| core_5.1_24b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_24b_48000_square_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.045 | 0 |
| core_5.1_24b_48000_square_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.004 | 0 |
| core_5.1_24b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.079 | 0 |
| core_5.1_24b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_24b_48000_sweep_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.116 | 0 |
| core_5.1_24b_48000_sweep_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.783 | 0 |
| core_5.1_24b_48000_sweep_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.586 | 0 |
| core_5.1_24b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_24b_48000_tones_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.181 | 0 |
| core_5.1_24b_48000_tones_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.671 | 0 |
| core_5.1_24b_48000_tones_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.833 | 0 |
| core_5.1_24b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_5.1_24b_48000_white_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.054 | 0 |
| core_5.1_24b_48000_white_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.026 | 0 |
| core_5.1_24b_48000_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.031 | 0 |
| core_5.1_24b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_correlated_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.867 | 0 |
| core_6.1_16b_48000_correlated_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_correlated_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 0.238 | 0 |
| core_6.1_16b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_dc_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 11.956 | 0 |
| core_6.1_16b_48000_dc_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_dc_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+BC+SL+SR) | 9.175 | 0 |
| core_6.1_16b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_ident_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 3.800 | 0 |
| core_6.1_16b_48000_ident_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 3.267 | 0 |
| core_6.1_16b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_impulse_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.757 | 0 |
| core_6.1_16b_48000_impulse_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 0.668 | 0 |
| core_6.1_16b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_lsb_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 1.132 | 0 |
| core_6.1_16b_48000_lsb_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_lsb_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 1.026 | 0 |
| core_6.1_16b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_pink_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.874 | 0 |
| core_6.1_16b_48000_pink_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 1.039 | 0 |
| core_6.1_16b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_silence_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 9.690 | 0 |
| core_6.1_16b_48000_silence_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_silence_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | fold | fold | 8.821 | 0 |
| core_6.1_16b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_square_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.864 | 0 |
| core_6.1_16b_48000_square_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_square_3s | subwoofa | FAIL | FAIL, not every decoder, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 1.071 | 0 |
| core_6.1_16b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_sweep_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 1.119 | 0 |
| core_6.1_16b_48000_sweep_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_sweep_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 0.844 | 0 |
| core_6.1_16b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_tones_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 1.480 | 0 |
| core_6.1_16b_48000_tones_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_tones_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 1.143 | 0 |
| core_6.1_16b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_white_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.886 | 0 |
| core_6.1_16b_48000_white_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_16b_48000_white_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 1.036 | 0 |
| core_6.1_16b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_correlated_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.863 | 0 |
| core_6.1_24b_48000_correlated_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_correlated_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 0.338 | 0 |
| core_6.1_24b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_dc_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 13.661 | 0 |
| core_6.1_24b_48000_dc_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_dc_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+BC+SL+SR) | 8.994 | 0 |
| core_6.1_24b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_ident_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 2.330 | 0 |
| core_6.1_24b_48000_ident_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 1.969 | 0 |
| core_6.1_24b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_impulse_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.757 | 0 |
| core_6.1_24b_48000_impulse_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 0.652 | 0 |
| core_6.1_24b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_lsb_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 1.021 | 0 |
| core_6.1_24b_48000_lsb_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_lsb_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 1.022 | 0 |
| core_6.1_24b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_pink_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.867 | 0 |
| core_6.1_24b_48000_pink_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 1.024 | 0 |
| core_6.1_24b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_silence_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 9.436 | 0 |
| core_6.1_24b_48000_silence_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_silence_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | fold | fold | 8.589 | 0 |
| core_6.1_24b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_square_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.860 | 0 |
| core_6.1_24b_48000_square_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_square_3s | subwoofa | FAIL | FAIL, not every decoder, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 1.042 | 0 |
| core_6.1_24b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_sweep_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.917 | 0 |
| core_6.1_24b_48000_sweep_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_sweep_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 0.486 | 0 |
| core_6.1_24b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_tones_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.966 | 0 |
| core_6.1_24b_48000_tones_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_tones_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 0.729 | 0 |
| core_6.1_24b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_white_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.876 | 0 |
| core_6.1_24b_48000_white_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_6.1_24b_48000_white_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | raw source channels, NOT a downmix (drops BC) | raw source channels, NOT a downmix (drops FC+LFE+BC+SL+SR) | 1.024 | 0 |
| core_6.1_24b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_correlated_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 0.730 | 0 |
| core_7.0_16b_48000_correlated_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_correlated_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 0.238 | 0 |
| core_7.0_16b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_dc_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 11.614 | 0 |
| core_7.0_16b_48000_dc_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_dc_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BR+SL+SR) | 9.133 | 0 |
| core_7.0_16b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_ident_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 3.544 | 0 |
| core_7.0_16b_48000_ident_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_ident_3s | subwoofa | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 3.236 | 0 |
| core_7.0_16b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_impulse_3s | ffmpeg | DOWNMIXED to 5ch | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 0.720 | 0 |
| core_7.0_16b_48000_impulse_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_impulse_3s | subwoofa | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd non_conformant, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 0.667 | 0 |
| core_7.0_16b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_lsb_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 0.977 | 0 |
| core_7.0_16b_48000_lsb_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_lsb_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 1.025 | 0 |
| core_7.0_16b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_pink_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 0.735 | 0 |
| core_7.0_16b_48000_pink_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_pink_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 1.039 | 0 |
| core_7.0_16b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_silence_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 9.358 | 0 |
| core_7.0_16b_48000_silence_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_silence_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | fold | 8.780 | 0 |
| core_7.0_16b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_square_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 0.719 | 0 |
| core_7.0_16b_48000_square_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_square_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, truehdd unparseable, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 1.071 | 0 |
| core_7.0_16b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_sweep_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 0.959 | 0 |
| core_7.0_16b_48000_sweep_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_sweep_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 0.845 | 0 |
| core_7.0_16b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_tones_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 1.279 | 0 |
| core_7.0_16b_48000_tones_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_tones_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 1.134 | 0 |
| core_7.0_16b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_white_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 0.744 | 0 |
| core_7.0_16b_48000_white_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_16b_48000_white_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 1.036 | 0 |
| core_7.0_16b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_correlated_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 0.724 | 0 |
| core_7.0_24b_48000_correlated_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_correlated_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 0.337 | 0 |
| core_7.0_24b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_dc_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 13.319 | 0 |
| core_7.0_24b_48000_dc_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_dc_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BR+SL+SR) | 8.955 | 0 |
| core_7.0_24b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_ident_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 2.128 | 0 |
| core_7.0_24b_48000_ident_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_ident_3s | subwoofa | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 1.953 | 0 |
| core_7.0_24b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_impulse_3s | ffmpeg | DOWNMIXED to 5ch | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 0.715 | 0 |
| core_7.0_24b_48000_impulse_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_impulse_3s | subwoofa | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd non_conformant, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 0.651 | 0 |
| core_7.0_24b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_lsb_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 0.897 | 0 |
| core_7.0_24b_48000_lsb_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_lsb_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 1.023 | 0 |
| core_7.0_24b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_pink_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 0.727 | 0 |
| core_7.0_24b_48000_pink_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_pink_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 1.024 | 0 |
| core_7.0_24b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_silence_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 9.113 | 0 |
| core_7.0_24b_48000_silence_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_silence_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | fold | 8.550 | 0 |
| core_7.0_24b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_square_3s | ffmpeg | DOWNMIXED to 5ch | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 0.716 | 0 |
| core_7.0_24b_48000_square_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_square_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, truehdd unparseable, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 1.042 | 0 |
| core_7.0_24b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_sweep_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 0.774 | 0 |
| core_7.0_24b_48000_sweep_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_sweep_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 0.485 | 0 |
| core_7.0_24b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_tones_3s | ffmpeg | DOWNMIXED to 5ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 0.847 | 0 |
| core_7.0_24b_48000_tones_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_tones_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 0.705 | 0 |
| core_7.0_24b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_white_3s | ffmpeg | DOWNMIXED to 5ch | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-4 m4 | not present (decoder returned 5 ch) | not present (decoder returned 5 ch) | 0.734 | 0 |
| core_7.0_24b_48000_white_3s | harlettizer | ENCODE FAIL |  |  |  |  |  |  |
| core_7.0_24b_48000_white_3s | subwoofa | DOWNMIXED to Nonech | FAIL, not every decoder, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-6 m6 | decode failed | raw source channels, NOT a downmix (drops FC+BL+BR+SL+SR) | 1.024 | 0 |
| core_7.0_24b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_16b_48000_correlated_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.759 | 0 |
| core_7.1_16b_48000_correlated_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.157 | 0 |
| core_7.1_16b_48000_correlated_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.752 | 0 |
| core_7.1_16b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_16b_48000_dc_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 12.201 | 0 |
| core_7.1_16b_48000_dc_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 6.915 | 0 |
| core_7.1_16b_48000_dc_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 17.115 | 0 |
| core_7.1_16b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_16b_48000_ident_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 3.393 | 0 |
| core_7.1_16b_48000_ident_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 2.606 | 0 |
| core_7.1_16b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 7.413 | 0 |
| core_7.1_16b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_16b_48000_impulse_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.671 | 0 |
| core_7.1_16b_48000_impulse_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.494 | 0 |
| core_7.1_16b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.251 | 0 |
| core_7.1_16b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_16b_48000_lsb_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.993 | 0 |
| core_7.1_16b_48000_lsb_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.401 | 0 |
| core_7.1_16b_48000_lsb_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 2.647 | 0 |
| core_7.1_16b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_16b_48000_pink_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.764 | 0 |
| core_7.1_16b_48000_pink_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.119 | 0 |
| core_7.1_16b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.365 | 0 |
| core_7.1_16b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_16b_48000_silence_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 9.580 | 0 |
| core_7.1_16b_48000_silence_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | fold | 6.377 | 0 |
| core_7.1_16b_48000_silence_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 16.499 | 0 |
| core_7.1_16b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_16b_48000_square_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.750 | 0 |
| core_7.1_16b_48000_square_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.125 | 0 |
| core_7.1_16b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.438 | 0 |
| core_7.1_16b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_16b_48000_sweep_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.982 | 0 |
| core_7.1_16b_48000_sweep_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.150 | 0 |
| core_7.1_16b_48000_sweep_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 2.074 | 0 |
| core_7.1_16b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_16b_48000_tones_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 1.300 | 0 |
| core_7.1_16b_48000_tones_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.522 | 0 |
| core_7.1_16b_48000_tones_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 3.070 | 0 |
| core_7.1_16b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_16b_48000_white_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.776 | 0 |
| core_7.1_16b_48000_white_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.095 | 0 |
| core_7.1_16b_48000_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.318 | 0 |
| core_7.1_16b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_24b_48000_correlated_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.755 | 0 |
| core_7.1_24b_48000_correlated_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.142 | 0 |
| core_7.1_24b_48000_correlated_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.642 | 0 |
| core_7.1_24b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_24b_48000_dc_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 14.198 | 0 |
| core_7.1_24b_48000_dc_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 6.988 | 0 |
| core_7.1_24b_48000_dc_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 16.738 | 0 |
| core_7.1_24b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_24b_48000_ident_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 2.079 | 0 |
| core_7.1_24b_48000_ident_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.637 | 0 |
| core_7.1_24b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 3.419 | 0 |
| core_7.1_24b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_24b_48000_impulse_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.669 | 0 |
| core_7.1_24b_48000_impulse_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.482 | 0 |
| core_7.1_24b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.176 | 0 |
| core_7.1_24b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_24b_48000_lsb_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.896 | 0 |
| core_7.1_24b_48000_lsb_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.949 | 0 |
| core_7.1_24b_48000_lsb_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.207 | 0 |
| core_7.1_24b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_24b_48000_pink_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.760 | 0 |
| core_7.1_24b_48000_pink_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.025 | 0 |
| core_7.1_24b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.035 | 0 |
| core_7.1_24b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_24b_48000_silence_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 9.296 | 0 |
| core_7.1_24b_48000_silence_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | fold | 6.188 | 0 |
| core_7.1_24b_48000_silence_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 16.010 | 0 |
| core_7.1_24b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_24b_48000_square_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, not every decoder, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.749 | 0 |
| core_7.1_24b_48000_square_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.019 | 0 |
| core_7.1_24b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.087 | 0 |
| core_7.1_24b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_24b_48000_sweep_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.802 | 0 |
| core_7.1_24b_48000_sweep_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.696 | 0 |
| core_7.1_24b_48000_sweep_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.673 | 0 |
| core_7.1_24b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_24b_48000_tones_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.861 | 0 |
| core_7.1_24b_48000_tones_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.682 | 0 |
| core_7.1_24b_48000_tones_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.904 | 0 |
| core_7.1_24b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_7.1_24b_48000_white_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.767 | 0 |
| core_7.1_24b_48000_white_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.022 | 0 |
| core_7.1_24b_48000_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.046 | 0 |
| core_7.1_24b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_correlated_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.133 | 0 |
| core_mono_16b_48000_correlated_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.140 | 0 |
| core_mono_16b_48000_correlated_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_dc_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 6.476 | 0 |
| core_mono_16b_48000_dc_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 4.431 | 0 |
| core_mono_16b_48000_dc_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_ident_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 3.996 | 0 |
| core_mono_16b_48000_ident_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 3.140 | 0 |
| core_mono_16b_48000_ident_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-0 m0 |  |  | 1.848 | 0 |
| core_mono_16b_48000_impulse_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.431 | 0 |
| core_mono_16b_48000_impulse_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_lsb_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.751 | 0 |
| core_mono_16b_48000_lsb_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.778 | 0 |
| core_mono_16b_48000_lsb_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_pink_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.174 | 0 |
| core_mono_16b_48000_pink_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.207 | 0 |
| core_mono_16b_48000_pink_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_silence_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 5.699 | 0 |
| core_mono_16b_48000_silence_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 4.312 | 0 |
| core_mono_16b_48000_silence_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_square_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.091 | 0 |
| core_mono_16b_48000_square_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.135 | 0 |
| core_mono_16b_48000_square_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_sweep_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.670 | 0 |
| core_mono_16b_48000_sweep_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.615 | 0 |
| core_mono_16b_48000_sweep_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_tones_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 2.152 | 0 |
| core_mono_16b_48000_tones_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.895 | 0 |
| core_mono_16b_48000_tones_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_white_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.164 | 0 |
| core_mono_16b_48000_white_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.176 | 0 |
| core_mono_16b_48000_white_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_16b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_correlated_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.088 | 0 |
| core_mono_24b_48000_correlated_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.058 | 0 |
| core_mono_24b_48000_correlated_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_dc_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 6.604 | 0 |
| core_mono_24b_48000_dc_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 4.472 | 0 |
| core_mono_24b_48000_dc_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_ident_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 2.805 | 0 |
| core_mono_24b_48000_ident_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 2.053 | 0 |
| core_mono_24b_48000_ident_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-0 m0 |  |  | 1.785 | 0 |
| core_mono_24b_48000_impulse_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.393 | 0 |
| core_mono_24b_48000_impulse_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_lsb_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.747 | 0 |
| core_mono_24b_48000_lsb_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.370 | 0 |
| core_mono_24b_48000_lsb_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_pink_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.109 | 0 |
| core_mono_24b_48000_pink_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.084 | 0 |
| core_mono_24b_48000_pink_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_silence_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 5.675 | 0 |
| core_mono_24b_48000_silence_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 4.294 | 0 |
| core_mono_24b_48000_silence_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_square_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-0 m0 |  |  | 1.051 | 0 |
| core_mono_24b_48000_square_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 0.896 | 0 |
| core_mono_24b_48000_square_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_sweep_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.256 | 0 |
| core_mono_24b_48000_sweep_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.107 | 0 |
| core_mono_24b_48000_sweep_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_tones_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.311 | 0 |
| core_mono_24b_48000_tones_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 0.824 | 0 |
| core_mono_24b_48000_tones_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_white_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-0 m0 |  |  | 1.110 | 0 |
| core_mono_24b_48000_white_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.072 | 0 |
| core_mono_24b_48000_white_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| core_mono_24b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_16b_48000_correlated_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.151 | 0 |
| core_stereo_16b_48000_correlated_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.141 | 0 |
| core_stereo_16b_48000_correlated_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.055 | 0 |
| core_stereo_16b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_16b_48000_dc_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 7.164 | 0 |
| core_stereo_16b_48000_dc_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 4.449 | 0 |
| core_stereo_16b_48000_dc_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 4.384 | 0 |
| core_stereo_16b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_16b_48000_ident_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 3.678 | 0 |
| core_stereo_16b_48000_ident_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 2.799 | 0 |
| core_stereo_16b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1 |  |  | 2.610 | 0 |
| core_stereo_16b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_16b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1 |  |  | 1.166 | 0 |
| core_stereo_16b_48000_impulse_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 0.899 | 0 |
| core_stereo_16b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1 |  |  | 0.869 | 0 |
| core_stereo_16b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_16b_48000_lsb_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.496 | 0 |
| core_stereo_16b_48000_lsb_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.532 | 0 |
| core_stereo_16b_48000_lsb_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.101 | 0 |
| core_stereo_16b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_16b_48000_pink_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.147 | 0 |
| core_stereo_16b_48000_pink_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.151 | 0 |
| core_stereo_16b_48000_pink_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1 |  |  | 1.054 | 0 |
| core_stereo_16b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_16b_48000_silence_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 5.987 | 0 |
| core_stereo_16b_48000_silence_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 4.265 | 0 |
| core_stereo_16b_48000_silence_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 4.265 | 0 |
| core_stereo_16b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_16b_48000_square_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 0.981 | 0 |
| core_stereo_16b_48000_square_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.247 | 0 |
| core_stereo_16b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1 |  |  | 1.179 | 0 |
| core_stereo_16b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_16b_48000_sweep_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.539 | 0 |
| core_stereo_16b_48000_sweep_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.528 | 0 |
| core_stereo_16b_48000_sweep_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.183 | 0 |
| core_stereo_16b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_16b_48000_tones_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.895 | 0 |
| core_stereo_16b_48000_tones_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.540 | 0 |
| core_stereo_16b_48000_tones_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.125 | 0 |
| core_stereo_16b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_16b_48000_white_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.136 | 0 |
| core_stereo_16b_48000_white_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.118 | 0 |
| core_stereo_16b_48000_white_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.048 | 0 |
| core_stereo_16b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_24b_48000_correlated_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.099 | 0 |
| core_stereo_24b_48000_correlated_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.059 | 0 |
| core_stereo_24b_48000_correlated_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.037 | 0 |
| core_stereo_24b_48000_correlated_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_24b_48000_dc_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 7.309 | 0 |
| core_stereo_24b_48000_dc_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 4.432 | 0 |
| core_stereo_24b_48000_dc_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 4.374 | 0 |
| core_stereo_24b_48000_dc_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_24b_48000_ident_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 2.341 | 0 |
| core_stereo_24b_48000_ident_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.615 | 0 |
| core_stereo_24b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1 |  |  | 1.724 | 0 |
| core_stereo_24b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_24b_48000_impulse_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1 |  |  | 1.113 | 0 |
| core_stereo_24b_48000_impulse_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 0.863 | 0 |
| core_stereo_24b_48000_impulse_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1 |  |  | 0.839 | 0 |
| core_stereo_24b_48000_impulse_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_24b_48000_lsb_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.486 | 0 |
| core_stereo_24b_48000_lsb_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.108 | 0 |
| core_stereo_24b_48000_lsb_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.096 | 0 |
| core_stereo_24b_48000_lsb_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_24b_48000_pink_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.092 | 0 |
| core_stereo_24b_48000_pink_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.047 | 0 |
| core_stereo_24b_48000_pink_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.033 | 0 |
| core_stereo_24b_48000_pink_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_24b_48000_silence_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 5.938 | 0 |
| core_stereo_24b_48000_silence_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 4.231 | 0 |
| core_stereo_24b_48000_silence_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 4.231 | 0 |
| core_stereo_24b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_24b_48000_square_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1 |  |  | 1.165 | 0 |
| core_stereo_24b_48000_square_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.023 | 0 |
| core_stereo_24b_48000_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1 |  |  | 1.166 | 0 |
| core_stereo_24b_48000_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_24b_48000_sweep_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1 |  |  | 1.217 | 0 |
| core_stereo_24b_48000_sweep_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.037 | 0 |
| core_stereo_24b_48000_sweep_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 0.995 | 0 |
| core_stereo_24b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_24b_48000_tones_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.475 | 0 |
| core_stereo_24b_48000_tones_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 0.797 | 0 |
| core_stereo_24b_48000_tones_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 0.831 | 0 |
| core_stereo_24b_48000_tones_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| core_stereo_24b_48000_white_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1 |  |  | 1.053 | 0 |
| core_stereo_24b_48000_white_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.023 | 0 |
| core_stereo_24b_48000_white_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.016 | 0 |
| core_stereo_24b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_5.1_24b_48000_white_17f | ffmpeg | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning |  |  | decode failed | 0.003 | 0 |
| lengths_5.1_24b_48000_white_17f | harlettizer | FAIL | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.094 | 0 |
| lengths_5.1_24b_48000_white_17f | subwoofa | FAIL | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.094 | 0 |
| lengths_5.1_24b_48000_white_17f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_5.1_24b_48000_white_1f | ffmpeg | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning |  |  | decode failed |  | 0 |
| lengths_5.1_24b_48000_white_1f | harlettizer | FAIL | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) |  | 0 |
| lengths_5.1_24b_48000_white_1f | subwoofa | FAIL | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold |  | 0 |
| lengths_5.1_24b_48000_white_1f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_5.1_24b_48000_white_3200f | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 0.924 | 0 |
| lengths_5.1_24b_48000_white_3200f | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.902 | 0 |
| lengths_5.1_24b_48000_white_3200f | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.904 | 0 |
| lengths_5.1_24b_48000_white_3200f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_5.1_24b_48000_white_39f | ffmpeg | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning |  |  | decode failed | 0.003 | 0 |
| lengths_5.1_24b_48000_white_39f | harlettizer | FAIL | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.093 | 0 |
| lengths_5.1_24b_48000_white_39f | subwoofa | FAIL | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.094 | 0 |
| lengths_5.1_24b_48000_white_39f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_5.1_24b_48000_white_40f | ffmpeg | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning |  |  | decode failed | 0.002 | 0 |
| lengths_5.1_24b_48000_white_40f | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.091 | 0 |
| lengths_5.1_24b_48000_white_40f | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.093 | 0 |
| lengths_5.1_24b_48000_white_40f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_5.1_24b_48000_white_41f | ffmpeg | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning |  |  | decode failed | 0.004 | 0 |
| lengths_5.1_24b_48000_white_41f | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.162 | 0 |
| lengths_5.1_24b_48000_white_41f | subwoofa | FAIL | FAIL, not every decoder, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.167 | 0 |
| lengths_5.1_24b_48000_white_41f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_5.1_24b_48000_white_640f | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.611 | 0 |
| lengths_5.1_24b_48000_white_640f | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.604 | 0 |
| lengths_5.1_24b_48000_white_640f | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.605 | 0 |
| lengths_5.1_24b_48000_white_640f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_5.1_24b_48000_white_653f | ffmpeg | FAIL | FAIL, not every decoder, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 0.651 | 0 |
| lengths_5.1_24b_48000_white_653f | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.634 | 0 |
| lengths_5.1_24b_48000_white_653f | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.634 | 0 |
| lengths_5.1_24b_48000_white_653f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_5.1_24b_48000_white_96013f | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.052 | 0 |
| lengths_5.1_24b_48000_white_96013f | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.025 | 0 |
| lengths_5.1_24b_48000_white_96013f | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.029 | 0 |
| lengths_5.1_24b_48000_white_96013f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_7.1_24b_48000_white_17f | ffmpeg | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning |  | decode failed | decode failed | 0.003 | 0 |
| lengths_7.1_24b_48000_white_17f | harlettizer | FAIL | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.120 | 0 |
| lengths_7.1_24b_48000_white_17f | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.129 | 0 |
| lengths_7.1_24b_48000_white_17f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_7.1_24b_48000_white_1f | ffmpeg | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning |  | decode failed | decode failed |  | 0 |
| lengths_7.1_24b_48000_white_1f | harlettizer | FAIL | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) |  | 0 |
| lengths_7.1_24b_48000_white_1f | subwoofa | FAIL | FAIL, not every decoder, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold |  | 0 |
| lengths_7.1_24b_48000_white_1f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_7.1_24b_48000_white_3200f | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.693 | 0 |
| lengths_7.1_24b_48000_white_3200f | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.927 | 0 |
| lengths_7.1_24b_48000_white_3200f | subwoofa | FAIL | FAIL, not every decoder, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.947 | 0 |
| lengths_7.1_24b_48000_white_3200f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_7.1_24b_48000_white_39f | ffmpeg | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning |  | decode failed | decode failed | 0.003 | 0 |
| lengths_7.1_24b_48000_white_39f | harlettizer | FAIL | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.119 | 0 |
| lengths_7.1_24b_48000_white_39f | subwoofa | FAIL | FAIL, not every decoder, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.126 | 0 |
| lengths_7.1_24b_48000_white_39f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_7.1_24b_48000_white_40f | ffmpeg | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning |  | decode failed | decode failed | 0.002 | 0 |
| lengths_7.1_24b_48000_white_40f | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.116 | 0 |
| lengths_7.1_24b_48000_white_40f | subwoofa | FAIL | FAIL, not every decoder, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.125 | 0 |
| lengths_7.1_24b_48000_white_40f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_7.1_24b_48000_white_41f | ffmpeg | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning |  | decode failed | decode failed | 0.004 | 0 |
| lengths_7.1_24b_48000_white_41f | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.207 | 0 |
| lengths_7.1_24b_48000_white_41f | subwoofa | FAIL | FAIL, not every decoder, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.222 | 0 |
| lengths_7.1_24b_48000_white_41f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_7.1_24b_48000_white_640f | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | fold | 0.499 | 0 |
| lengths_7.1_24b_48000_white_640f | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.674 | 0 |
| lengths_7.1_24b_48000_white_640f | subwoofa | FAIL | FAIL, not every decoder, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.687 | 0 |
| lengths_7.1_24b_48000_white_640f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_7.1_24b_48000_white_653f | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.529 | 0 |
| lengths_7.1_24b_48000_white_653f | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.702 | 0 |
| lengths_7.1_24b_48000_white_653f | subwoofa | FAIL | FAIL, not every decoder, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.718 | 0 |
| lengths_7.1_24b_48000_white_653f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| lengths_7.1_24b_48000_white_96013f | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.766 | 0 |
| lengths_7.1_24b_48000_white_96013f | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.021 | 0 |
| lengths_7.1_24b_48000_white_96013f | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.045 | 0 |
| lengths_7.1_24b_48000_white_96013f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| long_7.1_24b_48000_ident_300s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 2.694 | 0 |
| long_7.1_24b_48000_ident_300s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.877 | 0 |
| long_7.1_24b_48000_ident_300s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 4.302 | 0 |
| long_7.1_24b_48000_ident_300s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| long_7.1_24b_48000_pink_300s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.760 | 0 |
| long_7.1_24b_48000_pink_300s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.022 | 0 |
| long_7.1_24b_48000_pink_300s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.035 | 0 |
| long_7.1_24b_48000_pink_300s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_176400_ident_3s | ffmpeg | PASS | PASS-W, not every decoder, truehdd conformant_off_disc | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.349 | 0 |
| rates_5.1_24b_176400_ident_3s | harlettizer | PASS | PASS-W, truehdd conformant_off_disc | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.978 | 0 |
| rates_5.1_24b_176400_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.994 | 0 |
| rates_5.1_24b_176400_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_176400_sweep_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.111 | 0 |
| rates_5.1_24b_176400_sweep_3s | harlettizer | PASS | PASS-W, truehdd conformant_off_disc | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.740 | 0 |
| rates_5.1_24b_176400_sweep_3s | subwoofa | PASS | FAIL, truehdd conformant_off_disc | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.648 | 0 |
| rates_5.1_24b_176400_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_176400_white_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.021 | 0 |
| rates_5.1_24b_176400_white_3s | harlettizer | PASS | FAIL, truehdd conformant_off_disc | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.007 | 0 |
| rates_5.1_24b_176400_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.017 | 0 |
| rates_5.1_24b_176400_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_192000_ident_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.360 | 0 |
| rates_5.1_24b_192000_ident_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.004 | 0 |
| rates_5.1_24b_192000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 2.047 | 0 |
| rates_5.1_24b_192000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_192000_sweep_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.094 | 0 |
| rates_5.1_24b_192000_sweep_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.733 | 0 |
| rates_5.1_24b_192000_sweep_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.631 | 0 |
| rates_5.1_24b_192000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_192000_white_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.021 | 0 |
| rates_5.1_24b_192000_white_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.007 | 0 |
| rates_5.1_24b_192000_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.017 | 0 |
| rates_5.1_24b_192000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_44100_ident_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 2.222 | 0 |
| rates_5.1_24b_44100_ident_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.576 | 0 |
| rates_5.1_24b_44100_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 2.365 | 0 |
| rates_5.1_24b_44100_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_44100_sweep_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.131 | 0 |
| rates_5.1_24b_44100_sweep_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.819 | 0 |
| rates_5.1_24b_44100_sweep_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.603 | 0 |
| rates_5.1_24b_44100_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_44100_white_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.054 | 0 |
| rates_5.1_24b_44100_white_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.026 | 0 |
| rates_5.1_24b_44100_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.030 | 0 |
| rates_5.1_24b_44100_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_48000_ident_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 2.309 | 0 |
| rates_5.1_24b_48000_ident_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.640 | 0 |
| rates_5.1_24b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 2.531 | 0 |
| rates_5.1_24b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_48000_sweep_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.116 | 0 |
| rates_5.1_24b_48000_sweep_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.783 | 0 |
| rates_5.1_24b_48000_sweep_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.586 | 0 |
| rates_5.1_24b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_48000_white_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.054 | 0 |
| rates_5.1_24b_48000_white_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.026 | 0 |
| rates_5.1_24b_48000_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.030 | 0 |
| rates_5.1_24b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_88200_ident_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.787 | 0 |
| rates_5.1_24b_88200_ident_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.310 | 0 |
| rates_5.1_24b_88200_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 2.342 | 0 |
| rates_5.1_24b_88200_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_88200_sweep_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.098 | 0 |
| rates_5.1_24b_88200_sweep_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.755 | 0 |
| rates_5.1_24b_88200_sweep_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.619 | 0 |
| rates_5.1_24b_88200_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_88200_white_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.031 | 0 |
| rates_5.1_24b_88200_white_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.014 | 0 |
| rates_5.1_24b_88200_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.021 | 0 |
| rates_5.1_24b_88200_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_96000_ident_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.712 | 0 |
| rates_5.1_24b_96000_ident_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.281 | 0 |
| rates_5.1_24b_96000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 2.207 | 0 |
| rates_5.1_24b_96000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_96000_sweep_3s | ffmpeg | PASS | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.107 | 0 |
| rates_5.1_24b_96000_sweep_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.747 | 0 |
| rates_5.1_24b_96000_sweep_3s | subwoofa | PASS | FAIL | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.613 | 0 |
| rates_5.1_24b_96000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_5.1_24b_96000_white_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.031 | 0 |
| rates_5.1_24b_96000_white_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.013 | 0 |
| rates_5.1_24b_96000_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.021 | 0 |
| rates_5.1_24b_96000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_176400_ident_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder, truehdd conformant_off_disc | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 1.245 | 0 |
| rates_7.1_24b_176400_ident_3s | harlettizer | PASS | FAIL, truehdd conformant_off_disc | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.007 | 0 |
| rates_7.1_24b_176400_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 2.930 | 0 |
| rates_7.1_24b_176400_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_176400_sweep_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, not every decoder, truehdd conformant_off_disc | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.787 | 0 |
| rates_7.1_24b_176400_sweep_3s | harlettizer | PASS | FAIL, truehdd conformant_off_disc | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.648 | 0 |
| rates_7.1_24b_176400_sweep_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.726 | 0 |
| rates_7.1_24b_176400_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_176400_white_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd non_conformant, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.744 | 0 |
| rates_7.1_24b_176400_white_3s | harlettizer | PASS | FAIL, truehdd conformant_off_disc | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.006 | 0 |
| rates_7.1_24b_176400_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.031 | 0 |
| rates_7.1_24b_176400_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_192000_ident_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 1.212 | 0 |
| rates_7.1_24b_192000_ident_3s | harlettizer | PASS | FAIL, truehdd conformant_off_disc | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.969 | 0 |
| rates_7.1_24b_192000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 2.927 | 0 |
| rates_7.1_24b_192000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_192000_sweep_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.785 | 0 |
| rates_7.1_24b_192000_sweep_3s | harlettizer | PASS | FAIL, truehdd conformant_off_disc | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.653 | 0 |
| rates_7.1_24b_192000_sweep_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.716 | 0 |
| rates_7.1_24b_192000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_192000_white_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd non_conformant, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.744 | 0 |
| rates_7.1_24b_192000_white_3s | harlettizer | PASS | FAIL, truehdd conformant_off_disc | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.006 | 0 |
| rates_7.1_24b_192000_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable, MAT warning | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.031 | 0 |
| rates_7.1_24b_192000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_44100_ident_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 2.090 | 0 |
| rates_7.1_24b_44100_ident_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.646 | 0 |
| rates_7.1_24b_44100_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 3.369 | 0 |
| rates_7.1_24b_44100_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_44100_sweep_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.812 | 0 |
| rates_7.1_24b_44100_sweep_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.722 | 0 |
| rates_7.1_24b_44100_sweep_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.683 | 0 |
| rates_7.1_24b_44100_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_44100_white_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.767 | 0 |
| rates_7.1_24b_44100_white_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.021 | 0 |
| rates_7.1_24b_44100_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.046 | 0 |
| rates_7.1_24b_44100_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_48000_ident_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 2.079 | 0 |
| rates_7.1_24b_48000_ident_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.637 | 0 |
| rates_7.1_24b_48000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 3.419 | 0 |
| rates_7.1_24b_48000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_48000_sweep_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.802 | 0 |
| rates_7.1_24b_48000_sweep_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.696 | 0 |
| rates_7.1_24b_48000_sweep_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.673 | 0 |
| rates_7.1_24b_48000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_48000_white_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.767 | 0 |
| rates_7.1_24b_48000_white_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.021 | 0 |
| rates_7.1_24b_48000_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.046 | 0 |
| rates_7.1_24b_48000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_88200_ident_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 1.677 | 0 |
| rates_7.1_24b_88200_ident_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.385 | 0 |
| rates_7.1_24b_88200_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 3.412 | 0 |
| rates_7.1_24b_88200_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_88200_sweep_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.783 | 0 |
| rates_7.1_24b_88200_sweep_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.666 | 0 |
| rates_7.1_24b_88200_sweep_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.715 | 0 |
| rates_7.1_24b_88200_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_88200_white_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.751 | 0 |
| rates_7.1_24b_88200_white_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.011 | 0 |
| rates_7.1_24b_88200_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.036 | 0 |
| rates_7.1_24b_88200_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_96000_ident_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 1.640 | 0 |
| rates_7.1_24b_96000_ident_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.331 | 0 |
| rates_7.1_24b_96000_ident_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 3.348 | 0 |
| rates_7.1_24b_96000_ident_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_96000_sweep_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.792 | 0 |
| rates_7.1_24b_96000_sweep_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.668 | 0 |
| rates_7.1_24b_96000_sweep_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.705 | 0 |
| rates_7.1_24b_96000_sweep_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| rates_7.1_24b_96000_white_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.751 | 0 |
| rates_7.1_24b_96000_white_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.011 | 0 |
| rates_7.1_24b_96000_white_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.036 | 0 |
| rates_7.1_24b_96000_white_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| real_7.1_24b_48000_dolby-truehd | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 1.334 | 0 |
| real_7.1_24b_48000_dolby-truehd | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.072 | 0 |
| real_7.1_24b_48000_dolby-truehd | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.442 | 0 |
| real_7.1_24b_48000_dolby-truehd | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| real_7.1_24b_48000_dts-hd-ma | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.807 | 0 |
| real_7.1_24b_48000_dts-hd-ma | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.056 | 0 |
| real_7.1_24b_48000_dts-hd-ma | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.070 | 0 |
| real_7.1_24b_48000_dts-hd-ma | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| real_7.1_24b_48000_dtsx-bed | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.959 | 0 |
| real_7.1_24b_48000_dtsx-bed | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.101 | 0 |
| real_7.1_24b_48000_dtsx-bed | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.376 | 0 |
| real_7.1_24b_48000_dtsx-bed | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_5.1_24b_48000_16in24_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.075 | 0 |
| stress_5.1_24b_48000_16in24_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.128 | 0 |
| stress_5.1_24b_48000_16in24_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.032 | 0 |
| stress_5.1_24b_48000_16in24_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_5.1_24b_48000_inphase_noise_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.050 | 0 |
| stress_5.1_24b_48000_inphase_noise_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.191 | 0 |
| stress_5.1_24b_48000_inphase_noise_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.488 | 0 |
| stress_5.1_24b_48000_inphase_noise_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_5.1_24b_48000_inphase_sine_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.169 | 0 |
| stress_5.1_24b_48000_inphase_sine_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.161 | 0 |
| stress_5.1_24b_48000_inphase_sine_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.342 | 0 |
| stress_5.1_24b_48000_inphase_sine_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_5.1_24b_48000_inphase_square_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 0.981 | 0 |
| stress_5.1_24b_48000_inphase_square_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 0.165 | 0 |
| stress_5.1_24b_48000_inphase_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 0.361 | 0 |
| stress_5.1_24b_48000_inphase_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_5.1_24b_48000_silence_3s | ffmpeg | PASS | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 9.580 | 0 |
| stress_5.1_24b_48000_silence_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 6.358 | 0 |
| stress_5.1_24b_48000_silence_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 10.214 | 0 |
| stress_5.1_24b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_5.1_24b_48000_silence_burst_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | not present (decoder returned 6 ch) | 1.113 | 0 |
| stress_5.1_24b_48000_silence_burst_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | raw source channels, NOT a downmix (drops FC+LFE+SL+SR) | 1.063 | 0 |
| stress_5.1_24b_48000_silence_burst_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 |  | fold | 1.094 | 0 |
| stress_5.1_24b_48000_silence_burst_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_7.1_24b_48000_16in24_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 1.228 | 0 |
| stress_7.1_24b_48000_16in24_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.118 | 0 |
| stress_7.1_24b_48000_16in24_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.365 | 0 |
| stress_7.1_24b_48000_16in24_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_7.1_24b_48000_inphase_noise_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.772 | 0 |
| stress_7.1_24b_48000_inphase_noise_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.143 | 0 |
| stress_7.1_24b_48000_inphase_noise_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.665 | 0 |
| stress_7.1_24b_48000_inphase_noise_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_7.1_24b_48000_inphase_sine_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.839 | 0 |
| stress_7.1_24b_48000_inphase_sine_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.122 | 0 |
| stress_7.1_24b_48000_inphase_sine_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.544 | 0 |
| stress_7.1_24b_48000_inphase_sine_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_7.1_24b_48000_inphase_square_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.714 | 0 |
| stress_7.1_24b_48000_inphase_square_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 0.124 | 0 |
| stress_7.1_24b_48000_inphase_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 0.581 | 0 |
| stress_7.1_24b_48000_inphase_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_7.1_24b_48000_silence_3s | ffmpeg | DOWNMIXED to 6ch | PASS-W, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 9.296 | 0 |
| stress_7.1_24b_48000_silence_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | fold | 6.188 | 0 |
| stress_7.1_24b_48000_silence_3s | subwoofa | FAIL | FAIL, not every decoder | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 16.010 | 0 |
| stress_7.1_24b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_7.1_24b_48000_silence_burst_3s | ffmpeg | DOWNMIXED to 6ch | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5 | fold | not present (decoder returned 6 ch) | 0.812 | 0 |
| stress_7.1_24b_48000_silence_burst_3s | harlettizer | PASS | FAIL | 0x31ea 0-1 m1; 0x31eb 2-7 m7 | not present (decoder returned 8 ch) | raw source channels, NOT a downmix (drops FC+LFE+BL+BR+SL+SR) | 1.047 | 0 |
| stress_7.1_24b_48000_silence_burst_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1; 0x31ea 2-5 m5; 0x31eb 6-7 m7 | fold | fold | 1.127 | 0 |
| stress_7.1_24b_48000_silence_burst_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_16in24_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.168 | 0 |
| stress_mono_24b_48000_16in24_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.203 | 0 |
| stress_mono_24b_48000_16in24_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_16in24_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_inphase_noise_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-0 m0 |  |  | 1.110 | 0 |
| stress_mono_24b_48000_inphase_noise_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.072 | 0 |
| stress_mono_24b_48000_inphase_noise_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_inphase_noise_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_inphase_sine_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.295 | 0 |
| stress_mono_24b_48000_inphase_sine_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 0.809 | 0 |
| stress_mono_24b_48000_inphase_sine_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_inphase_sine_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_inphase_square_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-0 m0 |  |  | 1.051 | 0 |
| stress_mono_24b_48000_inphase_square_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 0.896 | 0 |
| stress_mono_24b_48000_inphase_square_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_inphase_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_silence_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 5.675 | 0 |
| stress_mono_24b_48000_silence_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 4.294 | 0 |
| stress_mono_24b_48000_silence_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_silence_burst_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-0 m0 |  |  | 1.280 | 0 |
| stress_mono_24b_48000_silence_burst_3s | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 1.192 | 0 |
| stress_mono_24b_48000_silence_burst_3s | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_silence_burst_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_white_1f | ffmpeg | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning |  |  |  |  | 0 |
| stress_mono_24b_48000_white_1f | harlettizer | FAIL | PASS-W | 0x31ea 0-0 m0 |  |  |  | 0 |
| stress_mono_24b_48000_white_1f | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_white_1f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_white_39f | ffmpeg | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning |  |  |  | 0.002 | 0 |
| stress_mono_24b_48000_white_39f | harlettizer | FAIL | PASS-W | 0x31ea 0-0 m0 |  |  | 0.022 | 0 |
| stress_mono_24b_48000_white_39f | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_white_39f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_white_41f | ffmpeg | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning |  |  |  | 0.003 | 0 |
| stress_mono_24b_48000_white_41f | harlettizer | PASS | PASS-W | 0x31ea 0-0 m0 |  |  | 0.036 | 0 |
| stress_mono_24b_48000_white_41f | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_white_41f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_white_5127f | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-0 m0 |  |  | 0.740 | 0 |
| stress_mono_24b_48000_white_5127f | harlettizer | FAIL | PASS-W | 0x31ea 0-0 m0 |  |  | 0.713 | 0 |
| stress_mono_24b_48000_white_5127f | subwoofa | ENCODE FAIL |  |  |  |  |  |  |
| stress_mono_24b_48000_white_5127f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_stereo_24b_48000_16in24_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.115 | 0 |
| stress_stereo_24b_48000_16in24_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.117 | 0 |
| stress_stereo_24b_48000_16in24_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1 |  |  | 1.022 | 0 |
| stress_stereo_24b_48000_16in24_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_stereo_24b_48000_inphase_noise_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1 |  |  | 2.068 | 0 |
| stress_stereo_24b_48000_inphase_noise_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.050 | 0 |
| stress_stereo_24b_48000_inphase_noise_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.043 | 0 |
| stress_stereo_24b_48000_inphase_noise_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_stereo_24b_48000_inphase_sine_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 2.363 | 0 |
| stress_stereo_24b_48000_inphase_sine_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 0.811 | 0 |
| stress_stereo_24b_48000_inphase_sine_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 0.894 | 0 |
| stress_stereo_24b_48000_inphase_sine_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_stereo_24b_48000_inphase_square_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1 |  |  | 1.984 | 0 |
| stress_stereo_24b_48000_inphase_square_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 0.899 | 0 |
| stress_stereo_24b_48000_inphase_square_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1 |  |  | 1.050 | 0 |
| stress_stereo_24b_48000_inphase_square_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_stereo_24b_48000_silence_3s | ffmpeg | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 5.938 | 0 |
| stress_stereo_24b_48000_silence_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 4.231 | 0 |
| stress_stereo_24b_48000_silence_3s | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 4.231 | 0 |
| stress_stereo_24b_48000_silence_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_stereo_24b_48000_silence_burst_3s | ffmpeg | FAIL | FAIL, decoders differ, truehdd unparseable | 0x31ea 0-1 m1 |  |  | 1.147 | 0 |
| stress_stereo_24b_48000_silence_burst_3s | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 1.085 | 0 |
| stress_stereo_24b_48000_silence_burst_3s | subwoofa | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1 |  |  | 1.078 | 0 |
| stress_stereo_24b_48000_silence_burst_3s | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_stereo_24b_48000_white_1f | ffmpeg | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning |  |  |  |  | 0 |
| stress_stereo_24b_48000_white_1f | harlettizer | FAIL | PASS-W | 0x31ea 0-1 m1 |  |  |  | 0 |
| stress_stereo_24b_48000_white_1f | subwoofa | FAIL | PASS-W | 0x31ea 0-1 m1 |  |  |  | 0 |
| stress_stereo_24b_48000_white_1f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_stereo_24b_48000_white_39f | ffmpeg | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning |  |  |  | 0.002 | 0 |
| stress_stereo_24b_48000_white_39f | harlettizer | FAIL | PASS-W | 0x31ea 0-1 m1 |  |  | 0.036 | 0 |
| stress_stereo_24b_48000_white_39f | subwoofa | FAIL | PASS-W | 0x31ea 0-1 m1 |  |  | 0.035 | 0 |
| stress_stereo_24b_48000_white_39f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_stereo_24b_48000_white_41f | ffmpeg | DOWNMIXED to Nonech | FAIL, decoders differ, truehdd unparseable, MAT warning |  |  |  | 0.003 | 0 |
| stress_stereo_24b_48000_white_41f | harlettizer | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 0.056 | 0 |
| stress_stereo_24b_48000_white_41f | subwoofa | PASS | PASS-W | 0x31ea 0-1 m1 |  |  | 0.061 | 0 |
| stress_stereo_24b_48000_white_41f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
| stress_stereo_24b_48000_white_5127f | ffmpeg | FAIL | FAIL, decoders differ, truehdd non_conformant | 0x31ea 0-1 m1 |  |  | 0.845 | 0 |
| stress_stereo_24b_48000_white_5127f | harlettizer | FAIL | PASS-W | 0x31ea 0-1 m1 |  |  | 0.819 | 0 |
| stress_stereo_24b_48000_white_5127f | subwoofa | FAIL | PASS-W | 0x31ea 0-1 m1 |  |  | 0.812 | 0 |
| stress_stereo_24b_48000_white_5127f | thdenc | ENCODE FAIL |  |  |  |  |  |  |
