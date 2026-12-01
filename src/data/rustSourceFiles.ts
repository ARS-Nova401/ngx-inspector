import cargoToml from '../../rust-eframe/Cargo.toml?raw';
import buildRs from '../../rust-eframe/build.rs?raw';
import appManifest from '../../rust-eframe/app.manifest?raw';
import installerNsi from '../../rust-eframe/installer.nsi?raw';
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
    summary: 'eframe::App entry point synchronizing Light/Dark visuals and High-DPI pixels_per_point.',
    content: mainRs,
  },
  {
    id: 'layout',
    path: 'rust-eframe/src/layout.rs',
    summary: 'Responsive TopBottomPanel, Grid/List/Detailed library, Smooth Motion DRS, and DLSS 5 tabs.',
    content: layoutRs,
  },
  {
    id: 'state',
    path: 'rust-eframe/src/state.rs',
    summary: 'Typed AppState with ViewMode (Basic/Advanced), ThemeMode, DpiScale, and staged profile overrides.',
    content: stateRs,
  },
  {
    id: 'theme',
    path: 'rust-eframe/src/theme.rs',
    summary: 'Calibrated egui::Visuals definitions for Light and Dark modes with proportional spacing.',
    content: themeRs,
  },
  {
    id: 'cargo',
    path: 'rust-eframe/Cargo.toml',
    summary: 'Crate manifest configuring unpacked MSVC release builds, winresource PE metadata, and MIT license.',
    content: cargoToml,
  },
  {
    id: 'build_rs',
    path: 'rust-eframe/build.rs',
    summary: 'Embeds authentic Windows PE VS_VERSION_INFO and asInvoker manifest to avoid Defender false positives.',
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
    summary: 'GitHub Actions workflow enforcing 0-DLL ToS hygiene, building Portable + Setup .exe, and SLSA attestation.',
    content: releaseYml,
  },
];
