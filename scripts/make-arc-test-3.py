#!/usr/bin/env python3
"""Build the clips of Arc test 3 (encoder step 8, docs/ENCODER-PLAN.md).

    scripts/make-arc-test-3.py OUT_DIR

Writes arc3_*.mkv into OUT_DIR, the streams and WAVs they were made from into
OUT_DIR/work, and checks every clip:

  * FFmpeg n9.1 decodes our stream to exactly the PCM it was encoded from;
  * thdcheck: PASS with no warning (exit status 0);
  * FFmpeg's MAT packer (spdif muxer) packs it without a warning;
  * the TrueHD track inside the MKV is the checked stream, byte for byte.

The clips (each with a picture that says what plays, unlike tests 1 and 2):

  1  Dolby's own TrueHD 7.1 reference, untouched: the control.
  2  Our 7.1 speaker test: pink noise on one channel at a time, the picture
     names the channel and lights it on a room plan.
  3  The same for 5.1 (two substreams, substream_info 0x3C).
  4  The same for 6.1 (three substreams with a back centre; DTS-ES sources).
  5  Our 7.1 of the DTS-HD MA film excerpt. Its schedule keeps units up to
     72 ms in the decoder's buffer (Dolby's title: 18 ms).
  6  The same audio scheduled for 18 ms (thdenc --max-delay 18): only the
     arrival times and the peak rate differ from clip 5.
  7  Clip 5 turned up 9 dB and clipped: bypassed LSBs and output shifts in
     most restart intervals, units held back up to 74 ms.
  8  Ten minutes of 7.1 from every 7.1 source we have, one after the other,
     with a clock in the picture, to listen for dropouts.

Needs: build/ffmpeg-linux (scripts/build-ffmpeg-linux.sh with
EXTRA_CONFIGURE="--enable-muxer=spdif"), target/release/thdenc,
tools/thdcheck/target/release/thdcheck, numpy, and a second ffmpeg with
libx264 and drawtext for the pictures and the muxing (MUXER, default
"ffmpeg": the 6.1.1 that muxed tests 1 and 2 and the step 4 check).
"""
from __future__ import annotations

import hashlib
import os
import re
import subprocess
import sys

import numpy as np

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "tests"))
import gen_samples as g  # noqa: E402

