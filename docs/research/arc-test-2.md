# Arc test 2: isolating why clips A and B were silent

2026-11-30. Plan: [TrueHD next steps](https://claude.ai/artifact/Dv24ryeQCutgmXvoowAegt)
(Chris asked for the kit the same day). Background: [truehd-atmos-survey.md](truehd-atmos-survey.md).

Test 1 had both TrueHD 7.1 clips (A harlettizer, B subwoofa) silent on the Arc Ultra and
the FLAC 7.1 clip playing. Test 2 starts from the only stream known to be correct, Dolby's
own 7.1 (`tests/reference/sample_7.1_TrueHD.mka`), and changes one thing per clip.

Kit: project files `arc-test-2/` (clips, `arc_test_2.zip`, `RESULT-SHEET.md`).
Rebuild: `scripts/make-arc-test-2.sh` (header edits by `tests/tools/thd_patch.py`).
Raw checks: [arc-test-2/](arc-test-2/) (truehdd verify output per clip, result sheet).

## Clips

| # | Clip | Change | Question |
|---|---|---|---|
| 1 | C | test 1's FLAC 7.1 clip again | Is the chain the same as in test 1? |
| 2 | D0 | Dolby 7.1, untouched (positive control) | Does the chain play real 7.1 TrueHD in our MKV? |
| 3 | D1 | D0 with `substream_info` 0x7C → 0x3C | Does the Arc obey the layout claim A and B make? |
| 4 | D2 | D0 with presentation modifiers, dialnorm, mix level and source format zeroed (DRC start-up gain kept) | Does zeroed metadata, as in A and B, mute it? |
| 5 | D5 | D0 cut to substreams 0 and 1, `substream_info` 0x3C, 8ch fields copied from 6ch | Does the Arc accept 2-substream TrueHD made by Dolby? |
| 6 | E | stock FFmpeg n9.1 TrueHD 5.1, 5.1 beep signal | With D5 as control: does it accept FFmpeg's coding? |
| 7 | G | FLAC 5.1, same signal | Does the Sonos app badge 5.1 PCM when it showed nothing for 7.1? |
| 8 | B2 | B with 0x7C and Dolby's modifiers and channel_meaning | Is the layout fix enough, or do B's decode faults also mute it? |

Dropped: B3 (substream 1 restart sync 0x31EB) because 0x31EB changes the matrix syntax, so it
needs a re-encode, and Table 20 of the 2018 spec allows 0x31EA there; a constant-40 re-timed
Dolby clip, because phase 2 copies DEE timing either way.

## Verification (all passed)

| Clip | PCM (FFmpeg n9.1, MD5 prefix) | truehdd verify (3918612) | MAT packing |
|---|---|---|---|
| D0, D1, D2 | b7de48d5c2b1, identical | D0, D2 clean; D1 only the intended layout info | no warnings |
| D5 | 711028b1c007 = D0's 6ch presentation (FFmpeg `-downmix 5.1(side)`), and truehdd's presentation 1 of D0 = truehdd's D5 | clean | no warnings |
| E, G | 03f6d298c0c8 = the generated WAV | E: 1,500 `invalid_hires_output_timing` warnings | no warnings |
| B2 | 0156e06246b2 = test 1's B and C | 124 fatal `huff_lsbs_too_large` (B's own faults, kept on purpose) | no warnings |

`thd_inspect.py` reports no CRC, parity or checksum errors in any clip, and the TrueHD
stream extracted from each MKV is byte-identical to the patched `.thd`. Muxed with the same
FFmpeg 6.1.1 (Lavf60.16) and the same H.264 track as test 1. MKV hashes change on every
mux (random segment UID); the audio does not.

## Things learned while building it

- **0x3C is the correct value for 5.1.** Table 15 (2018 spec): bits 6-4 = 011 means "8-ch
  presentation is a copy of the 6-ch presentation in substreams 0 and 1". So FFmpeg's 0x3C is
  right for 5.1 and wrong only for 7.1, which is exactly what A and B used it for.
- **peak_data_rate formula confirmed.** Recomputing max(size[n] × 8 × 16 / (input_timing[n+1] −
  input_timing[n])) over Dolby's 7.1 reference gives 1566, exactly the value Dolby wrote. With the
  CRC rewrite, an unmodified pass of `thd_patch.py` reproduces the reference byte for byte.
- **Zeroing drc_start_up_gain is not neutral** when the stream carries DRC words: truehdd flags
  1,551 `drc_start_up_gain_too_large` warnings. A and B carry no DRC words, so they don't trip it.
  D2 therefore keeps Dolby's start-up gain.
- **Stock FFmpeg TrueHD has invalid high-resolution output timing** (1,500 warnings in E). Phase 1
  saw the same in B; Dolby's streams and A are clean. The phase 2 encoder must write this field
  correctly.
