# thdcheck

A strict conformance checker for Dolby TrueHD streams. It reads a stream,
decodes every presentation in it, and reports each place where the stream
breaks a rule, with the rule's source.

It exists because a stream can pass every open-source check and still stay
silent on a Dolby decoder. `truehdd verify` rates clip A of Arc test 1 as
conformant; the Arc Ultra played nothing. An encoder for this project is done
when `thdcheck` says PASS, not before.

## Use

```bash
cargo build --release --manifest-path tools/thdcheck/Cargo.toml
tools/thdcheck/target/release/thdcheck movie.mkv        # or .mka, .m2ts, .thd
```

A raw stream (`.thd`, `.truehd`, `.mlp`) is read directly. Anything else is
passed through `ffmpeg -c copy -f truehd` first, so an `ffmpeg` has to be on the
path, in `$FFMPEG`, or named with `--ffmpeg`.

| Option | Meaning |
|---|---|
| `--json` | Print the report as JSON |
| `--examples N` | Examples shown per rule (default 3) |
| `--track N` | Audio track to take from a container (default 0) |
| `--ffmpeg PATH` | The ffmpeg to use for containers |
| `--rules` | List every rule with its severity and source |

It has no dependencies and checks a 60-second 7.1 stream in about 2 seconds.

## Verdict

| Verdict | Exit status | Meaning |
|---|---|---|
| PASS | 0 | No errors, no warnings. This is the bar for our encoder |
| PASS WITH WARNINGS | 1 | Legal as far as the published rules go, but not what Dolby's encoder writes |
| FAIL | 2 | At least one error |
| (none) | 3 | The input could not be read |

A finding is an **error** when the stream breaks a rule Dolby published, when
it cannot be decoded as it stands (including faults `truehdd` treats as fatal),
or when the Arc Ultra has gone silent on exactly that fault. It is a
**warning** when only `truehdd` requires it, or when the stream is legal but
differs from every stream Dolby's encoder (DEE) has given us. A **note**
describes the stream without judging it.

The report also lists what was measured: the major sync fields, each substream,
the presentations `substream_info` declares next to the ones the channel ranges
actually give, the lossless-check count and PCM MD5 of every decoded
presentation, and the timing and FIFO figures.

## What it checks beyond `truehdd verify`

- **The layout claim against the stream.** `substream_info` is decoded with
  Dolby's Tables 13 to 16 and compared with the substreams present, the channels
  each presentation really decodes to, and the 6ch and 8ch channel assignments.
  This is what catches clips A, B and D1.
- **Every presentation, not only the widest.** The 2ch, 6ch and 8ch
  presentations are each decoded and compared with their own `lossless_check`
  words. Clip B is lossless at 7.1 and fails 261 of 562 checks in its 2ch
  presentation and 90 in its 6ch one (FFmpeg agrees when asked for those
  presentations).
- **Restart points.** The prediction filter state is cleared at every restart
  header, so a stream that leans on samples from before the restart fails its
  lossless check. Dolby's streams pass with the state cleared.
- **Dolby's encoder schedule.** Every access unit of both Dolby references
  arrives exactly as late as its presentation time and `peak_data_rate` allow.
  The checker tests each unit against that schedule
  (`docs/research/strict-checker.md`).
- **Folds.** A lower presentation that is just the first channels of the higher
  one, while the other channels carry signal, is reported: Dolby's streams
  carry real downmixes.
- **The published limits as written**: four blocks per segment under 0x31EA and
  two under 0x31EB and 0x31EC, major sync spacing, the 18 Mbit/s limit, the
  sync word permitted per substream, reserved bits, EXTRA_DATA framing, the
  end-of-stream marker.

Checks, parity, CRCs, the high-resolution output timing field and the
per-presentation FIFO model are also here, and give the same figures as
`truehdd verify` on all our clips.

The timing field starts with five 0 bits, one per restart header, so a stream
of five or fewer restart headers that never sets the bit has not skipped the
field. `restart.hires-output-timing` reports "not written" from the sixth
header on.

