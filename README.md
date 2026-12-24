# Perepet

**Perepet** adalah aplikasi desktop pet pixel-art yang super ringan untuk Windows 10/11 — hidup langsung di atas taskbar dengan gaya cozy retro.

## Fitur Utama
- **Ultra-Ringan (Pure Native Rust + Win32 Layered Window):** ~530 KB `.exe` mandiri (~350 KB installer), ~3–7 MB RAM, < 0,3% CPU, tanpa WebView2 atau Chromium.
- **Koleksi Pet Pixel-Art Konsisten (`32×32 → 64×64`):** Beruang, Kucing Oren, Ulat, Kura-kura, Siput, Landak *(dan akan terus bertambah)*.
- **Multi-Pet Deploy (1 – 3 Pet Aktif):** Tampilkan beberapa pet sekaligus secara independen dan ganti karakter masing-masing lewat klik kanan.
- **3 Ukuran Pet (`S` / `M` / `L`):** Skala pixel tajam tanpa blur dan tetap menempel 0 px rata di atas taskbar.
- **Perilaku Otonom & Fisika:** Jalan santai di taskbar, duduk, tidur + Zzz, lompat, klik untuk mengelus, double-click lompat, serta drag & jatuh gravitasi kembali ke taskbar.
- **System Tray & Auto-start Windows:** Kontrol cepat dari pojok kanan taskbar (`Show/Hide`, `Reset Position`, `Pet Count`, `Pet Size`, `Startup`, `Update`, `Quit`) tanpa perlu hak Administrator.
- **1-Click Self-Update:** Cek rilis terbaru dari GitHub Releases (`latest.json`) via WinHTTP native, verifikasi SHA-256, tukar binary secara atomik, dan restart otomatis.

## Build & Rilis
Pastikan [Rust](https://rustup.rs/) (toolchain MSVC Windows) sudah terpasang:

```powershell
# Build binary portabel (src-tauri/target/release/perepet.exe)
npm run build

# Build binary + installer ringan (release/Perepet-Setup-<ver>-x64.exe)
npm run installer

# Build paket rilis lengkap (perepet.exe + installer + latest.json SHA-256)
npm run release -- --notes "Catatan rilis versi baru"
```

## Struktur Project
- `src-tauri/src/native_engine/` — Engine native Win32 (layered window, pixel renderer, behavior FSM, menu, preferensi).
- `src/assets/` — Aset sprite sheet PNG pixel-art tiap pet (di-embed langsung ke dalam binary).
- `scripts/` — Generator & validator sprite pixel-art berbasis Node.js (zero external dependencies).
