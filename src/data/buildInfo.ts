export const BUILD_INFO = {
  appName: 'ngx-inspector',
  repoOwner: 'ARS-Nova401',
  repoSlug: 'ngx-inspector',
  repoUrl: 'https://github.com/ARS-Nova401/ngx-inspector',
  githubReleasesUrl: 'https://github.com/ARS-Nova401/ngx-inspector/releases/latest',
  version: '0.2.0',
  buildNumber: '2026.12.01',
  channel: 'Native Rust Desktop (Tauri v2)',
  license: 'MIT (Zero Bundled Binaries)',
  portableArtifact: 'ngx-inspector-v0.2.0-win64-portable.exe',
  portableDownloadPath: '/releases/ngx-inspector-v0.2.0-win64-portable.exe',
  portableSizeLabel: '29.6 MB',
  portableSha256: '6066896dd87127937f86d2aafab2eee5a7ffa1c61fb09990ea57cfe52dc16d5a',
  installerArtifact: 'ngx-inspector-v0.2.0-win64-setup.exe',
  installerDownloadPath: '/releases/ngx-inspector-v0.2.0-win64-setup.exe',
  installerSizeLabel: '8.6 MB',
  installerSha256: 'abf85c0e3bcaeac9bf13f4c1f5f02e1e393b3a48c2da9882712810f977f4fe7e',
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
