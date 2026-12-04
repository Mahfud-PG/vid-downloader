import os
import sys
import tempfile
import unittest
from unittest import mock

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from PyQt6.QtCore import QSettings, Qt, QTimer
from PyQt6.QtWidgets import QApplication

import main as appmod

_tmp = tempfile.mkdtemp(prefix="vd_play_test_")
QSettings.setDefaultFormat(QSettings.Format.IniFormat)
QSettings.setPath(QSettings.Format.IniFormat, QSettings.Scope.UserScope, _tmp)

app = QApplication.instance() or QApplication([])


def item_data(url, album=False):
    return {"url": url, "title": url, "__is_ytmusic_album": album,
            "browseId": "MPREb_test" if album else None}


class AlbumOrderTests(unittest.TestCase):
    def test_sorts_by_track_number(self):
        tracks = [
            {"videoId": "c", "trackNumber": 3},
            {"videoId": "a", "trackNumber": 1},
            {"videoId": "b", "trackNumber": 2},
        ]
        self.assertEqual([t["videoId"] for t in appmod.order_album_tracks(tracks)], ["a", "b", "c"])

    def test_removes_duplicate_video_ids(self):
        tracks = [{"videoId": "a", "trackNumber": 1}, {"videoId": "a", "trackNumber": 1},
                  {"videoId": "b", "trackNumber": 2}]
        self.assertEqual([t["videoId"] for t in appmod.order_album_tracks(tracks)], ["a", "b"])

    def test_keeps_source_order_without_track_numbers(self):
        tracks = [{"videoId": "x"}, {"videoId": "y"}, {"videoId": "z"}]
        self.assertEqual([t["videoId"] for t in appmod.order_album_tracks(tracks)], ["x", "y", "z"])

    def test_sorts_by_disc_then_track(self):
        tracks = [
            {"videoId": "d2t1", "discNumber": 2, "trackNumber": 1},
            {"videoId": "d1t2", "discNumber": 1, "trackNumber": 2},
            {"videoId": "d1t1", "discNumber": 1, "trackNumber": 1},
        ]
        self.assertEqual([t["videoId"] for t in appmod.order_album_tracks(tracks)],
                         ["d1t1", "d1t2", "d2t1"])

    def test_keeps_source_order_on_duplicate_numbers(self):
        tracks = [{"videoId": "b", "trackNumber": 1}, {"videoId": "a", "trackNumber": 1}]
        self.assertEqual([t["videoId"] for t in appmod.order_album_tracks(tracks)], ["b", "a"])


class DownloadCleanupTests(unittest.TestCase):
    def test_album_cover_is_renamed_with_real_extension(self):
        import tempfile, os
        folder = tempfile.mkdtemp(prefix="vd_cover_")
        src = os.path.join(folder, "00. Album - Uji.jpg")
        with open(src, "wb") as f:
            f.write(b"\x89PNG\r\n\x1a\n" + b"0" * 32)
        dest = appmod.normalize_album_cover(folder)
        self.assertTrue(dest.endswith("cover.png"))
        self.assertTrue(os.path.exists(dest))
        self.assertFalse(os.path.exists(src))

    def test_orphan_track_images_removed_but_cover_and_notes_kept(self):
        import tempfile, os
        folder = tempfile.mkdtemp(prefix="vd_images_")
        for name in ("cover.png", "10. Lagu.webp", "notes.jpg", "01. Lagu.mp3"):
            with open(os.path.join(folder, name), "wb") as f:
                f.write(b"x")
        appmod.cleanup_track_images(folder)
        self.assertTrue(os.path.exists(os.path.join(folder, "cover.png")))
        self.assertTrue(os.path.exists(os.path.join(folder, "notes.jpg")))
        self.assertTrue(os.path.exists(os.path.join(folder, "01. Lagu.mp3")))
        self.assertFalse(os.path.exists(os.path.join(folder, "10. Lagu.webp")))


