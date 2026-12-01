import cargoToml from '../../rust-eframe/Cargo.toml?raw';
import buildRs from '../../rust-eframe/build.rs?raw';
import appManifest from '../../rust-eframe/app.manifest?raw';
import installerNsi from '../../rust-eframe/installer.nsi?raw';
import buildPs1 from '../../build-windows.ps1?raw';
import releaseYml from '../../.github/workflows/release.yml?raw';
import mainRs from '../../rust-eframe/src/main.rs?raw';
import stateRs from '../../rust-eframe/src/state.rs?raw';
import themeRs from '../../rust-eframe/src/theme.rs?raw';
import layoutRs from '../../rust-eframe/src/layout.rs?raw';

export interface RustSourceFile {
  id: string;
  path: string;
  summary: string;
  content: string;
}

export const RUST_EFRAME_FILES: RustSourceFile[] = [
  {
    id: 'main',
    path: 'rust-eframe/src/main.rs',
    summary: 'eframe::App entry point (windows_subsystem = "windows", High-DPI, 1.2s GPU polling).',
    content: mainRs,
  },
  {
    id: 'layout',
    path: 'rust-eframe/src/layout.rs',
    summary: 'Native egui workspace: Grid/List/Detailed library, Smooth Motion & Hex DRS, DLSS 5 Studio, and live GPU graph.',
    content: layoutRs,
  },
  {
    id: 'state',
    path: 'rust-eframe/src/state.rs',
    summary: 'Full DRS catalog, Orbmu2k .nip XML exporter, Windows launcher directory scanner, and nvidia-smi telemetry.',
    content: stateRs,
  },
  {
    id: 'theme',
    path: 'rust-eframe/src/theme.rs',
    summary: 'Calibrated egui::Visuals for Light mode plus Obsidian, Aero Slate, and Warm Graphite dark variants.',
    content: themeRs,
  },
  {
    id: 'build_ps1',
    path: 'build-windows.ps1',
    summary: 'One-command local Windows self-build script producing Portable .exe, NSIS Setup .exe, and SHA256SUMS.txt.',
    content: buildPs1,
  },
  {
    id: 'cargo',
    path: 'rust-eframe/Cargo.toml',
    summary: 'Crate manifest configuring unpacked release builds, winresource PE metadata, and MIT license.',
    content: cargoToml,
  },
  {
    id: 'build_rs',
    path: 'rust-eframe/build.rs',
    summary: 'Embeds authentic Windows PE VS_VERSION_INFO and asInvoker manifest to prevent Defender false positives.',
    content: buildRs,
  },
  {
    id: 'manifest',
    path: 'rust-eframe/app.manifest',
    summary: 'User-level (asInvoker) Windows 10/11 application manifest with PerMonitorV2 High-DPI awareness.',
    content: appManifest,
  },
  {
    id: 'installer',
    path: 'rust-eframe/installer.nsi',
    summary: 'Clean user-scope NSIS Windows Installer script producing ngx-inspector-setup.exe + Uninstall.exe.',
    content: installerNsi,
  },
  {
    id: 'release_ci',
    path: '.github/workflows/release.yml',
    summary: 'GitHub Actions workflow auto-publishing Portable .exe + Setup .exe + SLSA provenance to GitHub Releases.',
    content: releaseYml,
  },
];
