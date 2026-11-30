# TrueHD and Atmos research survey

> Snapshot of the living document [TrueHD and Atmos research survey](https://claude.ai/artifact/P6ifGnJWJM9gCVkcVqwFGS), taken 2026-11-30 (doc revision 14). The online document is kept up to date as our understanding improves; refresh this file whenever it changes. Raw measurements and scripts are in [truehd-survey/](truehd-survey/). Phase 1 results are in [phase1-findings.md](phase1-findings.md).


## Summary

Both Arc test clips declare a presentation layout that Dolby's own spec does not allow for 7.1, and that is the strongest explanation found for the silence. Their major sync carries `substream_info` 0x3C, a value both encoders copied from FFmpeg's 5.1 encoder. Dolby's spec defines 0x3C as "the 8-channel presentation is a copy of the 6-channel presentation carried in substreams 0 and 1". The open-source decoders ignore this field; Dolby's spec says it is what tells a decoder which substreams to decode.

- **Clip A (harlettizer, 2 substreams)** declares a 6-channel presentation that is really an 8-channel substream. No legal `substream_info` value can describe 7.1 in two substreams: every non-copy 8-channel option in Dolby's table includes substream 2. So a Dolby-conformant 7.1 stream needs at least three substreams.
- **Clip B (subwoofa, 3 substreams)** declares that its third substream belongs to no presentation. A Dolby decoder following the header would decode at most 5.1 from it. B also has decoding errors in the open decoder (phase 1), so B's silence may have two causes.
- **Ruled out by the spec:** dialogue normalisation 0 (the spec reads 0 as -31 LKFS, so no level change), the constant 40-sample `input_timing` schedule (legal under the declared peak rate) and the restart sync words (all within Dolby's permitted table).

**Confirmed on hardware, 2026-11-30 (Arc test 2, [arc-test-2.md](arc-test-2.md)):** Dolby's own 7.1 stream with only `substream_info` changed to 0x3C is silent on the Arc Ultra, which then reports TrueHD with no layout; clip B with 0x7C plays as TrueHD 7.1 (with dropouts from its decode faults). Before that test this was a hypothesis grounded in the spec and in measurements of the actual clips. The cheapest confirmation is a set of header-only patched clips plus Dolby's own 7.1 reference as a control (last section). For phase 2 it means: always write Dolby's 3-substream layout with `substream_info` 0x7C, as Dolby's reference does.

## What Dolby's own documents say

Two public Dolby documents now pin down most of the stream header rules; neither covers the coding algorithm itself. Sources: [Dolby TrueHD (MLP) high-level bitstream description, 7 Feb 2018](https://developer.dolby.com/globalassets/technology/dolby-truehd/dolbytruehdhighlevelbitstreamdescription.pdf) (offline now; copy from the Internet Archive, uploaded by Chris) and [Dolby TrueHD (MLP) bitstreams within the ISO base media file format, 2019](https://developer.dolby.com/technology/dolby-audio/dolby-truehd) (uploaded by Chris).

| Rule | What the spec says | Where |
|---|---|---|
| Presentation map | `substream_info` "indicates which substream or substreams carry the 2, 6 and 8-channel presentations". Bits 3-2 = 00 and bits 6-4 = 000 are illegal. 8-ch values 001, 010, 011 are copies of a lower presentation; only 100-111 carry an 8-ch presentation, and all of them use substream 2. | 2018 §4.2.9, Tables 14-15 |
| Decoder use | "specifies which substreams should be decoded by the Dolby TrueHD decoder to reproduce the two-, six-, or eight-channel presentation" | 2019 §3.1 |
| Restart sync word per substream | ss0: 0x31EA; ss1: 0x31EA or 0x31EB; ss2: 0x31EB; ss3: 0x31EC | 2018 Table 20 |
| Blocks per substream segment | at most 4 under 0x31EA, at most 2 under 0x31EB/0x31EC | 2018 §4.6.1 |
| Major sync spacing | every 8 to 128 access units; the first two units may both carry one | 2018 §2.5, §5.1 |
| Peak rate | `rate = size[n] / (input_timing[n+1] - input_timing[n])` must not exceed 18 Mbit/s; `peak_data_rate` = the maximum over the whole stream, in 1/16 bit per sample period | 2018 §2.7, §4.2.6 |
| FIFO | access unit enters the FIFO at `input_timing`, one frame leaves at `output_timing` (restart header); minimum decoder FIFO 120,000 bytes | 2018 §2.7, §4.7.2 |
| Channel assignment fields | 6-ch assignment must not exceed six channels; 8-ch must not exceed eight; `format_info` "shall be consistent with the information carried in channel_meaning()" | 2018 §4.2.2, Tables 7, 10 |
| Dialogue norm | 1-31 = -1 to -31 LKFS; 0 is reserved and read as -31 LKFS; gain = (value - 31) dB | 2018 §4.3 |
| Constant fields | sample rate, multichannel types, presentation modifiers and assignments, substream count and `substream_info` must stay constant | 2019 §2.6 |
| Flags | bit 15: FIFO delay constant; bit 11: 8-ch assignment uses the height table; bits 14-12 reserved in the 2018 text (bit 12 is used for Atmos Evolution data in practice) | 2018 Table 12 |

What the 2018 document does not cover: the matrix, filter and entropy syntax, the lossless check, `hires_output_timing`, DRC semantics and the Atmos 4th substream internals. Those come only from FFmpeg, truehdd and the other open decoders, all reverse-engineered.

## Arc clips compared with Dolby's reference

Measured on the raw streams extracted from the Arc test files and from `tests/reference/` (repo inspector `thd_inspect.py` plus small scripts; all 60 s, 48 kHz). Rows in bold differ from Dolby in a way the spec cares about.

| Field | Clip A (harlettizer) | Clip B (subwoofa) | Dolby 7.1 reference | Dolby Atmos reference |
|---|---|---|---|---|
| **Substreams** | **2** | 3 | 3 | 4 |
| **`substream_info`** | **0x3C** (8-ch = copy of 6-ch, ss0+1) | **0x3C** (same) | 0x7C (6-ch ss0+1, 8-ch ss0+1+2) | 0xCC + ext 1 (6-ch ss0+1, 8-ch ss2, 16-ch ss2+3) |
| **What a substream_info-driven 8-ch decode gets** | **ss0+1 claimed as 6-ch, but ss1 holds 6 channels (2-7)** | **ss0+1 = 5.1; ss2 never decoded** | ss0+1+2 = 7.1 | ss2 alone = 7.1 |
| Restart sync words | 0x31EA, 0x31EB | 0x31EA, 0x31EA, 0x31EB | 0x31EA, 0x31EB, 0x31EB | 0x31EA, 0x31EB, 0x31EB, 0x31EC |
| Real stereo / 5.1 downmixes | no (raw L/R) | yes | yes | yes |
| Presentation modifiers 2/6/8 | 0/0/0 | 0/0/0 | 1 (Lt/Rt) / 1 / 0 | 0/1/0 |
| 8-ch dialnorm / mix level | 0 (= -31 LKFS) / 0 | 0 / 0 | 31 / 35 | 27 / 35 |
| Flags | 0x0000 | 0x0000 | 0x0000 | 0x1000 |
| Declared peak | 9.828 Mbit/s | 9.597 Mbit/s | 4.698 Mbit/s | 5.883 Mbit/s |
| Largest access unit | 200 B | 374 B | 896 B | 1,244 B |
| `input_timing` steps | always 40 | always 40 | 23-74 (mean 40.000) | 18-82 (mean 40.000) |
| Units arriving faster than the declared peak allows | 0 | 0 | 0 | 0 |
| `output_timing - input_timing` at restarts | 360 samples, constant | 40, constant | 43-80, varies | 68-82, varies |
| Major sync interval | 128 | 128 | 128 | 128 |
| DRC words in substream directory | none | none | about 1 per 128 units per substream | same |
| Directory reserved bit (ss0) | always 0 | always 0 | set in 47 % of units | set in 47 % of units |

The last row is unexplained: the spec calls the bit reserved and tells parsers to ignore it. It is listed because it is a difference, not because it is likely to matter.

## What Dolby hardware likely checks, ranked

Ranked by how likely each one is to make a Dolby decoder mute, given the evidence. "Spec" means Dolby's text says so; "inferred" means the open decoders or measurements point to it.

1. **`substream_info`**** vs the substreams present (A and B violate).** Spec: the decoder uses this field to choose substreams. A's value describes an impossible 6-ch presentation; B's leaves substream 2 out. Both encoders hard-code 0x3C (harlettizer `crates/hz-mlp/src/format.rs`, `Config::resolve`; subwoofa `crates/sw-codec-truehd/src/sync.rs:91`).
2. **7.1 needs a third substream (A violates).** Spec, Table 15: there is no legal way to put an 8-ch presentation in substreams 0+1. VLC 3.0.23 (FFmpeg 4.4 inside) already showed real-world decoders assume Dolby's 3-substream layout.
3. **Decoding errors in the coded audio (B violates).** Phase 1: truehdd rejects hundreds of B's units ("huff_lsbs exceeds max_lsbs"). Dolby decoders mute on errors rather than play damaged audio (inferred from the error-checking design in 2018 §2.8 and the MLP papers' lossless self-check).
4. **Lossless check and CRCs.** Restart headers carry a check of the previous interval's PCM; a Dolby decoder can verify it. A passes this in truehdd; B's errors would fail it. Inferred.
5. **`format_info`**** consistent with the presentations.** Spec says the channel assignment fields must match `channel_meaning` and the channel counts. A declares a 6-ch assignment of 5.1 on a substream pair that decodes 8 channels. Spec rule, checking unknown.
6. **Peak rate and FIFO.** Spec rule; A and B are legal (0 violations, small units). Low risk for these clips, but phase 2 must model it for real film audio.
7. **Restart sync word per substream and block counts.** Spec rule; A and B are within the permitted values. Low risk.
8. **Metadata (dialnorm, mix level, modifiers, DRC).** Spec defines 0 as -31 LKFS, so no level change. Informational. Lowest risk; still worth writing Dolby-like values.

Not applicable to non-Atmos 7.1: the Evolution frame and its keyed HMAC, which only exists when flags bit 12 is set (see the Atmos section).

## Buffer model, peak rate and timing

**What the spec requires (Dolby 2018 high-level bitstream description, buffer and timing sections).** Each access unit enters a decoder FIFO at its `input_timing`; the decoded frame leaves at the `output_timing` given in the restart header. A decoder must provide at least 120,000 bytes of FIFO. For every access unit, size[n] / (input_timing[n+1] − input_timing[n]) must stay at or below 18 Mbit/s. `peak_data_rate` in the major sync declares the worst case, in units of 1/16 bit per sample. A major sync must appear at least every 128 access units and no more often than every 8 (the first two units may both carry one).

**What the MLP paper adds (Stuart, Craven, Gerzon, Law, Wilson, AES Tokyo 1999).** The FIFO smooths a variable-rate stream to a fixed peak rate with roughly 75 ms of delay, and a decoder can lock on within about 7 ms of a restart. This is the design intent behind the timing fields.

**How Dolby's own encoder (DEE) schedules timing.** Two independent reverse-engineering projects describe the same rule:

- Swift_TrueHD `VALIDATION.md`: the gap before an access unit is at least ceil(bytes × 128 / peak_code). DEE picks the lowest peak code that keeps the whole schedule inside a 3,600-sample (75 ms at 48 kHz) window. The author reports matching 111,700 timing fields against DEE output (claim not independently checked).
- harlettizer `docs/mlp.md`: the same rule expressed in 16-bit words (ceil(words × 256 / peak)); Dolby reference gaps range 17 to 129 samples, mean 40.002.
- **Confirmed on our own references (2026-11-30, [strict-checker.md](strict-checker.md)):** all 71,935 access units of each Dolby reference arrive exactly at min(output time − one frame, next arrival − ceil(words × 256 / peak)). `tools/thdcheck` tests every stream against this schedule. The "lowest peak that fits 3,600 samples" part is still unconfirmed: our references are excerpts.

**What our clips do.** Both Arc clips use a fixed gap of 40 samples and declare about twice Dolby's peak (A 9.83, B 9.60 Mbit/s against 4.70 for the Dolby 7.1 reference and 5.88 for the Atmos reference). None of the four streams breaks the 18 Mbit/s rule. Output minus input timing at restarts is 360 samples in A, 40 in B and 43 to 80 in Dolby's streams, all well inside 75 ms.

**Assessment.** The constant-40 schedule is legal as we read the spec, and Plex's packer handles it (see the HDMI section). It differs from DEE, so it stays on the list, but well below the substream layout. Phase 2 should still copy DEE's schedule, because hardware is tested against DEE output, not against the spec text.

## Atmos in TrueHD

Atmos is out of scope for this app (DTS:X sources yield only the 7.1 bed), but the Atmos material explains the layered design and shows where hardware enforcement is known to exist.

- **Fourth substream.** Atmos adds substream 3 with restart sync 0x31EC and a 16-channel presentation, signalled by bit 7 of `substream_info` plus `extended_substream_info`. Dolby's Atmos reference uses 0xCC with extension 1: stereo and 5.1 come from substreams 0+1, the 7.1 bed is carried whole in substream 2, and the 16-channel presentation uses substreams 2+3.
- **Interpolated matrices.** The object layer is rendered by primitive matrices whose coefficients are interpolated between updates (US9826327B2, WO2015164575A1; Melkote, Law, Wilson, "Hierarchical and lossless coding of audio objects in Dolby TrueHD", ICASSP 2015, DOI 10.1109/icassp.2015.7177996). Only the abstract is open.
- **Object metadata.** Atmos TrueHD carries OAMD (the same object metadata as E-AC-3 JOC, ETSI TS 103 420) inside an Evolution frame in the access unit's extra data. Major sync flag bit 12 marks it in practice.
- **Keyed protection.** ETSI TS 102 366 Annex H says EMDF protection is "implementation dependent". raress96/dolby-atmos-encoder calls itself "research-complete, hardware-blocked" because the keyed authentication can't be reproduced. On doom9, Balling says the HMAC has to be reverse engineered or receivers won't render Atmos. Swift_TrueHD claims an HMAC-SHA256 match; this is not verified.

**Relevance to us.** Plain 7.1 TrueHD has no Evolution frame and no keyed protection, so this barrier doesn't apply to our encoder. It is the reason not to add Atmos later without new evidence.

### Atmos in detail (kept for later work)

**How the layers fit together.** rainbaby (truehdd author, doom9 t=186454) describes the usual hierarchy as 2.0 ← 5.1 ← 7.1 ← Atmos, each stage a downmix of the next, with four substreams typically carrying 2, 4, 2 and 8 channels plus the matrices that rebuild each presentation. The fourth substream's channels can't be listened to on their own; they only make sense after matrixing with the first three. TrueHD also allows independent presentations: with an independent 7.1, the structure becomes 2.0 ← 5.1 ; 7.1 ← Atmos, at a clear cost in efficiency.

**The two Atmos layouts seen in real Dolby streams.**

|  | Our Atmos reference (`sample_7.1_MLP_FBA_TrueHD_Atmos`) | harlettizer's reference (immersive localisation test) |
|---|---|---|
| `substream_info` / extended | 0xCC / 1 | 0xFC / 3 |
| Meaning | 2ch in ss0, 6ch in ss0+1, 8ch in ss2 alone, 16ch in ss2+3 | fully cumulative: 2ch ss0, 6ch ss0+1, 8ch ss0+1+2, 16ch ss0+1+2+3 |
| Channels per substream | 0..1, 2..5, 0..7, 8..13 | 0..1, 2..5, 6..7, 8..15 |
| Restart sync words | 31EA, 31EB, 31EB, 31EC | 31EA, 31EB, 31EB, 31EC |
| Elements | 14 (13 dynamic objects + LFE) | 16 (15 objects + LFE) |
| Declared peak | 5.88 Mbit/s | about 2 Mbit/s (663) |
| Flags | 0x1000 | 0x1000 |
| Major sync length | 32 bytes (extra channel meaning) | 32 bytes |

So Dolby's encoder produces both an independent 7.1 (our sample) and a fully cumulative one. Reference streams carry 12, 14 or 16 elements; only the fourth substream's channel range changes (harlettizer `docs/mlp.md`).

**Major sync fields for the 16-channel presentation** (Dolby 2018 spec, section 4.4). `extra_channel_meaning_present` adds `16ch_channel_meaning`: dialogue norm (5 bits), mix level (6 bits), channel count minus 1 (5 bits), `dyn_object_only` (plus `lfe_present`), otherwise a content description (loudspeaker feeds, Intermediate Spatial Format BH7.3.0.0 / BH9.5.0.0 / BH7.5.3.0, dynamic objects), a 10-bit channel assignment (L/R, C, LFE, Ls/Rs, Lb/Rb, Tfl/Tfr, Tsl/Tsr, Tbl/Tbr, Lw/Rw, LFE2) and an object count. Decoded from our Atmos sample: 16ch dialnorm 27, mix level 35, 14 channels, dynamic objects only with LFE; DRC start-up gain −3; 2ch dialnorm 36 / mix 29, 6ch 30 / 35, 8ch 27 / 35. rainbaby notes that most TrueHD Atmos tracks have a bed of LFE only, because spatial coding happens before encoding.

**Restart sync word C (0x31EC) and its matrices** (harlettizer `docs/mlp.md`, Swift_TrueHD `MATRIX_COMPATIBILITY.md`). The three sync words select three matrix syntaxes, and decoders enforce which substream may use which. Sync C writes a coefficient mask up front, a count stored as one less, a shift applied to the whole matrix, and optional delta coefficients that the matrix interpolates towards across the access unit (the step is then added to the coefficient). Rematrixing is all or nothing: every presentation must be able to undo every matrix beneath it. Dolby's DME 6.5.4 and DEE 5.2.1 vary rows (7 to 16), precision (3 to 14 bits), coefficient shift (−1 to 6), update the matrix in about 108,000 of 130,000 access units, and use dither, bypass, quantiser steps 0–4 and FIR plus IIR prediction. Swift's stream uses a smaller legal subset.

**Object metadata (OAMD) timing.** Updates come every 1,536 samples in reference material, with ramps of 0, 512, 1,536 or an explicit 11-bit duration; block offset is a 6-bit value × 32 samples (Swift_TrueHD `BITSTREAM.md`, ETSI TS 103 420 table 23). harlettizer measured one metadata payload every 128 access units in a real programme. The Evolution frame sits in EXTRA_DATA after the last substream (78 bytes per unit in harlettizer's reference).

**Evolution protection, now understood.** Both truehdd (`structs/evolution.rs`, `--evo-key`) and harlettizer (`docs/encode.md`) document the algorithm: the protection byte is the leading byte(s) of an HMAC-SHA-256 over the access unit from its first byte up to the EXTRA_DATA header, then the Evolution frame with its protection bits cleared. The secret is the 32-byte key. Neither project ships it; both read it from a local file. Swift_TrueHD says its value matches a Dolby stream's first access unit. Without the key, a stream parses and decodes identically but its protection doesn't verify, and Balling (doom9, June 2026) says receivers then won't play the Atmos. For E-AC-3 JOC, raress96 additionally found that FFmpeg's E-AC-3 core is rejected even with genuine Dolby metadata.

**Bit-rate ceiling.** 16 channels of 24-bit audio at 48 kHz is 18.4 Mbit/s uncompressed, above the 18 Mbit/s limit, so an Atmos encoder must compress every unit or schedule around large ones. Swift_TrueHD drops element precision from 20 to 17 bits when an access unit would break the limit.

**Encoders that write Atmos TrueHD.** harlettizer (bit-exact through truehdd at all four presentations, 9 to 16 elements, signs only with a user-supplied key) and Swift_TrueHD (12/14/16 elements, passes Dolby Reference Player playback per its README). No hardware receiver report found for either.

## HDMI and MAT transport

**Chain under test.** Plex HTPC (libmpv 0.38 on Plex's FFmpeg fork, about 5.0 to 5.1) → WASAPI exclusive → NVIDIA HD Audio HDMI → TV → eARC → Arc Ultra. For TrueHD passthrough the player does no decoding: FFmpeg's `spdifenc` packs 24 access units into each MAT frame (IEC 61937-9), placing them by `input_timing`.

**Known packer problems, all fixed or not relevant here.** FFmpeg tickets #9569 and #7731 and PR #23542 cover padding and dropouts. Plex developer gbooker02's padding fix (gist and upstream patch) is present in the Plex DLLs we inspected. Kodi's `AEStreamInfo.cpp` packs the same way.

**What this means for the silent clips.** Our FFmpeg n9.1 `spdifenc` packs A, B and Dolby's reference without warnings, and the Plex fork packs by input_timing only, so A and B reach the Arc as well-formed MAT. The rejection most likely happens in the Arc's TrueHD decoder, which points back at the bitstream (substream layout first). The test kit in the last section checks this directly.

**Open questions.**

- The Sonos app showed no format badge for any of the three test clips, including the FLAC clip that played. Real discs show "Dolby Digital 5.1", "Dolby Atmos" or "Multichannel PCM 5.1". Sonos community threads describe badge and passthrough quirks through TV eARC, but nothing explains this case.
- The MAT details (IEC 61937-9 full text, Dolby MAT specification) and HDMI audio rules (CTA-861, HDMI spec) are licensed, so the packer can only be checked against FFmpeg and Kodi, not against the standard.

## Other open-source encoders and what hardware has shown

| Project | License | 7.1 layout written | Hardware evidence |
|---|---|---|---|
| harletty/harlettizer (hz-mlp) | GPL-3 | 2 substreams; `crates/hz-mlp/src/format.rs` hard-codes `substream_info` 0x3C for 6 and 8 channels, 0xFC + ext 3 for immersive | Silent on our Arc (clip A); lossless in FFmpeg and truehdd |
| callumcomplains/subwoofa | GPL-3 | 3 substreams with folds, but `crates/sw-codec-truehd/src/sync.rs:91` writes 0x3C for any >2-channel stream; all `channel_meaning` fields zero | Silent on our Arc (clip B); plays in VLC; truehdd reports decode errors |
| B00kerLouis/Swift_TrueHD | research license, macOS | Documents 0x7C as Dolby's 7.1 value and a DEE-matching timing model; claims Atmos HMAC match | No public hardware report found; claims unverified |
| almirus/Dolby_enc | PolyForm NC | TrueHD via CBI; details not public | README says hardware not validated |
| raress96/dolby-atmos-encoder | open | E-AC-3 JOC only | "Hardware-blocked" by keyed EMDF authentication |
| FFmpeg `mlpenc` | LGPL | Up to 2 substreams, restart sync 0x31EA only, substream 0 is raw L/R | HandBrake issue #1906 reports a receiver playing FFmpeg TrueHD (not verified); one ffmpeg-trac report of an LG C9 not recognising FFmpeg 5.1 TrueHD |

**Lessons.**

- No open-source project has a public, hardware-confirmed 7.1 TrueHD playback report that we could find. Lossless decoding in software is not evidence that hardware accepts a stream.
- truehdd reports `SubstreamCountInfoInconsistent` only for B (debug level in older builds, info level now; `structs/sync.rs`). Clip A doesn't trigger it at all: with two substreams, 0x3C is self-consistent (see the decoder section), so A passes `truehdd verify` as CONFORMANT. Our own checker has to enforce that 7.1 is described by a real 8-channel presentation.
- The two encoders that tried 7.1 both write 0x3C, a value Dolby defines as "8-channel presentation is a copy of the 6-channel one". That is the most likely reason both are silent on the Arc.

## What decoder projects learned that matters for the encoder

Decoders see what real Dolby streams contain and what other decoders refuse, so they are a good source of rules an encoder has to follow.

### truehdd's conformance checker (run on our clips, 2026-11-30)

The current truehdd (commit 3918612, 29 Nov 2026) has a `verify` command that checks codec rules, a byte-level FIFO model per presentation, branch points, and which disc formats a stream is legal for. Results:

|  | Clip A (harlettizer) | Clip B (subwoofa) | Dolby 7.1 reference | Dolby Atmos reference |
|---|---|---|---|---|
| Substreams / `substream_info` | 2 / 0x3C | 3 / 0x3C | 3 / 0x7C | 4 / 0xCC |
| Sync words | 31EA, 31EB | 31EA, 31EA, (unparsed) | 31EA, 31EB, 31EB | 31EA, 31EB, 31EB, 31EC |
| Channels per substream | 0..1, 2..7 | 0..1, 2..5, ? | 0..1, 2..5, 6..7 | 0..1, 2..5, 0..7, 8..13 |
| Max FIFO latency | 360 samples (7.5 ms) | 40 (0.8 ms) | 859 (17.9 ms) | 82 (1.7 ms) |
| Max whole-stream FIFO depth | 988 bytes | 688 | 11,464 | 2,588 |
| Verdict | CONFORMANT | NON-CONFORMANT: 123 fatal (`huff_lsbs` too large), 94 warnings (invalid high-resolution output timing), 124 info (`substream_info` inconsistent with substream count) | CONFORMANT | CONFORMANT |

What this tells us:

- **Clip A is internally consistent, and that is the problem.** With two substreams, 0x3C reads as "6-channel presentation = substreams 0+1; 8-channel presentation = a copy of it". A decoder asked for 6 channels therefore gets eight channels, and no presentation describes 7.1 properly. A software decoder that just outputs what it finds plays it; a hardware decoder that builds the 6-channel or 8-channel presentation from the header would not. truehdd's rules don't cover this, so "conformant" here does not mean "plays on hardware".
- **Clip B is broken beyond the header.** Besides the 0x3C mismatch, its third substream fails to parse and blocks declare Huffman LSBs larger than allowed. Header-patching B to 0x7C may still fail for these reasons.
- **Dolby really uses the buffer.** The Dolby 7.1 reference runs up to 17.9 ms of FIFO latency and 11 KB of buffer, about ten times A's. A and B use almost none. This is legal, but it is a measurable difference from every Dolby stream and part of the DEE timing model we plan to copy.
- **Per-presentation FIFO caps exist.** truehdd applies 15,000 bytes per channel of the presentation a decoder reconstructs: 30,000 for 2ch, 90,000 for 6ch, 120,000 for 8ch, 16ch and the whole stream (FBA). Our encoder must track these separately, not just the 120,000-byte total.
- **Disc rules.** Substream 0 must restart on 0x31EA and channels must be numbered without gaps or overlaps, or the stream is legal for no disc format. Blu-ray admits no 44.1/88.2/176.4 kHz TrueHD and, at 176.4/192 kHz, at most six channels. This is where our "7.1 only up to 96 kHz" rule comes from.
- **High-resolution output timing.** The restart header carries one bit per access unit that serialises the high half of `output_timing`; every substream must carry the same bit, and consecutive values must continue each other (`truehd/src/utils/timing.rs`). B fails this check; A and Dolby pass. The 2018 spec doesn't describe it, so it is a rule only decoder work has surfaced.
- **Also checked:** substream count constant across the stream, reserved bits zero, 6ch and 8ch channel assignments and modifiers consistent with each other, peak data rate matching what is measured, major sync and restart CRCs.

### Swift_TrueHD's decoder

- **Channel order trap.** FBA 7.1 speaker order puts side channels before back channels; WAVE order puts back before side, so output must be reordered (`Decoder/BITSTREAM.md`). Swift's encoder takes `L R C LFE Lb Rb Ls Rs`. Our DTS input path must get this right.
- **Matrix syntax differs by sync word.** 0x31EA matrix rows include two extra noise columns and no per-row dither; 0x31EB rows use only matrix channels and carry a dither scale. An earlier Swift parser got this wrong and rejected Dolby's own stereo rows. FFmpeg reads 13 bits of sync plus a noise-type flag, which is why it handles only two of the three syntaxes.
- **Restart access units.** The first block after a restart holds 8 raw samples to seed the FIR filter, then a 32-sample block; later units hold 40 samples. Access units are at most 8,190 bytes.
- **DRC extra word.** A directory bit adds a word with a signed 9-bit gain and a 3-bit interpolation time. Dolby varies the time code; Swift writes a fixed 7. Dolby's 7.1 reference carries a DRC word about once every 128 units.
- **Stream end.** `D234 E000` is a valid terminator with zero samples trimmed; DEE 5.2.1 writes it. Decoders that assume a non-zero trim drop the last 40 samples.
- **Lossless self-check.** Each restart carries a checksum of the previous interval's PCM, so a decoder detects encoder bugs at the next restart. Swift matched DRP and FFmpeg output on 166 million samples from DEE and DME streams.
- **Random access.** Decoding must start at a major sync; DRC and OAMD aren't repeated with every major sync, so a decoder starting mid-stream may lack them until the next update.

### FFmpeg, VLC, Kodi and harlettizer's reader

- **FFmpeg ****`mlpdec`** rejects more than six matrix channels unless the restart sync is 0x31EB (noise type 1) and can't read 0x31EC (phase 1). Before FFmpeg 7.1 it gave substream 1 the 6-channel mask even in a 2-substream stream, so 8 channels in substream 1 failed; VLC up to 3.0.23 bundles FFmpeg 4.4 and therefore plays clip B but not clip A. Real-world decoders assume Dolby's three-substream 7.1 layout.
- **The channel assignment is a permutation**, not identity. Dolby's 5.1 presentation uses `[0, 3, 2, 5, 1, 4]`, and our Atmos sample's 7.1 substream uses `[0, 5, 3, 2, 1, 6, 4, 7]`. That is how one buffer of channels serves several presentations.
- **Major sync length comes from inside the header** (28 bytes, or 32 with extra channel meaning). A reader that assumes 28 misreads Atmos directories.
- **Unexplained directory bit.** In Dolby streams a bit of substream 0's directory entry is set in some units (harlettizer sees bit 12 in its reference; we measured it in 47% of units in the Dolby 7.1 reference). Neither decoder names it. Worth matching once we know what it is.
- **Kodi ****`AEStreamInfo.cpp`** and FFmpeg `spdifenc` pack MAT using `input_timing`, so timing errors would surface as dropouts on HDMI rather than as decode errors.

## Sources

**Dolby documents (uploaded by Chris, now the primary references)**

- Dolby, *Dolby TrueHD (MLP) high-level bitstream description*, 2018 (archive.org copy; developer.dolby.com link offline).
- Dolby, *Dolby TrueHD (MLP) bitstreams within the ISO base media file format*, 2019.

**Papers**

- Stuart, Craven, Gerzon, Law, Wilson, "MLP Lossless Compression", AES 9th Regional Convention, Tokyo, 1999 (uploaded).
- Gerzon, Craven, Stuart, Law, Wilson, "The MLP Lossless Compression System", AES 17th International Conference, 1999; extended in JAES 52(3), 2004, pp. 243–260 (paywalled).
- Melkote, Law, Wilson, "Hierarchical and lossless coding of audio objects in Dolby TrueHD", ICASSP 2015 (abstract only).
- Bruekers, Oomen, van der Vleuten, van de Kerkhof, "Lossless Coding for DVD Audio", AES 101st Convention, 1996.
- Hans, Schafer, "Lossless compression of digital audio", IEEE Signal Processing Magazine, 2001.
- Takamizawa, survey of lossless audio coding, ITE journal 2022 (J-STAGE, open).

**Patents (Google Patents)**

US6023233A, US6664913B1, CA2336411C, GB2323754A, US6774820B2 (MLP coding, matrixing, FIFO and peak-rate smoothing); US9826327B2, WO2015164575A1 (interpolated matrices for objects); US10068577B2, US10176813B2, US11183202B2 (related Dolby audio coding); US11115617B2 (HDMI loopback, not MAT). US7193538B2 could not be fetched.

**Code and reverse-engineering notes**

FFmpeg `mlpenc.c`, `mlpdec.c`, `spdifenc.c`; Kodi `AEStreamInfo.cpp`; harlettizer `docs/mlp.md`, `docs/mlp-state.md`; truehdd source; Swift_TrueHD `README`, `VALIDATION.md`, `Decoder/BITSTREAM.md`; subwoofa; Dolby_enc; raress96/dolby-atmos-encoder.

**Forums and trackers**

doom9 threads t=186454 (rainbaby: "No public spec exists for TrueHD"; Balling on HMAC) and t=185664; FFmpeg trac #9569, #7731 and PR #23542; gbooker02's MAT padding gist; HandBrake issue #1906; ffmpeg-trac LG C9 report; Sonos community threads on TV passthrough and eARC; Emby's Dolby MAT article; AVS Forum threads on TrueHD passthrough.

**Licensed or not obtainable**

Full Dolby TrueHD/MLP specification; Dolby MAT specification; IEC 61937-9 (preview only); HDMI specification and CTA-861; Blu-ray BD-ROM Part 3 audio specification; DVD-Audio specification; Dolby certification and conformance test suites; Atmos TrueHD extension specification; EMDF keyed-HMAC details (ETSI TS 102 366 Annex H leaves them implementation dependent). Dolby's conformance streams would be the strongest remaining evidence; Dolby only provides them to licensees.

## What this changes in the phase 2 plan

**H****ardware test kit 2 (needs Chris's GO).** The encoder thread has already proposed Arc test 2 along these lines; the list below is what this research says the kit must contain. Header-only edits keep the audio payload identical and change only the layout claim. All clips go through the same Plex → TV → eARC → Arc chain.

1. **Positive control:** Dolby's untouched `sample_7.1_TrueHD.mka`. If this is silent too, the problem is the chain, not our encoders.
2. **Negative control:** the same Dolby clip with `substream_info` changed from 0x7C to 0x3C and the major sync CRC recomputed. If this goes silent, `substream_info` is confirmed as a check the Arc makes.
3. **Repair attempt:** clip B with `substream_info` changed to 0x7C and the CRC recomputed. If it plays, subwoofa's layout is close enough; if not, B's other faults (decode errors) are also in play.

Clip A can't be repaired this way, because no legal value describes 7.1 in two substreams.

**Changes to the encoder plan, whichever base we pick (FFmpeg patch or hz-mlp):**

- 7.1 is always 3 substreams with `substream_info` 0x7C: substream 0 stereo, substream 1 completing 5.1, substream 2 completing 7.1, built with invertible primitive matrices like Dolby's, with real folds rather than raw L/R.
- Restart sync words per Dolby's table: 0x31EA in substream 0, 0x31EB in substreams 1 and 2; at most 4 blocks per segment in substream 0 and 2 in the others.
- `channel_meaning`, modifiers, dialnorm and mix level set the way Dolby's reference sets them.
- DEE-style input timing: lowest peak code that fits a 3,600-sample window, rate never above 18 Mbit/s, major sync every 8 to 128 access units.
- Limit 7.1 to 96 kHz or lower and 24-bit.
- Add a strict checker to our test harness for the `substream_info` table, presentations, sync words and timing, because truehdd accepts clip A as conformant (done 2026-11-30: `tools/thdcheck`, see [strict-checker.md](strict-checker.md)); also run the current truehdd verify (FIFO caps, high-resolution timing, disc rules) on every encoder output.
- Mux with mkvmerge; Swift_TrueHD recommends `--timestamp-scale 1000` (to be tested, not proven).

**Effect on the base decision.** Both FFmpeg's `mlpenc` and hz-mlp need a third substream with folds, so this research doesn't settle the choice by itself. Test kit 2 tells us whether fixing the layout is enough before we spend effort on either. Phase 2 encoder work would benefit from a high effort level.
