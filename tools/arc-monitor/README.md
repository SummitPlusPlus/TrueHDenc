# Arc test runner and input monitor

`Watch-ArcInput.ps1` (started by `Start-Arc-Test.bat`) plays the test clips one after
the other with mpv and logs, every 0.5 s, the audio format the Sonos soundbar says it
is receiving (UPnP `DeviceProperties.GetZoneInfo`, field `HTAudioIn`, port 1400). That
shows what actually arrived over HDMI/eARC, even when the soundbar stays silent; mpv's
log shows what the PC sent. Background: `docs/research/arc-test-2.md`.

Runs on Windows PowerShell 5.1 (built into Windows).

## The test kit

`make-kit.sh` builds a kit such as `arc-test-3-kit.zip`:

```
Start-Arc-Test.bat      double-click this
Watch-ArcInput.ps1
README.txt
mpv\                    mpv 0.41.0 for Windows (unchanged release build)
clips\                  the test clips, played in name order
```

What happens: it finds the soundbars on the network (UPnP search from every adapter, then a direct search of port 1400 on the local /24 networks if UPnP gets no answer) and asks which one if there
are several (an Arc is the default), asks you to close Plex (WASAPI exclusive mode
allows one player), then plays each clip full screen with TrueHD passthrough. After
each clip it asks three questions (sound, what the Sonos app showed, anything else). At
the end it zips the logs to `arc-test-N-results-<time>.zip` (named after the kit folder, `arc-test-N-kit`) next to the .bat and opens
Explorer on it.

Other uses: `Start-Arc-Test.bat -Ip <address>` skips the search;
`Start-Arc-Test.bat -WatchOnly` only logs the soundbar while you play something
yourself (for example in Plex), until Ctrl+C.

## Codes

From SoCo (`soco/core.py`, `AUDIO_INPUT_FORMATS`), for example 22 "No audio",
84934716 "Dolby TrueHD 5.1", 118489148 "Dolby TrueHD 7.1", 118489090 "Multichannel
PCM 7.1". Codes the table doesn't know are printed raw, with the layout (high byte,
then LFE nibble) and codec (low byte) split out. That split is inferred from the known
codes, not documented by Sonos.

Status: written 2026-11-30 without access to a Windows machine or a Sonos device, so
the first run on the HTPC is also its first test.
