use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use eframe::egui;
use serde_json::Value;

#[derive(Clone, Debug)]
pub struct SearchItem {
    pub title: String,
    pub url: String,
    pub display: String,
    pub playlist_title: Option<String>,
    pub playlist_index: Option<u32>,
    pub channel: String,
    pub duration: Option<f64>,
    /// True for YouTube Music album search results.
    pub is_album: bool,
    pub browse_id: String,
    pub playlist_id: String,
    /// Album identity for tracks loaded from an opened album (album playlist URL).
    pub album_key: String,
    /// Approximate age of the upload in seconds (from "2 minggu lalu" etc.);
    /// None when YouTube gave no upload time (albums, tracks, unknown).
    pub age_secs: Option<u64>,
}

pub enum SearchEvent {
    Found(Vec<SearchItem>),
    Error(String),
}

pub enum AlbumEvent {
    Tracks(Result<Vec<SearchItem>, String>),
    Urls(Result<Vec<String>, String>),
}

pub fn display_title(title: &str, duration: Option<f64>) -> String {
    match duration {
        Some(d) if d > 0.0 => {
            let secs = d as i64;
            format!("{} ({}:{:02})", title, secs / 60, secs % 60)
        }
        _ => title.to_string(),
    }
}

fn entry_url(e: &Value) -> Option<String> {
    for key in ["webpage_url", "original_url", "url"] {
        if let Some(s) = e.get(key).and_then(|v| v.as_str()) {
            if s.starts_with("http://") || s.starts_with("https://") {
                return Some(s.to_string());
            }
        }
    }
    let id = e
        .get("id")
        .and_then(|v| v.as_str())
        .or_else(|| e.get("url").and_then(|v| v.as_str()))?;
    if id.is_empty() {
        None
    } else {
        Some(format!("https://www.youtube.com/watch?v={id}"))
    }
}

/// With `youtube:lang=id`, flat entries (search results, playlists) carry the
/// duration as Indonesian-localized decimal minutes ("31.04" = 31 min 04 s)
/// instead of seconds, and as None above an hour. Convert the minutes form
/// back to seconds so the list shows "(31:04)" and not "(0:31)".
fn entry_duration(e: &Value) -> Option<f64> {
    let d = e.get("duration").and_then(|v| v.as_f64())?;
    if d < 100.0 {
        let mins = d.floor();
        let secs = ((d - mins) * 100.0).round();
        Some(mins * 60.0 + secs)
    } else {
        Some(d)
    }
}

