# Revisi 3 — Mode Album & Stabilitas Pemutar

Tanggal: 29 Desember 2026.

## 1. Mode Pencarian Album benar-benar mencari album

Sebelumnya mode album hanya mengganti teks petunjuk; pencarian tetap `ytsearch50` (lagu tunggal). Sekarang:

- `ytmusic.rs` (baru): memanggil InnerTube YouTube Music (`music.youtube.com/youtubei/v1/search`, client `WEB_REMIX`, `params=EgWKAQIYAWoMEA4QChADEAQQCRAF` untuk filter album) lewat `curl.exe` bawaan Windows, dengan paginasi `nextContinuationData` sampai 50 hasil.
- Hasil album ditampilkan seperti v1.7.0: `Judul (Tahun) - Artis`.
- Tombol Putar berubah menjadi `Putar Album` saat item terpilih adalah album.
- Enter/klik dua kali pada album memuat daftar lagu album ke daftar hasil (`01. Judul (m:ss)`), status "Mencari...". Esc mengembalikan daftar album semula dengan album yang tadi dipilih tetap tersorot.
- `Putar Album` / tombol Putar: status "Memuat lagu album...", lalu memutar seluruh lagu album sesuai urutan (yt-dlp `-J --flat-playlist` atas URL playlist YouTube Music album, URL `music.youtube.com/watch?v=...` diteruskan ke mpv, label log `album:<judul>`). Status akhir "Memutar Video..." seperti v1.7.0 (diawali pengumuman "Memutar album: <judul>").
- Tambah ke Playlist untuk album menyimpan entri `kind: album` (browse_id, title) sesuai skema v1.7.0. Manager Playlist memutar entri album dengan me-resolve browse_id -> playlistId (`browse` InnerTube), lalu playlist URL diteruskan ke mpv.
- Prefiks `album:` pada kueri tetap memaksa mode album (sama seperti v1.7.0).

### Bukti uji (tools/probe14-album.ps1)
- Mode album (tersimpan di registry): cari "lagu anak" -> 36 album (`Lagu Anak Ceria (2025) - Lagu Anak Indonesia`, dst), status "Ditemukan 36 hasil.", tombol `Putar Album`.
- Enter pada album -> status "Mencari..." -> 50 lagu `01. Minum Jus Sedotan - Lagu Anak Ceria (1:15)` dst, status "Ditemukan 50 hasil.".
- Esc -> kembali ke 36 album dengan album semula tersorot, tombol tetap `Putar Album`.
- Klik `Putar Album` -> "Memuat lagu album..." -> mpv jalan dengan URL `https://music.youtube.com/watch?v=OuDIJEQwf_s` (track 1 album), status "Memutar Video...".

## 2. Stabilitas pemutar (perbaikan & diagnosa)

Perubahan:
- Log mpv selalu ditulis ke `%TEMP%\VidDownloader_mpv.log` (ditimpa setiap pemutaran). Sebelumnya log hanya aktif lewat env, jadi kegagalan pengguna tidak terekam.
- Monitor proses mpv: bila mpv keluar dengan kode gagal, status di jendela utama menampilkan `Gagal memutar: <baris error terakhir dari log mpv>` dan dibacakan (sebelumnya status tertinggal "Memutar Video...").
- Percobaan ulang otomatis: untuk pemutaran satu URL (atau playlist pendek yang gagal < 15 detik), aplikasi mencoba ulang hingga 2 kali dengan status "Pemutaran gagal, mencoba ulang...". Percobaan ulang tidak dilakukan untuk playlist panjang yang sudah berjalan lama (agar tidak mengulang dari awal).
- Opsi yt-dlp: `--ytdl-raw-options=extractor-retries=5,retries=10` (retry lebih banyak di sisi yt-dlp).

Catatan kejujuran soal uji otomatis vs pemakaian nyata:
- Uji otomatis memutar 1 klip pendek (19 dtk) atau 5 klip 6 detik, berurutan, di sesi pendek; ekstraksi yt-dlp 25+ URL uji juga lolos semua. Karena itu uji tidak menangkap gangguan ekstraksi YouTube yang intermiten saat pemakaian nyata berjam-jam / banyak track / jaringan berubah.
- Belum ada log dari sesi pengguna sebelum perubahan ini (log belum pernah aktif). Dengan build ini, bila masih gagal, `%TEMP%\VidDownloader_mpv.log` akan memuat alasannya dan status di aplikasi akan menampilkan pesan "Gagal memutar: ...".

