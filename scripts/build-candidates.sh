#!/usr/bin/env bash
# Fetch and build the third-party TrueHD encoders/decoders the harness benchmarks,
# at the exact commits phase 1 measured. They are research comparisons only:
# nothing from them is shipped or linked into this project.
#   harletty/harlettizer      GPL-3.0-or-later  (xtask mlp: PCM -> TrueHD)
#   callumcomplains/subwoofa  GPL-3.0           (subwoofa encode --stream truehd)
#   truehdd/truehdd           Apache-2.0        independent TrueHD decoder
# Usage: scripts/build-candidates.sh [dir]   (default: build/candidates)
#        scripts/build-candidates.sh --env [dir]   only print the variables
# Prints the env vars to export for tests/harness.py.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ENV_ONLY=0; if [ "${1:-}" = "--env" ]; then ENV_ONLY=1; shift; fi
DIR="${1:-$ROOT/build/candidates}"
mkdir -p "$DIR"
if [ $ENV_ONLY = 0 ]; then
fetch() { # repo commit dir
  if [ ! -d "$DIR/$3/.git" ]; then git init -q "$DIR/$3"; git -C "$DIR/$3" remote add origin "https://github.com/$1"; fi
  git -C "$DIR/$3" fetch -q --depth 1 origin "$2"
  git -C "$DIR/$3" checkout -q --detach FETCH_HEAD
}
fetch harletty/harlettizer d3eceec774780e9b1fb844e33ed01a53f7cf7e39 harlettizer
fetch callumcomplains/subwoofa f87f512b73fec9cb81198f9ec4ac057280474fd1 subwoofa
(cd "$DIR/harlettizer" && cargo build --release -q -p xtask)
# hz-mlp's reference decoder lives in its test tree (crates/hz-mlp/tests/decoder).
# A small test target of our own, written into that checkout and never part of
# this repo's code, turns it into a command-line decoder for the harness:
#   HZMLP_IN=x.thd HZMLP_PRESENTATION=<substream index> HZMLP_OUT=x.pcm hzmlp-decode
# It writes s24le in the stream's channel order and prints the channel count.
# The decoder follows FFmpeg's mlpdec.c (its own header says so), so it is a
# fourth implementation, not fourth independent knowledge.
cat > "$DIR/harlettizer/crates/hz-mlp/tests/hzmlp_decode.rs" <<'RS'
mod decoder;
#[test]
#[ignore]
fn hzmlp_decode() {
    let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k} not set"));
    let data = std::fs::read(var("HZMLP_IN")).unwrap();
    let d = decoder::decode(&data, var("HZMLP_PRESENTATION").parse().unwrap()).unwrap();
    let mut out = Vec::with_capacity(d.samples.len() * 3);
    for s in &d.samples {
        out.extend_from_slice(&s.to_le_bytes()[..3]);
    }
    std::fs::write(var("HZMLP_OUT"), out).unwrap();
    println!("channels {}", d.channels);
}
RS
HZ=$(cd "$DIR/harlettizer" && cargo test --release -q -p hz-mlp --test hzmlp_decode --no-run --message-format=json \
  | python3 -c "import json,sys; print([j['executable'] for j in map(json.loads, sys.stdin) if j.get('executable')][-1])")
mkdir -p "$DIR/tools/bin" && cp "$HZ" "$DIR/tools/bin/hzmlp-decode"
(cd "$DIR/subwoofa" && cargo build --release -q -p sw-cli)
# truehdd: release tag 0.6.4 (CLI 0.6.4, `truehd` library 0.7.4), the newest
# release on 2026-11-30; crates.io stops at 0.6.3, so it is built from the tag.
cargo install -q --locked --root "$DIR/tools" --git https://github.com/truehdd/truehdd --tag 0.6.4 truehdd
fi
# Everything the harness runs ends up in tools/bin, which is all CI caches.
[ $ENV_ONLY = 1 ] || cp "$DIR/harlettizer/target/release/xtask" "$DIR/subwoofa/target/release/subwoofa" "$DIR/tools/bin/"
cat <<EOF
export HARLETTIZER_XTASK=$DIR/tools/bin/xtask
export SUBWOOFA=$DIR/tools/bin/subwoofa
export TRUEHDD=$DIR/tools/bin/truehdd
export HZMLP_DECODE=$DIR/tools/bin/hzmlp-decode
EOF
