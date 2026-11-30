#!/usr/bin/env bash
# Fetch and build the third-party TrueHD encoders/decoders the harness benchmarks,
# at the exact commits phase 1 measured. They are research comparisons only:
# nothing from them is shipped or linked into this project.
#   harletty/harlettizer      GPL-3.0-or-later  (xtask mlp: PCM -> TrueHD)
#   callumcomplains/subwoofa  GPL-3.0           (subwoofa encode --stream truehd)
#   truehdd (crates.io)       Apache-2.0        independent TrueHD decoder
# Usage: scripts/build-candidates.sh [dir]   (default: build/candidates)
# Prints the env vars to export for tests/harness.py.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DIR="${1:-$ROOT/build/candidates}"
mkdir -p "$DIR"
fetch() { # repo commit dir
  if [ ! -d "$DIR/$3/.git" ]; then git init -q "$DIR/$3"; git -C "$DIR/$3" remote add origin "https://github.com/$1"; fi
  git -C "$DIR/$3" fetch -q --depth 1 origin "$2"
  git -C "$DIR/$3" checkout -q --detach FETCH_HEAD
}
fetch harletty/harlettizer d3eceec774780e9b1fb844e33ed01a53f7cf7e39 harlettizer
fetch callumcomplains/subwoofa f87f512b73fec9cb81198f9ec4ac057280474fd1 subwoofa
(cd "$DIR/harlettizer" && cargo build --release -q -p xtask)
(cd "$DIR/subwoofa" && cargo build --release -q -p sw-cli)
cargo install -q --locked --root "$DIR/tools" truehdd --version 0.6.3
cat <<EOF
export HARLETTIZER_XTASK=$DIR/harlettizer/target/release/xtask
export SUBWOOFA=$DIR/subwoofa/target/release/subwoofa
export TRUEHDD=$DIR/tools/bin/truehdd
EOF