fn item_from_entry(e: &Value, pl_title: Option<&str>, pl_idx: Option<u32>, published: Option<&str>) -> Option<SearchItem> {
    let title = e
        .get("title")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Unknown Title")
        .to_string();
    let url = entry_url(e)?;
    let duration = entry_duration(e);
    let channel = e
        .get("channel")
        .or_else(|| e.get("uploader"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let published = published.unwrap_or("").to_string();
    let age_secs = age_seconds(&published);
    let mut display = display_title(&title, duration);
    if !published.is_empty() {
        display.push_str(&format!(" • {published}"));
    }
    Some(SearchItem {
        title,
        url,
        display,
        playlist_title: pl_title.map(|s| s.to_string()),
        playlist_index: pl_idx,
        channel,
        duration,
        is_album: false,
        browse_id: String::new(),
        playlist_id: String::new(),
        album_key: String::new(),
        age_secs,
    })
}

fn last_error_line(stderr: &str) -> String {
    stderr
        .lines()
        .rev()
        .find(|l| l.contains("ERROR"))
        .or_else(|| stderr.lines().rev().find(|l| !l.trim().is_empty()))
        .unwrap_or("unknown error")
        .trim()
        .chars()
        .take(140)
        .collect()
}

fn run_ytdlp_json(yt_dlp: &PathBuf, target: &str) -> Result<Value, String> {
    let mut cmd = Command::new(yt_dlp);
    cmd.args([
        "-J",
        "--flat-playlist",
        "--ignore-config",
        "--no-warnings",
        // Ask YouTube for Indonesian metadata: without this yt-dlp's default
        // `hl=en` makes YouTube return its auto-translated English titles even
        // for Indonesian videos (e.g. Nadia Omara's "PEMULA - KHW ...").
        "--extractor-args",
        "youtube:lang=id",
        target,
    ]);
    let (status, stdout, stderr) =
        crate::ytproc::run_blocking(&mut cmd, "json").map_err(|e| e.to_string())?;
    if !status.success() && stdout.trim().is_empty() {
        return Err(last_error_line(&stderr));
    }
    serde_json::from_slice(stdout.as_bytes()).map_err(|_| last_error_line(&stderr))
}

fn album_item(a: &crate::ytmusic::Album) -> SearchItem {
    let mut display = a.title.clone();
    if !a.year.is_empty() {
        display.push_str(&format!(" ({})", a.year));
    }
    if !a.artists.is_empty() {
        display.push_str(&format!(" - {}", a.artists));
    }
    let url = if !a.playlist_id.is_empty() {
        format!("https://music.youtube.com/playlist?list={}", a.playlist_id)
    } else {
        format!("https://music.youtube.com/browse/{}", a.browse_id)
    };
    SearchItem {
        title: a.title.clone(),
        url,
        display,
        playlist_title: None,
        playlist_index: None,
        channel: a.artists.clone(),
        duration: None,
        is_album: true,
        browse_id: a.browse_id.clone(),
        playlist_id: a.playlist_id.clone(),
        album_key: String::new(),
        age_secs: None,
    }
}

/// Fetch album tracks (for the results list) or playable URLs from a YouTube
/// Music album playlist URL using yt-dlp.
pub fn spawn_album_fetch(
    ctx: egui::Context,
    yt_dlp: PathBuf,
    playlist_url: String,
    want_urls: bool,
    album_title: Option<String>,
) -> Receiver<AlbumEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let ev = match run_ytdlp_json(&yt_dlp, &playlist_url) {
            Ok(value) => {
                let mut items: Vec<SearchItem> = Vec::new();
                let mut urls: Vec<String> = Vec::new();
                if let Some(entries) = value.get("entries").and_then(|v| v.as_array()) {
                    for (i, e) in entries.iter().enumerate() {
                        let raw_title = e
                            .get("title")
                            .and_then(|v| v.as_str())
                            .unwrap_or("Unknown Title");
                        let numbered = format!("{:02}. {}", i + 1, raw_title);
                        if let Some(mut item) =
                            item_from_entry(e, album_title.as_deref(), Some((i + 1) as u32), None)
                        {
                            let dur = entry_duration(e);
                            item.title = numbered.clone();
                            item.display = display_title(&numbered, dur);
                            item.album_key = playlist_url.clone();
                            urls.push(item.url.clone());
                            items.push(item);
                        }
                    }
                }
                if want_urls {
                    if urls.is_empty() {
                        AlbumEvent::Urls(Err("album has no playable songs".to_string()))
                    } else {
                        AlbumEvent::Urls(Ok(urls))
                    }
                } else {
                    AlbumEvent::Tracks(Ok(items))
                }
            }
            Err(e) => {
                if want_urls {
                    AlbumEvent::Urls(Err(e))
                } else {
                    AlbumEvent::Tracks(Err(e))
                }
            }
        };
        let _ = tx.send(ev);
        ctx.request_repaint();
    });
    rx
}

