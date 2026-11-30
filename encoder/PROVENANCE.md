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
| J. Makhoul, "Linear prediction: a tutorial review", Proc. IEEE 63 (1975) | public | paper (covariance method, Cholesky solution) |
| E. J. Hannan, J. Rissanen, "Recursive estimation of mixed autoregressive-moving average order", Biometrika 69 (1982) | public | paper (two-stage least-squares fit of a filter with poles and zeros) |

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
| `thdenc/src/block.rs` | 1, 2 | Block header syntax as our checker reads it (`tools/thdcheck/src/substream.rs`: decoding parameters, channel parameters, filter and IIR state fields); what to leave unsaid and that an IIR filter is sent with its state from Dolby's two references (`docs/research/step1-bitstream-core.md` §2, `docs/research/step2-lossless-coding.md` §1). |
| `thdenc/src/entropy.rs` | 2 | The three code books and the rule that turns code, LSBs and offset into a residual: copied from our checker (`tools/thdcheck/src/substream.rs`, `huff_tables`, `read_block_data`, `read_decoding_params`). The principle (a choice of codes per block, plain bits below them) is in the AES paper, §4.5. The search for the cheapest coding is our own; that an offset goes with plain coding only is what Dolby's references show (step 2 note §1). |
| `thdenc/src/predict.rs` | 2 | The filter arithmetic of a decoder: our checker (`filter_channel`). That an encoder may use FIR and IIR prediction, eighth order in all: AES paper, §4.3. Filter design: least squares by the covariance method with a Cholesky solution (Makhoul 1975), the IIR part by the two-stage fit of Hannan and Rissanen (1982). Rounding one coefficient at a time and solving again for the rest, and the trace of white noise that keeps a tone's higher orders solvable, are our own (step 2 note §3). |
| `thdenc/src/coder.rs` | 2 | The shape of a restart interval (8 samples unpredicted, then the first filter; one block per later unit; quantiser step for unused low bits; `max_lsbs` and `max_bits` as the interval's exact maxima) from Dolby's two references (step 1 note §2, step 2 note §1). Choosing filters and codes by counting bits is our own (step 2 note §2). |
| `thdenc/src/unit.rs` | 1 | Dolby 2018, §3.3, §4.1, §4.5 (substream directory), §4.6 (segment end, end-of-stream marker). |
| `thdenc/src/encoder.rs` | 1, 2 | The plan's design section (two phases, progress, cancel); timing from Dolby 2018, §2.7 and §4.7.2 and `docs/research/strict-checker.md` (Dolby's schedule); `docs/research/step1-bitstream-core.md` §3. Step 2: a restart interval is buffered and coded as a whole (`coder.rs`). |
| `thdenc/tests/conformance.rs` | 1, 2 | Our own tests; `thdcheck` is linked as a dev-dependency and judges the streams. It is not part of the encoder. |
| `thdenc-cli/src/main.rs` | 0, 1 | Argument parsing and the call into the library; no codec knowledge. |
| `thdenc-cli/src/wav.rs` | 0 | Microsoft's WAVE and WAVE_FORMAT_EXTENSIBLE documentation, EBU Tech 3306 (RF64). |

## Test bench

The harness (`tests/harness.py`) runs FFmpeg, truehdd, hz-mlp's test-tree
decoder, harlettizer and subwoofa as separate programs and compares their
output. `scripts/build-candidates.sh` writes a 15-line test target of our own
into the harlettizer checkout to expose its decoder; that checkout is built
outside this repository and nothing from it is committed here.
