# The `thdenc` library interface (frozen in step 7)

The app links the `thdenc` library and calls nothing else of the encoder.
Step 7 of `docs/ENCODER-PLAN.md` freezes this interface: from here on it only
grows, and every change that would break a caller is a new major version.
`encoder/thdenc/tests/interface.rs` uses every item below, so removing or
renaming one fails the build.

## What a caller uses

| Item | What it is |
|---|---|
| `Layout` | The channel layout and, with it, the order of the interleaved samples (the WAVE order of its channel mask). Mono, stereo, 2.1, 3.0, 3.1, 4.0 (L R C Cs), 4.1, quad, quad + LFE, 5.0, 5.1, 6.0, 6.1, 7.0, 7.1. |
| `Layout::ALL`, `Layout::channels`, `Layout::name`, `Layout::channel_mask`, `Layout::from_channel_mask` | Every layout; channels per frame; the name players show ("5.1", "quad"); the WAVE mask; the layout of a mask, or `Error::UnsupportedChannelMask` with the channels named. A source whose surround pair is the back pair has the same layout as one with the side pair. |
| `Config::new(layout, sample_rate, bit_depth)` and its fields `threads`, `total_frames`, `iir_prediction`, `decorrelation`, `max_fifo_delay_ms` | What to encode. Build it with `new` and set fields. `max_fifo_delay_ms` (added in step 8, default 75) is for test clips; the app leaves it alone. |
| `Encoder::new(config, sink)` | Checks the configuration and starts a stream at the sink's position. The sink is `Write + Seek`: `finish` goes back to fill in the peak rate and the arrival times. |
| `Encoder::write(samples)` | Interleaved samples, whole frames, any number per call. |
| `Encoder::finish()` | Writes the rest and returns a `Summary`. |
| `Encoder::on_progress(callback)`, `Progress` | Called once per restart interval (0.1 s of audio) and at the end. |
| `Encoder::cancel_handle()`, `CancelHandle` | Stops the encoder from another thread within about 0.1 s of audio per thread. |
| `Summary`, `DecoderBuffer` | Frames, padding, access units, bytes, peak rate, FIFO delay and the buffer each decoder needs. |
| `Error` | Why a call failed, with a message for the user (`Display`). |
| `VERSION` | The crate version. |

`Layout`, `Config`, `Progress`, `Summary` and `Error` are `#[non_exhaustive]`:
later versions may add layouts, fields and errors, so a `match` on them needs a
`_` arm and a `Config` is made with `Config::new`.

## Errors and what the app does with them

| Error | When | Is the stream usable? |
|---|---|---|
| `UnsupportedSampleRate`, `UnsupportedBitDepth`, `SampleRateTooHighForLayout`, `UnsupportedChannelMask` | The configuration or source cannot be carried: `Encoder::new` or `Layout::from_channel_mask`. Show the message and offer FLAC. | Nothing was written. |
| `PartialFrame`, `SampleOutOfRange` | One `write` call had bad input. The call takes nothing from it, and the encoder goes on with the next call. These are bugs in the caller. | Yes, if the caller recovers. |
| `NoAudio` | `finish` with no audio written. | No stream. |
| `DataRateTooHigh`, `DecoderBufferTooSmall`, `AccessUnitTooLarge` | The audio needs more than TrueHD's 18 Mbit/s for longer than the decoder's buffer carries it (full-scale noise, never real audio). `DecoderBufferTooSmall` only comes from `finish`. Offer FLAC. | No: delete the file. |
| `Cancelled` | The `CancelHandle` was used. | No: delete the file. |
| `Io` | The sink failed. | No. |
| `Aborted` | A call after one of the four rows above. | No. |

## What a caller can rely on

- The stream is the same, byte for byte, for any number of threads and any
  way of cutting the input into `write` calls.
- The widest presentation decodes to the input bit for bit; every layout of
  three channels or more also carries the downmixes listed with `Layout`.
- Every stream gets PASS with no warning from `tools/thdcheck`.
- Mono, stereo, 5.1 and 7.1 streams are byte for byte those of step 6 (the
  step 7 pull request checked 68 corpus files).
