#!/usr/bin/env python3
"""Build the Arc check of app 0.2 (docs/research/app-020-add-or-replace.md §8).

    scripts/make-arc-check-020.py OUT_DIR

Every new track is made by the app's own engine (`dts2truehd-cli convert`,
with its full check), then put into a clip with a picture that says what
plays. The clips, played in name order by the runner of Arc test 3:

  1  Dolby's own TrueHD 7.1 reference, untouched: the control.
  2  E-AC-3 5.1 speaker test: pink noise on one channel at a time.
  3  E-AC-3 5.1 at 640 kbit/s from the DTS 5.1 film excerpt.
  4  The same at 768 kbit/s.
  5  The same at 1024 kbit/s (what the app picks for a full-rate DTS track).
  6  AC-3 5.1 at 640 kbit/s from the DTS 5.1 excerpt.
  7  TrueHD 7.1 at 96 kHz: the DTS-HD MA 7.1 excerpt resampled to 96 kHz
     (no disc of ours has 96 kHz audio), encoded by the app.

No clip of the HRA 7.1 excerpt through the DTS decoder's 5.1 downmix: its
E-AC-3 stream is byte for byte clip 5's (the DTS 5.1 excerpt is that disc's
core, which is the HRA track's 5.1 downmix), so it would test nothing new.

The bitrate of clips 3 and 4 is picked by the engine as for any source: the
source copy carries a BPS tag of 640 or 768 kbit/s, so the engine chooses
that bitrate, the rest of the path is the app's.

Needs the disc clips in tests/reference (scripts/get-reference-clips.sh),
build/ffmpeg-linux (our FFmpeg), target/release/dts2truehd-cli, mkvmerge,
numpy, and a second ffmpeg with libx264, drawtext and soxr for the pictures
and the resampling (MUXER, default "ffmpeg"). Clips are excerpts of Chris's
discs: never commit them.
"""
from __future__ import annotations

import json
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
sys.path.insert(0, os.path.join(ROOT, "tests"))
import importlib.util  # noqa: E402

spec = importlib.util.spec_from_file_location("arc3", os.path.join(ROOT, "scripts", "make-arc-test-3.py"))
arc3 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(arc3)
import gen_samples as g  # noqa: E402

BIN = os.path.join(ROOT, "build/ffmpeg-linux/install/bin")
FF = os.path.join(BIN, "ffmpeg")
FFPROBE = os.path.join(BIN, "ffprobe")
CLI = os.environ.get("CLI", os.path.join(ROOT, "target/release/dts2truehd-cli"))
MUXER = arc3.MUXER
REF = os.path.join(ROOT, "tests", "reference")
TOTAL = 7


def run(cmd, **kw):
    return subprocess.run([str(c) for c in cmd], check=True, **kw)


def header(clip: int, title: str, detail: str) -> list[str]:
    return [arc3.text(f"App 0.2 Arc check  ·  clip {clip} of {TOTAL}", "60", "40", 26, "0xA0A8B0"),
            arc3.text(title, "60", "80", 40, bold=True),
            arc3.text(detail, "60", "135", 24, "0xC8CED4")]


def plain_picture(path: str, clip: int, title: str, detail: str, seconds: float, notes: list[str]) -> None:
    lines = header(clip, title, detail)
    for i, note in enumerate(notes):
        lines.append(arc3.text(note, "60", str(230 + 40 * i), 26, "0xC8CED4"))
    lines.append(f"drawtext=fontfile={arc3.FONT_BOLD}:text='{arc3.MMSS}':x=w-tw-60:y=600:fontsize=72:fontcolor=white")
    arc3.picture(path, seconds, lines)


