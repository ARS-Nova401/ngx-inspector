import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  AeroEffectLevel,
  DetectedDlssVersions,
  Dlss5InstallStatus,
  Dlss5StackId,
  ExeArchitecture,
  GameProfile,
  GraphicsApi,
  LauncherName,
  ModLoadedStatus,
  NeuralVerifiedStatus,
  RtxGpuSpec,
  ScanFolderEntry,
  ThemeMode,
} from '../types/domain';
import type {
  BackupEntry,
  NipDiffResult,
  ProfileRegistryManifest,
} from './drsPresets';

export type { DetectedDlssVersions };

export interface DesktopInfo {
  version: string;
  isPortable: boolean;
  dataDir: string;
  cacheDir: string;
  profilesDir: string;
  backupsDir: string;
  toolsDir: string;
  hasNvidiaInspectorTool: boolean;
}

export interface GpuAdapterSummary {
  index: number;
  name: string;
  seriesId: RtxGpuSpec['id'];
  driverVersion: string;
  vramTotalGb: number;
  backend: string;
}

export interface LiveGpuTelemetry {
  available: boolean;
  gpuIndex?: number;
  gpuCount?: number;
  gpuName: string;
  seriesId: RtxGpuSpec['id'];
  driverVersion: string;
  coreClockMhz: number;
  memoryClockMhz: number;
  tempC: number;
  hotspotTempC?: number | null;
  vramUsedGb: number;
  vramTotalGb: number;
  gpuUtilPct: number;
  memUtilPct?: number | null;
  powerW: number;
  powerLimitW?: number | null;
  fanPct: number;
  pstate?: string | null;
  telemetryBackend?: string;
}

export interface GithubDlssReleaseItem {
  id: string;
  version: string;
  releaseDate: string;
  releaseUrl: string;
  downloadUrl: string;
  assetName: string;
  sizeMb: string;
  notes: string;
}

export interface DownloadAssetResult {
  success: boolean;
  tag: string;
  cachedPath: string;
  fileCount: number;
  files: string[];
  message: string;
}

export interface ApplyNipResult {
  success: boolean;
  nipPath: string;
  appliedToDriver: boolean;
  usedInspectorTool: boolean;
  backendUsed?: string;
  message: string;
}

export interface NipFileImportResult {
  fileName: string;
  content: string;
}

export interface DlssSwapResult {
  success: boolean;
  swappedFiles: string[];
  message: string;
  versions: DetectedDlssVersions;
}

export interface NgxIndicatorStatus {
  enabled: boolean;
  rawValue: number;
  registryPath: string;
  requiresAdmin: boolean;
  message: string;
}

export interface BackupRestoreDiffItem {
  settingId: string;
  settingName: string;
  currentValue?: string | null;
  backupValue?: string | null;
  changeKind: string;
}

export interface BackupRestoreDiff {
  backupPath: string;
  profileName: string;
  totalBackupSettings: number;
  totalCurrentSettings: number;
  changes: BackupRestoreDiffItem[];
}

export interface GameSessionEndedEvent {
  gameId?: string | null;
  installPath: string;
  executable: string;
  modLoadedStatus: ModLoadedStatus;
  modLoadedDetail?: string | null;
  neuralVerifiedStatus: NeuralVerifiedStatus;
  neuralVerifiedDetail?: string | null;
}

export interface Dlss5DiskInspection {
  installStatus: Dlss5InstallStatus;
  installed: boolean;
  exeArchitecture: ExeArchitecture;
  detectedApi: GraphicsApi;
  proxyDllName: string;
  consumerDllName?: string;
  detectedStackLabel?: string;
  presentFiles: string[];
  missingFiles: string[];
  changedFiles?: string[];
  originalStateBackedUp: boolean;
  inGameHotkeys: string[];
  modLoadedStatus?: ModLoadedStatus;
  modLoadedDetail?: string;
  neuralVerifiedStatus?: NeuralVerifiedStatus;
  neuralVerifiedDetail?: string;
  summary: string;
  detectedDlssVersions?: DetectedDlssVersions;
}

export interface Dlss5InstallProgressEvent {
  gameId: string;
  stepIndex: number;
  totalSteps: number;
  stepTitle: string;
  detail: string;
  status: 'running' | 'done' | 'error';
}

export interface Dlss5OperationResult {
  success: boolean;
  installedFiles: string[];
  backedUpFiles: string[];
  backupDir: string;
  message: string;
  inspection?: Dlss5DiskInspection;
}

