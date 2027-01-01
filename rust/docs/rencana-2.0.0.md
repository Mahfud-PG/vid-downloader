# Rencana Vid Downloader → Rust (v2.0.0)

Status: Fase 0 — perencanaan, belum ada kode.
Tanggal mulai: 29 Desember 2026.
Project lama (cadangan, tidak disentuh): `E:\antigravity\vid downloader` (v1.7.0, Python/PyQt6).
Project baru: `E:\projek hermes\vid-downloader-rs`.

## 1. Keputusan yang sudah dikunci

1. Rewrite penuh ke Rust, fitur dikloning semua dari v1.7.0. Project lama tetap utuh sebagai cadangan dan pembanding.
2. Mesin inti tidak ditulis ulang: `mpv.exe` + `scripts/transpose.lua` + `nvdaControllerClient64.dll`, `yt-dlp.exe`, `ffmpeg.exe`. Rust hanya orkestrator (proses, JSON, IPC, file).
3. Distribusi lewat updater yang sudah ada: repo tetap `Mahfud-PG/vid-downloader`, rilis non-draft non-prerelease, tepat satu asset `.exe` bernama `VidDownloader.exe`, versi `2.0.0` (> `1.7.0`). Pengguna 1.1.0+ dapat otomatis tanpa unduh manual.
4. Download folder ikut nama aplikasi final. Aturan: lihat bagian 6.
5. Perubahan nama dan folder dijelaskan ke pengguna lewat release notes (tampil di dialog update versi lama) plus pemberitahuan sekali saat pertama membuka versi baru (dialog + suara NVDA). Lihat bagian 5.
6. Build dev di Desktop bernama `Vid Rust.exe` dengan registry, folder data, dan tools terpisah, updater dimatikan. Lihat bagian 7.
7. Data pengguna dimigrasikan dari registry `HKCU\Software\VidDownloader\App` dan `%APPDATA%\VidDownloader\playlists.json`; data lama dibiarkan utuh.

## 2. Yang belum dikunci

- **Nama final produk.** Kandidat utama: Harmoni Media (ejaan Indonesia, konsisten dengan Harmoni Agent dan HarmoniTube). Kandidat lain yang masih terbuka: Serap, Kupas, Harmoni Unduh. Keputusan ditunda oleh pengguna dan TIDAK memblokir pekerjaan teknis. Batas akhir: sebelum rilis publik 2.0.0.
- **Framework GUI.** DIPUTUSKAN: eframe/egui 0.38.1 + AccessKit dengan renderer glow. Terbukti lewat spike (lihat `docs/spike-aksesibilitas.md`): UIA membaca Edit, ListItem, Button, fokus awal, Tab, panah, Enter, Invoke. Hindari renderer wgpu (segfault di mesin ini). Win32 + AccessKit tetap cadangan.
- **Strategi distribusi tools** (embedded vs unduh sekali): rekomendasi sementara opsi B, lihat bagian 8.

Semua identitas disimpan di satu modul konstanta: `APP_DISPLAY_NAME`, `APP_SLUG`, `DOWNLOAD_DIR_NAME`, `EXE_NAME`. Placeholder selama pengembangan: display `Vid Rust Dev`, slug `vid-downloader`.

## 3. Identitas dan lokasi data

