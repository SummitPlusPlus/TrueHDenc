#!/usr/bin/env python3
"""Deterministic multichannel test-sample generator.

Writes integer PCM WAV files (WAVE_FORMAT_EXTENSIBLE with the correct
dwChannelMask, channels in FFmpeg/WAV native order) plus a manifest.json that
records every parameter and the MD5 of each channel's samples. Same arguments,
same bytes: every random signal is seeded from the case name.

Usage:
  gen_samples.py OUTDIR [--set core|rates|lengths|long|stress|real|layouts|all] [--list]

Sets:
  core     every layout x 16/24-bit x 48 kHz x every signal (3 s)
  rates    5.1 and 7.1 x every sample rate x noise/ident/sweep (3 s); every
           other layout x every rate it exists at x ident (1 s)
  lengths  7.1 and 5.1 x awkward lengths (shorter than an access unit,
           exact multiples, odd tails, several restart intervals)
  long     7.1 channel-identification and noise, 24-bit 48 kHz, 5 minutes
  layouts  every layout but mono, stereo, 5.1 and 7.1 at 16-bit 44.1 kHz,
           24-bit 48 and 96 kHz (1 s), and 7.1(wide-side), which our encoder
           must refuse
  stress   every layout our encoder writes: every channel at full scale and in phase
           (square, sine, noise), digital silence, silence then a full-scale
           burst, 16-bit audio in a 24-bit track, in-phase full-scale noise
           with 16 and with 23 bits (a fold then needs the output shift);
           mono and stereo at lengths
           that are not a whole number of access units, and at every sample
           rate
  real     the PCM of real discs, decoded by FFmpeg from tests/reference/:
           Dolby's TrueHD 7.1, DTS-HD MA 7.1 and the DTS:X clip's 7.1 bed,
           and cuts of them in every other layout
           (needs $FFMPEG, default build/ffmpeg-linux/install/bin/ffmpeg)
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import struct
import subprocess
import sys

import numpy as np

# name -> (FFmpeg layout name, WAV channel mask, channel labels in order)
LAYOUTS = {
    "mono":      ("mono",      0x004, ["FC"]),
    "stereo":    ("stereo",    0x003, ["FL", "FR"]),
    "2.1":       ("2.1",       0x00B, ["FL", "FR", "LFE"]),
    "3.0":       ("3.0",       0x007, ["FL", "FR", "FC"]),
    "3.1":       ("3.1",       0x00F, ["FL", "FR", "FC", "LFE"]),
    "4.0":       ("4.0",       0x107, ["FL", "FR", "FC", "BC"]),
    "4.1":       ("4.1",       0x10F, ["FL", "FR", "FC", "LFE", "BC"]),
    "5.0":       ("5.0(side)", 0x607, ["FL", "FR", "FC", "SL", "SR"]),
    "5.1":       ("5.1(side)", 0x60F, ["FL", "FR", "FC", "LFE", "SL", "SR"]),
    "quad":      ("quad(side)", 0x603, ["FL", "FR", "SL", "SR"]),
    "quad+lfe":  ("quad(side)+LFE", 0x60B, ["FL", "FR", "LFE", "SL", "SR"]),
    "6.0":       ("6.0",       0x707, ["FL", "FR", "FC", "BC", "SL", "SR"]),
    "6.1":       ("6.1",       0x70F, ["FL", "FR", "FC", "LFE", "BC", "SL", "SR"]),
    "7.0":       ("7.0",       0x637, ["FL", "FR", "FC", "BL", "BR", "SL", "SR"]),
    "7.1":       ("7.1",       0x63F, ["FL", "FR", "FC", "LFE", "BL", "BR", "SL", "SR"]),
    # Not a layout TrueHD's channel tables give a downmix for in our encoder:
    # it must be refused with a message (encoder step 7).
    "7.1(wide)": ("7.1(wide-side)", 0x6CF, ["FL", "FR", "FC", "LFE", "FLC", "FRC", "SL", "SR"]),
}

# Channel identification tones (Hz); LFE gets a low tone.
IDENT_FREQ = {"FL": 440.0, "FR": 554.37, "FC": 659.25, "LFE": 50.0, "BL": 783.99, "BR": 880.0,
              "FLC": 493.88, "FRC": 587.33,
              "SL": 987.77, "SR": 1174.66, "BC": 1318.51}

SIGNALS = ["silence", "lsb", "white", "pink", "square", "dc", "impulse", "sweep", "correlated", "tones", "ident"]
STRESS_SIGNALS = ["inphase_square", "inphase_sine", "inphase_noise", "silence", "silence_burst", "16in24",
                  "inphase_16in24", "inphase_23in24"]

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# Real audio: (case label, reference clip, layout). FFmpeg decodes the clip;
# the WAV holds exactly the samples it returns.
REAL = [("dolby-truehd", "sample_7.1_TrueHD.mka", "7.1"),
        ("dts-hd-ma", "sample_7.1_DTS-HD-MA.mka", "7.1"),
        ("dtsx-bed", "sample_7.1_DTS-HD-MA_DTS-X.mka", "7.1")]
# Real audio for mono and stereo (encoder step 2): channels picked from the
# 7.1 clips by index in FFmpeg's order (0 FL, 1 FR, 2 FC), and Dolby's own
# stereo downmix, the 2ch presentation of its TrueHD stream.
REAL_PICKS = [("dolby-truehd-lr", "sample_7.1_TrueHD.mka", "stereo", (0, 1)),
              ("dts-hd-ma-lr", "sample_7.1_DTS-HD-MA.mka", "stereo", (0, 1)),
              ("dtsx-bed-lr", "sample_7.1_DTS-HD-MA_DTS-X.mka", "stereo", (0, 1)),
              ("dolby-truehd-2ch", "sample_7.1_TrueHD.mka", "stereo", "downmix"),
              ("dolby-truehd-c", "sample_7.1_TrueHD.mka", "mono", (2,)),
              ("dts-hd-ma-c", "sample_7.1_DTS-HD-MA.mka", "mono", (2,)),
              ("dtsx-bed-c", "sample_7.1_DTS-HD-MA_DTS-X.mka", "mono", (2,)),
              # Real audio for 5.1 (encoder step 3): the front, centre, LFE and
              # side channels of the 7.1 clips (FFmpeg's 7.1 order ends BL BR
              # SL SR), and Dolby's own 5.1 downmix, the 6ch presentation of
              # its TrueHD stream.
              ("dolby-truehd-51", "sample_7.1_TrueHD.mka", "5.1", (0, 1, 2, 3, 6, 7)),
              ("dts-hd-ma-51", "sample_7.1_DTS-HD-MA.mka", "5.1", (0, 1, 2, 3, 6, 7)),
              ("dtsx-bed-51", "sample_7.1_DTS-HD-MA_DTS-X.mka", "5.1", (0, 1, 2, 3, 6, 7)),
              ("dolby-truehd-6ch", "sample_7.1_TrueHD.mka", "5.1", "downmix6"),
              # Real audio for the other layouts (encoder step 7), from the
              # DTS-HD MA clip in FFmpeg's 7.1 order (FL FR FC LFE BL BR SL
              # SR). No clip has a back centre: the left back channel stands
              # in for it.
              ("dts-hd-ma-21", "sample_7.1_DTS-HD-MA.mka", "2.1", (0, 1, 3)),
              ("dts-hd-ma-30", "sample_7.1_DTS-HD-MA.mka", "3.0", (0, 1, 2)),
              ("dts-hd-ma-31", "sample_7.1_DTS-HD-MA.mka", "3.1", (0, 1, 2, 3)),
              ("dts-hd-ma-40", "sample_7.1_DTS-HD-MA.mka", "4.0", (0, 1, 2, 4)),
              ("dts-hd-ma-41", "sample_7.1_DTS-HD-MA.mka", "4.1", (0, 1, 2, 3, 4)),
              ("dts-hd-ma-quad", "sample_7.1_DTS-HD-MA.mka", "quad", (0, 1, 6, 7)),
              ("dts-hd-ma-quadlfe", "sample_7.1_DTS-HD-MA.mka", "quad+lfe", (0, 1, 3, 6, 7)),
              ("dts-hd-ma-50", "sample_7.1_DTS-HD-MA.mka", "5.0", (0, 1, 2, 6, 7)),
              ("dts-hd-ma-60", "sample_7.1_DTS-HD-MA.mka", "6.0", (0, 1, 2, 4, 6, 7)),
              ("dts-hd-ma-61", "sample_7.1_DTS-HD-MA.mka", "6.1", (0, 1, 2, 3, 4, 6, 7)),
              ("dts-hd-ma-70", "sample_7.1_DTS-HD-MA.mka", "7.0", (0, 1, 2, 4, 5, 6, 7)),
              ("dtsx-bed-61", "sample_7.1_DTS-HD-MA_DTS-X.mka", "6.1", (0, 1, 2, 3, 4, 6, 7))]
# Layouts our encoder writes (encoder step 7) besides mono, stereo, 5.1 and
# 7.1, and one it must refuse.
NEW_LAYOUTS = ["2.1", "3.0", "3.1", "4.0", "4.1", "quad", "quad+lfe", "5.0", "6.0", "6.1", "7.0"]
RATES = [44100, 48000, 88200, 96000, 176400, 192000]


def seed_for(name: str) -> int:
    return int.from_bytes(hashlib.sha256(name.encode()).digest()[:8], "little")


def full_scale(bits: int) -> tuple[int, int]:
    return -(1 << (bits - 1)), (1 << (bits - 1)) - 1


def signal(kind: str, labels: list[str], n: int, rate: int, bits: int, rng: np.random.Generator) -> np.ndarray:
    """Return int64 array (n, channels) inside the bits-wide integer range."""
    ch = len(labels)
    lo, hi = full_scale(bits)
    t = np.arange(n) / rate
    out = np.zeros((n, ch), dtype=np.float64)
    if kind == "silence":
        return np.zeros((n, ch), dtype=np.int64)
    if kind == "lsb":
        return rng.integers(-1, 2, size=(n, ch), dtype=np.int64)
    if kind == "white":
        return rng.integers(lo, hi + 1, size=(n, ch), dtype=np.int64)
    if kind == "inphase_square":
        # Every channel the same full-scale 100 Hz square: the worst case for
        # folds, which add channels up.
        sq = np.where(np.sin(2 * np.pi * 100.0 * t) >= 0, hi, lo).astype(np.int64)
        return np.repeat(sq[:, None], ch, axis=1)
    if kind == "inphase_sine":
        sn = np.clip(np.round(np.sin(2 * np.pi * 997.0 * t) * hi), lo, hi).astype(np.int64)
        return np.repeat(sn[:, None], ch, axis=1)
    if kind == "inphase_noise":
        mono = rng.integers(lo, hi + 1, size=n, dtype=np.int64)
        return np.repeat(mono[:, None], ch, axis=1)
    if kind in ("inphase_16in24", "inphase_23in24"):
        # The same full-scale noise in every channel with 8 low bits, or 1,
        # always zero: a fold then makes room with the output shift alone
        # (16-bit), or with one bit of shift and one bypassed LSB (23-bit).
        if bits != 24:
            raise ValueError(f"{kind} needs a 24-bit track")
        spare = 8 if kind == "inphase_16in24" else 1
        mono = rng.integers(lo >> spare, (hi >> spare) + 1, size=n, dtype=np.int64) << spare
        return np.repeat(mono[:, None], ch, axis=1)
    if kind == "silence_burst":
        # Digital silence for two thirds, then full-scale noise: restart
        # headers written in silence must still allow the burst.
        x = np.zeros((n, ch), dtype=np.int64)
        k = n * 2 // 3
        x[k:] = rng.integers(lo, hi + 1, size=(n - k, ch), dtype=np.int64)
        return x
    if kind == "16in24":
        # 16-bit audio in a 24-bit track: the low 8 bits are always zero.
        if bits != 24:
            raise ValueError("16in24 needs a 24-bit track")
        return signal("pink", labels, n, rate, 16, rng) << 8
    if kind == "correlated":
        mono = rng.integers(lo // 2, hi // 2 + 1, size=n, dtype=np.int64)
        return np.repeat(mono[:, None], ch, axis=1)
    if kind == "dc":
        levels = np.linspace(lo, hi, ch + 2)[1:-1] if ch > 2 else np.array([hi, lo][:ch])
        return np.tile(np.round(levels).astype(np.int64), (n, 1))
    if kind == "impulse":
        x = np.zeros((n, ch), dtype=np.int64)
        for c in range(ch):
            pos = np.arange(c * 997 % max(n, 1), n, 4801)
            x[pos, c] = hi if c % 2 == 0 else lo
        return x
    if kind == "pink":
        for c in range(ch):
            w = rng.standard_normal(n)
            spec = np.fft.rfft(w)
            f = np.fft.rfftfreq(n, 1 / rate)
            f[0] = f[1] if n > 1 else 1.0
            p = np.fft.irfft(spec / np.sqrt(f), n)
            peak = np.max(np.abs(p)) or 1.0
            out[:, c] = p / peak * 0.5  # -6 dBFS peak
    elif kind == "square":
        for c in range(ch):
            f = 100.0 * (c + 1)
            out[:, c] = np.where(np.sin(2 * np.pi * f * t) >= 0, 1.0, -1.0)
        x = np.where(out > 0, hi, lo).astype(np.int64)
        return x
    elif kind == "sweep":
        f0, f1 = 20.0, 0.45 * rate
        dur = max(n / rate, 1e-9)
        k = np.log(f1 / f0)
        phase = 2 * np.pi * f0 * dur / k * (np.exp(t / dur * k) - 1)
        for c in range(ch):
            out[:, c] = 0.891 * np.sin(phase + c * np.pi / 7)  # -1 dBFS
    elif kind == "ident":
        # Speaker test: one slot per channel in order (1.5 s, shortened so a
        # short file still visits every channel); in its slot channel k plays
        # k+1 beeps of its own tone, -12 dBFS.
        slot = max(1, min(int(1.5 * rate), n // ch))
        period = max(1, min(int(0.25 * rate), slot // (ch + 1)))
        on = max(2, int(period * 0.6))
        for c, lab in enumerate(labels):
            tone = 0.25 * np.sin(2 * np.pi * IDENT_FREQ[lab] * t)
            env = np.zeros(n)
            cycle = slot * ch
            for start in range(c * slot, n, cycle):
                for b in range(c + 1):
                    s = start + b * period
                    if s >= n or b * period >= slot:
                        break
                    ramp = max(1, min(on // 2, int(0.005 * rate)))
                    e = np.ones(on)
                    e[:ramp] = np.linspace(0, 1, ramp)
                    e[-ramp:] = np.linspace(1, 0, ramp)
                    seg = env[s: s + on]
                    seg[:] = e[: len(seg)]
            out[:, c] = tone * env
    elif kind == "tones":
        # Every channel at once, each on its own frequency, -12 dBFS.
        for c, lab in enumerate(labels):
            out[:, c] = 0.25 * np.sin(2 * np.pi * IDENT_FREQ[lab] * t)
    else:
        raise ValueError(kind)
    return np.clip(np.round(out * hi), lo, hi).astype(np.int64)


def write_wav(path: str, x: np.ndarray, rate: int, bits: int, mask: int) -> None:
    n, ch = x.shape
    block = ch * bits // 8
    if bits == 16:
        data = x.astype("<i2").tobytes()
    elif bits == 24:
        v = x.astype("<i4").reshape(-1)
        b = v.view(np.uint8).reshape(-1, 4)[:, :3]
        data = b.tobytes()
    else:
        raise ValueError(bits)
    sub = struct.pack("<HHIIHHHHIH14s", 0xFFFE, ch, rate, rate * block, block, bits, 22, bits, mask,
                      1, b"\x00\x00\x00\x00\x10\x00\x80\x00\x00\xaa\x00\x38\x9b\x71")
    with open(path, "wb") as f:
        f.write(b"RIFF" + struct.pack("<I", 4 + 8 + len(sub) + 8 + len(data) + (len(data) & 1)) + b"WAVE")
        f.write(b"fmt " + struct.pack("<I", len(sub)) + sub)
        f.write(b"data" + struct.pack("<I", len(data)) + data)
        if len(data) & 1:
            f.write(b"\x00")


def channel_md5(x: np.ndarray) -> list[str]:
    return [hashlib.md5(x[:, c].astype("<i4").tobytes()).hexdigest() for c in range(x.shape[1])]


def au_samples(rate: int) -> int:
    return 40 * (rate // 44100 if rate % 44100 == 0 else rate // 48000)


def cases(which: str):
    if which in ("core", "all"):
        for lay in LAYOUTS:
            for bits in (16, 24):
                for sig in SIGNALS:
                    yield dict(layout=lay, bits=bits, rate=48000, signal=sig, seconds=3.0, set="core")
    if which in ("rates", "all"):
        for lay in ("5.1", "7.1"):
            for rate in RATES:
                for sig in ("white", "ident", "sweep"):
                    yield dict(layout=lay, bits=24, rate=rate, signal=sig, seconds=3.0, set="rates")
    if which in ("layouts", "all"):
        # Every layout at a CD-like, the film and a high rate, 16 and 24 bits,
        # with the channel identification tones, noise and a sweep; and the
        # layout that has to be refused.
        for lay in NEW_LAYOUTS + ["7.1(wide)"]:
            for bits, rate, sig in ((16, 44100, "ident"), (24, 48000, "white"), (24, 96000, "sweep"),
                                    (24, 48000, "correlated")):
                yield dict(layout=lay, bits=bits, rate=rate, signal=sig, seconds=1.0, set="layouts")
    if which in ("rates", "all"):
        for lay in NEW_LAYOUTS:
            for rate in RATES:
                if len(LAYOUTS[lay][2]) > 6 and rate > 96000:
                    continue
                yield dict(layout=lay, bits=24, rate=rate, signal="ident", seconds=1.0, set="rates")
    if which in ("lengths", "all"):
        for lay in ("5.1", "7.1"):
            au = au_samples(48000)
            for frames in (1, 17, au - 1, au, au + 1, au * 16, au * 16 + 13, 48000 * 2 + 13, au * 16 * 5):
                yield dict(layout=lay, bits=24, rate=48000, signal="white", frames=frames, set="lengths")
    if which in ("stress", "all"):
        for lay in ["mono", "stereo", "5.1", "7.1"] + NEW_LAYOUTS:
            for sig in STRESS_SIGNALS:
                yield dict(layout=lay, bits=24, rate=48000, signal=sig, seconds=3.0, set="stress")
        au = au_samples(48000)
        for lay in ("mono", "stereo"):
            for frames in (1, au - 1, au + 1, au * 128 + 7):
                yield dict(layout=lay, bits=24, rate=48000, signal="white", frames=frames, set="stress")
            # Every other sample rate (the "rates" set covers 5.1 and 7.1 only).
            for rate in RATES:
                if rate != 48000:
                    yield dict(layout=lay, bits=24, rate=rate, signal="white", seconds=1.0, set="stress")
    # The disc clips are not in the repository (scripts/get-reference-clips.sh
    # copies them in). With DTS2TRUEHD_NO_CLIPS=1 (CI), "all" leaves the real
    # set out without them.
    have_clips = os.path.exists(os.path.join(ROOT, "tests", "reference", REAL[0][1]))
    if which == "real" and not have_clips:
        sys.exit("tests/reference/ has no disc clips: run scripts/get-reference-clips.sh")
    if which == "all" and not have_clips:
        if os.environ.get("DTS2TRUEHD_NO_CLIPS") != "1":
            sys.exit("tests/reference/ has no disc clips: run scripts/get-reference-clips.sh, "
                     "or set DTS2TRUEHD_NO_CLIPS=1 to leave the real set out")
        print("no disc clips in tests/reference/: the real set is left out", file=sys.stderr)
    if which == "real" or (which == "all" and have_clips):
        for label, clip, lay in REAL:
            yield dict(layout=lay, bits=24, rate=48000, signal=label, clip=clip, set="real")
        for label, clip, lay, pick in REAL_PICKS:
            yield dict(layout=lay, bits=24, rate=48000, signal=label, clip=clip, pick=pick, set="real")
    if which in ("long", "all"):
        for sig in ("ident", "pink"):
            yield dict(layout="7.1", bits=24, rate=48000, signal=sig, seconds=300.0, set="long")


def decode_clip(clip: str, channels: int, pick=None) -> tuple[np.ndarray, int]:
    """Decode a reference clip with FFmpeg to int64 (n, ch) 24-bit samples.

    `pick` selects channels of a 7.1 clip by index, or is "downmix" for the
    stereo presentation a TrueHD stream carries, "downmix6" for its 5.1 one.
    """
    ff = os.environ.get("FFMPEG", os.path.join(ROOT, "build/ffmpeg-linux/install/bin/ffmpeg"))
    path = os.path.join(ROOT, "tests", "reference", clip)
    pre = {"downmix": ["-downmix", "stereo"], "downmix6": ["-downmix", "5.1(side)"]}.get(pick, []) \
        if isinstance(pick, str) else []
    decoded = 8 if isinstance(pick, tuple) else channels
    out = subprocess.run([ff, "-v", "error", *pre, "-i", path, "-map", "0:a:0", "-c:a", "pcm_s32le", "-f", "s32le",
                          "-"], stdout=subprocess.PIPE, check=True).stdout
    x = np.frombuffer(out, "<i4").astype(np.int64)
    x = x[: len(x) // decoded * decoded].reshape(-1, decoded)
    if isinstance(pick, tuple):
        x = x[:, list(pick)]
    if np.any(x & 0xFF):
        raise ValueError(f"{clip}: decoded samples are wider than 24 bits")
    return x >> 8, 48000


def case_name(c: dict) -> str:
    if c["set"] == "real":
        return f"real_{c['layout']}_{c['bits']}b_{c['rate']}_{c['signal']}"
    length = f"{c['frames']}f" if "frames" in c else f"{c['seconds']:g}s"
    return f"{c['set']}_{c['layout']}_{c['bits']}b_{c['rate']}_{c['signal']}_{length}"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("outdir")
    ap.add_argument("--set", default="core", choices=["core", "rates", "lengths", "long", "stress", "real", "layouts", "all"])
    ap.add_argument("--list", action="store_true")
    a = ap.parse_args()
    os.makedirs(a.outdir, exist_ok=True)
    manifest_path = os.path.join(a.outdir, "manifest.json")
    manifest = {}
    if os.path.exists(manifest_path):
        with open(manifest_path) as f:
            manifest = json.load(f)
    for c in cases(a.set):
        name = case_name(c)
        if a.list:
            print(name)
            continue
        ff_layout, mask, labels = LAYOUTS[c["layout"]]
        if c["set"] == "real":
            pick = c.get("pick")
            x, _ = decode_clip(c["clip"], len(labels), tuple(pick) if isinstance(pick, (list, tuple)) else pick)
            n = x.shape[0]
        else:
            n = c.get("frames") or int(round(c["seconds"] * c["rate"]))
            rng = np.random.default_rng(seed_for(name))
            x = signal(c["signal"], labels, n, c["rate"], c["bits"], rng)
        path = os.path.join(a.outdir, name + ".wav")
        write_wav(path, x, c["rate"], c["bits"], mask)
        manifest[name] = {**c, "file": name + ".wav", "frames": n, "channels": len(labels),
                          "ffmpeg_layout": ff_layout, "channel_mask": hex(mask), "labels": labels,
                          "md5_per_channel": channel_md5(x)}
        print(name, file=sys.stderr)
    if not a.list:
        with open(manifest_path, "w") as f:
            json.dump(manifest, f, indent=1, sort_keys=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
