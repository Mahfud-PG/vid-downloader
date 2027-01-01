# Revisi 2 — Umpan balik (Enter, batas navigasi daftar, status "checked")

Tanggal: 29 Desember 2026.

## 1. Enter kadang harus dua kali

- Analisis: setiap item daftar sebelumnya dilaporkan dengan status `WidgetInfo::selected(...)` yang oleh egui dipetakan ke properti AccessKit "toggled". Di UIA, item punya pola Toggle, sehingga NVDA membacanya sebagai "checked/unchecked" dan aksi Enter bisa jatuh sebagai toggle, bukan aktivasi. Setelah itu baru Enter berikutnya memutar.
- Perbaikan (`main.rs`): item sekarang memakai `WidgetInfo::labeled(Role::ListItem, ...)` plus `accesskit_node_builder(...).set_selected(selected)`. Hasilnya di UIA hanya ada pola SelectionItem (tanpa Toggle), mirip QListWidget v1.7.0.
- Tambahan: klik ganda pada item juga memutar (di v1.7.0 `itemActivated` bereaksi pada Enter dan klik ganda).
- Uji: fokus item lewat panah, lalu Enter → mpv muncul; ditutup lewat IPC, Enter lagi tanpa memindahkan fokus → mpv muncul; 4 putaran berturut-turut berhasil semua (tools/probe-enter-repeat.ps1). Sebelum perbaikan, uji pada build yang sama sekali belum bersih pernah gagal pada Enter ke-3 karena mpv lama belum benar-benar berhenti saat Enter dikirim.

## 2. Navigasi panah tidak punya batas (item 1 ↔ item 50)

- Penyebab: kode lama memakai siklus `(i + 1) % n` dan `(i - 1 + n) % n`.
- Perbaikan: panah bawah berhenti di item terakhir, panah atas berhenti di item pertama (tidak berputar), sama seperti v1.7.0.
- Uji: pada item pertama, panah atas tetap di item pertama. Dengan pencarian URL yang menghasilkan 1 item, panah atas dan bawah tetap di item itu.

## 3. "Checked" di setiap video

- Ini gejala yang sama dengan nomor 1: item diekspos sebagai toggle. Setelah perbaikan nomor 1, item hanya punya pola SelectionItem.
- Bukti UIA: `Pattern item pertama: SelectionItem`; `SelectionItemPattern ada: True`; tidak ada TogglePattern/status checked lagi. NVDA akan mengumumkan item sebagai item daftar terpilih/tidak, bukan "checked".

## Sisa

- Menu konteks/pengaturan, Putar Audio Saja, Putar Album, playlist, antrean unduhan, seleksi ganda.
