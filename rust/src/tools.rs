use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::identity;

#[derive(Clone, Debug)]
pub struct Tools {
    pub mpv_dir: PathBuf,
    pub mpv_exe: Option<PathBuf>,
    pub script: Option<PathBuf>,
    pub yt_dlp_dir: PathBuf,
    pub yt_dlp: PathBuf,
    pub ffmpeg: PathBuf,
    pub nvda_dll: Option<PathBuf>,
}

fn exe_dir() -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Folder where the release exe extracts its bundled tools.
fn installed_tools_dir() -> Option<PathBuf> {
    let local = env::var("LOCALAPPDATA").ok()?;
    Some(
        Path::new(&local)
            .join(identity::APP_TOOLS_ROOT)
            .join("tools")
            .join("mpv"),
    )
}

fn candidate_dirs() -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(v) = env::var("VID_RUST_TOOLS_DIR") {
        candidates.push(PathBuf::from(v));
    }
    candidates.push(exe_dir().join("tools").join("mpv"));
    // Development tools shipped inside this repo (newer yt-dlp for dev builds).
    // Release builds never look at build-machine paths.
    #[cfg(debug_assertions)]
    {
        candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("devtools"));
        // Development fallback: reuse the v1.7.0 bundled tools while porting.
        candidates.push(PathBuf::from(r"E:\antigravity\vid downloader\tools\mpv"));
    }
    // Release: tools extracted from the bundled resources on first run.
    if let Some(dir) = installed_tools_dir() {
        candidates.push(dir);
    }
    candidates
}

fn find_ytdlp_dir() -> Option<PathBuf> {
    candidate_dirs()
        .into_iter()
        .find(|dir| dir.join("yt-dlp.exe").is_file())
}

fn find_mpv_dir() -> Option<PathBuf> {
    candidate_dirs()
        .into_iter()
        .find(|dir| dir.join("mpv.exe").is_file())
}

fn find_ffmpeg() -> Option<PathBuf> {
    if let Ok(v) = env::var("VID_RUST_FFMPEG") {
        let p = PathBuf::from(v);
        if p.is_file() {
            return Some(p);
        }
    }
    for dir in [find_mpv_dir(), find_ytdlp_dir()].into_iter().flatten() {
        for name in ["ffmpeg.exe", "ffmpeg-win-x86_64.exe"] {
            let p = dir.join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    #[cfg(debug_assertions)]
    if let Ok(appdata) = env::var("APPDATA") {
        let pyroot = Path::new(&appdata).join("Python");
        if let Ok(rd) = fs::read_dir(&pyroot) {
            for entry in rd.flatten() {
                let bin = entry
                    .path()
                    .join("site-packages")
                    .join("imageio_ffmpeg")
                    .join("binaries");
                if let Ok(bins) = fs::read_dir(&bin) {
                    for f in bins.flatten() {
                        let name = f.file_name().to_string_lossy().to_lowercase();
                        if name.starts_with("ffmpeg") && name.ends_with(".exe") {
                            return Some(f.path());
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn discover() -> Tools {
    let fallback = installed_tools_dir().unwrap_or_else(|| exe_dir().join("tools").join("mpv"));
    let yt_dir = find_ytdlp_dir().unwrap_or_else(|| fallback.clone());
    let mpv_dir = find_mpv_dir().unwrap_or_else(|| yt_dir.clone());
    let yt_dlp = yt_dir.join("yt-dlp.exe");
    let mpv_exe_path = mpv_dir.join("mpv.exe");
    let mpv_exe = if mpv_exe_path.is_file() {
        Some(mpv_exe_path)
    } else {
        None
    };
    // Prefer the project's own transpose.lua (devtools) so Rust-only fixes
    // (deferred next/prev announcement) apply without touching the Python app.
    let own_script = yt_dir.join("transpose.lua");
    let script_path = if own_script.is_file() {
        own_script
    } else {
        mpv_dir.join("scripts").join("transpose.lua")
    };
    let script = if script_path.is_file() {
        Some(script_path)
    } else {
        None
    };
    let nvda = mpv_dir
        .join("nvdaControllerClient64.dll")
        .is_file()
        .then(|| mpv_dir.join("nvdaControllerClient64.dll"))
        .or_else(|| {
            let alt = yt_dir.join("nvdaControllerClient64.dll");
            alt.is_file().then_some(alt)
        });
    let ffmpeg = find_ffmpeg().unwrap_or_else(|| mpv_dir.join("ffmpeg.exe"));
    Tools {
        mpv_dir,
        mpv_exe,
        script,
        yt_dlp_dir: yt_dir,
        yt_dlp,
        ffmpeg,
        nvda_dll: nvda,
    }
}