## 3. Status uji pemutar
- Playlist 5 lagu pendek (6 dtk) "Putar Semua": 5/5 lagu dimuat berurutan lewat yt-dlp, tanpa error (log mpv).
- Playlist "slank" (2 lagu asli, 4:18 & 3:57): lagu 1 main, `playlist-next` -> lagu 2 ("Slank - Biru Lirik") main, time-pos maju.
- Pemutaran satu URL via popup tautan dan via tombol: bekerja; percobaan ulang otomatis belum terpicu pada uji (tidak ada kegagalan nyata yang terjadi).

## 4. Revisi lanjutan (29 Des 2026, malam)

- **Urutan/announcement lagu melompat (album Slank PLUR: Jakarta Meledak Lagi -> seharusnya P L U R -> Ku Tak Bisa):**
  - Urutan playback dari album ternyata benar (diverifikasi: yt-dlp flat playlist urut 1 Jakarta Meledak Lagi, 2 P L U R, 3 Ku Tak Bisa, 4 Biru; IPC mpv: playlist-pos 0-3 dengan judul sesuai).
  - Penyebab keluhan: `transpose.lua` membacakan `track_label()` tepat setelah perintah `playlist-next`/`playlist-prev`, saat media-title masih judul LAMA. Jadi saat pindah ke lagu 2 NVDA menyebut judul lagu 1, saat pindah ke lagu 3 menyebut judul lagu 2.
  - Perbaikan: salinan `transpose.lua` milik proyek Rust di `app/devtools/transpose.lua` (file Python tidak diubah). Penanda `pending_announce` disimpan saat G/A ditekan lalu diucapkan pada event `file-loaded` (setelah judul baru termuat). `tools.rs` memilih `devtools/transpose.lua` lebih dulu.
  - Bukti: log VD_MPV_LOG: `speak: Lagu berikutnya. Lagu 4 dari 13: Biru` saat pindah dari Ku Tak Bisa (pos 3) ke Biru (pos 4), dan `Lagu sebelumnya. Lagu 3 dari 13: Ku Tak Bisa` saat kembali.
- **"Gagal memutar: failed to load segment":** log mpv menunjukkan sumbernya `HTTP error 403` dari server googlevideo untuk URL streaming yang baru dibuat (rate-limit/CDN YouTube, bukan bug parsing). Kadang satu lagu kena 403 lalu mpv melewatinya.
  - Mitigasi: opsi `--stream-lavf-o=reconnect=1,reconnect_streamed=1,reconnect_delay_max=5` dan `--network-timeout=20`; retry otomatis 2x untuk pemutaran satu URL/gagal awal; pesan error tetap ditampilkan + log `%TEMP%\VidDownloader_mpv.log`.
  - Catatan: 403 dari YouTube tidak bisa di-retry oleh mpv di tengah playlist; lagu yang terkena akan dilewati (skip) dan ini murni sisi server/kuota. Pengujian beruntun yang intensif memicu 403 lebih sering (25+ ekstraksi cepat).
- **Build dikirim ke Desktop:** `C:\Users\mahfud pg\Desktop\vid-rust.exe` (salinan dari `app/target/debug/vid-rust.exe`). Karena build dev, exe masih menemukan tools lewat path proyek `E:\projek hermes\vid-downloader-rs\app\devtools` (yt-dlp + transpose.lua) dan `E:\antigravity\vid downloader\tools\mpv` (mpv.exe, NVDA DLL).

## 5. Unduh album & retry lagu gagal (29 Des 2026, lanjutan)

