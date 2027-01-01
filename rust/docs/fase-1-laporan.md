# Laporan Fase 1 — Inti (search, download, clipboard popup, speech, config)

Tanggal: 29 Desember 2026.
Kode: `app/` (crate `vid-rust`, binary `vid-rust.exe`).
Build: `cd app && cargo build` → `app\target\debug\vid-rust.exe`.
Status: inti selesai dan teruji; beberapa item Fase 1 sengaja ditunda (lihat bagian Kekurangan).

## Yang sudah ada

- `identity.rs`: nama dev `Vid Rust (dev)`, registry `HKCU\Software\VidDownloaderRust\Dev`, key lama `HKCU\Software\VidDownloader\App`.
- `config.rs`: migrasi sekali dari registry v1.7.0. Terverifikasi menyalin `format` (Audio (MP3)), `quality` (320kbps), `theme` (Terang), `lang` (id), `search_mode` (single), `audio_device_id/name`; `download_path` custom (`C:/Users/mahfud pg/Music/vid downloader`) dipertahankan; default lama `Downloads\vid downloader` akan dipetakan ke folder dev `Downloads\Vid Rust`.
- `tools.rs`: mencari `yt-dlp.exe`, `ffmpeg.exe`, `nvdaControllerClient64.dll` di: env `VID_RUST_TOOLS_DIR`, `exe/tools/mpv`, `%LOCALAPPDATA%\VidDownloaderRust\tools\mpv`, `app/devtools`, lalu folder tools project lama (fallback dev).
- `speech.rs`: `nvdaController_speakText` via `nvdaControllerClient64.dll`.
- `search.rs`: `yt-dlp -J --flat-playlist ytsearch50:<q>` atau URL langsung. Judul item: `Judul (m:ss)`. URL item selalu https. Playlist: subjudul + indeks.
- `download.rs`: `yt-dlp.exe` dengan argumen setara v1.7.0: MP4 (1080p/720p/480p/Terbaik), MP3 (320K/128K + embed thumbnail), WAV (16-bit 44.1k / 24-bit 48k + rubberband pitch), `--ffmpeg-location`, `--newline --progress`. Progress diparse ke persen dan MB/s, status memakai bahasa aktif. Folder playlist: subfolder judul; nama file `01 - Judul.ext` untuk multi/playlist, `Judul.ext` untuk item tunggal.
- `clipboard.rs`: deteksi tautan YouTube/TikTok/Instagram setara `detect_clipboard_link` (unit test lulus).
- `main.rs`: jendela utama 980x700 (min 780x560) mengikuti layout v1.7.0: judul, hint sesuai mode, kotak cari + tombol Cari / Tampilkan, daftar hasil (satu Tab stop, peran List + ListItem, panah atas/bawah, Enter), status, progress bar, tombol Putar, Unduh, Tambah ke Playlist, Playlist Saya. Modal popup tautan clipboard (judul `Tautan Terdeteksi - <Platform>`, tombol Putar/Unduh/Tutup, fokus awal Putar, Tab berputar, Esc menutup, Unduh menjalankan unduhan, Putar sementara memberi tahu pemutar menyusul).
- Fokus & Tab terverifikasi lewat UIA: fokus awal di kotak cari; Tab: Cari → daftar → Putar → Unduh → Tambah ke Playlist → Playlist Saya; tombol nonaktif dilewati (tanpa hasil: Cari → Unduh → Playlist Saya); panah bawah dari kotak cari pindah ke daftar; setelah unduhan fokus kembali ke kotak cari.

## Bukti uji

