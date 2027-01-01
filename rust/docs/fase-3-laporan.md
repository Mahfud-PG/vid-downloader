# Laporan Fase 3 — Playlist

Tanggal: 29 Desember 2026.
Status: selesai dan teruji lewat UIA. Data playlist memakai format v1.7.0.

## Yang sudah ada

- `playlist.rs`: penyimpanan JSON kompatibel v1.7.0 (`{schema:1, playlists:[{id,name,created_at,items:[...]}]}`).
  - Lokasi dev: `%APPDATA%\VidDownloaderRust\playlists.json` (terpisah dari file Python `%APPDATA%\VidDownloader\playlists.json`). Rename/migrasi menyusul di Fase 4.
  - Simpan atomik: tulis `.json.tmp`, salin lama ke `.json.bak`, lalu `rename`.
  - File rusak/format salah dipindahkan ke `playlists.corrupt-<stamp>.json` lalu daftar dianggap kosong.
  - Item `song` (video_id, url, title, channel, duration, added_at) dan `album` (browse_id, title, track_count, added_at). Duplikat dicegah per kind+key.
  - Nama: spasi dirapikan, maksimal 60 karakter, tidak boleh kosong, tidak boleh sama (case-insensitive). ID baru `pl_` + 8 hex.
- Tombol `Tambah ke Playlist` dan `Playlist Saya` berfungsi; Ctrl+Shift+P membuka dialog Tambah ke Playlist.
- Dialog Tambah ke Playlist: daftar playlist "Nama (N item)" (ListItem, selected), label petunjuk, tombol Playlist Baru..., Tambah, Batal; daftar kosong -> hint "Belum ada playlist..."; fokus awal di daftar atau tombol Playlist Baru...; Enter di daftar = Tambah; duplikat dilaporkan sesuai v1.7.0 ("Tidak ada item baru untuk ditambahkan. 1 item dilewati karena sudah ada di ...").
- Dialog Playlist Saya: dua daftar (Daftar playlist / Isi playlist), tombol Putar Ini Saja, Putar Semua, Playlist Baru..., Tutup, Naik, Turun, Hapus Item, Ganti Nama Playlist..., Hapus Playlist; label status ("Nama: N item" / "Playlist ini masih kosong." / pesan aksi).
  - Enter di daftar playlist pindah fokus ke isi playlist; Enter/double-click di item memutar item itu (mpv, label log `playlist:<nama>`).
  - Alt+Up / Alt+Down memindah item dan fokus mengikuti item yang dipindah; status "Dipindah ke posisi X dari Y."
  - Hapus Playlist memunculkan konfirmasi Ya/Tidak (fokus awal di Tidak).
  - Input nama untuk Playlist Baru di picker/manager dan Ganti Nama: modal dengan Edit + Ya/Batal; pesan error nama tampil di dialog sekaligus diucapkan.
- Semua dialog menelan (consume) tombol Tab/panah/Enter/Spasi yang ditanganinya sendiri dan membatalkan arah fokus bawaan egui, sehingga tidak ada lompatan fokus ganda.

## Bukti uji (tools/probe7-playlist.ps1, probe8-playlist.ps1, probe9-playlist.ps1, probe10-misc.ps1)

- Tambah ke Playlist saat belum ada playlist: Enter -> Playlist Baru -> ketik "Lagu Uji" -> Enter -> hint "Playlist Lagu Uji dibuat.", fokus pindah ke "Lagu Uji (0 item)"; Enter -> "1 item ditambahkan ke Lagu Uji." dan file JSON berisi item yang benar (video_id, url, title, channel, duration).
- Tambah item lain -> "1 item ditambahkan ke Lagu Uji."; tambah item yang sama lagi -> "Tidak ada item baru untuk ditambahkan. 1 item dilewati karena sudah ada di Lagu Uji."
- Manager: fokus awal di daftar playlist, status "Lagu Uji: 2 item"; Tab -> isi playlist; Down memindah item; Alt+Up -> "Dipindah ke posisi 1 dari 2." dan urutan di file JSON berubah; Enter memutar URL item yang dipilih (mpv jalan, URL sesuai); Esc menutup dialog dan fokus kembali ke daftar hasil.
- Rename: input terisi nama lama, diganti menjadi "Lagu Baru" -> "Playlist diganti nama menjadi Lagu Baru.", label menjadi "Lagu Baru (2 item)".
- Hapus: konfirmasi "Hapus playlist Baru beserta 0 item di dalamnya?", fokus Tidak, Tab -> Ya, Enter -> "Playlist Baru dihapus."
- Nama duplikat: error "Nama playlist sudah dipakai." tampil dan fokus kembali ke kotak nama; Esc menutup input lalu dialog.
- File rusak: isi file diganti teks acak -> dialog Manager menampilkan "Belum ada playlist..." dan file dipindahkan ke playlists.corrupt-<stamp>.json.
- Menu konteks kini melingkar (buat semua level): Up di item pertama -> item terakhir, Down di item terakhir -> item pertama.

## Belum ada (catatan)

- Entri `album` dari file v1.7.0 tetap tersimpan dan tampil ("Album: judul (N lagu)"), tetapi belum bisa diputar karena belum ada resolusi album (ytmusic/yt-dlp). "Putar Semua" hanya menyertakan entri song; bila hanya ada album -> pesan "Gagal memutar playlist: playlist tidak memiliki lagu yang bisa diputar".
- Seleksi ganda di daftar hasil (Tambah ke Playlist multi-item) belum ada.
- Putar playlist yang sedang berjalan belum memindai/menandai item aktif di dialog manager.
