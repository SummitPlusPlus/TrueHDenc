# Arc test 2: result sheet

Play each clip in Plex HTPC the same way as in test 1 (same settings, passthrough on),
in the numbered order. Each clip is 60 s with a test video.

For every clip, write down:

- **Sound**: plays / silent / drops out
- **Sonos app badge**: the exact text (a screenshot helps), or "none"
- **Speakers**: for 1, 6, 7 and 8 (beep clips), which speaker each beep count comes from.
  7.1 beeps: L 1, R 2, C 3, LFE 4, Lb 5, Rb 6, Ls 7, Rs 8.
  5.1 beeps: L 1, R 2, C 3, LFE 4, Ls 5, Rs 6.
  For the Dolby film clips (2 to 5): are the rear speakers active?

| # | File | What it is | Sound | Badge | Speakers / rears |
|---|---|---|---|---|---|
| 1 | arc_test2_1_C_FLAC71_repeat.mkv | Test 1's FLAC 7.1 clip again (same-day chain check) | | | |
| 2 | arc_test2_2_D0_Dolby71_untouched.mkv | Dolby's own TrueHD 7.1, untouched | | | |
| 3 | arc_test2_3_D1_Dolby71_layout0x3C.mkv | Same, but claims the layout A and B claim (0x3C) | | | |
| 4 | arc_test2_4_D2_Dolby71_metadata_zeroed.mkv | Same as 2, with dialogue level, mix level and modifiers zeroed like A and B | | | |
| 5 | arc_test2_5_D5_Dolby51_cut.mkv | Dolby's stream cut to its 5.1 layer (2 substreams) | | | |
| 6 | arc_test2_6_E_FFmpeg_TrueHD51.mkv | Stock FFmpeg TrueHD 5.1, beep signal | | | |
| 7 | arc_test2_7_G_FLAC51.mkv | FLAC 5.1, beep signal (badge check) | | | |
| 8 | arc_test2_8_B2_subwoofa71_layout0x7C.mkv | Clip B with Dolby's layout value and metadata | | | |

If clip 2 is silent, stop there and tell me: the problem is then in the playback chain,
not in our streams.

## What changed in each clip, and how it was checked

Only header fields were edited; the coded audio is byte-for-byte the source's.

- 2, 3, 4 decode to exactly the same PCM in FFmpeg (MD5 b7de48d5c2b1).
- 5 decodes to exactly the 5.1 presentation of clip 2, in FFmpeg and in truehdd.
- 6 and 7 decode to exactly the generated 5.1 beep signal (MD5 03f6d298c0c8).
- 8 decodes to exactly the same PCM as test 1's B and C (MD5 0156e06246b2).
- truehdd verify: 2, 4, 5 conformant with no findings; 3 conformant, flagged only for the
  layout mismatch (as intended); 6 conformant with 1,500 high-resolution timing warnings
  (a stock FFmpeg encoder trait); 8 keeps B's 124 decode faults (as intended).
- Every TrueHD clip packs into MAT (FFmpeg spdif muxer, n9.1) without warnings.

SHA-256:

```
d5a189152e550daf77421072b607f52d004b30a4e7c43e2395a6e3479a77416a  arc_test2_1_C_FLAC71_repeat.mkv
fb961f4c1884ddd74bfc23ddb1bc33b6c1403278a2a979811ad13d635bb30c27  arc_test2_2_D0_Dolby71_untouched.mkv
d7d780a67a725132249640bbaadf7f608b945fef07ea55eef962bfde0e0b5df9  arc_test2_3_D1_Dolby71_layout0x3C.mkv
e152cd87a52fe56d6ca28b08219ac841ec01b097c654224088fd955d36202271  arc_test2_4_D2_Dolby71_metadata_zeroed.mkv
14b29ded9d1cf7f4ae4e1f863aff18c2ab2b14db8ac7827a0a81e9e4e66e235f  arc_test2_5_D5_Dolby51_cut.mkv
c4521c698b0791bee67714ce1e8a00bf75215c555ca3494dc4c1520f9f37ca4d  arc_test2_6_E_FFmpeg_TrueHD51.mkv
2c882a888beeea17436a8cdc534d3af1d0400333a6e91315a7c04026d0785dd7  arc_test2_7_G_FLAC51.mkv
c6eb4baefac9d3241c895925564716401386ba35b67cb3489506c43d4f6e88e5  arc_test2_8_B2_subwoofa71_layout0x7C.mkv
```
