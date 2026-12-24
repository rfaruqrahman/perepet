# Perepet

**Perepet** adalah aplikasi desktop pet pixel-art yang super ringan untuk **Windows 10/11 & macOS (Apple Silicon & Intel)** — hidup langsung di atas taskbar / Dock dengan gaya cozy retro.

## Fitur Utama
- **Ultra-Ringan (Pure Native Rust — Win32 di Windows, Cocoa/AppKit di macOS):** binary & installer super kecil (~650 KB – 1,4 MB), ~5–9 MB RAM, < 0,4% CPU, tanpa WebView2, Electron, atau Chromium.
- **8 Pet Pack Orisinal Pixel-Art Konsisten (`32×32 → 64×64`, 48 Karakter):**
  - **Animal Pack:** Beruang, Kucing Oren, Ulat, Kura-kura, Siput, Landak.
  - **Food Pack:** Roti, Susu Karton, Telur Ceplok, Sayur (Brokoli), Kentang, Buah (Stroberi).
  - **Fantasy Pack:** Slime, Dino, Ghost, Mushroom, Dragon, Robot.
  - **Cozy Pack:** Capybara (dengan Yuzu!), Frog, Duck, Shiba Inu, Axolotl, Penguin.
  - **Mythic Pack:** Kitsune, Phoenix, Unicorn, Yeti, Kraken, Pegasus.
  - **Ocean Pack:** Whale, Octopus, Shark, Jellyfish, Crab, Seal.
  - **Element Pack:** Ember, Droplet, Sprout, Spark, Frost, Nimbus.
  - **Space Pack:** Astronaut, Alien, UFO, Star, Saturn, Moon.
- **Pomodoro / Focus Companion + Daily Streak (`★`):** Panel fokus khusus `15m / 25m / 50m` langsung di menu klik-kanan & Tray/Menu Bar — semua pet langsung duduk tenang (0% jalan/lompat) dengan badge countdown emas, mencatat streak harian, lalu merayakan dengan emote `♥` & fanfare 8-bit saat istirahat!
- **Fisika Interaktif (Bouncy Fling, Panjat Sisi Layar, Window Perching):** Lempar pet dengan momentum memantul empuk, tonton pet memanjat tepi layar, nongkrong 0 px rata di atas jendela aplikasi terbuka, atau lempar 6 pilihan camilan/mainan dengan mode bidik bebas!
- **Multi-Pet (1–10) + Call All Pets + Follow Parade + Multi-Monitor Roaming:** Panggil semua pet lari berkerumun ke satu titik lewat tombol lonceng (`🔔`), tonton parade jalan beriringan, dan biarkan pet berjalan melintasi monitor ganda!
- **Typing Buddy Reaction, Mouse Curiosity, Day/Night Mood & Cozy 8-Bit SFX:** Pet ikut manggut halus & memunculkan kilau `✦` saat kamu mengetik (100% privat tanpa keylogger), melirik kursor, lebih mengantuk di malam hari, serta efek suara chiptune 8-bit sintesis (0 KB audio eksternal).
- **4 Ukuran (`XS`/`S`/`M`/`L`), Hover Tooltip, Autostart & 1-Click Self-Update.**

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
