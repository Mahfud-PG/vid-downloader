// Small language table (id/en) mirroring the strings used in v1.7.0 Phase 1 scope.

pub fn t(lang: &str, key: &str) -> &'static str {
    let id = lang != "en";
    match (id, key) {
        (true, "hint_single") => "Masukkan Judul Video/Lagu atau Link, lalu tekan Enter [Mode: Lagu Tunggal]:",
        (false, "hint_single") => "Enter a Video/Song Title or Link, then press Enter [Mode: Single Song]:",
        (true, "hint_album") => "Masukkan Judul Album Artis, lalu tekan Enter [Mode: ALBUM]:",
        (false, "hint_album") => "Enter an Artist Album Title, then press Enter [Mode: ALBUM]:",
        (true, "placeholder") => "Tempel link atau ketik judul lagu, album, atau artis...",
        (false, "placeholder") => "Paste a link or type a song, album, or artist...",
        (true, "search_box_label") => "Kotak pencarian",
        (false, "search_box_label") => "Search box",
        (true, "download_progress_label") => "Progres unduhan",
        (false, "download_progress_label") => "Download progress",
        (true, "empty_results_title") => "Belum ada hasil",
        (false, "empty_results_title") => "No results yet",
        (true, "empty_results_sub") => "Ketik judul lagu, album, atau artis—atau tempel tautan—lalu tekan Enter.",
        (false, "empty_results_sub") => "Type a song, album, or artist—or paste a link—then press Enter.",
        (true, "search_btn") => "Cari / Tampilkan",
        (false, "search_btn") => "Search / View",
        (true, "play_btn") => "Putar",
        (false, "play_btn") => "Play",
        (true, "play_selection") => "Putar Pilihan",
        (false, "play_selection") => "Play Selection",
        (true, "play_album") => "Putar Album",
        (false, "play_album") => "Play Album",
        (true, "playlist_add") => "Tambah ke Playlist",
        (false, "playlist_add") => "Add to Playlist",
        (true, "playlist_my") => "Playlist Saya",
        (false, "playlist_my") => "My Playlists",
        (true, "searching") => "Mencari...",
        (false, "searching") => "Searching...",
        (true, "previous_text_cleared") => "Teks sebelumnya dihapus",
        (false, "previous_text_cleared") => "Previous text cleared",
        (true, "download_done") => "Unduhan selesai! Sedang memproses...",
        (false, "download_done") => "Download finished! Processing...",
        (true, "all_done") => "Semua unduhan di antrean telah selesai dan berhasil disimpan!",
        (false, "all_done") => "All downloads in the queue finished and were saved successfully!",
        (true, "link_detected_title") => "Tautan Terdeteksi",
        (false, "link_detected_title") => "Link Detected",
        (true, "link_detected_hint") => "Pilih tindakan:",
        (false, "link_detected_hint") => "Choose an action:",
        (true, "link_play") => "Putar",
        (false, "link_play") => "Play",
        (true, "link_download") => "Unduh",
        (false, "link_download") => "Download",
        (true, "link_close") => "Tutup",
        (false, "link_close") => "Close",
        (true, "downloading_label") => "Mengunduh",
        (false, "downloading_label") => "Downloading",
        (true, "no_results") => "Tidak ada hasil ditemukan.",
        (false, "no_results") => "No results found.",
        (true, "results_label") => "Daftar hasil pencarian",
        (false, "results_label") => "Search results",
        (true, "playing_video") => "Memutar Video...",
        (false, "playing_video") => "Playing Video...",
        (true, "playing_audio") => "Memutar Audio Saja...",
        (false, "playing_audio") => "Playing Audio Only...",
        (true, "play_select_hint") => "Pilih lagu atau album dulu, atau masukkan link.",
        (false, "play_select_hint") => "Select a song or album first, or enter a link.",
        (true, "audio_output_default_short") => "Default Windows",
        (false, "audio_output_default_short") => "Windows Default",
        (true, "menu_play_options") => "Opsi Pemutaran",
        (false, "menu_play_options") => "Playback Options",
        (true, "play_video") => "Putar Video",
        (false, "play_video") => "Play Video",
        (true, "play_audio_only") => "Putar Audio Saja",
        (false, "play_audio_only") => "Play Audio Only",
        (true, "menu_copy_link") => "Salin Link",
        (false, "menu_copy_link") => "Copy Link",
        (true, "menu_search_mode") => "Mode Pencarian",
        (false, "menu_search_mode") => "Search Mode",
        (true, "mode_single") => "Lagu / Video Tunggal (Single)",
        (false, "mode_single") => "Single Song / Video",
        (true, "mode_album") => "Album Lengkap (Full Album)",
        (false, "mode_album") => "Full Album",
        (true, "menu_settings") => "Pengaturan",
        (false, "menu_settings") => "Settings",
        (true, "menu_folder") => "Ubah Folder Penyimpanan...",
        (false, "menu_folder") => "Change Download Folder...",
        (true, "menu_theme") => "Tema",
        (false, "menu_theme") => "Theme",
        (true, "menu_lang") => "Bahasa",
        (false, "menu_lang") => "Language",
        (true, "menu_audio_output") => "Output Audio",
        (false, "menu_audio_output") => "Audio Output",
        (true, "audio_output_default") => "Default Windows (Otomatis)",
        (false, "audio_output_default") => "Windows Default (Automatic)",
        (true, "menu_format") => "Format Download",
        (false, "menu_format") => "Download Format",
        (true, "dl_done_title") => "Unduhan Selesai",
        (false, "dl_done_title") => "Download Complete",
        (true, "dl_fail_title") => "Unduhan Gagal",
        (false, "dl_fail_title") => "Download Failed",
        (true, "menu_quality") => "Kualitas Video",
        (false, "menu_quality") => "Video Quality",
        (true, "audio_quality") => "Kualitas Audio MP3",
        (false, "audio_quality") => "MP3 Audio Quality",
        (true, "wav_quality") => "Kualitas Audio WAV",
        (false, "wav_quality") => "WAV Audio Quality",
        (true, "menu_pitch") => "Transpose Nada",
        (false, "menu_pitch") => "Transpose Pitch",
        (true, "pitch_normal") => "0 (Nada Asli)",
        (false, "pitch_normal") => "0 (Original Pitch)",
        (true, "info_menu") => "Info & Bantuan",
        (false, "info_menu") => "Info & Help",
        (true, "menu_update") => "Periksa Pembaruan...",
        (false, "menu_update") => "Check for Updates...",
        (true, "menu_help") => "Bantuan & Pintasan",
        (false, "menu_help") => "Help & Shortcuts",
        (true, "menu_about") => "Tentang Aplikasi",
        (false, "menu_about") => "About Application",
        (true, "menu_donate") => "Dukung / Donasi (GoPay)",
        (false, "menu_donate") => "Support / Donate (GoPay)",
        (true, "back") => "Kembali",
        (false, "back") => "Back",
        (true, "selected_suffix") => "dipilih",
        (false, "selected_suffix") => "selected",
        (true, "playlist_picker_title") => "Tambah ke Playlist",
        (false, "playlist_picker_title") => "Add to Playlist",
        (true, "playlist_picker_label") => "Pilih playlist tujuan, lalu pilih Tambah:",
        (false, "playlist_picker_label") => "Choose a playlist, then select Add:",
        (true, "playlist_new_btn") => "Playlist Baru...",
        (false, "playlist_new_btn") => "New Playlist...",
        (true, "playlist_new_title") => "Playlist Baru",
        (false, "playlist_new_title") => "New Playlist",
        (true, "playlist_name_label") => "Nama playlist:",
        (false, "playlist_name_label") => "Playlist name:",
        (true, "playlist_add_ok") => "Tambah",
        (false, "playlist_add_ok") => "Add",
        (true, "playlist_cancel") => "Batal",
        (false, "playlist_cancel") => "Cancel",
        (true, "playlist_store_empty") => "Belum ada playlist. Pilih Playlist Baru untuk membuatnya.",
        (false, "playlist_store_empty") => "No playlists yet. Choose New Playlist to create one.",
        (true, "playlist_select_first") => "Pilih lagu atau album dulu.",
        (false, "playlist_select_first") => "Select a song or album first.",
        (true, "playlist_manager_title") => "Playlist Saya",
        (false, "playlist_manager_title") => "My Playlists",
        (true, "playlist_list_label") => "Daftar playlist:",
        (false, "playlist_list_label") => "Playlists:",
        (true, "playlist_items_label") => "Isi playlist:",
        (false, "playlist_items_label") => "Playlist contents:",
        (true, "playlist_play_all") => "Putar Semua",
        (false, "playlist_play_all") => "Play All",
        (true, "playlist_play_single") => "Putar Ini Saja",
        (false, "playlist_play_single") => "Play This Only",
        (true, "playlist_remove_item") => "Hapus Item",
        (false, "playlist_remove_item") => "Remove Item",
        (true, "playlist_move_up") => "Naik",
        (false, "playlist_move_up") => "Move Up",
        (true, "playlist_move_down") => "Turun",
        (false, "playlist_move_down") => "Move Down",
        (true, "playlist_rename_btn") => "Ganti Nama Playlist...",
        (false, "playlist_rename_btn") => "Rename Playlist...",
        (true, "playlist_delete_btn") => "Hapus Playlist",
        (false, "playlist_delete_btn") => "Delete Playlist",
        (true, "playlist_close") => "Tutup",
        (false, "playlist_close") => "Close",
        (true, "playlist_name_empty") => "Nama playlist tidak boleh kosong.",
        (false, "playlist_name_empty") => "Playlist name cannot be empty.",
        (true, "playlist_name_duplicate") => "Nama playlist sudah dipakai.",
        (false, "playlist_name_duplicate") => "That playlist name is already used.",
        (true, "playlist_name_toolong") => "Nama playlist maksimal 60 karakter.",
        (false, "playlist_name_toolong") => "Playlist name is limited to 60 characters.",
        (true, "playlist_empty_items") => "Playlist ini masih kosong.",
        (false, "playlist_empty_items") => "This playlist is still empty.",
        (true, "playlist_loading") => "Memuat isi playlist...",
        (false, "playlist_loading") => "Loading playlist...",
        (true, "playlist_ok") => "Ya",
        (false, "playlist_ok") => "Yes",
        (true, "playlist_no") => "Tidak",
        (false, "playlist_no") => "No",
        (true, "playlist_delete_title") => "Hapus Playlist",
        (false, "playlist_delete_title") => "Delete Playlist",
        (true, "loading_album_play") => "Memuat lagu album...",
        (false, "loading_album_play") => "Loading album tracks...",
        (true, "playing_album") => "Memutar album",
        (false, "playing_album") => "Playing album",
        (true, "menu_sort_filter") => "Urutkan / Saring",
        (false, "menu_sort_filter") => "Sort / Filter",
        (true, "sort_relevance") => "Relevansi",
        (false, "sort_relevance") => "Relevance",
        (true, "sort_newest") => "Terbaru",
        (false, "sort_newest") => "Newest",
        (true, "sort_oldest") => "Terlama",
        (false, "sort_oldest") => "Oldest",
        (true, "sort_dur_short") => "Durasi terpendek",
        (false, "sort_dur_short") => "Shortest duration",
        (true, "sort_dur_long") => "Durasi terpanjang",
        (false, "sort_dur_long") => "Longest duration",
        (true, "time_all") => "Semua waktu",
        (false, "time_all") => "All time",
        (true, "time_week") => "Seminggu terakhir",
        (false, "time_week") => "Last week",
        (true, "time_month") => "Sebulan terakhir",
        (false, "time_month") => "Last month",
        (true, "time_year") => "Setahun terakhir",
        (false, "time_year") => "Last year",
        (true, "menu_history") => "Riwayat",
        (false, "menu_history") => "History",
        (true, "history_title") => "Riwayat",
        (false, "history_title") => "History",
        (true, "history_empty") => "Belum ada riwayat.",
        (false, "history_empty") => "No history yet.",
        (true, "history_list_label") => "Daftar riwayat:",
        (false, "history_list_label") => "History list:",
        (true, "history_play") => "Putar",
        (false, "history_play") => "Play",
        (true, "history_remove") => "Hapus",
        (false, "history_remove") => "Delete",
        (true, "history_clear") => "Bersihkan riwayat",
        (false, "history_clear") => "Clear history",
        (true, "history_clear_confirm") => "Hapus semua riwayat?",
        (false, "history_clear_confirm") => "Delete all history?",
        (true, "history_close") => "Tutup",
        (false, "history_close") => "Close",
        (true, "update_available_title") => "Pembaruan Tersedia",
        (false, "update_available_title") => "Update Available",
        (true, "update_notes_label") => "Catatan rilis:",
        (false, "update_notes_label") => "Release notes:",
        (true, "update_install_btn") => "Unduh & Pasang",
        (false, "update_install_btn") => "Download & Install",
        (true, "update_later_btn") => "Nanti",
        (false, "update_later_btn") => "Later",
        (true, "update_installing") => "Pembaruan siap, memulai ulang aplikasi...",
        (false, "update_installing") => "Update ready, restarting the app...",
        (true, "update_checking") => "Memeriksa pembaruan...",
        (false, "update_checking") => "Checking for updates...",
        (true, "v2_notice_title") => "Selamat datang di Vid-Access",
        (false, "v2_notice_title") => "Welcome to Vid-Access",
        (true, "ok_btn") => "OK",
        (false, "ok_btn") => "OK",
        (_, _) => "",
    }
}

