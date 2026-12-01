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
| ITU-R BS.775, Annex 4 (downward mixing of 3/2 to 2/0) | public | recommendation (the stereo downmix equations) |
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
| `thdenc/src/format.rs` | 1, 3, 4, 6 | Dolby 2018, §4.2 (format_info, Tables 3 to 12, 15), §2.7 (18 Mbit/s, rate in 1/16 bit per sample). Step 3: the 5.1 row (assignment 0x0F, `substream_info` 0x3C, two substreams) from Tables 4 to 10, 14 and 15 and from Dolby's 7.1 reference. Step 4: the 7.1 row (assignment 0x4F, `substream_info` 0x7C, three substreams, 6ch modifier 1) from Tables 6, 9, 10, 14 and 15 and from Dolby's 7.1 reference (`tests/reference/sample_7.1_TrueHD.inspect.txt`); the WAVE channel order from Microsoft's WAVE_FORMAT_EXTENSIBLE documentation; no 7.1 above 96 kHz from the disc rules in `docs/research/truehd-atmos-survey.md`. Step 6: the mix levels from Dolby 2018, §4.3 and the values Dolby's 7.1 reference carries (`docs/research/step6-timing-and-buffers.md` §5). |
| `thdenc/src/sync.rs` | 1, 3, 4, 6 | Dolby 2018, §3.3 and §4.2 to §4.3 (major_sync_info, channel_meaning). Step 6: mix levels written. |
| `thdenc/src/restart.rs` | 1, 3 | Dolby 2018, §3.3 and §4.7.2 (restart header, Table 20). High-resolution output timing field: the format as truehdd reads it (`truehd/src/utils/timing.rs`, Apache-2.0) and our checker follows (`tools/thdcheck/src/hires.rs`); the writer and its test decoder are our own code, no truehdd code was copied. |
| `thdenc/src/block.rs` | 1, 2, 3 | Block header syntax as our checker reads it (`tools/thdcheck/src/substream.rs`: decoding parameters, channel parameters, filter and IIR state fields); what to leave unsaid and that an IIR filter is sent with its state from Dolby's two references (`docs/research/step1-bitstream-core.md` §2, `docs/research/step2-lossless-coding.md` §1). Step 3: the matrix, output shift and quantiser step fields of the block that follows a restart header, in the checker's order. |
| `thdenc/src/matrix.rs` | 3, 4 | Step 4: `Matrix::invert` is the inverse of the decoder's arithmetic below, our own. Primitive matrices: AES paper, §4.1 and Figure 4. The field syntax of both sync words and the decoder's arithmetic (shift by 14, mask by the quantiser step, add the bypassed bit): our checker (`tools/thdcheck/src/substream.rs`, `read_matrix_params`, `rematrix`), checked against Dolby 2018, Table 20 for which sync word has which syntax. |
| `thdenc/src/decorrelate.rs` | 5 | A channel stored as the error of predicting it from other channels, by a matrix with −1 on its destination: AES paper, §4.1 (lossless matrixing), and the form Dolby's own lossless matrices have (`docs/research/step3-surround-fold.md` §1). The least-squares solution by Cholesky and the covariance method for the whitening filters: Makhoul 1975. Fitting the weights on whitened signals weighted by the bits each stretch costs, fitting twice, pricing a channel with a short version of the coder and the thresholds are our own (`docs/research/step5-size-and-speed.md` §3). |
| `thdenc/src/fold.rs` | 3, 4, 5 | Step 5: prediction weights inside the matrices that restore the sums, chains restored from the highest channel down, lower presentations as cascades that undo the predictions, the grain of the weights and the handling of the 8-matrix limit are our own (`docs/research/step5-size-and-speed.md` §2), within the matrix arithmetic of `matrix.rs`; the limit of 8 matrices is what FFmpeg's decoder accepts when run (`docs/ENCODER-PLAN.md`). Step 4: three substreams with a 5.1 downmix in the first two, and lower presentations that get an output shift of their own with halved coefficients: Dolby's 7.1 reference (its inspection report and `docs/research/step3-surround-fold.md` §1). What Dolby's own downmixes are was measured by least squares on FFmpeg's decodes of that reference (`docs/research/step4-seven-one.md` §1): the 5.1 downmix adds side and back surround at full weight as that stream does. Its gain of 1/2, the stereo gain 5,249/16,384, the order in which sums are undone and the generic inversion are our own (same note, §2 to §4). Step 3: the idea of a downmix carried in the first substream and undone by lossless matrices: AES paper, §4.1 and §7.1 (Figures 16 and 17) and Dolby's 7.1 reference as our debug build of the checker prints it (`docs/research/step3-surround-fold.md` §1: −1 on the destination, 181/256 for −3 dB, the output shift as headroom, coefficients of the lower presentation scaled to undo it). The downmix equations: ITU-R BS.775, Annex 4. The gain 6,786/16,384, halving with a bypassed LSB when there are no spare low bits, and the choice per restart interval are our own (same note, §2 and §3). |
| `thdenc/src/entropy.rs` | 2 | The three code books and the rule that turns code, LSBs and offset into a residual: copied from our checker (`tools/thdcheck/src/substream.rs`, `huff_tables`, `read_block_data`, `read_decoding_params`). The principle (a choice of codes per block, plain bits below them) is in the AES paper, §4.5. The search for the cheapest coding is our own; that an offset goes with plain coding only is what Dolby's references show (step 2 note §1). |
| `thdenc/src/predict.rs` | 2, 5 | Step 5: where a filter fails (`try_residuals`) and the two fixed predictors "last sample" and "straight line" (first and second differences, textbook) are our own. The filter arithmetic of a decoder: our checker (`filter_channel`). That an encoder may use FIR and IIR prediction, eighth order in all: AES paper, §4.3. Filter design: least squares by the covariance method with a Cholesky solution (Makhoul 1975), the IIR part by the two-stage fit of Hannan and Rissanen (1982). Rounding one coefficient at a time and solving again for the rest, and the trace of white noise that keeps a tone's higher orders solvable, are our own (step 2 note §3). |
| `thdenc/src/coder.rs` | 2, 3, 5 | Step 5: a quantiser step per channel given by the presentation; a unit cut in two blocks at a jump, within Dolby 2018, §2.4 (a block has at least eight samples) and at most two blocks per unit as Dolby's references have; offering a dropped filter again: our own (`docs/research/step5-size-and-speed.md` §4). The shape of a restart interval (8 samples unpredicted, then the first filter; one block per later unit; quantiser step for unused low bits; `max_lsbs` and `max_bits` as the interval's exact maxima) from Dolby's two references (step 1 note §2, step 2 note §1). Choosing filters and codes by counting bits is our own (step 2 note §2). Step 3: a substream takes its presentation's matrices, output shift, quantiser steps and bypassed bits as given (`Presentation`); where the bypassed bits sit in the block data is from our checker (`read_block_data`). The padded last unit of a stream is written as two blocks, audio and then zeros without a filter: our own, within Dolby 2018, §2.4 (a block has at least eight samples) and §4.6.4 (step 3 note §4). |
| `thdenc/src/unit.rs` | 1 | Dolby 2018, §3.3, §4.1, §4.5 (substream directory), §4.6 (segment end, end-of-stream marker). |
| `thdenc/src/encoder.rs` | 1, 2, 3, 4, 5, 6 | Step 5: restart intervals coded on scoped threads and written in order (Rust standard library; that an interval stands alone is Dolby 2018, §4.7.2); stereo prediction through `decorrelate.rs`. The plan's design section (two phases, progress, cancel); timing from Dolby 2018, §2.7 and §4.7.2 and `docs/research/strict-checker.md` (Dolby's schedule); `docs/research/step1-bitstream-core.md` §3. Step 2: a restart interval is buffered and coded as a whole (`coder.rs`). Step 3: one segment per substream in every access unit, a lossless check and `max_bits` per presentation (Dolby 2018, §4.7.2; both are what Dolby's references carry, step 2 note §1). Step 4: which channels each of three substreams stores (0 to 1, 2 to 5, 6 to 7), from Dolby's 7.1 reference. Step 6: the sizes of every unit go to `schedule.rs`, and `finish` writes the peak rate and corrects the arrival times. |
| `thdenc/src/schedule.rs` | 6 | Dolby 2018, §2.6 and §2.7 (FIFO model, peak rate, 120,000 bytes); the arrival schedule measured on Dolby's references (`docs/research/strict-checker.md` §1); the 75 ms delay, the quarter-frame step, the 30,000 / 90,000 / 120,000-byte decoder limits and the rule that the last unit arrive within its own delay as truehdd's verifier states them (`truehd/src/structs/block.rs`, `access_unit.rs`, `utils/fifo.rs`, Apache-2.0; rules read, no code copied), and our checker's FIFO count (`tools/thdcheck/src/timing.rs`). The backward recursion, the search for the peak and the header patches are our own. |
| `thdenc/tests/conformance.rs` | 1, 2, 3, 4, 5 | Our own tests; `thdcheck` is linked as a dev-dependency and judges the streams. It is not part of the encoder. |
| `thdenc-cli/src/main.rs` | 0, 1, 3, 4, 5 | Argument parsing and the call into the library; no codec knowledge. |
| `thdenc-cli/src/wav.rs` | 0 | Microsoft's WAVE and WAVE_FORMAT_EXTENSIBLE documentation, EBU Tech 3306 (RF64). |

## Test bench

The harness (`tests/harness.py`) runs FFmpeg, truehdd, hz-mlp's test-tree
decoder, harlettizer and subwoofa as separate programs and compares their
output. `scripts/build-candidates.sh` writes a 15-line test target of our own
into the harlettizer checkout to expose its decoder; that checkout is built
outside this repository and nothing from it is committed here.
