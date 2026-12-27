#!/usr/bin/env python3
"""Build the Arc check of E-AC-3 7.1 (docs/research/eac3-71-and-joc.md §7, step 1).

    scripts/make-arc-check-eac371.py OUT_DIR

E-AC-3 7.1 is a 5.1 independent substream (what a 5.1 decoder plays) plus a
dependent substream with Ls, Rs, Lrs, Rrs (chanmap 0x1a00) that a 7.1
decoder puts in place of the core's surrounds. FFmpeg's encoder writes the
dependent substream only with FFmpeg pull request #21668; the frames of the
two encodes are paired here (independent, dependent, ...) and muxed by
mkvmerge, which stores each pair as one Matroska block.

The clips, played in name order by the Arc test runner:

  1  Dolby Digital Plus 7.1 from a disc (Dolby's own encoder, 384 kbit/s,
     untouched): does the chain play DD+ 7.1 at all?
  2  TrueHD 7.1 of the DTS-HD MA film excerpt by thdenc (known to play):
     the control for the chain.
  3  Our DD+ 7.1 speaker test at 1024 + 640 kbit/s: pink noise on one
     channel at a time. If the Arc plays only the 5.1 core, the rear
     surround noise comes from the side surrounds.
  4  Our DD+ 7.1 of the DTS-HD MA film excerpt at 1024 + 640 kbit/s
     (1.66 Mbit/s, under Blu-ray's 1.7 Mbit/s cap for DD+).
  5  The same at 1024 + 1024 kbit/s (2.05 Mbit/s).
  6  Clip 4 with the dependent substream coded as Dolby's encoder codes it
     on the disc of clip 1 (acmod 3/1 instead of 2/2, same chanmap). Only
     there to tell, if clip 4 fails where clip 1 plays, whether that's why.

The core is the disc's own 5.1 downmix (FFmpeg's DTS decoder with
-downmix 5.1(side), as the app does for 6.1 and 7.1 DTS) with the disc's
overall downmix gain undone, so that a 7.1 decoder plays the fronts at the
level of the surrounds; for the speaker test, a fold of the rear surrounds
into the side surrounds at -3 dB.

Every E-AC-3 7.1 clip is checked: the substream structure of every frame,
FFmpeg decodes the MKV track as 7.1 with every channel matching its source
channel (SNR per channel and worst second; the speaker test channel by
channel), the 5.1 core alone matches the 5.1 downmix, and FFmpeg's spdif
packer (what mpv uses for passthrough) carries both substreams: the spdif
stream read back decodes to the same 7.1. The TrueHD control is checked
lossless and with thdcheck.

Needs the disc clips in tests/reference (scripts/get-reference-clips.sh),
FFMPEG_EAC371 (bin folder of our FFmpeg + PR #21668: scripts/build-ffmpeg-linux.sh
with EXTRA_PATCHES, see docs/research/eac3-71-and-joc.md), target/release/thdenc,
tools/thdcheck/target/release/thdcheck, mkvmerge, numpy, and a second ffmpeg
with libx264 and drawtext for the pictures (MUXER, default "ffmpeg"). The clips
are excerpts of Chris's discs: never commit them.
"""
from __future__ import annotations

import json
import os
import subprocess
import sys

import numpy as np

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.environ.get("FFMPEG_EAC371", os.path.join(ROOT, "build/ffmpeg-eac371/install/bin"))
FF = os.path.join(BIN, "ffmpeg")
FFPROBE = os.path.join(BIN, "ffprobe")
os.environ.setdefault("FFMPEG", FF)
sys.path.insert(0, os.path.join(ROOT, "tests"))
import importlib.util  # noqa: E402

spec = importlib.util.spec_from_file_location("arc3", os.path.join(ROOT, "scripts", "make-arc-test-3.py"))
arc3 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(arc3)
import gen_samples as g  # noqa: E402

