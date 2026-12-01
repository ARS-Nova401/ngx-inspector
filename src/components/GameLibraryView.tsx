import React, { useState } from 'react';
import {
  FolderPlus,
  LayoutGrid,
  List,
  Search,
  ShieldAlert,
  SlidersHorizontal,
  TableProperties,
} from 'lucide-react';
import type {
  GameDetailTab,
  GameProfile,
  GraphicsApi,
  LauncherName,
  LibraryLayoutMode,
  RtxGpuSpec,
} from '../types/domain';
import { getApiStackGuidance, DLSS5_MOD_STACKS } from '../utils/dlss5Engine';
import type { ComputedDpiLayout } from '../utils/dpiAndNip';
import { GameArtwork } from './GameArtwork';

interface GameLibraryViewProps {
  games: GameProfile[];
  layout: LibraryLayoutMode;
  searchQuery: string;
  launcherFilter: LauncherName | 'All';
  apiFilter: GraphicsApi | 'All';
  activeGpu: RtxGpuSpec;
  dpi: ComputedDpiLayout;
  lastScanAddedCount: number | null;
  onSetLayout: (layout: LibraryLayoutMode) => void;
  onSetSearch: (q: string) => void;
  onSetLauncher: (launcher: LauncherName | 'All') => void;
  onSetApi: (api: GraphicsApi | 'All') => void;
  onOpenGame: (gameId: string, initialTab?: GameDetailTab) => void;
  onOpenScannerSettings: () => void;
  onScanNow: () => void;
}

const LAUNCHERS: (LauncherName | 'All')[] = [
  'All',
  'Steam',
  'Epic Games',
  'Xbox',
  'Battle.net',
  'GOG',
];

const APIS: (GraphicsApi | 'All')[] = ['All', 'DX12', 'DX11', 'Vulkan', 'DX9_10'];

