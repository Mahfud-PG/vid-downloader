# Laporan Fase 2 — Pemutar mpv

Tanggal: 29 Desember 2026.
Status: inti pemutar + menu konteks selesai dan teruji lewat UIA (29 Desember 2026).

## Yang sudah ada

- `player.rs`:
  - `MpvPlayer::spawn`: menjalankan `mpv.exe` dengan argumen setara v1.7.0: `--force-window=yes --keep-open=no --shuffle=no --playlist-start=0 --no-resume-playback`, `--autofit=960x540` (video) atau `640x360` + `--video=no` (audio), `--title=<App> - Putar Video/Putar Audio Saja`, `--osd-font-size=32 --osd-color=#FFFF00 --osd-border-size=2`, `--ytdl-format` (720p video / bestaudio), `--script-opts=ytdl_hook-ytdl_path=<yt-dlp>`, `--cache=yes --demuxer-max-bytes=20M --demuxer-readahead-secs=10`, `--load-scripts=no`, `--script-opts=vd-lang=<lang>`, `--script-opts=vd-state=%APPDATA%\VidDownloaderRust\player_state.txt`, `--script=<transpose.lua>`, `--audio-device=<id>` bila dipilih, `--input-ipc-server=\\.\pipe\vid-rust-mpv-<id>`.
  - Klien IPC named pipe (thread worker + channel): `set_audio_device()` mengirim `set_property audio-device <id|auto>`, `request()` untuk baca properti (get_property) dengan timeout.
  - Daftar device audio: `mpv --no-config --audio-device=help`, parser `'id' (deskripsi)`, buang `auto`/`openal`/`null` (sama seperti v1.7.0).
  - `Drop`: proses mpv lama dihentikan saat pemutar baru dimulai atau aplikasi ditutup.
  - Log putar: `%TEMP%\VidDownloader_play.log` format sama dengan v1.7.0 (`waktu mode=... count=... label=... stopped=[]` + maks 5 URL).
- Integrasi `main.rs`:
  - Tombol Putar, Enter di daftar hasil, dan tombol Putar di popup clipboard menjalankan `play_urls(...)` (streaming langsung lewat ytdl_hook, sama seperti v1.7.0; tidak menunggu unduhan).
  - Status jendela utama menjadi "Memutar Video..." / "Memutar Audio Saja..." (id) atau "Playing Video..." / "Playing Audio..." (en).
  - Bila belum ada pilihan dan kotak cari kosong: status + suara "Pilih lagu atau album dulu, atau masukkan link."
  - Device audio: sebelum memutar, daftar device di-refresh; bila `audio_device_id` tersimpan tidak ada lagi, direset ke default, disimpan, dan diumumkan ("Perangkat audio X terputus. Beralih ke Default Windows."). Selama memutar, daftar dicek tiap 1,5 detik; bila device hilang, mpv dipindah ke `auto` lewat IPC + pengumuman.
  - `search.rs` dan `download.rs` kini memakai `CREATE_NO_WINDOW` supaya jendela konsol yt-dlp tidak berkedip saat dipanggil dari aplikasi GUI.

## Bukti uji (tools/fase2-player-test.ps1, probe-repeat.ps1)

- Enter di daftar hasil (URL Me at the zoo): proses mpv jalan, named pipe terbentuk.
- IPC `get_property time-pos`: 4.53 → 7.60 (pemutaran berjalan), `media-title`: "Me at the zoo", `duration`: 19.0.
- Dengan registry `audio_device_id` = headset USB, mpv menerima `audio-device: wasapi/{455add86-...}` (terbaca lewat IPC).
- Tombol 3 di jendela mpv: `af` = `rubberband` aktif (transpose.lua dimuat dan berfungsi); tombol 2: `af` kosong (normal).
- Tombol R: `%APPDATA%\VidDownloaderRust\player_state.txt` menjadi `repeat=1`; R kedua: `repeat=0` (persisten, bisa dimatikan kembali).
- Esc di jendela mpv: proses berhenti.
- Status jendela utama setelah Putar: "Memutar Video...".
- Log putar tercatat di `%TEMP%\VidDownloader_play.log`.

## Menu konteks (selesai 29 Desember 2026)

Dibuka dengan tombol Aplikasi (VK_APPS), Shift+F10, atau klik kanan di daftar hasil. Hierarki sama v1.7.0:
- Opsi Pemutaran > Putar Video, Putar Audio Saja
- Salin Link
- Mode Pencarian > Lagu / Video Tunggal (Single) [centang], Album Lengkap (Full Album)
- Pengaturan > Ubah Folder Penyimpanan..., Tema (Terang/Gelap), Bahasa (Indonesia/English), Output Audio (> Default Windows (Otomatis), device WASAPI)
- Format Download > Video (MP4), Audio (MP3), Audio (WAV)
- Kualitas Audio (MP3/WAV), Transpose Nada (-6..+6), Info & Bantuan > Periksa Pembaruan..., Bantuan & Pintasan, Tentang Aplikasi, Dukung / Donasi
- Item Opsi Pemutaran + Salin Link hanya muncul bila ada item terpilih (sama seperti Qt).

