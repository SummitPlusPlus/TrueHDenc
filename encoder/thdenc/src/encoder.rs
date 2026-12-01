//! The encoder: PCM in, access units out.

use std::io::{Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::bits::BitWriter;
use crate::check::LosslessCheck;
use crate::coder::{self, Interval, Presentation, Tuning};
use crate::decorrelate;
use crate::fold::Fold;
use crate::format::{Format, Layout, MAJOR_SYNC_INTERVAL};
use crate::matrix::Syntax;
use crate::restart::{HiresTiming, RestartHeader, SyncWord};
use crate::schedule::{DecoderBuffer, Schedule};
use crate::sync::MajorSync;
use crate::unit;
use crate::Error;

/// What to encode.
///
/// Build one with [`Config::new`] and change the public fields as needed; the
/// struct will grow fields in later versions.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Config {
    /// Channel layout, which also fixes the order of the interleaved input.
    pub layout: Layout,
    /// 44,100, 48,000, 88,200, 96,000, 176,400 or 192,000 Hz.
    pub sample_rate: u32,
    /// Bits per input sample, 16 to 24. The stream always carries 24-bit
    /// words; shorter samples are stored in the upper bits.
    pub bit_depth: u8,
    /// Threads to encode with; 0 counts as 1. Restart intervals (128 access
    /// units, about 0.1 s of audio) are independent of each other, so that
    /// many are encoded at a time. The stream is the same, byte for byte,
    /// for any number of threads. [`Config::new`] sets the number of cores
    /// the machine reports, at most [`MAX_THREADS`](Self::MAX_THREADS).
    pub threads: usize,
    /// Sample frames the caller expects to write, if known. Only passed
    /// through to the progress callback.
    pub total_frames: Option<u64>,
    /// Let the encoder use prediction filters with an IIR part where they
    /// make the stream smaller. On by default. Every decoder must support
    /// them and Dolby's own encoder writes them; switching them off only
    /// serves comparisons.
    pub iir_prediction: bool,
    /// Let the encoder store a channel as what the channels below it do not
    /// predict, where that makes the stream smaller. On by default; Dolby's
    /// own encoder writes such matrices. Switching it off only serves
    /// comparisons.
    pub decorrelation: bool,
    /// Longest time, in milliseconds, an access unit should wait in the
    /// decoder's buffer before it plays: 75 by default, the most TrueHD
    /// allows. The peak data rate is the lowest that keeps every unit within
    /// it. A shorter time raises the peak rate and shrinks the buffers the
    /// decoder needs; Dolby's own 7.1 title keeps its units 18 ms at most.
    /// Values above 75 count as 75 and 0 as 1. If the audio cannot be
    /// delivered within it even at TrueHD's highest rate, the stream is
    /// scheduled for 75 ms. Added in step 8 for the Arc test kit; the app
    /// leaves it at 75.
    pub max_fifo_delay_ms: u32,
}

impl Config {
    /// Most threads [`Config::new`] chooses by itself.
    pub const MAX_THREADS: usize = 16;

    /// A configuration with a thread per core and no expected length.
    pub fn new(layout: Layout, sample_rate: u32, bit_depth: u8) -> Self {
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        Self {
            layout,
            sample_rate,
            bit_depth,
            threads: cores.min(Self::MAX_THREADS),
            total_frames: None,
            iir_prediction: true,
            decorrelation: true,
            max_fifo_delay_ms: 75,
        }
    }
}

/// Passed to the progress callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Progress {
    /// Sample frames encoded so far.
    pub frames_done: u64,
    /// [`Config::total_frames`].
    pub frames_total: Option<u64>,
}

/// Asks a running encoder to stop. Cheap to clone and safe to use from
/// another thread.
#[derive(Debug, Clone)]
pub struct CancelHandle(Arc<AtomicBool>);

impl CancelHandle {
    /// Ask the encoder to stop. It notices before it starts on the next
    /// restart intervals (one per thread, about 0.1 s of audio each):
    /// [`Encoder::write`] and [`Encoder::finish`] then return
    /// [`Error::Cancelled`].
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether [`cancel`](Self::cancel) was called.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// What [`Encoder::finish`] reports about the finished stream.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Summary {
    /// Sample frames of audio in the stream.
    pub frames: u64,
    /// Sample frames of silence added to complete the last access unit. The
    /// end-of-stream marker tells a decoder to drop them.
    pub padding_frames: u32,
    /// Access units written.
    pub access_units: u64,
    /// Access units that carry a major sync.
    pub major_syncs: u64,
    /// Length of the stream in bytes.
    pub bytes: u64,
    /// Largest access unit in bytes.
    pub largest_access_unit: u32,
    /// `peak_data_rate` as written into every major sync, in units of 1/16
    /// bit per sample period: the lowest rate that delivers every access
    /// unit within 75 ms of its playback and within the decoders' buffers.
    pub peak_data_rate: u32,
    /// The same rate in bits per second.
    pub peak_bits_per_second: u64,
    /// Longest time an access unit waits in the decoder's FIFO, in samples.
    pub fifo_delay_samples: u32,
    /// Access units sent ahead of their frame, because the peak rate does
    /// not deliver them in one frame.
    pub held_back_access_units: u64,
    /// The buffer each decoder (2ch, and 6ch and 8ch where the stream has
    /// presentations of their own for them) needs, with its limit.
    pub decoder_buffers: Vec<DecoderBuffer>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Running,
    Cancelled,
    Failed,
}

