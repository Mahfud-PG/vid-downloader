use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::thread;

use eframe::egui;
use crate::i18n;
use crate::tools::Tools;

#[derive(Clone, Debug)]
pub struct DownloadJob {
    pub url: String,
    pub title: String,
    pub playlist_title: Option<String>,
    pub playlist_index: Option<u32>,
    /// True when the url is a YouTube Music album playlist (folder = album title,
    /// numbered file template). v1.7.0 behavior.
    pub is_album: bool,
    /// Stable identity of the album (usually its playlist URL). Written to the
    /// album folder marker so two same-named albums never overwrite each other.
    pub album_key: String,
    /// Album artist, used only to disambiguate a folder-name collision.
    pub album_artist: String,
}

/// One click of the Download button: a list of items plus a snapshot of the
/// format/quality/pitch/folder active at that moment (v1.7.0 queue semantics).
#[derive(Clone)]
pub struct DownloadTask {
    pub jobs: Vec<DownloadJob>,
    pub format: String,
    pub quality: String,
    pub pitch: i32,
    pub download_path: PathBuf,
    pub lang: String,
}

pub enum DownloadEvent {
    Progress(f32, String),
    /// The queue ran empty after one or more tasks: show the summary popup.
    Done { ok: bool, msg: String },
}

enum QueueMsg {
    Task(DownloadTask),
}

/// Persistent download queue. Tasks submitted while a task is running wait in
/// the channel and are picked up before the final Done summary is emitted.
pub struct Queue {
    tx: Sender<QueueMsg>,
    rx: Receiver<DownloadEvent>,
    waiting: Arc<AtomicUsize>,
}

impl Queue {
    pub fn start(ctx: egui::Context, tools: Tools) -> Self {
        let (tx_msg, rx_msg) = mpsc::channel::<QueueMsg>();
        let (tx_ev, rx_ev) = mpsc::channel::<DownloadEvent>();
        let waiting = Arc::new(AtomicUsize::new(0));
        let waiting_worker = waiting.clone();
        thread::spawn(move || worker_loop(ctx, tools, rx_msg, tx_ev, waiting_worker));
        Self {
            tx: tx_msg,
            rx: rx_ev,
            waiting,
        }
    }

    pub fn submit(&self, task: DownloadTask) {
        self.waiting.fetch_add(1, Ordering::SeqCst);
        let _ = self.tx.send(QueueMsg::Task(task));
    }

    /// Tasks submitted but not yet started (mirrors Python's download_queue.qsize()).
    pub fn waiting(&self) -> usize {
        self.waiting.load(Ordering::SeqCst)
    }

    pub fn try_iter(&self) -> Vec<DownloadEvent> {
        self.rx.try_iter().collect()
    }
}

fn clean_name(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\\' | '/' | '*' | '?' | ':' | '"' | '<' | '>' | '|'))
        .collect::<String>()
        .trim()
        .to_string()
}

fn download_log(line: &str) {
    use std::io::Write;
    let path = std::env::temp_dir().join("VidDownloader_download.log");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(
            f,
            "{} {}",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            line
        );
    }
}

const ALBUM_MARKER: &str = ".vid-album";

fn read_album_marker(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join(ALBUM_MARKER))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// True when the folder contains any file other than the album marker.
fn dir_has_files(dir: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return false;
    };
    rd.flatten().any(|e| {
        e.path().is_file() && e.file_name() != std::ffi::OsStr::new(ALBUM_MARKER)
    })
}

fn claim_album_dir(dir: &Path, key: &str) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    std::fs::write(dir.join(ALBUM_MARKER), key).is_ok()
}

fn unique_album_dir(base: &Path, clean: &str, artist: &str, key: &str) -> PathBuf {
    let artist_clean = clean_name(artist);
    let mut candidates: Vec<String> = Vec::new();
    if !artist_clean.is_empty() {
        let art: String = artist_clean.chars().take(60).collect();
        let art = art.trim().to_string();
        if !art.is_empty() {
            candidates.push(format!("{clean} ({art})"));
        }
    }
    for n in 2..100 {
        candidates.push(format!("{clean} ({n})"));
    }
    for name in candidates {
        let p = base.join(&name);
        if let Some(k) = read_album_marker(&p) {
            if k == key {
                return p;
            }
            continue;
        }
        if dir_has_files(&p) {
            continue;
        }
        if claim_album_dir(&p, key) {
            return p;
        }
        return p;
    }
    let tail: String = key
        .chars()
        .rev()
        .take(6)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let fallback = base.join(format!("{clean} ({tail})"));
    let _ = claim_album_dir(&fallback, key);
    fallback
}

