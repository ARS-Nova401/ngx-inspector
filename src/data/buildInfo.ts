export const BUILD_INFO = {
  appName: 'ngx-inspector',
  repoOwner: 'ARS-Nova401',
  repoSlug: 'ngx-inspector',
  repoUrl: 'https://github.com/ARS-Nova401/ngx-inspector',
  githubReleasesUrl: 'https://github.com/ARS-Nova401/ngx-inspector/releases/latest',
  version: '0.1.0',
  buildNumber: '2026.12.01',
  channel: 'Initial Public Release',
  license: 'MIT (Zero Bundled Binaries)',
  portableArtifact: 'ngx-inspector-v0.1.0-win64-portable.exe',
  portableDownloadPath: '/releases/ngx-inspector-v0.1.0-win64-portable.exe',
  portableSizeLabel: '8.2 MB',
  portableSha256: '699b7654ed8a9ff9ab40d986972f72a59b48d932c1464bdfd58665f30b463541',
  installerArtifact: 'ngx-inspector-v0.1.0-win64-setup.exe',
  installerDownloadPath: '/releases/ngx-inspector-v0.1.0-win64-setup.exe',
  installerSizeLabel: '3.3 MB',
  installerSha256: '900bb6cbd634d81b5078ce6243f2124a7dc9995a66f0d184b7899cd29f3ad923',
  checksumsArtifact: 'SHA256SUMS.txt',
  checksumsDownloadPath: '/releases/SHA256SUMS.txt',
  selfBuildCommand: '.\\build-windows.ps1',
  cargoBuildCommand:
    'cargo build --manifest-path rust-eframe/Cargo.toml --release --target x86_64-pc-windows-msvc',
  get displayVersion(): string {
    return `v${this.version}`;
  },
  get fullBuildLabel(): string {
    return `${this.appName} v${this.version} (Build ${this.buildNumber})`;
  },
} as const;
