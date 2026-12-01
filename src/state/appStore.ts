import {
  DISCOVERABLE_SCAN_GAMES,
  INITIAL_DEPENDENCIES,
  INITIAL_DLSS_CATALOG,
  INITIAL_GAMES,
  INITIAL_SCAN_FOLDERS,
  RTX_GPU_DATABASE,
  UPSTREAM_NEW_DLSS_RELEASES,
} from '../data/catalog';
import type {
  AeroEffectLevel,
  DarkThemeVariant,
  DependencyId,
  Dlss5InstallStatus,
  DlssVersionRecord,
  DpiMode,
  DistributionMode,
  ExeArchitecture,
  GameDetailTab,
  GameDlss5Settings,
  GameProfile,
  LauncherName,
  LibraryLayoutMode,
  MainNavTab,
  ModDependencyRecord,
  OnlinePreset,
  RtxGpuSpec,
  ScanFolderEntry,
  SettingsCategory,
  ThemeMode,
  TitleThemeAccent,
  ViewComplexity,
} from '../types/domain';
import {
  applyUpstreamGithubReleaseTags,
  buildInstalledFilesManifest,
  getApiStackGuidance,
  getMissingStackDependencies,
  mergeOnlineDlssCatalog,
  uninstallAndRestoreOriginalDlss5,
  updateGamesDlssVersionsNonDestructively,
} from '../utils/dlss5Engine';

export interface AppState {
  activeNav: MainNavTab;
  selectedGameId: string | null;
  activeGameTab: GameDetailTab;
  activeSettingsCategory: SettingsCategory;

  // First-start onboarding walkthrough & quick setup
  onboardingCompleted: boolean;

  // Library controls
  libraryLayout: LibraryLayoutMode;
  librarySearch: string;
  libraryLauncherFilter: LauncherName | 'All';
  libraryApiFilter: GameProfile['api'] | 'All';

  // Display, Theme, Aero & High-DPI
  theme: ThemeMode;
  darkVariant: DarkThemeVariant;
  aeroEffect: AeroEffectLevel;
  dpiMode: DpiMode;
  viewComplexity: ViewComplexity;

  // Broad RTX GPU Series (auto-detected) + Optional Preset Toggle
  selectedGpuId: RtxGpuSpec['id'];
  detectedGpuAdapterName: string;
  gpuPresetOptionalEnabled: boolean;
  distributionMode: DistributionMode;

  // Toggleable HUD Overlays (Settings window)
  showDlssOverlay: boolean;
  showPerfOverlay: boolean;

  // Weekly Official NVIDIA/DLSS GitHub Releases Auto-Check
  weeklyDlssAutoUpdate: boolean;
  lastDlssCheckEpochMs: number;
  lastDlssRepoCheck: string;
  newlyFoundDlssCount: number;
  lastDlssUpdatedProfilesCount: number | null;

  // Collections
  games: GameProfile[];
  dlssCatalog: DlssVersionRecord[];
  dependencies: ModDependencyRecord[];
  scanFolders: ScanFolderEntry[];
  lastScanAddedCount: number | null;
}

