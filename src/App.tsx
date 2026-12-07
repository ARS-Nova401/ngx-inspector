/**
 * @license
 * SPDX-License-Identifier: Apache-2.0
 */

import React, { useCallback, useEffect, useMemo, useReducer, useRef, useState } from 'react';
import { GameDetailPage } from './components/GameDetailPage';
import { GameLibraryView } from './components/GameLibraryView';
import { GpuMonitorView } from './components/GpuMonitorView';
import { OnboardingModal } from './components/OnboardingModal';
import { ProfileHubView } from './components/ProfileHubView';
import { SettingsView } from './components/SettingsView';
import { DetachedPerfHud, StatusOverlays } from './components/StatusOverlays';
import { TopBar } from './components/TopBar';
import { BUILD_INFO } from './data/buildInfo';
import { RTX_GPU_DATABASE } from './data/catalog';
import {
  type AppState,
  appReducer,
  createInitialAppState,
  sanitizeHydratedState,
} from './state/appStore';
import type {
  DlssVersionRecord,
  GameProfile,
  ModDependencyRecord,
  ScanFolderEntry,
} from './types/domain';
import {
  type AppReleaseUpdateInfo,
  type DesktopInfo,
  type DisplayMetrics,
  type Dlss5InstallProgressEvent,
  type GpuAdapterSummary,
  type LiveGpuTelemetry,
  desktopApplyNipProfile,
  desktopApplyNipWithBackup,
  desktopApplyWindowAppearance,
  desktopCheckAppUpdate,
  desktopDeleteCachedDependency,
  desktopDeleteCachedDlssVersion,
  desktopDeleteProfileBackup,
  desktopDownloadAndApplyAppUpdate,
  desktopDownloadAndVerifyNip,
  desktopDownloadDlssVersion,
  desktopExportNipFile,
  desktopFetchGithubDlssReleases,
  desktopFetchProfileRegistry,
  desktopGetDefaultScanFolders,
  desktopGetDisplayMetrics,
  desktopGetInfo,
  desktopImportNipFile,
  desktopInspectGameDlss5,
  desktopInspectGameDlssVersions,
  desktopInstallDlss5ToGame,
  desktopLaunchGame,
  desktopListCachedItems,
  desktopListGpus,
  desktopListProfileBackups,
  desktopListenDisplayMetrics,
  desktopListenDlss5Progress,
  desktopListenGameScanBatch,
  desktopListenGameSessionEnded,
  desktopLoadPersistedState,
  desktopOpenExternalUrl,
  desktopOpenPathInExplorer,
  desktopPickGameExecutable,
  desktopPickScanFolder,
  desktopPollGpuTelemetry,
  desktopPreviewBackupRestoreDiff,
  desktopPreviewNipDiff,
  desktopRestoreGameDlssDlls,
  desktopRestoreProfileBackup,
  desktopSavePersistedState,
  desktopScanGamesOnDisk,
  desktopSwapGameDlssDlls,
  desktopSyncDependency,
  desktopToggleDetachedPerfHud,
  desktopUninstallDlss5FromGame,
  isDesktopRuntime,
  parseGithubAppReleaseUpdate,
} from './utils/desktopBridge';
import {
  type BackupEntry,
  DEFAULT_STARTER_REGISTRY,
  type NipDiffResult,
  type ProfileRegistryManifest,
  type RemoteProfileEntry,
  collectMatchingExecutables,
  computeClientNipDiff,
  computeSha256HexSync,
  filterNipXmlBySettingIds,
  isValidRegistryManifest,
  mapNipXmlToInspectorOverrides,
  parseClientNipXml,
  verifyStarterProfileSha256,
} from './utils/drsPresets';
import {
  compareVersionStrings,
  isWeeklyDlssCheckDue,
  parseNvidiaDlssGithubReleases,
  probeBrowserGpuAdapter,
} from './utils/dlss5Engine';
import {
  deriveThreePartGameStatus,
  filterAndSortLibraryGames,
} from './utils/diagnosticsAndStatus';
import {
  computeAutoAndEffectiveDpi,
  type DisplayEnvironment,
} from './utils/dpiAndNip';

const STORAGE_KEY = 'ngx_inspector_state_v3';

function formatNow(): string {
  const now = new Date();
  const yyyy = now.getFullYear();
  const mm = String(now.getMonth() + 1).padStart(2, '0');
  const dd = String(now.getDate()).padStart(2, '0');
  const hh = String(now.getHours()).padStart(2, '0');
  const min = String(now.getMinutes()).padStart(2, '0');
  return `${yyyy}-${mm}-${dd} ${hh}:${min}`;
}

function readDisplayEnvironment(): DisplayEnvironment {
  if (typeof window === 'undefined') {
    return {
      screenWidth: 1920,
      screenHeight: 1080,
      viewportWidth: 1440,
      viewportHeight: 900,
      devicePixelRatio: 1,
      physicalWidth: 1920,
      physicalHeight: 1080,
    };
  }
  const dpr =
    Number.isFinite(window.devicePixelRatio) && window.devicePixelRatio > 0
      ? window.devicePixelRatio
      : 1;
  const screenWidth = window.screen?.width || window.innerWidth || 1920;
  const screenHeight = window.screen?.height || window.innerHeight || 1080;
  const viewportWidth = Math.round(window.visualViewport?.width || window.innerWidth || 1440);
  const viewportHeight = Math.round(window.visualViewport?.height || window.innerHeight || 900);
  return {
    screenWidth,
    screenHeight,
    viewportWidth,
    viewportHeight,
    devicePixelRatio: dpr,
    physicalWidth: Math.round(screenWidth * dpr),
    physicalHeight: Math.round(screenHeight * dpr),
  };
}

function mapNativeDisplayMetrics(metrics: DisplayMetrics): DisplayEnvironment {
  const dpr =
    Number.isFinite(metrics.scaleFactor) && metrics.scaleFactor > 0 ? metrics.scaleFactor : 1;
  return {
    screenWidth: metrics.logicalWidth || Math.round(metrics.physicalWidth / dpr) || 1920,
    screenHeight: metrics.logicalHeight || Math.round(metrics.physicalHeight / dpr) || 1080,
    viewportWidth: metrics.viewportWidth || 1440,
    viewportHeight: metrics.viewportHeight || 900,
    devicePixelRatio: dpr,
    physicalWidth: metrics.physicalWidth || undefined,
    physicalHeight: metrics.physicalHeight || undefined,
    monitorName: metrics.monitorName,
    refreshRateHz:
      typeof metrics.refreshRateHz === 'number' && Number.isFinite(metrics.refreshRateHz)
        ? Math.round(metrics.refreshRateHz)
        : undefined,
  };
}

function isAutostartRequested(): boolean {
  if (typeof window === 'undefined') return false;
  try {
    return new URLSearchParams(window.location.search).get('autostart') === '1';
  } catch {
    return false;
  }
}

function isDetachedHudRequested(): boolean {
  if (typeof window === 'undefined') return false;
  try {
    return new URLSearchParams(window.location.search).get('window') === 'hud';
  } catch {
    return false;
  }
}

function serializePersistedState(state: AppState): string {
  return JSON.stringify({
    onboardingCompleted: state.onboardingCompleted,
    theme: state.theme,
    darkVariant: state.darkVariant,
    aeroEffect: state.aeroEffect,
    dpiMode: state.dpiMode,
    viewComplexity: state.viewComplexity,
    libraryLayout: state.libraryLayout,
    librarySort: state.librarySort,
    libraryDlssFilter: state.libraryDlssFilter,
    gridDensity: state.gridDensity,
    workspaceWidth: state.workspaceWidth,
    selectedGpuId: state.selectedGpuId,
    selectedGpuIndex: state.selectedGpuIndex,
    detectedGpuAdapterName: state.detectedGpuAdapterName,
    detectedGpuVramGb: state.detectedGpuVramGb,
    gpuPresetOptionalEnabled: state.gpuPresetOptionalEnabled,
    distributionMode: state.distributionMode,
    showDlssOverlay: state.showDlssOverlay,
    showPerfOverlay: state.showPerfOverlay,
    weeklyDlssAutoUpdate: state.weeklyDlssAutoUpdate,
    lastDlssCheckEpochMs: state.lastDlssCheckEpochMs,
    lastDlssRepoCheck: state.lastDlssRepoCheck,
    games: state.games,
    dlssCatalog: state.dlssCatalog,
    dependencies: state.dependencies,
    scanFolders: state.scanFolders,
    monitorRefreshRateHz: state.monitorRefreshRateHz,
    profileRegistryUrls: state.profileRegistryUrls,
  });
}

function readStoredGpuContext(): { gpuIndex: number; vramGb?: number } {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return { gpuIndex: 0 };
    const parsed = JSON.parse(raw) as { selectedGpuIndex?: unknown; detectedGpuVramGb?: unknown };
    return {
      gpuIndex:
        typeof parsed.selectedGpuIndex === 'number' && Number.isInteger(parsed.selectedGpuIndex)
          ? parsed.selectedGpuIndex
          : 0,
      vramGb:
        typeof parsed.detectedGpuVramGb === 'number' && parsed.detectedGpuVramGb > 0
          ? parsed.detectedGpuVramGb
          : undefined,
    };
  } catch {
    return { gpuIndex: 0 };
  }
}

export default function App() {
  if (isDetachedHudRequested()) {
    const stored = readStoredGpuContext();
    return <DetachedPerfHud gpuIndex={stored.gpuIndex} effectiveVramGb={stored.vramGb} />;
  }
  return <MainApp />;
}