- `cargo test`: 4 lulus (deteksi tautan YouTube/TikTok/Instagram, penolakan teks biasa, parser progres).
- Uji UIA pencarian (`tools/fase1-search-test.ps1`): 50 hasil untuk "lagu anak", status "Ditemukan 50 hasil.", fokus pindah ke item pertama.
- Uji UIA unduhan (`tools/fase1-download-test.ps1`): MP3 320kbps + thumbnail berhasil dibuat di folder unduhan, status "Semua unduhan di antrean telah selesai dan berhasil disimpan!", fokus kembali ke kotak cari.
- Uji UIA popup clipboard (`tools/fase1-clipboard-test.ps1`): tautan YouTube memunculkan popup, fokus awal Putar, Tab Putar→Unduh→Tutup→Putar, Shift+Tab balik, Esc menutup; Unduh di popup menghasilkan `Me at the zoo.mp3` (966 KB).
- Uji URL di kotak cari: `https://www.youtube.com/watch?v=jNQXAC9IVRw` → 1 hasil "Me at the zoo (0:19)".
- Screenshot via PrintWindow (karena shell `rs-desktop` selalu foreground): layout sesuai, tidak ada kontrol terpotong.

## Temuan penting

1. YouTube saat ini menolak client `android`/`web` paksa (hanya mengembalikan storyboard), sehingga argumen `--extractor-args youtube:player_client=android,web` membuat unduhan gagal dengan "Requested format is not available". v1.7.0 yang memaksa argumen itu akan gagal mengunduh saat ini. Perbaikan di Rust: tidak memaksa client (pakai pilihan default yt-dlp) dan memakai yt-dlp 2026.12.12 (devtools). Pencarian `ytsearch50` tetap jalan dengan client lama maupun baru.
2. eframe/egui 0.38: Tab diproses di awal pass; setelah `request_focus` manual, panggil `move_focus(FocusDirection::None)` agar fokus tidak bergeser lagi ke widget setelah target.
3. `yt-dlp` CLI butuh `ffmpeg-location` berupa path file yang ada; ffmpeg diambil dari imageio-ffmpeg (`%APPDATA%\Python\Python*\site-packages\imageio_ffmpeg\binaries\ffmpeg*.exe`).
4. Screenshot layar penuh menangkap shell `rs-desktop`, bukan aplikasi; gunakan `PrintWindow` (tools/screenshot.ps1).

## Kekurangan / belum dikerjakan (di luar Fase 1 atau menyusul)

- Pemutar mpv (Fase 2): tombol Putar, Enter di daftar, dan tombol Putar di popup baru mengumumkan "Pemutar akan hadir di tahap berikutnya."
- Playlist (Fase 3): tombol Tambah ke Playlist dan Playlist Saya baru mengumumkan "Fitur playlist akan hadir di tahap berikutnya."
- Menu konteks klik kanan (Opsi Pemutaran, Salin Link, Mode Pencarian, Pengaturan, Format, Kualitas, Transpose, Info), teks Bantuan, Tentang, Donasi, dialog pengaturan, pilih folder: belum ada (Fase 2/4).
- Mode album memakai pencarian yt-dlp biasa; padanan ytmusicapi untuk album dan urutan track belum ada.
- Antrean unduhan (v1.7.0 mendukung banyak tugas berurutan); saat ini satu unduhan dalam satu waktu.
- Daftar hasil: seleksi ganda (Ctrl/Shift) belum; daftar kosong belum bisa difokus (Tab melewatinya).
- Verifikasi integritas hasil unduhan dan pembersihan gambar sampul album belum.
- Updater, rename-diri, pemberitahuan v2, installer (Fase 4).

## Catatan dev

- Jalankan dev build: `app\target\debug\vid-rust.exe`. Aplikasi memakai registry dev terpisah, tidak menyentuh setelan v1.7.0.
- Tool dev: `app\devtools\yt-dlp.exe` (2026.12.12) + `nvdaControllerClient64.dll`; ffmpeg dari imageio-ffmpeg Python 3.15.
- Uji UIA: `app\tools\*.ps1` (`dump-uia.ps1`, `fase1-search-test.ps1`, `fase1-download-test.ps1`, `fase1-clipboard-test.ps1`, `probe-arrowdown.ps1`, `screenshot.ps1`).
