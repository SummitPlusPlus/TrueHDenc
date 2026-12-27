# E-AC-3 7.1 and E-AC-3 JOC (DD+ Atmos): can we make them?

2026-12-16. Research only, nothing built. Asked by Chris: "investigate how we can
encode E-AC-3 7.1 and E-AC-3 JOC". Builds on `dolby-targets-per-dts-type.md` (§1,
FFmpeg's E-AC-3 encoder at our pin) and `truehd-atmos-survey.md` (Atmos, keyed
protection). Scripts used: `eac3-71-and-joc/` next to this file.

## Short answer

- **E-AC-3 7.1: yes, and the path is short.** An open FFmpeg pull request adds
  dependent-substream encoding. Applied to our pinned FFmpeg in a scratch build, it
  made a 7.1 DD+ stream from the DTS-HD MA 7.1 clip that our FFmpeg decodes as 7.1
  with 39 to 49 dB SNR on every channel at 1024 + 1024 kbit/s (§2). It still
  needs a playback check on Chris's Arc Ultra.
- **E-AC-3 JOC (DD+ Atmos): no, not worth building.** None of our sources has
  objects or heights, so JOC would only wrap the same 7.1 bed. Dolby decoders also
  check a keyed tag before they render the objects, and that key isn't public.
  Without it the Arc would most likely play only the 5.1 core, which is worse than
  plain E-AC-3 7.1 (§4). Chris's two samples show the tag in every frame (§5).

## 1. What we have today (code at `dc08ed2`)

