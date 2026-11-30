//! thdcheck: strict conformance checker for Dolby TrueHD (MLP, FBA syntax)
//! elementary streams. See README.md for the rule list and where each rule
//! comes from.

// Index loops mirror the channel and matrix indices of the bitstream syntax.
#![allow(clippy::needless_range_loop)]

pub mod bits;
pub mod check;
pub mod crc;
pub mod hires;
pub mod input;
pub mod layout;
pub mod md5;
pub mod report;
pub mod stream;
pub mod substream;
pub mod timing;

pub use check::{check, Options};
pub use report::{Report, Severity, Verdict};
