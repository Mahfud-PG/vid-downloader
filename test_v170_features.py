"""Offline tests for v1.7.0: audio output selection and clipboard link popup."""
import os
import sys
import tempfile
import unittest
from types import SimpleNamespace
from unittest import mock

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from PyQt6.QtCore import QPoint, QSettings, Qt
from PyQt6.QtWidgets import QApplication, QMenu

import main as appmod

app = QApplication.instance() or QApplication([])

DEVICES = [
    ("wasapi/{11111111-1111-1111-1111-111111111111}", "Speakers (2- High Definition Audio Device)"),
    ("wasapi/{22222222-2222-2222-2222-222222222222}", "OUT 01-02 (BEHRINGER UMC 1820)"),
    ("wasapi/{33333333-3333-3333-3333-333333333333}", "Headset (USB Audio)"),
]


class FakeIPC:
    def __init__(self):
        self.sent = []
        self.closed = False

    def send(self, *args):
        self.sent.append(list(args))

    def close(self):
        self.closed = True


class FakeDialog:
    instances = []
    choice = "close"

    def __init__(self, platform, url, lang="id", parent=None):
        self.platform = platform
        self.url = url
        self.lang = lang
        self.parent = parent
        self.choice = type(self).choice
        FakeDialog.instances.append(self)

    def exec(self):
        return 0


def make_window(extra_settings=None):
    tmp = tempfile.mkdtemp(prefix="vd_v170_settings_")
    settings = QSettings(os.path.join(tmp, "app.ini"), QSettings.Format.IniFormat)
    settings.setValue("download_path", tmp)
    for key, value in (extra_settings or {}).items():
        settings.setValue(key, value)
    with mock.patch.object(appmod, "QSettings", return_value=settings), \
         mock.patch.object(appmod.QTimer, "singleShot"), \
         mock.patch.object(appmod, "list_mpv_audio_devices", return_value=list(DEVICES)), \
         mock.patch.object(appmod.VidDownloaderApp, "auto_paste_clipboard"):
        window = appmod.VidDownloaderApp()
    window.settings = settings
    window.spoken = []
    window.speak = lambda text: window.spoken.append(text) or True
    window.download_dir = tmp
    return window


def find_menu(menu, title):
    for action in menu.actions():
        submenu = action.menu()
        if submenu is None:
            continue
        if action.text() == title:
            return submenu
        found = find_menu(submenu, title)
        if found is not None:
            return found
    return None


class DetectLinkTests(unittest.TestCase):
    def test_youtube_links(self):
        accepted = [
            "https://youtu.be/dQw4w9WgXcQ",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://m.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://www.youtube.com/shorts/abc123",
            "https://www.youtube.com/embed/abc123",
            "https://www.youtube.com/live/abc123",
            "https://www.youtube-nocookie.com/embed/abc123",
            "https://www.youtube.com/playlist?list=PL123",
            "https://music.youtube.com/playlist?list=OLAK5uy_abc",
        ]
        for url in accepted:
            with self.subTest(url=url):
                self.assertEqual(appmod.detect_clipboard_link(url), ("YouTube", url))
        rejected = [
            "https://www.youtube.com/@nama",
            "https://www.youtube.com/feed/subscriptions",
            "https://www.youtube.com/",
        ]
        for url in rejected:
            with self.subTest(url=url):
                self.assertIsNone(appmod.detect_clipboard_link(url))

    def test_tiktok_links(self):
        accepted = [
            "https://www.tiktok.com/@user/video/1234567890",
            "https://m.tiktok.com/v/12345.html",
            "https://vm.tiktok.com/ZSabcdef/",
            "https://vt.tiktok.com/ZSabcdef/",
            "https://tiktok.com/t/ZTabcdef/",
        ]
        for url in accepted:
            with self.subTest(url=url):
                self.assertEqual(appmod.detect_clipboard_link(url), ("TikTok", url))
        self.assertIsNone(appmod.detect_clipboard_link("https://www.tiktok.com/"))

    def test_instagram_links(self):
        accepted = [
            "https://www.instagram.com/p/ABC123/",
            "https://www.instagram.com/reel/ABC123/?igsh=xyz",
            "https://instagram.com/reels/ABC123/",
            "https://m.instagram.com/reel/ABC123/",
            "https://instagr.am/p/ABC123/",
            "https://www.instagram.com/tv/ABC123/",
            "https://www.instagram.com/stories/user/123/",
        ]
        for url in accepted:
            with self.subTest(url=url):
                self.assertEqual(appmod.detect_clipboard_link(url), ("Instagram", url))
        rejected = [
            "https://www.instagram.com/username",
            "https://www.instagram.com/explore/tags/music/",
        ]
        for url in rejected:
            with self.subTest(url=url):
                self.assertIsNone(appmod.detect_clipboard_link(url))

    def test_rejects_other_platforms_and_mixed_text(self):
        for text in [
            "https://example.com/video",
            "https://www.facebook.com/watch/?v=123",
            "https://twitter.com/user/status/123",
            "https://soundcloud.com/user/track",
            "Lihat video ini https://vt.tiktok.com/ZSabc/",
            "https://youtu.be/dQw4w9WgXcQ extra",
            "javascript:alert(1)",
            "",
            "   ",
        ]:
            with self.subTest(text=text):
                self.assertIsNone(appmod.detect_clipboard_link(text))