/// Pick the album folder. Two albums whose names collide (same title, only
/// different case, or the same after stripping ":" "/" etc.) must not share a
/// folder: on Windows the second download would overwrite the first album's
/// files. The folder keeps the plain album title for the first album; later
/// albums with the same name get "<title> (<artist>)" or "<title> (2)".
fn resolve_album_dir(base: &Path, clean: &str, key: &str, artist: &str) -> PathBuf {
    if clean.is_empty() {
        return base.to_path_buf();
    }
    let first = base.join(clean);
    if key.is_empty() {
        let _ = std::fs::create_dir_all(&first);
        return first;
    }
    match read_album_marker(&first) {
        Some(k) if k == key => first,
        Some(_) => unique_album_dir(base, clean, artist, key),
        None => {
            // New folder, or a folder from an older build without a marker:
            // keep the old behavior and reuse it, then adopt it for this album.
            let _ = claim_album_dir(&first, key);
            first
        }
    }
}

/// After a failed album job remove the folder only when nothing else is in it
/// (the marker alone does not count as content).
fn remove_album_dir_if_only_marker(dir: &Path, base: &Path) {
    if dir == base {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let names: Vec<_> = rd.flatten().map(|e| e.file_name()).collect();
    if names.is_empty() {
        let _ = std::fs::remove_dir(dir);
    } else if names.len() == 1 && names[0] == std::ffi::OsStr::new(ALBUM_MARKER) {
        let _ = std::fs::remove_file(dir.join(ALBUM_MARKER));
        let _ = std::fs::remove_dir(dir);
    }
}

fn pitch_filter(pitch: i32) -> Option<String> {
    if pitch == 0 {
        None
    } else {
        let scale = 2f64.powf(pitch as f64 / 12.0);
        Some(format!("rubberband=pitch={scale:.6}"))
    }
}

fn mp3_quality(quality: &str) -> &'static str {
    if quality.contains("128") {
        "128K"
    } else if quality.contains("192") {
        "192K"
    } else {
        "320K"
    }
}

fn build_format_args(format: &str, quality: &str, pitch: i32) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    let pitch_f = pitch_filter(pitch);
    match format {
        "Audio (WAV)" => {
            let mut ff = Vec::new();
            if let Some(f) = &pitch_f {
                ff.push("-af".to_string());
                ff.push(f.clone());
            }
            if quality.contains("24-bit") {
                ff.extend(["-acodec", "pcm_s24le", "-ar", "48000"].map(String::from));
            } else {
                ff.extend(["-acodec", "pcm_s16le", "-ar", "44100"].map(String::from));
            }
            args.extend(["-f", "bestaudio/best", "-x", "--audio-format", "wav"].map(String::from));
            args.push("--postprocessor-args".into());
            args.push(format!("ffmpeg:{}", ff.join(" ")));
        }
        "Audio (MP3)" => {
            args.extend(
                [
                    "-f",
                    "bestaudio/best",
                    "-x",
                    "--audio-format",
                    "mp3",
                    "--audio-quality",
                    mp3_quality(quality),
                    "--embed-thumbnail",
                ]
                .map(String::from),
            );
            if let Some(f) = &pitch_f {
                args.push("--postprocessor-args".into());
                args.push(format!("ffmpeg:-af {f}"));
            }
        }
        _ => {
            let fmt = if quality.contains("1080p") {
                "bestvideo[height<=1080][ext=mp4]+bestaudio[ext=m4a]/best[height<=1080][ext=mp4]/best"
            } else if quality.contains("720p") {
                "bestvideo[height<=720][ext=mp4]+bestaudio[ext=m4a]/best[height<=720][ext=mp4]/best"
            } else if quality.contains("480p") {
                "bestvideo[height<=480][ext=mp4]+bestaudio[ext=m4a]/best[height<=480][ext=mp4]/best"
            } else {
                "bestvideo[ext=mp4]+bestaudio[ext=m4a]/best[ext=mp4]/best"
            };
            args.extend(["-f", fmt, "--merge-output-format", "mp4"].map(String::from));
            if let Some(f) = &pitch_f {
                // Merger copies streams (-c copy); an audio filter alone makes
                // ffmpeg fail with "Error opening output files: Invalid
                // argument", leaving .fNNN fragments. Re-encode audio to AAC
                // with the pitch filter so the merge succeeds.
                args.push("--postprocessor-args".into());
                args.push(format!("ffmpeg:-c:a aac -b:a 192k -af {f}"));
            }
        }
    }
    args
}

