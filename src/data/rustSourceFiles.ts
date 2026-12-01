import cargoToml from '../../src-tauri/Cargo.toml?raw';
import buildRs from '../../src-tauri/build.rs?raw';
import appManifest from '../../src-tauri/app.manifest?raw';
import installerNsi from '../../src-tauri/installer.nsi?raw';
import tauriConf from '../../src-tauri/tauri.conf.json?raw';
import buildPs1 from '../../build-windows.ps1?raw';
import releaseYml from '../../.github/workflows/release.yml?raw';
import libRs from '../../src-tauri/src/lib.rs?raw';
import scannerRs from '../../src-tauri/src/scanner.rs?raw';
import inspectorRs from '../../src-tauri/src/inspector.rs?raw';
import downloadsRs from '../../src-tauri/src/downloads.rs?raw';
import dlss5Rs from '../../src-tauri/src/dlss5.rs?raw';
import telemetryRs from '../../src-tauri/src/telemetry.rs?raw';
import windowRs from '../../src-tauri/src/window.rs?raw';

export interface RustSourceFile {
  id: string;
  path: string;
  summary: string;
  content: string;
}

export const RUST_EFRAME_FILES: RustSourceFile[] = [
  {
    id: 'lib_rs',
    path: 'src-tauri/src/lib.rs',
    summary: 'Tauri v2 Rust desktop application entry registering all 19 native IPC commands and DWM Mica setup.',
    content: libRs,
  },
  {
    id: 'scanner_rs',
    path: 'src-tauri/src/scanner.rs',
    summary: 'Windows Registry & VDF/ACF/Epic/Xbox/GOG/Custom game scanner with strict helper filtering & native rfd dialogs.',
    content: scannerRs,
  },
  {
    id: 'inspector_rs',
    path: 'src-tauri/src/inspector.rs',
    summary: 'Live NVIDIA driver .nip XML writer & silent importer (auto-fetches Orbmu2k/nvidiaProfileInspector from GitHub).',
    content: inspectorRs,
  },
  {
    id: 'downloads_rs',
    path: 'src-tauri/src/downloads.rs',
    summary: 'Native Rust GitHub Releases API client & ZIP extractor for NVIDIA/DLSS, ReShade, OptiScaler, RenoDX, DLSS5-Feeder, LumeniteFX.',
    content: downloadsRs,
  },
  {
    id: 'dlss5_rs',
    path: 'src-tauri/src/dlss5.rs',
    summary: 'Real game-directory DLSS 5 staging with automatic vanilla DLL backups and 1-click byte-for-byte restore.',
    content: dlss5Rs,
  },
  {
    id: 'telemetry_rs',
    path: 'src-tauri/src/telemetry.rs',
    summary: 'Silent CREATE_NO_WINDOW nvidia-smi telemetry reader for live GPU clocks, temperatures, VRAM, power, and series detection.',
    content: telemetryRs,
  },
  {
    id: 'window_rs',
    path: 'src-tauri/src/window.rs',
    summary: 'Windows 11 DWM immersive dark titlebar, Mica/Acrylic backdrop attributes, and WebView2 High-DPI zoom.',
    content: windowRs,
  },
  {
    id: 'cargo',
    path: 'src-tauri/Cargo.toml',
    summary: 'Tauri v2 Rust backend crate manifest with unpacked release profile and Windows Registry / Win32 APIs.',
    content: cargoToml,
  },
  {
    id: 'tauri_conf',
    path: 'src-tauri/tauri.conf.json',
    summary: 'Desktop window configuration embedding the Vite/React frontend bundle and custom multi-res app icon.',
    content: tauriConf,
  },
  {
    id: 'build_rs',
    path: 'src-tauri/build.rs',
    summary: 'Embeds custom icon.ico, authentic PE VS_VERSION_INFO, and asInvoker manifest for Defender hygiene.',
    content: buildRs,
  },
  {
    id: 'manifest',
    path: 'src-tauri/app.manifest',
    summary: 'User-level (asInvoker) Windows 10/11 application manifest with PerMonitorV2 High-DPI awareness.',
    content: appManifest,
  },
  {
    id: 'installer',
    path: 'src-tauri/installer.nsi',
    summary: 'Clean user-scope NSIS Windows Installer script with custom icon and Uninstall.exe.',
    content: installerNsi,
  },
  {
    id: 'build_ps1',
    path: 'build-windows.ps1',
    summary: 'One-command local Windows builder compiling the Vite UI + Rust Tauri Portable .exe + NSIS Setup .exe + SHA256SUMS.txt.',
    content: buildPs1,
  },
  {
    id: 'release_ci',
    path: '.github/workflows/release.yml',
    summary: 'GitHub Actions workflow auto-publishing Portable .exe + Setup .exe + SLSA provenance to GitHub Releases.',
    content: releaseYml,
  },
];
