# Build plan: our own Rust TrueHD encoder

**Status: phases A (steps 0 to 2) and B (steps 3 and 4) released by Chris on 2026-11-30, phase C (steps 5 and 6) on 2026-12-01. Phase D waits for its own GO.**

Chris chose option B on 2026-11-30: write our own TrueHD encoder in Rust instead of
extending hz-mlp or patching FFmpeg. This file is the working copy of the plan for
the threads that build it. The version Chris reads is the document
[Build plan: our own Rust TrueHD encoder](https://claude.ai/artifact/EjtqqNaU29T7tECSAnD83o);
keep the two in step when either changes.

## In short

We write the encoder as a Rust library called `thdenc`, in ten steps. Each step is
one short thread with a gate that can be measured, and the next step starts only
when that gate is met.

- **Done means:** `tools/thdcheck` returns PASS with no warning on every stream we
  write, every presentation (2.0, 5.1, 7.1) decodes identically in three decoders,
  and the Arc Ultra plays our 7.1 as Dolby TrueHD 7.1 without dropouts.
- **Estimate:** 6 to 10 hours of agent work, 3.5 to 6 of them on Fable 5.2
  (roughly 22 to 38 % of Chris's weekly Fable limit). One data point stands behind
  it, see [Budget](#budget).
- **Chris:** a GO for each of four [phases](#phases-chris-gives-the-go-for), and
  two listening tests of about 15 minutes (an early one after step 4, Arc test 3
  after step 8).
- **Change to `docs/PLAN.md`:** FFmpeg stays unpatched and only decodes and muxes.
  The app links the encoder as a library instead of calling a patched ffmpeg.

## Phases Chris gives the GO for

Chris wants to release the work phase by phase to keep an eye on the budget
(2026-11-30). The ten steps are grouped into four phases. Each phase ends with
something concrete and a budget report, and the next phase waits for his GO.

| Phase | Steps | What exists at the end | Work time | Share of weekly Fable limit |
|---|---|---|---|---|
| A Foundation | 0, 1, 2 | Test bench, CI, and a lossless mono and stereo encoder that passes three decoders | 1 h 50 to 2 h 45 | 8 to 12 % |
| B Surround | 3, 4 | 5.1 and 7.1 with the right layout and real folds, plus a clip for the early Arc check | 1 h 15 to 2 h 15 | 7.5 to 13.5 % |
| C Dolby grade | 5, 6 | Size measured against Dolby's own stream, Dolby timing, `thdcheck` PASS with no warning | 1 h 40 to 3 h | 6 to 12 % |
| D Release | 7, 8, 9 | All layouts, the Windows build, the Arc test 3 kit and the final listening test | 1 h 15 to 2 h | none, all on Opus 5.5 |

The report after each phase gives the real work time and the share of the limit
it used next to these estimates, and a corrected estimate for what is left.
Inside a phase each step starts as soon as the one before it has met its gate.
No thread starts a step of a phase Chris has not released.

## What we start from

Measured in this repo or on the Arc; details in `docs/research/`.

| Fact | Source |
|---|---|
| The Arc builds its presentation from `substream_info`. Dolby's own 7.1 with only that byte set to 0x3C is silent. 7.1 needs three substreams and 0x7C. | Arc test 2, clips D0 and D1 (`arc-test-2.md`) |
| Dolby's 7.1 layout: substream 0 carries a stereo fold (sync 0x31EA), substream 1 adds channels 2 to 5 for 5.1 (0x31EB), substream 2 adds channels 6 and 7 for 7.1 (0x31EB). Folds are built with primitive matrices. Major sync every 128 access units, at most 2 blocks per segment. | Dolby 7.1 reference, `phase1-findings.md`, `strict-checker.md` |
| Dolby's arrival schedule is an exact formula; all 71,935 access units of both references follow it. | `strict-checker.md` §1 |
| One decode fault (`huff_lsbs` above `max_lsbs`) is enough for dropouts on the Arc. | Arc test 2 clip B2, `strict-checker.md` §2 |
| `thdcheck` decodes every presentation and tests about 70 rules. Both Dolby references pass clean; every clip that was silent or dropped out fails. | `tools/thdcheck/README.md` |
| Dolby's streams can be entered at every restart point, so no filter may run across a restart. | `strict-checker.md` §6 |

Not settled, and treated as open:

- **How Dolby's encoder picks the peak rate.** Swift_TrueHD and harlettizer report
  "the lowest peak that keeps the delay within 75 ms" (3,600 samples at 48 kHz).
  Our references are excerpts and can neither confirm nor refute it.
- **How a Dolby stream starts and ends.** Both references are cut from one minute
  into their titles. harlettizer's notes say its Dolby reference starts with a
  reserve of 60 samples; not checked by us.
- **How close to Dolby's size we get with folds.** hz-mlp's notes
  (`docs/mlp.md` at commit `d3eceec`) report 1.0035 × a Dolby stream without folds
  and 6 to 11 % more with folds, on an Atmos programme. Not measured by us; step 0
  measures our own baseline.

Two traps for the folds, from hz-mlp's notes:

- A fold can push stored samples past 24 bits on loud material; a decoder then
  refuses the stream. hz-mlp writes such programmes without folds. We must always
  carry folds (`fold.not-a-downmix`), so the headroom has to be designed in.
  Dolby's 7.1 reference shows scale factors of about 1.78 in its 5.1 rows
  (`tests/reference/sample_7.1_TrueHD.inspect.txt`), which we read as headroom
  for the folds. *Step 3 checked that reading and it was wrong: Dolby's
  headroom is the output shift of the widest presentation, which uses the
  spare low bits of a 20-bit master, and 1.78 is the 5.1 downmix gain of 0.89
  doubled to undo one bit of that shift. Our design uses the shift where the
  audio has spare bits and a bypassed LSB where it has none
  (`docs/research/step3-surround-fold.md`).*
- FFmpeg's decoder reads at most 8 matrices per substream under 0x31EA and
  0x31EB. Dolby's reference stays within it (2, 6 and 5 matrices).

## Design

A Rust library with no runtime dependencies, plus a small command-line program
for tests and Arc kits. The checker stays a separate program that shares no code
with the encoder, so it remains an independent judge.

| Path | What it is |
|---|---|
| `encoder/thdenc/` | The encoder library. The app links it. |
| `encoder/thdenc-cli/` | `thdenc`: WAV or raw PCM in, `.thd` out. Used by the harness and for Arc clips. |
| `tools/thdcheck/` | Unchanged. The encoder's tests call it as a library and require PASS. |
| `tests/harness.py` | Gets `thdenc` as an encoder, the `thdcheck` verdict per stream, and a comparison of every presentation across decoders. |
| `encoder/PROVENANCE.md` | Per module, the sources it was written from. |

### License: Apache-2.0 (confirmed by Chris, 2026-11-30)

- Lets us reuse code from truehdd (Apache-2.0) with credit in a `NOTICE` file.
- Carries an explicit patent grant from contributors, which MIT does not.
- Leaves the app free to stay private or be published later under any license.
  Slint's royalty-free license and FFmpeg run as a separate program both fit.

The price: we may never copy code from hz-mlp or subwoofa (GPL-3) or from FFmpeg
(LGPL). This is a reading of the licenses, not legal advice.

### Clean-room rules

- **May be copied or adapted:** Dolby's two public documents, the 1999 AES paper
  (`/mnt/project-files/research/truehd-specs/`), our own research notes,
  `thdcheck`, and truehdd with attribution.
- **May be run, never copied:** hz-mlp, subwoofa and FFmpeg. They are decoders to
  test against and encoders to compare sizes with.
- **Encoder threads do not open the source code** of FFmpeg's `mlpenc.c`, hz-mlp
  or subwoofa. Their published notes may be read for facts. If a fact exists only
  in that code, a separate research thread writes it down in our own words in
  `docs/research/` first.
- Every encoder pull request names its sources in `encoder/PROVENANCE.md`.

### How it plugs into the app

1. The bundled, unpatched ffmpeg decodes the source track to raw PCM on a pipe.
2. The app feeds that PCM into `thdenc` on a worker thread. The encoder writes
   access units to a temporary `.thd` file and reports samples done out of the
   total, which drives the progress bar.
3. Stop sets a cancel flag. The encoder checks it once per restart interval
   (about 0.1 s of audio), stops and deletes the temporary file.
4. When the audio ends, the encoder computes Dolby's arrival schedule backwards
   over the whole stream and stamps `input_timing`, the check nibble,
   `peak_data_rate` and the major sync CRC into the file. Two phases are needed
   because each unit's arrival time depends on the units after it and the peak is
   a property of the whole stream. The stamped fields have a fixed size.
5. ffmpeg muxes the `.thd` into the new MKV next to the copied original streams.
6. Proposed for the app plan: the app runs `thdcheck` on the new track and
   reports an error unless it says PASS.

Sketch of the library call, fixed in step 1:

```rust
let mut config = thdenc::Config::new(layout, sample_rate, bit_depth);
config.total_frames = Some(frames);            // optional, for the progress total
let mut enc = thdenc::Encoder::new(config, file)?;   // file: Write + Seek
enc.on_progress(|p: thdenc::Progress| { /* p.frames_done, p.frames_total */ });
let stop = enc.cancel_handle();                // Clone + Send: stop.cancel() from the UI thread
enc.write(&pcm)?;              // interleaved i32; Err(Cancelled) once the handle was used
let summary = enc.finish()?;   // schedules, stamps, returns size, peak rate, FIFO figures
```

This is the interface as built in step 1 (`encoder/thdenc/src/encoder.rs`).
Step 2 added one field, `config.iir_prediction` (on by default).
Step 3 added `Layout::Surround51`: six channels in the order L R C LFE Ls Rs,
which is the order ffmpeg delivers 5.1 in.
Step 4 added `Layout::Surround71`: eight channels in the order ffmpeg delivers
7.1 in (L R C LFE Lb Rb Ls Rs, back pair before side pair); the encoder
reorders to TrueHD's order itself. `Encoder::new` refuses 7.1 above 96 kHz
(`Error::SampleRateTooHighForLayout`).
The sink must be seekable because `finish` stamps fields in every major sync.
On `Cancelled` or any other error the caller deletes the unfinished file, as
`thdenc-cli` does.

## The steps

Each step runs in its own new thread with one pull request, merged by the thread
itself once its gate is met. Order: 0 → 1 → 2 → 3 → 4, then 5 and 6 side by side
(both start from step 4), then 7 → 8 → 9. Fable 5.2 at high effort is used for
steps 1 to 5, where a mistake costs every later step. The rest runs on Opus 5.5.

### Step 0: Test bench and skeleton (Opus 5.5, medium)

- Cargo workspace, an empty `thdenc` library and command-line program, `LICENSE`,
  `NOTICE`, `PROVENANCE.md`.
- Harness: `thdenc` as an encoder, the `thdcheck` verdict on every stream, and
  every presentation decoded in FFmpeg, truehdd and `thdcheck` and compared.
  truehdd moves to its current release (0.7.2 at the time of writing; the harness
  pins 0.6.3). *Step 0 found that 0.7.2 is the version of truehdd's `truehd`
  library on its main branch; the newest release of the program is tag 0.6.4
  (library 0.7.4), which the harness now builds.*
- Test corpus: the existing generator, plus stress cases (all channels at full
  scale in phase, full-scale noise, digital silence, silence followed by a burst,
  16-bit audio in a 24-bit track, lengths that are not a whole number of access
  units) and real audio (the PCM of Dolby's 7.1 reference and of the DTS-HD MA
  clips).
- Size baseline: Dolby's own bytes for the 7.1 reference next to hz-mlp and
  FFmpeg on the same audio, in `docs/research/`. Later steps are measured
  against this number.
- CI on GitHub Actions: tests on Linux and a Windows build check. This is the
  project's first full test suite, so the thread asks Chris once where long runs
  should go.
- Try hz-mlp's test-tree decoder as a fourth decoder, if it builds as a
  standalone tool with little work.
- Clean-up: 10 Python wheel files (`*.whl`) were committed to the repo root with
  the Arc runner (commit `c7eb46a`). Remove them once it is confirmed nothing
  uses them.

**Gate:** the harness reproduces the phase 1 results for the existing encoders
with the new checks on, both Dolby references pass, and CI is green.

### Step 1: Bitstream core (Fable 5.2, high)

- Bit writer, and writers for the access unit, major sync, substream directory,
  restart header, block and end-of-stream marker, with every check word: CRCs,
  parity, lossless check, high-resolution timing field.
- Stream start and a partial last frame.
- Mono and stereo in one substream, with prediction off and plain coding.
- A fixed 40-sample arrival schedule as a legal placeholder until step 6.
- The library interface with progress and cancel, so the app's contract exists
  from the first day.

**Gate:** every mono and stereo case decodes to the input bit for bit in FFmpeg,
truehdd and `thdcheck`. `thdcheck` reports no error, and its only warnings are
`timing.dee-schedule` and `timing.peak-mismatch`, which step 6 removes.
`truehdd verify` reports nothing.

### Step 2: Lossless coding (Fable 5.2, high)

- FIR and IIR prediction: filter design, coefficient quantisation, and a state
  reset at every restart.
- The three Huffman code books with LSB coding and offset, and removal of unused
  low bits.
- `max_lsbs`, `max_shift` and `max_bits` that cover the whole restart interval
  (the fault that made clip B2 drop out).
- Parameters chosen by their exact cost in bits.

**Gate:** lossless in all three decoders on mono and stereo, no `thdcheck`
error. On real audio our streams are no larger than FFmpeg's encoder writes for
the same input, and the thread reports how far we are from hz-mlp.

### Step 3: 5.1 with a real stereo fold (Fable 5.2, high)

- Two substreams, both matrix syntaxes (0x31EA and 0x31EB), the channel
  assignment as a permutation.
- A cascade of primitive matrices that stores a real stereo downmix in channels
  0 and 1 and restores the 5.1 exactly.
- A headroom design that fits 24 bits for any input, so the folds are never
  dropped.
- A lossless check per presentation, `substream_info` 0x3C, at most 8 matrices
  per substream.

**Gate:** 5.1 is bit-exact at 6 channels in three decoders. The stereo
presentation is identical in all three, passes its own lossless checks and
matches our reference downmix to the precision of the matrix coefficients, with
the figure reported. The loudest stress case encodes with its folds. No
`fold.not-a-downmix` warning.

### Step 4: 7.1 in three substreams (Fable 5.2, high)

- The third substream with channels 6 and 7, and `substream_info` 0x7C.
- The 7.1 to 5.1 fold on top of the 5.1 to stereo fold.
- The 8-channel assignment, and the conversion between the WAVE channel order
  ffmpeg delivers (back pair before side pair) and TrueHD's order.
- 7.1 at 96 kHz, and a refusal of 7.1 above 96 kHz.

**Gate:** 7.1 is bit-exact at 8 channels in three decoders. The 5.1 and stereo
presentations are identical across decoders and equal to our reference
downmixes. Every layout rule of `thdcheck` passes. The structure matches Dolby's
reference: substreams, sync words, channel ranges, channel assignment.

**Early Arc check (recommended):** from here a 7.1 clip has the right layout
with placeholder timing. Arc test 2 showed that such timing plays (clip E). A
15-minute listen finds a basic problem before steps 5 to 8 are spent. Work goes
on while Chris tests.

### Step 5: Block search and size (Fable 5.2, high; a second thread if the gate is missed)

- Decorrelation of the stored channels inside the folds.
- Splitting an access unit into blocks, at most 2 per segment as Dolby does.
- The cost of a parameter change spread over the restart interval, and more
  filter candidates.
- Restart intervals encoded on several CPU cores, with byte-identical output.

**Gate:** on the PCM of Dolby's 7.1 reference, our stream with folds is at most
1.05 × Dolby's size, aiming for 1.00. It is never larger than hz-mlp or FFmpeg
where those can encode the same case. Speed: at least 12 × real time for 7.1 at
48 kHz on 8 threads (a 2-hour film in 10 minutes). Both numbers are targets
chosen for this plan, not known to be reachable. If the size gate is still
missed after a second thread, Chris gets the measured gap and decides.

### Step 6: Dolby timing, buffer model and metadata (Opus 5.5, high; can run next to step 5)

- Two-phase stamping, with the arrival schedule computed backwards as Dolby's
  encoder does (`strict-checker.md` §1).
- The peak rate chosen as the lowest that keeps the delay within 75 ms. This is
  the unconfirmed part; the code and notes say so.
- The buffer model per presentation (30,000, 90,000 and 120,000 bytes), the
  18 Mbit/s limit and the 8,190-byte limit per access unit. Audio that cannot
  fit is refused with a clear message.
- A major sync every 128 access units, the high-resolution timing field, the
  end-of-stream marker.
- `channel_meaning` values as Dolby writes them: dialogue level 31 (no level
  change) and modifiers that describe the folds we really carry.
- No DRC words. Dolby's encoder derives them from a compression profile, and we
  would have to invent them. Without them a decoder applies none. This is a
  deliberate difference from Dolby's streams; `thdcheck` does not ask for them.

**Gate:** `thdcheck` PASS with no warning on the whole corpus, including a
2-hour stream assembled from the real clips. `truehdd verify` conformant with no
warning. FFmpeg's MAT packer (`spdifenc`) raises no warning. The buffer figures
are reported next to Dolby's.

### Step 7: Other layouts, sample rates and hardening (Opus 5.5, high)

- Every layout from mono to 7.1 that Dolby's channel-assignment tables can
  describe. Each one is either supported with a test or refused with a clear
  message.
- 44.1 to 192 kHz with the Blu-ray limits, and 16, 20 and 24-bit.
- Round-trip tests on random input and long soak runs in CI, error types,
  interface freeze and its documentation.

**Gate:** in the full harness matrix every supported case is lossless at every
presentation in three decoders, gets PASS with no warning from `thdcheck` and is
clean in `truehdd verify`. Every unsupported case is refused.
`docs/CONVERSIONS.md` is updated.

### Step 8: Windows build and Arc test 3 kit (Opus 5.5, medium)

- `thdenc.exe` for Windows x64, built in CI and published as a zip.
- Arc test 3 kit, all encoded by us: 7.1 and 5.1 speaker-identification clips
  with a matching picture (the kit flaw of test 2), a real 7.1 film excerpt
  converted from DTS-HD MA, a clip of at least 10 minutes to listen for
  dropouts, and Dolby's reference as the control. The runner logs what the Arc
  reports, as in test 2.

**Gate:** the Windows build writes byte-identical streams to the Linux build on
the corpus. Every kit clip gets PASS from `thdcheck` and packs into MAT without
a warning.

### Step 9: Arc test 3 and close-out (Chris, about 15 minutes; the step 8 thread evaluates)

**Pass:** the Sonos app shows Dolby TrueHD 7.1 (and 5.1), each speaker is in the
right place, and the long clip has no dropout. TrueHD 7.1 then becomes ✅ in
`docs/CONVERSIONS.md`, and `docs/TODO.md` and the research notes are updated.

**Fail:** the stream then differs from Dolby's only in ways we can list, and
they are isolated one per clip as in test 2. FLAC for 7.1 stays the fallback
only if a checker-clean stream still fails after that.

Building the encoder into the app is not a step here. It belongs to the app
build and uses the interface from step 1, frozen in step 7.

## How each stream is checked

| Check | Tool | What it shows |
|---|---|---|
| Lossless at the widest presentation | FFmpeg n9.1, truehdd, `thdcheck` | The decoded PCM equals the input bit for bit, in three decoders |
| 2.0 and 5.1 presentations | The same three, each asked for that presentation | All three decode the same PCM, each presentation passes its own lossless check words, and it equals our reference downmix |
| Strict conformance | `thdcheck` | PASS with no warning: layout, sync words, limits, Dolby's schedule, real folds, clean restart points |
| Second opinion | `truehdd verify` | Buffer caps, high-resolution timing, disc rules, DRC framing |
| HDMI packing | FFmpeg `spdifenc` | The stream packs into MAT for passthrough without a warning |
| Size | Harness | Bytes against Dolby's own stream for the same audio, and against hz-mlp and FFmpeg |
| Same bytes everywhere | CI | Linux and Windows builds, 1 thread and 8 threads, all write identical streams |
| Hardware | Arc Ultra | The only decoder made by Dolby that we have |

The third decoder is `thdcheck`. It is our own code, written apart from the
encoder, and it already matches FFmpeg and truehdd on Dolby's references. All
three were written from the same public knowledge, so they are independent code,
not independent knowledge. The Arc is the only judge with Dolby's own knowledge,
which is why the early Arc check is recommended.

## Budget

The only data point is the checker thread: estimated at 4 to 6 hours, done in
about 40 minutes on Fable 5.2 at high effort, for 4 % of Chris's weekly Fable
limit, so about 6 % per hour of Fable work. Scaling the old 30 to 50 hours for
option B the same way gives 4 to 8 hours. The step-by-step sum comes out higher
and is the figure used, because encoder work loops through measuring and tuning
more often than a checker does. All of it is an estimate.

| Step | Model, effort | Work time | Share of weekly Fable limit |
|---|---|---|---|
| 0 Test bench and skeleton | Opus 5.5, medium | 30 to 45 min | none |
| 1 Bitstream core | Fable 5.2, high | 40 to 60 min | 4 to 6 % |
| 2 Lossless coding | Fable 5.2, high | 40 to 60 min | 4 to 6 % |
| 3 5.1 with stereo fold | Fable 5.2, high | 45 to 75 min | 4.5 to 7.5 % |
| 4 7.1 in three substreams | Fable 5.2, high | 30 to 60 min | 3 to 6 % |
| 5 Block search and size | Fable 5.2, high | 60 to 120 min | 6 to 12 % |
| 6 Timing, buffer, metadata | Opus 5.5, high | 40 to 60 min | none |
| 7 Layouts, rates, hardening | Opus 5.5, high | 45 to 75 min | none |
| 8 and 9 Windows build, Arc test 3 | Opus 5.5, medium | 30 to 45 min | none |
| **Total** | | **6 to 10 hours** | **22 to 38 %** |

- There is no data point for Opus 5.5 yet. Step 0 reports what it used, and the
  estimate is corrected with real numbers after every step. Each thread records
  its work time here when it finishes.
- A missed gate adds one thread, typically 30 to 60 minutes.
- Every step is merged when it is done, so the chain can pause between any two
  steps without losing work if a limit runs low.
- Cheaper option, labelled as such: steps 1 and 2 on Opus 5.5 at high effort
  would cut the Fable share by about a third. Not recommended, because
  everything else stands on those two steps.

## How the work runs

Chris talks to one place, the project chat. Within a released phase it starts
each step's thread when the previous gate is met and reports in one line what
was finished. At the end of a phase it stops, reports the measured numbers and
the budget used against this estimate, and waits for Chris's GO.

- Each thread does one step: it reads this plan and the research notes, builds
  the step, opens one pull request and merges it itself once the gate is met.
- Each thread leaves its knowledge in the repo: findings in `docs/research/`,
  the finished item ticked in `docs/TODO.md`, `docs/CONVERSIONS.md` updated
  whenever a mark changes, and the step's status and work time recorded in this
  file.
- Chris is asked only when a phase ends, a gate is missed twice, a decision would change the
  goal, or an Arc test is due.
- Threads stay short. A thread that grows beyond its step hands the rest to a
  new one.

## Risks

| Risk | Why it is real | What the plan does |
|---|---|---|
| All software decoders share the same reverse-engineered knowledge | No public spec covers the block syntax | Early Arc check after step 4, Arc test 3 at the end |
| Folds overflow 24 bits on loud audio | hz-mlp drops its folds on such material | Headroom is designed in step 3, and the loudest stress case is part of that gate |
| Our streams stay larger than Dolby's | hz-mlp pays 6 to 11 % for folds | Gate at 1.05 × Dolby's size, one more thread if missed, then Chris decides with the measured gap |
| The peak-rate rule is wrong | Reported by two projects, not confirmed by us | `thdcheck` tests the schedule and that the peak is held. A complete Dolby stream would confirm it |
| Stream start or end differs from Dolby's | Our references are cut from one minute in | Follow Dolby's 2018 text and what the decoders accept. The long Arc clip is played from its first to its last second |
| A checker-clean stream still fails on the Arc | Hardware is the only real judge | Differences from Dolby's stream are isolated one per clip, as in test 2. FLAC for 7.1 is the last fallback |
| The Fable limit runs low mid-chain | The estimate is 22 to 38 % of a week | Every step is merged on its own, so the chain pauses between steps without loss |

## What Chris is asked for

1. **GO per phase**, starting with phase A. (Apache-2.0 is confirmed.)
2. **Two listening tests** of about 15 minutes each: the early check after step
   4 and Arc test 3 after step 8.
3. **If available, not required to start:** a complete Dolby TrueHD 7.1 track
   without Atmos, or only its first and last minute, and a TrueHD track in 5.1
   or at 96 kHz. They would settle the open points about the peak rate and how
   a stream starts and ends.

## Step log

Threads fill this in as they finish.

| Step | Phase | Status | Pull request | Work time | Gate result |
|---|---|---|---|---|---|
| 0 | A | done 2026-11-30 | #10 | 17:59 to 19:50 UTC (1 h 50 min elapsed, of which about 55 min waiting for the full CI run; about 55 to 60 min of agent work on Opus 5.5) | Met: both Dolby references pass every check; full run reproduces phase 1 on all 320 cases (0 changed); CI green. `docs/research/step0-test-bench.md` |
| 1 | A | done 2026-11-30 | [#9](https://github.com/SummitPlusPlus/DTS-To-TrueHD/pull/9) | 28 min to the pull request (20:07 to 20:35 CET, CI and merge not counted); estimate 40 to 60 min | Met. 74 of 74 mono and stereo cases: `thdcheck` PASS with no warning, bit for bit in FFmpeg, truehdd and `thdcheck`, `truehdd verify` silent. CI on the pull request: green, `tests/gate.py` 30 of 30 on the quick sets. Notes: `docs/research/step1-bitstream-core.md` |
| 2 | A | done 2026-11-30 | [#11](https://github.com/SummitPlusPlus/DTS-To-TrueHD/pull/11) | 47 min to the pull request (20:24 to 21:11 UTC, CI and merge not counted); estimate 40 to 60 min | Met. 81 of 81 mono and stereo cases (7 of them real audio): bit for bit in FFmpeg, truehdd and `thdcheck`, `thdcheck` PASS with no warning, `truehdd verify` silent. Real audio: 0.922 × FFmpeg's encoder (smaller on 7 of 7), 0.987 × hz-mlp (smaller on 7 of 7). hz-mlp stays ahead on in-phase stereo and full-scale square test signals, which need step 5's tools. Notes: `docs/research/step2-lossless-coding.md` |
| 3 | B | done 2026-11-30 | [#12](https://github.com/SummitPlusPlus/DTS-To-TrueHD/pull/12) | 44 min to the pull request (21:30 to 22:14 UTC, CI and merge not counted); estimate 45 to 75 min | Met. 59 of 59 encodable 5.1 cases (4 of them real audio): bit for bit at 6 channels in FFmpeg, truehdd and `thdcheck`; the stereo presentation is the same PCM in all three, passes its own lossless checks and is within 2.24 LSBs of the documented downmix; `thdcheck` PASS with no warning; `truehdd verify` silent. The loudest stress cases keep their folds (4 matrices). 2 cases of noise above 18 Mbit/s are refused. Mono and stereo still 42 of 42 and 43 of 43. Real 5.1: 0.975 × FFmpeg's encoder, 1.025 × hz-mlp (neither carries a downmix). The "1.78 is headroom" reading was wrong, see above. Notes: `docs/research/step3-surround-fold.md` |
| 4 | B | done 2026-11-30 | [#13](https://github.com/SummitPlusPlus/DTS-To-TrueHD/pull/13) | 36 min to the pull request (22:36 to 23:12 UTC, CI and merge not counted); estimate 30 to 60 min | Met. 60 of 60 7.1 cases: 52 encoded (3 of them real clips), eight channels bit for bit in FFmpeg, truehdd and `thdcheck`; the 5.1 and stereo presentations are the same PCM in all three, pass their own lossless checks and are within 2.5 and 1.96 LSBs of the documented downmixes; `thdcheck` PASS with no warning; `truehdd verify` silent; structure equals Dolby's 7.1 reference (3 substreams, 0x7C, sync words, channel ranges, assignment). 6 cases of 7.1 above 96 kHz and 1 of noise above 18 Mbit/s are refused; 1 case of 88.2 kHz noise (16.9 Mbit/s) is refused until step 6's schedule. 5.1 output is byte for byte step 3's. Dolby's 7.1 reference PCM: 0.939 × Dolby's own size, 1.059 × hz-mlp (which carries no downmix). The early Arc check kit is built and waits for Chris. Notes: `docs/research/step4-seven-one.md` |
| 5 | C | done 2026-12-01 | [#14](https://github.com/SummitPlusPlus/DTS-To-TrueHD/pull/14) | 86 min to the pull request (04:31 to 05:57 UTC), then 25 min for two faults the gate and a with/without comparison found on square-wave test signals (to 06:22 UTC; CI and merge not counted); estimate 60 to 120 min | Size met: Dolby's 7.1 reference PCM with both downmixes is 20,534,602 bytes, 0.904 × Dolby's own stream (limit 1.05). Real mono, stereo and 5.1: smaller than FFmpeg's and hz-mlp's streams on 11 of 11 clips (0.98 × hz-mlp). "Never larger than hz-mlp" is not met against hz-mlp's 7.1, which has no downmix: 0.974 on DTS-HD MA, 1.019 on the Dolby reference, 1.032 on the DTS:X bed; and not on 5.1 and 7.1 test signals with identical full-scale channels. Speed: 10.6 to 12.0 × real time for 7.1 at 48 kHz on four cores (target 12 × on 8 threads, no 8-core machine at hand). Every 5.1 and 7.1 case through harness and gate: 121 of 121, downmixes within 3.2 (stereo) and 3.0 (5.1) input steps; 196 local streams `thdcheck` PASS with no warning and bit for bit in FFmpeg. Same bytes on any thread count. A second size thread is optional and Chris's call. Notes: `docs/research/step5-size-and-speed.md` |
| 6 | C | done 2026-12-01 | [#16](https://github.com/SummitPlusPlus/DTS-To-TrueHD/pull/16) | about 95 min of agent work (06:50 to 08:10 UTC, then 20 min for the short-stream fix the local corpus found; CI waits not counted); the plan gave no estimate for this step | Met. Two-hour 7.1 stream from the real clips: `thdcheck` PASS with no warning (8,639,999 of 8,639,999 units on Dolby's schedule), `truehdd verify` silent, MAT packer silent, bit for bit in FFmpeg n9.1. Whole corpus in CI: 208 of 208 cases, no warning accepted any more. Buffers next to Dolby's on its own PCM: peak 1434 vs 1566, delay 30 ms vs 18 ms, 8ch FIFO 16,854 vs 11,464 bytes. The lowest-peak-within-75 ms rule is not what Dolby's encoder did on its excerpt (it would give 1394). Notes: `docs/research/step6-timing-and-buffers.md` |
| 7 | D | done 2026-12-01 | [#17](https://github.com/SummitPlusPlus/DTS-To-TrueHD/pull/17) | about 110 min of agent work (09:44 to 10:30 UTC for the step, 11:03 to 11:58 for three test-setup failures, 14:10 to 14:20 for the write-up; CI waits not counted); estimate 45 to 75 min | Met. Full corpus: 682 of 682 cases, every layout from mono to 7.1 (2.1, 3.0, 3.1, 4.0, 4.1, quad, quad + LFE, 5.0, 6.0, 6.1, 7.0 new), lossless at every presentation in FFmpeg n9.1 (with `patches/0001` so `-downmix` reaches 3.0 and 3.1), truehdd and `thdcheck`; `thdcheck` PASS with no warning; `truehdd verify` clean; downmixes within 3.85 input LSBs (stereo) and 3.5 (middle). 7.1(wide), 7.1 above 96 kHz and noise above 18 Mbit/s refused. Mono, stereo, 5.1 and 7.1 byte for byte step 6. 30-minute soak clean; interface frozen (`encoder/INTERFACE.md`). Arc check of a three-substream 6.1 clip goes into the step 8 kit. Notes: `docs/research/step7-layouts-and-rates.md` |
| 8 | D | done 2026-12-01 | [#18](https://github.com/SummitPlusPlus/DTS-To-TrueHD/pull/18) | about 65 min of agent work (14:59 to 16:05 UTC, CI waits included, none failed); estimate 30 to 45 min for steps 8 and 9 | Met. CI run 46678197011: the Windows build encodes the quick corpus (230 files, 226 streams, 4 refusals) on 1 thread and on all and writes the same bytes as the Linux build, 230 of 230; default streams also equal step 7's on all 230. `thdenc.exe` zip with `thdcheck.exe` is the run's artifact (a `thdenc-v*` tag makes it a release). Arc test 3 kit (8 clips: Dolby control, 7.1/5.1/6.1 speaker tests with matching pictures, film at 72 ms and at 18 ms via the new `--max-delay`, loud film, ten minutes of every 7.1 source): every clip `thdcheck` PASS with no warning, lossless in FFmpeg n9.1, MAT without warning. Kit in project files `arc-test-3/`; it replaces the step 4 check. Notes: `docs/research/step8-windows-and-arc-kit.md` |
| 9 | D | done 2026-12-01 | [#19](https://github.com/SummitPlusPlus/DTS-To-TrueHD/pull/19) | Chris's listening run 17:52 to 18:11 CET; evaluation about 15 min | Pass. Every clip of Arc test 3 played: our 7.1, 5.1 and 6.1 shown as Dolby TrueHD 7.1, 5.1 and 6.1; ten minutes held Dolby TrueHD 7.1 without a gap; 72 to 74.5 ms of decoder delay plays like 18 ms; bypassed LSBs play. TrueHD 7.1 and 5.1 from `thdenc` are ✅ in `docs/CONVERSIONS.md`. Results: `docs/research/step8-windows-and-arc-kit.md` §4 |
