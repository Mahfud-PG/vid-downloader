use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::i18n;
use crate::identity;
use crate::tools::Tools;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct MpvPlayer {
    child: Child,
    tx: Sender<IpcMsg>,
    pub pipe: String,
}

pub enum IpcMsg {
    Command(Vec<String>, Option<Sender<Value>>),
}

fn appdata_state_path() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    Path::new(&base)
        .join(identity::APP_APPDATA_DIR)
        .join("player_state.txt")
}

fn write_play_log(video_mode: bool, urls: &[String], label: &str) {
    let path = std::env::temp_dir().join("VidDownloader_play.log");
    let stamp = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let mode = if video_mode { "video" } else { "audio" };
    let mut text = format!(
        "{stamp} mode={mode} count={} label={label:?} stopped=[]\n",
        urls.len()
    );
    for u in urls.iter().take(5) {
        text.push_str(&format!("    {u}\n"));
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(text.as_bytes());
    }
}

fn parse_device_lines(output: &str) -> Vec<(String, String)> {
    let mut devices = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if !line.starts_with('\'') {
            continue;
        }
        let Some(end) = line[1..].find('\'') else {
            continue;
        };
        let id = line[1..1 + end].to_string();
        let rest = line[1 + end + 1..].trim();
        if !(rest.starts_with('(') && rest.ends_with(')')) {
            continue;
        }
        let desc = rest[1..rest.len() - 1].trim().to_string();
        if id.is_empty() || desc.is_empty() || matches!(id.as_str(), "auto" | "openal" | "null") {
            continue;
        }
        devices.push((id, desc));
    }
    devices
}

/// Run `mpv --no-config --audio-device=help` and parse the device list.
pub fn list_audio_devices(mpv_exe: &Path) -> Vec<(String, String)> {
    let mut cmd = Command::new(mpv_exe);
    cmd.args(["--no-config", "--audio-device=help"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = match cmd.output() {
        Ok(o) => o,
        Err(_) => return Vec::new(),
    };
    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
    text.push('\n');
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    parse_device_lines(&text)
}

impl MpvPlayer {
    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        mpv_exe: &Path,
        script_path: Option<&Path>,
        yt_dlp: &Path,
        urls: &[String],
        video_mode: bool,
        lang: &str,
        audio_device_id: &str,
        label: Option<&str>,
    ) -> Result<MpvPlayer, String> {
        let pipe = format!(r"\\.\pipe\vid-rust-mpv-{}", short_id());
        let state_path = appdata_state_path();
        if let Some(parent) = state_path.parent() {
            let _ = fs::create_dir_all(parent);
        }

        let title_mode = if video_mode {
            if lang == "en" { "Play Video" } else { "Putar Video" }
        } else if lang == "en" {
            "Play Audio Only"
        } else {
            "Putar Audio Saja"
        };

        let mut cmd = Command::new(mpv_exe);
        cmd.arg("--force-window=yes")
            .arg("--keep-open=no")
            .arg("--shuffle=no")
            .arg("--playlist-start=0")
            .arg("--no-resume-playback")
            .arg(if video_mode {
                "--autofit=960x540"
            } else {
                "--autofit=640x360"
            })
            .arg(format!("--title={} - {title_mode}", identity::APP_DISPLAY_NAME))
            .arg("--osd-font-size=32")
            .arg("--osd-color=#FFFF00")
            .arg("--osd-border-size=2");

        if video_mode {
            cmd.arg("--ytdl-format=bestvideo[height<=720]+bestaudio/best[height<=720]/best");
        } else {
            cmd.arg("--video=no");
            cmd.arg("--ytdl-format=bestaudio/best");
        }

        // NOTE: mpv REPLACES `script-opts` on every occurrence (a later
        // --script-opts wipes earlier ones), so every key must go in ONE arg.
        // With separate args only the last (vd-state) survived, ytdl_hook fell
        // back to the yt-dlp.exe sitting next to mpv.exe (old build) and
        // playback failed intermittently ("This video is not available").
        cmd.arg(format!(
            "--script-opts=ytdl_hook-ytdl_path={},vd-lang={},vd-state={}",
            yt_dlp.display(),
            lang,
            state_path.display()
        ))
        .arg("--cache=yes")
        .arg("--demuxer-max-bytes=20M")
        .arg("--demuxer-readahead-secs=10")
        // More extraction retries inside yt-dlp (transient YouTube errors).
        .arg("--ytdl-raw-options=extractor-retries=5,retries=10")
        // Reconnect HTTP streams instead of dying on a dropped segment
        // ("failed to load segment").
        .arg("--stream-lavf-o=reconnect=1,reconnect_streamed=1,reconnect_delay_max=5")
        .arg("--network-timeout=20")
        .arg("--load-scripts=no");
        if let Some(sp) = script_path {
            cmd.arg(format!("--script={}", sp.display()));
        }
        if !audio_device_id.is_empty() {
            cmd.arg(format!("--audio-device={audio_device_id}"));
        }
        cmd.arg(format!("--input-ipc-server={pipe}"));
        // Always keep an mpv log in %TEMP% so failed playback can be diagnosed
        // and reported in the UI (overwritten on every play).
        let log_path = mpv_log_path();
        let _ = fs::remove_file(&log_path);
        cmd.arg(format!("--log-file={}", log_path.display()));
        for u in urls {
            cmd.arg(u);
        }
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;

        write_play_log(video_mode, urls, label.unwrap_or(""));

        // Remember the pipe path for debugging / automated tests.
        let _ = fs::write(
            std::env::temp_dir().join("vid-rust-mpv-pipe.txt"),
            &pipe,
        );

        let (tx, rx) = mpsc::channel::<IpcMsg>();
        let pipe_clone = pipe.clone();
        thread::spawn(move || ipc_worker(pipe_clone, rx));

        Ok(MpvPlayer { child, tx, pipe })
    }

    pub fn set_audio_device(&self, device_id: &str) {
        let value = if device_id.is_empty() {
            "auto".to_string()
        } else {
            device_id.to_string()
        };
        let _ = self.tx.send(IpcMsg::Command(
            vec!["set_property".into(), "audio-device".into(), value],
            None,
        ));
    }

    #[allow(dead_code)]
    pub fn request(&self, command: &[&str]) -> Option<Value> {
        let (tx, rx) = mpsc::channel();
        let cmd: Vec<String> = command.iter().map(|s| s.to_string()).collect();
        self.tx.send(IpcMsg::Command(cmd, Some(tx))).ok()?;
        rx.recv_timeout(Duration::from_secs(2)).ok()
    }

    /// Returns Some(exit status) if mpv already exited.
    pub fn exited(&mut self) -> Option<std::process::ExitStatus> {
        self.child.try_wait().ok().flatten()
    }

    /// Scan the mpv log of the last spawn for error lines.
    pub fn last_error() -> Option<String> {
        let text = fs::read_to_string(mpv_log_path()).ok()?;
        let mut errors: Vec<String> = Vec::new();
        for line in text.lines() {
            if line.contains("][e]") || line.contains("ERROR:") {
                let msg = strip_mpv_prefix(line);
                if !msg.is_empty() {
                    errors.push(msg);
                }
            }
        }
        errors.pop().map(|mut e| {
            if e.len() > 160 {
                let mut cut = 157;
                while !e.is_char_boundary(cut) {
                    cut -= 1;
                }
                e.truncate(cut);
                e.push_str("...");
            }
            e
        })
    }

    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for MpvPlayer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn ipc_worker(pipe: String, rx: Receiver<IpcMsg>) {
    let deadline = std::time::Instant::now() + Duration::from_secs(8);
    let mut pipe_file: Option<File> = None;
    while std::time::Instant::now() < deadline {
        match OpenOptions::new().read(true).write(true).open(&pipe) {
            Ok(f) => {
                pipe_file = Some(f);
                break;
            }
            Err(_) => thread::sleep(Duration::from_millis(100)),
        }
    }
    let status_path = std::env::temp_dir().join("vid-rust-ipc-status.txt");
    let Some(mut file) = pipe_file else {
        let _ = fs::write(&status_path, format!("failed {pipe}"));
        return;
    };
    let _ = fs::write(&status_path, format!("connected {pipe}"));
    let mut request_id = 0u64;
    while let Ok(msg) = rx.recv() {
        let IpcMsg::Command(cmd, responder) = msg;
        request_id += 1;
        let payload = json!({"command": cmd, "request_id": request_id}).to_string() + "\n";
        if file.write_all(payload.as_bytes()).is_err() || file.flush().is_err() {
            break;
        }
        if let Some(responder) = responder {
            let mut reader = BufReader::new(match file.try_clone() {
                Ok(f) => f,
                Err(_) => break,
            });
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => return,
                    Ok(_) => {}
                }
                if let Ok(obj) = serde_json::from_str::<Value>(&line) {
                    if obj.get("request_id").and_then(|v| v.as_u64()) == Some(request_id) {
                        let _ = responder.send(obj);
                        break;
                    }
                }
            }
        }
    }
}

