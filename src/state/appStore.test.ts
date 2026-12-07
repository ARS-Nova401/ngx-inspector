import test from 'node:test';
import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { BUILD_INFO } from '../data/buildInfo';
import { INSPECTOR_PARAMETERS, RTX_GPU_DATABASE } from '../data/catalog';
import {
  detectInstalledRtxSeries,
  DLSS5_MOD_STACKS,
  evaluateGpuForDlss5,
  getApiStackGuidance,
  isWeeklyDlssCheckDue,
  MULTIPLAYER_CONFIRMATION_PHRASE,
  ONE_WEEK_MS,
  parseNvidiaDlssGithubReleases,
  verifyMultiplayerUnlockGate,
} from '../utils/dlss5Engine';
import {
  compareSemverVersions,
  parseGithubAppReleaseUpdate,
} from '../utils/desktopBridge';
import {
  buildGameDiagnosticsReport,
  deriveThreePartGameStatus,
  describeFileChanges,
  filterAndSortLibraryGames,
  redactSensitivePathsAndTokens,
} from '../utils/diagnosticsAndStatus';
import {
  computeAutoAndEffectiveDpi,
  exportGameToNipXml,
  importNipXmlOverrides,
} from '../utils/dpiAndNip';
import {
  DEFAULT_STARTER_REGISTRY,
  buildCuratedDrsPresets,
  buildShareableRegistryEntry,
  collectMatchingExecutables,
  computeClientNipDiff,
  computeReflexFpsCap,
  computeSha256HexSync,
  filterNipXmlBySettingIds,
  generatePresetsNipXml,
  getBundledStarterNipXml,
  isValidRegistryManifest,
  mapNipXmlToInspectorOverrides,
  parseClientNipXml,
  validateClientRegistryUrl,
} from '../utils/drsPresets';
import { appReducer, createInitialAppState } from './appStore';

test('Fresh installation starts with zero pre-seeded games and supports adding/removing real scanned games', () => {
  const cleanState = createInitialAppState();
  assert.equal(cleanState.games.length, 0, 'Fresh install must never pre-populate fake demo games');

  const demoLoaded = appReducer(cleanState, { type: 'LOAD_DEMO_LIBRARY' });
  assert.ok(demoLoaded.games.length >= 8);

  const firstId = demoLoaded.games[0].id;
  const afterRemove = appReducer(demoLoaded, { type: 'REMOVE_GAME', gameId: firstId });
  assert.equal(afterRemove.games.length, demoLoaded.games.length - 1);
  assert.equal(afterRemove.games.some((g) => g.id === firstId), false);
});

test('Auto High-DPI scaling detects Windows scaling & screen resolution while allowing manual preset overrides', () => {
  const autoStandard = computeAutoAndEffectiveDpi('auto', {
    screenWidth: 1920,
    screenHeight: 1080,
    viewportWidth: 1440,
    devicePixelRatio: 1.0,
  });
  assert.equal(autoStandard.autoDetectedScale, 100);
  assert.equal(autoStandard.effectiveScalePercent, 100);

  const autoWin150 = computeAutoAndEffectiveDpi('auto', {
    screenWidth: 2560,
    screenHeight: 1440,
    viewportWidth: 1440,
    devicePixelRatio: 1.5,
  });
  assert.equal(autoWin150.autoDetectedScale, 150);
  assert.equal(autoWin150.pixelsPerPoint, 1.5);
  assert.equal(autoWin150.physicalWidth, 3840);
  assert.equal(autoWin150.physicalHeight, 2160);
  assert.equal(autoWin150.resolutionTierLabel, '4K UHD');
  assert.equal(
    autoWin150.rootFontSizePx,
    16,
    'Auto mode on 4K @ 150% OS scaling must keep root font-size at 16px so WebView2 does not double-scale to 225%',
  );

  const manualOverride = computeAutoAndEffectiveDpi(125, {
    screenWidth: 3840,
    screenHeight: 2160,
    viewportWidth: 1440,
    devicePixelRatio: 2.0,
  });
  assert.equal(manualOverride.autoDetectedScale, 200);
  assert.equal(manualOverride.effectiveScalePercent, 125);
  assert.equal(manualOverride.pixelsPerPoint, 1.25);
});

test('DLSS 5 API guidance & required dependencies cover ReShade, RenoDX, DLSS5-Feeder, LumeniteFX, and NVIDIA DLSS', () => {
  const dx12Native = getApiStackGuidance('DX12', true);
  assert.equal(dx12Native.recommendedStacks[0], 'renodx');
  assert.deepEqual(DLSS5_MOD_STACKS.renodx.requiredDependencies, [
    'nvidia_dlss_sdk',
    'reshade_addon',
    'renodx',
  ]);

  const dx12NoDlss = getApiStackGuidance('DX12', false);
  assert.equal(dx12NoDlss.recommendedStacks[0], 'dlss5_feeder_lumenite');
  assert.deepEqual(DLSS5_MOD_STACKS.dlss5_feeder_lumenite.requiredDependencies, [
    'nvidia_dlss_sdk',
    'reshade_addon',
    'dlss5_feeder',
    'lumenite_fx',
  ]);

  const dx11 = getApiStackGuidance('DX11', false);
  assert.equal(dx11.recommendedStacks[0], 'optiscaler_dx12_bridge');
  assert.equal(dx11.requiresDisableMsaa, true);

  const state = createInitialAppState();
  const depRepos = state.dependencies.map((d) => d.githubRepo);
  assert.deepEqual(depRepos, [
    'NVIDIA/DLSS',
    'crosire/reshade',
    'optiscaler/OptiScaler',
    'jlrouzies-fr/DLSS5-Feeder',
    'clshortfuse/renodx',
    'umar-afzaal/LumeniteFX',
  ]);

  const cleanCatalogState = createInitialAppState({ includeDemoCatalog: false });
  assert.ok(cleanCatalogState.dependencies.every((d) => !d.installed));

  const metadataSyncedState = appReducer(cleanCatalogState, {
    type: 'SYNC_UPSTREAM_DEPENDENCIES',
    resolvedTagsByRepo: {
      'NVIDIA/DLSS': 'v310.9.16',
      'optiscaler/OptiScaler': '0.7.8',
    },
    timestamp: '2026-12-01 05:20',
  });
  assert.ok(metadataSyncedState.dependencies.every((d) => !d.installed));
  assert.equal(
    metadataSyncedState.dependencies.find((d) => d.id === 'nvidia_dlss_sdk')?.version,
    'v310.9.16',
  );
  assert.equal(
    metadataSyncedState.dependencies.find((d) => d.id === 'optiscaler')?.version,
    'v0.7.8',
  );
  assert.equal(
    metadataSyncedState.dependencies.find((d) => d.id === 'optiscaler')?.fetchedFromUpstreamAt,
    '2026-12-01 05:20',
  );

  const installedSyncedState = appReducer(cleanCatalogState, {
    type: 'SYNC_UPSTREAM_DEPENDENCIES',
    resolvedTagsByRepo: {
      'NVIDIA/DLSS': 'v310.9.16',
      'optiscaler/OptiScaler': '0.7.8',
    },
    timestamp: '2026-12-01 05:20',
    markMatchedInstalled: true,
  });
  assert.equal(
    installedSyncedState.dependencies.find((d) => d.id === 'nvidia_dlss_sdk')?.installed,
    true,
  );
  assert.equal(
    installedSyncedState.dependencies.find((d) => d.id === 'optiscaler')?.installed,
    true,
  );
  assert.equal(
    installedSyncedState.dependencies.find((d) => d.id === 'renodx')?.installed,
    false,
  );
});

