#!/usr/bin/env python3
"""TrueHD (MLP) bitstream inspector.

Reads a raw TrueHD elementary stream (.thd) or any container FFmpeg can demux
(.mka/.mkv; extracted with `ffmpeg -c copy -f truehd`) and reports, without
decoding audio:

  * every major sync header (fields, checksum)
  * the substream directory of every access unit (sizes, AU header parity,
    per-substream parity/CRC when present)
  * every restart header of every substream (channel ranges, max matrix
    channel, noise type 0x31ea/0x31eb, channel assignment, checksum)
  * the primitive matrices sent with each restart (if present in the first
    decoding-parameter block)
  * peak and average data rate per substream and in total

Field layouts follow FFmpeg's libavcodec/mlp_parse.c, mlpdec.c and mlp.c
(pinned submodule). Output is human-readable text, or JSON with --json.

Usage: thd_inspect.py FILE [--json] [--ffmpeg PATH] [--all-restarts]
"""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tempfile
from collections import Counter

# ---------------------------------------------------------------- CRC helpers
# Ports of libavcodec/mlp.c. FFmpeg's av_crc with le=0 is a plain MSB-first CRC.


def _crc_msb(poly: int, bits: int, init: int, data: bytes) -> int:
    top = 1 << (bits - 1)
    mask = (1 << bits) - 1
    crc = init
    for b in data:
        crc ^= b << (bits - 8)
        for _ in range(8):
            crc = ((crc << 1) ^ poly) & mask if crc & top else (crc << 1) & mask
    return crc


def checksum16(buf: bytes) -> int:
    """ff_mlp_checksum16(buf, len(buf))."""
    crc = _crc_msb(0x002D, 16, 0, buf[:-2])
    # FFmpeg's non-reflected av_crc returns the 16-bit CRC byte-swapped.
    crc = ((crc & 0xFF) << 8) | (crc >> 8)
    return crc ^ (buf[-2] | (buf[-1] << 8))


def checksum8(buf: bytes) -> int:
    """ff_mlp_checksum8(buf, len(buf))."""
    crc = _crc_msb(0x63, 8, 0x3C, buf[:-1])
    return crc ^ buf[-1]


def restart_checksum(buf: bytes, bit_size: int) -> int:
    """ff_mlp_restart_checksum(buf, bit_size); restart header starts at bit 2."""
    num_bytes = (bit_size + 2) // 8
    crc = _crc_msb(0x1D, 8, buf[0] & 0xC0, buf[: num_bytes - 1])
    crc ^= buf[num_bytes - 1]
    for i in range((bit_size + 2) & 7):
        crc <<= 1
        if crc & 0x100:
            crc ^= 0x11D
        crc ^= (buf[num_bytes] >> (7 - i)) & 1
    return crc


def parity(buf: bytes) -> int:
    """ff_mlp_calculate_parity: XOR of all bytes."""
    p = 0
    for b in buf:
        p ^= b
    return p


# ---------------------------------------------------------------- bit reader


class Bits:
    def __init__(self, data: bytes, pos: int = 0):
        self.data = data
        self.pos = pos  # in bits

    def get(self, n: int) -> int:
        v = 0
        for _ in range(n):
            byte = self.data[self.pos >> 3]
            v = (v << 1) | ((byte >> (7 - (self.pos & 7))) & 1)
            self.pos += 1
        return v

    def sget(self, n: int) -> int:
        v = self.get(n)
        return v - (1 << n) if n and v & (1 << (n - 1)) else v


# ---------------------------------------------------------------- tables

THD_GROUPS = ["LR", "C", "LFE", "LRs", "LRvh", "LRc", "LRrs", "Cs", "Ts", "LRsd", "LRw", "Cvh", "LFE2"]
THD_GROUP_CH = [2, 1, 1, 2, 2, 2, 2, 1, 1, 2, 2, 1, 1]
# Channel order used by FFmpeg's decoder for ch_assign (thd_channel_order).
THD_CHANNEL_ORDER = ["L", "R", "C", "LFE", "Ls", "Rs", "Lvh", "Rvh", "Lc", "Rc", "Lrs", "Rrs",
                     "Cs", "Ts", "Lsd", "Rsd", "Lw", "Rw", "Cvh", "LFE2"]