pub fn status_found(lang: &str, n: usize) -> String {
    if lang == "en" {
        format!("Found {n} results.")
    } else {
        format!("Ditemukan {n} hasil.")
    }
}

pub fn download_label(lang: &str, fmt: &str, quality: &str, pitch: i32) -> String {
    if pitch != 0 {
        let sign = if pitch > 0 { "+" } else { "" };
        if lang == "en" {
            format!("Download {fmt} - {quality} [Pitch: {sign}{pitch}]")
        } else {
            format!("Unduh {fmt} - {quality} [Nada: {sign}{pitch}]")
        }
    } else if lang == "en" {
        format!("Download {fmt} - {quality}")
    } else {
        format!("Unduh {fmt} - {quality}")
    }
}

pub fn download_error(lang: &str, detail: &str) -> String {
    if lang == "en" {
        format!("Download failed: {detail}")
    } else {
        format!("Gagal mengunduh: {detail}")
    }
}

pub fn search_error(lang: &str, detail: &str) -> String {
    if lang == "en" {
        format!("Search failed: {detail}")
    } else {
        format!("Pencarian gagal: {detail}")
    }
}

pub fn player_not_ready(lang: &str) -> &'static str {
    if lang == "en" {
        "Player will be added in the next stage."
    } else {
        "Pemutar akan hadir di tahap berikutnya."
    }
}