class DownloadLogicTests(unittest.TestCase):
    def setUp(self):
        import tempfile
        with mock.patch.object(QTimer, "singleShot", lambda *a, **k: None):
            self.win = appmod.VidDownloaderApp()
        self.tmp = tempfile.mkdtemp(prefix="vd_dl_")
        self.win.download_path = self.tmp

    def tearDown(self):
        self.win.close()
        self.win.deleteLater()
        app.processEvents()

    def _mp3(self, name):
        import os
        p = os.path.join(self.tmp, name)
        with open(p, "wb") as f:
            f.write(b"ID3" + b"0" * 32)
        return p

    def test_playlist_missing_track_is_retried_and_counted(self):
        import os
        album_dir = os.path.join(self.tmp, "Album Uji")
        os.makedirs(album_dir)
        good = self._mp3("01. Lagu Satu.mp3")
        fixed = self._mp3("02. Lagu Dua.mp3")
        first = {"entries": [
            {"title": "Lagu Satu", "requested_downloads": [{"filepath": good}]},
            {"title": "Lagu Dua", "id": "vid2", "requested_downloads": []},
        ]}
        retry = {"entries": [{"title": "Lagu Dua", "requested_downloads": [{"filepath": fixed}]}]}
        with mock.patch.object(self.win, "_run_one_download", side_effect=[first, retry]) as run:
            ok, failures = self.win.download_process_task(
                [{"url": "https://music.youtube.com/playlist?list=x",
                  "title": "Album Uji", "__is_ytmusic_album": True}],
                "Audio (MP3)", "320kbps")
        self.assertEqual(ok, 2)
        self.assertEqual(failures, [])
        self.assertEqual(run.call_count, 2)

    def test_failed_track_is_reported_and_thumbnail_removed(self):
        import os
        album_dir = os.path.join(self.tmp, "Album Uji")
        os.makedirs(album_dir)
        good = self._mp3("01. Lagu Satu.mp3")
        stale = os.path.join(album_dir, "10. Lagu Gagal.webp")
        with open(stale, "wb") as f:
            f.write(b"RIFF" + b"0" * 32)
        first = {"entries": [
            {"title": "Lagu Satu", "requested_downloads": [{"filepath": good}]},
            {"title": "Lagu Gagal", "id": "vid10", "requested_downloads": []},
        ]}
        with mock.patch.object(self.win, "_run_one_download", side_effect=[first, None, None]):
            ok, failures = self.win.download_process_task(
                [{"url": "https://music.youtube.com/playlist?list=x",
                  "title": "Album Uji", "__is_ytmusic_album": True}],
                "Audio (MP3)", "320kbps")
        self.assertEqual(ok, 1)
        self.assertEqual(len(failures), 1)
        self.assertIn("Lagu Gagal", failures[0][0])
        self.assertFalse(os.path.exists(stale))


