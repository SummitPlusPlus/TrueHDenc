# Step 4: 7.1 in three substreams, and the downmixes Dolby's own 7.1 carries

2026-11-30, step 4 of `docs/ENCODER-PLAN.md`. `thdenc` now writes 7.1 the way
Dolby's own 7.1 stream is laid out: substream 0 is a stereo downmix, substreams
0 and 1 together a 5.1 downmix, and all three return the eight input channels
bit for bit, with `substream_info` 0x7C. Measured with FFmpeg n9.1 (`ffmpeg/`),
truehdd 0.6.4, `tools/thdcheck`, hz-mlp (harlettizer `d3eceec`) and
`tests/harness.py`.

## 1. What Dolby's 7.1 stream carries

`tests/reference/sample_7.1_TrueHD.mka`, read with `tests/tools/thd_inspect.py`
and decoded at 8, 6 and 2 channels with FFmpeg n9.1 (`-downmix`).

**Structure.** This is what the gate of this step compares ours with.

| | Dolby's 7.1 reference | `thdenc` 7.1 |
|---|---|---|
| Substreams, `substream_info` | 3, 0x7C | 3, 0x7C |
| Restart sync words | 0x31EA, 0x31EB, 0x31EB | the same |
| Channels per substream | 0 to 1, 2 to 5, 6 to 7 | the same |
| `max_matrix_chan` | 1, 5, 7 | the same |
| 6ch and 8ch assignment | 0x0F, 0x4F (L R C LFE Ls Rs Lrs Rrs) | the same |
| Modifiers 2ch, 6ch, 8ch | 1 (Lt/Rt), 1 (not Surround EX encoded), 0 | 0 (Stereo), 1, 0 |
| Matrices per substream | 2, 6, 5 to 7 | 2, 6, 4 to 8 |
| `ch_assign` of the 5.1 and 7.1 substreams | 0 1 2 5 3 4 and 0 1 2 5 3 4 6 7 | identity |

Two differences are on purpose:

- **The 2ch modifier.** Dolby's says Lt/Rt. Ours says Stereo, because our
  downmix has no phase-shifted surround and a Pro Logic decoder should not be
  told otherwise (Dolby 2018, Table 4).
- **`ch_assign`.** It says in which order the stored channels come out, and it
  is the encoder's choice per title, not part of the layout: the Atmos
  reference has the identity in its 5.1 substream and 0 5 3 2 1 6 4 7 in its
  7.1 substream, the 7.1 reference 0 1 2 5 3 4 in both. We store the channels
  in the order of the presentation and write the identity, as every other
  encoder we test does. FFmpeg's 5.1 with the identity played on the Arc (Arc
  test 2, clip E).

**The downmixes.** Least squares of each decoded lower presentation on the
decoded 7.1 (2,877,440 sample periods):

| Presentation | Is | Residual (RMS, LSBs of 24 bits) |
|---|---|---|
| 5.1 | 0.8913 × (L, R, C, LFE, Ls + Lrs, Rs + Rrs) | 4.6 to 11.2 |
| Stereo, from the 7.1 | 0.5012 × (L + 0.707·C + Ls + Lrs), and the same on the right | 7.1 |
| Stereo, from that 5.1 | 0.5625 × (L' + 0.707·C' + Ls'), and the same on the right | 3.8 to 4.0 |

Every other weight is below 0.0002. So in this title each side surround and
its back surround are added at full weight, the 5.1 is 1 dB down as a whole
(0.8913, which is the 14,604/16,384 of `step3-surround-fold.md` §1), and the
stereo is the 5.1's L + 0.707·C + Ls, 5 dB down (0.5625; the stereo's
coefficient 8,212/16,384 is 0.5012 and is the product of both gains). The
residual is the dither Dolby adds and the 20-bit quantiser step of that
master.

Those gains are whole decibels and look like settings of the title's
authoring, not like a rule: 0.8913 × (Ls + Lrs) reaches 1.78 times full scale
when both surrounds are loud at once, so Dolby's encoder must rely on the
programme never doing that (or on a limiter). We have this one non-Atmos 7.1
title to go by.

## 2. Our downmixes

