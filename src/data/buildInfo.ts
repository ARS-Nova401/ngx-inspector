export const BUILD_INFO = {
  appName: 'ngx-inspector',
  repoOwner: 'ARS-Nova401',
  repoSlug: 'ngx-inspector',
  repoUrl: 'https://github.com/ARS-Nova401/ngx-inspector',
  githubReleasesUrl: 'https://github.com/ARS-Nova401/ngx-inspector/releases/latest',
  version: '0.2.1',
  buildNumber: '2026.12.01',
  channel: 'Native Rust Desktop (Tauri v2)',
  license: 'MIT (Zero Bundled Binaries)',
  portableArtifact: 'ngx-inspector-v0.2.1-win64-portable.exe',
  portableDownloadPath: '/releases/ngx-inspector-v0.2.1-win64-portable.exe',
  portableSizeLabel: '31.0 MB',
  portableSha256: '17940a004f8eba098d403aef3ff000221d60b9b4606d4bd34d4bcdf6a60e206a',
  installerArtifact: 'ngx-inspector-v0.2.1-win64-setup.exe',
  installerDownloadPath: '/releases/ngx-inspector-v0.2.1-win64-setup.exe',
  installerSizeLabel: '9.1 MB',
  installerSha256: '93598d16362ecfda74ebc2eb18b6847b5645ef5bcc5a2097733c37a616586890',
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