export type AppAction =
  | { type: 'SET_NAV'; nav: MainNavTab }
  | { type: 'OPEN_GAME_PAGE'; gameId: string; initialTab?: GameDetailTab }
  | { type: 'CLOSE_GAME_PAGE' }
  | { type: 'SET_GAME_TAB'; tab: GameDetailTab }
  | { type: 'SET_SETTINGS_CATEGORY'; category: SettingsCategory }
  | { type: 'COMPLETE_ONBOARDING' }
  | { type: 'OPEN_ONBOARDING' }
  | { type: 'SET_LIBRARY_LAYOUT'; layout: LibraryLayoutMode }
  | { type: 'SET_LIBRARY_SEARCH'; query: string }
  | { type: 'SET_LIBRARY_LAUNCHER'; launcher: LauncherName | 'All' }
  | { type: 'SET_LIBRARY_API'; api: GameProfile['api'] | 'All' }
  | { type: 'SET_THEME'; theme: ThemeMode }
  | { type: 'SET_DARK_VARIANT'; variant: DarkThemeVariant }
  | { type: 'SET_AERO_EFFECT'; effect: AeroEffectLevel }
  | { type: 'SET_DPI_MODE'; dpiMode: DpiMode }
  | { type: 'SET_VIEW_COMPLEXITY'; complexity: ViewComplexity }
  | { type: 'SET_SELECTED_GPU'; gpuId: RtxGpuSpec['id']; detectedAdapterName?: string }
  | { type: 'SET_GPU_PRESET_OPTIONAL'; enabled: boolean }
  | { type: 'SET_DISTRIBUTION_MODE'; mode: DistributionMode }
  | { type: 'SET_SHOW_DLSS_OVERLAY'; visible: boolean }
  | { type: 'SET_SHOW_PERF_OVERLAY'; visible: boolean }
  | { type: 'SET_WEEKLY_DLSS_AUTO_UPDATE'; enabled: boolean }
  | {
      type: 'UPDATE_GAME_DRIVER_SETTING';
      gameId: string;
      paramId: string;
      defaultVal: string;
      value: string;
      timestamp: string;
    }
  | { type: 'RESET_GAME_DRIVER_SETTINGS'; gameId: string; timestamp: string }
  | {
      type: 'IMPORT_GAME_DRIVER_OVERRIDES';
      gameId: string;
      overrides: Record<string, string>;
      timestamp: string;
    }
  | { type: 'UPDATE_GAME_DLSS5'; gameId: string; patch: Partial<GameDlss5Settings>; timestamp: string }
  | { type: 'INSTALL_GAME_DLSS5'; gameId: string; timestamp: string }
  | {
      type: 'UNINSTALL_GAME_DLSS5';
      gameId: string;
      resetDriverDrs?: boolean;
      timestamp: string;
    }
  | { type: 'APPLY_GPU_OPTIMAL_DLSS5'; gameId: string; timestamp: string }
  | {
      type: 'UPDATE_GAME_CUSTOMIZATION';
      gameId: string;
      customArtworkUrl?: string;
      steamAppId?: string;
      titleAccent?: TitleThemeAccent;
      timestamp: string;
    }
  | { type: 'SYNC_ONLINE_PRESET'; preset: OnlinePreset; timestamp: string }
  | { type: 'TOGGLE_CACHE_DLSS_VERSION'; versionId: string; cached: boolean }
  | {
      type: 'CHECK_ONLINE_DLSS_UPDATES';
      extraFetched?: DlssVersionRecord[];
      timestamp: string;
      epochMs: number;
    }
  | {
      type: 'UPDATE_DLSS_VERSIONS_NON_DESTRUCTIVE';
      targetGameId?: string;
      timestamp: string;
    }
  | { type: 'SET_DEPENDENCY_INSTALLED'; dependencyId: DependencyId; installed: boolean }
  | { type: 'INSTALL_ALL_DEPENDENCIES' }
  | {
      type: 'SYNC_UPSTREAM_DEPENDENCIES';
      resolvedTagsByRepo: Record<string, string>;
      timestamp: string;
    }
  | { type: 'ADD_SCAN_FOLDER'; path: string; launcher: LauncherName }
  | { type: 'REMOVE_SCAN_FOLDER'; folderId: string }
  | { type: 'SET_SCAN_FOLDERS'; folders: ScanFolderEntry[] }
  | { type: 'TOGGLE_SCAN_FOLDER'; folderId: string }
  | { type: 'RUN_GAME_SCANNER'; timestamp: string }
  | {
      type: 'MERGE_SCANNED_GAMES';
      scannedGames: GameProfile[];
      folderCounts: Record<string, number>;
      timestamp: string;
    }
  | { type: 'ADD_SINGLE_GAME'; game: GameProfile }
  | { type: 'REMOVE_GAME'; gameId: string }
  | { type: 'LOAD_DEMO_LIBRARY' }
  | { type: 'HYDRATE_PERSISTED_STATE'; payload: Partial<AppState> }
  | {
      type: 'APPLY_DISK_CACHE_INVENTORY';
      cachedDlssVersions: string[];
      cachedDependencyIds: string[];
    }
  | {
      type: 'SET_GAME_DLSS5_DISK_STATE';
      gameId: string;
      installed: boolean;
      installedFiles: string[];
      originalStateBackedUp: boolean;
      restoredToOriginalAt?: string;
      exeArchitecture?: ExeArchitecture;
      installStatus?: Dlss5InstallStatus;
      detectedStackLabel?: string;
      missingFiles?: string[];
      inGameHotkeys?: string[];
      timestamp: string;
    };

