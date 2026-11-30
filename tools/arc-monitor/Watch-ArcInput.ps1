<#
.SYNOPSIS
  Logs the audio format a Sonos soundbar says it is receiving, while you play test clips.

.DESCRIPTION
  Asks the soundbar over the local network (UPnP DeviceProperties.GetZoneInfo, field
  HTAudioIn, port 1400) every half second and logs every change with a timestamp.
  This is the format the soundbar itself reports, so it shows what arrived over HDMI/eARC
  even when the soundbar stays silent.

  Mode 1 (default): just watch. Play the clips in Plex HTPC as usual; press Ctrl+C to stop.
  Mode 2 (-Mpv and -ClipFolder): plays every .mkv in the folder with mpv (WASAPI exclusive,
  TrueHD passthrough), writes one mpv log per clip, and marks each clip in the soundbar log.
  Close Plex HTPC first in this mode, because exclusive mode allows only one player.

  Output goes to a "logs" folder next to this script:
    arc-input-<time>.log   every format change, plus clip markers
    arc-input-<time>.csv   every sample
    mpv-<clip>.log         (mode 2) mpv's own log: what the PC actually sent

  Code table from SoCo (soco/core.py, AUDIO_INPUT_FORMATS). Codes that table doesn't know
  are printed raw, with the layout and codec bytes split out (an inferred reading).

.EXAMPLE
  .\Watch-ArcInput.ps1
.EXAMPLE
  .\Watch-ArcInput.ps1 -Ip 192.168.1.50
.EXAMPLE
  .\Watch-ArcInput.ps1 -Mpv "C:\mpv\mpv.exe" -ClipFolder "D:\arc-test-2"
#>
[CmdletBinding()]
param(
    [string]$Ip,
    [double]$Interval = 0.5,
    [string]$Mpv,
    [string]$ClipFolder,
    [string]$LogDir = (Join-Path $PSScriptRoot "logs")
)

$ErrorActionPreference = "Stop"

$Formats = @{
    0 = "No input connected"; 2 = "Stereo"; 7 = "Dolby 2.0"; 18 = "Dolby 5.1"; 21 = "No input"
    22 = "No audio"; 59 = "Dolby Atmos (DD+)"; 61 = "Dolby Atmos (TrueHD)"; 63 = "Dolby Atmos (MAT 2.0)"
    33554434 = "PCM 2.0"; 33554454 = "PCM 2.0 no audio"; 33554488 = "Dolby 2.0"
    33554490 = "Dolby Digital Plus 2.0"; 33554492 = "Dolby TrueHD 2.0"; 33554494 = "Dolby Multichannel PCM 2.0"
    84934658 = "Multichannel PCM 5.1"; 84934713 = "Dolby 5.1"; 84934714 = "Dolby Digital Plus 5.1"
    84934716 = "Dolby TrueHD 5.1"; 84934718 = "Dolby Multichannel PCM 5.1"; 84934721 = "DTS 5.1"
    118489090 = "Multichannel PCM 7.1"; 118489146 = "Dolby Digital Plus 7.1"; 118489148 = "Dolby TrueHD 7.1"
}
$CodecBytes = @{ 0x02 = "PCM"; 0x16 = "no audio"; 0x38 = "Dolby Digital"; 0x39 = "Dolby Digital"
    0x3A = "Dolby Digital Plus"; 0x3C = "Dolby TrueHD"; 0x3E = "Dolby Multichannel PCM"; 0x41 = "DTS" }

function Describe-Format([long]$code) {
    if ($Formats.ContainsKey([int]$code)) { return $Formats[[int]$code] }
    $main = ($code -shr 24) -band 0xFF
    $lfe = ($code -shr 20) -band 0xF
    $codec = $code -band 0xFF
    $name = if ($CodecBytes.ContainsKey([int]$codec)) { $CodecBytes[[int]$codec] } else { "codec byte 0x{0:X2}" -f $codec }
    if ($main -gt 0) { return "UNLISTED: $name, layout $main.$lfe (inferred)" }
    return "UNLISTED code"
}

