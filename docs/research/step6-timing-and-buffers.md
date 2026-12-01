# Step 6: Dolby's timing, the decoder buffers and the metadata

2026-12-01, step 6 of `docs/ENCODER-PLAN.md`. `thdenc` now sends every access
unit on Dolby's arrival schedule, chooses the peak data rate, keeps every
decoder's buffer within its size and writes the mix levels Dolby writes.
Measured with `tools/thdcheck`, truehdd 0.6.4 (`verify`), FFmpeg 6.1.1 on the
cloud machine (4 cores) and FFmpeg n9.1 in CI.

## 1. Where step 5 stood

Every unit arrived exactly one frame before it was played, and the declared
peak was the largest unit's own rate over one frame. That is legal, and it is
what Dolby's schedule gives whenever no unit is held back, but it has two
costs: a single unit that needs more than 18 Mbit/s over its own frame had to
be refused (very loud 7.1 at 88.2 and 96 kHz, 5.1 at 176.4 and 192 kHz), and
the declared peak was as high as the loudest frame, where Dolby's encoder
smooths bursts through the decoder's FIFO (Dolby 2018, §2.6).

## 2. The schedule and how it is written

The rule measured on both Dolby references (`strict-checker.md` §1):

```
input_timing[n] = min(output_time[n] − one frame,
                      input_timing[n+1] − ceil(words[n] × 256 / peak_data_rate))
```

It runs backwards: when unit n arrives depends on every unit after it. In
terms of the FIFO delay `d[n] = output_time[n] − input_timing[n]` it is

```
d[n] = max(frame, d[n+1] − frame + dur[n]),   dur[n] = ceil(words[n] × 256 / peak)
```

so the delay of unit n is one frame plus the largest sum of `dur − frame`
over the runs of units that start at n. The encoder writes in two phases
(`schedule.rs`):

1. **While encoding**, each unit is written with `input_timing` one frame
   before its output, and its size is kept: the 16-bit words each decoder
   (2ch, 6ch, 8ch) reads of it and the unit's first byte. That is 3 bytes per
   unit for stereo, 5 for 5.1 and 7 for 7.1: about 60 MB for two hours of
   7.1 at 48 kHz (8.64 million units).
2. **At `finish`**, the peak is chosen (§3), the delays computed backwards,
   and only the units that arrive earlier than one frame are rewritten: four
   header bytes each, with the check nibble corrected by the change of the
   timing's nibbles. The major syncs get the peak, as before.

A sum of runs is also what makes an early refusal possible: the largest run
sum ending at the newest unit is kept as units are written (a forward
version of the same recursion), at TrueHD's highest rate. When it passes
75 ms the audio cannot be delivered at any legal rate, and `write` fails at
once with `DataRateTooHigh` instead of after hours of encoding. Full-scale
5.1 noise at 192 kHz (27.6 Mbit/s) is refused at unit 156 (0.13 s); 20 ms of it are
carried by the buffer and encoded.

## 3. The peak rate

The plan asks for the lowest peak that keeps every delay within 75 ms. More
rate never makes a unit arrive earlier, so the delays and the buffers shrink
as the peak grows and a binary search finds the lowest peak at which every
delay is within 75 ms (`ceil(rate × 75 / 1000)` samples, the limit truehdd
and `thdcheck` use) and every decoder's FIFO within its size (§4), but not
below a floor: no unit may take more than two frames to arrive (§5).

What this gives, next to Dolby's own stream for the same PCM:

| 60 s of 7.1 at 48 kHz | Bytes | Peak (Mbit/s) | Longest delay | Units held back | FIFO 2ch / 6ch / 8ch (bytes) |
|---|---|---|---|---|---|
| Dolby's 7.1 reference, Dolby's stream | 22,726,444 | 1566 (4.698) | 859 (17.9 ms) | 1,787 | 3,594 / 8,484 / 11,464 |
| the same PCM, `thdenc` | 20,534,602 | 1434 (4.302) | 1,460 (30.4 ms) | 2,194 | 5,646 / 12,582 / 16,854 |
| DTS-HD MA clip, `thdenc` | 39,667,390 | 1937 (5.811) | 3,456 (72.0 ms) | 31,101 | 16,880 / 39,546 / 52,622 |
| DTS:X bed, `thdenc` | 8,714,196 | 1897 (5.691) | 3,558 (74.1 ms) | 2,828 | 17,942 / 40,112 / 53,504 |

On Dolby's PCM the two-frame floor binds (without it the peak would be 1293
with 75 ms of delay); on the other two the 75 ms do. All of them PASS in
`thdcheck` with every unit on Dolby's schedule, and
`truehdd verify` gives the same delays and FIFO figures.

