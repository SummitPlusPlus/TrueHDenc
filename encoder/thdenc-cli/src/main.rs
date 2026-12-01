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
Mono, stereo, 5.1 (L R C LFE Ls Rs) and 7.1 (L R C LFE Lb Rb Ls Rs, the order
of a WAVE file), 16 to 24 bits, 44.1 to 192 kHz (7.1 up to 96 kHz). A 5.1
stream also carries a stereo downmix for 2-channel decoders, a 7.1 stream a
5.1 and a stereo downmix. More layouts are on the way.

Options:
  -o, --output PATH   Where to write the .thd stream
      --raw           INPUT is raw little-endian interleaved PCM
      --channels N    Channels of raw input
      --rate HZ       Sample rate of raw input
      --bits N        Bits per sample of raw input (16, 24 or 32 container)
      --threads N     Threads to encode with (default: one per core, at
                      most 16). The stream is the same for any number.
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
}

fn parse_args() -> Result<Option<Args>, String> {
    let mut it = std::env::args().skip(1);
    let (mut input, mut output) = (None, None);
    let (mut raw, mut channels, mut rate, mut bits, mut iir) = (false, None, None, None, true);
    let (mut decorrelation, mut threads) = (true, None);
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
    Ok(Some(Args { input, output, raw, iir, decorrelation, threads }))
}

fn num(s: &str, name: &str) -> Result<u32, String> {
    s.parse().map_err(|_| format!("{name}: not a number: {s}"))
}

/// The layout of a WAV file with `channels` channels and the given channel
/// mask (0 = not stated), if the encoder can write it yet.
fn layout_of(channels: u16, mask: u32) -> Result<Layout, String> {
    const FL_FR: u32 = 0x3;
    const FC: u32 = 0x4;
    // FL FR FC LFE with the back pair, or with the side pair. Both are 5.1 and
    // both put the surrounds last; TrueHD has one surround pair for either.
    const FIVE_ONE_BACK: u32 = 0x3F;
    const FIVE_ONE_SIDE: u32 = 0x60F;
    // FL FR FC LFE BL BR SL SR: the back pair comes before the side pair.
    const SEVEN_ONE: u32 = 0x63F;
    match (channels, mask) {
        (1, 0 | FC) => Ok(Layout::Mono),
        (2, 0 | FL_FR) => Ok(Layout::Stereo),
        (6, 0 | FIVE_ONE_BACK | FIVE_ONE_SIDE) => Ok(Layout::Surround51),
        (8, 0 | SEVEN_ONE) => Ok(Layout::Surround71),
        (1 | 2 | 6 | 8, _) => Err(format!("{channels} channels with channel mask {mask:#x} are not supported yet")),
        _ => Err(format!("{channels} channels are not supported yet (mono, stereo, 5.1 and 7.1 only)")),
    }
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
    let layout = layout_of(fmt.channels, fmt.channel_mask).map_err(|e| (2, e))?;
    let bits = u8::try_from(fmt.bits).unwrap_or(u8::MAX);
    let mut config = Config::new(layout, fmt.sample_rate, bits);
    config.iir_prediction = a.iir;
    config.decorrelation = a.decorrelation;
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
