# Strict TrueHD checker: what it measures and what it taught us

2026-11-30. The checker is `tools/thdcheck` (usage, verdicts and the full rule
list: [its README](../../tools/thdcheck/README.md)). This note records how it
was validated and the facts about TrueHD that came out of building it.
Everything here was measured on our own clips; where something is inferred
rather than measured, it says so.

## Why another checker

`truehdd verify` (commit 3918612) rates clip A of Arc test 1 as conformant, and
the Arc Ultra stays silent on it. Its rules test the stream against itself: a
two-substream stream announcing 0x3C is self-consistent. `thdcheck` adds the
rules that tie the stream to what Dolby's documents say a presentation is, and
the properties every stream from Dolby's encoder (DEE) has shown us. Our
encoder is done when `thdcheck` returns PASS with no warning.

## Validation

All clips are 60 s at 48 kHz. "Arc" is the result of Arc tests 1 and 2
([arc-test-2.md](arc-test-2.md)).

| Clip | Arc | `truehdd verify` | `thdcheck` | Errors | Warnings |
|---|---|---|---|---|---|
| Dolby 7.1 reference (= D0) | plays | conformant | **PASS** | none | none |
| Dolby Atmos reference | not tested | conformant | **PASS** | none | none |
| D2, Dolby 7.1 with metadata zeroed | plays | conformant | **PASS** | none | none |
| D5, Dolby cut to 5.1 by `thd_patch.py` | plays | conformant | PASS WITH WARNINGS | none | `timing.dee-schedule` (1,680 units no longer on Dolby's schedule, because the cut recomputed the peak and kept the old arrival times) |
| E, stock FFmpeg 5.1 | plays | 1,500 warnings | PASS WITH WARNINGS | none | `restart.hires-output-timing`, `timing.peak-mismatch`, `fold.not-a-downmix` |
| D1, Dolby 7.1 announced as 0x3C | **silent** | info only | **FAIL** | `layout.substream-count`, `layout.copy-assignment` | none |
| A, harlettizer 7.1 in 2 substreams | **silent** | **conformant** | **FAIL** | `layout.presentation-channels`, `layout.assignment-mismatch`, `layout.copy-assignment` | `timing.dee-schedule`, `timing.peak-mismatch`, `fold.not-a-downmix` |
| B, subwoofa 7.1, 0x3C | **silent** | 123 fatal | **FAIL** | `layout.substream-count`, `layout.copy-assignment`, `block.huff-lsbs`, `restart.lossless-check` | `restart.hires-output-timing`, `timing.peak-mismatch` |
| B2, B with 0x7C | plays with **dropouts** | 124 fatal | **FAIL** | `block.huff-lsbs`, `restart.lossless-check` | `restart.hires-output-timing`, `timing.peak-mismatch` |

Every clip that was silent or dropped out on the Arc fails. Every clip that
played cleanly passes, with warnings only where the stream is not Dolby's
work. D1's two errors are exactly the one byte that was changed.

### Cross-checks against other tools

- **Decoded PCM equals FFmpeg's.** For the Dolby 7.1 reference, the 2ch and 6ch
  presentations have the same MD5 as FFmpeg 6.1.1 with `-downmix stereo` and
  `-downmix 5.1(side)` (s24le); the 8ch presentation matches channel by channel
  (FFmpeg outputs the back pair before the side pair). 561 of 561 lossless
  checks pass in each of the three presentations, and in the three decodable
  presentations of the Atmos reference.
- **FIFO figures equal truehdd's**, for every presentation of A, B and both
  Dolby references: for the Dolby 7.1 reference 3,594 / 8,484 / 11,464 bytes
  (2ch / 6ch / 8ch decoder) and a longest FIFO delay of 859 samples.
- **Counts differ from truehdd in two places, on purpose.** truehdd stops
  reading an access unit at a fatal fault, so it counts 123 units with
  `huff_lsbs` faults in B; `thdcheck` keeps decoding and counts all 15,781
  blocks. For a stream that never writes the high-resolution timing field,
  truehdd warns once per six restart headers (1,500 times for E); `thdcheck`
  says once per substream that the field is not written.
- **Robustness.** 40,000 randomly damaged copies of four streams (bit flips,
  random runs, truncation, bytes removed) produce reports and no crash. The run
  found one overflow in the `ch_assign` check, now fixed; the test stays in the
  suite with fewer rounds.

## What we learned

### 1. Dolby's encoder schedule is exact, and we can now test it

For both Dolby references, all 71,935 access units that have a successor
satisfy

```
input_timing[n] = min( output_time[n] − one frame,
                       input_timing[n+1] − ceil(words[n] × 256 / peak_data_rate) )
```

where `words[n]` is the access unit length in 16-bit words and `output_time` is
the restart header's `output_timing` advanced one frame per access unit. In
words: every unit arrives as late as possible, limited by its own presentation
time and by the declared peak rate. The survey quoted this rule from
Swift_TrueHD and harlettizer as their claim; it is now confirmed on our own
streams with no exception.

The peak rate really limits the schedule: 1,787 units of the 7.1 reference and
1,548 of the Atmos one arrive exactly `ceil(words × 256 / peak)` samples before
the next. Over each full clip the highest rate reached equals the declared
value (1566 and 1961). In the first 1,024 units of the 7.1 reference it reaches
only 1563, so "declared = reached" is a property of a long enough stretch, not
of every excerpt. `timing.peak-mismatch` therefore warns only when the declared
peak is neither reached nor ever the limit, which is the case for A, B and E
(they declare about 9.6 Mbit/s and never come near it).

Not confirmed: Swift_TrueHD's statement that DEE picks the lowest peak that
keeps the delay within 3,600 samples. Our clips are excerpts (see 5) with
delays up to 859 and 82 samples, so they can neither show nor refute it.

Added in encoder step 6 (`step6-timing-and-buffers.md` §3 and §5): the rule
is checked with `max(dur, frame / 4)` in place of `dur`, so that it never asks
for two arrivals closer than `timing.input-gap` allows; on both Dolby
references this gives the same times. And the same search run on the unit
sizes of Dolby's 7.1 reference gives 1394 at 75 ms, not Dolby's 1566: on this
excerpt Dolby did not choose the lowest peak that fits 75 ms.

### 2. Clip B's dropouts have a specific cause

B2 (B with the layout corrected) plays on the Arc with dropouts. In the path
the Arc decodes, its only error is `block.huff-lsbs`: subwoofa writes
`max_lsbs` = 0 into restart headers that start in silence, and blocks later in
the same restart interval then use `huff_lsbs` of up to 11. This happens in
15,781 blocks between access units 1,800 and 71,679, all but five of them in
substreams 0 and 1.
E shares B2's two warnings (no high-resolution timing field, peak never
reached) and plays cleanly, so those two do not cause dropouts on the Arc.
That the `max_lsbs` fault is the cause is an inference by elimination; the Arc
was not tested with that fault alone.

