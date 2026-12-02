# ngx-inspector

**Modern Windows 11 Aero frontend for NVIDIA Profile Inspector, per-game driver profiles, automatic PC game scanning, official NVIDIA/DLSS binary management, and DLSS 5 Neural Rendering override stacks — powered by a native Rust (Tauri v2) desktop backend.**

---

## Highlights (v0.7.0 — Multi-Drive Parallel Streaming Scanner, Built-In App Updater, 4K Real-Time DPI & True OLED / Aero Mica)

- **Multi-Drive Parallel Game Scanner + Real-Time Streaming**: Spawns one dedicated scanner thread per physical drive (`C:`, `F:`, `G:`, NAS) so fast NVMe SSDs never wait on slow HDDs while strictly serializing reads per drive to eliminate HDD head thrashing, streaming each discovered game to your library immediately as its folder is scanned.
- **Built-In `main` Release Self-Updater & Streamlined NSIS Setup**: Checks `ARS-Nova401/ngx-inspector/releases` for newer builds and downloads + launches the matching Setup or Portable `.exe`. The Windows installer now includes optional **Create Desktop Shortcut** and **Start ngx-inspector after installation** prompts.
- **Real-Time 4K / High-DPI Monitor Detection, True `#000000` OLED & Aero Glass**: Reports real physical monitor resolution (`3840×2160 · 4K UHD`), OS scale factor, and live viewport dimensions without double-scaling WebView2 DPI, pairs true pitch-black `#000000` OLED Obsidian surfaces with Aero Slate and Warm Graphite, and drives Windows 11 DWM Mica / Desktop Acrylic (`DWMWA_SYSTEMBACKDROP_TYPE`).
- **6-Step Verified DLSS 5 Neural Rendering Workflow (64-bit & 32-bit Games)**: Inspects PE executable bitness (`x64` vs `x86`), auto-downloads upstream GitHub packages, backs up vanilla files, deploys ReShade + `dlss5-feed` + shaders + `nvngx_dlssnr.dll` (including out-of-process `host64\` neural host for 32-bit titles), and verifies disk integrity. [Support matrix, package versions and runtime checks](docs/installer-compatibility.md)
- **On-Demand UAC Driver Elevation & Real `nvidia-smi` VRAM Telemetry**: Runs as standard user (`asInvoker`) and requests Windows UAC elevation only when writing global NVIDIA DRS `.nip` profiles via `Orbmu2k/nvidiaProfileInspector`, while reporting real GPU VRAM capacity (`8 GB`–`32+ GB`), clocks, temperatures, and power.

---

## Download Prebuilt `.exe` or Build From Source

### Option 1: Download Prebuilt Windows x64 `.exe`
Grab the latest verified release from **[GitHub Releases](https://github.com/ARS-Nova401/ngx-inspector/releases/latest)**:
- **`ngx-inspector-v0.7.0-win64-portable.exe`** — Single standalone executable; stores all state, backups, and cached DLLs in `./portable_data/` with zero Windows Registry changes.
- **`ngx-inspector-v0.7.0-win64-setup.exe`** — Clean user-scope Windows installer (`%LOCALAPPDATA%\Programs\ngx-inspector`) with Desktop Shortcut & Launch-After-Install prompts, Start Menu shortcut, and `Uninstall.exe` (no UAC admin prompt on install).
- **`SHA256SUMS.txt`** — Checksums for independent verification.

### Option 2: Build It Yourself on Windows
Prerequisites: [Node.js LTS](https://nodejs.org/) (`winget install OpenJS.NodeJS.LTS`), [Rust](https://rustup.rs/) (`winget install Rustlang.Rustup`), and optionally [NSIS](https://nsis.sourceforge.io/) (`winget install NSIS.NSIS`).

```powershell
git clone https://github.com/ARS-Nova401/ngx-inspector.git
cd ngx-inspector
.\build-windows.ps1
```

Both `ngx-inspector-v0.7.0-win64-portable.exe` and `ngx-inspector-v0.7.0-win64-setup.exe` plus `SHA256SUMS.txt` will be created in `.\dist-release\`.

---

## License

MIT License — see [LICENSE](./LICENSE). Zero third-party proprietary DLLs are redistributed in this repository.
