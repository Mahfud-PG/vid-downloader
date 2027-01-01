# Revisi 5 — Album Bernama Sama Tidak Lagi Saling Menimpa

Tanggal: 30 Desember 2026.

## Gejala

Dua album diunduh sekaligus; album pertama selesai, lalu saat album kedua diunduh
album pertama terlihat "hilang" seperti ditimpa album kedua.

## Penyebab

Folder album memakai judul album saja (`download_path\<judul album>`). Dua album
berbeda bisa menghasilkan folder yang sama di Windows karena:

- judul identik atau hanya beda kapitalisasi (`Lagu Anak` vs `Lagu anak` — Windows
  menganggap nama folder sama), atau
- setelah `clean_name` membuang karakter `: / * ? " < > |`, judul berbeda menjadi
  string yang sama (mis. `Judul: Vol. 1` vs `Judul Vol. 1`).

Akibatnya album kedua menulis ke folder album pertama dan file dengan nama yang sama
(mis. `01. ...`) menimpa file album pertama.

## Perbaikan

- Setiap folder album diberi penanda tersembunyi `.vid-album` berisi identitas album
  (`album_key` = URL playlist/browse album; untuk lagu yang diunduh dari daftar lagu
  album, `album_key` diisi URL playlist album lewat `SearchItem.album_key`).
- `resolve_album_dir` memilih folder:
  - marker sama dengan album → folder dipakai ulang (unduh ulang album yang sama aman);
  - marker berbeda → album lain dianggap bertabrakan: folder baru
    `<judul> (<artis>)` (artis dipotong 60 karakter, dari kolom artis album), lalu
    `<judul> (2)`, `<judul> (3)`, dst.;
  - folder lama tanpa marker (dari versi sebelumnya) diadopsi seperti biasa agar
    perilaku unduh ulang tidak berubah, lalu diberi marker.
- Lagu dari album yang dibuka (bukan job album penuh) memakai jalur yang sama sehingga
  dua album berjudul sama yang diunduh lewat daftar lagu juga terpisah.
- Saat job gagal, folder dihapus hanya jika isinya kosong atau hanya berisi marker.

## Bukti

- `cargo test`: 9 lulus, termasuk 4 tes baru `resolve_album_dir` (album pertama memakai
  judul polos + marker, tabrakan kapitalisasi mendapat sufiks artis, album ketiga
  mendapat `(2)`, folder lama tanpa marker diadopsi, pembersihan folder marker-only).
- `tools/probe25-album-collision.ps1` (exe rilis di Desktop): folder lama
  `Oiia Oiia Japan Style Spinning Cat` diisi marker album lain; unduh album
  `Oiia Oiia Japan Style Spinning Cat` lewat UI → folder lama tetap utuh
  (`01. Lagu Album Lama.mp3`, marker `OLD_ALBUM_KEY`), album baru masuk ke
  `Oiia Oiia Japan Style Spinning Cat (Lagu Anak Pilihan)` berisi
  `01. Oiia Oiia Japan Style Spinning Cat.mp3` (3.935.322 B) + marker URL playlist
  album tersebut.
