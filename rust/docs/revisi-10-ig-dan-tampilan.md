# Revisi 10 — Deteksi Link Instagram & Perapian Tampilan

Tanggal: 31 Desember 2026.

## 1. Deteksi link Instagram dari clipboard

Masalah: link Instagram yang disalin tidak memunculkan popup `Tautan Terdeteksi`,
sementara YouTube dan TikTok terdeteksi.

Penyebab: `clipboard.rs` hanya menerima path yang *diawali* `/p/`, `/reel/`,
`/reels/`, `/tv/`, `/stories/`. Bentuk URL web Instagram yang umum
`https://www.instagram.com/<username>/p/<kode>/` (atau `/<username>/reel/...`)
dan tautan share `https://www.instagram.com/share/reel/<kode>/` tidak cocok.

Perbaikan: path dipecah per segmen; segmen pertama boleh berupa jenis konten
atau `share`, atau segmen kedua boleh berupa jenis konten (username-prefixed).
Profil biasa (`/<username>/`, `/<username>/followers/`) tetap ditolak.

Uji:
- Unit test `clipboard::tests::other_platforms` ditambah bentuk username-prefixed,
  share/reel, reels, stories, dengan `?igsh=`; bentuk non-konten tetap ditolak.
- Exe rilis: clipboard berisi `https://www.instagram.com/bacbacbac/p/CxYz123AbC/?igsh=testtracking`
  → UIA menampilkan `Tautan Terdeteksi - Instagram`, URL lengkap, dan tombol
  `Putar`, `Unduh`, `Tutup`.

## 2. Perapian tampilan untuk pengguna awas

- Judul besar `Vid Rust (dev)` di dalam jendela dihapus (judul sudah ada di title bar).
- Empty state: area kosong sekarang berisi kartu `Belum ada hasil` + petunjuk singkat
  (dwibahasa lewat kunci `empty_results_title` / `empty_results_sub`).
- Tema Terang: warna teks noninteraktif dibuat lebih gelap (gray 72), latar/garis
  tombol nonaktif diberi kontras, `disabled_alpha` dinaikkan 0.5 → 0.8, padding tombol
  diperlebar. `apply_theme` dipanggil ulang setiap frame karena eframe mereset gaya
  global ke tema sistem saat startup/fokus berubah.
- Jarak antar-baris tombol dan antar-tombol diperlebar (8 px).
- Catatan: tombol aksi yang memang aktif (Cari, Unduh, Playlist Saya) tetap memakai
  gaya interaktif; yang berubah hanya keterbacaan saat nonaktif.

## Status build

- `cargo test`: 10 lulus.
- Exe rilis Desktop: 31 Des 05.xx, 119.504.384 B (termasuk perbaikan IG + tampilan).
