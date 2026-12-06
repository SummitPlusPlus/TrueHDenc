# Add or Replace, with the recommended format marked

2026-12-06. Plan and mockup only: Chris gave the GO on 2026-12-06 and it was built in app 0.2; what was built, measured and changed from this plan is in `app-020-add-or-replace.md`.

Mockup (interactive, light and dark):
https://claude.ai/artifact/1Ad459qYZgXegppCuvmxHr

**What Chris asked (2026-12-06).** The next app version should let each source track
either **Add** a new track in the chosen format (the original stays) or **Replace** the
original with the new format, and it has to **recommend** the best target format for
each source, which can be any kind of DTS or PCM. Targets: AC-3, E-AC-3, TrueHD (FLAC
stays a choice but is never recommended).

**Chris, 2026-12-06 (after the first mockup):** E-AC-3 must **always** be selectable,
for every DTS and PCM track, lossless ones included (it is never the recommended one
there). And the recommended format is marked with the text "(Recommended)", **no star
icon**.

This plan joins and supersedes the UI parts of two earlier plans:

- `drop-original-track.md` (Remove/Keep on the source row). **Replace is that feature.**
  Its safety rules stay as written: the source file is never changed, the check is
  forced for a track whose original is left out, nothing is saved on a failed check.
- `dolby-targets-per-dts-type.md` §3 (a third "Add E-AC-3" button, the suggested
  button in the accent colour). The target per source, bitrates, engine work, the
  E-AC-3 checks and the Arc check of that plan stay; only the controls change.

The full table of source variants and their recommended target is in
`dolby-targets-per-dts-type.md` §2 and §6.

## 1. The controls

Each source row of the Audio tracks pane gets, in its buttons column:

`[ TrueHD 7.1 (Recommended)  ▾ ]  [ Add ]  [ Replace ]`

- **Format list** (Slint `ComboBox`): only the formats this source can give, the
  recommended one **first and selected** when the file is added. Labels as the
  Codec column already writes them: "TrueHD 7.1", "E-AC-3 5.1", "AC-3 5.1", "FLAC 7.1".
  Formats that can't be made are left out of the list, not shown disabled (Slint's
  `ComboBox` has no per-item disabled state, and Microsoft's guidance for choices that
  don't apply is to remove them).
- **Add**: adds the chosen format as a new track under the source, exactly as Add
  FLAC / Add TrueHD do today. Greyed out once that format has been added for this
  source (as Add FLAC is today). Tooltip: "Add a TrueHD 7.1 track and keep this one."
