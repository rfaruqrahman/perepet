# Perepet

**Perepet** adalah aplikasi desktop pet pixel-art yang super ringan untuk Windows 10/11 — hidup langsung di atas taskbar dengan gaya cozy retro.

## Fitur Utama
- **Ultra-Ringan (Pure Native Rust + Win32 Layered Window):** ~380 KB `.exe` mandiri, ~3–7 MB RAM, < 0,3% CPU, tanpa WebView2 atau Chromium.
- **Koleksi Pet Pixel-Art Konsisten (`32×32 → 64×64`):** Beruang, Kucing Oren, Ulat, Kura-kura, Siput, Landak *(dan akan terus bertambah)*.
- **Multi-Pet Deploy (1 – 3 Pet Aktif):** Tampilkan beberapa pet sekaligus secara independen dan ganti karakter masing-masing lewat klik kanan.
- **3 Ukuran Pet (`S` / `M` / `L`):** Skala pixel tajam tanpa blur dan tetap menempel 0 px rata di atas taskbar.
- **Perilaku Otonom & Fisika:** Jalan santai di taskbar, duduk, tidur + Zzz, lompat, klik untuk mengelus, double-click lompat, serta drag & jatuh gravitasi kembali ke taskbar.

## Build Lokal
Pastikan [Rust](https://rustup.rs/) (toolchain MSVC Windows) sudah terpasang, lalu jalankan:

```powershell
npm run build
```
atau langsung lewat Cargo:
```powershell
cargo build --release --manifest-path src-tauri/Cargo.toml
```

Hasil build mandiri tersedia di `src-tauri/target/release/perepet.exe`.

## Struktur Project
- `src-tauri/src/native_engine/` — Engine native Win32 (layered window, pixel renderer, behavior FSM, menu, preferensi).
- `src/assets/` — Aset sprite sheet PNG pixel-art tiap pet (di-embed langsung ke dalam binary).
- `scripts/` — Generator & validator sprite pixel-art berbasis Node.js (zero external dependencies).
