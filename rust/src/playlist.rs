//! Named playlists stored in one JSON file, compatible with v1.7.0
//! (%APPDATA%\VidDownloader\playlists.json layout: {schema, playlists:[...]}).
//! This app keeps its own copy under %APPDATA%\<APP_APPDATA_DIR>; the old
//! files are copied over once on first run (see migrate_old_playlists).

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::identity;
use serde_json::{json, Value};

pub const SCHEMA: i64 = 1;
pub const NAME_MAX: usize = 60;

#[derive(Clone, Debug, Default)]
pub struct Item {
    pub kind: String, // "song" | "album"
    pub video_id: String,
    pub url: String,
    pub title: String,
    pub channel: String,
    pub duration: Option<f64>,
    pub added_at: String,
    pub browse_id: String,
    pub track_count: i64,
}

impl Item {
    pub fn key(&self) -> &str {
        if self.kind == "album" {
            &self.browse_id
        } else {
            &self.video_id
        }
    }

    fn to_json(&self) -> Value {
        if self.kind == "album" {
            json!({
                "kind": "album",
                "browse_id": self.browse_id,
                "title": self.title,
                "track_count": self.track_count,
                "added_at": self.added_at,
            })
        } else {
            json!({
                "kind": "song",
                "video_id": self.video_id,
                "url": self.url,
                "title": self.title,
                "channel": self.channel,
                "duration": self.duration,
                "added_at": self.added_at,
            })
        }
    }

