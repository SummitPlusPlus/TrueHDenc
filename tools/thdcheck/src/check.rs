//! Walks a TrueHD elementary stream access unit by access unit, decodes every
//! presentation it can, and reports every rule the stream breaks.

use std::collections::BTreeSet;

use crate::hires::{Fault, HiresState};
use crate::layout::{self, Class, Layout};
use crate::md5::Md5;
use crate::report::{self as r, map, Report, Rule, Value};
use crate::stream::{self, ConstantFields, MajorSync, FORMAT_SYNC_FBA};
use crate::substream::{rematrix, Findings, Substream, SyncWord, Terminator, MAX_CH, MAX_IN};
use crate::{crc, timing};

pub struct Options {
    /// Examples kept per rule.
    pub max_examples: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self { max_examples: 3 }
    }
}

/// What the timing model needs to know about one access unit.
#[derive(Debug, Clone, Copy, Default)]
pub struct AuRecord {
    pub bytes: u32,
    pub input_timing: u16,
    pub major: bool,
    /// output_timing of the first substream's restart header.
    pub output_timing: Option<u16>,
    pub peak_data_rate: u32,
    /// Bytes outside the substream segments and their directory entries.
    pub base_overhead: u32,
    /// Directory entry + segment bytes per substream.
    pub substream_bytes: [u32; 4],
}

/// A presentation the checker decodes: the substream that completes it and the
/// substreams whose channels it needs, found from the channel ranges.
struct Top {
    substream: usize,
    set: Vec<usize>,
    labels: Vec<String>,
    channels: usize,
    md5: Md5,
    channel_md5: Vec<Md5>,
    samples: u64,
    lossless_checked: usize,
    lossless_failed: usize,
    max_bits_reported: bool,
    /// Output of the current access unit, rows in output order.
    out: Vec<[i32; MAX_CH]>,
    out_len: usize,
}

struct FoldPair {
    lo: usize,
    hi: usize,
    common: Vec<(usize, usize)>,
    extra: Vec<usize>,
    identical: bool,
    extra_active: bool,
    samples: u64,
}