export interface LaunchGameResult {
  success: boolean;
  method: string;
  target: string;
  message: string;
}

export interface CachedDiskInventory {
  cachedDlssVersions: string[];
  cachedDependencyIds: string[];
  hasNvidiaInspector: boolean;
}

export interface DisplayMetrics {
  physicalWidth: number;
  physicalHeight: number;
  logicalWidth: number;
  logicalHeight: number;
  viewportWidth: number;
  viewportHeight: number;
  scaleFactor: number;
  monitorName?: string;
  refreshRateHz?: number | null;
}

export interface ScanBatchProgressEvent {
  driveKey: string;
  scannedPath: string;
  game: GameProfile | null;
  totalFoundSoFar: number;
  activeDrives: string[];
  completedTasks: number;
  totalTasks: number;
}

export interface AppReleaseUpdateInfo {
  currentVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  releaseName: string;
  publishedAt: string;
  releaseUrl: string;
  downloadUrl: string;
  assetName: string;
  assetSizeMb: string;
  notes: string;
  isPortable: boolean;
}

export interface AppUpdateActionResult {
  success: boolean;
  downloadedPath: string;
  launchedInstaller: boolean;
  message: string;
}

interface RawScanBatchProgressEvent {
  driveKey: string;
  scannedPath: string;
  game?: RawScannedGame | null;
  totalFoundSoFar: number;
  activeDrives: string[];
  completedTasks: number;
  totalTasks: number;
}

interface RawScannedGame {
  id: string;
  title: string;
  executable: string;
  launcher: string;
  installPath: string;
  api: string;
  exeArchitecture?: string;
  hasNativeDlss: boolean;
  isMultiplayer: boolean;
  antiCheatName?: string;
  steamAppId?: string;
  customArtworkUrl?: string;
  titleAccent?: string;
  genre: string;
  lastModified: string;
  driverOverrides: Record<string, string>;
  dlss5: {
    enabled: boolean;
    installed: boolean;
    selectedDlssSrVersion: string;
    selectedDlssFgVersion: string;
    selectedDlssNeuralVersion: string;
    overrideStack: string;
    upscalerMode: string;
    neuralModelScale: number;
    nexus222FgMode: string;
    nexus222PerfProfile: string;
    disableInGameMsaaConfirmed: boolean;
    multiplayerOverrideUnlocked: boolean;
    installedFiles: string[];
    originalStateBackedUp: boolean;
    restoredToOriginalAt?: string;
    installStatus?: string;
    detectedStackLabel?: string;
    missingFiles?: string[];
    changedFiles?: string[];
    modLoadedStatus?: string;
    modLoadedDetail?: string;
    neuralVerifiedStatus?: string;
    neuralVerifiedDetail?: string;
  };
  detectedDlssVersions?: DetectedDlssVersions;
}

interface RawScanGamesResult {
  games: RawScannedGame[];
  folderCounts: Record<string, number>;
  scannedFolderCount: number;
}

const PALETTES: [string, string, string][] = [
  ['#132238', '#1e3a5f', '#65a30d'],
  ['#1c1917', '#292524', '#0ea5e9'],
  ['#172030', '#1e293b', '#10b981'],
  ['#1f1b2e', '#312e81', '#84cc16'],
  ['#182226', '#26383e', '#22c55e'],
];

function pickDeterministicPalette(seed: string): [string, string, string] {
  let hash = 0;
  for (let i = 0; i < seed.length; i += 1) {
    hash = (hash * 31 + seed.charCodeAt(i)) >>> 0;
  }
  return PALETTES[hash % PALETTES.length];
}

function normalizeLauncher(raw: string): LauncherName {
  if (
    raw === 'Steam' ||
    raw === 'Epic Games' ||
    raw === 'Xbox' ||
    raw === 'Battle.net' ||
    raw === 'GOG' ||
    raw === 'EA App' ||
    raw === 'Ubisoft Connect' ||
    raw === 'Rockstar Games' ||
    raw === 'Custom'
  ) {
    return raw;
  }
  return 'Custom';
}

function normalizeApi(raw: string): GraphicsApi {
  if (raw === 'DX12' || raw === 'DX11' || raw === 'Vulkan' || raw === 'DX9_10') {
    return raw;
  }
  return 'DX11';
}

function normalizeInstallStatus(raw?: string): Dlss5InstallStatus | undefined {
  if (
    raw === 'verified' ||
    raw === 'external_detected' ||
    raw === 'files_changed' ||
    raw === 'incomplete' ||
    raw === 'not_installed'
  ) {
    return raw;
  }
  return undefined;
}

