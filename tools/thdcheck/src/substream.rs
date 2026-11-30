//! Substream segments: restart header, block headers, block data, and the
//! decoding that turns them back into the samples the matrices work on.
//!
//! Dolby's public documents stop at the restart header. The block syntax below is
//! the one the open decoders agree on (FFmpeg `libavcodec/mlpdec.c`, and truehdd
//! `truehd/src/structs/` for the 0x31EC variant); this is an independent
//! implementation of that syntax, written for checking rather than playback.

use crate::bits::{BitReader, Eof};
use crate::crc;
use crate::report::{self as r, Rule};

pub const MAX_CH: usize = 16;
/// Matrix inputs: up to 16 channels plus the two noise channels of 0x31EA.
pub const MAX_IN: usize = MAX_CH + 2;
pub const MAX_FRAME: usize = 160;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncWord {
    /// 0x31EA: MLP matrix syntax with two noise channels.
    A,
    /// 0x31EB: per-matrix dither.
    B,
    /// 0x31EC: 16-channel presentation, interpolated matrices.
    C,
}

impl SyncWord {
    pub fn word(self) -> u16 {
        match self {
            SyncWord::A => 0x31EA,
            SyncWord::B => 0x31EB,
            SyncWord::C => 0x31EC,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RestartHeader {
    pub sync: SyncWord,
    pub output_timing: u16,
    pub min_chan: usize,
    pub max_chan: usize,
    pub max_matrix_chan: usize,
    pub noise_shift: u32,
    pub noise_seed: u32,
    pub max_shift: i32,
    pub max_lsbs: u32,
    pub max_bits: u32,
    pub max_bits_repeat: u32,
    pub error_protect: bool,
    pub lossless_check: u8,
    pub hires_output_timing: bool,
    pub reserved: u32,
    /// Output position of each matrix channel.
    pub ch_assign: [usize; MAX_CH],
}

#[derive(Debug, Clone, Copy, Default)]
struct ChanParams {
    fir_order: usize,
    iir_order: usize,
    fir_shift: u32,
    iir_shift: u32,
    fir_coeff: [i32; 8],
    iir_coeff: [i32; 4],
    fir_state: [i32; 8],
    iir_state: [i32; 4],
    huff_offset: i32,
    sign_huff_offset: i32,
    codebook: u32,
    huff_lsbs: u32,
    /// Coding parameters were sent since the last restart header.
    sent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Terminator {
    /// terminatorA + terminatorB (0xD234D234).
    Plain,
    /// terminatorA + zero_samples.
    ZeroSamples(u32),
    /// terminatorA followed by something that is neither.
    BadB(u32),
}

/// What one segment turned out to contain.
#[derive(Debug, Default)]
pub struct Segment {
    pub blocks: usize,
    pub samples: usize,
    pub restart: Option<RestartHeader>,
    /// Block index a restart header appeared in, when not the first.
    pub late_restart: bool,
    pub terminator: Option<Terminator>,
    /// The segment parsed to its end and its samples can be used.
    pub usable: bool,
}

pub type Findings = Vec<(&'static Rule, String)>;

struct Stop;

impl From<Eof> for Stop {
    fn from(_: Eof) -> Self {
        Stop
    }
}

pub struct Substream {
    pub index: usize,
    pub header: Option<RestartHeader>,
    /// False until a restart header was read, and after a segment that could not
    /// be parsed: nothing can be decoded until the next restart.
    pub valid: bool,
    presence: u32,
    blocksize: usize,
    pub num_matrices: usize,
    pub matrix_out: [usize; MAX_CH],
    pub matrix_coeff: [[i32; MAX_IN]; MAX_CH],
    /// Bits of bypassed LSB read per sample for each matrix (0 or 1; up to 3 under 0x31EC).
    pub lsb_bypass_bits: [u32; MAX_CH],
    pub matrix_noise_shift: [u32; MAX_CH],
    c_frac_bits: [u32; MAX_CH],
    c_cf_mask: [u32; MAX_CH],
    c_delta_bits: [u32; MAX_CH],
    pub output_shift: [i32; MAX_CH],
    pub quant_step: [u32; MAX_CH],
    ch: [ChanParams; MAX_CH],
    /// Samples of this segment after the prediction filters; only the
    /// substream's own channels are filled.
    pub samples: Vec<[i32; MAX_CH]>,
    pub bypassed: Vec<[i32; MAX_CH]>,
    pub blockpos: usize,
    /// Running noise generator state of this substream as a presentation top.
    pub noise_seed: u32,
    /// Lossless check accumulator for the presentation this substream completes.
    pub lossless_acc: u32,
    pub lossless_armed: bool,
    pub matrices_seen: u64,
    pub max_blocks: usize,
}

fn huff_tables() -> &'static [[(u8, u8); 512]; 3] {
    use std::sync::OnceLock;
    static T: OnceLock<[[(u8, u8); 512]; 3]> = OnceLock::new();
    T.get_or_init(|| {
        // (code, length) per symbol; symbol 7 is zero. The three MLP codebooks.
        const BOOKS: [&[(u16, u8)]; 3] = [
            &[
                (0x01, 9),
                (0x01, 8),
                (0x01, 7),
                (0x01, 6),
                (0x01, 5),
                (0x01, 4),
                (0x01, 3),
                (0x04, 3),
                (0x05, 3),
                (0x06, 3),
                (0x07, 3),
                (0x03, 3),
                (0x05, 4),
                (0x09, 5),
                (0x11, 6),
                (0x21, 7),
                (0x41, 8),
                (0x81, 9),
            ],
            &[
                (0x01, 9),
                (0x01, 8),
                (0x01, 7),
                (0x01, 6),
                (0x01, 5),
                (0x01, 4),
                (0x01, 3),
                (0x02, 2),
                (0x03, 2),
                (0x03, 3),
                (0x05, 4),
                (0x09, 5),
                (0x11, 6),
                (0x21, 7),
                (0x41, 8),
                (0x81, 9),
            ],
            &[
                (0x01, 9),
                (0x01, 8),
                (0x01, 7),
                (0x01, 6),
                (0x01, 5),
                (0x01, 4),
                (0x01, 3),
                (0x01, 1),
                (0x03, 3),
                (0x05, 4),
                (0x09, 5),
                (0x11, 6),
                (0x21, 7),
                (0x41, 8),
                (0x81, 9),
            ],
        ];
        let mut t = [[(0xFFu8, 0u8); 512]; 3];
        for (b, book) in BOOKS.iter().enumerate() {
            for (sym, &(code, len)) in book.iter().enumerate() {
                let shift = 9 - u32::from(len);
                let base = (code as usize) << shift;
                for i in 0..(1usize << shift) {
                    t[b][base + i] = (sym as u8, len);
                }
            }
        }
        t
    })
}

/// Noise table of the 0x31EB dither generator.
const NOISE_TABLE: [i8; 256] = [
    30, 51, 22, 54, 3, 7, -4, 38, 14, 55, 46, 81, 22, 58, -3, 2, 52, 31, -7, 51, 15, 44, 74, 30, 85, -17, 10, 33, 18,
    80, 28, 62, 10, 32, 23, 69, 72, 26, 35, 17, 73, 60, 8, 56, 2, 6, -2, -5, 51, 4, 11, 50, 66, 76, 21, 44, 33, 47, 1,
    26, 64, 48, 57, 40, 38, 16, -10, -28, 92, 22, -18, 29, -10, 5, -13, 49, 19, 24, 70, 34, 61, 48, 30, 14, -6, 25, 58,
    33, 42, 60, 67, 17, 54, 17, 22, 30, 67, 44, -9, 50, -11, 43, 40, 32, 59, 82, 13, 49, -14, 55, 60, 36, 48, 49, 31,
    47, 15, 12, 4, 65, 1, 23, 29, 39, 45, -2, 84, 69, 0, 72, 37, 57, 27, 41, -15, -16, 35, 31, 14, 61, 24, 0, 27, 24,
    16, 41, 55, 34, 53, 9, 56, 12, 25, 29, 53, 5, 20, -20, -8, 20, 13, 28, -3, 78, 38, 16, 11, 62, 46, 29, 21, 24, 46,
    65, 43, -23, 89, 18, 74, 21, 38, -12, 19, 12, -19, 8, 15, 33, 4, 57, 9, -8, 36, 35, 26, 28, 7, 83, 63, 79, 75, 11,
    3, 87, 37, 47, 34, 40, 39, 19, 20, 42, 27, 34, 39, 77, 13, 42, 59, 64, 45, -1, 32, 37, 45, -5, 53, -6, 7, 36, 50,
    23, 6, 32, 9, -21, 18, 71, 27, 52, -25, 31, 35, 42, -1, 68, 63, 52, 26, 43, 66, 37, 41, 25, 40, 70,
];

impl Substream {
    pub fn new(index: usize) -> Self {
        Self {
            index,
            header: None,
            valid: false,
            presence: 0xFF,
            blocksize: 8,
            num_matrices: 0,
            matrix_out: [0; MAX_CH],
            matrix_coeff: [[0; MAX_IN]; MAX_CH],
            lsb_bypass_bits: [0; MAX_CH],
            matrix_noise_shift: [0; MAX_CH],
            c_frac_bits: [0; MAX_CH],
            c_cf_mask: [0; MAX_CH],
            c_delta_bits: [0; MAX_CH],
            output_shift: [0; MAX_CH],
            quant_step: [0; MAX_CH],
            ch: [ChanParams::default(); MAX_CH],
            samples: vec![[0; MAX_CH]; MAX_FRAME],
            bypassed: vec![[0; MAX_CH]; MAX_FRAME],
            blockpos: 0,
            noise_seed: 0,
            lossless_acc: 0,
            lossless_armed: false,
            matrices_seen: 0,
            max_blocks: 0,
        }
    }

    pub fn sync(&self) -> Option<SyncWord> {
        self.header.as_ref().map(|h| h.sync)
    }

    /// Parse one segment. `seg` is the substream's bytes as delimited by the
    /// directory, parity and CRC included when `crc_present`.
    pub fn parse_segment(
        &mut self,
        seg: &[u8],
        crc_present: bool,
        samples_per_au: usize,
        flags: u32,
        out: &mut Findings,
    ) -> Segment {
        let mut s = Segment::default();
        self.blockpos = 0;
        let body_len = if crc_present { seg.len().saturating_sub(2) } else { seg.len() };
        if crc_present {
            if seg.len() < 2 {
                out.push((r::SEGMENT_LENGTH, "segment too short for its parity and CRC".into()));
                self.valid = false;
                return s;
            }
            let body = &seg[..body_len];
            if seg[body_len] ^ crc::parity(body) != 0xA9 {
                out.push((r::SEGMENT_PARITY, format!("stored {:#04x}", seg[body_len])));
            }
            let c = crc::substream_crc(body);
            if c != seg[body_len + 1] {
                out.push((r::SEGMENT_CRC, format!("stored {:#04x}, calculated {c:#04x}", seg[body_len + 1])));
            }
        }
        let body = &seg[..body_len];
        let mut br = BitReader::new(body);
        match self.parse_blocks(&mut br, body, samples_per_au, flags, &mut s, out) {
            Ok(()) => {}
            Err(Stop) => {
                self.valid = false;
                return s;
            }
        }
        s.samples = self.blockpos;
        self.max_blocks = self.max_blocks.max(s.blocks);

        // Tail: padding to a 16-bit boundary, then an optional end-of-stream marker.
        let ok = (|| -> Result<bool, Eof> {
            let pad = br.align16()?;
            if pad != 0 {
                // Padding is defined as zero bits (pad(0..15), 2018 §3.3.6).
                out.push((r::SEGMENT_LENGTH, format!("non-zero padding bits {pad:#x} after the last block")));
            }
            if br.remaining() >= 32 {
                let a = br.get(18)?;
                if a == 0x348D3 {
                    let t = if br.bit()? {
                        Terminator::ZeroSamples(br.get(13)?)
                    } else {
                        let b = br.get(13)?;
                        if b == 0x1234 {
                            Terminator::Plain
                        } else {
                            Terminator::BadB(b)
                        }
                    };
                    s.terminator = Some(t);
                }
            }
            Ok(br.remaining() == 0)
        })();
        match ok {
            Ok(true) => s.usable = true,
            _ => {
                out.push((
                    r::SEGMENT_LENGTH,
                    format!("blocks end at bit {} of a {}-bit segment", br.pos(), body_len * 8),
                ));
                self.valid = false;
            }
        }
        if s.samples != samples_per_au {
            out.push((r::BLOCK_SIZE, format!("blocks hold {} samples, a frame is {samples_per_au}", s.samples)));
            s.usable = false;
        }
        s
    }

    fn parse_blocks(
        &mut self,
        br: &mut BitReader,
        body: &[u8],
        spa: usize,
        flags: u32,
        s: &mut Segment,
        out: &mut Findings,
    ) -> Result<(), Stop> {
        loop {
            let eof = |out: &mut Findings| {
                out.push((r::BLOCK_SYNTAX, "segment ends inside a block".into()));
                Stop
            };
            if br.bit().map_err(|_| eof(out))? {
                if br.bit().map_err(|_| eof(out))? {
                    if s.blocks != 0 {
                        s.late_restart = true;
                    }
                    let h = self.read_restart_header(br, body, flags, out)?;
                    s.restart = Some(h);
                }
                if !self.valid {
                    return Err(Stop);
                }
                if let Err(Stop) = self.read_decoding_params(br, spa, out) {
                    return Err(Stop);
                }
            }
            if !self.valid {
                return Err(Stop);
            }
            s.blocks += 1;
            let h = self.header.as_ref().unwrap();
            let error_protect = h.error_protect;
            let declared_bits = if error_protect { Some(br.get(16).map_err(|_| eof(out))?) } else { None };
            let start = br.pos();
            self.read_block_data(br, spa, out)?;
            if let Some(d) = declared_bits {
                let actual = br.pos() - start;
                if actual != d as usize {
                    out.push((r::BLOCK_SYNTAX, format!("block_data_bits says {d}, block data is {actual} bits")));
                }
                br.get(8).map_err(|_| eof(out))?;
            }
            if br.bit().map_err(|_| eof(out))? {
                return Ok(());
            }
            if s.blocks > 16 {
                out.push((r::BLOCK_SYNTAX, "more than 16 blocks in one segment".into()));
                return Err(Stop);
            }
        }
    }

    fn read_restart_header(
        &mut self,
        br: &mut BitReader,
        body: &[u8],
        flags: u32,
        out: &mut Findings,
    ) -> Result<RestartHeader, Stop> {
        let res = (|| -> Result<Result<RestartHeader, String>, Eof> {
            let start = br.pos();
            let word = br.get(14)?;
            let sync = match word {
                0x31EA => SyncWord::A,
                0x31EB => SyncWord::B,
                0x31EC => SyncWord::C,
                w => return Ok(Err(format!("restart_sync_word {w:#06x} is not 0x31EA, 0x31EB or 0x31EC"))),
            };
            let output_timing = br.get(16)? as u16;
            let min_chan = br.get(4)? as usize;
            let max_chan = br.get(4)? as usize;
            let max_matrix_chan = br.get(4)? as usize;
            let noise_shift = br.get(4)?;
            let noise_seed = br.get(23)?;
            let max_shift = br.get(4)? as i32;
            let max_lsbs = br.get(5)?;
            let max_bits = br.get(5)?;
            let max_bits_repeat = br.get(5)?;
            let error_protect = br.bit()?;
            let lossless_check = br.get(8)? as u8;
            let tail = br.get(16)?;
            let mut ch_assign = [0usize; MAX_CH];
            for a in ch_assign.iter_mut().take(max_matrix_chan + 1) {
                *a = br.get(6)? as usize;
            }
            let bit_len = br.pos() - start;
            let stored = br.get(8)? as u8;
            if crc::restart_header_crc(body, start, bit_len) != Some(stored) {
                out.push((r::RESTART_CRC, format!("stored {stored:#04x}")));
            }
            Ok(Ok(RestartHeader {
                sync,
                output_timing,
                min_chan,
                max_chan,
                max_matrix_chan,
                noise_shift,
                noise_seed,
                max_shift,
                max_lsbs,
                max_bits,
                max_bits_repeat,
                error_protect,
                lossless_check,
                hires_output_timing: tail & 0x8000 != 0,
                reserved: tail & 0x7FFF,
                ch_assign,
            }))
        })();
        let h = match res {
            Err(Eof) => {
                out.push((r::BLOCK_SYNTAX, "segment ends inside the restart header".into()));
                self.valid = false;
                return Err(Stop);
            }
            Ok(Err(msg)) => {
                out.push((r::RESTART_SYNC, msg));
                self.valid = false;
                return Err(Stop);
            }
            Ok(Ok(h)) => h,
        };

        let mut fatal = false;
        if h.min_chan > h.max_chan {
            out.push((r::RESTART_CHANNELS, format!("min_chan {} is above max_chan {}", h.min_chan, h.max_chan)));
            fatal = true;
        }
        if h.sync == SyncWord::A && h.max_matrix_chan > 13 {
            out.push((
                r::RESTART_CHANNELS,
                format!("max_matrix_chan {} leaves no room for the two noise channels of 0x31EA", h.max_matrix_chan),
            ));
            fatal = true;
        }
        if h.max_bits != h.max_bits_repeat {
            out.push((r::RESTART_MAX_BITS, format!("{} and {}", h.max_bits, h.max_bits_repeat)));
        }
        // Flags bit 13 turns part of this field into heavy DRC data (truehdd).
        if h.reserved != 0 && flags & 0x2000 == 0 {
            out.push((r::RESTART_RESERVED, format!("reserved bits read {:#06x}", h.reserved)));
        }
        if h.error_protect {
            out.push((r::RESTART_ERROR_PROTECT, String::new()));
        }
        let mut seen = 0u64;
        for (i, &a) in h.ch_assign.iter().take(h.max_matrix_chan + 1).enumerate() {
            if a > h.max_matrix_chan {
                out.push((
                    r::RESTART_CH_ASSIGN,
                    format!("ch_assign[{i}] = {a} is above max_matrix_chan {}", h.max_matrix_chan),
                ));
                fatal = true;
            } else if seen >> a & 1 != 0 {
                out.push((r::RESTART_CH_ASSIGN, format!("output position {a} is assigned twice")));
                fatal = true;
            }
            seen |= 1u64 << a;
        }

        // A restart header resets every decoding parameter. The prediction filter
        // state is cleared too: a decoder that starts here has no earlier samples,
        // so a stream that needed them could not be entered at this restart point,
        // and the lossless check would show it.
        self.presence = 0xFF;
        self.blocksize = 8;
        self.num_matrices = 0;
        self.lsb_bypass_bits = [0; MAX_CH];
        self.output_shift = [0; MAX_CH];
        self.quant_step = [0; MAX_CH];
        for c in self.ch.iter_mut() {
            *c = ChanParams { sign_huff_offset: -(1 << 23), huff_lsbs: 24, ..ChanParams::default() };
        }
        self.noise_seed = h.noise_seed;
        self.header = Some(h.clone());
        self.valid = !fatal;
        if fatal {
            return Err(Stop);
        }
        Ok(h)
    }

    fn read_decoding_params(&mut self, br: &mut BitReader, spa: usize, out: &mut Findings) -> Result<(), Stop> {
        let h = self.header.clone().unwrap();
        let res = (|| -> Result<Result<(), (&'static Rule, String)>, Eof> {
            if self.presence & 0x01 != 0 && br.bit()? {
                self.presence = br.get(8)?;
            }
            if self.presence & 0x80 != 0 && br.bit()? {
                self.blocksize = br.get(9)? as usize;
                if self.blocksize < 8 || self.blocksize > spa {
                    return Ok(Err((r::BLOCK_SIZE, format!("block size {} is outside 8 to {spa}", self.blocksize))));
                }
            }
            if self.presence & 0x40 != 0 && br.bit()? {
                if let Err(e) = self.read_matrix_params(br, &h)? {
                    return Ok(Err((r::BLOCK_MATRIX, e)));
                }
            }
            if self.presence & 0x20 != 0 && br.bit()? {
                for ch in 0..=h.max_matrix_chan {
                    let v = br.get_s(4)?;
                    if v < 0 {
                        out.push((r::BLOCK_OUTPUT_SHIFT, format!("output_shift[{ch}] = {v} is negative")));
                        self.output_shift[ch] = 0;
                    } else {
                        if v > h.max_shift {
                            out.push((
                                r::BLOCK_OUTPUT_SHIFT,
                                format!("output_shift[{ch}] = {v} is above max_shift {}", h.max_shift),
                            ));
                        }
                        self.output_shift[ch] = v;
                    }
                }
            }
            if self.presence & 0x10 != 0 && br.bit()? {
                for ch in 0..=h.max_chan {
                    self.quant_step[ch] = br.get(4)?;
                }
            }
            for ch in h.min_chan..=h.max_chan {
                if br.bit()? {
                    if let Err(e) = self.read_channel_params(br, ch, &h, out)? {
                        return Ok(Err(e));
                    }
                }
            }
            Ok(Ok(()))
        })();
        match res {
            Err(Eof) => {
                out.push((r::BLOCK_SYNTAX, "segment ends inside a block header".into()));
                return Err(Stop);
            }
            Ok(Err((rule, msg))) => {
                out.push((rule, msg));
                return Err(Stop);
            }
            Ok(Ok(())) => {}
        }
        let limit = if h.sync == SyncWord::C { 31 } else { 24 };
        for ch in h.min_chan..=h.max_chan {
            let q = self.quant_step[ch];
            let c = &mut self.ch[ch];
            if c.huff_lsbs > limit {
                out.push((r::BLOCK_HUFF_LSBS, format!("huff_lsbs[{ch}] = {} is above {limit}", c.huff_lsbs)));
                return Err(Stop);
            }
            if q > c.huff_lsbs {
                out.push((
                    r::BLOCK_QUANT_STEP,
                    format!("quantiser step {q} of channel {ch} is above huff_lsbs {}", c.huff_lsbs),
                ));
                return Err(Stop);
            }
            let lsb_bits = (c.huff_lsbs - q) as i64;
            let sign_shift = lsb_bits + if c.codebook > 0 { 2 - c.codebook as i64 } else { -1 };
            let mut off = c.huff_offset as i64;
            if c.codebook > 0 {
                off -= 7i64 << lsb_bits;
            }
            if sign_shift >= 0 {
                off -= 1i64 << sign_shift;
            }
            c.sign_huff_offset = off as i32;
        }
        Ok(())
    }

    #[allow(clippy::type_complexity)]
    fn read_matrix_params(&mut self, br: &mut BitReader, h: &RestartHeader) -> Result<Result<(), String>, Eof> {
        self.matrices_seen += 1;
        let mmc = h.max_matrix_chan;
        if h.sync == SyncWord::C {
            // Syntax as documented by truehdd (structs/matrix.rs). Parsed so that
            // the block data can be walked; the 16-channel audio is not decoded.
            if br.bit()? {
                if br.bit()? {
                    self.num_matrices = br.get(4)? as usize + 1;
                    for m in 0..self.num_matrices {
                        let out_ch = br.get(4)? as usize;
                        self.matrix_out[m] = out_ch;
                        self.c_frac_bits[m] = br.get(4)?;
                        br.skip(3)?; // coefficient shift code
                        self.lsb_bypass_bits[m] = br.get(2)?;
                        br.skip(4)?; // dither scale
                        self.c_cf_mask[m] = br.get(mmc as u32 + 1)?;
                        if out_ch > mmc {
                            return Ok(Err(format!("matrix {m} writes channel {out_ch}, above max_matrix_chan {mmc}")));
                        }
                        if self.c_frac_bits[m] > 14 {
                            return Ok(Err(format!("matrix {m} has {} fractional bits (max 14)", self.c_frac_bits[m])));
                        }
                    }
                }
                for m in 0..self.num_matrices {
                    for ch in 0..=mmc {
                        if self.c_cf_mask[m] >> ch & 1 != 0 {
                            br.skip(self.c_frac_bits[m] as usize + 2)?;
                        }
                    }
                }
            }
            if br.bit()? && br.bit()? {
                if br.bit()? {
                    for m in 0..self.num_matrices {
                        self.c_delta_bits[m] = br.get(4)?;
                        br.skip(2)?; // delta precision
                    }
                }
                for m in 0..self.num_matrices {
                    for ch in 0..=mmc {
                        if self.c_delta_bits[m] != 0 && self.c_cf_mask[m] >> ch & 1 != 0 {
                            br.skip(self.c_delta_bits[m] as usize + 1)?;
                        }
                    }
                }
            }
            return Ok(Ok(()));
        }

        let n = br.get(4)? as usize;
        if n > 8 {
            self.num_matrices = 0;
            return Ok(Err(format!("{n} primitive matrices (max 8)")));
        }
        self.num_matrices = n;
        let max_in = mmc + if h.sync == SyncWord::A { 2 } else { 0 };
        for m in 0..n {
            let out_ch = br.get(4)? as usize;
            let frac = br.get(4)?;
            self.lsb_bypass_bits[m] = br.get(1)?;
            if out_ch > mmc {
                self.num_matrices = 0;
                return Ok(Err(format!("matrix {m} writes channel {out_ch}, above max_matrix_chan {mmc}")));
            }
            if frac > 14 {
                self.num_matrices = 0;
                return Ok(Err(format!("matrix {m} has {frac} fractional bits (max 14)")));
            }
            self.matrix_out[m] = out_ch;
            self.matrix_coeff[m] = [0; MAX_IN];
            for ch in 0..=max_in {
                if br.bit()? {
                    self.matrix_coeff[m][ch] = br.get_s(frac + 2)? << (14 - frac);
                }
            }
            self.matrix_noise_shift[m] = if h.sync == SyncWord::B { br.get(4)? } else { 0 };
        }
        Ok(Ok(()))
    }

    #[allow(clippy::type_complexity)]
    fn read_channel_params(
        &mut self,
        br: &mut BitReader,
        ch: usize,
        h: &RestartHeader,
        out: &mut Findings,
    ) -> Result<Result<(), (&'static Rule, String)>, Eof> {
        let presence = self.presence;
        let c = &mut self.ch[ch];
        if presence & 0x08 != 0 && br.bit()? {
            let order = br.get(4)? as usize;
            if order > 8 {
                return Ok(Err((r::BLOCK_FILTER, format!("FIR order {order} on channel {ch} (max 8)"))));
            }
            c.fir_order = order;
            if order > 0 {
                c.fir_shift = br.get(4)?;
                let bits = br.get(5)?;
                let shift = br.get(3)?;
                if !(1..=16).contains(&bits) || bits + shift > 16 {
                    return Ok(Err((
                        r::BLOCK_FILTER,
                        format!("FIR coefficient size {bits} bits + shift {shift} on channel {ch} (1 to 16 bits, sum at most 16)"),
                    )));
                }
                if c.fir_shift < 8 {
                    out.push((r::BLOCK_FILTER, format!("FIR precision {} on channel {ch} is below 8", c.fir_shift)));
                }
                for i in 0..order {
                    c.fir_coeff[i] = br.get_s(bits)? << shift;
                    if c.fir_coeff[i] == -32768 {
                        out.push((r::BLOCK_FILTER, format!("FIR coefficient -32768 on channel {ch}")));
                    }
                }
                if br.bit()? {
                    return Ok(Err((r::BLOCK_FILTER, format!("FIR filter of channel {ch} carries state data"))));
                }
            }
        }
        if presence & 0x04 != 0 && br.bit()? {
            let order = br.get(4)? as usize;
            if order > 4 {
                return Ok(Err((r::BLOCK_FILTER, format!("IIR order {order} on channel {ch} (max 4)"))));
            }
            c.iir_order = order;
            if order > 0 {
                c.iir_shift = br.get(4)?;
                let bits = br.get(5)?;
                let shift = br.get(3)?;
                if !(1..=16).contains(&bits) || bits + shift > 16 {
                    return Ok(Err((
                        r::BLOCK_FILTER,
                        format!("IIR coefficient size {bits} bits + shift {shift} on channel {ch} (1 to 16 bits, sum at most 16)"),
                    )));
                }
                if c.iir_shift < 8 {
                    out.push((r::BLOCK_FILTER, format!("IIR precision {} on channel {ch} is below 8", c.iir_shift)));
                }
                for i in 0..order {
                    c.iir_coeff[i] = br.get_s(bits)? << shift;
                    if c.iir_coeff[i] == -32768 {
                        out.push((r::BLOCK_FILTER, format!("IIR coefficient -32768 on channel {ch}")));
                    }
                }
                if br.bit()? {
                    let sbits = br.get(4)?;
                    let sshift = br.get(4)?;
                    for i in 0..order {
                        let v = if sbits > 0 { i64::from(br.get_s(sbits)?) << sshift } else { 0 };
                        if !(-(1i64 << 23)..(1i64 << 23)).contains(&v) {
                            out.push((r::BLOCK_FILTER, format!("IIR state {v} on channel {ch} does not fit 24 bits")));
                        }
                        c.iir_state[i] = v as i32;
                    }
                }
            }
        }
        if c.fir_order + c.iir_order > 8 {
            return Ok(Err((
                r::BLOCK_FILTER,
                format!("FIR order {} + IIR order {} on channel {ch} (sum at most 8)", c.fir_order, c.iir_order),
            )));
        }
        if c.fir_order > 0 && c.iir_order > 0 && c.fir_shift != c.iir_shift {
            return Ok(Err((
                r::BLOCK_FILTER,
                format!("FIR and IIR precision differ on channel {ch} ({} and {})", c.fir_shift, c.iir_shift),
            )));
        }
        if c.fir_order == 0 && c.iir_order > 0 {
            c.fir_shift = c.iir_shift;
        }
        if presence & 0x02 != 0 && br.bit()? {
            c.huff_offset = br.get_s(15)?;
        }
        c.codebook = br.get(2)?;
        c.huff_lsbs = br.get(5)?;
        c.sent = true;
        let _ = h;
        Ok(Ok(()))
    }

    fn read_block_data(&mut self, br: &mut BitReader, spa: usize, out: &mut Findings) -> Result<(), Stop> {
        let h = self.header.as_ref().unwrap();
        let (min, max) = (h.min_chan, h.max_chan);
        let is_c = h.sync == SyncWord::C;
        if self.blockpos + self.blocksize > spa {
            out.push((
                r::BLOCK_SIZE,
                format!("blocks reach sample {}, a frame is {spa}", self.blockpos + self.blocksize),
            ));
            return Err(Stop);
        }
        for ch in min..=max {
            let c = &self.ch[ch];
            if c.sent && c.huff_lsbs > h.max_lsbs {
                out.push((
                    r::BLOCK_HUFF_LSBS,
                    format!("huff_lsbs[{ch}] = {} exceeds max_lsbs {}", c.huff_lsbs, h.max_lsbs),
                ));
                break;
            }
        }
        let tables = huff_tables();
        let nmat = self.num_matrices;
        let mut range_reported = false;
        for i in 0..self.blocksize {
            let pos = self.blockpos + i;
            let res = (|| -> Result<Result<(), ()>, Eof> {
                let row = &mut self.bypassed[pos];
                for m in 0..nmat {
                    let n = self.lsb_bypass_bits[m];
                    row[m] = if n > 0 { br.get(n)? as i32 } else { 0 };
                }
                let srow = &mut self.samples[pos];
                for ch in min..=max {
                    let c = &self.ch[ch];
                    let q = self.quant_step[ch];
                    let lsb_bits = c.huff_lsbs - q;
                    let mut v: i64 = 0;
                    if c.codebook > 0 {
                        let (sym, len) = tables[c.codebook as usize - 1][br.peek(9) as usize];
                        if len == 0 {
                            return Ok(Err(()));
                        }
                        br.skip(len as usize)?;
                        v = i64::from(sym);
                    }
                    if lsb_bits > 0 {
                        v = (v << lsb_bits) + i64::from(br.get(lsb_bits)?);
                    }
                    v += i64::from(c.sign_huff_offset);
                    v <<= q;
                    if !is_c && !range_reported && !(-(1i64 << 23)..(1i64 << 23)).contains(&v) {
                        range_reported = true;
                        out.push((r::BLOCK_SAMPLE_RANGE, format!("channel {ch} residual {v}")));
                    }
                    srow[ch] = v as i32;
                }
                Ok(Ok(()))
            })();
            match res {
                Err(Eof) => {
                    out.push((r::BLOCK_SYNTAX, "segment ends inside block data".into()));
                    return Err(Stop);
                }
                Ok(Err(())) => {
                    out.push((r::BLOCK_SYNTAX, "invalid Huffman code".into()));
                    return Err(Stop);
                }
                Ok(Ok(())) => {}
            }
        }
        if !is_c {
            for ch in min..=max {
                self.filter_channel(ch);
            }
        }
        self.blockpos += self.blocksize;
        Ok(())
    }

    /// Run the FIR + IIR predictor over the current block of one channel.
    fn filter_channel(&mut self, ch: usize) {
        let c = &mut self.ch[ch];
        let mask: i32 = -(1i32 << self.quant_step[ch]);
        let shift = c.fir_shift;
        for i in self.blockpos..self.blockpos + self.blocksize {
            let residual = self.samples[i][ch];
            let mut accum: i64 = 0;
            for k in 0..c.fir_order {
                accum += i64::from(c.fir_state[k]) * i64::from(c.fir_coeff[k]);
            }
            for k in 0..c.iir_order {
                accum += i64::from(c.iir_state[k]) * i64::from(c.iir_coeff[k]);
            }
            accum >>= shift;
            let result = ((accum + i64::from(residual)) as i32) & mask;
            c.fir_state.copy_within(0..7, 1);
            c.fir_state[0] = result;
            c.iir_state.copy_within(0..3, 1);
            c.iir_state[0] = (i64::from(result) - accum) as i32;
            self.samples[i][ch] = result;
        }
    }

    /// Fill `buf` with the two noise channels of a 0x31EA substream.
    pub fn noise_channels(&mut self, buf: &mut [[i32; MAX_IN]], n: usize) {
        let h = self.header.as_ref().unwrap();
        let mmc = h.max_matrix_chan;
        let mut seed = self.noise_seed;
        for row in buf.iter_mut().take(n) {
            let shr7 = (seed >> 7) as u16;
            row[mmc + 1] = i32::from((seed >> 15) as i8) << h.noise_shift;
            row[mmc + 2] = i32::from(shr7 as i8) << h.noise_shift;
            seed = (seed << 16) ^ u32::from(shr7) ^ (u32::from(shr7) << 5);
        }
        self.noise_seed = seed;
    }

    /// Fill the dither buffer of a 0x31EB substream.
    pub fn noise_buffer(&mut self, noise: &mut [i8]) {
        let mut seed = self.noise_seed;
        for v in noise.iter_mut() {
            let shr15 = (seed >> 15) as u8;
            *v = NOISE_TABLE[shr15 as usize];
            seed = (seed << 8) ^ u32::from(shr15) ^ (u32::from(shr15) << 5);
        }
        self.noise_seed = seed;
    }
}

/// Apply the primitive matrices of `top` to `buf` (rows = samples) in place.
pub fn rematrix(top: &Substream, buf: &mut [[i32; MAX_IN]], n: usize, noise: &[i8]) {
    let h = top.header.as_ref().unwrap();
    let max_in = h.max_matrix_chan + if h.sync == SyncWord::A { 2 } else { 0 };
    let pow2 = noise.len();
    for m in 0..top.num_matrices {
        let dest = top.matrix_out[m];
        let coeff = &top.matrix_coeff[m];
        let mask = i64::from(-(1i32 << top.quant_step[dest]));
        let noise_shift = top.matrix_noise_shift[m];
        let mut index = top.num_matrices - m;
        let index2 = 2 * index + 1;
        for (i, row) in buf.iter_mut().take(n).enumerate() {
            let mut accum: i64 = 0;
            for src in 0..=max_in {
                accum += i64::from(row[src]) * i64::from(coeff[src]);
            }
            if noise_shift != 0 {
                index &= pow2 - 1;
                accum += i64::from(noise[index]) << (noise_shift + 7);
                index += index2;
            }
            row[dest] = (((accum >> 14) & mask) + i64::from(top.bypassed[i][m])) as i32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn huffman_books_are_prefix_free_and_complete_enough() {
        let t = huff_tables();
        // Book 2 (index 2): a single 1 bit is symbol 7, which is zero.
        assert_eq!(t[2][0b100000000], (7, 1));
        // Book 0: 100 is symbol 7.
        assert_eq!(t[0][0b100_000000], (7, 3));
        // Nine zero bits are not a code in any book.
        for b in t.iter() {
            assert_eq!(b[0].1, 0);
        }
        // 000000001 is the deepest negative code in each book.
        for b in t.iter() {
            assert_eq!(b[1], (0, 9));
        }
    }
}
