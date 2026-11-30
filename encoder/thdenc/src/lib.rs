//! `thdenc`: a Dolby TrueHD (MLP FBA) encoder, written clean-room in Rust.
//!
//! This is the empty skeleton from step 0 of `docs/ENCODER-PLAN.md`. The
//! library interface (configuration, `write`, `finish`, progress and cancel)
//! is fixed in step 1, together with the first bitstream writer.
//!
//! Sources every module may be written from, and the ones it may only be
//! tested against, are listed in `encoder/PROVENANCE.md`.

#![forbid(unsafe_code)]

/// Version of this crate, as written by the command-line program.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Errors the encoder can return.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The encoder does not write streams yet (step 0 skeleton).
    NotImplemented,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotImplemented => f.write_str("encoding is not implemented yet"),
        }
    }
}

impl std::error::Error for Error {}

/// Placeholder for the encoder entry point. Always returns
/// [`Error::NotImplemented`] until step 1 replaces it with the real interface.
pub fn encode_placeholder() -> Result<(), Error> {
    Err(Error::NotImplemented)
}

#[cfg(test)]
mod tests {
    #[test]
    fn skeleton_reports_not_implemented() {
        assert_eq!(super::encode_placeholder(), Err(super::Error::NotImplemented));
    }
}