class DeviceHelperTests(unittest.TestCase):
    def test_parse_mpv_device_list(self):
        output = (
            "List of detected audio devices:\n"
            "  'auto' (Autoselect device)\n"
            "  'wasapi/{455add86-7ca2-4913-96ec-1c0ff528f88b}' (Headset (USB Audio))\n"
            "  'wasapi/{c0eb8ba9-dc85-4f4e-ac7c-a55bb3ca43fd}' (OUT 11-12 (SPDIF) (BEHRINGER UMC 1820))\n"
            "  'openal' (Default (openal))\n"
        )
        devices = appmod.parse_mpv_audio_device_list(output)
        self.assertEqual(devices, [
            ("wasapi/{455add86-7ca2-4913-96ec-1c0ff528f88b}", "Headset (USB Audio)"),
            ("wasapi/{c0eb8ba9-dc85-4f4e-ac7c-a55bb3ca43fd}", "OUT 11-12 (SPDIF) (BEHRINGER UMC 1820)"),
        ])

    def test_qt_device_to_mpv_id(self):
        device = SimpleNamespace(id=lambda: b"{0.0.0.00000000}.{455add86-7ca2-4913-96ec-1c0ff528f88b}")
        self.assertEqual(
            appmod.qt_device_to_mpv_id(device),
            "wasapi/{455add86-7ca2-4913-96ec-1c0ff528f88b}")

    def test_real_device_list_parses(self):
        devices = appmod.list_mpv_audio_devices()
        self.assertTrue(devices, "mpv bawaan harus mengembalikan minimal satu device")
        for dev_id, desc in devices:
            self.assertNotIn(dev_id, ("auto", "openal", "null"))
            self.assertTrue(dev_id and desc)


class ClipboardDialogTests(unittest.TestCase):
    def test_dialog_indonesian_defaults_to_play(self):
        dialog = appmod.ClipboardLinkDialog("YouTube", "https://youtu.be/x", "id")
        self.assertEqual(dialog.windowTitle(), "Tautan Terdeteksi - YouTube")
        self.assertEqual(dialog.download_button.text(), "Unduh")
        self.assertEqual(dialog.play_button.text(), "Putar")
        self.assertEqual(dialog.close_button.text(), "Tutup")
        self.assertTrue(dialog.play_button.isDefault())
        self.assertEqual(dialog.choice, "close")
        dialog.download_button.click()
        self.assertEqual(dialog.choice, "download")

    def test_dialog_english(self):
        dialog = appmod.ClipboardLinkDialog("TikTok", "https://vt.tiktok.com/x/", "en")
        self.assertEqual(dialog.windowTitle(), "Link Detected - TikTok")
        self.assertEqual(dialog.download_button.text(), "Download")
        dialog.close_button.click()
        self.assertEqual(dialog.choice, "close")

    def test_dialog_button_order_and_tab(self):
        from PyQt6.QtTest import QTest
        dialog = appmod.ClipboardLinkDialog("YouTube", "https://youtu.be/x", "id")
        dialog.show()
        app.processEvents()
        self.assertTrue(dialog.play_button.hasFocus(), "fokus awal harus di Putar")
        QTest.keyClick(dialog, Qt.Key.Key_Tab)
        app.processEvents()
        self.assertTrue(dialog.download_button.hasFocus(), "Tab pertama harus ke Unduh")
        QTest.keyClick(dialog, Qt.Key.Key_Tab)
        app.processEvents()
        self.assertTrue(dialog.close_button.hasFocus(), "Tab kedua harus ke Tutup")
        dialog.close()


