export const BUILD_INFO = {
  appName: 'ngx-inspector',
  repoOwner: 'ARS-Nova401',
  repoSlug: 'ngx-inspector',
  repoUrl: 'https://github.com/ARS-Nova401/ngx-inspector',
  githubReleasesUrl: 'https://github.com/ARS-Nova401/ngx-inspector/releases/latest',
  version: '0.8.0',
  buildNumber: '2026.12.03',
  channel: 'Native Rust Desktop (Tauri v2)',
  license: 'MIT (Zero Bundled Binaries)',
  portableArtifact: 'ngx-inspector-v0.8.0-win64-portable.exe',
  portableDownloadPath: '/releases/ngx-inspector-v0.8.0-win64-portable.exe',
  portableSizeLabel: '32.0 MB',
  portableSha256: 'ae95914a69f1f3780089fefb08b1d6a1f22e35389ae5670a53dcff9b503b9950',
  installerArtifact: 'ngx-inspector-v0.8.0-win64-setup.exe',
  installerDownloadPath: '/releases/ngx-inspector-v0.8.0-win64-setup.exe',
  installerSizeLabel: '9.7 MB',
  installerSha256: '8b7b1377850ccdb1397d349e7138668e3cd3b1ce071ca41d1e38f8fabcfa253b',
  checksumsArtifact: 'SHA256SUMS.txt',
  checksumsDownloadPath: '/releases/SHA256SUMS.txt',
  selfBuildCommand: '.\\build-windows.ps1',
  cargoBuildCommand:
    'cargo build --manifest-path src-tauri/Cargo.toml --release --target x86_64-pc-windows-msvc',
  get displayVersion(): string {
    return `v${this.version}`;
  },
  get fullBuildLabel(): string {
    return `${this.appName} v${this.version} (Build ${this.buildNumber})`;
  },
} as const;
