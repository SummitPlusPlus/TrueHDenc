#!/usr/bin/env python3
"""Checks for the tools the app ships (docs/APP-PLAN.md, step A2).

The gate: on Windows, our ffmpeg.exe decodes every reference clip to the same
PCM as the Linux build (MD5), and a film-like Matroska file with video,
subtitles, chapters and attachments comes through intact. The app writes its
output with mkvmerge (FFmpeg's Matroska muxer loses BCP 47 language tags and
multi-language chapter names), so "intact" is checked on mkvmerge's output.

  make-test-mkv OUT.mkv [--ffmpeg PATH] [--mkvmerge PATH]
      Build the film-like test file with a full FFmpeg (libx264, libx265; on
      CI the Ubuntu package) and mkvmerge: H.264 and HEVC 10-bit HDR10 video,
      DTS-HD MA, TrueHD and AC-3 audio cut from tests/reference/ by mkvmerge
      (exact audio timestamps, as in real films), SubRip, ASS and PGS
      subtitles (the PGS stream is written here, FFmpeg has no PGS encoder),
      chapters with non-ASCII titles, a font attachment and cover art,
      languages, titles, default, forced, commentary and hearing-impaired flags.
      Without the disc clips (public repository, CI with DTS2TRUEHD_NO_CLIPS=1)
      the audio is generated instead: FLAC 7.1 24-bit, TrueHD 5.1, DTS 5.1,
      AC-3 5.1 and E-AC-3 5.1, made from a test signal by the full FFmpeg.

  fingerprint OUT.json --bin DIR FILE...
      With DIR's ffmpeg and ffprobe: the MD5 of every audio track's decoded
      PCM in the decoder's own sample format (as decoded by default and with
      -flags bitexact), and the MD5 of every packet when the file is read.

  compare EXPECTED.json ACTUAL.json
      Fail if any MD5 differs (file names are matched, folders ignored).

  paths WORKDIR --bin DIR FILE...
      The same fingerprint when the file sits in folders with spaces and
      non-ASCII names, and on Windows in a path longer than 260 characters.

  mux WORKDIR --bin DIR --mkvmerge PATH FILE
      Add a FLAC track (made by DIR's ffmpeg from the first audio track) with
      mkvmerge, as the app does, and fail unless the new track decodes to the
      source's PCM and every original stream keeps its packets, codec
      parameters, flags, language and title, and the chapters and
      attachments are unchanged.
"""

import argparse
import hashlib
import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REF = ROOT / "tests" / "reference"
EXE = ".exe" if os.name == "nt" else ""


def run(cmd, **kw):
    p = subprocess.run([str(c) for c in cmd], capture_output=True, **kw)
    if p.returncode != 0:
        err = (p.stdout or b"").decode("utf-8", "replace")[-2000:] + (p.stderr or b"").decode("utf-8", "replace")
        raise SystemExit(f"failed ({p.returncode}): {' '.join(map(str, cmd))}\n{err[-3000:]}")
    return p


def tools(bindir):
    b = Path(bindir).resolve()
    return b / f"ffmpeg{EXE}", b / f"ffprobe{EXE}"


# --------------------------------------------------------------------------
# PGS (Blu-ray subtitle) writer: FFmpeg can copy PGS but not encode it.


def _seg(kind, payload, pts):
    return b"PG" + struct.pack(">IIBH", pts, pts, kind, len(payload)) + payload


def _rle_line(runs):
    out = bytearray()
    for color, n in runs:
        if color == 0:
            out += bytes([0, n]) if n < 64 else bytes([0, 0x40 | (n >> 8), n & 0xFF])
        else:
            out += bytes([0, 0x80 | n, color]) if n < 64 else bytes([0, 0xC0 | (n >> 8), n & 0xFF, color])
    return bytes(out + b"\x00\x00")


