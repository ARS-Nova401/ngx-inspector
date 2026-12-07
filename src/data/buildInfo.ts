export const BUILD_INFO = {
  appName: 'ngx-inspector',
  repoOwner: 'ARS-Nova401',
  repoSlug: 'ngx-inspector',
  repoUrl: 'https://github.com/ARS-Nova401/ngx-inspector',
  githubReleasesUrl: 'https://github.com/ARS-Nova401/ngx-inspector/releases/latest',
  version: '0.9.0',
  buildNumber: '2026.12.07',
  channel: 'Native Rust Desktop (Tauri v2)',
  license: 'MIT (Zero Bundled Binaries)',
  portableArtifact: 'ngx-inspector-v0.9.0-win64-portable.exe',
  portableDownloadPath: '/releases/ngx-inspector-v0.9.0-win64-portable.exe',
  portableSizeLabel: '32.0 MB',
  // Published per-release in SHA256SUMS.txt by GitHub Actions
  portableSha256: '',
  installerArtifact: 'ngx-inspector-v0.9.0-win64-setup.exe',
  installerDownloadPath: '/releases/ngx-inspector-v0.9.0-win64-setup.exe',
  installerSizeLabel: '9.7 MB',
  // Published per-release in SHA256SUMS.txt by GitHub Actions
  installerSha256: '',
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
