//! Test command line for the conversion engine: everything the app does to
//! one file, without a window.
//!
//! ```text
//! dts2truehd-cli probe Movie.mkv
//! dts2truehd-cli convert Movie.mkv --add 1:truehd [--add 1:eac3] [--replace 1] [--default 1:truehd]
//!                [--output "Movie (DTS2TrueHD).mkv"] [--name 1:truehd="TrueHD 7.1"]
//!                [--quick-check] [--check-copies] [--threads N] [--log job.log]
//! dts2truehd-cli tools
//! ```
//!
//! Track numbers are mkvmerge's track IDs, as `probe` lists them.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use app_core::{
    clock, offer, probe, run, size, CancelToken, DefaultAudio, Event, Options, Plan, Stage, Target, Tools, TrackKind,
};

const USAGE: &str = "\
usage:
  dts2truehd-cli probe FILE
  dts2truehd-cli convert FILE --add ID:truehd|eac3|ac3|flac [--add ...] [options]
  dts2truehd-cli tools

convert options:
  --output PATH          destination (default: \"<name> (DTS2TrueHD).mkv\" next to the source)
  --replace ID           leave source track ID out of the new file (it needs a new track)
  --name ID:TARGET=NAME  track name of a new track (default: \"TrueHD 7.1\", \"E-AC-3 5.1\")
  --default ID[:TARGET]  make this audio track the default (a source track, or its new copy)
  --quick-check          skip decoding the new tracks again (the full check is on by default;
                         tracks that replace their source are always checked)
  --check-copies         also compare every copied track packet by packet, chapters, attachments, tags
  --threads N            encoder threads (default: one per core)
  --log PATH             write the job's log here
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match real_main(&args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("dts2truehd-cli: {e}");
            ExitCode::from(2)
        }
    }
}

fn target(s: &str) -> Result<Target, String> {
    match s.to_ascii_lowercase().as_str() {
        "truehd" | "thd" => Ok(Target::TrueHd),
        "flac" => Ok(Target::Flac),
        "eac3" | "e-ac-3" | "ddp" => Ok(Target::Eac3),
        "ac3" | "ac-3" | "dd" => Ok(Target::Ac3),
        _ => Err(format!("unknown target {s:?} (truehd, eac3, ac3 or flac)")),
    }
}

fn id_target(s: &str) -> Result<(u32, Option<Target>), String> {
    let (id, t) = match s.split_once(':') {
        Some((id, t)) => (id, Some(target(t)?)),
        None => (s, None),
    };
    Ok((id.parse().map_err(|_| format!("not a track ID: {id}"))?, t))
}

fn real_main(args: &[String]) -> Result<ExitCode, String> {
    let Some(cmd) = args.first() else {
        eprint!("{USAGE}");
        return Ok(ExitCode::from(2));
    };
    if matches!(cmd.as_str(), "-h" | "--help" | "help") {
        print!("{USAGE}");
        return Ok(ExitCode::SUCCESS);
    }
    let tools = Tools::find().map_err(|e| e.to_string())?;
    match cmd.as_str() {
        "tools" => {
            println!(
                "ffmpeg:   {}\nffprobe:  {}\nmkvmerge: {}",
                tools.ffmpeg.display(),
                tools.ffprobe.display(),
                tools.mkvmerge.display()
            );
            println!("{}", tools.versions());
            Ok(ExitCode::SUCCESS)
        }
        "probe" => {
            let file = args.get(1).ok_or(USAGE)?;
            let info = probe(&tools, file.as_ref()).map_err(|e| e.to_string())?;
            print_info(&info);
            Ok(ExitCode::SUCCESS)
        }
        "convert" => convert(&tools, &args[1..]),
        _ => Err(format!("unknown command {cmd:?}\n{USAGE}")),
    }
}

fn print_info(info: &app_core::MediaInfo) {
    println!("{}", info.path.display());
    println!(
        "  {} · {} · {} chapters · {} attachments",
        info.duration.map(clock).unwrap_or_else(|| "?".into()),
        size(info.file_size),
        info.chapters,
        info.attachments
    );
    for t in &info.tracks {
        let lang = t.language_ietf.clone().unwrap_or_else(|| t.language.clone());
        let mut flags = Vec::new();
        if t.default {
            flags.push("default");
        }
        if t.forced {
            flags.push("forced");
        }
        if t.flags.original {
            flags.push("original");
        }
        if t.flags.commentary {
            flags.push("commentary");
        }
        if t.flags.hearing_impaired {
            flags.push("hearing impaired");
        }
        let kind = match t.kind {
            TrackKind::Video => "video",
            TrackKind::Audio => "audio",
            TrackKind::Subtitles => "subtitles",
            TrackKind::Other => "other",
        };
        let detail = t
            .audio
            .as_ref()
            .map(|a| {
                format!(
                    " · {} {} · {} Hz · {}",
                    a.source.name(),
                    a.layout.description,
                    a.sample_rate,
                    a.bit_depth.map(|b| format!("{b}-bit")).unwrap_or_else(|| a.sample_fmt.clone())
                )
            })
            .unwrap_or_default();
        println!(
            "  {:>2} {kind:<9} {}{detail} · {lang}{}{}",
            t.id,
            t.codec,
            t.name.as_ref().map(|n| format!(" · \"{n}\"")).unwrap_or_default(),
            if flags.is_empty() { String::new() } else { format!(" · {}", flags.join(", ")) }
        );
        if let Some(o) = offer(t) {
            for (k, f) in o.formats.iter().enumerate() {
                let mark = if k == 0 { " (Recommended)" } else { "" };
                println!("       {}{mark}: {} · {}", f.label(), f.detail(), f.tip);
            }
            if let Some(why) = o.reason() {
                println!("       nothing to add: {why}");
            }
        }
    }
}

