import React, { useState } from 'react';
import { Check, Copy } from 'lucide-react';
import { RUST_EFRAME_FILES } from '../data/rustSourceFiles';

export const RustSourcePanel: React.FC = () => {
  const [selectedFileId, setSelectedFileId] = useState<string>(RUST_EFRAME_FILES[0].id);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const activeFile =
    RUST_EFRAME_FILES.find((f) => f.id === selectedFileId) ?? RUST_EFRAME_FILES[0];

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(activeFile.content);
      setCopiedId(activeFile.id);
      window.setTimeout(() => setCopiedId(null), 1800);
    } catch {
      // Clipboard fallback ignored
    }
  };

  return (
    <div className="w-full space-y-4">
      <div className="space-y-1">
        <h2 className="font-display text-xl font-bold text-slate-900 dark:text-slate-100">
          Rust eframe Architecture Source
        </h2>
        <p className="text-xs text-slate-600 dark:text-slate-400">
          Native <code className="font-mono">eframe</code> / <code className="font-mono">egui</code>{' '}
          crate files in <code className="font-mono">/rust-eframe</code> implementing Auto High-DPI{' '}
          <code className="font-mono">pixels_per_point</code>, Grid/List/Detailed library layouts,
          standalone DLSS 5 Neural Rendering, and categorized Settings.
        </p>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-2.5">
        <div className="flex flex-wrap items-center gap-1.5" role="tablist" aria-label="Rust crate files">
          {RUST_EFRAME_FILES.map((file) => {
            const isSelected = file.id === activeFile.id;
            return (
              <button
                key={file.id}
                type="button"
                role="tab"
                aria-selected={isSelected}
                onClick={() => setSelectedFileId(file.id)}
                className={`px-3 py-2 min-h-[38px] text-xs font-mono rounded-lg transition-colors cursor-pointer whitespace-nowrap ${
                  isSelected
                    ? 'bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-950 font-semibold'
                    : 'bg-slate-100 dark:bg-slate-900 text-slate-700 dark:text-slate-300'
                }`}
              >
                {file.path.replace('rust-eframe/', '')}
              </button>
            );
          })}
        </div>

        <button
          type="button"
          onClick={handleCopy}
          className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 cursor-pointer whitespace-nowrap"
        >
          {copiedId === activeFile.id ? (
            <>
              <Check className="w-3.5 h-3.5 text-lime-600 dark:text-lime-400" aria-hidden="true" />
              <span>Copied</span>
            </>
          ) : (
            <>
              <Copy className="w-3.5 h-3.5" aria-hidden="true" />
              <span>Copy {activeFile.path.split('/').pop()}</span>
            </>
          )}
        </button>
      </div>

      <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass overflow-hidden">
        <div className="px-4 py-3 border-b border-slate-200 dark:border-slate-800 bg-slate-50/80 dark:bg-slate-900/80 flex flex-wrap items-center justify-between gap-2 text-xs text-slate-600 dark:text-slate-400">
          <span className="font-mono font-semibold text-slate-900 dark:text-slate-200">
            {activeFile.path}
          </span>
          <span>{activeFile.summary}</span>
        </div>
        <pre className="p-4 sm:p-5 text-xs font-mono leading-relaxed overflow-x-auto text-slate-800 dark:text-slate-200 bg-slate-50/40 dark:bg-slate-950/70">
          <code>{activeFile.content}</code>
        </pre>
      </div>
    </div>
  );
};
