# Perepet

**Perepet** adalah aplikasi desktop pet pixel-art yang super ringan untuk **Windows 10/11 & macOS (Apple Silicon & Intel)** — hidup langsung di atas taskbar / Dock dengan gaya cozy retro.

## Fitur Utama
- **Ultra-Ringan (Pure Native Rust — Win32 di Windows, Cocoa/AppKit di macOS):** binary & installer super kecil (~600 KB – 1 MB), ~4–9 MB RAM, < 0,4% CPU, tanpa WebView2, Electron, atau Chromium.
- **Pet Pack Pixel-Art Konsisten (`32×32 → 64×64`):**
  - **Animal Pack:** Beruang, Kucing Oren, Ulat, Kura-kura, Siput, Landak.
  - **Food Pack:** Roti, Susu Karton, Telur Ceplok, Sayur (Brokoli), Kentang, Buah (Stroberi) *(dan pack lainnya akan terus bertambah)*.
- **Window-Perching Physics (Pet & Snack):** Drag pet atau lempar camilan/mainan ke tepi atas jendela aplikasi lain (browser, VSCode, Explorer/Finder, dll.) — menempel 0 px rata, ikut bergerak saat jendela dipindah, dan otomatis jatuh dengan gravitasi saat jendela ditutup/diminimize/tertutup.
- **Interaksi Sosial Antar-Pet:** Saat 2–3 pet bertemu di permukaan yang sama, mereka saling menatap, memunculkan emote hati pixel `♥`, lalu merayakannya bersama.
- **Mode Pilih & Lempar Snack / Mainan (Aim & Throw):** Klik ikon donat di popup menu (atau *Throw Snack / Toy* di System Tray / Menu Bar) untuk memilih 6 camilan/mainan (Donut, Cookie, Apple, Ball, Yarn, Star), lalu klik untuk menjatuhkan atau drag untuk melempar bebas ke mana saja.
- **Tooltip Hover & Multi-Pet Deploy (1 – 3 Pet, ukuran `S` / `M` / `L`):** Tooltip pixel muncul otomatis saat hover tombol menu, skala pixel tajam tanpa blur di HiDPI / Retina.
- **System Tray / Menu Bar, Auto-start & 1-Click Self-Update:** Kontrol cepat dari tray/menu bar, auto-start per-user tanpa hak Administrator, serta update 1-klik dari GitHub Releases (`latest.json`) dengan verifikasi SHA-256.

## Build & Rilis

### Rilis Otomatis (Windows + macOS Universal via GitHub Actions)
Push tag versi baru (misal `v0.2.0`) ke GitHub — workflow [`.github/workflows/release.yml`](.github/workflows/release.yml) akan otomatis mem-build dan meng-upload **Windows `.exe` + NSIS installer**, **macOS Universal `.dmg` (Apple Silicon M1–M4 & Intel)**, serta **`latest.json`** ke GitHub Releases:

```powershell
git tag v0.2.0
git push origin v0.2.0
```

> **Catatan macOS (Pertama Kali Buka):** Karena belum memakai sertifikat Apple Developer berbayar, saat pertama kali membuka `Perepet.app` setelah drag ke *Applications*, klik kanan `Perepet.app` → **Open** (atau jalankan `xattr -cr /Applications/Perepet.app` di Terminal sekali saja).

### Build Lokal (Windows)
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
- `src-tauri/src/native_engine/` — Engine native lintas-platform (pixel renderer, behavior FSM, menu + tooltip, preferensi, autostart, updater, Win32 & macOS backend).
- `src-tauri/macos/` — Bridge native Objective-C Cocoa/AppKit & CoreGraphics untuk macOS.
- `src/assets/` — Aset sprite sheet PNG pixel-art tiap pet (di-embed langsung ke dalam binary).
- `scripts/` — Generator sprite pixel-art, bundler Windows NSIS & macOS `.app`/`.dmg`, serta generator manifest rilis.
- `.github/workflows/release.yml` — Pipeline CI/CD build & rilis otomatis Windows + macOS Universal.