type ProgressFn = Box<dyn FnMut(Progress) + Send>;

/// Encodes PCM into a Dolby TrueHD elementary stream.
///
/// ```no_run
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// use thdenc::{Config, Encoder, Layout};
/// let file = std::io::BufWriter::new(std::fs::File::create("out.thd")?);
/// let mut enc = Encoder::new(Config::new(Layout::Stereo, 48_000, 24), file)?;
/// enc.on_progress(|p| eprintln!("{} frames", p.frames_done));
/// let cancel = enc.cancel_handle(); // hand this to the Stop button
/// # let pcm: Vec<i32> = Vec::new();
/// enc.write(&pcm)?; // interleaved samples, as often as needed
/// let summary = enc.finish()?;
/// # let _ = (cancel, summary);
/// # Ok(()) }
/// ```
///
/// The sink has to seek because some fields of a stream are known only at its
/// end: `finish` goes back and writes them. Until `finish` has returned `Ok`
/// the sink does not hold a valid stream, and after an error or a cancel the
/// caller should delete what was written.
pub struct Encoder<W: Write + Seek> {
    format: Format,
    total_frames: Option<u64>,
    sink: W,
    /// Sink position of the stream's first byte.
    base: u64,
    /// Bytes handed to the sink so far.
    written: u64,
    /// Access units of the current restart interval, not yet handed over.
    out: Vec<u8>,
    /// Input not yet in an access unit: interleaved 24-bit values. A restart
    /// interval is coded as a whole, one per thread at a time, and at least
    /// one sample frame is held back, because the last access unit of the
    /// stream is written differently and only `finish` knows which it is.
    pending: Vec<i32>,
    tuning: Tuning,
    threads: usize,
    frames_in: u64,
    access_units: u64,
    /// Per substream, the lossless check of the restart interval before the
    /// one being written: the next restart header carries it.
    lossless: Vec<u8>,
    hires: HiresTiming,
    /// Stream offsets of every `major_sync_info()`.
    major_sync_offsets: Vec<u64>,
    /// Sizes of the units written, for the arrival schedule.
    schedule: Schedule,
    largest_unit: usize,
    progress: Option<ProgressFn>,
    cancel: Arc<AtomicBool>,
    state: State,
}

impl<W: Write + Seek> Encoder<W> {
    /// Start a stream at the sink's current position.
    pub fn new(config: Config, mut sink: W) -> Result<Self, Error> {
        let format = Format::new(config.layout, config.sample_rate, config.bit_depth)?;
        let base = sink.stream_position()?;
        Ok(Self {
            format,
            total_frames: config.total_frames,
            sink,
            base,
            written: 0,
            out: Vec::with_capacity(64 * 1024),
            pending: Vec::new(),
            tuning: Tuning { iir: config.iir_prediction, decorrelation: config.decorrelation },
            threads: config.threads.max(1),
            frames_in: 0,
            access_units: 0,
            lossless: vec![0; format.substreams],
            hires: HiresTiming::new(),
            major_sync_offsets: Vec::new(),
            schedule: Schedule::with_target(&format, config.max_fifo_delay_ms),
            largest_unit: 0,
            progress: None,
            cancel: Arc::new(AtomicBool::new(false)),
            state: State::Running,
        })
    }

    /// Call `callback` once per restart interval (128 access units, about
    /// 0.1 s of audio) and once more when the stream is finished. With
    /// several threads the calls come in groups, one group per batch of
    /// intervals.
    pub fn on_progress(&mut self, callback: impl FnMut(Progress) + Send + 'static) {
        self.progress = Some(Box::new(callback));
    }

    /// A handle that stops this encoder.
    pub fn cancel_handle(&self) -> CancelHandle {
        CancelHandle(self.cancel.clone())
    }