pub fn playlist_not_ready(lang: &str) -> &'static str {
    if lang == "en" {
        "Playlist features will be added in a later stage."
    } else {
        "Fitur playlist akan hadir di tahap berikutnya."
    }
}

pub fn audio_output_lost(lang: &str, name: &str, fallback: &str) -> String {
    if lang == "en" {
        format!("Audio device {name} disconnected. Switching to {fallback}.")
    } else {
        format!("Perangkat audio {name} terputus. Beralih ke {fallback}.")
    }
}

pub fn audio_output_changed(lang: &str, label: &str) -> String {
    if lang == "en" {
        format!("Audio output: {label}")
    } else {
        format!("Output audio: {label}")
    }
}

pub fn mode_switched(lang: &str, mode_label: &str) -> String {
    if lang == "en" {
        format!("Search mode switched to: {mode_label}")
    } else {
        format!("Mode pencarian dialihkan ke: {mode_label}")
    }
}

pub fn pitch_label(lang: &str, v: i32) -> String {
    if v == 0 {
        return t(lang, "pitch_normal").to_string();
    }
    if lang == "en" {
        if v > 0 {
            format!("+{v} (Pitch Up {v})")
        } else {
            format!("{v} (Pitch Down {})", v.abs())
        }
    } else if v > 0 {
        format!("+{v} (Naik {v})")
    } else {
        format!("{v} (Turun {})", v.abs())
    }
}

