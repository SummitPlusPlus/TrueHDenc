# Step 2: lossless coding, and what Dolby's encoder does with it

2026-11-30, step 2 of `docs/ENCODER-PLAN.md`. `thdenc` now compresses: FIR and
IIR prediction, the three Huffman code books with plain LSBs and offset, a
quantiser step for unused low bits, and restart headers whose limits are the
exact maxima of their interval. Still mono and stereo in one substream.
Measured with FFmpeg n9.1 (`ffmpeg/`), truehdd 0.6.4, `tools/thdcheck`,
hz-mlp (harlettizer `d3eceec`) and `tests/harness.py`.

## 1. What Dolby's encoder writes

Before choosing anything, both Dolby references in `tests/reference/` were
read block by block with a debug build of `thdcheck` (it printed every
restart header, block and channel parameter set; the build is not kept).
"7.1" is `sample_7.1_TrueHD.mka` (3 substreams), "Atmos" is
`sample_7.1_MLP_FBA_TrueHD_Atmos.mka` (4 substreams, a newer encoder).

| | 7.1 reference | Atmos reference |
|---|---|---|
| Blocks | 8 samples after a restart header, then 32, then one block of 40 per access unit, without exception (1,686 / 1,686 / 214,122) | the same (2,248 / 2,248 / 285,496) |
| FIR filters sent | 7,770: orders 1 to 8, order 8 the most common (3,122) | 19,957, orders 1 to 8 |
| FIR precision (fraction bits) | 8 in 6,234 of 7,770, up to 14 | 8 in 13,221 of 19,957, up to 14 |
| FIR coefficient size | 2 to 16 bits, mostly 9 to 13; shared low zero bits dropped (shift 0 to 7) | similar |
| IIR filters | none | 5,991: order 1 (4,080), 2 (1,908), 3 (3); coefficients of 3 to 13 bits, mostly 4 to 7 |
| IIR state | | sent with every IIR filter (5,991 of 5,991), 1 to 15 bits per value, shift 0 in 5,971 of them |
| Where the first filter comes | in the second block (4,052 of 4,496 channel-intervals); the 8-sample block never has one | the same |
| Filter changes later in the interval | 3,718, so 1.7 filters per channel and interval on average | |
| Code books | all four: plain 5,211, book 1 25,847, book 2 26,077, book 3 4,579 | all four |
| Offset other than zero | only with plain coding (4,452 times), never with a code book (0 of 56,503) | the same: 81,479 times with plain coding, 0 times with a book |
| Plain coding with no bits at all (`huff_lsbs` = quantiser step) | 19 | 29,298 |
| Quantiser step | 0 to 4, sent after the restart header, 6 times elsewhere | |
| `max_lsbs` | exactly the largest `huff_lsbs` sent in the interval (1,686 of 1,686) | |
| `max_bits` | exactly the bits of the interval's largest output sample, sign included (1,686 of 1,686); 16 to 24 in this clip | |
| `max_shift` | exactly the largest output shift of the interval (1,686 of 1,686) | |

What we take from it:

- **The three limits are exact maxima, not caps.** Clip B2's dropouts came from
  a `max_lsbs` below what the interval used. Our encoder codes the whole
  restart interval first and then writes the header, so the limits are the
  interval's real maxima, computed the way Dolby's are. `thdcheck` warns when
  `sample >> max_bits` is not zero, which would let `max_bits` be one less
  than Dolby writes; we write Dolby's value.
- **Stay inside what Dolby's encoder is seen to write** wherever the cost is
  small, because the Arc is only known to play such streams: no offset with a
  code book, IIR orders 1 and 2 only and always with their state, one block
  per access unit outside the restart unit, FIR state never sent.
- **Dolby's coefficients are coarse.** Eight fraction bits is by far the most
  common precision. Our encoder ends up in the same place for a measurable
  reason (§3): on real audio the cheapest filter is usually a coarse one.
- **IIR prediction is real-world TrueHD.** The older stream has none, the
  Atmos stream uses it in every substream. A decoder that plays Atmos discs
  decodes IIR filters all the time.

## 2. How the encoder decides