def write_pgs(path, width=1920, height=1080):
    """Three subtitles, each shown for 1.5 s, as a Blu-ray .sup stream."""
    data = bytearray()
    w, h = 400, 60
    for i, start in enumerate((1.0, 3.5, 6.0)):
        pts = int(start * 90000)
        x, y = (width - w) // 2, height - 160
        rle = b"".join(
            _rle_line([(1 + (i + r // 8) % 3, 150), (0, 100), (2 + i % 2, 150)]) for r in range(h)
        )
        pcs = struct.pack(">HHBHBBBB", width, height, 0x10, 2 * i, 0x80, 0, 0, 1)
        pcs += struct.pack(">HBBHH", 0, 0, 0, x, y)
        wds = struct.pack(">BBHHHH", 1, 0, x, y, w, h)
        pds = bytes([0, 0]) + b"".join(
            bytes(e) for e in ((1, 235, 128, 128, 255), (2, 81, 240, 90, 255), (3, 145, 34, 54, 255))
        )
        ods = struct.pack(">HBB", 0, 0, 0xC0) + (len(rle) + 4).to_bytes(3, "big") + struct.pack(">HH", w, h) + rle
        data += _seg(0x16, pcs, pts) + _seg(0x17, wds, pts) + _seg(0x14, pds, pts)
        data += _seg(0x15, ods, pts) + _seg(0x80, b"", pts)
        end = pts + int(1.5 * 90000)
        pcs = struct.pack(">HHBHBBBB", width, height, 0x10, 2 * i + 1, 0x00, 0, 0, 0)
        data += _seg(0x16, pcs, end) + _seg(0x17, wds, end) + _seg(0x80, b"", end)
    Path(path).write_bytes(bytes(data))


def clips_available():
    """The disc clips are not in the public repository or in CI (DTS2TRUEHD_NO_CLIPS=1);
    sessions fetch them with scripts/get-reference-clips.sh."""
    return os.environ.get("DTS2TRUEHD_NO_CLIPS") != "1" and (REF / "sample_7.1_DTS-HD-MA.mka").exists()


def generated_audio(ff, t, seconds):
    """Without the disc clips: one track per decoder the app needs, encoded here from a
    test signal (a different tone and level in every channel, plus noise)."""
    def signal(layout, n):
        tones = "|".join(f"0.25*sin(2*PI*{110 * (k + 1)}*t)+0.02*(random(0)-0.5)" for k in range(n))
        return ["-f", "lavfi", "-i", f"aevalsrc=exprs={tones}:s=48000:c={layout}:d={seconds}"]

    tracks = [
        # lossless 7.1, 24-bit: the source the app turns into TrueHD or FLAC
        ("en", "FLAC 7.1 (generated)", "flac71.flac", signal("7.1", 8),
         ["-c:a", "flac", "-sample_fmt", "s32", "-bits_per_raw_sample", "24"], []),
        ("en-GB", "Dolby TrueHD 5.1 (generated)", "truehd51.thd", signal("5.1(side)", 6),
         ["-c:a", "truehd", "-strict", "-2"], []),
        ("es-419", "DTS 5.1 (generated)", "dts51.dts", signal("5.1(side)", 6),
         ["-c:a", "dca", "-strict", "-2", "-b:a", "1509k"], []),
        ("de", "Dolby Digital 5.1 (generated)", "ac3.ac3", signal("5.1(side)", 6),
         ["-c:a", "ac3", "-b:a", "640k"], ["--commentary-flag", "0:yes"]),
        ("fr", "Dolby Digital Plus 5.1 (generated)", "eac3.eac3", signal("5.1(side)", 6),
         ["-c:a", "eac3", "-b:a", "1024k"], []),
    ]
    out = []
    for lang, name, fname, src, enc, extra in tracks:
        run([ff, "-v", "error", "-y", *src, *enc, t / fname])
        out.append((lang, name, t / fname, extra))
    return out


def make_test_mkv(args):
    out = Path(args.out).resolve()
    ff = args.ffmpeg
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        write_pgs(t / "subs.sup")
        (t / "subs.srt").write_text(
            "1\n00:00:01,000 --> 00:00:03,000\nFirst line, with ä ö ü ß\n\n"
            "2\n00:00:04,000 --> 00:00:06,500\nSecond line\n<i>in italics</i>\n\n", encoding="utf-8")
        (t / "subs.ass").write_text(
            "[Script Info]\nScriptType: v4.00+\nPlayResX: 1920\nPlayResY: 1080\n\n"
            "[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, "
            "BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, "
            "Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n"
            "Style: Default,Test Sans,60,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,40,1\n\n"
            "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n"
            "Dialogue: 0,0:00:02.00,0:00:05.00,Default,,0,0,0,,Erzwungener {\\i1}Untertitel{\\i0}\n",
            encoding="utf-8")
        (t / "chapters.txt").write_text(
            ";FFMETADATA1\ntitle=Test film (DTS2TrueHD)\n"
            "[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=3000\ntitle=Anfang\n"
            "[CHAPTER]\nTIMEBASE=1/1000\nSTART=3000\nEND=6500\ntitle=Kapitel 2 – Größe\n"
            "[CHAPTER]\nTIMEBASE=1/1000\nSTART=6500\nEND=10000\ntitle=第三章\n", encoding="utf-8")
        # Attachment contents only need to be bytes that must survive the copy.
        (t / "TestSans.ttf").write_bytes(hashlib.sha256(b"font").digest() * 2048)
        # A real JPEG: FFmpeg shows image attachments as a cover-art stream.
        run([ff, "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=300x450:rate=1", "-frames:v", "1",
             "-c:v", "mjpeg", "-f", "image2", t / "cover.jpg"])
        dur = "10"
        cmd = [
            ff, "-v", "error", "-y",
            # One second longer than the cut, so mkvmerge finds a key frame to cut at.
            "-f", "lavfi", "-i", f"testsrc2=size=640x360:rate=24000/1001:duration={int(dur) + 1}",
            "-f", "lavfi", "-i", f"testsrc2=size=640x360:rate=24000/1001:duration={int(dur) + 1}",
            "-i", t / "subs.srt", "-i", t / "subs.ass", "-i", t / "subs.sup",
            "-i", t / "chapters.txt",
            "-map", "0:v", "-map", "1:v", "-map", "2:s", "-map", "3:s", "-map", "4:s",
            "-map_metadata", "5", "-map_chapters", "5",
            "-c", "copy", "-g", "48",
            "-c:v:0", "libx264", "-preset", "veryfast", "-crf", "30", "-pix_fmt", "yuv420p",
            "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709",
            "-c:v:1", "libx265", "-preset", "fast", "-crf", "32", "-pix_fmt", "yuv420p10le",
            "-tag:v:1", "hvc1",
            "-x265-params", "log-level=error:hdr10=1:repeat-headers=1:colorprim=bt2020:transfer=smpte2084:"
            "colormatrix=bt2020nc:master-display=G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)"
            "L(10000000,50):max-cll=1000,400",
            "-color_primaries:v:1", "bt2020", "-color_trc:v:1", "smpte2084", "-colorspace:v:1", "bt2020nc",
            "-metadata:s:v:0", "title=H.264 SDR", "-metadata:s:v:1", "title=HEVC 10-bit HDR10",
            "-metadata:s:s:0", "language=eng", "-metadata:s:s:0", "title=English (SRT)",
            "-metadata:s:s:1", "language=ger", "-metadata:s:s:1", "title=Deutsch erzwungen (ASS)",
            "-metadata:s:s:2", "language=eng", "-metadata:s:s:2", "title=English (PGS)",
            "-disposition:v:0", "default", "-disposition:v:1", "0",
            "-disposition:s:0", "0", "-disposition:s:1", "default+forced", "-disposition:s:2", "hearing_impaired",
            "-attach", t / "TestSans.ttf", "-metadata:s:t:0", "mimetype=font/ttf",
            "-metadata:s:t:0", "filename=TestSans.ttf",
            "-attach", t / "cover.jpg", "-metadata:s:t:1", "mimetype=image/jpeg",
            "-metadata:s:t:1", "filename=cover.jpg",
            t / "ffmpeg.mkv",
        ]
        run(cmd)
        # Films come from MakeMKV or mkvmerge, which keep audio timestamps exact (FFmpeg's
        # Matroska muxer rounds each DTS frame's 10.667 ms). So mkvmerge adds the audio,
        # straight from the disc clips, and cuts the whole file to the first 10 seconds.
        if clips_available():
            audio = [
                ("en", "DTS-HD MA 7.1", REF / "sample_7.1_DTS-HD-MA.mka", []),
                ("en-GB", "Dolby TrueHD 7.1", REF / "sample_7.1_TrueHD.mka", []),
                ("de", "Dolby Digital EX", REF / "sample_5.1_AC3_SurroundEX_flagged_640k.ac3",
                 ["--commentary-flag", "0:yes"]),
            ]
        else:
            audio = generated_audio(ff, t, int(dur) + 1)
        # Cut the clips to the first seconds (mkvmerge cannot split FLAC, and the generated
        # audio already has the video's length).
        cut = ["--split", f"parts:00:00:00-00:00:{int(dur):02d}"] if clips_available() else []
        cmd = [args.mkvmerge, "-q", "-o", out, *cut, t / "ffmpeg.mkv"]
        for i, (lang, name, path, extra) in enumerate(audio):
            cmd += ["--language", f"0:{lang}", "--track-name", f"0:{name}",
                    "--default-track-flag", f"0:{'yes' if i == 0 else 'no'}", *extra, path]
        # Video, then the audio tracks, then the subtitles (as on a disc).
        order = ["0:0", "0:1"] + [f"{i + 1}:0" for i in range(len(audio))] + ["0:2", "0:3", "0:4"]
        run(cmd + ["--track-order", ",".join(order)])
    print(f"wrote {out} ({out.stat().st_size} bytes)")


# --------------------------------------------------------------------------
# Fingerprints


PCM = {"s16": "pcm_s16le", "s16p": "pcm_s16le", "s32": "pcm_s32le", "s32p": "pcm_s32le",
       "flt": "pcm_f32le", "fltp": "pcm_f32le", "dbl": "pcm_f64le", "dblp": "pcm_f64le"}


def probe(ffprobe, f, *extra):
    p = run([ffprobe, "-v", "error", "-of", "json", "-show_format", "-show_streams", "-show_chapters",
             "-show_data_hash", "md5", *extra, f])
    return json.loads(p.stdout.decode("utf-8"))


def packets_md5(ffmpeg, f):
    """framemd5 of every packet. Not attachments (no packets) or cover art shown as a video
    stream (the framemd5 muxer wants its size, which needs an image decoder we leave out)."""
    p = run([ffmpeg, "-v", "error", "-nostdin", "-i", f, "-map", "0", "-map", "-0:t", "-map", "-0:v",
             "-map", "0:V?", "-c", "copy",
             "-f", "framemd5", "-"])
    lines = [ln for ln in p.stdout.decode().splitlines() if ln and not ln.startswith("#")]
    return hashlib.md5("\n".join(lines).encode()).hexdigest(), len(lines), lines


def pcm_md5(ffmpeg, f, idx, sample_fmt, bitexact):
    codec = PCM[sample_fmt]
    flags = ["-flags:a", "+bitexact"] if bitexact else []
    p = run([ffmpeg, "-v", "error", "-nostdin", *flags, "-i", f, "-map", f"0:{idx}", "-c:a", codec,
             "-f", "md5", "-"])
    return p.stdout.decode().strip().removeprefix("MD5=")


def fingerprint_file(ffmpeg, ffprobe, f, quiet=False):
    f = Path(f)
    info = probe(ffprobe, f)
    entry = {"audio": {}}
    entry["packets_md5"], entry["packets"], _ = packets_md5(ffmpeg, f)
    for s in info["streams"]:
        if s["codec_type"] != "audio":
            continue
        a = {k: s.get(k) for k in ("codec_name", "profile", "sample_fmt", "sample_rate", "channels",
                                    "channel_layout", "bits_per_raw_sample")}
        a["pcm_md5"] = pcm_md5(ffmpeg, f, s["index"], s["sample_fmt"], False)
        a["pcm_md5_bitexact"] = pcm_md5(ffmpeg, f, s["index"], s["sample_fmt"], True)
        entry["audio"][str(s["index"])] = a
        if not quiet:
            print(f"{f.name} #{s['index']} {a['codec_name']} {a['sample_fmt']} {a['channel_layout']}: "
                  f"{a['pcm_md5']} / bitexact {a['pcm_md5_bitexact']}", flush=True)
    if not quiet:
        print(f"{f.name}: {entry['packets']} packets, {entry['packets_md5']}", flush=True)
    return entry


def fingerprint(args):
    ffmpeg, ffprobe = tools(args.bin)
    result = {"ffmpeg": run([ffmpeg, "-version"]).stdout.decode().splitlines()[0], "files": {}}
    for f in args.files:
        result["files"][Path(f).name] = fingerprint_file(ffmpeg, ffprobe, f)
    Path(args.out).write_text(json.dumps(result, indent=1, ensure_ascii=False), encoding="utf-8")


def compare(args):
    exp = json.loads(Path(args.expected).read_text(encoding="utf-8"))
    act = json.loads(Path(args.actual).read_text(encoding="utf-8"))
    print(f"expected: {exp['ffmpeg']}\nactual:   {act['ffmpeg']}")
    bad = 0
    checked = 0
    for name, e in exp["files"].items():
        a = act["files"].get(name)
        if a is None:
            print(f"MISSING {name}")
            bad += 1
            continue
        checked += 1
        if e["packets_md5"] != a["packets_md5"]:
            print(f"DIFF {name}: packets read differently")
            bad += 1
        for idx, ea in e["audio"].items():
            aa = a["audio"].get(idx, {})
            for key in ("pcm_md5", "pcm_md5_bitexact", "sample_fmt", "channel_layout", "profile"):
                ok = ea.get(key) == aa.get(key)
                bad += not ok
                if key.startswith("pcm"):
                    print(f"{'same' if ok else 'DIFF'} {name} #{idx} {ea['codec_name']} "
                          f"{'bitexact' if 'bitexact' in key else 'default '} {ea.get(key)}"
                          + ("" if ok else f" != {aa.get(key)}"))
                elif not ok:
                    print(f"DIFF {name} #{idx} {key}: {ea.get(key)} != {aa.get(key)}")
    print(f"{checked} files compared, {bad} difference(s)")
    sys.exit(1 if bad or not checked else 0)


# --------------------------------------------------------------------------
# Paths as films really have them


def long_path(p):
    p = str(Path(p).resolve())
    return "\\\\?\\" + p if os.name == "nt" and not p.startswith("\\\\?\\") else p


def paths(args):
    """Read and decode each file from awkward folders and names, same result as from a plain path."""
    ffmpeg, ffprobe = tools(args.bin)
    work = Path(args.workdir).resolve()
    work.mkdir(parents=True, exist_ok=True)
    failed = 0
    for f in map(Path, args.files):
        want = fingerprint_file(ffmpeg, ffprobe, f, quiet=True)
        odd = work / "Filme & Serien – Größe" / "日本語 «Test»"
        odd.mkdir(parents=True, exist_ok=True)
        cases = [odd / f"{f.stem} – Prüfung ½{f.suffix}"]
        shutil.copyfile(f, cases[0])
        if os.name == "nt":
            deep = Path(long_path(work)) / "Ein sehr langer Ordnername für Filme und Serien"
            while len(str(deep)) < 300:
                deep = deep / "Noch ein Unterordner mit einem langen Namen"
            os.makedirs(deep, exist_ok=True)
            shutil.copyfile(f, deep / f.name)
            # FFmpeg gets the plain path, as the app would pass it.
            cases.append(Path(str(deep / f.name).removeprefix("\\\\?\\")))
        for c in cases:
            got = fingerprint_file(ffmpeg, ffprobe, c, quiet=True)
            label = f"{f.name} from a {len(str(c))}-character path with non-ASCII names"
            if got == want:
                print(f"same {label}")
            else:
                failed += 1
                print(f"DIFF {label}")
    print(f"{failed} path check(s) failed")
    sys.exit(1 if failed else 0)


# --------------------------------------------------------------------------
# mkvmerge writes the app's output file


def stream_view(ffmpeg, ffprobe, f):
    """Per stream: what must survive a remux, with the MD5 of its packets (and of its PCM)."""
    info = probe(ffprobe, f)
    out = []
    for s in info["streams"]:
        if s["codec_type"] == "attachment" or s.get("disposition", {}).get("attached_pic"):
            continue
        text = s["codec_name"] in ("subrip", "ass", "ssa", "webvtt", "text", "mov_text")
        # Packets as stored (ffprobe, not framemd5: the ffmpeg CLI rewrites timestamps on the
        # way to a muxer). pts and duration in the stream's time base, payload MD5. Text
        # subtitles are compared separately with line ends normalised: mkvmerge writes CRLF.
        p = run([ffprobe, "-v", "error", "-select_streams", str(s["index"]), "-show_entries",
                 "packet=pts,duration,size,data_hash", "-show_data_hash", "MD5", "-of", "csv=p=0", f])
        lines = []
        for ln in p.stdout.decode().splitlines():
            pts, dur, size, md5 = ln.split(",")[:4]
            lines.append((int(pts) if pts.lstrip("-").isdigit() else None,
                          int(dur) if dur.isdigit() else None, "text" if text else size, "text" if text else md5))
        v = {k: s.get(k) for k in ("codec_type", "codec_name", "profile", "extradata_hash", "width", "height",
                                    "pix_fmt", "color_primaries", "color_transfer", "color_space",
                                    "sample_fmt", "sample_rate", "channels", "channel_layout")}
        v["disposition"] = {k: d for k, d in s.get("disposition", {}).items()
                            if k in ("default", "forced", "hearing_impaired", "visual_impaired", "comment",
                                     "original")}
        v["language"] = s.get("tags", {}).get("language")
        v["title"] = s.get("tags", {}).get("title")
        v["side_data"] = sorted(d.get("side_data_type", "") for d in s.get("side_data_list", []))
        v["packets"] = lines
        v["packet_count"] = len(lines)
        if text:
            v["text"] = text_payloads(ffmpeg, f, s["index"])
        if s["codec_type"] == "audio":
            v["pcm_md5"] = pcm_md5(ffmpeg, f, s["index"], s["sample_fmt"], True)
        out.append(v)
    chapters = [(c["start_time"], c["end_time"], c.get("tags", {}).get("title")) for c in info.get("chapters", [])]
    return out, chapters


def text_payloads(ffmpeg, f, idx):
    """A text subtitle track's events as SubRip, line ends normalised."""
    q = run([ffmpeg.parent / f"ffprobe{EXE}", "-v", "error", "-select_streams", str(idx), "-show_packets",
             "-show_data", "-of", "json", f])
    out = []
    for pk in json.loads(q.stdout.decode())["packets"]:
        hexdump = "".join(ln[10:49].replace(" ", "") for ln in pk.get("data", "").splitlines())
        out.append(bytes.fromhex(hexdump).replace(b"\r\n", b"\n").rstrip(b"\n"))
    return [hashlib.md5(b).hexdigest() for b in out]


def same_packets(a, b, tol=2):
    """Same payloads in the same order; timestamps may move by up to 2 ms. In a file with
    the usual 1 ms time base, mkvmerge re-derives DTS timestamps from the sample count
    (10.667 ms a frame) and rounds again, which moves some by 2 ms (seen with v82)."""
    if len(a) != len(b):
        return False
    def near(x, y):
        return x == y or (x is not None and y is not None and abs(x - y) <= tol)

    return all(x[2:] == y[2:] and near(x[0], y[0]) and near(x[1], y[1]) for x, y in zip(a, b))


def attachments(ffmpeg, f, d):
    shutil.rmtree(d, ignore_errors=True)
    d.mkdir(parents=True)
    subprocess.run([str(ffmpeg), "-v", "error", "-nostdin", "-y", "-dump_attachment:t", "", "-i",
                    str(Path(f).resolve())], cwd=d, capture_output=True)
    return {p.name: hashlib.md5(p.read_bytes()).hexdigest() for p in d.iterdir()}


def mux(args):
    """Add a FLAC track with mkvmerge as the app does; everything else must stay as it was."""
    ffmpeg, ffprobe = tools(args.bin)
    work = Path(args.workdir).resolve()
    work.mkdir(parents=True, exist_ok=True)
    src = Path(args.file).resolve()
    print(run([args.mkvmerge, "--version"]).stdout.decode().strip())
    flac = work / "new.flac"
    run([ffmpeg, "-v", "error", "-nostdin", "-y", "-flags:a", "+bitexact", "-i", src, "-map", "0:a:0",
         "-c:a", "flac", flac])
    dst = work / f"{src.stem} (DTS2TrueHD).mkv"
    # English messages: the code is "en_US" in the Linux builds and something else in the
    # Windows build, so take it from the program's own list.
    langs = run([args.mkvmerge, "--ui-language", "list"]).stdout.decode("utf-8", "replace").split()
    ui = next(c for c in ("en", "en_US", "en_GB") if c in langs)
    print(f"English UI code: {ui}")
    p = subprocess.run([str(args.mkvmerge), "--gui-mode", "--ui-language", ui, "-o", str(dst), str(src),
                        "--language", "0:es-419", "--track-name", "0:FLAC 7.1 (Prüfung)",
                        "--default-track-flag", "0:no", str(flac)], capture_output=True)
    if p.returncode not in (0, 1):  # 1 = finished with warnings
        raise SystemExit(f"mkvmerge failed ({p.returncode}):\n{p.stdout.decode('utf-8', 'replace')}")
    sv, sc = stream_view(ffmpeg, ffprobe, src)
    dv, dc = stream_view(ffmpeg, ffprobe, dst)
    problems = []
    new = [v for v in dv if v["codec_name"] == "flac" and v["title"] == "FLAC 7.1 (Prüfung)"]
    kept = [v for v in dv if v not in new]
    first_audio = next(v for v in sv if v["codec_type"] == "audio")
    if len(new) != 1:
        problems.append(f"the new FLAC track is missing ({len(new)} found)")
    elif first_audio["sample_fmt"] in ("s16", "s16p", "s32", "s32p") and new[0]["pcm_md5"] != first_audio["pcm_md5"]:
        problems.append("the new FLAC track does not decode to the source track's PCM")
    if len(kept) != len(sv):
        problems.append(f"{len(sv)} streams in, {len(kept)} original streams out")
    for i, (a, b) in enumerate(zip(sv, kept)):
        for k in a:
            if k == "packets":
                if not same_packets(a[k], b[k]):
                    first = next((j for j, (x, y) in enumerate(zip(a[k], b[k])) if x != y), None)
                    problems.append(f"stream {i} ({a['codec_name']}, {a['title']}): packets differ "
                                    f"(first at {first}: {a[k][first] if first is not None else ''} -> "
                                    f"{b[k][first] if first is not None else ''})")
            elif a[k] != b.get(k):
                problems.append(f"stream {i} ({a['codec_name']}, {a['title']}): {k} {a[k]!r} -> {b.get(k)!r}")
    if sc != dc:
        problems.append(f"chapters {sc} -> {dc}")
    ai, ao = attachments(ffmpeg, src, work / "att-in"), attachments(ffmpeg, dst, work / "att-out")
    if ai != ao:
        problems.append(f"attachments {ai} -> {ao}")
    for v in sv:
        print(f"  {v['codec_type']:9} {v['codec_name']:18} {v['packet_count']:6} packets "
              f"{'+ PCM ' if 'pcm_md5' in v else ''}{v['title']!r}")
    print(f"  {len(sc)} chapters, {len(ai)} attachments")
    for p in problems:
        print(f"CHANGED {p}")
    print("everything kept, new track bit-exact" if not problems else f"{len(problems)} problem(s)")
    sys.exit(1 if problems else 0)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("make-test-mkv")
    p.add_argument("out")
    p.add_argument("--ffmpeg", default="ffmpeg")
    p.add_argument("--mkvmerge", default="mkvmerge")
    p.set_defaults(func=make_test_mkv)
    p = sub.add_parser("fingerprint")
    p.add_argument("out")
    p.add_argument("--bin", required=True)
    p.add_argument("files", nargs="+")
    p.set_defaults(func=fingerprint)
    p = sub.add_parser("compare")
    p.add_argument("expected")
    p.add_argument("actual")
    p.set_defaults(func=compare)
    p = sub.add_parser("paths")
    p.add_argument("workdir")
    p.add_argument("--bin", required=True)
    p.add_argument("files", nargs="+")
    p.set_defaults(func=paths)
    p = sub.add_parser("mux")
    p.add_argument("workdir")
    p.add_argument("--bin", required=True)
    p.add_argument("--mkvmerge", required=True)
    p.add_argument("file")
    p.set_defaults(func=mux)
    a = ap.parse_args()
    a.func(a)


if __name__ == "__main__":
    main()
