#!/usr/bin/env bash
# Build the clips of the early Arc check after encoder step 4
# (docs/ENCODER-PLAN.md, docs/research/step4-seven-one.md §8): the first
# streams of our own encoder that go to the Arc.
# Usage: scripts/make-arc-check-step4.sh ARC_TEST_1_DIR OUT_DIR
#   ARC_TEST_1_DIR  folder with arc_test_A_TrueHD71_2layers.mkv (its video
#                   track is the test picture of every clip, as in test 2)
# Needs: build/ffmpeg-linux (scripts/build-ffmpeg-linux.sh with
#   EXTRA_CONFIGURE="--enable-muxer=spdif"), target/release/thdenc,
#   tools/thdcheck/target/release/thdcheck, python3 with numpy, and MUXER
#   pointing at the ffmpeg that muxed tests 1 and 2 (6.1.1, Lavf60.16) so all
#   kits are muxed the same way.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
T1="$1"; OUT="$2"
FF="$ROOT/build/ffmpeg-linux/install/bin/ffmpeg"
MUXER="${MUXER:-ffmpeg}"
THDENC="${THDENC:-$ROOT/target/release/thdenc}"
THDCHECK="${THDCHECK:-$ROOT/tools/thdcheck/target/release/thdcheck}"
W="$OUT/work"; mkdir -p "$W"

"$FF" -v fatal -y -i "$T1/arc_test_A_TrueHD71_2layers.mkv" -map 0:v:0 -c copy "$W/video.mkv"
"$FF" -v fatal -y -i "$ROOT/tests/reference/sample_7.1_TrueHD.mka" -map 0:a:0 -c copy -f truehd "$W/dolby.thd"

# The audio: the 7.1 beep signal of tests 1 and 2, the DTS-HD MA film clip
# as FFmpeg decodes it (24-bit), the same 9 dB louder and clipped at full
# scale, and its 5.1 channels (side pair as the surrounds).
python3 -I -c "
import subprocess, sys
sys.path.insert(0, '$ROOT/tests')
import gen_samples as g, numpy as np
ff, mask, labels = g.LAYOUTS['7.1']
x = g.signal('ident', labels, 60 * 48000, 48000, 24, np.random.default_rng(0))
g.write_wav('$W/ident71.wav', x, 48000, 24, mask)
raw = subprocess.run(['$FF', '-v', 'error', '-i', '$ROOT/tests/reference/sample_7.1_DTS-HD-MA.mka',
                      '-f', 's32le', '-c:a', 'pcm_s32le', '-'], stdout=subprocess.PIPE, check=True).stdout
film = np.frombuffer(raw, dtype='<i4').reshape(-1, 8) >> 8
g.write_wav('$W/film71.wav', film.astype(np.int32), 48000, 24, mask)
loud = np.clip(np.round(film.astype(np.int64) * 10 ** (9 / 20)), -2 ** 23, 2 ** 23 - 1).astype(np.int32)
g.write_wav('$W/film71_loud.wav', loud, 48000, 24, mask)
g.write_wav('$W/film51.wav', film[:, [0, 1, 2, 3, 6, 7]].astype(np.int32), 48000, 24, g.LAYOUTS['5.1'][1])"
for a in ident71 film71 film71_loud film51; do "$THDENC" "$W/$a.wav" -o "$W/$a.thd"; done

mux() { # name source title track-title
  "$MUXER" -v error -y -i "$W/video.mkv" -i "$2" -map 0:v:0 -map 1:a:0 -c copy \
    -metadata title="$3" -metadata:s:a:0 language=eng -metadata:s:a:0 title="$4" \
    -disposition:a:0 default "$OUT/$1.mkv" 2>&1 | grep -v "non monotonically" || true
}
mux arc_check_1_Dolby71_control "$W/dolby.thd" "Arc check 1: Dolby TrueHD 7.1, untouched" "TrueHD 7.1 (Dolby, untouched)"
mux arc_check_2_thdenc71_beeps "$W/ident71.thd" "Arc check 2: our TrueHD 7.1, beeps" "TrueHD 7.1 (thdenc, beeps)"
mux arc_check_3_thdenc71_film "$W/film71.thd" "Arc check 3: our TrueHD 7.1, film" "TrueHD 7.1 (thdenc, film)"
mux arc_check_4_thdenc71_film_loud "$W/film71_loud.thd" "Arc check 4: our TrueHD 7.1, film 9 dB louder" "TrueHD 7.1 (thdenc, loud film)"
mux arc_check_5_thdenc51_film "$W/film51.thd" "Arc check 5: our TrueHD 5.1, film" "TrueHD 5.1 (thdenc, film)"

echo "Checks:"
for a in ident71 film71 film71_loud film51; do
  # Lossless: FFmpeg decodes the stream to the WAV it was made from.
  src=$("$FF" -v error -i "$W/$a.wav" -f s32le -c:a pcm_s32le - | md5sum | cut -c1-12)
  dec=$("$FF" -v error -i "$W/$a.thd" -f s32le -c:a pcm_s32le - | md5sum | cut -c1-12)
  verdict=$("$THDCHECK" "$W/$a.thd" | grep '^Verdict' || true)
  mat=$("$FF" -v warning -y -i "$W/$a.thd" -c copy -f spdif "$W/x.spdif" 2>&1 | grep -cv "non monotonically" || true)
  printf '  %-12s source %s decoded %s  thdcheck %s  MAT warnings %s\n' "$a" "$src" "$dec" "$verdict" "$mat"
done
rm -f "$W/x.spdif"
# The stream inside each file is the stream that was checked.
for pair in 2_thdenc71_beeps:ident71 3_thdenc71_film:film71 4_thdenc71_film_loud:film71_loud 5_thdenc51_film:film51; do
  "$FF" -v fatal -y -i "$OUT/arc_check_${pair%%:*}.mkv" -map 0:a:0 -c copy -f truehd "$W/back.thd"
  cmp -s "$W/back.thd" "$W/${pair##*:}.thd" && echo "  arc_check_${pair%%:*}.mkv holds ${pair##*:}.thd byte for byte"
done
rm -f "$W/back.thd"
