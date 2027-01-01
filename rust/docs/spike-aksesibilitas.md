# Spike Aksesibilitas Fase 0 — Hasil

Tanggal: 29 Desember 2026.
Lingkungan: Windows 11, Rust 1.100.1. Uji lewat UIA (UI Automation) dari PowerShell, mensimulasikan apa yang dibaca NVDA.

## Kesimpulan

Framework GUI untuk v2: **eframe/egui 0.38.1 + AccessKit, renderer glow**.

Semua syarat aksesibilitas dasar terbukti bekerja: NVDA tree (UIA) berisi kontrol dengan peran dan nama yang benar, fokus awal di kotak cari, urutan Tab, panah di daftar, Enter, aktivasi tombol lewat UIA, dan tombol Tutup menutup aplikasi.

Catatan penting: uji ini memverifikasi pohon UIA dan interaksi keyboard. Pendengaran NVDA langsung (suara yang keluar) belum diuji otomatis; exe spike disediakan untuk uji dengar manual.

## Aplikasi spike: eframe/egui

Lokasi: `spike-accessibility/`. Exe siap dijalankan: `spike-accessibility\target\debug\spike-accessibility.exe`.

Isi: kotak cari, daftar 5 hasil, tombol Putar/Unduh/Tutup, teks status.

### Temuan teknis

1. Renderer default eframe 0.38.1 adalah wgpu. Di mesin ini exe langsung segfault (exit 139) saat start. Solusi: `default-features = false`, features `accesskit, glow, default_fonts, system_fonts, clipboard, links`, plus `renderer: eframe::Renderer::Glow` di `NativeOptions`. Dengan glow jalan normal.
2. API eframe 0.38 berubah: trait `eframe::App` memakai `fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame)`, bukan `update(ctx, frame)`. Panel dipanggil `CentralPanel::default().show(ui, ...)`.
3. `selectable_label` default dipetakan ke AccessKit `Role::Button` (UIA `Button` + Toggle). Perlu override:
   `resp.widget_info(|| WidgetInfo::selected(egui::Role::ListItem, true, selected, label))` → UIA `ControlType.ListItem` + Toggle.
4. Fokus awal: `request_focus()` di frame pertama tidak menempel. Yang bekerja: minta fokus sekali saat jendela pertama kali mendapat fokus (`ui.ctx().input(|i| i.focused)` dan flag `focused_once`).
5. Perubahan teks status (`ui.label`) tidak otomatis diumumkan pembaca layar karena bukan live region. Rencana: pakai `speak()` lewat `nvdaControllerClient64.dll` seperti v1.7.0 untuk pengumuman, label tetap untuk dibaca manual.

### Pohon UIA (dari `tools/dump-uia.ps1`)

Window "Vid Rust (dev)"
- Text "Vid Rust (dev)"
- Text "Cari"
- Edit (focusable, focused) — Value, Text
- Text "Hasil pencarian"
- ListItem "Lagu Satu - Artis A" — Toggle, focusable
- ListItem "Lagu Dua - Artis B" — Toggle, focusable
- ListItem "Lagu Tiga - Artis C" — Toggle, focusable
- ListItem "Video Empat - Channel D" — Toggle, focusable
- ListItem "Album Lima - Artis E" — Toggle, focusable
- Button "Putar" — Invoke
- Button "Unduh" — Invoke
- Button "Tutup" — Invoke
- Text "Status: Siap"

### Hasil uji interaksi (dari `tools/test-uia.ps1`)

- Fokus awal di dalam aplikasi: Edit (kotak cari).
- Isi kotak cari lewat ValuePattern: "lagu uji coba" terbaca di kontrol.
- Enter di kotak cari: status menjadi "Mencari: lagu uji coba".
- Urutan Tab dari kotak cari: 5 ListItem, Putar, Unduh, Tutup.
- Panah bawah di daftar: status menjadi "Dipilih: Lagu Dua - Artis B".
- Enter di daftar: status menjadi "Memutar: Lagu Dua - Artis B".
- Tombol Putar lewat InvokePattern UIA: "Memutar: Lagu Dua - Artis B".
- Item daftar terbaca sebagai ListItem: ya.
- Tombol Tutup lewat UIA: proses keluar.
- Toggle item (dari `tools/probe-toggle.ps1`): state Off → On saat dipilih, item lain Off, status ikut berubah.

## Aplikasi spike: Win32 native controls

Lokasi: `spike-win32/`. Membuat EDIT, LISTBOX, BUTTON native plus akselerator Enter.

Hasil pengukuran tidak konklusif: lewat harness UIA PowerShell yang sama, semua kontrol Win32 muncul sebagai `ControlType.Pane` tanpa pattern, dan akses child MSAA gagal dengan "Value does not fall within the expected range". Tetapi kontrol WinForms standar (Button, TextBox) di mesin ini menunjukkan hal yang sama persis lewat harness tersebut, jadi ini keterbatasan pengukuran, bukan bukti bahwa kontrol native tidak terbaca NVDA.

Karena itu Win32 + AccessKit (pola WinRust yang sudah terbukti di mesin ini) tetap dipertahankan sebagai cadangan, bukan pilihan utama.

## Tindak lanjut sebelum/selama Fase 1

- Uji dengar manual dengan NVDA pada exe spike (pengguna).
- Tambah peran kontainer `List` untuk daftar hasil agar NVDA mengumumkan "daftar, 1 dari 5" (saat ini item sudah ListItem, kontainer belum).
- Daftar harus SATU perhentian Tab dengan panah di dalam (roving focus), bukan satu Tab per item seperti di spike. Urutan lengkap jendela utama ada di rencana bagian 12.
- Tombol nonaktif (Putar dan Tambah ke Playlist sebelum ada pilihan) harus dilewati Tab.
- Pastikan setiap pengumuman memakai `speak()` (nvdaControllerClient64.dll), bukan hanya label yang berubah.
- Terapkan pola akses yang sama untuk dialog (popup tautan, playlist, konfirmasi update): nama dialog, fokus awal, urutan tombol.

## Cara menjalankan ulang uji

```bash
cd "E:/projek hermes/vid-downloader-rs/spike-accessibility"
cargo build
./target/debug/spike-accessibility.exe          # jalankan (biarkan terbuka)
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "tools/dump-uia.ps1" -OutFile "uia-egui.txt"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "tools/test-uia.ps1" -OutFile "uia-egui-interaksi.txt"
```

Skrip uji memeriksa dulu jendela yang sedang foreground; jika bukan aplikasi kita, pengiriman tombol dilewati supaya tidak mengetik ke aplikasi lain.