pub fn link_copied(lang: &str) -> &'static str {
    if lang == "en" { "Link copied." } else { "Link disalin." }
}

pub fn folder_changed(lang: &str, path: &str) -> String {
    if lang == "en" {
        format!("Download folder: {path}")
    } else {
        format!("Folder penyimpanan: {path}")
    }
}

pub fn update_not_ready_text(lang: &str) -> &'static str {
    if lang == "en" {
        "Automatic update checking will be added in the final stage. For now, updates are installed by replacing the application file."
    } else {
        "Pemeriksaan pembaruan otomatis akan hadir di tahap akhir. Untuk sementara, pembaruan dipasang dengan mengganti file aplikasi."
    }
}

pub fn help_text(lang: &str) -> &'static str {
    if lang == "en" {
        "MAIN FEATURES:\n- Playback: Putar plays the selected video/song; right-click the list (or press the Application key) for Play Video / Play Audio Only, Copy Link, Search Mode, Settings, Format, Quality, Transpose, and Info.\n- Search Mode: Single or Full Album via the right-click menu or Ctrl+M.\n- Formats: MP4 video, MP3 audio, WAV PCM (16-bit CD and 24-bit Hi-Res).\n- Playlist: use the Add to Playlist button or the My Playlists button.\n\nPLAYER SHORTCUTS (mpv window):\n- 1 / 2 / 3 : Transpose down / normal / up\n- S / D / F : Slow 0.5x / Normal 1x / Fast 2x\n- Space : Play / Pause\n- Right/Left arrow : Seek 5 seconds\n- Up/Down arrow : Volume\n- [ / ] : A-B loop\n- \\ : Clear loop\n- R : Repeat track/album\n- G / A : Next / Previous track\n- H : Read shortcut help\n- Esc / Q : Close player\n\nMAIN SHORTCUTS:\n- Down arrow in the search box: jump to the results list\n- Enter on a result: play it\n- Right-click / Application key on the list: context menu"
    } else {
        "FITUR UTAMA:\n- Pemutaran: tombol Putar memutar video/lagu terpilih; klik kanan daftar (atau tombol Aplikasi) untuk Putar Video / Putar Audio Saja, Salin Link, Mode Pencarian, Pengaturan, Format, Kualitas, Transpose, dan Info.\n- Mode Pencarian: Lagu Tunggal atau Album Lengkap lewat menu klik kanan atau Ctrl+M.\n- Format: video MP4, audio MP3, WAV PCM (16-bit CD dan 24-bit Hi-Res).\n- Playlist: pakai tombol Tambah ke Playlist dan tombol Playlist Saya.\n\nPINTASAN PEMUTAR (jendela mpv):\n- 1 / 2 / 3 : Transpose turun / normal / naik\n- S / D / F : Lambat 0,5x / Normal 1x / Cepat 2x\n- Spasi : Putar / jeda\n- Panah kanan/kiri : Maju / mundur 5 detik\n- Panah atas/bawah : Volume\n- Kurung siku buka/tutup : Loop A-B\n- Garis miring terbalik : Batalkan loop\n- R : Ulangi lagu/album\n- G / A : Lagu berikutnya / sebelumnya\n- H : Bacakan bantuan pintasan\n- Esc / Q : Tutup pemutar\n\nPINTASAN UTAMA:\n- Panah bawah di kotak cari: pindah ke daftar hasil\n- Enter pada hasil: putar\n- Klik kanan / tombol Aplikasi pada daftar: menu konteks"
    }
}