test('NVIDIA Smooth Motion and expanded NVIDIA Profile Inspector settings serialize cleanly in .nip XML', () => {
  assert.ok(INSPECTOR_PARAMETERS.length >= 34);
  const smoothMotion = INSPECTOR_PARAMETERS.find((p) => p.id === 'nvidia_smooth_motion');
  assert.ok(smoothMotion);
  assert.equal(smoothMotion.hexSettingId, '0xB0D384C0');
  assert.equal(smoothMotion.visibility, 'both');

  const ngxPreset = INSPECTOR_PARAMETERS.find((p) => p.id === 'ngx_dlss_sr_preset');
  assert.ok(ngxPreset);
  assert.equal(ngxPreset.category, 'NGX & Driver Overrides');

  let state = createInitialAppState({ includeDemoGames: true });
  state = appReducer(state, {
    type: 'UPDATE_GAME_DRIVER_SETTING',
    gameId: 'cyberpunk_2077',
    paramId: 'nvidia_smooth_motion',
    defaultVal: 'off',
    value: 'on',
    timestamp: '2026-12-01 05:21',
  });
  state = appReducer(state, {
    type: 'UPDATE_GAME_DRIVER_SETTING',
    gameId: 'cyberpunk_2077',
    paramId: 'ngx_dlss_sr_preset',
    defaultVal: 'app_default',
    value: 'preset_k',
    timestamp: '2026-12-01 05:21',
  });

  const cp = state.games.find((g) => g.id === 'cyberpunk_2077')!;
  const xml = exportGameToNipXml(cp, INSPECTOR_PARAMETERS);
  assert.ok(xml.includes(String(parseInt('0xB0D384C0', 16))));
  assert.ok(xml.includes('NVIDIA Smooth Motion'));
  const reimported = importNipXmlOverrides(xml, INSPECTOR_PARAMETERS);
  assert.equal(reimported.matchedOverrides.nvidia_smooth_motion, 'on');
  assert.equal(reimported.matchedOverrides.ngx_dlss_sr_preset, 'preset_k');
});

test('Multiplayer games strictly block DLSS 5 installation and injection until all 3 anti-cheat confirmation inputs pass', () => {
  let state = createInitialAppState({ includeDemoGames: true });
  const cs2Before = state.games.find((g) => g.id === 'counter_strike_2')!;
  assert.equal(cs2Before.isMultiplayer, true);
  assert.equal(cs2Before.dlss5.enabled, false);
  assert.equal(cs2Before.dlss5.installed, false);

  state = appReducer(state, {
    type: 'INSTALL_GAME_DLSS5',
    gameId: 'counter_strike_2',
    timestamp: '2026-12-01 04:10',
  });
  assert.equal(state.games.find((g) => g.id === 'counter_strike_2')!.dlss5.installed, false);

  assert.equal(
    verifyMultiplayerUnlockGate({
      understandDllDetection: true,
      understandAccountBanRisk: false,
      confirmationText: MULTIPLAYER_CONFIRMATION_PHRASE,
    }),
    false,
  );

  assert.equal(
    verifyMultiplayerUnlockGate({
      understandDllDetection: true,
      understandAccountBanRisk: true,
      confirmationText: MULTIPLAYER_CONFIRMATION_PHRASE,
    }),
    true,
  );
});

test('Broad RTX GPU Series auto-detection & optional GPU profile mode allow custom user scaling', () => {
  assert.equal(RTX_GPU_DATABASE.length, 3);
  assert.equal(
    detectInstalledRtxSeries('ANGLE (NVIDIA, NVIDIA GeForce RTX 3080 Direct3D11)').gpuId,
    'rtx_30_series',
  );
  assert.equal(
    detectInstalledRtxSeries('ANGLE (NVIDIA, NVIDIA GeForce RTX 4070 Ti SUPER)').gpuId,
    'rtx_40_series',
  );
  assert.equal(
    detectInstalledRtxSeries('ANGLE (NVIDIA, NVIDIA GeForce RTX 5090)').gpuId,
    'rtx_50_series',
  );

  const rtx30Series = RTX_GPU_DATABASE.find((g) => g.id === 'rtx_30_series')!;
  const customManualEval = evaluateGpuForDlss5(
    rtx30Series,
    {
      enabled: true,
      installed: true,
      selectedDlssSrVersion: '310.9.1.0',
      selectedDlssFgVersion: '0.110.222',
      selectedDlssNeuralVersion: '5.1.0.2',
      overrideStack: 'optiscaler_native',
      upscalerMode: 'DLSS Quality',
      neuralModelScale: 100,
      nexus222FgMode: 'nexus222_fsr3_bridge',
      nexus222PerfProfile: 'Visual Fidelity',
      disableInGameMsaaConfirmed: true,
      multiplayerOverrideUnlocked: false,
      installedFiles: [],
      originalStateBackedUp: true,
    },
    false, // Optional GPU Series Profile turned OFF by user
  );
  assert.equal(customManualEval.status, 'Custom Manual');
  assert.equal(customManualEval.warnings.length, 0);
});

test('Weekly NVIDIA/DLSS update check & non-destructive DLSS version update replace solely DLSS versions while keeping all settings intact', () => {
  const baseEpoch = Date.parse('2026-11-20T00:00:00Z');
  assert.equal(isWeeklyDlssCheckDue(baseEpoch, baseEpoch + ONE_WEEK_MS - 1000), false);
  assert.equal(isWeeklyDlssCheckDue(baseEpoch, baseEpoch + ONE_WEEK_MS + 1000), true);

  const parsedGithub = parseNvidiaDlssGithubReleases([
    {
      tag_name: 'v310.9.16',
      name: 'DLSS 310.9.16 SDK',
      published_at: '2026-10-16T16:07:20Z',
      html_url: 'https://github.com/NVIDIA/DLSS/releases/tag/v310.9.16',
    },
  ]);
  assert.equal(parsedGithub.length, 1);
  assert.equal(parsedGithub[0].version, '310.9.16.0');

  let state = createInitialAppState({ includeDemoGames: true });
  // Customize Cyberpunk 2077 settings before updating DLSS versions
  state = appReducer(state, {
    type: 'UPDATE_GAME_DLSS5',
    gameId: 'cyberpunk_2077',
    patch: {
      upscalerMode: 'DLSS Performance',
      neuralModelScale: 67,
      overrideStack: 'optiscaler_native',
    },
    timestamp: '2026-12-01 04:00',
  });

  const cpBefore = state.games.find((g) => g.id === 'cyberpunk_2077')!;
  assert.equal(cpBefore.dlss5.selectedDlssSrVersion, '310.9.1.0');

  // Check online releases (discovers v310.9.16.0 and Neural v5.2.0.0)
  state = appReducer(state, {
    type: 'CHECK_ONLINE_DLSS_UPDATES',
    extraFetched: parsedGithub,
    timestamp: '2026-12-01 04:05',
    epochMs: Date.parse('2026-12-01T12:05:00Z'),
  });
  assert.ok(state.newlyFoundDlssCount >= 2);

  // Press Update DLSS Versions -> ONLY version numbers replace older ones; configuration stays untouched
  state = appReducer(state, {
    type: 'UPDATE_DLSS_VERSIONS_NON_DESTRUCTIVE',
    timestamp: '2026-12-01 04:06',
  });

  const cpAfter = state.games.find((g) => g.id === 'cyberpunk_2077')!;
  assert.equal(cpAfter.dlss5.selectedDlssSrVersion, '310.9.16.0');
  assert.equal(cpAfter.dlss5.selectedDlssNeuralVersion, '5.2.0.0');
  // Verify user configuration & DRS overrides were NOT touched
  assert.equal(cpAfter.dlss5.upscalerMode, 'DLSS Performance');
  assert.equal(cpAfter.dlss5.neuralModelScale, 67);
  assert.equal(cpAfter.dlss5.overrideStack, 'optiscaler_native');
  assert.deepEqual(cpAfter.driverOverrides, cpBefore.driverOverrides);

  // Also verify .nip XML round-trip
  const xml = exportGameToNipXml(cpAfter, INSPECTOR_PARAMETERS);
  const parsedNip = importNipXmlOverrides(xml, INSPECTOR_PARAMETERS);
  assert.equal(parsedNip.matchedOverrides.anisotropic_filtering, '16x');
});

test('Installing and uninstalling DLSS 5 Neural Rendering cleanly restores the game to its original state', () => {
  let state = createInitialAppState({ includeDemoGames: true });
  // DOOM Eternal starts uninstalled
  const doomInitial = state.games.find((g) => g.id === 'doom_eternal')!;
  assert.equal(doomInitial.dlss5.installed, false);
  assert.equal(doomInitial.dlss5.installedFiles.length, 0);

  // Install DLSS 5 Neural Rendering
  state = appReducer(state, {
    type: 'INSTALL_GAME_DLSS5',
    gameId: 'doom_eternal',
    timestamp: '2026-12-01 04:12',
  });
  const doomInstalled = state.games.find((g) => g.id === 'doom_eternal')!;
  assert.equal(doomInstalled.dlss5.installed, true);
  assert.equal(doomInstalled.dlss5.enabled, true);
  assert.equal(doomInstalled.dlss5.originalStateBackedUp, true);
  assert.ok(doomInstalled.dlss5.installedFiles.length >= 3);

  // Uninstall DLSS 5 Neural Rendering -> restores original vanilla game state
  state = appReducer(state, {
    type: 'UNINSTALL_GAME_DLSS5',
    gameId: 'doom_eternal',
    timestamp: '2026-12-01 04:15',
  });
  const doomRestored = state.games.find((g) => g.id === 'doom_eternal')!;
  assert.equal(doomRestored.dlss5.installed, false);
  assert.equal(doomRestored.dlss5.enabled, false);
  assert.equal(doomRestored.dlss5.installedFiles.length, 0);
  assert.equal(doomRestored.dlss5.originalStateBackedUp, false);
  assert.equal(doomRestored.dlss5.restoredToOriginalAt, '2026-12-01 04:15');
});