GROUP_CHANNELS = {"LR": ["L", "R"], "C": ["C"], "LFE": ["LFE"], "LRs": ["Ls", "Rs"],
                  "LRvh": ["Lvh", "Rvh"], "LRc": ["Lc", "Rc"], "LRrs": ["Lrs", "Rrs"],
                  "Cs": ["Cs"], "Ts": ["Ts"], "LRsd": ["Lsd", "Rsd"], "LRw": ["Lw", "Rw"],
                  "Cvh": ["Cvh"], "LFE2": ["LFE2"]}
RATES = {0: 48000, 1: 96000, 2: 192000, 8: 44100, 9: 88200, 10: 176400}
MODIFIERS = {0: "none/not indicated", 1: "Lt/Rt or Ex", 2: "Lbin/Rbin or not Ex", 3: "mono"}


def arrangement_groups(chanmap: int) -> list[str]:
    return [g for i, g in enumerate(THD_GROUPS) if chanmap >> i & 1]


def arrangement_channels(chanmap: int) -> list[str]:
    present = set()
    for g in arrangement_groups(chanmap):
        present.update(GROUP_CHANNELS[g])
    return [c for c in THD_CHANNEL_ORDER if c in present]


# ---------------------------------------------------------------- parsers


def parse_major_sync(au: bytes, off: int) -> dict:
    b = Bits(au, off * 8)
    ms: dict = {}
    if b.get(24) != 0xF8726F:
        raise ValueError("bad major sync")
    ms["stream_type"] = hex(b.get(8))
    if ms["stream_type"] != "0xba":
        ms["note"] = "not TrueHD (0xba); MLP fields not decoded"
        return ms
    ms["rate_code"] = b.get(4)
    ms["sample_rate"] = RATES.get(ms["rate_code"])
    ms["multichannel_type6ch"] = b.get(1)
    ms["multichannel_type8ch"] = b.get(1)
    b.get(2)
    ms["ch2_presentation_mod"] = b.get(2)
    ms["ch6_presentation_mod"] = b.get(2)
    ca6 = b.get(5)
    ms["ch8_presentation_mod"] = b.get(2)
    ca8 = b.get(13)
    ms["channel_arrangement6"] = {"code": ca6, "groups": arrangement_groups(ca6),
                                  "channels": arrangement_channels(ca6)}
    ms["channel_arrangement8"] = {"code": ca8, "groups": arrangement_groups(ca8),
                                  "channels": arrangement_channels(ca8)}
    sig = b.get(16)
    ms["signature_ok"] = sig == 0xB752
    ms["flags"] = hex(b.get(16))
    b.get(16)
    ms["is_vbr"] = b.get(1)
    ms["peak_bitrate_code"] = b.get(15)
    if ms["sample_rate"]:
        ms["peak_bitrate_bps"] = (ms["peak_bitrate_code"] * ms["sample_rate"] + 8) >> 4
    ms["num_substreams"] = b.get(4)
    b.get(2)
    ms["extended_substream_info"] = b.get(2)
    ms["substream_info"] = hex(b.get(8))
    # channel_meaning (TrueHD)
    b.get(6)
    ms["ch2_control_enabled"] = b.get(1)
    ms["ch6_control_enabled"] = b.get(1)
    ms["ch8_control_enabled"] = b.get(1)
    b.get(1)
    ms["drc_startup_gain"] = b.sget(7)
    ms["ch2_dialnorm"] = b.get(6)
    ms["ch2_mixlevel"] = b.get(6)
    ms["ch6_dialnorm"] = b.get(5)
    ms["ch6_mixlevel"] = b.get(6)
    ms["ch6_source_format"] = b.get(5)
    ms["ch8_dialnorm"] = b.get(5)
    ms["ch8_mixlevel"] = b.get(6)
    ms["ch8_source_format"] = b.get(6)
    b.get(1)
    ms["extra_channel_meaning_present"] = b.get(1)
    has_ext = au[off + 25] & 1
    size = 28 + ((2 + (au[off + 26] >> 4) * 2) if has_ext else 0)
    ms["header_size"] = size
    blk = au[off: off + size]
    ms["checksum_ok"] = checksum16(blk[:-2]) == (blk[-2] | blk[-1] << 8)
    return ms


