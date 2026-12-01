#!/usr/bin/env python3
"""Encoder-neutral TrueHD analysis harness.

For every sample in a manifest (written by gen_samples.py) and every encoder
selected, it:

  1. encodes the WAV to a raw TrueHD stream (.thd)
  2. inspects the stream with tools/thd_inspect.py (structure, checksums,
     parity, CRCs, substreams, restart headers, matrices)
  3. decodes the widest presentation with every available decoder
     (FFmpeg at the pinned commit, and truehdd if installed) and compares it
     with the source sample-exactly, per channel; on a mismatch it reports the
     first differing sample and whether channels were merely reordered
  4. decodes the 6ch and 2ch presentations with FFmpeg's `downmix` option and
     classifies them: absent, the source's raw channels ("not a downmix"),
     or a real fold (with its correlation to an ITU-R BS.775 downmix, and
     for 5.1 its distance from the downmix our own encoder documents)
  5. remuxes the stream into Matroska and checks ffprobe's codec/channels/layout
  6. records size, ratio to raw PCM and to FLAC -8, and encode time
  7. runs the strict checker tools/thdcheck and records its verdict and rules
  8. decodes every presentation the stream carries (2ch, 6ch, 8ch) with
     FFmpeg, truehdd, thdcheck and, if built, hz-mlp's test-tree decoder, and
     checks that they all return the same PCM in the same channel order
  9. runs `truehdd verify` and packs the stream into MAT with FFmpeg's spdif
     muxer, recording every warning

Steps 1-6 are phase 1's harness and give the same verdict column as before
(`--baseline` compares it with an earlier results.json[.gz]); steps 7-9 are
the checks added in step 0 of docs/ENCODER-PLAN.md.

Results go to OUT/results.json and OUT/report.md.

Usage:
  harness.py SAMPLES_DIR OUT_DIR [--encoder thdenc,ffmpeg,harlettizer,subwoofa]
             [--filter SUBSTRING] [--keep] [--jobs N] [--baseline RESULTS]
  harness.py --check-stream FILE.thd OUT_DIR   (checks 7-9 on an existing stream)

Tools are found through environment variables (defaults in brackets):
  FFMPEG / FFPROBE        [build/ffmpeg-linux/install/bin/ffmpeg|ffprobe]
  HARLETTIZER_XTASK       harlettizer's `xtask` binary
  SUBWOOFA                subwoofa's CLI binary
  TRUEHDD                 truehdd decoder binary (optional second decoder)
  THDENC                  [target/release/thdenc]  our encoder
  THDCHECK                [tools/thdcheck/target/release/thdcheck]
  HZMLP_DECODE            hz-mlp's test-tree decoder (scripts/build-candidates.sh)
"""
from __future__ import annotations

import argparse
import concurrent.futures
import gzip
import hashlib
import json
import os
import shutil
import subprocess
import sys
import time

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(HERE, "tools"))
import thd_inspect  # noqa: E402

FFMPEG = os.environ.get("FFMPEG", os.path.join(ROOT, "build/ffmpeg-linux/install/bin/ffmpeg"))
FFPROBE = os.environ.get("FFPROBE", os.path.join(ROOT, "build/ffmpeg-linux/install/bin/ffprobe"))
XTASK = os.environ.get("HARLETTIZER_XTASK", "")
SUBWOOFA = os.environ.get("SUBWOOFA", "")
TRUEHDD = os.environ.get("TRUEHDD", shutil.which("truehdd") or "")
THDENC = os.environ.get("THDENC", os.path.join(ROOT, "target/release/thdenc"))
THDCHECK = os.environ.get("THDCHECK", os.path.join(ROOT, "tools/thdcheck/target/release/thdcheck"))
HZMLP_DECODE = os.environ.get("HZMLP_DECODE", "")

# subwoofa layout names for our layouts (see its docs/USAGE.md); None = not offered
# (`subwoofa layouts`); it maps a multichannel WAV by its channel mask.
SUBWOOFA_LAYOUT = {"mono": "1.0", "stereo": "2.0", "2.1": "2.1", "3.0": "3.0", "3.1": "3.1",
                   "4.0": "4.0-lcrs", "4.1": "4.1-lcrs", "5.0": "5.0", "5.1": "5.1",
                   "6.1": "6.1-discrete", "7.0": "7.0-side-rear", "7.1": "7.1-side-rear"}


def run(cmd: list[str], timeout: int = 1800) -> tuple[int, str, float]:
    t0 = time.monotonic()
    p = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=timeout)
    return p.returncode, p.stdout.decode("utf-8", "replace"), time.monotonic() - t0


# ------------------------------------------------------------------ encoders


def enc_ffmpeg(case: dict, wav: str, out: str) -> list[str]:
    fmt = "s32p" if case["bits"] == 24 else "s16p"
    # No explicit output layout: if the encoder cannot take the input layout,
    # FFmpeg silently converts it, and the harness must catch that.
    return [FFMPEG, "-hide_banner", "-y", "-v", "error", "-i", wav, "-c:a", "truehd", "-strict", "-2",
            "-sample_fmt", fmt, "-f", "truehd", out]


def enc_harlettizer(case: dict, wav: str, out: str) -> list[str]:
    return [XTASK, "mlp", wav, "--out", out, "--no-verify"]


def enc_harlettizer_pres(case: dict, wav: str, out: str) -> list[str]:
    return [XTASK, "mlp", wav, "--out", out, "--no-verify", "--presentation"]


def enc_subwoofa(case: dict, wav: str, out: str) -> list[str] | None:
    lay = SUBWOOFA_LAYOUT.get(case["layout"])
    if lay is None:
        return None
    return [SUBWOOFA, "encode", "--stream", "truehd", "--dest", "generic", "--layout", lay,
            "--sample-rate", str(case["rate"]), "--channel-order", "mask", "--auto-import", wav,
            "--engine", "native", "-o", out]


def enc_thdenc(case: dict, wav: str, out: str) -> list[str]:
    return [THDENC, wav, "-o", out]


ENCODERS = {
    "thdenc": (enc_thdenc, lambda: os.path.exists(THDENC)),
    "ffmpeg": (enc_ffmpeg, lambda: os.path.exists(FFMPEG)),
    "harlettizer": (enc_harlettizer, lambda: bool(XTASK) and os.path.exists(XTASK)),
    "harlettizer-pres": (enc_harlettizer_pres, lambda: bool(XTASK) and os.path.exists(XTASK)),
    "subwoofa": (enc_subwoofa, lambda: bool(SUBWOOFA) and os.path.exists(SUBWOOFA)),
}

# ------------------------------------------------------------------ PCM helpers