test('Windows .exe deliverables, PE manifest Common-Controls v6, npm peer compatibility, and CI scripts are valid', () => {
  const releasesDir = path.resolve(process.cwd(), 'public/releases');
  const portablePath = path.join(releasesDir, BUILD_INFO.portableArtifact);
  const setupPath = path.join(releasesDir, BUILD_INFO.installerArtifact);
  const sumsPath = path.join(releasesDir, BUILD_INFO.checksumsArtifact);

  assert.equal(fs.existsSync(sumsPath), true, 'SHA256SUMS.txt must exist in public/releases');

  // When prebuilt .exe files are staged locally (ignored in Git via .gitignore), verify valid MZ PE headers & checksums
  if (fs.existsSync(portablePath) && fs.existsSync(setupPath)) {
    const portableHeader = fs.readFileSync(portablePath).subarray(0, 2).toString('ascii');
    const setupHeader = fs.readFileSync(setupPath).subarray(0, 2).toString('ascii');
    assert.equal(portableHeader, 'MZ');
    assert.equal(setupHeader, 'MZ');

    const sumsContent = fs.readFileSync(sumsPath, 'utf8');
    assert.ok(sumsContent.includes(BUILD_INFO.portableSha256));
    assert.ok(sumsContent.includes(BUILD_INFO.installerSha256));
  }

  const pkgJson = JSON.parse(
    fs.readFileSync(path.resolve(process.cwd(), 'package.json'), 'utf8'),
  );
  assert.equal(
    Boolean(pkgJson.devDependencies?.esbuild?.startsWith('^0.25')),
    false,
    'esbuild must not be pinned to ^0.25.x which conflicts with vite@8 peerOptional esbuild@^0.27.0 || ^0.28.0',
  );

  const appManifest = fs.readFileSync(
    path.resolve(process.cwd(), 'src-tauri/app.manifest'),
    'utf8',
  );
  assert.ok(
    appManifest.includes('Microsoft.Windows.Common-Controls') &&
      appManifest.includes('version="6.0.0.0"'),
    'app.manifest must include Microsoft.Windows.Common-Controls 6.0.0.0 so Windows COMCTL32 TaskDialogIndirect resolves cleanly',
  );

  assert.equal(fs.existsSync(path.resolve(process.cwd(), 'build-windows.ps1')), true);
  assert.equal(fs.existsSync(path.resolve(process.cwd(), 'build-windows.bat')), true);

  const releaseWorkflow = fs.readFileSync(
    path.resolve(process.cwd(), '.github/workflows/release.yml'),
    'utf8',
  );
  assert.ok(releaseWorkflow.includes('actions/setup-node@v4'));
  assert.equal(
    releaseWorkflow.includes('cache: "npm"'),
    false,
    'release.yml must never set cache: "npm" when package-lock.json is not tracked',
  );
  assert.ok(releaseWorkflow.includes('Test-Path "package-lock.json"'));
  assert.ok(releaseWorkflow.includes('npm install --no-audit --no-fund'));
  assert.ok(releaseWorkflow.includes('/assets/index-'));
  assert.ok(releaseWorkflow.includes('working-directory: src-tauri'));
  assert.ok(releaseWorkflow.includes('choco install nsis -y'));
  assert.ok(releaseWorkflow.includes('GITHUB_PATH'));
  assert.ok(releaseWorkflow.includes('/DLICENSE_PATH=..\\LICENSE'));
  assert.ok(releaseWorkflow.includes('/DICON_PATH=icons\\icon.ico'));

  const cargoToml = fs.readFileSync(
    path.resolve(process.cwd(), 'src-tauri/Cargo.toml'),
    'utf8',
  );
  assert.ok(
    cargoToml.includes('default = ["custom-protocol"]') &&
      cargoToml.includes('custom-protocol = ["tauri/custom-protocol"]'),
    'Cargo.toml must enable tauri/custom-protocol by default so cargo build --release embeds ../dist UI assets',
  );

  const installerNsi = fs.readFileSync(
    path.resolve(process.cwd(), 'src-tauri/installer.nsi'),
    'utf8',
  );
  assert.equal(
    installerNsi.includes('../'),
    false,
    'installer.nsi must never use POSIX ../ forward-slash paths on Windows makensis.exe',
  );
  assert.ok(installerNsi.includes('File /nonfatal'));
  assert.equal(
    fs.existsSync(path.resolve(process.cwd(), 'src-tauri/icons/icon.ico')),
    true,
    'Custom multi-resolution Windows icon.ico must exist for exe and NSIS installer',
  );
});

test('APPLY_DISK_CACHE_INVENTORY accurately marks missing dependencies false, and real disk DLSS 5 verification is preserved across setting edits and re-scans', () => {
  let state = createInitialAppState();
  // Fresh Windows PC with empty cache: all dependencies and DLSS versions must flip to false
  state = appReducer(state, {
    type: 'APPLY_DISK_CACHE_INVENTORY',
    cachedDlssVersions: [],
    cachedDependencyIds: [],
  });
  assert.equal(
    state.dependencies.every((d) => d.installed === false),
    true,
    'Empty disk cache must mark all dependencies not installed rather than retaining synthetic true flags',
  );
  assert.equal(
    state.dlssCatalog.every((v) => v.cachedLocally === false),
    true,
    'Empty disk cache must mark all DLSS versions uncached',
  );

  // Add a 32-bit DX11 game (like BioShock 2 Remastered) with an incomplete v0.4.0 install first
  const bioshockIncomplete = {
    id: 'game_bioshock_2_remastered_bioshock2hd_exe',
    title: 'BioShock 2 Remastered',
    executable: 'Bioshock2HD.exe',
    installPath: 'F:\\SteamLibrary\\steamapps\\common\\BioShock 2 Remastered\\Build\\Final',
    launcher: 'Steam' as const,
    steamAppId: '409720',
    artworkPalette: ['#132238', '#1e3a5f', '#65a30d'] as [string, string, string],
    titleAccent: 'default' as const,
    api: 'DX11' as const,
    exeArchitecture: 'x86' as const,
    hasNativeDlss: false,
    isMultiplayer: false,
    genre: 'Steam Title',
    driverOverrides: {},
    dlss5: {
      enabled: false,
      installed: false,
      selectedDlssSrVersion: '310.9.1.0',
      selectedDlssFgVersion: '0.110.222',
      selectedDlssNeuralVersion: '5.1.0.2',
      overrideStack: 'optiscaler_dx12_bridge' as const,
      upscalerMode: 'DLSS Quality' as const,
      neuralModelScale: 85 as const,
      nexus222FgMode: 'off' as const,
      nexus222PerfProfile: 'Balanced Pacing' as const,
      disableInGameMsaaConfirmed: false,
      multiplayerOverrideUnlocked: false,
      installedFiles: ['.ngx-inspector-manifest.json'],
      originalStateBackedUp: false,
      installStatus: 'incomplete' as const,
      missingFiles: ['dxgi.dll (x86 ReShade proxy)', 'dlss5-feed.addon32', 'host64/nvngx_dlssnr.dll'],
    },
    lastModified: '2026-12-01 23:00',
  };

  state = appReducer(state, { type: 'ADD_SINGLE_GAME', game: bioshockIncomplete });
  assert.equal(state.games[0].dlss5.installed, false);
  assert.equal(state.games[0].dlss5.installStatus, 'incomplete');

  // Simulate successful 6-step desktop installation with real 32-bit + host64 verified files
  const realVerifiedFiles = [
    'dxgi.dll (ReShade 32-bit Hook)',
    'dlss5-feed.addon32',
    'reshade-shaders/Shaders/DLSS5_Feed.fx',
    'host64/dlss5-feed-host64.exe',
    'host64/nvngx_dlssnr.dll (v5.1.0.2)',
    'ReShadePreset.ini',
  ];
  state = appReducer(state, {
    type: 'SET_GAME_DLSS5_DISK_STATE',
    gameId: bioshockIncomplete.id,
    installed: true,
    installedFiles: realVerifiedFiles,
    originalStateBackedUp: true,
    exeArchitecture: 'x86',
    installStatus: 'verified',
    detectedStackLabel: '32-bit DLSS5-Feeder + 64-bit Neural Host',
    missingFiles: [],
    inGameHotkeys: ['Alt + C — Open DLSS 5 Feeder Live Menu'],
    timestamp: '2026-12-01 23:02',
  });

  // Changing neural scale must NOT overwrite realVerifiedFiles with synthetic 64-bit manifest strings
  state = appReducer(state, {
    type: 'UPDATE_GAME_DLSS5',
    gameId: bioshockIncomplete.id,
    patch: { neuralModelScale: 75 },
    timestamp: '2026-12-01 23:03',
  });
  assert.deepEqual(state.games[0].dlss5.installedFiles, realVerifiedFiles);

  // Re-scanning when an external DLSS 5 install appears on disk updates existing game entries
  const rescannedExternal = {
    ...bioshockIncomplete,
    dlss5: {
      ...bioshockIncomplete.dlss5,
      enabled: true,
      installed: true,
      installedFiles: ['dxgi.dll', 'dlss5-feed.addon32', 'host64/nvngx_dlssnr.dll'],
      installStatus: 'external_detected' as const,
      detectedStackLabel: 'External 32-bit DLSS5-Feeder + 64-bit Host',
    },
  };
  state = appReducer(state, {
    type: 'MERGE_SCANNED_GAMES',
    scannedGames: [rescannedExternal],
    folderCounts: {},
    timestamp: '2026-12-01 23:05',
  });
  assert.equal(state.games[0].dlss5.installStatus, 'external_detected');
  assert.equal(state.games[0].dlss5.neuralModelScale, 75, 'User custom scale preserved across scan');
});

