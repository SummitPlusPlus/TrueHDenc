#!/usr/bin/env bash
# Build ffmpeg/ffprobe natively on Linux from the pinned submodule, for the test harness.
# Usage: scripts/build-ffmpeg-linux.sh [build-dir]   (default: build/ffmpeg-linux)
# Applies patches/*.patch (if any) to a temporary worktree so the submodule stays pristine.
# EXTRA_PATCHES (space-separated paths) are applied after them: for scratch and
# kit builds only (e.g. an upstream pull request under test), never for the app.
# Configure options are shared with the Windows build: scripts/ffmpeg-config.sh.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BUILD="${1:-$ROOT/build/ffmpeg-linux}"
SRC="$BUILD/src"
mkdir -p "$BUILD"
rm -rf "$SRC"
git -C "$ROOT/ffmpeg" worktree prune
git -C "$ROOT/ffmpeg" worktree add --detach "$SRC" HEAD >/dev/null
shopt -s nullglob
for p in "$ROOT"/patches/*.patch; do
  echo "applying $(basename "$p")"
  git -C "$SRC" apply --index "$p"
done
for p in ${EXTRA_PATCHES:-}; do
  echo "applying extra $(basename "$p")"
  git -C "$SRC" apply --index "$p"
done
cd "$SRC"
# shellcheck source=scripts/ffmpeg-config.sh
. "$ROOT/scripts/ffmpeg-config.sh"
./configure \
  --prefix="$BUILD/install" \
  "${FFMPEG_CONFIGURE_OPTS[@]}" \
  ${EXTRA_CONFIGURE:-}
make -j"$(nproc)"
make install >/dev/null
"$BUILD/install/bin/ffmpeg" -hide_banner -version | head -1
