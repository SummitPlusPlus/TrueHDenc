#!/usr/bin/env python3
"""Header-only edits of a raw TrueHD stream, for hardware test clips.

Changes only what a TrueHD decoder reads from the major sync and the access
unit header; the coded audio of the substreams that are kept is copied byte
for byte. Every edited major sync gets a fresh major_sync_info CRC, and every
access unit whose substream directory changes gets a fresh check nibble.

Operations (any combination, applied in this order):

  --keep-substreams N     drop substreams N and above from every access unit
                          (directory entry and data); sets `substreams` to N.
                          With N=2 the 8-channel presentation becomes a copy of
                          the 6-channel one: 8ch assignment, modifier,
                          multichannel type, control flag, dialnorm, mix level
                          and source format are copied from the 6ch fields, and
                          peak_data_rate is recomputed from the remaining sizes.
  --substream-info HEX    write this substream_info byte (e.g. 0x3c)
  --zero-metadata         presentation modifiers and the whole channel_meaning
                          block set to 0, as FFmpeg-derived encoders write them
  --keep-drc-gain         with --zero-metadata: keep drc_start_up_gain, so it
                          stays consistent with the DRC words already in the
                          substream directory
  --metadata-from FILE    presentation modifiers and channel_meaning copied from
                          the first major sync of another raw .thd stream

Field positions follow the Dolby TrueHD high-level bitstream description
(2018), section 4.2, and FFmpeg's mlp_parse.c / mlpenc.c.

Usage: thd_patch.py IN.thd OUT.thd [operations]
"""
from __future__ import annotations

import argparse
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from thd_inspect import checksum16, parity  # noqa: E402

MAJOR_SYNC = 0xF8726FBA
MS_LEN = 28  # without extra channel meaning; streams with it are refused


class BitField:
    """Read/write big-endian bit fields inside a bytearray."""

    def __init__(self, buf: bytearray, base: int):
        self.buf, self.base = buf, base

    def get(self, bitpos: int, n: int) -> int:
        v = 0
        for i in range(bitpos, bitpos + n):
            byte = self.buf[self.base + (i >> 3)]
            v = (v << 1) | ((byte >> (7 - (i & 7))) & 1)
        return v

    def set(self, bitpos: int, n: int, v: int) -> None:
        assert 0 <= v < (1 << n), (v, n)
        for k, i in enumerate(range(bitpos, bitpos + n)):
            bit = (v >> (n - 1 - k)) & 1
            idx = self.base + (i >> 3)
            m = 1 << (7 - (i & 7))
            self.buf[idx] = (self.buf[idx] | m) if bit else (self.buf[idx] & ~m)


# Bit offsets inside the 28-byte TrueHD major sync (offset 0 = first sync byte).
F = {
    "mc_type6": (36, 1), "mc_type8": (37, 1),
    "ch2_mod": (40, 2), "ch6_mod": (42, 2), "ca6": (44, 5), "ch8_mod": (49, 2), "ca8": (51, 13),
    "flags": (80, 16), "vbr": (112, 1), "peak": (113, 15),
    "substreams": (128, 4), "ext_info": (134, 2), "substream_info": (136, 8),
    # channel_meaning, bytes 18..25
    "ch2_ctl": (150, 1), "ch6_ctl": (151, 1), "ch8_ctl": (152, 1), "drc_gain": (154, 7),
    "ch2_dn": (161, 6), "ch2_ml": (167, 6), "ch6_dn": (173, 5), "ch6_ml": (178, 6), "ch6_src": (184, 5),
    "ch8_dn": (189, 5), "ch8_ml": (194, 6), "ch8_src": (200, 6), "extra": (207, 1),
}
CHANNEL_MEANING = (144, 64)
MODIFIERS = ("ch2_mod", "ch6_mod", "ch8_mod")


def split_units(data: bytes):
    pos = 0
    while pos + 4 <= len(data):
        length = ((data[pos] << 8 | data[pos + 1]) & 0xFFF) * 2
        if length < 4 or pos + length > len(data):
            raise SystemExit(f"bad access unit length at byte {pos}")
        yield bytearray(data[pos:pos + length])
        pos += length
    if pos != len(data):
        raise SystemExit(f"{len(data) - pos} trailing bytes")


def has_major_sync(au: bytearray) -> bool:
    return len(au) >= 8 and int.from_bytes(au[4:8], "big") >> 1 == MAJOR_SYNC >> 1


def fix_major_sync_crc(au: bytearray) -> None:
    au[4 + 26:4 + 28] = checksum16(bytes(au[4:4 + 26])).to_bytes(2, "little")


def check_nibble_ok(au: bytes, hdr: int, dsize: int) -> bool:
    p = parity(au[:4]) ^ parity(au[hdr:hdr + dsize])
    return ((p >> 4) ^ p) & 0xF == 0xF


