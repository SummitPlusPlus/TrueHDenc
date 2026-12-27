# Source formats and what we can convert them into

This table is the single place that says which audio tracks the project can
turn into which new tracks, and how well. **Update it in the same change as any
code, patch or build change that affects decoding or encoding.**

Last updated: 2026-12-27 (phase 1: stock FFmpeg n9.1, no encoder patch yet; E-AC-3 / AC-3 rows added; TrueHD Atmos, DD+ Atmos and AC-3 added as future targets; strict checker added, no mark changed; encoder step 0: `thdenc` skeleton and stricter harness, no mark changed; encoder step 1: `thdenc` writes mono and stereo TrueHD without compression, no mark changed; encoder step 2: `thdenc` compresses mono and stereo losslessly, no mark changed; encoder step 3: `thdenc` writes 5.1 with a real stereo downmix, no mark changed; encoder step 4: `thdenc` writes 7.1 in three substreams with real 5.1 and stereo downmixes, no mark changed until the Arc has played it; 2026-12-01, encoder step 5: `thdenc` streams are smaller and are encoded on several cores, no mark changed; encoder step 6: Dolby's arrival schedule and decoder buffers, loud high-rate audio no longer refused unless it exceeds 18 Mbit/s for good, no mark changed; encoder step 7: `thdenc` writes every layout from mono to 7.1 that a source has, row for the other layouts added, first FFmpeg patch (TrueHD decoder: `-downmix` accepts any layout a substream carries), no existing mark changed; encoder step 8: `thdenc.exe` for Windows x64, byte for byte the Linux build's streams, and the Arc test 3 kit, no mark changed until Chris has played the kit; Arc test 3 passed 2026-12-01: TrueHD 7.1 and 5.1 with `thdenc` become ✅, the other layouts ⚠️; app step A1: the app's window, file list and drag and drop, no conversion yet, no mark changed; app step A2: our FFmpeg for Windows decodes every reference clip to the Linux build's PCM, the Linux build's configure list is widened, and the app writes with the official mkvmerge, no mark changed; app step A3: the app's conversion engine `app-core` makes every ✅ and ⚠️ cell of the FLAC and TrueHD columns, bit for bit, and writes the new file with mkvmerge; row for FLAC and PCM sources added; no mark changed; 2026-12-02, app step B2: the app's window offers each new track as this table says (Add TrueHD now on for 6.1 too, Add FLAC and Add TrueHD off for AC-3, DD+ and DD+ Atmos with the reason as tooltip), and the engine reads files with cover art, which it refused before (engine test `cover_art_attachment`); no mark changed; app step B3: the app's queue converts files from the window (Start, Stop, Retry failed), checked on CI by converting the test film through the app with the shipped Windows tools (new TrueHD and FLAC tracks, bit-for-bit check in its log), and the engine can replace an existing destination once the new file is checked (engine test `replace_keeps_the_old_file_until_the_new_one_is_checked`); no mark changed; app step C1: first release `app-v0.1.0`, the portable zip runs on a new standard Windows account in CI and converts the test film there with only its own tools; no mark changed; 2026-12-03, app 0.1.1: the check after writing no longer stops files whose tracks carry only the legacy language code (FFmpeg-made MKVs), engine test `legacy_language_tags_only`; no mark changed; 2026-12-05, plan for leaving the original track out and size note on DTS 5.1 core, no mark changed; 2026-12-06, plan for a Dolby target per kind of DTS: DD+ (E-AC-3) column and rows for DTS-ES, DTS 96/24, DTS Express and DTS-HD HRA 5.1 added, all ⏳ or from the existing paths, no existing mark changed; corrected: Chris's chain plays no DTS; TrueHD planned as the suggested target for PCM, no mark changed; app 0.2: our FFmpeg build encodes E-AC-3 and AC-3, the app makes both for every DTS and PCM source (✅ where a real clip passed the sound check, ⚠️ elsewhere), 32-bit and float PCM become 24-bit TrueHD (⚠️), and Dolby TrueHD sources no longer offer FLAC (the soundbar plays them as they are); 2026-12-14, app 0.3: Remove leaves any audio track out of the new file with nothing added (see "Removing a track" below), no mark changed; 2026-12-27, Arc check kit for E-AC-3 7.1 built with a test FFmpeg (our build + FFmpeg PR #21668, not the app's), FFmpeg decodes its streams as 7.1, no mark changed until Chris has played it and app 0.4 exists).

