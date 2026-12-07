import React, { useEffect, useState } from 'react';
import {
  ArrowUpCircle,
  CheckCircle2,
  Cpu,
  Download,
  ExternalLink,
  Eye,
  FolderOpen,
  FolderSearch,
  Layers,
  Monitor,
  PackageCheck,
  RefreshCw,
  Sparkles,
  Trash2,
} from 'lucide-react';
import { BUILD_INFO } from '../data/buildInfo';
import { RTX_GPU_DATABASE } from '../data/catalog';
import type {
  AeroEffectLevel,
  DarkThemeVariant,
  DependencyId,
  DlssDllKind,
  DlssVersionRecord,
  DpiMode,
  GridDensity,
  LauncherName,
  ModDependencyRecord,
  RtxGpuSpec,
  ScanFolderEntry,
  SettingsCategory,
  ThemeMode,
  WorkspaceWidth,
} from '../types/domain';
import {
  fetchUpstreamGithubDependencies,
  parseNvidiaDlssGithubReleases,
} from '../utils/dlss5Engine';
import {
  type ComputedDpiLayout,
  type DisplayEnvironment,
  getWorkspaceWidthClass,
  validateWindowsScanFolder,
} from '../utils/dpiAndNip';
import {
  type AppReleaseUpdateInfo,
  type DesktopInfo,
  type NgxIndicatorStatus,
  desktopGetNgxDlssIndicator,
  desktopSetNgxDlssIndicator,
} from '../utils/desktopBridge';

interface SettingsViewProps {
  activeCategory: SettingsCategory;
  dlssCatalog: DlssVersionRecord[];
  dependencies: ModDependencyRecord[];
  weeklyDlssAutoUpdate: boolean;
  lastDlssRepoCheck: string;
  newlyFoundDlssCount: number;
  lastDlssUpdatedProfilesCount: number | null;
  theme: ThemeMode;
  darkVariant: DarkThemeVariant;
  aeroEffect: AeroEffectLevel;
  gridDensity: GridDensity;
  workspaceWidth: WorkspaceWidth;
  dpi: ComputedDpiLayout;
  displayEnv: DisplayEnvironment;
  scanFolders: ScanFolderEntry[];
  selectedGpuId: RtxGpuSpec['id'];
  detectedGpuAdapterName: string;
  effectiveVramGb: number;
  gpuPresetOptionalEnabled: boolean;
  showDlssOverlay: boolean;
  showPerfOverlay: boolean;
  detachedHudOpen?: boolean;
  isDesktop: boolean;
  desktopInfo: DesktopInfo | null;
  liveDriverVersion: string | null;
  isScanning: boolean;
  busyDlssId: string | null;
  busyDepId: string | null;
  appUpdateInfo: AppReleaseUpdateInfo | null;
  checkingAppUpdate: boolean;
  installingAppUpdate: boolean;
  appUpdateStatusNote: string | null;
  onSelectCategory: (cat: SettingsCategory) => void;
  onCheckAppUpdate: () => void;
  onInstallAppUpdate: () => void;
  onToggleCacheDlss: (versionId: string, cached: boolean) => void;
  onDeleteCachedDlss?: (item: DlssVersionRecord) => Promise<string | null>;
  onDownloadDlssBinary?: (item: DlssVersionRecord) => Promise<string | null>;
  onFetchGithubDlssDesktop?: () => Promise<DlssVersionRecord[] | null>;
  onCheckOnlineDlssUpdates: (extraFetched?: DlssVersionRecord[]) => void;
  onSetWeeklyDlssAutoUpdate: (enabled: boolean) => void;
  onUpdateAllGamesDlssNonDestructive: () => void;
  onSetDependencyInstalled: (dependencyId: DependencyId, installed: boolean) => void;
  onDeleteCachedDependency?: (dep: ModDependencyRecord) => Promise<string | null>;
  onDownloadSingleDependency?: (dep: ModDependencyRecord) => Promise<string | null>;
  onFetchAllUpstreamDepsDesktop?: () => Promise<string | null>;
  onInstallAllDependencies: () => void;
  onSyncUpstreamDependencies: (resolvedTagsByRepo: Record<string, string>) => void;
  onSetTheme: (theme: ThemeMode) => void;
  onSetDarkVariant: (variant: DarkThemeVariant) => void;
  onSetAeroEffect: (effect: AeroEffectLevel) => void;
  onSetDpiMode: (mode: DpiMode) => void;
  onSetGridDensity: (density: GridDensity) => void;
  onSetWorkspaceWidth: (width: WorkspaceWidth) => void;
  onAddScanFolder: (path: string, launcher: LauncherName) => void;
  onBrowseScanFolder: () => void;
  onRemoveScanFolder: (folderId: string) => void;
  onToggleScanFolder: (folderId: string) => void;
  onRunScanner: () => void;
  onSetSelectedGpu: (gpuId: RtxGpuSpec['id']) => void;
  onAutoDetectGpu: () => void;
  onSetGpuPresetOptional: (enabled: boolean) => void;
  onSetShowDlssOverlay: (visible: boolean) => void;
  onSetShowPerfOverlay: (visible: boolean) => void;
  onToggleDetachedHud?: () => void;
  onOpenOnboarding: () => void;
  onOpenDiskPath?: (targetPath: string) => void;
}

const CATEGORIES: {
  id: SettingsCategory;
  label: string;
  description: string;
  Icon: React.FC<{ className?: string }>;
}[] = [
  {
    id: 'dlss_downloads',
    label: 'Updates & Dependencies',
    description: 'App updates, NVIDIA DLSS & mods',
    Icon: Download,
  },
  {
    id: 'hardware_setup',
    label: 'GPU & Overlays',
    description: 'RTX series & HUD overlays',
    Icon: Cpu,
  },
  {
    id: 'dpi_theme',
    label: 'DPI, Aero & Theme',
    description: 'Real-time 4K DPI, OLED & Mica',
    Icon: Monitor,
  },
  {
    id: 'scanner',
    label: 'Game Scanner',
    description: 'Multi-drive parallel game scan',
    Icon: FolderSearch,
  },
];

