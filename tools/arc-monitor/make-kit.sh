#!/usr/bin/env bash
# Build arc-test-2-kit.zip: runner script + mpv for Windows + the test clips.
# Usage: tools/arc-monitor/make-kit.sh CLIP_DIR MPV_7Z OUT_ZIP
#   CLIP_DIR  folder with the arc_test2_*.mkv clips (scripts/make-arc-test-2.sh)
#   MPV_7Z    mpv Windows release, e.g. mpv-0.41.0-x86_64.7z from
#             https://sourceforge.net/projects/mpv-player-windows/files/release/
# Needs 7z (7zip package) and zip.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
CLIPS="$(cd "$1" && pwd)"; MPV7Z="$(cd "$(dirname "$2")" && pwd)/$(basename "$2")"; OUT="$(cd "$(dirname "$3")" && pwd)/$(basename "$3")"
T="$(mktemp -d)"; K="$T/arc-test-2-kit"
mkdir -p "$K/clips" "$K/mpv"
cp "$HERE/Start-Arc-Test.bat" "$HERE/Watch-ArcInput.ps1" "$K/"
sed 's/$/\r/' "$HERE/README.md" > "$K/README.txt"
7z x -y -o"$K/mpv" "$MPV7Z" mpv.exe mpv.com d3dcompiler_43.dll mpv/fonts.conf > /dev/null
cp "$CLIPS"/arc_test2_*.mkv "$K/clips/"
rm -f "$OUT"
(cd "$T" && zip -q -r -6 "$OUT" arc-test-2-kit)
rm -rf "$T"
echo "wrote $OUT"