pub fn check(data: &[u8], opts: &Options) -> Report {
    let mut rep = Report::new(opts.max_examples);
    let mut subs: Vec<Substream> = (0..4).map(Substream::new).collect();
    let mut hires: Vec<HiresState> = vec![HiresState::default(); 4];
    // Faults are held back until the end: a stream that never writes the field
    // gets one finding instead of one per six restart headers.
    let mut hires_faults: Vec<Vec<(usize, String)>> = vec![Vec::new(); 4];
    let mut hires_ones = [0usize; 4];
    let mut hires_headers = [0usize; 4];
    // Largest max_shift / max_lsbs / max_bits any restart header declared.
    let mut rh_max = [(0i32, 0u32, 0u32); 4];
    let mut records: Vec<AuRecord> = Vec::new();

    let mut first_ms: Option<MajorSync> = None;
    let mut cur_ms: Option<MajorSync> = None;
    let mut constant: Option<ConstantFields> = None;
    let mut ms_images: BTreeSet<Vec<u8>> = BTreeSet::new();
    let mut major_count = 0usize;
    let mut last_major: Option<usize> = None;
    let mut layout: Option<Layout> = None;
    let mut layout_checked = false;
    let mut tops: Vec<Top> = Vec::new();
    let mut folds: Vec<FoldPair> = Vec::new();
    let mut expected_ot: Option<u16> = None;
    let mut terminated_at: Option<usize> = None;
    let mut undecodable = [0usize; 4];
    let mut dir_reserved = [0usize; 4];
    let mut drc_words = [0usize; 4];
    let mut no_crc = [0usize; 4];
    let mut extra_data_units = 0usize;
    let mut total_segment_bytes = [0u64; 4];
    let mut min_intervals: Vec<usize> = Vec::new();

    let mut pos = 0usize;
    let mut au = 0usize;
    let mut buf = vec![[0i32; MAX_IN]; crate::substream::MAX_FRAME];
    let mut noise = [0i8; 256];

    while pos < data.len() {
        if data.len() - pos < 4 {
            rep.add(r::AU_LENGTH, Some(au), None, format!("{} trailing bytes", data.len() - pos));
            break;
        }
        let length = ((usize::from(data[pos]) << 8 | usize::from(data[pos + 1])) & 0xFFF) * 2;
        if length < 4 || pos + length > data.len() {
            rep.add(
                r::AU_LENGTH,
                Some(au),
                None,
                format!("access_unit_length {} bytes at byte {pos}, {} bytes left", length, data.len() - pos),
            );
            break;
        }
        let unit = &data[pos..pos + length];
        let input_timing = u16::from(unit[2]) << 8 | u16::from(unit[3]);
        let mut header = 4usize;
        let is_major = length >= 8 && u32::from_be_bytes(unit[4..8].try_into().unwrap()) == FORMAT_SYNC_FBA;
        if let Some(t) = terminated_at {
            rep.add(
                r::SEGMENT_TERMINATOR,
                Some(t),
                None,
                "end-of-stream marker found, but more access units follow".into(),
            );
            terminated_at = None;
        }

        if is_major {
            match MajorSync::parse(&unit[4..]) {
                Err(_) => {
                    rep.add(r::AU_LENGTH, Some(au), None, "access unit too short for its major sync".into());
                    pos += length;
                    au += 1;
                    continue;
                }
                Ok(ms) => {
                    check_major_sync(&mut rep, au, &ms);
                    major_count += 1;
                    ms_images.insert(unit[4..4 + ms.size - 2].to_vec());
                    if let Some(prev) = last_major {
                        let gap = au - prev;
                        min_intervals.push(gap);
                        if gap > 128 || (gap < 8 && !(prev == 0 && au == 1)) {
                            rep.add(
                                r::SYNC_INTERVAL,
                                Some(au),
                                None,
                                format!("{gap} access units after the previous major sync"),
                            );
                        }
                    }
                    last_major = Some(au);
                    let cf = ms.constant_fields();
                    match &constant {
                        None => constant = Some(cf),
                        Some(c) if *c != cf => {
                            rep.add(
                                r::SYNC_CONSTANT,
                                Some(au),
                                None,
                                format!(
                                    "substreams {} -> {}, substream_info {:#04x} -> {:#04x}, format_info fields {}",
                                    c.substreams,
                                    cf.substreams,
                                    c.substream_info,
                                    cf.substream_info,
                                    if (c.rate_code, c.mod2, c.mod6, c.assign6, c.mod8, c.assign8)
                                        == (cf.rate_code, cf.mod2, cf.mod6, cf.assign6, cf.mod8, cf.assign8)
                                    {
                                        "unchanged"
                                    } else {
                                        "changed"
                                    }
                                ),
                            );
                            constant = Some(cf);
                        }
                        _ => {}
                    }
                    header += ms.size;
                    if first_ms.is_none() {
                        layout = Some(layout::decode(ms.substream_info, ms.extended_substream_info));
                        first_ms = Some(ms.clone());
                    }
                    cur_ms = Some(ms);
                }
            }
        } else if au == 0 {
            rep.add(r::AU_FIRST_MAJOR, Some(0), None, "the first access unit carries no major sync".into());
        } else if let Some(prev) = last_major {
            if au - prev == 128 {
                rep.add(
                    r::SYNC_INTERVAL,
                    Some(au),
                    None,
                    "no major sync within 128 access units of the previous one".into(),
                );
            }
        }

        let Some(ms) = cur_ms.clone() else {
            pos += length;
            au += 1;
            continue;
        };
        let nsub = ms.substreams.min(4);
        let spa = ms.samples_per_au();

        let (dir, dir_len) = match stream::parse_directory(&unit[header..], ms.substreams) {
            Ok(v) => v,
            Err(_) => {
                rep.add(r::AU_LENGTH, Some(au), None, "access unit too short for its substream directory".into());
                pos += length;
                au += 1;
                continue;
            }
        };
        let nib = crc::nibble_xor(&[&unit[..4], &unit[header..header + dir_len]]);
        if nib != 0xF {
            rep.add(r::AU_NIBBLE, Some(au), None, format!("nibbles XOR to {nib:#x}"));
        }
        if !is_major && unit.len() >= 6 && unit[4] == 0xF8 && unit[5] == 0x72 {
            rep.add(r::AU_FALSE_SYNC, Some(au), None, String::new());
        }

        let base = header + dir_len;
        let mut rec = AuRecord {
            bytes: length as u32,
            input_timing,
            major: is_major,
            output_timing: None,
            peak_data_rate: ms.peak_data_rate,
            base_overhead: header as u32,
            substream_bytes: [0; 4],
        };

        // ---- substream segments
        let mut segs: Vec<Option<crate::substream::Segment>> = Vec::with_capacity(nsub);
        let mut start = 0usize;
        let mut dir_ok = true;
        let mut out_timings: Vec<(usize, u16)> = Vec::new();
        let mut hires_bits: Vec<(usize, bool)> = Vec::new();
        for (s, e) in dir.iter().enumerate().take(nsub) {
            if e.reserved {
                dir_reserved[s] += 1;
            }
            if e.drc_word.is_some() {
                drc_words[s] += 1;
            }
            if e.restart_nonexistent == is_major {
                rep.add(
                    r::RESTART_PRESENCE,
                    Some(au),
                    Some(s),
                    format!(
                        "restart_nonexistent is {} in a {} sync access unit",
                        u8::from(e.restart_nonexistent),
                        if is_major { "major" } else { "minor" }
                    ),
                );
            }
            if e.end < start || base + e.end > length {
                rep.add(
                    r::SEGMENT_LENGTH,
                    Some(au),
                    Some(s),
                    format!("substream_end_ptr {} bytes, previous end {start}, room for {}", e.end, length - base),
                );
                dir_ok = false;
                break;
            }
            let seg_bytes = &unit[base + start..base + e.end];
            rec.substream_bytes[s] = (seg_bytes.len() + if e.extra_word { 4 } else { 2 }) as u32;
            total_segment_bytes[s] += seg_bytes.len() as u64;
            if !e.crc_present {
                no_crc[s] += 1;
            }
            let mut found: Findings = Vec::new();
            let seg = subs[s].parse_segment(seg_bytes, e.crc_present, spa, ms.flags, &mut found);
            for (rule, msg) in found {
                rep.add(rule, Some(au), Some(s), msg);
            }
            if !seg.usable {
                undecodable[s] += 1;
            }
            if is_major && seg.restart.is_none() {
                rep.add(
                    r::RESTART_PRESENCE,
                    Some(au),
                    Some(s),
                    "no restart header at the start of the segment in a major sync access unit".into(),
                );
            }
            if seg.late_restart || (!is_major && seg.restart.is_some()) {
                rep.add(
                    r::RESTART_PRESENCE,
                    Some(au),
                    Some(s),
                    if seg.late_restart {
                        "restart header in a block that is not the first of its segment".into()
                    } else {
                        "restart header in a minor sync access unit".to_string()
                    },
                );
            }
            if let Some(h) = &seg.restart {
                let allowed: &[SyncWord] = match s {
                    0 => &[SyncWord::A],
                    1 => &[SyncWord::A, SyncWord::B],
                    2 => &[SyncWord::B],
                    _ => &[SyncWord::C],
                };
                if !allowed.contains(&h.sync) {
                    rep.add(
                        r::RESTART_SYNC,
                        Some(au),
                        Some(s),
                        format!("restart_sync_word {:#06x} is not permitted in substream {s}", h.sync.word()),
                    );
                } else if s == 1 && h.sync == SyncWord::A && ms.substream_info & 8 == 0 {
                    rep.add(
                        r::RESTART_SYNC_SS1,
                        Some(au),
                        Some(s),
                        format!("0x31EA with substream_info {:#04x}", ms.substream_info),
                    );
                }
                out_timings.push((s, h.output_timing));
                hires_bits.push((s, h.hires_output_timing));
                if let Some(f) = hires[s].update(h.hires_output_timing, au, h.output_timing, spa) {
                    let msg = match f {
                        Fault::Malformed { field_au, reason } => {
                            format!("field starting at access unit {field_au}: {reason}")
                        }
                        Fault::Sequence { value, field_au, prev_value, prev_au } => format!(
                            "field {value} at access unit {field_au} does not continue field {prev_value} at access unit {prev_au}"
                        ),
                    };
                    hires_faults[s].push((au, msg));
                }
                rh_max[s].0 = rh_max[s].0.max(h.max_shift);
                rh_max[s].1 = rh_max[s].1.max(h.max_lsbs);
                rh_max[s].2 = rh_max[s].2.max(h.max_bits);
                hires_headers[s] += 1;
                hires_ones[s] += usize::from(h.hires_output_timing);
            }
            if seg.blocks > 0 {
                if let Some(sync) = subs[s].sync() {
                    let limit = if sync == SyncWord::A { 4 } else { 2 };
                    if seg.blocks > limit {
                        rep.add(
                            r::BLOCK_COUNT,
                            Some(au),
                            Some(s),
                            format!("{} blocks under {:#06x} (max {limit})", seg.blocks, sync.word()),
                        );
                    }
                }
            }
            segs.push(Some(seg));
            start = e.end;
        }
        while segs.len() < nsub {
            segs.push(None);
        }

        if let Some(&(s0, t0)) = out_timings.first() {
            rec.output_timing = Some(t0);
            for &(s, t) in &out_timings[1..] {
                if t != t0 {
                    rep.add(
                        r::RESTART_TIMING_MISMATCH,
                        Some(au),
                        Some(s),
                        format!("output_timing {t}, substream {s0} has {t0}"),
                    );
                }
            }
            if let Some(exp) = expected_ot {
                if exp != t0 {
                    rep.add(
                        r::RESTART_TIMING_SEQUENCE,
                        Some(au),
                        Some(s0),
                        format!("output_timing {t0}, expected {exp}"),
                    );
                }
            }
            expected_ot = Some(t0);
        }
        expected_ot = expected_ot.map(|t| t.wrapping_add(spa as u16));
        if let Some(&(s0, b0)) = hires_bits.first() {
            for &(s, b) in &hires_bits[1..] {
                if b != b0 {
                    rep.add(
                        r::RESTART_HIRES,
                        Some(au),
                        Some(s),
                        format!("bit differs between substream {s0} and substream {s}"),
                    );
                }
            }
        }

        // ---- EXTRA_DATA (2018 §4.8)
        if dir_ok {
            let extra = &unit[base + start..];
            if !extra.is_empty() {
                check_extra_data(&mut rep, au, extra, &mut extra_data_units);
            }
        }

        // ---- end-of-stream markers
        let terms: Vec<Option<Terminator>> = segs.iter().map(|s| s.as_ref().and_then(|s| s.terminator)).collect();
        if terms.iter().any(|t| t.is_some()) {
            terminated_at = Some(au);
            for (s, t) in terms.iter().enumerate() {
                match t {
                    None => rep.add(
                        r::SEGMENT_TERMINATOR,
                        Some(au),
                        Some(s),
                        "no end-of-stream marker while another substream has one".into(),
                    ),
                    Some(Terminator::BadB(b)) => rep.add(
                        r::SEGMENT_TERMINATOR,
                        Some(au),
                        Some(s),
                        format!("terminatorB is {b:#06x}, not 0x1234"),
                    ),
                    Some(Terminator::ZeroSamples(z)) if *z as usize >= spa => rep.add(
                        r::SEGMENT_TERMINATOR,
                        Some(au),
                        Some(s),
                        format!("zero_samples {z} is a whole frame or more"),
                    ),
                    _ => {}
                }
            }
        }

        // ---- layout rules, once the first restart headers are known
        if is_major && !layout_checked {
            layout_checked = true;
            if let Some(l) = &layout {
                check_layout(&mut rep, au, &ms, l, &subs, nsub);
            }
        }

        // ---- decode every presentation the channel ranges describe
        if is_major {
            plan_tops(&mut tops, &mut folds, &subs, nsub, &ms, layout.as_ref());
        }
        for top in tops.iter_mut() {
            let t = top.substream;
            top.out_len = 0;
            let restart_here = segs.get(t).and_then(|s| s.as_ref()).is_some_and(|s| s.restart.is_some());
            if restart_here {
                if subs[t].lossless_armed {
                    let acc = subs[t].lossless_acc;
                    let x = acc ^ (acc >> 16);
                    let got = ((x ^ (x >> 8)) & 0xFF) as u8;
                    let want = subs[t].header.as_ref().unwrap().lossless_check;
                    top.lossless_checked += 1;
                    if got != want {
                        top.lossless_failed += 1;
                        rep.add(
                            r::RESTART_LOSSLESS,
                            Some(au),
                            Some(t),
                            format!(
                                "{}-channel presentation: stream says {want:#04x}, decoded PCM gives {got:#04x}",
                                top.channels
                            ),
                        );
                    }
                }
                subs[t].lossless_acc = 0;
            }
            let ready = top
                .set
                .iter()
                .all(|&s| subs[s].valid && segs.get(s).and_then(|x| x.as_ref()).is_some_and(|x| x.usable))
                && subs[t].header.as_ref().is_some_and(|h| h.max_matrix_chan + 1 == top.channels);
            if !ready {
                subs[t].lossless_armed = false;
                continue;
            }
            if restart_here {
                subs[t].lossless_armed = true;
            }
            let n = spa;
            for row in buf.iter_mut().take(n) {
                *row = [0; MAX_IN];
            }
            for &s in &top.set {
                let h = subs[s].header.as_ref().unwrap();
                for (i, row) in buf.iter_mut().take(n).enumerate() {
                    row[h.min_chan..=h.max_chan].copy_from_slice(&subs[s].samples[i][h.min_chan..=h.max_chan]);
                }
            }
            let sync = subs[t].sync().unwrap();
            let pow2 = 64usize << (ms.rate_code & 3);
            if sync == SyncWord::A {
                subs[t].noise_channels(&mut buf, n);
            } else {
                subs[t].noise_buffer(&mut noise[..pow2]);
            }
            rematrix(&subs[t], &mut buf, n, &noise[..pow2]);
            let sub = &mut subs[t];
            let h = sub.header.as_ref().unwrap();
            let mmc = h.max_matrix_chan;
            let mut acc = sub.lossless_acc;
            let mut bits = 0u32;
            let mut pcm = [0u8; MAX_CH * 3];
            // The end-of-stream marker can say that the last samples of this
            // access unit are padding (zero_samples, Dolby 2018 §4.6.4). They
            // still count for the lossless check but are not output, as in
            // FFmpeg and truehdd, so the PCM digests match theirs.
            let keep = match terms.get(t).copied().flatten() {
                Some(Terminator::ZeroSamples(z)) => n.saturating_sub(z as usize),
                _ => n,
            };
            for (i, row) in buf.iter().take(n).enumerate() {
                let o = &mut top.out[i];
                for mat_ch in 0..=mmc {
                    let sample = row[mat_ch].wrapping_shl(sub.output_shift[mat_ch] as u32);
                    acc ^= ((sample & 0xFF_FFFF) as u32) << (mat_ch & 7);
                    bits |= (sample ^ (sample >> 31)) as u32;
                    o[h.ch_assign[mat_ch]] = sample;
                }
                if i >= keep {
                    continue;
                }
                for (c, v) in o.iter().take(mmc + 1).enumerate() {
                    let b = [*v as u8, (*v >> 8) as u8, (*v >> 16) as u8];
                    pcm[c * 3..c * 3 + 3].copy_from_slice(&b);
                    top.channel_md5[c].update(&b);
                }
                top.md5.update(&pcm[..(mmc + 1) * 3]);
            }
            sub.lossless_acc = acc;
            top.out_len = n;
            top.samples += keep as u64;
            if !top.max_bits_reported && h.max_bits < 32 && bits >> h.max_bits != 0 {
                top.max_bits_reported = true;
                rep.add(
                    r::BLOCK_MAX_BITS,
                    Some(au),
                    Some(t),
                    format!("samples need more than max_bits = {}", h.max_bits),
                );
            }
        }
        for f in folds.iter_mut() {
            let (lo, hi) = (&tops[f.lo], &tops[f.hi]);
            if lo.out_len == 0 || hi.out_len != lo.out_len {
                continue;
            }
            f.samples += lo.out_len as u64;
            for i in 0..lo.out_len {
                if f.identical && f.common.iter().any(|&(a, b)| lo.out[i][a] != hi.out[i][b]) {
                    f.identical = false;
                }
                if !f.extra_active && f.extra.iter().any(|&b| hi.out[i][b] != 0) {
                    f.extra_active = true;
                }
            }
        }

        records.push(rec);
        pos += length;
        au += 1;
    }

    // ---------------------------------------------------------------- summary
    let Some(ms) = first_ms.clone() else {
        if au > 0 || data.is_empty() {
            rep.add(r::AU_FIRST_MAJOR, None, None, "no major sync found".into());
        }
        rep.fact("access units", au);
        return rep;
    };
    if terminated_at.is_none() {
        rep.add(r::SEGMENT_NO_TERMINATOR, None, None, String::new());
    }
    for s in 0..ms.substreams.min(4) {
        if no_crc[s] > 0 {
            rep.add(r::SEGMENT_NO_CRC, None, Some(s), format!("{} access units without parity and CRC", no_crc[s]));
        }
    }
    if ms_images.len() > 1 {
        rep.add(
            r::SYNC_VARIES,
            None,
            None,
            format!("{} different major sync contents in {major_count} major syncs", ms_images.len()),
        );
    }
    for f in &folds {
        if f.identical && f.extra_active && f.samples > 0 {
            let (lo, hi) = (&tops[f.lo], &tops[f.hi]);
            rep.add(
                r::FOLD_RAW,
                None,
                Some(lo.substream),
                format!(
                    "the {}-channel presentation is channels {} of the {}-channel one, bit for bit, while {} carry signal",
                    lo.channels,
                    f.common.iter().map(|&(a, _)| lo.labels[a].as_str()).collect::<Vec<_>>().join(" "),
                    hi.channels,
                    f.extra.iter().map(|&b| hi.labels[b].as_str()).collect::<Vec<_>>().join(" "),
                ),
            );
        }
    }
    for s in 0..ms.substreams.min(4) {
        if subs[s].sync() == Some(SyncWord::C) {
            rep.add(
                r::DECODE_SKIPPED,
                None,
                Some(s),
                "0x31EC (16-channel) substream: syntax, block counts and check words verified, audio not decoded"
                    .into(),
            );
        }
    }

    let sr = ms.sample_rate.unwrap_or(48_000) as f64;
    let spa = ms.samples_per_au();
    let duration = au as f64 * spa as f64 / sr;
    let total_bytes: u64 = records.iter().map(|x| u64::from(x.bytes)).sum();
    rep.fact(
        "Stream",
        map(vec![
            ("access units", au.into()),
            ("duration (s)", duration.into()),
            ("sample rate (Hz)", (sr as usize).into()),
            (
                "average bit rate (kbit/s)",
                (if duration > 0.0 { total_bytes as f64 * 8.0 / duration / 1000.0 } else { 0.0 }).into(),
            ),
            ("largest access unit (bytes)", (records.iter().map(|x| x.bytes).max().unwrap_or(0) as usize).into()),
            ("major syncs", major_count.into()),
            (
                "major sync interval",
                match (min_intervals.iter().min(), min_intervals.iter().max()) {
                    (Some(a), Some(b)) if a == b => format!("{a} access units"),
                    (Some(a), Some(b)) => format!("{a} to {b} access units"),
                    _ => "single major sync".to_string(),
                }
                .into(),
            ),
            ("access units with EXTRA_DATA", extra_data_units.into()),
        ]),
    );
    rep.fact("Major sync", major_sync_facts(&ms, ms_images.len()));

    for s in 0..ms.substreams.min(4) {
        if crate::hires::never_written(hires_headers[s], hires_ones[s]) {
            rep.add(
                r::RESTART_HIRES,
                None,
                Some(s),
                format!("the bit is 0 in all {} restart headers, so no field is written", hires_headers[s]),
            );
        } else {
            for (au, msg) in hires_faults[s].drain(..) {
                rep.add(r::RESTART_HIRES, Some(au), Some(s), msg);
            }
        }
    }

    let mut sub_facts = Vec::new();
    for s in 0..ms.substreams.min(4) {
        let sub = &subs[s];
        let mut m: Vec<(&str, Value)> = Vec::new();
        match &sub.header {
            Some(h) => {
                m.push(("restart sync word", format!("{:#06x}", h.sync.word()).into()));
                m.push(("channels", format!("{}..{}", h.min_chan, h.max_chan).into()));
                m.push(("max matrix channel", h.max_matrix_chan.into()));
                m.push(("primitive matrices (last)", sub.num_matrices.into()));
                m.push((
                    "max_shift / max_lsbs / max_bits (highest)",
                    format!("{} / {} / {}", rh_max[s].0, rh_max[s].1, rh_max[s].2).into(),
                ));
            }
            None => m.push(("restart header", "none read".into())),
        }
        m.push(("most blocks in a segment", sub.max_blocks.into()));
        m.push((
            "average bit rate (kbit/s)",
            (if duration > 0.0 { total_segment_bytes[s] as f64 * 8.0 / duration / 1000.0 } else { 0.0 }).into(),
        ));
        m.push(("access units not decodable", undecodable[s].into()));
        m.push(("directory DRC words", drc_words[s].into()));
        m.push(("directory reserved bit set", dir_reserved[s].into()));
        m.push(("hires output timing fields", hires[s].fields.into()));
        sub_facts.push(map(m));
    }
    rep.fact("Substreams", Value::List(sub_facts));

    let mut pres_facts = Vec::new();
    if let Some(l) = &layout {
        for p in &l.presentations {
            let mut m: Vec<(&str, Value)> = vec![
                ("class", p.class.name().into()),
                (
                    "declared substreams",
                    p.substreams.iter().map(|s| s.to_string()).collect::<Vec<_>>().join("+").into(),
                ),
            ];
            if let Some(c) = p.copy_of {
                m.push(("declared as", format!("copy of the {} presentation", c.name()).into()));
            }
            pres_facts.push(map(m));
        }
    }
    rep.fact("Declared presentations (substream_info)", Value::List(pres_facts));
    let mut dec_facts = Vec::new();
    for top in tops {
        let checked = top.lossless_checked;
        dec_facts.push(map(vec![
            ("substreams", top.set.iter().map(|s| s.to_string()).collect::<Vec<_>>().join("+").into()),
            ("channels", top.labels.join(" ").into()),
            ("samples decoded", (top.samples as usize).into()),
            ("lossless checks", format!("{} of {checked} passed", checked - top.lossless_failed).into()),
            ("pcm md5 (s24le, interleaved)", top.md5.hex().into()),
            ("pcm md5 per channel", Value::List(top.channel_md5.into_iter().map(|m| m.hex().into()).collect())),
        ]));
    }
    rep.fact("Decoded presentations (from the channel ranges)", Value::List(dec_facts));
    if let Some(start) = hires[0].stream_start {
        rep.fact("Stream start (hires output timing)", format!("sample {start}"));
    }

    let layout_for_fifo = layout.unwrap_or_default();
    timing::analyse(&mut rep, &ms, &records, &layout_for_fifo);
    rep
}

