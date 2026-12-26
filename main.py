import os
import sys
import threading
import queue
import urllib.request
import urllib.error
import urllib.parse
import json
import tempfile
import subprocess
import re
import shutil
import uuid
import ctypes
import time
from datetime import datetime
from PyQt6.QtWidgets import (QApplication, QWidget, QVBoxLayout, QHBoxLayout, 
                             QLabel, QLineEdit, QPushButton, QComboBox, 
                             QProgressBar, QFileDialog, QMessageBox, QGroupBox,
                             QDialog, QListWidget, QListWidgetItem, QMenu, QAbstractItemView,
                             QInputDialog, QFrame)
from PyQt6.QtCore import pyqtSignal, QObject, Qt, QEvent, QUrl, QSettings, QTimer, QThread
from PyQt6.QtGui import QDesktopServices
from PyQt6.QtMultimedia import QMediaPlayer, QAudioOutput, QMediaDevices
from PyQt6.QtMultimediaWidgets import QVideoWidget
import yt_dlp
import imageio_ffmpeg

APP_VERSION = "1.7.0"
GITHUB_REPO = "Mahfud-PG/vid-downloader"

def get_ffmpeg_path():
    return imageio_ffmpeg.get_ffmpeg_exe()

def order_album_tracks(tracks):
    """Urutkan track album berdasarkan nomor track; buang duplikat."""
    seen = set()
    ordered = []
    for t in tracks:
        vid = t.get('videoId')
        if not vid or vid in seen:
            continue
        seen.add(vid)
        ordered.append(t)
    numbers = []
    for t in ordered:
        try:
            disc = int(t.get('discNumber') or 1)
        except (TypeError, ValueError):
            disc = 1
        try:
            numbers.append((disc, int(t.get('trackNumber'))))
        except (TypeError, ValueError):
            numbers.append(None)
    if ordered and all(n is not None for n in numbers) and len(set(numbers)) == len(numbers):
        ordered = [t for _, t in sorted(zip(numbers, ordered), key=lambda pair: pair[0])]
    return ordered

MEDIA_EXTS = {'.mp3', '.wav', '.mp4', '.m4a', '.opus', '.webm', '.flac'}
IMAGE_EXTS = {'.jpg', '.jpeg', '.png', '.webp', '.gif'}

def image_ext_from_magic(path):
    try:
        with open(path, 'rb') as f:
            head = f.read(16)
        if head.startswith(b'\xff\xd8\xff'):
            return '.jpg'
        if head.startswith(b'\x89PNG'):
            return '.png'
        if head[:4] == b'RIFF' and head[8:12] == b'WEBP':
            return '.webp'
        if head[:6] in (b'GIF87a', b'GIF89a'):
            return '.gif'
    except OSError:
        pass
    return None

def normalize_album_cover(folder):
    """Ganti thumbnail album '00. Album - ...' menjadi cover.<ext> yang benar."""
    try:
        names = os.listdir(folder)
    except OSError:
        return None
    candidates = [os.path.join(folder, n) for n in names
                  if os.path.splitext(n)[1].lower() in IMAGE_EXTS
                  and n.lower().startswith('00. album')]
    if not candidates:
        return None
    src = max(candidates, key=os.path.getsize)
    ext = image_ext_from_magic(src) or os.path.splitext(src)[1].lower()
    dest = os.path.join(folder, 'cover' + ext)
    try:
        if os.path.exists(dest) and os.path.abspath(dest) != os.path.abspath(src):
            if os.path.getsize(src) > os.path.getsize(dest):
                os.replace(src, dest)
            else:
                os.remove(src)
        else:
            os.replace(src, dest)
        for extra in candidates:
            if os.path.exists(extra):
                os.remove(extra)
        return dest
    except OSError:
        return None

def cleanup_track_images(folder):
    """Buang thumbnail per-track yang tertinggal; cover.* dipertahankan."""
    import re
    try:
        names = os.listdir(folder)
    except OSError:
        return
    for n in names:
        ext = os.path.splitext(n)[1].lower()
        if ext not in IMAGE_EXTS or n.lower().startswith('cover.'):
            continue
        if re.match(r'^\d{2}[ .-]', n):
            try:
                os.remove(os.path.join(folder, n))
            except OSError:
                pass

def media_paths_from_info(info, expected_ext=None):
    if not info:
        return []
    entries = info.get('entries')
    entries = list(entries) if entries else [info]
    paths = []
    for e in entries:
        if not e:
            continue
        for r in (e.get('requested_downloads') or []):
            p = r.get('filepath')
            if p:
                paths.append(p)
        p = e.get('filepath')
        if p:
            paths.append(p)
    out = []
    for p in paths:
        ext = os.path.splitext(p)[1].lower()
        if ext in MEDIA_EXTS and (expected_ext is None or ext == expected_ext) and os.path.exists(p):
            if p not in out:
                out.append(p)
    return out

PLAYLIST_SCHEMA = 1
PLAYLIST_NAME_MAX = 60
PLAYLIST_DIR_NAME = "VidDownloader"
PLAYLIST_FILE_NAME = "playlists.json"
PLAYER_STATE_FILE_NAME = "player_state.txt"


def default_playlist_dir():
    base = os.environ.get("APPDATA") or os.path.expanduser("~")
    return os.path.join(base, PLAYLIST_DIR_NAME)


def default_playlist_path():
    return os.path.join(default_playlist_dir(), PLAYLIST_FILE_NAME)


def default_player_state_path():
    """Berkas kecil tempat transpose.lua menyimpan status repeat (R)."""
    return os.path.join(default_playlist_dir(), PLAYER_STATE_FILE_NAME)


def video_id_from_url(url):
    """Ambil video ID YouTube; None kalau bukan URL YouTube yang dikenali."""
    if not url or not isinstance(url, str):
        return None
    try:
        parsed = urllib.parse.urlparse(url.strip())
    except ValueError:
        return None
    host = (parsed.netloc or "").lower()
    if host.startswith("www."):
        host = host[4:]
    if host == "youtu.be":
        vid = parsed.path.strip("/").split("/")[0]
        return vid or None
    if host in ("youtube.com", "m.youtube.com", "music.youtube.com",
                "youtube-nocookie.com"):
        path = parsed.path or ""
        for prefix in ("/shorts/", "/embed/", "/live/"):
            if path.startswith(prefix):
                parts = [p for p in path.split("/") if p]
                return parts[1] if len(parts) > 1 else None
        qs = urllib.parse.parse_qs(parsed.query)
        vid = (qs.get("v") or [""])[0]
        return vid or None
    return None


def detect_clipboard_link(text):
    """Kembalikan (platform, url) kalau text persis URL dari YouTube, TikTok, atau Instagram."""
    if not text or not isinstance(text, str):
        return None
    url = text.strip()
    if not url or any(ch.isspace() for ch in url):
        return None
    try:
        parsed = urllib.parse.urlparse(url)
    except ValueError:
        return None
    if parsed.scheme not in ("http", "https"):
        return None
    host = (parsed.hostname or "").lower()
    if host.startswith("www."):
        host = host[4:]

    if host == "youtu.be" or host in ("youtube.com", "m.youtube.com",
                                      "music.youtube.com", "youtube-nocookie.com"):
        if video_id_from_url(url):
            return ("YouTube", url)
        path = parsed.path or ""
        query = urllib.parse.parse_qs(parsed.query)
        if "list" in query and (path.startswith("/playlist") or host == "music.youtube.com"):
            return ("YouTube", url)
        return None

    if host in ("tiktok.com", "m.tiktok.com", "vm.tiktok.com", "vt.tiktok.com"):
        path = parsed.path or ""
        if path and path != "/":
            return ("TikTok", url)
        return None

    if host in ("instagram.com", "m.instagram.com", "instagr.am"):
        path = (parsed.path or "").lower()
        if any(path.startswith(prefix) for prefix in ("/p/", "/reel/", "/reels/", "/tv/", "/stories/")):
            return ("Instagram", url)
        return None

    return None


def find_mpv_exe():
    """Cari mpv.exe bawaan (satu sumber untuk pemutar, daftar device, dan pengujian)."""
    base_dir = getattr(sys, '_MEIPASS', os.path.dirname(os.path.abspath(__file__)))
    candidates = [
        os.path.join(base_dir, "tools", "mpv", "mpv.exe"),
        os.path.join(os.path.dirname(sys.executable), "tools", "mpv", "mpv.exe"),
        r"E:\antigravity\vid downloader\tools\mpv\mpv.exe"
    ]
    return next((cand for cand in candidates if os.path.exists(cand)), None)


def parse_mpv_audio_device_list(output):
    """Parse keluaran `mpv --audio-device=help` menjadi list (device_id, deskripsi)."""
    devices = []
    for line in (output or "").splitlines():
        match = re.match(r"^\s*'([^']+)'\s*\((.*)\)\s*$", line)
        if not match:
            continue
        device_id, description = match.group(1), match.group(2).strip()
        if device_id in ("auto", "openal", "null") or not description:
            continue
        devices.append((device_id, description))
    return devices


