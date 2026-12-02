//! Input/output timing, peak data rate and the decoder FIFO.
//!
//! Model (Dolby 2018, §2.6-2.7): an access unit enters the FIFO at its
//! `input_timing` and its frame is taken out at its output time, which is the
//! restart header's `output_timing` plus one frame per access unit since.
//!
//! On top of the published rules this module checks the schedule Dolby's own
//! encoder writes. Measured on both Dolby reference streams (71,935 of 71,935
//! access units each), every unit arrives as late as two limits allow:
//!
//! ```text
//! input_timing[n] = min(output_time[n] - one frame,
//!                       input_timing[n+1] - ceil(words[n] * 256 / peak_data_rate))
//! ```
//!
//! where the second term is never less than a quarter frame before the next
//! unit (`timing.input-gap`; the two readings agree on Dolby's streams).
//!
//! and `peak_data_rate` is the rate that schedule is held to: over each full
//! reference it equals the highest rate reached, and in any stretch of them
//! it is the second limit for some units.

use crate::check::AuRecord;
use crate::layout::{Class, Layout};
use crate::report::{self as r, map, Report, Value};
use crate::stream::MajorSync;

pub fn analyse(rep: &mut Report, ms: &MajorSync, recs: &[AuRecord], layout: &Layout) {
    let n = recs.len();
    if n == 0 {
        return;
    }
    let spa = ms.samples_per_au() as i64;
    let sr = i64::from(ms.sample_rate.unwrap_or(48_000));
    let limit75 = ms.samples_per_75ms() as i64;

    // Unwrapped input times.
    let mut its = Vec::with_capacity(n);
    its.push(i64::from(recs[0].input_timing));
    for i in 1..n {
        let d = recs[i].input_timing.wrapping_sub(recs[i - 1].input_timing);
        its.push(its[i - 1] + i64::from(d));
    }

    // Output times, anchored at the first restart header.
    let out: Option<Vec<i64>> = recs.iter().position(|x| x.output_timing.is_some()).map(|k| {
        let lat = i64::from(recs[k].output_timing.unwrap().wrapping_sub(recs[k].input_timing));
        let base = its[k] + lat - k as i64 * spa;
        (0..n as i64).map(|i| base + i * spa).collect()
    });

    let mut measured_peak: i64 = 0;
    let mut measured_at = 0usize;
    let (mut gap_min, mut gap_max) = (i64::MAX, 0i64);
    let mut dee_ok = 0usize;
    let mut dee_checked = 0usize;
    let mut dee_first: Option<(usize, i64)> = None;
    // Units that arrive exactly as close to the next one as the declared peak allows.
    let mut peak_limited = 0usize;
    for i in 0..n - 1 {
        let gap = its[i + 1] - its[i];
        let bytes = i64::from(recs[i].bytes);
        let words = bytes / 2;
        let peak = i64::from(recs[i].peak_data_rate);
        if gap == 0 {
            rep.add(
                r::TIMING_GAP_ZERO,
                Some(i + 1),
                None,
                format!("input_timing {} repeats", recs[i + 1].input_timing),
            );
            continue;
        }
        gap_min = gap_min.min(gap);
        gap_max = gap_max.max(gap);
        if bytes * 8 * sr > 18_000_000 * gap {
            rep.add(
                r::TIMING_RATE_LIMIT,
                Some(i),
                None,
                format!(
                    "{bytes} bytes delivered in {gap} samples = {:.3} Mbit/s",
                    (bytes * 8 * sr) as f64 / gap as f64 / 1e6
                ),
            );
        }
        if peak > 0 && words * 256 > gap * peak {
            rep.add(
                r::TIMING_PEAK_EXCEEDED,
                Some(i),
                None,
                format!(
                    "{bytes} bytes in {gap} samples needs peak_data_rate {}, declared {peak}",
                    (words * 256 + gap - 1) / gap
                ),
            );
        }
        if gap < spa / 4 || gap > limit75 {
            rep.add(
                r::TIMING_GAP,
                Some(i + 1),
                None,
                format!("input_timing step {gap} samples (allowed {} to {limit75})", spa / 4),
            );
        }
        let rate = (words * 256 + gap - 1) / gap;
        if rate > measured_peak {
            measured_peak = rate;
            measured_at = i;
        }
        if peak == 0 {
            continue;
        }
        let dur = (words * 256 + peak - 1) / peak;
        peak_limited += usize::from(gap == dur);
        if let Some(out) = &out {
            // Never closer than a quarter frame to the next unit, which
            // `timing.input-gap` asks for. Dolby's rule alone would put a
            // very small unit (digital silence) right before a held-back one
            // closer than that; on Dolby's references, which have no unit
            // that small, both readings give the same times.
            let want = (out[i] - spa).min(its[i + 1] - dur.max(spa / 4));
            dee_checked += 1;
            if its[i] == want {
                dee_ok += 1;
            } else if dee_first.is_none() {
                dee_first = Some((i, want - its[i]));
            }
        }
    }

    let declared = i64::from(ms.peak_data_rate);
    // An excerpt need not contain the unit that reaches the peak, but in
    // Dolby's streams the peak still limits units in it. A peak that is neither
    // reached nor ever the limit is a ceiling the stream was not scheduled to.
    if n > 1 && measured_peak != declared && peak_limited == 0 {
        rep.add(
            r::TIMING_PEAK_MISMATCH,
            Some(measured_at),
            None,
            format!(
                "declared {declared} ({:.3} Mbit/s) limits no access unit, highest rate reached {measured_peak} ({:.3} Mbit/s)",
                (declared * sr) as f64 / 16e6,
                (measured_peak * sr) as f64 / 16e6
            ),
        );
    }
    if let Some((i, late)) = dee_first {
        rep.add(
            r::TIMING_DEE,
            Some(i),
            None,
            format!(
                "{} of {dee_checked} access units arrive at another time than Dolby's encoder would send them \
                 (first: {} samples {})",
                dee_checked - dee_ok,
                late.abs(),
                if late > 0 { "early" } else { "late" }
            ),
        );
    }

    let mut facts: Vec<(&str, Value)> = vec![
        (
            "peak_data_rate declared / reached",
            format!(
                "{declared} / {measured_peak}  ({:.3} / {:.3} Mbit/s)",
                (declared * sr) as f64 / 16e6,
                (measured_peak * sr) as f64 / 16e6
            )
            .into(),
        ),
        (
            "input_timing steps (samples)",
            if gap_max == 0 { "n/a".to_string() } else { format!("{gap_min} to {gap_max}") }.into(),
        ),
    ];

    if let Some(out) = &out {
        let (mut lat_min, mut lat_max) = (i64::MAX, i64::MIN);
        for i in 0..n {
            let lat = out[i] - its[i];
            lat_min = lat_min.min(lat);
            lat_max = lat_max.max(lat);
            if lat < 0 {
                rep.add(r::TIMING_UNDERRUN, Some(i), None, format!("arrives {} samples after its output time", -lat));
            } else if lat < spa {
                rep.add(
                    r::TIMING_LATENCY_LOW,
                    Some(i),
                    None,
                    format!("arrives {lat} samples before its output time, a frame is {spa}"),
                );
            } else if lat > limit75 {
                rep.add(r::TIMING_LATENCY_HIGH, Some(i), None, format!("FIFO delay {lat} samples, 75 ms is {limit75}"));
            }
        }
        if ms.flags & 0x8000 != 0 && lat_min != lat_max {
            rep.add(
                r::TIMING_CONSTANT_DELAY,
                None,
                None,
                format!("FIFO delay ranges from {lat_min} to {lat_max} samples"),
            );
        }
        facts.push((
            "FIFO delay (samples)",
            format!("{lat_min} to {lat_max}  ({:.2} ms max)", lat_max as f64 * 1000.0 / sr as f64).into(),
        ));
        if dee_checked > 0 {
            facts.push(("access units on Dolby's schedule", format!("{dee_ok} of {dee_checked}").into()));
            facts.push(("access units held back by peak_data_rate", peak_limited.into()));
        }

        // FIFO occupancy: a unit's bytes count from its arrival until one frame
        // after its output time (the window truehdd's verifier uses).
        let mut groups: Vec<(String, Vec<usize>, i64, &'static r::Rule, bool)> = Vec::new();
        for p in &layout.presentations {
            if p.copy_of.is_some() || groups.iter().any(|g| g.1 == p.substreams) {
                continue;
            }
            let cap = match p.class {
                Class::Two => 30_000,
                Class::Six => 90_000,
                _ => 120_000,
            };
            groups.push((
                format!("{} decoder", p.class.name()),
                p.substreams.clone(),
                cap,
                r::TIMING_FIFO_PRESENTATION,
                false,
            ));
        }
        groups.push(("whole stream".to_string(), Vec::new(), 120_000, r::TIMING_FIFO, true));
        let mut fifo_facts: Vec<(String, Value)> = Vec::new();
        for (name, set, cap, rule, whole) in groups {
            let size = |x: &AuRecord| -> i64 {
                if whole {
                    i64::from(x.bytes)
                } else {
                    i64::from(x.base_overhead)
                        + set.iter().filter(|&&s| s < 4).map(|&s| i64::from(x.substream_bytes[s])).sum::<i64>()
                }
            };
            let mut head = 0usize;
            let mut depth: i64 = 0;
            let mut max_depth: i64 = 0;
            let mut max_at = 0usize;
            for m in 0..n {
                depth += size(&recs[m]);
                while head < m && out[head] + spa < its[m] {
                    depth -= size(&recs[head]);
                    head += 1;
                }
                if depth > max_depth {
                    max_depth = depth;
                    max_at = m;
                }
            }
            if max_depth > cap {
                rep.add(rule, Some(max_at), None, format!("{name}: {max_depth} bytes buffered, limit {cap}"));
            }
            fifo_facts.push((name, format!("{max_depth} of {cap} bytes").into()));
        }
        facts.push(("FIFO depth (max)", Value::Map(fifo_facts)));
    }
    rep.fact("Timing", map(facts));
}