def set_check_nibble(au: bytearray, hdr: int, dsize: int) -> None:
    au[0] &= 0x0F
    p = parity(au[:4]) ^ parity(au[hdr:hdr + dsize])
    au[0] |= (((p >> 4) ^ p) & 0xF ^ 0xF) << 4
    assert check_nibble_ok(au, hdr, dsize)


def read_directory(au: bytearray, hdr: int, n: int):
    """Return [(entry bytes, end offset)], directory size."""
    p = hdr
    out = []
    for _ in range(n):
        w = au[p] << 8 | au[p + 1]
        size = 4 if w & 0x8000 else 2
        out.append((bytes(au[p:p + size]), (w & 0xFFF) * 2))
        p += size
    return out, p - hdr


def load_metadata(path: str):
    with open(path, "rb") as f:
        data = f.read()
    for au in split_units(data):
        if has_major_sync(au):
            bf = BitField(au, 4)
            return {k: bf.get(*F[k]) for k in MODIFIERS}, bf.get(*CHANNEL_MEANING)
    raise SystemExit(f"{path}: no major sync")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("inp")
    ap.add_argument("out")
    ap.add_argument("--keep-substreams", type=int)
    ap.add_argument("--substream-info", type=lambda s: int(s, 0))
    ap.add_argument("--zero-metadata", action="store_true")
    ap.add_argument("--keep-drc-gain", action="store_true")
    ap.add_argument("--metadata-from")
    a = ap.parse_args()

    with open(a.inp, "rb") as f:
        units = list(split_units(f.read()))
    meta = load_metadata(a.metadata_from) if a.metadata_from else None

    num_sub = None
    out_units = []
    sizes, timings = [], []
    for au in units:
        major = has_major_sync(au)
        hdr = 4
        if major:
            bf = BitField(au, 4)
            if bf.get(*F["extra"]):
                raise SystemExit("streams with extra channel meaning (Atmos) are not supported")
            num_sub = bf.get(*F["substreams"])
            hdr += MS_LEN
        if num_sub is None:
            raise SystemExit("stream does not start with a major sync")
        directory, dsize = read_directory(au, hdr, num_sub)
        if not check_nibble_ok(au, hdr, dsize):
            raise SystemExit("input has a bad check nibble")
        base = hdr + dsize
        if a.keep_substreams and a.keep_substreams < num_sub:
            keep = a.keep_substreams
            last_end = directory[keep - 1][1]
            if base + directory[-1][1] != len(au):
                raise SystemExit("extra data after the last substream is not supported")
            new_dir = b"".join(e for e, _ in directory[:keep])
            au = bytearray(au[:hdr]) + bytearray(new_dir) + au[base:base + last_end]
            au[0:2] = ((au[0] & 0xF0) << 8 | len(au) // 2).to_bytes(2, "big")
            set_check_nibble(au, hdr, len(new_dir))
        if major:
            bf = BitField(au, 4)
            if a.keep_substreams and a.keep_substreams < num_sub:
                bf.set(*F["substreams"], a.keep_substreams)
                if a.keep_substreams == 2:
                    for s6, s8 in (("mc_type6", "mc_type8"), ("ch6_mod", "ch8_mod"), ("ch6_ctl", "ch8_ctl"),
                                   ("ch6_dn", "ch8_dn"), ("ch6_ml", "ch8_ml"), ("ch6_src", "ch8_src")):
                        bf.set(*F[s8], bf.get(*F[s6]))
                    bf.set(*F["ca8"], bf.get(*F["ca6"]))  # same group bits for L/R, C, LFE, Ls/Rs
            if a.substream_info is not None:
                bf.set(*F["substream_info"], a.substream_info)
            if a.zero_metadata:
                drc = bf.get(*F["drc_gain"])
                for k in MODIFIERS:
                    bf.set(*F[k], 0)
                bf.set(*CHANNEL_MEANING, 0)
                if a.keep_drc_gain:
                    bf.set(*F["drc_gain"], drc)
            if meta:
                mods, cm = meta
                for k in MODIFIERS:
                    bf.set(*F[k], mods[k])
                bf.set(*CHANNEL_MEANING, cm)
        sizes.append(len(au))
        timings.append(au[2] << 8 | au[3])
        out_units.append(au)

    if a.keep_substreams:
        # peak_data_rate: max over n of size[n] / (input_timing[n+1] - input_timing[n]),
        # in 1/16 bit per sample period (Dolby 2018, 2.7 and 4.2.6).
        peak = 0
        for n in range(len(sizes) - 1):
            gap = (timings[n + 1] - timings[n]) & 0xFFFF
            if gap:
                peak = max(peak, -(-sizes[n] * 8 * 16 // gap))
        for au in out_units:
            if has_major_sync(au):
                BitField(au, 4).set(*F["peak"], peak)
        print(f"peak_data_rate code {peak}")

    for au in out_units:
        if has_major_sync(au):
            fix_major_sync_crc(au)
    with open(a.out, "wb") as f:
        for au in out_units:
            f.write(au)
    print(f"wrote {a.out}: {len(out_units)} access units")
    return 0


if __name__ == "__main__":
    sys.exit(main())