pub fn about_text(lang: &str) -> String {
    if lang == "en" {
        format!("{}\n\nA super lightweight and accessible application to search, play, and download video and audio from YouTube and other platforms.\n\nCreator: Ajang Berbagi", crate::identity::APP_DISPLAY_NAME)
    } else {
        format!("{}\n\nAplikasi super ringan dan aksesibel (ramah pembaca layar) untuk mencari, memutar, dan mengunduh video serta audio dari YouTube dan platform lainnya.\n\nPembuat: Ajang Berbagi", crate::identity::APP_DISPLAY_NAME)
    }
}

pub fn donate_text(lang: &str) -> &'static str {
    if lang == "en" {
        "Support the continuous development of this application by donating.\n\nGoPay: 085883879200\nName: Mahfud PG\n\nThank you very much for your support!"
    } else {
        "Dukung terus pengembangan aplikasi ini dengan memberikan donasi seikhlasnya.\n\nGoPay: 085883879200\nAtas nama: Mahfud PG\n\nTerima kasih banyak atas dukungan Anda!"
    }
}

// ---------- playlist messages ----------
pub fn playlist_added(lang: &str, n: usize, name: &str) -> String {
    if lang == "en" {
        if n == 1 {
            format!("1 item added to {name}.")
        } else {
            format!("{n} items added to {name}.")
        }
    } else if n == 1 {
        format!("1 item ditambahkan ke {name}.")
    } else {
        format!("{n} item ditambahkan ke {name}.")
    }
}

pub fn playlist_duplicates(lang: &str, n: usize, name: &str) -> String {
    if lang == "en" {
        format!("{n} items skipped because they already exist in {name}.")
    } else {
        format!("{n} item dilewati karena sudah ada di {name}.")
    }
}

pub fn playlist_nothing_added(lang: &str) -> &'static str {
    if lang == "en" { "No new items to add." } else { "Tidak ada item baru untuk ditambahkan." }
}

pub fn playlist_created(lang: &str, name: &str) -> String {
    if lang == "en" {
        format!("Playlist {name} created.")
    } else {
        format!("Playlist {name} dibuat.")
    }
}

