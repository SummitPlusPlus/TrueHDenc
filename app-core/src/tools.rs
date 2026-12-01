//! Where the bundled programs are.

use std::path::{Path, PathBuf};

use crate::process::{command, output, CancelToken};
use crate::Error;

/// The three programs the engine runs.
#[derive(Debug, Clone)]
pub struct Tools {
    /// Decodes the source track and the new tracks (for the check).
    pub ffmpeg: PathBuf,
    /// Reads codec details: profile, channel layout, bit depth.
    pub ffprobe: PathBuf,
    /// Writes the new file and reads track properties (language tags, flags).
    pub mkvmerge: PathBuf,
}

impl Tools {
    /// Finds each program: the environment variable `DTS2TRUEHD_FFMPEG`
    /// (`_FFPROBE`, `_MKVMERGE`) if set, else next to the running program,
    /// else in a `tools` folder next to it, else on the `PATH`.
    pub fn find() -> Result<Tools, Error> {
        let dirs = exe_dirs();
        Ok(Tools {
            ffmpeg: find_one("ffmpeg", "DTS2TRUEHD_FFMPEG", &dirs)?,
            ffprobe: find_one("ffprobe", "DTS2TRUEHD_FFPROBE", &dirs)?,
            mkvmerge: find_one("mkvmerge", "DTS2TRUEHD_MKVMERGE", &dirs)?,
        })
    }

    /// All three programs in one folder.
    pub fn in_dir(dir: &Path) -> Tools {
        Tools {
            ffmpeg: dir.join(exe("ffmpeg")),
            ffprobe: dir.join(exe("ffprobe")),
            mkvmerge: dir.join(exe("mkvmerge")),
        }
    }

    /// The first line each program prints about its version, for the log.
    pub fn versions(&self) -> String {
        let cancel = CancelToken::new();
        let line = |p: &Path, arg: &str| {
            let mut cmd = command(p);
            cmd.arg(arg);
            match output(cmd, &cancel) {
                Ok((_, out, _)) => String::from_utf8_lossy(&out).lines().next().unwrap_or("").trim().to_string(),
                Err(e) => format!("{}: {e}", p.display()),
            }
        };
        format!(
            "{}\n{}\n{}\nthdenc {}",
            line(&self.ffmpeg, "-version"),
            line(&self.ffprobe, "-version"),
            line(&self.mkvmerge, "--version"),
            thdenc::VERSION
        )
    }
}

fn exe(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

fn exe_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        dirs.push(dir.join("tools"));
        dirs.insert(0, dir);
    }
    dirs
}

fn find_one(name: &str, var: &str, dirs: &[PathBuf]) -> Result<PathBuf, Error> {
    if let Some(p) = std::env::var_os(var).filter(|v| !v.is_empty()) {
        let p = PathBuf::from(p);
        return if p.is_file() { Ok(p) } else { Err(Error::ToolMissing(format!("{name} ({var} = {})", p.display()))) };
    }
    let file = exe(name);
    let path_dirs = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    dirs.iter()
        .chain(path_dirs.iter())
        .map(|d| d.join(&file))
        .find(|p| p.is_file())
        .ok_or_else(|| Error::ToolMissing(file.clone()))
}