Navigasi keyboard: panah atas/bawah pindah fokus, Tab/Shift+Tab juga, Enter/Spasi menjalankan item, Esc atau panah kiri = Kembali (dari Main: menutup menu dan mengembalikan fokus ke item terpilih di daftar). Submenu selalu diawali item "Kembali" dan fokus awal di item pertama sesudahnya, sama seperti QMenu.

### Bukti uji (tools/fase2-menu-test.ps1, probe2-menu.ps1, probe4-menu.ps1)

- Tombol Aplikasi membuka "Menu" dengan fokus "Opsi Pemutaran"; panah bawah: Salin Link > Mode Pencarian > Pengaturan; panah atas kembali ke awal.
- Salin Link: status "Link disalin.", clipboard = URL video terpilih, popup "Tautan Terdeteksi" tidak muncul untuk URL yang baru disalin.
- Mode Pencarian: pilih Album -> hint berubah ke mode album dan tersimpan; Ctrl+M mengembalikan ke Single.
- Format: pilih Audio (WAV) -> tombol jadi "Unduh Audio (WAV) - Lossless 16-bit (CD Quality)"; kembali ke Audio (MP3) -> "Unduh Audio (MP3) - 320kbps".
- Pengaturan > Output Audio: fokus awal "Default Windows (Otomatis) (dipilih)", panah bawah ke "Headset (USB Audio)".
- Putar Audio Saja: mpv jalan dengan `--video=no` dan format `bestaudio/best`; setelah mpv ditutup fokus kembali ke item terpilih di daftar.
- Info: Bantuan & Pintasan dan Tentang Aplikasi membuka dialog (fokus "Tutup", Enter menutup, fokus kembali ke daftar).
- Menu utama item 6 = Kualitas Audio MP3, item 7 = Transpose Nada.

### Catatan teknis penting

- egui 0.38 meng-aktifkan tombol yang sedang fokus saat Enter/Spasi ditekan. Karena itu semua tombol menu diberi id per-level (`("menu_item", level, idx)`) dan event Enter/Spasi/panah/Tab di-consume di `handle_keys` saat menu terbuka; tanpa ini satu Enter bisa menjalankan dua aksi (mis. Pengaturan -> langsung Bahasa -> Indonesia/English).
- Fokus "lengket": bila jendela aktif tetapi tidak ada widget fokus (startup, setelah modal), fokus dikembalikan ke kotak cari (daftar kosong) atau ke item terpilih (daftar ada isi). Pengecekan `lost_focus() && Enter` harus dijalankan SEBELUM fallback fokus ini, kalau tidak Enter di kotak cari hilang.
- Setelah aksi menu menutup menu tanpa membuka dialog, `refocus_list()` dipanggil supaya fokus tidak hilang (dead-man switch egui).

## Belum ada (menyusul)

- Periksa Pembaruan... masih menampilkan teks placeholder (belum cek rilis).
- Tombol pintasan lain di pemutar (Spasi, panah, S/D/F, kurung siku loop, G/A) ditangani oleh transpose.lua yang sama; belum ditekan satu per satu dalam uji otomatis.
- Putar Album (ytmusic) dan antrean multi-lagu dari seleksi ganda.
- Playlist (Fase 3).

## Catatan dev

- Clipboard sistem harus dikosongkan/diisi teks biasa sebelum uji UIA; bila clipboard berisi link YouTube, popup "Tautan Terdeteksi" muncul saat aplikasi dibuka dan Enter akan menekan tombol Putar di popup, bukan kotak cari. Ini pernah membuat uji terlihat seperti bug "Enter memicu Memutar Video".
- Menjalankan dari shell bash tool membuat `%TEMP%` proses ikut ke folder scratch Hermes; log/pipe dev muncul di sana, sedangkan saat dijalankan dari Desktop memakai `%TEMP%` Windows biasa.
- mpv diambil dari `E:\antigravity\vid downloader\tools\mpv` (fallback dev); yt-dlp dari `app\devtools`; transpose.lua dari folder mpv.

## Perbaikan setelah umpan balik pengguna (29 Desember 2026)

- **Pemutaran gagal sekali lalu berhasil (terutama setelah Salin Link):** penyebabnya `--script-opts` dipakai tiga kali terpisah; mpv mengganti (bukan menggabung) opsi itu setiap kemunculan, sehingga hanya `vd-state` yang tersisa. `ytdl_hook` jatuh ke `yt-dlp.exe` lama di sebelah mpv.exe (kadang "This video is not available"). Sekarang ketiga kunci digabung dalam satu argumen: `--script-opts=ytdl_hook-ytdl_path=<yt-dlp>,vd-lang=<lang>,vd-state=<path>`. Terverifikasi log mpv: `Found youtube-dl at: ...\app\devtools\yt-dlp.exe`.
- Menu konteks sekarang melingkar (semua level): panah bawah di item terakhir kembali ke item pertama, panah atas di item pertama ke item terakhir (seperti QMenu).