class ClipboardPopupTests(unittest.TestCase):
    def setUp(self):
        FakeDialog.instances = []
        FakeDialog.choice = "close"
        self.win = make_window()
        self.clipboard = QApplication.clipboard()
        self.clipboard.setText("")
        self.win._last_clipboard_text = ""
        self.win._clipboard_dirty = False

    def tearDown(self):
        self.win.close()

    def test_supported_link_shows_popup_and_keeps_box_clean(self):
        url = "https://vt.tiktok.com/ZSabc123/"
        self.clipboard.setText(url)
        self.win.url_entry.setText("")
        with mock.patch.object(appmod, "ClipboardLinkDialog", FakeDialog):
            self.win.auto_paste_clipboard()
        self.assertEqual(len(FakeDialog.instances), 1)
        self.assertEqual(FakeDialog.instances[0].platform, "TikTok")
        self.assertEqual(FakeDialog.instances[0].url, url)
        self.assertEqual(self.win.url_entry.text(), "")

    def test_other_link_ignored_box_clean(self):
        self.clipboard.setText("https://example.com/video")
        with mock.patch.object(appmod, "ClipboardLinkDialog", FakeDialog):
            self.win.auto_paste_clipboard()
        self.assertEqual(FakeDialog.instances, [])
        self.assertEqual(self.win.url_entry.text(), "")

    def test_share_text_with_link_ignored(self):
        self.clipboard.setText("Cek video ini https://youtu.be/abc123")
        with mock.patch.object(appmod, "ClipboardLinkDialog", FakeDialog):
            self.win.auto_paste_clipboard()
        self.assertEqual(FakeDialog.instances, [])
        self.assertEqual(self.win.url_entry.text(), "")

    def test_choice_download_queues_url_with_active_format(self):
        FakeDialog.choice = "download"
        self.win.current_format = "Audio (MP3)"
        self.win.current_quality = "320kbps"
        self.win.current_pitch = 2
        self.win.is_downloading = True  # jangan jalankan worker thread sungguhan
        captured = []
        self.win._download_url_direct = lambda url: captured.append(url)
        url = "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        self.clipboard.setText(url)
        with mock.patch.object(appmod, "ClipboardLinkDialog", FakeDialog):
            self.win.auto_paste_clipboard()
        self.assertEqual(captured, [url])
        self.assertEqual(self.win.url_entry.text(), "")

    def test_choice_play_opens_player(self):
        FakeDialog.choice = "play"
        captured = []
        self.win._open_player = lambda urls, video_mode=True, label=None: captured.append(
            (list(urls), video_mode, label))
        url = "https://www.instagram.com/reel/ABC123/"
        self.clipboard.setText(url)
        with mock.patch.object(appmod, "ClipboardLinkDialog", FakeDialog):
            self.win.auto_paste_clipboard()
        self.assertEqual(captured, [([url], True, None)])

    def test_same_clipboard_text_not_asked_twice(self):
        url = "https://youtu.be/dQw4w9WgXcQ"
        self.clipboard.setText(url)
        with mock.patch.object(appmod, "ClipboardLinkDialog", FakeDialog):
            self.win.auto_paste_clipboard()
            self.win.auto_paste_clipboard()
        self.assertEqual(len(FakeDialog.instances), 1)
        self.win._on_clipboard_data_changed()
        with mock.patch.object(appmod, "ClipboardLinkDialog", FakeDialog):
            self.win.auto_paste_clipboard()
        self.assertEqual(len(FakeDialog.instances), 2)

    def test_download_url_direct_enqueues_task(self):
        self.win.current_format = "Audio (WAV)"
        self.win.current_quality = "Studio 24-bit (Hi-Res)"
        self.win.current_pitch = -3
        self.win.is_downloading = True
        self.win._download_url_direct("https://vt.tiktok.com/ZSabc/")
        task = self.win.download_queue.get_nowait()
        self.assertEqual(task["items"][0]["url"], "https://vt.tiktok.com/ZSabc/")
        self.assertEqual(task["format"], "Audio (WAV)")
        self.assertEqual(task["quality"], "Studio 24-bit (Hi-Res)")
        self.assertEqual(task["pitch"], -3)
        self.assertEqual(self.win.url_entry.text(), "")


