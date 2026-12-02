# ngx-inspector

**Modern Windows 11 Aero frontend for NVIDIA Profile Inspector, per-game driver profiles, automatic PC game scanning, official NVIDIA/DLSS binary management, and DLSS 5 Neural Rendering override stacks — powered by a native Rust (Tauri v2) desktop backend.**

---

## Highlights (v0.6.0 — UAC Driver Elevation, Real VRAM Telemetry & Customizable Library Layout)

- **100% Pixel-Exact Desktop UI + Native Rust Speed**: Uses a lightweight native Rust (`src-tauri/`) backend with OS-native Edge WebView2 (zero bundled Chromium), green **N** desktop branding, integrated dark/light scrollbar styling, and Windows 11 DWM Dark Mode & Mica/Acrylic backdrop styling.
- **Clean First Launch & Resilient State Migration**: Starts with an empty library on fresh install, safely sanitizes cached state across Portable and Installed (`%LOCALAPPDATA%`) upgrades, and offers customizable **Workspace Width** (`Standard`, `Wide`, `Full Width`) and **Grid Density** (`Comfortable`, `Compact`, `Dense`).
- **6-Step Verified DLSS 5 Neural Rendering Workflow (64-bit & 32-bit Games)**: Inspects target PE executable bitness (`x64` vs `x86`), auto-downloads missing upstream GitHub packages, backs up vanilla files, deploys ReShade + `dlss5-feed` add-on + shaders + `nvngx_dlssnr.dll` (including out-of-process `host64\` neural host for 32-bit games like *BioShock 2 Remastered*), writes active `ReShadePreset.ini` & `OptiScaler.ini` (`[DlssNr] Enabled=true`), and verifies disk integrity.
- **Pre-Existing & Incomplete DLSS 5 Detection + Direct Game Launcher**: Automatically inspects game folders on scan and open to detect external or partial DLSS 5 installs, and launches games directly via `steam://rungameid/<AppID>` or `.exe`.
- **On-Demand UAC Driver Elevation & Real `nvidia-smi` VRAM Telemetry**: Runs as standard user (`asInvoker`) and requests Windows UAC elevation only when applying `.nip` profiles to NVIDIA's global DRS database via `Orbmu2k/nvidiaProfileInspector`, while reporting real GPU VRAM capacity (`8 GB`–`32+ GB`), clocks, temperatures, and power.
- **Strict GitHub ToS & Defender Hygiene**: Zero proprietary `.dll`, `.addon64`, or `.addon32` files are committed to Git. Compiled as unpacked MSVC PE64 with `asInvoker` manifest, embedded green **N** icon, and `SHA256SUMS.txt`.

---

## Download Prebuilt `.exe` or Build From Source

### Option 1: Download Prebuilt Windows x64 `.exe`
Grab the latest verified release from **[GitHub Releases](https://github.com/ARS-Nova401/ngx-inspector/releases/latest)**:
- **`ngx-inspector-v0.6.0-win64-portable.exe`** — Single standalone executable; stores all state, backups, and cached DLLs in `./portable_data/` with zero Windows Registry changes.
- **`ngx-inspector-v0.6.0-win64-setup.exe`** — Clean user-scope Windows installer (`%LOCALAPPDATA%\Programs\ngx-inspector`) with Start Menu shortcut and `Uninstall.exe` (no UAC admin prompt on install).
- **`SHA256SUMS.txt`** — Checksums for independent verification.

### Option 2: Build It Yourself on Windows
Prerequisites: [Node.js LTS](https://nodejs.org/) (`winget install OpenJS.NodeJS.LTS`), [Rust](https://rustup.rs/) (`winget install Rustlang.Rustup`), and optionally [NSIS](https://nsis.sourceforge.io/) (`winget install NSIS.NSIS`).

```powershell
git clone https://github.com/ARS-Nova401/ngx-inspector.git
cd ngx-inspector
.\build-windows.ps1
```

Both `ngx-inspector-v0.6.0-win64-portable.exe` and `ngx-inspector-v0.6.0-win64-setup.exe` plus `SHA256SUMS.txt` will be created in `.\dist-release\`.

---

## License

MIT License — see [LICENSE](./LICENSE). Zero third-party proprietary DLLs are redistributed in this repository.
