"""Offline UI tests for playlists: buttons, picker, manager, context-menu row, play order."""
import os
import sys
import tempfile
import unittest
from unittest import mock

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from PyQt6.QtCore import QSettings, QTimer, Qt
from PyQt6.QtWidgets import QApplication, QDialog, QMenu

import main as appmod

app = QApplication.instance() or QApplication([])

_tmp = tempfile.mkdtemp(prefix="vd_pl_ui_settings_")
QSettings.setDefaultFormat(QSettings.Format.IniFormat)
QSettings.setPath(QSettings.Format.IniFormat, QSettings.Scope.UserScope, _tmp)


def make_window(store_path, download_dir):
    settings = QSettings(os.path.join(_tmp, "app.ini"), QSettings.Format.IniFormat)
    settings.setValue("download_path", download_dir)
    with mock.patch.object(appmod, "QSettings", return_value=settings), \
         mock.patch.object(appmod.QTimer, "singleShot"), \
         mock.patch.object(appmod.VidDownloaderApp, "auto_paste_clipboard"):
        window = appmod.VidDownloaderApp()
    window.playlist_store = appmod.PlaylistStore(store_path)
    window.spoken = []
    window.speak = lambda text: window.spoken.append(text) or True
    return window


def rows(count=3):
    return [{"title": f"Lagu {i}", "url": f"https://youtu.be/v{i}", "duration": 100 + i}
            for i in range(count)]


class PlaylistUiBase(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="vd_pl_ui_")
        self.path = os.path.join(self.dir, "playlists.json")
        self.win = make_window(self.path, self.dir)
        self.win.show()
        app.processEvents()

    def tearDown(self):
        self.win.close()

    def select_rows(self, *indexes):
        self.win.results_list.clearSelection()
        for i in indexes:
            self.win.results_list.item(i).setSelected(True)
        app.processEvents()


class MainWindowButtonTests(PlaylistUiBase):
    def test_buttons_exist_and_follow_selection(self):
        self.assertFalse(self.win.add_playlist_button.isEnabled())
        self.assertTrue(self.win.my_playlists_button.isEnabled())
        self.win.on_search_finished(rows(2))
        self.assertTrue(self.win.add_playlist_button.isEnabled())
        self.win.results_list.clearSelection()
        app.processEvents()
        self.assertFalse(self.win.add_playlist_button.isEnabled())
        self.select_rows(1)
        self.assertTrue(self.win.add_playlist_button.isEnabled())

    def test_add_with_no_selection_speaks_hint(self):
        self.win.add_selected_to_playlist()
        self.assertIn("Pilih lagu atau album dulu.", self.win.spoken)

    def test_add_selection_to_existing_playlist(self):
        playlist = self.win.playlist_store.create("Muse")
        self.win.on_search_finished(rows(3))
        self.select_rows(0, 2)

        class FakePicker:
            def __init__(self, *args, **kwargs):
                pass

            def exec(self):
                return QDialog.DialogCode.Accepted

            def selected_playlist(self):
                return playlist

        with mock.patch.object(appmod, "PlaylistPickerDialog", FakePicker):
            self.win.add_selected_to_playlist()
        stored = appmod.PlaylistStore(self.path).get(playlist["id"])
        self.assertEqual([i["video_id"] for i in stored["items"]], ["v0", "v2"])
        self.assertIn("2 item ditambahkan ke Muse.", self.win.spoken)

    def test_add_duplicates_reports_skipped(self):
        playlist = self.win.playlist_store.create("Muse")
        self.win.playlist_store.add_item(playlist["id"], appmod.playlist_item_from_result(
            {"url": "https://youtu.be/v0", "title": "Lagu 0"}))
        self.win.on_search_finished(rows(2))
        self.select_rows(0)

        class FakePicker:
            def __init__(self, *args, **kwargs):
                pass

            def exec(self):
                return QDialog.DialogCode.Accepted

            def selected_playlist(self):
                return playlist

        with mock.patch.object(appmod, "PlaylistPickerDialog", FakePicker):
            self.win.add_selected_to_playlist()
        self.assertEqual(len(playlist["items"]), 1)
        self.assertIn("Tidak ada item baru", self.win.spoken[0])
        self.assertIn("1 item dilewati", self.win.spoken[0])