- **Dolby varies channel_meaning over time.** The 562 major syncs of the 7.1 reference come in 35
  variants, differing only in bytes 19-20 (DRC start-up gain and the 2ch dialnorm).

## Debugging the chain without a custom player

HDMI and eARC give the player no feedback, so no player log can show why the Arc mutes.
Two observation points exist:

- **What the PC sends.** mpv (which Plex HTPC embeds) logs the WASAPI format it opened and
  whether it fell back to PCM, at `-v` with `--log-file`.
- **What the Arc receives.** Sonos soundbars report their current input format over the local
  network: UPnP `DeviceProperties.GetZoneInfo`, field `HTAudioIn` (port 1400). SoCo
  (`soco/core.py`, `soundbar_audio_input_format_code`) maps the codes, for example 22 "No audio",
  84934716 "Dolby TrueHD 5.1", 118489148 "Dolby TrueHD 7.1", 118489090 "Multichannel PCM 7.1".
  The layout sits in the high bytes and the codec in the low byte (0x3C TrueHD, 0x02 PCM).
  Polling it while a clip plays shows whether the Arc saw TrueHD at all and as which layout,
  even when it is silent. Runner: `tools/arc-monitor/`, packed with mpv and the clips as `arc-test-2-kit.zip` (not yet run on the Arc Ultra).

The TV hop in between can only be observed with an HDMI audio analyser (for example HDFury
devices that show the incoming audio format), which would be new hardware.

## Results (2026-11-30, Chris's HTPC, Sonos Arc Ultra)

Played with the kit runner (`tools/arc-monitor/`, mpv 0.41.0, WASAPI exclusive). mpv sent
every TrueHD clip as `7.1 spdif-truehd @ 192000 Hz` and the FLAC clips as 8ch / 6ch s32 PCM
(`arc-test-2/results-2026-11-30/mpv-output-format.txt`). "Arc reports" is the soundbar's own
`HTAudioIn` value while the clip played (full log in the same folder).

| # | Clip | Sound | Arc reports | Sonos app |
|---|---|---|---|---|
| 1 | C, FLAC 7.1 | plays | 0x07100016 (7.1, PCM) | nothing |
| 2 | D0, Dolby 7.1 untouched | plays | 0x0710003C Dolby TrueHD 7.1 | Dolby TrueHD 7.1 |
| 3 | D1, Dolby 7.1 with `substream_info` 0x3C | **silent** | **0x0000003C: TrueHD, no layout** | nothing |
| 4 | D2, Dolby 7.1 metadata zeroed | plays | Dolby TrueHD 7.1 | Dolby TrueHD 7.1 |
| 5 | D5, Dolby cut to 5.1 (2 substreams) | plays | Dolby TrueHD 5.1 | Dolby TrueHD 5.1 |
| 6 | E, stock FFmpeg TrueHD 5.1 | plays | Dolby TrueHD 5.1 | Dolby TrueHD 5.1 |
| 7 | G, FLAC 5.1 | plays | 0x05100016 (5.1, PCM) | nothing |
| 8 | B2, subwoofa 7.1 with 0x7C | **plays with dropouts**, right speakers | Dolby TrueHD 7.1 | Dolby TrueHD 7.1 |

**What this settles**

- **The chain is fine.** Dolby's own 7.1 plays from our MKV through mpv, the TV and eARC.
- **`substream_info` is the cause of the silence.** Changing only that byte in Dolby's stream to
  A's and B's value (0x3C) makes the Arc identify TrueHD with no layout and stay silent. Putting
  0x7C into B makes B play as TrueHD 7.1. The Arc Ultra builds its presentation from this field,
  as the Dolby spec says (2018 §4.2.9, Tables 14-15).
- **B's decode faults cause dropouts** once the layout is right (the 124 `huff_lsbs_too_large`
  units truehdd flags). A Dolby decoder mutes damaged units rather than playing them.
- **Zeroed metadata is harmless** (D2 plays). Phase 2 still writes Dolby-like values.
- **2-substream TrueHD is fine for 5.1**, from Dolby (D5) and from stock FFmpeg (E). So the Arc
  accepts FFmpeg's coding and timing; this doesn't rule out either encoder base.
- **The missing badge was never a 7.1 problem.** Multichannel PCM comes back as layout + 0x16 at
  5.1 and 7.1 alike, and the Sonos app shows nothing for it.

**Kit flaw.** The H.264 track reused from test 1 shows 7.1 speaker labels. They don't match the
Dolby film audio (clips 2-5) or the 5.1 beep timing (6, 7), so the speaker order in E and G
could not be judged from the picture. Next kits get a neutral video or one that matches each clip.

**Not answered here.** Whether E's 5.1 channels come out of the right speakers.
