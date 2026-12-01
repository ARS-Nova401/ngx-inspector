import React, { useState } from 'react';
import { Check, Copy, Download, ExternalLink } from 'lucide-react';
import { BUILD_INFO } from '../data/buildInfo';
import { RUST_EFRAME_FILES } from '../data/rustSourceFiles';

export const RustSourcePanel: React.FC = () => {
  const [selectedFileId, setSelectedFileId] = useState<string>(RUST_EFRAME_FILES[0].id);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [copiedBuildCmd, setCopiedBuildCmd] = useState(false);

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

  const handleCopyBuildCmd = async () => {
    try {
      await navigator.clipboard.writeText(BUILD_INFO.selfBuildCommand);
      setCopiedBuildCmd(true);
      window.setTimeout(() => setCopiedBuildCmd(false), 1800);
    } catch {
      // Clipboard fallback ignored
    }
  };

  return (
    <div className="w-full space-y-4">
      <div className="rounded-xl border border-slate-200 dark:border-slate-800 aero-glass p-5 space-y-4">
        <div className="flex flex-col lg:flex-row lg:items-center justify-between gap-4">
          <div className="space-y-1">
            <h2 className="font-display text-xl font-bold text-slate-900 dark:text-slate-100">
              Native Rust Desktop Source (Tauri v2) &amp; Prebuilt Windows Binaries
            </h2>
            <p className="text-xs text-slate-600 dark:text-slate-400">
              Download the compiled Windows x64 <code className="font-mono">.exe</code> packages directly or compile them yourself on Windows via <code className="font-mono">.\build-windows.ps1</code> (or <code className="font-mono">build-windows.bat</code>).
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2 shrink-0">
            <a
              href={BUILD_INFO.portableDownloadPath}
              download={BUILD_INFO.portableArtifact}
              className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg bg-lime-700 dark:bg-lime-600 hover:bg-lime-800 dark:hover:bg-lime-500 text-white dark:text-slate-950 transition-colors whitespace-nowrap tabular-nums"
            >
              <Download className="w-3.5 h-3.5" aria-hidden="true" />
              <span>Portable .exe ({BUILD_INFO.portableSizeLabel})</span>
            </a>

            <a
              href={BUILD_INFO.installerDownloadPath}
              download={BUILD_INFO.installerArtifact}
              className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg bg-slate-900 dark:bg-slate-100 hover:bg-slate-800 dark:hover:bg-white text-white dark:text-slate-950 transition-colors whitespace-nowrap tabular-nums"
            >
              <Download className="w-3.5 h-3.5" aria-hidden="true" />
              <span>Setup .exe ({BUILD_INFO.installerSizeLabel})</span>
            </a>

            <a
              href={BUILD_INFO.githubReleasesUrl}
              target="_blank"
              rel="noopener noreferrer"
              className="inline-flex items-center gap-1.5 px-3.5 py-2 min-h-[38px] text-xs font-semibold rounded-lg border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors whitespace-nowrap"
            >
              <span>GitHub Releases</span>
              <ExternalLink className="w-3.5 h-3.5" aria-hidden="true" />
            </a>
          </div>
        </div>

        <div className="pt-3 border-t border-slate-200/80 dark:border-slate-800 flex flex-col sm:flex-row sm:items-center justify-between gap-3 text-xs">
          <div className="flex flex-wrap items-center gap-2 text-slate-600 dark:text-slate-400">
            <span>Self-build from source:</span>
            <code className="font-mono text-slate-900 dark:text-slate-100 font-semibold">
              {BUILD_INFO.selfBuildCommand}
            </code>
            <span aria-hidden="true">·</span>
            <code className="font-mono text-slate-700 dark:text-slate-300">
              {BUILD_INFO.cargoBuildCommand}
            </code>
          </div>
          <button
            type="button"
            onClick={handleCopyBuildCmd}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 min-h-[34px] text-xs font-semibold rounded-md border border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-800 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer shrink-0 whitespace-nowrap"
          >
            {copiedBuildCmd ? (
              <>
                <Check className="w-3.5 h-3.5 text-lime-600 dark:text-lime-400" aria-hidden="true" />
                <span>Copied Script Command</span>
              </>
            ) : (
              <>
                <Copy className="w-3.5 h-3.5" aria-hidden="true" />
                <span>Copy .\build-windows.ps1</span>
              </>
            )}
          </button>
        </div>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-2.5">
        <div className="flex flex-wrap items-center gap-1.5" role="tablist" aria-label="Rust desktop files">
          {RUST_EFRAME_FILES.map((file) => {
            const isSelected = file.id === activeFile.id;
            return (
              <button
                key={file.id}
                type="button"
                role="tab"
                aria-selected={isSelected}
                onClick={() => setSelectedFileId(file.id)}
                className={`px-3 py-2 min-h-[38px] text-xs font-mono rounded-lg border cursor-pointer whitespace-nowrap ${
                  isSelected
                    ? 'bg-lime-700 dark:bg-lime-600 border-lime-700 dark:border-lime-500 text-white dark:text-slate-950 font-semibold'
                    : 'bg-white dark:bg-slate-900 border-slate-200 dark:border-slate-800 text-slate-700 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800'
                }`}
              >
                {file.path.replace('src-tauri/', '')}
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
