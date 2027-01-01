# Revisi 4 — Antrean Unduhan & Seleksi Banyak Item

Tanggal: 30 Desember 2026.

## 1. Seleksi banyak item di daftar hasil (setara Qt ExtendedSelection)

- Model: `selected` tetap menjadi kursor baris (fokus keyboard/anchor); himpunan `checked`
  (`BTreeSet<usize>`) adalah pilihan yang dipakai tombol dan menu.
- Perilaku:
  - Klik biasa / panah biasa / Enter: pilih satu baris saja. `anchor` = baris itu.
  - Shift+klik / Shift+Panah: pilih rentang `anchor..=baris` (inklusif).
  - Ctrl+klik / Ctrl+Spasi: tambah/hapus baris dari pilihan; kursor pindah ke baris itu.
  - Ctrl+Panah: pindah kursor tanpa mengubah pilihan.
  - Ctrl+A saat fokus di daftar: pilih semua. Saat fokus di kotak cari, Ctrl+A tetap milik TextEdit.
  - Klik kanan baris yang belum terpilih: pilihan diganti baris itu (seperti
    `select_item_at` v1.7.0); klik kanan pada salah satu baris terpilih mempertahankan
    pilihan banyak.
  - Double-klik: pilihan menciut ke baris yang diklik lalu aktivasi (album memuat daftar
    lagu, lagu memutar pilihan).
  - Enter pada lagu: memutar seluruh pilihan (itemActivated v1.7.0 memanggil
    `play_selected_items`); Enter pada album memuat daftar lagu album.
- ListItem AccessKit memakai `node.set_selected` untuk setiap baris terpilih sehingga UIA
  `SelectionItemPattern.IsSelected` dan NVDA mengumumkan status terpilih.

## 2. Aksi atas banyak pilihan

- Tombol Putar berubah menjadi `Putar Pilihan` / `Play Selection` saat pilihan >1; memutar
  semua URL terpilih sesuai urutan daftar (mpv menerima semuanya; judul jendela `(i/n)`).
- Tombol Unduh mengunduh semua item terpilih dalam satu tugas (file bernomor
  `01 - Judul.ext`, `02 - Judul.ext`; album tetap memakai folder album).
- Tambah ke Playlist menambahkan semua item terpilih yang valid; status menyebut jumlah
  ditambah dan jumlah duplikat, mis. `2 item ditambahkan ke slank.`
- Salin Link menyalin semua URL terpilih dipisah baris baru (`\n`).
- Menu Putar Video / Putar Audio Saja memakai seluruh pilihan.

## 3. Antrean unduhan (`download.rs`)

- `download::Queue` persisten (thread worker sejak task pertama). Satu klik tombol =
  satu `DownloadTask` berisi daftar `DownloadJob` + snapshot format, kualitas, pitch,
  folder, dan bahasa saat klik.
- Tombol Unduh tetap aktif saat mengunduh. Klik berikutnya masuk antrean dan status
  mengumumkan `Ditambahkan ke antrean unduhan (Total: N tugas)`.
- Worker menjalankan tugas berurutan; `DownloadEvent::Done` baru dikirim saat antrean
  habis, lalu popup `Unduhan Selesai`/`Unduhan Gagal` memuat ringkasan:
  semua sukses → `Semua unduhan di antrean telah selesai dan berhasil disimpan!`;
  ada gagal → `Selesai: X berhasil, Y gagal. judul: error; ...` (maks. 3 detail).
- Satu item gagal tidak lagi menghentikan item/tugas berikutnya.
- Deteksi hasil: sebelum tiap job, daftar file media berekstensi format dipotret (`before`).
  Job dianggap sukses bila yt-dlp exit 0, stderr tanpa `ERROR:`, dan ada file media BARU,
  atau yt-dlp melaporkan `has already been downloaded` (unduh ulang file yang sudah ada
  tetap dihitung sukses). Ini mencegah file lama di folder yang sama menutupi kegagalan
  item berikutnya.
- Progress bar tugas banyak memakai prefiks `[i/n]` untuk job ke-i dari n dalam satu tugas.

## 4. Bukti uji (tools/probe15..20)

- probe15-multiselect.ps1: Shift+Panah (0..2), Ctrl+Panah (kursor pindah, pilihan tetap),
  Ctrl+A (50/50), panah biasa (pilih satu), Shift+Panah dari baris lain (rentang baru).
  Tombol Putar berubah `Putar Pilihan`; `SelectionItemPattern.IsSelected` membaca persis
  baris yang terpilih.
- probe16-queue.ps1: unduh 1 item (MP3 128), klik Unduh lagi saat berjalan →
  status `Ditambahkan ke antrean unduhan (Total: 1 tugas)`, popup `Unduhan Selesai`,
  file `...mp3` 337.159 B; unduh ulang file yang sama tetap sukses (already downloaded).
- probe17-multiitem.ps1: pilih 2 hasil → Putar Pilihan menjalankan mpv dengan 2 URL
  (`Putar Video (1/2)`); Unduh menghasilkan
  `01 - 5 Second Video: Watch the Milky Way Rise.mp3` (854.547 B) dan
  `02 - Funniest 5 Second Video Ever!.mp3` (81.105 B).
- probe18-multiselect-ops.ps1: Ctrl+Spasi men-toggle baris; Ctrl+Shift+P → Enter pada
  playlist `slank` menambah 2 item, status `2 item ditambahkan ke slank.`
  (playlists.json: 4 → 6 item; file dev dikembalikan dari cadangan setelah uji).
- probe19-mouse-multi.ps1: klik biasa, Ctrl+klik tambah, Shift+klik rentang, Ctrl+klik hapus.
- probe20-copylink-multi.ps1: Shift+F10 → Salin Link menyalin 2 URL dipisah baris baru.
- Konfigurasi dev (format Audio (MP3) 128kbps, folder scratch) dan clipboard dipulihkan
  setelah pengujian.

## 5. Catatan

- Teks progress bar tidak terbaca lewat UIA (nama ProgressBar kosong); perilaku progress
  bar tidak diubah. Bukti keberhasilan unduhan diambil dari popup, status, dan file hasil.
- Batas butir: daftar hasil hanya satu perhentian Tab; pilihan banyak diumumkan per baris
  oleh NVDA melalui status `selected` (tidak ada pengumuman jumlah otomatis).
