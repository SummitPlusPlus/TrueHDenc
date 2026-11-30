#!/usr/bin/env bash
# Build an Arc test kit: runner script + mpv for Windows + the test clips.
# Usage: tools/arc-monitor/make-kit.sh CLIP_DIR MPV OUT_ZIP [KIT_NAME]
#   CLIP_DIR  folder with the clips (every .mkv in it; scripts/make-arc-test-2.sh
#             or scripts/make-arc-check-step4.sh)
#   MPV       mpv Windows release, e.g. mpv-0.41.0-x86_64.7z from
#             https://sourceforge.net/projects/mpv-player-windows/files/release/
#             or the mpv folder of an earlier kit
#   KIT_NAME  folder name inside the zip (default: arc-test-2-kit)
# Needs zip, and 7z (7zip package) when MPV is a .7z.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
CLIPS="$(cd "$1" && pwd)"; MPV="$(cd "$(dirname "$2")" && pwd)/$(basename "$2")"; OUT="$(cd "$(dirname "$3")" && pwd)/$(basename "$3")"
NAME="${4:-arc-test-2-kit}"
T="$(mktemp -d)"; K="$T/$NAME"
mkdir -p "$K/clips" "$K/mpv"
cp "$HERE/Start-Arc-Test.bat" "$HERE/Watch-ArcInput.ps1" "$K/"
sed 's/$/\r/' "$HERE/README.md" > "$K/README.txt"
if [ -d "$MPV" ]; then
  cp -r "$MPV"/. "$K/mpv/"
else
  7z x -y -o"$K/mpv" "$MPV" mpv.exe mpv.com d3dcompiler_43.dll mpv/fonts.conf > /dev/null
fi
cp "$CLIPS"/*.mkv "$K/clips/"
if [ -f "$CLIPS/RESULT-SHEET.md" ]; then sed 's/$/\r/' "$CLIPS/RESULT-SHEET.md" > "$K/RESULT-SHEET.txt"; fi
rm -f "$OUT"
(cd "$T" && zip -q -r -6 "$OUT" "$NAME")
rm -rf "$T"
echo "wrote $OUT"