- **Replace**: adds the chosen format (if it isn't there yet) and leaves the original
  out of the new file. The source row is dimmed, its Default radio is disabled, and
  the button reads **Keep**; Keep undoes it (the new track stays). Tooltip: "Put
  TrueHD 7.1 in place of this track. The new track is checked against it first."
  Keep: "Copy this track to the new file again."
- New tracks keep their **Remove** text button. Removing the last new track of a
  replaced source brings the original back (never left out without its replacement).
- If the replaced track was the default, the Default radio moves to its first new
  track (the user can still pick another).
- The line above Destination names what is left out: "Video, subtitles, chapters and
  attachments are copied over unchanged. Track 1 is left out." / "Tracks 1 and 2 are
  left out."
- Dolby sources (AC-3, E-AC-3, TrueHD, Atmos): list and buttons greyed out, with
  today's tooltip ("Dolby Digital plays on the soundbar as it is. A copy would only be
  bigger.").
- Lossy DTS rows show the bitrate in the Format column ("48 kHz, 768 kbps") instead of
  "24-bit" (the decode depth, which says nothing about a lossy track); it explains why
  the E-AC-3 copy gets 768 or 1024 kbps.

Why two buttons and not an Add/Replace radio or a split button: Microsoft's Win32
guidance says that when radio buttons would only change how a command is performed,
present the command variations instead, so the user acts in one click
([Radio buttons](https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-radio-buttons),
"Is this the right control?"). A combo box for the format matches HandBrake's Audio
tab, where each track row has a Codec drop-down.

Nothing is added automatically when a file is added: the file stays "No changes"
until the user clicks Add or Replace (as today). **Chris decided 2026-12-06: the
recommended track is not added automatically.**

**Mockup approved as written by Chris, 2026-12-06** (the version after PR #14).

### Default for new users

The list preselects the recommended format, so for the usual case the user only
clicks Add or Replace. Replace is not the default action: nothing about the source
disappears unless asked (same reason as `drop-original-track.md` §4).

## 2. How the recommended format is marked

Research, 2026-12-06:

| Source | What it uses for "recommended" |
|---|---|
| Microsoft Win32 guidelines, [radio buttons](https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-radio-buttons) and [command links](https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-command-links) | "If an option is strongly recommended, add '(recommended)' to the label." Put the most likely option first; make it the default. No icon. |
| Windows 11 Settings (Display) | Text in the drop-down item: "1920 × 1080 (Recommended)", "150% (Recommended)", shown in the closed combo box too. No icon. |
| Fluent 2 / WinUI | No "recommended" component or icon. The star is used for Favorites (File Explorer, Photos); the sparkle has come to mean Copilot/AI. |
| HandBrake, VidCoder | No recommended marker found in either app or their docs; HandBrake names its starting preset only in its documentation. |

**Proposal:** the word, as Windows 11 writes it today: **"(Recommended)"** after the
format name, on the first item, and the list opens with it selected. It needs no
explanation, reads naturally to screen readers, and has no look of its own that could
clash with the approved design (no badges, pills, tints or accent bars). The mockup
first showed an outlined star icon as an alternative; **Chris chose the text and
ruled out the star (2026-12-06)**, so the star artboard was removed.

Capital R: Windows 11 Settings writes "(Recommended)"; the Windows 7 guidelines wrote
"(recommended)". We follow what users see in Windows today.

## 3. Tooltips per format (in the mockup)

- TrueHD for DTS-HD MA / DTS:X: "Dolby TrueHD, lossless: the same sound as the DTS-HD
  track, bit for bit."
- TrueHD for PCM: "Dolby TrueHD, lossless and bitstreamed, so the player can't change
  it. About 0.6 times the size of the PCM track."
- TrueHD for lossy DTS: "Lossless copy of this DTS track: sounds the same, about 3 times
  larger."
- TrueHD for HRA 7.1: "Dolby TrueHD 7.1. Only TrueHD keeps all 8 channels; about 2.7
  times the size of the DTS track."
- E-AC-3: "Dolby Digital Plus at 1024 kbps. Smaller than the DTS track and plays on
  Dolby-only soundbars." / for 6.1 and 7.1 sources: "…using the track's own 5.1
  downmix." / for 96/24: "…made from the track's 48 kHz core."
- E-AC-3 for DTS-HD MA / DTS:X: "Dolby Digital Plus 5.1 at 1024 kbps(, using the
  track's own 5.1 downmix). Lossy, about a fifth of the TrueHD track's size."
- E-AC-3 for PCM: "Dolby Digital Plus 5.1 at 1024 kbps(, downmixed to 5.1 / resampled
  to 48 kHz). Lossy, about a quarter of the TrueHD track's size."
- AC-3: "Dolby Digital at 640 kbps. For older receivers without Dolby Digital Plus."
- FLAC: "Lossless. Players decode FLAC and send PCM, which the player or Windows can
  still change on the way."

## 4. Build notes

- `app-core/src/offer.rs` returns, per source track, the ordered list of targets
  (first = recommended) instead of two yes/no answers; `probe.rs` splits DTS by profile
  (`dolby-targets-per-dts-type.md` §3) and reads the bitrate for lossy DTS.
- `editor.rs`: per source track the chosen format, the added formats and a
  `left_out` flag; the plan passes left-out tracks to mkvmerge as not copied. Tests
  without a window, as today.
- `tracks.slint`: `ComboBox` + two buttons in the buttons column (the column grows from
  about 230 to 350 px; Track name gives the room).
- E-AC-3 / AC-3 for lossless sources: DTS 6.1 / 7.1 use the stream's own 5.1 downmix
  (`-downmix 5.1(side)`); PCM 6.1 / 7.1 is folded to 5.1 by the engine; 88.2 kHz and
  above is resampled to 48 kHz. The sound check compares against that 5.1 / 48 kHz PCM.
- AC-3: FFmpeg's `ac3` encoder has to be enabled next to `eac3`
  (`scripts/ffmpeg-config.sh`); 640 kbps for 5.1, 448 for 2.0 and less. Same check as
  E-AC-3 (stored packets hash + sound check).
- `docs/CONVERSIONS.md` marks change only when each target is built and verified.

**Effort:** build together with the Dolby-targets plan, one thread, **Opus 5.5, high
effort** (the E-AC-3 delay and sound check need care). About 3 to 4 hours plus CI for
both (Dolby targets 2 to 3 h, Add/Replace UI and left-out tracks 1 h).
**Faster/cheaper option (labeled as such):** keep today's buttons, add "Add E-AC-3",
mark the recommended button with "(Recommended)" in its tooltip only, and a Remove/Keep
button for the original: about 2 hours, but three to four buttons per row and no
format list.