def read_wav_int(path: str, case: dict) -> np.ndarray:
    """Source samples as int64 (n, ch), straight from our own WAV layout."""
    with open(path, "rb") as f:
        data = f.read()
    i = data.index(b"data") + 8
    raw = data[i: i + int.from_bytes(data[i - 4: i], "little")]
    ch = case["channels"]
    if case["bits"] == 16:
        return np.frombuffer(raw, "<i2").astype(np.int64).reshape(-1, ch)
    b = np.frombuffer(raw, np.uint8).reshape(-1, 3)
    v = (b[:, 0].astype(np.int64) | (b[:, 1].astype(np.int64) << 8) | (b[:, 2].astype(np.int64) << 16))
    v = np.where(v >= 1 << 23, v - (1 << 24), v)
    return v.reshape(-1, ch)


def ffmpeg_decode(thd: str, bits: int, downmix: str | None = None) -> tuple[np.ndarray | None, int, str, str]:
    """Decode with FFmpeg to int64 (n, ch) at the source bit depth. Returns (pcm, channels, layout, log)."""
    probe = [FFPROBE, "-v", "error"] + (["-downmix", downmix] if downmix else []) + [
        "-show_entries", "stream=channels,channel_layout", "-of", "json", thd]
    rc, out, _ = run(probe)
    try:
        st = json.loads(out)["streams"][0]
        chans, layout = int(st["channels"]), st.get("channel_layout", "?")
    except Exception:
        return None, 0, "?", out
    cmd = [FFMPEG, "-hide_banner", "-v", "verbose"] + (["-downmix", downmix] if downmix else []) + [
        "-i", thd, "-c:a", "pcm_s32le", "-f", "s32le", "-"]
    p = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=1800)
    log = p.stderr.decode("utf-8", "replace")
    if p.returncode != 0:
        return None, chans, layout, log
    pcm = np.frombuffer(p.stdout, "<i4").astype(np.int64)
    pcm = pcm[: len(pcm) // chans * chans].reshape(-1, chans) >> (32 - bits)
    return pcm, chans, layout, log


def decoder_complaints(log: str) -> list[str]:
    keys = ("error", "failed", "mismatch", "invalid", "corrupt", "lossless check", "checksum", "parity",
            "patch welcome", "not implemented", "skipping")
    out = []
    for line in log.splitlines():
        low = line.lower()
        if any(k in low for k in keys) and "discarding stream metadata" not in low \
                and " 0 decode errors" not in low:
            out.append(line.strip())
    return out[:20]


def compare(src: np.ndarray, dec: np.ndarray | None) -> dict:
    if dec is None:
        return {"ok": False, "why": "decode failed"}
    r: dict = {"src_frames": int(src.shape[0]), "dec_frames": int(dec.shape[0]),
               "src_channels": int(src.shape[1]), "dec_channels": int(dec.shape[1])}
    if dec.shape[1] != src.shape[1]:
        r.update(ok=False, why=f"channel count {dec.shape[1]} != {src.shape[1]}")
        return r
    n = min(src.shape[0], dec.shape[0])
    if dec.shape[0] != src.shape[0]:
        r["length_mismatch"] = int(dec.shape[0] - src.shape[0])
    diff = src[:n] != dec[:n]
    if not diff.any() and dec.shape[0] == src.shape[0]:
        r["ok"] = True
        return r
    r["ok"] = False
    if diff.any():
        idx = np.argwhere(diff)[0]
        r["first_mismatch"] = {"frame": int(idx[0]), "channel": int(idx[1]),
                               "src": int(src[idx[0], idx[1]]), "dec": int(dec[idx[0], idx[1]])}
        r["max_abs_err"] = int(np.max(np.abs(src[:n] - dec[:n])))
        r["mismatched_samples"] = int(diff.sum())
        # channel permutation check
        perm = []
        for c in range(dec.shape[1]):
            match = [s for s in range(src.shape[1]) if np.array_equal(dec[:n, c], src[:n, s])]
            perm.append(match[0] if match else None)
        if None not in perm and perm != list(range(len(perm))):
            r["channel_permutation"] = perm
    r["why"] = "samples differ" if diff.any() else "length differs"
    return r


def itu_downmix(src: np.ndarray, labels: list[str], target: str) -> np.ndarray | None:
    """Reference fold (ITU-R BS.775 style, unnormalised) for correlation only."""
    idx = {l: i for i, l in enumerate(labels)}
    s = src.astype(np.float64)
    g = 0.7071

    def ch(name):
        return s[:, idx[name]] if name in idx else 0.0
    if target == "stereo":
        sl = ch("SL") + ch("BL") if ("SL" in idx or "BL" in idx) else 0.0
        sr = ch("SR") + ch("BR") if ("SR" in idx or "BR" in idx) else 0.0
        lo = ch("FL") + g * ch("FC") + g * sl
        ro = ch("FR") + g * ch("FC") + g * sr
        return np.stack([lo * np.ones(len(s)), ro * np.ones(len(s))], 1)
    if target == "5.1" and "BL" in idx and "SL" in idx:
        out = [ch("FL"), ch("FR"), ch("FC"), ch("LFE"), ch("SL") + ch("BL"), ch("SR") + ch("BR")]
        return np.stack([o * np.ones(len(s)) for o in out], 1)
    return None


# FFmpeg's channel names of the layouts the harness asks it to decode a lower
# presentation to (`-downmix`), in its output order.
DOWNMIX_LABELS = {"stereo": ["FL", "FR"], "5.1(side)": ["FL", "FR", "FC", "LFE", "SL", "SR"],
                  "5.0(side)": ["FL", "FR", "FC", "SL", "SR"], "3.0": ["FL", "FR", "FC"],
                  "3.1": ["FL", "FR", "FC", "LFE"]}
# The middle presentation (substreams 0 and 1) of a stream of three
# substreams, by the layout of the source (encoder step 7): FFmpeg selects
# it when asked for exactly its layout.
MIDDLE = {"7.1": "5.1(side)", "6.1": "5.1(side)", "7.0": "5.0(side)", "6.0": "5.0(side)", "4.0": "3.0",
          "4.1": "3.1"}
# The layouts FFmpeg n9.1's TrueHD decoder accepts for -downmix (mlpdec.c,
# mlp_decode_init: stereo, 5.0 and 5.1; any other is dropped with "Invalid
# downmix layout" and the whole stream is decoded).
FFMPEG_DOWNMIXES = {"stereo", "5.0(side)", "5.1(side)"}
# TrueHD's channel order (Dolby 2018, Tables 7 and 10) in FFmpeg's names: the
# order truehdd writes and the assignment bits run in.
TRUEHD_ORDER = ["FL", "FR", "FC", "LFE", "SL", "SR", "TFL", "TFR", "FLC", "FRC", "BL", "BR", "BC"]


def truehd_order(labels: list[str]) -> list[int] | None:
    """Indices of the source channels in TrueHD's order, if all are known."""
    if not all(l in TRUEHD_ORDER for l in labels):
        return None
    return sorted(range(len(labels)), key=lambda i: TRUEHD_ORDER.index(labels[i]))


def classify_presentation(src: np.ndarray, labels: list[str], dec: np.ndarray | None, chans: int,
                          want: int, target: str) -> dict:
    if dec is None:
        return {"status": "decode failed"}
    if chans != want:
        return {"status": f"not present (decoder returned {chans} ch)"}
    n = min(len(src), len(dec))
    # Labels of FFmpeg's output, matched to the source by name.
    out_labels = DOWNMIX_LABELS[target]
    idx = {l: i for i, l in enumerate(labels)}
    same = [l for i, l in enumerate(out_labels) if l in idx and np.array_equal(dec[:n, i], src[:n, idx[l]])]
    # A downmix leaves the LFE out (ITU-R BS.775), so only other channels
    # left out make a presentation "not a downmix".
    dropped = [l for l in labels if l not in out_labels and not l.startswith("LFE") and np.any(src[:n, idx[l]])]
    res: dict = {"channels": chans}
    if dropped and len(same) == len([l for l in out_labels if l in idx]):
        res["status"] = "raw source channels, NOT a downmix (drops " + "+".join(dropped) + ")"
        return res
    ref = itu_downmix(src[:n], labels, target)
    res["status"] = "fold"
    if ref is not None and np.any(ref):
        cors = []
        for c in range(want):
            a, b = dec[:n, c].astype(np.float64), ref[:, c]
            if np.std(a) > 0 and np.std(b) > 0:
                cors.append(round(float(np.corrcoef(a, b)[0, 1]), 4))
        res["corr_vs_itu"] = cors
    res["peak"] = int(np.max(np.abs(dec[:n]))) if n else 0
    return res


# The downmixes our own encoder carries (encoder/thdenc/src/fold.rs), in
# FFmpeg's channel names. K = 181/256 (-3 dB) for the centre and each
# surround in a stereo downmix, KC = 23/32 (-2.87 dB) for a back centre in a
# surround or, without surrounds (4.0, 4.1), in left and right.
#   Up to six channels: Lo = G (L + K C + K Ls), Ro likewise; G the largest
#   gain at which nothing can overload, 1 for 2.1.
#   7.1, 7.0: a 5.1 or 5.0 of L/2, R/2, C/2, LFE/2, (Ls + Lrs)/2, (Rs + Rrs)/2,
#   and Lo = G (L + K C + K Ls + K Lrs).
#   6.1, 6.0: a 5.1 or 5.0 with (Ls + KC Cs)/2, and Lo = G (L + K C + K Ls + K KC Cs).
#   4.1, 4.0: a 3.1 or 3.0 of (L + KC Cs)/2, (R + KC Cs)/2, C/2, LFE/2,
#   and Lo = G (L + K C + KC Cs).
THDENC_FOLD_K, THDENC_FOLD_KC, THDENC_FOLD_A = 11584 / 16384, 11776 / 16384, 1 / 2
THDENC_FOLD_KKC = 11584 * 11776 // 16384 / 16384


def thdenc_fold_rows(names: set[str], k: float, kc: float, kkc: float) -> tuple[list, list | None]:
    """Rows (FFmpeg name, weight) of thdenc's stereo downmix before its gain,
    and of its middle downmix (before the gain A) if it has one."""
    side = {"L": ("SL", "BL"), "R": ("SR", "BR")}
    fronts, middle = [], None
    for f, (s_, b_) in (("FL", side["L"]), ("FR", side["R"])):
        row = [(f, 1.0)]
        if "FC" in names:
            row.append(("FC", k))
        if s_ in names:
            row.append((s_, k))
        if b_ in names and s_ in names:
            row.append((b_, k))
        if "BC" in names:
            row.append(("BC", kkc if s_ in names else kc))
        fronts.append(row)
    if "BC" in names or ("BL" in names and "SL" in names):
        middle = []
        for f in ("FL", "FR"):
            middle.append([(f, 1.0)] + ([("BC", kc)] if "BC" in names and "SL" not in names else []))
        for c in ("FC", "LFE"):
            if c in names:
                middle.append([(c, 1.0)])
        for s_, b_ in (side["L"], side["R"]):
            if s_ in names:
                extra = [(b_, 1.0)] if b_ in names else [("BC", kc)] if "BC" in names else []
                middle.append([(s_, 1.0)] + extra)
    return fronts, middle


def thdenc_downmix(s: np.ndarray, idx: dict, chans: int, exact: bool) -> np.ndarray | None:
    """thdenc's documented `chans`-channel downmix of `s` (float, FFmpeg channel
    labels in `idx`), or with `exact` the same downmix with the weights its
    14-bit coefficients stand for: 0.7071 for K and KC and the exact gains."""
    names = set(idx)
    if len(names) <= 2:
        return None
    k = 2 ** -0.5 if exact else THDENC_FOLD_K
    kc = 2 ** -0.5 if exact else THDENC_FOLD_KC
    kkc = 0.5 if exact else THDENC_FOLD_KKC
    fronts, middle = thdenc_fold_rows(names, k, kc, kkc)
    if chans == 2:
        rows = fronts
        total = max(sum(w for _, w in r) for r in rows)
        if total == 1.0:
            g = 1.0
        elif exact:
            g = 1 / total
        else:
            # The encoder's gain: the largest of 14 fractional bits with
            # g * (1 + sum of weights) < 1, computed with its own weights.
            u = 16384
            g = ((u * u - 1) // round(total * u)) / u
    elif middle is not None and chans == len(middle):
        rows, g = middle, THDENC_FOLD_A
    else:
        return None
    return np.stack([g * sum(w * s[:, idx[c]] for c, w in row) for row in rows], 1)


def downmix_deviation(src24: np.ndarray, labels: list[str], dec: np.ndarray | None, chans: int, want: int,
                      interval: int) -> dict:
    """How far a decoded 2ch or 6ch presentation is from thdenc's documented downmix.

    `src24` and `dec` are 24-bit values. Three figures:
      downmix_dev_lsb        largest difference from the documented downmix,
                             in 24-bit LSBs
      downmix_dev_input_lsb  the same in units of the input's own precision:
                             per restart interval (`interval` sample periods)
                             the difference is divided by 2^z, z = the zero
                             bits every input sample of the interval ends in,
                             at most 8. The encoder quantises the downmix of
                             an interval to that step.
      downmix_dev_itu_db     largest difference from the same downmix with
                             exact weights (0.7071, and the exact gains), in
                             dB re full scale: what the coefficients cost.
                             The 5.1 downmix of 7.1 has only the weight 1/2,
                             so there this is the rounding alone; in 6.x
                             and 4.x it includes KC against 0.7071.
    """
    idx = {l: i for i, l in enumerate(labels)}
    if dec is None or chans != want:
        return {}
    n = min(len(src24), len(dec))
    if n == 0:
        return {}
    s = src24[:n].astype(np.float64)
    ref = thdenc_downmix(s, idx, want, False)
    if ref is None:
        return {}
    err = np.abs(dec[:n] - ref)
    worst = 0.0
    for a in range(0, n, interval):
        bits = int(np.bitwise_or.reduce(src24[a:a + interval], axis=None))
        spare = min((bits & -bits).bit_length() - 1, 8) if bits else 0
        worst = max(worst, float(err[a:a + interval].max()) / (1 << spare))
    itu = float(np.abs(dec[:n] - thdenc_downmix(s, idx, want, True)).max())
    return {"downmix_dev_lsb": round(float(err.max()), 3), "downmix_dev_input_lsb": round(worst, 3),
            "downmix_dev_itu_db": round(20 * np.log10(max(itu, 1e-3) / (1 << 23)), 1)}


def truehdd_decode(thd: str, chans: int, bits: int, tmp: str) -> tuple[np.ndarray | None, str]:
    if not TRUEHDD:
        return None, "truehdd not installed"
    out = os.path.join(tmp, "truehdd.pcm")
    rc, log, _ = run([TRUEHDD, "decode", "--format", "pcm", "--output-path", out, thd])
    if rc != 0 or not os.path.exists(out):
        return None, log[-2000:]
    # truehdd writes 24-bit little-endian PCM in decoded (TrueHD) channel order.
    b = np.fromfile(out, np.uint8)
    b = b[: len(b) // 3 * 3].reshape(-1, 3)
    v = b[:, 0].astype(np.int64) | (b[:, 1].astype(np.int64) << 8) | (b[:, 2].astype(np.int64) << 16)
    v = np.where(v >= 1 << 23, v - (1 << 24), v)
    os.remove(out)
    return v[: len(v) // chans * chans].reshape(-1, chans) >> (24 - bits), log[-500:]


# ------------------------------------------------------------------ strict checks (step 0)

# thdcheck's channel labels (Dolby 2018 Tables 7, 10, 11) -> FFmpeg channel names.
TRUEHD_TO_FFMPEG = {"L": "FL", "R": "FR", "C": "FC", "LFE": "LFE", "Ls": "SL", "Rs": "SR", "Tfl": "TFL",
                    "Tfr": "TFR", "Lsc": "FLC", "Rsc": "FRC", "Lb": "BL", "Rb": "BR", "Cb": "BC", "Tc": "TC",
                    "Lsd": "SDL", "Rsd": "SDR", "Lw": "WL", "Rw": "WR", "Tfc": "TFC", "LFE2": "LFE2",
                    "Tsl": "TSL", "Tsr": "TSR"}
_LAYOUTS: dict[str, list[str]] = {}


def run_split(cmd: list[str], timeout: int = 1800) -> tuple[int, str, str]:
    p = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout)
    return p.returncode, p.stdout.decode("utf-8", "replace"), p.stderr.decode("utf-8", "replace")


def ffmpeg_layout_names(layout: str) -> list[str] | None:
    """Channel names of an FFmpeg layout string, from `ffmpeg -layouts`."""
    if not _LAYOUTS:
        _, out, _ = run_split([FFMPEG, "-hide_banner", "-layouts"])
        for line in out.splitlines():
            parts = line.split()
            if len(parts) == 2 and "+" in parts[1] or (len(parts) == 2 and parts[1].isupper()):
                _LAYOUTS[parts[0]] = parts[1].split("+")
    if layout in _LAYOUTS:
        return _LAYOUTS[layout]
    if "(" in layout and "+" in layout:  # "3 channels (FL+FR+LFE)"
        return layout[layout.index("(") + 1: layout.rindex(")")].split("+")
    return None


def md5_s24(x: np.ndarray) -> list[str]:
    """Per-channel MD5 of int samples as s24le (what thdcheck and truehdd digest)."""
    out = []
    for c in range(x.shape[1]):
        b = np.ascontiguousarray(x[:, c]).astype("<i4").view(np.uint8).reshape(-1, 4)[:, :3]
        out.append(hashlib.md5(b.tobytes()).hexdigest())
    return out


def read_s24(path: str, chans: int) -> np.ndarray:
    b = np.fromfile(path, np.uint8)
    b = b[: len(b) // 3 * 3].reshape(-1, 3)
    v = b[:, 0].astype(np.int64) | (b[:, 1].astype(np.int64) << 8) | (b[:, 2].astype(np.int64) << 16)
    v = np.where(v >= 1 << 23, v - (1 << 24), v)
    return v[: len(v) // chans * chans].reshape(-1, chans)


def thdcheck_run(thd: str) -> dict:
    if not os.path.exists(THDCHECK):
        return {"verdict": "not built"}
    t0 = time.monotonic()
    rc, out, err = run_split([THDCHECK, "--json", "--examples", "1", thd])
    try:
        d = json.loads(out)
    except Exception:
        return {"verdict": "UNREADABLE", "rc": rc, "log_tail": (err or out)[-400:]}
    pres = []
    for p in d.get("facts", {}).get("Decoded presentations (from the channel ranges)", []):
        pres.append({"substreams": [int(x) for x in str(p["substreams"]).split("+")],
                     "labels": p["channels"].split(), "lossless_checks": p.get("lossless checks"),
                     "samples": p.get("samples decoded"),
                     "md5": p.get("pcm md5 per channel")})
    return {"verdict": d["verdict"], "errors": d["errors"], "warnings": d["warnings"], "rc": rc,
            "seconds": round(time.monotonic() - t0, 3),
            "rules": {f["rule"]: [f["severity"], f["count"]] for f in d.get("findings", [])},
            "presentations": pres}


def truehdd_presentations(thd: str, tmp: str, max_index: int,
                          lengths: dict[int, int]) -> tuple[dict[int, list[str]], dict[int, int], str]:
    """Decode every presentation up to 8ch with truehdd; channel count -> per-channel MD5.

    truehdd sometimes keeps the padding of the last access unit that the
    end-of-stream marker says to drop (phase 1 saw it on very short inputs).
    Its output is cut to `lengths` (thdcheck's sample count) and the number
    of extra samples is returned, so that is reported apart from real
    differences."""
    if not TRUEHDD:
        return {}, {}, "truehdd not installed"
    base = os.path.join(tmp, "thdd")
    sel = ",".join(str(i) for i in range(min(max_index, 2) + 1))
    rc, out, err = run_split([TRUEHDD, "decode", "--loglevel", "error", "--presentation", sel, "--format", "pcm",
                              "--output-path", base, "--json", thd])
    res: dict[int, list[str]] = {}
    extra: dict[int, int] = {}
    try:
        info = json.loads(out.strip().splitlines()[-1])
    except Exception:
        return {}, {}, (err or out)[-400:]
    for p in info.get("presentations", []):
        for f in p.get("files", []):
            if p.get("format") == "pcm" and os.path.exists(f):
                n = int(p["channels"])
                x = read_s24(f, n)
                want = lengths.get(n)
                if want is not None and x.shape[0] > want:
                    extra[n] = x.shape[0] - want
                    x = x[:want]
                res[n] = md5_s24(x)
            if os.path.exists(f):
                os.remove(f)
    return res, extra, "" if rc == 0 else (err or out)[-400:]


def truehdd_presentation_pcm(thd: str, tmp: str, index: int, frames: int) -> tuple[np.ndarray | None, int, str]:
    """One presentation decoded by truehdd as 24-bit PCM in TrueHD's order, cut to `frames`."""
    if not TRUEHDD:
        return None, 0, "truehdd not installed"
    os.makedirs(tmp, exist_ok=True)
    base = os.path.join(tmp, "thdd-one")
    rc, out, err = run_split([TRUEHDD, "decode", "--loglevel", "error", "--presentation", str(index),
                              "--format", "pcm", "--output-path", base, "--json", thd])
    try:
        info = json.loads(out.strip().splitlines()[-1])
    except Exception:
        return None, 0, (err or out)[-400:]
    pcm, chans = None, 0
    for p in info.get("presentations", []):
        for f in p.get("files", []):
            if p.get("format") == "pcm" and os.path.exists(f) and pcm is None:
                chans = int(p["channels"])
                pcm = read_s24(f, chans)[:frames]
            if os.path.exists(f):
                os.remove(f)
    if pcm is None:
        return None, 0, (err or out)[-400:] or "truehdd wrote no PCM"
    return pcm, chans, ""


def hzmlp_presentation(thd: str, tmp: str, substream: int) -> tuple[list[str] | None, str]:
    out = os.path.join(tmp, "hzmlp.pcm")
    env = dict(os.environ, HZMLP_IN=thd, HZMLP_PRESENTATION=str(substream), HZMLP_OUT=out)
    p = subprocess.run([HZMLP_DECODE, "--ignored", "--exact", "hzmlp_decode", "--nocapture", "-q"],
                       stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=env, timeout=1800)
    log = p.stdout.decode("utf-8", "replace")
    if p.returncode != 0 or not os.path.exists(out):
        why = [l for l in log.splitlines() if "Err` value" in l or "panicked" in l]
        return None, (why[-1] if why else log[-300:]).strip()
    chans = int(log.split("channels ")[1].split()[0])
    md5 = md5_s24(read_s24(out, chans))
    os.remove(out)
    return md5, ""


def presentations_check(thd: str, tc: dict, tmp: str, ff_cache: dict) -> dict:
    """Every presentation thdcheck decodes, decoded by every decoder, compared in TrueHD channel order."""
    pres = tc.get("presentations") or []
    if not pres:
        return {"agree": False, "complete": False, "why": "thdcheck decoded no presentation"}
    widest = max(len(p["labels"]) for p in pres)
    tdd, tdd_extra, tdd_log = truehdd_presentations(thd, tmp, len(pres) - 1,
                                                    {len(p["labels"]): p["samples"] for p in pres})
    out, agree_all, complete_all = [], True, True
    for p in pres:
        n = len(p["labels"])
        row: dict = {"channels": " ".join(p["labels"]), "substreams": p["substreams"],
                     "lossless_checks": p["lossless_checks"]}
        md5 = {"thdcheck": p["md5"]}
        # FFmpeg: the widest presentation by default, the others through -downmix.
        names_ff = [TRUEHD_TO_FFMPEG.get(l) or l for l in p["labels"]]
        key = None if n == widest else next(
            (k for k, v in DOWNMIX_LABELS.items() if sorted(v) == sorted(names_ff) or (n == 2 and k == "stereo")),
            None)
        if n != widest and key not in FFMPEG_DOWNMIXES:
            # FFmpeg n9.1 takes -downmix stereo, 5.0 and 5.1 only and decodes
            # everything for any other layout (mlpdec.c, mlp_decode_init), so
            # it cannot return the 3.0 or 3.1 presentation of 4.0 and 4.1.
            # hz-mlp stands in as the third decoder there.
            row["ffmpeg"] = "cannot select this presentation (FFmpeg takes -downmix stereo, 5.0 and 5.1 only)"
            ff_unselectable = True
        else:
            ff_unselectable = False
            if key not in ff_cache:
                ff_cache[key] = ffmpeg_decode(thd, 24, key)
            dec, chans, layout, _ = ff_cache[key]
            names = ffmpeg_layout_names(layout)
            if dec is None or chans != n:
                row["ffmpeg"] = f"decoded {chans} channels ({layout})"
            else:
                m = md5_s24(dec)
                want = [TRUEHD_TO_FFMPEG.get(l) for l in p["labels"]]
                if names and len(names) == n and all(w in names for w in want):
                    md5["ffmpeg"] = [m[names.index(w)] for w in want]
                else:
                    md5["ffmpeg"] = m
                    row["ffmpeg_order"] = f"unmapped ({layout})"
        if TRUEHDD:
            if n in tdd:
                md5["truehdd"] = tdd[n]
                if n in tdd_extra:
                    row["truehdd_extra_samples"] = tdd_extra[n]
            else:
                row["truehdd"] = tdd_log or "no presentation with this channel count"
        if HZMLP_DECODE and os.path.exists(HZMLP_DECODE):
            m, why = hzmlp_presentation(thd, tmp, max(p["substreams"]))
            if m:
                row["hzmlp_same"] = m == p["md5"]
            else:
                row["hzmlp"] = why
        ref = md5["thdcheck"]
        row["decoders"] = sorted(md5)
        row["differ"] = {k: ("same audio, other channel order" if sorted(v) == sorted(ref) else "different audio")
                         for k, v in md5.items() if v != ref}
        need = {"thdcheck"} | ({"truehdd"} if TRUEHDD else set()) | (set() if ff_unselectable else {"ffmpeg"})
        row["missing"] = sorted(need - set(md5))
        if ff_unselectable and not row.get("hzmlp_same"):
            row["missing"].append("hz-mlp (in place of FFmpeg)")
        # agree: no two decoders that returned this presentation differ.
        # complete: every decoder returned it (FFmpeg, for one, cannot be
        # asked for the 2ch presentation of every stream).
        row["agree"] = not row["differ"]
        agree_all = agree_all and row["agree"]
        complete_all = complete_all and not row["missing"]
        out.append(row)
    return {"agree": agree_all, "complete": complete_all, "presentations": out}


def truehdd_verify(thd: str) -> dict:
    if not TRUEHDD:
        return {"verdict": "not installed"}
    rc, out, err = run_split([TRUEHDD, "verify", "--json", "--loglevel", "off", "--max-per-rule", "1",
                              "--summary-only", thd])
    try:
        d = json.loads(out.strip().splitlines()[-1])
    except Exception:
        return {"verdict": "unreadable", "log_tail": (err or out)[-300:]}
    return {"verdict": d.get("verdict"), "counts": d.get("counts"), "rules": sorted(d.get("by_rule", {}))}


def spdif_pack(thd: str) -> dict:
    rc, out, err = run_split([FFMPEG, "-hide_banner", "-v", "warning", "-f", "truehd", "-i", thd, "-c", "copy", "-f", "spdif",
                              "-y", os.devnull])
    lines = [l.strip() for l in err.splitlines() if l.strip()]
    return {"ok": rc == 0 and not lines, "rc": rc, "warnings": lines[:5]}


def strict_checks(thd: str, tmp: str, ff_cache: dict | None = None) -> dict:
    tc = thdcheck_run(thd)
    r = {"thdcheck": tc, "presentations": presentations_check(thd, tc, tmp, {} if ff_cache is None else ff_cache),
         "truehdd_verify": truehdd_verify(thd), "spdif": spdif_pack(thd)}
    # Keep results.json small: the per-channel digests are only needed while comparing.
    for p in tc.get("presentations") or []:
        p.pop("md5", None)
    return r


# ------------------------------------------------------------------ main


def flac_size(wav: str, tmp: str) -> int | None:
    out = os.path.join(tmp, "ref.flac")
    rc, _, _ = run([FFMPEG, "-y", "-v", "error", "-i", wav, "-c:a", "flac", "-compression_level", "8", out])
    return os.path.getsize(out) if rc == 0 else None


def one(case_name: str, case: dict, samples: str, out_dir: str, encoder: str, keep: bool) -> dict:
    wav = os.path.join(samples, case["file"])
    work = os.path.join(out_dir, "work", encoder)
    tmp = os.path.join(work, case_name + ".tmp")  # per case, so parallel jobs never share a file
    os.makedirs(tmp, exist_ok=True)
    thd = os.path.join(work, case_name + ".thd")
    r: dict = {"case": case_name, "encoder": encoder, "layout": case["layout"], "bits": case["bits"],
               "rate": case["rate"], "signal": case["signal"], "frames": case["frames"],
               "channels": case["channels"]}
    cmd = ENCODERS[encoder][0](case, wav, thd)
    if cmd is None:
        r["encode"] = {"ok": False, "why": "layout not offered by encoder"}
        return r
    rc, log, secs = run(cmd)
    r["encode"] = {"ok": rc == 0 and os.path.exists(thd), "seconds": round(secs, 3), "rc": rc,
                   "log_tail": log[-600:] if rc else ""}
    if not r["encode"]["ok"]:
        return r
    raw_bytes = case["frames"] * case["channels"] * case["bits"] // 8
    size = os.path.getsize(thd)
    r["size"] = {"bytes": size, "ratio_raw": round(size / raw_bytes, 4) if raw_bytes else None}
    try:
        with open(thd, "rb") as f:
            rep = thd_inspect.inspect(f.read())
        ms = rep["major_sync"] or {}
        r["stream"] = {
            "errors": rep["error_count"], "first_errors": rep["errors"][:5],
            "num_substreams": ms.get("num_substreams"), "substream_info": ms.get("substream_info"),
            "arrangement8": (ms.get("channel_arrangement8") or {}).get("channels"),
            "peak_kbps": rep.get("peak_kbps_single_au"), "declared_peak_bps": ms.get("peak_bitrate_bps"),
            "substreams": [{"sync": s["first_restart"].get("sync"),
                            "channels": [s["first_restart"].get("min_channel"), s["first_restart"].get("max_channel")],
                            "max_matrix_channel": s["first_restart"].get("max_matrix_channel"),
                            "ch_assign": s["first_restart"].get("ch_assign")} for s in rep["substreams"]],
        }
    except Exception as e:  # inspector must never abort the run
        r["stream"] = {"errors": -1, "first_errors": [f"inspector crashed: {e!r}"]}
    src = read_wav_int(wav, case)
    dec, chans, layout, log = ffmpeg_decode(thd, case["bits"])
    r["ffmpeg_full"] = {"channels": chans, "layout": layout, "complaints": decoder_complaints(log),
                        **compare(src, dec)}
    r["lossless"] = bool(r["ffmpeg_full"].get("ok")) and not r["ffmpeg_full"]["complaints"]
    if TRUEHDD:
        d2, tlog = truehdd_decode(thd, chans or case["channels"], case["bits"], tmp)
        cmp2 = compare(src, d2)
        # truehdd emits TrueHD channel order; an exact match up to a channel
        # permutation is lossless (the permutation is recorded).
        if not cmp2.get("ok") and "channel_permutation" in cmp2 and "length_mismatch" not in cmp2:
            cmp2["ok_up_to_order"] = True
        order = truehd_order(case["labels"])
        if order is not None and d2 is not None and d2.shape[1] == len(order):
            # Is it exactly the source in TrueHD's order (L R C LFE Ls Rs,
            # then Lrs Rrs and Cs: the side pair before the back pair and the
            # back centre, the other way round than in the WAVE file)?
            # `channel_permutation` cannot say when two source channels are
            # alike.
            n = min(len(src), len(d2))
            cmp2["truehd_order"] = bool(np.array_equal(d2[:n], src[:n][:, order]))
        r["truehdd_full"] = {**cmp2, "log_tail": "" if d2 is not None else tlog}
        r["lossless"] = r["lossless"] and bool(cmp2.get("ok") or cmp2.get("ok_up_to_order"))
    # Against the downmixes our encoder documents, at full precision.
    ours = encoder == "thdenc"
    src24 = src << (24 - case["bits"])
    spa = 40 * (case["rate"] // 44100 if case["rate"] % 44100 == 0 else case["rate"] // 48000)
    middle = MIDDLE.get(case["layout"])
    if middle:
        want = len(DOWNMIX_LABELS[middle])
        if middle in FFMPEG_DOWNMIXES:
            d6, c6, _, l6 = ffmpeg_decode(thd, case["bits"], middle)
            d24, c24 = (None, 0)
            if ours:
                d24, c24, _, _ = ffmpeg_decode(thd, 24, middle) if case["bits"] != 24 else (d6, c6, None, None)
            by = "ffmpeg"
        else:
            # FFmpeg cannot be asked for 3.0 or 3.1 (FFMPEG_DOWNMIXES); truehdd
            # writes the 6ch presentation in L R C (LFE), FFmpeg's order too.
            d24, c24, why = truehdd_presentation_pcm(thd, tmp, 1, len(src))
            d6, c6 = (None if d24 is None else d24 >> (24 - case["bits"])), c24
            by = "truehdd" if d24 is not None else why
        r["pres_6ch"] = classify_presentation(src, case["labels"], d6, c6, want, middle)
        r["pres_6ch"]["decoder"] = by
        if ours:
            r["pres_6ch"].update(downmix_deviation(src24, case["labels"], d24, c24, want, 128 * spa))
    if case["channels"] > 2:
        d2c, c2, _, _ = ffmpeg_decode(thd, case["bits"], "stereo")
        r["pres_2ch"] = classify_presentation(src, case["labels"], d2c, c2, 2, "stereo")
        if ours:
            d24, c24, _, _ = ffmpeg_decode(thd, 24, "stereo") if case["bits"] != 24 else (d2c, c2, None, None)
            r["pres_2ch"].update(downmix_deviation(src24, case["labels"], d24, c24, 2, 128 * spa))
    mka = thd[:-4] + ".mka"
    rc, mlog, _ = run([FFMPEG, "-y", "-v", "error", "-i", thd, "-c", "copy", "-f", "matroska", mka])
    if rc != 0:
        r["mkv"] = {"error": mlog[-300:]}
    else:
        rc, out, _ = run([FFPROBE, "-v", "error", "-show_entries", "stream=codec_name,channels,channel_layout",
                          "-of", "json", mka])
        try:
            r["mkv"] = json.loads(out)["streams"][0]
        except Exception:
            r["mkv"] = {"error": out[-300:]}
    r["strict"] = strict_checks(thd, tmp)
    if not keep:
        for p in (thd, mka):
            if os.path.exists(p):
                os.remove(p)
    shutil.rmtree(tmp, ignore_errors=True)
    return r


def verdict(r: dict) -> str:
    if not r["encode"]["ok"]:
        return "ENCODE FAIL"
    if r["ffmpeg_full"].get("dec_channels", 0) != r["ffmpeg_full"].get("src_channels"):
        return f"DOWNMIXED to {r['ffmpeg_full'].get('dec_channels')}ch"
    if r.get("lossless") and r.get("stream", {}).get("errors") == 0:
        return "PASS"
    return "FAIL"


def strict_verdict(r: dict) -> str:
    """The step-0 checks in one word: thdcheck's verdict, then whether decoders disagree."""
    st = r.get("strict")
    if not st:
        return ""
    v = st["thdcheck"].get("verdict", "?")
    v = {"PASS WITH WARNINGS": "PASS-W"}.get(v, v)
    if not st["presentations"].get("agree"):
        v += ", decoders differ"
    elif not st["presentations"].get("complete"):
        v += ", not every decoder"
    if st["truehdd_verify"].get("verdict") not in ("conformant", "not installed"):
        v += f", truehdd {st['truehdd_verify'].get('verdict')}"
    if not st["spdif"].get("ok"):
        v += ", MAT warning"
    return v


def rules_of(r: dict, severity: str) -> list[str]:
    rules = r.get("strict", {}).get("thdcheck", {}).get("rules", {})
    return sorted(k for k, (sev, _) in rules.items() if sev == severity)


def load_results(path: str) -> list[dict]:
    op = gzip.open if path.endswith(".gz") else open
    with op(path, "rt") as f:
        return json.load(f)


def baseline_section(results: list[dict], baseline: list[dict], path: str) -> list[str]:
    old = {(r["case"], r["encoder"]): verdict(r) for r in baseline}
    lines = ["## Against the baseline", "", f"Baseline: `{path}`. Verdict column only (checks 1-6).", "",
             "| encoder | cases compared | same verdict | changed | missing in baseline |", "|---|---|---|---|---|"]
    changed = []
    for e in sorted({r["encoder"] for r in results}):
        rs = [r for r in results if r["encoder"] == e]
        same = diff = missing = 0
        for r in rs:
            k = (r["case"], e)
            if k not in old:
                missing += 1
            elif old[k] == verdict(r):
                same += 1
            else:
                diff += 1
                changed.append(f"| {r['case']} | {e} | {old[k]} | {verdict(r)} |")
        lines.append(f"| {e} | {len(rs)} | {same} | {diff} | {missing} |")
    if changed:
        lines += ["", "| case | encoder | baseline | now |", "|---|---|---|---|"] + changed
    return lines + [""]


def write_report(results: list[dict], out_dir: str, flac: dict, baseline: tuple[str, list[dict]] | None = None) -> None:
    lines = ["# TrueHD harness report", "",
             f"FFmpeg: `{FFMPEG}`  truehdd: `{TRUEHDD or 'not installed'}`  thdcheck: `{THDCHECK}`  "
             f"hz-mlp decoder: `{HZMLP_DECODE or 'not built'}`", ""]
    encs = sorted({r["encoder"] for r in results})
    lines += ["## Summary", "", "Phase 1 checks (lossless in FFmpeg and truehdd, `thd_inspect` clean):", "",
              "| encoder | cases | PASS | FAIL | downmixed | encode fail |", "|---|---|---|---|---|---|"]
    for e in encs:
        rs = [r for r in results if r["encoder"] == e]
        v = [verdict(r) for r in rs]
        lines.append(f"| {e} | {len(rs)} | {v.count('PASS')} | {v.count('FAIL')} | "
                     f"{sum(x.startswith('DOWNMIXED') for x in v)} | {v.count('ENCODE FAIL')} |")
    lines += ["", "Step 0 checks, on every stream that was written:", "",
              "| encoder | streams | thdcheck PASS | PASS WITH WARNINGS | FAIL | all presentations agree "
              "| every decoder returned every presentation | truehdd verify conformant | MAT packs clean |",
              "|---|---|---|---|---|---|---|---|---|"]
    for e in encs:
        rs = [r for r in results if r["encoder"] == e and r.get("strict")]
        tv = [r["strict"]["thdcheck"].get("verdict") for r in rs]
        lines.append(f"| {e} | {len(rs)} | {tv.count('PASS')} | {tv.count('PASS WITH WARNINGS')} | {tv.count('FAIL')} | "
                     f"{sum(bool(r['strict']['presentations'].get('agree')) for r in rs)} | "
                     f"{sum(bool(r['strict']['presentations'].get('complete')) for r in rs)} | "
                     f"{sum(r['strict']['truehdd_verify'].get('verdict') == 'conformant' for r in rs)} | "
                     f"{sum(bool(r['strict']['spdif'].get('ok')) for r in rs)} |")
    lines += ["", "thdcheck rules hit (streams per rule):", "", "| encoder | severity | rule | streams |",
              "|---|---|---|---|"]
    for e in encs:
        for sev in ("error", "warning"):
            cnt: dict[str, int] = {}
            for r in results:
                if r["encoder"] == e:
                    for k in rules_of(r, sev):
                        cnt[k] = cnt.get(k, 0) + 1
            for k in sorted(cnt, key=lambda k: -cnt[k]):
                lines.append(f"| {e} | {sev} | `{k}` | {cnt[k]} |")
    lines.append("")
    if baseline:
        lines += baseline_section(results, baseline[1], baseline[0])
    lines += ["## Cases", "",
              "| case | encoder | verdict | thdcheck, step 0 checks | substreams (sync, ch, mmc) | 6ch pres | 2ch pres "
              "| size vs FLAC | stream errors |",
              "|---|---|---|---|---|---|---|---|---|"]
    for r in results:
        st = r.get("stream", {})
        subs = "; ".join(f"{s['sync']} {s['channels'][0]}-{s['channels'][1]} m{s['max_matrix_channel']}"
                         for s in st.get("substreams", [])) if st.get("substreams") else ""
        fl = flac.get(r["case"])
        vs = f"{r['size']['bytes'] / fl:.3f}" if fl and "size" in r else ""
        lines.append(f"| {r['case']} | {r['encoder']} | {verdict(r)} | {strict_verdict(r)} | {subs} | "
                     f"{r.get('pres_6ch', {}).get('status', '')} | {r.get('pres_2ch', {}).get('status', '')} | "
                     f"{vs} | {st.get('errors', '')} |")
    with open(os.path.join(out_dir, "report.md"), "w") as f:
        f.write("\n".join(lines) + "\n")


def job(args: tuple) -> tuple[str, str, object]:
    kind, name, case, samples, out, enc, keep = args
    if kind == "flac":
        tmp = os.path.join(out, "work", "flac", name)
        os.makedirs(tmp, exist_ok=True)
        size = flac_size(os.path.join(samples, case["file"]), tmp)
        shutil.rmtree(tmp, ignore_errors=True)
        return kind, name, size
    return kind, name, one(name, case, samples, out, enc, keep)


def check_stream(thd: str, out_dir: str) -> int:
    """Checks 7-9 on a stream that has no source WAV (Dolby's references)."""
    tmp = os.path.join(out_dir, "work", "check-" + os.path.basename(thd))
    os.makedirs(tmp, exist_ok=True)
    r = strict_checks(thd, tmp)
    shutil.rmtree(tmp, ignore_errors=True)
    print(json.dumps(r, indent=1))
    p = r["presentations"]
    ok = (r["thdcheck"].get("verdict") == "PASS" and p.get("agree") and p.get("complete")
          and r["truehdd_verify"].get("verdict") in ("conformant", "not installed") and r["spdif"]["ok"])
    print(f"{os.path.basename(thd)}: thdcheck {r['thdcheck'].get('verdict')}, "
          f"{len(p.get('presentations', []))} presentations "
          f"{'identical in ' + ', '.join(p['presentations'][0]['decoders']) if p.get('agree') else 'DIFFER'}, "
          f"truehdd verify {r['truehdd_verify'].get('verdict')}, MAT {'clean' if r['spdif']['ok'] else 'WARNS'}"
          f" -> {'OK' if ok else 'NOT OK'}", file=sys.stderr)
    return 0 if ok else 1


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("samples", nargs="?")
    ap.add_argument("out")
    ap.add_argument("--encoder", default="ffmpeg")
    ap.add_argument("--filter", default="")
    ap.add_argument("--keep", action="store_true")
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 1)
    ap.add_argument("--baseline", help="results.json[.gz] of an earlier run to compare verdicts with")
    ap.add_argument("--check-stream", metavar="THD", help="run checks 7-9 on this stream and exit")
    a = ap.parse_args()
    if a.check_stream:
        return check_stream(a.check_stream, a.out)
    with open(os.path.join(a.samples, "manifest.json")) as f:
        manifest = json.load(f)
    os.makedirs(a.out, exist_ok=True)
    encs = [e for e in a.encoder.split(",") if e]
    for e in encs:
        if e not in ENCODERS or not ENCODERS[e][1]():
            print(f"encoder {e} not available", file=sys.stderr)
            return 2
    names = [n for n in sorted(manifest) if a.filter in n]
    # A 5-minute 7.1 case holds several gigabytes of decoded PCM per job, so
    # big cases run one at a time and the rest in parallel.
    big = [n for n in names if manifest[n]["frames"] * manifest[n]["channels"] > 20_000_000]
    small = [n for n in names if n not in big]
    results, flac, done = [], {}, 0

    def batch(ns: list[str], workers: int) -> None:
        nonlocal done
        jobs = [("flac", n, manifest[n], a.samples, a.out, None, a.keep) for n in ns]
        jobs += [("enc", n, manifest[n], a.samples, a.out, e, a.keep) for n in ns for e in encs]
        with concurrent.futures.ProcessPoolExecutor(max_workers=workers) as pool:
            for fut in concurrent.futures.as_completed([pool.submit(job, j) for j in jobs]):
                kind, name, val = fut.result()
                if kind == "flac":
                    flac[name] = val
                    continue
                results.append(val)
                done += 1
                print(f"[{done}/{len(names) * len(encs)}] {val['encoder']:16s} {verdict(val):18s} "
                      f"{strict_verdict(val):28s} {name}", file=sys.stderr, flush=True)

    if big:
        batch(big, 1)
    if small:
        batch(small, max(1, a.jobs))
    results.sort(key=lambda r: (r["case"], r["encoder"]))
    with open(os.path.join(a.out, "results.json"), "w") as f:
        json.dump(results, f, indent=1)
    base = (a.baseline, load_results(a.baseline)) if a.baseline else None
    write_report(results, a.out, flac, base)
    return 0


if __name__ == "__main__":
    sys.exit(main())
