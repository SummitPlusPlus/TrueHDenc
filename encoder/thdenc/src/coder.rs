//! Lossless coding of one restart interval: which blocks, filters and codes
//! to use, and the block headers and block data that say so.
//!
//! A restart interval is coded on its own. The restart header at its start
//! puts every decoder parameter back to its default and a decoder may begin
//! there, so nothing here looks at audio before the interval: filters start
//! from an empty history, and the interval's three limits (`max_lsbs`,
//! `max_bits`, the quantiser steps) are found from the interval as a whole
//! before a bit of it is written. That is also what lets later versions code
//! intervals on several threads.
//!
//! The shape follows Dolby's encoder, measured on its streams
//! (`docs/research/step2-lossless-coding.md` §1):
//!
//! * the first access unit is two blocks: 8 samples without prediction, then
//!   the rest with the first filter; every other unit is one block, or two
//!   where the audio jumps (below);
//! * the quantiser step of a channel removes the low bits that are zero in
//!   every sample of the interval;
//! * a parameter is sent only when it changes;
//! * matrices, output shift and quantiser steps are stated once, in the
//!   block after the restart header.
//!
//! One call codes the channels of one substream. What the substream's
//! matrices are and which bits they bypass is decided before
//! (`fold.rs`) and passed in as a [`Presentation`].
//!
//! Every choice is made by counting bits: a filter is taken when coding the
//! stretch ahead with it, header included, takes fewer bits than staying with
//! the one in use, and a block's code book, `huff_lsbs` and offset are the
//! cheapest for that block, resent only when that pays for the header.
//!
//! # Jumps
//!
//! A step from one end of the scale to the other (a full-scale square wave,
//! a splice) leaves a residual that fits no stream under any predictor, so
//! the block that holds it is coded without one: 24 bits a sample. To keep
//! that short, the unit is cut in two at the jump, never closer than 8
//! samples to either end, and the block without the jump keeps its filter.
//! The filter that had to go is offered again for the next block.
//! Splitting a unit only to change the codes was measured and left out: on
//! film audio it saves under 0.02 % (`docs/research/step5-size-and-speed.md`
//! §4).

use crate::bits::BitWriter;
use crate::block::{self, FilterChange, IirState, RestartParams};
use crate::entropy::{self, Coding, MAX_HUFF_LSBS};
use crate::matrix::{Matrix, Syntax};
use crate::predict::{self, Filter, State, MAX_IIR};

/// Samples in the block after a restart header: the format's default block
/// size, which Dolby's encoder never changes there.
const RESTART_BLOCK: usize = 8;
/// The shortest block (Dolby 2018, §2.4).
const MIN_BLOCK: usize = 8;
/// A new filter is considered every this many access units, and designed on
/// and judged over the `WINDOW_UNITS` that follow. Sizes on real audio are
/// nearly flat from 2 to 32 units and from 8 to 64
/// (`docs/research/step2-lossless-coding.md` §4); these are the smallest and
/// also the quickest of those measured.
const REDESIGN_UNITS: usize = 16;
const WINDOW_UNITS: usize = 32;
/// Samples an IIR filter is run over before its first block, to find the
/// state it is sent with.
const IIR_WARM_UP: usize = 64;
/// Blocks after a jump for which the filter that had to go is offered again.
const RECOVERY_TRIES: u8 = 2;
/// Largest quantiser step the 4-bit field can say.
pub(crate) const MAX_QUANT_STEP: u32 = 15;

/// Choices that trade encoding time or caution for size.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tuning {
    /// Offer filters with an IIR part.
    pub iir: bool,
    /// Predict channels from the channels below them (`decorrelate.rs`).
    pub decorrelation: bool,
}