function Find-Soundbars {
    $found = @{}
    $udp = New-Object System.Net.Sockets.UdpClient
    try {
        $udp.Client.ReceiveTimeout = 800
        $msg = "M-SEARCH * HTTP/1.1`r`nHOST: 239.255.255.250:1900`r`nMAN: `"ssdp:discover`"`r`nMX: 1`r`nST: urn:schemas-upnp-org:device:ZonePlayer:1`r`n`r`n"
        $bytes = [System.Text.Encoding]::ASCII.GetBytes($msg)
        $group = [System.Net.IPEndPoint]::new([System.Net.IPAddress]::Parse("239.255.255.250"), 1900)
        for ($i = 0; $i -lt 3; $i++) { [void]$udp.Send($bytes, $bytes.Length, $group) }
        $deadline = (Get-Date).AddSeconds(3)
        while ((Get-Date) -lt $deadline) {
            $remote = [System.Net.IPEndPoint]::new([System.Net.IPAddress]::Any, 0)
            try { [void]$udp.Receive([ref]$remote) } catch { continue }
            $found[$remote.Address.ToString()] = $true
        }
    } finally { $udp.Close() }

    $result = @()
    foreach ($addr in $found.Keys) {
        try {
            $wc = New-Object System.Net.WebClient
            $xml = $wc.DownloadString("http://${addr}:1400/xml/device_description.xml")
            $model = if ($xml -match "<modelName>([^<]*)</modelName>") { $Matches[1] } else { "?" }
            $room = if ($xml -match "<roomName>([^<]*)</roomName>") { $Matches[1] } else { "?" }
            $result += [pscustomobject]@{ Ip = $addr; Model = $model; Room = $room }
        } catch { }
    }
    return $result
}

function Get-HTAudioIn([string]$addr) {
    $body = '<?xml version="1.0" encoding="utf-8"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/"><s:Body><u:GetZoneInfo xmlns:u="urn:schemas-upnp-org:service:DeviceProperties:1"></u:GetZoneInfo></s:Body></s:Envelope>'
    $wc = New-Object System.Net.WebClient
    $wc.Headers.Add("SOAPACTION", '"urn:schemas-upnp-org:service:DeviceProperties:1#GetZoneInfo"')
    $wc.Headers.Add("Content-Type", 'text/xml; charset="utf-8"')
    $resp = $wc.UploadString("http://${addr}:1400/DeviceProperties/Control", $body)
    if ($resp -match "<HTAudioIn>(\d+)</HTAudioIn>") { return [long]$Matches[1] }
    throw "No HTAudioIn in the answer. Is this a soundbar?"
}

# ---- find the soundbar
if (-not $Ip) {
    Write-Host "Looking for Sonos speakers on the network..."
    $all = @(Find-Soundbars)
    $all | ForEach-Object { Write-Host ("  {0,-15} {1} ({2})" -f $_.Ip, $_.Model, $_.Room) }
    $bars = @($all | Where-Object { $_.Model -match "Arc|Beam|Ray|Playbar|Playbase" })
    if ($bars.Count -eq 0) {
        throw "No soundbar found. Run again with -Ip <address> (Sonos app: Settings > System > About My System)."
    }
    $pick = $bars[0]
    if ($bars.Count -gt 1) {
        # Several soundbars: offer a choice, with an Arc as the default.
        $default = @($bars | Where-Object { $_.Model -match "Arc" })
        $defIndex = if ($default.Count -gt 0) { [array]::IndexOf($bars, $default[0]) } else { 0 }
        for ($i = 0; $i -lt $bars.Count; $i++) {
            Write-Host ("  [{0}] {1,-15} {2} ({3})" -f ($i + 1), $bars[$i].Ip, $bars[$i].Model, $bars[$i].Room)
        }
        $answer = Read-Host ("Which soundbar? Enter for [{0}]" -f ($defIndex + 1))
        $n = 0
        if ([int]::TryParse($answer, [ref]$n) -and $n -ge 1 -and $n -le $bars.Count) { $pick = $bars[$n - 1] }
        else { $pick = $bars[$defIndex] }
    }
    $Ip = $pick.Ip
    Write-Host ("Using {0} ({1}, {2})" -f $pick.Ip, $pick.Model, $pick.Room)
}

New-Item -ItemType Directory -Force -Path $LogDir | Out-Null
$stamp = Get-Date -Format "yyyyMMdd-HHmmss"
$logFile = Join-Path $LogDir "arc-input-$stamp.log"
$csvFile = Join-Path $LogDir "arc-input-$stamp.csv"
"time,code,hex,meaning,clip" | Out-File -FilePath $csvFile -Encoding ascii

$script:last = $null
$script:clip = ""
function Write-Log([string]$line) {
    Write-Host $line
    $line | Out-File -FilePath $logFile -Append -Encoding ascii
}
function Sample {
    $t = Get-Date -Format "HH:mm:ss.fff"
    try {
        $code = Get-HTAudioIn $Ip
        $hex = "0x{0:X8}" -f $code
        $meaning = Describe-Format $code
    } catch {
        $code = -1; $hex = ""; $meaning = "query failed: $($_.Exception.Message)"
    }
    "$t,$code,$hex,`"$meaning`",`"$($script:clip)`"" | Out-File -FilePath $csvFile -Append -Encoding ascii
    if ($meaning -ne $script:last) {
        Write-Log ("{0}  {1,-10} {2}  {3}" -f $t, $code, $hex, $meaning)
        $script:last = $meaning
    }
}

Write-Log ("Soundbar {0}, sampling every {1} s. Log: {2}" -f $Ip, $Interval, $logFile)
$ms = [int]($Interval * 1000)

if ($Mpv -and $ClipFolder) {
    if (-not (Test-Path $Mpv)) { throw "mpv not found: $Mpv" }
    $clips = Get-ChildItem -Path $ClipFolder -Filter *.mkv | Sort-Object Name
    foreach ($c in $clips) {
        $mpvLog = Join-Path $LogDir ("mpv-{0}-{1}.log" -f $stamp, $c.BaseName)
        $script:clip = $c.Name
        $script:last = $null
        Write-Log ""
        Write-Log "=== $($c.Name)"
        $mpvArgs = @("--ao=wasapi", "--audio-exclusive=yes", "--audio-spdif=ac3,eac3,truehd",
            "--audio-channels=auto", "--fs=no", "--log-file=`"$mpvLog`"", "`"$($c.FullName)`"")
        $p = Start-Process -FilePath $Mpv -ArgumentList $mpvArgs -PassThru
        while (-not $p.HasExited) { Sample; Start-Sleep -Milliseconds $ms }
        $sent = Select-String -Path $mpvLog -Pattern "spdif|AO: \[wasapi\]|ao/wasapi.*(format|Format)" -ErrorAction SilentlyContinue |
            Select-Object -First 4 | ForEach-Object { $_.Line.Trim() }
        foreach ($s in $sent) { Write-Log "    mpv: $s" }
        Start-Sleep -Seconds 2
    }
    Write-Log ""
    Write-Log "Done. Logs are in $LogDir"
} else {
    Write-Log "Play the clips now. Press Ctrl+C to stop."
    while ($true) { Sample; Start-Sleep -Milliseconds $ms }
}