test('HYDRATE_PERSISTED_STATE sanitizes legacy installed ngx_state.json schemas, normalizes Linux binary names, and persists layout & real VRAM capacity', () => {
  let state = createInitialAppState();

  // Simulate legacy v0.2-v0.4 %LOCALAPPDATA%\ngx-inspector\ngx_state.json missing artworkPalette, dlss5 fields, and containing stale Linux zip asset names
  const legacyCorruptPayload = {
    games: [
      {
        id: 'legacy_witcher3',
        title: 'The Witcher 3',
        executable: 'witcher3.exe',
        installPath: 'C:\\Games\\Witcher 3',
        // Missing artworkPalette, missing dlss5.overrideStack, invalid titleAccent
        titleAccent: 'invalid_accent',
        dlss5: {
          enabled: true,
          installed: true,
          overrideStack: 'non_existent_stack',
        },
      },
      null,
    ],
    dlssCatalog: [
      {
        version: '310.9.16.0',
        label: 'v310.9.16.0 — Official NVIDIA/DLSS GitHub Release',
        releaseDate: '2026-10-16',
        family: 'DLSS Super Resolution',
        binaryName: 'ngx_dlss_demo_linux.zip',
        sizeMb: 92.4,
        sha256Short: 'github-live',
        cachedLocally: true,
        source: 'NVIDIA/DLSS GitHub Releases',
        notes: 'Official GitHub Release',
      },
    ],
    dpiMode: 999,
    gridDensity: 'invalid_density',
    workspaceWidth: 'invalid_width',
    detectedGpuVramGb: -5,
  } as unknown as Partial<ReturnType<typeof createInitialAppState>>;

  state = appReducer(state, {
    type: 'HYDRATE_PERSISTED_STATE',
    payload: legacyCorruptPayload,
  });

  assert.equal(state.games.length, 1);
  assert.equal(state.games[0].artworkPalette.length, 3);
  assert.equal(state.games[0].titleAccent, 'default');
  assert.equal(state.games[0].dlss5.overrideStack, 'dlss5_feeder_lumenite');
  assert.equal(state.dpiMode, 'auto');
  assert.equal(state.gridDensity, 'comfortable');
  assert.equal(state.workspaceWidth, 'wide');
  assert.equal(state.detectedGpuVramGb, null);

  const sanitizedEntry = state.dlssCatalog.find((v) => v.version === '310.9.16.0');
  assert.ok(sanitizedEntry);
  assert.equal(
    sanitizedEntry.binaryName,
    'nvngx_dlss.dll',
    'Stale ngx_dlss_demo_linux.zip label must be normalized to Windows nvngx_dlss.dll',
  );

  // Verify layout customization & real GPU VRAM capacity updates (e.g., 32 GB RTX 5090 and 8 GB RTX 4060)
  state = appReducer(state, { type: 'SET_GRID_DENSITY', density: 'dense' });
  state = appReducer(state, { type: 'SET_WORKSPACE_WIDTH', width: 'full' });
  state = appReducer(state, {
    type: 'SET_SELECTED_GPU',
    gpuId: 'rtx_50_series',
    detectedAdapterName: 'NVIDIA GeForce RTX 5090',
    detectedVramGb: 32,
  });
  assert.equal(state.gridDensity, 'dense');
  assert.equal(state.workspaceWidth, 'full');
  assert.equal(state.detectedGpuVramGb, 32);

  state = appReducer(state, {
    type: 'SET_SELECTED_GPU',
    gpuId: 'rtx_40_series',
    detectedAdapterName: 'NVIDIA GeForce RTX 4060',
    detectedVramGb: 8,
  });
  assert.equal(state.detectedGpuVramGb, 8);
});

test('Browser preview runtime error hygiene guards cross-origin subresources and ResizeObserver loops without masking real script errors', () => {
  const indexHtml = fs.readFileSync(path.resolve(process.cwd(), 'index.html'), 'utf8');
  assert.ok(
    indexHtml.includes('crossorigin="anonymous"'),
    'Cross-origin stylesheet link in index.html must include crossorigin="anonymous"',
  );
  assert.ok(
    indexHtml.includes('ResizeObserver loop') && indexHtml.includes("msg === 'Script error.'"),
    'index.html must include early capture-phase guard for benign subresource/ResizeObserver/opaque cross-frame Script error events',
  );

  const statusOverlays = fs.readFileSync(
    path.resolve(process.cwd(), 'src/components/StatusOverlays.tsx'),
    'utf8',
  );
  assert.equal(
    statusOverlays.includes('ResponsiveContainer'),
    false,
    'Mini floating HUD should use lightweight SVG polyline rather than ResponsiveContainer ResizeObserver',
  );

  const gpuMonitor = fs.readFileSync(
    path.resolve(process.cwd(), 'src/components/GpuMonitorView.tsx'),
    'utf8',
  );
  assert.ok(
    gpuMonitor.includes('debounce={100}'),
    'GpuMonitorView ResponsiveContainer charts must debounce ResizeObserver notifications',
  );
});

test('v0.7.0 streaming scan APPEND_STREAMED_SCAN_GAME & legacy duplicate ID disambiguation prevent Grid key collisions', () => {
  let state = createInitialAppState();

  const makeGame = (id: string, title: string, installPath: string, exe: string) => ({
    id,
    title,
    executable: exe,
    installPath,
    launcher: 'Steam' as const,
    artworkPalette: ['#0f172a', '#1e293b', '#65a30d'] as [string, string, string],
    titleAccent: 'default' as const,
    api: 'DX12' as const,
    exeArchitecture: 'x64' as const,
    hasNativeDlss: true,
    isMultiplayer: false,
    genre: 'Benchmark',
    driverOverrides: {},
    dlss5: {
      enabled: false,
      installed: false,
      selectedDlssSrVersion: '310.9.1.0',
      selectedDlssFgVersion: '0.110.222',
      selectedDlssNeuralVersion: '5.1.0.2',
      overrideStack: 'renodx' as const,
      upscalerMode: 'DLSS Quality' as const,
      neuralModelScale: 85 as const,
      nexus222FgMode: 'off' as const,
      nexus222PerfProfile: 'Balanced Pacing' as const,
      disableInGameMsaaConfirmed: true,
      multiplayerOverrideUnlocked: false,
      installedFiles: [],
      originalStateBackedUp: false,
    },
    lastModified: '2026-12-02 12:00',
  });

  // 1. Stream same directory twice (e.g. Steam manifest + Steam common folder) -> deduplicated to 1 entry
  const g1 = makeGame(
    'game_3dmark',
    '3DMark',
    'F:\\SteamLibrary\\steamapps\\common\\3DMark\\bin\\x64',
    '3DMark.exe',
  );
  state = appReducer(state, {
    type: 'APPEND_STREAMED_SCAN_GAME',
    game: g1,
    timestamp: '2026-12-02 12:01',
  });
  state = appReducer(state, {
    type: 'APPEND_STREAMED_SCAN_GAME',
    game: { ...g1, installPath: 'f:/steamlibrary/steamapps/common/3dmark/bin/x64/' },
    timestamp: '2026-12-02 12:01',
  });
  assert.equal(state.games.length, 1);
  assert.equal(state.lastScanAddedCount, 1);

  // 2. Stream a second install on a different drive (G:\) that happens to share a legacy ID -> both kept with distinct IDs!
  const g2DifferentDrive = makeGame(
    'game_3dmark',
    '3DMark',
    'G:\\SteamLibrary\\steamapps\\common\\3DMark\\bin\\x64',
    '3DMark.exe',
  );
  state = appReducer(state, {
    type: 'APPEND_STREAMED_SCAN_GAME',
    game: g2DifferentDrive,
    timestamp: '2026-12-02 12:02',
  });
  assert.equal(state.games.length, 2);
  assert.notEqual(
    state.games[0].id,
    state.games[1].id,
    'Games installed across separate drives must never share duplicate React keys',
  );
});