/// What a substream carries besides its own channels: how a decoder that
/// stops at this substream turns the stored channels into its presentation.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Presentation<'a> {
    /// The substream's primitive matrices and the syntax its sync word
    /// selects.
    pub matrices: &'a [Matrix],
    pub syntax: Syntax,
    /// `max_matrix_chan + 1`: the channels of the presentation.
    pub matrix_channels: usize,
    /// `output_shift` of every channel of the presentation.
    pub output_shift: u32,
    /// Quantiser steps of the matrix channels that lower substreams store.
    /// For those the step only says which low bits a matrix result is
    /// cleared of.
    pub steps_below: &'a [u32],
    /// Per channel of this substream, its quantiser step when a matrix
    /// writes to the channel and the step is therefore part of the
    /// presentation (`fold.rs`, `decorrelate.rs`). Every sample must end in
    /// that many zero bits. `None`, or no entry: the channel gets the low
    /// bits its samples leave unused.
    pub own_steps: &'a [Option<u32>],
    /// Per sample period, the bypassed LSBs of the matrices that have one,
    /// the first matrix in the highest bit.
    pub bypass: &'a [u8],
}

/// One coded restart interval of one substream.
pub(crate) struct Interval {
    /// Per access unit, the bits of its substream segment from the first
    /// block on. For the first unit they follow the restart header, for the
    /// others they start with `block_header_exists`.
    pub segments: Vec<BitWriter>,
    /// Largest `huff_lsbs` any block of the interval uses.
    pub max_lsbs: u32,
}

struct Channel {
    /// The channel's samples from the restart point on.
    x: Vec<i32>,
    /// The same in units of the quantiser step, for filter design.
    real: Vec<f64>,
    /// Quantiser step: low bits that are zero in every sample.
    q: u32,
    filter: Filter,
    state: State,
    /// The coding the decoder holds.
    coding: Coding,
    /// Residuals of the block being written.
    units: Vec<i32>,
    /// A filter that a jump forced out, and the blocks it is still offered
    /// for.
    dropped: Option<(Filter, u8)>,
    /// A design that found no filter for its first block is made again for
    /// the next.
    due: bool,
}