**Not confirmed, and now partly contradicted.** Run on the unit sizes of
Dolby's own stream, the same search gives 1394 with a longest delay of 3,599
samples, not Dolby's 1566 with 859. So on this excerpt Dolby's encoder did
not choose the lowest peak that fits 75 ms. Either a part of the title we do
not have needs 1566 at 75 ms (the clip is cut from one minute in,
`strict-checker.md` §5), or Dolby's encoder uses another rule (a shorter
delay target, or a margin). A complete Dolby stream would settle it. Ours is
legal either way: the delay and every FIFO are within what Dolby and truehdd
allow. What differs from Dolby's stream is that ours keeps the decoder's FIFO
fuller and its delay longer (up to 75 ms on the DTS clips, 30 ms on Dolby's
PCM, against Dolby's 18 ms), which the Arc has
not been tested with. The next Arc kit (step 8) should be cut from this
encoder; if the Arc minds, a shorter delay target is a one-line change.

## 4. The decoder buffers

A unit's bytes count from its arrival until one frame after its output, the
window truehdd's verifier and `thdcheck` use. Each decoder counts only what
it reads: the header, the major sync, and the directory entries and
segments of its substreams. The limits are truehdd's (`utils/fifo.rs`:
15,000 bytes per channel of the decoder) and Dolby's 120,000 for the whole
stream (2018, §2.7):

| Layout | 2ch decoder | 6ch decoder | 8ch decoder |
|---|---|---|---|
| mono, stereo | 30,000 (the whole stream) | copy | copy |
| 5.1 | 30,000 (substream 0) | 90,000 (both) | copy |
| 7.1 | 30,000 (substream 0) | 90,000 (0 and 1) | 120,000 (all three) |

At 48 kHz the buffers bind before the delay only for long bursts: in 75 ms at
18 Mbit/s 169 kB arrive, and 120,000 bytes are 53 ms of that. Where a buffer
would overflow at the lowest peak the delay allows, the search raises the
peak. If even 18 Mbit/s does not fit, `finish` refuses with
`DecoderBufferTooSmall`, naming the decoder; this refusal can only come at
the end of the stream, and no real audio in the corpus comes near it. The
plain 18 Mbit/s case is refused while writing (§2).

## 5. Two additions to Dolby's rule

- **A quarter frame between arrivals.** truehdd's verifier warns when two
  units arrive less than a quarter frame apart (TimingTooShort), and
  `thdcheck` has the same rule (`timing.input-gap`). Dolby's rule alone
  breaks it where a tiny unit (digital silence, a few words) comes just
  before a unit that is held back: the tiny unit then arrives `dur` samples
  earlier, and `dur` can be 3. Our schedule uses `max(dur, frame / 4)`. In
  the corpus this happens in the 16-bit burst test signals (silence, then
  noise). `thdcheck`'s `timing.dee-schedule` now expects the same; on
  Dolby's streams both readings give the same times, since no gap there is
  below a quarter frame (they pass `timing.input-gap`), and both Dolby
  references still pass with no warning.
- **At most two frames per unit.** On very short streams the lowest peak
  that fits 75 ms can be tiny: for 41 sample frames of stereo noise it was
  13 (39 kbit/s), and the first unit took 2,954 samples to arrive. FFmpeg's
  MAT packer (`spdifenc`) then warns of "unusual frame timing". Measured on
  that stream with the peak forced lower step by step, it warns from 512
  samples between two arrivals and not at 480 (48 kHz). The schedule
  therefore never lets a unit take more than two frames (80 samples at
  48 kHz): the peak is at least the largest unit's words × 256 / (2 ×
  frame). Dolby's own units never take more than 1.85 frames
  (`strict-checker.md` §1); its largest unit would set this floor at 1434,
  below its declared 1566. On long real audio the floor rarely binds; on
  Dolby's 7.1 PCM it does (§3).
- **The last unit.** It has no successor, and Dolby's rate limit exempts it
  (2018, §2.7). truehdd's verifier still asks that it arrive within its own
  delay at the peak rate (DurationExceedsLatency). Step 5 met that by
  raising the peak to the last unit's own rate, which made `thdcheck` warn
  that the peak was never reached (the checker leaves the last unit out of
  the rate a stream reaches; the conformance test exempted that one
  warning). Now the last unit arrives one frame early or, if it is too large
  for that, as much earlier as it needs. The exemption in the test is gone.

## 6. Metadata

Decoded from the major syncs of both references (each the same in all 562):

| `channel_meaning` | 2ch dialogue / mix | 6ch dialogue / mix | 8ch dialogue / mix |
|---|---|---|---|
| Dolby's 7.1 reference | 37 / 41 | 31 / 36 | 31 / 35 |
| Dolby's Atmos reference | 36 / 29 | 30 / 35 | 27 / 35 |
| `thdenc` 7.1 | 31 / 45 | 31 / 41 | 31 / 35 |
| `thdenc` 5.1 | 31 / 43 | 31 / 35 | 31 / 35 |
| `thdenc` mono, stereo | 31 / 35 | 31 / 35 | 31 / 35 |

