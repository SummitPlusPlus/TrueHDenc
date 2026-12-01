#!/usr/bin/env bash
# The long-stream part of the gate of encoder step 6 (docs/ENCODER-PLAN.md):
# assemble a 7.1 stream of MINUTES minutes (default 120) from the real 7.1
# clips, encode it with thdenc and check it as a whole:
#
#   * thdcheck: PASS, no warning (exit status 0);
#   * truehdd verify: conformant, not a single diagnostic;
#   * FFmpeg's spdif muxer packs it into MAT without a warning;
#   * FFmpeg decodes the eight channels to the PCM that went in (MD5).
#
#   scripts/long-stream.sh SAMPLES_DIR OUT_DIR [MINUTES]
#
# SAMPLES_DIR holds the "real" set of tests/gen_samples.py; its three 60 s
# 7.1 clips (Dolby's TrueHD reference, DTS-HD MA, the DTS:X bed) are played
# one after the other, over and over, so the stream holds every cut between
# them many times. Nothing is written to disk but the stream (about 2.5 GB
# for two hours) and the reports. Tools as for tests/harness.py: FFMPEG,
# TRUEHDD, THDENC, THDCHECK.
set -euo pipefail

SAMPLES=${1:?samples directory}
OUT=${2:?output directory}
MINUTES=${3:-120}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
FFMPEG=${FFMPEG:-$ROOT/build/ffmpeg-linux/install/bin/ffmpeg}
TRUEHDD=${TRUEHDD:-truehdd}
THDENC=${THDENC:-$ROOT/target/release/thdenc}
THDCHECK=${THDCHECK:-$ROOT/tools/thdcheck/target/release/thdcheck}
mkdir -p "$OUT"
THD=$OUT/long_7.1_${MINUTES}min.thd

# Packed 24-bit little-endian PCM of the clips, cycled to the length asked.
pcm() {
    python3 -I - "$SAMPLES" "$MINUTES" <<'PY'
import os, sys, wave
samples, minutes = sys.argv[1], int(sys.argv[2])
clips = []
for name in ("real_7.1_24b_48000_dolby-truehd.wav", "real_7.1_24b_48000_dts-hd-ma.wav",
             "real_7.1_24b_48000_dtsx-bed.wav"):
    with wave.open(os.path.join(samples, name)) as w:
        assert (w.getnchannels(), w.getsampwidth(), w.getframerate()) == (8, 3, 48000), name
        clips.append(w.readframes(w.getnframes()))
left = minutes * 60 * 48000 * 24
out = sys.stdout.buffer
i = 0
while left > 0:
    part = clips[i % len(clips)][:left]
    out.write(part)
    left -= len(part)
    i += 1
PY
}

start=$(date +%s)
pcm | "$THDENC" --raw --channels 8 --rate 48000 --bits 24 - -o "$THD"
echo "encoded $MINUTES min in $(( $(date +%s) - start )) s: $(stat -c %s "$THD") bytes"

rc=0
"$THDCHECK" --json --examples 2 "$THD" > "$OUT/thdcheck.json" || rc=$?
"$THDCHECK" --examples 2 "$THD" > "$OUT/thdcheck.txt" || true
echo "thdcheck exit $rc (0 = PASS with no warning)"
sed -n '/^Timing/,/^Verdict/p' "$OUT/thdcheck.txt"
[ $rc -eq 0 ] || { tail -n 40 "$OUT/thdcheck.txt"; exit 1; }

"$TRUEHDD" verify --fail-on info --loglevel off "$THD" > "$OUT/truehdd-verify.txt" 2>&1 || {
    echo "truehdd verify is not silent:"; head -n 40 "$OUT/truehdd-verify.txt"; exit 1; }
sed -n '/^Stream Measurements/,$p' "$OUT/truehdd-verify.txt"
echo "truehdd verify: conformant, no diagnostic"

"$FFMPEG" -hide_banner -v warning -f truehd -i "$THD" -c copy -f spdif -y /dev/null 2> "$OUT/spdif.txt"
[ ! -s "$OUT/spdif.txt" ] || { echo "spdif muxer warns:"; head "$OUT/spdif.txt"; exit 1; }
echo "spdif: no warning"

want=$(pcm | md5sum | cut -d' ' -f1)
got=$("$FFMPEG" -hide_banner -v error -f truehd -i "$THD" -f s24le - | md5sum | cut -d' ' -f1)
echo "PCM in $want, FFmpeg decodes $got"
[ "$want" = "$got" ] || { echo "FFmpeg does not decode the stream to its source"; exit 1; }
echo "long stream: all checks passed"