pub fn playlist_deleted(lang: &str, name: &str) -> String {
    if lang == "en" {
        format!("Playlist {name} deleted.")
    } else {
        format!("Playlist {name} dihapus.")
    }
}

pub fn playlist_renamed(lang: &str, name: &str) -> String {
    if lang == "en" {
        format!("Playlist renamed to {name}.")
    } else {
        format!("Playlist diganti nama menjadi {name}.")
    }
}

pub fn playlist_item_moved(lang: &str, pos: usize, total: usize) -> String {
    if lang == "en" {
        format!("Moved to position {pos} of {total}.")
    } else {
        format!("Dipindah ke posisi {pos} dari {total}.")
    }
}

pub fn playlist_item_removed(lang: &str, left: usize) -> String {
    if lang == "en" {
        format!("Item removed. {left} items left.")
    } else {
        format!("Item dihapus. Sisa {left} item.")
    }
}

pub fn playlist_count(lang: &str, n: usize) -> String {
    if lang == "en" {
        format!("{n} items")
    } else {
        format!("{n} item")
    }
}

pub fn playlist_label(lang: &str, name: &str, n: usize) -> String {
    format!("{name} ({})", playlist_count(lang, n))
}

pub fn playlist_count_in(lang: &str, name: &str, n: usize) -> String {
    if lang == "en" {
        format!("{name}: {n} items")
    } else {
        format!("{name}: {n} item")
    }
}

pub fn playlist_delete_confirm(lang: &str, name: &str, n: usize) -> String {
    if lang == "en" {
        format!("Delete playlist {name} with {n} items?")
    } else {
        format!("Hapus playlist {name} beserta {n} item di dalamnya?")
    }
}

pub fn playlist_album_item(lang: &str, title: &str, count: i64) -> String {
    if lang == "en" {
        format!("Album: {title} ({count} tracks)")
    } else {
        format!("Album: {title} ({count} lagu)")
    }
}

pub fn playlist_album_item_unknown(lang: &str, title: &str) -> String {
    if lang == "en" {
        format!("Album: {title}")
    } else {
        format!("Album: {title}")
    }
}

pub fn playing_playlist(lang: &str, name: &str) -> String {
    if lang == "en" {
        format!("Playing playlist: {name}")
    } else {
        format!("Memutar playlist: {name}")
    }
}

pub fn playlist_play_failed(lang: &str, err: &str) -> String {
    if lang == "en" {
        format!("Could not play playlist: {err}")
    } else {
        format!("Gagal memutar playlist: {err}")
    }
}

pub fn playlist_save_failed(lang: &str, err: &str) -> String {
    if lang == "en" {
        format!("Could not save playlist: {err}")
    } else {
        format!("Gagal menyimpan playlist: {err}")
    }
}

pub fn playlist_name_error(lang: &str, code: &str) -> String {
    let key = match code {
        "duplicate" => "playlist_name_duplicate",
        "toolong" => "playlist_name_toolong",
        _ => "playlist_name_empty",
    };
    t(lang, key).to_string()
}

pub fn playlist_rename_title(lang: &str) -> &'static str {
    if lang == "en" { "Rename Playlist" } else { "Ganti Nama Playlist" }
}

pub fn play_failed(lang: &str, detail: &str) -> String {
    if lang == "en" {
        format!("Could not play: {detail}")
    } else {
        format!("Gagal memutar: {detail}")
    }
}

pub fn playing_album(lang: &str, name: &str) -> String {
    if lang == "en" {
        format!("Playing album: {name}")
    } else {
        format!("Memutar album: {name}")
    }
}

pub fn retry_playing(lang: &str) -> &'static str {
    if lang == "en" {
        "Playback failed, retrying..."
    } else {
        "Pemutaran gagal, mencoba ulang..."
    }
}

pub fn album_load_failed(lang: &str, detail: &str) -> String {
    if lang == "en" {
        format!("Could not load album: {detail}")
    } else {
        format!("Gagal memuat album: {detail}")
    }
}

pub fn play_album_failed(lang: &str, detail: &str) -> String {
    if lang == "en" {
        format!("Could not play album: {detail}")
    } else {
        format!("Gagal memutar album: {detail}")
    }
}

pub fn queued_msg(lang: &str, n: usize) -> String {
    if lang == "en" {
        format!("Added to download queue (Total: {n} tasks)")
    } else {
        format!("Ditambahkan ke antrean unduhan (Total: {n} tugas)")
    }
}

