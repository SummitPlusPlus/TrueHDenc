# Source formats and what we can convert them into

This table is the single place that says which audio tracks the project can
turn into which new tracks, and how well. **Update it in the same change as any
code, patch or build change that affects decoding or encoding.**

Last updated: 2026-11-30 (phase 1: stock FFmpeg n9.1, no encoder patch yet; E-AC-3 / AC-3 rows added with the new reference clips).

## Targets

- **FLAC**: lossless, any layout up to 7.1, 16 or 24-bit. Plex decodes it to multichannel PCM, which the Arc Ultra accepts up to 7.1.
- **TrueHD**: Dolby's lossless codec, bitstreamed by Plex to the Arc Ultra. The stock FFmpeg encoder is experimental and limited to 5.1. 7.1 is what Part 1 of the plan is building.

## Legend

| Mark | Meaning |
|---|---|
| ✅ | Works today and verified: the new track decodes to exactly the samples the source decodes to |
| ⚠️ | Works, with a caveat (see notes) |
| 🔧 | Planned: needs the patched 7.1 TrueHD encoder (not built yet) |
| ❌ | Not possible, or no point |
| ➖ | Not needed: the Arc Ultra already plays the source as-is |

## Table

| Source track | What FFmpeg decodes | → FLAC | → TrueHD | Notes |
|---|---|---|---|---|
| DTS-HD Master Audio 7.1 | 7.1, 24-bit, lossless | ✅ 7.1 / 24-bit | 🔧 7.1 | The main use case. Stock FFmpeg would silently downmix TrueHD to 5.1 (harness-verified), which is why the patch is needed |
| DTS-HD MA 5.1 | 5.1, lossless | ✅ 5.1 | ⚠️ 5.1 | No 5.1 MA clip yet (same decoder path as MA 7.1). Stock FFmpeg TrueHD 5.1 decodes bit-exactly in FFmpeg, but its stereo layer is the raw L/R channels (not a downmix), and the independent truehdd decoder disagrees on some signals (see `docs/research/phase1-findings.md`) |
| DTS-HD MA + DTS:X | the 7.1 bed only, lossless | ✅ 7.1 bed | 🔧 7.1 bed | Height/object data (the ".4") cannot be decoded by any open decoder, so it is lost. Label the new track "7.1", not "7.1.4" |
| DTS-HD High Resolution 7.1 | 7.1, lossy | ✅ 7.1 / 24-bit | 🔧 7.1 | Decode with `-flags bitexact` (fixed-point DTS decoder, 24-bit integer output); FLAC then stores exactly the decoded audio. Without it the decoder outputs float, and converting to 24-bit adds a rounding step |
| DTS 5.1 (core) | 5.1, lossy | ✅ 5.1 / 24-bit | ⚠️ 5.1 | As above: decode with `-flags bitexact`. TrueHD caveat as for DTS-HD MA 5.1 |
| Dolby TrueHD 7.1 | 7.1, 24-bit | ✅ 7.1 / 24-bit | ➖ | The Arc plays it natively; FLAC only if wanted for another player |
| Dolby TrueHD + Atmos | the 7.1 fallback layer only | ⚠️ 7.1 | ➖ | Keep the original: re-encoding loses the Atmos objects. FLAC is a bit-exact copy of the 7.1 fallback |
| Dolby Digital Plus + Atmos (E-AC-3 JOC) | the bed only (5.1 or 7.1), lossy | ❌ | ➖ | The Arc plays DD+ Atmos natively; converting would only lose the Atmos objects. Clips with both 5.1 beds (streaming style) and 7.1 beds (Blu-ray style, AC-3 core + dependent substream) decode cleanly |
| Dolby Digital Plus (E-AC-3) 5.1 / 7.1 | 5.1 or 7.1, lossy | ❌ | ➖ | The Arc plays DD+ natively (Sonos users report the app showing "Dolby Digital Plus 7.1"); no point converting |
| Dolby Digital (AC-3) 5.1 | 5.1, lossy | ❌ | ➖ | The Arc plays it natively |
| Dolby Digital Surround EX (AC-3) | 5.1; the back centre is matrixed into the surrounds | ❌ | ➖ | A 6.1 track can only be derived by matrix-decoding, which is not lossless; play the original. Flagged and unflagged clips both decode as 5.1 |

## How each mark was checked

- FLAC ✅ rows: each reference clip in `tests/reference/` was encoded with
  `ffmpeg -c:a flac -compression_level 8` (pinned n9.1 build) and decoded again.
  The 32-bit PCM of the source decode and the FLAC decode were byte-identical,
  and the FLAC kept the layout and 24-bit depth.
- TrueHD rows: `tests/harness.py` baseline (see `docs/research/`).
- (E-)AC-3 rows: the clips in `tests/reference/` decode with zero errors (FFmpeg n9.1) and were checked with `subwoofa verify` (JOC flag and complexity index, Surround EX flag). That the Arc plays them natively comes from Sonos's published format support and user reports, not from our own hardware test.