pub fn spawn(
    ctx: egui::Context,
    yt_dlp: PathBuf,
    query: String,
    mode: String,
) -> Receiver<SearchEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut q = query.trim().to_string();
        let is_url = q.starts_with("http://") || q.starts_with("https://");
        let mut album_mode = mode == "album";
        if !is_url {
            if let Some(rest) = q.strip_prefix("album:") {
                q = rest.trim().to_string();
                album_mode = true;
            }
        }
        if q.is_empty() {
            let _ = tx.send(SearchEvent::Error("empty query".into()));
            ctx.request_repaint();
            return;
        }
        if album_mode && !is_url {
            match crate::ytmusic::search_albums(&q, 50) {
                Ok(albums) => {
                    let items: Vec<SearchItem> = albums.iter().map(album_item).collect();
                    let _ = tx.send(SearchEvent::Found(items));
                }
                Err(e) => {
                    let _ = tx.send(SearchEvent::Error(e));
                }
            }
            ctx.request_repaint();
            return;
        }
        let target = if is_url {
            q.clone()
        } else {
            format!("ytsearch50:{q}")
        };
        // Upload ages come from YouTube's own search page, in parallel with yt-dlp
        // (best effort: an empty map just means the rows show no age).
        let pub_handle = if is_url {
            None
        } else {
            let q_pub = q.clone();
            Some(thread::spawn(move || fetch_published(&q_pub)))
        };
        let value: Value = match run_ytdlp_json(&yt_dlp, &target) {
            Ok(v) => v,
            Err(detail) => {
                let _ = tx.send(SearchEvent::Error(detail));
                ctx.request_repaint();
                return;
            }
        };
        let published = pub_handle.map(|h| h.join().unwrap_or_default()).unwrap_or_default();

        let mut items: Vec<SearchItem> = Vec::new();
        let entries = value.get("entries").and_then(|v| v.as_array());
        if let Some(entries) = entries {
            let pl_title = value
                .get("title")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            // `ytsearchN:` results are individual videos: yt-dlp sets the root
            // title to the query text and lists entries, which must NOT be
            // treated as a playlist (otherwise a single download lands in a
            // folder named after the query with "NN - " prefixes).
            let is_playlist = is_url && (entries.len() > 1 || pl_title.is_some());
            for (i, e) in entries.iter().enumerate() {
                let pl_idx = if is_playlist { Some((i + 1) as u32) } else { None };
                let pl_name = if is_playlist { pl_title.as_deref() } else { None };
                let vid = e.get("id").and_then(|v| v.as_str()).unwrap_or("");
                if let Some(item) = item_from_entry(e, pl_name, pl_idx, published.get(vid).map(|s| s.as_str())) {
                    items.push(item);
                }
            }
        } else if let Some(item) = item_from_entry(&value, None, None, None) {
            items.push(item);
        }

        let _ = tx.send(SearchEvent::Found(items));
        ctx.request_repaint();
    });
    rx
}

/// Relative upload ages ("1 jam lalu") from YouTube's own search page, keyed by
/// video id. yt-dlp's flat search entries carry no upload date; the search page
/// has `publishedTimeText` per video in the requested language. One curl call,
/// same pattern as ytmusic.rs. Best effort: any failure returns an empty map.
fn fetch_published(query: &str) -> std::collections::HashMap<String, String> {
    use std::collections::HashMap;
    let mut map = HashMap::new();
    let exe = match std::env::var("SystemRoot") {
        Ok(root) => format!(r"{root}\System32\curl.exe"),
        Err(_) => "curl.exe".to_string(),
    };
    let mut url = String::from("https://www.youtube.com/results?search_query=");
    for b in query.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => url.push(b as char),
            _ => url.push_str(&format!("%{b:02X}")),
        }
    }
    url.push_str("&hl=id&gl=ID");
    let mut cmd = Command::new(exe);
    cmd.args([
        "-s", "-m", "8",
        "-A", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36",
        "-H", "Accept-Language: id-ID,id;q=0.9",
    ]).arg(&url);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let Ok(out) = cmd.output() else { return map };
    let html = String::from_utf8_lossy(&out.stdout);
    let Some(rest) = html.split("var ytInitialData = ").nth(1) else { return map };
    let Some(json) = rest.split(";</script>").next() else { return map };
    let Ok(v) = serde_json::from_str::<Value>(json) else { return map };
    fn walk(v: &Value, map: &mut std::collections::HashMap<String, String>) {
        match v {
            Value::Object(o) => {
                if let Some(vr) = o.get("videoRenderer") {
                    let id = vr.get("videoId").and_then(|x| x.as_str()).unwrap_or("");
                    let raw = vr
                        .get("publishedTimeText")
                        .and_then(|p| p.get("simpleText"))
                        .and_then(|s| s.as_str())
                        .unwrap_or("");
                    let text = expand_published(raw);
                    if !id.is_empty() && !text.is_empty() {
                        map.insert(id.to_string(), text);
                    }
                }
                for x in o.values() { walk(x, map); }
            }
            Value::Array(a) => for x in a { walk(x, map); },
            _ => {}
        }
    }
    walk(&v, &mut map);
    map
}

