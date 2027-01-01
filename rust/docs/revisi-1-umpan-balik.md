# Revisi 1 — Umpan balik setelah uji coba (pemutar & navigasi daftar)

Tanggal: 29 Desember 2026.

## Keluhan dan perbaikan

1. "Di Rust daftar tidak ada saat lagu belum dicari; di Python ada walaupun kosong."
   - Penyebab: saat `results` kosong, tidak ada node daftar yang bisa difokus, jadi Tab melompat dari Cari langsung ke Unduh.
   - Perbaikan (`main.rs`): saat daftar kosong, digambar satu node tak terlihat (tombol tanpa bingkai) yang diubah perannya menjadi `Role::List` berlabel "Daftar hasil pencarian", sehingga menjadi perhentian Tab dan dibacakan.
   - Bukti: Tab saat daftar kosong: Cari → List 'Daftar hasil pencarian' → Unduh Audio (MP3) - 320kbps → Playlist Saya → kotak cari.

2. "Saat hasil sudah banyak, Shift+Tab harus bisa mundur dengan enak."
   - Penyebab: Shift+Tab dari kotak cari sebelumnya dikembalikan ke item daftar, sehingga berputar antara Cari dan daftar dan tidak pernah sampai kotak cari.
   - Perbaikan: Shift+Tab dari tombol Cari menuju kotak cari; Shift+Tab dari tombol Putar kembali ke item daftar yang sedang dipilih (bukan item terakhir); Shift+Tab dari item ke Cari; Shift+Tab dari Cari ke kotak cari.
   - Bukti: item terpilih → Tab → Putar → Shift+Tab → item terpilih (nama sama) → Shift+Tab → Cari / Tampilkan → Shift+Tab → kotak cari.

3. "Kursor/daftar melompat sendiri setelah navigasi, dan item yang dipilih berpindah saat Shift+Tab."
   - Penyebab: egui memakai panah atas/bawah sebagai navigasi fokus spasial (FocusDirection) di akhir frame, sementara kode juga memindahkan fokus manual; dua-duanya jalan sehingga fokus bisa melompat ke widget lain.
   - Perbaikan: setiap kali panah atas/bawah ditangani di daftar, `memory.move_focus(FocusDirection::None)` dipanggil sehingga navigasi spasial egui dibatalkan.
   - Bukti: ArrowDown dua kali berpindah berurutan item 0 → item 1 → item 2; fokus tetap di item yang dipilih.

4. "Di Python Enter pada judul video langsung memutar; di Rust tidak."
   - Penyebab: sama dengan nomor 3 (fokus berpindah ke widget lain sebelum Enter), ditambah Enter kini juga memastikan item yang difokus menjadi item terpilih sebelum memutar.
   - Bukti: fokus item index 2 ("POK AME AME - POK AME AME CILUKBA - LAGU ANAK ANAK INDONESIA (24:06)") lalu Enter → URL yang diputar `https://www.youtube.com/watch?v=WAOl4kdkilg`, judul dari yt-dlp "POK AME AME - POK AME AME CILUKBA - LAGU ANAK ANAK INDONESIA" (durasi 1445 dtk). Tombol Putar tetap jalan seperti sebelumnya.

5. "Pemutar di Rust lama muncul, tidak secepat Python."
   - Diukur berpasangan di mesin ini (Enter setelah pencarian URL yang sama, Me at the zoo):
     - Rust: proses mpv mulai 77–83 ms, jendela mpv terlihat 2780–2836 ms.
     - Python v1.7.0: proses mpv mulai 72 ms, jendela mpv terlihat 2620 ms.
   - Selisih hanya ~0,16–0,2 detik. Waktu tunggu didominasi mpv + yt-dlp mengekstrak stream sebelum jendela tampil, sama di kedua versi.
   - Perbaikan tambahan: sebelumnya aplikasi memanggil `mpv --audio-device=help` (±0,11 dtk) di setiap klik Putar; sekarang hanya dilakukan bila pengguna memilih device audio tertentu. Pemanggilan yt-dlp untuk pencarian/unduhan juga tidak lagi memunculkan jendela konsol.

## Catatan

- Device audio mulai dan IPC aplikasi ke mpv terverifikasi (`vid-rust-ipc-status.txt`: connected).
- Belum berubah: menu konteks/pengaturan, Putar Audio Saja, Putar Album, playlist, antrean unduhan, seleksi ganda.