fn convert(tools: &Tools, args: &[String]) -> Result<ExitCode, String> {
    let mut file = None;
    let mut output = None;
    let mut adds = Vec::new();
    let mut names = Vec::new();
    let mut default = None;
    let mut left_out = Vec::new();
    let mut options = Options::default();
    let mut log_file = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--add" => {
                let (id, t) = id_target(&val()?)?;
                adds.push((id, t.ok_or("--add needs ID:truehd or ID:flac")?));
            }
            "--name" => {
                let v = val()?;
                let (k, name) = v.split_once('=').ok_or("--name needs ID:TARGET=NAME")?;
                let (id, t) = id_target(k)?;
                names.push((id, t.ok_or("--name needs ID:TARGET=NAME")?, name.to_string()));
            }
            "--default" => default = Some(id_target(&val()?)?),
            "--replace" => left_out.push(val()?.parse::<u32>().map_err(|_| "--replace needs a track ID")?),
            "--output" | "-o" => output = Some(PathBuf::from(val()?)),
            "--quick-check" => options.full_check = false,
            "--check-copies" => options.check_copies = true,
            "--threads" => options.threads = Some(val()?.parse().map_err(|_| "--threads needs a number")?),
            "--log" => log_file = Some(PathBuf::from(val()?)),
            s if s.starts_with('-') => return Err(format!("unknown option {s}")),
            s => file = Some(PathBuf::from(s)),
        }
    }
    let file = file.ok_or("convert needs a FILE")?;
    let info = probe(tools, &file).map_err(|e| e.to_string())?;
    let mut plan = Plan::new(&info);
    if let Some(o) = output {
        plan.destination = o;
    }
    for (id, t) in adds {
        plan.add(&info, id, t).map_err(|e| format!("track {id}, {t}: {e}"))?;
    }
    for (id, t, name) in names {
        let n = plan
            .new_tracks
            .iter_mut()
            .find(|n| n.source == id && n.target == t)
            .ok_or_else(|| format!("--name: no new {t} track from track {id}"))?;
        n.name = name;
    }
    plan.left_out = left_out;
    plan.default_audio = match default {
        None => DefaultAudio::Unchanged,
        Some((id, None)) => DefaultAudio::Source(id),
        Some((id, Some(t))) => DefaultAudio::New(
            plan.new_tracks
                .iter()
                .position(|n| n.source == id && n.target == t)
                .ok_or_else(|| format!("--default: no new {t} track from track {id}"))?,
        ),
    };

    let cancel = CancelToken::new();
    let mut last_line = String::new();
    let mut on_event = |e: Event| match e {
        Event::Stage(_, text) => {
            eprintln!("\r{:<70}\r{text}", "");
        }
        Event::Progress(p) => {
            let stage = match p.stage {
                Stage::Encoding => "encoding",
                Stage::Writing => "writing",
                Stage::Checking => "checking",
            };
            let line = format!(
                "  {:>3.0}% {stage}{}{}",
                p.fraction * 100.0,
                p.speed.map(|s| format!(" · {s:.1}×")).unwrap_or_default(),
                p.remaining.map(|r| format!(" · {} remaining", clock(r.as_secs_f64()))).unwrap_or_default()
            );
            if line != last_line {
                eprint!("\r{line:<70}");
                let _ = std::io::stderr().flush();
                last_line = line;
            }
        }
        Event::Log(_) => {}
    };
    let result = run(tools, &info, &plan, &options, &cancel, &mut on_event);
    eprintln!();
    let log = match &result {
        Ok(r) => &r.log,
        Err(f) => &f.log,
    };
    if let Some(path) = log_file {
        std::fs::write(&path, log).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    match result {
        Ok(report) => {
            println!("{}", report.destination.display());
            for n in &report.new_tracks {
                println!(
                    "  track {}: {} \"{}\" from track {}, {} frames, MD5 {}{}",
                    n.id,
                    n.target,
                    n.name,
                    n.source,
                    n.frames,
                    n.md5,
                    match (&n.sound, n.bit_exact) {
                        (_, true) => ", bit for bit".to_string(),
                        (Some(s), _) => format!(
                            ", sounds like the source (worst second {})",
                            s.worst_db.map_or("-".into(), |w| format!("{w:.1} dB"))
                        ),
                        _ => String::new(),
                    }
                );
            }
            if let Some(c) = report.copies_checked {
                println!("  {c} copied tracks checked packet by packet");
            }
            println!("  {}", clock(report.elapsed.as_secs_f64()));
            Ok(ExitCode::SUCCESS)
        }
        Err(f) => {
            eprintln!("{}", f.error);
            Ok(ExitCode::from(1))
        }
    }
}
