"""Copy the v1.7.0 candidate to the Desktop, backing up the previous binary first."""
import ctypes
from ctypes import wintypes
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import time
import winreg

root = Path(r"E:\antigravity\vid downloader")
src = root / "dist-1.7.0" / "VidDownloader.exe"
desktop = Path(subprocess.check_output(
    ["powershell.exe", "-NoProfile", "-Command",
     '[Environment]::GetFolderPath("Desktop")'], text=True).strip())
dst = desktop / "Vid Downloader.exe"
hashfile = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()


def ps(command, timeout=30):
    return subprocess.run(
        ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", command],
        capture_output=True, text=True, timeout=timeout)


def running_paths():
    out = ps("Get-Process | Where-Object { $_.ProcessName -like '*Vid*Downloader*' } | "
             "Select-Object -ExpandProperty Path")
    return [line.strip() for line in out.stdout.splitlines() if line.strip()]


def settings():
    result = {}
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\VidDownloader\App") as key:
            for i in range(winreg.QueryInfoKey(key)[1]):
                name, value, kind = winreg.EnumValue(key, i)
                result[name] = (value, kind)
    except FileNotFoundError:
        pass
    return result


report = {"source": str(src), "desktop": str(dst)}
report["sha256_source"] = hashfile(src)
report["bytes_source"] = src.stat().st_size

active = running_paths()
if active:
    raise SystemExit(f"Vid Downloader masih berjalan: {active}. Tutup dulu sebelum menyalin.")

report["desktop_existed"] = dst.exists()
if dst.exists():
    report["sha256_desktop_before"] = hashfile(dst)
    report["bytes_desktop_before"] = dst.stat().st_size
    if report["sha256_desktop_before"] == report["sha256_source"]:
        report["copied"] = False
        report["note"] = "Desktop sudah berisi biner yang sama."
    else:
        backup = root / "backups" / ("desktop_before_v170_" + time.strftime("%Y%m%d_%H%M%S") + ".exe")
        backup.parent.mkdir(exist_ok=True)
        shutil.copy2(dst, backup)
        assert hashfile(backup) == report["sha256_desktop_before"]
        report["backup"] = str(backup)
        shutil.copy2(src, dst)
        report["copied"] = True
else:
    shutil.copy2(src, dst)
    report["copied"] = True

report["sha256_desktop_after"] = hashfile(dst)
report["bytes_desktop_after"] = dst.stat().st_size
assert report["sha256_desktop_after"] == report["sha256_source"]

# Save clipboard to a temp file and put a non-link text so no popup interferes.
clip_file = Path(r"C:\Users\mahfud pg\AppData\Local\hermes\profiles\coding-agent\cache\scratch\desktop_verify_clipboard.txt")
ps(f"$t = Get-Clipboard -Raw; if ($null -ne $t) {{ [IO.File]::WriteAllText('{clip_file}', $t, [Text.Encoding]::UTF8) }}")
ps("Set-Clipboard -Value 'vid-downloader-verify'")

before = settings()
u = ctypes.windll.user32
callback_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
process = subprocess.Popen([str(dst)], cwd=str(desktop))
found = []
try:
    deadline = time.monotonic() + 75
    while time.monotonic() < deadline and process.poll() is None:
        @callback_type
        def callback(hwnd, _):
            if not u.IsWindowVisible(hwnd):
                return True
            title = ctypes.create_unicode_buffer(512)
            u.GetWindowTextW(hwnd, title, 512)
            if title.value == "Vid Downloader":
                pid = wintypes.DWORD()
                u.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
                kernel = ctypes.windll.kernel32
                kernel.OpenProcess.restype = wintypes.HANDLE
                kernel.QueryFullProcessImageNameW.argtypes = [
                    wintypes.HANDLE, wintypes.DWORD, wintypes.LPWSTR,
                    ctypes.POINTER(wintypes.DWORD)]
                kernel.CloseHandle.argtypes = [wintypes.HANDLE]
                handle = kernel.OpenProcess(0x1000, False, pid.value)
                path = ctypes.create_unicode_buffer(32768)
                size = wintypes.DWORD(len(path))
                kernel.QueryFullProcessImageNameW(handle, 0, path, ctypes.byref(size))
                kernel.CloseHandle(handle)
                if Path(path.value) == dst:
                    found.append({"title": title.value, "pid": pid.value, "hwnd": hwnd})
                    u.PostMessageW(hwnd, 0x0010, 0, 0)
            return True
        u.EnumWindows(callback, 0)
        if found:
            break
        time.sleep(0.1)
    assert found, "jendela Desktop tidak terdeteksi"
    report["window"] = found
    report["exit_code"] = process.wait(timeout=25)
    assert report["exit_code"] == 0
finally:
    if process.poll() is None:
        subprocess.run(["taskkill.exe", "/PID", str(process.pid), "/T", "/F"], capture_output=True)
    if clip_file.exists():
        ps(f"$t = [IO.File]::ReadAllText('{clip_file}', [Text.Encoding]::UTF8); Set-Clipboard -Value $t")
    else:
        ps("Set-Clipboard -Value ' '")

report["settings_unchanged"] = before == settings()
assert report["settings_unchanged"]

(root / "desktop_v170_verification.json").write_text(
    json.dumps(report, indent=2, ensure_ascii=False), encoding="utf-8")
print(json.dumps(report, indent=2, ensure_ascii=False))
print("DESKTOP COPY VERIFICATION OK")
