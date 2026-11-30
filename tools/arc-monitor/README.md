# Arc input monitor

`Watch-ArcInput.ps1` logs the audio format a Sonos soundbar says it is receiving
(UPnP `DeviceProperties.GetZoneInfo`, field `HTAudioIn`, port 1400), every 0.5 s, with a
timestamp on every change. It shows what actually arrived over HDMI/eARC, even when the
soundbar stays silent. Background: `docs/research/arc-test-2.md`.

Runs on Windows PowerShell 5.1 (built into Windows); nothing to install.

## Use

1. Copy this folder to the HTPC.
2. Double-click `Watch-ArcInput.bat`. It finds the soundbar by itself (SSDP) and asks
   which one to use when there are several (an Arc is the default); if it
   can't, run `Watch-ArcInput.bat -Ip <address>` (Sonos app: Settings > System >
   About My System).
3. Play the test clips in Plex HTPC as usual. Press Ctrl+C when done.

Optional, to also log what the PC sends: install mpv and run

    Watch-ArcInput.bat -Mpv C:\path\to\mpv.exe -ClipFolder D:\arc-test-2

Close Plex HTPC first (WASAPI exclusive mode allows one player). It plays each clip
with TrueHD passthrough and writes an mpv log per clip.

Logs go to `logs\` next to the script: `arc-input-*.log` (changes and clip markers),
`arc-input-*.csv` (every sample), `mpv-*.log`.

## Codes

From SoCo (`soco/core.py`, `AUDIO_INPUT_FORMATS`), for example 22 "No audio",
84934716 "Dolby TrueHD 5.1", 118489148 "Dolby TrueHD 7.1", 118489090 "Multichannel
PCM 7.1". Codes the table doesn't know are printed raw, with the layout (high byte,
then LFE nibble) and codec (low byte) split out. That split is inferred from the known
codes, not documented by Sonos.

Status: written 2026-11-30 without access to a Windows machine or a Sonos device, so
the first run on the HTPC is also its first test.
