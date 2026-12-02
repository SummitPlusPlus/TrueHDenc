<#
.SYNOPSIS
  Runs the Arc listening test: plays each test clip with mpv and logs what the Sonos
  soundbar says it is receiving.

.DESCRIPTION
  The soundbar is asked over the local network every half second (UPnP
  DeviceProperties.GetZoneInfo, field HTAudioIn, port 1400). That is the format the
  soundbar itself reports, so it shows what arrived over HDMI/eARC even when it stays
  silent. mpv's own log shows what the PC sent.

  Kit mode (default when "mpv\mpv.exe" and "clips\" sit next to this script):
    plays every clip in clips\ in name order (WASAPI exclusive, TrueHD passthrough),
    asks three short questions after each clip, and at the end packs all logs into one
    zip next to the script to send back.
  Watch mode (-WatchOnly, or no mpv/clips): only logs the soundbar while you play
    something yourself, e.g. in Plex. Ctrl+C stops it.

  Code table from SoCo (soco/core.py, AUDIO_INPUT_FORMATS). Codes that table doesn't know
  are printed raw, with the layout and codec bytes split out (an inferred reading).

.EXAMPLE
  .\Watch-ArcInput.ps1
.EXAMPLE
  .\Watch-ArcInput.ps1 -Ip 192.168.1.50
.EXAMPLE
  .\Watch-ArcInput.ps1 -WatchOnly
#>
[CmdletBinding()]
param(
    [string]$Ip,
    [double]$Interval = 0.5,
    [string]$Mpv,
    [string]$ClipFolder,
    [switch]$WatchOnly,
    [string]$LogDir
)

# Windows PowerShell 5.1 leaves $PSScriptRoot empty inside param() defaults, so the
# defaults are filled in here.
$Here = if ($PSScriptRoot) { $PSScriptRoot } else { Split-Path -Parent $MyInvocation.MyCommand.Definition }
if (-not $Mpv) { $Mpv = Join-Path $Here "mpv\mpv.exe" }
if (-not $ClipFolder) { $ClipFolder = Join-Path $Here "clips" }
if (-not $LogDir) { $LogDir = Join-Path $Here "logs" }

$ErrorActionPreference = "Stop"

$Formats = @{
    0 = "No input connected"; 2 = "Stereo"; 7 = "Dolby 2.0"; 18 = "Dolby 5.1"; 21 = "No input"
    22 = "No audio"; 59 = "Dolby Atmos (DD+)"; 61 = "Dolby Atmos (TrueHD)"; 63 = "Dolby Atmos (MAT 2.0)"
    33554434 = "PCM 2.0"; 33554454 = "PCM 2.0 no audio"; 33554488 = "Dolby 2.0"
    33554490 = "Dolby Digital Plus 2.0"; 33554492 = "Dolby TrueHD 2.0"; 33554494 = "Dolby Multichannel PCM 2.0"
    84934658 = "Multichannel PCM 5.1"; 84934713 = "Dolby 5.1"; 84934714 = "Dolby Digital Plus 5.1"
    84934716 = "Dolby TrueHD 5.1"; 84934718 = "Dolby Multichannel PCM 5.1"; 84934721 = "DTS 5.1"
    118489090 = "Multichannel PCM 7.1"; 118489146 = "Dolby Digital Plus 7.1"; 118489148 = "Dolby TrueHD 7.1"
    # Seen on the Arc Ultra in Arc test 3 (2026-12-01), our 6.1 TrueHD; the Sonos app showed "Dolby TrueHD 6.1".
    101711932 = "Dolby TrueHD 6.1"
}
$CodecBytes = @{ 0x02 = "PCM"; 0x16 = "no audio"; 0x38 = "Dolby Digital"; 0x39 = "Dolby Digital"
    0x3A = "Dolby Digital Plus"; 0x3C = "Dolby TrueHD"; 0x3E = "Dolby Multichannel PCM"; 0x41 = "DTS" }

function Describe-Format([long]$code) {
    if ($code -ge 0 -and $code -le [int]::MaxValue -and $Formats.ContainsKey([int]$code)) { return $Formats[[int]$code] }
    $main = ($code -shr 24) -band 0xFF
    $lfe = ($code -shr 20) -band 0xF
    $codec = $code -band 0xFF
    # Seen on the Arc Ultra in Arc test 2 (2026-11-30): multichannel PCM comes back as
    # layout + 0x16 (the Sonos app shows no badge for it), and TrueHD whose header
    # describes no usable 8-channel presentation comes back as a bare 0x3C (muted).
    if ($codec -eq 0x16 -and $main -gt 0) { return "Multichannel PCM $main.$lfe (no badge in the Sonos app)" }
    if ($code -eq 0x3C) { return "Dolby TrueHD, no usable layout (the Arc stays silent)" }
    $name = if ($CodecBytes.ContainsKey([int]$codec)) { $CodecBytes[[int]$codec] } else { "codec byte 0x{0:X2}" -f $codec }
    if ($main -gt 0) { return "UNLISTED: $name, layout $main.$lfe (inferred)" }
    return "UNLISTED code"
}

function Get-LocalIPv4 {
    # IPv4 addresses of every adapter that is up (no loopback, no link-local).
    $list = @()
    foreach ($nic in [System.Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces()) {
        if ($nic.OperationalStatus -ne "Up") { continue }
        if ($nic.NetworkInterfaceType -eq "Loopback") { continue }
        foreach ($ua in $nic.GetIPProperties().UnicastAddresses) {
            $a = $ua.Address
            if ($a.AddressFamily -ne "InterNetwork") { continue }
            if ($a.ToString().StartsWith("169.254.")) { continue }
            $list += $a
        }
    }
    return $list
}

function Find-BySsdp($locals) {
    # UPnP search sent from every adapter; answers can be blocked by Windows Firewall.
    $found = @{}
    $msg = "M-SEARCH * HTTP/1.1`r`nHOST: 239.255.255.250:1900`r`nMAN: `"ssdp:discover`"`r`nMX: 1`r`nST: urn:schemas-upnp-org:device:ZonePlayer:1`r`n`r`n"
    $bytes = [System.Text.Encoding]::ASCII.GetBytes($msg)
    $group = [System.Net.IPEndPoint]::new([System.Net.IPAddress]::Parse("239.255.255.250"), 1900)
    $sockets = @()
    foreach ($local in $locals) {
        try {
            $udp = [System.Net.Sockets.UdpClient]::new([System.Net.IPEndPoint]::new($local, 0))
            $udp.Client.ReceiveTimeout = 200
            for ($i = 0; $i -lt 3; $i++) { [void]$udp.Send($bytes, $bytes.Length, $group) }
            $sockets += $udp
        } catch { }
    }
    $deadline = (Get-Date).AddSeconds(3)
    while ((Get-Date) -lt $deadline -and $sockets.Count -gt 0) {
        foreach ($udp in $sockets) {
            $remote = [System.Net.IPEndPoint]::new([System.Net.IPAddress]::Any, 0)
            try { [void]$udp.Receive([ref]$remote); $found[$remote.Address.ToString()] = $true } catch { }
        }
    }
    foreach ($udp in $sockets) { $udp.Close() }
    return @($found.Keys)
}

function Find-ByPortScan($locals) {
    # Fallback: try TCP port 1400 (Sonos) on every address of each local /24 network.
    $found = @()
    foreach ($local in $locals) {
        $prefix = ($local.ToString() -split "\.")[0..2] -join "."
        Write-Host "  scanning $prefix.1-254 for Sonos (port 1400)..."
        $tries = @()
        for ($h = 1; $h -le 254; $h++) {
            $c = New-Object System.Net.Sockets.TcpClient
            $tries += [pscustomobject]@{ Ip = "$prefix.$h"; Client = $c; Task = $c.ConnectAsync("$prefix.$h", 1400) }
        }
        Start-Sleep -Milliseconds 1500
        foreach ($t in $tries) {
            if ($t.Task.Status -eq "RanToCompletion" -and $t.Client.Connected) { $found += $t.Ip }
            try { $t.Client.Close() } catch { }
        }
    }
    return $found
}

function Describe-Speaker([string]$addr) {
    $wc = New-Object System.Net.WebClient
    $xml = $wc.DownloadString("http://${addr}:1400/xml/device_description.xml")
    if ($xml -notmatch "Sonos") { return $null }
    $model = if ($xml -match "<modelName>([^<]*)</modelName>") { $Matches[1] } else { "?" }
    $room = if ($xml -match "<roomName>([^<]*)</roomName>") { $Matches[1] } else { "?" }
    return [pscustomobject]@{ Ip = $addr; Model = $model; Room = $room }
}

function Find-Soundbars {
    $locals = @(Get-LocalIPv4)
    Write-Host ("  this PC: {0}" -f (($locals | ForEach-Object { $_.ToString() }) -join ", "))
    $addrs = @(Find-BySsdp $locals)
    if ($addrs.Count -eq 0) {
        Write-Host "  no UPnP answer (often Windows Firewall); trying a direct search instead"
        $addrs = @(Find-ByPortScan $locals)
    }
    $result = @()
    foreach ($addr in ($addrs | Sort-Object -Unique)) {
        try { $d = Describe-Speaker $addr; if ($d) { $result += $d } } catch { }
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
$soundbarName = ""
if (-not $Ip) {
    Write-Host "Looking for Sonos speakers on the network..."
    $all = @(Find-Soundbars)
    $all | ForEach-Object { Write-Host ("  {0,-15} {1} ({2})" -f $_.Ip, $_.Model, $_.Room) }
    $bars = @($all | Where-Object { $_.Model -match "Arc|Beam|Ray|Playbar|Playbase" })
    if ($bars.Count -eq 0) {
        throw "No soundbar found. Run again with -Ip <address> (Sonos app: Settings > System > your soundbar > About)."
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
    $soundbarName = "$($pick.Model), $($pick.Room)"
    Write-Host ("Using {0} ({1})" -f $Ip, $soundbarName)
}
[void](Get-HTAudioIn $Ip)  # fail early if it doesn't answer

New-Item -ItemType Directory -Force -Path $LogDir | Out-Null
$stamp = Get-Date -Format "yyyyMMdd-HHmmss"
$logFile = Join-Path $LogDir "arc-input-$stamp.log"
$csvFile = Join-Path $LogDir "arc-input-$stamp.csv"
"time,code,hex,meaning,clip" | Out-File -FilePath $csvFile -Encoding ascii
$ms = [int]($Interval * 1000)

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
function Sample-For([double]$seconds) {
    $end = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $end) { Sample; Start-Sleep -Milliseconds $ms }
}

Write-Log ("Soundbar {0} {1}, sampling every {2} s. Started {3}" -f $Ip, $soundbarName, $Interval, (Get-Date -Format "yyyy-MM-dd HH:mm"))

$kit = (-not $WatchOnly) -and (Test-Path $Mpv) -and (Test-Path $ClipFolder)
if (-not $kit) {
    Write-Log "Watch mode. Play something now; press Ctrl+C to stop. Log: $logFile"
    while ($true) { Sample; Start-Sleep -Milliseconds $ms }
}

# ---- kit mode
if (Get-Process -Name "Plex HTPC", "Plex", "PlexHTPC" -ErrorAction SilentlyContinue) {
    Write-Host ""
    Write-Host "Plex is running. Close it first: mpv needs the audio device in exclusive mode." -ForegroundColor Yellow
    Read-Host "Press Enter when Plex is closed"
}
$clips = @(Get-ChildItem -Path $ClipFolder -Filter *.mkv | Sort-Object Name)
Write-Host ""
Write-Host ("{0} clips, about a minute each. After each clip you get three short questions." -f $clips.Count)
Write-Host "Keep the Sonos app open while a clip plays, so you can tell me the format it shows."
Read-Host "Press Enter to start"

Sample-For 3
foreach ($c in $clips) {
    $mpvLog = Join-Path $LogDir ("mpv-{0}-{1}.log" -f $stamp, $c.BaseName)
    $script:clip = $c.Name
    $script:last = $null
    Write-Log ""
    Write-Log "=== $($c.Name)"
    $mpvArgs = @("--no-config", "--ao=wasapi", "--audio-exclusive=yes", "--audio-spdif=ac3,eac3,truehd",
        "--audio-channels=auto", "--fs", "--keep-open=no", "--log-file=`"$mpvLog`"", "`"$($c.FullName)`"")
    $p = Start-Process -FilePath $Mpv -ArgumentList $mpvArgs -PassThru
    while (-not $p.HasExited) { Sample; Start-Sleep -Milliseconds $ms }
    Sample-For 2
    $sent = Select-String -Path $mpvLog -Pattern "cplayer\] mpv v|AO: \[|spdif|Failed|[Ee]rror" -ErrorAction SilentlyContinue |
        Select-Object -First 8 | ForEach-Object { $_.Line.Trim() }
    foreach ($s in $sent) { Write-Log "    mpv: $s" }

    $script:clip = ""
    Write-Host ""
    $sound = Read-Host "  Sound? p = played, s = silent, d = dropouts"
    $badge = Read-Host "  What did the Sonos app show? (Enter if nothing)"
    $note = Read-Host "  Anything else, e.g. wrong speakers or no rears? (Enter to skip)"
    Write-Log "    you: sound=$sound | app shows: $badge | note: $note"
}

Write-Log ""
Write-Log ("Finished {0}" -f (Get-Date -Format "yyyy-MM-dd HH:mm"))
# Named after the kit folder: arc-test-3-kit gives arc-test-3-results-<time>.zip.
$kitName = Split-Path $Here -Leaf
$resultName = if ($kitName -match '^(.+)-kit$') { "$($Matches[1])-results" } else { "arc-test-results" }
$zip = Join-Path $Here ("{0}-{1}.zip" -f $resultName, $stamp)
Compress-Archive -Path (Join-Path $LogDir "*$stamp*") -DestinationPath $zip -Force
Write-Host ""
Write-Host "Finished. Please send this file back in the project thread:" -ForegroundColor Green
Write-Host "  $zip" -ForegroundColor Green
Start-Process explorer.exe -ArgumentList "/select,`"$zip`""