class PickerDialogTests(PlaylistUiBase):
    def test_empty_state_disables_add(self):
        dialog = appmod.PlaylistPickerDialog(self.win.playlist_store, self.win.tr)
        self.assertEqual(dialog.list.count(), 0)
        self.assertFalse(dialog.list.isEnabled())
        self.assertFalse(dialog.add_button.isEnabled())
        self.assertIn("Belum ada playlist", dialog.hint.text())

    def test_lists_playlists_with_counts_and_selects_first(self):
        pl = self.win.playlist_store.create("Muse")
        self.win.playlist_store.add_item(pl["id"], appmod.playlist_item_from_result(
            {"url": "https://youtu.be/v0", "title": "Lagu 0"}))
        self.win.playlist_store.create("Coldplay")
        dialog = appmod.PlaylistPickerDialog(self.win.playlist_store, self.win.tr)
        self.assertEqual(dialog.list.count(), 2)
        self.assertIn("Muse (1 item)", dialog.list.item(0).text())
        self.assertEqual(dialog.list.currentRow(), 0)
        self.assertTrue(dialog.add_button.isEnabled())

    def test_new_playlist_created_and_selected(self):
        dialog = appmod.PlaylistPickerDialog(self.win.playlist_store, self.win.tr)
        with mock.patch.object(appmod.QInputDialog, "getText", return_value=("Muse", True)):
            dialog._on_new()
        self.assertEqual(dialog.list.count(), 1)
        self.assertEqual(dialog.selected_playlist()["name"], "Muse")
        self.assertIn("Playlist Muse dibuat.", dialog.hint.text())

    def test_new_playlist_duplicate_warns(self):
        self.win.playlist_store.create("Muse")
        dialog = appmod.PlaylistPickerDialog(self.win.playlist_store, self.win.tr)
        with mock.patch.object(appmod.QInputDialog, "getText", return_value=("muse", True)), \
             mock.patch.object(appmod.QMessageBox, "warning") as warning:
            dialog._on_new()
        warning.assert_called_once()
        self.assertEqual(dialog.list.count(), 1)