function normalizeModLoadedStatus(raw?: string): ModLoadedStatus | undefined {
  if (raw === 'loaded' || raw === 'not_verified' || raw === 'error') {
    return raw;
  }
  return undefined;
}

function normalizeNeuralVerifiedStatus(raw?: string): NeuralVerifiedStatus | undefined {
  if (raw === 'verified' || raw === 'not_verified' || raw === 'error') {
    return raw;
  }
  return undefined;
}

function normalizeScannedGame(raw: RawScannedGame): GameProfile {
  return {
    id: raw.id,
    title: raw.title,
    executable: raw.executable,
    installPath: raw.installPath,
    launcher: normalizeLauncher(raw.launcher),
    steamAppId: raw.steamAppId,
    customArtworkUrl: raw.customArtworkUrl,
    artworkPalette: pickDeterministicPalette(raw.title + raw.executable),
    titleAccent: 'default',
    api: normalizeApi(raw.api),
    exeArchitecture: raw.exeArchitecture === 'x86' ? 'x86' : 'x64',
    hasNativeDlss: raw.hasNativeDlss,
    isMultiplayer: raw.isMultiplayer,
    antiCheatName: raw.antiCheatName,
    genre: raw.genre || 'PC Title',
    driverOverrides: raw.driverOverrides || {},
    dlss5: {
      enabled: raw.dlss5.enabled,
      installed: raw.dlss5.installed,
      selectedDlssSrVersion: raw.dlss5.selectedDlssSrVersion || '310.9.1.0',
      selectedDlssFgVersion: raw.dlss5.selectedDlssFgVersion || '0.110.222',
      selectedDlssNeuralVersion: raw.dlss5.selectedDlssNeuralVersion || '5.1.0.2',
      overrideStack: (raw.dlss5.overrideStack as Dlss5StackId) || 'renodx',
      upscalerMode:
        (raw.dlss5.upscalerMode as GameProfile['dlss5']['upscalerMode']) || 'DLSS Quality',
      neuralModelScale: ([50, 67, 75, 85, 100].includes(raw.dlss5.neuralModelScale)
        ? raw.dlss5.neuralModelScale
        : 85) as GameProfile['dlss5']['neuralModelScale'],
      nexus222FgMode:
        (raw.dlss5.nexus222FgMode as GameProfile['dlss5']['nexus222FgMode']) || 'off',
      nexus222PerfProfile:
        raw.dlss5.nexus222PerfProfile === 'Throughput Priority' ||
        raw.dlss5.nexus222PerfProfile === 'Visual Fidelity'
          ? raw.dlss5.nexus222PerfProfile
          : 'Balanced Pacing',
      disableInGameMsaaConfirmed: Boolean(raw.dlss5.disableInGameMsaaConfirmed),
      multiplayerOverrideUnlocked: Boolean(raw.dlss5.multiplayerOverrideUnlocked),
      installedFiles: Array.isArray(raw.dlss5.installedFiles)
        ? raw.dlss5.installedFiles
        : [],
      originalStateBackedUp: Boolean(raw.dlss5.originalStateBackedUp),
      restoredToOriginalAt: raw.dlss5.restoredToOriginalAt,
      installStatus: normalizeInstallStatus(raw.dlss5.installStatus),
      detectedStackLabel: raw.dlss5.detectedStackLabel,
      missingFiles: Array.isArray(raw.dlss5.missingFiles) ? raw.dlss5.missingFiles : [],
      changedFiles: Array.isArray(raw.dlss5.changedFiles) ? raw.dlss5.changedFiles : [],
      modLoadedStatus: normalizeModLoadedStatus(raw.dlss5.modLoadedStatus),
      modLoadedDetail: raw.dlss5.modLoadedDetail,
      neuralVerifiedStatus: normalizeNeuralVerifiedStatus(raw.dlss5.neuralVerifiedStatus),
      neuralVerifiedDetail: raw.dlss5.neuralVerifiedDetail,
    },
    detectedDlssVersions: raw.detectedDlssVersions
      ? {
          srVersion: raw.detectedDlssVersions.srVersion ?? undefined,
          fgVersion: raw.detectedDlssVersions.fgVersion ?? undefined,
          rrVersion: raw.detectedDlssVersions.rrVersion ?? undefined,
          srPath: raw.detectedDlssVersions.srPath ?? undefined,
          fgPath: raw.detectedDlssVersions.fgPath ?? undefined,
          rrPath: raw.detectedDlssVersions.rrPath ?? undefined,
          hasSwappedBackup: Boolean(raw.detectedDlssVersions.hasSwappedBackup),
        }
      : undefined,
    lastModified: raw.lastModified,
  };
}

