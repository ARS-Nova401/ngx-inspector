<div align="center">
  <img src="./src-tauri/icons/icon.png" alt="ngx-inspector logo" width="96" height="96" />
  <h1>ngx-inspector</h1>
  <p><strong>A simple, one-click desktop tool for DLSS 5 Neural Rendering injection and management, paired with a modern Windows 11 frontend for NVIDIA Profile Inspector.</strong></p>
</div>

`ngx-inspector` brings per-game NVIDIA driver tweaking, curated optimization presets, official DLSS binary updates, and full DLSS 5 Neural Rendering setup together in one fast, lightweight desktop app.

<p align="center">
  <img src="./docs/images/preview-library.png" alt="ngx-inspector Game Library" width="100%" />
</p>

<details>
  <summary><strong>More Screenshots — Profile Hub &amp; 1-Click DRS Presets</strong></summary>
  <br />
  <p align="center">
    <img src="./docs/images/preview-profile-hub.png" alt="ngx-inspector Profile Hub" width="100%" />
  </p>
</details>

---

## Key Features

### One-Click DLSS 5 Neural Rendering
- **Automated Setup & Removal**: Installs everything needed for DLSS 5 Neural Rendering on supported 64-bit and 32-bit games, backs up original game files automatically, and cleanly restores any game back to stock in one click.
- **Built-In Status & Safety Checks**: Verifies whether DLSS 5 files are actually present on disk and warns before touching anti-cheat-protected multiplayer games.

### Better Frontend for NVIDIA Profile Inspector
- **Clean Per-Game & Global Controls**: Adjust NVIDIA driver settings—including DLSS overrides, Smooth Motion, Low Latency Mode, Frame Rate Limiter, V-Sync, Anisotropic Filtering, LOD Bias, and Resizable BAR—without digging through raw hex lists.
- **Side-by-Side Diff Preview & Rollback**: Inspect every setting change before applying, choose exactly which settings to merge, and roll back anytime using automatic timestamped `.nip` backups.

### Profile Hub, 1-Click Presets & Community Sync
- **Curated 1-Click Presets**: Apply tested combinations like *Ultra-Low Latency & G-Sync Reflex+* (automatically capping FPS to `Monitor Hz - 3`), *DLSS / DLAA Max Clarity*, and *Stutter & Shader Optimization*.
- **Community Profile Registries**: Subscribe to GitHub-hosted profile feeds, filter directly to your installed games, and verify every downloaded `.nip` profile with SHA-256 checks before applying.

### Fast Game Scanner & Direct Launcher
- **Multi-Drive Auto-Discovery**: Scans Steam, Epic Games, Xbox, Battle.net, GOG, and custom folders in parallel across separate drives so games appear in your library as they are found—with zero pre-populated dummy entries.
- **Launch & Organize**: Switch between Grid, List, and Detailed views, spot games with matching community profiles at a glance, and launch titles directly from the app.

### Official DLSS Updater, GPU Monitor & Desktop Polish
- **Official NVIDIA DLSS Binary Manager**: Pulls official Windows DLSS DLLs directly from NVIDIA and updates your games without resetting your driver or DLSS 5 settings.
- **Live GPU Telemetry**: Monitor live GPU temperature, clocks, power draw, and accurate VRAM usage directly inside the app.
- **Customizable Windows 11 UI & Auto-Updater**: Choose between True OLED Black, Aero Slate, Warm Graphite, and Light themes with Mica/Acrylic translucency, crisp 4K/High-DPI scaling, and built-in GitHub release update checks.

---

## Download or Build From Source

### Option 1: Download Prebuilt Windows x64 `.exe`
Grab the latest release from **[GitHub Releases](https://github.com/ARS-Nova401/ngx-inspector/releases/latest)**:

- **`ngx-inspector-v0.8.0-win64-portable.exe`** — Standalone portable build. Keeps all settings, backups, and downloaded packages in `./portable_data/` next to the `.exe`.
- **`ngx-inspector-v0.8.0-win64-setup.exe`** — Standard user-level Windows installer with optional Desktop Shortcut and Launch-After-Install prompts, Start Menu entry, and uninstaller.
- **`SHA256SUMS.txt`** — Checksums for verifying your download.

### Option 2: Build From Source on Windows
Prerequisites: [Node.js LTS](https://nodejs.org/), [Rust](https://rustup.rs/), and optionally [NSIS](https://nsis.sourceforge.io/) (for building the Setup `.exe`).

```powershell
git clone https://github.com/ARS-Nova401/ngx-inspector.git
cd ngx-inspector
.\build-windows.ps1
```

Compiled `.exe` builds and `SHA256SUMS.txt` will be output to `.\dist-release\`.

---

## Dependency Projects & Transparency

`ngx-inspector` does **not** bundle any proprietary DLLs or third-party binaries in this repository. All external runtimes and tools are downloaded on demand directly from their official upstream releases:

| Project | Role in `ngx-inspector` | Source |
| :--- | :--- | :--- |
| **NVIDIA Profile Inspector** | Applies and exports NVIDIA driver `.nip` profiles | [Orbmu2k/nvidiaProfileInspector](https://github.com/Orbmu2k/nvidiaProfileInspector) |
| **NVIDIA DLSS SDK** | Official Windows `nvngx_dlss.dll` releases | [NVIDIA/DLSS](https://github.com/NVIDIA/DLSS) |
| **ReShade (Add-on Support)** | Graphics hook runtime used by DLSS 5 add-ons | [reshade.me](https://reshade.me/) |
| **DLSS5-Feeder** | Feeds depth & motion data for DLSS 5 Neural Rendering | [jlrouzies-fr/DLSS5-Feeder](https://github.com/jlrouzies-fr/DLSS5-Feeder) |
| **OptiScaler / PreSR Multipass** | Upscaler & DLSS 5 multipass bridge | [optiscaler/OptiScaler](https://github.com/optiscaler/OptiScaler) · [jlrouzies-fr/OptiScaler-DLSSNR-PreSR-Multipass](https://github.com/jlrouzies-fr/OptiScaler-DLSSNR-PreSR-Multipass) |
| **RenoDX** | HDR & shader pipeline add-on | [clshortfuse/renodx](https://github.com/clshortfuse/renodx) |
| **LumeniteFX** | Companion shader effects | [umar-afzaal/LumeniteFX](https://github.com/umar-afzaal/LumeniteFX) |
| **RHI Repo** | DLSS 5 Neural Rendering runtime (`nvngx_dlssnr.dll`) & RenoDX DLSS 5 packages | [RankFTW/rhi-repo](https://github.com/RankFTW/rhi-repo) |

**Application Framework**: Built with [Tauri v2](https://v2.tauri.app/), [Rust](https://www.rust-lang.org/), [React](https://react.dev/), [TypeScript](https://www.typescriptlang.org/), and [Tailwind CSS](https://tailwindcss.com/).

---

## License

MIT License — see [LICENSE](./LICENSE).
