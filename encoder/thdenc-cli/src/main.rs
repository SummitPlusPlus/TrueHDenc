//! `thdenc`: WAV or raw PCM in, raw Dolby TrueHD (`.thd`) out.
//!
//! Used by `tests/harness.py` and for Arc test clips. The app links the
//! `thdenc` library directly and does not run this program.

#![forbid(unsafe_code)]

mod wav;

use std::fs::File;
use std::io::{self, BufReader, Read};
use std::process::ExitCode;

use wav::PcmFormat;

const USAGE: &str = "\
Usage: thdenc [OPTIONS] INPUT -o OUTPUT

Encodes PCM to a raw Dolby TrueHD stream. INPUT is a WAV file (PCM or
WAVE_FORMAT_EXTENSIBLE, RIFF or RF64), or raw PCM with --raw. Use - for stdin.

Options:
  -o, --output PATH   Where to write the .thd stream
      --raw           INPUT is raw little-endian interleaved PCM
      --channels N    Channels of raw input
      --rate HZ       Sample rate of raw input
      --bits N        Bits per sample of raw input (16, 24 or 32 container)
  -V, --version       Print the version
  -h, --help          Print this help

Exit status: 0 written, 1 bad arguments or input, 2 encoder error.";

struct Args {
    input: String,
    output: String,
    raw: Option<PcmFormat>,
}

fn parse_args() -> Result<Option<Args>, String> {
    let mut it = std::env::args().skip(1);
    let (mut input, mut output) = (None, None);
    let (mut raw, mut channels, mut rate, mut bits) = (false, None, None, None);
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
            "--channels" => channels = Some(num(&value(&a)?, &a)?),
            "--rate" => rate = Some(num(&value(&a)?, &a)?),
            "--bits" => bits = Some(num(&value(&a)?, &a)?),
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
        Some(PcmFormat { channels: c, sample_rate: r, bits: b, container_bytes: b / 8, channel_mask: 0 })
    } else {
        None
    };
    Ok(Some(Args { input, output, raw }))
}

fn num(s: &str, name: &str) -> Result<u32, String> {
    s.parse().map_err(|_| format!("{name}: not a number: {s}"))
}

fn run(a: &Args) -> Result<(), (u8, String)> {
    let reader: Box<dyn Read> = if a.input == "-" {
        Box::new(io::stdin().lock())
    } else {
        Box::new(File::open(&a.input).map_err(|e| (1, format!("{}: {e}", a.input)))?)
    };
    let mut r = BufReader::with_capacity(1 << 20, reader);
    let fmt = match &a.raw {
        Some(f) => f.clone(),
        None => wav::read_header(&mut r).map_err(|e| (1, format!("{}: {e}", a.input)))?.0,
    };
    // Read the whole input so a broken file is reported as an input error.
    let mut frames = 0u64;
    let mut buf = Vec::new();
    loop {
        let n = wav::read_frames(&mut r, &fmt, 4096, &mut buf).map_err(|e| (1, format!("{}: {e}", a.input)))?;
        if n == 0 {
            break;
        }
        frames += n as u64;
    }
    let _ = (frames, &a.output);
    thdenc::encode_placeholder().map_err(|e| (2, format!("{e} (arrives in step 1 of docs/ENCODER-PLAN.md)")))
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
