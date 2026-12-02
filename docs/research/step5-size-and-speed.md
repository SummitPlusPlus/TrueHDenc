# Step 5: size and speed

2026-12-01, step 5 of `docs/ENCODER-PLAN.md`. `thdenc` now predicts the stored
channels from each other inside the folds, codes around full-scale jumps, and
encodes restart intervals on several cores. Measured with FFmpeg n9.1
(`ffmpeg/`), truehdd 0.6.4, `tools/thdcheck`, hz-mlp (harlettizer `d3eceec`,
run only) and `tests/harness.py`, on the cloud machine (4 cores).

## 1. Where step 4 stood

On real audio the step 4 encoder was 1.8 % smaller than hz-mlp in mono, 1.1 %
smaller in stereo, 2.5 % larger in 5.1 and 7.8 % larger in 7.1 (34.6 % on the
DTS:X bed, a quiet clip whose channels are much alike). hz-mlp takes what the
channels have in common out of them; we did not. Its 7.1 streams have two
substreams and no downmix and its 5.1 drops the downmix on loud material, so
it does not pay for folds where we do (`step4-seven-one.md` §6).

## 2. Prediction between the stored channels

A primitive matrix with −1 on its destination is lossless (AES 1999, §4.1),
so a channel can be stored as what is left after the channels below it have
predicted it: `stored = floor(Σ weight · lower) − channel`. The design
question was how to fit that into the folds of steps 3 and 4 without losing a
downmix and within the 8 matrices a substream may carry. The first attempt
(predictions undone before the fold, each needing a matrix of its own) left
room for only two predictions in the last substream of 7.1. What is built:

- **One order for everything.** The encoder goes through the channels from
  the lowest up; the decoder's matrices restore them from the highest down.
  A sum of a fold reads only channels above its own, a prediction only
  channels below, so every matrix finds the channels above its destination
  restored and the ones below as they are stored.
- **A sum carries its prediction for free.** The matrix that restores a
  stored sum has no use for its coefficients on the channels below: the
  prediction weights go there. Only a channel stored for itself (C, LFE, the
  back surrounds; in 5.1 C, LFE, Ls, Rs) needs a matrix of its own (−1 and
  the weights) when it is predicted.
- **A predicted sum is smaller.** It may fit a stored channel with fewer
  halvings, so fewer bypassed LSBs (`step3-surround-fold.md` §3). The
  encoder takes the fewest halvings with which a prediction pays.
- **The matrix budget.** When the chains of a 7.1 interval come to more than
  8 matrices (loud intervals, where sums need two each), the prediction of a
  plain channel that saves least is dropped and the channels above it are
  fitted again.
- **The lower presentations undo the predictions in their own matrices.**
  Stereo: when the second front sum is predicted from the first, one matrix
  (+1 on the second, the weight on the first) makes it plain before the two
  gains: 3 matrices instead of 2. The 5.1 presentation of 7.1 keeps its 6
  matrices: they run from channel 5 down, each undoing its channel's
  prediction and applying the gain of the downmix in one, and the two front
  rows then take `k ×` the finished centre and surround out of the front
  sums. The downmixes a listener gets are the ones of steps 3 and 4.
- **Weights on a grain.** For the 5.1 rows to be exact, a prediction weight
  times the downmix gain has to be a whole coefficient. So the weights of
  channels 0 to 5 of 7.1 are multiples of 2/16384 in a quiet interval and of
  up to 8/16384 where the downmix is shifted; elsewhere they use all 14
  fractional bits. Measured on the DTS:X bed: the finest weights everywhere
  would give 8,634,832 bytes instead of 8,714,196 (0.9 %), with a 5.1
  downmix that is no longer exact. Not used.
- **Mono and stereo.** Stereo stores the first channel and, where it pays,
  what the first does not predict of the second (one matrix, syntax A).