/// Code `samples` (the substream's own channels, interleaved, whole access
/// units of `spa` sample periods, 24-bit values) as one restart interval.
/// The last `padding` sample periods are the zeros that complete the last
/// access unit of the stream.
pub(crate) fn encode_interval(
    samples: &[i32],
    channels: usize,
    spa: usize,
    tuning: Tuning,
    presentation: &Presentation,
    padding: usize,
) -> Interval {
    let len = samples.len() / channels;
    debug_assert!(len > 0 && len % spa == 0 && samples.len() % channels == 0 && padding < spa);
    // Where the last unit is cut in two: audio, then padding. Audio that
    // stops dead is a step no filter predicts, and one block would pay for
    // it in every sample. The second block has no filter and, as zeros, no
    // bits. A block has at least 8 samples (Dolby 2018, §2.4), so the cut
    // keeps that distance from both ends of the unit. Not in a unit with a
    // restart header: it has two blocks already, and substreams under 0x31EB
    // may have no more.
    let cut = (padding > 0 && len > spa).then(|| (len - padding).clamp(len - spa + MIN_BLOCK, len - MIN_BLOCK));
    let bypass_bits = presentation.matrices.iter().filter(|m| m.bypass).count() as u32;
    debug_assert!(presentation.bypass.len() == if bypass_bits == 0 { 0 } else { len });

    let mut chans: Vec<Channel> = (0..channels)
        .map(|c| {
            let x: Vec<i32> = samples.iter().skip(c).step_by(channels).copied().collect();
            let all = x.iter().fold(0, |a, &s| a | s);
            // A silent channel has no low bits to tell: step 0.
            let unused = if all == 0 { 0 } else { all.trailing_zeros().min(MAX_QUANT_STEP) };
            let stated = presentation.own_steps.get(c).copied().flatten();
            debug_assert!(stated.is_none_or(|q| all == 0 || q <= unused));
            let q = stated.unwrap_or(unused);
            let real = x.iter().map(|&s| f64::from(s >> q)).collect();
            Channel {
                x,
                real,
                q,
                filter: Filter::NONE,
                state: State::default(),
                coding: Coding::RESTART,
                units: Vec::new(),
                dropped: None,
                due: false,
            }
        })
        .collect();
    let steps: Vec<u32> = chans.iter().map(|c| c.q).collect();
    let all_steps: Vec<u32> = presentation.steps_below.iter().chain(&steps).copied().collect();
    let restart_params = RestartParams {
        matrices: presentation.matrices,
        syntax: presentation.syntax,
        matrix_channels: presentation.matrix_channels,
        output_shift: presentation.output_shift,
        quant_steps: &all_steps,
    };

    let mut segments: Vec<BitWriter> = Vec::with_capacity(len / spa);
    let mut w = BitWriter::with_capacity(spa * channels * 2);
    let mut max_lsbs = 0;
    let mut scratch = Scratch::default();
    let mut changes: Vec<Option<FilterChange>> = vec![None; channels];
    let mut plans: Vec<Plan> = Vec::with_capacity(channels);

    let (mut from, mut index) = (0, 0usize);
    // The block size a decoder holds: 8 after a restart header.
    let mut held_size = RESTART_BLOCK;
    // Where a unit is cut in two because the audio jumps there.
    let mut split: Option<usize> = None;
    let mut saved: Vec<Kept> = Vec::with_capacity(channels);
    while from < len {
        // Blocks: 8 samples, the rest of the first unit, then whole units,
        // the last unit of the stream in two when it is padded, and a unit
        // with a jump in two.
        let unit_end = (from / spa + 1) * spa;
        let to = match (cut, split) {
            _ if index == 0 => RESTART_BLOCK,
            (Some(cut), _) if from < cut && cut < unit_end => cut,
            (_, Some(split)) if from < split && split < unit_end => split,
            _ => unit_end,
        };
        let unit = from / spa;
        let restart = index == 0;
        let padding_block = cut == Some(from);
        // A whole unit, which may still be cut in two. Not the unit with
        // the restart header: it has two blocks already.
        let whole = unit > 0 && from % spa == 0 && to == unit_end;
        let mut jump: Option<usize> = None;
        saved.clear();
        saved.extend(chans.iter().map(|ch| (ch.filter, ch.state, ch.dropped, ch.due)));

        // Filters.
        for ((ch, change), kept) in chans.iter_mut().zip(changes.iter_mut()).zip(&saved) {
            *change = None;
            let regular = index == 1 || (unit % REDESIGN_UNITS == 0 && from % spa == 0);
            if padding_block {
                if !ch.filter.is_none() {
                    let with_iir = ch.filter.iir_order > 0;
                    *change = Some(FilterChange { filter: Filter::NONE, with_iir, iir_state: None });
                }
            } else if !restart && (regular || ch.due) {
                let end = (to + (WINDOW_UNITS - 1) * spa).min(len);
                let mut candidates = predict::candidates(&ch.real, from, end, tuning.iir);
                candidates.extend(ch.dropped.map(|d| d.0).filter(|f| !candidates.contains(f)));
                let any = !candidates.is_empty();
                if !ch.filter.is_none() {
                    candidates.push(Filter::NONE);
                }
                let (chosen, fitted) = choose_filter(ch, from, to, end, spa, candidates, true, &mut scratch);
                *change = chosen;
                // Every design failed on this block: there is a jump in it.
                ch.due = regular && any && !fitted;
                ch.dropped = None;
                // Audio that had a filter until here is cut at the jump.
                // Audio that had none (noise at full scale) gains nothing.
                if ch.due && whole && !kept.0.is_none() {
                    // Where: the first sample that is not near the last.
                    scratch.units.resize(to - from, 0);
                    let last = Filter::steady()[0];
                    if let Err(at) = last.try_residuals(&mut { ch.state }, ch.q, &ch.x[from..to], &mut scratch.units) {
                        jump = Some(jump.map_or(at, |j| j.min(at)));
                    }
                }
            } else if let Some((filter, tries)) = ch.dropped.filter(|_| !restart) {
                // Back to the filter a jump forced out, if that pays up to
                // the next design.
                let next_design = (unit / REDESIGN_UNITS + 1) * REDESIGN_UNITS * spa;
                let end = next_design.min(len).max(to);
                let (chosen, _) = choose_filter(ch, from, to, end, spa, vec![filter], false, &mut scratch);
                *change = chosen;
                ch.dropped = (chosen.is_none() && tries > 1).then_some((filter, tries - 1));
            }
            let before = ch.state;
            if let Some(c) = change {
                ch.filter = c.filter;
                if let Some(s) = &c.iir_state {
                    ch.state.iir = s.values;
                }
            }
            ch.units.resize(to - from, 0);
            let mut state = ch.state;
            if let Err(at) = ch.filter.try_residuals(&mut state, ch.q, &ch.x[from..to], &mut ch.units) {
                // The filter in use no longer fits this audio into 24 bits.
                // Without prediction every sample fits.
                jump = Some(jump.map_or(at, |j| j.min(at)));
                ch.dropped = Some((ch.filter, RECOVERY_TRIES));
                let with_iir = ch.filter.iir_order > 0 || change.is_some_and(|c| c.with_iir);
                *change = Some(FilterChange { filter: Filter::NONE, with_iir, iir_state: None });
                ch.filter = Filter::NONE;
                state = before;
                let fits = ch.filter.residuals(&mut state, ch.q, &ch.x[from..to], &mut ch.units);
                debug_assert!(fits);
            }
            ch.state = state;
        }
        if let Some(at) = jump.filter(|_| whole) {
            // Do the unit again as two blocks, cut at the jump.
            for (ch, &(filter, state, dropped, due)) in chans.iter_mut().zip(&saved) {
                (ch.filter, ch.state, ch.dropped, ch.due) = (filter, state, dropped, due);
            }
            split = Some(from + at.clamp(MIN_BLOCK, spa - MIN_BLOCK));
            continue;
        }
        // A block that is not as long as the one before says so.
        let block_size = (!restart && to - from != held_size).then_some(to - from);
        held_size = to - from;

        // Codes: per channel, what the block costs with the coding the
        // decoder holds and with the best one for this block.
        plans.clear();
        for (ch, change) in chans.iter().zip(&changes) {
            let keep = if restart { None } else { ch.coding.cost(&ch.units) };
            let (fresh, fresh_bits) = entropy::best(&ch.units, ch.coding.offset, MAX_HUFF_LSBS - ch.q);
            // When parameters are sent anyway, the held coding may still be
            // the cheaper one (it needs no offset).
            let (coding, data_bits) = match keep {
                Some(k) if k <= fresh_bits => (ch.coding, k),
                _ => (fresh, fresh_bits - entropy::offset_bits(fresh.offset, ch.coding.offset)),
            };
            scratch.header.clear();
            write_params(&mut scratch.header, change.as_ref(), coding, ch);
            plans.push(Plan { keep, coding, with_params: scratch.header.bit_len() as u32 + data_bits });
        }
        let forced = restart || block_size.is_some() || changes.iter().any(Option::is_some);
        let silent: Option<u32> = plans.iter().map(|p| p.keep).sum();
        let stated: u32 = plans.iter().map(|p| 1 + p.keep.map_or(p.with_params, |k| k.min(p.with_params))).sum();
        // A header costs its flag for "no restart header" and the five flags
        // of write_header_start on top of what the channels say.
        let header = forced || silent.is_none_or(|bits| 6 + stated < bits);

        if !restart {
            w.put_bit(header); // block_header_exists
        }
        if header {
            if !restart {
                w.put_bit(false); // restart_header_exists
            }
            block::write_header_start(&mut w, block_size, restart.then_some(&restart_params));
            for ((ch, change), plan) in chans.iter_mut().zip(&changes).zip(&plans) {
                // Dolby's encoder states every channel after a restart header.
                let send = restart || change.is_some() || plan.keep.is_none_or(|k| plan.with_params < k);
                w.put_bit(send);
                if send {
                    write_params(&mut w, change.as_ref(), plan.coding, ch);
                    ch.coding = plan.coding;
                }
            }
        }
        for i in 0..to - from {
            if bypass_bits > 0 {
                w.put(bypass_bits, u32::from(presentation.bypass[from + i]));
            }
            for ch in &chans {
                ch.coding.write(&mut w, ch.units[i]);
            }
        }
        max_lsbs = chans.iter().fold(max_lsbs, |m, ch| m.max(ch.coding.lsb_bits + ch.q));

        let last_in_segment = to % spa == 0;
        w.put_bit(last_in_segment);
        if last_in_segment {
            segments.push(std::mem::replace(&mut w, BitWriter::with_capacity(spa * channels * 2)));
        }
        from = to;
        index += 1;
    }

    Interval { segments, max_lsbs }
}

