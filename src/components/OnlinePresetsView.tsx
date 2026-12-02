import React, { useState } from 'react';
import { Check, CloudDownload, Search } from 'lucide-react';
import { ONLINE_PROFILE_PRESETS } from '../data/catalog';
import type { GameProfile, GpuSeries, OnlinePreset, WorkspaceWidth } from '../types/domain';
import { type ComputedDpiLayout, getWorkspaceWidthClass } from '../utils/dpiAndNip';

interface OnlinePresetsViewProps {
  games: GameProfile[];
  dpi: ComputedDpiLayout;
  workspaceWidth: WorkspaceWidth;
  onSyncPreset: (preset: OnlinePreset) => void;
  onOpenSyncedGame: (gameId: string) => void;
}

export const OnlinePresetsView: React.FC<OnlinePresetsViewProps> = ({
  games,
  dpi,
  workspaceWidth,
  onSyncPreset,
  onOpenSyncedGame,
}) => {
  const [query, setQuery] = useState('');
  const [gpuFilter, setGpuFilter] = useState<GpuSeries | 'All'>('All');
  const [syncedPresetId, setSyncedPresetId] = useState<string | null>(null);

  const q = query.trim().toLowerCase();
  const filtered = ONLINE_PROFILE_PRESETS.filter((preset) => {
    if (gpuFilter !== 'All' && preset.targetSeries !== 'All RTX' && preset.targetSeries !== gpuFilter) {
      return false;
    }
    if (q) {
      const hay = `${preset.title} ${preset.targetGameTitle} ${preset.targetExecutable} ${preset.author} ${preset.description}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });

  return (
    <div
      className={`${getWorkspaceWidthClass(workspaceWidth)} mx-auto w-full space-y-6`}
      style={{ padding: `${dpi.containerPaddingPx}px` }}
    >
      <div className="space-y-1.5 pb-4 border-b border-slate-200 dark:border-slate-800">
        <h1 className="font-display text-2xl sm:text-3xl font-bold text-slate-900 dark:text-slate-100">
          Online Driver &amp; DLSS 5 Profile Presets
        </h1>
        <p className="text-xs sm:text-sm text-slate-600 dark:text-slate-400 max-w-3xl">
          Search community-verified NVIDIA Profile Inspector DRS presets and API-matched DLSS 5
          optimization profiles, syncing them directly to your local game executables.
        </p>
      </div>

      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
        <div className="relative w-full sm:max-w-md flex-1">
          <label htmlFor="online-preset-search" className="sr-only">
            Search online profile presets
          </label>
          <Search
            className="w-4 h-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none"
            aria-hidden="true"
          />
          <input
            id="online-preset-search"
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search game title, author, or optimization preset..."
            className="w-full pl-9 pr-3 py-2 min-h-[40px] text-xs rounded-lg bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800"
          />
        </div>

        <div className="flex flex-wrap items-center gap-1.5" role="group" aria-label="Filter presets by RTX series">
          {(['All', 'RTX 30', 'RTX 40', 'RTX 50'] as const).map((tier) => {
            const active = gpuFilter === tier;
            return (
              <button
                key={tier}
                type="button"
                aria-pressed={active}
                onClick={() => setGpuFilter(tier)}
                className={`px-3 py-2 min-h-[38px] text-xs font-medium rounded-lg transition-colors cursor-pointer whitespace-nowrap ${
                  active
                    ? 'bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-950 font-semibold'
                    : 'bg-slate-100 dark:bg-slate-900 text-slate-600 dark:text-slate-400'
                }`}
              >
                {tier === 'All' ? 'All RTX Series' : tier}
              </button>
            );
          })}
        </div>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
        {filtered.map((preset) => {
          const matchedGame = games.find(
            (g) => g.executable.toLowerCase() === preset.targetExecutable.toLowerCase(),
          );
          const isJustSynced = syncedPresetId === preset.id;

          return (
            <article
              key={preset.id}
              className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 flex flex-col justify-between gap-4"
            >
              <div className="space-y-2">
                <div className="text-xs text-slate-500 dark:text-slate-400 tabular-nums">
                  <span>{preset.targetGameTitle}</span>
                  <span aria-hidden="true"> · </span>
                  <span className="font-mono">{preset.targetExecutable}</span>
                  <span aria-hidden="true"> · </span>
                  <span>{preset.targetSeries}</span>
                  <span aria-hidden="true"> · </span>
                  <span>{preset.downloads.toLocaleString()} syncs</span>
                </div>

                <h2 className="font-display text-base font-bold text-slate-900 dark:text-slate-100">
                  {preset.title}
                </h2>

                <p className="text-xs text-slate-600 dark:text-slate-300 leading-relaxed">
                  {preset.description}
                </p>

                <div className="text-xs text-slate-500 dark:text-slate-400">
                  Author: <span className="font-medium text-slate-700 dark:text-slate-300">{preset.author}</span>
                  {' · '}
                  {Object.keys(preset.driverOverrides).length} DRS parameters
                  {preset.dlss5Patch ? ' · Includes DLSS 5 Stack' : ' · Pure Driver Profile'}
                </div>
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2 pt-3 border-t border-slate-200/80 dark:border-slate-800">
                <span className="text-xs text-slate-500 dark:text-slate-400">
                  {matchedGame
                    ? `Installed locally (${matchedGame.launcher})`
                    : 'Target executable not yet in library'}
                </span>

                <div className="flex items-center gap-2">
                  {matchedGame && isJustSynced && (
                    <button
                      type="button"
                      onClick={() => onOpenSyncedGame(matchedGame.id)}
                      className="px-3 py-2 min-h-[38px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-700 text-slate-800 dark:text-slate-200 cursor-pointer"
                    >
                      Inspect Game →
                    </button>
                  )}

                  <button
                    type="button"
                    disabled={!matchedGame}
                    onClick={() => {
                      onSyncPreset(preset);
                      setSyncedPresetId(preset.id);
                    }}
                    className="inline-flex items-center gap-1.5 px-4 py-2 min-h-[38px] text-xs font-semibold rounded-lg bg-lime-700 dark:bg-lime-600 text-white dark:text-slate-950 hover:bg-lime-800 dark:hover:bg-lime-500 disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer whitespace-nowrap"
                  >
                    {isJustSynced ? (
                      <>
                        <Check className="w-3.5 h-3.5" aria-hidden="true" />
                        <span>Synced to Client</span>
                      </>
                    ) : (
                      <>
                        <CloudDownload className="w-3.5 h-3.5" aria-hidden="true" />
                        <span>Sync to Game</span>
                      </>
                    )}
                  </button>
                </div>
              </div>
            </article>
          );
        })}
      </div>
    </div>
  );
};