class ManagerDialogTests(PlaylistUiBase):
    def make_dialog(self):
        self.played = []
        dialog = appmod.PlaylistManagerDialog(
            self.win.playlist_store, self.win.tr,
            play_callback=lambda items, name: self.played.append((items, name)))
        return dialog

    def seed(self):
        pl = self.win.playlist_store.create("Muse")
        for vid in ("a", "b", "c"):
            self.win.playlist_store.add_item(pl["id"], appmod.playlist_item_from_result(
                {"url": f"https://youtu.be/{vid}", "title": f"Lagu {vid}"}))
        return pl

    def test_lists_and_loads_items(self):
        self.seed()
        dialog = self.make_dialog()
        self.assertEqual(dialog.playlists.count(), 1)
        self.assertEqual(dialog.items.count(), 3)
        self.assertIn("Lagu a", dialog.items.item(0).text())
        self.assertTrue(dialog.play_button.isEnabled())

    def test_play_all_passes_order(self):
        self.seed()
        dialog = self.make_dialog()
        dialog._play_all()
        items, name = self.played[0]
        self.assertEqual([i["video_id"] for i in items], ["a", "b", "c"])
        self.assertEqual(name, "Muse")

    def test_play_single_passes_only_selected_item(self):
        self.seed()
        dialog = self.make_dialog()
        dialog.items.setCurrentRow(1)
        dialog._play_single()
        items, name = self.played[0]
        self.assertEqual([i["video_id"] for i in items], ["b"])
        self.assertEqual(name, "Muse")

    def test_enter_on_item_plays_single(self):
        self.seed()
        dialog = self.make_dialog()
        dialog.items.setCurrentRow(2)
        dialog.items.itemActivated.emit(dialog.items.item(2))
        self.assertEqual([i["video_id"] for i in self.played[0][0]], ["c"])

    def test_primary_button_order_and_tab_chain(self):
        self.seed()
        dialog = self.make_dialog()
        dialog.show()
        app.processEvents()
        self.assertLess(dialog.single_button.geometry().x(), dialog.play_button.geometry().x())
        self.assertLess(dialog.play_button.geometry().x(), dialog.new_button.geometry().x())
        self.assertIs(dialog.single_button.nextInFocusChain(), dialog.play_button)
        self.assertIs(dialog.play_button.nextInFocusChain(), dialog.new_button)
        self.assertIs(dialog.new_button.nextInFocusChain(), dialog.up_button)
        self.assertTrue(dialog.single_button.isDefault())
        self.assertFalse(dialog.play_button.isDefault())
        dialog.close()

    def test_enter_on_playlist_opens_items_instead_of_playing(self):
        self.seed()
        dialog = self.make_dialog()
        dialog.show()
        app.processEvents()
        dialog.playlists.setFocus()
        dialog.playlists.itemActivated.emit(dialog.playlists.item(0))
        self.assertEqual(self.played, [])
        self.assertIs(app.focusWidget(), dialog.items)
        dialog.close()

    def test_single_button_requires_selection_and_has_shortcut(self):
        pl = self.win.playlist_store.create("Muse")
        dialog = self.make_dialog()
        self.assertFalse(dialog.single_button.isEnabled())
        self.win.playlist_store.add_item(pl["id"], appmod.playlist_item_from_result(
            {"url": "https://youtu.be/a", "title": "Lagu a"}))
        dialog.refresh_playlists(select_pid=pl["id"])
        self.assertTrue(dialog.single_button.isEnabled())
        self.assertEqual(dialog.single_button.shortcut().toString(), "Ctrl+Return")

    def test_play_from_row(self):
        self.seed()
        dialog = self.make_dialog()
        dialog.items.setCurrentRow(1)
        dialog._play_from(1)
        self.assertEqual([i["video_id"] for i in self.played[0][0]], ["b", "c"])

    def test_move_up_down_persists_and_keeps_selection(self):
        pl = self.seed()
        dialog = self.make_dialog()
        dialog.items.setCurrentRow(2)
        dialog._move(-1)
        self.assertEqual([i["video_id"] for i in pl["items"]], ["a", "c", "b"])
        self.assertEqual(dialog.items.currentRow(), 1)
        dialog._move(1)
        self.assertEqual([i["video_id"] for i in pl["items"]], ["a", "b", "c"])
        self.assertIn("Dipindah ke posisi 3 dari 3.", dialog.status.text())

    def test_move_bounds_disable_buttons(self):
        self.seed()
        dialog = self.make_dialog()
        dialog.items.setCurrentRow(0)
        self.assertFalse(dialog.up_button.isEnabled())
        self.assertTrue(dialog.down_button.isEnabled())
        dialog.items.setCurrentRow(2)
        self.assertTrue(dialog.up_button.isEnabled())
        self.assertFalse(dialog.down_button.isEnabled())

    def test_remove_item(self):
        pl = self.seed()
        dialog = self.make_dialog()
        dialog.items.setCurrentRow(0)
        dialog._remove_item()
        self.assertEqual([i["video_id"] for i in pl["items"]], ["b", "c"])
        self.assertEqual(dialog.items.count(), 2)
        self.assertIn("Sisa 2 item", dialog.status.text())

    def test_remove_last_item_shows_empty_state(self):
        pl = self.win.playlist_store.create("Muse")
        self.win.playlist_store.add_item(pl["id"], appmod.playlist_item_from_result(
            {"url": "https://youtu.be/a", "title": "Lagu a"}))
        dialog = self.make_dialog()
        dialog.items.setCurrentRow(0)
        dialog._remove_item()
        self.assertEqual(dialog.items.count(), 0)
        self.assertFalse(dialog.play_button.isEnabled())
        self.assertIn("masih kosong", dialog.status.text())

    def test_empty_store_message(self):
        dialog = self.make_dialog()
        self.assertEqual(dialog.playlists.count(), 0)
        self.assertIn("Belum ada playlist", dialog.status.text())
        self.assertFalse(dialog.play_button.isEnabled())

    def test_create_playlist_from_manager(self):
        dialog = self.make_dialog()
        with mock.patch.object(appmod.QInputDialog, "getText", return_value=("Baru", True)):
            dialog._create_playlist()
        self.assertEqual(dialog.playlists.count(), 1)
        self.assertEqual(dialog.current_playlist()["name"], "Baru")
        self.assertIn("Playlist Baru dibuat.", dialog.status.text())

    def test_status_includes_playlist_name_and_album_without_count(self):
        pl = self.win.playlist_store.create("Muse")
        self.win.playlist_store.add_item(pl["id"], appmod.playlist_item_from_result(
            {"url": "", "title": "Absolution", "browseId": "MPREb_a", "__is_ytmusic_album": True}))
        dialog = self.make_dialog()
        self.assertEqual(dialog.status.text(), "Muse: 1 item")
        self.assertIn("Album: Absolution", dialog.items.item(0).text())
        self.assertNotIn("0 lagu", dialog.items.item(0).text())
        self.assertEqual(dialog.items.item(0).text(), "1. Album: Absolution")

    def test_rename(self):
        self.seed()
        dialog = self.make_dialog()
        with mock.patch.object(appmod.QInputDialog, "getText", return_value=("Muse Baru", True)):
            dialog._rename()
        self.assertEqual(self.win.playlist_store.list_playlists()[0]["name"], "Muse Baru")
        self.assertIn("Muse Baru", dialog.playlists.item(0).text())

    def test_rename_duplicate_rejected(self):
        self.seed()
        self.win.playlist_store.create("Coldplay")
        dialog = self.make_dialog()
        with mock.patch.object(appmod.QInputDialog, "getText", return_value=("Coldplay", True)), \
             mock.patch.object(appmod.QMessageBox, "warning") as warning:
            dialog._rename()
        warning.assert_called_once()
        self.assertEqual(self.win.playlist_store.get(dialog.current_playlist_id())["name"], "Muse")

    def test_delete_requires_confirmation(self):
        self.seed()
        dialog = self.make_dialog()
        with mock.patch.object(appmod.QMessageBox, "question",
                               return_value=appmod.QMessageBox.StandardButton.No):
            dialog._delete()
        self.assertEqual(len(self.win.playlist_store.list_playlists()), 1)
        with mock.patch.object(appmod.QMessageBox, "question",
                               return_value=appmod.QMessageBox.StandardButton.Yes):
            dialog._delete()
        self.assertEqual(self.win.playlist_store.list_playlists(), [])
        self.assertEqual(dialog.playlists.count(), 0)
        self.assertIn("Muse dihapus.", dialog.status.text())