## Targets

- **FLAC**: lossless, any layout up to 7.1, 16 or 24-bit. Plex decodes it to multichannel PCM, which the Arc Ultra accepts up to 7.1.
- **TrueHD**: Dolby's lossless codec, bitstreamed by Plex to the Arc Ultra. The stock FFmpeg encoder is experimental and limited to 5.1; 7.1 is what Part 1 of the plan is building.
- **DD+ (E-AC-3)** (app 0.2, `docs/research/dolby-targets-per-dts-type.md`): Dolby Digital Plus from FFmpeg's encoder, 5.1 at most (no 6.1 / 7.1 in FFmpeg), 48 kHz at most, 640 to 1024 kbit/s (the smallest of 640, 768 and 1024 that is at least the source's bitrate; 1024 for lossless sources; 640 for stereo and mono). The recommended target for lossy DTS. 6.1 and 7.1 DTS are made from the DTS decoder's own 5.1 downmix (`-downmix 5.1(side)`), 6.1 and 7.1 PCM folded to 5.1 by the app (ITU-R BS.775, −4.65 dB so it can't clip); DTS 96/24 from its 48 kHz core; other rates above 48 kHz resampled to 48 kHz.
- **TrueHD Atmos** (future): TrueHD with an Atmos object presentation (4th substream).
- **DD+ Atmos** (future): E-AC-3 with Joint Object Coding. Researched 2026-12-16 (`docs/research/eac3-71-and-joc.md`): not proposed, our sources carry no objects and Dolby decoders check a keyed tag before rendering them. E-AC-3 7.1 (core + dependent substream) is possible with an open FFmpeg patch; no mark changed.
- **AC-3** (app 0.2): Dolby Digital from FFmpeg's encoder at 640 kbit/s (448 for stereo and mono), made the same way as E-AC-3. Offered for older receivers; never recommended.

## Legend

| Mark | Meaning |
|---|---|
| ✅ | Works today and verified: the new track decodes to exactly the samples the source decodes to. In the DD+ (E-AC-3) and AC-3 columns (lossy): the app makes it and it passed the sound check on a real clip (every second ≥ 10 dB SNR below 8 kHz, same channels, delay under 1 ms; measured 29 to 50 dB) |
| ⚠️ | Works, with a caveat (see notes) |
| 🔧 | In progress: needs the 7.1 TrueHD encoder (Part 1) |
| ⏳ | Not supported yet: wanted for the future, no work started |
| ➖ | Same format as the source: keep the original track |
| ❌ | Not worth it: only loses quality or objects compared to the original |

## Table