test('v0.7.0 GitHub main release self-updater parser, NSIS finish/desktop shortcut prompts, UI cleanup, and version sync are verified', () => {
  assert.equal(compareSemverVersions('0.8.0', '0.7.0'), 1);
  assert.equal(compareSemverVersions('v0.7.0', '0.7.0'), 0);
  assert.equal(compareSemverVersions('0.6.0', '0.7.0'), -1);

  const mockReleases = [
    {
      tag_name: 'v0.9.0-beta.1',
      prerelease: true,
      draft: false,
      target_commitish: 'main',
      assets: [],
    },
    {
      tag_name: 'v0.8.0',
      name: 'ngx-inspector v0.8.0',
      prerelease: false,
      draft: false,
      target_commitish: 'main',
      published_at: '2026-12-10T18:00:00Z',
      html_url: 'https://github.com/ARS-Nova401/ngx-inspector/releases/tag/v0.8.0',
      body: '## Highlights\nFaster multi-drive scanner and OLED deep black.',
      assets: [
        {
          name: 'ngx-inspector_0.8.0_x64-portable.exe',
          browser_download_url:
            'https://github.com/ARS-Nova401/ngx-inspector/releases/download/v0.8.0/ngx-inspector_0.8.0_x64-portable.exe',
          size: 8912896,
        },
        {
          name: 'ngx-inspector_0.8.0_x64-setup.exe',
          browser_download_url:
            'https://github.com/ARS-Nova401/ngx-inspector/releases/download/v0.8.0/ngx-inspector_0.8.0_x64-setup.exe',
          size: 3040870,
        },
      ],
    },
  ];

  const setupUpdate = parseGithubAppReleaseUpdate(mockReleases, '0.7.0', false);
  assert.equal(setupUpdate.updateAvailable, true);
  assert.equal(setupUpdate.latestVersion, '0.8.0');
  assert.equal(setupUpdate.assetName, 'ngx-inspector_0.8.0_x64-setup.exe');

  const portableUpdate = parseGithubAppReleaseUpdate(mockReleases, '0.7.0', true);
  assert.equal(portableUpdate.updateAvailable, true);
  assert.equal(portableUpdate.assetName, 'ngx-inspector_0.8.0_x64-portable.exe');

  const upToDate = parseGithubAppReleaseUpdate(mockReleases, '0.8.0', false);
  assert.equal(upToDate.updateAvailable, false);

  // Verify NSIS installer includes Desktop Shortcut component & Start Program finish checkbox
  const nsi = fs.readFileSync(path.resolve(process.cwd(), 'src-tauri/installer.nsi'), 'utf8');
  assert.ok(nsi.includes('MUI_PAGE_COMPONENTS'), 'NSIS must include Components page for Desktop Shortcut prompt');
  assert.ok(nsi.includes('Create Desktop Shortcut'), 'NSIS must offer Create Desktop Shortcut option');
  assert.ok(nsi.includes('$DESKTOP\\ngx-inspector.lnk'), 'NSIS must create and clean up $DESKTOP\\ngx-inspector.lnk');
  assert.ok(nsi.includes('MUI_FINISHPAGE_RUN'), 'NSIS Finish page must prompt to start ngx-inspector after install');

  // Verify obsolete RustSourcePanel and Windows .exe / Defender clutter are removed
  assert.equal(
    fs.existsSync(path.resolve(process.cwd(), 'src/components/RustSourcePanel.tsx')),
    false,
    'RustSourcePanel.tsx must be deleted',
  );
  const settingsView = fs.readFileSync(
    path.resolve(process.cwd(), 'src/components/SettingsView.tsx'),
    'utf8',
  );
  assert.equal(settingsView.includes('Windows Defender &amp; SmartScreen'), false);
  assert.equal(settingsView.includes('Windows .exe Release: Download Prebuilt'), false);
  assert.ok(settingsView.includes('ngx-inspector Application Updates'));

  // Verify version sync across manifests
  const pkg = JSON.parse(fs.readFileSync(path.resolve(process.cwd(), 'package.json'), 'utf8'));
  const tauriConf = JSON.parse(
    fs.readFileSync(path.resolve(process.cwd(), 'src-tauri/tauri.conf.json'), 'utf8'),
  );
  assert.equal(pkg.version, BUILD_INFO.version);
  assert.equal(tauriConf.version, BUILD_INFO.version);
});

test('v0.8.0 Curated DRS presets calculate (Hz - 3) cap, enforce per-game Power Management scoping, and diff/merge selectively', () => {
  assert.equal(computeReflexFpsCap(144), 141);
  assert.equal(computeReflexFpsCap(240), 237);
  assert.equal(computeReflexFpsCap(120), 117);

  const perGamePresets = buildCuratedDrsPresets(144, false);
  assert.equal(perGamePresets.length, 3);

  const latency = perGamePresets.find((p) => p.id === 'ultra_low_latency')!;
  assert.equal(latency.settings.find((s) => s.settingId === 0x0005f543)?.settingValue, '2');
  assert.equal(latency.settings.find((s) => s.settingId === 0x10835002)?.settingValue, '141');
  assert.equal(
    latency.settings.find((s) => s.settingId === 0x00a879cf)?.settingValue,
    String(0x47814940),
  );

  const clarity = perGamePresets.find((p) => p.id === 'dlss_max_clarity')!;
  assert.equal(
    clarity.settings.find((s) => s.settingId === 0x00738e8f)?.settingValue,
    String(0xfffffffc),
  );
  assert.equal(clarity.settings.find((s) => s.settingId === 0x0019bb68)?.settingValue, '0');
  assert.equal(clarity.settings.find((s) => s.settingId === 0x10d2bb16)?.settingValue, '1');
  assert.equal(clarity.settings.find((s) => s.settingId === 0x101e61a9)?.settingValue, '16');
  assert.equal(clarity.settings.find((s) => s.settingId === 0x000f00ba)?.settingValue, '1');
  assert.equal(clarity.settings.find((s) => s.settingId === 0x000f00bb)?.settingValue, '1');

  const stutterPerGame = buildCuratedDrsPresets(144, false).find(
    (p) => p.id === 'stutter_shader_opt',
  )!;
  assert.equal(
    stutterPerGame.settings.find((s) => s.settingId === 0x00ac8497)?.settingValue,
    '10240',
  );
  assert.equal(
    stutterPerGame.settings.find((s) => s.settingId === 0x1057eb71)?.settingValue,
    '1',
    'Per-game Stutter preset must include Power Management Mode = Prefer Maximum Performance',
  );

  const globalPresets = buildCuratedDrsPresets(144, true);
  const stutterGlobal = globalPresets.find((p) => p.id === 'stutter_shader_opt')!;
  assert.equal(
    stutterGlobal.settings.some((s) => s.settingId === 0x1057eb71),
    false,
    'Global Base Profile must NOT include Prefer Maximum Performance Power Management Mode',
  );

  // Diff against Cyberpunk 2077 (already has 16x AF, lacks LOD bias -> Unchanged + Added)
  const state = createInitialAppState({ includeDemoGames: true });
  const cp = state.games.find((g) => g.id === 'cyberpunk_2077')!;
  const xml = generatePresetsNipXml([clarity], cp.executable, cp.title);
  const diff = computeClientNipDiff(cp.executable, xml, cp);
  assert.equal(diff.items.length, 6);
  assert.equal(
    diff.items.find((i) => i.settingId === 0x101e61a9)?.status,
    'Unchanged',
  );
  assert.ok(diff.addedCount >= 3);

  // Selective merge filters strictly to chosen Setting IDs and maps back to Inspector overrides
  const filteredXml = filterNipXmlBySettingIds(xml, [0x00738e8f, 0x000f00ba]);
  const parsedFiltered = parseClientNipXml(filteredXml);
  assert.equal(parsedFiltered.settings.length, 2);
  const mapped = mapNipXmlToInspectorOverrides(xml, [0x00738e8f, 0x000f00ba]);
  assert.equal(mapped.lod_bias_dx, 'neg_0_500');
  assert.equal(mapped.rebar_feature, 'enabled');
  assert.equal(mapped.anisotropic_filtering, undefined);
});

