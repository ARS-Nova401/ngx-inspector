import React, { useEffect, useRef, useState } from 'react';
import {
  AlertTriangle,
  Check,
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  Clock,
  ClipboardCopy,
  Download,
  Eye,
  FolderOpen,
  FolderSearch,
  HardDriveDownload,
  ImagePlus,
  Play,
  RefreshCw,
  RotateCcw,
  Search,
  Share2,
  ShieldCheck,
  Upload,
  X,
} from 'lucide-react';
import { INSPECTOR_CATEGORIES, INSPECTOR_PARAMETERS } from '../data/catalog';
import type {
  DarkThemeVariant,
  DlssVersionRecord,
  GameDetailTab,
  GameDlss5Settings,
  GameProfile,
  InspectorCategory,
  ModDependencyRecord,
  RtxGpuSpec,
  ThemeMode,
  TitleThemeAccent,
  ViewComplexity,
  WorkspaceWidth,
} from '../types/domain';
import {
  type Dlss5InstallProgressEvent,
  type NgxIndicatorStatus,
  desktopGetNgxDlssIndicator,
  desktopRemoveCustomArtwork,
  desktopSaveCustomArtwork,
  desktopSetNgxDlssIndicator,
} from '../utils/desktopBridge';
import {
  type StatusTone,
  buildGameDiagnosticsReport,
  deriveThreePartGameStatus,
  describeFileChanges,
  sanitizeRelativeArtifactName,
} from '../utils/diagnosticsAndStatus';
import {
  getMissingStackDependencies,
  isMultiplayerInjectionLocked,
} from '../utils/dlss5Engine';
import { buildShareableRegistryEntry } from '../utils/drsPresets';
import {
  type ComputedDpiLayout,
  exportGameToNipXml,
  importNipXmlOverrides,
} from '../utils/dpiAndNip';
import { Dlss5StudioTab } from './Dlss5StudioTab';
import { GameArtwork } from './GameArtwork';

interface GameDetailPageProps {
  game: GameProfile;
  allGames: GameProfile[];
  navigableGames?: GameProfile[];
  appVersion?: string;
  activeTab: GameDetailTab;
  viewComplexity: ViewComplexity;
  activeGpu: RtxGpuSpec;
  gpuPresetOptionalEnabled: boolean;
  dlssCatalog: DlssVersionRecord[];
  dependencies: ModDependencyRecord[];
  dpi: ComputedDpiLayout;
  workspaceWidth: WorkspaceWidth;
  theme?: ThemeMode;
  darkVariant?: DarkThemeVariant;
  isDesktop: boolean;
  isInstallingDlss5?: boolean;
  dlss5InstallProgress?: Dlss5InstallProgressEvent | null;
  dlss5StatusMessage?: string | null;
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
  onInstallDlss5: () => void;
  onUninstallDlss5: (resetDriverDrs?: boolean) => Promise<boolean> | boolean | void;
  onUpdateGameDlssVersionsOnly: () => void;
  onApplyGpuOptimalDlss5: () => void;
  onSetGpuPresetOptional: (enabled: boolean) => void;
  onInstallAllDependencies: () => void;
  onInspectGameDlssVersions?: () => Promise<void> | void;
  onSwapGameDlssDlls?: (
    srVersion?: string | null,
    fgVersion?: string | null,
    rrVersion?: string | null,
  ) => Promise<string | null>;
  onRestoreGameDlssDlls?: () => Promise<string | null>;
  onUpdateCustomization: (patch: {
    customArtworkUrl?: string;
    steamAppId?: string;
    titleAccent?: TitleThemeAccent;
  }) => void;
  onOpenDlssDownloads: () => void;
  onToggleAcrylicDark?: () => void;
}

const ACCENT_BORDER_CLASSES: Record<TitleThemeAccent, string> = {
  default: 'border-slate-200 dark:border-slate-800',
  emerald: 'border-emerald-500/45',
  sky: 'border-sky-500/45',
  amber: 'border-amber-500/45',
  rose: 'border-rose-500/45',
  violet: 'border-violet-500/45',
};

function renderStatusToneIcon(tone: StatusTone) {
  if (tone === 'good') {
    return (
      <CheckCircle2
        className="w-3.5 h-3.5 shrink-0 text-lime-600 dark:text-lime-400"
        aria-hidden="true"
      />
    );
  }
  if (tone === 'warn' || tone === 'bad') {
    return (
      <AlertTriangle
        className={`w-3.5 h-3.5 shrink-0 ${
          tone === 'bad'
            ? 'text-red-600 dark:text-red-400'
            : 'text-amber-600 dark:text-amber-400'
        }`}
        aria-hidden="true"
      />
    );
  }
  return (
    <Clock
      className="w-3.5 h-3.5 shrink-0 text-slate-400 dark:text-slate-500"
      aria-hidden="true"
    />
  );
}

