export const BUILD_INFO = {
  appName: 'ngx-inspector',
  repoOwner: 'ARS-Nova401',
  repoSlug: 'ngx-inspector',
  repoUrl: 'https://github.com/ARS-Nova401/ngx-inspector',
  version: '0.1.0',
  buildNumber: '2026.12.01',
  channel: 'Initial Public Release',
  license: 'MIT (Zero Bundled Binaries)',
  portableArtifact: 'ngx-inspector-v0.1.0-win64-portable.exe',
  installerArtifact: 'ngx-inspector-v0.1.0-win64-setup.exe',
  get displayVersion(): string {
    return `v${this.version}`;
  },
  get fullBuildLabel(): string {
    return `${this.appName} v${this.version} (Build ${this.buildNumber})`;
  },
} as const;
