/**
 * @license
 * SPDX-License-Identifier: Apache-2.0
 */

import React, { useCallback, useEffect, useMemo, useReducer, useRef, useState } from 'react';
import { GameDetailPage } from './components/GameDetailPage';
import { GameLibraryView } from './components/GameLibraryView';
import { GpuMonitorView } from './components/GpuMonitorView';
import { OnboardingModal } from './components/OnboardingModal';
import { OnlinePresetsView } from './components/OnlinePresetsView';
import { SettingsView } from './components/SettingsView';
import { StatusOverlays } from './components/StatusOverlays';
import { TopBar } from './components/TopBar';
import { RTX_GPU_DATABASE } from './data/catalog';
import {
  type AppState,
  appReducer,
  createInitialAppState,
} from './state/appStore';
import type {
  DlssVersionRecord,
  GameProfile,
  ModDependencyRecord,
  ScanFolderEntry,
} from './types/domain';
import {
  type DesktopInfo,
  type Dlss5InstallProgressEvent,
  desktopApplyNipProfile,
  desktopApplyWindowAppearance,
  desktopDownloadDlssVersion,
  desktopExportNipFile,
  desktopFetchGithubDlssReleases,
  desktopGetDefaultScanFolders,
  desktopGetInfo,
  desktopImportNipFile,
  desktopInspectGameDlss5,
  desktopInstallDlss5ToGame,
  desktopLaunchGame,
  desktopListCachedItems,
  desktopListenDlss5Progress,
  desktopLoadPersistedState,
  desktopOpenExternalUrl,
  desktopOpenPathInExplorer,
  desktopPickGameExecutable,
  desktopPickScanFolder,
  desktopPollGpuTelemetry,
  desktopSavePersistedState,
  desktopScanGamesOnDisk,
  desktopSyncDependency,
  desktopUninstallDlss5FromGame,
  isDesktopRuntime,
} from './utils/desktopBridge';
import {
  isWeeklyDlssCheckDue,
  parseNvidiaDlssGithubReleases,
  probeBrowserGpuAdapter,
} from './utils/dlss5Engine';
import {
  computeAutoAndEffectiveDpi,
  type DisplayEnvironment,
} from './utils/dpiAndNip';
import { useGpuTelemetry } from './utils/useGpuTelemetry';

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
      devicePixelRatio: 1,
    };
  }
  return {
    screenWidth: window.screen?.width || window.innerWidth || 1920,
    screenHeight: window.screen?.height || window.innerHeight || 1080,
    viewportWidth: window.innerWidth || 1440,
    devicePixelRatio: window.devicePixelRatio || 1,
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

function serializePersistedState(state: AppState): string {
  return JSON.stringify({
    onboardingCompleted: state.onboardingCompleted,
    theme: state.theme,
    darkVariant: state.darkVariant,
    aeroEffect: state.aeroEffect,
    dpiMode: state.dpiMode,
    viewComplexity: state.viewComplexity,
    libraryLayout: state.libraryLayout,
    selectedGpuId: state.selectedGpuId,
    detectedGpuAdapterName: state.detectedGpuAdapterName,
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
  });
}

export default function App() {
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
      });

      try {
        const raw = window.localStorage.getItem(STORAGE_KEY);
        if (!raw) return defaults;
        const parsed = JSON.parse(raw);
        return {
          ...defaults,
          onboardingCompleted:
            skipOnboarding || Boolean(parsed.onboardingCompleted),
          theme: parsed.theme === 'light' ? 'light' : 'dark',
          darkVariant: ['obsidian', 'slate', 'graphite'].includes(parsed.darkVariant)
            ? parsed.darkVariant
            : defaults.darkVariant,
          aeroEffect: ['off', 'subtle', 'mica', 'acrylic'].includes(parsed.aeroEffect)
            ? parsed.aeroEffect
            : defaults.aeroEffect,
          dpiMode:
            parsed.dpiMode === 'auto' || [100, 125, 150, 175, 200].includes(parsed.dpiMode)
              ? parsed.dpiMode
              : 'auto',
          viewComplexity: parsed.viewComplexity === 'advanced' ? 'advanced' : 'basic',
          libraryLayout: ['grid', 'list', 'detailed'].includes(parsed.libraryLayout)
            ? parsed.libraryLayout
            : 'grid',
          selectedGpuId:
            RTX_GPU_DATABASE.find((g) => g.id === parsed.selectedGpuId)?.id ??
            defaults.selectedGpuId,
          detectedGpuAdapterName:
            typeof parsed.detectedGpuAdapterName === 'string' && parsed.detectedGpuAdapterName
              ? parsed.detectedGpuAdapterName
              : defaults.detectedGpuAdapterName,
          gpuPresetOptionalEnabled:
            typeof parsed.gpuPresetOptionalEnabled === 'boolean'
              ? parsed.gpuPresetOptionalEnabled
              : defaults.gpuPresetOptionalEnabled,
          distributionMode: parsed.distributionMode === 'installer' ? 'installer' : 'portable',
          showDlssOverlay:
            typeof parsed.showDlssOverlay === 'boolean'
              ? parsed.showDlssOverlay
              : defaults.showDlssOverlay,
          showPerfOverlay:
            typeof parsed.showPerfOverlay === 'boolean'
              ? parsed.showPerfOverlay
              : defaults.showPerfOverlay,
          weeklyDlssAutoUpdate:
            typeof parsed.weeklyDlssAutoUpdate === 'boolean'
              ? parsed.weeklyDlssAutoUpdate
              : defaults.weeklyDlssAutoUpdate,
          lastDlssCheckEpochMs:
            typeof parsed.lastDlssCheckEpochMs === 'number'
              ? parsed.lastDlssCheckEpochMs
              : defaults.lastDlssCheckEpochMs,
          lastDlssRepoCheck:
            typeof parsed.lastDlssRepoCheck === 'string'
              ? parsed.lastDlssRepoCheck
              : defaults.lastDlssRepoCheck,
          games: Array.isArray(parsed.games) ? parsed.games : defaults.games,
          dlssCatalog:
            Array.isArray(parsed.dlssCatalog) && parsed.dlssCatalog.length > 0
              ? parsed.dlssCatalog
              : defaults.dlssCatalog,
          dependencies:
            Array.isArray(parsed.dependencies) &&
            parsed.dependencies.length >= defaults.dependencies.length &&
            parsed.dependencies.every((d: { githubRepo?: unknown }) => typeof d?.githubRepo === 'string')
              ? parsed.dependencies
              : defaults.dependencies,
          scanFolders:
            Array.isArray(parsed.scanFolders) && parsed.scanFolders.length > 0
              ? parsed.scanFolders
              : defaults.scanFolders,
        };
      } catch {
        return defaults;
      }
    },
  );

  const [displayEnv, setDisplayEnv] = useState<DisplayEnvironment>(readDisplayEnvironment);
  const [telemetryPolling, setTelemetryPolling] = useState(true);
  const [desktopInfo, setDesktopInfo] = useState<DesktopInfo | null>(null);
  const [isScanning, setIsScanning] = useState(false);
  const [scanStatusNote, setScanStatusNote] = useState<string | null>(null);
  const [launchStatusNote, setLaunchStatusNote] = useState<string | null>(null);
  const [dlss5StatusMessage, setDlss5StatusMessage] = useState<string | null>(null);
  const [isInstallingDlss5, setIsInstallingDlss5] = useState(false);
  const [dlss5InstallProgress, setDlss5InstallProgress] =
    useState<Dlss5InstallProgressEvent | null>(null);
  const [busyDlssId, setBusyDlssId] = useState<string | null>(null);
  const [busyDepId, setBusyDepId] = useState<string | null>(null);

  const weeklyCheckRanRef = useRef(false);
  const diskHydratedRef = useRef(!isDesktop);
  const hardwareSyncedRef = useRef(false);

  // Listen to live 6-step DLSS 5 installation progress events from the Rust Tauri backend
  useEffect(() => {
    if (!isDesktop) return;
    let unlisten: (() => void) | null = null;
    desktopListenDlss5Progress((evt) => {
      setDlss5InstallProgress(evt);
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {
        // Ignore listener setup errors
      });
    return () => {
      unlisten?.();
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
          diskHydratedRef.current = true;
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

  // Listen for window resize & OS DPI scaling changes automatically
  useEffect(() => {
    const syncDisplay = () => setDisplayEnv(readDisplayEnvironment());
    window.addEventListener('resize', syncDisplay);
    const mql = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
    mql.addEventListener?.('change', syncDisplay);
    return () => {
      window.removeEventListener('resize', syncDisplay);
      mql.removeEventListener?.('change', syncDisplay);
    };
  }, [displayEnv.devicePixelRatio]);

  // Automatic once-a-week DLSS release check from https://github.com/NVIDIA/DLSS/releases
  useEffect(() => {
    if (weeklyCheckRanRef.current) return;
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
      });

    return () => {
      controller.abort();
      window.clearTimeout(timeout);
    };
  }, [isDesktop, state.weeklyDlssAutoUpdate, state.lastDlssCheckEpochMs]);

  const dpi = useMemo(
    () => computeAutoAndEffectiveDpi(state.dpiMode, displayEnv),
    [state.dpiMode, displayEnv],
  );

  // Sync Light / Customizable Dark Mode, Windows Aero blur, High-DPI root font size, and native Windows 11 DWM Mica
  useEffect(() => {
    const root = document.documentElement;
    root.classList.remove('dark', 'theme-obsidian', 'theme-slate', 'theme-graphite');
    if (state.theme === 'dark') {
      root.classList.add('dark', `theme-${state.darkVariant}`);
    }

    const blurMap = {
      off: '0px',
      subtle: '8px',
      mica: '20px',
      acrylic: '32px',
    };
    root.style.setProperty('--aero-blur', blurMap[state.aeroEffect]);
    root.style.fontSize = `${dpi.rootFontSizePx}px`;

    if (isDesktop) {
      desktopApplyWindowAppearance(
        state.theme,
        state.aeroEffect,
        dpi.effectiveScalePercent,
      ).catch(() => {
        // Ignore on unsupported older Windows builds
      });
    }
  }, [isDesktop, state.theme, state.darkVariant, state.aeroEffect, dpi.rootFontSizePx, dpi.effectiveScalePercent]);

  // Persist user configuration locally (localStorage + real Windows JSON file in Portable / LocalAppData)
  useEffect(() => {
    const serialized = serializePersistedState(state);
    try {
      window.localStorage.setItem(STORAGE_KEY, serialized);
    } catch {
      // Ignore storage quota errors
    }

    if (!isDesktop || !diskHydratedRef.current) return;
    const handle = window.setTimeout(() => {
      desktopSavePersistedState(serialized).catch(() => {
        // Ignore transient write errors
      });
    }, 250);

    return () => window.clearTimeout(handle);
  }, [
    isDesktop,
    state.onboardingCompleted,
    state.theme,
    state.darkVariant,
    state.aeroEffect,
    state.dpiMode,
    state.viewComplexity,
    state.libraryLayout,
    state.selectedGpuId,
    state.detectedGpuAdapterName,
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
  ]);

  const activeGpu =
    RTX_GPU_DATABASE.find((g) => g.id === state.selectedGpuId) ?? RTX_GPU_DATABASE[1];

  const activeNeuralCount = useMemo(
    () => state.games.filter((g) => g.dlss5.enabled && g.dlss5.installed).length,
    [state.games],
  );

  const { samples: telemetrySamples, liveHardware } = useGpuTelemetry(
    activeGpu,
    activeNeuralCount,
    telemetryPolling,
  );

  // Sync detected NVIDIA hardware from live nvidia-smi once on startup
  useEffect(() => {
    if (!isDesktop || hardwareSyncedRef.current || !liveHardware?.available) return;
    hardwareSyncedRef.current = true;
    dispatch({
      type: 'SET_SELECTED_GPU',
      gpuId: liveHardware.seriesId,
      detectedAdapterName: liveHardware.gpuName,
    });
  }, [isDesktop, liveHardware]);

  const selectedGame = state.selectedGameId
    ? state.games.find((g) => g.id === state.selectedGameId) ?? null
    : null;

  const verifyGameDiskState = useCallback(
    async (game: GameProfile, showToast = false) => {
      if (!isDesktop) return;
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
          installed: inspection.installed && (!game.isMultiplayer || game.dlss5.multiplayerOverrideUnlocked),
          installedFiles: inspection.presentFiles,
          originalStateBackedUp: inspection.originalStateBackedUp,
          exeArchitecture: inspection.exeArchitecture,
          installStatus: inspection.installStatus,
          detectedStackLabel: inspection.detectedStackLabel,
          missingFiles: inspection.missingFiles,
          inGameHotkeys: inspection.inGameHotkeys,
          timestamp: formatNow(),
        });
        if (showToast) {
          setDlss5StatusMessage(inspection.summary);
        }
      } catch (err) {
        if (showToast) {
          setDlss5StatusMessage(
            err instanceof Error ? err.message : 'Could not inspect game folder on disk.',
          );
        }
      }
    },
    [isDesktop],
  );

  // Automatically inspect the selected game's folder on disk when opened on Windows desktop
  // so pre-existing DLSS 5 installations or incomplete partial files are detected immediately!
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
      if (!res) return 'Desktop IPC unavailable.';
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
            inGameHotkeys: insp?.inGameHotkeys,
            timestamp: formatNow(),
          });
          setDlss5StatusMessage(res.message);
        }
      } catch (err) {
        setDlss5StatusMessage(
          err instanceof Error ? err.message : 'Failed to install DLSS 5 files to game folder.',
        );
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
            : `${game.installPath}\\${game.executable}`;
        setLaunchStatusNote(
          `Web preview launch ready for ${game.title} (${targetDesc}) — use the Windows desktop .exe to launch installed games directly.`,
        );
        return;
      }

      try {
        const res = await desktopLaunchGame(game, preferDirectExe);
        if (res) {
          setLaunchStatusNote(res.message);
        }
      } catch (err) {
        setLaunchStatusNote(
          err instanceof Error ? err.message : `Failed to launch ${game.title}.`,
        );
      }
    },
    [isDesktop],
  );

  const handleUninstallDlss5 = useCallback(
    async (game: GameProfile, resetDriverDrs?: boolean) => {
      setDlss5StatusMessage(null);
      if (!isDesktop) {
        dispatch({
          type: 'UNINSTALL_GAME_DLSS5',
          gameId: game.id,
          resetDriverDrs,
          timestamp: formatNow(),
        });
        return;
      }

      try {
        const res = await desktopUninstallDlss5FromGame(game.id, game.installPath);
        dispatch({
          type: 'UNINSTALL_GAME_DLSS5',
          gameId: game.id,
          resetDriverDrs,
          timestamp: formatNow(),
        });
        if (res) setDlss5StatusMessage(res.message);
      } catch (err) {
        setDlss5StatusMessage(
          err instanceof Error ? err.message : 'Failed to restore original game files.',
        );
      }
    },
    [isDesktop],
  );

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
    });

    const syncedCount = Object.keys(resolvedTags).length;
    return `Downloaded and verified ${syncedCount} of ${state.dependencies.length} upstream GitHub dependencies (${totalFiles} cached files) directly on your PC.`;
  }, [isDesktop, state.dependencies]);

  const handleAutoDetectGpu = useCallback(async () => {
    if (isDesktop) {
      try {
        const live = await desktopPollGpuTelemetry();
        if (live?.available) {
          dispatch({
            type: 'SET_SELECTED_GPU',
            gpuId: live.seriesId,
            detectedAdapterName: live.gpuName,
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
    });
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

  return (
    <div className="min-h-screen flex flex-col aero-mica-bg text-slate-900 dark:text-slate-100 transition-colors">
      <TopBar
        activeNav={state.activeNav}
        isScanning={isScanning}
        onSelectNav={(nav) => {
          if (nav === 'library') {
            dispatch({ type: 'CLOSE_GAME_PAGE' });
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
        {state.activeNav === 'library' && !selectedGame && (
          <GameLibraryView
            games={state.games}
            layout={state.libraryLayout}
            searchQuery={state.librarySearch}
            launcherFilter={state.libraryLauncherFilter}
            apiFilter={state.libraryApiFilter}
            activeGpu={activeGpu}
            dpi={dpi}
            lastScanAddedCount={state.lastScanAddedCount}
            isDesktop={isDesktop}
            isScanning={isScanning}
            scanStatusNote={scanStatusNote}
            launchStatusNote={launchStatusNote}
            onSetLayout={(layout) => dispatch({ type: 'SET_LIBRARY_LAYOUT', layout })}
            onSetSearch={(query) => dispatch({ type: 'SET_LIBRARY_SEARCH', query })}
            onSetLauncher={(launcher) =>
              dispatch({ type: 'SET_LIBRARY_LAUNCHER', launcher })
            }
            onSetApi={(api) => dispatch({ type: 'SET_LIBRARY_API', api })}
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
          />
        )}

        {state.activeNav === 'library' && selectedGame && (
          <GameDetailPage
            game={selectedGame}
            allGames={state.games}
            activeTab={state.activeGameTab}
            viewComplexity={state.viewComplexity}
            activeGpu={activeGpu}
            gpuPresetOptionalEnabled={state.gpuPresetOptionalEnabled}
            dlssCatalog={state.dlssCatalog}
            dependencies={state.dependencies}
            dpi={dpi}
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
              dispatch({ type: 'OPEN_GAME_PAGE', gameId });
            }}
            onLaunchGame={(preferDirectExe) =>
              void handleLaunchGame(selectedGame, Boolean(preferDirectExe))
            }
            onVerifyDlss5Disk={
              isDesktop ? () => void verifyGameDiskState(selectedGame, true) : undefined
            }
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
              void handleUninstallDlss5(selectedGame, resetDriverDrs)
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
            onOpenDlssDownloads={() =>
              dispatch({ type: 'SET_SETTINGS_CATEGORY', category: 'dlss_downloads' })
            }
          />
        )}

        {state.activeNav === 'presets' && (
          <OnlinePresetsView
            games={state.games}
            dpi={dpi}
            onSyncPreset={(preset) =>
              dispatch({
                type: 'SYNC_ONLINE_PRESET',
                preset,
                timestamp: formatNow(),
              })
            }
            onOpenSyncedGame={(gameId) =>
              dispatch({ type: 'OPEN_GAME_PAGE', gameId, initialTab: 'inspector' })
            }
          />
        )}

        {state.activeNav === 'monitor' && (
          <GpuMonitorView
            activeGpu={activeGpu}
            gpuPresetOptionalEnabled={state.gpuPresetOptionalEnabled}
            games={state.games}
            samples={telemetrySamples}
            polling={telemetryPolling}
            showDlssOverlay={state.showDlssOverlay}
            showPerfOverlay={state.showPerfOverlay}
            dpi={dpi}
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
            dpi={dpi}
            displayEnv={displayEnv}
            scanFolders={state.scanFolders}
            selectedGpuId={state.selectedGpuId}
            detectedGpuAdapterName={state.detectedGpuAdapterName}
            gpuPresetOptionalEnabled={state.gpuPresetOptionalEnabled}
            distributionMode={state.distributionMode}
            showDlssOverlay={state.showDlssOverlay}
            showPerfOverlay={state.showPerfOverlay}
            isDesktop={isDesktop}
            desktopInfo={desktopInfo}
            liveDriverVersion={liveHardware?.driverVersion ?? null}
            isScanning={isScanning}
            busyDlssId={busyDlssId}
            busyDepId={busyDepId}
            onSelectCategory={(category) =>
              dispatch({ type: 'SET_SETTINGS_CATEGORY', category })
            }
            onToggleCacheDlss={(versionId, cached) =>
              dispatch({ type: 'TOGGLE_CACHE_DLSS_VERSION', versionId, cached })
            }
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
              dispatch({
                type: 'UPDATE_DLSS_VERSIONS_NON_DESTRUCTIVE',
                timestamp: formatNow(),
              })
            }
            onSetDependencyInstalled={(dependencyId, installed) =>
              dispatch({ type: 'SET_DEPENDENCY_INSTALLED', dependencyId, installed })
            }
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
              dispatch({ type: 'SET_SELECTED_GPU', gpuId })
            }
            onAutoDetectGpu={() => void handleAutoDetectGpu()}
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
        telemetrySamples={telemetrySamples}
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
            })
          }
          onCompleteOrSkip={() => dispatch({ type: 'COMPLETE_ONBOARDING' })}
        />
      )}
    </div>
  );
}
