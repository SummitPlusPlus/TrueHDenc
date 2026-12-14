# Remove a track (app 0.3)

Asked by Chris on 2026-12-14: some films have audio tracks he doesn't want
(commentaries), and he wants to drop them from the new file without adding
anything. Plan posted and GO given on 2026-12-14.

## What it does

- Every source audio row of the Audio tracks pane gets a borderless
  **Remove** button (the same `TextButton` new tracks already have), after
  Replace. All audio formats, Dolby tracks included: removing doesn't depend
  on what a track can be turned into.
- Clicking it leaves the track out of the new file: the row is dimmed as a
  replaced row, the button reads **Keep** (which copies the track again), and
  the format list, Add and Replace are off with the tooltip "This track is
  removed. Click Keep to copy it to the new file again."
- The line under the table names it like a replaced track ("Track 3 is left
  out."). The file list shows the file as Ready; when nothing is added, the
  New tracks column reads "Track 3 removed".
- Off, with the reason as tooltip, on a track that has new tracks ("Use
  Replace to put a new track in its place") and on the last audio track the
  new file would have ("The new file needs at least one audio track.").
- Removing the track shown as default moves the default to the first audio
  track of the new file, in table order (a kept source track or, for a
  replaced one, its first new track). Keep doesn't move the default back.

## How it's built

- No new field in `Plan`: a removed track is in `left_out` with no new track
  made from it. `Plan::validate` no longer requires a new track for every
  left-out one; it now requires that the job changes something
  (`Plan::has_changes`) and that at least one audio track stays (a file
  without audio tracks keeps passing, so video-only sources aren't refused
  for that).
- The engine needed no change: `--audio-tracks !ids` already leaves the
  tracks out, `order()` already skips them, a job with no new tracks encodes
  nothing, muxes, and runs the check after writing (track count and order,
  every kept track's codec, language, name, flags, default flag, channels and
  rate) and, with "Compare copied tracks", the packet-by-packet copy check.
- The editor tells Remove from Replace by whether the track has new tracks
  (`Setup::is_removed`); removing the last new track of a replaced track
  still keeps it again, as in 0.2. Add and Replace do nothing on a removed
  track.

## Tests

- Engine (`app-core/tests/engine.rs`, `remove_leaves_a_track_out_with_nothing_added`):
  two DTS tracks; removing the second gives a file with every other track,
  in order, unchanged and packet-identical, no new tracks in the report;
  removing the default alone is refused until another track is the default;
  removing every audio track is refused. CI's engine count is now 15.
- Editor (`app/src/editor.rs`): Remove/Keep labels and tooltips, default
  moves, last track, no Remove on tracks with new tracks, Add/Replace off on
  removed tracks, file list column.
- Window (`app/src/main.rs`, `ui_tests::window`): clicking "Remove track 3"
  and "Keep track 3".
- CI screen `14-removed` (`--screen removed`): the 0.2 mockup's files with
  the commentaries of Sicario and Blade Runner 2049 removed.
