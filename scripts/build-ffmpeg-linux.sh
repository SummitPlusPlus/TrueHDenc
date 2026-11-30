#!/usr/bin/env bash
# Build ffmpeg/ffprobe natively on Linux from the pinned submodule, for the test harness.
# Usage: scripts/build-ffmpeg-linux.sh [build-dir]   (default: build/ffmpeg-linux)
# Applies patches/*.patch (if any) to a temporary worktree so the submodule stays pristine.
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
cd "$SRC"
./configure \
  --prefix="$BUILD/install" \
  --disable-doc --disable-ffplay --disable-autodetect --disable-network \
  --disable-everything \
  --enable-protocol=file,pipe \
  --enable-demuxer=matroska,truehd,mlp,wav,w64,flac,dts,dtshd,ac3,eac3 \
  --enable-muxer=matroska,truehd,mlp,wav,w64,flac,framemd5,md5,null,pcm_s32le,pcm_s24le,pcm_s16le \
  --enable-decoder=truehd,mlp,flac,dca,ac3,eac3,pcm_s16le,pcm_s24le,pcm_s32le \
  --enable-encoder=truehd,mlp,flac,pcm_s16le,pcm_s24le,pcm_s32le \
  --enable-parser=mlp,flac,dca,ac3 \
  --enable-filter=aresample,aformat,anull,channelmap,pan,amerge,asplit,ashowinfo \
  --enable-swresample \
  ${EXTRA_CONFIGURE:-}
make -j"$(nproc)"
make install >/dev/null
"$BUILD/install/bin/ffmpeg" -hide_banner -version | head -1
