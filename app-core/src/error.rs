//! Why something didn't work, in words the app can show.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::offer::{Target, Unavailable};

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Error {
    /// A bundled program is missing.
    ToolMissing(String),
    /// A bundled program couldn't be started.
    Tool {
        program: String,
        message: String,
    },
    /// The file isn't a Matroska file.
    NotMatroska(PathBuf),
    /// The file couldn't be read (details for the log).
    Probe(String),
    Io {
        path: PathBuf,
        message: String,
    },
    /// The job asks for something the file doesn't have (a caller bug).
    Plan(String),
    /// The job asks for a new track the source track doesn't offer.
    Unavailable {
        track: u32,
        target: Target,
        reason: Unavailable,
    },
    DestinationExists(PathBuf),
    DestinationIsSource,
    NotEnoughSpace {
        drive: String,
        needed: u64,
        available: u64,
    },
    /// Decoding the source track stopped at `at` seconds.
    SourceDamaged {
        at: f64,
        codec: String,
        detail: String,
    },
    /// The TrueHD encoder refused the audio (thdenc's message).
    Encoder(String),
    /// mkvmerge couldn't write the new file (its message).
    Mux(String),
    /// The new file isn't what was planned.
    Check(String),
    Cancelled,
}

impl Error {
    pub(crate) fn io(path: &Path, e: std::io::Error) -> Error {
        Error::Io { path: path.to_path_buf(), message: e.to_string() }
    }

    pub(crate) fn tool(program: &Path, e: std::io::Error) -> Error {
        Error::Tool { program: program.display().to_string(), message: e.to_string() }
    }

    /// Whether whatever the job wrote was deleted (true for every error a
    /// running job returns).
    pub fn nothing_saved(&self) -> bool {
        matches!(
            self,
            Error::SourceDamaged { .. } | Error::Encoder(_) | Error::Mux(_) | Error::Check(_) | Error::Cancelled
        )
    }
}

/// `h:mm:ss`, as the mockup writes times.
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).floor() as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// Bytes as Explorer shows them ("41.2 GB").
pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["bytes", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{bytes} bytes")
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::ToolMissing(name) => {
                write!(f, "Can't find {name}. Put it back next to the app or download the app again.")
            }
            Error::Tool { program, message } => write!(f, "Couldn't start {program}: {message}"),
            Error::NotMatroska(p) => write!(f, "{} isn't an MKV file.", p.display()),
            Error::Probe(detail) => write!(f, "Couldn't read the file. {detail}"),
            Error::Io { path, message } => write!(f, "{}: {message}", path.display()),
            Error::Plan(m) => f.write_str(m),
            Error::Unavailable { reason, .. } => write!(f, "{reason}"),
            Error::DestinationExists(p) => write!(f, "{} already exists.", p.display()),
            Error::DestinationIsSource => f.write_str("The destination is the source file. Choose another name."),
            Error::NotEnoughSpace { drive, needed, available } => write!(
                f,
                "Not enough free space on {drive}. The new file needs about {}, and {} is free.",
                size(*needed),
                size(*available)
            ),
            Error::SourceDamaged { at, codec, .. } => write!(
                f,
                "Encoding stopped at {}. The {codec} track is damaged at this point. Nothing was saved.",
                clock(*at)
            ),
            Error::Encoder(m) => write!(f, "{}. Nothing was saved.", capitalized(m)),
            Error::Mux(m) => write!(f, "Couldn't write the new file: {m}. Nothing was saved."),
            Error::Check(m) => write!(f, "{m}. Nothing was saved."),
            Error::Cancelled => f.write_str("Stopped. Nothing was saved."),
        }
    }
}

impl std::error::Error for Error {}

fn capitalized(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(first) => first.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}