/// What a channel holds before a block that may have to be done again:
/// filter, state, a dropped filter and whether a design is due.
type Kept = (Filter, State, Option<(Filter, u8)>, bool);

/// What a block costs one channel.
struct Plan {
    /// Bits of block data with the coding the decoder holds, if it can
    /// express the block.
    keep: Option<u32>,
    /// The coding to send if parameters are sent.
    coding: Coding,
    /// Bits of the channel's parameters and its block data with `coding`.
    with_params: u32,
}

#[derive(Default)]
struct Scratch {
    units: Vec<i32>,
    header: BitWriter,
    /// Set when a filter that was tried met a sample it could not code.
    jump: bool,
}

/// A channel's parameters as the header says them.
fn write_params(w: &mut BitWriter, change: Option<&FilterChange>, coding: Coding, ch: &Channel) {
    let offset = (coding.offset != ch.coding.offset).then_some(coding.offset);
    block::write_channel_params(w, change, offset, coding.book, coding.lsb_bits + ch.q);
}

/// Bits of block data for `x[from..end]` with `filter`, starting from
/// `state`: the first block ends at `to`, the rest are whole access units,
/// and every block gets its own best coding. `None` when the first block has
/// a residual that does not fit. A later block where one does not fit counts
/// as coded without the filter, and `recover` bits for the headers that take
/// the filter away and bring it back.
#[allow(clippy::too_many_arguments)]
fn window_cost(
    filter: &Filter,
    mut state: State,
    ch: &Channel,
    from: usize,
    to: usize,
    end: usize,
    spa: usize,
    recover: u64,
    scratch: &mut Scratch,
) -> Option<u64> {
    let units = &mut scratch.units;
    let max_lsb_bits = MAX_HUFF_LSBS - ch.q;
    let (mut a, mut b) = (from, to);
    let mut total = 0u64;
    loop {
        units.resize(b - a, 0);
        let before = state;
        if !filter.residuals(&mut state, ch.q, &ch.x[a..b], units) {
            scratch.jump = true;
            if a == from {
                return None;
            }
            state = before;
            let fits = Filter::NONE.residuals(&mut state, ch.q, &ch.x[a..b], units);
            debug_assert!(fits);
            // An IIR filter comes back with the state it is sent with.
            if filter.iir_order > 0 {
                state.iir = [0; MAX_IIR];
            }
            total += recover;
        }
        total += u64::from(entropy::best(units, 0, max_lsb_bits).1);
        if b >= end {
            return Some(total);
        }
        (a, b) = (b, (b + spa).min(end));
    }
}

