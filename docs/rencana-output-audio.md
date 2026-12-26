# Rencana Fitur: Pemilihan Output Audio (setelah v1.6.0)

Status: **sudah diimplementasikan di v1.7.0** (lihat `rencana-1.7.0.md`).
Tanggal dicatat: 12 Desember 2026.

## Tujuan

Pengguna bisa memilih perangkat keluaran audio untuk pemutaran di dalam aplikasi
(YouTube, lagu, video), misalnya speaker laptop, headphone, audio interface
BEHRINGER, atau HDMI — tanpa lewat Settings Windows.

## Keputusan yang sudah disepakati

1. **Lokasi menu**: klik kanan → Pengaturan → **Output Audio**. Tidak perlu tombol
   baru di jendela utama.
2. **Berlaku untuk pemutaran saja**. Unduhan (yt-dlp/ffmpeg) dan transpose nada
   tidak terpengaruh.
3. **Berpindah langsung saat lagu sedang diputar**, bukan menunggu pemutaran
   berikutnya. Posisi lagu tetap; hanya jalur keluaran yang berganti.
4. **Pilihan disimpan** dan dipulihkan saat aplikasi dibuka.
5. **Aksesibel**: daftar device bisa dipilih penuh dengan keyboard (panah + Enter),
   setiap perpindahan diumumkan NVDA, misal "Output: BEHRINGER UMC 202HD".
   Sediakan pintasan untuk membuka pemilih output.

## Rancangan teknis

- Pemutaran utama memakai **mpv** (proses terpisah). Ganti device saat berjalan
  dengan mengubah properti `audio-device` lewat IPC, bukan restart pemutar.
- Daftar device diambil dari `mpv --audio-device=help` (nama + deskripsi/host API),
  ditambah daftar `QMediaDevices.audioOutputs()` sebagai pembanding agar device
  yang hanya terlihat Windows tetap muncul.
- Pemutar preview berbasis **QMediaPlayer/QAudioOutput** harus memakai pilihan yang
  sama (`setOutputDevice`), supaya tidak ada dua output berbeda.
- Simpan pilihan di penyimpanan state JSON yang sudah dipakai aplikasi
  (`playlists.json` / state pemutar), jangan buat berkas baru tanpa alasan.

## Perilaku saat gagal

- Device tujuan dipakai eksklusif aplikasi lain (mis. DAW) → beri tahu lewat suara
  dan tetap di device sebelumnya.
- Device dicabut saat diputar → fallback ke default Windows, dengan pemberitahuan.

## Yang masih perlu diputuskan saat mulai kerja

- Apakah pemilih output cukup satu daftar datar, atau dikelompokkan per host API
  (WASAPI/DirectSound/ASIO bila tersedia).
- Apakah perlu opsi "ikuti default Windows" yang otomatis pindah saat device
  default berubah.

## Verifikasi yang harus dilakukan nanti

- Pindah output saat lagu berjalan: posisi tidak reset, suara keluar di device baru.
- Pindah saat dijeda, lalu lanjutkan: suara keluar di device baru.
- Device hilang di tengah pemutaran: fallback + pengumuman.
- Pilihan tetap tersimpan setelah aplikasi ditutup dan dibuka lagi.
- Uji dengan NVDA: seluruh menu terbaca dan setiap perubahan diumumkan.