test('v0.8.0 Starter profile registry matches strict schema, real Node SHA-256 digests, URL allowlist, and Rust v0.8.0 wiring', () => {
  assert.equal(isValidRegistryManifest(DEFAULT_STARTER_REGISTRY), true);
  assert.ok(DEFAULT_STARTER_REGISTRY.profiles.length >= 6);

  for (const profile of DEFAULT_STARTER_REGISTRY.profiles) {
    const xml = getBundledStarterNipXml(profile.id);
    assert.ok(xml, `Bundled XML must exist for ${profile.id}`);
    const nodeSha = crypto.createHash('sha256').update(xml, 'utf8').digest('hex');
    assert.equal(computeSha256HexSync(xml), nodeSha, 'Pure TS SHA-256 must match Node crypto byte-for-byte');
    assert.equal(profile.sha256, nodeSha, `Starter profile ${profile.id} sha256 must match exact XML digest`);
  }

  // URL validator allows GitHub raw HTTPS and rejects HTTP/loopback/arbitrary hosts
  assert.equal(
    validateClientRegistryUrl(
      'https://raw.githubusercontent.com/ARS-Nova401/ngx-inspector/main/profiles-index.json',
    ).ok,
    true,
  );
  assert.equal(validateClientRegistryUrl('http://raw.githubusercontent.com/a.json').ok, false);
  assert.equal(validateClientRegistryUrl('https://127.0.0.1/a.json').ok, false);
  assert.equal(validateClientRegistryUrl('https://169.254.169.254/latest').ok, false);
  assert.equal(validateClientRegistryUrl('https://untrusted.example.com/a.json').ok, false);

  const matchingExes = collectMatchingExecutables([DEFAULT_STARTER_REGISTRY]);
  assert.equal(matchingExes.has('cyberpunk2077.exe'), true);
  assert.equal(matchingExes.has('bioshock2hd.exe'), true);

  // Reducer persists valid registry URLs and ignores invalid ones
  let state = createInitialAppState();
  state = appReducer(state, { type: 'SET_MONITOR_REFRESH_RATE', hz: 240 });
  assert.equal(state.monitorRefreshRateHz, 240);
  state = appReducer(state, {
    type: 'ADD_PROFILE_REGISTRY_URL',
    url: 'https://raw.githubusercontent.com/ARS-Nova401/ngx-profiles/main/profiles-index.json',
  });
  state = appReducer(state, {
    type: 'ADD_PROFILE_REGISTRY_URL',
    url: 'http://localhost:8080/evil.json',
  });
  assert.equal(state.profileRegistryUrls.length, 1);

  // Verify Rust Profile Hub modules, Cargo deps, command registration, and 0.9.0 version sync
  assert.equal(BUILD_INFO.version, '0.9.0');
  const cargoToml = fs.readFileSync(path.resolve(process.cwd(), 'src-tauri/Cargo.toml'), 'utf8');
  assert.ok(cargoToml.includes('version = "0.9.0"'));
  assert.ok(cargoToml.includes('quick-xml'));
  assert.ok(cargoToml.includes('sha2'));

  const libRs = fs.readFileSync(path.resolve(process.cwd(), 'src-tauri/src/lib.rs'), 'utf8');
  for (const cmd of [
    'preview_nip_diff',
    'apply_nip_with_backup',
    'list_profile_backups',
    'restore_profile_backup',
    'fetch_profile_registry',
    'download_and_verify_nip',
  ]) {
    assert.ok(libRs.includes(cmd), `src-tauri/src/lib.rs must register ${cmd}`);
  }
  assert.equal(fs.existsSync(path.resolve(process.cwd(), 'src-tauri/src/nip_manager.rs')), true);
  assert.equal(fs.existsSync(path.resolve(process.cwd(), 'src-tauri/src/profile_sync.rs')), true);
});

test('Three separate per-game states require fresh runtime log proof and never treat DLLs on disk as Active', () => {
  let state = createInitialAppState({ includeDemoGames: true });

  // 1. Fresh install on disk without launching the game -> Files: Verified, Launch: Not verified, Neural: Not verified
  state = appReducer(state, {
    type: 'INSTALL_GAME_DLSS5',
    gameId: 'doom_eternal',
    timestamp: '2026-12-03 08:00',
  });
  const doomOnDiskOnly = state.games.find((g) => g.id === 'doom_eternal')!;
  const statusDiskOnly = deriveThreePartGameStatus(doomOnDiskOnly);
  assert.equal(statusDiskOnly.filesInstalled.state, 'verified');
  assert.equal(statusDiskOnly.filesInstalled.label, 'Verified');
  assert.equal(statusDiskOnly.modLoadedLastLaunch.state, 'not_verified');
  assert.equal(statusDiskOnly.modLoadedLastLaunch.label, 'Not verified');
  assert.equal(statusDiskOnly.neuralRenderingVerified.state, 'not_verified');
  assert.equal(statusDiskOnly.neuralRenderingVerified.label, 'Not verified');
  assert.equal(statusDiskOnly.overallCardSummary, 'Files Installed · Not Verified');

  // 2. Stale log from older session -> remains Not verified
  state = appReducer(state, {
    type: 'SET_GAME_DLSS5_DISK_STATE',
    gameId: 'doom_eternal',
    installed: true,
    installedFiles: ['dxgi.dll', 'nvngx_dlssnr.dll'],
    originalStateBackedUp: true,
    installStatus: 'verified',
    modLoadedStatus: 'not_verified',
    modLoadedDetail: 'ReShade.log predates current installation session',
    neuralVerifiedStatus: 'not_verified',
    timestamp: '2026-12-03 08:05',
  });
  const statusStale = deriveThreePartGameStatus(
    state.games.find((g) => g.id === 'doom_eternal')!,
  );
  assert.equal(statusStale.modLoadedLastLaunch.state, 'not_verified');
  assert.equal(statusStale.neuralRenderingVerified.state, 'not_verified');

  // 3. Fresh launch with verified ReShade + Neural runtime logs -> Loaded & Verified
  state = appReducer(state, {
    type: 'SET_GAME_DLSS5_DISK_STATE',
    gameId: 'doom_eternal',
    installed: true,
    installedFiles: ['dxgi.dll', 'dlss5-feed.addon64', 'nvngx_dlssnr.dll'],
    originalStateBackedUp: true,
    installStatus: 'verified',
    modLoadedStatus: 'loaded',
    modLoadedDetail: 'Confirmed in ReShade.log on last launch',
    neuralVerifiedStatus: 'verified',
    neuralVerifiedDetail: 'nvngx_dlssnr pipeline initialized in dlss5-feed.log',
    timestamp: '2026-12-03 08:10',
  });
  const statusVerified = deriveThreePartGameStatus(
    state.games.find((g) => g.id === 'doom_eternal')!,
  );
  assert.equal(statusVerified.filesInstalled.label, 'Verified');
  assert.equal(statusVerified.modLoadedLastLaunch.label, 'Loaded');
  assert.equal(statusVerified.neuralRenderingVerified.label, 'Verified');
  assert.equal(statusVerified.overallCardSummary, 'Neural Rendering Verified');
});