def speaker_picture(path: str, clip: int, title: str, detail: str, cues, seconds: float) -> None:
    lines = header(clip, title, detail)
    lines.append(arc3.text("SCREEN", "(w-tw)/2", "250", 18, "0x707880"))
    lines.append("drawbox=x=340:y=272:w=600:h=4:color=0x404850:t=fill")
    lines.append(arc3.text("you", "(w-tw)/2", "462", 22, "0x707880"))
    for lab in g.LAYOUTS["5.1"][2]:
        cx, cy = arc3.PLAN[lab]
        on = "+".join(f"between(t,{a:.2f},{a + arc3.BURST:.2f})" for a, _, l in cues if l == lab)
        lines.append(f"drawbox=x={cx - 70}:y={cy - 28}:w=140:h=56:color=0x5A6470:t=3")
        lines.append(f"drawbox=x={cx - 70}:y={cy - 28}:w=140:h=56:color=0x2D8CFF:t=fill:enable='{on}'")
        lines.append(arc3.text(arc3.NAMES[lab][1], f"{cx}-tw/2", f"{cy}-th/2", 28, bold=True))
    for a, b, lab in cues:
        lines.append(arc3.text(arc3.NAMES[lab][0], "(w-tw)/2", "180", 44, "0x2D8CFF", bold=True,
                               enable=f"between(t,{a:.2f},{b:.2f})"))
    lines.append(arc3.clock())
    arc3.picture(path, seconds, lines)


def duration(path: str) -> float:
    out = run([FFPROBE, "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", path],
              capture_output=True, text=True).stdout
    return float(out.strip())


def tag_bps(src: str, dst: str, bps: int) -> None:
    """A copy of src whose audio track says it is `bps` bit/s (mkvmerge's BPS tag)."""
    tags = dst + ".tags.xml"
    with open(tags, "w") as f:
        f.write('<?xml version="1.0"?>\n<Tags><Tag><Simple><Name>BPS</Name>'
                f'<String>{bps}</String></Simple></Tag></Tags>\n')
    run(["mkvmerge", "-q", "-o", dst, "--disable-track-statistics-tags", "--tags", f"0:{tags}", src])
    os.remove(tags)


def convert(src: str, dst: str, target: str, log: str) -> dict:
    """The app's engine adds one `target` copy of the first audio track."""
    info = json.loads(run(["mkvmerge", "-J", src], capture_output=True, text=True).stdout)
    tid = next(t["id"] for t in info["tracks"] if t["type"] == "audio")
    run([CLI, "convert", src, "--add", f"{tid}:{target}", "--output", dst, "--log", log])
    text = open(log, encoding="utf-8").read()
    return {"log": text}


def mux(video: str, audio_mkv: str, out: str, title: str) -> None:
    """Picture + the new track, copied from the engine's file with mkvmerge."""
    info = json.loads(run(["mkvmerge", "-J", audio_mkv], capture_output=True, text=True).stdout)
    audio = [t["id"] for t in info["tracks"] if t["type"] == "audio"]
    new = audio[-1] if len(audio) > 1 else audio[0]
    run(["mkvmerge", "-q", "-o", out, "--title", title, video,
         "-D", "-S", "-B", "-M", "--no-chapters", "-a", str(new), "--default-track-flag", f"{new}:1", audio_mkv])


