# Revisi 11 — Loop A-B, Perbaikan Setup Tools, Verifikasi Checklist & Aksesibilitas

Tanggal: 31 Desember 2026.

## 1. Loop A-B: perilaku dan status di judul jendela (diperbaiki)

Masalah: `transpose.lua` memakai `mp.command("ab-loop")` untuk `[` dan `]`, sehingga
`]` sebelum `[` justru menyetel titik A, dan status loop tidak pernah tampil di
judul jendela (v1.7.0 menampilkan `[Loop A: ...ms]`, `[Loop A-B Aktif]`,
`(Loop A-B Batal)`).

Perbaikan:
- `[` menyetel `ab-loop-a` = posisi saat ini, `ab-loop-b = no`, judul diberi
  `[Loop A: mm:ss]`.
- `]` hanya bekerja bila A sudah ada dan posisi B > A, lalu judul `[Loop A-B Aktif]`.
- `\` menghapus A/B dan judul `[Loop A-B Batal]`.
- Status loop direset saat `file-loaded` (track baru), sama seperti v1.7.0.
- Judul mempertahankan `(i/n)` untuk antrean >1 lalu menambahkan status loop.

Uji lewat IPC mpv pada file WAV 6 detik:
`title0 = Vid Rust (dev) - Putar Audio`;
setelah `[` → `... [Loop A: 00:02]`; setelah `]` → `... [Loop A-B Aktif]`
(`ab-loop-a=2.20`, `ab-loop-b=3.70`); setelah `\` → `... [Loop A-B Batal]`.
Log transpose.lua: `nvda ok=true result=0` untuk ketiga pengumuman.

## 2. Bug setup tools: NVDA DLL terkunci saat ekstraksi ulang (diperbaiki)

Saat build baru membawa `transpose.lua` baru, stamp tools berubah dan aplikasi
masuk dialog setup. Namun `App::new` sudah memuat `nvdaControllerClient64.dll` lama
sebelum setup, sehingga file itu terkunci dan ekstraksi gagal:
`could not move nvdaControllerClient64.dll: Access is denied. (os error 5)`.
Karena stamp tidak pernah tertulis, kegagalan berulang di setiap percobaan.

Perbaikan: bila `setup.is_some()`, `Speech::load(None)` dipanggil dulu (tanpa DLL);
DLL dimuat ulang setelah setup sukses (`poll_setup` sudah melakukannya).
Uji: build baru diluncurkan dengan tools lama → setup selesai, stamp berubah menjadi
`8356a884517d1278`, tidak ada `.part`, jendela utama tampil normal.

## 3. Verifikasi sisa checklist (semua di luar rilis/update kini [x])

- Enter di daftar memutar item: probe46 — setelah panah bawah + Enter, mpv jalan
  (`--force-window=yes`, judul `Vid Rust (dev) - Play Video`), status `Playing Video...`.
- Clipboard dedupe: probe47 — link sama tidak memunculkan popup lagi; `Copy Link`
  mengisi clipboard tanpa popup.
- MP4 1080p: file 1.884.235 B, ffmpeg melaporkan `1920x1080 av1 + aac`.
- WAV 16-bit: file 1.284.178 B, `pcm_s16le 44100 Hz stereo`.
- Output audio fallback: registry berisi device palsu → saat play ID dibersihkan,
  pemutaran lanjut dengan default (kode memanggil `speak` untuk pengumuman).
- Aksesibilitas (probe44/45/51/52): tidak ada Button/Edit/ListItem tanpa nama di
  jendela utama, manager, input nama playlist, picker, konfirmasi hapus, popup tautan,
  dialog About, dan setup. Urutan Tab: utama `Kotak cari → Cari/Tampilkan → daftar →
  Unduh → Playlist Saya`; popup `Putar → Unduh → Tutup` (fokus default Putar).
- Pitch reset: `pitch` hanya field runtime (`App.pitch = 0`), tidak disimpan di config.

Hasil: checklist 55 dari 60 kotak tercentang; 5 kotak tersisa hanya urusan
update/rilis/rename/migrasi yang memang di luar cakupan permintaan ini.

## Status build

- `cargo test`: 10 lulus.
- Exe rilis Desktop: 31 Des 05.34, 119.504.896 B.