- **A downmix at the end of the range.** A lower presentation takes a
  prediction out with roundings of its own, so its channel can be a step or
  two away from what the last substream restores. When both surrounds of a
  side sit at the most negative value, half their sum is that value itself,
  and one step more wraps around. `tests/gate.py` found this on the in-phase
  full-scale square in 7.1 (the 5.1 presentation 16,777,214 steps off on one
  channel; `thdcheck` and the 8-channel decode saw nothing, because the
  stream's own check words describe what a decoder computes). The fold now
  computes every lower presentation and, where a channel leaves the 24 bits,
  stores that channel without prediction for the interval, which the lower
  presentations scale exactly. Only the square-wave test signals in 7.1
  changed by it; no real clip did.

In theory the order costs nothing: for sources without memory, predicting
every channel from all the ones before it leaves the same total as any other
way of taking out what they share. In practice a stored sum mixes channels
with different spectra, and one weight per channel and interval cannot undo
that, which is the part of the fold that still costs (§6).

## 3. How the weights are found

What a channel costs is set by what its prediction filter cannot predict, not
by its loudness. Tried in this order:

| Fit | Result |
|---|---|
| Least squares on the samples | follows the bass; streams grow on some clips |
| One whitening filter per interval (Levinson), gain judged by energy | some streams larger than without prediction; more matrices made it worse |
| Whitening per stretch of 1024 samples (covariance method, order 8), every stretch divided by what the filter leaves of the target, so each counts by its bits; one set of weights per interval | the first version that gains everywhere |
| The same, fitted a second time on the spectrum of what the first fit left | DTS-HD MA 7.1 −0.22 %, Dolby 7.1 −0.85 %, DTS:X bed −3.1 %, DTS-HD MA 5.1 −0.2 %, for 8 % more time. Kept |

Whether a prediction is used is decided by counting, not by the energy
estimate: the channel is coded "the short way" as it is and as the prediction
leaves it (one order-8 filter per stretch, real integer residuals, the
cheapest code per block), and the prediction is taken when it saves at least
200 bits and 0.5 % of the channel. A matrix costs 30 to 150 bits.

The short way has to follow the coder where the audio jumps (§4): the block
with the jump without a filter, the rest also tried with the steady
predictors. Before it did, a square wave was priced at many times its real
cost, every prediction of it looked like a gain, and the in-phase square in
5.1 came out at 612,198 bytes where 248,474 are needed without any
prediction. Now it is 213,178 (hz-mlp 350,830).

Encoded with and without prediction (`--no-decorrelation`), the 196 local
cases come to 0.892 (5.1), 0.875 (7.1) and 0.949 (stereo) of their size
without. 11 test signals are larger with it, by at most 0.92 % (tones, DC,
LSB noise at 16 bits: gains near the threshold that the coder proper does
not confirm); no real clip is.

Two details that cost a debugging round each:

- A weight of exactly −2.0 is a legal coefficient, +2.0 is not, and the stereo
  presentation needs the weight with the other sign. Weights are therefore
  kept inside ±(2 − one grain). Before that, 17 streams failed
  `restart.lossless-check` in `thdcheck`.
- The quantiser step of a predicted channel is the step of the channels that
  predict it, declared for the channel in the substream that codes it, because
  the decoder clears that many low bits of what a matrix writes.

## 4. Blocks

**Splitting a unit to change codes: measured, not built.** With every unit of
real audio allowed to be cut in two at the best of the 4-sample positions,
each half with its own code book and offset, the block data would shrink by
0.014 % (Dolby 7.1), 0.013 % (Dolby 5.1) and 0.002 % (stereo) before the
second header is paid for. At 40 samples a unit is too short for its
statistics to change inside it.

**Splitting at a jump: built.** A step from one end of the scale to the other
(a full-scale square wave, a hard splice) leaves a residual that fits no
stream under any predictor, so the block that holds it goes without a filter
at 24 bits a sample. Step 2 lost the whole unit to that and then stayed
without a filter until the next design, up to 16 units. Now:

- the unit is cut in two at the jump (never closer than 8 samples to either
  end; not in the unit with the restart header or the padded last unit, which
  have two blocks already), and only the block with the jump loses its filter;
- the filter that had to go is offered again for the next two blocks;
- a design whose candidates all fail on their first block is made again for
  the next block;
- when a design meets a jump, two more candidates are tried: "the last sample
  again" and "the last two, continued as a line". A least-squares design made
  on a stretch with a jump in it comes out near these but not on them, and at
  full scale 1 % off is 16 bits of residual;
- a filter's cost over the stretch ahead counts a later jump as one block
  without the filter plus two headers, not as "no filter from there on".

A full-scale mono square wave (24-bit, 3 s) went from 452,888 to 58,326 bytes
(hz-mlp 323,578, FFmpeg 379,694); stereo with both channels the same from
868,818 (step 2) to 59,622 (hz-mlp 324,858). Real audio is byte for byte the
same with and without all of this.

## 5. Threads and speed

A restart interval (128 access units) is coded on its own (`coder.rs`), so
the encoder collects one interval per thread, codes them side by side with
`std::thread::scope` and writes them in order. The stream does not depend on
the number of threads; a test encodes on 1, 2, 3 and 16 threads and compares
the bytes. `Config::threads` defaults to the number of cores (at most 16),
the CLI has `--threads N`. Progress is reported per interval as before, and a
cancel is noticed before each batch.

60 seconds of 7.1 at 48 kHz, 24-bit, on the cloud machine (4 cores), best of
two runs:

| Threads | DTS-HD MA 7.1 | Dolby 7.1 reference |
|---|---|---|
| 1 | 15.7 s (3.8 × real time) | 19.1 s (3.1 ×) |
| 2 | 9.8 s (6.1 ×) | 10.7 s (5.6 ×) |
| 4 | 5.3 s (11.2 ×) | 5.7 s (10.6 ×) |
| 8 (on 4 cores) | 5.0 s (12.0 ×) | 5.6 s (10.6 ×) |

The gate asks for 12 × on 8 threads. Four cores reach 10.6 to 12.0 ×; a
machine with 8 cores was not available, so the gate is reached on one clip
and missed by 12 % on the other with half the cores it allows. Runs on this
shared machine vary by about 10 % (an earlier pair of runs of the same code
gave 12.4 and 11.3 ×). Whether 8 real cores give 12 × on every clip is not
measured. Where the time goes
on one thread (DTS-HD MA 7.1): FIR-only coding without channel prediction
5.3 s, IIR candidates 6.3 s more, channel prediction 4.7 s more (step 4:
10.7 to 13.5 s for the same minute).

## 6. Gate result

**Size, the plan's gate:** on the PCM of Dolby's 7.1 reference our stream
with both folds is 20,534,602 bytes, **0.904 × Dolby's own 22,726,444**
(limit 1.05, aim 1.00). `tests/gate.py` now checks this.

Real clips (60 s at 48 kHz, 24-bit; the DTS:X bed is 42 s), bytes:

| Clip | Step 4 | Step 5 | × step 4 | hz-mlp | × hz-mlp | FFmpeg | × FFmpeg |
|---|---|---|---|---|---|---|---|
| Dolby TrueHD centre (mono) | 4,271,764 | 4,271,764 | 1.000 | 4,382,748 | 0.975 | 4,581,108 | 0.932 |
| DTS-HD MA centre (mono) | 6,946,856 | 6,946,856 | 1.000 | 7,042,392 | 0.986 | 7,292,304 | 0.953 |
| DTS:X bed centre (mono) | 944,576 | 944,576 | 1.000 | 958,796 | 0.985 | 1,126,272 | 0.839 |
| Dolby TrueHD 2ch presentation (stereo) | 8,241,824 | 8,020,546 | 0.973 | 8,247,136 | 0.973 | 8,971,122 | 0.894 |
| Dolby TrueHD L/R (stereo) | 7,455,874 | 7,452,130 | 0.999 | 7,606,000 | 0.980 | 8,331,274 | 0.894 |
| DTS-HD MA L/R (stereo) | 12,246,012 | 12,206,488 | 0.997 | 12,370,938 | 0.987 | 13,076,176 | 0.933 |
| DTS:X bed L/R (stereo) | 2,898,666 | 2,893,014 | 0.998 | 2,955,432 | 0.979 | 3,250,010 | 0.890 |
| Dolby TrueHD 5.1 | 17,855,786 | 17,307,296 | 0.969 | 17,351,142 | 0.997 | 18,254,868 | 0.948 |
| Dolby TrueHD 6ch presentation (5.1) | 19,431,850 | 18,879,030 | 0.972 | 18,916,136 | 0.998 | 19,765,622 | 0.955 |
| DTS-HD MA 5.1 | 31,291,540 | 29,719,792 | 0.950 | 30,934,788 | 0.961 | 32,350,510 | 0.919 |
| DTS:X bed 5.1 | 6,298,980 | 5,693,720 | 0.904 | 5,886,190 | 0.967 | 6,424,952 | 0.886 |
| Dolby TrueHD 7.1 | 21,336,244 | 20,534,602 | 0.962 | 20,148,684 | 1.019 | writes no 7.1 | |
| DTS-HD MA 7.1 | 42,035,266 | 39,667,390 | 0.944 | 40,736,188 | 0.974 | writes no 7.1 | |
| DTS:X bed 7.1 | 11,361,316 | 8,714,196 | 0.767 | 8,443,612 | 1.032 | writes no 7.1 | |

Totals against hz-mlp: mono 0.982, stereo 0.981, 5.1 0.980 (smaller on 4 of
4, with a downmix FFmpeg's 5.1 never has and hz-mlp's not always), 7.1 0.994.

**"Never larger than hz-mlp or FFmpeg where those can encode the same case":**

- Met on real audio for mono, stereo and 5.1 against both (11 of 11 clips).
  `tests/gate.py` now fails a real mono, stereo or 5.1 case that is larger
  than either.
- 7.1 is not the same case: FFmpeg writes no 7.1 and hz-mlp's has two
  substreams and no downmix. Against that stream ours, with both downmixes,
  is smaller on the DTS-HD MA clip and **1.9 % and 3.2 % larger on the Dolby
  reference and the DTS:X bed.** The gate prints these and does not fail on
  them. This is what the folds still cost; where it comes from is below.
- Test signals, mono and stereo: no case larger than hz-mlp's stream except
  digital silence and one impulse case, by 4 bytes in about 37,500 (framing),
  and none larger than a stream of FFmpeg's that holds the audio (its 14 to
  24 bytes for inputs of 1 to 41 samples are shorter than one major sync).