### 3. Clip B's 2ch and 6ch presentations are not lossless-checked correctly

Phase 1 found B lossless, which is true for the 7.1 presentation (562 of 562
check words). Decoded on their own, the 2ch presentation fails 261 of 562 check
words and the 6ch one 90 of 562. FFmpeg reports the same failures with the same
values when asked for those presentations (`-downmix stereo`,
`-downmix 5.1(side)`), and decodes the same PCM as `thdcheck`. A check that
only decodes the widest presentation misses this; the harness should use
`thdcheck` for it.

### 4. A missing high-resolution timing field does not bother the Arc

One bit of each restart header serialises the upper half of a 32-bit sample
position (worked out by truehdd; Dolby's document lists the bit as reserved).
Dolby writes 40 complete fields per substream in 60 s, identical in all
substreams. A writes valid fields. B and stock FFmpeg leave the bit at 0. Since
E plays, the Arc does not need the field, and the rule is a warning. Our
encoder should still write it, as Dolby does.

### 5. Our Dolby references are cut from about one minute into their titles

The first field decodes to a stream position of 2,882,560 samples (60.05 s) for
the 7.1 reference and 2,884,560 samples (60.09 s) for the Atmos one. Both clips
are 71,936 access units, exactly 562 major sync intervals of 128, and carry no
end-of-stream marker. So neither shows how Dolby starts or ends a stream.
A complete Dolby stream (first and last second) would be worth having for the
encoder work.

### 6. Dolby's streams can be entered at every restart point

`thdcheck` clears the prediction filter state at each restart header. With
that, Dolby's streams still pass every lossless check, so Dolby's encoder does
not let a filter run across a restart. An encoder that does would decode fine
from the start in FFmpeg and fail after a seek; the checker now catches it.

### 7. The open decoders and Dolby's text disagree in three places

- **substream_info as masks.** truehdd reads bits 3-2 and 6-4 as lists of
  substreams, and its tests name 0x34 "a presentation ending at a lower
  substream is not a copy": 6ch = substream 0 (a copy of 2ch), 8ch = substreams
  0+1 as a presentation of its own. Dolby's Table 15 calls the same 8ch code
  "copy of the 6ch presentation in substreams 0 and 1". Under truehdd's reading
  0x34 would announce a two-substream 7.1 like clip A's; under Dolby's wording
  it is inconsistent. `thdcheck` follows Dolby's wording
  (`layout.copy-mismatch`, `layout.copy-assignment`). No hardware has been
  tested with it. Clip A patched to 0x34 (one byte and the CRC, with
  `thd_patch.py`) would settle it, but even if it played, a 5.1 decoder would
  get stereo from such a stream, so it is not a path for the app.
- **Blocks per segment.** Dolby (2018, §4.6.1): at most four under 0x31EA, two
  under 0x31EB and 0x31EC. truehdd warns from the fourth block for any sync
  word. Dolby's references never use more than two in any substream.
  `thdcheck` uses Dolby's numbers.
- **0x31EA in substream 1.** Dolby's Table 20 permits it; truehdd only when
  substream 1 completes the 6ch presentation. Kept as a warning.
- **A downmix leaves out the LFE** (2026-12-01, encoder step 7).
  `fold.not-a-downmix` used to flag a lower presentation that is the higher
  one's first channels bit for bit while any other channel carries signal.
  For 2.1 the stereo presentation is L and R as they are, which is the
  correct downmix: ITU-R BS.775 leaves the LFE out, and so do Dolby's own
  stereo downmixes. LFE channels are no longer counted as dropped. No other
  verdict changed (`docs/research/step7-layouts-and-rates.md` §5).

### 8. Details of Dolby's references worth copying

| | 7.1 reference | Atmos reference |
|---|---|---|
| Highest `max_shift` / `max_lsbs` / `max_bits` per substream | 3/20/23, 3/19/24, 4/17/24 | 4/19/23, 4/17/23, 5/18/24, 4/10/24 |
| Most blocks in a segment | 2 in every substream | 2 in every substream |
| Major sync spacing | 128 access units | 128 access units |
| Major sync contents | 35 different; only `drc_start_up_gain` changes | 32 different |
| DRC words in the directory | 571 / 565 / 568 | 563 / 562 / 562 / 562 |
| Reserved directory bit set | substream 0 only, 33,450 of 71,936 units | substream 0 only, 33,579 units |
| `peak_data_rate` | 1566 (4.698 Mbit/s) | 1961 (5.883 Mbit/s) |

The reserved bit of the substream directory (2018, §3.3.2) is set in almost
half of substream 0's entries and never elsewhere. Neither Dolby's text nor
truehdd gives it a meaning. D2 kept it and plays, and E never sets it and
plays, so the Arc does not depend on it.

Also confirmed while writing the decoder: the lossless check shifts each sample
by its matrix channel number modulo 8, and the restart header CRC runs over the
header bits with no final flush.

## What this asks of our encoder

To pass with no warning, a 7.1 stream needs:

1. Three substreams, `substream_info` 0x7C, channel ranges 0..1, 2..5, 6..7,
   sync words 0x31EA, 0x31EB, 0x31EB.
2. Real downmixes in the 2ch and 6ch presentations, each with correct
   `lossless_check` words of its own.
3. `max_lsbs`, `max_shift` and `max_bits` in every restart header that cover
   the whole restart interval, and no filter state carried across a restart.
4. The high-resolution output timing field.
5. Dolby's arrival schedule, and a `peak_data_rate` the schedule is actually
   held to.
6. At most two blocks per segment in substreams 1 and 2.

## Not covered by the checker

DRC data beyond its framing, decoding of the 16-channel (Atmos) substream,
seamless-branch and disc-format rules, DVD-Audio MLP, and the container. Run
`truehdd verify` as well for those.
