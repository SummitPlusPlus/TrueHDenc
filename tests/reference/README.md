# Reference samples

Short (60 s) clips supplied by Chris from discs he owns, kept as format
references and as inputs for later conversion tests. All were checked on
2026-11-30 with FFmpeg n9.1 (full decode, zero errors) and, for TrueHD, with
`tests/tools/thd_inspect.py` (all checksums, parity and CRCs valid).

| File | Codec | Channels | Format | Notes |
|---|---|---|---|---|
| `sample_7.1_TrueHD.mka` | Dolby TrueHD | 7.1 | 48 kHz / 24-bit | Non-Atmos. 3 substreams: 2ch (0x31ea), 6ch (0x31eb), 8ch (0x31eb) with real downmix matrices. FFmpeg and truehdd decode it identically. Report: `sample_7.1_TrueHD.inspect.txt` |
| `sample_7.1_MLP_FBA_TrueHD_Atmos.mka` | Dolby TrueHD + Atmos | 7.1 bed + 16ch | 48 kHz / 24-bit | 4 substreams; substream 2 recodes all 8 channels (0..7), substream 3 is the Atmos 16-channel presentation (sync 0x31ec). Report: `sample_7.1_MLP_FBA_TrueHD_Atmos.inspect.txt` |
| `sample_7.1_DTS-HD-MA.mka` | DTS-HD Master Audio | 7.1 | 48 kHz / 24-bit | Lossless; the main real-world input for the app |
| `sample_7.1.4_DTS-HD-MA_DTS-X.mka` | DTS-HD MA + DTS:X | 7.1 bed + objects | 48 kHz / 24-bit | 42 s. DTS:X marker in all 3977 frames (subwoofa verify). FFmpeg decodes only the lossless 7.1 bed; the heights live in the DTS:X object data, which no open decoder renders |
| `sample_7.1_DTS-HD-HRA.mka` | DTS-HD High Resolution | 7.1 | 48 kHz | Lossy |
| `sample_5.1_DTS.mka` | DTS (core) | 5.1(side) | 48 kHz | Lossy |
| `sample_7.1_EAC3_JOC_DDPlus_Atmos.mka` | E-AC-3 + JOC (DD+ Atmos) | 5.1(side) bed | 48 kHz | FFmpeg decodes the 5.1 bed only (the 7.1 in the name is the Atmos render). Also carries a `cover.png` attachment stream |

SHA-256:

```
c676526d5376b2bcdbef3a7b767adb47d47b84937b92b86ac344b5307153f9bf  sample_7.1.4_DTS-HD-MA_DTS-X.mka
7bc36b47923ff960cb2c373147a4cdb83a0975ba6805ab0d1261df56b26d5869  sample_7.1_TrueHD.mka
6f3efa19dca0d41bab2f25b0b51eb1e34bc41f211574847ac7652056c6e12db1  sample_7.1_MLP_FBA_TrueHD_Atmos.mka
2417139aeee789738951bd8eb83d6589bafcf3ecf16783f3c299b4209ed98c59  sample_7.1_DTS-HD-MA.mka
c7357d98417f589dc1f09cc4296c9bdfd1fea00d859572804714238b79648ff5  sample_7.1_DTS-HD-HRA.mka
f09d002dfd8f5e3d82a590f70c23fc78fb64a66c5a83c235e1c592d5ef6c376e  sample_5.1_DTS.mka
22b872bc6ab016f97853c9d6c7b20b9ced9367682d96b2cd9638c9ed69ef6be5  sample_7.1_EAC3_JOC_DDPlus_Atmos.mka
```
