import React, { useRef, useState } from 'react';
import {
  ArrowLeft,
  AlertTriangle,
  Info,
  CheckCircle2,
  Download,
  FolderOpen,
  ImagePlus,
  Play,
  RotateCcw,
  Search,
  ShieldCheck,
  Upload,
} from 'lucide-react';
import { INSPECTOR_CATEGORIES, INSPECTOR_PARAMETERS } from '../data/catalog';
import type {
  DlssVersionRecord,
  GameDetailTab,
  GameDlss5Settings,
  GameProfile,
  InspectorCategory,
  ModDependencyRecord,
  RtxGpuSpec,
  TitleThemeAccent,
  ViewComplexity,
  WorkspaceWidth,
} from '../types/domain';
import type { Dlss5InstallProgressEvent } from '../utils/desktopBridge';
import {
  type ComputedDpiLayout,
  exportGameToNipXml,
  getWorkspaceWidthClass,
  importNipXmlOverrides,
} from '../utils/dpiAndNip';
import { Dlss5StudioTab } from './Dlss5StudioTab';
import { GameArtwork } from './GameArtwork';

interface GameDetailPageProps {
  game: GameProfile;
  allGames: GameProfile[];
  activeTab: GameDetailTab;
  viewComplexity: ViewComplexity;
  activeGpu: RtxGpuSpec;
  gpuPresetOptionalEnabled: boolean;
  dlssCatalog: DlssVersionRecord[];
  dependencies: ModDependencyRecord[];
  dpi: ComputedDpiLayout;
  workspaceWidth: WorkspaceWidth;
  isDesktop: boolean;
  isInstallingDlss5?: boolean;
  dlss5InstallProgress?: Dlss5InstallProgressEvent | null;
  dlss5StatusMessage?: {kind: "success" | "error" | "info"; text: string} | null;
  launchStatusNote?: string | null;
  onBackToLibrary: () => void;
  onSwitchGame: (gameId: string) => void;
  onLaunchGame: (preferDirectExe?: boolean) => void;
  onVerifyDlss5Disk?: () => void;
  onSetTab: (tab: GameDetailTab) => void;
  onSetViewComplexity: (mode: ViewComplexity) => void;
  onUpdateDriverSetting: (paramId: string, defaultVal: string, value: string) => void;
  onResetDriverSettings: () => void;
  onImportDriverOverrides: (overrides: Record<string, string>) => void;
  onApplyDriverProfile: (nipXml: string) => Promise<string>;
  onExportNipNative?: (defaultName: string, nipXml: string) => Promise<string | null>;
  onImportNipNative?: () => Promise<{ fileName: string; content: string } | null>;
  onOpenGameFolder?: (installPath: string) => void;
  onUpdateDlss5: (patch: Partial<GameDlss5Settings>) => void;
  onInstallDlss5: (expert: boolean) => void;
  onUninstallDlss5: (resetDriverDrs?: boolean) => void;
  onUpdateGameDlssVersionsOnly: () => void;
  onApplyGpuOptimalDlss5: () => void;
  onSetGpuPresetOptional: (enabled: boolean) => void;
  onInstallAllDependencies: () => void;
  onUpdateCustomization: (patch: {
    customArtworkUrl?: string;
    steamAppId?: string;
    titleAccent?: TitleThemeAccent;
  }) => void;
  onOpenDlssDownloads: () => void;
}

const ACCENT_BORDER_CLASSES: Record<TitleThemeAccent, string> = {
  default: 'border-slate-200 dark:border-slate-800',
  emerald: 'border-emerald-500/40',
  sky: 'border-sky-500/40',
  amber: 'border-amber-500/40',
  rose: 'border-rose-500/40',
  violet: 'border-violet-500/40',
};