test('Post-update folder verification reports exact changed/missing files, uses "Files changed" wording, and never auto-reinstalls', () => {
  let state = createInitialAppState({ includeDemoGames: true });

  // Simulate a game update modifying dxgi.dll and deleting dlss5-feed.addon64
  state = appReducer(state, {
    type: 'SET_GAME_DLSS5_DISK_STATE',
    gameId: 'cyberpunk_2077',
    installed: false,
    installedFiles: ['dxgi.dll', 'ReShadePreset.ini'],
    originalStateBackedUp: true,
    installStatus: 'files_changed',
    changedFiles: ['dxgi.dll', 'ReShade.ini'],
    missingFiles: ['dlss5-feed.addon64'],
    modLoadedStatus: 'loaded',
    neuralVerifiedStatus: 'verified',
    timestamp: '2026-12-03 08:20',
  });

  const cp = state.games.find((g) => g.id === 'cyberpunk_2077')!;
  const threePart = deriveThreePartGameStatus(cp);
  const drift = describeFileChanges(cp.dlss5);

  assert.equal(cp.dlss5.installed, false, 'Must not silently pretend installation is intact or auto-reinstall');
  assert.equal(threePart.filesInstalled.state, 'files_changed');
  assert.equal(threePart.filesInstalled.label, 'Files changed');
  assert.equal(threePart.needsRepair, true);
  assert.equal(
    threePart.modLoadedLastLaunch.state,
    'not_verified',
    'Changed files must invalidate stale launch verification',
  );
  assert.equal(threePart.neuralRenderingVerified.state, 'not_verified');

  assert.equal(drift.hasDrift, true);
  assert.equal(drift.headline, 'Files changed');
  assert.equal(
    /steam update detected/i.test(`${drift.headline} ${drift.explanation}`),
    false,
    'Must never claim unverified "Steam update detected"',
  );
  assert.deepEqual(drift.changedFiles, ['dxgi.dll', 'ReShade.ini']);
  assert.deepEqual(drift.missingFiles, ['dlss5-feed.addon64']);

  // Rust backend source must also never contain "Steam update detected"
  const dlss5Rs = fs.readFileSync(path.resolve(process.cwd(), 'src-tauri/src/dlss5.rs'), 'utf8');
  assert.equal(/steam update detected/i.test(dlss5Rs), false);
});

test('Copy Diagnostics builds a readable report and strips Windows usernames, local paths, emails, and tokens', () => {
  let state = createInitialAppState({ includeDemoGames: true });
  state = appReducer(state, {
    type: 'SET_GAME_DLSS5_DISK_STATE',
    gameId: 'cyberpunk_2077',
    installed: false,
    installedFiles: ['dxgi.dll'],
    originalStateBackedUp: true,
    installStatus: 'files_changed',
    changedFiles: ['C:\\Users\\schel\\Games\\Cyberpunk 2077\\bin\\x64\\dxgi.dll'],
    missingFiles: ['\\\\NAS-SERVER\\SteamShare\\Cyberpunk 2077\\nvngx_dlssnr.dll'],
    lastError:
      'Access denied writing C:\\Users\\schel\\AppData\\Local\\ngx-inspector\\cache\\nvngx_dlss.dll for user schel@example.com with token ghp_1234567890abcdefghijklmnopqrstuv',
    timestamp: '2026-12-03 08:30',
  });

  const cp = state.games.find((g) => g.id === 'cyberpunk_2077')!;
  const report = buildGameDiagnosticsReport({
    appVersion: '0.8.0',
    game: cp,
  });

  assert.ok(report.includes('ngx-inspector Diagnostics (v0.8.0)'));
  assert.ok(report.includes('Game: Cyberpunk 2077 (Cyberpunk2077.exe,'));
  assert.ok(report.includes('Detected Renderer: DX12 (Native DLSS)'));
  assert.ok(report.includes('Selected Stack:'));
  assert.ok(report.includes('DLL Versions: DLSS SR v'));
  assert.ok(report.includes('DLSS FG v'));
  assert.ok(report.includes('Neural Runtime v'));
  assert.ok(report.includes('Files Installed: Files changed'));
  assert.ok(report.includes('Mod Loaded (Last Launch): Not verified'));
  assert.ok(report.includes('Neural Rendering Verified: Not verified'));
  assert.ok(report.includes('dxgi.dll'));

  // Privacy assertions: zero usernames, local drive paths, UNC hosts, emails, or tokens
  assert.equal(report.includes('schel'), false, 'Windows username must never appear in diagnostics');
  assert.equal(report.includes('C:\\Users'), false, 'Local C:\\Users path must be redacted');
  assert.equal(report.includes('NAS-SERVER'), false, 'UNC server path must be redacted');
  assert.equal(report.includes('schel@example.com'), false, 'Email must be redacted');
  assert.equal(report.includes('ghp_1234567890'), false, 'Token must be redacted');

  const posixRedacted = redactSensitivePathsAndTokens(
    'Failed opening /home/arsnova/.local/share/Steam/steamapps/common/Game/dxgi.dll and %LOCALAPPDATA%\\ngx-inspector\\ngx_state.json',
  );
  assert.equal(posixRedacted.includes('arsnova'), false);
  assert.equal(posixRedacted.includes('%LOCALAPPDATA%'), false);
  assert.ok(posixRedacted.includes('<redacted-path>/dxgi.dll'));
});

test('Opening and closing game detail modal preserves library search, filters, sort order, and supports Dark Aero Acrylic theme', () => {
  let state = createInitialAppState({ includeDemoGames: true });
  state = appReducer(state, { type: 'SET_LIBRARY_SEARCH', query: 'dx12' });
  state = appReducer(state, { type: 'SET_LIBRARY_LAUNCHER', launcher: 'Steam' });
  state = appReducer(state, { type: 'SET_LIBRARY_API', api: 'DX12' });
  state = appReducer(state, { type: 'SET_LIBRARY_DLSS_FILTER', enabled: true });
  state = appReducer(state, { type: 'SET_LIBRARY_SORT', sort: 'title_desc' });
  state = appReducer(state, { type: 'SET_DARK_VARIANT', variant: 'acrylic_dark' });

  const filtered = filterAndSortLibraryGames(state.games, {
    searchQuery: state.librarySearch,
    launcherFilter: state.libraryLauncherFilter,
    apiFilter: state.libraryApiFilter,
    dlss5ActiveOnly: state.libraryDlssFilter,
    sortBy: state.librarySort,
  });
  assert.ok(filtered.length >= 1);
  if (filtered.length >= 2) {
    assert.ok(filtered[0].title.localeCompare(filtered[1].title) >= 0);
  }

  // Open game modal -> activeNav stays 'library' and all library filter/sort state stays intact
  state = appReducer(state, { type: 'OPEN_GAME_PAGE', gameId: filtered[0].id });
  assert.equal(state.activeNav, 'library');
  assert.equal(state.selectedGameId, filtered[0].id);
  assert.equal(state.activeGameTab, 'dlss5');

  // Close game modal -> exact search, launcher, API, DLSS filter, sort, and theme remain untouched
  state = appReducer(state, { type: 'CLOSE_GAME_PAGE' });
  assert.equal(state.selectedGameId, null);
  assert.equal(state.activeNav, 'library');
  assert.equal(state.librarySearch, 'dx12');
  assert.equal(state.libraryLauncherFilter, 'Steam');
  assert.equal(state.libraryApiFilter, 'DX12');
  assert.equal(state.libraryDlssFilter, true);
  assert.equal(state.librarySort, 'title_desc');
  assert.equal(state.darkVariant, 'acrylic_dark');
});