pub fn queue_finished(lang: &str, ok: usize, failed: usize, details: &str) -> String {
    let details = details.trim();
    if lang == "en" {
        if details.is_empty() {
            format!("Finished: {ok} succeeded, {failed} failed.")
        } else {
            format!("Finished: {ok} succeeded, {failed} failed. {details}")
        }
    } else if details.is_empty() {
        format!("Selesai: {ok} berhasil, {failed} gagal.")
    } else {
        format!("Selesai: {ok} berhasil, {failed} gagal. {details}")
    }
}

pub fn setup_title(lang: &str) -> &'static str {
    if lang == "en" {
        "Preparing components"
    } else {
        "Menyiapkan komponen"
    }
}

pub fn setup_preparing(lang: &str) -> &'static str {
    if lang == "en" {
        "Preparing the application components for first use..."
    } else {
        "Menyiapkan komponen aplikasi untuk pemakaian pertama..."
    }
}

pub fn setup_extracting(lang: &str, name: &str, idx: usize, total: usize, pct: u32) -> String {
    if lang == "en" {
        format!("Extracting {name} ({idx}/{total}) — {pct}%")
    } else {
        format!("Mengekstrak {name} ({idx}/{total}) — {pct}%")
    }
}

pub fn setup_ready(lang: &str) -> &'static str {
    if lang == "en" {
        "Components are ready."
    } else {
        "Komponen siap."
    }
}

pub fn setup_failed(lang: &str, err: &str) -> String {
    if lang == "en" {
        format!("Could not prepare the components: {err}")
    } else {
        format!("Gagal menyiapkan komponen: {err}")
    }
}

pub fn setup_retry(lang: &str) -> &'static str {
    if lang == "en" {
        "Retry"
    } else {
        "Coba Lagi"
    }
}

pub fn setup_quit(lang: &str) -> &'static str {
    if lang == "en" {
        "Quit"
    } else {
        "Keluar"
    }
}

pub fn mpv_missing(lang: &str) -> &'static str {
    if lang == "en" {
        "mpv.exe not found"
    } else {
        "mpv.exe tidak ditemukan"
    }
}

pub fn mpv_start_failed(lang: &str, detail: &str) -> String {
    if lang == "en" {
        format!("Failed to start MPV: {detail}")
    } else {
        format!("Gagal menjalankan MPV: {detail}")
    }
}

pub fn album_no_id(lang: &str) -> &'static str {
    if lang == "en" {
        "album has no ID"
    } else {
        "album tidak memiliki ID"
    }
}

pub fn dl_mkdir_failed(lang: &str, detail: &str) -> String {
    if lang == "en" {
        format!("could not create folder: {detail}")
    } else {
        format!("folder gagal dibuat: {detail}")
    }
}

pub fn dl_failed_generic(lang: &str) -> &'static str {
    if lang == "en" {
        "download failed"
    } else {
        "proses gagal"
    }
}

pub fn dl_spawn_failed(lang: &str, detail: &str) -> String {
    if lang == "en" {
        format!("could not start yt-dlp: {detail}")
    } else {
        format!("yt-dlp gagal dijalankan: {detail}")
    }
}

pub fn dl_invalid_media(lang: &str, file: &str) -> String {
    if lang == "en" {
        format!("media file is invalid or incomplete: {file}")
    } else {
        format!("file media tidak valid atau tidak utuh: {file}")
    }
}

// ---------- sort / filter / history messages ----------
pub fn sort_applied(lang: &str, label: &str, n: usize) -> String {
    if lang == "en" {
        format!("Sorted: {label}, {n} results.")
    } else {
        format!("Diurutkan: {label}, {n} hasil.")
    }
}

pub fn filter_applied(lang: &str, label: &str, n: usize) -> String {
    if lang == "en" {
        format!("Filtered: {label}, {n} results.")
    } else {
        format!("Disaring: {label}, {n} hasil.")
    }
}

pub fn history_cleared(lang: &str) -> &'static str {
    if lang == "en" {
        "History cleared."
    } else {
        "Riwayat dibersihkan."
    }
}

pub fn history_removed(lang: &str) -> &'static str {
    if lang == "en" {
        "History entry deleted."
    } else {
        "Entri riwayat dihapus."
    }
}

