// Minimal YouTube Music (InnerTube WEB_REMIX) helper for album search.
// Uses the Windows built-in curl.exe so no extra TLS/HTTP crate is needed.

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::{json, Value};

const ALBUM_PARAMS: &str = "EgWKAQIYAWoMEA4QChADEAQQCRAF";

#[derive(Clone, Debug)]
pub struct Album {
    pub title: String,
    pub artists: String,
    pub year: String,
    pub browse_id: String,
    pub playlist_id: String,
}

fn client_context() -> Value {
    json!({
        "client": {
            "clientName": "WEB_REMIX",
            "clientVersion": "1.20240101.00.00",
            "hl": "id",
            "gl": "ID"
        }
    })
}

fn post_json(url: &str, body: &Value, timeout_s: u32) -> Result<Value, String> {
    let exe = match std::env::var("SystemRoot") {
        Ok(root) => format!(r"{root}\System32\curl.exe"),
        Err(_) => "curl.exe".to_string(),
    };
    let mut cmd = Command::new(exe);
    cmd.args([
        "-s",
        "-S",
        "-m",
        &timeout_s.to_string(),
        "-X",
        "POST",
        url,
        "-H",
        "Content-Type: application/json",
        "-H",
        "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36",
        "-H",
        "Origin: https://music.youtube.com",
        "-H",
        "Referer: https://music.youtube.com/",
        "--data-binary",
        "@-",
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to run curl: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(body.to_string().as_bytes());
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("curl failed: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    if stdout.trim().is_empty() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let msg = stderr.trim().chars().take(120).collect::<String>();
        return Err(if msg.is_empty() {
            "no response from YouTube Music".to_string()
        } else {
            msg
        });
    }
    serde_json::from_str(&stdout).map_err(|_| {
        format!(
            "invalid response: {}",
            stdout.chars().take(80).collect::<String>()
        )
    })
}

fn runs_text(node: &Value) -> String {
    let mut out = String::new();
    if let Some(runs) = node
        .get("text")
        .and_then(|t| t.get("runs"))
        .and_then(|r| r.as_array())
    {
        for r in runs {
            if let Some(t) = r.get("text").and_then(|t| t.as_str()) {
                out.push_str(t);
            }
        }
    } else if let Some(t) = node.get("text").and_then(|t| t.as_str()) {
        out.push_str(t);
    }
    out
}

fn flex_column(item: &Value, idx: usize) -> String {
    item.get("flexColumns")
        .and_then(|c| c.get(idx))
        .and_then(|c| c.get("musicResponsiveListItemFlexColumnRenderer"))
        .map(runs_text)
        .unwrap_or_default()
}

fn find_key_strings(v: &Value, key: &str, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                if k == key {
                    if let Some(s) = val.as_str() {
                        out.push(s.to_string());
                    }
                }
                find_key_strings(val, key, out);
            }
        }
        Value::Array(arr) => {
            for val in arr {
                find_key_strings(val, key, out);
            }
        }
        _ => {}
    }
}

fn collect_items(v: &Value, out: &mut Vec<Value>) {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                if k == "musicResponsiveListItemRenderer" {
                    out.push(val.clone());
                    continue;
                }
                collect_items(val, out);
            }
        }
        Value::Array(arr) => {
            for val in arr {
                collect_items(val, out);
            }
        }
        _ => {}
    }
}

fn parse_subtitle(sub: &str) -> (String, String) {
    // e.g. "Album • Lagu Anak Indonesia • 2025" or "Single • Artis"
    let parts: Vec<String> = sub
        .split('\u{2022}')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        return (String::new(), String::new());
    }
    let mut rest: Vec<String> = parts[1..].to_vec();
    let mut year = String::new();
    if let Some(last) = rest.last() {
        if last.len() == 4 && last.chars().all(|c| c.is_ascii_digit()) {
            year = last.clone();
            rest.pop();
        }
    }
    (rest.join(", "), year)
}

struct PageResult {
    albums: Vec<Album>,
    next_token: Option<String>,
}

fn parse_album_page(resp: &Value) -> PageResult {
    let mut renderers = Vec::new();
    collect_items(resp, &mut renderers);
    let mut albums: Vec<Album> = Vec::new();
    for item in &renderers {
        let browse_id = item
            .pointer("/navigationEndpoint/browseEndpoint/browseId")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if !browse_id.starts_with("MPRE") {
            continue;
        }
        let title = flex_column(item, 0);
        if title.trim().is_empty() {
            continue;
        }
        let sub = flex_column(item, 1);
        let (artists, year) = parse_subtitle(&sub);
        let mut playlist_ids = Vec::new();
        find_key_strings(item, "playlistId", &mut playlist_ids);
        let playlist_id = playlist_ids
            .into_iter()
            .find(|p| p.starts_with("OLAK"))
            .unwrap_or_default();
        if albums.iter().any(|a| a.browse_id == browse_id) {
            continue;
        }
        albums.push(Album {
            title: title.trim().to_string(),
            artists,
            year,
            browse_id,
            playlist_id,
        });
    }
    let token = resp
        .pointer("/contents/tabbedSearchResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents/0/musicShelfRenderer/continuations/0/nextContinuationData/continuation")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    PageResult {
        albums,
        next_token: token,
    }
}

/// Search YouTube Music albums; paginates up to `limit` results.
pub fn search_albums(query: &str, limit: usize) -> Result<Vec<Album>, String> {
    let url = "https://music.youtube.com/youtubei/v1/search?prettyPrint=false";
    let mut all: Vec<Album> = Vec::new();
    let mut token: Option<String> = None;
    for _page in 0..5 {
        let body = if let Some(tok) = &token {
            json!({ "context": client_context(), "continuation": tok })
        } else {
            json!({
                "context": client_context(),
                "query": query,
                "params": ALBUM_PARAMS
            })
        };
        let resp = post_json(url, &body, 15)?;
        let page = parse_album_page(&resp);
        for a in page.albums {
            if all.len() >= limit {
                break;
            }
            if !all.iter().any(|x| x.browse_id == a.browse_id) {
                all.push(a);
            }
        }
        if all.len() >= limit {
            break;
        }
        token = page.next_token;
        if token.is_none() {
            break;
        }
    }
    Ok(all)
}

/// Resolve an album browse id (MPREb_...) to its YouTube Music playlist id (OLAK5uy_...).
pub fn album_playlist_id(browse_id: &str) -> Result<String, String> {
    let url = "https://music.youtube.com/youtubei/v1/browse?prettyPrint=false";
    let body = json!({ "context": client_context(), "browseId": browse_id });
    let resp = post_json(url, &body, 12)?;
    let mut ids = Vec::new();
    find_key_strings(&resp, "playlistId", &mut ids);
    ids.into_iter()
        .find(|p| p.starts_with("OLAK"))
        .ok_or_else(|| "album has no playlist".to_string())
}