fn parse_progress(line: &str) -> Option<f32> {
    if !line.contains('%') {
        return None;
    }
    let before = line.split('%').next()?;
    let token = before.split_whitespace().last()?;
    token.parse::<f32>().ok()
}

fn parse_speed(line: &str) -> Option<f64> {
    let mut it = line.split_whitespace();
    while let Some(tok) = it.next() {
        if tok == "at" {
            if let Some(sp) = it.next() {
                let num_end = sp
                    .find(|c: char| !(c.is_ascii_digit() || c == '.'))
                    .unwrap_or(sp.len());
                let num: f64 = sp[..num_end].parse().ok()?;
                let unit = &sp[num_end..];
                if unit.starts_with("GiB") {
                    return Some(num * 1024.0);
                } else if unit.starts_with("MiB") {
                    return Some(num);
                } else if unit.starts_with("KiB") {
                    return Some(num / 1024.0);
                } else if unit.starts_with("B") {
                    return Some(num / 1024.0 / 1024.0);
                }
                return Some(num);
            }
        }
    }
    None
}

fn base_args(
    tools: &Tools,
    format: &str,
    quality: &str,
    pitch: i32,
    outtmpl: &str,
    no_thumb: bool,
) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "--ignore-config".into(),
        "--no-warnings".into(),
        "--newline".into(),
        "--progress".into(),
        "--ignore-errors".into(),
        "--ffmpeg-location".into(),
        tools.ffmpeg.to_string_lossy().to_string(),
        // Indonesian metadata, so file names use the original titles instead of
        // YouTube's auto-translated English ones (same reason as the search call).
        "--extractor-args".into(),
        "youtube:lang=id".into(),
        "-o".into(),
        outtmpl.to_string(),
    ];
    let mut fargs = build_format_args(format, quality, pitch);
    if no_thumb && format == "Audio (MP3)" {
        fargs.retain(|a| a != "--embed-thumbnail");
    }
    args.extend(fargs);
    args.extend(
        [
            "--retries",
            "10",
            "--extractor-retries",
            "5",
            "--fragment-retries",
            "10",
        ]
        .map(String::from),
    );
    args
}

/// Validate a downloaded media file with the bundled ffmpeg: demux all streams
/// (stream copy to null) with -xerror. Corrupt/truncated files make ffmpeg exit
/// non-zero. A file that merely exists is not proof of a complete download.
fn verify_media_file(tools: &Tools, file: &Path, lang: &str) -> Result<(), String> {
    let mut cmd = Command::new(&tools.ffmpeg);
    cmd.args(["-v", "error", "-xerror", "-nostdin", "-i"]);
    cmd.arg(file);
    cmd.args(["-map", "0", "-c", "copy", "-f", "null", "-"]);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let status = cmd
        .status()
        .map_err(|e| format!("ffmpeg check failed: {e}"))?;
    if !status.success() {
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        return Err(i18n::dl_invalid_media(lang, &name));
    }
    Ok(())
}

fn media_files(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return files;
    };
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.ends_with(ext) && entry.path().is_file() {
            files.push(entry.path());
        }
    }
    files
}

fn is_image(name: &str) -> bool {
    let n = name.to_lowercase();
    [".jpg", ".jpeg", ".png", ".webp", ".gif"]
        .iter()
        .any(|e| n.ends_with(e))
}