export function createInitialAppState(options?: {
  detectedGpuId?: RtxGpuSpec['id'];
  detectedAdapterName?: string;
  skipOnboarding?: boolean;
  includeDemoGames?: boolean;
}): AppState {
  return {
    activeNav: 'library',
    selectedGameId: null,
    activeGameTab: 'inspector',
    activeSettingsCategory: 'dlss_downloads',

    onboardingCompleted: options?.skipOnboarding ?? false,

    libraryLayout: 'grid',
    librarySearch: '',
    libraryLauncherFilter: 'All',
    libraryApiFilter: 'All',

    theme: 'dark',
    darkVariant: 'slate',
    aeroEffect: 'mica',
    dpiMode: 'auto',
    viewComplexity: 'basic',

    selectedGpuId: options?.detectedGpuId ?? 'rtx_40_series',
    detectedGpuAdapterName:
      options?.detectedAdapterName ?? 'Auto-Matched RTX 40 Series (Ada Lovelace)',
    gpuPresetOptionalEnabled: true,
    distributionMode: 'portable',

    showDlssOverlay: true,
    showPerfOverlay: false,

    weeklyDlssAutoUpdate: true,
    lastDlssCheckEpochMs: Date.parse('2026-11-28T10:00:00Z'),
    lastDlssRepoCheck: '2026-11-28 10:00',
    newlyFoundDlssCount: 0,
    lastDlssUpdatedProfilesCount: null,

    // Clean install: never ship pre-seeded fake games by default on GitHub / desktop releases
    games: options?.includeDemoGames ? INITIAL_GAMES : [],
    dlssCatalog: INITIAL_DLSS_CATALOG,
    dependencies: INITIAL_DEPENDENCIES,
    scanFolders: INITIAL_SCAN_FOLDERS,
    lastScanAddedCount: null,
  };
}

