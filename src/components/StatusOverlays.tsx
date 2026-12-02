import React from 'react';
import { Activity, Layers, Settings2, ShieldCheck, X } from 'lucide-react';
import { Line, LineChart, ResponsiveContainer } from 'recharts';
import type { GameProfile, GpuTelemetrySample, RtxGpuSpec } from '../types/domain';
import { DLSS5_MOD_STACKS } from '../utils/dlss5Engine';

interface StatusOverlaysProps {
  showDlssOverlay: boolean;
  showPerfOverlay: boolean;
  isOnMonitorTab: boolean;
  selectedGame: GameProfile | null;
  games: GameProfile[];
  activeGpu: RtxGpuSpec;
  effectiveVramGb?: number;
  telemetrySamples: GpuTelemetrySample[];
  onOpenOverlaySettings: () => void;
  onOpenMonitor: () => void;
  onHideDlssOverlay: () => void;
  onHidePerfOverlay: () => void;
}

export const StatusOverlays: React.FC<StatusOverlaysProps> = ({
  showDlssOverlay,
  showPerfOverlay,
  isOnMonitorTab,
  selectedGame,
  games,
  activeGpu,
  effectiveVramGb,
  telemetrySamples,
  onOpenOverlaySettings,
  onOpenMonitor,
  onHideDlssOverlay,
  onHidePerfOverlay,
}) => {
  const showCompactPerf = showPerfOverlay && !isOnMonitorTab;
  if (!showDlssOverlay && !showCompactPerf) return null;

  const activeDlssGames = games.filter((g) => g.dlss5.enabled && g.dlss5.installed);
  const latestSample = telemetrySamples[telemetrySamples.length - 1];
  const totalVram = effectiveVramGb && effectiveVramGb > 0 ? effectiveVramGb : activeGpu.vramGb;

  const isTargetOverrideActive = selectedGame
    ? selectedGame.dlss5.enabled && selectedGame.dlss5.installed
    : activeDlssGames.length > 0;

  const stackShortName = selectedGame
    ? DLSS5_MOD_STACKS[selectedGame.dlss5.overrideStack]?.shortName ?? 'DLSS 5'
    : 'DLSS 5';

  const targetSubtitle = selectedGame
    ? selectedGame.dlss5.enabled && selectedGame.dlss5.installed
      ? `${selectedGame.title} · ${stackShortName} · v${selectedGame.dlss5.selectedDlssSrVersion}`
      : `${selectedGame.title} · Original Game State (Override Off)`
    : activeDlssGames.length > 0
      ? `${activeDlssGames.length} of ${games.length} profiles active · Latest DLL v${activeDlssGames[0].dlss5.selectedDlssSrVersion}`
      : 'No active game overrides · All profiles in original state';

  return (
    <aside
      aria-label="Hardware and DLSS status overlays"
      data-testid="floating-status-overlays"
      className="fixed bottom-3 right-3 z-20 flex flex-col items-end gap-2 max-w-[330px] pointer-events-none"
    >
      {/* Compact Hardware Performance HUD (when toggled on outside GPU Monitor tab) */}
      {showCompactPerf && latestSample && (
        <div
          data-testid="perf-mini-overlay"
          className="pointer-events-auto w-full rounded-xl border border-slate-300/90 dark:border-slate-700/90 aero-glass px-3.5 py-2.5 shadow-sm space-y-1.5"
        >
          <div className="flex items-center justify-between gap-2">
            <button
              type="button"
              onClick={onOpenMonitor}
              className="inline-flex items-center gap-1.5 text-xs font-bold text-slate-900 dark:text-slate-100 hover:text-lime-700 dark:hover:text-lime-400 cursor-pointer"
            >
              <Activity className="w-3.5 h-3.5 text-lime-600 dark:text-lime-400 shrink-0" aria-hidden="true" />
              <span>{activeGpu.series} Live Telemetry</span>
            </button>
            <button
              type="button"
              onClick={onHidePerfOverlay}
              aria-label="Hide hardware performance overlay"
              className="p-1 rounded text-slate-500 hover:text-slate-900 dark:text-slate-400 dark:hover:text-white cursor-pointer"
            >
              <X className="w-3.5 h-3.5" aria-hidden="true" />
            </button>
          </div>

          <div className="grid grid-cols-3 gap-2 text-[11px] font-mono tabular-nums text-slate-700 dark:text-slate-200">
            <div>
              <span className="block text-[10px] font-sans text-slate-500 dark:text-slate-400">Clock</span>
              {latestSample.coreClockMhz} MHz
            </div>
            <div>
              <span className="block text-[10px] font-sans text-slate-500 dark:text-slate-400">Temp</span>
              {latestSample.tempC} °C
            </div>
            <div>
              <span className="block text-[10px] font-sans text-slate-500 dark:text-slate-400">VRAM</span>
              {latestSample.vramUsedGb} / {totalVram} GB
            </div>
          </div>

          <div className="h-8 w-full min-w-0">
            <ResponsiveContainer width="100%" height="100%" minWidth={0}>
              <LineChart data={telemetrySamples.slice(-12)}>
                <Line
                  type="monotone"
                  dataKey="coreClockMhz"
                  stroke="#65a30d"
                  strokeWidth={1.75}
                  dot={false}
                  isAnimationActive={false}
                />
              </LineChart>
            </ResponsiveContainer>
          </div>
        </div>
      )}

      {/* Small DLSS Override Indicator Overlay (toggleable inside Settings) */}
      {showDlssOverlay && (
        <div
          data-testid="dlss-override-overlay"
          className="pointer-events-auto w-full rounded-xl border border-slate-300/90 dark:border-slate-700/90 aero-glass px-3.5 py-2.5 shadow-sm"
        >
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-1.5 min-w-0">
              {isTargetOverrideActive ? (
                <Layers className="w-3.5 h-3.5 text-lime-600 dark:text-lime-400 shrink-0" aria-hidden="true" />
              ) : (
                <ShieldCheck className="w-3.5 h-3.5 text-slate-500 dark:text-slate-400 shrink-0" aria-hidden="true" />
              )}
              <span className="text-xs font-bold text-slate-900 dark:text-slate-100 whitespace-nowrap">
                {isTargetOverrideActive
                  ? 'DLSS Override: Active'
                  : 'DLSS Override: Inactive'}
              </span>
            </div>

            <div className="flex items-center gap-1 shrink-0">
              <button
                type="button"
                onClick={onOpenOverlaySettings}
                aria-label="Configure DLSS indicator overlay in Settings"
                className="p-1 rounded text-slate-500 hover:text-slate-900 dark:text-slate-400 dark:hover:text-white cursor-pointer"
              >
                <Settings2 className="w-3.5 h-3.5" aria-hidden="true" />
              </button>
              <button
                type="button"
                onClick={onHideDlssOverlay}
                aria-label="Hide DLSS override indicator overlay"
                className="p-1 rounded text-slate-500 hover:text-slate-900 dark:text-slate-400 dark:hover:text-white cursor-pointer"
              >
                <X className="w-3.5 h-3.5" aria-hidden="true" />
              </button>
            </div>
          </div>

          <p className="text-[11px] text-slate-600 dark:text-slate-300 truncate mt-1 tabular-nums">
            {targetSubtitle}
          </p>
        </div>
      )}
    </aside>
  );
};
