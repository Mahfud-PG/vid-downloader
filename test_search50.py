"""Offline real-method tests: no QWidget, updater, registry or network."""
import ast
from pathlib import Path
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

source = ast.parse(Path(__file__).with_name('main.py').read_text(encoding='utf-8'))
cls = next(n for n in source.body if isinstance(n, ast.ClassDef) and n.name == 'VidDownloaderApp')
method = next(n for n in cls.body if isinstance(n, ast.FunctionDef) and n.name == 'bg_search')
namespace = {'yt_dlp': SimpleNamespace(YoutubeDL=Mock())}
exec(compile(ast.Module(body=[method], type_ignores=[]), 'main.py', 'exec'), namespace)

class SearchTests(unittest.TestCase):
    def search(self, query, mode='single', entries=None, albums=None, error=None):
        self.done, self.failed = Mock(), Mock()
        app = SimpleNamespace(search_mode=mode, signals=SimpleNamespace(search_finished=self.done, finished=self.failed))
        self.extract = Mock(return_value=entries or {'entries': []}, side_effect=error)
        context = namespace['yt_dlp'].YoutubeDL.return_value
        context.__enter__ = Mock(return_value=SimpleNamespace(extract_info=self.extract))
        context.__exit__ = Mock(return_value=False)
        with patch('ytmusicapi.YTMusic') as music, patch('urllib.request.urlopen', side_effect=AssertionError('offline')):
            self.music_search = music.return_value.search
            self.music_search.return_value = albums or []
            namespace['bg_search'](app, query)
        if error is None:
            self.failed.emit.assert_not_called()
        return self.done.emit.call_args.args[0] if self.done.emit.called else None

    def test_single_requests_50(self):
        rows = [{'title': str(i)} for i in range(50)]
        self.assertEqual(self.search('music', entries={'entries': rows}), rows)
        self.extract.assert_called_once_with('ytsearch50:music', download=False)

    def test_album_requests_50_and_caps_page_overflow(self):
        rows = [{'title': str(i), 'browseId': str(i), 'playlistId': str(i)} for i in range(65)]
        result = self.search('album: music', albums=rows)
        self.music_search.assert_called_once_with('music', filter='albums', limit=50)
        self.assertEqual(len(result), 50)
        self.assertEqual(result[-1]['browseId'], '49')
        self.assertTrue(all(r['__is_ytmusic_album'] for r in result))

    def test_fewer_and_empty_results(self):
        for count in (0, 3):
            rows = [{'title': str(i)} for i in range(count)]
            self.assertEqual(len(self.search('music', entries={'entries': rows})), count)
            self.assertEqual(len(self.search('music', mode='album', albums=rows)), count)
            self.music_search.assert_called_once_with('music', filter='albums', limit=50)

    def test_playlist_url_not_capped_even_in_album_mode(self):
        rows = [{'title': str(i)} for i in range(75)]
        result = self.search('https://youtube.com/playlist?list=test', mode='album', entries={'entries': rows, 'title': 'Playlist'})
        self.assertEqual(len(result), 75)
        self.assertEqual(result[-1]['__playlist_index'], 75)
        self.assertEqual(result[-1]['__playlist_title'], 'Playlist')
        self.music_search.assert_not_called()

    def test_direct_video_url_unchanged(self):
        row = {'title': 'Video', 'url': 'https://example.com/video'}
        self.assertEqual(self.search(row['url'], entries=row), [row])
        self.extract.assert_called_once_with(row['url'], download=False)

    def test_extractor_error_signal_preserved(self):
        self.assertIsNone(self.search('music', error=RuntimeError('network failed')))
        self.failed.emit.assert_called_once_with('Error: network failed', False)

if __name__ == '__main__':
    unittest.main(verbosity=2)
