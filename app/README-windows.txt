DTS2TrueHD {version} for Windows x64
=====================================

DTS2TrueHD adds Dolby TrueHD or FLAC audio tracks to MKV files, so that films
with 7.1 DTS-HD audio play in 7.1 on a Sonos Arc Ultra through Plex. It writes
a new file and never changes the one you started from.

Get started
-----------
1. Unzip the whole folder anywhere you can write to, for example
   Documents\DTS2TrueHD. Keep the "tools" folder next to DTS2TrueHD.exe:
   the app reads and writes files with the programs in it.
2. Run DTS2TrueHD.exe. The program isn't signed, so Windows SmartScreen asks
   the first time: click "More info", then "Run anyway".
3. Drag MKV files, or a folder with MKV files, from Explorer onto the window,
   or use Add files... and Add folder.... A folder adds the MKV files directly
   inside it, not those in subfolders.
4. Click a file to see its audio tracks. Add TrueHD or Add FLAC adds a new
   track right after the track it's made from. Hover a greyed-out button to
   see why it can't be used. Pick the default track in the Default column and
   change a new track's name in its box.
5. The new file goes next to the source, with "(DTS2TrueHD)" added to its
   name. Change it with Destination and Browse..., or for every file in
   Settings.
6. Click Start. Stop ends the file being encoded and deletes what was written
   for it; files already completed stay. When done can put the PC to sleep or
   shut it down after the queue, with a 60-second countdown you can cancel.

Which tracks can be converted
-----------------------------
- DTS-HD Master Audio, DTS-HD High Resolution, DTS and DTS:X (its 7.1 bed),
  PCM and FLAC: to Dolby TrueHD and FLAC.
- Dolby TrueHD (also with Atmos, its 7.1 part): to FLAC.
- Dolby Digital and Dolby Digital Plus (also with Atmos): nothing to do, the
  Arc plays them as they are.

Checks
------
After each file, the new tracks are decoded from the new file and compared
bit for bit with the source track. In Settings, "Also check video, subtitles,
chapters and attachments" compares every copied track packet by packet as
well (it takes longer; off by default).

Portable
--------
Nothing is written to AppData or the registry. Settings and logs are kept in
a "data" folder next to DTS2TrueHD.exe (Settings > Open log folder); delete it
to start fresh. Moving the folder takes everything with it. The folder must be
somewhere you can write to, so not under C:\Program Files.

If dropping files does nothing, check that DTS2TrueHD isn't running as
administrator: Windows doesn't let Explorer drop files onto programs that run
with higher rights.

The window follows the Windows light or dark mode and your accent colour.

Licences
--------
DTS2TrueHD is open source under the Apache License 2.0 (LICENSE.txt,
NOTICE.txt). The other open-source parts are listed in
THIRD-PARTY-NOTICES.txt. The tools folder holds FFmpeg (LGPL) and mkvmerge
from MKVToolNix (GPL) with their licences; their source code is published
with each release on https://github.com/SummitPlusPlus/TrueHDenc/releases.
