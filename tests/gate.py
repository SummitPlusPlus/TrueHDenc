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
    docs/research/step1-bitstream-core.md, section 6). truehdd writes 7.1 in
    TrueHD's channel order (side pair before back pair), FFmpeg in the WAVE
    order of the source; both must hold exactly the source's channels;
  * every presentation decodes to the same PCM in FFmpeg, truehdd and thdcheck,
    and all three returned it;
  * thdcheck reports no error and only warnings named in --allow-warnings
    (by default the two that step 6 of the plan removes);
  * `truehdd verify` reports nothing at all. Its verdict "conformant_off_disc"
    with no diagnostic is accepted and listed: it says the stream is
    conformant but its layout and sample rate are on no disc format (5.1 at
    176.4 kHz is neither Blu-ray nor DVD-Audio), which is no fault in a file;
  * FFmpeg's spdif muxer packs the stream into MAT without a warning;
  * on real audio (the "real" set) a mono, stereo or 5.1 stream is no larger
    than the one FFmpeg's own encoder writes for the same input, and no
    larger than hz-mlp's (harlettizer), where they wrote a lossless one
    (steps 2 and 5 of the plan). FFmpeg's 5.1 streams carry no downmix and
    ours do, which makes that limit the stricter for us. FFmpeg writes no
    7.1, and hz-mlp's 7.1 streams carry no downmix at all (two substreams),
    so for 7.1 our size against hz-mlp's is printed per case and not
    compared;
  * the stream for the PCM of Dolby's own 7.1 reference is at most 1.05
    times the size of Dolby's stream for it (step 5 of the plan; Dolby's
    22,726,444 bytes are in docs/research/step0-test-bench.md, section 3);
  * a 5.1 stream carries a real stereo downmix (step 3 of the plan): the 2ch
    presentation is not the source's front pair, and it equals the downmix
    the encoder documents within 4 steps of the input's own precision (4
    LSBs of 24 for audio that uses all 24 bits; see `downmix_deviation` in
    harness.py). The warning `fold.not-a-downmix` is not in the allowed list,
    so it fails a case like any other;
  * a 7.1 stream (step 4 of the plan) carries a real 5.1 downmix and a real
    stereo downmix: neither is the source's own channels, the stereo one is
    within 4 and the 5.1 one within 8 steps of the input's precision of the
    downmix the encoder documents, and the stream is built like Dolby's own
    7.1 stream: three substreams, `substream_info` 0x7C, sync words 0x31EA,
    0x31EB, 0x31EB, channels 0-1, 2-5 and 6-7, and the 8-channel assignment
    L R C LFE Ls Rs Lrs Rrs.

A case the encoder refuses passes when it had to be refused: audio that cannot
fit TrueHD's 18 Mbit/s even uncompressed-size-wise (full-scale noise, with
channels x rate x bits above the limit), refused with that message, and 7.1
above 96 kHz, which no disc format carries, refused with its own message.

One kind of refusal is listed apart and passes until step 6 of the plan:
full-scale noise whose PCM alone is above 90 % of 18 Mbit/s (7.1 at 88.2 kHz
and 24 bits is 16.9 Mbit/s). It would fit on average, but until the encoder
writes Dolby's arrival schedule every access unit has to stay below the limit
on its own, and the one with the restart headers does not
(docs/research/step3-surround-fold.md, section 4).

The script also prints, for every set, our total size against FFmpeg's and
against hz-mlp's (harlettizer) over the cases each of them encoded losslessly.