def list_mpv_audio_devices(mpv_exe=None, timeout=5):
    """Ambil daftar device keluaran audio yang dikenali mpv saat ini."""
    mpv_exe = mpv_exe or find_mpv_exe()
    if not mpv_exe:
        return []
    try:
        proc = subprocess.run(
            [mpv_exe, "--no-config", "--audio-device=help"],
            capture_output=True, text=True, timeout=timeout,
            encoding="utf-8", errors="replace",
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        output = (proc.stdout or "") + "\n" + (proc.stderr or "")
    except Exception:
        return []
    return parse_mpv_audio_device_list(output)


def qt_device_to_mpv_id(qt_device):
    """Petakan QAudioDevice ke ID device mpv (wasapi/{guid} di Windows)."""
    try:
        raw = bytes(qt_device.id()).decode("utf-8", "replace").strip("\x00 \r\n")
    except Exception:
        return ""
    match = re.search(r"(\{[0-9a-fA-F-]{36}\})$", raw)
    if match:
        return "wasapi/" + match.group(1)
    return ""


def playlist_item_from_result(data):
    """Ubah data baris hasil pencarian menjadi item playlist kanonik."""
    if not isinstance(data, dict):
        return None
    title = (data.get("title") or "").strip()
    if data.get("__is_ytmusic_album"):
        browse_id = (data.get("browseId") or "").strip()
        if not browse_id:
            return None
        try:
            count = int(data.get("track_count") or 0)
        except (TypeError, ValueError):
            count = 0
        return {
            "kind": "album",
            "browse_id": browse_id,
            "title": title or "Album",
            "track_count": count,
        }
    url = (data.get("url") or "").strip()
    if not url:
        return None
    key = video_id_from_url(url) or url
    raw_duration = data.get("duration")
    try:
        duration = int(raw_duration) if raw_duration else None
    except (TypeError, ValueError):
        duration = None
    return {
        "kind": "song",
        "video_id": key,
        "url": url,
        "title": title or url,
        "channel": (data.get("channel") or data.get("uploader") or "").strip(),
        "duration": duration,
    }


def _now_iso():
    return datetime.now().isoformat(timespec="seconds")


class PlaylistStore:
    """Penyimpanan playlist bernama di satu file JSON, penulisan atomik."""

    SCHEMA = PLAYLIST_SCHEMA

    def __init__(self, path=None):
        self.path = path or default_playlist_path()
        self.data = {"schema": self.SCHEMA, "playlists": []}
        self.load()

    # ---------- baca/tulis file ----------
    def load(self):
        self.data = {"schema": self.SCHEMA, "playlists": []}
        if not os.path.exists(self.path):
            return
        try:
            with open(self.path, "r", encoding="utf-8") as f:
                raw = json.load(f)
        except (OSError, ValueError):
            self._quarantine()
            return
        if not isinstance(raw, dict) or not isinstance(raw.get("playlists"), list):
            self._quarantine()
            return
        clean, seen = [], set()
        for pl in raw["playlists"]:
            if not isinstance(pl, dict):
                continue
            pid, name = pl.get("id"), pl.get("name")
            if not isinstance(pid, str) or not pid or pid in seen:
                continue
            if not isinstance(name, str) or not name.strip():
                continue
            seen.add(pid)
            items = pl.get("items")
            clean.append({
                "id": pid,
                "name": name.strip()[:PLAYLIST_NAME_MAX],
                "created_at": str(pl.get("created_at") or ""),
                "items": [i for i in items if isinstance(i, dict)] if isinstance(items, list) else [],
            })
        self.data = {"schema": self.SCHEMA, "playlists": clean}

    def _quarantine(self):
        stamp = datetime.now().strftime("%Y%m%d_%H%M%S")
        target = os.path.join(os.path.dirname(self.path), f"playlists.corrupt-{stamp}.json")
        try:
            os.replace(self.path, target)
        except OSError:
            pass

    def save(self):
        folder = os.path.dirname(self.path)
        if folder:
            os.makedirs(folder, exist_ok=True)
        tmp = self.path + ".tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump(self.data, f, ensure_ascii=False, indent=2)
            f.flush()
            os.fsync(f.fileno())
        if os.path.exists(self.path):
            try:
                shutil.copy2(self.path, self.path + ".bak")
            except OSError:
                pass
        os.replace(tmp, self.path)

    # ---------- playlist ----------
    def list_playlists(self):
        return list(self.data["playlists"])

    def get(self, pid):
        for pl in self.data["playlists"]:
            if pl["id"] == pid:
                return pl
        return None

    def _new_id(self):
        existing = {pl["id"] for pl in self.data["playlists"]}
        while True:
            pid = "pl_" + uuid.uuid4().hex[:8]
            if pid not in existing:
                return pid

    def _validate_name(self, raw, exclude_pid=None):
        if not isinstance(raw, str):
            raise ValueError("empty")
        name = re.sub(r"\s+", " ", raw).strip()
        if not name:
            raise ValueError("empty")
        if len(name) > PLAYLIST_NAME_MAX:
            raise ValueError("toolong")
        for pl in self.data["playlists"]:
            if exclude_pid and pl["id"] == exclude_pid:
                continue
            if pl["name"].casefold() == name.casefold():
                raise ValueError("duplicate")
        return name

    def create(self, name):
        clean = self._validate_name(name)
        pl = {"id": self._new_id(), "name": clean, "created_at": _now_iso(), "items": []}
        self.data["playlists"].append(pl)
        self.save()
        return pl

    def rename(self, pid, name):
        pl = self.get(pid)
        if not pl:
            return False
        clean = self._validate_name(name, exclude_pid=pid)
        pl["name"] = clean
        self.save()
        return True

    def delete(self, pid):
        pl = self.get(pid)
        if not pl:
            return False
        self.data["playlists"].remove(pl)
        self.save()
        return True

    # ---------- item ----------
    def item_count(self, pid):
        pl = self.get(pid)
        return len(pl["items"]) if pl else 0

    def _normalize_item(self, item):
        kind = item.get("kind")
        if kind == "song":
            key = (item.get("video_id") or "").strip()
            if not key:
                return None
            return {
                "kind": "song",
                "video_id": key,
                "url": (item.get("url") or "").strip(),
                "title": (item.get("title") or key).strip(),
                "channel": (item.get("channel") or "").strip(),
                "duration": item.get("duration"),
                "added_at": _now_iso(),
            }
        if kind == "album":
            key = (item.get("browse_id") or "").strip()
            if not key:
                return None
            try:
                count = int(item.get("track_count") or 0)
            except (TypeError, ValueError):
                count = 0
            return {
                "kind": "album",
                "browse_id": key,
                "title": (item.get("title") or "Album").strip(),
                "track_count": count,
                "added_at": _now_iso(),
            }
        return None

    @staticmethod
    def _item_key(item):
        return item.get("video_id") if item.get("kind") == "song" else item.get("browse_id")

    def add_item(self, pid, item):
        pl = self.get(pid)
        if not pl:
            return "not_found"
        if not isinstance(item, dict):
            return "invalid"
        norm = self._normalize_item(item)
        if norm is None:
            return "invalid"
        key = self._item_key(norm)
        for existing in pl["items"]:
            if existing.get("kind") == norm["kind"] and self._item_key(existing) == key:
                return "duplicate"
        pl["items"].append(norm)
        self.save()
        return "added"

    def remove_item(self, pid, index):
        pl = self.get(pid)
        if not pl or not isinstance(index, int) or index < 0 or index >= len(pl["items"]):
            return False
        del pl["items"][index]
        self.save()
        return True

    def move_item(self, pid, index, delta):
        pl = self.get(pid)
        if not pl or not isinstance(index, int) or not isinstance(delta, int):
            return False
        target = index + delta
        if index < 0 or index >= len(pl["items"]) or target < 0 or target >= len(pl["items"]):
            return False
        pl["items"][index], pl["items"][target] = pl["items"][target], pl["items"][index]
        self.save()
        return True


class UpdateCheckerThread(QThread):
    update_found = pyqtSignal(str, str, str)  # version, notes, download_url
    no_update = pyqtSignal(str)              # current_version
    error_occurred = pyqtSignal(str)

    def __init__(self, current_version, repo_name, silent=True):
        super().__init__()
        self.current_version = current_version
        self.repo_name = repo_name
        self.silent = silent

    @staticmethod
    def _parse_ver(v_str):
        parts = []
        for part in v_str.split("."):
            digits = "".join(c for c in part if c.isdigit())
            if digits:
                parts.append(int(digits))
        return parts

    def _fetch_latest_via_api(self):
        url = f"https://api.github.com/repos/{self.repo_name}/releases/latest"
        req = urllib.request.Request(url, headers={"User-Agent": "VidDownloader-App"})
        with urllib.request.urlopen(req, timeout=10) as resp:
            data = json.loads(resp.read().decode("utf-8"))
        tag = data.get("tag_name", "").lstrip("v")
        body = data.get("body", "Pembaruan versi baru tersedia.")
        dl_url = None
        for a in data.get("assets", []):
            name = a.get("name", "").lower()
            if name.endswith(".exe"):
                dl_url = a.get("browser_download_url")
                break
        return tag, body, dl_url

    def _fetch_latest_via_web(self):
        latest_url = f"https://github.com/{self.repo_name}/releases/latest"
        req = urllib.request.Request(latest_url, headers={"User-Agent": "VidDownloader-App"})
        with urllib.request.urlopen(req, timeout=10) as resp:
            final_url = resp.geturl()
        if "/releases/tag/" not in final_url:
            raise RuntimeError("Tag rilis terbaru tidak ditemukan di halaman GitHub Releases.")
        raw_tag = urllib.parse.unquote(
            final_url.rstrip("/").split("/releases/tag/")[-1].split("?")[0].split("#")[0]
        )
        tag = raw_tag.lstrip("v")
        encoded_tag = urllib.parse.quote(raw_tag, safe="")
        dl_url = None

        assets_url = f"https://github.com/{self.repo_name}/releases/expanded_assets/{encoded_tag}"
        try:
            assets_req = urllib.request.Request(assets_url, headers={"User-Agent": "VidDownloader-App"})
            with urllib.request.urlopen(assets_req, timeout=10) as assets_resp:
                html = assets_resp.read().decode("utf-8", errors="replace")
            links = re.findall(r'href="([^"]+\.exe)"', html, re.IGNORECASE)
            if links:
                href = links[0]
                dl_url = f"https://github.com{href}" if href.startswith("/") else href
        except Exception:
            dl_url = None

        if not dl_url:
            candidate_url = f"https://github.com/{self.repo_name}/releases/download/{encoded_tag}/VidDownloader.exe"
            head_req = urllib.request.Request(
                candidate_url, method="HEAD", headers={"User-Agent": "VidDownloader-App"}
            )
            with urllib.request.urlopen(head_req, timeout=10):
                dl_url = candidate_url

        return tag, "Pembaruan versi baru tersedia di GitHub Releases.", dl_url

    def run(self):
        try:
            try:
                tag, body, dl_url = self._fetch_latest_via_api()
            except urllib.error.HTTPError as http_err:
                try:
                    http_err.close()
                except Exception:
                    pass
                tag, body, dl_url = self._fetch_latest_via_web()

            remote_v = self._parse_ver(tag)
            local_v = self._parse_ver(self.current_version)

            if dl_url and remote_v > local_v:
                self.update_found.emit(tag, body, dl_url)
            else:
                self.no_update.emit(self.current_version)
        except Exception as e:
            self.error_occurred.emit(str(e))

class UpdateDownloadThread(QThread):
    progress = pyqtSignal(int)
    finished = pyqtSignal(str)
    error_occurred = pyqtSignal(str)

    def __init__(self, download_url):
        super().__init__()
        self.download_url = download_url

    def run(self):
        try:
            dest_file = os.path.join(tempfile.gettempdir(), "VidDownloader_Update.exe")
            req = urllib.request.Request(self.download_url, headers={"User-Agent": "VidDownloader-App"})
            with urllib.request.urlopen(req, timeout=30) as resp, open(dest_file, "wb") as out:
                total = int(resp.info().get("Content-Length", 0))
                downloaded = 0
                chunk_sz = 131072
                while True:
                    chunk = resp.read(chunk_sz)
                    if not chunk:
                        break
                    out.write(chunk)
                    downloaded += len(chunk)
                    if total > 0:
                        pct = int((downloaded / total) * 100)
                        self.progress.emit(pct)
            self.finished.emit(dest_file)
        except Exception as e:
            self.error_occurred.emit(str(e))

class WorkerSignals(QObject):
    progress = pyqtSignal(float, str)
    finished = pyqtSignal(str, bool)
    all_finished = pyqtSignal(str, bool)
    search_finished = pyqtSignal(list)
    playlist_ready = pyqtSignal(list, str)
    user_playlist_ready = pyqtSignal(list, str)
    play_failed = pyqtSignal(str)
    play_ready = pyqtSignal(str)

class PlayerSignals(QObject):
    stream_ready = pyqtSignal(str)
    fetch_error = pyqtSignal(str)

class CustomPlayerDialog(QDialog):
    def __init__(self, youtube_urls, parent=None, audio_device_name=""):
        super().__init__(parent)
        self.setWindowTitle("Vid Downloader - Player")
        self.resize(800, 600)
        self.setFocusPolicy(Qt.FocusPolicy.StrongFocus)
        
        self.youtube_urls = youtube_urls if isinstance(youtube_urls, list) else [youtube_urls]
        self.current_idx = 0
        self.current_temp_file = None
        
        self.player = QMediaPlayer()
        self.audio_output = QAudioOutput()
        if audio_device_name:
            for device in QMediaDevices.audioOutputs():
                if device.description() == audio_device_name:
                    self.audio_output.setDevice(device)
                    break
        self.player.setAudioOutput(self.audio_output)
        
        self.video_widget = QVideoWidget()
        self.player.setVideoOutput(self.video_widget)
        
        self.loading_label = QLabel("Memuat video...")
        self.loading_label.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self.loading_label.setStyleSheet("color: white; font-size: 18px; background-color: black;")
        
        layout = QVBoxLayout()
        layout.setContentsMargins(0, 0, 0, 0)
        layout.addWidget(self.loading_label)
        layout.addWidget(self.video_widget)
        self.setLayout(layout)
        
        self.audio_output.setVolume(0.5)
        
        self.is_stalled = False
        self.is_repeat_all = False
        self.ab_loop_active = False
        self.loop_start = 0
        self.loop_end = 0
        
        self.player.errorOccurred.connect(self.handle_error)
        self.player.mediaStatusChanged.connect(self.handle_status)
        self.player.positionChanged.connect(self.handle_position)
        
        self.signals = PlayerSignals()
        self.signals.stream_ready.connect(self.on_stream_ready)
        self.signals.fetch_error.connect(self.on_fetch_error)
        
        self.play_current_index()

    def play_current_index(self):
        if self.current_idx >= len(self.youtube_urls):
            if self.is_repeat_all and len(self.youtube_urls) > 0:
                self.current_idx = 0
            else:
                self.accept()
                return
        elif self.current_idx < 0:
            if self.is_repeat_all and len(self.youtube_urls) > 0:
                self.current_idx = len(self.youtube_urls) - 1
            else:
                self.current_idx = 0
                
        self.cleanup_temp_file()
        
        self.ab_loop_active = False
        self.loop_start = 0
        self.loop_end = 0
        
        self.video_widget.hide()
        self.loading_label.show()
        url = self.youtube_urls[self.current_idx]
        title = f"Memuat ({self.current_idx + 1}/{len(self.youtube_urls)})..."
        self.setWindowTitle(title)
        self.loading_label.setText(title)
        
        threading.Thread(target=self.bg_fetch, args=(url,), daemon=True).start()

    def bg_fetch(self, url):
        ydl_opts = {
            'quiet': True,
            'extractor_args': {'youtube': ['player_client=android,web']}
        }
        try:
            with yt_dlp.YoutubeDL(ydl_opts) as ydl:
                info = ydl.extract_info(url, download=False)
                extractor = info.get('extractor_key', '').lower()
                import tempfile
                temp_dir = tempfile.gettempdir()
                video_id = info.get('id', 'temp')
                
                if extractor == 'tiktok':
                    temp_file = os.path.join(temp_dir, f"tiktok_vid_downloader_{video_id}.mp4")
                    if not os.path.exists(temp_file):
                        dl_opts = {'format': 'best', 'quiet': True, 'outtmpl': temp_file}
                        with yt_dlp.YoutubeDL(dl_opts) as ydl_dl:
                            ydl_dl.download([url])
                else:
                    temp_file = os.path.join(temp_dir, f"yt_vid_downloader_{video_id}.mp4")
                    if not os.path.exists(temp_file):
                        dl_opts = {
                            'format': 'worstvideo[ext=mp4]+worstaudio[ext=m4a]/worst',
                            'quiet': True,
                            'outtmpl': temp_file,
                            'extractor_args': {'youtube': ['player_client=android,web']},
                            'ffmpeg_location': imageio_ffmpeg.get_ffmpeg_exe()
                        }
                        with yt_dlp.YoutubeDL(dl_opts) as ydl_dl:
                            ydl_dl.download([url])
                            
            self.signals.stream_ready.emit(temp_file)
        except Exception as e:
            self.signals.fetch_error.emit(str(e))

    def on_stream_ready(self, stream_url):
        self.current_temp_file = stream_url
        self.loading_label.hide()
        self.video_widget.show()
        self.setWindowTitle(f"Vid Downloader - Player ({self.current_idx + 1}/{len(self.youtube_urls)})")
        
        self.player.setSource(QUrl.fromLocalFile(stream_url))
        self.is_stalled = False
        self.player.play()
        
    def on_fetch_error(self, error):
        reply = QMessageBox.warning(self, "Error", f"Gagal memuat video: {error[:50]}\nLanjut ke video berikutnya?", QMessageBox.StandardButton.Yes | QMessageBox.StandardButton.No)
        if reply == QMessageBox.StandardButton.Yes:
            self.current_idx += 1
            self.play_current_index()
        else:
            self.accept()

    def handle_error(self, error, error_string):
        self.is_stalled = True
        QMessageBox.warning(self, "Error Player", error_string)
        self.current_idx += 1
        self.play_current_index()

    def handle_status(self, status):
        if status in (QMediaPlayer.MediaStatus.StalledMedia, QMediaPlayer.MediaStatus.InvalidMedia):
            self.is_stalled = True
        elif status == QMediaPlayer.MediaStatus.EndOfMedia:
            self.current_idx += 1
            self.play_current_index()
        else:
            self.is_stalled = False

    def handle_position(self, position):
        if self.ab_loop_active and self.loop_end > 0:
            if position >= self.loop_end:
                self.player.setPosition(self.loop_start)

    def keyPressEvent(self, event):
        if self.is_stalled and event.key() in (Qt.Key.Key_Space, Qt.Key.Key_Right, Qt.Key.Key_Left, Qt.Key.Key_S, Qt.Key.Key_D, Qt.Key.Key_F, Qt.Key.Key_R, Qt.Key.Key_BracketLeft, Qt.Key.Key_BracketRight, Qt.Key.Key_Backslash, Qt.Key.Key_G, Qt.Key.Key_A):
            return
            
        try:
            if event.key() == Qt.Key.Key_Space:
                if self.player.playbackState() == QMediaPlayer.PlaybackState.PlayingState:
                    self.player.pause()
                else:
                    self.player.play()
            elif event.key() == Qt.Key.Key_Up:
                vol = self.audio_output.volume()
                self.audio_output.setVolume(min(1.0, vol + 0.1))
            elif event.key() == Qt.Key.Key_Down:
                vol = self.audio_output.volume()
                self.audio_output.setVolume(max(0.0, vol - 0.1))
            elif event.key() == Qt.Key.Key_Right:
                pos = self.player.position()
                self.player.setPosition(pos + 5000)
            elif event.key() == Qt.Key.Key_Left:
                pos = self.player.position()
                self.player.setPosition(max(0, pos - 5000))
            elif event.key() == Qt.Key.Key_G:
                if not self.is_stalled:
                    self.player.stop()
                self.current_idx += 1
                self.play_current_index()
            elif event.key() == Qt.Key.Key_A:
                if not self.is_stalled:
                    self.player.stop()
                self.current_idx -= 1
                self.play_current_index()
            elif event.key() == Qt.Key.Key_S:
                self.player.setPlaybackRate(0.5)
            elif event.key() == Qt.Key.Key_D:
                self.player.setPlaybackRate(1.0)
            elif event.key() == Qt.Key.Key_F:
                self.player.setPlaybackRate(2.0)
            elif event.key() == Qt.Key.Key_BracketLeft:
                self.loop_start = self.player.position()
                self.ab_loop_active = False 
                self.setWindowTitle(f"Vid Downloader - Player [Loop A: {self.loop_start}ms]")
            elif event.key() == Qt.Key.Key_BracketRight:
                if self.loop_start >= 0:
                    self.loop_end = self.player.position()
                    if self.loop_end > self.loop_start:
                        self.ab_loop_active = True
                        self.setWindowTitle(f"Vid Downloader - Player [Loop A-B Aktif]")
                        self.player.setPosition(self.loop_start)
            elif event.key() == Qt.Key.Key_Backslash:
                self.ab_loop_active = False
                self.setWindowTitle(f"Vid Downloader - Player (Loop A-B Batal)")
            elif event.key() == Qt.Key.Key_R:
                self.is_repeat_all = not self.is_repeat_all
                status = "Aktif" if self.is_repeat_all else "Mati"
                self.setWindowTitle(f"Vid Downloader - Player (Repeat Playlist: {status})")
            elif event.key() == Qt.Key.Key_Escape:
                if not self.is_stalled:
                    self.player.stop()
                self.accept()
            else:
                super().keyPressEvent(event)
        except Exception:
            pass

    def cleanup_temp_file(self):
        try:
            if self.current_temp_file and os.path.exists(self.current_temp_file):
                self.player.setSource(QUrl())
                os.remove(self.current_temp_file)
                self.current_temp_file = None
        except Exception:
            pass

    def accept(self):
        try:
            if not self.is_stalled:
                self.player.stop()
        except Exception:
            pass
        self.cleanup_temp_file()
        super().accept()

    def closeEvent(self, event):
        try:
            if not self.is_stalled:
                self.player.stop()
        except Exception:
            pass
        self.cleanup_temp_file()
        super().closeEvent(event)

def terminate_processes_by_path(target_path):
    """Akhiri semua proses yang executable-nya persis target_path (Windows)."""
    if os.name != "nt":
        return []
    import ctypes
    from ctypes import wintypes
    kernel32 = ctypes.windll.kernel32
    psapi = ctypes.windll.psapi
    psapi.EnumProcesses.argtypes = [ctypes.POINTER(wintypes.DWORD), wintypes.DWORD,
                                    ctypes.POINTER(wintypes.DWORD)]
    kernel32.OpenProcess.restype = wintypes.HANDLE
    kernel32.QueryFullProcessImageNameW.argtypes = [
        wintypes.HANDLE, wintypes.DWORD, wintypes.LPWSTR, ctypes.POINTER(wintypes.DWORD)]
    kernel32.QueryFullProcessImageNameW.restype = wintypes.BOOL
    kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
    target = os.path.normcase(os.path.abspath(target_path))
    arr = (wintypes.DWORD * 4096)()
    needed = wintypes.DWORD()
    if not psapi.EnumProcesses(arr, ctypes.sizeof(arr), ctypes.byref(needed)):
        return []
    count = needed.value // ctypes.sizeof(wintypes.DWORD)
    own_pid = os.getpid()
    killed = []
    for index in range(count):
        pid = arr[index]
        if not pid or pid == own_pid:
            continue
        handle = kernel32.OpenProcess(0x1000 | 0x0001, False, pid)
        if not handle:
            continue
        try:
            buffer = ctypes.create_unicode_buffer(32768)
            size = wintypes.DWORD(len(buffer))
            if kernel32.QueryFullProcessImageNameW(handle, 0, buffer, ctypes.byref(size)):
                if os.path.normcase(buffer.value) == target:
                    if kernel32.TerminateProcess(handle, 1):
                        killed.append(pid)
        finally:
            kernel32.CloseHandle(handle)
    return killed


_NVDA_DLL = None
_NVDA_CHECKED = False


def _load_nvda_dll():
    """Muat nvdaControllerClient64.dll yang sudah dibundel bersama mpv."""
    global _NVDA_DLL, _NVDA_CHECKED
    if _NVDA_CHECKED:
        return _NVDA_DLL
    _NVDA_CHECKED = True
    if not hasattr(ctypes, "WinDLL"):
        return None
    bases = []
    meipass = getattr(sys, "_MEIPASS", None)
    if meipass:
        bases.append(meipass)
    bases.append(os.path.dirname(os.path.abspath(__file__)))
    bases.append(os.path.dirname(os.path.abspath(sys.executable)))
    tried = set()
    for base in bases:
        candidate = os.path.join(base, "tools", "mpv", "nvdaControllerClient64.dll")
        if candidate in tried:
            continue
        tried.add(candidate)
        if os.path.exists(candidate):
            try:
                _NVDA_DLL = ctypes.WinDLL(candidate)
                return _NVDA_DLL
            except OSError:
                continue
    return None


def speak(text):
    """Ucapkan teks lewat NVDA langsung; diam saja kalau NVDA tidak tersedia."""
    if not text:
        return False
    dll = _load_nvda_dll()
    if dll is None:
        return False
    try:
        if dll.nvdaController_testIfRunning() != 0:
            return False
        dll.nvdaController_speakText.argtypes = [ctypes.c_wchar_p]
        dll.nvdaController_speakText.restype = ctypes.c_long
        return dll.nvdaController_speakText(str(text)) == 0
    except Exception:
        return False


class MpvIPC:
    """Klien IPC minimal untuk proses mpv lewat named pipe (Windows)."""

    def __init__(self, pipe_path):
        self.pipe_path = pipe_path
        self._commands = queue.Queue()
        self._stop = threading.Event()
        self._thread = threading.Thread(target=self._run, daemon=True)
        self._thread.start()

    def _enqueue(self, args, holder):
        if self._stop.is_set() or not self._thread.is_alive():
            return False
        self._commands.put((list(args), holder))
        return True

    def send(self, *args):
        self._enqueue(args, None)

    def request(self, *args, timeout=2.0):
        """Kirim perintah dan tunggu respons mpv (dipakai untuk verifikasi)."""
        holder = {"event": threading.Event(), "response": None}
        if not self._enqueue(args, holder):
            return None
        holder["event"].wait(timeout)
        return holder["response"]

    def close(self):
        self._stop.set()
        self._commands.put(None)

    def _run(self):
        pipe = None
        deadline = time.time() + 8
        while time.time() < deadline and not self._stop.is_set():
            try:
                pipe = open(self.pipe_path, "r+b")
                break
            except OSError:
                time.sleep(0.1)
        if pipe is None:
            return
        request_id = 0
        try:
            while not self._stop.is_set():
                try:
                    item = self._commands.get(timeout=0.2)
                except queue.Empty:
                    continue
                if item is None:
                    break
                cmd, holder = item
                request_id += 1
                payload = json.dumps({"command": cmd, "request_id": request_id}) + "\n"
                try:
                    pipe.write(payload.encode("utf-8"))
                    pipe.flush()
                    while True:
                        line = pipe.readline()
                        if not line:
                            return
                        try:
                            obj = json.loads(line.decode("utf-8", "replace"))
                        except Exception:
                            continue
                        if obj.get("request_id") == request_id:
                            if holder is not None:
                                holder["response"] = obj
                                holder["event"].set()
                            break
                except Exception:
                    return
        finally:
            try:
                pipe.close()
            except Exception:
                pass


class ClipboardLinkDialog(QDialog):
    """Popup aksi untuk tautan YouTube/TikTok/Instagram yang baru disalin."""

    def __init__(self, platform, url, lang="id", parent=None):
        super().__init__(parent)
        self.choice = "close"
        self._id = lang != "en"
        title = "Tautan Terdeteksi" if self._id else "Link Detected"
        self.setWindowTitle(f"{title} - {platform}")
        self.setModal(True)
        self.setMinimumWidth(540)

        layout = QVBoxLayout(self)
        header = QLabel(platform)
        font = header.font()
        font.setBold(True)
        font.setPointSize(font.pointSize() + 2)
        header.setFont(font)
        layout.addWidget(header)

        link_label = QLabel(url)
        link_label.setWordWrap(True)
        link_label.setTextInteractionFlags(Qt.TextInteractionFlag.TextSelectableByMouse)
        layout.addWidget(link_label)

        hint = QLabel("Pilih tindakan:" if self._id else "Choose an action:")
        layout.addWidget(hint)

        button_row = QHBoxLayout()
        self.play_button = QPushButton("Putar" if self._id else "Play")
        self.download_button = QPushButton("Unduh" if self._id else "Download")
        self.close_button = QPushButton("Tutup" if self._id else "Close")
        for button in (self.play_button, self.download_button, self.close_button):
            button.setAutoDefault(True)
            button_row.addWidget(button)
        layout.addLayout(button_row)

        self.play_button.clicked.connect(lambda: self._choose("play"))
        self.download_button.clicked.connect(lambda: self._choose("download"))
        self.close_button.clicked.connect(lambda: self._choose("close"))
        self.setTabOrder(self.play_button, self.download_button)
        self.setTabOrder(self.download_button, self.close_button)
        self.play_button.setDefault(True)
        self.play_button.setFocus()

    def _choose(self, choice):
        self.choice = choice
        self.accept()


def playlist_error_message(tr, exc):
    code = str(exc)
    if code == "duplicate":
        return tr("playlist_name_duplicate")
    if code == "toolong":
        return tr("playlist_name_toolong")
    return tr("playlist_name_empty")


class PlaylistPickerDialog(QDialog):
    """Pilih playlist tujuan atau buat playlist baru."""

    def __init__(self, store, tr, speak_fn=None, parent=None):
        super().__init__(parent)
        self.store = store
        self._tr = tr
        self._speak = speak_fn or (lambda text: None)
        self.setWindowTitle(tr("playlist_picker_title"))
        self.resize(460, 360)

        layout = QVBoxLayout(self)
        self.label = QLabel(tr("playlist_picker_label"))
        layout.addWidget(self.label)

        self.list = QListWidget()
        self.list.setAccessibleName(tr("playlist_picker_label"))
        self.list.itemActivated.connect(lambda _item: self._on_add())
        self.list.itemSelectionChanged.connect(self._update_buttons)
        layout.addWidget(self.list)

        self.hint = QLabel("")
        self.hint.setWordWrap(True)
        layout.addWidget(self.hint)

        buttons = QHBoxLayout()
        self.new_button = QPushButton(tr("playlist_new_btn"))
        self.new_button.clicked.connect(self._on_new)
        self.add_button = QPushButton(tr("playlist_add_ok"))
        self.add_button.setObjectName("primaryButton")
        self.add_button.setMinimumHeight(36)
        self.add_button.setDefault(True)
        self.add_button.clicked.connect(self._on_add)
        self.cancel_button = QPushButton(tr("playlist_cancel"))
        self.cancel_button.clicked.connect(self.reject)
        buttons.addWidget(self.new_button)
        buttons.addStretch(1)
        buttons.addWidget(self.cancel_button)
        buttons.addWidget(self.add_button)
        layout.addLayout(buttons)

        QWidget.setTabOrder(self.list, self.new_button)
        QWidget.setTabOrder(self.new_button, self.add_button)
        QWidget.setTabOrder(self.add_button, self.cancel_button)

        self.refresh()

    def refresh(self, select_pid=None):
        self.list.clear()
        playlists = self.store.list_playlists()
        for pl in playlists:
            item = QListWidgetItem(f"{pl['name']} ({self._tr('playlist_count', len(pl['items']))})")
            item.setData(Qt.ItemDataRole.UserRole, pl["id"])
            self.list.addItem(item)
            if select_pid and pl["id"] == select_pid:
                self.list.setCurrentItem(item)
        self.list.setEnabled(bool(playlists))
        if not playlists:
            self.hint.setText(self._tr("playlist_store_empty"))
        else:
            self.hint.setText("")
            if self.list.currentRow() < 0:
                self.list.setCurrentRow(0)
        self._update_buttons()

    def _update_buttons(self):
        self.add_button.setEnabled(self.list.isEnabled() and self.list.currentItem() is not None)

    def selected_playlist(self):
        item = self.list.currentItem()
        if item is None:
            return None
        return self.store.get(item.data(Qt.ItemDataRole.UserRole))

    def _on_new(self):
        name, ok = QInputDialog.getText(
            self, self._tr("playlist_new_title"), self._tr("playlist_name_label")
        )
        if not ok:
            return
        try:
            created = self.store.create(name)
        except ValueError as exc:
            message = playlist_error_message(self._tr, exc)
            QMessageBox.warning(self, self._tr("playlist_new_title"), message)
            self._speak(message)
            return
        except OSError as exc:
            message = self._tr("playlist_save_failed", exc)
            QMessageBox.warning(self, self._tr("playlist_new_title"), message)
            self._speak(message)
            return
        self.refresh(select_pid=created["id"])
        message = self._tr("playlist_created", created["name"])
        self.hint.setText(message)
        self._speak(message)

    def _on_add(self):
        if self.selected_playlist() is not None:
            self.accept()


class PlaylistManagerDialog(QDialog):
    """Kelola playlist: daftar, isi, urutan, putar, ganti nama, hapus."""

    def __init__(self, store, tr, speak_fn=None, play_callback=None, parent=None):
        super().__init__(parent)
        self.store = store
        self._tr = tr
        self._speak = speak_fn or (lambda text: None)
        self.play_callback = play_callback or (lambda items, name: None)
        self.setWindowTitle(tr("playlist_manager_title"))
        self.resize(780, 520)

        layout = QVBoxLayout(self)
        columns = QHBoxLayout()

        left = QVBoxLayout()
        left.addWidget(QLabel(tr("playlist_list_label")))
        self.playlists = QListWidget()
        self.playlists.setAccessibleName(tr("playlist_list_label"))
        self.playlists.setObjectName("playlistList")
        self.playlists.currentItemChanged.connect(lambda *_: self.refresh_items())
        self.playlists.itemActivated.connect(lambda _item: self.items.setFocus())
        left.addWidget(self.playlists)
        columns.addLayout(left)

        right = QVBoxLayout()
        right.addWidget(QLabel(tr("playlist_items_label")))
        self.items = QListWidget()
        self.items.setAccessibleName(tr("playlist_items_label"))
        self.items.currentRowChanged.connect(lambda *_: self._update_buttons())
        self.items.itemActivated.connect(lambda _item: self._play_single())
        right.addWidget(self.items)
        columns.addLayout(right)

        layout.addLayout(columns)
        self.status = QLabel("")
        self.status.setWordWrap(True)
        layout.addWidget(self.status)

        primary_row = QHBoxLayout()
        primary_row.setSpacing(8)
        self.single_button = QPushButton(tr("playlist_play_single"))
        self.single_button.setObjectName("primaryButton")
        self.single_button.setMinimumHeight(36)
        self.single_button.setShortcut("Ctrl+Return")
        self.single_button.clicked.connect(self._play_single)
        primary_row.addWidget(self.single_button)
        self.play_button = QPushButton(tr("playlist_play_all"))
        self.play_button.setMinimumHeight(36)
        self.play_button.setAutoDefault(False)
        self.play_button.clicked.connect(self._play_all)
        primary_row.addWidget(self.play_button)
        self.new_button = QPushButton(tr("playlist_new_btn"))
        self.new_button.setMinimumHeight(36)
        self.new_button.setAutoDefault(False)
        self.new_button.clicked.connect(self._create_playlist)
        primary_row.addWidget(self.new_button)
        self.close_button = QPushButton(tr("playlist_close"))
        self.close_button.setMinimumHeight(36)
        self.close_button.setAutoDefault(False)
        self.close_button.clicked.connect(self.reject)
        primary_row.addStretch(1)
        primary_row.addWidget(self.close_button)
        self.single_button.setDefault(True)
        layout.addLayout(primary_row)

        edit_row = QHBoxLayout()
        edit_row.setSpacing(8)
        self.up_button = QPushButton(tr("playlist_move_up"))
        self.up_button.setShortcut("Alt+Up")
        self.up_button.clicked.connect(lambda: self._move(-1))
        self.down_button = QPushButton(tr("playlist_move_down"))
        self.down_button.setShortcut("Alt+Down")
        self.down_button.clicked.connect(lambda: self._move(1))
        self.remove_button = QPushButton(tr("playlist_remove_item"))
        self.remove_button.setObjectName("dangerButton")
        self.remove_button.clicked.connect(self._remove_item)
        self.rename_button = QPushButton(tr("playlist_rename_btn"))
        self.rename_button.clicked.connect(self._rename)
        self.delete_button = QPushButton(tr("playlist_delete_btn"))
        self.delete_button.setObjectName("dangerButton")
        self.delete_button.clicked.connect(self._delete)
        for button in (self.up_button, self.down_button, self.remove_button):
            edit_row.addWidget(button)
        separator = QFrame()
        separator.setObjectName("separator")
        separator.setFrameShape(QFrame.Shape.VLine)
        edit_row.addWidget(separator)
        for button in (self.rename_button, self.delete_button):
            edit_row.addWidget(button)
        edit_row.addStretch(1)
        layout.addLayout(edit_row)

        QWidget.setTabOrder(self.playlists, self.items)
        QWidget.setTabOrder(self.items, self.single_button)
        QWidget.setTabOrder(self.single_button, self.play_button)
        QWidget.setTabOrder(self.play_button, self.new_button)
        QWidget.setTabOrder(self.new_button, self.up_button)
        QWidget.setTabOrder(self.up_button, self.down_button)

        self.refresh_playlists()

    # ---------- daftar playlist ----------
    def refresh_playlists(self, select_pid=None):
        current = select_pid or self.current_playlist_id()
        self.playlists.clear()
        for pl in self.store.list_playlists():
            item = QListWidgetItem(f"{pl['name']} ({self._tr('playlist_count', len(pl['items']))})")
            item.setData(Qt.ItemDataRole.UserRole, pl["id"])
            self.playlists.addItem(item)
            if current and pl["id"] == current:
                self.playlists.setCurrentItem(item)
        if self.playlists.currentRow() < 0 and self.playlists.count() > 0:
            self.playlists.setCurrentRow(0)
        self.refresh_items()
        self._update_buttons()

    def current_playlist_id(self):
        item = self.playlists.currentItem()
        return item.data(Qt.ItemDataRole.UserRole) if item is not None else None

    def current_playlist(self):
        pid = self.current_playlist_id()
        return self.store.get(pid) if pid else None

    # ---------- isi playlist ----------
    def refresh_items(self, select_row=None):
        if not hasattr(self, "items"):
            return
        playlist = self.current_playlist()
        self.items.clear()
        if playlist is None:
            self.status.setText(self._tr("playlist_store_empty"))
            self._update_buttons()
            return
        for index, entry in enumerate(playlist["items"]):
            if entry.get("kind") == "album":
                track_count = entry.get("track_count") or 0
                if track_count:
                    label = self._tr("playlist_album_item", entry.get("title", "Album"), track_count)
                else:
                    label = self._tr("playlist_album_item_unknown", entry.get("title", "Album"))
            else:
                label = entry.get("title") or entry.get("video_id", "")
            self.items.addItem(f"{index + 1}. {label}")
        if select_row is not None and self.items.count() > 0:
            row = max(0, min(select_row, self.items.count() - 1))
            self.items.setCurrentRow(row)
        elif self.items.count() > 0 and self.items.currentRow() < 0:
            self.items.setCurrentRow(0)
        if not playlist["items"]:
            self.status.setText(self._tr("playlist_empty_items"))
        else:
            self.status.setText(self._tr("playlist_count_in", playlist["name"],
                                         len(playlist["items"])))
        self._update_buttons()

    def _update_buttons(self):
        if not hasattr(self, "play_button"):
            return
        playlist = self.current_playlist()
        has_playlist = playlist is not None
        has_items = bool(playlist and playlist["items"])
        row = self.items.currentRow()
        self.play_button.setEnabled(has_items)
        self.single_button.setEnabled(has_items and row >= 0)
        self.up_button.setEnabled(has_items and row > 0)
        self.down_button.setEnabled(has_items and 0 <= row < self.items.count() - 1)
        self.remove_button.setEnabled(has_items and row >= 0)
        self.rename_button.setEnabled(has_playlist)
        self.delete_button.setEnabled(has_playlist)

    # ---------- aksi ----------
    def _create_playlist(self):
        name, ok = QInputDialog.getText(
            self, self._tr("playlist_new_title"), self._tr("playlist_name_label"))
        if not ok:
            return
        try:
            created = self.store.create(name)
        except ValueError as exc:
            message = playlist_error_message(self._tr, exc)
            QMessageBox.warning(self, self._tr("playlist_manager_title"), message)
            self._speak(message)
            return
        except OSError as exc:
            self._report_save_error(exc)
            return
        self.refresh_playlists(select_pid=created["id"])
        message = self._tr("playlist_created", created["name"])
        self.status.setText(message)
        self._speak(message)

    def _report_save_error(self, exc):
        message = self._tr("playlist_save_failed", exc)
        self.status.setText(message)
        self._speak(message)

    def _play_all(self):
        self._play_from(0)

    def _play_single(self):
        playlist = self.current_playlist()
        row = self.items.currentRow()
        if not playlist or not playlist["items"] or row < 0:
            message = self._tr("playlist_empty_items")
            self.status.setText(message)
            self._speak(message)
            return
        self.play_callback([playlist["items"][row]], playlist["name"])

    def _play_from(self, row):
        playlist = self.current_playlist()
        if not playlist or not playlist["items"]:
            message = self._tr("playlist_empty_items")
            self.status.setText(message)
            self._speak(message)
            return
        entries = playlist["items"][max(0, row):]
        self.play_callback(list(entries), playlist["name"])

    def _move(self, delta):
        playlist = self.current_playlist()
        row = self.items.currentRow()
        if not playlist or row < 0:
            return
        new_row = row + delta
        try:
            moved = self.store.move_item(playlist["id"], row, delta)
        except OSError as exc:
            self._report_save_error(exc)
            return
        if not moved:
            return
        self.refresh_items(select_row=new_row)
        message = self._tr("playlist_item_moved", new_row + 1, len(playlist["items"]))
        self.status.setText(message)
        self._speak(message)

    def _remove_item(self):
        playlist = self.current_playlist()
        row = self.items.currentRow()
        if not playlist or row < 0:
            return
        try:
            removed = self.store.remove_item(playlist["id"], row)
        except OSError as exc:
            self._report_save_error(exc)
            return
        if not removed:
            return
        self.refresh_playlists(select_pid=playlist["id"])
        self.refresh_items(select_row=row)
        if playlist["items"]:
            message = self._tr("playlist_item_removed", len(playlist["items"]))
        else:
            message = self._tr("playlist_empty_items")
        self.status.setText(message)
        self._speak(message)

    def _rename(self):
        playlist = self.current_playlist()
        if not playlist:
            return
        name, ok = QInputDialog.getText(
            self, self._tr("playlist_rename_btn"), self._tr("playlist_name_label"), text=playlist["name"]
        )
        if not ok:
            return
        try:
            renamed = self.store.rename(playlist["id"], name)
        except ValueError as exc:
            message = playlist_error_message(self._tr, exc)
            QMessageBox.warning(self, self._tr("playlist_manager_title"), message)
            self._speak(message)
            return
        except OSError as exc:
            self._report_save_error(exc)
            return
        if not renamed:
            return
        self.refresh_playlists(select_pid=playlist["id"])
        self.refresh_items()
        message = self._tr("playlist_renamed", playlist["name"])
        self.status.setText(message)
        self._speak(message)

    def _delete(self):
        playlist = self.current_playlist()
        if not playlist:
            return
        answer = QMessageBox.question(
            self, self._tr("playlist_manager_title"),
            self._tr("playlist_delete_confirm", playlist["name"], len(playlist["items"])),
        )
        if answer != QMessageBox.StandardButton.Yes:
            return
        name = playlist["name"]
        try:
            deleted = self.store.delete(playlist["id"])
        except OSError as exc:
            self._report_save_error(exc)
            return
        if not deleted:
            return
        self.refresh_playlists()
        message = self._tr("playlist_deleted", name)
        self.status.setText(message)
        self._speak(message)


THEME_COLORS = {
    "Terang": {
        "bg": "#F4F6F9", "surface": "#FFFFFF", "surface2": "#EEF1F5",
        "text": "#1B2430", "muted": "#5F6B7A", "border": "#D9DEE7",
        "hover": "#EDF2FB", "accent": "#2563EB", "accent_hover": "#1D4ED8",
        "accent_pressed": "#1E40AF", "accent_muted": "#93B4F5",
        "on_accent": "#FFFFFF", "disabled": "#A7B0BD", "accent_text": "#1D4ED8", "danger": "#DC2626",
        "dark_button": "#111827", "dark_button_hover": "#1F2937",
        "focus_ring": "#1E40AF", "scroll": "#C3CAD6",
    },
    "Gelap": {
        "bg": "#1E2126", "surface": "#262A31", "surface2": "#2E333B",
        "text": "#ECEEF2", "muted": "#A5AEBA", "border": "#3A4049",
        "hover": "#303640", "accent": "#3B82F6", "accent_hover": "#2F6FDB",
        "accent_pressed": "#265FC0", "accent_muted": "#2C4E80",
        "on_accent": "#FFFFFF", "disabled": "#6E7783", "accent_text": "#7FB2FF", "danger": "#F87171",
        "dark_button": "#0F1115", "dark_button_hover": "#191D24",
        "focus_ring": "#93C5FD", "scroll": "#4A525E",
    },
    "Biru Malam": {
        "bg": "#0E141D", "surface": "#151E2A", "surface2": "#1B2634",
        "text": "#D6E0EC", "muted": "#8FA0B5", "border": "#263243",
        "hover": "#1C2838", "accent": "#3C96FF", "accent_hover": "#2C82E8",
        "accent_pressed": "#2470C9", "accent_muted": "#2A4E77",
        "on_accent": "#FFFFFF", "disabled": "#5F6E80", "accent_text": "#8CC4FF", "danger": "#F87171",
        "dark_button": "#0A1017", "dark_button_hover": "#121B26",
        "focus_ring": "#9CC8FF", "scroll": "#33445A",
    },
    "Matrix": {
        "bg": "#000000", "surface": "#08120A", "surface2": "#0C1A0E",
        "text": "#B9FFCB", "muted": "#57A96B", "border": "#14361B",
        "hover": "#0F2414", "accent": "#22C55E", "accent_hover": "#1AA34B",
        "accent_pressed": "#15803D", "accent_muted": "#1C5230",
        "on_accent": "#04150A", "disabled": "#3F6B4A", "accent_text": "#86EFAC", "danger": "#F87171",
        "dark_button": "#050A06", "dark_button_hover": "#0C1A0F",
        "focus_ring": "#86EFAC", "scroll": "#1E4A2A",
    },
}

_QSS_TEMPLATE = """
QWidget#mainWindow, QDialog {
    background-color: %(bg)s;
    color: %(text)s;
}
QLabel {
    color: %(text)s;
    background: transparent;
}
QLabel#titleLabel {
    font-size: 20pt;
    font-weight: 600;
    color: %(text)s;
}
QLabel#subtitleLabel {
    font-size: 9.5pt;
    color: %(muted)s;
}
QLabel#hintLabel {
    font-size: 9.5pt;
    color: %(muted)s;
}
QLabel#statusLabel {
    font-size: 9.5pt;
    color: %(muted)s;
}
QLineEdit {
    background-color: %(surface)s;
    border: 1px solid %(border)s;
    border-radius: 9px;
    padding: 8px 12px;
    color: %(text)s;
    selection-background-color: %(accent)s;
    selection-color: %(on_accent)s;
}
QLineEdit:focus {
    border: 2px solid %(accent)s;
    padding: 7px 11px;
}
QPushButton {
    background-color: %(surface)s;
    border: 1px solid %(border)s;
    border-radius: 9px;
    padding: 8px 18px;
    color: %(text)s;
    font-weight: 500;
}
QPushButton:hover {
    border-color: %(accent)s;
}
QPushButton:pressed {
    background-color: %(surface2)s;
}
QPushButton:focus {
    border: 2px solid %(accent)s;
    padding: 7px 17px;
}
QPushButton:disabled {
    color: %(disabled)s;
    background-color: %(surface2)s;
    border-color: %(border)s;
}
QPushButton#primaryButton {
    background-color: %(accent)s;
    border: 1px solid %(accent)s;
    color: %(on_accent)s;
    font-weight: 600;
}
QPushButton#primaryButton:hover {
    background-color: %(accent_hover)s;
    border-color: %(accent_hover)s;
}
QPushButton#primaryButton:pressed {
    background-color: %(accent_pressed)s;
}
QPushButton#primaryButton:focus {
    border: 2px solid %(focus_ring)s;
}
QPushButton#primaryButton:disabled {
    background-color: %(surface2)s;
    border-color: %(border)s;
    color: %(disabled)s;
}
QPushButton#downloadButton {
    background-color: %(surface)s;
    border: 2px solid %(accent_text)s;
    color: %(accent_text)s;
    font-weight: 600;
}
QPushButton#downloadButton:hover {
    background-color: %(hover)s;
    border-color: %(accent_text)s;
    color: %(accent_text)s;
}
QPushButton#downloadButton:focus {
    border: 2px solid %(focus_ring)s;
}
QFrame#separator {
    background-color: %(border)s;
    max-width: 1px;
    min-width: 1px;
    margin: 2px 0px;
}
QPushButton#linkButton {
    background-color: transparent;
    border: none;
    color: %(accent_text)s;
    font-weight: 600;
    padding: 6px 10px;
}
QPushButton#linkButton:hover {
    background-color: %(hover)s;
    border-radius: 8px;
}
QPushButton#linkButton:pressed {
    background-color: %(surface2)s;
    border-radius: 8px;
}
QPushButton#linkButton:focus {
    border: 2px solid %(accent_text)s;
    border-radius: 8px;
    padding: 4px 8px;
}
QPushButton#linkButton:disabled {
    background-color: transparent;
    color: %(disabled)s;
}
QListWidget {
    background-color: %(surface)s;
    border: 1px solid %(border)s;
    border-radius: 12px;
    padding: 4px;
    outline: none;
}
QListWidget::item {
    padding: 4px 8px;
    border-radius: 8px;
    margin: 1px 2px;
}
QListWidget::item:hover {
    background-color: %(hover)s;
}
QListWidget::item:selected {
    background-color: %(accent)s;
    color: %(on_accent)s;
}
QProgressBar {
    background-color: %(surface2)s;
    border: 1px solid %(border)s;
    border-radius: 7px;
    min-height: 10px;
    max-height: 10px;
    text-align: center;
    color: %(text)s;
}
QProgressBar::chunk {
    background-color: %(accent)s;
    border-radius: 6px;
}
QPushButton#dangerButton {
    color: %(danger)s;
    border-color: %(danger)s;
}
QPushButton#dangerButton:hover {
    background-color: %(surface2)s;
    border-color: %(danger)s;
}
QPushButton#dangerButton:focus {
    border: 2px solid %(danger)s;
}
QListWidget#playlistList::item:selected {
    background-color: %(accent_muted)s;
    color: %(text)s;
}
QMenu {
    background-color: %(surface)s;
    border: 1px solid %(border)s;
    border-radius: 10px;
    padding: 6px;
}
QMenu::item {
    padding: 7px 26px 7px 14px;
    border-radius: 6px;
    color: %(text)s;
}
QMenu::item:selected {
    background-color: %(accent)s;
    color: %(on_accent)s;
}
QMenu::separator {
    height: 1px;
    background-color: %(border)s;
    margin: 6px 8px;
}
QScrollBar:vertical {
    background: transparent;
    width: 10px;
    margin: 4px;
}
QScrollBar::handle:vertical {
    background-color: %(scroll)s;
    border-radius: 5px;
    min-height: 30px;
}
QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical {
    height: 0px;
}
QToolTip {
    background-color: %(surface)s;
    color: %(text)s;
    border: 1px solid %(border)s;
    padding: 6px;
}
"""


def build_stylesheet(theme_name):
    colors = THEME_COLORS.get(theme_name, THEME_COLORS["Terang"])
    return _QSS_TEMPLATE % colors


class VidDownloaderApp(QWidget):
    LANG = {
        "id": {
            "title": "Vid Downloader",
            "subtitle": "Cari, putar, dan unduh dari YouTube, TikTok, dan Instagram. Playlist tersimpan otomatis.",
            "search_placeholder": "Tempel link atau ketik judul lagu, album, atau artis...",
            "search_hint": "Masukkan Judul Video/Lagu atau Link, lalu tekan Enter:",
            "search_hint_single": "Masukkan Judul Video/Lagu atau Link, lalu tekan Enter [Mode: Lagu Tunggal]:",
            "search_hint_album": "Masukkan Judul Album Artis, lalu tekan Enter [Mode: ALBUM]:",
            "menu_search_mode": "Mode Pencarian",
            "mode_single": "Lagu / Video Tunggal (Single)",
            "mode_album": "Album Lengkap (Full Album)",
            "mode_switched": "Mode pencarian dialihkan ke: {}",
            "search_btn": "Cari / Tampilkan",
            "search_searching": "Mencari...",
            "status_found": "Ditemukan {} hasil.",
            "download_btn": "Unduh {} - {}",
            "download_btn_pitch": "Unduh {} - {} [Nada: {}]",
            "play_btn": "Putar",
            "play_album_btn": "Putar Album",
            "play_selection_btn": "Putar Pilihan",
            "play_select_hint": "Pilih lagu atau album dulu, atau masukkan link.",
            "loading_album_play": "Memuat lagu album...",
            "playing_album": "Memutar album: {}",
            "play_album_failed": "Gagal memutar album: {}",
            "menu_pitch": "Transpose Nada",
            "pitch_normal": "0 (Nada Asli)",
            "pitch_val": "{} (Semitone)",
            "menu_copy_link": "Salin Link",
            "menu_play_options": "Opsi Pemutaran",
            "play_video": "Putar Video",
            "play_audio_only": "Putar Audio Saja",
            "menu_settings": "Pengaturan",
            "menu_folder": "Ubah Folder Penyimpanan...",
            "menu_theme": "Tema",
            "menu_lang": "Bahasa",
            "menu_audio_output": "Output Audio",
            "audio_output_default": "Default Windows (Otomatis)",
            "audio_output_default_short": "Default Windows",
            "audio_output_changed": "Output audio: {}",
            "audio_output_lost": "Perangkat audio {} terputus. Beralih ke {}.",
            "link_detected_title": "Tautan Terdeteksi",
            "link_detected_hint": "Pilih tindakan:",
            "link_detect_download": "Unduh",
            "link_detect_play": "Putar",
            "link_detect_close": "Tutup",
            "menu_format": "Format Download",
            "menu_quality": "Kualitas Video",
            "audio_quality": "Kualitas Audio MP3",
            "wav_quality": "Kualitas Audio WAV",
            "success": "Sukses",
            "success_msg": "Unduhan selesai dan berhasil disimpan!",
            "error": "Error",
            "downloading": "Mengunduh... {:.1f}% ({:.1f} MB/s)",
            "download_done": "Unduhan selesai! Sedang memproses...",
            "queued_msg": "Ditambahkan ke antrean unduhan (Total: {} tugas)",
            "all_done": "Semua unduhan di antrean telah selesai dan berhasil disimpan!",
            "update_available_title": "Pembaruan Tersedia",
            "update_available_msg": "Pembaruan Vid Downloader v{} telah tersedia!\nVersi Anda saat ini: v{}\n\nCatatan Rilis:\n{}\n\nApakah Anda ingin mengunduh dan memperbarui sekarang?",
            "no_update_title": "Versi Terbaru",
            "no_update_msg": "Anda sudah menggunakan versi terbaru Vid Downloader (v{}).",
            "playlist_add_btn": "Tambah ke Playlist",
            "playlist_my_btn": "Playlist Saya",
            "playlist_picker_title": "Tambah ke Playlist",
            "playlist_picker_label": "Pilih playlist tujuan, lalu pilih Tambah:",
            "playlist_new_btn": "Playlist Baru...",
            "playlist_new_title": "Playlist Baru",
            "playlist_name_label": "Nama playlist:",
            "playlist_add_ok": "Tambah",
            "playlist_cancel": "Batal",
            "playlist_store_empty": "Belum ada playlist. Pilih Playlist Baru untuk membuatnya.",
            "playlist_added": "{} item ditambahkan ke {}.",
            "playlist_added_one": "1 item ditambahkan ke {}.",
            "playlist_duplicates": "{} item dilewati karena sudah ada di {}.",
            "playlist_nothing_added": "Tidak ada item baru untuk ditambahkan.",
            "playlist_select_first": "Pilih lagu atau album dulu.",
            "playlist_manager_title": "Playlist Saya",
            "playlist_list_label": "Daftar playlist:",
            "playlist_items_label": "Isi playlist:",
            "playlist_play_all": "Putar Semua",
            "playlist_play_single": "Putar Ini Saja",
            "playlist_remove_item": "Hapus Item",
            "playlist_move_up": "Naik",
            "playlist_move_down": "Turun",
            "playlist_rename_btn": "Ganti Nama Playlist...",
            "playlist_delete_btn": "Hapus Playlist",
            "playlist_close": "Tutup",
            "playlist_delete_confirm": "Hapus playlist {} beserta {} item di dalamnya?",
            "playlist_deleted": "Playlist {} dihapus.",
            "playlist_renamed": "Playlist diganti nama menjadi {}.",
            "playlist_name_empty": "Nama playlist tidak boleh kosong.",
            "playlist_name_duplicate": "Nama playlist sudah dipakai.",
            "playlist_name_toolong": "Nama playlist maksimal 60 karakter.",
            "playlist_empty_items": "Playlist ini masih kosong.",
            "playlist_loading": "Memuat isi playlist...",
            "playing_playlist": "Memutar playlist: {}",
            "playlist_item_moved": "Dipindah ke posisi {} dari {}.",
            "playlist_item_removed": "Item dihapus. Sisa {} item.",
            "playlist_count": "{} item",
            "playlist_album_item": "Album: {} ({} lagu)",
            "playlist_play_failed": "Gagal memutar playlist: {}",
            "playlist_created": "Playlist {} dibuat.",
            "playlist_count_in": "{}: {} item",
            "playlist_album_item_unknown": "Album: {}",
            "play_failed": "Gagal memutar: {}",
            "playlist_save_failed": "Gagal menyimpan playlist: {}"
        },
        "en": {
            "title": "Vid Downloader",
            "subtitle": "Search, play, and download from YouTube, TikTok, and Instagram. Playlists save automatically.",
            "search_placeholder": "Paste a link or type a song, album, or artist...",
            "search_hint": "Enter Video/Song Title or Link, then press Enter:",
            "search_hint_single": "Enter Video/Song Title or Link, then press Enter [Mode: Single]:",
            "search_hint_album": "Enter Album Title or Artist, then press Enter [Mode: ALBUM]:",
            "menu_search_mode": "Search Mode",
            "mode_single": "Single Song / Video",
            "mode_album": "Full Album",
            "mode_switched": "Search mode switched to: {}",
            "search_btn": "Search / View",
            "search_searching": "Searching...",
            "status_found": "Found {} results.",
            "download_btn": "Download {} - {}",
            "download_btn_pitch": "Download {} - {} [Pitch: {}]",
            "play_btn": "Play",
            "play_album_btn": "Play Album",
            "play_selection_btn": "Play Selection",
            "play_select_hint": "Select a song or album first, or enter a link.",
            "loading_album_play": "Loading album tracks...",
            "playing_album": "Playing album: {}",
            "play_album_failed": "Could not play album: {}",
            "menu_pitch": "Transpose Pitch",
            "pitch_normal": "0 (Original Pitch)",
            "pitch_val": "{} (Semitone)",
            "menu_copy_link": "Copy Link",
            "menu_play_options": "Playback Options",
            "play_video": "Play Video",
            "play_audio_only": "Play Audio Only",
            "menu_settings": "Settings",
            "menu_folder": "Change Download Folder...",
            "menu_theme": "Theme",
            "menu_lang": "Language",
            "menu_audio_output": "Audio Output",
            "audio_output_default": "Windows Default (Automatic)",
            "audio_output_default_short": "Windows Default",
            "audio_output_changed": "Audio output: {}",
            "audio_output_lost": "Audio device {} disconnected. Switched to {}.",
            "link_detected_title": "Link Detected",
            "link_detected_hint": "Choose an action:",
            "link_detect_download": "Download",
            "link_detect_play": "Play",
            "link_detect_close": "Close",
            "menu_format": "Download Format",
            "menu_quality": "Video Quality",
            "audio_quality": "MP3 Audio Quality",
            "wav_quality": "WAV Audio Quality",
            "success": "Success",
            "success_msg": "Download finished and saved successfully!",
            "error": "Error",
            "downloading": "Downloading... {:.1f}% ({:.1f} MB/s)",
            "download_done": "Download finished! Processing...",
            "queued_msg": "Added to download queue (Total: {} tasks)",
            "all_done": "All downloads in queue finished and saved successfully!",
            "update_available_title": "Update Available",
            "update_available_msg": "Vid Downloader v{} is available!\nYour current version: v{}\n\nRelease Notes:\n{}\n\nDo you want to download and update now?",
            "no_update_title": "Latest Version",
            "no_update_msg": "You are already using the latest version of Vid Downloader (v{}).",
            "playlist_add_btn": "Add to Playlist",
            "playlist_my_btn": "My Playlists",
            "playlist_picker_title": "Add to Playlist",
            "playlist_picker_label": "Choose a playlist, then select Add:",
            "playlist_new_btn": "New Playlist...",
            "playlist_new_title": "New Playlist",
            "playlist_name_label": "Playlist name:",
            "playlist_add_ok": "Add",
            "playlist_cancel": "Cancel",
            "playlist_store_empty": "No playlists yet. Choose New Playlist to create one.",
            "playlist_added": "{} items added to {}.",
            "playlist_added_one": "1 item added to {}.",
            "playlist_duplicates": "{} items skipped because they already exist in {}.",
            "playlist_nothing_added": "No new items to add.",
            "playlist_select_first": "Select a song or album first.",
            "playlist_manager_title": "My Playlists",
            "playlist_list_label": "Playlists:",
            "playlist_items_label": "Playlist contents:",
            "playlist_play_all": "Play All",
            "playlist_play_single": "Play This Only",
            "playlist_remove_item": "Remove Item",
            "playlist_move_up": "Move Up",
            "playlist_move_down": "Move Down",
            "playlist_rename_btn": "Rename Playlist...",
            "playlist_delete_btn": "Delete Playlist",
            "playlist_close": "Close",
            "playlist_delete_confirm": "Delete playlist {} with {} items?",
            "playlist_deleted": "Playlist {} deleted.",
            "playlist_renamed": "Playlist renamed to {}.",
            "playlist_name_empty": "Playlist name cannot be empty.",
            "playlist_name_duplicate": "That playlist name is already used.",
            "playlist_name_toolong": "Playlist name is limited to 60 characters.",
            "playlist_empty_items": "This playlist is still empty.",
            "playlist_loading": "Loading playlist...",
            "playing_playlist": "Playing playlist: {}",
            "playlist_item_moved": "Moved to position {} of {}.",
            "playlist_item_removed": "Item removed. {} items left.",
            "playlist_count": "{} items",
            "playlist_album_item": "Album: {} ({} tracks)",
            "playlist_play_failed": "Could not play playlist: {}",
            "playlist_created": "Playlist {} created.",
            "playlist_count_in": "{}: {} items",
            "playlist_album_item_unknown": "Album: {}",
            "play_failed": "Could not play: {}",
            "playlist_save_failed": "Could not save playlist: {}"
        }
    }

    def tr(self, key, *args):
        text = self.LANG.get(self.current_lang, self.LANG["id"]).get(key, key)
        if args:
            return text.format(*args)
        return text

    def __init__(self):
        super().__init__()
        
        self.settings = QSettings("VidDownloader", "App")
        self.current_lang = self.settings.value("lang", "id")
        self.current_theme = self.settings.value("theme", "Terang")
        self.current_format = self.settings.value("format", "Video (MP4)")
        self.current_quality = self.settings.value("quality", "1080p")
        self.current_pitch = 0 # Selalu mulai dari nada normal (0) setiap kali aplikasi dibuka agar pengguna tidak lupa
        self.current_audio_device_id = self.settings.value("audio_device_id", "") or ""
        self.current_audio_device_name = self.settings.value("audio_device_name", "") or ""
        self._mpv_devices = []
        self.mpv_ipc = None
        self._last_clipboard_text = None
        self._clipboard_dirty = True
        self._clipboard_self_change = False
        self._clipboard_own_text = None
        
        self.video_qualities = ["1080p", "720p", "480p", "Terbaik"]
        self.audio_qualities = ["320kbps", "128kbps"]
        self.wav_qualities = ["Lossless 16-bit (CD Quality)", "Studio 24-bit (Hi-Res)"]
        self.pitch_options = [-6, -5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6]
        
        # fallback fix if they somehow saved a quality not matching format
        if self.current_format == "Video (MP4)" and self.current_quality not in self.video_qualities:
            self.current_quality = "1080p"
        elif self.current_format == "Audio (MP3)" and self.current_quality not in self.audio_qualities:
            self.current_quality = "320kbps"
        elif self.current_format == "Audio (WAV)" and self.current_quality not in self.wav_qualities:
            self.current_quality = "Lossless 16-bit (CD Quality)"

        self.search_mode = self.settings.value("search_mode", "single")
        self.download_queue = queue.Queue()
        self.is_downloading = False
        self.current_download_info = {}
            
        self.setWindowTitle(self.tr("title"))
        self.resize(980, 700)
        self.setMinimumSize(780, 560)
        
        self.signals = WorkerSignals()
        self.signals.progress.connect(self.update_progress)
        self.signals.finished.connect(self.download_finished)
        self.signals.all_finished.connect(self.on_all_downloads_finished)
        self.signals.search_finished.connect(self.on_search_finished)
        self.signals.playlist_ready.connect(self.on_playlist_ready)
        self.signals.user_playlist_ready.connect(self.on_user_playlist_ready)
        self.signals.play_failed.connect(self.on_play_failed)
        self.playlist_store = PlaylistStore()
        self.is_loading_album_play = False
        self.mpv_process = None
        self.last_album_key = None

        self.media_devices = QMediaDevices(self)
        self.media_devices.audioOutputsChanged.connect(self.on_audio_outputs_changed)
        self._clipboard = QApplication.clipboard()
        self._clipboard.dataChanged.connect(self._on_clipboard_data_changed)

        default_download_path = os.path.join(os.path.expanduser("~"), "Downloads", "vid downloader")
        self.download_path = self.settings.value("download_path", default_download_path)
        
        if not os.path.exists(self.download_path):
            try:
                os.makedirs(self.download_path)
            except Exception:
                self.download_path = default_download_path
                if not os.path.exists(self.download_path):
                    os.makedirs(self.download_path)

        self.apply_theme(self.current_theme)

        self.setup_ui()
        self.refresh_mpv_audio_devices()
        self._ensure_audio_device_available(announce=True)
        QTimer.singleShot(600, self.auto_paste_clipboard)

        # Cek pembaruan di latar belakang secara hening setelah antarmuka muncul
        QTimer.singleShot(2500, lambda: self.check_for_updates(silent=True))

    def closeEvent(self, event):
        try:
            self._clipboard.dataChanged.disconnect(self._on_clipboard_data_changed)
        except Exception:
            pass
        if self.mpv_ipc is not None:
            try:
                self.mpv_ipc.close()
            except Exception:
                pass
            self.mpv_ipc = None
        if self.mpv_process is not None and self.mpv_process.poll() is None:
            try:
                self.mpv_process.terminate()
            except Exception:
                pass
        super().closeEvent(event)

    def changeEvent(self, event):
        if event.type() == QEvent.Type.ActivationChange and self.isActiveWindow():
            self.auto_paste_clipboard()
        super().changeEvent(event)

    def _on_clipboard_data_changed(self):
        self._clipboard_self_change = False
        try:
            text = self._clipboard.text().strip()
        except Exception:
            text = ""
        if self._clipboard_own_text is not None and text == self._clipboard_own_text:
            self._clipboard_dirty = False
            return
        self._clipboard_own_text = None
        self._clipboard_dirty = True

    def auto_paste_clipboard(self):
        """Tampilkan popup Unduh/Putar kalau clipboard berisi URL platform yang didukung.

        Kotak pencarian tidak diisi otomatis; pengguna memilih aksi lewat popup.
        """
        try:
            if QApplication.activeModalWidget() is not None:
                return
            clipboard = QApplication.clipboard()
            text = clipboard.text().strip()
            if not self._clipboard_dirty and text == self._last_clipboard_text:
                return
            self._clipboard_dirty = False
            self._last_clipboard_text = text
            detected = detect_clipboard_link(text)
            if not detected:
                return
            platform, url = detected
            dialog = ClipboardLinkDialog(platform, url, self.current_lang, self)
            dialog.exec()
            if dialog.choice == "download":
                self._download_url_direct(url)
            elif dialog.choice == "play":
                self._open_player([url], video_mode=True)
        except Exception:
            pass

    # ---------- Output audio ----------

    def refresh_mpv_audio_devices(self):
        self._mpv_devices = list_mpv_audio_devices()
        return self._mpv_devices

    def _default_audio_output_label(self):
        try:
            description = self.media_devices.defaultAudioOutput().description()
            if description:
                return description
        except Exception:
            pass
        return self.tr("audio_output_default_short")

    def _reset_audio_output_to_default(self):
        self.current_audio_device_id = ""
        self.current_audio_device_name = ""
        self.settings.setValue("audio_device_id", "")
        self.settings.setValue("audio_device_name", "")

    def _ensure_audio_device_available(self, announce=False):
        device_id = self.current_audio_device_id
        if not device_id:
            return True
        if not any(dev_id == device_id for dev_id, _ in self._mpv_devices):
            self.refresh_mpv_audio_devices()
        if any(dev_id == device_id for dev_id, _ in self._mpv_devices):
            return True
        lost_name = self.current_audio_device_name or device_id
        self._reset_audio_output_to_default()
        message = self.tr("audio_output_lost", lost_name, self._default_audio_output_label())
        self.status_label.setText(message)
        if announce:
            QTimer.singleShot(1200, lambda msg=message: self.speak(msg))
        return False

    def on_audio_outputs_changed(self):
        try:
            available_ids = set()
            for device in self.media_devices.audioOutputs():
                mpv_id = qt_device_to_mpv_id(device)
                if mpv_id:
                    available_ids.add(mpv_id)
            self.refresh_mpv_audio_devices()
            available_ids.update(dev_id for dev_id, _ in self._mpv_devices)
            device_id = self.current_audio_device_id
            if device_id and device_id not in available_ids:
                lost_name = self.current_audio_device_name or device_id
                self._reset_audio_output_to_default()
                if self.mpv_ipc is not None:
                    self.mpv_ipc.send("set_property", "audio-device", "auto")
                message = self.tr("audio_output_lost", lost_name, self._default_audio_output_label())
                self.status_label.setText(message)
                self.speak(message)
        except Exception:
            pass

    def set_audio_output(self, device_id, description=""):
        self.current_audio_device_id = device_id or ""
        self.current_audio_device_name = description if device_id else ""
        self.settings.setValue("audio_device_id", self.current_audio_device_id)
        self.settings.setValue("audio_device_name", self.current_audio_device_name)
        if self.current_audio_device_id:
            label = description or self.current_audio_device_id
        else:
            label = self.tr("audio_output_default_short")
        message = self.tr("audio_output_changed", label)
        self.status_label.setText(message)
        self.speak(message)
        if self.mpv_ipc is not None:
            self.mpv_ipc.send("set_property", "audio-device", self.current_audio_device_id or "auto")

    def apply_theme(self, theme_name):
        from PyQt6.QtGui import QPalette, QColor
        app = QApplication.instance()
        app.setStyle("Fusion")
        
        self.current_theme = theme_name
        self.settings.setValue("theme", theme_name)
        
        if theme_name == "Gelap":
            p = QPalette()
            p.setColor(QPalette.ColorRole.Window, QColor(53, 53, 53))
            p.setColor(QPalette.ColorRole.WindowText, Qt.GlobalColor.white)
            p.setColor(QPalette.ColorRole.Base, QColor(25, 25, 25))
            p.setColor(QPalette.ColorRole.AlternateBase, QColor(53, 53, 53))
            p.setColor(QPalette.ColorRole.ToolTipBase, Qt.GlobalColor.white)
            p.setColor(QPalette.ColorRole.ToolTipText, Qt.GlobalColor.white)
            p.setColor(QPalette.ColorRole.Text, Qt.GlobalColor.white)
            p.setColor(QPalette.ColorRole.Button, QColor(53, 53, 53))
            p.setColor(QPalette.ColorRole.ButtonText, Qt.GlobalColor.white)
            p.setColor(QPalette.ColorRole.BrightText, Qt.GlobalColor.red)
            p.setColor(QPalette.ColorRole.Link, QColor(42, 130, 218))
            p.setColor(QPalette.ColorRole.Highlight, QColor(42, 130, 218))
            p.setColor(QPalette.ColorRole.HighlightedText, Qt.GlobalColor.black)
            app.setPalette(p)
        elif theme_name == "Biru Malam":
            p = QPalette()
            p.setColor(QPalette.ColorRole.Window, QColor(20, 25, 35))
            p.setColor(QPalette.ColorRole.WindowText, QColor(200, 210, 220))
            p.setColor(QPalette.ColorRole.Base, QColor(10, 15, 20))
            p.setColor(QPalette.ColorRole.AlternateBase, QColor(20, 25, 35))
            p.setColor(QPalette.ColorRole.ToolTipBase, QColor(200, 210, 220))
            p.setColor(QPalette.ColorRole.ToolTipText, Qt.GlobalColor.white)
            p.setColor(QPalette.ColorRole.Text, QColor(200, 210, 220))
            p.setColor(QPalette.ColorRole.Button, QColor(30, 40, 55))
            p.setColor(QPalette.ColorRole.ButtonText, QColor(200, 210, 220))
            p.setColor(QPalette.ColorRole.BrightText, Qt.GlobalColor.red)
            p.setColor(QPalette.ColorRole.Link, QColor(60, 150, 255))
            p.setColor(QPalette.ColorRole.Highlight, QColor(60, 150, 255))
            p.setColor(QPalette.ColorRole.HighlightedText, Qt.GlobalColor.white)
            app.setPalette(p)
        elif theme_name == "Matrix":
            p = QPalette()
            p.setColor(QPalette.ColorRole.Window, Qt.GlobalColor.black)
            p.setColor(QPalette.ColorRole.WindowText, QColor(0, 255, 0))
            p.setColor(QPalette.ColorRole.Base, QColor(5, 5, 5))
            p.setColor(QPalette.ColorRole.AlternateBase, Qt.GlobalColor.black)
            p.setColor(QPalette.ColorRole.ToolTipBase, Qt.GlobalColor.black)
            p.setColor(QPalette.ColorRole.ToolTipText, QColor(0, 255, 0))
            p.setColor(QPalette.ColorRole.Text, QColor(0, 255, 0))
            p.setColor(QPalette.ColorRole.Button, QColor(10, 20, 10))
            p.setColor(QPalette.ColorRole.ButtonText, QColor(0, 255, 0))
            p.setColor(QPalette.ColorRole.BrightText, Qt.GlobalColor.red)
            p.setColor(QPalette.ColorRole.Link, QColor(0, 200, 0))
            p.setColor(QPalette.ColorRole.Highlight, QColor(0, 150, 0))
            p.setColor(QPalette.ColorRole.HighlightedText, Qt.GlobalColor.black)
            app.setPalette(p)
        else: # Terang (Default)
            app.setPalette(app.style().standardPalette())
        from PyQt6.QtGui import QFont
        app.setFont(QFont("Segoe UI", 10))
        app.setStyleSheet(build_stylesheet(theme_name))

    def setup_ui(self):
        self.setObjectName("mainWindow")
        main_layout = QVBoxLayout(self)
        main_layout.setContentsMargins(22, 20, 22, 18)
        main_layout.setSpacing(12)

        header_layout = QVBoxLayout()
        header_layout.setSpacing(2)
        title_label = QLabel(self.tr("title"))
        title_label.setObjectName("titleLabel")
        subtitle_label = QLabel(self.tr("subtitle"))
        subtitle_label.setObjectName("subtitleLabel")
        header_layout.addWidget(title_label)
        header_layout.addWidget(subtitle_label)
        main_layout.addLayout(header_layout)

        hint_key = "search_hint_album" if self.search_mode == "album" else "search_hint_single"
        self.url_label = QLabel(self.tr(hint_key))
        self.url_label.setObjectName("hintLabel")
        main_layout.addWidget(self.url_label)

        url_layout = QHBoxLayout()
        url_layout.setSpacing(10)
        self.url_entry = QLineEdit()
        self.url_entry.setObjectName("searchInput")
        self.url_entry.setPlaceholderText(self.tr("search_placeholder"))
        self.url_entry.setMinimumHeight(40)
        self.url_entry.setClearButtonEnabled(True)
        self.url_entry.returnPressed.connect(self.perform_search_or_resolve)
        self.url_entry.textChanged.connect(self.update_play_button_text)
        self.url_entry.installEventFilter(self)
        url_layout.addWidget(self.url_entry)

        self.search_button = QPushButton(self.tr("search_btn"))
        self.search_button.setObjectName("primaryButton")
        self.search_button.setMinimumHeight(40)
        self.search_button.setMinimumWidth(132)
        self.search_button.clicked.connect(self.perform_search_or_resolve)
        url_layout.addWidget(self.search_button)
        main_layout.addLayout(url_layout)

        from PyQt6.QtWidgets import QAbstractItemView
        self.results_list = QListWidget()
        self.results_list.setSelectionMode(QAbstractItemView.SelectionMode.ExtendedSelection)
        self.results_list.setMinimumHeight(240)
        self.results_list.setSpacing(2)
        self.results_list.itemActivated.connect(self.on_list_item_activated)
        self.results_list.setContextMenuPolicy(Qt.ContextMenuPolicy.CustomContextMenu)
        self.results_list.customContextMenuRequested.connect(self.show_context_menu)
        self.results_list.itemSelectionChanged.connect(self.update_play_button_text)
        main_layout.addWidget(self.results_list, 1)

        self.status_label = QLabel("")
        self.status_label.setObjectName("statusLabel")
        self.status_label.setAlignment(Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignVCenter)
        main_layout.addWidget(self.status_label)

        action_row = QHBoxLayout()
        action_row.setSpacing(10)
        self.play_button = QPushButton(self.tr("play_btn"))
        self.play_button.setObjectName("primaryButton")
        self.play_button.setMinimumHeight(46)
        self.play_button.setEnabled(False)
        self.play_button.clicked.connect(self.play_current_selection)
        action_row.addWidget(self.play_button, 1)

        self.download_button = QPushButton(self.tr("download_btn", self.current_format, self.current_quality))
        self.download_button.setObjectName("downloadButton")
        self.download_button.setMinimumHeight(46)
        self.download_button.clicked.connect(self.start_download)
        action_row.addWidget(self.download_button, 1)
        main_layout.addLayout(action_row)

        playlist_row = QHBoxLayout()
        playlist_row.setSpacing(10)
        self.add_playlist_button = QPushButton(self.tr("playlist_add_btn"))
        self.add_playlist_button.setObjectName("linkButton")
        self.add_playlist_button.setMinimumHeight(32)
        self.add_playlist_button.setEnabled(False)
        self.add_playlist_button.clicked.connect(self.add_selected_to_playlist)
        playlist_row.addWidget(self.add_playlist_button, 1)

        self.my_playlists_button = QPushButton(self.tr("playlist_my_btn"))
        self.my_playlists_button.setObjectName("linkButton")
        self.my_playlists_button.setMinimumHeight(32)
        self.my_playlists_button.clicked.connect(self.open_playlist_manager)
        playlist_row.addWidget(self.my_playlists_button, 1)
        main_layout.addLayout(playlist_row)

        self.progress_bar = QProgressBar()
        self.progress_bar.setValue(0)
        self.progress_bar.hide()
        main_layout.addWidget(self.progress_bar)

        QWidget.setTabOrder(self.url_entry, self.search_button)
        QWidget.setTabOrder(self.search_button, self.results_list)
        QWidget.setTabOrder(self.results_list, self.play_button)
        QWidget.setTabOrder(self.play_button, self.download_button)
        QWidget.setTabOrder(self.download_button, self.add_playlist_button)
        QWidget.setTabOrder(self.add_playlist_button, self.my_playlists_button)

    def eventFilter(self, source, event):
        # Quick jump to results list or format menu using Down arrow
        if source == self.url_entry and event.type() == QEvent.Type.KeyPress:
            if event.key() == Qt.Key.Key_Down:
                if self.results_list.count() > 0:
                    self.results_list.setFocus()
                    self.results_list.setCurrentRow(0)
                else:
                    self.url_entry.setFocus()
                return True
        return super().eventFilter(source, event)

    def keyPressEvent(self, event):
        from PyQt6.QtCore import Qt
        # Pintasan Ctrl+M untuk toggle mode pencarian (Single <-> Album)
        if event.modifiers() == Qt.KeyboardModifier.ControlModifier and event.key() == Qt.Key.Key_M:
            new_mode = "album" if self.search_mode == "single" else "single"
            self.set_search_mode(new_mode)
            return

        # Pintasan Ctrl+Shift+P untuk menambah pilihan ke playlist
        if (event.modifiers() == (Qt.KeyboardModifier.ControlModifier | Qt.KeyboardModifier.ShiftModifier)
                and event.key() == Qt.Key.Key_P):
            self.add_selected_to_playlist()
            return

        if event.key() == Qt.Key.Key_Escape:
            if getattr(self, "saved_album_entries", None) is not None:
                selected = self.results_list.selectedItems()
                restore_key = None
                if selected:
                    data = selected[0].data(Qt.ItemDataRole.UserRole)
                    if isinstance(data, dict):
                        restore_key = data.get('browseId')
                if not restore_key:
                    restore_key = getattr(self, 'last_album_key', None)
                self.results_list.clear()
                self.on_search_finished(self.saved_album_entries, restore_key=restore_key)
                self.saved_album_entries = None
                self.status_label.setText(self.tr("status_found", self.results_list.count()))
            else:
                super().keyPressEvent(event)
        else:
            super().keyPressEvent(event)

    def perform_search_or_resolve(self):
        query = self.url_entry.text().strip()
        if not query:
            return

        self.status_label.setText(self.tr("search_searching"))
        self.results_list.clear()
        
        threading.Thread(target=self.bg_search, args=(query,), daemon=True).start()

    def bg_search(self, query):
        ydl_opts = {
            'quiet': True,
            'extract_flat': True,
            'extractor_args': {'youtube': ['player_client=android,web']}
        }
        try:
            is_url = query.startswith("http://") or query.startswith("https://")
            is_album_mode = False
            clean_query = query

            if not is_url:
                if query.lower().startswith("album:"):
                    is_album_mode = True
                    clean_query = query[6:].strip()
                elif getattr(self, "search_mode", "single") == "album":
                    is_album_mode = True
                    clean_query = query.strip()

            if is_album_mode:
                try:
                    from ytmusicapi import YTMusic
                except ImportError:
                    self.signals.finished.emit("Error: ytmusicapi belum diinstall.", False)
                    return
                yt = YTMusic()
                results = yt.search(clean_query, filter='albums', limit=50)[:50]
                entries = []
                for res in results:
                    title = res.get('title', 'Unknown Album')
                    artists = ", ".join([a['name'] for a in res.get('artists', [])])
                    year = res.get('year', '')
                    display_title = f"{title} ({year}) - {artists}" if year else f"{title} - {artists}"
                    thumbs = res.get('thumbnails', [])
                    thumb_url = thumbs[-1]['url'] if thumbs else None
                    entries.append({
                        'title': display_title,
                        '__is_ytmusic_album': True,
                        'browseId': res.get('browseId'),
                        'playlistId': res.get('playlistId'),
                        'thumbnail': thumb_url,
                        'webpage_url': f"https://music.youtube.com/playlist?list={res.get('playlistId')}"
                    })
            else:
                with yt_dlp.YoutubeDL(ydl_opts) as ydl:
                    if is_url:
                        info = ydl.extract_info(query, download=False)
                        if 'entries' in info:
                            entries = info['entries']
                            pl_title = info.get('title')
                            for i, e in enumerate(entries):
                                if e:
                                    e['__playlist_title'] = pl_title
                                    e['__playlist_index'] = i + 1
                        else:
                            entries = [info]
                    else:
                        info = ydl.extract_info(f"ytsearch50:{query}", download=False)
                        entries = info.get('entries', [])
                
            # Download thumbnails concurrently
            import urllib.request
            from concurrent.futures import ThreadPoolExecutor
            
            def fetch_thumb(item):
                if item and item.get('thumbnail'):
                    try:
                        req = urllib.request.Request(item['thumbnail'], headers={'User-Agent': 'Mozilla/5.0'})
                        resp = urllib.request.urlopen(req, timeout=3)
                        item['thumb_bytes'] = resp.read()
                    except:
                        pass
            
            with ThreadPoolExecutor(max_workers=5) as executor:
                executor.map(fetch_thumb, entries)
            
            self.signals.search_finished.emit(entries)
        except Exception as e:
            self.signals.finished.emit(f"Error: {str(e)[:50]}", False)

    def on_search_finished(self, entries, restore_key=None):
        self.results_list.clear()
        self.last_search_entries = entries
        self.status_label.setText(self.tr("status_found", len(entries)))
        from PyQt6.QtCore import QSize
        from PyQt6.QtGui import QIcon, QPixmap
        self.results_list.setIconSize(QSize(96, 54))
        
        for item in entries:
            if not item: continue
            title = item.get('title', 'Unknown Title')
            url = item.get('webpage_url') or item.get('original_url') or item.get('url', '')
            duration = item.get('duration')
            dur_str = f" ({int(duration)//60}:{int(duration)%60:02d})" if duration else ""
            
            list_item = QListWidgetItem(f"{title}{dur_str}")
            
            item_data = {
                'url': url,
                'title': title,
                'playlist_title': item.get('__playlist_title'),
                'playlist_index': item.get('__playlist_index'),
                '__is_ytmusic_album': item.get('__is_ytmusic_album'),
                'browseId': item.get('browseId'),
                'playlistId': item.get('playlistId')
            }
            list_item.setData(Qt.ItemDataRole.UserRole, item_data)
            
            thumb_bytes = item.get('thumb_bytes')
            if thumb_bytes:
                pixmap = QPixmap()
                pixmap.loadFromData(thumb_bytes)
                if not pixmap.isNull():
                    list_item.setIcon(QIcon(pixmap.scaled(96, 54, Qt.AspectRatioMode.KeepAspectRatio, Qt.TransformationMode.SmoothTransformation)))
            
            self.results_list.addItem(list_item)
            
        restore_item = None
        if restore_key:
            for i in range(self.results_list.count()):
                it = self.results_list.item(i)
                data = it.data(Qt.ItemDataRole.UserRole)
                if isinstance(data, dict) and (data.get('browseId') == restore_key or data.get('url') == restore_key):
                    restore_item = it
                    break
        if restore_item is not None:
            self.results_list.setFocus()
            self.results_list.setCurrentItem(restore_item)
            self.results_list.scrollToItem(restore_item, QAbstractItemView.ScrollHint.PositionAtCenter)
        elif self.results_list.count() > 0:
            self.results_list.setFocus()
            self.results_list.setCurrentRow(0)
            self.results_list.scrollToTop()
        self.update_play_button_text()

    def select_item_at(self, position):
        """Pastikan menu konteks bekerja pada baris yang diklik, bukan pilihan lama."""
        item = self.results_list.itemAt(position)
        if item is not None and not item.isSelected():
            self.results_list.clearSelection()
            self.results_list.setCurrentItem(item)
        return item

    def show_context_menu(self, position):
        self.select_item_at(position)
        from PyQt6.QtWidgets import QMenu
        from PyQt6.QtGui import QAction
        menu = QMenu(self)
        
        # Opsi Pemutaran & Salin Link (jika ada item yang dipilih)
        selected_items = self.results_list.selectedItems()
        if selected_items:
            play_menu = menu.addMenu(self.tr("menu_play_options"))
            play_video_action = QAction(self.tr("play_video"), self)
            play_video_action.triggered.connect(lambda: self.play_selected_items(video_mode=True))
            play_menu.addAction(play_video_action)

            play_audio_action = QAction(self.tr("play_audio_only"), self)
            play_audio_action.triggered.connect(lambda: self.play_selected_items(video_mode=False))
            play_menu.addAction(play_audio_action)
            menu.addSeparator()

            copy_action = QAction(self.tr("menu_copy_link"), self)
            copy_action.triggered.connect(self.copy_link)
            menu.addAction(copy_action)
            menu.addSeparator()

        # Mode Pencarian (Lagu Tunggal vs Album Penuh)
        mode_menu = menu.addMenu(self.tr("menu_search_mode"))
        for m_key, m_label in [("single", self.tr("mode_single")), ("album", self.tr("mode_album"))]:
            action = QAction(m_label, self)
            action.setCheckable(True)
            if self.search_mode == m_key:
                action.setChecked(True)
            action.triggered.connect(lambda checked, mode=m_key: self.set_search_mode(mode))
            mode_menu.addAction(action)

        menu.addSeparator()

        settings_menu = menu.addMenu(self.tr("menu_settings"))
        
        folder_action = QAction(self.tr("menu_folder"), self)
        folder_action.triggered.connect(self.browse_folder)
        settings_menu.addAction(folder_action)
        settings_menu.addSeparator()
        
        tema_menu = settings_menu.addMenu(self.tr("menu_theme"))
        for t_name in ["Terang", "Gelap", "Biru Malam", "Matrix"]:
            action = QAction(t_name, self)
            action.setCheckable(True)
            if self.current_theme == t_name:
                action.setChecked(True)
            action.triggered.connect(lambda checked, name=t_name: self.apply_theme(name))
            tema_menu.addAction(action)
            
        lang_menu = settings_menu.addMenu(self.tr("menu_lang"))
        for l_code, l_name in [("id", "Indonesia"), ("en", "English")]:
            action = QAction(l_name, self)
            action.setCheckable(True)
            if self.current_lang == l_code:
                action.setChecked(True)
            action.triggered.connect(lambda checked, code=l_code: self.change_lang(code))
            lang_menu.addAction(action)

        self.refresh_mpv_audio_devices()
        audio_menu = settings_menu.addMenu(self.tr("menu_audio_output"))
        default_output_action = QAction(self.tr("audio_output_default"), self)
        default_output_action.setCheckable(True)
        default_output_action.setChecked(not self.current_audio_device_id)
        default_output_action.triggered.connect(lambda: self.set_audio_output("", ""))
        audio_menu.addAction(default_output_action)
        for dev_id, dev_desc in self._mpv_devices:
            action = QAction(dev_desc, self)
            action.setCheckable(True)
            action.setChecked(self.current_audio_device_id == dev_id)
            action.triggered.connect(
                lambda checked, i=dev_id, d=dev_desc: self.set_audio_output(i, d))
            audio_menu.addAction(action)

        menu.addSeparator()
        
        format_menu = menu.addMenu(self.tr("menu_format"))
        for f_name in ["Video (MP4)", "Audio (MP3)", "Audio (WAV)"]:
            action = QAction(f_name, self)
            action.setCheckable(True)
            if self.current_format == f_name:
                action.setChecked(True)
            action.triggered.connect(lambda checked, name=f_name: self.change_format(name))
            format_menu.addAction(action)
            
        if self.current_format == "Video (MP4)":
            qualities = self.video_qualities
            q_label = self.tr("menu_quality")
        elif self.current_format == "Audio (WAV)":
            qualities = self.wav_qualities
            q_label = self.tr("wav_quality")
        else:
            qualities = self.audio_qualities
            q_label = self.tr("audio_quality")

        quality_menu = menu.addMenu(q_label)
        for q_name in qualities:
            action = QAction(q_name, self)
            action.setCheckable(True)
            if self.current_quality == q_name:
                action.setChecked(True)
            action.triggered.connect(lambda checked, name=q_name: self.change_quality(name))
            quality_menu.addAction(action)

        pitch_menu = menu.addMenu(self.tr("menu_pitch"))
        for p_val in self.pitch_options:
            if p_val == 0:
                p_text = self.tr("pitch_normal")
            elif p_val > 0:
                p_text = f"+{p_val} (Naik {p_val})" if self.current_lang == "id" else f"+{p_val} (Pitch Up {p_val})"
            else:
                p_text = f"{p_val} (Turun {abs(p_val)})" if self.current_lang == "id" else f"{p_val} (Pitch Down {abs(p_val)})"
            action = QAction(p_text, self)
            action.setCheckable(True)
            if self.current_pitch == p_val:
                action.setChecked(True)
            action.triggered.connect(lambda checked, v=p_val: self.change_pitch(v))
            pitch_menu.addAction(action)

        menu.addSeparator()
        info_menu_title = "Info & Bantuan" if self.current_lang == "id" else "Info & Help"
        info_menu = menu.addMenu(info_menu_title)

        update_text = "Periksa Pembaruan..." if self.current_lang == "id" else "Check for Updates..."
        update_action = QAction(update_text, self)
        update_action.triggered.connect(lambda: self.check_for_updates(silent=False))
        info_menu.addAction(update_action)

        help_text = "Bantuan & Pintasan" if self.current_lang == "id" else "Help & Shortcuts"
        help_action = QAction(help_text, self)
        help_action.triggered.connect(self.show_help_dialog)
        info_menu.addAction(help_action)
        
        about_text = "Tentang Aplikasi" if self.current_lang == "id" else "About Application"
        about_action = QAction(about_text, self)
        about_action.triggered.connect(self.show_about_dialog)
        info_menu.addAction(about_action)
        
        donate_text = "Dukung / Donasi (GoPay)" if self.current_lang == "id" else "Support / Donate (GoPay)"
        donate_action = QAction(donate_text, self)
        donate_action.triggered.connect(self.show_donate_dialog)
        info_menu.addAction(donate_action)

        menu.exec(self.results_list.viewport().mapToGlobal(position))

    def show_help_dialog(self):
        title = "Bantuan & Pintasan" if self.current_lang == "id" else "Help & Shortcuts"
        text = ("FITUR UTAMA:\n"
                "- Transpose Nada Real-Time: Saat memutar video/audio, tekan angka 1 (Turun 1 nada), 2 (Reset normal 0), 3 (Naik 1 nada) seketika tanpa mengubah tempo lagu.\n"
                "- Opsi Pemutaran: Tekan tombol Aplikasi (klik kanan) pada lagu untuk memilih 'Putar Video' atau 'Putar Audio Saja' secara responsif tanpa menunggu download selesai.\n"
                "- Mode Pencarian: Tersedia mode 'Lagu / Video Tunggal' atau 'Album Lengkap' di Menu Konteks atau tekan Ctrl+M.\n"
                "- Format & Kualitas: Mendukung Video MP4, Audio MP3 (hingga 320kbps), dan WAV Uncompressed PCM (16-bit CD & 24-bit Hi-Res).\n"
                "- Antrean Unduhan: Tombol unduh selalu aktif sehingga Anda dapat terus menambahkan lagu/album baru saat unduhan lain sedang berjalan.\n"
                "- Tombol Putar: Putar lagu terpilih, beberapa lagu sekaligus, atau langsung Putar Album dari daftar album.\n\n"
                "- Playlist: Klik kanan lagu atau album lalu pilih Tambah ke Playlist, atau tekan tombol Playlist Saya untuk memutar dan mengatur urutan. Playlist tersimpan permanen.\n\n"
                "PINTASAN PEMUTAR (PLAYER SHORTCUTS):\n"
                "- 1 : Transpose Turun (-1 semitone)\n"
                "- 2 : Transpose Normal (0 semitone)\n"
                "- 3 : Transpose Naik (+1 semitone)\n"
                "- S : Lambat (0.5x)\n"
                "- D : Normal (1.0x)\n"
                "- F : Cepat (2.0x)\n"
                "- Spasi : Putar / Jeda (Play/Pause)\n"
                "- Panah Kanan/Kiri : Maju / Mundur 5 detik\n"
                "- Panah Atas/Bawah : Volume Naik / Turun\n"
                "- [ / ] : Setel Loop A / Loop B\n"
                "- \\ : Batalkan Loop\n"
                "- R : Ulangi Lagu (Repeat Toggle)\n"
                "- G / A : Lagu Berikutnya / Lagu Sebelumnya\n"
                "- Esc / Q : Tutup Pemutar\n\n"
                "PINTASAN UTAMA:\n"
                "- Ctrl+M : Beralih Mode Pencarian.\n"
                "- Ctrl+Shift+P : Tambah pilihan ke playlist.\n"
                "- Enter / Ctrl+Enter : Di Playlist Saya, putar item terpilih saja.\n"
                "  Di pemutar: H membacakan daftar pintasan.\n"
                "- Panah Bawah : Dari kotak pencarian langsung ke daftar hasil.\n"
                "- Enter : Putar video lagu terpilih.") if self.current_lang == "id" else (
                "MAIN FEATURES:\n"
                "- Real-Time Transpose: During playback, press 1 (Down -1), 2 (Normal 0), 3 (Up +1) without altering tempo.\n"
                "- Playback Options: Press Application Key (right click) on track to choose 'Play Video' or 'Play Audio Only' responsively.\n"
                "- Search Mode: 'Single Track' or 'Full Album' via Context Menu or Ctrl+M.\n"
                "- Format & Quality: MP4, MP3, and WAV Lossless PCM.\n"
                "- Play Button: Play the selected song, multiple selections, or Play Album directly from the album list.\n\n"
                "- Playlists: Right-click a song or album and choose Add to Playlist, or use the My Playlists button to play and reorder. Playlists are saved permanently.\n\n"
                "PLAYER SHORTCUTS:\n"
                "- 1 / 2 / 3 : Transpose Down / Normal / Up\n"
                "- S / D / F : Slow (0.5x) / Normal (1.0x) / Fast (2.0x)\n"
                "- Spacebar : Play / Pause\n"
                "- Right/Left Arrow : Seek 5s\n"
                "- Up/Down Arrow : Volume\n"
                "- [ / ] : A-B Loop\n"
                "- \\ : Clear Loop\n"
                "- R : Repeat Toggle\n"
                "- G / A : Next / Previous Track\n"
                "- Esc / Q : Close Player\n"
                "- Enter / Ctrl+Enter : In My Playlists, play only the selected item.")
        from PyQt6.QtWidgets import QMessageBox
        QMessageBox.information(self, title, text)

    def show_about_dialog(self):
        title = "Tentang Aplikasi" if self.current_lang == "id" else "About Application"
        text = "Vid Downloader\n\nAplikasi super ringan dan aksesibel (ramah pembaca layar) untuk mencari, memutar, dan mengunduh video serta audio dari YouTube dan platform lainnya.\n\nPembuat: Ajang Berbagi" if self.current_lang == "id" else "Vid Downloader\n\nA super lightweight and accessible application to search, play, and download video and audio from YouTube and other platforms.\n\nCreator: Ajang Berbagi"
        from PyQt6.QtWidgets import QMessageBox
        QMessageBox.information(self, title, text)

    def show_donate_dialog(self):
        title = "Donasi" if self.current_lang == "id" else "Donate"
        text = "Dukung terus pengembangan aplikasi ini dengan memberikan donasi seikhlasnya.\n\nGoPay: 085883879200\nAtas nama: Mahfud PG\n\nTerima kasih banyak atas dukungan Anda!" if self.current_lang == "id" else "Support the continuous development of this application by donating.\n\nGoPay: 085883879200\nName: Mahfud PG\n\nThank you very much for your support!"
        from PyQt6.QtWidgets import QMessageBox
        QMessageBox.information(self, title, text)

    def set_search_mode(self, mode):
        self.search_mode = mode
        self.settings.setValue("search_mode", mode)
        hint_key = "search_hint_album" if mode == "album" else "search_hint_single"
        self.url_label.setText(self.tr(hint_key))
        mode_name = self.tr("mode_album") if mode == "album" else self.tr("mode_single")
        self.status_label.setText(self.tr("mode_switched", mode_name))

    def update_download_button_text(self):
        if not hasattr(self, 'download_button'):
            return
        if self.current_pitch != 0:
            sign = "+" if self.current_pitch > 0 else ""
            pitch_str = f"{sign}{self.current_pitch}"
            btn_text = self.tr("download_btn_pitch", self.current_format, self.current_quality, pitch_str)
        else:
            btn_text = self.tr("download_btn", self.current_format, self.current_quality)
        self.download_button.setText(btn_text)

    def change_lang(self, code):
        self.current_lang = code
        self.settings.setValue("lang", code)
        self.setWindowTitle(self.tr("title"))
        hint_key = "search_hint_album" if self.search_mode == "album" else "search_hint_single"
        self.url_label.setText(self.tr(hint_key))
        self.search_button.setText(self.tr("search_btn"))
        self.update_download_button_text()
        self.update_play_button_text()
        self.update_playlist_buttons()
        if self.status_label.text() == "Mencari..." or self.status_label.text() == "Searching...":
            self.status_label.setText(self.tr("search_searching"))

    def change_format(self, fmt):
        self.current_format = fmt
        self.settings.setValue("format", fmt)
        if fmt == "Video (MP4)":
            if self.current_quality not in self.video_qualities:
                self.current_quality = "1080p"
        elif fmt == "Audio (WAV)":
            if self.current_quality not in self.wav_qualities:
                self.current_quality = "Lossless 16-bit (CD Quality)"
        else:
            if self.current_quality not in self.audio_qualities:
                self.current_quality = "320kbps"
        self.settings.setValue("quality", self.current_quality)
        self.update_download_button_text()
        
    def change_quality(self, qlt):
        self.current_quality = qlt
        self.settings.setValue("quality", qlt)
        self.update_download_button_text()

    def change_pitch(self, pitch_val):
        self.current_pitch = int(pitch_val)
        self.update_download_button_text()
        sign = "+" if self.current_pitch > 0 else ""
        msg = f"Transpose Nada: {sign}{self.current_pitch}" if self.current_pitch != 0 else "Transpose Nada: Normal (0)"
        self.status_label.setText(msg)

    def check_for_updates(self, silent=True):
        if hasattr(self, 'update_checker') and self.update_checker.isRunning():
            return
        if not silent:
            self.status_label.setText("Memeriksa pembaruan..." if self.current_lang == "id" else "Checking for updates...")
        self.update_checker = UpdateCheckerThread(APP_VERSION, GITHUB_REPO, silent=silent)
        self.update_checker.update_found.connect(self.on_update_found)
        self.update_checker.no_update.connect(lambda cur_v: self.on_no_update(cur_v, silent))
        self.update_checker.error_occurred.connect(lambda err: self.on_update_error(err, silent))
        self.update_checker.start()

    def on_update_found(self, tag, notes, dl_url):
        title = self.tr("update_available_title")
        msg = self.tr("update_available_msg", tag, APP_VERSION, notes)
        reply = QMessageBox.question(
            self,
            title,
            msg,
            QMessageBox.StandardButton.Yes | QMessageBox.StandardButton.No,
            QMessageBox.StandardButton.Yes
        )
        if reply == QMessageBox.StandardButton.Yes:
            self.start_downloading_update(dl_url, tag)

    def on_no_update(self, cur_v, silent):
        if not silent:
            self.status_label.setText("")
            QMessageBox.information(self, self.tr("no_update_title"), self.tr("no_update_msg", cur_v))

    def on_update_error(self, err, silent):
        if not silent:
            self.status_label.setText("")
            releases_url = f"https://github.com/{GITHUB_REPO}/releases/latest"
            QMessageBox.warning(
                self,
                "Pembaruan",
                f"Gagal memeriksa pembaruan:\n{err}\n\nAnda dapat mengunduh versi terbaru secara manual di:\n{releases_url}"
            )

    def start_downloading_update(self, dl_url, tag):
        self.progress_bar.setValue(0)
        self.progress_bar.show()
        self.status_label.setText(f"Mengunduh pembaruan v{tag}...")
        self.update_dl_thread = UpdateDownloadThread(dl_url)
        self.update_dl_thread.progress.connect(self.on_update_dl_progress)
        self.update_dl_thread.finished.connect(self.on_update_dl_finished)
        self.update_dl_thread.error_occurred.connect(self.on_update_dl_error)
        self.update_dl_thread.start()

    def on_update_dl_progress(self, pct):
        self.progress_bar.setValue(pct)
        self.status_label.setText(f"Mengunduh pembaruan: {pct}%")

    def on_update_dl_finished(self, new_exe_path):
        self.progress_bar.hide()
        self.status_label.setText("Pembaruan siap dipasang!")
        
        current_exe = sys.executable if getattr(sys, "frozen", False) else os.path.abspath(sys.argv[0])
        
        if getattr(sys, "frozen", False):
            bat_path = os.path.join(tempfile.gettempdir(), "vid_apply_update.bat")
            bat_content = f'''@echo off
timeout /t 2 /nobreak >nul
copy /y "{new_exe_path}" "{current_exe}" >nul
explorer.exe "{current_exe}"
del "%~f0"
'''
            try:
                with open(bat_path, "w", encoding="utf-8") as f:
                    f.write(bat_content)
                QMessageBox.information(
                    self,
                    "Memasang Pembaruan",
                    "Pembaruan berhasil diunduh!\nAplikasi akan memulai ulang secara otomatis untuk menerapkan versi baru."
                )
                subprocess.Popen(["cmd.exe", "/c", bat_path], creationflags=subprocess.CREATE_NO_WINDOW)
                QApplication.quit()
            except Exception as e:
                QMessageBox.warning(self, "Error", f"Gagal menerapkan pembaruan: {e}")
        else:
            QMessageBox.information(
                self,
                "Pembaruan Berhasil Diunduh",
                f"File versi baru telah tersimpan di:\n{new_exe_path}"
            )

    def on_update_dl_error(self, err):
        self.progress_bar.hide()
        self.status_label.setText("")
        QMessageBox.warning(self, "Error Unduh", f"Gagal mengunduh pembaruan:\n{err}")

    def copy_link(self):
        selected_items = self.results_list.selectedItems()
        if not selected_items: return
        urls = []
        for item in selected_items:
            data = item.data(Qt.ItemDataRole.UserRole)
            if isinstance(data, dict):
                urls.append(data.get('url', ''))
            else:
                urls.append(data)
        
        urls = [u for u in urls if u]
        if urls:
            text = "\n".join(urls)
            self._clipboard_own_text = text
            self._last_clipboard_text = text
            self._clipboard_dirty = False
            self._clipboard_self_change = True
            QApplication.clipboard().setText(text)
            self._clipboard_self_change = False
            self.status_label.setText("Tersalin!" if self.current_lang == "id" else "Copied!")


    def bg_fetch_album_tracks(self, browse_id, album_title):
        try:
            from ytmusicapi import YTMusic
            yt = YTMusic()
            album = yt.get_album(browse_id)
            tracks = album.get('tracks', [])
            entries = []
            for i, t in enumerate(tracks):
                track_title = t.get('title', 'Unknown Track')
                duration = t.get('duration_seconds')
                vid = t.get('videoId')
                if not vid: continue
                entries.append({
                    'title': f"{i+1:02d}. {track_title}",
                    'url': f"https://music.youtube.com/watch?v={vid}",
                    'duration': duration,
                    '__is_ytmusic_album': False,
                    '__playlist_title': album_title,
                    '__playlist_index': i + 1
                })
            self.signals.search_finished.emit(entries)
        except Exception as e:
            self.signals.finished.emit(f"Error fetching album: {str(e)[:50]}", False)

    def on_list_item_activated(self, item):
        import threading
        data = item.data(Qt.ItemDataRole.UserRole)
        if isinstance(data, dict) and data.get('__is_ytmusic_album'):
            browse_id = data.get('browseId')
            album_title = data.get('title') or item.text()
            if browse_id:
                self.saved_album_entries = self.last_search_entries
                self.last_album_key = browse_id
                self.status_label.setText(self.tr("search_searching") if self.current_lang == "id" else "Fetching album tracks...")
                threading.Thread(target=self.bg_fetch_album_tracks, args=(browse_id, album_title), daemon=True).start()
            return
            
        self.play_selected_items(video_mode=True)

    def update_play_button_text(self):
        if not hasattr(self, 'play_button'):
            return
        if getattr(self, 'is_loading_album_play', False):
            self.play_button.setText(self.tr("loading_album_play"))
            self.play_button.setEnabled(False)
            self.update_playlist_buttons()
            return
        selected = self.results_list.selectedItems()
        if not selected:
            has_link = bool(self.url_entry.text().strip())
            self.play_button.setText(self.tr("play_btn"))
            self.play_button.setEnabled(has_link)
            self.update_playlist_buttons()
            return
        if len(selected) > 1:
            self.play_button.setText(self.tr("play_selection_btn"))
        else:
            data = selected[0].data(Qt.ItemDataRole.UserRole)
            is_album = isinstance(data, dict) and data.get('__is_ytmusic_album')
            self.play_button.setText(self.tr("play_album_btn") if is_album else self.tr("play_btn"))
        self.play_button.setEnabled(True)
        self.update_playlist_buttons()

    def update_playlist_buttons(self):
        if not hasattr(self, 'add_playlist_button'):
            return
        selected = self.results_list.selectedItems()
        self.add_playlist_button.setText(self.tr("playlist_add_btn"))
        self.my_playlists_button.setText(self.tr("playlist_my_btn"))
        self.add_playlist_button.setEnabled(bool(selected))

    def speak(self, text):
        return speak(text)

    def selected_playlist_items(self):
        items = []
        for row_item in self.results_list.selectedItems():
            data = row_item.data(Qt.ItemDataRole.UserRole)
            entry = playlist_item_from_result(data)
            if entry is not None:
                items.append(entry)
        return items

    def add_selected_to_playlist(self):
        items = self.selected_playlist_items()
        if not items:
            message = self.tr("playlist_select_first")
            self.status_label.setText(message)
            self.speak(message)
            return
        self.playlist_store.load()
        dialog = PlaylistPickerDialog(self.playlist_store, self.tr, self.speak, self)
        if dialog.exec() != QDialog.DialogCode.Accepted:
            return
        playlist = dialog.selected_playlist()
        if playlist is None:
            return
        added = 0
        duplicates = 0
        try:
            for entry in items:
                result = self.playlist_store.add_item(playlist["id"], entry)
                if result == "added":
                    added += 1
                elif result == "duplicate":
                    duplicates += 1
        except OSError as exc:
            message = self.tr("playlist_save_failed", exc)
            self.status_label.setText(message)
            self.speak(message)
            return
        if added == 1:
            message = self.tr("playlist_added_one", playlist["name"])
        elif added > 1:
            message = self.tr("playlist_added", added, playlist["name"])
        else:
            message = self.tr("playlist_nothing_added")
        if duplicates:
            message = f"{message} {self.tr('playlist_duplicates', duplicates, playlist['name'])}"
        self.status_label.setText(message)
        self.speak(message)

    def open_playlist_manager(self):
        self.playlist_store.load()
        dialog = PlaylistManagerDialog(self.playlist_store, self.tr, self.speak,
                                       self.play_playlist_items, self)
        dialog.exec()

    def play_playlist_items(self, items, name):
        if not items:
            message = self.tr("playlist_empty_items")
            self.status_label.setText(message)
            self.speak(message)
            return
        self.status_label.setText(self.tr("playlist_loading"))
        threading.Thread(target=self.bg_build_playlist_urls, args=(items, name), daemon=True).start()

    def bg_build_playlist_urls(self, items, name):
        try:
            urls = []
            yt = None
            for entry in items:
                if entry.get("kind") == "album":
                    browse_id = entry.get("browse_id")
                    if not browse_id:
                        continue
                    if yt is None:
                        from ytmusicapi import YTMusic
                        yt = YTMusic()
                    album = yt.get_album(browse_id)
                    for track in order_album_tracks(album.get("tracks", [])):
                        vid = track.get("videoId")
                        if vid:
                            urls.append(f"https://music.youtube.com/watch?v={vid}")
                else:
                    url = entry.get("url") or (
                        f"https://www.youtube.com/watch?v={entry.get('video_id')}"
                        if entry.get("video_id") else ""
                    )
                    if url:
                        urls.append(url)
            if not urls:
                raise RuntimeError("playlist tidak memiliki lagu yang bisa diputar")
            self.signals.user_playlist_ready.emit(urls, name)
        except Exception as exc:
            self.signals.play_failed.emit(str(exc)[:120])

    def on_user_playlist_ready(self, urls, name):
        message = self.tr("playing_playlist", name)
        self.status_label.setText(message)
        self.speak(message)
        self._open_player(urls, video_mode=True, label=f"playlist:{name}")

    def play_current_selection(self):
        selected = self.results_list.selectedItems()
        if not selected:
            url = self.url_entry.text().strip()
            if url:
                self._open_player([url], video_mode=True)
            else:
                self.status_label.setText(self.tr("play_select_hint"))
            return

        if len(selected) == 1:
            data = selected[0].data(Qt.ItemDataRole.UserRole)
            if isinstance(data, dict) and data.get('__is_ytmusic_album'):
                browse_id = data.get('browseId')
                album_title = data.get('title') or selected[0].text()
                if browse_id:
                    self._write_play_log("(auto)", True, [], f"request-album:{album_title}", [])
                    self.is_loading_album_play = True
                    self.update_play_button_text()
                    self.status_label.setText(self.tr("loading_album_play"))
                    threading.Thread(target=self.bg_fetch_album_for_play,
                                     args=(browse_id, album_title), daemon=True).start()
                else:
                    self.status_label.setText(self.tr("play_album_failed", "album tidak memiliki ID"))
                return

        urls = []
        for item in sorted(selected, key=self.results_list.row):
            data = item.data(Qt.ItemDataRole.UserRole)
            url = data.get('url') if isinstance(data, dict) else data
            if url:
                urls.append(url)
        if urls:
            self._open_player(urls, video_mode=True)

    def bg_fetch_album_for_play(self, browse_id, album_title):
        try:
            from ytmusicapi import YTMusic
            yt = YTMusic()
            album = yt.get_album(browse_id)
            ordered_tracks = order_album_tracks(album.get('tracks', []))
            try:
                log_path = os.path.join(tempfile.gettempdir(), "VidDownloader_album_order.log")
                with open(log_path, "w", encoding="utf-8") as log:
                    log.write(f"{album_title}\n")
                    for i, t in enumerate(ordered_tracks):
                        log.write(f"{i+1}. [{t.get('discNumber')}/{t.get('trackNumber')}] "
                                  f"{t.get('title')} {t.get('videoId')}\n")
            except Exception:
                pass
            urls = []
            for t in ordered_tracks:
                vid = t.get('videoId')
                if vid:
                    urls.append(f"https://music.youtube.com/watch?v={vid}")
            if not urls:
                raise RuntimeError("album tidak memiliki lagu yang bisa diputar")
            self.signals.playlist_ready.emit(urls, album_title)
        except Exception as e:
            self.signals.play_failed.emit(str(e)[:120])

    def on_playlist_ready(self, urls, album_title):
        self.is_loading_album_play = False
        self.update_play_button_text()
        self.status_label.setText(self.tr("playing_album", album_title))
        self._open_player(urls, video_mode=True, label=f"album:{album_title}")

    def on_play_failed(self, message):
        self.is_loading_album_play = False
        self.update_play_button_text()
        self.status_label.setText(self.tr("play_failed", message))

    def play_selected_items(self, video_mode=True):
        selected_items = self.results_list.selectedItems()
        urls_to_play = []
        if selected_items:
            for s_item in sorted(selected_items, key=self.results_list.row):
                s_data = s_item.data(Qt.ItemDataRole.UserRole)
                url = s_data['url'] if isinstance(s_data, dict) else s_data
                if url:
                    urls_to_play.append(url)
        else:
            url = self.url_entry.text().strip()
            if url:
                urls_to_play.append(url)

        if not urls_to_play:
            return

        self._open_player(urls_to_play, video_mode)

    def _write_play_log(self, mpv_exe, video_mode, urls, label, stopped):
        try:
            path = os.path.join(tempfile.gettempdir(), "VidDownloader_play.log")
            with open(path, "a", encoding="utf-8") as log:
                stamp = datetime.now().isoformat(timespec="seconds")
                log.write(f"{stamp} mode={'video' if video_mode else 'audio'} "
                          f"count={len(urls)} label={label!r} stopped={stopped}\n")
                for url in list(urls)[:5]:
                    log.write(f"    {url}\n")
        except OSError:
            pass

    def _open_player(self, urls_to_play, video_mode=True, label=None):
        # Check MPV karaoke engine with real-time transpose
        mpv_exe = find_mpv_exe()

        if mpv_exe:
            tools_dir = os.path.dirname(mpv_exe)
            script_path = os.path.join(tools_dir, "scripts", "transpose.lua")

            device_id = self.current_audio_device_id
            if device_id and not any(dev_id == device_id for dev_id, _ in self._mpv_devices):
                self.refresh_mpv_audio_devices()
            if device_id and not any(dev_id == device_id for dev_id, _ in self._mpv_devices):
                lost_name = self.current_audio_device_name or device_id
                self._reset_audio_output_to_default()
                message = self.tr("audio_output_lost", lost_name, self._default_audio_output_label())
                self.status_label.setText(message)
                self.speak(message)
                device_id = ""

            mpv_cmd = [
                mpv_exe,
                "--force-window=yes",
                "--keep-open=no",
                "--shuffle=no",
                "--playlist-start=0",
                "--no-resume-playback",
                "--autofit=960x540" if video_mode else "--autofit=640x360",
                f"--title=Vid Downloader - {'Putar Video' if video_mode else 'Putar Audio Saja'}",
                "--osd-font-size=32",
                "--osd-color=#FFFF00",
                "--osd-border-size=2",
            ]
            if not video_mode:
                mpv_cmd.append("--video=no")
                mpv_cmd.append("--ytdl-format=bestaudio/best")
            else:
                mpv_cmd.append("--ytdl-format=bestvideo[height<=720]+bestaudio/best[height<=720]/best")

            # Optimization for ultra-fast streaming loading
            mpv_cmd.extend([
                f"--script-opts=ytdl_hook-ytdl_path={os.path.join(tools_dir, 'yt-dlp.exe')}",
                "--cache=yes",
                "--demuxer-max-bytes=20M",
                "--demuxer-readahead-secs=10"
            ])

            # Disable mpv's automatic script scan, then load exactly one copy.
            # Auto-load plus an explicit --script registers every key twice.
            mpv_cmd.append("--load-scripts=no")
            mpv_cmd.append(f"--script-opts=vd-lang={self.current_lang}")
            state_path = default_player_state_path()
            try:
                os.makedirs(os.path.dirname(state_path), exist_ok=True)
            except OSError:
                pass
            mpv_cmd.append(f"--script-opts=vd-state={state_path}")
            if os.path.exists(script_path):
                mpv_cmd.append(f"--script={script_path}")
            else:
                self.status_label.setText("Peringatan: transpose.lua tidak ditemukan")

            if device_id:
                mpv_cmd.append(f"--audio-device={device_id}")
            pipe_name = r"\\.\pipe\vid-downloader-mpv-" + uuid.uuid4().hex[:12]
            mpv_cmd.append(f"--input-ipc-server={pipe_name}")

            mpv_cmd.extend(urls_to_play)

            try:
                stopped = []
                if self.mpv_ipc is not None:
                    try:
                        self.mpv_ipc.close()
                    except Exception:
                        pass
                    self.mpv_ipc = None
                if self.mpv_process is not None and self.mpv_process.poll() is None:
                    old_pid = self.mpv_process.pid
                    try:
                        self.mpv_process.terminate()
                        self.mpv_process.wait(timeout=3)
                    except Exception:
                        try:
                            self.mpv_process.kill()
                            self.mpv_process.wait(timeout=2)
                        except Exception:
                            pass
                    stopped.append(old_pid)
                stopped.extend(terminate_processes_by_path(mpv_exe))
                self._write_play_log(mpv_exe, video_mode, urls_to_play, label, stopped)
                self.mpv_process = subprocess.Popen(mpv_cmd)
                self.mpv_ipc = MpvIPC(pipe_name)
                status_txt = "Memutar Video..." if video_mode else "Memutar Audio Saja..."
                self.status_label.setText(status_txt if self.current_lang == "id" else ("Playing Video..." if video_mode else "Playing Audio..."))
                return
            except Exception as e:
                self.mpv_ipc = None
                print(f"Gagal menjalankan MPV: {e}")

        # Fallback to CustomPlayerDialog if MPV is not available
        self.player_dialog = CustomPlayerDialog(
            urls_to_play, self, audio_device_name=self.current_audio_device_name)
        self.player_dialog.exec()

    def update_progress(self, percentage, message):
        if self.progress_bar.isHidden():
            self.progress_bar.show()
        self.progress_bar.setValue(int(percentage))
        self.status_label.setText(message)

    def download_finished(self, message, success):
        # Dipanggil jika ada notifikasi tugas individual
        pass

    def on_all_downloads_finished(self, message, success):
        self.progress_bar.hide()
        self.status_label.setText(message)
        self.download_button.setEnabled(True)
        if success:
            QMessageBox.information(self, self.tr("success"), message)
        else:
            QMessageBox.warning(self, self.tr("error"), message)
        self.url_entry.setFocus()
        self.url_entry.selectAll()

    def progress_hook(self, d):
        if d['status'] == 'downloading':
            try:
                downloaded = d.get('downloaded_bytes', 0)
                total = d.get('total_bytes') or d.get('total_bytes_estimate', 0)
                speed = d.get('speed', 0)
                
                info = getattr(self, 'current_download_info', {})
                q_rem = info.get('queue_remaining', 0)
                q_str = f"[Antrean: +{q_rem}] " if q_rem > 0 else ""
                idx = info.get('idx', 1)
                tot = info.get('total', 1)
                item_str = f"[{idx}/{tot}] " if tot > 1 else ""
                
                if total > 0:
                    percentage = (downloaded / total) * 100
                    speed_mbps = speed / 1024 / 1024 if speed else 0
                    msg = f"{q_str}{item_str}Mengunduh: {percentage:.1f}% ({speed_mbps:.1f} MB/s)"
                    self.signals.progress.emit(percentage, msg)
            except Exception:
                pass
        elif d['status'] == 'finished':
            self.signals.progress.emit(100.0, self.tr("download_done"))

    def browse_folder(self):
        folder = QFileDialog.getExistingDirectory(self, "Folder", self.download_path)
        if folder:
            self.download_path = folder
            self.settings.setValue("download_path", self.download_path)

    def _enqueue_download_items(self, items_data):
        """Masukkan daftar item ke antrean unduhan memakai format/kualitas/nada aktif."""
        task = {
            'items': items_data,
            'format': self.current_format,
            'quality': self.current_quality,
            'pitch': self.current_pitch
        }
        self.download_queue.put(task)

        # TOMBOL DOWNLOAD TETAP TERSEDIA DAN AKTIF SELURUH WAKTU
        self.download_button.setEnabled(True)

        if self.is_downloading:
            q_size = self.download_queue.qsize()
            self.status_label.setText(self.tr("queued_msg", q_size))
            return

        self.is_downloading = True
        self.progress_bar.setValue(0)
        self.progress_bar.show()
        threading.Thread(target=self.queue_worker, daemon=True).start()

    def _download_url_direct(self, url):
        self._enqueue_download_items([
            {'url': url, 'playlist_title': None, 'playlist_index': None, 'title': url}
        ])

    def start_download(self):
        selected_items = self.results_list.selectedItems()
        items_data = []
        if not selected_items:
            # Fallback to text box if nothing is selected in list
            url = self.url_entry.text().strip()
            if not url:
                self.url_entry.setFocus()
                return
            items_data.append({'url': url, 'playlist_title': None, 'playlist_index': None, 'title': url})
        else:
            for item in selected_items:
                data = item.data(Qt.ItemDataRole.UserRole)
                if isinstance(data, dict):
                    items_data.append(data)
                else:
                    items_data.append({'url': data, 'playlist_title': None, 'playlist_index': None, 'title': item.text()})

        self._enqueue_download_items(items_data)

    def queue_worker(self):
        total_success = 0
        all_failures = []
        while not self.download_queue.empty():
            try:
                task = self.download_queue.get_nowait()
            except queue.Empty:
                break

            items_data = task['items']
            format_choice = task['format']
            quality_choice = task['quality']
            pitch_choice = task.get('pitch', 0)

            success, failures = self.download_process_task(items_data, format_choice, quality_choice, pitch_choice)
            total_success += success
            all_failures.extend(failures)

        self.is_downloading = False
        if all_failures:
            details = "; ".join(f"{t}: {e}" for t, e in all_failures[:3])
            if self.current_lang == "id":
                msg = f"Selesai: {total_success} berhasil, {len(all_failures)} gagal. {details}"
            else:
                msg = f"Finished: {total_success} succeeded, {len(all_failures)} failed. {details}"
            self.signals.all_finished.emit(msg, False)
        else:
            self.signals.all_finished.emit(self.tr("all_done"), True)

    def _fallback_ydl_opts(self, opts):
        fallback = dict(opts)
        fallback['writethumbnail'] = False
        pps = [pp for pp in opts.get('postprocessors', []) if pp.get('key') != 'EmbedThumbnail']
        if pps:
            fallback['postprocessors'] = pps
        else:
            fallback.pop('postprocessors', None)
        return fallback

    def _run_one_download(self, opts, url):
        with yt_dlp.YoutubeDL(opts) as ydl:
            return ydl.extract_info(url, download=True)

    def _track_url(self, entry):
        url = entry.get('webpage_url') or entry.get('url')
        if isinstance(url, str) and url.startswith('http'):
            return url
        vid = entry.get('id') or entry.get('video_id')
        return f"https://www.youtube.com/watch?v={vid}" if vid else None

    def download_process_task(self, items_data, format_choice, quality_choice, pitch_choice=0):
        ffmpeg_loc = get_ffmpeg_path()
        base_ydl_opts = {
            'progress_hooks': [self.progress_hook],
            'ffmpeg_location': ffmpeg_loc,
            'quiet': True,
            'no_warnings': True,
            'ignoreerrors': True,
            'extractor_args': {'youtube': ['player_client=android,web']},
        }

        rubberband_filter = []
        if pitch_choice != 0:
            pitch_scale = 2.0 ** (float(pitch_choice) / 12.0)
            rubberband_filter = ['-af', f'rubberband=pitch={pitch_scale:.6f}']

        if format_choice == "Audio (WAV)":
            is_24bit = "24-bit" in quality_choice
            pcm_codec = "pcm_s24le" if is_24bit else "pcm_s16le"
            sample_rate = "48000" if is_24bit else "44100"
            ffmpeg_args = rubberband_filter + ['-acodec', pcm_codec, '-ar', sample_rate]
            base_ydl_opts.update({
                'format': 'bestaudio/best',
                'postprocessors': [
                    {
                        'key': 'FFmpegExtractAudio',
                        'preferredcodec': 'wav',
                    }
                ],
                'postprocessor_args': {
                    'ffmpeg': ffmpeg_args
                }
            })
            expected_ext = '.wav'
        elif format_choice == "Audio (MP3)":
            bitrate = "320" if "320" in quality_choice else "128"
            postprocessor_dict = {
                'format': 'bestaudio/best',
                'writethumbnail': True,
                'postprocessors': [
                    {
                        'key': 'FFmpegExtractAudio',
                        'preferredcodec': 'mp3',
                        'preferredquality': bitrate,
                    },
                    {
                        'key': 'EmbedThumbnail',
                        'already_have_thumbnail': False
                    }
                ],
            }
            if rubberband_filter:
                postprocessor_dict['postprocessor_args'] = {
                    'ffmpeg': rubberband_filter
                }
            base_ydl_opts.update(postprocessor_dict)
            expected_ext = '.mp3'
        else: # Video (MP4)
            if "1080p" in quality_choice:
                base_ydl_opts['format'] = 'bestvideo[height<=1080][ext=mp4]+bestaudio[ext=m4a]/best[height<=1080][ext=mp4]/best'
            elif "720p" in quality_choice:
                base_ydl_opts['format'] = 'bestvideo[height<=720][ext=mp4]+bestaudio[ext=m4a]/best[height<=720][ext=mp4]/best'
            elif "480p" in quality_choice:
                base_ydl_opts['format'] = 'bestvideo[height<=480][ext=mp4]+bestaudio[ext=m4a]/best[height<=480][ext=mp4]/best'
            else:
                base_ydl_opts['format'] = 'bestvideo[ext=mp4]+bestaudio[ext=m4a]/best[ext=mp4]/best'

            if rubberband_filter:
                base_ydl_opts['postprocessor_args'] = {
                    'ffmpeg': rubberband_filter
                }
            base_ydl_opts['merge_output_format'] = 'mp4'
            expected_ext = '.mp4'

        total_items = len(items_data)
        total_success = 0
        failures = []
        folders = set()

        for idx, data in enumerate(items_data):
            url = data['url']
            pl_title = data.get('playlist_title')
            pl_idx = data.get('playlist_index')
            is_album = data.get('__is_ytmusic_album')
            title = data.get('title', 'Media')

            self.current_download_info = {
                'title': title,
                'idx': idx + 1,
                'total': total_items,
                'queue_remaining': self.download_queue.qsize()
            }

            is_multi = total_items > 1

            if is_album and data.get('title'):
                import re
                clean_pl_title = re.sub(r'[\\/*?:"<>|]', "", data.get('title')).strip()
                current_dl_path = os.path.join(self.download_path, clean_pl_title)
                filename_tmpl = "%(playlist_index)02d. %(title)s.%(ext)s"
            elif is_album:
                current_dl_path = self.download_path
                filename_tmpl = "%(playlist_title)s/%(playlist_index)02d. %(title)s.%(ext)s"
            else:
                if pl_title:
                    import re
                    clean_pl_title = re.sub(r'[\\/*?:"<>|]', "", pl_title).strip()
                    current_dl_path = os.path.join(self.download_path, clean_pl_title)
                else:
                    current_dl_path = self.download_path

                if pl_idx is not None:
                    filename_tmpl = f"{pl_idx:02d} - %(title)s.%(ext)s"
                elif is_multi:
                    filename_tmpl = f"{(idx+1):02d} - %(title)s.%(ext)s"
                else:
                    filename_tmpl = "%(title)s.%(ext)s"

            os.makedirs(current_dl_path, exist_ok=True)
            folders.add(current_dl_path)

            ydl_opts = base_ydl_opts.copy()
            ydl_opts['outtmpl'] = os.path.join(current_dl_path, filename_tmpl)

            try:
                info = self._run_one_download(ydl_opts, url)
                entries = list(info.get('entries') or []) if info and info.get('entries') else ([info] if info else [])
                entries = [e for e in entries if e]

                if not entries:
                    failures.append((title, 'tidak ada hasil unduhan'))
                    continue

                # If extraction produced nothing at all, retry once without thumbnail embedding.
                if not entries:
                    info = self._run_one_download(self._fallback_ydl_opts(ydl_opts), url)
                    entries = list(info.get('entries') or []) if info and info.get('entries') else ([info] if info else [])
                    entries = [e for e in entries if e]

                for j, entry in enumerate(entries):
                    if media_paths_from_info(entry, expected_ext):
                        total_success += 1
                        continue

                    track_url = self._track_url(entry)
                    if not track_url:
                        failures.append((entry.get('title') or title, 'URL lagu tidak tersedia'))
                        continue

                    retry_opts = self._fallback_ydl_opts(ydl_opts)
                    if info and info.get('entries'):
                        retry_opts['outtmpl'] = os.path.join(current_dl_path, f"{j+1:02d}. %(title)s.%(ext)s")
                    try:
                        retry_info = self._run_one_download(retry_opts, track_url)
                        if media_paths_from_info(retry_info, expected_ext):
                            total_success += 1
                        else:
                            failures.append((entry.get('title') or title, 'file media tidak ditemukan'))
                    except Exception as retry_error:
                        failures.append((entry.get('title') or title, str(retry_error)[:100]))
            except Exception as e:
                failures.append((title, str(e)[:100]))

        for folder in folders:
            normalize_album_cover(folder)
            cleanup_track_images(folder)

        return total_success, failures


if __name__ == "__main__":
    app = QApplication(sys.argv)
    
    if hasattr(Qt.ApplicationAttribute, "AA_EnableHighDpiScaling"):
        app.setAttribute(Qt.ApplicationAttribute.AA_EnableHighDpiScaling, True)
    if hasattr(Qt.ApplicationAttribute, "AA_UseHighDpiPixmaps"):
        app.setAttribute(Qt.ApplicationAttribute.AA_UseHighDpiPixmaps, True)
        
    window = VidDownloaderApp()
    window.show()
    sys.exit(app.exec())
