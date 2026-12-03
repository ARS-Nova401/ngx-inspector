import React from 'react';
import { Activity, Layers, Settings2, ShieldCheck, X } from 'lucide-react';
import type { GameProfile, GpuTelemetrySample, RtxGpuSpec } from '../types/domain';
import { deriveThreePartGameStatus } from '../utils/diagnosticsAndStatus';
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

function buildSparklinePoints(samples: GpuTelemetrySample[]): string {
  if (samples.length === 0) return '0,16 120,16';
  if (samples.length === 1) return '0,16 120,16';
  const values = samples.map((s) => s.coreClockMhz);
  const minVal = Math.min(...values);
  const maxVal = Math.max(...values);
  const span = Math.max(maxVal - minVal, 40);
  return values
    .map((val, idx) => {
      const x = (idx / (values.length - 1)) * 120;
      const y = 28 - ((val - minVal) / span) * 24;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(' ');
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

  const selectedThreePart = selectedGame ? deriveThreePartGameStatus(selectedGame) : null;
  const verifiedNeuralGames = games.filter(
    (g) => deriveThreePartGameStatus(g).neuralRenderingVerified.state === 'verified'
  );
  const installedFilesGames = games.filter((g) => deriveThreePartGameStatus(g).hasFilesOnDisk);
  const latestSample = telemetrySamples[telemetrySamples.length - 1];
  const totalVram = effectiveVramGb && effectiveVramGb > 0 ? effectiveVramGb : activeGpu.vramGb;
  const sparklinePoints = buildSparklinePoints(telemetrySamples.slice(-12));

  const isTargetOverrideActive = selectedThreePart
    ? selectedThreePart.neuralRenderingVerified.state === 'verified'
    : verifiedNeuralGames.length > 0;

  const overlayHeadline = selectedThreePart
    ? selectedThreePart.neuralRenderingVerified.state === 'verified'
      ? 'Neural Rendering: Verified'
      : selectedThreePart.needsRepair
        ? 'DLSS Files: Changed'
        : selectedThreePart.hasFilesOnDisk
          ? 'DLSS Files: Installed · Not Verified'
          : 'DLSS Files: Not Installed'
    : verifiedNeuralGames.length > 0
      ? `Neural Verified (${verifiedNeuralGames.length})`
      : installedFilesGames.length > 0
        ? `Files Installed (${installedFilesGames.length}) · Not Verified`
        : 'No Mod Files Installed';

  const stackShortName = selectedGame
    ? DLSS5_MOD_STACKS[selectedGame.dlss5.overrideStack]?.shortName ?? 'DLSS 5'
    : 'DLSS 5';

  const targetSubtitle = selectedGame && selectedThreePart
    ? selectedThreePart.hasFilesOnDisk
      ? `${selectedGame.title} · ${stackShortName} · SR v${selectedGame.dlss5.selectedDlssSrVersion}`
      : `${selectedGame.title} · Original Game State`
    : installedFilesGames.length > 0
      ? `${installedFilesGames.length} of ${games.length} titles have files staged · Launch to verify`
      : 'All game folders in original unmodified state';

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
            <svg
              viewBox="0 0 120 32"
              preserveAspectRatio="none"
              className="w-full h-full overflow-visible"
              aria-hidden="true"
            >
              <polyline
                fill="none"
                stroke="#65a30d"
                strokeWidth="1.75"
                strokeLinecap="round"
                strokeLinejoin="round"
                points={sparklinePoints}
              />
            </svg>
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
                {overlayHeadline}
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
