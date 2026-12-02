//! `thdenc`: a Dolby TrueHD (MLP FBA) encoder, written clean-room in Rust.
//!
//! Every layout from mono to 7.1 that TrueHD's channel tables describe and
//! a film or music source has ([`Layout`]; steps 1 to 7 of
//! `docs/ENCODER-PLAN.md`),
//! with every check word, coded losslessly with prediction filters and
//! Huffman codes chosen by counting bits, channels predicted from each other
//! where that makes the stream smaller, and restart intervals coded on
//! several cores into a stream that does not depend on how many. A 5.1 stream has two substreams:
//! the first is a real stereo downmix for 2-channel decoders, and both
//! together return the six input channels bit for bit
//! ([`Layout::Surround51`]). A 7.1 stream has three, laid out as Dolby's own
//! are: a stereo downmix, a 5.1 downmix with the second, and the eight input
//! channels bit for bit with the third ([`Layout::Surround71`]). The other
//! layouts follow the same two patterns.
//!
//! Every access unit arrives at the decoder on Dolby's schedule: as late as
//! its playback and the stream's peak rate allow, with the peak the lowest
//! that keeps every unit within 75 ms and every decoder's buffer within its
//! size. Audio that does not fit TrueHD's 18 Mbit/s even so is refused.
//!
//! ```
//! use thdenc::{Config, Encoder, Layout};
//!
//! let mut stream = std::io::Cursor::new(Vec::new());
//! let mut enc = Encoder::new(Config::new(Layout::Stereo, 48_000, 16), &mut stream)?;
//! enc.write(&[0, 0, 100, -100, 200, -200])?; // interleaved sample frames
//! let summary = enc.finish()?;
//! assert_eq!(summary.frames, 3);
//! assert_eq!(stream.into_inner().len() as u64, summary.bytes);
//! # Ok::<(), thdenc::Error>(())
//! ```
//!
//! Sources every module was written from, and the ones the encoder is only
//! tested against, are listed in `encoder/PROVENANCE.md`.

#![forbid(unsafe_code)]

mod bits;
mod block;
mod check;
mod coder;
mod decorrelate;
mod encoder;
mod entropy;
mod fold;
mod format;
mod matrix;
mod predict;
mod restart;
mod schedule;
mod sync;
mod unit;

pub use encoder::{CancelHandle, Config, Encoder, Progress, Summary};
pub use format::Layout;
pub use schedule::DecoderBuffer;

/// Version of this crate, as written by the command-line program.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Errors the encoder can return.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// TrueHD carries 44.1, 48, 88.2, 96, 176.4 and 192 kHz only.
    UnsupportedSampleRate(u32),
    /// The layout cannot be carried at this sample rate: more than six
    /// channels go up to 96 kHz, as on Blu-ray.
    SampleRateTooHighForLayout { layout: Layout, sample_rate: u32 },
    /// No [`Layout`] has these channels ([`Layout::from_channel_mask`]).
    UnsupportedChannelMask(u32),
    /// The input must have 16 to 24 bits per sample.
    UnsupportedBitDepth(u8),
    /// `write` was given a number of samples that is not a whole number of
    /// sample frames.
    PartialFrame { samples: usize, channels: usize },
    /// A sample does not fit the configured bit depth.
    SampleOutOfRange { value: i32, bit_depth: u8 },
    /// `finish` was called before any audio was written.
    NoAudio,
    /// An access unit came out longer than the format can describe.
    AccessUnitTooLarge { access_unit: u64 },
    /// The audio cannot be delivered within TrueHD's limit of 18 Mbit/s:
    /// even at that rate the access units up to this one would have to
    /// wait longer than 75 ms in the decoder.
    DataRateTooHigh { access_unit: u64 },
    /// Even at TrueHD's highest rate a decoder's buffer would have to hold
    /// more than it may.
    DecoderBufferTooSmall { channels: u8, bytes: u32, limit: u32 },
    /// The encoder was stopped through its [`CancelHandle`].
    Cancelled,
    /// An earlier call failed, so the stream cannot be continued.
    Aborted,
    /// The sink failed.
    Io(std::io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::UnsupportedSampleRate(rate) => write!(
                f,
                "sample rate {rate} Hz is not supported (TrueHD carries 44100, 48000, 88200, 96000, 176400 and 192000 Hz)"
            ),
            Error::SampleRateTooHighForLayout { layout, sample_rate } => write!(
                f,
                "{} at {sample_rate} Hz is not supported (TrueHD carries 6.1, 7.0 and 7.1 up to 96000 Hz)",
                layout.name()
            ),
            Error::UnsupportedChannelMask(mask) => write!(
                f,
                "channel layout {} is not supported (TrueHD carries mono, stereo, 2.1, 3.0, 3.1, 4.0 (L R C Cs), \
                 4.1, quad, quad + LFE, 5.0, 5.1, 6.0, 6.1, 7.0 and 7.1)",
                describe_mask(*mask)
            ),
            Error::UnsupportedBitDepth(bits) => {
                write!(f, "{bits} bits per sample is not supported (TrueHD carries 16 to 24 bits)")
            }
            Error::PartialFrame { samples, channels } => {
                write!(f, "{samples} samples are not a whole number of {channels}-channel sample frames")
            }
            Error::SampleOutOfRange { value, bit_depth } => write!(f, "sample {value} does not fit {bit_depth} bits"),
            Error::NoAudio => f.write_str("no audio was written"),
            Error::AccessUnitTooLarge { access_unit } => {
                write!(f, "access unit {access_unit} is longer than 8190 bytes")
            }
            Error::DataRateTooHigh { access_unit } => write!(
                f,
                "the audio up to access unit {access_unit} exceeds the 18 Mbit/s limit of TrueHD, \
                 even with the 75 ms the decoder may buffer"
            ),
            Error::DecoderBufferTooSmall { channels, bytes, limit } => write!(
                f,
                "the audio exceeds the 18 Mbit/s limit of TrueHD: a {channels}-channel decoder would have to \
                 buffer {bytes} bytes, {limit} are allowed"
            ),
            Error::Cancelled => f.write_str("encoding was cancelled"),
            Error::Aborted => f.write_str("encoding stopped after an earlier error"),
            Error::Io(e) => write!(f, "writing the stream failed: {e}"),
        }
    }
}

/// A WAVE channel mask as FFmpeg writes it: "FL+FR+FC".
fn describe_mask(mask: u32) -> String {
    const NAMES: [&str; 18] = [
        "FL", "FR", "FC", "LFE", "BL", "BR", "FLC", "FRC", "BC", "SL", "SR", "TC", "TFL", "TFC", "TFR", "TBL", "TBC",
        "TBR",
    ];
    if mask == 0 {
        return "with no channel mask".into();
    }
    let mut names: Vec<String> =
        NAMES.iter().enumerate().filter(|&(bit, _)| mask >> bit & 1 == 1).map(|(_, n)| (*n).to_string()).collect();
    if mask >> NAMES.len() != 0 {
        names.push(format!("{:#x}", mask >> NAMES.len() << NAMES.len()));
    }
    names.join("+")
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}
