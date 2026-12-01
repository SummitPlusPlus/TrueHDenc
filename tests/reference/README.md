# Reference samples

Clips supplied by Chris from discs he owns, kept as format references and as
inputs for later conversion tests. Long sources are cut to their first 60 s
(stream copy, no re-encode); the full originals are in the project's shared
files under `samples/` with the same names.

**The clips themselves are not in the repository** (Chris, 2026-12-01: the
repository is public, the clips are excerpts of his discs, and they were
removed from its history). The copy that counts is in the project's shared
files under `reference-clips/`; `scripts/get-reference-clips.sh` copies it
here and checks every file against the SHA-256 list below. Git ignores
`*.mka` and `*.ac3` in this folder. CI has no copy, so tests that need a clip
skip there (`DTS2TRUEHD_NO_CLIPS=1`, `docs/CI.md`).

Adding a clip: put it in the shared `reference-clips/` folder, add its row
and its SHA-256 here, never `git add` it.

All were checked on 2026-11-30 with FFmpeg n9.1 (full decode, zero errors).
TrueHD clips were also checked with `tests/tools/thd_inspect.py` (all checksums,
parity and CRCs valid), and DTS / (E-)AC-3 clips with `subwoofa verify`.

## Naming

`sample_<channels FFmpeg decodes>_<codec>[_<details>].<ext>`

The channel count is what a decoder actually outputs (the bed), never the
height/object layout a marketing name or a source filename claims. Object
layouts such as 5.1.2, 7.1.4 or 9.1.6 are not stored in E-AC-3 JOC, TrueHD
Atmos or DTS:X streams as a channel layout; they are rendered by the receiver.
For E-AC-3 Atmos the name carries the JOC complexity index (the number of
objects coded) and the bitrate.

## Files

| File | Codec | Decodes to | Format | Notes |
|---|---|---|---|---|
| `sample_7.1_TrueHD.mka` | Dolby TrueHD | 7.1 | 48 kHz / 24-bit | Non-Atmos. 3 substreams: 2ch (0x31ea), 6ch (0x31eb), 8ch (0x31eb) with real downmix matrices. FFmpeg and truehdd decode it identically. Report: `sample_7.1_TrueHD.inspect.txt` |
| `sample_7.1_MLP_FBA_TrueHD_Atmos.mka` | Dolby TrueHD + Atmos | 7.1 fallback (+14 Atmos elements) | 48 kHz / 24-bit | 4 substreams: 2.0 downmix, 5.1, 7.1 downmix of the Atmos mix, and a 14-element Atmos presentation (sync 0x31ec). Report: `sample_7.1_MLP_FBA_TrueHD_Atmos.inspect.txt` |
| `sample_7.1_DTS-HD-MA.mka` | DTS-HD Master Audio | 7.1 | 48 kHz / 24-bit | Lossless; the main real-world input for the app |
| `sample_7.1_DTS-HD-MA_DTS-X.mka` | DTS-HD MA + DTS:X | 7.1 bed (+ objects) | 48 kHz / 24-bit | 42 s. DTS:X marker in all 3977 frames. FFmpeg decodes only the lossless 7.1 bed. Uploaded as "7.1.4"; a second upload ("DTS-X 7.1.4") carried the identical audio bitstream and was dropped as a duplicate |
| `sample_7.1_DTS-HD-HRA.mka` | DTS-HD High Resolution | 7.1 | 48 kHz | Lossy |
| `sample_5.1_DTS.mka` | DTS (core) | 5.1(side) | 48 kHz | Lossy |
| `sample_7.1_EAC3_DDPlus_Atmos_JOC16_1280k_a.mka` | E-AC-3 + JOC (DD+ Atmos) | 7.1 bed | 48 kHz, 1280 kbit/s | Blu-ray style: AC-3 5.1 core + E-AC-3 dependent substream adding the back pair. Was "Dolby Atmos TrueHD, E-AC-3 5.1.2" (contains no TrueHD) |
| `sample_7.1_EAC3_DDPlus_Atmos_JOC16_1280k_b.mka` | E-AC-3 + JOC | 7.1 bed | 48 kHz, 1280 kbit/s | Same structure. Was "Dolby Atmos TrueHD, E-AC-3 5.1.4" (contains no TrueHD) |
| `sample_7.1_EAC3_DDPlus_Atmos_JOC16_1280k_c.mka` | E-AC-3 + JOC | 7.1 bed | 48 kHz, 1280 kbit/s | Same structure. Was "Dolby Atmos TrueHD, E-AC-3 7.1.4" (contains no TrueHD). **a, b and c are not programme audio**: as FFmpeg n9.1 decodes them, each is 12 s of silence, then steady full-band noise on front left only (other channels below −95 dBFS), from a calibration part of the 2016 Dolby Atmos demo disc (title tag). Fine for decoder tests, not as listening material (Arc test 3, 2026-12-01) |
| `sample_5.1_EAC3_DDPlus_Atmos_JOC16_768k.mka` | E-AC-3 + JOC | 5.1(side) bed | 48 kHz, 768 kbit/s | Was `sample_7.1_EAC3_JOC_DDPlus_Atmos.mka`. Carries a `cover.png` attachment stream |
| `sample_5.1_EAC3_DDPlus_Atmos_JOC16_640k.mka` | E-AC-3 + JOC | 5.1(side) bed | 48 kHz, 640 kbit/s | Was "Dolby Atmos E-AC-3 5.1.2" |
| `sample_5.1_EAC3_DDPlus_Atmos_JOC12_448k_a.mka` | E-AC-3 + JOC | 5.1(side) bed | 48 kHz, 448 kbit/s | Streaming style. Was "Dolby Atmos E-AC-3 9.1.6" |
| `sample_5.1_EAC3_DDPlus_Atmos_JOC12_448k_b.mka` | E-AC-3 + JOC | 5.1(side) bed | 48 kHz, 448 kbit/s | Streaming style. Was "Dolby Atmos TrueHD, E-AC-3 7.1.2" (contains no TrueHD) |
| `sample_7.1_EAC3_DDPlus_384k.mka` | E-AC-3 (no Atmos) | 7.1 | 48 kHz, 384 kbit/s | Core + dependent substream. Was "Dolby Digital Plus E-AC-3 7.1" |
| `sample_5.1_EAC3_DDPlus_192k.mka` | E-AC-3 (no Atmos) | 5.1(side) | 48 kHz, 192 kbit/s | Was "Dolby Digital Plus E-AC-3 5.1" |
| `sample_5.1_AC3_SurroundEX_flagged_640k.ac3` | AC-3, Dolby Surround EX | 5.1(side), back centre matrixed into the surrounds | 48 kHz, 640 kbit/s | 15 s. bsid 6 with the EX flag set; FFmpeg reports matrix encoding "Dolby EX". Was "Dolby Digital Surround EX 6.1" |
| `sample_5.1_AC3_SurroundEX_unflagged_640k.ac3` | AC-3 | 5.1(side) | 48 kHz, 640 kbit/s | 15 s. bsid 8, no EX flag (matrix encoding "none"), so a receiver cannot know a back centre is matrixed in. A different encode from the flagged one, not the same audio. Was "Dolby Digital Surround EX 6.1 unflagged" |

