//! In-app updater: checks GitHub Releases (API with web fallback), downloads
//! the new exe to %TEMP%\VidDownloader_Update.exe, then applies it with a small
//! batch file (copy over current exe + relaunch), like the v1.7.0 Python app.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use crate::identity;

pub const REPO: &str = "Mahfud-PG/vid-downloader";
pub const ASSET_NAME: &str = "VidDownloader.exe";

#[derive(Clone, Debug)]
pub struct ReleaseInfo {
    pub tag: String,
    pub body: String,
    pub download_url: String,
    pub size: u64,
}

#[derive(Debug)]
pub enum UpdateEvent {
    /// Result of a check; the bool says whether the user asked for it.
    Checked(Result<Option<ReleaseInfo>, String>, bool),
    DownloadProgress(u32, u64),
    Downloaded(Result<PathBuf, String>),
}

fn curl_exe() -> String {
    match env::var("SystemRoot") {
        Ok(root) => format!(r"{root}\System32\curl.exe"),
        Err(_) => "curl.exe".to_string(),
    }
}

fn hide_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

/// "v2.0.0" / "2.0.0-dev" -> [2, 0, 0].
pub fn parse_version(s: &str) -> Vec<u64> {
    let t = s.trim().trim_start_matches(['v', 'V']);
    let core = t.split(['-', '+', ' ']).next().unwrap_or("");
    core.split('.')
        .map(|p| p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>())
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.parse::<u64>().ok())
        .collect()
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    let a = parse_version(latest);
    let b = parse_version(current);
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

/// GET a URL with curl into `out`; returns the HTTP status and final URL.
fn http_get_to_file(url: &str, out: &Path, max_time_s: u32) -> Result<(u32, String), String> {
    let mut cmd = Command::new(curl_exe());
    cmd.args([
        "-sS",
        "-L",
        "-m",
        &max_time_s.to_string(),
        "-A",
        "Vid-Access-App",
        "-o",
        &out.to_string_lossy(),
        "-w",
        "%{http_code}\n%{url_effective}",
        url,
    ]);
    hide_window(&mut cmd);
    let res = cmd.output().map_err(|e| format!("curl failed: {e}"))?;
    let text = String::from_utf8_lossy(&res.stdout);
    let mut lines = text.lines();
    let code = lines.next().unwrap_or("").trim().parse::<u32>().unwrap_or(0);
    let effective = lines.next().unwrap_or("").trim().to_string();
    Ok((code, effective))
}

fn temp_check_file(tag: &str) -> PathBuf {
    env::temp_dir().join(format!(
        "vid-access-update-{}-{}.tmp",
        tag,
        std::process::id()
    ))
}

fn check_via_api() -> Result<ReleaseInfo, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let tmp = temp_check_file("api.json");
    let (code, _) = http_get_to_file(&url, &tmp, 15)?;
    if code != 200 {
        let _ = fs::remove_file(&tmp);
        return Err(format!("GitHub API HTTP {code}"));
    }
    let text = fs::read_to_string(&tmp).map_err(|e| e.to_string());
    let _ = fs::remove_file(&tmp);
    let text = text?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let tag = v
        .get("tag_name")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    if tag.is_empty() {
        return Err("release tag missing".to_string());
    }
    let body = v
        .get("body")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let mut download_url = String::new();
    let mut size = 0u64;
    if let Some(assets) = v.get("assets").and_then(|x| x.as_array()) {
        for a in assets {
            let name = a.get("name").and_then(|x| x.as_str()).unwrap_or("");
            if name.to_ascii_lowercase().ends_with(".exe") {
                download_url = a
                    .get("browser_download_url")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                size = a.get("size").and_then(|x| x.as_u64()).unwrap_or(0);
                break;
            }
        }
    }
    if download_url.is_empty() {
        return Err("no .exe asset in the latest release".to_string());
    }
    Ok(ReleaseInfo {
        tag,
        body,
        download_url,
        size,
    })
}

fn first_exe_href(html: &str) -> Option<String> {
    let mut rest = html;
    while let Some(pos) = rest.find("href=\"") {
        rest = &rest[pos + 6..];
        if let Some(end) = rest.find('"') {
            let href = &rest[..end];
            if href.to_ascii_lowercase().ends_with(".exe")
                && href.contains("/releases/download/")
            {
                let href = href.replace("&amp;", "&");
                return Some(if href.starts_with("/") {
                    format!("https://github.com{href}")
                } else {
                    href
                });
            }
        }
    }
    None
}

fn check_via_web() -> Result<ReleaseInfo, String> {
    let latest = format!("https://github.com/{REPO}/releases/latest");
    let html_file = temp_check_file("latest.html");
    let (code, effective) = http_get_to_file(&latest, &html_file, 15)?;
    let _ = fs::remove_file(&html_file);
    if code != 200 {
        return Err(format!("release page HTTP {code}"));
    }
    let raw_tag = effective
        .split("/releases/tag/")
        .nth(1)
        .ok_or_else(|| "latest tag not found in redirect".to_string())?
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if raw_tag.is_empty() {
        return Err("latest tag is empty".to_string());
    }
    let tag = raw_tag.trim_start_matches(['v', 'V']).to_string();
    let assets_file = temp_check_file("assets.html");
    let assets_url = format!(
        "https://github.com/{REPO}/releases/expanded_assets/{}",
        raw_tag.replace(' ', "%20")
    );
    let (code2, _) = http_get_to_file(&assets_url, &assets_file, 15)?;
    let mut download_url = String::new();
    if code2 == 200 {
        if let Ok(html) = fs::read_to_string(&assets_file) {
            if let Some(u) = first_exe_href(&html) {
                download_url = u;
            }
        }
    }
    let _ = fs::remove_file(&assets_file);
    if download_url.is_empty() {
        download_url = format!(
            "https://github.com/{REPO}/releases/download/{}/{}",
            raw_tag, ASSET_NAME
        );
    }
    Ok(ReleaseInfo {
        tag,
        body: String::new(),
        download_url,
        size: 0,
    })
}

