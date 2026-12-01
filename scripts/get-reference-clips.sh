#!/usr/bin/env bash
# Copy the disc clips into tests/reference/ and check them against the SHA-256
# list in tests/reference/README.md.
#
#   scripts/get-reference-clips.sh [SOURCE_DIR]
#
# The clips are excerpts of Chris's own discs and are not in the (public)
# repository. Their copy lives in the project's shared files, which every
# cloud session of the project mounts at /mnt/project-files/reference-clips/
# (the default SOURCE_DIR, or $REFERENCE_CLIPS). CI has no copy: tests that
# need a clip skip there (DTS2TRUEHD_NO_CLIPS=1, docs/CI.md).
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
SRC=${1:-${REFERENCE_CLIPS:-/mnt/project-files/reference-clips}}
DEST=$ROOT/tests/reference

if [ ! -d "$SRC" ]; then
    echo "no clips at $SRC: pass the folder that holds them" >&2
    exit 1
fi
# The clip names and hashes, from the README's list (the .inspect.txt reports
# in that list are in the repository).
list=$(sed -n '/^```$/,/^```$/p' "$DEST/README.md" | grep -E '  sample_.*\.(mka|ac3)$')
n=0
while read -r sum name; do
    [ -f "$DEST/$name" ] || cp "$SRC/$name" "$DEST/$name"
    n=$((n + 1))
done <<< "$list"
(cd "$DEST" && sha256sum --check --quiet <<< "$list")
echo "$n disc clips in tests/reference/, all match the README"