- `scripts/ffmpeg-config.sh` enables FFmpeg's `eac3` and `ac3` encoders (app 0.2).
- FFmpeg's E-AC-3 encoder at the pin `74e4393` writes one independent substream
  only: mono to 5.1, ≤ 48 kHz, ≤ 1024 kbit/s, no AHT, SPX or enhanced coupling
  (`dolby-targets-per-dts-type.md` §1). Ticket
  [#3595](https://trac.ffmpeg.org/ticket/3595) (> 6 channels) is still open.
- The app folds 6.1 / 7.1 to 5.1 for E-AC-3: DTS through the decoder's own embedded
  downmix (`-downmix 5.1(side)`), PCM by BS.775 (`docs/CONVERSIONS.md`).
- The decoder at our pin already decodes dependent substreams (7.1 DD+ from discs
  and streaming plays as 7.1), and `spdifenc` passes a Matroska packet holding
  both frames through as one IEC 61937 burst (`libavformat/spdifenc.c`,
  `spdif_header_eac3`: six blocks per frame → repeat 1, the whole packet goes out).

## 2. How 7.1 is carried in E-AC-3, and the FFmpeg patch

**Format.** E-AC-3 above 5.1 is a 5.1 independent substream plus a dependent
substream (`strmtyp` 1) whose `chanmap` says where its channels go. A dependent
channel at a location the core already has **replaces** it. The usual 7.1: the
core carries a 5.1 downmix (back surrounds folded into the side surrounds), the
dependent substream carries Ls, Rs, Lrs, Rrs (`chanmap` 0x1A00). A 5.1 decoder
plays the core; a 7.1 decoder replaces Ls/Rs and adds the backs. This is how
Blu-ray and streaming 7.1 DD+ is built (A/52:2018 Annex E.3.8.2, as quoted in the
FFmpeg patch's documentation; reviewer HG3112 cites the same).

**FFmpeg pull request [#21668](https://code.ffmpeg.org/FFmpeg/FFmpeg/pulls/21668)**
"avcodec/eac3enc: add dependent substream encoding for multichannel layouts"
(Nomis101 / ShortKatz, opened 2026-02-06):

- New options `-dependent_substream 1` and `-dep_chanmap`. One dependent
  substream, 1 to 5 channels, no LFE, no mixing metadata in it.
- Making the 5.1 core and interleaving the frames (core 0, dependent 0, core 1,
  dependent 1, …) is left to the caller; integrated 7.1 encoding is a "planned
  follow-up" with no owner or date.
- Status 2026-12-16: **open, not merged.** James Almer (maintainer) said in
  November he would "give it another look and push it"; the author pinged on
  2026-12-09; Lynne's review is pending. No hardware test is mentioned in the PR.
- 282 lines in 5 files; applies cleanly to our pin on top of
  `patches/0001-…mlpdec…`. Patch from `https://code.ffmpeg.org/FFmpeg/FFmpeg/pulls/21668.patch`,
  head `db430724196a`, SHA-256 `1185ae70…46c8`.

**Scratch build (`/tmp`, not in the repo, nothing shipped).** Our pin + our patch +
#21668, configured with `scripts/ffmpeg-config.sh`. Source: 30 s of
`sample_7.1_DTS-HD-MA` decoded bit-exact.

1. Core: `pan=5.1(side)` with SL = 0.707 SL + 0.5 BL (and right), `-c:a eac3`.
2. Dependent: `pan=quad|FL=SL|FR=SR|BL=BL|BR=BR`, `-dependent_substream 1
   -dep_chanmap 0x1a00`.
3. `interleave.py` (40 lines) pairs the frames. Both streams have 938 frames.

Results:

- `ffprobe` (our pin and Ubuntu's FFmpeg 6.1.1) reads it as E-AC-3 **7.1**; FFmpeg
  stream-copies it into Matroska and decodes it with no warning.
- `ec3scan.py`: 938 independent frames (acmod 7, LFE on) + 938 dependent frames
  (acmod 6 = four channels, no LFE).
- Decoded against the source PCM (256-sample delay removed), SNR per channel and
  the worst 1-second window:

| Core + dependent (kbit/s) | Total | FL / FR / FC / LFE | BL / BR (dependent) | SL / SR (dependent) | Worst 1 s |
|---|---|---|---|---|---|
| 640 + 384 | 1024 | 27.6 / 29.1 / 30.9 / 32.9 | 22.0 / 21.0 | 23.2 / 22.9 | 17.1 dB (BR) |
| 768 + 640 | 1408 | 32.0 / 33.5 / 35.2 / 37.3 | 34.4 / 33.5 | 35.4 / 35.3 | 25.6 dB (FL) |
| 1024 + 1024 | 2048 | 38.8 / 41.7 / 42.6 / 45.8 | 47.3 / 47.7 | 48.2 / 49.2 | 29.5 dB (FL) |

For comparison, app 0.2's 5.1 E-AC-3 at 1024 kbit/s measured 35.7 dB worst second
on the DTS 5.1 clip. Every channel lands where it belongs (SNR would collapse on a
swap). This is FFmpeg's decoder only: no Dolby decoder has seen these streams.

**Known risks.**

- Hardware swapping side and back pairs: on doom9 (t=177346, 2022-09) an OPPO
  UDP-203 swapped side and rear channels on several E-AC-3 7.1 encodes. An Arc check
  needs a channel-identification clip, not only film audio.
- Bitrate: Blu-ray caps DD+ at 1.7 Mbit/s; 1024 + 640 (1.66 Mbit/s) stays under
  it, 1024 + 1024 doesn't. Whether the Arc minds is unknown.
- The PR's code can change before it merges. We'd carry it as
  `patches/0002-…` and drop it once the pin includes it.
- mkvmerge (the app's muxer) wasn't run here (not installed in this session). It
  reads disc 7.1 DD+ (core + dependent) every day, but our stream must be checked
  with the pinned mkvmerge in the build.

**Other ways to 7.1 that we looked at.**

| Route | What it is | Verdict |
|---|---|---|
| [md71](https://github.com/HG3112/md71) (HG3112, LGPL-2.1) | Windows tool: FFmpeg core + its own `ffmpeg_eac371` for the dependent stream + a muxer. "In test phase" | Same idea as #21668 by the same reviewer; #21668 is the version heading upstream |
| Our own clean-room E-AC-3 encoder in Rust (like `thdenc`) | Full encoder with coupling, SPX, AHT, dependent substreams | Dropped 2026-12-27 (§8): improving FFmpeg's encoder by patches gets the same result without starting over |
| [ICL Forge / AC3Forge](https://github.com/iainchesworthlabs/ac3forge) (C++23, GPL-3) | Clean-room AC-3 / E-AC-3 / JOC / AC-4, 0.x betas, tested on an Onkyo AVR | GPL-3 would force the app under GPL; unstable API |
| [JOCForge](https://github.com/chyinan/JOCForge) (Rust, Apache-2.0) | E-AC-3 JOC from ADM or speaker PCM; "Flat 7.1 … experimental" | Early; no hardware report |
| Dolby Encoding Engine, MainConcept DD+ SDK, Plex's EasyAudioEncoder | Licensed encoders | Not redistributable in a free portable zip |
| Windows Media Foundation | Microsoft's Dolby encoder MFT is AC-3 stereo only; the DD+ MFT is a decoder | No |

## 3. Licensing, patents, specs

- **Licence:** #21668 is LGPL like the rest of our FFmpeg build; nothing changes in
  the zip's notices beyond the new patch file.
- **Patents (E-AC-3):** AC-3's last patents expired 2017-03-20 (widely reported).
  For E-AC-3, Phoronix (January 2026) reports the last US patent, US7516064, with
  an adjusted expiry of 2026-01-30, hedged as "might now be expired" and without a
  statement from Dolby. App 0.2 already ships FFmpeg's E-AC-3 encoder, so 7.1 adds
  no new kind of exposure. Not legal advice.
- **Patents (JOC):** JOC dates from 2015-2016 (ETSI TS 103 420 V1.1.1, 2016-07).
  We found no specific JOC patent number; patents from that era would run into the
  2030s. Unverified.
- **Specs, free from ETSI:** TS 102 366 V1.4.1 (2017-09; Annex E = E-AC-3, Annex H =
  EMDF) and TS 103 420 V1.2.1 (2018-10; OAMD, JOC, QMF). ATSC A/52:2018 (free from
  ATSC) covers the same format. **etsi.org is blocked in this cloud environment**, so neither PDF was read
  here; the facts above come from the FFmpeg code, the PR's documentation and
  the projects listed. Ask Chris to allow `www.etsi.org` or upload the two PDFs to
  `research/` before any encoder work.

## 4. JOC (Dolby Atmos in DD+)

What JOC is (TS 103 420; AES paper "Joint Object Coding", e-lib 18285): a normal
5.1 (or 7.1) E-AC-3 downmix, plus per-frame side information that lets the
decoder rebuild up to 16 objects from it, plus object metadata (OAMD) saying where
each object goes. Both ride in an EMDF container.

Why we shouldn't build it:

1. **No objects in our sources.** DTS:X decodes only to its 7.1 bed; TrueHD Atmos
   and DD+ Atmos already play on the Arc as they are and the app offers nothing for
   them (`docs/CONVERSIONS.md`). JOC from a 7.1 bed would carry eight channels as
   static "objects": no height, nothing the Arc couldn't get from plain 7.1. It
   would only turn on the Atmos badge.
2. **Keyed protection.** ICL Forge: "Dolby's decoder requires a keyed authenticity
   tag before it reconstructs the objects of an E-AC-3 Atmos stream" and without it
   "plays its 5.1 bed". raress96/dolby-atmos-encoder: "it does not engage Atmos on
   Dolby-certified hardware — playback falls back to Dolby Surround", and TS 102 366
   leaves the protection "implementation dependent". The Arc's decoder is Dolby's,
   so a JOC stream of ours would most likely play as its 5.1 core: worse than E-AC-3
   7.1. Getting past it would mean recovering Dolby's key, which we won't do.
3. **Core quality.** raress96 also found FFmpeg's E-AC-3 core rejected even with
   genuine Dolby metadata (their words: FFmpeg "does no channel coupling"; more
   exactly, FFmpeg has coupling but switches it off on its own at high bitrates,
   see §8); JOC expects a core coded with coupling.

## 5. Chris's DD+ Atmos samples (2026-12-16)

Two excerpts of the same streaming title (German, mkvmerge 84 mux): 10.6 s and
25.8 s. Kept in the project files under `samples/dd-plus-atmos-chris/`, not in git.

| File | SHA-256 |
|---|---|
| `eac3_JOC_5.1_768k_10s.mkv` | `762dca2f…cf4d6` |
| `eac3_JOC_5.1_768k_26s.mkv` | `965d026c…8f32` |

What `ec3scan.py` finds (same in both):

- Every frame is one **independent 5.1 substream** at 768 kbit/s (3,072 bytes,
  bsid 16, LFE on). No dependent substream: the Atmos rendering rides entirely on a
  5.1 core. FFmpeg reports "Dolby Digital Plus + Dolby Atmos", 5.1(side); it
  decodes the bed with 0 errors.
- Every frame carries one **EMDF container** (version 0, key_id 0) with payloads
  id 11 (OAMD, 67 bytes), id 14 (JOC, about 157 to 167 bytes, so about 40 kbit/s of
  the 768), and two small ones (ids 1 and 2, 2 to 3 bytes; meaning not looked up,
  the spec isn't reachable here). Payload ids 11 = OAMD and 14 = JOC as named by
  raress96's README; unconfirmed against the spec.
- Every container ends in **`emdf_protection` with a 32-bit primary and an 8-bit
  secondary field**: the keyed tag of §4, present in every frame. (Other "hits"
  in the scan are random 0x5838 patterns inside audio data that fail to parse.)

So the real thing is: a 5.1 core with about 5 % of its bits spent on object data,
signed per frame. A copy we made could reproduce everything but the signature.

## 6. Playback on Chris's chain

- Sonos lists Dolby Digital Plus for Arc Ultra over ARC and eARC. Sonos community
  users report the app showing "Dolby Digital Plus 7.1" for 7.1 DD+ on Arc and Arc
  Ultra (search snippets only: `en.community.sonos.com` is blocked here).
- Plex shows 7.1 DD+ as "EAC3 5.1" in its own UI (Plex forum thread 731773):
  cosmetic.
- FFmpeg's `spdifenc` (also in Plex's FFmpeg fork, which is the same code family)
  sends core + dependent frames together, so passthrough should work; not tested.
- **Still open:** app 0.2's DD+ 5.1 Arc check (`app-020-arc-check/`) hasn't been
  run yet, so even FFmpeg-made DD+ 5.1 isn't confirmed on his chain.

## 7. Plan proposal (waits for Chris's GO)

**Step 1, Arc check kit for E-AC-3 7.1** (a zip Chris runs himself; Opus 5.5,
medium effort, about 1 hour). Patched FFmpeg built on CI, clips made from our
reference clips (nothing from his discs):

1. Speaker identification 7.1 (each channel says its name), so a side/back swap is
   heard at once.
2. The DTS-HD MA 7.1 clip as E-AC-3 7.1 at 1024 + 640 (1.66 Mbit/s, under Blu-ray's
   cap) and at 1024 + 1024 (2.05 Mbit/s).
3. Control: the same clip as TrueHD 7.1 from `thdenc` (known to play).

The result sheet asks what the Sonos app shows and whether each speaker is right.
It can go out together with the pending 0.2 kit.

**Step 2, app 0.4: "E-AC-3 7.1"** (after a passing kit; Opus 5.5, high effort,
about 3 to 4 hours plus CI):

- `patches/0002`: PR #21668 (dropped when FFmpeg merges it and we move the pin).
- Engine: encode core and dependent from one decode, interleave in `app-core`
  (Rust, frame-checked), mux with mkvmerge. Core = the disc's own 5.1 downmix
  for DTS (`-downmix 5.1(side)`, as today), BS.775 fold for PCM. Same sound check
  as 0.2, per channel over all eight channels.
- Offer it for 7.1 sources (and 6.1 via `chanmap` Cs, if Chris wants it). Which
  one is recommended for lossy HRA 7.1 (TrueHD 7.1 today, at 2.7 × the size) is
  Chris's call; the bitrate comes from the kit.
- `docs/CONVERSIONS.md`: DD+ column gains 7.1 cells.

**Not proposed: DD+ Atmos (JOC).** No objects to carry, and Dolby's keyed tag means
the Arc would play only the 5.1 core (§4). Revisit only if a source with real
objects becomes decodable and the protection question changes.

**State-of-the-art option:** improve FFmpeg's encoder with our own patches
(§8), not a new encoder from scratch (Chris, 2026-12-27).

**Cheaper option (labeled as such):** wait for #21668 to merge upstream, then
move the pin; no patch of our own. Same build effort later, but the date depends
on FFmpeg's review.

## 8. Improving FFmpeg's encoder instead of writing our own (2026-12-27)

Chris asked (2026-12-27): why start from scratch, when we can take FFmpeg's encoder
and improve it? Agreed: `thdenc` was written from scratch because FFmpeg's TrueHD
encoder got the substream layout wrong at the root (`truehd-atmos-survey.md`); its
E-AC-3 encoder has a sound base (MDCT, exponents, bit allocation, frame packing,
4,000 lines in `ac3enc*.c` / `eac3enc.c`) and lacks tools, which patches can add.
They'd live in `patches/` as LGPL C like the rest of the build, and could go
upstream.

What it lacks, read in the code at our pin `74e4393`:

| Gap | Where | Effect | Patch |
|---|---|---|---|
| No block switching: every block is a long block | `ac3enc.c` ~1722: `blksw` always written 0 for AC-3; the E-AC-3 frame never signals short blocks | Pre-echo on sharp transients (drums, gunshots), the classic weakness of this encoder | Transient detector + 256-sample short transform. Largest audible gain |
| Only one substream | `eac3enc.c`: "stream type = independent", substream id 0 | No 6.1 / 7.1 | PR #21668 (standalone dependent stream), then our own follow-up: 7.1 in, core + dependent out of one encoder, as Almer asked on the PR |
| Coupling off at our bitrates | `ac3enc.c` `set_bandwidth`: `ac3_coupling_start_tab` gives < 0 at high rates, then `cpl_enabled = 0` in auto mode | None at 1024 kbit/s (coupling saves bits at low rates and costs accuracy) | Leave as is for our rates |
| No AHT, SPX or enhanced coupling | `eac3enc.c`: "aht enabled = no", "spx enabled = no" | These help at low bitrates (streaming 256 to 640 kbit/s) | Low value for us at 1024+ |

What "our knowledge" covers and what it doesn't: from `thdenc` we know the
bitstream discipline (frame budgets, strict checking, Arc kits). Lossy encoding is
judged by ear, so SNR (§2) is not enough to show that a change is better. Each
patch needs an objective perceptual measure (for example ViSQOL or PEAQ; which
one is free to use was not checked yet) plus Chris listening on his chain.

Proposed order (each waits for GO): (1) the Arc kit of §7, (2) app 0.4 with
#21668, (3) block switching, (4) integrated 7.1. JOC stays out for the reasons in §4
whatever encoder we use.

## 9. Step 1 built: the Arc check kit (2026-12-27)

Chris's GO 2026-12-27 ("Arc kit first"; scope: E-AC-3 7.1, no JOC). Kit in the
project files, `eac3-71-arc-check/` (zip, result sheet, `checks.json`; not in git:
excerpts of Chris's discs). Built by `scripts/make-arc-check-eac371.py` with our pin +
`patches/0001` + PR #21668 (`EXTRA_PATCHES=… scripts/build-ffmpeg-linux.sh`, patch
SHA-256 `1185ae70…46c8`, head `db430724196a`, unchanged since §2), packed by
`tools/arc-monitor/make-kit.sh`.

| # | Clip | Why |
|---|---|---|
| 1 | DD+ 7.1 from a disc (`sample_7.1_EAC3_DDPlus_384k`, Dolby's encode), untouched | Does the chain play DD+ 7.1 at all? |
| 2 | TrueHD 7.1 by `thdenc`, DTS-HD MA excerpt | Chain control (played in Arc test 3) |
| 3 | Our DD+ 7.1 speaker test, 1024 + 640 | Every channel on its speaker; a core-only player puts Lrs/Rrs on Ls/Rs |
| 4 | Our DD+ 7.1 film, 1024 + 640 (1.66 Mbit/s) | Under Blu-ray's DD+ cap |
| 5 | Our DD+ 7.1 film, 1024 + 1024 (2.05 Mbit/s) | Over the cap |
| 6 | Clip 4 with the dependent coded 3/1 like Dolby's | Tells whether acmod matters if 4 fails and 1 plays |

New findings while building it:

- **Dolby's encoder codes the dependent substream as acmod 5 (3/1), FFmpeg's PR as
  acmod 6 (2/2)**, both with chanmap 0x1a00 and 6 blocks (disc clip: 1876 + 1876
  frames). Both are legal: the chanmap places the channels. PR #21668 can write the
  3/1 form too (`pan=4.0|FL=SL|FC=SR|FR=BL|BC=BR`). FFmpeg decodes both to the same
  PCM; clip 6 asks the Arc.
- **The disc's 5.1 downmix is turned down 2 dB** (`-downmix 5.1(side)` on the MA
  clip: every channel × 0.794, surrounds 0.596 × (Ls + Lrs), residual < 2·10⁻⁴). As a
  core under a 7.1 dependent that would play the fronts 2 dB below the surrounds, so
  the kit undoes the gain (fronts equal the 7.1's, surrounds 0.75 × (Ls + Lrs), peak
  0.86 on this clip). App 0.4 must do the same and handle a core that would clip.
- Checks of every DD+ 7.1 clip (FFmpeg only): the pinned mkvmerge 102.0 (Linux
  AppImage of the app's version) muxed the kit, reads E-AC-3, 8 channels, and stores
  each frame pair as one block (1024 + 640: 1876 blocks of 6656 bytes = 4096 + 2560); FFmpeg decodes the MKV track as 7.1 with
  each channel closest to its own source channel; 1024 + 640: 35 to 42 dB per
  channel, worst second 29.2 dB; 1024 + 1024: surrounds 47 to 48 dB, worst second
  29.8 dB (FL, the core's); the core alone matches the 5.1 downmix (41 dB); the
  speaker test's bursts stand at least 107 dB above every other channel; FFmpeg's
  spdif packer (mpv's passthrough path) writes no warning and its output read back
  decodes to the same 7.1 PCM, so both substreams reach the HDMI burst.
- Ubuntu's mkvmerge 82.0 gives the same result.
