// yt-dlp (PyInstaller exe) intermittently fails on Windows with
// `OSError: [Errno 22] Invalid argument` before doing any work when a GUI app
// spawns it with CREATE_NO_WINDOW and Stdio::piped(). The known workaround is
// to give yt-dlp real file handles instead of pipes, so every yt-dlp call in
// this app redirects stdout/stderr to temporary files.

use std::fs::{self, File};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub struct Capture {
    pub child: Child,
    pub out_path: PathBuf,
    pub err_path: PathBuf,
}

impl Capture {
    pub fn read_out_bytes(&self) -> Vec<u8> {
        fs::read(&self.out_path).unwrap_or_default()
    }

    pub fn read_out(&self) -> String {
        String::from_utf8_lossy(&self.read_out_bytes()).to_string()
    }

    pub fn read_err(&self) -> String {
        fs::read(&self.err_path)
            .map(|b| String::from_utf8_lossy(&b).to_string())
            .unwrap_or_default()
    }

    pub fn cleanup(&self) {
        let _ = fs::remove_file(&self.out_path);
        let _ = fs::remove_file(&self.err_path);
    }
}

fn temp_paths(tag: &str) -> (PathBuf, PathBuf) {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let base = std::env::temp_dir();
    (
        base.join(format!("vid-rust-{tag}-{}-{n}.out", std::process::id())),
        base.join(format!("vid-rust-{tag}-{}-{n}.err", std::process::id())),
    )
}

/// Spawn `cmd` with stdin null and stdout/stderr redirected to temp files.
/// The caller drains progress by re-reading `out_path` (small text file).
pub fn spawn(cmd: &mut Command, tag: &str) -> std::io::Result<Capture> {
    let (out_path, err_path) = temp_paths(tag);
    let out_file = File::create(&out_path)?;
    let err_file = File::create(&err_path)?;
    cmd.stdin(Stdio::null())
        .stdout(Stdio::from(out_file))
        .stderr(Stdio::from(err_file));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let child = cmd.spawn()?;
    Ok(Capture {
        child,
        out_path,
        err_path,
    })
}

/// Blocking run for metadata/search calls (`yt-dlp -J ...`).
pub fn run_blocking(
    cmd: &mut Command,
    tag: &str,
) -> Result<(ExitStatus, String, String), String> {
    let mut cap = spawn(cmd, tag).map_err(|e| format!("could not run yt-dlp: {e}"))?;
    let status = cap
        .child
        .wait()
        .map_err(|e| format!("could not wait for yt-dlp: {e}"))?;
    let out = cap.read_out();
    let err = cap.read_err();
    cap.cleanup();
    Ok((status, out, err))
}