fn check_major_sync(rep: &mut Report, au: usize, ms: &MajorSync) {
    if !ms.crc_ok {
        rep.add(r::SYNC_CRC, Some(au), None, String::new());
    }
    if ms.signature != 0xB752 {
        rep.add(r::SYNC_SIGNATURE, Some(au), None, format!("read {:#06x}", ms.signature));
    }
    if ms.sample_rate.is_none() {
        rep.add(r::SYNC_SAMPLE_RATE, Some(au), None, format!("code {:#x}", ms.rate_code));
    }
    if ms.mc_type6 != 0 {
        rep.add(r::SYNC_MULTICHANNEL_TYPE, Some(au), None, "6ch_multichannel_type is 1".into());
    }
    let mut reserved = Vec::new();
    if ms.format_reserved != 0 {
        reserved.push(format!("format_info reserved = {}", ms.format_reserved));
    }
    // Bit 12 (Atmos metadata) and bit 13 (heavy DRC) are used by Dolby's own
    // streams although the 2018 text lists them as reserved.
    if ms.flags & 0x47FF != 0 {
        reserved.push(format!("flags = {:#06x}", ms.flags));
    }
    if ms.reserved16 != 0 {
        reserved.push(format!("16 reserved bits after flags = {:#06x}", ms.reserved16));
    }
    if ms.reserved2 != 0 {
        reserved.push(format!("2 reserved bits before extended_substream_info = {}", ms.reserved2));
    }
    if ms.cm_reserved6 != 0 || ms.cm_reserved1 != 0 || ms.cm_reserved_last != 0 {
        reserved.push("channel_meaning reserved bits set".to_string());
    }
    if !reserved.is_empty() {
        rep.add(r::SYNC_RESERVED, Some(au), None, reserved.join("; "));
    }
    let n6 = stream::labels6(ms.assign6).len();
    if n6 > 6 {
        rep.add(
            r::SYNC_ASSIGNMENT,
            Some(au),
            None,
            format!("6ch assignment {:#04x} allocates {n6} channels", ms.assign6),
        );
    }
    let n8 = stream::labels8(ms.assign8, ms.flags).len();
    if n8 > 8 {
        rep.add(
            r::SYNC_ASSIGNMENT,
            Some(au),
            None,
            format!("8ch assignment {:#06x} allocates {n8} channels", ms.assign8),
        );
    }
    if ms.flags & 0x0800 != 0 {
        if ms.assign8 >> 5 != 0 {
            rep.add(
                r::SYNC_ASSIGNMENT,
                Some(au),
                None,
                format!("8ch assignment {:#06x} uses bits reserved when flags bit 11 is set", ms.assign8),
            );
        }
        if n8 <= 6 {
            rep.add(r::SYNC_FLAGS, Some(au), None, format!("bit 11 set with {n8} channels"));
        }
    }
    if let Some(sr) = ms.sample_rate {
        let bps = u64::from(ms.peak_data_rate) * u64::from(sr) / 16;
        if bps > 18_000_000 {
            rep.add(
                r::SYNC_PEAK_LIMIT,
                Some(au),
                None,
                format!("peak_data_rate {} is {:.3} Mbit/s", ms.peak_data_rate, bps as f64 / 1e6),
            );
        }
    }
    if ms.substream_info & 0x80 != 0 && ms.extra.is_none() {
        rep.add(r::SYNC_EXTRA_MEANING, Some(au), None, String::new());
    }
}