export const GameLibraryView: React.FC<GameLibraryViewProps> = ({
  games,
  layout,
  searchQuery,
  launcherFilter,
  apiFilter,
  activeGpu,
  dpi,
  lastScanAddedCount,
  onSetLayout,
  onSetSearch,
  onSetLauncher,
  onSetApi,
  onOpenGame,
  onOpenScannerSettings,
  onScanNow,
}) => {
  const [dlss5ActiveOnly, setDlss5ActiveOnly] = useState(false);

  const q = searchQuery.trim().toLowerCase();
  const filteredGames = games.filter((g) => {
    if (launcherFilter !== 'All' && g.launcher !== launcherFilter) return false;
    if (apiFilter !== 'All' && g.api !== apiFilter) return false;
    if (dlss5ActiveOnly && !(g.dlss5.enabled && g.dlss5.installed)) return false;
    if (q) {
      const hay = `${g.title} ${g.executable} ${g.launcher} ${g.api} ${g.genre} ${g.steamAppId ?? ''}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });

  return (
    <div
      className="max-w-[1440px] mx-auto w-full space-y-5"
      style={{ padding: `${dpi.containerPaddingPx}px` }}
    >
      {/* Library Header & View Switcher (Grid, List, Detailed) */}
      <div className="flex flex-col lg:flex-row lg:items-end justify-between gap-4 pb-4 border-b border-slate-200 dark:border-slate-800">
        <div className="space-y-1">
          <h1 className="font-display text-2xl sm:text-3xl font-bold text-slate-900 dark:text-slate-100">
            Installed Games &amp; Applications
          </h1>
          <div className="flex flex-wrap items-center gap-2 text-xs text-slate-500 dark:text-slate-400 tabular-nums">
            <span>{games.length} Detected Executables</span>
            <span aria-hidden="true">·</span>
            <span>Active GPU: {activeGpu.name}</span>
            <span aria-hidden="true">·</span>
            <span>
              DPI {dpi.effectiveScalePercent}% ({dpi.mode === 'auto' ? 'Auto' : 'Manual'})
            </span>
            {lastScanAddedCount !== null && (
              <>
                <span aria-hidden="true">·</span>
                <span className="font-semibold text-lime-700 dark:text-lime-400">
                  {lastScanAddedCount > 0
                    ? `+${lastScanAddedCount} new games added from scan`
                    : 'All launcher folders up to date'}
                </span>
              </>
            )}
          </div>
        </div>

        {/* Layout Switcher: Grid View | List View | Detailed Layout + Custom Directory Button */}
        <div className="flex flex-wrap items-center gap-2.5 shrink-0">
          <div
            role="group"
            aria-label="Library display mode"
            className="inline-flex items-center p-1 rounded-lg bg-slate-100 dark:bg-slate-900 border border-slate-200 dark:border-slate-800"
          >
            <button
              type="button"
              onClick={() => onSetLayout('grid')}
              aria-pressed={layout === 'grid'}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[36px] text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 ${
                layout === 'grid'
                  ? 'bg-white dark:bg-slate-800 text-slate-900 dark:text-white font-semibold shadow-xs'
                  : 'text-slate-600 dark:text-slate-400 hover:text-slate-900 dark:hover:text-slate-200'
              }`}
            >
              <LayoutGrid className="w-3.5 h-3.5" aria-hidden="true" />
              <span>Grid</span>
            </button>
            <button
              type="button"
              onClick={() => onSetLayout('list')}
              aria-pressed={layout === 'list'}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[36px] text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 ${
                layout === 'list'
                  ? 'bg-white dark:bg-slate-800 text-slate-900 dark:text-white font-semibold shadow-xs'
                  : 'text-slate-600 dark:text-slate-400 hover:text-slate-900 dark:hover:text-slate-200'
              }`}
            >
              <List className="w-3.5 h-3.5" aria-hidden="true" />
              <span>List</span>
            </button>
            <button
              type="button"
              onClick={() => onSetLayout('detailed')}
              aria-pressed={layout === 'detailed'}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[36px] text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 ${
                layout === 'detailed'
                  ? 'bg-white dark:bg-slate-800 text-slate-900 dark:text-white font-semibold shadow-xs'
                  : 'text-slate-600 dark:text-slate-400 hover:text-slate-900 dark:hover:text-slate-200'
              }`}
            >
              <TableProperties className="w-3.5 h-3.5" aria-hidden="true" />
              <span>Detailed</span>
            </button>
          </div>

          <button
            type="button"
            onClick={onOpenScannerSettings}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[40px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors whitespace-nowrap shrink-0"
          >
            <FolderPlus className="w-3.5 h-3.5" aria-hidden="true" />
            <span>Scan Directories</span>
          </button>
        </div>
      </div>

      {/* Search & Launcher / API Filters */}
      <div className="space-y-3">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div className="relative w-full sm:max-w-md flex-1">
            <label htmlFor="library-search" className="sr-only">
              Search games, executables, or Steam AppID
            </label>
            <Search
              className="w-4 h-4 text-slate-400 dark:text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none"
              aria-hidden="true"
            />
            <input
              id="library-search"
              type="search"
              value={searchQuery}
              onChange={(e) => onSetSearch(e.target.value)}
              placeholder="Search title, .exe, launcher, or Steam AppID..."
              className="w-full pl-9 pr-3 py-2 min-h-[40px] text-xs rounded-lg bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 placeholder:text-slate-400 dark:placeholder:text-slate-500 border border-slate-200 dark:border-slate-800 focus:outline-none focus:ring-2 focus:ring-lime-600/50"
            />
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <label htmlFor="api-filter-select" className="sr-only">
              Filter by Graphics API
            </label>
            <select
              id="api-filter-select"
              value={apiFilter}
              onChange={(e) => onSetApi(e.target.value as GraphicsApi | 'All')}
              className="px-3 py-2 min-h-[40px] text-xs rounded-lg bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 border border-slate-200 dark:border-slate-800"
            >
              {APIS.map((api) => (
                <option key={api} value={api}>
                  {api === 'All' ? 'All Graphics APIs' : api === 'DX9_10' ? 'Legacy DX9 / DX10' : api}
                </option>
              ))}
            </select>

            <button
              type="button"
              onClick={() => setDlss5ActiveOnly((v) => !v)}
              aria-pressed={dlss5ActiveOnly}
              className={`px-3 py-2 min-h-[40px] text-xs font-medium rounded-lg border transition-colors whitespace-nowrap shrink-0 ${
                dlss5ActiveOnly
                  ? 'bg-lime-50 dark:bg-lime-950/40 border-lime-600/50 text-lime-800 dark:text-lime-300 font-semibold'
                  : 'bg-white dark:bg-slate-900 border-slate-200 dark:border-slate-800 text-slate-700 dark:text-slate-300 hover:bg-slate-50 dark:hover:bg-slate-800'
              }`}
            >
              DLSS 5 Active Only
            </button>
          </div>
        </div>

        {/* Launcher Filter Strip */}
        <div className="flex flex-wrap items-center gap-1.5" role="tablist" aria-label="Game launchers">
          {LAUNCHERS.map((launcher) => {
            const active = launcherFilter === launcher;
            return (
              <button
                key={launcher}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => onSetLauncher(launcher)}
                className={`px-3 py-1.5 min-h-[36px] text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 ${
                  active
                    ? 'bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-950 font-semibold'
                    : 'bg-slate-100 dark:bg-slate-900 text-slate-600 dark:text-slate-400 hover:bg-slate-200/80 dark:hover:bg-slate-800'
                }`}
              >
                {launcher === 'All' ? 'All Launchers' : launcher}
              </button>
            );
          })}
        </div>
      </div>

      {/* Empty State */}
      {filteredGames.length === 0 ? (
        <div className="py-16 px-6 rounded-xl border border-slate-200 dark:border-slate-800 aero-glass text-center space-y-3">
          <p className="text-sm font-semibold text-slate-900 dark:text-slate-100">
            No games match your active filter criteria.
          </p>
          <p className="text-xs text-slate-500 dark:text-slate-400 max-w-md mx-auto">
            Try clearing your filters, running an automatic launcher scan, or adding a custom
            installation directory if your game is installed in a non-standard folder.
          </p>
          <div className="flex flex-wrap items-center justify-center gap-3 pt-2">
            <button
              type="button"
              onClick={() => {
                onSetSearch('');
                onSetLauncher('All');
                onSetApi('All');
                setDlss5ActiveOnly(false);
              }}
              className="px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-700 text-slate-800 dark:text-slate-200"
            >
              Reset Filters
            </button>
            <button
              type="button"
              onClick={onScanNow}
              className="px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 dark:bg-lime-600 text-white dark:text-slate-950"
            >
              Run Auto-Scan Now
            </button>
          </div>
        </div>
      ) : layout === 'grid' ? (
        /* 1. GRID VIEW */
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-5">
          {filteredGames.map((game) => {
            const overrideCount = Object.keys(game.driverOverrides).length;
            const stackName = DLSS5_MOD_STACKS[game.dlss5.overrideStack].shortName;
            return (
              <article
                key={game.id}
                className="group rounded-xl border border-slate-200 dark:border-slate-800 aero-glass overflow-hidden flex flex-col justify-between transition-colors hover:border-slate-300 dark:hover:border-slate-700"
              >
                <div>
                  <button
                    type="button"
                    onClick={() => onOpenGame(game.id, 'inspector')}
                    className="w-full text-left focus-visible:outline-2 focus-visible:outline-lime-600 cursor-pointer"
                  >
                    <GameArtwork game={game} className="aspect-[460/215] w-full" />
                    <div className="p-4 space-y-1.5">
                      <h2 className="font-display text-base font-bold text-slate-900 dark:text-slate-100 truncate">
                        {game.title}
                      </h2>
                      {/* Clean unboxed metadata */}
                      <div className="flex flex-wrap items-center gap-1.5 text-xs text-slate-500 dark:text-slate-400 tabular-nums">
                        <span>{game.launcher}</span>
                        <span aria-hidden="true">·</span>
                        <span>{game.api === 'DX9_10' ? 'DX9/10' : game.api}</span>
                        <span aria-hidden="true">·</span>
                        <span>{overrideCount} DRS</span>
                      </div>
                      <div className="text-xs text-slate-600 dark:text-slate-400 truncate">
                        {game.isMultiplayer ? (
                          <span className="inline-flex items-center gap-1 text-amber-700 dark:text-amber-400 font-medium">
                            <ShieldAlert className="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
                            <span>Multiplayer ({game.antiCheatName ?? 'Anti-Cheat'})</span>
                          </span>
                        ) : game.dlss5.enabled && game.dlss5.installed ? (
                          <span className="text-lime-700 dark:text-lime-400 font-medium">
                            DLSS 5 Neural Active · {stackName}
                          </span>
                        ) : (
                          <span>Original State · DLSS v{game.dlss5.selectedDlssSrVersion}</span>
                        )}
                      </div>
                    </div>
                  </button>
                </div>

                <div className="px-4 py-3 border-t border-slate-200/80 dark:border-slate-800/80 flex items-center justify-between gap-2">
                  <button
                    type="button"
                    onClick={() => onOpenGame(game.id, 'inspector')}
                    className="inline-flex items-center gap-1.5 text-xs font-semibold text-slate-800 dark:text-slate-200 hover:text-lime-700 dark:hover:text-lime-400 min-h-[36px] cursor-pointer"
                  >
                    <SlidersHorizontal className="w-3.5 h-3.5" aria-hidden="true" />
                    <span>Inspector</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => onOpenGame(game.id, 'dlss5')}
                    className="text-xs font-semibold text-lime-700 dark:text-lime-400 hover:underline min-h-[36px] cursor-pointer"
                  >
                    DLSS 5 Studio →
                  </button>
                </div>
              </article>
            );
          })}
        </div>
      ) : layout === 'list' ? (
        /* 2. COMPACT LIST VIEW */
        <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass overflow-hidden divide-y divide-slate-200/80 dark:divide-slate-800">
          {filteredGames.map((game) => {
            const overrideCount = Object.keys(game.driverOverrides).length;
            return (
              <div
                key={game.id}
                className="px-4 py-3 flex flex-col sm:flex-row sm:items-center justify-between gap-4 hover:bg-slate-100/60 dark:hover:bg-slate-800/40 transition-colors"
              >
                <div className="flex items-center gap-3.5 min-w-0">
                  <GameArtwork
                    game={game}
                    className="w-24 h-12 rounded-md shrink-0 border border-slate-200/60 dark:border-slate-800"
                  />
                  <div className="min-w-0">
                    <button
                      type="button"
                      onClick={() => onOpenGame(game.id, 'inspector')}
                      className="font-display text-sm font-bold text-slate-900 dark:text-slate-100 hover:text-lime-700 dark:hover:text-lime-400 truncate block text-left cursor-pointer"
                    >
                      {game.title}
                    </button>
                    <div className="flex flex-wrap items-center gap-1.5 text-xs text-slate-500 dark:text-slate-400 tabular-nums mt-0.5">
                      <span className="font-mono">{game.executable}</span>
                      <span aria-hidden="true">·</span>
                      <span>{game.launcher}</span>
                      <span aria-hidden="true">·</span>
                      <span>{game.api === 'DX9_10' ? 'DX9/10' : game.api}</span>
                      <span aria-hidden="true">·</span>
                      <span>{overrideCount} overrides</span>
                    </div>
                  </div>
                </div>

                <div className="flex items-center gap-2 shrink-0">
                  <button
                    type="button"
                    onClick={() => onOpenGame(game.id, 'inspector')}
                    className="px-3 py-1.5 min-h-[38px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-50 dark:hover:bg-slate-800 cursor-pointer"
                  >
                    Driver Profile
                  </button>
                  <button
                    type="button"
                    onClick={() => onOpenGame(game.id, 'dlss5')}
                    className="px-3 py-1.5 min-h-[38px] text-xs font-semibold rounded-lg bg-lime-700 dark:bg-lime-600 text-white dark:text-slate-950 hover:bg-lime-800 dark:hover:bg-lime-500 cursor-pointer"
                  >
                    DLSS 5 Override
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      ) : (
        /* 3. DETAILED INFORMATION LAYOUT */
        <div className="space-y-4">
          {filteredGames.map((game) => {
            const guidance = getApiStackGuidance(game.api, game.hasNativeDlss);
            const overrideCount = Object.keys(game.driverOverrides).length;
            return (
              <article
                key={game.id}
                className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-4 sm:p-5 grid grid-cols-1 lg:grid-cols-12 gap-5 items-center"
              >
                <div className="lg:col-span-3">
                  <GameArtwork
                    game={game}
                    className="aspect-[460/215] w-full rounded-lg border border-slate-200/70 dark:border-slate-800"
                  />
                </div>

                <div className="lg:col-span-6 space-y-2 min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <h2 className="font-display text-lg font-bold text-slate-900 dark:text-slate-100">
                      {game.title}
                    </h2>
                    {game.isMultiplayer && (
                      <span className="inline-flex items-center gap-1 text-xs font-medium text-amber-700 dark:text-amber-400">
                        · <ShieldAlert className="w-3.5 h-3.5" aria-hidden="true" />
                        {game.antiCheatName ?? 'Online Anti-Cheat'}
                      </span>
                    )}
                  </div>

                  <div className="flex flex-wrap items-center gap-2 text-xs text-slate-500 dark:text-slate-400 tabular-nums">
                    <span className="font-mono">{game.executable}</span>
                    <span aria-hidden="true">·</span>
                    <span>{game.launcher}</span>
                    <span aria-hidden="true">·</span>
                    <span>{guidance.gameTypeLabel}</span>
                    <span aria-hidden="true">·</span>
                    <span>DLSS DLL v{game.dlss5.selectedDlssSrVersion}</span>
                  </div>

                  <p className="text-xs text-slate-600 dark:text-slate-400 font-mono truncate">
                    {game.installPath}
                  </p>

                  <p className="text-xs text-slate-600 dark:text-slate-300 leading-relaxed">
                    <span className="font-semibold">DLSS 5 Approach:</span>{' '}
                    {guidance.howItWorksAndCaveats}
                  </p>
                </div>

                <div className="lg:col-span-3 flex flex-col sm:flex-row lg:flex-col items-stretch gap-2">
                  <button
                    type="button"
                    onClick={() => onOpenGame(game.id, 'inspector')}
                    className="px-4 py-2.5 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer tabular-nums"
                  >
                    Open Inspector ({overrideCount} DRS)
                  </button>
                  <button
                    type="button"
                    onClick={() => onOpenGame(game.id, 'dlss5')}
                    className="px-4 py-2.5 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 dark:bg-lime-600 text-white dark:text-slate-950 hover:bg-lime-800 dark:hover:bg-lime-500 cursor-pointer"
                  >
                    Configure DLSS 5 Neural
                  </button>
                </div>
              </article>
            );
          })}
        </div>
      )}
    </div>
  );
};