def parse_restart_and_params(sub: bytes) -> dict:
    """Parse the first block of a restart substream: restart header + start of decoding params."""
    b = Bits(sub)
    out: dict = {}
    params_present = b.get(1)
    restart_present = b.get(1) if params_present else 0
    if not restart_present:
        out["error"] = "no restart header in first block"
        return out
    start = b.pos
    sync = b.get(13)
    if sync == 0x31EC >> 1:
        # Dolby Atmos 16-channel presentation (4th substream); its restart
        # header layout is not public and not decoded here.
        out["sync"] = "0x31ec"
        out["note"] = "Atmos 16-channel presentation restart header (not decoded)"
        return out
    if sync != 0x31EA >> 1:
        out["error"] = f"bad restart sync {sync:#x}"
        return out
    noise_type = b.get(1)
    out["sync"] = "0x31eb" if noise_type else "0x31ea"
    out["noise_type"] = noise_type
    out["output_timing"] = b.get(16)
    out["min_channel"] = b.get(4)
    out["max_channel"] = b.get(4)
    mmc = out["max_matrix_channel"] = b.get(4)
    out["noise_shift"] = b.get(4)
    out["noisegen_seed"] = b.get(23)
    out["max_shift"] = b.get(4)
    out["max_huff_lsbs"] = b.get(5)
    out["max_output_bits"] = b.get(5)
    out["max_output_bits2"] = b.get(5)
    out["data_check_present"] = b.get(1)
    out["lossless_check"] = b.get(8)
    b.get(16)
    out["ch_assign"] = [b.get(6) for _ in range(mmc + 1)]
    bit_size = b.pos - start
    cs = b.get(8)
    out["checksum_ok"] = restart_checksum(sub, bit_size) == cs
    # decoding params (presence flags default to 0xff after a restart)
    flags = 0xFF
    if b.get(1):
        flags = b.get(8)
    out["param_presence_flags"] = hex(flags)
    if flags & 0x80 and b.get(1):
        out["blocksize"] = b.get(9)
    if flags & 0x40 and b.get(1):
        n = b.get(4)
        mats = []
        maxch = mmc + (0 if noise_type else 2)
        for _ in range(n):
            m = {"out_ch": b.get(4)}
            fb = m["frac_bits"] = b.get(4)
            m["lsb_bypass"] = b.get(1)
            coeffs = []
            for _ in range(maxch + 1):
                coeffs.append(b.sget(fb + 2) * (1 << (14 - fb)) if b.get(1) else 0)
            m["coeff_q14"] = coeffs
            m["coeff"] = [round(c / 16384, 6) for c in coeffs]
            if noise_type:
                m["noise_shift"] = b.get(4)
            mats.append(m)
        out["matrices"] = mats
    else:
        out["matrices"] = "not sent in first block"
    return out


