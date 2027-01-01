# Revisi 6 — Diagnosa "Album Pertama Hilang" (Muse 2018 vs 2001)

Tanggal: 30 Desember 2026.

## Fakta

- Album yang dilaporkan: Muse 2018 (`Simulation Theory (Super Deluxe)`) dan Muse
  2001 (`Origin of Symmetry`). Judul keduanya berbeda, jadi bukan tabrakan nama folder
  seperti kasus revisi 5.
- Uji alur dua album (pilih dua album di mode Album → Unduh) dengan yt-dlp palsu:
  aplikasi membuat dua folder terpisah dan keduanya tetap ada. Kode Rust tidak punya
  jalur yang menghapus folder berisi file (hanya `remove_file` untuk gambar/fragmen
  dan `remove_dir` bila folder kosong).
- Uji nyata `Simulation Theory (Super Deluxe)` di mesin ini gagal di tengah unduhan
  (13 dari 21 lagu) dengan pesan "proses gagal". Penyebabnya dari YouTube: beberapa
  ekstraksi mengembalikan `ERROR: [youtube] ... Sign in to confirm you're not a bot`
  (blokir sementara karena pengujian beruntun). `Origin of Symmetry` juga gagal penuh
  saat diuji (0 file).
- Skenario yang menghasilkan gejala persis seperti laporan: bila album pertama **gagal
  total** (tidak ada file media final; hanya thumbnail/fragmen sementara), cleanup
  menghapus sisa gambar/fragmen, folder kosong dihapus, lalu album kedua berjalan dan
  berhasil. Hasil akhir: hanya folder album kedua yang terlihat; album pertama
  "seperti ditimpa". Ini terbukti dengan yt-dlp palsu yang mencetak ERROR + menulis
  satu `.webp` untuk Simulation Theory: folder Simulation Theory hilang, folder Origin
  of Symmetry berisi 2 file, popup `Unduhan Gagal — Selesai: 1 berhasil, 1 gagal.
  Simulation Theory (Super Deluxe): ERROR: ...`.

## Perbaikan alat diagnosa

- `%TEMP%\VidDownloader_download.log` (append, dengan cap waktu): mencatat setiap job —
  judul, URL, `is_album`, `album_key`, folder yang dipilih, template, format/kualitas/
  pitch, hasil tiap percobaan (exit, `new_media`, `already`, `no_error`, error), dan
  kegagalan akhir.
- Pesan error kini juga mengambil baris `ERROR` dari stdout yt-dlp, bukan hanya stderr.
  Sebelumnya error yang hanya tercetak di stdout (umum saat `--ignore-errors` + bot wall)
  membuat pesan menjadi "proses gagal"; sekarang alasan sebenarnya tampil.

## Catatan

- Perilaku folder kosong saat gagal total tidak diubah (tetap dibersihkan).
- Pengujian unduhan nyata di mesin ini sedang terkena blokir bot YouTube
  (`Sign in to confirm you're not a bot`) akibat pengujian beruntun; bukan bug aplikasi.