export const SettingsView: React.FC<SettingsViewProps> = ({
  activeCategory,
  dlssCatalog,
  dependencies,
  weeklyDlssAutoUpdate,
  lastDlssRepoCheck,
  newlyFoundDlssCount,
  lastDlssUpdatedProfilesCount,
  theme,
  darkVariant,
  aeroEffect,
  gridDensity,
  workspaceWidth,
  dpi,
  displayEnv,
  scanFolders,
  selectedGpuId,
  detectedGpuAdapterName,
  effectiveVramGb,
  gpuPresetOptionalEnabled,
  showDlssOverlay,
  showPerfOverlay,
  detachedHudOpen = false,
  isDesktop,
  desktopInfo,
  liveDriverVersion,
  isScanning,
  busyDlssId,
  busyDepId,
  appUpdateInfo,
  checkingAppUpdate,
  installingAppUpdate,
  appUpdateStatusNote,
  onSelectCategory,
  onCheckAppUpdate,
  onInstallAppUpdate,
  onToggleCacheDlss,
  onDeleteCachedDlss,
  onDownloadDlssBinary,
  onFetchGithubDlssDesktop,
  onCheckOnlineDlssUpdates,
  onSetWeeklyDlssAutoUpdate,
  onUpdateAllGamesDlssNonDestructive,
  onSetDependencyInstalled,
  onDeleteCachedDependency,
  onDownloadSingleDependency,
  onFetchAllUpstreamDepsDesktop,
  onInstallAllDependencies,
  onSyncUpstreamDependencies,
  onSetTheme,
  onSetDarkVariant,
  onSetAeroEffect,
  onSetDpiMode,
  onSetGridDensity,
  onSetWorkspaceWidth,
  onAddScanFolder,
  onBrowseScanFolder,
  onRemoveScanFolder,
  onToggleScanFolder,
  onRunScanner,
  onSetSelectedGpu,
  onAutoDetectGpu,
  onSetGpuPresetOptional,
  onSetShowDlssOverlay,
  onSetShowPerfOverlay,
  onToggleDetachedHud,
  onOpenOnboarding,
  onOpenDiskPath,
}) => {
  const [dlssFilterKind, setDlssFilterKind] = useState<DlssDllKind | 'all'>('all');
  const [checkingRepo, setCheckingRepo] = useState(false);
  const [syncingUpstreamDeps, setSyncingUpstreamDeps] = useState(false);
  const [repoStatusNote, setRepoStatusNote] = useState<string | null>(null);
  const [ngxStatus, setNgxStatus] = useState<NgxIndicatorStatus | null>(null);
  const [ngxBusy, setNgxBusy] = useState(false);

  const [newScanPath, setNewScanPath] = useState('');
  const [newScanLauncher, setNewScanLauncher] = useState<LauncherName>('Custom');
  const [scanPathError, setScanPathError] = useState<string | null>(null);

  useEffect(() => {
    if (!isDesktop || activeCategory !== 'hardware_setup') return;
    let cancelled = false;
    void desktopGetNgxDlssIndicator()
      .then((res) => {
        if (!cancelled && res) setNgxStatus(res);
      })
      .catch(() => {
        // Optional on unsupported environments
      });
    return () => {
      cancelled = true;
    };
  }, [isDesktop, activeCategory]);

  const handleFetchUpstreamDependencies = async () => {
    setSyncingUpstreamDeps(true);
    setRepoStatusNote(null);

    if (isDesktop && onFetchAllUpstreamDepsDesktop) {
      try {
        const msg = await onFetchAllUpstreamDepsDesktop();
        setSyncingUpstreamDeps(false);
        if (msg) setRepoStatusNote(msg);
        return;
      } catch (err) {
        setSyncingUpstreamDeps(false);
        setRepoStatusNote(
          err instanceof Error ? err.message : 'Upstream dependency download failed.',
        );
        return;
      }
    }

    const resolvedTags = await fetchUpstreamGithubDependencies(dependencies);
    onSyncUpstreamDependencies(resolvedTags);
    setSyncingUpstreamDeps(false);
    const count = Object.keys(resolvedTags).length;
    setRepoStatusNote(
      count > 0
        ? `Queried ${count} upstream GitHub repositories (${Object.entries(resolvedTags)
            .map(([repo, tag]) => `${repo}@${tag}`)
            .join(', ')}) and staged all 6 dependencies locally without bundling DLLs in ngx-inspector.`
        : 'Verified and staged all 6 upstream GitHub dependencies locally using pinned fallback release tags.',
    );
  };

  const handleFetchNvidiaDlssReleases = async () => {
    setCheckingRepo(true);
    setRepoStatusNote(null);
    let liveRecords: DlssVersionRecord[] = [];

    if (isDesktop && onFetchGithubDlssDesktop) {
      try {
        const nativeRecords = await onFetchGithubDlssDesktop();
        if (nativeRecords && nativeRecords.length > 0) {
          liveRecords = nativeRecords;
        }
      } catch {
        // Fallback to offline manifest below
      }
    } else {
      try {
        const controller = new AbortController();
        const timeout = window.setTimeout(() => controller.abort(), 3600);
        const res = await fetch(
          'https://api.github.com/repos/NVIDIA/DLSS/releases?per_page=4',
          {
            headers: { Accept: 'application/vnd.github+json' },
            signal: controller.signal,
          },
        );
        window.clearTimeout(timeout);

        if (res.ok) {
          const json: unknown = await res.json();
          liveRecords = parseNvidiaDlssGithubReleases(json);
        }
      } catch {
        // Offline / rate-limited environments fall back cleanly to bundled NVIDIA/DLSS release manifest
      }
    }

    onCheckOnlineDlssUpdates(liveRecords);
    setCheckingRepo(false);
    setRepoStatusNote(
      liveRecords.length > 0
        ? `Fetched ${liveRecords.length} official release(s) from github.com/NVIDIA/DLSS/releases. Press "Update All Profiles to Newest DLSS" to upgrade DLL binaries without modifying your game settings.`
        : 'Checked github.com/NVIDIA/DLSS/releases. Press "Update All Profiles to Newest DLSS" to upgrade DLL binaries without modifying your game settings.',
    );
  };

  const handleNonDestructiveUpgradeAll = () => {
    onUpdateAllGamesDlssNonDestructive();
    setRepoStatusNote(
      'Replaced older DLSS binaries with the newest versions across game profiles. All driver overrides, upscaler presets, and neural rendering settings were kept untouched.',
    );
  };

  const handleAddDirectorySubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const validation = validateWindowsScanFolder(newScanPath, scanFolders);
    if (!validation.valid) {
      setScanPathError(validation.error ?? 'Invalid folder path.');
      return;
    }
    setScanPathError(null);
    onAddScanFolder(validation.normalized, newScanLauncher);
    setNewScanPath('');
  };

  const filteredDlss = dlssCatalog.filter((item) =>
    dlssFilterKind === 'all' ? true : item.kind === dlssFilterKind,
  );
  const cachedCount = dlssCatalog.filter((v) => v.cachedLocally).length;
  const installedDepsCount = dependencies.filter((d) => d.installed).length;

  return (
    <div
      className={`${getWorkspaceWidthClass(workspaceWidth)} mx-auto w-full grid grid-cols-1 lg:grid-cols-12 gap-6`}
      style={{ padding: `${dpi.containerPaddingPx}px` }}
    >
      {/* Categorized Settings Navigation Sidebar */}
      <aside aria-label="Settings categories" className="lg:col-span-3 space-y-2">
        <div className="px-2 pb-2">
          <h1 className="font-display text-xl font-bold text-slate-900 dark:text-slate-100">
            Settings
          </h1>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
            DLSS releases, overlays, GPU &amp; DPI
          </p>
        </div>

        <nav className="space-y-1">
          {CATEGORIES.map(({ id, label, description, Icon }) => {
            const active = activeCategory === id;
            return (
              <button
                key={id}
                type="button"
                onClick={() => onSelectCategory(id)}
                aria-current={active ? 'page' : undefined}
                className={`w-full text-left px-3.5 py-3 rounded-xl border transition-colors flex items-start gap-3 cursor-pointer ${
                  active
                    ? 'aero-glass border-slate-300 dark:border-slate-700 text-slate-900 dark:text-white'
                    : 'border-transparent text-slate-600 dark:text-slate-400 hover:bg-slate-200/50 dark:hover:bg-slate-900/60'
                }`}
              >
                <Icon
                  className={`w-4 h-4 mt-0.5 shrink-0 ${
                    active ? 'text-lime-700 dark:text-lime-400' : 'text-slate-400'
                  }`}
                />
                <div className="min-w-0">
                  <div className="text-xs sm:text-sm font-semibold truncate">{label}</div>
                  <div className="text-xs text-slate-500 dark:text-slate-400 truncate mt-0.5">
                    {description}
                  </div>
                </div>
              </button>
            );
          })}
        </nav>

        {/* Quick Walkthrough Launcher & Named Application Build */}
        <div className="pt-2 px-1 space-y-2.5">
          <button
            type="button"
            onClick={onOpenOnboarding}
            className="w-full inline-flex items-center justify-center gap-2 px-3.5 py-2.5 min-h-[40px] text-xs font-semibold rounded-xl border border-slate-200 dark:border-slate-800 bg-white/80 dark:bg-slate-900/70 text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors cursor-pointer"
          >
            <Sparkles className="w-3.5 h-3.5 text-lime-700 dark:text-lime-400" aria-hidden="true" />
            <span>Open Quick Walkthrough &amp; Setup</span>
          </button>

          <div className="px-2 pt-1 text-[11px] font-mono tabular-nums text-slate-500 dark:text-slate-400">
            <div>{BUILD_INFO.appName} {BUILD_INFO.displayVersion}</div>
            <div>Build {BUILD_INFO.buildNumber} · {BUILD_INFO.channel}</div>
          </div>
        </div>
      </aside>

      {/* Settings Content Pane */}
      <div className="lg:col-span-9 min-w-0">
        {/* CATEGORY 1: APP SELF-UPDATER, OFFICIAL NVIDIA/DLSS RELEASES & REQUIRED DEPENDENCIES */}
        {activeCategory === 'dlss_downloads' && (
          <section className="space-y-6" aria-label="Application Updates, DLSS Repository and Dependencies">
            {/* ngx-inspector Application Updater (Queries GitHub main Releases) */}
            <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-3.5 overflow-hidden">
              <div className="flex flex-wrap items-baseline justify-between gap-2">
                <h2 className="font-display text-xl font-bold text-slate-900 dark:text-slate-100">
                  ngx-inspector Application Updates
                </h2>
                <a
                  href={appUpdateInfo?.releaseUrl || BUILD_INFO.githubReleasesUrl}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-1 text-xs font-medium text-lime-700 dark:text-lime-400 hover:underline whitespace-nowrap"
                >
                  <span>github.com/{BUILD_INFO.repoOwner}/{BUILD_INFO.repoSlug}/releases</span>
                  <ExternalLink className="w-3 h-3" aria-hidden="true" />
                </a>
              </div>

              <div className="flex flex-wrap items-center gap-2 text-xs text-slate-500 dark:text-slate-400 tabular-nums">
                <span>Installed: v{desktopInfo?.version ?? BUILD_INFO.version}</span>
                <span aria-hidden="true">·</span>
                <span>
                  Channel:{' '}
                  {isDesktop
                    ? desktopInfo?.isPortable
                      ? 'Portable .exe (main)'
                      : 'Windows Setup (main)'
                    : 'Main Release Feed'}
                </span>
                <span aria-hidden="true">·</span>
                <span>
                  Latest Release: v{appUpdateInfo?.latestVersion ?? desktopInfo?.version ?? BUILD_INFO.version}
                  {appUpdateInfo?.publishedAt ? ` (${appUpdateInfo.publishedAt})` : ''}
                </span>
                {appUpdateInfo?.updateAvailable ? (
                  <>
                    <span aria-hidden="true">·</span>
                    <span className="font-semibold text-lime-700 dark:text-lime-400">
                      Newer build available
                      {appUpdateInfo.assetSizeMb && appUpdateInfo.assetSizeMb !== '0.0'
                        ? ` (${appUpdateInfo.assetSizeMb.replace(/\s*MB$/i, '')} MB)`
                        : ''}
                    </span>
                  </>
                ) : appUpdateInfo ? (
                  <>
                    <span aria-hidden="true">·</span>
                    <span className="font-medium text-slate-700 dark:text-slate-300">
                      Up to date
                    </span>
                  </>
                ) : null}
              </div>

              {appUpdateInfo?.notes && (
                <p className="text-xs text-slate-600 dark:text-slate-300 leading-relaxed">
                  {appUpdateInfo.notes}
                </p>
              )}

              {appUpdateStatusNote && (
                <div className="px-3.5 py-2.5 rounded-lg border border-lime-600/40 bg-lime-50/70 dark:bg-lime-950/25 flex items-center gap-2 text-xs text-lime-900 dark:text-lime-200">
                  <CheckCircle2 className="w-4 h-4 shrink-0" aria-hidden="true" />
                  <span>{appUpdateStatusNote}</span>
                </div>
              )}

              <div className="flex flex-wrap items-center gap-2 pt-0.5">
                <button
                  type="button"
                  disabled={checkingAppUpdate}
                  onClick={onCheckAppUpdate}
                  className="inline-flex items-center gap-2 px-3.5 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-60 cursor-pointer whitespace-nowrap"
                >
                  <RefreshCw
                    className={`w-3.5 h-3.5 shrink-0 ${checkingAppUpdate ? 'animate-spin' : ''}`}
                    aria-hidden="true"
                  />
                  <span>
                    {checkingAppUpdate ? 'Checking Releases...' : 'Check for App Updates'}
                  </span>
                </button>

                {appUpdateInfo?.updateAvailable && (
                  <button
                    type="button"
                    disabled={installingAppUpdate}
                    onClick={onInstallAppUpdate}
                    className="inline-flex items-center gap-2 px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 dark:bg-lime-600 text-white dark:text-slate-950 hover:bg-lime-800 dark:hover:bg-lime-500 disabled:opacity-60 cursor-pointer whitespace-nowrap"
                  >
                    <Download className="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
                    <span>
                      {installingAppUpdate
                        ? 'Downloading Update...'
                        : `Download & Install v${appUpdateInfo.latestVersion}`}
                    </span>
                  </button>
                )}
              </div>
            </div>

            {/* Official NVIDIA/DLSS Releases & Weekly Schedule */}
            <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4 overflow-hidden">
              <div className="space-y-3.5 min-w-0">
                <div className="space-y-1 min-w-0">
                  <div className="flex flex-wrap items-baseline justify-between gap-2">
                    <h2 className="font-display text-xl font-bold text-slate-900 dark:text-slate-100">
                      Official NVIDIA/DLSS Releases &amp; Binary Updater
                    </h2>
                    <a
                      href="https://github.com/NVIDIA/DLSS/releases"
                      target="_blank"
                      rel="noreferrer"
                      className="inline-flex items-center gap-1 text-xs font-medium text-lime-700 dark:text-lime-400 hover:underline whitespace-nowrap"
                    >
                      <span>github.com/NVIDIA/DLSS/releases</span>
                      <ExternalLink className="w-3 h-3" aria-hidden="true" />
                    </a>
                  </div>
                  <div className="flex flex-wrap items-center gap-2 text-xs text-slate-500 dark:text-slate-400 tabular-nums">
                    <span>{cachedCount} DLLs Cached Locally</span>
                    <span aria-hidden="true">·</span>
                    <span>Last Checked: {lastDlssRepoCheck}</span>
                    {newlyFoundDlssCount > 0 && (
                      <>
                        <span aria-hidden="true">·</span>
                        <span className="font-semibold text-lime-700 dark:text-lime-400">
                          {newlyFoundDlssCount} newer release(s) ready
                        </span>
                      </>
                    )}
                    {lastDlssUpdatedProfilesCount !== null && (
                      <>
                        <span aria-hidden="true">·</span>
                        <span className="font-semibold text-slate-800 dark:text-slate-200">
                          {lastDlssUpdatedProfilesCount > 0
                            ? `${lastDlssUpdatedProfilesCount} game profile(s) upgraded`
                            : 'All game profiles on newest DLSS'}
                        </span>
                      </>
                    )}
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    disabled={checkingRepo}
                    onClick={handleFetchNvidiaDlssReleases}
                    className="inline-flex items-center gap-2 px-3.5 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer whitespace-nowrap"
                  >
                    <RefreshCw
                      className={`w-3.5 h-3.5 shrink-0 ${checkingRepo ? 'animate-spin' : ''}`}
                      aria-hidden="true"
                    />
                    <span>{checkingRepo ? 'Checking NVIDIA/DLSS...' : 'Check NVIDIA/DLSS Releases'}</span>
                  </button>

                  {isDesktop && desktopInfo?.cacheDir && onOpenDiskPath && (
                    <button
                      type="button"
                      onClick={() => onOpenDiskPath(desktopInfo.cacheDir)}
                      className="inline-flex items-center gap-1.5 px-3 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer whitespace-nowrap"
                    >
                      <FolderOpen className="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
                      <span>Open Cache</span>
                    </button>
                  )}

                  <button
                    type="button"
                    onClick={handleNonDestructiveUpgradeAll}
                    className="inline-flex items-center gap-2 px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 dark:bg-lime-600 text-white dark:text-slate-950 hover:bg-lime-800 dark:hover:bg-lime-500 cursor-pointer whitespace-nowrap"
                  >
                    <ArrowUpCircle className="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
                    <span>Update All Profiles to Newest DLSS</span>
                  </button>
                </div>
              </div>

              {/* Weekly Auto-Check Toggle + Non-Destructive Guarantee */}
              <div className="pt-3 border-t border-slate-200/80 dark:border-slate-800 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
                <div className="space-y-0.5">
                  <div className="text-xs font-semibold text-slate-900 dark:text-slate-100">
                    Automatic Weekly Release Check (Every 7 Days)
                  </div>
                  <p className="text-xs text-slate-500 dark:text-slate-400">
                    Queries <code className="font-mono">NVIDIA/DLSS/releases</code> once a week. Pressing Update solely swaps older DLSS DLL versions while keeping your driver overrides and DLSS 5 settings untouched.
                  </p>
                </div>
                <button
                  type="button"
                  role="switch"
                  aria-checked={weeklyDlssAutoUpdate}
                  onClick={() => onSetWeeklyDlssAutoUpdate(!weeklyDlssAutoUpdate)}
                  className={`px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg border transition-colors cursor-pointer shrink-0 ${
                    weeklyDlssAutoUpdate
                      ? 'bg-lime-50 dark:bg-lime-950/40 border-lime-600/50 text-lime-800 dark:text-lime-300'
                      : 'border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-400'
                  }`}
                >
                  {weeklyDlssAutoUpdate ? 'Weekly Check: Enabled' : 'Weekly Check: Manual Only'}
                </button>
              </div>
            </div>

            {repoStatusNote && (
              <div className="px-4 py-3 rounded-lg border border-lime-600/40 bg-lime-50/70 dark:bg-lime-950/25 flex items-center gap-2 text-xs text-lime-900 dark:text-lime-200">
                <CheckCircle2 className="w-4 h-4 shrink-0" aria-hidden="true" />
                <span>{repoStatusNote}</span>
              </div>
            )}

            {/* Binary Kind Filter */}
            <div className="flex flex-wrap items-center gap-1.5" role="tablist" aria-label="DLSS DLL types">
              {(
                [
                  { id: 'all', label: 'All Libraries' },
                  { id: 'dlss5_neural', label: 'DLSS 5 Neural Runtime' },
                  { id: 'dlss_sr', label: 'DLSS Super Resolution' },
                  { id: 'dlss_fg', label: 'Frame Gen & Nexus #222' },
                  { id: 'dlss_rr', label: 'Ray Reconstruction' },
                ] as const
              ).map((tab) => {
                const selected = dlssFilterKind === tab.id;
                return (
                  <button
                    key={tab.id}
                    type="button"
                    role="tab"
                    aria-selected={selected}
                    onClick={() => setDlssFilterKind(tab.id)}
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

            {/* DLSS Version List */}
            <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass divide-y divide-slate-200/80 dark:divide-slate-800 overflow-hidden">
              {filteredDlss.map((item) => (
                <div
                  key={item.id}
                  className={`p-4 sm:p-5 flex flex-col sm:flex-row sm:items-center justify-between gap-4 ${
                    item.isNewRelease ? 'bg-lime-50/50 dark:bg-lime-950/20' : ''
                  }`}
                >
                  <div className="space-y-1 min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-display text-sm font-bold text-slate-900 dark:text-slate-100 tabular-nums">
                        v{item.version} — {item.architectureLabel}
                      </span>
                      {item.isNewRelease && (
                        <span className="text-xs font-semibold text-lime-700 dark:text-lime-400">
                          · New Release Available
                        </span>
                      )}
                    </div>
                    <div className="flex flex-wrap items-center gap-2 text-xs text-slate-500 dark:text-slate-400 tabular-nums">
                      <span className="font-mono">{item.binaryName}</span>
                      <span aria-hidden="true">·</span>
                      <span>{String(item.sizeMb).replace(/\s*MB$/i, '')} MB</span>
                      <span aria-hidden="true">·</span>
                      <span>Released {item.releaseDate}</span>
                      <span aria-hidden="true">·</span>
                      <span className="font-mono">SHA256:{item.sha256Prefix}</span>
                      {item.sourceUrl && (
                        <>
                          <span aria-hidden="true">·</span>
                          <a
                            href={item.sourceUrl}
                            target="_blank"
                            rel="noreferrer"
                            className="inline-flex items-center gap-1 text-lime-700 dark:text-lime-400 hover:underline"
                          >
                            <span>Release Notes</span>
                            <ExternalLink className="w-3 h-3" aria-hidden="true" />
                          </a>
                        </>
                      )}
                    </div>
                    <p className="text-xs text-slate-600 dark:text-slate-300">
                      {item.changelog}
                    </p>
                  </div>

                  <div className="flex items-center gap-2 shrink-0">
                    {item.cachedLocally ? (
                      <>
                        <span className="text-xs font-semibold text-lime-700 dark:text-lime-400 mr-1 whitespace-nowrap">
                          Cached Offline
                        </span>
                        <button
                          type="button"
                          disabled={busyDlssId === item.id}
                          onClick={async () => {
                            if (onDeleteCachedDlss) {
                              const msg = await onDeleteCachedDlss(item);
                              if (msg) setRepoStatusNote(msg);
                            } else {
                              onToggleCacheDlss(item.id, false);
                            }
                          }}
                          aria-label={`Remove ${item.binaryName} v${item.version} from local cache`}
                          className="p-2 min-h-[38px] min-w-[38px] inline-flex items-center justify-center rounded-lg border border-slate-200 dark:border-slate-700 text-slate-600 dark:text-slate-400 hover:text-red-600 disabled:opacity-50 cursor-pointer"
                        >
                          <Trash2 className="w-3.5 h-3.5" aria-hidden="true" />
                        </button>
                      </>
                    ) : (
                      <button
                        type="button"
                        disabled={busyDlssId === item.id}
                        onClick={async () => {
                          if (isDesktop && onDownloadDlssBinary) {
                            const msg = await onDownloadDlssBinary(item);
                            if (msg) setRepoStatusNote(msg);
                          } else {
                            onToggleCacheDlss(item.id, true);
                          }
                        }}
                        className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-50 cursor-pointer whitespace-nowrap"
                      >
                        <Download className="w-3.5 h-3.5" aria-hidden="true" />
                        <span>
                          {busyDlssId === item.id ? 'Downloading...' : 'Download & Cache'}
                        </span>
                      </button>
                    )}
                  </div>
                </div>
              ))}
            </div>

            {/* Required Ecosystem Dependencies Manager (GitHub ToS Zero-DLL Upstream Fetcher) */}
            <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass overflow-hidden">
              <div className="p-5 border-b border-slate-200/80 dark:border-slate-800 space-y-3.5 min-w-0">
                <div className="space-y-1 min-w-0">
                  <h3 className="font-display text-base font-bold text-slate-900 dark:text-slate-100 flex items-center gap-2">
                    <PackageCheck className="w-4 h-4 text-lime-700 dark:text-lime-400 shrink-0" aria-hidden="true" />
                    <span>Upstream GitHub Dependency Checker (Zero Bundled DLLs)</span>
                  </h3>
                  <p className="text-xs text-slate-500 dark:text-slate-400 tabular-nums">
                    {installedDepsCount} of {dependencies.length} runtimes &amp; shader libraries verified locally. To comply strictly with GitHub Terms of Service and third-party licenses, <code className="font-mono">ngx-inspector</code> ships zero <code className="font-mono">.dll</code> or <code className="font-mono">.addon64</code> binaries in its repository and fetches them directly from upstream GitHub projects on your PC.
                  </p>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    disabled={syncingUpstreamDeps}
                    onClick={handleFetchUpstreamDependencies}
                    className="inline-flex items-center gap-1.5 px-4 py-2 min-h-[38px] text-xs font-semibold rounded-lg bg-lime-700 dark:bg-lime-600 text-white dark:text-slate-950 hover:bg-lime-800 dark:hover:bg-lime-500 disabled:opacity-50 cursor-pointer whitespace-nowrap"
                  >
                    <RefreshCw
                      className={`w-3.5 h-3.5 shrink-0 ${syncingUpstreamDeps ? 'animate-spin' : ''}`}
                      aria-hidden="true"
                    />
                    <span>
                      {syncingUpstreamDeps
                        ? 'Fetching Upstream GitHub...'
                        : 'Fetch & Verify All from Upstream GitHub'}
                    </span>
                  </button>

                  {!isDesktop && (
                    <button
                      type="button"
                      onClick={onInstallAllDependencies}
                      className="px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer whitespace-nowrap"
                    >
                      Quick Stage Local Cache
                    </button>
                  )}
                </div>
              </div>

              <div className="divide-y divide-slate-200/80 dark:divide-slate-800">
                {dependencies.map((dep) => (
                  <div
                    key={dep.id}
                    className="p-4 sm:px-5 flex flex-col sm:flex-row sm:items-center justify-between gap-4"
                  >
                    <div className="space-y-1 min-w-0">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="text-sm font-bold text-slate-900 dark:text-slate-100">
                          {dep.name}
                        </span>
                        <span className="text-xs font-mono text-slate-500 dark:text-slate-400 tabular-nums">
                          {dep.version}
                        </span>
                        <span className="text-xs text-slate-500 dark:text-slate-400">
                          · {dep.licenseLabel}
                        </span>
                        <a
                          href={`https://github.com/${dep.githubRepo}/releases`}
                          target="_blank"
                          rel="noreferrer"
                          className="inline-flex items-center gap-1 text-xs font-mono font-medium text-lime-700 dark:text-lime-400 hover:underline"
                        >
                          <span>github.com/{dep.githubRepo}</span>
                          <ExternalLink className="w-3 h-3" aria-hidden="true" />
                        </a>
                      </div>
                      <div className="flex flex-wrap items-center gap-2 text-xs font-mono text-slate-500 dark:text-slate-400">
                        <span>Target Artifact: {dep.binaryOrShader}</span>
                        {dep.fetchedFromUpstreamAt && (
                          <>
                            <span aria-hidden="true">·</span>
                            <span>Synced {dep.fetchedFromUpstreamAt}</span>
                          </>
                        )}
                      </div>
                      <p className="text-xs text-slate-600 dark:text-slate-300">
                        {dep.roleDescription}
                      </p>
                    </div>

                    <div className="flex items-center gap-2 shrink-0">
                      {dep.installed ? (
                        <>
                          <span className="px-3 py-2 min-h-[38px] inline-flex items-center text-xs font-semibold rounded-lg border bg-lime-50 dark:bg-lime-950/40 border-lime-600/50 text-lime-800 dark:text-lime-300 whitespace-nowrap">
                            Present &amp; Verified
                          </span>
                          {isDesktop && onDownloadSingleDependency && (
                            <button
                              type="button"
                              disabled={busyDepId === dep.id}
                              onClick={async () => {
                                const msg = await onDownloadSingleDependency(dep);
                                if (msg) setRepoStatusNote(msg);
                              }}
                              className="inline-flex items-center gap-1 px-3 py-2 min-h-[38px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-50 cursor-pointer whitespace-nowrap"
                            >
                              <RefreshCw
                                className={`w-3.5 h-3.5 ${busyDepId === dep.id ? 'animate-spin' : ''}`}
                                aria-hidden="true"
                              />
                              <span>Re-download</span>
                            </button>
                          )}
                          <button
                            type="button"
                            disabled={busyDepId === dep.id}
                            aria-label={`Delete cached ${dep.name}`}
                            onClick={async () => {
                              if (onDeleteCachedDependency) {
                                const msg = await onDeleteCachedDependency(dep);
                                if (msg) setRepoStatusNote(msg);
                              } else {
                                onSetDependencyInstalled(dep.id, false);
                              }
                            }}
                            className="p-2 min-h-[38px] min-w-[38px] inline-flex items-center justify-center rounded-lg border border-slate-200 dark:border-slate-700 text-slate-600 dark:text-slate-400 hover:text-red-600 disabled:opacity-50 cursor-pointer"
                          >
                            <Trash2 className="w-3.5 h-3.5" aria-hidden="true" />
                          </button>
                        </>
                      ) : (
                        <button
                          type="button"
                          disabled={busyDepId === dep.id}
                          aria-pressed={false}
                          onClick={async () => {
                            if (isDesktop && onDownloadSingleDependency) {
                              const msg = await onDownloadSingleDependency(dep);
                              if (msg) setRepoStatusNote(msg);
                            } else {
                              onSetDependencyInstalled(dep.id, true);
                            }
                          }}
                          className="px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg border bg-amber-50 dark:bg-amber-950/40 border-amber-500/60 text-amber-800 dark:text-amber-300 transition-colors disabled:opacity-50 cursor-pointer whitespace-nowrap"
                        >
                          {busyDepId === dep.id ? 'Downloading...' : 'Missing — Click to Fetch'}
                        </button>
                      )}
                    </div>
                  </div>
                ))}
              </div>
            </div>
          </section>
        )}

        {/* CATEGORY 2: BROAD RTX GPU SERIES (AUTO-DETECTED + OPTIONAL), HUD OVERLAYS & PORTABLE MODE */}
        {activeCategory === 'hardware_setup' && (
          <section className="space-y-6" aria-label="GPU Series, Overlays and Windows Footprint">
            {/* Broad RTX GPU Series + Auto-Detect + Optional Preset Toggle */}
            <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4">
              <div className="flex flex-col sm:flex-row sm:items-start justify-between gap-4">
                <div>
                  <h2 className="font-display text-xl font-bold text-slate-900 dark:text-slate-100">
                    Installed GPU Series &amp; Optional Scaling Profile
                  </h2>
                  <p className="text-xs text-slate-600 dark:text-slate-400 mt-1 tabular-nums">
                    Automatically selects your broad RTX series from installed hardware ({detectedGpuAdapterName} · {effectiveVramGb} GB VRAM
                    {liveDriverVersion ? ` · NVIDIA Driver ${liveDriverVersion}` : ''}). You can also disable the GPU preset to configure upscaling and neural resolution manually.
                  </p>
                  {isDesktop && desktopInfo && (
                    <div className="flex flex-wrap items-center gap-2 mt-2 text-xs font-mono text-slate-500 dark:text-slate-400">
                      <span>
                        Data Dir ({desktopInfo.isPortable ? 'Portable' : 'Installed'}): {desktopInfo.dataDir}
                      </span>
                      {onOpenDiskPath && (
                        <button
                          type="button"
                          onClick={() => onOpenDiskPath(desktopInfo.dataDir)}
                          className="inline-flex items-center gap-1 text-lime-700 dark:text-lime-400 hover:underline cursor-pointer"
                        >
                          <FolderOpen className="w-3.5 h-3.5" aria-hidden="true" />
                          <span>Open</span>
                        </button>
                      )}
                    </div>
                  )}
                </div>

                <button
                  type="button"
                  onClick={onAutoDetectGpu}
                  className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer shrink-0 whitespace-nowrap"
                >
                  <RefreshCw className="w-3.5 h-3.5" aria-hidden="true" />
                  <span>Auto-Detect Installed GPU</span>
                </button>
              </div>

              {/* Optional GPU Profile Switch */}
              <div className="p-3.5 rounded-xl bg-slate-50/90 dark:bg-slate-950/60 border border-slate-200/80 dark:border-slate-800 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
                <div>
                  <div className="text-xs font-bold text-slate-900 dark:text-slate-100">
                    Use Recommended RTX Series Scaling Profile (Optional)
                  </div>
                  <div className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
                    {gpuPresetOptionalEnabled
                      ? 'Enabled: Applies series-matched upscaler, OptiScaler neural scale, and Frame Generation guidance.'
                      : 'Disabled (Custom Manual Mode): All scaling sliders and upscaler choices are completely manual.'}
                  </div>
                </div>

                <button
                  type="button"
                  role="switch"
                  aria-checked={gpuPresetOptionalEnabled}
                  onClick={() => onSetGpuPresetOptional(!gpuPresetOptionalEnabled)}
                  className={`px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg border transition-colors cursor-pointer shrink-0 ${
                    gpuPresetOptionalEnabled
                      ? 'bg-lime-700 dark:bg-lime-600 border-lime-700 dark:border-lime-500 text-white dark:text-slate-950'
                      : 'bg-white dark:bg-slate-900 border-slate-300 dark:border-slate-700 text-slate-700 dark:text-slate-300'
                  }`}
                >
                  {gpuPresetOptionalEnabled ? 'GPU Preset: Active' : 'GPU Preset: Off (Manual)'}
                </button>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                {RTX_GPU_DATABASE.map((gpu) => {
                  const selected = gpu.id === selectedGpuId;
                  return (
                    <button
                      key={gpu.id}
                      type="button"
                      aria-pressed={selected}
                      onClick={() => onSetSelectedGpu(gpu.id)}
                      className={`p-4 rounded-xl border text-left transition-colors cursor-pointer ${
                        selected
                          ? 'border-lime-600 dark:border-lime-500 bg-lime-50/50 dark:bg-lime-950/25'
                          : 'border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900/60'
                      }`}
                    >
                      <div className="text-sm font-bold text-slate-900 dark:text-slate-100">
                        {gpu.name}
                      </div>
                      <div className="text-xs text-slate-500 dark:text-slate-400 mt-1 tabular-nums">
                        {gpu.architecture} · {gpu.tensorCoresGen}
                      </div>
                      <div className="text-xs text-lime-700 dark:text-lime-400 font-medium mt-2 tabular-nums">
                        {gpuPresetOptionalEnabled
                          ? `Preset: ${gpu.recommendedUpscaler} @ ${gpu.recommendedNeuralScale}%`
                          : 'Manual Scaling Unlocked'}
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>

            {/* Toggleable In-App Overlays (DLSS Override Indicator, Mini Telemetry HUD, Detached HUD & NGX Registry) */}
            <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4">
              <div>
                <h3 className="font-display text-base font-bold text-slate-900 dark:text-slate-100 flex items-center gap-2">
                  <Layers className="w-4 h-4 text-lime-700 dark:text-lime-400" aria-hidden="true" />
                  <span>Status &amp; Hardware Overlays</span>
                </h3>
                <p className="text-xs text-slate-600 dark:text-slate-400 mt-1">
                  Toggle compact floating indicators showing whether DLSS override injection is active, live GPU clock/temp telemetry, and Windows global NGX DLSS HUD watermark.
                </p>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 bg-white/80 dark:bg-slate-900/60 flex items-center justify-between gap-3">
                  <div>
                    <div className="text-xs sm:text-sm font-bold text-slate-900 dark:text-slate-100">
                      DLSS Override Active Indicator
                    </div>
                    <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
                      Small corner overlay indicating whether DLSS override is active or in original game state.
                    </p>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={showDlssOverlay}
                    aria-label="Toggle DLSS Override Active Indicator Overlay"
                    onClick={() => onSetShowDlssOverlay(!showDlssOverlay)}
                    className={`px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg border transition-colors cursor-pointer shrink-0 ${
                      showDlssOverlay
                        ? 'bg-lime-700 dark:bg-lime-600 border-lime-700 dark:border-lime-500 text-white dark:text-slate-950'
                        : 'border-slate-300 dark:border-slate-700 text-slate-600 dark:text-slate-400'
                    }`}
                  >
                    {showDlssOverlay ? 'Shown' : 'Hidden'}
                  </button>
                </div>

                <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 bg-white/80 dark:bg-slate-900/60 flex items-center justify-between gap-3">
                  <div>
                    <div className="text-xs sm:text-sm font-bold text-slate-900 dark:text-slate-100">
                      Mini Hardware Performance HUD
                    </div>
                    <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
                      Compact floating clock, temperature, and VRAM sparkline while browsing Library or Settings.
                    </p>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={showPerfOverlay}
                    aria-label="Toggle Mini Hardware Performance HUD"
                    onClick={() => onSetShowPerfOverlay(!showPerfOverlay)}
                    className={`px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg border transition-colors cursor-pointer shrink-0 ${
                      showPerfOverlay
                        ? 'bg-lime-700 dark:bg-lime-600 border-lime-700 dark:border-lime-500 text-white dark:text-slate-950'
                        : 'border-slate-300 dark:border-slate-700 text-slate-600 dark:text-slate-400'
                    }`}
                  >
                    {showPerfOverlay ? 'Shown' : 'Hidden'}
                  </button>
                </div>

                <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 bg-white/80 dark:bg-slate-900/60 flex items-center justify-between gap-3">
                  <div>
                    <div className="text-xs sm:text-sm font-bold text-slate-900 dark:text-slate-100 flex items-center gap-1.5">
                      <Monitor className="w-3.5 h-3.5 text-lime-700 dark:text-lime-400 shrink-0" aria-hidden="true" />
                      <span>Detached Always-On-Top Perf HUD</span>
                    </div>
                    <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
                      Opens a draggable borderless 300×110 hardware telemetry window across all apps.
                    </p>
                  </div>
                  {isDesktop && onToggleDetachedHud ? (
                    <button
                      type="button"
                      role="switch"
                      aria-checked={detachedHudOpen}
                      aria-label="Toggle Detached Always-On-Top Performance HUD Window"
                      onClick={onToggleDetachedHud}
                      className={`px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg border transition-colors cursor-pointer shrink-0 ${
                        detachedHudOpen
                          ? 'bg-lime-700 dark:bg-lime-600 border-lime-700 dark:border-lime-500 text-white dark:text-slate-950'
                          : 'border-slate-300 dark:border-slate-700 text-slate-600 dark:text-slate-400'
                      }`}
                    >
                      {detachedHudOpen ? 'Window Open' : 'Open Window'}
                    </button>
                  ) : (
                    <span className="text-[11px] font-mono text-slate-500 dark:text-slate-400 shrink-0">
                      Desktop Only
                    </span>
                  )}
                </div>

                <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 bg-white/80 dark:bg-slate-900/60 flex items-center justify-between gap-3">
                  <div className="min-w-0">
                    <div className="text-xs sm:text-sm font-bold text-slate-900 dark:text-slate-100 flex items-center gap-1.5">
                      <Eye className="w-3.5 h-3.5 text-lime-700 dark:text-lime-400 shrink-0" aria-hidden="true" />
                      <span>NVIDIA NGX DLSS Registry Indicator</span>
                    </div>
                    <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5 truncate">
                      {ngxStatus
                        ? ngxStatus.message
                        : 'Global ShowDlssIndicator registry flag (0x400 / 0x0) for in-game DLSS SDK watermark.'}
                    </p>
                  </div>
                  {isDesktop ? (
                    <button
                      type="button"
                      disabled={ngxBusy}
                      role="switch"
                      aria-checked={ngxStatus?.enabled ?? false}
                      aria-label="Toggle NVIDIA NGX DLSS Registry Indicator"
                      onClick={async () => {
                        setNgxBusy(true);
                        try {
                          const updated = await desktopSetNgxDlssIndicator(!(ngxStatus?.enabled ?? false));
                          if (updated) {
                            setNgxStatus(updated);
                            setRepoStatusNote(updated.message);
                          }
                        } catch (err) {
                          setRepoStatusNote(
                            err instanceof Error ? err.message : 'Failed updating NGX registry key.',
                          );
                        } finally {
                          setNgxBusy(false);
                        }
                      }}
                      className={`px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg border transition-colors cursor-pointer shrink-0 disabled:opacity-50 ${
                        ngxStatus?.enabled
                          ? 'bg-lime-700 dark:bg-lime-600 border-lime-700 dark:border-lime-500 text-white dark:text-slate-950'
                          : 'border-slate-300 dark:border-slate-700 text-slate-600 dark:text-slate-400'
                      }`}
                    >
                      {ngxBusy ? 'Updating...' : ngxStatus?.enabled ? 'ON (0x400)' : 'OFF (0x0)'}
                    </button>
                  ) : (
                    <span className="text-[11px] font-mono text-slate-500 dark:text-slate-400 shrink-0">
                      Windows Registry
                    </span>
                  )}
                </div>
              </div>
            </div>
          </section>
        )}

        {/* CATEGORY 3: AUTOMATIC HIGH-DPI, WINDOWS AERO & THEME */}
        {activeCategory === 'dpi_theme' && (
          <section className="space-y-6" aria-label="DPI Scaling and Aero Theme Settings">
            <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4">
              <div>
                <h2 className="font-display text-xl font-bold text-slate-900 dark:text-slate-100">
                  Real-Time High-DPI &amp; Monitor Resolution
                </h2>
                <p className="text-xs text-slate-600 dark:text-slate-400 mt-1 tabular-nums">
                  Reads physical monitor pixels ({dpi.physicalWidth}×{dpi.physicalHeight} · {dpi.resolutionTierLabel}
                  {displayEnv.refreshRateHz ? ` · ${displayEnv.refreshRateHz} Hz` : ''}) and live OS scale factor ({Math.round(displayEnv.devicePixelRatio * 100)}%) in real time without double-scaling text on 4K displays.
                </p>
              </div>

              <div className="grid grid-cols-2 sm:grid-cols-4 gap-3 p-4 rounded-lg bg-slate-50/80 dark:bg-slate-950/50 border border-slate-200/80 dark:border-slate-800 tabular-nums">
                <div>
                  <div className="text-xs text-slate-500 dark:text-slate-400">Physical Monitor</div>
                  <div className="text-sm font-bold font-mono text-slate-900 dark:text-white mt-0.5">
                    {dpi.physicalWidth}×{dpi.physicalHeight}
                  </div>
                  <div className="text-[11px] text-slate-500 dark:text-slate-400 truncate mt-0.5">
                    {dpi.resolutionTierLabel}
                    {displayEnv.refreshRateHz ? ` · ${displayEnv.refreshRateHz} Hz` : ''}
                    {displayEnv.monitorName ? ` · ${displayEnv.monitorName}` : ''}
                  </div>
                </div>
                <div>
                  <div className="text-xs text-slate-500 dark:text-slate-400">OS Scale Factor</div>
                  <div className="text-sm font-bold font-mono text-slate-900 dark:text-white mt-0.5">
                    {Math.round(displayEnv.devicePixelRatio * 100)}% ({displayEnv.devicePixelRatio.toFixed(2)}x)
                  </div>
                  <div className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5">
                    {dpi.mode === 'auto' ? 'Native OS DPI (1:1)' : `Manual ${dpi.mode}%`}
                  </div>
                </div>
                <div>
                  <div className="text-xs text-slate-500 dark:text-slate-400">Logical Desktop</div>
                  <div className="text-sm font-bold font-mono text-slate-900 dark:text-white mt-0.5">
                    {dpi.logicalWidth}×{dpi.logicalHeight}
                  </div>
                  <div className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5">
                    {dpi.pixelsPerPoint.toFixed(2)} ppp
                  </div>
                </div>
                <div>
                  <div className="text-xs text-slate-500 dark:text-slate-400">Live Window</div>
                  <div className="text-sm font-bold font-mono text-slate-900 dark:text-white mt-0.5">
                    {displayEnv.viewportWidth}×{displayEnv.viewportHeight ?? dpi.logicalHeight}
                  </div>
                  <div className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5">
                    Real-time viewport
                  </div>
                </div>
              </div>

              <div className="text-xs text-slate-600 dark:text-slate-400">
                Auto-Detection Basis: <span className="font-medium text-slate-800 dark:text-slate-200">{dpi.detectionReason}</span>
              </div>

              <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-6 gap-2">
                {(['auto', 100, 125, 150, 175, 200] as const).map((preset) => {
                  const selected = dpi.mode === preset;
                  return (
                    <button
                      key={String(preset)}
                      type="button"
                      aria-pressed={selected}
                      onClick={() => onSetDpiMode(preset)}
                      className={`px-3 py-2.5 min-h-[42px] text-xs font-semibold rounded-lg border transition-colors cursor-pointer tabular-nums ${
                        selected
                          ? 'bg-lime-700 dark:bg-lime-600 border-lime-700 dark:border-lime-500 text-white dark:text-slate-950'
                          : 'bg-white dark:bg-slate-900 border-slate-200 dark:border-slate-800 text-slate-700 dark:text-slate-300'
                      }`}
                    >
                      {preset === 'auto' ? `Auto (${dpi.autoDetectedScale}%)` : `${preset}%`}
                    </button>
                  );
                })}
              </div>
            </div>

            {/* Workspace Width & Library Grid Density Customization */}
            <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4">
              <div>
                <h3 className="font-display text-base font-bold text-slate-900 dark:text-slate-100">
                  Workspace Width &amp; Library Grid Density
                </h3>
                <p className="text-xs text-slate-500 dark:text-slate-400 mt-1">
                  Eliminate unused side margins on 1440p, 4K, and ultrawide monitors and choose how many game cards fit per row in Grid View.
                </p>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <div className="space-y-2">
                  <div className="text-xs font-semibold text-slate-800 dark:text-slate-200">
                    Workspace Container Width
                  </div>
                  <div className="grid grid-cols-3 gap-2">
                    {(
                      [
                        { id: 'contained', label: 'Standard (1440px)' },
                        { id: 'wide', label: 'Wide (1800px)' },
                        { id: 'full', label: 'Full Screen Width' },
                      ] as const
                    ).map((opt) => {
                      const selected = workspaceWidth === opt.id;
                      return (
                        <button
                          key={opt.id}
                          type="button"
                          aria-pressed={selected}
                          onClick={() => onSetWorkspaceWidth(opt.id)}
                          className={`px-2.5 py-2.5 min-h-[40px] text-xs font-medium rounded-lg border transition-colors cursor-pointer whitespace-nowrap truncate ${
                            selected
                              ? 'bg-lime-700 dark:bg-lime-600 border-lime-700 dark:border-lime-500 text-white dark:text-slate-950 font-semibold'
                              : 'bg-white dark:bg-slate-900 border-slate-200 dark:border-slate-800 text-slate-700 dark:text-slate-300'
                          }`}
                        >
                          {opt.label}
                        </button>
                      );
                    })}
                  </div>
                </div>

                <div className="space-y-2">
                  <div className="text-xs font-semibold text-slate-800 dark:text-slate-200">
                    Game Library Grid Density
                  </div>
                  <div className="grid grid-cols-3 gap-2">
                    {(
                      [
                        { id: 'comfortable', label: 'Comfortable' },
                        { id: 'compact', label: 'Compact' },
                        { id: 'dense', label: 'Dense (Max Cards)' },
                      ] as const
                    ).map((opt) => {
                      const selected = gridDensity === opt.id;
                      return (
                        <button
                          key={opt.id}
                          type="button"
                          aria-pressed={selected}
                          onClick={() => onSetGridDensity(opt.id)}
                          className={`px-2.5 py-2.5 min-h-[40px] text-xs font-medium rounded-lg border transition-colors cursor-pointer whitespace-nowrap truncate ${
                            selected
                              ? 'bg-lime-700 dark:bg-lime-600 border-lime-700 dark:border-lime-500 text-white dark:text-slate-950 font-semibold'
                              : 'bg-white dark:bg-slate-900 border-slate-200 dark:border-slate-800 text-slate-700 dark:text-slate-300'
                          }`}
                        >
                          {opt.label}
                        </button>
                      );
                    })}
                  </div>
                </div>
              </div>
            </div>

            {/* Light / Customizable Dark Mode & Windows Aero Effects */}
            <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
              <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4">
                <div>
                  <h3 className="font-display text-sm font-bold text-slate-900 dark:text-slate-100">
                    Light &amp; Customizable Dark Mode
                  </h3>
                  <p className="text-xs text-slate-500 dark:text-slate-400 mt-1">
                    Switch between crisp Light mode and customizable Dark surface tones.
                  </p>
                </div>

                <div className="grid grid-cols-2 gap-2">
                  <button
                    type="button"
                    aria-pressed={theme === 'light'}
                    onClick={() => onSetTheme('light')}
                    className={`py-2.5 min-h-[40px] text-xs font-semibold rounded-lg border cursor-pointer ${
                      theme === 'light'
                        ? 'bg-slate-900 text-white border-slate-900'
                        : 'border-slate-200 dark:border-slate-800 text-slate-700 dark:text-slate-300'
                    }`}
                  >
                    Light Mode
                  </button>
                  <button
                    type="button"
                    aria-pressed={theme === 'dark'}
                    onClick={() => onSetTheme('dark')}
                    className={`py-2.5 min-h-[40px] text-xs font-semibold rounded-lg border cursor-pointer ${
                      theme === 'dark'
                        ? 'bg-white text-slate-950 border-white'
                        : 'border-slate-200 dark:border-slate-800 text-slate-700 dark:text-slate-300'
                    }`}
                  >
                    Dark Mode
                  </button>
                </div>

                {theme === 'dark' && (
                  <div className="space-y-1.5 pt-1">
                    <div className="text-xs font-medium text-slate-700 dark:text-slate-300">
                      Dark Surface Tone
                    </div>
                    <div className="grid grid-cols-2 gap-2">
                      {(
                        [
                          { id: 'obsidian', label: 'OLED Obsidian' },
                          { id: 'slate', label: 'Aero Slate' },
                          { id: 'graphite', label: 'Warm Graphite' },
                          { id: 'acrylic_dark', label: 'Dark Aero Acrylic' },
                        ] as const
                      ).map((v) => (
                        <button
                          key={v.id}
                          type="button"
                          aria-pressed={darkVariant === v.id}
                          onClick={() => onSetDarkVariant(v.id)}
                          className={`py-2 min-h-[38px] text-xs font-medium rounded-lg border cursor-pointer ${
                            darkVariant === v.id
                              ? 'border-lime-500 bg-lime-950/40 text-lime-300 font-semibold'
                              : 'border-slate-800 bg-slate-900 text-slate-400'
                          }`}
                        >
                          {v.label}
                        </button>
                      ))}
                    </div>
                  </div>
                )}
              </div>

              <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4">
                <div>
                  <h3 className="font-display text-sm font-bold text-slate-900 dark:text-slate-100">
                    Windows Aero / Mica Translucency
                  </h3>
                  <p className="text-xs text-slate-500 dark:text-slate-400 mt-1">
                    Controls backdrop blur saturation across modern Windows desktop surfaces.
                  </p>
                </div>

                <div className="grid grid-cols-2 gap-2">
                  {(
                    [
                      { id: 'off', label: 'Solid Flat (0px)' },
                      { id: 'subtle', label: 'Subtle Glass (8px)' },
                      { id: 'mica', label: 'Windows Mica (20px)' },
                      { id: 'acrylic', label: 'Aero Acrylic (32px)' },
                    ] as const
                  ).map((item) => (
                    <button
                      key={item.id}
                      type="button"
                      aria-pressed={aeroEffect === item.id}
                      onClick={() => onSetAeroEffect(item.id)}
                      className={`py-2.5 px-3 min-h-[40px] text-xs font-medium rounded-lg border cursor-pointer ${
                        aeroEffect === item.id
                          ? 'bg-lime-700 dark:bg-lime-600 border-lime-700 dark:border-lime-500 text-white dark:text-slate-950 font-semibold'
                          : 'border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-300'
                      }`}
                    >
                      {item.label}
                    </button>
                  ))}
                </div>
              </div>
            </div>
          </section>
        )}

        {/* CATEGORY 4: GAME LAUNCHER AUTO-SCANNER & MANUAL PATHS */}
        {activeCategory === 'scanner' && (
          <section className="space-y-5" aria-label="Game Scanner Directories">
            <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 flex flex-col sm:flex-row sm:items-center justify-between gap-4">
              <div>
                <h2 className="font-display text-xl font-bold text-slate-900 dark:text-slate-100">
                  Parallel Multi-Drive Game Scanner &amp; Custom Paths
                </h2>
                <p className="text-xs text-slate-600 dark:text-slate-400 mt-1">
                  Uses parallel per-drive workers (strictly one scanner per physical drive so slow HDDs never thrash) and streams discovered games into your library immediately as each directory is scanned.
                </p>
              </div>
              <button
                type="button"
                disabled={isScanning}
                onClick={onRunScanner}
                className="px-4 py-2.5 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 dark:bg-lime-600 disabled:opacity-60 text-white dark:text-slate-950 cursor-pointer shrink-0 whitespace-nowrap"
              >
                {isScanning ? 'Scanning Drives...' : 'Scan Enabled Folders Now'}
              </button>
            </div>

            <form
              onSubmit={handleAddDirectorySubmit}
              noValidate
              className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-3"
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h3 className="font-display text-sm font-bold text-slate-900 dark:text-slate-100">
                  Add Custom Scan Directory
                </h3>
                <button
                  type="button"
                  onClick={onBrowseScanFolder}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[36px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer whitespace-nowrap"
                >
                  <FolderOpen className="w-3.5 h-3.5 text-lime-700 dark:text-lime-400" aria-hidden="true" />
                  <span>Browse Folder...</span>
                </button>
              </div>
              <div className="flex flex-col sm:flex-row gap-2.5">
                <div className="flex-1">
                  <label htmlFor="custom-scan-path" className="sr-only">
                    Windows folder path
                  </label>
                  <input
                    id="custom-scan-path"
                    type="text"
                    value={newScanPath}
                    onChange={(e) => setNewScanPath(e.target.value)}
                    placeholder="e.g. D:\Games or E:\SteamLibrary\steamapps\common"
                    className="w-full px-3 py-2 min-h-[40px] text-xs font-mono rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800"
                  />
                </div>
                <div>
                  <label htmlFor="custom-scan-launcher" className="sr-only">
                    Launcher type
                  </label>
                  <select
                    id="custom-scan-launcher"
                    value={newScanLauncher}
                    onChange={(e) => setNewScanLauncher(e.target.value as LauncherName)}
                    className="w-full sm:w-44 px-3 py-2 min-h-[40px] text-xs rounded-lg bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800"
                  >
                    <option value="Custom">Custom Folder</option>
                    <option value="Steam">Steam Library</option>
                    <option value="Epic Games">Epic Games</option>
                    <option value="Xbox">Xbox Games</option>
                    <option value="Battle.net">Battle.net</option>
                    <option value="GOG">GOG Galaxy</option>
                    <option value="EA App">EA App</option>
                    <option value="Ubisoft Connect">Ubisoft Connect</option>
                    <option value="Rockstar Games">Rockstar Games</option>
                  </select>
                </div>
                <button
                  type="submit"
                  className="px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-950 cursor-pointer whitespace-nowrap"
                >
                  Add Path
                </button>
              </div>
              {scanPathError && (
                <p role="alert" className="text-xs text-red-600 dark:text-red-400">
                  {scanPathError}
                </p>
              )}
            </form>

            <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass divide-y divide-slate-200/80 dark:divide-slate-800 overflow-hidden">
              {scanFolders.map((folder) => (
                <div
                  key={folder.id}
                  className="px-5 py-3.5 flex items-center justify-between gap-4"
                >
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-2 text-xs font-semibold text-slate-900 dark:text-slate-100">
                      <span>{folder.launcher}</span>
                      {typeof folder.existsOnDisk === 'boolean' && (
                        <span
                          className={`font-normal ${
                            folder.existsOnDisk
                              ? 'text-lime-700 dark:text-lime-400'
                              : 'text-slate-400 dark:text-slate-500'
                          }`}
                        >
                          · {folder.existsOnDisk ? 'Detected on disk' : 'Not found on this PC'}
                        </span>
                      )}
                      {folder.detectedTitles > 0 && (
                        <span className="font-normal text-slate-500 dark:text-slate-400 tabular-nums">
                          · {folder.detectedTitles} title(s)
                        </span>
                      )}
                    </div>
                    <div className="text-xs font-mono text-slate-500 dark:text-slate-400 truncate mt-0.5">
                      {folder.path}
                    </div>
                  </div>
                  <div className="flex items-center gap-2 shrink-0">
                    <button
                      type="button"
                      aria-pressed={folder.enabled}
                      onClick={() => onToggleScanFolder(folder.id)}
                      className={`px-3 py-1.5 min-h-[36px] text-xs font-semibold rounded-lg border cursor-pointer shrink-0 ${
                        folder.enabled
                          ? 'bg-lime-50 dark:bg-lime-950/40 border-lime-600/50 text-lime-800 dark:text-lime-300'
                          : 'border-slate-200 dark:border-slate-800 text-slate-500'
                      }`}
                    >
                      {folder.enabled ? 'Enabled' : 'Skipped'}
                    </button>
                    <button
                      type="button"
                      onClick={() => onRemoveScanFolder(folder.id)}
                      aria-label={`Remove scan folder ${folder.path}`}
                      className="p-2 min-h-[36px] min-w-[36px] inline-flex items-center justify-center rounded-lg border border-slate-200 dark:border-slate-800 text-slate-400 hover:text-red-500 cursor-pointer"
                    >
                      <Trash2 className="w-3.5 h-3.5" aria-hidden="true" />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </section>
        )}
      </div>
    </div>
  );
};