class ContextMenuTests(PlaylistUiBase):
    def test_right_click_selects_row_under_cursor(self):
        self.win.on_search_finished(rows(4))
        self.select_rows(0)
        rect = self.win.results_list.visualItemRect(self.win.results_list.item(2))
        item = self.win.select_item_at(rect.center())
        self.assertIs(item, self.win.results_list.item(2))
        self.assertEqual(self.win.results_list.currentRow(), 2)
        self.assertEqual(len(self.win.results_list.selectedItems()), 1)

    def test_menu_has_no_duplicate_add_to_playlist(self):
        self.win.on_search_finished(rows(4))
        self.select_rows(0)
        captured = []

        class RecordingMenu(QMenu):
            def exec(self, *args, **kwargs):
                captured.append(self)
                return None

        rect = self.win.results_list.visualItemRect(self.win.results_list.item(1))
        with mock.patch("PyQt6.QtWidgets.QMenu", RecordingMenu):
            self.win.show_context_menu(rect.center())
        texts = [action.text() for action in captured[0].actions()]
        self.assertNotIn("Tambah ke Playlist...", texts)
        self.assertEqual(self.win.results_list.currentRow(), 1)


class PlayOrderTests(PlaylistUiBase):
    def test_songs_and_album_expand_in_order(self):
        self.win.playlist_store.create("Muse")
        items = [
            {"kind": "song", "video_id": "s1", "url": "https://youtu.be/s1", "title": "S1"},
            {"kind": "album", "browse_id": "MPREb_a", "title": "Album A", "track_count": 2},
            {"kind": "song", "video_id": "s2", "url": "https://youtu.be/s2", "title": "S2"},
        ]
        captured = []
        self.win.signals.user_playlist_ready.connect(lambda urls, name: captured.append((urls, name)))
        album = {"tracks": [
            {"videoId": "a2", "trackNumber": 2, "discNumber": 1},
            {"videoId": "a1", "trackNumber": 1, "discNumber": 1},
        ]}
        with mock.patch("ytmusicapi.YTMusic") as yt_class:
            yt_class.return_value.get_album.return_value = album
            self.win.bg_build_playlist_urls(items, "Muse")
        urls, name = captured[0]
        self.assertEqual(name, "Muse")
        self.assertEqual(urls, [
            "https://youtu.be/s1",
            "https://music.youtube.com/watch?v=a1",
            "https://music.youtube.com/watch?v=a2",
            "https://youtu.be/s2",
        ])

    def test_empty_album_without_tracks_reports_failure(self):
        captured = []
        self.win.signals.play_failed.connect(lambda message: captured.append(message))
        with mock.patch("ytmusicapi.YTMusic") as yt_class:
            yt_class.return_value.get_album.return_value = {"tracks": []}
            self.win.bg_build_playlist_urls(
                [{"kind": "album", "browse_id": "x", "title": "Kosong"}], "Muse")
        self.assertEqual(len(captured), 1)

    def test_shortcut_ctrl_shift_p_triggers_add(self):
        called = []
        self.win.add_selected_to_playlist = lambda: called.append(True)
        from PyQt6.QtTest import QTest
        QTest.keyClick(self.win, Qt.Key.Key_P,
                       Qt.KeyboardModifier.ControlModifier | Qt.KeyboardModifier.ShiftModifier)
        self.assertEqual(called, [True])

    def test_add_reports_save_failure(self):
        playlist = self.win.playlist_store.create("Muse")
        self.win.on_search_finished(rows(2))
        self.select_rows(0)

        class FakePicker:
            def __init__(self, *args, **kwargs):
                pass

            def exec(self):
                return QDialog.DialogCode.Accepted

            def selected_playlist(self):
                return playlist

        with mock.patch.object(appmod, "PlaylistPickerDialog", FakePicker), \
             mock.patch.object(self.win.playlist_store, "save", side_effect=OSError("disk penuh")):
            self.win.add_selected_to_playlist()
        self.assertIn("Gagal menyimpan playlist", self.win.spoken[0])

    def test_persisted_playlist_survives_restart(self):
        pl = self.win.playlist_store.create("Muse")
        self.win.playlist_store.add_item(pl["id"], appmod.playlist_item_from_result(
            {"url": "https://youtu.be/v0", "title": "Lagu 0"}))
        second = make_window(self.path, self.dir)
        self.assertEqual([p["name"] for p in second.playlist_store.list_playlists()], ["Muse"])
        self.assertEqual(len(second.playlist_store.list_playlists()[0]["items"]), 1)
        second.close()


if __name__ == "__main__":
    unittest.main(verbosity=2)
