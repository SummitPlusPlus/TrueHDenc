# Provenance of the encoder

`thdenc` is written clean-room (docs/ENCODER-PLAN.md, "Clean-room rules").
Every pull request that adds or changes encoder code names, per module, the
sources it was written from. A reviewer must be able to check that nothing
came from a source in the "run, never copy" list.

## Sources

**May be copied or adapted** (with credit):

| Source | Where | License |
|---|---|---|
| Dolby TrueHD (MLP) high-level bitstream description, 2018 | project files `research/truehd-specs/` | public document |
| Dolby TrueHD in ISO BMFF, 2019 | project files `research/truehd-specs/` | public document |
| Gerzon, Craven, Stuart, Law, Wilson: MLP lossless compression, AES Tokyo 1999 | project files `research/truehd-specs/` | paper |
| Our own research notes | `docs/research/` | this repository |
| Our checker `tools/thdcheck` | this repository | this repository |
| truehdd (`truehd` library) | https://github.com/truehdd/truehdd | Apache-2.0, credit in `NOTICE` |
| Microsoft WAVE / WAVE_FORMAT_EXTENSIBLE documentation, EBU Tech 3306 (RF64) | public | public documents (input reading only) |

**May be run, never copied**, and their source is not opened by encoder
threads: FFmpeg (`libavcodec/mlpenc.c` and the rest, LGPL), hz-mlp from
harlettizer (GPL-3), subwoofa (GPL-3). Their published notes may be read for
facts; a fact that exists only in their code is first written down in our own
words in `docs/research/` by a separate research thread.

## Per module

| Module | Step | Written from |
|---|---|---|
| `thdenc/src/lib.rs` | 0, 1 | Crate docs, `VERSION`, the error type. No codec knowledge beyond the limits named in the messages (Dolby 2018, §2.7 and §4.1). |
| `thdenc/src/bits.rs` | 1 | Dolby 2018, §3.2 (fields are bit counts, most significant bit first). |
| `thdenc/src/check.rs` | 1 | Dolby 2018, §4.1 (check nibble), §4.2.10 (major sync CRC), §4.6 (parity, substream CRC), §4.7.2 (restart header CRC, lossless check); the results agree with our checker's (`tools/thdcheck/src/crc.rs`). Tested on the first major sync of Dolby's 7.1 reference. |
| `thdenc/src/format.rs` | 1 | Dolby 2018, §4.2 (format_info, Tables 3 to 12, 15), §2.7 (18 Mbit/s, rate in 1/16 bit per sample). |
| `thdenc/src/sync.rs` | 1 | Dolby 2018, §3.3 and §4.2 to §4.3 (major_sync_info, channel_meaning). |
| `thdenc/src/restart.rs` | 1 | Dolby 2018, §3.3 and §4.7.2 (restart header, Table 20). High-resolution output timing field: the format as truehdd reads it (`truehd/src/utils/timing.rs`, Apache-2.0) and our checker follows (`tools/thdcheck/src/hires.rs`); the writer and its test decoder are our own code, no truehdd code was copied. |
| `thdenc/src/block.rs` | 1 | Block syntax as our checker reads it (`tools/thdcheck/src/substream.rs`); what to leave unsaid after a restart from Dolby's 7.1 reference (`docs/research/step1-bitstream-core.md` §2). |
| `thdenc/src/unit.rs` | 1 | Dolby 2018, §3.3, §4.1, §4.5 (substream directory), §4.6 (segment end, end-of-stream marker). |
| `thdenc/src/encoder.rs` | 1 | The plan's design section (two phases, progress, cancel); timing from Dolby 2018, §2.7 and §4.7.2 and `docs/research/strict-checker.md` (Dolby's schedule); `docs/research/step1-bitstream-core.md` §3. |
| `thdenc/tests/conformance.rs` | 1 | Our own tests; `thdcheck` is linked as a dev-dependency and judges the streams. It is not part of the encoder. |
| `thdenc-cli/src/main.rs` | 0, 1 | Argument parsing and the call into the library; no codec knowledge. |
| `thdenc-cli/src/wav.rs` | 0 | Microsoft's WAVE and WAVE_FORMAT_EXTENSIBLE documentation, EBU Tech 3306 (RF64). |

## Test bench

The harness (`tests/harness.py`) runs FFmpeg, truehdd, hz-mlp's test-tree
decoder, harlettizer and subwoofa as separate programs and compares their
output. `scripts/build-candidates.sh` writes a 15-line test target of our own
into the harlettizer checkout to expose its decoder; that checkout is built
outside this repository and nothing from it is committed here.