fn check_extra_data(rep: &mut Report, au: usize, extra: &[u8], units: &mut usize) {
    if extra.len() < 2 {
        return;
    }
    let word = u16::from(extra[0]) << 8 | u16::from(extra[1]);
    if word == 0 {
        if extra.iter().any(|&b| b != 0) {
            rep.add(r::EXTRA_PADDING, Some(au), None, "non-zero bytes after a zero first word".into());
        }
        return;
    }
    *units += 1;
    let nib = (word >> 12) ^ (word >> 8 & 0xF) ^ (word >> 4 & 0xF) ^ (word & 0xF);
    if nib != 0xF {
        rep.add(r::EXTRA_DATA, Some(au), None, format!("length nibbles XOR to {nib:#x}"));
        return;
    }
    let len = (usize::from(word & 0xFFF) + 1) * 2;
    if len > extra.len() || len < 4 {
        rep.add(
            r::EXTRA_DATA,
            Some(au),
            None,
            format!("EXTRA_DATA_length {len} bytes, {} bytes left in the access unit", extra.len()),
        );
        return;
    }
    let want = crc::parity(&extra[2..len - 1]) ^ 0xA9;
    if want != extra[len - 1] {
        rep.add(
            r::EXTRA_DATA,
            Some(au),
            None,
            format!("parity stored {:#04x}, calculated {want:#04x}", extra[len - 1]),
        );
    }
    if extra[len..].iter().any(|&b| b != 0) {
        rep.add(r::EXTRA_PADDING, Some(au), None, "non-zero bytes after EXTRA_DATA".into());
    }
}