fn short_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:08x}", (nanos ^ (nanos >> 17)) as u32 ^ std::process::id())
}

fn mpv_log_path() -> std::path::PathBuf {
    std::env::var("VID_RUST_MPV_LOG")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("VidDownloader_mpv.log"))
}

/// Strip the leading "[  1.234][e][tag] " prefix from an mpv log line.
fn strip_mpv_prefix(line: &str) -> String {
    let mut seen = 0;
    for (i, ch) in line.char_indices() {
        if ch == ']' {
            seen += 1;
            if seen == 3 {
                return line[i + 1..].trim().to_string();
            }
        }
    }
    line.trim().to_string()
}

pub fn playing_status(lang: &str, video_mode: bool) -> String {
    if lang == "en" {
        if video_mode {
            i18n::t(lang, "playing_video").to_string()
        } else {
            i18n::t(lang, "playing_audio").to_string()
        }
    } else if video_mode {
        i18n::t(lang, "playing_video").to_string()
    } else {
        i18n::t(lang, "playing_audio").to_string()
    }
}

#[allow(dead_code)]
pub fn read_pipe_file() -> Option<String> {
    let path = std::env::temp_dir().join("vid-rust-mpv-pipe.txt");
    let mut s = String::new();
    File::open(path).ok()?.read_to_string(&mut s).ok()?;
    Some(s.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::parse_device_lines;

    #[test]
    fn parses_audio_devices() {
        let out = "List of audio devices:\n\n     'auto' (Autoselect)\n     'wasapi/{aaaa-bbbb}' (Speakers (Realtek(R) Audio))\n     'openal' (OpenAL Soft Default)\n     'null' (Null Audio Output)\n";
        let d = parse_device_lines(out);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].0, "wasapi/{aaaa-bbbb}");
        assert_eq!(d[0].1, "Speakers (Realtek(R) Audio)");
    }
}

pub fn tools_mpv_exe(tools: &Tools) -> Option<PathBuf> {
    let p = tools.mpv_dir.join("mpv.exe");
    if p.is_file() {
        Some(p)
    } else {
        None
    }
}
