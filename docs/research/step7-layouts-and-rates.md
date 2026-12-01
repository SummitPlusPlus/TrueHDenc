# Step 7: every layout from mono to 7.1, sample rates, hardening

2026-12-01, step 7 of `docs/ENCODER-PLAN.md` (phase D). `thdenc` now writes
every layout from mono to 7.1 that TrueHD's channel tables describe and a
film or music source has. Everything else is refused with a message. The
library interface is frozen (`encoder/INTERFACE.md`).

## 1. Which layouts, and why these

The 6ch presentation can hold any mix of L/R, C, LFE and Ls/Rs (Dolby 2018,
Table 7). The 8ch presentation adds 9 more groups (Table 10): Tfl/Tfr,
Lsc/Rsc, Lb/Rb, Cb, Tc, Lsd/Rsd, Lw/Rw, Tfc and LFE2. "Describable" therefore
covers hundreds of combinations. The ones that matter are the ones a source
in `docs/CONVERSIONS.md` decodes to, named the way FFmpeg and WAVE files name
them, because the app gets its layout from FFmpeg.

| Layout | Input (WAVE order) | Stream order | 6ch / 8ch assignment | Substreams | Downmixes |
|---|---|---|---|---|---|
| mono | C | C | 0x02 / 0x02 | 1 | none |
| stereo | L R | L R | 0x01 / 0x01 | 1 | none |
| 2.1 | L R LFE | L R LFE | 0x05 / 0x05 | 2 (0x3C) | stereo = L R |
| 3.0 | L R C | L R C | 0x03 / 0x03 | 2 | stereo |
| 3.1 | L R C LFE | the same | 0x07 / 0x07 | 2 | stereo |
| 4.0 (FFmpeg's "4.0", LCRS) | L R C Cs | L R C Cs | 0x03 / 0x83 | 3 (0x7C) | 3.0, stereo |
| 4.1 (FFmpeg's "4.1") | L R C LFE Cs | the same | 0x07 / 0x87 | 3 | 3.1, stereo |
| quad | L R Ls Rs | the same | 0x09 / 0x09 | 2 | stereo |
| quad + LFE | L R LFE Ls Rs | the same | 0x0D / 0x0D | 2 | stereo |
| 5.0 | L R C Ls Rs | the same | 0x0B / 0x0B | 2 | stereo |
| 5.1 | L R C LFE Ls Rs | the same | 0x0F / 0x0F | 2 | stereo |
| 6.0 | L R C Cs Ls Rs | L R C Ls Rs Cs | 0x0B / 0x8B | 3 | 5.0, stereo |
| 6.1 (DTS-ES) | L R C LFE Cs Ls Rs | L R C LFE Ls Rs Cs | 0x0F / 0x8F | 3 | 5.1, stereo |
| 7.0 | L R C Lb Rb Ls Rs | L R C Ls Rs Lb Rb | 0x0B / 0x4B | 3 | 5.0, stereo |
| 7.1 | L R C LFE Lb Rb Ls Rs | L R C LFE Ls Rs Lb Rb | 0x0F / 0x4F | 3 | 5.1, stereo |

- A source with the back pair as its only surround pair (FFmpeg's "5.1",
  "quad", "5.0") is the same layout: TrueHD's Ls/Rs takes it, and the WAVE
  order is the same. FFmpeg's "hexagonal" (L R C Lb Rb Cs) and "6.1(back)"
  (L R C LFE Lb Rb Cs) are 6.0 and 6.1 too, but their order differs. The
  library refuses those masks and the CLI reorders them. The app asks
  FFmpeg for the side-pair layout instead.
- 4.0 and 4.1 use three substreams, because Table 7 has no place for the back
  centre. The 6ch presentation is the 3.0 or 3.1 with the back centre folded
  into left and right, and the 8ch presentation adds Cs in substream 2. This
  is the only way the tables allow a 6ch decoder a real downmix of LCRS.
- Modifiers: "Mono" for mono (Table 4). Otherwise 0, "not indicated",
  except that the 5.x downmix of 7.0 and 7.1 is "not Surround EX encoded"
  (Table 6), as in Dolby's 7.1. The back centre in both surrounds of the 5.x
  downmix of 6.x is close to Surround EX encoding, but it was not made by it,
  so the 6ch modifier stays 0.

**Refused** (`Error::UnsupportedChannelMask`; the message names the channels
and lists the supported layouts). This covers every mask with a wide pair,
a front-centre pair (7.1(wide)), heights, top channels, surround-direct
channels or a second LFE. It also covers a back centre without left and
right, a back centre beside the back pair (only through the CLI's reordering),
mono with LFE, and any layout with no channel mask other than 1, 2, 6 or 8
channels. None of the sources in the conversion table decodes to these
layouts. Each would need a downmix of our own that no Dolby stream shows
us, and the Arc's behaviour with Lw/Rw or Lsc/Rsc is unknown. DTS:X still
gives the 7.1 bed only. A DTS-HD MA 7.1 track with wides or front heights
is rare on disc. If one turns up, the app offers FLAC for it, and a
layout can be added later without changing the interface.

## 2. The downmixes

Every layout of three channels or more follows the two patterns of steps 3
and 4 (`fold.rs`, `Plan::of`). The two front channels are stored as their
stereo sums, `L + k·C + k·Ls (+ k·Lb or + k·kc·Cs)`, with k = 181/256. In a
three-substream layout each surround of the middle downmix is stored as its
sum too (`Ls + Lb`, or `Ls + kc·Cs`). The last substream's matrices undo it
all, and the lower presentations scale the sums by their gains.

| Layout | Stereo: Lo = G · (…) | G | dB | Middle downmix (gain 1/2) | 2ch / 6ch mix level |
|---|---|---|---|---|---|
| 2.1 | L | 1 | 0 | | 35 / 35 |
| 3.0, 3.1 | L + k C | 9597/16384 | 4.65 | | 40 / 35 |
| quad, quad + LFE | L + k Ls | 9597/16384 | 4.65 | | 40 / 35 |
| 4.0, 4.1 | L + k C + kc Cs | 6754/16384 | 7.70 | (L + kc Cs), (R + kc Cs), C (, LFE) | 43 / 41 |
| 5.0, 5.1 | L + k C + k Ls | 6786/16384 | 7.66 | | 43 / 35 |
| 6.0, 6.1 | L + k C + k Ls + k·kc Cs | 5606/16384 | 9.32 | L, R, C (, LFE), (Ls + kc Cs), (Rs + kc Cs) | 44 / 41 |
| 7.0, 7.1 | L + k C + k Ls + k Lb | 5249/16384 | 9.89 | L, R, C (, LFE), (Ls + Lb), (Rs + Rb) | 45 / 41 |

G is the largest gain at which no input can overload (`G · (1 + Σ weights) <
1`), computed by `Plan::of`. The mix levels are 105 dB plus each downmix's
gain, rounded, as in step 6 §6. The values for 5.1 and 7.1 have not changed.

**The weight of the back centre.** kc = 11776/16384 = 23/32 (0.7188,
−2.87 dB). The first choice was 11520/16384 (0.7031, −3.06 dB), a multiple
of 256, which makes `k · kc` a whole coefficient (8145). But a sum that has
to be stored at a quarter (two bypassed LSBs; loud 24-bit audio) halves
every weight in its first restoring matrix (`Sum::restoring`). With 8145
that halving rounds, and the loudest 6.0 and 6.1 stereo downmixes came out
176 steps of 24 bits off the documented one, with the middle downmix 256 off.
The fold test over every layout found this. A multiple of 512 makes
`k · kc` = 8326 even. 11776 is the nearest such value to 0.7071, and
every downmix is back within 3.5 input steps. `plans_match_the_layouts` now
checks that every weight of every plan is even.

## 3. Sample rates and bit depths

44.1, 48, 88.2, 96, 176.4 and 192 kHz, 16 to 24 bits (any depth in between,
not only 16, 20 and 24), for every layout up to six channels. Layouts of
more than six channels (6.1, 7.0, 7.1) go up to 96 kHz, the Blu-ray limit
(`docs/research/truehd-atmos-survey.md`). Above it they get
`SampleRateTooHighForLayout` ("6.1 at 192000 Hz is not supported (TrueHD
carries 6.1, 7.0 and 7.1 up to 96000 Hz)"). Other rates and depths get
`UnsupportedSampleRate` and `UnsupportedBitDepth` as before.

## 4. Hardening

- **Every layout in the Rust tests** (`tests/conformance.rs`). All of them
  run through every rate it exists at and through 16, 20 and 24 bits, at
  awkward lengths, with stress signals, predictable signals, squares, alike
  channels, restart intervals cut off, and refusals. `thdcheck` must say
  PASS with no warning and decode the input bit for bit, and each
  presentation's channels and check words are verified.
- **Random round trips** (`random_configurations_come_back`): 120 seeded
  draws of layout, rate, bit depth from 16 to 24, signal, level, length up to
  three restart intervals, IIR, decorrelation, threads 1 to 4, and the input
  cut into random `write` calls.
- **Soak** (`soak`, ignored by default): the same with inputs up to a minute
  long, a new seed every run, for `THDENC_SOAK_SECONDS`. CI runs it for 30
  minutes with "Run workflow" and soak=true (or long=true).
- **Interface** (`tests/interface.rs`, `encoder/INTERFACE.md`): every public
  item is used with its type spelled out. `DecoderBuffer` became
  `#[non_exhaustive]` like the other result types. `Layout` gained `ALL`,
  `name`, `channel_mask` and `from_channel_mask`, and `Error` gained
  `UnsupportedChannelMask`.
- **Refused input leaves the encoder usable**: a `write` refused with
  `PartialFrame` or `SampleOutOfRange` takes nothing, and the next call goes
  on. This was already the behaviour; it is now documented and tested. Any
  other error still ends the stream (`Aborted` afterwards).
- **Unchanged output**: mono, stereo, 5.1 and 7.1 are byte for byte the
  streams of step 6. 68 files of the stress and lengths sets were compared
  with the step 6 build.

## 5. `thdcheck`: a downmix may leave out the LFE

The 2.1 stream's stereo presentation is left and right exactly as they are,
which is the correct downmix: ITU-R BS.775 leaves the LFE out, and so do
Dolby's own stereo downmixes of 5.1 and 7.1. `fold.not-a-downmix` used to
call this "the 2-channel presentation is channels L R of the 3-channel one,
bit for bit, while LFE carry signal". It now ignores LFE channels when it
asks whether a lower presentation drops channels with signal. Both Dolby
references and every earlier verdict are unchanged, because their lower
presentations are real folds. The harness classifies presentations the
same way.

FFmpeg n9.1 cannot be asked for the 3.0 or 3.1 presentation of a 4.0 or
4.1 stream. Its TrueHD decoder takes `-downmix` stereo, 5.0 and 5.1 only;
for any other layout it logs "Invalid downmix layout", drops the request
and decodes everything. Upstream commit 530ca627a (2025-10, a fix for
mono and stereo masks) added that; FFmpeg 6.1 still honoured `-downmix
3.0`. The first gate run caught it as "not every decoder returned every
presentation" on all 26 4.0 and 4.1 cases, although thdcheck, truehdd and
hz-mlp decode that presentation to the same PCM. hz-mlp cannot be the third
decoder instead: its test decoder fails its own lossless checks or panics
on 16-bit and real-audio streams of every layout (a second CI run, 8 cases
short).

`patches/0001-avcodec-mlpdec-accept-any-downmix-layout-a-substream.patch`
(applied by `scripts/build-ffmpeg-linux.sh`) keeps the requested layout,
and `read_major_sync` decodes the first substream that carries it, as in
6.1. A layout that no substream carries still decodes everything. Stereo,
5.0 and 5.1 requests take the unchanged path, so no earlier result moves.
Playback is not affected either way: Plex sends the stream to the Arc
untouched. A player built on stock n9.1 that wants a 6ch downmix of 4.0
gets the four channels and must mix them itself.

## 6. Sizes

Full-scale square waves on every channel (the `jumps_are_coded_around` test
signal) cost about 13 bits a sample in each front sum, whatever the layout:
the sum of two or three squares of different periods is a staircase with a
jump every 60 to 90 samples. With few channels besides the fronts, that is
up to 47 % of the PCM (3.0 and 6.0, against 27 % for 5.1). The test's limit
for folded layouts is one half. The same holds for the quarter-scale tones of
`predictable_signals_are_compressed_and_come_back` (31 to 37 %, limit 40 %).
This is the known weak point of step 5 (`step5-size-and-speed.md` §6), not
something new to these layouts.

Real audio (the `real` set's new cuts, all from the DTS-HD MA clip, with
its left back channel standing in for a back centre), full CI run:

| Clip | Bytes | Against |
|---|---|---|
| 2.1 | 13,503,452 | 0.893 × FFmpeg's encoder |
| 3.0 | 18,726,070 | 0.953 × FFmpeg's encoder |
| 3.1 | 19,617,032 | 0.910 × FFmpeg's encoder |
| 4.0 | 24,082,984 | 0.972 × FFmpeg's encoder |
| 4.1 | 24,966,498 | 0.935 × FFmpeg's encoder |
| 5.0 | 28,848,884 | 0.949 × FFmpeg's encoder |
| 6.0 | 34,087,756 | 0.995 × hz-mlp |

Neither FFmpeg's nor hz-mlp's stream carries a downmix for these layouts,
ours carries one or two. Dolby's 7.1 reference is unchanged at 0.904 ×
Dolby's own stream.

## 7. Gate result

Met. Full corpus (`full=true`) in CI run 46641318801 on 4d61a09, every
layout from mono to 7.1 plus 7.1(wide): **682 of 682 `thdenc` cases meet
the gate**. Each supported case decodes to the source at every
presentation in FFmpeg n9.1 (with `patches/0001`, §5), truehdd and
`thdcheck`; `thdcheck` PASS with no warning; `truehdd verify` clean (11
cases at 176.4 kHz are "conformant, but on no disc format", which is
true); FFmpeg's MAT packer silent; substream count, substream_info and
channel assignment as in §1.

- Refused as intended: all 26 7.1(wide) cases; 7.1 at 176.4 and 192 kHz
  (6); noise that cannot fit 18 Mbit/s (3, as in step 6).
- Downmixes, worst case against the documented weights: stereo 0.0 (2.1),
  1.6 to 1.7 (3.0, 3.1, quad, quad + LFE), 2.24 (5.0, 5.1), 3.2 to 3.3
  (6.x, 7.x) and 3.85 (4.x) input LSBs; middle 3.0 to 3.5 input LSBs for
  every three-substream layout.
- Unchanged: Dolby's 7.1 reference 0.904 × Dolby's stream; truehdd keeps
  end-of-stream padding on the same 12 very short cases as before.
- Soak: 30 minutes of random configurations in CI (job 142559476964),
  no failure.
- Three CI runs failed before this one, none on the encoder's output: a
  harness crash on other encoders' channel labels, then FFmpeg n9.1's
  downmix limit and hz-mlp's decoder gaps (§5).

## 8. Carried into the next steps

- **Step 8 (Arc kit)**: only Dolby's 7.1 shows us how Dolby lays out three
  substreams. Whether the Arc plays our 4.0, 4.1, 6.0 or 6.1 (three
  substreams with a back centre at bit 7 of Table 10) is untested. One 6.1
  clip in the kit is worth its 15 seconds, because DTS-ES 6.1 is the most
  common of these on disc.
- **The app**: use `Layout::from_channel_mask` on the mask ffprobe reports,
  and for hexagonal and 6.1(back) sources have FFmpeg map the back pair to
  the side pair (a `channelmap` filter to 6.0 or 6.1), as the CLI reorders
  them. Show `UnsupportedChannelMask` like
  any refusal and offer FLAC. FFmpeg selects a lower presentation only
  when asked for exactly its layout (`-downmix 5.0(side)` for the middle
  downmix of 7.0 and 6.0, `3.0` for 4.0 with our patch, §5): useful if the app ever previews a downmix.
- **A later layout**: a new `Layout` variant, a row in `Layout::shape` and a
  plan in `Plan::of`, with the harness's `MIDDLE`/`LAYOUT_SHAPES` tables
  and `stream_order` in the conformance tests.
