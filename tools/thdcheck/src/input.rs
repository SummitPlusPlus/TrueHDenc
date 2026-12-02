//! Getting a raw TrueHD stream out of a file.

use std::path::Path;
use std::process::Command;

/// Read `path`. Raw streams (by extension, or by a major sync in the first
/// access unit) are returned as they are; anything else goes through
/// `ffmpeg -c copy -f truehd`, which keeps every byte of the audio track.
pub fn load(path: &str, ffmpeg: &str, track: usize) -> Result<Vec<u8>, String> {
    let data = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let ext = Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let raw_ext = matches!(ext.as_str(), "thd" | "truehd" | "mlp");
    let looks_raw = data.len() >= 8 && data[4..8] == [0xF8, 0x72, 0x6F, 0xBA];
    if raw_ext || looks_raw {
        return Ok(data);
    }
    drop(data);
    let out = Command::new(ffmpeg)
        .args([
            "-v",
            "fatal",
            "-nostdin",
            "-i",
            path,
            "-map",
            &format!("0:a:{track}"),
            "-c",
            "copy",
            "-f",
            "truehd",
            "-",
        ])
        .output()
        .map_err(|e| format!("cannot run {ffmpeg}: {e}"))?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err(format!(
            "{path}: ffmpeg could not extract a TrueHD track ({})",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(out.stdout)
}

/// The ffmpeg to use when none is named: `$FFMPEG`, else `ffmpeg` on the path.
pub fn default_ffmpeg() -> String {
    std::env::var("FFMPEG").unwrap_or_else(|_| "ffmpeg".to_string())
}
