//! `thdenc`: WAV or raw PCM in, raw Dolby TrueHD (`.thd`) out.
//!
//! Used by `tests/harness.py` and for Arc test clips. The app links the
//! `thdenc` library directly and does not run this program.

#![forbid(unsafe_code)]

mod wav;

use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read};
use std::process::ExitCode;

use thdenc::{Config, Encoder, Layout};
use wav::PcmFormat;

const USAGE: &str = "\
Usage: thdenc [OPTIONS] INPUT -o OUTPUT

Encodes PCM to a raw Dolby TrueHD stream. INPUT is a WAV file (PCM or
WAVE_FORMAT_EXTENSIBLE, RIFF or RF64), or raw PCM with --raw. Use - for stdin.
Mono, stereo, 2.1, 3.0, 3.1, 4.0 (L R C Cs), 4.1, quad, quad + LFE, 5.0, 5.1,
6.0, 6.1, 7.0 and 7.1, found from the WAVE channel mask (the surround pair may
be the side or the back pair); without a mask, 1, 2, 6 and 8 channels are
mono, stereo, 5.1 and 7.1. 16 to 24 bits, 44.1 to 192 kHz (more than six
channels up to 96 kHz). Every layout of three channels or more also carries a
stereo downmix for 2-channel decoders, and one of seven or eight channels (and
4.0 and 4.1) a downmix for 6-channel decoders.

Options:
  -o, --output PATH   Where to write the .thd stream
      --raw           INPUT is raw little-endian interleaved PCM
      --channels N    Channels of raw input
      --rate HZ       Sample rate of raw input
      --bits N        Bits per sample of raw input (16, 24 or 32 container)
      --mask MASK     WAVE channel mask of raw input, such as 0x70f for 6.1
                      (needed for layouts other than 1, 2, 6 and 8 channels)
      --threads N     Threads to encode with (default: one per core, at
                      most 16). The stream is the same for any number.
      --max-delay MS  Longest time an access unit waits in the decoder's
                      buffer, 1 to 75 ms (default 75). Less raises the
                      peak data rate (for Arc test clips)
      --no-iir        Predict with FIR filters only (for size comparisons)
      --no-decorrelation
                      Do not predict channels from each other (for size
                      comparisons)
  -V, --version       Print the version
  -h, --help          Print this help

Exit status: 0 written, 1 bad arguments or input, 2 encoder error.";

struct Args {
    input: String,
    output: String,
    raw: Option<PcmFormat>,
    iir: bool,
    decorrelation: bool,
    threads: Option<usize>,
    max_delay_ms: Option<u32>,
}

fn parse_args() -> Result<Option<Args>, String> {
    let mut it = std::env::args().skip(1);
    let (mut input, mut output) = (None, None);
    let (mut raw, mut channels, mut rate, mut bits, mut iir) = (false, None, None, None, true);
    let mut mask = 0u32;
    let (mut decorrelation, mut threads, mut max_delay_ms) = (true, None, None);
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match a.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("thdenc {}", thdenc::VERSION);
                return Ok(None);
            }
            "-o" | "--output" => output = Some(value(&a)?),
            "--raw" => raw = true,
            "--no-iir" => iir = false,
            "--no-decorrelation" => decorrelation = false,
            "--threads" => match num(&value(&a)?, &a)? {
                0 => return Err("--threads needs at least 1".into()),
                n => threads = Some(n as usize),
            },
            "--max-delay" => match num(&value(&a)?, &a)? {
                ms @ 1..=75 => max_delay_ms = Some(ms),
                _ => return Err("--max-delay must be 1 to 75 (ms)".into()),
            },
            "--channels" => channels = Some(num(&value(&a)?, &a)?),
            "--rate" => rate = Some(num(&value(&a)?, &a)?),
            "--bits" => bits = Some(num(&value(&a)?, &a)?),
            "--mask" => {
                let v = value(&a)?;
                let parsed = match v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
                    Some(hex) => u32::from_str_radix(hex, 16),
                    None => v.parse(),
                };
                mask = parsed.map_err(|_| format!("--mask: not a number: {v}"))?;
            }
            s if s.starts_with('-') && s != "-" => return Err(format!("unknown option {s}")),
            _ if input.is_none() => input = Some(a),
            _ => return Err(format!("unexpected argument {a}")),
        }
    }
    let input = input.ok_or("no INPUT given")?;
    let output = output.ok_or("no OUTPUT given (-o)")?;
    let raw = if raw {
        let (Some(c), Some(r), Some(b)) = (channels, rate, bits) else {
            return Err("--raw needs --channels, --rate and --bits".into());
        };
        let c = u16::try_from(c).map_err(|_| "--channels is out of range")?;
        let b = u16::try_from(b).map_err(|_| "--bits is out of range")?;
        if c == 0 || r == 0 || !matches!(b, 16 | 24 | 32) {
            return Err("--raw needs channels > 0, a rate > 0 and 16, 24 or 32 bits".into());
        }
        Some(PcmFormat { channels: c, sample_rate: r, bits: b, container_bytes: b / 8, channel_mask: mask })
    } else {
        None
    };
    Ok(Some(Args { input, output, raw, iir, decorrelation, threads, max_delay_ms }))
}

fn num(s: &str, name: &str) -> Result<u32, String> {
    s.parse().map_err(|_| format!("{name}: not a number: {s}"))
}

