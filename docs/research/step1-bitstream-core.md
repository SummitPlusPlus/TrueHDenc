# Step 1: bitstream core, and what writing a stream taught us

2026-11-30, step 1 of `docs/ENCODER-PLAN.md`. `thdenc` now writes complete
TrueHD streams for mono and stereo: one substream, no prediction, no entropy
coding, every check word. Measured with FFmpeg n9.1 (`ffmpeg/`), truehdd 0.6.4,
`tools/thdcheck` and `tests/harness.py`. "2018" is Dolby's high-level bitstream
description, 2018.

## 1. The stream step 1 writes

| Part | What is written | Why |
|---|---|---|
| Access unit | 40 samples at 44.1/48 kHz, 80 at 88.2/96, 160 at 176.4/192; one block per unit | 2018, §4.1. One block keeps step 1 simple; block splitting is step 2's |
| Major sync | every 128 access units, 28 bytes, `variable_rate` 1, `flags` 0, no extension | Dolby's 7.1 reference uses the same interval |
| Presentations | one substream, `substream_info` 0x14: the 6ch and 8ch presentations are declared as copies of the 2ch one | 2018, Table 15; the declaration `thdcheck` requires |
| Stereo | modifiers 0/0/0, 6ch assignment 0x01, 8ch 0x0001 (L R) | 2018, Tables 4, 5, 7, 8 and 10 |
| Mono | one channel, 2ch modifier 3 (mono), 6ch and 8ch modifiers 0, assignments 0x02 / 0x0002 (C) | 2018, Table 4 says mono. Tables 5 and 8 apply only to a presentation of exactly two channels, so the wider modifiers stay 0 and the assignments name the channel C |
| Dialogue fields | `dialnorm` 31, mix level 0, source format 0, `drc_start_up_gain` 0 | No loudness or DRC metadata is applied |
| Restart header | sync 0x31EA, with each major sync; `max_shift` 0, `max_lsbs` 24, `max_bits` 24, dither shift and seed 0, `error_protect` 0 | 2018, §3.3 and §4.7 |
| Block | header as in §2; every sample as 24 bits, `sample + 2^23` | plain coding: no filter, code book 0, 24 LSB bits |
| Segment end | pad to 16 bits, parity, CRC | 2018, §4.6 |
| Last unit | padded with zero samples to a full unit; `terminatorA`, then the count of padding samples, or `terminatorB` when there is none | 2018, §4.6.1 to §4.6.5 |
| Timing | `output_timing` = sample number of the unit (the stream starts at sample 0); `input_timing` = `output_timing` − one unit | §3 |
| `peak_data_rate` | highest `ceil(words × 256 / samples per unit)` of any unit, stamped into every major sync by `finish()` | §3 |

Input narrower than 24 bits is carried right-justified, as the plan says: a
16-bit sample is the same number in the 24-bit word, so decoders return it
unchanged and a 16-bit source decodes to itself.

Cost of the container alone, 48 kHz stereo 24-bit: a unit is 250 bytes for 240
bytes of samples, 298 with the major sync and restart header. Ten minutes of
noise: 180,270,004 bytes for 172,800,000 of PCM (4.3 % over), written in 1.07 s
on the cloud machine (about 560 times real time, one thread).

## 2. What Dolby's block headers leave unsaid after a restart

The public documents stop at the restart header, so the block header after it
was studied on Dolby's 7.1 reference (`tests/reference/sample_7.1_TrueHD.mka`)
with a debug build of `thdcheck`. A restart header puts every decoding
parameter back to its default (all eight kinds of parameter may change, block
size 8, no matrices, output shift 0, quantiser step 0, no filters, Huffman
offset 0, code book 0, 24 LSB bits). In the 1,686 blocks that follow a restart
header (562 restarts × 3 substreams), Dolby's encoder:

| Parameter | In the restart block | Elsewhere |
|---|---|---|
| Presence flags | never resent (0 of all 44,521 block headers in the clip) | never |
| Block size | never sent: the restart block is the default 8 samples | the next block is always 32 samples, so the unit is 8 + 32 = 40 |
| Matrices | always sent | never |
| Output shift | sent in 1,133, exactly those where a shift is not 0 | never |
| Quantiser step | sent in 1,659, exactly those where a step is not 0 (steps 1 to 4 occur) | 6 times |
| Channel parameters | sent for every channel, and no channel has a filter (0 of 4,496) | sent 61,714 times, absent 73,098 |