- **Unduh album tidak membuat folder album & hasil `.webp`:**
  - Penyebab `.webp`: yt-dlp menulis thumbnail dulu, lalu unduhan audio kena `HTTP 403` (intermiten dari googlevideo) dan dengan `--ignore-errors` hanya thumbnail yang tersisa. Belum ada folder album karena hasil album dikirim sebagai satu job tanpa penanda album, dan track hasil buka album tidak membawa metadata `playlist_title`/`playlist_index` (di Python keduanya membawa `__playlist_title` + `__playlist_index`).
  - Perbaikan: `DownloadJob.is_album`; album → folder `<judul album>` + template `%(playlist_index)02d. %(title)s.%(ext)s`; track dari album membawa `playlist_title` + `playlist_index` → folder album + `NN - <judul>.%(ext)s`; daftar `spawn_album_fetch` meneruskan judul album ke `item_from_entry`.
  - Retry unduhan: sampai 3 percobaan (percobaan ulang tanpa `--embed-thumbnail` untuk MP3), flag `--retries 10 --extractor-retries 5 --fragment-retries 10`, sukses diverifikasi ada file media sesuai ekstensi format terpilih dan stderr tanpa `ERROR`, sisa gambar/thumbnail dibersihkan (album: `00. Album...` → `cover.<ext>`).
  - Teruji: album 1 lagu "Oiia Oiia Spinning Orange Cat" → folder `Oiia Oiia Spinning Orange Cat/01. Oiia Oiia Spinning Orange Cat.mp3`; unduh lagu dari daftar track album → `Oiia Oiia Spinning Orange Cat/01 - Oiia Oiia Spinning Orange Cat.mp3`; hanya file mp3, tanpa sisa webp/webm.
- **Play album masih kadang melompat:** saat gagal 403, mpv otomatis melewati entri playlist itu. `transpose.lua` sekarang mendengarkan `end-file` (reason `error`); entri yang gagal diputar ulang di indeks yang sama via `playlist-play-index` maksimal 2x (ekstraksi baru → URL segar) sebelum dilewati.
  - Catatan penting: `loadfile ... replace` TIDAK boleh dipakai di handler `end-file` — saat event tiba `playlist-pos` sudah maju ke entri berikutnya sehingga entri berikutnya tertimpa/hilang. `playlist-play-index` mempertahankan urutan.
  - Teruji dengan URL rusak di tengah playlist (N1ij → zzzz → lspLT): retry index 1 dicoba 2x lalu lanjut ke lspLT tanpa ada entri hilang. Log `VD_MPV_LOG` memuat `retry track index ...`.
- Exe dev terbaru disalin ke `C:\Users\mahfud pg\Desktop\vid-rust.exe` (±37,2 MB).

## 6. Uji format, repeat album, judul posisi, optimasi transisi (29 Des 2026)

- **Uji semua format unduhan (lewat UI aplikasi, video 5 detik `N1ijRYnqVGc`):**
  - MP3 128kbps → stream mp3 128 kb/s (sebelumnya bug: kualitas MP3 selalu `320K`; sekarang `mp3_quality()` memilih 128K/320K sesuai pilihan).
  - MP3 320kbps → 460.999 B (stream 320 kb/s; hanya 128 yang dicek detail stream-nya, 320 ukuran sesuai durasi 5 dtk).
  - WAV 16-bit → `pcm_s16le 44100 Hz` 1.411 kb/s (901.202 B).
  - WAV 24-bit → `pcm_s24le 48000 Hz` 2.304 kb/s (1.471.320 B).
  - MP4 480p → 640x360 vp9/aac (fallback `best` karena tidak ada stream 480p ber-ext mp4; format string sama dengan v1.7.0).
  - MP4 720p → 1280x720 h264/aac; 1080p → 1920x1080 h264/aac; Terbaik → 1920x1080 h264/aac.
  - Semua selesai dengan status sukses, hanya satu file media per unduhan, tanpa sisa `.webp`/`.webm`.
  - Album "Oiia Oiia Spinning Orange Cat" dengan WAV 16-bit → folder `Oiia Oiia Spinning Orange Cat/01. Oiia Oiia Spinning Orange Cat.wav`, `pcm_s16le 44100 Hz`, durasi 2:47.
- **Repeat (R) untuk album/playlist:** sekarang jika antrean >1 lagu, repeat berarti mengulang seluruh daftar (mpv `loop-playlist=inf`, `loop-file=no`); lagu tunggal tetap `loop-file=inf`. Teks ucapan: "Ulangi daftar putar aktif/mati" untuk banyak lagu, "Ulangi lagu aktif/mati" untuk satu lagu. State `repeat=1` di `player_state.txt` tetap dipertahankan.
  - Teruji: 2-track playlist dengan `repeat=1` → urutan `1 → 2 → 1 → 2 → 1`; tombol R di jendela mpv via PostMessage mengucapkan "Ulangi daftar putar aktif" lalu "Ulangi daftar putar mati", dan `repeat` tersimpan di state.