fn starts_with_two_digits(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() >= 2 && b[0].is_ascii_digit() && b[1].is_ascii_digit()
}

/// Remove per-track thumbnails left behind (e.g. "Jakarta Meledak Lagi.webp");
/// for albums keep/rename "00. Album..." as cover.<ext> like v1.7.0.
/// Remove yt-dlp temporary fragments (.f137.mp4, .f140.m4a, .part, .ytdl)
/// left behind by a failed merge/download.
fn cleanup_fragments(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        let is_part = lower.ends_with(".part") || lower.ends_with(".ytdl");
        let is_frag = {
            // ".f<digits>." immediately before the extension
            let mut frag = false;
            if lower.ends_with(".mp4")
                || lower.ends_with(".m4a")
                || lower.ends_with(".webm")
                || lower.ends_with(".opus")
                || lower.ends_with(".aac")
                || lower.ends_with(".3gp")
            {
                if let Some(pos) = lower.rfind(".f") {
                    let rest = &lower[pos + 2..];
                    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                    frag = !digits.is_empty() && rest[digits.len()..].starts_with('.');
                }
            }
            frag
        };
        if is_part || is_frag {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn cleanup_images(dir: &Path, album: bool) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut cover: Option<(u64, std::path::PathBuf)> = None;
    let mut removes: Vec<std::path::PathBuf> = Vec::new();
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !is_image(&name) {
            continue;
        }
        let lower = name.to_lowercase();
        if lower.starts_with("cover.") {
            continue;
        }
        let path = entry.path();
        if album && lower.starts_with("00. album") {
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if cover.as_ref().map(|(s, _)| size > *s).unwrap_or(true) {
                cover = Some((size, path.clone()));
            }
            removes.push(path);
        } else if starts_with_two_digits(&name) {
            removes.push(path);
        } else {
            // any other leftover thumbnail (e.g. "<title>.webp")
            removes.push(path);
        }
    }
    if let Some((_, src)) = cover {
        let ext = src
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_else(|| "jpg".to_string());
        let dest = dir.join(format!("cover.{ext}"));
        let _ = std::fs::rename(&src, &dest);
    }
    for p in removes {
        if p.exists() {
            let _ = std::fs::remove_file(&p);
        }
    }
}

fn worker_loop(
    ctx: egui::Context,
    tools: Tools,
    rx_msg: Receiver<QueueMsg>,
    tx: Sender<DownloadEvent>,
    waiting: Arc<AtomicUsize>,
) {
    let mut success_total = 0usize;
    let mut failures: Vec<(String, String)> = Vec::new();
    let mut lang = String::from("id");
    loop {
        let mut task = match rx_msg.recv() {
            Ok(QueueMsg::Task(t)) => t,
            Err(_) => break,
        };
        loop {
            waiting.fetch_sub(1, Ordering::SeqCst);
            lang = task.lang.clone();
            let total = task.jobs.len();
            for (idx, job) in task.jobs.iter().enumerate() {
                match process_job(&ctx, &tools, &task, job, idx, total, &tx) {
                    Ok(()) => success_total += 1,
                    Err(err) => failures.push((job.title.clone(), err)),
                }
            }
            match rx_msg.try_recv() {
                Ok(QueueMsg::Task(next)) => {
                    task = next;
                }
                Err(TryRecvError::Empty) => {
                    let ok = failures.is_empty();
                    let msg = if ok {
                        i18n::t(&lang, "all_done").to_string()
                    } else {
                        let details = failures
                            .iter()
                            .take(3)
                            .map(|(t, e)| format!("{t}: {e}"))
                            .collect::<Vec<_>>()
                            .join("; ");
                        i18n::queue_finished(&lang, success_total, failures.len(), &details)
                    };
                    let _ = tx.send(DownloadEvent::Done { ok, msg });
                    ctx.request_repaint();
                    success_total = 0;
                    failures.clear();
                    break;
                }
                Err(TryRecvError::Disconnected) => return,
            }
        }
    }
}