    fn from_json(v: &Value) -> Option<Item> {
        let o = v.as_object()?;
        let kind = o.get("kind")?.as_str()?.to_string();
        let s = |k: &str| {
            o.get(k)
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .trim()
                .to_string()
        };
        if kind == "album" {
            let browse_id = s("browse_id");
            if browse_id.is_empty() {
                return None;
            }
            Some(Item {
                kind,
                browse_id,
                title: {
                    let t = s("title");
                    if t.is_empty() { "Album".to_string() } else { t }
                },
                track_count: o
                    .get("track_count")
                    .and_then(|x| x.as_i64().or_else(|| x.as_str().and_then(|t| t.parse().ok())))
                    .unwrap_or(0),
                added_at: s("added_at"),
                ..Default::default()
            })
        } else if kind == "song" {
            let video_id = s("video_id");
            if video_id.is_empty() {
                return None;
            }
            let title = {
                let t = s("title");
                if t.is_empty() { video_id.clone() } else { t }
            };
            Some(Item {
                kind,
                video_id,
                url: s("url"),
                title,
                channel: s("channel"),
                duration: o.get("duration").and_then(|x| x.as_f64()),
                added_at: s("added_at"),
                ..Default::default()
            })
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub items: Vec<Item>,
}

pub struct Store {
    pub path: PathBuf,
    pub playlists: Vec<Playlist>,
    pub last_error: Option<String>,
}

fn now_iso() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn appdata_base() -> String {
    env::var("APPDATA").unwrap_or_else(|_| {
        env::var("USERPROFILE")
            .map(|p| format!("{p}\\AppData\\Roaming"))
            .unwrap_or_else(|_| ".".to_string())
    })
}

pub fn default_path() -> PathBuf {
    PathBuf::from(appdata_base())
        .join(identity::APP_APPDATA_DIR)
        .join("playlists.json")
}

/// First run with this folder name: take over the playlists of the earlier
/// dev build, or of the v1.7.0 Python app, when there is nothing here yet.
fn migrate_old_playlists(to: &Path) {
    if to.exists() {
        return;
    }
    for dir in [identity::PREV_APPDATA_DIR, identity::LEGACY_APPDATA_DIR] {
        let src = PathBuf::from(appdata_base()).join(dir).join("playlists.json");
        if !src.is_file() {
            continue;
        }
        if let Some(parent) = to.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::copy(&src, to).is_ok() {
            return;
        }
    }
}

impl Store {
    pub fn load() -> Store {
        let path = default_path();
        migrate_old_playlists(&path);
        let mut store = Store {
            path,
            playlists: Vec::new(),
            last_error: None,
        };
        let Ok(text) = fs::read_to_string(&store.path) else {
            return store;
        };
        let parsed: Option<Value> = serde_json::from_str(&text).ok();
        let valid = parsed
            .as_ref()
            .and_then(|v| v.get("playlists"))
            .map(|p| p.is_array())
            .unwrap_or(false);
        if !valid {
            store.quarantine();
            return store;
        }
        let raw = parsed.unwrap();
        let mut seen: Vec<String> = Vec::new();
        for pl in raw["playlists"].as_array().cloned().unwrap_or_default() {
            let Some(obj) = pl.as_object() else { continue };
            let pid = obj
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let name = obj
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if pid.is_empty() || seen.contains(&pid) || name.is_empty() {
                continue;
            }
            seen.push(pid.clone());
            let items = obj
                .get("items")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(Item::from_json).collect())
                .unwrap_or_default();
            store.playlists.push(Playlist {
                id: pid,
                name: name.chars().take(NAME_MAX).collect(),
                created_at: obj
                    .get("created_at")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                items,
            });
        }
        store
    }

    pub fn reload(&mut self) {
        let fresh = Store::load();
        self.path = fresh.path;
        self.playlists = fresh.playlists;
        self.last_error = fresh.last_error;
    }

    fn quarantine(&mut self) {
        let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
        let dir = self.path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let target = dir.join(format!("playlists.corrupt-{stamp}.json"));
        if fs::rename(&self.path, &target).is_err() {
            let _ = fs::remove_file(&self.path);
        }
        self.last_error = Some("corrupt file moved aside (see data folder)".to_string());
    }

    pub fn save(&mut self) -> Result<(), String> {
        let folder = self.path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        if !folder.as_os_str().is_empty() {
            fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        }
        let list: Vec<Value> = self
            .playlists
            .iter()
            .map(|pl| {
                json!({
                    "id": pl.id,
                    "name": pl.name,
                    "created_at": pl.created_at,
                    "items": pl.items.iter().map(Item::to_json).collect::<Vec<_>>(),
                })
            })
            .collect();
        let data = json!({ "schema": SCHEMA, "playlists": list });
        let text = serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?;
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, text.as_bytes()).map_err(|e| e.to_string())?;
        if self.path.exists() {
            let bak = self.path.with_extension("json.bak");
            let _ = fs::copy(&self.path, bak);
        }
        fs::rename(&tmp, &self.path).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get(&self, pid: &str) -> Option<&Playlist> {
        self.playlists.iter().find(|p| p.id == pid)
    }

    fn get_mut(&mut self, pid: &str) -> Option<&mut Playlist> {
        self.playlists.iter_mut().find(|p| p.id == pid)
    }

    fn new_id(&self) -> String {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mut salt: u64 = nanos as u64 ^ ((std::process::id() as u64) << 32);
        loop {
            let mut s = String::new();
            for _ in 0..8 {
                salt = salt.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let nibble = ((salt >> 33) & 0xF) as u8;
                s.push(char::from_digit(nibble as u32, 16).unwrap_or('0'));
            }
            let pid = format!("pl_{s}");
            if self.get(&pid).is_none() {
                return pid;
            }
        }
    }

    fn validate_name(&self, raw: &str, exclude: Option<&str>) -> Result<String, &'static str> {
        let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        let name = collapsed.trim().to_string();
        if name.is_empty() {
            return Err("empty");
        }
        if name.chars().count() > NAME_MAX {
            return Err("toolong");
        }
        let lower = name.to_lowercase();
        for pl in &self.playlists {
            if Some(pl.id.as_str()) == exclude {
                continue;
            }
            if pl.name.to_lowercase() == lower {
                return Err("duplicate");
            }
        }
        Ok(name)
    }

