use std::process::ExitCode;

use thdcheck::input::{default_ffmpeg, load};
use thdcheck::report::{Severity, ALL_RULES};
use thdcheck::{check, Options};

const USAGE: &str = "\
thdcheck: strict conformance checker for Dolby TrueHD streams

Usage: thdcheck [options] FILE...

FILE is a raw TrueHD stream (.thd, .truehd, .mlp) or any container FFmpeg can
read (.mkv, .mka, .m2ts ...); the first audio track is then extracted with
`ffmpeg -c copy -f truehd`.

Options:
  --json             print the report as JSON
  --examples N       examples shown per rule (default 3)
  --track N          audio track to extract from a container (default 0)
  --ffmpeg PATH      ffmpeg to use for containers (default: $FFMPEG or ffmpeg)
  --rules            list every rule with its severity and source, then exit
  -h, --help         this text

Exit status: 0 pass, 1 warnings only, 2 errors, 3 could not read the input.
";

fn main() -> ExitCode {
    let mut files = Vec::new();
    let mut json = false;
    let mut opts = Options::default();
    let mut ffmpeg = default_ffmpeg();
    let mut track = 0usize;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "--json" => json = true,
            "--rules" => {
                for sev in [Severity::Error, Severity::Warning, Severity::Info] {
                    for rule in ALL_RULES.iter().filter(|r| r.severity == sev) {
                        println!(
                            "{:<8} {:<32} {}\n{:41} [{}, {}]",
                            rule.severity.name(),
                            rule.id,
                            rule.title,
                            "",
                            rule.basis.name(),
                            rule.reference
                        );
                    }
                }
                return ExitCode::SUCCESS;
            }
            "--examples" | "--track" | "--ffmpeg" => {
                let Some(v) = args.next() else {
                    eprintln!("{a} needs a value");
                    return ExitCode::from(3);
                };
                match a.as_str() {
                    "--ffmpeg" => ffmpeg = v,
                    _ => {
                        let Ok(n) = v.parse::<usize>() else {
                            eprintln!("{a}: {v} is not a number");
                            return ExitCode::from(3);
                        };
                        if a == "--track" {
                            track = n;
                        } else {
                            opts.max_examples = n;
                        }
                    }
                }
            }
            s if s.starts_with('-') && s.len() > 1 => {
                eprintln!("unknown option {s}\n\n{USAGE}");
                return ExitCode::from(3);
            }
            _ => files.push(a),
        }
    }
    if files.is_empty() {
        eprint!("{USAGE}");
        return ExitCode::from(3);
    }
    let mut worst = 0u8;
    let mut json_parts = Vec::new();
    for (i, f) in files.iter().enumerate() {
        let data = match load(f, &ffmpeg, track) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("{e}");
                worst = worst.max(3);
                continue;
            }
        };
        let rep = check(&data, &opts);
        worst = worst.max(rep.verdict().exit_code() as u8);
        if json {
            json_parts.push(rep.to_json(f));
        } else {
            if i > 0 {
                println!();
            }
            print!("{}", rep.to_text(f));
        }
    }
    if json {
        if json_parts.len() == 1 {
            print!("{}", json_parts[0]);
        } else {
            println!("[");
            for (i, p) in json_parts.iter().enumerate() {
                print!("{}{}", p.trim_end(), if i + 1 < json_parts.len() { ",\n" } else { "\n" });
            }
            println!("]");
        }
    }
    ExitCode::from(worst)
}