REF = os.path.join(ROOT, "tests", "reference")
RATE = 48000
TOTAL = 6
DELAY = 256  # FFmpeg's (E-)AC-3 encoder delay in samples
L71 = g.LAYOUTS["7.1"][2]  # FL FR FC LFE BL BR SL SR (FFmpeg's 7.1 order)
L51 = ["FL", "FR", "FC", "LFE", "SL", "SR"]
CORE_FOLD = "pan=5.1(side)|FL=FL|FR=FR|FC=FC|LFE=LFE|SL=0.7071*SL+0.7071*BL|SR=0.7071*SR+0.7071*BR"
# Dependent substream: Ls Rs Lrs Rrs. 2/2 (quad): coded L R Ls Rs = input order.
DEP_22 = "pan=quad|FL=SL|FR=SR|BL=BL|BR=BR"
# 3/1 (4.0), as Dolby's encoder codes it: coded L C R S take Ls Rs Lrs Rrs,
# so (PR #21668's docs) the second signal goes in FC and the third in FR.
DEP_31 = "pan=4.0|FL=SL|FC=SR|FR=BL|BC=BR"


def run(cmd, **kw):
    return subprocess.run([str(c) for c in cmd], check=True, **kw)


# ---- E-AC-3 frames

def bits(b: bytes, p: int, n: int) -> int:
    v = 0
    for k in range(n):
        v = (v << 1) | ((b[(p + k) >> 3] >> (7 - ((p + k) & 7))) & 1)
    return v


def frames(data: bytes) -> list[dict]:
    """Syncframes of an E-AC-3 stream with the BSI fields that matter here."""
    out, i = [], 0
    while i < len(data):
        if data[i:i + 2] != b"\x0b\x77":
            raise SystemExit(f"no syncword at byte {i}")
        p = (i + 2) * 8
        f = {"strmtyp": bits(data, p, 2), "substreamid": bits(data, p + 2, 3), "size": (bits(data, p + 5, 11) + 1) * 2}
        p += 16
        f["fscod"], f["numblkscod"] = bits(data, p, 2), bits(data, p + 2, 2)
        f["acmod"], f["lfe"], f["bsid"] = bits(data, p + 4, 3), bits(data, p + 7, 1), bits(data, p + 8, 5)
        p += 13 + 5
        if bits(data, p, 1):
            p += 8
        p += 1
        if f["acmod"] == 0:
            p += 5
            if bits(data, p, 1):
                p += 8
            p += 1
        f["chanmap"] = None
        if f["strmtyp"] == 1 and bits(data, p, 1):
            f["chanmap"] = bits(data, p + 1, 16)
        f["data"] = data[i:i + f["size"]]
        out.append(f)
        i += f["size"]
    return out


def structure(fs: list[dict]) -> dict:
    kinds: dict[str, int] = {}
    for f in fs:
        k = (f"strmtyp {f['strmtyp']} acmod {f['acmod']} lfe {f['lfe']} blocks {[1, 2, 3, 6][f['numblkscod']]} "
             f"chanmap {'-' if f['chanmap'] is None else hex(f['chanmap'])}")
        kinds[k] = kinds.get(k, 0) + 1
    return kinds


def interleave(core: str, dep: str, out: str) -> dict:
    a, d = frames(open(core, "rb").read()), frames(open(dep, "rb").read())
    if len(a) != len(d):
        raise SystemExit(f"{core}: {len(a)} frames, {dep}: {len(d)}")
    for x, y in zip(a, d):
        if (x["strmtyp"], x["acmod"], x["lfe"]) != (0, 7, 1) or y["strmtyp"] != 1 or y["chanmap"] != 0x1A00 \
                or x["numblkscod"] != y["numblkscod"] or x["fscod"] != y["fscod"]:
            raise SystemExit("unexpected frame pair")
    with open(out, "wb") as o:
        for x, y in zip(a, d):
            o.write(x["data"])
            o.write(y["data"])
    return structure(a + d)


def encode(src: str, af: str | None, kbps: int, out: str, dependent: bool) -> None:
    cmd = [FF, "-v", "error", "-y", "-i", src] + (["-af", af] if af else []) + \
          ["-c:a", "eac3", "-b:a", f"{kbps}k"]
    if dependent:
        cmd += ["-dependent_substream", "1", "-dep_chanmap", "0x1a00"]
    run(cmd + ["-f", "eac3", out])


# ---- PCM and checks

def pcm(args: list[str], ch: int) -> np.ndarray:
    raw = run([FF, "-v", "error", *args, "-f", "s32le", "-c:a", "pcm_s32le", "-"], stdout=subprocess.PIPE).stdout
    return np.frombuffer(raw, dtype="<i4").reshape(-1, ch) / 2.0 ** 31


def layout_of(path: str, *pre: str) -> str:
    out = run([FFPROBE, "-v", "error", *pre, "-select_streams", "a:0", "-show_entries",
               "stream=codec_name,channel_layout", "-of", "csv=p=0", path], capture_output=True, text=True).stdout
    return out.strip()