Release final (contoh bila nama = Harmoni Media):
- File Desktop: `Harmoni Media.exe`
- Judul jendela: `Harmoni Media`
- Registry: `HKCU\Software\HarmoniMedia\App`
- Data: `%APPDATA%\HarmoniMedia\` (`playlists.json`, state pemutar)
- Tools: `%LOCALAPPDATA%\HarmoniMedia\tools\`
- Asset rilis: tetap `VidDownloader.exe` (tidak terlihat pengguna, diwajibkan updater lama)
- Repo: tetap `Mahfud-PG/vid-downloader`

Build dev: lihat bagian 7.

## 4. Alur update pengguna lama (v1.x → v2.0.0)

Cara kerja updater v1.7.0 yang harus dipenuhi:
- Cek `api.github.com/repos/Mahfud-PG/vid-downloader/releases/latest` 2,5 detik setelah aplikasi dibuka (silent), fallback ke halaman web saat 403/429.
- Bandingkan tag numerik per segmen dengan `APP_VERSION`.
- Unduh asset `.exe` pertama ke `%TEMP%\VidDownloader_Update.exe`.
- `vid_apply_update.bat`: `copy /y <baru> <current_exe>` lalu jalankan `current_exe`.

Konsekuensi:
- Hanya boleh ada satu `.exe` di rilis; payload lain harus `.zip`.
- Exe baru harus mandiri penuh di Desktop (tidak ada folder tools terpasang di mesin pengguna).
- Bila nama final berbeda dari `Vid Downloader.exe`: exe Rust saat pertama jalan menyalin dirinya ke `<Nama Final>.exe`, menjalankan salinan itu, keluar, lalu salinan baru menghapus file lama setelah proses lama selesai. Pin taskbar/Start ke path lama perlu dipin ulang.
- Rollback: asset v1.7.0 tetap ada di GitHub; pengguna bisa mengunduh dan menimpa manual bila perlu.

## 5. Penjelasan ke pengguna saat update

Lapis 1 — release notes v2.0.0 (sudah tampil otomatis di dialog update v1.x karena `on_update_found` menampilkan body rilis):
- Nama baru aplikasi dan alasan singkat.
- Folder unduhan baru `Downloads\<Nama Final>`.
- Unduhan lama tetap di `Downloads\vid downloader`, tidak dipindah atau dihapus.
- Setelan, playlist, dan pilihan output audio tetap terbawa.

Lapis 2 — sekali saat pertama membuka v2.0.0: dialog info + `speak()` NVDA, tombol OK. Disimpan flag `v2_notice_shown` agar tidak muncul lagi. Isi sama dengan release notes, ditambah kalimat "Tekan OK untuk mulai."

Contoh teks:
> Mulai versi ini aplikasi bernama <Nama Final>. Semua setelan, playlist, dan output audio Anda tetap sama. Unduhan baru akan disimpan di folder Downloads\<Nama Final>. Unduhan lama tetap di folder Downloads\vid downloader dan tidak dipindahkan.

## 6. Aturan folder unduhan

- Default lama: `C:\Users\<user>\Downloads\vid downloader`.
- Default baru: `C:\Users\<user>\Downloads\<Nama Final>`.
- Saat pertama jalan: baca `download_path` dari registry lama.
  - Bila nilainya sama dengan default lama (case-insensitive) atau kosong → pindah ke default baru, buat foldernya bila belum ada, dan sebutkan di pemberitahuan bagian 5.
  - Bila nilainya folder lain (pilihan manual pengguna) → pertahankan, jangan diubah.
- File lama tidak pernah dipindah, disalin, atau dihapus. Folder lama dibiarkan.
- File yang sudah ada di folder tujuan tidak ditimpa diam-diam; perilaku sama dengan v1.7.0.

## 7. Build dev di Desktop: "Vid Rust"

Tujuan: bisa jalan berdampingan dengan `Vid Downloader.exe` tanpa bentrok nama maupun data.

- Exe: `Vid Rust.exe` (salinan dari `target\release\`).
- Judul jendela: `Vid Rust (dev)`.
- Registry: `HKCU\Software\VidDownloaderRust\Dev`.
- Data: `%APPDATA%\VidDownloaderRust\`.
- Tools: `%LOCALAPPDATA%\VidDownloaderRust\tools\`.
- Updater dimatikan di build dev.
- Rename-diri dimatikan di build dev.
- Build release final tidak memakai embel-embel dev dan memakai identitas di bagian 3.

## 8. Arsitektur Rust (draft)

Modul:
- `identity`: konstanta nama/slug/path, varian dev vs release.
- `config`: baca/tulis registry + migrasi dari key lama.
- `speech`: `nvdaControllerClient64.dll` (`testIfRunning`, `speakText`), antrean supaya tidak saling potong.
- `search`: `yt-dlp --flat-playlist -J "ytsearch50:<q>"`; padanan ytmusicapi untuk album/urutan track (keputusan: yt-dlp atau HTTP langsung ke YouTube Music).
- `download`: spawn `yt-dlp.exe` dengan `ffmpeg_location`, parse progress, verifikasi integritas.
- `mpv`: spawn `mpv.exe --input-ipc-server=\\.\pipe\...`, klien named pipe JSON, perintah `set_property`, `observe_property`.
- `player`: state pemutaran, transpose, loop A-B, repeat, antrean album, log putar.
- `playlist`: `playlists.json` + backup `.corrupt-<stamp>.json`, format sama dengan v1.7.0.
- `clipboard`: deteksi tautan YouTube/TikTok/Instagram, popup Putar/Unduh/Tutup.
- `updater`: API GitHub + fallback web, unduh, terapkan (bat), relaunch.
- `tools`: pastikan tools tersedia (ekstrak embedded atau unduh `tools.zip`).
- `ui`: kerangka GUI + aksesibilitas.

Data ukur payload (v1.7.0):
- `tools/mpv/` 145 MB (mpv.exe 116, yt-dlp.exe 23, d3dcompiler_43.dll 4,3, doc 1,2, nvda DLL 152 K, transpose.lua).
- ffmpeg imageio 105 MB.
- Zip deflate mpv+yt-dlp+d3dcompiler+nvda+transpose: 149,8 MB → 73,9 MB.
- Exe PyInstaller sekarang 174 MB, ekstrak ulang ke temp tiap jalan.

Opsi distribusi tools:
- Opsi A: semua ditanam di exe, ekstrak sekali ke `%LOCALAPPDATA%\<App>\tools` saat pertama jalan. Sederhana, tanpa internet tambahan; exe besar dan update ikut besar.
- Opsi B (rekomendasi): exe kecil (~10-15 MB), `tools.zip` diunduh otomatis sekali dari rilis yang sama, progres terbaca NVDA, tombol coba lagi bila offline. Update berikutnya 10-15 MB.
- Catatan: kalau tools diunduh, nama asset harus `.zip` (bukan `.exe`) dan tidak boleh ada `.exe` kedua di rilis.

## 9. Fase kerja

Fase 0 — perencanaan dan spike aksesibilitas. SELESAI 29 Desember 2026.
- Dokumen rencana dan checklist parity.
- Spike eframe/egui + AccessKit + glow di `spike-accessibility/`: UIA membaca kontrol dengan peran benar, fokus awal di kotak cari, urutan Tab, panah daftar, Enter, Invoke tombol, Tutup. Bukti di `docs/spike-aksesibilitas.md`.
- Tinggal uji dengar NVDA manual oleh pengguna dan peran kontainer List.

Fase 1 — inti yang bisa dipakai harian. SELESAI 29 Desember 2026 (lihat `docs/fase-1-laporan.md`).
- identity, config + migrasi, speech, search, download, clipboard popup, tools.
- Teruji: cari 50 hasil, unduh MP3 320 + thumbnail, popup tautan YouTube + Tab/Esc + unduh dari popup, urutan Tab jendela utama, fokus awal dan fokus kembali.
- Antrean unduhan dan seleksi ganda di daftar hasil SELESAI 30 Desember 2026 (lihat `docs/revisi-4-antrean-multiseleksi.md`).
- Sisa kecil: integritas unduhan.

Fase 2 — pemutar lengkap. INTI SELESAI 29 Desember 2026 (lihat `docs/fase-2-laporan.md`).
- mpv IPC, transpose lewat transpose.lua, repeat R persisten, log putar, pilih device saat start, cek device hilang tiap 1,5 dtk. Teruji: time-pos maju, media-title, audio-device, tombol 3/2, R, Esc.
- Sisa: Periksa Pembaruan (placeholder), Putar Album (ytmusic), ganti device live lewat UI saat memutar, uji tombol pintasan lainnya.
- Revisi 1 dari umpan balik pengguna (29 Des 2026): lihat `docs/revisi-1-umpan-balik.md` — daftar kosong bisa difokus, Shift+Tab mundur benar, panah tidak melompat, Enter memutar item yang difokus, latensi pemutar sama dengan Python.

Fase 3 — playlist. SELESAI 29 Desember 2026 (lihat `docs/fase-3-laporan.md`).
- PlaylistStore kompatibel v1.7.0, picker, manager, Ctrl+Shift+P, konfirmasi hapus, file rusak dikarantina. Teruji UIA.
- Sisa kecil: putar entri album (butuh resolusi ytmusic/yt-dlp), seleksi ganda di daftar hasil.

Fase 4 — rilis.
- Packaging satu exe + tools terbundel SELESAI sebagai spike 30 Des 2026 (`docs/packaging-spike.md`); sisa: dialog progres ekstraksi, ikon/version info, nama final.
- updater, rename-diri, pemberitahuan v2, tema/bahasa, menu bantuan.
- Uji berdampingan dengan v1.7.0.
- Uji alur update utuh sebelum publikasi (pakai rilis kandidat).
- Selesai bila rilis 2.0.0 terbit dan pengguna lama menerima update.

## 10. Checklist parity v1.7.0 → v2.0.0

A. Pencarian dan tautan
- [x] Kotak cari, Enter menjalankan pencarian.
- [x] Fokus awal saat jendela dibuka ada di kotak cari.
- [x] Urutan Tab: kotak cari → Cari / Tampilkan → daftar hasil → Putar → Unduh → Tambah ke Playlist → Playlist Saya.
- [x] Daftar hasil hanya SATU perhentian Tab; panah atas/bawah berpindah item di dalamnya (jangan satu Tab per item).
- [x] Kontrol nonaktif dilewati Tab (Putar dan Tambah ke Playlist nonaktif sebelum ada pilihan; Cari tetap aktif).
- [x] Panah bawah dari kotak cari pindah ke daftar hasil.
- [x] Navigasi panah atas/bawah di daftar.
- [x] Enter di daftar memutar item terpilih (31 Des 2026: probe46 — Enter setelah panah bawah menjalankan mpv mode video untuk item pertama).
- [x] Klik kanan / tombol Aplikasi di daftar hasil membuka menu konteks berurutan: (bila ada item terpilih) Opsi Pemutaran > Putar Video, Putar Audio Saja; Salin Link; Mode Pencarian > Lagu / Video Tunggal (Single), Album Lengkap (Full Album); Pengaturan > Ubah Folder Penyimpanan..., Tema, Bahasa, Output Audio; Format Download > Video (MP4), Audio (MP3), Audio (WAV); kualitas sesuai format; Transpose Nada; Info & Bantuan > Periksa Pembaruan..., Bantuan & Pintasan, Tentang Aplikasi, Dukung / Donasi (GoPay).
- [x] Tidak ada "Tambah ke Playlist" di menu klik kanan (dihapus di v1.7.0; lewat tombol Tambah ke Playlist di jendela utama).
- [x] Pencarian `ytsearch50` lewat yt-dlp.
- [x] Padanan ytmusicapi untuk pencarian lagu/album dan urutan track album (teruji 29–30 Des 2026, lihat butir Mode Pencarian Album di bagian C).
- [x] Popup clipboard untuk YouTube/TikTok/Instagram, hanya URL bersih.
- [x] Judul popup `Tautan Terdeteksi - <Platform>` / `Link Detected - <Platform>`.
- [x] Urutan tombol popup: Putar, Unduh, Tutup; fokus default Putar; Tab sesuai urutan; Esc menutup.
- [x] Teks clipboard yang sama tidak ditanyakan ulang; salin dari aplikasi sendiri tidak memicu popup (31 Des 2026: probe47 — link sama tidak memunculkan popup lagi; Copy Link mengisi clipboard tanpa popup).

B. Unduhan
- [x] Unduh video MP4, kualitas 1080p, 720p, 480p, Terbaik (31 Des 2026: 1080p diuji ulang → 1920x1080 av1+aac; 480p jatuh ke 360p vp9 sesuai format v1.7.0, 720p/Terbaik teruji sebelumnya).
- [x] Unduh audio MP3, kualitas 320kbps, 128kbps (320kbps teruji).
- [x] Unduh audio WAV, kualitas Lossless 16-bit (CD Quality), Studio 24-bit (Hi-Res) (31 Des 2026: 16-bit diuji ulang → pcm_s16le 44100 Hz; 24-bit → pcm_s24le 48000 Hz teruji sebelumnya).
- [x] Format dan kualitas mengikuti pengaturan aktif.
- [x] Tombol unduh menampilkan format, kualitas, dan nada aktif.
- [x] Progress bar dan status unduhan.
- [x] Pengecekan integritas hasil unduhan (30 Des 2026: validasi ffmpeg `-xerror` untuk tiap file media baru; file rusak dihapus lalu diunduh ulang; `docs/revisi-9-integritas-bahasa-aksesibilitas.md`).
- [x] Nama file hasil: `Judul.ext` tunggal, `01 - Judul.ext` untuk multi/playlist (teruji).
- [x] Antrean unduhan banyak: tombol Unduh tetap aktif, klik saat mengunduh masuk antrean dengan status `Ditambahkan ke antrean unduhan (Total: N tugas)`, ringkasan akhir jujur. (30 Des 2026)
- [x] Seleksi banyak item: Ctrl/Shift+klik, Shift+Panah, Ctrl+Spasi, Ctrl+A; dipakai Putar Pilihan, Unduh, Tambah ke Playlist, Salin Link. (30 Des 2026)

C. Pemutar
- [x] mpv dengan named pipe IPC (`\\.\pipe\...`).
- [x] `transpose.lua` dimuat, transpose real-time berjalan (tombol 3/2 teruji).
- [x] Spasi play/pause, panah atas/bawah volume, panah kiri/kanan ±5 detik, S/D/F kecepatan, Esc menutup (Esc teruji; sisanya binding di transpose.lua yang sama dengan v1.7.0).
- [x] Mode putar video dan audio (31 Des 2026: Enter memutar video lewat mpv `--force-window=yes`; mode audio teruji pada pemutaran MP3/album sebelumnya).
- [x] Loop A-B dengan status di judul jendela (31 Des 2026: diperbaiki — `[` set A, `]` set B hanya setelah A dan B>A, `\` batal; judul mpv memuat `[Loop A: mm:ss]` / `[Loop A-B Aktif]` / `[Loop A-B Batal]`, diuji lewat IPC mpv + log speak NVDA ok=true).
- [x] Repeat R berjalan dan persisten lintas track dan restart (state repeat=1/0 teruji).
- [x] Repeat playlist (antrean >1 memakai `loop-playlist=inf` + `loop-file=no`; teruji sebelumnya, state repeat persisten).
- [x] Pilihan output audio (Default Windows + daftar `mpv --audio-device=help`), ganti saat berputar (uji IPC mpv sebelumnya: `set_property audio-device` sukses saat playing dan time-pos berlanjut).
- [x] Fallback ke default + pengumuman suara bila device dipilih hilang (31 Des 2026: device palsu di registry → saat play ID dibersihkan, status/pengumuman fallback dipanggil, pemutaran lanjut dengan default).
- [x] Mode Pencarian Album mencari album YT Music + Putar Album sesuai urutan track (29 Des 2026, lihat docs/revisi-3-umpan-balik.md).
- [x] Log pemutaran (`%TEMP%\VidDownloader_play.log`).
- [x] Judul jendela memuat posisi track (i/n) (teruji sebelumnya; format `Judul (i/n)` lewat properti title mpv).

D. Playlist
- [x] Format `playlists.json` v1.7.0 terbaca tanpa konversi.
- [x] Backup `playlists.corrupt-<stamp>.json` saat file rusak.
- [x] Dialog pilih playlist, tombol Putar (sesuai urutan tombol v1.7.0).
- [x] Manager: buat, ubah nama, hapus, naik, turun, hapus item, putar satu, putar semua (entri song; album belum di-resolve).

E. Pengaturan, menu, tampilan
- [x] Folder unduhan (aturan bagian 6) (unit test album dir + probe25: folder per album, penanda `.vid-album`, suffix artis/nomor saat tabrakan; unduhan tunggal ke folder unduhan).
- [x] Format, kualitas, nada, mode pencarian, bahasa Indonesia/Inggris (dipakai di probe unduhan/putar 30–31 Des; registry & label UI dwibahasa terverifikasi).
- [x] Tema: Terang, Gelap, Biru Malam, Matrix (menu 4 tema ada; `apply_theme` dipanggil tiap frame; Terang diverifikasi visual, tiga tema lain mengatur panel/window/selection di kode yang sama).
- [x] Ctrl+M ganti mode Single/Album, Ctrl+Shift+P tambah pilihan ke playlist. Escape di jendela utama belum.
- [x] Audio device tersimpan di `audio_device_id` dan `audio_device_name`.
- [x] Menu: Salin, Mode, Pengaturan, Output Audio, Format, Kualitas, Pitch, Info (Cek Pembaruan, Bantuan, Tentang, Donasi).
- [x] Tema dan terjemahan id/en lengkap (30 Des 2026: sisa string Indonesia mode Inggris dipindah ke i18n/detail teknis Inggris; diverifikasi layar utama & error setup mode en).
- [x] Pitch kembali ke 0 setiap aplikasi dibuka (perilaku v1.7.0) (pitch hanya field runtime `App.pitch=0`, tidak disimpan di config).

F. Update, identitas, instalasi
- [x] Cek update otomatis 2,5 detik setelah buka + manual dari menu.
- [x] API GitHub + fallback web saat 403/429.
- [x] Dialog update menampilkan release notes, progres, pasang, relaunch.
- [x] Migrasi registry dan playlist dari key/folder lama.
- [x] Rename-diri dan pemberitahuan v2 (bagian 4 dan 5).
- [x] Tools siap otomatis di run pertama, dengan dialog progres dan tombol Coba Lagi/Keluar (30 Des 2026; `docs/revisi-8-dialog-progres-ekstraksi.md`).

G. Aksesibilitas
- [x] `speak()` lewat `nvdaControllerClient64.dll` untuk semua pengumuman v1.7.0 (31 Des 2026: log transpose.lua `nvda ok=true result=0` untuk pengumuman loop; pengumuman utama aplikasi lewat `self.speak`/`say_status`; status pencarian/memuat sementara tetap visual).
- [x] Setiap kontrol punya nama yang dibaca NVDA (31 Des 2026: probe44/51/52 — tidak ada Button/Edit/ListItem tanpa nama di jendela utama, manager, input nama, picker, konfirmasi hapus, popup tautan, dialog About, setup; search box & progress bar diberi label).
- [x] Urutan Tab dan fokus default sama dengan v1.7.0 (31 Des 2026: probe45 — utama: cari → Cari/Tampilkan → daftar → Unduh → Playlist Saya; manager: daftar playlist → item → tombol; picker: daftar → tombol; popup: Putar → Unduh → Tutup dengan fokus default Putar).
- [x] UIA tree terbaca NVDA di semua jendela dan dialog (31 Des 2026: probe38/44/51/52 — utama, setup/error, manager, input, picker, konfirmasi, popup, About; semua kontrol bernama).

## 11. Di luar cakupan

- Login/cookies (ditunda di v1.7.0).
- Platform tambahan: Facebook, X/Twitter, SoundCloud, Bandcamp, Vimeo, Reddit, Dailymotion, Mixcloud, Twitch, Audiomack (ditunda di v1.7.0).
- Spotify, Apple Music, Netflix, Disney+ (DRM, tidak didukung).

## 12. Urutan fokus dan Tab jendela utama (paritas, dikonfirmasi pengguna)

Sumber: `setTabOrder` di main.py v1.7.0, cocok dengan pengalaman pengguna saat membaca dengan NVDA.

Urutan:
1. Kotak cari (`url_entry`), fokus awal saat aplikasi dibuka.
2. Tombol `Cari / Tampilkan` (`search_button`).
3. Daftar hasil (`results_list`) — satu perhentian Tab, panah atas/bawah di dalamnya.
4. Tombol `Putar` (`play_button`) — nonaktif sampai ada hasil atau tautan.
5. Tombol `Unduh <format> - <kualitas>` (`download_button`).
6. Tombol `Tambah ke Playlist` (`add_playlist_button`) — nonaktif sampai ada item dipilih.
7. Tombol `Playlist Saya` (`my_playlists_button`).

Aturan tambahan:
- Kontrol nonaktif dilewati Tab (perilaku Qt). Saat belum ada pilihan, urutan terasa: kotak cari → Cari → daftar → Unduh → Playlist Saya.
- Selesai pencarian, fokus pindah ke daftar hasil; setelah unduhan, kembali ke kotak cari (lihat main.py sekitar 2421, 2597, 3398, 3466).
- Placeholder kotak cari: `Tempel link atau ketik judul lagu, album, atau artis...` (id) / `Paste a link or type a song, album, or artist...` (en).

Konsekuensi untuk egui: di spike, tiap item daftar sempat menjadi perhentian Tab sendiri. Fase 1 harus membuat daftar satu perhentian Tab dengan roving focus di dalam (panah), plus kontainer ber-role List agar NVDA mengumumkan "daftar" dan posisi item.

## 13. Risiko terbuka

- Aksesibilitas framework GUI Rust: penentu utama, diuji di fase 0.
- Pengganti ytmusicapi untuk album dan pencarian lagu.
- Ukuran exe vs unduhan tools di run pertama.
- Rename-diri dan pin taskbar lama.
- Rollback bila exe Rust gagal jalan di mesin pengguna.
