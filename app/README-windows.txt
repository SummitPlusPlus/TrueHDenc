DTS2TrueHD for Windows x64 (test build, step A1)
=================================================

This build shows the app's window, its file list and drag and drop. It can't
convert anything yet: Start stays greyed out until the conversion engine is
added (steps A3 and B3 of the build plan).

Try it
------
1. Unzip the folder anywhere you can write to, for example your Desktop.
2. Run DTS2TrueHD.exe. Windows SmartScreen may ask the first time, because the
   program isn't signed: click "More info", then "Run anyway".
3. Drag MKV files, or a folder with MKV files, from Explorer onto the window.
   Add files... and Add folder... do the same through the usual dialogs.
   A folder adds the MKV files directly inside it, not those in subfolders.
4. Click a file to select it, Ctrl+click or Shift+click for more, then Remove
   or the Delete key. Ctrl+A selects all.

The window follows the Windows light or dark mode and your accent colour
(Settings > Personalization > Colors).

Portable
--------
Nothing is written to AppData or the registry. Settings are kept in a "data"
folder next to DTS2TrueHD.exe; delete the folder to start fresh.

If dropping files does nothing, check that DTS2TrueHD isn't running as
administrator: Windows doesn't let Explorer drop files onto programs that run
with higher rights.