class PlayButtonTests(unittest.TestCase):
    def setUp(self):
        with mock.patch.object(QTimer, "singleShot", lambda *a, **k: None):
            self.win = appmod.VidDownloaderApp()
        self.list = self.win.results_list
        self.btn = self.win.play_button

    def tearDown(self):
        self.win.close()
        self.win.deleteLater()
        app.processEvents()

    def add(self, data):
        from PyQt6.QtWidgets import QListWidgetItem
        it = QListWidgetItem(data.get("title", "x"))
        it.setData(Qt.ItemDataRole.UserRole, data)
        self.list.addItem(it)
        return it

    def test_disabled_without_selection_or_link(self):
        self.list.clearSelection()
        self.win.url_entry.clear()
        self.win.update_play_button_text()
        self.assertFalse(self.btn.isEnabled())
        self.assertEqual(self.btn.text(), "Putar")

    def test_single_song_label(self):
        it = self.add(item_data("https://youtu.be/a"))
        self.list.setCurrentItem(it)
        self.assertTrue(self.btn.isEnabled())
        self.assertEqual(self.btn.text(), "Putar")

    def test_album_label(self):
        it = self.add(item_data("https://music.youtube.com/playlist?list=OLAK5uy_a", album=True))
        self.list.setCurrentItem(it)
        self.assertEqual(self.btn.text(), "Putar Album")

    def test_multi_selection_label(self):
        a = self.add(item_data("https://youtu.be/a"))
        b = self.add(item_data("https://youtu.be/b"))
        self.list.clearSelection()
        a.setSelected(True)
        b.setSelected(True)
        self.assertEqual(self.btn.text(), "Putar Pilihan")

    def test_link_only_enables_button(self):
        self.list.clearSelection()
        self.win.url_entry.setText("https://youtu.be/x")
        self.assertTrue(self.btn.isEnabled())
        self.assertEqual(self.btn.text(), "Putar")

    def test_single_selection_opens_player_with_url(self):
        it = self.add(item_data("https://youtu.be/a"))
        self.list.setCurrentItem(it)
        calls = []
        self.win._open_player = lambda urls, video_mode=True: calls.append((urls, video_mode))
        self.win.play_current_selection()
        self.assertEqual(calls, [(["https://youtu.be/a"], True)])

    def test_multi_selection_opens_all_urls(self):
        a = self.add(item_data("https://youtu.be/a"))
        b = self.add(item_data("https://youtu.be/b"))
        self.list.clearSelection()
        a.setSelected(True)
        b.setSelected(True)
        calls = []
        self.win._open_player = lambda urls, video_mode=True: calls.append((urls, video_mode))
        self.win.play_current_selection()
        self.assertEqual(calls, [(["https://youtu.be/a", "https://youtu.be/b"], True)])

    def test_multi_selection_preserves_row_order(self):
        a = self.add(item_data("https://youtu.be/a"))
        b = self.add(item_data("https://youtu.be/b"))
        self.list.clearSelection()
        b.setSelected(True)
        a.setSelected(True)
        calls = []
        self.win._open_player = lambda urls, video_mode=True: calls.append(urls)
        self.win.play_current_selection()
        self.assertEqual(calls, [["https://youtu.be/a", "https://youtu.be/b"]])

    def test_album_start_sets_loading_and_blocks_button(self):
        it = self.add(item_data("https://music.youtube.com/playlist?list=OLAK5uy_a", album=True))
        self.list.setCurrentItem(it)

        class NoThread:
            def __init__(self, *a, **k):
                pass

            def start(self):
                pass

        with mock.patch.object(appmod.threading, "Thread", NoThread):
            self.win.play_current_selection()
        self.assertTrue(self.win.is_loading_album_play)
        self.assertFalse(self.btn.isEnabled())
        self.assertEqual(self.btn.text(), "Memuat lagu album...")

    def test_album_ready_plays_all_tracks(self):
        calls = []
        self.win._open_player = lambda urls, video_mode=True: calls.append((urls, video_mode))
        self.win.is_loading_album_play = True
        urls = ["https://music.youtube.com/watch?v=a", "https://music.youtube.com/watch?v=b"]
        self.win.on_playlist_ready(urls, "Album Uji")
        self.assertFalse(self.win.is_loading_album_play)
        self.assertEqual(calls, [(urls, True)])
        self.assertIn("Album Uji", self.win.status_label.text())

    def test_mpv_command_disables_shuffle_and_starts_first(self):
        calls = []
        with mock.patch.object(appmod.subprocess, "Popen", lambda cmd, *a, **k: calls.append(cmd)):
            self.win._open_player(["https://youtu.be/a", "https://youtu.be/b"], video_mode=True)
        self.assertEqual(len(calls), 1)
        cmd = calls[0]
        self.assertIn("--shuffle=no", cmd)
        self.assertIn("--playlist-start=0", cmd)
        self.assertIn("--no-resume-playback", cmd)
        # URL order must be preserved at the tail of the command.
        self.assertEqual(cmd[-2:], ["https://youtu.be/a", "https://youtu.be/b"])

    def test_previous_player_is_stopped_before_new_one(self):
        class FakeProc:
            def __init__(self):
                self.terminated = False

            def poll(self):
                return None

            def terminate(self):
                self.terminated = True

        old = FakeProc()
        self.win.mpv_process = old
        with mock.patch.object(appmod.subprocess, "Popen", lambda cmd, *a, **k: FakeProc()):
            self.win._open_player(["https://youtu.be/a"], video_mode=True)
        self.assertTrue(old.terminated)
        self.assertIsNot(self.win.mpv_process, old)

    def test_escape_from_track_restores_album_not_top(self):
        from PyQt6.QtGui import QKeyEvent
        from PyQt6.QtCore import QEvent
        albums = [
            {"title": "Album A", "webpage_url": "u1", "browseId": "b1"},
            {"title": "Album B", "webpage_url": "u2", "browseId": "b2"},
        ]
        tracks = [
            {"title": "Track 1", "url": "t1"},
            {"title": "Track 2", "url": "t2"},
        ]
        self.win.on_search_finished(tracks)
        self.win.saved_album_entries = albums
        self.win.last_album_key = "b2"
        self.win.results_list.setCurrentRow(1)
        event = QKeyEvent(QEvent.Type.KeyPress, Qt.Key.Key_Escape, Qt.KeyboardModifier.NoModifier)
        self.win.keyPressEvent(event)
        data = self.win.results_list.currentItem().data(Qt.ItemDataRole.UserRole)
        self.assertEqual(data.get("browseId"), "b2")

    def test_returning_from_album_restores_selected_row(self):
        entries = [
            {"title": "Album A", "webpage_url": "u1", "browseId": "b1"},
            {"title": "Album B", "webpage_url": "u2", "browseId": "b2"},
            {"title": "Album C", "webpage_url": "u3", "browseId": "b3"},
        ]
        self.win.on_search_finished(entries)
        self.win.results_list.setCurrentRow(2)
        self.win.on_search_finished(entries, restore_key="b2")
        self.assertEqual(self.win.results_list.currentRow(), 1)

    def test_album_failure_resets_state(self):
        self.win.is_loading_album_play = True
        self.win.on_play_failed("jaringan putus")
        self.assertFalse(self.win.is_loading_album_play)
        self.assertIn("jaringan putus", self.win.status_label.text())


if __name__ == "__main__":
    unittest.main(verbosity=2)
