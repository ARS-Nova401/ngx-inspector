# ngx-inspector

**Current Release:** `v0.1.0` (`Build 2026.12.01` — *Initial Public Release*)

Modern, lightweight Windows Aero frontend for **NVIDIA Profile Inspector**, **NVIDIA Smooth Motion**, official **NGX / DLSS version management**, **DLSS 5 Neural Rendering** staging & clean restoration, and real-time **RTX GPU hardware telemetry** — built with a native `rust-eframe` (`egui` 0.31) desktop architecture.

## Download `.exe` or Build It Yourself

Choose whichever workflow you prefer:

### Option A — Download Prebuilt Windows x64 Release (`.exe`)
Download ready-to-run executables from [**GitHub Releases (`ARS-Nova401/ngx-inspector/releases/latest`)**](https://github.com/ARS-Nova401/ngx-inspector/releases/latest):

1. **`ngx-inspector-v0.1.0-win64-portable.exe`** — Zero-registry standalone portable GUI executable. Stores cached upstream DLLs, `.nip` backups, and state strictly inside `./portable_data/`.
2. **`ngx-inspector-v0.1.0-win64-setup.exe`** — Clean user-scope NSIS Windows installer (`%LOCALAPPDATA%\Programs\ngx-inspector`) with Start Menu shortcut and `Uninstall.exe` (no UAC admin prompt).
3. **`SHA256SUMS.txt`** — SHA-256 checksums + GitHub SLSA Build Provenance attestation.

### Option B — Build Both `.exe` Files Yourself From Clean Source
Audit the full Rust source in `/rust-eframe` and compile your own unpacked Windows x64 `.exe` binaries in one command on Windows 10/11:

```powershell
# Prerequisite: Rust toolchain (winget install Rustlang.Rustup)
# Optional for Setup .exe: NSIS (winget install NSIS.NSIS)

git clone https://github.com/ARS-Nova401/ngx-inspector.git
cd ngx-inspector
.\build-windows.ps1
```

Or double-click **`build-windows.bat`** in File Explorer. Output binaries and `SHA256SUMS.txt` are written to `./dist-release/`.

---

## Highlights

- **Expanded NVIDIA Profile Inspector + Smooth Motion (`.nip` Compatible)**:
  - Includes **NVIDIA Smooth Motion** (`0x10E41F82` — Driver AI frame interpolation for DX11 / DX12 / Vulkan) right in Basic & Advanced views.
  - **34 authentic NVAPI DRS hex parameters** across 6 categories (`Sync & Refresh`, `NGX & Driver Overrides`, `Antialiasing`, `Texture Filtering`, `Performance & Power`, and `Common & Compatibility`), including NGX DLSS-SR Forced Presets (`C` / `E` / `F` / `J` / `K`), DLSS-RR Presets (`D` / `E`), Multi-Frame Generation (`2x` / `3x` / `4x`), NGX On-Screen Indicator (`0x00000400`), RTX HDR, DSR Smoothness, Resizable BAR Options & Size Limit, AA Compatibility Bitmasks, LOD Bias, and HBAO+.
- **GitHub ToS Compliant — Zero Bundled `.dll` Binaries + Automatic Upstream Fetching**:
  - Zero proprietary `.dll` or `.addon64` files are committed or redistributed in this repository (enforced via `.gitignore` and CI).
  - Effortless setup: the built-in **Upstream GitHub Dependency Checker** resolves and fetches required runtimes directly from their official upstream GitHub repositories (`NVIDIA/DLSS`, `crosire/reshade`, `optiscaler/OptiScaler`, `jlrouzies-fr/DLSS5-Feeder`, `clshortfuse/renodx`, and `umar-afzaal/LumeniteFX`) onto the user's local cache.
  - Strict multiplayer anti-cheat protection: online titles default to safe NVAPI driver profiles and block third-party DLL staging.
- **Windows Defender & SmartScreen Anti-False-Positive Architecture**:
  - Pure NVAPI DRS API calls and offline file staging — **zero** `WriteProcessMemory`, `CreateRemoteThread`, or live process memory hooking.
  - Standard user execution (`requestedExecutionLevel level="asInvoker"` in `rust-eframe/app.manifest`) with no UAC admin prompt.
  - Authentic `VS_VERSION_INFO` PE metadata embedded at build time via `rust-eframe/build.rs` (`winresource`), unpacked MSVC release builds (`strip = "none"`, no UPX packing, `.pdb` symbols preserved), `SHA256SUMS.txt`, and GitHub SLSA Build Provenance Attestation.
- **Automated GitHub Releases Pipeline (`.github/workflows/release.yml`)**:
  - Syncing to `main` or pushing a `v*` tag automatically compiles both Windows x64 `.exe` deliverables, attests SLSA provenance, and publishes them to GitHub Releases.

## Upstream Ecosystem Projects

- [NVIDIA Official DLSS SDK Releases (`NVIDIA/DLSS`)](https://github.com/NVIDIA/DLSS/releases)
- [ReShade (`crosire/reshade`)](https://github.com/crosire/reshade)
- [OptiScaler (`optiscaler/OptiScaler`)](https://github.com/optiscaler/OptiScaler)
- [DLSS5-Feeder (`jlrouzies-fr/DLSS5-Feeder`)](https://github.com/jlrouzies-fr/DLSS5-Feeder)
- [RenoDX (`clshortfuse/renodx`)](https://github.com/clshortfuse/renodx)
- [LumeniteFX (`umar-afzaal/LumeniteFX`)](https://github.com/umar-afzaal/LumeniteFX)

## Interactive Web Workspace & Tests

```bash
npm install
npx tsx --test src/state/appStore.test.ts
npm run dev
```

## License

Released under the [MIT License](./LICENSE). No proprietary NVIDIA or third-party binaries are distributed in this repository.