FF = os.environ.get("FFMPEG", os.path.join(ROOT, "build/ffmpeg-linux/install/bin/ffmpeg"))
MUXER = os.environ.get("MUXER", "ffmpeg")
THDENC = os.environ.get("THDENC", os.path.join(ROOT, "target/release/thdenc"))
THDCHECK = os.environ.get("THDCHECK", os.path.join(ROOT, "tools/thdcheck/target/release/thdcheck"))
FONT = os.environ.get("FONT", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf")
FONT_BOLD = os.environ.get("FONT_BOLD", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf")
RATE = 48000
REF = os.path.join(ROOT, "tests", "reference")

# What the picture calls each channel: the name, and the short label on the
# room plan (Dolby's names: Ls/Rs surround, Lrs/Rrs rear surround, Cs rear
# centre).
NAMES = {"FL": ("FRONT LEFT", "L"), "FR": ("FRONT RIGHT", "R"), "FC": ("CENTER", "C"),
         "LFE": ("SUBWOOFER (LFE)", "LFE"), "SL": ("LEFT SURROUND", "Ls"), "SR": ("RIGHT SURROUND", "Rs"),
         "BL": ("LEFT REAR SURROUND", "Lrs"), "BR": ("RIGHT REAR SURROUND", "Rrs"),
         "BC": ("REAR CENTER", "Cs")}
# Room plan, centre of each box on a 1280 x 720 picture (screen at the top).
PLAN = {"FL": (430, 330), "FC": (640, 330), "FR": (850, 330), "LFE": (1030, 330),
        "SL": (330, 470), "SR": (950, 470), "BL": (480, 610), "BC": (640, 610), "BR": (800, 610)}
SLOT, BURST, CYCLES = 2.5, 2.0, 2


def run(cmd: list[str], **kw) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, check=True, **kw)


def decode(clip: str) -> np.ndarray:
    """A 7.1 reference clip as FFmpeg n9.1 decodes it, 24-bit, FFmpeg's order."""
    raw = run([FF, "-v", "error", "-i", os.path.join(REF, clip), "-map", "0:a:0", "-f", "s32le",
               "-c:a", "pcm_s32le", "-ar", str(RATE), "-"], stdout=subprocess.PIPE).stdout
    return (np.frombuffer(raw, dtype="<i4").reshape(-1, 8) >> 8).astype(np.int32)


def pink(n: int, rng: np.random.Generator, low: float = 20.0, high: float = 20000.0) -> np.ndarray:
    """Pink noise between low and high Hz, unit RMS."""
    spec = np.fft.rfft(rng.standard_normal(n))
    f = np.fft.rfftfreq(n, 1 / RATE)
    gain = np.where((f >= low) & (f <= high), 1 / np.sqrt(np.maximum(f, 1.0)), 0.0)
    x = np.fft.irfft(spec * gain, n)
    return x / np.sqrt(np.mean(x ** 2))


def speaker_test(layout: str) -> tuple[np.ndarray, list[tuple[float, float, str]]]:
    """Pink noise on one channel at a time (2 s in a 2.5 s slot), twice
    round: -20 dBFS RMS on the mains, -25 dBFS below 120 Hz on the LFE."""
    labels = g.LAYOUTS[layout][2]
    n = int(SLOT * RATE) * len(labels) * CYCLES
    x = np.zeros((n, len(labels)))
    rng = np.random.default_rng(g.seed_for(f"arc3-{layout}"))
    burst = int(BURST * RATE)
    ramp = int(0.01 * RATE)
    env = np.ones(burst)
    env[:ramp] = np.linspace(0, 1, ramp)
    env[-ramp:] = np.linspace(1, 0, ramp)
    cues = []
    for cycle in range(CYCLES):
        for c, lab in enumerate(labels):
            start = int(SLOT * RATE) * (cycle * len(labels) + c)
            if lab == "LFE":
                noise = pink(burst, rng, 20, 120) * 10 ** (-25 / 20)
            else:
                noise = pink(burst, rng, 40, 20000) * 10 ** (-20 / 20)
            x[start:start + burst, c] = np.clip(noise, -0.5, 0.5) * env
            cues.append((start / RATE, start / RATE + SLOT, lab))
    full = 2 ** 23 - 1
    return np.round(x * full).astype(np.int32), cues


def esc(text: str) -> str:
    """Text for drawtext inside a filter script."""
    return text.replace("\\", "\\\\").replace("'", "’").replace(":", "\\:").replace("%", "\\%")


def text(t: str, x: str, y: str, size: int, color: str = "white", bold: bool = False, enable: str | None = None) -> str:
    f = (f"drawtext=fontfile={FONT_BOLD if bold else FONT}:text='{esc(t)}':x={x}:y={y}:"
         f"fontsize={size}:fontcolor={color}")
    return f + (f":enable='{enable}'" if enable else "")


# Minutes and seconds since the clip started, as mpv shows them.
MMSS = "%{eif\\:floor(t/60)\\:d\\:2}\\:%{eif\\:mod(floor(t),60)\\:d\\:2}"


def clock(y: int = 660, size: int = 30) -> str:
    return f"drawtext=fontfile={FONT}:text='{MMSS}':x=w-tw-40:y={y}:fontsize={size}:fontcolor=0xA0A8B0"


def picture(path: str, seconds: float, lines: list[str]) -> None:
    script = path + ".filter"
    with open(script, "w") as f:
        f.write(",\n".join(lines))
    run([MUXER, "-v", "error", "-y", "-f", "lavfi", "-i", f"color=c=0x15191E:s=1280x720:r=25:d={seconds}",
         "-filter_script:v", script, "-c:v", "libx264", "-preset", "medium", "-crf", "28", "-tune", "stillimage",
         "-pix_fmt", "yuv420p", "-an", path])
    os.remove(script)


def header(clip: int, title: str, detail: str) -> list[str]:
    return [text(f"Arc test 3  ·  clip {clip} of 8", "60", "40", 26, "0xA0A8B0"),
            text(title, "60", "80", 40, bold=True),
            text(detail, "60", "135", 24, "0xC8CED4")]


def speaker_picture(path: str, clip: int, title: str, detail: str, layout: str,
                    cues: list[tuple[float, float, str]], seconds: float) -> None:
    labels = g.LAYOUTS[layout][2]
    lines = header(clip, title, detail)
    lines.append(text("SCREEN", "(w-tw)/2", "250", 18, "0x707880"))
    lines.append(f"drawbox=x=340:y=272:w=600:h=4:color=0x404850:t=fill")
    lines.append(text("you", "(w-tw)/2", "462", 22, "0x707880"))
    for lab in labels:
        cx, cy = PLAN[lab]
        on = "+".join(f"between(t,{a:.2f},{a + BURST:.2f})" for a, _, l in cues if l == lab)
        lines.append(f"drawbox=x={cx - 70}:y={cy - 28}:w=140:h=56:color=0x5A6470:t=3")
        lines.append(f"drawbox=x={cx - 70}:y={cy - 28}:w=140:h=56:color=0x2D8CFF:t=fill:enable='{on}'")
        short = NAMES[lab][1]
        lines.append(text(short, f"{cx}-tw/2", f"{cy}-th/2", 28, bold=True))
    for a, b, lab in cues:
        lines.append(text(NAMES[lab][0], "(w-tw)/2", "180", 44, "0x2D8CFF", bold=True,
                          enable=f"between(t,{a:.2f},{b:.2f})"))
    lines.append(clock())
    picture(path, seconds, lines)


def plain_picture(path: str, clip: int, title: str, detail: str, seconds: float, notes: list[str],
                  segments: list[tuple[float, float, str]] | None = None) -> None:
    lines = header(clip, title, detail)
    for i, note in enumerate(notes):
        lines.append(text(note, "60", str(230 + 40 * i), 26, "0xC8CED4"))
    for a, b, what in segments or []:
        lines.append(text(f"Now playing  {what}", "60", "500", 30, "0x2D8CFF", bold=True,
                          enable=f"between(t,{a:.2f},{b:.2f})"))
    lines.append(f"drawtext=fontfile={FONT_BOLD}:text='{MMSS}':x=w-tw-60:y=600:fontsize=72:fontcolor=white")
    picture(path, seconds, lines)


def pcm_md5(path: str, fmt: str = "truehd") -> str:
    args = [FF, "-v", "error"] + (["-f", fmt] if fmt else []) + ["-i", path, "-f", "s32le", "-c:a", "pcm_s32le", "-"]
    return hashlib.md5(run(args, stdout=subprocess.PIPE).stdout).hexdigest()


def check(name: str, thd: str, wav: str | None) -> dict:
    out = {"name": name}
    if wav:
        out["lossless"] = pcm_md5(wav, "") == pcm_md5(thd)
    p = subprocess.run([THDCHECK, thd], stdout=subprocess.PIPE, text=True)
    out["thdcheck_exit"] = p.returncode
    out["verdict"] = next((l for l in p.stdout.splitlines() if l.startswith("Verdict")), "?")
    m = re.search(r"peak_data_rate declared / reached (\d+) / (\d+)", p.stdout)
    out["peak"] = m.group(1) if m else "?"
    m = re.search(r"FIFO delay \(samples\)\s+\d+ to (\d+)\s+\(([\d.]+) ms max\)", p.stdout)
    out["delay_ms"] = m.group(2) if m else "?"
    m = re.search(r"8ch decoder\s+(\d+) of", p.stdout) or re.search(r"6ch decoder\s+(\d+) of", p.stdout)
    out["fifo"] = m.group(1) if m else "?"
    spdif = subprocess.run([FF, "-hide_banner", "-v", "warning", "-f", "truehd", "-i", thd, "-c", "copy",
                            "-f", "spdif", "-y", os.devnull], stderr=subprocess.PIPE, text=True).stderr.strip()
    out["mat_warnings"] = spdif
    return out


def main() -> int:
    out = os.path.abspath(sys.argv[1])
    w = os.path.join(out, "work")
    os.makedirs(w, exist_ok=True)
    clips = []  # (file name, stream, source wav or None, picture, mkv title, track title)

    # 1: Dolby's reference, untouched.
    dolby = os.path.join(w, "dolby71.thd")
    run([FF, "-v", "error", "-y", "-i", os.path.join(REF, "sample_7.1_TrueHD.mka"), "-map", "0:a:0",
         "-c", "copy", "-f", "truehd", dolby])
    seconds = 60.0
    pic = os.path.join(w, "pic1.mkv")
    plain_picture(pic, 1, "Dolby TrueHD 7.1, untouched (control)",
                  "Dolby's own stream, the one that played in Arc test 2.", seconds,
                  ["Film excerpt. Expected in the Sonos app: Dolby TrueHD 7.1.",
                   "If this clip is silent, stop: the playback chain has a problem."])
    clips.append(("arc3_1_Dolby71_control", dolby, None, pic, "Arc test 3, clip 1: Dolby TrueHD 7.1 (control)",
                  "TrueHD 7.1 (Dolby, untouched)"))

    # 2 to 4: speaker tests.
    for clip, layout, what in ((2, "7.1", "three substreams"), (3, "5.1", "two substreams"),
                               (4, "6.1", "three substreams, with a rear center")):
        x, cues = speaker_test(layout)
        tag = layout.replace(".", "")
        wav = os.path.join(w, f"speakers{tag}.wav")
        g.write_wav(wav, x, RATE, 24, g.LAYOUTS[layout][1])
        thd = os.path.join(w, f"speakers{tag}.thd")
        run([THDENC, wav, "-o", thd])
        pic = os.path.join(w, f"pic{clip}.mkv")
        speaker_picture(pic, clip, f"Our TrueHD {layout}: speaker test",
                        f"Pink noise on one speaker at a time, twice round ({what}).", layout, cues,
                        len(x) / RATE)
        clips.append((f"arc3_{clip}_thdenc{tag}_speakers", thd, wav, pic,
                      f"Arc test 3, clip {clip}: our TrueHD {layout}, speaker test", f"TrueHD {layout} (thdenc, speaker test)"))

    # 5 to 7: the DTS-HD MA film excerpt.
    film = decode("sample_7.1_DTS-HD-MA.mka")
    mask = g.LAYOUTS["7.1"][1]
    wav = os.path.join(w, "film71.wav")
    g.write_wav(wav, film, RATE, 24, mask)
    loud = np.clip(np.round(film.astype(np.int64) * 10 ** (9 / 20)), -2 ** 23, 2 ** 23 - 1).astype(np.int32)
    wav_loud = os.path.join(w, "film71_loud.wav")
    g.write_wav(wav_loud, loud, RATE, 24, mask)
    seconds = len(film) / RATE
    for clip, name, src, args, title, notes in (
        (5, "film", wav, [], "Our TrueHD 7.1: film excerpt",
         ["Converted from a DTS-HD MA 7.1 track.",
          "Units wait up to 72 ms in the decoder's buffer (Dolby: 18 ms)."]),
        (6, "film_18ms", wav, ["--max-delay", "18"], "Our TrueHD 7.1: film excerpt, short buffer",
         ["The same audio as clip 5, sent so that no unit waits more than 18 ms.",
          "Only the timing differs from clip 5."]),
        (7, "film_loud", wav_loud, [], "Our TrueHD 7.1: film excerpt, 9 dB louder",
         ["Turn the volume down before this clip starts.",
          "Clip 5 turned up 9 dB, its loudest peaks clipped (loud 24-bit audio)."]),
    ):
        thd = os.path.join(w, f"{name}71.thd")
        run([THDENC, *args, src, "-o", thd])
        pic = os.path.join(w, f"pic{clip}.mkv")
        plain_picture(pic, clip, title, "Listen for clicks, gaps and whether the rear speakers play.", seconds, notes)
        clips.append((f"arc3_{clip}_thdenc71_{name}", thd, src, pic, f"Arc test 3, clip {clip}: {title}",
                      f"TrueHD 7.1 (thdenc, {name.replace('_', ' ')})"))

    # 8: ten minutes from every 7.1 source, in turn, then again from the top.
    sources = [("Dolby TrueHD 7.1 film excerpt", "sample_7.1_TrueHD.mka"),
               ("DTS-HD MA 7.1 film excerpt", "sample_7.1_DTS-HD-MA.mka"),
               ("DTS:X film excerpt, 7.1 bed", "sample_7.1_DTS-HD-MA_DTS-X.mka"),
               ("DTS-HD HRA 7.1 excerpt", "sample_7.1_DTS-HD-HRA.mka"),
               ("Dolby Digital Plus 7.1 excerpt", "sample_7.1_EAC3_DDPlus_384k.mka"),
               ("Dolby Digital Plus Atmos excerpt A, 7.1 bed", "sample_7.1_EAC3_DDPlus_Atmos_JOC16_1280k_a.mka"),
               ("Dolby Digital Plus Atmos excerpt B, 7.1 bed", "sample_7.1_EAC3_DDPlus_Atmos_JOC16_1280k_b.mka"),
               ("Dolby Digital Plus Atmos excerpt C, 7.1 bed", "sample_7.1_EAC3_DDPlus_Atmos_JOC16_1280k_c.mka")]
    decoded = [(what, decode(clip)) for what, clip in sources]
    total = 10 * 60 * RATE
    parts, segments, at, i = [], [], 0, 0
    while at < total:
        what, x = decoded[i % len(decoded)]
        x = x[:total - at]
        parts.append(x)
        segments.append((at / RATE, (at + len(x)) / RATE, what))
        at += len(x)
        i += 1
    long = np.concatenate(parts)
    wav_long = os.path.join(w, "long71.wav")
    g.write_wav(wav_long, long, RATE, 24, mask)
    thd = os.path.join(w, "long71.thd")
    run([THDENC, wav_long, "-o", thd])
    pic = os.path.join(w, "pic8.mkv")
    plain_picture(pic, 8, "Our TrueHD 7.1: ten minutes",
                  "Every 7.1 source we have, one after the other. Listen for dropouts.", total / RATE,
                  ["If the sound drops out, note the time shown below.",
                   "The runner also logs what the soundbar reports every half second."], segments)
    clips.append(("arc3_8_thdenc71_long_10min", thd, wav_long, pic, "Arc test 3, clip 8: our TrueHD 7.1, ten minutes",
                  "TrueHD 7.1 (thdenc, ten minutes)"))
    with open(os.path.join(w, "long71-segments.txt"), "w") as f:
        for a, b, what in segments:
            f.write(f"{int(a) // 60:02d}:{int(a) % 60:02d} to {int(b) // 60:02d}:{int(b) % 60:02d}  {what}\n")

    # Mux and check.
    ok = True
    print(f"{'clip':<34} {'lossless':<9} {'thdcheck':<44} {'peak':>5} {'delay ms':>9} {'FIFO B':>7}  MAT  in MKV")
    for name, thd, wav, pic, title, track in clips:
        mkv = os.path.join(out, name + ".mkv")
        p = subprocess.run([MUXER, "-v", "error", "-y", "-i", pic, "-f", "truehd", "-i", thd, "-map", "0:v:0",
                            "-map", "1:a:0", "-c", "copy", "-metadata", f"title={title}",
                            "-metadata:s:a:0", "language=eng", "-metadata:s:a:0", f"title={track}",
                            "-disposition:a:0", "default", "-shortest", mkv], stderr=subprocess.PIPE, text=True)
        if p.returncode != 0:
            print(p.stderr)
            return 1
        back = os.path.join(w, "back.thd")
        run([FF, "-v", "fatal", "-y", "-i", mkv, "-map", "0:a:0", "-c", "copy", "-f", "truehd", back])
        with open(back, "rb") as a, open(thd, "rb") as b:
            same = a.read() == b.read()
        os.remove(back)
        r = check(name, thd, wav)
        good = same and r["thdcheck_exit"] == 0 and not r["mat_warnings"] and r.get("lossless", True)
        ok &= good
        print(f"{name:<34} {str(r.get('lossless', '-')):<9} {r['verdict'][9:]:<44} {r['peak']:>5} "
              f"{r['delay_ms']:>9} {r['fifo']:>7}  {'ok' if not r['mat_warnings'] else r['mat_warnings'][:30]:<4} "
              f"{'same' if same else 'DIFFERENT'}")
    print("all clips pass" if ok else "SOME CLIPS FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
