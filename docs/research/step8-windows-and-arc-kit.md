# Encoder step 8: Windows build and the Arc test 3 kit

Step 8 of `docs/ENCODER-PLAN.md`, 2026-12-01. Opus 5.5.

## 1. What was built

- **`thdenc.exe` for Windows x64**, built by the `Windows build` job of
  `.github/workflows/ci.yml` on every pull request and push to main. The job
  zips `thdenc.exe`, `thdcheck.exe`, `LICENSE`, `NOTICE` and a short
  `README.txt` (`encoder/README-windows.txt`) and keeps the zip as the run's
  artifact `thdenc-windows-x64-<commit>`. Since 2026-12-02 `release.yml`
  publishes that zip as a GitHub release when a merge raises thdenc's version
  (`docs/CI.md`, Releases); before, pushing a tag `thdenc-v*` did.
- **Same bytes on Windows and Linux** (`scripts/same-bytes.py`): the Linux job
  generates the corpus, encodes every file on one thread and on all, and
  writes the SHA-256 of each stream. The Windows job restores the same corpus
  from a cache both systems can read, encodes every file the same two ways and
  fails on the first stream whose hash differs from Linux's, or between its own
  two runs. A refusal (7.1(wide), noise above 18 Mbit/s) must be a refusal with
  the same exit status on both. The quick corpus (stress, real, lengths,
  layouts: 230 files, 1.2 GB) runs on every pull request; "Run workflow" with
  full=true runs every set (about 3 GB).
- **`--max-delay MS`** in `thdenc` and `Config::max_fifo_delay_ms` in the
  library (default 75): the peak rate becomes the lowest that keeps every unit
  within that many milliseconds of the decoder's FIFO, if 18 Mbit/s allows
  it, and within 75 ms otherwise. Only the arrival times, the peak rate and
  the stamped major sync fields change; every audio bit stays the same. The
  default streams are byte for byte those of step 7 (checked on the film clip
  and by the corpus hashes, which did not change). It exists so that the kit
  can test the 75 ms the step 6 schedule allows against Dolby's 18 ms in two
  clips that differ in nothing else.
- **The Arc test 3 kit** (`scripts/make-arc-test-3.py`, result sheet in
  `docs/research/arc-test-3/RESULT-SHEET.md`), packed by
  `tools/arc-monitor/make-kit.sh` with the runner of test 2. The runner now
  names its result file after the kit folder (`arc-test-3-results-<time>.zip`).

## 2. Why the artifacts go through a cache

The corpus is 1.2 GB (3 GB with full=true). As an artifact it would count
against the private repository's artifact storage (500 MB to 2 GB depending on
the plan) for as long as it is kept. `actions/cache` with
`enableCrossOsArchive: true` lets the Windows runner restore a cache the Linux
runner saved, has its own 10 GB per repository and is keyed by the generator,
the reference clips and the FFmpeg build, so it is reused until one of them
changes. The real-audio set needs FFmpeg n9.1 to decode the reference clips,
which is why the corpus is made on Linux and not again on Windows: the hashes
then compare the encoders, not two corpus generators.

## 3. The kit

Eight clips, all with a picture that says what is playing (the kit flaw of
test 2: its 7.1 speaker picture did not match the film or 5.1 clips).

| # | Clip | What it shows | Peak (Mbit/s) | Longest FIFO delay | 8ch FIFO |
|---|---|---|---|---|---|
| 1 | Dolby's 7.1 reference, untouched | control: the chain works | 4.70 | 17.9 ms | 11,464 B |
| 2 | Our 7.1 speaker test | layout of three substreams (0x7C), every channel in its place | 1.97 | 1.7 ms | 944 B |
| 3 | Our 5.1 speaker test | two substreams (0x3C) | 1.30 | 1.7 ms | 664 B |
| 4 | Our 6.1 speaker test | three substreams with the back centre (bit 7 of Table 10), as for DTS-ES; nothing from Dolby shows this layout | 2.35 | 1.7 ms | 1,072 B |
| 5 | Our 7.1 of the DTS-HD MA film excerpt | the real use; units held back up to 72 ms | 5.81 | 72.0 ms | 52,622 B |
| 6 | The same, scheduled for 18 ms | isolates the decoder delay: if 5 drops out and 6 does not, the 75 ms are the cause | 6.13 | 16.8 ms | 14,018 B |
| 7 | Clip 5 turned up 9 dB, peaks clipped | bypassed LSBs and output shifts, which no Dolby reference has; 74 ms | 6.46 | 73.9 ms | 60,204 B |
| 8 | Ten minutes of every 7.1 source, in turn | dropouts over time, and every cut between sources; 74.5 ms | 6.13 | 74.5 ms | 57,546 B |

The speaker tests play pink noise on one channel at a time (2 s in a 2.5 s
slot, −20 dBFS RMS; the LFE −25 dBFS below 120 Hz), twice round. The picture
names the channel and lights it on a room plan with Dolby's labels (L R C LFE
Ls Rs Lrs Rrs, Cs for the back centre). Speaker test streams are tiny (one
channel at a time), so their delays are short; the film clips carry the long
ones.

