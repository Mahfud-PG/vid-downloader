# Vid-Access (Rust)

Rewrite Vid Downloader (Python/PyQt6, v1.7.0) ke Rust, fitur dikloning penuh, pengguna lama dapat lewat auto-update biasa.

- Nama final: **Vid-Access** (diputuskan 1 Januari 2027).
- Project lama (cadangan, tidak disentuh): `E:\antigravity\vid downloader`
- Rencana + checklist parity: `docs/rencana-2.0.0.md`
- Laporan revisi: `docs/revisi-*.md` (terbaru: revisi-17)
- Catatan rilis 2.0.0: `RELEASE_NOTES_2.0.0.md`

## Prinsip singkat

- Mesin tetap: `mpv.exe` + `transpose.lua` + `nvdaControllerClient64.dll`, `yt-dlp.exe`, `ffmpeg.exe`.
- Rilis `v2.0.0` sudah terbit di repo `Mahfud-PG/vid-downloader` (satu asset `.exe` bernama `VidDownloader.exe`, SHA-256 `26ae82c9…`).
- Identitas (nama, registry, folder) ada di satu modul konstanta: `src/identity.rs`.
- Build saat ini di Desktop: `Vid-Access.exe`; registry `HKCU\Software\VidAccess\App`;
  data `%APPDATA%\Vid-Access`; tools `%LOCALAPPDATA%\Vid-Access\tools\mpv`;
  folder unduhan default `Downloads\Vid-Access`; updater aktif (GitHub API + fallback web) dan rename-diri ke `Vid-Access.exe` berjalan di build rilis.
- Ikon: `assets/icon.ico` (resource exe lewat `build.rs`) dan `assets/icon-256.png`
  (ikon jendela/taskbar); sumber desain di `design/icon/`.
