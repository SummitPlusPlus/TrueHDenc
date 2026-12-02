#!/usr/bin/env bash
# Fetch mkvmerge.exe for the app's tools folder: the official MKVToolNix release
# for Windows x64, pinned to one version and checked against its SHA-256.
#
# Usage: scripts/fetch-mkvmerge-windows.sh OUT-DIR
#        scripts/fetch-mkvmerge-windows.sh --source OUT-DIR
# Needs: curl, 7z (p7zip-full).
#
# --source fetches the source code of the same version instead
# (mkvtoolnix-VERSION.tar.xz, pinned the same way). The app's release carries
# it next to the zip (app step C1), so the GPL's source offer doesn't depend on
# mkvtoolnix.download keeping old versions.
#
# The app writes its output files with mkvmerge (the engine, docs/APP-PLAN.md
# step A3): FFmpeg's Matroska muxer loses BCP 47 language tags and chapter
# names in several languages. mkvmerge is GPL-2.0 and ships as a separate
# program next to the app, with its licence and a note on where its source is.
# We take the author's own Windows build rather than building it ourselves: it
# is self-contained (checked on the Windows runner) and a mingw build of
# MKVToolNix would add Boost, libebml, libmatroska and more for no gain.
#
# To move to a new version: set VERSION, empty SHA256, run it; it prints the
# hash of what it downloaded (and the releases it can see) and stops. Check that
# hash against a second download, then pin it.
set -euo pipefail
VERSION=102.0
SHA256=cd63c42caee3d9e5b631e029657b3bd322beba77e150cecbfc9ae4923638b049
SOURCE_SHA256=9f0a810f17c7df8adb9064a3a41d5784399be412d19704cf080745ad7d45da30

if [ "${1:-}" = --source ]; then
  OUT="${2:?usage: $0 --source OUT-DIR}"
  SRC="mkvtoolnix-$VERSION.tar.xz"
  mkdir -p "$OUT"
  curl -fsSL --retry 4 --retry-delay 5 -o "$OUT/$SRC" "https://mkvtoolnix.download/sources/$SRC"
  got=$(sha256sum "$OUT/$SRC" | cut -d' ' -f1)
  if [ "$got" != "$SOURCE_SHA256" ]; then
    rm -f "$OUT/$SRC"
    echo "SHA-256 of $SRC: $got" >&2
    [ -z "$SOURCE_SHA256" ] && echo "No SOURCE_SHA256 pinned in $0: pin the hash above (after checking it) and run again." >&2 \
      || echo "expected $SOURCE_SHA256" >&2
    exit 1
  fi
  ls -l "$OUT/$SRC"
  exit 0
fi

OUT="${1:?usage: $0 OUT-DIR}"
BASE=https://mkvtoolnix.download/windows/releases
ARCHIVE="mkvtoolnix-64-bit-$VERSION.7z"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

curl -fsSL --retry 4 --retry-delay 5 -o "$tmp/$ARCHIVE" "$BASE/$VERSION/$ARCHIVE"
got=$(sha256sum "$tmp/$ARCHIVE" | cut -d' ' -f1)
if [ -z "$SHA256" ]; then
  echo "SHA-256 of $ARCHIVE: $got"
  echo "Releases listed at $BASE/:"
  curl -fsSL "$BASE/" | grep -oE 'href="[0-9]+\.[0-9]+(\.[0-9]+)?/"' | tr -d '"/' | sed 's/href=/  /' | sort -V | tail -5 || true
  7z l "$tmp/$ARCHIVE" | grep -iE 'mkvmerge|COPYING|README|NEWS' || true
  echo "No SHA256 pinned in $0: pin the hash above (after checking it) and run again." >&2
  exit 1
fi
if [ "$got" != "$SHA256" ]; then
  echo "$ARCHIVE: SHA-256 is $got, expected $SHA256" >&2
  exit 1
fi

mkdir -p "$tmp/x" "$OUT"
7z x -y -o"$tmp/x" "$tmp/$ARCHIVE" > /dev/null
dir=$(dirname "$(find "$tmp/x" -iname mkvmerge.exe | head -1)")
cp "$dir/mkvmerge.exe" "$OUT/"
licence=$(find "$tmp/x" -iname COPYING.txt | head -1)
[ -n "$licence" ] || { echo "no COPYING.txt in $ARCHIVE" >&2; exit 1; }
cp "$licence" "$OUT/COPYING-mkvmerge.txt"
{
  echo "mkvmerge for DTS2TrueHD"
  echo "======================="
  echo
  echo "mkvmerge.exe is part of MKVToolNix $VERSION by Moritz Bunkus,"
  echo "https://mkvtoolnix.download. It is the unmodified program from the"
  echo "official Windows x64 release ($ARCHIVE, SHA-256"
  echo "$SHA256)."
  echo
  echo "Licence: GNU General Public License, version 2 (COPYING-mkvmerge.txt)."
  echo "DTS2TrueHD runs it as a separate program; it is not linked into the app."
  echo "Source code for this version: $(echo "https://mkvtoolnix.download/sources/mkvtoolnix-$VERSION.tar.xz")"
  echo "and https://codeberg.org/mbunkus/mkvtoolnix (tag release-$VERSION)."
} | sed 's/$/\r/' > "$OUT/README-mkvmerge.txt"
ls -l "$OUT"