## What it does not check

Use `truehdd verify` next to it for these:

- Dynamic range control data (the DRC words in the substream directory and the
  heavy DRC field), beyond their framing.
- The audio of a 16-channel (Atmos, 0x31EC) substream. Its syntax is parsed to
  the last bit of every segment and its check words are verified, but it is not
  decoded, so its lossless check is not tested (`decode.not-verified`).
- Seamless-branch rules and which disc formats a stream is legal for.
- MLP streams from DVD-Audio (format sync 0xF8726FBB).
- Anything outside the audio track: the Matroska or MAT packing.

## Tests

```bash
cargo test --release --manifest-path tools/thdcheck/Cargo.toml
```

`tests/clips.rs` needs `ffmpeg` to read the references. It checks that

- both Dolby streams in `tests/reference/` pass with no warning, decode to the
  PCM FFmpeg decodes and give the FIFO figures `truehdd verify` gives;
- the streams of Arc tests 1 and 2 (`tests/fixtures/`) fail or warn for the
  reasons those tests found;
- a Dolby stream damaged in one known place is reported under the rule for that
  place;
- no random damage makes the checker crash.

## Rules

`thdcheck --rules` prints this list. "Dolby 2018" is the *Dolby TrueHD (MLP)
high-level bitstream description*, "Dolby 2019" is *Dolby TrueHD in ISO BMFF*;
both are in the project files under `research/truehd-specs/`. truehdd file
names refer to `truehd/src/` at commit 3918612, FFmpeg ones to `libavcodec/` at
n9.1.

### Error