A restart interval (128 access units, 5,120 samples at 48 kHz) is buffered and
coded on its own (`encoder/thdenc/src/coder.rs`). Nothing in it depends on
audio before it: filters start from an empty history, as a decoder that
enters at the restart header would. That also keeps intervals independent
for the multi-threading of step 5.

1. **Quantiser step per channel:** the low bits that are zero in every sample
   of the interval (0 to 15). A 16-bit source in the 24-bit word gets step 8
   and costs the same bits as the 16-bit signal.
2. **First access unit:** 8 samples without prediction, then the rest with the
   first filter, as Dolby does. The 8 samples fill the filter's history.
3. **Filters.** At the second block and then every 16 access units, candidate
   filters are designed on the 32 units ahead (§3). Each candidate, the filter
   in use and "no filter" are run over those 32 units with the decoder's exact
   integer arithmetic, every block is costed with its best coding, and the
   candidate's own header bits are added. The cheapest wins; the filter in use
   stays unless something is cheaper.
4. **Codes.** For every block and channel the cheapest of the four codings is
   found by counting bits for each code book at every `huff_lsbs` that can
   matter (there is no escape code, so the smallest is set by the block's
   largest residual, and five widths per book are provably enough), and for
   plain coding with the offset that centres the block. New parameters are
   sent only when the bits they save exceed the bits of sending them,
   counted exactly, block header included.
5. **Safety.** A residual must fit 24 bits (`block.sample-range`). A filter
   that would break that on some block is dropped for that block and the
   channel falls back to no prediction, which always fits.

A filter with an IIR part is sent with its state, as Dolby's are. The state
is what the filter's error history would be had it already been running: the
filter is run over the 64 samples before its first block and the errors it
leaves are sent (at most 15 bits each).

## 3. Filter design

All in `encoder/thdenc/src/predict.rs`, in floating point, from textbook
methods; which filter is used is always decided by coding with it.

- **FIR:** least squares over the stretch the filter will be used on (the
  covariance method), solved by Cholesky decomposition, which gives every
  order from 1 to 8 at once. Two orders are tried: the one a simple estimate
  favours and the highest. Each at up to three precisions: the finest the
  coefficients fit, three bits less, and 8.
- **IIR:** the two-stage fit of Hannan and Rissanen. A 12th-order predictor
  estimates the innovation; then each sample is regressed on earlier samples
  and earlier innovations together, for (FIR, IIR) orders (7, 1), (6, 2) and
  (4, 2). A filter whose error feedback is not stable is discarded.
- **Rounding.** Coefficients are rounded one at a time from the last to the
  first, and after each the least-squares problem is solved again for those
  still free, so they absorb what the rounding cost. For this to help a pure
  tone, whose exact predictor has only two coefficients, a trace of white
  noise (120 dB down) is added to the fit so the higher orders stay solvable.

Measured effects:

| Change | Effect |
|---|---|
| IIR candidates on | real audio 0.48 % smaller (43,005,564 against 43,211,356 bytes with FIR filters only); encoding takes about 2.7 times as long |
| 12th-order innovation estimate by the autocorrelation method (Levinson) instead of least squares | loses most of the IIR gain (0.05 % instead of 0.4 %); with a Hann window about half |
| Innovation predictor of order 12 / 16 / 24 / 32 (before round-and-refit) | 43,009,852 / 43,022,102 / 43,046,192 / 43,060,640 bytes: shorter is slightly better and quicker |
| Round-and-refit with the noise trace | real audio unchanged (0.01 %); a full-scale 24-bit mono sine 196,492 → 142,302 bytes (hz-mlp: 158,956), two-tone 24-bit stereo 276,968 → 174,022 (hz-mlp: 226,078) |
| What the encoder picks on real audio (Dolby's stereo downmix, 60 s) | 3,100 FIR filters, orders 4 to 8; precision 8 for 1,274 of them, 9 to 11 for most others; an IIR part on 1,607 (order 1: 963, order 2: 644) |

Our encoder choosing eight fraction bits most often, by counting bits, is the
same habit Dolby's stream shows.

## 4. How often to look for a new filter

Sizes on the seven real clips (§5), FIR only and before the rounding of §3
was added, by how often a new filter is considered and how far ahead it is
designed and judged, in access units:

| every / window | 2 / 8 | 4 / 8 | 2 / 16 | 4 / 16 | 8 / 16 | 4 / 32 | 8 / 32 | 16 / 32 | 32 / 32 | 16 / 48 | 16 / 64 | 32 / 64 | 64 / 64 | 128 / 128 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| bytes − 43,200,000 | 127,426 | 132,026 | 47,488 | 42,760 | 37,406 | 47,094 | 33,274 | **18,438** | 19,922 | 40,914 | 67,958 | 51,814 | 65,856 | 217,574 |

The whole table spans 0.46 %, and one filter per interval (the last column)
costs 0.46 % against the best. So with this way of deciding, filter timing
is worth little; 16 / 32 is used because it is the smallest and among the
quickest. The decision looks one window ahead and never revises; a search
over the whole interval is step 5's.

## 5. Gate result

**Gate:** lossless in all three decoders on mono and stereo, no `thdcheck`
error; on real audio no larger than FFmpeg's encoder; distance to hz-mlp
reported.

Corpus: the `core` and `stress` sets (74 mono and stereo cases, as in step 1)
and seven new real cases in the `real` set: the front pair and the centre
channel of the three 7.1 reference clips, and Dolby's own stereo downmix (the
2ch presentation of its TrueHD stream). 81 cases.

