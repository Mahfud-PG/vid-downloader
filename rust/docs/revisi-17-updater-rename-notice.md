# Revisi 17 — Updater, Rename-Diri, Pemberitahuan v2 (Checklist F)

Tanggal: 1 Januari 2027. Melengkapi 5 butir terakhir checklist F, lalu rilis 2.0.0.

## 1. Pemeriksaan pembaruan (`src/updater.rs`)

- Otomatis 2,5 detik setelah aplikasi dibuka (hanya build release; build debug
  melewatinya), diam bila tidak ada versi baru atau gagal.
- Manual: Info & Bantuan → "Periksa Pembaruan..." (status "Memeriksa
  pembaruan..." lalu "Aplikasi sudah versi terbaru (v2.0.0)." / "Tersedia...").
- Sumber: `api.github.com/repos/Mahfud-PG/vid-downloader/releases/latest`
  (User-Agent `Vid-Access-App`, curl.exe bawaan Windows). Bila API gagal
  (403/429/jaringan), fallback ke halaman web: ikuti redirect
  `github.com/.../releases/latest` → ambil tag dari URL akhir → halaman
  `releases/expanded_assets/<tag>` → href `.exe` pertama; bila tetap tidak
  ketemu, pakai URL release asset `VidDownloader.exe`.
- Perbandingan versi numerik per segmen (`v2.0.0` > `1.7.0`, `2.0.10` > `2.9.9`);
  suffix `-dev` diabaikan.
- Asset yang diunduh: `.exe` pertama di rilis (harus satu-satunya), disimpan ke
  `%TEMP%\VidDownloader_Update.exe`.

## 2. Dialog pembaruan

- Menampilkan judul, "Versi vX tersedia. Anda memakai vY.", catatan rilis
  (body rilis GitHub; teks cadangan bila kosong), serta tombol
  **"Unduh & Pasang"** (fokus awal) dan **"Nanti"** (Esc = Nanti).
- Setelah Unduh: label progres "Mengunduh pembaruan... N%" + progress bar
  (persentase dari ukuran asset API; bila ukuran tidak diketahui tampil MB).
- Setelah selesai: validasi file (>1 MB, header `MZ`, ukuran sama dengan asset),
  lalu `apply_update` menulis `%TEMP%\vid_apply_update.bat`:
  menyalin exe baru menimpa exe yang sedang berjalan dengan **retry sampai 60x**
  (eframe butuh waktu melepas lock), baru menjalankan ulang setelah copy sukses,
  lalu menghapus batnya sendiri. Aplikasi keluar segera setelah bat dijalankan.
- Bila gagal (unduh tidak valid / copy gagal): tombol OK, status + suara.

## 3. Rename-diri exe (release saja)

- Saat start, bila nama exe sekarang bukan `Vid-Access.exe` (mis. pengguna v1.7.0
  masih punya `VidDownloader.exe`), exe menyalin dirinya ke folder yang sama
  sebagai `Vid-Access.exe`, menjalankan salinan itu (env
  `VID_ACCESS_RENAME_OLD=<path lama>`), lalu proses lama keluar. Proses baru
  menghapus file lama setelah proses lama selesai (retry 40x @250 ms).
- Build debug dilewati. Bila target sudah ada dan terkunci, penyalinan gagal
  dan aplikasi tetap jalan dengan nama lamanya.

## 4. Pemberitahuan sekali v2

- Flag registry `v2_notice_shown` di `HKCU\Software\VidAccess\App` (tidak
  disalin dari key lama). Build release menampilkannya sekali setelah tools
  siap: dialog "Selamat datang di Vid-Access" dengan tombol **OK** + suara NVDA
  (isi: nama baru, setelan/playlist/output audio tetap, folder unduhan baru,
  unduhan lama tidak dipindah, "Tekan OK untuk mulai.").
- InfoDialog mendapat label tombol opsional (`ok_label`); dialog lain tetap
  memakai "Tutup".

## 5. Migrasi v1.7.0

- Registry: `config::load` menyalin dari `PREV_REG_SUBKEY` lebih dulu, lalu
  `LEGACY_REG_SUBKEY` (`Software\VidDownloader\App`) bila key dev tidak ada;
  folder default lama (`Downloads\vid downloader` / `Downloads\Vid Rust`)
  dinormalkan ke default baru, folder kustom dipertahankan. Diverifikasi lewat
  unit test registry sementara.
- Playlist: salinan `playlists.json` dari `%APPDATA%\VidDownloaderRust` lalu
  `%APPDATA%\VidDownloader` bila file baru belum ada. Diverifikasi live dengan
  APPDATA diarahkan ke folder sementara berisi `VidDownloader\playlists.json`
  → file `Vid-Access\playlists.json` identik (SHA-256 sama), data lama utuh.

## Verifikasi live

- Build 2.0.0 di folder temp bernama `VidDownloader.exe`: setelah start hanya
  tersisa `Vid-Access.exe` yang berjalan (judul Vid-Access), registry
  `v2_notice_shown=1`, dialog sambutan tampil dengan fokus OK, Enter menutupnya
  dan fokus kembali ke daftar hasil.
- "Periksa Pembaruan..." pada build 2.0.0: status "Aplikasi sudah versi terbaru
  (v2.0.0)." (API GitHub saat ini masih v1.7.0).
- Uji alur update utuh memakai build sementara versi `1.0.0`: cek otomatis
  menemukan v1.7.0 → dialog "Pembaruan Tersedia" + catatan rilis + tombol
  "Unduh & Pasang"/"Nanti" (fokus Unduh & Pasang) → Enter → progres
  "Mengunduh pembaruan... 8%" → file 166,4 MB terunduh → exe diganti
  (166,4 MB, v1.7.0 Python) dan proses baru berjalan.
- Fallback web dicek terpisah dengan curl: redirect `releases/latest` →
  `https://github.com/Mahfud-PG/vid-downloader/releases/tag/v1.7.0`, halaman
  expanded_assets memuat `href=".../download/v1.7.0/VidDownloader.exe"`.
- `cargo test`: 17 lulus (termasuk versi numerik, href asset, migrasi registry).

## Build rilis

- `C:\Users\mahfud pg\Desktop\Vid-Access.exe` (sama dengan
  `target\release\vid-rust.exe`), 119.716.352 B, 1 Jan 21.53,
  SHA-256 `26ae82c9fac97fac65daa00278eb9838498fc2eab9ba6bbc8b2a72bcf073521b`.
- `APP_VERSION` = `2.0.0`.

## Uji alur update pengguna lama (v1.7.0 asli -> v2.0.0)

- Exe v1.7.0 asli (SHA-256 `609e4658…`, diunduh dari release v1.7.0) dijalankan dari
  folder temp dengan PATH bersih (seperti dibuka pengguna dari Explorer).
- Dialog lama "Pembaruan Tersedia" menampilkan body rilis v2.0.0 (nama baru, folder
  unduhan baru); Enter = Yes -> unduh v2.0.0 -> "Pembaruan berhasil diunduh!" ->
  OK -> bat lama menyalin dan menjalankan exe baru.
- Exe baru (masih bernama `VidDownloader.exe`) start, menyalin diri ke
  `Vid-Access.exe`, menjalankan salinan itu, lalu menghapus `VidDownloader.exe`;
  dialog "Selamat datang di Vid-Access" tampil (fokus OK), Enter menutupnya
  (fokus kembali ke daftar hasil), registry `v2_notice_shown=1`.
- Catatan lingkungan uji: menjalankan exe lama dari shell git-bash membuat `timeout`
  di bat lama memanggil `timeout` GNU (PATH MSYS) sehingga bat tidak menunggu;
  dengan PATH bersih (seperti pengguna biasa) alur berhasil penuh. Filter proses
  perlu wildcard (`*oldtest2*`) karena path proses bisa panjang vs 8.3.

## Rilis

- Release GitHub `v2.0.0` (non-draft, non-prerelease, tag `v2.0.0` sudah di-push)
  dengan satu asset `VidDownloader.exe` (119.716.352 B, digest `sha256:26ae82c9…`),
  catatan rilis = `RELEASE_NOTES_2.0.0.md`.
- Source Rust ikut di-commit di repo `Mahfud-PG/vid-downloader` folder `rust/`
  (commit `bbcbe57`).