| Rule | What it requires | Source |
|---|---|---|
| `au.length` | access_unit_length must describe a complete access unit | Dolby 2018, §4.1.2 |
| `au.check-nibble` | the nibbles of the MLP sync and substream directory must XOR to 0xF | Dolby 2018, §4.1.1 |
| `au.first-major-sync` | the stream must start with a major sync | Dolby 2018, §5.1 |
| `sync.interval` | major syncs must be 8 to 128 access units apart (the first two units may both carry one) | Dolby 2018, §2.5, §5.1 |
| `sync.signature` | signature must be 0xB752 | Dolby 2018, §4.2.3 |
| `sync.crc` | major_sync_info_CRC must match | Dolby 2018, §4.2.10 |
| `sync.sample-rate` | audio_sampling_frequency must be a defined code | Dolby 2018, Table 3 |
| `sync.constant-fields` | sample rate, channel modifiers and assignments, substream count and substream_info must not change | Dolby 2019, §2.6 |
| `sync.peak-rate-limit` | peak_data_rate must not declare more than 18 Mbit/s | Dolby 2018, §2.7 |
| `sync.channel-assignment` | channel assignments must not allocate more than six / eight channels or use reserved bits | Dolby 2018, Tables 7, 10, 11 |
| `sync.extra-channel-meaning` | a 16-channel presentation needs 16ch_channel_meaning in the major sync | Dolby 2018, §4.2.9 |
| `layout.substream-info-illegal` | substream_info must not use an illegal 6ch or 8ch code | Dolby 2018, Tables 14, 15 |
| `layout.substream-count` | the substreams present must be exactly the ones substream_info puts in a presentation | Arc Ultra, arc-test-2.md (clip D1); truehdd sync.rs |
| `layout.extended-info` | extended_substream_info and substream_info must be a permitted pair | Dolby 2018, Tables 13, 16 |
| `layout.presentation-channels` | a presentation must not decode to more channels than its decoder class (2, 6, 8, 16) | Dolby 2018, §4.2.9, Tables 7, 10 |
| `layout.assignment-mismatch` | format_info's channel assignment must match the channels the presentation decodes to | Dolby 2018, §4.2.2 |
| `layout.copy-assignment` | a presentation declared as a copy must not claim a different channel assignment than its source | Dolby 2018, §4.2.2, Table 15 |
| `layout.channel-ranges` | the substreams of a presentation must carry channel ranges that join without gaps or overlaps from channel 0 | decoders, FFmpeg mlpdec.c, truehdd verify (disc rules) |
| `restart.presence` | every substream starts with a restart header in a major sync unit, and only there | Dolby 2018, §2.5, §4.5.2 |
| `restart.sync-word` | restart_sync_word must be the one permitted for the substream | Dolby 2018, Table 20 |
| `restart.crc` | restart_header_CRC must match | Dolby 2018, §4.7.2 |
| `restart.output-timing-mismatch` | output_timing must be the same in every substream of an access unit | Dolby 2018, §2.7 |
| `restart.output-timing-sequence` | output_timing must be the sample number of the block it starts, so it advances one frame per access unit | Dolby 2018, §4.7.2 |
| `restart.ch-assign` | ch_assign must be a permutation of the matrix channels | decoders, FFmpeg mlpdec.c, truehdd restart_header.rs |
| `restart.channels` | channel numbers in the restart header must be in range for the sync word | decoders, FFmpeg mlpdec.c, truehdd restart_header.rs |
| `restart.lossless-check` | lossless_check must match the PCM this checker decoded for the presentation | decoders, FFmpeg mlpdec.c, truehdd restart_header.rs |
| `block.syntax` | the substream segment must parse | decoders, FFmpeg mlpdec.c |
| `block.count` | at most four blocks per segment under 0x31EA, two under 0x31EB and 0x31EC | Dolby 2018, §4.6.1 |
| `block.size` | a block holds 8 samples to one frame, and a segment's blocks add up to exactly one frame | Dolby 2018, §2.4, §2.5 |
| `block.huff-lsbs` | huff_lsbs must not exceed max_lsbs from the restart header (or 24) | truehdd, block.rs, channel.rs (fatal); clip B2 drops out on the Arc, arc-test-2.md |
| `block.quant-step` | quantiser step size must not exceed huff_lsbs | decoders, FFmpeg mlpdec.c, truehdd block.rs |
| `block.output-shift` | output_shift must be 0 to max_shift | truehdd, block.rs; FFmpeg mlpdec.c |
| `block.filter` | prediction filter parameters must be within the decoder's limits | decoders, FFmpeg mlpdec.c, truehdd filter.rs |
| `block.matrix` | primitive matrix parameters must be within the decoder's limits | decoders, FFmpeg mlpdec.c, truehdd matrix.rs |
| `block.sample-range` | a decoded residual must fit 24 bits | truehdd, block.rs (Huffman saturation) |
| `segment.length` | the blocks must end exactly where the substream directory says the segment ends | decoders, FFmpeg mlpdec.c, truehdd substream.rs |
| `segment.parity` | substream_parity must match | Dolby 2018, §4.6.6 |
| `segment.crc` | substream_CRC must match | Dolby 2018, §4.6.7 |
| `segment.terminator` | the end-of-stream marker must be well formed, in every substream, in the last access unit only | Dolby 2018, §4.6.2-4.6.5 |
| `extra-data.framing` | EXTRA_DATA must have a valid length nibble, length and parity | Dolby 2018, §4.8 |
| `timing.input-order` | input_timing must increase from one access unit to the next | Dolby 2018, §2.7 |
| `timing.rate-limit` | size[n] / (input_timing[n+1] - input_timing[n]) must not exceed 18 Mbit/s | Dolby 2018, §2.7 |
| `timing.peak-exceeded` | no access unit may arrive faster than the declared peak_data_rate allows | Dolby 2018, §4.2.6 |
| `timing.underrun` | an access unit must not arrive after its presentation time | Dolby 2018, §2.6 |
| `timing.fifo-overflow` | the decoder FIFO must never hold more than 120,000 bytes | Dolby 2018, §2.7 |
| `timing.constant-delay-flag` | flags bit 15 says the FIFO delay is constant, so it must be | Dolby 2018, Table 12 |

