//! Input PCM: RIFF/RF64 WAVE (PCM or WAVE_FORMAT_EXTENSIBLE) and raw
//! little-endian interleaved PCM.
//!
//! Written from Microsoft's WAVE and WAVE_FORMAT_EXTENSIBLE documentation and
//! EBU Tech 3306 (RF64). Samples are returned as `i32` holding the source
//! value unscaled (a 16-bit sample stays in -32768..=32767).

use std::io::{self, Read};

/// Format of the PCM in an input file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcmFormat {
    pub channels: u16,
    pub sample_rate: u32,
    /// Bits that carry the signal (wValidBitsPerSample when present).
    pub bits: u16,
    /// Bytes per sample in the file (container size).
    pub container_bytes: u16,
    /// WAVE channel mask (0 when the file does not give one).
    pub channel_mask: u32,
}

#[derive(Debug)]
pub enum WavError {
    Io(io::Error),
    Format(String),
}

impl std::fmt::Display for WavError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WavError::Io(e) => write!(f, "{e}"),
            WavError::Format(s) => f.write_str(s),
        }
    }
}

impl From<io::Error> for WavError {
    fn from(e: io::Error) -> Self {
        WavError::Io(e)
    }
}

fn bad<T>(msg: impl Into<String>) -> Result<T, WavError> {
    Err(WavError::Format(msg.into()))
}

const KSDATAFORMAT_SUBTYPE_PCM: [u8; 16] =
    [0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71];

/// Reads a WAVE header up to the start of the sample data. Returns the format
/// and the data length in bytes (`None` when the file does not state it, as
/// in a WAVE written to a pipe).
pub fn read_header<R: Read>(r: &mut R) -> Result<(PcmFormat, Option<u64>), WavError> {
    let mut head = [0u8; 12];
    r.read_exact(&mut head)?;
    let rf64 = match &head[0..4] {
        b"RIFF" => false,
        b"RF64" | b"BW64" => true,
        _ => return bad("not a WAVE file (no RIFF or RF64 header)"),
    };
    if &head[8..12] != b"WAVE" {
        return bad("not a WAVE file (RIFF type is not WAVE)");
    }
    let mut fmt: Option<PcmFormat> = None;
    let mut ds64_data: Option<u64> = None;
    loop {
        let mut ch = [0u8; 8];
        r.read_exact(&mut ch)?;
        let id = [ch[0], ch[1], ch[2], ch[3]];
        let size = u32::from_le_bytes([ch[4], ch[5], ch[6], ch[7]]);
        match &id {
            b"data" => {
                let Some(f) = fmt else { return bad("data chunk before fmt chunk") };
                let len = if rf64 && size == u32::MAX {
                    ds64_data
                } else if size == u32::MAX || size == 0 {
                    // Pipes write 0 or 0xFFFFFFFF; read to the end.
                    None
                } else {
                    Some(size as u64)
                };
                return Ok((f, len));
            }
            _ => {
                let mut body = vec![0u8; size as usize + (size as usize & 1)];
                r.read_exact(&mut body)?;
                match &id {
                    b"fmt " => fmt = Some(parse_fmt(&body[..size as usize])?),
                    b"ds64" if body.len() >= 16 => {
                        ds64_data = Some(u64::from_le_bytes(body[8..16].try_into().unwrap()));
                    }
                    _ => {}
                }
            }
        }
    }
}

fn parse_fmt(b: &[u8]) -> Result<PcmFormat, WavError> {
    if b.len() < 16 {
        return bad("fmt chunk is too short");
    }
    let u16_at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let tag = u16_at(0);
    let channels = u16_at(2);
    let sample_rate = u32_at(4);
    let block_align = u16_at(12);
    let container_bits = u16_at(14);
    let (bits, channel_mask) = match tag {
        1 => (container_bits, 0),
        0xFFFE => {
            if b.len() < 40 {
                return bad("WAVE_FORMAT_EXTENSIBLE fmt chunk is too short");
            }
            if b[24..40] != KSDATAFORMAT_SUBTYPE_PCM {
                return bad("only integer PCM is supported (sub-format is not PCM)");
            }
            let valid = u16_at(18);
            (if valid == 0 { container_bits } else { valid }, u32_at(20))
        }
        3 => return bad("floating-point WAVE is not supported; give integer PCM"),
        t => return bad(format!("unsupported WAVE format tag 0x{t:04x}; give integer PCM")),
    };
    if channels == 0 || sample_rate == 0 {
        return bad("WAVE header has zero channels or a zero sample rate");
    }
    if !matches!(container_bits, 16 | 24 | 32) || container_bits % 8 != 0 {
        return bad(format!("unsupported sample size of {container_bits} bits"));
    }
    if bits == 0 || bits > container_bits {
        return bad(format!("{bits} valid bits in a {container_bits}-bit sample"));
    }
    let container_bytes = container_bits / 8;
    if block_align != container_bytes * channels {
        return bad("WAVE block alignment does not match channels and sample size");
    }
    Ok(PcmFormat { channels, sample_rate, bits, container_bytes, channel_mask })
}

