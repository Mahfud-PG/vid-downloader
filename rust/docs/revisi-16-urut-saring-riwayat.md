# Revisi 16 — Urutkan/Saring Hasil dan Riwayat Putar

Tanggal: 1 Januari 2027. Dua fitur baru, belum dirilis.

## 1. Urutkan & saring hasil pencarian

- Menu utama (tombol Aplikasi / klik kanan pada daftar) punya entri baru
  **"Urutkan / Saring"** (muncul kalau daftar hasil tidak kosong).
- Pilihan **Urutkan**: Relevansi (bawaan), Terbaru, Terlama, Durasi terpendek,
  Durasi terpanjang.
- Pilihan **Waktu unggah**: Semua waktu (bawaan), Seminggu terakhir,
  Sebulan terakhir, Setahun terakhir. Tidak ada "lebih dari setahun" — yang
  lama tetap lewat "Semua waktu".
- Data umur diambil dari teks umur yang sudah ada ("1 jam lalu", "2 minggu
  lalu", ...) lalu diubah ke perkiraan detik (`search::age_seconds`): batas
  minggu 7 hari, bulan 30 hari, tahun 365 hari. Video tanpa teks umur tidak
  ikut saat filter aktif, tetapi tetap tampil di "Semua waktu".
- Semua pengurutan/penyaringan dilakukan di sisi aplikasi dari `all_results`
  (tidak ada request jaringan tambahan).
- Setiap pencarian baru (dan pembukaan album) mengembalikan urutan & filter ke
  bawaan: Relevansi + Semua waktu.
- Status/NVDA: "Diurutkan: Terbaru, 50 hasil." / "Disaring: Seminggu terakhir,
  3 hasil." (Inggris: "Sorted: ...", "Filtered: ...").
- Fokus pindah ke baris pertama yang tersisa.

Verifikasi live (debug, kueri "nadia omara khw", 50 hasil):
- Saring "Seminggu terakhir" -> 3 hasil (1 jam, 5 jam, 8 jam lalu), status
  "Filtered: Last week, 3 results."
- Urutkan "Terbaru" -> status "Sorted: Newest, 3 results."
- Kembali "Semua waktu" -> 50 hasil lagi, tetap terurut Terbaru.

## 2. Riwayat putar

- File lokal: `%APPDATA%\Vid-Access\history.json` (`{schema:1, entries:[...]}`),
  tidak dikirim ke mana-mana. Maksimum 200 entri; item yang sama diputar lagi
  naik ke posisi teratas (tanpa duplikat; kunci kind+url).
- Yang dicatat: video/lagu yang diputar (dari daftar hasil, Putar Audio Saja,
  multi-pilihan, item dari playlist), album sebagai **satu entri**
  ("album" dengan URL playlist), dan tautan yang diputar dari popup clipboard
  (judul sementara = URL karena judul belum diambil).
- Setiap entri: kind (song/album), judul, URL, kanal, durasi, waktu putar
  (detik Unix).
- Menu utama punya entri **"Riwayat"** -> dialog "Riwayat":
  - Daftar bernomor: `1. Judul (durasi) • 2 jam lalu` (terbaru di atas).
  - Kosong: "Belum ada riwayat."
  - Tombol: Putar, Hapus, Bersihkan riwayat, Tutup.
  - Enter (di daftar atau tombol Putar) memutar ulang item; lagu langsung
    diputar, album memuat ulang album lalu memutar. Item yang diputar ulang
    naik ke atas.
  - Delete menghapus satu entri terpilih (status "Entri riwayat dihapus.").
  - "Bersihkan riwayat" membuka konfirmasi "Hapus semua riwayat?" (Ya/Tidak);
    setelah Ya daftar kosong, status "Riwayat dibersihkan.".
  - Esc menutup dialog dan mengembalikan fokus ke daftar hasil.
  - Navigasi keyboard: panah atas/bawah di daftar, Tab/Shift+Tab antar kontrol,
    Enter/Spasi mengaktifkan kontrol.

Verifikasi live (debug):
- Memutar dua item menghasilkan dua entri di history.json dengan judul, URL,
  kanal, durasi, waktu; urut terbaru dulu.
- Dialog Riwayat menampilkan entri terbaru di atas; Delete menghapus entri
  terpilih (file ikut berkurang); Tab berpindah Putar -> Hapus ->
  Bersihkan riwayat -> Tutup.
- Konfirmasi bersih: fokus awal "Ya", Enter mengosongkan daftar
  ("No history yet.", "History cleared."), file berisi `entries: []`.
- Memutar ulang dari dialog membuka mpv lagi; jumlah entri tetap 1 dan
  `played_at` diperbarui.
- `cargo test`: 14 lulus (termasuk tes baru `age_seconds` dan roundtrip JSON
  riwayat).

## Status build

- `C:\Users\mahfud pg\Desktop\Vid-Access.exe`, 119.663.616 B, 1 Jan 21.08,
  SHA-256 `10a8d76de374c1559deca8c3f71588b262211e7ab72aeaa42b6908b57c179a09`.
- Judul jendela build rilis dicek: `Vid-Access`.
