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

- Reads Steam and Epic installation manifests, checks Xbox, Battle.net, GOG, EA and Ubisoft folders, and accepts an executable or directory manually. Choose the correct executable on each game's page. The library has three views, cached Steam artwork and custom artwork. Scan Directories and Settings show the paths checked by launcher discovery and by manual scans, and skip duplicate roots.
- Reads and saves NVIDIA Driver Settings with NVAPI. Review changes, including imports from NVIDIA Profile Inspector `.nip` files, before applying. Advanced mode exposes additional driver settings and raw DWORD entries. The driver can bind several executables to one profile.
- Reads NVIDIA `nvidia-smi` telemetry for the selected GPU. The history, metrics and overlay use actual samples. Auto DPI follows native Windows scaling.
- Checks stable NVIDIA SDK releases manually or weekly while running. The app caches Windows x64 DLLs from the official repository and validates their NVIDIA signatures. Replacing a game component leaves the original in the recovery journal and only changes the selected DLL.
- Inspects the selected executable and game directory for installed DLSS components, file versions and third-party stacks. The studio recommends a graphics route based on the selected renderer and architecture. Local .nip imports remain available in Profile Inspector.
- DLSS 5 Studio can fetch and assemble the upstream ReShade, RenoDX, NVIDIA and DLSS5-Feeder components for supported local graphics routes on RTX 50 Series. The DirectX 9 route adds dgVoodoo2. Other routes, including Vulkan, DXVK and standalone OptiScaler, still accept a prepared local package. GitHub archives are validated against the published SHA-256 digest and ReShade setup is pinned to the SHA-256 recorded in the Scoop installer manifest for the official add-on build. The app extracts the required files without running downloaded installers.
- Settings checks app releases from the native Windows channel. It verifies that a native release tag points to a commit on the rewrite branch before offering its download page. The Windows installer can start the app at the finish page. First launch opens the setup walkthrough.

## Compatibility and recovery

NVIDIA profile settings and app-managed game files are different mechanisms. Driver override readback and staged files show configuration status. The game and driver determine whether an effect runs. Use in-game settings for render resolution.

The app shows any identified anti-cheat or publisher protection program. Multiplayer and unverified titles require two acknowledgements and a typed confirmation for each game-file operation. Close the game before replacing or restoring files. The app leaves the game's launch options and anti-cheat configuration alone.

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