/// YouTube's localized short units to full words: "2 bln lalu" -> "2 bulan lalu",
/// "1 h lalu" -> "1 jam lalu". Anything else is kept as YouTube wrote it.
fn expand_published(raw: &str) -> String {
    let parts: Vec<&str> = raw.split_whitespace().collect();
    if parts.len() == 3 && parts[2] == "lalu" {
        let unit = match parts[1] {
            "h" => "jam",
            "mnt" => "menit",
            "dtk" => "detik",
            "mgg" => "minggu",
            "bln" => "bulan",
            "thn" => "tahun",
            other => other,
        };
        return format!("{} {} lalu", parts[0], unit);
    }
    raw.to_string()
}

/// Approximate age in seconds from the relative upload text shown by YouTube
/// ("2 minggu lalu" -> 14 days, "baru saja" -> 0). None when unknown.
/// The value is rounded by YouTube, so treat it as an estimate.
pub fn age_seconds(text: &str) -> Option<u64> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    if t == "baru saja" || t == "just now" {
        return Some(0);
    }
    let parts: Vec<&str> = t.split_whitespace().collect();
    if parts.len() != 3 || (parts[2] != "lalu" && parts[2] != "ago") {
        return None;
    }
    let n: u64 = parts[0].parse().ok()?;
    let unit = match parts[1] {
        "detik" | "second" | "seconds" => 1,
        "menit" | "minute" | "minutes" => 60,
        "jam" | "hour" | "hours" => 3_600,
        "hari" | "day" | "days" => 86_400,
        "minggu" | "week" | "weeks" => 7 * 86_400,
        "bulan" | "month" | "months" => 30 * 86_400,
        "tahun" | "year" | "years" => 365 * 86_400,
        _ => return None,
    };
    Some(n * unit)
}

#[cfg(test)]
mod duration_tests {
    use super::entry_duration;
    use serde_json::json;

    #[test]
    fn localized_flat_durations_are_minutes() {
        assert_eq!(entry_duration(&json!({"duration": 31.04})), Some(1864.0));
        assert_eq!(entry_duration(&json!({"duration": 37.2})), Some(2240.0));
        assert_eq!(entry_duration(&json!({"duration": 0.45})), Some(45.0));
        assert_eq!(entry_duration(&json!({"duration": 1864})), Some(1864.0));
        assert_eq!(entry_duration(&json!({})), None);
    }

    #[test]
    fn published_units_are_expanded() {
        use super::expand_published;
        assert_eq!(expand_published("1 h lalu"), "1 jam lalu");
        assert_eq!(expand_published("2 bln lalu"), "2 bulan lalu");
        assert_eq!(expand_published("2 thn lalu"), "2 tahun lalu");
        assert_eq!(expand_published("5 mgg lalu"), "5 minggu lalu");
        assert_eq!(expand_published("3 dtk lalu"), "3 detik lalu");
        assert_eq!(expand_published("baru saja"), "baru saja");
    }

    #[test]
    fn ages_parse_to_seconds() {
        use super::age_seconds;
        assert_eq!(age_seconds("baru saja"), Some(0));
        assert_eq!(age_seconds("1 jam lalu"), Some(3_600));
        assert_eq!(age_seconds("2 minggu lalu"), Some(14 * 86_400));
        assert_eq!(age_seconds("2 bulan lalu"), Some(60 * 86_400));
        assert_eq!(age_seconds("3 tahun lalu"), Some(3 * 365 * 86_400));
        assert_eq!(age_seconds(""), None);
        assert_eq!(age_seconds("2 hari yang lalu"), None);
    }
}