/** Returns true strictly when running inside the compiled native Rust Tauri Windows desktop app. */
export function isDesktopRuntime(): boolean {
  if (typeof window === 'undefined') return false;
  try {
    return isTauri() || Boolean((window as unknown as Record<string, unknown>).__TAURI_INTERNALS__);
  } catch {
    return false;
  }
}

export async function desktopGetInfo(): Promise<DesktopInfo | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<DesktopInfo>('get_desktop_info');
}

export async function desktopLoadPersistedState(): Promise<string | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<string | null>('load_persisted_state');
}

export async function desktopSavePersistedState(json: string): Promise<void> {
  if (!isDesktopRuntime()) return;
  await invoke('save_persisted_state', { json });
}

export async function desktopListCachedItems(): Promise<CachedDiskInventory | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<CachedDiskInventory>('list_cached_items');
}

export async function desktopOpenPathInExplorer(targetPath: string): Promise<void> {
  if (!isDesktopRuntime()) return;
  await invoke('open_path_in_explorer', { targetPath });
}

export async function desktopOpenExternalUrl(url: string): Promise<void> {
  if (!isDesktopRuntime()) return;
  await invoke('open_external_url', { url });
}

export async function desktopGetDefaultScanFolders(): Promise<ScanFolderEntry[] | null> {
  if (!isDesktopRuntime()) return null;
  const raw = await invoke<ScanFolderEntry[]>('get_default_scan_folders');
  return raw.map((item) => ({
    ...item,
    launcher: normalizeLauncher(item.launcher),
  }));
}

export async function desktopPickScanFolder(): Promise<string | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<string | null>('pick_scan_folder');
}

export async function desktopPickGameExecutable(
  timestamp: string,
): Promise<GameProfile | null> {
  if (!isDesktopRuntime()) return null;
  const raw = await invoke<RawScannedGame | null>('pick_game_executable', { timestamp });
  return raw ? normalizeScannedGame(raw) : null;
}

export async function desktopScanGamesOnDisk(
  folders: ScanFolderEntry[],
  timestamp: string,
): Promise<{
  games: GameProfile[];
  folderCounts: Record<string, number>;
  scannedFolderCount: number;
} | null> {
  if (!isDesktopRuntime()) return null;
  const raw = await invoke<RawScanGamesResult>('scan_games_on_disk', {
    folders,
    timestamp,
  });
  return {
    games: raw.games.map(normalizeScannedGame),
    folderCounts: raw.folderCounts,
    scannedFolderCount: raw.scannedFolderCount,
  };
}

export async function desktopListGpus(): Promise<GpuAdapterSummary[] | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<GpuAdapterSummary[]>('list_gpus');
}

export async function desktopPollGpuTelemetry(
  gpuIndex?: number,
): Promise<LiveGpuTelemetry | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<LiveGpuTelemetry>('poll_gpu_telemetry', {
    gpuIndex: typeof gpuIndex === 'number' ? gpuIndex : null,
  });
}

export async function desktopFetchGithubDlssReleases(): Promise<GithubDlssReleaseItem[] | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<GithubDlssReleaseItem[]>('fetch_github_dlss_releases');
}

export async function desktopDownloadDlssVersion(
  versionId: string,
  version: string,
  downloadUrl: string,
): Promise<DownloadAssetResult | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<DownloadAssetResult>('download_dlss_version', {
    versionId,
    version,
    downloadUrl,
  });
}

export async function desktopDeleteCachedDlssVersion(versionSlug: string): Promise<void> {
  if (!isDesktopRuntime()) return;
  await invoke('delete_cached_dlss_version', { versionSlug });
}

export async function desktopSyncDependency(
  depId: string,
  githubRepo: string,
): Promise<DownloadAssetResult | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<DownloadAssetResult>('sync_and_download_dependency', {
    depId,
    githubRepo,
  });
}

export async function desktopDeleteCachedDependency(depId: string): Promise<void> {
  if (!isDesktopRuntime()) return;
  await invoke('delete_cached_dependency', { depId });
}

