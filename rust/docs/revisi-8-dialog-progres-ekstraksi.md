# Revisi 8 — Dialog Progres Ekstraksi Run Pertama + Coba Lagi

Tanggal: 30 Desember 2026.

## Perubahan

- Ekstraksi tools tidak lagi sinkron di `App::new`. Release build memeriksa
  `assets::tools_ready()`; kalau stamp/hash atau file belum cocok, `App::new` memanggil
  `assets::start_setup()` yang menjalankan ekstraksi di thread terpisah dan mengirim
  `SetupEvent::Progress(fraksi, pesan)` / `SetupEvent::Done(Result)`.
- `build.rs` sekarang mengirim `VID_TOOLS_SIZES` (ukuran mentah tiap aset) supaya
  progres bisa dihitung terhadap total 243,5 MB, bukan per file saja.
- `assets.rs`: dekompresi per chunk 256 KB, mengirim progres tiap ≥80 ms dengan pesan
  `Mengekstrak <nama> (i/n) — p%`; selesai → `Komponen siap.`; error → pesan detail.
- UI (`main.rs`): `SetupState` + `poll_setup` + `draw_setup`. Selama setup aktif,
  jendela hanya menampilkan heading `Menyiapkan komponen`, progress bar, dan status;
  semua input utama (handle_keys, clipboard, menu) dilewati.
- Jika gagal: tampil `Gagal menyiapkan komponen: <detail>`, tombol `Coba Lagi`
  (otomatis fokus, Enter bisa) dan `Keluar`. `Coba Lagi` memulai ulang ekstraksi;
  `Keluar` menutup jendela.
- Setelah sukses: `tools::discover()` dan `Speech::load()` dijalankan ulang, status
  menjadi `Komponen siap.`, fokus kembali ke daftar hasil.
- Teks dwibahasa lewat helper i18n baru (`setup_title`, `setup_preparing`,
  `setup_extracting`, `setup_ready`, `setup_failed`, `setup_retry`, `setup_quit`).
- Build debug tidak berubah: `tools_ready()` selalu true dan setup tidak pernah aktif.

## Bukti uji (exe rilis Desktop, 30 Des 22.30, 119.495.168 B)

- probe35 (folder tools dihapus, run pertama): pada 383 ms UI terbaca
  `Menyiapkan komponen | Mengekstrak mpv.exe (1/6) - 0%`; pada 1048 ms sudah masuk
  jendela utama dengan status `Komponen siap.` dan fokus di daftar hasil.
- probe34 (kegagalan buatan: folder `mpv.exe.part` dibuat sebagai direktori sehingga
  penulisan gagal): UI menampilkan `Menyiapkan komponen`, `Gagal menyiapkan komponen:
  gagal menulis mpv.exe: Access is denied. (os error 5)`, tombol `Coba Lagi` dan
  `Keluar`, fokus pada `Coba Lagi`. Setelah penghalang dihapus dan `Coba Lagi`
  diaktifkan lewat UIA: jendela utama terbuka, `Komponen siap.`, stamp dan 6 file tools
  terbentuk lengkap.
- probe36: dari layar error, tombol `Keluar` menutup proses (proses tidak berjalan lagi).
- `cargo test`: 9 lulus, 0 gagal.

## Catatan

- Detail error internal dari `assets.rs` masih berbahasa Indonesia (mis. "gagal menulis
  mpv.exe: ...") walau UI berbahasa Inggris; kalimat pembungkusnya sudah dwibahasa.
- Ekstraksi di mesin build hanya ±0,7–1 detik sehingga progress bar sempat terlihat
  sebentar; di mesin lebih lambat dialog akan tampil lebih lama.