def inspect(data: bytes, all_restarts: bool = False) -> dict:
    pos = 0
    rep: dict = {"access_units": 0, "major_syncs": 0, "errors": []}
    ms_configs: Counter = Counter()
    rh_configs: dict[int, Counter] = {}
    first_ms = None
    first_rh: dict[int, dict] = {}
    restarts: list = []
    sub_bytes: Counter = Counter()
    sub_peak: Counter = Counter()
    au_peak = 0
    total = 0
    num_sub = None
    samples_per_au = None
    while pos + 4 <= len(data):
        length = ((data[pos] << 8 | data[pos + 1]) & 0xFFF) * 2
        if length < 4 or pos + length > len(data):
            rep["errors"].append(f"AU at byte {pos}: bad length {length}")
            break
        au = data[pos: pos + length]
        au_idx = rep["access_units"]
        hdr = 4
        is_major = len(au) >= 8 and (int.from_bytes(au[4:8], "big") >> 1) == (0xF8726FBA >> 1)
        if is_major:
            ms = parse_major_sync(au, 4)
            rep["major_syncs"] += 1
            if not ms.get("checksum_ok", True):
                rep["errors"].append(f"AU {au_idx}: major sync checksum error")
            key = json.dumps({k: v for k, v in ms.items() if k != "checksum_ok"}, sort_keys=True)
            ms_configs[key] += 1
            if first_ms is None:
                first_ms = ms
            num_sub = ms.get("num_substreams", num_sub)
            if ms.get("sample_rate"):
                samples_per_au = 40 * ms["sample_rate"] // (48000 if ms["sample_rate"] % 48000 == 0 else 44100)
            hdr += ms["header_size"]
        if num_sub is None:
            pos += length
            rep["access_units"] += 1
            continue
        b = Bits(au, hdr * 8)
        dir_entries = []
        dsize = 0
        for s in range(num_sub):
            extra = b.get(1)
            nonrestart = b.get(1)
            check = b.get(1)
            b.get(1)
            end = b.get(12) * 2
            dsize += 2
            if extra:
                b.get(16)
                dsize += 2
            if bool(nonrestart) == bool(is_major):
                rep["errors"].append(f"AU {au_idx}: substream {s} nonrestart flag inconsistent")
            dir_entries.append((end, check))
        p = parity(au[:4]) ^ parity(au[hdr: hdr + dsize])
        if ((p >> 4) ^ p) & 0xF != 0xF:
            rep["errors"].append(f"AU {au_idx}: AU header parity error")
        base = hdr + dsize
        start = 0
        for s, (end, check) in enumerate(dir_entries):
            sub = au[base + start: base + end]
            n = len(sub)
            sub_bytes[s] += n
            sub_peak[s] = max(sub_peak[s], n)
            if check and n >= 2:
                if (sub[-2] ^ parity(sub[:-2])) != 0xA9:
                    rep["errors"].append(f"AU {au_idx}: substream {s} parity error")
                # mlpdec: ff_mlp_checksum8(buf, len - 2) == last byte
                if checksum8(sub[:-2]) != sub[-1]:
                    rep["errors"].append(f"AU {au_idx}: substream {s} CRC error")
            if is_major and n:
                try:
                    rh = parse_restart_and_params(sub)
                except IndexError:
                    rh = {"error": "truncated"}
                if "error" in rh:
                    rep["errors"].append(f"AU {au_idx}: substream {s}: {rh['error']}")
                elif "note" in rh:
                    pass
                elif not rh["checksum_ok"]:
                    rep["errors"].append(f"AU {au_idx}: substream {s} restart header checksum error")
                stable = {k: v for k, v in rh.items()
                          if k not in ("output_timing", "lossless_check", "noisegen_seed", "checksum_ok")}
                rh_configs.setdefault(s, Counter())[json.dumps(stable, sort_keys=True)] += 1
                first_rh.setdefault(s, rh)
                if all_restarts:
                    restarts.append({"au": au_idx, "substream": s, **rh})
            start = end
        au_peak = max(au_peak, length)
        total += length
        rep["access_units"] += 1
        pos += length
    if pos != len(data):
        rep["errors"].append(f"{len(data) - pos} trailing bytes")
    rep["major_sync"] = first_ms
    rep["major_sync_variants"] = len(ms_configs)
    rep["substreams"] = []
    sr = (first_ms or {}).get("sample_rate")
    for s in sorted(first_rh):
        rh = first_rh[s]
        entry = {"index": s, "restart_header_variants": len(rh_configs[s]), "first_restart": rh}
        if sr and samples_per_au:
            aus_per_s = sr / samples_per_au
            entry["avg_kbps"] = round(sub_bytes[s] * 8 / (rep["access_units"] / aus_per_s) / 1000, 1)
            entry["peak_kbps_single_au"] = round(sub_peak[s] * 8 * aus_per_s / 1000, 1)
        if "ch_assign" in rh and first_ms and "channel_arrangement8" in first_ms:
            entry["presentation_channels"] = rh["max_matrix_channel"] + 1
        rep["substreams"].append(entry)
    if sr and samples_per_au and rep["access_units"]:
        aus_per_s = sr / samples_per_au
        rep["duration_s"] = round(rep["access_units"] / aus_per_s, 3)
        rep["avg_kbps"] = round(total * 8 / rep["duration_s"] / 1000, 1)
        rep["peak_kbps_single_au"] = round(au_peak * 8 * aus_per_s / 1000, 1)
    if all_restarts:
        rep["restarts"] = restarts
    rep["error_count"] = len(rep["errors"])
    rep["errors"] = rep["errors"][:50]
    return rep


