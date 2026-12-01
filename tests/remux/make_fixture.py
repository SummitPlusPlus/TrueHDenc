#!/usr/bin/env python3
"""Build the remux fixture: a short MKV with what real disc rips carry.

The conversion engine copies every stream of a film into a new file and adds
the new audio tracks. This file is the test that nothing else changes on the
way. It holds, in one Matroska file:

- HEVC 10-bit video with HDR10 colour data and Dolby Vision profile 8.1
  (an RPU NAL unit in every access unit, and the dvcC configuration that
  mkvmerge writes for it);
- a DTS 5.1 track (FFmpeg's DTS core encoder on a generated signal, a
  different tone in each channel) and a second audio track (AC-3) marked as
  commentary;
- PGS subtitles (one forced), SubRip and ASS subtitles;
- a font as attachment, chapters in two languages, global and track tags;
- IETF language tags that ISO 639-2 cannot express (es-419, pt-BR, zh-Hant).

The Dolby Vision RPUs are written here from the syntax in ETSI GS CCM 001 /
the dovi_tool documentation: an identity mapping, no display metadata. They
are enough for mkvmerge to recognise profile 8.1 and for FFmpeg to parse them;
no player is expected to grade with them.

Every stream is generated here: the file holds no disc audio or video.

Usage: make_fixture.py OUT_DIR
Needs: ffmpeg with libx265 and the dca and ac3 encoders, mkvmerge.
"""

from __future__ import annotations

import argparse
import os
import struct
import subprocess
import sys
from pathlib import Path

SECONDS = 4
FPS = (24000, 1001)


# --- bit writer -------------------------------------------------------------


class Bits:
    def __init__(self) -> None:
        self.bits: list[int] = []

    def u(self, n: int, v: int) -> None:
        for i in range(n - 1, -1, -1):
            self.bits.append((v >> i) & 1)

    def ue(self, v: int) -> None:
        v += 1
        n = v.bit_length()
        self.u(n - 1, 0)
        self.u(n, v)

    def se(self, v: int) -> None:
        self.ue(2 * v - 1 if v > 0 else -2 * v)

    def align(self) -> None:
        while len(self.bits) % 8:
            self.bits.append(0)

    def bytes(self) -> bytes:
        assert len(self.bits) % 8 == 0
        out = bytearray()
        for i in range(0, len(self.bits), 8):
            b = 0
            for bit in self.bits[i : i + 8]:
                b = (b << 1) | bit
            out.append(b)
        return bytes(out)


def crc32_mpeg2(data: bytes) -> int:
    crc = 0xFFFFFFFF
    for byte in data:
        crc ^= byte << 24
        for _ in range(8):
            crc = ((crc << 1) ^ 0x04C11DB7) if crc & 0x80000000 else (crc << 1)
            crc &= 0xFFFFFFFF
    return crc