They are the same for every stream and every restart interval, and no input
can overload them (`encoder/thdenc/src/fold.rs`). `k` is 11,584/16,384 (0.7070,
Dolby's −3 dB).

```text
5.1 of 7.1:   L' = L/2    R' = R/2    C' = C/2    LFE' = LFE/2
              Ls' = (Ls + Lrs) / 2        Rs' = (Rs + Rrs) / 2

stereo:       Lo = g · (L + k·C + k·Ls + k·Lrs)        g = 5,249/16,384 (0.32037, −9.89 dB)
              Ro = g · (R + k·C + k·Rs + k·Rrs)
```

- **The 5.1 is Dolby's own 5.1 downmix (§1), 5 dB lower.** Side and back
  surround are added at full weight, with the same gain as the fronts. That
  is also what the sound asks for: two loudspeakers that played different
  sound are replaced by one, and their sum at full weight carries the power
  of both. Dolby's title takes 1 dB off the whole; we take 6 dB off, because
  (Ls + Lrs) / 2 is the most that can never overload and the fronts have to
  keep their balance with it.
- **The stereo downmix is the BS.775 downmix of that 5.1** (centre and
  surrounds 3 dB down, as in a 5.1 stream since step 3), with the largest
  gain for which `g·(1 + 3k)` stays below 1. It is 2.2 dB lower than the
  stereo of a 5.1 stream (−7.66 dB), because four channels fold into each
  side instead of three. Dolby's title has the surrounds at full weight in
  its stereo too (§1); ours keeps the BS.775 weights that step 3 chose.
- **No LFE in the stereo**, as before and as in Dolby's stream.
- **All 5.1 weights are exact.** A 5.1 front is made from a stored sum that
  holds the centre with weight `k`, by taking half of `k` times the centre
  out again; `k/2` is a whole coefficient (5,792), and so is a quarter of
  `k`, which loud intervals need (§4). A gain of 0.7071 on the fronts would
  not have that: with it, `a·k` is 8,190.25/16,384 and its rounding leaves a
  trace of the centre in the 5.1 fronts at −96 dB (measured on the way: 32
  LSBs on a quarter-scale signal).

**Two other choices were looked at.** The first version of this step added
side and back 3 dB down each, on the reasoning that two channels add in
power. That is the rule for one sound sent to two loudspeakers; here two
sounds go to one, and Dolby's own stream does not do it. FFmpeg's resampler,
asked to turn the same 7.1 into 5.1 (FFmpeg 6.1.1, `aresample`, measured the
same way), gives Ls' = Ls + 0.7071·Lrs: the side at full weight and the back
3 dB down. We follow Dolby's stream.

The weights are constants in `fold.rs` (`SUMS_71`, `A`, `G_71`). If Chris
wants another balance, it is a change of those and of this note.

## 3. What is stored

Matrix channels are in the order of the 8-channel presentation:
L R C LFE Ls Rs Lrs Rrs.

| Substream | Stores | Its matrices make |
|---|---|---|
| 0 | `−(L + k·C + k·Ls + k·Lrs)` in place of L, the same for R | `Lo = −g × stored`: 2 matrices |
| 1 | C, LFE, `−(Ls + Lrs)` in place of Ls, `−(Rs + Rrs)` in place of Rs | the 5.1: `L' = −½ × front sum − k/2 × C + k/2 × surround sum`, the same for R', then four that halve C, LFE and the two surround sums: 6 matrices |
| 2 | Lrs, Rrs | the 7.1: `Ls = −stored − Lrs`, `Rs` likewise, then `L = −stored − k·C − k·Ls − k·Lrs`, `R` likewise: 4 matrices |

Every matrix of substream 2 has −1 on its own destination, so the encoder
stores `rest − wanted` and no bit is lost, exactly as in step 3. The surrounds
are restored first, and the fronts from the restored surrounds, so each stored
sum depends on the input alone and takes its own headroom.

The encoder now inverts matrices generically (`Matrix::invert`): it walks a
substream's matrices backwards and asks what each destination has to hold
before the decoder runs it. Step 3's two hand-written cases are the same
arithmetic; 5.1 streams are byte-identical to step 3's (compared on the
DTS-HD MA film clip).

## 4. Headroom

A front sum can reach 3.12 times full scale and a surround sum twice. The
tools are step 3's, per restart interval and per sum:

1. **Nothing**, when the interval is quiet enough.
2. **Output shift** of the 7.1 presentation when every sample has spare low
   bits (16-bit or 20-bit audio), up to 2 bits.
3. **Halving with a bypassed LSB** (−2 on the destination) when there are
   none, once or twice. Two matrices for a quarter, so substream 2 has 4 to 8
   matrices. 8 is the limit of FFmpeg's decoder under 0x31EB, and it is
   reached only when all four sums need a quarter.

One case is new: a surround sum of exactly −2 × full scale (both channels at
the most negative value in the same sample) halves to +8,388,608, one more
than a stored channel holds, and takes a quarter. A full-scale square wave in
every channel does that.