    /// Encode more audio.
    ///
    /// `samples` holds whole sample frames, interleaved in the order of the
    /// configured [`Layout`] (the order of a WAVE file with those channels),
    /// each sample a signed number of
    /// [`Config::bit_depth`] bits. Any number of frames may be passed per
    /// call.
    ///
    /// A call refused for its input ([`Error::PartialFrame`],
    /// [`Error::SampleOutOfRange`]) takes none of it, and the encoder goes
    /// on with the next call. After any other error the stream is broken and
    /// every later call returns [`Error::Aborted`].
    pub fn write(&mut self, samples: &[i32]) -> Result<(), Error> {
        self.check_state()?;
        let channels = self.format.channels;
        if samples.len() % channels != 0 {
            return Err(Error::PartialFrame { samples: samples.len(), channels });
        }
        let (depth, shift) = (self.format.bit_depth, self.format.input_shift);
        if let Some(&value) = samples.iter().find(|&&s| s >> (depth - 1) != 0 && s >> (depth - 1) != -1) {
            return Err(Error::SampleOutOfRange { value, bit_depth: depth as u8 });
        }
        match self.format.input_order {
            None => self.pending.extend(samples.iter().map(|&s| s << shift)),
            Some(order) => {
                for frame in samples.chunks_exact(channels) {
                    self.pending.extend(order[..channels].iter().map(|&c| frame[c] << shift));
                }
            }
        }
        self.frames_in += (samples.len() / channels) as u64;

        // One restart interval per thread at a time.
        let batch = self.format.values_per_au() * MAJOR_SYNC_INTERVAL as usize * self.threads;
        let pending = std::mem::take(&mut self.pending);
        let mut done = 0;
        let mut result = Ok(());
        while pending.len() - done > batch {
            result = self.encode_intervals(&pending[done..done + batch], None);
            if result.is_err() {
                break;
            }
            done += batch;
        }
        self.pending = pending;
        self.pending.drain(..done);
        self.track(result)
    }

    /// Write the last access unit, fill in the fields that depend on the
    /// whole stream, and flush the sink.
    pub fn finish(mut self) -> Result<Summary, Error> {
        self.check_state()?;
        let result = self.finish_stream();
        self.track(result)
    }

    fn finish_stream(&mut self) -> Result<Summary, Error> {
        if self.pending.is_empty() {
            return Err(Error::NoAudio);
        }
        let unit_len = self.format.values_per_au();
        let mut last = std::mem::take(&mut self.pending);
        let whole = last.len().div_ceil(unit_len) * unit_len;
        let padding = (whole - last.len()) / self.format.channels;
        last.resize(whole, 0);
        self.encode_intervals(&last, Some(padding))?;
        self.hand_over()?;

        // The second phase: the peak rate and the arrival times that need
        // the whole stream (`schedule.rs`).
        let (solved, delays) = self.schedule.solve()?;
        let major_sync = MajorSync::new(&self.format, solved.peak_data_rate).to_bytes();
        for &offset in &self.major_sync_offsets {
            self.sink.seek(SeekFrom::Start(self.base + offset))?;
            self.sink.write_all(&major_sync)?;
        }
        for (offset, header) in self.schedule.patches(&delays) {
            self.sink.seek(SeekFrom::Start(self.base + offset))?;
            self.sink.write_all(&header)?;
        }
        self.sink.seek(SeekFrom::Start(self.base + self.written))?;
        self.sink.flush()?;
        self.report_progress(self.frames_in);

        Ok(Summary {
            frames: self.frames_in,
            padding_frames: padding as u32,
            access_units: self.access_units,
            major_syncs: self.major_sync_offsets.len() as u64,
            bytes: self.written,
            largest_access_unit: self.largest_unit as u32,
            peak_data_rate: solved.peak_data_rate,
            peak_bits_per_second: u64::from(solved.peak_data_rate) * u64::from(self.format.sample_rate) / 16,
            fifo_delay_samples: solved.max_delay,
            held_back_access_units: solved.held_back,
            decoder_buffers: solved.buffers,
        })
    }

