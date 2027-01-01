# Revisi 14 — Pengumuman Hapus-Teks + Waktu Unggah Relatif

Tanggal: 1 Januari 2027.

## 1. Pengumuman saat teks lama terhapus otomatis

Saat mode ganti aktif (setelah pengguna menyentuh daftar hasil: scroll, klik
baris, atau navigasi panah/Home/End), huruf pertama yang diketik menghapus
kueri lama. Sekarang kejadian itu diberitahukan: status diumumkan lewat NVDA
(`say_status`) dan tampil di baris status:

- id: "Teks sebelumnya dihapus"
- en: "Previous text cleared"

Kunci i18n baru: `previous_text_cleared`. Setelah pengumuman, huruf itu masuk
ke kotak kosong dan huruf berikutnya menyambung seperti biasa. Pengumuman
tidak muncul saat teks tidak dikosongkan (tombol kursor/Backspace, atau
mengetik lanjutan tanpa menyentuh hasil).

Verifikasi live: setelah scroll hasil lalu klik kotak dan ketik "d":
nilai kotak `d`, baris status memuat "Teks sebelumnya dihapus".

## 2. Waktu unggah relatif di daftar hasil

Tiap baris hasil pencarian video sekarang menampilkan umur unggahan setelah
durasi, mis.

`PEMULA - KHW PART 413 - LAMPUNG (31:04) • 1 jam lalu`

Cara kerja:
- yt-dlp flat search tidak membawa tanggal unggah, jadi `search.rs` menjalankan
  satu request paralel ke halaman pencarian YouTube (`curl.exe`, `hl=id&gl=ID`)
  bersamaan dengan yt-dlp (tidak menambah waktu tunggu berarti).
- `fetch_published()` mengambil JSON `ytInitialData` dari halaman itu, membaca
  `videoRenderer.publishedTimeText.simpleText` per video ID. Gagal parse /
  gagal jaringan → map kosong, daftar tetap tampil tanpa waktu unggah.
- `expand_published()` memperpanjang singkatan YouTube: h→jam, mnt→menit,
  dtk→detik, mgg→minggu, bln→bulan, thn→tahun ("2 bln lalu" → "2 bulan lalu").
- Teks ditempel ke `SearchItem.display` (ikut dibaca NVDA sebagai nama baris).
  Hasil album (YT Music) dan entri playlist tidak punya waktu unggah relatif;
  field `SearchItem.published` tidak dipakai dan sudah dihapus lagi.

Verifikasi live (probe UIA, kueri "nadia omara khw"):
- `PEMULA - KHW PART 413 - LAMPUNG (31:04) • 1 jam lalu`
- `NASI GORENG - KHW PART 412 (31:43) • 5 jam lalu`
- `AYUK TIN - KHW PART 411 - BANGKA BELITUNG (29:56) • 8 jam lalu`
- `KETAHUAN - KHW PART 206 (24:25) • 2 tahun lalu`

## Status build

- `cargo test`: 12 lulus (termasuk tes `published_units_are_expanded`).
- Exe rilis Desktop: 1 Jan 19.28, 119.518.720 B,
  SHA-256 `ebade36db6f5e152e89558a9db2fc87c44f4f5cbf58aac2d03ea3c0c5b1311c1`.
