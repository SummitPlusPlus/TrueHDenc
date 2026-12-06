//! Running one file's job: encode pass, mux pass, checks.
//!
//! 1. **Encode.** For each source track that gets new tracks, one `ffmpeg`
//!    decodes it (DTS with `-flags bitexact`: the fixed-point decoder) and
//!    writes the FLAC copy itself, if one is wanted, while sending the same
//!    PCM to us; we hash it and feed `thdenc`, whose stream goes to a
//!    temporary `.thd` (`Encoder::finish` goes back to fill in the peak rate,
//!    so it can't be a pipe). E-AC-3 and AC-3 copies get a decode of their
//!    own (5.1 at most, 48 kHz at most: the decoder's own downmix, our fold,
//!    FFmpeg's resampler), which we hash and pipe into a second `ffmpeg`
//!    that encodes them. The encoder starts 256 samples late (its
//!    `initial_padding`), so the first 256 sample frames are left out of
//!    what it gets: the copy then lines up with the source to the sample,
//!    its first 5.3 ms silent.
//! 2. **Mux.** `mkvmerge` writes `<destination>.partial` from the source and
//!    the temporary tracks, each new track right after its source track.
//!    (FFmpeg's Matroska writer was dropped for this: it loses IETF language
//!    tags, all but one chapter language and some tags;
//!    `docs/research/app-engine.md`.)
//! 3. **Check.** The new file's tracks against the plan (codec, channels,
//!    layout, rate, bit depth, duration, names, languages, flags), then each
//!    new track decoded from the new file and compared bit for bit with the
//!    PCM of step 1 (MD5 and sample count). An E-AC-3 or AC-3 track instead
//!    gets its stored packets hashed against what the encoder wrote, and the
//!    sound check of `sound.rs` against a second decode of the source. A
//!    track whose source is left out is always checked. Optionally every
//!    copied track packet by packet, chapters, attachments and tags.
//! 4. The partial file is renamed to the destination. On Stop or any error,
//!    the partial file and the temporary tracks are deleted.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdout, Stdio};
use std::time::{Duration, Instant};

use md5::{Digest, Md5};
use serde_json::Value;

use crate::fold::Fold;
use crate::layout::ChannelLayout;
use crate::offer::{lossy_plan, truehd_plan, LossyPlan, Target};
use crate::plan::{parent_dir, DefaultAudio, Options, Plan};
use crate::probe::{ffprobe_json, mkvmerge_json, MediaInfo, Track, TrackKind};
use crate::process::{command, describe, CancelToken, Running};
use crate::sound::{SoundCheck, SoundReport};
use crate::{Error, Tools};

/// The step a job is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Decoding a source track and encoding its new tracks.
    Encoding,
    /// Writing the new file.
    Writing,
    /// Checking the new file.
    Checking,
}

/// How far the job is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    pub stage: Stage,
    /// The whole job, 0 to 1.
    pub fraction: f64,
    /// Estimated time left for the whole job.
    pub remaining: Option<Duration>,
    /// Audio encoded per second of work, while encoding (38.0 = 38× real time).
    pub speed: Option<f64>,
}

/// What a job tells the caller while it runs.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A new step, with a line for the UI ("Encoding TrueHD 7.1…").
    Stage(Stage, String),
    Progress(Progress),
    /// A line for the log.
    Log(String),
}

/// One new track as written.
#[derive(Debug, Clone, PartialEq)]
pub struct NewTrackReport {
    pub source: u32,
    pub target: Target,
    pub name: String,
    /// mkvmerge track ID in the new file.
    pub id: u32,
    /// Sample frames.
    pub frames: u64,
    /// MD5 of the decoded audio (32-bit little-endian PCM, as FFmpeg decodes it).
    pub md5: String,
    /// Whether the full check decoded it from the new file and found the same audio.
    pub bit_exact: bool,
    /// E-AC-3 and AC-3: what the sound check found, if it ran.
    pub sound: Option<SoundSummary>,
    /// The TrueHD encoder's summary.
    pub truehd: Option<thdenc::Summary>,
}

/// The sound check of an E-AC-3 or AC-3 track (`sound.rs`).
#[derive(Debug, Clone, PartialEq)]
pub struct SoundSummary {
    /// SNR of the worst and the median second with sound, in dB (below 8 kHz).
    pub worst_db: Option<f64>,
    pub median_db: Option<f64>,
    /// Measured delay against the source, in milliseconds.
    pub delay_ms: Option<f64>,
}

/// A finished job.
#[derive(Debug, Clone)]
pub struct Report {
    pub destination: PathBuf,
    pub new_tracks: Vec<NewTrackReport>,
    /// Copied tracks compared packet by packet (only with `check_copies`).
    pub copies_checked: Option<usize>,
    pub elapsed: Duration,
    pub log: String,
}

/// A job that didn't finish, with its log.
#[derive(Debug, Clone)]
pub struct Failure {
    pub error: Error,
    pub log: String,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.error.fmt(f)
    }
}

impl std::error::Error for Failure {}

/// Runs one file's job. `info` is the probe of `plan.source`.
pub fn run(
    tools: &Tools,
    info: &MediaInfo,
    plan: &Plan,
    options: &Options,
    cancel: &CancelToken,
    on_event: &mut dyn FnMut(Event),
) -> Result<Report, Failure> {
    let mut job = Job::new(tools, info, plan, options, cancel, on_event);
    let result = job.run();
    let log = std::mem::take(&mut job.log);
    match result {
        Ok(mut report) => {
            report.log = log;
            Ok(report)
        }
        Err(error) => {
            let mut log = log;
            log.push_str(&format!("\nFAILED: {error}\n"));
            Err(Failure { error, log })
        }
    }
}

/// Deletes what the job wrote unless it finished.
struct Cleanup {
    parts: PathBuf,
    partial: PathBuf,
    done: bool,
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        if !self.done {
            let _ = fs::remove_file(&self.partial);
        }
        let _ = fs::remove_dir_all(&self.parts);
    }
}

/// Work units for the progress bar, so its fraction moves about evenly.
struct Weights {
    total: f64,
    done: f64,
}

struct Job<'a> {
    tools: &'a Tools,
    info: &'a MediaInfo,
    plan: &'a Plan,
    options: &'a Options,
    cancel: &'a CancelToken,
    on_event: &'a mut dyn FnMut(Event),
    log: String,
    started: Instant,
    weights: Weights,
    last_progress: Instant,
}

/// What the encode pass learned about one new track.
struct Encoded {
    file: PathBuf,
    /// Sample frames that went into the encoder (lossy: before the 256 left out).
    frames: u64,
    /// MD5 of the audio the new track must decode to (TrueHD, FLAC), or of
    /// the PCM the lossy encoder was made from (E-AC-3, AC-3).
    md5: String,
    truehd: Option<thdenc::Summary>,
    lossy: Option<LossyEncoded>,
}

/// An E-AC-3 or AC-3 copy: how its PCM was made, and what the encoder wrote.
struct LossyEncoded {
    spec: LossySpec,
    /// MD5 of the stored stream (every packet the encoder wrote, in order).
    stream_md5: String,
}

/// How the PCM for E-AC-3 and AC-3 copies is made from a source track, so
/// that the check can make it again.
#[derive(Clone)]
struct LossySpec {
    /// Decoder options, before `-i`.
    decode_args: Vec<String>,
    /// FFmpeg filter after the decoder (the resampler), if any.
    filter: Option<String>,
    /// What FFmpeg gives: its channels.
    decoded_channels: usize,
    /// Our fold to the new track's layout, if FFmpeg doesn't give that layout.
    fold: Option<Fold>,
    /// The new track's layout and rate.
    layout: ChannelLayout,
    rate: u32,
}

/// Sample frames left out at the start of an E-AC-3 or AC-3 copy: FFmpeg's
/// AC-3 encoders start 256 samples late (`initial_padding`), so the copy's
/// first 256 decoded samples are the encoder's start-up and the rest lines
/// up with the source to the sample.
const LOSSY_LEAD: u64 = 256;
/// Samples per coded frame of AC-3 and E-AC-3 (six blocks of 256).
const LOSSY_FRAME: u64 = 1536;

const W_ENCODE: f64 = 1.0;
const W_MUX: f64 = 0.15;
const W_CHECK_TRACK: f64 = 0.15;
const W_COPIES: f64 = 0.3;

impl<'a> Job<'a> {
    fn new(
        tools: &'a Tools,
        info: &'a MediaInfo,
        plan: &'a Plan,
        options: &'a Options,
        cancel: &'a CancelToken,
        on_event: &'a mut dyn FnMut(Event),
    ) -> Self {
        let groups = passes(plan).len() as f64;
        let checked = plan.new_tracks.iter().filter(|n| checked(plan, options, n.source)).count() as f64;
        let total =
            groups * W_ENCODE + W_MUX + checked * W_CHECK_TRACK + if options.check_copies { W_COPIES } else { 0.0 };
        Job {
            tools,
            info,
            plan,
            options,
            cancel,
            on_event,
            log: String::new(),
            started: Instant::now(),
            weights: Weights { total, done: 0.0 },
            last_progress: Instant::now() - Duration::from_secs(1),
        }
    }

    fn log(&mut self, line: impl Into<String>) {
        let line = line.into();
        self.log.push_str(&line);
        if !line.ends_with('\n') {
            self.log.push('\n');
        }
        (self.on_event)(Event::Log(line));
    }

    fn stage(&mut self, stage: Stage, text: String) {
        self.log(format!("== {text}"));
        (self.on_event)(Event::Stage(stage, text));
    }

