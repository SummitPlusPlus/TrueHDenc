#!/usr/bin/env bash
# Cross-build the ffmpeg.exe and ffprobe.exe the app ships, for Windows x64,
# from the pinned submodule with patches/*.patch applied (docs/APP-PLAN.md, step A2).
#
# Usage: scripts/build-ffmpeg-windows.sh [build-dir]   (default: build/ffmpeg-windows)
# Needs (Ubuntu): gcc-mingw-w64-x86-64-posix nasm libz-mingw-w64-dev
#
# The result is static: the two programs need no DLL beyond those every
# Windows has (checked below), so the app's portable folder is self-contained.
# LGPL only, same configure options as the Linux build (scripts/ffmpeg-config.sh),
# so both decode with exactly the same code. The folder
# <build-dir>/package gets ffmpeg.exe, ffprobe.exe, the licence texts and a
# README that says where the source is (LGPL section 6).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BUILD="${1:-$ROOT/build/ffmpeg-windows}"
SRC="$BUILD/src"
PKG="$BUILD/package"
CROSS=x86_64-w64-mingw32-
mkdir -p "$BUILD"
rm -rf "$SRC" "$PKG"
git -C "$ROOT/ffmpeg" worktree prune
git -C "$ROOT/ffmpeg" worktree add --detach "$SRC" HEAD >/dev/null
shopt -s nullglob
patches=()
for p in "$ROOT"/patches/*.patch; do
  echo "applying $(basename "$p")"
  git -C "$SRC" apply --index "$p"
  patches+=("$(basename "$p")")
done
cd "$SRC"
# shellcheck source=scripts/ffmpeg-config.sh
. "$ROOT/scripts/ffmpeg-config.sh"
# -static: libgcc, winpthreads and zlib linked in. The fftools manifest
# (long paths, UTF-8 code page) is linked in by FFmpeg's own build via windres.
./configure \
  --prefix="$BUILD/install" \
  --enable-cross-compile --target-os=mingw32 --arch=x86_64 --cross-prefix="$CROSS" \
  --pkg-config-flags=--static \
  --extra-ldflags=-static \
  --extra-version=dts2truehd \
  "${FFMPEG_CONFIGURE_OPTS[@]}" \
  ${EXTRA_CONFIGURE:-}
grep -q '^#define FFMPEG_LICENSE "LGPL version 2.1 or later"$' config.h ||
  { echo "not an LGPL 2.1+ build: $(grep FFMPEG_LICENSE config.h)" >&2; exit 1; }
make -j"$(nproc)"
make install > /dev/null

mkdir -p "$PKG"
cp "$BUILD/install/bin/ffmpeg.exe" "$BUILD/install/bin/ffprobe.exe" "$PKG/"
"${CROSS}strip" "$PKG/ffmpeg.exe" "$PKG/ffprobe.exe"

# Only DLLs that ship with every Windows may be imported.
allowed='^(KERNEL32|USER32|ADVAPI32|SHELL32|OLE32|BCRYPT|msvcrt|WS2_32|SECUR32|PSAPI|SHLWAPI)\.dll$'
for exe in "$PKG"/*.exe; do
  bad=$("${CROSS}objdump" -p "$exe" | sed -n 's/^\s*DLL Name: //p' | grep -viE "$allowed" || true)
  if [ -n "$bad" ]; then
    echo "$(basename "$exe") imports DLLs that are not part of Windows: $bad" >&2
    exit 1
  fi
done

cp "$SRC/COPYING.LGPLv2.1" "$PKG/COPYING.LGPLv2.1.txt"
zlib_version=$(sed -n 's/^#define ZLIB_VERSION "\(.*\)"/\1/p' /usr/x86_64-w64-mingw32/include/zlib.h)
commit=$(git -C "$ROOT/ffmpeg" rev-parse HEAD)
describe=$(git -C "$ROOT/ffmpeg" describe --tags --always HEAD 2> /dev/null || echo "$commit")
repo_commit=$(git -C "$ROOT" rev-parse HEAD 2> /dev/null || echo unknown)
configure_line=$(sed -n 's/^#define FFMPEG_CONFIGURATION "\(.*\)"/\1/p' config.h)
{
  echo "FFmpeg for DTS2TrueHD"
  echo "====================="
  echo
  echo "ffmpeg.exe and ffprobe.exe, built for Windows x64 from FFmpeg $describe"
  echo "(commit $commit) with these patches applied:"
  for p in "${patches[@]}"; do echo "  patches/$p"; done
  echo
  echo "Built from https://github.com/SummitPlusPlus/DTS-To-TrueHD at commit"
  echo "$repo_commit by scripts/build-ffmpeg-windows.sh, which applies the patches"
  echo "and runs FFmpeg's configure with:"
  echo
  echo "  $configure_line"
  echo
  echo "Licence: FFmpeg is free software under the GNU Lesser General Public"
  echo "License, version 2.1 or later (COPYING.LGPLv2.1.txt). This build has no"
  echo "GPL or non-free parts. The FFmpeg source is at https://ffmpeg.org and"
  echo "https://github.com/FFmpeg/FFmpeg (commit above); our patches and build"
  echo "script are in the repository named above. They are also available on"
  echo "request from the people who gave you this program."
  echo
  echo "Statically linked: zlib $zlib_version (zlib licence, https://zlib.net),"
  echo "the mingw-w64 runtime and winpthreads (MIT / ZPL licences), and the GCC"
  echo "runtime (GPL with the GCC Runtime Library Exception)."
} | sed 's/$/\r/' > "$PKG/README-FFmpeg.txt"

"$PKG/ffmpeg.exe" -hide_banner -version 2> /dev/null | head -1 || true
ls -l "$PKG"
