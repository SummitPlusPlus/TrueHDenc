DTS2TrueHD for Windows x64 (test build, step B2)
=================================================

This build reads your MKV files and lets you set up the new audio tracks for
each one. It can't convert anything yet: Start stays greyed out until the
queue is added (step B3 of the build plan).

Try it
------
1. Unzip the folder anywhere you can write to, for example your Desktop.
   Keep the "tools" folder next to DTS2TrueHD.exe: the app reads each file
   with the programs in it (ffprobe from FFmpeg, mkvmerge from MKVToolNix).
2. Run DTS2TrueHD.exe. Windows SmartScreen may ask the first time, because the
   program isn't signed: click "More info", then "Run anyway".
3. Drag MKV files, or a folder with MKV files, from Explorer onto the window.
   Add files... and Add folder... do the same through the usual dialogs.
   A folder adds the MKV files directly inside it, not those in subfolders.
4. Click a file to see its audio tracks below the list. Add FLAC and
   Add TrueHD add a new track under the track they're made from; hover a
   greyed-out button to see why it can't be used. Pick the default track with
   the Default column, change a new track's name in its box, and change where
   the new file goes with Destination and Browse...
5. Ctrl+click or Shift+click selects more files, then Remove or the Delete
   key takes them off the list. Ctrl+A selects all.

Nothing is written to your files: the new file is only made once Start works.

The window follows the Windows light or dark mode and your accent colour
(Settings > Personalization > Colors).

Portable
--------
Nothing is written to AppData or the registry. Settings are kept in a "data"
folder next to DTS2TrueHD.exe; delete the folder to start fresh.

If dropping files does nothing, check that DTS2TrueHD isn't running as
administrator: Windows doesn't let Explorer drop files onto programs that run
with higher rights.

The tools folder holds FFmpeg (LGPL) and mkvmerge (GPL) with their licence
texts and readmes.