def dovi_rpu_p81() -> bytes:
    """One Dolby Vision RPU for profile 8.1 (10-bit PQ base layer, no EL)."""
    b = Bits()
    b.u(8, 25)  # rpu_nal_prefix
    b.u(6, 2)  # rpu_type
    b.u(11, 18)  # rpu_format
    b.u(4, 1)  # vdr_rpu_profile
    b.u(4, 0)  # vdr_rpu_level
    b.u(1, 1)  # vdr_seq_info_present_flag
    b.u(1, 0)  # chroma_resampling_explicit_filter_flag
    b.u(2, 0)  # coefficient_data_type: fixed point
    denom = 23
    b.ue(denom)  # coefficient_log2_denom
    b.u(2, 1)  # vdr_rpu_normalized_idc
    b.u(1, 0)  # bl_video_full_range_flag
    b.ue(2)  # bl_bit_depth_minus8
    b.ue(2)  # el_bit_depth_minus8
    b.ue(4)  # vdr_bit_depth_minus8
    b.u(1, 0)  # spatial_resampling_filter_flag
    b.u(3, 0)  # reserved_zero_3bits
    b.u(1, 0)  # el_spatial_resampling_filter_flag
    b.u(1, 1)  # disable_residual_flag (no enhancement layer: profile 8)
    b.u(1, 0)  # vdr_dm_metadata_present_flag
    b.u(1, 0)  # use_prev_vdr_rpu_flag
    b.ue(0)  # vdr_rpu_id
    b.ue(0)  # mapping_color_space
    b.ue(0)  # mapping_chroma_format_idc
    for _ in range(3):
        b.ue(0)  # num_pivots_minus2: one segment
        b.u(10, 0)  # pred_pivot_value[0]
        b.u(10, 1023)  # pred_pivot_value[1] (delta from the previous)
    b.ue(0)  # num_x_partitions_minus1
    b.ue(0)  # num_y_partitions_minus1
    for _ in range(3):  # rpu_data_mapping: identity polynomial per component
        b.ue(0)  # mapping_idc: polynomial
        b.ue(0)  # poly_order_minus1: linear
        b.u(1, 0)  # linear_interp_flag
        for coef in (0, 1):
            b.se(coef)  # poly_coef_int
            b.u(denom, 0)  # poly_coef
    b.align()
    body = b.bytes()
    crc = crc32_mpeg2(body[1:])
    return body + struct.pack(">I", crc) + b"\x80"


def nal_escape(payload: bytes) -> bytes:
    out = bytearray()
    zeros = 0
    for byte in payload:
        if zeros >= 2 and byte <= 3:
            out.append(3)
            zeros = 0
        out.append(byte)
        zeros = zeros + 1 if byte == 0 else 0
    return bytes(out)


def split_nals(data: bytes) -> list[bytes]:
    """Annex B stream -> NAL units without start codes."""
    starts = []
    i = 0
    while True:
        j = data.find(b"\x00\x00\x01", i)
        if j < 0:
            break
        starts.append(j + 3)
        i = j + 3
    nals = []
    for k, s in enumerate(starts):
        end = starts[k + 1] - 3 if k + 1 < len(starts) else len(data)
        nal = data[s:end]
        while nal.endswith(b"\x00") and k + 1 < len(starts):
            nal = nal[:-1]
        nals.append(nal)
    return nals


def add_rpus(hevc: bytes) -> bytes:
    """Append an RPU NAL (type 62) as the last NAL of every access unit.

    x265 runs with aud=1, so every access unit starts with an AUD (type 35)."""
    rpu = b"\x7c\x01" + nal_escape(dovi_rpu_p81())
    out = bytearray()
    first = True
    for nal in split_nals(hevc):
        typ = (nal[0] >> 1) & 0x3F
        if typ == 35 and not first:
            out += b"\x00\x00\x00\x01" + rpu
        first = False
        out += b"\x00\x00\x00\x01" + nal
    out += b"\x00\x00\x00\x01" + rpu
    return bytes(out)


# --- PGS ---------------------------------------------------------------------


def pgs_segment(pts: int, typ: int, payload: bytes) -> bytes:
    return b"PG" + struct.pack(">IIBH", pts, 0, typ, len(payload)) + payload


def pgs_rle(width: int, height: int, colour_of) -> bytes:
    out = bytearray()
    for y in range(height):
        x = 0
        while x < width:
            c = colour_of(x, y)
            n = 1
            while x + n < width and colour_of(x + n, y) == c and n < 16383:
                n += 1
            if c != 0 and n <= 2:
                out += bytes([c]) * n
            elif c == 0:
                out += bytes([0, n]) if n < 64 else bytes([0, 0x40 | (n >> 8), n & 0xFF])
            else:
                out += bytes([0, 0x80 | n, c]) if n < 64 else bytes([0, 0xC0 | (n >> 8), n & 0xFF, c])
            x += n
        out += b"\x00\x00"
    return bytes(out)


