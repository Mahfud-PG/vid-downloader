# Packaging Spike — Exe Tunggal dengan Tools Terbundel

Tanggal: 30 Desember 2026.

## Hasil

- `target/release/vid-rust.exe`: **119.467.520 B (113,9 MiB)**, satu file, tanpa folder
  tools di sekitarnya.
- Tools terkompresi di dalam exe (zlib level 6): mpv.exe 46,4 MB, ffmpeg.exe 38,1 MB,
  yt-dlp.exe 22,4 MB, d3dcompiler_43.dll 1,9 MB, transpose.lua + NVDA DLL 0,1 MB;
  data mentah 243,5 MB.
- Ekstraksi sekali ke `%LOCALAPPDATA%\VidDownloaderRust\tools\mpv\` (6 file, 249 MB),
  penanda `%LOCALAPPDATA%\VidDownloaderRust\tools\tools-stamp.txt` berisi hash isi
  (VID_TOOLS_REV).
- Run pertama (folder tools belum ada): jendela sampi siap **±1,43 detik** (ukur SSD
  mesin build). Run kedua: **±0,26 detik**.
- Uji standalone dari folder scratch (bukan folder proyek): cari 50 hasil, pilih 2,
  Putar Pilihan → mpv jalan dari `%LOCALAPPDATA%\VidDownloaderRust\tools\mpv\mpv.exe`
  dengan 2 URL; unduh MP3 128 → `yt-dlp.exe` dari folder ekstraksi, dua file jadi.

## Cara kerja

- `build.rs` (hanya saat `PROFILE=release`): mengambil mpv.exe, d3dcompiler_43.dll dari
  `E:\antigravity\vid downloader\tools\mpv`, yt-dlp.exe/transpose.lua/NVDA DLL dari
  `app/devtools`, ffmpeg dari imageio_ffmpeg; mengompres tiap file ke `OUT_DIR\*.z`
  dengan `flate2` (zlib-rs), lalu mengirim `VID_TOOLS_REV` (hash FNV-1a isi). Path bisa
  di-override lewat `VID_PKG_MPV`, `VID_PKG_FFMPEG`, `VID_PKG_YTDLP`, `VID_PKG_LUA`,
  `VID_PKG_NVDA`, `VID_PKG_D3D`.
- `src/assets.rs` (release): `include_bytes!` blob terkompresi, `ensure_tools()` memeriksa
  stamp + keberadaan file; kalau belum cocok, dekompres ke `<nama>.part` lalu rename,
  terakhir menulis stamp. Dipanggil di `App::new` sebelum `tools::discover()`.
- `tools.rs`: build release hanya mencari tools di `VID_RUST_TOOLS_DIR`, `exe\tools\mpv`,
  dan `%LOCALAPPDATA%\VidDownloaderRust\tools\mpv`. Fallback dev (`devtools`,
  folder Python v1.7.0, imageio ffmpeg di AppData) dikompilasi hanya di mode debug
  (`#[cfg(debug_assertions)]`), jadi exe rilis tidak pernah menyentuh path mesin build.
- Profil rilis: `opt-level="s"`, LTO, `codegen-units=1`, `strip`, `panic="abort"`.

## Batasan yang belum dikerjakan

- Belum ada dialog progres saat ekstraksi pertama (sinkron di `App::new`, ±1,4 dtk di
  mesin ini; di mesin lambat bisa lebih lama). Kegagalan ekstraksi hanya tampil di label
  status; belum ada tombol coba lagi (jalankan ulang exe akan mencoba lagi karena stamp
  belum cocok).
- Belum ada ikon, version info, nama final (`VidDownloader.exe`), dan self-rename.
- Updater, migrasi registry/playlist, pemberitahuan v2, dan uji berdampingan belum masuk.
- Exe rilis diuji dengan registry dev `VidDownloaderRust\Dev`; pengujian memakai
  format MP3 128 dan folder scratch sementara, lalu registry dan clipboard dipulihkan.