**The lower presentations get an output shift of their own.** Their matrices
multiply by whatever was taken off, so that the downmix has the same gain in
every interval. For the stereo that is at most 4 × 0.32 and fits a
coefficient (−2 ≤ c < 2). For the 5.1 it is up to 4 × ½, and +2 is one more
than a coefficient can be. The 5.1's coefficients are then halved and its
`output_shift` is 1, which is what Dolby's encoder does with its lower
presentations (`step3-surround-fold.md` §1: "the 7.1 shift minus 1, or 0").
It happens when the 7.1 is shifted by 2 bits, or a sum is stored at a
quarter. With a shift of 2 the audio has the spare bit anyway; with a quarter
the 5.1 loses its last bit in that interval, on audio that is by then more
than twice full scale in sum.

## 5. Channel order and sample rates

- **Input order.** `Layout::Surround71` takes the order of a 7.1 WAVE file,
  which is what FFmpeg decodes DTS-HD and TrueHD to: L R C LFE Lb Rb Ls Rs,
  back pair before side pair. TrueHD has the side pair first (assignment
  0x4F, Table 10: Ls/Rs is bit 3, Lb/Rb bit 6). The encoder reorders on the
  way in (`Format::input_order`), so FFmpeg's decode of our stream is the
  source WAV sample for sample, and truehdd's is the source with the two
  pairs swapped. `tests/gate.py` checks both.
- **`thdenc` (the program)** takes 8-channel WAV with channel mask 0x63F or
  none.
- **7.1 at 44.1 to 96 kHz.** Above 96 kHz the encoder refuses 7.1
  (`Error::SampleRateTooHighForLayout`), before it writes anything: Blu-ray
  carries 176.4 and 192 kHz with at most six channels
  (`truehd-atmos-survey.md`), and eight channels would not fit 18 Mbit/s
  there either.
- **The limit step 6 removes** applies to 7.1 from 88.2 kHz on: with the
  placeholder schedule every access unit has to stay below 18 Mbit/s on its
  own, which is 23 bits per sample and channel at 96 kHz before headers. Loud
  24-bit 7.1 at 88.2 and 96 kHz can be refused (`DataRateTooHigh`) until
  Dolby's schedule lets a large unit borrow from its neighbours. Eight
  channels of 24-bit full-scale noise at 96 kHz are 18.4 Mbit/s and cannot be
  stored by any encoder.

## 6. Gate result

Run of the whole 7.1 corpus (`tests/harness.py --layouts 7.1`, then
`tests/gate.py`) with the encoder of this pull request: **60 of 60 cases meet
the gate.**

- **52 cases encoded** (49 test signals, 3 real clips). For every one:
  - FFmpeg n9.1 decodes the eight channels bit for bit; `thdcheck` and truehdd
    give the same PCM (truehdd writes it in TrueHD's order, which the gate
    accounts for). On three very short cases (1, 17 and 39 frames) truehdd
    keeps the end-of-stream padding, as it did in steps 1 to 3.
  - The 5.1 and the stereo presentation are the same PCM in FFmpeg, truehdd
    and `thdcheck`, and each passes its own lossless checks.
  - `thdcheck` PASS with 0 errors and 0 warnings; `truehdd verify`
    "conformant" with no message; the S/PDIF (MAT) muxer has no warning.
  - Structure equals Dolby's 7.1 reference: three substreams,
    `substream_info` 0x7C, sync words 0x31EA / 0x31EB / 0x31EB, channel
    ranges 0-1 / 2-5 / 6-7, 8-channel assignment L R C LFE Ls Rs Lrs Rrs.
- **Downmixes against §2**, measured over all 52 cases: the 5.1 presentation
  is at most 2.5 input LSBs away (limit 8), the stereo presentation at most
  1.96 input LSBs (limit 4). On the three real clips: 0.5 to 1.0 LSB (5.1)
  and 1.0 to 1.32 LSB (stereo).
