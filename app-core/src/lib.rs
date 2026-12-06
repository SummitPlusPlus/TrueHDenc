//! The conversion engine of the DTS2TrueHD app (step A3 of `docs/APP-PLAN.md`).
//!
//! No UI: the app (and the `dts2truehd-cli` test command) call
//! [`probe`] to read a source file, [`offer`] to see which new tracks each
//! audio track can give, build a [`Plan`] and hand it to [`run`], which
//! encodes, writes the new file with mkvmerge and checks it.
//!
//! The bundled programs are found by [`Tools::find`]: ffmpeg and ffprobe
//! (our own build, `patches/`) and mkvmerge (MKVToolNix). See
//! `docs/research/app-engine.md` for why each one does what it does.

mod engine;
mod error;
mod fold;
mod layout;
mod offer;
mod plan;
mod probe;
mod process;
mod sound;
mod tools;

pub use engine::{run, Event, Failure, NewTrackReport, Progress, Report, SoundSummary, Stage};
pub use error::{clock, size, Error};
pub use layout::ChannelLayout;
pub use offer::{offer, rate_label, Format, Offer, Target, Unavailable};
pub use plan::{
    default_destination, default_name, destination_with_suffix, numbered_destination, DefaultAudio, NewTrack, Options,
    Plan, DEFAULT_SUFFIX,
};
pub use probe::{probe, AudioInfo, MediaInfo, SourceKind, Track, TrackFlags, TrackKind};
pub use process::CancelToken;
pub use tools::Tools;