| Source track | What FFmpeg decodes | → FLAC | → TrueHD | → DD+ (E-AC-3) | → TrueHD Atmos | → DD+ Atmos | → AC-3 | Notes |
|---|---|---|---|---|---|---|---|---|
| DTS-HD Master Audio 7.1 | 7.1, 24-bit, lossless | ✅ 7.1 / 24-bit | ✅ 7.1, recommended | ✅ 5.1 | ⏳ | ⏳ | ✅ 5.1 | The main use case. Our encoder `thdenc` writes it (three substreams with real 5.1 and stereo downmixes); the Arc Ultra plays it as Dolby TrueHD 7.1 (Arc test 3, 2026-12-01). The app's engine `app-core` makes both new tracks (step A3). Stock FFmpeg would silently downmix TrueHD to 5.1. AC-3 is 5.1 at most, so 7.1 sources need a downmix |
| DTS-HD MA 5.1 | 5.1, lossless | ✅ 5.1 | ✅ 5.1, recommended | ⚠️ 5.1 | ⏳ | ⏳ | ⚠️ 5.1 | With `thdenc` (two substreams with a real stereo downmix; played as Dolby TrueHD 5.1 in Arc test 3). No 5.1 MA clip yet (same decoder path as MA 7.1). Stock FFmpeg TrueHD 5.1, which `thdenc` replaces, decodes bit-exactly in FFmpeg, but its stereo layer is the raw L/R channels (not a downmix), and the independent truehdd decoder disagrees on some signals (see `docs/research/phase1-findings.md`) |
| DTS-HD MA + DTS:X | the 7.1 bed only, lossless | ✅ 7.1 bed | ✅ 7.1 bed, recommended | ✅ 5.1 | ⏳ | ⏳ | ✅ 5.1 | Height/object data cannot be decoded by any open decoder, so it is lost. Label the new track "7.1", not "7.1.4"; an Atmos target could only carry the 7.1 bed |
| DTS-HD High Resolution 7.1 | 7.1, lossy | ✅ 7.1 / 24-bit | ✅ 7.1, recommended | ✅ 5.1 | ⏳ | ⏳ | ✅ 5.1 | Decode with `-flags bitexact` (fixed-point DTS decoder, 24-bit integer output); FLAC then stores exactly the decoded audio. Without it the decoder outputs float, and converting to 24-bit adds a rounding step. Suggested target: TrueHD 7.1 (only it keeps 7.1); E-AC-3 5.1 from the disc's own embedded 5.1 downmix (`-downmix 5.1(side)`, peak −1.0 dBFS on our clip) is the smaller choice |
| DTS 5.1 (core) | 5.1, lossy | ✅ 5.1 / 24-bit | ✅ 5.1 | ✅ 5.1, recommended | ⏳ | ⏳ | ✅ 5.1 | As above: decode with `-flags bitexact`. TrueHD with `thdenc`, as for DTS-HD MA 5.1. Chris's chain plays no DTS at all, so it needs a Dolby copy; a lossless one sounds the same as this lossy core and is about 2.7 times its size (measured 2026-12-05, `docs/research/drop-original-track.md`). Suggested target: E-AC-3 5.1 at 1024 kbit/s, 0.68 × the original (`docs/research/dolby-targets-per-dts-type.md`) |
| DTS-ES Discrete 6.1 (profile `DTS-ES`) | 6.1, lossy (back centre from the XCh extension) | ⚠️ 6.1 / 24-bit | ⚠️ 6.1 | ⚠️ 5.1, recommended | ⏳ | ⏳ | ⚠️ 5.1 | E-AC-3 5.1 from the disc's own 5.1 downmix (the DTS core); TrueHD 6.1 keeps the discrete back centre at about 2.7 × the size. From FFmpeg's code; no ES clip yet. DTS-ES Matrix has no extension, reads as `DTS` and is the DTS 5.1 row (`docs/research/dolby-targets-per-dts-type.md`) |
| DTS 96/24 (profile `DTS 96/24`) | 5.1 at 96 kHz, lossy | ⚠️ 5.1 / 96 kHz | ⚠️ 5.1 / 96 kHz | ⚠️ 5.1 / 48 kHz, recommended | ⏳ | ⏳ | ⚠️ 5.1 / 48 kHz | E-AC-3 carries 48 kHz at most: the 48 kHz core is decoded (`-core_only 1`), no resampling. No 96/24 clip yet |
| DTS Express (profile `DTS Express`) | usually 2.0, lossy, low bitrate | ⚠️ that layout | ⚠️ that layout | ⚠️ that layout, recommended | ⏳ | ⏳ | ⚠️ that layout | Commentary tracks. No Express clip yet |
| DTS-HD HRA 5.1 | 5.1, lossy | ⚠️ 5.1 / 24-bit | ⚠️ 5.1 | ⚠️ 5.1, recommended | ⏳ | ⏳ | ⚠️ 5.1 | Same decoder path as the HRA 7.1 clip, but no HRA 5.1 clip yet; lossy 5.1, so TrueHD gains nothing but size |
| DTS-HD MA / DTS / PCM in another layout: 2.1, 3.0, 3.1, 4.0 (L C R S), 4.1, quad, quad + LFE, 5.0, 6.0, 6.1 (DTS-ES), 7.0 | that layout, lossless or lossy | ⚠️ that layout | ⚠️ that layout | ⚠️ ≤ 5.1 (6.0, 6.1, 7.0 folded to 5.0 / 5.1) | ⏳ | ⏳ | ⚠️ ≤ 5.1 | `thdenc` writes all of them with a real stereo downmix, and 6.0, 6.1, 7.0, 4.0 and 4.1 with a 5.x or 3.x downmix too (`docs/research/step7-layouts-and-rates.md`). The app's engine converts each of them bit for bit (step A3; hexagonal and 6.1(back) are reordered to the side pair). Of these, only 6.1 has been played on the Arc (shown as Dolby TrueHD 6.1, Arc test 3); the others are checker-clean and lossless but unplayed. No real clip in these layouts yet; the harness cuts them from the 7.1 clips. FLAC carries any layout, but no clip in these layouts has been checked. Layouts with wides, front-centre pairs or heights (7.1(wide)) are refused with a message; FLAC is the fallback for them |
| FLAC or PCM, mono to 7.1 | that layout, lossless | ✅ PCM / ➖ FLAC | ✅ 5.1 and 7.1, ⚠️ other layouts; recommended | ⚠️ PCM, ≤ 5.1 (6.1 / 7.1 folded to 5.1) (❌ FLAC) | ⏳ | ⏳ | ⚠️ PCM, as E-AC-3 (❌ FLAC) | Lossless sources. Checked by the app's engine (step A3) with generated FLAC and PCM tracks in MKV: every layout of the row above plus mono, stereo, 5.1 and 7.1, 16 and 24-bit, 44.1 to 192 kHz (7.1 up to 96 kHz). PCM in Matroska has no channel mask, so 6 and 8 channels are taken as 5.1 and 7.1. Recommended target for PCM: TrueHD (same samples, bitstreamed so the player can't alter it, and smaller; `docs/research/dolby-targets-per-dts-type.md`). E-AC-3 and AC-3 of PCM are ⚠️: they pass the sound check on generated PCM (7.1 folded, 5.1, 96 kHz stereo resampled; 54 to 62 dB), no disc clip has PCM |
| PCM 32-bit integer or float, mono to 7.1 | that layout, 32-bit | ❌ (FLAC stores 24 bits at most) | ⚠️ 24-bit, recommended | ⚠️ as for PCM | ⏳ | ⏳ | ⚠️ as for PCM | TrueHD stores 24 bits at most, so the app rounds each sample to the nearest 24-bit step (Chris 2026-12-06: 24-bit TrueHD is the best option); samples at full scale are clipped and counted in the log. The check compares the new track with exactly the rounded samples the encoder got. Verified with generated 32-bit and float 5.1 in MKV (engine test `pcm_32_bit_and_float_to_truehd_24_bit`: every sample within half a 24-bit step of the source). No disc clip |
| Dolby TrueHD 7.1 | 7.1, 24-bit | ❌ (decodes bit for bit, not offered) | ➖ | ❌ | ⏳ | ⏳ | ❌ | The Arc plays it natively, so the app offers no new track for it since app 0.2 (0.1 offered FLAC; the soundbar plays the TrueHD as it is) |
| Dolby TrueHD + Atmos | the 7.1 fallback layer only | ❌ (7.1 fallback only, not offered) | ❌ | ❌ | ➖ | ⏳ | ❌ | Not offered since app 0.2: the Arc plays it as it is. FLAC would be a bit-exact copy of the 7.1 fallback, without the Atmos objects. TrueHD Atmos → DD+ Atmos would need the Atmos objects decoded, which FFmpeg cannot do |
| Dolby Digital Plus + Atmos (E-AC-3 JOC) | the bed only (5.1 or 7.1), lossy | ❌ | ❌ | ❌ | ⏳ | ➖ | ⏳ 5.1 | The Arc plays DD+ Atmos natively, so the app offers no new track for it (Chris, 2026-12-01). Clips with 5.1 beds (streaming style) and 7.1 beds (Blu-ray style, AC-3 core + dependent substream) decode cleanly |
| Dolby Digital Plus (E-AC-3) 5.1 / 7.1 | 5.1 or 7.1, lossy | ❌ | ❌ | ➖ | ⏳ | ⏳ | ⏳ 5.1 | The Arc plays DD+ natively, so the app offers no new track for it (Sonos users report the app showing "Dolby Digital Plus 7.1") |
| Dolby Digital (AC-3) 5.1 | 5.1, lossy | ❌ | ❌ | ❌ | ⏳ | ⏳ | ➖ | The Arc plays it natively; the app offers no new track for it |
| Dolby Digital Surround EX (AC-3) | 5.1; the back centre is matrixed into the surrounds | ❌ | ❌ | ❌ | ⏳ | ⏳ | ➖ | A 6.1 track can only be derived by matrix-decoding, which is not lossless. Flagged and unflagged clips both decode as 5.1 |

