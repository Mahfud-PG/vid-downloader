// Clipboard link detection, matching v1.7.0 `detect_clipboard_link`.

#[derive(Clone, Debug, PartialEq)]
pub struct LinkInfo {
    pub platform: &'static str,
    pub url: String,
}

fn host_of(url: &str) -> Option<(String, String, String)> {
    // returns (host_without_www, path, query)
    let rest = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://"))?;
    let (authority, rest) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    let authority = authority.split('@').next().unwrap_or(authority);
    let host = authority.split(':').next().unwrap_or("").to_lowercase();
    if host.is_empty() {
        return None;
    }
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    let (path, query) = match rest.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (rest.to_string(), String::new()),
    };
    Some((host, path, query))
}

fn query_has(url_query: &str, key: &str) -> bool {
    url_query.split('&').any(|kv| {
        let mut it = kv.splitn(2, '=');
        let k = it.next().unwrap_or("");
        let v = it.next().unwrap_or("");
        k == key && !v.is_empty()
    })
}

fn youtube_video_id(host: &str, path: &str, query: &str) -> Option<String> {
    if host == "youtu.be" {
        let id = path.trim_matches('/').split('/').next().unwrap_or("");
        return if id.is_empty() { None } else { Some(id.to_string()) };
    }
    for prefix in ["/shorts/", "/embed/", "/live/"] {
        if path.starts_with(prefix) {
            let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
            if parts.len() > 1 {
                return Some(parts[1].to_string());
            }
            return None;
        }
    }
    if let Some(v) = query.split('&').find_map(|kv| {
        let mut it = kv.splitn(2, '=');
        if it.next() == Some("v") {
            let val = it.next().unwrap_or("");
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
        None
    }) {
        return Some(v);
    }
    None
}

pub fn detect_link(text: &str) -> Option<LinkInfo> {
    let url = text.trim();
    if url.is_empty() || url.chars().any(|c| c.is_whitespace()) {
        return None;
    }
    let (host, path, query) = host_of(url)?;

    if host == "youtu.be"
        || matches!(
            host.as_str(),
            "youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtube-nocookie.com"
        )
    {
        if youtube_video_id(&host, &path, &query).is_some() {
            return Some(LinkInfo {
                platform: "YouTube",
                url: url.to_string(),
            });
        }
        let has_list = query_has(&query, "list");
        if has_list && (path.starts_with("/playlist") || host == "music.youtube.com") {
            return Some(LinkInfo {
                platform: "YouTube",
                url: url.to_string(),
            });
        }
        return None;
    }

    if matches!(host.as_str(), "tiktok.com" | "m.tiktok.com" | "vm.tiktok.com" | "vt.tiktok.com") {
        if !path.is_empty() && path != "/" {
            return Some(LinkInfo {
                platform: "TikTok",
                url: url.to_string(),
            });
        }
        return None;
    }

    if matches!(host.as_str(), "instagram.com" | "m.instagram.com" | "instagr.am") {
        let p = path.to_lowercase();
        // Accept /p/..., /reel/..., /reels/..., /tv/..., /stories/... and the
        // username-prefixed web form /<username>/p/<code>/ (or /<username>/reel/...).
        // Instagram's mobile share sheet also produces /share/reel/<code>/ links.
        let segs: Vec<&str> = p.split('/').filter(|s| !s.is_empty()).collect();
        let content = |s: &str| matches!(s, "p" | "reel" | "reels" | "tv" | "stories");
        let ok = segs.first().is_some_and(|s| content(s) || *s == "share")
            || (segs.len() >= 2 && content(segs[1]));
        if ok {
            return Some(LinkInfo {
                platform: "Instagram",
                url: url.to_string(),
            });
        }
        return None;
    }

    None
}

#[cfg(test)]
mod tests {
    use super::detect_link;

    #[test]
    fn youtube_forms() {
        for url in [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://youtu.be/dQw4w9WgXcQ",
            "https://www.youtube.com/shorts/dQw4w9WgXcQ",
            "https://m.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ&list=RDAMVM",
            "https://www.youtube.com/playlist?list=PL123",
            "https://music.youtube.com/playlist?list=OLAK5uy_abc",
        ] {
            let l = detect_link(url).unwrap_or_else(|| panic!("harus terdeteksi: {url}"));
            assert_eq!(l.platform, "YouTube", "{url}");
            assert_eq!(l.url, url);
        }
    }

    #[test]
    fn other_platforms() {
        assert_eq!(detect_link("https://www.tiktok.com/@user/video/123").unwrap().platform, "TikTok");
        assert_eq!(detect_link("https://vm.tiktok.com/ZMabc/").unwrap().platform, "TikTok");
        assert_eq!(detect_link("https://www.instagram.com/reel/abc123/").unwrap().platform, "Instagram");
        assert_eq!(detect_link("https://instagram.com/p/abc123/").unwrap().platform, "Instagram");
        assert_eq!(detect_link("https://www.instagram.com/username/p/abc123/").unwrap().platform, "Instagram");
        assert_eq!(detect_link("https://www.instagram.com/username/reel/abc123/?igsh=xyz").unwrap().platform, "Instagram");
        assert_eq!(detect_link("https://www.instagram.com/share/reel/BAabc/").unwrap().platform, "Instagram");
        assert_eq!(detect_link("https://www.instagram.com/reels/abc123/").unwrap().platform, "Instagram");
        assert_eq!(detect_link("https://www.instagram.com/stories/username/123/").unwrap().platform, "Instagram");
    }

    #[test]
    fn rejects_non_links_and_plain_text() {
        for text in [
            "",
            "halo dunia",
            "cek https://youtu.be/abc",
            "youtube.com/watch?v=abc",
            "https://www.youtube.com/",
            "https://www.youtube.com/channel/UC123",
            "https://www.tiktok.com/",
            "https://www.instagram.com/username/",
            "https://www.instagram.com/username/followers/",
            "https://example.com/watch?v=abc",
            "ftp://youtu.be/abc",
        ] {
            assert!(detect_link(text).is_none(), "tidak boleh terdeteksi: {text}");
        }
    }
}