export const GameDetailPage: React.FC<GameDetailPageProps> = ({
  game,
  allGames,
  activeTab,
  viewComplexity,
  activeGpu,
  gpuPresetOptionalEnabled,
  dlssCatalog,
  dependencies,
  dpi,
  workspaceWidth,
  isDesktop,
  isInstallingDlss5 = false,
  dlss5InstallProgress = null,
  dlss5StatusMessage,
  launchStatusNote,
  onBackToLibrary,
  onSwitchGame,
  onLaunchGame,
  onVerifyDlss5Disk,
  onSetTab,
  onSetViewComplexity,
  onUpdateDriverSetting,
  onResetDriverSettings,
  onImportDriverOverrides,
  onApplyDriverProfile,
  onExportNipNative,
  onImportNipNative,
  onOpenGameFolder,
  onUpdateDlss5,
  onInstallDlss5,
  onUninstallDlss5,
  onUpdateGameDlssVersionsOnly,
  onApplyGpuOptimalDlss5,
  onSetGpuPresetOptional,
  onInstallAllDependencies,
  onUpdateCustomization,
  onOpenDlssDownloads,
}) => {
  const [paramSearch, setParamSearch] = useState('');
  const [selectedCategory, setSelectedCategory] = useState<InspectorCategory | 'All'>('All');
  const [modifiedOnly, setModifiedOnly] = useState(false);
  const [nipStatusMessage, setNipStatusMessage] = useState<string | null>(null);
  const [applyingDriver, setApplyingDriver] = useState(false);

  const [steamIdInput, setSteamIdInput] = useState(game.steamAppId ?? '');
  const [artworkUrlInput, setArtworkUrlInput] = useState(game.customArtworkUrl ?? '');
  const nipFileInputRef = useRef<HTMLInputElement | null>(null);
  const artworkFileInputRef = useRef<HTMLInputElement | null>(null);

  const q = paramSearch.trim().toLowerCase();
  const visibleParameters = INSPECTOR_PARAMETERS.filter((param) => {
    if (viewComplexity === 'basic' && param.visibility === 'advanced') return false;
    if (selectedCategory !== 'All' && param.category !== selectedCategory) return false;
    const activeVal = game.driverOverrides[param.id] ?? param.defaultValue;
    if (modifiedOnly && activeVal === param.defaultValue) return false;
    if (q) {
      const hay = `${param.name} ${param.basicLabel} ${param.basicDescription} ${param.advancedNote} ${param.hexSettingId} ${param.category}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });

  const handleApplyToNvidiaDriver = async () => {
    setApplyingDriver(true);
    setNipStatusMessage(null);
    try {
      const xml = exportGameToNipXml(game, INSPECTOR_PARAMETERS);
      const message = await onApplyDriverProfile(xml);
      setNipStatusMessage(message);
    } catch (err) {
      setNipStatusMessage(
        err instanceof Error ? err.message : 'Failed to apply NVIDIA driver profile.',
      );
    } finally {
      setApplyingDriver(false);
    }
  };

  const handleExportNip = async () => {
    const xml = exportGameToNipXml(game, INSPECTOR_PARAMETERS);
    const defaultFileName = `${game.title.toLowerCase().replace(/[^a-z0-9]+/g, '_')}.nip`;

    if (isDesktop && onExportNipNative) {
      try {
        const savedPath = await onExportNipNative(defaultFileName, xml);
        if (savedPath) {
          setNipStatusMessage(`Saved .nip profile to ${savedPath}`);
        }
        return;
      } catch (err) {
        setNipStatusMessage(
          err instanceof Error ? err.message : 'Failed to save .nip profile.',
        );
        return;
      }
    }

    const blob = new Blob([xml], { type: 'application/xml;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = defaultFileName;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
    setNipStatusMessage(`Exported ${defaultFileName} profile.`);
  };

  const handleImportNipClick = async () => {
    if (isDesktop && onImportNipNative) {
      try {
        const imported = await onImportNipNative();
        if (!imported) return;
        const result = importNipXmlOverrides(imported.content, INSPECTOR_PARAMETERS);
        if (result.error) {
          setNipStatusMessage(result.error);
        } else {
          onImportDriverOverrides(result.matchedOverrides);
          setNipStatusMessage(
            `Imported ${result.importedCount} driver settings from ${imported.fileName}.`,
          );
        }
      } catch (err) {
        setNipStatusMessage(
          err instanceof Error ? err.message : 'Failed to open .nip file.',
        );
      }
      return;
    }
    nipFileInputRef.current?.click();
  };

  const handleNipFileSelected = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      const content = typeof reader.result === 'string' ? reader.result : '';
      const result = importNipXmlOverrides(content, INSPECTOR_PARAMETERS);
      if (result.error) {
        setNipStatusMessage(result.error);
      } else {
        onImportDriverOverrides(result.matchedOverrides);
        setNipStatusMessage(`Imported ${result.importedCount} driver settings from ${file.name}.`);
      }
    };
    reader.readAsText(file);
    e.target.value = '';
  };

  const handleLocalArtworkUpload = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        setArtworkUrlInput(reader.result);
        onUpdateCustomization({ customArtworkUrl: reader.result });
      }
    };
    reader.readAsDataURL(file);
    e.target.value = '';
  };

  const modifiedInspectorCount = Object.keys(game.driverOverrides).length;

  return (
    <div
      className={`${getWorkspaceWidthClass(workspaceWidth)} mx-auto w-full space-y-6`}
      style={{ padding: `${dpi.containerPaddingPx}px` }}
    >
      {/* Navigation Breadcrumb + Quick Game Switcher */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <button
          type="button"
          onClick={onBackToLibrary}
          className="inline-flex items-center gap-2 px-3 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
        >
          <ArrowLeft className="w-3.5 h-3.5" aria-hidden="true" />
          <span>Back to Game Library</span>
        </button>

        <div className="flex items-center gap-2">
          <label
            htmlFor="quick-game-switcher"
            className="text-xs font-medium text-slate-500 dark:text-slate-400 whitespace-nowrap"
          >
            Switch Game
          </label>
          <select
            id="quick-game-switcher"
            value={game.id}
            onChange={(e) => {
              const nextId = e.target.value;
              const nextGame = allGames.find((g) => g.id === nextId);
              onSwitchGame(nextId);
              if (nextGame) {
                setSteamIdInput(nextGame.steamAppId ?? '');
                setArtworkUrlInput(nextGame.customArtworkUrl ?? '');
              }
            }}
            className="px-3 py-2 min-h-[40px] text-xs font-medium rounded-lg bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800"
          >
            {allGames.map((item) => (
              <option key={item.id} value={item.id}>
                {item.title} ({item.executable})
              </option>
            ))}
          </select>
        </div>
      </div>

      {/* Dedicated Game Banner Header */}
      <div
        className={`rounded-xl border ${ACCENT_BORDER_CLASSES[game.titleAccent] ?? ACCENT_BORDER_CLASSES.default} aero-glass p-5 grid grid-cols-1 lg:grid-cols-12 gap-5 items-center`}
      >
        <div className="lg:col-span-3">
          <GameArtwork
            game={game}
            className="aspect-[460/215] w-full rounded-lg border border-slate-200/70 dark:border-slate-800"
          />
        </div>

        <div className="lg:col-span-9 space-y-3 min-w-0">
          <div className="flex flex-col sm:flex-row sm:items-start justify-between gap-3">
            <div className="min-w-0">
              <h1 className="font-display text-2xl sm:text-3xl font-bold text-slate-900 dark:text-slate-100">
                {game.title}
              </h1>
              <div className="flex flex-wrap items-center gap-2 mt-1.5 text-xs text-slate-500 dark:text-slate-400 tabular-nums">
                <span className="font-mono">{game.executable}</span>
                {game.exeArchitecture && (
                  <>
                    <span aria-hidden="true">·</span>
                    <span>{game.exeArchitecture === 'x86' ? '32-bit x86' : '64-bit x64'}</span>
                  </>
                )}
                <span aria-hidden="true">·</span>
                <span>{game.launcher}</span>
                <span aria-hidden="true">·</span>
                <span>{game.api === 'DX9_10' ? 'Legacy DX9 / DX10' : game.api}</span>
                <span aria-hidden="true">·</span>
                <span>{game.hasNativeDlss ? 'Native DLSS Support' : 'No Native DLSS'}</span>
                <span aria-hidden="true">·</span>
                <span>
                  {game.isMultiplayer
                    ? `Online (${game.antiCheatName ?? 'Anti-Cheat'})`
                    : 'Singleplayer / Offline Safe'}
                </span>
                <span aria-hidden="true">·</span>
                <span>Updated {game.lastModified}</span>
              </div>
              <div className="flex flex-wrap items-center gap-2 mt-1">
                <p className="text-xs font-mono text-slate-500 dark:text-slate-400 truncate max-w-2xl">
                  {game.installPath}
                </p>
                {isDesktop && onOpenGameFolder && (
                  <button
                    type="button"
                    onClick={() => onOpenGameFolder(game.installPath)}
                    className="inline-flex items-center gap-1 text-xs font-medium text-lime-700 dark:text-lime-400 hover:underline cursor-pointer shrink-0 whitespace-nowrap"
                  >
                    <FolderOpen className="w-3.5 h-3.5" aria-hidden="true" />
                    <span>Open Folder</span>
                  </button>
                )}
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2 shrink-0">
              <button
                type="button"
                onClick={() => onLaunchGame(false)}
                className="inline-flex items-center gap-1.5 px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 text-white dark:text-slate-950 transition-colors cursor-pointer whitespace-nowrap shrink-0"
              >
                <Play className="w-3.5 h-3.5" aria-hidden="true" />
                <span>Launch Game</span>
              </button>
              {isDesktop && game.launcher === 'Steam' && game.steamAppId && (
                <button
                  type="button"
                  onClick={() => onLaunchGame(true)}
                  className="inline-flex items-center gap-1.5 px-3 py-2 min-h-[40px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors cursor-pointer whitespace-nowrap shrink-0"
                >
                  <span>Run .exe</span>
                </button>
              )}
            </div>
          </div>

          {launchStatusNote && (
            <p className="text-xs font-medium text-lime-700 dark:text-lime-400">
              {launchStatusNote}
            </p>
          )}

          {/* Dedicated Top-Level Category Switcher separating NVIDIA Inspector from DLSS 5 Neural Rendering */}
          <div
            role="tablist"
            aria-label="Game configuration sections"
            className="flex flex-wrap items-center gap-2 pt-1"
          >
            <button
              type="button"
              role="tab"
              aria-selected={activeTab === 'inspector'}
              onClick={() => onSetTab('inspector')}
              className={`px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg transition-colors cursor-pointer whitespace-nowrap tabular-nums ${
                activeTab === 'inspector'
                  ? 'bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-950'
                  : 'bg-slate-100 dark:bg-slate-900 text-slate-700 dark:text-slate-300 hover:bg-slate-200 dark:hover:bg-slate-800'
              }`}
            >
              NVIDIA Profile Inspector ({modifiedInspectorCount})
            </button>

            <button
              type="button"
              role="tab"
              aria-selected={activeTab === 'dlss5'}
              onClick={() => onSetTab('dlss5')}
              className={`px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg transition-colors cursor-pointer whitespace-nowrap ${
                activeTab === 'dlss5'
                  ? 'bg-lime-700 dark:bg-lime-600 text-white dark:text-slate-950'
                  : 'bg-slate-100 dark:bg-slate-900 text-slate-700 dark:text-slate-300 hover:bg-slate-200 dark:hover:bg-slate-800'
              }`}
            >
              DLSS 5 Neural Rendering{' '}
              {game.dlss5.installed && game.dlss5.enabled
                ? '· Files installed'
                : game.dlss5.installed
                  ? '· Installed (Paused)'
                  : game.dlss5.installStatus === 'incomplete'
                    ? '· Repair Needed'
                    : ''}
            </button>

            <button
              type="button"
              role="tab"
              aria-selected={activeTab === 'customization'}
              onClick={() => onSetTab('customization')}
              className={`px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg transition-colors cursor-pointer whitespace-nowrap ${
                activeTab === 'customization'
                  ? 'bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-950'
                  : 'bg-slate-100 dark:bg-slate-900 text-slate-700 dark:text-slate-300 hover:bg-slate-200 dark:hover:bg-slate-800'
              }`}
            >
              Artwork &amp; Title Theme
            </button>
          </div>
        </div>
      </div>

      {/* TAB 1: PURE NVIDIA PROFILE INSPECTOR */}
      {activeTab === 'inspector' && (
        <div className="space-y-4">
          <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-4 space-y-3">
            <div className="flex flex-col lg:flex-row lg:items-center justify-between gap-3">
              <div className="flex flex-wrap items-center gap-2.5 flex-1">
                <div
                  role="group"
                  aria-label="Inspector skill mode"
                  className="inline-flex items-center p-1 rounded-lg bg-slate-100 dark:bg-slate-900 border border-slate-200 dark:border-slate-800"
                >
                  <button
                    type="button"
                    aria-pressed={viewComplexity === 'basic'}
                    onClick={() => onSetViewComplexity('basic')}
                    className={`px-3 py-1.5 min-h-[34px] text-xs font-semibold rounded-md transition-colors cursor-pointer whitespace-nowrap ${
                      viewComplexity === 'basic'
                        ? 'bg-white dark:bg-slate-800 text-slate-900 dark:text-white shadow-xs'
                        : 'text-slate-600 dark:text-slate-400'
                    }`}
                  >
                    Basic View
                  </button>
                  <button
                    type="button"
                    aria-pressed={viewComplexity === 'advanced'}
                    onClick={() => onSetViewComplexity('advanced')}
                    className={`px-3 py-1.5 min-h-[34px] text-xs font-semibold rounded-md transition-colors cursor-pointer whitespace-nowrap ${
                      viewComplexity === 'advanced'
                        ? 'bg-white dark:bg-slate-800 text-slate-900 dark:text-white shadow-xs'
                        : 'text-slate-600 dark:text-slate-400'
                    }`}
                  >
                    Advanced View
                  </button>
                </div>

                <div className="relative flex-1 min-w-[220px] max-w-sm">
                  <label htmlFor="game-inspector-search" className="sr-only">
                    Search NVIDIA Inspector settings
                  </label>
                  <Search
                    className="w-3.5 h-3.5 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none"
                    aria-hidden="true"
                  />
                  <input
                    id="game-inspector-search"
                    type="search"
                    value={paramSearch}
                    onChange={(e) => setParamSearch(e.target.value)}
                    placeholder={
                      viewComplexity === 'advanced'
                        ? 'Filter DRS setting or 0x ID...'
                        : 'Filter resolution, refresh rate, AA...'
                    }
                    className="w-full pl-8 pr-3 py-1.5 min-h-[40px] text-xs rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800"
                  />
                </div>
              </div>

              <div className="flex flex-wrap items-center gap-2">
                <input
                  ref={nipFileInputRef}
                  type="file"
                  accept=".nip,.xml"
                  onChange={handleNipFileSelected}
                  className="hidden"
                />
                <button
                  type="button"
                  disabled={applyingDriver}
                  onClick={handleApplyToNvidiaDriver}
                  title={
                    isDesktop
                      ? 'Writes NVIDIA DRS settings to C:\\ProgramData\\NVIDIA Corporation\\Drs (prompts Windows UAC administrator permission if needed)'
                      : 'Generate .nip profile for NVIDIA Driver'
                  }
                  className="inline-flex items-center gap-1.5 px-3.5 py-1.5 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 disabled:opacity-60 text-white dark:text-slate-950 transition-colors cursor-pointer whitespace-nowrap"
                >
                  {isDesktop ? (
                    <ShieldCheck className="w-3.5 h-3.5" aria-hidden="true" />
                  ) : (
                    <CheckCircle2 className="w-3.5 h-3.5" aria-hidden="true" />
                  )}
                  <span>
                    {applyingDriver
                      ? isDesktop
                        ? 'Applying via UAC...'
                        : 'Applying to Driver...'
                      : isDesktop
                        ? 'Apply to NVIDIA Driver (Admin)'
                        : 'Apply to NVIDIA Driver'}
                  </span>
                </button>
                <button
                  type="button"
                  onClick={handleImportNipClick}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[40px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer whitespace-nowrap"
                >
                  <Upload className="w-3.5 h-3.5" aria-hidden="true" />
                  <span>Import .nip</span>
                </button>
                <button
                  type="button"
                  onClick={handleExportNip}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[40px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer whitespace-nowrap"
                >
                  <Download className="w-3.5 h-3.5" aria-hidden="true" />
                  <span>Export .nip</span>
                </button>
                <button
                  type="button"
                  aria-pressed={modifiedOnly}
                  onClick={() => setModifiedOnly((v) => !v)}
                  className={`px-3 py-1.5 min-h-[40px] text-xs font-medium rounded-lg border cursor-pointer whitespace-nowrap ${
                    modifiedOnly
                      ? 'bg-lime-50 dark:bg-lime-950/40 border-lime-600/50 text-lime-800 dark:text-lime-300 font-semibold'
                      : 'bg-white dark:bg-slate-900 border-slate-200 dark:border-slate-800 text-slate-700 dark:text-slate-300'
                  }`}
                >
                  Modified Only
                </button>
                <button
                  type="button"
                  onClick={onResetDriverSettings}
                  disabled={modifiedInspectorCount === 0}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[40px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-300 disabled:opacity-40 cursor-pointer whitespace-nowrap"
                >
                  <RotateCcw className="w-3.5 h-3.5" aria-hidden="true" />
                  <span>Reset DRS</span>
                </button>
              </div>
            </div>

            {nipStatusMessage && (
              <p className="text-xs font-medium text-lime-700 dark:text-lime-400">
                {nipStatusMessage}
              </p>
            )}

            <div className="flex flex-wrap items-center gap-1.5">
              {(['All', ...INSPECTOR_CATEGORIES] as const).map((cat) => {
                const selected = selectedCategory === cat;
                return (
                  <button
                    key={cat}
                    type="button"
                    onClick={() => setSelectedCategory(cat)}
                    className={`px-3 py-1.5 min-h-[36px] text-xs font-medium rounded-md transition-colors cursor-pointer whitespace-nowrap ${
                      selected
                        ? 'bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-950 font-semibold'
                        : 'bg-slate-100 dark:bg-slate-900 text-slate-600 dark:text-slate-400 hover:bg-slate-200 dark:hover:bg-slate-800'
                    }`}
                  >
                    {cat}
                  </button>
                );
              })}
            </div>
          </div>

          {INSPECTOR_CATEGORIES.map((category) => {
            const items = visibleParameters.filter((p) => p.category === category);
            if (items.length === 0) return null;
            return (
              <section
                key={category}
                aria-label={category}
                className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass overflow-hidden"
              >
                <div className="px-5 py-3 border-b border-slate-200 dark:border-slate-800 bg-slate-50/80 dark:bg-slate-900/80 flex items-center justify-between">
                  <h2 className="font-display text-sm font-bold text-slate-900 dark:text-slate-100">
                    {category}
                  </h2>
                  <span className="text-xs text-slate-500 dark:text-slate-400 tabular-nums">
                    {items.length} {items.length === 1 ? 'parameter' : 'parameters'}
                  </span>
                </div>

                {viewComplexity === 'advanced' && (
                  <div className="hidden md:grid md:grid-cols-12 gap-4 px-5 py-2 text-xs font-medium text-slate-500 dark:text-slate-400 bg-slate-50/40 dark:bg-slate-950/30 border-b border-slate-200/70 dark:border-slate-800/80">
                    <div className="col-span-4">NVIDIA Inspector Parameter</div>
                    <div className="col-span-2">Setting ID</div>
                    <div className="col-span-4">Configured Value</div>
                    <div className="col-span-2 text-right">Raw Hex / Reset</div>
                  </div>
                )}

                <div className="divide-y divide-slate-200/70 dark:divide-slate-800/80">
                  {items.map((param) => {
                    const currentVal = game.driverOverrides[param.id] ?? param.defaultValue;
                    const modified = currentVal !== param.defaultValue;
                    const activeOpt =
                      param.options.find((o) => o.value === currentVal) ?? param.options[0];
                    const selectId = `drs-${param.id}`;

                    if (viewComplexity === 'basic') {
                      return (
                        <div
                          key={param.id}
                          className={`px-5 py-3.5 flex flex-col sm:flex-row sm:items-center justify-between gap-4 ${
                            modified ? 'bg-lime-50/45 dark:bg-lime-950/20' : ''
                          }`}
                        >
                          <div className="space-y-1 max-w-2xl">
                            <label
                              htmlFor={selectId}
                              className="text-sm font-semibold text-slate-900 dark:text-slate-100"
                            >
                              {param.basicLabel}
                            </label>
                            <p className="text-xs text-slate-500 dark:text-slate-400">
                              {param.basicDescription}
                            </p>
                          </div>

                          <div className="flex items-center gap-2 sm:w-72 shrink-0">
                            <select
                              id={selectId}
                              value={currentVal}
                              onChange={(e) =>
                                onUpdateDriverSetting(
                                  param.id,
                                  param.defaultValue,
                                  e.target.value,
                                )
                              }
                              style={{ minHeight: `${dpi.controlHeightPx}px` }}
                              className="flex-1 min-w-0 w-full px-3 py-1.5 text-xs rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800"
                            >
                              {param.options.map((opt) => (
                                <option key={opt.value} value={opt.value}>
                                  {opt.label}
                                </option>
                              ))}
                            </select>
                            <button
                              type="button"
                              disabled={!modified}
                              aria-label={`Reset ${param.basicLabel}`}
                              onClick={() =>
                                onUpdateDriverSetting(
                                  param.id,
                                  param.defaultValue,
                                  param.defaultValue,
                                )
                              }
                              style={{ minHeight: `${dpi.controlHeightPx}px` }}
                              className="px-2.5 rounded-lg border border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-400 disabled:opacity-30 cursor-pointer"
                            >
                              <RotateCcw className="w-3.5 h-3.5" aria-hidden="true" />
                            </button>
                          </div>
                        </div>
                      );
                    }

                    return (
                      <div
                        key={param.id}
                        className={`px-5 py-3 grid grid-cols-1 md:grid-cols-12 gap-3 md:gap-4 items-center ${
                          modified ? 'bg-lime-50/45 dark:bg-lime-950/20' : ''
                        }`}
                      >
                        <div className="md:col-span-4 min-w-0">
                          <label
                            htmlFor={selectId}
                            className="block text-xs sm:text-sm font-semibold text-slate-900 dark:text-slate-100"
                          >
                            {param.name}
                          </label>
                          <p className="text-xs text-slate-500 dark:text-slate-400 line-clamp-2 mt-0.5">
                            {param.advancedNote}
                          </p>
                        </div>

                        <div className="md:col-span-2 text-xs font-mono tabular-nums text-slate-600 dark:text-slate-400">
                          {param.hexSettingId} · {param.valueType}
                        </div>

                        <div className="md:col-span-4">
                          <select
                            id={selectId}
                            value={currentVal}
                            onChange={(e) =>
                              onUpdateDriverSetting(
                                param.id,
                                param.defaultValue,
                                e.target.value,
                              )
                            }
                            style={{ minHeight: `${dpi.controlHeightPx}px` }}
                            className="w-full px-3 py-1.5 text-xs rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800"
                          >
                            {param.options.map((opt) => (
                              <option key={opt.value} value={opt.value}>
                                {opt.label}
                              </option>
                            ))}
                          </select>
                        </div>

                        <div className="md:col-span-2 flex items-center justify-between md:justify-end gap-2">
                          <code className="text-xs font-mono tabular-nums text-slate-600 dark:text-slate-300">
                            {activeOpt.hexDword}
                          </code>
                          <button
                            type="button"
                            disabled={!modified}
                            aria-label={`Reset ${param.name}`}
                            onClick={() =>
                              onUpdateDriverSetting(
                                param.id,
                                param.defaultValue,
                                param.defaultValue,
                              )
                            }
                            className="p-2 min-h-[36px] min-w-[36px] inline-flex items-center justify-center rounded-md border border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-400 disabled:opacity-30 cursor-pointer"
                          >
                            <RotateCcw className="w-3.5 h-3.5" aria-hidden="true" />
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </section>
            );
          })}
        </div>
      )}

      {/* TAB 2: DEDICATED STANDALONE DLSS 5 NEURAL RENDERING STUDIO */}
      {activeTab === 'dlss5' && (
        <div className="space-y-4">
          {dlss5StatusMessage && (
            <div role={dlss5StatusMessage.kind === 'error' ? 'alert' : 'status'} className={`px-4 py-3 rounded-lg border flex items-center gap-2 text-xs ${dlss5StatusMessage.kind === 'error' ? 'text-red-700 dark:text-red-300 border-red-500/40' : dlss5StatusMessage.kind === 'success' ? 'text-lime-700 dark:text-lime-300 border-lime-500/40' : 'text-slate-600 dark:text-slate-300'}`}>
              {dlss5StatusMessage.kind === 'error' ? <AlertTriangle size={16} /> : dlss5StatusMessage.kind === 'success' ? <CheckCircle2 size={16} /> : <Info size={16} />}
              <span>{dlss5StatusMessage.text}</span>
            </div>
          )}
          <Dlss5StudioTab key={game.id}
            game={game}
            activeGpu={activeGpu}
            gpuPresetOptionalEnabled={gpuPresetOptionalEnabled}
            dlssCatalog={dlssCatalog}
            dependencies={dependencies}
            controlHeightPx={dpi.controlHeightPx}
            isDesktop={isDesktop}
            isInstalling={isInstallingDlss5}
            installProgress={dlss5InstallProgress}
            onUpdateDlss5={onUpdateDlss5}
            onInstallDlss5={onInstallDlss5}
            onUninstallDlss5={onUninstallDlss5}
            onVerifyDiskStatus={onVerifyDlss5Disk}
            onLaunchGame={onLaunchGame}
            onUpdateGameDlssVersionsOnly={onUpdateGameDlssVersionsOnly}
            onApplyGpuOptimal={onApplyGpuOptimalDlss5}
            onSetGpuPresetOptional={onSetGpuPresetOptional}
            onInstallAllDependencies={onInstallAllDependencies}
            onForceDisableDriverAa={() =>
              onUpdateDriverSetting('aa_mode_selector', 'app_controlled', 'off')
            }
            onOpenDlssDownloads={onOpenDlssDownloads}
          />
        </div>
      )}

      {/* TAB 3: STEAM API ARTWORK & PER-TITLE CUSTOMIZATION */}
      {activeTab === 'customization' && (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
          <section className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4">
            <h2 className="font-display text-base font-bold text-slate-900 dark:text-slate-100">
              Steam API Artwork &amp; Manual Cover Upload
            </h2>
            <p className="text-xs text-slate-600 dark:text-slate-400">
              Automatically fetches official Steam library header artwork using the game’s Steam
              AppID, or lets you supply a custom image URL or local cover image file.
            </p>

            <div className="space-y-3">
              <div>
                <label
                  htmlFor="steam-appid-input"
                  className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1"
                >
                  Steam AppID (Auto-Fetches Steam Header Artwork)
                </label>
                <div className="flex items-center gap-2">
                  <input
                    id="steam-appid-input"
                    type="text"
                    value={steamIdInput}
                    onChange={(e) => setSteamIdInput(e.target.value)}
                    placeholder="e.g. 1091500"
                    className="flex-1 px-3 py-2 min-h-[40px] text-xs font-mono rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800"
                  />
                  <button
                    type="button"
                    onClick={() =>
                      onUpdateCustomization({ steamAppId: steamIdInput.trim() || undefined })
                    }
                    className="px-3.5 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-950 cursor-pointer"
                  >
                    Sync Steam ID
                  </button>
                </div>
              </div>

              <div>
                <label
                  htmlFor="custom-artwork-url"
                  className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1"
                >
                  Manual Artwork URL Override
                </label>
                <div className="flex items-center gap-2">
                  <input
                    id="custom-artwork-url"
                    type="url"
                    value={artworkUrlInput}
                    onChange={(e) => setArtworkUrlInput(e.target.value)}
                    placeholder="https://..."
                    className="flex-1 px-3 py-2 min-h-[40px] text-xs rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800"
                  />
                  <button
                    type="button"
                    onClick={() =>
                      onUpdateCustomization({ customArtworkUrl: artworkUrlInput.trim() })
                    }
                    className="px-3.5 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 dark:bg-lime-600 text-white dark:text-slate-950 cursor-pointer"
                  >
                    Apply URL
                  </button>
                </div>
              </div>

              <div className="flex flex-wrap items-center gap-2 pt-1">
                <input
                  ref={artworkFileInputRef}
                  type="file"
                  accept="image/*"
                  onChange={handleLocalArtworkUpload}
                  className="hidden"
                />
                <button
                  type="button"
                  onClick={() => artworkFileInputRef.current?.click()}
                  className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[40px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 cursor-pointer"
                >
                  <ImagePlus className="w-3.5 h-3.5" aria-hidden="true" />
                  <span>Upload Local Cover File</span>
                </button>
                {game.customArtworkUrl && (
                  <button
                    type="button"
                    onClick={() => {
                      setArtworkUrlInput('');
                      onUpdateCustomization({ customArtworkUrl: '' });
                    }}
                    className="px-3.5 py-2 min-h-[40px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-700 text-slate-600 dark:text-slate-400 cursor-pointer"
                  >
                    Revert to Steam Artwork
                  </button>
                )}
              </div>
            </div>
          </section>

          <section className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4">
            <h2 className="font-display text-base font-bold text-slate-900 dark:text-slate-100">
              Per-Title Customization Theme
            </h2>
            <p className="text-xs text-slate-600 dark:text-slate-400">
              Assign a subtle per-title frame accent to distinguish profiles visually on their
              dedicated configuration page.
            </p>
            <div className="grid grid-cols-2 sm:grid-cols-3 gap-2.5">
              {(
                [
                  { id: 'default', label: 'System Default' },
                  { id: 'emerald', label: 'GeForce Emerald' },
                  { id: 'sky', label: 'Aero Sky' },
                  { id: 'amber', label: 'Cyber Amber' },
                  { id: 'rose', label: 'Crimson Signal' },
                  { id: 'violet', label: 'Quantum Violet' },
                ] as const
              ).map((item) => {
                const selected = game.titleAccent === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    aria-pressed={selected}
                    onClick={() => onUpdateCustomization({ titleAccent: item.id })}
                    className={`px-3 py-2.5 min-h-[40px] text-xs font-semibold rounded-lg border transition-colors cursor-pointer ${
                      selected
                        ? 'bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-950 border-slate-900 dark:border-slate-100'
                        : 'bg-white dark:bg-slate-900 border-slate-200 dark:border-slate-800 text-slate-700 dark:text-slate-300'
                    }`}
                  >
                    {item.label}
                  </button>
                );
              })}
            </div>
          </section>
        </div>
      )}
    </div>
  );
};