Encoding a lossy source (DTS, DD+, AC-3) into another lossy format (DD+, DD+ Atmos, AC-3) stacks two lossy generations. The DD+ (E-AC-3) column for lossy DTS is the exception that is recommended: Chris's chain plays no DTS, and for lossy DTS a DD+ copy at 1024 kbit/s is smaller than the original, where a lossless copy is 2.7 times larger (plan 2026-12-05, `docs/research/dolby-targets-per-dts-type.md`). The other lossy cells are ⏳ because they are wanted, not because they are recommended.

"Recommended": the format the app lists first in the track's format list and marks "(Recommended)" (app 0.2, `docs/research/add-or-replace.md`). For DTS-HD MA, DTS:X, HRA 6.1 / 7.1, 44.1 kHz DTS and PCM it is TrueHD; for every other DTS it is E-AC-3. E-AC-3 and AC-3 are offered for every DTS and PCM source, lossless ones too (Chris 2026-12-06: E-AC-3 always selectable), never recommended for lossless ones; FLAC is offered wherever it can hold the audio and never recommended. FLAC sources keep their 0.1 offer (TrueHD only). Nothing is added until Add or Replace is clicked. The full list of DTS and PCM variants and the target for each is in `docs/research/dolby-targets-per-dts-type.md` §6.

