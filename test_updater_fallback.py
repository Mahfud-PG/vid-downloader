"""Offline real-method tests for UpdateCheckerThread fallback and error message."""
import ast
from email.message import Message
import io
import json
from pathlib import Path
from types import SimpleNamespace
import unittest
import urllib.error
import urllib.parse
import urllib.request
from unittest.mock import patch
import re

source = ast.parse(Path(__file__).with_name('main.py').read_text(encoding='utf-8'))
checker_cls = next(n for n in source.body if isinstance(n, ast.ClassDef) and n.name == 'UpdateCheckerThread')
app_cls = next(n for n in source.body if isinstance(n, ast.ClassDef) and n.name == 'VidDownloaderApp')
on_err_fn = next(n for n in app_cls.body if isinstance(n, ast.FunctionDef) and n.name == 'on_update_error')


class DummySignal:
    def __init__(self):
        self.calls = []

    def emit(self, *args):
        self.calls.append(args)


class DummyQThread:
    def __init__(self):
        pass


namespace = {
    'QThread': DummyQThread,
    'pyqtSignal': lambda *a, **kw: None,
    'urllib': urllib,
    'json': json,
    're': re,
    'GITHUB_REPO': 'Mahfud-PG/vid-downloader',
    'QMessageBox': SimpleNamespace(warning=lambda *a, **kw: None),
}
exec(compile(ast.Module(body=[checker_cls, on_err_fn], type_ignores=[]), 'main.py', 'exec'), namespace)
UpdateCheckerThread = namespace['UpdateCheckerThread']


class FakeResponse:
    def __init__(self, body='', url=''):
        self._data = body.encode('utf-8') if isinstance(body, str) else body
        self._url = url

    def read(self):
        return self._data

    def geturl(self):
        return self._url

    def __enter__(self):
        return self

    def __exit__(self, exc_type, exc, tb):
        return False


def make_checker(current_version='1.4.0', repo='Mahfud-PG/vid-downloader'):
    c = UpdateCheckerThread(current_version, repo, silent=False)
    c.update_found = DummySignal()
    c.no_update = DummySignal()
    c.error_occurred = DummySignal()
    return c