def sound_line(log: str) -> str:
    for line in log.splitlines():
        if "matches the source" in line or "bit for bit" in line:
            return line.strip()
    raise SystemExit("no check line in the engine's log")


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    out = os.path.abspath(sys.argv[1])
    work = os.path.join(out, "work")
    os.makedirs(work, exist_ok=True)
    clips = os.path.join(out, "clips")
    os.makedirs(clips, exist_ok=True)
    checks: list[tuple[int, str, str]] = []
    dts = os.path.join(REF, "sample_5.1_DTS.mka")

    # 1: Dolby's own TrueHD 7.1, remuxed.
    ref = os.path.join(REF, "sample_7.1_TrueHD.mka")
    pic = os.path.join(work, "1.mkv")
    plain_picture(pic, 1, "Dolby TrueHD 7.1, Dolby's own stream (control)",
                  "Untouched. If this one is silent, stop: the problem is the chain.", duration(ref),
                  ["Expected in the Sonos app: Dolby TrueHD 7.1"])
    mux(pic, ref, os.path.join(clips, "arc020_1_Dolby71_control.mkv"), "Control")
    checks.append((1, "Dolby TrueHD 7.1 control", "Dolby's stream, packets unchanged"))

    # 2: E-AC-3 speaker test.
    x, cues = arc3.speaker_test("5.1")
    wav = os.path.join(work, "speakers51.wav")
    g.write_wav(wav, x, arc3.RATE, 24, g.LAYOUTS["5.1"][1])
    src = os.path.join(work, "speakers51.mkv")
    run(["mkvmerge", "-q", "-o", src, wav])
    dst = os.path.join(work, "speakers51 (eac3).mkv")
    r = convert(src, dst, "eac3", dst + ".log")
    pic = os.path.join(work, "2.mkv")
    seconds = len(x) / arc3.RATE
    speaker_picture(pic, 2, "E-AC-3 5.1 speaker test (1024 kbps)",
                    "Pink noise on one speaker at a time; the picture lights it up.", cues, seconds)
    mux(pic, dst, os.path.join(clips, "arc020_2_eac3_51_speakers.mkv"), "E-AC-3 5.1 speaker test")
    checks.append((2, "E-AC-3 5.1 speaker test", sound_line(r["log"])))

    # 3 to 5: E-AC-3 from the DTS 5.1 excerpt at 640, 768 and 1024 kbit/s.
    for clip, kbps in [(3, 640), (4, 768), (5, 1024)]:
        src = os.path.join(work, f"dts51-{kbps}.mkv")
        tag_bps(dts, src, kbps * 1000 if kbps < 1024 else 1_509_000)
        dst = os.path.join(work, f"dts51-{kbps} (eac3).mkv")
        r = convert(src, dst, "eac3", dst + ".log")
        if f"{kbps}k" not in r["log"] and f"-b:a {kbps}" not in r["log"] and f"{kbps} kbps" not in r["log"]:
            print(f"warning: can't see {kbps} kbit/s in the log of clip {clip}", file=sys.stderr)
        pic = os.path.join(work, f"{clip}.mkv")
        plain_picture(pic, clip, f"E-AC-3 5.1 at {kbps} kbps, film excerpt",
                      "From the DTS 5.1 film excerpt, made by the app.", duration(dst),
                      ["Expected in the Sonos app: Dolby Digital Plus 5.1",
                       "Listen: does it sound like a normal film soundtrack? Rears playing?"])
        mux(pic, dst, os.path.join(clips, f"arc020_{clip}_eac3_51_{kbps}k_film.mkv"), f"E-AC-3 5.1 {kbps} kbps")
        checks.append((clip, f"E-AC-3 5.1 {kbps} kbit/s from DTS 5.1", sound_line(r["log"])))

    # 6: AC-3 from DTS 5.1.
    dst = os.path.join(work, "dts51 (ac3).mkv")
    r = convert(dts, dst, "ac3", dst + ".log")
    pic = os.path.join(work, "6.mkv")
    plain_picture(pic, 6, "AC-3 5.1 at 640 kbps, film excerpt", "From the DTS 5.1 film excerpt, made by the app.",
                  duration(dst), ["Expected in the Sonos app: Dolby Digital 5.1"])
    mux(pic, dst, os.path.join(clips, "arc020_6_ac3_51_640k_film.mkv"), "AC-3 5.1 640 kbps")
    checks.append((6, "AC-3 5.1 640 kbit/s from DTS 5.1", sound_line(r["log"])))

    # 7: TrueHD 7.1 at 96 kHz.
    ma = os.path.join(REF, "sample_7.1_DTS-HD-MA.mka")
    wav96 = os.path.join(work, "ma71-96k.wav")
    run([MUXER, "-v", "error", "-y", "-flags", "bitexact", "-i", ma, "-af", "aresample=96000:resampler=soxr:precision=28",
         "-c:a", "pcm_s24le", "-rf64", "auto", wav96])
    src = os.path.join(work, "ma71-96k.mkv")
    run(["mkvmerge", "-q", "-o", src, wav96])
    dst = os.path.join(work, "ma71-96k (truehd).mkv")
    r = convert(src, dst, "truehd", dst + ".log")
    pic = os.path.join(work, "7.mkv")
    plain_picture(pic, 7, "TrueHD 7.1 at 96 kHz, film excerpt",
                  "The DTS-HD MA 7.1 excerpt resampled to 96 kHz, encoded by the app.", duration(dst),
                  ["Expected in the Sonos app: Dolby TrueHD 7.1",
                   "Listen for dropouts: 96 kHz needs twice the data rate."])
    mux(pic, dst, os.path.join(clips, "arc020_7_truehd71_96k_film.mkv"), "TrueHD 7.1 96 kHz")
    checks.append((7, "TrueHD 7.1 96 kHz from DTS-HD MA (resampled)", sound_line(r["log"])))

    with open(os.path.join(out, "checks.json"), "w") as f:
        json.dump([{"clip": c, "what": w, "check": l} for c, w, l in checks], f, indent=1)
    for c, w, l in checks:
        print(f"{c}  {w}\n   {l}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
