# Revisi 13 — Judul asli Indonesia, Kotak Cari Ganti-Teks, Home/End

Tanggal: 1 Januari 2027.

## 1. Judul konten kembali ke bahasa asli (Indonesia)

Masalah: di daftar hasil, judul video Indonesia tampil dalam bahasa Inggris
(auto-translate YouTube), mis. "BEGINNERS - KHW PART 413 - LAMPUNG" untuk
"PEMULA - KHW PART 413 - LAMPUNG". Penyebab: yt-dlp memanggil YouTube dengan
`hl=en` bawaan.

Perbaikan:
- `search.rs::run_ytdlp_json` dan `download.rs::base_args` menambahkan
  `--extractor-args "youtube:lang=id"`.
- Efek samping extractor arg ini: durasi di entri flat (hasil pencarian dan
  playlist) dikirim YouTube sebagai menit-desimal ("31.04" = 31 menit 4 detik)
  dan `None` untuk video > 1 jam. Ditambahkan `entry_duration()` yang
  mengonversi nilai < 100 kembali ke detik (31.04 → 1864 dtk, 37.2 → 2240 dtk).
- `ytmusic.rs` memang sudah `hl=id`.

Verifikasi live (probe UIA pada build debug, kueri "nadia omara khw"):
- Item pertama: `PEMULA - KHW PART 413 - LAMPUNG (31:04)` (sebelumnya
  "BEGINNERS - ... (0:31)" setelah extractor arg tanpa konversi durasi).
- Uji yt-dlp langsung: video `BrHOwacRzw4` → judul "PEMULA - KHW PART 413 -
  LAMPUNG", durasi 1863 dtk; video `p1iewqzb6a8` → "DASTER UNGU - KHW PART
  194", durasi 1430 dtk (23:50) dan nama file unduhan mengikuti judul itu.
- Test unit `search::duration_tests::localized_flat_durations_are_minutes`.

## 2. Kotak cari: satu huruf pertama mengganti kueri lama

Perilaku baru: setelah pengguna masuk ke daftar hasil (scroll roda mouse,
klik baris, atau panah/Home/End), mengetik di kotak cari akan mengganti seluruh
teks lama dengan huruf pertama yang diketik; huruf berikutnya menyambung
normal, jadi "denicaknan" lalu " wani gelute" tetap utuh. Tombol kursor /
Backspace / Delete / Tab / Enter / Esc di dalam kotak membatalkan mode ganti.
Kalau pengguna langsung mengetik lagi tanpa menyentuh hasil (mis. baru Enter
lalu menambah kata), teks lama tidak dihapus.

Implementasi: field `App.search_replace_armed` (di-set saat interaksi dengan
daftar: `list_interacted`), dicek sebelum `TextEdit` digambar (`Event::Text`
→ `query.clear()`), di-reset di `start_search()` dan oleh tombol edit/kursor.

Verifikasi live (probe UIA):
- Cari "nadia omara khw" → scroll → klik kotak → ketik "d" → nilai "d";
  lanjut "enicaknan" → "denicaknan"; lanjut " wani gelute" →
  "denicaknan wani gelute".
- Cari "nadia omara" → klik kotak → End → ketik " khw" → "nadia omara khw"
  (tidak terhapus).

## 3. Home / End di daftar hasil

- `home` → baris pertama, `end` → baris terakhir; Shift+Home/End memperluas
  seleksi, Ctrl+Home/End memindah kursor saja (sama seperti panah).
- Baris tujuan digulir ke tengah layar (`scroll_to_row` → `scroll_to_me`),
  juga untuk lompatan panah.

Verifikasi live: setelah hasil "(nadia omara khw)" muncul, Down pindah ke
item 2; End fokus ke item terakhir `PERJALANAN PERIAS PENGANTIN - KHW PART 391
(31:51)` (sama dengan item terakhir daftar, berada di dalam layar); Home
kembali ke item pertama `PEMULA - KHW PART 413 - LAMPUNG (31:04)`.

## Status build

- `cargo test`: 11 lulus.
- Exe rilis Desktop: 1 Jan 18.57, 119.506.432 B,
  SHA-256 `af8a6d244da62ed048ac81b7ce11b9b03781ff2947202b7b6d2c2cdf28736a01`.
