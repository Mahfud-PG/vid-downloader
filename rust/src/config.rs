use std::env;
use std::fs;
use std::path::PathBuf;
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

use crate::identity;

#[derive(Clone, Debug)]
pub struct Settings {
    pub download_path: String,
    pub format: String,
    pub quality: String,
    pub theme: String,
    pub lang: String,
    pub search_mode: String,
    pub audio_device_id: String,
    pub audio_device_name: String,
    /// One-time notice after updating to the renamed app (v2).
    pub v2_notice_shown: bool,
}

fn user_profile() -> String {
    env::var("USERPROFILE").unwrap_or_else(|_| "C:\\Users\\Default".to_string())
}

pub fn legacy_default_download() -> String {
    format!(
        "{}\\Downloads\\{}",
        user_profile(),
        identity::LEGACY_DEFAULT_DOWNLOAD_NAME
    )
}

pub fn new_default_download() -> String {
    format!(
        "{}\\Downloads\\{}",
        user_profile(),
        identity::DOWNLOAD_FOLDER_NAME
    )
}

/// Old default download folder of the earlier Rust dev build ("Vid Rust").
pub fn prev_default_download() -> String {
    format!(
        "{}\\Downloads\\{}",
        user_profile(),
        identity::PREV_DEFAULT_DOWNLOAD_NAME
    )
}

/// Copy the stored values of `key` (a key of an earlier version) into `s`.
fn read_old_key(key: &RegKey, s: &mut Settings, old_default_download: &str) {
    let read = |name: &str| key.get_value::<String, _>(name).ok();
    if let Some(v) = read("format") { if !v.is_empty() { s.format = v; } }
    if let Some(v) = read("quality") { if !v.is_empty() { s.quality = v; } }
    if let Some(v) = read("theme") { if !v.is_empty() { s.theme = v; } }
    if let Some(v) = read("lang") { if !v.is_empty() { s.lang = v; } }
    if let Some(v) = read("search_mode") { if !v.is_empty() { s.search_mode = v; } }
    if let Some(v) = read("audio_device_id") { s.audio_device_id = v; }
    if let Some(v) = read("audio_device_name") { s.audio_device_name = v; }
    if let Some(v) = read("download_path") {
        if !v.trim().is_empty() && normalize(&v) != old_default_download {
            // User-chosen custom folder: keep it.
            s.download_path = v;
        }
    }
}

fn normalize(p: &str) -> String {
    p.trim()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

fn defaults(lang_default: &str) -> Settings {
    Settings {
        download_path: new_default_download(),
        format: "Video (MP4)".to_string(),
        quality: "1080p".to_string(),
        theme: "Terang".to_string(),
        lang: lang_default.to_string(),
        search_mode: "single".to_string(),
        audio_device_id: String::new(),
        audio_device_name: String::new(),
        v2_notice_shown: false,
    }
}

/// Read spooled settings, migrating once from the legacy Python registry key.
pub fn load() -> Settings {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.open_subkey_with_flags(identity::REG_SUBKEY, winreg::enums::KEY_ALL_ACCESS);

    if let Ok(key) = &key {
        if let Ok(marker) = key.get_value::<String, _>("migrated") {
            if marker == "1" {
                let base = defaults("id");
                let get = |name: &str, fallback: &str| -> String {
                    key.get_value::<String, _>(name).unwrap_or_else(|_| fallback.to_string())
                };
                return Settings {
                    download_path: get("download_path", &base.download_path),
                    format: get("format", &base.format),
                    quality: get("quality", &base.quality),
                    theme: get("theme", &base.theme),
                    lang: get("lang", &base.lang),
                    search_mode: get("search_mode", &base.search_mode),
                    audio_device_id: get("audio_device_id", ""),
                    audio_device_name: get("audio_device_name", ""),
                    v2_notice_shown: key
                        .get_value::<String, _>("v2_notice_shown")
                        .map(|v| v == "1")
                        .unwrap_or(false),
                };
            }
        }
    }

    // First run with this folder name: take over the settings of the earlier
    // Rust dev build ("Vid Rust (dev)") when it has any, else migrate once from
    // the legacy v1.7.0 Python key.
    let mut s = defaults("id");
    if let Ok(prev) = hkcu.open_subkey(identity::PREV_REG_SUBKEY) {
        read_old_key(&prev, &mut s, &normalize(&prev_default_download()));
    } else if let Ok(legacy) = hkcu.open_subkey(identity::LEGACY_REG_SUBKEY) {
        read_old_key(&legacy, &mut s, &normalize(&legacy_default_download()));
    }

    let _ = fs::create_dir_all(&s.download_path);
    if let Ok(key) = hkcu.create_subkey(identity::REG_SUBKEY).map(|(k, _)| k) {
        let write = |name: &str, val: &str| {
            let _ = key.set_value(name, &val.to_string());
        };
        write("download_path", &s.download_path);
        write("format", &s.format);
        write("quality", &s.quality);
        write("theme", &s.theme);
        write("lang", &s.lang);
        write("search_mode", &s.search_mode);
        write("audio_device_id", &s.audio_device_id);
        write("audio_device_name", &s.audio_device_name);
        write("v2_notice_shown", if s.v2_notice_shown { "1" } else { "0" });
        write("migrated", "1");
    }
    s
}

pub fn save(s: &Settings) {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok((key, _)) = hkcu.create_subkey(identity::REG_SUBKEY) {
        let _ = key.set_value("download_path", &s.download_path);
        let _ = key.set_value("format", &s.format);
        let _ = key.set_value("quality", &s.quality);
        let _ = key.set_value("theme", &s.theme);
        let _ = key.set_value("lang", &s.lang);
        let _ = key.set_value("search_mode", &s.search_mode);
        let _ = key.set_value("audio_device_id", &s.audio_device_id);
        let _ = key.set_value("audio_device_name", &s.audio_device_name);
        let _ = key.set_value(
            "v2_notice_shown",
            &(if s.v2_notice_shown { "1" } else { "0" }).to_string(),
        );
        let _ = key.set_value("migrated", &"1".to_string());
    }
}

pub fn _unused(_: PathBuf) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_values_are_copied_and_default_folder_moves() {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let sub = format!(r"Software\VidAccess\_selftest_{}", std::process::id());
        let (key, _) = hkcu.create_subkey(&sub).unwrap();
        let _ = key.set_value("format", &"Audio (MP3)".to_string());
        let _ = key.set_value("quality", &"320kbps".to_string());
        let _ = key.set_value("theme", &"Terang".to_string());
        let _ = key.set_value("lang", &"en".to_string());
        let _ = key.set_value("search_mode", &"single".to_string());
        let _ = key.set_value("download_path", &legacy_default_download());
        let mut s = defaults("id");
        read_old_key(&key, &mut s, &normalize(&legacy_default_download()));
        assert_eq!(s.format, "Audio (MP3)");
        assert_eq!(s.quality, "320kbps");
        assert_eq!(s.lang, "en");
        // An old default folder becomes the new default...
        assert_eq!(s.download_path, new_default_download());

        // ...while a custom folder is kept.
        let custom = r"D:\My Media".to_string();
        let _ = key.set_value("download_path", &custom);
        let mut s2 = defaults("id");
        read_old_key(&key, &mut s2, &normalize(&legacy_default_download()));
        assert_eq!(s2.download_path, custom);

        let _ = hkcu.delete_subkey_all(&sub);
    }
}
