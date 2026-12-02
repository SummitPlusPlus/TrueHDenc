thdenc for Windows x64
======================

thdenc.exe    Encodes PCM (a WAV file) to a raw Dolby TrueHD stream (.thd).
thdcheck.exe  Strict checker for TrueHD streams: PASS, warnings or errors.

Both are command-line programs. Open a Command Prompt or PowerShell in this
folder and run, for example:

  thdenc film.wav -o film.thd
  thdcheck film.thd

thdenc takes 16 to 24-bit PCM at 44.1 to 192 kHz in any layout from mono to
7.1 (the layout comes from the WAV channel mask). "thdenc --help" lists every
option. To get a WAV from a film track and put the result back into an MKV,
use FFmpeg:

  ffmpeg -i film.mkv -map 0:a:0 -c:a pcm_s24le -rf64 auto film.wav
  ffmpeg -i film.mkv -i film.thd -map 0 -map 1:a -c copy film-truehd.mkv

thdcheck reads .thd files directly; for .mkv or .mka files it needs ffmpeg.exe
on the PATH or --ffmpeg PATH.

The streams thdenc writes on Windows are byte for byte the ones the Linux
build writes, on one thread or many.

License: Apache-2.0 (LICENSE, NOTICE).
