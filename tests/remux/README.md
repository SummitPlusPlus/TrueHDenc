# Remux fixture

`fixture.mkv` is a synthetic four-second film with what real disc rips carry,
for the conversion engine's copy check (`app-core/tests/engine.rs`,
`docs/research/app-engine.md` §1). It is not a disc clip; the DTS track is cut
from `tests/reference/sample_7.1_DTS-HD-MA.mka`.

Built on 2026-12-01 by `make_fixture.py` (FFmpeg 6.1.1 with libx265,
mkvmerge 82). Rebuilding gives a different file (encoder versions, UIDs);
the tests only rely on what is listed below.

SHA-256: `31380c60307137a2aa18d46d7b10bd642c4e75394da39594351c33e7f8ba189e`

| Track | Codec | Language | Name, flags |
|---|---|---|---|
| 0 | HEVC Main 10, 320×180, 23.976 fps, BT.2020 PQ with HDR10 mastering and light levels, Dolby Vision 8.1 (an RPU written by the script in every access unit; dvvC configuration from mkvmerge) | und | default |
| 1 | DTS-HD MA 7.1, 48 kHz, 24-bit (first 4 s of the reference clip) | es-419 | "DTS-HD MA 7.1", default, original |
| 2 | AC-3 stereo 192 kbit/s (a sine) | en | "Director's commentary", commentary |
| 3 | HDMV PGS, 1920×1080 canvas, 2 subtitles | pt-BR | "Portuguese (Brazil)" |
| 4 | HDMV PGS, 1 subtitle | es-419 | "Forced", default, forced |
| 5 | SubRip, UTF-8 | de-CH | hearing impaired |
| 6 | ASS | zh-Hant | "Signs & songs" |

Also: title "Remux fixture", chapters at 0:00 and 0:02 with English and German
names, three global tags, and the font `Caladea-Regular.ttf` (SIL Open Font
License 1.1, from the `fonts-crosextra-caladea` package) as attachment with
MIME type `font/ttf` and a description.
