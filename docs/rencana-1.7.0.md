# Rencana Kerja v1.7.0: Output Audio + Popup Tautan Clipboard

Status: **selesai diimplementasikan di v1.7.0 dan dirilis ke GitHub**.
Tanggal: 12 Desember 2026.

## 1. Pemilihan Output Audio

- Menu: klik kanan -> **Pengaturan -> Output Audio**, satu daftar datar.
  Item pertama **Default Windows (Otomatis)**, lalu semua device dari
  `mpv --audio-device=help` (nama ramah, mis. `OUT 01-02 (BEHRINGER UMC 1820)`).
- Pilihan disimpan di `QSettings` (`audio_device_id`, `audio_device_name`) dan
  dipulihkan saat aplikasi dibuka / saat memutar.
- Pemutaran tetap memakai mpv proses terpisah; mpv dijalankan dengan
  `--input-ipc-server=\\.\pipe\vid-downloader-mpv-<acak>`.
- Saat memilih device ketika mpv sedang jalan: kirim
  `set_property audio-device <id>` lewat IPC tanpa restart, posisi lagu tetap.
- Jika device yang tersimpan sudah tidak ada saat aplikasi dibuka atau saat
  memutar: kembali ke Default Windows dan diumumkan.
- Saat device dicabut (sinyal `QMediaDevices.audioOutputsChanged`): refresh daftar
  mpv; kalau device terpilih hilang, kirim `audio-device=auto`, reset pilihan ke
  Default Windows, status label + `speak()` NVDA.
- `CustomPlayerDialog` (pemutar cadangan QMediaPlayer) memakai device yang sama
  berdasarkan deskripsi device.

## 2. Popup Tautan Clipboard

- Mengganti auto-tempel ke kotak pencarian. Kotak edit tidak pernah diisi otomatis.
- Hanya URL persis (tanpa teks lain) dari 3 platform:
  YouTube (video/Shorts/live/embed/playlist), TikTok (termasuk vm/vt/m),
  Instagram (/p/, /reel/, /reels/, /tv/, /stories/).
- Pemicu: jendela Vid Downloader aktif kembali atau baru dibuka; clipboard dicek.
- Popup: judul `Tautan Terdeteksi - <Platform>`, menampilkan URL, tombol
  **Unduh**, **Putar**, **Tutup**. Default fokus/Enter: **Putar**. `Esc` menutup.
- Unduh memakai format/kualitas/pitch yang sedang aktif, lewat antrean yang sama.
- Putar memanggil pemutar mpv yang sama.
- Link yang sama tidak ditawarkan ulang sampai clipboard berubah.

## Verifikasi

- Unit test: deteksi URL (3 platform + negatif), dialog popup pilihan,
  antrean unduh dari popup, menu output audio, set/pulihkan device,
  fallback saat device hilang, fallback saat launch.
- Test IPC mpv nyata: ganti `audio-device` saat proses mpv berjalan.
- Build PyInstaller 1.7.0, jalankan exe baru, verifikasi jendela + popup nyata,
  lalu salin ke Desktop dengan cadangan dan SHA-256 sama.

## Riwayat perubahan

- 1.7.0: dua fitur di atas (Output Audio + Popup Tautan Clipboard).
