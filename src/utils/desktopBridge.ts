import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  AeroEffectLevel,
  Dlss5InstallStatus,
  Dlss5StackId,
  ExeArchitecture,
  GameProfile,
  GraphicsApi,
  LauncherName,
  RtxGpuSpec,
  ScanFolderEntry,
  ThemeMode,
} from '../types/domain';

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

export interface LiveGpuTelemetry {
  available: boolean;
  gpuName: string;
  seriesId: RtxGpuSpec['id'];
  driverVersion: string;
  coreClockMhz: number;
  memoryClockMhz: number;
  tempC: number;
  hotspotTempC: number;
  vramUsedGb: number;
  vramTotalGb: number;
  gpuUtilPct: number;
  powerW: number;
  fanPct: number;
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
  message: string;
}

export interface NipFileImportResult {
  fileName: string;
  content: string;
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
  originalStateBackedUp: boolean;
  inGameHotkeys: string[];
  summary: string;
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
  };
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
    raw === 'incomplete' ||
    raw === 'not_installed'
  ) {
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
    },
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

export async function desktopPollGpuTelemetry(): Promise<LiveGpuTelemetry | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<LiveGpuTelemetry>('poll_gpu_telemetry');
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
    originalStateBackedUp: boolean;
    inGameHotkeys: string[];
    summary: string;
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
  };
}

export async function desktopLaunchGame(
  game: GameProfile,
  preferDirectExe = false,
): Promise<LaunchGameResult | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<LaunchGameResult>('launch_game', {
    req: {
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

export async function desktopUninstallDlss5FromGame(
  gameId: string,
  installPath: string,
): Promise<Dlss5OperationResult | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<Dlss5OperationResult>('uninstall_dlss5_from_game', {
    gameId,
    installPath,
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