    /// Encode `samples`: whole access units of interleaved 24-bit values, at
    /// most one restart interval per thread. `end_of_stream` is set when the
    /// stream ends with them and gives the sample periods of padding at
    /// their end.
    ///
    /// The intervals are coded side by side and written in their order.
    /// Nothing in the coding of one depends on another (`coder.rs`), so the
    /// stream does not depend on how many threads there are.
    fn encode_intervals(&mut self, samples: &[i32], end_of_stream: Option<usize>) -> Result<(), Error> {
        // The point where a cancel is noticed.
        if self.cancel.load(Ordering::Relaxed) {
            self.state = State::Cancelled;
            return Err(Error::Cancelled);
        }
        let (format, tuning) = (self.format, self.tuning);
        let interval_len = format.values_per_au() * MAJOR_SYNC_INTERVAL as usize;
        let intervals: Vec<&[i32]> = samples.chunks(interval_len).collect();
        let last = intervals.len() - 1;
        let code = |index: usize| {
            let padding = if index == last { end_of_stream.unwrap_or(0) } else { 0 };
            code_substreams(intervals[index], &format, tuning, padding)
        };
        let coded: Vec<Vec<CodedSubstream>> = std::thread::scope(|scope| {
            let code = &code;
            let others: Vec<_> = (1..intervals.len()).map(|index| scope.spawn(move || code(index))).collect();
            let first = code(0);
            std::iter::once(first)
                .chain(others.into_iter().map(|t| t.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))))
                .collect()
        });
        for (index, substreams) in coded.into_iter().enumerate() {
            let units = intervals[index].len() / format.values_per_au();
            self.write_interval(&substreams, units, if index == last { end_of_stream } else { None })?;
        }
        Ok(())
    }

    /// Write one coded restart interval of `units` access units.
    /// `end_of_stream` is set for the last interval of the stream and gives
    /// the sample periods of padding at its end.
    fn write_interval(
        &mut self,
        substreams: &[CodedSubstream],
        units: usize,
        end_of_stream: Option<usize>,
    ) -> Result<(), Error> {
        let format = self.format;
        let spa = format.samples_per_au;
        // A restart interval begins: finished units go to the sink, and
        // progress is told.
        self.hand_over()?;
        self.report_progress((self.access_units * spa as u64).min(self.frames_in));

        let mut blocks: Vec<_> = substreams.iter().map(|s| s.interval.segments.iter()).collect();
        // One bit of the timing field per restart point, the same in every
        // substream.
        let hires = self.hires.next_bit(self.access_units * spa as u64);
        for index in 0..units {
            let major = index == 0;
            // Timing. output_timing is the sample number of the unit's first
            // sample (2018, §4.7.2), so the stream starts at sample 0. Every
            // unit is written to arrive one access unit before it is played,
            // which is Dolby's schedule wherever the peak rate holds no unit
            // back; `finish` corrects the others (`schedule.rs`).
            let sample_number = self.access_units * spa as u64;
            let output_timing = sample_number as u16;
            let input_timing = output_timing.wrapping_sub(spa as u16);
            let end = if index + 1 == units { end_of_stream } else { None };

            let mut segments = Vec::with_capacity(substreams.len());
            for ((sub, blocks), check) in substreams.iter().zip(&mut blocks).zip(&self.lossless) {
                let blocks = blocks.next().expect("one segment per access unit");
                let mut w = BitWriter::with_capacity(blocks.bit_len() / 8 + 32);
                if major {
                    w.put_bit(true); // block_header_exists
                    w.put_bit(true); // restart_header_exists
                    let ch_assign: Vec<u32> = (0..=sub.max_matrix_chan).collect();
                    RestartHeader {
                        sync_word: sub.sync_word,
                        output_timing,
                        min_chan: sub.min_chan,
                        max_chan: sub.max_chan,
                        max_matrix_chan: sub.max_matrix_chan,
                        dither_shift: 0,
                        dither_seed: 0,
                        max_shift: sub.max_shift,
                        max_lsbs: sub.interval.max_lsbs,
                        max_bits: sub.max_bits,
                        lossless_check: *check,
                        hires_output_timing: hires,
                        ch_assign: &ch_assign,
                    }
                    .write(&mut w);
                }
                w.append(blocks);
                segments.push(unit::finish_segment(w, end));
            }

            // The peak rate is not known yet. The limit stands in until
            // `finish` writes the real value.
            let major_sync = major.then(|| MajorSync::new(&format, format.peak_limit).to_bytes());
            let unit = unit::assemble(input_timing, major_sync.as_ref(), &segments)
                .ok_or(Error::AccessUnitTooLarge { access_unit: self.access_units })?;
            // What a decoder of each presentation reads of the unit: the
            // header, the major sync, and the directory entries and segments
            // of the substreams it decodes.
            let mut words = [0u16; 3];
            let mut bytes = unit.len() - segments.iter().map(|s| s.len() + 2).sum::<usize>();
            for (word, segment) in words.iter_mut().zip(&segments) {
                bytes += segment.len() + 2;
                *word = (bytes / 2) as u16;
            }
            self.schedule.push(unit[0], &words[..segments.len()])?;
            self.largest_unit = self.largest_unit.max(unit.len());
            if major {
                self.major_sync_offsets.push(self.written + self.out.len() as u64 + 4);
            }
            self.out.extend_from_slice(&unit);
            self.access_units += 1;
        }
        for (check, sub) in self.lossless.iter_mut().zip(substreams) {
            *check = sub.lossless_check;
        }
        Ok(())
    }

    fn hand_over(&mut self) -> Result<(), Error> {
        self.sink.write_all(&self.out)?;
        self.written += self.out.len() as u64;
        self.out.clear();
        Ok(())
    }

    fn report_progress(&mut self, frames_done: u64) {
        if let Some(callback) = &mut self.progress {
            callback(Progress { frames_done, frames_total: self.total_frames });
        }
    }

    fn check_state(&self) -> Result<(), Error> {
        match self.state {
            State::Running => Ok(()),
            State::Cancelled => Err(Error::Cancelled),
            State::Failed => Err(Error::Aborted),
        }
    }

    /// After any error the stream in the sink is incomplete, so every later
    /// call fails too.
    fn track<T>(&mut self, result: Result<T, Error>) -> Result<T, Error> {
        if result.is_err() && self.state == State::Running {
            self.state = State::Failed;
        }
        result
    }
}