## Removing a track (app 0.3)

Any audio track, whatever its format (every row of the table, Dolby tracks
included), can be removed: the new file is the source without it, nothing is
encoded. Not offered on a track that already has new tracks (Replace does
that) or on the last audio track left. Removing changes no cell of the table.
Checked by the engine test `remove_leaves_a_track_out_with_nothing_added`: the
new file has exactly the source's tracks minus the removed one, in order,
each kept track unchanged (codec, language, name, flags, default flag,
channels, rate; the check after writing) and identical packet by packet (copy
check); the default can only go once another track is the default, and a
plan that removes every audio track is refused. `docs/research/remove-track.md`.

## How each mark was checked

- FLAC ✅ rows: each reference clip in `tests/reference/` was encoded with
  `ffmpeg -c:a flac -compression_level 8` (pinned n9.1 build) and decoded again.
  The 32-bit PCM of the source decode and the FLAC decode were byte-identical,
  and the FLAC kept the layout and 24-bit depth.
- TrueHD rows: `tests/harness.py` baseline (see `docs/research/`).
- TrueHD ⚠️ 5.1: the strict checker `tools/thdcheck` rates stock FFmpeg 5.1
  TrueHD as PASS WITH WARNINGS (no error; the stereo layer is not a downmix, the
  high-resolution timing field is not written, the declared peak rate is never
  reached), and the Arc Ultra plays it as Dolby TrueHD 5.1 (Arc test 2, clip E).
- TrueHD 🔧 7.1: becomes ✅ only when our encoder's output gets PASS from
  `tools/thdcheck`, is lossless in the harness and plays on the Arc.
- Our encoder `thdenc` after step 1 of `docs/ENCODER-PLAN.md`: mono and stereo
  only, stored without compression (about 4 % larger than the PCM). All 74
  mono and stereo harness cases get PASS from `thdcheck` with no warning,
  decode to the source in FFmpeg, truehdd and `thdcheck`, and pass
  `truehdd verify` with no diagnostic (`docs/research/step1-bitstream-core.md`).
  No row of the table is a mono or stereo source and the app does not call
  `thdenc` yet, so no mark changes. Not yet played on the Arc.
- `thdenc` after step 2: still mono and stereo only, now compressed (FIR and
  IIR prediction, Huffman codes). All 81 mono and stereo harness cases,
  seven of them real audio cut from the reference clips, get PASS from
  `thdcheck` with no warning, decode to the source in FFmpeg, truehdd and
  `thdcheck`, and pass `truehdd verify` with no diagnostic. On the real audio
  the streams are 7.8 % smaller than FFmpeg's encoder writes and 1.3 % smaller
  than hz-mlp's (`docs/research/step2-lossless-coding.md`). No mark changes,
  for the same reasons. Not yet played on the Arc.
- `thdenc` after step 3: mono, stereo and 5.1. A 5.1 stream has two
  substreams, and the first one is a real stereo downmix (the ITU-R BS.775
  downmix at −7.7 dB, so it cannot overload), which stock FFmpeg's 5.1
  streams lack. 59 of 61 5.1 harness cases are written, four of them real
  5.1 cut from the reference clips; the other two are 24-bit noise at 176.4
  and 192 kHz, which is above 18 Mbit/s and has to be refused. All 59 decode
  to the source at 6 channels in FFmpeg, truehdd and `thdcheck`, their stereo
  presentation is the same PCM in all three and within 2.24 LSBs of the
  documented downmix, `thdcheck` says PASS with no warning, `truehdd verify`
  has no diagnostic and FFmpeg packs them into MAT without a warning
  (`docs/research/step3-surround-fold.md`). The ⚠️ 5.1 marks stay: they
  describe what the app can do today, the app does not call `thdenc` yet,
  and our 5.1 has not been played on the Arc. Loud 24-bit 5.1 at 176.4 and
  192 kHz can still be refused until step 6 (same note, §4).
