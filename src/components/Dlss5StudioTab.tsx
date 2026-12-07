import React, { useEffect, useState } from 'react';
import {
  AlertTriangle,
  ArrowLeftRight,
  CheckCircle2,
  Cpu,
  Download,
  ExternalLink,
  FolderSearch,
  HardDriveDownload,
  Keyboard,
  Lock,
  Play,
  RefreshCw,
  RotateCcw,
  ShieldAlert,
  Unlock,
} from 'lucide-react';
import type { Dlss5InstallProgressEvent } from '../utils/desktopBridge';
import type {
  Dlss5StackId,
  DlssVersionRecord,
  GameDlss5Settings,
  GameProfile,
  ModDependencyRecord,
  NeuralModelScale,
  Nexus222FgMode,
  RtxGpuSpec,
  UpscalerMode,
} from '../types/domain';
import {
  deriveThreePartGameStatus,
  describeFileChanges,
} from '../utils/diagnosticsAndStatus';
import {
  compareVersionStrings,
  DLSS5_MOD_STACKS,
  evaluateGpuForDlss5,
  getApiStackGuidance,
  getMissingStackDependencies,
  isMultiplayerInjectionLocked,
  MULTIPLAYER_CONFIRMATION_PHRASE,
  verifyMultiplayerUnlockGate,
} from '../utils/dlss5Engine';

interface Dlss5StudioTabProps {
  game: GameProfile;
  activeGpu: RtxGpuSpec;
  gpuPresetOptionalEnabled: boolean;
  dlssCatalog: DlssVersionRecord[];
  dependencies: ModDependencyRecord[];
  controlHeightPx: number;
  isDesktop: boolean;
  isInstalling?: boolean;
  installProgress?: Dlss5InstallProgressEvent | null;
  onUpdateDlss5: (patch: Partial<GameDlss5Settings>) => void;
  onInstallDlss5: () => void;
  onUninstallDlss5: (resetDriverDrs?: boolean) => Promise<boolean> | boolean | void;
  onVerifyDiskStatus?: () => void;
  onLaunchGame?: (preferDirectExe?: boolean) => void;
  onUpdateGameDlssVersionsOnly: () => void;
  onApplyGpuOptimal: () => void;
  onSetGpuPresetOptional: (enabled: boolean) => void;
  onInstallAllDependencies: () => void;
  onForceDisableDriverAa: () => void;
  onOpenDlssDownloads: () => void;
  onInspectGameDlssVersions?: () => Promise<void> | void;
  onSwapGameDlssDlls?: (
    srVersion?: string | null,
    fgVersion?: string | null,
    rrVersion?: string | null,
  ) => Promise<string | null>;
  onRestoreGameDlssDlls?: () => Promise<string | null>;
}

const REFERENCE_MATRIX_ROWS = [
  {
    key: 'dx12_native',
    typeLabel: 'DirectX 12 + Native DLSS',
    stackLabel: 'RenoDX (via ReShade Add-on) or OptiScaler',
    notes: 'Easiest & most stable. Hooks directly into existing DLSS motion vectors and depth buffers.',
  },
  {
    key: 'dx12_no_dlss',
    typeLabel: 'DirectX 12 (No DLSS)',
    stackLabel: 'DLSS5-Feeder + LumeniteFX / ReShade',
    notes: 'Emulates DLSS calls and pulls depth/motion vectors through ReShade shaders so Neural Rendering can run.',
  },
  {
    key: 'dx11',
    typeLabel: 'DirectX 11 (With or Without DLSS)',
    stackLabel: 'OptiScaler (DX12 Bridge) or dlss5-dx11-bridge',
    notes: 'Translates DX11 calls to DX12 on the fly. Turn off in-game MSAA/SSAA so ReShade can read the depth buffer.',
  },
  {
    key: 'vulkan',
    typeLabel: 'Vulkan',
    stackLabel: 'OptiScaler (DX12 Bridge) or DLSS5-Feeder',
    notes: 'Hit-or-miss. Requires bridging Vulkan to DX12 or feeding optical flow via ReShade; works in some titles and emulators (like RPCS3) but crashes in others.',
  },
  {
    key: 'dx9_10',
    typeLabel: 'Legacy DirectX 9 / 10',
    stackLabel: 'GITC + Lumenite TRAA or DXVK + DLSS5-Feeder',
    notes: 'Requires wrapping older DX calls first (e.g., via DXVK) or using community wrappers like GITC that hook ReShade motion vectors without native DLSS.',
  },
];

const NEURAL_SCALES: NeuralModelScale[] = [50, 67, 75, 85, 100];
const UPSCALER_MODES: UpscalerMode[] = [
  'DLSS Performance',
  'DLSS Balanced',
  'DLSS Quality',
  'DLAA',
];

const FG_OPTIONS: { value: Nexus222FgMode; label: string }[] = [
  { value: 'off', label: 'Off (No Frame Generation)' },
  { value: 'native_2x', label: 'Hardware Optical Flow 2x (RTX 40 / 50 Series)' },
  { value: 'nexus222_fsr3_bridge', label: 'Nexus Mods #222 Universal FG Bridge (RTX 30 / 40 / 50)' },
  { value: 'nexus222_low_latency', label: 'Nexus Mods #222 Low-Latency Pacing Profile' },
  { value: 'blackwell_mfg_3x', label: 'Blackwell 3x Multi-Frame Generation (RTX 50 Series)' },
  { value: 'blackwell_mfg_4x', label: 'Blackwell 4x Multi-Frame Generation (RTX 50 Series)' },
];

const INSTALL_WORKFLOW_STEPS = [
  {
    step: 1,
    title: '01. Inspect Executable & PE',
    summary: 'Detects x64 vs x86 bitness, graphics API imports, and pre-existing DLSS 5 hooks.',
  },
  {
    step: 2,
    title: '02. Sync Upstream Runtimes',
    summary: 'Auto-downloads missing ReShade, Feeder/OptiScaler, and NVIDIA DLSS DLLs.',
  },
  {
    step: 3,
    title: '03. Back Up Vanilla Files',
    summary: 'Preserves original game DLLs and configs for 1-click clean restoration.',
  },
  {
    step: 4,
    title: '04. Deploy Proxy & Neural Stack',
    summary: 'Stages dxgi.dll, add-ons, shaders, and nvngx_dlssnr.dll (plus host64 for x86 games).',
  },
  {
    step: 5,
    title: '05. Wire Active Presets',
    summary: 'Writes ReShadePreset.ini (DLSS5_Feed.fx active) and OptiScaler.ini ([DlssNr] Enabled=true).',
  },
  {
    step: 6,
    title: '06. Verify Disk Integrity',
    summary: 'Confirms every required proxy DLL, add-on, and neural runtime is present on disk.',
  },
];