function getStatusToneTextClass(tone: StatusTone): string {
  if (tone === 'good') return 'text-lime-700 dark:text-lime-400';
  if (tone === 'warn') return 'text-amber-700 dark:text-amber-400';
  if (tone === 'bad') return 'text-red-700 dark:text-red-400';
  return 'text-slate-700 dark:text-slate-200';
}

async function copyPlainTextToClipboard(text: string): Promise<boolean> {
  if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      // Fall back to hidden textarea below
    }
  }
  if (typeof document === 'undefined') return false;
  try {
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.setAttribute('readonly', 'true');
    ta.style.position = 'fixed';
    ta.style.opacity = '0';
    ta.style.pointerEvents = 'none';
    document.body.appendChild(ta);
    ta.select();
    const ok = document.execCommand('copy');
    document.body.removeChild(ta);
    return ok;
  } catch {
    return false;
  }
}

export const GameDetailPage: React.FC<GameDetailPageProps> = ({
  game,
  allGames,
  navigableGames,
  appVersion = '0.9.0',
  activeTab,
  viewComplexity,
  activeGpu,
  gpuPresetOptionalEnabled,
  dlssCatalog,
  dependencies,
  dpi,
  theme,
  darkVariant,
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
  onInspectGameDlssVersions,
  onSwapGameDlssDlls,
  onRestoreGameDlssDlls,
  onUpdateCustomization,
  onOpenDlssDownloads,
  onToggleAcrylicDark,
}) => {
  const [paramSearch, setParamSearch] = useState('');
  const [selectedCategory, setSelectedCategory] = useState<InspectorCategory | 'All'>('All');
  const [modifiedOnly, setModifiedOnly] = useState(false);
  const [nipStatusMessage, setNipStatusMessage] = useState<string | null>(null);
  const [applyingDriver, setApplyingDriver] = useState(false);
  const [copiedDiagnostics, setCopiedDiagnostics] = useState(false);

  const [shareOpen, setShareOpen] = useState(false);
  const [shareAuthor, setShareAuthor] = useState('Community Contributor');
  const [shareCopied, setShareCopied] = useState(false);

  const [ngxStatus, setNgxStatus] = useState<NgxIndicatorStatus | null>(null);
  const [ngxBusy, setNgxBusy] = useState(false);
  const [artworkNote, setArtworkNote] = useState<string | null>(null);

  const [steamIdInput, setSteamIdInput] = useState(game.steamAppId ?? '');
  const [artworkUrlInput, setArtworkUrlInput] = useState(game.customArtworkUrl ?? '');
  const nipFileInputRef = useRef<HTMLInputElement | null>(null);
  const artworkFileInputRef = useRef<HTMLInputElement | null>(null);
  const scrollContainerRef = useRef<HTMLDivElement | null>(null);
  const copyResetTimerRef = useRef<number | null>(null);

  // Sync per-game input fields and reset modal inner scroll when switching games via Prev/Next
  useEffect(() => {
    setSteamIdInput(game.steamAppId ?? '');
    setArtworkUrlInput(game.customArtworkUrl ?? '');
    setNipStatusMessage(null);
    setCopiedDiagnostics(false);
    setArtworkNote(null);
    if (scrollContainerRef.current) {
      scrollContainerRef.current.scrollTop = 0;
    }
  }, [game.id, game.steamAppId, game.customArtworkUrl]);

  useEffect(() => {
    if (!isDesktop || activeTab !== 'inspector') return;
    let cancelled = false;
    void desktopGetNgxDlssIndicator()
      .then((res) => {
        if (!cancelled && res) setNgxStatus(res);
      })
      .catch(() => {
        // Registry status read is optional on non-Windows hosts
      });
    return () => {
      cancelled = true;
    };
  }, [isDesktop, activeTab]);

  // Lock background page scroll while modal is open so library scroll position never shifts
  useEffect(() => {
    const prevOverflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    return () => {
      document.body.style.overflow = prevOverflow;
      if (copyResetTimerRef.current !== null) {
        window.clearTimeout(copyResetTimerRef.current);
      }
    };
  }, []);

  // Close modal with Escape key while preserving exact library search, filters, sort, and scroll
  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        onBackToLibrary();
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [onBackToLibrary]);

  const activeList = navigableGames && navigableGames.length > 0 ? navigableGames : allGames;
  const currentIndex = activeList.findIndex((g) => g.id === game.id);
  const hasPrevNext = activeList.length > 1 && currentIndex !== -1;
  const prevGame = hasPrevNext
    ? activeList[(currentIndex - 1 + activeList.length) % activeList.length]
    : null;
  const nextGame = hasPrevNext
    ? activeList[(currentIndex + 1) % activeList.length]
    : null;

  const threePart = deriveThreePartGameStatus(game);
  const drift = describeFileChanges(game.dlss5);
  const locked = isMultiplayerInjectionLocked(
    game.isMultiplayer,
    game.dlss5.multiplayerOverrideUnlocked,
  );
  const missingDeps = getMissingStackDependencies(game.dlss5.overrideStack, dependencies);
  const installActionDisabled =
    locked || isInstallingDlss5 || (!isDesktop && missingDeps.length > 0);
  const headerDisabledReason = locked
    ? `Install locked by ${game.antiCheatName ?? 'online anti-cheat'} safety gate — unlock in DLSS 5 tab only for offline play.`
    : !isDesktop && missingDeps.length > 0
      ? 'Pre-fetch required upstream packages below to simulate installation in web preview.'
      : null;

  const handleCopyDiagnostics = async () => {
    const report = buildGameDiagnosticsReport({
      appVersion,
      game,
      lastError: game.dlss5.lastError ?? null,
    });
    const ok = await copyPlainTextToClipboard(report);
    if (ok) {
      setCopiedDiagnostics(true);
      if (copyResetTimerRef.current !== null) {
        window.clearTimeout(copyResetTimerRef.current);
      }
      copyResetTimerRef.current = window.setTimeout(() => {
        setCopiedDiagnostics(false);
      }, 2400);
    }
  };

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
          setNipStatusMessage(`Saved .nip profile (${sanitizeRelativeArtifactName(savedPath)})`);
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

  const handleLocalArtworkUpload = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    setArtworkNote(null);

    if (isDesktop) {
      try {
        const buffer = await file.arrayBuffer();
        const bytes = Array.from(new Uint8Array(buffer));
        const savedUri = await desktopSaveCustomArtwork(game.id, bytes);
        if (savedUri) {
          setArtworkUrlInput(savedUri);
          onUpdateCustomization({ customArtworkUrl: savedUri });
          setArtworkNote('Custom cover image saved to app artwork cache.');
          return;
        }
      } catch (err) {
        setArtworkNote(
          err instanceof Error ? err.message : 'Failed saving custom artwork to disk.',
        );
        return;
      }
    }

    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        setArtworkUrlInput(reader.result);
        onUpdateCustomization({ customArtworkUrl: reader.result });
      }
    };
    reader.readAsDataURL(file);
  };

  const modifiedInspectorCount = Object.keys(game.driverOverrides).length;
  const isAcrylicDarkActive = theme === 'dark' && darkVariant === 'acrylic_dark';

  return (
    <div
      className="fixed inset-0 z-40 bg-slate-950/70 backdrop-blur-xs flex items-center justify-center p-2.5 sm:p-5"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) {
          onBackToLibrary();
        }
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="game-detail-modal-title"
        className={`w-full max-w-[1380px] h-[calc(100vh-1.25rem)] sm:h-[calc(100vh-2.5rem)] rounded-2xl border ${
          ACCENT_BORDER_CLASSES[game.titleAccent] ?? ACCENT_BORDER_CLASSES.default
        } aero-glass shadow-2xl flex flex-col overflow-hidden`}
      >
        {/* PINNED TOP HEADER: Prev/Next + Cover + Title + Main Actions + 3-Part Status + Tabs */}
        <header className="shrink-0 border-b border-slate-200 dark:border-slate-800/90 bg-white/85 dark:bg-slate-950/80 px-4 sm:px-6 pt-3.5 pb-3 space-y-3">
          {/* Row 1: Modal Utility Bar (Prev / Next, Quick Switcher, Copy Diagnostics, Acrylic Look, Close X) */}
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2">
              <div
                role="group"
                aria-label="Browse filtered games"
                className="inline-flex items-center rounded-lg border border-slate-200 dark:border-slate-800 bg-slate-50 dark:bg-slate-900 p-0.5"
              >
                <button
                  type="button"
                  disabled={!prevGame}
                  aria-label={prevGame ? `Previous game: ${prevGame.title}` : 'Previous game'}
                  onClick={() => prevGame && onSwitchGame(prevGame.id)}
                  className="inline-flex items-center gap-1 px-2.5 py-1.5 min-h-[32px] text-xs font-medium rounded-md text-slate-700 dark:text-slate-200 hover:bg-white dark:hover:bg-slate-800 disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer whitespace-nowrap"
                >
                  <ChevronLeft className="w-3.5 h-3.5" aria-hidden="true" />
                  <span>Previous</span>
                </button>
                <span className="px-2 text-[11px] font-mono tabular-nums text-slate-500 dark:text-slate-400">
                  {currentIndex !== -1 ? `${currentIndex + 1} / ${activeList.length}` : `${allGames.length}`}
                </span>
                <button
                  type="button"
                  disabled={!nextGame}
                  aria-label={nextGame ? `Next game: ${nextGame.title}` : 'Next game'}
                  onClick={() => nextGame && onSwitchGame(nextGame.id)}
                  className="inline-flex items-center gap-1 px-2.5 py-1.5 min-h-[32px] text-xs font-medium rounded-md text-slate-700 dark:text-slate-200 hover:bg-white dark:hover:bg-slate-800 disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer whitespace-nowrap"
                >
                  <span>Next</span>
                  <ChevronRight className="w-3.5 h-3.5" aria-hidden="true" />
                </button>
              </div>

              <label htmlFor="quick-game-switcher" className="sr-only">
                Jump to game
              </label>
              <select
                id="quick-game-switcher"
                value={game.id}
                onChange={(e) => onSwitchGame(e.target.value)}
                className="hidden md:block px-2.5 py-1.5 min-h-[34px] max-w-[260px] text-xs font-medium rounded-lg bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 border border-slate-200 dark:border-slate-800"
              >
                {activeList.map((item) => (
                  <option key={item.id} value={item.id}>
                    {item.title} ({item.executable})
                  </option>
                ))}
              </select>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              {onToggleAcrylicDark && (
                <button
                  type="button"
                  aria-pressed={isAcrylicDarkActive}
                  onClick={onToggleAcrylicDark}
                  className={`hidden sm:inline-flex items-center px-2.5 py-1.5 min-h-[34px] text-xs font-medium rounded-lg border transition-colors cursor-pointer whitespace-nowrap ${
                    isAcrylicDarkActive
                      ? 'border-lime-600/60 bg-lime-50 dark:bg-lime-950/40 text-lime-800 dark:text-lime-300 font-semibold'
                      : 'border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800'
                  }`}
                >
                  Dark Aero Acrylic
                </button>
              )}

              <button
                type="button"
                onClick={() => void handleCopyDiagnostics()}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[34px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors cursor-pointer whitespace-nowrap"
              >
                {copiedDiagnostics ? (
                  <Check className="w-3.5 h-3.5 text-lime-600 dark:text-lime-400" aria-hidden="true" />
                ) : (
                  <ClipboardCopy className="w-3.5 h-3.5" aria-hidden="true" />
                )}
                <span>{copiedDiagnostics ? 'Copied Diagnostics' : 'Copy Diagnostics'}</span>
              </button>

              <button
                type="button"
                aria-label="Close game details"
                onClick={onBackToLibrary}
                className="inline-flex items-center gap-1 px-2.5 py-1.5 min-h-[34px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-100 dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-200 dark:hover:bg-slate-800 transition-colors cursor-pointer whitespace-nowrap"
              >
                <X className="w-4 h-4" aria-hidden="true" />
                <span className="hidden sm:inline">Close (Esc)</span>
              </button>
            </div>
          </div>

          {/* Row 2: Cover + Title + Unboxed Metadata + Primary Actions (Install/Repair, Play, Verify) */}
          <div className="flex flex-col lg:flex-row lg:items-center justify-between gap-4">
            <div className="flex items-center gap-4 min-w-0">
              <GameArtwork
                game={game}
                className="w-28 sm:w-36 aspect-[460/215] rounded-lg border border-slate-200/80 dark:border-slate-800 shrink-0"
              />
              <div className="min-w-0 space-y-1">
                <h1
                  id="game-detail-modal-title"
                  className="font-display text-xl sm:text-2xl font-bold text-slate-900 dark:text-slate-100 truncate"
                >
                  {game.title}
                </h1>
                <div className="flex flex-wrap items-center gap-1.5 text-xs text-slate-500 dark:text-slate-400 tabular-nums">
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
                  <span>{game.hasNativeDlss ? 'Native DLSS' : 'No Native DLSS'}</span>
                  {isDesktop && onOpenGameFolder && (
                    <>
                      <span aria-hidden="true">·</span>
                      <button
                        type="button"
                        onClick={() => onOpenGameFolder(game.installPath)}
                        className="inline-flex items-center gap-1 font-medium text-lime-700 dark:text-lime-400 hover:underline cursor-pointer whitespace-nowrap"
                      >
                        <FolderOpen className="w-3.5 h-3.5" aria-hidden="true" />
                        <span>Open Folder</span>
                      </button>
                    </>
                  )}
                </div>
                {headerDisabledReason && (
                  <p className="text-xs font-medium text-amber-700 dark:text-amber-400">
                    {headerDisabledReason}
                  </p>
                )}
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2 shrink-0">
              {(!game.dlss5.installed || threePart.needsRepair) ? (
                <button
                  type="button"
                  disabled={installActionDisabled}
                  onClick={onInstallDlss5}
                  className="inline-flex items-center gap-1.5 px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 text-white dark:text-slate-950 disabled:opacity-40 disabled:cursor-not-allowed transition-colors cursor-pointer whitespace-nowrap shrink-0"
                >
                  <HardDriveDownload className="w-3.5 h-3.5" aria-hidden="true" />
                  <span>
                    {isInstallingDlss5
                      ? dlss5InstallProgress
                        ? `Installing (${dlss5InstallProgress.stepIndex}/${dlss5InstallProgress.totalSteps})...`
                        : 'Installing...'
                      : threePart.needsRepair
                        ? 'Repair'
                        : 'Install DLSS 5'}
                  </span>
                </button>
              ) : (
                <button
                  type="button"
                  disabled={installActionDisabled}
                  onClick={onInstallDlss5}
                  className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-40 cursor-pointer whitespace-nowrap shrink-0"
                >
                  <HardDriveDownload className="w-3.5 h-3.5" aria-hidden="true" />
                  <span>Re-Apply Stack</span>
                </button>
              )}

              <button
                type="button"
                onClick={() => onLaunchGame(false)}
                className={`inline-flex items-center gap-1.5 px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg transition-colors cursor-pointer whitespace-nowrap shrink-0 ${
                  game.dlss5.installed && !threePart.needsRepair
                    ? 'bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 text-white dark:text-slate-950'
                    : 'border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800'
                }`}
              >
                <Play className="w-3.5 h-3.5" aria-hidden="true" />
                <span>Play</span>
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

              {onVerifyDlss5Disk && (
                <button
                  type="button"
                  disabled={isInstallingDlss5}
                  onClick={onVerifyDlss5Disk}
                  className="inline-flex items-center gap-1.5 px-3 py-2 min-h-[40px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-40 cursor-pointer whitespace-nowrap shrink-0"
                >
                  <FolderSearch className="w-3.5 h-3.5" aria-hidden="true" />
                  <span>Verify Folder</span>
                </button>
              )}
            </div>
          </div>

          {/* Row 3: Three Separate Evidence-Backed Per-Game States */}
          <div
            aria-label="Per-game runtime verification states"
            className="grid grid-cols-1 md:grid-cols-3 divide-y md:divide-y-0 md:divide-x divide-slate-200 dark:divide-slate-800 rounded-xl border border-slate-200 dark:border-slate-800 bg-slate-50/80 dark:bg-slate-900/65"
          >
            <div className="px-3.5 py-2.5 flex items-start gap-2.5 min-w-0">
              <div className="pt-0.5">{renderStatusToneIcon(threePart.filesInstalled.tone)}</div>
              <div className="min-w-0">
                <div className="flex items-center gap-1.5 text-xs">
                  <span className="font-medium text-slate-500 dark:text-slate-400">
                    Files installed:
                  </span>
                  <span
                    className={`font-semibold ${getStatusToneTextClass(threePart.filesInstalled.tone)}`}
                  >
                    {threePart.filesInstalled.label}
                  </span>
                </div>
                <p className="text-[11px] text-slate-500 dark:text-slate-400 truncate">
                  {threePart.filesInstalled.detail}
                </p>
              </div>
            </div>

            <div className="px-3.5 py-2.5 flex items-start gap-2.5 min-w-0">
              <div className="pt-0.5">{renderStatusToneIcon(threePart.modLoadedLastLaunch.tone)}</div>
              <div className="min-w-0">
                <div className="flex items-center gap-1.5 text-xs">
                  <span className="font-medium text-slate-500 dark:text-slate-400">
                    Mod loaded on last launch:
                  </span>
                  <span
                    className={`font-semibold ${getStatusToneTextClass(threePart.modLoadedLastLaunch.tone)}`}
                  >
                    {threePart.modLoadedLastLaunch.label}
                  </span>
                </div>
                <p className="text-[11px] text-slate-500 dark:text-slate-400 truncate">
                  {threePart.modLoadedLastLaunch.detail}
                </p>
              </div>
            </div>

            <div className="px-3.5 py-2.5 flex items-start gap-2.5 min-w-0">
              <div className="pt-0.5">
                {renderStatusToneIcon(threePart.neuralRenderingVerified.tone)}
              </div>
              <div className="min-w-0">
                <div className="flex items-center gap-1.5 text-xs">
                  <span className="font-medium text-slate-500 dark:text-slate-400">
                    Neural Rendering verified:
                  </span>
                  <span
                    className={`font-semibold ${getStatusToneTextClass(threePart.neuralRenderingVerified.tone)}`}
                  >
                    {threePart.neuralRenderingVerified.label}
                  </span>
                </div>
                <p className="text-[11px] text-slate-500 dark:text-slate-400 truncate">
                  {threePart.neuralRenderingVerified.detail}
                </p>
              </div>
            </div>
          </div>

          {/* Row 4: Section Tabs */}
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div
              role="tablist"
              aria-label="Game configuration sections"
              className="flex flex-wrap items-center gap-2"
            >
              <button
                type="button"
                role="tab"
                aria-selected={activeTab === 'dlss5'}
                onClick={() => onSetTab('dlss5')}
                className={`px-3.5 py-1.5 min-h-[36px] text-xs font-semibold rounded-lg transition-colors cursor-pointer whitespace-nowrap ${
                  activeTab === 'dlss5'
                    ? 'bg-lime-700 dark:bg-lime-600 text-white dark:text-slate-950'
                    : 'bg-slate-100 dark:bg-slate-900 text-slate-700 dark:text-slate-300 hover:bg-slate-200 dark:hover:bg-slate-800'
                }`}
              >
                DLSS 5 Neural Rendering
              </button>

              <button
                type="button"
                role="tab"
                aria-selected={activeTab === 'inspector'}
                onClick={() => onSetTab('inspector')}
                className={`px-3.5 py-1.5 min-h-[36px] text-xs font-semibold rounded-lg transition-colors cursor-pointer whitespace-nowrap tabular-nums ${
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
                aria-selected={activeTab === 'customization'}
                onClick={() => onSetTab('customization')}
                className={`px-3.5 py-1.5 min-h-[36px] text-xs font-semibold rounded-lg transition-colors cursor-pointer whitespace-nowrap ${
                  activeTab === 'customization'
                    ? 'bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-950'
                    : 'bg-slate-100 dark:bg-slate-900 text-slate-700 dark:text-slate-300 hover:bg-slate-200 dark:hover:bg-slate-800'
                }`}
              >
                Artwork &amp; Title Theme
              </button>
            </div>

            {(launchStatusNote || dlss5StatusMessage) && (
              <p className="text-xs font-medium text-lime-700 dark:text-lime-400 truncate max-w-xl">
                {launchStatusNote ?? dlss5StatusMessage}
              </p>
            )}
          </div>
        </header>

        {/* SCROLLABLE MODAL DETAILS BODY */}
        <div
          ref={scrollContainerRef}
          className="flex-1 min-h-0 overflow-y-auto p-4 sm:p-6 space-y-5"
        >
          {/* Post-Update / Folder Verification Drift Banner (Never auto-reinstalls or claims "Steam update detected") */}
          {drift.hasDrift && (
            <section
              aria-label="Folder verification file changes"
              className="rounded-xl border border-amber-500/45 bg-amber-50/75 dark:bg-amber-950/25 p-4 flex flex-col lg:flex-row lg:items-center justify-between gap-4"
            >
              <div className="space-y-1.5 max-w-3xl">
                <div className="flex items-center gap-2 text-sm font-bold text-amber-900 dark:text-amber-200">
                  <AlertTriangle className="w-4 h-4 shrink-0 text-amber-600 dark:text-amber-400" aria-hidden="true" />
                  <span>{drift.headline}</span>
                </div>
                <p className="text-xs text-slate-700 dark:text-slate-300 leading-relaxed">
                  {drift.explanation}
                </p>
                {drift.changedFiles.length > 0 && (
                  <p className="text-xs text-amber-900 dark:text-amber-200">
                    <span className="font-semibold">Changed files: </span>
                    <span className="font-mono">{drift.changedFiles.join(' · ')}</span>
                  </p>
                )}
                {drift.missingFiles.length > 0 && (
                  <p className="text-xs text-amber-900 dark:text-amber-200">
                    <span className="font-semibold">Missing files: </span>
                    <span className="font-mono">{drift.missingFiles.join(' · ')}</span>
                  </p>
                )}
              </div>

              <div className="flex flex-wrap items-center gap-2 shrink-0">
                <button
                  type="button"
                  disabled={installActionDisabled}
                  onClick={onInstallDlss5}
                  className="inline-flex items-center gap-1.5 px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 text-white dark:text-slate-950 disabled:opacity-40 cursor-pointer whitespace-nowrap"
                >
                  <HardDriveDownload className="w-3.5 h-3.5" aria-hidden="true" />
                  <span>Repair</span>
                </button>
              </div>
            </section>
          )}

          {/* TAB 1: DEDICATED STANDALONE DLSS 5 NEURAL RENDERING STUDIO */}
          {activeTab === 'dlss5' && (
            <Dlss5StudioTab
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
              onInspectGameDlssVersions={onInspectGameDlssVersions}
              onSwapGameDlssDlls={onSwapGameDlssDlls}
              onRestoreGameDlssDlls={onRestoreGameDlssDlls}
              onForceDisableDriverAa={() =>
                onImportDriverOverrides({
                  aa_mode_selector: 'override',
                  aa_setting_samples: 'none',
                })
              }
              onOpenDlssDownloads={onOpenDlssDownloads}
            />
          )}

          {/* TAB 2: PURE NVIDIA PROFILE INSPECTOR */}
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
                      onClick={() => {
                        setShareCopied(false);
                        setShareOpen(true);
                      }}
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[40px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer whitespace-nowrap"
                    >
                      <Share2 className="w-3.5 h-3.5" aria-hidden="true" />
                      <span>Share Registry Entry</span>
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
                      title={
                        modifiedInspectorCount === 0
                          ? 'Reset DRS is disabled because all parameters match driver defaults'
                          : 'Reset modified DRS parameters to driver defaults'
                      }
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[40px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-300 disabled:opacity-40 cursor-pointer whitespace-nowrap"
                    >
                      <RotateCcw className="w-3.5 h-3.5" aria-hidden="true" />
                      <span>Reset DRS</span>
                    </button>
                  </div>
                </div>

                {modifiedInspectorCount === 0 && (
                  <p className="text-[11px] text-slate-500 dark:text-slate-400">
                    Reset DRS is disabled because no custom driver overrides are currently active on this profile.
                  </p>
                )}

                {nipStatusMessage && (
                  <p className="text-xs font-medium text-lime-700 dark:text-lime-400">
                    {nipStatusMessage}
                  </p>
                )}

                {/* Windows Registry Global NGX DLSS Indicator Toggle */}
                <div className="p-3 rounded-lg border border-slate-200/80 dark:border-slate-800 bg-slate-50/75 dark:bg-slate-900/60 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
                  <div className="min-w-0 space-y-0.5">
                    <div className="flex items-center gap-2 text-xs font-semibold text-slate-900 dark:text-slate-100">
                      <Eye className="w-3.5 h-3.5 text-lime-600 dark:text-lime-400 shrink-0" aria-hidden="true" />
                      <span>Windows Registry NGX DLSS Watermark Indicator</span>
                    </div>
                    <p className="text-[11px] text-slate-500 dark:text-slate-400 truncate">
                      {ngxStatus
                        ? `${ngxStatus.message} (${ngxStatus.registryPath})`
                        : isDesktop
                          ? 'Reads HKLM\\SOFTWARE\\NVIDIA Corporation\\Global\\NGXCore\\ShowDlssIndicator (0x400 / 0x0).'
                          : 'Displays active DLSS preset, resolution & SDK version in-game on Windows.'}
                    </p>
                  </div>
                  <div className="flex items-center gap-2 shrink-0">
                    {isDesktop && (
                      <>
                        <button
                          type="button"
                          disabled={ngxBusy}
                          onClick={async () => {
                            setNgxBusy(true);
                            try {
                              const nextEnabled = !(ngxStatus?.enabled ?? false);
                              const updated = await desktopSetNgxDlssIndicator(nextEnabled);
                              if (updated) {
                                setNgxStatus(updated);
                                setNipStatusMessage(updated.message);
                              }
                            } catch (err) {
                              setNipStatusMessage(
                                err instanceof Error
                                  ? err.message
                                  : 'Failed updating NGX ShowDlssIndicator registry value.',
                              );
                            } finally {
                              setNgxBusy(false);
                            }
                          }}
                          className={`px-3 py-1.5 min-h-[34px] text-xs font-semibold rounded-lg border cursor-pointer whitespace-nowrap disabled:opacity-50 ${
                            ngxStatus?.enabled
                              ? 'border-lime-600/60 bg-lime-50 dark:bg-lime-950/40 text-lime-800 dark:text-lime-300'
                              : 'border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200'
                          }`}
                        >
                          {ngxBusy
                            ? 'Updating Registry...'
                            : ngxStatus?.enabled
                              ? 'Indicator: ON (0x400)'
                              : 'Indicator: OFF (0x0)'}
                        </button>
                        <button
                          type="button"
                          disabled={ngxBusy}
                          onClick={async () => {
                            setNgxBusy(true);
                            try {
                              const fresh = await desktopGetNgxDlssIndicator();
                              if (fresh) setNgxStatus(fresh);
                            } finally {
                              setNgxBusy(false);
                            }
                          }}
                          aria-label="Refresh NGX registry indicator status"
                          className="p-2 min-h-[34px] min-w-[34px] inline-flex items-center justify-center rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
                        >
                          <RefreshCw className={`w-3.5 h-3.5 ${ngxBusy ? 'animate-spin' : ''}`} aria-hidden="true" />
                        </button>
                      </>
                    )}
                    {!isDesktop && (
                      <span className="text-[11px] font-mono text-slate-500 dark:text-slate-400">
                        Desktop Windows Only
                      </span>
                    )}
                  </div>
                </div>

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
                                  title={
                                    modified
                                      ? `Reset ${param.basicLabel} to default`
                                      : `${param.basicLabel} is already at driver default`
                                  }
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
                                title={
                                  modified
                                    ? `Reset ${param.name} to default`
                                    : `${param.name} is already at driver default`
                                }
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
                        className="px-3.5 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-950 cursor-pointer whitespace-nowrap"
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
                        className="px-3.5 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 dark:bg-lime-600 text-white dark:text-slate-950 cursor-pointer whitespace-nowrap"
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
                      className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[40px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 cursor-pointer whitespace-nowrap"
                    >
                      <ImagePlus className="w-3.5 h-3.5" aria-hidden="true" />
                      <span>Upload Local Cover File</span>
                    </button>
                    {game.customArtworkUrl && (
                      <button
                        type="button"
                        onClick={async () => {
                          if (
                            isDesktop &&
                            game.customArtworkUrl?.startsWith('ngx-artwork://')
                          ) {
                            await desktopRemoveCustomArtwork(game.id).catch(() => {});
                          }
                          setArtworkUrlInput('');
                          setArtworkNote(null);
                          onUpdateCustomization({ customArtworkUrl: '' });
                        }}
                        className="px-3.5 py-2 min-h-[40px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-700 text-slate-600 dark:text-slate-400 cursor-pointer whitespace-nowrap"
                      >
                        Revert to Steam Artwork
                      </button>
                    )}
                  </div>
                  {artworkNote && (
                    <p className="text-xs font-medium text-lime-700 dark:text-lime-400">
                      {artworkNote}
                    </p>
                  )}
                </div>
              </section>

              <section className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4">
                <h2 className="font-display text-base font-bold text-slate-900 dark:text-slate-100">
                  Per-Title Customization Theme
                </h2>
                <p className="text-xs text-slate-600 dark:text-slate-400">
                  Assign a subtle per-title frame accent to distinguish profiles visually inside the
                  game detail overlay.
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
                        className={`px-3 py-2.5 min-h-[40px] text-xs font-semibold rounded-lg border transition-colors cursor-pointer whitespace-nowrap ${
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
      </div>

      {/* Share Registry Entry Modal */}
      {shareOpen && (() => {
        const nipXml = exportGameToNipXml(game, INSPECTOR_PARAMETERS);
        const share = buildShareableRegistryEntry(game, nipXml, shareAuthor);
        return (
          <div
            role="dialog"
            aria-modal="true"
            aria-labelledby="share-registry-entry-title"
            className="fixed inset-0 z-50 bg-black/65 backdrop-blur-xs flex items-center justify-center p-4"
            onMouseDown={(e) => {
              if (e.target === e.currentTarget) setShareOpen(false);
            }}
          >
            <div className="w-full max-w-2xl rounded-2xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-950 shadow-2xl overflow-hidden flex flex-col max-h-[85vh]">
              <div className="px-5 py-4 border-b border-slate-200 dark:border-slate-800 flex items-center justify-between gap-3">
                <div className="min-w-0">
                  <h3
                    id="share-registry-entry-title"
                    className="font-display text-base font-bold text-slate-900 dark:text-slate-100 truncate"
                  >
                    Share Profile Registry Entry · {game.title}
                  </h3>
                  <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5 font-mono truncate">
                    SHA-256: {share.sha256}
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => setShareOpen(false)}
                  aria-label="Close Share Registry Entry dialog"
                  className="p-1.5 rounded-lg text-slate-500 hover:text-slate-900 dark:text-slate-400 dark:hover:text-white cursor-pointer"
                >
                  <X className="w-4 h-4" aria-hidden="true" />
                </button>
              </div>

              <div className="p-5 overflow-y-auto space-y-4">
                <div>
                  <label
                    htmlFor="share-registry-author"
                    className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1"
                  >
                    Contributor / Author Name
                  </label>
                  <input
                    id="share-registry-author"
                    type="text"
                    value={shareAuthor}
                    onChange={(e) => {
                      setShareAuthor(e.target.value);
                      setShareCopied(false);
                    }}
                    className="w-full px-3 py-2 min-h-[38px] text-xs rounded-lg bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800"
                  />
                </div>

                <div className="space-y-1.5">
                  <div className="text-xs font-medium text-slate-700 dark:text-slate-300">
                    Manifest Entry (<code className="font-mono">profiles-index.json</code>)
                  </div>
                  <pre className="p-3.5 rounded-xl border border-slate-200 dark:border-slate-800 bg-slate-50 dark:bg-slate-900 text-[11px] font-mono text-slate-800 dark:text-slate-200 overflow-x-auto leading-relaxed">
                    {share.jsonText}
                  </pre>
                </div>
              </div>

              <div className="px-5 py-3.5 border-t border-slate-200 dark:border-slate-800 bg-slate-50 dark:bg-slate-900/60 flex flex-wrap items-center justify-end gap-2">
                <button
                  type="button"
                  onClick={handleExportNip}
                  className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[36px] text-xs font-medium rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 cursor-pointer"
                >
                  <Download className="w-3.5 h-3.5" aria-hidden="true" />
                  <span>Export .nip File</span>
                </button>
                <button
                  type="button"
                  onClick={async () => {
                    const ok = await copyPlainTextToClipboard(share.jsonText);
                    if (ok) setShareCopied(true);
                  }}
                  className="inline-flex items-center gap-1.5 px-4 py-2 min-h-[36px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 text-white dark:text-slate-950 cursor-pointer"
                >
                  {shareCopied ? (
                    <Check className="w-3.5 h-3.5" aria-hidden="true" />
                  ) : (
                    <ClipboardCopy className="w-3.5 h-3.5" aria-hidden="true" />
                  )}
                  <span>{shareCopied ? 'Copied JSON!' : 'Copy Registry JSON'}</span>
                </button>
              </div>
            </div>
          </div>
        );
      })()}
    </div>
  );
};