test('Clean desktop initial state, family-prefixed disk cache isolation, and non-destructive APPLY_GPU_OPTIMAL_DLSS5 tuning work accurately', () => {
  const cleanDesktopState = createInitialAppState({ includeDemoCatalog: false });
  assert.equal(cleanDesktopState.games.length, 0);
  assert.equal(
    cleanDesktopState.dlssCatalog.every((v) => !v.cachedLocally),
    true,
    'Desktop initial state must start with zero synthetic cached DLSS binaries',
  );
  assert.equal(
    cleanDesktopState.dependencies.every((d) => !d.installed),
    true,
    'Desktop initial state must start with zero synthetic installed dependencies',
  );

  // Matching only dlss_sr_310_9_1_0 must NOT mark 310.9.1.0 FG/RR entries cached;
  // matching dlss_fg_0_110_222 must only mark DLSS FG 0.110.222 cached
  const isolatedCacheState = appReducer(cleanDesktopState, {
    type: 'APPLY_DISK_CACHE_INVENTORY',
    cachedDlssVersions: ['dlss_sr_310_9_1_0', 'dlss_fg_0_110_222'],
    cachedDependencyIds: ['nvidia_dlss_sdk'],
  });
  assert.equal(
    isolatedCacheState.dlssCatalog.find((v) => v.id === 'dlss_sr_310_9_1')?.cachedLocally,
    true,
  );
  assert.equal(
    isolatedCacheState.dlssCatalog.find((v) => v.id === 'dlss_fg_310_9_1')?.cachedLocally,
    false,
  );
  assert.equal(
    isolatedCacheState.dlssCatalog.find((v) => v.id === 'dlss_rr_310_9_1')?.cachedLocally,
    false,
  );
  assert.equal(
    isolatedCacheState.dlssCatalog.find((v) => v.id === 'dlss_fg_nexus222')?.cachedLocally,
    true,
  );
  assert.equal(
    isolatedCacheState.dependencies.find((d) => d.id === 'nvidia_dlss_sdk')?.installed,
    true,
  );
  assert.equal(
    isolatedCacheState.dependencies.find((d) => d.id === 'reshade_addon')?.installed,
    false,
  );

  // APPLY_GPU_OPTIMAL_DLSS5 on uninstalled DX11 game must tune safely without marking installed
  let demoState = createInitialAppState({ includeDemoGames: true });
  const dx11Game = demoState.games.find((g) => g.api === 'DX11' && !g.dlss5.installed)!;
  demoState = appReducer(demoState, {
    type: 'SET_SELECTED_GPU',
    gpuId: 'rtx_50_series',
  });
  demoState = appReducer(demoState, {
    type: 'APPLY_GPU_OPTIMAL_DLSS5',
    gameId: dx11Game.id,
    timestamp: '2026-12-06 10:00',
  });
  const tuned = demoState.games.find((g) => g.id === dx11Game.id)!;
  assert.equal(tuned.dlss5.installed, false);
  assert.equal(tuned.dlss5.enabled, false);
  assert.equal(tuned.dlss5.installedFiles.length, 0);
  assert.equal(tuned.dlss5.disableInGameMsaaConfirmed, true);
  assert.equal(tuned.driverOverrides.aa_mode_selector, 'override');
  assert.equal(tuned.driverOverrides.aa_setting_samples, 'none');
});

test('APPEND_STREAMED_SCAN_GAMES_BATCH deduplicates, disambiguates cross-drive collisions, preserves detectedDlssVersions, and supports undoable game removal', () => {
  let state = createInitialAppState({ includeDemoCatalog: false });
  const baseGame = (id: string, installPath: string) => ({
    id,
    title: 'Control Ultimate',
    executable: 'Control_DX12.exe',
    installPath,
    launcher: 'Steam' as const,
    artworkPalette: ['#0f172a', '#1e293b', '#65a30d'] as [string, string, string],
    titleAccent: 'default' as const,
    api: 'DX12' as const,
    exeArchitecture: 'x64' as const,
    hasNativeDlss: true,
    isMultiplayer: false,
    genre: 'Steam Title',
    detectedDlssVersions: {
      srVersion: '310.9.1.0',
      fgVersion: '310.9.1.0',
      rrVersion: '310.9.1.0',
      hasSwappedBackup: false,
    },
    driverOverrides: {},
    dlss5: {
      enabled: false,
      installed: false,
      selectedDlssSrVersion: '310.9.1.0',
      selectedDlssFgVersion: '0.110.222',
      selectedDlssNeuralVersion: '5.1.0.2',
      overrideStack: 'renodx' as const,
      upscalerMode: 'DLSS Quality' as const,
      neuralModelScale: 85 as const,
      nexus222FgMode: 'off' as const,
      nexus222PerfProfile: 'Balanced Pacing' as const,
      disableInGameMsaaConfirmed: false,
      multiplayerOverrideUnlocked: false,
      installedFiles: [],
      originalStateBackedUp: false,
    },
    lastModified: '2026-12-06 11:00',
  });

  state = appReducer(state, {
    type: 'APPEND_STREAMED_SCAN_GAMES_BATCH',
    games: [
      baseGame('game_control', 'C:\\Games\\Control'),
      baseGame('game_control', 'c:/games/control/'),
      baseGame('game_control', 'D:\\Games\\Control'),
    ],
    timestamp: '2026-12-06 11:01',
  });

  assert.equal(state.games.length, 2);
  assert.equal(state.lastScanAddedCount, 2);
  assert.notEqual(state.games[0].id, state.games[1].id);
  assert.equal(state.games[0].detectedDlssVersions?.srVersion, '310.9.1.0');
  assert.equal(state.games[1].detectedDlssVersions?.rrVersion, '310.9.1.0');

  const removedId = state.games[0].id;
  state = appReducer(state, { type: 'REMOVE_GAME', gameId: removedId });
  assert.equal(state.games.length, 1);
  assert.equal(state.lastRemovedGame?.id, removedId);

  state = appReducer(state, { type: 'RESTORE_REMOVED_GAME' });
  assert.equal(state.games.length, 2);
  assert.equal(state.lastRemovedGame, null);

  const secondId = state.games[1].id;
  state = appReducer(state, { type: 'REMOVE_GAME', gameId: secondId });
  assert.equal(state.lastRemovedGame?.id, secondId);
  state = appReducer(state, { type: 'DISMISS_REMOVED_GAME' });
  assert.equal(state.lastRemovedGame, null);
  assert.equal(state.games.length, 1);
});

test('Shareable registry export, SemVer prerelease sorting, .nip UTF-8/decimal hygiene, and legacy/non-NVIDIA GPU detection behave correctly', () => {
  const state = createInitialAppState({ includeDemoGames: true });
  const cp = state.games.find((g) => g.id === 'cyberpunk_2077')!;
  const xml = exportGameToNipXml(cp, INSPECTOR_PARAMETERS);

  assert.ok(xml.includes('encoding="utf-8"'));
  assert.equal(xml.includes('<ValueType>Bitmask</ValueType>'), false);

  // Import negative signed 32-bit decimal (-4 == 0xFFFFFFFC == neg_0_500 for 0x00738E8F)
  const negativeDecimalNip = `<?xml version="1.0" encoding="utf-8"?>
<ArrayOfProfile>
  <Profile>
    <ProfileName>Test Profile</ProfileName>
    <Executeables>
      <string>Cyberpunk2077.exe</string>
    </Executeables>
    <Settings>
      <ProfileSetting>
        <SettingID>${0x00738e8f}</SettingID>
        <SettingValue>-4</SettingValue>
        <ValueType>Dword</ValueType>
      </ProfileSetting>
    </Settings>
  </Profile>
</ArrayOfProfile>`;
  const parsedNeg = importNipXmlOverrides(negativeDecimalNip, INSPECTOR_PARAMETERS);
  assert.equal(parsedNeg.matchedOverrides.lod_bias_dx, 'neg_0_500');

  const shared = buildShareableRegistryEntry(cp, xml, 'Test Author');
  assert.equal(shared.sha256, computeSha256HexSync(xml));
  assert.equal(shared.entry.sha256, shared.sha256);
  assert.deepEqual(shared.entry.executables, [cp.executable]);
  assert.equal(
    isValidRegistryManifest({
      registry_name: 'Community Test Registry',
      updated_at: '2026-12-06',
      profiles: [shared.entry],
    }),
    true,
  );

  // SemVer 2.0.0 prerelease ordering
  assert.equal(compareSemverVersions('0.8.0', '0.8.0-beta.1'), 1);
  assert.equal(compareSemverVersions('0.8.0-beta.1', '0.8.0-alpha.2'), 1);
  assert.equal(compareSemverVersions('0.8.0-rc.10', '0.8.0-rc.2'), 1);
  assert.equal(compareSemverVersions('0.8.0-alpha.1', '0.8.0'), -1);

  // Legacy Turing/Pascal & non-NVIDIA GPU detection
  const rtx20 = detectInstalledRtxSeries('NVIDIA GeForce RTX 2080 Ti');
  assert.equal(rtx20.gpuId, 'rtx_30_series');
  assert.equal(rtx20.isLegacyRtx, true);
  assert.equal(rtx20.isNonNvidia, undefined);

  const radeon = detectInstalledRtxSeries('AMD Radeon RX 7900 XTX');
  assert.equal(radeon.isNonNvidia, true);
  const intelArc = detectInstalledRtxSeries('Intel(R) Arc(TM) A770 Graphics');
  assert.equal(intelArc.isNonNvidia, true);
});







