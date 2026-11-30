# Test streams

Raw TrueHD streams the checker must reject or warn about, for the reasons Arc
tests 1 and 2 found (`docs/research/arc-test-2.md`). Each is the start of the
audio track of one of the test clips kept in the project files, cut at an
access unit boundary. The audio is our own channel-identification signal
(tones and beeps), encoded by an open-source encoder.

| File | From | Access units | Encoder | SHA-256 |
|---|---|---|---|---|
| `harlettizer_7.1_two_substreams.thd` | clip A, `arc-test/arc_test_A_TrueHD71_2layers.mkv` | 4096 | harlettizer `d3eceec` | `3c39ff1976591b1e1f0d2e3152580e5aabf1f6382d6c2a386c1682fea4566224` |
| `subwoofa_7.1_0x3c.thd` | clip B, `arc-test/arc_test_B_TrueHD71_3layers.mkv` | 2048 | subwoofa `f87f512` | `5e5430e63519cd7d013b9acf38561da76443eb2b1f724dc2458596c9b99dec15` |
| `ffmpeg_5.1.thd` | clip E, `arc-test-2/arc_test2_6_E_FFmpeg_TrueHD51.mkv` | 4096 | FFmpeg n9.1, unpatched | `b0ad0b6fcbf80b7060cbbe7910892a6431eb85f9ff9f24b5c5f53dc5ff5067a3` |

How they were made:

```bash
ffmpeg -v fatal -i CLIP.mkv -map 0:a:0 -c copy -f truehd full.thd
python3 - full.thd out.thd 4096 <<'EOF'
import sys
d = open(sys.argv[1], "rb").read()
p = 0
for _ in range(int(sys.argv[3])):
    p += ((d[p] & 0x0F) << 8 | d[p + 1]) * 2   # access_unit_length, in 16-bit words
open(sys.argv[2], "wb").write(d[:p])
EOF
```

What `tests/clips.rs` expects of each:

| File | On the Arc | Verdict | Errors | Warnings |
|---|---|---|---|---|
| harlettizer | silent | FAIL | `layout.assignment-mismatch`, `layout.copy-assignment`, `layout.presentation-channels` | `fold.not-a-downmix`, `timing.dee-schedule`, `timing.peak-mismatch` |
| subwoofa | silent (0x3C); dropouts once patched to 0x7C | FAIL | `block.huff-lsbs`, `layout.copy-assignment`, `layout.substream-count`, `restart.lossless-check` | `restart.hires-output-timing`, `timing.peak-mismatch` |
| ffmpeg 5.1 | plays | PASS WITH WARNINGS | none | `fold.not-a-downmix`, `restart.hires-output-timing`, `timing.peak-mismatch` |

Clip D1 (Dolby's stream announced as 0x3C, silent on the Arc) needs no file:
the test makes it from `tests/reference/sample_7.1_TrueHD.mka`.