/// The layout of a WAV file with `channels` channels and the given channel
/// mask (0 = not stated), and the order in which to hand its channels to the
/// encoder where that is not the file's.
fn layout_of(channels: u16, mask: u32) -> Result<(Layout, Option<Vec<usize>>), String> {
    // FFmpeg's "hexagonal" (FL FR FC BL BR BC) and "6.1(back)" (FL FR FC LFE
    // BL BR BC): the back pair is TrueHD's surround pair, as for 5.1 with
    // the back pair, but here it comes before the back centre.
    const HEXAGONAL: u32 = 0x137;
    const SIX_ONE_BACK: u32 = 0x13F;
    let (layout, order) = match (channels, mask) {
        (1, 0) => (Layout::Mono, None),
        (2, 0) => (Layout::Stereo, None),
        (6, 0) => (Layout::Surround51, None),
        (8, 0) => (Layout::Surround71, None),
        (_, 0) => {
            return Err(format!(
                "{channels} channels without a channel mask: the layout is not known (give a \
                 WAVE_FORMAT_EXTENSIBLE file)"
            ))
        }
        (_, HEXAGONAL) => (Layout::Surround60, Some(vec![0, 1, 2, 5, 3, 4])),
        (_, SIX_ONE_BACK) => (Layout::Surround61, Some(vec![0, 1, 2, 3, 6, 4, 5])),
        (_, mask) => (Layout::from_channel_mask(mask).map_err(|e| e.to_string())?, None),
    };
    if layout.channels() != usize::from(channels) {
        return Err(format!("{channels} channels do not match channel mask {mask:#x}"));
    }
    Ok((layout, order))
}

fn run(a: &Args) -> Result<(), (u8, String)> {
    let input_error = |e: &dyn std::fmt::Display| (1, format!("{}: {e}", a.input));
    let reader: Box<dyn Read> = if a.input == "-" {
        Box::new(io::stdin().lock())
    } else {
        Box::new(File::open(&a.input).map_err(|e| input_error(&e))?)
    };
    let mut r = BufReader::with_capacity(1 << 20, reader);
    let (fmt, data_bytes) = match &a.raw {
        Some(f) => (f.clone(), None),
        None => wav::read_header(&mut r).map_err(|e| input_error(&e))?,
    };
    // Sample data ends where the header says, not at the end of the file: a
    // pad byte or further chunks may follow.
    let mut r: Box<dyn Read> = match data_bytes {
        Some(n) => Box::new(r.take(n)),
        None => Box::new(r),
    };
    let (layout, order) = layout_of(fmt.channels, fmt.channel_mask).map_err(|e| (2, e))?;
    let bits = u8::try_from(fmt.bits).unwrap_or(u8::MAX);
    let mut config = Config::new(layout, fmt.sample_rate, bits);
    config.iir_prediction = a.iir;
    config.decorrelation = a.decorrelation;
    if let Some(ms) = a.max_delay_ms {
        config.max_fifo_delay_ms = ms;
    }
    if let Some(threads) = a.threads {
        config.threads = threads;
    }
    config.total_frames = data_bytes.map(|b| b / (u64::from(fmt.container_bytes) * u64::from(fmt.channels)));

    let output_error = |e: &dyn std::fmt::Display| (2, format!("{}: {e}", a.output));
    // Refuse the configuration before the output file is touched.
    Encoder::new(config.clone(), io::Cursor::new(Vec::new())).map_err(|e| (2, e.to_string()))?;
    let file = File::create(&a.output).map_err(|e| output_error(&e))?;
    let result = (|| {
        let mut enc = Encoder::new(config, BufWriter::with_capacity(1 << 20, file)).map_err(|e| (2, e.to_string()))?;
        let mut buf = Vec::new();
        loop {
            let n = wav::read_frames(&mut r, &fmt, 4096, &mut buf).map_err(|e| input_error(&e))?;
            if n == 0 {
                break;
            }
            if let Some(order) = &order {
                let mut frame = vec![0; order.len()];
                for f in buf.chunks_exact_mut(order.len()) {
                    for (o, &c) in frame.iter_mut().zip(order) {
                        *o = f[c];
                    }
                    f.copy_from_slice(&frame);
                }
            }
            enc.write(&buf).map_err(|e| (2, e.to_string()))?;
        }
        enc.finish().map_err(|e| (2, e.to_string()))
    })();
    if result.is_err() {
        // Whatever was written is not a complete stream.
        let _ = std::fs::remove_file(&a.output);
    }
    result.map(|_| ())
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(Some(a)) => a,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("thdenc: {e}\n\n{USAGE}");
            return ExitCode::from(1);
        }
    };
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, msg)) => {
            eprintln!("thdenc: {msg}");
            ExitCode::from(code)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_masks_and_counts_give_layouts() {
        assert_eq!(layout_of(1, 0).unwrap(), (Layout::Mono, None));
        assert_eq!(layout_of(8, 0).unwrap(), (Layout::Surround71, None));
        assert_eq!(layout_of(7, 0x70F).unwrap(), (Layout::Surround61, None));
        assert_eq!(layout_of(5, 0x37).unwrap(), (Layout::Surround50, None));
        // Back pair before back centre: handed to the encoder as side pair
        // after it.
        assert_eq!(layout_of(6, 0x137).unwrap(), (Layout::Surround60, Some(vec![0, 1, 2, 5, 3, 4])));
        assert_eq!(layout_of(7, 0x13F).unwrap(), (Layout::Surround61, Some(vec![0, 1, 2, 3, 6, 4, 5])));
        assert!(layout_of(3, 0).unwrap_err().contains("without a channel mask"));
        assert!(layout_of(6, 0x3F | 0x100).unwrap_err().contains("do not match"));
        assert!(layout_of(8, 0x6CF)
            .unwrap_err()
            .starts_with("channel layout FL+FR+FC+LFE+FLC+FRC+SL+SR is not supported"));
    }
}