export function appReducer(state: AppState, action: AppAction): AppState {
  switch (action.type) {
    case 'SET_NAV':
      return {
        ...state,
        activeNav: action.nav,
      };

    case 'OPEN_GAME_PAGE':
      return {
        ...state,
        activeNav: 'library',
        selectedGameId: action.gameId,
        activeGameTab: action.initialTab ?? state.activeGameTab,
      };

    case 'CLOSE_GAME_PAGE':
      return {
        ...state,
        selectedGameId: null,
      };

    case 'SET_GAME_TAB':
      return {
        ...state,
        activeGameTab: action.tab,
      };

    case 'SET_SETTINGS_CATEGORY':
      return {
        ...state,
        activeNav: 'settings',
        activeSettingsCategory: action.category,
      };

    case 'COMPLETE_ONBOARDING':
      return {
        ...state,
        onboardingCompleted: true,
      };

    case 'OPEN_ONBOARDING':
      return {
        ...state,
        onboardingCompleted: false,
      };

    case 'SET_LIBRARY_LAYOUT':
      return { ...state, libraryLayout: action.layout };

    case 'SET_LIBRARY_SEARCH':
      return { ...state, librarySearch: action.query };

    case 'SET_LIBRARY_LAUNCHER':
      return { ...state, libraryLauncherFilter: action.launcher };

    case 'SET_LIBRARY_API':
      return { ...state, libraryApiFilter: action.api };

    case 'SET_THEME':
      return { ...state, theme: action.theme };

    case 'SET_DARK_VARIANT':
      return { ...state, darkVariant: action.variant };

    case 'SET_AERO_EFFECT':
      return { ...state, aeroEffect: action.effect };

    case 'SET_DPI_MODE':
      return { ...state, dpiMode: action.dpiMode };

    case 'SET_VIEW_COMPLEXITY':
      return { ...state, viewComplexity: action.complexity };

    case 'SET_SELECTED_GPU':
      return {
        ...state,
        selectedGpuId: action.gpuId,
        detectedGpuAdapterName:
          action.detectedAdapterName ?? state.detectedGpuAdapterName,
      };

    case 'SET_GPU_PRESET_OPTIONAL':
      return { ...state, gpuPresetOptionalEnabled: action.enabled };

    case 'SET_DISTRIBUTION_MODE':
      return { ...state, distributionMode: action.mode };

    case 'SET_SHOW_DLSS_OVERLAY':
      return { ...state, showDlssOverlay: action.visible };

    case 'SET_SHOW_PERF_OVERLAY':
      return { ...state, showPerfOverlay: action.visible };

    case 'SET_WEEKLY_DLSS_AUTO_UPDATE':
      return { ...state, weeklyDlssAutoUpdate: action.enabled };

    case 'UPDATE_GAME_DRIVER_SETTING': {
      return {
        ...state,
        games: state.games.map((g) => {
          if (g.id !== action.gameId) return g;
          const nextOverrides = { ...g.driverOverrides };
          if (action.value === action.defaultVal) {
            delete nextOverrides[action.paramId];
          } else {
            nextOverrides[action.paramId] = action.value;
          }
          return {
            ...g,
            driverOverrides: nextOverrides,
            lastModified: action.timestamp,
          };
        }),
      };
    }

    case 'RESET_GAME_DRIVER_SETTINGS': {
      return {
        ...state,
        games: state.games.map((g) =>
          g.id === action.gameId
            ? { ...g, driverOverrides: {}, lastModified: action.timestamp }
            : g,
        ),
      };
    }

    case 'IMPORT_GAME_DRIVER_OVERRIDES': {
      return {
        ...state,
        games: state.games.map((g) =>
          g.id === action.gameId
            ? {
                ...g,
                driverOverrides: { ...g.driverOverrides, ...action.overrides },
                lastModified: action.timestamp,
              }
            : g,
        ),
      };
    }

    case 'UPDATE_GAME_DLSS5': {
      return {
        ...state,
        games: state.games.map((g) => {
          if (g.id !== action.gameId) return g;
          const nextDlss5 = { ...g.dlss5, ...action.patch };
          if (g.isMultiplayer && !nextDlss5.multiplayerOverrideUnlocked) {
            nextDlss5.enabled = false;
            nextDlss5.installed = false;
          }
          const hasRealDiskVerification =
            nextDlss5.installStatus === 'verified' ||
            nextDlss5.installStatus === 'external_detected';
          if (nextDlss5.installed && !hasRealDiskVerification && !action.patch.installedFiles) {
            nextDlss5.installedFiles = buildInstalledFilesManifest(
              nextDlss5.overrideStack,
              nextDlss5.selectedDlssSrVersion,
              nextDlss5.selectedDlssNeuralVersion,
            );
          }
          return {
            ...g,
            dlss5: nextDlss5,
            lastModified: action.timestamp,
          };
        }),
      };
    }

    case 'INSTALL_GAME_DLSS5': {
      return {
        ...state,
        games: state.games.map((g) => {
          if (g.id !== action.gameId) return g;
          if (g.isMultiplayer && !g.dlss5.multiplayerOverrideUnlocked) {
            return g;
          }
          // Verify all required stack dependencies are present
          const missing = getMissingStackDependencies(
            g.dlss5.overrideStack,
            state.dependencies,
          );
          if (missing.length > 0) {
            return g;
          }
          const files = buildInstalledFilesManifest(
            g.dlss5.overrideStack,
            g.dlss5.selectedDlssSrVersion,
            g.dlss5.selectedDlssNeuralVersion,
          );
          return {
            ...g,
            dlss5: {
              ...g.dlss5,
              installed: true,
              enabled: true,
              installedFiles: files,
              originalStateBackedUp: g.hasNativeDlss,
              restoredToOriginalAt: undefined,
              installStatus: 'verified',
              missingFiles: [],
              inGameHotkeys: [
                'Alt + C — Open DLSS 5 Live Tuning Menu',
                'Home — Open ReShade Overlay & Depth Buffer View',
                'Insert — Open OptiScaler Upscaler & Neural Menu',
              ],
            },
            lastModified: action.timestamp,
          };
        }),
      };
    }

    case 'UNINSTALL_GAME_DLSS5': {
      return {
        ...state,
        games: state.games.map((g) => {
          if (g.id !== action.gameId) return g;
          return {
            ...g,
            driverOverrides: action.resetDriverDrs ? {} : g.driverOverrides,
            dlss5: {
              ...uninstallAndRestoreOriginalDlss5(g.dlss5, action.timestamp),
              installStatus: 'not_installed',
              detectedStackLabel: undefined,
              missingFiles: [],
              inGameHotkeys: [],
            },
            lastModified: action.timestamp,
          };
        }),
      };
    }

    case 'APPLY_GPU_OPTIMAL_DLSS5': {
      const gpu =
        RTX_GPU_DATABASE.find((item) => item.id === state.selectedGpuId) ??
        RTX_GPU_DATABASE[1];

      return {
        ...state,
        games: state.games.map((g) => {
          if (g.id !== action.gameId) return g;
          const guidance = getApiStackGuidance(g.api, g.hasNativeDlss);
          const canEnable = !g.isMultiplayer || g.dlss5.multiplayerOverrideUnlocked;
          const nextStack = guidance.recommendedStacks[0];
          const canInstall =
            canEnable &&
            getMissingStackDependencies(nextStack, state.dependencies).length === 0;

          return {
            ...g,
            dlss5: {
              ...g.dlss5,
              enabled: canInstall ? true : g.dlss5.enabled,
              installed: canInstall ? true : g.dlss5.installed,
              overrideStack: nextStack,
              upscalerMode: state.gpuPresetOptionalEnabled
                ? gpu.recommendedUpscaler
                : g.dlss5.upscalerMode,
              neuralModelScale: state.gpuPresetOptionalEnabled
                ? gpu.recommendedNeuralScale
                : g.dlss5.neuralModelScale,
              nexus222FgMode: state.gpuPresetOptionalEnabled
                ? gpu.recommendedFgProfile
                : g.dlss5.nexus222FgMode,
              disableInGameMsaaConfirmed: true,
              installedFiles: canInstall
                ? buildInstalledFilesManifest(
                    nextStack,
                    g.dlss5.selectedDlssSrVersion,
                    g.dlss5.selectedDlssNeuralVersion,
                  )
                : g.dlss5.installedFiles,
              originalStateBackedUp: canInstall ? g.hasNativeDlss : g.dlss5.originalStateBackedUp,
            },
            driverOverrides: guidance.requiresDisableMsaa
              ? { ...g.driverOverrides, aa_mode_selector: 'off' }
              : g.driverOverrides,
            lastModified: action.timestamp,
          };
        }),
      };
    }

    case 'UPDATE_GAME_CUSTOMIZATION': {
      return {
        ...state,
        games: state.games.map((g) =>
          g.id === action.gameId
            ? {
                ...g,
                customArtworkUrl:
                  action.customArtworkUrl !== undefined
                    ? action.customArtworkUrl
                    : g.customArtworkUrl,
                steamAppId:
                  action.steamAppId !== undefined ? action.steamAppId : g.steamAppId,
                titleAccent:
                  action.titleAccent !== undefined ? action.titleAccent : g.titleAccent,
                lastModified: action.timestamp,
              }
            : g,
        ),
      };
    }

    case 'SYNC_ONLINE_PRESET': {
      const targetExeLower = action.preset.targetExecutable.toLowerCase();
      return {
        ...state,
        games: state.games.map((g) => {
          if (g.executable.toLowerCase() !== targetExeLower) return g;
          const nextDlss5 = action.preset.dlss5Patch
            ? { ...g.dlss5, ...action.preset.dlss5Patch }
            : g.dlss5;
          if (g.isMultiplayer && !nextDlss5.multiplayerOverrideUnlocked) {
            nextDlss5.enabled = false;
            nextDlss5.installed = false;
          }
          if (nextDlss5.installed) {
            nextDlss5.installedFiles = buildInstalledFilesManifest(
              nextDlss5.overrideStack,
              nextDlss5.selectedDlssSrVersion,
              nextDlss5.selectedDlssNeuralVersion,
            );
          }
          return {
            ...g,
            driverOverrides: { ...g.driverOverrides, ...action.preset.driverOverrides },
            dlss5: nextDlss5,
            lastModified: action.timestamp,
          };
        }),
      };
    }

    case 'TOGGLE_CACHE_DLSS_VERSION': {
      return {
        ...state,
        dlssCatalog: state.dlssCatalog.map((v) =>
          v.id === action.versionId ? { ...v, cachedLocally: action.cached } : v,
        ),
      };
    }

    case 'CHECK_ONLINE_DLSS_UPDATES': {
      const upstream = [
        ...(action.extraFetched ?? []),
        ...UPSTREAM_NEW_DLSS_RELEASES,
      ];
      const { merged, newlyDiscoveredCount } = mergeOnlineDlssCatalog(
        state.dlssCatalog,
        upstream,
      );
      return {
        ...state,
        dlssCatalog: merged,
        lastDlssRepoCheck: action.timestamp,
        lastDlssCheckEpochMs: action.epochMs,
        newlyFoundDlssCount: newlyDiscoveredCount,
      };
    }

    case 'UPDATE_DLSS_VERSIONS_NON_DESTRUCTIVE': {
      const result = updateGamesDlssVersionsNonDestructively(
        state.games,
        state.dlssCatalog,
        {
          targetGameId: action.targetGameId,
          timestamp: action.timestamp,
        },
      );
      return {
        ...state,
        dlssCatalog: result.updatedCatalog,
        games: result.updatedGames,
        newlyFoundDlssCount: action.targetGameId ? state.newlyFoundDlssCount : 0,
        lastDlssUpdatedProfilesCount: result.replacedCount,
      };
    }

    case 'SET_DEPENDENCY_INSTALLED': {
      return {
        ...state,
        dependencies: state.dependencies.map((dep) =>
          dep.id === action.dependencyId
            ? { ...dep, installed: action.installed }
            : dep,
        ),
      };
    }

    case 'INSTALL_ALL_DEPENDENCIES': {
      return {
        ...state,
        dependencies: state.dependencies.map((dep) => ({
          ...dep,
          installed: true,
        })),
      };
    }

    case 'SYNC_UPSTREAM_DEPENDENCIES': {
      return {
        ...state,
        dependencies: applyUpstreamGithubReleaseTags(
          state.dependencies,
          action.resolvedTagsByRepo,
          action.timestamp,
        ),
      };
    }

    case 'ADD_SCAN_FOLDER': {
      const normalized = action.path.trim().toLowerCase();
      if (state.scanFolders.some((f) => f.path.trim().toLowerCase() === normalized)) {
        return state;
      }
      const newEntry: ScanFolderEntry = {
        id: `scan_${Date.now()}`,
        launcher: action.launcher,
        path: action.path.trim(),
        enabled: true,
        detectedTitles: 0,
        existsOnDisk: true,
      };
      return {
        ...state,
        scanFolders: [...state.scanFolders, newEntry],
      };
    }

    case 'REMOVE_SCAN_FOLDER': {
      return {
        ...state,
        scanFolders: state.scanFolders.filter((f) => f.id !== action.folderId),
      };
    }

    case 'SET_SCAN_FOLDERS': {
      return {
        ...state,
        scanFolders: action.folders,
      };
    }

    case 'TOGGLE_SCAN_FOLDER': {
      return {
        ...state,
        scanFolders: state.scanFolders.map((f) =>
          f.id === action.folderId ? { ...f, enabled: !f.enabled } : f,
        ),
      };
    }

    case 'MERGE_SCANNED_GAMES': {
      // Preserve existing user DRS overrides, custom artwork, and DLSS 5 preferences for already-known games,
      // while refreshing real on-disk PE architecture and DLSS 5 verification state!
      const scannedByKey = new Map(
        action.scannedGames.map((g) => [
          `${g.installPath.toLowerCase()}::${g.executable.toLowerCase()}`,
          g,
        ]),
      );
      const seenKeys = new Set<string>();
      const nextGames: GameProfile[] = state.games.map((existing) => {
        const key = `${existing.installPath.toLowerCase()}::${existing.executable.toLowerCase()}`;
        seenKeys.add(key);
        const fresh = scannedByKey.get(key);
        if (!fresh) return existing;
        const nextInstalled = fresh.dlss5.installed;
        return {
          ...existing,
          exeArchitecture: fresh.exeArchitecture ?? existing.exeArchitecture,
          steamAppId: existing.steamAppId ?? fresh.steamAppId,
          dlss5: {
            ...existing.dlss5,
            installed: nextInstalled,
            enabled: nextInstalled ? existing.dlss5.enabled || true : false,
            installedFiles: fresh.dlss5.installedFiles,
            originalStateBackedUp: fresh.dlss5.originalStateBackedUp,
            installStatus: fresh.dlss5.installStatus,
            detectedStackLabel: fresh.dlss5.detectedStackLabel,
          },
        };
      });

      let addedCount = 0;
      for (const candidate of action.scannedGames) {
        const key = `${candidate.installPath.toLowerCase()}::${candidate.executable.toLowerCase()}`;
        if (!seenKeys.has(key)) {
          nextGames.push({ ...candidate, lastModified: action.timestamp });
          seenKeys.add(key);
          addedCount += 1;
        }
      }

      nextGames.sort((a, b) => a.title.localeCompare(b.title));

      return {
        ...state,
        games: nextGames,
        scanFolders: state.scanFolders.map((folder) =>
          action.folderCounts[folder.id] !== undefined
            ? { ...folder, detectedTitles: action.folderCounts[folder.id] }
            : folder,
        ),
        lastScanAddedCount: addedCount,
      };
    }

    case 'ADD_SINGLE_GAME': {
      const key = `${action.game.installPath.toLowerCase()}::${action.game.executable.toLowerCase()}`;
      const exists = state.games.some(
        (g) => `${g.installPath.toLowerCase()}::${g.executable.toLowerCase()}` === key,
      );
      if (exists) {
        return { ...state, lastScanAddedCount: 0 };
      }
      const nextGames = [action.game, ...state.games].sort((a, b) =>
        a.title.localeCompare(b.title),
      );
      return {
        ...state,
        games: nextGames,
        lastScanAddedCount: 1,
      };
    }

    case 'REMOVE_GAME': {
      return {
        ...state,
        games: state.games.filter((g) => g.id !== action.gameId),
        selectedGameId: state.selectedGameId === action.gameId ? null : state.selectedGameId,
      };
    }

    case 'LOAD_DEMO_LIBRARY': {
      const existingIds = new Set(state.games.map((g) => g.id));
      const toAdd = INITIAL_GAMES.filter((g) => !existingIds.has(g.id));
      return {
        ...state,
        games: [...state.games, ...toAdd],
        lastScanAddedCount: toAdd.length,
      };
    }

    case 'HYDRATE_PERSISTED_STATE': {
      return {
        ...state,
        ...action.payload,
      };
    }

    case 'APPLY_DISK_CACHE_INVENTORY': {
      const dlssSet = new Set(action.cachedDlssVersions.map((s) => s.toLowerCase()));
      const depSet = new Set(action.cachedDependencyIds.map((s) => s.toLowerCase()));
      return {
        ...state,
        dlssCatalog: state.dlssCatalog.map((item) => {
          const match =
            dlssSet.has(item.id.toLowerCase()) ||
            dlssSet.has(item.version.replace(/\./g, '_').toLowerCase());
          return { ...item, cachedLocally: match };
        }),
        dependencies: state.dependencies.map((dep) => ({
          ...dep,
          installed: depSet.has(dep.id.toLowerCase()),
        })),
      };
    }

    case 'SET_GAME_DLSS5_DISK_STATE': {
      return {
        ...state,
        games: state.games.map((g) =>
          g.id === action.gameId
            ? {
                ...g,
                exeArchitecture: action.exeArchitecture ?? g.exeArchitecture,
                dlss5: {
                  ...g.dlss5,
                  installed: action.installed,
                  enabled: action.installed,
                  installedFiles: action.installedFiles,
                  originalStateBackedUp: action.originalStateBackedUp,
                  restoredToOriginalAt: action.restoredToOriginalAt,
                  installStatus:
                    action.installStatus ??
                    (action.installed ? 'verified' : 'not_installed'),
                  detectedStackLabel: action.detectedStackLabel,
                  missingFiles: action.missingFiles ?? [],
                  inGameHotkeys: action.inGameHotkeys ?? g.dlss5.inGameHotkeys,
                },
                lastModified: action.timestamp,
              }
            : g,
        ),
      };
    }

    case 'RUN_GAME_SCANNER': {
      const existingExes = new Set(state.games.map((g) => g.executable.toLowerCase()));
      const enabledLaunchers = new Set(
        state.scanFolders.filter((f) => f.enabled).map((f) => f.launcher),
      );
      const hasCustomFolder = state.scanFolders.some(
        (f) => f.enabled && f.launcher === 'Custom',
      );

      const newlyDiscovered = DISCOVERABLE_SCAN_GAMES.filter((candidate) => {
        if (existingExes.has(candidate.executable.toLowerCase())) return false;
        return enabledLaunchers.has(candidate.launcher) || hasCustomFolder;
      }).map((g) => ({ ...g, lastModified: action.timestamp }));

      return {
        ...state,
        games: [...newlyDiscovered, ...state.games],
        lastScanAddedCount: newlyDiscovered.length,
      };
    }

    default:
      return state;
  }
}