    pub fn create(&mut self, name: &str) -> Result<Playlist, &'static str> {
        let clean = self.validate_name(name, None)?;
        let pl = Playlist {
            id: self.new_id(),
            name: clean,
            created_at: now_iso(),
            items: Vec::new(),
        };
        self.playlists.push(pl.clone());
        self.save().map_err(|_| "save")?;
        Ok(pl)
    }

    pub fn rename(&mut self, pid: &str, name: &str) -> Result<bool, &'static str> {
        if self.get(pid).is_none() {
            return Ok(false);
        }
        let clean = self.validate_name(name, Some(pid))?;
        if let Some(pl) = self.get_mut(pid) {
            pl.name = clean;
        }
        self.save().map_err(|_| "save")?;
        Ok(true)
    }

    pub fn delete(&mut self, pid: &str) -> bool {
        let before = self.playlists.len();
        self.playlists.retain(|p| p.id != pid);
        if self.playlists.len() == before {
            return false;
        }
        let _ = self.save();
        true
    }

    pub fn add_item(&mut self, pid: &str, item: Item) -> &'static str {
        if self.get(pid).is_none() {
            return "not_found";
        }
        if item.key().is_empty() {
            return "invalid";
        }
        let mut item = item;
        if item.added_at.is_empty() {
            item.added_at = now_iso();
        }
        if let Some(pl) = self.get_mut(pid) {
            // normalize title fallbacks like Python _normalize_item
            if item.kind == "song" {
                if item.title.trim().is_empty() {
                    item.title = item.video_id.clone();
                }
            } else if item.kind == "album" {
                if item.title.trim().is_empty() {
                    item.title = "Album".to_string();
                }
            } else {
                return "invalid";
            }
            for existing in &pl.items {
                if existing.kind == item.kind && existing.key() == item.key() {
                    return "duplicate";
                }
            }
            pl.items.push(item);
        } else {
            return "not_found";
        }
        let _ = self.save();
        "added"
    }

    pub fn remove_item(&mut self, pid: &str, index: usize) -> bool {
        let Some(pl) = self.get_mut(pid) else {
            return false;
        };
        if index >= pl.items.len() {
            return false;
        }
        pl.items.remove(index);
        let _ = self.save();
        true
    }

    pub fn move_item(&mut self, pid: &str, index: usize, delta: i32) -> bool {
        let Some(pl) = self.get_mut(pid) else {
            return false;
        };
        let target = index as i64 + delta as i64;
        if target < 0 || target as usize >= pl.items.len() || index >= pl.items.len() {
            return false;
        }
        pl.items.swap(index, target as usize);
        let _ = self.save();
        true
    }
}

/// Extract a YouTube video id from common URL shapes (v1.7.0 video_id_from_url).
pub fn video_id_from_url(url: &str) -> Option<String> {
    let s = url.trim();
    let rest = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))?;
    let (host, path_and_query) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let path_and_query = format!("/{path_and_query}");
    if host == "youtu.be" {
        let id = path_and_query.trim_matches('/').split('/').next().unwrap_or("");
        return (!id.is_empty()).then(|| id.to_string());
    }
    let you = matches!(
        host,
        "youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtube-nocookie.com"
    );
    if !you {
        return None;
    }
    for prefix in ["/shorts/", "/embed/", "/live/"] {
        if let Some(rest) = path_and_query.strip_prefix(prefix) {
            let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
            return parts.first().map(|s| s.to_string());
        }
    }
    if let Some((_, query)) = path_and_query.split_once('?') {
        for pair in query.split('&') {
            if let Some(v) = pair.strip_prefix("v=") {
                let v = v.split('&').next().unwrap_or("");
                if !v.is_empty() {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

pub fn song_from_search(title: &str, url: &str, channel: &str, duration: Option<f64>) -> Option<Item> {
    let vid = video_id_from_url(url)?;
    Some(Item {
        kind: "song".to_string(),
        video_id: vid,
        url: url.trim().to_string(),
        title: title.trim().to_string(),
        channel: channel.trim().to_string(),
        duration,
        added_at: String::new(),
        browse_id: String::new(),
        track_count: 0,
    })
}

pub fn song_url(item: &Item) -> Option<String> {
    if item.kind != "song" {
        return None;
    }
    if !item.url.trim().is_empty() {
        return Some(item.url.clone());
    }
    if !item.video_id.is_empty() {
        return Some(format!("https://www.youtube.com/watch?v={}", item.video_id));
    }
    None
}