/// Relative time for a history row ("baru saja", "5 menit lalu", ...).
pub fn history_ago(lang: &str, secs: i64) -> String {
    let s = secs.max(0);
    let en = lang == "en";
    let one = |n: i64, id_unit: &str, en_unit: &str| -> String {
        if en {
            if n == 1 { format!("1 {en_unit} ago") } else { format!("{n} {en_unit}s ago") }
        } else {
            format!("{n} {id_unit} lalu")
        }
    };
    if s < 60 {
        if en { "just now".to_string() } else { "baru saja".to_string() }
    } else if s < 3_600 {
        one(s / 60, "menit", "minute")
    } else if s < 86_400 {
        one(s / 3_600, "jam", "hour")
    } else if s < 7 * 86_400 {
        one(s / 86_400, "hari", "day")
    } else if s < 30 * 86_400 {
        one(s / (7 * 86_400), "minggu", "week")
    } else if s < 365 * 86_400 {
        one(s / (30 * 86_400), "bulan", "month")
    } else {
        one(s / (365 * 86_400), "tahun", "year")
    }
}

// ---------- updater / v2 notice ----------
pub fn update_available_msg(lang: &str, tag: &str, current: &str) -> String {
    if lang == "en" {
        format!("Update available: v{tag} (you are on v{current}).")
    } else {
        format!("Pembaruan tersedia: v{tag} (Anda memakai v{current}).")
    }
}

pub fn update_available_body(lang: &str, tag: &str, current: &str) -> String {
    if lang == "en" {
        format!("Version v{tag} is available. You are on v{current}.")
    } else {
        format!("Versi v{tag} tersedia. Anda memakai v{current}.")
    }
}

pub fn download_status(lang: &str, pct: u32, bytes: u64) -> String {
    if pct > 0 {
        if lang == "en" {
            format!("Downloading update... {pct}%")
        } else {
            format!("Mengunduh pembaruan... {pct}%")
        }
    } else {
        let mb = bytes as f64 / (1024.0 * 1024.0);
        if lang == "en" {
            format!("Downloading update... {mb:.1} MB")
        } else {
            format!("Mengunduh pembaruan... {mb:.1} MB")
        }
    }
}

pub fn update_uptodate(lang: &str, current: &str) -> String {
    if lang == "en" {
        format!("You are on the latest version (v{current}).")
    } else {
        format!("Aplikasi sudah versi terbaru (v{current}).")
    }
}

pub fn update_check_failed(lang: &str, detail: &str) -> String {
    if lang == "en" {
        format!("Could not check for updates: {detail}")
    } else {
        format!("Gagal memeriksa pembaruan: {detail}")
    }
}

pub fn update_download_failed(lang: &str, detail: &str) -> String {
    if lang == "en" {
        format!("Could not download the update: {detail}")
    } else {
        format!("Gagal mengunduh pembaruan: {detail}")
    }
}

pub fn update_install_failed(lang: &str, detail: &str) -> String {
    if lang == "en" {
        format!("Could not apply the update: {detail}")
    } else {
        format!("Gagal memasang pembaruan: {detail}")
    }
}

pub fn update_default_notes(lang: &str) -> &'static str {
    if lang == "en" {
        "A new version is available."
    } else {
        "Pembaruan versi baru tersedia."
    }
}

pub fn v2_notice_text(lang: &str) -> String {
    if lang == "en" {
        format!(
            "Starting with this version the app is called {name}. All your settings, playlists, and audio output stay the same. New downloads will be saved in the Downloads\\{name} folder. Old downloads stay in the Downloads\\vid downloader folder and are not moved.

Press OK to start.",
            name = crate::identity::APP_DISPLAY_NAME
        )
    } else {
        format!(
            "Mulai versi ini aplikasi bernama {name}. Semua setelan, playlist, dan output audio Anda tetap sama. Unduhan baru akan disimpan di folder Downloads\\{name}. Unduhan lama tetap di folder Downloads\\vid downloader dan tidak dipindahkan.

Tekan OK untuk mulai.",
            name = crate::identity::APP_DISPLAY_NAME
        )
    }
}

pub fn v2_notice_speak(lang: &str) -> &'static str {
    if lang == "en" {
        "The app is now called Vid-Access. Your settings, playlists, and audio output stay the same. New downloads go to the Downloads Vid-Access folder. Old downloads stay where they are."
    } else {
        "Aplikasi sekarang bernama Vid-Access. Setelan, playlist, dan output audio Anda tetap sama. Unduhan baru disimpan di folder Downloads Vid-Access. Unduhan lama tetap di folder lamanya."
    }
}
