# ngx-inspector

A native Windows x64 app for installed games, NVIDIA driver profiles and DLSS version management. The Rust desktop app lives in `rust-eframe/`. The TypeScript preview is a separate design reference.

## Windows builds

Build the portable executable with Rust stable, the MSVC C++ build tools and Windows SDK installed. Add NSIS to build the user-scope installer.

```powershell
.\build-windows.ps1 -RequireInstaller
```

The build produces portable and setup executables and verifies their filenames in `dist-release/SHA256SUMS.txt`. Pull request and development branch builds provide the same files as GitHub Actions artifacts.

Portable mode keeps application state, artwork, DLLs and recovery journals in `portable_data` beside the executable. The installed app uses `%LOCALAPPDATA%\ngx-inspector`. Save the journal before removing either data directory if you have managed changes. Driver settings and installed game files are stored by Windows or the game separately.

## What the app does

- Reads Steam and Epic installation manifests, checks Xbox, Battle.net, GOG, EA and Ubisoft folders, and accepts an executable or directory manually. Choose the correct executable on each game's page. Three library layouts support search, filters, cached Steam artwork and custom artwork.
- Reads and saves NVIDIA Driver Settings with NVAPI. Review changes, including imports from NVIDIA Profile Inspector `.nip` files, before applying. Advanced mode exposes additional driver settings and raw DWORD entries. The driver can bind several executables to one profile.
- Reads NVIDIA `nvidia-smi` telemetry for the selected GPU. The history, metrics and overlay use actual samples. Auto DPI follows native Windows scaling.
- Checks stable NVIDIA SDK releases manually or weekly while running. The app caches Windows x64 DLLs from the official repository and validates their NVIDIA signatures. Replacing a game component leaves the original in the recovery journal and only changes the selected DLL.
- Inspects the selected executable and game directory for installed DLSS components, file versions and third-party stacks. The studio recommends a graphics route based on the selected renderer and architecture. Local .nip imports remain available in Profile Inspector.
- Shows DLSS 5 driver controls and manages unpacked community packages for RenoDX/ReShade, OptiScaler, DLSS5-Feeder and a DXVK/Feeder path with an RTX 50 Series GPU. Settings can download supported upstream archives and verify their published SHA-256 digests. Assemble a package that matches the game and chosen method using the upstream instructions linked in the Studio.

## Compatibility and recovery

NVIDIA profile settings and app-managed game files are different mechanisms. Driver override readback and staged files show configuration status. The game and driver determine whether an effect runs. Use in-game settings for render resolution.

The app blocks managed file changes for identified multiplayer and anti-cheat titles and requires explicit offline authorization for other titles. Available metadata covers only part of the library, so classify any ambiguous installation before modifying it. Close the game before replacing or restoring files.

Game files are only modified after validation and the recovery plan is recorded. Restore uses recorded hashes and stops if a file was changed outside the app. It reports the journal location for recovery. Existing community mods are left for the user to reconcile before installation.

## Upstreams

- [NVIDIA DLSS SDK](https://github.com/NVIDIA/DLSS/releases)
- [NVIDIA Profile Inspector](https://github.com/Orbmu2k/nvidiaProfileInspector)
- [NVIDIA NVAPI](https://github.com/NVIDIA/nvapi)
- [ReShade](https://reshade.me/)
- [DLSS5-Feeder](https://github.com/jlrouzies-fr/DLSS5-Feeder)
- [RenoDX](https://github.com/clshortfuse/renodx)
- [LumeniteFX](https://github.com/umar-afzaal/LumeniteFX)

[MIT License](./LICENSE)