pub fn check_latest() -> Result<Option<ReleaseInfo>, String> {
    match check_via_api() {
        Ok(info) => Ok(if is_newer(&info.tag, identity::APP_VERSION) {
            Some(info)
        } else {
            None
        }),
        Err(api_err) => match check_via_web() {
            Ok(info) => Ok(if is_newer(&info.tag, identity::APP_VERSION) {
                Some(info)
            } else {
                None
            }),
            Err(web_err) => Err(format!("{api_err}; web fallback: {web_err}")),
        },
    }
}

pub fn spawn_check(ctx: eframe::egui::Context, manual: bool) -> Receiver<UpdateEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let res = check_latest();
        let _ = tx.send(UpdateEvent::Checked(res, manual));
        ctx.request_repaint();
    });
    rx
}

pub fn spawn_download(ctx: eframe::egui::Context, info: ReleaseInfo) -> Receiver<UpdateEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let dest = env::temp_dir().join("VidDownloader_Update.exe");
        let _ = fs::remove_file(&dest);
        let mut cmd = Command::new(curl_exe());
        cmd.args([
            "-sS",
            "-L",
            "-m",
            "900",
            "-A",
            "Vid-Access-App",
            "-o",
            &dest.to_string_lossy(),
            &info.download_url,
        ]);
        hide_window(&mut cmd);
        match cmd.spawn() {
            Ok(mut child) => {
                let mut last_pct = u32::MAX;
                loop {
                    match child.try_wait() {
                        Ok(Some(_)) => break,
                        Ok(None) => {
                            let len = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
                            let pct = if info.size > 0 {
                                ((len.min(info.size) * 100) / info.size) as u32
                            } else {
                                0
                            };
                            if pct != last_pct {
                                last_pct = pct;
                                let _ = tx.send(UpdateEvent::DownloadProgress(pct, len));
                                ctx.request_repaint();
                            }
                            thread::sleep(Duration::from_millis(150));
                        }
                        Err(_) => break,
                    }
                }
                let mut valid = false;
                if let Ok(meta) = fs::metadata(&dest) {
                    let mut head = [0u8; 2];
                    let mut is_mz = false;
                    if let Ok(mut f) = fs::File::open(&dest) {
                        use std::io::Read;
                        is_mz = f.read_exact(&mut head).is_ok() && &head == b"MZ";
                    }
                    valid = meta.len() > 1_000_000
                        && is_mz
                        && (info.size == 0 || meta.len() == info.size);
                    let _ = meta;
                }
                let ev = if valid {
                    Ok(dest)
                } else {
                    let len = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
                    Err(format!("downloaded file is invalid or incomplete ({len} bytes)"))
                };
                let _ = tx.send(UpdateEvent::Downloaded(ev));
                ctx.request_repaint();
            }
            Err(e) => {
                let _ = tx.send(UpdateEvent::Downloaded(Err(format!(
                    "could not start curl: {e}"
                ))));
                ctx.request_repaint();
            }
        }
    });
    rx
}

/// Replace the running exe with `new_exe` through a batch file that waits for
/// this process to close, then relaunches the app.
pub fn apply_update(new_exe: &Path) -> Result<(), String> {
    let current = env::current_exe().map_err(|e| e.to_string())?;
    let bat = env::temp_dir().join("vid_apply_update.bat");
    let content = format!(
        "@echo off\r\nset /a n=0\r\n:retry\r\ncopy /y \"{}\" \"{}\" >nul 2>&1\r\nif not errorlevel 1 goto done\r\nset /a n+=1\r\nif %n% geq 60 goto giveup\r\ntimeout /t 1 /nobreak >nul\r\ngoto retry\r\n:done\r\nstart \"\" \"{}\"\r\n:giveup\r\ndel /f /q \"%~f0\"\r\n",
        new_exe.display(),
        current.display(),
        current.display()
    );
    fs::write(&bat, content).map_err(|e| e.to_string())?;
    let mut cmd = Command::new("cmd.exe");
    cmd.args(["/c", &bat.to_string_lossy()]);
    hide_window(&mut cmd);
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_numerically() {
        assert!(is_newer("v2.0.0", "1.7.0"));
        assert!(is_newer("2.0.1", "2.0.0"));
        assert!(is_newer("2.10.0", "2.9.9"));
        assert!(!is_newer("2.0.0", "2.0.0"));
        assert!(!is_newer("1.7.0", "2.0.0-dev"));
        assert!(!is_newer("2.0.0-dev", "2.0.0"));
        assert_eq!(parse_version("v2.0.0-dev"), vec![2, 0, 0]);
        assert_eq!(parse_version("oops"), Vec::<u64>::new());
    }

    #[test]
    fn exe_href_is_found() {
        let html = r#"<a href="/Mahfud-PG/vid-downloader/releases/download/v2.0.0/notes.txt">x</a>
            <a href="/Mahfud-PG/vid-downloader/releases/download/v2.0.0/VidDownloader.exe">dl</a>"#;
        assert_eq!(
            first_exe_href(html).as_deref(),
            Some("https://github.com/Mahfud-PG/vid-downloader/releases/download/v2.0.0/VidDownloader.exe")
        );
        assert!(first_exe_href("<a href=\"other.txt\">x</a>").is_none());
    }
}
