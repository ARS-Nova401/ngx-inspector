import React, { useState } from 'react';
import {
  Activity,
  CheckCircle2,
  Cpu,
  Layers,
  Monitor,
  RefreshCw,
  ShieldCheck,
  SlidersHorizontal,
  X,
} from 'lucide-react';
import { BUILD_INFO } from '../data/buildInfo';
import { RTX_GPU_DATABASE } from '../data/catalog';
import type {
  AeroEffectLevel,
  DarkThemeVariant,
  DpiMode,
  DistributionMode,
  ModDependencyRecord,
  RtxGpuSpec,
  ThemeMode,
  ViewComplexity,
} from '../types/domain';
import { fetchUpstreamGithubDependencies } from '../utils/dlss5Engine';
import type { ComputedDpiLayout } from '../utils/dpiAndNip';

interface OnboardingModalProps {
  theme: ThemeMode;
  darkVariant: DarkThemeVariant;
  aeroEffect: AeroEffectLevel;
  dpi: ComputedDpiLayout;
  viewComplexity: ViewComplexity;
  selectedGpuId: RtxGpuSpec['id'];
  detectedGpuAdapterName: string;
  gpuPresetOptionalEnabled: boolean;
  distributionMode: DistributionMode;
  showDlssOverlay: boolean;
  showPerfOverlay: boolean;
  weeklyDlssAutoUpdate: boolean;
  dependencies: ModDependencyRecord[];
  onSetTheme: (theme: ThemeMode) => void;
  onSetDarkVariant: (variant: DarkThemeVariant) => void;
  onSetAeroEffect: (effect: AeroEffectLevel) => void;
  onSetDpiMode: (mode: DpiMode) => void;
  onSetViewComplexity: (complexity: ViewComplexity) => void;
  onSetSelectedGpu: (gpuId: RtxGpuSpec['id']) => void;
  onSetGpuPresetOptional: (enabled: boolean) => void;
  onSetDistributionMode: (mode: DistributionMode) => void;
  onSetShowDlssOverlay: (visible: boolean) => void;
  onSetShowPerfOverlay: (visible: boolean) => void;
  onSetWeeklyDlssAutoUpdate: (enabled: boolean) => void;
  onInstallAllDependencies: () => void;
  onSyncUpstreamDependencies: (resolvedTagsByRepo: Record<string, string>) => void;
  onCompleteOrSkip: () => void;
}