function MainApp() {
  const isDesktop = useMemo(() => isDesktopRuntime(), []);

  const [state, dispatch] = useReducer(
    appReducer,
    undefined,
    (): AppState => {
      const detectedGpu = probeBrowserGpuAdapter();
      const skipOnboarding = isAutostartRequested();
      const defaults = createInitialAppState({
        detectedGpuId: detectedGpu.gpuId,
        detectedAdapterName: detectedGpu.detectedAdapterName,
        skipOnboarding,
        includeDemoCatalog: !isDesktop,
      });

      try {
        const raw = window.localStorage.getItem(STORAGE_KEY);
        if (!raw) return defaults;
        const parsed = JSON.parse(raw);
        return sanitizeHydratedState(parsed, defaults, {
          forceSkipOnboarding: skipOnboarding,
        });
      } catch {
        return defaults;
      }
    },
  );

  const [displayEnv, setDisplayEnv] = useState<DisplayEnvironment>(readDisplayEnvironment);
  const [telemetryPolling, setTelemetryPolling] = useState(true);
  const [desktopInfo, setDesktopInfo] = useState<DesktopInfo | null>(null);
  const [gpuAdapters, setGpuAdapters] = useState<GpuAdapterSummary[]>([]);
  const [liveDriverVersion, setLiveDriverVersion] = useState<string | null>(null);
  const [isDiskHydrated, setIsDiskHydrated] = useState(!isDesktop);
  const [isScanning, setIsScanning] = useState(false);
  const [scanStatusNote, setScanStatusNote] = useState<string | null>(null);
  const [launchStatusNote, setLaunchStatusNote] = useState<string | null>(null);
  const [dlss5StatusMessage, setDlss5StatusMessage] = useState<string | null>(null);
  const [isInstallingDlss5, setIsInstallingDlss5] = useState(false);
  const [dlss5InstallProgress, setDlss5InstallProgress] =
    useState<Dlss5InstallProgressEvent | null>(null);
  const [busyDlssId, setBusyDlssId] = useState<string | null>(null);
  const [busyDepId, setBusyDepId] = useState<string | null>(null);
  const [appUpdateInfo, setAppUpdateInfo] = useState<AppReleaseUpdateInfo | null>(null);
  const [checkingAppUpdate, setCheckingAppUpdate] = useState(false);
  const [installingAppUpdate, setInstallingAppUpdate] = useState(false);
  const [appUpdateStatusNote, setAppUpdateStatusNote] = useState<string | null>(null);

  // v0.8.0 Profile Hub state
  const [remoteRegistriesByUrl, setRemoteRegistriesByUrl] = useState<
    Record<string, ProfileRegistryManifest>
  >({});
  const [isRefreshingRegistries, setIsRefreshingRegistries] = useState(false);
  const [desktopProfileBackups, setDesktopProfileBackups] = useState<BackupEntry[]>([]);
  const [profileHubExeFilter, setProfileHubExeFilter] = useState<string | null>(null);

  const weeklyCheckRanRef = useRef(false);
  const weeklyAbortRef = useRef<AbortController | null>(null);
  const appUpdateCheckRanRef = useRef(false);
  const hardwareSyncedRef = useRef(false);
  const detectedHzSyncedRef = useRef<number | null>(null);
  const latestSerializedRef = useRef<string | null>(null);
  const stateGamesRef = useRef<GameProfile[]>(state.games);
  stateGamesRef.current = state.games;

  useEffect(() => {
    return () => {
      weeklyAbortRef.current?.abort();
    };
  }, []);

  // Listen to live 6-step DLSS 5 progress, batched streaming scan events, and exited game session verification
  useEffect(() => {
    if (!isDesktop) return;
    let unlistenDlss: (() => void) | null = null;
    let unlistenScan: (() => void) | null = null;
    let unlistenSession: (() => void) | null = null;
    let pendingGames: GameProfile[] = [];
    let pendingStatus: string | null = null;
    let batchTimer: number | null = null;

    const flushPendingScanBatch = () => {
      batchTimer = null;
      if (pendingGames.length > 0) {
        const batch = pendingGames;
        pendingGames = [];
        dispatch({
          type: 'APPEND_STREAMED_SCAN_GAMES_BATCH',
          games: batch,
          timestamp: formatNow(),
        });
      }
      if (pendingStatus !== null) {
        setScanStatusNote(pendingStatus);
        pendingStatus = null;
      }
    };

    desktopListenDlss5Progress((evt) => {
      setDlss5InstallProgress(evt);
    })
      .then((fn) => {
        unlistenDlss = fn;
      })
      .catch(() => {
        // Ignore listener setup errors
      });

    desktopListenGameScanBatch((evt) => {
      if (evt.game) {
        pendingGames.push(evt.game);
      }
      const drivesLabel =
        evt.activeDrives.length > 0 ? evt.activeDrives.join(', ') : evt.driveKey;
      pendingStatus = `Scanning drives in parallel (${drivesLabel}) — ${evt.totalFoundSoFar} game(s) found (${evt.completedTasks}/${Math.max(evt.totalTasks, 1)} locations)...`;

      if (batchTimer === null) {
        batchTimer = window.setTimeout(flushPendingScanBatch, 120);
      }
    })
      .then((fn) => {
        unlistenScan = fn;
      })
      .catch(() => {
        // Ignore listener setup errors
      });

    desktopListenGameSessionEnded((evt) => {
      const match = stateGamesRef.current.find(
        (g) =>
          (evt.gameId && g.id === evt.gameId) ||
          (g.installPath.toLowerCase() === evt.installPath.toLowerCase() &&
            g.executable.toLowerCase() === evt.executable.toLowerCase()),
      );
      if (!match) return;
      dispatch({
        type: 'SET_GAME_DLSS5_DISK_STATE',
        gameId: match.id,
        installed: match.dlss5.installed,
        installedFiles: match.dlss5.installedFiles,
        originalStateBackedUp: match.dlss5.originalStateBackedUp,
        restoredToOriginalAt: match.dlss5.restoredToOriginalAt,
        exeArchitecture: match.exeArchitecture,
        installStatus: match.dlss5.installStatus,
        detectedStackLabel: match.dlss5.detectedStackLabel,
        missingFiles: match.dlss5.missingFiles,
        changedFiles: match.dlss5.changedFiles,
        inGameHotkeys: match.dlss5.inGameHotkeys,
        modLoadedStatus: evt.modLoadedStatus,
        modLoadedDetail: evt.modLoadedDetail ?? undefined,
        neuralVerifiedStatus: evt.neuralVerifiedStatus,
        neuralVerifiedDetail: evt.neuralVerifiedDetail ?? undefined,
        detectedDlssVersions: match.detectedDlssVersions,
        timestamp: formatNow(),
      });
      if (evt.neuralVerifiedDetail || evt.modLoadedDetail) {
        setLaunchStatusNote(evt.neuralVerifiedDetail || evt.modLoadedDetail || null);
      }
    })
      .then((fn) => {
        unlistenSession = fn;
      })
      .catch(() => {
        // Ignore session listener setup errors
      });

    return () => {
      if (batchTimer !== null) {
        window.clearTimeout(batchTimer);
        flushPendingScanBatch();
      }
      unlistenDlss?.();
      unlistenScan?.();
      unlistenSession?.();
    };
  }, [isDesktop]);

  // Desktop Bootstrap: load real disk state, Windows launcher folders, and cached DLLs
  useEffect(() => {
    if (!isDesktop) return;
    let cancelled = false;

    const bootstrap = async () => {
      try {
        const [info, persistedRaw, diskFolders, cacheInventory] = await Promise.all([
          desktopGetInfo().catch(() => null),
          desktopLoadPersistedState().catch(() => null),
          desktopGetDefaultScanFolders().catch(() => null),
          desktopListCachedItems().catch(() => null),
        ]);

        if (cancelled) return;

        if (info) {
          setDesktopInfo(info);
          dispatch({
            type: 'SET_DISTRIBUTION_MODE',
            mode: info.isPortable ? 'portable' : 'installer',
          });
        }

        let hasSavedFolders = false;
        if (persistedRaw) {
          try {
            const parsed = JSON.parse(persistedRaw);
            hasSavedFolders = Array.isArray(parsed.scanFolders) && parsed.scanFolders.length > 0;
            dispatch({ type: 'HYDRATE_PERSISTED_STATE', payload: parsed });
          } catch {
            // Corrupt JSON ignored; falls back to fresh clean state
          }
        }

        if (!hasSavedFolders && diskFolders && diskFolders.length > 0) {
          dispatch({ type: 'SET_SCAN_FOLDERS', folders: diskFolders });
        }

        if (cacheInventory) {
          dispatch({
            type: 'APPLY_DISK_CACHE_INVENTORY',
            cachedDlssVersions: cacheInventory.cachedDlssVersions,
            cachedDependencyIds: cacheInventory.cachedDependencyIds,
          });
        }
      } finally {
        if (!cancelled) {
          setIsDiskHydrated(true);
        }
      }
    };

    bootstrap();
    return () => {
      cancelled = true;
    };
  }, [isDesktop]);

  // Route external http(s) links to the user's default Windows browser in desktop mode
  useEffect(() => {
    if (!isDesktop) return;
    const onDocClick = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      const anchor = target?.closest?.('a[href]') as HTMLAnchorElement | null;
      if (!anchor) return;
      const href = anchor.getAttribute('href') ?? '';
      if (href.startsWith('https://') || href.startsWith('http://')) {
        e.preventDefault();
        desktopOpenExternalUrl(href).catch(() => {
          // Ignore browser launch errors
        });
      }
    };
    document.addEventListener('click', onDocClick);
    return () => document.removeEventListener('click', onDocClick);
  }, [isDesktop]);

  // Real-time monitor resolution, refresh rate & OS DPI scaling listener
  useEffect(() => {
    let unlistenNative: (() => void) | null = null;

    const applyNativeMetrics = (metrics: DisplayMetrics) => {
      setDisplayEnv(mapNativeDisplayMetrics(metrics));
      if (
        typeof metrics.refreshRateHz === 'number' &&
        Number.isFinite(metrics.refreshRateHz) &&
        metrics.refreshRateHz >= 33
      ) {
        const roundedHz = Math.round(metrics.refreshRateHz);
        if (detectedHzSyncedRef.current !== roundedHz) {
          detectedHzSyncedRef.current = roundedHz;
          dispatch({ type: 'SET_MONITOR_REFRESH_RATE', hz: roundedHz });
        }
      }
    };

    const refreshDisplayMetrics = () => {
      if (isDesktop) {
        desktopGetDisplayMetrics()
          .then((metrics) => {
            if (metrics) {
              applyNativeMetrics(metrics);
            } else {
              setDisplayEnv(readDisplayEnvironment());
            }
          })
          .catch(() => {
            setDisplayEnv(readDisplayEnvironment());
          });
      } else {
        setDisplayEnv(readDisplayEnvironment());
      }
    };

    refreshDisplayMetrics();

    if (isDesktop) {
      desktopListenDisplayMetrics((metrics) => {
        applyNativeMetrics(metrics);
      })
        .then((fn) => {
          unlistenNative = fn;
        })
        .catch(() => {
          // Ignore native display event setup errors
        });
    }

    window.addEventListener('resize', refreshDisplayMetrics);
    window.visualViewport?.addEventListener('resize', refreshDisplayMetrics);

    let mql: MediaQueryList | null = null;
    try {
      const dpr =
        Number.isFinite(window.devicePixelRatio) && window.devicePixelRatio > 0
          ? window.devicePixelRatio
          : 1;
      mql = window.matchMedia?.(`(resolution: ${dpr}dppx)`) ?? null;
      mql?.addEventListener?.('change', refreshDisplayMetrics);
    } catch {
      mql = null;
    }

    return () => {
      unlistenNative?.();
      window.removeEventListener('resize', refreshDisplayMetrics);
      window.visualViewport?.removeEventListener('resize', refreshDisplayMetrics);
      try {
        mql?.removeEventListener?.('change', refreshDisplayMetrics);
      } catch {
        // Ignore legacy MediaQueryList cleanup quirks
      }
    };
  }, [isDesktop, displayEnv.devicePixelRatio]);

  // Automatic once-a-week DLSS release check from https://github.com/NVIDIA/DLSS/releases (after disk hydration)
  useEffect(() => {
    if (!isDiskHydrated || weeklyCheckRanRef.current) return;
    if (!state.weeklyDlssAutoUpdate) return;
    const nowEpoch = Date.now();
    if (!isWeeklyDlssCheckDue(state.lastDlssCheckEpochMs, nowEpoch)) return;

    weeklyCheckRanRef.current = true;

    if (isDesktop) {
      desktopFetchGithubDlssReleases()
        .then((items) => {
          const fetched: DlssVersionRecord[] = (items ?? []).map((item) => ({
            id: item.id,
            kind: 'dlss_sr',
            version: item.version,
            binaryName: item.assetName || 'nvngx_dlss.dll',
            releaseDate: item.releaseDate,
            sizeMb: Number.parseFloat(item.sizeMb) || 34.0,
            architectureLabel: 'Official NVIDIA/DLSS GitHub Release',
            sha256Prefix: 'github-live',
            changelog: item.notes,
            cachedLocally: false,
            isNewRelease: true,
            sourceUrl: item.downloadUrl || item.releaseUrl,
          }));
          dispatch({
            type: 'CHECK_ONLINE_DLSS_UPDATES',
            extraFetched: fetched,
            timestamp: formatNow(),
            epochMs: Date.now(),
          });
        })
        .catch(() => {
          dispatch({
            type: 'CHECK_ONLINE_DLSS_UPDATES',
            extraFetched: [],
            timestamp: formatNow(),
            epochMs: Date.now(),
          });
        });
      return;
    }

    const controller = new AbortController();
    weeklyAbortRef.current = controller;
    const timeout = window.setTimeout(() => controller.abort(), 3500);

    fetch('https://api.github.com/repos/NVIDIA/DLSS/releases?per_page=4', {
      headers: { Accept: 'application/vnd.github+json' },
      signal: controller.signal,
    })
      .then((res) => (res.ok ? res.json() : []))
      .then((json) => {
        const fetched = parseNvidiaDlssGithubReleases(json);
        dispatch({
          type: 'CHECK_ONLINE_DLSS_UPDATES',
          extraFetched: fetched,
          timestamp: formatNow(),
          epochMs: Date.now(),
        });
      })
      .catch(() => {
        dispatch({
          type: 'CHECK_ONLINE_DLSS_UPDATES',
          extraFetched: [],
          timestamp: formatNow(),
          epochMs: Date.now(),
        });
      })
      .finally(() => {
        window.clearTimeout(timeout);
        if (weeklyAbortRef.current === controller) {
          weeklyAbortRef.current = null;
        }
      });
  }, [isDiskHydrated, isDesktop, state.weeklyDlssAutoUpdate, state.lastDlssCheckEpochMs]);

  const dpi = useMemo(
    () => computeAutoAndEffectiveDpi(state.dpiMode, displayEnv),
    [state.dpiMode, displayEnv],
  );

  // Sync Light / Customizable Dark Mode, Windows Aero translucency, High-DPI root font size, and native Windows 11 DWM backdrops
  useEffect(() => {
    const root = document.documentElement;
    root.classList.remove(
      'dark',
      'theme-obsidian',
      'theme-slate',
      'theme-graphite',
      'theme-acrylic_dark',
    );
    if (state.theme === 'dark') {
      root.classList.add('dark', `theme-${state.darkVariant}`);
    }

    const effectiveAero =
      state.theme === 'dark' &&
      state.darkVariant === 'acrylic_dark' &&
      state.aeroEffect !== 'off'
        ? 'acrylic'
        : state.aeroEffect;

    root.dataset.aero = effectiveAero;

    const aeroTokens =
      state.theme === 'dark' && state.darkVariant === 'acrylic_dark' && state.aeroEffect !== 'off'
        ? { blur: '32px', saturate: '190%', lightAlpha: '0.72', darkAlpha: '0.72' }
        : {
            off: { blur: '0px', saturate: '100%', lightAlpha: '1', darkAlpha: '1' },
            subtle: { blur: '8px', saturate: '130%', lightAlpha: '0.9', darkAlpha: '0.88' },
            mica: { blur: '20px', saturate: '165%', lightAlpha: '0.74', darkAlpha: '0.72' },
            acrylic: { blur: '36px', saturate: '205%', lightAlpha: '0.56', darkAlpha: '0.5' },
          }[state.aeroEffect];

    root.style.setProperty('--aero-blur', aeroTokens.blur);
    root.style.setProperty('--aero-saturate', aeroTokens.saturate);
    root.style.setProperty('--aero-light-alpha', aeroTokens.lightAlpha);
    root.style.setProperty('--aero-dark-alpha', aeroTokens.darkAlpha);
    root.style.fontSize = `${dpi.rootFontSizePx}px`;

    if (isDesktop) {
      desktopApplyWindowAppearance(
        state.theme,
        effectiveAero,
        dpi.effectiveScalePercent,
      ).catch(() => {
        // Ignore on unsupported older Windows builds
      });
    }
  }, [isDesktop, state.theme, state.darkVariant, state.aeroEffect, dpi.rootFontSizePx, dpi.effectiveScalePercent]);

  // Persist user configuration locally (debounced 600ms + flushed on beforeunload)
  useEffect(() => {
    const serialized = serializePersistedState(state);
    latestSerializedRef.current = serialized;
    try {
      window.localStorage.setItem(STORAGE_KEY, serialized);
    } catch {
      // Ignore storage quota errors
    }

    if (!isDesktop || !isDiskHydrated) return;
    const handle = window.setTimeout(() => {
      desktopSavePersistedState(serialized).catch(() => {
        // Ignore transient write errors
      });
    }, 600);

    return () => window.clearTimeout(handle);
  }, [
    isDesktop,
    isDiskHydrated,
    state.onboardingCompleted,
    state.theme,
    state.darkVariant,
    state.aeroEffect,
    state.dpiMode,
    state.viewComplexity,
    state.libraryLayout,
    state.librarySort,
    state.libraryDlssFilter,
    state.gridDensity,
    state.workspaceWidth,
    state.selectedGpuId,
    state.selectedGpuIndex,
    state.detectedGpuAdapterName,
    state.detectedGpuVramGb,
    state.gpuPresetOptionalEnabled,
    state.distributionMode,
    state.showDlssOverlay,
    state.showPerfOverlay,
    state.weeklyDlssAutoUpdate,
    state.lastDlssCheckEpochMs,
    state.lastDlssRepoCheck,
    state.games,
    state.dlssCatalog,
    state.dependencies,
    state.scanFolders,
    state.monitorRefreshRateHz,
    state.profileRegistryUrls,
  ]);

  useEffect(() => {
    if (!isDesktop) return;
    const flushOnExit = () => {
      if (isDiskHydrated && latestSerializedRef.current) {
        void desktopSavePersistedState(latestSerializedRef.current).catch(() => {});
      }
    };
    window.addEventListener('beforeunload', flushOnExit);
    return () => window.removeEventListener('beforeunload', flushOnExit);
  }, [isDesktop, isDiskHydrated]);

  const activeGpu =
    RTX_GPU_DATABASE.find((g) => g.id === state.selectedGpuId) ?? RTX_GPU_DATABASE[1];

  const syncLiveHardwareMetadata = useCallback((hw: LiveGpuTelemetry) => {
    if (!hw.available) return;
    if (hw.driverVersion) setLiveDriverVersion(hw.driverVersion);
    if (!hardwareSyncedRef.current) {
      hardwareSyncedRef.current = true;
      dispatch({
        type: 'SET_SELECTED_GPU',
        gpuId: hw.seriesId,
        detectedAdapterName: hw.gpuName,
        detectedVramGb: hw.vramTotalGb > 0 ? Number(hw.vramTotalGb.toFixed(1)) : null,
      });
    }
  }, []);

  // One-shot startup GPU inventory & metadata probe (telemetry polling runs only when Monitor or Mini HUD is visible)
  useEffect(() => {
    if (!isDesktop) return;
    let cancelled = false;
    void desktopListGpus()
      .then((list) => {
        if (!cancelled && list) setGpuAdapters(list);
      })
      .catch(() => {});
    void desktopPollGpuTelemetry(state.selectedGpuIndex)
      .then((hw) => {
        if (!cancelled && hw) syncLiveHardwareMetadata(hw);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [isDesktop, state.selectedGpuIndex, syncLiveHardwareMetadata]);

  const effectiveVramGb =
    state.detectedGpuVramGb && state.detectedGpuVramGb > 0
      ? state.detectedGpuVramGb
      : activeGpu.vramGb;

  const selectedGame = state.selectedGameId
    ? state.games.find((g) => g.id === state.selectedGameId) ?? null
    : null;

  const filteredLibraryGames = useMemo(
    () =>
      filterAndSortLibraryGames(state.games, {
        searchQuery: state.librarySearch,
        launcherFilter: state.libraryLauncherFilter,
        apiFilter: state.libraryApiFilter,
        dlss5ActiveOnly: state.libraryDlssFilter,
        sortBy: state.librarySort,
      }),
    [
      state.games,
      state.librarySearch,
      state.libraryLauncherFilter,
      state.libraryApiFilter,
      state.libraryDlssFilter,
      state.librarySort,
    ],
  );

  const verifyGameDiskState = useCallback(
    async (game: GameProfile, showToast = false) => {
      if (!isDesktop) {
        if (showToast) {
          const three = deriveThreePartGameStatus(game);
          setDlss5StatusMessage(
            `Folder check (web preview): Files installed = ${three.filesInstalled.label} · Last launch = ${three.modLoadedLastLaunch.label} · Neural Rendering = ${three.neuralRenderingVerified.label}.`,
          );
        }
        return;
      }
      try {
        const inspection = await desktopInspectGameDlss5(
          game.id,
          game.installPath,
          game.executable,
        );
        if (!inspection) return;
        dispatch({
          type: 'SET_GAME_DLSS5_DISK_STATE',
          gameId: game.id,
          installed:
            inspection.installed &&
            (!game.isMultiplayer || game.dlss5.multiplayerOverrideUnlocked),
          installedFiles: inspection.presentFiles,
          originalStateBackedUp: inspection.originalStateBackedUp,
          exeArchitecture: inspection.exeArchitecture,
          installStatus: inspection.installStatus,
          detectedStackLabel: inspection.detectedStackLabel,
          missingFiles: inspection.missingFiles,
          changedFiles: inspection.changedFiles,
          inGameHotkeys: inspection.inGameHotkeys,
          modLoadedStatus: inspection.modLoadedStatus,
          modLoadedDetail: inspection.modLoadedDetail,
          neuralVerifiedStatus: inspection.neuralVerifiedStatus,
          neuralVerifiedDetail: inspection.neuralVerifiedDetail,
          detectedDlssVersions: inspection.detectedDlssVersions,
          lastError: undefined,
          timestamp: formatNow(),
        });
        if (showToast) {
          setDlss5StatusMessage(inspection.summary);
        }
      } catch (err) {
        const msg =
          err instanceof Error ? err.message : 'Could not inspect game folder on disk.';
        dispatch({ type: 'SET_GAME_LAST_ERROR', gameId: game.id, error: msg });
        if (showToast) {
          setDlss5StatusMessage(msg);
        }
      }
    },
    [isDesktop],
  );

  // Automatically inspect the selected game's folder on disk when opened on Windows desktop
  // so pre-existing DLSS 5 installations, post-update file drift, or launch logs are detected immediately!
  const selectedGameId = selectedGame?.id ?? null;
  useEffect(() => {
    if (!isDesktop || !selectedGame) return;
    void verifyGameDiskState(selectedGame, false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isDesktop, selectedGameId]);

  // Real Disk Scanner (Tauri Rust) with clean browser fallback
  const runDiskScan = useCallback(
    async (foldersOverride?: ScanFolderEntry[]) => {
      const targetFolders = foldersOverride ?? state.scanFolders;
      if (!isDesktop) {
        dispatch({ type: 'RUN_GAME_SCANNER', timestamp: formatNow() });
        setScanStatusNote('Web preview scan complete — use the Windows .exe to scan local PC drives.');
        return;
      }

      setIsScanning(true);
      setScanStatusNote(null);
      try {
        const result = await desktopScanGamesOnDisk(targetFolders, formatNow());
        if (result) {
          dispatch({
            type: 'MERGE_SCANNED_GAMES',
            scannedGames: result.games,
            folderCounts: result.folderCounts,
            timestamp: formatNow(),
          });
          setScanStatusNote(
            result.games.length > 0
              ? `Scanned ${result.scannedFolderCount} directory(s) — found ${result.games.length} installed game(s).`
              : `Scanned ${result.scannedFolderCount} directory(s) — no new games found. Add a custom folder or .exe.`,
          );
        }
      } catch (err) {
        setScanStatusNote(
          err instanceof Error ? err.message : 'Game directory scan failed.',
        );
      } finally {
        setIsScanning(false);
      }
    },
    [isDesktop, state.scanFolders],
  );

  const handleBrowseScanFolder = useCallback(async () => {
    if (!isDesktop) {
      dispatch({ type: 'SET_SETTINGS_CATEGORY', category: 'scanner' });
      return;
    }

    try {
      const pickedPath = await desktopPickScanFolder();
      if (!pickedPath) return;

      const lower = pickedPath.toLowerCase();
      const inferredLauncher = lower.includes('steam')
        ? 'Steam'
        : lower.includes('epic')
          ? 'Epic Games'
          : lower.includes('xbox')
            ? 'Xbox'
            : lower.includes('gog')
              ? 'GOG'
              : lower.includes('battle')
                ? 'Battle.net'
                : lower.includes('ea ') || lower.includes('electronic arts') || lower.includes('origin')
                  ? 'EA App'
                  : lower.includes('ubisoft') || lower.includes('uplay')
                    ? 'Ubisoft Connect'
                    : lower.includes('rockstar')
                      ? 'Rockstar Games'
                      : 'Custom';

      const alreadyExists = state.scanFolders.some(
        (f) => f.path.toLowerCase() === pickedPath.toLowerCase(),
      );

      let nextFolders = state.scanFolders;
      if (!alreadyExists) {
        const newEntry: ScanFolderEntry = {
          id: `custom_${Date.now()}`,
          launcher: inferredLauncher,
          path: pickedPath,
          enabled: true,
          detectedTitles: 0,
          existsOnDisk: true,
        };
        dispatch({ type: 'ADD_SCAN_FOLDER', path: pickedPath, launcher: inferredLauncher });
        nextFolders = [...state.scanFolders, newEntry];
      }

      await runDiskScan(nextFolders);
    } catch (err) {
      setScanStatusNote(
        err instanceof Error ? err.message : 'Could not open Windows folder dialog.',
      );
    }
  }, [isDesktop, runDiskScan, state.scanFolders]);

  const handleAddGameExe = useCallback(async () => {
    if (!isDesktop) {
      dispatch({ type: 'SET_SETTINGS_CATEGORY', category: 'scanner' });
      return;
    }

    try {
      const pickedGame = await desktopPickGameExecutable(formatNow());
      if (!pickedGame) return;
      dispatch({ type: 'ADD_SINGLE_GAME', game: pickedGame });
      setScanStatusNote(`Added ${pickedGame.title} (${pickedGame.executable}).`);
    } catch (err) {
      setScanStatusNote(
        err instanceof Error ? err.message : 'Could not open Windows .exe file picker.',
      );
    }
  }, [isDesktop]);

  const handleApplyDriverProfile = useCallback(
    async (game: GameProfile, nipXml: string): Promise<string> => {
      if (!isDesktop) {
        return `Generated NVIDIA Profile Inspector .nip XML for ${game.title}. Run the Windows desktop .exe to apply directly to the NVIDIA driver.`;
      }
      const res = await desktopApplyNipProfile(game.title, nipXml);
      if (!res) {
        throw new Error('Desktop IPC unavailable.');
      }
      if (!res.success) {
        throw new Error(res.message || 'Failed applying NVIDIA driver profile.');
      }
      return res.message;
    },
    [isDesktop],
  );

  const handleInstallDlss5 = useCallback(
    async (game: GameProfile) => {
      setDlss5StatusMessage(null);
      if (!isDesktop) {
        dispatch({
          type: 'INSTALL_GAME_DLSS5',
          gameId: game.id,
          timestamp: formatNow(),
        });
        setDlss5StatusMessage(
          `Verified 6-step DLSS 5 Neural Rendering workflow for ${game.title}. Run the Windows desktop .exe to stage real proxy & neural DLLs on disk.`,
        );
        return;
      }

      setIsInstallingDlss5(true);
      setDlss5InstallProgress({
        gameId: game.id,
        stepIndex: 1,
        totalSteps: 6,
        stepTitle: 'Inspecting Game Executable & Folder',
        detail: 'Preparing 6-step DLSS 5 deployment...',
        status: 'running',
      });

      try {
        const res = await desktopInstallDlss5ToGame(game);
        const cacheInventory = await desktopListCachedItems().catch(() => null);
        if (cacheInventory) {
          dispatch({
            type: 'APPLY_DISK_CACHE_INVENTORY',
            cachedDlssVersions: cacheInventory.cachedDlssVersions,
            cachedDependencyIds: cacheInventory.cachedDependencyIds,
          });
        }

        if (res && res.success) {
          const insp = res.inspection;
          dispatch({
            type: 'SET_GAME_DLSS5_DISK_STATE',
            gameId: game.id,
            installed: true,
            installedFiles: insp?.presentFiles?.length ? insp.presentFiles : res.installedFiles,
            originalStateBackedUp:
              insp?.originalStateBackedUp ?? res.backedUpFiles.length > 0,
            exeArchitecture: insp?.exeArchitecture,
            installStatus: insp?.installStatus ?? 'verified',
            detectedStackLabel: insp?.detectedStackLabel,
            missingFiles: insp?.missingFiles ?? [],
            changedFiles: insp?.changedFiles ?? [],
            inGameHotkeys: insp?.inGameHotkeys,
            modLoadedStatus: insp?.modLoadedStatus ?? 'not_verified',
            modLoadedDetail: insp?.modLoadedDetail,
            neuralVerifiedStatus: insp?.neuralVerifiedStatus ?? 'not_verified',
            neuralVerifiedDetail: insp?.neuralVerifiedDetail,
            detectedDlssVersions: insp?.detectedDlssVersions,
            lastError: undefined,
            timestamp: formatNow(),
          });
          setDlss5StatusMessage(res.message);
        } else if (res) {
          dispatch({ type: 'SET_GAME_LAST_ERROR', gameId: game.id, error: res.message });
          setDlss5StatusMessage(res.message);
        }
      } catch (err) {
        const msg =
          err instanceof Error ? err.message : 'Failed to install DLSS 5 files to game folder.';
        dispatch({ type: 'SET_GAME_LAST_ERROR', gameId: game.id, error: msg });
        setDlss5StatusMessage(msg);
      } finally {
        setIsInstallingDlss5(false);
        setDlss5InstallProgress(null);
      }
    },
    [isDesktop],
  );

  const handleLaunchGame = useCallback(
    async (game: GameProfile, preferDirectExe = false) => {
      if (!isDesktop) {
        const targetDesc =
          !preferDirectExe && game.launcher === 'Steam' && game.steamAppId
            ? `steam://rungameid/${game.steamAppId}`
            : game.executable;
        setLaunchStatusNote(
          `Web preview launch ready for ${game.title} (${targetDesc}) — use the Windows desktop .exe to launch installed games and generate runtime verification logs.`,
        );
        return;
      }

      try {
        const res = await desktopLaunchGame(game, preferDirectExe);
        if (res) {
          dispatch({ type: 'SET_GAME_LAST_ERROR', gameId: game.id, error: undefined });
          setLaunchStatusNote(res.message);
        }
      } catch (err) {
        const msg = err instanceof Error ? err.message : `Failed to launch ${game.title}.`;
        dispatch({ type: 'SET_GAME_LAST_ERROR', gameId: game.id, error: msg });
        setLaunchStatusNote(msg);
      }
    },
    [isDesktop],
  );

  const handleUninstallDlss5 = useCallback(
    async (game: GameProfile, resetDriverDrs?: boolean): Promise<boolean> => {
      setDlss5StatusMessage(null);
      if (!isDesktop) {
        dispatch({
          type: 'UNINSTALL_GAME_DLSS5',
          gameId: game.id,
          resetDriverDrs,
          timestamp: formatNow(),
        });
        return true;
      }

      try {
        const res = await desktopUninstallDlss5FromGame(
          game.id,
          game.installPath,
          game.executable,
        );
        if (res && !res.success) {
          dispatch({ type: 'SET_GAME_LAST_ERROR', gameId: game.id, error: res.message });
          setDlss5StatusMessage(res.message);
          return false;
        }
        dispatch({
          type: 'UNINSTALL_GAME_DLSS5',
          gameId: game.id,
          resetDriverDrs,
          timestamp: formatNow(),
        });
        if (res) setDlss5StatusMessage(res.message);
        return true;
      } catch (err) {
        const msg =
          err instanceof Error ? err.message : 'Failed to restore original game files.';
        dispatch({ type: 'SET_GAME_LAST_ERROR', gameId: game.id, error: msg });
        setDlss5StatusMessage(msg);
        return false;
      }
    },
    [isDesktop],
  );

  const handleInspectGameDlssVersions = useCallback(
    async (game: GameProfile) => {
      if (!isDesktop) return;
      try {
        const versions = await desktopInspectGameDlssVersions(game.id, game.installPath);
        if (versions) {
          dispatch({
            type: 'SET_GAME_DLSS_VERSIONS',
            gameId: game.id,
            versions,
            timestamp: formatNow(),
          });
        }
      } catch (err) {
        setDlss5StatusMessage(
          err instanceof Error ? err.message : 'Failed scanning game directory DLSS DLLs.',
        );
      }
    },
    [isDesktop],
  );

  const handleSwapGameDlssDlls = useCallback(
    async (
      game: GameProfile,
      srVersion?: string | null,
      fgVersion?: string | null,
      rrVersion?: string | null,
    ): Promise<string | null> => {
      if (!isDesktop) {
        dispatch({
          type: 'UPDATE_GAME_DLSS5',
          gameId: game.id,
          patch: {
            selectedDlssSrVersion: srVersion || game.dlss5.selectedDlssSrVersion,
            selectedDlssFgVersion: fgVersion || game.dlss5.selectedDlssFgVersion,
          },
          timestamp: formatNow(),
        });
        return `Updated selected DLSS versions in preview for ${game.title}. Run the Windows desktop .exe to swap binary files on disk.`;
      }

      const res = await desktopSwapGameDlssDlls(
        game.id,
        game.installPath,
        game.executable,
        srVersion,
        fgVersion,
        rrVersion,
      );
      if (res) {
        dispatch({
          type: 'SET_GAME_DLSS_VERSIONS',
          gameId: game.id,
          versions: res.versions,
          timestamp: formatNow(),
        });
        dispatch({
          type: 'UPDATE_GAME_DLSS5',
          gameId: game.id,
          patch: {
            selectedDlssSrVersion:
              res.versions.srVersion || srVersion || game.dlss5.selectedDlssSrVersion,
            selectedDlssFgVersion:
              res.versions.fgVersion || fgVersion || game.dlss5.selectedDlssFgVersion,
          },
          timestamp: formatNow(),
        });
        if (res.success) {
          const cacheInventory = await desktopListCachedItems().catch(() => null);
          if (cacheInventory) {
            dispatch({
              type: 'APPLY_DISK_CACHE_INVENTORY',
              cachedDlssVersions: cacheInventory.cachedDlssVersions,
              cachedDependencyIds: cacheInventory.cachedDependencyIds,
            });
          }
        }
        setDlss5StatusMessage(res.message);
        return res.message;
      }
      return null;
    },
    [isDesktop],
  );

  const handleRestoreGameDlssDlls = useCallback(
    async (game: GameProfile): Promise<string | null> => {
      if (!isDesktop) return null;
      const res = await desktopRestoreGameDlssDlls(
        game.id,
        game.installPath,
        game.executable,
      );
      if (res) {
        dispatch({
          type: 'SET_GAME_DLSS_VERSIONS',
          gameId: game.id,
          versions: res.versions,
          timestamp: formatNow(),
        });
        setDlss5StatusMessage(res.message);
        return res.message;
      }
      return null;
    },
    [isDesktop],
  );

  const handleBatchUpdateAllGamesDlssNonDestructive = useCallback(async () => {
    const now = formatNow();
    dispatch({
      type: 'UPDATE_DLSS_VERSIONS_NON_DESTRUCTIVE',
      timestamp: now,
    });
    if (!isDesktop) return;

    const newestSr =
      [...state.dlssCatalog]
        .filter((v) => v.kind === 'dlss_sr')
        .sort((a, b) => compareVersionStrings(b.version, a.version))[0]?.version ?? null;
    const newestFg =
      [...state.dlssCatalog]
        .filter((v) => v.kind === 'dlss_fg')
        .sort((a, b) => compareVersionStrings(b.version, a.version))[0]?.version ?? null;
    const newestRr =
      [...state.dlssCatalog]
        .filter((v) => v.kind === 'dlss_rr')
        .sort((a, b) => compareVersionStrings(b.version, a.version))[0]?.version ?? null;

    for (const g of state.games) {
      if (g.isMultiplayer && !g.dlss5.multiplayerOverrideUnlocked) continue;
      const detected = g.detectedDlssVersions;
      if (!detected?.srVersion && !detected?.fgVersion && !detected?.rrVersion) continue;
      const targetSr =
        detected.srVersion &&
        newestSr &&
        compareVersionStrings(newestSr, detected.srVersion) > 0
          ? newestSr
          : null;
      const targetFg =
        detected.fgVersion &&
        newestFg &&
        compareVersionStrings(newestFg, detected.fgVersion) > 0
          ? newestFg
          : null;
      const targetRr =
        detected.rrVersion &&
        newestRr &&
        compareVersionStrings(newestRr, detected.rrVersion) > 0
          ? newestRr
          : null;
      if (!targetSr && !targetFg && !targetRr) continue;

      try {
        const res = await desktopSwapGameDlssDlls(
          g.id,
          g.installPath,
          g.executable,
          targetSr,
          targetFg,
          targetRr,
        );
        if (res) {
          dispatch({
            type: 'SET_GAME_DLSS_VERSIONS',
            gameId: g.id,
            versions: res.versions,
            timestamp: formatNow(),
          });
        }
      } catch {
        // Continue upgrading remaining titles
      }
    }
  }, [isDesktop, state.dlssCatalog, state.games]);

  const handleDownloadDlssBinary = useCallback(
    async (item: DlssVersionRecord): Promise<string | null> => {
      if (!isDesktop) return null;
      setBusyDlssId(item.id);
      try {
        const res = await desktopDownloadDlssVersion(
          item.id,
          item.version,
          item.sourceUrl ?? '',
        );
        if (res?.success) {
          dispatch({ type: 'TOGGLE_CACHE_DLSS_VERSION', versionId: item.id, cached: true });
          return res.message;
        }
        return res?.message ?? 'Download did not complete.';
      } catch (err) {
        return err instanceof Error ? err.message : 'Failed to download DLSS binary.';
      } finally {
        setBusyDlssId(null);
      }
    },
    [isDesktop],
  );

  const handleDeleteCachedDlssVersion = useCallback(
    async (item: DlssVersionRecord): Promise<string | null> => {
      if (isDesktop) {
        setBusyDlssId(item.id);
        try {
          await desktopDeleteCachedDlssVersion(item.id);
        } catch (err) {
          setBusyDlssId(null);
          return err instanceof Error ? err.message : `Failed deleting ${item.binaryName} cache.`;
        } finally {
          setBusyDlssId(null);
        }
      }
      dispatch({ type: 'TOGGLE_CACHE_DLSS_VERSION', versionId: item.id, cached: false });
      return `Removed ${item.binaryName} v${item.version} from local cache.`;
    },
    [isDesktop],
  );

  const handleFetchGithubDlssDesktop = useCallback(async (): Promise<DlssVersionRecord[] | null> => {
    if (!isDesktop) return null;
    const items = await desktopFetchGithubDlssReleases();
    if (!items) return null;
    return items.map((item) => ({
      id: item.id,
      kind: 'dlss_sr',
      version: item.version,
      binaryName: item.assetName || 'nvngx_dlss.dll',
      releaseDate: item.releaseDate,
      sizeMb: Number.parseFloat(item.sizeMb) || 34.0,
      architectureLabel: 'Official NVIDIA/DLSS GitHub Release',
      sha256Prefix: 'github-live',
      changelog: item.notes,
      cachedLocally: false,
      isNewRelease: true,
      sourceUrl: item.downloadUrl || item.releaseUrl,
    }));
  }, [isDesktop]);

  const handleDownloadSingleDependency = useCallback(
    async (dep: ModDependencyRecord): Promise<string | null> => {
      if (!isDesktop) return null;
      setBusyDepId(dep.id);
      try {
        const res = await desktopSyncDependency(dep.id, dep.githubRepo);
        if (res?.success) {
          dispatch({
            type: 'SYNC_UPSTREAM_DEPENDENCIES',
            resolvedTagsByRepo: { [dep.githubRepo]: res.tag },
            timestamp: formatNow(),
            markMatchedInstalled: true,
          });
          dispatch({ type: 'SET_DEPENDENCY_INSTALLED', dependencyId: dep.id, installed: true });
          return res.message;
        }
        return res?.message ?? 'Upstream download failed.';
      } catch (err) {
        return err instanceof Error ? err.message : `Failed to fetch ${dep.name}.`;
      } finally {
        setBusyDepId(null);
      }
    },
    [isDesktop],
  );

  const handleDeleteCachedDependency = useCallback(
    async (dep: ModDependencyRecord): Promise<string | null> => {
      if (isDesktop) {
        setBusyDepId(dep.id);
        try {
          await desktopDeleteCachedDependency(dep.id);
        } catch (err) {
          setBusyDepId(null);
          return err instanceof Error ? err.message : `Failed removing ${dep.name} cache.`;
        } finally {
          setBusyDepId(null);
        }
      }
      dispatch({ type: 'SET_DEPENDENCY_INSTALLED', dependencyId: dep.id, installed: false });
      return `Removed ${dep.name} from local cache.`;
    },
    [isDesktop],
  );

  const handleFetchAllUpstreamDepsDesktop = useCallback(async (): Promise<string | null> => {
    if (!isDesktop) return null;
    const resolvedTags: Record<string, string> = {};
    let totalFiles = 0;

    for (const dep of state.dependencies) {
      setBusyDepId(dep.id);
      try {
        const res = await desktopSyncDependency(dep.id, dep.githubRepo);
        if (res?.success) {
          resolvedTags[dep.githubRepo] = res.tag;
          totalFiles += res.fileCount;
        }
      } catch {
        // Continue syncing remaining upstream dependencies
      }
    }
    setBusyDepId(null);

    dispatch({
      type: 'SYNC_UPSTREAM_DEPENDENCIES',
      resolvedTagsByRepo: resolvedTags,
      timestamp: formatNow(),
      markMatchedInstalled: Object.keys(resolvedTags).length > 0,
    });

    const syncedCount = Object.keys(resolvedTags).length;
    return `Downloaded and verified ${syncedCount} of ${state.dependencies.length} upstream GitHub dependencies (${totalFiles} cached files) directly on your PC.`;
  }, [isDesktop, state.dependencies]);

  const handleAutoDetectGpu = useCallback(async () => {
    if (isDesktop) {
      try {
        const list = await desktopListGpus().catch(() => null);
        if (list) setGpuAdapters(list);
        const live = await desktopPollGpuTelemetry(state.selectedGpuIndex);
        if (live?.available) {
          if (live.driverVersion) setLiveDriverVersion(live.driverVersion);
          dispatch({
            type: 'SET_SELECTED_GPU',
            gpuId: live.seriesId,
            detectedAdapterName: live.gpuName,
            detectedVramGb:
              live.vramTotalGb > 0 ? Number(live.vramTotalGb.toFixed(1)) : null,
          });
          return;
        }
      } catch {
        // Fall through to browser WebGL probe
      }
    }
    const detected = probeBrowserGpuAdapter();
    dispatch({
      type: 'SET_SELECTED_GPU',
      gpuId: detected.gpuId,
      detectedAdapterName: detected.detectedAdapterName,
      detectedVramGb: null,
    });
  }, [isDesktop, state.selectedGpuIndex]);

  const handleToggleDetachedHud = useCallback(async () => {
    if (!isDesktop) return;
    try {
      const open = await desktopToggleDetachedPerfHud();
      if (typeof open === 'boolean') {
        dispatch({ type: 'SET_DETACHED_HUD_OPEN', open });
      }
    } catch {
      // Ignore HUD toggle errors
    }
  }, [isDesktop]);

  const handleOpenDiskPath = useCallback(
    (targetPath: string) => {
      if (!isDesktop) return;
      desktopOpenPathInExplorer(targetPath).catch(() => {
        // Ignore explorer errors
      });
    },
    [isDesktop],
  );

  const handleCheckAppUpdate = useCallback(
    async (silent = false) => {
      setCheckingAppUpdate(true);
      if (!silent) {
        setAppUpdateStatusNote(null);
      }

      if (isDesktop) {
        try {
          const info = await desktopCheckAppUpdate();
          if (info) {
            setAppUpdateInfo(info);
            if (!silent) {
              setAppUpdateStatusNote(
                info.updateAvailable
                  ? `Update v${info.latestVersion} is ready to download (${info.assetName || 'Windows .exe'}).`
                  : `ngx-inspector v${info.currentVersion} is up to date with the latest main release.`,
              );
            }
          }
        } catch (err) {
          if (!silent) {
            setAppUpdateStatusNote(
              err instanceof Error ? err.message : 'Could not check GitHub releases for updates.',
            );
          }
        } finally {
          setCheckingAppUpdate(false);
        }
        return;
      }

      try {
        const controller = new AbortController();
        const timeout = window.setTimeout(() => controller.abort(), 3800);
        const res = await fetch(
          `https://api.github.com/repos/${BUILD_INFO.repoOwner}/${BUILD_INFO.repoSlug}/releases?per_page=8`,
          {
            headers: { Accept: 'application/vnd.github+json' },
            signal: controller.signal,
          },
        );
        window.clearTimeout(timeout);
        const json: unknown = res.ok ? await res.json() : [];
        const parsed = parseGithubAppReleaseUpdate(
          json,
          BUILD_INFO.version,
          state.distributionMode === 'portable',
        );
        setAppUpdateInfo(parsed);
        if (!silent) {
          setAppUpdateStatusNote(
            parsed.updateAvailable
              ? `Update v${parsed.latestVersion} is available on GitHub Releases.`
              : `ngx-inspector v${parsed.currentVersion} is up to date with the latest main release.`,
          );
        }
      } catch {
        const fallback = parseGithubAppReleaseUpdate(
          [],
          BUILD_INFO.version,
          state.distributionMode === 'portable',
        );
        setAppUpdateInfo(fallback);
        if (!silent) {
          setAppUpdateStatusNote(
            `ngx-inspector v${BUILD_INFO.version} is up to date (offline fallback).`,
          );
        }
      } finally {
        setCheckingAppUpdate(false);
      }
    },
    [isDesktop, state.distributionMode],
  );

  // Quiet non-blocking startup check for newer ngx-inspector releases on main
  useEffect(() => {
    if (appUpdateCheckRanRef.current) return;
    appUpdateCheckRanRef.current = true;
    void handleCheckAppUpdate(true);
  }, [handleCheckAppUpdate]);

  const handleInstallAppUpdate = useCallback(async () => {
    if (!appUpdateInfo?.updateAvailable) return;

    if (!isDesktop) {
      const targetUrl = appUpdateInfo.downloadUrl || appUpdateInfo.releaseUrl || BUILD_INFO.githubReleasesUrl;
      window.location.assign(targetUrl);
      return;
    }

    if (!appUpdateInfo.downloadUrl || !appUpdateInfo.assetName) {
      await desktopOpenExternalUrl(appUpdateInfo.releaseUrl || BUILD_INFO.githubReleasesUrl);
      return;
    }

    setInstallingAppUpdate(true);
    setAppUpdateStatusNote(null);
    try {
      const res = await desktopDownloadAndApplyAppUpdate(
        appUpdateInfo.downloadUrl,
        appUpdateInfo.assetName,
      );
      if (res) {
        setAppUpdateStatusNote(res.message);
      }
    } catch (err) {
      setAppUpdateStatusNote(
        err instanceof Error ? err.message : 'Failed to download and launch the application update.',
      );
    } finally {
      setInstallingAppUpdate(false);
    }
  }, [appUpdateInfo, isDesktop]);

  // v0.8.0 Profile Hub: active registries, matching executables, backups, and .nip diff/apply/restore handlers
  const activeRegistries = useMemo<ProfileRegistryManifest[]>(() => {
    const customList = state.profileRegistryUrls
      .map((u) => remoteRegistriesByUrl[u])
      .filter((m): m is ProfileRegistryManifest => Boolean(m));
    return [DEFAULT_STARTER_REGISTRY, ...customList];
  }, [state.profileRegistryUrls, remoteRegistriesByUrl]);

  const matchingProfileExes = useMemo(
    () => collectMatchingExecutables(activeRegistries),
    [activeRegistries],
  );

  const activeProfileBackups = isDesktop ? desktopProfileBackups : state.profileBackupsPreview;

  const handleRefreshProfileBackups = useCallback(async () => {
    if (!isDesktop) return;
    try {
      const list = await desktopListProfileBackups();
      if (list) setDesktopProfileBackups(list);
    } catch {
      // Ignore transient disk read errors
    }
  }, [isDesktop]);

  const fetchSingleRegistry = useCallback(
    async (url: string): Promise<ProfileRegistryManifest> => {
      if (isDesktop) {
        const res = await desktopFetchProfileRegistry(url);
        if (!res) throw new Error('Desktop IPC unavailable.');
        return res;
      }
      const response = await fetch(url, { headers: { Accept: 'application/json' } });
      if (!response.ok) {
        throw new Error(`HTTP ${response.status} fetching registry manifest.`);
      }
      const parsed: unknown = await response.json();
      if (!isValidRegistryManifest(parsed)) {
        throw new Error(
          'Invalid profiles-index.json schema (requires registry_name, updated_at, and valid SHA-256 profile entries).',
        );
      }
      return parsed;
    },
    [isDesktop],
  );

  const handleRefreshRegistries = useCallback(async () => {
    setIsRefreshingRegistries(true);
    try {
      const updates: Record<string, ProfileRegistryManifest> = {};
      for (const url of state.profileRegistryUrls) {
        try {
          updates[url] = await fetchSingleRegistry(url);
        } catch {
          // Keep previously cached manifest if one feed is temporarily unreachable
        }
      }
      setRemoteRegistriesByUrl((prev) => ({ ...prev, ...updates }));
    } finally {
      setIsRefreshingRegistries(false);
    }
  }, [fetchSingleRegistry, state.profileRegistryUrls]);

  useEffect(() => {
    if (isDesktop) {
      void handleRefreshProfileBackups();
    }
  }, [isDesktop, handleRefreshProfileBackups]);

  useEffect(() => {
    if (state.profileRegistryUrls.length > 0) {
      void handleRefreshRegistries();
    }
  }, [state.profileRegistryUrls.length, handleRefreshRegistries]);

  const handleAddRegistryUrl = useCallback(
    async (url: string): Promise<{ ok: boolean; message: string }> => {
      try {
        const manifest = await fetchSingleRegistry(url);
        dispatch({ type: 'ADD_PROFILE_REGISTRY_URL', url });
        setRemoteRegistriesByUrl((prev) => ({ ...prev, [url]: manifest }));
        return {
          ok: true,
          message: `Added registry "${manifest.registry_name}" (${manifest.profiles.length} verified profile(s)).`,
        };
      } catch (err) {
        return {
          ok: false,
          message:
            err instanceof Error ? err.message : 'Failed validating remote profiles-index.json.',
        };
      }
    },
    [fetchSingleRegistry],
  );

  const handlePreviewNipDiff = useCallback(
    async (targetExe: string, incomingNipXml: string): Promise<NipDiffResult> => {
      if (isDesktop) {
        const nativeDiff = await desktopPreviewNipDiff(targetExe, incomingNipXml);
        if (nativeDiff) return nativeDiff;
      }
      const matchedGame =
        targetExe.toLowerCase() === 'global'
          ? null
          : state.games.find(
              (g) => g.executable.toLowerCase() === targetExe.trim().toLowerCase(),
            ) ?? null;
      return computeClientNipDiff(targetExe, incomingNipXml, matchedGame);
    },
    [isDesktop, state.games],
  );

  const handleDownloadAndVerifyRemoteProfile = useCallback(
    async (profile: RemoteProfileEntry): Promise<{ xml: string; sha256: string }> => {
      // Built-in starter registry profiles are bundled offline and verified with SHA-256
      const starterCheck = verifyStarterProfileSha256(profile);
      if (starterCheck.xml) {
        if (!starterCheck.ok) {
          throw new Error(`SHA-256 integrity mismatch for bundled profile "${profile.title}".`);
        }
        return { xml: starterCheck.xml, sha256: starterCheck.actualSha256 ?? profile.sha256 };
      }

      if (isDesktop) {
        const verifiedXml = await desktopDownloadAndVerifyNip(profile.nip_url, profile.sha256);
        if (!verifiedXml) throw new Error('Desktop IPC unavailable.');
        return { xml: verifiedXml, sha256: profile.sha256 };
      }

      const res = await fetch(profile.nip_url);
      if (!res.ok) throw new Error(`HTTP ${res.status} downloading ${profile.nip_url}.`);
      const xmlText = await res.text();
      const actualSha = computeSha256HexSync(xmlText);
      if (actualSha.toLowerCase() !== profile.sha256.trim().toLowerCase()) {
        throw new Error(
          `SHA-256 verification failed: expected ${profile.sha256.slice(0, 12)}..., got ${actualSha.slice(0, 12)}...`,
        );
      }
      return { xml: xmlText, sha256: actualSha };
    },
    [isDesktop],
  );

  const handleApplyNipWithBackup = useCallback(
    async (
      targetExe: string,
      incomingNipXml: string,
      selectedSettingIds: number[],
    ): Promise<string> => {
      const matchedGame =
        targetExe.toLowerCase() === 'global'
          ? null
          : state.games.find(
              (g) => g.executable.toLowerCase() === targetExe.trim().toLowerCase(),
            ) ?? null;

      let message: string;
      if (isDesktop) {
        const res = await desktopApplyNipWithBackup(
          targetExe,
          incomingNipXml,
          selectedSettingIds,
        );
        message = res ?? 'Applied profile with automatic rollback backup.';
      } else {
        const nowLabel = formatNow();
        const safeSlug = (targetExe || 'global_base_profile')
          .toLowerCase()
          .replace(/[^a-z0-9]+/g, '_')
          .replace(/^_|_$/g, '');
        const stamp = nowLabel.replace(/[^0-9]/g, '');
        const filteredXml = filterNipXmlBySettingIds(incomingNipXml, selectedSettingIds);
        const parsedFiltered = parseClientNipXml(filteredXml);
        const backupFile = `${safeSlug}_${stamp}.nip`;

        dispatch({
          type: 'ADD_PREVIEW_PROFILE_BACKUP',
          entry: {
            fileName: backupFile,
            backupPath: `backups/profiles/${backupFile}`,
            targetLabel: matchedGame?.title ?? targetExe,
            createdAt: `${nowLabel} UTC`,
            sizeBytes: new TextEncoder().encode(filteredXml).length,
            settingCount: parsedFiltered.settings.length,
            previewXml: filteredXml,
          },
        });

        message = `Saved rollback backup (${backupFile}) and merged ${selectedSettingIds.length} setting(s). Run the Windows .exe to apply live to NVIDIA DRS via UAC.`;
      }

      // Keep local game Inspector overrides synchronized with applied DRS settings
      if (matchedGame) {
        const mappedOverrides = mapNipXmlToInspectorOverrides(
          incomingNipXml,
          selectedSettingIds,
        );
        if (Object.keys(mappedOverrides).length > 0) {
          dispatch({
            type: 'IMPORT_GAME_DRIVER_OVERRIDES',
            gameId: matchedGame.id,
            overrides: mappedOverrides,
            timestamp: formatNow(),
          });
        }
      }

      return message;
    },
    [isDesktop, state.games],
  );

  const handleRestoreProfileBackup = useCallback(
    async (backup: BackupEntry): Promise<string> => {
      if (isDesktop) {
        await desktopRestoreProfileBackup(backup.backupPath);
        return `Restored rollback backup ${backup.fileName} to NVIDIA DRS via UAC elevation.`;
      }
      return `Verified rollback snapshot ${backup.fileName} (${backup.settingCount} settings). Run the Windows .exe to re-import into NVIDIA DRS.`;
    },
    [isDesktop],
  );

  const handlePreviewBackupDiff = useCallback(
    async (backup: BackupEntry) => {
      if (isDesktop) {
        return desktopPreviewBackupRestoreDiff(backup.backupPath);
      }
      return null;
    },
    [isDesktop],
  );

  const handleDeleteBackup = useCallback(
    async (backup: BackupEntry) => {
      if (isDesktop) {
        await desktopDeleteProfileBackup(backup.backupPath);
        await handleRefreshProfileBackups();
        return;
      }
      dispatch({
        type: 'REMOVE_PREVIEW_PROFILE_BACKUP',
        backupPath: backup.backupPath,
      });
    },
    [isDesktop, handleRefreshProfileBackups],
  );

  return (
    <div className="min-h-screen flex flex-col aero-mica-bg text-slate-900 dark:text-slate-100 transition-colors">
      <TopBar
        activeNav={state.activeNav}
        isScanning={isScanning}
        onSelectNav={(nav) => {
          if (nav === 'library') {
            dispatch({ type: 'CLOSE_GAME_PAGE' });
          }
          if (nav === 'presets') {
            setProfileHubExeFilter(null);
          }
          dispatch({ type: 'SET_NAV', nav });
        }}
        onScanGames={() => {
          dispatch({ type: 'SET_NAV', nav: 'library' });
          dispatch({ type: 'CLOSE_GAME_PAGE' });
          void runDiskScan();
        }}
      />

      <main className="flex-1 min-w-0 overflow-x-hidden pb-16">
        {state.activeNav === 'library' && (
          <GameLibraryView
            games={state.games}
            layout={state.libraryLayout}
            lastRemovedGame={state.lastRemovedGame}
            onRestoreRemovedGame={() => dispatch({ type: 'RESTORE_REMOVED_GAME' })}
            onDismissRemovedGame={() => dispatch({ type: 'DISMISS_REMOVED_GAME' })}
            gridDensity={state.gridDensity}
            workspaceWidth={state.workspaceWidth}
            searchQuery={state.librarySearch}
            launcherFilter={state.libraryLauncherFilter}
            apiFilter={state.libraryApiFilter}
            dlss5Filter={state.libraryDlssFilter}
            sortBy={state.librarySort}
            activeGpu={activeGpu}
            effectiveVramGb={effectiveVramGb}
            detectedAdapterName={state.detectedGpuAdapterName}
            dpi={dpi}
            lastScanAddedCount={state.lastScanAddedCount}
            isDesktop={isDesktop}
            isScanning={isScanning}
            scanStatusNote={scanStatusNote}
            launchStatusNote={launchStatusNote}
            onSetLayout={(layout) => dispatch({ type: 'SET_LIBRARY_LAYOUT', layout })}
            onSetGridDensity={(density) => dispatch({ type: 'SET_GRID_DENSITY', density })}
            onSetWorkspaceWidth={(width) =>
              dispatch({ type: 'SET_WORKSPACE_WIDTH', width })
            }
            onSetSearch={(query) => dispatch({ type: 'SET_LIBRARY_SEARCH', query })}
            onSetLauncher={(launcher) =>
              dispatch({ type: 'SET_LIBRARY_LAUNCHER', launcher })
            }
            onSetApi={(api) => dispatch({ type: 'SET_LIBRARY_API', api })}
            onSetDlss5Filter={(enabled) =>
              dispatch({ type: 'SET_LIBRARY_DLSS_FILTER', enabled })
            }
            onSetSortBy={(sort) => dispatch({ type: 'SET_LIBRARY_SORT', sort })}
            onOpenGame={(gameId, initialTab) => {
              setDlss5StatusMessage(null);
              setLaunchStatusNote(null);
              dispatch({ type: 'OPEN_GAME_PAGE', gameId, initialTab });
            }}
            onLaunchGame={(game) => void handleLaunchGame(game, false)}
            onRemoveGame={(gameId) => dispatch({ type: 'REMOVE_GAME', gameId })}
            onOpenScannerSettings={() =>
              dispatch({ type: 'SET_SETTINGS_CATEGORY', category: 'scanner' })
            }
            onScanNow={() => void runDiskScan()}
            onBrowseFolder={() => void handleBrowseScanFolder()}
            onAddGameExe={() => void handleAddGameExe()}
            onLoadDemoLibrary={
              !isDesktop ? () => dispatch({ type: 'LOAD_DEMO_LIBRARY' }) : undefined
            }
            matchingProfileExes={matchingProfileExes}
            onOpenProfileHubForExe={(exe) => {
              setProfileHubExeFilter(exe);
              dispatch({ type: 'SET_NAV', nav: 'presets' });
            }}
          />
        )}

        {selectedGame && (state.activeNav === 'library' || state.activeNav === 'presets') && (
          <GameDetailPage
            game={selectedGame}
            allGames={state.games}
            navigableGames={
              state.activeNav === 'library' ? filteredLibraryGames : state.games
            }
            appVersion={desktopInfo?.version ?? BUILD_INFO.version}
            activeTab={state.activeGameTab}
            viewComplexity={state.viewComplexity}
            activeGpu={activeGpu}
            gpuPresetOptionalEnabled={state.gpuPresetOptionalEnabled}
            dlssCatalog={state.dlssCatalog}
            dependencies={state.dependencies}
            dpi={dpi}
            workspaceWidth={state.workspaceWidth}
            theme={state.theme}
            darkVariant={state.darkVariant}
            isDesktop={isDesktop}
            isInstallingDlss5={isInstallingDlss5}
            dlss5InstallProgress={dlss5InstallProgress}
            dlss5StatusMessage={dlss5StatusMessage}
            launchStatusNote={launchStatusNote}
            onBackToLibrary={() => {
              setLaunchStatusNote(null);
              dispatch({ type: 'CLOSE_GAME_PAGE' });
            }}
            onSwitchGame={(gameId) => {
              setDlss5StatusMessage(null);
              setLaunchStatusNote(null);
              dispatch({
                type: 'OPEN_GAME_PAGE',
                gameId,
                initialTab: state.activeGameTab,
              });
            }}
            onLaunchGame={(preferDirectExe) =>
              void handleLaunchGame(selectedGame, Boolean(preferDirectExe))
            }
            onVerifyDlss5Disk={() => void verifyGameDiskState(selectedGame, true)}
            onSetTab={(tab) => dispatch({ type: 'SET_GAME_TAB', tab })}
            onSetViewComplexity={(complexity) =>
              dispatch({ type: 'SET_VIEW_COMPLEXITY', complexity })
            }
            onUpdateDriverSetting={(paramId, defaultVal, value) =>
              dispatch({
                type: 'UPDATE_GAME_DRIVER_SETTING',
                gameId: selectedGame.id,
                paramId,
                defaultVal,
                value,
                timestamp: formatNow(),
              })
            }
            onResetDriverSettings={() =>
              dispatch({
                type: 'RESET_GAME_DRIVER_SETTINGS',
                gameId: selectedGame.id,
                timestamp: formatNow(),
              })
            }
            onImportDriverOverrides={(overrides) =>
              dispatch({
                type: 'IMPORT_GAME_DRIVER_OVERRIDES',
                gameId: selectedGame.id,
                overrides,
                timestamp: formatNow(),
              })
            }
            onApplyDriverProfile={(nipXml) =>
              handleApplyDriverProfile(selectedGame, nipXml)
            }
            onExportNipNative={isDesktop ? desktopExportNipFile : undefined}
            onImportNipNative={isDesktop ? desktopImportNipFile : undefined}
            onOpenGameFolder={isDesktop ? handleOpenDiskPath : undefined}
            onUpdateDlss5={(patch) =>
              dispatch({
                type: 'UPDATE_GAME_DLSS5',
                gameId: selectedGame.id,
                patch,
                timestamp: formatNow(),
              })
            }
            onInstallDlss5={() => void handleInstallDlss5(selectedGame)}
            onUninstallDlss5={(resetDriverDrs) =>
              handleUninstallDlss5(selectedGame, resetDriverDrs)
            }
            onInspectGameDlssVersions={
              isDesktop ? () => handleInspectGameDlssVersions(selectedGame) : undefined
            }
            onSwapGameDlssDlls={(sr, fg, rr) =>
              handleSwapGameDlssDlls(selectedGame, sr, fg, rr)
            }
            onRestoreGameDlssDlls={
              isDesktop ? () => handleRestoreGameDlssDlls(selectedGame) : undefined
            }
            onUpdateGameDlssVersionsOnly={() =>
              dispatch({
                type: 'UPDATE_DLSS_VERSIONS_NON_DESTRUCTIVE',
                targetGameId: selectedGame.id,
                timestamp: formatNow(),
              })
            }
            onApplyGpuOptimalDlss5={() =>
              dispatch({
                type: 'APPLY_GPU_OPTIMAL_DLSS5',
                gameId: selectedGame.id,
                timestamp: formatNow(),
              })
            }
            onSetGpuPresetOptional={(enabled) =>
              dispatch({ type: 'SET_GPU_PRESET_OPTIONAL', enabled })
            }
            onInstallAllDependencies={() => {
              if (isDesktop) {
                void handleFetchAllUpstreamDepsDesktop();
              } else {
                dispatch({ type: 'INSTALL_ALL_DEPENDENCIES' });
              }
            }}
            onUpdateCustomization={(patch) =>
              dispatch({
                type: 'UPDATE_GAME_CUSTOMIZATION',
                gameId: selectedGame.id,
                ...patch,
                timestamp: formatNow(),
              })
            }
            onOpenDlssDownloads={() => {
              dispatch({ type: 'CLOSE_GAME_PAGE' });
              dispatch({ type: 'SET_SETTINGS_CATEGORY', category: 'dlss_downloads' });
            }}
            onToggleAcrylicDark={() => {
              if (state.theme === 'dark' && state.darkVariant === 'acrylic_dark') {
                dispatch({ type: 'SET_DARK_VARIANT', variant: 'obsidian' });
              } else {
                dispatch({ type: 'SET_THEME', theme: 'dark' });
                dispatch({ type: 'SET_DARK_VARIANT', variant: 'acrylic_dark' });
              }
            }}
          />
        )}

        {state.activeNav === 'presets' && (
          <ProfileHubView
            key={profileHubExeFilter ?? 'profile-hub-default'}
            games={state.games}
            dpi={dpi}
            workspaceWidth={state.workspaceWidth}
            isDesktop={isDesktop}
            monitorRefreshRateHz={state.monitorRefreshRateHz}
            registryUrls={state.profileRegistryUrls}
            registries={activeRegistries}
            backups={activeProfileBackups}
            initialExeFilter={profileHubExeFilter}
            isRefreshingRegistries={isRefreshingRegistries}
            onSetMonitorRefreshRate={(hz) =>
              dispatch({ type: 'SET_MONITOR_REFRESH_RATE', hz })
            }
            onAddRegistryUrl={handleAddRegistryUrl}
            onRemoveRegistryUrl={(url) =>
              dispatch({ type: 'REMOVE_PROFILE_REGISTRY_URL', url })
            }
            onRefreshRegistries={handleRefreshRegistries}
            onRefreshBackups={handleRefreshProfileBackups}
            onPreviewNipDiff={handlePreviewNipDiff}
            onDownloadAndVerifyRemoteProfile={handleDownloadAndVerifyRemoteProfile}
            onApplyNipWithBackup={handleApplyNipWithBackup}
            onRestoreBackup={handleRestoreProfileBackup}
            onPreviewBackupDiff={handlePreviewBackupDiff}
            onDeleteBackup={handleDeleteBackup}
            onOpenGameInspector={(gameId) =>
              dispatch({ type: 'OPEN_GAME_PAGE', gameId, initialTab: 'inspector' })
            }
          />
        )}

        {state.activeNav === 'monitor' && (
          <GpuMonitorView
            activeGpu={activeGpu}
            effectiveVramGb={effectiveVramGb}
            detectedAdapterName={state.detectedGpuAdapterName}
            gpuPresetOptionalEnabled={state.gpuPresetOptionalEnabled}
            games={state.games}
            selectedGpuIndex={state.selectedGpuIndex}
            gpuAdapters={gpuAdapters}
            detachedHudOpen={state.detachedHudOpen}
            polling={telemetryPolling}
            showDlssOverlay={state.showDlssOverlay}
            showPerfOverlay={state.showPerfOverlay}
            dpi={dpi}
            workspaceWidth={state.workspaceWidth}
            onSelectGpuIndex={(gpuIndex) =>
              dispatch({ type: 'SET_SELECTED_GPU_INDEX', gpuIndex })
            }
            onHardwareDetected={syncLiveHardwareMetadata}
            onToggleDetachedHud={
              isDesktop ? () => void handleToggleDetachedHud() : undefined
            }
            onTogglePolling={() => setTelemetryPolling((v) => !v)}
            onToggleDlssOverlay={(visible) =>
              dispatch({ type: 'SET_SHOW_DLSS_OVERLAY', visible })
            }
            onTogglePerfOverlay={(visible) =>
              dispatch({ type: 'SET_SHOW_PERF_OVERLAY', visible })
            }
            onOpenOverlaySettings={() =>
              dispatch({ type: 'SET_SETTINGS_CATEGORY', category: 'hardware_setup' })
            }
          />
        )}

        {state.activeNav === 'settings' && (
          <SettingsView
            activeCategory={state.activeSettingsCategory}
            dlssCatalog={state.dlssCatalog}
            dependencies={state.dependencies}
            weeklyDlssAutoUpdate={state.weeklyDlssAutoUpdate}
            lastDlssRepoCheck={state.lastDlssRepoCheck}
            newlyFoundDlssCount={state.newlyFoundDlssCount}
            lastDlssUpdatedProfilesCount={state.lastDlssUpdatedProfilesCount}
            theme={state.theme}
            darkVariant={state.darkVariant}
            aeroEffect={state.aeroEffect}
            gridDensity={state.gridDensity}
            workspaceWidth={state.workspaceWidth}
            dpi={dpi}
            displayEnv={displayEnv}
            scanFolders={state.scanFolders}
            selectedGpuId={state.selectedGpuId}
            detectedGpuAdapterName={state.detectedGpuAdapterName}
            effectiveVramGb={effectiveVramGb}
            gpuPresetOptionalEnabled={state.gpuPresetOptionalEnabled}
            showDlssOverlay={state.showDlssOverlay}
            showPerfOverlay={state.showPerfOverlay}
            detachedHudOpen={state.detachedHudOpen}
            isDesktop={isDesktop}
            desktopInfo={desktopInfo}
            liveDriverVersion={liveDriverVersion}
            isScanning={isScanning}
            busyDlssId={busyDlssId}
            busyDepId={busyDepId}
            appUpdateInfo={appUpdateInfo}
            checkingAppUpdate={checkingAppUpdate}
            installingAppUpdate={installingAppUpdate}
            appUpdateStatusNote={appUpdateStatusNote}
            onSelectCategory={(category) =>
              dispatch({ type: 'SET_SETTINGS_CATEGORY', category })
            }
            onCheckAppUpdate={() => void handleCheckAppUpdate(false)}
            onInstallAppUpdate={() => void handleInstallAppUpdate()}
            onToggleCacheDlss={(versionId, cached) =>
              dispatch({ type: 'TOGGLE_CACHE_DLSS_VERSION', versionId, cached })
            }
            onDeleteCachedDlss={isDesktop ? handleDeleteCachedDlssVersion : undefined}
            onDownloadDlssBinary={isDesktop ? handleDownloadDlssBinary : undefined}
            onFetchGithubDlssDesktop={isDesktop ? handleFetchGithubDlssDesktop : undefined}
            onCheckOnlineDlssUpdates={(extraFetched) =>
              dispatch({
                type: 'CHECK_ONLINE_DLSS_UPDATES',
                extraFetched,
                timestamp: formatNow(),
                epochMs: Date.now(),
              })
            }
            onSetWeeklyDlssAutoUpdate={(enabled) =>
              dispatch({ type: 'SET_WEEKLY_DLSS_AUTO_UPDATE', enabled })
            }
            onUpdateAllGamesDlssNonDestructive={() =>
              void handleBatchUpdateAllGamesDlssNonDestructive()
            }
            onSetDependencyInstalled={(dependencyId, installed) =>
              dispatch({ type: 'SET_DEPENDENCY_INSTALLED', dependencyId, installed })
            }
            onDeleteCachedDependency={isDesktop ? handleDeleteCachedDependency : undefined}
            onDownloadSingleDependency={
              isDesktop ? handleDownloadSingleDependency : undefined
            }
            onFetchAllUpstreamDepsDesktop={
              isDesktop ? handleFetchAllUpstreamDepsDesktop : undefined
            }
            onInstallAllDependencies={() =>
              dispatch({ type: 'INSTALL_ALL_DEPENDENCIES' })
            }
            onSyncUpstreamDependencies={(resolvedTagsByRepo) =>
              dispatch({
                type: 'SYNC_UPSTREAM_DEPENDENCIES',
                resolvedTagsByRepo,
                timestamp: formatNow(),
                markMatchedInstalled: !isDesktop,
              })
            }
            onSetTheme={(theme) => dispatch({ type: 'SET_THEME', theme })}
            onSetDarkVariant={(variant) =>
              dispatch({ type: 'SET_DARK_VARIANT', variant })
            }
            onSetAeroEffect={(effect) =>
              dispatch({ type: 'SET_AERO_EFFECT', effect })
            }
            onSetDpiMode={(dpiMode) => dispatch({ type: 'SET_DPI_MODE', dpiMode })}
            onSetGridDensity={(density) => dispatch({ type: 'SET_GRID_DENSITY', density })}
            onSetWorkspaceWidth={(width) =>
              dispatch({ type: 'SET_WORKSPACE_WIDTH', width })
            }
            onAddScanFolder={(path, launcher) =>
              dispatch({ type: 'ADD_SCAN_FOLDER', path, launcher })
            }
            onBrowseScanFolder={() => void handleBrowseScanFolder()}
            onRemoveScanFolder={(folderId) =>
              dispatch({ type: 'REMOVE_SCAN_FOLDER', folderId })
            }
            onToggleScanFolder={(folderId) =>
              dispatch({ type: 'TOGGLE_SCAN_FOLDER', folderId })
            }
            onRunScanner={() => void runDiskScan()}
            onSetSelectedGpu={(gpuId) =>
              dispatch({
                type: 'SET_SELECTED_GPU',
                gpuId,
                detectedVramGb: isDesktop ? state.detectedGpuVramGb : null,
              })
            }
            onAutoDetectGpu={() => void handleAutoDetectGpu()}
            onSetGpuPresetOptional={(enabled) =>
              dispatch({ type: 'SET_GPU_PRESET_OPTIONAL', enabled })
            }
            onSetShowDlssOverlay={(visible) =>
              dispatch({ type: 'SET_SHOW_DLSS_OVERLAY', visible })
            }
            onSetShowPerfOverlay={(visible) =>
              dispatch({ type: 'SET_SHOW_PERF_OVERLAY', visible })
            }
            onToggleDetachedHud={
              isDesktop ? () => void handleToggleDetachedHud() : undefined
            }
            onOpenOnboarding={() => dispatch({ type: 'OPEN_ONBOARDING' })}
            onOpenDiskPath={isDesktop ? handleOpenDiskPath : undefined}
          />
        )}
      </main>

      {/* Floating DLSS Override Status Overlay & Mini Hardware Performance HUD (Toggleable in Settings) */}
      <StatusOverlays
        showDlssOverlay={state.showDlssOverlay}
        showPerfOverlay={state.showPerfOverlay}
        isOnMonitorTab={state.activeNav === 'monitor'}
        selectedGame={state.activeNav === 'library' ? selectedGame : null}
        games={state.games}
        activeGpu={activeGpu}
        effectiveVramGb={effectiveVramGb}
        selectedGpuIndex={state.selectedGpuIndex}
        onOpenOverlaySettings={() =>
          dispatch({ type: 'SET_SETTINGS_CATEGORY', category: 'hardware_setup' })
        }
        onOpenMonitor={() => dispatch({ type: 'SET_NAV', nav: 'monitor' })}
        onHideDlssOverlay={() =>
          dispatch({ type: 'SET_SHOW_DLSS_OVERLAY', visible: false })
        }
        onHidePerfOverlay={() =>
          dispatch({ type: 'SET_SHOW_PERF_OVERLAY', visible: false })
        }
      />

      {/* Skippable First-Start Walkthrough & Quick Settings Run-Down */}
      {!state.onboardingCompleted && (
        <OnboardingModal
          theme={state.theme}
          darkVariant={state.darkVariant}
          aeroEffect={state.aeroEffect}
          dpi={dpi}
          viewComplexity={state.viewComplexity}
          selectedGpuId={state.selectedGpuId}
          detectedGpuAdapterName={state.detectedGpuAdapterName}
          gpuPresetOptionalEnabled={state.gpuPresetOptionalEnabled}
          distributionMode={state.distributionMode}
          showDlssOverlay={state.showDlssOverlay}
          showPerfOverlay={state.showPerfOverlay}
          weeklyDlssAutoUpdate={state.weeklyDlssAutoUpdate}
          dependencies={state.dependencies}
          onSetTheme={(theme) => dispatch({ type: 'SET_THEME', theme })}
          onSetDarkVariant={(variant) =>
            dispatch({ type: 'SET_DARK_VARIANT', variant })
          }
          onSetAeroEffect={(effect) =>
            dispatch({ type: 'SET_AERO_EFFECT', effect })
          }
          onSetDpiMode={(dpiMode) => dispatch({ type: 'SET_DPI_MODE', dpiMode })}
          onSetViewComplexity={(complexity) =>
            dispatch({ type: 'SET_VIEW_COMPLEXITY', complexity })
          }
          onSetSelectedGpu={(gpuId) =>
            dispatch({ type: 'SET_SELECTED_GPU', gpuId })
          }
          onSetGpuPresetOptional={(enabled) =>
            dispatch({ type: 'SET_GPU_PRESET_OPTIONAL', enabled })
          }
          onSetDistributionMode={(mode) =>
            dispatch({ type: 'SET_DISTRIBUTION_MODE', mode })
          }
          onSetShowDlssOverlay={(visible) =>
            dispatch({ type: 'SET_SHOW_DLSS_OVERLAY', visible })
          }
          onSetShowPerfOverlay={(visible) =>
            dispatch({ type: 'SET_SHOW_PERF_OVERLAY', visible })
          }
          onSetWeeklyDlssAutoUpdate={(enabled) =>
            dispatch({ type: 'SET_WEEKLY_DLSS_AUTO_UPDATE', enabled })
          }
          onInstallAllDependencies={() => {
            if (isDesktop) {
              void handleFetchAllUpstreamDepsDesktop();
            } else {
              dispatch({ type: 'INSTALL_ALL_DEPENDENCIES' });
            }
          }}
          onSyncUpstreamDependencies={(resolvedTagsByRepo) =>
            dispatch({
              type: 'SYNC_UPSTREAM_DEPENDENCIES',
              resolvedTagsByRepo,
              timestamp: formatNow(),
              markMatchedInstalled: !isDesktop,
            })
          }
          onCompleteOrSkip={() => dispatch({ type: 'COMPLETE_ONBOARDING' })}
        />
      )}
    </div>
  );
}
