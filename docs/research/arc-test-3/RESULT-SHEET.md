# Arc test 3: result sheet

Eight clips: Dolby's own 7.1 as the control, then seven made by our encoder.
Every clip has a picture that says what is playing. About 25 minutes in all,
ten of them for clip 8.

Play them as in test 2: unzip, double-click `Start-Arc-Test.bat`, close Plex
when asked. The runner plays the clips in order, logs what the soundbar
reports every half second and asks three short questions after each clip. At
the end it writes `arc-test-3-results-<time>.zip` next to the .bat; send that
file back.

**Clip 7 is loud.** It is clip 5 turned up by 9 dB. Turn the volume down
before it starts.

For every clip, note:

- **Sound**: plays / silent / drops out
- **Sonos app**: the exact text it shows (a screenshot helps), or "none"
- **Speakers**: for clips 2 to 4, does the noise come from the speaker the
  picture lights up? For the film clips: do the rear speakers play, and are
  there clicks or gaps?
- **Clip 8**: the time on the clock of any dropout, click or gap.

| # | File | What it is | Sound | Sonos app | Speakers / dropouts |
|---|---|---|---|---|---|
| 1 | arc3_1_Dolby71_control.mkv | Dolby's own TrueHD 7.1, untouched (control) | plays | Dolby TrueHD 7.1 | |
| 2 | arc3_2_thdenc71_speakers.mkv | Our TrueHD 7.1, speaker test | plays | Dolby TrueHD 7.1 | every speaker matches the picture |
| 3 | arc3_3_thdenc51_speakers.mkv | Our TrueHD 5.1, speaker test | plays | Dolby TrueHD 5.1 | every speaker matches the picture |
| 4 | arc3_4_thdenc61_speakers.mkv | Our TrueHD 6.1, speaker test (rear center, as from DTS-ES) | plays | Dolby TrueHD 6.1 | every speaker matches the picture |
| 5 | arc3_5_thdenc71_film.mkv | Our TrueHD 7.1, film excerpt from DTS-HD MA 7.1 | plays | Dolby TrueHD 7.1 | |
| 6 | arc3_6_thdenc71_film_18ms.mkv | Clip 5 with Dolby-like timing (18 ms buffer) | plays | Dolby TrueHD 7.1 | |
| 7 | arc3_7_thdenc71_film_loud.mkv | Clip 5, 9 dB louder | plays | Dolby TrueHD 7.1 | |
| 8 | arc3_8_thdenc71_long_10min.mkv | Our TrueHD 7.1, ten minutes from every 7.1 source | plays | Dolby TrueHD 7.1 | no dropout; 04:42 to 07:42 front-left noise, which is the source (see step 8 note §4) |

Filled in from Chris's run on 2026-12-01 (`results-2026-12-01/`).

If clip 1 is silent, stop there: the problem is then in the playback chain,
not in our streams.

What we expect the Sonos app to show: "Dolby TrueHD 7.1" for clips 1, 2 and
5 to 8, "Dolby TrueHD 5.1" for clip 3. For clip 4 (6.1) nobody knows yet;
that is one of the questions.

## What each clip tests

- **1** shows that the chain works on the day (it played in test 2).
- **2, 3, 4**: the layout of each kind of stream our encoder writes. 7.1 and
  6.1 have three substreams (`substream_info` 0x7C), 5.1 has two (0x3C).
  Only Dolby's 7.1 shows us how Dolby lays out three substreams; our 6.1
  puts the back center in the third one, which Dolby's tables allow but we
  have never seen on a disc.
- **5** is the real use: the DTS-HD MA film excerpt. Its access units wait
  up to 72 ms in the soundbar's buffer before they play. Dolby's 7.1 title
  keeps them 18 ms at most. Both are within the 75 ms TrueHD allows.
- **6** is clip 5 with the same audio bits, sent so that no unit waits
  more than 18 ms. If 5 drops out and 6 plays, the long buffer is the
  cause, and the fix is a default in the encoder.
- **7** makes the encoder use every headroom tool it has (bypassed LSBs,
  output shifts in the downmixes). Neither Dolby reference contains a
  bypassed LSB.
- **8** listens for dropouts over ten minutes and across every cut between
  sources. The picture names the source playing:

| Time | Source (all as FFmpeg decodes them, then encoded by us as one stream) |
|---|---|
| 00:00 to 00:59 | Dolby TrueHD 7.1 film excerpt |
| 00:59 to 01:59 | DTS-HD MA 7.1 film excerpt |
| 01:59 to 02:42 | DTS:X film excerpt, 7.1 bed |
| 02:42 to 03:42 | DTS-HD HRA 7.1 excerpt |
| 03:42 to 04:42 | Dolby Digital Plus 7.1 excerpt |
| 04:42 to 07:42 | The 7.1 beds of three Dolby Digital Plus Atmos excerpts |
| 07:42 to 10:00 | From the top again: Dolby TrueHD, DTS-HD MA, DTS:X |

## How the clips were checked

Built by `scripts/make-arc-test-3.py` (encoder at the commit of the step 8
pull request), muxed with the FFmpeg 6.1.1 that muxed tests 1 and 2.

| # | Peak rate | Longest wait in the buffer | 8ch buffer used | `thdcheck` |
|---|---|---|---|---|
| 1 | 4.70 Mbit/s | 17.9 ms | 11,464 bytes | PASS, 0 warnings (2 notes) |
| 2 | 1.97 Mbit/s | 1.7 ms | 944 bytes | PASS, 0 warnings, 0 notes |
| 3 | 1.30 Mbit/s | 1.7 ms | 664 bytes (6ch) | PASS, 0 warnings, 0 notes |
| 4 | 2.35 Mbit/s | 1.7 ms | 1,072 bytes | PASS, 0 warnings, 0 notes |
| 5 | 5.81 Mbit/s | 72.0 ms | 52,622 bytes | PASS, 0 warnings, 0 notes |
| 6 | 6.13 Mbit/s | 16.8 ms | 14,018 bytes | PASS, 0 warnings, 0 notes |
| 7 | 6.46 Mbit/s | 73.9 ms | 60,204 bytes | PASS, 0 warnings, 0 notes |
| 8 | 6.13 Mbit/s | 74.5 ms | 57,546 bytes | PASS, 0 warnings, 0 notes |

- Clips 2 to 8: FFmpeg n9.1 decodes each stream to exactly the PCM it was
  encoded from.
- FFmpeg's MAT packer (spdif muxer): no warning on any clip.
- The TrueHD track inside each MKV is the checked stream, byte for byte.
- Clip 1 is Dolby's stream from `tests/reference/sample_7.1_TrueHD.mka`,
  the stream of test 2's clip 2, remuxed.