- `thdenc` after step 4: mono, stereo, 5.1 and 7.1 (7.1 up to 96 kHz). A 7.1
  stream is laid out like Dolby's own: three substreams, `substream_info`
  0x7C, a stereo downmix in the first, a 5.1 downmix in the first two, and
  the eight channels bit for bit in all three. The input is taken in the
  order FFmpeg decodes DTS-HD MA to (back pair before side pair). Verified on the whole 7.1 test corpus (52 encoded cases, 3 of them real
  clips): eight channels bit for bit in FFmpeg n9.1, truehdd and `thdcheck`;
  the 5.1 and stereo downmixes identical in all three and within 2.5 and
  1.96 LSBs of the documented downmix; `thdcheck` PASS with no warning
  (`docs/research/step4-seven-one.md`). 7.1 above 96 kHz is refused (on no
  disc format); very loud 24-bit 7.1 at 88.2 and 96 kHz can be refused until
  step 6.
  The 🔧 7.1 marks stay until the Arc has played our 7.1: the clips for that
  check are in the project files under `arc-check-step4/`, and the app does
  not call `thdenc` yet. DTS:X still yields the 7.1 bed only.
- `thdenc` after step 5: the same layouts and sample rates, smaller and
  faster. Channels are predicted from each other inside the downmix
  structure, and restart intervals are encoded on several cores with the
  same bytes for any number of threads. On the PCM of Dolby's own 7.1
  reference our stream with both downmixes is 0.904 × the size of Dolby's;
  on real audio every mono, stereo and 5.1 stream is smaller than FFmpeg's
  and hz-mlp's. The 7.1 of a DTS-HD MA clip is 2.6 % smaller than hz-mlp's
  7.1 (which has no downmix), the Dolby reference and the DTS:X bed 1.9 %
  and 3.2 % larger. A minute of 7.1 at 48 kHz takes 5.0 to 5.7 s on four
  cores. Verified on the whole local corpus (196 encoded cases in mono,
  stereo, 5.1 and 7.1, 14 of them real clips): `thdcheck` PASS with no
  warning and bit for bit in FFmpeg n9.1; and with `tests/harness.py` and
  `tests/gate.py` on every 5.1 and 7.1 case (121 of 121: all three decoders
  agree on every presentation, the stereo downmixes are within 3.2 and the
  5.1 downmix within 3.0 input steps of the documented ones;
  `docs/research/step5-size-and-speed.md`). What
  can be decoded or encoded did not change, so no mark changes; the 🔧 7.1
  marks still wait for the Arc and for the app to call `thdenc`.
- `thdenc` after step 6: every access unit arrives as Dolby's encoder would
  send it, with the lowest peak rate that keeps the decoder's delay within
  75 ms and each decoder's buffer within its size. Loud 24-bit 7.1 at 88.2
  and 96 kHz and 5.1 at 176.4 and 192 kHz are no longer refused for one
  large access unit: only audio that needs more than 18 Mbit/s for longer
  than the buffer can carry is refused (full-scale noise, never real
  audio), with a message saying so. Mix levels in the metadata as Dolby
  writes them; dialogue levels stay at "no level change"; still no DRC.
  Verified with `thdcheck` (PASS with no warning, every unit on Dolby's
  schedule), `truehdd verify` (silent) and FFmpeg's MAT packer (no warning)
  on the corpus and on a two-hour 7.1 stream made of the real clips
  (`scripts/long-stream.sh`), which FFmpeg also decodes bit for bit
  (`docs/research/step6-timing-and-buffers.md`). The 🔧 7.1 marks still
  wait for the Arc and for the app to call `thdenc`.