Cases of other layouts are ignored: later steps widen --layouts.
"""
import argparse
import gzip
import json
import sys

STEP6_WARNINGS = "timing.dee-schedule,timing.peak-mismatch"
# Largest distance of a 5.1 stream's stereo presentation from the documented
# downmix, in steps of the input's precision: one floor in the fold, one in
# the downmix gain, and one more of each when a bypassed LSB halves the fold.
FOLD_LIMIT = 4
# The same for the 5.1 presentation of a 7.1 stream. A 5.1 front is made from
# two stored sums, each of which may have lost bits to halving, and in the
# loudest intervals the presentation is shifted up one bit after its matrices.
FOLD_LIMIT_6CH = 8
# How Dolby's own 7.1 stream is built (tests/reference/sample_7.1_TrueHD.inspect.txt).
DOLBY_71 = {"num_substreams": 3, "substream_info": "0x7c",
            "arrangement8": ["L", "R", "C", "LFE", "Ls", "Rs", "Lrs", "Rrs"],
            "substreams": [("0x31ea", [0, 1], 1), ("0x31eb", [2, 5], 5), ("0x31eb", [6, 7], 7)]}
# The size gate of step 5: the PCM of Dolby's own 7.1 reference, the bytes of
# Dolby's stream for it (docs/research/step0-test-bench.md, section 3) and how
# much larger ours may be.
DOLBY_71_CASE = "real_7.1_24b_48000_dolby-truehd"
DOLBY_71_BYTES = 22_726_444
DOLBY_71_LIMIT = 1.05


def reasons(r: dict, allowed: set[str]) -> tuple[list[str], list[str]]:
    """Why a case fails the gate, and notes that do not fail it."""
    bad, notes = [], []
    if not r["encode"]["ok"]:
        log = r["encode"].get("log_tail", "")
        raw_rate = r.get("channels", 0) * r.get("rate", 0) * r.get("bits", 0)
        if "exceeds the 18 Mbit/s limit" in log and "white" in r["case"] and raw_rate > 18_000_000:
            return bad, [f"refused: {raw_rate / 1e6:.1f} Mbit/s of noise cannot fit 18 Mbit/s"]
        if "exceeds the 18 Mbit/s limit" in log and "white" in r["case"] and raw_rate > 0.9 * 18_000_000:
            return bad, [f"refused until step 6: {raw_rate / 1e6:.1f} Mbit/s of noise leaves no room for the access "
                         "unit with the restart headers under the placeholder schedule"]
        if "TrueHD carries 7.1 up to 96000 Hz" in log and r["layout"] == "7.1" and r.get("rate", 0) > 96_000:
            return bad, [f"refused: 7.1 at {r['rate']} Hz is on no disc format"]
        return [f"not encoded: {log.strip()[-200:]}"], notes
    st = r.get("strict", {})
    pres = st.get("presentations", {})
    agree = bool(pres.get("agree")) and bool(pres.get("complete"))

    ff = r.get("ffmpeg_full", {})
    if not ff.get("ok") or ff.get("complaints"):
        bad.append(f"FFmpeg does not decode it to the source: {ff.get('why') or ff.get('complaints')}")

    td = r.get("truehdd_full", {})
    # truehdd's 7.1 is in TrueHD's channel order, the source in WAVE order.
    same = td.get("truehd_order") if r["layout"] == "7.1" else td.get("why") == "length differs"
    if not td.get("ok") and not (same and "length_mismatch" not in td):
        extra = td.get("dec_frames", 0) - td.get("src_frames", 0)
        kept = [p.get("truehdd_extra_samples") for p in pres.get("presentations", [])]
        if same and extra > 0 and agree and kept and all(k == extra for k in kept):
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
    if (tv.get("verdict") not in ("conformant", "conformant_off_disc") or any(tv.get("counts", {}).values())
            or tv.get("rules")):
        bad.append(f"truehdd verify: {tv.get('verdict')} {tv.get('rules') or ''}".rstrip())
    elif tv.get("verdict") == "conformant_off_disc":
        notes.append("off disc")

    if not st.get("spdif", {}).get("ok") or st.get("spdif", {}).get("warnings"):
        bad.append("MAT packing warns")

    folds = {"5.1": [("2ch", FOLD_LIMIT)], "7.1": [("2ch", FOLD_LIMIT), ("6ch", FOLD_LIMIT_6CH)]}
    for name, limit in folds.get(r["layout"], []):
        p = r.get("pres_" + name, {})
        dev = p.get("downmix_dev_input_lsb")
        if p.get("status") != "fold":
            bad.append(f"{name} presentation: {p.get('status')}")
        elif dev is None or dev > limit:
            bad.append(f"{name} presentation is {dev} input LSBs from the documented downmix (limit {limit})")
    if r["layout"] == "7.1":
        s = r.get("stream", {})
        built = {"num_substreams": s.get("num_substreams"), "substream_info": s.get("substream_info"),
                 "arrangement8": s.get("arrangement8"),
                 "substreams": [(x.get("sync"), x.get("channels"), x.get("max_matrix_channel"))
                                for x in s.get("substreams", [])]}
        if built != DOLBY_71:
            bad.append(f"not built like Dolby's 7.1: {built}")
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

    failed, warned, noted, refused, folds, off_disc = 0, {}, {}, [], {}, []
    sizes_71: list[str] = []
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
            name = {"ffmpeg": "FFmpeg", "harlettizer": "hz-mlp"}[other]
            if kind == "real" and r["layout"] == "7.1":
                sizes_71.append(f"{r['case']}: {ours} bytes, {ours / theirs:.4f} x {name} without a downmix")
            elif kind == "real" and ours > theirs:
                bad.append(f"larger than {name}'s stream ({ours} against {theirs} bytes)")
        if r["case"] == DOLBY_71_CASE and r["encode"]["ok"]:
            ours = r["size"]["bytes"]
            sizes_71.append(f"{r['case']}: {ours} bytes, {ours / DOLBY_71_BYTES:.4f} x Dolby's own stream "
                            f"(limit {DOLBY_71_LIMIT})")
            if ours > DOLBY_71_LIMIT * DOLBY_71_BYTES:
                bad.append(f"more than {DOLBY_71_LIMIT} x Dolby's stream ({ours} against {DOLBY_71_BYTES} bytes)")
        if bad:
            failed += 1
            print(f"FAIL {r['case']}: " + "; ".join(bad))
        for n in notes:
            if n.startswith("refused"):
                refused.append(f"{r['case']} ({n})")
                continue
            if n == "off disc":
                off_disc.append(r["case"])
                continue
            noted.setdefault(n.split(" samples")[0].rsplit(" ", 1)[0], []).append(r["case"])
        for name, to in (("pres_2ch", "stereo"), ("pres_6ch", "5.1")):
            p = r.get(name, {})
            if "downmix_dev_lsb" in p:
                folds.setdefault((to, r["layout"]), []).append(
                    (p["downmix_dev_input_lsb"], p["downmix_dev_lsb"], p["downmix_dev_itu_db"], r["case"]))
        for rule in r.get("strict", {}).get("thdcheck", {}).get("rules", {}):
            warned.setdefault(rule, []).append(r["case"])

    print(f"gate: {len(cases) - failed} of {len(cases)} {a.encoder} cases ({a.layouts}) meet the gate")
    for (kind, other), (ours, theirs, n) in sorted(totals.items()):
        name = {"ffmpeg": "FFmpeg", "harlettizer": "hz-mlp"}[other]
        print(f"  size, {kind} set, {n} cases {name} also encodes losslessly: "
              f"{ours} bytes, {ours / theirs:.4f} x {name}")
    for line in sizes_71:
        print(f"  size, {line}")
    for rule, where in sorted(warned.items()):
        print(f"  thdcheck {rule}: {len(where)} cases, e.g. {where[0]}")
    for note, where in sorted(noted.items()):
        print(f"  {note} end-of-stream padding: {len(where)} cases ({', '.join(where)})")
    for what in refused:
        print(f"  {what}")
    if off_disc:
        print(f"  truehdd verify: conformant, but on no disc format (layout and rate): {len(off_disc)} cases "
              f"({', '.join(off_disc)})")
    for (to, layout), found in sorted(folds.items()):
        worst = max(found)
        print(f"  {to} downmix of {len(found)} {layout} cases: at most {worst[0]} input LSBs from the documented "
              f"downmix ({worst[3]}); at most {max(f[1] for f in found)} LSBs of 24 bits; "
              f"at most {max(f[2] for f in found)} dB re full scale from the exact weights")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
