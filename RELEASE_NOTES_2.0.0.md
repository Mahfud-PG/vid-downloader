# Vid-Access 2.0.0 — Nama Baru, Lebih Ringan, Update Otomatis

Mulai versi ini aplikasi bernama **Vid-Access** (ditulis dengan tanda hubung). Semua setelan, playlist, dan pilihan output audio Anda tetap sama dan otomatis terbawa.

## Yang perlu diketahui setelah update
- File aplikasi berpindah nama menjadi `Vid-Access.exe`. Bila ada pin di taskbar atau Start untuk file lama, pin ulang ke file baru.
- Folder unduhan default baru: `Downloads\Vid-Access`. Unduhan lama tetap di `Downloads\vid downloader` dan tidak dipindahkan atau dihapus.
- Setelan dan playlist dipindahkan otomatis satu kali; data lama tidak dihapus.
- Pembaruan berikutnya berjalan otomatis: aplikasi memeriksa pembaruan saat dibuka dan lewat menu Info & Bantuan → Periksa Pembaruan..., lalu menawarkan unduh, pasang, dan mulai ulang.

## Fitur
- Ditulis ulang dengan Rust: ringan, cepat dibuka, satu file exe tanpa instalasi.
- Pencarian YouTube/YouTube Music (lagu dan album), pemutar mpv dengan transpose nada, loop A-B, ulangi, pilihan output audio.
- Unduhan MP4, MP3, dan WAV dengan antrean, verifikasi integritas, dan playlist tersimpan.
- Baru: **Riwayat** putar — Enter memutar ulang, Delete menghapus satu entri, ada tombol Bersihkan riwayat.
- Baru: **Urutkan / Saring** hasil — Terbaru, Terlama, durasi terpendek/terpanjang; waktu unggah Seminggu/Sebulan/Setahun terakhir.
- Ikon aplikasi baru, tema (Terang, Gelap, Biru Malam, Matrix), bahasa Indonesia dan Inggris.

## Catatan
- Build mandiri: komponen (pemutar, pengunduh, ffmpeg) terbundel di dalam exe dan diekstrak sekali saat pertama dibuka.
- SHA-256: `26ae82c9fac97fac65daa00278eb9838498fc2eab9ba6bbc8b2a72bcf073521b`
