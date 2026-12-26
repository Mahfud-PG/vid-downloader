# Vid Downloader v1.7.0

Rilis ini membawa dua fitur baru: pemilihan output audio dan popup tautan dari clipboard.

## 1. Output Audio

- Pilih perangkat keluaran audio lewat **klik kanan -> Pengaturan -> Output Audio**.
- Satu daftar datar: **Default Windows (Otomatis)** diikuti semua perangkat yang dikenali mpv
  (misalnya `OUT 01-02 (BEHRINGER UMC 1820)`, `Headset (USB Audio)`, speaker internal).
- Pilihan disimpan dan dipulihkan saat aplikasi dibuka atau saat memutar.
- Berpindah perangkat saat lagu sedang diputar berlangsung langsung lewat IPC mpv;
  posisi lagu tidak kembali ke awal.
- Jika perangkat yang dipilih dicabut atau tidak tersedia lagi, aplikasi otomatis
  beralih ke Default Windows dan mengumumkannya lewat NVDA.

## 2. Popup Tautan Clipboard

- Fitur auto-tempel ke kotak pencarian **diganti** dengan popup. Kotak pencarian tidak lagi diisi otomatis.
- Hanya URL persis (tanpa teks tambahan) dari **YouTube, TikTok, dan Instagram** yang dikenali.
- Saat kembali ke jendela Vid Downloader, muncul dialog **Tautan Terdeteksi - <Platform>**
  berisi URL dan tiga tombol berurutan: **Putar**, **Unduh**, **Tutup**
  (English: Play, Download, Close).
- Tombol default (`Enter`): **Putar**. `Tab` sekali ke **Unduh**, `Tab` lagi ke **Tutup**. `Esc` menutup popup.
- **Unduh** memakai format, kualitas, dan transpose nada yang sedang aktif.
- **Putar** membuka pemutar mpv seperti tombol Putar biasa.
- Tautan yang sama tidak ditawarkan ulang sampai clipboard berubah.

## Verifikasi

- Unit test: `test_v170_features.py` (27 test), plus seluruh test lama tetap lulus.
- IPC mpv nyata: `set_property audio-device` sukses saat playback berjalan; posisi tetap berjalan.
- Build PyInstaller 1.7.0 dan verifikasi exe di Desktop.
