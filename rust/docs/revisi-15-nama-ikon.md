# Revisi 15 — Nama "Vid-Access" dan Ikon

Tanggal: 1 Januari 2027. Nama final sudah diputuskan pengguna: **Vid-Access**
(dengan tanda hubung). Belum dirilis.

## 1. Identitas baru (`src/identity.rs`)

| Hal | Sebelumnya (dev) | Sekarang |
|---|---|---|
| Display / judul jendela | `Vid Rust (dev)` | `Vid-Access` |
| Nama exe | `vid-rust.exe` | `Vid-Access.exe` |
| Registry setelan | `HKCU\Software\VidDownloaderRust\Dev` | `HKCU\Software\VidAccess\App` |
| Data (%APPDATA%) | `%APPDATA%\VidDownloaderRust` | `%APPDATA%\Vid-Access` |
| Tools (%LOCALAPPDATA%) | `%LOCALAPPDATA%\VidDownloaderRust\tools\mpv` | `%LOCALAPPDATA%\Vid-Access\tools\mpv` |
| Folder unduhan default | `Downloads\Vid Rust` | `Downloads\Vid-Access` |

Versi masih `2.0.0-dev`; updater tetap mati (belum rilis).

## 2. Migrasi data otomatis (sekali, saat pertama jalan)

- Setelan: `config.rs` membaca kunci baru; kalau belum ada, menyalin dari kunci
  dev lama (`VidDownloaderRust\Dev`), kalau tidak ada juga dari v1.7.0
  (`VidDownloader\App`). `download_path` kustom dipertahankan; kalau masih
  menunjuk default lama (`Downloads\Vid Rust` / `Downloads\vid downloader`,
  case-insensitive, garis miring dinormalkan) diganti ke default baru.
- Playlist: `playlist.rs` menyalin `playlists.json` dari `%APPDATA%\VidDownloaderRust`
  (atau `%APPDATA%\VidDownloader`) bila file di folder baru belum ada.
- Data lama tidak dihapus. Tools diekstrak ulang ke folder baru (setup singkat
  saat pertama jalan; folder tools lama tetap ada).

## 3. Ikon

- `assets/icon.ico` (7 ukuran, 16 micro pixel-hint) disematkan ke exe lewat
  `embed-resource` di `build.rs` (`assets/app.rc`, icon resource #1).
- `assets/icon-256.png` didekode (crate `png`) dan dipasang ke jendela/taskbar
  lewat `ViewportBuilder::with_icon` di `main.rs`.
- Sumber desain + skrip tetap di `design/icon/`.

## Verifikasi live

- Judul jendela build debug dan release: `Vid-Access`.
- Ikon exe (ExtractAssociatedIcon): ubin gradasi biru→sian, segitiga play putih +
  panah bawah (bukan ikon default Windows); `WM_GETICON` jendela mengembalikan
  handle non-null (ikon jendela terpasang).
- Registry baru berisi setelan hasil salinan (format Audio MP3, quality 320kbps,
  theme Terang, lang, search_mode, download_path `C:\Users\mahfud pg\Music\vid downloader`
  yang kustom tetap dipertahankan, `migrated=1`).
- `%APPDATA%\Vid-Access\playlists.json` identik dengan berkas dev lama
  (SHA-256 `C74E31127F76E0147F98C96604E20FD07E04DA0ABBC9C4A3B1533E27A43D5ED2`).
- Build release pertama jalan mengekstrak tools ke
  `%LOCALAPPDATA%\Vid-Access\tools\mpv` (mpv, ffmpeg, yt-dlp, transpose.lua,
  nvdaControllerClient64.dll, d3dcompiler_43.dll) dan jendela utama tampil normal.
- `cargo test`: 12 lulus.

## Status build

- `C:\Users\mahfud pg\Desktop\Vid-Access.exe` (pengganti `vid-rust.exe`),
  119.603.200 B, 1 Jan 20.02,
  SHA-256 `46123413b291cd4198e68224867c9fc023d0d53987addaeee331d17fd1c00804`.