- Test signals, 5.1 and 7.1: larger than hz-mlp where every channel is the
  same signal at full scale (in-phase noise and sine, "correlated", and in
  7.1 the in-phase square: 1.2 to 5.5 × hz-mlp), on sparse signals (impulses,
  tone bursts, DC, LSB noise: 1.03 to 2.0 ×) and on 7.1 silence (83,968
  against 60,210 bytes: the third substream's framing). Smaller in total on
  the `rates` sets (0.90 and 0.91) and on `core` 5.1 (0.92). No film has full-scale identical channels; this is the
  price of a downmix that can never overload, plus the two limits below.

**What the folds still cost, and what was tried:**

- *Spectra.* A front sum mixes four channels. One weight per predictor and
  interval takes out what is common at one level, not per frequency. hz-mlp
  without sums does not have this problem; Dolby's encoder, with sums, is
  10.7 % above us on its own reference.
- *Matrices.* A 7.1 interval states up to 17 matrices of up to 8 coefficients
  of 16 bits each: an estimated 1,700 bits per interval, about 1 % of the
  DTS:X bed and 0.3 % of a loud clip. Estimated from the syntax, not
  measured. Dropping weights that save less than they cost is open.
- *The coefficient range.* A weight cannot pass 2 and has 14 fractional bits.
  With identical full-scale channels a sum that is a quarter of its size
  predicts the next only with weight 4, and a weight that is 1/16384 off
  leaves 9 bits of residual at full scale. Two changes were tried at the end
  of this step and not kept: taking the number of halvings that saves most instead of
  the fewest that pay (film audio unchanged within 60 bytes; the in-phase
  square in 7.1 854,702 → 371,070 bytes as measured before the two fixes
  for square waves in §2 and §3, in-phase noise 2,295,324 → 2,968,322,
  because the second matrix of each sum takes the budget of another
  prediction), and leaving out predictors whose weight would pass the
  limit and fitting again (film audio up to 0.07 % larger, test signals
  mixed). A fit that knows the limits and the matrix budget from the start is
  the open work here; it only matters for such test signals.

**Checks.** The whole local corpus (196 encodable cases in mono, stereo, 5.1
and 7.1, 14 of them real clips): `thdcheck` PASS with no error and no
warning, and FFmpeg n9.1 decodes every stream to the source bit for bit. The
harness and `tests/gate.py` (all three decoders, `truehdd verify`, MAT
packing, the downmix limits of 4 and 8 input steps) were run on every 5.1
and 7.1 case with the final encoder: 61 of 61 in 5.1 (59 encoded, stereo
downmix within 2.24 input steps) and 60 of 60 in 7.1 (52 encoded, stereo
within 3.18 and 5.1 within 3.0 input steps; step 4 had 1.96 and 2.5, the
predictions add a rounding). The refusals are those of step 4. A lesson for later steps: only the harness compares
the lower presentations with the documented downmix, so a change to the
folds is not checked until it has run.

## 7. What changed in the encoder

- `decorrelate.rs` (new): the weight fit, the short coder that prices a
  channel, and the prediction of a plain channel.
- `fold.rs`: chains of matrices per channel, restored from the highest
  channel down; predictions inside the sums; the lower presentations as
  cascades that undo them. `SUMS_71` and the 5.1 rows changed order; the
  downmixes did not.
- `coder.rs`: a quantiser step per channel from the presentation; the cut at
  a jump, the recovery of a dropped filter and the steady candidates.
- `predict.rs`: `Filter::try_residuals` tells where a filter fails;
  `Filter::steady`.
- `encoder.rs`: batches of intervals on scoped threads; stereo prediction;
  `Config::decorrelation` (default on) and a working `Config::threads`.
- CLI: `--threads N`, `--no-decorrelation`.
- `tests/gate.py`: the size limits of this step.

## 8. Carried into the next steps

- **Step 6 (timing, buffer model):** nothing here touches timing. Streams
  are smaller, so the refusals of very loud 88.2 and 96 kHz 7.1 are as in
  step 4 until the schedule is there. A stereo substream may now carry 3
  matrices, the last substream of 5.1 and 7.1 up to 8.
- **Step 7 (other layouts):** a layout is still a list of `Sum`s; the
  prediction order needs every sum to read only channels above its own.
- **A second size thread, if Chris wants one:** the three points of §6
  (weights that do not pay for their bits, a fit that knows the coefficient
  limits and the matrix budget, and possibly a second weight per predictor
  for a delayed copy). Expected on film audio: about 1 % on quiet 7.1, less
  on loud. The plan's size gate is met without it.
- **Speed:** the IIR candidates and the channel prediction are each about a
  third of the time. Both least-squares fits build full matrices per window
  and could share sums between overlapping windows.
- **The Arc** has not played a stream with these matrices. The early check
  of step 4 is still open; the next kit should be cut from this encoder.