/// The filter of `candidates` to switch to at the block `from..to`, if one
/// codes the audio up to `end` in fewer bits than the filter in use, its own
/// header included. Also tells whether any candidate that predicts could
/// code the block at all.
///
/// With `steady`, the two predictors of [`Filter::steady`] join the
/// candidates when one of them met a jump: the designs made on such a
/// stretch are bent by it.
#[allow(clippy::too_many_arguments)]
fn choose_filter(
    ch: &Channel,
    from: usize,
    to: usize,
    end: usize,
    spa: usize,
    mut candidates: Vec<Filter>,
    steady: bool,
    scratch: &mut Scratch,
) -> (Option<FilterChange>, bool) {
    // Bits of the header that states a filter, over one that says nothing
    // about filters (2 + 1 + 2 + 5 bits).
    let header = |change: &FilterChange, scratch: &mut Scratch| {
        scratch.header.clear();
        block::write_channel_params(&mut scratch.header, Some(change), None, 0, 0);
        scratch.header.bit_len() as u64 - 10
    };
    let iir_state = (ch.filter.iir_order > 0).then(|| IirState::nearest(&ch.state.iir[..ch.filter.iir_order]));
    let again = FilterChange { filter: ch.filter, with_iir: ch.filter.iir_order > 0, iir_state };
    let recover = if ch.filter.is_none() { 0 } else { header(&again, scratch) + 8 };
    scratch.jump = false;
    let keep = window_cost(&ch.filter, ch.state, ch, from, to, end, spa, recover, scratch);
    let mut best: Option<(u64, FilterChange)> = None;
    let mut fitted = false;
    let (mut next, mut offer) = (0, steady);
    loop {
        if next == candidates.len() {
            if !(offer && scratch.jump) {
                break;
            }
            offer = false;
            let more: Vec<Filter> = Filter::steady().into_iter().filter(|f| !candidates.contains(f)).collect();
            candidates.extend(more);
            continue;
        }
        let filter = candidates[next];
        next += 1;
        if filter == ch.filter {
            fitted |= keep.is_some() && !filter.is_none();
            continue;
        }
        let iir_state = (filter.iir_order > 0).then(|| warm_iir_state(&filter, ch, from));
        let change = FilterChange { filter, with_iir: filter.iir_order > 0 || ch.filter.iir_order > 0, iir_state };
        let mut state = ch.state;
        if let Some(s) = &iir_state {
            state.iir = s.values;
        }
        let stated = header(&change, scratch);
        let recover = if filter.is_none() { 0 } else { stated + 8 };
        let Some(data) = window_cost(&filter, state, ch, from, to, end, spa, recover, scratch) else {
            continue;
        };
        fitted |= !filter.is_none();
        let total = data + stated;
        if best.as_ref().is_none_or(|(bits, _)| total < *bits) {
            best = Some((total, change));
        }
    }
    let chosen = match (keep, best) {
        (Some(keep), Some((bits, change))) => (bits < keep).then_some(change),
        (None, Some((_, change))) => Some(change),
        (_, None) => None,
    };
    (chosen, fitted)
}