### Warning

| Rule | What it requires | Source |
|---|---|---|
| `au.false-sync` | a minor sync must not start its directory with 0xF872 | Dolby 2018, §4.5.2 |
| `sync.reserved-bits` | reserved bits of the major sync should be zero | Dolby 2018, §3.3, Table 12 |
| `sync.multichannel-type` | 6ch/8ch_multichannel_type must be 0 | Dolby 2019, §3.1 |
| `sync.flags` | flags bit 11 is only allowed with more than six channels in the 8-channel presentation | Dolby 2018, Table 12 |
| `layout.substream-info-reserved` | bits 1-0 of substream_info are reserved and should be zero | Dolby 2018, §4.2.9 |
| `layout.copy-mismatch` | an 8ch presentation declared as a copy of the 6ch one must name the substreams the 6ch one uses | Dolby 2018, Table 15 |
| `restart.sync-word-substream1` | substream 1 may use 0x31EA only when it completes the 6ch presentation | truehdd, restart_header.rs |
| `restart.max-bits` | the two max_bits fields must be equal | truehdd, restart_header.rs |
| `restart.reserved-bits` | reserved bits of the restart header should be zero | Dolby 2018, §3.3.8 |
| `restart.hires-output-timing` | the high-resolution output timing field must be well formed, continuous and equal in all substreams | truehdd, utils/timing.rs |
| `block.max-bits` | decoded samples must fit the max_bits the restart header declares | truehdd, process/decode.rs |
| `extra-data.padding` | padding after the last substream should be all zeros | truehdd, extra_data.rs |
| `timing.peak-mismatch` | peak_data_rate should be the rate the stream is scheduled to: reached, or at least holding some access unit back | DEE profile, Dolby 2018 §4.2.6; docs/research/strict-checker.md |
| `timing.latency-low` | an access unit must arrive at least one frame before its presentation time | truehdd, block.rs (LatencyTooLow) |
| `timing.latency-high` | FIFO delay must not exceed 75 ms | truehdd, block.rs (LatencyTooHigh); MLP AES 1999 |
| `timing.input-gap` | input_timing steps must be between a quarter frame and 75 ms | truehdd, access_unit.rs (TimingTooShort, TimingTooLong) |
| `timing.fifo-presentation` | the 2ch and 6ch decoders' FIFOs must stay within 30,000 and 90,000 bytes | truehdd, utils/fifo.rs |
| `timing.dee-schedule` | each access unit should arrive as late as the peak rate and its presentation time allow, as in Dolby's encoder, but never less than a quarter frame before the next | DEE profile, docs/research/strict-checker.md |
| `fold.not-a-downmix` | a lower presentation should be a downmix of the higher one, not its first channels unchanged | DEE profile, docs/research/phase1-findings.md §1 |

### Info

| Rule | What it requires | Source |
|---|---|---|
| `sync.metadata-varies` | channel_meaning values change during the stream | Dolby 2018, §4.3 |
| `restart.error-protect` | error_protect is set (block_data_bits and block_header_CRC present) | Dolby 2018, §4.7.2 |
| `segment.no-crc` | a substream carries no parity and CRC | Dolby 2018, §4.5.3 |
| `segment.no-terminator` | the stream has no end-of-stream marker (normal for an excerpt) | Dolby 2018, §4.6.2 |
| `decode.not-verified` | a substream was parsed but its audio was not decoded | decoders, truehdd matrix.rs |

## Sources

The stream layout down to the restart header comes from Dolby's two public
documents. They stop there. The block syntax, the Huffman tables, the
prediction filters, the matrices and the lossless check follow what the open
decoders agree on: FFmpeg's `mlpdec.c` (LGPL-2.1) and truehdd (Apache-2.0),
which also supplied the 0x31EC syntax, the high-resolution output timing field
and the per-presentation FIFO limits. The code is written for this project and
copies neither.
