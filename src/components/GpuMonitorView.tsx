import React, { useState } from 'react';
import { Download, Layers, Monitor, Pause, Play, Settings2 } from 'lucide-react';
import {
  Area,
  AreaChart,
  CartesianGrid,
  ComposedChart,
  Legend,
  Line,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts';
import type {
  GameProfile,
  GpuTelemetrySample,
  RtxGpuSpec,
  WorkspaceWidth,
} from '../types/domain';
import {
  type GpuAdapterSummary,
  type LiveGpuTelemetry,
  isDesktopRuntime,
} from '../utils/desktopBridge';
import { type ComputedDpiLayout, getWorkspaceWidthClass } from '../utils/dpiAndNip';
import { useGpuTelemetry } from '../utils/useGpuTelemetry';

interface GpuMonitorViewProps {
  activeGpu: RtxGpuSpec;
  effectiveVramGb: number;
  detectedAdapterName?: string;
  gpuPresetOptionalEnabled: boolean;
  games: GameProfile[];
  selectedGpuIndex: number;
  gpuAdapters: GpuAdapterSummary[];
  polling: boolean;
  showDlssOverlay: boolean;
  showPerfOverlay: boolean;
  detachedHudOpen?: boolean;
  dpi: ComputedDpiLayout;
  workspaceWidth: WorkspaceWidth;
  onSelectGpuIndex: (gpuIndex: number) => void;
  onHardwareDetected?: (hw: LiveGpuTelemetry) => void;
  onTogglePolling: () => void;
  onToggleDlssOverlay: (visible: boolean) => void;
  onTogglePerfOverlay: (visible: boolean) => void;
  onToggleDetachedHud?: () => void;
  onOpenOverlaySettings: () => void;
}

type OverlayFocusMetric = 'combined' | 'clocks' | 'temps' | 'vram';

function triggerDownload(filename: string, content: string, mimeType: string): void {
  const blob = new Blob([content], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function exportSamplesCsv(samples: GpuTelemetrySample[]): void {
  const headers = [
    'timestampLabel',
    'elapsedSec',
    'coreClockMhz',
    'memoryClockMhz',
    'tempC',
    'hotspotTempC',
    'vramUsedGb',
    'gpuUtilPct',
    'memUtilPct',
    'powerW',
    'powerLimitW',
    'pstate',
    'frameTimeMs',
  ];
  const rows = samples.map((s) =>
    [
      s.timestampLabel,
      s.elapsedSec,
      s.coreClockMhz,
      s.memoryClockMhz,
      s.tempC,
      s.hotspotTempC ?? '',
      s.vramUsedGb,
      s.gpuUtilPct,
      s.memUtilPct ?? '',
      s.powerW,
      s.powerLimitW ?? '',
      s.pstate ?? '',
      s.frameTimeMs ?? '',
    ].join(','),
  );
  triggerDownload(
    `ngx-telemetry-${new Date().toISOString().replace(/[:.]/g, '-')}.csv`,
    [headers.join(','), ...rows].join('\n'),
    'text/csv;charset=utf-8',
  );
}

function exportSamplesJson(
  samples: GpuTelemetrySample[],
  adapterName: string,
  backend: string,
): void {
  const payload = {
    exportedAt: new Date().toISOString(),
    adapterName,
    telemetryBackend: backend,
    sampleCount: samples.length,
    samples,
  };
  triggerDownload(
    `ngx-telemetry-${new Date().toISOString().replace(/[:.]/g, '-')}.json`,
    JSON.stringify(payload, null, 2),
    'application/json;charset=utf-8',
  );
}

export const GpuMonitorView: React.FC<GpuMonitorViewProps> = ({
  activeGpu,
  effectiveVramGb,
  detectedAdapterName,
  gpuPresetOptionalEnabled,
  games,
  selectedGpuIndex,
  gpuAdapters,
  polling,
  showDlssOverlay,
  showPerfOverlay,
  detachedHudOpen = false,
  dpi,
  workspaceWidth,
  onSelectGpuIndex,
  onHardwareDetected,
  onTogglePolling,
  onToggleDlssOverlay,
  onTogglePerfOverlay,
  onToggleDetachedHud,
  onOpenOverlaySettings,
}) => {
  const [focusMetric, setFocusMetric] = useState<OverlayFocusMetric>('combined');
  const desktop = isDesktopRuntime();
  const dlss5ActiveGames = games.filter((g) => g.dlss5.enabled && g.dlss5.installed);
  const { samples, liveHardware } = useGpuTelemetry(
    activeGpu,
    dlss5ActiveGames.length,
    polling,
    effectiveVramGb,
    onHardwareDetected,
    {
      gpuIndex: selectedGpuIndex,
      enabled: true,
    },
  );

  const selectedAdapter = gpuAdapters.find((a) => a.index === selectedGpuIndex);
  const totalVramGb =
    liveHardware?.available && liveHardware.vramTotalGb > 0
      ? liveHardware.vramTotalGb
      : selectedAdapter && selectedAdapter.vramTotalGb > 0
        ? selectedAdapter.vramTotalGb
        : effectiveVramGb > 0
          ? effectiveVramGb
          : activeGpu.vramGb;
  const vramAxisMax = Math.max(
    totalVramGb,
    Math.ceil((samples[samples.length - 1]?.vramUsedGb ?? 0) + 1),
  );

  const latest = samples[samples.length - 1] ?? null;

  const peakClockMhz =
    samples.length > 0
      ? Math.max(...samples.map((s) => s.coreClockMhz))
      : null;

  const totalDrsOverrides = games.reduce(
    (sum, g) => sum + Object.keys(g.driverOverrides).length,
    0,
  );
  const displayAdapterLabel =
    liveHardware?.gpuName?.trim() ||
    selectedAdapter?.name ||
    (detectedAdapterName && !detectedAdapterName.startsWith('Auto-Matched')
      ? detectedAdapterName
      : activeGpu.name);
  const backendLabel =
    liveHardware?.telemetryBackend ||
    selectedAdapter?.backend ||
    (desktop ? 'Polling' : 'Web Preview');
  const desktopUnavailable = desktop && liveHardware !== null && !liveHardware.available;

  return (
    <div
      className={`${getWorkspaceWidthClass(workspaceWidth)} mx-auto w-full space-y-6`}
      style={{ padding: `${dpi.containerPaddingPx}px` }}
    >
      {/* Header & Telemetry Controls */}
      <div className="flex flex-col xl:flex-row xl:items-center justify-between gap-4 pb-4 border-b border-slate-200 dark:border-slate-800">
        <div>
          <h1 className="font-display text-2xl sm:text-3xl font-bold text-slate-900 dark:text-slate-100">
            Real-Time GPU Hardware Performance Overlay
          </h1>
          <div className="flex flex-wrap items-center gap-2 mt-1 text-xs text-slate-500 dark:text-slate-400 tabular-nums">
            <span>{displayAdapterLabel}</span>
            <span aria-hidden="true">·</span>
            <span>{totalVramGb} GB VRAM</span>
            {liveHardware?.driverVersion && (
              <>
                <span aria-hidden="true">·</span>
                <span className="font-mono">Driver {liveHardware.driverVersion}</span>
              </>
            )}
            <span aria-hidden="true">·</span>
            <span>{activeGpu.architecture} Architecture</span>
            <span aria-hidden="true">·</span>
            <span className="px-1.5 py-0.5 rounded bg-slate-100 dark:bg-slate-800 font-mono text-[11px] text-slate-700 dark:text-slate-200">
              Backend: {backendLabel}
            </span>
            <span aria-hidden="true">·</span>
            <span>
              {gpuPresetOptionalEnabled
                ? 'Broad Series Preset Active'
                : 'Manual Custom Scaling Mode'}
            </span>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2 shrink-0">
          {gpuAdapters.length > 0 && (
            <label className="inline-flex items-center gap-1.5 text-xs text-slate-600 dark:text-slate-300">
              <span className="sr-only">GPU Adapter</span>
              <select
                aria-label="Select GPU Adapter"
                value={selectedGpuIndex}
                onChange={(e) => onSelectGpuIndex(Number(e.target.value))}
                className="px-2.5 py-2 min-h-[40px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 max-w-[220px]"
              >
                {gpuAdapters.map((adapter) => (
                  <option key={adapter.index} value={adapter.index}>
                    GPU {adapter.index}: {adapter.name} ({adapter.vramTotalGb} GB)
                  </option>
                ))}
              </select>
            </label>
          )}

          <button
            type="button"
            aria-pressed={showDlssOverlay}
            onClick={() => onToggleDlssOverlay(!showDlssOverlay)}
            className={`inline-flex items-center gap-1.5 px-3 py-2 min-h-[40px] text-xs font-semibold rounded-lg border cursor-pointer whitespace-nowrap ${
              showDlssOverlay
                ? 'border-lime-600/60 bg-lime-50 dark:bg-lime-950/35 text-lime-800 dark:text-lime-300'
                : 'border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-300'
            }`}
          >
            <Layers className="w-3.5 h-3.5" aria-hidden="true" />
            <span>DLSS Indicator: {showDlssOverlay ? 'On' : 'Off'}</span>
          </button>

          <button
            type="button"
            aria-pressed={showPerfOverlay}
            onClick={() => onTogglePerfOverlay(!showPerfOverlay)}
            className={`inline-flex items-center gap-1.5 px-3 py-2 min-h-[40px] text-xs font-semibold rounded-lg border cursor-pointer whitespace-nowrap ${
              showPerfOverlay
                ? 'border-lime-600/60 bg-lime-50 dark:bg-lime-950/35 text-lime-800 dark:text-lime-300'
                : 'border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-300'
            }`}
          >
            <span>Mini Perf HUD: {showPerfOverlay ? 'On' : 'Off'}</span>
          </button>

          {onToggleDetachedHud && (
            <button
              type="button"
              aria-pressed={detachedHudOpen}
              onClick={onToggleDetachedHud}
              className={`inline-flex items-center gap-1.5 px-3 py-2 min-h-[40px] text-xs font-semibold rounded-lg border cursor-pointer whitespace-nowrap ${
                detachedHudOpen
                  ? 'border-lime-600/60 bg-lime-50 dark:bg-lime-950/35 text-lime-800 dark:text-lime-300'
                  : 'border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-300'
              }`}
            >
              <Monitor className="w-3.5 h-3.5" aria-hidden="true" />
              <span>{detachedHudOpen ? 'Close Pop-out HUD' : 'Pop-out Perf HUD'}</span>
            </button>
          )}

          <button
            type="button"
            onClick={onTogglePolling}
            className="inline-flex items-center gap-2 px-3.5 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 cursor-pointer shrink-0 whitespace-nowrap"
          >
            {polling ? (
              <>
                <Pause className="w-3.5 h-3.5" aria-hidden="true" />
                <span>Pause Telemetry</span>
              </>
            ) : (
              <>
                <Play className="w-3.5 h-3.5" aria-hidden="true" />
                <span>Resume Telemetry</span>
              </>
            )}
          </button>

          <button
            type="button"
            disabled={samples.length === 0}
            onClick={() => exportSamplesCsv(samples)}
            className="inline-flex items-center gap-1.5 px-3 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-200 hover:bg-slate-50 dark:hover:bg-slate-800 disabled:opacity-45 cursor-pointer whitespace-nowrap"
          >
            <Download className="w-3.5 h-3.5" aria-hidden="true" />
            <span>CSV</span>
          </button>

          <button
            type="button"
            disabled={samples.length === 0}
            onClick={() => exportSamplesJson(samples, displayAdapterLabel, backendLabel)}
            className="inline-flex items-center gap-1.5 px-3 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-200 hover:bg-slate-50 dark:hover:bg-slate-800 disabled:opacity-45 cursor-pointer whitespace-nowrap"
          >
            <Download className="w-3.5 h-3.5" aria-hidden="true" />
            <span>JSON</span>
          </button>
        </div>
      </div>

      {desktopUnavailable && (
        <div className="rounded-xl border border-amber-300/70 dark:border-amber-800/70 bg-amber-50/70 dark:bg-amber-950/30 px-4 py-3 text-xs text-amber-900 dark:text-amber-200">
          NVIDIA telemetry backend did not detect an active NVIDIA GPU sensor for adapter #{selectedGpuIndex} ({displayAdapterLabel}). Non-NVIDIA or driverless adapters do not expose NVML clocks or thermals, so ngx-inspector avoids fabricating placeholder telemetry.
        </div>
      )}

      {/* Hardware Readouts */}
      <div className="grid grid-cols-2 lg:grid-cols-5 gap-4">
        <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 aero-glass">
          <div className="text-xs text-slate-500 dark:text-slate-400">Core &amp; Mem Clock</div>
          <div className="mt-1 text-xl font-bold font-mono tabular-nums text-slate-900 dark:text-white">
            {latest ? `${latest.coreClockMhz} MHz` : '--'}
          </div>
          <div className="text-xs text-slate-500 dark:text-slate-400 mt-1 font-mono tabular-nums">
            {latest ? `Mem ${latest.memoryClockMhz} MHz` : 'Waiting for sample'}
            {latest?.pstate ? ` · ${latest.pstate}` : ''}
          </div>
        </div>

        <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 aero-glass">
          <div className="text-xs text-slate-500 dark:text-slate-400">GPU Core &amp; Hotspot</div>
          <div className="mt-1 text-xl font-bold font-mono tabular-nums text-slate-900 dark:text-white">
            {latest ? `${latest.tempC} °C` : '--'}
          </div>
          <div className="text-xs text-slate-500 dark:text-slate-400 mt-1 font-mono tabular-nums">
            {latest?.hotspotTempC != null
              ? `Hotspot ${latest.hotspotTempC} °C`
              : desktop
                ? 'Hotspot: N/A via NVML'
                : 'Hotspot --'}
          </div>
        </div>

        <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 aero-glass">
          <div className="text-xs text-slate-500 dark:text-slate-400">VRAM Usage</div>
          <div className="mt-1 text-xl font-bold font-mono tabular-nums text-slate-900 dark:text-white">
            {latest ? `${latest.vramUsedGb} / ${totalVramGb} GB` : `-- / ${totalVramGb} GB`}
          </div>
          <div className="text-xs text-slate-500 dark:text-slate-400 mt-1 tabular-nums">
            {latest
              ? `${Math.min(100, Math.round((latest.vramUsedGb / Math.max(totalVramGb, 0.1)) * 100))}% Allocated${
                  latest.memUtilPct != null ? ` · Mem Ctrl ${latest.memUtilPct}%` : ''
                }`
              : `Total ${totalVramGb} GB`}
          </div>
        </div>

        <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 aero-glass">
          <div className="text-xs text-slate-500 dark:text-slate-400">GPU Load &amp; Power</div>
          <div className="mt-1 text-xl font-bold font-mono tabular-nums text-slate-900 dark:text-white">
            {latest
              ? `${latest.gpuUtilPct}% · ${latest.powerW}${
                  latest.powerLimitW != null ? ` / ${latest.powerLimitW}` : ''
                } W`
              : '--'}
          </div>
          <div className="text-xs text-slate-500 dark:text-slate-400 mt-1 font-mono tabular-nums">
            {latest?.frameTimeMs != null
              ? `Frame Time ${latest.frameTimeMs} ms`
              : latest?.pstate
                ? `Perf State ${latest.pstate}`
                : desktop
                  ? 'Live NVML / nvidia-smi'
                  : 'Frame Time --'}
          </div>
        </div>

        <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 aero-glass col-span-2 lg:col-span-1">
          <div className="text-xs text-slate-500 dark:text-slate-400">DLSS Override State</div>
          <div className="mt-1 text-lg font-bold text-slate-900 dark:text-white">
            {dlss5ActiveGames.length > 0 ? 'Active' : 'Inactive'}
          </div>
          <div className="text-xs text-lime-700 dark:text-lime-400 font-medium mt-1 tabular-nums">
            {dlss5ActiveGames.length} DLSS 5 profiles installed
          </div>
        </div>
      </div>

      {/* Primary Interactive Recharts Hardware Performance Overlay */}
      <section
        aria-label="Primary Recharts GPU Telemetry Overlay"
        data-testid="recharts-primary-overlay"
        className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4"
      >
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div>
            <h2 className="font-display text-base font-bold text-slate-900 dark:text-slate-100">
              Hardware Performance Time-Series Overlay (Clock Speed, Temperature &amp; VRAM)
            </h2>
            <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5 tabular-nums">
              1.5s sampling cadence · {samples.length} live rolling samples
            </p>
          </div>

          <div
            role="tablist"
            aria-label="Telemetry overlay metric selector"
            className="flex flex-wrap items-center gap-1.5"
          >
            {(
              [
                { id: 'combined', label: 'Combined Overlay' },
                { id: 'clocks', label: 'Clock Speeds (MHz)' },
                { id: 'temps', label: 'Temperatures (°C)' },
                { id: 'vram', label: 'VRAM Usage (GB)' },
              ] as const
            ).map((tab) => {
              const selected = focusMetric === tab.id;
              return (
                <button
                  key={tab.id}
                  type="button"
                  role="tab"
                  aria-selected={selected}
                  onClick={() => setFocusMetric(tab.id)}
                  className={`px-3 py-1.5 min-h-[36px] text-xs font-medium rounded-md transition-colors cursor-pointer whitespace-nowrap ${
                    selected
                      ? 'bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-950 font-semibold'
                      : 'bg-slate-100 dark:bg-slate-900 text-slate-600 dark:text-slate-400'
                  }`}
                >
                  {tab.label}
                </button>
              );
            })}
          </div>
        </div>

        <div className="h-72 w-full min-w-0 rounded-lg bg-slate-50/80 dark:bg-slate-950/60 border border-slate-200/80 dark:border-slate-800 p-3">
          <ResponsiveContainer width="100%" height="100%" minWidth={0} debounce={100}>
            {focusMetric === 'combined' ? (
              <ComposedChart data={samples} margin={{ top: 10, right: 16, left: 0, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="rgba(148, 163, 184, 0.22)" />
                <XAxis
                  dataKey="timestampLabel"
                  tick={{ fontSize: 11, fill: '#64748b' }}
                  minTickGap={24}
                />
                <YAxis
                  yAxisId="clock"
                  domain={['dataMin - 120', 'dataMax + 80']}
                  tick={{ fontSize: 11, fill: '#65a30d' }}
                  width={56}
                />
                <YAxis
                  yAxisId="thermalVram"
                  orientation="right"
                  domain={[0, 95]}
                  tick={{ fontSize: 11, fill: '#d97706' }}
                  width={44}
                />
                <Tooltip
                  contentStyle={{
                    backgroundColor: '#0f172a',
                    borderColor: '#334155',
                    borderRadius: '8px',
                    fontSize: '12px',
                    color: '#f8fafc',
                  }}
                />
                <Legend wrapperStyle={{ fontSize: '12px' }} />
                <Area
                  yAxisId="clock"
                  type="monotone"
                  dataKey="coreClockMhz"
                  name="Core Clock (MHz)"
                  stroke="#65a30d"
                  fill="rgba(101, 163, 13, 0.16)"
                  strokeWidth={2}
                  isAnimationActive={false}
                />
                <Line
                  yAxisId="thermalVram"
                  type="monotone"
                  dataKey="tempC"
                  name="GPU Temp (°C)"
                  stroke="#d97706"
                  strokeWidth={2}
                  dot={false}
                  isAnimationActive={false}
                />
                <Line
                  yAxisId="thermalVram"
                  type="monotone"
                  dataKey="vramUsedGb"
                  name="VRAM Used (GB)"
                  stroke="#0284c7"
                  strokeWidth={2}
                  dot={false}
                  isAnimationActive={false}
                />
              </ComposedChart>
            ) : focusMetric === 'clocks' ? (
              <AreaChart data={samples} margin={{ top: 10, right: 16, left: 0, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="rgba(148, 163, 184, 0.22)" />
                <XAxis dataKey="timestampLabel" tick={{ fontSize: 11, fill: '#64748b' }} minTickGap={24} />
                <YAxis domain={['auto', 'auto']} tick={{ fontSize: 11, fill: '#64748b' }} width={58} />
                <Tooltip
                  contentStyle={{
                    backgroundColor: '#0f172a',
                    borderColor: '#334155',
                    borderRadius: '8px',
                    fontSize: '12px',
                    color: '#f8fafc',
                  }}
                />
                <Legend wrapperStyle={{ fontSize: '12px' }} />
                <Area
                  type="monotone"
                  dataKey="coreClockMhz"
                  name="Core Boost Clock (MHz)"
                  stroke="#65a30d"
                  fill="rgba(101, 163, 13, 0.2)"
                  strokeWidth={2}
                  isAnimationActive={false}
                />
                <Area
                  type="monotone"
                  dataKey="memoryClockMhz"
                  name="VRAM Clock (MHz)"
                  stroke="#0284c7"
                  fill="rgba(2, 132, 199, 0.12)"
                  strokeWidth={2}
                  isAnimationActive={false}
                />
              </AreaChart>
            ) : focusMetric === 'temps' ? (
              <AreaChart data={samples} margin={{ top: 10, right: 16, left: 0, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="rgba(148, 163, 184, 0.22)" />
                <XAxis dataKey="timestampLabel" tick={{ fontSize: 11, fill: '#64748b' }} minTickGap={24} />
                <YAxis domain={[20, 95]} tick={{ fontSize: 11, fill: '#64748b' }} width={46} />
                <Tooltip
                  contentStyle={{
                    backgroundColor: '#0f172a',
                    borderColor: '#334155',
                    borderRadius: '8px',
                    fontSize: '12px',
                    color: '#f8fafc',
                  }}
                />
                <Legend wrapperStyle={{ fontSize: '12px' }} />
                <Area
                  type="monotone"
                  dataKey="tempC"
                  name="GPU Core Temp (°C)"
                  stroke="#d97706"
                  fill="rgba(217, 119, 6, 0.18)"
                  strokeWidth={2}
                  isAnimationActive={false}
                />
                <Area
                  type="monotone"
                  dataKey="hotspotTempC"
                  name="Hotspot Junction (°C)"
                  stroke="#dc2626"
                  fill="rgba(220, 38, 38, 0.1)"
                  strokeWidth={2}
                  isAnimationActive={false}
                />
              </AreaChart>
            ) : (
              <AreaChart data={samples} margin={{ top: 10, right: 16, left: 0, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="rgba(148, 163, 184, 0.22)" />
                <XAxis dataKey="timestampLabel" tick={{ fontSize: 11, fill: '#64748b' }} minTickGap={24} />
                <YAxis domain={[0, vramAxisMax]} tick={{ fontSize: 11, fill: '#64748b' }} width={46} />
                <Tooltip
                  contentStyle={{
                    backgroundColor: '#0f172a',
                    borderColor: '#334155',
                    borderRadius: '8px',
                    fontSize: '12px',
                    color: '#f8fafc',
                  }}
                />
                <Legend wrapperStyle={{ fontSize: '12px' }} />
                <Area
                  type="monotone"
                  dataKey="vramUsedGb"
                  name={`Allocated VRAM (of ${totalVramGb} GB)`}
                  stroke="#0284c7"
                  fill="rgba(2, 132, 199, 0.2)"
                  strokeWidth={2}
                  isAnimationActive={false}
                />
              </AreaChart>
            )}
          </ResponsiveContainer>
        </div>
      </section>

      {/* Dedicated 3-Chart Breakdown + Active Driver & Neural Summary */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
        <section className="lg:col-span-7 rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 className="font-display text-sm font-bold text-slate-900 dark:text-slate-100">
              Synchronized Subsystem Telemetry (VRAM &amp; Thermal Stability)
            </h2>
            <span className="text-xs font-mono tabular-nums text-slate-500 dark:text-slate-400">
              {peakClockMhz != null ? `Peak ${peakClockMhz} MHz` : 'Peak --'}
            </span>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
            <div className="space-y-1.5">
              <div className="text-xs font-medium text-slate-600 dark:text-slate-300 tabular-nums">
                Temperature Trend ({latest ? `${latest.tempC} °C` : '--'})
              </div>
              <div className="h-36 w-full min-w-0 rounded-lg bg-slate-50 dark:bg-slate-950/60 border border-slate-200/70 dark:border-slate-800 p-2">
                <ResponsiveContainer width="100%" height="100%" minWidth={0} debounce={100}>
                  <AreaChart data={samples}>
                    <XAxis dataKey="timestampLabel" hide />
                    <YAxis domain={[20, 95]} hide />
                    <Area
                      type="monotone"
                      dataKey="tempC"
                      stroke="#d97706"
                      fill="rgba(217, 119, 6, 0.18)"
                      strokeWidth={2}
                      isAnimationActive={false}
                    />
                  </AreaChart>
                </ResponsiveContainer>
              </div>
            </div>

            <div className="space-y-1.5">
              <div className="text-xs font-medium text-slate-600 dark:text-slate-300 tabular-nums">
                VRAM Allocation Trend ({latest ? latest.vramUsedGb : '--'} / {totalVramGb} GB)
              </div>
              <div className="h-36 w-full min-w-0 rounded-lg bg-slate-50 dark:bg-slate-950/60 border border-slate-200/70 dark:border-slate-800 p-2">
                <ResponsiveContainer width="100%" height="100%" minWidth={0} debounce={100}>
                  <AreaChart data={samples}>
                    <XAxis dataKey="timestampLabel" hide />
                    <YAxis domain={[0, vramAxisMax]} hide />
                    <Area
                      type="monotone"
                      dataKey="vramUsedGb"
                      stroke="#0284c7"
                      fill="rgba(2, 132, 199, 0.2)"
                      strokeWidth={2}
                      isAnimationActive={false}
                    />
                  </AreaChart>
                </ResponsiveContainer>
              </div>
            </div>
          </div>
        </section>

        <section className="lg:col-span-5 rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-3">
          <div className="flex items-center justify-between gap-2">
            <h2 className="font-display text-sm font-bold text-slate-900 dark:text-slate-100">
              Active Driver &amp; DLSS Override Summary
            </h2>
            <button
              type="button"
              onClick={onOpenOverlaySettings}
              className="inline-flex items-center gap-1 text-xs font-semibold text-lime-700 dark:text-lime-400 hover:underline cursor-pointer"
            >
              <Settings2 className="w-3.5 h-3.5" aria-hidden="true" />
              <span>Overlay Settings</span>
            </button>
          </div>

          <div className="divide-y divide-slate-200/80 dark:divide-slate-800 text-xs">
            <div className="py-2.5 flex items-center justify-between">
              <span className="text-slate-500 dark:text-slate-400">Active DRS Overrides</span>
              <span className="font-mono font-semibold tabular-nums text-slate-900 dark:text-white">
                {totalDrsOverrides} parameters across {games.length} profiles
              </span>
            </div>
            <div className="py-2.5 flex items-center justify-between">
              <span className="text-slate-500 dark:text-slate-400">DLSS 5 Installed &amp; Active</span>
              <span className="font-mono font-semibold tabular-nums text-slate-900 dark:text-white">
                {dlss5ActiveGames.length} of {games.length} games
              </span>
            </div>
            <div className="py-2.5 flex items-center justify-between">
              <span className="text-slate-500 dark:text-slate-400">Hardware Optical Flow FG</span>
              <span className="font-mono font-semibold text-slate-900 dark:text-white">
                {activeGpu.supportsHardwareOpticalFlowFg ? 'Supported' : 'Requires Nexus #222 Bridge'}
              </span>
            </div>
            <div className="py-2.5 flex items-center justify-between">
              <span className="text-slate-500 dark:text-slate-400">Multi-Frame Generation (3x/4x)</span>
              <span className="font-mono font-semibold text-slate-900 dark:text-white">
                {activeGpu.supportsMultiFrameGen ? 'Supported (RTX 50 Series)' : 'Not Supported on Series'}
              </span>
            </div>
          </div>
        </section>
      </div>
    </div>
  );
};