/// The state to send with an IIR filter that starts at sample `at`: the
/// prediction errors the filter leaves when it is run over the samples just
/// before, which is what its state would be had it been in use already.
fn warm_iir_state(filter: &Filter, ch: &Channel, at: usize) -> IirState {
    let start = at.saturating_sub(IIR_WARM_UP);
    let mut state = State::default();
    for (k, slot) in state.fir.iter_mut().enumerate() {
        *slot = if start > k { ch.x[start - 1 - k] } else { 0 };
    }
    let mut units = vec![0; at - start];
    let wanted =
        if filter.residuals(&mut state, ch.q, &ch.x[start..at], &mut units) { state.iir } else { [0; MAX_IIR] };
    IirState::nearest(&wanted[..filter.iir_order])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bits_of(interval: &Interval) -> usize {
        interval.segments.iter().map(BitWriter::bit_len).sum()
    }

    fn encode(samples: &[i32], channels: usize, spa: usize, iir: bool) -> Interval {
        let plain = Presentation { matrix_channels: channels, ..Presentation::default() };
        encode_interval(samples, channels, spa, Tuning { iir, decorrelation: false }, &plain, 0)
    }

    fn music(frames: usize, channels: usize, shift: u32) -> Vec<i32> {
        (0..frames * channels)
            .map(|i| {
                let (n, c) = ((i / channels) as f64, (i % channels) as f64);
                let v = 300_000.0 * (n * (0.02 + 0.013 * c)).sin() + 40_000.0 * (n * 0.41).sin();
                let noise = ((i as u64 * 2_654_435_761) >> 7 & 0x3FF) as i32 - 512;
                ((v as i32 + noise) >> shift) << shift
            })
            .collect()
    }

    #[test]
    fn limits_cover_the_interval() {
        let x = music(40 * 128, 2, 0);
        let i = encode(&x, 2, 40, true);
        assert_eq!(i.segments.len(), 128);
        assert!(i.max_lsbs >= 10 && i.max_lsbs <= 20, "{}", i.max_lsbs);
        // Far below the 24 bits per sample of plain coding.
        assert!(bits_of(&i) < 40 * 128 * 2 * 13, "{}", bits_of(&i));
    }

    #[test]
    fn unused_low_bits_cost_nothing() {
        let wide = encode(&music(40 * 16, 2, 0), 2, 40, false);
        let x: Vec<i32> = music(40 * 16, 2, 0).iter().map(|&s| s << 4).collect();
        let shifted = encode(&x, 2, 40, false);
        // The same residuals, and 4 bits per channel for the quantiser steps.
        assert_eq!(bits_of(&shifted), bits_of(&wide) + 8);
        assert_eq!(shifted.max_lsbs, wide.max_lsbs + 4);
    }

    #[test]
    fn padding_after_loud_audio_costs_next_to_nothing() {
        // A loud tone close to half the sample rate that stops dead where
        // the padding begins: the hardest ending there is.
        let (spa, units, padding) = (160usize, 4usize, 80usize);
        let frames = spa * units;
        let mut x: Vec<i32> = (0..frames * 2).map(|i| (7_000_000.0 * ((i / 2) as f64 * 3.0).sin()) as i32).collect();
        x[(frames - padding) * 2..].fill(0);
        let plain = Presentation { matrix_channels: 2, ..Presentation::default() };
        let whole = encode_interval(&x, 2, spa, Tuning { iir: true, decorrelation: false }, &plain, 0);
        let cut = encode_interval(&x, 2, spa, Tuning { iir: true, decorrelation: false }, &plain, padding);
        let (last_whole, last_cut) = (whole.segments[units - 1].bit_len(), cut.segments[units - 1].bit_len());
        // One block pays for the step in all 160 samples; two blocks code
        // the audio like the unit before and the zeros in no bits at all.
        assert!(last_cut * 2 < last_whole, "{last_cut} against {last_whole}");
        assert!(last_cut < cut.segments[units - 2].bit_len(), "{last_cut}");
        // The other units do not change.
        for u in 0..units - 1 {
            assert_eq!(whole.segments[u].bit_len(), cut.segments[u].bit_len());
        }
        // A block is never shorter than 8 samples: with 3 samples of padding
        // the second block takes 5 of audio with it.
        let short = encode_interval(&x, 2, spa, Tuning { iir: true, decorrelation: false }, &plain, 3);
        assert_eq!(short.segments.len(), units);
    }

    #[test]
    fn silence_is_a_handful_of_bits() {
        let i = encode(&vec![0; 80 * 3 * 2], 2, 80, true);
        assert_eq!(i.max_lsbs, 0);
        // Restart block header and data, second block header, one flag for
        // each of the other units.
        assert!(bits_of(&i) < 80, "{}", bits_of(&i));
    }

    #[test]
    fn full_scale_noise_falls_back_to_plain_coding() {
        let mut seed = 99u64;
        let x: Vec<i32> = (0..40 * 9)
            .map(|_| {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                (seed >> 40) as i32 - (1 << 23)
            })
            .collect();
        let i = encode(&x, 1, 40, true);
        assert_eq!(i.max_lsbs, 24);
        assert!(bits_of(&i) <= 40 * 9 * 24 + 100, "{}", bits_of(&i));
    }

    #[test]
    fn a_presentation_adds_its_matrices_and_bypassed_bits() {
        use crate::matrix::UNITY;
        let x = music(40 * 4, 2, 0);
        let plain = encode(&x, 2, 40, false);
        let matrices = [Matrix::new(0, &[(0, -2 * UNITY), (2, -11_584)], true), Matrix::new(1, &[(1, -UNITY)], false)];
        let bypass: Vec<u8> = (0..160).map(|i| u8::from(i % 3 == 0)).collect();
        let presentation = Presentation {
            matrices: &matrices,
            syntax: Syntax::B,
            matrix_channels: 4,
            output_shift: 1,
            steps_below: &[0, 3],
            own_steps: &[],
            bypass: &bypass,
        };
        let with = encode_interval(&x, 2, 40, Tuning { iir: false, decorrelation: false }, &presentation, 0);
        // The matrix list, four shifts, four steps, and one bit per sample.
        let list = 4 + (4 + 4 + 1 + 4 + 2 * 10 + 4) + (4 + 4 + 1 + 4 + 2 + 4);
        assert_eq!(bits_of(&with), bits_of(&plain) + list + 4 * 4 + 4 * 4 + 160);
    }

    /// A square wave between the two ends of the 24-bit range, a jump every
    /// `half` samples.
    fn square(frames: usize, half: usize) -> Vec<i32> {
        (0..frames).map(|n| if (n / half) % 2 == 0 { (1 << 23) - 1 } else { -(1 << 23) }).collect()
    }

    #[test]
    fn a_unit_with_a_jump_is_cut_in_two() {
        // Jumps every 240 samples: in units 6, 12, 18 and so on, at their
        // first sample, and a level in between.
        let x = square(40 * 64, 240);
        let i = encode(&x, 1, 40, true);
        assert_eq!(i.segments.len(), 64);
        let bits: Vec<usize> = i.segments.iter().map(BitWriter::bit_len).collect();
        // A unit on a level: a few bits. A unit with a jump: 8 samples as
        // they are, and the headers that take the filter away and bring it
        // back.
        for (unit, &bits) in bits.iter().enumerate().skip(2) {
            if unit % 6 == 0 {
                assert!((8 * 24..8 * 24 + 120).contains(&bits), "unit {unit}: {bits} bits");
            } else {
                assert!(bits < 60, "unit {unit}: {bits} bits");
            }
        }
        // Jumps in the middle of units, and too close to their ends for a
        // block of their own.
        for half in [100, 233, 241, 77] {
            let x = square(40 * 64, half);
            let total = bits_of(&encode(&x, 1, 40, false));
            let jumps = 40 * 64 / half;
            assert!(total < jumps * 32 * 24 + 64 * 60, "a jump every {half}: {total} bits");
        }
    }

    #[test]
    fn channels_of_a_substream_jump_at_their_own_places() {
        // One cut per unit, at the first jump: the other channel's jump
        // falls into one of the two blocks and costs that block only.
        let a = square(40 * 32, 240);
        let b = square(40 * 32, 250);
        let x: Vec<i32> = a.iter().zip(&b).flat_map(|(&a, &b)| [a, b]).collect();
        let total = bits_of(&encode(&x, 2, 40, true));
        assert!(total < 40 * 32 * 2 * 3, "{total} bits");
    }
}