- **Judul jendela posisi track:** judul mpv kini menampilkan `(i/n)` saat antrean >1 (contoh `Vid Rust (dev) - Putar Audio Saja (1/2)` lalu `(2/2)`).
- **Transpose via tombol asli:** dikirim lewat PostMessage ke jendela mpv: 1 → "Transpose turun 1", 3 → pitch kembali ke 0 → "Transpose normal", 2 → "Transpose normal"; semua `nvda ok=true`.
- **Catatan aksesibilitas pengujian:** `SetForegroundWindow`/`AppActivate` dari proses terminal ditolak Windows; mengirim key event lewat `PostMessage(WM_KEYDOWN/UP)` ke jendela mpv bekerja dan tidak bergantung fokus.
- **Optimasi transisi lagu (belum diterapkan — risiko tinggi):**
  - Terukur: jeda antar lagu ±2.5–2.8 detik, seluruhnya ekstraksi yt-dlp oleh `ytdl_hook` (mis. selesai 7.120 → `audio ready` 9.885).
  - `--prefetch-playlist=yes` tidak membantu karena `ytdl_hook` tetap baru menjalankan yt-dlp setelah lagu selesai.
  - Benchmark yt-dlp `-J`: default 2.5–2.7 dtk; `-4` 2.5–2.8; `player_skip=webpage` justru "Sign in to confirm you're not a bot"; `player_skip=configs` 2.6–2.7; client web/tv_simply gagal format/DRM. Tidak ada flag aman yang mempercepat.
  - Properti `playlist` mpv tidak bisa ditulis untuk mengganti URL entri berikutnya (set sukses tapi diabaikan). Prefetch sungguhan perlu mengganti antrean/ID entri di Lua atau proxy lokal — berisiko merusak urutan/retry yang baru distabilkan; ditunda.

## 7. Laporan pengguna MP4: error merge, folder "muse band", popup selesai (29 Des 2026)

- **Error "Gagal mengunduh: ERROR: Error opening output files: Invalid argument" + sisa `.fNNN`:** terjadi saat unduh MP4 dengan transpose/nada aktif (pitch != 0). Argumen `--postprocessor-args "ffmpeg:-af rubberband=..."` dikirim ke Merger yang memakai `-c copy`, sehingga ffmpeg gagal membuka output dan meninggalkan `*.f140.m4a`, `*.f396.mp4`.
  - Perbaikan: untuk video MP4 dengan pitch, argumen menjadi `ffmpeg:-c:a aac -b:a 192k -af rubberband=pitch=...` (re-encode audio AAC + filter pitch). Teruji lewat UI: Transpose Nada +1 → unduh MP4 1080p sukses; ffprobe: h264 1920x1080 + aac 44.1 kHz stereo ~208 kb/s.
  - Sisa fragmen `.fNNN.*`, `.part`, `.ytdl` kini dibersihkan di akhir tiap percobaan (`cleanup_fragments`), folder album kosong dihapus bila unduhan gagal total.
- **Unduhan single jadi folder "muse band" + prefix "02 - ":** hasil pencarian teks `ytsearch50:muse band` memiliki root `title` = teks query dan daftar entries; kode lama salah menganggapnya playlist sehingga `playlist_title`/`playlist_index` ikut ke item hasil. Perbaikan di `search.rs`: metadata playlist hanya dipakai bila input berupa URL (`is_url`), bukan hasil pencarian. Teruji: unduh item "Muse - Starlight (Official Music Video)" → langsung `...\<folder unduhan>\Muse - Starlight (Official Music Video).mp4`, tanpa folder dan tanpa prefix nomor.
- **Popup selesai/gagal:** `DownloadEvent::Done` sekarang membuka dialog info berjudul "Unduhan Selesai"/"Unduhan Gagal" (EN: Download Complete/Failed) berisi pesan status, tombol `Tutup`, fokus otomatis ke tombol, Esc menutup, dan pesan tetap diucapkan NVDA. Teruji popup "Unduhan Selesai" muncul dan fokus di Tutup; popup "Unduhan Gagal" juga muncul dengan pesan error.
- **Retry terbukti bekerja di alur nyata:** percobaan 0 kena `HTTP Error 403` pada MP4, percobaan 1 sukses tanpa sisa fragmen.