/// Substreams whose channel ranges join into one presentation ending at `t`.
fn inferred_set(subs: &[Substream], nsub: usize, t: usize) -> Option<Vec<usize>> {
    let h = subs[t].header.as_ref()?;
    let mut set = vec![t];
    let mut need = h.min_chan;
    let mut cur = t;
    while need > 0 {
        let s = (0..cur.min(nsub))
            .rev()
            .find(|&s| subs[s].header.as_ref().is_some_and(|h| h.max_chan + 1 == need && h.sync != SyncWord::C))?;
        set.push(s);
        need = subs[s].header.as_ref().unwrap().min_chan;
        cur = s;
    }
    set.reverse();
    Some(set)
}

fn check_layout(rep: &mut Report, au: usize, ms: &MajorSync, l: &Layout, subs: &[Substream], nsub: usize) {
    let info = ms.substream_info;
    if l.illegal_6ch {
        rep.add(r::LAYOUT_ILLEGAL, Some(au), None, format!("substream_info {info:#04x}: bits 3-2 are 00"));
    }
    if l.illegal_8ch {
        rep.add(r::LAYOUT_ILLEGAL, Some(au), None, format!("substream_info {info:#04x}: bits 6-4 are 000"));
    }
    if l.reserved_bits != 0 {
        rep.add(r::LAYOUT_RESERVED, Some(au), None, format!("substream_info {info:#04x}"));
    }
    if l.copy_mismatch {
        rep.add(
            r::LAYOUT_COPY,
            Some(au),
            None,
            format!(
                "substream_info {info:#04x}: the 8ch code names substreams the 6ch presentation is not carried in \
                 (truehdd's table accepts 0x24 and 0x34 as an 8ch presentation in those substreams; Dolby's public text does not)"
            ),
        );
    }
    if l.expected_substreams != ms.substreams {
        let unused: Vec<String> = (l.expected_substreams..ms.substreams).map(|s| s.to_string()).collect();
        rep.add(
            r::LAYOUT_COUNT,
            Some(au),
            None,
            if ms.substreams > l.expected_substreams {
                format!(
                    "substream_info {info:#04x} describes {} substreams, the stream has {}: substream {} belongs to no presentation",
                    l.expected_substreams,
                    ms.substreams,
                    unused.join(", ")
                )
            } else {
                format!(
                    "substream_info {info:#04x} needs {} substreams, the stream has {}",
                    l.expected_substreams, ms.substreams
                )
            },
        );
    }
    if info & 0x80 != 0 {
        if !layout::extended_pair_permitted(info, ms.extended_substream_info) {
            rep.add(
                r::LAYOUT_EXTENDED,
                Some(au),
                None,
                format!(
                    "extended_substream_info {} does not permit substream_info {info:#04x}",
                    ms.extended_substream_info
                ),
            );
        }
    } else if ms.extended_substream_info != 0 {
        rep.add(
            r::LAYOUT_EXTENDED,
            Some(au),
            None,
            format!("extended_substream_info {} without a 16-channel presentation", ms.extended_substream_info),
        );
    }

    let labels = |c: Class| -> Option<Vec<&'static str>> {
        match c {
            Class::Six => Some(stream::labels6(ms.assign6)),
            Class::Eight => Some(stream::labels8(ms.assign8, ms.flags)),
            _ => None,
        }
    };
    for p in &l.presentations {
        if p.substreams.iter().any(|&s| s >= nsub || subs[s].header.is_none()) {
            continue;
        }
        let top = p.top();
        let h = subs[top].header.as_ref().unwrap();
        let channels = h.max_matrix_chan + 1;
        if channels > p.class.max_channels() {
            rep.add(
                r::LAYOUT_CHANNELS,
                Some(au),
                Some(top),
                format!(
                    "the {} presentation (substreams {}) decodes to {channels} channels",
                    p.class.name(),
                    join(&p.substreams)
                ),
            );
        }
        if let Some(src) = p.copy_of {
            let (a, b) = (labels(src), labels(p.class));
            if let (Some(a), Some(b)) = (a, b) {
                if a != b {
                    rep.add(
                        r::LAYOUT_COPY_ASSIGNMENT,
                        Some(au),
                        None,
                        format!(
                            "the {} presentation is declared a copy of the {} one ({}), but its assignment says {}",
                            p.class.name(),
                            src.name(),
                            a.join(" "),
                            b.join(" ")
                        ),
                    );
                }
            }
            if src == Class::Two {
                if let Some(b) = labels(p.class) {
                    if b.len() > 2 {
                        rep.add(
                            r::LAYOUT_COPY_ASSIGNMENT,
                            Some(au),
                            None,
                            format!(
                                "the {} presentation is declared a copy of the 2ch one, but its assignment says {}",
                                p.class.name(),
                                b.join(" ")
                            ),
                        );
                    }
                }
            }
            continue;
        }
        if let Some(lab) = labels(p.class) {
            if lab.len() != channels {
                rep.add(
                    r::LAYOUT_ASSIGNMENT,
                    Some(au),
                    Some(top),
                    format!(
                        "the {} assignment says {} ({} channels), substreams {} decode to {channels}",
                        p.class.name(),
                        if lab.is_empty() { "nothing".to_string() } else { lab.join(" ") },
                        lab.len(),
                        join(&p.substreams)
                    ),
                );
            }
        }
        if p.class == Class::Sixteen {
            if let Some(e) = &ms.extra {
                if e.channel_count as usize != channels {
                    rep.add(
                        r::LAYOUT_ASSIGNMENT,
                        Some(au),
                        Some(top),
                        format!("16ch_channel_count says {}, substream {top} decodes to {channels}", e.channel_count),
                    );
                }
            }
        }
        // Channel ranges must chain exactly through the declared substreams.
        let mut need = 0usize;
        let mut ok = true;
        for &s in &p.substreams {
            let hs = subs[s].header.as_ref().unwrap();
            if hs.min_chan != need {
                ok = false;
            }
            need = hs.max_chan + 1;
        }
        if !ok {
            let ranges: Vec<String> = p
                .substreams
                .iter()
                .map(|&s| {
                    let hs = subs[s].header.as_ref().unwrap();
                    format!("substream {s} = channels {}..{}", hs.min_chan, hs.max_chan)
                })
                .collect();
            rep.add(
                r::LAYOUT_RANGES,
                Some(au),
                Some(top),
                format!("the {} presentation: {}", p.class.name(), ranges.join(", ")),
            );
        }
    }
}

