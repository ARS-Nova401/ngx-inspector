export const BUILD_INFO = {
  appName: 'ngx-inspector',
  repoOwner: 'ARS-Nova401',
  repoSlug: 'ngx-inspector',
  repoUrl: 'https://github.com/ARS-Nova401/ngx-inspector',
  githubReleasesUrl: 'https://github.com/ARS-Nova401/ngx-inspector/releases/latest',
  version: '0.5.0',
  buildNumber: '2026.12.01',
  channel: 'Native Rust Desktop (Tauri v2)',
  license: 'MIT (Zero Bundled Binaries)',
  portableArtifact: 'ngx-inspector-v0.5.0-win64-portable.exe',
  portableDownloadPath: '/releases/ngx-inspector-v0.5.0-win64-portable.exe',
  portableSizeLabel: '31.8 MB',
  portableSha256: '31a1b51d77edeb99358837c70a86296ed214c5c1aa1049107ea1054590299167',
  installerArtifact: 'ngx-inspector-v0.5.0-win64-setup.exe',
  installerDownloadPath: '/releases/ngx-inspector-v0.5.0-win64-setup.exe',
  installerSizeLabel: '9.7 MB',
  installerSha256: '4956febc30b84cb9deeae7efacd74b0f7da26c6ca8d20c377a2fb715d408a25b',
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
