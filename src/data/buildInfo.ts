export const BUILD_INFO = {
  appName: 'ngx-inspector',
  repoOwner: 'ARS-Nova401',
  repoSlug: 'ngx-inspector',
  repoUrl: 'https://github.com/ARS-Nova401/ngx-inspector',
  githubReleasesUrl: 'https://github.com/ARS-Nova401/ngx-inspector/releases/latest',
  version: '0.4.0',
  buildNumber: '2026.12.01',
  channel: 'Native Rust Desktop (Tauri v2)',
  license: 'MIT (Zero Bundled Binaries)',
  portableArtifact: 'ngx-inspector-v0.4.0-win64-portable.exe',
  portableDownloadPath: '/releases/ngx-inspector-v0.4.0-win64-portable.exe',
  portableSizeLabel: '31.0 MB',
  portableSha256: 'a1ee0b2a0444157a98674ab0ed1c676ce6d8ee1606cfeb8a1728ef5d06c06e1e',
  installerArtifact: 'ngx-inspector-v0.4.0-win64-setup.exe',
  installerDownloadPath: '/releases/ngx-inspector-v0.4.0-win64-setup.exe',
  installerSizeLabel: '9.1 MB',
  installerSha256: 'd6ca5baa8c9e26990fc2195921d45d15c2d10ca31b019984f26dc371865246cd',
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