A mix level is the peak mixing level, 70 dB + value (2018, §4.3); a
dialogue level of v makes a decoder apply (v − 31) dB. In the 7.1 title the
offsets are exactly the downmix gains measured in `step4-seven-one.md` §1:
its 5.1 is 1 dB down and has mix level 36, its stereo 6 dB down and has mix
level 41 and dialogue level 37 (a 6ch dialogue level cannot go above 31, so
the 5.1's 1 dB shows in the mix level only). So Dolby's encoder appears to
describe each downmix's level in its metadata. The Atmos title is authored
differently (dialogue at −27 LKFS, a stereo mixed at 99 dB), so these are
per-title settings, and we have one non-Atmos title to go by.

What `thdenc` writes:

- **Mix levels**: 35 (105 dB, the level films are mixed to, and the value
  of both references at 8ch) for the full presentation, plus each downmix's
  gain, rounded: 7.66 dB for the stereo of 5.1, 6.02 and 9.89 dB for the 5.1
  and stereo of 7.1. The source tells us nothing about how it was mixed, so
  the 105 dB is an assumption. Mix levels are information only; no decoder
  we know of changes the level by them.
- **Dialogue levels**: 31 (no level change) in every presentation, as the
  plan says. Dolby's 7.1 title raises its stereo by 6 dB this way. Doing the
  same for ours (41 for the stereo of 7.1, 39 for the stereo of 5.1) would
  bring a stereo decoder back to the level of the 7.1, but without DRC words
  a decoder that applies the gain could clip loud passages, since our
  downmix is attenuated precisely so that it cannot overload. Left at 31;
  this is a question for Chris (§9).
- **Modifiers** (format_info) unchanged from steps 3 and 4: Stereo for the
  2ch presentation (ours has no phase-shifted surround), "not Surround EX"
  for the 6ch of 7.1.
- **No DRC words**, on purpose (plan). `control_enabled` stays 0.

## 7. Major syncs, the timing field, the end of the stream

Already in place since step 1 and unchanged: a major sync every 128 units,
the high-resolution timing field in every restart header, the end-of-stream
marker with the padding count in the last unit. The two-hour stream (§8)
checks them over 8.64 million units: `thdcheck` finds the major sync spacing,
the timing field and the marker correct.

## 8. Gate result

- **Unit tests**: 94 library tests (schedule: Dolby's rule unit by unit,
  the minimal peak, the buffers raising the peak, the quarter frame, the two
  frames, early refusal, header patches) and the conformance tests, where
  every stream now has to PASS with no warning (the exemption for
  `timing.peak-mismatch` is gone).
- **Two-hour stream** (`scripts/long-stream.sh`, CI run 46604557046 on a
  2-core runner): 120 min of the three real 7.1 clips in turn, 8,640,000
  units, 3,051,759,394 bytes, encoded in 1,246 s (5.8 × real time).
  `thdcheck` PASS with no warning, all 8,639,999 units with a successor on
  Dolby's schedule, 1,444,478 held back, peak 1940 (5.820 Mbit/s), longest
  delay 3,354 samples (69.9 ms), FIFO 16,338 / 39,670 / 51,588 bytes (2ch /
  6ch / 8ch; Dolby's 7.1 reference 3,594 / 8,484 / 11,464). `truehdd verify`
  conformant with no diagnostic, the same FIFO figures. FFmpeg's MAT packer:
  no warning. FFmpeg n9.1 decodes the eight channels to the PCM that went in
  (MD5 e5b93e27…).
- **Local corpus** (stress, real, lengths; 82 cases with FFmpeg 6.1.1):
  76 pass. Two failures were the MAT packer's "unusual frame timing" on
  41-frame streams, fixed by the two-frame floor. The other four are 1- to
  653-frame noise streams that the local ffprobe 6.1.1 does not recognise at
  all; the same streams from the step 5 encoder are not recognised either,
  so this is the old ffprobe, not the schedule. CI's FFmpeg n9.1 decides.
- **Whole corpus in CI** (same run, FFmpeg n9.1, `tests/gate.py` with no
  warning accepted): 208 of 208 mono, stereo, 5.1 and 7.1 cases meet the
  gate, including every short noise stream. Refused as they must be: noise
  above 18 Mbit/s (5.1 at 176.4 and 192 kHz, 7.1 at 96 kHz) and 7.1 above
  96 kHz. 7.1 noise at 88.2 kHz (16.9 Mbit/s), refused since step 4, is now
  encoded. Sizes unchanged from step 5 (0.904 × Dolby's own stream).

## 9. Carried into the next steps

- **Questions for Chris**: whether the stereo downmixes should carry a
  dialogue level that restores their loudness (§6), and whether 75 ms of
  FIFO delay is acceptable before the Arc has played it (§3).
- **Step 7 (other layouts and rates)**: the schedule is per stream and knows
  nothing about layouts except how many decoders read which substreams
  (`Schedule::push`). A layout with other presentations needs its decoder
  limits added in `schedule.rs`.
- **Step 8 (Arc kit)**: cut from this encoder; include a loud passage so that
  units are held back near 75 ms on the Arc.
- **The app**: memory grows by 7 bytes per 7.1 unit (about 30 MB per hour at
  48 kHz) until `finish`. `DecoderBufferTooSmall` can only come from
  `finish`; the UI should show it like any refusal.