export const OnboardingModal: React.FC<OnboardingModalProps> = ({
  theme,
  darkVariant,
  aeroEffect,
  dpi,
  viewComplexity,
  selectedGpuId,
  detectedGpuAdapterName,
  gpuPresetOptionalEnabled,
  distributionMode,
  showDlssOverlay,
  showPerfOverlay,
  weeklyDlssAutoUpdate,
  dependencies,
  onSetTheme,
  onSetDarkVariant,
  onSetAeroEffect,
  onSetDpiMode,
  onSetViewComplexity,
  onSetSelectedGpu,
  onSetGpuPresetOptional,
  onSetDistributionMode,
  onSetShowDlssOverlay,
  onSetShowPerfOverlay,
  onSetWeeklyDlssAutoUpdate,
  onInstallAllDependencies,
  onSyncUpstreamDependencies,
  onCompleteOrSkip,
}) => {
  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [syncingDeps, setSyncingDeps] = useState(false);

  const missingDepsCount = dependencies.filter((d) => !d.installed).length;

  const handleFetchFromGithub = async () => {
    setSyncingDeps(true);
    const resolved = await fetchUpstreamGithubDependencies(dependencies);
    onSyncUpstreamDependencies(resolved);
    setSyncingDeps(false);
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="onboarding-title"
      className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/70 backdrop-blur-xs overflow-y-auto"
    >
      <div className="w-full max-w-3xl rounded-2xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 shadow-xl overflow-hidden my-auto">
        {/* Top Modal Header with Immediate Skip */}
        <div className="px-6 py-4 border-b border-slate-200 dark:border-slate-800 flex items-center justify-between gap-4">
          <div className="space-y-0.5">
            <div className="text-xs font-medium text-slate-500 dark:text-slate-400 tabular-nums">
              {BUILD_INFO.displayVersion} ({BUILD_INFO.channel}) · Step {step} of 3
            </div>
            <h2
              id="onboarding-title"
              className="font-display text-lg sm:text-xl font-bold text-slate-900 dark:text-slate-100"
            >
              {step === 1
                ? `Welcome to ${BUILD_INFO.appName}`
                : step === 2
                  ? 'Quick Settings Run-Down'
                  : 'Dependencies & Weekly DLSS Sync'}
            </h2>
          </div>

          <button
            type="button"
            onClick={onCompleteOrSkip}
            className="inline-flex items-center gap-1.5 px-3 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer shrink-0 whitespace-nowrap"
          >
            <span>Skip Walkthrough</span>
            <X className="w-3.5 h-3.5" aria-hidden="true" />
          </button>
        </div>

        {/* Step Body */}
        <div className="p-6 space-y-5 max-h-[72vh] overflow-y-auto">
          {step === 1 && (
            <div className="space-y-4">
              <p className="text-sm text-slate-600 dark:text-slate-300 leading-relaxed">
                Manage per-game NVIDIA driver settings, official DLSS versions, DLSS 5 Neural
                Rendering injection, and live GPU hardware telemetry from a single lightweight
                interface.
              </p>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5">
                <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 bg-slate-50/70 dark:bg-slate-950/50 space-y-1.5">
                  <div className="flex items-center gap-2 font-display text-sm font-bold">
                    <SlidersHorizontal className="w-4 h-4 text-lime-600 dark:text-lime-400 shrink-0" aria-hidden="true" />
                    <span>01. Per-Executable Driver Profiles</span>
                  </div>
                  <p className="text-xs text-slate-600 dark:text-slate-400 leading-relaxed">
                    Auto-scans Steam, Epic, Xbox, Battle.net, and GOG folders. Tune resolution,
                    V-Sync, G-SYNC, and AA in Basic or Advanced hex modes with .nip import/export.
                  </p>
                </div>

                <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 bg-slate-50/70 dark:bg-slate-950/50 space-y-1.5">
                  <div className="flex items-center gap-2 font-display text-sm font-bold">
                    <Layers className="w-4 h-4 text-lime-600 dark:text-lime-400 shrink-0" aria-hidden="true" />
                    <span>02. Install &amp; Restore DLSS 5 Neural</span>
                  </div>
                  <p className="text-xs text-slate-600 dark:text-slate-400 leading-relaxed">
                    Dedicated DLSS 5 Studio installs RenoDX, OptiScaler, or DLSS5-Feeder +
                    LumeniteFX per API, and cleanly uninstalls to restore any game to its original
                    vanilla state.
                  </p>
                </div>

                <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 bg-slate-50/70 dark:bg-slate-950/50 space-y-1.5">
                  <div className="flex items-center gap-2 font-display text-sm font-bold">
                    <ShieldCheck className="w-4 h-4 text-lime-600 dark:text-lime-400 shrink-0" aria-hidden="true" />
                    <span>03. Non-Destructive Weekly Updates</span>
                  </div>
                  <p className="text-xs text-slate-600 dark:text-slate-400 leading-relaxed">
                    Checks official <code className="font-mono">NVIDIA/DLSS/releases</code> weekly.
                    Pressing Update swaps solely the newer DLSS binaries without altering your
                    custom game settings.
                  </p>
                </div>

                <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 bg-slate-50/70 dark:bg-slate-950/50 space-y-1.5">
                  <div className="flex items-center gap-2 font-display text-sm font-bold">
                    <Activity className="w-4 h-4 text-lime-600 dark:text-lime-400 shrink-0" aria-hidden="true" />
                    <span>04. Real-Time GPU &amp; DLSS Overlays</span>
                  </div>
                  <p className="text-xs text-slate-600 dark:text-slate-400 leading-relaxed">
                    Track live GPU clock speeds, temperatures, and VRAM usage over time via
                    Recharts, plus a toggleable DLSS Override indicator overlay.
                  </p>
                </div>
              </div>
            </div>
          )}

          {step === 2 && (
            <div className="space-y-4">
              <p className="text-xs text-slate-600 dark:text-slate-400">
                Configure your core preferences right now—you can adjust any of these later in
                Settings.
              </p>

              {/* Row 1: Theme + Aero + DPI */}
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 space-y-3">
                  <div className="flex items-center gap-2 text-xs font-bold">
                    <Monitor className="w-3.5 h-3.5 text-lime-600 dark:text-lime-400" aria-hidden="true" />
                    <span>Theme, Aero Glass &amp; Skill View</span>
                  </div>

                  <div className="grid grid-cols-2 gap-2">
                    <button
                      type="button"
                      aria-pressed={theme === 'light'}
                      onClick={() => onSetTheme('light')}
                      className={`py-2 min-h-[38px] text-xs font-semibold rounded-lg border cursor-pointer ${
                        theme === 'light'
                          ? 'bg-slate-900 text-white border-slate-900'
                          : 'border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-300'
                      }`}
                    >
                      Light Mode
                    </button>
                    <button
                      type="button"
                      aria-pressed={theme === 'dark'}
                      onClick={() => onSetTheme('dark')}
                      className={`py-2 min-h-[38px] text-xs font-semibold rounded-lg border cursor-pointer ${
                        theme === 'dark'
                          ? 'bg-slate-100 text-slate-950 border-slate-100'
                          : 'border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-300'
                      }`}
                    >
                      Dark Mode
                    </button>
                  </div>

                  {theme === 'dark' && (
                    <div className="grid grid-cols-3 gap-1.5">
                      {(
                        [
                          { id: 'obsidian', label: 'Obsidian' },
                          { id: 'slate', label: 'Aero Slate' },
                          { id: 'graphite', label: 'Graphite' },
                        ] as const
                      ).map((v) => (
                        <button
                          key={v.id}
                          type="button"
                          aria-pressed={darkVariant === v.id}
                          onClick={() => onSetDarkVariant(v.id)}
                          className={`py-1.5 min-h-[34px] text-xs rounded-md border cursor-pointer ${
                            darkVariant === v.id
                              ? 'border-lime-500 bg-lime-950/40 text-lime-300 font-semibold'
                              : 'border-slate-800 text-slate-400'
                          }`}
                        >
                          {v.label}
                        </button>
                      ))}
                    </div>
                  )}

                  <div className="grid grid-cols-2 gap-2 pt-1">
                    <button
                      type="button"
                      aria-pressed={viewComplexity === 'basic'}
                      onClick={() => onSetViewComplexity('basic')}
                      className={`py-2 min-h-[36px] text-xs font-medium rounded-lg border cursor-pointer ${
                        viewComplexity === 'basic'
                          ? 'border-lime-600 bg-lime-50 dark:bg-lime-950/35 text-lime-800 dark:text-lime-300 font-semibold'
                          : 'border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-400'
                      }`}
                    >
                      Basic View
                    </button>
                    <button
                      type="button"
                      aria-pressed={viewComplexity === 'advanced'}
                      onClick={() => onSetViewComplexity('advanced')}
                      className={`py-2 min-h-[36px] text-xs font-medium rounded-lg border cursor-pointer ${
                        viewComplexity === 'advanced'
                          ? 'border-lime-600 bg-lime-50 dark:bg-lime-950/35 text-lime-800 dark:text-lime-300 font-semibold'
                          : 'border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-400'
                      }`}
                    >
                      Advanced Hex View
                    </button>
                  </div>
                </div>

                {/* High-DPI + Windows Aero + Portable Mode */}
                <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 space-y-3">
                  <div className="text-xs font-bold">
                    High-DPI Scaling &amp; Windows Footprint
                  </div>
                  <div className="grid grid-cols-3 gap-1.5">
                    {(['auto', 100, 125, 150] as const).map((preset) => (
                      <button
                        key={String(preset)}
                        type="button"
                        aria-pressed={dpi.mode === preset}
                        onClick={() => onSetDpiMode(preset)}
                        className={`py-1.5 min-h-[36px] text-xs rounded-lg border tabular-nums cursor-pointer ${
                          dpi.mode === preset
                            ? 'bg-lime-700 dark:bg-lime-600 border-lime-700 dark:border-lime-500 text-white dark:text-slate-950 font-semibold'
                            : 'border-slate-200 dark:border-slate-800 text-slate-700 dark:text-slate-300'
                        }`}
                      >
                        {preset === 'auto' ? `Auto (${dpi.autoDetectedScale}%)` : `${preset}%`}
                      </button>
                    ))}
                    <button
                      type="button"
                      aria-pressed={aeroEffect === 'mica'}
                      onClick={() => onSetAeroEffect(aeroEffect === 'mica' ? 'off' : 'mica')}
                      className={`col-span-2 py-1.5 min-h-[36px] text-xs rounded-lg border cursor-pointer ${
                        aeroEffect !== 'off'
                          ? 'border-lime-600 bg-lime-50 dark:bg-lime-950/35 text-lime-800 dark:text-lime-300 font-semibold'
                          : 'border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-400'
                      }`}
                    >
                      {aeroEffect !== 'off' ? 'Aero Mica Glass: On' : 'Aero Glass: Off'}
                    </button>
                  </div>

                  <div className="grid grid-cols-2 gap-2 pt-1">
                    <button
                      type="button"
                      aria-pressed={distributionMode === 'portable'}
                      onClick={() => onSetDistributionMode('portable')}
                      className={`py-2 px-2.5 min-h-[38px] text-xs rounded-lg border cursor-pointer ${
                        distributionMode === 'portable'
                          ? 'border-lime-600 bg-lime-50 dark:bg-lime-950/35 text-lime-800 dark:text-lime-300 font-semibold'
                          : 'border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-400'
                      }`}
                    >
                      Portable .exe
                    </button>
                    <button
                      type="button"
                      aria-pressed={distributionMode === 'installer'}
                      onClick={() => onSetDistributionMode('installer')}
                      className={`py-2 px-2.5 min-h-[38px] text-xs rounded-lg border cursor-pointer ${
                        distributionMode === 'installer'
                          ? 'border-lime-600 bg-lime-50 dark:bg-lime-950/35 text-lime-800 dark:text-lime-300 font-semibold'
                          : 'border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-400'
                      }`}
                    >
                      Windows Installer
                    </button>
                  </div>
                </div>
              </div>

              {/* Row 2: Broad RTX GPU Series (Auto-Detected) + Optional Profile Toggle */}
              <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 space-y-3">
                <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-2">
                  <div>
                    <div className="flex items-center gap-2 text-xs font-bold">
                      <Cpu className="w-3.5 h-3.5 text-lime-600 dark:text-lime-400" aria-hidden="true" />
                      <span>Installed RTX GPU Series (Auto-Selected)</span>
                    </div>
                    <p className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5">
                      Detected hardware: {detectedGpuAdapterName}
                    </p>
                  </div>

                  <button
                    type="button"
                    aria-pressed={gpuPresetOptionalEnabled}
                    onClick={() => onSetGpuPresetOptional(!gpuPresetOptionalEnabled)}
                    className={`px-3 py-1.5 min-h-[36px] text-xs font-semibold rounded-lg border cursor-pointer whitespace-nowrap ${
                      gpuPresetOptionalEnabled
                        ? 'bg-lime-700 dark:bg-lime-600 border-lime-700 dark:border-lime-500 text-white dark:text-slate-950'
                        : 'border-slate-300 dark:border-slate-700 text-slate-700 dark:text-slate-300'
                    }`}
                  >
                    {gpuPresetOptionalEnabled
                      ? 'GPU Series Preset: Enabled'
                      : 'GPU Preset Off (Manual Scaling)'}
                  </button>
                </div>

                <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
                  {RTX_GPU_DATABASE.map((gpu) => {
                    const selected = gpu.id === selectedGpuId;
                    return (
                      <button
                        key={gpu.id}
                        type="button"
                        aria-pressed={selected}
                        onClick={() => onSetSelectedGpu(gpu.id)}
                        className={`p-3 rounded-lg border text-left cursor-pointer ${
                          selected
                            ? 'border-lime-600 dark:border-lime-500 bg-lime-50/50 dark:bg-lime-950/25'
                            : 'border-slate-200 dark:border-slate-800'
                        }`}
                      >
                        <div className="text-xs font-bold">{gpu.series} Series</div>
                        <div className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5">
                          {gpu.architecture} · {gpu.recommendedUpscaler}
                        </div>
                      </button>
                    );
                  })}
                </div>
              </div>

              {/* Row 3: HUD Overlay Toggles */}
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <button
                  type="button"
                  aria-pressed={showDlssOverlay}
                  onClick={() => onSetShowDlssOverlay(!showDlssOverlay)}
                  className={`p-3.5 rounded-xl border text-left cursor-pointer flex items-center justify-between gap-3 ${
                    showDlssOverlay
                      ? 'border-lime-600 bg-lime-50/40 dark:bg-lime-950/25'
                      : 'border-slate-200 dark:border-slate-800'
                  }`}
                >
                  <div>
                    <div className="text-xs font-bold">DLSS Override Status Overlay</div>
                    <div className="text-[11px] text-slate-500 dark:text-slate-400">
                      Small corner indicator when DLSS override is active
                    </div>
                  </div>
                  <span
                    className={`text-xs font-semibold shrink-0 ${
                      showDlssOverlay
                        ? 'text-lime-700 dark:text-lime-400'
                        : 'text-slate-500 dark:text-slate-400'
                    }`}
                  >
                    {showDlssOverlay ? 'Shown' : 'Hidden'}
                  </span>
                </button>

                <button
                  type="button"
                  aria-pressed={showPerfOverlay}
                  onClick={() => onSetShowPerfOverlay(!showPerfOverlay)}
                  className={`p-3.5 rounded-xl border text-left cursor-pointer flex items-center justify-between gap-3 ${
                    showPerfOverlay
                      ? 'border-lime-600 bg-lime-50/40 dark:bg-lime-950/25'
                      : 'border-slate-200 dark:border-slate-800'
                  }`}
                >
                  <div>
                    <div className="text-xs font-bold">Mini Hardware Telemetry HUD</div>
                    <div className="text-[11px] text-slate-500 dark:text-slate-400">
                      Floating Clock, Temp &amp; VRAM readout outside Monitor
                    </div>
                  </div>
                  <span
                    className={`text-xs font-semibold shrink-0 ${
                      showPerfOverlay
                        ? 'text-lime-700 dark:text-lime-400'
                        : 'text-slate-500 dark:text-slate-400'
                    }`}
                  >
                    {showPerfOverlay ? 'Shown' : 'Hidden'}
                  </span>
                </button>
              </div>
            </div>
          )}

          {step === 3 && (
            <div className="space-y-4">
              <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 p-4 rounded-xl border border-slate-200 dark:border-slate-800 bg-slate-50/70 dark:bg-slate-950/50">
                <div>
                  <div className="text-xs font-bold">
                    Weekly Official NVIDIA/DLSS Release Check
                  </div>
                  <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
                    Checks <code className="font-mono">github.com/NVIDIA/DLSS/releases</code> once a
                    week and updates binaries without touching your game settings.
                  </p>
                </div>
                <button
                  type="button"
                  aria-pressed={weeklyDlssAutoUpdate}
                  onClick={() => onSetWeeklyDlssAutoUpdate(!weeklyDlssAutoUpdate)}
                  className={`px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg border cursor-pointer shrink-0 ${
                    weeklyDlssAutoUpdate
                      ? 'bg-lime-700 dark:bg-lime-600 border-lime-700 text-white dark:text-slate-950'
                      : 'border-slate-300 dark:border-slate-700 text-slate-700 dark:text-slate-300'
                  }`}
                >
                  {weeklyDlssAutoUpdate ? 'Weekly Check: On' : 'Weekly Check: Off'}
                </button>
              </div>

              <div className="space-y-2">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h3 className="text-xs font-bold">
                      Upstream GitHub Dependencies ({dependencies.length - missingDepsCount}/{dependencies.length} Ready)
                    </h3>
                    <p className="text-[11px] text-slate-500 dark:text-slate-400">
                      Zero bundled DLLs in repo — fetched directly from upstream GitHub projects on your PC.
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      disabled={syncingDeps}
                      onClick={handleFetchFromGithub}
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[34px] text-xs font-semibold rounded-lg bg-lime-700 dark:bg-lime-600 text-white dark:text-slate-950 disabled:opacity-50 cursor-pointer"
                    >
                      <RefreshCw
                        className={`w-3 h-3 ${syncingDeps ? 'animate-spin' : ''}`}
                        aria-hidden="true"
                      />
                      <span>{syncingDeps ? 'Fetching...' : 'Fetch Latest from GitHub'}</span>
                    </button>
                    {missingDepsCount > 0 && (
                      <button
                        type="button"
                        onClick={onInstallAllDependencies}
                        className="text-xs font-semibold text-lime-700 dark:text-lime-400 hover:underline cursor-pointer"
                      >
                        Quick Stage
                      </button>
                    )}
                  </div>
                </div>

                <div className="rounded-xl border border-slate-200 dark:border-slate-800 divide-y divide-slate-200/80 dark:divide-slate-800">
                  {dependencies.map((dep) => (
                    <div
                      key={dep.id}
                      className="px-4 py-2.5 flex items-center justify-between gap-3 text-xs"
                    >
                      <div className="min-w-0">
                        <span className="font-semibold text-slate-900 dark:text-slate-100">
                          {dep.name}
                        </span>
                        <span className="text-slate-500 dark:text-slate-400 font-mono ml-2">
                          {dep.version} ({dep.githubRepo})
                        </span>
                      </div>
                      <span className="inline-flex items-center gap-1 font-semibold text-lime-700 dark:text-lime-400 shrink-0">
                        <CheckCircle2 className="w-3.5 h-3.5" aria-hidden="true" />
                        <span>{dep.installed ? 'Present' : 'Missing'}</span>
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          )}
        </div>

        {/* Modal Footer */}
        <div className="px-6 py-4 border-t border-slate-200 dark:border-slate-800 bg-slate-50/70 dark:bg-slate-950/50 flex items-center justify-between gap-3">
          <button
            type="button"
            onClick={onCompleteOrSkip}
            className="text-xs font-medium text-slate-500 hover:text-slate-900 dark:text-slate-400 dark:hover:text-white min-h-[40px] px-2 cursor-pointer"
          >
            Skip &amp; Use Defaults
          </button>

          <div className="flex items-center gap-2.5">
            {step > 1 && (
              <button
                type="button"
                onClick={() => setStep((s) => (s === 3 ? 2 : 1))}
                className="px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-700 text-slate-800 dark:text-slate-200 cursor-pointer"
              >
                Back
              </button>
            )}
            {step < 3 ? (
              <button
                type="button"
                onClick={() => setStep((s) => (s === 1 ? 2 : 3))}
                className="px-5 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 text-white dark:text-slate-950 cursor-pointer"
              >
                {step === 1 ? 'Configure Quick Settings →' : 'Verify Dependencies →'}
              </button>
            ) : (
              <button
                type="button"
                onClick={onCompleteOrSkip}
                className="px-5 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 text-white dark:text-slate-950 cursor-pointer"
              >
                Finish &amp; Open Library
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