- **8 cases refused, each with a clear error before anything is written:**
  6 are 7.1 at 176.4 or 192 kHz (on no disc format); 1 is white noise at
  96 kHz (18.4 Mbit/s raw, above the format's 18 Mbit/s); 1 is white noise at
  88.2 kHz (16.9 Mbit/s raw), which fits the format but not the placeholder
  schedule. That last one is the limit of §5 that step 6 removes; the gate
  lists it on its own line so it cannot be mistaken for the others.
- **Size against hz-mlp** (which writes two substreams and no downmix):
  real clips 1.078 ×, test signals 1.24 × (core), 1.09 × (rates), 1.02 ×
  (lengths), 3.30 × (stress: in-phase full-scale signals, where our stored
  sums need bypassed LSBs and hz-mlp's decorrelation wins; step 5).
- **Real clips:** Dolby's 7.1 reference PCM 21,336,244 bytes (0.939 × Dolby's
  own stream), DTS-HD MA 7.1 film 42,035,266 bytes, DTS:X bed 11,361,316
  bytes. 60 seconds of 7.1 take 10.7 to 13.5 s on one thread.
- **Unchanged layouts:** the 5.1 stream of a DTS-HD 5.1 film clip is byte for
  byte the one step 3's encoder wrote. Mono, stereo and 5.1 run again in CI
  on the pull request (quick sets).
- Rust: 71 unit tests, 8 conformance tests, 4 CLI tests; `cargo fmt` and
  `clippy -D warnings` clean.

## 7. What changed in the encoder

- `matrix.rs`: `Matrix::invert`, the encoder's side of a lossless matrix.
- `fold.rs`: rewritten around a list of sums per layout (`SUMS_51`,
  `SUMS_71`). One `Fold` now holds all stored channels, the restoring
  matrices and every lower presentation (`Downmix`: matrices and output
  shift).
- `encoder.rs`: 5.1 and 7.1 share one path over two or three substreams; the
  input is reordered where the layout says so.
- `format.rs`, `sync.rs`, `lib.rs`: `Layout::Surround71`, assignment 0x4F,
  `substream_info` 0x7C, three substreams, the refusal above 96 kHz.
- `thdenc-cli`: 8-channel WAV.
- `tests/harness.py`: the 5.1 and stereo presentations of a 7.1 stream are
  compared with the downmixes above. `tests/gate.py`: the 7.1 rules, among
  them the structure table of §1. CI runs the gate with
  `--layouts mono,stereo,5.1,7.1`.

## 8. Early Arc check

The first streams of our own encoder that go to the Arc. Built by
`scripts/make-arc-check-step4.sh`; the kit is in the project files under
`arc-check-step4/` with the runner of test 2.

| # | Clip | Stream |
|---|---|---|
| 1 | Dolby 7.1 control | Dolby's own stream, byte for byte the D0 clip that played in test 2 |
| 2 | thdenc 7.1 beeps | the beep signal of tests 1 and 2 (beep count per speaker) |
| 3 | thdenc 7.1 film | 60 s of a DTS-HD MA 7.1 track; 10 of 563 restart intervals use bypassed LSBs |
| 4 | thdenc 7.1 film, +9 dB, clipped | 424 of 563 intervals use bypassed LSBs, 70 have an output shift in the 5.1 downmix |
| 5 | thdenc 5.1 film | step 3's layout, which has not been on the Arc either |

Clip 4 is the one `step3-surround-fold.md` asked for: loud 24-bit audio makes
the encoder use −2 coefficients with bypassed LSBs and a per-presentation
output shift, forms neither Dolby reference contains. If the Arc plays 3 and
not 4, those forms are what it rejects, and the fold has to give up level
instead (a lower downmix) before step 5 builds on it.

Checked before hand-over: each of our four streams decodes in FFmpeg n9.1 to
exactly the WAV it was made from, is `thdcheck` PASS with 0 errors and 0
warnings, gives no MAT warning, and is byte for byte the same after muxing.
What the Arc does with them is not known until Chris has played them; the
result sheet is `docs/research/arc-check-step4/RESULT-SHEET.md`.

## 9. Carried into the next steps

- **Step 5 (size):** on the PCM of Dolby's 7.1 reference our stream with both
  folds is 21,336,244 bytes, 0.939 × Dolby's 22,726,444
  (`step0-test-bench.md`), before any decorrelation; hz-mlp without folds is
  20,148,684 (0.887). The size gate of step 5 (1.05 × Dolby) is already met
  on that clip, so step 5 can aim at hz-mlp's figure. The stored channels of
  7.1 are sums of up to four channels and are alike left and right when the
  centre is loud: that is where decorrelation should pay first. Speed is
  about 4.5 to 5.3 × real time for 7.1 at 48 kHz on one thread (60-second
  clips in 11.3 and 13.5 s, this container); step 5's target is 12 × on 8
  threads.
- **Step 6:** Dolby's schedule removes the refusals of §5.
  `channel_meaning` should then describe the downmixes we carry.
- **Step 7:** the other layouts can reuse `Sum` lists; a layout is a list of
  sums and the lower presentations made from them.
- **For Chris to know, no decision needed:** the 5.1 downmix of a 7.1 stream
  is 6 dB lower than the 7.1 and its stereo downmix 9.9 dB lower (§2). Only
  players that decode fewer than eight channels hear them; the Arc decodes
  all eight.
