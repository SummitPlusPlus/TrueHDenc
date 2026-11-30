#!/usr/bin/env python3
"""Deterministic multichannel test-sample generator.

Writes integer PCM WAV files (WAVE_FORMAT_EXTENSIBLE with the correct
dwChannelMask, channels in FFmpeg/WAV native order) plus a manifest.json that
records every parameter and the MD5 of each channel's samples. Same arguments,
same bytes: every random signal is seeded from the case name.

Usage:
  gen_samples.py OUTDIR [--set core|rates|lengths|long|all] [--list]

Sets:
  core     every layout x 16/24-bit x 48 kHz x every signal (3 s)
  rates    5.1 and 7.1 x every sample rate x noise/ident/sweep (3 s)
  lengths  7.1 and 5.1 x awkward lengths (shorter than an access unit,
           exact multiples, odd tails, several restart intervals)
  long     7.1 channel-identification and noise, 24-bit 48 kHz, 5 minutes
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import struct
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
    "6.1":       ("6.1",       0x70F, ["FL", "FR", "FC", "LFE", "BC", "SL", "SR"]),
    "7.0":       ("7.0",       0x637, ["FL", "FR", "FC", "BL", "BR", "SL", "SR"]),
    "7.1":       ("7.1",       0x63F, ["FL", "FR", "FC", "LFE", "BL", "BR", "SL", "SR"]),
}

# Channel identification tones (Hz); LFE gets a low tone.
IDENT_FREQ = {"FL": 440.0, "FR": 554.37, "FC": 659.25, "LFE": 50.0, "BL": 783.99, "BR": 880.0,
              "SL": 987.77, "SR": 1174.66, "BC": 1318.51}

SIGNALS = ["silence", "lsb", "white", "pink", "square", "dc", "impulse", "sweep", "correlated", "tones", "ident"]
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
    if which in ("lengths", "all"):
        for lay in ("5.1", "7.1"):
            au = au_samples(48000)
            for frames in (1, 17, au - 1, au, au + 1, au * 16, au * 16 + 13, 48000 * 2 + 13, au * 16 * 5):
                yield dict(layout=lay, bits=24, rate=48000, signal="white", frames=frames, set="lengths")
    if which in ("long", "all"):
        for sig in ("ident", "pink"):
            yield dict(layout="7.1", bits=24, rate=48000, signal=sig, seconds=300.0, set="long")


def case_name(c: dict) -> str:
    length = f"{c['frames']}f" if "frames" in c else f"{c['seconds']:g}s"
    return f"{c['set']}_{c['layout']}_{c['bits']}b_{c['rate']}_{c['signal']}_{length}"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("outdir")
    ap.add_argument("--set", default="core", choices=["core", "rates", "lengths", "long", "all"])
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