def compare(ref: np.ndarray, got: np.ndarray, names: list[str]) -> dict:
    """SNR per channel and worst 1 s window, after the encoder delay."""
    got = got[DELAY:]
    n = min(len(ref), len(got))
    ref, got = ref[:n], got[:n]
    res = {}
    for c, name in enumerate(names):
        e = ref[:, c] - got[:, c]
        snr = 10 * np.log10(np.sum(ref[:, c] ** 2) / max(np.sum(e ** 2), 1e-20))
        worst = []
        for k in range(0, n - RATE, RATE):
            p = np.sum(ref[k:k + RATE, c] ** 2)
            if p > 1e-6 * RATE:
                worst.append(10 * np.log10(p / max(np.sum(e[k:k + RATE] ** 2), 1e-20)))
        # The decoded channel closest to this source channel (least error).
        best = names[int(np.argmin([np.sum((ref[:, c] - got[:, j]) ** 2) for j in range(len(names))]))]
        res[name] = {"snr": round(float(snr), 1), "worst_1s": round(float(min(worst)), 1) if worst else None,
                     "best_match": best}
        if best != name:
            raise SystemExit(f"channel {name} decodes closest to {best}")
    return res


def speaker_check(got: np.ndarray, cues) -> dict:
    """In each burst, the level of the lit channel and the loudest other one."""
    got = got[DELAY:]
    worst_gap, worst = 1e9, ""
    for a, _, lab in cues:
        s, e = int((a + 0.2) * RATE), int((a + arc3.BURST - 0.2) * RATE)
        rms = np.sqrt(np.mean(got[s:e] ** 2, axis=0)) + 1e-12
        c = L71.index(lab)
        others = max(rms[j] for j in range(8) if j != c)
        gap = 20 * np.log10(rms[c] / others)
        if gap < worst_gap:
            worst_gap, worst = gap, lab
    if worst_gap < 40:
        raise SystemExit(f"speaker test: {worst} only {worst_gap:.1f} dB above the other channels")
    return {"bursts": len(cues), "lowest_margin_db": round(float(worst_gap), 1), "at": worst}


def spdif_roundtrip(mkv: str, work: str) -> dict:
    """Pack the track as mpv does for passthrough, read it back, decode it."""
    sp = os.path.join(work, os.path.basename(mkv) + ".spdif")
    err = run([FF, "-hide_banner", "-v", "warning", "-y", "-i", mkv, "-map", "0:a:0", "-c", "copy", "-f", "spdif", sp],
              capture_output=True, text=True).stderr.strip()
    lay = layout_of(sp, "-f", "spdif")
    a = pcm(["-i", mkv, "-map", "0:a:0"], 8)
    b = pcm(["-f", "spdif", "-i", sp], 8)
    n = min(len(a), len(b))
    same = bool(n > 0 and np.array_equal(a[:n], b[:n]) and abs(len(a) - len(b)) <= 1536)
    os.remove(sp)
    if err or "7.1" not in lay or not same:
        raise SystemExit(f"spdif: warnings {err!r}, layout {lay}, same PCM {same}")
    return {"warnings": err or "none", "read_back": lay, "same_pcm": same}


def mkv_track(mkv: str) -> dict:
    info = json.loads(run(["mkvmerge", "-J", mkv], capture_output=True, text=True).stdout)
    t = next(t for t in info["tracks"] if t["type"] == "audio")
    return {"mkvmerge": info["container"]["properties"].get("muxing_application"), "codec": t["codec"],
            "channels": t["properties"].get("audio_channels")}


# ---- pictures and muxing