- `thdenc` after step 7: every layout from mono to 7.1 that a source has (the
  new row above), each with a real stereo downmix. 6.0, 6.1, 7.0, 4.0 and
  4.1 use three substreams like Dolby's 7.1, with a 5.1, 5.0, 3.1 or 3.0
  downmix for 6-channel decoders. More than six channels go up to 96 kHz, as
  on Blu-ray. Every other channel layout is refused with a message that names
  its channels. Mono, stereo, 5.1 and 7.1 are byte for byte the streams of
  step 6. Verified in the Rust tests (every layout at every rate and at 16, 20
  and 24 bits, 120 random configurations, a 30-minute soak in CI: `thdcheck`
  PASS with no warning and bit for bit) and on the whole harness corpus with
  FFmpeg n9.1, truehdd and `thdcheck` (`docs/research/step7-layouts-and-rates.md`
  §7). FFmpeg is now built with `patches/0001`, so `-downmix` also selects
  the 3.0 and 3.1 presentation of 4.0 and 4.1 (stock n9.1 takes stereo, 5.0
  and 5.1 only). The patch changes no decoded sample: every other request
  decodes as before, checked on the same corpus. The new row is 🔧 until the app calls `thdenc` and the Arc has played
  a clip with three substreams and a back centre (6.1).
- `thdenc` after step 8: built for Windows x64 by CI (`thdenc-windows-x64`
  zip, with `thdcheck.exe`). On every pull request the Windows build encodes
  the quick corpus (230 files: stress, real audio, awkward lengths, every
  layout) on one thread and on all, and must write the same bytes as the
  Linux build (`scripts/same-bytes.py`); the full corpus with full=true.
  New option `--max-delay` (library: `Config::max_fifo_delay_ms`), which
  only changes the arrival times and the peak rate; the default streams are
  unchanged. The Arc test 3 kit (`docs/research/arc-test-3/RESULT-SHEET.md`)
  has our 7.1, 5.1 and 6.1 with speaker pictures, the DTS-HD MA film at 72 ms
  and at 18 ms of decoder delay, the loud film, and ten minutes of every 7.1
  source; each clip gets PASS from `thdcheck`, decodes to its source in FFmpeg
  n9.1 and packs into MAT without a warning. 🔧 stays until Chris has played it.
- Arc test 3 (Chris, 2026-12-01, `docs/research/arc-test-3/`): every clip
  played. The soundbar reported Dolby TrueHD 7.1 for our 7.1 clips, 5.1 for
  our 5.1 and 6.1 for our 6.1, and held Dolby TrueHD 7.1 without a gap for
  the whole ten-minute clip; 72 ms and 18 ms of decoder delay both play.
  With the checks above, this meets the ✅ rule for TrueHD 7.1 and 5.1 from
  `thdenc`. The app still has to call it.
- App step A2 (2026-12-01, `docs/research/a2-windows-tools.md`): the app's
  `ffmpeg.exe` / `ffprobe.exe` are our own build (pinned commit + `patches/`,
  mingw-w64, static, LGPL only) and share their configure options with the
  Linux build (`scripts/ffmpeg-config.sh`, now every demuxer, parser and
  bitstream filter, plus the AC-3 fixed-point, big-endian, Blu-ray and DVD
  PCM decoders and zlib). On a Windows runner every reference clip and the
  test film decode to exactly the Linux build's PCM (MD5, by default and with
  `-flags bitexact`) and read to the same packets; the same from long and
  non-ASCII paths. Nothing that decodes changed, so no mark changes. The
  app writes its files with the official `mkvmerge.exe` (MKVToolNix 102.0,
  pinned); on Windows it adds a FLAC track bit for bit and keeps every
  other stream's packets, flags, languages, chapters and attachments.
- (E-)AC-3 rows: the clips in `tests/reference/` decode with zero errors (FFmpeg n9.1) and were checked with `subwoofa verify` (JOC flag and complexity index, Surround EX flag). That the Arc plays them natively comes from Sonos's published format support and user reports, not from our own hardware test.
- App step A1 (2026-12-01, `docs/research/app-a1-skeleton.md`): `DTS2TrueHD.exe`
  opens MKV files (drag and drop from Explorer, Add files…, Add folder…) and
  lists them, but doesn't read their tracks or convert anything yet; Start
  stays greyed out until the engine (step A3). No mark changes.