/// Reads up to `max_frames` frames of interleaved samples. Returns fewer at
/// the end of the input; a trailing partial frame is an error.
pub fn read_frames<R: Read>(
    r: &mut R,
    f: &PcmFormat,
    max_frames: usize,
    out: &mut Vec<i32>,
) -> Result<usize, WavError> {
    let frame_bytes = f.container_bytes as usize * f.channels as usize;
    let mut buf = vec![0u8; frame_bytes * max_frames];
    let mut got = 0;
    while got < buf.len() {
        match r.read(&mut buf[got..]) {
            Ok(0) => break,
            Ok(n) => got += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e.into()),
        }
    }
    if got % frame_bytes != 0 {
        return bad("input ends in the middle of a sample frame");
    }
    out.clear();
    let shift = f.container_bytes as u32 * 8 - f.bits as u32;
    for s in buf[..got].chunks_exact(f.container_bytes as usize) {
        let v = match f.container_bytes {
            2 => i16::from_le_bytes([s[0], s[1]]) as i32,
            3 => (i32::from_le_bytes([0, s[0], s[1], s[2]])) >> 8,
            _ => i32::from_le_bytes([s[0], s[1], s[2], s[3]]),
        };
        // Valid bits sit at the top of the container (WAVE_FORMAT_EXTENSIBLE).
        out.push(v >> shift);
    }
    Ok(got / frame_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(tag: u16, ch: u16, bits: u16, valid: u16, data: &[u8]) -> Vec<u8> {
        let ba = ch * bits / 8;
        let mut fmt = Vec::new();
        fmt.extend_from_slice(&tag.to_le_bytes());
        fmt.extend_from_slice(&ch.to_le_bytes());
        fmt.extend_from_slice(&48000u32.to_le_bytes());
        fmt.extend_from_slice(&(48000 * ba as u32).to_le_bytes());
        fmt.extend_from_slice(&ba.to_le_bytes());
        fmt.extend_from_slice(&bits.to_le_bytes());
        if tag == 0xFFFE {
            fmt.extend_from_slice(&22u16.to_le_bytes());
            fmt.extend_from_slice(&valid.to_le_bytes());
            fmt.extend_from_slice(&0x3Fu32.to_le_bytes());
            fmt.extend_from_slice(&KSDATAFORMAT_SUBTYPE_PCM);
        }
        let mut v = b"RIFF\0\0\0\0WAVE".to_vec();
        v.extend_from_slice(b"LIST\x03\0\0\0abc\0"); // odd-sized chunk with pad byte
        v.extend_from_slice(b"fmt ");
        v.extend_from_slice(&(fmt.len() as u32).to_le_bytes());
        v.extend_from_slice(&fmt);
        v.extend_from_slice(b"data");
        v.extend_from_slice(&(data.len() as u32).to_le_bytes());
        v.extend_from_slice(data);
        v
    }

    #[test]
    fn reads_24_bit_extensible() {
        let data = [0xFF, 0xFF, 0x7F, 0x00, 0x00, 0x80, 0x01, 0x00, 0x00, 0xFF, 0xFF, 0xFF];
        let file = wav(0xFFFE, 2, 24, 24, &data);
        let mut r = &file[..];
        let (f, len) = read_header(&mut r).unwrap();
        assert_eq!((f.channels, f.bits, f.container_bytes, f.channel_mask), (2, 24, 3, 0x3F));
        assert_eq!(len, Some(12));
        let mut out = Vec::new();
        assert_eq!(read_frames(&mut r, &f, 10, &mut out).unwrap(), 2);
        assert_eq!(out, vec![8_388_607, -8_388_608, 1, -1]);
    }

    #[test]
    fn reads_16_bit_plain_pcm() {
        let file = wav(1, 1, 16, 0, &[0x00, 0x80, 0xFF, 0x7F]);
        let mut r = &file[..];
        let (f, _) = read_header(&mut r).unwrap();
        let mut out = Vec::new();
        read_frames(&mut r, &f, 10, &mut out).unwrap();
        assert_eq!(out, vec![-32768, 32767]);
    }

    #[test]
    fn valid_bits_below_container_are_shifted_down() {
        // 20 valid bits in a 24-bit container: value 1 is stored as 1 << 4.
        let file = wav(0xFFFE, 1, 24, 20, &[0x10, 0x00, 0x00]);
        let mut r = &file[..];
        let (f, _) = read_header(&mut r).unwrap();
        assert_eq!(f.bits, 20);
        let mut out = Vec::new();
        read_frames(&mut r, &f, 1, &mut out).unwrap();
        assert_eq!(out, vec![1]);
    }

    #[test]
    fn refuses_float_and_partial_frames() {
        let file = wav(3, 1, 32, 0, &[0; 4]);
        assert!(read_header(&mut &file[..]).is_err());
        let file = wav(1, 2, 16, 0, &[0; 3]);
        let mut r = &file[..];
        let (f, _) = read_header(&mut r).unwrap();
        assert!(read_frames(&mut r, &f, 4, &mut Vec::new()).is_err());
    }
}