    /// Reports progress: `part` (0 to 1) of a step worth `weight`.
    fn progress(&mut self, stage: Stage, weight: f64, part: f64, speed: Option<f64>) {
        if self.last_progress.elapsed() < Duration::from_millis(200) && part < 1.0 {
            return;
        }
        self.last_progress = Instant::now();
        let fraction = ((self.weights.done + weight * part.clamp(0.0, 1.0)) / self.weights.total).clamp(0.0, 1.0);
        let elapsed = self.started.elapsed().as_secs_f64();
        let remaining =
            (fraction > 0.01 && elapsed > 2.0).then(|| Duration::from_secs_f64(elapsed / fraction * (1.0 - fraction)));
        (self.on_event)(Event::Progress(Progress { stage, fraction, remaining, speed }));
    }

    fn step_done(&mut self, weight: f64) {
        self.weights.done += weight;
    }

    fn check_cancel(&self) -> Result<(), Error> {
        if self.cancel.is_cancelled() {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }

    fn run(&mut self) -> Result<Report, Error> {
        let (info, plan) = (self.info, self.plan);
        self.log(format!("DTS2TrueHD engine {}", env!("CARGO_PKG_VERSION")));
        self.log(self.tools.versions());
        self.log(format!("Source: {}", plan.source.display()));
        self.log(format!("Destination: {}", plan.destination.display()));
        for n in &plan.new_tracks {
            self.log(format!("New track: {} from track {}", n.name, n.source));
        }
        for id in &plan.left_out {
            self.log(format!("Left out: track {id}"));
        }
        plan.preflight(info)?;
        self.check_cancel()?;

        let dir = parent_dir(&plan.destination);
        let file_name = plan.destination.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let parts = dir.join(format!("{file_name}.parts"));
        let partial = dir.join(format!("{file_name}.partial"));
        let mut cleanup = Cleanup { parts: parts.clone(), partial: partial.clone(), done: false };
        let _ = fs::remove_dir_all(&parts);
        fs::create_dir(&parts).map_err(|e| Error::io(&parts, e))?;

        // 1. Encode.
        let mut encoded: Vec<Option<Encoded>> = (0..plan.new_tracks.len()).map(|_| None).collect();
        for (source, lossy) in passes(plan) {
            let track = info.track(source).expect("validated");
            let done = if lossy { self.encode_lossy(track, &parts)? } else { self.encode(track, &parts)? };
            for (i, e) in done {
                encoded[i] = Some(e);
            }
            self.step_done(W_ENCODE);
        }
        let encoded: Vec<Encoded> = encoded.into_iter().map(|e| e.expect("every new track encoded")).collect();

        // 2. Mux.
        self.mux(&encoded, &partial)?;
        self.step_done(W_MUX);

        // 3. Check.
        self.stage(Stage::Checking, "Checking the new file…".into());
        let layout = self.check_tracks(&partial, &encoded)?;
        let mut reports = Vec::new();
        for (i, (n, e)) in plan.new_tracks.iter().zip(&encoded).enumerate() {
            let out = &layout.new[i];
            let mut bit_exact = false;
            let mut sound = None;
            if let (true, Some(lossy)) = (checked(plan, self.options, n.source), &e.lossy) {
                let track = info.track(n.source).expect("validated");
                let r = self.check_lossy(&partial, track, out, i, e, lossy)?;
                sound = Some(SoundSummary {
                    worst_db: r.worst_db,
                    median_db: r.median_db,
                    delay_ms: r.delay.map(|d| d * 1000.0),
                });
                self.step_done(W_CHECK_TRACK);
            } else if checked(plan, self.options, n.source) {
                let (frames, md5) = self.decode_hash(&partial, out.ffmpeg_index, out.channels, i)?;
                if frames != e.frames {
                    return Err(Error::Check(format!(
                        "{} track has {frames} samples per channel instead of {}",
                        n.target, e.frames
                    )));
                }
                if md5 != e.md5 {
                    return Err(Error::Check(format!("{} track doesn't match the source track bit for bit", n.target)));
                }
                bit_exact = true;
                self.log(format!(
                    "Track {}: {} decodes to the source audio bit for bit (MD5 {md5}).",
                    out.id, n.target
                ));
                self.step_done(W_CHECK_TRACK);
            }
            reports.push(NewTrackReport {
                source: n.source,
                target: n.target,
                name: n.name.clone(),
                id: out.id,
                frames: e.frames,
                md5: e.md5.clone(),
                bit_exact,
                sound,
                truehd: e.truehd.clone(),
            });
        }
        let copies_checked = if self.options.check_copies {
            let n = self.check_copies(&partial, &layout)?;
            self.step_done(W_COPIES);
            Some(n)
        } else {
            None
        };
        self.check_cancel()?;

        // 4. Done.
        if plan.destination.exists() && !plan.replace {
            return Err(Error::DestinationExists(plan.destination.clone()));
        }
        if plan.replace {
            self.log(format!("Replacing {}", plan.destination.display()));
        }
        // On Windows and Unix a rename replaces an existing file in one step.
        fs::rename(&partial, &plan.destination).map_err(|e| Error::io(&plan.destination, e))?;
        cleanup.done = true;
        drop(cleanup);
        let elapsed = self.started.elapsed();
        self.progress(Stage::Checking, 0.0, 1.0, None);
        self.log(format!("Done in {}.", crate::error::clock(elapsed.as_secs_f64())));
        Ok(Report {
            destination: plan.destination.clone(),
            new_tracks: reports,
            copies_checked,
            elapsed,
            log: String::new(),
        })
    }

    /// Decodes `track` once: writes its FLAC copy (if planned) through
    /// FFmpeg and its TrueHD copy (if planned) through `thdenc`.
    fn encode(&mut self, track: &Track, parts: &Path) -> Result<Vec<(usize, Encoded)>, Error> {
        let a = track.audio.as_ref().expect("audio track");
        let wanted: Vec<(usize, Target)> = self
            .plan
            .new_tracks
            .iter()
            .enumerate()
            .filter(|(_, n)| n.source == track.id && !n.target.is_lossy())
            .map(|(i, n)| (i, n.target))
            .collect();
        let names: Vec<String> = wanted.iter().map(|&(i, _)| self.plan.new_tracks[i].name.clone()).collect();
        self.stage(Stage::Encoding, format!("Encoding {}…", names.join(" and ")));

        let flac_file = parts.join(format!("track{}.flac", track.id));
        let thd_file = parts.join(format!("track{}.thd", track.id));
        let want_flac = wanted.iter().any(|w| w.1 == Target::Flac);
        let want_thd = wanted.iter().any(|w| w.1 == Target::TrueHd);

        let mut cmd = command(&self.tools.ffmpeg);
        cmd.args(["-nostdin", "-hide_banner", "-v", "error", "-xerror"]);
        if a.source.is_dts() {
            cmd.args(["-flags", "bitexact"]);
        }
        cmd.arg("-i").arg(&self.plan.source);
        let map = format!("0:{}", track.ffmpeg_index);
        if want_flac {
            cmd.args(["-map", &map, "-c:a", "flac", "-compression_level", "8", "-f", "flac"]).arg(&flac_file);
        }
        cmd.args(["-map", &map, "-c:a", "pcm_s32le", "-f", "s32le", "pipe:1"]);
        self.log(describe(&cmd));

        let mut rounded_from = None;
        let mut thd = if want_thd {
            let p = truehd_plan(track).map_err(|reason| Error::Unavailable {
                track: track.id,
                target: Target::TrueHd,
                reason,
            })?;
            let (mut config, order) = (p.config, p.order);
            rounded_from = p.rounded_from;
            if let Some(b) = rounded_from {
                self.log(format!(
                    "TrueHD stores 24 bits at most: the {} samples are rounded to 24 bits.",
                    if a.is_float() { "floating-point".to_string() } else { format!("{b}-bit") }
                ));
            }
            if let Some(t) = self.options.threads {
                config.threads = t;
            }
            let total = self.info.duration.map(|d| (d * f64::from(a.sample_rate)) as u64);
            config.total_frames = total;
            let depth = config.bit_depth;
            let file = File::create(&thd_file).map_err(|e| Error::io(&thd_file, e))?;
            let enc = thdenc::Encoder::new(config, BufWriter::with_capacity(1 << 20, file))
                .map_err(|e| Error::Encoder(e.to_string()))?;
            Some((enc, order, depth, Md5::new()))
        } else {
            None
        };
        let thd_cancel = thd.as_ref().map(|t| t.0.cancel_handle());

        let mut run = Running::start(cmd, self.cancel, true).map_err(|e| Error::tool(&self.tools.ffmpeg, e))?;
        let mut stdout = run.stdout.take().expect("piped");
        let channels = a.channels as usize;
        let frame_bytes = channels * 4;
        let mut buf = vec![0u8; frame_bytes * 16384];
        let mut filled = 0usize;
        let mut frames = 0u64;
        let mut md5 = Md5::new();
        let mut samples: Vec<i32> = Vec::new();
        // Samples at full scale or above it when rounded to 24 bits (float
        // samples above full scale come out of FFmpeg clipped already).
        let mut clipped = 0u64;
        let rate = f64::from(a.sample_rate);
        let total_secs = self.info.duration.unwrap_or(0.0);
        let t0 = Instant::now();
        let result: Result<(), Error> = loop {
            if self.cancel.is_cancelled() {
                if let Some(h) = &thd_cancel {
                    h.cancel();
                }
                run.kill();
                break Err(Error::Cancelled);
            }
            let n = match stdout.read(&mut buf[filled..]) {
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => break Err(Error::Io { path: self.tools.ffmpeg.clone(), message: e.to_string() }),
            };
            filled += n;
            let whole = filled / frame_bytes * frame_bytes;
            if whole > 0 && (n == 0 || filled == buf.len()) {
                let chunk = &buf[..whole];
                md5.update(chunk);
                if let Some((enc, order, depth, thd_md5)) = thd.as_mut() {
                    let shift = 32 - u32::from(*depth);
                    samples.clear();
                    samples.extend(chunk.chunks_exact(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])));
                    if let Some(order) = order {
                        let mut frame = vec![0i32; channels];
                        for f in samples.chunks_exact_mut(channels) {
                            for (o, &c) in frame.iter_mut().zip(order.iter()) {
                                *o = f[c];
                            }
                            f.copy_from_slice(&frame);
                        }
                    }
                    if rounded_from.is_some() {
                        // Round to `depth` bits, to the nearest step; the top
                        // step can't round up.
                        let half = 1i64 << (shift - 1);
                        let top = i64::from(i32::MAX) >> shift;
                        for s in samples.iter_mut() {
                            if *s == i32::MAX || *s == i32::MIN {
                                clipped += 1;
                            }
                            let r = ((i64::from(*s) + half) >> shift).min(top);
                            *s = (r << shift) as i32;
                        }
                    }
                    if order.is_some() || rounded_from.is_some() {
                        let mut bytes = Vec::with_capacity(whole);
                        for s in &samples {
                            bytes.extend_from_slice(&s.to_le_bytes());
                        }
                        thd_md5.update(&bytes);
                    }
                    let low = (1i64 << shift) - 1;
                    if samples.iter().any(|&s| i64::from(s) & low != 0) {
                        break Err(Error::Encoder(format!("The source track has more than {depth} bits per sample")));
                    }
                    for s in samples.iter_mut() {
                        *s >>= shift;
                    }
                    if let Err(e) = enc.write(&samples) {
                        break Err(Error::Encoder(e.to_string()));
                    }
                }
                frames += (whole / frame_bytes) as u64;
                buf.copy_within(whole..filled, 0);
                filled -= whole;
                let secs = frames as f64 / rate;
                let speed = secs / t0.elapsed().as_secs_f64().max(1e-3);
                let part = if total_secs > 0.0 { secs / total_secs } else { 0.0 };
                self.progress(Stage::Encoding, W_ENCODE, part.min(0.999), Some(speed));
            }
            if n == 0 {
                if filled != 0 {
                    break Err(Error::Encoder("FFmpeg's output ends in the middle of a sample frame".into()));
                }
                break Ok(());
            }
        };
        drop(stdout);
        if result.is_err() {
            run.kill();
        }
        let (status, stderr) = run.wait().map_err(|e| Error::tool(&self.tools.ffmpeg, e))?;
        if !stderr.trim().is_empty() {
            self.log(format!("ffmpeg: {}", stderr.trim_end()));
        }
        if self.cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        result?;
        if !status.success() {
            let detail = stderr.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
            return Err(Error::SourceDamaged {
                at: frames as f64 / rate,
                codec: a.source.name().trim_start_matches("Dolby ").to_string(),
                detail,
            });
        }
        if frames == 0 {
            return Err(Error::SourceDamaged {
                at: 0.0,
                codec: a.source.name().into(),
                detail: "no audio decoded".into(),
            });
        }
        let src_md5 = hex(&md5.finalize());
        if clipped > 0 {
            self.log(format!("{clipped} samples were at or above full scale and are clipped."));
        }
        self.log(format!(
            "Decoded {frames} sample frames ({}) of track {}, MD5 {src_md5}, {:.1}× real time.",
            crate::error::clock(frames as f64 / rate),
            track.id,
            frames as f64 / rate / t0.elapsed().as_secs_f64().max(1e-3)
        ));