def load(path: str, ffmpeg: str) -> bytes:
    with open(path, "rb") as f:
        head = f.read(4)
    if head == b"\x1aE\xdf\xa3" or not path.lower().endswith((".thd", ".truehd", ".mlp")):
        with tempfile.TemporaryDirectory() as td:
            out = os.path.join(td, "s.thd")
            subprocess.run([ffmpeg, "-v", "error", "-i", path, "-map", "0:a:0", "-c", "copy",
                            "-f", "truehd", out], check=True)
            with open(out, "rb") as f:
                return f.read()
    with open(path, "rb") as f:
        return f.read()


def print_text(rep: dict) -> None:
    ms = rep["major_sync"] or {}
    print(f"access units: {rep['access_units']}  major syncs: {rep['major_syncs']}  "
          f"duration: {rep.get('duration_s')} s  avg: {rep.get('avg_kbps')} kbps  "
          f"peak AU: {rep.get('peak_kbps_single_au')} kbps")
    print(f"major sync variants: {rep['major_sync_variants']}")
    for k in ("stream_type", "sample_rate", "num_substreams", "substream_info", "extended_substream_info",
              "multichannel_type6ch", "multichannel_type8ch", "ch2_presentation_mod",
              "ch6_presentation_mod", "ch8_presentation_mod", "flags", "is_vbr", "peak_bitrate_bps",
              "ch2_control_enabled", "ch6_control_enabled", "ch8_control_enabled",
              "ch6_source_format", "ch8_source_format", "ch8_dialnorm", "ch8_mixlevel",
              "extra_channel_meaning_present", "header_size", "checksum_ok"):
        if k in ms:
            print(f"  {k}: {ms[k]}")
    for k in ("channel_arrangement6", "channel_arrangement8"):
        if k in ms:
            a = ms[k]
            print(f"  {k}: {a['code']:#x} {'+'.join(a['groups'])} -> {' '.join(a['channels'])}")
    for s in rep["substreams"]:
        rh = s["first_restart"]
        print(f"substream {s['index']}: avg {s.get('avg_kbps')} kbps, restart variants {s['restart_header_variants']}")
        if "error" in rh:
            print(f"  ERROR {rh['error']}")
            continue
        if "note" in rh:
            print(f"  sync {rh['sync']}: {rh['note']}")
            continue
        print(f"  sync {rh['sync']}  channels {rh['min_channel']}..{rh['max_channel']}  "
              f"max_matrix_channel {rh['max_matrix_channel']}  noise_shift {rh['noise_shift']}  "
              f"max_output_bits {rh['max_output_bits']}  ch_assign {rh['ch_assign']}  "
              f"checksum_ok {rh['checksum_ok']}")
        mats = rh.get("matrices")
        if isinstance(mats, list):
            print(f"  {len(mats)} primitive matrices:")
            for m in mats:
                extra = f" noise_shift {m['noise_shift']}" if "noise_shift" in m else ""
                print(f"    out ch{m['out_ch']} frac_bits {m['frac_bits']} lsb_bypass {m['lsb_bypass']}{extra}: {m['coeff']}")
        else:
            print(f"  matrices: {mats}")
    print(f"errors: {rep['error_count']}")
    for e in rep["errors"]:
        print(f"  {e}")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("file")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--all-restarts", action="store_true")
    ap.add_argument("--ffmpeg", default=os.environ.get("FFMPEG", "ffmpeg"))
    a = ap.parse_args()
    rep = inspect(load(a.file, a.ffmpeg), a.all_restarts)
    if a.json:
        json.dump(rep, sys.stdout, indent=1)
        print()
    else:
        print_text(rep)
    return 1 if rep["error_count"] else 0


if __name__ == "__main__":
    sys.exit(main())
