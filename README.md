# ngx-inspector

**Modern Windows 11 Aero frontend for NVIDIA Profile Inspector, per-game driver profiles, automatic PC game scanning, official NVIDIA/DLSS binary management, and DLSS 5 Neural Rendering override stacks — powered by a native Rust (Tauri v2) desktop backend.**

---

## Highlights (v0.2.1 — Native Rust Desktop Rewrite)

- **100% Pixel-Exact Desktop UI + Native Rust Speed**: Uses a lightweight native Rust (`src-tauri/`) backend with OS-native Edge WebView2 (zero bundled Chromium) and native Windows 11 DWM Dark Mode & Mica/Acrylic backdrop styling — ultra-fast startup and low memory usage.
- **Clean First Launch (Zero Pre-Seeded Fake Games)**: Starts with an empty library on fresh install. Scan your actual Steam (`libraryfolders.vdf` + `appmanifest_*.acf` across all drives), Epic Games (`Manifests/*.item`), Xbox (`MicrosoftGame.config`), GOG, and Battle.net installs, browse any custom folder via native Windows dialog, or add any individual `.exe`.
- **Smart Game Executable Filtering**: Automatically filters out helper/runtime binaries (`EasyHook*`, `createdump.exe`, `removeusbhelper.exe`, `gamelaunchhelper.exe`, crash reporters, and VR utilities) and selects the primary game binary (e.g., `*-Win64-Shipping.exe`).
- **Live NVIDIA Profile Inspector Application**: Configure 34+ settings including **NVIDIA Smooth Motion** (`0x10E41F82`), Frame Rate Limiter v3, Reflex Low Latency, Anisotropic Filtering, ReBAR, and NGX DLSS overrides in Basic or Advanced Hex mode, export/import `.nip` XML, and apply directly to the NVIDIA driver via `Orbmu2k/nvidiaProfileInspector` (`-silentImport`).
- **Real DLSS 5 Neural Rendering Staging & 1-Click Vanilla Restore**: Backs up original game DLLs (`nvngx_dlss*.dll`, `dxgi.dll`, `OptiScaler.ini`) before staging cached upstream libraries and restores the game to its original byte-for-byte state with one click.
- **Live `nvidia-smi` Hardware Monitor & Toggleable Overlays**: Silent (`CREATE_NO_WINDOW`) GPU polling for real RTX clocks, temperatures, VRAM usage, power draw, and automatic RTX 30/40/50 series detection.
- **Strict GitHub ToS & Defender Hygiene**: Zero proprietary `.dll` or `.addon64` files are committed to Git. All upstream dependencies (`NVIDIA/DLSS`, `Orbmu2k/nvidiaProfileInspector`, `crosire/reshade`, `optiscaler/OptiScaler`, `jlrouzies-fr/DLSS5-Feeder`, `clshortfuse/renodx`, `umar-afzaal/LumeniteFX`) are downloaded directly from their official GitHub Releases on your PC. Compiled as unpacked MSVC PE64 with `asInvoker` manifest, embedded custom icon, and `SHA256SUMS.txt`.

---

## Download Prebuilt `.exe` or Build From Source

### Option 1: Download Prebuilt Windows x64 `.exe`
Grab the latest verified release from **[GitHub Releases](https://github.com/ARS-Nova401/ngx-inspector/releases/latest)**:
- **`ngx-inspector-v0.2.1-win64-portable.exe`** — Single standalone executable; stores all state, backups, and cached DLLs in `./portable_data/` with zero Windows Registry changes.
- **`ngx-inspector-v0.2.1-win64-setup.exe`** — Clean user-scope Windows installer (`%LOCALAPPDATA%\Programs\ngx-inspector`) with Start Menu shortcut and `Uninstall.exe` (no UAC admin prompt).
- **`SHA256SUMS.txt`** — Checksums for independent verification.

### Option 2: Build It Yourself on Windows
Prerequisites: [Node.js LTS](https://nodejs.org/) (`winget install OpenJS.NodeJS.LTS`), [Rust](https://rustup.rs/) (`winget install Rustlang.Rustup`), and optionally [NSIS](https://nsis.sourceforge.io/) (`winget install NSIS.NSIS`).

```powershell
git clone https://github.com/ARS-Nova401/ngx-inspector.git
cd ngx-inspector
.\build-windows.ps1
```

Both `ngx-inspector-v0.2.1-win64-portable.exe` and `ngx-inspector-v0.2.1-win64-setup.exe` plus `SHA256SUMS.txt` will be created in `.\dist-release\`.

---

## License

MIT License — see [LICENSE](./LICENSE). Zero third-party proprietary DLLs are redistributed in this repository.