fn process_job(
    ctx: &egui::Context,
    tools: &Tools,
    task: &DownloadTask,
    job: &DownloadJob,
    idx: usize,
    total: usize,
    tx: &Sender<DownloadEvent>,
) -> Result<(), String> {
    let download_path = &task.download_path;
    let format = &task.format;
    let quality = &task.quality;
    let expected_ext = match format.as_str() {
        "Audio (WAV)" => ".wav",
        "Audio (MP3)" => ".mp3",
        _ => ".mp4",
    };
    let (dir, tmpl) = if job.is_album {
        let album_title = job
            .playlist_title
            .clone()
            .unwrap_or_else(|| job.title.clone());
        let clean = clean_name(&album_title);
        let sub = resolve_album_dir(download_path, &clean, &job.album_key, &job.album_artist);
        (sub, "%(playlist_index)02d. %(title)s.%(ext)s".to_string())
    } else {
        match &job.playlist_title {
            Some(pl) => {
                let clean = clean_name(pl);
                let sub = if job.album_key.is_empty() {
                    if clean.is_empty() {
                        download_path.clone()
                    } else {
                        download_path.join(&clean)
                    }
                } else {
                    resolve_album_dir(download_path, &clean, &job.album_key, &job.album_artist)
                };
                let tmpl = if let Some(n) = job.playlist_index {
                    format!("{:02} - %(title)s.%(ext)s", n)
                } else if total > 1 {
                    format!("{:02} - %(title)s.%(ext)s", idx + 1)
                } else {
                    "%(title)s.%(ext)s".to_string()
                };
                (sub, tmpl)
            }
            None => {
                let tmpl = if total > 1 {
                    format!("{:02} - %(title)s.%(ext)s", idx + 1)
                } else {
                    "%(title)s.%(ext)s".to_string()
                };
                (download_path.clone(), tmpl)
            }
        }
    };
    if let Err(e) = std::fs::create_dir_all(&dir) {
        download_log(&format!(
            "job title={:?} url={:?} FAILED create_dir {:?}: {e}",
            job.title, job.url, dir
        ));
        return Err(i18n::dl_mkdir_failed(&task.lang, &e.to_string()));
    }
    download_log(&format!(
        "job title={:?} url={:?} is_album={} album_key={:?} -> dir={:?} tmpl={:?} format={:?} quality={:?} pitch={}",
        job.title, job.url, job.is_album, job.album_key, dir, tmpl, format, quality, task.pitch
    ));
    let outtmpl = dir.join(&tmpl).to_string_lossy().to_string();
    // Media files that already existed before this job started: a retry must
    // produce a NEW file of the chosen format, otherwise a leftover from an
    // earlier item in the same folder would look like success.
    let before: HashSet<PathBuf> = media_files(&dir, expected_ext).into_iter().collect();

    let mut final_err = i18n::dl_failed_generic(&task.lang).to_string();
    // Attempt 0: normal. Attempt 1-2: retry (fresh URLs from yt-dlp,
    // no thumbnail embedding for MP3). Fixes intermittent 403 from
    // googlevideo and leftover .webp-only results.
    for attempt in 0..3 {
        let mut args = base_args(tools, format, quality, task.pitch, &outtmpl, attempt > 0);
        args.push(job.url.clone());

        let mut cmd = Command::new(&tools.yt_dlp);
        cmd.args(&args);
        let mut cap = match crate::ytproc::spawn(&mut cmd, "dl") {
            Ok(c) => c,
            Err(e) => {
                final_err = i18n::dl_spawn_failed(&task.lang, &e.to_string());
                break;
            }
        };
        let mut already_downloaded = false;
        let mut stdout_err: Option<String> = None;
        let mut seen_bytes = 0usize;
        let mut partial: Vec<u8> = Vec::new();
        loop {
            let running = match cap.child.try_wait() {
                Ok(None) => true,
                Ok(Some(_)) => false,
                Err(_) => false,
            };
            // Read newly appended bytes from the stdout temp file. yt-dlp writes
            // its output in the system code page, so decode lossily per line.
            let content = cap.read_out_bytes();
            if content.len() > seen_bytes {
                partial.extend_from_slice(&content[seen_bytes..]);
                seen_bytes = content.len();
                while let Some(pos) = partial.iter().position(|b| *b == b'\n') {
                    let line_bytes: Vec<u8> = partial.drain(..=pos).collect();
                    let line = String::from_utf8_lossy(&line_bytes)
                        .trim_end_matches(['\r', '\n'])
                        .to_string();
                    if line.contains("has already been downloaded") {
                        already_downloaded = true;
                    }
                    if line.contains("ERROR") {
                        stdout_err = Some(line.trim().to_string());
                    }
                    if let Some(pct) = parse_progress(&line) {
                        let speed = parse_speed(&line).unwrap_or(0.0);
                        let prefix = if total > 1 {
                            format!("[{}/{}] ", idx + 1, total)
                        } else {
                            String::new()
                        };
                        let msg = format!(
                            "{}{}: {:.1}% ({:.1} MB/s)",
                            prefix,
                            i18n::t(&task.lang, "downloading_label"),
                            pct,
                            speed
                        );
                        let _ = tx.send(DownloadEvent::Progress(pct / 100.0, msg));
                        ctx.request_repaint();
                    }
                }
            }
            if !running {
                if !partial.is_empty() {
                    let line = String::from_utf8_lossy(&partial).trim().to_string();
                    if line.contains("ERROR") {
                        stdout_err = Some(line);
                    }
                }
                break;
            }
            thread::sleep(std::time::Duration::from_millis(120));
        }
        let status = cap.child.wait();
        let stderr = cap.read_err();
        cap.cleanup();
        let no_error = !stderr.contains("ERROR:");
        let already_downloaded = already_downloaded || stderr.contains("has already been downloaded");
        let new_files: Vec<PathBuf> = media_files(&dir, expected_ext)
            .into_iter()
            .filter(|p| !before.contains(p))
            .collect();
        let new_media = !new_files.is_empty();
        // Re-downloading a file that is already in the folder: yt-dlp skips it
        // and reports "has already been downloaded" with exit 0. That counts as
        // success (the media file is there), like v1.7.0.
        if matches!(&status, Ok(s) if s.success()) && no_error && (new_media || already_downloaded) {
            // Integrity check: every newly produced media file must be readable
            // by ffmpeg (container/streams intact), not just present on disk.
            if new_media {
                let mut bad: Option<(PathBuf, String)> = None;
                for f in &new_files {
                    if let Err(e) = verify_media_file(tools, f, &task.lang) {
                        bad = Some((f.clone(), e));
                        break;
                    }
                }
                if let Some((f, e)) = bad {
                    let _ = std::fs::remove_file(&f);
                    final_err = e;
                    download_log(&format!(
                        "  attempt={attempt} INTEGRITY FAIL dir={:?} file={:?} err={:?}",
                        dir, f, final_err
                    ));
                    cleanup_images(&dir, job.is_album);
                    cleanup_fragments(&dir);
                    ctx.request_repaint();
                    continue;
                }
            }
            cleanup_images(&dir, job.is_album);
            cleanup_fragments(&dir);
            download_log(&format!(
                "  attempt={attempt} OK dir={:?} new_media={new_media} already={already_downloaded}",
                dir
            ));
            let _ = tx.send(DownloadEvent::Progress(
                1.0,
                i18n::t(&task.lang, "download_done").to_string(),
            ));
            ctx.request_repaint();
            return Ok(());
        }
        final_err = stderr
            .lines()
            .rev()
            .find(|l| l.contains("ERROR"))
            .map(|s| s.to_string())
            .or_else(|| stdout_err.clone())
            .unwrap_or_else(|| i18n::dl_failed_generic(&task.lang).to_string())
            .trim()
            .chars()
            .take(120)
            .collect::<String>();
        download_log(&format!(
            "  attempt={attempt} FAIL exit={:?} new_media={new_media} already={already_downloaded} no_error={no_error} err={:?}",
            status.as_ref().map(|s| s.code()),
            final_err
        ));
        cleanup_images(&dir, job.is_album);
        cleanup_fragments(&dir);
        ctx.request_repaint();
    }
    cleanup_fragments(&dir);
    if job.is_album || !job.album_key.is_empty() {
        remove_album_dir_if_only_marker(&dir, download_path);
    }
    download_log(&format!(
        "  job FAILED title={:?} dir={:?} err={:?}",
        job.title, dir, final_err
    ));
    Err(final_err)
}