fn join(v: &[usize]) -> String {
    v.iter().map(|s| s.to_string()).collect::<Vec<_>>().join("+")
}

fn plan_tops(
    tops: &mut Vec<Top>,
    folds: &mut Vec<FoldPair>,
    subs: &[Substream],
    nsub: usize,
    ms: &MajorSync,
    layout: Option<&Layout>,
) {
    for t in 0..nsub {
        let Some(h) = subs[t].header.as_ref() else { continue };
        if h.sync == SyncWord::C || !subs[t].valid {
            continue;
        }
        let Some(set) = inferred_set(subs, nsub, t) else { continue };
        let channels = h.max_matrix_chan + 1;
        if let Some(existing) = tops.iter().find(|x| x.substream == t) {
            if existing.set == set && existing.channels == channels {
                continue;
            }
            // The structure changed mid-stream; keep the first plan.
            continue;
        }
        // Labels: from the presentation that names this substream as its last,
        // else from whichever assignment has the right number of channels.
        let l6 = stream::labels6(ms.assign6);
        let l8 = stream::labels8(ms.assign8, ms.flags);
        let declared = layout
            .and_then(|l| l.presentations.iter().rev().find(|p| p.copy_of.is_none() && p.top() == t).map(|p| p.class));
        let pick: Vec<&str> = match declared {
            Some(Class::Eight) if l8.len() == channels => l8,
            Some(Class::Six) if l6.len() == channels => l6,
            _ if channels <= 2 => ["L", "R"][..channels].to_vec(),
            _ if l8.len() == channels => l8,
            _ if l6.len() == channels => l6,
            _ => Vec::new(),
        };
        let labels: Vec<String> = if pick.len() == channels {
            pick.iter().map(|s| s.to_string()).collect()
        } else {
            (0..channels).map(|i| format!("ch{i}")).collect()
        };
        tops.push(Top {
            substream: t,
            set,
            labels,
            channels,
            md5: Md5::new(),
            channel_md5: (0..channels).map(|_| Md5::new()).collect(),
            samples: 0,
            lossless_checked: 0,
            lossless_failed: 0,
            max_bits_reported: false,
            out: vec![[0; MAX_CH]; crate::substream::MAX_FRAME],
            out_len: 0,
        });
    }
    // Fold pairs: each presentation against the next larger one that contains it.
    if folds.is_empty() && tops.len() > 1 {
        for lo in 0..tops.len() {
            let hi = (0..tops.len())
                .filter(|&hi| {
                    hi != lo
                        && tops[hi].set.len() > tops[lo].set.len()
                        && tops[lo].set.iter().all(|s| tops[hi].set.contains(s))
                })
                .min_by_key(|&hi| tops[hi].set.len());
            let Some(hi) = hi else { continue };
            let common: Vec<(usize, usize)> = tops[lo]
                .labels
                .iter()
                .enumerate()
                .filter_map(|(a, la)| tops[hi].labels.iter().position(|lb| lb == la).map(|b| (a, b)))
                .collect();
            if common.len() != tops[lo].labels.len() {
                continue;
            }
            // A downmix leaves the LFE out (ITU-R BS.775; Dolby's own 5.1
            // stream folds to stereo without it), so a lower presentation
            // that drops only LFE channels is a downmix: 2.1 to stereo is
            // left and right as they are.
            let extra: Vec<usize> = (0..tops[hi].labels.len())
                .filter(|b| !common.iter().any(|&(_, cb)| cb == *b))
                .filter(|&b| !tops[hi].labels[b].starts_with("LFE"))
                .collect();
            folds.push(FoldPair { lo, hi, common, extra, identical: true, extra_active: false, samples: 0 });
        }
    }
}