- App step A3 (2026-12-01, `docs/research/app-engine.md`): the conversion
  engine `app-core` (FFmpeg n9.1 decodes, `thdenc` and FFmpeg's FLAC encoder
  encode, mkvmerge writes the new file) was run on every reference clip in
  `tests/reference/` and on generated FLAC and PCM sources in every layout
  of the table (`app-core/tests/engine.rs`). Each new track offered by a ✅ or
  ⚠️ cell decodes from the new file to exactly the source track's PCM (FFmpeg's
  md5 muxer); the ❌ and ➖ cells are not offered; 7.1(wide) and 7.1 above
  96 kHz are refused for TrueHD with a message. Every other track of a
  test film with Dolby Vision, PGS, attachments and IETF language tags is
  copied packet for packet. No mark changed: the marks already described
  what `thdenc` and FFmpeg do; the app's window (phase 2) still has to show it.
- App step B3 (2026-12-02, `docs/research/app-b3-queue.md`): Start in the
  window runs the engine on each Ready file in list order. CI's "App
  (Windows)" job adds both new tracks to its film-like test file through the
  app's own queue with the bundled `ffmpeg.exe`, `ffprobe.exe` and
  `mkvmerge.exe`, then checks with ffprobe that the new file has the TrueHD
  and FLAC tracks and that the job's log reports the bit-for-bit check. No
  mark changed: the queue only runs what the engine already did (step A3).
- App step C1 (2026-12-02, `docs/research/app-c1-release.md`): the release
  zip `DTS2TrueHD-0.1.0-windows-x64.zip`. CI unpacks it into a folder of its
  own and runs it as a new standard Windows account, with a PATH of
  Windows' folders only: the app finds `ffmpeg.exe`, `ffprobe.exe` and
  `mkvmerge.exe` in its `tools` folder, adds TrueHD 7.1 to the test film and
  its log reports the bit-for-bit check. Every program in the zip needs only
  DLLs that come with Windows or ship next to it. No mark changed: the zip
  carries the same engine and tools as step B3. The real-movie Arc test
  (`docs/APP-PLAN.md` section 5.3) is still to come.
- App 0.1.1 (2026-12-03, `docs/research/app-engine.md` §3): Chris's first
  real files (DTS-HD MA 5.1 MKVs made by another muxer, legacy language
  codes only) were refused by 0.1.0's check after writing, because mkvmerge
  adds a BCP 47 tag to each copied track. The check now accepts the tag
  mkvmerge adds and still requires the language itself to be unchanged.
  Verified by the engine test `legacy_language_tags_only`: an FFmpeg-made
  copy of the fixture (eng / ger / und, no BCP 47 tags) gets a TrueHD track
  with the app's default settings (bit-for-bit check of the new track); it
  failed with 0.1.0's exact message before the fix (with FFmpeg n9.1 and
  mkvmerge 82 on Linux, and the shipped Windows tools on CI). No mark changed: what decodes and
  encodes is the same, only files of this kind no longer stop.
- App 0.2 (2026-12-06, `docs/research/app-020-add-or-replace.md`): our
  FFmpeg build enables the `eac3` and `ac3` encoders and muxers
  (`scripts/ffmpeg-config.sh`). The engine makes E-AC-3 and AC-3 copies and
  checks each one twice: the stored packets in the new file have the MD5 of
  the encoder's own output (nothing changed them on the way into the file),
  and a sound check decodes the new track and compares it, second by second,
  with the same source PCM the encoder got (SNR of every second with sound
  at least 10 dB below 8 kHz, LFE below 120 Hz; no silent or swapped
  channel; delay under 1 ms; length within one 1536-sample frame). On the
  real clips (engine test `every_source_row_gives_its_new_tracks`) the worst
  second was 40.2 to 45.9 dB for E-AC-3 at 1024 kbit/s and 28.8 to 33.1 dB
  for AC-3 at 640 kbit/s (DTS-HD MA 7.1, DTS:X, HRA 7.1 through the DTS
  decoder's own 5.1 downmix, DTS 5.1 as it is), delay 0 ms; generated PCM
  7.1 (folded), 5.1 and 96 kHz stereo (resampled) passed at 54 to 62 dB
  (`pcm_to_eac3_and_ac3`). The lossless cells still decode bit for bit from
  the same file. DTS-ES, 96/24, Express and HRA 5.1 are ⚠️: same code
  paths, no real clip of them. The DD+ cells are not yet played on the Arc:
  the Arc check kit `app-020-arc-check` in the project files has E-AC-3 at
  640, 768 and 1024 kbit/s. Replace (the source track left out) is checked
  by `replace_leaves_the_source_out_and_checks_the_copy`.