def header(clip: int, title: str, detail: str) -> list[str]:
    return [arc3.text(f"DD+ 7.1 Arc check  ·  clip {clip} of {TOTAL}", "60", "40", 26, "0xA0A8B0"),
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
    for lab in L71:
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


def mux(video: str, audio: str, out: str, title: str, track: str) -> None:
    run(["mkvmerge", "-q", "-o", out, "--title", title, video,
         "--track-name", f"0:{track}", "--language", "0:en", "--default-track-flag", "0:1", audio])


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    out = os.path.abspath(sys.argv[1])
    work = os.path.join(out, "work")
    clips = os.path.join(out, "clips")
    os.makedirs(work, exist_ok=True)
    os.makedirs(clips, exist_ok=True)
    report: list[dict] = []
    ma = os.path.join(REF, "sample_7.1_DTS-HD-MA.mka")

    # Sources: the MA excerpt as 7.1 (bit-exact decode) and as the disc's 5.1 downmix.
    film71 = os.path.join(work, "film71.wav")
    film51 = os.path.join(work, "film51.wav")
    run([FF, "-v", "error", "-y", "-i", ma, "-c:a", "pcm_s24le", film71])
    disc51 = os.path.join(work, "film51-disc.wav")
    run([FF, "-v", "error", "-y", "-downmix", "5.1(side)", "-i", ma, "-c:a", "pcm_s24le", disc51])
    if layout_of(disc51) != "pcm_s24le,5.1(side)" or layout_of(film71) != "pcm_s24le,7.1":
        raise SystemExit("unexpected source layouts")
    ref71 = pcm(["-i", film71], 8)
    # The disc's downmix turns every channel down by the same gain (0.794,
    # -2 dB, on this disc) so that its 5.1 can't clip. A 7.1 decoder plays the
    # core's front channels as they are, next to the dependent substream's
    # surrounds at full level, so the core gets that gain undone: fronts
    # equal to the 7.1's, surrounds the disc's own mix of Ls + Lrs.
    d51 = pcm(["-i", disc51], 6)
    n = min(len(d51), len(ref71))
    gain = float(np.dot(d51[:n, 0], ref71[:n, 0]) / np.dot(ref71[:n, 0], ref71[:n, 0]))
    ref51 = d51 / gain
    if np.abs(ref51).max() >= 1.0:
        raise SystemExit("the 5.1 core would clip")
    film51 = os.path.join(work, "film51.wav")
    g.write_wav(film51, np.round(ref51 * 2 ** 23).astype(np.int32), RATE, 24, 0x60F)
    ref51 = pcm(["-i", film51], 6)
    downmix = {"disc_gain": round(gain, 4), "core_peak": round(float(np.abs(ref51).max()), 3),
               "fronts_vs_7.1_rms_error": float(np.sqrt(np.mean((ref51[:n, :4] - ref71[:n, :4]) ** 2)))}
    seconds = len(ref71) / RATE

    # 1: Dolby's DD+ 7.1 from a disc.
    disc = os.path.join(REF, "sample_7.1_EAC3_DDPlus_384k.mka")
    disc_ec3 = os.path.join(work, "disc.ec3")
    run([FF, "-v", "error", "-y", "-i", disc, "-map", "0:a:0", "-c", "copy", "-f", "eac3", disc_ec3])
    pic = os.path.join(work, "1.mkv")
    plain_picture(pic, 1, "Dolby Digital Plus 7.1 from a disc (control)",
                  "Dolby's own encode, 384 kbps, untouched.", duration(disc),
                  ["Expected in the Sonos app: Dolby Digital Plus 7.1",
                   "If this one plays only as 5.1, our clips 3 to 6 can't do better."])
    name = os.path.join(clips, "eac371_1_disc_DDplus71_control.mkv")
    mux(pic, disc_ec3, name, "DD+ 7.1 check, clip 1: DD+ 7.1 from a disc (control)", "DD+ 7.1 (disc, untouched)")
    report.append({"clip": 1, "file": os.path.basename(name), "what": "DD+ 7.1 from a disc, untouched",
                   "frames": structure(frames(open(disc_ec3, "rb").read())), "track": mkv_track(name),
                   "spdif": spdif_roundtrip(name, work)})

    # 2: TrueHD 7.1 control by thdenc.
    thd = os.path.join(work, "film71.thd")
    run([arc3.THDENC, film71, "-o", thd])
    chk = arc3.check("TrueHD 7.1 control", thd, film71)
    if not chk["lossless"] or chk["thdcheck_exit"] != 0:
        raise SystemExit(f"TrueHD control: {chk}")
    pic = os.path.join(work, "2.mkv")
    plain_picture(pic, 2, "TrueHD 7.1 of the film excerpt (control)",
                  "Our TrueHD encoder (thdenc), known to play on your chain.", seconds,
                  ["Expected in the Sonos app: Dolby TrueHD 7.1",
                   "If this one is silent, stop: the problem is the chain."])
    name = os.path.join(clips, "eac371_2_truehd71_control.mkv")
    mux(pic, thd, name, "DD+ 7.1 check, clip 2: TrueHD 7.1 (control)", "TrueHD 7.1 (thdenc)")
    report.append({"clip": 2, "file": os.path.basename(name), "what": "TrueHD 7.1 by thdenc, DTS-HD MA excerpt",
                   "check": chk, "track": mkv_track(name)})

    # 3: DD+ 7.1 speaker test.
    x, cues = arc3.speaker_test("7.1")
    spk = os.path.join(work, "speakers71.wav")
    g.write_wav(spk, x, RATE, 24, g.LAYOUTS["7.1"][1])
    core, dep, ec3 = (os.path.join(work, f"speakers.{s}") for s in ("core.ec3", "dep.ec3", "ec3"))
    encode(spk, CORE_FOLD, 1024, core, False)
    encode(spk, DEP_22, 640, dep, True)
    st = interleave(core, dep, ec3)
    pic = os.path.join(work, "3.mkv")
    speaker_picture(pic, 3, "DD+ 7.1 speaker test (1024 + 640 kbps)",
                    "Pink noise on one speaker at a time, twice round; the picture lights it up.",
                    cues, len(x) / RATE)
    name = os.path.join(clips, "eac371_3_DDplus71_speakers.mkv")
    mux(pic, ec3, name, "DD+ 7.1 check, clip 3: speaker test", "DD+ 7.1 (speaker test)")
    got = pcm(["-i", name, "-map", "0:a:0"], 8)
    report.append({"clip": 3, "file": os.path.basename(name), "what": "DD+ 7.1 speaker test, 1024 + 640 kbit/s",
                   "frames": st, "track": mkv_track(name), "decoded_as": layout_of(name),
                   "speakers": speaker_check(got, cues), "spdif": spdif_roundtrip(name, work)})

    # 4 to 6: the film excerpt.
    for clip, dep_kbps, dep_af, label, notes in [
        (4, 640, DEP_22, "1024 + 640 kbps", ["Expected in the Sonos app: Dolby Digital Plus 7.1",
                                             "1.66 Mbit/s, under Blu-ray's 1.7 Mbit/s cap."]),
        (5, 1024, DEP_22, "1024 + 1024 kbps", ["Expected in the Sonos app: Dolby Digital Plus 7.1",
                                               "2.05 Mbit/s, over Blu-ray's cap: does the Arc mind?"]),
        (6, 640, DEP_31, "1024 + 640 kbps, Dolby's layout", ["Expected in the Sonos app: Dolby Digital Plus 7.1",
                                                            "Clip 4 with the extra channels coded like the disc of clip 1."]),
    ]:
        tag = f"film{clip}"
        core, dep, ec3 = (os.path.join(work, f"{tag}.{s}") for s in ("core.ec3", "dep.ec3", "ec3"))
        if clip == 4 or clip == 5:
            encode(film51, None, 1024, core, False)
        else:
            core = os.path.join(work, "film4.core.ec3")
        encode(film71, dep_af, dep_kbps, dep, True)
        st = interleave(core, dep, ec3)
        pic = os.path.join(work, f"{clip}.mkv")
        plain_picture(pic, clip, f"DD+ 7.1 at {label}, film excerpt",
                      "From the DTS-HD MA 7.1 film excerpt.", seconds,
                      notes + ["Listen: rear speakers playing? Clicks, gaps, dropouts?"])
        short = {4: "1024+640", 5: "1024+1024", 6: "1024+640_dolby_layout"}[clip]
        name = os.path.join(clips, f"eac371_{clip}_DDplus71_{short}_film.mkv")
        mux(pic, ec3, name, f"DD+ 7.1 check, clip {clip}: DD+ 7.1 {label}", f"DD+ 7.1 ({label})")
        got = pcm(["-i", name, "-map", "0:a:0"], 8)
        core_only = pcm(["-f", "eac3", "-i", core], 6)
        report.append({"clip": clip, "file": os.path.basename(name),
                       "what": f"DD+ 7.1 {label} from the DTS-HD MA excerpt", "frames": st,
                       "track": mkv_track(name), "decoded_as": layout_of(name),
                       "snr_7.1": compare(ref71, got, L71), "snr_core_5.1": compare(ref51, core_only, L51),
                       "spdif": spdif_roundtrip(name, work)})

    report.insert(0, {"core_downmix": downmix})
    with open(os.path.join(out, "checks.json"), "w") as f:
        json.dump(report, f, indent=1)
    print(json.dumps(report, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