export async function desktopApplyNipProfile(
  gameTitle: string,
  nipXml: string,
): Promise<ApplyNipResult | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<ApplyNipResult>('apply_nip_profile', { gameTitle, nipXml });
}

export async function desktopExportNipFile(
  defaultName: string,
  nipXml: string,
): Promise<string | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<string | null>('export_nip_file', { defaultName, nipXml });
}

export async function desktopImportNipFile(): Promise<NipFileImportResult | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<NipFileImportResult | null>('import_nip_file');
}

export async function desktopInstallDlss5ToGame(
  game: GameProfile,
): Promise<Dlss5OperationResult | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<Dlss5OperationResult>('install_dlss5_to_game', {
    req: {
      gameId: game.id,
      gameTitle: game.title,
      installPath: game.installPath,
      executable: game.executable,
      api: game.api,
      overrideStack: game.dlss5.overrideStack,
      selectedDlssSrVersion: game.dlss5.selectedDlssSrVersion,
      selectedDlssNeuralVersion: game.dlss5.selectedDlssNeuralVersion,
      upscalerMode: game.dlss5.upscalerMode,
      neuralModelScale: game.dlss5.neuralModelScale,
      nexus222FgMode: game.dlss5.nexus222FgMode,
      nexus222PerfProfile: game.dlss5.nexus222PerfProfile,
      autoDownloadMissing: true,
    },
  });
}

export async function desktopInspectGameDlss5(
  gameId: string,
  installPath: string,
  executable: string,
): Promise<Dlss5DiskInspection | null> {
  if (!isDesktopRuntime()) return null;
  const raw = await invoke<{
    installStatus: string;
    installed: boolean;
    exeArchitecture: string;
    detectedApi: string;
    proxyDllName: string;
    consumerDllName?: string;
    detectedStackLabel?: string;
    presentFiles: string[];
    missingFiles: string[];
    changedFiles?: string[];
    originalStateBackedUp: boolean;
    inGameHotkeys: string[];
    modLoadedStatus?: string;
    modLoadedDetail?: string;
    neuralVerifiedStatus?: string;
    neuralVerifiedDetail?: string;
    summary: string;
    detectedDlssVersions?: DetectedDlssVersions;
  }>('inspect_game_dlss5_status', {
    gameId,
    installPath,
    executable,
  });
  return {
    ...raw,
    installStatus: normalizeInstallStatus(raw.installStatus) ?? 'not_installed',
    exeArchitecture: raw.exeArchitecture === 'x86' ? 'x86' : 'x64',
    detectedApi: normalizeApi(raw.detectedApi),
    modLoadedStatus: normalizeModLoadedStatus(raw.modLoadedStatus),
    neuralVerifiedStatus: normalizeNeuralVerifiedStatus(raw.neuralVerifiedStatus),
  };
}

export async function desktopLaunchGame(
  game: GameProfile,
  preferDirectExe = false,
): Promise<LaunchGameResult | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<LaunchGameResult>('launch_game', {
    req: {
      gameId: game.id,
      title: game.title,
      installPath: game.installPath,
      executable: game.executable,
      launcher: game.launcher,
      steamAppId: game.steamAppId ?? null,
      preferDirectExe,
    },
  });
}

export async function desktopListenDlss5Progress(
  handler: (evt: Dlss5InstallProgressEvent) => void,
): Promise<UnlistenFn | null> {
  if (!isDesktopRuntime()) return null;
  return listen<Dlss5InstallProgressEvent>('dlss5-install-progress', (event) => {
    handler(event.payload);
  });
}

export async function desktopListenGameSessionEnded(
  handler: (evt: GameSessionEndedEvent) => void,
): Promise<UnlistenFn | null> {
  if (!isDesktopRuntime()) return null;
  return listen<{
    gameId?: string | null;
    installPath: string;
    executable: string;
    modLoadedStatus: string;
    modLoadedDetail?: string | null;
    neuralVerifiedStatus: string;
    neuralVerifiedDetail?: string | null;
  }>('game-session-ended', (event) => {
    const p = event.payload;
    handler({
      ...p,
      modLoadedStatus: normalizeModLoadedStatus(p.modLoadedStatus) ?? 'not_verified',
      neuralVerifiedStatus:
        normalizeNeuralVerifiedStatus(p.neuralVerifiedStatus) ?? 'not_verified',
    });
  });
}

export async function desktopUninstallDlss5FromGame(
  gameId: string,
  installPath: string,
  executable?: string,
): Promise<Dlss5OperationResult | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<Dlss5OperationResult>('uninstall_dlss5_from_game', {
    gameId,
    installPath,
    executable: executable ?? null,
  });
}

