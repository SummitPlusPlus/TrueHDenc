#!/usr/bin/env python3
"""Gate check for our encoder, read from a harness results.json.

docs/ENCODER-PLAN.md gives every encoder step a gate. This script is the part
of it the harness can decide, and CI runs it after the harness:

  gate.py RESULTS.json --layouts mono,stereo

For every case of the named layouts that `thdenc` was given, all of this must
hold, or the script exits 1 and names the case and the reason:

  * the stream was written;
  * FFmpeg decodes it to the source, sample for sample;
  * truehdd decodes it to the source. A truehdd decode that is longer than the
    source is accepted when its extra samples are the end-of-stream padding
    and everything before them is identical (truehdd keeps the padding when
    the last access unit carries a restart header; see
    docs/research/step1-bitstream-core.md, section 6);
  * every presentation decodes to the same PCM in FFmpeg, truehdd and thdcheck,
    and all three returned it;
  * thdcheck reports no error and only warnings named in --allow-warnings
    (by default the two that step 6 of the plan removes);
  * `truehdd verify` reports nothing at all;
  * FFmpeg's spdif muxer packs the stream into MAT without a warning;
  * on real audio (the "real" set) the stream is no larger than the one
    FFmpeg's own encoder writes for the same input, where FFmpeg wrote a
    lossless one (step 2 of the plan).

The script also prints, for every set, our total size against FFmpeg's and
against hz-mlp's (harlettizer) over the cases each of them encoded losslessly.

Cases of other layouts are ignored: later steps widen --layouts.
"""
import argparse
import gzip
import json
import sys

STEP6_WARNINGS = "timing.dee-schedule,timing.peak-mismatch"


def reasons(r: dict, allowed: set[str]) -> tuple[list[str], list[str]]:
    """Why a case fails the gate, and notes that do not fail it."""
    bad, notes = [], []
    if not r["encode"]["ok"]:
        return [f"not encoded: {r['encode'].get('log_tail', '').strip()[-200:]}"], notes
    st = r.get("strict", {})
    pres = st.get("presentations", {})
    agree = bool(pres.get("agree")) and bool(pres.get("complete"))

    ff = r.get("ffmpeg_full", {})
    if not ff.get("ok") or ff.get("complaints"):
        bad.append(f"FFmpeg does not decode it to the source: {ff.get('why') or ff.get('complaints')}")

    td = r.get("truehdd_full", {})
    if not td.get("ok"):
        extra = td.get("dec_frames", 0) - td.get("src_frames", 0)
        kept = [p.get("truehdd_extra_samples") for p in pres.get("presentations", [])]
        if td.get("why") == "length differs" and extra > 0 and agree and kept and all(k == extra for k in kept):
            notes.append(f"truehdd keeps {extra} samples of end-of-stream padding")
        else:
            bad.append(f"truehdd does not decode it to the source: {td.get('why')}")

    if not pres.get("agree"):
        bad.append("FFmpeg, truehdd and thdcheck do not decode a presentation to the same PCM")
    elif not pres.get("complete"):
        bad.append("not every decoder returned every presentation")

    tc = st.get("thdcheck", {})
    if tc.get("verdict") not in ("PASS", "PASS WITH WARNINGS") or tc.get("errors", 1) != 0:
        bad.append(f"thdcheck: {tc.get('verdict')}")
    extra_rules = sorted(set(tc.get("rules", {})) - allowed)
    if extra_rules:
        bad.append("thdcheck reports " + ", ".join(extra_rules))

    tv = st.get("truehdd_verify", {})
    if tv.get("verdict") != "conformant" or any(tv.get("counts", {}).values()) or tv.get("rules"):
        bad.append(f"truehdd verify: {tv.get('verdict')} {tv.get('rules') or ''}".rstrip())

    if not st.get("spdif", {}).get("ok") or st.get("spdif", {}).get("warnings"):
        bad.append("MAT packing warns")
    return bad, notes


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("results", help="results.json or results.json.gz written by harness.py")
    ap.add_argument("--encoder", default="thdenc")
    ap.add_argument("--layouts", required=True, help="comma-separated layouts the gate covers")
    ap.add_argument("--allow-warnings", default=STEP6_WARNINGS,
                    help="comma-separated thdcheck rules that may warn [%(default)s]")
    a = ap.parse_args()

    opener = gzip.open if a.results.endswith(".gz") else open
    with opener(a.results, "rt") as f:
        results = json.load(f)
    layouts = set(a.layouts.split(","))
    allowed = {w for w in a.allow_warnings.split(",") if w}
    cases = [r for r in results if r["encoder"] == a.encoder and r["layout"] in layouts]
    if not cases:
        print(f"gate: no {a.encoder} case with layout {a.layouts} in {a.results}", file=sys.stderr)
        return 1

    def lossless_size(case: str, encoder: str) -> int | None:
        """Bytes `encoder` wrote for `case`, if FFmpeg decodes them to the source."""
        for o in results:
            if o["case"] == case and o["encoder"] == encoder and o["encode"]["ok"]:
                ff = o.get("ffmpeg_full", {})
                return o["size"]["bytes"] if ff.get("ok") and not ff.get("complaints") else None
        return None

    failed, warned, noted = 0, {}, {}
    totals: dict[tuple[str, str], list[int]] = {}
    for r in cases:
        bad, notes = reasons(r, allowed)
        kind = r["case"].split("_")[0]
        for other in ("ffmpeg", "harlettizer"):
            theirs = lossless_size(r["case"], other)
            if theirs is None or not r["encode"]["ok"]:
                continue
            ours = r["size"]["bytes"]
            t = totals.setdefault((kind, other), [0, 0, 0])
            t[0] += ours
            t[1] += theirs
            t[2] += 1
            if other == "ffmpeg" and kind == "real" and ours > theirs:
                bad.append(f"larger than FFmpeg's stream ({ours} against {theirs} bytes)")
        if bad:
            failed += 1
            print(f"FAIL {r['case']}: " + "; ".join(bad))
        for n in notes:
            noted.setdefault(n.split(" samples")[0].rsplit(" ", 1)[0], []).append(r["case"])
        for rule in r.get("strict", {}).get("thdcheck", {}).get("rules", {}):
            warned.setdefault(rule, []).append(r["case"])

    print(f"gate: {len(cases) - failed} of {len(cases)} {a.encoder} cases ({a.layouts}) meet the gate")
    for (kind, other), (ours, theirs, n) in sorted(totals.items()):
        name = {"ffmpeg": "FFmpeg", "harlettizer": "hz-mlp"}[other]
        print(f"  size, {kind} set, {n} cases {name} also encodes losslessly: "
              f"{ours} bytes, {ours / theirs:.4f} x {name}")
    for rule, where in sorted(warned.items()):
        print(f"  thdcheck {rule}: {len(where)} cases, e.g. {where[0]}")
    for note, where in sorted(noted.items()):
        print(f"  {note} end-of-stream padding: {len(where)} cases ({', '.join(where)})")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