def pgs_display_set(start: float, end: float, number: int, w: int, h: int) -> bytes:
    """One subtitle: a box with a stripe pattern, shown from start to end."""
    ow, oh, ox, oy = 160, 24, (w - 160) // 2, h - 40
    pts_on, pts_off = round(start * 90000), round(end * 90000)
    rle = pgs_rle(ow, oh, lambda x, y: 0 if (x // 8 + y // 6 + number) % 3 == 0 else 1 + (x // 40) % 2)
    pcs = struct.pack(">HHBHBBBB", w, h, 0x10, number * 2, 0x80, 0, 0, 1)
    pcs += struct.pack(">HBBHH", 0, 0, 0, ox, oy)
    wds = struct.pack(">BBHHHH", 1, 0, ox, oy, ow, oh)
    pds = struct.pack(">BB", 0, 0) + bytes([1, 235, 128, 128, 255, 2, 81, 90, 240, 255])
    ods_data = struct.pack(">HH", ow, oh) + rle
    ods = struct.pack(">HBB", 0, 0, 0xC0) + len(ods_data).to_bytes(3, "big") + ods_data
    on = (
        pgs_segment(pts_on, 0x16, pcs)
        + pgs_segment(pts_on, 0x17, wds)
        + pgs_segment(pts_on, 0x14, pds)
        + pgs_segment(pts_on, 0x15, ods)
        + pgs_segment(pts_on, 0x80, b"")
    )
    pcs_off = struct.pack(">HHBHBBBB", w, h, 0x10, number * 2 + 1, 0x00, 0, 0, 0)
    off = pgs_segment(pts_off, 0x16, pcs_off) + pgs_segment(pts_off, 0x17, wds) + pgs_segment(pts_off, 0x80, b"")
    return on + off


# --- assembly ----------------------------------------------------------------

SRT = """1
00:00:00,500 --> 00:00:01,800
Erster Untertitel

2
00:00:02,200 --> 00:00:03,500
Zweiter Untertitel
"""

ASS = """[Script Info]
ScriptType: v4.00+
PlayResX: 320
PlayResY: 180

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Caladea,18,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,1,0,2,10,10,10,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:00.40,0:00:01.90,Default,,0,0,0,,{\\i1}Signs{\\i0} and songs
Dialogue: 0,0:00:02.10,0:00:03.60,Default,,0,0,0,,字幕 中文
"""

CHAPTERS = """<?xml version="1.0"?>
<Chapters>
  <EditionEntry>
    <EditionFlagDefault>1</EditionFlagDefault>
    <ChapterAtom>
      <ChapterTimeStart>00:00:00.000000000</ChapterTimeStart>
      <ChapterDisplay><ChapterString>Opening</ChapterString><ChapterLanguage>eng</ChapterLanguage></ChapterDisplay>
      <ChapterDisplay><ChapterString>Anfang</ChapterString><ChapterLanguage>ger</ChapterLanguage></ChapterDisplay>
    </ChapterAtom>
    <ChapterAtom>
      <ChapterTimeStart>00:00:02.000000000</ChapterTimeStart>
      <ChapterDisplay><ChapterString>Ending</ChapterString><ChapterLanguage>eng</ChapterLanguage></ChapterDisplay>
      <ChapterDisplay><ChapterString>Ende</ChapterString><ChapterLanguage>ger</ChapterLanguage></ChapterDisplay>
    </ChapterAtom>
  </EditionEntry>
</Chapters>
"""

TAGS = """<?xml version="1.0"?>
<Tags>
  <Tag><Targets><TargetTypeValue>50</TargetTypeValue></Targets>
    <Simple><Name>TITLE</Name><String>Remux fixture</String></Simple>
    <Simple><Name>DATE_RELEASED</Name><String>2026</String></Simple>
  </Tag>
</Tags>
"""


def run(cmd: list[str]) -> None:
    subprocess.run(cmd, check=True)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("out", type=Path)
    ap.add_argument("--ffmpeg", default=os.environ.get("FFMPEG", "ffmpeg"))
    ap.add_argument("--mkvmerge", default=os.environ.get("MKVMERGE", "mkvmerge"))
    args = ap.parse_args()
    out: Path = args.out
    work = out / "parts"
    work.mkdir(parents=True, exist_ok=True)
    ff = [args.ffmpeg, "-hide_banner", "-v", "error", "-y"]
    w, h = 320, 180

    x265 = (
        "aud=1:repeat-headers=1:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:hdr10=1:"
        "master-display=G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)L(10000000,1):"
        "max-cll=1000,400:log-level=error"
    )
    hevc = work / "video.hevc"
    run(ff + ["-f", "lavfi", "-i", f"testsrc2=s={w}x{h}:r={FPS[0]}/{FPS[1]}:d={SECONDS}"]
        + ["-pix_fmt", "yuv420p10le", "-c:v", "libx265", "-x265-params", x265, "-f", "hevc", str(hevc)])
    dv = work / "video_dv.hevc"
    dv.write_bytes(add_rpus(hevc.read_bytes()))

    # One tone per channel (FL, FR, FC, LFE, SL, SR), so a swapped pair shows.
    tones = "|".join(f"0.25*sin({f}*2*PI*t)" for f in (220, 330, 440, 55, 550, 660))
    dts = work / "dts.dts"
    run(ff + ["-f", "lavfi", "-i", f"aevalsrc={tones}:c=5.1(side):s=48000:d={SECONDS}",
              "-c:a", "dca", "-strict", "-2", "-b:a", "1509k", "-f", "dts", str(dts)])
    ac3 = work / "commentary.ac3"
    run(ff + ["-f", "lavfi", "-i", f"sine=f=440:d={SECONDS}:sample_rate=48000", "-ac", "2", "-c:a", "ac3", "-b:a", "192k", str(ac3)])

    sup = work / "subs.sup"
    sup.write_bytes(pgs_display_set(0.5, 1.8, 0, 1920, 1080) + pgs_display_set(2.2, 3.5, 1, 1920, 1080))
    sup_forced = work / "forced.sup"
    sup_forced.write_bytes(pgs_display_set(1.0, 2.5, 0, 1920, 1080))
    (work / "subs.srt").write_text(SRT, encoding="utf-8")
    (work / "subs.ass").write_text(ASS, encoding="utf-8")
    (work / "chapters.xml").write_text(CHAPTERS, encoding="utf-8")
    (work / "tags.xml").write_text(TAGS, encoding="utf-8")
    font = Path("/usr/share/fonts/truetype/crosextra/Caladea-Regular.ttf")
    if not font.exists():
        font = work / "font.ttf"
        font.write_bytes(b"\x00\x01\x00\x00" + b"\x00" * 60)

    fixture = out / "fixture.mkv"
    run([args.mkvmerge, "-q", "-o", str(fixture), "--title", "Remux fixture",
         "--chapters", str(work / "chapters.xml"), "--global-tags", str(work / "tags.xml"),
         "--attachment-description", "Font for the ASS track", "--attachment-mime-type", "font/ttf",
         "--attach-file", str(font),
         "--language", "0:und", "--default-duration", f"0:{FPS[0]}/{FPS[1]}p", str(dv),
         "--language", "0:es-419", "--track-name", "0:DTS 5.1", "--default-track-flag", "0:yes",
         "--original-flag", "0:yes", str(dts),
         "--language", "0:en", "--track-name", "0:Director's commentary", "--commentary-flag", "0:yes",
         "--default-track-flag", "0:no", str(ac3),
         "--language", "0:pt-BR", "--track-name", "0:Portuguese (Brazil)", "--default-track-flag", "0:no", str(sup),
         "--language", "0:es-419", "--track-name", "0:Forced", "--forced-display-flag", "0:yes", str(sup_forced),
         "--language", "0:de-CH", "--hearing-impaired-flag", "0:yes", "--default-track-flag", "0:no", "--sub-charset", "0:UTF-8", str(work / "subs.srt"),
         "--language", "0:zh-Hant", "--track-name", "0:Signs & songs", "--default-track-flag", "0:no", str(work / "subs.ass")])
    print(fixture)
    return 0


if __name__ == "__main__":
    sys.exit(main())