export async function desktopApplyWindowAppearance(
  theme: ThemeMode,
  aeroEffect: AeroEffectLevel,
  dpiScalePercent: number,
): Promise<void> {
  if (!isDesktopRuntime()) return;
  await invoke('apply_window_appearance', {
    theme,
    aeroEffect,
    dpiScalePercent,
  });
}

export async function desktopGetDisplayMetrics(): Promise<DisplayMetrics | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<DisplayMetrics>('get_display_metrics');
}

export async function desktopListenDisplayMetrics(
  handler: (metrics: DisplayMetrics) => void,
): Promise<UnlistenFn | null> {
  if (!isDesktopRuntime()) return null;
  return listen<DisplayMetrics>('display-metrics-changed', (event) => {
    handler(event.payload);
  });
}

export async function desktopListenGameScanBatch(
  handler: (evt: ScanBatchProgressEvent) => void,
): Promise<UnlistenFn | null> {
  if (!isDesktopRuntime()) return null;
  return listen<RawScanBatchProgressEvent>('game-scan-batch', (event) => {
    const p = event.payload;
    handler({
      driveKey: p.driveKey,
      scannedPath: p.scannedPath,
      game: p.game ? normalizeScannedGame(p.game) : null,
      totalFoundSoFar: p.totalFoundSoFar,
      activeDrives: Array.isArray(p.activeDrives) ? p.activeDrives : [],
      completedTasks: p.completedTasks ?? 0,
      totalTasks: p.totalTasks ?? 0,
    });
  });
}

export function compareSemverVersions(a: string, b: string): number {
  const splitSemver = (v: string): { nums: number[]; pre: string[] } => {
    const noBuild = v.trim().replace(/^[vV]/, '').split('+')[0];
    const dashIdx = noBuild.indexOf('-');
    const coreRaw = dashIdx >= 0 ? noBuild.slice(0, dashIdx) : noBuild;
    const preRaw = dashIdx >= 0 ? noBuild.slice(dashIdx + 1) : '';
    const nums = coreRaw.split('.').map((part) => {
      const n = Number.parseInt(part, 10);
      return Number.isFinite(n) ? n : 0;
    });
    const pre = preRaw
      ? preRaw
          .split('.')
          .map((s) => s.trim())
          .filter(Boolean)
      : [];
    return { nums, pre };
  };

  const sa = splitSemver(a);
  const sb = splitSemver(b);
  const len = Math.max(sa.nums.length, sb.nums.length, 3);
  for (let i = 0; i < len; i += 1) {
    const da = sa.nums[i] ?? 0;
    const db = sb.nums[i] ?? 0;
    if (da > db) return 1;
    if (da < db) return -1;
  }

  // SemVer 2.0.0: normal version has higher precedence than a pre-release version
  if (sa.pre.length === 0 && sb.pre.length === 0) return 0;
  if (sa.pre.length === 0) return 1;
  if (sb.pre.length === 0) return -1;

  const preLen = Math.max(sa.pre.length, sb.pre.length);
  for (let i = 0; i < preLen; i += 1) {
    const ia = sa.pre[i];
    const ib = sb.pre[i];
    if (ia === undefined) return -1;
    if (ib === undefined) return 1;
    const numA = /^\d+$/.test(ia) ? Number.parseInt(ia, 10) : null;
    const numB = /^\d+$/.test(ib) ? Number.parseInt(ib, 10) : null;
    if (numA !== null && numB !== null) {
      if (numA !== numB) return numA > numB ? 1 : -1;
    } else if (numA !== null) {
      // Numeric identifiers always have lower precedence than non-numeric identifiers
      return -1;
    } else if (numB !== null) {
      return 1;
    } else if (ia !== ib) {
      return ia > ib ? 1 : -1;
    }
  }
  return 0;
}

/**
 * Pure parser for `https://api.github.com/repos/ARS-Nova401/ngx-inspector/releases`
 * targeting the `main` release branch and selecting Setup vs Portable `.exe` assets.
 */
