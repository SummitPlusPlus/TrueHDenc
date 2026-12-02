# TrueHD survey: raw material

Supporting files for [../truehd-atmos-survey.md](../truehd-atmos-survey.md).

| File | What it is |
|---|---|
| `truehdd-verify-2026-11-30.txt` | Full `truehdd verify` output (truehdd commit 3918612) for Arc clip A (harlettizer, 2 substreams), Arc clip B (subwoofa, 3 substreams), and the Dolby 7.1 and Atmos references from `tests/reference/`. |
| `scripts/timing.py` | `input_timing` gaps, declared peak rate, and units arriving faster than the peak allows. `python3 timing.py file.thd` |
| `scripts/dirflags.py` | Substream directory flags (DRC words, reserved bit) and major sync interval. |
| `scripts/outtiming.py` | `output_timing` minus `input_timing` at each restart. |
| `scripts/chmean.py` | Decodes `channel_meaning` and the 16-channel (Atmos) channel meaning from the first major sync. |

The scripts are quick research tools, not part of the test harness. They read raw `.thd`
streams (extract with `ffmpeg -i in.mka -map 0:a:0 -c copy -f truehd out.thd`).

Source documents (Dolby 2018 high-level bitstream description, Dolby 2019 TrueHD in
ISO BMFF, AES Tokyo 1999 MLP paper) are not committed because Dolby and the AES hold
the copyright. Copies are in the project files under `research/truehd-specs/`; the 2018
document is also on the Internet Archive.