So Dolby states a parameter after a restart only when it differs from the
default, and codes the first 8 samples of a restart interval with no
prediction. Step 1 follows the first rule: it leaves the presence flags,
matrices, output shift and quantiser step unsaid and sends each channel's
coding parameters (no filter, offset 0, code book 0, 24 LSB bits). It differs
on block size: it sends 40 (80, 160) and puts the whole unit in one block,
which every decoder accepts.

Other facts from the same dump, for later steps:

- Matrices and output shift change only at restart headers. Step 3's
  matrices can be constant over a restart interval, as Dolby's are.
- Dolby's dither seeds are not zero and differ per substream and restart
  (0x13996D, 0x551052, 0x7F987B in the first unit). We write 0; a seed only
  matters once a matrix uses noise channels (step 3).
- Dolby's `max_lsbs` and `max_bits` are tight (14 and 19 in the first restart
  of substream 0), not the format's limits. Step 2 has to compute them.
- Dolby's first `output_timing` is 64512 at stream position 2,882,560 samples
  (72,064 units = 563 × 128), consistent with counting samples from 0 at the
  start of the title.
- Dolby's dialogue fields on this title: dialnorm 2ch 37 with mix level 41,
  6ch 31/36, 8ch 31/35, `drc_start_up_gain` −4.

## 3. Why one unit of delay is Dolby's schedule here

`thdcheck` tests the schedule found in the strict-checker note:

```
input_timing[n] = min( output_time[n] − one unit,
                       input_timing[n+1] − ceil(words[n] × 256 / peak_data_rate) )
```

Step 1 sets `input_timing[n] = output_time[n] − one unit` for every unit. Then
`input_timing[n+1] − input_timing[n]` is one unit, and the rule holds exactly
when `ceil(words[n] × 256 / peak) ≤ samples per unit` for every unit, which is
`peak ≥ ceil(words[n] × 256 / samples per unit)`. The encoder declares the
smallest such peak: the largest unit's rate. The placeholder is therefore not
an exception to Dolby's schedule but the instance of it in which the FIFO
never has to smooth anything, and `thdcheck` reports all units on schedule
with the peak reached (3,599 of 3,599 in a 3 s stream, 719,999 of 719,999 in
ten minutes) and neither `timing.dee-schedule` nor `timing.peak-mismatch`.

It is a placeholder all the same. With compression the units differ in size
and a peak equal to the largest unit's rate wastes what the FIFO is for;
step 6 computes the schedule backwards and chooses the peak.

Because the peak is only known at the end, `finish()` seeks back and rewrites
`peak_data_rate` and the CRC in every major sync (their size is fixed), which
is the two-phase design of the plan. The sink must therefore be seekable.

**Open for step 6: the last unit.** Dolby's rule gives the last unit no
arrival constraint (2018, §2.7 counts rate between units), and `thdcheck`
leaves it out of the peak. truehdd applies the declared peak to it as well and
warns `block.duration_exceeds_latency` if `ceil(words × 256 / peak)` exceeds
its delay. Step 1 therefore counts every unit in the peak. When the last unit
carries a major sync and is the largest unit of the stream, `thdcheck` then
says `timing.peak-mismatch` (declared peak never reached before the last
unit). Seen once, mono 96 kHz with 10,241 samples; it is one of the two
warnings the step 1 gate allows. The clean answer for step 6 is to give the
last unit the delay its own size needs: `input_timing[last] = output_time[last]
− max(one unit, ceil(words[last] × 256 / peak))`.

## 4. Check words

All three CRCs are the same computation: a shift register that takes the
message bits in at the low end and is reduced by the polynomial, with no
final flush of zeros. `thdenc/src/check.rs` has one routine for it.

| Check | Polynomial | Start | Covers |
|---|---|---|---|
| Major sync CRC | 0x1002D | 0 | the 26 bytes before it; stored high byte first |
| Restart header CRC | 0x11D | 0 | every header bit before it, wherever the header starts in the byte |
| Substream CRC | 0x163 | 0xA2 | the segment up to the parity byte |

