# Windows installer compatibility and runtime checks

The desktop installer identifies the renderer from the selected executable's PE imports. A bare DXGI import, a DLSS DLL, multiple rendering APIs, and dynamic loading can all leave the renderer undetermined. Select the game executable in the desktop library. A launcher can have different imports and bitness.

**Install** selects the route and pinned runtime versions using a fresh disk inspection. To use the specific stack and versions in Studio, enable **Use expert stack and version selections**. A repair retains its managed stack.

BioShock Remastered has a scoped Steam profile. AppID 409710, the x86 `BioshockHD.exe`, normal imports of `Direct3DCreate9` and `D3D11CreateDevice`, and a delayed DXGI import of `CreateDXGIFactory1` select the D3D11 route. The installer stages x86 ReShade as `dxgi.dll`, provider 5, and the paired x64 host. This profile needs no dgVoodoo wrapper. Other mixed-renderer builds require their own evidence. [Feeder 2.0 upstream installer](https://github.com/jlrouzies-fr/DLSS5-Feeder/releases/download/v2.0.0/Install-DLSS5Feeder.ps1)

| Executable and renderer | Automatic installation | Conditions |
| --- | --- | --- |
| Steam Cyberpunk 2077 x64, validated profile | Native RenoDX via evidenced DXGI import | Otherwise consider the documented free OptiScaler loader. An occupied debug library must pass identification before coexistence. |
| Other x64 DX12, native DLSS | ReShade + RenoDX DLSS5, or direct OptiScaler DLSS-NR | The native SR DLL must be adjacent to the executable. For OptiScaler, one of its supported proxy names must be free and imported. Games resolving NGX exclusively in a plugin directory need a game-specific recipe. |
| x86 or x64 DX11 / DX12 | ReShade + Feeder + OptiScaler NR | Uses the built-in estimator. x86 sends frames to an x64 host. x64 requires an available imported consumer proxy. |
| x86 or x64 DX9 | dgVoodoo D3D9 → DX11, then Feeder | Requires the matching x86 or x64 wrapper. An existing unmanaged wrapper blocks installation. |
| x86 or x64 DX10 / DX10.1 | ReShade DXGI + Feeder | Experimental. Confirm shader compilation and frame handoff in the game. |
| x86 OpenGL | ReShade OpenGL + Feeder + x64 host | Verify the host and feed in the game. |
| x64 OpenGL, Vulkan, DXVK | Manual assessment | x64 OpenGL helper mode and Vulkan layer setup have no automatic recipe in this installer. |
| Ambiguous renderer, unknown architecture, protected game, conflicting unmanaged mod | Blocked | The installer returns the reason. |

### Packages and destinations

All paths are relative to the selected executable directory. The installer checks SHA-256 against architecture-specific release files. Installation is staged separately and the destination files are journaled before replacement.

- ReShade 6.8.0 Add-on supplies the game proxy, `dxgi.dll` for Direct3D or `opengl32.dll` for x86 OpenGL. Feeder needs `reshade-shaders/Shaders/ReShade.fxh` and `DLSS5_Feed.fx`.
- Feeder 2.0.0 supplies `dlss5-feed.addon64` or `dlss5-feed.addon32`. The x86 add-on and `host64/dlss5-feed-host64.exe` must both match the pinned release (IPC v12). The host has its own x64 ReShade, consumer and runtimes. [Feeder release](https://github.com/jlrouzies-fr/DLSS5-Feeder/releases/tag/v2.0.0)
- Provider 5 needs only the Feeder shader. The explicit Lumenite option uses provider 3 and orders `Lumenite_Kernel` before `DLSS5_Feed`. Provider 2 is VORT. [Pinned Lumenite sources](https://github.com/umar-afzaal/LumeniteFX/tree/a6d42fc9851b55fcb134ab8bb1199122fafbda13)
- RenoDX DLSS5 10.8.0 installs `renodx-dlss5.addon64` beside the executable. OptiScaler NR 0.8.93 installs its x64 binary under an imported proxy name and the release support DLLs under `OptiScaler/`. For x86 these belong under `host64/`, with `winmm.dll` as the consumer proxy. [RenoDX build](https://github.com/RankFTW/rhi-repo/releases/tag/renodx-dlss5-10.8.0) · [OptiScaler NR build](https://github.com/jlrouzies-fr/OptiScaler-DLSSNR-PreSR-Multipass/releases/tag/v0.8.93)
- SR 310.9.1 and NR 310.9.16 go beside the x64 consumer. The legacy UI selection 5.1.0.2 maps to this pinned NR package. The installed release must support the actual GPU and driver for feature evaluation to succeed. [SR package](https://github.com/RankFTW/rhi-repo/releases/tag/dlss-310.9.1) · [NR package](https://github.com/RankFTW/rhi-repo/releases/tag/dlssnr-310.9.16-nvidia)
- DX9 requires dgVoodoo 2.87.6 `MS/x86/D3D9.dll` or `MS/x64/D3D9.dll` as `d3d9.dll` beside the game executable, with D3D11 output in `dgVoodoo.conf`. [dgVoodoo release](https://github.com/dege-diosg/dgVoodoo2/releases/tag/2.87.6)

### First launch and cache preparation

Choose **Start background download** in the walkthrough or skip and install a game directly. Setup can be reopened in Settings. Windows Aero can be selected in either location and persists across launches. Preparation checks the current compatible release pins in this document and downloads missing or invalid files to the app cache. A project publishing a newer tag does not automatically make it compatible. Preparation covers both architectures, RenoDX, the default Feeder/OptiScaler routes and the DX9 wrapper. Explicit Lumenite is fetched when selected. Offline failures allow retry and retain usable cache entries. Only a complete SHA-256 check produces the verified-cache status. A verified cache is separate from installation into a game and from a successful runtime evaluation.

The OptiScaler 0.8.93 archive contains one `OptiScaler/amd_fidelityfx_framegeneration_dx12.dll`. Feeder 2.0.0 contains none. An x86 deployment targets `host64/OptiScaler/`. If a matching external support file already exists there, installation leaves it in place and the manifest records external ownership. Repair rechecks it and uninstall leaves it intact. A different external file stops deployment before game writes. Preserve it outside the game folder and use its original mod manager to restore or remove that mod before retrying.

### Reproduce the installer tests

Run from the repository root with the Rust/Tauri platform build dependencies installed. The second command downloads the pinned Windows packages, exercises the production installer against generated PE fixtures, removes a managed hook, repairs it, and restores the original files. Allow several GB of temporary space. These tests do not launch the fixtures.

```sh
cargo test --manifest-path src-tauri/Cargo.toml --lib
cargo test --manifest-path src-tauri/Cargo.toml --lib installer_release_packages -- --ignored
```

### Max's Windows run

1. Build this branch using the repository's Windows build script. Close the game, scan its actual executable and record the game build, renderer, bitness, GPU, driver and selected stack. Use an unmodified install or preserve a separate copy of any existing mods.
2. In **DLSS 5 Studio**, install the recommended stack. Record the disk result. For BioShock Remastered, record the precise executable and use its detected API and bitness. On a legacy DX9 game verify the dgVoodoo output and proxy. On a modern native-DLSS DX12 game enable its native DLSS mode and test RenoDX or OptiScaler.
3. In BioShock, open ReShade and record successful compilation and the actual provider in the active preset. Save the game and host logs, including the Feeder 2.0.0 build, consumer, driver, timestamps, and the result of NGX feature 18 evaluation during rendered frames. A successful creation or a loaded module alone leaves evaluation unconfirmed. Keep any failure code.
4. Use the same save, camera path, resolution, present mode, VSync, frame-generation and limiter settings. Warm up the scene. Capture three 60-second runs per condition with PresentMon, alternating feed on/off. Record median FPS, median, p95 and p99 frame times in milliseconds and retained frame-time traces. A flat 33.3 ms trace warrants recording the cap and present settings. Exactly 30 FPS has no established DLL cause.
5. Close the game and use **Uninstall & Restore**. Compare hashes of the original files. Report disk installation, successful feature evaluation and measured frame pacing separately.

### Cyberpunk 2077 and BioShock Remastered test notes

For the Steam Cyberpunk profile, verify the matching 1091500 appmanifest, bin/x64 directory, executable name, x64 PE and adjacent NGX runtime. CD PROJEKT RED requires DX12. OptiScaler 0.8.93 documents dbghelp.dll for this particular executable directory. When an independent DXGI import establishes the RenoDX route, the planner tries that route first. Otherwise it checks the documented free OptiScaler loader and supported imported alternatives. Preserve existing loaders. Windows installation fixtures model a PE without a D3D12 import. They do not establish the import list of a retail executable. [CD PROJEKT RED requirements](https://support.cdprojektred.com/en/cyberpunk%20/pc/sp-technical/issue/1556/cyberpunk-2077-system-requirements) · [OptiScaler installation table](https://github.com/jlrouzies-fr/OptiScaler-DLSSNR-PreSR-Multipass/blob/v0.8.93/INSTALL-DLSSNR.md)

Max traced the BioShock gameplay limit to NVIDIA Background FPS Lock. No driver or pacing settings are changed by this update.

### Occupied loaders and restoration ownership

Native x64 DX12 candidates use a documented game loader or an actual PE import. RenoDX requires a free DXGI route. OptiScaler can use a supported free imported DLL. Candidate-specific file collisions and unavailable pinned packages are checked before game writes. The Cyberpunk depot has distributed a dbghelp.dll. The file list alone cannot authenticate a local copy. The installer compares against the Windows system copy and the pinned OptiScaler loader. It also checks Authenticode, Microsoft publisher and chain, version resources, x64 PE and debug exports to identify other signed Microsoft builds. An unidentified file or external hook is preserved for review. [OptiScaler 0.8.93 proxy setup](https://github.com/jlrouzies-fr/OptiScaler-DLSSNR-PreSR-Multipass/blob/v0.8.93/setup_windows.bat) · [Steam depot listing](https://steamdb.info/depot/1091501/)

Expert and automatic installations use the same verified SR/NR pair. Available releases and cache entries remain visible in the downloads page.

New managed installations write an independent receipt in the app backup directory bound to the canonical game directory, the game manifest and hashes of original backups and managed binaries. Missing managed files can be repaired. Missing, changed or foreign restoration records block mutation. Earlier releases stored their inventory in the game folder with no independently authenticated copy or original-file digests. This build preserves those installations for manual review. Review external mods and backups shows exact selectable files from the pinned RenoDX, OptiScaler and Feeder releases. Remove quarantines selected matches. Replace also runs the managed recipe and rolls back on failure. An external backup can be restored after managed uninstall. Shared ReShade loaders, unrelated configuration and native game runtimes remain in place. Steam file verification repairs distributed originals and can leave extra DLLs in place.

The published [Gemini v0.7.0](https://github.com/ARS-Nova401/ngx-inspector/releases/tag/v0.7.0) points to b61c121. Its native DX12 default copied ReShade as dxgi.dll, the RenoDX addon, SR and NR next to the executable. The RenoDX installer backed up an existing dbghelp.dll without deploying to that path. Download fallbacks and an existing cache make the precise bytes used on a particular PC unknowable from the tag. Its uninstall used available inventory and backups and could return success with neither present. The installer now verifies a load route before deployment and previews external intake independently of managed restoration.

### Comparison with the v0.7.0 release

The parity build continues from ae067e4 to preserve the Cyberpunk route Max confirmed in game. Both the published b61c121 inspector and the candidate inspected the same temporary inputs.

| Input | v0.7.0 | Candidate |
|---|---|---|
| BioShock Remastered installed by the installer at 07881e0 | DX11, installed, nine files | DX11, installed, ten listed files including the nested support library. Retains the old inventory and backup. A missing independent receipt leaves original restoration unavailable. |
| Stellar Blade, Steam 3489700, SB/Binaries/Win64, x64, DXGI import, external stack | DX12, six external files | DX12 from the constrained Steam profile, six external files. Preview permits selective add-on replacement, quarantine and undo. |
| Death Stranding 2, DS2.exe, x64 D3D12 import, same external layout | DX12, six external files | DX12, six external files. Same management entry point. |
| BioShock classic, Steam 7670, Builds/Release, x86, mixed D3D9 and D3D10 imports | Legacy DX9/10, no stack installed | Legacy DX9/10. Installer stages the pinned dgVoodoo D3D9 wrapper and Feeder. Launch Game requests DX9 for this game while the managed wrapper is installed. |

The historical manifest fixture was emitted by 07881e0 using the pinned packages. Only its machine-specific backup directory was replaced by a placeholder. That schema records names without independent original-file digests. The candidate can remove or reinstall the identified Feeder add-on while preserving historical backup material. A complete live-game stack and an authenticated vanilla backup are separate observations.

Archive hashes in renodx-archives.json identify the extracted add-on from each named RankFTW/rhi-repo release after checking the archive against GitHub's release digest. Self-identifying x64 DLL add-ons with unknown hashes require explicit selection and display the SHA-256. Neither intake nor identification executes a candidate. The dedicated add-on replacement acts on the approved add-on path alone. Shared ReShade and native runtimes stay in place. Runtime rendering and launch behavior require an in-game check.

[Stellar Blade PC requirements](https://store.steampowered.com/app/3489700/Stellar_Blade/) · [BioShock Steam listing](https://store.steampowered.com/app/7670/BioShock/) · [Historical RenoDX archive](https://github.com/RankFTW/rhi-repo/releases/tag/renodx-dlss5-8.5.0-rc10)
