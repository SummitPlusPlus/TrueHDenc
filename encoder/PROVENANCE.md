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
| `thdenc/src/lib.rs` | 0 | Skeleton only: crate docs, `VERSION`, a placeholder error. No codec knowledge. |
| `thdenc-cli/src/main.rs` | 0 | Argument parsing; no codec knowledge. |
| `thdenc-cli/src/wav.rs` | 0 | Microsoft's WAVE and WAVE_FORMAT_EXTENSIBLE documentation, EBU Tech 3306 (RF64). |

## Test bench

The harness (`tests/harness.py`) runs FFmpeg, truehdd, hz-mlp's test-tree
decoder, harlettizer and subwoofa as separate programs and compares their
output. `scripts/build-candidates.sh` writes a 15-line test target of our own
into the harlettizer checkout to expose its decoder; that checkout is built
outside this repository and nothing from it is committed here.
