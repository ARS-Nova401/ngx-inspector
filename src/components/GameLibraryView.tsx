import React from 'react';
import {
  AlertTriangle,
  ArrowUpDown,
  FilePlus2,
  FolderOpen,
  FolderPlus,
  LayoutGrid,
  List,
  Play,
  RefreshCw,
  RotateCcw,
  Search,
  ShieldAlert,
  ShieldCheck,
  SlidersHorizontal,
  TableProperties,
  Trash2,
  X,
} from 'lucide-react';
import type {
  GameDetailTab,
  GameProfile,
  GraphicsApi,
  GridDensity,
  LauncherName,
  LibraryLayoutMode,
  LibrarySortBy,
  RtxGpuSpec,
  WorkspaceWidth,
} from '../types/domain';
import {
  deriveThreePartGameStatus,
  filterAndSortLibraryGames,
} from '../utils/diagnosticsAndStatus';
import { getApiStackGuidance, DLSS5_MOD_STACKS } from '../utils/dlss5Engine';
import { type ComputedDpiLayout, getWorkspaceWidthClass } from '../utils/dpiAndNip';
import { GameArtwork } from './GameArtwork';

interface GameLibraryViewProps {
  games: GameProfile[];
  lastRemovedGame?: GameProfile | null;
  layout: LibraryLayoutMode;
  gridDensity: GridDensity;
  workspaceWidth: WorkspaceWidth;
  searchQuery: string;
  launcherFilter: LauncherName | 'All';
  apiFilter: GraphicsApi | 'All';
  dlss5Filter: boolean;
  sortBy: LibrarySortBy;
  activeGpu: RtxGpuSpec;
  effectiveVramGb: number;
  detectedAdapterName?: string;
  dpi: ComputedDpiLayout;
  lastScanAddedCount: number | null;
  isDesktop: boolean;
  isScanning: boolean;
  scanStatusNote: string | null;
  launchStatusNote?: string | null;
  onSetLayout: (layout: LibraryLayoutMode) => void;
  onSetGridDensity: (density: GridDensity) => void;
  onSetWorkspaceWidth: (width: WorkspaceWidth) => void;
  onSetSearch: (q: string) => void;
  onSetLauncher: (launcher: LauncherName | 'All') => void;
  onSetApi: (api: GraphicsApi | 'All') => void;
  onSetDlss5Filter: (enabled: boolean) => void;
  onSetSortBy: (sort: LibrarySortBy) => void;
  onOpenGame: (gameId: string, initialTab?: GameDetailTab) => void;
  onLaunchGame: (game: GameProfile) => void;
  onRemoveGame: (gameId: string) => void;
  onRestoreRemovedGame?: () => void;
  onDismissRemovedGame?: () => void;
  onOpenScannerSettings: () => void;
  onScanNow: () => void;
  onBrowseFolder: () => void;
  onAddGameExe: () => void;
  onLoadDemoLibrary?: () => void;
  matchingProfileExes?: Set<string>;
  onOpenProfileHubForExe?: (exe: string) => void;
}

const LAUNCHERS: (LauncherName | 'All')[] = [
  'All',
  'Steam',
  'Epic Games',
  'Xbox',
  'Battle.net',
  'GOG',
  'EA App',
  'Ubisoft Connect',
  'Rockstar Games',
  'Custom',
];

const APIS: (GraphicsApi | 'All')[] = ['All', 'DX12', 'DX11', 'Vulkan', 'DX9_10'];

function extractDriveLabel(installPath: string): string | null {
  const trimmed = installPath.trim();
  const driveMatch = trimmed.match(/^([A-Za-z]:)[\\/]/);
  if (driveMatch) {
    return `${driveMatch[1].toUpperCase()}\\`;
  }
  if (trimmed.startsWith('\\\\')) {
    return 'NAS';
  }
  return null;
}

