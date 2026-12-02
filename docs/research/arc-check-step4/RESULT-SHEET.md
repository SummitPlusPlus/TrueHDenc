# Early Arc check after encoder step 4: result sheet

These are the first clips from our own encoder. Clip 1 is Dolby's own stream as
the control; clips 2 to 5 are ours. Each clip is 60 s with the test picture of
the earlier tests (the picture does not match the sound).

Play them the same way as in test 2: unzip, double-click `Start-Arc-Test.bat`,
close Plex when asked. The runner plays the clips in order, logs what the Arc
reports and asks three short questions after each. It names its result file
`arc-test-2-results-<time>.zip`, as before; send that file back.

**Clip 4 is loud.** It is clip 3 turned up by 9 dB, and its loudest peaks are
clipped. Turn the volume down before it starts.

For every clip, note:

- **Sound**: plays / silent / drops out
- **Sonos app**: the exact text it shows (a screenshot helps), or "none"
- **Speakers**: for clip 2, which speaker each beep count comes from.
  7.1 beeps: L 1, R 2, C 3, LFE 4, Lb 5, Rb 6, Ls 7, Rs 8.
  For the film clips: are the rear speakers active, and does it sound like clip 3
  throughout (no clicks, no gaps)?

| # | File | What it is | Sound | Sonos app | Speakers / rears |
|---|---|---|---|---|---|
| 1 | arc_check_1_Dolby71_control.mkv | Dolby's own TrueHD 7.1, untouched (played in test 2) | | | |
| 2 | arc_check_2_thdenc71_beeps.mkv | Our TrueHD 7.1, the beep signal of tests 1 and 2 | | | |
| 3 | arc_check_3_thdenc71_film.mkv | Our TrueHD 7.1, a film excerpt converted from DTS-HD MA 7.1 | | | |
| 4 | arc_check_4_thdenc71_film_loud.mkv | The same excerpt 9 dB louder (loud 24-bit audio) | | | |
| 5 | arc_check_5_thdenc51_film.mkv | Our TrueHD 5.1, the 5.1 channels of the same excerpt | | | |

If clip 1 is silent, stop there: the problem is then in the playback chain, not
in our streams.

## What each clip tests

- **2** has the layout Arc test 2 found to be needed (three substreams,
  `substream_info` 0x7C) and puts a beep count on every speaker, so a swapped
  or missing channel shows.
- **3** is the real use: film audio from a DTS-HD MA 7.1 track. 10 of its 563
  restart intervals are loud enough to need the bypassed LSB.
- **4** makes the encoder use every headroom tool it has: 424 of 563 intervals
  carry bypassed LSBs, up to six per sample, and in 70 the 5.1 downmix has an
  output shift. Neither Dolby reference contains a bypassed LSB, so this is the
  clip that shows whether the Arc's decoder reads them.
- **5** is our 5.1 from step 3 (two substreams, 0x3C), which has not been on
  the Arc either.

All four of our clips still carry the placeholder timing (every access unit
arrives one unit before it plays). Stock FFmpeg's 5.1 had the same kind of
timing and played in test 2 (clip E).

## How the clips were checked

Built by `scripts/make-arc-check-step4.sh`, muxed with the FFmpeg 6.1.1 that
muxed tests 1 and 2.

- Clips 2 to 5: FFmpeg n9.1 decodes each stream to exactly the WAV it was
  encoded from (PCM MD5 prefixes: beeps 0156e06246b2, the same audio as test
  1's clips B and C; film c65a953c930c; loud film 79e0386cc4fd; 5.1 film
  abc9cb25a43f).
- `thdcheck`: PASS with 0 errors, 0 warnings and 0 notes on all four.
- FFmpeg's MAT packer (`spdifenc`): no warning on any.
- The TrueHD stream extracted from each MKV is byte-identical to the checked
  `.thd`.
- Clip 1 is the stream of test 2's clip 2 (D0), remuxed.
