#!/usr/bin/env bash
# Rebuild the Arc test 2 kit (docs/research/arc-test-2.md).
# Usage: scripts/make-arc-test-2.sh ARC_TEST_1_DIR OUT_DIR
#   ARC_TEST_1_DIR  folder with test 1's clips (arc_test_B_TrueHD71_3layers.mkv,
#                   arc_test_C_FLAC71_control.mkv; A provides the video track)
# Needs: build/ffmpeg-linux (scripts/build-ffmpeg-linux.sh with
#   EXTRA_CONFIGURE="--enable-muxer=spdif --enable-parser=h264 --enable-encoder=flac"),
#   and MUXER pointing at the ffmpeg that muxed test 1 (6.1.1, Lavf60.16) so both kits
#   are muxed the same way. TRUEHDD (truehdd commit 3918612) is optional, for verify.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
T1="$1"; OUT="$2"
FF="$ROOT/build/ffmpeg-linux/install/bin/ffmpeg"
MUXER="${MUXER:-ffmpeg}"
TOOLS="$ROOT/tests/tools"
W="$OUT/work"; mkdir -p "$W"

"$FF" -v fatal -y -i "$ROOT/tests/reference/sample_7.1_TrueHD.mka" -map 0:a:0 -c copy -f truehd "$W/D0.thd"
"$FF" -v fatal -y -i "$T1/arc_test_B_TrueHD71_3layers.mkv" -map 0:a:0 -c copy -f truehd "$W/B.thd"
"$FF" -v fatal -y -i "$T1/arc_test_A_TrueHD71_2layers.mkv" -map 0:v:0 -c copy "$W/video.mkv"

python3 -I "$TOOLS/thd_patch.py" "$W/D0.thd" "$W/D1.thd" --substream-info 0x3c
python3 -I "$TOOLS/thd_patch.py" "$W/D0.thd" "$W/D2.thd" --zero-metadata --keep-drc-gain
python3 -I "$TOOLS/thd_patch.py" "$W/D0.thd" "$W/D5.thd" --keep-substreams 2 --substream-info 0x3c
python3 -I "$TOOLS/thd_patch.py" "$W/B.thd" "$W/B2.thd" --substream-info 0x7c --metadata-from "$W/D0.thd"

python3 -I -c "
import sys; sys.path.insert(0, '$ROOT/tests'); import gen_samples as g, numpy as np
ff, mask, labels = g.LAYOUTS['5.1']
x = g.signal('ident', labels, 60 * 48000, 48000, 24, np.random.default_rng(0))
g.write_wav('$W/ident51.wav', x, 48000, 24, mask)"
"$FF" -v error -y -i "$W/ident51.wav" -c:a truehd -strict experimental -f truehd "$W/E.thd"
"$FF" -v error -y -i "$W/ident51.wav" -c:a flac -compression_level 8 "$W/G.flac"

mux() { # name source title track-title
  "$MUXER" -v error -y -i "$W/video.mkv" -i "$2" -map 0:v:0 -map 1:a:0 -c copy \
    -metadata title="$3" -metadata:s:a:0 language=eng -metadata:s:a:0 title="$4" \
    -disposition:a:0 default "$OUT/$1.mkv" 2>&1 | grep -v "non monotonically" || true
}
cp "$T1/arc_test_C_FLAC71_control.mkv" "$OUT/arc_test2_1_C_FLAC71_repeat.mkv"
mux arc_test2_2_D0_Dolby71_untouched "$W/D0.thd" "Arc test 2 D0: Dolby TrueHD 7.1, untouched" "TrueHD 7.1 (Dolby, untouched)"
mux arc_test2_3_D1_Dolby71_layout0x3C "$W/D1.thd" "Arc test 2 D1: Dolby TrueHD 7.1, substream_info 0x3C" "TrueHD 7.1 (Dolby, layout 0x3C)"
mux arc_test2_4_D2_Dolby71_metadata_zeroed "$W/D2.thd" "Arc test 2 D2: Dolby TrueHD 7.1, metadata zeroed" "TrueHD 7.1 (Dolby, metadata zeroed)"
mux arc_test2_5_D5_Dolby51_cut "$W/D5.thd" "Arc test 2 D5: Dolby TrueHD cut to 5.1" "TrueHD 5.1 (Dolby, cut)"
mux arc_test2_6_E_FFmpeg_TrueHD51 "$W/E.thd" "Arc test 2 E: FFmpeg TrueHD 5.1" "TrueHD 5.1 (FFmpeg)"
mux arc_test2_7_G_FLAC51 "$W/G.flac" "Arc test 2 G: FLAC 5.1" "FLAC 5.1"
mux arc_test2_8_B2_subwoofa71_layout0x7C "$W/B2.thd" "Arc test 2 B2: subwoofa TrueHD 7.1, substream_info 0x7C" "TrueHD 7.1 (subwoofa, layout 0x7C)"

echo "PCM MD5 (first 12 hex):"
for f in "$OUT"/*.mkv; do
  printf '  %-45s %s\n' "$(basename "$f")" "$("$FF" -v error -i "$f" -map 0:a:0 -f s32le - | md5sum | cut -c1-12)"
done
for t in D0 D1 D2 D5 E B2; do
  python3 -I "$TOOLS/thd_inspect.py" "$W/$t.thd" > /dev/null && echo "$t: thd_inspect clean"
  "$FF" -v warning -y -i "$W/$t.thd" -c copy -f spdif "$W/x.spdif" 2>&1 | grep -v "non monotonically" || true
  if [ -n "${TRUEHDD:-}" ]; then "$TRUEHDD" verify --max-per-rule 3 "$W/$t.thd" > "$W/$t.verify.txt" 2>&1 || true; fi
done
rm -f "$W/x.spdif"