export function parseGithubAppReleaseUpdate(
  releasesJson: unknown,
  currentVersion: string,
  isPortable: boolean,
): AppReleaseUpdateInfo {
  const cleanCurrent = currentVersion.trim().replace(/^[vV]/, '');
  const fallbackUrl = 'https://github.com/ARS-Nova401/ngx-inspector/releases';

  if (!Array.isArray(releasesJson)) {
    return {
      currentVersion: cleanCurrent,
      latestVersion: cleanCurrent,
      updateAvailable: false,
      releaseName: `ngx-inspector v${cleanCurrent}`,
      publishedAt: '',
      releaseUrl: fallbackUrl,
      downloadUrl: '',
      assetName: '',
      assetSizeMb: '0.0',
      notes: 'No release feed returned from GitHub.',
      isPortable,
    };
  }

  let bestRel: Record<string, unknown> | null = null;
  let bestVersion = '0.0.0';

  for (const rawItem of releasesJson) {
    if (!rawItem || typeof rawItem !== 'object') continue;
    const rel = rawItem as Record<string, unknown>;
    if (rel.draft === true || rel.prerelease === true) continue;

    const commitish =
      typeof rel.target_commitish === 'string' ? rel.target_commitish.trim().toLowerCase() : '';
    // Keep official main-branch releases (or tag commits whose target_commitish is a 40-char SHA from main)
    if (
      commitish &&
      commitish !== 'main' &&
      commitish !== 'master' &&
      !/^[0-9a-f]{7,40}$/.test(commitish)
    ) {
      continue;
    }

    const rawTag = typeof rel.tag_name === 'string' ? rel.tag_name.trim() : '';
    const candidateVer = rawTag.replace(/^[vV]/, '');
    if (!candidateVer || !/^\d+\.\d+/.test(candidateVer)) continue;

    if (!bestRel || compareSemverVersions(candidateVer, bestVersion) > 0) {
      bestRel = rel;
      bestVersion = candidateVer;
    }
  }

  if (!bestRel) {
    return {
      currentVersion: cleanCurrent,
      latestVersion: cleanCurrent,
      updateAvailable: false,
      releaseName: `ngx-inspector v${cleanCurrent}`,
      publishedAt: '',
      releaseUrl: fallbackUrl,
      downloadUrl: '',
      assetName: '',
      assetSizeMb: '0.0',
      notes: 'You are running the latest main release.',
      isPortable,
    };
  }

  const assets = Array.isArray(bestRel.assets) ? bestRel.assets : [];
  let chosenAsset: Record<string, unknown> | null = null;

  for (const a of assets) {
    if (!a || typeof a !== 'object') continue;
    const asset = a as Record<string, unknown>;
    const name = typeof asset.name === 'string' ? asset.name : '';
    const lower = name.toLowerCase();
    if (!lower.endsWith('.exe')) continue;
    if (isPortable && lower.includes('portable')) {
      chosenAsset = asset;
      break;
    }
    if (!isPortable && (lower.includes('setup') || lower.includes('installer'))) {
      chosenAsset = asset;
      break;
    }
  }

  if (!chosenAsset) {
    chosenAsset =
      (assets.find(
        (a) =>
          a &&
          typeof a === 'object' &&
          typeof (a as { name?: unknown }).name === 'string' &&
          String((a as { name: string }).name)
            .toLowerCase()
            .endsWith('.exe'),
      ) as Record<string, unknown> | undefined) ?? null;
  }

  const assetName = chosenAsset && typeof chosenAsset.name === 'string' ? chosenAsset.name : '';
  const downloadUrl =
    chosenAsset && typeof chosenAsset.browser_download_url === 'string'
      ? chosenAsset.browser_download_url
      : '';
  const sizeBytes =
    chosenAsset && typeof chosenAsset.size === 'number' && Number.isFinite(chosenAsset.size)
      ? chosenAsset.size
      : 0;
  const assetSizeMb = sizeBytes > 0 ? (sizeBytes / (1024 * 1024)).toFixed(1) : '0.0';
  const publishedRaw = typeof bestRel.published_at === 'string' ? bestRel.published_at : '';
  const publishedAt = publishedRaw ? publishedRaw.slice(0, 10) : '';
  const releaseUrl =
    typeof bestRel.html_url === 'string' && bestRel.html_url ? bestRel.html_url : fallbackUrl;
  const releaseName =
    typeof bestRel.name === 'string' && bestRel.name.trim()
      ? bestRel.name.trim()
      : `ngx-inspector v${bestVersion}`;
  const rawBody = typeof bestRel.body === 'string' ? bestRel.body.trim() : '';
  const firstSummaryLine =
    rawBody
      .split(/\r?\n/)
      .map((l) =>
        l
          .replace(/^#+\s*/, '')
          .replace(/^[-*]\s+/, '')
          .replace(/\*\*|__|`/g, '')
          .trim(),
      )
      .find((l) => l.length > 0) ?? `Official main branch release v${bestVersion}.`;

  return {
    currentVersion: cleanCurrent,
    latestVersion: bestVersion,
    updateAvailable: compareSemverVersions(bestVersion, cleanCurrent) > 0,
    releaseName,
    publishedAt,
    releaseUrl,
    downloadUrl,
    assetName,
    assetSizeMb,
    notes: firstSummaryLine.slice(0, 220),
    isPortable,
  };
}

export async function desktopCheckAppUpdate(): Promise<AppReleaseUpdateInfo | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<AppReleaseUpdateInfo>('check_app_update');
}

export async function desktopDownloadAndApplyAppUpdate(
  downloadUrl: string,
  assetName: string,
): Promise<AppUpdateActionResult | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<AppUpdateActionResult>('download_and_apply_app_update', {
    downloadUrl,
    assetName,
  });
}

export async function desktopPreviewNipDiff(
  targetExe: string,
  incomingNipXml: string,
): Promise<NipDiffResult | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<NipDiffResult>('preview_nip_diff', {
    targetExe,
    incomingNipXml,
  });
}

export async function desktopApplyNipWithBackup(
  targetExe: string,
  incomingNipXml: string,
  selectedSettingIds: number[] | null,
): Promise<string | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<string>('apply_nip_with_backup', {
    targetExe,
    incomingNipXml,
    selectedSettingIds,
  });
}

export async function desktopListProfileBackups(): Promise<BackupEntry[] | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<BackupEntry[]>('list_profile_backups');
}

export async function desktopPreviewBackupRestoreDiff(
  backupPath: string,
): Promise<BackupRestoreDiff | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<BackupRestoreDiff>('preview_backup_restore_diff', { backupPath });
}

export async function desktopRestoreProfileBackup(backupPath: string): Promise<void> {
  if (!isDesktopRuntime()) return;
  await invoke('restore_profile_backup', { backupPath });
}

export async function desktopDeleteProfileBackup(backupPath: string): Promise<void> {
  if (!isDesktopRuntime()) return;
  await invoke('delete_profile_backup', { backupPath });
}

export async function desktopFetchProfileRegistry(
  url: string,
): Promise<ProfileRegistryManifest | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<ProfileRegistryManifest>('fetch_profile_registry', { url });
}

export async function desktopDownloadAndVerifyNip(
  nipUrl: string,
  expectedSha256: string,
): Promise<string | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<string>('download_and_verify_nip', {
    nipUrl,
    expectedSha256,
  });
}

export async function desktopGetNgxDlssIndicator(): Promise<NgxIndicatorStatus | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<NgxIndicatorStatus>('get_ngx_dlss_indicator');
}

export async function desktopSetNgxDlssIndicator(
  enabled: boolean,
): Promise<NgxIndicatorStatus | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<NgxIndicatorStatus>('set_ngx_dlss_indicator', { enabled });
}

export async function desktopInspectGameDlssVersions(
  gameId: string,
  installPath: string,
): Promise<DetectedDlssVersions | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<DetectedDlssVersions>('inspect_game_dlss_versions', {
    gameId,
    installPath,
  });
}

export async function desktopSwapGameDlssDlls(
  gameId: string,
  installPath: string,
  executable: string,
  srVersion?: string | null,
  fgVersion?: string | null,
  rrVersion?: string | null,
): Promise<DlssSwapResult | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<DlssSwapResult>('swap_game_dlss_dlls', {
    gameId,
    installPath,
    executable,
    srVersion: srVersion ?? null,
    fgVersion: fgVersion ?? null,
    rrVersion: rrVersion ?? null,
  });
}

export async function desktopRestoreGameDlssDlls(
  gameId: string,
  installPath: string,
  executable: string,
): Promise<DlssSwapResult | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<DlssSwapResult>('restore_game_dlss_dlls', {
    gameId,
    installPath,
    executable,
  });
}

export async function desktopSaveCustomArtwork(
  gameId: string,
  bytes: number[],
): Promise<string | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<string>('save_custom_artwork', { gameId, bytes });
}

export async function desktopRemoveCustomArtwork(gameId: string): Promise<void> {
  if (!isDesktopRuntime()) return;
  await invoke('remove_custom_artwork', { gameId });
}

export async function desktopToggleDetachedPerfHud(): Promise<boolean | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<boolean>('toggle_detached_perf_hud');
}