class AudioOutputTests(unittest.TestCase):
    def setUp(self):
        self.win = make_window()
        self.win.mpv_ipc = FakeIPC()

    def tearDown(self):
        self.win.close()

    def test_devices_loaded_at_startup(self):
        self.assertEqual(self.win._mpv_devices, DEVICES)

    def test_context_menu_lists_flat_devices(self):
        captured = []

        class RecordingMenu(QMenu):
            def exec(self, *args, **kwargs):
                captured.append(self)
                return None

        with mock.patch("PyQt6.QtWidgets.QMenu", RecordingMenu), \
             mock.patch.object(appmod, "list_mpv_audio_devices", return_value=list(DEVICES)):
            self.win.show_context_menu(QPoint(5, 5))
        audio_menu = find_menu(captured[0], "Output Audio")
        self.assertIsNotNone(audio_menu, "submenu Output Audio harus ada")
        texts = [a.text() for a in audio_menu.actions()]
        self.assertEqual(texts, [self.win.tr("audio_output_default")] + [d for _, d in DEVICES])
        self.assertTrue(audio_menu.actions()[0].isCheckable())
        self.assertTrue(audio_menu.actions()[0].isChecked())

    def test_select_device_saves_and_switches_live(self):
        dev_id, desc = DEVICES[1]
        self.win.set_audio_output(dev_id, desc)
        self.assertEqual(self.win.current_audio_device_id, dev_id)
        self.assertEqual(self.win.current_audio_device_name, desc)
        self.assertEqual(self.win.settings.value("audio_device_id"), dev_id)
        self.assertEqual(self.win.settings.value("audio_device_name"), desc)
        self.assertEqual(self.win.mpv_ipc.sent, [["set_property", "audio-device", dev_id]])
        self.assertIn(desc, self.win.status_label.text())
        self.assertIn(desc, self.win.spoken[-1])

    def test_select_default_output(self):
        self.win.set_audio_output(DEVICES[0][0], DEVICES[0][1])
        self.win.mpv_ipc.sent.clear()
        self.win.set_audio_output("", "")
        self.assertEqual(self.win.current_audio_device_id, "")
        self.assertEqual(self.win.settings.value("audio_device_id"), "")
        self.assertEqual(self.win.mpv_ipc.sent, [["set_property", "audio-device", "auto"]])
        self.assertIn(self.win.tr("audio_output_default_short"), self.win.status_label.text())

    def test_saved_device_restored_on_startup(self):
        dev_id, desc = DEVICES[2]
        win = make_window({"audio_device_id": dev_id, "audio_device_name": desc})
        try:
            self.assertEqual(win.current_audio_device_id, dev_id)
            self.assertEqual(win.current_audio_device_name, desc)
            self.assertNotIn("terputus", win.status_label.text())
        finally:
            win.close()

    def test_missing_saved_device_falls_back_at_startup(self):
        missing = "wasapi/{deadbeef-dead-beef-dead-beefdeadbeef}"
        win = make_window({"audio_device_id": missing, "audio_device_name": "Soundcard Lama"})
        try:
            self.assertEqual(win.current_audio_device_id, "")
            self.assertEqual(win.settings.value("audio_device_id"), "")
            self.assertIn("Soundcard Lama", win.status_label.text())
            self.assertIn("terputus", win.status_label.text())
        finally:
            win.close()

    def test_unplug_falls_back_to_default_and_announces(self):
        dev_id, desc = DEVICES[2]
        self.win.set_audio_output(dev_id, desc)
        self.win.mpv_ipc.sent.clear()
        self.win.spoken.clear()
        self.win.media_devices = SimpleNamespace(
            audioOutputs=lambda: [],
            defaultAudioOutput=lambda: SimpleNamespace(description=lambda: "Speakers Default"))
        self.win.refresh_mpv_audio_devices = lambda: (
            setattr(self.win, "_mpv_devices", list(DEVICES[:1])) or self.win._mpv_devices)
        self.win.on_audio_outputs_changed()
        self.assertEqual(self.win.current_audio_device_id, "")
        self.assertEqual(self.win.settings.value("audio_device_id"), "")
        self.assertEqual(self.win.mpv_ipc.sent, [["set_property", "audio-device", "auto"]])
        self.assertIn("terputus", self.win.status_label.text())
        self.assertIn("Headset (USB Audio)", self.win.status_label.text())
        self.assertIn("Speakers Default", self.win.spoken[-1])

    def test_other_device_unplugged_keeps_selection(self):
        dev_id, desc = DEVICES[0]
        self.win.set_audio_output(dev_id, desc)
        self.win.mpv_ipc.sent.clear()
        self.win.refresh_mpv_audio_devices = lambda: (
            setattr(self.win, "_mpv_devices", list(DEVICES[1:])) or self.win._mpv_devices)
        qt_dev = SimpleNamespace(
            id=lambda: b"{0.0.0.00000000}.{11111111-1111-1111-1111-111111111111}")
        self.win.media_devices = SimpleNamespace(
            audioOutputs=lambda: [qt_dev],
            defaultAudioOutput=lambda: SimpleNamespace(description=lambda: "X"))
        self.win.on_audio_outputs_changed()
        self.assertEqual(self.win.current_audio_device_id, dev_id)
        self.assertEqual(self.win.mpv_ipc.sent, [])

    def test_open_player_passes_device_and_ipc_pipe(self):
        dev_id, desc = DEVICES[1]
        self.win.set_audio_output(dev_id, desc)
        self.win.mpv_ipc = None
        popen_calls = []
        ipc_calls = []

        class FakeProc:
            pid = 4242

            def poll(self):
                return None

        def fake_popen(cmd):
            popen_calls.append(cmd)
            return FakeProc()

        def fake_ipc(pipe):
            ipc_calls.append(pipe)
            return FakeIPC()

        with mock.patch.object(appmod.subprocess, "Popen", fake_popen), \
             mock.patch.object(appmod, "MpvIPC", fake_ipc), \
             mock.patch.object(appmod, "terminate_processes_by_path", return_value=[]), \
             mock.patch.object(self.win, "_write_play_log"):
            self.win._open_player(["https://youtu.be/x"], video_mode=True)
        self.assertEqual(len(popen_calls), 1)
        cmd = popen_calls[0]
        self.assertIn(f"--audio-device={dev_id}", cmd)
        self.assertIn("--input-ipc-server=" + ipc_calls[0], cmd)
        self.assertTrue(ipc_calls[0].startswith(r"\\.\pipe\vid-downloader-mpv-"))
        self.assertEqual(cmd[-1], "https://youtu.be/x")

    def test_open_player_drops_missing_device_and_announces(self):
        self.win.current_audio_device_id = "wasapi/{deadbeef-dead-beef-dead-beefdeadbeef}"
        self.win.current_audio_device_name = "Soundcard Hilang"
        popen_calls = []

        class FakeProc:
            pid = 4343

            def poll(self):
                return None

        with mock.patch.object(appmod.subprocess, "Popen",
                               lambda cmd: popen_calls.append(cmd) or FakeProc()), \
             mock.patch.object(appmod, "MpvIPC", lambda pipe: FakeIPC()), \
             mock.patch.object(appmod, "terminate_processes_by_path", return_value=[]), \
             mock.patch.object(self.win, "_write_play_log"):
            self.win._open_player(["https://youtu.be/x"], video_mode=True)
        self.assertEqual(self.win.current_audio_device_id, "")
        self.assertFalse(any(arg.startswith("--audio-device=") for arg in popen_calls[0]))
        self.assertIn("Soundcard Hilang", self.win.spoken[-1])
        self.assertIn("terputus", self.win.spoken[-1])


if __name__ == "__main__":
    unittest.main(verbosity=2)
