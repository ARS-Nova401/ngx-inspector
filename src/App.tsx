/**
 * @license
 * SPDX-License-Identifier: Apache-2.0
 */

import React, { useEffect, useMemo, useReducer, useRef, useState } from 'react';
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

const STORAGE_KEY = 'ngx_inspector_state_v2';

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

export default function App() {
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
          games:
            Array.isArray(parsed.games) && parsed.games.length > 0
              ? parsed.games
              : defaults.games,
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
  const weeklyCheckRanRef = useRef(false);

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
  }, [state.weeklyDlssAutoUpdate, state.lastDlssCheckEpochMs]);

  const dpi = useMemo(
    () => computeAutoAndEffectiveDpi(state.dpiMode, displayEnv),
    [state.dpiMode, displayEnv],
  );

  // Sync Light / Customizable Dark Mode, Windows Aero blur, and High-DPI root font size on <html>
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
  }, [state.theme, state.darkVariant, state.aeroEffect, dpi.rootFontSizePx]);

  // Persist user configuration locally (Portable JSON storage style)
  useEffect(() => {
    try {
      window.localStorage.setItem(
        STORAGE_KEY,
        JSON.stringify({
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
        }),
      );
    } catch {
      // Ignore storage quota errors
    }
  }, [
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

  const telemetrySamples = useGpuTelemetry(
    activeGpu,
    activeNeuralCount,
    telemetryPolling,
  );

  const selectedGame = state.selectedGameId
    ? state.games.find((g) => g.id === state.selectedGameId) ?? null
    : null;

  return (
    <div className="min-h-screen flex flex-col aero-mica-bg text-slate-900 dark:text-slate-100 transition-colors">
      <TopBar
        activeNav={state.activeNav}
        onSelectNav={(nav) => {
          if (nav === 'library') {
            dispatch({ type: 'CLOSE_GAME_PAGE' });
          }
          dispatch({ type: 'SET_NAV', nav });
        }}
        onScanGames={() => {
          dispatch({ type: 'SET_NAV', nav: 'library' });
          dispatch({ type: 'CLOSE_GAME_PAGE' });
          dispatch({ type: 'RUN_GAME_SCANNER', timestamp: formatNow() });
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
            onSetLayout={(layout) => dispatch({ type: 'SET_LIBRARY_LAYOUT', layout })}
            onSetSearch={(query) => dispatch({ type: 'SET_LIBRARY_SEARCH', query })}
            onSetLauncher={(launcher) =>
              dispatch({ type: 'SET_LIBRARY_LAUNCHER', launcher })
            }
            onSetApi={(api) => dispatch({ type: 'SET_LIBRARY_API', api })}
            onOpenGame={(gameId, initialTab) =>
              dispatch({ type: 'OPEN_GAME_PAGE', gameId, initialTab })
            }
            onOpenScannerSettings={() =>
              dispatch({ type: 'SET_SETTINGS_CATEGORY', category: 'scanner' })
            }
            onScanNow={() =>
              dispatch({ type: 'RUN_GAME_SCANNER', timestamp: formatNow() })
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
            onBackToLibrary={() => dispatch({ type: 'CLOSE_GAME_PAGE' })}
            onSwitchGame={(gameId) => dispatch({ type: 'OPEN_GAME_PAGE', gameId })}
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
            onUpdateDlss5={(patch) =>
              dispatch({
                type: 'UPDATE_GAME_DLSS5',
                gameId: selectedGame.id,
                patch,
                timestamp: formatNow(),
              })
            }
            onInstallDlss5={() =>
              dispatch({
                type: 'INSTALL_GAME_DLSS5',
                gameId: selectedGame.id,
                timestamp: formatNow(),
              })
            }
            onUninstallDlss5={(resetDriverDrs) =>
              dispatch({
                type: 'UNINSTALL_GAME_DLSS5',
                gameId: selectedGame.id,
                resetDriverDrs,
                timestamp: formatNow(),
              })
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
            onInstallAllDependencies={() =>
              dispatch({ type: 'INSTALL_ALL_DEPENDENCIES' })
            }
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
            onSelectCategory={(category) =>
              dispatch({ type: 'SET_SETTINGS_CATEGORY', category })
            }
            onToggleCacheDlss={(versionId, cached) =>
              dispatch({ type: 'TOGGLE_CACHE_DLSS_VERSION', versionId, cached })
            }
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
            onToggleScanFolder={(folderId) =>
              dispatch({ type: 'TOGGLE_SCAN_FOLDER', folderId })
            }
            onRunScanner={() =>
              dispatch({ type: 'RUN_GAME_SCANNER', timestamp: formatNow() })
            }
            onSetSelectedGpu={(gpuId) =>
              dispatch({ type: 'SET_SELECTED_GPU', gpuId })
            }
            onAutoDetectGpu={() => {
              const detected = probeBrowserGpuAdapter();
              dispatch({
                type: 'SET_SELECTED_GPU',
                gpuId: detected.gpuId,
                detectedAdapterName: detected.detectedAdapterName,
              });
            }}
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
          onCompleteOrSkip={() => dispatch({ type: 'COMPLETE_ONBOARDING' })}
        />
      )}
    </div>
  );
}
