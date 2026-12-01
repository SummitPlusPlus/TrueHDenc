#!/usr/bin/env python3
"""Same bytes on every platform: the Windows half of the gate of encoder step 8.

Encodes every WAV file under SAMPLES with THDENC, once on one thread and once
on the default number of threads, and writes one line per file to MANIFEST:

    <sha256 of the stream> <wav file, relative to SAMPLES>

or "refused <exit status>" in place of the hash when the encoder refuses the
input (7.1(wide), noise above 18 Mbit/s). The two runs must give the same
line, or the script fails.

With --expect OTHER_MANIFEST it also compares with a manifest written on
another platform and fails on the first difference: CI writes the manifest
with the Linux build and checks the Windows build against it.

    same-bytes.py THDENC SAMPLES MANIFEST [--expect OTHER] [--jobs N]

Runs on Linux and on Windows (python.org or the GitHub runner's Python).
"""
from __future__ import annotations

import argparse
import concurrent.futures
import hashlib
import os
import subprocess
import sys
import tempfile


def encode(thdenc: str, wav: str, out: str, threads: str | None) -> str:
    cmd = [thdenc, wav, "-o", out] + (["--threads", threads] if threads else [])
    p = subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    if p.returncode != 0:
        return f"refused {p.returncode}"
    with open(out, "rb") as f:
        digest = hashlib.sha256(f.read()).hexdigest()
    os.remove(out)
    return digest


def parse(lines: list[str]) -> dict[str, str]:
    """File name -> hash, or "refused N"."""
    out = {}
    for line in lines:
        if line.startswith("refused "):
            _, code, rel = line.split(" ", 2)
            out[rel] = f"refused {code}"
        elif line.strip():
            digest, rel = line.split(" ", 1)
            out[rel] = digest
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("thdenc")
    ap.add_argument("samples")
    ap.add_argument("manifest")
    ap.add_argument("--expect")
    ap.add_argument("--jobs", type=int, default=2, help="files encoded at the same time (default 2)")
    a = ap.parse_args()

    wavs = sorted(
        os.path.relpath(os.path.join(d, f), a.samples).replace(os.sep, "/")
        for d, _, files in os.walk(a.samples)
        for f in files
        if f.endswith(".wav")
    )
    if not wavs:
        print(f"no .wav files under {a.samples}", file=sys.stderr)
        return 1

    tmp = tempfile.mkdtemp(prefix="same-bytes-")

    def one(i_rel):
        i, rel = i_rel
        src = os.path.join(a.samples, rel)
        single = encode(a.thdenc, src, os.path.join(tmp, f"{i}-1.thd"), "1")
        multi = encode(a.thdenc, src, os.path.join(tmp, f"{i}-n.thd"), None)
        return rel, single, multi

    lines, failures = [], 0
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        for rel, single, multi in pool.map(one, enumerate(wavs)):
            lines.append(f"{single} {rel}")
            if single != multi:
                failures += 1
                print(f"DIFFERS between 1 thread and the default: {rel}: {single} / {multi}")
    with open(a.manifest, "w", newline="\n") as f:
        f.write("\n".join(lines) + "\n")
    refused = sum(1 for line in lines if line.startswith("refused"))
    print(f"{len(lines)} files encoded on 1 and on the default number of threads, "
          f"{len(lines) - refused} streams, {refused} refused; {failures} differ between thread counts")

    if a.expect:
        with open(a.expect, encoding="utf-8") as f:
            want = parse(f.read().splitlines())
        got = parse(lines)
        if set(want) != set(got):
            missing, extra = sorted(set(want) - set(got)), sorted(set(got) - set(want))
            print(f"the file lists differ: {len(missing)} only in {a.expect}, {len(extra)} only here")
            failures += 1
        differ = [rel for rel in sorted(set(want) & set(got)) if want[rel] != got[rel]]
        for rel in differ[:20]:
            print(f"DIFFERS from {a.expect}: {rel}: {want[rel]} / {got[rel]}")
        failures += len(differ)
        print(f"compared with {a.expect}: {len(set(want) & set(got)) - len(differ)} of {len(want)} the same")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
