//! Play history: the videos/songs/albums the user has played, newest first.
//! Stored locally in %APPDATA%\<APP_APPDATA_DIR>\history.json; nothing leaves
//! the machine. Capped at MAX_ENTRIES, same item played again moves to the top.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::identity;
use serde_json::{json, Value};

pub const SCHEMA: i64 = 1;
pub const MAX_ENTRIES: usize = 200;

#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub kind: String, // "song" | "album"
    pub title: String,
    pub url: String,
    pub channel: String,
    pub duration: Option<f64>,
    /// Unix time (seconds) when the item was played.
    pub played_at: i64,
}

impl Entry {
    pub fn key(&self) -> String {
        format!("{}|{}", self.kind, self.url)
    }

    fn to_json(&self) -> Value {
        json!({
            "kind": self.kind,
            "title": self.title,
            "url": self.url,
            "channel": self.channel,
            "duration": self.duration,
            "played_at": self.played_at,
        })
    }

    fn from_json(v: &Value) -> Option<Entry> {
        let o = v.as_object()?;
        let s = |k: &str| {
            o.get(k)
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let url = s("url");
        if url.is_empty() {
            return None;
        }
        let kind = {
            let k = s("kind");
            if k == "album" { "album".to_string() } else { "song".to_string() }
        };
        let title = {
            let t = s("title");
            if t.is_empty() { url.clone() } else { t }
        };
        Some(Entry {
            kind,
            title,
            url,
            channel: s("channel"),
            duration: o.get("duration").and_then(|x| x.as_f64()),
            played_at: o
                .get("played_at")
                .and_then(|x| x.as_i64().or_else(|| x.as_str().and_then(|t| t.parse().ok())))
                .unwrap_or(0),
        })
    }
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn default_path() -> PathBuf {
    let base = env::var("APPDATA").unwrap_or_else(|_| {
        env::var("USERPROFILE")
            .map(|p| format!("{p}\\AppData\\Roaming"))
            .unwrap_or_else(|_| ".".to_string())
    });
    PathBuf::from(base)
        .join(identity::APP_APPDATA_DIR)
        .join("history.json")
}

pub struct Store {
    pub path: PathBuf,
    pub entries: Vec<Entry>,
    pub last_error: Option<String>,
}

impl Store {
    pub fn load() -> Store {
        let path = default_path();
        let mut st = Store {
            path,
            entries: Vec::new(),
            last_error: None,
        };
        let Ok(text) = fs::read_to_string(&st.path) else {
            return st;
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            st.quarantine();
            return st;
        };
        if let Some(arr) = v.get("entries").and_then(|x| x.as_array()) {
            st.entries = arr.iter().filter_map(Entry::from_json).collect();
            st.entries.truncate(MAX_ENTRIES);
        }
        st
    }

    fn quarantine(&mut self) {
        let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
        let dir = self.path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let target = dir.join(format!("history.corrupt-{stamp}.json"));
        if fs::rename(&self.path, &target).is_err() {
            let _ = fs::remove_file(&self.path);
        }
        self.last_error = Some("corrupt file moved aside (see data folder)".to_string());
    }

    pub fn save(&self) -> Result<(), String> {
        let folder = self.path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        if !folder.as_os_str().is_empty() {
            fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        }
        let list: Vec<Value> = self.entries.iter().map(Entry::to_json).collect();
        let data = json!({ "schema": SCHEMA, "entries": list });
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

    /// Record a played item: same kind+url moves to the top (no duplicate),
    /// the oldest entries beyond MAX_ENTRIES are dropped.
    pub fn add(&mut self, entry: Entry) {
        self.add_many(vec![entry]);
    }

    /// Record several items (multi-selection or a whole playlist) with one save.
    pub fn add_many(&mut self, entries: Vec<Entry>) {
        let mut changed = false;
        for entry in entries {
            if entry.url.trim().is_empty() {
                continue;
            }
            let key = entry.key();
            self.entries.retain(|e| e.key() != key);
            self.entries.insert(0, entry);
            changed = true;
        }
        if changed {
            self.entries.truncate(MAX_ENTRIES);
            if let Err(e) = self.save() {
                self.last_error = Some(e);
            }
        }
    }

    pub fn remove(&mut self, idx: usize) {
        if idx < self.entries.len() {
            self.entries.remove(idx);
            if let Err(e) = self.save() {
                self.last_error = Some(e);
            }
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        if let Err(e) = self.save() {
            self.last_error = Some(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, url: &str, at: i64) -> Entry {
        Entry {
            kind: "song".into(),
            title: title.into(),
            url: url.into(),
            channel: String::new(),
            duration: Some(60.0),
            played_at: at,
        }
    }

    #[test]
    fn json_roundtrip_and_dedupe_order() {
        let mut st = Store {
            path: PathBuf::from("."),
            entries: Vec::new(),
            last_error: None,
        };
        // Do not touch the real file from unit tests: exercise the list logic
        // directly the same way add() does.
        st.entries.retain(|e| e.key() != "song|u1");
        st.entries.insert(0, entry("A", "u1", 1));
        st.entries.insert(0, entry("B", "u2", 2));
        st.entries.retain(|e| e.key() != "song|u1");
        st.entries.insert(0, entry("A2", "u1", 3));
        assert_eq!(st.entries.len(), 2);
        assert_eq!(st.entries[0].title, "A2");
        assert_eq!(st.entries[1].title, "B");

        let j = st.entries[0].to_json();
        let back = Entry::from_json(&j).unwrap();
        assert_eq!(back.key(), "song|u1");
        assert_eq!(back.played_at, 3);
        assert!(Entry::from_json(&json!({"kind":"song","title":"x"})).is_none());
    }
}