| Check | Result |
|---|---|
| `thdcheck` | PASS on 81 of 81, no error and no warning of any kind |
| FFmpeg decodes to the source | 81 of 81, sample for sample |
| truehdd decodes to the source | 81 of 81; on 6 it appends the end-of-stream padding (truehdd's behaviour, step 1 note §6) |
| All presentations agree in FFmpeg, truehdd and `thdcheck` | 81 of 81 |
| `truehdd verify` | conformant with no diagnostic on 81 of 81 |
| MAT packing (FFmpeg `spdif`) | clean on 81 of 81 |
| Real audio, against FFmpeg's encoder | smaller on 7 of 7; 0.922 × FFmpeg in total |
| Real audio, against hz-mlp | smaller on 7 of 7; 0.987 × hz-mlp in total |

`tests/gate.py` now also fails when a real case of ours is larger than
FFmpeg's lossless stream for it, and prints the totals against FFmpeg and
hz-mlp per set. The crate's tests add steady tones, a changing "music" signal
with clicks (with and without IIR, every rate, 16, 20 and 24 bits), and a
test that cuts a stream at every restart header and requires what is left to
decode with every check passing.

Sizes on the real cases, bytes of the raw `.thd`:

| Case (60 s, 48 kHz, 24-bit; the DTS:X bed is 42 s) | PCM | thdenc | FFmpeg | hz-mlp | × FFmpeg | × hz-mlp | FLAC -8 |
|---|---|---|---|---|---|---|---|
| Dolby 7.1 reference, stereo downmix | 17,264,640 | 8,241,824 | 8,971,122 | 8,247,136 | 0.919 | 0.999 | 7,488,931 |
| Dolby 7.1 reference, L R | 17,264,640 | 7,455,874 | 8,331,274 | 7,606,000 | 0.895 | 0.980 | 6,888,306 |
| DTS-HD MA 7.1, L R | 17,280,000 | 12,246,012 | 13,076,176 | 12,370,938 | 0.937 | 0.990 | 11,332,810 |
| DTS:X bed, L R | 12,217,344 | 2,898,662 | 3,250,010 | 2,955,432 | 0.892 | 0.981 | 2,421,594 |
| Dolby 7.1 reference, C | 8,632,320 | 4,271,764 | 4,581,108 | 4,382,748 | 0.932 | 0.975 | 3,612,956 |
| DTS-HD MA 7.1, C | 8,640,000 | 6,946,856 | 7,292,304 | 7,042,392 | 0.953 | 0.986 | 6,183,058 |
| DTS:X bed, C | 6,108,672 | 944,572 | 1,126,272 | 958,796 | 0.839 | 0.985 | 438,123 |
| **Total** | 87,407,616 | **43,005,564** | 46,628,266 | 43,563,442 | **0.922** | **0.987** | 38,365,778 |

Step 1 stored the same audio in more than 91 MB (PCM plus 4.3 % or more). FLAC is shown
for scale only: a TrueHD stream spends 8 bytes of framing on each of its
1,200 access units per second (76.8 kbit/s, 576 kB of every 60 s clip here)
before any audio.

On every real case our stream is smaller than FFmpeg's and smaller than
hz-mlp's. On the synthetic sets hz-mlp is ahead where it uses tools step 2
does not have; these are step 5's to close:

| Synthetic case (3 s) | thdenc | hz-mlp | × hz-mlp |
|---|---|---|---|
| Stereo, both channels the same full-scale square | 868,818 | 324,858 | 2.67 |
| Stereo, both channels the same full-scale noise | 901,518 | 472,618 | 1.91 |
| Stereo, correlated noise, 24-bit | 865,516 | 457,770 | 1.89 |
| Stereo, both channels the same full-scale sine | 250,494 | 159,472 | 1.57 |
| Mono, full-scale square, 24-bit | 452,888 | 323,578 | 1.40 |
| Mono, square, 16-bit | 280,436 | 245,364 | 1.14 |
| Mono, sweep, 24-bit | 166,180 | 220,966 | 0.75 |
| Stereo, two tones per channel, 16-bit | 78,090 | 149,374 | 0.52 |

Of the 68 synthetic cases hz-mlp encodes losslessly, ours is smaller by more
than 0.5 % on 40, larger on 11 (ten of the two kinds below, and a 41-sample
stream that is 44 bytes larger), and within 0.5 % on the rest. Totals: 1.036 × hz-mlp on the `core` set, 1.122 × on
`stress`.

- **In-phase and correlated stereo:** hz-mlp stores one channel and a
  difference (a primitive matrix). Step 5 lists "decorrelation of the stored
  channels".
- **Full-scale square waves:** a jump of twice full scale has a residual that
  does not fit 24 bits under any predictor, so our blocks with a jump fall
  back to plain coding for all 40 samples. Splitting the block around the
  jump is step 5's "splitting an access unit into blocks".

Speed, one thread on the cloud machine: 60 s of 48 kHz stereo in 3.2 s
(19 times real time), 1.2 s with FIR filters only. Step 5 has the speed gate.

## 6. Found on the way

- **`timing.peak-mismatch` now shows on more streams than in step 1.** The
  placeholder schedule declares the largest unit's rate, last unit included,
  and `thdcheck` leaves the last unit out of the rate a stream reaches. With
  compression, a stream of equal units (a steady test signal) has its largest
  unit at the end, where the end-of-stream marker adds 4 bytes. One of the two
  warnings the gate allows until step 6, which gives the last unit its own
  delay (`docs/research/step1-bitstream-core.md` §3). None of the 81 harness
  cases shows it; the crate's own test with alternating extremes does.
- **A filter can be legal and still unusable.** With no escape code and a
  24-bit limit on residuals, a predictor that is right on average can be
  impossible on one block. The fallback in §2 is needed, not a precaution: the
  full-scale stress signals hit it constantly.
- **After a block without prediction the IIR history holds the samples
  themselves** (the error of predicting nothing is the sample). An IIR filter
  that started from that history would begin with a burst of large residuals,
  which is one reason to send the state, as Dolby does.
- **FFmpeg's encoder on these sets:** FFmpeg decodes its own stream to the
  source on 75 of the 81 cases, truehdd agrees on 48, and `thdcheck` fails 33
  (the faults of step 1 note §6). hz-mlp's streams are lossless on 75 and get
  PASS WITH WARNINGS on 77 (PASS on 4).

## 7. Carried into the next steps

- Step 3: `coder.rs` codes one substream's channels. A second substream is a
  second call with its own channel range; matrices and output shift belong in
  the restart block header, where Dolby states them. `max_bits` must then be
  taken from the presentation's output, not the stored channels.
- Step 5: the gaps of §5 (channel decorrelation, block splitting), a search
  over the whole interval instead of one window ahead (§4), and speed: the
  least-squares fits accumulate full matrices for every window and could
  update them incrementally.
- Step 6: the last unit's delay (§6).
- For the early Arc check after step 4: the clip should be encoded with IIR
  prediction on, so that the Arc is tested with it.
- Not done on purpose: an offset with a code book, IIR orders above 2, FIR
  state data, more than one block per unit outside the restart unit. Dolby's
  references show none of them (§1).