No two files share audio: the E-AC-3 clips were compared packet by packet (no
shared packets), the AC-3 pair decodes to different PCM.

SHA-256:

```
7bc36b47923ff960cb2c373147a4cdb83a0975ba6805ab0d1261df56b26d5869  sample_7.1_TrueHD.mka
6f3efa19dca0d41bab2f25b0b51eb1e34bc41f211574847ac7652056c6e12db1  sample_7.1_MLP_FBA_TrueHD_Atmos.mka
2417139aeee789738951bd8eb83d6589bafcf3ecf16783f3c299b4209ed98c59  sample_7.1_DTS-HD-MA.mka
c676526d5376b2bcdbef3a7b767adb47d47b84937b92b86ac344b5307153f9bf  sample_7.1_DTS-HD-MA_DTS-X.mka
c7357d98417f589dc1f09cc4296c9bdfd1fea00d859572804714238b79648ff5  sample_7.1_DTS-HD-HRA.mka
f09d002dfd8f5e3d82a590f70c23fc78fb64a66c5a83c235e1c592d5ef6c376e  sample_5.1_DTS.mka
496a7863adafce3b1b5dda7f79d98f4e041ce9342197d49c6ec2caa1badb1a25  sample_7.1_EAC3_DDPlus_Atmos_JOC16_1280k_a.mka
fdcec3b40a8727a3799a27da26431e5bd539ba955f8cc3de053cdabbb293a97d  sample_7.1_EAC3_DDPlus_Atmos_JOC16_1280k_b.mka
bc16730297002e9bfeb4a1973386b7c102a9885ea66439e131a45267973f49fb  sample_7.1_EAC3_DDPlus_Atmos_JOC16_1280k_c.mka
22b872bc6ab016f97853c9d6c7b20b9ced9367682d96b2cd9638c9ed69ef6be5  sample_5.1_EAC3_DDPlus_Atmos_JOC16_768k.mka
26f29e2e340d538ccda91dd0e2f5d8b9b66b8abfc88534c95235c0df064fb109  sample_5.1_EAC3_DDPlus_Atmos_JOC16_640k.mka
563fd1e7a52168fb74c390f46c99ae75d78777b5b03389627071763340907797  sample_5.1_EAC3_DDPlus_Atmos_JOC12_448k_a.mka
809d0981674a44026734fafb2dcd4e566c9907f91bc6310144c2cda15e61b243  sample_5.1_EAC3_DDPlus_Atmos_JOC12_448k_b.mka
7670b8a9d7145e7de68a22f8526f989df6377271ec400976669aff81376a67f3  sample_7.1_EAC3_DDPlus_384k.mka
972b93fd22348c7c4aa365211b54cae42fd1f668990863fdbd445ccada9fcf16  sample_5.1_EAC3_DDPlus_192k.mka
7a3cfd9194a8c84c4dcc591f326e6dda8f3ba6af1895739d9e5fcaa21379e18a  sample_5.1_AC3_SurroundEX_flagged_640k.ac3
60b39a0d5a5b03112e1be4a06f4bbaecb6c7977074bd8ebbcaac229bdcb77c67  sample_5.1_AC3_SurroundEX_unflagged_640k.ac3
```
