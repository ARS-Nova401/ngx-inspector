import React, { useMemo, useState } from 'react';
import {
  CheckCircle2,
  Cpu,
  Download,
  ExternalLink,
  Eye,
  GitBranch,
  History,
  Layers,
  Plus,
  RefreshCw,
  RotateCcw,
  Search,
  ShieldCheck,
  Sparkles,
  Trash2,
  X,
  Zap,
} from 'lucide-react';
import type { GameProfile, WorkspaceWidth } from '../types/domain';
import {
  type BackupRestoreDiff,
  desktopPreviewBackupRestoreDiff,
} from '../utils/desktopBridge';
import {
  type BackupEntry,
  COMMON_REFRESH_RATES,
  type DrsPresetDefinition,
  type DrsPresetId,
  type NipDiffResult,
  type ProfileRegistryManifest,
  type RemoteProfileEntry,
  buildCuratedDrsPresets,
  computeReflexFpsCap,
  formatDrsValueLabel,
  generatePresetsNipXml,
  validateClientRegistryUrl,
} from '../utils/drsPresets';
import { type ComputedDpiLayout, getWorkspaceWidthClass } from '../utils/dpiAndNip';
import { NipDiffModal } from './NipDiffModal';

interface ProfileHubViewProps {
  games: GameProfile[];
  dpi: ComputedDpiLayout;
  workspaceWidth: WorkspaceWidth;
  isDesktop: boolean;
  monitorRefreshRateHz: number;
  registryUrls: string[];
  registries: ProfileRegistryManifest[];
  backups: BackupEntry[];
  initialExeFilter?: string | null;
  isRefreshingRegistries: boolean;
  onSetMonitorRefreshRate: (hz: number) => void;
  onAddRegistryUrl: (url: string) => Promise<{ ok: boolean; message: string }>;
  onRemoveRegistryUrl: (url: string) => void;
  onRefreshRegistries: () => Promise<void>;
  onRefreshBackups: () => Promise<void>;
  onPreviewNipDiff: (
    targetExe: string,
    incomingNipXml: string,
  ) => Promise<NipDiffResult>;
  onDownloadAndVerifyRemoteProfile: (
    profile: RemoteProfileEntry,
  ) => Promise<{ xml: string; sha256: string }>;
  onApplyNipWithBackup: (
    targetExe: string,
    incomingNipXml: string,
    selectedSettingIds: number[],
  ) => Promise<string>;
  onRestoreBackup: (backup: BackupEntry) => Promise<string>;
  onPreviewBackupDiff?: (backup: BackupEntry) => Promise<BackupRestoreDiff | null>;
  onDeleteBackup?: (backup: BackupEntry) => Promise<void>;
  onOpenGameInspector?: (gameId: string) => void;
}

interface ActiveDiffSession {
  title: string;
  subtitle?: string;
  targetExe: string;
  incomingNipXml: string;
  sha256Verified?: string | null;
  diff: NipDiffResult;
}

