# Revisi 9 — Integritas Unduhan, Perapian Dwibahasa, Audit Nama Aksesibel

Tanggal: 30 Desember 2026.

## 1. Pengecekan integritas hasil unduhan

- Setelah yt-dlp sukses dan ada file media baru, setiap file baru divalidasi dengan
  ffmpeg bawaan: `ffmpeg -v error -xerror -nostdin -i <file> -map 0 -c copy -f null -`.
  Container/stream harus bisa di-demux; file korup/terpotong membuat ffmpeg keluar
  non-zero.
- Jika validasi gagal: file rusak dihapus, error dicatat di log
  (`INTEGRITY FAIL ... file=...`), lalu percobaan ulang yt-dlp berjalan (karena file
  rusak sudah dihapus, yt-dlp mengunduh ulang, bukan menganggap "already downloaded").
- Error yang tampil: `file media tidak valid atau tidak utuh: <nama>` /
  `media file is invalid or incomplete: <nama>`.
- Unduh ulang file lama yang sudah ada (`already_downloaded` tanpa file baru) tidak
  divalidasi ulang—hanya file hasil unduhan baru pada percobaan itu.
- Uji: unit test `verify_rejects_corrupt_media` (gagal untuk file `.mp3` palsu, lulus
  untuk file valid yang dibuat ffmpeg), plus unduhan nyata video 5 detik `N1ijRYnqVGc`
  MP3 128kbps lewat exe rilis: popup `Unduhan Selesai`, file 337.159 B, log
  `attempt=0 OK ... new_media=true`.

## 2. Perapian dwibahasa

- String aplikasi yang masih hardcode Indonesia dipindah ke helper i18n dwibahasa:
  `mpv.exe tidak ditemukan`, `Gagal menjalankan MPV: ...`, `album tidak memiliki ID`,
  `folder gagal dibuat`, `proses gagal`, `yt-dlp gagal dijalankan`, ditambah pesan
  integritas baru.
- Detail error teknis internal (yang bukan teks UI utama) diseragamkan ke bahasa
  Inggris teknis agar mode Inggris tidak menampilkan kata Indonesia: modul ekstraksi
  tools (assets), `ytmusic`, `search` (`album has no playable songs`, `empty query`),
  `playlist` (`corrupt file moved aside`), `ytproc`.
- Kunci baru: `search_box_label` (`Kotak pencarian`/`Search box`),
  `download_progress_label` (`Progres unduhan`/`Download progress`).
- Uji mode `en` lewat exe rilis (registry dev sementara): layar error setup
  `Preparing components | Could not prepare the components: could not write mpv.exe:
  Access is denied. (os error 5) | Retry | Quit`; setelah Retry jendela utama
  berbahasa Inggris penuh: `Enter a Video/Song Title or Link, then press Enter ...`,
  `Search / View`, `Play`, `Download Audio (MP3) - 128kbps`, `Add to Playlist`,
  `My Playlists`, status `Components are ready.`

## 3. Audit nama aksesibel (UIA/AccessKit)

- Ditemukan dan diperbaiki: kotak pencarian sebelumnya punya Name kosong di UIA (hanya
  HelpText placeholder). Sekarang Name = `Kotak pencarian` (id) / `Search box` (en),
  HelpText tetap placeholder.
- Input nama playlist (`playlist_name_label`) dan ProgressBar (dialog setup memakai
  nama judul setup; progress unduhan memakai `Progres unduhan`/`Download progress`)
  sekarang punya nama aksesibel.
- Bukti UIA: `EDIT name='Kotak pencarian' help='Tempel link atau ketik judul lagu,
  album, atau artis...'`; mode en `Edit:Search box`; dialog setup
  `Text:Preparing components ... Button:Retry Button:Quit`.
- Catatan: sapuan NVDA manual penuh untuk semua dialog (playlist manager, picker,
  input, konfirmasi, popup tautan, info) belum dilakukan; yang diverifikasi di sini
  adalah pohon UIA jendela utama, pencarian, dan dialog setup.

## Status build

- `cargo test`: 10 lulus, 0 gagal.
- Exe rilis Desktop: 30 Des 23.44, 119.500.288 B (sudah termasuk ketiga perubahan ini).
