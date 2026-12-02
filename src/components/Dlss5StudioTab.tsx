import React from 'react';
import {
  AlertTriangle,
  CheckCircle2,
  Cpu,
  Download,
  ExternalLink,
  FolderSearch,
  HardDriveDownload,
  Keyboard,
  Play,
  RefreshCw,
  RotateCcw,
  ShieldAlert,
  Sparkles,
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
  compareVersionStrings,
  DLSS5_MOD_STACKS,
  evaluateGpuForDlss5,
  getApiStackGuidance,
  getMissingStackDependencies,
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
  onInstallDlss5: (expert: boolean) => void;
  onUninstallDlss5: (resetDriverDrs?: boolean) => void;
  onVerifyDiskStatus?: () => void;
  onLaunchGame?: (preferDirectExe?: boolean) => void;
  onUpdateGameDlssVersionsOnly: () => void;
  onApplyGpuOptimal: () => void;
  onSetGpuPresetOptional: (enabled: boolean) => void;
  onInstallAllDependencies: () => void;
  onForceDisableDriverAa: () => void;
  onOpenDlssDownloads: () => void;
}

const REFERENCE_MATRIX_ROWS = [
  { key: 'dx12_native', typeLabel: 'DX12 with native DLSS (x64)', stackLabel: 'RenoDX DLSS5 or OptiScaler NR', notes: 'Requires a local native DLSS runtime. OptiScaler needs a free DLL name imported by the executable.' },
  { key: 'dx12_no_dlss', typeLabel: 'DX12 without native DLSS', stackLabel: 'ReShade + Feeder 2.0', notes: 'Provider 5 supplies motion vectors. x86 needs the paired x64 host.' },
  { key: 'dx11', typeLabel: 'DX11 (x86 / x64)', stackLabel: 'ReShade + Feeder 2.0', notes: 'x86 uses host64. x64 needs an imported consumer proxy. Verify the feed in the game.' },
  { key: 'dx9_10', typeLabel: 'DX9 / DX10 (x86 / x64)', stackLabel: 'ReShade + Feeder 2.0', notes: 'DX9 requires the architecture-matched dgVoodoo 2.87.6 wrapper. DX10 uses DXGI directly and requires shader validation.' },
  { key: 'opengl', typeLabel: 'OpenGL', stackLabel: 'x86 Feeder + host64', notes: 'x86 uses opengl32.dll. x64 has no automated path here.' },
  { key: 'vulkan', typeLabel: 'Vulkan / DXVK', stackLabel: 'Manual', notes: 'Requires Vulkan layer integration. Existing DXVK or other proxy DLLs block automatic deployment.' },
  { key: 'unknown', typeLabel: 'Ambiguous or unknown', stackLabel: 'Unavailable', notes: 'Select the actual executable. DXGI and DLSS alone do not identify a renderer.' },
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
}) => {
  const locked = game.isMultiplayer;
  const guidance = getApiStackGuidance(game.api, game.hasNativeDlss);
  const [expert, setExpert] = React.useState(false);
  const planned = game.dlss5.automaticStack;
  const activeStackSpec =
    DLSS5_MOD_STACKS[(expert ? game.dlss5.overrideStack : planned) ?? 'dlss5_dx11_bridge'] ?? DLSS5_MOD_STACKS.dlss5_feeder_lumenite;
  const supportsStack = (stack: typeof activeStackSpec) =>
    stack.supportedApis.includes(game.api) &&
    (!(stack.id === 'renodx' || stack.id === 'optiscaler_native') ||
      (game.hasNativeDlss && game.exeArchitecture === 'x64')) &&
    (game.api !== 'OpenGL' || game.exeArchitecture === 'x86');

  const canDeploy = isDesktop && !game.isMultiplayer && (expert ? supportsStack(activeStackSpec) : Boolean(planned));
  const installedFiles = Array.isArray(game.dlss5.installedFiles)
    ? game.dlss5.installedFiles
    : [];
  const gpuAssessment = evaluateGpuForDlss5(
    activeGpu,
    game.dlss5,
    gpuPresetOptionalEnabled,
  );

  const directCyberpunk = !expert && planned === 'optiscaler_native' && game.dlss5.directNative;
  const requiredDeps = dependencies.filter((d) =>
    (expert || planned) && !(directCyberpunk && d.id === 'reshade_addon') && activeStackSpec.requiredDependencies.includes(d.id),
  );
  const missingDeps = !expert && !planned ? [] : getMissingStackDependencies(
    activeStackSpec.id,
    dependencies,
  ).filter(dep => requiredDeps.some(item => item.id === dep.id));

  const srVersions = dlssCatalog.filter((v) => v.kind === 'dlss_sr');
  const fgVersions = dlssCatalog.filter((v) => v.kind === 'dlss_fg');
  const neuralRuntimes = dlssCatalog.filter((v) => v.kind === 'dlss5_neural');
  const cachedDlssCount = dlssCatalog.filter(
    (v) => v.cachedLocally && (v.kind === 'dlss_sr' || v.kind === 'dlss5_neural'),
  ).length;

  const installStatus =
    game.dlss5.installStatus ?? (game.dlss5.installed ? 'verified' : 'not_installed');
  const isExternalInstall = installStatus === 'external_detected';
  const isIncompleteInstall = installStatus === 'incomplete';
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
          : (game.api === 'Vulkan' || game.api === 'DXVK')
            ? 'vulkan'
            : game.api === 'DX9_10' ? 'dx9_10' : game.api === 'OpenGL' ? 'opengl' : 'unknown';

  return (
    <div className="space-y-6">
      {locked && (
        <section aria-label="Multiplayer protection" className="flex items-center gap-2 rounded-xl border border-red-500/45 p-5">
          <ShieldAlert className="w-4 h-4" aria-hidden="true" />
          <span>Automatic installation blocked for {game.antiCheatName ?? 'protected multiplayer game'}.</span>
        </section>
      )}

      {/* 2. DISK VERIFICATION, 6-STEP INSTALLATION WORKFLOW & CLEAN RESTORATION */}
      <section
        aria-label="DLSS 5 Neural Rendering Installation and Restoration"
        className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4"
      >
        <div className="flex flex-col xl:flex-row xl:items-center justify-between gap-4">
          <div className="space-y-1.5">
            <h2 className="font-display text-base font-bold text-slate-900 dark:text-slate-100">
              {isExternalInstall
                ? `Pre-Existing DLSS 5 Installation Detected (${game.dlss5.detectedStackLabel ?? activeStackSpec.shortName})`
                : game.dlss5.installed
                  ? `Files installed · Neural rendering unconfirmed (${game.dlss5.detectedStackLabel ?? activeStackSpec.shortName})`
                  : isIncompleteInstall
                    ? 'Incomplete DLSS 5 Files Detected — Repair Needed'
                    : 'DLSS 5 files not installed'}
            </h2>
            <div className="flex flex-wrap items-center gap-2 text-xs text-slate-500 dark:text-slate-400 tabular-nums">
              <span>Target Binary: {exeArchLabel}</span>
              <span aria-hidden="true">·</span>
              <span>API: {game.api === 'DX9_10' ? 'Legacy DX9 / DX10' : game.api}</span>
              <span aria-hidden="true">·</span>
              <span
                className={
                  game.dlss5.installed
                    ? 'font-semibold text-lime-700 dark:text-lime-400'
                    : isIncompleteInstall
                      ? 'font-semibold text-amber-700 dark:text-amber-400'
                      : ''
                }
              >
                {isExternalInstall
                  ? 'External DLSS 5 Hooks Active on Disk'
                  : game.dlss5.installed
                    ? 'All Proxy & Neural Binaries Verified on Disk'
                    : isIncompleteInstall
                      ? 'Partial / Missing Runtime Files'
                      : 'No DLSS 5 installation detected'}
              </span>
            </div>
            <p className="text-xs text-slate-600 dark:text-slate-400 leading-relaxed">
              {isExternalInstall
                ? 'ngx-inspector detected an existing DLSS 5 installation in this game folder. You can launch the game directly, re-deploy managed configs, or restore vanilla files.'
                : game.dlss5.installed
                  ? game.dlss5.originalStateBackedUp
                    ? 'Original game files are safely backed up. Launching the game automatically loads ReShade + DLSS 5 Neural Rendering with DLSS5_Feed.fx enabled.'
                    : 'Architecture-matched proxy DLLs, shaders, and neural runtimes are staged in the game directory. Uninstalling removes every injected file cleanly.'
                  : isIncompleteInstall
                    ? 'Some runtime files, folders or mods are present. Repair checks the planned files and preserves matching external files.'
                    : game.dlss5.restoredToOriginalAt
                      ? `Managed installation removed at ${game.dlss5.restoredToOriginalAt}.`
                      : isDesktop
                        ? 'Runs a 6-step automated deployment: inspects .exe bitness, auto-downloads missing GitHub runtimes, backs up vanilla files, stages proxy + neural DLLs, and verifies disk integrity.'
                        : 'Install DLSS 5 Neural Rendering into this game profile, or keep the game untouched in its original state.'}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2 shrink-0">
            {isDesktop && onVerifyDiskStatus && (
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

            {hasNewerDlssAvailable && game.dlss5.installed && (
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

            {!expert && <p className="text-sm" role="status">
              {planned ? `Automatic: ${activeStackSpec.name}. ` : 'Automatic installation unavailable. '}
              {game.dlss5.automaticDescription ?? 'Refresh the game directory status to check the available route.'}
            </p>}
            <label className="flex items-center gap-2 text-xs">
              <input type="checkbox" checked={expert} onChange={e => setExpert(e.target.checked)} />
              Use expert stack and version selections
            </label>
            {!game.dlss5.installed ? (
              <button
                type="button"
                disabled={locked || isInstalling || !canDeploy}
                onClick={() => onInstallDlss5(expert)}
                className="inline-flex items-center gap-1.5 px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 text-white dark:text-slate-950 disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer whitespace-nowrap shrink-0"
              >
                <HardDriveDownload className="w-3.5 h-3.5" aria-hidden="true" />
                <span>
                  {isInstalling
                    ? installProgress
                      ? `Installing (${installProgress.stepIndex}/${installProgress.totalSteps})...`
                      : 'Installing DLSS 5...'
                    : isIncompleteInstall
                      ? 'Repair & Install DLSS 5'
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
                    disabled={locked || isInstalling || !canDeploy}
                    onClick={() => onInstallDlss5(expert)}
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
                  {game.dlss5.enabled ? 'Override Active' : 'Override Paused'}
                </button>

                <button
                  type="button"
                  disabled={isInstalling}
                  onClick={() => onUninstallDlss5(false)}
                  className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-red-500/45 bg-white dark:bg-slate-900 text-red-700 dark:text-red-300 hover:bg-red-50 dark:hover:bg-red-950/30 disabled:opacity-40 cursor-pointer whitespace-nowrap shrink-0"
                >
                  <RotateCcw className="w-3.5 h-3.5" aria-hidden="true" />
                  <span>Uninstall &amp; Restore Original Game</span>
                </button>
              </>
            )}
          </div>
        </div>

        {/* Incomplete Install Missing Files Diagnostic */}
        {isIncompleteInstall && game.dlss5.missingFiles && game.dlss5.missingFiles.length > 0 && (
          <div className="pt-3 border-t border-amber-500/30 flex items-start gap-2.5 text-xs text-amber-900 dark:text-amber-200">
            <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5 text-amber-600 dark:text-amber-400" aria-hidden="true" />
            <div>
              <span className="font-semibold">Missing required files in {game.executable} folder: </span>
              <span className="font-mono">{game.dlss5.missingFiles.join(' · ')}</span>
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

      {/* 3. BROAD RTX 30 / 40 / 50 SERIES ADVISOR (OPTIONAL PRESET) */}
      <section
        aria-label="Broad RTX Series Advisor"
        className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4"
      >
        <div className="flex flex-col lg:flex-row lg:items-center justify-between gap-4">
          <div className="space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <Cpu className="w-4 h-4 text-lime-600 dark:text-lime-400" aria-hidden="true" />
              <h3 className="font-display text-sm sm:text-base font-bold text-slate-900 dark:text-slate-100">
                {activeGpu.name} Profile ({gpuPresetOptionalEnabled ? 'Optional Preset Active' : 'Manual Scaling Mode'})
              </h3>
            </div>
            <p className="text-xs text-slate-600 dark:text-slate-400">
              {gpuAssessment.fpsHitAdvisory}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2 shrink-0">
            <button
              type="button"
              aria-pressed={gpuPresetOptionalEnabled}
              onClick={() => onSetGpuPresetOptional(!gpuPresetOptionalEnabled)}
              className={`px-3 py-2 min-h-[40px] text-xs font-semibold rounded-lg border cursor-pointer whitespace-nowrap ${
                gpuPresetOptionalEnabled
                  ? 'border-lime-600/60 bg-lime-50 dark:bg-lime-950/35 text-lime-800 dark:text-lime-300'
                  : 'border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-300'
              }`}
            >
              {gpuPresetOptionalEnabled
                ? 'Use GPU Series Profile: On'
                : 'GPU Profile: Off (Manual)'}
            </button>

            {gpuPresetOptionalEnabled && (
              <button
                type="button"
                disabled={locked}
                onClick={onApplyGpuOptimal}
                className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-40 cursor-pointer whitespace-nowrap"
              >
                <Sparkles className="w-3.5 h-3.5 text-lime-600 dark:text-lime-400" aria-hidden="true" />
                <span>Apply {activeGpu.series} Series Preset</span>
              </button>
            )}
          </div>
        </div>

        {gpuAssessment.warnings.length > 0 ? (
          <div className="p-3.5 rounded-lg border border-amber-500/40 bg-amber-50/60 dark:bg-amber-950/20 space-y-1.5">
            {gpuAssessment.warnings.map((warn, i) => (
              <div
                key={i}
                className="flex items-start gap-2 text-xs text-amber-900 dark:text-amber-200"
              >
                <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5" aria-hidden="true" />
                <span>{warn}</span>
              </div>
            ))}
          </div>
        ) : (
          <div className="flex items-center gap-2 text-xs text-lime-800 dark:text-lime-300">
            <CheckCircle2 className="w-4 h-4 shrink-0" aria-hidden="true" />
            <span>
              {gpuPresetOptionalEnabled
                ? `Balanced for ${activeGpu.name}`
                : 'Custom user scaling active'}{' '}
              (Estimated neural + FG VRAM overhead: {gpuAssessment.estimatedVramOverheadGb} GB).
            </span>
          </div>
        )}
      </section>

      {/* 4. PER-GAME DLSS VERSION SWAP & NEURAL OVERRIDE CONTROLS */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
        {/* Left Card: Cached DLSS DLL Swapper + API Override Stack */}
        <section
          aria-label="DLSS DLL Swapper and API Override Method"
          className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4"
        >
          <div className="flex items-center justify-between gap-2">
            <h3 className="font-display text-sm font-bold text-slate-900 dark:text-slate-100">
              01. Per-Game DLSS Version &amp; API Injection Stack
            </h3>
            <button
              type="button"
              onClick={onOpenDlssDownloads}
              className="inline-flex items-center gap-1 text-xs font-semibold text-lime-700 dark:text-lime-400 hover:underline cursor-pointer whitespace-nowrap"
            >
              <Download className="w-3.5 h-3.5" aria-hidden="true" />
              <span>NVIDIA/DLSS Cache ({cachedDlssCount})</span>
            </button>
          </div>

          {expert && <div className="space-y-3">
            <div>
              <label
                htmlFor="dlss-sr-version-select"
                className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1"
              >
                DLSS Super Resolution DLL (github.com/NVIDIA/DLSS)
              </label>
              <select
                id="dlss-sr-version-select"
                disabled={locked}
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
                htmlFor="dlss5-neural-version-select"
                className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1"
              >
                DLSS 5 Neural Rendering Runtime (nvngx_dlssnr.dll)
              </label>
              <select
                id="dlss5-neural-version-select"
                disabled={locked}
                value={game.dlss5.selectedDlssNeuralVersion}
                onChange={(e) => onUpdateDlss5({ selectedDlssNeuralVersion: e.target.value })}
                style={{ minHeight: `${controlHeightPx}px` }}
                className="w-full px-3 py-1.5 text-xs rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800 disabled:opacity-50"
              >
                {neuralRuntimes.map((v) => (
                  <option key={v.id} value={v.version}>
                    {v.version === '5.1.0.2' ? 'NR 310.9.16 (legacy catalog selection)' : 'v' + v.version} — {v.architectureLabel} ({v.cachedLocally ? 'Cached' : 'Auto-Downloads'})
                  </option>
                ))}
              </select>
            </div>

            <div>
              <label
                htmlFor="dlss5-stack-select"
                className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1"
              >
                DLSS 5 Override Stack ({guidance.gameTypeLabel})
              </label>
              <select
                id="dlss5-stack-select"
                disabled={locked}
                value={game.dlss5.overrideStack}
                onChange={(e) =>
                  onUpdateDlss5({ overrideStack: e.target.value as Dlss5StackId })
                }
                style={{ minHeight: `${controlHeightPx}px` }}
                className="w-full px-3 py-1.5 text-xs rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800 disabled:opacity-50"
              >
                {Object.values(DLSS5_MOD_STACKS).map((stack) => {
                  const isRecommended = guidance.recommendedStacks.includes(stack.id);
                  return (
                    <option key={stack.id} value={stack.id} disabled={!supportsStack(stack)}>
                      {isRecommended ? '★ Recommended: ' : ''}
                      {stack.name} [{supportsStack(stack) ? stack.stability : 'automatic path unavailable'}]
                    </option>
                  );
                })}
              </select>
              <p className="mt-1.5 text-xs text-slate-500 dark:text-slate-400 leading-relaxed">
                {supportsStack(activeStackSpec) ? activeStackSpec.howItWorks : 'Automatic installation unavailable for this combination.'} {guidance.howItWorksAndCaveats}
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
                  disabled={locked}
                  onClick={() => {
                    onForceDisableDriverAa();
                    onUpdateDlss5({ disableInGameMsaaConfirmed: true });
                  }}
                  className="px-3 py-1.5 min-h-[36px] text-xs font-semibold rounded-md bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-950 shrink-0 cursor-pointer disabled:opacity-40"
                >
                  Force Driver AA Off
                </button>
              </div>
            )}
          </div>}
        </section>

        {/* Right Card: Tame the FPS Hit + Nexus Mods #222 Frame Gen */}
        <section
          aria-label="Frame Generation and Performance Optimization"
          className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4"
        >
          <div className="flex items-center justify-between gap-2">
            <h3 className="font-display text-sm font-bold text-slate-900 dark:text-slate-100">
              02. Performance Scaling &amp; Nexus Mods #222 Frame Gen
            </h3>
            <span className="text-xs font-mono text-slate-500 dark:text-slate-400">
              nexusmods.com/site/mods/222
            </span>
          </div>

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
                disabled={locked}
                value={game.dlss5.upscalerMode}
                onChange={(e) =>
                  onUpdateDlss5({ upscalerMode: e.target.value as UpscalerMode })
                }
                style={{ minHeight: `${controlHeightPx}px` }}
                className="w-full px-3 py-1.5 text-xs rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800 disabled:opacity-50"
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
                      disabled={locked}
                      aria-pressed={selected}
                      onClick={() => onUpdateDlss5({ neuralModelScale: scale })}
                      className={`py-2 min-h-[38px] text-xs font-mono tabular-nums rounded-lg border transition-colors cursor-pointer disabled:opacity-40 ${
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
                disabled={locked}
                value={game.dlss5.nexus222FgMode}
                onChange={(e) =>
                  onUpdateDlss5({ nexus222FgMode: e.target.value as Nexus222FgMode })
                }
                style={{ minHeight: `${controlHeightPx}px` }}
                className="w-full px-3 py-1.5 text-xs rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800 disabled:opacity-50"
              >
                {FG_OPTIONS.map((opt) => (
                  <option key={opt.value} value={opt.value}>
                    {opt.label}
                  </option>
                ))}
              </select>
            </div>

            <div>
              <label
                htmlFor="dlss-fg-dll-select"
                className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1"
              >
                Frame Generation DLL Binary (Local Cache)
              </label>
              <select
                id="dlss-fg-dll-select"
                disabled={locked}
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
          </div>
        </section>
      </div>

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
