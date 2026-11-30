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
     or a real fold (with its correlation to an ITU-R BS.775 downmix)
  5. remuxes the stream into Matroska and checks ffprobe's codec/channels/layout
  6. records size, ratio to raw PCM and to FLAC -8, and encode time

Results go to OUT/results.json and OUT/report.md.

Usage:
  harness.py SAMPLES_DIR OUT_DIR [--encoder ffmpeg,harlettizer,subwoofa]
             [--filter SUBSTRING] [--keep]

Tools are found through environment variables (defaults in brackets):
  FFMPEG / FFPROBE        [build/ffmpeg-linux/install/bin/ffmpeg|ffprobe]
  HARLETTIZER_XTASK       harlettizer's `xtask` binary
  SUBWOOFA                subwoofa's CLI binary
  TRUEHDD                 truehdd decoder binary (optional second decoder)
"""
from __future__ import annotations

import argparse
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


ENCODERS = {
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


def classify_presentation(src: np.ndarray, labels: list[str], dec: np.ndarray | None, chans: int,
                          want: int, target: str) -> dict:
    if dec is None:
        return {"status": "decode failed"}
    if chans != want:
        return {"status": f"not present (decoder returned {chans} ch)"}
    n = min(len(src), len(dec))
    # Labels of FFmpeg's 5.1(side) / stereo output, matched to the source by name.
    out_labels = ["FL", "FR", "FC", "LFE", "SL", "SR"] if want == 6 else ["FL", "FR"]
    idx = {l: i for i, l in enumerate(labels)}
    same = [l for i, l in enumerate(out_labels) if l in idx and np.array_equal(dec[:n, i], src[:n, idx[l]])]
    dropped = [l for l in labels if l not in out_labels and np.any(src[:n, idx[l]])]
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


# ------------------------------------------------------------------ main


def flac_size(wav: str, tmp: str) -> int | None:
    out = os.path.join(tmp, "ref.flac")
    rc, _, _ = run([FFMPEG, "-y", "-v", "error", "-i", wav, "-c:a", "flac", "-compression_level", "8", out])
    return os.path.getsize(out) if rc == 0 else None


def one(case_name: str, case: dict, samples: str, out_dir: str, encoder: str, keep: bool) -> dict:
    wav = os.path.join(samples, case["file"])
    work = os.path.join(out_dir, "work", encoder)
    os.makedirs(work, exist_ok=True)
    thd = os.path.join(work, case_name + ".thd")
    r: dict = {"case": case_name, "encoder": encoder, "layout": case["layout"], "bits": case["bits"],
               "rate": case["rate"], "signal": case["signal"], "frames": case["frames"]}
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
        d2, tlog = truehdd_decode(thd, chans or case["channels"], case["bits"], work)
        cmp2 = compare(src, d2)
        # truehdd emits TrueHD channel order; an exact match up to a channel
        # permutation is lossless (the permutation is recorded).
        if not cmp2.get("ok") and "channel_permutation" in cmp2 and "length_mismatch" not in cmp2:
            cmp2["ok_up_to_order"] = True
        r["truehdd_full"] = {**cmp2, "log_tail": "" if d2 is not None else tlog}
        r["lossless"] = r["lossless"] and bool(cmp2.get("ok") or cmp2.get("ok_up_to_order"))
    if case["channels"] > 6:
        d6, c6, _, l6 = ffmpeg_decode(thd, case["bits"], "5.1(side)")
        r["pres_6ch"] = classify_presentation(src, case["labels"], d6, c6, 6, "5.1")
    if case["channels"] > 2:
        d2c, c2, _, _ = ffmpeg_decode(thd, case["bits"], "stereo")
        r["pres_2ch"] = classify_presentation(src, case["labels"], d2c, c2, 2, "stereo")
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
    if not keep:
        for p in (thd, mka):
            if os.path.exists(p):
                os.remove(p)
    return r


def verdict(r: dict) -> str:
    if not r["encode"]["ok"]:
        return "ENCODE FAIL"
    if r["ffmpeg_full"].get("dec_channels", 0) != r["ffmpeg_full"].get("src_channels"):
        return f"DOWNMIXED to {r['ffmpeg_full'].get('dec_channels')}ch"
    if r.get("lossless") and r.get("stream", {}).get("errors") == 0:
        return "PASS"
    return "FAIL"


def write_report(results: list[dict], out_dir: str, flac: dict) -> None:
    lines = ["# TrueHD harness report", "",
             f"FFmpeg: `{FFMPEG}`  truehdd: `{TRUEHDD or 'not installed'}`", ""]
    encs = sorted({r["encoder"] for r in results})
    lines += ["## Summary", "", "| encoder | cases | PASS | FAIL | downmixed | encode fail |", "|---|---|---|---|---|---|"]
    for e in encs:
        rs = [r for r in results if r["encoder"] == e]
        v = [verdict(r) for r in rs]
        lines.append(f"| {e} | {len(rs)} | {v.count('PASS')} | {v.count('FAIL')} | "
                     f"{sum(x.startswith('DOWNMIXED') for x in v)} | {v.count('ENCODE FAIL')} |")
    lines += ["", "## Cases", "",
              "| case | encoder | verdict | substreams (sync, ch, mmc) | 6ch pres | 2ch pres | size vs FLAC | stream errors |",
              "|---|---|---|---|---|---|---|---|"]
    for r in results:
        st = r.get("stream", {})
        subs = "; ".join(f"{s['sync']} {s['channels'][0]}-{s['channels'][1]} m{s['max_matrix_channel']}"
                         for s in st.get("substreams", [])) if st.get("substreams") else ""
        fl = flac.get(r["case"])
        vs = f"{r['size']['bytes'] / fl:.3f}" if fl and "size" in r else ""
        lines.append(f"| {r['case']} | {r['encoder']} | {verdict(r)} | {subs} | "
                     f"{r.get('pres_6ch', {}).get('status', '')} | {r.get('pres_2ch', {}).get('status', '')} | "
                     f"{vs} | {st.get('errors', '')} |")
    with open(os.path.join(out_dir, "report.md"), "w") as f:
        f.write("\n".join(lines) + "\n")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("samples")
    ap.add_argument("out")
    ap.add_argument("--encoder", default="ffmpeg")
    ap.add_argument("--filter", default="")
    ap.add_argument("--keep", action="store_true")
    a = ap.parse_args()
    with open(os.path.join(a.samples, "manifest.json")) as f:
        manifest = json.load(f)
    os.makedirs(a.out, exist_ok=True)
    encs = [e for e in a.encoder.split(",") if e]
    for e in encs:
        if e not in ENCODERS or not ENCODERS[e][1]():
            print(f"encoder {e} not available", file=sys.stderr)
            return 2
    results, flac = [], {}
    tmp = os.path.join(a.out, "work")
    os.makedirs(tmp, exist_ok=True)
    names = [n for n in sorted(manifest) if a.filter in n]
    for i, name in enumerate(names):
        case = manifest[name]
        flac[name] = flac_size(os.path.join(a.samples, case["file"]), tmp)
        for e in encs:
            r = one(name, case, a.samples, a.out, e, a.keep)
            results.append(r)
            print(f"[{i + 1}/{len(names)}] {e:16s} {verdict(r):18s} {name}", file=sys.stderr)
    with open(os.path.join(a.out, "results.json"), "w") as f:
        json.dump(results, f, indent=1)
    write_report(results, a.out, flac)
    return 0


if __name__ == "__main__":
    sys.exit(main())