        let mut out = Vec::new();
        for &(i, target) in &wanted {
            match target {
                Target::Flac => {
                    out.push((
                        i,
                        Encoded { file: flac_file.clone(), frames, md5: src_md5.clone(), truehd: None, lossy: None },
                    ));
                }
                Target::TrueHd => {
                    let (enc, order, _, thd_md5) = thd.take().expect("encoder");
                    let summary = enc.finish().map_err(|e| match e {
                        thdenc::Error::Cancelled => Error::Cancelled,
                        e => Error::Encoder(e.to_string()),
                    })?;
                    let md5 = if order.is_some() || rounded_from.is_some() {
                        hex(&thd_md5.finalize())
                    } else {
                        src_md5.clone()
                    };
                    self.log(format!(
                        "TrueHD: {} access units, {} bytes, peak {} bit/s, FIFO delay {} samples, {} padding frames.",
                        summary.access_units,
                        summary.bytes,
                        summary.peak_bits_per_second,
                        summary.fifo_delay_samples,
                        summary.padding_frames
                    ));
                    let file = self.mkvmerge_readable(&thd_file)?;
                    out.push((i, Encoded { file, frames, md5, truehd: Some(summary), lossy: None }));
                }
                Target::Eac3 | Target::Ac3 => unreachable!("lossy targets have a pass of their own"),
            }
        }
        Ok(out)
    }

    /// How the PCM for the E-AC-3 and AC-3 copies of `track` is made: the
    /// decoder's options (DTS: bit exact, its own 5.1 downmix, the 96/24
    /// core), what it then gives (asked of ffprobe, one frame), our fold if
    /// that isn't the new track's layout, and the resampler.
    fn lossy_spec(&mut self, track: &Track, target: Target) -> Result<(LossySpec, LossyPlan), Error> {
        let a = track.audio.as_ref().expect("audio track");
        let plan = lossy_plan(a, target).map_err(|reason| Error::Unavailable { track: track.id, target, reason })?;
        let mut decode_args: Vec<String> = Vec::new();
        if a.source.is_dts() {
            decode_args.extend(["-flags".into(), "bitexact".into()]);
        }
        if plan.decoder_downmix {
            decode_args.extend(["-downmix".into(), "5.1(side)".into()]);
        }
        if plan.core_only {
            decode_args.extend(["-core_only".into(), "1".into()]);
        }
        let (decoded, decoded_rate) = if plan.decoder_downmix || plan.core_only {
            self.decoded_format(track, &decode_args)?
        } else {
            (a.layout.clone(), a.sample_rate)
        };
        let fold = if decoded.mask() == plan.layout.mask()
            || (!plan.fold && decoded.channels.len() == plan.layout.channels.len())
        {
            None
        } else {
            let f = Fold::new(&decoded, &plan.layout).ok_or_else(|| {
                Error::Encoder(format!("Can't fold {} to {}", decoded.short_name(), plan.layout.label()))
            })?;
            Some(f)
        };
        if plan.decoder_downmix {
            if fold.is_none() {
                self.log(format!("Track {}: using the track's own 5.1 downmix (DTS decoder).", track.id));
            } else {
                self.log(format!(
                    "Track {}: the DTS decoder has no 5.1 downmix for it; folding {} to {}.",
                    track.id,
                    decoded.short_name(),
                    plan.layout.label()
                ));
            }
        } else if let Some(f) = &fold {
            self.log(format!(
                "Track {}: folding {} to {} (ITU-R BS.775, gain {:.2} dB).",
                track.id,
                decoded.short_name(),
                plan.layout.label(),
                20.0 * f.gain.log10()
            ));
        }
        let filter = (decoded_rate != plan.sample_rate).then(|| format!("aresample={}", plan.sample_rate));
        let spec = LossySpec {
            decode_args,
            filter,
            decoded_channels: decoded.channels.len(),
            fold,
            layout: plan.layout.clone(),
            rate: plan.sample_rate,
        };
        Ok((spec, plan))
    }

    /// The layout and rate FFmpeg's decoder gives for `track` with these
    /// options (one decoded frame, read by ffprobe).
    fn decoded_format(&mut self, track: &Track, decode_args: &[String]) -> Result<(ChannelLayout, u32), Error> {
        let mut cmd = command(&self.tools.ffprobe);
        cmd.args(["-v", "error"]).args(decode_args);
        cmd.args(["-select_streams", &track.ffmpeg_index.to_string(), "-show_frames", "-read_intervals", "%+#1"]);
        cmd.args(["-show_entries", "frame=nb_samples,duration_time,channels,channel_layout", "-of", "json"]);
        cmd.arg(&self.plan.source);
        let what = describe(&cmd);
        self.log(&what);
        let (status, out, err) =
            crate::process::output(cmd, self.cancel).map_err(|e| Error::tool(&self.tools.ffprobe, e))?;
        self.check_cancel()?;
        let j: Value = serde_json::from_slice(&out).map_err(|e| Error::Probe(format!("{what}: {e}\n{err}")))?;
        let f = &j["frames"][0];
        let channels = f["channels"].as_u64().unwrap_or(0) as u32;
        if !status.success() || channels == 0 {
            return Err(Error::Probe(format!("{what}: {}", err.trim())));
        }
        let layout = ChannelLayout::parse(f["channel_layout"].as_str().unwrap_or(""), channels);
        let samples = f["nb_samples"].as_f64().unwrap_or(0.0);
        let secs = f["duration_time"].as_str().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
        let rate = if samples > 0.0 && secs > 0.0 {
            const RATES: [u32; 9] = [8000, 16000, 22050, 32000, 44100, 48000, 88200, 96000, 192000];
            let r = samples / secs;
            RATES
                .into_iter()
                .min_by(|a, b| (f64::from(*a) - r).abs().total_cmp(&(f64::from(*b) - r).abs()))
                .unwrap_or(48000)
        } else {
            track.audio.as_ref().map_or(48_000, |a| a.sample_rate)
        };
        self.log(format!("Decoded format: {}, {rate} Hz.", layout.description));
        Ok((layout, rate))
    }

    /// The command that decodes the PCM for a lossy copy (and, at the
    /// check, decodes it again).
    fn lossy_decode_command(&self, track: &Track, spec: &LossySpec) -> std::process::Command {
        let mut cmd = command(&self.tools.ffmpeg);
        cmd.args(["-nostdin", "-hide_banner", "-v", "error", "-xerror"]).args(&spec.decode_args);
        cmd.arg("-i").arg(&self.plan.source);
        cmd.args(["-map", &format!("0:{}", track.ffmpeg_index)]);
        if let Some(f) = &spec.filter {
            cmd.args(["-af", f]);
        }
        cmd.args(["-c:a", "pcm_s32le", "-f", "s32le", "pipe:1"]);
        cmd
    }

    /// Decodes `track` once more for its E-AC-3 and AC-3 copies and pipes
    /// the PCM into an `ffmpeg` that encodes both.
    fn encode_lossy(&mut self, track: &Track, parts: &Path) -> Result<Vec<(usize, Encoded)>, Error> {
        let a = track.audio.as_ref().expect("audio track");
        let wanted: Vec<(usize, Target)> = self
            .plan
            .new_tracks
            .iter()
            .enumerate()
            .filter(|(_, n)| n.source == track.id && n.target.is_lossy())
            .map(|(i, n)| (i, n.target))
            .collect();
        let names: Vec<String> = wanted.iter().map(|&(i, _)| self.plan.new_tracks[i].name.clone()).collect();
        self.stage(Stage::Encoding, format!("Encoding {}…", names.join(" and ")));
        let (spec, _) = self.lossy_spec(track, wanted[0].1)?;

        let mut enc = command(&self.tools.ffmpeg);
        enc.stdin(Stdio::piped());
        enc.args(["-nostdin", "-hide_banner", "-v", "error", "-f", "s32le"]);
        enc.args(["-ar", &spec.rate.to_string(), "-ch_layout", &spec.layout.ffmpeg_name(), "-i", "pipe:0"]);
        let mut files = Vec::new();
        for &(i, target) in &wanted {
            let plan =
                lossy_plan(a, target).map_err(|reason| Error::Unavailable { track: track.id, target, reason })?;
            let file = parts.join(format!("track{}.{}", track.id, target.ffmpeg_codec()));
            enc.args(["-map", "0:a", "-c:a", target.ffmpeg_codec(), "-b:a", &format!("{}k", plan.kbps)]);
            enc.args(["-f", target.ffmpeg_codec()]).arg(&file);
            files.push((i, target, file, plan.kbps));
        }
        let dec = self.lossy_decode_command(track, &spec);
        self.log(describe(&dec));
        self.log(describe(&enc));

        let mut encoder = Running::start(enc, self.cancel, false).map_err(|e| Error::tool(&self.tools.ffmpeg, e))?;
        let mut decoder = Running::start(dec, self.cancel, true).map_err(|e| Error::tool(&self.tools.ffmpeg, e))?;
        let mut input = encoder.stdin.take().expect("piped");
        let mut reader = FrameReader::new(decoder.stdout.take().expect("piped"), spec.decoded_channels);
        let mut md5 = Md5::new();
        let mut frames = 0u64;
        let mut folded = Vec::new();
        let mut bytes = Vec::new();
        let rate = f64::from(spec.rate);
        let total_secs = self.info.duration.unwrap_or(0.0);
        let t0 = Instant::now();
        let result: Result<(), Error> = loop {
            if self.cancel.is_cancelled() {
                break Err(Error::Cancelled);
            }
            let chunk = match reader.next() {
                Ok(Some(c)) => c,
                Ok(None) => break Ok(()),
                Err(e) => break Err(Error::Io { path: self.tools.ffmpeg.clone(), message: e.to_string() }),
            };
            let pcm: &[i32] = match &spec.fold {
                Some(f) => {
                    f.apply(chunk, &mut folded);
                    &folded
                }
                None => chunk,
            };
            bytes.clear();
            for s in pcm {
                bytes.extend_from_slice(&s.to_le_bytes());
            }
            md5.update(&bytes);
            let n = (pcm.len() / spec.layout.channels.len()) as u64;
            // The first LOSSY_LEAD frames don't go to the encoder.
            let skip = LOSSY_LEAD.saturating_sub(frames).min(n) as usize;
            frames += n;
            let frame_bytes = spec.layout.channels.len() * 4;
            if let Err(e) = input.write_all(&bytes[skip * frame_bytes..]) {
                break Err(Error::Encoder(format!("FFmpeg's encoder stopped: {e}")));
            }
            let secs = frames as f64 / rate;
            let speed = secs / t0.elapsed().as_secs_f64().max(1e-3);
            let part = if total_secs > 0.0 { secs / total_secs } else { 0.0 };
            self.progress(Stage::Encoding, W_ENCODE, part.min(0.999), Some(speed));
        };
        drop(input);
        drop(reader);
        if result.is_err() {
            decoder.kill();
            encoder.kill();
        }
        let (dec_status, dec_err) = decoder.wait().map_err(|e| Error::tool(&self.tools.ffmpeg, e))?;
        let (enc_status, enc_err) = encoder.wait().map_err(|e| Error::tool(&self.tools.ffmpeg, e))?;
        for err in [&dec_err, &enc_err] {
            if !err.trim().is_empty() {
                self.log(format!("ffmpeg: {}", err.trim_end()));
            }
        }
        if self.cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        if !dec_status.success() {
            let detail = dec_err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
            return Err(Error::SourceDamaged {
                at: frames as f64 / rate,
                codec: a.source.name().trim_start_matches("Dolby ").to_string(),
                detail,
            });
        }
        if !enc_status.success() {
            let detail = enc_err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
            return Err(Error::Encoder(format!("FFmpeg couldn't encode {}: {detail}", names.join(" and "))));
        }
        result?;
        if frames <= LOSSY_LEAD {
            return Err(Error::SourceDamaged {
                at: 0.0,
                codec: a.source.name().into(),
                detail: "no audio decoded".into(),
            });
        }
        let ref_md5 = hex(&md5.finalize());
        self.log(format!(
            "Decoded {frames} sample frames ({}) of track {} for {}, MD5 {ref_md5}, {:.1}× real time.",
            crate::error::clock(frames as f64 / rate),
            track.id,
            names.join(" and "),
            frames as f64 / rate / t0.elapsed().as_secs_f64().max(1e-3)
        ));
        let mut out = Vec::new();
        for (i, target, file, kbps) in files {
            let data = fs::read(&file).map_err(|e| Error::io(&file, e))?;
            let stream_md5 = hex(&Md5::digest(&data));
            self.log(format!("{target}: {} bytes at {kbps} kbit/s, MD5 {stream_md5}.", data.len()));
            out.push((
                i,
                Encoded {
                    file,
                    frames,
                    md5: ref_md5.clone(),
                    truehd: None,
                    lossy: Some(LossyEncoded { spec: spec.clone(), stream_md5 }),
                },
            ));
        }
        Ok(out)
    }

    /// The check of an E-AC-3 or AC-3 track: its packets in the new file
    /// against what the encoder wrote, and its sound against the source
    /// (decoded again exactly as for the encoder).
    fn check_lossy(
        &mut self,
        partial: &Path,
        track: &Track,
        out: &OutTrack,
        i: usize,
        e: &Encoded,
        lossy: &LossyEncoded,
    ) -> Result<SoundReport, Error> {
        let n = &self.plan.new_tracks[i];
        let target = n.target;
        let spec = &lossy.spec;
        let md5_file = partial.with_extension("parts").join(format!("new{i}.md5"));
        let mut dec = command(&self.tools.ffmpeg);
        dec.args(["-nostdin", "-hide_banner", "-v", "error", "-xerror", "-i"]).arg(partial);
        dec.args(["-map", &format!("0:{}", out.ffmpeg_index), "-c:a", "pcm_s32le", "-f", "s32le", "pipe:1"]);
        dec.args(["-map", &format!("0:{}", out.ffmpeg_index), "-c", "copy", "-f", "md5"]).arg(&md5_file);
        let reference = self.lossy_decode_command(track, spec);
        self.log(describe(&dec));
        self.log(describe(&reference));
        let mut d = Running::start(dec, self.cancel, true).map_err(|e| Error::tool(&self.tools.ffmpeg, e))?;
        let mut r = Running::start(reference, self.cancel, true).map_err(|e| Error::tool(&self.tools.ffmpeg, e))?;
        let channels = spec.layout.channels.len();
        let mut dec_reader = FrameReader::new(d.stdout.take().expect("piped"), out.channels);
        let mut ref_reader = FrameReader::new(r.stdout.take().expect("piped"), spec.decoded_channels);
        let names = spec.layout.names();
        let mut check = SoundCheck::new(&names, spec.rate, LOSSY_LEAD, LOSSY_FRAME);
        let mut md5 = Md5::new();
        let mut ref_queue: Vec<i32> = Vec::new();
        let mut dec_queue: Vec<i32> = Vec::new();
        let (mut ref_done, mut dec_done) = (false, false);
        let mut folded = Vec::new();
        let mut bytes = Vec::new();
        let mut compared = 0u64;
        let rate = f64::from(spec.rate);
        let expected = self.info.duration.unwrap_or(0.0);
        let result: Result<(), Error> = loop {
            if self.cancel.is_cancelled() {
                break Err(Error::Cancelled);
            }
            if out.channels != channels {
                break Err(Error::Check(format!("{target} track has {} channels instead of {channels}", out.channels)));
            }
            // Read from whichever stream is behind.
            let read_ref = !ref_done && (ref_queue.len() <= dec_queue.len() || dec_done);
            if read_ref {
                match ref_reader.next() {
                    Ok(Some(c)) => {
                        let pcm: &[i32] = match &spec.fold {
                            Some(f) => {
                                f.apply(c, &mut folded);
                                &folded
                            }
                            None => c,
                        };
                        bytes.clear();
                        for s in pcm {
                            bytes.extend_from_slice(&s.to_le_bytes());
                        }
                        md5.update(&bytes);
                        check.count((pcm.len() / channels) as u64, 0);
                        ref_queue.extend_from_slice(pcm);
                    }
                    Ok(None) => ref_done = true,
                    Err(e) => break Err(Error::Io { path: self.tools.ffmpeg.clone(), message: e.to_string() }),
                }
            } else if !dec_done {
                match dec_reader.next() {
                    Ok(Some(c)) => {
                        check.count(0, (c.len() / channels.max(1)) as u64);
                        dec_queue.extend_from_slice(c);
                    }
                    Ok(None) => dec_done = true,
                    Err(e) => break Err(Error::Io { path: self.tools.ffmpeg.clone(), message: e.to_string() }),
                }
            } else {
                break Ok(());
            }
            let both = ref_queue.len().min(dec_queue.len()) / channels * channels;
            if both > 0 {
                check.push(&ref_queue[..both], &dec_queue[..both]);
                ref_queue.drain(..both);
                dec_queue.drain(..both);
                compared += (both / channels) as u64;
                if expected > 0.0 {
                    let secs = compared as f64 / rate;
                    self.progress(Stage::Checking, W_CHECK_TRACK, (secs / expected).min(0.999), None);
                }
            }
            // One stream ended: the rest of the other only counts.
            if ref_done && !dec_queue.is_empty() {
                dec_queue.clear();
            }
            if dec_done && !ref_queue.is_empty() {
                ref_queue.clear();
            }
        };
        drop(dec_reader);
        drop(ref_reader);
        if result.is_err() {
            d.kill();
            r.kill();
        }
        let (d_status, d_err) = d.wait().map_err(|e| Error::tool(&self.tools.ffmpeg, e))?;
        let (r_status, r_err) = r.wait().map_err(|e| Error::tool(&self.tools.ffmpeg, e))?;
        self.check_cancel()?;
        for err in [&d_err, &r_err] {
            if !err.trim().is_empty() {
                self.log(format!("ffmpeg: {}", err.trim_end()));
            }
        }
        result?;
        if !d_status.success() {
            return Err(Error::Check(format!("The new {target} track couldn't be decoded")));
        }
        if !r_status.success() {
            return Err(Error::Check("The source track couldn't be decoded again for the check".into()));
        }
        let ref_md5 = hex(&md5.finalize());
        if ref_md5 != e.md5 {
            return Err(Error::Check(format!(
                "The source track decoded differently for the check (MD5 {ref_md5} instead of {})",
                e.md5
            )));
        }
        let stored = fs::read_to_string(&md5_file).map_err(|err| Error::io(&md5_file, err))?;
        let _ = fs::remove_file(&md5_file);
        let stored = stored.trim().trim_start_matches("MD5=").to_string();
        if stored != lossy.stream_md5 {
            return Err(Error::Check(format!(
                "{target} track's packets in the new file differ from what the encoder wrote"
            )));
        }
        let report = check.finish().map_err(|(why, r)| {
            self.log(format!("Sound check: {r:?}"));
            Error::Check(format!("{target} track {why}"))
        })?;
        let worst = report.worst_db.map_or("no second with sound".into(), |w| {
            format!("worst second {w:.1} dB at {}", crate::error::clock(report.worst_at))
        });
        let median = report.median_db.map_or(String::new(), |m| format!(", median {m:.1} dB"));
        let delay = report.delay.map_or(String::new(), |d| format!(", delay {:.2} ms", d * 1000.0));
        self.log(format!(
            "Track {}: {target} matches the source ({worst}{median}{delay}); its packets are the ones the encoder wrote (MD5 {stored}).",
            out.id
        ));
        Ok(report)
    }

    /// The raw TrueHD stream, or, if mkvmerge doesn't recognise it, the
    /// same stream in a Matroska file. mkvmerge 82 to 102 don't detect raw
    /// TrueHD 7.1 at 96 kHz or 5.1 at 192 kHz (every access unit is found by
    /// FFmpeg and our checker; `docs/research/app-engine.md`).
    fn mkvmerge_readable(&mut self, thd: &Path) -> Result<PathBuf, Error> {
        let j = mkvmerge_json(self.tools, thd, self.cancel)?;
        if j["container"]["recognized"] == Value::Bool(true) {
            return Ok(thd.to_path_buf());
        }
        let mka = thd.with_extension("mka");
        let mut cmd = command(&self.tools.ffmpeg);
        cmd.args(["-nostdin", "-hide_banner", "-v", "error", "-f", "truehd", "-i"]).arg(thd);
        cmd.args(["-map", "0:a:0", "-c", "copy", "-f", "matroska"]).arg(&mka);
        self.log("mkvmerge doesn't recognise the raw TrueHD stream; passing it in a Matroska file.");
        self.log(describe(&cmd));
        let run = Running::start(cmd, self.cancel, false).map_err(|e| Error::tool(&self.tools.ffmpeg, e))?;
        let (status, stderr) = run.wait().map_err(|e| Error::tool(&self.tools.ffmpeg, e))?;
        self.check_cancel()?;
        if !status.success() {
            return Err(Error::Mux(format!("FFmpeg couldn't wrap the TrueHD stream: {}", stderr.trim())));
        }
        let _ = fs::remove_file(thd);
        Ok(mka)
    }

    /// The default flag each audio track should have in the new file, by
    /// source track ID and by new-track index.
    fn defaults(&self) -> (BTreeMap<u32, bool>, Vec<bool>) {
        let mut src = BTreeMap::new();
        let mut new = vec![false; self.plan.new_tracks.len()];
        for t in self.info.audio_tracks().filter(|t| !self.plan.left_out.contains(&t.id)) {
            let d = match self.plan.default_audio {
                DefaultAudio::Unchanged => t.default,
                DefaultAudio::Source(id) => t.id == id,
                DefaultAudio::New(_) => false,
            };
            src.insert(t.id, d);
        }
        if let DefaultAudio::New(i) = self.plan.default_audio {
            new[i] = true;
        }
        (src, new)
    }

    /// The new file's track order: each entry is a source track ID or a new
    /// track's index.
    fn order(&self) -> Vec<Slot> {
        let mut order = Vec::new();
        for t in &self.info.tracks {
            if !self.plan.left_out.contains(&t.id) {
                order.push(Slot::Copy(t.id));
            }
            for (i, n) in self.plan.new_tracks.iter().enumerate() {
                if n.source == t.id {
                    order.push(Slot::New(i));
                }
            }
        }
        order
    }

    fn mux(&mut self, encoded: &[Encoded], partial: &Path) -> Result<(), Error> {
        self.stage(Stage::Writing, "Writing the new file…".into());
        let (src_defaults, new_defaults) = self.defaults();
        let mut cmd = self.tools.mkvmerge_command();
        cmd.args(["--gui-mode", "-o"]).arg(partial);
        if self.plan.default_audio != DefaultAudio::Unchanged {
            for (id, d) in &src_defaults {
                cmd.args(["--default-track-flag", &format!("{id}:{}", u8::from(*d))]);
            }
        }
        if !self.plan.left_out.is_empty() {
            let ids: Vec<String> = self.plan.left_out.iter().map(u32::to_string).collect();
            cmd.args(["--audio-tracks", &format!("!{}", ids.join(","))]);
        }
        cmd.arg(&self.plan.source);
        for (i, (n, e)) in self.plan.new_tracks.iter().zip(encoded).enumerate() {
            let src = self.info.track(n.source).expect("validated");
            let lang = src.language_ietf.clone().unwrap_or_else(|| src.language.clone());
            cmd.args(["--language", &format!("0:{lang}")]);
            cmd.args(["--track-name", &format!("0:{}", n.name)]);
            cmd.args(["--default-track-flag", &format!("0:{}", u8::from(new_defaults[i]))]);
            let f = &src.flags;
            for (on, flag) in [
                (f.original, "--original-flag"),
                (f.commentary, "--commentary-flag"),
                (f.hearing_impaired, "--hearing-impaired-flag"),
                (f.visual_impaired, "--visual-impaired-flag"),
                (f.text_descriptions, "--text-descriptions-flag"),
            ] {
                if on {
                    cmd.args([flag, "0:1"]);
                }
            }
            if src.start_ns != 0 {
                // mkvmerge takes the delay in whole milliseconds.
                let ms = (src.start_ns as f64 / 1e6).round() as i64;
                cmd.args(["--sync", &format!("0:{ms}")]);
            }
            cmd.arg(&e.file);
        }
        let order: Vec<String> = self
            .order()
            .iter()
            .map(|s| match s {
                Slot::Copy(id) => format!("0:{id}"),
                Slot::New(i) => format!("{}:0", i + 1),
            })
            .collect();
        cmd.args(["--track-order", &order.join(",")]);
        self.log(describe(&cmd));

        let mut run = Running::start(cmd, self.cancel, true).map_err(|e| Error::tool(&self.tools.mkvmerge, e))?;
        let stdout = run.stdout.take().expect("piped");
        let mut messages = Vec::new();
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if let Some(p) = line.strip_prefix("#GUI#progress ") {
                if let Ok(p) = p.trim().trim_end_matches('%').parse::<f64>() {
                    self.progress(Stage::Writing, W_MUX, p / 100.0, None);
                }
            } else if !line.trim().is_empty() {
                messages.push(line);
            }
        }
        let (status, stderr) = run.wait().map_err(|e| Error::tool(&self.tools.mkvmerge, e))?;
        for m in &messages {
            self.log(format!("mkvmerge: {m}"));
        }
        if !stderr.trim().is_empty() {
            self.log(format!("mkvmerge: {}", stderr.trim_end()));
        }
        self.check_cancel()?;
        // 0: fine, 1: warnings (logged), 2: error.
        match status.code() {
            Some(0) | Some(1) => Ok(()),
            _ => {
                let msg = messages
                    .iter()
                    .filter_map(|m| m.strip_prefix("#GUI#error "))
                    .map(str::trim)
                    .collect::<Vec<_>>()
                    .join(" ");
                Err(Error::Mux(if msg.is_empty() { format!("mkvmerge ended with {status}") } else { msg }))
            }
        }
    }

    /// Checks the new file's track list against the plan.
    fn check_tracks(&mut self, partial: &Path, encoded: &[Encoded]) -> Result<OutLayout, Error> {
        let out = crate::probe::probe_with(self.tools, partial, self.cancel)?;
        let order = self.order();
        if out.tracks.len() != order.len() {
            return Err(Error::Check(format!(
                "The new file has {} tracks instead of {}",
                out.tracks.len(),
                order.len()
            )));
        }
        let (src_defaults, new_defaults) = self.defaults();
        let mut new = Vec::new();
        for (slot, o) in order.iter().zip(&out.tracks) {
            match *slot {
                Slot::Copy(id) => {
                    let s = self.info.track(id).expect("source track");
                    let want_default = src_defaults.get(&id).copied().unwrap_or(s.default);
                    let what = |field: &str| Error::Check(format!("Track {} ({}) changed: {field}", id, s.codec));
                    if o.codec != s.codec || o.kind != s.kind {
                        return Err(what(&format!("codec {} instead of {}", o.codec, s.codec)));
                    }
                    if !same_language(s, o) {
                        return Err(what("language"));
                    }
                    if o.name != s.name {
                        return Err(what("track name"));
                    }
                    if o.forced != s.forced || o.enabled != s.enabled || o.flags != s.flags {
                        return Err(what("flags"));
                    }
                    if o.default != want_default {
                        return Err(what("default flag"));
                    }
                    if let (Some(a), Some(b)) = (&o.audio, &s.audio) {
                        if a.channels != b.channels || a.sample_rate != b.sample_rate {
                            return Err(what("audio format"));
                        }
                    }
                }
                Slot::New(i) => {
                    let n = &self.plan.new_tracks[i];
                    let s = self.info.track(n.source).expect("source track");
                    let sa = s.audio.as_ref().expect("audio");
                    let a = o
                        .audio
                        .as_ref()
                        .ok_or_else(|| Error::Check(format!("{} track is missing from the new file", n.target)))?;
                    let (want_codec, want_layout, want_rate) = match n.target {
                        Target::Flac => ("flac", sa.layout.clone(), sa.sample_rate),
                        Target::TrueHd => {
                            let cfg = truehd_plan(s).map_err(|r| Error::Check(r.to_string()))?.config;
                            let l = ChannelLayout::parse(&layout_desc(cfg.layout), cfg.layout.channels() as u32);
                            ("truehd", l, sa.sample_rate)
                        }
                        Target::Eac3 | Target::Ac3 => {
                            let p = lossy_plan(sa, n.target).map_err(|r| Error::Check(r.to_string()))?;
                            (n.target.ffmpeg_codec(), p.layout, p.sample_rate)
                        }
                    };
                    let t = n.target;
                    if a.codec_name != want_codec {
                        return Err(Error::Check(format!("{t} track came out as {} instead", a.codec_name)));
                    }
                    if a.channels as usize != want_layout.channels.len()
                        || (side_mask(a.layout.mask()) != side_mask(want_layout.mask())
                            && !want_layout.channels.is_empty())
                    {
                        return Err(Error::Check(format!(
                            "{t} track came out as {} instead of {}",
                            a.layout.short_name(),
                            want_layout.short_name()
                        )));
                    }
                    if a.sample_rate != want_rate {
                        return Err(Error::Check(format!(
                            "{t} track came out at {} Hz instead of {want_rate} Hz",
                            a.sample_rate
                        )));
                    }
                    // TrueHD doesn't state its bit depth; FFmpeg always says
                    // 24 (a 16-bit source sits in the upper bits). Lossy
                    // tracks have none.
                    let want_bits = if t == Target::TrueHd { 24 } else { sa.bit_depth.unwrap_or(24) };
                    if !t.is_lossy() && a.bit_depth.is_some_and(|b| b != want_bits) {
                        return Err(Error::Check(format!(
                            "{t} track came out as {}-bit instead of {want_bits}-bit",
                            a.bit_depth.unwrap_or(0)
                        )));
                    }
                    let want_lang = s.language_ietf.clone().unwrap_or_else(|| s.language.clone());
                    if o.language_ietf.as_deref().unwrap_or(&o.language) != want_lang && o.language != s.language {
                        return Err(Error::Check(format!(
                            "{t} track has the language {} instead of {want_lang}",
                            o.language
                        )));
                    }
                    if o.name.as_deref() != Some(n.name.as_str()) {
                        return Err(Error::Check(format!("{t} track has the wrong name")));
                    }
                    if o.default != new_defaults[i] {
                        return Err(Error::Check(format!("{t} track has the wrong default flag")));
                    }
                    if (o.start_ns - s.start_ns).abs() > 1_000_000 {
                        return Err(Error::Check(format!(
                            "{t} track starts at {:.3} s instead of {:.3} s",
                            o.start_ns as f64 / 1e9,
                            s.start_ns as f64 / 1e9
                        )));
                    }
                    new.push(OutTrack { id: o.id, ffmpeg_index: o.ffmpeg_index, channels: a.channels as usize });
                }
            }
        }
        // Durations of each new track against its source track, both as
        // mkvmerge counted them while writing (statistics tags).
        let durations = stat_durations(&ffprobe_json(self.tools, partial, self.cancel)?);
        for (k, slot) in order.iter().enumerate() {
            if let Slot::New(i) = *slot {
                let n = &self.plan.new_tracks[i];
                let src = self.info.track(n.source).expect("source");
                // The source track's length as mkvmerge counted it: in the new
                // file, or (left out) in the source file.
                let (d_src, src_frame) = match order.iter().position(|s| *s == Slot::Copy(n.source)) {
                    Some(p) => (durations.get(p).copied().flatten(), out.tracks[p].frame_ns),
                    None => (self.source_durations()?.get(src_index(self.info, n.source)).copied().flatten(), None),
                };
                let (Some(Some(d_new)), Some(d_src)) = (durations.get(k), d_src) else {
                    continue;
                };
                let frame = src_frame.or(src.frame_ns).unwrap_or(40_000_000) as f64 / 1e9;
                let tolerance = frame + out.tracks[k].frame_ns.unwrap_or(0) as f64 / 1e9 + 0.001;
                if (d_new - d_src).abs() > tolerance {
                    return Err(Error::Check(format!(
                        "{} track is {} long, the source track {}",
                        n.target,
                        crate::error::clock(*d_new),
                        crate::error::clock(d_src)
                    )));
                }
                self.log(format!(
                    "Track {}: {} lasts {d_new:.3} s, source track {d_src:.3} s.",
                    out.tracks[k].id, n.target
                ));
            }
        }
        let _ = encoded;
        self.log(format!("The new file has the {} planned tracks with the planned properties.", order.len()));
        Ok(OutLayout { new, out })
    }

    /// Decodes one new track from the new file; returns sample frames and MD5.
    fn decode_hash(&mut self, file: &Path, index: usize, channels: usize, i: usize) -> Result<(u64, String), Error> {
        let mut cmd = command(&self.tools.ffmpeg);
        cmd.args(["-nostdin", "-hide_banner", "-v", "error", "-xerror", "-i"]).arg(file);
        cmd.args(["-map", &format!("0:{index}"), "-c:a", "pcm_s32le", "-f", "s32le", "pipe:1"]);
        self.log(describe(&cmd));
        let mut run = Running::start(cmd, self.cancel, true).map_err(|e| Error::tool(&self.tools.ffmpeg, e))?;
        let mut stdout = run.stdout.take().expect("piped");
        let mut md5 = Md5::new();
        let mut buf = vec![0u8; 1 << 20];
        let mut bytes = 0u64;
        let expected = self.info.duration.unwrap_or(0.0);
        let rate = self.plan_rate(i);
        loop {
            let n = match stdout.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            };
            md5.update(&buf[..n]);
            bytes += n as u64;
            if expected > 0.0 {
                let secs = bytes as f64 / (channels as f64 * 4.0) / rate;
                self.progress(Stage::Checking, W_CHECK_TRACK, (secs / expected).min(0.999), None);
            }
        }
        drop(stdout);
        let (status, stderr) = run.wait().map_err(|e| Error::tool(&self.tools.ffmpeg, e))?;
        self.check_cancel()?;
        if !stderr.trim().is_empty() {
            self.log(format!("ffmpeg: {}", stderr.trim_end()));
        }
        if !status.success() {
            return Err(Error::Check(format!("The new {} track couldn't be decoded", self.plan.new_tracks[i].target)));
        }
        Ok((bytes / (channels as u64 * 4), hex(&md5.finalize())))
    }

    /// The DURATION statistics tags of the source's tracks (for a new track
    /// whose source is left out of the new file).
    fn source_durations(&mut self) -> Result<Vec<Option<f64>>, Error> {
        Ok(stat_durations(&ffprobe_json(self.tools, &self.plan.source, self.cancel)?))
    }

    fn plan_rate(&self, i: usize) -> f64 {
        let n = &self.plan.new_tracks[i];
        self.info.track(n.source).and_then(|t| t.audio.as_ref()).map_or(48_000.0, |a| f64::from(a.sample_rate))
    }

    /// Compares every copied track packet by packet (FFmpeg's framemd5:
    /// timestamps, duration, size and MD5 of each packet), and the
    /// chapters, attachments and global tags.
    fn check_copies(&mut self, partial: &Path, layout: &OutLayout) -> Result<usize, Error> {
        let order = self.order();
        let copies: Vec<(usize, usize)> = order
            .iter()
            .zip(&layout.out.tracks)
            .filter_map(|(slot, o)| match slot {
                Slot::Copy(id) => Some((self.info.track(*id).expect("source").ffmpeg_index, o.ffmpeg_index)),
                Slot::New(_) => None,
            })
            .collect();
        let src_hashes = self.framemd5(&self.plan.source.clone(), &copies.iter().map(|c| c.0).collect::<Vec<_>>())?;
        self.progress(Stage::Checking, W_COPIES, 0.5, None);
        let out_hashes = self.framemd5(partial, &copies.iter().map(|c| c.1).collect::<Vec<_>>())?;
        let mut worst = 0.0f64;
        for (k, (s, o)) in src_hashes.iter().zip(&out_hashes).enumerate() {
            let track = self.info.tracks.iter().find(|t| t.ffmpeg_index == copies[k].0).expect("copied track");
            let id = track.id;
            if s.packets.len() != o.packets.len() {
                return Err(Error::Check(format!(
                    "Track {id} has {} packets in the new file instead of {}",
                    o.packets.len(),
                    s.packets.len()
                )));
            }
            // Text subtitles: mkvmerge may change line ends, so only timing counts.
            let text = track.kind == TrackKind::Subtitles && is_text_subtitle(&track.codec);
            // HEVC that FFmpeg wrote: mkvmerge puts the parameter sets into
            // the first packet and writes its own block durations; exactly
            // that is accepted (Chris, 2026-12-06), everything else must be
            // the same.
            let hevc = track.kind == TrackKind::Video && track.codec.contains("HEVC");
            for (p, (a, b)) in s.packets.iter().zip(&o.packets).enumerate() {
                let dt = |x: i64, tx: f64, y: i64, ty: f64| (x as f64 * tx - y as f64 * ty).abs();
                let shift = dt(a.dts, s.tb, b.dts, o.tb).max(dt(a.pts, s.tb, b.pts, o.tb));
                let dur = if hevc { 0.0 } else { dt(a.duration, s.tb, b.duration, o.tb) };
                worst = worst.max(shift);
                let mut same_data = text || (a.size == b.size && a.md5 == b.md5);
                if !same_data && hevc && p == 0 {
                    let (src_first, out_first) = (self.first_packet(&self.plan.source.clone(), copies[k].0)?, {
                        self.first_packet(partial, copies[k].1)?
                    });
                    if let Some(added) = hevc_parameter_sets_added(&src_first, &out_first) {
                        same_data = true;
                        self.log(format!(
                            "Track {id}: mkvmerge put the HEVC parameter sets ({added} bytes) into the first packet; \
                             the packet is otherwise the same."
                        ));
                    }
                }
                // mkvmerge recomputes audio timestamps from the sample count,
                // which moves some packets by up to 2 ms in a 1 ms time base.
                if !same_data || shift > TIMING_TOLERANCE || dur > TIMING_TOLERANCE {
                    return Err(Error::Check(format!(
                        "Track {id} changed at packet {p}: {} instead of {}",
                        b.line, a.line
                    )));
                }
            }
        }
        let total: usize = src_hashes.iter().map(|h| h.packets.len()).sum();
        self.log(format!(
            "{} copied tracks, {total} packets: same data in every packet, timestamps within {:.1} ms.",
            copies.len(),
            worst * 1000.0
        ));

        // Chapters, attachments, global tags, title.
        let a = mkvmerge_json(self.tools, &self.plan.source, self.cancel)?;
        let b = mkvmerge_json(self.tools, partial, self.cancel)?;
        let attachments = |j: &Value| -> Vec<(Value, Value, Value, Value)> {
            j["attachments"]
                .as_array()
                .map(|v| {
                    v.iter()
                        .map(|x| {
                            (
                                x["file_name"].clone(),
                                x["content_type"].clone(),
                                x["description"].clone(),
                                x["size"].clone(),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        if attachments(&a) != attachments(&b) {
            return Err(Error::Check("Attachments changed".into()));
        }
        if a["chapters"] != b["chapters"] || a["global_tags"] != b["global_tags"] {
            return Err(Error::Check("Chapters or tags changed".into()));
        }
        if a["container"]["properties"]["title"] != b["container"]["properties"]["title"] {
            return Err(Error::Check("Title changed".into()));
        }
        let fa = ffprobe_json(self.tools, &self.plan.source, self.cancel)?;
        let fb = ffprobe_json(self.tools, partial, self.cancel)?;
        // FFmpeg gives the last chapter the file's length as its end when the
        // chapter has none, and the new file can be a frame longer.
        let chapters = |j: &Value| -> Vec<(Value, Value, Value)> {
            let v = j["chapters"].as_array().cloned().unwrap_or_default();
            let last = v.len().saturating_sub(1);
            v.iter()
                .enumerate()
                .map(|(i, c)| {
                    let end = if i == last { Value::Null } else { c["end_time"].clone() };
                    (c["start_time"].clone(), end, c["tags"].clone())
                })
                .collect()
        };
        if chapters(&fa) != chapters(&fb) {
            return Err(Error::Check("Chapters changed".into()));
        }
        // Side data FFmpeg reads from the track headers (Dolby Vision
        // configuration, HDR mastering data) and colour properties.
        for (s, o) in copies.iter() {
            let pick = |j: &Value, idx: usize| -> Value {
                let st =
                    j["streams"].as_array().and_then(|v| v.iter().find(|x| x["index"].as_u64() == Some(idx as u64)));
                st.map(|st| {
                    serde_json::json!({
                        "side_data_list": st["side_data_list"],
                        "color_range": st["color_range"],
                        "color_space": st["color_space"],
                        "color_transfer": st["color_transfer"],
                        "color_primaries": st["color_primaries"],
                        "width": st["width"], "height": st["height"],
                        "extradata_size": st["extradata_size"],
                    })
                })
                .unwrap_or(Value::Null)
            };
            if pick(&fa, *s) != pick(&fb, *o) {
                return Err(Error::Check(format!(
                    "Track at FFmpeg index {s} changed its format, colour or side data (Dolby Vision, HDR)"
                )));
            }
        }
        self.log(format!(
            "Chapters ({}), attachments ({}), global tags, title and track side data are the same.",
            chapters(&fa).len(),
            attachments(&a).len()
        ));
        Ok(copies.len())
    }

    /// The bytes of the first packet of stream `index` (ffprobe's hex dump).
    fn first_packet(&mut self, file: &Path, index: usize) -> Result<Vec<u8>, Error> {
        let mut cmd = command(&self.tools.ffprobe);
        cmd.args(["-v", "error", "-select_streams", &index.to_string(), "-show_packets", "-show_data"]);
        cmd.args(["-read_intervals", "%+#1", "-show_entries", "packet=size,data", "-of", "json"]).arg(file);
        let what = describe(&cmd);
        let (status, out, err) =
            crate::process::output(cmd, self.cancel).map_err(|e| Error::tool(&self.tools.ffprobe, e))?;
        self.check_cancel()?;
        let j: Value = serde_json::from_slice(&out).map_err(|e| Error::Check(format!("{what}: {e}")))?;
        let p = &j["packets"][0];
        let size = p["size"].as_str().and_then(|s| s.parse::<usize>().ok()).or(p["size"].as_u64().map(|s| s as usize));
        match (status.success(), size, p["data"].as_str()) {
            (true, Some(size), Some(dump)) => parse_hex_dump(dump, size)
                .ok_or_else(|| Error::Check(format!("Couldn't read the first packet of stream {index}"))),
            _ => Err(Error::Check(format!("{what}: {}", err.trim()))),
        }
    }

    /// FFmpeg's framemd5 of the given streams (packet timestamps, duration,
    /// size and MD5), one list per stream.
    fn framemd5(&mut self, file: &Path, streams: &[usize]) -> Result<Vec<Packets>, Error> {
        let mut cmd = command(&self.tools.ffmpeg);
        cmd.args(["-nostdin", "-hide_banner", "-v", "error", "-i"]).arg(file);
        for s in streams {
            cmd.args(["-map", &format!("0:{s}")]);
        }
        cmd.args(["-c", "copy", "-f", "framemd5", "pipe:1"]);
        self.log(describe(&cmd));
        let mut run = Running::start(cmd, self.cancel, true).map_err(|e| Error::tool(&self.tools.ffmpeg, e))?;
        let stdout = run.stdout.take().expect("piped");
        let mut out: Vec<Packets> = streams.iter().map(|_| Packets { tb: 0.001, packets: Vec::new() }).collect();
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if let Some(tb) = line.strip_prefix("#tb ") {
                // "#tb 0: 1/1000"
                if let Some((i, frac)) = tb.split_once(':') {
                    if let (Ok(i), Some((n, d))) = (i.trim().parse::<usize>(), frac.trim().split_once('/')) {
                        if let (Some(p), Ok(n), Ok(d)) = (out.get_mut(i), n.parse::<f64>(), d.parse::<f64>()) {
                            p.tb = n / d;
                        }
                    }
                }
                continue;
            }
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = line.split(',').map(str::trim).collect();
            if f.len() < 6 {
                continue;
            }
            let num = |s: &str| s.parse::<i64>().unwrap_or(i64::MIN);
            if let Some(p) = f[0].parse::<usize>().ok().and_then(|i| out.get_mut(i)) {
                p.packets.push(Packet {
                    dts: num(f[1]),
                    pts: num(f[2]),
                    duration: num(f[3]),
                    size: num(f[4]),
                    md5: f[5].to_string(),
                    line: f[1..].join(", "),
                });
            }
        }
        let (status, stderr) = run.wait().map_err(|e| Error::tool(&self.tools.ffmpeg, e))?;
        self.check_cancel()?;
        if !status.success() {
            return Err(Error::Check(format!("Couldn't read the packets of {}: {}", file.display(), stderr.trim())));
        }
        Ok(out)
    }
}

/// The bytes of ffprobe's `-show_data` dump ("00000000: 0000 0018 4001 ...
/// ascii"), `size` bytes in all, 16 a line.
fn parse_hex_dump(dump: &str, size: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(size);
    for line in dump.lines().filter(|l| !l.trim().is_empty()) {
        let (_, rest) = line.split_once(": ")?;
        let want = (size - out.len()).min(16);
        let mut got = 0;
        for token in rest.split_whitespace() {
            if got == want {
                break;
            }
            let bytes = token.len() / 2;
            if token.len() % 2 != 0 || bytes > 2 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            for i in 0..bytes {
                out.push(u8::from_str_radix(&token[2 * i..2 * i + 2], 16).ok()?);
            }
            got += bytes;
        }
        if out.len() == size {
            break;
        }
    }
    (out.len() == size).then_some(out)
}

/// The NAL units of a Matroska HEVC packet (each after a big-endian length
/// of `len` bytes), or `None` if the packet isn't made of them.
fn nal_units(packet: &[u8], len: usize) -> Option<Vec<&[u8]>> {
    let mut v = Vec::new();
    let mut rest = packet;
    while !rest.is_empty() {
        if rest.len() < len {
            return None;
        }
        let n = rest[..len].iter().fold(0usize, |a, &b| a << 8 | usize::from(b));
        let unit = rest.get(len..len + n)?;
        if unit.is_empty() {
            return None;
        }
        v.push(unit);
        rest = &rest[len + n..];
    }
    Some(v)
}

/// If `out` is `src` with HEVC parameter sets (VPS, SPS, PPS) added and
/// nothing else changed, the bytes added.
fn hevc_parameter_sets_added(src: &[u8], out: &[u8]) -> Option<usize> {
    let is_parameter_set = |u: &&[u8]| matches!((u[0] >> 1) & 0x3F, 32..=34);
    [4, 2, 1].into_iter().find_map(|len| {
        let a = nal_units(src, len)?;
        let b = nal_units(out, len)?;
        let a: Vec<&[u8]> = a.into_iter().filter(|u| !is_parameter_set(u)).collect();
        let b: Vec<&[u8]> = b.into_iter().filter(|u| !is_parameter_set(u)).collect();
        (a == b && out.len() >= src.len()).then(|| out.len() - src.len())
    })
}

/// Timing differences the copy check accepts, in seconds.
const TIMING_TOLERANCE: f64 = 0.0021;

struct Packet {
    dts: i64,
    pts: i64,
    duration: i64,
    size: i64,
    md5: String,
    line: String,
}

struct Packets {
    /// Seconds per timestamp unit.
    tb: f64,
    packets: Vec<Packet>,
}

fn is_text_subtitle(mkvmerge_codec: &str) -> bool {
    ["SRT", "SubStation", "WebVTT", "Text", "USF", "Kate"].iter().any(|c| mkvmerge_codec.contains(c))
}

/// Where each new track ended up.
struct OutTrack {
    id: u32,
    ffmpeg_index: usize,
    channels: usize,
}

struct OutLayout {
    new: Vec<OutTrack>,
    out: MediaInfo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Copy(u32),
    New(usize),
}

/// The decode passes of the encode step, in file order: each source track
/// that gets new tracks, once for its TrueHD and FLAC copies (`false`) and
/// once for its E-AC-3 and AC-3 copies (`true`).
fn passes(plan: &Plan) -> Vec<(u32, bool)> {
    let mut v: Vec<(u32, bool)> = plan.new_tracks.iter().map(|n| (n.source, n.target.is_lossy())).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// Whether the new tracks made from `source` are checked against it: when
/// Settings ask for it, and always when the source is left out.
fn checked(plan: &Plan, options: &Options, source: u32) -> bool {
    options.full_check || plan.left_out.contains(&source)
}

/// A WAVE mask with a back pair that has no side pair written as the side
/// pair (FFmpeg's AC-3 decoders always name the surrounds that way).
fn side_mask(mask: u32) -> u32 {
    if mask & 0x30 != 0 && mask & 0x600 == 0 {
        (mask & !0x30) | ((mask & 0x30) << 5)
    } else {
        mask
    }
}

/// The position of track `id` among the source's tracks (as ffprobe lists
/// them, attachments and cover art left aside).
fn src_index(info: &MediaInfo, id: u32) -> usize {
    info.tracks.iter().position(|t| t.id == id).unwrap_or(usize::MAX)
}

/// Reads interleaved 32-bit PCM from a pipe in pieces of whole frames.
struct FrameReader {
    inner: ChildStdout,
    buf: Vec<u8>,
    filled: usize,
    frame_bytes: usize,
    samples: Vec<i32>,
}

impl FrameReader {
    fn new(inner: ChildStdout, channels: usize) -> FrameReader {
        let frame_bytes = channels.max(1) * 4;
        FrameReader { inner, buf: vec![0; frame_bytes * 8192], filled: 0, frame_bytes, samples: Vec::new() }
    }

    /// The next frames; `None` at the end. A last frame cut short is an error.
    fn next(&mut self) -> std::io::Result<Option<&[i32]>> {
        loop {
            let n = match self.inner.read(&mut self.buf[self.filled..]) {
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            self.filled += n;
            let whole = self.filled / self.frame_bytes * self.frame_bytes;
            if whole > 0 && (n == 0 || self.filled == self.buf.len()) {
                self.samples.clear();
                self.samples
                    .extend(self.buf[..whole].chunks_exact(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])));
                self.buf.copy_within(whole..self.filled, 0);
                self.filled -= whole;
                return Ok(Some(&self.samples));
            }
            if n == 0 {
                if self.filled != 0 {
                    return Err(std::io::Error::other("FFmpeg's output ends in the middle of a sample frame"));
                }
                return Ok(None);
            }
        }
    }
}

/// FFmpeg's channel list for a TrueHD layout (side pair as the surrounds).
fn layout_desc(l: thdenc::Layout) -> String {
    const NAMES: [(&str, u32); 11] = [
        ("FL", 0x1),
        ("FR", 0x2),
        ("FC", 0x4),
        ("LFE", 0x8),
        ("BL", 0x10),
        ("BR", 0x20),
        ("FLC", 0x40),
        ("FRC", 0x80),
        ("BC", 0x100),
        ("SL", 0x200),
        ("SR", 0x400),
    ];
    let m = l.channel_mask();
    NAMES.iter().filter(|(_, b)| m & b != 0).map(|(n, _)| *n).collect::<Vec<_>>().join("+")
}

/// The DURATION statistics tag of every track (not attachments or cover art), in seconds.
fn stat_durations(ff: &Value) -> Vec<Option<f64>> {
    ff["streams"]
        .as_array()
        .map(|v| {
            v.iter()
                .filter(|s| crate::probe::is_track(s))
                .map(|s| {
                    let tags = s["tags"].as_object()?;
                    let d = tags
                        .iter()
                        .find(|(k, _)| k.as_str() == "DURATION" || k.starts_with("DURATION-"))?
                        .1
                        .as_str()?;
                    parse_hms(d)
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_hms(s: &str) -> Option<f64> {
    let mut parts = s.split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let sec: f64 = parts.next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + sec)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether a copied track kept its language.
///
/// Matroska has two language elements: the legacy ISO 639-2 `Language`
/// ("eng") and `LanguageBCP47` ("en-US"). Files from FFmpeg and older muxers
/// carry only the legacy one; mkvmerge always writes both, deriving the BCP 47
/// tag from the same language it writes as the legacy code (eng -> en,
/// und -> und). So when the source has no BCP 47 tag, a matching legacy code
/// shows the language is unchanged, whatever BCP 47 tag mkvmerge added. When
/// the source has one, both must match exactly.
fn same_language(src: &Track, out: &Track) -> bool {
    same_language_tags((&src.language, src.language_ietf.as_deref()), (&out.language, out.language_ietf.as_deref()))
}

fn same_language_tags(src: (&str, Option<&str>), out: (&str, Option<&str>)) -> bool {
    out.0 == src.0 && src.1.is_none_or(|tag| out.1 == Some(tag))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_dumps_and_hevc_parameter_sets() {
        let dump = "00000000: 0000 0003 2601 aa00 0000 0240 0100 0000  ....&......@....\n00000010: 0242 01                                  .B.\n";
        let bytes = parse_hex_dump(dump, 19).unwrap();
        assert_eq!(&bytes[..8], &[0, 0, 0, 3, 0x26, 1, 0xaa, 0]);
        assert_eq!(bytes.len(), 19);
        // A slice NAL unit (type 19), then the same with a VPS and an SPS before it.
        let slice = [0u8, 0, 0, 3, 0x26, 0x01, 0xaa];
        let mut with = vec![0u8, 0, 0, 2, 0x40, 0x01, 0, 0, 0, 2, 0x42, 0x01];
        with.extend_from_slice(&slice);
        assert_eq!(hevc_parameter_sets_added(&slice, &with), Some(12));
        // Any other change is refused.
        let mut changed = with.clone();
        *changed.last_mut().unwrap() = 0xab;
        assert_eq!(hevc_parameter_sets_added(&slice, &changed), None);
    }

    #[test]
    fn durations_parse() {
        assert_eq!(parse_hms("00:01:02.500000000"), Some(62.5));
        assert_eq!(parse_hms("1:00:00.000"), Some(3600.0));
    }

    #[test]
    fn truehd_layout_names() {
        assert_eq!(layout_desc(thdenc::Layout::Surround71), "FL+FR+FC+LFE+BL+BR+SL+SR");
        assert_eq!(layout_desc(thdenc::Layout::Surround51), "FL+FR+FC+LFE+SL+SR");
    }

    #[test]
    fn language_check_accepts_the_bcp47_tag_mkvmerge_adds() {
        // Source written by FFmpeg: legacy element only.
        assert!(same_language_tags(("eng", None), ("eng", Some("en"))));
        assert!(same_language_tags(("und", None), ("und", Some("und"))));
        assert!(same_language_tags(("ger", None), ("ger", None)));
        // ...but the legacy code itself must not change.
        assert!(!same_language_tags(("eng", None), ("ger", Some("de"))));
        assert!(!same_language_tags(("eng", None), ("und", Some("und"))));
        // Source with a BCP 47 tag: both must match exactly.
        assert!(same_language_tags(("spa", Some("es-419")), ("spa", Some("es-419"))));
        assert!(!same_language_tags(("spa", Some("es-419")), ("spa", Some("es"))));
        assert!(!same_language_tags(("spa", Some("es-419")), ("spa", None)));
    }
}