export const Dlss5StudioTab: React.FC<Dlss5StudioTabProps> = ({
  game,
  activeGpu,
  gpuPresetOptionalEnabled,
  dlssCatalog,
  dependencies,
  controlHeightPx,
  isDesktop,
  isInstalling = false,
  installProgress = null,
  onUpdateDlss5,
  onInstallDlss5,
  onUninstallDlss5,
  onVerifyDiskStatus,
  onLaunchGame,
  onUpdateGameDlssVersionsOnly,
  onApplyGpuOptimal,
  onSetGpuPresetOptional,
  onInstallAllDependencies,
  onForceDisableDriverAa,
  onOpenDlssDownloads,
  onInspectGameDlssVersions,
  onSwapGameDlssDlls,
  onRestoreGameDlssDlls,
}) => {
  const [showUnlockDialog, setShowUnlockDialog] = useState(false);
  const [checkDllDetection, setCheckDllDetection] = useState(false);
  const [checkAccountBan, setCheckAccountBan] = useState(false);
  const [confirmPhrase, setConfirmPhrase] = useState('');

  const rrVersions = dlssCatalog.filter((v) => v.kind === 'dlss_rr');
  const [swapSrVer, setSwapSrVer] = useState<string>(
    () => game.detectedDlssVersions?.srVersion || game.dlss5.selectedDlssSrVersion || '',
  );
  const [swapFgVer, setSwapFgVer] = useState<string>(
    () => game.detectedDlssVersions?.fgVersion || game.dlss5.selectedDlssFgVersion || '',
  );
  const [swapRrVer, setSwapRrVer] = useState<string>(
    () => game.detectedDlssVersions?.rrVersion || rrVersions[0]?.version || '',
  );
  const [swapBusy, setSwapBusy] = useState(false);
  const [swapStatusNote, setSwapStatusNote] = useState<string | null>(null);

  useEffect(() => {
    setSwapSrVer(game.detectedDlssVersions?.srVersion || game.dlss5.selectedDlssSrVersion || '');
    setSwapFgVer(game.detectedDlssVersions?.fgVersion || game.dlss5.selectedDlssFgVersion || '');
    setSwapRrVer(game.detectedDlssVersions?.rrVersion || rrVersions[0]?.version || '');
    setSwapStatusNote(null);
  }, [game.id, game.detectedDlssVersions?.srVersion, game.detectedDlssVersions?.fgVersion, game.detectedDlssVersions?.rrVersion]);

  const locked = isMultiplayerInjectionLocked(
    game.isMultiplayer,
    game.dlss5.multiplayerOverrideUnlocked,
  );

  const guidance = getApiStackGuidance(game.api, game.hasNativeDlss);
  const activeStackSpec =
    DLSS5_MOD_STACKS[game.dlss5.overrideStack] ?? DLSS5_MOD_STACKS.dlss5_feeder_lumenite;
  const installedFiles = Array.isArray(game.dlss5.installedFiles)
    ? game.dlss5.installedFiles
    : [];
  const gpuAssessment = evaluateGpuForDlss5(
    activeGpu,
    game.dlss5,
    gpuPresetOptionalEnabled,
  );

  const requiredDeps = dependencies.filter((d) =>
    activeStackSpec.requiredDependencies.includes(d.id),
  );
  const missingDeps = getMissingStackDependencies(
    game.dlss5.overrideStack,
    dependencies,
  );

  const srVersions = dlssCatalog.filter((v) => v.kind === 'dlss_sr');
  const fgVersions = dlssCatalog.filter((v) => v.kind === 'dlss_fg');
  const neuralRuntimes = dlssCatalog.filter((v) => v.kind === 'dlss5_neural');
  const cachedDlssCount = dlssCatalog.filter(
    (v) =>
      v.cachedLocally &&
      (v.kind === 'dlss_sr' || v.kind === 'dlss_fg' || v.kind === 'dlss5_neural'),
  ).length;

  const threePart = deriveThreePartGameStatus(game);
  const drift = describeFileChanges(game.dlss5);
  const installStatus = threePart.filesInstalled.state;
  const isExternalInstall = installStatus === 'external_detected';
  const isIncompleteInstall = installStatus === 'incomplete';
  const isFilesChanged = installStatus === 'files_changed';
  const needsRepair = threePart.needsRepair;
  const autoPresetLocksControls = gpuPresetOptionalEnabled && !locked && !isInstalling;

  const section01DisabledReason = locked
    ? `Controls are disabled because Multiplayer Anti-Cheat Protection (${game.antiCheatName ?? 'Active Anti-Cheat'}) is locked. Use Multi-Step Safety Override above only for offline play.`
    : isInstalling
      ? 'Controls are temporarily locked while the 6-step installer stages files to the game folder.'
      : autoPresetLocksControls
        ? `Override Stack and scaling presets are managed automatically while Automatic Mode (${activeGpu.series} Series Preset) is enabled. Switch to Manual Mode to override stack or scaling.`
        : null;

  const installDisabledReason = locked
    ? `Disabled because online anti-cheat protection (${game.antiCheatName ?? 'Active Anti-Cheat'}) is locked.`
    : isInstalling
      ? 'Installation is currently running.'
      : !isDesktop && missingDeps.length > 0
        ? 'Click Pre-Fetch Packages Now below to cache required upstream packages in preview.'
        : null;
  const exeArchLabel =
    game.exeArchitecture === 'x86'
      ? '32-bit x86 (Uses 64-bit Neural Host Companion)'
      : '64-bit x64';
  const activeHotkeys =
    game.dlss5.inGameHotkeys && game.dlss5.inGameHotkeys.length > 0
      ? game.dlss5.inGameHotkeys
      : [
          'Alt + C — Toggle DLSS 5 Feeder Live Neural Menu',
          'Home — Toggle ReShade Overlay & Depth Buffer Inspector',
          ...(game.exeArchitecture === 'x86'
            ? []
            : ['Insert — Toggle OptiScaler Upscaler & Neural Menu']),
        ];

  // Check if a newer DLSS SR or Neural version exists in the catalog than currently selected on this game
  const newestCatalogSr = [...dlssCatalog]
    .filter((v) => v.kind === 'dlss_sr')
    .sort((a, b) => compareVersionStrings(b.version, a.version))[0];
  const newestCatalogNeural = [...dlssCatalog]
    .filter((v) => v.kind === 'dlss5_neural')
    .sort((a, b) => compareVersionStrings(b.version, a.version))[0];

  const hasNewerDlssAvailable =
    (newestCatalogSr &&
      compareVersionStrings(
        newestCatalogSr.version,
        game.dlss5.selectedDlssSrVersion,
      ) > 0) ||
    (newestCatalogNeural &&
      compareVersionStrings(
        newestCatalogNeural.version,
        game.dlss5.selectedDlssNeuralVersion,
      ) > 0);

  const activeMatrixRowKey =
    game.api === 'DX12' && game.hasNativeDlss
      ? 'dx12_native'
      : game.api === 'DX12'
        ? 'dx12_no_dlss'
        : game.api === 'DX11'
          ? 'dx11'
          : game.api === 'Vulkan'
            ? 'vulkan'
            : 'dx9_10';

  const canConfirmUnlock = verifyMultiplayerUnlockGate({
    understandDllDetection: checkDllDetection,
    understandAccountBanRisk: checkAccountBan,
    confirmationText: confirmPhrase,
  });

  const handleCompleteMultiplayerUnlock = (e: React.FormEvent) => {
    e.preventDefault();
    if (!canConfirmUnlock) return;
    onUpdateDlss5({ multiplayerOverrideUnlocked: true });
    setShowUnlockDialog(false);
    setCheckDllDetection(false);
    setCheckAccountBan(false);
    setConfirmPhrase('');
  };

  return (
    <div className="space-y-6">
      {/* 1. MULTIPLAYER ANTI-CHEAT SAFETY BLOCK */}
      {game.isMultiplayer && (
        <section
          aria-label="Multiplayer Anti-Cheat Protection"
          className={`p-5 rounded-xl border ${
            locked
              ? 'border-red-500/45 bg-red-50/70 dark:bg-red-950/25'
              : 'border-amber-500/45 bg-amber-50/70 dark:bg-amber-950/20'
          }`}
        >
          <div className="flex flex-col lg:flex-row lg:items-center justify-between gap-4">
            <div className="space-y-1.5 max-w-3xl">
              <div className="flex items-center gap-2 text-sm font-bold text-red-800 dark:text-red-300">
                <ShieldAlert className="w-4 h-4 shrink-0" aria-hidden="true" />
                <span>
                  {locked
                    ? `DLL Injection Blocked — Online Anti-Cheat Detected (${game.antiCheatName ?? 'Active Anti-Cheat'})`
                    : `Anti-Cheat Lock Overridden for ${game.title} — Proceed Strictly Offline`}
                </span>
              </div>
              <p className="text-xs text-slate-700 dark:text-slate-300 leading-relaxed">
                Injecting <code className="font-mono">dxgi.dll</code>, ReShade depth add-ons, or
                modified DLSS 5 neural libraries into multiplayer games violates Terms of Service
                and triggers automated bans in {game.antiCheatName ?? 'anti-cheat software'}.
              </p>
            </div>

            <div className="shrink-0">
              {locked ? (
                <button
                  type="button"
                  onClick={() => setShowUnlockDialog(true)}
                  className="inline-flex items-center gap-2 px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-red-600/50 bg-white dark:bg-slate-900 text-red-700 dark:text-red-300 hover:bg-red-50 dark:hover:bg-red-950/40 cursor-pointer whitespace-nowrap"
                >
                  <Unlock className="w-3.5 h-3.5" aria-hidden="true" />
                  <span>Multi-Step Safety Override...</span>
                </button>
              ) : (
                <button
                  type="button"
                  disabled={isInstalling}
                  onClick={async () => {
                    const ok = await onUninstallDlss5(false);
                    if (ok !== false) {
                      onUpdateDlss5({ multiplayerOverrideUnlocked: false, enabled: false });
                    }
                  }}
                  className="inline-flex items-center gap-2 px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-950 disabled:opacity-50 cursor-pointer whitespace-nowrap"
                >
                  <Lock className="w-3.5 h-3.5" aria-hidden="true" />
                  <span>Uninstall &amp; Re-Lock Anti-Cheat</span>
                </button>
              )}
            </div>
          </div>

          {showUnlockDialog && locked && (
            <form
              onSubmit={handleCompleteMultiplayerUnlock}
              className="mt-4 pt-4 border-t border-red-500/30 space-y-3"
            >
              <p className="text-xs font-semibold text-slate-900 dark:text-slate-100">
                Complete all 3 confirmation steps to unlock DLL &amp; DLSS 5 overrides for{' '}
                {game.title}:
              </p>

              <label className="flex items-start gap-2.5 text-xs text-slate-800 dark:text-slate-200 cursor-pointer">
                <input
                  type="checkbox"
                  checked={checkDllDetection}
                  onChange={(e) => setCheckDllDetection(e.target.checked)}
                  className="mt-0.5 rounded border-slate-400"
                />
                <span>
                  1. I understand that injecting <code className="font-mono">dxgi.dll</code>,
                  OptiScaler, RenoDX, or custom DLSS DLLs modifies the game process and breaks
                  online Terms of Service.
                </span>
              </label>

              <label className="flex items-start gap-2.5 text-xs text-slate-800 dark:text-slate-200 cursor-pointer">
                <input
                  type="checkbox"
                  checked={checkAccountBan}
                  onChange={(e) => setCheckAccountBan(e.target.checked)}
                  className="mt-0.5 rounded border-slate-400"
                />
                <span>
                  2. I accept full responsibility for potential permanent account bans from{' '}
                  {game.antiCheatName ?? 'anti-cheat systems'} and will only launch with anti-cheat
                  disabled / offline.
                </span>
              </label>

              <div className="space-y-1 max-w-md">
                <label
                  htmlFor="mp-confirm-phrase"
                  className="block text-xs font-medium text-slate-800 dark:text-slate-200"
                >
                  3. Type <code className="font-mono font-bold">{MULTIPLAYER_CONFIRMATION_PHRASE}</code>{' '}
                  to confirm:
                </label>
                <input
                  id="mp-confirm-phrase"
                  type="text"
                  value={confirmPhrase}
                  onChange={(e) => setConfirmPhrase(e.target.value)}
                  placeholder={MULTIPLAYER_CONFIRMATION_PHRASE}
                  className="w-full px-3 py-2 min-h-[40px] text-xs font-mono rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-300 dark:border-slate-700"
                />
              </div>

              <div className="flex items-center gap-2.5 pt-1">
                <button
                  type="submit"
                  disabled={!canConfirmUnlock}
                  className="px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-red-600 hover:bg-red-700 text-white disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer"
                >
                  Confirm &amp; Unlock Injection
                </button>
                <button
                  type="button"
                  onClick={() => setShowUnlockDialog(false)}
                  className="px-4 py-2 min-h-[40px] text-xs font-medium rounded-lg border border-slate-300 dark:border-slate-700 text-slate-700 dark:text-slate-300 cursor-pointer"
                >
                  Keep Protected
                </button>
              </div>
            </form>
          )}
        </section>
      )}

      {/* 2. SECTION 01 & SECTION 02: ALWAYS VISIBLE IN AUTOMATIC & MANUAL MODES */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
        {/* Left Card: 01. Per-Game DLSS Version & API Injection Stack */}
        <section
          aria-label="01. Per-Game DLSS Version and API Injection Stack"
          className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4"
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="font-display text-sm font-bold text-slate-900 dark:text-slate-100">
              01. Per-Game DLSS Version &amp; API Injection Stack
            </h3>
            <div className="flex items-center gap-3">
              <span className="text-xs text-slate-500 dark:text-slate-400">
                {gpuPresetOptionalEnabled ? 'Automatic Mode' : 'Manual Mode'}
              </span>
              <button
                type="button"
                onClick={onOpenDlssDownloads}
                className="inline-flex items-center gap-1 text-xs font-semibold text-lime-700 dark:text-lime-400 hover:underline cursor-pointer whitespace-nowrap"
              >
                <Download className="w-3.5 h-3.5" aria-hidden="true" />
                <span>NVIDIA/DLSS Cache ({cachedDlssCount})</span>
              </button>
            </div>
          </div>

          {section01DisabledReason && (
            <div className="px-3 py-2.5 rounded-lg border border-slate-200 dark:border-slate-800 bg-slate-50/90 dark:bg-slate-900/80 flex flex-wrap items-center justify-between gap-2 text-xs text-slate-700 dark:text-slate-300">
              <span>{section01DisabledReason}</span>
              {autoPresetLocksControls && (
                <button
                  type="button"
                  onClick={() => onSetGpuPresetOptional(false)}
                  className="font-semibold text-lime-700 dark:text-lime-400 hover:underline cursor-pointer whitespace-nowrap shrink-0"
                >
                  Switch to Manual Mode
                </button>
              )}
            </div>
          )}

          <div className="space-y-3">
            <div>
              <label
                htmlFor="dlss-sr-version-select"
                className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1"
              >
                DLSS Super Resolution DLL (nvngx_dlss.dll)
              </label>
              <select
                id="dlss-sr-version-select"
                disabled={locked || isInstalling}
                value={game.dlss5.selectedDlssSrVersion}
                onChange={(e) => onUpdateDlss5({ selectedDlssSrVersion: e.target.value })}
                style={{ minHeight: `${controlHeightPx}px` }}
                className="w-full px-3 py-1.5 text-xs rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800 disabled:opacity-50"
              >
                {srVersions.map((v) => (
                  <option key={v.id} value={v.version}>
                    v{v.version} — {v.architectureLabel} ({v.cachedLocally ? 'Cached' : 'Auto-Downloads'})
                  </option>
                ))}
              </select>
            </div>

            <div>
              <label
                htmlFor="dlss-fg-dll-select"
                className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1"
              >
                DLSS Frame Generation DLL (nvngx_dlssg.dll)
              </label>
              <select
                id="dlss-fg-dll-select"
                disabled={locked || isInstalling}
                value={game.dlss5.selectedDlssFgVersion}
                onChange={(e) => onUpdateDlss5({ selectedDlssFgVersion: e.target.value })}
                style={{ minHeight: `${controlHeightPx}px` }}
                className="w-full px-3 py-1.5 text-xs rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800 disabled:opacity-50"
              >
                {fgVersions.map((v) => (
                  <option key={v.id} value={v.version}>
                    v{v.version} — {v.architectureLabel} ({v.cachedLocally ? 'Cached' : 'Auto-Downloads'})
                  </option>
                ))}
              </select>
            </div>

            <div>
              <label
                htmlFor="dlss5-neural-version-select"
                className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1"
              >
                DLSS 5 Neural Rendering Runtime (nvngx_dlssnr.dll)
              </label>
              <select
                id="dlss5-neural-version-select"
                disabled={locked || isInstalling}
                value={game.dlss5.selectedDlssNeuralVersion}
                onChange={(e) => onUpdateDlss5({ selectedDlssNeuralVersion: e.target.value })}
                style={{ minHeight: `${controlHeightPx}px` }}
                className="w-full px-3 py-1.5 text-xs rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800 disabled:opacity-50"
              >
                {neuralRuntimes.map((v) => (
                  <option key={v.id} value={v.version}>
                    v{v.version} — {v.architectureLabel} ({v.cachedLocally ? 'Cached' : 'Auto-Downloads'})
                  </option>
                ))}
              </select>
            </div>

            <div>
              <label
                htmlFor="dlss5-stack-select"
                className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1"
              >
                Selected DLSS 5 Override Stack ({guidance.gameTypeLabel})
              </label>
              <select
                id="dlss5-stack-select"
                disabled={locked || isInstalling || autoPresetLocksControls}
                value={game.dlss5.overrideStack}
                onChange={(e) =>
                  onUpdateDlss5({ overrideStack: e.target.value as Dlss5StackId })
                }
                style={{ minHeight: `${controlHeightPx}px` }}
                className="w-full px-3 py-1.5 text-xs rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800 disabled:opacity-55"
              >
                {Object.values(DLSS5_MOD_STACKS).map((stack) => {
                  const isRecommended = guidance.recommendedStacks.includes(stack.id);
                  return (
                    <option key={stack.id} value={stack.id}>
                      {isRecommended ? '★ Recommended: ' : ''}
                      {stack.name} [{stack.stability}]
                    </option>
                  );
                })}
              </select>
              <p className="mt-1.5 text-xs text-slate-500 dark:text-slate-400 leading-relaxed">
                {activeStackSpec.howItWorks} {activeStackSpec.caveats}
              </p>
            </div>

            {activeStackSpec.requiresDisableMsaa && (
              <div className="p-3 rounded-lg border border-slate-200 dark:border-slate-800 bg-slate-50 dark:bg-slate-900/70 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
                <div className="text-xs text-slate-700 dark:text-slate-300">
                  <span className="font-semibold">Depth Buffer Requirement:</span> Turn off
                  in-game MSAA/SSAA so ReShade can read the depth buffer cleanly.
                </div>
                <button
                  type="button"
                  disabled={locked || isInstalling}
                  onClick={() => {
                    onForceDisableDriverAa();
                    onUpdateDlss5({ disableInGameMsaaConfirmed: true });
                  }}
                  className="px-3 py-1.5 min-h-[36px] text-xs font-semibold rounded-md bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-950 shrink-0 cursor-pointer disabled:opacity-40 whitespace-nowrap"
                >
                  Force Driver AA Off
                </button>
              </div>
            )}
          </div>
        </section>

        {/* Right Card: 02. Performance Scaling & Nexus Mods #222 Frame Gen */}
        <section
          aria-label="02. Performance Scaling and Frame Generation"
          className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4"
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="font-display text-sm font-bold text-slate-900 dark:text-slate-100">
              02. Performance Scaling &amp; Nexus Mods #222 Frame Gen
            </h3>
            <div className="flex items-center gap-2">
              <button
                type="button"
                aria-pressed={gpuPresetOptionalEnabled}
                onClick={() => onSetGpuPresetOptional(!gpuPresetOptionalEnabled)}
                className={`px-2.5 py-1 min-h-[32px] text-xs font-semibold rounded-md border cursor-pointer whitespace-nowrap ${
                  gpuPresetOptionalEnabled
                    ? 'border-lime-600/60 bg-lime-50 dark:bg-lime-950/35 text-lime-800 dark:text-lime-300'
                    : 'border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-300'
                }`}
              >
                {gpuPresetOptionalEnabled ? 'Automatic Mode: On' : 'Manual Mode'}
              </button>
            </div>
          </div>

          {(locked || isInstalling || autoPresetLocksControls) && (
            <div className="px-3 py-2.5 rounded-lg border border-slate-200 dark:border-slate-800 bg-slate-50/90 dark:bg-slate-900/80 flex flex-wrap items-center justify-between gap-2 text-xs text-slate-700 dark:text-slate-300">
              <span>
                {locked
                  ? `Scaling controls are disabled while ${game.antiCheatName ?? 'Anti-Cheat'} protection is locked.`
                  : isInstalling
                    ? 'Scaling controls are locked until file staging finishes.'
                    : `Upscaler Pairing and Neural Scale follow the ${activeGpu.name} preset (${activeGpu.recommendedUpscaler} · ${activeGpu.recommendedNeuralScale}%).`}
              </span>
              {autoPresetLocksControls && (
                <div className="flex items-center gap-2 shrink-0">
                  <button
                    type="button"
                    onClick={onApplyGpuOptimal}
                    className="font-semibold text-slate-900 dark:text-slate-100 hover:underline cursor-pointer whitespace-nowrap"
                  >
                    Re-Apply {activeGpu.series} Preset
                  </button>
                  <span aria-hidden="true">·</span>
                  <button
                    type="button"
                    onClick={() => onSetGpuPresetOptional(false)}
                    className="font-semibold text-lime-700 dark:text-lime-400 hover:underline cursor-pointer whitespace-nowrap"
                  >
                    Customize Manually
                  </button>
                </div>
              )}
            </div>
          )}

          <div className="space-y-3">
            <div>
              <label
                htmlFor="upscaler-pairing-select"
                className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1"
              >
                Upscaler Pairing (Tame Neural Rendering Overhead)
              </label>
              <select
                id="upscaler-pairing-select"
                disabled={locked || isInstalling || autoPresetLocksControls}
                value={game.dlss5.upscalerMode}
                onChange={(e) =>
                  onUpdateDlss5({ upscalerMode: e.target.value as UpscalerMode })
                }
                style={{ minHeight: `${controlHeightPx}px` }}
                className="w-full px-3 py-1.5 text-xs rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800 disabled:opacity-55"
              >
                {UPSCALER_MODES.map((m) => (
                  <option key={m} value={m}>
                    {m}
                    {gpuPresetOptionalEnabled && m === activeGpu.recommendedUpscaler
                      ? ` (Recommended for ${activeGpu.series} Series)`
                      : ''}
                  </option>
                ))}
              </select>
            </div>

            <div>
              <div className="flex items-center justify-between text-xs mb-1.5">
                <span className="font-medium text-slate-700 dark:text-slate-300">
                  OptiScaler Neural Model Resolution
                </span>
                <span className="font-mono font-semibold tabular-nums text-slate-900 dark:text-white">
                  {game.dlss5.neuralModelScale}%
                </span>
              </div>
              <div
                className="grid grid-cols-5 gap-1.5"
                role="group"
                aria-label="OptiScaler Neural Model Resolution"
              >
                {NEURAL_SCALES.map((scale) => {
                  const selected = game.dlss5.neuralModelScale === scale;
                  return (
                    <button
                      key={scale}
                      type="button"
                      disabled={locked || isInstalling || autoPresetLocksControls}
                      aria-pressed={selected}
                      onClick={() => onUpdateDlss5({ neuralModelScale: scale })}
                      className={`py-2 min-h-[38px] text-xs font-mono tabular-nums rounded-lg border transition-colors cursor-pointer disabled:opacity-45 ${
                        selected
                          ? 'bg-lime-700 dark:bg-lime-600 border-lime-700 dark:border-lime-500 text-white dark:text-slate-950 font-semibold'
                          : 'bg-white dark:bg-slate-950 border-slate-200 dark:border-slate-800 text-slate-700 dark:text-slate-300 hover:bg-slate-50 dark:hover:bg-slate-900'
                      }`}
                    >
                      {scale}%
                    </button>
                  );
                })}
              </div>
            </div>

            <div>
              <label
                htmlFor="nexus222-fg-select"
                className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1"
              >
                Advanced Frame Generation &amp; Pacing (Nexus Mods #222)
              </label>
              <select
                id="nexus222-fg-select"
                disabled={locked || isInstalling || autoPresetLocksControls}
                value={game.dlss5.nexus222FgMode}
                onChange={(e) =>
                  onUpdateDlss5({ nexus222FgMode: e.target.value as Nexus222FgMode })
                }
                style={{ minHeight: `${controlHeightPx}px` }}
                className="w-full px-3 py-1.5 text-xs rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800 disabled:opacity-55"
              >
                {FG_OPTIONS.map((opt) => (
                  <option key={opt.value} value={opt.value}>
                    {opt.label}
                  </option>
                ))}
              </select>
            </div>

            <div className="pt-2 border-t border-slate-200/70 dark:border-slate-800 flex items-start gap-2 text-xs text-slate-600 dark:text-slate-400">
              <Cpu className="w-4 h-4 shrink-0 text-lime-600 dark:text-lime-400 mt-0.5" aria-hidden="true" />
              <div>
                <span className="font-semibold text-slate-800 dark:text-slate-200">
                  {activeGpu.name}:
                </span>{' '}
                {gpuAssessment.fpsHitAdvisory} (Est. VRAM overhead: {gpuAssessment.estimatedVramOverheadGb} GB).
              </div>
            </div>
          </div>
        </section>
      </div>

      {/* 3. DISK VERIFICATION, 6-STEP INSTALLATION WORKFLOW & CLEAN RESTORATION */}
      <section
        aria-label="DLSS 5 Neural Rendering Installation and Restoration"
        className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4"
      >
        <div className="flex flex-col xl:flex-row xl:items-center justify-between gap-4">
          <div className="space-y-1.5">
            <h2 className="font-display text-base font-bold text-slate-900 dark:text-slate-100">
              {isFilesChanged
                ? 'Files Changed Since Last Installation — Repair Available'
                : isIncompleteInstall
                  ? 'Incomplete Installation Files — Repair Available'
                  : isExternalInstall
                    ? `External DLSS 5 Files Detected (${game.dlss5.detectedStackLabel ?? activeStackSpec.shortName})`
                    : game.dlss5.installed
                      ? `Staged Files Verified on Disk (${game.dlss5.detectedStackLabel ?? activeStackSpec.shortName})`
                      : 'Original Vanilla Game State — DLSS 5 Not Installed'}
            </h2>
            <div className="flex flex-wrap items-center gap-2 text-xs text-slate-500 dark:text-slate-400 tabular-nums">
              <span>Target Binary: {exeArchLabel}</span>
              <span aria-hidden="true">·</span>
              <span>API: {game.api === 'DX9_10' ? 'Legacy DX9 / DX10' : game.api}</span>
              <span aria-hidden="true">·</span>
              <span
                className={
                  needsRepair
                    ? 'font-semibold text-amber-700 dark:text-amber-400'
                    : game.dlss5.installed
                      ? 'font-semibold text-lime-700 dark:text-lime-400'
                      : ''
                }
              >
                Files: {threePart.filesInstalled.label}
              </span>
              <span aria-hidden="true">·</span>
              <span>Last Launch: {threePart.modLoadedLastLaunch.label}</span>
              <span aria-hidden="true">·</span>
              <span>Neural Runtime: {threePart.neuralRenderingVerified.label}</span>
            </div>
            <p className="text-xs text-slate-600 dark:text-slate-400 leading-relaxed">
              {drift.hasDrift
                ? drift.explanation
                : isExternalInstall
                  ? 'ngx-inspector detected pre-existing DLSS 5 files in this game folder. Launch the game to verify runtime loading via logs, or re-deploy managed configs.'
                  : game.dlss5.installed
                    ? threePart.neuralRenderingVerified.state === 'verified'
                      ? 'Both staged files and runtime neural rendering logs from the last game launch are verified.'
                      : 'Proxy DLLs, shaders, and neural runtimes are verified on disk. Runtime activation stays "Not verified" until a fresh launch log confirms the hook loaded.'
                    : game.dlss5.restoredToOriginalAt
                      ? `Cleanly uninstalled and restored to original vanilla game state at ${game.dlss5.restoredToOriginalAt}.`
                      : isDesktop
                        ? 'Runs a 6-step automated deployment: inspects .exe bitness, auto-downloads missing GitHub runtimes, backs up vanilla files, stages proxy + neural DLLs, and verifies disk integrity.'
                        : 'Install DLSS 5 Neural Rendering into this game profile, or keep the game untouched in its original state.'}
            </p>
            {installDisabledReason && (
              <p className="text-xs font-medium text-amber-700 dark:text-amber-400">
                {installDisabledReason}
              </p>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-2 shrink-0">
            {onVerifyDiskStatus && (
              <button
                type="button"
                disabled={isInstalling}
                onClick={onVerifyDiskStatus}
                className="inline-flex items-center gap-1.5 px-3 py-2 min-h-[40px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-40 cursor-pointer whitespace-nowrap shrink-0"
              >
                <FolderSearch className="w-3.5 h-3.5" aria-hidden="true" />
                <span>Verify Folder</span>
              </button>
            )}

            {hasNewerDlssAvailable && game.dlss5.installed && !needsRepair && (
              <button
                type="button"
                disabled={locked || isInstalling}
                onClick={onUpdateGameDlssVersionsOnly}
                className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-lime-600/60 bg-lime-50 dark:bg-lime-950/35 text-lime-800 dark:text-lime-300 hover:bg-lime-100 dark:hover:bg-lime-950/50 disabled:opacity-40 cursor-pointer whitespace-nowrap shrink-0"
              >
                <RefreshCw className="w-3.5 h-3.5" aria-hidden="true" />
                <span>Update DLSS DLLs Only</span>
              </button>
            )}

            {!game.dlss5.installed || needsRepair ? (
              <button
                type="button"
                disabled={locked || isInstalling || (!isDesktop && missingDeps.length > 0)}
                onClick={onInstallDlss5}
                className="inline-flex items-center gap-1.5 px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 text-white dark:text-slate-950 disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer whitespace-nowrap shrink-0"
              >
                <HardDriveDownload className="w-3.5 h-3.5" aria-hidden="true" />
                <span>
                  {isInstalling
                    ? installProgress
                      ? `Installing (${installProgress.stepIndex}/${installProgress.totalSteps})...`
                      : 'Installing DLSS 5...'
                    : needsRepair
                      ? 'Repair Installation'
                      : 'Install DLSS 5 Neural Rendering'}
                </span>
              </button>
            ) : (
              <>
                {onLaunchGame && (
                  <button
                    type="button"
                    onClick={() => onLaunchGame(false)}
                    className="inline-flex items-center gap-1.5 px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 text-white dark:text-slate-950 cursor-pointer whitespace-nowrap shrink-0"
                  >
                    <Play className="w-3.5 h-3.5" aria-hidden="true" />
                    <span>Launch Game</span>
                  </button>
                )}

                {isExternalInstall && (
                  <button
                    type="button"
                    disabled={locked || isInstalling}
                    onClick={onInstallDlss5}
                    className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-40 cursor-pointer whitespace-nowrap shrink-0"
                  >
                    <RefreshCw className="w-3.5 h-3.5" aria-hidden="true" />
                    <span>Re-Deploy Managed Config</span>
                  </button>
                )}

                <button
                  type="button"
                  disabled={locked || isInstalling}
                  aria-pressed={game.dlss5.enabled}
                  onClick={() => onUpdateDlss5({ enabled: !game.dlss5.enabled })}
                  className={`px-3.5 py-2 min-h-[40px] text-xs font-semibold rounded-lg border cursor-pointer whitespace-nowrap shrink-0 ${
                    game.dlss5.enabled
                      ? 'bg-slate-900 dark:bg-slate-100 border-slate-900 dark:border-slate-100 text-white dark:text-slate-950'
                      : 'border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200'
                  }`}
                >
                  {game.dlss5.enabled ? 'Override Enabled' : 'Override Paused'}
                </button>
              </>
            )}

            {(game.dlss5.installed || needsRepair) && (
              <button
                type="button"
                disabled={isInstalling}
                onClick={() => onUninstallDlss5(false)}
                className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-red-500/45 bg-white dark:bg-slate-900 text-red-700 dark:text-red-300 hover:bg-red-50 dark:hover:bg-red-950/30 disabled:opacity-40 cursor-pointer whitespace-nowrap shrink-0"
              >
                <RotateCcw className="w-3.5 h-3.5" aria-hidden="true" />
                <span>Uninstall &amp; Restore Original</span>
              </button>
            )}
          </div>
        </div>

        {/* File Drift Details (Modified & Missing Files) */}
        {drift.hasDrift && (
          <div className="pt-3 border-t border-amber-500/30 space-y-1.5 text-xs text-amber-900 dark:text-amber-200">
            <div className="flex items-start gap-2">
              <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5 text-amber-600 dark:text-amber-400" aria-hidden="true" />
              <div className="space-y-1">
                <div className="font-semibold">{drift.headline}</div>
                {drift.changedFiles.length > 0 && (
                  <div>
                    <span className="font-semibold">Changed since last install: </span>
                    <span className="font-mono">{drift.changedFiles.join(' · ')}</span>
                  </div>
                )}
                {drift.missingFiles.length > 0 && (
                  <div>
                    <span className="font-semibold">Missing from game folder: </span>
                    <span className="font-mono">{drift.missingFiles.join(' · ')}</span>
                  </div>
                )}
              </div>
            </div>
          </div>
        )}

        {/* Live 6-Step Installation Progress & Pipeline Checklist */}
        <div className="pt-3 border-t border-slate-200/80 dark:border-slate-800 space-y-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <span className="font-semibold text-slate-800 dark:text-slate-200">
              6-Step Automated DLSS 5 Installation Workflow
            </span>
            {isInstalling && installProgress ? (
              <span className="font-mono text-lime-700 dark:text-lime-400 tabular-nums">
                Step {installProgress.stepIndex}/{installProgress.totalSteps}: {installProgress.detail}
              </span>
            ) : (
              <span className="text-slate-500 dark:text-slate-400">
                {game.dlss5.installed
                  ? 'All 6 workflow stages verified'
                  : 'Missing GitHub packages are fetched automatically during Step 2'}
              </span>
            )}
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-x-6 gap-y-2 text-xs">
            {INSTALL_WORKFLOW_STEPS.map((item) => {
              const stepDone =
                game.dlss5.installed ||
                (isInstalling &&
                  installProgress !== null &&
                  (installProgress.stepIndex > item.step ||
                    (installProgress.stepIndex === item.step && installProgress.status === 'done')));
              const stepRunning =
                isInstalling &&
                installProgress !== null &&
                installProgress.stepIndex === item.step &&
                installProgress.status === 'running';

              return (
                <div key={item.step} className="space-y-0.5 py-1">
                  <div
                    className={`font-semibold flex items-center gap-1.5 ${
                      stepRunning
                        ? 'text-lime-700 dark:text-lime-400'
                        : stepDone
                          ? 'text-slate-900 dark:text-slate-100'
                          : 'text-slate-700 dark:text-slate-300'
                    }`}
                  >
                    {stepDone && (
                      <CheckCircle2
                        className="w-3.5 h-3.5 shrink-0 text-lime-600 dark:text-lime-400"
                        aria-hidden="true"
                      />
                    )}
                    <span>{item.title}</span>
                  </div>
                  <p className="text-[11px] text-slate-500 dark:text-slate-400 leading-snug">
                    {item.summary}
                  </p>
                </div>
              );
            })}
          </div>
        </div>

        {/* Staged File Manifest & Upstream Stack Dependencies */}
        <div className="pt-3 border-t border-slate-200/80 dark:border-slate-800 grid grid-cols-1 lg:grid-cols-2 gap-4 text-xs">
          <div className="space-y-1.5">
            <div className="font-semibold text-slate-700 dark:text-slate-300 tabular-nums">
              {game.dlss5.installed
                ? `Verified Files in ${game.executable} Folder (${installedFiles.length})`
                : isIncompleteInstall
                  ? `Partial Files Found (${installedFiles.length})`
                  : 'Game Directory Status'}
            </div>
            {installedFiles.length > 0 ? (
              <div className="font-mono text-[11px] text-slate-600 dark:text-slate-400 leading-relaxed">
                {installedFiles.join(' · ')}
              </div>
            ) : (
              <div className="text-slate-500 dark:text-slate-400">
                No custom DLLs, ReShade hooks, or shaders injected. Game folder matches unmodified
                distribution.
              </div>
            )}
          </div>

          <div className="space-y-1.5">
            <div className="flex items-center justify-between gap-2">
              <span className="font-semibold text-slate-700 dark:text-slate-300 tabular-nums">
                Upstream Stack Packages ({requiredDeps.length - missingDeps.length}/
                {requiredDeps.length} Cached)
              </span>
              {missingDeps.length > 0 && (
                <button
                  type="button"
                  disabled={isInstalling}
                  onClick={onInstallAllDependencies}
                  className="font-semibold text-lime-700 dark:text-lime-400 hover:underline cursor-pointer whitespace-nowrap"
                >
                  Pre-Fetch Packages Now
                </button>
              )}
            </div>
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-slate-600 dark:text-slate-400">
              {requiredDeps.map((dep) => (
                <a
                  key={dep.id}
                  href={dep.url}
                  target="_blank"
                  rel="noreferrer"
                  className={`inline-flex items-center gap-1 hover:underline ${
                    dep.installed
                      ? 'text-slate-700 dark:text-slate-300'
                      : 'text-amber-700 dark:text-amber-400 font-medium'
                  }`}
                >
                  <span>
                    {dep.name.split(' ')[0]} ({dep.installed ? 'Cached' : isDesktop ? 'Auto-Fetches' : 'Missing'})
                  </span>
                  <ExternalLink className="w-3 h-3" aria-hidden="true" />
                </a>
              ))}
            </div>
          </div>
        </div>

        {/* Post-Install In-Game Verification & Overlay Hotkeys */}
        {game.dlss5.installed && (
          <div className="pt-3 border-t border-slate-200/80 dark:border-slate-800 flex flex-col lg:flex-row lg:items-center justify-between gap-3 text-xs">
            <div className="space-y-1">
              <div className="font-semibold text-slate-800 dark:text-slate-200 flex items-center gap-1.5">
                <Keyboard className="w-3.5 h-3.5 text-lime-600 dark:text-lime-400" aria-hidden="true" />
                <span>How to Verify DLSS 5 Neural Rendering In-Game</span>
              </div>
              <div className="text-slate-600 dark:text-slate-400 font-mono text-[11px] leading-relaxed">
                {activeHotkeys.join('   ·   ')}
              </div>
            </div>
            <span className="text-slate-500 dark:text-slate-400 shrink-0">
              ReShade banner appears at top of screen on game startup
            </span>
          </div>
        )}
      </section>

      {/* 3B. STANDALONE DLSS DLL SWAPPER (nvngx_dlss / dlssg / dlssd) */}
      <section
        aria-label="Standalone DLSS DLL Swapper"
        className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4"
      >
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div>
            <h3 className="font-display text-sm font-bold text-slate-900 dark:text-slate-100 flex items-center gap-2">
              <ArrowLeftRight className="w-4 h-4 text-lime-700 dark:text-lime-400" aria-hidden="true" />
              <span>Standalone DLSS DLL Swapper (Super Resolution / Frame Gen / Ray Reconstruction)</span>
            </h3>
            <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
              Inspects and swaps official signed NVIDIA <code className="font-mono">nvngx_dlss*.dll</code> files in <code className="font-mono">{game.installPath}</code> without modifying ReShade or OptiScaler configs. Original binaries are backed up before replacement.
            </p>
          </div>

          {onInspectGameDlssVersions && (
            <button
              type="button"
              disabled={swapBusy}
              onClick={async () => {
                setSwapBusy(true);
                setSwapStatusNote(null);
                try {
                  await onInspectGameDlssVersions();
                  setSwapStatusNote('Re-scanned game directory for DLSS binaries.');
                } finally {
                  setSwapBusy(false);
                }
              }}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[36px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-50 cursor-pointer shrink-0 whitespace-nowrap"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${swapBusy ? 'animate-spin' : ''}`} aria-hidden="true" />
              <span>Re-scan DLLs</span>
            </button>
          )}
        </div>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
          <div className="p-3 rounded-lg border border-slate-200/80 dark:border-slate-800 bg-slate-50/70 dark:bg-slate-950/50 space-y-2">
            <div className="flex items-center justify-between text-xs">
              <span className="font-mono font-semibold text-slate-800 dark:text-slate-200">
                nvngx_dlss.dll
              </span>
              <span className="font-mono text-[11px] text-slate-500 dark:text-slate-400">
                {game.detectedDlssVersions?.srVersion
                  ? `On disk: v${game.detectedDlssVersions.srVersion}`
                  : 'Not detected'}
              </span>
            </div>
            <label htmlFor="swap-dlss-sr" className="sr-only">
              Target DLSS Super Resolution DLL version
            </label>
            <select
              id="swap-dlss-sr"
              disabled={locked || swapBusy}
              value={swapSrVer}
              onChange={(e) => setSwapSrVer(e.target.value)}
              className="w-full px-2.5 py-1.5 min-h-[36px] text-xs rounded-lg bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800 disabled:opacity-50"
            >
              <option value="">Keep current / Skip SR</option>
              {srVersions.map((v) => (
                <option key={v.id} value={v.version}>
                  v{v.version} ({v.cachedLocally ? 'Cached' : 'Auto-Fetch'})
                </option>
              ))}
            </select>
          </div>

          <div className="p-3 rounded-lg border border-slate-200/80 dark:border-slate-800 bg-slate-50/70 dark:bg-slate-950/50 space-y-2">
            <div className="flex items-center justify-between text-xs">
              <span className="font-mono font-semibold text-slate-800 dark:text-slate-200">
                nvngx_dlssg.dll
              </span>
              <span className="font-mono text-[11px] text-slate-500 dark:text-slate-400">
                {game.detectedDlssVersions?.fgVersion
                  ? `On disk: v${game.detectedDlssVersions.fgVersion}`
                  : 'Not detected'}
              </span>
            </div>
            <label htmlFor="swap-dlss-fg" className="sr-only">
              Target DLSS Frame Generation DLL version
            </label>
            <select
              id="swap-dlss-fg"
              disabled={locked || swapBusy}
              value={swapFgVer}
              onChange={(e) => setSwapFgVer(e.target.value)}
              className="w-full px-2.5 py-1.5 min-h-[36px] text-xs rounded-lg bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800 disabled:opacity-50"
            >
              <option value="">Keep current / Skip FG</option>
              {fgVersions.map((v) => (
                <option key={v.id} value={v.version}>
                  v{v.version} ({v.cachedLocally ? 'Cached' : 'Auto-Fetch'})
                </option>
              ))}
            </select>
          </div>

          <div className="p-3 rounded-lg border border-slate-200/80 dark:border-slate-800 bg-slate-50/70 dark:bg-slate-950/50 space-y-2">
            <div className="flex items-center justify-between text-xs">
              <span className="font-mono font-semibold text-slate-800 dark:text-slate-200">
                nvngx_dlssd.dll
              </span>
              <span className="font-mono text-[11px] text-slate-500 dark:text-slate-400">
                {game.detectedDlssVersions?.rrVersion
                  ? `On disk: v${game.detectedDlssVersions.rrVersion}`
                  : 'Not detected'}
              </span>
            </div>
            <label htmlFor="swap-dlss-rr" className="sr-only">
              Target DLSS Ray Reconstruction DLL version
            </label>
            <select
              id="swap-dlss-rr"
              disabled={locked || swapBusy}
              value={swapRrVer}
              onChange={(e) => setSwapRrVer(e.target.value)}
              className="w-full px-2.5 py-1.5 min-h-[36px] text-xs rounded-lg bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800 disabled:opacity-50"
            >
              <option value="">Keep current / Skip RR</option>
              {rrVersions.map((v) => (
                <option key={v.id} value={v.version}>
                  v{v.version} ({v.cachedLocally ? 'Cached' : 'Auto-Fetch'})
                </option>
              ))}
            </select>
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="text-xs text-slate-500 dark:text-slate-400">
            {swapStatusNote ? (
              <span className="font-medium text-lime-700 dark:text-lime-400">{swapStatusNote}</span>
            ) : game.detectedDlssVersions?.hasSwappedBackup ? (
              <span className="font-medium text-lime-700 dark:text-lime-400">
                Original DLSS DLL backups detected in backups/dlss_swap — safe to restore anytime.
              </span>
            ) : !isDesktop ? (
              <span>Direct file replacement runs in the Windows desktop build.</span>
            ) : (
              <span>Choose target DLL version(s) to replace existing game folder binaries cleanly.</span>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-2 shrink-0">
            {onSwapGameDlssDlls && (
              <button
                type="button"
                disabled={locked || swapBusy || (!swapSrVer && !swapFgVer && !swapRrVer)}
                onClick={async () => {
                  setSwapBusy(true);
                  setSwapStatusNote(null);
                  try {
                    const msg = await onSwapGameDlssDlls(
                      swapSrVer || null,
                      swapFgVer || null,
                      swapRrVer || null,
                    );
                    if (msg) setSwapStatusNote(msg);
                  } catch (err) {
                    setSwapStatusNote(
                      err instanceof Error ? err.message : 'Failed swapping DLSS DLLs.',
                    );
                  } finally {
                    setSwapBusy(false);
                  }
                }}
                className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 text-white dark:text-slate-950 disabled:opacity-45 cursor-pointer whitespace-nowrap"
              >
                <ArrowLeftRight className="w-3.5 h-3.5" aria-hidden="true" />
                <span>{swapBusy ? 'Swapping...' : 'Swap Selected DLLs'}</span>
              </button>
            )}

            {game.detectedDlssVersions?.hasSwappedBackup && onRestoreGameDlssDlls && (
              <button
                type="button"
                disabled={locked || swapBusy}
                onClick={async () => {
                  setSwapBusy(true);
                  setSwapStatusNote(null);
                  try {
                    const msg = await onRestoreGameDlssDlls();
                    if (msg) setSwapStatusNote(msg);
                  } catch (err) {
                    setSwapStatusNote(
                      err instanceof Error ? err.message : 'Failed restoring original DLSS DLLs.',
                    );
                  } finally {
                    setSwapBusy(false);
                  }
                }}
                className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-45 cursor-pointer whitespace-nowrap"
              >
                <RotateCcw className="w-3.5 h-3.5" aria-hidden="true" />
                <span>Restore Original DLLs</span>
              </button>
            )}
          </div>
        </div>
      </section>

      {/* 4. RTX SERIES VRAM & PERFORMANCE ADVISORY */}
      {gpuAssessment.warnings.length > 0 && (
        <section
          aria-label="RTX Series VRAM Advisory"
          className="rounded-xl border border-amber-500/40 bg-amber-50/60 dark:bg-amber-950/20 p-4 space-y-1.5"
        >
          {gpuAssessment.warnings.map((warn, i) => (
            <div
              key={i}
              className="flex items-start gap-2 text-xs text-amber-900 dark:text-amber-200"
            >
              <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5" aria-hidden="true" />
              <span>{warn}</span>
            </div>
          ))}
        </section>
      )}

      {/* 5. COMPLETE API & ENGINE COMPATIBILITY REFERENCE MATRIX */}
      <section
        aria-label="DLSS 5 API Compatibility Matrix"
        className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass overflow-hidden"
      >
        <div className="px-5 py-3.5 border-b border-slate-200 dark:border-slate-800 bg-slate-50/80 dark:bg-slate-900/80 flex flex-wrap items-center justify-between gap-2">
          <h3 className="font-display text-sm font-bold text-slate-900 dark:text-slate-100">
            03. Engine &amp; API Mod Stack Reference Matrix
          </h3>
          <span className="text-xs text-slate-500 dark:text-slate-400">
            Matched pipeline for {game.title}:{' '}
            <strong className="text-slate-900 dark:text-slate-200">{guidance.gameTypeLabel}</strong>
          </span>
        </div>

        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse text-xs">
            <thead>
              <tr className="border-b border-slate-200 dark:border-slate-800 text-slate-500 dark:text-slate-400 bg-slate-50/40 dark:bg-slate-950/30">
                <th className="py-2.5 px-4 font-semibold">Game Type &amp; API</th>
                <th className="py-2.5 px-4 font-semibold">Recommended Mod Stack</th>
                <th className="py-2.5 px-4 font-semibold">How It Works &amp; Caveats</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-200/70 dark:divide-slate-800/80">
              {REFERENCE_MATRIX_ROWS.map((row) => {
                const isCurrentGameMatch = row.key === activeMatrixRowKey;
                return (
                  <tr
                    key={row.key}
                    className={
                      isCurrentGameMatch
                        ? 'bg-lime-50/60 dark:bg-lime-950/25 text-slate-900 dark:text-white'
                        : 'text-slate-700 dark:text-slate-300'
                    }
                  >
                    <td className="py-3 px-4 font-semibold whitespace-nowrap">
                      {row.typeLabel}
                      {isCurrentGameMatch && (
                        <span className="ml-2 text-[11px] font-semibold text-lime-700 dark:text-lime-400">
                          · Active Game
                        </span>
                      )}
                    </td>
                    <td className="py-3 px-4 font-mono">{row.stackLabel}</td>
                    <td className="py-3 px-4 leading-relaxed text-slate-600 dark:text-slate-400">
                      {row.notes}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </section>
    </div>
  );
};