The major sync routine is tested on the first major sync of Dolby's 7.1
reference. The parity byte is the XOR of the segment's bytes and 0xA9; the
access unit's check nibble covers the four header bytes and the substream
directory, not the major sync (2018, §4.1). The lossless check of a restart
interval is the XOR of `(sample & 0xFFFFFF) << (channel & 7)`, folded to 8
bits, and is carried by the *next* restart header; the first header carries 0.

### High-resolution output timing

One bit of every restart header carries, serially, the upper 16 bits of the
32-bit sample number. Dolby's text calls the bit reserved; the format comes
from truehdd (`truehd/src/utils/timing.rs`) and `thdcheck` follows it. From
the writer's side:

- five 0 bits before the first field and between fields;
- a field is a 1, the value's binary digits without leading zeros (most
  significant first), with a 1 stuffed in after every run of four 0 digits,
  and a closing 1;
- the value is the upper half of the sample number of the access unit that
  carries the field's opening bit.

The value 0 is "1 1" and takes 7 restart headers with its gap; a 16-bit value
takes at most 26. `thdenc` writes one field after another. A test runs all
65,536 values through a decoder written from the reader's rules.

## 5. Gate result

Run locally with the harness (the same runs are in CI on the pull request):
64 cases from the `core` and `stress` sets (mono and stereo; 16 and 24 bit;
sine, square, sweep, noise, silence, burst, full scale; 1, 39, 41 and 5,127
samples) and 10 new cases at 44.1, 88.2, 96, 176.4 and 192 kHz.

| Check | Result |
|---|---|
| `thdcheck` | PASS on 74 of 74, no warning of any kind |
| FFmpeg decodes to the source | 74 of 74, sample for sample |
| truehdd decodes to the source | 74 of 74; on 6 it appends the end-of-stream padding (§6) |
| All presentations agree in FFmpeg, truehdd and `thdcheck` | 74 of 74 |
| `truehdd verify` | conformant with no diagnostic on 74 of 74 |
| MAT packing (FFmpeg `spdif`) | clean on 74 of 74 |

`tests/gate.py` now decides this from the harness results and fails CI if a
mono or stereo case of `thdenc` misses any line. The crate's own tests
(`encoder/thdenc/tests/conformance.rs`) check every rate, layout and bit
depth, awkward lengths and a stream long enough to wrap `output_timing` and
move the high-resolution field, with `thdcheck` used as a library.

System FFmpeg 6.1.1 decodes the streams bit for bit too, and reports the mono
stream as mono.

## 6. What the work found in the tools

- **truehdd keeps end-of-stream padding when the last access unit has a
  restart header.** It stores the terminator's `zero_samples` before it
  processes the unit's blocks, and processing a restart header resets the
  substream state, including that count (`process/decode.rs`,
  `structs/restart_header.rs`, release 0.6.4). So 1, 39 and 5,127 sample
  streams decode with 39, 1 and 33 extra zero samples. Step 0 saw the same
  with hz-mlp and subwoofa streams; it is truehdd's behaviour, not the
  streams'. FFmpeg and `thdcheck` drop the padding. The samples before it are
  identical, and `tests/gate.py` accepts exactly this case. Worth reporting
  to truehdd.
- **`thdcheck` warned about the timing field on very short streams.** The
  five 0 bits before the first field are legal, so a stream with five or fewer
  restart headers can have the bit at 0 in all of them. The rule
  `restart.hires-output-timing` now says "not written" only from the sixth
  header on (`hires::never_written`, with a test).
- **FFmpeg's own encoder is not a model for mono and stereo.** Its stereo
  stream writes modifiers 1/1/1, its mono 3/3/3; `truehdd verify` cannot parse
  its stereo stream and `thdcheck` fails it (`huff_lsbs` 25, sample range).
- **truehdd's limits for step 2:** a coded sample wider than 29 bits is fatal,
  and a residual must fit 24 bits.

## 7. Carried into the next steps

- Step 2: split the unit as Dolby does (an 8-sample block with no prediction
  after a restart header, then 32), compute `max_lsbs` and `max_bits`, send a
  parameter only when it changes.
- Step 3: matrices and output shift once per restart interval; non-zero
  dither seeds if a matrix uses noise.
- Step 6: the backward schedule, the choice of peak, and the last unit (§3).
- The library interface is `thdenc::{Config, Encoder, Progress, CancelHandle,
  Summary, Layout, Error}`; see the crate documentation. Cancel is checked,
  finished units are handed to the sink and progress is reported once per
  restart interval (128 units, about 0.1 s).
