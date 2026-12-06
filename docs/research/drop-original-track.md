# Leaving the original track out of the new file

2026-12-05. Plan only: Chris gave the GO on 2026-12-06 and it was built in app 0.2; what was built, measured and changed from this plan is in `app-020-add-or-replace.md`.

**2026-12-06: this feature is now the Replace button of `add-or-replace.md`** (format
list + Add + Replace on each source row). The safety rules and default state of §4
below still hold; the Remove/Keep control on the source row became Replace/Keep. Section 3 corrected
the same day: Chris's chain plays no DTS at all (see `dolby-targets-per-dts-type.md`).

**Why.** Chris converted "Planes 2" (two DTS 5.1 tracks, German and English) with
app 0.1.x. The new file came out almost twice the size: the app keeps both DTS tracks
and adds two TrueHD tracks (about 2.1 GB and 2.0 GB, both checked bit for bit). Two
questions follow: can the app leave the original out once the new track is proven
identical, and would FLAC be smaller enough to be the better choice?

## 1. Sizes measured on the reference clips

Each clip's first audio track decoded the way the engine does it (`-flags bitexact`
for DTS, 24-bit), then encoded with FLAC exactly as the engine does
(`-c:a flac -compression_level 8`) and with `thdenc` 0.1.0 at its defaults (the app's
settings). Bitrates in Mbit/s; "original" is the source track as stored.
FFmpeg 6.1.1 (the session's) made the FLAC; the app's n9.1 uses the same FLAC encoder
settings, so the size can differ only marginally.

| Clip | Layout | Original | FLAC | TrueHD (`thdenc`) | FLAC smaller by | New track vs original |
|---|---|---|---|---|---|---|
| `sample_5.1_DTS` (lossy core, 1509 kbit/s) | 5.1 | 1.51 | 4.02 | 4.21 | 4.6 % | **2.7 to 2.8 × larger** |
| `sample_7.1_DTS-HD-HRA` | 7.1 | 2.05 | 5.32 | 5.57 | 4.6 % | 2.6 to 2.7 × larger |
| `sample_7.1_DTS-HD-MA` | 7.1 | 5.98 | 5.13 | 5.29 | 2.9 % | 0.86 to 0.88 × (smaller) |
| `sample_7.1_DTS-HD-MA_DTS-X` (7.1 bed) | 7.1 | 3.46 | 1.45 | 1.64 | 12.0 % | 0.42 to 0.48 × (smaller) |

Reading:

- **FLAC is only 3 to 5 % smaller than our TrueHD** on three of the four DTS clips
  (12 % on the quiet DTS:X clip). Part of the TrueHD overhead is the 5.1 and stereo
  downmixes it carries for smaller decoders. Switching targets would barely help.
- **The real saving is leaving the original out.** With DTS-HD MA the new track is
  smaller than the original, so a file without the original is *smaller* than the
  source. Keeping both is what nearly doubles the file.
- **A lossless copy of a lossy DTS core is 2.7 × the original's size** and carries
  exactly the same sound (it is the decode of that lossy track).

## 2. Does FLAC reach the Arc Ultra as multichannel?

From Arc test 2 (`docs/research/arc-test-2.md`, results 2026-11-30):

- FLAC 7.1 and FLAC 5.1 both played; the Arc reported `0x07100016` (7.1, PCM) and
  `0x05100016` (5.1, PCM). mpv sent them as 8 and 6 channel PCM (WASAPI exclusive).
  The Sonos app shows **no badge** for multichannel PCM.
- That test ran with the kit's own mpv 0.41, not Plex HTPC (libmpv 0.38). Test 1's
  FLAC 7.1 clip played in Plex HTPC.
- **Not verified:** that every FLAC channel comes out of the right speaker (test 2's
  picture didn't match the beep order, see its "Kit flaw"), and FLAC 7.1 in a whole
  film in Plex (check 6 of the real-movie Arc test, still open).
- Sonos lists multichannel PCM as needing eARC
  ([Supported home theater audio formats](https://support.sonos.com/en-us/article/supported-home-theater-audio-formats)).
  Chris's TV passes it; other chains may downmix PCM to stereo.

**Recommendation: no "suggested" target; TrueHD stays the main track.** The app has
no suggested target today (Add FLAC and Add TrueHD are equal buttons), and the
numbers give no reason to steer people to FLAC: it saves 3 to 5 %, the Arc shows no
format for it, its speaker order isn't checked yet, and it depends on the player
decoding and the TV passing multichannel PCM. TrueHD goes to the Arc as Dolby TrueHD
7.1 / 5.1 untouched (Arc test 3).

**Decided by Chris (2026-12-06): TrueHD stays the main target, FLAC is not suggested.**
His reasons: files with FLAC never show a format in the Sonos app, and the player
decodes FLAC itself, so it can change the audio before it reaches the soundbar
(TrueHD is bitstreamed untouched). What does matter: add **one** new track per source
track, not both (the real-movie test sheet asked for both only to test both).

(Update 2026-12-05: the app does get a suggested target per DTS kind, TrueHD for
DTS-HD MA and DTS:X, E-AC-3 for lossy DTS; FLAC stays a choice everywhere and is never
the suggested one. See `dolby-targets-per-dts-type.md`.)

## 3. Lossy DTS core: superseded

**Corrected 2026-12-05 (Chris).** An earlier version of this section said the Arc plays
the plain DTS core, and proposed only a tooltip on Add FLAC / Add TrueHD for lossy DTS.
That was wrong for Chris's chain: it plays **no DTS of any kind**, which is why the
project exists. Every DTS track needs a Dolby copy; for lossy DTS the sensible one is
Dolby Digital Plus (E-AC-3), not a lossless copy 2.7 times the original's size. The
"Arc plays plain DTS" tooltip is dropped. The target for each kind of DTS, the new Add
E-AC-3 button and its check are planned in `dolby-targets-per-dts-type.md`.

## 4. Leaving the original out: design

### Control (existing controls only)

- On a source row that has at least one new track, a **Remove** text button appears in
  the buttons column, left of Add FLAC. It is the control the new rows already use for
  Remove, so no new widget.
- Clicked, the source row is dimmed like a locked row (same opacity), its Default radio
  is disabled, and the button reads **Keep**. Clicking Keep undoes it.
- Tooltips: Remove: "Leave this track out of the new file. The new track is checked
  against it first." (Bit for bit for FLAC and TrueHD, by sound for E-AC-3.) Keep: "Copy this track to the new file."
- The line under the table names it, in the same sentence style:
  "Video, subtitles, chapters and attachments are copied over unchanged. Track 1 is left
  out." (or "Tracks 1 and 2 are left out.")
- Removing the last new track made from a source row turns that row back to Keep (an
  original is never left out without its replacement).

MKVToolNix calls the same thing unticking "Copy item"; HandBrake and VidCoder have no
such option (they always encode). "Remove" + "Keep" matches what the row already says
for new tracks and needs no new column.

### Default state

**Off (Keep) for every track.** Nothing about the source disappears unless the user asks,
consistent with "new tracks aren't set as default automatically". If Chris wants it on by
default for batches, a Settings checkbox under "After encoding" ("Leave out the original
when a new track is made from it") can come later; it's a separate decision.

### Safety

- **The source file is never changed.** The app always writes a new file; the original
  stays on disk with every track. The only risk is the user deleting the original after
  a bad conversion, so the new file must only exist if it's right.
- **The check is forced for a track whose original is left out** (bit for bit for a
  FLAC or TrueHD copy; the sound check of `dolby-targets-per-dts-type.md` §3 for an
  E-AC-3 copy), even when
  Settings' "Compare the new tracks with the source" is off. That setting then only
  governs tracks whose original is kept. Tooltip on Remove says the check happens.
  (Rejected alternative: disabling Remove while the check is off. It adds a state the
  user has to work out, and turning the setting off later would need special handling
  for files already set up.)
- **Check fails, Stop, or any error:** exactly as today, the file is Failed and the
  partial file is deleted; nothing is saved. A new file without the original can only
  appear after its new track was decoded from that very file and matched the source's
  PCM (MD5 and sample count; engine step 3).
- The check after writing expects the left-out track to be missing (track count,
  order, IDs), and "Also check video, subtitles, chapters and attachments" skips it.

### Default track

- If the left-out track is the default (picked, or the source's own default), the
  Default radio moves to the first new track made from it, at once, so the user sees it
  and can change it. Keep does not move it back.
- The new track takes the original's place in the track order (it is already written
  right after its source), so a player that picks the first audio track still finds it.
- Default column tooltip, last sentence: "New tracks aren't set as default
  automatically, unless they replace the default track."

### Engine (app-core)

- `Plan` gets the set of source track IDs to leave out; `validate` refuses a left-out
  track without a new track, and a `DefaultAudio::Source` that points at one.
- mkvmerge leaves it out with `--audio-tracks !ID[,ID]` on the source; the track order
  argument drops it.
- `estimated_new_bytes` / `preflight` subtract the left-out tracks (the space check
  now overestimates).
- Tests: left-out track missing and new track in its place; default moved; check forced
  with `full_check` off; a failing check leaves no file; two left-out tracks in one file
  (the Planes 2 case).
- `docs/CONVERSIONS.md`: no mark changes (nothing new is decoded or encoded); the build
  PR records that in its dated line.

## 5. Effort

One build thread, Opus 5.5 medium, after the Dolby targets build
(`dolby-targets-per-dts-type.md`): editor and Slint changes, engine and tests,
screenshots of the setup screen with a left-out track in light and
dark. About 60 to 90 minutes plus CI. Medium is enough; nothing here is codec work.

**Faster/cheaper option (labeled as such):** only the Settings checkbox (all originals
with a new track left out), no per-track Remove/Keep. About 30 to 45 minutes, but it
can't keep one original and drop another in the same file.