export const ProfileHubView: React.FC<ProfileHubViewProps> = ({
  games,
  dpi,
  workspaceWidth,
  isDesktop,
  monitorRefreshRateHz,
  registryUrls,
  registries,
  backups,
  initialExeFilter,
  isRefreshingRegistries,
  onSetMonitorRefreshRate,
  onAddRegistryUrl,
  onRemoveRegistryUrl,
  onRefreshRegistries,
  onRefreshBackups,
  onPreviewNipDiff,
  onDownloadAndVerifyRemoteProfile,
  onApplyNipWithBackup,
  onRestoreBackup,
  onPreviewBackupDiff,
  onDeleteBackup,
  onOpenGameInspector,
}) => {
  const [selectedTarget, setSelectedTarget] = useState<string>(() => {
    if (initialExeFilter) {
      const matched = games.find(
        (g) => g.executable.toLowerCase() === initialExeFilter.toLowerCase(),
      );
      if (matched) return matched.id;
    }
    return games[0]?.id ?? 'Global';
  });

  const [enabledPresets, setEnabledPresets] = useState<Set<DrsPresetId>>(
    () => new Set<DrsPresetId>(['ultra_low_latency']),
  );
  const [searchQuery, setSearchQuery] = useState(initialExeFilter ?? '');
  const [installedOnly, setInstalledOnly] = useState(false);
  const [newRegistryUrl, setNewRegistryUrl] = useState('');
  const [registryError, setRegistryError] = useState<string | null>(null);
  const [statusBanner, setStatusBanner] = useState<string | null>(null);
  const [busyProfileId, setBusyProfileId] = useState<string | null>(null);
  const [isAddingRegistry, setIsAddingRegistry] = useState(false);
  const [isApplyingDiff, setIsApplyingDiff] = useState(false);
  const [restoringPath, setRestoringPath] = useState<string | null>(null);
  const [previewingBackupPath, setPreviewingBackupPath] = useState<string | null>(null);
  const [deletingBackupPath, setDeletingBackupPath] = useState<string | null>(null);
  const [selectedBackupDiff, setSelectedBackupDiff] = useState<BackupRestoreDiff | null>(null);
  const [selectedBackupEntry, setSelectedBackupEntry] = useState<BackupEntry | null>(null);
  const [diffError, setDiffError] = useState<string | null>(null);
  const [activeDiff, setActiveDiff] = useState<ActiveDiffSession | null>(null);

  const isGlobalTarget = selectedTarget === 'Global';
  const targetGame = useMemo(
    () =>
      isGlobalTarget
        ? null
        : games.find((g) => g.id === selectedTarget) ?? null,
    [games, isGlobalTarget, selectedTarget],
  );
  const effectiveTargetId = isGlobalTarget || targetGame ? selectedTarget : 'Global';

  const curatedPresets = useMemo(
    () => buildCuratedDrsPresets(monitorRefreshRateHz, isGlobalTarget),
    [monitorRefreshRateHz, isGlobalTarget],
  );

  const installedExeMap = useMemo(() => {
    const map = new Map<string, GameProfile>();
    for (const g of games) {
      map.set(g.executable.toLowerCase(), g);
    }
    return map;
  }, [games]);

  const allRegistryProfiles = useMemo(() => {
    const items: Array<{ registryName: string; entry: RemoteProfileEntry; matchedGame: GameProfile | null }> = [];
    for (const reg of registries) {
      for (const entry of reg.profiles) {
        const matchedGame =
          entry.executables
            .map((exe) => installedExeMap.get(exe.trim().toLowerCase()) ?? null)
            .find((g): g is GameProfile => g !== null) ?? null;
        items.push({
          registryName: reg.registry_name,
          entry,
          matchedGame,
        });
      }
    }
    return items;
  }, [registries, installedExeMap]);

  const filteredRegistryProfiles = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return allRegistryProfiles.filter(({ entry, matchedGame, registryName }) => {
      if (installedOnly && !matchedGame) return false;
      if (!q) return true;
      const hay = `${entry.title} ${entry.author} ${entry.description} ${entry.executables.join(' ')} ${registryName}`.toLowerCase();
      return hay.includes(q);
    });
  }, [allRegistryProfiles, installedOnly, searchQuery]);

  const installedMatchesCount = useMemo(
    () => allRegistryProfiles.filter((item) => item.matchedGame !== null).length,
    [allRegistryProfiles],
  );

  const togglePreset = (id: DrsPresetId) => {
    setEnabledPresets((prev) => {
      const next = new Set(prev);
      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
  };

  const openPresetDiffPreview = async (presetsToPreview: DrsPresetDefinition[]) => {
    if (presetsToPreview.length === 0) return;
    setDiffError(null);
    const targetExe = isGlobalTarget ? 'Global' : targetGame?.executable ?? 'Global';
    const profileLabel = isGlobalTarget
      ? 'Base Profile'
      : targetGame?.title ?? targetExe;
    const xml = generatePresetsNipXml(presetsToPreview, targetExe, profileLabel);
    try {
      const diff = await onPreviewNipDiff(targetExe, xml);
      setActiveDiff({
        title:
          presetsToPreview.length === 1
            ? presetsToPreview[0].title
            : `Combined DRS Presets (${presetsToPreview.length})`,
        subtitle: presetsToPreview.map((p) => p.title).join(' + '),
        targetExe,
        incomingNipXml: xml,
        sha256Verified: null,
        diff,
      });
    } catch (err) {
      setStatusBanner(
        err instanceof Error ? err.message : 'Failed building DRS diff preview.',
      );
    }
  };

  const handlePreviewRemoteProfile = async (
    entry: RemoteProfileEntry,
    matchedGame: GameProfile | null,
  ) => {
    setBusyProfileId(entry.id);
    setDiffError(null);
    setStatusBanner(null);
    try {
      const { xml, sha256 } = await onDownloadAndVerifyRemoteProfile(entry);
      const targetExe = matchedGame?.executable ?? entry.executables[0] ?? 'Global';
      const diff = await onPreviewNipDiff(targetExe, xml);
      setActiveDiff({
        title: entry.title,
        subtitle: `By ${entry.author} · Min Driver ${entry.min_driver}`,
        targetExe,
        incomingNipXml: xml,
        sha256Verified: sha256,
        diff,
      });
    } catch (err) {
      setStatusBanner(
        err instanceof Error ? err.message : `Failed verifying ${entry.title}.`,
      );
    } finally {
      setBusyProfileId(null);
    }
  };

  const handleApplySelectedDiff = async (selectedSettingIds: number[]) => {
    if (!activeDiff) return;
    setIsApplyingDiff(true);
    setDiffError(null);
    try {
      const message = await onApplyNipWithBackup(
        activeDiff.targetExe,
        activeDiff.incomingNipXml,
        selectedSettingIds,
      );
      setStatusBanner(message);
      setActiveDiff(null);
      await onRefreshBackups();
    } catch (err) {
      setDiffError(
        err instanceof Error ? err.message : 'Failed applying selected DRS settings.',
      );
    } finally {
      setIsApplyingDiff(false);
    }
  };

  const handleRestoreBackupEntry = async (backup: BackupEntry) => {
    setRestoringPath(backup.backupPath);
    setStatusBanner(null);
    try {
      const msg = await onRestoreBackup(backup);
      setStatusBanner(msg);
      if (selectedBackupEntry?.backupPath === backup.backupPath) {
        setSelectedBackupDiff(null);
        setSelectedBackupEntry(null);
      }
      await onRefreshBackups();
    } catch (err) {
      setStatusBanner(
        err instanceof Error ? err.message : `Failed restoring ${backup.fileName}.`,
      );
    } finally {
      setRestoringPath(null);
    }
  };

  const handlePreviewBackupDiffEntry = async (backup: BackupEntry) => {
    setPreviewingBackupPath(backup.backupPath);
    setStatusBanner(null);
    try {
      const result = onPreviewBackupDiff
        ? await onPreviewBackupDiff(backup)
        : await desktopPreviewBackupRestoreDiff(backup.backupPath);
      setSelectedBackupDiff(
        result ?? {
          backupPath: backup.backupPath,
          profileName: backup.targetLabel,
          totalBackupSettings: backup.settingCount,
          totalCurrentSettings: 0,
          changes: [],
        },
      );
      setSelectedBackupEntry(backup);
    } catch (err) {
      setStatusBanner(
        err instanceof Error ? err.message : `Failed previewing diff for ${backup.fileName}.`,
      );
    } finally {
      setPreviewingBackupPath(null);
    }
  };

  const handleDeleteBackupEntry = async (backup: BackupEntry) => {
    if (!onDeleteBackup) return;
    setDeletingBackupPath(backup.backupPath);
    setStatusBanner(null);
    try {
      await onDeleteBackup(backup);
      if (selectedBackupEntry?.backupPath === backup.backupPath) {
        setSelectedBackupDiff(null);
        setSelectedBackupEntry(null);
      }
      setStatusBanner(`Deleted rollback backup ${backup.fileName}.`);
      await onRefreshBackups();
    } catch (err) {
      setStatusBanner(
        err instanceof Error ? err.message : `Failed deleting ${backup.fileName}.`,
      );
    } finally {
      setDeletingBackupPath(null);
    }
  };

  const handleAddRegistrySubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setRegistryError(null);
    const check = validateClientRegistryUrl(newRegistryUrl);
    if (!check.ok) {
      setRegistryError(check.error);
      return;
    }
    setIsAddingRegistry(true);
    try {
      const result = await onAddRegistryUrl(check.url);
      if (result.ok) {
        setNewRegistryUrl('');
        setStatusBanner(result.message);
      } else {
        setRegistryError(result.message);
      }
    } finally {
      setIsAddingRegistry(false);
    }
  };

  const reflexFpsCap = computeReflexFpsCap(monitorRefreshRateHz);
  const selectedPresetDefs = curatedPresets.filter((p) => enabledPresets.has(p.id));

  return (
    <div
      className={`${getWorkspaceWidthClass(workspaceWidth)} mx-auto w-full space-y-6`}
      style={{ padding: `${dpi.containerPaddingPx}px` }}
    >
      {/* Header & Target / Monitor Refresh Controls */}
      <div className="flex flex-col xl:flex-row xl:items-end justify-between gap-4 pb-4 border-b border-slate-200 dark:border-slate-800">
        <div className="space-y-1 min-w-0">
          <h1 className="font-display text-2xl sm:text-3xl font-bold text-slate-900 dark:text-slate-100">
            Profile Hub
          </h1>
          <p className="text-xs text-slate-600 dark:text-slate-400">
            1-Click NVIDIA DRS presets, SHA-256 verified GitHub profile registries, selective .nip diff merge, and automatic rollback backups.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2.5">
          <div className="flex items-center gap-2">
            <label
              htmlFor="profile-hub-target"
              className="text-xs font-medium text-slate-600 dark:text-slate-400 whitespace-nowrap"
            >
              Target Profile
            </label>
            <select
              id="profile-hub-target"
              value={effectiveTargetId}
              onChange={(e) => setSelectedTarget(e.target.value)}
              className="px-3 py-2 min-h-[38px] text-xs font-medium rounded-lg bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800 max-w-[240px]"
            >
              <option value="Global">Global Base Profile (All Games)</option>
              {games.map((g) => (
                <option key={g.id} value={g.id}>
                  {g.title} ({g.executable})
                </option>
              ))}
            </select>
          </div>

          <div className="flex items-center gap-2">
            <label
              htmlFor="profile-hub-refresh-hz"
              className="text-xs font-medium text-slate-600 dark:text-slate-400 whitespace-nowrap"
            >
              Monitor Hz
            </label>
            <select
              id="profile-hub-refresh-hz"
              value={
                COMMON_REFRESH_RATES.includes(
                  monitorRefreshRateHz as (typeof COMMON_REFRESH_RATES)[number],
                )
                  ? monitorRefreshRateHz
                  : 144
              }
              onChange={(e) => onSetMonitorRefreshRate(Number(e.target.value))}
              className="px-3 py-2 min-h-[38px] text-xs font-mono rounded-lg bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800"
            >
              {COMMON_REFRESH_RATES.map((hz) => (
                <option key={hz} value={hz}>
                  {hz} Hz (Cap {hz - 3} FPS)
                </option>
              ))}
            </select>
          </div>
        </div>
      </div>

      {/* Live Operation Status Banner */}
      {statusBanner && (
        <div className="p-3.5 rounded-xl border border-lime-600/40 bg-lime-50/70 dark:bg-lime-950/30 flex items-center justify-between gap-3 text-xs text-lime-900 dark:text-lime-200">
          <div className="flex items-center gap-2 min-w-0">
            <CheckCircle2 className="w-4 h-4 text-lime-600 dark:text-lime-400 shrink-0" aria-hidden="true" />
            <span className="truncate sm:whitespace-normal">{statusBanner}</span>
          </div>
          <button
            type="button"
            onClick={() => setStatusBanner(null)}
            className="text-xs font-semibold text-lime-800 dark:text-lime-300 hover:underline shrink-0 cursor-pointer"
          >
            Dismiss
          </button>
        </div>
      )}

      {/* SECTION 1: Curated 1-Click DRS Presets */}
      <section aria-labelledby="drs-presets-heading" className="space-y-3.5">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div>
            <h2
              id="drs-presets-heading"
              className="font-display text-lg font-bold text-slate-900 dark:text-slate-100 flex items-center gap-2"
            >
              <Zap className="w-4 h-4 text-lime-600 dark:text-lime-400" aria-hidden="true" />
              <span>1-Click Curated DRS Presets</span>
            </h2>
            <p className="text-xs text-slate-500 dark:text-slate-400">
              Toggle one or more presets for{' '}
              <strong className="text-slate-800 dark:text-slate-200">
                {isGlobalTarget ? 'Global Base Profile' : targetGame?.title ?? selectedTarget}
              </strong>{' '}
              (G-Sync Reflex+ auto-calculates <span className="font-mono">{reflexFpsCap} FPS</span> from {monitorRefreshRateHz}Hz).
            </p>
          </div>

          <button
            type="button"
            disabled={selectedPresetDefs.length === 0}
            onClick={() => void openPresetDiffPreview(selectedPresetDefs)}
            className="inline-flex items-center justify-center gap-1.5 px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 text-white dark:text-slate-950 disabled:opacity-50 transition-colors cursor-pointer whitespace-nowrap shrink-0"
          >
            <Layers className="w-3.5 h-3.5" aria-hidden="true" />
            <span>
              Preview Diff &amp; Apply ({selectedPresetDefs.length} Selected)
            </span>
          </button>
        </div>

        <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
          {curatedPresets.map((preset) => {
            const active = enabledPresets.has(preset.id);
            const PresetIcon =
              preset.id === 'ultra_low_latency'
                ? Zap
                : preset.id === 'dlss_max_clarity'
                  ? Sparkles
                  : Cpu;

            return (
              <article
                key={preset.id}
                className={`rounded-xl border p-4 aero-glass flex flex-col justify-between gap-4 transition-colors ${
                  active
                    ? 'border-lime-600/60 dark:border-lime-500/60 bg-lime-50/20 dark:bg-lime-950/15'
                    : 'border-slate-200 dark:border-slate-800'
                }`}
              >
                <div className="space-y-3">
                  <div className="flex items-start justify-between gap-3">
                    <div className="flex items-start gap-2.5 min-w-0">
                      <div className="w-8 h-8 rounded-lg bg-slate-100 dark:bg-slate-900 border border-slate-200 dark:border-slate-800 flex items-center justify-center shrink-0">
                        <PresetIcon className="w-4 h-4 text-lime-700 dark:text-lime-400" aria-hidden="true" />
                      </div>
                      <div className="min-w-0">
                        <h3 className="font-display text-sm font-bold text-slate-900 dark:text-slate-100 leading-snug">
                          {preset.title}
                        </h3>
                        <p className="text-[11px] font-medium text-lime-700 dark:text-lime-400 mt-0.5">
                          {preset.subtitle}
                        </p>
                      </div>
                    </div>
                    <input
                      type="checkbox"
                      checked={active}
                      onChange={() => togglePreset(preset.id)}
                      aria-label={`Include ${preset.title} preset`}
                      className="w-4 h-4 mt-1 rounded accent-lime-600 cursor-pointer shrink-0"
                    />
                  </div>

                  <p className="text-xs text-slate-600 dark:text-slate-400 leading-relaxed">
                    {preset.summary}
                  </p>

                  <div className="space-y-1.5 pt-1 border-t border-slate-200/80 dark:border-slate-800/80">
                    {preset.settings.map((s) => (
                      <div
                        key={s.settingIdHex}
                        className="flex items-center justify-between gap-2 text-[11px]"
                      >
                        <span className="text-slate-600 dark:text-slate-400 truncate">
                          {s.settingNameInfo}
                        </span>
                        <span className="font-mono font-semibold text-slate-900 dark:text-slate-200 shrink-0">
                          {formatDrsValueLabel(s.settingId, s.settingValue)}
                        </span>
                      </div>
                    ))}
                  </div>
                </div>

                <div className="space-y-2.5 pt-2 border-t border-slate-200/80 dark:border-slate-800/80">
                  <p className="text-[11px] text-slate-500 dark:text-slate-400">
                    {preset.scopeNote}
                  </p>
                  <button
                    type="button"
                    onClick={() => void openPresetDiffPreview([preset])}
                    className="w-full py-2 px-3 min-h-[36px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors cursor-pointer"
                  >
                    Preview Diff &amp; Apply
                  </button>
                </div>
              </article>
            );
          })}
        </div>
      </section>

      {/* SECTION 2: Manifest-Driven 3rd-Party Profile Registries */}
      <section aria-labelledby="registries-heading" className="space-y-4 pt-2">
        <div className="flex flex-col lg:flex-row lg:items-end justify-between gap-3">
          <div>
            <h2
              id="registries-heading"
              className="font-display text-lg font-bold text-slate-900 dark:text-slate-100 flex items-center gap-2"
            >
              <GitBranch className="w-4 h-4 text-lime-600 dark:text-lime-400" aria-hidden="true" />
              <span>Profile Registry Sources &amp; Remote Sync</span>
            </h2>
            <p className="text-xs text-slate-500 dark:text-slate-400">
              Subscribe to GitHub-hosted <code className="font-mono">profiles-index.json</code> feeds. Every remote <code className="font-mono">.nip</code> download verifies SHA-256 integrity before preview.
            </p>
          </div>

          <button
            type="button"
            disabled={isRefreshingRegistries}
            onClick={() => void onRefreshRegistries()}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors cursor-pointer whitespace-nowrap shrink-0"
          >
            <RefreshCw
              className={`w-3.5 h-3.5 ${isRefreshingRegistries ? 'animate-spin' : ''}`}
              aria-hidden="true"
            />
            <span>{isRefreshingRegistries ? 'Syncing Registries...' : 'Refresh Registries'}</span>
          </button>
        </div>

        {/* Add Custom GitHub Registry URL Box */}
        <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-4 space-y-3">
          <form onSubmit={handleAddRegistrySubmit} className="flex flex-col sm:flex-row gap-2">
            <label htmlFor="registry-url-input" className="sr-only">
              GitHub Raw profiles-index.json URL
            </label>
            <input
              id="registry-url-input"
              type="url"
              value={newRegistryUrl}
              onChange={(e) => {
                setNewRegistryUrl(e.target.value);
                setRegistryError(null);
              }}
              placeholder="https://raw.githubusercontent.com/<user>/<repo>/main/profiles-index.json"
              className="flex-1 px-3 py-2 min-h-[40px] text-xs font-mono rounded-lg bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 placeholder:text-slate-400 dark:placeholder:text-slate-500 border border-slate-200 dark:border-slate-800 focus:outline-none focus:ring-2 focus:ring-lime-600/50"
            />
            <button
              type="submit"
              disabled={isAddingRegistry || !newRegistryUrl.trim()}
              className="inline-flex items-center justify-center gap-1.5 px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-600 hover:bg-lime-500 text-slate-950 disabled:bg-slate-200 dark:disabled:bg-slate-900 disabled:text-slate-500 dark:disabled:text-slate-500 border border-transparent disabled:border-slate-300 dark:disabled:border-slate-800 disabled:cursor-not-allowed transition-colors cursor-pointer whitespace-nowrap shrink-0"
            >
              <Plus className="w-3.5 h-3.5" aria-hidden="true" />
              <span>{isAddingRegistry ? 'Validating...' : 'Add Registry'}</span>
            </button>
          </form>

          {registryError && (
            <p className="text-xs text-red-600 dark:text-red-400">{registryError}</p>
          )}

          <div className="flex flex-wrap items-center gap-2 text-xs">
            <span className="text-slate-500 dark:text-slate-400 font-medium">Active Feeds:</span>
            <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md border border-slate-200 dark:border-slate-800 bg-slate-100/70 dark:bg-slate-900 text-slate-700 dark:text-slate-300">
              <ShieldCheck className="w-3.5 h-3.5 text-lime-600 dark:text-lime-400" aria-hidden="true" />
              <span>Starter Registry (Built-In)</span>
            </span>
            {registryUrls.map((url) => (
              <span
                key={url}
                className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md border border-slate-200 dark:border-slate-800 bg-slate-100/70 dark:bg-slate-900 text-slate-700 dark:text-slate-300 font-mono text-[11px] max-w-full"
              >
                <span className="truncate max-w-[260px]" title={url}>
                  {url.replace(/^https:\/\//, '')}
                </span>
                <button
                  type="button"
                  onClick={() => onRemoveRegistryUrl(url)}
                  aria-label={`Remove registry ${url}`}
                  className="text-slate-400 hover:text-red-500 cursor-pointer"
                >
                  <Trash2 className="w-3 h-3" aria-hidden="true" />
                </button>
              </span>
            ))}
          </div>
        </div>

        {/* Registry Search & Installed Games Only Filter */}
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div className="relative flex-1 sm:max-w-md">
            <label htmlFor="profile-hub-search" className="sr-only">
              Search community profiles by title or executable
            </label>
            <Search
              className="w-4 h-4 text-slate-400 dark:text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none"
              aria-hidden="true"
            />
            <input
              id="profile-hub-search"
              type="search"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Search profile title, author, or .exe (e.g. Cyberpunk2077.exe)..."
              className="w-full pl-9 pr-3 py-2 min-h-[40px] text-xs rounded-lg bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 placeholder:text-slate-400 dark:placeholder:text-slate-500 border border-slate-200 dark:border-slate-800 focus:outline-none focus:ring-2 focus:ring-lime-600/50"
            />
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => setInstalledOnly((v) => !v)}
              aria-pressed={installedOnly}
              className={`px-3.5 py-2 min-h-[40px] text-xs font-semibold rounded-lg border transition-colors cursor-pointer whitespace-nowrap ${
                installedOnly
                  ? 'bg-lime-50 dark:bg-lime-950/40 border-lime-600/60 text-lime-800 dark:text-lime-300'
                  : 'bg-white dark:bg-slate-900 border-slate-200 dark:border-slate-800 text-slate-700 dark:text-slate-300 hover:bg-slate-50 dark:hover:bg-slate-800'
              }`}
            >
              Installed Games Only ({installedMatchesCount})
            </button>
          </div>
        </div>

        {/* Profiles Grid */}
        {filteredRegistryProfiles.length === 0 ? (
          <div className="py-12 px-6 rounded-xl border border-slate-200 dark:border-slate-800 aero-glass text-center space-y-2">
            <p className="text-sm font-semibold text-slate-900 dark:text-slate-100">
              No registry profiles match your current filter.
            </p>
            <p className="text-xs text-slate-500 dark:text-slate-400">
              {installedOnly
                ? 'Scan your PC games in the Library tab first, or disable "Installed Games Only" to browse all available profiles.'
                : 'Clear your search query or add a GitHub profiles-index.json feed above.'}
            </p>
          </div>
        ) : (
          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
            {filteredRegistryProfiles.map(({ registryName, entry, matchedGame }) => {
              const isBusy = busyProfileId === entry.id;
              return (
                <article
                  key={`${registryName}-${entry.id}`}
                  className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-4 flex flex-col justify-between gap-4"
                >
                  <div className="space-y-2.5">
                    <div className="flex items-start justify-between gap-3">
                      <div className="min-w-0">
                        <h3 className="font-display text-sm font-bold text-slate-900 dark:text-slate-100">
                          {entry.title}
                        </h3>
                        <div className="flex flex-wrap items-center gap-1.5 text-[11px] text-slate-500 dark:text-slate-400 mt-0.5 tabular-nums">
                          <span>{entry.author}</span>
                          <span aria-hidden="true">·</span>
                          <span>Min Driver {entry.min_driver}</span>
                          {matchedGame && (
                            <>
                              <span aria-hidden="true">·</span>
                              <span className="font-semibold text-lime-700 dark:text-lime-400">
                                Installed ({matchedGame.title})
                              </span>
                            </>
                          )}
                        </div>
                      </div>
                      <span
                        title={`SHA-256: ${entry.sha256}`}
                        className="inline-flex items-center gap-1 text-[11px] font-mono text-slate-500 dark:text-slate-400 shrink-0"
                      >
                        <ShieldCheck className="w-3.5 h-3.5 text-lime-600 dark:text-lime-400" aria-hidden="true" />
                        <span>{entry.sha256.slice(0, 8)}</span>
                      </span>
                    </div>

                    <p className="text-xs text-slate-600 dark:text-slate-400 leading-relaxed">
                      {entry.description}
                    </p>

                    <div className="flex flex-wrap items-center gap-2 text-[11px] font-mono text-slate-600 dark:text-slate-400">
                      {entry.executables.map((exe) => (
                        <span
                          key={exe}
                          className="px-2 py-0.5 rounded-md border border-slate-200 dark:border-slate-800 bg-slate-50 dark:bg-slate-900/70"
                        >
                          {exe}
                        </span>
                      ))}
                    </div>
                  </div>

                  <div className="flex flex-wrap items-center justify-between gap-2 pt-3 border-t border-slate-200/80 dark:border-slate-800/80">
                    {matchedGame && onOpenGameInspector ? (
                      <button
                        type="button"
                        onClick={() => onOpenGameInspector(matchedGame.id)}
                        className="inline-flex items-center gap-1 text-xs font-medium text-slate-600 dark:text-slate-400 hover:text-slate-900 dark:hover:text-white cursor-pointer"
                      >
                        <ExternalLink className="w-3.5 h-3.5" aria-hidden="true" />
                        <span>Open Inspector</span>
                      </button>
                    ) : (
                      <span className="text-[11px] text-slate-500 dark:text-slate-400 truncate max-w-[180px]">
                        {registryName}
                      </span>
                    )}

                    <button
                      type="button"
                      disabled={isBusy}
                      onClick={() => void handlePreviewRemoteProfile(entry, matchedGame)}
                      className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[36px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 text-white dark:text-slate-950 disabled:opacity-50 transition-colors cursor-pointer whitespace-nowrap"
                    >
                      <Download className="w-3.5 h-3.5" aria-hidden="true" />
                      <span>
                        {isBusy ? 'Verifying SHA-256...' : 'Verify & Preview Diff'}
                      </span>
                    </button>
                  </div>
                </article>
              );
            })}
          </div>
        )}
      </section>

      {/* SECTION 3: Automatic Rollback Backups (backups/profiles/) */}
      <section aria-labelledby="profile-backups-heading" className="space-y-3 pt-2">
        <div className="flex items-center justify-between gap-3">
          <div>
            <h2
              id="profile-backups-heading"
              className="font-display text-lg font-bold text-slate-900 dark:text-slate-100 flex items-center gap-2"
            >
              <History className="w-4 h-4 text-lime-600 dark:text-lime-400" aria-hidden="true" />
              <span>Profile Rollback Backups</span>
            </h2>
            <p className="text-xs text-slate-500 dark:text-slate-400">
              Timestamped <code className="font-mono">.nip</code> snapshots saved automatically in{' '}
              <code className="font-mono">backups/profiles/</code> before every write operation
              {!isDesktop ? ' (Web Preview stores session snapshots in memory).' : '.'}
            </p>
          </div>
          <button
            type="button"
            onClick={() => void onRefreshBackups()}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[36px] text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
          >
            <RefreshCw className="w-3.5 h-3.5" aria-hidden="true" />
            <span>Refresh</span>
          </button>
        </div>

        <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass overflow-hidden">
          {backups.length === 0 ? (
            <div className="p-6 text-center text-xs text-slate-500 dark:text-slate-400">
              No rollback backups yet. Preview and apply any DRS preset or remote profile to generate your first timestamped rollback point.
            </div>
          ) : (
            <div className="divide-y divide-slate-200/80 dark:divide-slate-800">
              {backups.map((backup) => (
                <div
                  key={backup.backupPath}
                  className="px-4 py-3 flex flex-col sm:flex-row sm:items-center justify-between gap-3 text-xs"
                >
                  <div className="min-w-0 space-y-0.5">
                    <div className="font-mono font-semibold text-slate-900 dark:text-slate-100 truncate">
                      {backup.fileName}
                    </div>
                    <div className="flex flex-wrap items-center gap-2 text-[11px] text-slate-500 dark:text-slate-400 tabular-nums">
                      <span>Target: {backup.targetLabel}</span>
                      <span aria-hidden="true">·</span>
                      <span>{backup.createdAt}</span>
                      <span aria-hidden="true">·</span>
                      <span>{backup.settingCount} settings</span>
                      <span aria-hidden="true">·</span>
                      <span>{(backup.sizeBytes / 1024).toFixed(1)} KB</span>
                    </div>
                  </div>
                  <div className="flex flex-wrap items-center gap-2 shrink-0">
                    <button
                      type="button"
                      disabled={previewingBackupPath !== null || restoringPath !== null}
                      onClick={() => void handlePreviewBackupDiffEntry(backup)}
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[34px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-50 cursor-pointer whitespace-nowrap"
                    >
                      <Eye className="w-3.5 h-3.5" aria-hidden="true" />
                      <span>
                        {previewingBackupPath === backup.backupPath ? 'Diffing...' : 'Preview Diff'}
                      </span>
                    </button>
                    <button
                      type="button"
                      disabled={restoringPath !== null}
                      onClick={() => void handleRestoreBackupEntry(backup)}
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[34px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-50 cursor-pointer whitespace-nowrap"
                    >
                      <RotateCcw className="w-3.5 h-3.5" aria-hidden="true" />
                      <span>
                        {restoringPath === backup.backupPath ? 'Restoring...' : 'Restore'}
                      </span>
                    </button>
                    {onDeleteBackup && (
                      <button
                        type="button"
                        disabled={deletingBackupPath === backup.backupPath || restoringPath !== null}
                        onClick={() => void handleDeleteBackupEntry(backup)}
                        aria-label={`Delete backup ${backup.fileName}`}
                        className="inline-flex items-center gap-1 px-2.5 py-1.5 min-h-[34px] text-xs font-semibold rounded-lg border border-red-200 dark:border-red-900/60 bg-white dark:bg-slate-900 text-red-600 dark:text-red-400 hover:bg-red-50 dark:hover:bg-red-950/30 disabled:opacity-50 cursor-pointer whitespace-nowrap"
                      >
                        <Trash2 className="w-3.5 h-3.5" aria-hidden="true" />
                        <span>Delete</span>
                      </button>
                    )}
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </section>

      {/* Diff Preview & Selective Merge Modal */}
      <NipDiffModal
        isOpen={activeDiff !== null}
        title={activeDiff?.title ?? ''}
        subtitle={activeDiff?.subtitle}
        sha256Verified={activeDiff?.sha256Verified}
        diff={activeDiff?.diff ?? null}
        backups={backups}
        isApplying={isApplyingDiff}
        isRestoringPath={restoringPath}
        errorMessage={diffError}
        onClose={() => setActiveDiff(null)}
        onApplySelected={(ids) => void handleApplySelectedDiff(ids)}
        onRestoreBackup={(b) => void handleRestoreBackupEntry(b)}
      />

      {/* Backup Restore Diff Modal */}
      {selectedBackupDiff && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="backup-restore-diff-title"
          className="fixed inset-0 z-50 bg-black/60 backdrop-blur-xs flex items-center justify-center p-4"
        >
          <div className="w-full max-w-2xl rounded-2xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-950 shadow-2xl overflow-hidden flex flex-col max-h-[85vh]">
            <div className="px-5 py-4 border-b border-slate-200 dark:border-slate-800 flex items-center justify-between gap-3">
              <div className="min-w-0">
                <h3
                  id="backup-restore-diff-title"
                  className="font-display text-base font-bold text-slate-900 dark:text-slate-100 truncate"
                >
                  Backup Restore Diff · {selectedBackupDiff.profileName}
                </h3>
                <p className="text-xs text-slate-500 dark:text-slate-400 tabular-nums mt-0.5">
                  Snapshot settings: {selectedBackupDiff.totalBackupSettings} · Current active settings: {selectedBackupDiff.totalCurrentSettings} · Changes: {selectedBackupDiff.changes.length}
                </p>
              </div>
              <button
                type="button"
                onClick={() => {
                  setSelectedBackupDiff(null);
                  setSelectedBackupEntry(null);
                }}
                aria-label="Close backup restore diff preview"
                className="p-1.5 rounded-lg text-slate-500 hover:text-slate-900 dark:text-slate-400 dark:hover:text-white cursor-pointer"
              >
                <X className="w-4 h-4" aria-hidden="true" />
              </button>
            </div>

            <div className="flex-1 overflow-y-auto p-5">
              {selectedBackupDiff.changes.length === 0 ? (
                <div className="p-4 rounded-xl border border-slate-200 dark:border-slate-800 bg-slate-50 dark:bg-slate-900/60 text-xs text-slate-600 dark:text-slate-300">
                  {isDesktop
                    ? 'No setting value differences detected compared to current driver state for this target profile.'
                    : `Preview snapshot contains ${selectedBackupDiff.totalBackupSettings} settings. Per-value comparison against active NVIDIA DRS requires the Windows desktop runtime.`}
                </div>
              ) : (
                <div className="divide-y divide-slate-200/80 dark:divide-slate-800 border border-slate-200 dark:border-slate-800 rounded-xl overflow-hidden">
                  {selectedBackupDiff.changes.map((item) => (
                    <div
                      key={`${item.settingId}-${item.changeKind}`}
                      className="px-4 py-2.5 flex flex-col sm:flex-row sm:items-center justify-between gap-2 text-xs bg-white dark:bg-slate-950/60"
                    >
                      <div className="min-w-0">
                        <div className="font-medium text-slate-900 dark:text-slate-100 truncate">
                          {item.settingName}
                        </div>
                        <div className="text-[11px] font-mono text-slate-500 dark:text-slate-400">
                          {item.settingId} · {item.changeKind}
                        </div>
                      </div>
                      <div className="font-mono text-[11px] text-slate-700 dark:text-slate-300 shrink-0">
                        <span>{item.currentValue ?? '(Default)'}</span>
                        <span className="mx-1.5 text-slate-400">→</span>
                        <span className="font-semibold text-lime-700 dark:text-lime-400">
                          {item.backupValue ?? '(Clear)'}
                        </span>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="px-5 py-3.5 border-t border-slate-200 dark:border-slate-800 bg-slate-50 dark:bg-slate-900/60 flex items-center justify-end gap-2">
              <button
                type="button"
                onClick={() => {
                  setSelectedBackupDiff(null);
                  setSelectedBackupEntry(null);
                }}
                className="px-3.5 py-2 min-h-[36px] text-xs font-medium rounded-lg border border-slate-300 dark:border-slate-700 text-slate-700 dark:text-slate-200 cursor-pointer"
              >
                Close
              </button>
              {selectedBackupEntry && (
                <button
                  type="button"
                  disabled={restoringPath !== null}
                  onClick={() => void handleRestoreBackupEntry(selectedBackupEntry)}
                  className="inline-flex items-center gap-1.5 px-4 py-2 min-h-[36px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 text-white dark:text-slate-950 disabled:opacity-50 cursor-pointer"
                >
                  <RotateCcw className="w-3.5 h-3.5" aria-hidden="true" />
                  <span>Restore This Backup</span>
                </button>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