class UpdaterFallbackTests(unittest.TestCase):
    def test_api_success_emits_update_found(self):
        payload = json.dumps({
            'tag_name': 'v1.5.0',
            'body': 'Rilis baru',
            'assets': [{'name': 'VidDownloader.exe', 'browser_download_url': 'https://example.com/VidDownloader.exe'}],
        })
        c = make_checker('1.4.0')
        with patch('urllib.request.urlopen', return_value=FakeResponse(payload, 'https://api.github.com/...')):
            c.run()
        self.assertEqual(c.update_found.calls, [('1.5.0', 'Rilis baru', 'https://example.com/VidDownloader.exe')])
        self.assertEqual(c.error_occurred.calls, [])

    def test_api_403_rate_limit_falls_back_to_web_release(self):
        def fake_urlopen(req, timeout=10):
            url = req.full_url if hasattr(req, 'full_url') else str(req)
            if 'api.github.com' in url:
                raise urllib.error.HTTPError(url, 403, 'rate limit exceeded', Message(), io.BytesIO(b''))
            if url.endswith('/releases/latest'):
                return FakeResponse('', 'https://github.com/Mahfud-PG/vid-downloader/releases/tag/v1.5.0')
            if '/releases/expanded_assets/v1.5.0' in url:
                html = '<a href="/Mahfud-PG/vid-downloader/releases/download/v1.5.0/VidDownloader.exe">VidDownloader.exe</a>'
                return FakeResponse(html, url)
            raise AssertionError(f'Unexpected URL: {url}')

        c = make_checker('1.4.0')
        with patch('urllib.request.urlopen', side_effect=fake_urlopen):
            c.run()
        self.assertEqual(c.error_occurred.calls, [])
        self.assertEqual(len(c.update_found.calls), 1)
        tag, body, dl_url = c.update_found.calls[0]
        self.assertEqual(tag, '1.5.0')
        self.assertTrue(body)
        self.assertEqual(dl_url, 'https://github.com/Mahfud-PG/vid-downloader/releases/download/v1.5.0/VidDownloader.exe')

    def test_api_429_falls_back_and_reports_no_update_when_current(self):
        def fake_urlopen(req, timeout=10):
            url = req.full_url if hasattr(req, 'full_url') else str(req)
            if 'api.github.com' in url:
                raise urllib.error.HTTPError(url, 429, 'Too Many Requests', Message(), io.BytesIO(b''))
            if url.endswith('/releases/latest'):
                return FakeResponse('', 'https://github.com/Mahfud-PG/vid-downloader/releases/tag/v1.5.0')
            if '/releases/expanded_assets/v1.5.0' in url:
                html = '<a href="/Mahfud-PG/vid-downloader/releases/download/v1.5.0/VidDownloader.exe">VidDownloader.exe</a>'
                return FakeResponse(html, url)
            raise AssertionError(f'Unexpected URL: {url}')

        c = make_checker('1.5.0')
        with patch('urllib.request.urlopen', side_effect=fake_urlopen):
            c.run()
        self.assertEqual(c.error_occurred.calls, [])
        self.assertEqual(c.update_found.calls, [])
        self.assertEqual(c.no_update.calls, [('1.5.0',)])

    def test_fallback_head_when_expanded_assets_has_no_exe(self):
        def fake_urlopen(req, timeout=10):
            url = req.full_url if hasattr(req, 'full_url') else str(req)
            if 'api.github.com' in url:
                raise urllib.error.HTTPError(url, 403, 'rate limit exceeded', Message(), io.BytesIO(b''))
            if url.endswith('/releases/latest'):
                return FakeResponse('', 'https://github.com/Mahfud-PG/vid-downloader/releases/tag/v1.5.1')
            if '/releases/expanded_assets/v1.5.1' in url:
                return FakeResponse('<div>no links</div>', url)
            if url.endswith('/releases/download/v1.5.1/VidDownloader.exe') and getattr(req, 'method', None) == 'HEAD':
                return FakeResponse('', url)
            raise AssertionError(f'Unexpected URL: {url}')

        c = make_checker('1.5.0')
        with patch('urllib.request.urlopen', side_effect=fake_urlopen):
            c.run()
        self.assertEqual(c.error_occurred.calls, [])
        self.assertEqual(len(c.update_found.calls), 1)
        self.assertEqual(c.update_found.calls[0][0], '1.5.1')
        self.assertEqual(c.update_found.calls[0][2], 'https://github.com/Mahfud-PG/vid-downloader/releases/download/v1.5.1/VidDownloader.exe')

    def test_both_api_and_fallback_fail_emits_error(self):
        def fake_urlopen(req, timeout=10):
            url = req.full_url if hasattr(req, 'full_url') else str(req)
            if 'api.github.com' in url:
                raise urllib.error.HTTPError(url, 403, 'rate limit exceeded', Message(), io.BytesIO(b''))
            raise urllib.error.URLError('offline')

        c = make_checker('1.4.0')
        with patch('urllib.request.urlopen', side_effect=fake_urlopen):
            c.run()
        self.assertEqual(c.update_found.calls, [])
        self.assertEqual(len(c.error_occurred.calls), 1)

    def test_on_update_error_includes_manual_releases_url(self):
        warnings = []
        fake_app = SimpleNamespace(status_label=SimpleNamespace(setText=lambda *_: None))
        with patch.dict(namespace, {'QMessageBox': SimpleNamespace(warning=lambda *a: warnings.append(a))}):
            namespace['on_update_error'](fake_app, 'HTTP Error 403', False)
        self.assertEqual(len(warnings), 1)
        self.assertIn('https://github.com/Mahfud-PG/vid-downloader/releases/latest', warnings[0][2])


if __name__ == '__main__':
    unittest.main(verbosity=2)