pub fn _unused(_: &Path) {}

#[cfg(test)]
mod tests {
    use super::{
        parse_progress, remove_album_dir_if_only_marker, resolve_album_dir, verify_media_file,
        ALBUM_MARKER,
    };
    use std::path::PathBuf;

    #[test]
    fn parses_progress() {
        assert_eq!(parse_progress("[download]  12.3% of 3.45MiB at 1.00MiB/s ETA 00:03"), Some(12.3));
        assert_eq!(parse_progress("[download] 100% of 4.17MiB in 00:00:00"), Some(100.0));
        assert_eq!(parse_progress("[ExtractAudio] Destination: x.mp3"), None);
    }

    fn test_base(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!(
            "vid-rust-test-{}-{}-{}",
            name,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    #[test]
    fn album_dir_first_album_keeps_title_and_marker() {
        let base = test_base("album-first");
        let d1 = resolve_album_dir(&base, "Album Same", "key-a", "Artist A");
        assert_eq!(d1, base.join("Album Same"));
        assert_eq!(
            std::fs::read_to_string(d1.join(ALBUM_MARKER)).unwrap().trim(),
            "key-a"
        );
        // Same album downloaded again reuses the same folder.
        let d2 = resolve_album_dir(&base, "Album Same", "key-a", "Artist A");
        assert_eq!(d2, d1);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn album_dir_collision_gets_artist_or_number_suffix() {
        let base = test_base("album-collision");
        let d1 = resolve_album_dir(&base, "Lagu Anak", "key-a", "Artist A");
        // Different album, only differs in case -> Windows sees the same folder.
        let d2 = resolve_album_dir(&base, "Lagu anak", "key-b", "Artist B");
        assert_ne!(d2.to_string_lossy().to_lowercase(), d1.to_string_lossy().to_lowercase());
        assert!(d2.to_string_lossy().contains("Artist B"), "{d2:?}");
        assert_eq!(
            std::fs::read_to_string(d2.join(ALBUM_MARKER)).unwrap().trim(),
            "key-b"
        );
        // Repeating key-b reuses its disambiguated folder.
        let d2b = resolve_album_dir(&base, "Lagu anak", "key-b", "Artist B");
        assert_eq!(d2b, d2);
        // Third album with the same title and no artist falls back to "(2)".
        let d3 = resolve_album_dir(&base, "LAGU ANAK", "key-c", "");
        assert!(d3.to_string_lossy().ends_with("(2)"), "{d3:?}");
        assert_ne!(d3.to_string_lossy().to_lowercase(), d1.to_string_lossy().to_lowercase());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn album_dir_legacy_folder_without_marker_is_adopted() {
        let base = test_base("album-legacy");
        let old = base.join("Album Lama");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("01. Track.mp3"), b"x").unwrap();
        let d = resolve_album_dir(&base, "Album Lama", "key-legacy", "Artist");
        assert_eq!(d, old);
        assert_eq!(
            std::fs::read_to_string(old.join(ALBUM_MARKER)).unwrap().trim(),
            "key-legacy"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn verify_rejects_corrupt_media() {
        let tools = crate::tools::discover();
        if !tools.ffmpeg.is_file() {
            return; // ffmpeg not available in this test environment
        }
        let base = test_base("integrity");
        let bad = base.join("bad.mp3");
        std::fs::write(&bad, b"this is not an audio file").unwrap();
        assert!(verify_media_file(&tools, &bad, "id").is_err());
        assert!(verify_media_file(&tools, &bad, "en").unwrap_err().contains("invalid"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn remove_album_dir_only_when_marker_only() {
        let base = test_base("album-cleanup");
        let empty_album = base.join("A");
        resolve_album_dir(&base, "A", "key-a", "");
        remove_album_dir_if_only_marker(&empty_album, &base);
        assert!(!empty_album.exists());

        let filled = base.join("B");
        resolve_album_dir(&base, "B", "key-b", "");
        std::fs::write(filled.join("01. Track.mp3"), b"x").unwrap();
        remove_album_dir_if_only_marker(&filled, &base);
        assert!(filled.exists());
        assert!(filled.join("01. Track.mp3").exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