Clip 8 holds, in this order and then again from the top until 10:00: Dolby's
TrueHD 7.1 excerpt, DTS-HD MA 7.1, the DTS:X 7.1 bed, DTS-HD HRA 7.1, DD+ 7.1
and the 7.1 beds of the three DD+ Atmos excerpts, all as FFmpeg n9.1 decodes
them. Its picture names the source playing and shows a large clock, so a
dropout can be reported by time.

Every clip was checked by the script itself: our streams decode in FFmpeg
n9.1 to exactly the PCM they were encoded from, `thdcheck` gives PASS with no
warning (Dolby's control: PASS, no warning, two notes), FFmpeg's MAT packer
(spdif muxer) gives no warning, and the TrueHD track inside each MKV is the
checked stream byte for byte. The MKVs are muxed with FFmpeg 6.1.1, as tests
1 and 2 and the step 4 check were.

The step 4 check (`arc-check-step4/`) is not needed any more: clips 2, 5 and
7 here are its clips 2, 3 and 4 from the current encoder (Dolby timing in
place of the placeholder), and clip 3 covers its 5.1 film clip's layout.

## 4. Arc test 3: result (step 9, Chris, 2026-12-01 17:52 to 18:11 CET)

Every clip played. What the soundbar reported (UPnP `HTAudioIn`, every 0.5 s;
log and CSV in `docs/research/arc-test-3/results-2026-12-01/`) and what the
Sonos app showed:

| # | Clip | Sound | Soundbar reports | Sonos app |
|---|---|---|---|---|
| 1 | Dolby 7.1 control | plays | 0x0710003C Dolby TrueHD 7.1 | Dolby TrueHD 7.1 |
| 2 | our 7.1 speakers | plays | 0x0710003C Dolby TrueHD 7.1 | Dolby TrueHD 7.1 |
| 3 | our 5.1 speakers | plays | 0x0510003C Dolby TrueHD 5.1 | Dolby TrueHD 5.1 |
| 4 | our 6.1 speakers | plays | 0x0610003C (not in SoCo's table: layout 6.1, TrueHD) | Dolby TrueHD 6.1 |
| 5 | our 7.1 film, 72 ms | plays | Dolby TrueHD 7.1 | Dolby TrueHD 7.1 |
| 6 | the same, 18 ms | plays | Dolby TrueHD 7.1 | Dolby TrueHD 7.1 |
| 7 | loud film, 74 ms | plays | Dolby TrueHD 7.1 | Dolby TrueHD 7.1 |
| 8 | ten minutes | plays | Dolby TrueHD 7.1 for 1,172 samples in a row (the whole clip), no "No audio" in between | Dolby TrueHD 7.1 |

What it settles:

- **Our 7.1 plays on the Arc Ultra as Dolby TrueHD 7.1**, the goal of part 1.
  TrueHD 7.1 and 5.1 from `thdenc` are ✅ in `docs/CONVERSIONS.md`.
- **6.1 with the back centre in the third substream** is shown as Dolby
  TrueHD 6.1. A new code for the runner's table: 101711932 (0x0610003C).
- **75 ms of decoder delay is fine**: clips 5, 7 and 8 hold units up to 72 to
  74.5 ms and play like clip 6 (18 ms). The default stays at 75 ms.
- **Bypassed LSBs and output shifts** (clip 7) play.
- **Every channel comes out of the right speaker** in 7.1, 5.1 and 6.1 (clips 2 to 4; Chris, 2026-12-01: "2 to 4 they match").

One kit flaw: the three DD+ Atmos excerpts in clip 8 (04:42 to 07:42) are
not film audio. As FFmpeg decodes them, each is 12 s of silence and then
steady full-band noise on the front left only, with short bursts 7 to 9 dB
above it (131 in excerpt B); the other channels stay below −95 dBFS. They
come from a calibration part of the 2016 Dolby Atmos demo disc. Chris heard
exactly that ("white noise only from the front ... some corruption sounds").
Our stream decodes to these samples bit for bit, so it is the source, not
the encoder. Whether FFmpeg decodes those JOC streams correctly cannot be
checked without a Dolby decoder. `tests/reference/README.md` now says so;
later kits should not use them as listening material.

## 5. Carried on

- Chris plays the kit (about 25 minutes with the ten-minute clip) and sends
  back the runner's `arc-test-3-results-<time>.zip`. The step 8 thread, or a
  new one, evaluates it.
- If clip 5 or 7 fails and clip 6 plays: lower the default of
  `max_fifo_delay_ms`. The cost is small: 18 ms raises the film's peak rate by
  5 % (1937 to 2042) and changes no audio bit.
- If clip 4 fails and 2 and 3 play: 6.1 goes to FLAC in the app until the
  layout is understood.
- If everything plays: TrueHD 7.1 becomes ✅ in `docs/CONVERSIONS.md`.
