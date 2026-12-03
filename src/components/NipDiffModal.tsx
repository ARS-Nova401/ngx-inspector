import React, { useEffect, useState } from 'react';
import {
  CheckCircle2,
  History,
  RotateCcw,
  ShieldCheck,
  X,
} from 'lucide-react';
import type { BackupEntry, NipDiffResult } from '../utils/drsPresets';

interface NipDiffModalProps {
  isOpen: boolean;
  title: string;
  subtitle?: string;
  sha256Verified?: string | null;
  diff: NipDiffResult | null;
  backups: BackupEntry[];
  isApplying: boolean;
  isRestoringPath: string | null;
  errorMessage?: string | null;
  onClose: () => void;
  onApplySelected: (selectedSettingIds: number[]) => void;
  onRestoreBackup: (backup: BackupEntry) => void;
}

export const NipDiffModal: React.FC<NipDiffModalProps> = ({
  isOpen,
  title,
  subtitle,
  sha256Verified,
  diff,
  backups,
  isApplying,
  isRestoringPath,
  errorMessage,
  onClose,
  onApplySelected,
  onRestoreBackup,
}) => {
  const [selectedIds, setSelectedIds] = useState<Set<number>>(new Set());
  const [showBackups, setShowBackups] = useState(false);

  useEffect(() => {
    if (!diff) return;
    // Default-select all incoming settings so 1-click apply works immediately, while letting users uncheck any row
    setSelectedIds(new Set(diff.items.map((item) => item.settingId)));
  }, [diff]);

  useEffect(() => {
    if (!isOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !isApplying) {
        onClose();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [isOpen, isApplying, onClose]);

  if (!isOpen || !diff) return null;

  const toggleId = (id: number) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
  };

  const selectAll = () => {
    setSelectedIds(new Set(diff.items.map((item) => item.settingId)));
  };

  const selectChangesOnly = () => {
    setSelectedIds(
      new Set(
        diff.items
          .filter((item) => item.status !== 'Unchanged')
          .map((item) => item.settingId),
      ),
    );
  };

  const selectNone = () => {
    setSelectedIds(new Set());
  };

  const selectedCount = selectedIds.size;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/75 backdrop-blur-xs"
      role="dialog"
      aria-modal="true"
      aria-labelledby="nip-diff-modal-title"
    >
      <div className="w-full max-w-4xl max-h-[90vh] flex flex-col rounded-xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-950 aero-glass shadow-2xl overflow-hidden">
        {/* Header */}
        <div className="px-5 py-4 border-b border-slate-200 dark:border-slate-800 flex items-start justify-between gap-4">
          <div className="space-y-1 min-w-0">
            <h2
              id="nip-diff-modal-title"
              className="font-display text-lg font-bold text-slate-900 dark:text-slate-100 truncate"
            >
              {title}
            </h2>
            <div className="flex flex-wrap items-center gap-2 text-xs text-slate-500 dark:text-slate-400">
              <span>
                Target:{' '}
                <strong className="font-mono text-slate-800 dark:text-slate-200">
                  {diff.targetExe || 'Global Base Profile'}
                </strong>
              </span>
              <span aria-hidden="true">·</span>
              <span>Baseline: {diff.currentSource}</span>
              {subtitle && (
                <>
                  <span aria-hidden="true">·</span>
                  <span>{subtitle}</span>
                </>
              )}
            </div>
            {sha256Verified && (
              <div className="inline-flex items-center gap-1.5 text-xs font-medium text-lime-700 dark:text-lime-400 pt-0.5">
                <ShieldCheck className="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
                <span className="font-mono">
                  SHA-256 Verified ({sha256Verified.slice(0, 16)}...)
                </span>
              </div>
            )}
          </div>
          <button
            type="button"
            disabled={isApplying}
            onClick={onClose}
            aria-label="Close diff preview"
            className="p-2 min-h-[36px] min-w-[36px] rounded-lg border border-slate-200 dark:border-slate-800 text-slate-500 hover:text-slate-900 dark:hover:text-white cursor-pointer"
          >
            <X className="w-4 h-4" aria-hidden="true" />
          </button>
        </div>

        {/* Summary & Quick Selection Controls */}
        <div className="px-5 py-3 border-b border-slate-200 dark:border-slate-800 flex flex-wrap items-center justify-between gap-3 bg-slate-50/70 dark:bg-slate-900/50">
          <div className="flex flex-wrap items-center gap-3 text-xs tabular-nums">
            <span className="font-semibold text-lime-700 dark:text-lime-400">
              +{diff.addedCount} Added
            </span>
            <span className="font-semibold text-amber-700 dark:text-amber-400">
              ~{diff.modifiedCount} Modified
            </span>
            <span className="text-slate-500 dark:text-slate-400">
              ={diff.unchangedCount} Unchanged
            </span>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={selectAll}
              className="px-2.5 py-1 text-xs font-medium rounded-md border border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
            >
              Select All
            </button>
            <button
              type="button"
              onClick={selectChangesOnly}
              className="px-2.5 py-1 text-xs font-medium rounded-md border border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
            >
              Changes Only
            </button>
            <button
              type="button"
              onClick={selectNone}
              className="px-2.5 py-1 text-xs font-medium rounded-md border border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
            >
              Clear
            </button>
            <button
              type="button"
              onClick={() => setShowBackups((v) => !v)}
              className="inline-flex items-center gap-1.5 px-2.5 py-1 text-xs font-medium rounded-md border border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
            >
              <History className="w-3.5 h-3.5" aria-hidden="true" />
              <span>Backups ({backups.length})</span>
            </button>
          </div>
        </div>

        {/* Main Scrollable Table */}
        <div className="flex-1 overflow-y-auto px-5 py-4 space-y-4">
          {errorMessage && (
            <div className="p-3 rounded-lg border border-red-500/40 bg-red-500/10 text-xs text-red-700 dark:text-red-300">
              {errorMessage}
            </div>
          )}

          {diff.items.length === 0 ? (
            <div className="py-10 text-center text-xs text-slate-500 dark:text-slate-400">
              No DRS settings were found in this .nip payload.
            </div>
          ) : (
            <div className="rounded-lg border border-slate-200 dark:border-slate-800 overflow-x-auto">
              <table className="w-full text-left border-collapse text-xs">
                <thead>
                  <tr className="border-b border-slate-200 dark:border-slate-800 bg-slate-50 dark:bg-slate-900/70 text-slate-500 dark:text-slate-400">
                    <th className="py-2.5 px-3 w-10 font-semibold">Apply</th>
                    <th className="py-2.5 px-3 font-semibold">Setting Name / Hex ID</th>
                    <th className="py-2.5 px-3 font-semibold">Current Value</th>
                    <th className="py-2.5 px-3 font-semibold">Incoming Value</th>
                    <th className="py-2.5 px-3 font-semibold text-right">Status</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-200/80 dark:divide-slate-800/80">
                  {diff.items.map((item) => {
                    const checked = selectedIds.has(item.settingId);
                    const statusColor =
                      item.status === 'Added'
                        ? 'text-lime-700 dark:text-lime-400'
                        : item.status === 'Modified'
                          ? 'text-amber-700 dark:text-amber-400'
                          : 'text-slate-500 dark:text-slate-400';

                    return (
                      <tr
                        key={item.settingIdHex}
                        onClick={() => toggleId(item.settingId)}
                        className={`cursor-pointer transition-colors ${
                          checked
                            ? 'bg-lime-50/40 dark:bg-lime-950/15 hover:bg-lime-50/70 dark:hover:bg-lime-950/25'
                            : 'hover:bg-slate-50 dark:hover:bg-slate-900/40 opacity-70'
                        }`}
                      >
                        <td
                          className="py-2.5 px-3 align-middle"
                          onClick={(e) => e.stopPropagation()}
                        >
                          <input
                            type="checkbox"
                            checked={checked}
                            onChange={() => toggleId(item.settingId)}
                            aria-label={`Select ${item.settingName} (${item.settingIdHex})`}
                            className="w-4 h-4 rounded accent-lime-600 cursor-pointer"
                          />
                        </td>
                        <td className="py-2.5 px-3">
                          <div className="font-semibold text-slate-900 dark:text-slate-100">
                            {item.settingName}
                          </div>
                          <div className="font-mono text-[11px] text-slate-500 dark:text-slate-400">
                            {item.settingIdHex} · {item.valueType}
                          </div>
                        </td>
                        <td className="py-2.5 px-3 text-slate-600 dark:text-slate-400 font-mono">
                          {item.currentValueLabel ?? 'Driver Default'}
                        </td>
                        <td className="py-2.5 px-3 font-mono font-semibold text-slate-900 dark:text-slate-100">
                          {item.incomingValueLabel}
                        </td>
                        <td className={`py-2.5 px-3 text-right font-semibold ${statusColor}`}>
                          {item.status}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}

          {/* Optional inline Rollback Backups drawer */}
          {showBackups && (
            <div className="rounded-lg border border-slate-200 dark:border-slate-800 p-4 space-y-2.5 bg-slate-50/60 dark:bg-slate-900/40">
              <div className="flex items-center justify-between">
                <h3 className="text-xs font-bold text-slate-900 dark:text-slate-100">
                  Saved Rollback Backups (backups/profiles/)
                </h3>
                <span className="text-[11px] text-slate-500 dark:text-slate-400">
                  Restores previous .nip state via UAC elevation
                </span>
              </div>
              {backups.length === 0 ? (
                <p className="text-xs text-slate-500 dark:text-slate-400">
                  No profile backups created yet. Applying any preset or remote profile saves an automatic backup first.
                </p>
              ) : (
                <div className="divide-y divide-slate-200 dark:divide-slate-800">
                  {backups.slice(0, 6).map((b) => (
                    <div
                      key={b.backupPath}
                      className="py-2 flex flex-wrap items-center justify-between gap-2 text-xs"
                    >
                      <div className="min-w-0">
                        <div className="font-mono font-medium text-slate-800 dark:text-slate-200 truncate">
                          {b.fileName}
                        </div>
                        <div className="text-[11px] text-slate-500 dark:text-slate-400 tabular-nums">
                          {b.targetLabel} · {b.createdAt} · {b.settingCount} settings
                        </div>
                      </div>
                      <button
                        type="button"
                        disabled={isRestoringPath !== null}
                        onClick={() => onRestoreBackup(b)}
                        className="inline-flex items-center gap-1 px-2.5 py-1 min-h-[30px] text-xs font-semibold rounded-md border border-slate-300 dark:border-slate-700 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer disabled:opacity-50"
                      >
                        <RotateCcw className="w-3 h-3" aria-hidden="true" />
                        <span>
                          {isRestoringPath === b.backupPath ? 'Restoring...' : 'Restore'}
                        </span>
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="px-5 py-4 border-t border-slate-200 dark:border-slate-800 flex flex-col sm:flex-row sm:items-center justify-between gap-3 bg-slate-50/70 dark:bg-slate-900/60">
          <p className="text-xs text-slate-500 dark:text-slate-400">
            Mandatory timestamped rollback backup is written to{' '}
            <code className="font-mono text-slate-700 dark:text-slate-300">backups/profiles/</code>{' '}
            before applying.
          </p>
          <div className="flex items-center gap-2 shrink-0">
            <button
              type="button"
              disabled={isApplying}
              onClick={onClose}
              className="px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={isApplying || selectedCount === 0}
              onClick={() => onApplySelected(Array.from(selectedIds))}
              className="inline-flex items-center gap-1.5 px-4 py-2 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-700 hover:bg-lime-800 dark:bg-lime-600 dark:hover:bg-lime-500 text-white dark:text-slate-950 disabled:opacity-50 cursor-pointer whitespace-nowrap"
            >
              <CheckCircle2 className="w-4 h-4 shrink-0" aria-hidden="true" />
              <span>
                {isApplying
                  ? 'Backing Up & Applying...'
                  : `Backup & Apply Selected (${selectedCount})`}
              </span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