fn major_sync_facts(ms: &MajorSync, variants: usize) -> Value {
    let l6 = stream::labels6(ms.assign6);
    let l8 = stream::labels8(ms.assign8, ms.flags);
    let mut m: Vec<(&str, Value)> = vec![
        ("substreams", ms.substreams.into()),
        ("substream_info", format!("{:#04x}", ms.substream_info).into()),
        ("extended_substream_info", ms.extended_substream_info.into()),
        ("6ch assignment", format!("{:#04x} ({})", ms.assign6, l6.join(" ")).into()),
        ("8ch assignment", format!("{:#06x} ({})", ms.assign8, l8.join(" ")).into()),
        ("modifiers 2ch/6ch/8ch", format!("{}/{}/{}", ms.mod2, ms.mod6, ms.mod8).into()),
        ("flags", format!("{:#06x}", ms.flags).into()),
        ("variable_rate", ms.variable_rate.into()),
        (
            "peak_data_rate",
            format!(
                "{} ({:.3} Mbit/s)",
                ms.peak_data_rate,
                f64::from(ms.peak_data_rate) * f64::from(ms.sample_rate.unwrap_or(48_000)) / 16.0 / 1e6
            )
            .into(),
        ),
        ("dialnorm 2ch/6ch/8ch", format!("{}/{}/{}", ms.dialnorm2, ms.dialnorm6, ms.dialnorm8).into()),
        ("mix level 2ch/6ch/8ch", format!("{}/{}/{}", ms.mix2, ms.mix6, ms.mix8).into()),
        ("source format 6ch/8ch", format!("{}/{}", ms.source6, ms.source8).into()),
        ("drc_start_up_gain", i64::from(ms.drc_start_up_gain).into()),
        ("size (bytes)", ms.size.into()),
        ("distinct contents", variants.into()),
    ];
    if let Some(e) = &ms.extra {
        if ms.substream_info & 0x80 != 0 {
            m.push((
                "16ch meaning",
                format!(
                    "{} channels, dialnorm {}, mix level {}, {}",
                    e.channel_count,
                    e.dialnorm16,
                    e.mix16,
                    if e.dyn_object_only {
                        format!("dynamic objects only{}", if e.lfe_present == Some(true) { " plus LFE" } else { "" })
                    } else {
                        format!("content description {:#x}", e.content_description.unwrap_or(0))
                    }
                )
                .into(),
            ));
        }
    }
    map(m)
}

/// Used by `Rule` consumers that want the catalogue as data.
pub fn rule_catalogue() -> Vec<&'static Rule> {
    r::ALL_RULES.to_vec()
}