export const GameLibraryView: React.FC<GameLibraryViewProps> = ({
  games,
  lastRemovedGame = null,
  layout,
  gridDensity,
  workspaceWidth,
  searchQuery,
  launcherFilter,
  apiFilter,
  dlss5Filter,
  sortBy,
  activeGpu,
  effectiveVramGb,
  detectedAdapterName,
  dpi,
  lastScanAddedCount,
  isDesktop,
  isScanning,
  scanStatusNote,
  launchStatusNote,
  onSetLayout,
  onSetGridDensity,
  onSetWorkspaceWidth,
  onSetSearch,
  onSetLauncher,
  onSetApi,
  onSetDlss5Filter,
  onSetSortBy,
  onOpenGame,
  onLaunchGame,
  onRemoveGame,
  onRestoreRemovedGame,
  onDismissRemovedGame,
  onOpenScannerSettings,
  onScanNow,
  onBrowseFolder,
  onAddGameExe,
  onLoadDemoLibrary,
  matchingProfileExes,
  onOpenProfileHubForExe,
}) => {
  const filteredGames = filterAndSortLibraryGames(games, {
    searchQuery,
    launcherFilter,
    apiFilter,
    dlss5ActiveOnly: dlss5Filter,
    sortBy,
  });

  const gpuDisplayLabel =
    detectedAdapterName && !detectedAdapterName.startsWith('Auto-Matched')
      ? `${detectedAdapterName} (${effectiveVramGb} GB)`
      : `${activeGpu.name} (${effectiveVramGb} GB)`;

  const gridColumnsClass =
    gridDensity === 'dense'
      ? 'grid-cols-[repeat(auto-fill,minmax(min(100%,205px),1fr))] gap-3'
      : gridDensity === 'compact'
        ? 'grid-cols-[repeat(auto-fill,minmax(min(100%,248px),1fr))] gap-4'
        : 'grid-cols-[repeat(auto-fill,minmax(min(100%,292px),1fr))] gap-5';

  return (
    <div
      className={`${getWorkspaceWidthClass(workspaceWidth)} mx-auto w-full space-y-5`}
      style={{ padding: `${dpi.containerPaddingPx}px` }}
    >
      {/* Undo Banner for recently removed game */}
      {lastRemovedGame && onRestoreRemovedGame && (
        <div
          role="status"
          data-testid="removed-game-undo-banner"
          className="px-4 py-2.5 rounded-xl border border-amber-500/45 bg-amber-50/85 dark:bg-amber-950/35 flex flex-wrap items-center justify-between gap-3 text-xs text-amber-950 dark:text-amber-100"
        >
          <div className="min-w-0">
            Removed <strong className="font-semibold">{lastRemovedGame.title}</strong> ({lastRemovedGame.executable}) from library.
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <button
              type="button"
              onClick={onRestoreRemovedGame}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[32px] text-xs font-semibold rounded-lg bg-amber-700 hover:bg-amber-800 dark:bg-amber-600 dark:hover:bg-amber-500 text-white dark:text-slate-950 cursor-pointer"
            >
              <RotateCcw className="w-3.5 h-3.5" aria-hidden="true" />
              <span>Undo Remove</span>
            </button>
            {onDismissRemovedGame && (
              <button
                type="button"
                onClick={onDismissRemovedGame}
                aria-label="Dismiss undo notification"
                className="p-1.5 rounded-md text-amber-800 dark:text-amber-200 hover:bg-amber-200/50 dark:hover:bg-amber-900/50 cursor-pointer"
              >
                <X className="w-3.5 h-3.5" aria-hidden="true" />
              </button>
            )}
          </div>
        </div>
      )}

      {/* Library Header & View Switcher (Grid, List, Detailed + Density & Width) */}
      <div className="flex flex-col xl:flex-row xl:items-end justify-between gap-4 pb-4 border-b border-slate-200 dark:border-slate-800">
        <div className="space-y-1 min-w-0">
          <h1 className="font-display text-2xl sm:text-3xl font-bold text-slate-900 dark:text-slate-100">
            Installed Games &amp; Applications
          </h1>
          <div className="flex flex-wrap items-center gap-2 text-xs text-slate-500 dark:text-slate-400 tabular-nums">
            <span>{games.length} Detected Executables</span>
            <span aria-hidden="true">·</span>
            <span>Active GPU: {gpuDisplayLabel}</span>
            <span aria-hidden="true">·</span>
            <span>
              DPI {dpi.effectiveScalePercent}% ({dpi.mode === 'auto' ? 'Auto' : 'Manual'})
            </span>
            {launchStatusNote ? (
              <>
                <span aria-hidden="true">·</span>
                <span className="font-semibold text-lime-700 dark:text-lime-400">
                  {launchStatusNote}
                </span>
              </>
            ) : scanStatusNote ? (
              <>
                <span aria-hidden="true">·</span>
                <span className="font-semibold text-lime-700 dark:text-lime-400">
                  {scanStatusNote}
                </span>
              </>
            ) : lastScanAddedCount !== null ? (
              <>
                <span aria-hidden="true">·</span>
                <span className="font-semibold text-lime-700 dark:text-lime-400">
                  {lastScanAddedCount > 0
                    ? `+${lastScanAddedCount} new games added from scan`
                    : 'All launcher folders up to date'}
                </span>
              </>
            ) : null}
          </div>
        </div>

        {/* Layout, Density, Width & Quick Add Actions */}
        <div className="flex flex-wrap items-center gap-2">
          <div
            role="group"
            aria-label="Library display mode"
            className="inline-flex items-center p-1 rounded-lg bg-slate-100 dark:bg-slate-900 border border-slate-200 dark:border-slate-800"
          >
            <button
              type="button"
              onClick={() => onSetLayout('grid')}
              aria-pressed={layout === 'grid'}
              className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 min-h-[34px] text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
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
              className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 min-h-[34px] text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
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
              className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 min-h-[34px] text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
                layout === 'detailed'
                  ? 'bg-white dark:bg-slate-800 text-slate-900 dark:text-white font-semibold shadow-xs'
                  : 'text-slate-600 dark:text-slate-400 hover:text-slate-900 dark:hover:text-slate-200'
              }`}
            >
              <TableProperties className="w-3.5 h-3.5" aria-hidden="true" />
              <span>Detailed</span>
            </button>
          </div>

          {layout === 'grid' && (
            <div
              role="group"
              aria-label="Grid card density"
              className="inline-flex items-center p-1 rounded-lg bg-slate-100 dark:bg-slate-900 border border-slate-200 dark:border-slate-800"
            >
              {(
                [
                  { id: 'comfortable', label: 'Comfortable' },
                  { id: 'compact', label: 'Compact' },
                  { id: 'dense', label: 'Dense' },
                ] as const
              ).map((opt) => {
                const active = gridDensity === opt.id;
                return (
                  <button
                    key={opt.id}
                    type="button"
                    onClick={() => onSetGridDensity(opt.id)}
                    aria-pressed={active}
                    className={`px-2.5 py-1.5 min-h-[34px] text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
                      active
                        ? 'bg-white dark:bg-slate-800 text-slate-900 dark:text-white font-semibold shadow-xs'
                        : 'text-slate-600 dark:text-slate-400 hover:text-slate-900 dark:hover:text-slate-200'
                    }`}
                  >
                    {opt.label}
                  </button>
                );
              })}
            </div>
          )}

          <div
            role="group"
            aria-label="Workspace container width"
            className="hidden md:inline-flex items-center p-1 rounded-lg bg-slate-100 dark:bg-slate-900 border border-slate-200 dark:border-slate-800"
          >
            {(
              [
                { id: 'contained', label: 'Standard' },
                { id: 'wide', label: 'Wide' },
                { id: 'full', label: 'Full Width' },
              ] as const
            ).map((opt) => {
              const active = workspaceWidth === opt.id;
              return (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => onSetWorkspaceWidth(opt.id)}
                  aria-pressed={active}
                  className={`px-2.5 py-1.5 min-h-[34px] text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
                    active
                      ? 'bg-white dark:bg-slate-800 text-slate-900 dark:text-white font-semibold shadow-xs'
                      : 'text-slate-600 dark:text-slate-400 hover:text-slate-900 dark:hover:text-slate-200'
                  }`}
                >
                  {opt.label}
                </button>
              );
            })}
          </div>

          <button
            type="button"
            onClick={onAddGameExe}
            className="inline-flex items-center gap-1.5 px-3 py-2 min-h-[40px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors whitespace-nowrap shrink-0 cursor-pointer"
          >
            <FilePlus2 className="w-3.5 h-3.5" aria-hidden="true" />
            <span>Add Game .exe</span>
          </button>

          <button
            type="button"
            onClick={onOpenScannerSettings}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[40px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors whitespace-nowrap shrink-0 cursor-pointer"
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
            <div className="inline-flex items-center relative">
              <label htmlFor="library-sort-select" className="sr-only">
                Sort library games
              </label>
              <ArrowUpDown
                className="w-3.5 h-3.5 text-slate-400 dark:text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none"
                aria-hidden="true"
              />
              <select
                id="library-sort-select"
                value={sortBy}
                onChange={(e) => onSetSortBy(e.target.value as LibrarySortBy)}
                className="pl-8 pr-3 py-2 min-h-[40px] text-xs rounded-lg bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 border border-slate-200 dark:border-slate-800"
              >
                <option value="title_asc">Sort: Title (A–Z)</option>
                <option value="title_desc">Sort: Title (Z–A)</option>
                <option value="recent">Sort: Recently Modified</option>
                <option value="status">Sort: Install &amp; Drift Status</option>
                <option value="launcher">Sort: Launcher</option>
              </select>
            </div>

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
              onClick={() => onSetDlss5Filter(!dlss5Filter)}
              aria-pressed={dlss5Filter}
              className={`px-3 py-2 min-h-[40px] text-xs font-medium rounded-lg border transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
                dlss5Filter
                  ? 'bg-lime-50 dark:bg-lime-950/40 border-lime-600/50 text-lime-800 dark:text-lime-300 font-semibold'
                  : 'bg-white dark:bg-slate-900 border-slate-200 dark:border-slate-800 text-slate-700 dark:text-slate-300 hover:bg-slate-50 dark:hover:bg-slate-800'
              }`}
            >
              Mod Files Installed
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

      {/* Empty State: Fresh Clean Library vs Active Filter Empty State */}
      {games.length === 0 ? (
        <div className="py-14 px-6 rounded-xl border border-slate-200 dark:border-slate-800 aero-glass text-center space-y-4">
          <div className="w-12 h-12 rounded-xl bg-slate-100 dark:bg-slate-900 border border-slate-200 dark:border-slate-800 mx-auto flex items-center justify-center">
            <FolderOpen className="w-5 h-5 text-lime-700 dark:text-lime-400" aria-hidden="true" />
          </div>
          <div className="space-y-1.5 max-w-lg mx-auto">
            <h2 className="font-display text-lg font-bold text-slate-900 dark:text-slate-100">
              Your Game Library Is Empty
            </h2>
            <p className="text-xs text-slate-600 dark:text-slate-400 leading-relaxed">
              {isDesktop
                ? 'Scan your installed Steam, Epic Games, Xbox, GOG, and Battle.net libraries on this PC, pick a custom games folder, or add any individual game .exe directly.'
                : 'ngx-inspector ships with zero pre-seeded games on Windows. Run a directory scan, browse a custom folder, add a game .exe, or load the optional web preview library below.'}
            </p>
          </div>
          <div className="flex flex-wrap items-center justify-center gap-2.5 pt-1">
            <button
              type="button"
              disabled={isScanning}
              onClick={onScanNow}
              className="inline-flex items-center gap-1.5 px-4 py-2.5 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 disabled:opacity-60 text-white dark:text-slate-950 transition-colors cursor-pointer whitespace-nowrap"
            >
              <RefreshCw
                className={`w-3.5 h-3.5 ${isScanning ? 'animate-spin' : ''}`}
                aria-hidden="true"
              />
              <span>{isScanning ? 'Scanning Drives...' : 'Scan Installed Games'}</span>
            </button>
            <button
              type="button"
              onClick={onBrowseFolder}
              className="inline-flex items-center gap-1.5 px-4 py-2.5 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors cursor-pointer whitespace-nowrap"
            >
              <FolderPlus className="w-3.5 h-3.5" aria-hidden="true" />
              <span>Browse Custom Folder</span>
            </button>
            <button
              type="button"
              onClick={onAddGameExe}
              className="inline-flex items-center gap-1.5 px-4 py-2.5 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors cursor-pointer whitespace-nowrap"
            >
              <FilePlus2 className="w-3.5 h-3.5" aria-hidden="true" />
              <span>Add Game .exe</span>
            </button>
          </div>
          {!isDesktop && onLoadDemoLibrary && (
            <div className="pt-2">
              <button
                type="button"
                onClick={onLoadDemoLibrary}
                className="text-xs font-medium text-slate-500 dark:text-slate-400 hover:text-lime-700 dark:hover:text-lime-400 underline underline-offset-4 cursor-pointer"
              >
                Load Sample Preview Library (Web Preview Only)
              </button>
            </div>
          )}
        </div>
      ) : filteredGames.length === 0 ? (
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
                onSetDlss5Filter(false);
              }}
              className="px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-700 text-slate-800 dark:text-slate-200 cursor-pointer"
            >
              Reset Filters
            </button>
            <button
              type="button"
              onClick={onScanNow}
              className="px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 dark:bg-lime-600 text-white dark:text-slate-950 cursor-pointer"
            >
              Run Auto-Scan Now
            </button>
          </div>
        </div>
      ) : layout === 'grid' ? (
        /* 1. GRID VIEW (Auto-fitting minimum width columns + collision-free footer) */
        <div key="library-grid-container" className={`grid items-stretch ${gridColumnsClass}`}>
          {filteredGames.map((game) => {
            const overrideCount = Object.keys(game.driverOverrides).length;
            const stackName = DLSS5_MOD_STACKS[game.dlss5.overrideStack]?.shortName ?? 'DLSS 5';
            const threePart = deriveThreePartGameStatus(game);
            const driveLabel = extractDriveLabel(game.installPath);
            const isDense = gridDensity === 'dense';
            const isCompact = gridDensity === 'compact' || isDense;
            const hasRegistryProfile = Boolean(
              matchingProfileExes?.has(game.executable.trim().toLowerCase()),
            );
            return (
              <article
                key={`grid-${game.id}`}
                className="group min-w-0 rounded-xl border border-slate-200 dark:border-slate-800 aero-glass overflow-hidden flex flex-col justify-between transition-colors hover:border-slate-300 dark:hover:border-slate-700"
              >
                <button
                  type="button"
                  onClick={() => onOpenGame(game.id)}
                  className="w-full text-left focus-visible:outline-2 focus-visible:outline-lime-600 cursor-pointer block min-w-0"
                >
                  <GameArtwork game={game} className="aspect-[460/215] w-full" />
                  <div
                    className={
                      isDense
                        ? 'p-2.5 space-y-1 min-w-0'
                        : isCompact
                          ? 'p-3 space-y-1 min-w-0'
                          : 'p-4 space-y-1.5 min-w-0'
                    }
                  >
                    <h2
                      className={`font-display font-bold text-slate-900 dark:text-slate-100 truncate ${
                        isDense ? 'text-xs sm:text-sm' : isCompact ? 'text-sm' : 'text-base'
                      }`}
                      title={game.title}
                    >
                      {game.title}
                    </h2>
                    {/* Clean unboxed metadata */}
                    <div className="flex flex-wrap items-center gap-1.5 text-[11px] sm:text-xs text-slate-500 dark:text-slate-400 tabular-nums">
                      <span>{game.launcher}</span>
                      {driveLabel && (
                        <>
                          <span aria-hidden="true">·</span>
                          <span className="font-mono">{driveLabel}</span>
                        </>
                      )}
                      <span aria-hidden="true">·</span>
                      <span>{game.api === 'DX9_10' ? 'DX9/10' : game.api}</span>
                      <span aria-hidden="true">·</span>
                      <span>{overrideCount} DRS</span>
                    </div>
                    {!isDense && (
                      <div className="text-xs text-slate-600 dark:text-slate-400 truncate">
                        {game.isMultiplayer && !game.dlss5.multiplayerOverrideUnlocked ? (
                          <span className="inline-flex items-center gap-1 text-amber-700 dark:text-amber-400 font-medium">
                            <ShieldAlert className="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
                            <span>Multiplayer ({game.antiCheatName ?? 'Anti-Cheat'})</span>
                          </span>
                        ) : threePart.needsRepair ? (
                          <span className="inline-flex items-center gap-1 text-amber-700 dark:text-amber-400 font-medium">
                            <AlertTriangle className="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
                            <span>{threePart.overallCardSummary}</span>
                          </span>
                        ) : threePart.neuralRenderingVerified.state === 'verified' ? (
                          <span className="text-lime-700 dark:text-lime-400 font-medium">
                            Neural Verified · {stackName}
                          </span>
                        ) : threePart.hasFilesOnDisk ? (
                          <span className="text-slate-700 dark:text-slate-300 font-medium">
                            {threePart.overallCardSummary}
                          </span>
                        ) : (
                          <span>Not Installed · DLSS v{game.dlss5.selectedDlssSrVersion}</span>
                        )}
                      </div>
                    )}
                  </div>
                </button>
                {hasRegistryProfile && (
                  <div className={isDense ? 'px-2.5 pb-2' : isCompact ? 'px-3 pb-2.5' : 'px-4 pb-3'}>
                    <button
                      type="button"
                      onClick={() => onOpenProfileHubForExe?.(game.executable)}
                      className="inline-flex items-center gap-1 text-[11px] font-semibold text-lime-700 dark:text-lime-400 hover:underline cursor-pointer"
                    >
                      <ShieldCheck className="w-3 h-3 shrink-0" aria-hidden="true" />
                      <span>Profile Available</span>
                    </button>
                  </div>
                )}

                <div
                  className={`${
                    isDense ? 'px-2.5 py-2' : isCompact ? 'px-3 py-2.5' : 'px-4 py-3'
                  } border-t border-slate-200/80 dark:border-slate-800/80 flex flex-wrap items-center justify-between gap-2`}
                >
                  <button
                    type="button"
                    onClick={() => onLaunchGame(game)}
                    aria-label={`Launch ${game.title}`}
                    className={`inline-flex items-center gap-1 ${
                      isDense ? 'px-2 py-1 min-h-[30px]' : 'px-2.5 py-1.5 min-h-[32px]'
                    } text-xs font-semibold rounded-md bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 text-white dark:text-slate-950 transition-colors cursor-pointer whitespace-nowrap shrink-0`}
                  >
                    <Play className="w-3 h-3 shrink-0" aria-hidden="true" />
                    <span>Launch</span>
                  </button>

                  <div className="flex items-center gap-1.5 ml-auto shrink-0">
                    {!isDense && (
                      <button
                        type="button"
                        onClick={() => onOpenGame(game.id, 'inspector')}
                        className="inline-flex items-center gap-1 px-2 py-1 min-h-[30px] text-xs font-medium rounded-md border border-slate-200 dark:border-slate-800 text-slate-700 dark:text-slate-300 hover:text-slate-900 dark:hover:text-white hover:bg-slate-100/80 dark:hover:bg-slate-800/80 transition-colors cursor-pointer whitespace-nowrap shrink-0"
                      >
                        <SlidersHorizontal className="w-3 h-3 shrink-0" aria-hidden="true" />
                        <span>{isCompact ? 'DRS' : 'Inspector'}</span>
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() => onOpenGame(game.id, 'dlss5')}
                      className="inline-flex items-center px-2 py-1 min-h-[30px] text-xs font-semibold rounded-md text-lime-700 dark:text-lime-400 hover:bg-lime-50 dark:hover:bg-lime-950/40 transition-colors cursor-pointer whitespace-nowrap shrink-0"
                    >
                      DLSS 5
                    </button>
                    <button
                      type="button"
                      onClick={() => onRemoveGame(game.id)}
                      aria-label={`Remove ${game.title} from library`}
                      title={`Remove ${game.title} from library`}
                      className="p-1.5 min-h-[30px] min-w-[30px] inline-flex items-center justify-center rounded-md text-slate-400 hover:text-red-500 hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors cursor-pointer shrink-0"
                    >
                      <Trash2 className="w-3.5 h-3.5" aria-hidden="true" />
                    </button>
                  </div>
                </div>
              </article>
            );
          })}
        </div>
      ) : layout === 'list' ? (
        /* 2. COMPACT LIST VIEW */
        <div
          key="library-list-container"
          className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass overflow-hidden divide-y divide-slate-200/80 dark:divide-slate-800"
        >
          {filteredGames.map((game) => {
            const overrideCount = Object.keys(game.driverOverrides).length;
            const threePart = deriveThreePartGameStatus(game);
            return (
              <div
                key={`list-${game.id}`}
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
                      onClick={() => onOpenGame(game.id)}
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
                      <span>{threePart.overallCardSummary}</span>
                      <span aria-hidden="true">·</span>
                      <span>{overrideCount} overrides</span>
                      {matchingProfileExes?.has(game.executable.trim().toLowerCase()) && (
                        <>
                          <span aria-hidden="true">·</span>
                          <button
                            type="button"
                            onClick={() => onOpenProfileHubForExe?.(game.executable)}
                            className="inline-flex items-center gap-1 font-semibold text-lime-700 dark:text-lime-400 hover:underline cursor-pointer"
                          >
                            <ShieldCheck className="w-3 h-3" aria-hidden="true" />
                            <span>Profile Available</span>
                          </button>
                        </>
                      )}
                    </div>
                  </div>
                </div>

                <div className="flex items-center gap-2 shrink-0">
                  <button
                    type="button"
                    onClick={() => onLaunchGame(game)}
                    aria-label={`Launch ${game.title}`}
                    className="inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[38px] text-xs font-semibold rounded-lg bg-lime-700 dark:bg-lime-600 text-white dark:text-slate-950 hover:bg-lime-800 dark:hover:bg-lime-500 cursor-pointer whitespace-nowrap shrink-0"
                  >
                    <Play className="w-3.5 h-3.5" aria-hidden="true" />
                    <span>Launch</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => onOpenGame(game.id, 'inspector')}
                    className="px-3 py-1.5 min-h-[38px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-50 dark:hover:bg-slate-800 cursor-pointer whitespace-nowrap shrink-0"
                  >
                    Driver Profile
                  </button>
                  <button
                    type="button"
                    onClick={() => onOpenGame(game.id, 'dlss5')}
                    className="px-3 py-1.5 min-h-[38px] text-xs font-semibold rounded-lg border border-lime-600/50 bg-lime-50 dark:bg-lime-950/35 text-lime-800 dark:text-lime-300 hover:bg-lime-100 dark:hover:bg-lime-950/50 cursor-pointer whitespace-nowrap shrink-0"
                  >
                    DLSS 5 Override
                  </button>
                  <button
                    type="button"
                    onClick={() => onRemoveGame(game.id)}
                    aria-label={`Remove ${game.title} from library`}
                    className="p-2 min-h-[38px] min-w-[38px] inline-flex items-center justify-center rounded-lg border border-slate-200 dark:border-slate-800 text-slate-400 hover:text-red-500 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
                  >
                    <Trash2 className="w-3.5 h-3.5" aria-hidden="true" />
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      ) : (
        /* 3. DETAILED INFORMATION LAYOUT */
        <div key="library-detailed-container" className="space-y-4">
          {filteredGames.map((game) => {
            const guidance = getApiStackGuidance(game.api, game.hasNativeDlss);
            const overrideCount = Object.keys(game.driverOverrides).length;
            const threePart = deriveThreePartGameStatus(game);
            return (
              <article
                key={`detailed-${game.id}`}
                className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-4 sm:p-5 grid grid-cols-1 lg:grid-cols-12 gap-5 items-center"
              >
                <div className="lg:col-span-3">
                  <button
                    type="button"
                    onClick={() => onOpenGame(game.id)}
                    aria-label={`Open ${game.title} details`}
                    className="block w-full text-left cursor-pointer"
                  >
                    <GameArtwork
                      game={game}
                      className="aspect-[460/215] w-full rounded-lg border border-slate-200/70 dark:border-slate-800"
                    />
                  </button>
                </div>

                <div className="lg:col-span-6 space-y-2 min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <button
                      type="button"
                      onClick={() => onOpenGame(game.id)}
                      className="font-display text-lg font-bold text-slate-900 dark:text-slate-100 hover:text-lime-700 dark:hover:text-lime-400 text-left cursor-pointer"
                    >
                      {game.title}
                    </button>
                    <span className="text-xs font-medium text-slate-500 dark:text-slate-400">
                      · {threePart.overallCardSummary}
                    </span>
                    {game.isMultiplayer && (
                      <span className="inline-flex items-center gap-1 text-xs font-medium text-amber-700 dark:text-amber-400">
                        · <ShieldAlert className="w-3.5 h-3.5" aria-hidden="true" />
                        {game.antiCheatName ?? 'Online Anti-Cheat'}
                      </span>
                    )}
                    {matchingProfileExes?.has(game.executable.trim().toLowerCase()) && (
                      <button
                        type="button"
                        onClick={() => onOpenProfileHubForExe?.(game.executable)}
                        className="inline-flex items-center gap-1 text-xs font-semibold text-lime-700 dark:text-lime-400 hover:underline cursor-pointer"
                      >
                        · <ShieldCheck className="w-3.5 h-3.5" aria-hidden="true" />
                        <span>Profile Available</span>
                      </button>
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
                    onClick={() => onLaunchGame(game)}
                    aria-label={`Launch ${game.title}`}
                    className="inline-flex items-center justify-center gap-1.5 px-4 py-2.5 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 dark:bg-lime-600 text-white dark:text-slate-950 hover:bg-lime-800 dark:hover:bg-lime-500 cursor-pointer whitespace-nowrap"
                  >
                    <Play className="w-3.5 h-3.5" aria-hidden="true" />
                    <span>Launch Game</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => onOpenGame(game.id, 'inspector')}
                    className="px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer tabular-nums whitespace-nowrap"
                  >
                    Open Inspector ({overrideCount} DRS)
                  </button>
                  <button
                    type="button"
                    onClick={() => onOpenGame(game.id, 'dlss5')}
                    className="px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-lime-600/50 bg-lime-50 dark:bg-lime-950/35 text-lime-800 dark:text-lime-300 hover:bg-lime-100 dark:hover:bg-lime-950/50 cursor-pointer whitespace-nowrap"
                  >
                    Configure DLSS 5 Neural
                  </button>
                  <button
                    type="button"
                    onClick={() => onRemoveGame(game.id)}
                    aria-label={`Remove ${game.title} from library`}
                    className="inline-flex items-center justify-center gap-1.5 px-3 py-2 min-h-[36px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-800 text-slate-500 hover:text-red-500 cursor-pointer whitespace-nowrap"
                  >
                    <Trash2 className="w-3.5 h-3.5" aria-hidden="true" />
                    <span>Remove</span>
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
