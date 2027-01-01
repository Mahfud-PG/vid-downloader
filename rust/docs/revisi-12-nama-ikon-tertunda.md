# Catatan tertunda — nama final & ikon (belum diputuskan)

Tanggal: 1 Januari 2027. Status: **ditunda, menunggu keputusan pengguna.**

## Nama final (belum dipilih)

Kandidat dan hasil cek bentrok (pencarian web, 1 Jan 2027):

| Kandidat | Arti | Catatan bentrok | Status |
|---|---|---|---|
| Genggam | media dalam genggaman (offline) | hanya "Genggam: Jalan Jalan di Bandung" (proyek mahasiswa) + Pulsa Genggam; tidak ada di kategori media | rekomendasi utama |
| Ransel | tontonan dibawa di ransel | plugin Figma + game; tidak ada aplikasi sejenis | alternatif playful |
| Bekal | bekal tontonan di perjalanan | banyak aplikasi religi (Bekal Islam, Bekal Haji) | kurang |
| Raih | meraih/mendapatkan | tidak ada bentrok besar | netral |
| Serap | menyerap | ada tool lama "Serap Download" + sistem pemerintah SERAP | ramai |
| Kupas | mengupas | terbaca sebagai aplikasi tutorial/editing | kurang |
| Harmoni Media | — | sudah banyak dipakai | ditolak pengguna |

Catatan: nama "Harmoni" tidak wajib dipakai untuk aplikasi ini; HarmoniTube dan Harmoni Agent berdiri sendiri.

## Ikon (mockup selesai, belum ditanam ke exe)

Rekomendasi dikunci pengguna ke arah konsep 1: ubin kotak membulat radius 22%, gradasi `#1E64D6` → `#12A6A0`, segitiga play putih di atas panah unduh putih.

File di `design/icon/`:
- `vidrust.ico` — 7 ukuran: 16 (micro pixel-hint), 24, 32, 48, 64, 128, 256.
- `pratinjau-ikon.png` — lembar pratinjau gelap/terang + zoom 16px.
- `render_icon.py` (master), `render_micro.py` (16px), `render_sheet2.py`, `build_ico.py`.

Temuan: 16px hasil downscale master pecah (dua bongkahan), jadi dibuat varian 16px pixel-hinted manual.

Belum dikerjakan: tanam `.ico` ke exe (resource `build.rs`, `embed-resource`/`winres`) dan `ViewportBuilder::with_icon(...)` di `src/main.rs`, lalu build ulang.

## Langkah berikutnya kalau dilanjutkan

1. Putuskan nama final (dipakai untuk exe, registry, folder unduhan, dialog v2).
2. Tanam ikon ke build.
3. Lanjut ke 5 butir checklist F: cek update, fallback web, dialog update, migrasi data, rename-diri + pemberitahuan v2.