/// One substream's part of a restart interval: its coded channels and what
/// its restart header says about the presentation it completes.
struct CodedSubstream {
    interval: Interval,
    sync_word: SyncWord,
    min_chan: u32,
    max_chan: u32,
    max_matrix_chan: u32,
    max_shift: u32,
    /// Bits of the presentation's largest sample, sign included, as Dolby's
    /// encoder counts them (`docs/research/step2-lossless-coding.md` §1).
    max_bits: u32,
    /// Check word over the presentation's samples; the next restart header
    /// carries it.
    lossless_check: u8,
}

/// `max_bits` and the lossless check of a presentation: `pcm` is what a
/// decoder outputs for it, interleaved in matrix channel order.
fn presentation_words(pcm: &[i32], channels: usize) -> (u32, u8) {
    let mut check = LosslessCheck::default();
    let mut magnitude = 0u32;
    for frame in pcm.chunks_exact(channels) {
        for (channel, &sample) in frame.iter().enumerate() {
            check.add(channel, sample);
            magnitude |= (sample ^ (sample >> 31)) as u32;
        }
    }
    ((32 - magnitude.leading_zeros() + 1).min(24), check.value())
}

/// Code one restart interval of `samples` (interleaved 24-bit values, whole
/// access units, the last `padding` sample periods being the zeros that
/// complete the stream's last unit) into the substreams of `format`'s layout.
fn code_substreams(samples: &[i32], format: &Format, tuning: Tuning, padding: usize) -> Vec<CodedSubstream> {
    let spa = format.samples_per_au;
    match format.channels {
        // Three channels or more: substream 0 stores a stereo downmix, the
        // others the channels up to where the layout ends them (5.1: 2 to
        // 5; 7.1, as in Dolby's own stream: 2 to 5, then 6 and 7). The last
        // substream's matrices undo the downmixes; the matrices of the ones
        // below turn what is stored up to there into the stereo and, with
        // three substreams, the middle presentation (`fold.rs`). Each
        // substream's check words are those of the presentation it
        // completes.
        channels if channels > 2 => {
            let fold = Fold::new(samples, format.layout, tuning.decorrelation, spa);
            let top = format.substreams - 1;
            (0..format.substreams)
                .map(|index| {
                    let (first, end) = (if index == 0 { 0 } else { format.ends[index - 1] }, format.ends[index]);
                    let own: Vec<i32> =
                        fold.stored.chunks_exact(channels).flat_map(|f| f[first..end].iter().copied()).collect();
                    let steps_below = vec![fold.step; first];
                    // The step of a channel a matrix writes to is part of
                    // the presentation: all channels of a downmix, and in
                    // the last substream the predicted ones.
                    let own_steps: Vec<Option<u32>> =
                        (first..end).map(|c| (index != top || fold.predicted[c]).then_some(fold.step)).collect();
                    // 0x31EA is the only word permitted in substream 0;
                    // above it, the word Dolby's encoder writes.
                    let (sync_word, syntax) =
                        if index == 0 { (SyncWord::A, Syntax::A) } else { (SyncWord::B, Syntax::B) };
                    let (presentation, max_shift, (max_bits, lossless_check)) = if index == top {
                        let restore = Presentation {
                            matrices: &fold.restore,
                            syntax,
                            matrix_channels: end,
                            output_shift: fold.shift,
                            steps_below: &steps_below,
                            own_steps: &own_steps,
                            bypass: &fold.bypass,
                        };
                        (restore, fold.shift, presentation_words(samples, end))
                    } else {
                        let lower = &fold.lower[index];
                        let downmix = Presentation {
                            matrices: &lower.matrices,
                            syntax,
                            matrix_channels: end,
                            output_shift: lower.output_shift,
                            steps_below: &steps_below,
                            own_steps: &own_steps,
                            bypass: &[],
                        };
                        (downmix, lower.output_shift, presentation_words(&fold.presentation(lower), end))
                    };
                    let interval = coder::encode_interval(&own, end - first, spa, tuning, &presentation, padding);
                    CodedSubstream {
                        interval,
                        sync_word,
                        min_chan: first as u32,
                        max_chan: end as u32 - 1,
                        max_matrix_chan: end as u32 - 1,
                        max_shift,
                        max_bits,
                        lossless_check,
                    }
                })
                .collect()
        }
        // Mono and stereo: one substream. It stores the input as it is, or
        // in stereo the first channel and what that does not predict of the
        // second (`decorrelate.rs`).
        channels => {
            let prediction = (tuning.decorrelation && channels == 2)
                .then(|| {
                    let or = |c: usize| samples.iter().skip(c).step_by(2).fold(0, |a, &s| a | s);
                    // The step both channels share, and the second's own.
                    let (step, own) = (decorrelate::step_of(or(0) | or(1)), decorrelate::step_of(or(1)));
                    (or(0) != 0 && or(1) != 0)
                        .then(|| decorrelate::predict(samples, 2, 1, &[0], step, own, 1, spa).map(|p| (p, step)))
                })
                .flatten()
                .flatten();
            let step = prediction.as_ref().map_or(0, |p| p.1);
            let prediction = prediction.map(|p| p.0);
            let mut stored = Vec::new();
            let mut plain = Presentation { matrix_channels: channels, ..Presentation::default() };
            let own_steps = [None, Some(step)];
            if let Some(p) = &prediction {
                stored = samples.to_vec();
                for (frame, &value) in stored.chunks_exact_mut(channels).zip(&p.values) {
                    frame[p.matrix.dest] = value;
                }
                plain.matrices = std::slice::from_ref(&p.matrix);
                plain.own_steps = &own_steps;
            }
            let samples_in = samples;
            let samples = if prediction.is_some() { &stored[..] } else { samples };
            let interval = coder::encode_interval(samples, channels, spa, tuning, &plain, padding);
            let samples = samples_in;
            let (max_bits, lossless_check) = presentation_words(samples, channels);
            let max_chan = channels as u32 - 1;
            vec![CodedSubstream {
                interval,
                sync_word: SyncWord::A,
                min_chan: 0,
                max_chan,
                max_matrix_chan: max_chan,
                max_shift: 0,
                max_bits,
                lossless_check,
            }]
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn encode(config: Config, samples: &[i32]) -> (Vec<u8>, Summary) {
        let mut out = Cursor::new(Vec::new());
        let mut enc = Encoder::new(config, &mut out).unwrap();
        enc.write(samples).unwrap();
        let summary = enc.finish().unwrap();
        (out.into_inner(), summary)
    }

    /// (offset, length, has a major sync) of every access unit.
    fn units(stream: &[u8]) -> Vec<(usize, usize, bool)> {
        let mut v = Vec::new();
        let mut pos = 0;
        while pos < stream.len() {
            let len = (usize::from(stream[pos] & 0xF) << 8 | usize::from(stream[pos + 1])) * 2;
            v.push((pos, len, stream[pos + 4..pos + 8] == [0xF8, 0x72, 0x6F, 0xBA]));
            pos += len;
        }
        assert_eq!(pos, stream.len());
        v
    }

    /// Every unit arrives as Dolby's encoder would send it
    /// (`schedule.rs`), within 75 ms at 48 kHz, and its check nibble holds.
    fn assert_schedule(stream: &[u8], spa: i64, substreams: usize, peak: u32, max_delay: u32) {
        let u = units(stream);
        // The first unit arrives at most 75 ms before sample 0.
        let mut its = vec![i64::from(u16::from_be_bytes([stream[2], stream[3]]) as i16)];
        for &(pos, _, _) in &u[1..] {
            let t = u16::from_be_bytes([stream[pos + 2], stream[pos + 3]]);
            let prev = *its.last().unwrap();
            its.push(prev + i64::from(t.wrapping_sub(prev as u16)));
        }
        // output_timing is 0 in the first unit.
        let out = |n: usize| n as i64 * spa;
        let mut longest = 0;
        for (n, &(pos, len, major)) in u.iter().enumerate() {
            let delay = out(n) - its[n];
            assert!(delay >= spa && delay <= 3600, "unit {n}: delay {delay}");
            longest = longest.max(delay);
            let dur = ((len as i64 / 2 * 256) + i64::from(peak) - 1) / i64::from(peak);
            if n + 1 < u.len() {
                assert_eq!(its[n], (out(n) - spa).min(its[n + 1] - dur.max(spa / 4)), "unit {n}");
            } else {
                assert_eq!(delay, spa.max(dur));
            }
            let dir = pos + 4 + if major { 28 } else { 0 };
            let x = stream[pos..pos + 4].iter().chain(&stream[dir..dir + 2 * substreams]).fold(0u8, |x, &b| x ^ b);
            assert_eq!((x >> 4) ^ (x & 0xF), 0xF, "check nibble of unit {n}");
        }
        assert_eq!(longest, i64::from(max_delay));
    }

    #[test]
    fn stream_shape_for_stereo() {
        let frames = 128 * 40 * 2 - 33;
        let samples: Vec<i32> = (0..frames * 2).map(|i| (i * 7919) % 65_536 - 30_000).collect();
        let (stream, s) = encode(Config::new(Layout::Stereo, 48_000, 24), &samples);
        let u = units(&stream);
        assert_eq!(u.len(), 256);
        assert_eq!((s.frames, s.padding_frames, s.access_units, s.major_syncs), (frames as u64, 33, 256, 2));
        assert_eq!(s.bytes, stream.len() as u64);
        // A major sync every 128 access units and nowhere else.
        for (i, &(_, _, major)) in u.iter().enumerate() {
            assert_eq!(major, i % 128 == 0, "access unit {i}");
        }
        // Compressed: even the units with a major sync and a restart header
        // are below the 250 bytes of a plain-coded minor unit (4 header +
        // 2 directory + 40 x 2 x 24 bits + parity and CRC).
        let largest = u.iter().map(|&(_, len, _)| len).max().unwrap();
        assert!(largest < 250, "{largest}");
        assert_eq!(s.largest_access_unit as usize, largest);
        // Every major sync declares the peak the schedule was made for.
        for &(pos, _, _) in u.iter().step_by(128) {
            let peak = u16::from_be_bytes([stream[pos + 18], stream[pos + 19]]) & 0x7FFF;
            assert_eq!(u32::from(peak), s.peak_data_rate);
        }
        assert_schedule(&stream, 40, 1, s.peak_data_rate, s.fifo_delay_samples);
        assert_eq!(s.peak_bits_per_second, u64::from(s.peak_data_rate) * 3000);
    }

    #[test]
    fn writes_are_independent_of_how_the_input_is_cut() {
        let samples: Vec<i32> = (0..5127i64 * 2).map(|i| ((i * 2_654_435_761) % 65_536 - 32_768) as i32).collect();
        let config = Config::new(Layout::Stereo, 44_100, 16);
        let (whole, _) = encode(config.clone(), &samples);
        for chunk in [2, 78, 80, 82, 1026] {
            let mut out = Cursor::new(Vec::new());
            let mut enc = Encoder::new(config.clone(), &mut out).unwrap();
            for part in samples.chunks(chunk) {
                enc.write(part).unwrap();
            }
            enc.write(&[]).unwrap();
            enc.finish().unwrap();
            assert_eq!(out.into_inner(), whole, "chunks of {chunk}");
        }
    }

    #[test]
    fn a_whole_last_frame_ends_with_the_plain_marker() {
        let (stream, s) = encode(Config::new(Layout::Mono, 48_000, 24), &[0; 80]);
        assert_eq!((s.access_units, s.padding_frames), (2, 0));
        // terminatorA and terminatorB, then parity and CRC.
        assert_eq!(stream[stream.len() - 6..stream.len() - 2], [0xD2, 0x34, 0xD2, 0x34]);
        let (stream, s) = encode(Config::new(Layout::Mono, 48_000, 24), &[0; 1]);
        assert_eq!((s.access_units, s.padding_frames), (1, 39));
        assert_eq!(stream[stream.len() - 6..stream.len() - 2], [0xD2, 0x34, 0xE0, 0x27]);
    }

    #[test]
    fn the_stream_starts_at_the_sinks_position() {
        let mut out = Cursor::new(b"header".to_vec());
        out.seek(SeekFrom::End(0)).unwrap();
        let mut enc = Encoder::new(Config::new(Layout::Mono, 48_000, 24), &mut out).unwrap();
        enc.write(&[1; 6000]).unwrap();
        enc.finish().unwrap();
        let end = out.stream_position().unwrap();
        let all = out.into_inner();
        assert_eq!(end as usize, all.len());
        assert_eq!(&all[..6], b"header");
        let (plain, _) = encode(Config::new(Layout::Mono, 48_000, 24), &[1; 6000]);
        assert_eq!(all[6..], plain[..]);
    }

    #[test]
    fn bad_input_is_refused_without_ending_the_stream() {
        let mut out = Cursor::new(Vec::new());
        let mut enc = Encoder::new(Config::new(Layout::Stereo, 48_000, 16), &mut out).unwrap();
        assert!(matches!(enc.write(&[0; 3]), Err(Error::PartialFrame { samples: 3, channels: 2 })));
        assert!(matches!(enc.write(&[0, 32_768]), Err(Error::SampleOutOfRange { value: 32_768, bit_depth: 16 })));
        assert!(matches!(enc.write(&[-32_769, 0]), Err(Error::SampleOutOfRange { .. })));
        enc.write(&[-32_768, 32_767]).unwrap();
        assert_eq!(enc.finish().unwrap().frames, 1);
    }

    #[test]
    fn an_empty_stream_is_an_error() {
        let mut out = Cursor::new(Vec::new());
        let enc = Encoder::new(Config::new(Layout::Stereo, 48_000, 24), &mut out).unwrap();
        assert!(matches!(enc.finish(), Err(Error::NoAudio)));
        assert!(matches!(
            Encoder::new(Config::new(Layout::Stereo, 22_050, 24), Cursor::new(Vec::new())),
            Err(Error::UnsupportedSampleRate(22_050))
        ));
    }

    #[test]
    fn progress_is_reported_per_restart_interval() {
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut out = Cursor::new(Vec::new());
        let mut config = Config::new(Layout::Mono, 96_000, 24);
        config.total_frames = Some(25_000);
        let mut enc = Encoder::new(config, &mut out).unwrap();
        let log = seen.clone();
        enc.on_progress(move |p| log.lock().unwrap().push(p));
        enc.write(&vec![0; 25_000]).unwrap();
        enc.finish().unwrap();
        let seen = seen.lock().unwrap();
        // 128 access units of 80 samples per interval; 25,000 samples span three.
        let done: Vec<u64> = seen.iter().map(|p| p.frames_done).collect();
        assert_eq!(done, [0, 10_240, 20_480, 25_000]);
        assert!(seen.iter().all(|p| p.frames_total == Some(25_000)));
    }

    #[test]
    fn cancel_stops_at_the_next_restart_interval() {
        let mut out = Cursor::new(Vec::new());
        // One thread: an interval is coded as soon as the next one begins.
        let mut config = Config::new(Layout::Mono, 48_000, 24);
        config.threads = 1;
        let mut enc = Encoder::new(config, &mut out).unwrap();
        let cancel = enc.cancel_handle();
        enc.write(&vec![0; 6000]).unwrap();
        cancel.cancel();
        assert!(cancel.is_cancelled());
        // Still inside the second restart interval: nothing notices yet.
        enc.write(&vec![0; 2000]).unwrap();
        // This crosses into the third.
        assert!(matches!(enc.write(&vec![0; 6000]), Err(Error::Cancelled)));
        assert!(matches!(enc.write(&[0]), Err(Error::Cancelled)));
        assert!(matches!(enc.finish(), Err(Error::Cancelled)));
    }

    /// Channels that share a common part, each with noise of its own, loud
    /// enough that the fold has to make room.
    fn alike(frames: usize, channels: usize) -> Vec<i32> {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = move |bits: u32| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> (64 - bits)) as i32 - (1 << (bits - 1))
        };
        (0..frames)
            .flat_map(|_| {
                let common = next(23);
                (0..channels).map(|c| common / (c as i32 + 1) + next(12)).collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn every_thread_count_writes_the_same_bytes() {
        // Seven restart intervals and a part of one, so the batches of 2, 3
        // and 16 threads end in different places.
        for (layout, channels) in [(Layout::Stereo, 2), (Layout::Surround71, 8)] {
            let samples = alike(128 * 40 * 7 + 1234, channels);
            let mut config = Config::new(layout, 48_000, 24);
            config.threads = 1;
            let (one, summary) = encode(config.clone(), &samples);
            assert_eq!(summary.major_syncs, 8);
            for threads in [2, 3, 16] {
                config.threads = threads;
                // Cut the input differently as well.
                let mut out = Cursor::new(Vec::new());
                let mut enc = Encoder::new(config.clone(), &mut out).unwrap();
                for part in samples.chunks(channels * 4099) {
                    enc.write(part).unwrap();
                }
                assert_eq!(enc.finish().unwrap(), summary, "{threads} threads");
                assert!(out.into_inner() == one, "{channels} channels on {threads} threads");
            }
        }
    }

    #[test]
    fn progress_and_cancel_work_across_threads() {
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut config = Config::new(Layout::Mono, 48_000, 24);
        config.threads = 4;
        let mut enc = Encoder::new(config, Cursor::new(Vec::new())).unwrap();
        let log = seen.clone();
        enc.on_progress(move |p| log.lock().unwrap().push(p.frames_done));
        let cancel = enc.cancel_handle();
        // Four intervals are coded at once, when a fifth has begun.
        enc.write(&vec![0; 5120 * 4]).unwrap();
        assert!(seen.lock().unwrap().is_empty());
        enc.write(&[0]).unwrap();
        // Told as each interval is written, in order.
        assert_eq!(*seen.lock().unwrap(), [0, 5120, 10_240, 15_360]);
        cancel.cancel();
        enc.write(&vec![0; 5120 * 4 - 1]).unwrap();
        assert!(matches!(enc.write(&[0]), Err(Error::Cancelled)));
        assert!(matches!(enc.finish(), Err(Error::Cancelled)));
    }

    #[test]
    fn decorrelation_makes_alike_channels_smaller() {
        for (layout, channels) in [(Layout::Stereo, 2), (Layout::Surround51, 6), (Layout::Surround71, 8)] {
            let samples = alike(128 * 40, channels);
            let mut config = Config::new(layout, 48_000, 24);
            let (with, _) = encode(config.clone(), &samples);
            config.decorrelation = false;
            let (without, _) = encode(config, &samples);
            // Without it every channel pays for the common 23 bits.
            assert!(with.len() * 10 < without.len() * 9, "{channels}: {} against {}", with.len(), without.len());
        }
    }

    #[test]
    fn a_failing_sink_ends_the_encoder() {
        struct Full(Cursor<Vec<u8>>);
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("disk full"))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        impl Seek for Full {
            fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
                self.0.seek(pos)
            }
        }
        let mut config = Config::new(Layout::Mono, 48_000, 24);
        config.threads = 1;
        let mut enc = Encoder::new(config, Full(Cursor::new(Vec::new()))).unwrap();
        assert!(matches!(enc.write(&vec![0; 12_000]), Err(Error::Io(_))));
        assert!(matches!(enc.write(&[0]), Err(Error::Aborted)));
        assert!(matches!(enc.finish(), Err(Error::Aborted)));
    }
}
